/** Tipo de imagen según la extensión de la ruta del carné. */
export function tipoDeClave(clave: string): string {
  return clave.endsWith(".jpg") ? "image/jpeg" : "image/png";
}

/** Mismo tope que el núcleo (`MAXIMO_BYTES_CARNE`). */
export const MAXIMO_ARCHIVO = 8 * 1024 * 1024;

/** Valida el archivo elegido antes de mandarlo; `null` si está bien. */
export function problemaArchivo(archivo: { size: number; type: string }): string | null {
  if (archivo.size > MAXIMO_ARCHIVO) return "La imagen pasa de 8 MB.";
  if (archivo.type && !["image/png", "image/jpeg"].includes(archivo.type))
    return "El archivo debe ser una imagen PNG o JPEG.";
  return null;
}
