use crate::database::error::DatabaseError;
use crate::database::repositories::usuario_repository::UsuarioRepository;
use crate::domain::autorizacion::Operacion;
use crate::models::usuario::{RolUsuario, Usuario};

use super::error::UsuarioServiceError;
use super::password::{
    generar_clave_temporal, generar_hash, validar_formato_hash, verificar_password,
};

const LONGITUD_MINIMA_PASSWORD: usize = 8;

pub struct CrearRootInicialInput {
    pub cedula: String,
    pub nombre: String,
    pub password: String,
}

/// Alta de un usuario. La contraseña no se elige: se genera una clave
/// temporal que la persona cambia al entrar.
pub struct NuevoUsuario {
    pub cedula: String,
    pub nombre: String,
    pub rol: RolUsuario,
}

/// Lo que se puede cambiar de un usuario existente.
pub struct CambiosUsuario {
    pub cedula: String,
    pub nombre: String,
    pub rol: RolUsuario,
    pub activo: bool,
}

pub struct UsuarioService<'a, R>
where
    R: UsuarioRepository + ?Sized,
{
    usuarios: &'a R,
}

impl<'a, R> UsuarioService<'a, R>
where
    R: UsuarioRepository + ?Sized,
{
    pub fn new(usuarios: &'a R) -> Self {
        Self { usuarios }
    }

    pub fn buscar_por_id(&self, id: i64) -> Result<Usuario, UsuarioServiceError> {
        self.usuarios
            .buscar_por_id(id)?
            .ok_or(UsuarioServiceError::UsuarioNoEncontrado)
    }

    pub fn buscar_por_cedula(&self, cedula: &str) -> Result<Usuario, UsuarioServiceError> {
        self.usuarios
            .buscar_por_cedula(cedula.trim())?
            .ok_or(UsuarioServiceError::UsuarioNoEncontrado)
    }

    pub fn listar(&self) -> Result<Vec<Usuario>, UsuarioServiceError> {
        Ok(self.usuarios.listar()?)
    }

    /// Cambio de la propia contraseña: confirma la actual y deja la nueva
    /// como definitiva (si la actual era temporal, deja de serlo).
    pub fn cambiar_password(
        &self,
        id: i64,
        actual: &str,
        nueva: &str,
    ) -> Result<(), UsuarioServiceError> {
        validar_password(nueva)?;
        let usuario = self.buscar_por_id(id)?;
        if !usuario.activo {
            return Err(UsuarioServiceError::UsuarioInactivo);
        }
        if !verificar_password(actual, &usuario.password_hash)? {
            return Err(UsuarioServiceError::PasswordActualIncorrecta);
        }
        self.usuarios
            .actualizar_password(id, &generar_hash(nueva)?)?;
        Ok(())
    }

    pub fn requiere_configuracion_inicial(&self) -> Result<bool, UsuarioServiceError> {
        Ok(self.usuarios.contar_usuarios()? == 0)
    }

    pub fn crear_root_inicial(
        &self,
        input: CrearRootInicialInput,
    ) -> Result<i64, UsuarioServiceError> {
        self.validar_datos_para_root_inicial(&input)?;
        let password_hash = generar_hash(&input.password)?;
        self.crear_root_inicial_con_hash(input, password_hash)
    }

    /// Parte barata de `crear_root_inicial` (sin Argon2). Deliberadamente **no** incluye
    /// la comprobación de "ya existe un ROOT": esa sigue siendo atómica con el insert en
    /// `crear_root_inicial_atomico` (ver `crear_root_inicial_con_hash`), porque repartirla
    /// aparte reabriría la ventana de carrera entre dos instancias que
    /// `crear_root_inicial_atomico` existe justamente para cerrar.
    pub fn validar_datos_para_root_inicial(
        &self,
        input: &CrearRootInicialInput,
    ) -> Result<(), UsuarioServiceError> {
        normalizar_requerido(&input.cedula, UsuarioServiceError::CedulaVacia)?;
        normalizar_requerido(&input.nombre, UsuarioServiceError::NombreVacio)?;
        validar_password(&input.password)?;
        Ok(())
    }

    /// Parte que sí escribe, recibiendo el hash ya calculado. El chequeo-e-inserción
    /// atómico de "sólo un ROOT inicial" ocurre aquí, no antes.
    pub fn crear_root_inicial_con_hash(
        &self,
        input: CrearRootInicialInput,
        password_hash: String,
    ) -> Result<i64, UsuarioServiceError> {
        validar_formato_hash(&password_hash)?;
        let cedula =
            normalizar_requerido(&input.cedula, UsuarioServiceError::CedulaVacia)?.to_string();
        // Como todo nombre de persona o empresa: en mayúscula.
        let nombre = control_acceso_reglas::nombre::nombre_en_mayusculas(normalizar_requerido(
            &input.nombre,
            UsuarioServiceError::NombreVacio,
        )?);
        let usuario = Usuario {
            id: 0,
            cedula,
            nombre,
            password_hash,
            rol: RolUsuario::Root,
            activo: true,
            password_hash_confirmado_en: None,
            password_temporal_cacheada: false,
        };
        self.usuarios
            .crear_root_inicial_atomico(&usuario)
            .map_err(mapear_escritura_usuario)
    }
}

impl<R> UsuarioService<'_, R>
where
    R: UsuarioRepository + ?Sized,
{
    /// Crea el usuario con una clave temporal y la devuelve junto con su id:
    /// es la única vez que se puede ver.
    pub fn crear_usuario(
        &self,
        actor: &Usuario,
        datos: NuevoUsuario,
    ) -> Result<(i64, String), UsuarioServiceError> {
        autorizar(actor, datos.rol)?;
        let cedula = normalizar_cedula(&datos.cedula)?;
        let nombre = normalizar_nombre(&datos.nombre)?;
        let clave = generar_clave_temporal();
        let usuario = Usuario {
            id: 0,
            cedula,
            nombre,
            password_hash: generar_hash(&clave)?,
            rol: datos.rol,
            activo: true,
            password_hash_confirmado_en: None,
            password_temporal_cacheada: true,
        };
        let id = self
            .usuarios
            .crear(&usuario)
            .map_err(mapear_duplicado_usuario)?;
        Ok((id, clave))
    }

    /// Cambia cédula, nombre, rol o estado. Nadie se edita a sí mismo por acá
    /// (así nadie se quita el rol o se desactiva por error), y siempre queda
    /// al menos un Root activo.
    pub fn editar_usuario(
        &self,
        actor: &Usuario,
        id: i64,
        cambios: CambiosUsuario,
    ) -> Result<(), UsuarioServiceError> {
        let actual = self.objetivo_gestionable(actor, id)?;
        autorizar(actor, cambios.rol)?;
        let usuario = Usuario {
            cedula: normalizar_cedula(&cambios.cedula)?,
            nombre: normalizar_nombre(&cambios.nombre)?,
            rol: cambios.rol,
            activo: cambios.activo,
            ..actual
        };
        self.usuarios
            .actualizar_protegiendo_ultimo_root(&usuario)
            .map_err(mapear_escritura_usuario)
    }

    /// Le da al usuario una clave temporal nueva y la devuelve (única vez que
    /// se ve). Su contraseña anterior deja de servir.
    pub fn restablecer_password(
        &self,
        actor: &Usuario,
        id: i64,
    ) -> Result<String, UsuarioServiceError> {
        self.objetivo_gestionable(actor, id)?;
        let clave = generar_clave_temporal();
        self.usuarios
            .fijar_password_temporal(id, &generar_hash(&clave)?)
            .map_err(mapear_escritura_usuario)?;
        Ok(clave)
    }

    /// Los usuarios que `actor` puede ver en la administración: todos para
    /// Root y Administrador (el Administrador sólo edita Operadores).
    pub fn listar_para(&self, actor: &Usuario) -> Result<Vec<Usuario>, UsuarioServiceError> {
        if !actor.rol.puede(Operacion::GestionarUsuarios) {
            return Err(UsuarioServiceError::OperacionNoAutorizada);
        }
        self.listar()
    }

    fn objetivo_gestionable(
        &self,
        actor: &Usuario,
        id: i64,
    ) -> Result<Usuario, UsuarioServiceError> {
        if actor.id == id {
            return Err(UsuarioServiceError::OperacionNoAutorizada);
        }
        let objetivo = self.buscar_por_id(id)?;
        autorizar(actor, objetivo.rol)?;
        Ok(objetivo)
    }
}

/// `actor` puede administrar usuarios y, en particular, a uno con `rol`.
fn autorizar(actor: &Usuario, rol: RolUsuario) -> Result<(), UsuarioServiceError> {
    if actor.activo
        && actor.rol.puede(Operacion::GestionarUsuarios)
        && actor.rol.puede_gestionar(rol)
    {
        Ok(())
    } else {
        Err(UsuarioServiceError::OperacionNoAutorizada)
    }
}

fn normalizar_cedula(cedula: &str) -> Result<String, UsuarioServiceError> {
    Ok(normalizar_requerido(cedula, UsuarioServiceError::CedulaVacia)?.to_string())
}

/// Como todo nombre de persona: en mayúscula.
fn normalizar_nombre(nombre: &str) -> Result<String, UsuarioServiceError> {
    Ok(control_acceso_reglas::nombre::nombre_en_mayusculas(
        normalizar_requerido(nombre, UsuarioServiceError::NombreVacio)?,
    ))
}

fn mapear_duplicado_usuario(error: DatabaseError) -> UsuarioServiceError {
    if error.es_constraint_unique() {
        UsuarioServiceError::CedulaDuplicada
    } else {
        UsuarioServiceError::Database(error)
    }
}

fn mapear_escritura_usuario(error: DatabaseError) -> UsuarioServiceError {
    match error {
        DatabaseError::ConfiguracionInicialYaRealizada => {
            UsuarioServiceError::ConfiguracionInicialYaRealizada
        }
        DatabaseError::UsuarioNoEncontrado => UsuarioServiceError::UsuarioNoEncontrado,
        DatabaseError::UltimoRootActivo => UsuarioServiceError::UltimoRootActivo,
        error => mapear_duplicado_usuario(error),
    }
}

fn normalizar_requerido(
    valor: &str,
    error: UsuarioServiceError,
) -> Result<&str, UsuarioServiceError> {
    let valor = valor.trim();
    if valor.is_empty() {
        return Err(error);
    }
    Ok(valor)
}

fn validar_password(password: &str) -> Result<(), UsuarioServiceError> {
    if password.chars().count() < LONGITUD_MINIMA_PASSWORD {
        return Err(UsuarioServiceError::PasswordDemasiadoCorto);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_sqlite_no_relacionado_permanece_tecnico() {
        let error = mapear_duplicado_usuario(DatabaseError::Sqlite(rusqlite::Error::InvalidQuery));

        assert!(matches!(error, UsuarioServiceError::Database(_)));
    }
}
