import { useCallback, useState } from "react";
import { Plus } from "lucide-react";
import type { ColDef } from "ag-grid-community";
import Tabla from "../componentes/Tabla";
import { useCargaAlCambiar } from "../componentes/useCargaAlCambiar";
import { useBarraEstado } from "../contexto/BarraEstadoContexto";
import { textoConteo, useConteoVisible } from "../componentes/conteoTabla";
import { useRolUsuario, useUsuarioId } from "../contexto/SesionContexto";
import { listarUsuarios } from "../api";
import type { UsuarioResumen } from "../api";
import { coincideBusqueda } from "../busqueda";
import { puedeGestionar, rolesAsignables, textoRol } from "../permisos";
import FormularioUsuario from "./FormularioUsuario";
import ClaveTemporalModal from "./ClaveTemporalModal";

const COLUMNAS: ColDef<UsuarioResumen>[] = [
  { field: "cedula", headerName: "Cédula", flex: 1, minWidth: 120 },
  { field: "nombre", headerName: "Nombre", flex: 2, minWidth: 180, cellStyle: { textAlign: "left" } },
  {
    colId: "rol",
    headerName: "Rol",
    flex: 1,
    minWidth: 130,
    valueGetter: (p) => (p.data ? textoRol(p.data.rol) : ""),
  },
  {
    colId: "activo",
    headerName: "Activo",
    flex: 0.8,
    minWidth: 90,
    valueGetter: (p) => (p.data?.activo ? "Sí" : "No"),
    cellStyle: (p) => (p.data && !p.data.activo ? { color: "var(--error)", fontWeight: 600 } : null),
  },
  {
    colId: "clave",
    headerName: "Clave",
    flex: 1.2,
    minWidth: 150,
    valueGetter: (p) => (p.data?.clave_temporal_pendiente ? "Temporal sin cambiar" : "Propia"),
  },
];

/**
 * Usuarios de este equipo (Administrador y Root). Root administra a todos;
 * el Administrador ve a todos pero sólo edita Operadores. Nadie se edita a
 * sí mismo desde acá: la contraseña propia se cambia en el menú de la cuenta.
 */
export default function Usuarios() {
  const rol = useRolUsuario();
  const miId = useUsuarioId();
  const [filas, setFilas] = useState<UsuarioResumen[]>([]);
  const [texto, setTexto] = useState("");
  const [cargando, setCargando] = useState(true);
  const [formulario, setFormulario] = useState<"crear" | UsuarioResumen | null>(null);
  const [clave, setClave] = useState<{ nombre: string; clave: string } | null>(null);
  const [conteo, alContar] = useConteoVisible();

  const visibles = texto.trim()
    ? filas.filter((usuario) => coincideBusqueda(texto, `${usuario.cedula} ${usuario.nombre}`))
    : filas;
  useBarraEstado(cargando ? "Cargando…" : textoConteo(conteo, visibles.length, "usuario(s)"));

  const recargar = useCallback(async (estaVigente: () => boolean = () => true) => {
    setCargando(true);
    try {
      const datos = await listarUsuarios();
      if (estaVigente()) setFilas(datos);
    } finally {
      if (estaVigente()) setCargando(false);
    }
  }, []);
  useCargaAlCambiar(recargar, true);

  function abrir(usuario: UsuarioResumen) {
    if (usuario.id !== miId && puedeGestionar(rol, usuario.rol)) setFormulario(usuario);
  }

  const controles =
    rolesAsignables(rol).length > 0 ? (
      <button type="button" className="boton boton-icono" onClick={() => setFormulario("crear")}>
        <Plus size={16} aria-hidden="true" />
        Nuevo usuario
      </button>
    ) : null;

  const buscador = (
    <div className="campo" style={{ flex: "1 1 16rem", minWidth: "10rem", maxWidth: "18rem" }}>
      <input placeholder="Cédula o nombre…" value={texto} onChange={(evento) => setTexto(evento.target.value)} />
    </div>
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <div className="pantalla-cuerpo" style={{ minHeight: 0, flex: 1 }}>
        <div style={{ flex: 1, minHeight: 0 }}>
          <Tabla<UsuarioResumen>
            cargando={cargando}
            onConteoVisible={alContar}
            filtrosPorColumna
            id="usuarios"
            columnas={COLUMNAS}
            filas={visibles}
            idFila={(usuario) => String(usuario.id)}
            onFilaDobleClic={abrir}
            controles={controles}
            accionesDerecha={buscador}
            mensajeVacio="No hay usuarios."
          />
        </div>
      </div>

      {formulario && (
        <FormularioUsuario
          usuario={formulario === "crear" ? undefined : formulario}
          onCerrar={() => setFormulario(null)}
          onGuardado={() => {
            setFormulario(null);
            void recargar();
          }}
          onClaveTemporal={(nombre, nueva) => setClave({ nombre, clave: nueva })}
        />
      )}

      {clave && (
        <ClaveTemporalModal nombre={clave.nombre} clave={clave.clave} onCerrar={() => setClave(null)} />
      )}
    </div>
  );
}
