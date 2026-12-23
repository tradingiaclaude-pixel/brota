//! Utilidades del servidor (T23 F1, paso 3b, bloque 1): firmar y comprobar algoritmos (`/api/algoritmo`), importar
//! suscripciones de Google Takeout (`/api/importar-subs`), yt-dlp al dia (`/api/ytdlp`), lista de espera (`/api/espera`),
//! abrir Brota a la red (`/api/red`) y buscar actualizaciones (`/api/actualizar`).
//! Mismos archivos y mismas respuestas que `server.py`.
//!
//! No hecho aqui: instalar la version nueva (`accion: "instalar"`) y la nota de Obsidian al importar (Brota 4 no la escribe).
use crate::cuentas::{self, Error};
use crate::datos::Datos;
use crate::estado;
use crate::google;
use crate::lectura::{error_de, redondear};
use crate::servidor::{json_con, same_site, token, vacio, Estado, Peticion, Respuesta};
use crate::web::{es_id_canal, recortar, verdad};
use crate::ytdlp;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::sync::Mutex;

/// Un solo candado para los archivos que se leen, cambian y guardan (como `DB_LOCK`).
static CANDADO: Mutex<()> = Mutex::new(());

pub const MSG_CSV_NO: &str = "Este archivo no es el subscriptions.csv de Google Takeout. Pruébalo otra vez.";
pub const MSG_CSV_GRANDE: &str = "Este archivo es demasiado grande. El máximo es 2 MB o 5.000 canales.";
const SUBS_MAX: usize = 3000;
const CSV_MAX_BYTES: usize = 2 << 20;
const CSV_MAX_FILAS: usize = 5000;

/// `str(x)` de Python para un valor JSON (lo habitual; listas y objetos, aproximado).
pub(crate) fn py_str(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Number(n) => n.to_string(),
        otro => otro.to_string(),
    }
}

// ---------- algoritmo ----------

fn num(x: Option<&Value>, lo: f64, hi: f64) -> f64 {
    let f = match x {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    };
    match f {
        Some(f) => hi.min(lo.max(f)),
        None => lo,
    }
}

/// Los primeros `n` elementos de lo que sea una lista o un texto (`(x or [])[:n]`); lo demas, en Python, es un error.
fn primeros(v: Option<&Value>, n: usize) -> Result<Vec<Value>, Error> {
    if !verdad(v) {
        return Ok(Vec::new());
    }
    match v {
        Some(Value::Array(a)) => Ok(a.iter().take(n).cloned().collect()),
        Some(Value::String(t)) => Ok(t.chars().take(n).map(|c| Value::String(c.to_string())).collect()),
        _ => Err(error_de("el objeto no admite cortes".to_string())),
    }
}

/// Lo que se comparte de un algoritmo: pesos, mandos, temas y reglas. Nunca el historial.
pub fn algoritmo(a: &Value, de: &str, ahora_ms: i64) -> Result<Value, Error> {
    let vacio_o = Map::new();
    let k = a.get("knobs").and_then(|k| k.as_object()).unwrap_or(&vacio_o);
    let w: Vec<Value> = primeros(a.get("w"), 8)?.iter().map(|x| json!(redondear(num(Some(x), 0.0, 3.0), 3))).collect();
    let mut knobs = Map::new();
    for n in ["explore", "fresh"] {
        let v = match k.get(n) {
            None => redondear(num(Some(&json!(0.3)), 0.0, 1.0), 2),
            Some(x) => redondear(num(Some(x), 0.0, 1.0), 2),
        };
        knobs.insert(n.to_string(), json!(v));
    }
    let temas = a.get("temas").map(py_str).unwrap_or_default();
    let reglas: Vec<Value> = primeros(a.get("reglas"), 10)?.iter().map(|r| json!(recortar(&py_str(r), 120))).collect();
    Ok(json!({"v": 1, "de": de, "t": ahora_ms, "w": w, "knobs": knobs, "temas": recortar(&temas, 300), "reglas": reglas}))
}

/// HMAC-SHA256 del algoritmo con la clave de este Brota (JSON con claves ordenadas y sin espacios), igual que `firma` de Python.
pub fn firma(d: &Datos, alg: &Value) -> std::io::Result<String> {
    let k = cuentas::clave(d)?;
    Ok(cuentas::hmac_hex(&k, &serde_json::to_string(&cuentas::ordenado(alg)).unwrap_or_default()))
}

/// Los pesos (`w`) y los mandos (`knobs`) se firmaron como decimales (`1.0`), pero el navegador los devuelve como `1`:
/// aqui se vuelven a escribir como decimales, que es como los firmo `algoritmo` (y la 3.8 de Python).
fn con_decimales(alg: &Value) -> Value {
    let dec = |v: &Value| match v {
        Value::Number(n) => n.as_f64().map_or_else(|| v.clone(), |f| json!(f)),
        _ => v.clone(),
    };
    let mut a = alg.clone();
    if let Some(w) = a.get_mut("w").and_then(|w| w.as_array_mut()) {
        for x in w.iter_mut() {
            *x = dec(x);
        }
    }
    if let Some(k) = a.get_mut("knobs").and_then(|k| k.as_object_mut()) {
        for x in k.values_mut() {
            *x = dec(x);
        }
    }
    a
}

/// La firma de lo que vuelve del navegador, con los numeros enteros como los dejo `JSON.stringify`.
fn firma_de_viaje(d: &Datos, alg: &Value) -> std::io::Result<String> {
    firma(d, &con_decimales(alg))
}

fn iguales(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub(crate) fn r_algoritmo(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64) -> Result<Respuesta, Error> {
    let me = cuentas::quien(&e.datos, token(p).as_deref())?;
    if me.is_none() && e.invitado(p) {
        return Ok(vacio(401));
    }
    if let Some(f) = s.get("firmar").filter(|f| f.is_object()) {
        // el nombre lo pone el servidor: nadie firma por otro
        let de = me.as_ref().and_then(|u| u.get("name")).map(py_str).unwrap_or_else(|| "El dueño de este Brota".to_string());
        let alg = algoritmo(f, &de, ahora_ms)?;
        let sig = firma(&e.datos, &alg)?;
        return Ok(json_con(200, &json!({"alg": alg, "sig": sig}), None));
    }
    let ok = match s.get("comprobar").filter(|c| c.is_object()) {
        Some(c) => {
            let sig = s.get("sig").map(py_str).unwrap_or_default();
            iguales(&firma(&e.datos, c)?, &sig) || iguales(&firma_de_viaje(&e.datos, c)?, &sig)
        }
        None => false,
    };
    Ok(json_con(200, &json!({"ok": ok}), None))
}

// ---------- importar suscripciones (subscriptions.csv de Takeout) ----------

/// Como `csv.reader` de Python con sus valores de fabrica: comillas dobles, `""` dentro de comillas, saltos de linea dentro de comillas.
fn filas_csv(t: &str) -> Vec<Vec<String>> {
    let mut filas: Vec<Vec<String>> = Vec::new();
    let mut fila: Vec<String> = Vec::new();
    let mut campo = String::new();
    let mut en_comillas = false;
    let mut hay = false;
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        if en_comillas {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    campo.push('"');
                    it.next();
                } else {
                    en_comillas = false;
                }
            } else {
                campo.push(c);
            }
            continue;
        }
        match c {
            '"' if campo.is_empty() => {
                en_comillas = true;
                hay = true;
            }
            ',' => {
                fila.push(std::mem::take(&mut campo));
                hay = true;
            }
            '\r' | '\n' => {
                if c == '\r' && it.peek() == Some(&'\n') {
                    it.next();
                }
                if hay || !campo.is_empty() {
                    fila.push(std::mem::take(&mut campo));
                }
                filas.push(std::mem::take(&mut fila));
                hay = false;
            }
            _ => {
                campo.push(c);
                hay = true;
            }
        }
    }
    if hay || !campo.is_empty() || !fila.is_empty() {
        fila.push(campo);
        filas.push(fila);
    }
    filas
}

/// `leer_subs_csv`: los canales (sin repetir) y cuantas filas no valian. Cabecera en espanol o en ingles.
pub fn leer_subs_csv(texto: &str) -> Result<(Vec<Value>, usize), Error> {
    if texto.len() > CSV_MAX_BYTES {
        return Err(Error::Aviso(MSG_CSV_GRANDE.into()));
    }
    let filas: Vec<Vec<String>> = filas_csv(texto.trim_start_matches('\u{feff}')).into_iter().filter(|f| f.iter().any(|c| !c.trim().is_empty())).collect();
    if filas.len() > CSV_MAX_FILAS + 1 {
        return Err(Error::Aviso(MSG_CSV_GRANDE.into()));
    }
    let mut vistos: HashSet<String> = HashSet::new();
    let mut canales: Vec<Value> = Vec::new();
    let mut malas = 0;
    for (i, f) in filas.iter().enumerate() {
        let cid = f.first().map(|x| x.trim()).unwrap_or("");
        if !es_id_canal(cid) {
            if i > 0 {
                malas += 1; // la primera fila es la cabecera: no cuenta como mala
            }
            continue;
        }
        if !vistos.insert(cid.to_string()) {
            continue;
        }
        let crudo: String = f.get(2).map(|n| n.chars().map(|c| if c < ' ' || c == '\u{7f}' { ' ' } else { c }).collect()).unwrap_or_default();
        let nombre = recortar(crudo.trim(), 100);
        canales.push(json!({"id": cid, "name": if nombre.is_empty() { cid.to_string() } else { nombre }}));
    }
    if canales.is_empty() {
        return Err(Error::Aviso(MSG_CSV_NO.into()));
    }
    Ok((canales, malas))
}

/// `limpiar_subs`: fuera las entradas que no son un canal (sin id), como `server.py`.
pub fn limpiar_subs(subs: &[Value]) -> Vec<Value> {
    let vale = |id: &str| !matches!(id.trim_matches(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)), "" | "null" | "undefined");
    subs.iter().filter(|c| c.get("id").and_then(Value::as_str).is_some_and(vale)).cloned().collect()
}

/// `unir_subs`: suma los canales nuevos a los que ya hay (por `id`) sin pasar de 3.000. Devuelve (lista, importados, ya, fuera).
pub fn unir_subs(actuales: &[Value], nuevos: &[Value]) -> (Vec<Value>, usize, usize, usize) {
    let mut subs = limpiar_subs(actuales);
    let mut ids: HashSet<String> = subs.iter().filter_map(|c| c.get("id").and_then(|i| i.as_str()).map(String::from)).collect();
    let (mut importados, mut ya, mut fuera) = (0, 0, 0);
    for c in nuevos {
        let id = c.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string();
        if ids.contains(&id) {
            ya += 1;
        } else if subs.len() >= SUBS_MAX {
            fuera += 1;
        } else {
            subs.push(c.clone());
            ids.insert(id);
            importados += 1;
        }
    }
    (subs, importados, ya, fuera)
}

pub(crate) fn r_importar_subs(e: &Estado, p: &Peticion, s: &Value) -> Result<Respuesta, Error> {
    if e.invitado(p) {
        return Ok(vacio(403));
    }
    let Some(csv) = s.get("csv").and_then(|c| c.as_str()) else { return Err(Error::Aviso(MSG_CSV_NO.into())) };
    let (nuevos, malas) = leer_subs_csv(csv)?;
    let me = cuentas::quien(&e.datos, token(p).as_deref())?.filter(|u| !verdad(u.get("anon")));
    let sub = me.as_ref().and_then(|u| u.get("sub")).and_then(|s| s.as_str()).map(String::from);
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner()); // se lee, se une y se guarda dentro del candado
    let nombre = match &sub {
        Some(u) => estado::archivo_de_usuario(u),
        None => "datos.json".to_string(),
    };
    // si otro guardo una version mas nueva mientras tanto, el guardado se rechaza: se vuelve a unir sobre lo ultimo (hasta 3 veces)
    let mut resultado = None;
    for _ in 0..3 {
        let mut est = estado::cargar(&e.datos, sub.as_deref(), false)?;
        let actuales: Vec<Value> = est.get("subs").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let (subs, importados, ya, fuera) = unir_subs(&actuales, &nuevos);
        est.insert("subs".into(), Value::Array(subs.clone()));
        if let Some(rev) = estado::guardar_estado(&e.datos, &nombre, &mut est)? {
            resultado = Some((subs, importados, ya, fuera, rev));
            break;
        }
    }
    let Some((subs, importados, ya, fuera, rev)) = resultado else {
        return Err(Error::Aviso("Brota estaba guardando otros cambios. Vuelve a importar.".into()));
    };
    Ok(json_con(200, &json!({"ok": true, "importados": importados, "ya": ya, "fuera": fuera, "malas": malas, "subs": subs, "rev": rev}), None))
}

// ---------- yt-dlp al dia ----------

/// `_ytdlp_apagado`: encendido de fabrica; solo se apaga si la persona lo apago (o dijo «no» en el interruptor de antes).
fn ytdlp_apagado(c: &Value) -> bool {
    c.get("ytdlp_ok") == Some(&Value::Bool(false)) || (c.get("ytdlp_ok").is_none() && c.get("ytdlp_auto") == Some(&Value::Bool(false)))
}

/// ¿Puede Brota bajar yt-dlp por su cuenta (al arrancar o en la primera busqueda)? No si la persona lo apago en Ajustes.
pub fn ytdlp_descarga_permitida(d: &Datos) -> bool {
    !ytdlp_apagado(&d.leer("config.json", json!({})).unwrap_or_else(|_| json!({})))
}

/// Ajuste «Sugerencias de busqueda» (config.json, clave `sugerencias`): apagado de fabrica. Solo con `true` se
/// envia a YouTube lo que se escribe en Buscar (predictor y «Quizas quisiste decir»).
pub fn sugerencias_activas(d: &Datos) -> bool {
    d.leer("config.json", json!({})).ok().and_then(|c| c.get("sugerencias").and_then(Value::as_bool)).unwrap_or(false)
}

/// Enciende o apaga el ajuste sin tocar el resto de config.json. Si config.json no se puede leer, no lo sobrescribe.
pub fn poner_sugerencias(d: &Datos, activo: bool) -> std::io::Result<()> {
    let mut c = d.leer("config.json", json!({}))?;
    let Some(o) = c.as_object_mut() else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "config.json no es un objeto"));
    };
    o.insert("sugerencias".into(), Value::Bool(activo));
    d.guardar("config.json", &c)
}

/// `ytd_info`: la version que usa Brota (la fijada), si esta en automatico, y si ya se bajo.
pub fn ytdlp_info(e: &Estado) -> Value {
    let bajada = ytdlp::ruta_local(&e.datos.raiz, cfg!(windows)).exists();
    json!({"version": ytdlp::VERSION, "auto": !ytdlp_apagado(&e.cfg()), "fija": ytdlp::VERSION, "nueva": "", "bajada": bajada})
}

/// Cambia una clave de `config.json` sin perder las demas (si el archivo no se puede leer, no se escribe nada encima).
fn poner_config(e: &Estado, clave: &str, valor: Value) -> Result<(), Error> {
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    poner_config_dentro(e, clave, valor)
}

/// Lo mismo, para quien ya tiene el candado.
fn poner_config_dentro(e: &Estado, clave: &str, valor: Value) -> Result<(), Error> {
    let mut c = match e.datos.leer("config.json", json!({}))? {
        Value::Object(m) => m,
        _ => return Err(error_de("config.json no es un objeto".to_string())),
    };
    c.insert(clave.to_string(), valor);
    e.datos.guardar("config.json", &Value::Object(c))?;
    Ok(())
}

pub(crate) fn r_ytdlp(e: &Estado, p: &Peticion, s: &Value) -> Result<Respuesta, Error> {
    if e.invitado(p) {
        return Ok(vacio(403));
    }
    let auto = verdad(s.get("auto"));
    poner_config(e, "ytdlp_ok", json!(auto))?;
    if auto {
        (e.bajar_ytdlp)();
    }
    Ok(json_con(200, &ytdlp_info(e), None))
}

pub(crate) fn r_red(e: &Estado, p: &Peticion, s: &Value) -> Result<Respuesta, Error> {
    if e.invitado(p) {
        return Ok(vacio(403));
    }
    let on = verdad(s.get("on"));
    // lo guardado y la red local cambian juntos: dos peticiones a la vez no dejan una cosa y la otra distintas
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    poner_config_dentro(e, "red", json!(on))?;
    let estado = (e.poner_red)(on)?;
    Ok(json_con(200, &json!({"red": estado}), None))
}

// ---------- lista de espera ----------

pub(crate) fn r_espera(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64) -> Result<Respuesta, Error> {
    let _ = p;
    let credencial = s.get("credential").map(py_str).unwrap_or_default();
    let client_id = e.cfg().get("google_client_id").and_then(|c| c.as_str()).unwrap_or("").to_string();
    let info = match (e.consultar)(&credencial) {
        Ok(i) => i,
        Err(google::Consulta::Rechazado) => return Err(Error::Aviso("token de Google no válido".into())),
        Err(google::Consulta::SinRed(m)) => return Err(Error::Aviso(format!("No se pudo hablar con Google: {m}"))),
    };
    let u = google::validar_token(&info, &client_id, ahora_ms / 1000)?;
    let email = u["email"].as_str().unwrap_or("").to_string();
    let _g = CANDADO.lock().unwrap_or_else(|x| x.into_inner());
    let mut lista = match e.datos.leer("espera.json", json!([]))? {
        Value::Array(a) => a,
        _ => return Err(error_de("espera.json no es una lista".to_string())),
    };
    let nuevo = lista.iter().all(|x| x.get("email").and_then(|m| m.as_str()) != Some(email.as_str()));
    if nuevo {
        lista.push(json!({"email": email, "name": u["name"], "t": ahora_ms, "plus": verdad(s.get("plus"))}));
        e.datos.guardar("espera.json", &Value::Array(lista.clone()))?;
    }
    let puesto = lista.iter().position(|x| x.get("email").and_then(|m| m.as_str()) == Some(email.as_str())).map_or(0, |i| i + 1);
    Ok(json_con(200, &json!({"ok": true, "nuevo": nuevo, "name": u["name"], "puesto": puesto}), None))
}

// ---------- actualizar Brota: solo buscar ----------

const ACT_API: &str = "https://api.github.com/repos/tradingiaclaude-pixel/brota/releases/latest";
const ACT_MAX: i64 = 200 << 20;

/// «v3.7.4» o «3.7.4» -> (3, 7, 4); cualquier otra cosa, `None`.
pub fn act_version(s: &str) -> Option<(u32, u32, u32)> {
    let r = s.strip_prefix('v').unwrap_or(s);
    let p: Vec<&str> = r.split('.').collect();
    if p.len() != 3 || p.iter().any(|x| x.is_empty() || x.len() > 3 || !x.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some((p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?))
}

/// Para comparar: la serie nueva (v1.x.y, la app en Rust) va POR DELANTE de cualquier 3.x.
pub fn act_orden(v: (u32, u32, u32)) -> (u32, u32, u32, u32) {
    (if v.0 == 1 { 2 } else { 1 }, v.0, v.1, v.2)
}

fn digest_ok(d: &str) -> bool {
    d.strip_prefix("sha256:").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// Pregunta a GitHub por la ultima version (como `act_buscar`; en un minuto no vuelve a preguntar). `Err(())` = «red».
pub fn act_buscar(e: &Estado, ahora_ms: i64) -> Result<Value, ()> {
    {
        let c = e.act_cache.lock().unwrap_or_else(|x| x.into_inner());
        if let Some((t, v)) = c.as_ref() {
            if *t > ahora_ms - 60_000 {
                return Ok(v.clone());
            }
        }
    }
    let b = (e.obtener)(ACT_API, "Brota-Updater/1", 1 << 20, 15).map_err(|_| ())?;
    let d: Value = serde_json::from_slice(&b).map_err(|_| ())?;
    let sin_publicar = !d.is_object() || verdad(d.get("draft")) || verdad(d.get("prerelease"));
    let nueva = if sin_publicar { None } else { d.get("tag_name").and_then(|t| t.as_str()).and_then(act_version) };
    let nueva = nueva.ok_or(())?;
    let actual = act_version(&e.version).unwrap_or((0, 0, 0)); // una version que no es «x.y.z» se trata como la mas vieja
    let tipo = match e.sistema {
        "windows" => Some(("exe", "Brota.exe")),
        "linux" => Some(("targz", "Brota-Linux.tar.gz")),
        _ => None,
    };
    let hay = act_orden(nueva) > act_orden(actual); // solo se ofrece subir, nunca bajar
    let mut out = json!({"actual": e.version, "ultima": format!("{}.{}.{}", nueva.0, nueva.1, nueva.2), "hay": hay,
                         "enlace": "https://github.com/tradingiaclaude-pixel/brota/releases/latest", "tipo": tipo.map_or("manual", |t| t.0), "reinstalar": false});
    if let (true, Some((_, archivo))) = (hay, tipo) {
        let a = d.get("assets").and_then(|x| x.as_array()).and_then(|l| l.iter().find(|x| x.is_object() && x.get("name").and_then(|n| n.as_str()) == Some(archivo)));
        if a.is_none() && act_orden(nueva).0 == 2 {
            // la serie nueva no trae archivo para este sistema: no se ofrece ni se da error
            out["hay"] = json!(false);
            out["tipo"] = json!("manual");
        } else {
            let a = a.ok_or(())?;
            let dg = a.get("digest").map(py_str).filter(|d| d != "None").unwrap_or_default();
            let tam = a.get("size").and_then(|t| t.as_i64()).filter(|t| *t > 0 && *t <= ACT_MAX);
            if !digest_ok(&dg) || tam.is_none() {
                return Err(()); // sin sha256 publicado no se instala nada
            }
            out["tipo"] = json!("manual"); // instalar desde aqui aun no esta hecho: se ofrece la descarga a mano
        }
    }
    *e.act_cache.lock().unwrap_or_else(|x| x.into_inner()) = Some((ahora_ms, out.clone()));
    Ok(out)
}

pub(crate) fn r_actualizar(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64) -> Result<Respuesta, Error> {
    let h = p.cab("host").unwrap_or("").to_lowercase();
    let n = p.puerto;
    let host_propio = h == format!("localhost:{n}") || h == format!("127.0.0.1:{n}") || h == format!("[::1]:{n}");
    if e.invitado(p) || !same_site(p) || !host_propio {
        return Ok(vacio(403)); // ni por la red, ni con la direccion de este ordenador en la red, ni desde otra web
    }
    match s.get("accion").and_then(|a| a.as_str()) {
        Some("buscar") => Ok(json_con(200, &act_buscar(e, ahora_ms).unwrap_or_else(|_| json!({"error": "red"})), None)),
        Some("instalar") => Ok(json_con(200, &json!({"estado": "error", "causa": "instalar", "pct": 0}), None)),
        Some("estado") => Ok(json_con(200, &json!({"estado": "libre", "causa": "", "pct": 0}), None)),
        _ => Ok(vacio(400)),
    }
}

/// `GET /api/registro`: tu registro de errores, para descargarlo desde «Tus datos»; solo en este equipo.
pub(crate) fn r_registro(e: &Estado, p: &Peticion) -> Respuesta {
    if e.invitado(p) || !same_site(p) {
        return vacio(403);
    }
    let mut r = vacio(200);
    for f in ["brota.log.1", "brota.log"] {
        r.cuerpo.extend(std::fs::read(e.datos.ruta(f)).unwrap_or_default());
    }
    r.extra = vec![("Content-Disposition", "attachment; filename=\"brota.log\"".to_string()), ("Cache-Control", "no-store".to_string())];
    r
}

/// `POST /api/registro/borrar`.
pub(crate) fn r_registro_borrar(e: &Estado, p: &Peticion) -> Result<Respuesta, Error> {
    if e.invitado(p) || !same_site(p) {
        return Ok(vacio(403));
    }
    for f in ["brota.log.1", "brota.log"] {
        let ruta = e.datos.ruta(f);
        if ruta.is_file() {
            std::fs::remove_file(ruta).map_err(Error::Disco)?;
        }
    }
    Ok(json_con(200, &serde_json::json!({"ok": true}), None))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ID1: &str = "UCaaaaaaaaaaaaaaaaaaaaaa";
    const ID2: &str = "UCbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn csv_de_takeout() {
        let t = format!("\u{feff}ID del canal,URL del canal,Título del canal\r\n{ID1},http://www.youtube.com/channel/{ID1},\"Ana, \"\"la\"\" mejor\"\r\n\r\n{ID2},u,\n{ID1},u,Repetido\nmala,u,x\n");
        let (c, malas) = leer_subs_csv(&t).unwrap();
        assert_eq!(malas, 1);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], json!({"id": ID1, "name": "Ana, \"la\" mejor"}));
        assert_eq!(c[1], json!({"id": ID2, "name": ID2})); // sin nombre: el id
    }

    #[test]
    fn csv_que_no_vale() {
        let no = |t: &str| match leer_subs_csv(t) {
            Err(Error::Aviso(m)) => m,
            otro => panic!("{otro:?}"),
        };
        assert_eq!(no("a,b,c\n1,2,3\n"), MSG_CSV_NO);
        assert_eq!(no(""), MSG_CSV_NO);
        assert_eq!(no(&"x".repeat(CSV_MAX_BYTES + 1)), MSG_CSV_GRANDE);
        let muchas = (0..5002).map(|i| format!("UC{:022},u,n", i)).collect::<Vec<_>>().join("\n");
        assert_eq!(no(&format!("h\n{muchas}")), MSG_CSV_GRANDE);
    }

    #[test]
    fn nombre_sin_controles_y_corto() {
        let t = format!("h\n{ID1},u,\"  a\u{1}b\u{7f}c {}\"", "x".repeat(200));
        let (c, _) = leer_subs_csv(&t).unwrap();
        let n = c[0]["name"].as_str().unwrap();
        assert!(n.starts_with("a b c x") && n.chars().count() == 100);
    }

    #[test]
    fn unir_sin_pasar_del_tope() {
        let ya = vec![json!({"id": ID1, "name": "A"}), json!("raro")];
        let (s, i, y, f) = unir_subs(&ya, &[json!({"id": ID1, "name": "otro"}), json!({"id": ID2, "name": "B"})]);
        assert_eq!((s.len(), i, y, f), (2, 1, 1, 0));
        let llena: Vec<Value> = (0..SUBS_MAX).map(|i| json!({"id": format!("x{i}")})).collect();
        let (s, i, _, f) = unir_subs(&llena, &[json!({"id": ID2, "name": "B"})]);
        assert_eq!((s.len(), i, f), (SUBS_MAX, 0, 1));
    }

    #[test]
    fn el_algoritmo_se_acota() {
        let a = json!({"w": [5, -1, 0.12345, "x", true, 1, 1, 1, 9, 9], "knobs": {"explore": 7, "fresh": "no"}, "temas": "t".repeat(400), "reglas": ["r".repeat(200), 5, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]});
        let r = algoritmo(&a, "Ana", 1234).unwrap();
        assert_eq!(r["v"], 1);
        assert_eq!(r["de"], "Ana");
        assert_eq!(r["t"], 1234);
        assert_eq!(serde_json::to_string(&r["w"]).unwrap(), "[3.0,0.0,0.123,0.0,1.0,1.0,1.0,1.0]");
        assert_eq!(serde_json::to_string(&r["knobs"]).unwrap(), r#"{"explore":1.0,"fresh":0.0}"#);
        assert_eq!(r["temas"].as_str().unwrap().len(), 300);
        assert_eq!(r["reglas"].as_array().unwrap().len(), 10);
        assert_eq!(r["reglas"][0].as_str().unwrap().len(), 120);
        assert_eq!(r["reglas"][1], "5");
        let sin = algoritmo(&json!({}), "x", 0).unwrap();
        assert_eq!(serde_json::to_string(&sin["knobs"]).unwrap(), r#"{"explore":0.3,"fresh":0.3}"#);
        assert_eq!(sin["w"], json!([]));
    }

    #[test]
    fn versiones_de_actualizacion() {
        assert_eq!(act_version("v3.7.4"), Some((3, 7, 4)));
        assert_eq!(act_version("1.0.0"), Some((1, 0, 0)));
        for malo in ["", "v3.7", "3.7.4.1", "3.7.x", "v1234.0.0", "3..4", "v-1.0.0"] {
            assert_eq!(act_version(malo), None, "{malo}");
        }
        assert!(act_orden((1, 0, 0)) > act_orden((3, 8, 1))); // la serie 1 va por delante de cualquier 3.x
        assert!(act_orden((3, 8, 2)) > act_orden((3, 8, 1)));
        assert!(act_orden((2, 0, 0)) < act_orden((3, 0, 0)));
    }

    #[test]
    fn la_firma_es_la_de_python() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        d.guardar("clave.json", &json!({"k": "clave-de-prueba"})).unwrap();
        let alg: Value = serde_json::from_str(r#"{"b": [1.5, "ñ"], "a": 1}"#).unwrap();
        // calculado con Python: hmac.new(k, json.dumps(alg, sort_keys=True, separators=(",", ":"), ensure_ascii=False), sha256)
        assert_eq!(firma(&d, &alg).unwrap(), "ecd5aa11ef1eacf588bd6508fff180b375e7342d82062b4a6985f88922a8cb86");
    }

    #[test]
    fn la_firma_de_python_vale_tal_cual_y_tras_el_viaje_por_el_navegador() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        d.guardar("clave.json", &json!({"k": "clave-de-prueba"})).unwrap();
        // calculado con el codigo de server.py (json.dumps con sort_keys y separadores), con numeros como 1.0
        let de_python = r#"{"de":"Ana","knobs":{"explore":0.3,"fresh":1.0},"reglas":["a"],"t":5,"temas":"rust","v":1,"w":[1.0,0.5,3.0]}"#;
        let vector = "298a4ad88f569d028c58a4aa77dc8d44859119b72438a702e4374a5157de92cf";
        let alg: Value = serde_json::from_str(de_python).unwrap();
        assert_eq!(firma(&d, &alg).unwrap(), vector);
        // el navegador devuelve 1 y 3 donde se firmo 1.0 y 3.0
        let vuelta: Value = serde_json::from_str(r#"{"de":"Ana","knobs":{"explore":0.3,"fresh":1},"reglas":["a"],"t":5,"temas":"rust","v":1,"w":[1,0.5,3]}"#).unwrap();
        assert_ne!(firma(&d, &vuelta).unwrap(), vector);
        assert_eq!(firma_de_viaje(&d, &vuelta).unwrap(), vector);
        assert_eq!(firma_de_viaje(&d, &alg).unwrap(), vector);
        // un peso cambiado no vale de ninguna manera
        let otro: Value = serde_json::from_str(r#"{"de":"Ana","knobs":{"explore":0.3,"fresh":1},"reglas":["a"],"t":5,"temas":"rust","v":1,"w":[2,0.5,3]}"#).unwrap();
        assert_ne!(firma(&d, &otro).unwrap(), vector);
        assert_ne!(firma_de_viaje(&d, &otro).unwrap(), vector);
    }

    #[test]
    fn la_descarga_al_arrancar_respeta_el_interruptor() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        assert!(ytdlp_descarga_permitida(&d));
        d.guardar("config.json", &json!({"ytdlp_ok": false})).unwrap();
        assert!(!ytdlp_descarga_permitida(&d));
        d.guardar("config.json", &json!({"ytdlp_ok": true})).unwrap();
        assert!(ytdlp_descarga_permitida(&d));
    }

    #[test]
    fn el_ajuste_de_sugerencias_esta_apagado_de_fabrica_y_conserva_el_resto() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        assert!(!sugerencias_activas(&d));
        d.guardar("config.json", &json!({"ytdlp_ok": false, "otra": 1})).unwrap();
        assert!(!sugerencias_activas(&d));
        poner_sugerencias(&d, true).unwrap();
        assert!(sugerencias_activas(&d));
        let c = d.leer("config.json", json!({})).unwrap();
        assert_eq!(c["ytdlp_ok"], json!(false));
        assert_eq!(c["otra"], json!(1));
        poner_sugerencias(&d, false).unwrap();
        assert!(!sugerencias_activas(&d));
        // solo `true` lo enciende
        d.guardar("config.json", &json!({"sugerencias": "si"})).unwrap();
        assert!(!sugerencias_activas(&d));
    }

    #[test]
    fn un_config_roto_no_se_sobrescribe_al_cambiar_el_ajuste() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        std::fs::write(t.path().join("config.json"), b"{roto").unwrap();
        assert!(!sugerencias_activas(&d));
        assert!(poner_sugerencias(&d, true).is_err());
        assert_eq!(std::fs::read(t.path().join("config.json")).unwrap(), b"{roto");
    }

    #[test]
    fn apagado_de_ytdlp() {
        assert!(!ytdlp_apagado(&json!({})));
        assert!(ytdlp_apagado(&json!({"ytdlp_ok": false})));
        assert!(!ytdlp_apagado(&json!({"ytdlp_ok": true, "ytdlp_auto": false})));
        assert!(ytdlp_apagado(&json!({"ytdlp_auto": false})));
        assert!(!ytdlp_apagado(&json!({"ytdlp_ok": 0})));
    }

    #[test]
    fn digest_de_github() {
        assert!(digest_ok(&format!("sha256:{}", "a".repeat(64))));
        assert!(!digest_ok(&format!("sha256:{}", "A".repeat(64))) && !digest_ok("sha256:abc") && !digest_ok(""));
    }
}
