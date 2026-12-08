import { invoke } from "./invocar";
import { avisarCambioLocal } from "../eventosLocales";

// Primera carga desde la versión en línea. Espejo de comandos/importacion.rs.

export interface ResumenImportacion {
  empresas: number;
  empresas_proveedor: number;
  usuarios: number;
  contratistas: number;
  contratistas_sin_acceso: number;
  gafetes: number;
  personal_kof: number;
  ingresos: number;
  ingresos_abiertos: number;
  ingresos_proveedor: number;
  ingresos_correo: number;
  prestamos_kof: number;
}

/** ¿La base todavía no tiene datos (se puede importar)? */
export function baseListaParaImportar(): Promise<boolean> {
  return invoke("base_lista_para_importar");
}

/** Sólo Root. Todo o nada: si algo falla, la base queda como estaba. */
export async function importarDesdeNube(carpeta: string): Promise<ResumenImportacion> {
  const resumen = await invoke<ResumenImportacion>("importar_desde_nube", { carpeta });
  avisarCambioLocal();
  return resumen;
}
