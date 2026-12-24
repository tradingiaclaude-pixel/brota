//! Lo que manda la pagina en `POST /api/state` (los recortes de `guardar_estado`) y la nota de Obsidian
//! (`write_note`), igual que en `server.py`. Donde Python fallaria (500), aqui tambien hay error.
use crate::jsonpy;
use crate::utiles::py_str;
use chrono::TimeZone;
use serde_json::{json, Map, Value};
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

const SUBS_MAX: usize = 3000;

fn mal(que: &str) -> Error {
    Error::new(ErrorKind::InvalidData, que.to_string())
}

/// La verdad de Python: vacio, cero, `false` y `null` son falsos.
fn verdad(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(t)) => !t.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `repr(float)` de Python: las cifras justas; con exponente (dos cifras) por debajo de 1e-4 y desde 1e16.
fn decimal_py(f: f64) -> String {
    let t = format!("{f:e}");
    let (m, e) = t.split_once('e').unwrap_or((&t, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    if !(-4..16).contains(&e) {
        return format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    let mut t = format!("{f}");
    if !t.contains('.') {
        t.push_str(".0");
    }
    t
}

/// Los numeros como los dejaria Python al leerlos y volver a escribirlos (`1e-7` -> `1e-07`, `1E2` -> `100.0`).
fn numeros_py(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(numeros_py),
        Value::Object(o) => o.values_mut().for_each(numeros_py),
        Value::Number(n) => {
            let t = n.to_string();
            let nuevo = if t.contains(['.', 'e', 'E']) {
                t.parse::<f64>().ok().filter(|f| f.is_finite()).map(decimal_py)
            } else {
                (t == "-0").then(|| "0".to_string())
            };
            if let Some(x) = nuevo.and_then(|x| serde_json::from_str(&x).ok()) {
                *v = x;
            }
        }
        _ => {}
    }
}

fn es_entero(v: &Value) -> bool {
    matches!(v, Value::Number(n) if !n.to_string().contains(['.', 'e', 'E']))
}

/// `x[-n:]` (o `x[:n]`) de una lista o un texto.
fn corte(v: &Value, n: usize, del_final: bool) -> Result<Value> {
    let desde = |largo: usize| if del_final { largo.saturating_sub(n) } else { 0 };
    match v {
        Value::Array(a) => Ok(Value::Array(a.iter().skip(desde(a.len())).take(n).cloned().collect())),
        Value::String(t) => Ok(Value::String(t.chars().skip(desde(t.chars().count())).take(n).collect())),
        _ => Err(mal("el valor no admite cortes")),
    }
}

/// `len(json.dumps(v))`: Python escribe aqui lo que no es ASCII como `\uXXXX`.
fn largo_ascii(v: &Value) -> usize {
    jsonpy::a_texto(v).chars().map(|c| if c < '\x7f' { 1 } else { 6 * c.len_utf16() }).sum()
}

/// `^https?://[\w.-]{1,100}(:\d{2,5})?/?$`
fn es_fed(u: &str) -> bool {
    let u = u.strip_suffix('\n').unwrap_or(u); // el `$` de Python admite un salto de linea final
    let Some(r) = u.strip_prefix("http://").or_else(|| u.strip_prefix("https://")) else { return false };
    let r = r.strip_suffix('/').unwrap_or(r);
    let (host, puerto) = r.split_once(':').map_or((r, None), |(h, p)| (h, Some(p)));
    (1..=100).contains(&host.chars().count())
        && host.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && puerto.is_none_or(|p| (2..=5).contains(&p.chars().count()) && p.chars().all(|c| c.is_ascii_digit()))
}

/// El estado que se va a guardar: solo los campos conocidos, con sus topes, en el orden de `server.py`.
pub fn recortar(cuerpo: &Value) -> Result<Map<String, Value>> {
    let mut c = cuerpo.clone();
    numeros_py(&mut c);
    let lista = |k: &str| c.get(k).cloned().unwrap_or_else(|| json!([]));
    let objeto = |k: &str| c.get(k).filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    let solo_lista = |k: &str, n: usize, del_final: bool| c.get(k).filter(|v| v.is_array()).map_or(Ok(json!([])), |v| corte(v, n, del_final));
    let interests: String = c.get("interests").map(py_str).unwrap_or_default().chars().take(300).collect();
    let rev = match c.get("rev") {
        Some(Value::Bool(b)) => json!(*b as i64),
        Some(v) if es_entero(v) => v.clone(),
        _ => json!(0),
    };
    let fed: Vec<Value> = c.get("fed").and_then(Value::as_array).map(|a| a.iter().filter(|u| u.as_str().is_some_and(es_fed)).take(20).cloned().collect()).unwrap_or_default();
    let reglas: Vec<Value> = solo_lista("reglas", 30, false)?.as_array().into_iter().flatten().filter_map(Value::as_object).map(|r| {
        let src: String = r.get("src").map(py_str).unwrap_or_default().chars().take(120).collect();
        let t = match r.get("t") {
            Some(t) if es_entero(t) || t.is_boolean() => t.clone(),
            _ => json!(0),
        };
        json!({"src": src, "t": t})
    }).collect();
    let mut s = Map::new();
    let mut pon = |k: &str, v: Value| s.insert(k.to_string(), v);
    pon("history", corte(&lista("history"), 500, true)?);
    pon("liked", corte(&lista("liked"), 300, true)?);
    pon("blocked", lista("blocked"));
    pon("interests", json!(interests));
    // `limpiar_subs(subs)[:SUBS_MAX]`: un texto o un objeto se recorren en Python y no queda ningun canal
    let subs = match lista("subs") {
        Value::Array(a) => crate::utiles::limpiar_subs(&a),
        Value::String(_) | Value::Object(_) => Vec::new(),
        _ => return Err(mal("subs no es una lista")),
    };
    pon("subs", json!(subs.into_iter().take(SUBS_MAX).collect::<Vec<_>>()));
    pon("later", corte(&lista("later"), 300, true)?);
    pon("hidden", corte(&lista("hidden"), 500, true)?);
    pon("skips", corte(&lista("skips"), 300, true)?);
    pon("knobs", objeto("knobs"));
    pon("wb", objeto("wb"));
    pon("insights", objeto("insights"));
    pon("lists", solo_lista("lists", 100, false)?);
    pon("shown", solo_lista("shown", 150, true)?);
    pon("genes", objeto("genes"));
    pon("rev", rev);
    pon("claude", json!(c.get("claude") == Some(&Value::Bool(true))));
    pon("prueba", c.get("prueba").filter(|v| v.is_object()).cloned().unwrap_or(Value::Null));
    pon("fed", Value::Array(fed));
    pon("reglas", Value::Array(reglas));
    // lo aprendido en cada canal-curso; si no vale, se queda lo que habia
    if let Some(v) = c.get("cursos").filter(|v| v.is_object() && largo_ascii(v) < 1_000_000) {
        pon("cursos", v.clone());
    }
    if let Some(v) = c.get("noShorts").filter(|v| v.is_boolean()) {
        pon("noShorts", v.clone());
    }
    if let Some(v) = c.get("subsSeen").filter(|v| v.is_object() && largo_ascii(v) < 2_000_000) {
        pon("subsSeen", v.clone());
    }
    // Temas de las suscripciones (`limpiar_temas`): solo los que vengan y con su forma.
    let corto = |t: &str, n: usize| t.chars().take(n).collect::<String>();
    if let Some(a) = c.get("temas").and_then(Value::as_array) {
        let temas: Vec<Value> = a.iter().filter_map(|t| {
            let (id, nombre) = (t.get("id")?.as_str()?, t.get("nombre")?.as_str()?);
            (!id.is_empty() && !nombre.trim().is_empty()).then(|| json!({"id": corto(id, 40), "nombre": corto(nombre, 60)}))
        }).take(20).collect();
        pon("temas", Value::Array(temas));
    }
    if let Some(o) = c.get("canalTema").and_then(Value::as_object) {
        let canales: Map<String, Value> = o.iter().filter(|(k, _)| k.chars().count() <= 100).filter_map(|(k, v)| {
            let tema = v.get("tema")?.as_str()?;
            Some((k.clone(), json!({"tema": corto(tema, 40), "manual": v.get("manual") == Some(&Value::Bool(true))})))
        }).take(SUBS_MAX).collect();
        pon("canalTema", Value::Object(canales));
    }
    if let Some(a) = c.get("temasIgnorados").and_then(Value::as_array) {
        let textos: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
        pon("temasIgnorados", json!(textos.iter().skip(textos.len().saturating_sub(200)).map(|t| corto(t, 60)).collect::<Vec<_>>()));
    }
    Ok(s)
}

/// Lo que `for x in v` recorreria en Python.
fn elementos(v: Option<&Value>) -> Result<Vec<Value>> {
    match v {
        Some(Value::Array(a)) => Ok(a.clone()),
        Some(Value::String(t)) => Ok(t.chars().map(|c| json!(c.to_string())).collect()),
        Some(Value::Object(o)) => Ok(o.keys().map(|k| json!(k)).collect()),
        _ => Err(mal("no se puede recorrer")),
    }
}

fn videos(s: &Map<String, Value>, k: &str) -> Result<Vec<Map<String, Value>>> {
    elementos(s.get(k))?.into_iter().map(|v| match v { Value::Object(m) => Ok(m), _ => Err(mal("un video no es un objeto")) }).collect()
}

fn campo<'a>(v: &'a Map<String, Value>, k: &str) -> Result<&'a Value> {
    v.get(k).ok_or_else(|| mal(k))
}

fn canal(v: &Map<String, Value>) -> String {
    py_str(v.get("channel").unwrap_or(&Value::Null))
}

fn enlace(v: &Map<String, Value>) -> Result<String> {
    Ok(format!("[{}](https://youtu.be/{}) · {}", py_str(campo(v, "title")?), py_str(campo(v, "id")?), canal(v)))
}

/// Los ultimos `n`, del mas nuevo al mas viejo.
fn ultimos(v: &[Map<String, Value>], n: usize) -> impl Iterator<Item = &Map<String, Value>> {
    v.iter().rev().take(n)
}

fn hora(v: &Map<String, Value>) -> Result<String> {
    let t = match v.get("t") {
        None => 0.0,
        Some(Value::Number(n)) => n.as_f64().ok_or_else(|| mal("t"))?,
        Some(Value::Bool(b)) => *b as u8 as f64,
        _ => return Err(mal("t no es un numero")),
    };
    let d = chrono::Local.timestamp_opt((t / 1000.0).floor() as i64, 0).single().ok_or_else(|| mal("fecha imposible"))?;
    Ok(d.format("%d/%m/%Y %H:%M").to_string())
}

/// Como el modo texto de Python: en Windows cada salto de linea sale como CRLF.
fn escribir_texto(ruta: &Path, texto: &str) -> Result<()> {
    if cfg!(windows) {
        std::fs::write(ruta, texto.replace('\n', "\r\n"))
    } else {
        std::fs::write(ruta, texto)
    }
}

/// `write_note(s)`: el resumen de gustos para Claude. Solo si la carpeta de la nota existe.
pub fn escribir_nota(ruta: &Path, s: &Map<String, Value>) -> Result<()> {
    if !ruta.parent().is_some_and(Path::is_dir) {
        return Ok(());
    }
    if !verdad(s.get("claude")) {
        // apagado en «Tus datos»: la nota se vacia para que Claude no siga leyendo lo de antes
        if ruta.exists() {
            escribir_texto(ruta, "# Brota - lo que veo y me gusta\n\nApagada en Brota (Tus datos → Contárselo a Claude): ya no se copia nada aquí.\n")?;
        }
        return Ok(());
    }
    let (history, liked, later) = (videos(s, "history")?, videos(s, "liked")?, videos(s, "later")?);
    // como el `Counter` de Python: en orden de aparicion, y a igualdad gana el que salio antes
    let mut canales: Vec<(Value, u64)> = Vec::new();
    let vistos = history.iter().filter(|v| verdad(v.get("channel"))).map(|v| (v, 1));
    for (v, puntos) in vistos.chain(liked.iter().map(|v| (v, 3))) {
        let c = v.get("channel").cloned().unwrap_or(Value::Null);
        if c.is_array() || c.is_object() {
            return Err(mal("canal raro"));
        }
        match canales.iter_mut().find(|(x, _)| *x == c) {
            Some(x) => x.1 += puntos,
            None => canales.push((c, puntos)),
        }
    }
    canales.sort_by_key(|c| std::cmp::Reverse(c.1));
    let intereses = s.get("interests").filter(|v| verdad(Some(v))).map_or_else(|| "(ninguno)".to_string(), py_str);
    let mut l: Vec<String> = [
        "---", "nexo_area: personal", "tags: [brota, gustos]", "---", "# Brota - lo que veo y me gusta", "",
        "Se reescribe sola desde Brota cada vez que veo, marco, guardo o me suscribo a algo. Claude: úsala para saber qué me gusta.", "",
    ].map(String::from).to_vec();
    l.extend([format!("**Intereses declarados:** {intereses}"), String::new(), "## Suscripciones".into()]);
    for c in videos(s, "subs")? {
        l.push(format!("- {}", py_str(campo(&c, "name")?)));
    }
    l.extend([String::new(), "## Canales favoritos (vistos + 3 por cada 👍)".into()]);
    l.extend(canales.iter().take(15).filter(|(c, _)| verdad(Some(c))).map(|(c, n)| format!("- {} ({n})", py_str(c))));
    l.extend([String::new(), "## Le gustan (👍)".into()]);
    for v in ultimos(&liked, 30) {
        l.push(format!("- {}", enlace(v)?));
    }
    l.extend([String::new(), "## Ver más tarde".into()]);
    for v in ultimos(&later, 20) {
        l.push(format!("- {}", enlace(v)?));
    }
    l.extend([String::new(), "## Últimos vistos".into()]);
    for v in ultimos(&history, 40) {
        l.push(format!("- {} · {}", hora(v)?, enlace(v)?));
    }
    l.extend([String::new(), "## Canales bloqueados (no le interesan)".into()]);
    l.extend(elementos(s.get("blocked"))?.iter().map(|c| format!("- {}", py_str(c))));
    escribir_texto(ruta, &(l.join("\n") + "\n"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_visto_de_3000_canales_se_guarda() {
        // 40 videos por canal es lo mas que guarda la pagina (`unirSeen`)
        let visto: Map<String, Value> = (0..3000).map(|i| (format!("UC{i:022}"), json!((0..40).map(|j| format!("v{j:010}")).collect::<Vec<_>>()))).collect();
        let s = recortar(&json!({"subsSeen": visto})).unwrap();
        assert_eq!(s["subsSeen"], Value::Object(visto));
    }

    #[test]
    fn lo_aprendido_que_no_cabe_no_se_manda_vacio() {
        // sin la clave, `guardar` conserva lo que habia en disco
        let hechos: Map<String, Value> = (0..20000).map(|i| (format!("v{i:010}"), json!(vec!["concepto"; 6]))).collect();
        let s = recortar(&json!({"cursos": {"UC": {"hechos": hechos}}})).unwrap();
        assert!(!s.contains_key("cursos"));
        assert_eq!(recortar(&json!({"cursos": {}})).unwrap()["cursos"], json!({}));
    }

    // Las esperadas salen de `repr()` de Python 3.
    #[test]
    fn decimales_como_python() {
        for (f, t) in [(1.0, "1.0"), (-0.0, "-0.0"), (0.1, "0.1"), (1e-4, "0.0001"), (1.5e-5, "1.5e-05"), (1e-7, "1e-07"), (1e15, "1000000000000000.0"), (1e16, "1e+16"), (-2.5e100, "-2.5e+100")] {
            assert_eq!(decimal_py(f), t);
        }
    }
}

#[cfg(test)]
mod temas {
    use super::*;

    #[test]
    fn los_temas_se_conservan_y_solo_si_vienen() {
        let s = recortar(&json!({"temas": [{"id": "t", "nombre": "Cocina"}, {"id": 1}], "canalTema": {"UCx": {"tema": "t", "manual": true}, "b": 3}, "temasIgnorados": ["directo", 5]})).unwrap();
        assert_eq!(s["temas"], json!([{"id": "t", "nombre": "Cocina"}]));
        assert_eq!(s["canalTema"], json!({"UCx": {"tema": "t", "manual": true}}));
        assert_eq!(s["temasIgnorados"], json!(["directo"]));
        let s = recortar(&json!({"temas": "x"})).unwrap();
        assert!(!s.contains_key("temas") && !s.contains_key("canalTema") && !s.contains_key("temasIgnorados"));
    }
}
