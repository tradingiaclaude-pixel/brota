//! Sugerencias de busqueda y «Quizas quisiste decir» (B2b). Mismas reglas que la 3.8 (`suggest` de server.py y
//! `didYouMean` de index.html). Lo unico que sale del ordenador es el texto que la persona esta buscando, hacia
//! el predictor de YouTube; nada se guarda. La red se inyecta (`Obtener`), asi las pruebas no usan internet.
use crate::web::{quote, Obtener};
use serde_json::Value;

/// Direccion del predictor (el mismo del buscador de youtube.com).
pub fn url(q: &str, hl: &str) -> String {
    format!("https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl={hl}&ie=utf-8&oe=utf-8&q={}", quote(q))
}

/// Lee la respuesta `["texto", ["a", "b", ...]]`: hasta 8 sugerencias; cualquier otra cosa da una lista vacia.
pub fn analizar(bytes: &[u8]) -> Vec<String> {
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else { return vec![] };
    v.get(1)
        .and_then(|l| l.as_array())
        .map(|l| l.iter().filter_map(|s| s.as_str().map(str::to_string)).take(8).collect())
        .unwrap_or_default()
}

/// Pide las sugerencias de `q` (100 caracteres como mucho). Sin conexion o con un fallo: lista vacia.
pub fn pedir(q: &str, hl: &str, obtener: &Obtener) -> Vec<String> {
    let q: String = q.trim().chars().take(100).collect();
    if q.is_empty() {
        return vec![];
    }
    match obtener(&url(&q, hl), "Mozilla/5.0", 64 * 1024, 5) {
        Ok(b) => analizar(&b),
        Err(_) => vec![],
    }
}

/// Como `pedir`, pero con el ajuste «Sugerencias de busqueda»: apagado, no llama a la red ni mira el texto.
pub fn pedir_si(activo: bool, q: &str, hl: &str, obtener: &Obtener) -> Vec<String> {
    if !activo {
        return vec![];
    }
    pedir(q, hl, obtener)
}

/// «Quizas quisiste decir» de una busqueda: pide las sugerencias y corrige. Apagado el ajuste, no sale nada de Brota.
pub fn corregir_si(activo: bool, q: &str, hl: &str, obtener: &Obtener) -> Option<String> {
    if !activo {
        return None;
    }
    quisiste_decir(q, &pedir(q, hl, obtener))
}

/// Minusculas y sin tildes (las letras latinas de uso comun), como `norm` de la 3.8.
pub fn norm(t: &str) -> String {
    t.trim()
        .chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Distancia de Levenshtein (cuantas letras hay que cambiar, quitar o poner).
pub fn lev(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut fila: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut diagonal = fila[0];
        fila[0] = i;
        for j in 1..=b.len() {
            let arriba = fila[j];
            fila[j] = (fila[j] + 1).min(fila[j - 1] + 1).min(diagonal + usize::from(a[i - 1] != b[j - 1]));
            diagonal = arriba;
        }
    }
    fila[b.len()]
}

/// El corrector: de las sugerencias, la primera que (recortada a las mismas palabras) no sea lo escrito y se
/// parezca lo bastante (distancia entre 1 y max(2, largo/4)).
pub fn quisiste_decir(q: &str, sugerencias: &[String]) -> Option<String> {
    let palabras = norm(q).split_whitespace().count();
    let c = sugerencias
        .iter()
        .map(|s| s.split_whitespace().take(palabras).collect::<Vec<_>>().join(" "))
        .find(|c| norm(c) != norm(q))?;
    let d = lev(&norm(&c), &norm(q));
    let tope = 2.max((q.chars().count() as f64 / 4.0).round() as usize);
    (d >= 1 && d <= tope).then_some(c)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn falso(r: Result<Vec<u8>, Option<u16>>) -> Obtener {
        Box::new(move |_, _, _, _| r.clone())
    }

    #[test]
    fn la_direccion_codifica_el_texto() {
        let u = url("gran canaria ñ&x", "ja");
        assert!(u.starts_with("https://suggestqueries.google.com/complete/search?"));
        assert!(u.contains("&hl=ja&"));
        assert!(u.ends_with("q=gran%20canaria%20%C3%B1%26x"));
    }

    #[test]
    fn analiza_la_respuesta_y_aguanta_basura() {
        assert_eq!(analizar(br#"["ca",["casa","carro"]]"#), vec!["casa", "carro"]);
        let nueve: Vec<String> = (0..9).map(|i| format!("\"s{i}\"")).collect();
        let r = format!("[\"x\",[{}]]", nueve.join(","));
        assert_eq!(analizar(r.as_bytes()).len(), 8);
        assert!(analizar(b"no es json").is_empty());
        assert!(analizar(br#"{"a":1}"#).is_empty());
        assert!(analizar(br#"["x",[1,2]]"#).is_empty());
    }

    #[test]
    fn pedir_no_llama_a_la_red_con_texto_vacio_y_aguanta_fallos() {
        let llamado = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let l = llamado.clone();
        let o: Obtener = Box::new(move |_, _, _, _| {
            l.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(b"[\"x\",[\"a\"]]".to_vec())
        });
        assert!(pedir("   ", "es", &o).is_empty());
        assert!(!llamado.load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(pedir("x", "es", &o), vec!["a"]);
        assert!(pedir("x", "es", &falso(Err(None))).is_empty());
        assert!(pedir("x", "es", &falso(Err(Some(500)))).is_empty());
    }

    #[test]
    fn con_el_ajuste_apagado_no_sale_nada_hacia_youtube() {
        let llamadas = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let l = llamadas.clone();
        let o: Obtener = Box::new(move |_, _, _, _| {
            l.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(b"[\"x\",[\"quevedo\"]]".to_vec())
        });
        assert!(pedir_si(false, "quevdo", "es", &o).is_empty());
        assert_eq!(corregir_si(false, "quevdo", "es", &o), None);
        assert_eq!(llamadas.load(std::sync::atomic::Ordering::Relaxed), 0, "con el ajuste apagado no debe haber ni una peticion");
        // encendido, si funcionan
        assert_eq!(pedir_si(true, "quevdo", "es", &o), vec!["quevedo"]);
        assert_eq!(corregir_si(true, "quevdo", "es", &o), Some("quevedo".into()));
        assert_eq!(llamadas.load(std::sync::atomic::Ordering::Relaxed), 2);
    }

    #[test]
    fn pedir_recorta_a_cien_caracteres() {
        let o: Obtener = Box::new(|u, _, _, _| {
            assert!(u.ends_with(&format!("q={}", "a".repeat(100))), "{u}");
            Ok(b"[\"x\",[]]".to_vec())
        });
        pedir(&"a".repeat(150), "es", &o);
    }

    #[test]
    fn levenshtein_y_normalizado() {
        assert_eq!(lev("casa", "casa"), 0);
        assert_eq!(lev("kitten", "sitting"), 3);
        assert_eq!(lev("", "abc"), 3);
        assert_eq!(norm("  Canción ÑANDÚ "), "cancion nandu");
    }

    #[test]
    fn el_corrector_propone_solo_si_se_parece() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // error de tecleo: se propone
        assert_eq!(quisiste_decir("quevdo", &s(&["quevedo", "quevedo canciones"])), Some("quevedo".into()));
        // lo escrito ya es una sugerencia (aunque con otras tildes): nada
        assert_eq!(quisiste_decir("Canción", &s(&["cancion"])), None);
        // muy distinto: nada
        assert_eq!(quisiste_decir("gato", &s(&["automovil"])), None);
        // recorta a las mismas palabras: «mapa gran canaria» no cambia «gran canaria»
        assert_eq!(quisiste_decir("gran canaria", &s(&["gran canaria mapa"])), None);
        assert_eq!(quisiste_decir("gran canari", &s(&["gran canaria mapa"])), Some("gran canaria".into()));
        assert_eq!(quisiste_decir("x", &[]), None);
    }
}
