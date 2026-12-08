//! Primera carga desde la versión en línea (ver `importacion::nube`). Sólo
//! Root, y sólo sobre una base sin datos operativos.

use std::path::Path;

use crate::domain::autorizacion::Operacion;
use crate::importacion::nube::{self, ImportacionError, ResumenImportacion};
use crate::services::autenticacion_service::UsuarioSesion;

use super::{AppCore, verificar_actor_activo};

impl AppCore {
    /// ¿Se puede importar? (la base no tiene datos operativos).
    pub fn base_lista_para_importar(&self) -> Result<bool, ImportacionError> {
        nube::base_lista_para_importar(&self.connection)
    }

    pub fn importar_desde_nube(
        &self,
        actor: &UsuarioSesion,
        carpeta: &Path,
    ) -> Result<ResumenImportacion, ImportacionError> {
        verificar_actor_activo(&self.connection, actor)?
            .filter(|actual| actual.rol.puede(Operacion::ImportarDatos))
            .ok_or(ImportacionError::OperacionNoAutorizada)?;
        nube::importar(&self.connection, carpeta, self.reloj.ahora_utc())
    }
}
