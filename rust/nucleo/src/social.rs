//! Rutas sociales (T23 F1, paso 3b, bloque 2): `/api/chat` (mensajes cifrados de extremo a extremo, fotos y notas de voz
//! cifradas, grupos), `/api/comunidad`, `/api/muro` y los canales federados (`/api/federado`, `/api/fed`).
//! Lo mismo que `server.py`, con los mismos archivos (`chat.json`, `comunidades.json`, `muro.json`, `media/`).
//! El servidor nunca ve el texto de un mensaje: solo el AES-GCM que ya llega cifrado desde el dispositivo.
//!
//! Diferencias a proposito (mas estrictas que Python, nunca mas laxas): los ID de dispositivo y el base64 se comprueban
//! enteros (Python acepta un salto de linea al final); si un mensaje no se guarda, sus archivos tampoco se quedan.
//! Quien esta «en linea» y quien «escribe» viven en memoria (`Estado`), como `SEEN` y `TYPING`.
use crate::cuentas::{self, sha256_hex, token_hex, Error};
use crate::datos::Datos;
use crate::lectura::error_de;
use crate::medios::{self, MEDIA_MAX};
use crate::servidor::{json_con, same_site, token, vacio, Estado, Peticion, Respuesta};
use crate::utiles::py_str;
use crate::web::{self, consulta, elegir, es_vid, recortar, verdad};
use chrono::{Local, NaiveDateTime, TimeZone, Utc};
use serde_json::{json, Map, Value};
use std::fs;
use std::sync::Mutex;

/// Como `DB_LOCK` de Python para estos tres archivos.
static CANDADO: Mutex<()> = Mutex::new(());
static NULO: Value = Value::Null;

const REACCIONES: [&str; 6] = ["\u{1F44D}", "\u{2764}\u{FE0F}", "\u{1F602}", "\u{1F62E}", "\u{1F622}", "\u{1F64F}"];
const MSG_CIFRADO: &str = "Los mensajes van cifrados de extremo a extremo: recarga Brota para enviar";
const MSG_ARCHIVO: &str = "Ese archivo no vale: fotos y notas de voz de 3 MB como mucho";

// ---------- piezas pequenas ----------

fn aviso(m: &str) -> Error {
    Error::Aviso(m.to_string())
}

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[])
}

fn esta(v: &Value, k: &str, sub: &str) -> bool {
    arr(v, k).iter().any(|x| x.as_str() == Some(sub))
}

fn texto0(v: Option<&Value>) -> &str {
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

fn fijar(v: &mut Value, k: &str, x: Value) {
    if let Some(o) = v.as_object_mut() {
        o.insert(k.to_string(), x);
    }
}

/// `v[campo][k] = x`, creando `campo` si no es un objeto.
fn fijar2(v: &mut Value, campo: &str, k: &str, x: Value) {
    if !v.get(campo).is_some_and(|c| c.is_object()) {
        fijar(v, campo, json!({}));
    }
    if let Some(o) = v.get_mut(campo).and_then(|c| c.as_object_mut()) {
        o.insert(k.to_string(), x);
    }
}

/// Quita una clave de un objeto sin cambiar el orden de las demas.
fn quitar(v: &mut Value, k: &str) {
    if let Some(o) = v.as_object() {
        let nuevo: Map<String, Value> = o.iter().filter(|(c, _)| c.as_str() != k).map(|(c, x)| (c.clone(), x.clone())).collect();
        *v = Value::Object(nuevo);
    }
}

fn en_texto(v: &[Value]) -> Vec<String> {
    v.iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// Quien eres (y se apunta que se te ha visto: «en linea»).
pub(crate) fn yo(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Option<Value>, Error> {
    let tk = token(p);
    let u = cuentas::quien(&e.datos, tk.as_deref())?;
    if let Some(sub) = u.as_ref().and_then(|u| u.get("sub")).and_then(|s| s.as_str()) {
        e.vistos.lock().unwrap_or_else(|x| x.into_inner()).insert(sub.to_string(), ahora_ms);
    }
    Ok(u)
}

fn lista_unica(v: Option<&Value>) -> Vec<String> {
    let mut sal: Vec<String> = Vec::new();
    for x in v.and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
        if let Some(t) = x.as_str() {
            if !sal.iter().any(|y| y == t) {
                sal.push(t.to_string());
            }
        }
    }
    sal
}

/// `a.get("members")` sin repetidos y solo los que tienen perfil en este Brota.
fn miembros(a: &Value, users: &Value) -> Vec<String> {
    lista_unica(a.get("members")).into_iter().filter(|x| users.get(x.as_str()).is_some()).collect()
}

fn borrar_media(d: &Datos, nombre: &str) {
    if medios::es_nombre_de_media(nombre) {
        let r = d.ruta("media").join(nombre);
        if r.is_file() {
            let _ = fs::remove_file(r);
        }
    }
}

/// `int(x or 0)` de Python.
pub(crate) fn entero(v: Option<&Value>) -> Result<i64, Error> {
    if !verdad(v) {
        return Ok(0);
    }
    match v {
        Some(Value::Bool(_)) => Ok(1),
        Some(Value::Number(n)) => Ok(n.as_f64().unwrap_or(0.0) as i64),
        Some(Value::String(t)) => t.trim().parse::<i64>().map_err(|_| Error::Aviso(format!("invalid literal for int() with base 10: '{t}'"))),
        _ => Err(aviso("int() argument must be a string or a number")),
    }
}

// ---------- personas, mensajes visibles, horas de entrega ----------

/// Lo que se ve de una persona: la nota solo sus primeras 24 horas, «en linea» solo si lo ensena.
pub(crate) fn persona(e: &Estado, users: &Value, sub: &str, ahora_ms: i64) -> Value {
    let v = users.get(sub).unwrap_or(&NULO);
    let nota = v.get("nota").filter(|n| verdad(Some(*n))).unwrap_or(&NULO);
    let nota_x = if (ahora_ms as f64) - num(nota.get("t")) < 864e5 { nota.get("x").cloned().unwrap_or_else(|| json!("")) } else { json!("") };
    let mut claves = Map::new();
    if let Some(o) = v.get("claves").and_then(|c| c.as_object()) {
        for (k, c) in o {
            claves.insert(k.clone(), json!({"x": c.get("x").cloned().unwrap_or(Value::Null), "y": c.get("y").cloned().unwrap_or(Value::Null)}));
        }
    }
    let visto = e.vistos.lock().unwrap_or_else(|x| x.into_inner()).get(sub).copied().unwrap_or(0);
    json!({
        "sub": sub,
        "name": if verdad(v.get("name")) { v["name"].clone() } else { json!("Alguien") },
        "picture": v.get("picture").cloned().unwrap_or_else(|| json!("")),
        "t": v.get("t").cloned().unwrap_or_else(|| json!(0)),
        "claves": Value::Object(claves),
        "online": verdad(v.get("presencia")) && ahora_ms - visto < 60_000,
        "nota": nota_x,
    })
}

/// Lo tuyo siempre; lo de los demas, cuando llega su hora de entrega; y nada de antes de que entraras (comunidades).
fn visibles(c: &Value, sub: &str, ahora_ms: i64) -> Vec<Value> {
    let ahora = ahora_ms as f64;
    let desde = num(c.get("desde").and_then(|d| d.get(sub)));
    arr(c, "msgs")
        .iter()
        .filter(|m| (m.get("f").and_then(|f| f.as_str()) == Some(sub) || num(m.get("d").and_then(|d| d.get(sub))) <= ahora) && num(m.get("t")) >= desde)
        .cloned()
        .collect()
}

/// La proxima hora de entrega (hora de este equipo) a partir de `ahora`; `horas` son enteros de 0 a 23.
pub(crate) fn proxima_hora(horas: &[i64], ahora: NaiveDateTime) -> NaiveDateTime {
    let mut hs = horas.to_vec();
    hs.sort_unstable();
    let hoy: Vec<NaiveDateTime> = hs.iter().filter(|h| (0..=23).contains(*h)).filter_map(|h| ahora.date().and_hms_opt(*h as u32, 0, 0)).collect();
    match hoy.iter().find(|d| **d > ahora) {
        Some(d) => *d,
        None => match hoy.first() {
            Some(d) => *d + chrono::Duration::days(1),
            None => ahora,
        },
    }
}

fn lote_ms(horas: &[i64], ahora_ms: i64) -> i64 {
    let Some(u) = Utc.timestamp_millis_opt(ahora_ms).single() else { return ahora_ms };
    let n = proxima_hora(horas, u.with_timezone(&Local).naive_local());
    Local.from_local_datetime(&n).earliest().map(|d| d.timestamp_millis()).unwrap_or_else(|| Utc.from_utc_datetime(&n).timestamp_millis())
}

// ---------- mensajes cifrados y archivos ----------

fn es_b64(s: &str) -> bool {
    let t = s.trim_end_matches('=');
    s.len() - t.len() <= 2 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// El ID de la clave de un dispositivo: 16 cifras hexadecimales.
fn es_dev(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Lo unico que el servidor ve de un mensaje: AES-256-GCM y su clave envuelta para cada dispositivo.
pub(crate) fn cifrado(e: &Value) -> Result<Value, Error> {
    let malo = || aviso("Ese mensaje cifrado no vale");
    let o = e.as_object().ok_or_else(malo)?;
    let t = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("");
    let version = match o.get("v") {
        Some(Value::Number(n)) => n.as_f64() == Some(1.0),
        Some(Value::Bool(b)) => *b,
        _ => false,
    };
    let (d, iv, ct) = (t("d"), t("iv"), t("ct"));
    let k = o.get("k").and_then(|k| k.as_object()).ok_or_else(malo)?;
    let ok = version
        && es_dev(d)
        && iv.len() == 16
        && es_b64(iv)
        && es_b64(ct)
        && !ct.is_empty()
        && ct.len() <= 80_000
        && !k.is_empty()
        && k.len() <= 2000
        && k.iter().all(|(dev, w)| es_dev(dev) && w.as_str().is_some_and(|w| w.len() == 80 && es_b64(w)));
    if !ok {
        return Err(malo());
    }
    Ok(json!({"v": 1, "d": d, "iv": iv, "ct": ct, "k": Value::Object(k.clone())}))
}

/// Foto o nota de voz ya cifrada en el dispositivo: aqui solo se comprueba el tamano.
fn guardar_cifrado(d: &Datos, data_url: &str) -> Result<String, Error> {
    let raw = medios::decodificar(data_url).ok_or_else(|| aviso(MSG_ARCHIVO))?;
    if raw.is_empty() || raw.len() > MEDIA_MAX + 64 {
        return Err(aviso(MSG_ARCHIVO));
    }
    let nombre = format!("{}.bin", token_hex(12));
    fs::create_dir_all(d.ruta("media"))?;
    fs::write(d.ruta("media").join(&nombre), &raw)?;
    Ok(nombre)
}

// ---------- /api/chat ----------

pub(crate) fn chat_get(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let Some(u) = yo(e, p, ahora_ms)? else { return Ok(vacio(401)) };
    let me = texto0(u.get("sub")).to_string();
    let users = cuentas::objeto(e.datos.leer("usuarios.json", json!({}))?, "usuarios.json")?;
    if q.contains_key("gente") {
        // a quien puedes escribir: todos los que han entrado en este Brota
        let claves: Vec<String> = users.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let mut l: Vec<Value> = claves.iter().filter(|k| **k != me).map(|k| persona(e, &users, k, ahora_ms)).collect();
        l.sort_by_key(|x| texto0(x.get("name")).to_lowercase());
        return Ok(json_con(200, &Value::Array(l), None));
    }
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    let mut db = cuentas::objeto(e.datos.leer("chat.json", json!({}))?, "chat.json")?;
    if let Some(cid) = q.get("c") {
        let Some(c) = db.get(cid.as_str()).cloned() else { return Ok(vacio(404)) };
        if !esta(&c, "m", &me) {
            return Ok(vacio(404));
        }
        let vis = visibles(&c, &me, ahora_ms);
        let nuevo = vis.iter().map(|m| num(m.get("t"))).fold(0.0, f64::max);
        if nuevo > num(c.get("read").and_then(|r| r.get(me.as_str()))) {
            // abrir la conversacion marca los mensajes como vistos
            fijar2(&mut db[cid.as_str()], "read", &me, json!(ahora_ms));
            e.datos.guardar("chat.json", &db)?;
        }
        let escribiendo: Vec<String> = {
            let m = e.escribiendo.lock().unwrap_or_else(|x| x.into_inner());
            m.get(cid.as_str())
                .map(|h| h.iter().filter(|(k, t)| **k != me && ahora_ms - **t < 5000).map(|(k, _)| texto0(users.get(k.as_str()).and_then(|u| u.get("name"))).to_string()).collect())
                .unwrap_or_default()
        };
        let mut miembros = Map::new();
        for k in en_texto(arr(&c, "m")) {
            let pr = persona(e, &users, &k, ahora_ms);
            miembros.insert(k, pr);
        }
        let mut vistos = Map::new();
        if let Some(r) = c.get("read").and_then(|r| r.as_object()) {
            for (k, v) in r {
                if *k != me && verdad(users.get(k.as_str()).and_then(|u| u.get("vistos"))) {
                    vistos.insert(k.clone(), v.clone());
                }
            }
        }
        let puedo = if !verdad(c.get("solo_admin")) {
            true
        } else {
            let cs = e.datos.leer("comunidades.json", json!({}))?; // en Avisos, solo los administradores
            esta(cs.get(texto0(c.get("com"))).unwrap_or(&NULO), "admins", &me)
        };
        let desde = vis.len().saturating_sub(300);
        let nombre = c.get("name").cloned().unwrap_or_else(|| json!(""));
        return Ok(json_con(
            200,
            &json!({"msgs": &vis[desde..], "name": nombre, "members": Value::Object(miembros), "read": Value::Object(vistos),
                    "typing": escribiendo, "me": me, "puedo": puedo}),
            None,
        ));
    }
    let mut out: Vec<Value> = Vec::new();
    if let Some(mapa) = db.as_object() {
        for (cid, c) in mapa {
            let msgs = visibles(c, &me, ahora_ms);
            let nombre = texto0(c.get("name"));
            if !(esta(c, "m", &me) && (!msgs.is_empty() || !nombre.is_empty())) {
                continue;
            }
            let otros: Vec<Value> = en_texto(arr(c, "m")).iter().filter(|k| **k != me).map(|k| persona(e, &users, k, ahora_ms)).collect();
            let grupo = !nombre.is_empty();
            let last = msgs.last().cloned().unwrap_or_else(|| json!({"t": c.get("t").cloned().unwrap_or_else(|| json!(0)), "f": "", "x": "Grupo creado"}));
            let visto = num(c.get("read").and_then(|r| r.get(me.as_str())));
            let unread = msgs
                .iter()
                .filter(|m| texto0(m.get("f")) != me && num(m.get("t")).max(num(m.get("d").and_then(|d| d.get(me.as_str())))) > visto && !verdad(m.get("del")))
                .count();
            let de = texto0(last.get("f")).to_string();
            let fk = if de.is_empty() { json!({}) } else { persona(e, &users, &de, ahora_ms)["claves"].clone() };
            let primero = otros.first();
            out.push(json!({
                "c": cid,
                "name": if grupo { json!(nombre) } else { primero.map(|o| o["name"].clone()).unwrap_or_else(|| json!("T\u{fa}")) },
                "group": grupo,
                "picture": if grupo { json!("") } else { primero.map(|o| o["picture"].clone()).unwrap_or_else(|| json!("")) },
                "online": if grupo { json!(false) } else { primero.map(|o| o["online"].clone()).unwrap_or_else(|| json!([])) },
                "nota": if grupo { json!("") } else { primero.map(|o| o["nota"].clone()).unwrap_or_else(|| json!("")) },
                "last": last.clone(),
                "lastFrom": texto0(users.get(de.as_str()).and_then(|u| u.get("name"))),
                "fk": fk,
                "unread": unread,
            }));
        }
    }
    out.sort_by(|a, b| num(b["last"].get("t")).partial_cmp(&num(a["last"].get("t"))).unwrap_or(std::cmp::Ordering::Equal));
    Ok(json_con(200, &Value::Array(out), None))
}

pub(crate) fn chat_post(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64) -> Result<Respuesta, Error> {
    let Some(u) = yo(e, p, ahora_ms)? else { return Ok(vacio(401)) };
    let me = texto0(u.get("sub")).to_string();
    let hay = |k: &str| verdad(s.get(k));
    if (hay("img") || hay("aud")) && !(hay("to") || hay("group")) {
        // el archivo solo se guarda si la conversacion existe y eres de ella
        let db = cuentas::objeto(e.datos.leer("chat.json", json!({}))?, "chat.json")?;
        match db.get(cad(s.get("c")).as_str()) {
            Some(c) if esta(c, "m", &me) => {}
            _ => return Ok(vacio(404)),
        }
    }
    let cif = s.get("e").is_some_and(|x| x.is_object()); // «e» de texto es el emoji de una reaccion; un objeto, el mensaje cifrado
    if hay("x") || hay("v") || hay("alg") || ((hay("img") || hay("aud")) && !cif) {
        return Err(aviso(MSG_CIFRADO));
    }
    let cifr = if cif { Some(cifrado(&s["e"])?) } else { None };
    let img = if hay("img") { Some(guardar_cifrado(&e.datos, &cad(s.get("img")))?) } else { None };
    let aud = if hay("aud") {
        match guardar_cifrado(&e.datos, &cad(s.get("aud"))) {
            Ok(a) => Some(a),
            Err(er) => {
                if let Some(i) = &img {
                    borrar_media(&e.datos, i);
                }
                return Err(er);
            }
        }
    } else {
        None
    };
    let r = chat_dentro(e, s, &me, img.as_deref(), aud.as_deref(), cifr, ahora_ms);
    if !matches!(&r, Ok(x) if x.codigo == 200) {
        for f in [&img, &aud].into_iter().flatten() {
            borrar_media(&e.datos, f); // si el mensaje no se guarda, sus archivos tampoco se quedan
        }
    }
    r
}

fn chat_dentro(e: &Estado, s: &Value, me: &str, img: Option<&str>, aud: Option<&str>, cifr: Option<Value>, ahora_ms: i64) -> Result<Respuesta, Error> {
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    let mut db = cuentas::objeto(e.datos.leer("chat.json", json!({}))?, "chat.json")?;
    let users = cuentas::objeto(e.datos.leer("usuarios.json", json!({}))?, "usuarios.json")?;
    let ahora = json!(ahora_ms);
    let mut c: Value;
    let cid: String;
    if verdad(s.get("to")) {
        // hablar con alguien de este Brota (por su perfil o por su correo de Google)
        let to = cad(s.get("to")).trim().to_string();
        let otro: Option<String> = if users.get(to.as_str()).is_some() {
            Some(to.clone())
        } else {
            users.as_object().and_then(|o| o.iter().find(|(_, v)| verdad(v.get("email")) && v.get("email").and_then(|m| m.as_str()) == Some(to.to_lowercase().as_str())).map(|(k, _)| k.clone()))
        };
        let Some(otro) = otro.filter(|o| o != me) else { return Err(aviso("Esa persona a\u{fa}n no ha entrado en este Brota")) };
        let mut par = vec![me.to_string(), otro];
        par.sort();
        cid = sha256_hex(&par.join("|"))[..16].to_string();
        c = db.get(cid.as_str()).cloned().unwrap_or_else(|| json!({"m": par, "msgs": [], "read": {}}));
    } else if verdad(s.get("group")) {
        // grupo: un nombre y quien tu elijas
        let gente: Vec<String> = miembros(s, &users).into_iter().filter(|k| k != me).take(255).collect();
        if gente.is_empty() {
            return Err(aviso("Elige al menos a una persona para el grupo"));
        }
        cid = token_hex(8);
        let nombre = recortar(cad(s.get("group")).trim(), 60);
        let mut m = vec![me.to_string()];
        m.extend(gente);
        c = json!({"m": m, "name": if nombre.is_empty() { "Grupo".to_string() } else { nombre }, "msgs": [], "read": {}, "t": ahora, "by": me});
    } else {
        cid = cad(s.get("c"));
        let Some(x) = db.get(cid.as_str()).cloned() else { return Ok(vacio(404)) };
        c = x;
    }
    if !esta(&c, "m", me) {
        return Ok(vacio(404));
    }
    let buscar = |c: &Value, id: Option<&Value>| -> Option<usize> {
        let id = id.and_then(|i| i.as_i64())?;
        arr(c, "msgs").iter().position(|m| m.get("id").and_then(|i| i.as_i64()) == Some(id))
    };
    if verdad(s.get("typing")) {
        // «escribiendo...»: solo en memoria, dura 5 segundos, y solo si lo ensenas
        if verdad(users.get(me).and_then(|u| u.get("presencia"))) {
            e.escribiendo.lock().unwrap_or_else(|x| x.into_inner()).entry(cid.clone()).or_default().insert(me.to_string(), ahora_ms);
        }
        return Ok(json_con(200, &json!({"ok": true, "c": cid}), None));
    }
    if s.get("react").is_some() {
        // una reaccion por persona; la misma otra vez la quita
        let emoji = s.get("e").and_then(|x| x.as_str()).filter(|x| REACCIONES.contains(x));
        if let (Some(i), Some(em)) = (buscar(&c, s.get("react")), emoji) {
            if let Some(m) = c.get_mut("msgs").and_then(|a| a.as_array_mut()).and_then(|a| a.get_mut(i)) {
                if m.get("r").and_then(|r| r.get(me)).and_then(|x| x.as_str()) == Some(em) {
                    quitar(&mut m["r"], me);
                } else {
                    fijar2(m, "r", me, json!(em));
                }
            }
        }
    } else if s.get("del").is_some() {
        // borrar para todos: solo los tuyos
        if let Some(i) = buscar(&c, s.get("del")) {
            if let Some(m) = c.get_mut("msgs").and_then(|a| a.as_array_mut()).and_then(|a| a.get_mut(i)) {
                if texto0(m.get("f")) == me {
                    for campo in ["img", "aud"] {
                        if let Some(f) = m.get(campo).and_then(|f| f.as_str()) {
                            borrar_media(&e.datos, f); // sus fotos y notas de voz se borran del disco, no solo del chat
                        }
                    }
                    for (k, v) in [("x", json!("")), ("v", Value::Null), ("img", Value::Null), ("aud", Value::Null), ("e", Value::Null), ("alg", Value::Null), ("r", json!({})), ("del", json!(true))] {
                        fijar(m, k, v);
                    }
                }
            }
        }
    } else if let Some(cif) = cifr {
        if verdad(c.get("solo_admin")) {
            let cs = e.datos.leer("comunidades.json", json!({}))?;
            if !esta(cs.get(texto0(c.get("com"))).unwrap_or(&NULO), "admins", me) {
                return Err(aviso("En Avisos solo escriben los administradores de la comunidad"));
            }
        }
        let id = arr(&c, "msgs").last().map(|m| num(m.get("id")) as i64 + 1).unwrap_or(1);
        let dur = if aud.is_some() { json!(entero(s.get("dur"))?.min(600)) } else { Value::Null };
        let q = match buscar(&c, s.get("q")) {
            Some(_) => s["q"].clone(),
            None => Value::Null,
        };
        let mut msg = json!({"id": id, "f": me, "t": ahora, "e": cif, "img": img, "aud": aud, "dur": dur, "q": q});
        let mut entrega = Map::new();
        for k in en_texto(arr(&c, "m")).into_iter().filter(|k| k != me) {
            let horas: Vec<i64> = users.get(k.as_str()).and_then(|u| u.get("lotes")).and_then(|l| l.as_array()).map(|l| l.iter().filter_map(|h| h.as_i64()).collect()).unwrap_or_default();
            if !horas.is_empty() {
                // deliver_at: a quien eligio horas de entrega le llega en su proximo lote
                entrega.insert(k, json!(lote_ms(&horas, ahora_ms)));
            }
        }
        if !entrega.is_empty() {
            fijar(&mut msg, "d", Value::Object(entrega));
        }
        let mut msgs = arr(&c, "msgs").to_vec();
        msgs.push(msg);
        let desde = msgs.len().saturating_sub(2000);
        fijar(&mut c, "msgs", Value::Array(msgs[desde..].to_vec()));
        if let Some(h) = e.escribiendo.lock().unwrap_or_else(|x| x.into_inner()).get_mut(&cid) {
            h.remove(me);
        }
    }
    fijar2(&mut c, "read", me, ahora);
    fijar(&mut db, &cid, c);
    e.datos.guardar("chat.json", &db)?;
    Ok(json_con(200, &json!({"ok": true, "c": cid}), None))
}

// ---------- /api/comunidad ----------

fn nombre_limpio(v: Option<&Value>) -> String {
    recortar(&cad(v).split_whitespace().collect::<Vec<_>>().join(" "), 60)
}

pub(crate) fn comunidad(e: &Estado, p: &Peticion, s: Option<&Value>, cid: Option<&str>, ahora_ms: i64) -> Result<Respuesta, Error> {
    let Some(u) = yo(e, p, ahora_ms)? else { return Ok(vacio(401)) };
    let yo_ = texto0(u.get("sub")).to_string();
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    let mut db = cuentas::objeto(e.datos.leer("comunidades.json", json!({}))?, "comunidades.json")?;
    let mut chats = cuentas::objeto(e.datos.leer("chat.json", json!({}))?, "chat.json")?;
    let users = cuentas::objeto(e.datos.leer("usuarios.json", json!({}))?, "usuarios.json")?;
    let ahora = json!(ahora_ms);
    if let Some(s) = s {
        let k = ["crear", "a\u{f1}adir", "grupo", "unirse", "salir"].into_iter().find(|k| s.get(*k).is_some());
        let a = k.and_then(|k| s.get(k)).cloned().unwrap_or(Value::Null);
        let clave = match &a {
            Value::Object(o) => py_str(o.get("id").unwrap_or(&NULO)),
            otro if verdad(Some(otro)) => py_str(otro),
            _ => String::new(),
        };
        if k == Some("crear") {
            let vacia = json!({});
            let a = if a.is_object() { &a } else { &vacia };
            let nombre = nombre_limpio(a.get("name"));
            if nombre.is_empty() {
                return Err(aviso("Ponle un nombre a la comunidad"));
            }
            let gente: Vec<String> = miembros(a, &users).into_iter().filter(|x| *x != yo_).take(1000).collect();
            let (cid, aid) = (token_hex(8), token_hex(8));
            let mut m = vec![yo_.clone()];
            m.extend(gente);
            chats[aid.as_str()] = json!({"m": m, "name": format!("{nombre} \u{b7} Avisos"), "msgs": [], "read": {}, "t": ahora, "by": yo_, "com": cid, "solo_admin": true});
            let desc = recortar(cad(a.get("desc")).trim(), 500);
            fijar(&mut db, &cid, json!({"name": nombre, "desc": desc, "admins": [yo_], "m": m, "grupos": [], "avisos": aid, "t": ahora, "by": yo_}));
            e.datos.guardar("comunidades.json", &db)?;
            e.datos.guardar("chat.json", &chats)?;
            return Ok(json_con(200, &json!({"ok": true, "id": cid}), None));
        }
        let Some(mut com) = db.get(clave.as_str()).cloned() else { return Ok(vacio(404)) };
        if k.is_none() || !esta(&com, "m", &yo_) {
            return Ok(vacio(404));
        }
        match k {
            Some("a\u{f1}adir") => {
                if !esta(&com, "admins", &yo_) {
                    return Err(aviso("Solo los administradores a\u{f1}aden personas"));
                }
                let nuevos: Vec<String> = miembros(&a, &users).into_iter().filter(|x| !esta(&com, "m", x)).collect();
                let mut m = arr(&com, "m").to_vec();
                m.extend(nuevos.iter().map(|x| json!(x)));
                fijar(&mut com, "m", Value::Array(m));
                let av = texto0(com.get("avisos")).to_string();
                if let Some(av) = chats.get_mut(av.as_str()) {
                    let mut m = arr(av, "m").to_vec();
                    for x in &nuevos {
                        if !esta(av, "m", x) {
                            m.push(json!(x));
                        }
                    }
                    fijar(av, "m", Value::Array(m));
                    for x in &nuevos {
                        fijar2(av, "desde", x, ahora.clone());
                    }
                }
            }
            Some("grupo") => {
                if !esta(&com, "admins", &yo_) {
                    return Err(aviso("Solo los administradores crean grupos en la comunidad"));
                }
                let nombre = nombre_limpio(a.get("name"));
                if nombre.is_empty() {
                    return Err(aviso("Ponle un nombre al grupo"));
                }
                let g = token_hex(8);
                chats[g.as_str()] = json!({"m": [yo_], "name": nombre, "msgs": [], "read": {}, "t": ahora, "by": yo_, "com": a.get("id").cloned().unwrap_or(Value::Null)});
                let mut gs = arr(&com, "grupos").to_vec();
                gs.push(json!(g));
                fijar(&mut com, "grupos", Value::Array(gs));
            }
            Some("unirse") => {
                let c = cad(a.get("c"));
                if !esta(&com, "grupos", &c) {
                    return Ok(vacio(404));
                }
                let Some(g) = chats.get_mut(c.as_str()) else { return Ok(vacio(404)) };
                if !esta(g, "m", &yo_) {
                    let mut m = arr(g, "m").to_vec();
                    m.push(json!(yo_));
                    fijar(g, "m", Value::Array(m));
                    fijar2(g, "desde", &yo_, ahora.clone()); // los mensajes de antes ni se ven ni se cifraron para ti
                }
            }
            _ => {
                // salir
                let resto: Vec<Value> = arr(&com, "m").iter().filter(|x| x.as_str() != Some(yo_.as_str())).cloned().collect();
                let mut admins: Vec<Value> = arr(&com, "admins").iter().filter(|x| x.as_str() != Some(yo_.as_str())).cloned().collect();
                if admins.is_empty() {
                    admins = resto.iter().take(1).cloned().collect(); // nunca se queda sin administrador
                }
                let mut ids = vec![texto0(com.get("avisos")).to_string()];
                ids.extend(en_texto(arr(&com, "grupos")));
                for g in ids {
                    if let Some(g) = chats.get_mut(g.as_str()) {
                        let m: Vec<Value> = arr(g, "m").iter().filter(|x| x.as_str() != Some(yo_.as_str())).cloned().collect();
                        fijar(g, "m", Value::Array(m));
                    }
                }
                fijar(&mut com, "admins", Value::Array(admins));
                fijar(&mut com, "m", Value::Array(resto));
            }
        }
        if k == Some("salir") && arr(&com, "m").is_empty() {
            quitar(&mut db, &clave);
        } else {
            fijar(&mut db, &clave, com);
        }
        e.datos.guardar("comunidades.json", &db)?;
        e.datos.guardar("chat.json", &chats)?;
    }
    let mut out: Vec<Value> = Vec::new();
    if let Some(mapa) = db.as_object() {
        for (i, com) in mapa {
            if !esta(com, "m", &yo_) || !cid.is_none_or_vacio_o(i) {
                continue;
            }
            let grupos: Vec<Value> = en_texto(arr(com, "grupos"))
                .iter()
                .filter_map(|g| chats.get(g.as_str()).map(|c| json!({"c": g, "name": c.get("name").cloned().unwrap_or_else(|| json!("")), "n": arr(c, "m").len(), "dentro": esta(c, "m", &yo_)})))
                .collect();
            let mut gente = Map::new();
            if cid.is_some_and(|c| !c.is_empty()) {
                for x in en_texto(arr(com, "m")) {
                    let pr = persona(e, &users, &x, ahora_ms);
                    gente.insert(x, pr);
                }
            }
            out.push(json!({"id": i, "name": com.get("name").cloned().unwrap_or(Value::Null), "desc": com.get("desc").cloned().unwrap_or_else(|| json!("")),
                            "n": arr(com, "m").len(), "admin": esta(com, "admins", &yo_), "avisos": com.get("avisos").cloned().unwrap_or(Value::Null),
                            "grupos": grupos, "gente": Value::Object(gente)}));
        }
    }
    if cid.is_some_and(|c| !c.is_empty()) {
        return Ok(match out.into_iter().next() {
            Some(x) => json_con(200, &x, None),
            None => json_con(404, &json!({"error": "No eres de esa comunidad"}), None),
        });
    }
    Ok(json_con(200, &Value::Array(out), None))
}

/// `not cid or cid == i`, en Rust.
trait SinFiltro {
    fn is_none_or_vacio_o(&self, i: &str) -> bool;
}
impl SinFiltro for Option<&str> {
    fn is_none_or_vacio_o(&self, i: &str) -> bool {
        match self {
            None => true,
            Some(c) => c.is_empty() || *c == i,
        }
    }
}

// ---------- /api/muro ----------

/// Una publicacion: espacios juntos, como mucho una linea en blanco seguida y 280 letras.
pub(crate) fn texto_del_muro(t: &str) -> String {
    let mut a = String::new();
    let mut blanco = false;
    for c in t.chars() {
        if c == ' ' || c == '\t' {
            if !blanco {
                a.push(' ');
                blanco = true;
            }
        } else {
            a.push(c);
            blanco = false;
        }
    }
    let mut b = String::new();
    let mut saltos = 0;
    for c in a.chars() {
        if c == '\n' {
            saltos += 1;
            if saltos <= 2 {
                b.push('\n');
            }
        } else {
            saltos = 0;
            b.push(c);
        }
    }
    recortar(b.trim(), 280)
}

pub(crate) fn muro(e: &Estado, p: &Peticion, s: Option<&Value>, ahora_ms: i64) -> Result<Respuesta, Error> {
    let Some(u) = yo(e, p, ahora_ms)? else { return Ok(vacio(401)) };
    let me = texto0(u.get("sub")).to_string();
    let img = match s.and_then(|s| s.get("img")).filter(|i| verdad(Some(*i))) {
        Some(i) => Some(medios::guardar_foto(&e.datos, &cad(Some(i)))?),
        None => None,
    };
    let r = muro_dentro(e, s, &me, img.as_deref(), ahora_ms);
    if r.is_err() {
        if let Some(i) = &img {
            borrar_media(&e.datos, i); // si la publicacion no se guarda, su foto tampoco se queda
        }
    }
    r
}

fn muro_dentro(e: &Estado, s: Option<&Value>, me: &str, img: Option<&str>, ahora_ms: i64) -> Result<Respuesta, Error> {
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    let mut db = match e.datos.leer("muro.json", json!([]))? {
        Value::Array(a) => a,
        _ => return Err(error_de("muro.json no es una lista".to_string())),
    };
    let users = cuentas::objeto(e.datos.leer("usuarios.json", json!({}))?, "usuarios.json")?;
    if let Some(s) = s {
        let buscar = |db: &Vec<Value>, id: Option<&Value>| -> Option<usize> {
            let id = id.and_then(|i| i.as_i64())?;
            db.iter().position(|x| x.get("id").and_then(|i| i.as_i64()) == Some(id))
        };
        if s.get("like").is_some() || s.get("rt").is_some() {
            // me gusta y republicar: uno por persona; otra vez lo quita
            let k = if s.get("like").is_some() { "like" } else { "rt" };
            if let Some(i) = buscar(&db, s.get(k)) {
                let campo = format!("{k}s");
                if db[i].get(campo.as_str()).and_then(|d| d.get(me)).is_some() {
                    quitar(&mut db[i][campo.as_str()], me);
                } else {
                    fijar2(&mut db[i], &campo, me, json!(ahora_ms));
                }
            }
        } else if s.get("del").is_some() {
            // borrar: solo lo tuyo, y con sus respuestas
            if let Some(i) = buscar(&db, s.get("del")) {
                if texto0(db[i].get("f")) == me {
                    let id = db[i].get("id").and_then(|x| x.as_i64());
                    db.retain(|x| id.is_none() || (x.get("id").and_then(|i| i.as_i64()) != id && x.get("re").and_then(|i| i.as_i64()) != id));
                }
            }
        } else {
            let x = texto_del_muro(&cad(s.get("x")).to_string());
            let v = s.get("v").filter(|v| v.is_object() && es_vid(&cad(v.get("id")))).map(|v| {
                let mut m = Map::new();
                for k in ["id", "title", "channel"] {
                    m.insert(k.to_string(), json!(recortar(&cad(Some(v.get(k).unwrap_or(&json!("")))), 200)));
                }
                Value::Object(m)
            });
            if x.is_empty() && v.is_none() && img.is_none() {
                return Err(aviso("Escribe algo o adjunta un v\u{ed}deo o una foto"));
            }
            let id = match db.last() {
                Some(l) => (ahora_ms).max(l.get("id").and_then(|i| i.as_i64()).unwrap_or(0) + 1), // el id es la hora: nunca se repite
                None => ahora_ms,
            };
            let re = if buscar(&db, s.get("re")).is_some() { s["re"].clone() } else { Value::Null };
            db.push(json!({"id": id, "f": me, "t": ahora_ms, "x": x, "v": v, "img": img, "re": re, "likes": {}, "rts": {}}));
            let desde = db.len().saturating_sub(3000);
            db = db.split_off(desde);
        }
        e.datos.guardar("muro.json", &Value::Array(db.clone()))?;
    }
    let desde = db.len().saturating_sub(300);
    let out = &db[desde..];
    let mut subs: Vec<String> = Vec::new();
    for p in out {
        let f = texto0(p.get("f")).to_string();
        if !subs.contains(&f) {
            subs.push(f);
        }
    }
    for p in out {
        if let Some(r) = p.get("rts").and_then(|r| r.as_object()) {
            for k in r.keys() {
                if !subs.contains(k) {
                    subs.push(k.clone());
                }
            }
        }
    }
    let mut gente = Map::new();
    for k in subs {
        let pr = persona(e, &users, &k, ahora_ms);
        gente.insert(k, pr);
    }
    Ok(json_con(200, &json!({"posts": out, "people": Value::Object(gente), "me": me}), None))
}

// ---------- canales federados ----------

/// `FEDURL`: `http(s)://anfitrion[:puerto][/]`.
pub(crate) fn es_fedurl(u: &str) -> bool {
    let Some(resto) = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")) else { return false };
    let resto = resto.strip_suffix('/').unwrap_or(resto);
    let (host, puerto) = match resto.split_once(':') {
        Some((h, pt)) => (h, Some(pt)),
        None => (resto, None),
    };
    let host_ok = (1..=100).contains(&host.chars().count()) && host.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '-');
    let puerto_ok = puerto.is_none_or_digitos();
    host_ok && puerto_ok
}

trait Puerto {
    fn is_none_or_digitos(&self) -> bool;
}
impl Puerto for Option<&str> {
    fn is_none_or_digitos(&self) -> bool {
        match self {
            None => true,
            Some(t) => (2..=5).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()),
        }
    }
}

/// Los canales que su dueno comparte con otros Brota (`canales_federados`): sin perfil, solo lo publico.
pub(crate) fn canales_federados(e: &Estado) -> Result<Value, Error> {
    let db = cuentas::objeto(e.datos.leer("canales_brota.json", json!({}))?, "canales_brota.json")?;
    let campos = ["id", "archivo", "title", "desc", "poster", "dur", "t", "vistas"];
    let mut canales = Vec::new();
    if let Some(mapa) = db.as_object() {
        for (k, ch) in mapa {
            if !verdad(ch.get("publico")) {
                continue;
            }
            let mut vs: Vec<&Value> = arr(ch, "videos").iter().collect();
            vs.sort_by(|a, b| num(b.get("t")).partial_cmp(&num(a.get("t"))).unwrap_or(std::cmp::Ordering::Equal));
            let videos: Vec<Value> = vs.into_iter().filter(|v| v.get("estado").and_then(|s| s.as_str()).unwrap_or("listo") == "listo").take(60).map(|v| elegir(v, &campos)).collect();
            canales.push(json!({"id": k, "name": ch.get("name").cloned().unwrap_or(Value::Null), "desc": ch.get("desc").cloned().unwrap_or_else(|| json!("")), "videos": videos}));
        }
    }
    Ok(json!({"canales": canales}))
}

pub(crate) fn r_federado(e: &Estado) -> Result<Respuesta, Error> {
    Ok(json_con(200, &canales_federados(e)?, None))
}

/// `/api/fed?u=<otro Brota>`: lo pide tu Brota, no tu navegador (una web ajena no puede usarlo para mirar direcciones).
pub(crate) fn r_fed(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let q = consulta(&p.ruta);
    let base = q.get("u").map(String::as_str).unwrap_or("");
    if e.invitado(p) || !same_site(p) {
        return Ok(vacio(403));
    }
    if !es_fedurl(base) {
        return Ok(vacio(400));
    }
    let mut fallo: Option<String> = None;
    let v = web::con_cache(e, &format!("fed\u{1}{base}"), ahora_ms, || {
        let url = format!("{}/api/federado", base.trim_end_matches('/'));
        match (e.obtener)(&url, "Brota", 1 << 20, 6) {
            Ok(b) => match serde_json::from_str::<Value>(&String::from_utf8_lossy(&b)) {
                Ok(v) => v,
                Err(er) => {
                    fallo = Some(er.to_string());
                    json!({})
                }
            },
            Err(c) => {
                fallo = Some(match c {
                    Some(n) => format!("HTTP Error {n}"),
                    None => "<urlopen error>".to_string(),
                });
                json!({})
            }
        }
    });
    if let Some(m) = fallo {
        return Err(error_de(m));
    }
    Ok(json_con(200, &v, None))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use chrono::NaiveDate;

    fn hora(h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn proxima_hora_de_entrega() {
        assert_eq!(proxima_hora(&[21, 9], hora(8, 0)), hora(9, 0));
        assert_eq!(proxima_hora(&[21, 9], hora(9, 0)), hora(21, 0)); // justo a la hora: la siguiente
        assert_eq!(proxima_hora(&[21, 9], hora(22, 30)), hora(9, 0) + chrono::Duration::days(1));
        assert_eq!(proxima_hora(&[], hora(8, 0)), hora(8, 0));
    }

    #[test]
    fn base64_y_dispositivos() {
        assert!(es_b64("QUJD") && es_b64("QQ==") && es_b64("") && !es_b64("QQ===") && !es_b64("a b") && !es_b64("QQ=a"));
        assert!(es_dev("0123456789abcdef") && !es_dev("0123456789ABCDEF") && !es_dev("0123456789abcde") && !es_dev("0123456789abcdeg"));
    }

    fn cifra_buena() -> Value {
        let clave: String = "A".repeat(80);
        json!({"v": 1, "d": "0123456789abcdef", "iv": "AAAAAAAAAAAAAAAA", "ct": "QUJDRA==", "k": {"0123456789abcdef": clave}, "extra": 1})
    }

    #[test]
    fn el_mensaje_cifrado_solo_deja_lo_suyo() {
        let c = cifrado(&cifra_buena()).unwrap();
        assert!(c.get("extra").is_none());
        assert_eq!(c["ct"], "QUJDRA==");
        let mut m = cifra_buena();
        m["v"] = json!(2);
        assert!(cifrado(&m).is_err());
        let mut m = cifra_buena();
        m["iv"] = json!("corto");
        assert!(cifrado(&m).is_err());
        let mut m = cifra_buena();
        m["k"] = json!({});
        assert!(cifrado(&m).is_err());
        let mut m = cifra_buena();
        m["k"] = json!({"0123456789abcdef": "corta"});
        assert!(cifrado(&m).is_err());
        let mut m = cifra_buena();
        m["ct"] = json!("");
        assert!(cifrado(&m).is_err());
        assert!(cifrado(&json!("texto")).is_err());
    }

    #[test]
    fn texto_del_muro_como_python() {
        assert_eq!(texto_del_muro("  hola \t  mundo\n\n\n\nfin  "), "hola mundo\n\nfin");
        assert_eq!(texto_del_muro(&"a".repeat(400)).chars().count(), 280);
        assert_eq!(texto_del_muro(" \n "), "");
    }

    #[test]
    fn direcciones_de_otro_brota() {
        assert!(es_fedurl("http://192.168.1.5:8092") && es_fedurl("https://brota.example.org/") && es_fedurl("http://amigo.local"));
        assert!(!es_fedurl("ftp://x.org") && !es_fedurl("http://") && !es_fedurl("http://x.org/ruta") && !es_fedurl("http://x.org:1") && !es_fedurl("http://x.org:123456"));
        assert!(!es_fedurl("http://x.org?a=1") && !es_fedurl("http://us@x.org"));
    }

    #[test]
    fn entero_como_int_de_python() {
        assert_eq!(entero(None).unwrap(), 0);
        assert_eq!(entero(Some(&json!(7.9))).unwrap(), 7);
        assert_eq!(entero(Some(&json!(" 12 "))).unwrap(), 12);
        assert_eq!(entero(Some(&json!(""))).unwrap(), 0);
        assert!(entero(Some(&json!("abc"))).is_err());
    }

    #[test]
    fn quitar_conserva_el_orden() {
        let mut v = json!({"a": 1, "b": 2, "c": 3});
        quitar(&mut v, "b");
        assert_eq!(v.as_object().unwrap().keys().collect::<Vec<_>>(), ["a", "c"]);
    }
}
