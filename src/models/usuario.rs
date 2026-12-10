#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usuario {
    pub id: i64,
    pub cedula: String,
    pub nombre: String,
    pub password_hash: String,
    pub rol: RolUsuario,
    pub activo: bool,
    /// Heredado de la versión en línea (migración 48), donde marcaba un hash
    /// cacheado tras un login contra la nube. En Lattis Offline siempre es
    /// `None`: la contraseña local es la única y no vence. La columna se
    /// conserva para no reescribir bases existentes.
    pub password_hash_confirmado_en: Option<String>,
    /// `true` cuando `password_hash` es una clave TEMPORAL (alta de usuario,
    /// reseteo administrativo, importación o recuperación de Root) que la
    /// persona todavía no cambió. `AutenticacionService::buscar_candidato`
    /// lo propaga en `CandidatoAutenticacion::debe_cambiar_password` para
    /// exigir el cambio al entrar. Un cambio de contraseña real
    /// (`actualizar_password`) siempre lo vuelve a `false`. (El nombre viene
    /// de la versión en línea; se conserva por la columna.)
    pub password_temporal_cacheada: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RolUsuario {
    Root,
    Administrador,
    Operador,
}
