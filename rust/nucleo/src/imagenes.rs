//! Imagenes de YouTube (I1): miniaturas de videos, avatar y banner de canales.
//!
//! Seguridad (norma del equipo): solo se descarga de los dominios de imagenes de YouTube, solo por https,
//! sin seguir redirecciones (una redireccion a otro sitio se ignora), con tope de tamano y con tope de
//! dimensiones al decodificar. Brota no manda ningun dato a nadie: solo pide la imagen publica.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// Lo unico de donde Brota acepta imagenes.
const DOMINIOS: [&str; 4] = ["i.ytimg.com", "yt3.ggpht.com", "yt3.googleusercontent.com", "lh3.googleusercontent.com"];
/// Tope de lo que se descarga por imagen (un banner grande ronda 300 KB).
const MAX_BYTES: u64 = 3 * 1024 * 1024;
/// Tope de lado al decodificar: evita imagenes «bomba» (poco peso, enorme al abrirse).
const MAX_LADO: u32 = 4096;

/// Imagen ya decodificada: RGBA de 8 bits por canal.
pub struct Rgba {
    pub ancho: u32,
    pub alto: u32,
    pub datos: Vec<u8>,
}

/// `true` solo para `https://<dominio de imagenes de YouTube>/...` sin usuario, puerto ni trucos.
pub fn url_permitida(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else { return false };
    let host = resto.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains('@') || host.contains(':') || host.contains('\\') {
        return false;
    }
    if url.chars().any(|c| c.is_control() || c == ' ') {
        return false;
    }
    DOMINIOS.contains(&host.to_ascii_lowercase().as_str())
}

/// Miniatura de un video de YouTube a partir de su id (11 caracteres: letras, cifras, `-` y `_`).
pub fn url_miniatura(id: &str) -> Option<String> {
    let bien = id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    bien.then(|| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
}

/// Descarga los bytes de una imagen permitida (sin redirecciones, con tope).
pub fn descargar(url: &str) -> Result<Vec<u8>, String> {
    if !url_permitida(url) {
        return Err("direccion no permitida".into());
    }
    let agente = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(10)).build();
    let r = agente.get(url).set("User-Agent", "Mozilla/5.0").call().map_err(|e| e.to_string())?;
    if let Some(n) = r.header("Content-Length").and_then(|v| v.parse::<u64>().ok()) {
        if n > MAX_BYTES {
            return Err("imagen demasiado grande".into());
        }
    }
    let mut buf = Vec::new();
    r.into_reader().take(MAX_BYTES + 1).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if buf.len() as u64 > MAX_BYTES {
        return Err("imagen demasiado grande".into());
    }
    Ok(buf)
}

/// Decodifica JPEG o PNG y, si es mas ancha que `ancho_max`, la reduce (sin tocar la proporcion).
/// Devuelve `None` con cualquier cosa que no sea una imagen valida o que pase los topes.
pub fn decodificar(bytes: &[u8], ancho_max: u32) -> Option<Rgba> {
    let mut lector = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(MAX_LADO);
    limites.max_image_height = Some(MAX_LADO);
    limites.max_alloc = Some(128 * 1024 * 1024);
    lector.limits(limites);
    let mut img = lector.decode().ok()?;
    if ancho_max > 0 && img.width() > ancho_max {
        let alto = ((img.height() as u64 * ancho_max as u64) / img.width() as u64).max(1) as u32;
        img = img.resize_exact(ancho_max, alto, image::imageops::FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    Some(Rgba { ancho: rgba.width(), alto: rgba.height(), datos: rgba.into_raw() })
}

fn archivo_de(carpeta: &Path, url: &str) -> std::path::PathBuf {
    let h = Sha256::digest(url.as_bytes());
    let nombre: String = h.iter().take(16).map(|b| format!("{b:02x}")).collect();
    carpeta.join(format!("{nombre}.img"))
}

/// Imagen lista: del disco si ya se bajo, si no de YouTube (y se guarda). `cache` = carpeta de copias.
pub fn cargar(url: &str, ancho_max: u32, cache: Option<&Path>) -> Option<Rgba> {
    if !url_permitida(url) {
        return None;
    }
    if let Some(c) = cache {
        if let Ok(b) = std::fs::read(archivo_de(c, url)) {
            if let Some(i) = decodificar(&b, ancho_max) {
                return Some(i);
            }
        }
    }
    let bytes = descargar(url).ok()?;
    let img = decodificar(&bytes, ancho_max)?;
    if let Some(c) = cache {
        if std::fs::create_dir_all(c).is_ok() {
            let _ = std::fs::write(archivo_de(c, url), &bytes);
        }
    }
    Some(img)
}

/// Mantiene la carpeta de copias bajo `max_bytes`: borra primero lo mas antiguo. Devuelve cuantos archivos quito.
pub fn limpiar(carpeta: &Path, max_bytes: u64) -> usize {
    let Ok(rd) = std::fs::read_dir(carpeta) else { return 0 };
    let mut v: Vec<(std::time::SystemTime, u64, std::path::PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "img"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = v.iter().map(|x| x.1).sum();
    v.sort();
    let mut quitados = 0;
    for (_, n, p) in v {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= n;
            quitados += 1;
        }
    }
    quitados
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 30, 255]));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn solo_dominios_de_imagenes_de_youtube() {
        assert!(url_permitida("https://i.ytimg.com/vi/abc/mqdefault.jpg"));
        assert!(url_permitida("https://yt3.ggpht.com/a=s88"));
        assert!(url_permitida("https://yt3.googleusercontent.com/a=s88"));
        assert!(url_permitida("https://lh3.googleusercontent.com/a=s88"));
        assert!(!url_permitida("https://i9.ytimg.com/vi/abc/mqdefault.jpg"));
        assert!(!url_permitida("http://i.ytimg.com/vi/abc/mqdefault.jpg"));
        assert!(!url_permitida("https://evil.com/i.ytimg.com/x.jpg"));
        assert!(!url_permitida("https://i.ytimg.com@evil.com/x.jpg"));
        assert!(!url_permitida("https://i.ytimg.com.evil.com/x.jpg"));
        assert!(!url_permitida("https://i.ytimg.com:8080/x.jpg"));
        assert!(!url_permitida("https://localhost/x.jpg"));
        assert!(!url_permitida("https://i.ytimg.com/x y.jpg"));
        assert!(!url_permitida("file:///c:/x.jpg"));
        assert!(!url_permitida(""));
    }

    #[test]
    fn miniatura_solo_con_id_valido() {
        assert_eq!(url_miniatura("dQw4w9WgXcQ").as_deref(), Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"));
        assert!(url_miniatura("corto").is_none());
        assert!(url_miniatura("dQw4w9WgXc/").is_none());
        assert!(url_miniatura("").is_none());
    }

    #[test]
    fn decodifica_y_reduce_manteniendo_la_proporcion() {
        let i = decodificar(&png(640, 360), 192).unwrap();
        assert_eq!((i.ancho, i.alto), (192, 108));
        assert_eq!(i.datos.len(), 192 * 108 * 4);
        let pequena = decodificar(&png(50, 30), 192).unwrap();
        assert_eq!((pequena.ancho, pequena.alto), (50, 30));
    }

    #[test]
    fn lo_que_no_es_imagen_se_rechaza() {
        assert!(decodificar(b"esto no es una imagen", 100).is_none());
        assert!(decodificar(&[], 100).is_none());
        assert!(decodificar(&png(40, 40)[..30], 100).is_none());
    }

    #[test]
    fn descargar_rechaza_direcciones_no_permitidas() {
        assert!(descargar("https://example.com/x.jpg").is_err());
        assert!(descargar("http://i.ytimg.com/x.jpg").is_err());
    }

    #[test]
    fn la_copia_en_disco_se_usa_sin_internet() {
        let d = tempfile::tempdir().unwrap();
        let url = "https://i.ytimg.com/vi/aaaaaaaaaaa/mqdefault.jpg";
        std::fs::write(archivo_de(d.path(), url), png(64, 36)).unwrap();
        let i = cargar(url, 192, Some(d.path())).unwrap();
        assert_eq!((i.ancho, i.alto), (64, 36));
    }

    #[test]
    fn limpiar_quita_lo_mas_antiguo() {
        let d = tempfile::tempdir().unwrap();
        for n in 0..4 {
            std::fs::write(d.path().join(format!("{n}.img")), vec![0u8; 100]).unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        std::fs::write(d.path().join("otro.txt"), b"no se toca").unwrap();
        assert_eq!(limpiar(d.path(), 250), 2);
        assert!(!d.path().join("0.img").exists() && !d.path().join("1.img").exists());
        assert!(d.path().join("3.img").exists() && d.path().join("otro.txt").exists());
    }
}
