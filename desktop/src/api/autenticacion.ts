import { invoke } from "./invocar";

// Espejo de comandos/autenticacion.rs.

export type RolUsuario = "Root" | "Administrador" | "Operador";

export interface UsuarioSesion {
  id: number;
  cedula: string;
  nombre: string;
  rol: RolUsuario;
}

/// Espejo de `comandos::autenticacion::ErrorLogin` -- `login` rechaza la
/// promesa con esto (no con un `Error` de JS), ver su uso en `Login.tsx`.
export interface ErrorLogin {
  mensaje: string;
}

export function esErrorLogin(error: unknown): error is ErrorLogin {
  return typeof error === "object" && error !== null && "mensaje" in error;
}

/// Espejo de `comandos::autenticacion::ResultadoLogin` --
/// `debe_cambiar_password` fuerza el paso de cambio de contraseña antes de
/// dejar operar (el usuario entró con una clave temporal).
export interface ResultadoLogin {
  sesion: UsuarioSesion;
  debe_cambiar_password: boolean;
}

export function requiereConfiguracionInicial(): Promise<boolean> {
  return invoke("requiere_configuracion_inicial");
}

/// Crea el superusuario (ROOT) en una base sin usuarios.
/** Devuelve la clave de recuperación de los respaldos, que nace con el
 * superusuario; `null` si no se pudo guardar (se genera luego en Sistema). */
export function crearRootInicial(
  cedula: string,
  nombre: string,
  password: string,
): Promise<string | null> {
  return invoke("crear_root_inicial", { cedula, nombre, password });
}

/// Cierra la ventana de splash (HTML estático, sin bundle de JS) y muestra
/// la principal -- se llama una sola vez, apenas `App.tsx` sabe qué pantalla
/// mostrar (ver ese archivo). No es un comando de dominio (no toca
/// `AppCore`), vive suelto en `lib.rs` del lado Rust.
export function mostrarVentanaPrincipal(): Promise<void> {
  return invoke("mostrar_ventana_principal");
}

export function login(cedula: string, password: string): Promise<ResultadoLogin> {
  return invoke("login", { cedula, password });
}

/// Cambio de la propia contraseña -- tanto el obligatorio tras entrar con
/// una temporal (`debe_cambiar_password`) como el rutinario. El núcleo
/// revalida `passwordActual` antes de aceptar la nueva: no alcanza con tener
/// la sesión abierta.
export function cambiarPassword(passwordActual: string, passwordNueva: string): Promise<void> {
  return invoke("cambiar_password", { passwordActual, passwordNueva });
}

export function cerrarSesion(): Promise<void> {
  return invoke("cerrar_sesion");
}
