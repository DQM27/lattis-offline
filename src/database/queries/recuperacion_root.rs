//! Recuperar el acceso de un Root desde la línea de comandos (ver
//! `AppCore::recuperar_acceso_root`): clave temporal, reactivación y la fila
//! de auditoría, juntas o nada.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};

use crate::database::error::DatabaseError;
use crate::database::queries::auditoria::{AuditoriaWriter, EntidadAuditada, SqliteAuditoria};

/// Un usuario Root, para elegir a cuál recuperar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsuarioRoot {
    pub id: i64,
    pub cedula: String,
    pub nombre: String,
    pub activo: bool,
}

/// Campo de auditoría de la recuperación.
pub const CAMPO_AUDITORIA: &str = "acceso_root_recuperado";

pub fn usuarios_root(connection: &Connection) -> Result<Vec<UsuarioRoot>, DatabaseError> {
    let mut statement = connection.prepare(
        "SELECT id, cedula, nombre, activo FROM usuarios WHERE rol = 'ROOT' ORDER BY nombre, id",
    )?;
    let filas = statement
        .query_map([], |fila| {
            Ok(UsuarioRoot {
                id: fila.get(0)?,
                cedula: fila.get(1)?,
                nombre: fila.get(2)?,
                activo: fila.get::<_, i64>(3)? != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(filas)
}

/// Deja a `root` con la clave temporal de `password_hash` (debe cambiarla
/// al entrar), activo, y anota en auditoría quién y desde dónde.
pub fn recuperar(
    connection: &Connection,
    root: &UsuarioRoot,
    password_hash: &str,
    ahora: DateTime<Utc>,
    origen: &str,
) -> Result<(), DatabaseError> {
    let transaction = connection.unchecked_transaction()?;
    let filas = transaction.execute(
        "UPDATE usuarios
         SET password_hash = ?1, password_hash_confirmado_en = NULL,
             password_temporal_cacheada = 1, activo = 1
         WHERE id = ?2 AND rol = 'ROOT'",
        params![password_hash, root.id],
    )?;
    if filas == 0 {
        return Err(DatabaseError::UsuarioNoEncontrado);
    }
    SqliteAuditoria::new(&transaction).registrar_cambio(
        ahora,
        root.id,
        &root.nombre,
        EntidadAuditada::Usuario,
        root.id,
        &root.nombre,
        CAMPO_AUDITORIA,
        None,
        Some(origen),
    )?;
    transaction.commit()?;
    Ok(())
}
