import { invoke } from "./invocar";
import { avisarCambioLocal } from "../eventosLocales";

// Personal KOF: quienes pueden llevarse un gafete KOF. Espejo de los
// comandos de encargados en comandos/rutas.rs (el nombre "encargado de
// ruta" es heredado; en pantalla se dice "Personal KOF").

export interface EncargadoRuta {
  id: number;
  codigo_empleado: string;
  nombre: string;
  /** Nunca se captura del lado de escritorio -- ver dto/rutas.rs. */
  cedula: string | null;
  activo: boolean;
}

export interface DatosEncargadoRuta {
  codigo_empleado: string;
  nombre: string;
  activo: boolean;
}

/** Para la pantalla Personal KOF -- trae activos e inactivos.
 * `listarEncargadosRutaSeleccionables` es la contraparte para elegir a quién
 * se le entrega un gafete, donde uno desactivado nunca es una opción válida
 * -- esa decisión la toma el núcleo. */
export function listarEncargadosRuta(): Promise<EncargadoRuta[]> {
  return invoke("listar_encargados_ruta");
}

export function listarEncargadosRutaSeleccionables(): Promise<EncargadoRuta[]> {
  return invoke("listar_encargados_ruta_seleccionables");
}

export async function crearEncargadoRuta(datos: DatosEncargadoRuta): Promise<number> {
  const id = await invoke<number>("crear_encargado_ruta", { datos });
  avisarCambioLocal();
  return id;
}

export async function actualizarEncargadoRuta(
  id: number,
  datos: DatosEncargadoRuta,
): Promise<void> {
  await invoke("actualizar_encargado_ruta", { id, datos });
  avisarCambioLocal();
}
