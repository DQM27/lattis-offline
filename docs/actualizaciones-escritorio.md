# Actualizaciones de Lattis Offline

Nada se publica en GitHub. La app busca la versión nueva en una sola
dirección (`plugins.updater.endpoints` de `desktop/src-tauri/tauri.conf.json`):

```
https://lt.megabrisas.com/offline/escritorio/latest.json
```

Es el almacenamiento de descargas (Cloudflare R2), en una carpeta aparte de
Lattis en línea. Bajar una actualización es lo único que la app hace por
internet; no sube ningún dato.

Cada instalador va firmado con la llave de Lattis Offline y la app lo
verifica contra `plugins.updater.pubkey` antes de instalarlo. La llave
privada y su contraseña están fuera del repositorio (`/.claves/`, ignorada
por git, con copia aparte) y en los secretos `TAURI_SIGNING_PRIVATE_KEY` y
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. **Si se pierde la llave privada, los
equipos instalados ya no aceptan actualizaciones.**

## Publicar una versión

1. Subir la versión en `desktop/src-tauri/tauri.conf.json` (y en
   `desktop/src-tauri/Cargo.toml` y `desktop/package.json`), en `main`.
2. Crear y subir el tag con esa misma versión: `git tag v1.0.1 && git push origin v1.0.1`.

`release.yml` comprueba que el tag coincide con la versión, corre las
pruebas, compila y firma el instalador NSIS y lo publica en R2:

1. el instalador, como `offline/escritorio/<nombre>-<12 primeros del SHA-256>.exe`
   (inmutable);
2. al final, el manifiesto `offline/escritorio/latest.json`, sin caché.

Sin GitHub como respaldo, si faltan los secretos de R2 o falla una subida, la
publicación **falla a la vista** y los equipos siguen en la versión anterior.

El disparo manual (`workflow_dispatch`) compila y firma pero no publica: deja
el instalador como artefacto de Actions por 3 días, para probarlo.

## Lo que necesita la CI

- Secretos: `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` (token
  de R2 con escritura en el bucket) y los dos de firma de arriba.
- Variable: `R2_BUCKET`.

## Comprobar una publicación

```sh
curl -s https://lt.megabrisas.com/offline/escritorio/latest.json
```

Tiene que mostrar la `version` recién publicada y una `url` que empiece por
`https://lt.megabrisas.com/offline/escritorio/`.
