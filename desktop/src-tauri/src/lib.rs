use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use control_acceso::application::AppCore;
use control_acceso::database::connection::ruta_base_datos;
use control_acceso::instancia::InstanciaGuard;
use control_acceso::tiempo::RelojSistema;
use tauri::Manager;
use zeroize::Zeroizing;

#[cfg(windows)]
mod clave_cifrado;
mod comandos;
mod dto;
mod errores;
mod estado;
mod pdf;
#[cfg(windows)]
mod recuperacion;
#[cfg(windows)]
mod respaldos;

use estado::GuiState;

#[cfg(windows)]
pub use recuperacion::{ARGUMENTO as ARGUMENTO_RECUPERAR_ROOT, recuperar_root_por_consola};

/// Deja rastro de un fallo fatal de arranque en un archivo propio, sin
/// depender de `tauri_plugin_log` -- a esta altura todavía no existe
/// (`configurar_plugins_condicionales` corre recién dentro de `.setup()`,
/// después de tener una `AppHandle`; ver
/// docs/auditorias/plan-qa-buenas-practicas-2026-09-17.md, punto 5.3).
/// Mismo directorio (`%LOCALAPPDATA%\<identifier>\logs`) donde el plugin
/// deja los suyos una vez que arranca, para que quien busque logs de este
/// sitio los encuentre todos juntos. Cualquier fallo acá adentro (no se
/// pudo leer `LOCALAPPDATA`, no se pudo crear el directorio/archivo) se
/// descarta en silencio a propósito: esta función corre en el peor
/// momento posible del arranque, no puede volverse ella misma un segundo
/// punto de fallo.
#[cfg(windows)]
fn registrar_fallo_fatal_en_archivo(mensaje: &str) {
    use std::io::Write;

    let Ok(local_app_data) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let directorio = std::path::Path::new(&local_app_data)
        .join("com.dqm27.lattis.offline")
        .join("logs");
    if std::fs::create_dir_all(&directorio).is_err() {
        return;
    }
    let Ok(mut archivo) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(directorio.join("fallo-fatal-arranque.log"))
    else {
        return;
    };
    let _ = writeln!(archivo, "[{}] {mensaje}", chrono::Utc::now().to_rfc3339());
}

/// Muestra un diálogo nativo con el error y termina el proceso — para los
/// fallos de arranque previos a `tauri::Builder` (base dañada/bloqueada,
/// doble instancia), donde antes había un `.expect()`/`panic!` crudo sin
/// ventana ni mensaje legible para quien no lee consola.
fn mostrar_error_fatal_y_salir(mensaje: &str) -> ! {
    #[cfg(windows)]
    registrar_fallo_fatal_en_archivo(mensaje);

    #[cfg(windows)]
    {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Control de Acceso — Error al iniciar")
            .set_description(mensaje)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    #[cfg(not(windows))]
    {
        eprintln!("{mensaje}");
    }
    std::process::exit(1)
}

/// Resuelve la clave y abre `AppCore`. Unifica el error de `resolver_clave`
/// (`ErrorClaveBaseDatos`) y el de `abrir_con_reloj_cifrado`
/// (`BootstrapError`) a `String` porque a quien llama sólo le interesa
/// mostrarlo/reintentar, no distinguir de cuál de los dos vino.
#[cfg(windows)]
fn intentar_abrir_nucleo(
    directorio_credenciales: &Path,
    ruta_base_datos: &Path,
) -> Result<(Zeroizing<[u8; 32]>, AppCore), String> {
    let clave = clave_cifrado::resolver_clave(directorio_credenciales, ruta_base_datos)
        .map_err(|error| error.to_string())?;
    // Sin servidor contra el cual comparar, la hora es la de Windows.
    let core = AppCore::abrir_con_reloj_cifrado(ruta_base_datos, &clave, Arc::new(RelojSistema))
        .map_err(|error| error.to_string())?;
    Ok((clave, core))
}

/// Abre el núcleo o termina con el error a la vista. Sin nube no hay de dónde
/// reconstruir: un archivo que no abre se deja intacto, tal cual está, para
/// recuperarlo desde un respaldo; la app nunca lo reemplaza por una base vacía.
fn abrir_nucleo(
    directorio_credenciales: &Path,
    ruta_base_datos: &Path,
) -> (Zeroizing<[u8; 32]>, AppCore) {
    intentar_abrir_nucleo(directorio_credenciales, ruta_base_datos).unwrap_or_else(|error| {
        log::error!("no se pudo abrir la base de datos local: {error}");
        mostrar_error_fatal_y_salir(&format!(
            "No se pudo abrir la base de datos de este equipo. El archivo no se modificó.\n\n{error}"
        ))
    })
}

/// Cuánto espera la red de seguridad de `configurar_cierre_de_splash` antes
/// de forzar el cierre si el frontend nunca invocó `mostrar_ventana_principal`.
/// Generoso a propósito -- NO es el mecanismo normal de cierre (ese es el
/// invoke desde React apenas pinta la pantalla real, sin esperar nada fijo),
/// sólo la red de seguridad para primer-arranque/bases grandes o un frontend
/// colgado. Si esto llega a dispararse en producción es señal de un bug real
/// (ver el log y el error que deja `configurar_cierre_de_splash`), no de que el
/// arranque tardó -- por eso no se acorta para "que se sienta rápido": lo que
/// tiene que sentirse rápido es el camino normal, no este timeout.
const ESPERA_MAXIMA_SPLASH: Duration = Duration::from_secs(8);

/// Marca si `mostrar_ventana_principal` (camino normal, invocado desde
/// `App.tsx`) ya corrió -- lo consulta la red de seguridad de
/// `configurar_cierre_de_splash` para saber si de verdad hace falta forzar
/// algo, en vez de inferirlo de si `get_webview_window("splashscreen")`
/// todavía devuelve `Some` (ambiguo: `close()` no destruye la ventana en el
/// acto, así que esa devolvería `Some` durante una ventana de tiempo corta
/// aunque el cierre normal ya haya arrancado, y generaría un falso positivo
/// en el log y el registro de errores de abajo).
struct EstadoSplash {
    cerrado_por_frontend: std::sync::atomic::AtomicBool,
}

/// Cierra el splash (si sigue abierto) y muestra/enfoca la principal (si
/// todavía estaba oculta) -- idempotente (`close`/`show` no fallan si ya se
/// llamaron antes), la llama tanto el comando de abajo (camino normal) como
/// la red de seguridad, cualquiera que llegue primero gana y el otro no hace
/// nada dañino.
fn cerrar_splash_y_mostrar_principal(app: &tauri::AppHandle) {
    if let Some(splash) = app.get_webview_window("splashscreen") {
        let _ = splash.close();
    }
    if let Some(principal) = app.get_webview_window("main") {
        let _ = principal.show();
        let _ = principal.set_focus();
    }
}

/// Camino normal de cierre del splash -- lo invoca `App.tsx` apenas React
/// terminó de pintar la pantalla real (login o alta inicial), nunca antes:
/// mostrar la principal un instante antes de que el DOM tenga ese contenido
/// es lo que antes producía un parpadeo en blanco (ver comentario en
/// `App.tsx` junto al `useEffect` que llama esto).
#[tauri::command]
fn mostrar_ventana_principal(app: tauri::AppHandle) {
    app.state::<EstadoSplash>()
        .cerrado_por_frontend
        .store(true, std::sync::atomic::Ordering::SeqCst);
    cerrar_splash_y_mostrar_principal(&app);
}

/// Arma el cierre del splash: el camino normal es el invoke de arriba desde
/// React, disparado apenas hay algo real que mostrar (no un tiempo fijo,
/// para no esperar de más cuando el arranque es rápido ni mostrar la
/// principal en blanco cuando es lento). Esto sólo agrega la red de
/// seguridad -- reportado 2026-09-18: antes de tenerla, si el frontend nunca
/// llegaba a invocar el comando (excepción antes de tiempo, JS colgado), el
/// splash quedaba flotando arriba de la principal para siempre.
fn configurar_cierre_de_splash(app: &tauri::App) {
    app.manage(EstadoSplash {
        cerrado_por_frontend: std::sync::atomic::AtomicBool::new(false),
    });

    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(ESPERA_MAXIMA_SPLASH).await;
        let ya_cerrado = handle
            .state::<EstadoSplash>()
            .cerrado_por_frontend
            .load(std::sync::atomic::Ordering::SeqCst);
        if !ya_cerrado {
            let mensaje = format!(
                "splash: el frontend no invocó mostrar_ventana_principal en \
                 {}s, se fuerza el cierre desde la red de seguridad",
                ESPERA_MAXIMA_SPLASH.as_secs()
            );
            log::warn!("{mensaje}");
            cerrar_splash_y_mostrar_principal(&handle);
        }
    });
    if let Some(principal) = app.get_webview_window("main") {
        let handle_para_cierre = app.handle().clone();
        principal.on_window_event(move |evento| {
            // Si cierran la principal antes de que el frontend llegue a
            // invocar el comando de arriba, el splash queda huérfano
            // manteniendo vivo el proceso -- lo cierra también.
            if matches!(evento, tauri::WindowEvent::Destroyed)
                && let Some(splash) = handle_para_cierre.get_webview_window("splashscreen")
            {
                let _ = splash.close();
            }
        });
    }
}

/// Resuelve ruta/candado de instancia/clave de cifrado y abre `AppCore` --
/// separado de `run()` únicamente para mantenerla bajo el tope de líneas de
/// Clippy (`too_many_lines`); sin lógica propia, es el mismo arranque que
/// antes vivía inline.
/// Toma el candado de instancia. Al reiniciar (después de restaurar o de
/// actualizar) la ventana anterior puede tardar un momento en soltarlo: se
/// reintenta unos segundos antes de darse por vencido.
fn adquirir_instancia(
    ruta_base_datos: &Path,
) -> Result<InstanciaGuard, control_acceso::instancia::InstanciaError> {
    const REINTENTOS: u32 = 20;
    let mut intento = 1;
    loop {
        match InstanciaGuard::adquirir(ruta_base_datos) {
            Err(control_acceso::instancia::InstanciaError::YaEstaEnEjecucion { .. })
                if intento < REINTENTOS =>
            {
                intento += 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            resultado => return resultado,
        }
    }
}

fn preparar_nucleo() -> (PathBuf, InstanciaGuard, Zeroizing<[u8; 32]>, AppCore) {
    let ruta_base_datos = ruta_base_datos().unwrap_or_else(|error| {
        mostrar_error_fatal_y_salir(&format!(
            "No se pudo resolver la ruta de la base de datos: {error}"
        ))
    });
    let instancia = adquirir_instancia(&ruta_base_datos).unwrap_or_else(|error| {
        mostrar_error_fatal_y_salir(&format!(
            "No se pudo adquirir el candado de instancia (¿ya hay otra ventana abierta con esta \
             misma base de datos?): {error}"
        ))
    });
    // Una restauración preparada desde Sistema o desde la primera pantalla
    // se pone en su lugar ahora, con el candado tomado y antes de abrir la
    // base (ver `control_acceso::respaldos`).
    #[cfg(windows)]
    match control_acceso::respaldos::aplicar_restauracion_pendiente(&ruta_base_datos) {
        Ok(true) => log::warn!("se restauró un respaldo al arrancar"),
        Ok(false) => {}
        Err(error) => mostrar_error_fatal_y_salir(&format!(
            "No se pudo poner en su lugar el respaldo que se iba a restaurar. La base no se \
             modificó.\n\n{error}"
        )),
    }
    // Clave de la base: nunca hardcodeada ni derivada de un identificador
    // adivinable (Machine GUID, usuario, MAC...) -- 32 bytes aleatorios,
    // generados una sola vez y protegidos en disco con DPAPI (scope del
    // usuario actual de Windows). Ver `clave_cifrado.rs` para el porqué.
    //
    // Deliberadamente NO vive en la misma carpeta que la base
    // (`%LOCALAPPDATA%`): un evento que corrompe o borra esa carpeta no se
    // lleva también la clave. `%APPDATA%` es un árbol separado.
    let directorio_credenciales = clave_cifrado::directorio_clave().unwrap_or_else(|| {
        mostrar_error_fatal_y_salir("No se pudo resolver el directorio %APPDATA%")
    });
    let (clave_base_datos, core) = abrir_nucleo(&directorio_credenciales, &ruta_base_datos);
    (ruta_base_datos, instancia, clave_base_datos, core)
}

/// Registra los plugins que no se cargan siempre (updater fuera de móvil,
/// logging solo en debug) -- separado de `run()` únicamente para mantenerla
/// bajo el tope de líneas de Clippy (mismo motivo que `preparar_nucleo`).
fn configurar_plugins_condicionales(app: &tauri::AppHandle) -> tauri::Result<()> {
    // El updater no existe en móvil — esta app es 100% escritorio (ver
    // el comentario de crate-type arriba), pero se guarda el gate
    // igual, mismo criterio que el ejemplo oficial de Tauri.
    #[cfg(desktop)]
    app.plugin(tauri_plugin_updater::Builder::new().build())?;

    // Antes solo corría en debug -- en producción no quedaba ningún rastro
    // de qué pasó cuando algo falla en un sitio real (ver
    // docs/auditorias/plan-qa-buenas-practicas-2026-09-17.md, "Logs
    // útiles"/"Observabilidad"). Los targets por defecto del plugin ya
    // escriben a un archivo rotado (`LogDir`, tope 40 KB, `KeepOne`) además
    // de stdout -- no hace falta configurar nada de eso a mano. Solo se baja
    // el nivel en release para no llenar el archivo con ruido de uso normal:
    // `Warn` deja fallos y advertencias reales, no cada operación exitosa.
    let nivel = if cfg!(debug_assertions) {
        log::LevelFilter::Info
    } else {
        log::LevelFilter::Warn
    };
    app.plugin(tauri_plugin_log::Builder::default().level(nivel).build())?;
    Ok(())
}

/// Cuerpo del `.setup()` de `run()` -- separado únicamente para mantenerla
/// bajo el tope de líneas de Clippy (mismo motivo que `preparar_nucleo`/
/// `configurar_plugins_condicionales`).
fn configurar_arranque(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    configurar_plugins_condicionales(app.handle())?;
    configurar_cierre_de_splash(app);
    Ok(())
}

/// Todos los comandos Tauri que puede invocar el frontend -- separado de
/// `run()` sólo para mantenerla bajo el tope de líneas de Clippy. Es una
/// lista plana de nombres (una línea por comando): partirla en dos no la
/// haría más clara, así que el tope no aplica acá.
#[allow(clippy::too_many_lines)]
fn manejador_de_comandos() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        comandos::autenticacion::requiere_configuracion_inicial,
        comandos::autenticacion::crear_root_inicial,
        comandos::autenticacion::login,
        comandos::autenticacion::cambiar_password,
        comandos::autenticacion::cerrar_sesion,
        comandos::usuarios::listar_usuarios,
        comandos::usuarios::crear_usuario,
        comandos::usuarios::editar_usuario,
        comandos::usuarios::restablecer_password_usuario,
        comandos::contratistas::buscar_contratistas,
        comandos::praind::estado_carne_praind,
        comandos::praind::ver_carne_praind,
        comandos::praind::cargar_carne_praind_archivo,
        comandos::contratistas::crear_contratista,
        comandos::contratistas::actualizar_contratista,
        comandos::contratistas::reglas_formulario_contratista,
        comandos::contratistas::tipos_ingreso_seleccionables,
        comandos::empresas::listar_empresas,
        comandos::empresas::listar_empresas_seleccionables,
        comandos::empresas::buscar_empresas,
        comandos::empresas::crear_empresa,
        comandos::empresas::actualizar_empresa,
        comandos::empresas::establecer_empresa_activa,
        comandos::ingresos::listar_ingresos_activos,
        comandos::ingresos::avisos_permanencia,
        comandos::ingresos::preparar_ingreso,
        comandos::ingresos::registrar_ingreso,
        comandos::ingresos::registrar_salida,
        comandos::ingresos::registrar_salidas_contratistas,
        comandos::funciones::listar_funciones,
        comandos::importacion::base_lista_para_importar,
        comandos::importacion::importar_desde_nube,
        comandos::funciones::establecer_funcion,
        comandos::respaldos::estado_respaldos,
        comandos::respaldos::generar_clave_respaldo,
        comandos::respaldos::respaldar_ahora,
        comandos::respaldos::establecer_retencion_respaldos,
        comandos::respaldos::copiar_respaldo,
        comandos::respaldos::revisar_respaldo,
        comandos::respaldos::restaurar_respaldo,
        comandos::respaldos::respaldar_antes_de_actualizar,
        comandos::personal_kof::listar_encargados_ruta,
        comandos::personal_kof::listar_encargados_ruta_seleccionables,
        comandos::personal_kof::crear_encargado_ruta,
        comandos::personal_kof::actualizar_encargado_ruta,
        comandos::proveedores::listar_empresas_proveedor,
        comandos::proveedores::listar_empresas_proveedor_seleccionables,
        comandos::proveedores::buscar_empresas_proveedor,
        comandos::proveedores::buscar_empresas_proveedor_seleccionables,
        comandos::proveedores::empresas_proveedor_parecidas,
        comandos::proveedores::crear_empresa_proveedor,
        comandos::proveedores::establecer_empresa_proveedor_activa,
        comandos::proveedores::registrar_ingreso_proveedor,
        comandos::proveedores::registrar_salida_proveedor,
        comandos::proveedores::listar_proveedores_activos,
        comandos::proveedores::listar_historial_ingresos_proveedor,
        comandos::correo::registrar_ingreso_correo,
        comandos::correo::registrar_salida_correo,
        comandos::correo::listar_correos_activos,
        comandos::correo::listar_historial_ingresos_correo,
        comandos::gafetes_provisionales::buscar_encargados_ruta_provisional,
        comandos::gafetes_provisionales::entregar_gafete_provisional,
        comandos::gafetes_provisionales::registrar_devolucion_gafete_provisional,
        comandos::gafetes_provisionales::listar_gafetes_provisionales_activos,
        comandos::gafetes_provisionales::listar_gafetes_provisionales_historial,
        comandos::historial::listar_historial,
        comandos::historial::exportar_historial,
        comandos::historial::exportar_historial_pdf,
        comandos::exportacion::guardar_csv,
        comandos::exportacion::exportar_tabla_xlsx,
        comandos::exportacion::exportar_tabla_pdf,
        comandos::auditoria::listar_auditoria,
        comandos::auditoria::listar_auditoria_gafetes,
        comandos::gafetes::buscar_gafetes,
        comandos::gafetes::tenedores_del_gafete,
        comandos::gafetes::historial_gafete,
        comandos::gafetes::crear_gafete,
        comandos::gafetes::crear_gafetes_rango,
        comandos::gafetes::reportar_gafete_perdido,
        comandos::gafetes::registrar_pago_gafete,
        comandos::gafetes::recuperar_gafete,
        comandos::gafetes::catalogo_conteo_gafetes,
        comandos::gafetes::leer_numero_conteo_gafetes,
        comandos::gafetes::comprobar_conteo_gafetes,
        errores::reportar_error_js,
        mostrar_ventana_principal,
    ]
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// Inicia la aplicación de escritorio y registra todos los comandos Tauri.
///
/// Umbrales de permanencia acortados, SÓLO en builds de desarrollo, para ver los
/// avisos sin esperar 12 horas: `CONTROL_ACCESO_PERMANENCIA_MINUTOS=1,2` (aviso
/// al minuto, crítico a los dos). En una build de producción se ignora siempre.
fn umbrales_de_prueba() -> Option<control_acceso::domain::permanencia::UmbralesPermanencia> {
    if !cfg!(debug_assertions) {
        return None;
    }
    umbrales_desde_texto(&std::env::var("CONTROL_ACCESO_PERMANENCIA_MINUTOS").ok()?)
}

fn umbrales_desde_texto(
    texto: &str,
) -> Option<control_acceso::domain::permanencia::UmbralesPermanencia> {
    let (aviso, critico) = texto.split_once(',')?;
    let aviso: i64 = aviso.trim().parse().ok()?;
    let critico: i64 = critico.trim().parse().ok()?;
    (aviso > 0 && critico > aviso).then(|| {
        control_acceso::domain::permanencia::UmbralesPermanencia {
            aviso: chrono::Duration::minutes(aviso),
            critico: chrono::Duration::minutes(critico),
        }
    })
}

/// # Panics
///
/// Tauri finaliza el arranque si no puede construir o ejecutar su runtime.
pub fn run() {
    let (ruta_base_datos, instancia, clave_base_datos, mut core) = preparar_nucleo();
    if let Some(umbrales) = umbrales_de_prueba() {
        log::warn!("umbrales de permanencia de PRUEBA activos: {umbrales:?}");
        core.establecer_umbrales_permanencia(umbrales);
    }
    #[cfg(windows)]
    respaldos::iniciar_respaldo_diario(ruta_base_datos.clone(), Zeroizing::new(*clave_base_datos));
    let estado = GuiState::new(core, instancia, ruta_base_datos, clave_base_datos);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .manage(estado)
        .setup(configurar_arranque)
        .invoke_handler(manejador_de_comandos())
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, evento| {
            if matches!(evento, tauri::RunEvent::Exit) {
                app.state::<GuiState>().cerrar_sesion();
            }
        });
}

#[cfg(test)]
mod pruebas_umbrales {
    use super::umbrales_desde_texto;

    #[test]
    fn acepta_minutos_de_aviso_y_critico() {
        let umbrales = umbrales_desde_texto("1, 2").unwrap();
        assert_eq!(umbrales.aviso, chrono::Duration::minutes(1));
        assert_eq!(umbrales.critico, chrono::Duration::minutes(2));
    }

    #[test]
    fn rechaza_lo_que_no_es_un_par_valido() {
        assert!(umbrales_desde_texto("").is_none());
        assert!(umbrales_desde_texto("5").is_none());
        assert!(umbrales_desde_texto("a,b").is_none());
        assert!(umbrales_desde_texto("0,2").is_none());
        assert!(umbrales_desde_texto("3,3").is_none());
        assert!(umbrales_desde_texto("4,2").is_none());
    }
}
