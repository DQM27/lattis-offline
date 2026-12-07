import { useEffect, useState } from "react";
import { useSeccionActiva } from "../contexto/BarraEstadoContexto";
import { EVENTO_CAMBIO_LOCAL } from "../eventosLocales";

/**
 * Versión de los datos que la pantalla debe mostrar: sube cuando hay que
 * recargar, pero SÓLO mientras la pantalla está a la vista.
 *
 * La app deja montada cada sección visitada (ver `visitadas` en App.tsx), y
 * recargar todas en cada cambio aunque estén ocultas haría consultas que
 * nadie está mirando (historiales de meses, por ejemplo). Así:
 *
 * - visible: `senal` cambia -> la versión sube enseguida;
 * - oculta: lo que llegue (`senal` o un evento de cambio) sólo la marca como
 *   pendiente, y al volver a mostrarse sube UNA vez.
 *
 * `senal` es el contador de App (`refrescarActivos`) para las pantallas que
 * lo reciben; las que escuchan los eventos por su cuenta (`useCargaAlCambiar`)
 * no lo pasan. Usar la versión como dependencia del efecto que carga.
 */
export function useRecargaVisible(senal = 0): number {
  const activa = useSeccionActiva();
  const [estado, setEstado] = useState({ senal, version: 0, pendiente: false });

  // Ajuste durante el render (patrón de React, sin efecto): al estar a la
  // vista con algo pendiente o una señal nueva, se sube la versión.
  if (activa && (estado.pendiente || estado.senal !== senal)) {
    setEstado({ senal, version: estado.version + 1, pendiente: false });
  }

  useEffect(() => {
    if (activa) return;
    const marcar = () => setEstado((actual) => (actual.pendiente ? actual : { ...actual, pendiente: true }));
    // Un registro o una edición hecha desde otra pantalla (`avisarCambioLocal`).
    window.addEventListener(EVENTO_CAMBIO_LOCAL, marcar);
    return () => window.removeEventListener(EVENTO_CAMBIO_LOCAL, marcar);
  }, [activa]);

  return estado.version;
}
