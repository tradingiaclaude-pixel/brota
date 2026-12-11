//! El estado de una persona (`datos.json` o `usuarios/<hash>.json`): como `EMPTY`, `load_state`
//! y `user_file` de `server.py`. Los campos que Rust no conoce se conservan tal cual.
use crate::datos::Datos;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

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
pub fn cargar(d: &Datos, sub: Option<&str>, nota_existe: bool) -> Map<String, Value> {
    let mut s = match sub {
        Some(u) => d.leer(&archivo_de_usuario(u), json!({})),
        None => d.leer("datos.json", json!({})),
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
    base
}
