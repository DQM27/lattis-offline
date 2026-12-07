import { describe, expect, it } from "vitest";
import { problemaArchivo, tipoDeClave } from "./DetalleContratista.logica";

describe("archivo del carné", () => {
  it("toma el tipo de la extensión de la ruta", () => {
    expect(tipoDeClave("contratistas/x/abc.jpg")).toBe("image/jpeg");
    expect(tipoDeClave("contratistas/x/abc.png")).toBe("image/png");
  });

  it("rechaza lo que no es PNG/JPEG o pasa de 8 MB", () => {
    expect(problemaArchivo({ size: 1000, type: "image/png" })).toBeNull();
    expect(problemaArchivo({ size: 1000, type: "application/pdf" })).toMatch(/PNG o JPEG/);
    expect(problemaArchivo({ size: 9 * 1024 * 1024, type: "image/jpeg" })).toMatch(/8 MB/);
  });
});
