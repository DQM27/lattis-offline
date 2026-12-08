import { useCallback, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { avisos } from "../avisos/avisos";
import Modal from "../componentes/Modal";
import { useCargaAlCambiar } from "../componentes/useCargaAlCambiar";
import {
  copiarRespaldo,
  establecerRetencionRespaldos,
  estadoRespaldos,
  generarClaveRespaldo,
  LIMITES_RETENCION,
  respaldarAhora,
  TEXTO_MOTIVO,
  textoFechaRespaldo,
  textoTamaño,
} from "../api/respaldos";
import type { EstadoRespaldos, Retencion } from "../api/respaldos";
import RestaurarRespaldoModal from "./RestaurarRespaldoModal";

const ESTILO_TARJETA = {
  display: "flex",
  flexDirection: "column",
  gap: "0.75rem",
  padding: "1rem",
  border: "1px solid var(--borde)",
  borderRadius: "8px",
  maxWidth: "48rem",
} as const;

const ESTILO_ENCABEZADO = {
  padding: "0.4rem 0.6rem",
  borderBottom: "1px solid var(--borde)",
  color: "var(--muted)",
  fontWeight: 500,
} as const;

const ESTILO_CELDA = { padding: "0.4rem 0.6rem", borderBottom: "1px solid var(--borde)" } as const;

const CAMPOS_RETENCION: [keyof Retencion, string][] = [
  ["diarios", "Días completos"],
  ["semanales", "Semanas (uno por semana)"],
  ["mensuales", "Meses (uno por mes)"],
];

function retencionValida(retencion: Retencion): boolean {
  return CAMPOS_RETENCION.every(([campo]) => {
    const [minimo, maximo] = LIMITES_RETENCION[campo];
    const valor = retencion[campo];
    return Number.isInteger(valor) && valor >= minimo && valor <= maximo;
  });
}

/**
 * Respaldos en Sistema (sólo Root): la clave de recuperación, respaldar a
 * mano, copiar a una memoria USB, la retención y restaurar.
 */
export default function Respaldos() {
  const [estado, setEstado] = useState<EstadoRespaldos | null>(null);
  const [retencion, setRetencion] = useState<Retencion | null>(null);
  const [trabajando, setTrabajando] = useState<string | null>(null);
  const [confirmarClaveNueva, setConfirmarClaveNueva] = useState(false);
  const [claveNueva, setClaveNueva] = useState<string | null>(null);
  const [anotada, setAnotada] = useState(false);
  const [restaurando, setRestaurando] = useState(false);

  const recargar = useCallback((estaVigente: () => boolean = () => true) => {
    return estadoRespaldos()
      .then((datos) => {
        if (!estaVigente()) return;
        setEstado(datos);
        setRetencion(datos.retencion);
      })
      .catch((error) => avisos.error(error));
  }, []);

  useCargaAlCambiar(recargar, true);

  async function trabajar(etiqueta: string, tarea: () => Promise<void>) {
    setTrabajando(etiqueta);
    try {
      await tarea();
    } catch (error) {
      avisos.error(error);
    } finally {
      setTrabajando(null);
      recargar();
    }
  }

  function generarClave() {
    setConfirmarClaveNueva(false);
    trabajar("clave", async () => {
      setAnotada(false);
      setClaveNueva(await generarClaveRespaldo());
    });
  }

  function cerrarClaveNueva() {
    setClaveNueva(null);
    // El primer respaldo con la clave nueva, para no esperar al de mañana.
    trabajar("respaldar", async () => {
      await respaldarAhora();
      avisos.exito("Clave guardada y primer respaldo hecho");
    });
  }

  function respaldar() {
    trabajar("respaldar", async () => {
      const nuevo = await respaldarAhora();
      avisos.exito(`Respaldo hecho: ${nuevo.nombre}`);
    });
  }

  async function copiar(nombre: string) {
    const destino = await open({
      directory: true,
      title: "Carpeta donde copiar el respaldo (por ejemplo, la memoria USB)",
    });
    if (typeof destino !== "string") return;
    trabajar(nombre, async () => {
      const copia = await copiarRespaldo(nombre, destino);
      avisos.exito(`Copiado y comprobado en ${copia}`);
    });
  }

  function guardarRetencion() {
    if (!retencion) return;
    trabajar("retencion", async () => {
      await establecerRetencionRespaldos(retencion);
      avisos.exito("Retención guardada");
    });
  }

  if (!estado || !retencion) return null;

  const ocupado = trabajando !== null;
  const masReciente = estado.respaldos[0];
  const retencionCambiada =
    JSON.stringify(retencion) !== JSON.stringify(estado.retencion);

  return (
    <section style={ESTILO_TARJETA}>
      <strong style={{ color: "var(--texto)" }}>Respaldos</strong>

      {!estado.tiene_clave ? (
        <span style={{ color: "var(--error)" }}>
          Todavía no hay clave de recuperación, así que no se está respaldando. Genérela y
          anótela: sin ella, un respaldo no se puede abrir en otro equipo.
        </span>
      ) : (
        <span style={{ color: "var(--texto)" }}>
          Se respalda solo una vez al día, antes de cada actualización y cuando lo pida. Los
          respaldos quedan cifrados en <code>{estado.carpeta}</code>; cópielos a una memoria USB
          para tenerlos fuera de este equipo.
        </span>
      )}
      {estado.fallo_automatico && (
        <span className="login-error" role="alert" style={{ margin: 0 }}>
          {estado.fallo_automatico}
        </span>
      )}

      <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
        {estado.tiene_clave ? (
          <>
            <button type="button" className="boton boton-primario" disabled={ocupado} onClick={respaldar}>
              {trabajando === "respaldar" ? "Respaldando…" : "Respaldar ahora"}
            </button>
            <button
              type="button"
              className="boton"
              disabled={ocupado || !masReciente}
              onClick={() => masReciente && copiar(masReciente.nombre)}
            >
              Copiar el más reciente…
            </button>
          </>
        ) : (
          <button type="button" className="boton boton-primario" disabled={ocupado} onClick={generarClave}>
            Generar clave de recuperación
          </button>
        )}
        <button type="button" className="boton" disabled={ocupado} onClick={() => setRestaurando(true)}>
          Restaurar desde un respaldo…
        </button>
        {estado.tiene_clave && (
          <button
            type="button"
            className="boton boton-peligro"
            disabled={ocupado}
            onClick={() => setConfirmarClaveNueva(true)}
          >
            Generar clave nueva…
          </button>
        )}
      </div>

      <div style={{ display: "flex", flexDirection: "column", gap: "0.4rem" }}>
        <span style={{ color: "var(--texto)" }}>
          Cuántos guardar: todos los de los últimos días, y el más reciente de cada semana y de
          cada mes. El más reciente nunca se borra.
        </span>
        <div style={{ display: "flex", gap: "0.75rem", alignItems: "flex-end", flexWrap: "wrap" }}>
          {CAMPOS_RETENCION.map(([campo, etiqueta]) => (
            <label key={campo} className="campo" style={{ width: "11rem" }}>
              {etiqueta}
              <input
                type="number"
                min={LIMITES_RETENCION[campo][0]}
                max={LIMITES_RETENCION[campo][1]}
                value={Number.isNaN(retencion[campo]) ? "" : retencion[campo]}
                disabled={ocupado}
                onChange={(evento) =>
                  setRetencion({ ...retencion, [campo]: evento.target.valueAsNumber })
                }
              />
            </label>
          ))}
          <button
            type="button"
            className="boton"
            disabled={ocupado || !retencionCambiada || !retencionValida(retencion)}
            onClick={guardarRetencion}
          >
            Guardar
          </button>
        </div>
      </div>

      {estado.respaldos.length > 0 && (
        <table style={{ width: "100%", borderCollapse: "collapse", fontSize: "var(--tam-sm)" }}>
          <thead>
            <tr>
              <th style={{ ...ESTILO_ENCABEZADO, textAlign: "left" }}>Fecha</th>
              <th style={{ ...ESTILO_ENCABEZADO, textAlign: "left" }}>Motivo</th>
              <th style={{ ...ESTILO_ENCABEZADO, textAlign: "right" }}>Tamaño</th>
              <th style={ESTILO_ENCABEZADO} />
            </tr>
          </thead>
          <tbody>
            {estado.respaldos.map((respaldo) => (
              <tr key={respaldo.nombre}>
                <td style={ESTILO_CELDA}>{textoFechaRespaldo(respaldo.fecha)}</td>
                <td style={ESTILO_CELDA}>{TEXTO_MOTIVO[respaldo.motivo]}</td>
                <td style={{ ...ESTILO_CELDA, textAlign: "right" }}>{textoTamaño(respaldo.bytes)}</td>
                <td style={{ ...ESTILO_CELDA, textAlign: "right" }}>
                  <button
                    type="button"
                    className="boton boton-discreto"
                    disabled={ocupado}
                    onClick={() => copiar(respaldo.nombre)}
                  >
                    Copiar…
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {confirmarClaveNueva && (
        <Modal titulo="Generar una clave nueva" onCerrar={() => setConfirmarClaveNueva(false)}>
          <div style={{ display: "flex", flexDirection: "column", gap: "0.75rem" }}>
            <p style={{ color: "var(--texto)", margin: 0 }}>
              Los respaldos que ya existen seguirán abriendo sólo con la clave anterior: no la
              descarte mientras los necesite. Los nuevos usarán la clave nueva.
            </p>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "0.5rem" }}>
              <button type="button" className="boton" onClick={() => setConfirmarClaveNueva(false)}>
                Cancelar
              </button>
              <button type="button" className="boton boton-primario" onClick={generarClave}>
                Generar
              </button>
            </div>
          </div>
        </Modal>
      )}

      {claveNueva && (
        <Modal titulo="Clave de recuperación" onCerrar={() => anotada && cerrarClaveNueva()}>
          <div style={{ display: "flex", flexDirection: "column", gap: "0.85rem" }}>
            <p style={{ color: "var(--texto)", margin: 0 }}>
              Anótela en papel y guárdela fuera de este equipo, en un lugar seguro. Es la única
              forma de abrir un respaldo en otro equipo. <strong>No se vuelve a mostrar.</strong>
            </p>
            <div
              style={{
                fontFamily: "monospace",
                fontSize: "1.5rem",
                letterSpacing: "0.08em",
                textAlign: "center",
                padding: "0.75rem",
                border: "1px dashed var(--borde)",
                borderRadius: "8px",
                color: "var(--texto)",
                userSelect: "all",
              }}
            >
              {claveNueva}
            </div>
            <label style={{ display: "flex", gap: "0.5rem", alignItems: "center", color: "var(--texto)" }}>
              <input type="checkbox" checked={anotada} onChange={(evento) => setAnotada(evento.target.checked)} />
              Ya la anoté
            </label>
            <div style={{ display: "flex", justifyContent: "flex-end" }}>
              <button
                type="button"
                className="boton boton-primario"
                disabled={!anotada}
                onClick={cerrarClaveNueva}
              >
                Listo
              </button>
            </div>
          </div>
        </Modal>
      )}

      {restaurando && (
        <RestaurarRespaldoModal
          carpetaInicial={estado.carpeta}
          claveObligatoria={false}
          onCerrar={() => setRestaurando(false)}
        />
      )}
    </section>
  );
}
