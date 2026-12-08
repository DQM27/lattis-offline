use chrono::NaiveDate;
use control_acceso::mensajes::{mensaje_empresa_proveedor, mensaje_ingreso_proveedor};
use control_acceso::models::empresa_proveedor::EmpresaProveedor;
use control_acceso::models::registro_ingreso_proveedor::RegistroIngresoProveedorActivoResumen;
use rusqlite::params;

use crate::comandos::historial::rango_utc;
use crate::dto::proveedores::SolicitudIngresoProveedorEntrada;
use crate::estado::GuiState;

// ---- Catálogo: empresas proveedoras ----

#[tauri::command(async)]
pub fn listar_empresas_proveedor(
    state: tauri::State<GuiState>,
) -> Result<Vec<EmpresaProveedor>, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_empresas_proveedor()
        .map_err(|_| "No se pudo cargar la lista de empresas".to_string())
}

/// Para un selector de wizard (elegir empresa para un ingreso nuevo) -- una
/// empresa desactivada nunca es una opción válida, ver
/// `EmpresaProveedorService::listar_seleccionables`.
#[tauri::command(async)]
pub fn listar_empresas_proveedor_seleccionables(
    state: tauri::State<GuiState>,
) -> Result<Vec<EmpresaProveedor>, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_empresas_proveedor_seleccionables()
        .map_err(|_| "No se pudo cargar la lista de empresas".to_string())
}

#[tauri::command(async)]
pub fn buscar_empresas_proveedor(
    texto: String,
    state: tauri::State<GuiState>,
) -> Result<Vec<EmpresaProveedor>, String> {
    state.sesion_activa()?;
    state
        .core()
        .buscar_empresas_proveedor(&texto)
        .map_err(|_| "No se pudo cargar la lista de empresas".to_string())
}

/// El buscador de empresa del ingreso de proveedor: activas y vigentes,
/// primero las que contienen lo escrito y después las parecidas aunque esté
/// mal escrito (decide el núcleo, igual que en el móvil).
#[tauri::command(async)]
pub fn buscar_empresas_proveedor_seleccionables(
    texto: String,
    state: tauri::State<GuiState>,
) -> Result<Vec<EmpresaProveedor>, String> {
    state.sesion_activa()?;
    state
        .core()
        .buscar_empresas_proveedor_seleccionables(texto.trim())
        .map_err(|_| "No se pudo cargar la lista de empresas".to_string())
}

/// Las empresas que se parecen al nombre que se está por dar de alta: si hay
/// alguna, el formulario pregunta "¿es alguna de estas?" antes de crear.
#[tauri::command(async)]
pub fn empresas_proveedor_parecidas(
    nombre: String,
    state: tauri::State<GuiState>,
) -> Result<Vec<EmpresaProveedor>, String> {
    state.sesion_activa()?;
    state
        .core()
        .empresas_proveedor_parecidas(nombre.trim())
        .map_err(|_| "No se pudo revisar si la empresa ya existe".to_string())
}

#[tauri::command(async)]
pub fn crear_empresa_proveedor(
    nombre: String,
    state: tauri::State<GuiState>,
) -> Result<i64, String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .crear_empresa_proveedor(&sesion, &nombre)
        .map_err(mensaje_empresa_proveedor)
}

/// Activa o desactiva una empresa proveedora. El núcleo exige
/// `ActivarDesactivarEmpresa` (Administrador o Root).
#[tauri::command(async)]
pub fn establecer_empresa_proveedor_activa(
    id: i64,
    activa: bool,
    state: tauri::State<GuiState>,
) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    let core = state.core();
    if activa {
        core.activar_empresa_proveedor(&sesion, id)
    } else {
        core.desactivar_empresa_proveedor(&sesion, id)
    }
    .map_err(mensaje_empresa_proveedor)
}

// ---- Operación: ingreso / salida ----

#[tauri::command(async)]
pub fn registrar_ingreso_proveedor(
    solicitud: SolicitudIngresoProveedorEntrada,
    state: tauri::State<GuiState>,
) -> Result<i64, String> {
    let sesion = state.sesion_activa()?;
    let datos = solicitud.normalizar();
    state
        .core()
        .registrar_ingreso_proveedor(
            &sesion,
            &datos.cedula,
            &datos.nombre,
            datos.empresa_id,
            datos.placa,
            datos.gafete_numero,
        )
        .map_err(mensaje_ingreso_proveedor)
}

#[tauri::command(async)]
pub fn registrar_salida_proveedor(id: i64, state: tauri::State<GuiState>) -> Result<(), String> {
    let sesion = state.sesion_activa()?;
    state
        .core()
        .registrar_salida_proveedor(&sesion, id)
        .map_err(mensaje_ingreso_proveedor)
}

#[tauri::command(async)]
pub fn listar_proveedores_activos(
    state: tauri::State<GuiState>,
) -> Result<Vec<RegistroIngresoProveedorActivoResumen>, String> {
    state.sesion_activa()?;
    state
        .core()
        .listar_proveedores_activos()
        .map_err(mensaje_ingreso_proveedor)
}

// ---- Historial ----

/// Un ingreso de proveedor (abierto o cerrado) de este equipo. Sin filtro de
/// texto: la grilla (AG Grid) filtra del lado del cliente.
#[derive(serde::Serialize)]
pub struct HistorialIngresoProveedor {
    pub uuid: String,
    pub cedula: String,
    pub nombre: String,
    pub empresa_nombre: String,
    pub placa: Option<String>,
    pub gafete_numero: i64,
    pub fecha_hora_ingreso: String,
    pub fecha_hora_salida: Option<String>,
    pub usuario_ingreso_nombre: String,
    pub usuario_salida_nombre: Option<String>,
}

#[tauri::command(async)]
pub fn listar_historial_ingresos_proveedor(
    desde: Option<NaiveDate>,
    hasta: Option<NaiveDate>,
    state: tauri::State<GuiState>,
) -> Result<Vec<HistorialIngresoProveedor>, String> {
    state.sesion_activa()?;
    let (desde_utc, hasta_utc) = rango_utc(desde, hasta).map_err(super::mensaje_generico)?;
    let conexion = state.conexion_secundaria()?;
    let mut statement = conexion
        .prepare(
            "SELECT uuid, cedula, nombre, empresa_nombre, placa, gafete_numero,
                    fecha_hora_ingreso, fecha_hora_salida, usuario_ingreso_nombre,
                    usuario_salida_nombre
             FROM registro_ingresos_proveedor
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
                Ok(HistorialIngresoProveedor {
                    uuid: row.get(0)?,
                    cedula: row.get(1)?,
                    nombre: row.get(2)?,
                    empresa_nombre: row.get(3)?,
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
