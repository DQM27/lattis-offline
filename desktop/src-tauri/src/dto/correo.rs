/// Espejo de los datos de `AppCore::registrar_ingreso_correo` -- mismo criterio que `SolicitudIngresoProveedorEntrada`: recorta espacios
/// y la placa en blanco queda en `None` (llegó a pie).
#[derive(serde::Deserialize)]
pub struct SolicitudIngresoCorreoEntrada {
    pub cedula: String,
    pub nombre: String,
    pub motivo: String,
    pub placa: Option<String>,
    pub gafete_numero: i64,
}

impl SolicitudIngresoCorreoEntrada {
    pub fn normalizar(self) -> Self {
        Self {
            cedula: self.cedula.trim().to_owned(),
            nombre: self.nombre.trim().to_owned(),
            motivo: self.motivo.trim().to_owned(),
            placa: self
                .placa
                .map(|texto| texto.trim().to_owned())
                .filter(|texto| !texto.is_empty()),
            gafete_numero: self.gafete_numero,
        }
    }

    pub fn datos(
        &self,
    ) -> control_acceso::services::ingreso_correo_service::DatosIngresoCorreo<'_> {
        control_acceso::services::ingreso_correo_service::DatosIngresoCorreo {
            cedula: &self.cedula,
            nombre: &self.nombre,
            motivo: &self.motivo,
            placa: self.placa.clone(),
            gafete_numero: self.gafete_numero,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorta_los_textos_y_la_placa_en_blanco_queda_vacia() {
        let datos = SolicitudIngresoCorreoEntrada {
            cedula: " 112345678 ".to_owned(),
            nombre: " Ana Solano ".to_owned(),
            motivo: " Entrevista RH ".to_owned(),
            placa: Some("   ".to_owned()),
            gafete_numero: 5,
        }
        .normalizar();

        assert_eq!(datos.cedula, "112345678");
        assert_eq!(datos.nombre, "Ana Solano");
        assert_eq!(datos.motivo, "Entrevista RH");
        assert_eq!(datos.placa, None);
    }
}
