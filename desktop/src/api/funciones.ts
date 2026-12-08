import { invoke } from "./invocar";
import { avisarCambioLocal } from "../eventosLocales";

// Funciones que Root enciende o apaga. Espejo de `queries::funciones` del
// núcleo y de comandos/funciones.rs.

export type Funcion = "bloqueo_por_acceso";

export interface EstadoFuncion {
  funcion: Funcion;
  activa: boolean;
  /** Último cambio (UTC); `null` si nadie la tocó. */
  cambiada_en: string | null;
  cambiada_por: string | null;
}

export function listarFunciones(): Promise<EstadoFuncion[]> {
  return invoke("listar_funciones");
}

/** ¿Está encendida? Una función que no viene en la lista cuenta como apagada. */
export async function funcionActiva(funcion: Funcion): Promise<boolean> {
  const lista = await listarFunciones();
  return lista.some((estado) => estado.funcion === funcion && estado.activa);
}

/** Sólo Root (el núcleo lo verifica). Avisa a las pantallas abiertas para
 * que muestren u oculten lo que depende de la función. */
export async function establecerFuncion(funcion: Funcion, activa: boolean): Promise<void> {
  await invoke("establecer_funcion", { funcion, activa });
  avisarCambioLocal();
}
