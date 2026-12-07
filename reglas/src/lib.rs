//! Reglas de negocio puras de Control Acceso.
//!
//! Una sola fuente para las reglas de **criterio** (¿el dato es válido?):
//! las usa el núcleo (`control_acceso`). Así una regla vive en un solo lugar,
//! separada de la base de datos y de la interfaz.
//!
//! Lo que NO va acá: las reglas de **autoridad** (quién puede hacer qué:
//! RLS, administradores, equipos vigentes) y las que necesitan ver datos
//! (cédula repetida, "¿ya está adentro?"). Ésas las aplica el núcleo con
//! su base local.

pub mod cedula;
pub mod cita;
pub mod contratista;
pub mod nombre;
pub mod tipo_ingreso;
