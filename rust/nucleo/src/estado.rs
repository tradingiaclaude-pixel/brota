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
    let v = json!({"history": [], "liked": [], "blocked": [], "interests": "", "subs": [], "later": [], "hidden": [], "skips": [], "knobs": {}, "wb": {}, "insights": {}, "lists": [], "shown": [], "genes": {}, "rev": 0, "claude": false, "reglas": [], "prueba": null, "cursos": {}, "fed": []});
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
    let rev = if let Value::Object(m) = &previo { rev_de(m.get("rev")) } else { 0 };
    if rev_de(s.get("rev")) < rev {
        return Ok(None);
    }
    s.insert("rev".into(), json!(rev + 1));
    d.copia_del_dia(nombre, 7, &crate::datos::hoy())?;
    d.guardar(nombre, &Value::Object(s.clone()))?;
    Ok(Some(rev + 1))
}
