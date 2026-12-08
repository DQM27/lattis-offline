//! La clave de recuperación: 24 caracteres del alfabeto Crockford base32
//! (120 bits al azar), escritos en seis grupos de cuatro, `ABCD-EFGH-...`.
//! El alfabeto no tiene I, L, O ni U para que no se confunda al copiarla a
//! mano; al leerla se aceptan minúsculas, espacios, guiones de más y las
//! letras que se confunden (O por 0; I y L por 1).

use std::fmt;

use zeroize::Zeroizing;

use super::RespaldoError;

const ALFABETO: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CARACTERES: usize = 24;
const GRUPO: usize = 4;

/// Clave de recuperación ya normalizada (`XXXX-XXXX-XXXX-XXXX-XXXX-XXXX`).
/// Se borra de memoria al soltarla y no se muestra en `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct ClaveRecuperacion(Zeroizing<String>);

impl ClaveRecuperacion {
    /// Una clave nueva, al azar (generador del sistema operativo).
    pub fn generar() -> Self {
        use rand_core::{OsRng, RngCore};
        let mut caracteres = Zeroizing::new(Vec::with_capacity(CARACTERES));
        let mut byte = [0u8; 1];
        while caracteres.len() < CARACTERES {
            OsRng.fill_bytes(&mut byte);
            // 256 es múltiplo de 32: tomar los 5 bits bajos no sesga.
            caracteres.push(ALFABETO[usize::from(byte[0] & 0x1F)]);
        }
        Self::con_formato(&caracteres)
    }

    /// Lee una clave escrita por una persona.
    pub fn desde_texto(texto: &str) -> Result<Self, RespaldoError> {
        let mut caracteres = Zeroizing::new(Vec::with_capacity(CARACTERES));
        for caracter in texto.chars() {
            if caracter == '-' || caracter.is_whitespace() {
                continue;
            }
            let normal = match caracter.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                otro => otro,
            };
            let byte = u8::try_from(normal).map_err(|_| RespaldoError::ClaveInvalida)?;
            if !ALFABETO.contains(&byte) {
                return Err(RespaldoError::ClaveInvalida);
            }
            caracteres.push(byte);
        }
        if caracteres.len() != CARACTERES {
            return Err(RespaldoError::ClaveInvalida);
        }
        Ok(Self::con_formato(&caracteres))
    }

    fn con_formato(caracteres: &[u8]) -> Self {
        let mut texto = Zeroizing::new(String::with_capacity(CARACTERES + CARACTERES / GRUPO));
        for (indice, byte) in caracteres.iter().enumerate() {
            if indice > 0 && indice % GRUPO == 0 {
                texto.push('-');
            }
            texto.push(char::from(*byte));
        }
        Self(texto)
    }

    /// La clave tal como se le muestra a la persona y se usa para cifrar.
    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ClaveRecuperacion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ClaveRecuperacion(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genera_seis_grupos_de_cuatro_del_alfabeto() {
        let clave = ClaveRecuperacion::generar();
        let texto = clave.como_texto();
        assert_eq!(texto.len(), 29);
        let grupos: Vec<&str> = texto.split('-').collect();
        assert_eq!(grupos.len(), 6);
        for grupo in grupos {
            assert_eq!(grupo.len(), 4);
            assert!(grupo.bytes().all(|byte| ALFABETO.contains(&byte)));
        }
        assert_ne!(clave, ClaveRecuperacion::generar());
    }

    #[test]
    fn lee_la_clave_como_la_escribe_una_persona() {
        let clave = ClaveRecuperacion::generar();
        let escrita = clave.como_texto().to_lowercase().replace('-', " ");
        assert_eq!(ClaveRecuperacion::desde_texto(&escrita).unwrap(), clave);

        let confundida = ClaveRecuperacion::desde_texto("oooo-iiii-llll-0000-1111-abcd").unwrap();
        assert_eq!(confundida.como_texto(), "0000-1111-1111-0000-1111-ABCD");
    }

    #[test]
    fn rechaza_largo_o_caracteres_que_no_son_del_alfabeto() {
        for texto in [
            "",
            "ABCD-EFGH",
            "ABCD-EFGH-JKMN-PQRS-TVWX-YZ01-2",
            "ABCD-EFGH-JKMN-PQRS-TVWX-YZ0U",
            "ÁBCD-EFGH-JKMN-PQRS-TVWX-YZ01",
        ] {
            assert!(
                matches!(
                    ClaveRecuperacion::desde_texto(texto),
                    Err(RespaldoError::ClaveInvalida)
                ),
                "{texto}"
            );
        }
    }

    #[test]
    fn debug_no_muestra_la_clave() {
        let clave = ClaveRecuperacion::generar();
        assert!(!format!("{clave:?}").contains(clave.como_texto()));
    }
}
