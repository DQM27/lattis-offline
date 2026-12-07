import { invoke } from "./invocar";
import { avisarCambioLocal } from "../eventosLocales";

// Espejo de comandos/gafetes_provisionales.rs: un solo campo bloqueante
// (el Personal KOF que recibe el gafete), sin wizard de pasos.

export interface PrestamoGafeteProvisionalActivoResumen {
  id: number;
  encargado_nombre: string;
  encargado_codigo_empleado: string;
  gafete_numero: number;
  /** ISO 8601 (UTC) — convertir con `new Date(...)` antes de mostrar. */
  fecha_hora_entrega: string;
  usuario_entrega_nombre: string;
}

export function entregarGafeteProvisional(
  encargadoId: number,
  gafeteNumero: number,
): Promise<number> {
  return invoke<number>("entregar_gafete_provisional", {
    encargadoId,
    gafeteNumero,
  }).then((id) => {
    avisarCambioLocal();
    return id;
  });
}

export async function registrarDevolucionGafeteProvisional(id: number): Promise<void> {
  await invoke("registrar_devolucion_gafete_provisional", { id });
  avisarCambioLocal();
}

export function listarGafetesProvisionalesActivos(): Promise<
  PrestamoGafeteProvisionalActivoResumen[]
> {
  return invoke("listar_gafetes_provisionales_activos");
}

/** Fila de la pantalla "Activos". */
export type FilaGafeteProvisionalActiva = PrestamoGafeteProvisionalActivoResumen;

/** Clave estable para listas de React (`key`). */
export function claveFilaGafeteProvisionalActiva(fila: FilaGafeteProvisionalActiva): string {
  return String(fila.id);
}

export function listarTodosLosGafetesProvisionalesActivos(): Promise<
  FilaGafeteProvisionalActiva[]
> {
  return listarGafetesProvisionalesActivos();
}

export function cerrarFilaGafeteProvisionalActiva(
  fila: FilaGafeteProvisionalActiva,
): Promise<void> {
  return registrarDevolucionGafeteProvisional(fila.id);
}

// ---- Historial ----

/** Espejo de `comandos::gafetes_provisionales::PrestamoGafeteProvisionalHistorial`:
 * un préstamo (abierto o devuelto) de este equipo. */
export interface PrestamoGafeteProvisionalHistorial {
  uuid: string;
  encargado_nombre: string;
  encargado_codigo_empleado: string;
  gafete_numero: number;
  fecha_hora_entrega: string;
  usuario_entrega_nombre: string;
  fecha_hora_devolucion: string | null;
  usuario_devolucion_nombre: string | null;
}

/** `desde`/`hasta`: "YYYY-MM-DD" o `undefined` para no acotar ese extremo,
 * mismo criterio que `listarHistorial` (ver `rango_utc`). */
export function listarGafetesProvisionalesHistorial(
  desde?: string,
  hasta?: string,
): Promise<PrestamoGafeteProvisionalHistorial[]> {
  return invoke("listar_gafetes_provisionales_historial", {
    desde: desde ?? null,
    hasta: hasta ?? null,
  });
}
