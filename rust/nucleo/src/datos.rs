//! Carpeta de datos y lectura/escritura de JSON: equivale a `carpeta_datos`, `jload`, `jsave` y
//! `backup` de `server.py`. Mismas rutas, mismos nombres de archivo.
use crate::jsonpy;
use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

/// Donde viven los datos de la persona en cada sistema (igual que `carpeta_datos()` de Python).
/// `BROTA_HOME` manda sobre todo (para pruebas y para el Android, que da su carpeta privada).
pub fn carpeta_datos() -> PathBuf {
    if let Some(h) = std::env::var_os("BROTA_HOME").filter(|h| !h.is_empty()) {
        return PathBuf::from(h);
    }
    carpeta_datos_en(sistema(), |k| std::env::var_os(k))
}

/// `windows`, `macos` u otro (se trata como Linux).
pub fn sistema() -> &'static str {
    std::env::consts::OS
}

/// La carpeta de datos del programa instalado en ese sistema, leyendo las variables con `var`
/// (asi se calcula con carpetas inventadas sin tocar el entorno). No mira `BROTA_HOME`.
pub fn carpeta_datos_en(sistema: &str, var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    let casa = || var("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    match sistema {
        "windows" => var("APPDATA").map(PathBuf::from).unwrap_or_else(|| var("USERPROFILE").map(PathBuf::from).unwrap_or_else(casa)).join("Brota"),
        "macos" => casa().join("Library/Application Support/Brota"),
        _ => var("XDG_DATA_HOME").filter(|x| !x.is_empty()).map(PathBuf::from).unwrap_or_else(|| casa().join(".local/share")).join("Brota"),
    }
}

/// Una carpeta de datos con sus JSON.
#[derive(Clone, Debug)]
pub struct Datos {
    pub raiz: PathBuf,
}

impl Datos {
    pub fn en(raiz: impl Into<PathBuf>) -> std::io::Result<Datos> {
        let raiz = raiz.into();
        fs::create_dir_all(&raiz)?;
        Ok(Datos { raiz })
    }

    /// La carpeta de datos de siempre de esta persona.
    pub fn estandar() -> std::io::Result<Datos> {
        Datos::en(carpeta_datos())
    }

    pub fn ruta(&self, nombre: &str) -> PathBuf {
        self.raiz.join(nombre)
    }

    /// Como `jload`, pero sin perder datos: si el archivo falta, devuelve `por_defecto`; si existe y no se
    /// puede leer (JSON roto, o con `NaN`/`Infinity`, que Python acepta y este lector no), guarda una copia del
    /// original como `<nombre>.roto-<fecha>` y devuelve error. Asi nadie lo sobrescribe sin querer.
    pub fn leer(&self, nombre: &str, por_defecto: Value) -> std::io::Result<Value> {
        let ruta = self.ruta(nombre);
        let bytes = match fs::read(&ruta) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(por_defecto),
            Err(e) => return Err(e),
        };
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) => Ok(v),
            Err(e) => {
                let mut c = ruta.clone().into_os_string();
                c.push(format!(".roto-{}", hoy()));
                let c = PathBuf::from(c);
                if !c.exists() {
                    fs::write(&c, &bytes)?;
                }
                Err(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{nombre} no se puede leer ({e}); copia del original en {}", c.display())))
            }
        }
    }

    /// Como `jsave`: escribe en `.tmp` y lo cambia de sitio, asi nunca queda un archivo a medias.
    pub fn guardar(&self, nombre: &str, valor: &Value) -> std::io::Result<()> {
        let ruta = self.ruta(nombre);
        if let Some(p) = ruta.parent() {
            fs::create_dir_all(p)?;
        }
        let mut tmp = ruta.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(jsonpy::a_texto(valor).as_bytes())?;
        }
        for intento in 0..20 {
            // En Windows falla si otro hilo lo esta leyendo justo entonces: se reintenta.
            match fs::rename(&tmp, &ruta) {
                Ok(()) => return Ok(()),
                Err(e) if intento == 19 => return Err(e),
                Err(_) => sleep(Duration::from_millis(50)),
            }
        }
        Ok(())
    }

    /// Como `backup`: la primera vez que se guarda cada dia, una copia en `copias/`; se quedan las `conservar` ultimas.
    pub fn copia_del_dia(&self, nombre: &str, conservar: usize, hoy: &str) -> std::io::Result<()> {
        let origen = self.ruta(nombre);
        let base = Path::new(nombre).file_name().and_then(|b| b.to_str()).unwrap_or(nombre);
        let base = base.strip_suffix(".json").unwrap_or(base);
        let carpeta = self.raiz.join("copias");
        let destino = carpeta.join(format!("{base}-{hoy}.json"));
        if !origen.exists() || destino.exists() {
            return Ok(());
        }
        fs::create_dir_all(&carpeta)?;
        fs::copy(&origen, &destino)?;
        let mut viejas: Vec<String> = fs::read_dir(&carpeta)?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|f| es_copia_de(f, base))
            .collect();
        viejas.sort();
        let sobran = viejas.len().saturating_sub(conservar);
        for f in &viejas[..sobran] {
            fs::remove_file(carpeta.join(f))?;
        }
        Ok(())
    }
}

/// `base-AAAA-MM-DD.json`
fn es_copia_de(f: &str, base: &str) -> bool {
    let Some(r) = f.strip_prefix(base).and_then(|r| r.strip_prefix('-')).and_then(|r| r.strip_suffix(".json")) else { return false };
    let b = r.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

/// Fecha de hoy en la hora local de la persona (como `time.strftime('%Y-%m-%d')` de Python).
pub fn hoy() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Fecha AAAA-MM-DD de un instante (segundos desde 1970 en UTC) con un desfase horario en segundos.
pub fn fecha_con_desfase(segundos_utc: i64, desfase_s: i32) -> String {
    use chrono::{FixedOffset, TimeZone};
    FixedOffset::east_opt(desfase_s)
        .and_then(|z| z.timestamp_opt(segundos_utc, 0).single())
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}
