//! Carnés PRAIND en la base local (migración 64): la ruta del carné de cada
//! contratista (`contratistas.praind_foto`) y la imagen
//! (`carnes_praind_guardados`).
//!
//! Lattis Offline no tiene otra copia: la imagen vive sólo acá, dentro de la
//! base cifrada, y se carga desde un archivo de este equipo. Por eso no hay
//! tope ni se borra un carné por falta de uso; sólo se reemplaza cuando se
//! carga uno nuevo para el mismo contratista.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use crate::tiempo::serializar_utc;

/// Tope de la imagen de un carné. Una foto de teléfono en JPEG ronda 1-3 MB.
pub const MAXIMO_BYTES_CARNE: usize = 8 * 1024 * 1024;

/// Lo que la pantalla de detalles necesita saber del carné de un contratista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarneDeContratista {
    /// Ruta del carné vigente; `None` si no tiene.
    pub clave: Option<String>,
    /// Si la imagen está en la base. Una ficha migrada puede traer la ruta
    /// sin la imagen (el carné nunca se abrió en el equipo de origen).
    pub guardado: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarneGuardado {
    pub tipo_mime: String,
    pub bytes: Vec<u8>,
}

/// Resultado de cargar un carné desde un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarneCargado {
    pub clave: String,
    pub tipo_mime: &'static str,
    pub bytes: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ErrorCargaCarne {
    #[error("el contratista no existe")]
    ContratistaInexistente,
    #[error("el archivo está vacío")]
    Vacio,
    #[error("el archivo pasa de {MAXIMO_BYTES_CARNE} bytes")]
    MuyGrande,
    #[error("el archivo no es una imagen PNG ni JPEG")]
    FormatoNoAdmitido,
    #[error(transparent)]
    Base(#[from] rusqlite::Error),
}

pub fn carne_de_contratista(
    connection: &Connection,
    contratista_id: i64,
) -> rusqlite::Result<Option<CarneDeContratista>> {
    connection
        .query_row(
            "SELECT c.praind_foto,
                    EXISTS (SELECT 1 FROM carnes_praind_guardados g WHERE g.clave = c.praind_foto)
             FROM contratistas c WHERE c.id = ?1",
            params![contratista_id],
            |fila| {
                Ok(CarneDeContratista {
                    clave: fila.get(0)?,
                    guardado: fila.get(1)?,
                })
            },
        )
        .optional()
}

/// Devuelve el carné guardado y anota que se volvió a abrir.
pub fn abrir_guardado(
    connection: &Connection,
    clave: &str,
    ahora: &str,
) -> rusqlite::Result<Option<CarneGuardado>> {
    let carne = connection
        .query_row(
            "SELECT tipo_mime, bytes FROM carnes_praind_guardados WHERE clave = ?1",
            params![clave],
            |fila| {
                Ok(CarneGuardado {
                    tipo_mime: fila.get(0)?,
                    bytes: fila.get(1)?,
                })
            },
        )
        .optional()?;
    if carne.is_some() {
        connection.execute(
            "UPDATE carnes_praind_guardados SET abierto_en = ?2 WHERE clave = ?1",
            params![clave, ahora],
        )?;
    }
    Ok(carne)
}

/// Tipo de la imagen según sus primeros bytes, sin fiarse de la extensión
/// del archivo. Sólo PNG y JPEG, lo que muestra la pantalla de detalles.
pub fn tipo_mime_de_imagen(bytes: &[u8]) -> Option<&'static str> {
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];
    if bytes.starts_with(PNG) {
        Some("image/png")
    } else if bytes.starts_with(JPEG) {
        Some("image/jpeg")
    } else {
        None
    }
}

/// Guarda `bytes` como el carné de `contratista_id`, en una sola
/// transacción: la imagen nueva, la ruta en la ficha y el carné anterior
/// del mismo contratista fuera. La ruta (`local/<id>/<milisegundos>.<ext>`)
/// cambia en cada carga, así una pantalla abierta nunca muestra el viejo.
pub fn cargar_desde_archivo(
    connection: &Connection,
    contratista_id: i64,
    bytes: &[u8],
    ahora: DateTime<Utc>,
) -> Result<CarneCargado, ErrorCargaCarne> {
    if bytes.is_empty() {
        return Err(ErrorCargaCarne::Vacio);
    }
    if bytes.len() > MAXIMO_BYTES_CARNE {
        return Err(ErrorCargaCarne::MuyGrande);
    }
    let tipo_mime = tipo_mime_de_imagen(bytes).ok_or(ErrorCargaCarne::FormatoNoAdmitido)?;
    let extension = if tipo_mime == "image/png" {
        "png"
    } else {
        "jpg"
    };
    let carpeta = format!("local/{contratista_id}");
    let clave = format!("{carpeta}/{}.{extension}", ahora.timestamp_millis());

    let transaction = connection.unchecked_transaction()?;
    let anotadas = transaction.execute(
        "UPDATE contratistas SET praind_foto = ?2 WHERE id = ?1",
        params![contratista_id, clave],
    )?;
    if anotadas == 0 {
        return Err(ErrorCargaCarne::ContratistaInexistente);
    }
    transaction.execute(
        "DELETE FROM carnes_praind_guardados
         WHERE substr(clave, 1, length(?1) + 1) = ?1 || '/' AND clave <> ?2",
        params![carpeta, clave],
    )?;
    transaction.execute(
        "INSERT INTO carnes_praind_guardados (clave, tipo_mime, bytes, abierto_en)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(clave) DO UPDATE SET
             tipo_mime = excluded.tipo_mime,
             bytes = excluded.bytes,
             abierto_en = excluded.abierto_en",
        params![clave, tipo_mime, bytes, serializar_utc(ahora)],
    )?;
    transaction.commit()?;
    Ok(CarneCargado {
        clave,
        tipo_mime,
        bytes: bytes.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::initialize_database;
    use chrono::TimeZone;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', 1, 2];
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 3];

    fn base_con_contratistas() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO empresas (id, nombre) VALUES (1, 'Brisas');
                 INSERT INTO contratistas (
                     id, cedula, nombre, empresa_id, tipo_ingreso, es_personal_ruta, tiene_acceso,
                     fecha_vencimiento_praind
                 ) VALUES (1, '101110111', 'ANA MORA', 1, 'PRAIND', 0, 1, '2027-12-31'),
                          (2, '202220222', 'LUIS SOTO', 1, 'PRAIND', 0, 1, '2027-12-31');",
            )
            .unwrap();
        connection
    }

    fn hora(segundo: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 7, 10, 0, segundo).unwrap()
    }

    fn cuantos(connection: &Connection) -> i64 {
        connection
            .query_row("SELECT count(*) FROM carnes_praind_guardados", [], |f| {
                f.get(0)
            })
            .unwrap()
    }

    #[test]
    fn reconoce_png_y_jpeg_por_sus_primeros_bytes() {
        assert_eq!(tipo_mime_de_imagen(PNG), Some("image/png"));
        assert_eq!(tipo_mime_de_imagen(JPEG), Some("image/jpeg"));
        assert_eq!(tipo_mime_de_imagen(b"%PDF-1.7"), None);
        assert_eq!(tipo_mime_de_imagen(&[]), None);
    }

    #[test]
    fn carga_anota_la_ruta_y_se_puede_abrir() {
        let connection = base_con_contratistas();
        let cargado = cargar_desde_archivo(&connection, 1, PNG, hora(0)).unwrap();
        assert_eq!(cargado.tipo_mime, "image/png");
        assert!(cargado.clave.starts_with("local/1/"));

        let estado = carne_de_contratista(&connection, 1).unwrap().unwrap();
        assert_eq!(estado.clave.as_deref(), Some(cargado.clave.as_str()));
        assert!(estado.guardado);
        let abierto = abrir_guardado(&connection, &cargado.clave, "x")
            .unwrap()
            .unwrap();
        assert_eq!(abierto.bytes, PNG);
    }

    #[test]
    fn un_carne_nuevo_reemplaza_al_anterior_del_mismo_contratista() {
        let connection = base_con_contratistas();
        let viejo = cargar_desde_archivo(&connection, 1, PNG, hora(0)).unwrap();
        let otro = cargar_desde_archivo(&connection, 2, PNG, hora(1)).unwrap();
        let nuevo = cargar_desde_archivo(&connection, 1, JPEG, hora(2)).unwrap();

        assert!(
            abrir_guardado(&connection, &viejo.clave, "x")
                .unwrap()
                .is_none()
        );
        assert!(
            abrir_guardado(&connection, &nuevo.clave, "x")
                .unwrap()
                .is_some()
        );
        assert!(
            abrir_guardado(&connection, &otro.clave, "x")
                .unwrap()
                .is_some(),
            "el de otro contratista no se toca"
        );
        assert_eq!(cuantos(&connection), 2);
    }

    #[test]
    fn rechaza_lo_que_no_es_una_imagen_admitida_sin_guardar_nada() {
        let connection = base_con_contratistas();
        assert!(matches!(
            cargar_desde_archivo(&connection, 1, &[], hora(0)),
            Err(ErrorCargaCarne::Vacio)
        ));
        assert!(matches!(
            cargar_desde_archivo(&connection, 1, b"%PDF-1.7", hora(0)),
            Err(ErrorCargaCarne::FormatoNoAdmitido)
        ));
        let grande = [PNG, &vec![0; MAXIMO_BYTES_CARNE]].concat();
        assert!(matches!(
            cargar_desde_archivo(&connection, 1, &grande, hora(0)),
            Err(ErrorCargaCarne::MuyGrande)
        ));
        assert!(matches!(
            cargar_desde_archivo(&connection, 99, PNG, hora(0)),
            Err(ErrorCargaCarne::ContratistaInexistente)
        ));
        assert_eq!(cuantos(&connection), 0);
        let estado = carne_de_contratista(&connection, 1).unwrap().unwrap();
        assert_eq!(estado.clave, None);
    }
}
