//! Carpeta de datos y lectura/escritura de JSON: equivale a `carpeta_datos`, `jload`, `jsave` y
//! `backup` de `server.py`. Mismas rutas, mismos nombres de archivo.
use crate::jsonpy;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Donde viven los datos de la persona en cada sistema (igual que `carpeta_datos()` de Python).
/// `BROTA_HOME` manda sobre todo (para pruebas y para el Android, que da su carpeta privada).
pub fn carpeta_datos() -> PathBuf {
    if let Some(h) = std::env::var_os("BROTA_HOME").filter(|h| !h.is_empty()) {
        return PathBuf::from(h);
    }
    let casa = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(casa)).join("Brota")
    } else if cfg!(target_os = "macos") {
        casa().join("Library/Application Support/Brota")
    } else {
        std::env::var_os("XDG_DATA_HOME").filter(|x| !x.is_empty()).map(PathBuf::from).unwrap_or_else(|| casa().join(".local/share")).join("Brota")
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

    /// Como `jload`: si falta el archivo o esta roto, devuelve `por_defecto`.
    pub fn leer(&self, nombre: &str, por_defecto: Value) -> Value {
        fs::read_to_string(self.ruta(nombre)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(por_defecto)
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

/// Fecha de hoy (UTC) como AAAA-MM-DD, sin depender de ninguna libreria.
pub fn hoy_utc() -> String {
    let dias = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}
