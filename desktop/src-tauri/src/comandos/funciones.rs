use control_acceso::application::FuncionesError;
use control_acceso::database::queries::funciones::{EstadoFuncion, Funcion};

use crate::estado::GuiState;

// Funciones que Root enciende o apaga. Leerlas pide sesión (las pantallas
// necesitan saber qué mostrar); cambiarlas, además, ser Root (lo verifica
// el núcleo).

#[tauri::command(async)]
pub fn listar_funciones(state: tauri::State<GuiState>) -> Result<Vec<EstadoFuncion>, String> {
    state.sesion_activa()?;
    state.core().funciones().map_err(|error| {
        log::error!("funciones: {error}");
        "No se pudieron cargar las funciones".to_string()
    })
}

#[tauri::command(async)]
pub fn establecer_funcion(
    funcion: Funcion,
    activa: bool,
    state: tauri::State<GuiState>,
) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .establecer_funcion(&sesion, funcion, activa)
        .map_err(|error| match error {
            FuncionesError::OperacionNoAutorizada => error.to_string(),
            FuncionesError::Database(detalle) => {
                log::error!("funciones: {detalle}");
                "No se pudo guardar el cambio".to_string()
            }
        })
}
