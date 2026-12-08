use crate::models::usuario::RolUsuario;

/// Lo que no cualquier sesión puede hacer. Lattis Offline administra todo
/// desde la propia app, así que el rol de cada usuario decide:
///
/// - **Operador:** el trabajo diario del puesto de control (ingresos, salidas,
///   gafetes, alta y edición de contratistas sin tocar su cédula ni su acceso).
/// - **Administrador:** además, lo de esta lista, y administra a los
///   Operadores (ver [`RolUsuario::puede_gestionar`]).
/// - **Root:** todo, incluidos los Administradores y otros Root, y encender
///   o apagar funciones ([`Operacion::GestionarFunciones`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operacion {
    EditarCedulaContratista,
    /// Dar o quitar el acceso a un contratista.
    ActivarDesactivarContratista,
    /// Activar o desactivar una empresa contratista o proveedora.
    ActivarDesactivarEmpresa,
    VerAuditoria,
    /// Alta, edición y baja del Personal KOF.
    GestionarPersonalKof,
    /// Cargar o reemplazar el carné PRAIND de un contratista.
    CargarCarnePraind,
    /// Entrar a la administración de usuarios. A quién puede administrar lo
    /// decide [`RolUsuario::puede_gestionar`].
    GestionarUsuarios,
    /// Encender o apagar funciones opcionales (tabla `funciones`). Sólo Root.
    GestionarFunciones,
    /// Primera carga de datos desde la versión en línea. Sólo Root.
    ImportarDatos,
    /// Respaldar a mano, copiar, restaurar y ajustar la retención. Sólo Root.
    GestionarRespaldos,
}

impl RolUsuario {
    pub fn puede(self, operacion: Operacion) -> bool {
        match operacion {
            Operacion::EditarCedulaContratista
            | Operacion::ActivarDesactivarContratista
            | Operacion::ActivarDesactivarEmpresa
            | Operacion::VerAuditoria
            | Operacion::GestionarPersonalKof
            | Operacion::CargarCarnePraind
            | Operacion::GestionarUsuarios => {
                matches!(self, Self::Root | Self::Administrador)
            }
            Operacion::GestionarFunciones
            | Operacion::ImportarDatos
            | Operacion::GestionarRespaldos => self == Self::Root,
        }
    }

    /// Si este rol puede crear, editar o dar una clave temporal a un usuario
    /// con el rol `objetivo` (también para asignarle ese rol). Root a
    /// cualquiera; Administrador sólo a Operadores; Operador a nadie.
    pub fn puede_gestionar(self, objetivo: Self) -> bool {
        match self {
            Self::Root => true,
            Self::Administrador => objetivo == Self::Operador,
            Self::Operador => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESTRINGIDAS: [Operacion; 7] = [
        Operacion::EditarCedulaContratista,
        Operacion::ActivarDesactivarContratista,
        Operacion::ActivarDesactivarEmpresa,
        Operacion::VerAuditoria,
        Operacion::GestionarPersonalKof,
        Operacion::CargarCarnePraind,
        Operacion::GestionarUsuarios,
    ];

    #[test]
    fn root_y_administrador_pueden_lo_restringido_y_el_operador_no() {
        for operacion in RESTRINGIDAS {
            assert!(RolUsuario::Root.puede(operacion), "{operacion:?}");
            assert!(RolUsuario::Administrador.puede(operacion), "{operacion:?}");
            assert!(!RolUsuario::Operador.puede(operacion), "{operacion:?}");
        }
    }

    #[test]
    fn solo_root_gestiona_funciones() {
        assert!(RolUsuario::Root.puede(Operacion::GestionarFunciones));
        assert!(!RolUsuario::Administrador.puede(Operacion::GestionarFunciones));
        assert!(!RolUsuario::Operador.puede(Operacion::GestionarFunciones));
    }

    #[test]
    fn root_gestiona_a_todos() {
        for objetivo in [
            RolUsuario::Root,
            RolUsuario::Administrador,
            RolUsuario::Operador,
        ] {
            assert!(RolUsuario::Root.puede_gestionar(objetivo));
        }
    }

    #[test]
    fn administrador_solo_gestiona_operadores() {
        assert!(RolUsuario::Administrador.puede_gestionar(RolUsuario::Operador));
        assert!(!RolUsuario::Administrador.puede_gestionar(RolUsuario::Administrador));
        assert!(!RolUsuario::Administrador.puede_gestionar(RolUsuario::Root));
    }

    #[test]
    fn operador_no_gestiona_a_nadie() {
        for objetivo in [
            RolUsuario::Root,
            RolUsuario::Administrador,
            RolUsuario::Operador,
        ] {
            assert!(!RolUsuario::Operador.puede_gestionar(objetivo));
        }
    }
}
