//! Respaldos en el escritorio: dónde viven, la clave de recuperación
//! (protegida con DPAPI, como la de la base) y el respaldo diario
//! automático. El formato y las reglas son del núcleo (`control_acceso::respaldos`).
//!
//! Los respaldos quedan en `%LOCALAPPDATA%\LattisOffline\respaldos`, al lado
//! de la base; para tenerlos fuera del equipo, Root los copia a una memoria
//! USB desde Sistema. La clave de recuperación queda guardada en
//! `%APPDATA%\LattisOffline\respaldo_key.dat` para que el respaldo diario no
//! pida nada, pero lo que de verdad la protege es el papel donde la anotó
//! el cliente: sin ella, un respaldo no abre en otro equipo.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use chrono::Utc;
use control_acceso::database::connection::abrir_conexion_secundaria_escritura;
use control_acceso::respaldos::{self, ClaveRecuperacion, MotivoRespaldo};
use zeroize::Zeroizing;

use crate::clave_cifrado;

const ARCHIVO_CLAVE: &str = "respaldo_key.dat";
const CARPETA: &str = "respaldos";
/// Cada cuánto revisa si ya hay respaldo del día: la portería deja la app
/// abierta días enteros, así que no alcanza con revisarlo al arrancar.
const REVISION_DIARIO: Duration = Duration::from_secs(30 * 60);
pub const VERSION_APP: &str = env!("CARGO_PKG_VERSION");

/// El último fallo del respaldo automático, para mostrarlo en Sistema.
static FALLO_AUTOMATICO: Mutex<Option<String>> = Mutex::new(None);

/// Carpeta de los respaldos de la base en `ruta_base`.
pub fn carpeta(ruta_base: &Path) -> PathBuf {
    ruta_base
        .parent()
        .map_or_else(|| PathBuf::from(CARPETA), |padre| padre.join(CARPETA))
}

fn ruta_clave() -> Result<PathBuf, String> {
    clave_cifrado::directorio_clave()
        .map(|directorio| directorio.join(ARCHIVO_CLAVE))
        .ok_or_else(|| "No se pudo resolver el directorio %APPDATA%".to_string())
}

/// La clave de recuperación de este equipo; `None` si todavía no se generó.
pub fn clave_guardada() -> Result<Option<ClaveRecuperacion>, String> {
    let Some(bytes) = clave_cifrado::leer_protegido(&ruta_clave()?).map_err(|error| {
        log::error!("clave de recuperación: {error}");
        "No se pudo leer la clave de recuperación guardada".to_string()
    })?
    else {
        return Ok(None);
    };
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|texto| ClaveRecuperacion::desde_texto(texto).ok())
        .map(Some)
        .ok_or_else(|| "La clave de recuperación guardada está dañada".to_string())
}

pub fn guardar_clave(clave: &ClaveRecuperacion) -> Result<(), String> {
    clave_cifrado::guardar_protegido(&ruta_clave()?, clave.como_texto().as_bytes()).map_err(
        |error| {
            log::error!("clave de recuperación: {error}");
            "No se pudo guardar la clave de recuperación".to_string()
        },
    )
}

pub fn fallo_automatico() -> Option<String> {
    FALLO_AUTOMATICO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn anotar_fallo(fallo: Option<String>) {
    *FALLO_AUTOMATICO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = fallo;
}

/// Hilo que hace el primer respaldo de cada día, mientras la app esté
/// abierta. Usa su propia conexión: no frena a la portería.
pub fn iniciar_respaldo_diario(ruta_base: PathBuf, clave_local: Zeroizing<[u8; 32]>) {
    let resultado = std::thread::Builder::new()
        .name("respaldo-diario".into())
        .spawn(move || {
            loop {
                match respaldo_diario(&ruta_base, &clave_local) {
                    Ok(()) => anotar_fallo(None),
                    Err(error) => {
                        log::error!("respaldo diario: {error}");
                        anotar_fallo(Some(error));
                    }
                }
                std::thread::sleep(REVISION_DIARIO);
            }
        });
    if let Err(error) = resultado {
        log::error!("no se pudo iniciar el respaldo diario: {error}");
        anotar_fallo(Some(format!(
            "No se pudo iniciar el respaldo automático: {error}"
        )));
    }
}

fn respaldo_diario(ruta_base: &Path, clave_local: &[u8; 32]) -> Result<(), String> {
    // Sin clave no hay respaldo: Sistema lo avisa hasta que Root la genere.
    let Some(clave) = clave_guardada()? else {
        return Ok(());
    };
    let carpeta = carpeta(ruta_base);
    let ahora = Utc::now();
    if respaldos::hay_respaldo_del_dia(&carpeta, ahora).map_err(|error| error.to_string())? {
        return Ok(());
    }
    let conexion = abrir_conexion_secundaria_escritura(ruta_base, Some(clave_local))
        .map_err(|error| error.to_string())?;
    respaldos::crear(
        &conexion,
        &carpeta,
        &clave,
        MotivoRespaldo::Diario,
        ahora,
        VERSION_APP,
    )
    .map_err(|error| format!("El respaldo automático falló: {error}"))?;
    let retencion = respaldos::retencion(&conexion).map_err(|error| error.to_string())?;
    respaldos::aplicar_retencion(&carpeta, retencion).map_err(|error| error.to_string())?;
    Ok(())
}
