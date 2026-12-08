import { useState } from "react";
import { KeyRound } from "lucide-react";
import Modal from "../componentes/Modal";
import { crearUsuario, editarUsuario, restablecerPasswordUsuario } from "../api";
import type { RolUsuario, UsuarioResumen } from "../api";
import { useRolUsuario } from "../contexto/SesionContexto";
import { rolesAsignables, textoRol } from "../permisos";
import { escribirNombreEnCampo } from "../nombres";

/**
 * Alta o edición de un usuario. El alta no pide contraseña: el núcleo genera
 * una clave temporal que se muestra al guardar. En edición, «Dar clave
 * temporal» reemplaza la contraseña de la persona por una nueva temporal.
 */
export default function FormularioUsuario({
  usuario,
  onGuardado,
  onClaveTemporal,
  onCerrar,
}: {
  /** Si viene, es edición; si no, alta. */
  usuario?: UsuarioResumen;
  onGuardado: () => void;
  /** Hay una clave temporal que mostrar (alta o restablecida). */
  onClaveTemporal: (nombre: string, clave: string) => void;
  onCerrar: () => void;
}) {
  const rolSesion = useRolUsuario();
  const roles = rolesAsignables(rolSesion);
  const [cedula, setCedula] = useState(usuario?.cedula ?? "");
  const [nombre, setNombre] = useState(usuario?.nombre ?? "");
  const [rol, setRol] = useState<RolUsuario>(usuario?.rol ?? roles[0] ?? "Operador");
  const [activo, setActivo] = useState(usuario?.activo ?? true);
  const [confirmarClave, setConfirmarClave] = useState(false);
  const [enviando, setEnviando] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const completo = cedula.trim() !== "" && nombre.trim() !== "";

  async function correr(tarea: () => Promise<void>) {
    setEnviando(true);
    setError(null);
    try {
      await tarea();
    } catch (causa) {
      setError(String(causa));
      setEnviando(false);
    }
  }

  const guardar = (evento: React.FormEvent) => {
    evento.preventDefault();
    if (!completo) return;
    void correr(async () => {
      if (usuario) {
        await editarUsuario(usuario.id, { cedula: cedula.trim(), nombre: nombre.trim(), rol, activo });
        onGuardado();
      } else {
        const creado = await crearUsuario(cedula.trim(), nombre.trim(), rol);
        onGuardado();
        onClaveTemporal(nombre.trim().toUpperCase(), creado.clave_temporal);
      }
    });
  };

  const darClaveTemporal = () => {
    if (!usuario) return;
    void correr(async () => {
      const clave = await restablecerPasswordUsuario(usuario.id);
      onGuardado();
      onClaveTemporal(usuario.nombre, clave);
    });
  };

  return (
    <Modal titulo={usuario ? "Editar usuario" : "Nuevo usuario"} onCerrar={onCerrar}>
      <form onSubmit={guardar} style={{ display: "flex", flexDirection: "column", gap: "0.75rem" }}>
        <label className="campo">
          Cédula
          <input
            value={cedula}
            onChange={(evento) => setCedula(evento.target.value)}
            autoFocus
            autoComplete="off"
            disabled={enviando}
          />
        </label>

        <label className="campo">
          Nombre
          <input
            value={nombre}
            onChange={(evento) => {
              escribirNombreEnCampo(evento.target);
              setNombre(evento.target.value);
            }}
            autoComplete="off"
            disabled={enviando}
          />
        </label>

        <label className="campo">
          Rol
          <select
            value={rol}
            onChange={(evento) => setRol(evento.target.value as RolUsuario)}
            disabled={enviando || roles.length <= 1}
          >
            {roles.map((opcion) => (
              <option key={opcion} value={opcion}>
                {textoRol(opcion)}
              </option>
            ))}
          </select>
        </label>

        {usuario && (
          <label style={{ display: "flex", alignItems: "center", gap: "0.5rem" }}>
            <input
              type="checkbox"
              checked={activo}
              onChange={(evento) => setActivo(evento.target.checked)}
              disabled={enviando}
            />
            Activo (puede iniciar sesión)
          </label>
        )}

        {!usuario && (
          <p style={{ margin: 0, color: "var(--muted)", fontSize: "var(--tam-sm)" }}>
            Al guardar se genera una clave temporal para entregarle a la persona.
          </p>
        )}

        {usuario && confirmarClave && (
          <p style={{ margin: 0, color: "var(--advertencia)" }}>
            La contraseña actual de {usuario.nombre} dejará de servir. ¿Darle una clave temporal
            nueva?
          </p>
        )}

        {error && (
          <p role="alert" style={{ margin: 0, color: "var(--error)" }}>
            {error}
          </p>
        )}

        <div style={{ display: "flex", justifyContent: "space-between", gap: "0.5rem" }}>
          <div>
            {usuario &&
              (confirmarClave ? (
                <div style={{ display: "flex", gap: "0.5rem" }}>
                  <button type="button" className="boton" onClick={() => setConfirmarClave(false)}>
                    No
                  </button>
                  <button
                    type="button"
                    className="boton boton-primario"
                    onClick={darClaveTemporal}
                    disabled={enviando}
                  >
                    Sí, dar clave
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  className="boton boton-icono"
                  onClick={() => setConfirmarClave(true)}
                  disabled={enviando}
                >
                  <KeyRound size={16} aria-hidden="true" />
                  Dar clave temporal
                </button>
              ))}
          </div>
          <div style={{ display: "flex", gap: "0.5rem" }}>
            <button type="button" className="boton" onClick={onCerrar}>
              Cancelar
            </button>
            <button
              type="submit"
              className="boton boton-primario"
              disabled={enviando || !completo || confirmarClave}
            >
              {enviando ? "Guardando…" : "Guardar"}
            </button>
          </div>
        </div>
      </form>
    </Modal>
  );
}
