//! `GET /api/video` (T23 F1): la ficha de un video de YouTube, PeerTube o Internet Archive. Lo mismo que `video`,
//! `extraer`, `video_ext` y `host_publico` de `server.py`.
//!
//! Diferencia a proposito: la ficha externa se pide con `obtener_publico`, que comprueba la direccion IP en cada
//! conexion (tambien tras una redireccion), no solo una vez antes de pedirla.
use crate::cuentas::Error;
use crate::lectura::error_de;
use crate::servidor::{json_con, vacio, Estado, Peticion, Respuesta};
use crate::web::*;
use serde_json::{json, Value};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

const CAMPOS_FICHA: [&str; 14] =
    ["id", "title", "description", "channel", "channel_id", "channel_follower_count", "upload_date", "view_count", "like_count", "comment_count", "duration", "tags", "live_status", "categories"];

/// `is_global` de Python (un poco mas estricto: tampoco multidifusion): una direccion de internet, nunca de tu red.
pub fn es_global(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => es_global_v4(v),
        IpAddr::V6(v) => match v.to_ipv4_mapped() {
            Some(m) => es_global_v4(m),
            None => {
                let s = v.segments();
                // solo 2000::/3, sin los tramos especiales (protocolos, documentacion y 6to4)
                (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8)) && s[0] != 0x2002 && !(s[0] == 0x3fff && s[1] < 0x1000)
            }
        },
    }
}

fn es_global_v4(v: Ipv4Addr) -> bool {
    let [a, b, c, _] = v.octets();
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..32).contains(&b))
        || (a == 192 && b == 0 && (c == 0 || c == 2))
        || (a == 192 && b == 168)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113))
}

/// Las direcciones IP de un nombre; `None` si no se puede saber.
pub fn resolver_real(host: &str) -> Option<Vec<IpAddr>> {
    Some(direcciones(format!("{host}:443")).ok()?.into_iter().map(|a| a.ip()).collect())
}

/// El sistema no pone tope al buscar un nombre: se espera 8 s en un hilo aparte y, si no llega, se sigue sin el.
const TOPE_DNS: Duration = Duration::from_secs(8);

fn direcciones(destino: String) -> std::io::Result<Vec<SocketAddr>> {
    con_tope(TOPE_DNS, move || Ok(destino.to_socket_addrs()?.collect()))
}

fn con_tope<T: Send + 'static>(tope: Duration, f: impl FnOnce() -> std::io::Result<T> + Send + 'static) -> std::io::Result<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(tope).unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into()))
}

/// Como `web::obtener_real`, pero no se conecta a ninguna direccion de tu red.
pub fn obtener_publico(url: &str, ua: &str, tope: usize, segundos: u64) -> Result<Vec<u8>, Option<u16>> {
    let agente = ureq::AgentBuilder::new()
        .resolver(|destino: &str| -> std::io::Result<Vec<SocketAddr>> {
            let l = direcciones(destino.to_string())?;
            if l.iter().all(|a| es_global(a.ip())) {
                Ok(l)
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "direccion de tu red"))
            }
        })
        .build();
    match agente.get(url).set("User-Agent", ua).timeout(Duration::from_secs(segundos)).call() {
        Ok(r) => {
            let mut v = Vec::new();
            r.into_reader().take(tope as u64).read_to_end(&mut v).map_err(|_| None::<u16>)?;
            Ok(v)
        }
        Err(ureq::Error::Status(c, _)) => Err(Some(c)),
        Err(_) => Err(None),
    }
}

/// Lo que escribe `yt-dlp -J`: nada o vacio = `{}`; algo que no es una ficha = `Null` (un error, que no se guarda).
fn leer_ficha(salida: &str) -> Value {
    if salida.is_empty() {
        return json!({});
    }
    match serde_json::from_str::<Value>(salida.trim()) {
        Ok(v) if !verdad(Some(&v)) => json!({}),
        Ok(v) if v.is_object() => v,
        _ => Value::Null,
    }
}

/// Una sola extraccion por video y calidad: de ella salen la ficha y el video directo. El candado hace que la ficha y
/// los trozos del reproductor, pedidos a la vez, esperen a la misma extraccion.
pub(crate) fn extraer(e: &Estado, vid: &str, h: &str, ahora_ms: i64) -> Value {
    let fmt = format!("{}bv*[height<=1080][vcodec^=avc1][ext=mp4]+ba[ext=m4a]/b", if h != "1080" { format!("bv*[height<={h}][vcodec^=av01][ext=mp4]+ba[ext=m4a]/") } else { String::new() });
    let clave = json!(["x", vid, h]).to_string();
    let candado = Arc::clone(e.extrayendo.lock().unwrap_or_else(|x| x.into_inner()).entry(clave.clone()).or_default());
    let _uno = candado.lock().unwrap_or_else(|x| x.into_inner());
    con_cache(e, &clave, ahora_ms, || {
        let t = std::time::Instant::now();
        let d = leer_ficha(&(e.ytdlp)(&[txt("-J"), txt("--socket-timeout"), txt("10"), txt("-f"), fmt, format!("https://www.youtube.com/watch?v={vid}")]));
        crate::registro::fase(&e.datos.raiz, "datos_video", t.elapsed().as_millis(), if verdad(Some(&d)) { "" } else { " (sin datos)" });
        d
    })
}

/// La ficha de un video de YouTube, sin comentarios.
fn de_youtube(e: &Estado, vid: &str, h: &str, ahora_ms: i64) -> Value {
    con_cache(e, &json!(["v", vid]).to_string(), ahora_ms, || {
        let d = extraer(e, vid, h, ahora_ms);
        if d.is_null() {
            d
        } else {
            elegir(&d, &CAMPOS_FICHA)
        }
    })
}

const DONDE: &str = "video de Brota"; // donde lo apunta `video_ext` de `server.py`

fn leer_json(e: &Estado, url: &str) -> Option<Value> {
    let b = (e.obtener_publico)(url, "Brota", 2 << 20, 8)
        .map_err(|c| {
            let (tipo, m) = crate::registro::de_red(c);
            crate::registro::registrar(&e.datos.raiz, DONDE, tipo, &m);
        })
        .ok()?;
    serde_json::from_str(&String::from_utf8_lossy(&b)).map_err(|x| crate::registro::registrar(&e.datos.raiz, DONDE, "JSONDecodeError", &x.to_string())).ok()
}

/// `d.get(a) or d.get(b)`.
fn o(a: Option<&Value>, b: Option<&Value>) -> Value {
    if verdad(a) { a } else { b }.cloned().unwrap_or(Value::Null)
}

/// `(d.get(clave) or {})`; `None` = tiene otra cosa (en Python, un error: ficha vacia).
fn sub<'a>(d: &'a Value, clave: &str) -> Option<Option<&'a Value>> {
    match d.get(clave) {
        v if !verdad(v) => Some(None),
        Some(x) if x.is_object() => Some(Some(x)),
        _ => None,
    }
}

fn de_peertube(e: &Estado, xid: &str, host: &str, uuid: &str) -> Option<Value> {
    // `host_publico`: una instancia de internet, nunca un aparato de tu red
    if !es_host(host) || !(e.resolver)(host)?.into_iter().all(es_global) {
        return None;
    }
    let d = leer_json(e, &format!("https://{host}/api/v1/videos/{uuid}"))?;
    if !d.is_object() {
        return None;
    }
    let (canal, cuenta, licencia) = (sub(&d, "channel")?, sub(&d, "account")?, sub(&d, "licence")?);
    let fecha = match d.get("publishedAt") {
        v if !verdad(v) => String::new(),
        v => v?.as_str()?.chars().take(10).filter(|c| *c != '-').collect(),
    };
    let etiqueta = licencia.and_then(|l| l.get("label")).filter(|l| !matches!(l.as_str(), Some("" | "Unknown")) && !l.is_null());
    Some(json!({
        "id": xid, "title": d.get("name"), "description": o(d.get("description"), Some(&o(d.get("truncatedDescription"), Some(&json!(""))))),
        "channel": o(canal.and_then(|c| c.get("displayName")), cuenta.and_then(|c| c.get("displayName"))),
        "view_count": d.get("views"), "like_count": d.get("likes"), "duration": d.get("duration"), "tags": o(d.get("tags"), Some(&json!([]))),
        "upload_date": fecha, "licencia": etiqueta.cloned().unwrap_or_else(|| json!("")),
        "url": format!("https://{host}/videos/watch/{uuid}"), "embed": format!("https://{host}/videos/embed/{uuid}"),
    }))
}

/// `txt` de `video_ext`: una lista se une con comas.
fn en_texto(x: Option<&Value>) -> String {
    let uno = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    match x {
        Some(Value::Array(a)) => a.iter().map(uno).collect::<Vec<_>>().join(", "),
        Some(v) if verdad(Some(v)) => uno(v),
        _ => String::new(),
    }
}

/// La descripcion de Internet Archive viene con HTML: fuera etiquetas y lineas en blanco de sobra.
fn sin_html(s: &str) -> String {
    let mut plano = String::new();
    let mut resto = s;
    while let Some(i) = resto.find('<') {
        plano.push_str(&resto[..i]);
        match resto[i + 1..].find('>') {
            Some(j) if j > 0 => {
                plano.push(' ');
                resto = &resto[i + j + 2..];
            }
            _ => {
                plano.push('<');
                resto = &resto[i + 1..];
            }
        }
    }
    plano.push_str(resto);
    // `\s+\n` → `\n`: de cada tramo de espacios con salto de linea queda un salto y lo que venga detras
    let (mut o, mut hueco) = (String::new(), String::new());
    for c in plano.chars() {
        if c == '\n' {
            hueco.clear();
            hueco.push(c);
        } else if c.is_whitespace() {
            hueco.push(c);
        } else {
            o.push_str(&hueco);
            hueco.clear();
            o.push(c);
        }
    }
    o.trim().to_string()
}

const EXT_VIDEO: [&str; 22] = ["mp4", "m4v", "mov", "avi", "mkv", "mpg", "mpeg", "mpe", "ogv", "ogm", "webm", "wmv", "flv", "3gp", "m2ts", "mts", "ts", "vob", "asf", "rm", "rmvb", "divx"];
/// De mas a menos fiable en un navegador.
const MP4_IA: [&str; 6] = ["h.264", "h.264 IA", "h.264 HD", "MPEG4", "HiRes MPEG4", "512Kb MPEG4"];

/// El nombre sin la extension, si es de video.
fn sin_extension(n: &str) -> Option<&str> {
    let (base, ext) = n.rsplit_once('.')?;
    EXT_VIDEO.contains(&ext.to_ascii_lowercase().as_str()).then_some(base)
}

/// Sin extension ni colas de version (`_512kb`, `.ia`, `_h264`, `_edit`).
fn raiz(n: &str) -> &str {
    let mut n = sin_extension(n).unwrap_or(n);
    while let Some(i) = n.rfind(['.', '_']) {
        let cola = n[i + 1..].to_ascii_lowercase();
        let kb = cola.strip_suffix("kb").is_some_and(|c| !c.is_empty() && c.chars().all(|c| c.is_numeric()));
        if !kb && !["edit", "h264", "ia"].contains(&cola.as_str()) {
            break;
        }
        n = &n[..i];
    }
    n
}

/// El mp4 de un item de Internet Archive que tiene un solo video: (direccion, segundos). Con varios videos, o sin mp4,
/// nada: se queda el reproductor de Internet Archive. `None` = un numero que no cabe (la ficha entera falla, como en Python).
fn mp4_unico(ident: &str, files: &[Value]) -> Option<Option<(String, Value)>> {
    let vs: std::collections::BTreeMap<&str, &Value> = files.iter().filter_map(|f| Some((f.get("name")?.as_str()?, f))).filter(|(n, _)| sin_extension(n).is_some()).collect();
    let original = |n: &str| vs[n].get("original").and_then(Value::as_str).and_then(|o| vs.get_key_value(o)).map(|(k, _)| *k);
    if vs.keys().map(|n| raiz(original(n).unwrap_or(n))).collect::<std::collections::HashSet<_>>().len() != 1 {
        return Some(None);
    }
    let privado = |v: Option<&Value>| v.is_some_and(|v| v.as_str() == Some("true") || v.as_bool() == Some(true) || v.as_f64() == Some(1.0));
    let imprimible = |c: char| c == ' ' || !(c.is_control() || c.is_whitespace() || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{feff}'));
    let orden = |n: &str| MP4_IA.iter().position(|m| vs[n].get("format").and_then(Value::as_str) == Some(m)).unwrap_or(MP4_IA.len());
    let mejor = vs
        .iter()
        .map(|(n, f)| (*n, *f))
        .filter(|(n, f)| n.to_lowercase().ends_with(".mp4") && !privado(f.get("private")) && !n.split('/').any(|t| matches!(t, "" | "." | "..")) && !n.contains('\\') && n.chars().all(imprimible))
        .map(|(n, _)| n)
        .min_by_key(|n| (orden(n), *n));
    let Some(n) = mejor else { return Some(None) };
    let duracion = crate::buscar::segundos(vs[n].get("length")).ok()?;
    Some(Some((format!("https://archive.org/download/{}/{}", quote(ident).replace('/', "%2F"), quote(n)), duracion)))
}

fn de_archivo(e: &Estado, xid: &str, id: &str) -> Option<Value> {
    let todo = leer_json(e, &format!("https://archive.org/metadata/{}", quote(id)))?;
    if !todo.is_object() {
        return None;
    }
    let vacia = json!({});
    let d = sub(&todo, "metadata")?.unwrap_or(&vacia);
    let o_si_no = |a: String, b: &str| if a.is_empty() { b.to_string() } else { a };
    let fecha: String = en_texto(d.get("date")).chars().filter(char::is_ascii_digit).take(8).collect();
    let temas: Vec<String> = en_texto(d.get("subject")).replace(';', ",").split(',').filter(|t| !t.trim().is_empty()).take(8).map(str::to_string).collect();
    let mut ficha = serde_json::Map::new();
    // para el <video> de Brota, que si cuenta el tiempo
    if let Some((url, duracion)) = mp4_unico(id, todo.get("files").and_then(Value::as_array).map_or(&[][..], Vec::as_slice))? {
        ficha.insert("mp4".into(), json!(url));
        if verdad(Some(&duracion)) {
            ficha.insert("duration".into(), duracion);
        }
    }
    let resto = json!({
        "id": xid, "title": o_si_no(en_texto(d.get("title")), id), "description": sin_html(&en_texto(d.get("description"))),
        "channel": o_si_no(en_texto(d.get("creator")), "Internet Archive"), "upload_date": fecha, "tags": temas,
        "licencia": en_texto(d.get("licenseurl")),
        "url": format!("https://archive.org/details/{id}"), "embed": format!("https://archive.org/embed/{id}"),
    });
    ficha.extend(resto.as_object().cloned().unwrap_or_default());
    Some(Value::Object(ficha))
}

/// La ficha de un video de PeerTube o de Internet Archive; `{}` si la fuente falla (no se guarda).
fn externa(e: &Estado, xid: &str, ahora_ms: i64) -> Value {
    con_cache(e, &json!(["vx", xid]).to_string(), ahora_ms, || {
        let p: Vec<&str> = xid.split('~').collect();
        let ficha = match p.as_slice() {
            ["pt", host, uuid] => de_peertube(e, xid, host, uuid),
            ["ia", id] => de_archivo(e, xid, id),
            _ => None,
        };
        ficha.unwrap_or_else(|| json!({}))
    })
}

pub(crate) fn r_video(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let c = consulta(&p.ruta);
    let vid = c.get("id").map_or("", String::as_str);
    if es_xid(vid) {
        return Ok(json_con(200, &externa(e, vid, ahora_ms), None));
    }
    if !es_vid(vid) {
        return Ok(vacio(400));
    }
    let h = c.get("h").map(String::as_str).filter(|h| matches!(*h, "1440" | "2160")).unwrap_or("1080");
    let ficha = de_youtube(e, vid, h, ahora_ms);
    if ficha.is_null() {
        return Err(error_de("yt-dlp no ha contestado en JSON".into()));
    }
    Ok(json_con(200, &ficha, None))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_direcciones_de_internet() {
        for ip in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.1.1",
            "172.16.0.1",
            "172.31.255.1",
            "192.168.1.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.0.1",
            "2001:db8::1",
            "2002:c0a8:101::1",
            "ff02::1",
            "64:ff9b::a00:1",
        ] {
            assert!(!es_global(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "8.8.8.8", "172.32.0.1", "100.128.0.1", "93.184.216.34", "2606:4700::1111", "::ffff:8.8.8.8"] {
            assert!(es_global(ip.parse().unwrap()), "{ip}");
        }
    }

    /// Sin salir del ordenador: un servidor propio en 127.0.0.1 no llega a recibir la conexion.
    #[test]
    fn no_se_conecta_a_tu_red() {
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        s.set_nonblocking(true).unwrap();
        let puerto = s.local_addr().unwrap().port();
        for url in [format!("http://127.0.0.1:{puerto}/"), format!("http://localhost:{puerto}/")] {
            assert_eq!(obtener_publico(&url, "Brota", 10, 2), Err(None));
        }
        assert!(s.accept().is_err(), "hubo una conexion");
    }

    #[test]
    fn sin_html_como_python() {
        assert_eq!(sin_html(" <p>Hola</p>  \n \n  <br/>mundo <> a<b"), "Hola\n   mundo <> a<b");
    }
}

#[cfg(test)]
mod pruebas_tope {
    use super::*;

    #[test]
    fn buscar_una_direccion_tiene_tope() {
        let lento = con_tope(Duration::from_millis(20), || {
            std::thread::sleep(Duration::from_millis(500));
            Ok(1)
        });
        assert_eq!(lento.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
        assert_eq!(con_tope(TOPE_DNS, || Ok(2)).unwrap(), 2);
    }
}
