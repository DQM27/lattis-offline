import { describe, expect, it } from "vitest";
import { textoFechaRespaldo, textoTamaño } from "./respaldos";

describe("respaldos", () => {
  it("muestra la fecha del nombre como día/mes/año y hora", () => {
    expect(textoFechaRespaldo("2026-12-08T15:30:15")).toBe("08/12/2026 15:30");
  });

  it("muestra el tamaño en KB o MB", () => {
    expect(textoTamaño(100)).toBe("1 KB");
    expect(textoTamaño(250 * 1024)).toBe("250 KB");
    expect(textoTamaño(3.5 * 1024 * 1024)).toBe("3.5 MB");
  });
});
