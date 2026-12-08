use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{Error as PasswordHashError, PasswordHasher, PasswordVerifier};

use super::error::PasswordError;

/// Hash "vacío" para un usuario global (llegó por `recibir_usuarios`, ver
/// `nube::sincronizacion`) que todavía no fijó contraseña EN ESTE
/// dispositivo -- no es un hash real, nunca puede pasar `PasswordHash::new`
/// (cualquier string sin el formato PHC cae ahí), que es justo la señal
/// que `AutenticacionService::buscar_candidato` usa para mandar al alta de
/// contraseña en vez de tratarlo como credenciales inválidas. Constante
/// explícita (no `""`) para que grepear el string alcance para encontrar
/// todo lo que lo usa.
pub const SIN_PASSWORD_LOCAL: &str = "SIN_PASSWORD_LOCAL";

/// Letras y números sin los que se confunden al dictarlos o leerlos (0/O,
/// 1/I/L).
const ALFABETO_CLAVE_TEMPORAL: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const LARGO_CLAVE_TEMPORAL: usize = 10;

/// Clave temporal al azar para un usuario nuevo o al restablecer la suya: se
/// le dicta a la persona, que la cambia al entrar.
pub fn generar_clave_temporal() -> String {
    use rand_core::{OsRng, RngCore};
    // Descarta los bytes que sesgarían el reparto (256 no es múltiplo del
    // largo del alfabeto).
    let tope = 256 - (256 % ALFABETO_CLAVE_TEMPORAL.len());
    let mut clave = String::with_capacity(LARGO_CLAVE_TEMPORAL);
    let mut byte = [0u8; 1];
    while clave.len() < LARGO_CLAVE_TEMPORAL {
        OsRng.fill_bytes(&mut byte);
        let valor = usize::from(byte[0]);
        if valor < tope {
            clave.push(char::from(
                ALFABETO_CLAVE_TEMPORAL[valor % ALFABETO_CLAVE_TEMPORAL.len()],
            ));
        }
    }
    clave
}

pub fn generar_hash(password: &str) -> Result<String, PasswordError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|_| PasswordError::GeneracionHash)
}

/// Rechaza cualquier cosa que no tenga el formato PHC de un hash real (p. ej. un
/// password en texto plano pasado por error a un `..._con_hash`) sin volver a
/// calcularlo — sólo valida la forma del string, no lo verifica contra ningún
/// password.
pub fn validar_formato_hash(hash: &str) -> Result<(), PasswordError> {
    PasswordHash::new(hash)
        .map(|_| ())
        .map_err(|_| PasswordError::HashInvalido)
}

pub fn verificar_password(password: &str, hash: &str) -> Result<bool, PasswordError> {
    let hash = PasswordHash::new(hash).map_err(|_| PasswordError::HashInvalido)?;

    match Argon2::default().verify_password(password.as_bytes(), &hash) {
        Ok(()) => Ok(true),
        Err(PasswordHashError::PasswordInvalid) => Ok(false),
        Err(_) => Err(PasswordError::HashInvalido),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_clave_temporal_tiene_el_largo_y_el_alfabeto_esperados() {
        for _ in 0..50 {
            let clave = generar_clave_temporal();
            assert_eq!(clave.len(), LARGO_CLAVE_TEMPORAL);
            assert!(clave.bytes().all(|c| ALFABETO_CLAVE_TEMPORAL.contains(&c)));
        }
    }

    #[test]
    fn dos_claves_temporales_no_salen_iguales() {
        assert_ne!(generar_clave_temporal(), generar_clave_temporal());
    }
}
