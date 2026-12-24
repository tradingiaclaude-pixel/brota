//! `GET /api/feed`: los ultimos videos de un canal con su fecha, del feed publico (Atom). Lo mismo que `leer_feed` y `feed`
//! de `server.py`.
use crate::servidor::{json_con, vacio, Estado, Peticion, Respuesta};
use crate::web::*;
use serde_json::{json, Value};

const FEED_MAX: usize = 1 << 20;
const ATOM: &str = "http://www.w3.org/2005/Atom";
const YT: &str = "http://www.youtube.com/xml/schemas/2015";

/// Los videos del feed, del mas nuevo al mas antiguo y sin Shorts; `None` si no se puede leer.
fn leer_feed(datos: &[u8]) -> Option<Vec<Value>> {
    if datos.len() > FEED_MAX {
        return None;
    }
    let texto = std::str::from_utf8(datos).ok()?;
    if texto.contains("<!DOCTYPE") || texto.contains("<!ENTITY") {
        return None; // un feed de verdad no los lleva
    }
    let doc = roxmltree::Document::parse(texto).ok()?;
    let mut vids = Vec::new();
    for e in doc.root_element().children().filter(|n| n.has_tag_name((ATOM, "entry"))) {
        let de = |ns: &str, nombre: &str| e.children().find(|n| n.has_tag_name((ns, nombre))).and_then(|n| n.text()).unwrap_or("");
        let (vid, fecha) = (de(YT, "videoId"), de(ATOM, "published"));
        let corto = e.children().any(|n| n.has_tag_name((ATOM, "link")) && n.attribute("href").is_some_and(|h| h.contains("/shorts/")));
        if es_vid(vid) && !fecha.is_empty() && !corto {
            vids.push(json!({"id": vid, "title": de(ATOM, "title"), "published": fecha}));
        }
    }
    Some(vids)
}

/// La fecha de la primera entrada, Shorts incluidos (`<entry>.*?<published>([^<]+)</published>`).
fn ultima_fecha(datos: &[u8]) -> Option<String> {
    let buscar = |desde: usize, que: &[u8]| datos.get(desde..)?.windows(que.len()).position(|v| v == que).map(|i| desde + i);
    let mut i = buscar(0, b"<entry>")? + 7;
    loop {
        i = buscar(i, b"<published>")? + 11;
        let fin = i + datos[i..].iter().position(|&c| c == b'<')?;
        if fin > i && datos[fin..].starts_with(b"</published>") {
            return Some(datos[i..fin].iter().map(|&c| if c.is_ascii() { c as char } else { '\u{fffd}' }).collect());
        }
    }
}

/// `fallo` si no llega, no se puede leer o viene sin nada: no se sabe (y no se guarda).
fn feed(e: &Estado, cid: &str, ahora_ms: i64) -> Value {
    con_cache(e, &json!(["feed", cid]).to_string(), ahora_ms, || {
        let url = format!("https://www.youtube.com/feeds/videos.xml?channel_id={cid}");
        let datos = (e.obtener)(&url, "Mozilla/5.0", FEED_MAX + 1, 8)
            .map_err(|c| {
                let (tipo, m) = crate::registro::de_red(c);
                crate::registro::registrar(&e.datos.raiz, "leer el feed de un canal", tipo, &m);
            })
            .ok();
        let vids = datos.as_deref().and_then(leer_feed);
        let ultimo = if vids.is_some() { datos.as_deref().and_then(ultima_fecha) } else { None };
        let vids = vids.unwrap_or_default();
        let nada = vids.is_empty();
        let mut o = json!({ "videos": vids });
        if let Some(u) = ultimo {
            o["ultimo"] = json!(u);
        }
        if nada {
            o["fallo"] = json!(true);
        }
        o
    })
}

pub(crate) fn r_feed(e: &Estado, p: &Peticion, ahora_ms: i64) -> Respuesta {
    let c = consulta(&p.ruta);
    let cid = c.get("id").map_or("", String::as_str);
    if !es_id_canal(cid) {
        return vacio(400);
    }
    json_con(200, &feed(e, cid, ahora_ms), None)
}
