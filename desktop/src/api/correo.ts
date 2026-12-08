import { invoke } from "./invocar";
import { avisarCambioLocal } from "../eventosLocales";

// Espejo de comandos/correo.rs y dto/correo.rs -- ingreso "por correo":
// visita autorizada por correo (generalmente entrevistas de RH), comodín
// mientras se termina el módulo de Visitas. Mismo molde que api/proveedores.ts,
// con el motivo en vez de la empresa y gafete de visita.

/** Fila de la pantalla "Por correo" (`RegistroIngresoCorreoActivoResumen`). */
export interface CorreoActivoResumen {
  id: number;
  cedula: string;
  nombre: string;
  motivo: string;
  placa: string | null;
  gafete_numero: number;
  /** ISO 8601 (UTC). */
  fecha_hora_ingreso: string;
  usuario_ingreso_nombre: string;
}

/** Espejo de `SolicitudIngresoCorreoEntrada` (dto/correo.rs). */
export interface SolicitudIngresoCorreo {
  cedula: string;
  nombre: string;
  motivo: string;
  /** `null` o vacía = llegó a pie. */
  placa: string | null;
  gafete_numero: number;
}

export async function registrarIngresoCorreo(solicitud: SolicitudIngresoCorreo): Promise<number> {
  const id = await invoke<number>("registrar_ingreso_correo", { solicitud });
  avisarCambioLocal();
  return id;
}

export async function registrarSalidaCorreo(id: number): Promise<void> {
  await invoke("registrar_salida_correo", { id });
  avisarCambioLocal();
}

export function listarCorreosActivos(): Promise<CorreoActivoResumen[]> {
  return invoke("listar_correos_activos");
}

/** Fila de la pantalla "Activos". */
export type FilaCorreoActiva = CorreoActivoResumen;

/** Clave estable para la grilla. */
export function claveFilaCorreoActiva(fila: FilaCorreoActiva): string {
  return String(fila.id);
}

export function listarTodosLosCorreosActivos(): Promise<FilaCorreoActiva[]> {
  return listarCorreosActivos();
}

export function cerrarFilaCorreoActiva(fila: FilaCorreoActiva): Promise<void> {
  return registrarSalidaCorreo(fila.id);
}

// ---- Historial ----

/** Espejo de `comandos::correo::HistorialIngresoCorreo`: un ingreso por
 * correo (abierto o cerrado) de este equipo. */
export interface HistorialIngresoCorreo {
  uuid: string;
  cedula: string;
  nombre: string;
  motivo: string;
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
export function listarHistorialIngresosCorreo(
  desde?: string,
  hasta?: string,
): Promise<HistorialIngresoCorreo[]> {
  return invoke("listar_historial_ingresos_correo", {
    desde: desde ?? null,
    hasta: hasta ?? null,
  });
}
