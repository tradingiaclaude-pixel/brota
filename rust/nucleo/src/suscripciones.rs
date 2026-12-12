//! Suscripciones en un CSV: el mismo de «Google Takeout» (`subscriptions.csv`) que leen NewPipe, FreeTube y la
//! propia Brota (`leer_subs_csv` de `server.py`). Columnas: ID del canal, URL del canal, titulo del canal (cabecera en ingles, con estas mayusculas).
use serde_json::Value;

const CABECERA: &str = "Channel Id,Channel Url,Channel Title";

/// Una celda de CSV: entre comillas si lleva coma, comilla o salto de linea (las comillas se duplican).
fn celda(t: &str) -> String {
    if t.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", t.replace('"', "\"\""))
    } else {
        t.to_string()
    }
}

/// Los canales de `datos.json` (`subs`: `[{id, name}]`) como texto CSV, con la cabecera de Takeout y fin de linea `\r\n`
/// (como el modulo `csv` de Python). Se saltan los que no tienen `id`; sin nombre, se pone el `id`.
pub fn exportar_csv(subs: &[Value]) -> String {
    let mut s = String::from(CABECERA);
    s.push_str("\r\n");
    for c in subs {
        let Some(id) = c.get("id").and_then(|i| i.as_str()).map(str::trim).filter(|i| !i.is_empty()) else { continue };
        let nombre: String = c.get("name").and_then(|n| n.as_str()).unwrap_or("").chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
        let nombre = nombre.trim();
        s.push_str(&format!("{},{},{}\r\n", celda(id), celda(&format!("http://www.youtube.com/channel/{id}")), celda(if nombre.is_empty() { id } else { nombre })));
    }
    s
}

/// Cuantos canales llevaria el CSV.
pub fn contar(subs: &[Value]) -> usize {
    subs.iter().filter(|c| c.get("id").and_then(|i| i.as_str()).is_some_and(|i| !i.trim().is_empty())).count()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn formato_de_takeout() {
        let subs = vec![json!({"id": "UCaaaaaaaaaaaaaaaaaaaaaa", "name": "Canal A"}), json!({"id": "UCbbbbbbbbbbbbbbbbbbbbbb", "name": "Uno, \"dos\" ñ 日本"})];
        let t = exportar_csv(&subs);
        assert_eq!(
            t,
            "Channel Id,Channel Url,Channel Title\r\nUCaaaaaaaaaaaaaaaaaaaaaa,http://www.youtube.com/channel/UCaaaaaaaaaaaaaaaaaaaaaa,Canal A\r\nUCbbbbbbbbbbbbbbbbbbbbbb,http://www.youtube.com/channel/UCbbbbbbbbbbbbbbbbbbbbbb,\"Uno, \"\"dos\"\" ñ 日本\"\r\n"
        );
    }

    #[test]
    fn sin_nombre_o_sin_id() {
        let subs = vec![json!({"id": "UCcccccccccccccccccccccc"}), json!({"name": "sin id"}), json!({"id": "  "}), json!({"id": "UCdddddddddddddddddddddd", "name": "a\nb"})];
        let t = exportar_csv(&subs);
        assert_eq!(contar(&subs), 2);
        assert_eq!(t.lines().count(), 3);
        assert!(t.contains("UCcccccccccccccccccccccc,http://www.youtube.com/channel/UCcccccccccccccccccccccc,UCcccccccccccccccccccccc\r\n"));
        assert!(t.contains(",a b\r\n"));
    }

    #[test]
    fn vacio_solo_cabecera() {
        assert_eq!(exportar_csv(&[]), "Channel Id,Channel Url,Channel Title\r\n");
    }
}
