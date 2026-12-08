-- Cuántos respaldos locales se guardan (pedido del usuario, 2026-12-08:
-- "la retención debe ser ajustable").
--
-- Una sola fila (id = 1): se guardan todos los respaldos de los últimos
-- `diarios` días con respaldo, y el más nuevo de cada una de las últimas
-- `semanales` semanas y de cada uno de los últimos `mensuales` meses (ver
-- `respaldos::retencion`). El más nuevo nunca se borra. Los topes son los
-- de `Retencion::MAX_*`.
CREATE TABLE IF NOT EXISTS retencion_respaldos (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    diarios INTEGER NOT NULL CHECK (diarios BETWEEN 1 AND 90),
    semanales INTEGER NOT NULL CHECK (semanales BETWEEN 0 AND 104),
    mensuales INTEGER NOT NULL CHECK (mensuales BETWEEN 0 AND 120),
    cambiada_en TEXT,
    cambiada_por TEXT,
    CHECK ((cambiada_en IS NULL) = (cambiada_por IS NULL))
) STRICT;

INSERT OR IGNORE INTO retencion_respaldos (id, diarios, semanales, mensuales)
VALUES (1, 7, 4, 12);
