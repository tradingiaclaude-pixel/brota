//! Rutas de lectura (T23 F1, paso 3b, bloque 1): `/api/suggest`, `/api/sponsor`, `/api/comments`, `/api/channel`,
//! `/api/img` y `/api/canal` (resumen, busqueda y curso de un canal ya analizado). Lo mismo que `server.py`, con los
//! mismos archivos (`canales/<id>.json`, `.cache-img/`). La red y yt-dlp vienen de `Estado` (se inyectan en las pruebas).
//!
//! Diferencias a proposito: la cache de imagenes usa sha256 en vez de sha1 (es solo una cache, se rehace sola);
//! las preguntas del curso reparten las opciones con un azar propio (fijo para cada video), no el de Python;
//! las tildes se quitan con una tabla de letras latinas (sin libreria de normalizacion Unicode).
use crate::canales;
use crate::cuentas::{self, sha256_hex, Error};
use crate::registro;
use crate::servidor::{json_con, same_site, token, vacio, Estado, Peticion, Respuesta};
use crate::web::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::cmp::Ordering;
use std::sync::OnceLock;

const CAMPOS_VIDEO: [&str; 7] = ["id", "title", "channel", "channel_id", "duration", "view_count", "live_status"];

/// `flat`: de una lista de yt-dlp, solo los videos con ID valido y solo estos campos.
pub fn plano(entradas: Option<&Value>) -> Vec<Value> {
    let Some(a) = entradas.and_then(|v| v.as_array()) else { return Vec::new() };
    a.iter().filter(|x| x.get("id").and_then(|i| i.as_str()).is_some_and(es_vid)).map(|x| elegir(x, &CAMPOS_VIDEO)).collect()
}

pub(crate) fn error_de(m: String) -> Error {
    Error::Disco(std::io::Error::new(std::io::ErrorKind::Other, m))
}

// ---------- sugerencias, SponsorBlock, comentarios, canal de YouTube, imagenes ----------

/// Sugerencias de busqueda de YouTube (predictor y corrector); sin red, lista vacia.
pub fn sugerencias(e: &Estado, q: &str, hl: &str, ahora_ms: i64) -> Value {
    if q.trim().is_empty() {
        return json!([]);
    }
    con_cache(e, &format!("g\u{1}{hl}\u{1}{q}"), ahora_ms, || {
        let url = format!("https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl={hl}&ie=utf-8&oe=utf-8&q={}", quote(q));
        let falla = |tipo: &str, m: String| {
            registro::registrar(&e.datos.raiz, "sugerencias de busqueda", tipo, &m);
            json!([])
        };
        let b = match (e.obtener)(&url, "Mozilla/5.0", 1 << 20, 5) {
            Ok(b) => b,
            Err(c) => {
                let (tipo, m) = registro::de_red(c);
                return falla(tipo, m);
            }
        };
        let v = match serde_json::from_slice::<Value>(&b) {
            Ok(v) => v,
            Err(x) => return falla("JSONDecodeError", x.to_string()),
        };
        match v.get(1).and_then(|x| x.as_array()) {
            Some(a) => Value::Array(a.iter().take(8).cloned().collect()),
            None => falla("IndexError", "respuesta con un formato inesperado".to_string()),
        }
    })
}

/// Tramos de publicidad segun SponsorBlock. Solo se envian 4 caracteres del hash, no el ID.
pub fn tramos(e: &Estado, vid: &str, ahora_ms: i64) -> Value {
    con_cache(e, &format!("sb\u{1}{vid}"), ahora_ms, || {
        let cats = "%5B%22sponsor%22%2C%20%22selfpromo%22%2C%20%22interaction%22%5D";
        let url = format!("https://sponsor.ajay.app/api/skipSegments/{}?categories={cats}", &sha256_hex(vid)[..4]);
        let falla = |tipo: &str, m: String| {
            registro::registrar(&e.datos.raiz, "tramos de SponsorBlock", tipo, &m);
            json!([])
        };
        let b = match (e.obtener)(&url, "OpenYouTube", 2 << 20, 6) {
            Ok(b) => b,
            Err(c) => {
                let (tipo, m) = registro::de_red(c);
                return falla(tipo, m); // 404 = el video no tiene tramos marcados
            }
        };
        let datos = match serde_json::from_slice::<Value>(&b) {
            Ok(Value::Array(a)) => a,
            Ok(_) => return falla("TypeError", "respuesta con un formato inesperado".to_string()),
            Err(x) => return falla("JSONDecodeError", x.to_string()),
        };
        let mut out = Vec::new();
        for d in datos.iter().filter(|d| d.get("videoID").and_then(|v| v.as_str()) == Some(vid)) {
            for s in d.get("segments").and_then(|s| s.as_array()).into_iter().flatten() {
                let mut t: Vec<Value> = s.get("segment").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                t.push(s.get("category").cloned().unwrap_or(Value::Null));
                out.push(Value::Array(t));
            }
        }
        Value::Array(out)
    })
}

/// Los comentarios de un video (solo los de primer nivel), aparte de la ficha.
pub fn comentarios(e: &Estado, vid: &str, ahora_ms: i64) -> Value {
    con_cache(e, &format!("cm\u{1}{vid}"), ahora_ms, || {
        let d = jget(
            e,
            &[txt("-J"), txt("--skip-download"), txt("--write-comments"), txt("--extractor-args"), txt("youtube:max_comments=40,40,0,0;comment_sort=top"),
              format!("https://www.youtube.com/watch?v={vid}")],
        );
        let lista: Vec<Value> = d
            .get("comments")
            .and_then(|c| c.as_array())
            .map(|a| a.iter().filter(|c| c.get("parent").and_then(|p| p.as_str()) == Some("root")).map(|c| elegir(c, &["author", "author_thumbnail", "text", "like_count", "_time_text", "is_pinned"])).collect())
            .unwrap_or_default();
        Value::Array(lista)
    })
}

fn cambiar_fin(u: &str, de: &str, a: &str) -> String {
    match u.strip_suffix(de) {
        Some(r) => format!("{r}{a}"),
        None => u.to_string(),
    }
}

const ESPERA_REINTENTO: std::time::Duration = std::time::Duration::from_secs(2);

/// La ficha de un canal de YouTube con sus videos (`channel` de `server.py`).
pub fn canal_yt(e: &Estado, cid: &str, tab: &str, n: i64, hl: &str, ahora_ms: i64) -> Value {
    canal_con(e, cid, tab, n, hl, false, ahora_ms)
}

/// Con `despues`, el canal sale ya en ingles y los titulos traducidos se piden detras.
#[allow(clippy::too_many_arguments)]
fn canal_con(e: &Estado, cid: &str, tab: &str, n: i64, hl: &str, despues: bool, ahora_ms: i64) -> Value {
    let clave = format!("c\u{1}{cid}\u{1}{tab}\u{1}{n}\u{1}{hl}{}", if despues { "\u{1}luego" } else { "" });
    let lengua = if despues { "en" } else { hl };
    let mut usados: Option<Vec<String>> = None;
    let mut r = con_cache(e, &clave, ahora_ms, || {
        let ruta = if cid.starts_with("UC") { format!("channel/{cid}") } else { cid.to_string() };
        let args = [format!("https://www.youtube.com/{ruta}/{tab}"), txt("--flat-playlist"), txt("-J"), txt("-I"), format!("1:{n}")];
        usados = Some(args.to_vec());
        // un solo reintento si viene vacio o cortado, y se queda el que mas traiga, como `channel` de `server.py`
        let cuantos = |d: &Value| d.get("entries").and_then(Value::as_array).map_or(0, Vec::len);
        let (mut d, mut completa, mut cortada) = (Value::Null, false, false);
        for intento in 0..2 {
            let (r, avisos) = con_avisos(|| jlista(e, lengua, &args));
            let hay = cuantos(&r);
            let sin_pestana = hay == 0 && avisos.sin_pestana;
            let cortada_r = avisos.cortado && (hay as i64) < n;
            if intento == 0 || hay >= cuantos(&d) {
                (d, cortada) = (r, cortada_r);
            }
            completa = sin_pestana || (hay > 0 && !cortada_r);
            if completa {
                break;
            }
            if intento == 0 {
                std::thread::sleep(ESPERA_REINTENTO);
            }
        }
        let mut miniaturas: HashMap<String, String> = HashMap::new();
        for t in d.get("thumbnails").and_then(|t| t.as_array()).into_iter().flatten() {
            if let (Some(i), Some(u)) = (t.get("id").and_then(|i| i.as_str()), t.get("url").and_then(|u| u.as_str())) {
                miniaturas.insert(i.to_string(), u.to_string());
            }
        }
        let mut vids = plano(d.get("entries"));
        for v in vids.iter_mut() {
            for (k, de) in [("channel", "channel"), ("channel_id", "channel_id")] {
                if !verdad(v.get(k)) {
                    v[k] = d.get(de).cloned().unwrap_or(Value::Null);
                }
            }
        }
        let imagen = |clave: &str, de: &str, a: &str| -> Value {
            let u = cambiar_fin(miniaturas.get(clave).map(String::as_str).unwrap_or(""), de, a);
            if u.is_empty() { Value::Null } else { json!(u) }
        };
        let g = |k: &str| d.get(k).cloned().unwrap_or(Value::Null);
        let sin_videos = vids.is_empty();
        let mut out = json!({"name": g("channel"), "id": g("channel_id"), "handle": g("uploader_id"), "followers": g("channel_follower_count"),
               "description": g("description"), "avatar": imagen("avatar_uncropped", "=s0", "=s176"), "banner": imagen("banner_uncropped", "=s0", "=w1707"),
               "videos": vids});
        if !completa && sin_videos {
            out["fallo"] = json!(true); // no es un canal sin videos: no ha cargado, y no se guarda
        } else if !completa && cortada {
            out["cortado"] = json!(true); // se enseña lo que llego, pero no se guarda
        }
        out
    });
    if let Some(args) = usados.filter(|_| despues) {
        crate::titulos::despues(e, hl, &clave, &mut r, args);
    }
    r
}

/// `true` solo si YouTube confirma con un 404 que el canal ya no existe; sin conexion, no se sabe (`false`).
pub fn canal_no_existe(e: &Estado, cid: &str, ahora_ms: i64) -> bool {
    let r = con_cache(e, &format!("c404\u{1}{cid}"), ahora_ms, || {
        match (e.obtener)(&format!("https://www.youtube.com/channel/{cid}"), "Mozilla/5.0", 1024, 8) {
            Err(Some(404)) => json!(true),
            Err(None) => {
                let (tipo, m) = registro::de_red(None);
                registro::registrar(&e.datos.raiz, "comprobar un canal", tipo, &m);
                json!(false)
            }
            _ => json!(false),
        }
    });
    r == json!(true)
}

pub fn imagen_ok(u: &str) -> bool {
    ["https://yt3.googleusercontent.com/", "https://yt3.ggpht.com/", "https://i.ytimg.com/"].iter().any(|p| u.starts_with(p))
}

/// Fotos de canales y comentarios: se bajan una vez y se guardan en `.cache-img/` (Google limita las peticiones repetidas).
/// `guardar = false` para invitados sin perfil: las ven, pero no pueden llenar el disco con direcciones inventadas.
pub fn imagen(e: &Estado, u: &str, guardar: bool) -> Result<Vec<u8>, String> {
    let ruta = e.datos.raiz.join(".cache-img").join(sha256_hex(u));
    if ruta.exists() {
        return std::fs::read(&ruta).map_err(|x| x.to_string());
    }
    let datos = (e.obtener)(u, "Mozilla/5.0", 3 << 20, 10).map_err(|_| "No se ha podido bajar la imagen".to_string())?;
    if guardar {
        if let Some(p) = ruta.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        // se escribe aparte y se publica entera: otra peticion no lee una foto a medias
        let tmp = ruta.with_extension(format!("{}-{}.tmp", std::process::id(), crate::cuentas::token_hex(4)));
        if let Err(x) = std::fs::write(&tmp, &datos).and_then(|_| std::fs::rename(&tmp, &ruta)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(x.to_string());
        }
    }
    Ok(datos)
}

// ---------- un canal analizado: resumen, busqueda y curso (leen `canales/<id>.json`, no piden nada a YouTube) ----------

const GH_NO: [&str; 9] = ["sponsors", "features", "about", "orgs", "topics", "settings", "marketplace", "login", "pricing"];

fn archivo_canal(e: &Estado, cid: &str) -> Value {
    e.datos.leer(&format!("canales/{cid}.json"), Value::Null).unwrap_or(Value::Null)
}

fn cadena<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn clase_repo(c: char) -> bool {
    es_pal(c) || c == '.' || c == '-'
}

/// `github\.com/([\w.-]+)/([\w.-]+)` (`findall`).
fn repos_en(t: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut resto = t;
    while let Some(i) = resto.find("github.com/") {
        let tras = &resto[i + 11..];
        let owner: String = tras.chars().take_while(|c| clase_repo(*c)).collect();
        let despues = &tras[owner.len()..];
        if !owner.is_empty() && despues.starts_with('/') {
            let repo: String = despues[1..].chars().take_while(|c| clase_repo(*c)).collect();
            if !repo.is_empty() {
                let fin = owner.len() + 1 + repo.len();
                out.push((owner, repo));
                resto = &tras[fin..];
                continue;
            }
        }
        resto = &resto[i + 1..];
    }
    out
}

fn esquema(c: &[char], i: usize) -> Option<usize> {
    for pre in ["https://", "http://"] {
        let p: Vec<char> = pre.chars().collect();
        if c.len() >= i + p.len() && c[i..i + p.len()] == p[..] {
            return Some(i + p.len());
        }
    }
    None
}

/// `([\w.-]+\.\w+)` desde `k`: devuelve el texto y donde acaba.
fn nombre_de_host(c: &[char], k: usize) -> Option<(String, usize)> {
    let mut r = k;
    while r < c.len() && clase_repo(c[r]) {
        r += 1;
    }
    let corrida = &c[k..r];
    let mut p = corrida.len();
    while p > 1 {
        p -= 1;
        if corrida[p] == '.' && p + 1 < corrida.len() && es_pal(corrida[p + 1]) {
            let mut fin = p + 1;
            while fin < corrida.len() && es_pal(corrida[fin]) {
                fin += 1;
            }
            return Some((corrida[..fin].iter().collect(), k + fin));
        }
    }
    None
}

/// `https?://(?:www\.)?([\w.-]+\.\w+)` (`findall`).
fn hosts_en(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if let Some(j) = esquema(&c, i) {
            let con_www = c.len() >= j + 4 && c[j..j + 4].iter().collect::<String>() == "www.";
            let r = if con_www { nombre_de_host(&c, j + 4).or_else(|| nombre_de_host(&c, j)) } else { nombre_de_host(&c, j) };
            if let Some((h, fin)) = r {
                out.push(h);
                i = fin;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn calcular_resumen(e: &Estado, cid: &str) -> Value {
    let d = archivo_canal(e, cid);
    if !verdad(Some(&d)) {
        return json!({"analizado": false});
    }
    let sin: Vec<Value> = Vec::new();
    let videos = d.get("videos").and_then(|v| v.as_array()).unwrap_or(&sin);
    let mut repos: Vec<(String, String, Vec<Value>)> = Vec::new(); // clave en minusculas, nombre, videos
    let mut indice: HashMap<String, usize> = HashMap::new();
    let mut dominios: Vec<(String, usize)> = Vec::new();
    for v in videos {
        let desc = cadena(v, "description");
        let mut vistos: Vec<(String, String)> = Vec::new();
        for (owner, repo) in repos_en(desc) {
            if vistos.contains(&(owner.clone(), repo.clone())) {
                continue;
            }
            vistos.push((owner.clone(), repo.clone()));
            if GH_NO.contains(&owner.to_lowercase().as_str()) {
                continue;
            }
            let limpio = repo.trim_end_matches('.');
            let limpio = limpio.strip_suffix(".git").unwrap_or(limpio);
            let k = format!("{owner}/{limpio}");
            let clave = k.to_lowercase();
            let i = match indice.get(&clave) {
                Some(i) => *i,
                None => {
                    repos.push((clave.clone(), k.clone(), Vec::new()));
                    indice.insert(clave, repos.len() - 1);
                    repos.len() - 1
                }
            };
            repos[i].2.push(json!({"id": v.get("id").cloned().unwrap_or(Value::Null), "title": v.get("title").cloned().unwrap_or(Value::Null)}));
        }
        let mut hs: Vec<String> = Vec::new();
        for h in hosts_en(desc) {
            let h = h.to_lowercase();
            if !hs.contains(&h) {
                hs.push(h);
            }
        }
        for h in hs {
            match dominios.iter_mut().find(|x| x.0 == h) {
                Some(x) => x.1 += 1,
                None => dominios.push((h, 1)),
            }
        }
    }
    repos.sort_by(|a, b| b.2.len().cmp(&a.2.len()));
    dominios.sort_by(|a, b| b.1.cmp(&a.1));
    let info = d.get("repos_info");
    let repos_json: Vec<Value> = repos
        .iter()
        .take(60)
        .map(|(k, nombre, vs)| json!({"repo": nombre, "videos": vs, "info": info.and_then(|i| i.get(k.as_str())).cloned().unwrap_or(Value::Null)}))
        .collect();
    let dominios_json: Vec<Value> = dominios.iter().take(18).filter(|(h, _)| !["youtube.com", "youtu.be", "github.com"].contains(&h.as_str())).take(15).map(|(h, n)| json!([h, n])).collect();
    let ruta = e.datos.raiz.join("canales").join(format!("{cid}.json"));
    json!({"analizado": true, "name": d.get("name").cloned().unwrap_or(Value::Null), "t": d.get("t").cloned().unwrap_or(Value::Null), "videos": videos.len(),
           "pendientes": d.get("pendientes").cloned().unwrap_or(json!(0)), "con_texto": videos.iter().filter(|v| verdad(v.get("frases"))).count(),
           "repos": repos_json, "dominios": dominios_json, "ruta": ruta.to_string_lossy()})
}

/// El resumen de un canal analizado (repos, dominios, cuantos videos); se rehace solo si el archivo cambia.
pub fn resumen(e: &Estado, cid: &str) -> Value {
    let ruta = e.datos.raiz.join("canales").join(format!("{cid}.json"));
    let cambio = std::fs::metadata(&ruta).and_then(|x| x.modified()).ok();
    if let Some(m) = cambio {
        let c = e.resumenes.lock().unwrap_or_else(|x| x.into_inner());
        if let Some((t, v)) = c.get(cid) {
            if *t == m {
                return v.clone();
            }
        }
    }
    let v = calcular_resumen(e, cid);
    if let Some(m) = cambio {
        e.resumenes.lock().unwrap_or_else(|x| x.into_inner()).insert(cid.to_string(), (m, v.clone()));
    }
    v
}

fn frases_de(v: &Value) -> Vec<(Value, String)> {
    v.get("frases")
        .and_then(|f| f.as_array())
        .map(|a| a.iter().map(|x| (x.get(0).cloned().unwrap_or(Value::Null), x.get(1).and_then(|t| t.as_str()).unwrap_or("").to_string())).collect())
        .unwrap_or_default()
}

/// Donde se dice algo: en que video y en que segundo (o en su titulo o descripcion).
pub fn buscar(e: &Estado, cid: &str, q: &str) -> Value {
    let d = archivo_canal(e, cid);
    let bajo = q.to_lowercase();
    let mut palabras_q: Vec<String> = Vec::new();
    let mut actual = String::new();
    for c in bajo.chars().chain(std::iter::once(' ')) {
        if es_pal(c) {
            actual.push(c);
        } else {
            if actual.chars().count() > 1 {
                palabras_q.push(actual.clone());
            }
            actual.clear();
        }
    }
    if palabras_q.is_empty() {
        return json!([]);
    }
    let sin: Vec<Value> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for v in d.get("videos").and_then(|v| v.as_array()).unwrap_or(&sin) {
        let titulo = cadena(v, "title").to_lowercase();
        let desc = cadena(v, "description");
        let desc_bajo = desc.to_lowercase();
        if palabras_q.iter().all(|w| titulo.contains(w.as_str()) || desc_bajo.contains(w.as_str())) {
            out.push(json!({"id": v.get("id").cloned().unwrap_or(Value::Null), "title": v.get("title").cloned().unwrap_or(Value::Null), "t": 0, "texto": recortar(desc, 160)}));
        }
        let fr = frases_de(v);
        for i in 0..fr.len() {
            let sig = if i + 1 < fr.len() { fr[i + 1].1.as_str() } else { "" };
            let texto = format!("{} {}", fr[i].1, sig);
            let t_bajo = texto.to_lowercase();
            if palabras_q.iter().all(|w| t_bajo.contains(w.as_str())) {
                let t = if fr[i].1.to_lowercase().contains(palabras_q[0].as_str()) || i + 1 >= fr.len() { fr[i].0.clone() } else { fr[i + 1].0.clone() };
                out.push(json!({"id": v.get("id").cloned().unwrap_or(Value::Null), "title": v.get("title").cloned().unwrap_or(Value::Null), "t": t, "texto": recortar(&texto, 200)}));
                break; // la primera vez que lo dice en cada video
            }
        }
        if out.len() >= 60 {
            break;
        }
    }
    Value::Array(out)
}

const STOPW: &str = "para pero como porque cuando donde este esta estos estas este eso esos esas aqui alli algo alguien algun alguna mucho mucha muchos
muchas poco otra otro otros otras todo toda todos todas tambien entonces ahora antes despues bien vale bueno pues hacer hace hago hacemos tiene tienen
tengo tenemos puede pueden puedo podemos sobre entre desde hasta hacia tanto cada mismo misma muy menos mas solo siempre nunca vamos vais van voy
estamos estan estoy estaba sido sera seria hemos habia haber hay ser son era eran porque que quien cual cuales cosa cosas tipo forma parte manera
video videos canal gente vez veces dia dias año años aquí ahí luego ya the and that this with from have what your just like they about there their
would could should which when were been will into more some than then them these those very also here because know think going really right";

fn palabras_vacias() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| STOPW.split_whitespace().collect())
}

fn sin_tilde(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        x => x,
    }
}

/// Palabras de 4 letras o mas, sin tildes ni mayusculas ni las de uso comun (`_pal`).
pub fn palabras(t: &str) -> Vec<String> {
    let norm: String = t.chars().flat_map(|c| c.to_lowercase()).map(sin_tilde).collect();
    let mut out = Vec::new();
    let mut actual = String::new();
    for c in norm.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_lowercase() {
            actual.push(c);
        } else {
            if actual.len() >= 4 && !palabras_vacias().contains(actual.as_str()) {
                out.push(actual.clone());
            }
            actual.clear();
        }
    }
    out
}

/// Un azar fijo para cada video (xorshift64*): las mismas opciones cada vez que se pide el curso.
struct Azar(u64);

impl Azar {
    fn desde(texto: &str) -> Azar {
        let h = Sha256::digest(texto.as_bytes());
        let mut b = [0u8; 8];
        b.copy_from_slice(&h[..8]);
        Azar(u64::from_le_bytes(b) | 1)
    }
    fn siguiente(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Un numero de 0 a `n - 1` (`n` mayor que 0).
    fn hasta(&mut self, n: usize) -> usize {
        (self.siguiente() % n as u64) as usize
    }
}

fn volcar(out: &mut String, pal: &mut String, w: &str) {
    if !pal.is_empty() {
        if palabras(pal) == vec![w.to_string()] {
            out.push_str("____");
        } else {
            out.push_str(pal);
        }
        pal.clear();
    }
}

/// La frase con la palabra `w` tapada.
fn tapar(t: &str, w: &str) -> String {
    let mut out = String::new();
    let mut pal = String::new();
    for c in t.chars() {
        if es_pal(c) {
            pal.push(c);
        } else {
            volcar(&mut out, &mut pal, w);
            out.push(c);
        }
    }
    volcar(&mut out, &mut pal, w);
    out
}

/// Una frase del video con un concepto tapado y el segundo exacto para volver a oirla.
fn pregunta(fr: &[(Value, String)], conceptos: &[String], otros: &[String], azar: &mut Azar) -> Value {
    for w in conceptos {
        for i in 0..fr.len() {
            let fin = (i + 2).min(fr.len());
            let texto = fr[i..fin].iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" ");
            let n = texto.split_whitespace().count();
            if (8..=50).contains(&n) && palabras(&texto).contains(w) {
                let mut pool: Vec<String> = otros.iter().filter(|o| *o != w).cloned().collect();
                let k = pool.len().min(3);
                let mut opciones = vec![w.clone()];
                for j in 0..k {
                    let r = j + azar.hasta(pool.len() - j);
                    pool.swap(j, r);
                    opciones.push(pool[j].clone());
                }
                for j in (1..opciones.len()).rev() {
                    let r = azar.hasta(j + 1);
                    opciones.swap(j, r);
                }
                return json!({"texto": tapar(&texto, w), "respuesta": w, "opciones": opciones, "t": fr[i].0});
            }
        }
    }
    Value::Null
}

pub(crate) fn redondear(x: f64, cifras: usize) -> f64 {
    format!("{x:.cifras$}").parse::<f64>().unwrap_or(x)
}

fn contar(ps: Vec<String>) -> Vec<(String, usize)> {
    let mut idx: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<(String, usize)> = Vec::new();
    for p in ps {
        match idx.get(&p) {
            Some(&i) => out[i].1 += 1,
            None => {
                idx.insert(p.clone(), out.len());
                out.push((p, 1));
            }
        }
    }
    out
}

fn fecha_de(v: &Value) -> String {
    cadena(v, "date").to_string()
}

/// Un canal ya analizado, convertido en curso: TF-IDF sobre `canales/<id>.json` (sin pedir nada a YouTube). Un concepto es
/// «base» si sale antes y en mas videos; los videos van de lo basico a lo avanzado y cada uno trae una pregunta de rellenar el hueco.
pub fn curso(e: &Estado, cid: &str) -> Value {
    const CONCEPTOS: usize = 6;
    let d = archivo_canal(e, cid);
    let mut vids: Vec<&Value> = d.get("videos").and_then(|v| v.as_array()).map(|a| a.iter().filter(|v| verdad(v.get("frases"))).collect()).unwrap_or_default();
    vids.sort_by_key(|v| fecha_de(v));
    if vids.len() < 3 {
        return json!({"curso": false, "motivo": "Hacen falta al menos 3 vídeos analizados con subtítulos."});
    }
    let n = vids.len();
    let tf: Vec<Vec<(String, usize)>> = vids
        .iter()
        .map(|v| {
            let texto = frases_de(v).iter().map(|f| f.1.clone()).collect::<Vec<_>>().join(" ") + " " + cadena(v, "title");
            contar(palabras(&texto))
        })
        .collect();
    let mut df: HashMap<String, usize> = HashMap::new();
    let mut orden: Vec<String> = Vec::new();
    let mut primero: HashMap<String, usize> = HashMap::new();
    for (i, c) in tf.iter().enumerate() {
        for (w, _) in c {
            let cuenta = df.entry(w.clone()).or_insert(0);
            if *cuenta == 0 {
                orden.push(w.clone());
                primero.insert(w.clone(), i);
            }
            *cuenta += 1;
        }
    }
    let nf = n as f64;
    let idf: HashMap<String, f64> = df.iter().map(|(w, k)| (w.clone(), (nf / *k as f64).ln() + 1.0)).collect();
    let base: HashMap<String, f64> = df.iter().map(|(w, k)| (w.clone(), 0.6 * *k as f64 / nf + 0.4 * (1.0 - primero[w] as f64 / nf))).collect();
    let mut mas_comunes: Vec<&String> = orden.iter().collect();
    mas_comunes.sort_by(|a, b| df[*b].cmp(&df[*a]));
    mas_comunes.truncate(200);
    let mut lecciones: Vec<(Value, f64, String)> = Vec::new();
    for (v, c) in vids.iter().zip(tf.iter()) {
        let total = c.iter().map(|x| x.1).sum::<usize>().max(1) as f64;
        let mejores = |filtro: &dyn Fn(usize) -> bool| -> Vec<String> {
            let mut l: Vec<(&String, f64)> = c.iter().filter(|(w, _)| filtro(df[w])).map(|(w, k)| (w, *k as f64 / total * idf[w])).collect();
            l.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
            l.into_iter().take(CONCEPTOS).map(|x| x.0.clone()).collect()
        };
        let top = mejores(&|k| k >= 2 && k < n);
        let propios = mejores(&|k| k < n);
        if top.is_empty() {
            continue;
        }
        let nivel = redondear(top.iter().map(|w| base[w]).sum::<f64>() / top.len() as f64, 3);
        let otros: Vec<String> = mas_comunes.iter().filter(|w| !top.contains(**w)).map(|w| (*w).clone()).collect();
        let id = cadena(v, "id");
        let mut azar = Azar::desde(id);
        let p = pregunta(&frases_de(v), &propios, &otros, &mut azar);
        let fecha = fecha_de(v);
        lecciones.push((json!({"id": v.get("id").cloned().unwrap_or(Value::Null), "title": v.get("title").cloned().unwrap_or(Value::Null),
                               "date": v.get("date").cloned().unwrap_or(Value::Null), "conceptos": top, "nivel": nivel, "pregunta": p}), nivel, fecha));
    }
    lecciones.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal).then_with(|| a.2.cmp(&b.2)));
    let mut basicas: Vec<&String> = orden.iter().collect();
    basicas.sort_by(|a, b| base[*b].partial_cmp(&base[*a]).unwrap_or(Ordering::Equal));
    let base_json: Vec<&String> = basicas.into_iter().filter(|w| df[*w] >= 2).take(12).collect();
    json!({"curso": true, "name": d.get("name").cloned().unwrap_or(Value::Null), "lecciones": lecciones.into_iter().map(|x| x.0).collect::<Vec<_>>(), "base": base_json})
}

// ---------- las rutas ----------

fn param<'a>(q: &'a HashMap<String, String>, k: &str) -> &'a str {
    q.get(k).map(String::as_str).unwrap_or("")
}

pub(crate) fn r_suggest(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    Ok(json_con(200, &sugerencias(e, &recortar(param(&q, "q"), 100), idioma_de(p), ahora_ms), None))
}

pub(crate) fn r_sponsor(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let vid = param(&q, "id");
    if !es_vid(vid) {
        return Ok(vacio(400));
    }
    Ok(json_con(200, &tramos(e, vid, ahora_ms), None))
}

pub(crate) fn r_comments(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let vid = param(&q, "id");
    if es_xid(vid) {
        return Ok(json_con(200, &json!([]), None)); // los comentarios de PeerTube y de Internet Archive se ven en su pagina
    }
    if !es_vid(vid) {
        return Ok(vacio(400));
    }
    Ok(json_con(200, &comentarios(e, vid, ahora_ms), None))
}

pub(crate) fn r_img(e: &Estado, p: &Peticion) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let u = param(&q, "u");
    if !imagen_ok(u) {
        return Ok(vacio(400));
    }
    let yo = cuentas::quien(&e.datos, token(p).as_deref())?;
    let cuerpo = imagen(e, u, !e.invitado(p) || yo.is_some()).map_err(error_de)?;
    Ok(Respuesta { codigo: 200, tipo: "image/jpeg", cuerpo, cookie: None, extra: vec![("Cache-Control", "max-age=604800".to_string())], archivo: None })
}

pub(crate) fn r_channel(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let cid = param(&q, "id");
    let tab = q.get("tab").map(String::as_str).unwrap_or("videos");
    if !es_chan(cid) || !["videos", "shorts", "streams"].contains(&tab) {
        return Ok(vacio(400));
    }
    let n: i64 = match q.get("n") {
        None => 30,
        Some(s) => s.trim().parse().map_err(|_| Error::Aviso(format!("invalid literal for int() with base 10: '{s}'")))?,
    };
    let hl = idioma_de(p);
    let despues = q.contains_key("luego") && !matches!(hl, "es" | "en");
    let d = canal_con(e, cid, tab, n.min(60), hl, despues, ahora_ms);
    if !verdad(d.get("name")) && !verdad(d.get("videos")) && cid.starts_with("UC") && canal_no_existe(e, cid, ahora_ms) {
        return Ok(vacio(404)); // solo con el 404 de YouTube: sin conexion no se dice que el canal ya no existe
    }
    Ok(json_con(200, &d, None))
}

pub(crate) fn r_canal(e: &Estado, p: &Peticion) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let cid = param(&q, "id");
    if !es_canal(cid) {
        return Ok(vacio(400));
    }
    if (q.contains_key("empezar") || q.contains_key("repos")) && !same_site(p) {
        return Ok(vacio(403)); // otra web no puede lanzar analisis contra YouTube desde tu navegador
    }
    if q.contains_key("empezar") && !e.invitado(p) {
        let tanda = match q.get("max") {
            None => canales::TANDA,
            Some(m) if !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()) => (m.parse::<usize>().unwrap_or(usize::MAX)).clamp(1, canales::TANDA),
            Some(_) => canales::TANDA,
        };
        canales::lanzar_analisis(e, cid, tanda);
    }
    if q.contains_key("repos") && !e.invitado(p) {
        canales::repos_info(e, cid); // la explicacion de sus repositorios, para el prompt para Claude
    }
    if let Some(texto) = q.get("q") {
        return Ok(json_con(200, &buscar(e, cid, texto), None));
    }
    if q.contains_key("curso") {
        return Ok(json_con(200, &curso(e, cid), None));
    }
    let mut cuerpo = e.trabajos.lock().unwrap_or_else(|x| x.into_inner()).get(cid).cloned().unwrap_or_else(|| json!({"activo": false}));
    if let (Some(o), Some(r)) = (cuerpo.as_object_mut(), resumen(e, cid).as_object()) {
        for (k, v) in r {
            o.insert(k.clone(), v.clone());
        }
    }
    Ok(json_con(200, &cuerpo, None))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn repos_y_hosts_de_una_descripcion() {
        let t = "Codigo: https://github.com/Ana/repo-uno.git y github.com/sponsors/x/y, https://www.Ejemplo.org/a http://sub.sitio.com:8080/z";
        assert_eq!(repos_en(t), vec![("Ana".to_string(), "repo-uno.git".to_string()), ("sponsors".to_string(), "x".to_string())]);
        assert_eq!(hosts_en(t), vec!["github.com", "Ejemplo.org", "sub.sitio.com"]);
        assert!(hosts_en("sin enlaces").is_empty());
    }

    #[test]
    fn palabras_sin_tildes_ni_comunes() {
        assert_eq!(palabras("Árbol, ÁRBOLES y camión; que para el sol"), vec!["arbol", "arboles", "camion"]);
    }

    #[test]
    fn tapar_una_palabra() {
        assert_eq!(tapar("El camión rojo, el Camion azul", "camion"), "El ____ rojo, el ____ azul");
    }

    #[test]
    fn el_azar_es_fijo_para_cada_id() {
        let (mut a, mut b, mut c) = (Azar::desde("v1"), Azar::desde("v1"), Azar::desde("v2"));
        let (x, y, z) = (a.siguiente(), b.siguiente(), c.siguiente());
        assert_eq!(x, y);
        assert_ne!(x, z);
        assert!(Azar::desde("v1").hasta(3) < 3);
    }
}
