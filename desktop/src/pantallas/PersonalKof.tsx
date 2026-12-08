import { useCallback, useMemo, useState } from "react";
import { useHotkeys } from "react-hotkeys-hook";
import { Plus } from "lucide-react";
import type { ColDef } from "ag-grid-community";
import { avisos } from "../avisos/avisos";
import Tabla from "../componentes/Tabla";
import InterruptorCelda from "../componentes/InterruptorCelda";
import { useCargaAlCambiar } from "../componentes/useCargaAlCambiar";
import { useBarraEstado } from "../contexto/BarraEstadoContexto";
import { textoConteo, useConteoVisible } from "../componentes/conteoTabla";
import FormularioEncargadoRuta from "./FormularioEncargadoRuta";
import { actualizarEncargadoRuta, listarEncargadosRuta } from "../api";
import type { EncargadoRuta } from "../api";

/**
 * Catálogo de Personal KOF: quienes pueden llevarse un gafete KOF. Sólo
 * Administrador o Root llegan acá (ver `permiso` en App.tsx); el núcleo
 * vuelve a verificarlo (`Operacion::GestionarPersonalKof`). El interruptor
 * "Activo" cambia en la propia celda; doble clic abre el formulario.
 */
export default function PersonalKof() {
  const [busqueda, setBusqueda] = useState("");
  const [filas, setFilas] = useState<EncargadoRuta[]>([]);
  const [cargando, setCargando] = useState(true);
  const [formulario, setFormulario] = useState<"crear" | EncargadoRuta | null>(null);

  const [conteo, alContar] = useConteoVisible();
  useBarraEstado(cargando ? "Cargando…" : textoConteo(conteo, filas.length, "resultado(s)"));

  useHotkeys("ctrl+n", () => setFormulario("crear"), { preventDefault: true });

  // La lista completa (activos e inactivos), para poder reactivar.
  const recargar = useCallback((estaVigente: () => boolean = () => true) => {
    setCargando(true);
    return listarEncargadosRuta()
      .then((datos) => {
        if (estaVigente()) setFilas(datos);
      })
      .finally(() => {
        if (estaVigente()) setCargando(false);
      });
  }, []);

  useCargaAlCambiar(recargar, true);

  async function manejarEdicion(fila: EncargadoRuta) {
    try {
      await actualizarEncargadoRuta(fila.id, {
        codigo_empleado: fila.codigo_empleado,
        nombre: fila.nombre,
        activo: fila.activo,
      });
    } catch (error) {
      // El interruptor ya cambió la celda: se recarga para no mostrar algo
      // que el núcleo rechazó.
      avisos.error(error);
      recargar();
    }
  }

  const columnas: ColDef<EncargadoRuta>[] = useMemo(
    () => [
      {
        field: "codigo_empleado",
        headerName: "Código de empleado",
        flex: 1,
        minWidth: 140,
        cellStyle: { textAlign: "left" },
      },
      { field: "nombre", headerName: "Nombre", flex: 1.6, minWidth: 170, cellStyle: { textAlign: "left" } },
      {
        field: "activo",
        headerName: "Activo",
        flex: 0.8,
        minWidth: 100,
        cellRenderer: InterruptorCelda,
        cellRendererParams: { critico: true },
        filter: false,
      },
    ],
    [],
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <div className="pantalla-cuerpo" style={{ minHeight: 0, flex: 1 }}>
        <div style={{ flex: 1, minHeight: 0 }}>
          <Tabla<EncargadoRuta>
            cargando={cargando}
            id="personal-kof"
            onConteoVisible={alContar}
            columnas={columnas}
            filas={filas}
            busqueda={busqueda}
            filtrosPorColumna
            onCeldaEditada={manejarEdicion}
            onFilaDobleClic={setFormulario}
            mensajeVacio="No hay Personal KOF registrado. «Nuevo» agrega el primero."
            controles={
              <button
                type="button"
                className="boton boton-icono"
                title="Ctrl+N"
                onClick={() => setFormulario("crear")}
              >
                <Plus size={16} aria-hidden="true" />
                Nuevo
              </button>
            }
            accionesDerecha={
              <div className="campo" style={{ flex: "1 1 16rem", minWidth: "10rem", maxWidth: "18rem" }}>
                <input
                  placeholder="Código o nombre…"
                  value={busqueda}
                  onChange={(evento) => setBusqueda(evento.target.value)}
                />
              </div>
            }
          />
        </div>
      </div>

      {formulario && (
        <FormularioEncargadoRuta
          encargado={formulario === "crear" ? undefined : formulario}
          onCerrar={() => setFormulario(null)}
          onGuardado={() => {
            setFormulario(null);
            recargar();
          }}
        />
      )}
    </div>
  );
}
