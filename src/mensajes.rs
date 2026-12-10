//! Mensajes de error en español, compartidos por cualquier interfaz (TUI
//! clásica, CLI, futura GUI): traducen errores de servicio a texto
//! accionable sin exponer detalles internos de base de datos.
//!
//! Además, este es el cuello de botella por donde pasa TODO error de
//! servicio antes de llegar a una interfaz (TUI, comandos Tauri de
//! escritorio, y la mayoría de las llamadas `UniFFI` de mobile) -- por eso es
//! el lugar correcto para loguear el detalle técnico que el mensaje al
//! usuario nunca expone (`docs/auditorias/plan-qa-buenas-practicas-2026-09-17.md`,
//! punto 5.1). Sólo se loguean las variantes técnicas/inesperadas
//! (`Database`, `Red`, `Io`, etc.) -- un rechazo de negocio normal (cédula
//! duplicada, sesión no autorizada) no es un fallo, es el flujo esperado, y
//! loguear cada uno sería puro ruido.

use crate::domain::resultado_acceso::MotivoDenegacion;
use crate::models::gafete::EstadoGafete;
use crate::models::via_ingreso::ViaIngreso;
use crate::services::error::{
    AutenticacionError, ContratistaServiceError, EmpresaProveedorServiceError, EmpresaServiceError,
    EncargadoRutaServiceError, GafeteProvisionalServiceError, GafeteServiceError,
    IngresoCorreoServiceError, IngresoProveedorServiceError, RegistroIngresoServiceError,
    UsuarioServiceError,
};

/// `HashInvalido` va junto con `Database` a propósito: ambos son fallos de
/// infraestructura (hash corrupto en la fila, `SQLite` bloqueada/dañada), no
/// algo que el usuario hizo mal — no tiene sentido distinguirlos en pantalla,
/// y mucho menos dejar pasar el mensaje crudo de `SQLite` (`Database` es
/// `#[error(transparent)]` sobre `DatabaseError`, que sí interpola detalles
/// internos en su propio `Display`).
pub fn mensaje_autenticacion(error: AutenticacionError) -> String {
    match error {
        AutenticacionError::CredencialesInvalidas => "Credenciales inválidas".into(),
        AutenticacionError::UsuarioInactivo => "Usuario inactivo".into(),
        AutenticacionError::SinPasswordLocal => {
            "Todavía no tiene contraseña en este dispositivo -- fije una para continuar".into()
        }
        AutenticacionError::HashInvalido => {
            log::error!("autenticación: hash de contraseña almacenado inválido");
            "No se pudo iniciar sesión, intente de nuevo".into()
        }
        AutenticacionError::Database(error) => {
            log::error!("autenticación: {error}");
            "No se pudo iniciar sesión, intente de nuevo".into()
        }
    }
}

pub fn mensaje_empresa(error: EmpresaServiceError) -> String {
    match error {
        EmpresaServiceError::NombreDuplicado => "Ya existe una empresa con ese nombre".into(),
        EmpresaServiceError::NombreEmpresaVacio => "El nombre es obligatorio".into(),
        EmpresaServiceError::EmpresaNoEncontrada => "La empresa ya no existe".into(),
        EmpresaServiceError::OperacionNoAutorizada => {
            "Su sesión no está autorizada para esta operación".into()
        }
        EmpresaServiceError::Database(error) => {
            log::error!("empresa: {error}");
            "No se pudo guardar la empresa".into()
        }
    }
}

pub fn mensaje_contratista(error: ContratistaServiceError) -> String {
    use ContratistaServiceError::{
        CedulaConIngresoActivo, CedulaDuplicada, CedulaInvalida, CedulaVacia,
        ContratistaNoEncontrado, Database, EmpresaNoEncontrada, NombreInvalido, NombreVacio,
        OperacionNoAutorizada, PersonalRutaNoAdmitido, PraindRequerido, PraindVencido,
        TipoIngresoRetirado,
    };

    match error {
        ContratistaNoEncontrado => "El contratista ya no existe".into(),
        EmpresaNoEncontrada => "La empresa seleccionada ya no existe".into(),
        CedulaVacia => "La cédula es obligatoria".into(),
        CedulaInvalida => "La cédula debe tener sólo números, entre 9 y 13 dígitos".into(),
        NombreVacio => "El nombre es obligatorio".into(),
        NombreInvalido => "El nombre no puede tener números ni símbolos".into(),
        PraindRequerido => "Fecha PRAIND requerida".into(),
        PraindVencido => "El PRAIND está vencido — ingrese una fecha vigente".into(),
        PersonalRutaNoAdmitido => "Personal de ruta sólo aplica a PRAIND e IN HOUSE".into(),
        TipoIngresoRetirado => {
            "«Por correo» ya no es un tipo de contratista: registre la visita en «Por correo»"
                .into()
        }
        CedulaDuplicada => "Ya existe un contratista con esa cédula".into(),
        CedulaConIngresoActivo => {
            "No se puede cambiar la cédula mientras está adentro — registre primero la salida"
                .into()
        }
        OperacionNoAutorizada => "Su sesión no está autorizada para esta operación".into(),
        Database(error) => {
            log::error!("contratista: {error}");
            "No se pudo guardar el contratista".into()
        }
    }
}

pub fn mensaje_usuario(error: UsuarioServiceError) -> String {
    match error {
        UsuarioServiceError::UsuarioNoEncontrado => "El usuario ya no existe".into(),
        UsuarioServiceError::CedulaVacia => "La cédula es obligatoria".into(),
        UsuarioServiceError::NombreVacio => "El nombre es obligatorio".into(),
        UsuarioServiceError::PasswordDemasiadoCorto => {
            "La contraseña debe tener al menos 8 caracteres".into()
        }
        UsuarioServiceError::CedulaDuplicada => "Ya existe un usuario con esa cédula".into(),
        UsuarioServiceError::UltimoRootActivo => {
            "Debe existir al menos un usuario ROOT activo".into()
        }
        UsuarioServiceError::OperacionNoAutorizada => {
            "Su sesión no está autorizada para gestionar ese usuario".into()
        }
        UsuarioServiceError::ConfiguracionInicialRequerida => {
            "Se requiere crear el usuario ROOT inicial".into()
        }
        UsuarioServiceError::ConfiguracionInicialYaRealizada => {
            "La configuración inicial ya fue realizada".into()
        }
        UsuarioServiceError::PasswordActualIncorrecta => {
            "La contraseña actual es incorrecta".into()
        }
        UsuarioServiceError::UsuarioInactivo => "Usuario inactivo".into(),
        UsuarioServiceError::YaTienePasswordLocal => {
            "Este usuario ya tiene contraseña en este dispositivo".into()
        }
        UsuarioServiceError::Password(error) => {
            log::error!("usuario: {error}");
            "No se pudo guardar el usuario".into()
        }
        UsuarioServiceError::Database(error) => {
            log::error!("usuario: {error}");
            "No se pudo guardar el usuario".into()
        }
    }
}

pub fn mensaje_gafete(error: GafeteServiceError) -> String {
    match error {
        GafeteServiceError::NumeroInvalido => "El número de gafete debe ser mayor a cero".into(),
        GafeteServiceError::NumeroDuplicado => "Ya existe un gafete con ese número".into(),
        GafeteServiceError::GafeteNoEncontrado => "Gafete no encontrado".into(),
        GafeteServiceError::RangoInvalido => "El rango de números no es válido".into(),
        GafeteServiceError::ContratistaNoEncontrado => "Contratista no encontrado".into(),
        GafeteServiceError::EncargadoRutaNoEncontrado => "Personal KOF no encontrado".into(),
        GafeteServiceError::EstadoInvalido => {
            "El gafete cambió de estado: cierre y vuelva a abrirlo".into()
        }
        GafeteServiceError::DetalleRequerido => "Escriba el detalle del reporte".into(),
        GafeteServiceError::DetalleMuyLargo => {
            "El detalle es demasiado largo (máximo 1000 caracteres)".into()
        }
        GafeteServiceError::GafeteAsignado { nombre } => {
            format!("Gafete asignado a {nombre}: registre primero su salida")
        }
        GafeteServiceError::OperacionNoAutorizada => {
            "Su sesión no está autorizada para esta operación".into()
        }
        GafeteServiceError::Database(error) => {
            log::error!("gafete: {error}");
            "No se pudo guardar el gafete".into()
        }
    }
}

pub fn mensaje_salida(error: RegistroIngresoServiceError) -> String {
    use RegistroIngresoServiceError::{RegistroNoActivo, RelojRetrocedido, SalidaAnteriorAIngreso};

    match error {
        RegistroNoActivo => "El ingreso ya no está activo".into(),
        SalidaAnteriorAIngreso => "La salida no puede ser anterior al ingreso".into(),
        RelojRetrocedido => "Revise la fecha y hora del equipo antes de continuar".into(),
        RegistroIngresoServiceError::Database(error) => {
            log::error!("salida: {error}");
            "No se pudo registrar la salida".into()
        }
        _ => "No se pudo registrar la salida".into(),
    }
}

/// "martes 6 de octubre": para que la portería lea la fecha sin pensar.
pub fn fecha_larga(fecha: chrono::NaiveDate) -> String {
    use chrono::Datelike;

    const DIAS: [&str; 7] = [
        "lunes",
        "martes",
        "miércoles",
        "jueves",
        "viernes",
        "sábado",
        "domingo",
    ];
    const MESES: [&str; 12] = [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    let dia = DIAS[fecha.weekday().num_days_from_monday() as usize];
    let mes = MESES[fecha.month0() as usize];
    format!("{dia} {} de {mes}", fecha.day())
}

/// Proveedor o visita cuya cédula tiene el acceso negado como contratista
/// (el mismo interruptor de siempre, ver
/// `database::queries::contratistas::cedula_con_acceso_negado`).
pub const MENSAJE_ACCESO_NEGADO: &str = "Esta persona tiene el acceso denegado.";

/// Lo que se dice al asignar un gafete, igual para todos los tipos: cada
/// tipo tiene su propio error, pero el operador lee lo mismo.
const GAFETE_OCUPADO: &str = "Gafete asignado a otra persona";
const GAFETE_NO_REGISTRADO: &str = "Ese gafete no existe en el catálogo";
const GAFETE_PERDIDO: &str = "Gafete perdido: no se puede asignar";

/// Una persona no puede estar adentro por dos vías a la vez (contratista,
/// proveedor, por correo): el mismo texto para las tres.
fn mensaje_adentro_por_otra_via(via: ViaIngreso) -> String {
    format!(
        "Esta persona ya está adentro {} — registre primero esa salida",
        via.texto()
    )
}

pub fn mensaje_ingreso(error: RegistroIngresoServiceError) -> String {
    use RegistroIngresoServiceError::AdentroPorOtraVia;
    use RegistroIngresoServiceError::{
        AccesoDenegado, ContratistaNoEncontrado, GafeteNoDisponible, GafeteNoRegistrado,
        GafeteOcupado, IngresoActivo, PlacaNoAplica, PlacaRequerida, RelojRetrocedido,
    };

    match error {
        ContratistaNoEncontrado => "El contratista ya no existe".into(),
        IngresoActivo => "El contratista ya tiene un ingreso activo".into(),
        AdentroPorOtraVia(via) => mensaje_adentro_por_otra_via(via),
        PlacaRequerida => "La placa es obligatoria cuando el ingreso es en vehículo".into(),
        PlacaNoAplica => "No se puede indicar placa cuando el ingreso es a pie".into(),
        GafeteOcupado => GAFETE_OCUPADO.into(),
        GafeteNoRegistrado => GAFETE_NO_REGISTRADO.into(),
        GafeteNoDisponible(EstadoGafete::Perdido) => GAFETE_PERDIDO.into(),
        GafeteNoDisponible(EstadoGafete::Disponible) => {
            unreachable!("GafeteNoDisponible nunca se genera con estado Disponible")
        }
        AccesoDenegado(MotivoDenegacion::SinAcceso) => "No tiene acceso autorizado".into(),
        AccesoDenegado(MotivoDenegacion::PraindVencido) => "PRAIND vencido".into(),
        AccesoDenegado(MotivoDenegacion::PraindNoRegistrado) => {
            "PRAIND sin fecha registrada".into()
        }
        RelojRetrocedido => "Revise la fecha y hora del equipo antes de continuar".into(),
        RegistroIngresoServiceError::Database(error) => {
            log::error!("ingreso: {error}");
            "No se pudo registrar el ingreso".into()
        }
        _ => "No se pudo registrar el ingreso".into(),
    }
}

/// Aviso de `PermitidoConAdvertencia`: "PRAIND vence hoy / mañana / en N
/// días (dd-mm-aaaa)". Un solo texto para escritorio y móvil, con el reloj
/// del núcleo.
#[must_use]
pub fn mensaje_vencimiento_praind(fecha: chrono::NaiveDate, hoy: chrono::NaiveDate) -> String {
    let dias = (fecha - hoy).num_days();
    let cuenta = match dias {
        ..=0 => "vence hoy".to_string(),
        1 => "vence mañana".to_string(),
        n => format!("vence en {n} días"),
    };
    format!("PRAIND {cuenta} ({})", fecha.format("%d-%m-%Y"))
}

/// Texto del aviso de una fila en las listas de contratistas. Mayúscula
/// a propósito, para que se lea con fuerza (pedido del dueño 2026-09-20).
pub fn mensaje_aviso_acceso_lista(aviso: crate::domain::acceso::AvisoAccesoLista) -> String {
    use crate::domain::acceso::AvisoAccesoLista;

    match aviso {
        AvisoAccesoLista::AccesoDenegado => "ACCESO DENEGADO".into(),
        AvisoAccesoLista::PraindVencido => "PRAIND VENCIDO".into(),
    }
}

/// Texto de [`crate::services::registro_ingreso_service::BloqueoIngreso`],
/// el mismo motivo que antes calculaban por separado `mensajeBloqueo`/
/// `mensajeMotivoDenegacion` en Kotlin y en TypeScript -- con un texto que
/// ya había divergido entre las dos (Kotlin decía "ACCESO DENEGADO" en
/// mayúscula y sin detalle para los dos motivos más severos, pedido
/// explícito del usuario del 2026-09-20 para que se leyeran con más
/// fuerza; escritorio se quedó con la redacción original,
/// "Acceso denegado · ..."). Acá se elige la forma de escritorio como
/// contenido canónico -- estructurada, con el detalle siempre presente --
/// porque el mayúscula-y-negrita de Kotlin es una decisión de
/// PRESENTACIÓN (qué tan fuerte se lee en la pantalla del celular), no de
/// contenido: quien la quiera puede seguir aplicándola sobre este mismo
/// texto (`.uppercase()`, un `fontWeight` distinto), sin que ese estilo
/// viva acá ni tenga que repetirse si mañana una tercera plataforma
/// también llama a esta función.
#[must_use]
pub fn mensaje_bloqueo_ingreso(
    bloqueo: &crate::services::registro_ingreso_service::BloqueoIngreso,
) -> String {
    use crate::services::registro_ingreso_service::BloqueoIngreso;

    match bloqueo {
        BloqueoIngreso::IngresoActivo => "El contratista ya tiene un ingreso activo.".into(),
        BloqueoIngreso::AdentroPorOtraVia { via } => mensaje_adentro_por_otra_via(*via),
        BloqueoIngreso::AccesoDenegado { motivo } => match motivo {
            MotivoDenegacion::SinAcceso => "Acceso denegado · no tiene acceso autorizado".into(),
            MotivoDenegacion::PraindVencido => "Acceso denegado · PRAIND vencido".into(),
            MotivoDenegacion::PraindNoRegistrado => {
                "Acceso denegado · PRAIND sin fecha registrada".into()
            }
            MotivoDenegacion::EmpresaInactiva => {
                "Acceso denegado · la empresa está inactiva".into()
            }
        },
    }
}

pub fn mensaje_encargado_ruta(error: EncargadoRutaServiceError) -> String {
    match error {
        EncargadoRutaServiceError::OperacionNoAutorizada => {
            "Su sesión no está autorizada para esta operación".into()
        }
        EncargadoRutaServiceError::Database(error) => {
            log::error!("encargado de ruta: {error}");
            "No se pudo guardar el Personal KOF".into()
        }
    }
}

pub fn mensaje_gafete_provisional(error: GafeteProvisionalServiceError) -> String {
    use GafeteProvisionalServiceError::{
        Database, EncargadoInactivo, EncargadoNoEncontrado, EncargadoYaTienePrestamoActivo,
        GafeteNoDisponible, GafeteNoRegistrado, GafeteYaPrestado, NumeroInvalido,
        OperacionNoAutorizada, PrestamoNoActivo,
    };

    match error {
        NumeroInvalido => "El número de gafete debe ser mayor a cero".into(),
        EncargadoNoEncontrado => "Personal KOF no encontrado".into(),
        EncargadoInactivo => "Personal KOF dado de baja en el catálogo".into(),
        EncargadoYaTienePrestamoActivo => {
            "Esta persona ya tiene un gafete provisional prestado".into()
        }
        GafeteYaPrestado => "Ese número de gafete ya está prestado a otra persona".into(),
        GafeteNoRegistrado => GAFETE_NO_REGISTRADO.into(),
        GafeteNoDisponible(EstadoGafete::Perdido) => GAFETE_PERDIDO.into(),
        GafeteNoDisponible(EstadoGafete::Disponible) => {
            unreachable!("GafeteNoDisponible nunca se genera con estado Disponible")
        }
        PrestamoNoActivo => "El préstamo no está activo".into(),
        OperacionNoAutorizada => {
            "La sesión actual no está autorizada para realizar esta operación".into()
        }
        Database(error) => {
            log::error!("gafete provisional: {error}");
            "No se pudo guardar el préstamo de gafete".into()
        }
    }
}

pub fn mensaje_empresa_proveedor(error: EmpresaProveedorServiceError) -> String {
    use EmpresaProveedorServiceError::{
        EmpresaNoEncontrada, NombreDuplicado, NombreEmpresaVacio, OperacionNoAutorizada,
    };

    match error {
        NombreEmpresaVacio => "El nombre de la empresa es obligatorio".into(),
        NombreDuplicado => "El nombre de la empresa ya existe".into(),
        EmpresaNoEncontrada => "Empresa proveedora no encontrada".into(),
        OperacionNoAutorizada => {
            "La sesión actual no está autorizada para realizar esta operación".into()
        }
        EmpresaProveedorServiceError::Database(error) => {
            log::error!("empresa proveedora: {error}");
            "No se pudo guardar la empresa".into()
        }
    }
}

pub fn mensaje_ingreso_proveedor(error: IngresoProveedorServiceError) -> String {
    use IngresoProveedorServiceError::AdentroPorOtraVia;
    use IngresoProveedorServiceError::{
        AccesoNegado, CedulaInvalida, CedulaVacia, EmpresaInactiva, EmpresaNoEncontrada,
        GafeteNoDisponible, GafeteNoRegistrado, GafeteOcupado, IngresoActivo, NombreVacio,
        OperadorNoAutorizado, RegistroNoActivo, RelojRetrocedido, SalidaAnteriorAIngreso,
    };

    match error {
        CedulaVacia => "La cédula es obligatoria".into(),
        AccesoNegado => MENSAJE_ACCESO_NEGADO.into(),
        CedulaInvalida => "La cédula debe tener sólo números, entre 9 y 13 dígitos".into(),
        NombreVacio => "El nombre es obligatorio".into(),
        AdentroPorOtraVia(via) => mensaje_adentro_por_otra_via(via),
        EmpresaNoEncontrada => "Empresa proveedora no encontrada".into(),
        EmpresaInactiva => "La empresa proveedora está dada de baja".into(),
        IngresoActivo => "Esta cédula ya tiene un ingreso de proveedor activo".into(),
        GafeteOcupado => GAFETE_OCUPADO.into(),
        GafeteNoRegistrado => GAFETE_NO_REGISTRADO.into(),
        GafeteNoDisponible(_) => GAFETE_PERDIDO.into(),
        RegistroNoActivo => "El ingreso de proveedor no está activo".into(),
        SalidaAnteriorAIngreso => "La salida no puede ser anterior al ingreso".into(),
        RelojRetrocedido => "Revise la fecha y hora del equipo antes de continuar".into(),
        OperadorNoAutorizado => {
            "La sesión que registra el movimiento no existe o está inactiva".into()
        }
        IngresoProveedorServiceError::Database(error) => {
            log::error!("ingreso de proveedor: {error}");
            "No se pudo registrar el movimiento".into()
        }
    }
}

pub fn mensaje_ingreso_correo(error: IngresoCorreoServiceError) -> String {
    use IngresoCorreoServiceError::AdentroPorOtraVia;
    use IngresoCorreoServiceError::{
        AccesoNegado, CedulaInvalida, CedulaVacia, GafeteNoDisponible, GafeteNoRegistrado,
        GafeteOcupado, IngresoActivo, MotivoVacio, NombreVacio, OperadorNoAutorizado,
        RegistroNoActivo, RelojRetrocedido, SalidaAnteriorAIngreso,
    };

    match error {
        CedulaVacia => "La cédula es obligatoria".into(),
        AccesoNegado => MENSAJE_ACCESO_NEGADO.into(),
        CedulaInvalida => "La cédula debe tener sólo números, entre 9 y 13 dígitos".into(),
        NombreVacio => "El nombre es obligatorio".into(),
        AdentroPorOtraVia(via) => mensaje_adentro_por_otra_via(via),
        MotivoVacio => "Indique el motivo de la visita".into(),
        IngresoActivo => "Esta persona ya tiene un ingreso por correo activo".into(),
        GafeteOcupado => GAFETE_OCUPADO.into(),
        GafeteNoRegistrado => GAFETE_NO_REGISTRADO.into(),
        GafeteNoDisponible(_) => GAFETE_PERDIDO.into(),
        RegistroNoActivo => "El ingreso por correo no está activo".into(),
        SalidaAnteriorAIngreso => "La salida no puede ser anterior al ingreso".into(),
        RelojRetrocedido => "Revise la fecha y hora del equipo antes de continuar".into(),
        OperadorNoAutorizado => {
            "La sesión que registra el movimiento no existe o está inactiva".into()
        }
        IngresoCorreoServiceError::Database(error) => {
            log::error!("ingreso por correo: {error}");
            "No se pudo registrar el movimiento".into()
        }
    }
}

/// Ver [`crate::application::AppCore::registrar_ingreso_con_reglas`].
pub fn mensaje_registro_ingreso(error: crate::application::IngresoError) -> String {
    use crate::application::IngresoError;

    match error {
        IngresoError::Servicio(error) => mensaje_ingreso(error),
        IngresoError::Bloqueado(bloqueo) => mensaje_bloqueo_ingreso(&bloqueo),
    }
}

/// Aviso de gente con más de 12 horas adentro (ver `domain::permanencia`).
pub fn mensaje_permanencia_aviso(cantidad: usize) -> String {
    mensaje_permanencia(cantidad, 12)
}

/// Aviso crítico de gente con más de 14 horas adentro.
pub fn mensaje_permanencia_critica(cantidad: usize) -> String {
    mensaje_permanencia(cantidad, 14)
}

fn mensaje_permanencia(cantidad: usize, horas: i64) -> String {
    if cantidad == 1 {
        format!("1 lleva más de {horas} h adentro")
    } else {
        format!("{cantidad} llevan más de {horas} h adentro")
    }
}

/// Lo que ve quien opera cuando algo falla por una causa técnica que no
/// tiene una variante de negocio detrás (un error de disco, de formato, de
/// tarea interrumpida). El detalle va al registro técnico, nunca a pantalla.
pub const MENSAJE_ERROR_INESPERADO: &str =
    "Ocurrió un error inesperado, intente de nuevo. Si sigue pasando, avise a un administrador";

/// Red de seguridad para un error sin variante de negocio: deja el detalle
/// en el registro técnico y devuelve un texto genérico. Lo que a la persona
/// le sirve saber (qué hacer) se decide acá, no en la interfaz.
pub fn mensaje_generico<E: std::fmt::Display>(error: E) -> String {
    log::error!("{error}");
    MENSAJE_ERROR_INESPERADO.into()
}

/// Falló guardar o mover un archivo que eligió quien opera (exportaciones).
/// Las causas más comunes son accionables, así que se nombran.
pub fn mensaje_archivo<E: std::fmt::Display>(error: E) -> String {
    log::error!("archivo: {error}");
    "No se pudo guardar el archivo. Revise que la carpeta exista, que tenga permiso y que no esté abierto en otro programa"
        .into()
}

/// Una tarea en segundo plano no terminó (cayó o fue cancelada). `contexto`
/// dice qué se intentaba, sin detalle técnico (`"No se pudo enviar a la nube"`).
pub fn mensaje_tarea_interrumpida<E: std::fmt::Display>(contexto: &str, error: E) -> String {
    log::error!("{contexto}: {error}");
    format!("{contexto}, intente de nuevo")
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_fecha_se_escribe_en_espanol() {
        let dia = |t: &str| t.parse::<chrono::NaiveDate>().unwrap();
        assert_eq!(super::fecha_larga(dia("2026-10-06")), "martes 6 de octubre");
        assert_eq!(super::fecha_larga(dia("2026-03-01")), "domingo 1 de marzo");
    }

    #[test]
    fn mensaje_vencimiento_praind_cuenta_dias() {
        let hoy = chrono::NaiveDate::from_ymd_opt(2026, 9, 12).unwrap();
        let en = |d| chrono::NaiveDate::from_ymd_opt(2026, 9, d).unwrap();
        assert_eq!(
            super::mensaje_vencimiento_praind(en(12), hoy),
            "PRAIND vence hoy (12-09-2026)"
        );
        assert_eq!(
            super::mensaje_vencimiento_praind(en(13), hoy),
            "PRAIND vence mañana (13-09-2026)"
        );
        assert_eq!(
            super::mensaje_vencimiento_praind(en(15), hoy),
            "PRAIND vence en 3 días (15-09-2026)"
        );
    }

    use super::*;
    use crate::database::error::DatabaseError;

    #[test]
    fn los_errores_tecnicos_no_exponen_detalles_en_la_tui() {
        let empresa =
            EmpresaServiceError::Database(DatabaseError::FechaCorrupta("detalle interno".into()));
        let usuario =
            UsuarioServiceError::Database(DatabaseError::FechaCorrupta("detalle interno".into()));

        assert_eq!(mensaje_empresa(empresa), "No se pudo guardar la empresa");
        assert_eq!(mensaje_usuario(usuario), "No se pudo guardar el usuario");
    }

    #[test]
    fn un_fallo_de_sqlite_en_el_login_no_filtra_el_mensaje_crudo() {
        let error = AutenticacionError::Database(DatabaseError::FechaCorrupta(
            "Error de SQLite: detalle interno".into(),
        ));
        assert_eq!(
            mensaje_autenticacion(error),
            "No se pudo iniciar sesión, intente de nuevo"
        );
        assert_eq!(
            mensaje_autenticacion(AutenticacionError::HashInvalido),
            "No se pudo iniciar sesión, intente de nuevo"
        );
    }

    #[test]
    fn credenciales_invalidas_y_usuario_inactivo_conservan_su_mensaje() {
        assert_eq!(
            mensaje_autenticacion(AutenticacionError::CredencialesInvalidas),
            "Credenciales inválidas"
        );
        assert_eq!(
            mensaje_autenticacion(AutenticacionError::UsuarioInactivo),
            "Usuario inactivo"
        );
    }

    #[test]
    fn los_errores_semanticos_conservan_mensajes_accionables() {
        assert_eq!(
            mensaje_contratista(ContratistaServiceError::CedulaDuplicada),
            "Ya existe un contratista con esa cédula"
        );
        assert_eq!(
            mensaje_salida(RegistroIngresoServiceError::RelojRetrocedido),
            "Revise la fecha y hora del equipo antes de continuar"
        );
    }

    #[test]
    fn las_denegaciones_de_ingreso_distinguen_el_motivo() {
        assert_eq!(
            mensaje_ingreso(RegistroIngresoServiceError::AccesoDenegado(
                MotivoDenegacion::SinAcceso,
            )),
            "No tiene acceso autorizado"
        );
        assert_eq!(
            mensaje_ingreso(RegistroIngresoServiceError::AccesoDenegado(
                MotivoDenegacion::PraindNoRegistrado,
            )),
            "PRAIND sin fecha registrada"
        );
    }

    #[test]
    fn los_errores_tecnicos_de_personal_kof_no_exponen_detalles() {
        let encargado = EncargadoRutaServiceError::Database(DatabaseError::FechaCorrupta(
            "detalle interno".into(),
        ));

        assert_eq!(
            mensaje_encargado_ruta(encargado),
            "No se pudo guardar el Personal KOF"
        );
    }

    #[test]
    fn los_mensajes_de_proveedores_conservan_su_motivo() {
        assert_eq!(
            mensaje_empresa_proveedor(EmpresaProveedorServiceError::NombreDuplicado),
            "El nombre de la empresa ya existe"
        );
        assert_eq!(
            mensaje_ingreso_proveedor(IngresoProveedorServiceError::GafeteOcupado),
            "Gafete asignado a otra persona"
        );
        assert_eq!(
            mensaje_ingreso_proveedor(IngresoProveedorServiceError::OperadorNoAutorizado),
            "La sesión que registra el movimiento no existe o está inactiva"
        );
    }

    #[test]
    fn los_errores_tecnicos_de_proveedores_no_exponen_detalles() {
        let empresa = EmpresaProveedorServiceError::Database(DatabaseError::FechaCorrupta(
            "detalle interno".into(),
        ));
        let ingreso = IngresoProveedorServiceError::Database(DatabaseError::FechaCorrupta(
            "detalle interno".into(),
        ));

        assert_eq!(
            mensaje_empresa_proveedor(empresa),
            "No se pudo guardar la empresa"
        );
        assert_eq!(
            mensaje_ingreso_proveedor(ingreso),
            "No se pudo registrar el movimiento"
        );
    }

    /// Mismo texto que ya mostraba escritorio (`desktop/src/api/ingresos.ts`,
    /// `mensajeMotivoDenegacion`) antes de esta función -- ver el
    /// doc-comment de `mensaje_bloqueo_ingreso` sobre por qué se eligió esa
    /// redacción como canónica.
    #[test]
    fn mensaje_bloqueo_ingreso_usa_la_redaccion_estructurada_de_escritorio() {
        use crate::services::registro_ingreso_service::BloqueoIngreso;

        assert_eq!(
            mensaje_bloqueo_ingreso(&BloqueoIngreso::IngresoActivo),
            "El contratista ya tiene un ingreso activo."
        );
        assert_eq!(
            mensaje_bloqueo_ingreso(&BloqueoIngreso::AdentroPorOtraVia {
                via: ViaIngreso::Proveedor
            }),
            "Esta persona ya está adentro como proveedor — registre primero esa salida"
        );
        assert_eq!(
            mensaje_bloqueo_ingreso(&BloqueoIngreso::AccesoDenegado {
                motivo: MotivoDenegacion::EmpresaInactiva
            }),
            "Acceso denegado · la empresa está inactiva"
        );
    }

    #[test]
    fn el_aviso_de_permanencia_va_en_singular_o_plural() {
        assert_eq!(mensaje_permanencia_aviso(1), "1 lleva más de 12 h adentro");
        assert_eq!(mensaje_permanencia_aviso(3), "3 llevan más de 12 h adentro");
        assert_eq!(
            mensaje_permanencia_critica(1),
            "1 lleva más de 14 h adentro"
        );
        assert_eq!(
            mensaje_permanencia_critica(2),
            "2 llevan más de 14 h adentro"
        );
    }

    #[test]
    fn un_error_generico_no_filtra_el_detalle_tecnico() {
        let texto = mensaje_generico("Error de SQLite: file is not a database");
        assert_eq!(texto, MENSAJE_ERROR_INESPERADO);
        assert!(!texto.contains("SQLite"));
    }

    #[test]
    fn un_error_de_archivo_dice_que_hacer_sin_el_detalle_del_sistema() {
        let texto = mensaje_archivo("Acceso denegado. (os error 5)");
        assert!(texto.starts_with("No se pudo guardar el archivo"));
        assert!(!texto.contains("os error"));
    }

    #[test]
    fn una_tarea_interrumpida_conserva_el_contexto_y_no_el_detalle() {
        let texto =
            mensaje_tarea_interrumpida("No se pudo enviar a la nube", "panicked at src/x.rs");
        assert_eq!(texto, "No se pudo enviar a la nube, intente de nuevo");
    }
}
