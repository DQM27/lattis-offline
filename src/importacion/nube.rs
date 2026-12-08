//! Primera carga desde la versión en línea (Supabase).
//!
//! Lee una carpeta con una tabla por archivo (`<tabla>.jsonl`, una fila JSON
//! por línea, tal como sale de `row_to_json` en Postgres) y la escribe en la
//! base local en **una sola transacción**: entra todo o no entra nada. Sólo
//! corre sobre una base sin datos operativos (a lo sumo, los usuarios del
//! primer arranque), así que nunca mezcla datos.
//!
//! Cada registro guarda su identificador de la nube en `uuid`, y las
//! relaciones (empresa de un contratista, contratista de un ingreso, Personal
//! KOF de un préstamo) se reconstruyen con esos identificadores.
//!
//! Lo que no se trae: citas, rutas y visitas (no existen en esta versión) y
//! las fotos del carné PRAIND (viven en el almacenamiento de la nube).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Map, Value};

use crate::database::error::DatabaseError;
use crate::services::password::{generar_clave_temporal, generar_hash};
use crate::tiempo::{parsear_utc, serializar_utc};

/// Las tablas que hacen falta, en el orden en que se cargan.
pub const TABLAS: [&str; 10] = [
    "empresas",
    "empresas_proveedor",
    "usuarios",
    "contratistas",
    "gafetes",
    "encargados_ruta",
    "ingresos",
    "ingresos_proveedor",
    "ingresos_correo",
    "prestamos_gafete_provisional",
];

/// Usuario al que quedan los movimientos cuyo oficial no está entre los
/// usuarios de la nube (su nombre se conserva tal cual en cada movimiento).
pub const CEDULA_USUARIO_IMPORTADO: &str = "IMPORTADO-NUBE";
const NOMBRE_USUARIO_IMPORTADO: &str = "IMPORTADO DE LA NUBE";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ResumenImportacion {
    pub empresas: usize,
    pub empresas_proveedor: usize,
    pub usuarios: usize,
    pub contratistas: usize,
    /// De los contratistas, cuántos traen la marca "sin acceso".
    pub contratistas_sin_acceso: usize,
    pub gafetes: usize,
    pub personal_kof: usize,
    pub ingresos: usize,
    /// De los ingresos, cuántos siguen abiertos (la persona figura adentro).
    pub ingresos_abiertos: usize,
    pub ingresos_proveedor: usize,
    pub ingresos_correo: usize,
    pub prestamos_kof: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportacionError {
    #[error("Sólo Root puede importar datos")]
    OperacionNoAutorizada,
    #[error("Falta el archivo {}", .0.display())]
    ArchivoFaltante(PathBuf),
    #[error("No se pudo leer {}: {detalle}", archivo.display())]
    Lectura { archivo: PathBuf, detalle: String },
    #[error("{tabla}, fila {fila}: {detalle}")]
    Dato {
        tabla: &'static str,
        fila: usize,
        detalle: String,
    },
    #[error(
        "La base ya tiene datos ({0}). La importación sólo se hace sobre una base nueva, \
         para no mezclar."
    )]
    BaseConDatos(String),
    #[error("No se pudo escribir en la base: {0}")]
    Database(#[from] DatabaseError),
}

impl From<rusqlite::Error> for ImportacionError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(DatabaseError::from(error))
    }
}

type Fila = Map<String, Value>;

/// Una tabla leída, con su nombre para los mensajes de error.
struct Tabla {
    nombre: &'static str,
    filas: Vec<Fila>,
}

impl Tabla {
    fn leer(carpeta: &Path, nombre: &'static str) -> Result<Self, ImportacionError> {
        let archivo = carpeta.join(format!("{nombre}.jsonl"));
        if !archivo.is_file() {
            return Err(ImportacionError::ArchivoFaltante(archivo));
        }
        let texto = fs::read_to_string(&archivo).map_err(|error| ImportacionError::Lectura {
            archivo: archivo.clone(),
            detalle: error.to_string(),
        })?;
        let mut filas = Vec::new();
        for (indice, linea) in texto.lines().enumerate() {
            if linea.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Value>(linea) {
                Ok(Value::Object(fila)) => filas.push(fila),
                Ok(_) => {
                    return Err(ImportacionError::Dato {
                        tabla: nombre,
                        fila: indice + 1,
                        detalle: "no es un objeto JSON".into(),
                    });
                }
                Err(error) => {
                    return Err(ImportacionError::Dato {
                        tabla: nombre,
                        fila: indice + 1,
                        detalle: error.to_string(),
                    });
                }
            }
        }
        Ok(Self { nombre, filas })
    }

    fn error(&self, fila: usize, detalle: impl Into<String>) -> ImportacionError {
        ImportacionError::Dato {
            tabla: self.nombre,
            fila: fila + 1,
            detalle: detalle.into(),
        }
    }

    fn texto(&self, indice: usize, campo: &str) -> Result<String, ImportacionError> {
        self.texto_opcional(indice, campo)?
            .ok_or_else(|| self.error(indice, format!("falta «{campo}»")))
    }

    fn texto_opcional(
        &self,
        indice: usize,
        campo: &str,
    ) -> Result<Option<String>, ImportacionError> {
        match self.filas[indice].get(campo) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(valor)) => Ok(Some(valor.clone())),
            Some(otro) => Err(self.error(indice, format!("«{campo}» no es texto: {otro}"))),
        }
    }

    fn booleano(&self, indice: usize, campo: &str) -> Result<bool, ImportacionError> {
        match self.filas[indice].get(campo) {
            Some(Value::Bool(valor)) => Ok(*valor),
            _ => Err(self.error(indice, format!("«{campo}» no es verdadero/falso"))),
        }
    }

    fn entero_opcional(&self, indice: usize, campo: &str) -> Result<Option<i64>, ImportacionError> {
        match self.filas[indice].get(campo) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Number(numero)) => numero
                .as_i64()
                .map(Some)
                .ok_or_else(|| self.error(indice, format!("«{campo}» no es un entero"))),
            Some(otro) => Err(self.error(indice, format!("«{campo}» no es un número: {otro}"))),
        }
    }

    fn entero(&self, indice: usize, campo: &str) -> Result<i64, ImportacionError> {
        self.entero_opcional(indice, campo)?
            .ok_or_else(|| self.error(indice, format!("falta «{campo}»")))
    }

    /// Una marca de tiempo de la nube, en el formato UTC de la base local.
    fn instante_opcional(
        &self,
        indice: usize,
        campo: &str,
    ) -> Result<Option<String>, ImportacionError> {
        self.texto_opcional(indice, campo)?
            .map(|texto| {
                parsear_utc(&texto)
                    .map(serializar_utc)
                    .map_err(|error| self.error(indice, format!("«{campo}» ({texto}): {error}")))
            })
            .transpose()
    }

    fn instante(&self, indice: usize, campo: &str) -> Result<String, ImportacionError> {
        self.instante_opcional(indice, campo)?
            .ok_or_else(|| self.error(indice, format!("falta «{campo}»")))
    }

    /// El id local que corresponde a un identificador de la nube.
    fn referencia(
        &self,
        indice: usize,
        campo: &str,
        mapa: &HashMap<String, i64>,
    ) -> Result<i64, ImportacionError> {
        let uuid = self.texto(indice, campo)?;
        mapa.get(&uuid)
            .copied()
            .ok_or_else(|| self.error(indice, format!("«{campo}» apunta a {uuid}, que no existe")))
    }
}

/// Los usuarios locales por nombre (sin distinguir mayúsculas), para ligar
/// cada movimiento a quien lo registró. Un nombre desconocido cae en
/// [`CEDULA_USUARIO_IMPORTADO`], que se crea la primera vez que hace falta.
struct Usuarios {
    por_nombre: HashMap<String, i64>,
    importado: Option<i64>,
}

impl Usuarios {
    fn clave(nombre: &str) -> String {
        nombre.trim().to_uppercase()
    }

    fn id(&self, nombre: &str) -> Option<i64> {
        self.por_nombre.get(&Self::clave(nombre)).copied()
    }

    fn id_o_importado(
        &mut self,
        transaction: &Transaction<'_>,
        nombre: &str,
    ) -> Result<i64, ImportacionError> {
        if let Some(id) = self.id(nombre) {
            return Ok(id);
        }
        if let Some(id) = self.importado {
            return Ok(id);
        }
        transaction.execute(
            "INSERT INTO usuarios (cedula, nombre, password_hash, rol, activo)
             VALUES (?1, ?2, ?3, 'OPERADOR', 0)",
            params![
                CEDULA_USUARIO_IMPORTADO,
                NOMBRE_USUARIO_IMPORTADO,
                hash_inutilizable()?
            ],
        )?;
        let id = transaction.last_insert_rowid();
        self.importado = Some(id);
        Ok(id)
    }
}

/// Un hash válido de una clave que nadie conoce: el usuario no puede entrar
/// hasta que Root le dé una clave temporal.
fn hash_inutilizable() -> Result<String, ImportacionError> {
    generar_hash(&generar_clave_temporal()).map_err(|error| {
        ImportacionError::Database(DatabaseError::FechaCorrupta(format!(
            "no se pudo generar la clave de un usuario importado: {error}"
        )))
    })
}

/// Qué tiene ya la base, para no importar encima de datos.
fn datos_existentes(connection: &Connection) -> Result<Vec<String>, ImportacionError> {
    let mut encontrados = Vec::new();
    for (tabla, etiqueta) in [
        ("empresas", "empresas"),
        ("empresas_proveedor", "empresas proveedoras"),
        ("contratistas", "contratistas"),
        ("gafetes", "gafetes"),
        ("encargados_ruta", "Personal KOF"),
        ("registro_ingresos", "ingresos"),
        ("registro_ingresos_proveedor", "ingresos de proveedores"),
        ("registro_ingresos_correo", "ingresos por correo"),
        ("prestamos_gafete_provisional", "préstamos KOF"),
    ] {
        let cantidad: i64 =
            connection.query_row(&format!("SELECT COUNT(*) FROM {tabla}"), [], |fila| {
                fila.get(0)
            })?;
        if cantidad > 0 {
            encontrados.push(format!("{cantidad} {etiqueta}"));
        }
    }
    Ok(encontrados)
}

/// ¿La base está lista para importar (sin datos operativos)?
pub fn base_lista_para_importar(connection: &Connection) -> Result<bool, ImportacionError> {
    Ok(datos_existentes(connection)?.is_empty())
}

/// Importa la carpeta completa. `ahora` sólo se usa para los mensajes de
/// registro; las fechas de cada movimiento son las de la nube.
pub fn importar(
    connection: &Connection,
    carpeta: &Path,
    ahora: DateTime<Utc>,
) -> Result<ResumenImportacion, ImportacionError> {
    // Primero se lee y valida el formato de todo, antes de tocar la base.
    let mut tablas = HashMap::new();
    for nombre in TABLAS {
        tablas.insert(nombre, Tabla::leer(carpeta, nombre)?);
    }
    let tabla = |nombre: &str| &tablas[nombre];

    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
    let existentes = datos_existentes(&transaction)?;
    if !existentes.is_empty() {
        return Err(ImportacionError::BaseConDatos(existentes.join(", ")));
    }
    let mut resumen = ResumenImportacion::default();

    let empresas = importar_empresas(&transaction, tabla("empresas"), &mut resumen)?;
    let empresas_proveedor =
        importar_empresas_proveedor(&transaction, tabla("empresas_proveedor"), &mut resumen)?;
    let mut usuarios = importar_usuarios(&transaction, tabla("usuarios"), &mut resumen)?;
    let contratistas =
        importar_contratistas(&transaction, tabla("contratistas"), &empresas, &mut resumen)?;
    importar_gafetes(&transaction, tabla("gafetes"), &contratistas, &mut resumen)?;
    let encargados = importar_encargados(&transaction, tabla("encargados_ruta"), &mut resumen)?;
    importar_ingresos(
        &transaction,
        tabla("ingresos"),
        &contratistas,
        &mut usuarios,
        &mut resumen,
    )?;
    importar_ingresos_proveedor(
        &transaction,
        tabla("ingresos_proveedor"),
        &empresas_proveedor,
        &mut usuarios,
        &mut resumen,
    )?;
    importar_ingresos_correo(
        &transaction,
        tabla("ingresos_correo"),
        &mut usuarios,
        &mut resumen,
    )?;
    importar_prestamos(
        &transaction,
        tabla("prestamos_gafete_provisional"),
        &encargados,
        &mut usuarios,
        &mut resumen,
    )?;

    transaction.commit()?;
    log::info!(
        "importación desde la nube terminada ({}): {resumen:?}",
        serializar_utc(ahora)
    );
    Ok(resumen)
}

fn importar_empresas(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    resumen: &mut ResumenImportacion,
) -> Result<HashMap<String, i64>, ImportacionError> {
    let mut mapa = HashMap::new();
    let mut insertar =
        transaction.prepare("INSERT INTO empresas (nombre, activo, uuid) VALUES (?1, ?2, ?3)")?;
    for indice in 0..tabla.filas.len() {
        let uuid = tabla.texto(indice, "id")?;
        insertar.execute(params![
            tabla.texto(indice, "nombre")?,
            i64::from(tabla.booleano(indice, "activa")?),
            uuid
        ])?;
        mapa.insert(uuid, transaction.last_insert_rowid());
    }
    resumen.empresas = mapa.len();
    Ok(mapa)
}

fn importar_empresas_proveedor(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    resumen: &mut ResumenImportacion,
) -> Result<HashMap<String, i64>, ImportacionError> {
    let mut mapa = HashMap::new();
    let mut insertar = transaction.prepare(
        "INSERT INTO empresas_proveedor (nombre, activo, uuid, fusionada_en)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for indice in 0..tabla.filas.len() {
        let uuid = tabla.texto(indice, "id")?;
        insertar.execute(params![
            tabla.texto(indice, "nombre")?,
            i64::from(tabla.booleano(indice, "activa")?),
            uuid,
            // El `uuid` de la empresa en la que se fusionó (igual que acá).
            tabla.texto_opcional(indice, "fusionada_en")?
        ])?;
        mapa.insert(uuid, transaction.last_insert_rowid());
    }
    resumen.empresas_proveedor = mapa.len();
    Ok(mapa)
}

/// Los usuarios entran sin su clave (no se migran contraseñas): Root les da
/// una temporal desde Usuarios. Si la cédula ya existe en esta base (por
/// ejemplo, el Root del primer arranque), se usa ese usuario.
fn importar_usuarios(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    resumen: &mut ResumenImportacion,
) -> Result<Usuarios, ImportacionError> {
    let mut por_nombre = HashMap::new();
    {
        let mut locales = transaction.prepare("SELECT id, nombre FROM usuarios")?;
        let filas = locales.query_map([], |fila| {
            Ok((fila.get::<_, i64>(0)?, fila.get::<_, String>(1)?))
        })?;
        for fila in filas {
            let (id, nombre) = fila?;
            por_nombre.insert(Usuarios::clave(&nombre), id);
        }
    }
    let mut insertar = transaction.prepare(
        "INSERT INTO usuarios (cedula, nombre, password_hash, rol, activo, uuid)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for indice in 0..tabla.filas.len() {
        let cedula = tabla.texto(indice, "cedula")?;
        let nombre = tabla.texto(indice, "nombre")?;
        let existente: Option<i64> = transaction
            .query_row(
                "SELECT id FROM usuarios WHERE cedula = ?1",
                [&cedula],
                |fila| fila.get(0),
            )
            .optional()?;
        let id = if let Some(id) = existente {
            id
        } else {
            let rol = tabla.texto(indice, "rol")?;
            if !matches!(rol.as_str(), "ROOT" | "ADMINISTRADOR" | "OPERADOR") {
                return Err(tabla.error(indice, format!("rol desconocido: {rol}")));
            }
            insertar.execute(params![
                cedula,
                nombre,
                hash_inutilizable()?,
                rol,
                i64::from(tabla.booleano(indice, "activo")?),
                tabla.texto(indice, "id")?
            ])?;
            resumen.usuarios += 1;
            transaction.last_insert_rowid()
        };
        por_nombre.entry(Usuarios::clave(&nombre)).or_insert(id);
    }
    Ok(Usuarios {
        por_nombre,
        importado: None,
    })
}

/// Lo que se recuerda de cada contratista para sus ingresos.
struct ContratistaImportado {
    id: i64,
    empresa_id: i64,
    es_personal_ruta: bool,
}

fn importar_contratistas(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    empresas: &HashMap<String, i64>,
    resumen: &mut ResumenImportacion,
) -> Result<HashMap<String, ContratistaImportado>, ImportacionError> {
    let mut mapa = HashMap::new();
    let mut insertar = transaction.prepare(
        "INSERT INTO contratistas (
            cedula, nombre, empresa_id, tipo_ingreso, fecha_vencimiento_praind,
            es_personal_ruta, tiene_acceso, uuid
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for indice in 0..tabla.filas.len() {
        let uuid = tabla.texto(indice, "id")?;
        let empresa_id = tabla.referencia(indice, "empresa_id", empresas)?;
        let es_personal_ruta = tabla.booleano(indice, "es_personal_ruta")?;
        // En la nube, "activo" era el mismo interruptor del acceso.
        let tiene_acceso = tabla.booleano(indice, "activo")?;
        insertar.execute(params![
            tabla.texto(indice, "identificacion")?,
            tabla.texto(indice, "nombre")?,
            empresa_id,
            tabla.texto(indice, "tipo_ingreso")?,
            tabla.texto_opcional(indice, "fecha_vencimiento_praind")?,
            i64::from(es_personal_ruta),
            i64::from(tiene_acceso),
            uuid
        ])?;
        if !tiene_acceso {
            resumen.contratistas_sin_acceso += 1;
        }
        mapa.insert(
            uuid,
            ContratistaImportado {
                id: transaction.last_insert_rowid(),
                empresa_id,
                es_personal_ruta,
            },
        );
    }
    resumen.contratistas = mapa.len();
    Ok(mapa)
}

fn importar_gafetes(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    contratistas: &HashMap<String, ContratistaImportado>,
    resumen: &mut ResumenImportacion,
) -> Result<(), ImportacionError> {
    let mut insertar = transaction.prepare(
        "INSERT INTO gafetes (numero, tipo, estado, contratista_portador_id, uuid)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for indice in 0..tabla.filas.len() {
        let estado = tabla.texto(indice, "estado")?;
        // Sólo un gafete perdido puede tener responsable.
        let portador = if estado == "PERDIDO" {
            tabla
                .texto_opcional(indice, "contratista_portador_id")?
                .and_then(|uuid| contratistas.get(&uuid).map(|contratista| contratista.id))
        } else {
            None
        };
        insertar.execute(params![
            tabla.entero(indice, "numero")?,
            tabla.texto(indice, "tipo")?,
            estado,
            portador,
            tabla.texto(indice, "id")?
        ])?;
        resumen.gafetes += 1;
    }
    Ok(())
}

fn importar_encargados(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    resumen: &mut ResumenImportacion,
) -> Result<HashMap<String, i64>, ImportacionError> {
    let mut mapa = HashMap::new();
    let mut insertar = transaction.prepare(
        "INSERT INTO encargados_ruta (codigo_empleado, nombre, cedula, activo, uuid)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for indice in 0..tabla.filas.len() {
        let uuid = tabla.texto(indice, "id")?;
        insertar.execute(params![
            tabla.texto(indice, "codigo_empleado")?,
            tabla.texto(indice, "nombre")?,
            tabla.texto_opcional(indice, "cedula")?,
            i64::from(tabla.booleano(indice, "activo")?),
            uuid
        ])?;
        mapa.insert(uuid, transaction.last_insert_rowid());
    }
    resumen.personal_kof = mapa.len();
    Ok(mapa)
}

/// Resultado de acceso de un ingreso: el de la nube si es una combinación
/// válida; si no, se marca como reconstruido.
fn resultado_acceso(
    resultado: Option<&str>,
    motivo: Option<&str>,
    version: Option<i64>,
) -> (&'static str, Option<&'static str>, i64) {
    match (resultado, motivo, version) {
        (Some("PERMITIDO"), None, Some(version)) if version > 0 => ("PERMITIDO", None, version),
        (Some("PERMITIDO_CON_ADVERTENCIA"), Some("PRAIND_PROXIMO_VENCER"), Some(version))
            if version > 0 =>
        {
            (
                "PERMITIDO_CON_ADVERTENCIA",
                Some("PRAIND_PROXIMO_VENCER"),
                version,
            )
        }
        _ => ("MIGRADO", Some("DATOS_RECONSTRUIDOS"), 0),
    }
}

fn importar_ingresos(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    contratistas: &HashMap<String, ContratistaImportado>,
    usuarios: &mut Usuarios,
    resumen: &mut ResumenImportacion,
) -> Result<(), ImportacionError> {
    let mut insertar = transaction.prepare(
        "INSERT INTO registro_ingresos (
            contratista_id, empresa_id, fecha_hora_ingreso, medio_ingreso, tipo_ingreso,
            gafete_numero, usuario_ingreso_id, fecha_hora_salida, usuario_salida_id,
            contratista_cedula, contratista_nombre, empresa_nombre, usuario_ingreso_nombre,
            usuario_salida_nombre, fecha_vencimiento_praind, es_personal_ruta, tiene_acceso,
            resultado_acceso, motivo_resultado, reglas_version, empresa_activa_snapshot,
            uuid, placa
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, NULL, ?15, 1,
            ?16, ?17, ?18, ?19, ?20, ?21
         )",
    )?;
    for indice in 0..tabla.filas.len() {
        let contratista_uuid = tabla.texto(indice, "contratista_id")?;
        let contratista = contratistas.get(&contratista_uuid).ok_or_else(|| {
            tabla.error(
                indice,
                format!("contratista {contratista_uuid} desconocido"),
            )
        })?;
        let usuario_entrada = tabla.texto(indice, "usuario_entrada_nombre")?;
        let usuario_salida = tabla.texto_opcional(indice, "usuario_salida_nombre")?;
        let salida = tabla.instante_opcional(indice, "hora_salida")?;
        let medio = tabla.texto(indice, "medio_ingreso")?;
        let placa = tabla
            .texto_opcional(indice, "placa")?
            .filter(|_| medio == "VEHICULO");
        let resultado = tabla.texto_opcional(indice, "resultado_acceso")?;
        let motivo = tabla.texto_opcional(indice, "motivo_resultado")?;
        let (resultado, motivo, version) = resultado_acceso(
            resultado.as_deref(),
            motivo.as_deref(),
            tabla.entero_opcional(indice, "reglas_version")?,
        );
        let empresa_activa = match tabla.filas[indice].get("empresa_activa_snapshot") {
            Some(Value::Bool(false)) => 0,
            _ => 1,
        };
        let id_entrada = usuarios.id_o_importado(transaction, &usuario_entrada)?;
        let id_salida = usuario_salida
            .as_deref()
            .and_then(|nombre| usuarios.id(nombre));
        if salida.is_none() {
            resumen.ingresos_abiertos += 1;
        }
        insertar.execute(params![
            contratista.id,
            contratista.empresa_id,
            tabla.instante(indice, "hora_entrada")?,
            medio,
            tabla.texto(indice, "tipo_ingreso")?,
            tabla.entero_opcional(indice, "gafete_numero")?,
            id_entrada,
            salida,
            id_salida,
            tabla.texto(indice, "contratista_cedula")?,
            tabla.texto(indice, "contratista_nombre")?,
            tabla
                .texto_opcional(indice, "empresa_nombre")?
                .unwrap_or_default(),
            usuario_entrada,
            usuario_salida,
            i64::from(contratista.es_personal_ruta),
            resultado,
            motivo,
            version,
            empresa_activa,
            tabla.texto(indice, "id")?,
            placa
        ])?;
        resumen.ingresos += 1;
    }
    Ok(())
}

fn importar_ingresos_proveedor(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    empresas: &HashMap<String, i64>,
    usuarios: &mut Usuarios,
    resumen: &mut ResumenImportacion,
) -> Result<(), ImportacionError> {
    let mut insertar = transaction.prepare(
        "INSERT INTO registro_ingresos_proveedor (
            cedula, nombre, empresa_id, empresa_nombre, placa, gafete_numero,
            fecha_hora_ingreso, usuario_ingreso_id, usuario_ingreso_nombre,
            fecha_hora_salida, usuario_salida_id, usuario_salida_nombre, uuid
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for indice in 0..tabla.filas.len() {
        let usuario_entrada = tabla.texto(indice, "usuario_entrada_nombre")?;
        let usuario_salida = tabla.texto_opcional(indice, "usuario_salida_nombre")?;
        let id_entrada = usuarios.id_o_importado(transaction, &usuario_entrada)?;
        let id_salida = usuario_salida
            .as_deref()
            .and_then(|nombre| usuarios.id(nombre));
        insertar.execute(params![
            tabla.texto(indice, "cedula")?,
            tabla.texto(indice, "nombre")?,
            tabla.referencia(indice, "empresa_id", empresas)?,
            tabla.texto(indice, "empresa_nombre")?,
            tabla.texto_opcional(indice, "placa")?,
            tabla.entero(indice, "gafete_numero")?,
            tabla.instante(indice, "hora_entrada")?,
            id_entrada,
            usuario_entrada,
            tabla.instante_opcional(indice, "hora_salida")?,
            id_salida,
            usuario_salida,
            tabla.texto(indice, "id")?
        ])?;
        resumen.ingresos_proveedor += 1;
    }
    Ok(())
}

fn importar_ingresos_correo(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    usuarios: &mut Usuarios,
    resumen: &mut ResumenImportacion,
) -> Result<(), ImportacionError> {
    let mut insertar = transaction.prepare(
        "INSERT INTO registro_ingresos_correo (
            cedula, nombre, motivo, placa, gafete_numero, fecha_hora_ingreso,
            usuario_ingreso_id, usuario_ingreso_nombre, fecha_hora_salida,
            usuario_salida_id, usuario_salida_nombre, uuid
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;
    for indice in 0..tabla.filas.len() {
        let usuario_entrada = tabla.texto(indice, "usuario_entrada_nombre")?;
        let usuario_salida = tabla.texto_opcional(indice, "usuario_salida_nombre")?;
        let id_entrada = usuarios.id_o_importado(transaction, &usuario_entrada)?;
        let id_salida = usuario_salida
            .as_deref()
            .and_then(|nombre| usuarios.id(nombre));
        insertar.execute(params![
            tabla.texto(indice, "cedula")?,
            tabla.texto(indice, "nombre")?,
            tabla.texto(indice, "motivo")?,
            tabla.texto_opcional(indice, "placa")?,
            tabla.entero(indice, "gafete_numero")?,
            tabla.instante(indice, "hora_entrada")?,
            id_entrada,
            usuario_entrada,
            tabla.instante_opcional(indice, "hora_salida")?,
            id_salida,
            usuario_salida,
            tabla.texto(indice, "id")?
        ])?;
        resumen.ingresos_correo += 1;
    }
    Ok(())
}

fn importar_prestamos(
    transaction: &Transaction<'_>,
    tabla: &Tabla,
    encargados: &HashMap<String, i64>,
    usuarios: &mut Usuarios,
    resumen: &mut ResumenImportacion,
) -> Result<(), ImportacionError> {
    let mut insertar = transaction.prepare(
        "INSERT INTO prestamos_gafete_provisional (
            encargado_id, encargado_nombre, encargado_codigo_empleado, gafete_numero,
            fecha_hora_entrega, usuario_entrega_id, usuario_entrega_nombre,
            fecha_hora_devolucion, usuario_devolucion_id, usuario_devolucion_nombre, uuid
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    for indice in 0..tabla.filas.len() {
        let usuario_entrega = tabla.texto(indice, "usuario_entrega_nombre")?;
        let usuario_devolucion = tabla.texto_opcional(indice, "usuario_devolucion_nombre")?;
        let id_entrega = usuarios.id_o_importado(transaction, &usuario_entrega)?;
        let id_devolucion = usuario_devolucion
            .as_deref()
            .and_then(|nombre| usuarios.id(nombre));
        insertar.execute(params![
            tabla.referencia(indice, "encargado_id", encargados)?,
            tabla.texto(indice, "encargado_nombre")?,
            tabla.texto(indice, "encargado_codigo_empleado")?,
            tabla.entero(indice, "gafete_numero")?,
            tabla.instante(indice, "hora_entrega")?,
            id_entrega,
            usuario_entrega,
            tabla.instante_opcional(indice, "hora_devolucion")?,
            id_devolucion,
            usuario_devolucion,
            tabla.texto(indice, "id")?
        ])?;
        resumen.prestamos_kof += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema::initialize_database;

    fn escribir(carpeta: &Path, tabla: &str, filas: &[Value]) {
        let texto: String = filas.iter().map(|fila| fila.to_string() + "\n").collect();
        fs::write(carpeta.join(format!("{tabla}.jsonl")), texto).unwrap();
    }

    /// Una carpeta mínima con una fila de cada cosa, con el formato real de
    /// la nube (fechas `+00:00`, booleanos, ids uuid).
    #[allow(clippy::too_many_lines)] // Datos de ejemplo, una tabla tras otra.
    fn carpeta_de_ejemplo() -> tempfile::TempDir {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path();
        escribir(
            ruta,
            "empresas",
            &[serde_json::json!({
                "id": "e1", "nombre": "ACME", "activa": true
            })],
        );
        escribir(
            ruta,
            "empresas_proveedor",
            &[serde_json::json!({
                "id": "p1", "nombre": "PROVEEDORA", "activa": true, "fusionada_en": null
            })],
        );
        escribir(
            ruta,
            "usuarios",
            &[serde_json::json!({
                "id": "u1", "cedula": "111", "nombre": "Oficial Uno", "rol": "OPERADOR", "activo": true
            })],
        );
        escribir(
            ruta,
            "contratistas",
            &[
                serde_json::json!({
                    "id": "c1", "identificacion": "100100100", "nombre": "ANA", "empresa_id": "e1",
                    "tipo_ingreso": "PRAIND", "fecha_vencimiento_praind": "2027-01-01",
                    "es_personal_ruta": false, "activo": true
                }),
                serde_json::json!({
                    "id": "c2", "identificacion": "200200200", "nombre": "LUIS", "empresa_id": "e1",
                    "tipo_ingreso": "SWAT", "fecha_vencimiento_praind": null,
                    "es_personal_ruta": true, "activo": false
                }),
            ],
        );
        escribir(
            ruta,
            "gafetes",
            &[serde_json::json!({
                "id": "g1", "numero": 3, "tipo": "CONTRATISTA", "estado": "PERDIDO",
                "contratista_portador_id": "c1"
            })],
        );
        escribir(
            ruta,
            "encargados_ruta",
            &[serde_json::json!({
                "id": "k1", "codigo_empleado": "12345", "nombre": "PEDRO", "cedula": null, "activo": true
            })],
        );
        escribir(
            ruta,
            "ingresos",
            &[
                serde_json::json!({
                    "id": "i1", "contratista_id": "c1", "contratista_cedula": "100100100",
                    "contratista_nombre": "ANA", "empresa_nombre": "ACME VIEJA",
                    "hora_entrada": "2026-10-01T12:00:00+00:00", "hora_salida": "2026-10-01T20:00:00+00:00",
                    "usuario_entrada_nombre": "OFICIAL UNO", "usuario_salida_nombre": "Alguien Sin Usuario",
                    "tipo_ingreso": "PRAIND", "medio_ingreso": "VEHICULO", "placa": "ABC123",
                    "gafete_numero": 3, "resultado_acceso": "PERMITIDO", "motivo_resultado": null,
                    "reglas_version": 2, "empresa_activa_snapshot": true
                }),
                serde_json::json!({
                    "id": "i2", "contratista_id": "c2", "contratista_cedula": "200200200",
                    "contratista_nombre": "LUIS", "empresa_nombre": "ACME",
                    "hora_entrada": "2026-10-02T12:00:00+00:00", "hora_salida": null,
                    "usuario_entrada_nombre": "Alguien Sin Usuario", "usuario_salida_nombre": null,
                    "tipo_ingreso": "SWAT", "medio_ingreso": "CAMINANDO", "placa": null,
                    "gafete_numero": null, "resultado_acceso": "RARO", "motivo_resultado": null,
                    "reglas_version": 2, "empresa_activa_snapshot": true
                }),
            ],
        );
        escribir(
            ruta,
            "ingresos_proveedor",
            &[serde_json::json!({
                "id": "ip1", "cedula": "300300300", "nombre": "PROV", "empresa_id": "p1",
                "empresa_nombre": "PROVEEDORA", "placa": null, "gafete_numero": 1,
                "hora_entrada": "2026-10-03T12:00:00+00:00", "hora_salida": "2026-10-03T13:00:00+00:00",
                "usuario_entrada_nombre": "Oficial Uno", "usuario_salida_nombre": "Oficial Uno"
            })],
        );
        escribir(
            ruta,
            "ingresos_correo",
            &[serde_json::json!({
                "id": "ic1", "cedula": "400400400", "nombre": "VISITA", "motivo": "Entrevista",
                "placa": null, "gafete_numero": 2, "hora_entrada": "2026-10-04T12:00:00+00:00",
                "hora_salida": "2026-10-04T13:00:00+00:00", "usuario_entrada_nombre": "Oficial Uno",
                "usuario_salida_nombre": "Oficial Uno"
            })],
        );
        escribir(
            ruta,
            "prestamos_gafete_provisional",
            &[serde_json::json!({
                "id": "pk1", "encargado_id": "k1", "encargado_nombre": "PEDRO",
                "encargado_codigo_empleado": "12345", "gafete_numero": 1,
                "hora_entrega": "2026-10-05T12:00:00+00:00", "hora_devolucion": null,
                "usuario_entrega_nombre": "Oficial Uno", "usuario_devolucion_nombre": null
            })],
        );
        carpeta
    }

    fn base() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();
        connection
            .execute(
                "INSERT INTO usuarios (cedula, nombre, password_hash, rol, activo)
                 VALUES ('R1', 'ROOT', 'hash', 'ROOT', 1)",
                [],
            )
            .unwrap();
        connection
    }

    fn contar(connection: &Connection, sql: &str) -> i64 {
        connection.query_row(sql, [], |fila| fila.get(0)).unwrap()
    }

    #[test]
    fn importa_todo_y_reconstruye_las_relaciones() {
        let connection = base();
        let carpeta = carpeta_de_ejemplo();

        let resumen = importar(&connection, carpeta.path(), Utc::now()).unwrap();

        assert_eq!(
            resumen,
            ResumenImportacion {
                empresas: 1,
                empresas_proveedor: 1,
                usuarios: 1,
                contratistas: 2,
                contratistas_sin_acceso: 1,
                gafetes: 1,
                personal_kof: 1,
                ingresos: 2,
                ingresos_abiertos: 1,
                ingresos_proveedor: 1,
                ingresos_correo: 1,
                prestamos_kof: 1,
            }
        );
        // El contratista quedó con su empresa y su marca de acceso.
        assert_eq!(
            contar(
                &connection,
                "SELECT COUNT(*) FROM contratistas c JOIN empresas e ON e.id = c.empresa_id
                 WHERE e.nombre = 'ACME' AND c.cedula = '200200200' AND c.tiene_acceso = 0"
            ),
            1
        );
        // El ingreso conserva el nombre de empresa de ese momento y su placa.
        assert_eq!(
            contar(
                &connection,
                "SELECT COUNT(*) FROM registro_ingresos
                 WHERE uuid = 'i1' AND empresa_nombre = 'ACME VIEJA' AND placa = 'ABC123'
                   AND fecha_hora_ingreso = '2026-10-01T12:00:00Z'
                   AND usuario_salida_id IS NULL AND usuario_salida_nombre = 'Alguien Sin Usuario'"
            ),
            1
        );
        // Un resultado desconocido queda como reconstruido, no se inventa.
        assert_eq!(
            contar(
                &connection,
                "SELECT COUNT(*) FROM registro_ingresos WHERE uuid = 'i2' AND resultado_acceso = 'MIGRADO'"
            ),
            1
        );
        // El oficial que no era usuario queda a cargo del usuario importado, inactivo.
        assert_eq!(
            contar(
                &connection,
                &format!(
                    "SELECT COUNT(*) FROM registro_ingresos r JOIN usuarios u ON u.id = r.usuario_ingreso_id
                     WHERE r.uuid = 'i2' AND u.cedula = '{CEDULA_USUARIO_IMPORTADO}' AND u.activo = 0
                       AND r.usuario_ingreso_nombre = 'Alguien Sin Usuario'"
                )
            ),
            1
        );
        // El gafete perdido conserva a su responsable.
        assert_eq!(
            contar(
                &connection,
                "SELECT COUNT(*) FROM gafetes WHERE numero = 3 AND contratista_portador_id IS NOT NULL"
            ),
            1
        );
        assert!(!base_lista_para_importar(&connection).unwrap());
    }

    #[test]
    fn no_importa_sobre_una_base_con_datos() {
        let connection = base();
        let carpeta = carpeta_de_ejemplo();
        importar(&connection, carpeta.path(), Utc::now()).unwrap();

        assert!(matches!(
            importar(&connection, carpeta.path(), Utc::now()),
            Err(ImportacionError::BaseConDatos(_))
        ));
    }

    #[test]
    fn si_algo_falla_no_queda_nada_a_medias() {
        let connection = base();
        let carpeta = carpeta_de_ejemplo();
        // Un préstamo que apunta a un Personal KOF que no existe.
        escribir(
            carpeta.path(),
            "prestamos_gafete_provisional",
            &[serde_json::json!({
                "id": "pk1", "encargado_id": "no-existe", "encargado_nombre": "X",
                "encargado_codigo_empleado": "1", "gafete_numero": 1,
                "hora_entrega": "2026-10-05T12:00:00+00:00", "hora_devolucion": null,
                "usuario_entrega_nombre": "Oficial Uno", "usuario_devolucion_nombre": null
            })],
        );

        assert!(matches!(
            importar(&connection, carpeta.path(), Utc::now()),
            Err(ImportacionError::Dato {
                tabla: "prestamos_gafete_provisional",
                ..
            })
        ));
        assert!(base_lista_para_importar(&connection).unwrap());
        assert_eq!(contar(&connection, "SELECT COUNT(*) FROM usuarios"), 1);
    }

    #[test]
    fn avisa_que_archivo_falta() {
        let connection = base();
        let carpeta = carpeta_de_ejemplo();
        fs::remove_file(carpeta.path().join("ingresos.jsonl")).unwrap();

        assert!(matches!(
            importar(&connection, carpeta.path(), Utc::now()),
            Err(ImportacionError::ArchivoFaltante(_))
        ));
    }
}
