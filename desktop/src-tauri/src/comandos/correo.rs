//! Ingreso "por correo" (visita autorizada por correo, comodín previo al
//! módulo de Visitas) -- mismo molde que `comandos::proveedores`.

use chrono::NaiveDate;
use control_acceso::mensajes::mensaje_ingreso_correo;
use control_acceso::models::registro_ingreso_correo::RegistroIngresoCorreoActivoResumen;
use rusqlite::params;

use crate::comandos::historial::rango_utc;
use crate::dto::correo::SolicitudIngresoCorreoEntrada;
use crate::estado::GuiState;

#[tauri::command(async)]
pub fn registrar_ingreso_correo(
    solicitud: SolicitudIngresoCorreoEntrada,
    state: tauri::State<GuiState>,
) -> Result<i64, String> {
    let sesion = state.sesion_activa()?;
    let solicitud = solicitud.normalizar();
    state
        .core()
        .registrar_ingreso_correo(&sesion, &solicitud.datos())
        .map_err(mensaje_ingreso_correo)
}

#[tauri::command(async)]
pub fn registrar_salida_correo(id: i64, state: tauri::State<GuiState>) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .registrar_salida_correo(&sesion, id)
        .map_err(mensaje_ingreso_correo)
}

#[tauri::command(async)]
pub fn listar_correos_activos(
    state: tauri::State<GuiState>,
) -> Result<Vec<RegistroIngresoCorreoActivoResumen>, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_correos_activos()
        .map_err(mensaje_ingreso_correo)
}

/// Un ingreso por correo (abierto o cerrado) de este equipo. Sin filtro de
/// texto: la grilla filtra del lado del cliente.
#[derive(serde::Serialize)]
pub struct HistorialIngresoCorreo {
    pub uuid: String,
    pub cedula: String,
    pub nombre: String,
    pub motivo: String,
    pub placa: Option<String>,
    pub gafete_numero: i64,
    pub fecha_hora_ingreso: String,
    pub fecha_hora_salida: Option<String>,
    pub usuario_ingreso_nombre: String,
    pub usuario_salida_nombre: Option<String>,
}

#[tauri::command(async)]
pub fn listar_historial_ingresos_correo(
    desde: Option<NaiveDate>,
    hasta: Option<NaiveDate>,
    state: tauri::State<GuiState>,
) -> Result<Vec<HistorialIngresoCorreo>, String> {
    state.sesion_activa()?;
    let (desde_utc, hasta_utc) = rango_utc(desde, hasta).map_err(super::mensaje_generico)?;
    let conexion = state.conexion_secundaria()?;
    let mut statement = conexion
        .prepare(
            "SELECT uuid, cedula, nombre, motivo, placa, gafete_numero,
                    fecha_hora_ingreso, fecha_hora_salida, usuario_ingreso_nombre,
                    usuario_salida_nombre
             FROM registro_ingresos_correo
             WHERE fecha_hora_ingreso >= ?1 AND fecha_hora_ingreso < ?2
             ORDER BY fecha_hora_ingreso DESC",
        )
        .map_err(super::mensaje_generico)?;
    statement
        .query_map(
            params![
                control_acceso::tiempo::serializar_utc(desde_utc),
                control_acceso::tiempo::serializar_utc(hasta_utc)
            ],
            |row| {
                Ok(HistorialIngresoCorreo {
                    uuid: row.get(0)?,
                    cedula: row.get(1)?,
                    nombre: row.get(2)?,
                    motivo: row.get(3)?,
                    placa: row.get(4)?,
                    gafete_numero: row.get(5)?,
                    fecha_hora_ingreso: row.get(6)?,
                    fecha_hora_salida: row.get(7)?,
                    usuario_ingreso_nombre: row.get(8)?,
                    usuario_salida_nombre: row.get(9)?,
                })
            },
        )
        .map_err(super::mensaje_generico)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(super::mensaje_generico)
}
