//! Nucleo comun de la Brota nativa (F0): lo que no depende de la interfaz.

pub const VERSION: &str = "3.7.3";

pub struct Video {
    pub titulo: &'static str,
    pub canal: &'static str,
    pub meta: &'static str,
}

/// Datos de ejemplo (no son datos de nadie).
pub const VIDEOS: [Video; 6] = [
    Video { titulo: "Paisajes de Gran Canaria", canal: "Canal de prueba", meta: "12:04 · hace 2 dias" },
    Video { titulo: "Como funciona un algoritmo que puedes ver", canal: "Canal de prueba", meta: "8:31 · hace 1 semana" },
    Video { titulo: "Piano para estudiar", canal: "Canal de prueba", meta: "1:02:10 · hace 3 semanas" },
    Video { titulo: "Receta de papas arrugadas", canal: "Canal de prueba", meta: "6:45 · hace 1 mes" },
    Video { titulo: "Charla: software que respeta a las personas", canal: "Canal de prueba", meta: "24:18 · hace 2 meses" },
    Video { titulo: "Atardecer en la playa", canal: "Canal de prueba", meta: "3:20 · hace 3 meses" },
];

/// Pregunta a GitHub cual es la ultima version publicada. Solo lee; no descarga nada.
pub fn buscar_version() -> Result<String, String> {
    let r = ureq::get("https://api.github.com/repos/tradingiaclaude-pixel/brota/releases/latest")
        .set("User-Agent", "Brota-F0/1")
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| format!("{e}"))?;
    let t = r.into_string().map_err(|e| format!("{e}"))?;
    let j: serde_json::Value = serde_json::from_str(&t).map_err(|e| format!("{e}"))?;
    let tag = j["tag_name"].as_str().ok_or("sin version")?;
    Ok(tag.trim_start_matches('v').to_string())
}

/// Texto para la pantalla segun la version instalada y la publicada.
pub fn mensaje_version(publicada: &str) -> String {
    fn num(s: &str) -> Vec<u32> { s.split('.').map(|x| x.parse().unwrap_or(0)).collect() }
    if num(publicada) > num(VERSION) {
        format!("Hay una version nueva: {publicada}")
    } else {
        "Ya tienes la version mas reciente".to_string()
    }
}
