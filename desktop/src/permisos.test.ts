import { describe, expect, it } from "vitest";
import { puede, puedeGestionar, rolesAsignables } from "./permisos";

describe("permisos", () => {
  it("lo restringido es de Root y Administrador, no del Operador", () => {
    expect(puede("Root", "usuarios")).toBe(true);
    expect(puede("Administrador", "accesoContratista")).toBe(true);
    expect(puede("Operador", "verAuditoria")).toBe(false);
    expect(puede(null, "usuarios")).toBe(false);
  });

  it("las funciones son sólo de Root", () => {
    expect(puede("Root", "funciones")).toBe(true);
    expect(puede("Administrador", "funciones")).toBe(false);
    expect(puede("Operador", "funciones")).toBe(false);
  });

  it("el Administrador sólo administra Operadores; Root, a todos", () => {
    expect(rolesAsignables("Root")).toEqual(["Operador", "Administrador", "Root"]);
    expect(rolesAsignables("Administrador")).toEqual(["Operador"]);
    expect(rolesAsignables("Operador")).toEqual([]);
    expect(puedeGestionar("Administrador", "Root")).toBe(false);
  });
});
