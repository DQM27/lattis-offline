//! Administración de usuarios desde la app (`UsuarioService::crear_usuario`,
//! `editar_usuario`, `restablecer_password`): claves temporales y quién
//! puede administrar a quién.

use rusqlite::Connection;

use control_acceso::database::repositories::usuario_repository::SqliteUsuarioRepository;
use control_acceso::database::schema::initialize_database;
use control_acceso::models::usuario::{RolUsuario, Usuario};
use control_acceso::services::autenticacion_service::AutenticacionService;
use control_acceso::services::error::UsuarioServiceError;
use control_acceso::services::password::verificar_password;
use control_acceso::services::usuario_service::{
    CambiosUsuario, CrearRootInicialInput, NuevoUsuario, UsuarioService,
};

fn base() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    initialize_database(&connection).unwrap();
    connection
}

fn nuevo(cedula: &str, rol: RolUsuario) -> NuevoUsuario {
    NuevoUsuario {
        cedula: cedula.to_string(),
        nombre: format!("persona {cedula}"),
        rol,
    }
}

fn cambios(usuario: &Usuario, rol: RolUsuario, activo: bool) -> CambiosUsuario {
    CambiosUsuario {
        cedula: usuario.cedula.clone(),
        nombre: usuario.nombre.clone(),
        rol,
        activo,
    }
}

/// Base con un Root, un Administrador y un Operador; devuelve los tres.
fn con_tres_roles(connection: &Connection) -> (Usuario, Usuario, Usuario) {
    let repository = SqliteUsuarioRepository::new(connection);
    let servicio = UsuarioService::new(&repository);
    let root_id = servicio
        .crear_root_inicial(CrearRootInicialInput {
            cedula: "100".into(),
            nombre: "Root".into(),
            password: "password1".into(),
        })
        .unwrap();
    let root = servicio.buscar_por_id(root_id).unwrap();
    let (admin_id, _) = servicio
        .crear_usuario(&root, nuevo("200", RolUsuario::Administrador))
        .unwrap();
    let (operador_id, _) = servicio
        .crear_usuario(&root, nuevo("300", RolUsuario::Operador))
        .unwrap();
    (
        root,
        servicio.buscar_por_id(admin_id).unwrap(),
        servicio.buscar_por_id(operador_id).unwrap(),
    )
}

#[test]
fn el_usuario_nuevo_entra_con_su_clave_temporal_y_debe_cambiarla() {
    let connection = base();
    let (root, _, _) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);

    let (id, clave) = servicio
        .crear_usuario(&root, nuevo(" 400 ", RolUsuario::Operador))
        .unwrap();

    let usuario = servicio.buscar_por_id(id).unwrap();
    assert_eq!(usuario.cedula, "400");
    assert_eq!(usuario.nombre, "PERSONA 400");
    assert!(usuario.password_temporal_cacheada);
    assert!(verificar_password(&clave, &usuario.password_hash).unwrap());
    let (_, debe_cambiar) = AutenticacionService::new(&repository)
        .autenticar_con_estado("400", &clave)
        .unwrap();
    assert!(debe_cambiar);

    servicio
        .cambiar_password(id, &clave, "nueva-clave-1")
        .unwrap();
    let (_, debe_cambiar) = AutenticacionService::new(&repository)
        .autenticar_con_estado("400", "nueva-clave-1")
        .unwrap();
    assert!(!debe_cambiar);
}

#[test]
fn restablecer_da_otra_clave_temporal_y_la_anterior_deja_de_servir() {
    let connection = base();
    let (root, _, operador) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);
    let anterior = servicio.buscar_por_id(operador.id).unwrap().password_hash;

    let clave = servicio.restablecer_password(&root, operador.id).unwrap();

    let usuario = servicio.buscar_por_id(operador.id).unwrap();
    assert_ne!(usuario.password_hash, anterior);
    assert!(usuario.password_temporal_cacheada);
    assert!(verificar_password(&clave, &usuario.password_hash).unwrap());
}

#[test]
fn el_administrador_solo_administra_operadores() {
    let connection = base();
    let (root, admin, operador) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);

    assert!(
        servicio
            .crear_usuario(&admin, nuevo("401", RolUsuario::Operador))
            .is_ok()
    );
    assert!(servicio.restablecer_password(&admin, operador.id).is_ok());
    assert!(
        servicio
            .editar_usuario(
                &admin,
                operador.id,
                cambios(&operador, RolUsuario::Operador, false)
            )
            .is_ok()
    );

    for resultado in [
        servicio
            .crear_usuario(&admin, nuevo("402", RolUsuario::Administrador))
            .map(|_| ()),
        servicio.restablecer_password(&admin, root.id).map(|_| ()),
        servicio.editar_usuario(
            &admin,
            operador.id,
            cambios(&operador, RolUsuario::Administrador, true),
        ),
    ] {
        assert!(matches!(
            resultado,
            Err(UsuarioServiceError::OperacionNoAutorizada)
        ));
    }
}

#[test]
fn el_operador_no_administra_a_nadie() {
    let connection = base();
    let (_, _, operador) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);

    assert!(matches!(
        servicio.crear_usuario(&operador, nuevo("403", RolUsuario::Operador)),
        Err(UsuarioServiceError::OperacionNoAutorizada)
    ));
    assert!(matches!(
        servicio.listar_para(&operador),
        Err(UsuarioServiceError::OperacionNoAutorizada)
    ));
}

#[test]
fn nadie_se_edita_a_si_mismo_ni_se_restablece_su_clave() {
    let connection = base();
    let (root, _, _) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);

    assert!(matches!(
        servicio.editar_usuario(&root, root.id, cambios(&root, RolUsuario::Root, false)),
        Err(UsuarioServiceError::OperacionNoAutorizada)
    ));
    assert!(matches!(
        servicio.restablecer_password(&root, root.id),
        Err(UsuarioServiceError::OperacionNoAutorizada)
    ));
}

#[test]
fn siempre_queda_un_root_activo() {
    let connection = base();
    let (root, _, _) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);
    let (otro_id, _) = servicio
        .crear_usuario(&root, nuevo("500", RolUsuario::Root))
        .unwrap();
    let otro = servicio.buscar_por_id(otro_id).unwrap();

    // El otro Root desactiva al primero: queda uno activo, se permite.
    servicio
        .editar_usuario(&otro, root.id, cambios(&root, RolUsuario::Root, false))
        .unwrap();
    // Ya no puede quitarse el último (lo intenta el primero, aunque esté
    // inactivo no puede: un actor inactivo no administra).
    let primero = servicio.buscar_por_id(root.id).unwrap();
    assert!(matches!(
        servicio.editar_usuario(&primero, otro.id, cambios(&otro, RolUsuario::Root, false)),
        Err(UsuarioServiceError::OperacionNoAutorizada)
    ));
}

#[test]
fn la_cedula_repetida_se_rechaza() {
    let connection = base();
    let (root, _, _) = con_tres_roles(&connection);
    let repository = SqliteUsuarioRepository::new(&connection);
    let servicio = UsuarioService::new(&repository);

    assert!(matches!(
        servicio.crear_usuario(&root, nuevo("300", RolUsuario::Operador)),
        Err(UsuarioServiceError::CedulaDuplicada)
    ));
}
