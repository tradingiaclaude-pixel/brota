//! Piezas comunes de las rutas de lectura y utilidades (T23 F1, paso 3b, bloque 1): enlaces, validadores,
//! la red y yt-dlp (los dos se inyectan en `Estado`, asi las pruebas no usan red ni yt-dlp) y la cache de 10 minutos.
//! Mismas reglas que `server.py`: `VID`, `CHAN`, `CANAL`, `XID`, `ID_CANAL`, `quote`, `parse_qs`, `cached`.
use crate::registro;
use crate::servidor::{Estado, Peticion};
use crate::ytdlp;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{BufRead, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Pide una direccion: (url, User-Agent, tope de bytes, segundos). `Err(Some(codigo))` = la web contesto con un error;
/// `Err(None)` = sin conexion o tiempo agotado.
pub type Obtener = Box<dyn Fn(&str, &str, usize, u64) -> Result<Vec<u8>, Option<u16>> + Send + Sync>;
/// Ejecuta yt-dlp con estos argumentos y devuelve lo que escribe (vacio si falla o no esta).
pub type EjecutarYtdlp = Box<dyn Fn(&[String]) -> String + Send + Sync>;

pub fn obtener_real(url: &str, ua: &str, tope: usize, segundos: u64) -> Result<Vec<u8>, Option<u16>> {
    match ureq::get(url).set("User-Agent", ua).timeout(Duration::from_secs(segundos)).call() {
        Ok(r) => {
            let mut v = Vec::new();
            r.into_reader().take(tope as u64).read_to_end(&mut v).map_err(|_| None::<u16>)?;
            Ok(v)
        }
        Err(ureq::Error::Status(c, _)) => Err(Some(c)),
        Err(_) => Err(None),
    }
}

/// yt-dlp de verdad: el que hay junto a Brota o en la carpeta de datos; 90 segundos como mucho.
pub fn ejecutar_ytdlp(datos: &Path, args: &[String]) -> String {
    let junto = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    const DONDE: &str = "extraer informacion de un video"; // donde lo apunta `ytdlp` de `server.py`
    let Some(bin) = ytdlp::buscar(junto.as_deref(), datos, cfg!(windows), |p| p.exists()) else {
        registro::registrar(datos, DONDE, "FileNotFoundError", "no esta yt-dlp");
        return String::new();
    };
    let mut c = Command::new(bin);
    let escucha = ULTIMO.get().is_some();
    c.arg("--no-update");
    if !escucha {
        c.arg("--no-warnings");
    }
    c.args(retos(args, || en_el_path(if cfg!(windows) { "node.exe" } else { "node" }))).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana de consola
    }
    let (texto, avisos, fallo) = correr(c, escucha, Duration::from_secs(90));
    anotar_avisos(avisos);
    if let Some((tipo, mensaje)) = fallo {
        registro::registrar(datos, DONDE, tipo, &mensaje);
    }
    texto
}

/// Tipo y mensaje de una llamada a yt-dlp que no ha salido bien, para `brota.log`.
type Fallo = Option<(&'static str, String)>;

/// Lanza el proceso y devuelve lo que escribe, con `escucha` lo que dicen sus avisos, y por que ha fallado si ha fallado.
/// Las dos salidas se leen a la vez: ninguna se llena y deja el proceso parado.
fn correr(mut c: Command, escucha: bool, tope: Duration) -> (String, Avisos, Fallo) {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut hijo = match c.spawn() {
        Ok(h) => h,
        Err(e) => return (String::new(), Avisos::default(), Some((registro::de_disco(&e), e.to_string()))),
    };
    let salida = hijo.stdout.take();
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut v = Vec::new();
        if let Some(mut s) = salida {
            let _ = s.read_to_end(&mut v);
        }
        let _ = tx.send(v);
    });
    let errores = hijo.stderr.take().map(|s| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(leer_errores(s));
        });
        rx
    });
    let limite = Instant::now() + tope;
    // solo cuenta lo que sale de un yt-dlp que termina bien a tiempo (como en Python, donde un fallo da el texto vacio)
    let mut tarde = false;
    let bien = loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => break estado.success(),
            Ok(None) => {
                if Instant::now() > limite {
                    let _ = hijo.kill();
                    let _ = hijo.wait();
                    tarde = true;
                    break false;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => break false,
        }
    };
    // un proceso hijo que siga con la salida abierta no deja esperando a Brota: unos segundos mas y se sigue sin nada
    // (los avisos cuentan tambien si yt-dlp ha fallado: asi se sabe que un canal no tiene esa pestaña)
    // si ha ido bien y nadie escucha, no hay que esperar a la salida de errores
    let (avisos, error) = errores.filter(|_| escucha || !bien).and_then(|rx| rx.recv_timeout(Duration::from_secs(5)).ok()).unwrap_or_default();
    let fallo = match (bien, tarde) {
        (true, _) => None,
        (false, true) => Some(("TimeoutError", "yt-dlp no ha contestado a tiempo".to_string())),
        (false, false) if error.is_empty() => Some(("DownloadError", "yt-dlp ha terminado con un fallo".to_string())),
        (false, false) => Some(("DownloadError", error)),
    };
    let texto = if bien { rx.recv_timeout(Duration::from_secs(5)).map(|v| String::from_utf8_lossy(&v).into_owned()).unwrap_or_default() } else { String::new() };
    (texto, avisos, fallo)
}

/// Lo que ha dicho yt-dlp ademas de su respuesta (`ULTIMO` de `server.py`).
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Avisos {
    /// «Giving up»: se rindio a medias y lo que devuelve puede venir cortado.
    pub cortado: bool,
    /// El canal no tiene esa pestaña (p. ej. sin Shorts): vacio de verdad.
    pub sin_pestana: bool,
}

thread_local! {
    /// `Some` mientras este hilo escucha los avisos (solo el canal); el resto de llamadas a yt-dlp no cambia.
    static ULTIMO: std::cell::Cell<Option<Avisos>> = const { std::cell::Cell::new(None) };
}

/// Ejecuta `f` escuchando los avisos de las llamadas a yt-dlp que haga en este hilo.
pub fn con_avisos<T>(f: impl FnOnce() -> T) -> (T, Avisos) {
    ULTIMO.set(Some(Avisos::default()));
    let r = f();
    (r, ULTIMO.take().unwrap_or_default())
}

/// Suma lo de una llamada a lo que se esta escuchando; sin nadie escuchando, no hace nada.
pub fn anotar_avisos(a: Avisos) {
    if let Some(u) = ULTIMO.get() {
        ULTIMO.set(Some(Avisos { cortado: u.cortado || a.cortado, sin_pestana: u.sin_pestana || a.sin_pestana }));
    }
}

/// Lee la salida de errores de yt-dlp entera, sin guardarla: de una vez, 64 KB como mucho.
pub fn leer_avisos(salida: impl Read) -> Avisos {
    leer_errores(salida).0
}

/// `leer_avisos` que ademas se queda con la ultima linea `ERROR:` (su principio): es lo que Python apunta como mensaje.
fn leer_errores(salida: impl Read) -> (Avisos, String) {
    let mut ultimo = String::new();
    const TROZO: u64 = 64 << 10;
    let mut r = std::io::BufReader::new(salida);
    let (mut a, mut linea, mut nueva, mut aviso, mut error) = (Avisos::default(), Vec::new(), true, false, false);
    loop {
        linea.clear();
        if !matches!(r.by_ref().take(TROZO).read_until(b'\n', &mut linea), Ok(n) if n > 0) {
            return (a, ultimo);
        }
        if nueva {
            (aviso, error) = (linea.starts_with(b"WARNING:"), linea.starts_with(b"ERROR:"));
        }
        nueva = linea.ends_with(b"\n");
        let t = String::from_utf8_lossy(&linea);
        a.cortado |= aviso && t.contains("Giving up");
        a.sin_pestana |= error && t.contains("does not have a");
        if error && t.starts_with("ERROR:") {
            ultimo = t.trim_end().chars().take(2000).collect();
        }
    }
}

/// El video directo (y la extraccion unica que lo trae) necesita resolver los retos de YouTube con `node`, si esta.
fn retos(args: &[String], hay_node: impl FnOnce() -> bool) -> &'static [&'static str] {
    if args.iter().any(|a| a == "-g" || a == "-f") && hay_node() {
        &["--js-runtimes", "node"]
    } else {
        &[]
    }
}

fn en_el_path(nombre: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(nombre).is_file()))
}

// ---------- texto y enlaces ----------

fn hexv(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// `%XX` y `+` de una consulta, como `parse_qs` (texto invalido = caracter de reemplazo).
pub fn decodificar_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut o: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                o.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => {
                if let (Some(h), Some(l)) = (hexv(b[i + 1]), hexv(b[i + 2])) {
                    o.push(h * 16 + l);
                    i += 3;
                } else {
                    o.push(b'%');
                    i += 1;
                }
            }
            x => {
                o.push(x);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// Como `urllib.parse.quote` (deja pasar letras, cifras, `_.-~` y `/`).
pub fn quote(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~' | b'/') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Los parametros de `?a=1&b=2`: el primer valor de cada nombre; los vacios no cuentan (como `parse_qs`).
pub fn consulta(ruta: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let Some((_, q)) = ruta.split_once('?') else { return m };
    for par in q.split('&') {
        let Some((k, v)) = par.split_once('=') else { continue };
        if v.is_empty() {
            continue;
        }
        m.entry(decodificar_url(k)).or_insert_with(|| decodificar_url(v));
    }
    m
}

/// Los primeros `n` caracteres (como `s[:n]` de Python).
pub fn recortar(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Como `bool(x)` de Python sobre un valor JSON.
pub fn verdad(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(Value::Number(n)) => n.as_f64().map_or(true, |f| f != 0.0),
        Some(Value::String(t)) => !t.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `\w` de Python (letras, cifras y `_`).
pub fn es_pal(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn solo(s: &str, min: usize, max: usize, vale: impl Fn(char) -> bool) -> bool {
    let n = s.chars().count();
    n >= min && n <= max && s.chars().all(vale)
}

/// `VID`: `^[\w-]{11}$`
pub fn es_vid(s: &str) -> bool {
    solo(s, 11, 11, |c| es_pal(c) || c == '-')
}

/// `ID_CANAL`: `^UC[\w-]{22}$`
pub fn es_id_canal(s: &str) -> bool {
    s.strip_prefix("UC").is_some_and(|r| solo(r, 22, 22, |c| es_pal(c) || c == '-'))
}

/// `CHAN`: `^(UC[\w-]{22}|@[\w.\-]{1,100})$`
pub fn es_chan(s: &str) -> bool {
    es_id_canal(s) || s.strip_prefix('@').is_some_and(|r| solo(r, 1, 100, |c| es_pal(c) || c == '.' || c == '-'))
}

/// `CANAL`: `^(UC[\w-]{22}|@[\w.-]{1,60})$`
pub fn es_canal(s: &str) -> bool {
    es_id_canal(s) || s.strip_prefix('@').is_some_and(|r| solo(r, 1, 60, |c| es_pal(c) || c == '.' || c == '-'))
}

/// `XID`: el ID de un video de PeerTube (`pt~instancia~uuid`) o de Internet Archive (`ia~nombre`).
pub fn es_xid(s: &str) -> bool {
    let p: Vec<&str> = s.split('~').collect();
    match p.as_slice() {
        ["pt", host, uuid] => solo(host, 4, 100, |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-') && solo(uuid, 36, 36, |c| matches!(c, '0'..='9' | 'a'..='f' | '-')),
        ["ia", id] => solo(id, 1, 100, |c| es_pal(c) || c == '.' || c == '-'),
        _ => false,
    }
}

/// `PTHOST`: un nombre de internet (`sitio.org`), nunca una direccion IP ni un nombre suelto de tu red.
pub fn es_host(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    let Some((fin, antes)) = p.split_last() else { return false };
    let letra = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    (4..=100).contains(&s.len())
        && !antes.is_empty()
        && (2..=24).contains(&fin.len())
        && fin.bytes().all(|c| c.is_ascii_lowercase())
        && antes.iter().all(|t| (1..=63).contains(&t.len()) && t.bytes().all(|c| letra(c) || c == b'-') && !t.starts_with('-') && !t.ends_with('-'))
}

// ---------- cache y yt-dlp ----------

/// `cached` de Python: 10 minutos; lo vacio (un fallo pasajero de YouTube) no se guarda.
pub fn con_cache(e: &Estado, clave: &str, ahora_ms: i64, f: impl FnOnce() -> Value) -> Value {
    {
        let c = e.cache.lock().unwrap_or_else(|x| x.into_inner());
        if let Some((t, v)) = c.get(clave) {
            if ahora_ms - *t < 600_000 {
                return v.clone();
            }
        }
    }
    let v = f();
    let mal = v.as_object().is_some_and(|o| (o.contains_key("title") && !verdad(o.get("title"))) || verdad(o.get("fallo")) || verdad(o.get("cortado")));
    if verdad(Some(&v)) && !mal {
        let mut c = e.cache.lock().unwrap_or_else(|x| x.into_inner());
        if c.len() > 2000 {
            c.clear(); // no crece sin fin
        }
        c.insert(clave.to_string(), (ahora_ms, v.clone()));
    }
    v
}

/// Los idiomas que se piden a YouTube (los de la app, en el orden de `idiomas::IDIOMAS`).
pub const IDIOMAS_YT: [&str; 7] = ["es", "en", "fr", "de", "zh-CN", "zh-TW", "ja"];

/// Solo esos siete; lo demas (o nada), español.
pub fn idioma_yt(x: &str) -> &'static str {
    IDIOMAS_YT.into_iter().find(|i| *i == x).unwrap_or("es")
}

/// El idioma de la app en la cookie `brota_idioma` que deja `index.html` (`Handler.idioma` de `server.py`).
pub(crate) fn idioma_de(p: &Peticion) -> &'static str {
    let valor = p.cab("Cookie").unwrap_or("").split(';').enumerate().find_map(|(i, c)| {
        let c = if i == 0 { c } else { c.trim_start() };
        let v = c.strip_prefix("brota_idioma=")?;
        let v: String = v.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        (!v.is_empty()).then_some(v)
    });
    idioma_yt(valor.as_deref().unwrap_or(""))
}

/// Pide a YouTube una lista con los titulos en el idioma de la app (`lista` de `server.py`). En español e ingles basta una
/// peticion. En los demas yt-dlp lee mal las cifras: la lista y las cifras se piden en ingles y de una segunda peticion,
/// en el idioma, solo se cogen los titulos.
pub fn lista_en<E>(hl: &str, pide: impl Fn(&str) -> Result<Value, E>) -> Result<Value, E> {
    lista_con(hl, pide, |_, _| {})
}

/// `lista_en` que ademas completa los titulos que falten (ver `titulos::originales`).
fn lista_con<E>(hl: &str, pide: impl Fn(&str) -> Result<Value, E>, completar: impl FnOnce(&mut std::collections::HashMap<String, Value>, &[String])) -> Result<Value, E> {
    if hl == "es" || hl == "en" {
        return pide(hl);
    }
    let mut d = pide("en")?;
    if d.get("entries").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        let traducida = pide(hl).unwrap_or(Value::Null);
        let mut titulos: std::collections::HashMap<String, Value> = traducida
            .get("entries")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|x| Some((x.get("id")?.as_str()?.to_string(), x.get("title").filter(|t| verdad(Some(t)))?.clone())))
            .collect();
        let ids: Vec<String> = d.get("entries").and_then(Value::as_array).into_iter().flatten().filter_map(|x| Some(x.get("id")?.as_str()?.to_string())).collect();
        completar(&mut titulos, &ids);
        for x in d.get_mut("entries").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(t) = x.get("id").and_then(Value::as_str).and_then(|i| titulos.get(i)) {
                x["title"] = (*t).clone();
            }
        }
    }
    Ok(d)
}

/// `lista_en` con el yt-dlp del servidor.
pub(crate) fn jlista(e: &Estado, hl: &str, args: &[String]) -> Value {
    let pide = |l: &str| {
        let mut a = args.to_vec();
        a.extend([txt("--extractor-args"), format!("youtube:lang={l}")]);
        Ok::<_, ()>(jget(e, &a))
    };
    lista_con(hl, pide, |titulos, ids| crate::titulos::originales(e, hl, titulos, ids)).unwrap_or_default()
}

/// yt-dlp en JSON; lo que llega vacio es `{}` y no rompe nada (`jget`).
pub fn jget(e: &Estado, args: &[String]) -> Value {
    let t = (e.ytdlp)(args);
    match serde_json::from_str::<Value>(t.trim()) {
        Ok(v) if v.as_object().is_some_and(|o| !o.is_empty()) => v,
        _ => json!({}),
    }
}

pub fn txt(x: &str) -> String {
    x.to_string()
}

/// Solo estas claves de un objeto (las que falten, `null`), en este orden.
pub fn elegir(o: &Value, claves: &[&str]) -> Value {
    let mut m = Map::new();
    for k in claves {
        m.insert((*k).to_string(), o.get(*k).cloned().unwrap_or(Value::Null));
    }
    Value::Object(m)
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn muchos_avisos_no_bloquean_a_yt_dlp() {
        // varios MB por la salida de errores, a medias con la respuesta: con una sola leida, el proceso se quedaria parado
        let programa = "import sys\nfor i in range(2000):\n sys.stderr.write('WARNING: ' + 'x' * 2000 + chr(10))\n sys.stdout.write('y' * 100)\nsys.stderr.write('z' * 300000 + chr(10))\nsys.stderr.write('WARNING: Giving up after 3 retries' + chr(10))";
        let python = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())).expect("hace falta Python");
        let mut c = Command::new(python);
        c.args(["-c", programa]);
        let (texto, avisos, fallo) = correr(c, true, Duration::from_secs(60));
        assert_eq!(fallo, None);
        assert_eq!(texto.len(), 200_000);
        assert_eq!(avisos, Avisos { cortado: true, sin_pestana: false });
    }

    #[test]
    fn un_yt_dlp_que_falla_dice_por_que() {
        let python = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())).expect("hace falta Python");
        let corre = |programa: &str, tope: u64| {
            let mut c = Command::new(python);
            c.args(["-c", programa]);
            correr(c, false, Duration::from_secs(tope)).2
        };
        let falla = "import sys\nsys.stderr.write('ERROR: primero' + chr(10) + 'ERROR: [youtube] x: Video unavailable' + chr(10))\nsys.exit(1)";
        assert_eq!(corre(falla, 60), Some(("DownloadError", "ERROR: [youtube] x: Video unavailable".to_string())));
        assert_eq!(corre("raise SystemExit(2)", 60).unwrap().0, "DownloadError");
        assert_eq!(corre("import time\ntime.sleep(30)", 1).unwrap().0, "TimeoutError");
        assert_eq!(correr(Command::new("no-existe-este-programa"), false, Duration::from_secs(1)).2.unwrap().0, "FileNotFoundError");
    }

    #[test]
    fn los_avisos_de_yt_dlp() {
        let lee = |t: &str| leer_avisos(t.as_bytes());
        assert!(lee("WARNING: [youtube:tab] Incomplete data. Giving up after 3 retries\n").cortado);
        assert!(lee("ERROR: [youtube:tab] @x: This channel does not have a shorts tab\n").sin_pestana);
        assert_eq!(lee("WARNING: Retrying (1/3)\n[info] Giving up\nWARNING: does not have a\n"), Avisos::default());
        // sin nadie escuchando no se apunta nada
        anotar_avisos(Avisos { cortado: true, sin_pestana: true });
        assert_eq!(con_avisos(|| ()).1, Avisos::default());
    }

    use super::*;

    #[test]
    fn node_solo_para_el_video_directo_y_si_esta() {
        let a = |x: &str| vec![x.to_string()];
        assert_eq!(retos(&a("-f"), || true), ["--js-runtimes", "node"]);
        assert_eq!(retos(&a("-g"), || true), ["--js-runtimes", "node"]);
        assert!(retos(&a("-f"), || false).is_empty());
        assert!(retos(&a("-J"), || true).is_empty());
    }

    #[test]
    fn consulta_como_parse_qs() {
        let c = consulta("/api/x?q=hola+mundo%21&id=abc&vacio=&q=otro&n");
        assert_eq!(c["q"], "hola mundo!");
        assert_eq!(c["id"], "abc");
        assert!(!c.contains_key("vacio") && !c.contains_key("n"));
        assert!(consulta("/api/x").is_empty());
        assert_eq!(consulta("/a?q=%C3%B1%zz")["q"], "ñ%zz");
    }

    #[test]
    fn quote_como_python() {
        assert_eq!(quote("a b/ñ&=~"), "a%20b/%C3%B1%26%3D~");
    }

    #[test]
    fn validadores() {
        assert!(es_vid("dQw4w9WgXcQ") && es_vid("abc_def-123"));
        assert!(!es_vid("corto") && !es_vid("dQw4w9WgXcQ1") && !es_vid("dQw4w9 gXcQ"));
        let uc = format!("UC{}", "a".repeat(22));
        assert!(es_chan(&uc) && es_canal(&uc) && es_id_canal(&uc));
        assert!(es_chan("@nombre.x-y") && es_canal("@nombre"));
        assert!(!es_chan("@") && !es_chan("UCcorto") && !es_canal(&format!("@{}", "a".repeat(61))) && es_chan(&format!("@{}", "a".repeat(61))));
        assert!(es_xid("pt~peertube.example.org~123e4567-e89b-12d3-a456-426614174000"));
        assert!(es_xid("ia~mi_video-1.mp4"));
        assert!(!es_xid("pt~PEER~123e4567") && !es_xid("ia~") && !es_xid("xx~a"));
    }

    #[test]
    fn verdad_de_python() {
        assert!(!verdad(None) && !verdad(Some(&json!(0))) && !verdad(Some(&json!(""))) && !verdad(Some(&json!([]))) && !verdad(Some(&json!({}))));
        assert!(verdad(Some(&json!(1))) && verdad(Some(&json!("a"))) && verdad(Some(&json!([0]))) && verdad(Some(&json!(0.5))));
    }
}
