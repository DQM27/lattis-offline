use control_acceso::database::queries::ingresos::FiltroIngresosActivos;
use control_acceso::mensajes::{
    mensaje_bloqueo_ingreso, mensaje_ingreso, mensaje_registro_ingreso, mensaje_salida,
};
use control_acceso::models::medio_ingreso::MedioIngreso;
use control_acceso::services::registro_ingreso_service::{
    ListaIngresosActivosResumen, PreparacionIngreso, ResultadoRegistroEntrada,
};

use crate::estado::GuiState;

/// Sin filtro de entrada a propósito: la grilla de Activos filtra en el
/// cliente (columnas de AG Grid) sobre esta misma lista, no repite la
/// consulta contra `SQLite` por cada tecla — a diferencia de Contratistas,
/// que sí filtra en el servidor porque su universo no cabe entero en
/// memoria del lado del webview.
#[tauri::command(async)]
pub fn listar_ingresos_activos(
    state: tauri::State<GuiState>,
) -> Result<ListaIngresosActivosResumen, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_ingresos_activos(&FiltroIngresosActivos::default())
        .map_err(mensaje_ingreso)
}

/// Cuánta gente lleva más de 12 h (aviso) y más de 14 h (crítico) adentro,
/// con los textos ya redactados por el núcleo: la barra de estado sólo los
/// muestra (ver `domain::permanencia`).
#[tauri::command(async)]
pub fn avisos_permanencia(
    state: tauri::State<GuiState>,
) -> Result<control_acceso::application::AvisosPermanencia, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .avisos_permanencia(&sesion)
        .map_err(mensaje_ingreso)
}

/// `PreparacionIngreso` más el motivo de bloqueo ya resuelto por el núcleo
/// (`PreparacionIngreso::bloqueo`), igual que recibe el móvil: el frontend no
/// decide si se puede continuar ni arma el texto. `None` = se puede
/// continuar. Al registrar se vuelven a aplicar las mismas reglas
/// (`AppCore::registrar_ingreso_con_reglas`).
#[derive(serde::Serialize)]
pub struct PreparacionIngresoConBloqueo {
    #[serde(flatten)]
    preparacion: PreparacionIngreso,
    mensaje_bloqueo: Option<String>,
}

#[tauri::command(async)]
pub fn preparar_ingreso(
    contratista_id: i64,
    state: tauri::State<GuiState>,
) -> Result<PreparacionIngresoConBloqueo, String> {
    state.sesion_activa()?;
    let preparacion = state
        .core()
        .preparar_ingreso(contratista_id)
        .map_err(mensaje_ingreso)?;
    let mensaje_bloqueo = preparacion.bloqueo().as_ref().map(mensaje_bloqueo_ingreso);
    Ok(PreparacionIngresoConBloqueo {
        preparacion,
        mensaje_bloqueo,
    })
}

#[tauri::command(async)]
pub fn registrar_ingreso(
    contratista_id: i64,
    medio: MedioIngreso,
    gafete: Option<i64>,
    placa: Option<String>,
    state: tauri::State<GuiState>,
) -> Result<ResultadoRegistroEntrada, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .registrar_ingreso_con_reglas(&sesion, contratista_id, medio, gafete, placa)
        .map_err(mensaje_registro_ingreso)
}

#[tauri::command(async)]
pub fn registrar_salida(id: i64, state: tauri::State<GuiState>) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .registrar_salida(&sesion, id)
        .map_err(mensaje_salida)
}

/// Da la salida a varios contratistas en una sola transacción. Una salida
/// rechazada no frena a las demás: vuelve en `rechazados` con su motivo.
#[tauri::command(async)]
pub fn registrar_salidas_contratistas(
    ids: Vec<i64>,
    state: tauri::State<GuiState>,
) -> Result<control_acceso::application::ResultadoSalidas, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .registrar_salidas(&sesion, &ids)
        .map_err(mensaje_salida)
}
