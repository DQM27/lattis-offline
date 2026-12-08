//! Respaldos desde la app (ver `crate::respaldos`). Respaldar a mano, ajustar
//! la retención y autorizar una restauración son de Root; el respaldo diario
//! y el de antes de actualizar no piden sesión.

use std::path::Path;

use crate::domain::autorizacion::Operacion;
use crate::respaldos::{
    self, ClaveRecuperacion, MotivoRespaldo, RespaldoEnCarpeta, RespaldoError, Retencion,
};
use crate::services::autenticacion_service::UsuarioSesion;

use super::{AppCore, verificar_actor_activo};

impl AppCore {
    /// Falla si `actor` no es un Root activo.
    pub fn autorizar_respaldos(&self, actor: &UsuarioSesion) -> Result<(), RespaldoError> {
        self.root_activo(actor).map(|_| ())
    }

    fn root_activo(&self, actor: &UsuarioSesion) -> Result<String, RespaldoError> {
        verificar_actor_activo(&self.connection, actor)?
            .filter(|actual| actual.rol.puede(Operacion::GestionarRespaldos))
            .map(|usuario| usuario.nombre)
            .ok_or(RespaldoError::OperacionNoAutorizada)
    }

    pub fn retencion_respaldos(&self) -> Result<Retencion, RespaldoError> {
        Ok(respaldos::retencion(&self.connection)?)
    }

    pub fn establecer_retencion_respaldos(
        &self,
        actor: &UsuarioSesion,
        retencion: Retencion,
    ) -> Result<(), RespaldoError> {
        let nombre = self.root_activo(actor)?;
        respaldos::establecer_retencion(
            &self.connection,
            retencion,
            self.reloj.ahora_utc(),
            &nombre,
        )
    }

    /// Respaldo a mano (Root).
    pub fn respaldar_ahora(
        &self,
        actor: &UsuarioSesion,
        carpeta: &Path,
        clave: &ClaveRecuperacion,
        version_app: &str,
    ) -> Result<RespaldoEnCarpeta, RespaldoError> {
        self.root_activo(actor)?;
        self.respaldar(carpeta, clave, MotivoRespaldo::Manual, version_app)
    }

    /// Respaldo sin sesión (el de antes de actualizar o restaurar) y la
    /// retención de una vez.
    pub fn respaldar(
        &self,
        carpeta: &Path,
        clave: &ClaveRecuperacion,
        motivo: MotivoRespaldo,
        version_app: &str,
    ) -> Result<RespaldoEnCarpeta, RespaldoError> {
        let nuevo = respaldos::crear(
            &self.connection,
            carpeta,
            clave,
            motivo,
            self.reloj.ahora_utc(),
            version_app,
        )?;
        let retencion = respaldos::retencion(&self.connection)?;
        respaldos::aplicar_retencion(carpeta, retencion)?;
        Ok(nuevo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::connection::open_database_cifrada;
    use crate::models::usuario::RolUsuario;

    #[test]
    fn solo_root_respalda_a_mano_y_ajusta_la_retencion() {
        let carpeta = tempfile::tempdir().unwrap();
        let connection = open_database_cifrada(carpeta.path().join("base.db"), &[3; 32]).unwrap();
        connection
            .execute_batch(
                "INSERT INTO usuarios(id,cedula,nombre,password_hash,rol,activo) VALUES
                    (1,'R1','ROOT','hash','ROOT',1),
                    (2,'A1','ADMIN','hash','ADMINISTRADOR',1);",
            )
            .unwrap();
        let core = AppCore::new(connection);
        let root = UsuarioSesion {
            id: 1,
            cedula: "R1".into(),
            nombre: "ROOT".into(),
            rol: RolUsuario::Root,
        };
        let admin = UsuarioSesion {
            id: 2,
            cedula: "A1".into(),
            nombre: "ADMIN".into(),
            rol: RolUsuario::Administrador,
        };
        let destino = carpeta.path().join("respaldos");
        let clave = ClaveRecuperacion::generar();

        assert!(matches!(
            core.respaldar_ahora(&admin, &destino, &clave, "1.0.0"),
            Err(RespaldoError::OperacionNoAutorizada)
        ));
        let nuevo = core
            .respaldar_ahora(&root, &destino, &clave, "1.0.0")
            .unwrap();
        assert_eq!(nuevo.motivo, MotivoRespaldo::Manual);
        assert_eq!(respaldos::listar(&destino).unwrap().len(), 1);

        let retencion = Retencion {
            diarios: 3,
            semanales: 0,
            mensuales: 1,
        };
        assert!(matches!(
            core.establecer_retencion_respaldos(&admin, retencion),
            Err(RespaldoError::OperacionNoAutorizada)
        ));
        core.establecer_retencion_respaldos(&root, retencion)
            .unwrap();
        assert_eq!(core.retencion_respaldos().unwrap(), retencion);
        assert!(core.autorizar_respaldos(&root).is_ok());
        assert!(core.autorizar_respaldos(&admin).is_err());
    }
}
