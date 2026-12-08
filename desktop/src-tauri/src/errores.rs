//! Errores de JavaScript del frontend (`window.onerror`, promesas sin
//! atrapar y los que atrapa un `ErrorBoundary`, ver `desktop/src/errores.ts`).
//!
//! Lattis Offline no manda nada a internet: quedan en el registro local que
//! escribe `tauri-plugin-log` (`%LOCALAPPDATA%\<identificador>\logs`), junto
//! con los errores del lado Rust.

/// Largo máximo de lo que manda el frontend (título y traza de un error de
/// JavaScript): un mensaje gigante no llena el registro.
const MAXIMO_TITULO_JS: usize = 2_000;
const MAXIMO_TRAZA_JS: usize = 16 * 1024;

/// Recorta un texto a `maximo` bytes sin partir un carácter.
fn recortar(texto: &str, maximo: usize) -> &str {
    if texto.len() <= maximo {
        return texto;
    }
    let mut fin = maximo;
    while !texto.is_char_boundary(fin) {
        fin -= 1;
    }
    &texto[..fin]
}

/// Un error de JavaScript: título (`TypeError: …`) y la traza del navegador
/// (`error.stack`).
#[tauri::command]
pub fn reportar_error_js(titulo: String, traza: String) {
    log::error!(
        "error de JavaScript: {}\n{}",
        recortar(&titulo, MAXIMO_TITULO_JS),
        recortar(&traza, MAXIMO_TRAZA_JS)
    );
}

#[cfg(test)]
mod tests {
    use super::recortar;

    #[test]
    fn recorta_sin_partir_un_caracter() {
        assert_eq!(recortar("abc", 10), "abc");
        assert_eq!(recortar("cédula", 2), "c", "la é ocupa dos bytes");
        assert_eq!(recortar("cédula", 3), "cé");
    }
}
