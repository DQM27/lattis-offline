//! Funciones que Root enciende o apaga (ver `queries::funciones`). Leerlas
//! no autoriza nada (las pantallas necesitan saber qué mostrar); cambiarlas
//! es sólo de Root.

use crate::database::error::DatabaseError;
use crate::database::queries::funciones::{self, EstadoFuncion, Funcion};
use crate::domain::autorizacion::Operacion;
use crate::services::autenticacion_service::UsuarioSesion;

use super::{AppCore, verificar_actor_activo};

#[derive(Debug, thiserror::Error)]
pub enum FuncionesError {
    #[error("Sólo Root puede encender o apagar funciones")]
    OperacionNoAutorizada,
    #[error("No se pudo guardar la función: {0}")]
    Database(#[from] DatabaseError),
}

impl AppCore {
    pub fn funciones(&self) -> Result<Vec<EstadoFuncion>, DatabaseError> {
        funciones::listar(&self.connection)
    }

    pub fn funcion_activa(&self, funcion: Funcion) -> Result<bool, DatabaseError> {
        funciones::activa(&self.connection, funcion)
    }

    pub fn establecer_funcion(
        &self,
        actor: &UsuarioSesion,
        funcion: Funcion,
        activa: bool,
    ) -> Result<(), FuncionesError> {
        // Un solo UPDATE: no hace falta transacción propia.
        let usuario = verificar_actor_activo(&self.connection, actor)?
            .filter(|actual| actual.rol.puede(Operacion::GestionarFunciones))
            .ok_or(FuncionesError::OperacionNoAutorizada)?;
        funciones::establecer(
            &self.connection,
            funcion,
            activa,
            self.reloj.ahora_utc(),
            &usuario.nombre,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::initialize_database;
    use crate::models::usuario::RolUsuario;

    fn nucleo() -> AppCore {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO usuarios(id,cedula,nombre,password_hash,rol,activo) VALUES
                    (1,'R1','ROOT','hash','ROOT',1),
                    (2,'A1','ADMIN','hash','ADMINISTRADOR',1);",
            )
            .unwrap();
        AppCore::new(connection)
    }

    fn sesion(id: i64, rol: RolUsuario) -> UsuarioSesion {
        UsuarioSesion {
            id,
            cedula: if id == 1 { "R1" } else { "A1" }.into(),
            nombre: if id == 1 { "ROOT" } else { "ADMIN" }.into(),
            rol,
        }
    }

    #[test]
    fn solo_root_cambia_una_funcion() {
        let core = nucleo();
        assert!(matches!(
            core.establecer_funcion(
                &sesion(2, RolUsuario::Administrador),
                Funcion::BloqueoPorAcceso,
                true
            ),
            Err(FuncionesError::OperacionNoAutorizada)
        ));
        assert!(!core.funcion_activa(Funcion::BloqueoPorAcceso).unwrap());

        core.establecer_funcion(
            &sesion(1, RolUsuario::Root),
            Funcion::BloqueoPorAcceso,
            true,
        )
        .unwrap();
        assert!(core.funcion_activa(Funcion::BloqueoPorAcceso).unwrap());
        assert_eq!(
            core.funciones().unwrap()[0].cambiada_por.as_deref(),
            Some("ROOT")
        );
    }
}
