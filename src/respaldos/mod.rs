//! Respaldos locales cifrados de la base.
//!
//! Un respaldo es una copia completa de la base (`VACUUM INTO`) cifrada con
//! la **clave de recuperación** ([`ClaveRecuperacion`]), no con la clave de
//! este equipo: la de este equipo vive protegida por Windows y se pierde con
//! él, mientras que la de recuperación la anota el cliente en papel y sirve
//! para abrir el respaldo en cualquier otro equipo.
//!
//! Cada respaldo se revisa apenas se escribe (abre con la clave, pasa
//! `integrity_check`) y sólo entonces toma su nombre definitivo
//! (`respaldo_AAAA-MM-DD_HHMMSS_<motivo>.lattisrespaldo`); una copia a medias
//! nunca aparece en la lista. Restaurar se hace en dos tiempos: se prepara la
//! base restaurada al lado de la actual ([`preparar_restauracion`]) y se
//! cambia por la actual al arrancar, antes de abrirla
//! ([`aplicar_restauracion_pendiente`]).

mod archivo;
mod clave;
mod restauracion;
mod retencion;

use std::io;

use crate::database::error::DatabaseError;
use crate::database::schema::SchemaError;

pub use archivo::{
    EXTENSION, InfoRespaldo, MotivoRespaldo, RespaldoEnCarpeta, crear, hay_respaldo_del_dia,
    listar, revisar,
};
pub use clave::ClaveRecuperacion;
pub use restauracion::{aplicar_restauracion_pendiente, preparar_restauracion};
pub use retencion::{Retencion, aplicar_retencion, establecer_retencion, retencion};

#[derive(Debug, thiserror::Error)]
pub enum RespaldoError {
    #[error("Sólo Root administra los respaldos")]
    OperacionNoAutorizada,
    #[error(
        "La clave de recuperación no es válida: son 24 letras y números (pueden ir con guiones)"
    )]
    ClaveInvalida,
    #[error("El respaldo no abre con esa clave de recuperación")]
    ClaveIncorrecta,
    #[error("El archivo no es un respaldo de Lattis")]
    NoEsRespaldo,
    #[error(
        "El respaldo es de una versión más nueva de Lattis (esquema {esquema}); actualice la app antes de restaurarlo"
    )]
    VersionMasNueva { esquema: i64 },
    #[error("El respaldo está dañado: {0}")]
    Danado(String),
    #[error(
        "La retención no es válida: diarios de 1 a {max_diarios}, semanales de 0 a {max_semanales} y mensuales de 0 a {max_mensuales}",
        max_diarios = Retencion::MAX_DIARIOS,
        max_semanales = Retencion::MAX_SEMANALES,
        max_mensuales = Retencion::MAX_MENSUALES
    )]
    RetencionInvalida,
    #[error("No se pudo leer o escribir el archivo: {0}")]
    Archivo(#[from] io::Error),
    #[error("Error de la base de datos: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Schema(#[from] SchemaError),
    #[error(transparent)]
    Database(#[from] DatabaseError),
}
