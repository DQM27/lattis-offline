import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ImageUp, Pencil } from "lucide-react";
import Modal from "../componentes/Modal";
import { cargarCarnePraindArchivo, estadoCarnePraind, textoTipoIngreso, verCarnePraind } from "../api";
import type { ContratistaResumen } from "../api";
import { textoFechaDDMMYYYY } from "../tiempo";
import { colorEstadoAcceso, textoEstadoAcceso } from "./Contratistas.logica";
import { problemaArchivo, tipoDeClave } from "./DetalleContratista.logica";

type VistaCarne =
  | { tipo: "cargando" }
  | { tipo: "sin_carne" }
  | { tipo: "imagen"; url: string }
  | { tipo: "error"; mensaje: string };

/**
 * Detalles de un contratista con su carné PRAIND, guardado en la base local.
 * Cargar o reemplazar el carné (una imagen PNG o JPEG) sólo aparece para
 * Administrador o Root.
 */
export default function DetalleContratista({
  contratista,
  onEditar,
  onCerrar,
}: {
  contratista: ContratistaResumen;
  onEditar: () => void;
  onCerrar: () => void;
}) {
  const [vista, setVista] = useState<VistaCarne>({ tipo: "cargando" });
  const [ampliado, setAmpliado] = useState(false);
  const [puedeCargar, setPuedeCargar] = useState(false);
  const [subiendo, setSubiendo] = useState(false);
  const [errorCarga, setErrorCarga] = useState<string | null>(null);
  const archivo = useRef<HTMLInputElement>(null);
  // Sube después de cargar un carné: vuelve a pedir el que quedó.
  const [version, setVersion] = useState(0);
  const urlActual = useRef<string | null>(null);

  useEffect(() => {
    let vigente = true;
    estadoCarnePraind(contratista.id)
      .then(async (estado) => {
        if (!vigente) return;
        setPuedeCargar(estado.puede_cargar);
        if (!estado.clave) {
          setVista({ tipo: "sin_carne" });
          return;
        }
        const bytes = await verCarnePraind(contratista.id);
        if (!vigente) return;
        const url = URL.createObjectURL(new Blob([bytes], { type: tipoDeClave(estado.clave) }));
        if (urlActual.current) URL.revokeObjectURL(urlActual.current);
        urlActual.current = url;
        setVista({ tipo: "imagen", url });
      })
      .catch((error) => {
        if (vigente) setVista({ tipo: "error", mensaje: String(error) });
      });
    return () => {
      vigente = false;
    };
  }, [contratista.id, version]);

  useEffect(
    () => () => {
      if (urlActual.current) URL.revokeObjectURL(urlActual.current);
    },
    [],
  );

  const estadoAcceso = textoEstadoAcceso(contratista);

  async function subir(elegido: File) {
    setErrorCarga(null);
    const problema = problemaArchivo(elegido);
    if (problema) {
      setErrorCarga(problema);
      return;
    }
    setSubiendo(true);
    try {
      await cargarCarnePraindArchivo(contratista.id, new Uint8Array(await elegido.arrayBuffer()));
      setVista({ tipo: "cargando" });
      setVersion((v) => v + 1);
    } catch (error) {
      setErrorCarga(String(error));
    } finally {
      setSubiendo(false);
    }
  }

  return (
    <Modal titulo="Detalles del contratista" onCerrar={onCerrar} ancho="50rem" tituloEnContenido>
      <div className="detalle-contratista">
        {/* Título y datos arriba, a la altura del carné; acciones abajo, en el
            espacio libre de la columna: el modal no crece ni hace scroll. */}
        <div className="detalle-contratista-izquierda">
          <h2 className="detalle-contratista-titulo">Detalles del contratista</h2>
          <dl className="detalle-contratista-datos">
            <dt>Nombre</dt>
            <dd>{contratista.nombre}</dd>
            <dt>Cédula</dt>
            <dd>{contratista.cedula}</dd>
            <dt>Empresa</dt>
            <dd>{contratista.empresa_nombre}</dd>
            <dt>Tipo de ingreso</dt>
            <dd>{textoTipoIngreso(contratista.tipo_ingreso)}</dd>
            <dt>Vence PRAIND</dt>
            <dd>
              {contratista.fecha_vencimiento_praind ? textoFechaDDMMYYYY(contratista.fecha_vencimiento_praind) : "—"}
            </dd>
            {estadoAcceso && (
              <>
                <dt>Estado</dt>
                <dd style={{ color: colorEstadoAcceso(contratista.estado_acceso) }}>{estadoAcceso}</dd>
              </>
            )}
          </dl>

          {errorCarga && <p style={{ margin: 0, color: "var(--error)" }}>{errorCarga}</p>}
          <input
            ref={archivo}
            type="file"
            accept="image/png,image/jpeg"
            hidden
            onChange={(e) => {
              const elegido = e.target.files?.[0];
              e.target.value = "";
              if (elegido) void subir(elegido);
            }}
          />
          <div className="detalle-contratista-acciones">
            {puedeCargar && (
              <button
                type="button"
                className="boton boton-icono"
                onClick={() => archivo.current?.click()}
                disabled={subiendo}
              >
                <ImageUp size={16} aria-hidden="true" />
                {subiendo
                  ? "Guardando…"
                  : vista.tipo === "imagen"
                    ? "Reemplazar gafete PRAIND"
                    : "Cargar gafete PRAIND"}
              </button>
            )}
            <button type="button" className="boton boton-primario boton-icono" onClick={onEditar}>
              <Pencil size={16} aria-hidden="true" />
              Editar
            </button>
          </div>
        </div>

        <div className="detalle-contratista-carne" aria-live="polite">
          {vista.tipo === "cargando" && <p className="texto-tenue">Cargando gafete PRAIND…</p>}
          {vista.tipo === "sin_carne" && (
            <p className="texto-tenue">Este contratista no tiene el gafete PRAIND cargado.</p>
          )}
          {vista.tipo === "error" && <p style={{ color: "var(--error)" }}>{vista.mensaje}</p>}
          {vista.tipo === "imagen" && (
            <button
              type="button"
              className="detalle-contratista-imagen"
              onClick={() => setAmpliado(true)}
              title="Ver en grande"
            >
              <img src={vista.url} alt={`Gafete PRAIND de ${contratista.nombre}`} />
            </button>
          )}
        </div>
      </div>

      {/* En un portal al <body>: adentro del modal de detalles, la animación
          de entrada (transform) hacía que esta ventana se midiera contra ese
          modal y no contra la pantalla, y quedaba chica y con scroll. */}
      {ampliado &&
        vista.tipo === "imagen" &&
        createPortal(
          <Modal titulo={`Gafete PRAIND · ${contratista.nombre}`} onCerrar={() => setAmpliado(false)} ancho="60rem">
            <img
              className="detalle-contratista-ampliado"
              src={vista.url}
              alt={`Gafete PRAIND de ${contratista.nombre}`}
            />
          </Modal>,
          document.body,
        )}
    </Modal>
  );
}
