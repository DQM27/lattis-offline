//! Escribir, revisar y listar los archivos de respaldo.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDateTime, Utc};
use rusqlite::{Connection, ErrorCode, OpenFlags, params};

use crate::database::schema::{APPLICATION_ID, registrar_funciones_propias};
use crate::tiempo::{a_costa_rica, fecha_costa_rica, parsear_utc, serializar_utc};

use super::{ClaveRecuperacion, RespaldoError};

/// Extensión de los respaldos (sin el punto).
pub const EXTENSION: &str = "lattisrespaldo";
const PREFIJO: &str = "respaldo_";
/// Fecha y hora de Costa Rica en el nombre: ordena igual que el tiempo.
const FORMATO_FECHA: &str = "%Y-%m-%d_%H%M%S";
const LARGO_FECHA: usize = 17;
/// Versión del formato de `respaldo_info`, por si un día cambia.
const FORMATO: &str = "1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum MotivoRespaldo {
    /// El automático, el primero de cada día.
    Diario,
    /// Pedido a mano desde Sistema.
    Manual,
    /// Justo antes de instalar una actualización.
    AntesDeActualizar,
    /// La base que había antes de restaurar otro respaldo.
    AntesDeRestaurar,
    /// Antes de recuperar el acceso de Root por línea de comandos.
    AntesDeRecuperarRoot,
}

impl MotivoRespaldo {
    const fn sufijo(self) -> &'static str {
        match self {
            Self::Diario => "diario",
            Self::Manual => "manual",
            Self::AntesDeActualizar => "antes-de-actualizar",
            Self::AntesDeRestaurar => "antes-de-restaurar",
            Self::AntesDeRecuperarRoot => "antes-de-recuperar-root",
        }
    }

    fn desde_sufijo(sufijo: &str) -> Option<Self> {
        [
            Self::Diario,
            Self::Manual,
            Self::AntesDeActualizar,
            Self::AntesDeRestaurar,
            Self::AntesDeRecuperarRoot,
        ]
        .into_iter()
        .find(|motivo| motivo.sufijo() == sufijo)
    }
}

/// Un respaldo encontrado en la carpeta (sólo lo que dice su nombre; para
/// saber si abre y qué tiene, [`revisar`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RespaldoEnCarpeta {
    pub nombre: String,
    pub ruta: PathBuf,
    /// Fecha y hora de Costa Rica.
    pub fecha: NaiveDateTime,
    pub motivo: MotivoRespaldo,
    pub bytes: u64,
}

/// Cuántas filas tenía una tabla al respaldar.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FilasTabla {
    pub tabla: String,
    pub filas: i64,
}

/// Lo que guarda el respaldo sobre sí mismo (tabla `respaldo_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InfoRespaldo {
    pub creado_en: DateTime<Utc>,
    pub motivo: MotivoRespaldo,
    pub version_app: String,
    /// Versión de esquema de la base respaldada.
    pub esquema: i64,
    pub tablas: Vec<FilasTabla>,
}

/// Los respaldos de `carpeta`, del más nuevo al más viejo. Una carpeta que
/// todavía no existe no tiene respaldos.
pub fn listar(carpeta: &Path) -> io::Result<Vec<RespaldoEnCarpeta>> {
    let entradas = match fs::read_dir(carpeta) {
        Ok(entradas) => entradas,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut respaldos = Vec::new();
    for entrada in entradas {
        let entrada = entrada?;
        let Some(nombre) = entrada.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some((fecha, motivo)) = parsear_nombre(&nombre) else {
            continue;
        };
        let metadatos = entrada.metadata()?;
        if !metadatos.is_file() {
            continue;
        }
        respaldos.push(RespaldoEnCarpeta {
            ruta: entrada.path(),
            nombre,
            fecha,
            motivo,
            bytes: metadatos.len(),
        });
    }
    respaldos.sort_by(|a, b| b.fecha.cmp(&a.fecha).then_with(|| b.nombre.cmp(&a.nombre)));
    Ok(respaldos)
}

/// ¿Ya hay en `carpeta` un respaldo (de cualquier motivo) del día de `ahora`?
pub fn hay_respaldo_del_dia(carpeta: &Path, ahora: DateTime<Utc>) -> io::Result<bool> {
    let hoy = fecha_costa_rica(ahora);
    Ok(listar(carpeta)?
        .iter()
        .any(|respaldo| respaldo.fecha.date() == hoy))
}

/// `respaldo_<fecha>_<motivo>[_<n>].lattisrespaldo`
fn parsear_nombre(nombre: &str) -> Option<(NaiveDateTime, MotivoRespaldo)> {
    let resto = nombre
        .strip_prefix(PREFIJO)?
        .strip_suffix(EXTENSION)?
        .strip_suffix('.')?;
    let fecha = NaiveDateTime::parse_from_str(resto.get(..LARGO_FECHA)?, FORMATO_FECHA).ok()?;
    let resto = resto.get(LARGO_FECHA..)?.strip_prefix('_')?;
    let motivo = match resto.split_once('_') {
        Some((motivo, numero))
            if !numero.is_empty() && numero.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            motivo
        }
        Some(_) => return None,
        None => resto,
    };
    Some((fecha, MotivoRespaldo::desde_sufijo(motivo)?))
}

/// Un nombre que todavía no existe en `carpeta` para un respaldo de `fecha`.
fn nombre_libre(carpeta: &Path, fecha: NaiveDateTime, motivo: MotivoRespaldo) -> String {
    let base = format!(
        "{PREFIJO}{}_{}",
        fecha.format(FORMATO_FECHA),
        motivo.sufijo()
    );
    let mut nombre = format!("{base}.{EXTENSION}");
    let mut numero = 2;
    while carpeta.join(&nombre).exists() {
        nombre = format!("{base}_{numero}.{EXTENSION}");
        numero += 1;
    }
    nombre
}

/// Copia la base de `connection` a un respaldo nuevo en `carpeta`, cifrado
/// con `clave`, y lo revisa antes de darle su nombre definitivo.
pub fn crear(
    connection: &Connection,
    carpeta: &Path,
    clave: &ClaveRecuperacion,
    motivo: MotivoRespaldo,
    ahora: DateTime<Utc>,
    version_app: &str,
) -> Result<RespaldoEnCarpeta, RespaldoError> {
    fs::create_dir_all(carpeta)?;
    let fecha = a_costa_rica(ahora).naive_local();
    let nombre = nombre_libre(carpeta, fecha, motivo);
    let ruta = carpeta.join(&nombre);
    let parcial = carpeta.join(format!("{nombre}.parcial"));
    borrar_si_existe(&parcial)?;

    // La copia sale ya cifrada con la clave de recuperación: nunca hay una
    // copia en claro en el disco.
    let resultado = connection
        .execute_batch(&format!("VACUUM INTO '{}'", uri_cifrada(&parcial, clave)?))
        .map_err(RespaldoError::from)
        .and_then(|()| completar(&parcial, clave, motivo, ahora, version_app));
    if let Err(error) = resultado {
        let _ = borrar_si_existe(&parcial);
        return Err(error);
    }
    fs::rename(&parcial, &ruta)?;
    let bytes = fs::metadata(&ruta)?.len();
    Ok(RespaldoEnCarpeta {
        nombre,
        ruta,
        fecha,
        motivo,
        bytes,
    })
}

/// Deja la copia en un solo archivo, le anota de qué es y la revisa.
fn completar(
    parcial: &Path,
    clave: &ClaveRecuperacion,
    motivo: MotivoRespaldo,
    ahora: DateTime<Utc>,
    version_app: &str,
) -> Result<(), RespaldoError> {
    let respaldo = abrir_respaldo(parcial, clave, false)?;
    respaldo.execute_batch(
        "PRAGMA journal_mode = DELETE;
         CREATE TABLE respaldo_info (clave TEXT PRIMARY KEY, valor TEXT NOT NULL) STRICT;",
    )?;
    let mut filas: Vec<(String, String)> = vec![
        ("formato".into(), FORMATO.into()),
        ("creado_en".into(), serializar_utc(ahora)),
        ("motivo".into(), motivo.sufijo().into()),
        ("version_app".into(), version_app.into()),
    ];
    for tabla in contar_filas(&respaldo)? {
        filas.push((format!("filas:{}", tabla.tabla), tabla.filas.to_string()));
    }
    for (clave, valor) in filas {
        respaldo.execute(
            "INSERT INTO respaldo_info (clave, valor) VALUES (?1, ?2)",
            params![clave, valor],
        )?;
    }
    verificar_integridad(&respaldo)?;
    leer_info(&respaldo)?;
    respaldo.close().map_err(|(_, error)| error)?;
    Ok(())
}

/// Abre el respaldo en `ruta` y comprueba que abre con `clave`, que es de
/// Lattis y que no está dañado. No lo modifica.
pub fn revisar(ruta: &Path, clave: &ClaveRecuperacion) -> Result<InfoRespaldo, RespaldoError> {
    let respaldo = abrir_respaldo(ruta, clave, true)?;
    let info = leer_info(&respaldo)?;
    verificar_integridad(&respaldo)?;
    Ok(info)
}

/// Abre un respaldo con la clave de recuperación (sin crearlo si no existe).
/// Una clave equivocada no se nota al abrir sino en la primera lectura.
pub(super) fn abrir_respaldo(
    ruta: &Path,
    clave: &ClaveRecuperacion,
    solo_lectura: bool,
) -> Result<Connection, RespaldoError> {
    if !ruta.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no existe el archivo").into());
    }
    let modo = if solo_lectura {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    let respaldo = Connection::open_with_flags(ruta, modo | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    respaldo.pragma_update(None, "cipher", "chacha20")?;
    respaldo.pragma_update(None, "key", clave.como_texto())?;
    // Los índices sobre `PLEGAR(nombre)` la necesitan para escribir y revisar.
    registrar_funciones_propias(&respaldo)?;
    match respaldo.query_row("SELECT count(*) FROM sqlite_master", [], |fila| {
        fila.get::<_, i64>(0)
    }) {
        Ok(_) => {}
        Err(rusqlite::Error::SqliteFailure(error, _)) if error.code == ErrorCode::NotADatabase => {
            return Err(RespaldoError::ClaveIncorrecta);
        }
        Err(error) => return Err(error.into()),
    }
    let id: i32 = respaldo.query_row("PRAGMA application_id", [], |fila| fila.get(0))?;
    if id != APPLICATION_ID {
        return Err(RespaldoError::NoEsRespaldo);
    }
    Ok(respaldo)
}

pub(super) fn verificar_integridad(connection: &Connection) -> Result<(), RespaldoError> {
    let resultado: String =
        connection.query_row("PRAGMA integrity_check", [], |fila| fila.get(0))?;
    if resultado == "ok" {
        Ok(())
    } else {
        Err(RespaldoError::Danado(resultado))
    }
}

/// Filas de cada tabla propia, por nombre.
fn contar_filas(connection: &Connection) -> Result<Vec<FilasTabla>, RespaldoError> {
    let mut statement = connection.prepare(
        "SELECT name FROM sqlite_master
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> 'respaldo_info'
         ORDER BY name",
    )?;
    let tablas = statement
        .query_map([], |fila| fila.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut conteos = Vec::with_capacity(tablas.len());
    for tabla in tablas {
        // El nombre sale del propio esquema, no de afuera.
        let filas = connection.query_row(
            &format!("SELECT count(*) FROM \"{}\"", tabla.replace('"', "\"\"")),
            [],
            |fila| fila.get(0),
        )?;
        conteos.push(FilasTabla { tabla, filas });
    }
    Ok(conteos)
}

pub(super) fn leer_info(connection: &Connection) -> Result<InfoRespaldo, RespaldoError> {
    let existe: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'respaldo_info')",
        [],
        |fila| fila.get(0),
    )?;
    if !existe {
        return Err(RespaldoError::NoEsRespaldo);
    }
    let mut statement =
        connection.prepare("SELECT clave, valor FROM respaldo_info ORDER BY clave")?;
    let filas = statement
        .query_map([], |fila| {
            Ok((fila.get::<_, String>(0)?, fila.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let valor = |clave: &str| {
        filas
            .iter()
            .find(|(nombre, _)| nombre == clave)
            .map(|(_, valor)| valor.as_str())
            .ok_or(RespaldoError::NoEsRespaldo)
    };
    let creado_en = parsear_utc(valor("creado_en")?).map_err(|_| RespaldoError::NoEsRespaldo)?;
    let motivo =
        MotivoRespaldo::desde_sufijo(valor("motivo")?).ok_or(RespaldoError::NoEsRespaldo)?;
    let version_app = valor("version_app")?.to_owned();
    let tablas = filas
        .iter()
        .filter_map(|(nombre, valor)| {
            let tabla = nombre.strip_prefix("filas:")?;
            Some(FilasTabla {
                tabla: tabla.to_owned(),
                filas: valor.parse().ok()?,
            })
        })
        .collect();
    let esquema = connection.query_row("PRAGMA user_version", [], |fila| fila.get(0))?;
    Ok(InfoRespaldo {
        creado_en,
        motivo,
        version_app,
        esquema,
        tablas,
    })
}

/// URI de `SQLite` para `ruta` con el cifrado y la clave de recuperación como
/// parámetros (`SQLite3MC` los toma al crear el archivo de `VACUUM INTO`).
/// Todo lo que no sea letra, número o `-._~/:` va en `%HH`, así que el
/// resultado no lleva comillas y puede ir dentro de un literal SQL.
pub(super) fn uri_cifrada(ruta: &Path, clave: &ClaveRecuperacion) -> Result<String, RespaldoError> {
    let texto = ruta
        .to_str()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "ruta con caracteres no válidos",
            )
        })?
        .replace('\\', "/");
    let mut uri = String::from(if texto.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for byte in texto.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    // La clave sólo tiene letras, números y guiones.
    uri.push_str("?cipher=chacha20&key=");
    uri.push_str(clave.como_texto());
    Ok(uri)
}

pub(super) fn borrar_si_existe(ruta: &Path) -> io::Result<()> {
    match fs::remove_file(ruta) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::database::connection::open_database_cifrada;

    const CLAVE_LOCAL: [u8; 32] = [7; 32];

    fn base_con_datos(carpeta: &Path) -> (PathBuf, Connection) {
        let ruta = carpeta.join("control_acceso.db");
        let connection = open_database_cifrada(&ruta, &CLAVE_LOCAL).unwrap();
        connection
            .execute("INSERT INTO empresas (nombre) VALUES ('ACME')", [])
            .unwrap();
        (ruta, connection)
    }

    fn ahora() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 8, 21, 30, 15).unwrap()
    }

    #[test]
    fn el_respaldo_abre_solo_con_la_clave_de_recuperacion() {
        let carpeta = tempfile::tempdir().unwrap();
        let (_, connection) = base_con_datos(carpeta.path());
        let destino = carpeta.path().join("respaldos con espacio y ñ");
        let clave = ClaveRecuperacion::generar();

        let respaldo = crear(
            &connection,
            &destino,
            &clave,
            MotivoRespaldo::Manual,
            ahora(),
            "1.0.0",
        )
        .unwrap();

        // 21:30 UTC son las 15:30 en Costa Rica.
        assert_eq!(
            respaldo.nombre,
            "respaldo_2026-12-08_153015_manual.lattisrespaldo"
        );
        assert!(respaldo.bytes > 0);
        let info = revisar(&respaldo.ruta, &clave).unwrap();
        assert_eq!(info.motivo, MotivoRespaldo::Manual);
        assert_eq!(info.version_app, "1.0.0");
        assert_eq!(info.creado_en, ahora());
        assert_eq!(info.esquema, crate::database::schema::SCHEMA_VERSION);
        let empresas = info
            .tablas
            .iter()
            .find(|tabla| tabla.tabla == "empresas")
            .unwrap();
        assert_eq!(empresas.filas, 1);

        assert!(matches!(
            revisar(&respaldo.ruta, &ClaveRecuperacion::generar()),
            Err(RespaldoError::ClaveIncorrecta)
        ));
        // Ni la clave del equipo ni ninguna otra lo abren en claro.
        let sin_clave = Connection::open(&respaldo.ruta).unwrap();
        assert!(
            sin_clave
                .query_row("SELECT count(*) FROM sqlite_master", [], |fila| fila
                    .get::<_, i64>(0))
                .is_err()
        );
        // Un solo archivo: ni diario ni la copia a medias.
        let archivos: Vec<_> = fs::read_dir(&destino).unwrap().collect();
        assert_eq!(archivos.len(), 1);
    }

    #[test]
    fn lista_del_mas_nuevo_al_mas_viejo_y_no_repite_nombres() {
        let carpeta = tempfile::tempdir().unwrap();
        let (_, connection) = base_con_datos(carpeta.path());
        let destino = carpeta.path().join("respaldos");
        let clave = ClaveRecuperacion::generar();
        assert!(listar(&destino).unwrap().is_empty());
        assert!(!hay_respaldo_del_dia(&destino, ahora()).unwrap());

        let ayer = ahora() - chrono::Duration::days(1);
        crear(
            &connection,
            &destino,
            &clave,
            MotivoRespaldo::Diario,
            ayer,
            "1.0.0",
        )
        .unwrap();
        crear(
            &connection,
            &destino,
            &clave,
            MotivoRespaldo::Manual,
            ahora(),
            "1.0.0",
        )
        .unwrap();
        let repetido = crear(
            &connection,
            &destino,
            &clave,
            MotivoRespaldo::Manual,
            ahora(),
            "1.0.0",
        )
        .unwrap();
        fs::write(destino.join("otra-cosa.txt"), "x").unwrap();

        assert_eq!(
            repetido.nombre,
            "respaldo_2026-12-08_153015_manual_2.lattisrespaldo"
        );
        let lista = listar(&destino).unwrap();
        let nombres: Vec<_> = lista
            .iter()
            .map(|respaldo| respaldo.nombre.as_str())
            .collect();
        assert_eq!(
            nombres,
            [
                "respaldo_2026-12-08_153015_manual_2.lattisrespaldo",
                "respaldo_2026-12-08_153015_manual.lattisrespaldo",
                "respaldo_2026-12-07_153015_diario.lattisrespaldo",
            ]
        );
        assert!(hay_respaldo_del_dia(&destino, ahora()).unwrap());
    }

    #[test]
    fn rechaza_lo_que_no_es_un_respaldo() {
        let carpeta = tempfile::tempdir().unwrap();
        let clave = ClaveRecuperacion::generar();
        let texto = carpeta.path().join("texto.lattisrespaldo");
        fs::write(&texto, "no soy una base").unwrap();
        assert!(matches!(
            revisar(&texto, &clave),
            Err(RespaldoError::ClaveIncorrecta)
        ));
        assert!(matches!(
            revisar(&carpeta.path().join("no-existe"), &clave),
            Err(RespaldoError::Archivo(_))
        ));
        assert!(!carpeta.path().join("no-existe").exists());
    }

    #[test]
    fn interpreta_solo_los_nombres_propios() {
        assert!(parsear_nombre("respaldo_2026-12-08_153015_diario.lattisrespaldo").is_some());
        assert!(
            parsear_nombre("respaldo_2026-12-08_153015_antes-de-actualizar_3.lattisrespaldo")
                .is_some()
        );
        for nombre in [
            "respaldo_2026-12-08_153015_diario.lattisrespaldo.parcial",
            "respaldo_2026-12-08_153015_otro.lattisrespaldo",
            "respaldo_2026-12-08_153015_diario_x.lattisrespaldo",
            "respaldo_2026-13-08_153015_diario.lattisrespaldo",
            "copia_2026-12-08_153015_diario.lattisrespaldo",
        ] {
            assert!(parsear_nombre(nombre).is_none(), "{nombre}");
        }
    }
}
