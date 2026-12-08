//! Recuperar el acceso de un Root que olvidó su contraseña. No pide sesión:
//! la llama la herramienta de línea de comandos del escritorio, que antes
//! exige la clave de recuperación de los respaldos (el papel del cliente) y
//! la app cerrada. Acá sólo se hace el cambio y se deja constancia.

use crate::database::error::DatabaseError;
use crate::database::queries::recuperacion_root::{self, UsuarioRoot};
use crate::services::error::PasswordError;
use crate::services::password::{generar_clave_temporal, generar_hash};

use super::AppCore;

#[derive(Debug, thiserror::Error)]
pub enum RecuperacionRootError {
    #[error("No se pudo generar la clave temporal")]
    Password(#[from] PasswordError),
    #[error("Error de la base de datos: {0}")]
    Database(#[from] DatabaseError),
}

impl AppCore {
    pub fn usuarios_root(&self) -> Result<Vec<UsuarioRoot>, DatabaseError> {
        recuperacion_root::usuarios_root(&self.connection)
    }

    /// Da a `root` una clave temporal (debe cambiarla al entrar), lo
    /// reactiva si estaba inactivo y anota en auditoría `origen` (desde
    /// dónde y quién). Devuelve la clave temporal.
    pub fn recuperar_acceso_root(
        &self,
        root: &UsuarioRoot,
        origen: &str,
    ) -> Result<String, RecuperacionRootError> {
        let clave = generar_clave_temporal();
        let hash = generar_hash(&clave)?;
        recuperacion_root::recuperar(
            &self.connection,
            root,
            &hash,
            self.reloj.ahora_utc(),
            origen,
        )?;
        Ok(clave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::initialize_database;
    use crate::services::password::verificar_password;

    #[test]
    fn da_clave_temporal_reactiva_y_deja_constancia() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO usuarios(id,cedula,nombre,password_hash,rol,activo) VALUES
                    (1,'R1','ROOT UNO','hash','ROOT',0),
                    (2,'A1','ADMIN','hash','ADMINISTRADOR',1);",
            )
            .unwrap();
        let core = AppCore::new(connection);

        let roots = core.usuarios_root().unwrap();
        assert_eq!(roots.len(), 1);
        assert!(!roots[0].activo);

        let clave = core
            .recuperar_acceso_root(&roots[0], "línea de comandos, usuario de Windows PRUEBA")
            .unwrap();

        let (hash, activo, temporal): (String, i64, i64) = core
            .connection
            .query_row(
                "SELECT password_hash, activo, password_temporal_cacheada FROM usuarios WHERE id = 1",
                [],
                |fila| Ok((fila.get(0)?, fila.get(1)?, fila.get(2)?)),
            )
            .unwrap();
        assert!(verificar_password(&clave, &hash).unwrap());
        assert_eq!((activo, temporal), (1, 1));
        let (campo, valor): (String, String) = core
            .connection
            .query_row(
                "SELECT campo, valor_nuevo FROM auditoria_cambios WHERE entidad_id = 1",
                [],
                |fila| Ok((fila.get(0)?, fila.get(1)?)),
            )
            .unwrap();
        assert_eq!(campo, recuperacion_root::CAMPO_AUDITORIA);
        assert!(valor.contains("PRUEBA"));
    }

    #[test]
    fn no_toca_a_quien_no_es_root() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO usuarios(id,cedula,nombre,password_hash,rol,activo) VALUES
                    (2,'A1','ADMIN','hash','ADMINISTRADOR',1);",
            )
            .unwrap();
        let core = AppCore::new(connection);
        let falso = UsuarioRoot {
            id: 2,
            cedula: "A1".into(),
            nombre: "ADMIN".into(),
            activo: true,
        };
        assert!(core.recuperar_acceso_root(&falso, "prueba").is_err());
    }
}
