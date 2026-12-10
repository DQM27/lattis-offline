use crate::database::repositories::usuario_repository::UsuarioRepository;
use crate::models::usuario::RolUsuario;

use super::error::AutenticacionError;
use super::password::{SIN_PASSWORD_LOCAL, igualar_tiempo_de_rechazo, verificar_password};

/// Identidad autenticada que puede cruzar hacia aplicación/presentación sin exponer el hash.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct UsuarioSesion {
    pub id: i64,
    pub cedula: String,
    pub nombre: String,
    pub rol: RolUsuario,
}

/// Resultado de resolver la cédula (existe, está activo) sin haber verificado todavía la
/// contraseña — permite separar la parte que toca `SQLite` (rápida) de la verificación de
/// Argon2 (lenta), para que esta última pueda correr fuera del hilo de eventos.
#[derive(Clone, PartialEq, Eq)]
pub struct CandidatoAutenticacion {
    pub sesion: UsuarioSesion,
    pub password_hash: String,
    /// Ver `Usuario::password_temporal_cacheada` -- `true` significa que,
    /// si `password` verifica contra `password_hash`, el login todavía
    /// debe exigir un cambio de contraseña antes de dejar operar (mismo
    /// significado que `debe_cambiar_password` en el login online). Quien
    /// llama debe leer este campo ANTES de pasar `self` a
    /// `verificar_candidato`, que lo consume.
    pub debe_cambiar_password: bool,
}

impl std::fmt::Debug for CandidatoAutenticacion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CandidatoAutenticacion")
            .field("sesion", &self.sesion)
            .field("password_hash", &"«redactado»")
            .field("debe_cambiar_password", &self.debe_cambiar_password)
            .finish()
    }
}

pub struct AutenticacionService<'a, R>
where
    R: UsuarioRepository + ?Sized,
{
    usuarios: &'a R,
}

impl<'a, R> AutenticacionService<'a, R>
where
    R: UsuarioRepository + ?Sized,
{
    pub fn new(usuarios: &'a R) -> Self {
        Self { usuarios }
    }

    pub fn autenticar(
        &self,
        cedula: &str,
        password: &str,
    ) -> Result<UsuarioSesion, AutenticacionError> {
        let (sesion, _debe_cambiar_password) = self.autenticar_con_estado(cedula, password)?;
        Ok(sesion)
    }

    /// Igual que [`Self::autenticar`], pero además devuelve si el hash que
    /// acaba de verificar era una contraseña TEMPORAL todavía cacheada
    /// (`Usuario::password_temporal_cacheada`) -- necesario para que un
    /// login siga exigiendo el cambio
    /// de contraseña en vez de devolver siempre `false` como si la
    /// contraseña verificada ya fuera definitiva. Ver
    /// `CandidatoAutenticacion::debe_cambiar_password` y el hallazgo de
    /// auditoría 2026-09-24 (MV-01/DF-03).
    pub fn autenticar_con_estado(
        &self,
        cedula: &str,
        password: &str,
    ) -> Result<(UsuarioSesion, bool), AutenticacionError> {
        let candidato = match self.buscar_candidato(cedula) {
            Ok(candidato) => candidato,
            Err(AutenticacionError::CredencialesInvalidas) => {
                igualar_tiempo_de_rechazo(password);
                return Err(AutenticacionError::CredencialesInvalidas);
            }
            Err(error) => return Err(error),
        };
        let debe_cambiar_password = candidato.debe_cambiar_password;
        let sesion = verificar_candidato(candidato, password)?;
        Ok((sesion, debe_cambiar_password))
    }

    /// Resuelve la cédula y confirma que el usuario está activo, sin verificar todavía la
    /// contraseña. El llamador decide dónde y cuándo correr `verificar_password` sobre el
    /// hash devuelto (por ejemplo, en un hilo aparte).
    ///
    /// La contraseña local es la única y nunca vence.
    pub fn buscar_candidato(
        &self,
        cedula: &str,
    ) -> Result<CandidatoAutenticacion, AutenticacionError> {
        let usuario = self
            .usuarios
            .buscar_por_cedula(cedula.trim())?
            .ok_or(AutenticacionError::CredencialesInvalidas)?;

        if !usuario.activo {
            return Err(AutenticacionError::UsuarioInactivo);
        }

        // Se resuelve ANTES de pedirle la contraseña a quien intenta entrar
        // -- el punto es mandarlo al alta de contraseña apenas escribe la
        // cédula, no después de que también tipeó una contraseña que nunca
        // se iba a poder verificar contra nada.
        if usuario.password_hash == SIN_PASSWORD_LOCAL {
            return Err(AutenticacionError::SinPasswordLocal);
        }

        Ok(CandidatoAutenticacion {
            sesion: UsuarioSesion {
                id: usuario.id,
                cedula: usuario.cedula,
                nombre: usuario.nombre,
                rol: usuario.rol,
            },
            password_hash: usuario.password_hash,
            debe_cambiar_password: usuario.password_temporal_cacheada,
        })
    }
}

/// Verifica `password` contra un candidato ya resuelto por `buscar_candidato`.
/// Función libre (no depende de `&self`/repositorio) a propósito: la usa tanto
/// `autenticar` como el hilo aparte del escritorio que corre Argon2 sin
/// bloquear la interfaz.
pub fn verificar_candidato(
    candidato: CandidatoAutenticacion,
    password: &str,
) -> Result<UsuarioSesion, AutenticacionError> {
    match verificar_password(password, &candidato.password_hash) {
        Ok(true) => Ok(candidato.sesion),
        Ok(false) => Err(AutenticacionError::CredencialesInvalidas),
        Err(_) => Err(AutenticacionError::HashInvalido),
    }
}
