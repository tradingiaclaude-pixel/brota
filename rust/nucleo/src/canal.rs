//! La pagina de un canal (B3b): su ficha, las pestanas, el aviso de «ya no esta en YouTube» y el globo de videos nuevos.
//! Todo lo que se puede probar sin red esta aqui; la red (yt-dlp y la pregunta a YouTube) la pone `brota`.

use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// Las tres pestanas de un canal. Cualquier otra no se pide.
pub fn pestana(n: i32) -> Option<&'static str> {
    match n {
        0 => Some("videos"),
        1 => Some("shorts"),
        2 => Some("streams"),
        _ => None,
    }
}

/// Numero corto de suscriptores: 999, 1,2 K, 12 K, 1,5 M. Se corta (no se redondea hacia arriba) para no inflar la cifra.
/// `coma`: separador decimal con coma (espanol, frances, aleman) o con punto.
pub fn compacto(n: u64, coma: bool) -> String {
    let (valor, sufijo) = match n {
        0..=999 => return n.to_string(),
        1_000..=999_999 => (n as f64 / 1_000.0, "K"),
        1_000_000..=999_999_999 => (n as f64 / 1_000_000.0, "M"),
        _ => (n as f64 / 1_000_000_000.0, "B"),
    };
    let decimas = (valor * 10.0).floor() as u64; // 1,25 -> 12
    let t = if decimas < 100 && decimas % 10 != 0 { format!("{}.{}", decimas / 10, decimas % 10) } else { (decimas / 10).to_string() };
    let t = if coma { t.replace('.', ",") } else { t };
    format!("{t}{sufijo}")
}

/// Lo que muestra la ficha de un canal, sacado de lo que devuelve yt-dlp.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ficha {
    pub nombre: String,
    pub handle: String,
    pub seguidores: Option<u64>,
    pub descripcion: String,
}

pub fn ficha(d: &Value) -> Ficha {
    let t = |k: &str| d.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let seguidores = d.get("channel_follower_count").and_then(|x| x.as_u64().or_else(|| x.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)));
    Ficha { nombre: t("channel"), handle: t("uploader_id"), seguidores, descripcion: t("description") }
}

/// «@handle · 1,2 M suscriptores». Sin una de las dos partes no queda ningun hueco ni el punto del medio.
pub fn linea_datos(handle: &str, suscriptores: Option<String>) -> String {
    let h = handle.trim();
    let h = if h.starts_with('@') { h.to_string() } else if h.is_empty() { String::new() } else { format!("@{h}") };
    match (h.is_empty(), suscriptores) {
        (false, Some(s)) => format!("{h} · {s}"),
        (false, None) => h,
        (true, Some(s)) => s,
        (true, None) => String::new(),
    }
}

/// La descripcion en dos lineas como mucho (cada una con un tope de caracteres), con «…» si se corta.
pub fn resumen(desc: &str) -> String {
    const POR_LINEA: usize = 110;
    let lineas: Vec<&str> = desc.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut fuera: Vec<String> = Vec::new();
    for l in lineas.iter().take(2) {
        if l.chars().count() > POR_LINEA {
            fuera.push(format!("{}…", l.chars().take(POR_LINEA).collect::<String>().trim_end()));
        } else {
            fuera.push((*l).to_string());
        }
    }
    if lineas.len() > 2 {
        if let Some(u) = fuera.last_mut() {
            if !u.ends_with('…') {
                u.push('…');
            }
        }
    }
    fuera.join("\n")
}

/// Lo que YouTube dice de un canal cuando se le pregunta por su pagina.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Existe {
    Si,
    No,
    /// sin conexion o cualquier otro fallo: no se sabe
    Desconocido,
}

/// Pregunta a YouTube por la pagina del canal (8 s). Solo un 404 de YouTube cuenta como «ya no existe».
pub fn youtube_responde(cid: &str) -> Existe {
    if !crate::web::es_id_canal(cid) {
        return Existe::Desconocido;
    }
    match ureq::get(&format!("https://www.youtube.com/channel/{cid}")).set("User-Agent", "Mozilla/5.0").timeout(std::time::Duration::from_secs(8)).call() {
        Ok(_) => Existe::Si,
        Err(ureq::Error::Status(404, _)) => Existe::No,
        Err(ureq::Error::Status(_, _)) => Existe::Si, // YouTube contesta con otra cosa (consentimiento, 429...): el canal no se da por perdido
        Err(_) => Existe::Desconocido,
    }
}

/// Que se ve al abrir un canal.
#[derive(Debug, PartialEq)]
pub enum Veredicto {
    /// la ficha y los videos (o «Nada por aqui todavia.» si no hay)
    Mostrar,
    /// «Este canal ya no esta en YouTube.» y «Quitar»; lo ve cualquiera que abra la pagina, este suscrito o no
    NoExiste,
    /// «No he podido cargar el canal. Prueba otra vez en un momento.»
    Fallo,
}

/// `cargo`: yt-dlp contesto. `hay_algo`: llegaron nombre o videos. Solo si no llega nada se pregunta a YouTube
/// (`youtube` se llama como mucho una vez).
pub fn veredicto(es_pestana_videos: bool, cargo: bool, hay_algo: bool, youtube: impl FnOnce() -> Existe) -> Veredicto {
    if cargo && hay_algo {
        return Veredicto::Mostrar;
    }
    match youtube() {
        Existe::No => Veredicto::NoExiste,
        // el canal existe: si yt-dlp contesto, el canal esta vacio; si fallo en la pestana principal, es un fallo;
        // en Shorts o Directos, un error de yt-dlp suele querer decir que el canal no tiene de eso
        Existe::Si if cargo || !es_pestana_videos => Veredicto::Mostrar,
        _ => Veredicto::Fallo,
    }
}

/// Los videos de un canal que no estaban en lo ya visto. La primera vez que se mira un canal nada cuenta como nuevo
/// (se apunta lo que hay). `vistos`: canal -> ids ya vistos.
pub fn novedades_de(vistos: &mut Map<String, Value>, cid: &str, ids: &[String]) -> Vec<String> {
    if ids.is_empty() {
        return vec![];
    }
    match vistos.get(cid).and_then(|v| v.as_array()) {
        None => {
            vistos.insert(cid.to_string(), json!(ids));
            vec![]
        }
        Some(antes) => ids.iter().filter(|i| !antes.iter().any(|a| a.as_str() == Some(i.as_str()))).cloned().collect(),
    }
}

/// Al abrir Suscripciones, lo nuevo pasa a visto (se guardan hasta 40 ids por canal).
pub fn marcar_vistos(vistos: &mut Map<String, Value>, nuevos: &HashMap<String, Vec<String>>) {
    for (cid, ids) in nuevos {
        let mut todos: Vec<String> = ids.clone();
        for a in vistos.get(cid).and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str()) {
            if !todos.iter().any(|t| t == a) {
                todos.push(a.to_string());
            }
        }
        todos.truncate(40);
        vistos.insert(cid.clone(), json!(todos));
    }
}

/// El texto del globo junto a «Suscripciones»: vacio si no hay nada nuevo, «9+» si pasa de 9.
pub fn insignia(n: usize) -> String {
    match n {
        0 => String::new(),
        1..=9 => n.to_string(),
        _ => "9+".into(),
    }
}

pub fn contar(nuevos: &HashMap<String, Vec<String>>) -> usize {
    nuevos.values().map(Vec::len).sum()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_hay_tres_pestanas() {
        assert_eq!(pestana(0), Some("videos"));
        assert_eq!(pestana(1), Some("shorts"));
        assert_eq!(pestana(2), Some("streams"));
        assert_eq!(pestana(3), None);
        assert_eq!(pestana(-1), None);
    }

    #[test]
    fn el_numero_corto_no_infla_la_cifra() {
        assert_eq!(compacto(0, false), "0");
        assert_eq!(compacto(999, false), "999");
        assert_eq!(compacto(1000, false), "1K");
        assert_eq!(compacto(1234, false), "1.2K");
        assert_eq!(compacto(1234, true), "1,2K");
        assert_eq!(compacto(1999, false), "1.9K");
        assert_eq!(compacto(12_345, false), "12K");
        assert_eq!(compacto(999_999, false), "999K");
        assert_eq!(compacto(1_500_000, true), "1,5M");
        assert_eq!(compacto(3_000_000_000, false), "3B");
    }

    #[test]
    fn la_ficha_sale_de_lo_que_da_yt_dlp() {
        let f = ficha(&json!({"channel": " Canal X ", "uploader_id": "@canalx", "channel_follower_count": 1234, "description": "hola"}));
        assert_eq!(f, Ficha { nombre: "Canal X".into(), handle: "@canalx".into(), seguidores: Some(1234), descripcion: "hola".into() });
        assert_eq!(ficha(&json!({})), Ficha::default());
        assert_eq!(ficha(&json!({"channel_follower_count": null})).seguidores, None);
    }

    #[test]
    fn la_linea_de_datos_no_deja_huecos() {
        assert_eq!(linea_datos("@a", Some("1K suscriptores".into())), "@a · 1K suscriptores");
        assert_eq!(linea_datos("a", None), "@a");
        assert_eq!(linea_datos("", Some("5 suscriptores".into())), "5 suscriptores");
        assert_eq!(linea_datos("  ", None), "");
    }

    #[test]
    fn la_descripcion_se_queda_en_dos_lineas() {
        assert_eq!(resumen("uno\n\ndos"), "uno\ndos");
        assert_eq!(resumen("uno\ndos\ntres"), "uno\ndos…");
        let larga = "x".repeat(300);
        let r = resumen(&larga);
        assert!(r.ends_with('…') && r.chars().count() == 111);
        assert_eq!(resumen(""), "");
    }

    #[test]
    fn el_404_lo_ve_cualquiera_y_solo_si_youtube_lo_confirma() {
        // no llega nada y YouTube dice 404: ya no esta (sin mirar si se esta suscrito)
        assert_eq!(veredicto(true, false, false, || Existe::No), Veredicto::NoExiste);
        assert_eq!(veredicto(true, true, false, || Existe::No), Veredicto::NoExiste);
        // sin conexion no se dice que el canal ya no esta: es un fallo
        assert_eq!(veredicto(true, false, false, || Existe::Desconocido), Veredicto::Fallo);
        // el canal existe y yt-dlp fallo en la pestana principal: fallo; en Shorts/Directos: lista vacia
        assert_eq!(veredicto(true, false, false, || Existe::Si), Veredicto::Fallo);
        assert_eq!(veredicto(false, false, false, || Existe::Si), Veredicto::Mostrar);
        // el canal existe y esta vacio
        assert_eq!(veredicto(true, true, false, || Existe::Si), Veredicto::Mostrar);
    }

    #[test]
    fn con_datos_no_se_pregunta_a_youtube() {
        let v = veredicto(true, true, true, || panic!("no debia preguntar"));
        assert_eq!(v, Veredicto::Mostrar);
    }

    #[test]
    fn la_primera_vez_nada_es_nuevo_y_despues_solo_lo_que_llega() {
        let mut vistos = Map::new();
        let ids: Vec<String> = vec!["a".into(), "b".into()];
        assert!(novedades_de(&mut vistos, "UC1", &ids).is_empty());
        assert_eq!(vistos["UC1"], json!(["a", "b"]));
        let ids2: Vec<String> = vec!["c".into(), "a".into()];
        assert_eq!(novedades_de(&mut vistos, "UC1", &ids2), vec!["c".to_string()]);
        assert!(novedades_de(&mut vistos, "UC2", &[]).is_empty());
        assert!(!vistos.contains_key("UC2")); // un canal sin videos no se apunta
    }

    #[test]
    fn abrir_suscripciones_marca_lo_nuevo_como_visto_con_tope_de_40() {
        let mut vistos = Map::new();
        vistos.insert("UC1".into(), json!(["a"]));
        let mut nuevos = HashMap::new();
        nuevos.insert("UC1".to_string(), vec!["c".to_string()]);
        marcar_vistos(&mut vistos, &nuevos);
        assert_eq!(vistos["UC1"], json!(["c", "a"]));
        let mut muchos = HashMap::new();
        muchos.insert("UC1".to_string(), (0..60).map(|i| format!("v{i}")).collect::<Vec<_>>());
        marcar_vistos(&mut vistos, &muchos);
        assert_eq!(vistos["UC1"].as_array().unwrap().len(), 40);
    }

    #[test]
    fn el_globo_dice_9_mas_y_se_esconde_en_cero() {
        assert_eq!(insignia(0), "");
        assert_eq!(insignia(1), "1");
        assert_eq!(insignia(9), "9");
        assert_eq!(insignia(10), "9+");
        let mut m = HashMap::new();
        m.insert("a".to_string(), vec!["x".to_string(), "y".to_string()]);
        m.insert("b".to_string(), vec!["z".to_string()]);
        assert_eq!(contar(&m), 3);
    }
}
