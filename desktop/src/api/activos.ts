import { listarIngresosActivos, registrarSalida } from "./ingresos";
import type { IngresoActivoResumen } from "./ingresos";

/** Un contratista adentro, tal como lo lista el núcleo. Las columnas de AG Grid
 * (`Activos.tsx`) y la búsqueda de `SalidaModal.tsx` usan esta misma fila. */
export type FilaActiva = IngresoActivoResumen;

export async function listarTodosLosActivos(): Promise<{
  filas: FilaActiva[];
  total: number;
}> {
  const pagina = await listarIngresosActivos();
  return { filas: pagina.items, total: pagina.total };
}

/** Clave estable para listas de React (`key`) y grillas. */
export function claveFilaActiva(fila: FilaActiva): string {
  return String(fila.registro_id);
}

export async function cerrarFilaActiva(fila: FilaActiva): Promise<void> {
  await registrarSalida(fila.registro_id);
}
