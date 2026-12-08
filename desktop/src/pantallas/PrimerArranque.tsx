import { useState } from "react";
import { crearRootInicial } from "../api";
import ClaveRecuperacionModal from "./ClaveRecuperacionModal";
import RestaurarRespaldoModal from "./RestaurarRespaldoModal";

const LARGO_MINIMO_PASSWORD = 8;

/**
 * Única pantalla cuando la base no tiene usuarios (`requiereConfiguracionInicial`
 * en `App.tsx`): se crea el superusuario (ROOT) de este equipo. Después se
 * inicia sesión con él como con cualquier otro usuario. Con él nace la clave
 * de recuperación de los respaldos, que se muestra una sola vez.
 */
export default function PrimerArranque({ onListo }: { onListo: () => void }) {
  const [cedula, setCedula] = useState("");
  const [nombre, setNombre] = useState("");
  const [password, setPassword] = useState("");
  const [confirmar, setConfirmar] = useState("");
  const [enviando, setEnviando] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [restaurando, setRestaurando] = useState(false);
  const [clave, setClave] = useState<string | null>(null);

  const passwordCorta = password.length > 0 && password.length < LARGO_MINIMO_PASSWORD;
  const noCoinciden = confirmar.length > 0 && confirmar !== password;
  const completo =
    cedula.trim() !== "" &&
    nombre.trim() !== "" &&
    password.length >= LARGO_MINIMO_PASSWORD &&
    confirmar === password;

  async function alEnviar(evento: React.FormEvent) {
    evento.preventDefault();
    if (!completo) return;
    setEnviando(true);
    setError(null);
    try {
      const claveRecuperacion = await crearRootInicial(cedula.trim(), nombre.trim(), password);
      // La clave de recuperación nace con el superusuario: sin ella no hay
      // respaldos. Se muestra antes de pasar al inicio de sesión.
      if (claveRecuperacion) setClave(claveRecuperacion);
      else onListo();
    } catch (causa) {
      setError(String(causa));
      setEnviando(false);
    }
  }

  return (
    <div style={{ display: "flex", height: "100%", alignItems: "center", justifyContent: "center" }}>
      <form
        onSubmit={alEnviar}
        className="tarjeta"
        style={{ display: "flex", flexDirection: "column", gap: "1rem", padding: "1.75rem", width: "100%", maxWidth: 420 }}
      >
        <div>
          <h2 style={{ margin: "0 0 0.35rem" }}>Crear el superusuario</h2>
          <p style={{ margin: 0, color: "var(--muted)", fontSize: "var(--tam-base)" }}>
            Este equipo todavía no tiene usuarios. El superusuario puede administrar todo y crear
            a los demás.
          </p>
        </div>

        <label className="campo">
          Cédula
          <input
            autoFocus
            value={cedula}
            onChange={(evento) => setCedula(evento.target.value)}
            autoComplete="off"
            disabled={enviando}
          />
        </label>

        <label className="campo">
          Nombre
          <input
            value={nombre}
            onChange={(evento) => setNombre(evento.target.value)}
            autoComplete="off"
            disabled={enviando}
          />
        </label>

        <label className="campo">
          Contraseña
          <input
            type="password"
            value={password}
            onChange={(evento) => setPassword(evento.target.value)}
            autoComplete="new-password"
            placeholder={`Al menos ${LARGO_MINIMO_PASSWORD} caracteres`}
            disabled={enviando}
          />
          {passwordCorta && (
            <span className="login-error-campo">
              Debe tener al menos {LARGO_MINIMO_PASSWORD} caracteres
            </span>
          )}
        </label>

        <label className="campo">
          Confirmar contraseña
          <input
            type="password"
            value={confirmar}
            onChange={(evento) => setConfirmar(evento.target.value)}
            autoComplete="new-password"
            disabled={enviando}
          />
          {noCoinciden && <span className="login-error-campo">Las contraseñas no coinciden</span>}
        </label>

        {error && (
          <p className="login-error" role="alert" style={{ margin: 0 }}>
            {error}
          </p>
        )}

        <button type="submit" className="boton boton-primario" disabled={enviando || !completo}>
          {enviando ? "Creando…" : "Crear superusuario"}
        </button>

        <button
          type="button"
          className="boton boton-discreto"
          disabled={enviando}
          onClick={() => setRestaurando(true)}
        >
          ¿Viene de otro equipo? Restaurar desde un respaldo
        </button>
      </form>
      {clave && <ClaveRecuperacionModal clave={clave} onListo={onListo} />}
      {restaurando && (
        <RestaurarRespaldoModal claveObligatoria onCerrar={() => setRestaurando(false)} />
      )}
    </div>
  );
}
