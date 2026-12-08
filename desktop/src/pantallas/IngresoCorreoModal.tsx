import Modal from "../componentes/Modal";
import { FormularioPorCorreo } from "./FormularioPorCorreo";

/** Registrar la entrada de una visita autorizada por correo (menú "Ingreso"
 * de Activos o Alt+C). */
export default function IngresoCorreoModal({
  onRegistrado,
  onCerrar,
}: {
  onRegistrado: () => void;
  onCerrar: () => void;
}) {
  return (
    <Modal titulo="Visita por correo" onCerrar={onCerrar}>
      <FormularioPorCorreo onRegistrado={onRegistrado} />
    </Modal>
  );
}
