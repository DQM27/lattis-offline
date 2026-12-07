import { listarHistorialIngresosProveedor } from "../api/proveedores";
import type { HistorialIngresoProveedor } from "../api/proveedores";
import type { PropsHistorialClase } from "./Historial.logica";
import HistorialSimple from "./HistorialSimple";
import { columnasIngreso } from "./HistorialSimple.columnas";

const COLUMNAS = columnasIngreso<HistorialIngresoProveedor>({
  field: "empresa_nombre",
  headerName: "Empresa",
  flex: 1.2,
  minWidth: 140,
});

/** Historial de proveedores. */
export default function HistorialProveedores(props: PropsHistorialClase) {
  return (
    <HistorialSimple<HistorialIngresoProveedor>
      {...props}
      listar={listarHistorialIngresosProveedor}
      columnas={COLUMNAS}
      idGrilla="proveedores-historial"
      placeholderBusqueda="Cédula, nombre, empresa…"
      nombreArchivo="historial-proveedores"
      tituloExportacion="Historial de Proveedores"
    />
  );
}
