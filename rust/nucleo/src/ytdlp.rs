//! yt-dlp para Brota 4/v1: una versión FIJA (la misma que fija la 3.8), con su huella sha256 escrita aquí.
//! Se busca junto a Brota y, si no está, en la carpeta de datos (`ytdlp-bin/<version>/`). Si no hay ninguna, se baja
//! la versión fijada del sitio oficial de yt-dlp y se comprueba la huella ANTES de guardarla: si no coincide, no se guarda nada.
//! La carpeta `ytdlp/` de la 3.8 (un paquete de Python) no se toca ni se usa.
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Version fija de yt-dlp (la misma que `YTDLP_FIJA` de la 3.8). Ojo: la 3.8 la escribe sin cero («2026.12.6», formato de PyPI) y aqui va
/// con cero («2026.12.06», la etiqueta de GitHub): es el mismo lanzamiento.
pub const VERSION: &str = "2026.12.06";
const BASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/download/";
/// Tope de descarga: el programa pesa unos 24 MB.
pub const TOPE: usize = 60 << 20;

/// Lo que hay que bajar en cada sistema: nombre en la descarga, nombre con el que se guarda y huella sha256 (SHA2-256SUMS de la 2026.12.06).
pub struct Binario {
    pub descarga: &'static str,
    pub guardado: &'static str,
    pub sha256: &'static str,
}

pub fn binario(windows: bool) -> Binario {
    if windows {
        Binario {
            descarga: "yt-dlp.exe",
            guardado: "yt-dlp.exe",
            sha256: "ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5",
        }
    } else {
        Binario {
            descarga: "yt-dlp_linux",
            guardado: "yt-dlp",
            sha256: "babeaad74de6d6457ea026b3934fff8de57e0d65a353d93895957af07c427046",
        }
    }
}

pub fn url(b: &Binario) -> String {
    format!("{BASE}{VERSION}/{}", b.descarga)
}

/// Donde se guarda la bajada: `<datos>/ytdlp-bin/<version>/yt-dlp(.exe)`.
pub fn ruta_local(datos: &Path, windows: bool) -> PathBuf {
    datos.join("ytdlp-bin").join(VERSION).join(binario(windows).guardado)
}

/// Busca yt-dlp: primero junto a Brota, despues en la carpeta de datos. `existe` se inyecta para poder probarlo.
pub fn buscar(junto_a_brota: Option<&Path>, datos: &Path, windows: bool, existe: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let nombre = binario(windows).guardado;
    if let Some(d) = junto_a_brota {
        let p = d.join(nombre);
        if existe(&p) {
            return Some(p);
        }
    }
    let p = ruta_local(datos, windows);
    if existe(&p) {
        Some(p)
    } else {
        None
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Descarga con ureq (https, sigue redirecciones) y corta si pasa de `tope`.
pub fn descargar_http(url: &str, tope: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let r = ureq::get(url).timeout(std::time::Duration::from_secs(120)).call().map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    r.into_reader().take(tope as u64 + 1).read_to_end(&mut v).map_err(|e| e.to_string())?;
    if v.len() > tope {
        return Err("la descarga pesa mas de lo esperado".into());
    }
    Ok(v)
}

static BAJANDO: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Baja la version fijada, comprueba la huella y la guarda. `descargar` se inyecta (en las pruebas no hay red).
pub fn bajar(datos: &Path, windows: bool, descargar: impl Fn(&str, usize) -> Result<Vec<u8>, String>) -> Result<PathBuf, String> {
    // una bajada a la vez, y cada una con su archivo temporal: dos a la vez no publican un binario a medias
    let _g = BAJANDO.lock().unwrap_or_else(|x| x.into_inner());
    let b = binario(windows);
    let destino = ruta_local(datos, windows);
    let bytes = descargar(&url(&b), TOPE)?;
    if sha256_hex(&bytes) != b.sha256 {
        return Err("la huella de yt-dlp no coincide: no se guarda nada".into());
    }
    let carpeta = destino.parent().ok_or("sin carpeta")?;
    std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    let unico = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let tmp = carpeta.join(format!("{}.{}-{unico}.tmp", b.guardado, std::process::id()));
    let publicar = || -> Result<(), String> {
        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, &destino).map_err(|e| e.to_string())
    };
    if let Err(m) = publicar() {
        let _ = std::fs::remove_file(&tmp);
        return Err(m);
    }
    Ok(destino)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_huellas_son_sha256_y_la_url_es_la_oficial() {
        for w in [true, false] {
            let b = binario(w);
            assert_eq!(b.sha256.len(), 64);
            assert!(b.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(url(&b).starts_with("https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.06/"));
        }
        assert_eq!(binario(true).guardado, "yt-dlp.exe");
        assert_eq!(binario(false).guardado, "yt-dlp");
    }

    #[test]
    fn busca_primero_junto_a_brota_y_luego_en_datos() {
        let datos = Path::new("D");
        let junto = Path::new("J");
        let en_junto = junto.join("yt-dlp");
        let en_datos = ruta_local(datos, false);
        assert_eq!(buscar(Some(junto), datos, false, |p| p == en_junto || p == en_datos), Some(en_junto.clone()));
        assert_eq!(buscar(Some(junto), datos, false, |p| p == en_datos), Some(en_datos.clone()));
        assert_eq!(buscar(None, datos, false, |p| p == en_datos), Some(en_datos));
        assert_eq!(buscar(Some(junto), datos, false, |_| false), None);
    }

    #[test]
    fn la_carpeta_de_python_no_se_usa() {
        // la 3.8 guarda un paquete de Python en `ytdlp/`: aqui nunca se mira
        assert!(!ruta_local(Path::new("D"), true).starts_with(Path::new("D").join("ytdlp")));
    }

    #[test]
    fn baja_y_guarda_solo_si_la_huella_coincide() {
        let d = tempfile::tempdir().unwrap();
        // contenido falso con otra huella: no se guarda nada
        let r = bajar(d.path(), false, |_, _| Ok(b"no soy yt-dlp".to_vec()));
        assert!(r.is_err());
        assert!(!ruta_local(d.path(), false).exists());
        assert!(!d.path().join("ytdlp-bin").join(VERSION).join("yt-dlp.tmp").exists());
        // un fallo de red tampoco deja nada
        assert!(bajar(d.path(), false, |_, _| Err("sin red".into())).is_err());
        assert!(!ruta_local(d.path(), false).exists());
    }

    #[test]
    fn sha256_conocida() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
