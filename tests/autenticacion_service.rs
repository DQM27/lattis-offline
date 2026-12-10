use chrono::Utc;
use rusqlite::Connection;

use control_acceso::database::repositories::usuario_repository::{
    SqliteUsuarioRepository, UsuarioRepository,
};
use control_acceso::database::schema::initialize_database;
use control_acceso::models::usuario::{RolUsuario, Usuario};
use control_acceso::services::autenticacion_service::AutenticacionService;
use control_acceso::services::error::AutenticacionError;
use control_acceso::services::password::generar_hash;
use control_acceso::tiempo::serializar_utc;

fn base() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    initialize_database(&connection).unwrap();
    connection
}

fn guardar(connection: &Connection, activo: bool, hash: String) -> i64 {
    guardar_con_cache(connection, activo, hash, None, false)
}

fn guardar_con_cache(
    connection: &Connection,
    activo: bool,
    hash: String,
    password_hash_confirmado_en: Option<String>,
    password_temporal_cacheada: bool,
) -> i64 {
    SqliteUsuarioRepository::new(connection)
        .crear(&Usuario {
            id: 0,
            cedula: "1001".to_string(),
            nombre: "Usuario Uno".to_string(),
            password_hash: hash,
            rol: RolUsuario::Administrador,
            activo,
            password_hash_confirmado_en,
            password_temporal_cacheada,
        })
        .unwrap()
}

#[test]
fn credenciales_correctas_devuelven_usuario_y_rol() {
    let connection = base();
    let id = guardar(&connection, true, generar_hash("password1").unwrap());
    let repository = SqliteUsuarioRepository::new(&connection);
    let usuario = AutenticacionService::new(&repository)
        .autenticar("  1001  ", "password1")
        .unwrap();
    assert_eq!(usuario.id, id);
    assert_eq!(usuario.cedula, "1001");
    assert_eq!(usuario.nombre, "Usuario Uno");
    assert_eq!(usuario.rol, RolUsuario::Administrador);
}

#[test]
fn password_incorrecto_y_cedula_inexistente_no_revelan_diferencias() {
    let connection = base();
    guardar(&connection, true, generar_hash("password1").unwrap());
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = AutenticacionService::new(&repository);
    assert!(matches!(
        servicio.autenticar("1001", "incorrecta"),
        Err(AutenticacionError::CredencialesInvalidas)
    ));
    assert!(matches!(
        servicio.autenticar("9999", "password1"),
        Err(AutenticacionError::CredencialesInvalidas)
    ));
}

/// Una cédula inexistente ya no se rechaza al instante: corre Argon2 contra
/// un hash de relleno, para que la demora no delate qué cédulas tienen
/// cuenta. Cota holgada (un cuarto) para que la prueba no dependa de la
/// carga de la máquina: antes del arreglo la cédula inexistente tardaba
/// microsegundos contra decenas o cientos de milisegundos de Argon2.
#[test]
fn una_cedula_inexistente_tarda_lo_que_una_verificacion_real() {
    use std::time::{Duration, Instant};

    let connection = base();
    guardar(&connection, true, generar_hash("password1").unwrap());
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = AutenticacionService::new(&repository);
    // Calienta el hash de relleno, que se calcula una sola vez por proceso.
    let _ = servicio.autenticar("9999", "x");

    let medir = |cedula: &str| -> Duration {
        (0..3)
            .map(|_| {
                let inicio = Instant::now();
                let _ = servicio.autenticar(cedula, "incorrecta");
                inicio.elapsed()
            })
            .min()
            .unwrap()
    };
    let existente = medir("1001");
    let inexistente = medir("9999");
    assert!(
        inexistente * 4 >= existente,
        "cédula inexistente {inexistente:?} contra existente {existente:?}"
    );
}

#[test]
fn usuario_inactivo_es_rechazado() {
    let connection = base();
    guardar(&connection, false, generar_hash("password1").unwrap());
    let repository = SqliteUsuarioRepository::new(&connection);
    assert!(matches!(
        AutenticacionService::new(&repository).autenticar("1001", "password1"),
        Err(AutenticacionError::UsuarioInactivo)
    ));
}

#[test]
fn hash_corrupto_es_error_tecnico_sin_panico() {
    let connection = base();
    guardar(&connection, true, "corrupto".to_string());
    let repository = SqliteUsuarioRepository::new(&connection);
    assert!(matches!(
        AutenticacionService::new(&repository).autenticar("1001", "password1"),
        Err(AutenticacionError::HashInvalido)
    ));
}

#[test]
fn la_contrasena_local_no_vence_aunque_su_marca_sea_vieja() {
    // Lattis en línea la aceptaba sólo 24 h desde el último login contra
    // Supabase; sin nube es la única contraseña y no puede vencer.
    let connection = base();
    guardar_con_cache(
        &connection,
        true,
        generar_hash("password1").unwrap(),
        Some(serializar_utc(Utc::now() - chrono::Duration::days(3650))),
        false,
    );
    let repository = SqliteUsuarioRepository::new(&connection);
    assert!(
        AutenticacionService::new(&repository)
            .autenticar("1001", "password1")
            .is_ok()
    );
}

// Hallazgo de auditoría 2026-09-24 (MV-01/DF-03): un login LOCAL (sin
// pasar por Supabase Auth) con una contraseña TEMPORAL todavía cacheada
// debía seguir exigiendo el cambio de contraseña, no dejarlo pasar como si
// la contraseña ya fuera definitiva -- `autenticar` (que descarta el
// estado) sigue aceptando la contraseña igual, `autenticar_con_estado` es
// el que expone si debe forzarse el cambio.

#[test]
fn hash_cacheado_temporal_exige_cambio_de_password() {
    let connection = base();
    guardar_con_cache(
        &connection,
        true,
        generar_hash("temporal1").unwrap(),
        Some(serializar_utc(Utc::now() - chrono::Duration::hours(1))),
        true,
    );
    let repository = SqliteUsuarioRepository::new(&connection);
    let (sesion, debe_cambiar_password) = AutenticacionService::new(&repository)
        .autenticar_con_estado("1001", "temporal1")
        .unwrap();
    assert_eq!(sesion.cedula, "1001");
    assert!(
        debe_cambiar_password,
        "una contraseña temporal cacheada debe seguir exigiendo el cambio en un login local"
    );
}

#[test]
fn hash_cacheado_no_temporal_no_exige_cambio_de_password() {
    let connection = base();
    guardar_con_cache(
        &connection,
        true,
        generar_hash("password1").unwrap(),
        Some(serializar_utc(Utc::now() - chrono::Duration::hours(1))),
        false,
    );
    let repository = SqliteUsuarioRepository::new(&connection);
    let (_, debe_cambiar_password) = AutenticacionService::new(&repository)
        .autenticar_con_estado("1001", "password1")
        .unwrap();
    assert!(!debe_cambiar_password);
}
