//! Restaurar un respaldo, en dos tiempos: con la app abierta se prepara la
//! base restaurada al lado de la actual (`<base>.restaurar`), ya revisada y
//! cifrada con la clave de este equipo; al arrancar de nuevo, antes de
//! abrir la base, se cambia una por otra. La base que había queda como
//! `<base>.antes-de-restaurar` (con su diario, si tenía), hasta la próxima
//! restauración.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::database::connection::{aplicar_clave, recifrar};
use crate::database::schema::SCHEMA_VERSION;

use super::archivo::{abrir_respaldo, borrar_si_existe, leer_info, verificar_integridad};
use super::{ClaveRecuperacion, InfoRespaldo, RespaldoError};

const SUFIJO_PENDIENTE: &str = ".restaurar";
const SUFIJO_ANTERIOR: &str = ".antes-de-restaurar";
const DIARIOS: [&str; 3] = ["-wal", "-shm", "-journal"];

fn con_sufijo(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut nombre: OsString = ruta.as_os_str().to_owned();
    nombre.push(sufijo);
    PathBuf::from(nombre)
}

/// Deja `respaldo` listo para reemplazar la base de `ruta_base` en el
/// próximo arranque. No toca la base actual. Devuelve lo que trae.
pub fn preparar_restauracion(
    respaldo: &Path,
    clave: &ClaveRecuperacion,
    ruta_base: &Path,
    clave_local: &[u8; 32],
) -> Result<InfoRespaldo, RespaldoError> {
    let pendiente = con_sufijo(ruta_base, SUFIJO_PENDIENTE);
    let parcial = con_sufijo(&pendiente, ".parcial");
    borrar_si_existe(&parcial)?;
    // Antes de copiar nada: que abra, que sea nuestro y que esta versión lo
    // entienda.
    let info = super::revisar(respaldo, clave)?;
    if info.esquema > SCHEMA_VERSION {
        return Err(RespaldoError::VersionMasNueva {
            esquema: info.esquema,
        });
    }
    fs::copy(respaldo, &parcial)?;
    if let Err(error) = recifrar_copia(&parcial, clave, clave_local) {
        let _ = borrar_si_existe(&parcial);
        return Err(error);
    }
    fs::rename(&parcial, &pendiente)?;
    Ok(info)
}

/// Quita la anotación del respaldo y cambia la clave de recuperación por la
/// de este equipo; después la vuelve a abrir como la abrirá la app.
fn recifrar_copia(
    copia: &Path,
    clave: &ClaveRecuperacion,
    clave_local: &[u8; 32],
) -> Result<(), RespaldoError> {
    let connection = abrir_respaldo(copia, clave, false)?;
    leer_info(&connection)?;
    connection.execute_batch("PRAGMA journal_mode = DELETE; DROP TABLE respaldo_info;")?;
    recifrar(&connection, clave_local)?;
    connection.close().map_err(|(_, error)| error)?;

    let connection = rusqlite::Connection::open_with_flags(
        copia,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    aplicar_clave(&connection, clave_local)?;
    crate::database::schema::registrar_funciones_propias(&connection)?;
    verificar_integridad(&connection)?;
    Ok(())
}

/// Si hay una restauración preparada para `ruta_base`, la pone en su lugar.
/// Se llama al arrancar, antes de abrir la base. Devuelve si había una.
pub fn aplicar_restauracion_pendiente(ruta_base: &Path) -> io::Result<bool> {
    let pendiente = con_sufijo(ruta_base, SUFIJO_PENDIENTE);
    if !pendiente.is_file() {
        return Ok(false);
    }
    let anterior = con_sufijo(ruta_base, SUFIJO_ANTERIOR);
    for sufijo in std::iter::once("").chain(DIARIOS) {
        borrar_si_existe(&con_sufijo(&anterior, sufijo))?;
    }
    for sufijo in std::iter::once("").chain(DIARIOS) {
        let actual = con_sufijo(ruta_base, sufijo);
        if actual.exists() {
            fs::rename(&actual, con_sufijo(&anterior, sufijo))?;
        }
    }
    fs::rename(&pendiente, ruta_base)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;
    use crate::database::connection::open_database_cifrada;
    use crate::respaldos::{MotivoRespaldo, crear};

    const CLAVE_LOCAL: [u8; 32] = [7; 32];
    const CLAVE_OTRO_EQUIPO: [u8; 32] = [9; 32];

    fn ahora() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn empresas(ruta: &Path, clave: &[u8; 32]) -> Vec<String> {
        let connection = open_database_cifrada(ruta, clave).unwrap();
        let mut statement = connection
            .prepare("SELECT nombre FROM empresas ORDER BY nombre")
            .unwrap();
        statement
            .query_map([], |fila| fila.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn restaura_en_otro_equipo_con_la_clave_de_recuperacion() {
        let carpeta = tempfile::tempdir().unwrap();
        let origen = carpeta.path().join("origen.db");
        let clave = ClaveRecuperacion::generar();
        let respaldo = {
            let connection = open_database_cifrada(&origen, &CLAVE_LOCAL).unwrap();
            connection
                .execute("INSERT INTO empresas (nombre) VALUES ('ACME')", [])
                .unwrap();
            crear(
                &connection,
                &carpeta.path().join("respaldos"),
                &clave,
                MotivoRespaldo::Manual,
                ahora(),
                "1.0.0",
            )
            .unwrap()
        };

        // El otro equipo ya tiene su base (vacía) abierta y con otra clave.
        let destino = carpeta.path().join("destino.db");
        {
            let connection = open_database_cifrada(&destino, &CLAVE_OTRO_EQUIPO).unwrap();
            connection
                .execute("INSERT INTO empresas (nombre) VALUES ('VIEJA')", [])
                .unwrap();
            assert!(matches!(
                preparar_restauracion(
                    &respaldo.ruta,
                    &ClaveRecuperacion::generar(),
                    &destino,
                    &CLAVE_OTRO_EQUIPO
                ),
                Err(RespaldoError::ClaveIncorrecta)
            ));
            let info = preparar_restauracion(&respaldo.ruta, &clave, &destino, &CLAVE_OTRO_EQUIPO)
                .unwrap();
            assert_eq!(info.motivo, MotivoRespaldo::Manual);
            // Mientras la app sigue abierta, la base actual no cambia.
            assert_eq!(empresas(&destino, &CLAVE_OTRO_EQUIPO), ["VIEJA"]);
        }

        assert!(aplicar_restauracion_pendiente(&destino).unwrap());
        assert_eq!(empresas(&destino, &CLAVE_OTRO_EQUIPO), ["ACME"]);
        // La anterior queda al lado, entera.
        assert_eq!(
            empresas(&con_sufijo(&destino, SUFIJO_ANTERIOR), &CLAVE_OTRO_EQUIPO),
            ["VIEJA"]
        );
        // Lo que era del respaldo no queda en la base.
        let connection = open_database_cifrada(&destino, &CLAVE_OTRO_EQUIPO).unwrap();
        let anotacion: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'respaldo_info')",
                [],
                |fila| fila.get(0),
            )
            .unwrap();
        assert!(!anotacion);
        drop(connection);
        // Sin otra pendiente, arrancar no cambia nada.
        assert!(!aplicar_restauracion_pendiente(&destino).unwrap());
    }

    #[test]
    fn no_prepara_un_respaldo_de_una_version_mas_nueva() {
        let carpeta = tempfile::tempdir().unwrap();
        let origen = carpeta.path().join("origen.db");
        let clave = ClaveRecuperacion::generar();
        let respaldo = {
            let connection = open_database_cifrada(&origen, &CLAVE_LOCAL).unwrap();
            crear(
                &connection,
                carpeta.path(),
                &clave,
                MotivoRespaldo::Manual,
                ahora(),
                "9.9.9",
            )
            .unwrap()
        };
        {
            let connection = abrir_respaldo(&respaldo.ruta, &clave, false).unwrap();
            connection
                .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        let destino = carpeta.path().join("destino.db");
        assert!(matches!(
            preparar_restauracion(&respaldo.ruta, &clave, &destino, &CLAVE_LOCAL),
            Err(RespaldoError::VersionMasNueva { .. })
        ));
        assert!(!con_sufijo(&destino, SUFIJO_PENDIENTE).exists());
        assert!(!con_sufijo(&destino, ".restaurar.parcial").exists());
    }
}
