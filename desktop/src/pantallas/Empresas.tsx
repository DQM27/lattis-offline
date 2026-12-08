import { useCallback, useMemo, useState } from "react";
import { Plus } from "lucide-react";
import type { ColDef } from "ag-grid-community";
import Tabla from "../componentes/Tabla";
import { useCargaAlCambiar } from "../componentes/useCargaAlCambiar";
import { useBarraEstado } from "../contexto/BarraEstadoContexto";
import { textoConteo, useConteoVisible } from "../componentes/conteoTabla";
import FormularioEmpresa from "./FormularioEmpresa";
import FormularioEmpresaProveedor from "./FormularioEmpresaProveedor";
import { buscarEmpresas, establecerEmpresaActiva } from "../api";
import type { EmpresaResumen } from "../api";
import { establecerEmpresaProveedorActiva, listarEmpresasProveedor } from "../api/proveedores";
import InterruptorCelda from "../componentes/InterruptorCelda";
import { avisos } from "../avisos/avisos";
import { useRolUsuario } from "../contexto/SesionContexto";
import { puede } from "../permisos";
import { coincideBusqueda } from "../busqueda";
import type { EmpresaProveedor } from "../api/proveedores";

type TipoEmpresa = "contratista" | "proveedor";
type FilaEmpresa = EmpresaResumen | EmpresaProveedor;

/** "Activa": interruptor para quien puede activar o desactivar empresas
 * (Administrador o Root); para el resto, texto que se puede filtrar ("No"). */
function columnaActiva<T extends FilaEmpresa>(editable: boolean): ColDef<T> {
  if (editable)
    return {
      field: "activo" as ColDef<T>["field"],
      headerName: "Activa",
      flex: 1,
      minWidth: 100,
      cellRenderer: InterruptorCelda,
      cellRendererParams: { critico: true },
      filter: false,
    };
  return {
    colId: "activo",
    headerName: "Activa",
    flex: 1,
    minWidth: 100,
    valueGetter: (p) => (p.data?.activo ? "Sí" : "No"),
    cellStyle: (p) =>
      p.data && !p.data.activo
        ? { color: "var(--error)", fontWeight: 600 }
        : null,
  };
}

const columnasContratista = (editable: boolean): ColDef<EmpresaResumen>[] => [
  {
    field: "nombre",
    headerName: "Nombre",
    flex: 1.6,
    minWidth: 170,
    cellStyle: { textAlign: "left" },
  },
  {
    field: "contratistas",
    headerName: "Contratistas",
    flex: 1.3,
    minWidth: 130,
  },
  columnaActiva<EmpresaResumen>(editable),
];

const columnasProveedor = (editable: boolean): ColDef<EmpresaProveedor>[] => [
  {
    field: "nombre",
    headerName: "Nombre",
    flex: 1.6,
    minWidth: 170,
    cellStyle: { textAlign: "left" },
  },
  columnaActiva<EmpresaProveedor>(editable),
];

/**
 * Una sola pestaña "Empresas" con selector de tipo (contratista/proveedor),
 * mismo criterio que el filtro "Tipo" de Gafetes.tsx -- son dos catálogos
 * separados en el núcleo (`empresas`/`empresas_proveedor`, ver
 * docs/features-futuras/plan-control-proveedores.md), pero no ameritan dos
 * pestañas de sidebar aparte, son la misma clase de pantalla (catálogo con
 * alta). Proveedor no admite renombrar -- el núcleo no lo expone (ver
 * FormularioEmpresaProveedor). Activar o desactivar se hace con el
 * interruptor "Activa" (Administrador o Root; el núcleo lo verifica).
 */
export default function Empresas() {
  const activable = puede(useRolUsuario(), "activarEmpresa");
  const columnasC = useMemo(() => columnasContratista(activable), [activable]);
  const columnasP = useMemo(() => columnasProveedor(activable), [activable]);
  const [tipo, setTipo] = useState<TipoEmpresa>("contratista");
  const [texto, setTexto] = useState("");
  const [filasContratista, setFilasContratista] = useState<EmpresaResumen[]>(
    [],
  );
  const [filasProveedor, setFilasProveedor] = useState<EmpresaProveedor[]>([]);
  const [cargando, setCargando] = useState(true);
  const [formularioAbierto, setFormularioAbierto] = useState<
    "crear" | EmpresaResumen | null
  >(null);

  const filas: FilaEmpresa[] =
    tipo === "contratista" ? filasContratista : filasProveedor;
  // Un solo conteo para las dos grillas: se monta una por vez, y la que
  // entra informa el suyo apenas carga.
  const [conteo, alContar] = useConteoVisible();
  useBarraEstado(cargando ? "Cargando…" : textoConteo(conteo, filas.length, "resultado(s)"));

  const recargar = useCallback(
    (estaVigente: () => boolean = () => true) => {
      setCargando(true);
      const promesa =
        tipo === "contratista"
          ? buscarEmpresas({ texto: texto || undefined }).then((datos) => {
              if (estaVigente()) setFilasContratista(datos);
            })
          : // La lista completa, filtrada acá: la búsqueda del núcleo corta en
            // 20 (es para sugerir mientras se escribe) y esta grilla mostraba
            // sólo las primeras 20 empresas de proveedor (2026-10-30).
            listarEmpresasProveedor().then((datos) => {
              if (!estaVigente()) return;
              setFilasProveedor(
                texto.trim()
                  ? datos.filter((empresa) =>
                      coincideBusqueda(texto, empresa.nombre),
                    )
                  : datos,
              );
            });
      return promesa.finally(() => {
        if (estaVigente()) setCargando(false);
      });
    },
    [texto, tipo],
  );

  useCargaAlCambiar(recargar, true);

  // El interruptor ya cambió la celda; si el núcleo lo rechaza, se recarga
  // para que no quede mostrando algo que no es.
  async function cambiarActiva(fila: FilaEmpresa) {
    try {
      if (tipo === "contratista") await establecerEmpresaActiva(fila.id, fila.activo);
      else await establecerEmpresaProveedorActiva(fila.id, fila.activo);
    } catch (error) {
      avisos.error(error);
      recargar();
    }
  }

  // Orden pedido por el usuario (2026-09-23): "+ Nueva", el buscador y al
  // final el selector de tipo.
  // Misma barra en todas las pantallas (auditoría 2026-11-14, U5): acción
  // principal con su nombre y el filtro a la izquierda, buscador a la derecha.
  const controles = (
    <>
      <button
        type="button"
        className="boton boton-icono"
        onClick={() => setFormularioAbierto("crear")}
      >
        <Plus size={16} aria-hidden="true" />
        {tipo === "contratista" ? "Nueva empresa" : "Nueva empresa proveedora"}
      </button>
      <div className="campo" style={{ flex: "0 1 13rem" }}>
        <select
          aria-label="Tipo de empresa"
          value={tipo}
          onChange={(evento) => {
            setTipo(evento.target.value as TipoEmpresa);
            setTexto("");
          }}
        >
          <option value="contratista">Empresas (contratistas)</option>
          <option value="proveedor">Empresas proveedoras</option>
        </select>
      </div>
    </>
  );

  const buscador = (
    <div className="campo" style={{ flex: "1 1 16rem", minWidth: "10rem", maxWidth: "18rem" }}>
      <input
        placeholder="Nombre…"
        value={texto}
        onChange={(evento) => setTexto(evento.target.value)}
      />
    </div>
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <div className="pantalla-cuerpo" style={{ minHeight: 0, flex: 1 }}>
        <div style={{ flex: 1, minHeight: 0 }}>
          {tipo === "contratista" ? (
            <Tabla<EmpresaResumen>
              cargando={cargando}
              onConteoVisible={alContar}
              filtrosPorColumna
              id="empresas"
              columnas={columnasC}
              filas={filasContratista}
              onCeldaEditada={cambiarActiva}
              onFilaDobleClic={setFormularioAbierto}
              controles={controles}
              accionesDerecha={buscador}
              mensajeVacio="No hay empresas registradas. «Nueva empresa» agrega la primera."
            />
          ) : (
            <Tabla<EmpresaProveedor>
              cargando={cargando}
              onConteoVisible={alContar}
              filtrosPorColumna
              id="empresas-proveedor"
              columnas={columnasP}
              filas={filasProveedor}
              onCeldaEditada={cambiarActiva}
              controles={controles}
              accionesDerecha={buscador}
              mensajeVacio="No hay empresas proveedoras registradas. «Nueva empresa proveedora» agrega la primera."
            />
          )}
        </div>
      </div>

      {formularioAbierto && tipo === "contratista" && (
        <FormularioEmpresa
          empresa={
            formularioAbierto === "crear" ? undefined : formularioAbierto
          }
          onCerrar={() => setFormularioAbierto(null)}
          onGuardado={() => {
            setFormularioAbierto(null);
            recargar();
          }}
        />
      )}

      {formularioAbierto && tipo === "proveedor" && (
        <FormularioEmpresaProveedor
          onCerrar={() => setFormularioAbierto(null)}
          onGuardado={() => {
            setFormularioAbierto(null);
            recargar();
          }}
        />
      )}
    </div>
  );
}
