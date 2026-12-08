//! Funciones que Root enciende o apaga (tabla `funciones`, `MIGRACION_66`).

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use crate::database::error::DatabaseError;
use crate::domain::acceso::ReglasAcceso;
use crate::tiempo::{parsear_utc, serializar_utc};

/// Las funciones que existen. La clave de cada una es fija y vive acá.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Funcion {
    /// Marcar a un contratista "sin acceso" para que no entre.
    BloqueoPorAcceso,
}

impl Funcion {
    pub const fn clave(self) -> &'static str {
        match self {
            Self::BloqueoPorAcceso => "bloqueo_por_acceso",
        }
    }

    pub fn desde_clave(clave: &str) -> Option<Self> {
        match clave {
            "bloqueo_por_acceso" => Some(Self::BloqueoPorAcceso),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EstadoFuncion {
    pub funcion: Funcion,
    pub activa: bool,
    /// Último cambio; `None` si nadie la tocó desde que se creó.
    pub cambiada_en: Option<DateTime<Utc>>,
    pub cambiada_por: Option<String>,
}

pub fn activa(connection: &Connection, funcion: Funcion) -> Result<bool, DatabaseError> {
    let activa: Option<i64> = connection
        .query_row(
            "SELECT activa FROM funciones WHERE clave = ?1",
            [funcion.clave()],
            |fila| fila.get(0),
        )
        .optional()?;
    // Sin fila (no debería pasar: la migración la crea) cuenta como apagada.
    Ok(activa == Some(1))
}

/// Las reglas de acceso opcionales según lo que dejó Root.
pub fn reglas_acceso(connection: &Connection) -> Result<ReglasAcceso, DatabaseError> {
    Ok(ReglasAcceso {
        bloqueo_por_acceso: activa(connection, Funcion::BloqueoPorAcceso)?,
    })
}

pub fn listar(connection: &Connection) -> Result<Vec<EstadoFuncion>, DatabaseError> {
    let mut statement = connection
        .prepare("SELECT clave, activa, cambiada_en, cambiada_por FROM funciones ORDER BY clave")?;
    let filas = statement
        .query_map([], |fila| {
            Ok((
                fila.get::<_, String>(0)?,
                fila.get::<_, i64>(1)? != 0,
                fila.get::<_, Option<String>>(2)?,
                fila.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut funciones = Vec::with_capacity(filas.len());
    for (clave, activa, cambiada_en, cambiada_por) in filas {
        // Una clave que esta versión no conoce (base de una versión más
        // nueva) no se muestra: no sabríamos qué hace.
        let Some(funcion) = Funcion::desde_clave(&clave) else {
            continue;
        };
        let cambiada_en = cambiada_en
            .map(|texto| {
                parsear_utc(&texto).map_err(|error| DatabaseError::FechaCorrupta(error.to_string()))
            })
            .transpose()?;
        funciones.push(EstadoFuncion {
            funcion,
            activa,
            cambiada_en,
            cambiada_por,
        });
    }
    Ok(funciones)
}

pub fn establecer(
    connection: &Connection,
    funcion: Funcion,
    activa: bool,
    ahora: DateTime<Utc>,
    usuario_nombre: &str,
) -> Result<(), DatabaseError> {
    connection.execute(
        "INSERT INTO funciones (clave, activa, cambiada_en, cambiada_por)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (clave) DO UPDATE SET
             activa = excluded.activa,
             cambiada_en = excluded.cambiada_en,
             cambiada_por = excluded.cambiada_por",
        params![
            funcion.clave(),
            i64::from(activa),
            serializar_utc(ahora),
            usuario_nombre
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::initialize_database;

    fn conexion() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
    }

    #[test]
    fn el_bloqueo_por_acceso_arranca_apagado_y_sin_cambios() {
        let connection = conexion();
        assert!(!reglas_acceso(&connection).unwrap().bloqueo_por_acceso);
        let lista = listar(&connection).unwrap();
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].funcion, Funcion::BloqueoPorAcceso);
        assert!(!lista[0].activa);
        assert_eq!(lista[0].cambiada_por, None);
    }

    #[test]
    fn establecer_guarda_el_estado_y_quien_lo_cambio() {
        let connection = conexion();
        let ahora = parsear_utc("2026-12-08T15:00:00Z").unwrap();
        establecer(&connection, Funcion::BloqueoPorAcceso, true, ahora, "ROOT").unwrap();

        assert!(reglas_acceso(&connection).unwrap().bloqueo_por_acceso);
        let lista = listar(&connection).unwrap();
        assert!(lista[0].activa);
        assert_eq!(lista[0].cambiada_en, Some(ahora));
        assert_eq!(lista[0].cambiada_por.as_deref(), Some("ROOT"));
    }
}
