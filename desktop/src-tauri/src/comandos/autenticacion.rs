//! Arranque, inicio y cierre de sesión, y cambio de la propia contraseña.
//! Todo contra la base local: Lattis Offline no tiene otro lugar donde
//! verificar una contraseña.

use control_acceso::mensajes::mensaje_usuario;
use control_acceso::services::autenticacion_service::{UsuarioSesion, verificar_candidato};
use control_acceso::services::error::{AutenticacionError, UsuarioServiceError};
use control_acceso::services::password::{generar_hash, igualar_tiempo_de_rechazo};
use control_acceso::services::usuario_service::CrearRootInicialInput;

use crate::estado::GuiState;

#[tauri::command(async)]
pub fn requiere_configuracion_inicial(state: tauri::State<GuiState>) -> Result<bool, String> {
    state
        .core()
        .requiere_configuracion_inicial()
        .map_err(super::mensaje_generico)
}

/// Crea el superusuario (ROOT) en una base sin usuarios. Las validaciones
/// baratas y el alta toman el candado del núcleo; el hash de Argon2 (lento)
/// corre entre las dos, sin él. Que ya exista un ROOT se revisa al insertar,
/// en la misma operación (`crear_root_inicial_con_hash`).
///
/// Con el superusuario nace la clave de recuperación de los respaldos: se
/// guarda, se hace el primer respaldo y se devuelve para mostrarla una sola
/// vez. Si no se pudo guardar, devuelve `None` (el superusuario ya existe;
/// Sistema avisa que falta la clave y deja generarla).
#[tauri::command(async)]
pub fn crear_root_inicial(
    cedula: String,
    nombre: String,
    password: String,
    state: tauri::State<GuiState>,
) -> Result<Option<String>, String> {
    let input = CrearRootInicialInput {
        cedula,
        nombre,
        password,
    };
    state
        .core()
        .validar_datos_para_root_inicial(&input)
        .map_err(mensaje_usuario)?;
    let hash = generar_hash(&input.password)
        .map_err(|error| mensaje_usuario(UsuarioServiceError::from(error)))?;
    state
        .core()
        .crear_root_inicial_con_hash(input, hash)
        .map_err(mensaje_usuario)?;
    Ok(super::respaldos::clave_inicial(&state))
}

#[derive(serde::Serialize)]
pub struct ErrorLogin {
    pub mensaje: String,
}

impl From<AutenticacionError> for ErrorLogin {
    fn from(error: AutenticacionError) -> Self {
        Self {
            mensaje: control_acceso::mensajes::mensaje_autenticacion(error),
        }
    }
}

/// Éxito de `login`: la sesión y si la contraseña verificada es una
/// temporal que todavía hay que cambiar (`CandidatoAutenticacion::debe_cambiar_password`).
/// Con `true`, la pantalla obliga a cambiarla antes de dejar operar.
#[derive(serde::Serialize)]
pub struct ResultadoLogin {
    pub sesion: UsuarioSesion,
    pub debe_cambiar_password: bool,
}

/// Login en dos pasos (ver `AutenticacionService`): la búsqueda de la cédula
/// toma el candado del núcleo un instante, y la verificación de Argon2
/// (lenta) corre ya sin él, para no bloquear otros comandos durante el hash.
/// El guard de `state.core()` es un temporal y se libera al terminar esa
/// sentencia.
#[tauri::command(async)]
pub fn login(
    cedula: String,
    password: String,
    state: tauri::State<GuiState>,
) -> Result<ResultadoLogin, ErrorLogin> {
    // El guard del núcleo se suelta al terminar esta sentencia: la
    // verificación de relleno de una cédula inexistente corre sin candado,
    // igual que la real.
    let busqueda = state.core().buscar_candidato_autenticacion(&cedula);
    let candidato = match busqueda {
        Ok(candidato) => candidato,
        Err(AutenticacionError::CredencialesInvalidas) => {
            igualar_tiempo_de_rechazo(&password);
            return Err(AutenticacionError::CredencialesInvalidas.into());
        }
        Err(error) => return Err(error.into()),
    };
    let debe_cambiar_password = candidato.debe_cambiar_password;
    let sesion = verificar_candidato(candidato, &password)?;
    state.iniciar_sesion(sesion.clone());
    Ok(ResultadoLogin {
        sesion,
        debe_cambiar_password,
    })
}

/// Cambio de contraseña obligatorio (`debe_cambiar_password` en `true` tras
/// `login`) o rutinario (menú de usuario) -- misma llamada.
#[tauri::command(async)]
pub fn cambiar_password(
    password_actual: String,
    password_nueva: String,
    state: tauri::State<GuiState>,
) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .cambiar_password(&sesion, &password_actual, &password_nueva)
        .map_err(mensaje_usuario)
}

#[tauri::command(async)]
pub fn cerrar_sesion(state: tauri::State<GuiState>) {
    state.cerrar_sesion();
}
