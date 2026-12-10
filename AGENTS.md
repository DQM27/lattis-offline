# Notas del proyecto

## Preferencias del usuario

- **NUNCA usar el término prohibido para el puesto de control** en conversación, código,
  comentarios ni documentación. Para referirse al puesto de control de acceso usar
  términos como "puesto de control", "portería" o "punto de acceso".
- Comunicarse siempre en español.
- Siempre que se complete un cambio exitoso, hacer un commit bien documentado y subirlo.
- **Todos los commits van sólo a nombre de `Daniel Quintana <daniel.bleach1@gmail.com>`**,
  como autor y como committer (`git config user.name`/`user.email` antes del primer
  commit). Sin líneas `Co-Authored-By`, `Claude-Session` ni ninguna otra atribución a
  asistentes en commits ni en pull requests.

## Base de datos local

- Lattis Offline no tiene nube: SQLite cifrada (SQLite3MC) en el equipo es la única
  fuente de verdad. No agregar dependencias de red ni orígenes externos a la CSP de
  `desktop/src-tauri/tauri.conf.json`; la única excepción es el actualizador.
- El esquema cambia sólo con una migración nueva y secuencial
  (`src/database/schema/migraciones/migracion_N.sql` + su `aplicar_migracion_N` en
  `src/database/schema/mod.rs`), que sube `PRAGMA user_version` dentro de la misma
  transacción. Nunca editar una migración ya publicada: hay bases instaladas que ya la
  aplicaron.
- Cada migración lleva su prueba en `tests/migraciones.rs`, incluida la subida desde una
  base con datos de la versión anterior.
- Antes de compilar o probar, una vez por máquina:
  `cargo build --release --manifest-path sqlite3mc-vendor-lib/Cargo.toml`.
