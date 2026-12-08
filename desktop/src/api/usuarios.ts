import { invoke } from "./invocar";
import type { RolUsuario } from "./autenticacion";
import { avisarCambioLocal } from "../eventosLocales";

// Espejo de comandos/usuarios.rs.

export interface UsuarioResumen {
  id: number;
  cedula: string;
  nombre: string;
  rol: RolUsuario;
  activo: boolean;
  /** Todavía no cambió la clave temporal que se le dio. */
  clave_temporal_pendiente: boolean;
}

export interface UsuarioCreado {
  id: number;
  /** Sólo se ve esta vez: hay que dársela a la persona. */
  clave_temporal: string;
}

export function listarUsuarios(): Promise<UsuarioResumen[]> {
  return invoke("listar_usuarios");
}

export async function crearUsuario(
  cedula: string,
  nombre: string,
  rol: RolUsuario,
): Promise<UsuarioCreado> {
  const creado = await invoke<UsuarioCreado>("crear_usuario", { cedula, nombre, rol });
  avisarCambioLocal();
  return creado;
}

export async function editarUsuario(
  id: number,
  datos: { cedula: string; nombre: string; rol: RolUsuario; activo: boolean },
): Promise<void> {
  await invoke("editar_usuario", { id, ...datos });
  avisarCambioLocal();
}

/** Devuelve la clave temporal nueva (sólo se ve esta vez). */
export async function restablecerPasswordUsuario(id: number): Promise<string> {
  const clave = await invoke<string>("restablecer_password_usuario", { id });
  avisarCambioLocal();
  return clave;
}
