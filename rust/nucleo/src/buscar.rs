//! `GET /api/search` (T23 F1): buscar en YouTube, PeerTube (con SepiaSearch) e Internet Archive y mezclar los
//! resultados. Lo mismo que `search`, `peertube`, `archivo` y `buscar` de `server.py`. El perfil infantil no pasa por
//! aqui: lo aplica la pagina (añade «para niños» a la busqueda y apaga Internet Archive).
use crate::cuentas::Error;
use crate::lectura::{error_de, plano};
use crate::servidor::{json_con, Estado, Peticion, Respuesta};
use crate::web::*;
use serde_json::{json, Value};

/// yt-dlp: por relevancia o, con `sort=date`, lo subido esta semana (si hay poco, este mes).
/// Con `despues`, la lista sale ya en ingles y los titulos traducidos se piden detras.
fn youtube(e: &Estado, q: &str, n: i64, sort: &str, hl: &str, despues: bool, ahora_ms: i64) -> Value {
    let clave = if despues { json!(["s", q, n, sort, hl, true]) } else { json!(["s", q, n, sort, hl]) }.to_string();
    let lengua = if despues { "en" } else { hl };
    let mut usados: Option<Vec<String>> = None; // los argumentos de la lista que se ha dado, para pedir sus titulos
    let mut v = con_cache(e, &clave, ahora_ms, || {
        if sort == "date" {
            for sp in ["EgIIAw%3D%3D", "EgIIBA%3D%3D"] {
                let url = format!("https://www.youtube.com/results?search_query={}&sp={sp}", quote(q));
                let args = [url, txt("--flat-playlist"), txt("-J"), txt("-I"), format!("1:{n}")];
                let d = jlista(e, lengua, &args);
                let l = plano(d.get("entries"));
                if l.len() as i64 >= n.min(8) {
                    usados = Some(args.to_vec());
                    return Value::Array(l);
                }
            }
        }
        let args = [format!("ytsearch{n}:{q}"), txt("--flat-playlist"), txt("-J")];
        let d = jlista(e, lengua, &args);
        usados = Some(args.to_vec());
        Value::Array(plano(d.get("entries"))) // y si no, por relevancia: nunca una pagina vacia
    });
    if let Some(args) = usados.filter(|_| despues) {
        crate::titulos::despues(e, hl, &clave, &mut v, args);
    }
    v
}

/// Pide la lista a otra fuente y la convierte; si falla, se apunta en `brota.log` como `donde` y queda vacia.
fn de_fuente(e: &Estado, url: &str, donde: &str, convertir: impl FnOnce(&Value) -> Option<Vec<Value>>) -> Vec<Value> {
    let falla = |tipo: &str, m: String| {
        crate::registro::registrar(&e.datos.raiz, donde, tipo, &m);
        Vec::new()
    };
    let b = match (e.obtener)(url, "Brota", 2 << 20, 8) {
        Ok(b) => b,
        Err(c) => {
            let (tipo, m) = crate::registro::de_red(c);
            return falla(tipo, m);
        }
    };
    match serde_json::from_str::<Value>(&String::from_utf8_lossy(&b)) {
        Ok(d) => convertir(&d).unwrap_or_else(|| falla("TypeError", "respuesta con un formato inesperado".to_string())),
        Err(x) => falla("JSONDecodeError", x.to_string()),
    }
}

/// `(x.get(clave) or {})`: un objeto, o nada. `None` = tiene otra cosa (en Python, un error que anula la fuente).
fn sub<'a>(x: &'a Value, clave: &str) -> Option<Option<&'a Value>> {
    let v = x.get(clave);
    match v {
        _ if !verdad(v) => Some(None),
        Some(o) if o.is_object() => Some(Some(o)),
        _ => None,
    }
}

/// `(x.get(clave) or "")` cuando tiene que ser un texto.
fn texto<'a>(x: Option<&'a Value>, clave: &str) -> Option<&'a str> {
    let v = x.and_then(|x| x.get(clave));
    if !verdad(v) {
        return Some("");
    }
    v.and_then(Value::as_str)
}

/// `(x.get(clave) or [])` cuando se recorre: una lista; `None` = no se puede recorrer como lista de objetos.
fn lista<'a>(x: Option<&'a Value>, clave: &str) -> Option<&'a [Value]> {
    let v = x.and_then(|x| x.get(clave));
    if !verdad(v) {
        return Some(&[]);
    }
    v.and_then(Value::as_array).map(Vec::as_slice)
}

fn o_nada(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or(Value::Null)
}

fn de_peertube(d: &Value) -> Option<Vec<Value>> {
    if !d.is_object() {
        return None;
    }
    let mut o = Vec::new();
    for v in lista(Some(d), "data")? {
        if !v.is_object() {
            return None;
        }
        let cuenta = sub(v, "account")?;
        let host = texto(cuenta, "host")?.to_lowercase();
        if verdad(v.get("nsfw")) || verdad(v.get("isLive")) || !es_host(&host) {
            continue;
        }
        let uuid = texto(Some(v), "uuid")?;
        if uuid.len() != 36 || !uuid.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f' | b'-')) {
            continue;
        }
        let de_canal = sub(v, "channel")?.and_then(|c| c.get("displayName"));
        let canal = if verdad(de_canal) { de_canal } else { cuenta.and_then(|c| c.get("displayName")) };
        let mini = texto(Some(v), "thumbnailUrl")?;
        let ruta = v.get("thumbnailPath").and_then(Value::as_str).filter(|r| r.starts_with("/lazy-static/"));
        o.push(json!({
            "id": format!("pt~{host}~{uuid}"), "title": o_nada(v.get("name")), "channel": o_nada(canal), "channel_id": null,
            "duration": o_nada(v.get("duration")), "view_count": o_nada(v.get("views")),
            "thumb": if mini.starts_with("https://") { json!(mini) } else { Value::Null },
            "thumb2": ruta.map(|r| format!("https://{host}{r}")), // si el proxy de SepiaSearch falla, la de su instancia
        }));
    }
    Some(o)
}

fn peertube(e: &Estado, q: &str, n: i64, sort: &str, ahora_ms: i64) -> Value {
    con_cache(e, &json!(["pt", q, n, sort]).to_string(), ahora_ms, || {
        let orden = if sort == "date" { "-publishedAt" } else { "-match" };
        let url = format!("https://sepiasearch.org/api/v1/search/videos?search={}&start=0&count={n}&nsfw=false&sort={orden}", quote(q));
        // PeerTube o SepiaSearch caidos: el resto de fuentes sigue (una lista vacia no se guarda)
        Value::Array(de_fuente(e, &url, "busqueda PeerTube", de_peertube))
    })
}

/// «6:21», «01:02:03» o «381.5» → segundos. `Err` = el numero no cabe (en Python se cae la fuente entera).
pub(crate) fn segundos(t: Option<&Value>) -> Result<Value, ()> {
    if !verdad(t) {
        return Ok(Value::Null);
    }
    let s = match t {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Ok(Value::Null),
    };
    let mut total = 0.0_f64;
    for (i, x) in s.split(':').rev().enumerate() {
        let Ok(x) = x.trim().parse::<f64>() else { return Ok(Value::Null) };
        total += x * 60_f64.powi(i.min(1000) as i32);
    }
    if total.is_nan() {
        Ok(Value::Null)
    } else if total.abs() < 9e18 {
        Ok(json!(total as i64))
    } else {
        Err(())
    }
}

/// Las cadenas de una lista unidas con `sep`; `None` si hay algo que no es un texto.
fn unir(a: &[Value], sep: &str) -> Option<String> {
    a.iter().map(Value::as_str).collect::<Option<Vec<_>>>().map(|v| v.join(sep))
}

fn de_archivo(d: &Value) -> Option<Vec<Value>> {
    if !d.is_object() {
        return None;
    }
    let mut o = Vec::new();
    for x in lista(sub(d, "response")?, "docs")? {
        if !x.is_object() {
            return None;
        }
        let id = texto(Some(x), "identifier")?;
        if id.is_empty() || id.chars().count() > 100 || !id.chars().all(|c| es_pal(c) || c == '.' || c == '-') {
            continue;
        }
        let licencia = match x.get("licenseurl") {
            Some(Value::Array(a)) => unir(a, " ")?,
            Some(Value::String(s)) => s.clone(),
            v if verdad(v) => o_nada(v).to_string(),
            _ => String::new(),
        };
        if !licencia.contains("creativecommons") && !licencia.contains("publicdomain") {
            continue; // el filtro de Archive.org no basta: se vuelve a comprobar la licencia de cada video
        }
        let creador = match x.get("creator") {
            Some(Value::Array(a)) => Some(json!(unir(a, ", ")?)),
            v => v.cloned(),
        };
        let creador = creador.filter(|c| verdad(Some(c))).unwrap_or_else(|| json!("Internet Archive"));
        let titulo = x.get("title").filter(|t| t.is_string()).cloned().unwrap_or_else(|| json!(id));
        o.push(json!({
            "id": format!("ia~{id}"), "title": titulo, "channel": creador, "channel_id": null,
            "duration": segundos(x.get("runtime")).ok()?, "view_count": o_nada(x.get("downloads")),
            "thumb": format!("https://archive.org/services/img/{id}"),
        }));
    }
    Some(o)
}

fn archivo(e: &Estado, q: &str, n: i64, ahora_ms: i64) -> Value {
    // solo palabras: «:», «"», «*»… cambiarian la busqueda de Archive.org
    let palabras: Vec<&str> = q.split(|c| !es_pal(c)).filter(|w| !w.is_empty() && !["AND", "OR", "NOT", "TO"].contains(w)).collect();
    if palabras.is_empty() {
        return json!([]);
    }
    con_cache(e, &json!(["ia", q, n]).to_string(), ahora_ms, || {
        // solo lo que se puede ver y compartir libremente
        let consulta = format!("({}) AND mediatype:movies AND (licenseurl:*creativecommons* OR licenseurl:*publicdomain*)", palabras.join(" "));
        let campos: String = ["identifier", "title", "creator", "downloads", "runtime", "licenseurl"].iter().map(|c| format!("&{}={c}", quote("fl[]"))).collect();
        let url = format!("https://archive.org/advancedsearch.php?q={}{campos}&rows={n}&output=json", quote(&consulta));
        Value::Array(de_fuente(e, &url, "busqueda Internet Archive", de_archivo))
    })
}

/// Busca en las fuentes encendidas a la vez y las mezcla repartidas por la lista: con YouTube encendido, las otras ponen
/// una de cada cuatro o cinco; sin YouTube, se reparten la lista entera.
pub fn en_fuentes(e: &Estado, q: &str, n: i64, sort: &str, fuentes: &[&str], hl: &str, ahora_ms: i64) -> Value {
    mezclar(e, q, n, sort, fuentes, hl, false, ahora_ms)
}

#[allow(clippy::too_many_arguments)]
fn mezclar(e: &Estado, q: &str, n: i64, sort: &str, fuentes: &[&str], hl: &str, despues: bool, ahora_ms: i64) -> Value {
    let mut fs: Vec<&str> = ["yt", "pt", "ia"].into_iter().filter(|f| fuentes.contains(f)).collect();
    if fs.is_empty() {
        fs.push("yt");
    }
    if fs == ["yt"] {
        return youtube(e, q, n, sort, hl, despues, ahora_ms);
    }
    let con_yt = fs.contains(&"yt");
    let cuota = |f: &str| match f {
        "pt" if con_yt => n.div_euclid(4).max(3),
        "ia" if con_yt => n.div_euclid(6).max(2),
        _ => n,
    };
    let listas: Vec<Vec<Value>> = std::thread::scope(|s| {
        let hilos: Vec<_> = fs
            .iter()
            .map(|&f| {
                let m = cuota(f);
                s.spawn(move || match f {
                    "yt" => youtube(e, q, m, sort, hl, despues, ahora_ms),
                    "pt" => peertube(e, q, m, sort, ahora_ms),
                    _ => archivo(e, q, m, ahora_ms),
                })
            })
            .collect();
        hilos.into_iter().map(|h| h.join().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()).collect()
    });
    // cada una repartida a lo largo de la lista, sin amontonarse; en empate, el orden de las fuentes
    let mut junta: Vec<(f64, usize, Value)> = Vec::new();
    for (k, l) in listas.into_iter().enumerate() {
        let largo = l.len() as f64;
        junta.extend(l.into_iter().enumerate().map(|(i, v)| ((i as f64 + 0.5) / largo, k, v)));
    }
    junta.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    Value::Array(junta.into_iter().map(|(_, _, v)| v).collect())
}

/// `int()` de Python para `n` (espacios, signo y `_` entre cifras); lo que no cabe se queda en el extremo.
fn entero(s: &str) -> Option<i64> {
    let t = s.trim();
    let (menos, d) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    if d.is_empty() || !d.split('_').all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let v = d.bytes().filter(u8::is_ascii_digit).fold(0_i64, |a, b| a.saturating_mul(10).saturating_add(i64::from(b - b'0')));
    Some(if menos { -v } else { v })
}

pub(crate) fn r_search(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let c = consulta(&p.ruta);
    let valor = |k: &str| c.get(k).map(String::as_str);
    let n = match valor("n") {
        None => 20,
        Some(s) => entero(s).ok_or_else(|| error_de(format!("invalid literal for int() with base 10: '{s}'")))?,
    };
    let fuentes: Vec<&str> = valor("f").unwrap_or("yt").split(',').collect();
    let q = recortar(valor("q").unwrap_or(""), 200);
    let hl = idioma_de(p);
    let despues = valor("luego").is_some() && !matches!(hl, "es" | "en");
    Ok(json_con(200, &mezclar(e, &q, n.min(50), valor("sort").unwrap_or(""), &fuentes, hl, despues, ahora_ms), None))
}
