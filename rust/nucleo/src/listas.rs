//! Listas propias y canales bloqueados (B5). Mismo formato de `datos.json` que la 3.8:
//! `lists: [{id, name, items: [video]}]` y `blocked: ["nombre del canal"]` (el nombre, no el id).
use serde_json::{json, Value};

/// Tope del nombre de una lista (como la 3.8).
pub const NOMBRE_MAX: usize = 60;

fn id_de(v: &Value) -> &str {
    v.get("id").and_then(|x| x.as_str()).unwrap_or("")
}

/// Nombre limpio: sin espacios sobrantes y de 60 caracteres como mucho. `None` si queda vacio.
pub fn limpiar_nombre(nombre: &str) -> Option<String> {
    let n: String = nombre.trim().chars().take(NOMBRE_MAX).collect();
    let n = n.trim().to_string();
    if n.is_empty() {
        None
    } else {
        Some(n)
    }
}

/// Id de lista corto (base 36) a partir de una semilla; no repite ninguno de los que ya hay.
pub fn id_nuevo(listas: &[Value], semilla: u128) -> String {
    let mut s = semilla;
    loop {
        let mut n = s;
        let mut t = String::new();
        for _ in 0..7 {
            t.push(std::char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
            n /= 36;
        }
        if !listas.iter().any(|l| id_de(l) == t) {
            return t;
        }
        s = s.wrapping_add(1);
    }
}

/// Crea una lista (con un video si viene de la ficha). Devuelve el nombre guardado, o `None` si el nombre esta vacio.
pub fn crear(listas: &mut Vec<Value>, nombre: &str, primer_video: Option<Value>, semilla: u128) -> Option<String> {
    let nombre = limpiar_nombre(nombre)?;
    let id = id_nuevo(listas, semilla);
    let items: Vec<Value> = primer_video.into_iter().filter(|v| !id_de(v).is_empty()).collect();
    listas.push(json!({"id": id, "name": nombre, "items": items}));
    Some(nombre)
}

/// Pone o quita un video de una lista. `Some(true)` = guardado, `Some(false)` = quitado, `None` = la lista no existe.
pub fn alternar_video(listas: &mut [Value], lista_id: &str, video: &Value) -> Option<bool> {
    let vid = id_de(video).to_string();
    if vid.is_empty() {
        return None;
    }
    let l = listas.iter_mut().find(|l| id_de(l) == lista_id)?;
    let obj = l.as_object_mut()?;
    let items = obj.entry("items").or_insert_with(|| Value::Array(vec![]));
    let arr = items.as_array_mut()?;
    if let Some(i) = arr.iter().position(|x| id_de(x) == vid) {
        arr.remove(i);
        Some(false)
    } else {
        arr.push(video.clone());
        Some(true)
    }
}

/// Borra una lista. `true` si existia.
pub fn borrar(listas: &mut Vec<Value>, lista_id: &str) -> bool {
    let antes = listas.len();
    listas.retain(|l| id_de(l) != lista_id);
    listas.len() != antes
}

/// Los videos de una lista (vacio si no existe).
pub fn videos(listas: &[Value], lista_id: &str) -> Vec<Value> {
    listas.iter().find(|l| id_de(l) == lista_id).and_then(|l| l.get("items")).and_then(|i| i.as_array()).cloned().unwrap_or_default()
}

/// Nombre de una lista.
pub fn nombre(listas: &[Value], lista_id: &str) -> Option<String> {
    listas.iter().find(|l| id_de(l) == lista_id).and_then(|l| l.get("name")).and_then(|n| n.as_str()).map(String::from)
}

/// En cuantas listas esta un video.
pub fn en_alguna(listas: &[Value], video_id: &str) -> bool {
    listas.iter().any(|l| l.get("items").and_then(|i| i.as_array()).map(|a| a.iter().any(|x| id_de(x) == video_id)).unwrap_or(false))
}

/// Bloquea un canal por su nombre. No guarda un nombre vacio ni lo repite (la 3.8 si repetia). `true` si se anadio.
pub fn bloquear(bloqueados: &mut Vec<Value>, canal: &str) -> bool {
    let c = canal.trim();
    if c.is_empty() || bloqueados.iter().any(|b| b.as_str() == Some(c)) {
        return false;
    }
    bloqueados.push(Value::String(c.to_string()));
    true
}

/// Desbloquea el canal que esta en esa posicion. `true` si existia.
pub fn desbloquear(bloqueados: &mut Vec<Value>, i: usize) -> bool {
    if i < bloqueados.len() {
        bloqueados.remove(i);
        true
    } else {
        false
    }
}

/// `true` si el video se puede mostrar (su canal no esta bloqueado).
pub fn visible(bloqueados: &[Value], video: &Value) -> bool {
    match video.get("channel").and_then(|c| c.as_str()) {
        Some(c) if !c.is_empty() => !bloqueados.iter().any(|b| b.as_str() == Some(c)),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(id: &str, canal: &str) -> Value {
        json!({"id": id, "title": "t", "channel": canal})
    }

    #[test]
    fn el_nombre_se_corta_a_60_y_el_vacio_no_crea() {
        let mut l = vec![];
        assert!(crear(&mut l, "   ", None, 1).is_none());
        let largo = "ñ".repeat(80);
        let n = crear(&mut l, &format!("  {largo} "), None, 1).unwrap();
        assert_eq!(n.chars().count(), 60);
        assert_eq!(l.len(), 1);
    }

    #[test]
    fn crear_desde_un_video_nace_con_el_video_y_los_ids_no_se_repiten() {
        let mut l = vec![];
        crear(&mut l, "Música", Some(v("AAAAAAAAAAA", "C")), 42).unwrap();
        crear(&mut l, "Otra", None, 42).unwrap(); // misma semilla: el id cambia solo
        assert_eq!(l[0]["items"].as_array().unwrap().len(), 1);
        assert_eq!(l[1]["items"].as_array().unwrap().len(), 0);
        assert_ne!(id_de(&l[0]), id_de(&l[1]));
        assert_eq!(id_de(&l[0]).len(), 7);
    }

    #[test]
    fn guardar_y_quitar_un_video_de_una_lista() {
        let mut l = vec![];
        crear(&mut l, "A", None, 7).unwrap();
        let lid = id_de(&l[0]).to_string();
        let x = v("XXXXXXXXXXX", "C");
        assert_eq!(alternar_video(&mut l, &lid, &x), Some(true));
        assert!(en_alguna(&l, "XXXXXXXXXXX"));
        assert_eq!(videos(&l, &lid).len(), 1);
        assert_eq!(alternar_video(&mut l, &lid, &x), Some(false));
        assert!(!en_alguna(&l, "XXXXXXXXXXX"));
        assert_eq!(alternar_video(&mut l, "no-existe", &x), None);
        assert_eq!(alternar_video(&mut l, &lid, &json!({"title": "sin id"})), None);
    }

    #[test]
    fn borrar_una_lista_y_borrar_otra_vez() {
        let mut l = vec![];
        crear(&mut l, "A", None, 7).unwrap();
        let lid = id_de(&l[0]).to_string();
        assert!(borrar(&mut l, &lid));
        assert!(!borrar(&mut l, &lid));
        assert!(l.is_empty());
        assert_eq!(nombre(&l, &lid), None);
    }

    #[test]
    fn bloquear_sin_repetir_ni_vacios_y_desbloquear_por_posicion() {
        let mut b = vec![];
        assert!(bloquear(&mut b, " Canal X "));
        assert!(!bloquear(&mut b, "Canal X"));
        assert!(!bloquear(&mut b, "  "));
        assert!(bloquear(&mut b, "Canal Y"));
        assert_eq!(b.len(), 2);
        assert!(!visible(&b, &v("1", "Canal X")));
        assert!(visible(&b, &v("2", "Canal Z")));
        assert!(visible(&b, &json!({"id": "3"}))); // sin canal: se muestra
        assert!(desbloquear(&mut b, 0));
        assert!(visible(&b, &v("1", "Canal X")));
        assert!(!desbloquear(&mut b, 5));
    }
}
