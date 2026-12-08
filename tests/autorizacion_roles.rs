use rusqlite::Connection;

use control_acceso::{
    application::AppCore,
    database::{
        queries::{auditoria::FiltroAuditoria, contratistas::FiltroContratistas},
        schema::initialize_database,
    },
    models::{tipo_ingreso::TipoIngreso, usuario::RolUsuario},
    services::{
        autenticacion_service::UsuarioSesion,
        contratista_service::DatosActualizacionContratista,
        error::{ContratistaServiceError, EmpresaServiceError},
    },
};

fn sesion(id: i64, rol: RolUsuario) -> UsuarioSesion {
    UsuarioSesion {
        id,
        cedula: format!("U{id}"),
        nombre: format!("Usuario {id}"),
        rol,
    }
}

fn base() -> AppCore {
    let connection = Connection::open_in_memory().unwrap();
    initialize_database(&connection).unwrap();
    connection
        .execute_batch(
            "INSERT INTO usuarios(id,cedula,nombre,password_hash,rol,activo) VALUES
                (1,'U1','Root','hash','ROOT',1),
                (2,'U2','Administrador','hash','ADMINISTRADOR',1),
                (3,'U3','Operador','hash','OPERADOR',1),
                (4,'U4','Inactivo','hash','ROOT',0);
             INSERT INTO empresas(id,nombre,activo) VALUES (1,'Empresa',1);
             INSERT INTO contratistas(
                id,cedula,nombre,empresa_id,tipo_ingreso,fecha_vencimiento_praind,
                es_personal_ruta,tiene_acceso
             ) VALUES (1,'100100100','Persona',1,'SWAT',NULL,0,1);",
        )
        .unwrap();
    AppCore::new(connection)
}

/// Lo restringido (activar empresas, ver auditoría, dar o quitar acceso,
/// editar la cédula) es de Administrador o Root; un Operador recibe
/// `OperacionNoAutorizada`.
#[test]
fn el_operador_no_puede_lo_restringido_y_el_administrador_si() {
    let core = base();
    let operador = sesion(3, RolUsuario::Operador);
    let administrador = sesion(2, RolUsuario::Administrador);

    assert!(matches!(
        core.desactivar_empresa(&operador, 1),
        Err(EmpresaServiceError::OperacionNoAutorizada)
    ));
    assert!(
        core.buscar_auditoria(&operador, &FiltroAuditoria::default())
            .is_err()
    );
    let sin_acceso = || DatosActualizacionContratista {
        tiene_acceso: false,
        ..datos_contratista("100100100", "Persona")
    };
    assert!(matches!(
        core.actualizar_contratista(&operador, 1, sin_acceso()),
        Err(ContratistaServiceError::OperacionNoAutorizada)
    ));
    assert!(matches!(
        core.actualizar_contratista(&operador, 1, datos_contratista("999999999", "Persona")),
        Err(ContratistaServiceError::OperacionNoAutorizada)
    ));
    // Lo de todos los días sí: corregir el nombre sin tocar cédula ni acceso.
    core.actualizar_contratista(
        &operador,
        1,
        datos_contratista("100100100", "Nombre corregido"),
    )
    .unwrap();

    core.desactivar_empresa(&administrador, 1).unwrap();
    core.buscar_auditoria(&administrador, &FiltroAuditoria::default())
        .unwrap();
    core.actualizar_contratista(&administrador, 1, sin_acceso())
        .unwrap();
}

fn datos_contratista(cedula: &str, nombre: &str) -> DatosActualizacionContratista {
    DatosActualizacionContratista {
        cedula: cedula.into(),
        nombre: nombre.into(),
        empresa_id: 1,
        tipo_ingreso: TipoIngreso::Swat,
        fecha_vencimiento_praind: None,
        es_personal_ruta: false,
        tiene_acceso: true,
    }
}

/// El rol se resuelve por `actor.id` contra la base, ignorando el `rol` que
/// declara la sesión: el Operador real (id 3) que dice ser Root no puede
/// cambiar la cédula.
#[test]
fn el_rol_real_se_resuelve_por_id_no_por_lo_que_declara_la_sesion() {
    let core = base();

    assert!(matches!(
        core.actualizar_contratista(
            &sesion(3, RolUsuario::Root),
            1,
            datos_contratista("999999999", "Persona"),
        ),
        Err(ContratistaServiceError::OperacionNoAutorizada)
    ));

    core.actualizar_contratista(
        &sesion(2, RolUsuario::Operador),
        1,
        datos_contratista("100200200", "Nombre corregido"),
    )
    .unwrap();

    let pagina = core
        .buscar_contratistas(&FiltroContratistas::default())
        .unwrap();
    assert_eq!(pagina.items[0].cedula, "100200200");
    assert_eq!(pagina.items[0].nombre, "NOMBRE CORREGIDO");
}

#[test]
fn una_sesion_inactiva_es_rechazada_aunque_su_snapshot_diga_root() {
    let core = base();
    assert!(matches!(
        core.crear_empresa(&sesion(4, RolUsuario::Root), "Otra"),
        Err(EmpresaServiceError::OperacionNoAutorizada)
    ));
}
