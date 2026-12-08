import { invoke } from "./invocar";

// Respaldos locales cifrados. Espejo de `control_acceso::respaldos` y de
// comandos/respaldos.rs.

export type MotivoRespaldo =
  | "diario"
  | "manual"
  | "antes_de_actualizar"
  | "antes_de_restaurar"
  | "antes_de_recuperar_root";

export interface RespaldoEnCarpeta {
  nombre: string;
  ruta: string;
  /** Fecha y hora de Costa Rica, sin zona: `AAAA-MM-DDTHH:MM:SS`. */
  fecha: string;
  motivo: MotivoRespaldo;
  bytes: number;
}

export interface Retencion {
  diarios: number;
  semanales: number;
  mensuales: number;
}

export const LIMITES_RETENCION = { diarios: [1, 90], semanales: [0, 104], mensuales: [0, 120] } as const;

export interface EstadoRespaldos {
  tiene_clave: boolean;
  carpeta: string;
  respaldos: RespaldoEnCarpeta[];
  retencion: Retencion;
  fallo_automatico: string | null;
}

export interface InfoRespaldo {
  /** UTC. */
  creado_en: string;
  motivo: MotivoRespaldo;
  version_app: string;
  esquema: number;
  tablas: { tabla: string; filas: number }[];
}

export const TEXTO_MOTIVO: Record<MotivoRespaldo, string> = {
  diario: "Automático del día",
  manual: "Manual",
  antes_de_actualizar: "Antes de actualizar",
  antes_de_restaurar: "Antes de restaurar",
  antes_de_recuperar_root: "Antes de recuperar Root",
};

/** `2026-12-08T15:30:15` → `08/12/2026 15:30`. */
export function textoFechaRespaldo(fecha: string): string {
  const [dia, hora = ""] = fecha.split("T");
  const [año, mes, d] = dia.split("-");
  return `${d}/${mes}/${año} ${hora.slice(0, 5)}`;
}

export function textoTamaño(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** Sólo Root. */
export function estadoRespaldos(): Promise<EstadoRespaldos> {
  return invoke("estado_respaldos");
}

/** Sólo Root. Devuelve la clave nueva, para mostrarla una sola vez. */
export function generarClaveRespaldo(): Promise<string> {
  return invoke("generar_clave_respaldo");
}

export function respaldarAhora(): Promise<RespaldoEnCarpeta> {
  return invoke("respaldar_ahora");
}

export function establecerRetencionRespaldos(retencion: Retencion): Promise<void> {
  return invoke("establecer_retencion_respaldos", { retencion });
}

/** Copia el respaldo a `destino` y devuelve dónde quedó. */
export function copiarRespaldo(nombre: string, destino: string): Promise<string> {
  return invoke("copiar_respaldo", { nombre, destino });
}

/** `clave` vacía: la de este equipo. */
export function revisarRespaldo(ruta: string, clave: string): Promise<InfoRespaldo> {
  return invoke("revisar_respaldo", { ruta, clave: clave.trim() || null });
}

/** Deja el respaldo listo; se aplica al reiniciar la app. */
export function restaurarRespaldo(ruta: string, clave: string): Promise<InfoRespaldo> {
  return invoke("restaurar_respaldo", { ruta, clave: clave.trim() || null });
}

/** `false` si no hay clave de recuperación (no se respaldó). */
export function respaldarAntesDeActualizar(): Promise<boolean> {
  return invoke("respaldar_antes_de_actualizar");
}
