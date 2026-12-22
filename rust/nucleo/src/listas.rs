//! Listas propias y canales bloqueados (B5). Mismo formato de `datos.json` que la 3.8:
//! `lists: [{id, name, items: [video]}]` y `blocked: ["nombre del canal"]`. Mejora sobre la 3.8: `blockedIds: {"nombre": "UC..."}`
//! guarda ademas el id del canal, asi el bloqueo sigue valiendo si el canal cambia de nombre y no se duplica.
use serde_json::{json, Map, Value};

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

/// Bloquea un canal por su nombre y, si se conoce, tambien por su id. No guarda un nombre vacio ni repite el canal
/// (ni por nombre ni por id). `true` si se anadio.
pub fn bloquear(bloqueados: &mut Vec<Value>, ids: &mut Map<String, Value>, canal: &str, canal_id: &str) -> bool {
    let c = canal.trim();
    let cid = canal_id.trim();
    if c.is_empty() {
        return false;
    }
    let ya_nombre = bloqueados.iter().any(|b| b.as_str() == Some(c));
    let ya_id = !cid.is_empty() && ids.values().any(|v| v.as_str() == Some(cid));
    if ya_nombre || ya_id {
        // el mismo canal con otro nombre o sin id guardado: se completa el id, pero no se duplica
        if ya_nombre && !cid.is_empty() && !ids.contains_key(c) && !ya_id {
            ids.insert(c.to_string(), Value::String(cid.to_string()));
        }
        return false;
    }
    bloqueados.push(Value::String(c.to_string()));
    if !cid.is_empty() {
        ids.insert(c.to_string(), Value::String(cid.to_string()));
    }
    true
}

/// Desbloquea el canal que esta en esa posicion (y su id). `true` si existia.
pub fn desbloquear(bloqueados: &mut Vec<Value>, ids: &mut Map<String, Value>, i: usize) -> bool {
    if i < bloqueados.len() {
        if let Some(n) = bloqueados.remove(i).as_str() {
            ids.remove(n);
        }
        true
    } else {
        false
    }
}

/// `true` si el video se puede mostrar: ni su nombre de canal ni su id de canal estan bloqueados.
pub fn visible(bloqueados: &[Value], ids: &Map<String, Value>, video: &Value) -> bool {
    if let Some(c) = video.get("channel").and_then(|c| c.as_str()).filter(|c| !c.is_empty()) {
        if bloqueados.iter().any(|b| b.as_str() == Some(c)) {
            return false;
        }
    }
    if let Some(cid) = video.get("channel_id").and_then(|c| c.as_str()).filter(|c| !c.is_empty()) {
        if ids.values().any(|v| v.as_str() == Some(cid)) {
            return false;
        }
    }
    true
}

/// Un Short: dura menos de 62 s (como la 3.8). Sin duracion conocida no cuenta como Short.
pub fn es_short(video: &Value) -> bool {
    video.get("duration").and_then(|d| d.as_f64()).map(|s| s < 62.0).unwrap_or(false)
}

/// El ajuste «Ocultar Shorts en las listas» guardado en el estado. Sin valor guardado (o si no es verdadero/falso) esta
/// activado, igual que la web: un solo valor y un solo defecto para la web y la app.
pub fn ocultar_shorts(estado: &Map<String, Value>) -> bool {
    estado.get("noShorts").and_then(|v| v.as_bool()).unwrap_or(true)
}

/// Quita los Shorts de una lista de videos (el ajuste «Ocultar Shorts en las listas»).
pub fn sin_shorts(videos: Vec<Value>) -> Vec<Value> {
    videos.into_iter().filter(|v| !es_short(v)).collect()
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
        let mut ids = Map::new();
        assert!(bloquear(&mut b, &mut ids, " Canal X ", ""));
        assert!(!bloquear(&mut b, &mut ids, "Canal X", ""));
        assert!(!bloquear(&mut b, &mut ids, "  ", "UCxxxxxxxxxxxxxxxxxxxxxx"));
        assert!(bloquear(&mut b, &mut ids, "Canal Y", "UCyyyyyyyyyyyyyyyyyyyyyy"));
        assert_eq!(b.len(), 2);
        assert!(!visible(&b, &ids, &v("1", "Canal X")));
        assert!(visible(&b, &ids, &v("2", "Canal Z")));
        assert!(visible(&b, &ids, &json!({"id": "3"}))); // sin canal: se muestra
        assert!(desbloquear(&mut b, &mut ids, 0));
        assert!(visible(&b, &ids, &v("1", "Canal X")));
        assert!(!desbloquear(&mut b, &mut ids, 5));
    }

    #[test]
    fn el_id_bloquea_aunque_el_canal_cambie_de_nombre_y_no_duplica() {
        let mut b = vec![];
        let mut ids = Map::new();
        assert!(bloquear(&mut b, &mut ids, "Nombre viejo", "UCyyyyyyyyyyyyyyyyyyyyyy"));
        // el mismo canal con otro nombre: no se duplica
        assert!(!bloquear(&mut b, &mut ids, "Nombre nuevo", "UCyyyyyyyyyyyyyyyyyyyyyy"));
        assert_eq!(b.len(), 1);
        let renombrado = json!({"id": "9", "channel": "Nombre nuevo", "channel_id": "UCyyyyyyyyyyyyyyyyyyyyyy"});
        assert!(!visible(&b, &ids, &renombrado));
        // un bloqueo antiguo (solo nombre) se completa con el id al volver a bloquear
        let mut b2 = vec![json!("Canal Z")];
        let mut ids2 = Map::new();
        assert!(!bloquear(&mut b2, &mut ids2, "Canal Z", "UCzzzzzzzzzzzzzzzzzzzzzz"));
        assert_eq!(ids2.len(), 1);
        // desbloquear quita tambien el id
        assert!(desbloquear(&mut b2, &mut ids2, 0));
        assert!(ids2.is_empty());
    }

    #[test]
    fn ocultar_shorts_esta_activado_por_defecto_como_la_web() {
        let mut e = Map::new();
        assert!(ocultar_shorts(&e));
        e.insert("noShorts".into(), json!(false));
        assert!(!ocultar_shorts(&e));
        e.insert("noShorts".into(), json!(true));
        assert!(ocultar_shorts(&e));
        e.insert("noShorts".into(), json!(["UC3"])); // un valor que no es verdadero/falso cuenta como sin valor
        assert!(ocultar_shorts(&e));
    }

    #[test]
    fn ocultar_shorts_quita_solo_los_de_menos_de_62_s() {
        let lista = vec![json!({"id": "a", "duration": 30}), json!({"id": "b", "duration": 61.9}), json!({"id": "c", "duration": 62}), json!({"id": "d"})];
        let r = sin_shorts(lista);
        let ids: Vec<&str> = r.iter().map(|x| id_de(x)).collect();
        assert_eq!(ids, ["c", "d"]);
    }
}
