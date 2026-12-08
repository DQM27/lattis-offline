use std::fs;
use std::path::{Path, PathBuf};

use control_acceso::respaldos::{
    self, ClaveRecuperacion, InfoRespaldo, MotivoRespaldo, RespaldoEnCarpeta, RespaldoError,
    Retencion,
};
use control_acceso::services::autenticacion_service::UsuarioSesion;
use serde::Serialize;

use crate::estado::GuiState;
use crate::respaldos::{VERSION_APP, carpeta, clave_guardada, fallo_automatico, guardar_clave};

// Respaldos desde Sistema (sólo Root) y desde la primera pantalla (restaurar
// en una base nueva, antes de que exista ningún usuario). El de antes de
// actualizar no pide sesión.

#[derive(Debug, Serialize)]
pub struct EstadoRespaldos {
    tiene_clave: bool,
    carpeta: String,
    respaldos: Vec<RespaldoEnCarpeta>,
    retencion: Retencion,
    /// Por qué falló el último respaldo automático, si falló.
    fallo_automatico: Option<String>,
}

fn mensaje(error: RespaldoError) -> String {
    match error {
        RespaldoError::Sqlite(_) | RespaldoError::Schema(_) | RespaldoError::Database(_) => {
            log::error!("respaldos: {error}");
            "No se pudo completar la operación con la base de datos".to_string()
        }
        otro => otro.to_string(),
    }
}

fn root(state: &GuiState) -> Result<UsuarioSesion, String> {
    let sesion = state.sesion_activa()?;
    state.core().autorizar_respaldos(&sesion).map_err(mensaje)?;
    Ok(sesion)
}

/// Restaurar lo puede Root o, en una base recién instalada (sin usuarios),
/// quien está en la primera pantalla.
fn puede_restaurar(state: &GuiState) -> Result<(), String> {
    let nueva = state
        .core()
        .requiere_configuracion_inicial()
        .map_err(super::mensaje_generico)?;
    if nueva {
        Ok(())
    } else {
        root(state).map(|_| ())
    }
}

fn clave_obligatoria() -> Result<ClaveRecuperacion, String> {
    clave_guardada()?
        .ok_or_else(|| "Primero genere la clave de recuperación (Sistema → Respaldos)".to_string())
}

/// La clave escrita, o la de este equipo si no se escribió ninguna.
fn clave_para_abrir(escrita: Option<String>) -> Result<ClaveRecuperacion, String> {
    match escrita {
        Some(texto) if !texto.trim().is_empty() => {
            ClaveRecuperacion::desde_texto(&texto).map_err(mensaje)
        }
        _ => clave_guardada()?
            .ok_or_else(|| "Escriba la clave de recuperación del respaldo".to_string()),
    }
}

fn listar(state: &GuiState) -> Result<Vec<RespaldoEnCarpeta>, String> {
    respaldos::listar(&carpeta(state.ruta_base_datos())).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn estado_respaldos(state: tauri::State<GuiState>) -> Result<EstadoRespaldos, String> {
    root(&state)?;
    Ok(EstadoRespaldos {
        tiene_clave: clave_guardada()?.is_some(),
        carpeta: carpeta(state.ruta_base_datos()).display().to_string(),
        respaldos: listar(&state)?,
        retencion: state.core().retencion_respaldos().map_err(mensaje)?,
        fallo_automatico: fallo_automatico(),
    })
}

/// La clave que nace con el superusuario (ver `crear_root_inicial`): la
/// genera, la guarda y hace el primer respaldo. `None` si no se pudo
/// guardar; un primer respaldo fallido sólo se registra (lo reintenta el
/// respaldo diario).
pub fn clave_inicial(state: &GuiState) -> Option<String> {
    let clave = ClaveRecuperacion::generar();
    if let Err(error) = guardar_clave(&clave) {
        log::error!("clave de recuperación inicial: {error}");
        return None;
    }
    let primer_respaldo = state.core().respaldar(
        &carpeta(state.ruta_base_datos()),
        &clave,
        MotivoRespaldo::Diario,
        VERSION_APP,
    );
    if let Err(error) = primer_respaldo {
        log::error!("primer respaldo: {error}");
    }
    Some(clave.como_texto().to_owned())
}

/// Genera y guarda una clave de recuperación nueva y la devuelve para
/// mostrarla una sola vez. Los respaldos anteriores siguen abriendo sólo con
/// la clave que tenían.
#[tauri::command(async)]
pub fn generar_clave_respaldo(state: tauri::State<GuiState>) -> Result<String, String> {
    root(&state)?;
    let clave = ClaveRecuperacion::generar();
    guardar_clave(&clave)?;
    Ok(clave.como_texto().to_owned())
}

#[tauri::command(async)]
pub fn respaldar_ahora(state: tauri::State<GuiState>) -> Result<RespaldoEnCarpeta, String> {
    let sesion = root(&state)?;
    let clave = clave_obligatoria()?;
    state
        .core()
        .respaldar_ahora(
            &sesion,
            &carpeta(state.ruta_base_datos()),
            &clave,
            VERSION_APP,
        )
        .map_err(mensaje)
}

/// Guarda la retención y la aplica ya mismo.
#[tauri::command(async)]
pub fn establecer_retencion_respaldos(
    retencion: Retencion,
    state: tauri::State<GuiState>,
) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .establecer_retencion_respaldos(&sesion, retencion)
        .map_err(mensaje)?;
    respaldos::aplicar_retencion(&carpeta(state.ruta_base_datos()), retencion)
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Copia un respaldo de la carpeta a `destino` (una memoria USB, por
/// ejemplo) y comprueba que la copia quedó idéntica. Devuelve dónde quedó.
#[tauri::command(async)]
pub fn copiar_respaldo(
    nombre: String,
    destino: String,
    state: tauri::State<GuiState>,
) -> Result<String, String> {
    root(&state)?;
    // Sólo un respaldo de la lista: `nombre` no puede salir de la carpeta.
    let respaldo = listar(&state)?
        .into_iter()
        .find(|respaldo| respaldo.nombre == nombre)
        .ok_or_else(|| "Ese respaldo ya no está en la carpeta".to_string())?;
    let copia = PathBuf::from(destino).join(&respaldo.nombre);
    if copia.exists() {
        return Err("En el destino ya hay un archivo con ese nombre".to_string());
    }
    copiar_y_comprobar(&respaldo.ruta, &copia)
        .map_err(|error| format!("No se pudo copiar el respaldo: {error}"))?;
    Ok(copia.display().to_string())
}

fn copiar_y_comprobar(origen: &Path, copia: &Path) -> std::io::Result<()> {
    fs::copy(origen, copia)?;
    if fs::read(origen)? == fs::read(copia)? {
        return Ok(());
    }
    let _ = fs::remove_file(copia);
    Err(std::io::Error::other(
        "la copia no quedó igual al original (¿la memoria está dañada?)",
    ))
}

/// Abre un respaldo y dice qué trae, sin restaurarlo.
#[tauri::command(async)]
pub fn revisar_respaldo(
    ruta: String,
    clave: Option<String>,
    state: tauri::State<GuiState>,
) -> Result<InfoRespaldo, String> {
    puede_restaurar(&state)?;
    let clave = clave_para_abrir(clave)?;
    respaldos::revisar(Path::new(&ruta), &clave).map_err(mensaje)
}

/// Deja el respaldo listo para reemplazar la base al reiniciar (lo hace el
/// frontend apenas esto vuelve). Antes respalda la base actual, si hay con
/// qué. Si este equipo no tenía clave de recuperación, adopta la del
/// respaldo, para seguir respaldando con la que el cliente ya anotó.
#[tauri::command(async)]
pub fn restaurar_respaldo(
    ruta: String,
    clave: Option<String>,
    state: tauri::State<GuiState>,
) -> Result<InfoRespaldo, String> {
    puede_restaurar(&state)?;
    let clave_respaldo = clave_para_abrir(clave)?;
    let propia = clave_guardada()?;
    if let Some(propia) = &propia {
        state
            .core()
            .respaldar(
                &carpeta(state.ruta_base_datos()),
                propia,
                MotivoRespaldo::AntesDeRestaurar,
                VERSION_APP,
            )
            .map_err(mensaje)?;
    }
    let info = respaldos::preparar_restauracion(
        Path::new(&ruta),
        &clave_respaldo,
        state.ruta_base_datos(),
        state.clave_base_datos(),
    )
    .map_err(mensaje)?;
    if propia.is_none() {
        guardar_clave(&clave_respaldo)?;
    }
    Ok(info)
}

/// Respaldo justo antes de instalar una actualización. `false` si no hay
/// clave de recuperación (no se respaldó).
#[tauri::command(async)]
pub fn respaldar_antes_de_actualizar(state: tauri::State<GuiState>) -> Result<bool, String> {
    let Some(clave) = clave_guardada()? else {
        return Ok(false);
    };
    state
        .core()
        .respaldar(
            &carpeta(state.ruta_base_datos()),
            &clave,
            MotivoRespaldo::AntesDeActualizar,
            VERSION_APP,
        )
        .map_err(mensaje)?;
    Ok(true)
}
