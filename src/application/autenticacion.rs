//! Arranque (configuración inicial / ROOT inicial) y autenticación.

use crate::database::repositories::usuario_repository::SqliteUsuarioRepository;
use crate::services::autenticacion_service::{
    AutenticacionService, CandidatoAutenticacion, UsuarioSesion,
};
use crate::services::error::{AutenticacionError, UsuarioServiceError};
use crate::services::usuario_service::{CrearRootInicialInput, UsuarioService};

use super::AppCore;

impl AppCore {
    pub fn requiere_configuracion_inicial(&self) -> Result<bool, UsuarioServiceError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).requiere_configuracion_inicial()
    }

    pub fn crear_root_inicial(
        &self,
        input: CrearRootInicialInput,
    ) -> Result<i64, UsuarioServiceError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).crear_root_inicial(input)
    }

    pub fn validar_datos_para_root_inicial(
        &self,
        input: &CrearRootInicialInput,
    ) -> Result<(), UsuarioServiceError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).validar_datos_para_root_inicial(input)
    }

    pub fn crear_root_inicial_con_hash(
        &self,
        input: CrearRootInicialInput,
        password_hash: String,
    ) -> Result<i64, UsuarioServiceError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).crear_root_inicial_con_hash(input, password_hash)
    }

    /// Cambio de la propia contraseña de quien tiene la sesión (ver
    /// `UsuarioService::cambiar_password`).
    pub fn cambiar_password(
        &self,
        actor: &UsuarioSesion,
        actual: &str,
        nueva: &str,
    ) -> Result<(), UsuarioServiceError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).cambiar_password(actor.id, actual, nueva)
    }

    pub fn autenticar(
        &self,
        cedula: &str,
        password: &str,
    ) -> Result<UsuarioSesion, AutenticacionError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        AutenticacionService::new(&repository).autenticar(cedula, password)
    }

    /// Ver `AutenticacionService::autenticar_con_estado` -- para un login
    /// LOCAL (mobile: `Nucleo::autenticar`) que
    /// necesita saber si debe exigir el cambio de contraseña, en vez de
    /// asumir siempre que no (hallazgo de auditoría 2026-09-24,
    /// MV-01/DF-03).
    pub fn autenticar_con_estado(
        &self,
        cedula: &str,
        password: &str,
    ) -> Result<(UsuarioSesion, bool), AutenticacionError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        AutenticacionService::new(&repository).autenticar_con_estado(cedula, password)
    }

    /// Resuelve la cédula sin verificar todavía la contraseña — rápido, sólo `SQLite`. Permite
    /// correr la verificación de Argon2 (lenta) en un hilo aparte sin compartir la conexión.
    pub fn buscar_candidato_autenticacion(
        &self,
        cedula: &str,
    ) -> Result<CandidatoAutenticacion, AutenticacionError> {
        let repository = SqliteUsuarioRepository::new(&self.connection);
        AutenticacionService::new(&repository).buscar_candidato(cedula)
    }
}
