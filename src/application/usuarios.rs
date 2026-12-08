//! Administración de usuarios desde la app: alta con clave temporal,
//! edición y clave temporal nueva. Quién puede qué lo decide el rol (ver
//! `domain::autorizacion`).

use crate::database::repositories::usuario_repository::SqliteUsuarioRepository;
use crate::models::usuario::{RolUsuario, Usuario};
use crate::services::autenticacion_service::UsuarioSesion;
use crate::services::error::UsuarioServiceError;
use crate::services::usuario_service::{CambiosUsuario, NuevoUsuario, UsuarioService};

use super::{AppCore, verificar_actor_activo};

/// Un usuario para la pantalla de administración (sin su contraseña).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct UsuarioResumen {
    pub id: i64,
    pub cedula: String,
    pub nombre: String,
    pub rol: RolUsuario,
    pub activo: bool,
    /// Todavía no cambió la clave temporal que se le dio.
    pub clave_temporal_pendiente: bool,
}

impl From<Usuario> for UsuarioResumen {
    fn from(usuario: Usuario) -> Self {
        Self {
            id: usuario.id,
            cedula: usuario.cedula,
            nombre: usuario.nombre,
            rol: usuario.rol,
            activo: usuario.activo,
            clave_temporal_pendiente: usuario.password_temporal_cacheada,
        }
    }
}

/// Un usuario recién creado y la clave temporal que hay que darle.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct UsuarioCreado {
    pub id: i64,
    pub clave_temporal: String,
}

impl AppCore {
    fn actor_para_usuarios(&self, actor: &UsuarioSesion) -> Result<Usuario, UsuarioServiceError> {
        verificar_actor_activo(&self.connection, actor)?
            .ok_or(UsuarioServiceError::OperacionNoAutorizada)
    }

    pub fn listar_usuarios(
        &self,
        actor: &UsuarioSesion,
    ) -> Result<Vec<UsuarioResumen>, UsuarioServiceError> {
        let actor = self.actor_para_usuarios(actor)?;
        let repository = SqliteUsuarioRepository::new(&self.connection);
        Ok(UsuarioService::new(&repository)
            .listar_para(&actor)?
            .into_iter()
            .map(UsuarioResumen::from)
            .collect())
    }

    pub fn crear_usuario(
        &self,
        actor: &UsuarioSesion,
        datos: NuevoUsuario,
    ) -> Result<UsuarioCreado, UsuarioServiceError> {
        let actor = self.actor_para_usuarios(actor)?;
        let repository = SqliteUsuarioRepository::new(&self.connection);
        let (id, clave_temporal) = UsuarioService::new(&repository).crear_usuario(&actor, datos)?;
        Ok(UsuarioCreado { id, clave_temporal })
    }

    pub fn editar_usuario(
        &self,
        actor: &UsuarioSesion,
        id: i64,
        cambios: CambiosUsuario,
    ) -> Result<(), UsuarioServiceError> {
        let actor = self.actor_para_usuarios(actor)?;
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).editar_usuario(&actor, id, cambios)
    }

    /// Devuelve la clave temporal nueva del usuario.
    pub fn restablecer_password_usuario(
        &self,
        actor: &UsuarioSesion,
        id: i64,
    ) -> Result<String, UsuarioServiceError> {
        let actor = self.actor_para_usuarios(actor)?;
        let repository = SqliteUsuarioRepository::new(&self.connection);
        UsuarioService::new(&repository).restablecer_password(&actor, id)
    }
}
