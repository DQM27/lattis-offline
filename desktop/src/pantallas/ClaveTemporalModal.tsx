import { useState } from "react";
import { Copy } from "lucide-react";
import Modal from "../componentes/Modal";

/** Muestra la clave temporal de un usuario una sola vez: después no se puede
 * volver a ver (sólo dar otra). La persona la cambia al entrar. */
export default function ClaveTemporalModal({
  nombre,
  clave,
  onCerrar,
}: {
  nombre: string;
  clave: string;
  onCerrar: () => void;
}) {
  const [copiada, setCopiada] = useState(false);

  async function copiar() {
    try {
      await navigator.clipboard.writeText(clave);
      setCopiada(true);
    } catch {
      setCopiada(false);
    }
  }

  return (
    <Modal titulo="Clave temporal" onCerrar={onCerrar}>
      <div style={{ display: "flex", flexDirection: "column", gap: "0.9rem" }}>
        <p style={{ margin: 0 }}>
          Entréguele esta clave a <strong>{nombre}</strong>. Al entrar con ella, el sistema le pide
          una contraseña nueva.
        </p>
        <p
          aria-label="Clave temporal"
          style={{
            margin: 0,
            padding: "0.75rem",
            textAlign: "center",
            fontFamily: "ui-monospace, Consolas, monospace",
            fontSize: "1.6rem",
            letterSpacing: "0.18em",
            border: "1px solid var(--borde)",
            borderRadius: "var(--radio, 6px)",
            userSelect: "all",
          }}
        >
          {clave}
        </p>
        <p style={{ margin: 0, color: "var(--muted)", fontSize: "var(--tam-sm)" }}>
          No se puede volver a ver. Si se pierde, dele otra desde «Usuarios».
        </p>
        <div style={{ display: "flex", justifyContent: "flex-end", gap: "0.5rem" }}>
          <button type="button" className="boton boton-icono" onClick={copiar}>
            <Copy size={16} aria-hidden="true" />
            {copiada ? "Copiada" : "Copiar"}
          </button>
          <button type="button" className="boton boton-primario" onClick={onCerrar} autoFocus>
            Listo
          </button>
        </div>
      </div>
    </Modal>
  );
}
