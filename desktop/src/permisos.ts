import type { RolUsuario } from "./api";

// Espejo de `domain::autorizacion` del núcleo, sólo para mostrar u ocultar
// lo que el rol no puede usar. Quien decide de verdad es el núcleo: aunque
// la interfaz mostrara un botón de más, el comando lo rechaza.

export type Permiso =
  | "editarCedulaContratista"
  | "accesoContratista"
  | "activarEmpresa"
  | "verAuditoria"
  | "personalKof"
  | "cargarCarnePraind"
  | "usuarios"
  | "funciones";

/** Encender o apagar funciones es sólo de Root; todo lo demás de `Permiso`,
 * de Administrador o Root. */
export function puede(rol: RolUsuario | null, permiso: Permiso): boolean {
  if (permiso === "funciones") return rol === "Root";
  return rol === "Root" || rol === "Administrador";
}

/** Root administra a cualquiera; Administrador, sólo a Operadores. */
export function puedeGestionar(rol: RolUsuario | null, objetivo: RolUsuario): boolean {
  if (rol === "Root") return true;
  return rol === "Administrador" && objetivo === "Operador";
}

/** Los roles que `rol` puede asignar a un usuario. */
export function rolesAsignables(rol: RolUsuario | null): RolUsuario[] {
  return (["Operador", "Administrador", "Root"] as const).filter((objetivo) =>
    puedeGestionar(rol, objetivo),
  );
}

export function textoRol(rol: RolUsuario): string {
  switch (rol) {
    case "Root":
      return "ROOT";
    case "Administrador":
      return "ADMINISTRADOR";
    case "Operador":
      return "OPERADOR";
  }
}
