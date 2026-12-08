//! Cuántos respaldos se guardan (tabla `retencion_respaldos`,
//! `MIGRACION_67`): todos los de los últimos días con respaldo, y el más
//! nuevo de cada una de las últimas semanas y de cada uno de los últimos
//! meses. El respaldo más nuevo nunca se borra.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use chrono::{DateTime, Datelike, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use crate::database::error::DatabaseError;
use crate::tiempo::serializar_utc;

use super::{RespaldoEnCarpeta, RespaldoError, listar};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Retencion {
    /// Días con respaldo de los que se guarda todo.
    pub diarios: u32,
    /// Semanas de las que se guarda el respaldo más nuevo.
    pub semanales: u32,
    /// Meses de los que se guarda el respaldo más nuevo.
    pub mensuales: u32,
}

impl Retencion {
    pub const MAX_DIARIOS: u32 = 90;
    pub const MAX_SEMANALES: u32 = 104;
    pub const MAX_MENSUALES: u32 = 120;
    pub const POR_DEFECTO: Self = Self {
        diarios: 7,
        semanales: 4,
        mensuales: 12,
    };

    pub const fn es_valida(self) -> bool {
        self.diarios >= 1
            && self.diarios <= Self::MAX_DIARIOS
            && self.semanales <= Self::MAX_SEMANALES
            && self.mensuales <= Self::MAX_MENSUALES
    }
}

/// La retención que dejó Root (o la de fábrica).
pub fn retencion(connection: &Connection) -> Result<Retencion, DatabaseError> {
    let fila: Option<(i64, i64, i64)> = connection
        .query_row(
            "SELECT diarios, semanales, mensuales FROM retencion_respaldos WHERE id = 1",
            [],
            |fila| Ok((fila.get(0)?, fila.get(1)?, fila.get(2)?)),
        )
        .optional()?;
    let Some((diarios, semanales, mensuales)) = fila else {
        return Ok(Retencion::POR_DEFECTO);
    };
    let leida = (|| {
        Some(Retencion {
            diarios: u32::try_from(diarios).ok()?,
            semanales: u32::try_from(semanales).ok()?,
            mensuales: u32::try_from(mensuales).ok()?,
        })
    })();
    Ok(leida
        .filter(|retencion| retencion.es_valida())
        .unwrap_or(Retencion::POR_DEFECTO))
}

pub fn establecer_retencion(
    connection: &Connection,
    retencion: Retencion,
    ahora: DateTime<Utc>,
    usuario_nombre: &str,
) -> Result<(), RespaldoError> {
    if !retencion.es_valida() {
        return Err(RespaldoError::RetencionInvalida);
    }
    connection.execute(
        "INSERT INTO retencion_respaldos (id, diarios, semanales, mensuales, cambiada_en, cambiada_por)
         VALUES (1, ?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET
             diarios = excluded.diarios,
             semanales = excluded.semanales,
             mensuales = excluded.mensuales,
             cambiada_en = excluded.cambiada_en,
             cambiada_por = excluded.cambiada_por",
        params![
            retencion.diarios,
            retencion.semanales,
            retencion.mensuales,
            serializar_utc(ahora),
            usuario_nombre
        ],
    )?;
    Ok(())
}

/// Borra de `carpeta` los respaldos que `retencion` ya no guarda y devuelve
/// sus nombres. Sólo toca archivos con nombre de respaldo.
pub fn aplicar_retencion(carpeta: &Path, retencion: Retencion) -> io::Result<Vec<String>> {
    let respaldos = listar(carpeta)?;
    let mut borrados = Vec::new();
    for indice in a_borrar(&respaldos, retencion) {
        let respaldo = &respaldos[indice];
        fs::remove_file(&respaldo.ruta)?;
        borrados.push(respaldo.nombre.clone());
    }
    Ok(borrados)
}

/// Índices de `respaldos` (del más nuevo al más viejo, como los da
/// `listar`) que no se guardan.
fn a_borrar(respaldos: &[RespaldoEnCarpeta], retencion: Retencion) -> Vec<usize> {
    let mut guardar = HashSet::new();
    if respaldos.is_empty() {
        return Vec::new();
    }
    guardar.insert(0);

    let mut dias = Vec::new();
    let mut semanas = Vec::new();
    let mut meses = Vec::new();
    for (indice, respaldo) in respaldos.iter().enumerate() {
        let fecha = respaldo.fecha.date();
        if !dias.contains(&fecha) {
            dias.push(fecha);
        }
        if dias.len() <= tope(retencion.diarios) && dias.last() == Some(&fecha) {
            guardar.insert(indice);
        }
        // El primero que aparece de cada semana y de cada mes es el más nuevo.
        let semana = (fecha.iso_week().year(), fecha.iso_week().week());
        if !semanas.contains(&semana) {
            semanas.push(semana);
            if semanas.len() <= tope(retencion.semanales) {
                guardar.insert(indice);
            }
        }
        let mes = (fecha.year(), fecha.month());
        if !meses.contains(&mes) {
            meses.push(mes);
            if meses.len() <= tope(retencion.mensuales) {
                guardar.insert(indice);
            }
        }
    }
    (0..respaldos.len())
        .filter(|indice| !guardar.contains(indice))
        .collect()
}

fn tope(cantidad: u32) -> usize {
    usize::try_from(cantidad).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::{NaiveDate, NaiveDateTime};

    use super::*;
    use crate::database::schema::initialize_database;
    use crate::respaldos::MotivoRespaldo;

    fn respaldo(fecha: NaiveDateTime) -> RespaldoEnCarpeta {
        RespaldoEnCarpeta {
            nombre: fecha.to_string(),
            ruta: PathBuf::new(),
            fecha,
            motivo: MotivoRespaldo::Diario,
            bytes: 1,
        }
    }

    fn dia(año: i32, mes: u32, dia: u32, hora: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(año, mes, dia)
            .unwrap()
            .and_hms_opt(hora, 0, 0)
            .unwrap()
    }

    #[test]
    fn guarda_los_dias_recientes_completos_y_lo_mas_nuevo_de_semanas_y_meses() {
        // Del más nuevo al más viejo: 3 del 8 de diciembre, 1 del 7, 1 del 1,
        // 1 del 20 de noviembre y 1 del 5 de octubre.
        let respaldos: Vec<_> = [
            dia(2026, 12, 8, 18),
            dia(2026, 12, 8, 12),
            dia(2026, 12, 8, 7),
            dia(2026, 12, 7, 7),
            dia(2026, 12, 1, 7),
            dia(2026, 11, 20, 7),
            dia(2026, 10, 5, 7),
        ]
        .into_iter()
        .map(respaldo)
        .collect();

        let retencion = Retencion {
            diarios: 2,
            semanales: 1,
            mensuales: 2,
        };
        // Días: el 8 y el 7 completos. Semana: la del 8 (ya guardado).
        // Meses: diciembre (el del 8) y noviembre (el del 20).
        assert_eq!(a_borrar(&respaldos, retencion), [4, 6]);

        let minima = Retencion {
            diarios: 1,
            semanales: 0,
            mensuales: 0,
        };
        assert_eq!(a_borrar(&respaldos, minima), [3, 4, 5, 6]);
        assert!(a_borrar(&[], minima).is_empty());
    }

    #[test]
    fn la_retencion_arranca_de_fabrica_y_se_ajusta_dentro_de_los_limites() {
        let connection = Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        assert_eq!(retencion(&connection).unwrap(), Retencion::POR_DEFECTO);

        let nueva = Retencion {
            diarios: 14,
            semanales: 8,
            mensuales: 24,
        };
        let ahora = DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap();
        establecer_retencion(&connection, nueva, ahora, "ROOT").unwrap();
        assert_eq!(retencion(&connection).unwrap(), nueva);

        for invalida in [
            Retencion {
                diarios: 0,
                ..nueva
            },
            Retencion {
                diarios: Retencion::MAX_DIARIOS + 1,
                ..nueva
            },
            Retencion {
                semanales: Retencion::MAX_SEMANALES + 1,
                ..nueva
            },
            Retencion {
                mensuales: Retencion::MAX_MENSUALES + 1,
                ..nueva
            },
        ] {
            assert!(matches!(
                establecer_retencion(&connection, invalida, ahora, "ROOT"),
                Err(RespaldoError::RetencionInvalida)
            ));
        }
        assert_eq!(retencion(&connection).unwrap(), nueva);
    }
}
