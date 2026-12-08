import type { ReactNode } from "react";
import type { MovimientoIngresoResumen } from "../api";

/** Clases de ingreso que tienen historial propio (el selector de `Historial.tsx`). */
export type ClaseHistorial = "contratistas" | "proveedores" | "correo" | "kof";

/** Lo que `Historial.tsx` le pasa a la grilla de cada clase: el selector de
 * clase (va al centro de la barra, dentro de la misma `Tabla`) y el rango de
 * fechas, compartido entre las clases. */
export interface PropsHistorialClase {
  selector: ReactNode;
  desde: string;
  hasta: string;
  onRango: (desde: string, hasta: string) => void;
}

/** Una fila del historial de contratistas. */
export type FilaHistorial = MovimientoIngresoResumen;
