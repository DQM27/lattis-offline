use std::path::PathBuf;

use control_acceso::importacion::nube::{ImportacionError, ResumenImportacion};

use crate::estado::GuiState;

// Primera carga desde la versión en línea: una carpeta con una tabla por
// archivo (`<tabla>.jsonl`). Sólo Root y sólo con la base sin datos (lo
// verifica el núcleo).

fn mensaje(error: ImportacionError) -> String {
    match error {
        ImportacionError::Database(detalle) => {
            log::error!("importación: {detalle}");
            "No se pudo escribir en la base; no se importó nada".to_string()
        }
        otro => otro.to_string(),
    }
}

#[tauri::command(async)]
pub fn base_lista_para_importar(state: tauri::State<GuiState>) -> Result<bool, String> {
    state.sesion_activa()?;
    state.core().base_lista_para_importar().map_err(mensaje)
}

#[tauri::command(async)]
pub fn importar_desde_nube(
    carpeta: String,
    state: tauri::State<GuiState>,
) -> Result<ResumenImportacion, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .importar_desde_nube(&sesion, &PathBuf::from(carpeta))
        .map_err(mensaje)
}
