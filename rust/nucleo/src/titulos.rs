//! Los titulos traducidos: con `luego=1` la lista sale ya y el titulo en el idioma de la app se pide despues
//! (`GET /api/titulos`). Lo mismo que `titulos_originales`, `titulos_despues` y `titulos_listos` de `server.py`.
use crate::canales::Tarea;
use crate::servidor::{json_con, Estado, Peticion, Respuesta};
use crate::web::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

const A_LA_VEZ: usize = 4;

/// En japones y chino, al video que no sale en la lista traducida se le pide su titulo original a oEmbed (12 como mucho)
/// y solo se usa si esta escrito en el idioma de la app.
pub(crate) fn originales(e: &Estado, hl: &str, titulos: &mut HashMap<String, Value>, ids: &[String]) {
    if !["ja", "zh-CN", "zh-TW"].contains(&hl) {
        return;
    }
    let faltan: Vec<&String> = ids.iter().filter(|i| es_vid(i) && !verdad(titulos.get(*i))).take(12).collect();
    for i in faltan {
        let url = format!("https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v={i}");
        let Ok(b) = (e.obtener)(&url, "Brota", 2 << 20, 4) else { continue }; // privado o sin red: se queda como estaba
        let Ok(d) = serde_json::from_str::<Value>(&String::from_utf8_lossy(&b)) else { continue };
        let Some(t) = d.get("title").and_then(Value::as_str) else { continue };
        let kana = t.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c));
        let han = t.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        if if hl == "ja" { kana } else { !kana && han } {
            titulos.insert(i.clone(), json!(t));
        }
    }
}

/// Los videos de una respuesta: la lista de una busqueda o los `videos` de un canal.
fn videos(v: &mut Value) -> Option<&mut Vec<Value>> {
    if v.is_array() {
        v.as_array_mut()
    } else {
        v.get_mut("videos").and_then(Value::as_array_mut)
    }
}

fn id_de(v: &Value) -> String {
    v.get("id").and_then(Value::as_str).unwrap_or("").to_string()
}

/// Marca los videos como «titulo pendiente» (`tp`), tambien en la memoria, y lanza la peticion del titulo traducido.
pub(crate) fn despues(e: &Estado, hl: &str, clave: &str, valor: &mut Value, args: Vec<String>) {
    let Some(l) = videos(valor) else { return };
    if l.is_empty() {
        return;
    }
    let ids: Vec<String> = l.iter().map(id_de).collect();
    for v in l.iter_mut() {
        v["tp"] = json!(true);
    }
    {
        let mut t = e.titulos.lock().unwrap_or_else(|x| x.into_inner());
        if t.len() > 5000 {
            t.clear();
        }
        t.extend(ids.iter().map(|i| ((hl.to_string(), i.clone()), None)));
    }
    if let Some((_, c)) = e.cache.lock().unwrap_or_else(|x| x.into_inner()).get_mut(clave) {
        *c = valor.clone();
    }
    e.lanzar(Tarea::Titulos { hl: hl.to_string(), clave: clave.to_string(), ids, args });
}

/// Un sitio de los `A_LA_VEZ`: se devuelve al soltarlo, tambien si la peticion entra en panico.
struct Hueco<'a>(&'a Estado);

impl Drop for Hueco<'_> {
    fn drop(&mut self) {
        let (cuantos, libre) = &self.0.traduciendo;
        *cuantos.lock().unwrap_or_else(|x| x.into_inner()) -= 1;
        libre.notify_one();
    }
}

/// La peticion que va detras (como mucho 4 a la vez). Si falla, se queda el titulo que habia.
pub(crate) fn traducir(e: &Estado, hl: &str, clave: &str, ids: &[String], mut args: Vec<String>) {
    args.extend([txt("--extractor-args"), format!("youtube:lang={hl}")]);
    let (cuantos, libre) = &e.traduciendo;
    {
        let g = cuantos.lock().unwrap_or_else(|x| x.into_inner());
        *libre.wait_while(g, |n| *n >= A_LA_VEZ).unwrap_or_else(|x| x.into_inner()) += 1;
    }
    let hueco = Hueco(e);
    let d = jget(e, &args);
    drop(hueco);
    let mut titulos: HashMap<String, Value> = d.get("entries").and_then(Value::as_array).into_iter().flatten().filter_map(|x| Some((x.get("id")?.as_str()?.to_string(), x.get("title")?.clone()))).collect();
    originales(e, hl, &mut titulos, ids);
    let bueno = |i: &str| titulos.get(i).filter(|t| verdad(Some(t)));
    if let Some((_, c)) = e.cache.lock().unwrap_or_else(|x| x.into_inner()).get_mut(clave) {
        for v in videos(c).into_iter().flatten() {
            let i = id_de(v);
            if let Some(t) = bueno(&i) {
                v["title"] = t.clone();
            }
            v["tp"] = json!(false);
        }
    }
    let mut t = e.titulos.lock().unwrap_or_else(|x| x.into_inner());
    t.extend(ids.iter().map(|i| ((hl.to_string(), i.clone()), Some(bueno(i).cloned().unwrap_or_else(|| json!(""))))));
}

/// `{"t": {id: titulo ya traducido}, "p": [los que aun se estan pidiendo]}`. No pide nada a YouTube.
pub(crate) fn r_titulos(e: &Estado, p: &Peticion) -> Respuesta {
    let c = consulta(&p.ruta);
    let hl = idioma_de(p);
    let t = e.titulos.lock().unwrap_or_else(|x| x.into_inner());
    let (mut listos, mut pendientes) = (Map::new(), Vec::new());
    for i in c.get("ids").map_or("", String::as_str).split(',').filter(|i| es_vid(i)).take(200) {
        match t.get(&(hl.to_string(), i.to_string())) {
            Some(Some(x)) if verdad(Some(x)) => {
                listos.insert(i.to_string(), x.clone());
            }
            Some(None) => pendientes.push(i),
            _ => {}
        }
    }
    json_con(200, &json!({"t": listos, "p": pendientes}), None)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_panico_al_traducir_no_se_queda_el_hueco() {
        let t = tempfile::tempdir().unwrap();
        let mut e = Estado::nuevo(crate::datos::Datos::en(t.path()).unwrap(), "0");
        e.ytdlp = Box::new(|_| panic!("yt-dlp inventado"));
        for _ in 0..A_LA_VEZ {
            assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| traducir(&e, "fr", "c", &[], Vec::new()))).is_err());
        }
        assert_eq!(*e.traduciendo.0.lock().unwrap(), 0);
    }
}
