import { invoke } from "./invocar";
import { avisarCambioLocal } from "../eventosLocales";

// Espejo de comandos/proveedores.rs y dto/proveedores.rs — ver también
// src/application/proveedores.rs y src/models/{empresa_proveedor,registro_ingreso_proveedor}.rs
// del núcleo. Dominio de "Control de proveedores"
// (docs/features-futuras/plan-control-proveedores.md).

export interface EmpresaProveedor {
  id: number;
  nombre: string;
  activo: boolean;
}

/** Fila para la pantalla "Activos" -- análoga a
 * `MovimientoVisitaActivoResumen`. */
export interface ProveedorActivoResumen {
  id: number;
  cedula: string;
  nombre: string;
  empresa_nombre: string;
  placa: string | null;
  gafete_numero: number;
  /** ISO 8601 (UTC) — convertir con `new Date(...)` antes de mostrar. */
  fecha_hora_ingreso: string;
  usuario_ingreso_nombre: string;
}

/** Espejo de `SolicitudIngresoProveedorEntrada` (dto/proveedores.rs). */
export interface SolicitudIngresoProveedor {
  cedula: string;
  nombre: string;
  empresa_id: number;
  placa: string | null;
  gafete_numero: number;
}

/** Para la grilla de administración -- trae activas e inactivas, así se
 * puede reactivar una. `listarEmpresasProveedorSeleccionables` es la
 * contraparte para un selector de wizard (elegir empresa para un ingreso
 * nuevo), donde una empresa inactiva nunca es una opción válida -- esa
 * decisión la toma el núcleo (`EmpresaProveedorService`), no quien llama. */
export function listarEmpresasProveedor(): Promise<EmpresaProveedor[]> {
  return invoke("listar_empresas_proveedor");
}

export function listarEmpresasProveedorSeleccionables(): Promise<
  EmpresaProveedor[]
> {
  return invoke("listar_empresas_proveedor_seleccionables");
}

export function buscarEmpresasProveedor(
  texto: string,
): Promise<EmpresaProveedor[]> {
  return invoke("buscar_empresas_proveedor", { texto });
}

/** El buscador de empresa del ingreso de proveedor: tolera nombres mal
 * escritos (lo decide el núcleo). */
export function buscarEmpresasProveedorSeleccionables(
  texto: string,
): Promise<EmpresaProveedor[]> {
  return invoke("buscar_empresas_proveedor_seleccionables", { texto });
}

/** Las empresas que se parecen a `nombre`, para preguntar "¿es alguna de
 * estas?" antes de crear una nueva. */
export function empresasProveedorParecidas(
  nombre: string,
): Promise<EmpresaProveedor[]> {
  return invoke("empresas_proveedor_parecidas", { nombre });
}

export async function crearEmpresaProveedor(nombre: string): Promise<number> {
  const id = await invoke<number>("crear_empresa_proveedor", { nombre });
  avisarCambioLocal();
  return id;
}

/** Activa o desactiva una empresa proveedora (Administrador o Root; el
 * núcleo lo verifica). */
export async function establecerEmpresaProveedorActiva(id: number, activa: boolean): Promise<void> {
  await invoke("establecer_empresa_proveedor_activa", { id, activa });
  avisarCambioLocal();
}

export async function registrarIngresoProveedor(
  solicitud: SolicitudIngresoProveedor,
): Promise<number> {
  const id = await invoke<number>("registrar_ingreso_proveedor", { solicitud });
  avisarCambioLocal();
  return id;
}

export async function registrarSalidaProveedor(id: number): Promise<void> {
  await invoke("registrar_salida_proveedor", { id });
  avisarCambioLocal();
}

export function listarProveedoresActivos(): Promise<ProveedorActivoResumen[]> {
  return invoke("listar_proveedores_activos");
}

/** Fila de la pantalla "Activos". */
export type FilaProveedorActiva = ProveedorActivoResumen;

/** Clave estable para listas de React (`key`) y grillas. */
export function claveFilaProveedorActiva(fila: FilaProveedorActiva): string {
  return String(fila.id);
}

export function listarTodosLosProveedoresActivos(): Promise<FilaProveedorActiva[]> {
  return listarProveedoresActivos();
}

export function cerrarFilaProveedorActiva(fila: FilaProveedorActiva): Promise<void> {
  return registrarSalidaProveedor(fila.id);
}

// ---- Historial ----

/** Espejo de `comandos::proveedores::HistorialIngresoProveedor`: un ingreso
 * de proveedor (abierto o cerrado) de este equipo. */
export interface HistorialIngresoProveedor {
  uuid: string;
  cedula: string;
  nombre: string;
  empresa_nombre: string;
  placa: string | null;
  gafete_numero: number;
  /** ISO 8601 (UTC). */
  fecha_hora_ingreso: string;
  fecha_hora_salida: string | null;
  usuario_ingreso_nombre: string;
  usuario_salida_nombre: string | null;
}

/** `desde`/`hasta`: "YYYY-MM-DD" o `undefined` para no acotar ese extremo
 * (ver `rango_utc`). */
export function listarHistorialIngresosProveedor(
  desde?: string,
  hasta?: string,
): Promise<HistorialIngresoProveedor[]> {
  return invoke("listar_historial_ingresos_proveedor", {
    desde: desde ?? null,
    hasta: hasta ?? null,
  });
}
