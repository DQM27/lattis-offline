//! Recuperar el acceso de Root por línea de comandos:
//! `"Lattis Offline.exe" --recuperar-root`.
//!
//! Es para alguien con experiencia y no aparece en la app ni en el menú de
//! Inicio. Lo que de verdad la protege no es lo escondida que esté sino que
//! pide la **clave de recuperación** de los respaldos, la que el cliente
//! tiene en papel: quien la tiene ya puede restaurar la base entera, así que
//! esto no le da nada que no tuviera. Sin clave de recuperación en el equipo,
//! se niega.
//!
//! Pide la app cerrada (el mismo candado que impide abrirla dos veces), hace
//! un respaldo antes de tocar nada, da una clave temporal que hay que cambiar
//! al entrar, reactiva al Root si estaba inactivo y lo deja en Auditoría con
//! el usuario de Windows que lo hizo.

use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::time::Duration;

use control_acceso::application::AppCore;
use control_acceso::database::connection::ruta_base_datos;
use control_acceso::database::queries::recuperacion_root::UsuarioRoot;
use control_acceso::instancia::InstanciaGuard;
use control_acceso::respaldos::{ClaveRecuperacion, MotivoRespaldo};
use control_acceso::tiempo::RelojSistema;
use windows::Win32::System::Console::{
    AllocConsole, CONSOLE_MODE, ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE,
    SetConsoleMode,
};
use zeroize::Zeroizing;

use crate::{clave_cifrado, respaldos};

/// El argumento que la activa.
pub const ARGUMENTO: &str = "--recuperar-root";
const INTENTOS: u32 = 3;
const ESPERA_TRAS_FALLO: Duration = Duration::from_secs(2);

/// Corre la herramienta y devuelve el código de salida del proceso.
pub fn recuperar_root_por_consola() -> i32 {
    // La app es de ventana (sin consola): abre una propia. Si ya hay una
    // (compilación de desarrollo), esto falla sin consecuencias.
    // SAFETY: llamada sin argumentos; sólo crea la consola del proceso.
    let _ = unsafe { AllocConsole() };
    let codigo = match ejecutar() {
        Ok(()) => 0,
        Err(mensaje) => {
            println!("\n{mensaje}");
            1
        }
    };
    print!("\nPresione Enter para cerrar.");
    let _ = io::stdout().flush();
    let _ = leer_linea();
    codigo
}

fn ejecutar() -> Result<(), String> {
    println!("Recuperar el acceso de Root — Lattis Offline");
    println!("============================================\n");

    let ruta_base = ruta_base_datos()
        .map_err(|error| format!("No se pudo resolver la ruta de la base de datos: {error}"))?;
    if !ruta_base.is_file() {
        return Err("Este equipo no tiene base de datos de Lattis Offline.".into());
    }
    let _instancia = InstanciaGuard::adquirir(&ruta_base).map_err(|_| {
        "Cierre Lattis Offline antes de continuar: la app está abierta.".to_string()
    })?;
    let Some(clave_equipo) = respaldos::clave_guardada()? else {
        return Err(
            "Este equipo no tiene clave de recuperación, así que no se puede recuperar el \
             acceso de Root. Si hay otro usuario Root, que le dé una clave temporal desde \
             Usuarios."
                .into(),
        );
    };
    let directorio = clave_cifrado::directorio_clave()
        .ok_or_else(|| "No se pudo resolver el directorio %APPDATA%".to_string())?;
    let clave_base = clave_cifrado::resolver_clave(&directorio, &ruta_base)
        .map_err(|error| format!("No se pudo abrir la base: {error}"))?;
    let core = AppCore::abrir_con_reloj_cifrado(&ruta_base, &clave_base, Arc::new(RelojSistema))
        .map_err(|error| format!("No se pudo abrir la base: {error}"))?;

    let roots = core
        .usuarios_root()
        .map_err(|error| format!("No se pudieron leer los usuarios: {error}"))?;
    let root = elegir_root(&roots)?;
    pedir_clave(&clave_equipo)?;

    core.respaldar(
        &respaldos::carpeta(&ruta_base),
        &clave_equipo,
        MotivoRespaldo::AntesDeRecuperarRoot,
        respaldos::VERSION_APP,
    )
    .map_err(|error| format!("No se pudo hacer el respaldo previo; no se cambió nada: {error}"))?;
    println!("Se hizo un respaldo antes del cambio.");

    let origen = format!(
        "Línea de comandos, usuario de Windows {} en {}",
        variable("USERNAME"),
        variable("COMPUTERNAME")
    );
    let temporal = core
        .recuperar_acceso_root(root, &origen)
        .map_err(|error| format!("No se pudo recuperar el acceso: {error}"))?;
    println!("\nClave temporal de {}:  {temporal}", root.nombre);
    println!("Debe cambiarla al entrar. No se vuelve a mostrar.");
    if !root.activo {
        println!("El usuario estaba inactivo: quedó activo de nuevo.");
    }
    println!("Quedó registrado en Auditoría.");
    Ok(())
}

fn variable(nombre: &str) -> String {
    std::env::var(nombre).unwrap_or_else(|_| "desconocido".into())
}

fn elegir_root(roots: &[UsuarioRoot]) -> Result<&UsuarioRoot, String> {
    if roots.is_empty() {
        return Err(
            "La base no tiene usuarios Root. Abra la app: la primera pantalla crea uno.".into(),
        );
    }
    println!("Usuarios Root:");
    for (indice, root) in roots.iter().enumerate() {
        let estado = if root.activo { "activo" } else { "inactivo" };
        println!(
            "  {}) {} — cédula {} ({estado})",
            indice + 1,
            root.nombre,
            root.cedula
        );
    }
    print!("Elija el número: ");
    let _ = io::stdout().flush();
    let texto = leer_linea()?;
    texto
        .trim()
        .parse::<usize>()
        .ok()
        .and_then(|numero| numero.checked_sub(1))
        .and_then(|indice| roots.get(indice))
        .ok_or_else(|| "Ese número no está en la lista; no se cambió nada.".to_string())
}

fn pedir_clave(clave_equipo: &ClaveRecuperacion) -> Result<(), String> {
    for intento in 1..=INTENTOS {
        let escrita = leer_oculto("\nClave de recuperación: ")?;
        if ClaveRecuperacion::desde_texto(&escrita).is_ok_and(|clave| &clave == clave_equipo) {
            return Ok(());
        }
        println!("La clave no coincide con la de este equipo.");
        if intento < INTENTOS {
            std::thread::sleep(ESPERA_TRAS_FALLO);
        }
    }
    Err("Demasiados intentos; no se cambió nada.".into())
}

fn leer_linea() -> Result<Zeroizing<String>, String> {
    let mut linea = Zeroizing::new(String::new());
    io::stdin()
        .lock()
        .read_line(&mut linea)
        .map_err(|error| format!("No se pudo leer la consola: {error}"))?;
    Ok(linea)
}

/// Lee una línea sin mostrar lo que se escribe.
fn leer_oculto(pregunta: &str) -> Result<Zeroizing<String>, String> {
    print!("{pregunta}");
    let _ = io::stdout().flush();
    let mut modo = CONSOLE_MODE::default();
    // SAFETY: consultas y cambios de modo sobre la consola del propio
    // proceso; `modo` vive durante las llamadas.
    let entrada = unsafe { GetStdHandle(STD_INPUT_HANDLE) }
        .ok()
        .filter(|entrada| unsafe { GetConsoleMode(*entrada, &raw mut modo) }.is_ok());
    if let Some(entrada) = entrada {
        // SAFETY: mismo manejador de consola, ya validado por GetConsoleMode.
        let _ = unsafe { SetConsoleMode(entrada, CONSOLE_MODE(modo.0 & !ENABLE_ECHO_INPUT.0)) };
    }
    let linea = leer_linea();
    if let Some(entrada) = entrada {
        // SAFETY: devuelve el modo original al mismo manejador.
        let _ = unsafe { SetConsoleMode(entrada, modo) };
        println!();
    }
    linea
}
