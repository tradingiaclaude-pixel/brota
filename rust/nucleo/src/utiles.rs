//! Utilidades del servidor (T23 F1, paso 3b, bloque 1): firmar y comprobar algoritmos (`/api/algoritmo`), importar
//! suscripciones de Google Takeout (`/api/importar-subs`), yt-dlp al dia (`/api/ytdlp`), lista de espera (`/api/espera`),
//! abrir Brota a la red (`/api/red`) y buscar actualizaciones (`/api/actualizar`).
//! Mismos archivos y mismas respuestas que `server.py`.
//!
//! Las actualizaciones estan en `actualizar.rs`. No hecho aqui: la nota de Obsidian al importar (Brota 4 no la escribe).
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

pub const MSG_CSV_NO: &str = "Este archivo no es el subscriptions.csv de Google Takeout. Pruébalo otra vez.";
pub const MSG_CSV_GRANDE: &str = "Este archivo es demasiado grande. El máximo es 2 MB o 5.000 canales.";
pub(crate) const SUBS_MAX: usize = 3000;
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
        let nombre = f.get(2).map_or("", String::as_str);
        // el apostrofo que «Exportar CSV» pone contra las formulas
        let nombre = nombre.strip_prefix('\'').filter(|n| n.starts_with(['=', '+', '-', '@', '\t', '\r'])).unwrap_or(nombre);
        let crudo: String = Some(nombre).map(|n| n.chars().map(|c| if c < ' ' || c == '\u{7f}' { ' ' } else { c }).collect()).unwrap_or_default();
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
    let _g = e.datos.candado()?; // se lee, se une y se guarda dentro del candado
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
    let _g = d.candado()?;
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
    let _g = e.datos.candado()?;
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
    let _g = e.datos.candado()?;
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
    let _g = e.datos.candado()?;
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

/// `POST /api/fase`: la pagina dice cuanto ha tardado en verse el video. Solo el dueno, desde este equipo.
pub(crate) fn r_fase(e: &Estado, p: &Peticion, s: &Value) -> Respuesta {
    if e.invitado(p) || !same_site(p) {
        return vacio(403);
    }
    let Some(ms) = s.get("ms").and_then(Value::as_u64).filter(|ms| *ms <= 600_000) else { return vacio(400) };
    let nota = if s.get("oculta") == Some(&Value::Bool(true)) { " (ventana oculta)" } else { "" };
    crate::registro::fase(&e.datos.raiz, "reproduccion", ms.into(), nota);
    json_con(200, &json!({"ok": true}), None)
}

/// `/api/copias`: si el archivo de tus datos esta danado, que copias diarias hay (`s` vacio), volver a una (`{"dia"}`) o
/// empezar de cero (`{"cero": true}`). El danado se queda aparte, y uno que se lee bien no se cambia nunca desde aqui.
/// Solo el dueno, desde este equipo.
pub(crate) fn r_copias(e: &Estado, p: &Peticion, s: Option<&Value>, ahora_ms: i64) -> Result<Respuesta, Error> {
    if e.invitado(p) || !same_site(p) {
        return Ok(vacio(403));
    }
    let u = crate::social::yo(e, p, ahora_ms)?.filter(|u| u.get("anon") != Some(&Value::Bool(true)));
    let sub = u.as_ref().and_then(|u| u.get("sub")).and_then(Value::as_str);
    let nombre = sub.map_or_else(|| "datos.json".to_string(), estado::archivo_de_usuario);
    let d = &e.datos;
    let _c = d.candado().map_err(Error::Disco)?;
    let ruta = d.ruta(&nombre);
    // ocupado, sin permiso o sin archivo: puede estar bien
    let roto = std::fs::read(&ruta).is_ok_and(|b| !serde_json::from_slice::<Value>(&b).is_ok_and(|v| v.is_object()));
    let dias = d.dias_copia(&nombre);
    let Some(s) = s else {
        let cuantos = |v: &Value, k: &str| v.get(k).and_then(Value::as_array).map_or(0, Vec::len);
        let leidas = dias.iter().filter(|_| roto).filter_map(|dia| Some((dia, d.leer_copia(&nombre, dia).filter(|v| verdad(Some(v)))?)));
        let copias: Vec<Value> = leidas.map(|(dia, v)| json!({"dia": dia, "subs": cuantos(&v, "subs"), "historial": cuantos(&v, "history")})).collect();
        return Ok(json_con(200, &json!({"roto": roto, "copias": copias}), None));
    };
    if !roto {
        return Err(Error::Aviso("Tus datos se leen bien: no hace falta recuperar nada.".into()));
    }
    let dia = s.get("dia").and_then(Value::as_str).filter(|x| dias.iter().any(|d| d == x));
    let copia = dia.and_then(|x| d.leer_copia(&nombre, x)).filter(|v| verdad(Some(v)));
    let mut aparte = ruta.clone().into_os_string();
    aparte.push(format!(".roto-{}", chrono::Local::now().format("%Y-%m-%d-%H%M%S")));
    match copia {
        Some(v) => {
            // si no se puede guardar (disco lleno), todo sigue como estaba
            std::fs::copy(&ruta, aparte).map_err(Error::Disco)?;
            d.guardar(&nombre, &v).map_err(Error::Disco)?;
        }
        None if s.get("cero") == Some(&Value::Bool(true)) => std::fs::rename(&ruta, aparte).map_err(Error::Disco)?,
        None => return Err(Error::Aviso("Esa copia no se puede leer. Prueba con otra.".into())),
    }
    Ok(json_con(200, &json!({"ok": true}), None))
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
    crate::registro::borrar(&e.datos.raiz).map_err(Error::Disco)?;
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
    fn el_csv_que_exporta_brota_vuelve_con_el_mismo_nombre() {
        // el apostrofo contra las formulas se quita; uno del propio nombre, no
        for (escrito, nombre) in [("'=SUMA(1)", "=SUMA(1)"), ("'+Ana", "+Ana"), ("'@ana", "@ana"), ("'Ndrangheta", "'Ndrangheta"), ("'", "'"), ("''=x", "''=x")] {
            let (c, _) = leer_subs_csv(&format!("Channel Id,Channel Url,Channel Title\n{ID1},u,{escrito}\n")).unwrap();
            assert_eq!(c[0]["name"], nombre);
        }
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
}
