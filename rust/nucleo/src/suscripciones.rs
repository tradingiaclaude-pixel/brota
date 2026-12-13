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

/// Mezcla las ultimas novedades de cada canal por turnos (un video de cada canal, luego otro de cada uno...), sin repetir ids
/// y sin pasar de `tope`. Asi un canal que sube mucho no tapa a los demas.
pub fn mezclar(listas: &[Vec<Value>], tope: usize) -> Vec<Value> {
    let mut vistos: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut fuera: Vec<Value> = Vec::new();
    let max = listas.iter().map(Vec::len).max().unwrap_or(0);
    'turnos: for i in 0..max {
        for l in listas {
            let Some(v) = l.get(i) else { continue };
            let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
            if id.is_empty() || !vistos.insert(id.to_string()) {
                continue;
            }
            fuera.push(v.clone());
            if fuera.len() >= tope {
                break 'turnos;
            }
        }
    }
    fuera
}

/// Suma a las suscripciones los canales de un `subscriptions.csv`. Devuelve (lista nueva, importados, que ya estaban, que se quedan fuera por pasar de 3.000).
/// `Err` si el texto no tiene ningun canal valido o es demasiado grande.
pub fn importar(actuales: &[Value], texto: &str) -> Result<(Vec<Value>, usize, usize, usize), String> {
    let (nuevos, _malas) = crate::utiles::leer_subs_csv(texto).map_err(|_| "csv".to_string())?;
    let (subs, importados, ya, fuera) = crate::utiles::unir_subs(actuales, &nuevos);
    Ok((subs, importados, ya, fuera))
}

/// `true` si es un id de canal de YouTube (`UC` y 22 caracteres): el unico que se pone en una direccion de yt-dlp.
pub fn id_valido(id: &str) -> bool {
    crate::web::es_id_canal(id)
}

/// Anade (`true`) o quita (`false`) un canal de la lista; devuelve si ahora esta suscrito. Sin `id` valido no cambia nada.
pub fn alternar(subs: &mut Vec<Value>, id: &str, nombre: &str) -> bool {
    if !id_valido(id) {
        return false;
    }
    let antes = subs.len();
    subs.retain(|c| c.get("id").and_then(|i| i.as_str()) != Some(id));
    if subs.len() < antes {
        return false;
    }
    let n: String = nombre.chars().filter(|c| !c.is_control()).take(100).collect();
    let n = n.trim();
    subs.push(serde_json::json!({"id": id, "name": if n.is_empty() { id } else { n }}));
    true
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

    #[test]
    fn mezclar_por_turnos_sin_repetir() {
        let v = |i: &str| json!({"id": i});
        let a = vec![v("a1"), v("a2"), v("a3")];
        let b = vec![v("b1"), v("a1"), v("b3")];
        let m = mezclar(&[a, b], 10);
        let ids: Vec<&str> = m.iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a1", "b1", "a2", "a3", "b3"]);
        assert_eq!(mezclar(&[vec![v("x"), v("y")], vec![v("z")]], 2).len(), 2);
        assert!(mezclar(&[], 5).is_empty());
    }

    #[test]
    fn importar_suma_y_cuenta_los_que_ya_estaban() {
        let a = "UCaaaaaaaaaaaaaaaaaaaaaa";
        let b = "UCbbbbbbbbbbbbbbbbbbbbbb";
        let csv = format!("Channel Id,Channel Url,Channel Title\r\n{a},http://x,Uno\r\n{b},http://x,Dos\r\n");
        let (subs, imp, ya, fuera) = importar(&[json!({"id": a, "name": "Uno"})], &csv).unwrap();
        assert_eq!((subs.len(), imp, ya, fuera), (2, 1, 1, 0));
        assert!(importar(&[], "esto no es un csv").is_err());
        assert!(importar(&[], "").is_err());
    }

    #[test]
    fn suscribirse_y_dejarlo() {
        let a = "UCaaaaaaaaaaaaaaaaaaaaaa";
        let mut subs = vec![];
        assert!(alternar(&mut subs, a, "  Canal\n A "));
        assert_eq!(subs[0]["name"], "Canal A");
        assert!(!alternar(&mut subs, a, "Canal A"));
        assert!(subs.is_empty());
        assert!(!alternar(&mut subs, "no es un id", "x") && subs.is_empty());
        assert!(!alternar(&mut subs, "UCaaaaaaaaaaaaaaaaaaaaa/../", "x"));
    }

    #[test]
    fn lo_que_pasa_de_3000_se_cuenta_como_fuera() {
        let llenas: Vec<Value> = (0..3000).map(|i| json!({"id": format!("x{i}")})).collect();
        let csv = "Channel Id,Channel Url,Channel Title\r\nUCaaaaaaaaaaaaaaaaaaaaaa,u,A\r\n";
        let (subs, imp, ya, fuera) = importar(&llenas, csv).unwrap();
        assert_eq!((subs.len(), imp, ya, fuera), (3000, 0, 0, 1));
    }
}
