# Lattis Offline

Aplicación de escritorio para Windows que controla los ingresos y salidas de una
instalación: contratistas, proveedores, visitas autorizadas por correo y gafetes
provisionales del Personal KOF. Funciona **sin internet**: todo vive en una base SQLite
cifrada en el propio equipo, sin servidor, nube ni otros dispositivos.

El único uso opcional de la red es **Buscar actualización**, que descarga versiones
firmadas desde GitHub Releases (ver
[`docs/actualizaciones-escritorio.md`](docs/actualizaciones-escritorio.md)).

## Funciones

### Operación diaria (todos los roles)

- **Ingresos**: contratistas (`Ctrl+N`), proveedores (`Alt+P`), visitas por correo
  (`Alt+C`) y gafetes provisionales KOF (`Alt+K`), con sus salidas.
- **Activos**: quién está adentro ahora y cuánto tiempo lleva.
- **Historial**: movimientos por tipo, con exportación a `.xlsx` del filtro vigente.
- **Contratistas**, **Empresas** y **Gafetes**: alta, edición, búsqueda y conteo
  físico de gafetes.

La sección **Ayuda** (`F1`, el manual de [`docs/manual/`](docs/manual/)) está oculta
hasta actualizar el manual a esta versión.

### Administración (Administrador y Root)

- **Usuarios**: alta, edición, activación y claves temporales. Root administra a
  cualquiera; Administrador, sólo a Operadores. Los usuarios se desactivan, nunca se
  eliminan, para conservar las referencias del historial.
- **Personal KOF**, acceso de contratistas y activación de empresas.
- **Auditoría**: cambios en campos críticos y eventos de seguridad.

### Sólo Root (Sistema)

- **Funciones**: encender o apagar funciones opcionales.
- **Respaldos**: copias cifradas manuales y diarias, retención, copia a USB, revisión y
  restauración (ver [Respaldos](#respaldos)).
- **Importar datos de la versión en línea**: primera carga, una sola vez, sobre una base
  sin datos operativos (ver [`src/importacion/nube.rs`](src/importacion/nube.rs)).

### Roles

| | Operación diaria | Usuarios / Auditoría | Sistema |
|---|:---:|:---:|:---:|
| Operador | Sí | No | No |
| Administrador | Sí | Sí (sólo Operadores) | No |
| Root | Sí | Sí | Sí |

## Primer arranque y acceso

Con la base vacía, la app pide crear el **superusuario Root**. Al crearlo se genera la
**clave de recuperación** de los respaldos, que hay que anotar en papel: es lo único que
permite restaurar respaldos en otro equipo y recuperar el acceso de Root.

Las contraseñas son locales (Argon2) y no vencen. Las claves temporales (alta de usuario,
reseteo, importación o recuperación) obligan a cambiarlas al entrar.

Si nadie con rol Root puede entrar, se recupera el acceso por línea de comandos con
`--recuperar-root` y la clave de recuperación (ver
[`docs/recuperar-acceso-root.md`](docs/recuperar-acceso-root.md)).

## Reglas principales

| Tipo | PRAIND | Gafete |
|---|---:|---:|
| PRAIND | Sí | Sí |
| IN_HOUSE | Sí | No |
| POR_CORREO | No | Sí |
| SWAT | No | No |
| Personal de ruta | Sí | No |

Personal de ruta es una característica del contratista, no un tipo de ingreso. Un gafete
ausente se persiste como `NULL` y se presenta como `S/G` (sin gafete).

## Datos en el equipo

| Qué | Dónde |
|---|---|
| Base cifrada (`control_acceso.db`) | `%LOCALAPPDATA%\LattisOffline\` |
| Respaldos | `%LOCALAPPDATA%\LattisOffline\respaldos\` |
| Llave de la base (`db_key.dat`, DPAPI) | `%APPDATA%\LattisOffline\` |
| Clave de recuperación (`respaldo_key.dat`, DPAPI) | `%APPDATA%\LattisOffline\` |

La carpeta es distinta de la de Lattis en línea (`ControlAcceso`) a propósito, para que
las dos versiones no compartan base. La variable `LATTIS_OFFLINE_DB` permite una
sobreescritura técnica de la ruta de la base (debe ser absoluta).

La base usa SQLite3 Multiple Ciphers (ChaCha20-Poly1305). Las llaves viven en
`%APPDATA%`, separadas de la base, para que un evento que borre `%LOCALAPPDATA%` no se
lleve también la llave.

### Respaldos

Se genera uno automático por día y se pueden crear a mano, copiar a una memoria USB,
revisar y restaurar. Van cifrados con la clave de recuperación: el equipo guarda una
copia con DPAPI para que el respaldo diario no pida nada, pero en otro equipo un
respaldo sólo abre con la clave anotada en papel. Restaurar lo puede hacer Root, o
cualquiera desde la primera pantalla de una instalación nueva (sin usuarios).

## Persistencia y tiempo

El esquema evoluciona mediante migraciones secuenciales y `PRAGMA user_version`; la
versión sólo cambia después de completar la migración dentro de una transacción.

El reloj de aplicación usa la zona IANA `America/Costa_Rica` para reglas de calendario,
filtros y presentación. Los movimientos se manejan internamente como instantes UTC y se
persisten en formato canónico `YYYY-MM-DDTHH:MM:SSZ`; la zona configurada en Windows no
cambia su significado. Si el reloj del equipo retrocede respecto al último movimiento,
la aplicación rechaza nuevas entradas o salidas hasta corregirlo.

La búsqueda textual usa índices SQLite FTS5 con tokenizer `trigram` para contratistas,
empresas y usuarios: desde tres caracteres es indexada e insensible a mayúsculas y
diacríticos.

La creación del Root inicial y la protección del último Root activo se ejecutan en
transacciones `IMMEDIATE`, de modo que la lectura de la condición y su escritura son una
sola operación atómica.

## Arquitectura

```text
Interfaz React (desktop/src)
  → comandos Tauri (desktop/src-tauri)
    → AppCore (src/application) → Services / Queries → Repositories → SQLite
```

- [`src/`](src/): núcleo en Rust (`control_acceso`). `AppCore` posee la única conexión
  y compone repositorios y servicios para cada caso de uso; las reglas puras viven en
  `domain` y en el crate [`reglas/`](reglas/).
- [`desktop/src-tauri/`](desktop/src-tauri/): backend Tauri (llaves DPAPI, respaldos,
  recuperación de Root, actualizador).
- [`desktop/src/`](desktop/src/): interfaz React + TypeScript.
- [`sqlite3mc-vendor-lib/`](sqlite3mc-vendor-lib/): amalgamation de SQLite3MC
  vendorizado.

## Desarrollo y verificación

Una vez por máquina, antes de cualquier build o test, se compila el motor SQLite
cifrado:

```text
cargo build --release --manifest-path sqlite3mc-vendor-lib/Cargo.toml
```

Núcleo (raíz del repo):

```text
cargo fmt --check
cargo clippy --all-targets
cargo test
cargo test --features "serde,dev-auth"
```

Escritorio:

```text
cd desktop && npm ci && npm run lint && npm run test
cd desktop/src-tauri && cargo clippy --all-targets && cargo test
cd desktop && npm run tauri dev
```

La feature `dev-auth` está deshabilitada por defecto y sólo crea una identidad de
navegación en memoria. No escribe en SQLite ni contiene credenciales conocidas.

[`docs/pendientes.md`](docs/pendientes.md) mantiene el listado de trabajo pendiente y
[`docs/decisiones-tecnicas.md`](docs/decisiones-tecnicas.md), el porqué de las
decisiones.
