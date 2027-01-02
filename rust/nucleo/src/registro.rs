//! `brota.log` (`registrar` y `sin_rutas` de `server.py`): el fallo que se esta tratando, en la carpeta de datos, sin salir
//! nunca del equipo. Solo el tipo de error y un mensaje corto, sin direcciones web, correos ni rutas; el mismo fallo, una vez
//! por minuto; al pasar de 200 KB se guarda uno anterior. Si falla el propio registro, Brota sigue como si nada.
//!
//! El tipo es el nombre que le daria Python (`URLError`, `HTTPError`, `PermissionError`...); el mensaje es el de Rust.
use crate::web::es_pal;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// (carpeta, donde, tipo) -> cuando se apunto por ultima vez, en milisegundos.
type Ultimos = HashMap<(PathBuf, String, String), i64>;
static ULTIMOS: Mutex<Option<Ultimos>> = Mutex::new(None);

pub fn registrar(carpeta: &Path, donde: &str, tipo: &str, mensaje: &str) {
    let casa = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    registrar_en(carpeta, &casa, donde, tipo, mensaje, chrono::Utc::now().timestamp_millis());
}

fn registrar_en(carpeta: &Path, casa: &str, donde: &str, tipo: &str, mensaje: &str, ahora_ms: i64) {
    let limpio = sin_rutas(mensaje, &carpeta.to_string_lossy(), casa);
    let corto: String = limpio.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    let mut g = ULTIMOS.lock().unwrap_or_else(|x| x.into_inner());
    let ultimo = g.get_or_insert_with(HashMap::new).entry((carpeta.to_path_buf(), donde.to_string(), tipo.to_string())).or_insert(i64::MIN);
    if ahora_ms.saturating_sub(*ultimo) < 60_000 {
        return;
    }
    *ultimo = ahora_ms;
    apuntar(carpeta, &format!("{donde}: {tipo}: {corto}"));
}

/// `fase`: cuanto tarda cada paso hasta que se ve un video (servidor_listo, ventana_lista, datos_video, primer_byte,
/// reproduccion). Solo el nombre del paso y los milisegundos: nunca titulos, direcciones ni identificadores.
pub fn fase(carpeta: &Path, nombre: &str, ms: u128, nota: &str) {
    let _g = ULTIMOS.lock().unwrap_or_else(|x| x.into_inner());
    apuntar(carpeta, &format!("fase {nombre}: {ms} ms{nota}"));
}

/// `_apuntar`, con el candado cogido: rota al pasar de 200 KB y anade una linea.
fn apuntar(carpeta: &Path, texto: &str) {
    let log = carpeta.join("brota.log");
    if std::fs::metadata(&log).is_ok_and(|m| m.is_file() && m.len() > 200_000) && std::fs::rename(&log, carpeta.join("brota.log.1")).is_err() {
        return; // como Python: si no se puede rotar, no se sigue creciendo
    }
    // Python escribe en modo texto: en Windows, `\r\n`
    let fin = if cfg!(windows) { "\r\n" } else { "\n" };
    let linea = format!("{} {texto}{fin}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
        let _ = f.write_all(linea.as_bytes()); // el registro nunca debe dar un fallo propio
    }
}

/// Borra los dos archivos y olvida lo apuntado (`/api/registro/borrar`), sin que nadie escriba a la vez.
pub fn borrar(carpeta: &Path) -> std::io::Result<()> {
    let mut g = ULTIMOS.lock().unwrap_or_else(|x| x.into_inner());
    for f in ["brota.log.1", "brota.log"] {
        let ruta = carpeta.join(f);
        if ruta.is_file() {
            std::fs::remove_file(ruta)?;
        }
    }
    if let Some(u) = g.as_mut() {
        u.retain(|k, _| k.0 != carpeta);
    }
    Ok(())
}

/// El tipo y el mensaje de una peticion a internet que ha fallado (`Obtener`).
pub(crate) fn de_red(codigo: Option<u16>) -> (&'static str, String) {
    match codigo {
        Some(c) => ("HTTPError", format!("HTTP Error {c}")),
        None => ("URLError", "<urlopen error sin conexion o tiempo agotado>".to_string()),
    }
}

/// El tipo que le daria Python a un error de disco.
pub(crate) fn de_disco(e: &std::io::Error) -> &'static str {
    match e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::InvalidData => "ValueError",
        _ => "OSError",
    }
}

// ---------- quitar lo privado ----------

/// ¿Empieza en `i` una ruta de cualquier disco o carpeta? (`_RUTA` de `server.py`).
fn ruta_en(c: &[char], i: usize) -> bool {
    let antes = i.checked_sub(1).map(|j| c[j]);
    let en = |j: usize| c.get(j).copied();
    let barra = |x: Option<char>| matches!(x, Some('\\' | '/'));
    match c[i] {
        x if x.is_ascii_alphabetic() => !antes.is_some_and(|a| a.is_ascii_alphabetic()) && en(i + 1) == Some(':') && barra(en(i + 2)),
        '\\' => en(i + 1) == Some('\\') && !antes.is_some_and(|a| matches!(a, ']' | '~' | '\\') || es_pal(a)),
        '/' => {
            !antes.is_some_and(|a| matches!(a, ']' | '~' | '.' | '/' | '\\') || es_pal(a)) && en(i + 1).is_some_and(|d| d != '/' && !d.is_whitespace())
        }
        _ => false,
    }
}

/// Direcciones web y correos fuera: `re.sub(r"https?://\S+|\S+@\S+", "[…]", msg)`.
fn sin_direcciones(msg: &str) -> String {
    let palabra = |w: &str| -> String {
        let web = ["http://", "https://"].iter().filter_map(|p| w.match_indices(p).find(|(i, _)| i + p.len() < w.len()).map(|(i, _)| i)).min();
        let correo = w.char_indices().any(|(i, x)| x == '@' && i > 0 && i + 1 < w.len());
        match web {
            Some(0) => "[…]".to_string(),
            _ if correo => "[…]".to_string(),
            Some(i) => format!("{}[…]", &w[..i]),
            None => w.to_string(),
        }
    };
    let mut o = String::new();
    let mut desde = 0;
    for (i, x) in msg.char_indices().filter(|(_, x)| x.is_whitespace()) {
        o.push_str(&palabra(&msg[desde..i]));
        o.push(x);
        desde = i + x.len_utf8();
    }
    o.push_str(&palabra(&msg[desde..]));
    o
}

/// Sin direcciones web, correos ni rutas del equipo. Entre comillas se quita lo entrecomillado; sin comillas no se sabe donde
/// acaba la ruta (puede llevar espacios), asi que se quita hasta el final del mensaje.
pub fn sin_rutas(msg: &str, datos: &str, casa: &str) -> String {
    let mut msg = sin_direcciones(msg);
    for (ruta, nombre) in [(datos, "[datos]"), (casa, "~")] {
        if ruta.is_empty() {
            continue;
        }
        for forma in [ruta.replace('\\', "\\\\"), ruta.to_string()] {
            msg = msg.replace(&forma, nombre); // los errores de archivo traen las barras dobles
        }
    }
    let c: Vec<char> = msg.chars().collect();
    let mut o = String::new();
    let mut i = 0;
    while i < c.len() {
        if matches!(c[i], '\'' | '"') {
            if let Some(fin) = (i + 1..c.len()).find(|&j| c[j] == c[i]) {
                if (i + 1..fin).any(|k| ruta_en(&c, k)) {
                    o.push_str("[ruta]");
                    i = fin + 1;
                    continue;
                }
            }
        }
        if ruta_en(&c, i) {
            o.push_str("[ruta]");
            break;
        }
        o.push(c[i]);
        i += 1;
    }
    o
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lineas(p: &Path) -> Vec<String> {
        std::fs::read_to_string(p).unwrap_or_default().lines().map(|l| l.chars().skip(20).collect()).collect()
    }

    #[test]
    fn una_vez_por_minuto_y_borrar_olvida() {
        let t = tempfile::tempdir().unwrap();
        let apunta = |tipo: &str, ms: i64| registrar_en(t.path(), "", "sitio", tipo, "a  b\nc", ms);
        apunta("URLError", 1_000_000);
        apunta("URLError", 1_059_999);
        apunta("ValueError", 1_000_001);
        apunta("URLError", 1_060_000);
        let log = t.path().join("brota.log");
        assert_eq!(lineas(&log), ["sitio: URLError: a b c", "sitio: ValueError: a b c", "sitio: URLError: a b c"]);
        borrar(t.path()).unwrap();
        assert!(!log.exists());
        apunta("URLError", 1_060_001);
        assert_eq!(lineas(&log).len(), 1);
    }

    #[test]
    fn rota_al_pasar_de_200_kb_y_no_falla_si_no_puede_escribir() {
        let t = tempfile::tempdir().unwrap();
        let log = t.path().join("brota.log");
        std::fs::write(&log, vec![b'x'; 200_001]).unwrap();
        registrar_en(t.path(), "", "a", "OSError", "m", 0);
        assert_eq!(std::fs::metadata(t.path().join("brota.log.1")).unwrap().len(), 200_001);
        assert_eq!(lineas(&log), ["a: OSError: m"]);
        // una carpeta donde iria el archivo: no se puede escribir, y no pasa nada
        let otra = tempfile::tempdir().unwrap();
        std::fs::create_dir(otra.path().join("brota.log")).unwrap();
        registrar_en(otra.path(), "", "a", "OSError", "m", 0);
        registrar_en(&otra.path().join("no-existe"), "", "a", "OSError", "m", 0);
    }
}
