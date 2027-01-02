//! Canales de Brota y lo que cuelga de ellos (T23 F1, paso 3b, bloque 3): `/api/media` (fotos y notas de voz), `/api/canalb`
//! (tu canal, como en YouTube), `/api/subida` y `PUT /api/subir` (subir un video), `/api/bvideo` (videos por trozos), `/api/admin`,
//! y el analisis de un canal de YouTube (`/api/canal?empezar` y `?repos`). Lo mismo que `server.py`, con los mismos archivos
//! (`canales_brota.json`, `videos/`, `media/`, `canales/<id>.json`).
//!
//! Lo que necesita fuera (FFmpeg, yt-dlp, la red, los hilos) entra por ganchos de `Estado`, como `/api/red`: en las pruebas
//! se sustituyen y no sale nada del ordenador. `escuchar` conecta el gancho de segundo plano (analizar, convertir).
use crate::cuentas::{self, token_hex, Error};
use crate::google;
use crate::lectura;
use crate::medios;
use crate::registro;
use crate::servidor::{json_con, same_site, vacio, Estado, Peticion, Respuesta};
use crate::social;
use crate::utiles::py_str;
use crate::web::{consulta, jget, recortar, txt, verdad};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Como `DB_LOCK` de Python para `canales_brota.json`.
/// Una conversion a la vez: varias subidas juntas no se comen el procesador del dueno.
static CONV: Mutex<()> = Mutex::new(());

/// 50 videos por vez, 2 a la vez: YouTube bloqueo la conexion con 4 a la vez y 300 seguidos.
pub const TANDA: usize = 50;
const HILOS: usize = 2;
/// 4 GB por video; mas alla, mejor subirlo comprimido.
const VIDEO_MAX: u64 = 4 << 30;
/// Formatos que se pasan a MP4 con FFmpeg.
const CONVERTIR: [&str; 6] = ["avi", "wmv", "flv", "mpg", "3gp", "ts"];
const VIDEOS: [(&str, &str); 6] = [("mp4", "video/mp4"), ("m4v", "video/mp4"), ("mov", "video/mp4"), ("webm", "video/webm"), ("mkv", "video/x-matroska"), ("ogv", "video/ogg")];

/// Lo que va en segundo plano.
pub enum Tarea {
    /// Analizar un canal de YouTube (`tanda` videos como mucho).
    Analizar { cid: String, tanda: usize },
    /// Pasar a MP4 un video subido: `orig` es el archivo tal cual llego y `vid` el nombre (sin extension) del resultado.
    Convertir { orig: PathBuf, vid: String },
    /// Pedir los titulos traducidos de una lista que ya se ha enseñado.
    Titulos { hl: String, clave: String, ids: Vec<String>, args: Vec<String> },
    /// Bajar e instalar la version nueva de Brota.
    Actualizar,
}

/// Ejecuta una tarea (en el hilo que se le de).
pub fn ejecutar(e: &Estado, t: Tarea) {
    match t {
        Tarea::Analizar { cid, tanda } => analizar(e, &cid, tanda),
        Tarea::Convertir { orig, vid } => convertir(e, &orig, &vid),
        Tarea::Actualizar => crate::actualizar::trabajar(e),
        Tarea::Titulos { hl, clave, ids, args } => crate::titulos::traducir(e, &hl, &clave, &ids, args),
    }
}

fn aviso(m: &str) -> Error {
    Error::Aviso(m.to_string())
}

fn texto(v: Option<&Value>) -> &str {
    v.and_then(|x| x.as_str()).unwrap_or("")
}

fn num(v: Option<&Value>) -> f64 {
    v.and_then(|x| x.as_f64()).unwrap_or(0.0)
}

/// `str(x)` de Python para algo que puede faltar (lo que falta es el texto vacio).
fn cad(v: Option<&Value>) -> String {
    match v {
        None => String::new(),
        Some(x) => py_str(x),
    }
}

/// `re.sub(r"\s+", " ", x).strip()[:n]`
fn limpio(v: Option<&Value>, n: usize) -> String {
    recortar(&cad(v).split_whitespace().collect::<Vec<_>>().join(" "), n)
}

/// Un nombre de archivo sin carpetas: nunca se borra nada fuera de `videos/` y `media/`.
fn nombre_simple(n: &str) -> bool {
    !n.is_empty() && !n.contains('/') && !n.contains('\\') && n != "." && n != ".."
}

fn quitar_archivo(ruta: &Path) {
    if ruta.is_file() {
        let _ = fs::remove_file(ruta);
    }
}

// ---------- FFmpeg ----------

/// ¿Hay FFmpeg en el PATH?
pub fn hay_ffmpeg() -> bool {
    let nombre = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(nombre).is_file()))
}

/// Lanza FFmpeg sin ventana y espera como mucho `limite_s` segundos; `true` si acaba bien.
pub fn ejecutar_ffmpeg_real(args: &[String], limite_s: u64) -> bool {
    let mut c = std::process::Command::new("ffmpeg");
    c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let Ok(mut h) = c.spawn() else { return false };
    let fin = Instant::now() + Duration::from_secs(limite_s);
    loop {
        match h.try_wait() {
            Ok(Some(estado)) => return estado.success(),
            Ok(None) => {
                if Instant::now() >= fin {
                    let _ = h.kill();
                    let _ = h.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(_) => return false,
        }
    }
}

/// Una imagen del video (al segundo 1) para su miniatura; devuelve el nombre en `media/` o vacio si no se pudo.
pub(crate) fn poster_ffmpeg(e: &Estado, video: &Path) -> String {
    let nombre = format!("{}.jpg", token_hex(12));
    let carpeta = e.datos.ruta("media");
    if fs::create_dir_all(&carpeta).is_err() {
        return String::new();
    }
    let ruta = carpeta.join(&nombre);
    let args: Vec<String> = ["-y", "-loglevel", "error", "-ss", "1", "-i"].iter().map(|x| x.to_string()).chain([video.to_string_lossy().to_string(), txt("-frames:v"), txt("1"), txt("-vf"), txt("scale=640:-2"), ruta.to_string_lossy().to_string()]).collect();
    if (e.ejecutar_ffmpeg)(&args, 120) && ruta.is_file() {
        nombre
    } else {
        String::new()
    }
}

/// AVI, WMV, FLV, MPEG, 3GP, TS o un video que el navegador no reproduce: a MP4 (H.264 + AAC), que se ve en cualquier sitio.
pub fn convertir(e: &Estado, orig: &Path, vid: &str) {
    let carpeta = e.datos.ruta("videos");
    let dest = carpeta.join(format!("{vid}.mp4"));
    let tmp = carpeta.join(format!("{vid}.mp4.tmp.mp4"));
    let ok = {
        let _c = CONV.lock().unwrap_or_else(|x| x.into_inner());
        let args: Vec<String> = ["-y", "-loglevel", "error", "-i"]
            .iter()
            .map(|x| x.to_string())
            .chain([orig.to_string_lossy().to_string()])
            .chain(["-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart"].iter().map(|x| x.to_string()))
            .chain([tmp.to_string_lossy().to_string()])
            .collect();
        (e.ejecutar_ffmpeg)(&args, 2 * 3600) && tmp.is_file()
    };
    let ok = ok && fs::rename(&tmp, &dest).is_ok();
    quitar_archivo(orig);
    quitar_archivo(&tmp);
    // la miniatura se saca fuera del candado: ffmpeg tarda y mientras nadie mas podria usar Brota
    let poster = if ok && e.ffmpeg { poster_ffmpeg(e, &dest) } else { String::new() };
    let mut usado = false;
    {
        let candado = e.datos.candado(); // si no llega, no se toca el archivo
        if let (true, Ok(mut db)) = (candado.is_ok(), e.datos.leer("canales_brota.json", json!({}))) {
            if let Some(canales) = db.as_object_mut() {
                for ch in canales.values_mut() {
                    if let Some(vs) = ch.get_mut("videos").and_then(|v| v.as_array_mut()) {
                        for v in vs.iter_mut() {
                            if v.get("id").and_then(|x| x.as_str()) == Some(vid) {
                                v["estado"] = json!(if ok { "listo" } else { "error" });
                                if !poster.is_empty() && !verdad(v.get("poster")) {
                                    v["poster"] = json!(poster);
                                    usado = true;
                                }
                            }
                        }
                    }
                }
            }
            let _ = e.datos.guardar("canales_brota.json", &db);
        }
    }
    if !poster.is_empty() && !usado {
        quitar_archivo(&e.datos.ruta("media").join(&poster));
    }
    let mut s = e.subidas.lock().unwrap_or_else(|x| x.into_inner());
    let entrada = s.entry(format!("{vid}.mp4")).or_insert_with(|| json!({}));
    entrada["estado"] = json!(if ok { "listo" } else { "error" });
}

// ---------- /api/media, /api/bvideo, /api/subida, /api/admin ----------

/// Un video o una miniatura de un canal publico: se puede ver sin perfil en este Brota.
pub fn archivo_publico(e: &Estado, name: &str) -> bool {
    let db = e.datos.leer("canales_brota.json", json!({})).unwrap_or_else(|_| json!({}));
    let Some(canales) = db.as_object() else { return false };
    canales.values().filter(|ch| verdad(ch.get("publico"))).any(|ch| {
        ch.get("videos").and_then(|v| v.as_array()).is_some_and(|vs| {
            vs.iter().any(|v| {
                v.get("estado").map_or(true, |s| s.as_str() == Some("listo")) && (v.get("archivo").and_then(|x| x.as_str()) == Some(name) || v.get("poster").and_then(|x| x.as_str()) == Some(name))
            })
        })
    })
}

fn param(p: &Peticion, k: &str) -> String {
    consulta(&p.ruta).get(k).cloned().unwrap_or_default()
}

/// Fotos y notas de voz de los mensajes: solo para quien tiene perfil en este Brota (o si son de un canal publico).
pub(crate) fn r_media(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let name = param(p, "id");
    if !medios::es_nombre_de_media(&name) {
        return Ok(vacio(404));
    }
    if social::yo(e, p, ahora_ms)?.is_none() && !archivo_publico(e, &name) {
        return Ok(vacio(404));
    }
    let Ok(cuerpo) = fs::read(e.datos.ruta("media").join(&name)) else { return Ok(vacio(404)) };
    let tipo = match name.rsplit('.').next().unwrap_or("") {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "webm" => "audio/webm",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        _ => "application/octet-stream",
    };
    Ok(Respuesta { codigo: 200, tipo, cuerpo, cookie: None, extra: Vec::new(), archivo: None })
}

/// `^[0-9a-f]{24}\.(mp4|m4v|mov|webm|mkv|ogv)$`
fn es_video_de_brota(n: &str) -> bool {
    let Some((base, ext)) = n.split_once('.') else { return false };
    base.len() == 24 && base.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && VIDEOS.iter().any(|(x, _)| *x == ext)
}

/// `bytes=(\d*)-(\d*)` al principio de la cabecera `Range` (como `re.match`).
fn rango(cab: &str) -> Option<(String, String)> {
    let r = cab.strip_prefix("bytes=")?;
    let a: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
    let resto = r[a.len()..].strip_prefix('-')?;
    let b: String = resto.chars().take_while(|c| c.is_ascii_digit()).collect();
    Some((a, b))
}

/// Los videos de los canales de Brota, por trozos: asi se puede avanzar y retroceder.
pub(crate) fn r_bvideo(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let name = param(p, "id");
    if !es_video_de_brota(&name) {
        return Ok(vacio(404));
    }
    if social::yo(e, p, ahora_ms)?.is_none() && !archivo_publico(e, &name) {
        return Ok(vacio(404));
    }
    let ruta = e.datos.ruta("videos").join(&name);
    let Ok(meta) = fs::metadata(&ruta) else { return Ok(vacio(404)) };
    if !meta.is_file() {
        return Ok(vacio(404));
    }
    let size = meta.len() as i128;
    let m = p.cab("range").and_then(rango);
    let numero = |t: &str| -> i128 { t.parse::<u128>().map(|x| x.min(1 << 100) as i128).unwrap_or(1 << 100) };
    let (a, b): (i128, i128) = match &m {
        Some((ini, fin)) if !ini.is_empty() => (numero(ini), if fin.is_empty() { size - 1 } else { numero(fin).min(size - 1) }),
        Some((_, fin)) if !fin.is_empty() => ((size - numero(fin)).max(0), size - 1),
        _ => (0, size - 1),
    };
    if a > b {
        return Ok(vacio(416));
    }
    let ext = name.rsplit('.').next().unwrap_or("");
    let tipo = VIDEOS.iter().find(|(x, _)| *x == ext).map_or("video/mp4", |(_, t)| *t);
    let mut extra: Vec<(&'static str, String)> = vec![("Accept-Ranges", "bytes".to_string())];
    if m.is_some() {
        extra.push(("Content-Range", format!("bytes {a}-{b}/{size}")));
    }
    Ok(Respuesta { codigo: if m.is_some() { 206 } else { 200 }, tipo, cuerpo: Vec::new(), cookie: None, extra, archivo: Some((ruta, a as u64, (b - a + 1) as u64)) })
}

/// Como va la conversion de un video subido.
pub(crate) fn r_subida(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    if social::yo(e, p, ahora_ms)?.is_none() {
        return Ok(json_con(200, &json!({}), None));
    }
    let v = e.subidas.lock().unwrap_or_else(|x| x.into_inner()).get(&param(p, "id")).cloned().unwrap_or_else(|| json!({}));
    Ok(json_con(200, &v, None))
}

/// El panel de administracion, solo para los correos de `config.json` -> `admins`.
pub(crate) fn r_admin(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let u = social::yo(e, p, ahora_ms)?;
    let Some(u) = u.filter(|u| google::es_admin(&e.datos, u).unwrap_or(false)) else { return Ok(vacio(403)) };
    // el panel ensena cuentas: queda apuntado quien lo abre
    cuentas::auditar(&e.datos, "admin", u.get("sub").and_then(|s| s.as_str()), Some(p.ip.as_str()), json!({"accion": "ver_panel"}))?;
    let users = e.datos.leer("usuarios.json", json!({}))?;
    let mut lista: Vec<Value> = users.as_object().map(|o| o.values().cloned().collect()).unwrap_or_default();
    lista.sort_by(|a, b| num(b.get("t")).partial_cmp(&num(a.get("t"))).unwrap_or(std::cmp::Ordering::Equal));
    let espera = e.datos.leer("espera.json", json!([]))?;
    let en_linea = e.vistos.lock().unwrap_or_else(|x| x.into_inner()).values().filter(|t| ahora_ms - **t < 300_000).count();
    Ok(json_con(200, &json!({"users": lista, "espera": espera, "en_linea": en_linea}), None))
}

// ---------- subir un video ----------

fn parte(c: &[u8], a: usize, b: usize) -> &[u8] {
    let fin = b.min(c.len());
    &c[a.min(fin)..fin]
}

/// Que video es de verdad, por sus primeros bytes y no por la extension que dice tener.
pub fn tipo_video(c: &[u8]) -> Option<&'static str> {
    if matches!(parte(c, 4, 8), b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip") {
        return Some(if parte(c, 8, 11) == b"3gp" { "3gp" } else if parte(c, 8, 12) == b"qt  " { "mov" } else { "mp4" });
    }
    if c.starts_with(b"\x1aE\xdf\xa3") {
        return Some(if parte(c, 0, 64).windows(4).any(|w| w == b"webm") { "webm" } else { "mkv" });
    }
    if c.starts_with(b"OggS") {
        return Some("ogv");
    }
    if c.starts_with(b"RIFF") && parte(c, 8, 11) == b"AVI" {
        return Some("avi");
    }
    if c.starts_with(b"\x30\x26\xb2\x75\x8e\x66\xcf\x11") {
        return Some("wmv");
    }
    if c.starts_with(b"FLV") {
        return Some("flv");
    }
    if matches!(parte(c, 0, 4), b"\x00\x00\x01\xba" | b"\x00\x00\x01\xb3") {
        return Some("mpg");
    }
    if c.first() == Some(&0x47) && matches!(c.get(188), None | Some(0x47)) {
        return Some("ts");
    }
    None
}

/// `PUT /api/subir`: el video va tal cual, sin JSON. PUT obliga al navegador a preguntar antes desde otra web, asi que solo puede subir Brota.
/// `lector` es el cuerpo de la peticion y `largo` lo que dice `Content-Length`.
pub fn subir(e: &Estado, p: &Peticion, lector: &mut dyn Read, largo: Option<u64>, ahora_ms: i64) -> Respuesta {
    if !e.host_ok(p) || !same_site(p) {
        return vacio(403);
    }
    let u = match social::yo(e, p, ahora_ms) {
        Ok(Some(u)) => u,
        Ok(None) => return vacio(401),
        Err(_) => return json_con(500, &json!({"error": "Algo ha fallado. Prueba otra vez."}), None),
    };
    let n = match largo {
        Some(n) if n > 0 && n <= VIDEO_MAX => n,
        _ => return json_con(413, &json!({"error": "El vídeo tiene que pesar menos de 4 GB"}), None),
    };
    let sub = texto(u.get("sub")).to_string();
    let consulta = p.ruta.split_once('?').map_or("", |x| x.1).to_string();
    let vid = token_hex(12);
    let tmp = e.datos.ruta("videos").join(format!("{vid}.subiendo"));
    match subir_dentro(e, lector, n, &sub, &consulta, &vid, &tmp) {
        Ok(v) => json_con(200, &v, None),
        Err(err) => {
            quitar_archivo(&tmp);
            match err {
                Error::Aviso(m) => json_con(400, &json!({"error": m}), None),
                Error::Disco(x) => json_con(500, &json!({"error": x.to_string()}), None),
            }
        }
    }
}

fn subir_dentro(e: &Estado, lector: &mut dyn Read, n: u64, sub: &str, consulta: &str, vid: &str, tmp: &Path) -> Result<Value, Error> {
    fs::create_dir_all(e.datos.ruta("videos"))?;
    let mut cabeza: Vec<u8> = Vec::new();
    {
        let mut f = fs::File::create(tmp)?;
        let mut quedan = n;
        let mut buf = vec![0u8; 1 << 20];
        while quedan > 0 {
            let k = quedan.min(buf.len() as u64) as usize;
            let leidos = lector.read(&mut buf[..k])?;
            if leidos == 0 {
                return Err(aviso("La subida se ha cortado"));
            }
            if cabeza.len() < 256 {
                let falta = 256 - cabeza.len();
                cabeza.extend_from_slice(&buf[..leidos.min(falta)]);
            }
            f.write_all(&buf[..leidos])?;
            quedan -= leidos as u64;
        }
    }
    let Some(tipo) = tipo_video(&cabeza) else {
        return Err(aviso("Ese archivo no es un vídeo que Brota entienda: MP4, MOV, M4V, WebM, MKV, OGV, AVI, WMV, FLV, MPEG, 3GP o TS"));
    };
    // o el navegador avisa de que no lo reproduce
    let convertir_ya = CONVERTIR.contains(&tipo) || consulta.contains("convertir=1");
    if convertir_ya && !e.ffmpeg {
        return Err(Error::Aviso(format!("Este vídeo ({}) hay que pasarlo a MP4 y para eso hace falta FFmpeg (ffmpeg.org). Instálalo o súbelo en MP4.", tipo.to_uppercase())));
    }
    if convertir_ya {
        let orig = e.datos.ruta("videos").join(format!("{vid}.orig"));
        fs::rename(tmp, &orig)?;
        e.subidas.lock().unwrap_or_else(|x| x.into_inner()).insert(format!("{vid}.mp4"), json!({"sub": sub, "estado": "convirtiendo"}));
        if !e.lanzar(Tarea::Convertir { orig: orig.clone(), vid: vid.to_string() }) {
            // nadie puede convertirlo (no hay segundo plano): no se queda «convirtiendo» para siempre ni con el archivo suelto
            e.subidas.lock().unwrap_or_else(|x| x.into_inner()).remove(&format!("{vid}.mp4"));
            quitar_archivo(&orig);
            return Err(aviso("Ahora mismo no se puede convertir el vídeo. Prueba otra vez en un momento."));
        }
        return Ok(json!({"ok": true, "archivo": format!("{vid}.mp4"), "estado": "convirtiendo"}));
    }
    fs::rename(tmp, e.datos.ruta("videos").join(format!("{vid}.{tipo}")))?;
    e.subidas.lock().unwrap_or_else(|x| x.into_inner()).insert(format!("{vid}.{tipo}"), json!({"sub": sub, "estado": "listo"}));
    Ok(json!({"ok": true, "archivo": format!("{vid}.{tipo}"), "estado": "listo"}))
}

// ---------- /api/canalb: tu canal ----------

/// Lo que ven los demas de un canal.
fn canal_publico(sub: &str, ch: &Value, users: &Value, yo: &str) -> Value {
    let subs = ch.get("subs");
    let n_subs = match subs {
        Some(Value::Object(o)) => o.len(),
        Some(Value::Array(a)) => a.len(),
        _ => 0,
    };
    let suscrito = subs.and_then(|s| s.as_object()).is_some_and(|o| o.contains_key(yo));
    let mut videos: Vec<Value> = ch.get("videos").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    videos.sort_by(|a, b| num(b.get("t")).partial_cmp(&num(a.get("t"))).unwrap_or(std::cmp::Ordering::Equal));
    json!({"id": sub, "name": ch.get("name").cloned().unwrap_or(Value::Null), "desc": ch.get("desc").cloned().unwrap_or_else(|| json!("")),
           "picture": users.get(sub).and_then(|u| u.get("picture")).cloned().unwrap_or_else(|| json!("")), "t": ch.get("t").cloned().unwrap_or(Value::Null),
           "subs": n_subs, "suscrito": suscrito, "mio": sub == yo, "publico": verdad(ch.get("publico")), "videos": videos})
}

/// Crear tu canal, poner los videos subidos, suscribirse, contar visitas y borrar. Sin `s`, solo se mira (un canal con `cid`, o todos).
pub(crate) fn canalb(e: &Estado, p: &Peticion, s: Option<&Value>, cid: Option<&str>, ahora_ms: i64) -> Result<Respuesta, Error> {
    let Some(u) = social::yo(e, p, ahora_ms)? else { return Ok(vacio(401)) };
    let yo = texto(u.get("sub")).to_string();
    let cid = cid.filter(|c| !c.is_empty());
    // la miniatura del video se saca antes del candado: ffmpeg tarda
    let mut sacada = String::new();
    if let Some(v0) = s.and_then(|s| s.get("video")).filter(|v| v.is_object()) {
        let archivo = cad(v0.get("archivo"));
        if !verdad(v0.get("poster")) && e.ffmpeg && nombre_simple(&archivo) {
            let mio_y_listo = e
                .subidas
                .lock()
                .unwrap_or_else(|x| x.into_inner())
                .get(&archivo)
                .is_some_and(|x| x.get("sub").and_then(|s| s.as_str()) == Some(yo.as_str()) && x.get("estado").and_then(|s| s.as_str()) == Some("listo"));
            if mio_y_listo {
                sacada = poster_ffmpeg(e, &e.datos.ruta("videos").join(&archivo));
            }
        }
    }
    let mut quitar: Vec<PathBuf> = Vec::new();
    let r = canalb_dentro(e, s, &yo, cid, &sacada, ahora_ms, &mut quitar);
    let out = match r {
        Ok(o) => o,
        Err(err) => {
            if !sacada.is_empty() {
                quitar_archivo(&e.datos.ruta("media").join(&sacada)); // si el video no entra en el canal, la miniatura que se saco no se queda suelta
            }
            return Err(err);
        }
    };
    for f in quitar {
        quitar_archivo(&f);
    }
    if cid.is_some() {
        let cid = cid.unwrap_or("");
        return Ok(json_con(200, &out.into_iter().next().unwrap_or_else(|| json!({"id": cid, "nuevo": true, "mio": cid == yo, "ffmpeg": e.ffmpeg})), None));
    }
    let mut out = out;
    let clave = |c: &Value| -> f64 {
        let ts: Vec<f64> = c.get("videos").and_then(|v| v.as_array()).map(|vs| vs.iter().map(|v| num(v.get("t"))).collect()).unwrap_or_default();
        if ts.is_empty() { num(c.get("t")) } else { ts.into_iter().fold(f64::MIN, f64::max) }
    };
    out.sort_by(|a, b| clave(b).partial_cmp(&clave(a)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(json_con(200, &Value::Array(out), None))
}

fn canalb_dentro(e: &Estado, s: Option<&Value>, yo: &str, cid: Option<&str>, sacada: &str, ahora_ms: i64, quitar: &mut Vec<PathBuf>) -> Result<Vec<Value>, Error> {
    let _g = e.datos.candado()?;
    let mut db = cuentas::objeto(e.datos.leer("canales_brota.json", json!({}))?, "canales_brota.json")?;
    let users = e.datos.leer("usuarios.json", json!({}))?;
    if let Some(s) = s {
        let tengo_canal = db.get(yo).is_some_and(|x| verdad(Some(x)));
        if s.get("crear").is_some_and(|c| c.is_object()) {
            let c = &s["crear"];
            let name = limpio(c.get("name"), 60);
            if name.is_empty() {
                return Err(aviso("Ponle un nombre a tu canal"));
            }
            let mut canal = if tengo_canal { db[yo].clone() } else { json!({"t": ahora_ms, "videos": [], "subs": {}}) };
            if let Some(o) = canal.as_object_mut() {
                o.insert("name".to_string(), json!(name));
                o.insert("desc".to_string(), json!(recortar(cad(c.get("desc")).trim(), 1000))); // público: se puede seguir desde otros Brota
                o.insert("publico".to_string(), json!(verdad(c.get("publico"))));
            }
            db[yo] = canal;
        } else if s.get("video").is_some_and(|v| v.is_object()) {
            let v = &s["video"];
            let archivo = cad(v.get("archivo"));
            if !tengo_canal {
                return Err(aviso("Crea antes tu canal"));
            }
            let mio = e.subidas.lock().unwrap_or_else(|x| x.into_inner()).get(&archivo).and_then(|x| x.get("sub")).and_then(|x| x.as_str()) == Some(yo);
            if !mio {
                return Err(aviso("Ese vídeo no lo has subido tú"));
            }
            let titulo = limpio(v.get("title"), 100);
            if titulo.is_empty() {
                return Err(aviso("Ponle un título al vídeo"));
            }
            let dur = social::entero(v.get("dur"))?.clamp(0, 86400);
            let poster = if verdad(v.get("poster")) { medios::guardar_foto(&e.datos, &cad(v.get("poster")))? } else { String::new() };
            let poster = if poster.is_empty() { sacada.to_string() } else { poster };
            let estado = e.subidas.lock().unwrap_or_else(|x| x.into_inner()).get(&archivo).and_then(|x| x.get("estado")).cloned().unwrap_or_else(|| json!("listo"));
            let nuevo = json!({"id": archivo.split('.').next().unwrap_or(""), "archivo": archivo, "title": titulo, "desc": recortar(cad(v.get("desc")).trim(), 5000),
                               "poster": poster, "dur": dur, "t": ahora_ms, "vistas": 0, "estado": estado});
            if !db[yo].get("videos").is_some_and(|x| x.is_array()) {
                db[yo]["videos"] = json!([]);
            }
            if let Some(vs) = db[yo]["videos"].as_array_mut() {
                vs.push(nuevo);
            }
            if let Some(x) = e.subidas.lock().unwrap_or_else(|x| x.into_inner()).get_mut(&archivo) {
                x["en_canal"] = json!(true);
            }
        } else if let Some(objetivo) = s.get("borrar") {
            // borrar un video tuyo: tambien sus archivos
            if let Some(vs) = db.get_mut(yo).and_then(|m| m.get_mut("videos")).and_then(|v| v.as_array_mut()) {
                if let Some(i) = vs.iter().position(|x| x.get("id") == Some(objetivo)) {
                    let v = vs.remove(i);
                    let archivo = texto(v.get("archivo")).to_string();
                    if nombre_simple(&archivo) {
                        quitar.push(e.datos.ruta("videos").join(archivo));
                    }
                    let poster = texto(v.get("poster")).to_string();
                    if nombre_simple(&poster) {
                        quitar.push(e.datos.ruta("media").join(poster));
                    }
                }
            }
        } else if let Some(objetivo) = s.get("suscribir") {
            // suscribirse o dejarlo
            let k = py_str(objetivo);
            let existe = db.get(k.as_str()).is_some_and(|c| verdad(Some(c)));
            if !existe || k == yo {
                return Err(aviso("Ese canal no existe"));
            }
            if !db[k.as_str()].get("subs").is_some_and(|x| x.is_object()) {
                db[k.as_str()]["subs"] = json!({});
            }
            if let Some(subs) = db[k.as_str()]["subs"].as_object_mut() {
                if subs.contains_key(yo) {
                    subs.remove(yo);
                } else {
                    subs.insert(yo.to_string(), json!(ahora_ms));
                }
            }
        } else if let Some(l) = s.get("visto").and_then(|v| v.as_array()).filter(|l| l.len() == 2) {
            // una visita mas
            let k = py_str(&l[0]);
            if let Some(vs) = db.get_mut(k.as_str()).and_then(|c| c.get_mut("videos")).and_then(|v| v.as_array_mut()) {
                if let Some(v) = vs.iter_mut().find(|x| x.get("id") == Some(&l[1])) {
                    let n = v.get("vistas").and_then(|x| x.as_i64()).unwrap_or(0) + 1;
                    v["vistas"] = json!(n);
                }
            }
        } else {
            return Err(aviso("No sé qué hacer con eso"));
        }
        e.datos.guardar("canales_brota.json", &db)?;
    }
    let mut out = Vec::new();
    if let Some(m) = db.as_object() {
        for (k, ch) in m {
            if cid.map_or(true, |c| c == k.as_str()) {
                out.push(canal_publico(k, ch, &users, yo));
            }
        }
    }
    Ok(out)
}

// ---------- analizar un canal de YouTube ----------

fn id_de(v: &Value) -> &str {
    v.get("id").and_then(|x| x.as_str()).unwrap_or("")
}

fn poner_trabajo(e: &Estado, cid: &str, v: Value) {
    e.trabajos.lock().unwrap_or_else(|x| x.into_inner()).insert(cid.to_string(), v);
}

/// Dos clics a la vez no lanzan dos analisis del mismo canal.
pub fn lanzar_analisis(e: &Estado, cid: &str, tanda: usize) {
    let libre = {
        let mut t = e.trabajos.lock().unwrap_or_else(|x| x.into_inner());
        let activo = t.get(cid).is_some_and(|j| verdad(j.get("activo")));
        if !activo {
            t.insert(cid.to_string(), json!({"activo": true, "hechos": 0, "total": 0}));
        }
        !activo
    };
    if libre && !e.lanzar(Tarea::Analizar { cid: cid.to_string(), tanda }) {
        poner_trabajo(e, cid, json!({"activo": false})); // nadie lo va a ejecutar: no se queda «activo» para siempre
    }
}

/// Lo que se dice en el video: subtitulos del creador o, si no hay, los automaticos, en su idioma; `[[segundo, texto]]`.
/// `Null` si fallo (YouTube frena si se piden muchos seguidos): se reintenta la proxima vez.
fn frases(e: &Estado, info: &Value) -> Value {
    let lang = texto(info.get("language")).to_string();
    let base = lang.split('-').next().unwrap_or("").to_string();
    // primero la pista original («es-orig»): la de su idioma sin «-orig» suele ser una traduccion automatica, y YouTube las restringe
    let orden = [format!("{base}-orig"), lang.clone(), base.clone(), "es-orig".to_string(), "en-orig".to_string(), "es".to_string(), "en".to_string()];
    for clave in ["subtitles", "automatic_captions"] {
        let Some(src) = info.get(clave).and_then(|s| s.as_object()) else { continue };
        for codigo in &orden {
            let f = src.get(codigo.as_str()).and_then(|l| l.as_array()).and_then(|l| l.iter().find(|x| x.get("ext").and_then(|t| t.as_str()) == Some("json3")));
            let Some(f) = f else { continue };
            let falla = |tipo: &str, m: String| {
                registro::registrar(&e.datos.raiz, "bajar subtitulos", tipo, &m);
                Value::Null // fallo: se reintenta la proxima vez
            };
            let bytes = match (e.obtener)(texto(f.get("url")), "Mozilla/5.0", 16 << 20, 15) {
                Ok(b) => b,
                Err(c) => {
                    let (tipo, m) = registro::de_red(c);
                    return falla(tipo, m);
                }
            };
            let d = match serde_json::from_slice::<Value>(&bytes) {
                Ok(d) => d,
                Err(x) => return falla("JSONDecodeError", x.to_string()),
            };
            let mut out: Vec<Value> = Vec::new();
            for ev in d.get("events").and_then(|x| x.as_array()).into_iter().flatten() {
                let Some(segs) = ev.get("segs").filter(|s| verdad(Some(*s))).and_then(|s| s.as_array()) else { continue };
                let junto: String = segs.iter().map(|s| texto(s.get("utf8"))).collect();
                let t = junto.split_whitespace().collect::<Vec<_>>().join(" ");
                let seg = ev.get("tStartMs").and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64))).unwrap_or(0).div_euclid(1000);
                if !t.is_empty() {
                    out.push(json!([seg, t])); // sin las frases vacias (saltos de linea de los subtitulos)
                }
            }
            return Value::Array(out);
        }
    }
    json!([])
}

/// Pase lo que pase, el canal no se queda «activo» para siempre.
pub fn analizar(e: &Estado, cid: &str, tanda: usize) {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| analizar_dentro(e, cid, tanda)));
    let fallo = match &r {
        Ok(Ok(())) => None,
        Ok(Err(Error::Disco(x))) => Some((registro::de_disco(x), x.to_string())),
        Ok(Err(Error::Aviso(m))) => Some(("ValueError", m.clone())),
        Err(p) => Some(("RuntimeError", p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default())),
    };
    if let Some((tipo, m)) = fallo {
        registro::registrar(&e.datos.raiz, "analisis de un canal", tipo, &m);
        poner_trabajo(e, cid, json!({"activo": false, "error": "El análisis se ha parado por un fallo. Lo hecho está guardado: pulsa «Seguir analizando»."}));
    }
}

struct Comun {
    hechos: HashMap<String, Value>,
    n: usize,
    fallos: usize,
}

fn sin_frases(v: &Value) -> bool {
    v.get("frases").map_or(true, |f| f.is_null())
}

fn analizar_dentro(e: &Estado, cid: &str, tanda: usize) -> Result<(), Error> {
    let nombre = format!("canales/{cid}.json");
    let prev = e.datos.leer(&nombre, json!({}))?;
    // lo que fallo se vuelve a intentar
    let mut viejos: HashMap<String, Value> = HashMap::new();
    for v in prev.get("videos").and_then(|v| v.as_array()).into_iter().flatten() {
        if !sin_frases(v) {
            viejos.insert(id_de(v).to_string(), v.clone());
        }
    }
    let ruta = if cid.starts_with("UC") { format!("channel/{cid}") } else { cid.to_string() };
    let d = jget(e, &[format!("https://www.youtube.com/{ruta}/videos"), txt("--flat-playlist"), txt("-J"), txt("-I"), txt("1:300")]);
    let lista = lectura::plano(d.get("entries"));
    if lista.is_empty() {
        // ni la lista de videos: YouTube esta frenando o el canal no existe
        poner_trabajo(e, cid, json!({"activo": false, "error": "YouTube no ha dado la lista de vídeos. Si te pide confirmar que no eres un robot, espera un rato."}));
        return Ok(());
    }
    let nuevos: Vec<&Value> = lista.iter().filter(|v| !viejos.contains_key(id_de(v))).take(tanda).collect();
    poner_trabajo(e, cid, json!({"activo": true, "hechos": 0, "total": nuevos.len()}));
    let comun = Mutex::new(Comun { hechos: viejos, n: 0, fallos: 0 });
    let alto = AtomicBool::new(false);
    let siguiente = AtomicUsize::new(0);
    let nombre_canal = [d.get("channel"), d.get("title")].into_iter().flatten().find(|x| verdad(Some(*x))).cloned().or_else(|| prev.get("name").cloned()).unwrap_or(Value::Null);

    let guardar = |c: &Comun| {
        let vids: Vec<Value> = lista.iter().filter_map(|v| c.hechos.get(id_de(v)).cloned()).collect();
        let pendientes = lista.iter().filter(|v| c.hechos.get(id_de(v)).map_or(true, sin_frases)).count();
        // seguir analizando no borra lo que ya se sabe de sus repositorios
        let doc = json!({"id": cid, "name": nombre_canal.clone(), "t": chrono::Utc::now().timestamp_millis(), "videos": vids, "pendientes": pendientes,
                         "repos_info": prev.get("repos_info").cloned().unwrap_or_else(|| json!({}))});
        let _ = e.datos.guardar(&nombre, &doc);
    };

    let uno = |v: &Value| {
        if alto.load(Ordering::SeqCst) {
            return;
        }
        let id = id_de(v);
        let info = jget(e, &[txt("-J"), txt("--skip-download"), format!("https://www.youtube.com/watch?v={id}")]);
        let r = if verdad(info.get("title")) {
            let descripcion = info.get("description").filter(|x| verdad(Some(*x))).cloned().unwrap_or_else(|| json!(""));
            Some(json!({"id": id, "title": info["title"].clone(), "date": info.get("upload_date").cloned().unwrap_or(Value::Null),
                        "duration": info.get("duration").cloned().unwrap_or(Value::Null), "description": descripcion, "frases": frases(e, &info)}))
        } else {
            None
        };
        {
            let mut c = comun.lock().unwrap_or_else(|x| x.into_inner());
            match r {
                Some(r) => {
                    c.hechos.insert(id.to_string(), r);
                    c.fallos = 0;
                }
                None => {
                    // sin datos: YouTube frena; tres seguidos y se para todo, guardando lo hecho
                    c.fallos += 1;
                    if c.fallos >= 3 {
                        alto.store(true, Ordering::SeqCst);
                    }
                }
            }
            c.n += 1;
            if let Some(j) = e.trabajos.lock().unwrap_or_else(|x| x.into_inner()).get_mut(cid) {
                j["hechos"] = json!(c.n);
            }
            if c.n % 10 == 0 {
                guardar(&c); // cada 10 videos, para poder buscar ya en lo hecho
            }
        }
        std::thread::sleep(Duration::from_millis(e.pausa_analisis_ms));
    };
    let trabajo = || loop {
        let i = siguiente.fetch_add(1, Ordering::SeqCst);
        if i >= nuevos.len() {
            break;
        }
        uno(nuevos[i]);
    };
    std::thread::scope(|s| {
        for _ in 0..HILOS {
            s.spawn(&trabajo);
        }
    });
    guardar(&comun.lock().unwrap_or_else(|x| x.into_inner()));
    let parado = alto.load(Ordering::SeqCst);
    if !parado {
        repos_info(e, cid); // y, al acabar, que es cada repositorio que enlaza
    }
    let mut fin = json!({"activo": false});
    if parado {
        fin["error"] = json!("YouTube ha frenado el análisis (pide confirmar que no eres un robot). Lo hecho está guardado: espera un rato y pulsa «Seguir analizando».");
    }
    poner_trabajo(e, cid, fin);
    Ok(())
}

/// Descripcion, estrellas, lenguaje y ultimo cambio de sus repositorios mas enlazados (API publica de GitHub: 60 consultas por hora).
pub fn repos_info(e: &Estado, cid: &str) {
    let nombre = format!("canales/{cid}.json");
    let Ok(mut d) = e.datos.leer(&nombre, Value::Null) else { return };
    if !verdad(Some(&d)) {
        return;
    }
    if !d.get("repos_info").is_some_and(|x| x.is_object()) {
        d["repos_info"] = json!({});
    }
    let repos: Vec<String> = lectura::resumen(e, cid).get("repos").and_then(|r| r.as_array()).into_iter().flatten().take(25).map(|r| texto(r.get("repo")).to_string()).collect();
    for repo in repos {
        let k = repo.to_lowercase();
        if d["repos_info"].get(k.as_str()).is_some() {
            continue;
        }
        match (e.obtener)(&format!("https://api.github.com/repos/{repo}"), "Brota", 1 << 20, 10) {
            Ok(bytes) => {
                let Some(g) = serde_json::from_slice::<Value>(&bytes).ok().filter(|g| g.is_object()) else {
                    registro::registrar(&e.datos.raiz, "descripciones de canales", "JSONDecodeError", "respuesta con un formato inesperado");
                    break;
                };
                let desc = g.get("description").filter(|x| verdad(Some(*x))).cloned().unwrap_or_else(|| json!(""));
                let pushed = recortar(texto(g.get("pushed_at")), 10);
                d["repos_info"][k.as_str()] = json!({"desc": desc, "stars": g.get("stargazers_count").cloned().unwrap_or(Value::Null),
                    "lang": g.get("language").cloned().unwrap_or(Value::Null), "pushed": pushed, "archived": g.get("archived").cloned().unwrap_or_else(|| json!(false))});
            }
            Err(Some(404)) => {
                d["repos_info"][k.as_str()] = json!({"desc": "", "missing": true}); // no existe o es privado
            }
            Err(Some(_)) => break, // limite de GitHub (403/429): el resto, otro rato
            Err(None) => {
                let (tipo, m) = registro::de_red(None);
                registro::registrar(&e.datos.raiz, "descripciones de canales", tipo, &m);
                break; // sin conexion o tiempo agotado: se reintenta la proxima vez
            }
        }
    }
    let _ = e.datos.guardar(&nombre, &d);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_video_es_lo_que_dicen_sus_primeros_bytes() {
        assert_eq!(tipo_video(b"\x00\x00\x00\x18ftypmp42"), Some("mp4"));
        assert_eq!(tipo_video(b"\x00\x00\x00\x14ftypqt  "), Some("mov"));
        assert_eq!(tipo_video(b"\x00\x00\x00\x14ftyp3gp4"), Some("3gp"));
        assert_eq!(tipo_video(b"\x1aE\xdf\xa3....webm...."), Some("webm"));
        assert_eq!(tipo_video(b"\x1aE\xdf\xa3....matroska"), Some("mkv"));
        assert_eq!(tipo_video(b"OggS\x00\x02"), Some("ogv"));
        assert_eq!(tipo_video(b"RIFF\x00\x00\x00\x00AVI LIST"), Some("avi"));
        assert_eq!(tipo_video(b"\x30\x26\xb2\x75\x8e\x66\xcf\x11abc"), Some("wmv"));
        assert_eq!(tipo_video(b"FLV\x01\x05"), Some("flv"));
        assert_eq!(tipo_video(b"\x00\x00\x01\xba\x44"), Some("mpg"));
        assert_eq!(tipo_video(b"\x47\x40\x00\x10"), Some("ts"));
        assert_eq!(tipo_video(b"MZ este es un exe"), None);
        assert_eq!(tipo_video(b""), None);
    }

    #[test]
    fn la_cabecera_range_como_re_match() {
        assert_eq!(rango("bytes=0-99"), Some(("0".to_string(), "99".to_string())));
        assert_eq!(rango("bytes=5-"), Some(("5".to_string(), String::new())));
        assert_eq!(rango("bytes=-20"), Some((String::new(), "20".to_string())));
        assert_eq!(rango("bytes=0-9,20-30"), Some(("0".to_string(), "9".to_string())));
        assert_eq!(rango("items=0-9"), None);
        assert_eq!(rango("bytes=x"), None);
    }

    #[test]
    fn nombres_de_video_y_de_archivo() {
        assert!(es_video_de_brota("0123456789abcdef01234567.mp4"));
        assert!(!es_video_de_brota("0123456789abcdef01234567.avi"));
        assert!(!es_video_de_brota("../0123456789abcdef01234567.mp4"));
        assert!(!es_video_de_brota("0123456789ABCDEF01234567.mp4"));
        assert!(nombre_simple("a.mp4") && !nombre_simple("../a") && !nombre_simple("a/b") && !nombre_simple(".."));
    }
}
