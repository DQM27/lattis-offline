//! Administración de usuarios: alta con clave temporal, edición y clave
//! temporal nueva. El núcleo decide quién puede qué según el rol.

use control_acceso::application::{UsuarioCreado, UsuarioResumen};
use control_acceso::mensajes::mensaje_usuario;
use control_acceso::models::usuario::RolUsuario;
use control_acceso::services::usuario_service::{CambiosUsuario, NuevoUsuario};

use crate::estado::GuiState;

#[tauri::command(async)]
pub fn listar_usuarios(state: tauri::State<GuiState>) -> Result<Vec<UsuarioResumen>, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .listar_usuarios(&sesion)
        .map_err(mensaje_usuario)
}

/// Devuelve la clave temporal que hay que darle a la persona: sólo se ve acá.
#[tauri::command(async)]
pub fn crear_usuario(
    cedula: String,
    nombre: String,
    rol: RolUsuario,
    state: tauri::State<GuiState>,
) -> Result<UsuarioCreado, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .crear_usuario(
            &sesion,
            NuevoUsuario {
                cedula,
                nombre,
                rol,
            },
        )
        .map_err(mensaje_usuario)
}

#[tauri::command(async)]
pub fn editar_usuario(
    id: i64,
    cedula: String,
    nombre: String,
    rol: RolUsuario,
    activo: bool,
    state: tauri::State<GuiState>,
) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .editar_usuario(
            &sesion,
            id,
            CambiosUsuario {
                cedula,
                nombre,
                rol,
                activo,
            },
        )
        .map_err(mensaje_usuario)
}

/// Devuelve la clave temporal nueva del usuario.
#[tauri::command(async)]
pub fn restablecer_password_usuario(
    id: i64,
    state: tauri::State<GuiState>,
) -> Result<String, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .restablecer_password_usuario(&sesion, id)
        .map_err(mensaje_usuario)
}
