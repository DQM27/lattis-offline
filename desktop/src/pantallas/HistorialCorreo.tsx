import { listarHistorialIngresosCorreo } from "../api/correo";
import type { HistorialIngresoCorreo } from "../api/correo";
import type { PropsHistorialClase } from "./Historial.logica";
import HistorialSimple from "./HistorialSimple";
import { columnasIngreso } from "./HistorialSimple.columnas";

const COLUMNAS = columnasIngreso<HistorialIngresoCorreo>({
  field: "motivo",
  headerName: "Motivo",
  flex: 1.2,
  minWidth: 140,
});

/** Historial de visitas autorizadas por correo. */
export default function HistorialCorreo(props: PropsHistorialClase) {
  return (
    <HistorialSimple<HistorialIngresoCorreo>
      {...props}
      listar={listarHistorialIngresosCorreo}
      columnas={COLUMNAS}
      idGrilla="correo-historial"
      placeholderBusqueda="Cédula, nombre o motivo…"
      nombreArchivo="historial-correo"
      tituloExportacion="Historial de Visitas por correo"
    />
  );
}
