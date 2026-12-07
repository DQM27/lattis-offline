//! Carnés PRAIND de contratistas. La imagen se carga desde un archivo de
//! este equipo y vive sólo en la base local (ver
//! `control_acceso::database::queries::carnes_praind`).

use control_acceso::database::queries::carnes_praind::{self, ErrorCargaCarne};
use control_acceso::models::usuario::RolUsuario;

use crate::estado::GuiState;

const SIN_CARNE: &str = "Este contratista no tiene el gafete PRAIND cargado.";
const CARNE_SIN_IMAGEN: &str = "La imagen de este gafete PRAIND no está en este equipo. \
     Cárguela de nuevo desde un archivo.";

/// Lo que la vista de detalles necesita saber antes de mostrar el carné.
#[derive(serde::Serialize)]
pub struct EstadoCarne {
    /// Ruta del carné vigente, o `None` si el contratista no tiene.
    pub clave: Option<String>,
    /// Si la imagen está en este equipo.
    pub guardado: bool,
    /// Si quien tiene la sesión puede cargar o reemplazar el carné
    /// (Administrador o Root).
    pub puede_cargar: bool,
}

#[derive(serde::Serialize)]
pub struct CargaCarne {
    pub clave: String,
    pub bytes: usize,
    pub tipo_mime: &'static str,
}

fn mensaje_carga(error: ErrorCargaCarne) -> String {
    match error {
        ErrorCargaCarne::ContratistaInexistente => "El contratista no existe.".into(),
        ErrorCargaCarne::Vacio => "El archivo está vacío.".into(),
        ErrorCargaCarne::MuyGrande => format!(
            "La imagen pasa de {} MB. Use una foto más liviana.",
            carnes_praind::MAXIMO_BYTES_CARNE / (1024 * 1024)
        ),
        ErrorCargaCarne::FormatoNoAdmitido => {
            "El archivo tiene que ser una imagen PNG o JPEG.".into()
        }
        ErrorCargaCarne::Base(error) => super::mensaje_generico(error),
    }
}

#[tauri::command(async)]
pub fn estado_carne_praind(
    contratista_id: i64,
    state: tauri::State<GuiState>,
) -> Result<EstadoCarne, String> {
    let sesion = state.sesion_activa()?;
    let carne = carnes_praind::carne_de_contratista(&state.conexion_secundaria()?, contratista_id)
        .map_err(super::mensaje_generico)?
        .ok_or_else(|| "El contratista no existe.".to_string())?;
    Ok(EstadoCarne {
        clave: carne.clave,
        guardado: carne.guardado,
        puede_cargar: matches!(sesion.rol, RolUsuario::Administrador | RolUsuario::Root),
    })
}

/// Devuelve los bytes del carné (binario, no JSON). El tipo sale de la
/// extensión de la ruta, que la pantalla ya conoce.
#[tauri::command(async)]
pub fn ver_carne_praind(
    contratista_id: i64,
    state: tauri::State<GuiState>,
) -> Result<tauri::ipc::Response, String> {
    state.sesion_activa()?;
    let conexion = state.conexion_secundaria()?;
    let clave = carnes_praind::carne_de_contratista(&conexion, contratista_id)
        .map_err(super::mensaje_generico)?
        .and_then(|carne| carne.clave)
        .ok_or_else(|| SIN_CARNE.to_string())?;
    let ahora = control_acceso::tiempo::serializar_utc(chrono::Utc::now());
    let carne = carnes_praind::abrir_guardado(&conexion, &clave, &ahora)
        .map_err(super::mensaje_generico)?
        .ok_or_else(|| CARNE_SIN_IMAGEN.to_string())?;
    Ok(tauri::ipc::Response::new(carne.bytes))
}

/// Carga la imagen del carné. Llega en binario (cuerpo crudo del pedido) con
/// el contratista en la cabecera `x-contratista-id`.
#[tauri::command(async)]
pub fn cargar_carne_praind_archivo(
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, GuiState>,
) -> Result<CargaCarne, String> {
    let sesion = state.sesion_activa()?;
    if !matches!(sesion.rol, RolUsuario::Administrador | RolUsuario::Root) {
        return Err("Sólo un administrador puede cargar el gafete PRAIND.".into());
    }
    let contratista_id: i64 = request
        .headers()
        .get("x-contratista-id")
        .and_then(|valor| valor.to_str().ok())
        .and_then(|valor| valor.parse().ok())
        .ok_or_else(|| "Falta el contratista.".to_string())?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("El archivo no llegó.".to_string());
    };
    let cargado = carnes_praind::cargar_desde_archivo(
        &state.conexion_secundaria()?,
        contratista_id,
        bytes,
        chrono::Utc::now(),
    )
    .map_err(mensaje_carga)?;
    Ok(CargaCarne {
        clave: cargado.clave,
        bytes: cargado.bytes,
        tipo_mime: cargado.tipo_mime,
    })
}
