use control_acceso::mensajes::mensaje_encargado_ruta;
use control_acceso::models::encargado_ruta::EncargadoRuta;

use crate::dto::personal_kof::DatosEncargadoRutaEntrada;
use crate::estado::GuiState;

// Personal KOF (en el núcleo, "encargados de ruta": nombre heredado). Leer
// pide sesión; crear y editar, además, el permiso que verifica el núcleo.

#[tauri::command(async)]
pub fn listar_encargados_ruta(state: tauri::State<GuiState>) -> Result<Vec<EncargadoRuta>, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_encargados_ruta()
        .map_err(|_| "No se pudo cargar la lista de Personal KOF".to_string())
}

/// Para elegir a quién se le entrega un gafete KOF -- uno desactivado nunca
/// es una opción válida, ver `EncargadoRutaService::listar_seleccionables`.
#[tauri::command(async)]
pub fn listar_encargados_ruta_seleccionables(
    state: tauri::State<GuiState>,
) -> Result<Vec<EncargadoRuta>, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_encargados_ruta_seleccionables()
        .map_err(|_| "No se pudo cargar la lista de Personal KOF".to_string())
}

#[tauri::command(async)]
pub fn crear_encargado_ruta(
    datos: DatosEncargadoRutaEntrada,
    state: tauri::State<GuiState>,
) -> Result<i64, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .crear_encargado_ruta(&sesion, &datos.construir(0))
        .map_err(mensaje_encargado_ruta)
}

#[tauri::command(async)]
pub fn actualizar_encargado_ruta(
    id: i64,
    datos: DatosEncargadoRutaEntrada,
    state: tauri::State<GuiState>,
) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .actualizar_encargado_ruta(&sesion, &datos.construir(id))
        .map_err(mensaje_encargado_ruta)
}
