import { useCallback, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { avisos } from "../avisos/avisos";
import Modal from "../componentes/Modal";
import { useCargaAlCambiar } from "../componentes/useCargaAlCambiar";
import { useBarraEstado } from "../contexto/BarraEstadoContexto";
import { establecerFuncion, listarFunciones } from "../api/funciones";
import type { EstadoFuncion, Funcion } from "../api/funciones";
import { baseListaParaImportar, importarDesdeNube } from "../api/importacion";
import type { ResumenImportacion } from "../api/importacion";
import Respaldos from "./Respaldos";
import { fechaLocalYMD, textoFechaDDMMYYYY } from "../tiempo";

/** Qué hace cada función, dicho para quien la enciende. */
const DESCRIPCION_FUNCIONES: Record<Funcion, { titulo: string; detalle: string }> = {
  bloqueo_por_acceso: {
    titulo: "Bloqueo por acceso",
    detalle:
      "Permite marcar a un contratista «sin acceso» para que la portería no lo deje entrar " +
      "(tampoco como proveedor o por correo con la misma cédula). Apagada, nadie queda " +
      "bloqueado por esa marca y la opción «Acceso» no aparece en Contratistas; las marcas " +
      "que ya existían se conservan y vuelven a aplicarse al encenderla.",
  },
};

function textoUltimoCambio(estado: EstadoFuncion): string {
  if (!estado.cambiada_en || !estado.cambiada_por) return "Sin cambios desde la instalación";
  const hora = new Date(estado.cambiada_en).toLocaleTimeString("es-CR", {
    hour: "2-digit",
    minute: "2-digit",
  });
  return `Último cambio: ${estado.cambiada_por}, ${textoFechaDDMMYYYY(fechaLocalYMD(estado.cambiada_en))} ${hora}`;
}

/** Lo importado, en el orden en que se lee mejor. */
function lineasResumen(resumen: ResumenImportacion): string[] {
  return [
    `${resumen.contratistas} contratistas (${resumen.contratistas_sin_acceso} con la marca «sin acceso»)`,
    `${resumen.empresas} empresas y ${resumen.empresas_proveedor} empresas proveedoras`,
    `${resumen.ingresos} ingresos de contratistas (${resumen.ingresos_abiertos} siguen adentro)`,
    `${resumen.ingresos_proveedor} ingresos de proveedores y ${resumen.ingresos_correo} por correo`,
    `${resumen.personal_kof} Personal KOF y ${resumen.prestamos_kof} préstamos de gafete KOF`,
    `${resumen.gafetes} gafetes`,
    `${resumen.usuarios} usuarios (sin clave: dele a cada uno una temporal desde Usuarios)`,
  ];
}

/**
 * Funciones que se encienden o apagan para todo el sistema. Sólo Root llega
 * acá (ver `permiso` en App.tsx); el núcleo lo vuelve a verificar
 * (`Operacion::GestionarFunciones`).
 */
export default function Funciones() {
  const [funciones, setFunciones] = useState<EstadoFuncion[]>([]);
  const [cargando, setCargando] = useState(true);
  const [guardando, setGuardando] = useState<Funcion | null>(null);
  const [porConfirmar, setPorConfirmar] = useState<EstadoFuncion | null>(null);
  const [puedeImportar, setPuedeImportar] = useState(false);
  const [importando, setImportando] = useState(false);
  const [resumen, setResumen] = useState<ResumenImportacion | null>(null);

  useBarraEstado(cargando ? "Cargando…" : `${funciones.length} función(es)`);

  const recargar = useCallback((estaVigente: () => boolean = () => true) => {
    setCargando(true);
    return Promise.all([listarFunciones(), baseListaParaImportar()])
      .then(([datos, lista]) => {
        if (!estaVigente()) return;
        setFunciones(datos);
        setPuedeImportar(lista);
      })
      .finally(() => {
        if (estaVigente()) setCargando(false);
      });
  }, []);

  useCargaAlCambiar(recargar, true);

  async function alternar(estado: EstadoFuncion) {
    const { titulo } = DESCRIPCION_FUNCIONES[estado.funcion];
    setPorConfirmar(null);
    setGuardando(estado.funcion);
    try {
      await establecerFuncion(estado.funcion, !estado.activa);
      avisos.exito(`«${titulo}» ${estado.activa ? "apagada" : "encendida"}`);
    } catch (error) {
      avisos.error(error);
    } finally {
      setGuardando(null);
      recargar();
    }
  }

  async function importar() {
    const carpeta = await open({
      directory: true,
      title: "Carpeta con los datos de la versión en línea",
    });
    if (typeof carpeta !== "string") return;
    setImportando(true);
    try {
      setResumen(await importarDesdeNube(carpeta));
      avisos.exito("Datos importados");
    } catch (error) {
      avisos.error(error);
    } finally {
      setImportando(false);
      recargar();
    }
  }

  return (
    <div className="pantalla-cuerpo" style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
      {(puedeImportar || resumen) && (
        <section
          style={{
            display: "flex",
            flexDirection: "column",
            gap: "0.5rem",
            padding: "1rem",
            border: "1px solid var(--borde)",
            borderRadius: "8px",
            maxWidth: "48rem",
          }}
        >
          <strong style={{ color: "var(--texto)" }}>Importar datos de la versión en línea</strong>
          {resumen ? (
            <>
              <span style={{ color: "var(--texto)" }}>Se importó:</span>
              <ul style={{ margin: 0, color: "var(--texto)" }}>
                {lineasResumen(resumen).map((linea) => (
                  <li key={linea}>{linea}</li>
                ))}
              </ul>
            </>
          ) : (
            <>
              <span style={{ color: "var(--texto)" }}>
                Elija la carpeta con los archivos exportados (una tabla por archivo,
                «contratistas.jsonl», «ingresos.jsonl», …). Se importa todo o nada, y sólo
                mientras la base no tenga datos.
              </span>
              <div>
                <button
                  type="button"
                  className="boton boton-primario"
                  disabled={importando}
                  onClick={importar}
                >
                  {importando ? "Importando…" : "Elegir carpeta e importar"}
                </button>
              </div>
            </>
          )}
        </section>
      )}
      <Respaldos />
      {funciones.map((estado) => {
        const { titulo, detalle } = DESCRIPCION_FUNCIONES[estado.funcion];
        return (
          <section
            key={estado.funcion}
            style={{
              display: "flex",
              gap: "1rem",
              alignItems: "flex-start",
              padding: "1rem",
              border: "1px solid var(--borde)",
              borderRadius: "8px",
              maxWidth: "48rem",
            }}
          >
            <button
              type="button"
              role="switch"
              aria-checked={estado.activa}
              aria-label={titulo}
              disabled={guardando !== null}
              className={`interruptor interruptor-critico${estado.activa ? " interruptor-activo" : ""}`}
              onClick={() => setPorConfirmar(estado)}
            />
            <div style={{ display: "flex", flexDirection: "column", gap: "0.35rem" }}>
              <strong style={{ color: "var(--texto)" }}>
                {titulo} — {estado.activa ? "encendida" : "apagada"}
              </strong>
              <span style={{ color: "var(--texto)" }}>{detalle}</span>
              <small style={{ color: "var(--muted)" }}>{textoUltimoCambio(estado)}</small>
            </div>
          </section>
        );
      })}

      {porConfirmar && (
        <Modal
          titulo={`${porConfirmar.activa ? "Apagar" : "Encender"} «${
            DESCRIPCION_FUNCIONES[porConfirmar.funcion].titulo
          }»`}
          onCerrar={() => setPorConfirmar(null)}
        >
          <div style={{ display: "flex", flexDirection: "column", gap: "0.75rem" }}>
            <p style={{ color: "var(--texto)", margin: 0 }}>
              El cambio vale para todos los usuarios de este equipo, desde ya.
            </p>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "0.5rem" }}>
              <button type="button" className="boton" onClick={() => setPorConfirmar(null)}>
                Cancelar
              </button>
              <button
                type="button"
                className="boton boton-primario"
                autoFocus
                onClick={() => alternar(porConfirmar)}
              >
                {porConfirmar.activa ? "Apagar" : "Encender"}
              </button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
