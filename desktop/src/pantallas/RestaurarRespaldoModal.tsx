import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import Modal from "../componentes/Modal";
import { reiniciarApp } from "../api/actualizaciones";
import { restaurarRespaldo, revisarRespaldo, TEXTO_MOTIVO } from "../api/respaldos";
import type { InfoRespaldo } from "../api/respaldos";
import { fechaLocalYMD, textoFechaDDMMYYYY, textoHora } from "../tiempo";

/** Las tablas que dicen algo a quien restaura, con su nombre para leer. */
const TABLAS_A_MOSTRAR: [string, string][] = [
  ["contratistas", "contratistas"],
  ["ingresos", "ingresos de contratistas"],
  ["ingresos_proveedor", "ingresos de proveedores"],
  ["empresas", "empresas"],
  ["usuarios", "usuarios"],
];

function lineasInfo(info: InfoRespaldo): string[] {
  const lineas = [
    `Hecho el ${textoFechaDDMMYYYY(fechaLocalYMD(info.creado_en))} a las ${textoHora(info.creado_en)} ` +
      `(${TEXTO_MOTIVO[info.motivo].toLowerCase()}), con la versión ${info.version_app}`,
  ];
  for (const [tabla, nombre] of TABLAS_A_MOSTRAR) {
    const filas = info.tablas.find((t) => t.tabla === tabla)?.filas;
    if (filas !== undefined) lineas.push(`${filas} ${nombre}`);
  }
  return lineas;
}

/**
 * Elegir un respaldo, revisarlo y restaurarlo. Lo usan Sistema (Root) y la
 * primera pantalla de un equipo nuevo. Al restaurar, la app se reinicia y
 * reemplaza la base al arrancar.
 */
export default function RestaurarRespaldoModal({
  carpetaInicial,
  claveObligatoria,
  onCerrar,
}: {
  /** Dónde abre el selector de archivos. */
  carpetaInicial?: string;
  /** En un equipo nuevo no hay clave guardada: hay que escribirla. */
  claveObligatoria: boolean;
  onCerrar: () => void;
}) {
  const [ruta, setRuta] = useState<string | null>(null);
  const [clave, setClave] = useState("");
  const [info, setInfo] = useState<InfoRespaldo | null>(null);
  const [trabajando, setTrabajando] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function elegir() {
    const elegido = await open({
      title: "Respaldo a restaurar",
      defaultPath: carpetaInicial,
      filters: [{ name: "Respaldo de Lattis", extensions: ["lattisrespaldo"] }],
    });
    if (typeof elegido !== "string") return;
    setRuta(elegido);
    setInfo(null);
    setError(null);
  }

  async function revisar() {
    if (!ruta) return;
    setTrabajando(true);
    setError(null);
    try {
      setInfo(await revisarRespaldo(ruta, clave));
    } catch (causa) {
      setError(String(causa));
    } finally {
      setTrabajando(false);
    }
  }

  async function restaurar() {
    if (!ruta) return;
    setTrabajando(true);
    setError(null);
    try {
      await restaurarRespaldo(ruta, clave);
      await reiniciarApp();
    } catch (causa) {
      setError(String(causa));
      setTrabajando(false);
    }
  }

  const faltaClave = claveObligatoria && clave.trim() === "";

  return (
    <Modal titulo="Restaurar desde un respaldo" onCerrar={() => !trabajando && onCerrar()} ancho="36rem">
      <div style={{ display: "flex", flexDirection: "column", gap: "0.85rem" }}>
        <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
          <button type="button" className="boton" disabled={trabajando} onClick={elegir}>
            Elegir archivo…
          </button>
          <span style={{ color: ruta ? "var(--texto)" : "var(--muted)", wordBreak: "break-all" }}>
            {ruta ?? "Ningún respaldo elegido"}
          </span>
        </div>

        <label className="campo">
          Clave de recuperación
          <input
            value={clave}
            onChange={(evento) => {
              setClave(evento.target.value);
              setInfo(null);
            }}
            placeholder={
              claveObligatoria ? "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX" : "Vacía: la de este equipo"
            }
            autoComplete="off"
            spellCheck={false}
            disabled={trabajando}
            style={{ fontFamily: "monospace", letterSpacing: "0.05em" }}
          />
        </label>

        {info && (
          <div style={{ color: "var(--texto)" }}>
            <strong>El respaldo abre bien y trae:</strong>
            <ul style={{ margin: "0.35rem 0 0" }}>
              {lineasInfo(info).map((linea) => (
                <li key={linea}>{linea}</li>
              ))}
            </ul>
            <p style={{ margin: "0.75rem 0 0", color: "var(--error)" }}>
              Restaurar reemplaza todos los datos de este equipo por los del respaldo. Antes se
              guarda un respaldo de lo que hay ahora. La app se reinicia sola.
            </p>
          </div>
        )}

        {error && (
          <p className="login-error" role="alert" style={{ margin: 0 }}>
            {error}
          </p>
        )}

        <div style={{ display: "flex", justifyContent: "flex-end", gap: "0.5rem" }}>
          <button type="button" className="boton" disabled={trabajando} onClick={onCerrar}>
            Cancelar
          </button>
          {info ? (
            <button
              type="button"
              className="boton boton-peligro-solido"
              disabled={trabajando}
              onClick={restaurar}
            >
              {trabajando ? "Restaurando…" : "Restaurar y reiniciar"}
            </button>
          ) : (
            <button
              type="button"
              className="boton boton-primario"
              disabled={trabajando || !ruta || faltaClave}
              onClick={revisar}
            >
              {trabajando ? "Revisando…" : "Revisar respaldo"}
            </button>
          )}
        </div>
      </div>
    </Modal>
  );
}
