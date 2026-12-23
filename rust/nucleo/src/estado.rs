//! El estado de una persona (`datos.json` o `usuarios/<hash>.json`): como `EMPTY`, `load_state`
//! y `user_file` de `server.py`. Los campos que Rust no conoce se conservan tal cual.
use crate::datos::Datos;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

fn sha256_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Los valores de fabrica de `EMPTY`.
pub fn vacio() -> Map<String, Value> {
    let v = json!({"history": [], "liked": [], "blocked": [], "interests": "", "subs": [], "later": [], "hidden": [], "skips": [], "knobs": {}, "wb": {}, "insights": {}, "lists": [], "shown": [], "genes": {}, "rev": 0, "claude": false, "reglas": [], "prueba": null, "cursos": {}, "fed": [], "temas": [], "canalTema": {}, "temasIgnorados": []});
    match v { Value::Object(m) => m, _ => unreachable!() }
}

/// `usuarios/<20 primeros caracteres del sha256 de sub>.json`
pub fn archivo_de_usuario(sub: &str) -> String {
    format!("usuarios/{}.json", &sha256_hex(sub.as_bytes())[..20])
}

/// `{**EMPTY, **lo guardado}`; sin `u`, el estado de la persona local (`datos.json`).
/// `nota_existe`: en `datos.json` sin el campo `claude`, sigue como estaba solo si la nota ya existia.
pub fn cargar(d: &Datos, sub: Option<&str>, nota_existe: bool) -> std::io::Result<Map<String, Value>> {
    let mut s = match sub {
        Some(u) => d.leer(&archivo_de_usuario(u), json!({}))?,
        None => d.leer("datos.json", json!({}))?,
    };
    if sub.is_none() {
        if let Value::Object(m) = &mut s {
            if !m.contains_key("claude") {
                m.insert("claude".into(), Value::Bool(nota_existe));
            }
        }
    }
    if let Some(Value::Array(subs)) = s.get_mut("subs") {
        *subs = crate::utiles::limpiar_subs(subs);
    }
    let mut base = vacio();
    if let Value::Object(m) = s {
        for (k, v) in m {
            base.insert(k, v);
        }
    }
    Ok(base)
}

static CANDADO: Mutex<()> = Mutex::new(());

/// La `rev` de un valor guardado, como `int(x or 0)` de Python.
fn rev_de(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        Some(Value::Bool(b)) => *b as i64,
        _ => 0,
    }
}

/// Como `save_state` de `server.py`: rechaza un estado con `rev` mas vieja que la guardada (otra ventana ya guardo
/// despues) devolviendo `Ok(None)`; si no, sube `rev`, deja la copia del dia y guarda. Devuelve la nueva `rev`.
/// Si lo guardado no se puede leer, devuelve error y NO escribe nada encima.
pub fn guardar_estado(d: &Datos, nombre: &str, s: &mut Map<String, Value>) -> std::io::Result<Option<i64>> {
    let _g = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let previo = d.leer(nombre, json!({}))?;
    escribir(d, nombre, &previo, s)
}

/// Lo de `guardar_estado` de `server.py` con lo que manda la pagina (`s`, ya recortado por `guardar::recortar`):
/// lo que no viene se queda como estaba en disco, y desbloquear un canal quita tambien su id. `despues` (la nota)
/// se llama dentro del mismo candado y solo si se ha guardado.
pub fn guardar_de_pagina(d: &Datos, nombre: &str, mut s: Map<String, Value>, trae_blocked: bool, despues: impl FnOnce(&Map<String, Value>) -> std::io::Result<()>) -> std::io::Result<Option<i64>> {
    let _g = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let previo = d.leer(nombre, json!({}))?;
    if let Value::Object(p) = &previo {
        let mut todo: Map<String, Value> = p.iter().filter(|(k, _)| !s.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect();
        todo.extend(std::mem::take(&mut s));
        s = todo;
        if let (true, Some(Value::Array(antes))) = (trae_blocked && s.get("blockedIds").is_some_and(Value::is_object), p.get("blocked")) {
            let mut quitados = Vec::new();
            for n in antes {
                // `n not in s["blocked"]` de Python: lista, texto u objeto; con lo demas, error
                let sigue = match (s.get("blocked"), n) {
                    (Some(Value::Array(a)), _) => a.contains(n),
                    (Some(Value::String(t)), Value::String(n)) => t.contains(n.as_str()),
                    (Some(Value::Object(o)), Value::String(n)) => o.contains_key(n),
                    _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "«blocked» no es una lista")),
                };
                if !sigue {
                    if let Value::String(n) = n {
                        quitados.push(n.clone());
                    }
                }
            }
            if let Some(Value::Object(ids)) = s.get_mut("blockedIds") {
                ids.retain(|n, _| !quitados.contains(n));
            }
        }
    }
    let rev = escribir(d, nombre, &previo, &mut s)?;
    if rev.is_some() {
        despues(&s)?;
    }
    Ok(rev)
}

/// `save_state`, con el candado ya puesto y lo anterior ya leido.
fn escribir(d: &Datos, nombre: &str, previo: &Value, s: &mut Map<String, Value>) -> std::io::Result<Option<i64>> {
    let rev = if let Value::Object(m) = previo { rev_de(m.get("rev")) } else { 0 };
    if rev_de(s.get("rev")) < rev {
        return Ok(None);
    }
    s.insert("rev".into(), json!(rev + 1));
    d.copia_del_dia(nombre, 7, &crate::datos::hoy())?;
    d.guardar(nombre, &Value::Object(s.clone()))?;
    Ok(Some(rev + 1))
}
