import { check } from "@tauri-apps/plugin-updater";
import type { Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { respaldarAntesDeActualizar } from "./respaldos";

export type { Update };

// Consulta plugins.updater.endpoints (tauri.conf.json): el latest.json del
// almacenamiento de descargas, nada en GitHub (ver
// docs/actualizaciones-escritorio.md). `null` = ya está en la última versión, o el
// check falló (sin conexión, por ejemplo) — quien llama decide si avisar.
export function buscarActualizacion(): Promise<Update | null> {
  return check();
}

/** Falló el respaldo previo: no se instaló nada. */
export class ErrorRespaldoPrevio extends Error {}

/** Respalda la base, descarga, instala y reinicia la app en la versión
 * nueva. Si el respaldo falla no se instala nada. La firma ya se verificó
 * adentro de `downloadAndInstall()` contra `plugins.updater.pubkey` — si no
 * coincide, tira y esta promesa rechaza sin instalar nada. */
export async function instalarActualizacion(actualizacion: Update): Promise<void> {
  try {
    await respaldarAntesDeActualizar();
  } catch (causa) {
    throw new ErrorRespaldoPrevio(`No se actualizó: falló el respaldo previo (${String(causa)})`);
  }
  await actualizacion.downloadAndInstall();
  await relaunch();
}

/** Reinicia la app. Lo usa la reconexión en otra unidad: al arrancar, el
 * núcleo borra la base de la unidad anterior y baja la nueva. */
export function reiniciarApp(): Promise<void> {
  return relaunch();
}
