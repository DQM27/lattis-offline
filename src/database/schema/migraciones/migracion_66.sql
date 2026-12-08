-- Funciones que Root puede encender o apagar (pedido del usuario, 2026-12-08).
--
-- Una fila por función, con su clave fija. La primera es
-- `bloqueo_por_acceso`: marcar a un contratista "sin acceso" para que la
-- portería no lo deje entrar. Arranca apagada mientras el cliente resuelve
-- el tema legal; apagarla no borra la marca de nadie, sólo deja de
-- aplicarse, así que al encenderla vuelven los mismos bloqueados.
--
-- `cambiada_en`/`cambiada_por` guardan el último cambio (quién y cuándo),
-- NULL mientras nadie la haya tocado.
CREATE TABLE IF NOT EXISTS funciones (
    clave TEXT PRIMARY KEY,
    activa INTEGER NOT NULL CHECK (activa IN (0, 1)),
    cambiada_en TEXT,
    cambiada_por TEXT,
    CHECK ((cambiada_en IS NULL) = (cambiada_por IS NULL))
) STRICT;

INSERT OR IGNORE INTO funciones (clave, activa) VALUES ('bloqueo_por_acceso', 0);
