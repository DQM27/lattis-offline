//! Personal KOF: quienes pueden llevarse un gafete KOF. Catálogo simple,
//! con el molde de `catalogos.rs` (empresas): lectura sin actor; alta y
//! edición sólo para quien tiene `Operacion::GestionarPersonalKof`. El
//! nombre "encargado de ruta" es heredado de cuando había control de rutas.

use rusqlite::{Transaction, TransactionBehavior};

use crate::database::error::DatabaseError;
use crate::database::repositories::encargado_ruta_repository::{
    EncargadoRutaRepository, SqliteEncargadoRutaRepository,
};
use crate::domain::autorizacion::Operacion;
use crate::models::encargado_ruta::EncargadoRuta;
use crate::services::autenticacion_service::UsuarioSesion;
use crate::services::encargado_ruta_service::EncargadoRutaService;
use crate::services::error::EncargadoRutaServiceError;

use super::{AppCore, verificar_actor_activo};

impl AppCore {
    /// Para la grilla de administración -- trae activos e inactivos.
    /// `listar_encargados_ruta_seleccionables` es la contraparte para un
    /// selector de wizard -- la decisión vive en `EncargadoRutaService`.
    pub fn listar_encargados_ruta(&self) -> Result<Vec<EncargadoRuta>, DatabaseError> {
        let repositorio = SqliteEncargadoRutaRepository::new(&self.connection);
        EncargadoRutaService::new(&repositorio).listar()
    }

    pub fn listar_encargados_ruta_seleccionables(
        &self,
    ) -> Result<Vec<EncargadoRuta>, DatabaseError> {
        let repositorio = SqliteEncargadoRutaRepository::new(&self.connection);
        EncargadoRutaService::new(&repositorio).listar_seleccionables()
    }

    /// Sin `actor`, mismo criterio que `listar_encargados_ruta` -- lectura,
    /// no autoriza nada. Buscador de la grilla de administración (nombre o
    /// código de empleado). `buscar_encargados_ruta_seleccionables` es la
    /// contraparte para el selector del checklist mobile/gafete
    /// provisional, ver el doc-comment del trait.
    pub fn buscar_encargados_ruta(&self, texto: &str) -> Result<Vec<EncargadoRuta>, DatabaseError> {
        let repositorio = SqliteEncargadoRutaRepository::new(&self.connection);
        EncargadoRutaService::new(&repositorio).buscar(texto)
    }

    pub fn buscar_encargados_ruta_seleccionables(
        &self,
        texto: &str,
    ) -> Result<Vec<EncargadoRuta>, DatabaseError> {
        let repositorio = SqliteEncargadoRutaRepository::new(&self.connection);
        EncargadoRutaService::new(&repositorio).buscar_seleccionables(texto)
    }

    pub fn crear_encargado_ruta(
        &self,
        actor: &UsuarioSesion,
        encargado: &EncargadoRuta,
    ) -> Result<i64, EncargadoRutaServiceError> {
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)
                .map_err(DatabaseError::from)?;
        verificar_actor_activo(&transaction, actor)
            .map_err(EncargadoRutaServiceError::Database)?
            .filter(|actual| actual.rol.puede(Operacion::GestionarPersonalKof))
            .ok_or(EncargadoRutaServiceError::OperacionNoAutorizada)?;
        let encargado = con_nombre_en_mayusculas(encargado);
        let id = SqliteEncargadoRutaRepository::new(&transaction).crear(&encargado)?;
        transaction
            .commit()
            .map_err(DatabaseError::from)
            .map_err(EncargadoRutaServiceError::Database)?;
        Ok(id)
    }

    pub fn actualizar_encargado_ruta(
        &self,
        actor: &UsuarioSesion,
        encargado: &EncargadoRuta,
    ) -> Result<(), EncargadoRutaServiceError> {
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)
                .map_err(DatabaseError::from)?;
        verificar_actor_activo(&transaction, actor)
            .map_err(EncargadoRutaServiceError::Database)?
            .filter(|actual| actual.rol.puede(Operacion::GestionarPersonalKof))
            .ok_or(EncargadoRutaServiceError::OperacionNoAutorizada)?;
        let encargado = con_nombre_en_mayusculas(encargado);
        SqliteEncargadoRutaRepository::new(&transaction).actualizar(&encargado)?;
        transaction
            .commit()
            .map_err(DatabaseError::from)
            .map_err(EncargadoRutaServiceError::Database)
    }
}

/// Como todo nombre de persona o empresa: el del encargado en mayúscula.
fn con_nombre_en_mayusculas(encargado: &EncargadoRuta) -> EncargadoRuta {
    EncargadoRuta {
        nombre: control_acceso_reglas::nombre::nombre_en_mayusculas(&encargado.nombre),
        ..encargado.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::initialize_database;
    use crate::services::autenticacion_service::UsuarioSesion;
    use crate::tiempo::RelojFijo;
    use chrono::{TimeZone, Utc};
    use std::sync::Arc;

    fn nucleo_con_usuario() -> (AppCore, UsuarioSesion) {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
            .execute(
                "INSERT INTO usuarios (id, cedula, nombre, password_hash, rol, activo)
                 VALUES (1, '1001', 'Operador', 'hash', 'OPERADOR', 1)",
                [],
            )
            .unwrap();
        let reloj = Arc::new(RelojFijo::new(
            Utc.with_ymd_and_hms(2026, 9, 15, 12, 0, 0).unwrap(),
        ));
        let core = AppCore::con_reloj(connection, reloj);
        let sesion = UsuarioSesion {
            id: 1,
            cedula: "1001".to_string(),
            nombre: "Operador".to_string(),
            rol: crate::models::usuario::RolUsuario::Operador,
        };
        (core, sesion)
    }

    /// Personal KOF lo administran Administrador o Root.
    fn nucleo_con_administrador() -> (AppCore, UsuarioSesion) {
        let (core, mut sesion) = nucleo_con_usuario();
        core.connection
            .execute("UPDATE usuarios SET rol = 'ADMINISTRADOR' WHERE id = 1", [])
            .unwrap();
        sesion.rol = crate::models::usuario::RolUsuario::Administrador;
        (core, sesion)
    }

    fn encargado_michael() -> EncargadoRuta {
        EncargadoRuta {
            id: 0,
            codigo_empleado: "5040017".to_string(),
            nombre: "Michael Araya Retana".to_string(),
            cedula: None,
            activo: true,
        }
    }

    #[test]
    fn un_operador_no_administra_personal_kof() {
        let (core, actor) = nucleo_con_usuario();

        assert!(matches!(
            core.crear_encargado_ruta(&actor, &encargado_michael()),
            Err(EncargadoRutaServiceError::OperacionNoAutorizada)
        ));
        let (core, admin) = nucleo_con_administrador();
        let id = core
            .crear_encargado_ruta(&admin, &encargado_michael())
            .unwrap();
        let mut editado = encargado_michael();
        editado.id = id;
        editado.activo = false;
        core.connection
            .execute("UPDATE usuarios SET rol = 'OPERADOR' WHERE id = 1", [])
            .unwrap();
        assert!(matches!(
            core.actualizar_encargado_ruta(&admin, &editado),
            Err(EncargadoRutaServiceError::OperacionNoAutorizada)
        ));
    }

    #[test]
    fn crear_y_listar_encargado_ruta_redondea_el_viaje() {
        let (core, actor) = nucleo_con_administrador();

        core.crear_encargado_ruta(
            &actor,
            &EncargadoRuta {
                id: 0,
                codigo_empleado: "5040017".to_string(),
                nombre: "Michael Araya Retana".to_string(),
                cedula: None,
                activo: true,
            },
        )
        .unwrap();

        let encargados = core.listar_encargados_ruta().unwrap();
        assert_eq!(encargados.len(), 1);
        assert_eq!(encargados[0].codigo_empleado, "5040017");
    }

    #[test]
    fn buscar_encargados_ruta_encuentra_por_nombre_o_codigo() {
        let (core, actor) = nucleo_con_administrador();
        core.crear_encargado_ruta(
            &actor,
            &EncargadoRuta {
                id: 0,
                codigo_empleado: "5040017".to_string(),
                nombre: "Michael Araya Retana".to_string(),
                cedula: None,
                activo: true,
            },
        )
        .unwrap();

        assert_eq!(core.buscar_encargados_ruta("araya").unwrap().len(), 1);
        assert_eq!(core.buscar_encargados_ruta("5040").unwrap().len(), 1);
        assert!(core.buscar_encargados_ruta("nadie").unwrap().is_empty());
    }
}
