//! Calidad del reproductor propio (T33, F1): elegir que pista de video y de audio abrir.
//! Rust puro, sin red: lee la salida `yt-dlp -J` y decide. La calidad elegida se guarda en `calidad.txt`
//! (solo `auto` o una altura), aparte de `datos.json`, para no tocar ningun formato que lea la 3.8.
use crate::datos::Datos;
use serde_json::Value;

/// Alturas que Brota ofrece, de menor a mayor (solo salen las que tiene ESE video).
pub const ALTURAS: [u32; 8] = [144, 240, 360, 480, 720, 1080, 1440, 2160];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calidad {
    Auto,
    Altura(u32),
}

impl Calidad {
    pub fn texto(self) -> String {
        match self {
            Calidad::Auto => "auto".to_string(),
            Calidad::Altura(h) => h.to_string(),
        }
    }

    pub fn desde_texto(t: &str) -> Option<Calidad> {
        let t = t.trim().to_lowercase();
        if t == "auto" {
            return Some(Calidad::Auto);
        }
        let h: u32 = t.trim_end_matches('p').parse().ok()?;
        ALTURAS.contains(&h).then_some(Calidad::Altura(h))
    }
}

fn archivo(d: &Datos) -> std::path::PathBuf {
    d.raiz.join("calidad.txt")
}

/// La calidad guardada; sin archivo o con texto raro, Automatica.
pub fn leer(d: &Datos) -> Calidad {
    std::fs::read_to_string(archivo(d)).ok().and_then(|t| Calidad::desde_texto(&t)).unwrap_or(Calidad::Auto)
}

pub fn guardar(d: &Datos, c: Calidad) -> std::io::Result<()> {
    std::fs::create_dir_all(&d.raiz)?;
    std::fs::write(archivo(d), c.texto())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    H264,
    Vp9,
    Av1,
    Otro,
}

impl Codec {
    fn de(v: &str) -> Codec {
        let v = v.to_lowercase();
        if v.starts_with("avc1") || v.starts_with("h264") {
            Codec::H264
        } else if v.starts_with("vp9") || v.starts_with("vp09") {
            Codec::Vp9
        } else if v.starts_with("av01") || v.starts_with("av1") {
            Codec::Av1
        } else {
            Codec::Otro
        }
    }
}

/// Lo que el equipo decodifica con hardware (lo informa el motor de video; sin saberlo, se supone que no).
#[derive(Clone, Copy, Debug, Default)]
pub struct Capacidad {
    pub h264_hw: bool,
    pub av1_hw: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pista {
    pub id: String,
    pub url: String,
    pub altura: u32,
    pub codec: Codec,
    pub kbps: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Eleccion {
    pub video: Pista,
    /// `None` cuando el video ya trae el sonido dentro (el archivo unico de 360p).
    pub audio: Option<Pista>,
}

fn texto<'a>(f: &'a Value, k: &str) -> &'a str {
    f.get(k).and_then(|x| x.as_str()).unwrap_or("none")
}

fn pista(f: &Value) -> Option<Pista> {
    let url = f.get("url")?.as_str()?.to_string();
    if f.get("protocol").is_some() && !matches!(texto(f, "protocol"), "http" | "https") {
        return None; // listas m3u8 y demas: solo trozos http normales
    }
    Some(Pista {
        id: f.get("format_id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        url,
        altura: f.get("height").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        codec: Codec::de(texto(f, "vcodec")),
        kbps: f.get("tbr").and_then(|x| x.as_f64()).or_else(|| f.get("abr").and_then(|x| x.as_f64())).unwrap_or(0.0),
    })
}

fn formatos(info: &Value) -> Vec<&Value> {
    info.get("formats").and_then(|x| x.as_array()).map(|a| a.iter().collect()).unwrap_or_default()
}

/// Pistas de solo imagen (la imagen y el sonido vienen separados por encima de 360p).
pub fn pistas_video(info: &Value) -> Vec<Pista> {
    formatos(info)
        .into_iter()
        .filter(|f| texto(f, "vcodec") != "none" && texto(f, "acodec") == "none")
        .filter_map(pista)
        .filter(|p| p.altura > 0)
        .collect()
}

pub fn pistas_audio(info: &Value) -> Vec<Pista> {
    formatos(info).into_iter().filter(|f| texto(f, "vcodec") == "none" && texto(f, "acodec") != "none").filter_map(pista).collect()
}

pub fn pistas_combinadas(info: &Value) -> Vec<Pista> {
    formatos(info)
        .into_iter()
        .filter(|f| texto(f, "vcodec") != "none" && texto(f, "acodec") != "none")
        .filter_map(pista)
        .filter(|p| p.altura > 0)
        .collect()
}

/// Alturas que ofrece este video (de menor a mayor, sin repetir), solo las de `ALTURAS`.
pub fn alturas(info: &Value) -> Vec<u32> {
    let mut a: Vec<u32> = pistas_video(info).iter().chain(pistas_combinadas(info).iter()).map(|p| p.altura).filter(|h| ALTURAS.contains(h)).collect();
    a.sort_unstable();
    a.dedup();
    a
}

fn orden_codec(c: Codec, altura: u32, cap: Capacidad) -> u8 {
    // menor numero = mejor
    match (altura <= 1080, c) {
        (true, Codec::H264) => if cap.h264_hw { 0 } else { 1 },
        (true, Codec::Vp9) => if cap.h264_hw { 1 } else { 0 },
        (true, Codec::Av1) => 2,
        (false, Codec::Av1) => if cap.av1_hw { 0 } else { 1 },
        (false, Codec::Vp9) => if cap.av1_hw { 1 } else { 0 },
        (false, Codec::H264) => 2,
        (_, Codec::Otro) => 3,
    }
}

/// La mejor pista de video de esa altura exacta segun el equipo (None si no hay).
fn mejor_de_altura(pistas: &[Pista], altura: u32, cap: Capacidad) -> Option<Pista> {
    pistas
        .iter()
        .filter(|p| p.altura == altura)
        .min_by(|a, b| {
            orden_codec(a.codec, altura, cap)
                .cmp(&orden_codec(b.codec, altura, cap))
                .then(b.kbps.partial_cmp(&a.kbps).unwrap_or(std::cmp::Ordering::Equal))
        })
        .cloned()
}

fn mejor_audio(info: &Value) -> Option<Pista> {
    let mut a = pistas_audio(info);
    if a.is_empty() {
        return None;
    }
    a.sort_by(|x, y| x.kbps.partial_cmp(&y.kbps).unwrap_or(std::cmp::Ordering::Equal));
    // la mas alta que no pase de 160 kbps (de sobra para ver video); si todas pasan, la mas baja
    a.iter().rev().find(|p| p.kbps <= 160.0).cloned().or_else(|| a.first().cloned())
}

/// Elige que abrir.
/// - `Altura(h)`: la mayor que no pase de `h`; si el video no baja tanto, la mas baja que tenga.
/// - `Auto`: la mayor que no pase de `max_altura` (la pantalla) y cuyo peso x 1,4 quepa en `ancho_kbps`;
///   sin medida, hasta 1080.
pub fn elegir(info: &Value, calidad: Calidad, cap: Capacidad, ancho_kbps: Option<f64>, max_altura: u32) -> Option<Eleccion> {
    let audio = mejor_audio(info);
    // imagen y sonido por separado solo sirven si hay una pista de sonido que ponerles
    let separadas = if audio.is_some() { pistas_video(info) } else { Vec::new() };
    let combinadas = pistas_combinadas(info);
    let mut hs: Vec<u32> = separadas.iter().chain(combinadas.iter()).map(|p| p.altura).collect();
    hs.sort_unstable();
    hs.dedup();
    // solo las alturas que ofrece el menu (si el video no trae ninguna de ellas, se dejan todas)
    if hs.iter().any(|h| ALTURAS.contains(h)) {
        hs.retain(|h| ALTURAS.contains(h));
    }
    if hs.is_empty() {
        return None;
    }
    let h = match calidad {
        Calidad::Altura(q) => hs.iter().rev().find(|h| **h <= q).or_else(|| hs.first()).copied()?,
        Calidad::Auto => {
            let tope = if ancho_kbps.is_some() { max_altura } else { max_altura.min(1080) };
            let cabe = |h: &u32| match ancho_kbps {
                Some(a) => {
                    let peso = match mejor_de_altura(&separadas, *h, cap) {
                        Some(p) => p.kbps + audio.as_ref().map(|x| x.kbps).unwrap_or(0.0),
                        None => mejor_de_altura(&combinadas, *h, cap).map(|p| p.kbps).unwrap_or(0.0),
                    };
                    peso * 1.4 <= a
                }
                None => true,
            };
            hs.iter().rev().filter(|h| **h <= tope).find(|h| cabe(h)).or_else(|| hs.first()).copied()?
        }
    };
    // a igual altura se prefiere imagen y sonido por separado (mas calidad); si no, el archivo unico (sin sonido aparte)
    match mejor_de_altura(&separadas, h, cap) {
        Some(video) => Some(Eleccion { video, audio }),
        None => mejor_de_altura(&combinadas, h, cap).map(|video| Eleccion { video, audio: None }),
    }
}

/// El escalon de al lado para la calidad Automatica: `subir` o bajar. `None` si ya esta en el extremo.
pub fn vecina(alturas: &[u32], actual: u32, subir: bool) -> Option<u32> {
    if subir {
        alturas.iter().copied().filter(|h| *h > actual).min()
    } else {
        alturas.iter().copied().filter(|h| *h < actual).max()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn v(id: &str, h: u32, cod: &str, tbr: f64) -> Value {
        json!({"format_id": id, "url": format!("https://x/{id}"), "protocol": "https", "height": h, "vcodec": cod, "acodec": "none", "tbr": tbr})
    }
    fn a(id: &str, abr: f64) -> Value {
        json!({"format_id": id, "url": format!("https://x/{id}"), "protocol": "https", "vcodec": "none", "acodec": "opus", "abr": abr, "tbr": abr})
    }
    fn info() -> Value {
        json!({"formats": [
            {"format_id":"18","url":"https://x/18","protocol":"https","height":360,"vcodec":"avc1.42","acodec":"mp4a","tbr":449.0},
            {"format_id":"sb","url":"https://x/sb","protocol":"mhtml","height":90,"vcodec":"none","acodec":"none"},
            {"format_id":"hls","url":"https://x/hls","protocol":"m3u8_native","height":720,"vcodec":"avc1","acodec":"none","tbr":9000.0},
            v("160",144,"avc1.4d",67.0), v("134",360,"avc1.4d",449.0), v("136",720,"avc1.4d",2402.0),
            v("248",1080,"vp09.00",1800.0), v("137",1080,"avc1.64",4231.0),
            v("271",1440,"vp09.00",9000.0), v("400",1440,"av01.0",13983.0),
            v("313",2160,"vp09.00",24632.0), v("401",2160,"av01.0",28894.0),
            a("139",48.0), a("251",130.0), a("258",388.0)
        ]})
    }
    fn id(e: &Option<Eleccion>) -> String {
        e.as_ref().map(|e| e.video.id.clone()).unwrap_or_default()
    }

    #[test]
    fn alturas_fuera_del_menu_y_protocolos_raros_no_se_eligen() {
        let i = json!({"formats": [
            v("a", 360, "avc1.4d", 449.0), v("b", 540, "avc1.4d", 900.0),
            json!({"format_id":"dash","url":"https://x/dash","protocol":"http_dash_segments","height":720,"vcodec":"avc1","acodec":"none","tbr":2000.0}),
            a("251", 130.0)
        ]});
        let c = Capacidad::default();
        assert_eq!(id(&elegir(&i, Calidad::Auto, c, None, 2160)), "a");
        assert_eq!(alturas(&i), vec![360]);
    }

    #[test]
    fn alturas_del_video_sin_listas_ni_miniaturas() {
        assert_eq!(alturas(&info()), vec![144, 360, 720, 1080, 1440, 2160]);
    }

    #[test]
    fn manual_elige_la_altura_o_la_de_debajo() {
        let c = Capacidad::default();
        assert_eq!(id(&elegir(&info(), Calidad::Altura(720), c, None, 2160)), "136");
        assert_eq!(id(&elegir(&info(), Calidad::Altura(480), c, None, 2160)), "134"); // 480 no existe: 360
        assert_eq!(id(&elegir(&info(), Calidad::Altura(100), c, None, 2160)), "160"); // por debajo de todo: la mas baja
    }

    #[test]
    fn codec_segun_hardware() {
        let sin = Capacidad::default();
        let con = Capacidad { h264_hw: true, av1_hw: true };
        assert_eq!(id(&elegir(&info(), Calidad::Altura(1080), sin, None, 2160)), "248"); // VP9 sin hardware H.264
        assert_eq!(id(&elegir(&info(), Calidad::Altura(1080), con, None, 2160)), "137"); // H.264 con hardware
        assert_eq!(id(&elegir(&info(), Calidad::Altura(2160), sin, None, 2160)), "313"); // VP9 si no hay AV1 por hardware
        assert_eq!(id(&elegir(&info(), Calidad::Altura(2160), con, None, 2160)), "401"); // AV1 con hardware
    }

    #[test]
    fn audio_hasta_160_kbps() {
        let e = elegir(&info(), Calidad::Altura(720), Capacidad::default(), None, 2160).unwrap();
        assert_eq!(e.audio.unwrap().id, "251");
    }

    #[test]
    fn automatica_usa_la_medida_y_la_pantalla() {
        let c = Capacidad::default();
        // sin medida: hasta 1080
        assert_eq!(id(&elegir(&info(), Calidad::Auto, c, None, 2160)), "248");
        // red lenta (1500 kbps): 360p pesa 449+130=579 x1.4=810 cabe; 720p 2402 no
        assert_eq!(id(&elegir(&info(), Calidad::Auto, c, Some(1500.0), 2160)), "134");
        // red muy rapida pero pantalla de 720
        assert_eq!(id(&elegir(&info(), Calidad::Auto, c, Some(100000.0), 720)), "136");
        // red rapida y pantalla 4K
        assert_eq!(id(&elegir(&info(), Calidad::Auto, c, Some(100000.0), 2160)), "313");
        // red lentisima: la mas baja
        assert_eq!(id(&elegir(&info(), Calidad::Auto, c, Some(10.0), 2160)), "160");
    }

    #[test]
    fn sin_pistas_separadas_usa_el_archivo_unico() {
        let i = json!({"formats":[{"format_id":"18","url":"https://x/18","protocol":"https","height":360,"vcodec":"avc1","acodec":"mp4a","tbr":449.0}]});
        let e = elegir(&i, Calidad::Auto, Capacidad::default(), None, 1080).unwrap();
        assert_eq!(e.video.id, "18");
        assert!(e.audio.is_none());
        assert!(elegir(&json!({"formats":[]}), Calidad::Auto, Capacidad::default(), None, 1080).is_none());
    }

    #[test]
    fn el_archivo_unico_respeta_la_calidad_pedida() {
        // 360p solo como archivo unico; 144p y 720p por separado
        let i = json!({"formats": [
            {"format_id":"18","url":"https://x/18","protocol":"https","height":360,"vcodec":"avc1","acodec":"mp4a","tbr":449.0},
            v("160", 144, "avc1.4d", 67.0), v("136", 720, "avc1.4d", 2402.0), a("251", 130.0)
        ]});
        let c = Capacidad::default();
        let e = elegir(&i, Calidad::Altura(360), c, None, 2160).unwrap();
        assert_eq!(e.video.id, "18");
        assert!(e.audio.is_none());
        assert_eq!(id(&elegir(&i, Calidad::Altura(720), c, None, 2160)), "136");
        // solo archivos unicos de 360p y 1080p: pedir 360 no da 1080
        let j = json!({"formats": [
            {"format_id":"a","url":"https://x/a","protocol":"https","height":360,"vcodec":"avc1","acodec":"mp4a","tbr":449.0},
            {"format_id":"b","url":"https://x/b","protocol":"https","height":1080,"vcodec":"avc1","acodec":"mp4a","tbr":4000.0}
        ]});
        assert_eq!(id(&elegir(&j, Calidad::Altura(360), c, None, 2160)), "a");
        assert_eq!(id(&elegir(&j, Calidad::Auto, c, None, 360)), "a");
    }

    #[test]
    fn escalones_del_automatico() {
        let hs = [144, 360, 720, 1080];
        assert_eq!(vecina(&hs, 360, true), Some(720));
        assert_eq!(vecina(&hs, 360, false), Some(144));
        assert_eq!(vecina(&hs, 1080, true), None);
        assert_eq!(vecina(&hs, 144, false), None);
    }

    #[test]
    fn calidad_se_guarda_y_se_lee() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        assert_eq!(leer(&d), Calidad::Auto);
        guardar(&d, Calidad::Altura(1440)).unwrap();
        assert_eq!(leer(&d), Calidad::Altura(1440));
        std::fs::write(d.raiz.join("calidad.txt"), "basura").unwrap();
        assert_eq!(leer(&d), Calidad::Auto);
        assert_eq!(Calidad::desde_texto("1080p"), Some(Calidad::Altura(1080)));
        assert_eq!(Calidad::desde_texto("999"), None);
    }
}
