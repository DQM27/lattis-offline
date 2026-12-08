use control_acceso::models::encargado_ruta::EncargadoRuta;

/// Espejo de `EncargadoRuta` sin `id`. Sin campo `cedula` -- el Personal KOF
/// se registra sólo con nombre y código de empleado (pedido explícito del
/// usuario, 2026-09-15); el formulario no ofrece capturarla.
#[derive(serde::Deserialize)]
pub struct DatosEncargadoRutaEntrada {
    pub codigo_empleado: String,
    pub nombre: String,
    pub activo: bool,
}

impl DatosEncargadoRutaEntrada {
    pub fn construir(self, id: i64) -> EncargadoRuta {
        EncargadoRuta {
            id,
            codigo_empleado: self.codigo_empleado.trim().to_owned(),
            nombre: self.nombre.trim().to_owned(),
            cedula: None,
            activo: self.activo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_encargado_nunca_lleva_cedula() {
        let encargado = DatosEncargadoRutaEntrada {
            codigo_empleado: "5040017".to_owned(),
            nombre: "Michael Araya Retana".to_owned(),
            activo: true,
        }
        .construir(0);

        assert_eq!(encargado.cedula, None);
    }

    #[test]
    fn el_codigo_y_el_nombre_se_recortan_de_espacios() {
        let encargado = DatosEncargadoRutaEntrada {
            codigo_empleado: "  5040017 ".to_owned(),
            nombre: " Michael ".to_owned(),
            activo: true,
        }
        .construir(7);

        assert_eq!(encargado.id, 7);
        assert_eq!(encargado.codigo_empleado, "5040017");
        assert_eq!(encargado.nombre, "Michael");
    }
}
