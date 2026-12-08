import { useState } from "react";
import Modal from "../componentes/Modal";

/**
 * Muestra una clave de recuperación recién generada, una sola vez. No se
 * cierra hasta marcar «Ya la anoté». La usan Sistema (clave nueva) y la
 * primera pantalla (la clave nace con el superusuario).
 */
export default function ClaveRecuperacionModal({
  clave,
  onListo,
}: {
  clave: string;
  onListo: () => void;
}) {
  const [anotada, setAnotada] = useState(false);

  return (
    <Modal titulo="Clave de recuperación" onCerrar={() => anotada && onListo()}>
      <div style={{ display: "flex", flexDirection: "column", gap: "0.85rem" }}>
        <p style={{ color: "var(--texto)", margin: 0 }}>
          Anótela en papel y guárdela fuera de este equipo, en un lugar seguro. Es la única forma
          de abrir un respaldo en otro equipo y de recuperar el acceso de Root si se olvida su
          contraseña. <strong>No se vuelve a mostrar.</strong>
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
          {clave}
        </div>
        <label style={{ display: "flex", gap: "0.5rem", alignItems: "center", color: "var(--texto)" }}>
          <input type="checkbox" checked={anotada} onChange={(evento) => setAnotada(evento.target.checked)} />
          Ya la anoté
        </label>
        <div style={{ display: "flex", justifyContent: "flex-end" }}>
          <button type="button" className="boton boton-primario" disabled={!anotada} onClick={onListo}>
            Listo
          </button>
        </div>
      </div>
    </Modal>
  );
}
