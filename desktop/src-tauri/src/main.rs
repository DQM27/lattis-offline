// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Recuperar el acceso de Root por línea de comandos (ver
    // `recuperacion.rs`): corre sola, sin abrir la app.
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref()
        == Some(control_acceso_desktop_lib::ARGUMENTO_RECUPERAR_ROOT)
    {
        std::process::exit(control_acceso_desktop_lib::recuperar_root_por_consola());
    }
    control_acceso_desktop_lib::run();
}
