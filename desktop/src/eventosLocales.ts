/** Algo cambió en la base de esta PC (un registro, una edición del
 * catálogo): las pantallas que muestran esos datos se recargan, aunque el
 * cambio se haya hecho desde otra pantalla. Lo escuchan `useRecargaVisible` y
 * `useCargaAlCambiar`. */
export const EVENTO_CAMBIO_LOCAL = "datos:cambio-local";

export function avisarCambioLocal() {
  window.dispatchEvent(new Event(EVENTO_CAMBIO_LOCAL));
}
