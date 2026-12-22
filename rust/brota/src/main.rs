//! Brota 1.0: app nativa en Rust con Slint. Lee y escribe los mismos datos que la 3.8 (crate `nucleo`).
//! Los videos salen de yt-dlp, que va aparte junto a Brota. Sin Python ni HTML dentro.
// Windows: sin ventana negra de consola (los datos de prueba y los avisos van por archivos y por la ventana)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
slint::include_modules!();
mod rep;

use serde_json::{json, Map, Value};
use slint::{Model, ModelRc, SharedString, VecModel};
use nucleo::progreso::Progreso;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const VERSION: &str = "1.0.0-beta.3";
// (nombre guardado en datos.json y usado al buscar: el español, como en la 3.8, clave del texto que se ve)
const TEMAS: [(&str, &str); 12] = [
    ("Música", "tema-musica"),
    ("Tecnología", "tema-tecnologia"),
    ("Cocina", "tema-cocina"),
    ("Ciencia", "tema-ciencia"),
    ("Deportes", "tema-deportes"),
    ("Viajes", "tema-viajes"),
    ("Noticias", "tema-noticias"),
    ("Videojuegos", "tema-videojuegos"),
    ("Cine", "tema-cine"),
    ("Naturaleza", "tema-naturaleza"),
    ("Humor", "tema-humor"),
    ("Aprender", "tema-aprender"),
];

// ---------- idiomas (T28): textos en Fluent, ver nucleo::idiomas ----------

/// Idioma activo (indice en `nucleo::idiomas::IDIOMAS`). Lo leen tambien los hilos de busqueda, por eso es atomico.
static IDIOMA: AtomicUsize = AtomicUsize::new(0);
/// Filtro de duracion de Buscar: 0 cualquiera, 1 menos de 4 min, 2 de 4 a 20, 3 mas de 20.
static DURACION: AtomicI32 = AtomicI32::new(0);
/// Numero de la ultima peticion de sugerencias y de la ultima busqueda: lo que llega tarde se tira.
static SUGERIR: AtomicU64 = AtomicU64::new(0);
static BUSQUEDA: AtomicU64 = AtomicU64::new(0);
/// Numero de la ultima carga de Suscripciones y de la ultima de un canal.
static SUBS_CARGA: AtomicU64 = AtomicU64::new(0);
static CANAL_CARGA: AtomicU64 = AtomicU64::new(0);
/// Una sola carga de Suscripciones a la vez; si piden otra mientras corre, se hace al terminar (con las suscripciones nuevas).
static SUBS_CORRIENDO: AtomicBool = AtomicBool::new(false);
static SUBS_PENDIENTE: AtomicBool = AtomicBool::new(false);
/// Ultimos videos de cada canal ya pedidos: se guardan 10 minutos para no repetir 20 llamadas a yt-dlp en cada visita (y evitar los 429).
static VIDEOS_CANAL: std::sync::LazyLock<Mutex<HashMap<(String, usize, &str), (std::time::Instant, Vec<Value>)>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
const CACHE_CANAL: std::time::Duration = std::time::Duration::from_secs(600);
/// La pagina de cada canal y pestana (ficha y 36 videos), tambien 10 minutos; y lo que YouTube dijo de si un canal existe.
type PaginaCanal = (nucleo::canal::Ficha, Vec<Value>);
static PAGINAS_CANAL: std::sync::LazyLock<Mutex<HashMap<(String, &'static str, &'static str), (std::time::Instant, PaginaCanal)>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
static EXISTE_CANAL: std::sync::LazyLock<Mutex<HashMap<String, (std::time::Instant, nucleo::canal::Existe)>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
/// Videos nuevos por canal desde la ultima vez que se abrio Suscripciones (solo en memoria, como en la 3.8). Es lo que cuenta el globo.
static NOVEDADES: std::sync::LazyLock<Mutex<HashMap<String, Vec<String>>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

thread_local! {
    // Fluent no se comparte entre hilos: cada hilo carga el suyo la primera vez que necesita un texto
    static TEXTOS: nucleo::idiomas::Idiomas = nucleo::idiomas::Idiomas::new();
}

fn tr(clave: &str) -> String {
    TEXTOS.with(|t| t.t(IDIOMA.load(Ordering::Relaxed), clave))
}

fn tr_n(clave: &str, n: i64) -> String {
    TEXTOS.with(|t| t.con_n(IDIOMA.load(Ordering::Relaxed), clave, n))
}

fn tr_t(clave: &str, texto: &str) -> String {
    TEXTOS.with(|t| t.con_texto(IDIOMA.load(Ordering::Relaxed), clave, texto))
}

/// El nombre que se ve de un tema: traducido si es uno de los doce, tal cual si es otro (la 3.8 admite temas propios).
fn nombre_tema(clave: &str) -> String {
    match TEMAS.iter().find(|(es, _)| *es == clave) {
        Some((_, k)) => tr(k),
        None => clave.to_string(),
    }
}

// Explorar (3.8: EXPLORE): (nombre guardado en espanol, busqueda, clave del texto que se ve, ordenar por fecha)
const CATEGORIAS: [(&str, &str, &str, bool); 13] = [
    ("Tendencias", "tendencias", "cat-tendencias", false),
    ("Música", "música novedades", "cat-musica", false),
    ("Videojuegos", "videojuegos", "cat-videojuegos", false),
    ("Noticias", "noticias hoy", "cat-noticias", true),
    ("Deportes", "deportes resumen", "cat-deportes", false),
    ("Aprendizaje", "aprender curso", "cat-aprendizaje", false),
    ("Ciencia", "ciencia divulgación", "cat-ciencia", false),
    ("Tecnología", "tecnología review", "cat-tecnologia", false),
    ("Podcasts", "podcast", "cat-podcasts", false),
    ("Películas", "tráiler película", "cat-peliculas", false),
    ("Comedia", "comedia", "cat-comedia", false),
    ("Cocina", "recetas", "cat-cocina", false),
    ("Canarias", "Gran Canaria|Canarias|Quevedo", "cat-canarias", false),
];

type Cache = Arc<Mutex<HashMap<String, Value>>>;

// ---------- datos (mismos archivos que la 3.8) ----------

fn datos() -> Result<nucleo::datos::Datos, String> {
    nucleo::datos::Datos::estandar().map_err(|e| tr_t("err-carpeta", &e.to_string()))
}

fn leer() -> Result<Map<String, Value>, String> {
    let d = datos()?;
    nucleo::estado::cargar(&d, None, false)
        .map_err(|e| tr_t("err-leer", &e.to_string()))
}

/// Lee lo ultimo guardado, aplica el cambio y guarda con el control de `rev` y la copia del dia (como la 3.8).
fn cambiar(f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let d = datos()?;
    let mut s = leer()?;
    f(&mut s);
    match nucleo::estado::guardar_estado(&d, "datos.json", &mut s) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(tr("err-otra-ventana")),
        Err(e) => Err(tr_t("err-guardar", &e.to_string())),
    }
}

fn lista(s: &Map<String, Value>, k: &str) -> Vec<Value> {
    s.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default()
}

fn id_de(v: &Value) -> &str {
    v.get("id").and_then(|x| x.as_str()).unwrap_or("")
}

fn tiene(s: &Map<String, Value>, k: &str, id: &str) -> bool {
    lista(s, k).iter().any(|v| id_de(v) == id)
}

fn slim(v: &Value) -> Value {
    let mut m = Map::new();
    for k in ["id", "title", "channel", "channel_id", "duration", "cat", "thumb"] {
        if let Some(x) = v.get(k) {
            if !x.is_null() {
                m.insert(k.into(), x.clone());
            }
        }
    }
    Value::Object(m)
}

fn alternar(k: &str, v: &Value) -> Result<bool, String> {
    let id = id_de(v).to_string();
    let mut ahora = false;
    cambiar(|s| {
        let mut l = lista(s, k);
        if l.iter().any(|x| id_de(x) == id) {
            l.retain(|x| id_de(x) != id);
        } else {
            l.push(slim(v));
            ahora = true;
        }
        s.insert(k.into(), Value::Array(l));
    })?;
    Ok(ahora)
}

fn al_historial(v: &Value) -> Result<(), String> {
    let id = id_de(v).to_string();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    cambiar(|s| {
        let mut l = lista(s, "history");
        l.retain(|x| id_de(x) != id);
        let mut e = slim(v);
        if let Value::Object(m) = &mut e {
            m.insert("t".into(), json!(t));
        }
        l.push(e);
        s.insert("history".into(), Value::Array(l));
    })
}

fn guardar_temas(texto: &str) -> Result<(), String> {
    cambiar(|s| {
        s.insert("interests".into(), Value::String(texto.to_string()));
    })
}

fn vaciar_historial() -> Result<(), String> {
    cambiar(|s| {
        s.insert("history".into(), Value::Array(vec![]));
    })
}

/// Prueba de CI sin ventana (BROTA_AUTOPRUEBA=1): hace las mismas escrituras que la app, sobre BROTA_HOME.
fn autoprueba() -> Result<(), String> {
    let x = json!({"id": "AAAAAAAAAAA", "title": "Vídeo X ñ 日本", "channel": "Canal X", "channel_id": "UCxxxxxxxxxxxxxxxxxxxxxx", "duration": 125});
    let y = json!({"id": "BBBBBBBBBBB", "title": "Vídeo Y", "channel": "Canal Y", "duration": 3700});
    guardar_temas("Música, Cocina, Ciencia")?; // Empezar
    alternar("liked", &x)?; // Me gusta
    alternar("later", &x)?; // Ver más tarde
    al_historial(&x)?; // Ver en el navegador
    vaciar_historial()?; // Borrar historial
    al_historial(&y)?; // otra vez algo en el historial
    Ok(())
}

fn temas_de(s: &Map<String, Value>) -> Vec<String> {
    s.get("interests")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

// ---------- yt-dlp (aparte, junto a Brota) ----------

fn ytdlp_ruta() -> std::path::PathBuf {
    // Primero junto a Brota, luego en la carpeta de datos (`ytdlp-bin/<version>/`); si no hay, el nombre suelto (por si esta en el PATH).
    let junto = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf()));
    if let Ok(d) = datos() {
        if let Some(p) = nucleo::ytdlp::buscar(junto.as_deref(), &d.raiz, cfg!(windows), |p| p.exists()) {
            return p;
        }
    }
    (if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }).into()
}

/// La ruta de yt-dlp; si no esta en ningun sitio, lo baja ahora (con huella comprobada) y espera: asi la primera busqueda no falla.
static DESCARGA: Mutex<()> = Mutex::new(());
/// Lista propia abierta en Biblioteca (para «Borrar lista»).
static LISTA_ACTUAL: Mutex<String> = Mutex::new(String::new());
fn ytdlp_asegurado() -> std::path::PathBuf {
    let r = ytdlp_ruta();
    if r.is_absolute() {
        return r;
    }
    if !datos().map(|d| nucleo::utiles::ytdlp_descarga_permitida(&d)).unwrap_or(true) {
        return r; // la persona apago la descarga de yt-dlp: no se baja nada
    }
    let _g = DESCARGA.lock().unwrap_or_else(|e| e.into_inner());
    let r = ytdlp_ruta(); // otro hilo pudo bajarlo mientras esperaba
    if r.is_absolute() {
        return r;
    }
    match datos().and_then(|d| nucleo::ytdlp::bajar(&d.raiz, cfg!(windows), nucleo::ytdlp::descargar_http)) {
        Ok(p) => p,
        Err(_) => r,
    }
}

/// Si no hay yt-dlp, baja la version fijada (con comprobacion de huella) en segundo plano; un fallo no impide abrir Brota.
fn asegurar_ytdlp() {
    std::thread::spawn(|| {
        let Ok(d) = datos() else { return };
        if !nucleo::utiles::ytdlp_descarga_permitida(&d) {
            return; // apagado en Ajustes (ytdlp_ok: false), igual que la 3.8
        }
        let junto = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf()));
        if nucleo::ytdlp::buscar(junto.as_deref(), &d.raiz, cfg!(windows), |p| p.exists()).is_none() {
            let _ = nucleo::ytdlp::bajar(&d.raiz, cfg!(windows), nucleo::ytdlp::descargar_http);
        }
    });
}

/// Pregunta a yt-dlp por una lista plana (una busqueda o un canal) y devuelve su JSON tal cual.
/// El idioma de la app tal como se pide a YouTube.
fn idioma_yt() -> &'static str {
    nucleo::web::IDIOMAS_YT.get(IDIOMA.load(Ordering::Relaxed)).copied().unwrap_or("es")
}

fn yt_json(url: &str, extra: &[&str], hl: &str) -> Result<Value, String> {
    nucleo::web::lista_en(hl, |l| yt_json_en(url, extra, l))
}

fn yt_json_en(url: &str, extra: &[&str], hl: &str) -> Result<Value, String> {
    let mut c = std::process::Command::new(ytdlp_asegurado());
    c.args(["--flat-playlist", "-J", "--no-warnings", "--ignore-errors", "--socket-timeout", "15"]).args(["--extractor-args", &format!("youtube:lang={hl}")]).args(extra).arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana negra
    }
    let o = c.output().map_err(|e| tr_t("err-ytdlp", &e.to_string()))?;
    if o.stdout.is_empty() {
        return Err(tr("err-youtube"));
    }
    serde_json::from_slice(&o.stdout).map_err(|_| tr("err-respuesta"))
}

/// Los videos de una lista plana de yt-dlp, con lo justo de cada uno.
fn videos_planos(j: &Value) -> Vec<Value> {
    let mut fuera = vec![];
    for e in j["entries"].as_array().cloned().unwrap_or_default() {
        let id = e["id"].as_str().unwrap_or("");
        if id.len() != 11 {
            continue;
        }
        // en la lista de un canal los videos a veces vienen sin nombre de canal: se usa el de la lista
        let canal = e["channel"].as_str().or(e["uploader"].as_str()).or(j["channel"].as_str()).or(j["uploader"].as_str()).unwrap_or("");
        let cid = if e["channel_id"].is_null() { j["channel_id"].clone() } else { e["channel_id"].clone() };
        fuera.push(json!({"id": id, "title": e["title"].clone(), "channel": canal, "channel_id": cid, "duration": e["duration"].clone()}));
    }
    fuera
}

/// Pregunta a yt-dlp por una lista plana de videos (una busqueda o un canal) y la deja con lo justo de cada video.
fn yt_lista(url: &str, extra: &[&str], hl: &str) -> Result<Vec<Value>, String> {
    Ok(videos_planos(&yt_json(url, extra, hl)?))
}

fn buscar_yt(consulta: &str, reciente: bool) -> Result<Vec<Value>, String> {
    let hl = idioma_yt();
    buscar_con(consulta, reciente, |url, extra| yt_lista(url, extra, hl))
}

/// «Mas recientes»: YouTube ya no ordena por fecha y yt-dlp dejo `ytsearchdate`, asi que se pide lo subido esta semana y, si
/// hay poco, este mes (como `search` de `server.py`). Y si no, por relevancia: nunca una pagina vacia.
fn buscar_con(consulta: &str, reciente: bool, pide: impl Fn(&str, &[&str]) -> Result<Vec<Value>, String>) -> Result<Vec<Value>, String> {
    if reciente {
        for sp in ["EgIIAw%3D%3D", "EgIIBA%3D%3D"] {
            let url = format!("https://www.youtube.com/results?search_query={}&sp={sp}", nucleo::web::quote(consulta));
            if let Ok(l) = pide(&url, &["-I", "1:12"]) {
                if l.len() >= 8 {
                    return Ok(l);
                }
            }
        }
    }
    pide(&format!("ytsearch12:{consulta}"), &[])
}

/// Los ultimos `n` videos de un canal. Solo con un id de canal valido (`UC...`): nada raro llega a yt-dlp.
/// Lo ya pedido hace menos de 10 minutos sale de la memoria; un fallo o una lista vacia no se guardan.
fn videos_de_canal(cid: &str, n: usize) -> Result<Vec<Value>, String> {
    if !nucleo::suscripciones::id_valido(cid) {
        return Err(tr("err-youtube"));
    }
    let hl = idioma_yt();
    let clave = (cid.to_string(), n, hl);
    if let Some((cuando, v)) = VIDEOS_CANAL.lock().unwrap_or_else(|e| e.into_inner()).get(&clave) {
        if cuando.elapsed() < CACHE_CANAL {
            return Ok(v.clone());
        }
    }
    let v = yt_lista(&format!("https://www.youtube.com/channel/{cid}/videos"), &["-I", &format!("1:{n}")], hl)?;
    if !v.is_empty() {
        VIDEOS_CANAL.lock().unwrap_or_else(|e| e.into_inner()).insert(clave, (std::time::Instant::now(), v.clone()));
    }
    Ok(v)
}

// ---------- paso de datos a la pantalla ----------

fn dur(v: &Value) -> String {
    let s = match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0) as i64,
        Value::String(t) => t.parse::<f64>().map(|x| x as i64).unwrap_or(0),
        _ => 0,
    };
    if s <= 0 {
        return String::new();
    }
    let (h, m, x) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{x:02}")
    } else {
        format!("{m}:{x:02}")
    }
}

/// Los canales que no interesan: sus nombres (como la 3.8) y sus ids (mejora: sigue valiendo si el canal cambia de nombre).
fn bloqueados() -> (Vec<Value>, Map<String, Value>) {
    match leer() {
        Ok(s) => (lista(&s, "blocked"), s.get("blockedIds").and_then(|v| v.as_object()).cloned().unwrap_or_default()),
        Err(_) => Default::default(),
    }
}

/// El ajuste «Ocultar Shorts en las listas» (activado de fabrica, como la web: un solo valor en el estado).
fn sin_shorts_activo() -> bool {
    leer().map(|s| nucleo::listas::ocultar_shorts(&s)).unwrap_or(true)
}

/// Lo que se ve en una lista de Biblioteca: el ajuste de Shorts se aplica (la 3.8 lo prometia pero no lo hacia en las listas).
fn para_lista(v: Vec<Value>) -> Vec<Value> {
    if sin_shorts_activo() {
        nucleo::listas::sin_shorts(v)
    } else {
        v
    }
}

fn item(v: &Value) -> Item {
    let t = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let d = v.get("duration").map(dur).unwrap_or_default();
    let sub = [t("channel"), d].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    let id = t("id");
    let miniatura = mini_guardada(&id);
    Item { mini: true, miniatura: miniatura.unwrap_or_default(), id: id.into(), titulo: t("title").into(), sub: sub.into() }
}

/// «Seguir viendo» (hasta 3): los videos con posicion guardada, del mas reciente al mas antiguo, con el titulo que Brota ya conoce
/// por el historial, «Me gusta» y «Ver mas tarde». Solo lee: no cambia ningun archivo.
fn seguir_viendo(cache: &Cache) -> ModelRc<Item> {
    let vacio = || ModelRc::new(VecModel::from(Vec::<Item>::new()));
    let (Ok(d), Ok(s)) = (datos(), leer()) else { return vacio() };
    let (h, g, m) = (lista(&s, "history"), lista(&s, "liked"), lista(&s, "later"));
    let filas = Progreso::leer(&d).seguir_viendo(&[&h, &g, &m], 3);
    let sin_titulo = tr("seguir-sin-titulo");
    let vals: Vec<Value> = filas
        .iter()
        .map(|f| json!({"id": f.id, "title": if f.titulo.is_empty() { sin_titulo.clone() } else { f.titulo.clone() }, "channel": f.canal}))
        .collect();
    let modelo = poner(cache, &vals);
    for i in 0..modelo.row_count() {
        if let Some(mut it) = modelo.row_data(i) {
            if let Some(f) = filas.iter().find(|f| f.id == it.id.as_str()) {
                let pos = format!("{} / {}", dur(&json!(f.t)), dur(&json!(f.d)));
                it.sub = [f.canal.clone(), pos].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ").into();
                modelo.set_row_data(i, it);
            }
        }
    }
    modelo
}

fn poner(cache: &Cache, vals: &[Value]) -> ModelRc<Item> {
    let (bloq, bloq_ids) = bloqueados();
    let mut c = cache.lock().unwrap();
    let its: Vec<Item> = vals
        .iter()
        .filter(|v| !id_de(v).is_empty() && nucleo::listas::visible(&bloq, &bloq_ids, v))
        .map(|v| {
            c.insert(id_de(v).to_string(), v.clone());
            item(v)
        })
        .collect();
    let ids: Vec<String> = its.iter().map(|i| i.id.to_string()).collect();
    let modelo = std::rc::Rc::new(VecModel::from(its));
    registrar(&modelo);
    pedir_miniaturas(ids);
    ModelRc::from(modelo)
}

// ---------- imagenes (I1): miniaturas, avatar y banner ----------
// Solo de los dominios de imagenes de YouTube (nucleo::imagenes), con copia en disco para no bajarlas dos veces.
// Brota no manda nada: solo pide la imagen publica. En las capturas y en las pruebas no se sale a internet.

/// Cuantas miniaturas decodificadas se guardan en memoria (192x108 RGBA ~ 80 KB cada una).
const MAX_MINIS: usize = 300;
const ANCHO_MINI: u32 = 192;
/// Miniaturas que ya se estan bajando (para no pedir la misma dos veces a la vez).
static IMG_PEDIDAS: Mutex<Vec<String>> = Mutex::new(Vec::new());

thread_local! {
    // Solo del hilo de la ventana: las imagenes de Slint no viajan entre hilos
    static MINIS: std::cell::RefCell<HashMap<String, slint::Image>> = std::cell::RefCell::new(HashMap::new());
    static MODELOS: std::cell::RefCell<Vec<std::rc::Weak<VecModel<Item>>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn sin_red() -> bool {
    std::env::var_os("BROTA_CAPTURA").is_some() || std::env::var_os("BROTA_SALIR").is_some()
}

fn carpeta_imagenes() -> std::path::PathBuf {
    nucleo::datos::carpeta_datos().join("imagenes")
}

fn a_imagen(i: nucleo::imagenes::Rgba) -> slint::Image {
    slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&i.datos, i.ancho, i.alto))
}

fn mini_guardada(id: &str) -> Option<slint::Image> {
    MINIS.with(|m| m.borrow().get(id).cloned())
}

fn registrar(m: &std::rc::Rc<VecModel<Item>>) {
    MODELOS.with(|v| {
        let mut v = v.borrow_mut();
        v.retain(|w| w.strong_count() > 0);
        v.push(std::rc::Rc::downgrade(m));
    });
}

/// Llego una miniatura: se guarda y se pone en todas las filas visibles de ese video.
fn llego_miniatura(id: String, img: slint::Image) {
    MINIS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= MAX_MINIS {
            m.clear();
        }
        m.insert(id.clone(), img.clone());
    });
    MODELOS.with(|v| {
        for m in v.borrow().iter().filter_map(|w| w.upgrade()) {
            for i in 0..m.row_count() {
                if let Some(mut it) = m.row_data(i) {
                    if it.id.as_str() == id {
                        it.miniatura = img.clone();
                        m.set_row_data(i, it);
                    }
                }
            }
        }
    });
}

/// Pide en segundo plano las miniaturas que aun no estan (hasta 4 hilos por tanda). Se llama desde el hilo de la ventana.
fn pedir_miniaturas(ids: Vec<String>) {
    if sin_red() {
        return;
    }
    let mut nuevos: Vec<String> = Vec::new();
    {
        let mut p = IMG_PEDIDAS.lock().unwrap_or_else(|e| e.into_inner());
        for id in ids {
            if nucleo::imagenes::url_miniatura(&id).is_some() && mini_guardada(&id).is_none() && !p.contains(&id) && !nuevos.contains(&id) {
                p.push(id.clone());
                nuevos.push(id);
            }
        }
    }
    if nuevos.is_empty() {
        return;
    }
    let trozo = nuevos.len().div_ceil(4).max(1);
    for parte in nuevos.chunks(trozo) {
        let parte = parte.to_vec();
        std::thread::spawn(move || {
            let cache = carpeta_imagenes();
            for id in parte {
                let img = nucleo::imagenes::url_miniatura(&id).and_then(|u| nucleo::imagenes::cargar(&u, ANCHO_MINI, Some(&cache)));
                IMG_PEDIDAS.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x != &id);
                if let Some(i) = img {
                    let _ = slint::invoke_from_event_loop(move || llego_miniatura(id, a_imagen(i)));
                }
            }
        });
    }
}

/// Avatar o banner de un canal: se baja aparte y se pone si sigue siendo el mismo canal en pantalla.
fn traer_imagen(url: String, ancho: u32, w: slint::Weak<Main>, n_carga: u64, destino: fn(&Main, slint::Image)) {
    if url.is_empty() || sin_red() {
        return;
    }
    std::thread::spawn(move || {
        let Some(i) = nucleo::imagenes::cargar(&url, ancho, Some(&carpeta_imagenes())) else { return };
        let _ = w.upgrade_in_event_loop(move |u| {
            if CANAL_CARGA.load(Ordering::Relaxed) == n_carga {
                destino(&u, a_imagen(i));
            }
        });
    });
}

/// `claves`: los nombres guardados (en español). Lo que se ve sale del idioma activo.
fn modelo_temas(claves: &[String], activos: &[String]) -> ModelRc<Tema> {
    ModelRc::new(VecModel::from(
        claves
            .iter()
            .map(|n| Tema { nombre: nombre_tema(n).into(), clave: n.as_str().into(), activo: activos.contains(n) })
            .collect::<Vec<_>>(),
    ))
}

fn modelo_categorias(activa: &str) -> ModelRc<Tema> {
    ModelRc::new(VecModel::from(
        CATEGORIAS.iter().map(|(es, _, k, _)| Tema { nombre: tr(k).into(), clave: (*es).into(), activo: *es == activa }).collect::<Vec<_>>(),
    ))
}

/// Las 8 casillas del selector de Ajustes: «Automático» y los siete idiomas, cada uno con su nombre propio.
fn modelo_idiomas(eleccion: Option<usize>) -> ModelRc<Tema> {
    let mut v = vec![Tema { nombre: tr("idioma-auto").into(), clave: "auto".into(), activo: eleccion.is_none() }];
    for (i, (codigo, nombre)) in nucleo::idiomas::IDIOMAS.iter().enumerate() {
        // Chino y japones: sin revision de nativos todavia, se marcan «sin revisar» (decision del CEO).
        let beta = matches!(*codigo, "zh-Hans" | "zh-Hant" | "ja");
        let etiqueta = if beta { format!("{nombre} ({})", tr("idioma-sin-revisar")) } else { (*nombre).to_string() };
        v.push(Tema { nombre: etiqueta.into(), clave: (*codigo).into(), activo: eleccion == Some(i) });
    }
    ModelRc::new(VecModel::from(v))
}

/// Pone el idioma `idx` en toda la pantalla (los textos se repintan solos; los nombres de los temas se rehacen aqui).
fn aplicar_idioma(u: &Main, idx: usize, eleccion: Option<usize>) {
    IDIOMA.store(idx, Ordering::Relaxed);
    u.global::<L>().set_idioma(idx as i32);
    u.set_idiomas(modelo_idiomas(eleccion));
    for m in [u.get_temas(), u.get_mis_temas(), u.get_categorias()] {
        for k in 0..m.row_count() {
            if let Some(mut t) = m.row_data(k) {
                t.nombre = match CATEGORIAS.iter().find(|(es, ..)| *es == t.clave.as_str()) {
                    Some((_, _, k, _)) => tr(k).into(),
                    None => nombre_tema(&t.clave).into(),
                };
                m.set_row_data(k, t);
            }
        }
    }
    u.set_aviso(SharedString::new()); // un aviso viejo seguiria en el otro idioma
    cuentas(u); // «N vídeos» de las listas propias se compone aqui
}

/// Varias busquedas de una (separadas por `|`): sus resultados se mezclan uno a uno, sin repetir (Canarias de Explorar).
fn buscar_combinado(consulta: &str, reciente: bool) -> Result<Vec<Value>, String> {
    if !consulta.contains('|') {
        return buscar_yt(consulta, reciente);
    }
    let listas: Vec<Vec<Value>> = consulta.split('|').filter_map(|q| buscar_yt(q, reciente).ok()).collect();
    if listas.is_empty() {
        return Err(tr("err-youtube"));
    }
    let mut fuera: Vec<Value> = vec![];
    for i in 0..12 {
        for l in &listas {
            if let Some(v) = l.get(i) {
                if !fuera.iter().any(|x| id_de(x) == id_de(v)) {
                    fuera.push(v.clone());
                }
            }
        }
    }
    Ok(fuera)
}

/// Como la 3.8, «cualquiera» esconde los Shorts (menos de 62 s); «menos de 4 min» los deja. Se queda con la duracion pedida
/// (los de duracion desconocida, como los directos, solo salen con «cualquiera»).
fn por_duracion(v: Vec<Value>, filtro: i32) -> Vec<Value> {
    v.into_iter()
        .filter(|e| match e["duration"].as_f64() {
            Some(s) if filtro == 0 && s < 62.0 => false,
            Some(s) => match filtro {
                1 => s < 240.0,
                2 => (240.0..=1200.0).contains(&s),
                3 => s > 1200.0,
                _ => true,
            },
            None => filtro == 0,
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn con(segundos: &[f64]) -> Vec<Value> {
        segundos.iter().map(|s| json!({ "duration": s })).collect()
    }
    fn duraciones(v: &[Value]) -> Vec<f64> {
        v.iter().map(|e| e["duration"].as_f64().unwrap()).collect()
    }

    #[test]
    fn mas_recientes_pide_la_semana_luego_el_mes_y_si_no_por_relevancia() {
        let pedidas = std::cell::RefCell::new(vec![]);
        let buscar = |reciente: bool, semana: usize, mes: usize| {
            pedidas.borrow_mut().clear();
            buscar_con("mar azul", reciente, |url, _| {
                pedidas.borrow_mut().push(url.to_string());
                let n = if url.contains("EgIIAw") { semana } else if url.contains("EgIIBA") { mes } else { 12 };
                if n == 0 { Err("sin respuesta".into()) } else { Ok(vec![json!({}); n]) }
            })
            .unwrap()
            .len()
        };
        assert_eq!(buscar(true, 8, 0), 8);
        assert_eq!(pedidas.borrow().as_slice(), ["https://www.youtube.com/results?search_query=mar%20azul&sp=EgIIAw%3D%3D"]);
        assert_eq!(buscar(true, 3, 9), 9);
        assert_eq!(buscar(true, 0, 2), 12);
        assert_eq!(pedidas.borrow().last().unwrap(), "ytsearch12:mar azul");
        assert_eq!(buscar(false, 8, 8), 12);
        assert_eq!(pedidas.borrow().as_slice(), ["ytsearch12:mar azul"]);
        assert!(!pedidas.borrow().iter().any(|u| u.contains("ytsearchdate")));
    }

    #[test]
    fn los_limites_de_240_y_1200_segundos() {
        let todo = con(&[61.0, 62.0, 239.0, 240.0, 1200.0, 1201.0]);
        assert_eq!(duraciones(&por_duracion(todo.clone(), 1)), vec![61.0, 62.0, 239.0]);
        assert_eq!(duraciones(&por_duracion(todo.clone(), 2)), vec![240.0, 1200.0]);
        assert_eq!(duraciones(&por_duracion(todo, 3)), vec![1201.0]);
    }

    #[test]
    fn cualquiera_esconde_shorts_y_deja_los_directos() {
        let mut v = con(&[30.0, 61.9, 62.0, 5000.0]);
        v.push(json!({ "title": "directo" }));
        let r = por_duracion(v, 0);
        assert_eq!(r.len(), 3);
        assert!(r.iter().any(|e| e["title"] == "directo"));
        assert!(!r.iter().any(|e| e["duration"].as_f64().is_some_and(|s| s < 62.0)));
    }
}

/// Las sugerencias y el corrector hablan con el predictor de YouTube: solo si la persona encendio «Sugerencias de
/// busqueda» en Ajustes (apagado de fabrica) y no apago YouTube. Si no se puede leer la configuracion, no.
fn sugerencias_permitidas() -> bool {
    datos().map(|d| nucleo::utiles::sugerencias_activas(&d) && nucleo::utiles::ytdlp_descarga_permitida(&d)).unwrap_or(false)
}

fn modelo_textos(l: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(l.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// `destino`: 0 resultados de Buscar, 1 Inicio, 2 Explorar.
fn buscar_en_hilo(ui: &Main, cache: Cache, consulta: String, reciente: bool, destino: u8) {
    ui.set_cargando(true);
    ui.set_aviso(SharedString::new());
    let n_busqueda = if destino == 0 {
        ui.set_quisiste(SharedString::new());
        BUSQUEDA.fetch_add(1, Ordering::Relaxed) + 1
    } else {
        0
    };
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let mut r = buscar_combinado(&consulta, reciente);
        if destino == 0 {
            let f = DURACION.load(Ordering::Relaxed);
            r = r.map(|v| por_duracion(v, f));
        }
        let _ = w.upgrade_in_event_loop(move |u| {
            u.set_cargando(false);
            match r {
                Ok(v) => {
                    let m = poner(&cache, &v);
                    match destino {
                        1 => u.set_inicio(m),
                        2 => u.set_explorados(m),
                        _ => u.set_resultados(m),
                    }
                    if v.is_empty() {
                        u.set_aviso(tr("sin-resultados").into());
                    }
                }
                Err(e) => u.set_aviso(e.into()),
            }
        });
        // «Quizas quisiste decir»: despues de los resultados, para no retrasarlos; tambien sin resultados (un error de tecleo)
        if destino == 0 && sugerencias_permitidas() {
            let o: nucleo::web::Obtener = Box::new(nucleo::web::obtener_real);
            if let Some(c) = nucleo::sugerencias::corregir_si(true, &consulta, idioma_yt(), &o) {
                let _ = w.upgrade_in_event_loop(move |u| {
                    if BUSQUEDA.load(Ordering::Relaxed) == n_busqueda {
                        u.set_quisiste(c.into());
                    }
                });
            }
        }
    });
}

/// Las suscripciones de `datos.json` (`[{id, name}]`).
fn mis_subs() -> Vec<Value> {
    leer().map(|s| lista(&s, "subs")).unwrap_or_default()
}

/// Carga las novedades de las suscripciones: los 8 ultimos videos de los primeros 20 canales (en 4 hilos), mezclados por turnos.
/// «Nuevo»: lo que no se habia visto en una carga anterior (la primera vez no se marca nada). Lo que llega tarde se tira.
/// `limpiar_aviso`: `false` en la recarga pendiente, para no borrar el aviso de una importacion hecha mientras cargaba.
fn cargar_subs(ui: &Main, cache: Cache, limpiar_aviso: bool) {
    if SUBS_CORRIENDO.swap(true, Ordering::AcqRel) {
        SUBS_PENDIENTE.store(true, Ordering::Release); // ya hay una carga en marcha: se repite al terminar
        return;
    }
    let subs = mis_subs();
    ui.set_n_subs(nucleo::suscripciones::contar(&subs) as i32);
    if limpiar_aviso {
        ui.set_aviso(SharedString::new());
    }
    let n_carga = SUBS_CARGA.fetch_add(1, Ordering::Relaxed) + 1;
    if subs.is_empty() {
        SUBS_CORRIENDO.store(false, Ordering::Release);
        ui.set_cargando(false);
        ui.set_subs_items(ModelRc::new(VecModel::from(Vec::<Item>::new())));
        return;
    }
    ui.set_cargando(true);
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let ids: Vec<String> = subs.iter().filter_map(|c| c["id"].as_str().map(String::from)).filter(|i| nucleo::suscripciones::id_valido(i)).take(20).collect();
        let listas: Vec<Vec<Value>> = std::thread::scope(|sc| {
            let manejos: Vec<_> = ids.chunks(5).map(|trozo| sc.spawn(move || trozo.iter().map(|i| videos_de_canal(i, VIDEOS_POR_CANAL).unwrap_or_default()).collect::<Vec<_>>())).collect();
            manejos.into_iter().flat_map(|m| m.join().unwrap_or_default()).collect()
        });
        let hay_algo = listas.iter().any(|l| !l.is_empty());
        let mezcla = nucleo::suscripciones::mezclar(&listas, 160); // 20 canales x 8 videos, como la 3.8: sin recorte
        let vistos: Vec<String> = leer().map(|s| lista(&s, "subsVistos")).unwrap_or_default().iter().filter_map(|v| v.as_str().map(String::from)).collect();
        let nuevos: Vec<bool> = mezcla.iter().map(|v| !vistos.is_empty() && !vistos.iter().any(|x| x.as_str() == id_de(v))).collect();
        if hay_algo {
            let mut todos = vistos.clone();
            todos.extend(mezcla.iter().map(|v| id_de(v).to_string()).filter(|i| !vistos.contains(i)));
            let desde = todos.len().saturating_sub(600); // se queda con los 600 ultimos
            let todos: Vec<Value> = todos[desde..].iter().map(|i| json!(i)).collect();
            let _ = cambiar(|s| {
                s.insert("subsVistos".into(), Value::Array(todos));
            });
        }
        let cache2 = cache.clone();
        let _ = w.upgrade_in_event_loop(move |u| {
            SUBS_CORRIENDO.store(false, Ordering::Release);
            if SUBS_PENDIENTE.swap(false, Ordering::AcqRel) {
                cargar_subs(&u, cache2, false); // alguien pidio otra mientras corria esta (por ejemplo, tras importar)
                return;
            }
            if SUBS_CARGA.load(Ordering::Relaxed) != n_carga {
                return;
            }
            u.set_cargando(false);
            let m = poner(&cache, &mezcla);
            for (k, nuevo) in nuevos.iter().enumerate() {
                if let (true, Some(mut it)) = (*nuevo, m.row_data(k)) {
                    it.sub = format!("{} · {}", tr("subs-nuevo"), it.sub).into();
                    m.set_row_data(k, it);
                }
            }
            u.set_subs_items(m);
            // sin pisar un aviso que ya haya (por ejemplo, el de una importacion)
            if u.get_aviso().is_empty() {
                if !hay_algo {
                    u.set_aviso(tr("err-youtube").into());
                } else if mezcla.is_empty() {
                    u.set_aviso(tr("subs-sin-novedades").into());
                }
            }
        });
    });
}

/// Lo que se ve al abrir un canal.
enum Pagina {
    Ok(PaginaCanal),
    /// YouTube confirma con un 404 que el canal ya no existe
    NoExiste,
    Fallo,
}

/// Si YouTube conoce el canal (10 minutos en memoria; «no se sabe» no se guarda).
fn existe_en_youtube(cid: &str) -> nucleo::canal::Existe {
    if let Some((cuando, e)) = EXISTE_CANAL.lock().unwrap_or_else(|x| x.into_inner()).get(cid) {
        if cuando.elapsed() < CACHE_CANAL {
            return *e;
        }
    }
    let e = nucleo::canal::youtube_responde(cid);
    if e != nucleo::canal::Existe::Desconocido {
        EXISTE_CANAL.lock().unwrap_or_else(|x| x.into_inner()).insert(cid.to_string(), (std::time::Instant::now(), e));
    }
    e
}

/// La ficha y los primeros 36 videos de una pestana del canal (`videos`, `shorts` o `streams`).
fn pagina_canal(cid: &str, pestana: &'static str) -> Pagina {
    if !nucleo::suscripciones::id_valido(cid) {
        return Pagina::Fallo;
    }
    let hl = idioma_yt();
    let clave = (cid.to_string(), pestana, hl);
    if let Some((cuando, p)) = PAGINAS_CANAL.lock().unwrap_or_else(|e| e.into_inner()).get(&clave) {
        if cuando.elapsed() < CACHE_CANAL {
            return Pagina::Ok(p.clone());
        }
    }
    let r = yt_json(&format!("https://www.youtube.com/channel/{cid}/{pestana}"), &["-I", "1:36"], hl);
    let (ficha, videos) = match &r {
        Ok(j) => (nucleo::canal::ficha(j), videos_planos(j)),
        Err(_) => (nucleo::canal::Ficha::default(), vec![]),
    };
    let hay_algo = !ficha.nombre.is_empty() || !videos.is_empty();
    match nucleo::canal::veredicto(pestana == "videos", r.is_ok(), hay_algo, || existe_en_youtube(cid)) {
        nucleo::canal::Veredicto::Mostrar => {
            if hay_algo {
                PAGINAS_CANAL.lock().unwrap_or_else(|e| e.into_inner()).insert(clave, (std::time::Instant::now(), (ficha.clone(), videos.clone())));
            }
            Pagina::Ok((ficha, videos))
        }
        nucleo::canal::Veredicto::NoExiste => Pagina::NoExiste,
        nucleo::canal::Veredicto::Fallo => Pagina::Fallo,
    }
}

fn coma_decimal() -> bool {
    matches!(nucleo::idiomas::IDIOMAS.get(IDIOMA.load(Ordering::Relaxed)).map(|i| i.0), Some("es" | "fr" | "de"))
}

/// Pone la ficha del canal: nombre, «@handle · N suscriptores», descripcion en dos lineas y la inicial del avatar.
fn poner_ficha(u: &Main, f: &nucleo::canal::Ficha) {
    if !f.nombre.is_empty() {
        u.set_canal_nombre(f.nombre.clone().into());
    }
    let suscriptores = f.seguidores.map(|n| tr_t("canal-suscriptores", &nucleo::canal::compacto(n, coma_decimal())));
    u.set_canal_datos(nucleo::canal::linea_datos(&f.handle, suscriptores).into());
    u.set_canal_descripcion(nucleo::canal::resumen(&f.descripcion).into());
}

fn inicial(nombre: &str) -> String {
    nombre.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

/// La pagina de un canal: su ficha, 36 videos de la pestana y si estas suscrito.
/// Si YouTube confirma que ya no existe, se avisa a quien la abra (este suscrito o no).
fn cargar_canal(ui: &Main, cache: Cache, cid: String, pestana_n: i32) {
    let Some(pestana) = nucleo::canal::pestana(pestana_n) else { return };
    let n_carga = CANAL_CARGA.fetch_add(1, Ordering::Relaxed) + 1;
    ui.set_canal_pestana(pestana_n);
    ui.set_canal_suscrito(mis_subs().iter().any(|c| id_de(c) == cid));
    ui.set_canal_items(ModelRc::new(VecModel::from(Vec::<Item>::new())));
    ui.set_canal_tiene_avatar(false);
    ui.set_canal_tiene_banner(false);
    ui.set_canal_404(false);
    ui.set_aviso(SharedString::new());
    ui.set_cargando(true);
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let r = pagina_canal(&cid, pestana);
        let _ = w.upgrade_in_event_loop(move |u| {
            if CANAL_CARGA.load(Ordering::Relaxed) != n_carga {
                return;
            }
            u.set_cargando(false);
            match r {
                Pagina::Ok((f, v)) => {
                    poner_ficha(&u, &f);
                    traer_imagen(f.avatar.clone(), 176, u.as_weak(), n_carga, |u, i| {
                        u.set_canal_avatar(i);
                        u.set_canal_tiene_avatar(true);
                    });
                    traer_imagen(f.banner.clone(), 1060, u.as_weak(), n_carga, |u, i| {
                        u.set_canal_banner(i);
                        u.set_canal_tiene_banner(true);
                    });
                    u.set_canal_inicial(inicial(u.get_canal_nombre().as_str()).into());
                    if v.is_empty() {
                        u.set_aviso(tr("canal-vacio").into());
                    }
                    u.set_canal_items(poner(&cache, &v));
                }
                Pagina::NoExiste => u.set_canal_404(true),
                Pagina::Fallo => u.set_aviso(tr("canal-fallo").into()),
            }
        });
    });
}

/// Una imagen de un solo color con degradado, solo para las capturas de la CI.
fn imagen_de_prueba(ancho: u32, alto: u32, (r, g, b): (u8, u8, u8)) -> slint::Image {
    let mut datos = Vec::with_capacity((ancho * alto * 4) as usize);
    for y in 0..alto {
        let k = 255 - (y * 120 / alto.max(1)) as u16;
        for _ in 0..ancho {
            datos.extend_from_slice(&[(r as u16 * k / 255) as u8, (g as u16 * k / 255) as u8, (b as u16 * k / 255) as u8, 255]);
        }
    }
    slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&datos, ancho, alto))
}

/// El globo junto a «Suscripciones»: cuantos videos nuevos hay; vacio si ninguno.
fn pintar_insignia(u: &Main) {
    let n = nucleo::canal::contar(&NOVEDADES.lock().unwrap_or_else(|e| e.into_inner()));
    u.set_insignia_n(n as i32);
    u.set_insignia(nucleo::canal::insignia(n).into());
}

/// Suscripciones y avisos piden los mismos videos de cada canal: la memoria va por ese numero.
const VIDEOS_POR_CANAL: usize = 8;

/// Mira los 5 ultimos videos de los primeros 30 canales (de uno en uno: cada canal queda 10 minutos en memoria)
/// y apunta cuales no habias visto. La primera vez que se mira un canal nada cuenta como nuevo.
fn revisar_novedades() {
    let subs = mis_subs();
    let mut vistos: Map<String, Value> = leer().ok().and_then(|s| s.get("subsSeen").and_then(|v| v.as_object().cloned())).unwrap_or_default();
    let mut nuevos = NOVEDADES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    nuevos.retain(|cid, _| subs.iter().any(|c| id_de(c) == cid));
    for c in subs.iter().take(30) {
        let cid = id_de(c);
        let Ok(v) = videos_de_canal(cid, VIDEOS_POR_CANAL) else { continue };
        let ids: Vec<String> = v.iter().take(5).map(|x| id_de(x).to_string()).filter(|i| !i.is_empty()).collect();
        if ids.is_empty() {
            continue;
        }
        let n = nucleo::canal::novedades_de(&mut vistos, cid, &ids);
        if n.is_empty() {
            nuevos.remove(cid);
        } else {
            nuevos.insert(cid.to_string(), n);
        }
    }
    // Lo guardado puede haber cambiado mientras se revisaban los canales (abrir Suscripciones marca vistos): se une, no se pisa.
    let _ = cambiar(|s| {
        let mut actual: Map<String, Value> = s.get("subsSeen").and_then(|v| v.as_object().cloned()).unwrap_or_default();
        nucleo::canal::unir_vistos(&mut actual, &vistos);
        s.insert("subsSeen".into(), Value::Object(actual));
    });
    *NOVEDADES.lock().unwrap_or_else(|e| e.into_inner()) = nuevos;
}

/// 5 segundos despues de abrir y luego cada 30 minutos, en un hilo aparte.
fn vigilar_novedades(w: slint::Weak<Main>) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        loop {
            revisar_novedades();
            if w.upgrade_in_event_loop(|u| pintar_insignia(&u)).is_err() {
                return; // la ventana ya se cerro
            }
            std::thread::sleep(std::time::Duration::from_secs(30 * 60));
        }
    });
}

/// Al abrir Suscripciones, lo que habia de nuevo pasa a visto y el globo se va.
fn marcar_novedades_vistas(u: &Main) {
    let nuevos = std::mem::take(&mut *NOVEDADES.lock().unwrap_or_else(|e| e.into_inner()));
    if !nuevos.is_empty() {
        let _ = cambiar(|s| {
            let mut vistos: Map<String, Value> = s.get("subsSeen").and_then(|v| v.as_object().cloned()).unwrap_or_default();
            nucleo::canal::marcar_vistos(&mut vistos, &nuevos);
            s.insert("subsSeen".into(), Value::Object(vistos));
        });
    }
    pintar_insignia(u);
}

/// Las filas del panel «Guardar»: una por lista, marcada si el video de la ficha ya esta dentro.
fn filas_guardar(u: &Main) {
    let id = u.get_actual().id.to_string();
    let Ok(s) = leer() else { return };
    let ls = lista(&s, "lists");
    let filas: Vec<Tema> = ls
        .iter()
        .map(|l| Tema {
            nombre: l.get("name").and_then(|n| n.as_str()).unwrap_or("").into(),
            clave: id_de(l).into(),
            activo: nucleo::listas::videos(std::slice::from_ref(l), id_de(l)).iter().any(|x| id_de(x) == id),
        })
        .collect();
    u.set_guardar_filas(ModelRc::new(VecModel::from(filas)));
}

fn cuentas(ui: &Main) {
    if let Ok(s) = leer() {
        ui.set_n_later(lista(&s, "later").len() as i32);
        ui.set_n_liked(lista(&s, "liked").len() as i32);
        ui.set_n_hist(lista(&s, "history").len() as i32);
        let listas: Vec<Item> = lista(&s, "lists")
            .iter()
            .map(|l| Item {
                id: id_de(l).into(),
                titulo: l.get("name").and_then(|n| n.as_str()).unwrap_or("").into(),
                sub: tr_n("n-videos", nucleo::listas::videos(std::slice::from_ref(l), id_de(l)).len() as i64).into(),
                ..Default::default()
            })
            .collect();
        ui.set_listas_items(ModelRc::new(VecModel::from(listas)));
        let bloq: Vec<Item> = lista(&s, "blocked")
            .iter()
            .enumerate()
            .map(|(i, b)| Item { id: i.to_string().into(), titulo: b.as_str().unwrap_or("").into(), sub: SharedString::new(), ..Default::default() })
            .collect();
        ui.set_bloqueados(ModelRc::new(VecModel::from(bloq)));
    }
}

fn main() {
    nucleo::instalar::enganchar_consola();
    // Windows: se instala sola en %LOCALAPPDATA%\Programs\Brota (como la 3.8); `--desinstalar` la quita. Un fallo nunca impide abrir Brota.
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let desactivado = ["BROTA_SIN_INSTALAR", "BROTA_HOME", "BROTA_AUTOPRUEBA"].iter().any(|v| std::env::var_os(v).is_some()) || args.first().map(|a| a == "--preparar-ytdlp").unwrap_or(false);
        if let (Ok(exe), Ok(local)) = (std::env::current_exe(), std::env::var("LOCALAPPDATA")) {
            let dest = nucleo::instalar::exe_destino(&local);
            match nucleo::instalar::decidir(cfg!(windows), &args, &exe, &dest, desactivado) {
                nucleo::instalar::Accion::Desinstalar => {
                    nucleo::instalar::desinstalar();
                    return;
                }
                nucleo::instalar::Accion::Instalar => match nucleo::instalar::instalar(&exe, VERSION) {
                    Ok(_) => return,
                    Err(e) => eprintln!("instalacion: {e} (se abre desde donde esta)"),
                },
                nucleo::instalar::Accion::Normal => {}
            }
        }
    }
    // `Brota.exe --preparar-ytdlp`: deja yt-dlp listo (lo busca o lo baja con la huella comprobada), escribe su ruta y sale. Lo usa la prueba de punta a punta.
    if std::env::args().nth(1).as_deref() == Some("--preparar-ytdlp") {
        let r = datos().and_then(|d| {
            let junto = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf()));
            match nucleo::ytdlp::buscar(junto.as_deref(), &d.raiz, cfg!(windows), |p| p.exists()) {
                Some(p) => Ok(p),
                None => nucleo::ytdlp::bajar(&d.raiz, cfg!(windows), nucleo::ytdlp::descargar_http),
            }
        });
        match r {
            Ok(p) => println!("{}", p.display()),
            Err(e) => {
                eprintln!("ytdlp: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if std::env::var_os("BROTA_AUTOPRUEBA").is_some() {
        match autoprueba() {
            Ok(()) => println!("autoprueba: ok"),
            Err(e) => {
                eprintln!("autoprueba: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    asegurar_ytdlp();
    // Cada arranque borra la auditoria de hace mas de 90 dias (si la hay); un fallo aqui nunca impide abrir Brota.
    if let Ok(d) = datos() {
        nucleo::cuentas::al_arrancar(&d);
    }
    // Idioma: el elegido en Ajustes; si no hay, el del sistema; si no es uno de los siete, español. BROTA_IDIOMA solo para pruebas.
    let eleccion = datos().ok().and_then(|d| nucleo::idiomas::elegido(&d));
    let idx = std::env::var("BROTA_IDIOMA")
        .ok()
        .and_then(|c| nucleo::idiomas::indice(&c))
        .or(eleccion)
        .unwrap_or_else(nucleo::idiomas::del_sistema);
    IDIOMA.store(idx, Ordering::Relaxed);
    let ui = Main::new().unwrap();
    {
        let l = ui.global::<L>();
        l.set_idioma(idx as i32);
        l.on_t(|i, k| TEXTOS.with(|t| t.t(i as usize, &k)).into());
        l.on_tt(|i, k, x| TEXTOS.with(|t| t.con_texto(i as usize, &k, &x)).into());
        l.on_tn(|i, k, n| TEXTOS.with(|t| t.con_n(i as usize, &k, n as i64)).into());
    }
    let cache: Cache = Arc::new(Mutex::new(HashMap::new()));
    ui.set_version(VERSION.into());
    ui.set_carpeta(nucleo::datos::carpeta_datos().display().to_string().into());

    let nombres: Vec<String> = TEMAS.iter().map(|(es, _)| es.to_string()).collect();
    ui.set_temas(modelo_temas(&nombres, &[]));
    ui.set_idiomas(modelo_idiomas(eleccion));
    ui.set_categorias(modelo_categorias(CATEGORIAS[0].0));

    match leer() {
        Err(e) => ui.set_error(e.into()), // datos que no se pueden leer: se avisa y no se arranca "vacio"
        Ok(s) => {
            cuentas(&ui);
            let mis = temas_de(&s);
            if mis.is_empty() {
                ui.set_pantalla(0);
            } else {
                ui.set_mis_temas(modelo_temas(&mis.iter().take(4).cloned().collect::<Vec<_>>(), &mis[..1]));
                ui.set_pantalla(1);
                if std::env::var_os("BROTA_SALIR").is_none() {
                    buscar_en_hilo(&ui, cache.clone(), mis[0].clone(), false, 1);
                }
            }
        }
    }

    ui.on_tema_alternar({
        let w = ui.as_weak();
        move |i| {
            let u = w.upgrade().unwrap();
            let m = u.get_temas();
            if let Some(mut t) = m.row_data(i as usize) {
                t.activo = !t.activo;
                m.set_row_data(i as usize, t);
            }
            u.set_n_elegidos((0..m.row_count()).filter(|&k| m.row_data(k).map(|t| t.activo).unwrap_or(false)).count() as i32);
        }
    });

    ui.on_empezar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let m = u.get_temas();
            let elegidos: Vec<String> =
                (0..m.row_count()).filter_map(|k| m.row_data(k)).filter(|t| t.activo).map(|t| t.clave.to_string()).collect();
            let texto = elegidos.join(", ");
            if let Err(e) = guardar_temas(&texto) {
                u.set_aviso(e.into());
                return;
            }
            u.set_mis_temas(modelo_temas(&elegidos, &elegidos[..1]));
            u.set_pantalla(1);
            buscar_en_hilo(&u, cache.clone(), elegidos[0].clone(), false, 1);
        }
    });

    ui.set_seguir(seguir_viendo(&cache));
    ui.on_refrescar_seguir({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            if let Some(u) = w.upgrade() {
                u.set_seguir(seguir_viendo(&cache));
            }
        }
    });

    ui.on_feed({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |tema| {
            let u = w.upgrade().unwrap();
            let m = u.get_mis_temas();
            for k in 0..m.row_count() {
                if let Some(mut t) = m.row_data(k) {
                    t.activo = t.clave == tema;
                    m.set_row_data(k, t);
                }
            }
            buscar_en_hilo(&u, cache.clone(), tema.to_string(), false, 1);
        }
    });

    ui.on_explorar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |cat| {
            let u = w.upgrade().unwrap();
            if let Some((es, q, _, reciente)) = CATEGORIAS.iter().find(|(es, ..)| *es == cat.as_str()) {
                u.set_categorias(modelo_categorias(es));
                buscar_en_hilo(&u, cache.clone(), q.to_string(), *reciente, 2);
            }
        }
    });

    ui.on_filtrar(|f| DURACION.store(f.clamp(0, 3), Ordering::Relaxed));

    ui.on_sugerir({
        let w = ui.as_weak();
        move |texto| {
            let t = texto.trim().to_string();
            let n = SUGERIR.fetch_add(1, Ordering::Relaxed) + 1;
            if t.is_empty() {
                w.upgrade().unwrap().set_sugerencias(modelo_textos(vec![]));
                return;
            }
            let w = w.clone();
            std::thread::spawn(move || {
                // espera a que la persona pare de teclear; si escribio algo mas, esta peticion ya no vale
                std::thread::sleep(std::time::Duration::from_millis(200));
                if SUGERIR.load(Ordering::Relaxed) != n || !sugerencias_permitidas() {
                    return; // (config.json se lee aqui, no en el hilo de la interfaz)
                }
                let o: nucleo::web::Obtener = Box::new(nucleo::web::obtener_real);
                let l = nucleo::sugerencias::pedir_si(true, &t, idioma_yt(), &o);
                let _ = w.upgrade_in_event_loop(move |u| {
                    if SUGERIR.load(Ordering::Relaxed) == n {
                        u.set_sugerencias(modelo_textos(l));
                    }
                });
            });
        }
    });

    ui.set_sugerencias_on(datos().map(|d| nucleo::utiles::sugerencias_activas(&d)).unwrap_or(false));
    ui.set_sin_shorts(sin_shorts_activo());
    ui.on_sin_shorts_alternar({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let nuevo = !u.get_sin_shorts();
            match cambiar(|s| {
                s.insert("noShorts".into(), Value::Bool(nuevo));
            }) {
                Ok(()) => u.set_sin_shorts(nuevo),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_sugerencias_alternar({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let nuevo = !u.get_sugerencias_on();
            match datos().and_then(|d| nucleo::utiles::poner_sugerencias(&d, nuevo).map_err(|e| e.to_string())) {
                Ok(()) => {
                    u.set_sugerencias_on(nuevo);
                    if !nuevo {
                        SUGERIR.fetch_add(1, Ordering::Relaxed); // lo que llegue ahora ya no vale
                        BUSQUEDA.fetch_add(1, Ordering::Relaxed);
                        u.set_sugerencias(modelo_textos(vec![]));
                        u.set_quisiste(SharedString::new());
                    }
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_buscar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |q, reciente| {
            let q = q.trim().to_string();
            if q.is_empty() {
                return;
            }
            let u = w.upgrade().unwrap();
            SUGERIR.fetch_add(1, Ordering::Relaxed); // las sugerencias que lleguen ahora ya no valen
            u.set_sugerencias(modelo_textos(vec![]));
            buscar_en_hilo(&u, cache.clone(), q, reciente, 0);
        }
    });

    ui.on_abrir({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |id| {
            let u = w.upgrade().unwrap();
            let v = cache.lock().unwrap().get(id.as_str()).cloned();
            if let Some(v) = v {
                let s = leer().ok();
                u.set_me_gusta(s.as_ref().map(|s| tiene(s, "liked", id_de(&v))).unwrap_or(false));
                u.set_mas_tarde(s.as_ref().map(|s| tiene(s, "later", id_de(&v))).unwrap_or(false));
                u.set_actual(item(&v));
                let cid = v.get("channel_id").and_then(|x| x.as_str()).unwrap_or("");
                u.set_actual_canal_id(if nucleo::suscripciones::id_valido(cid) { cid.into() } else { SharedString::new() });
                u.set_actual_canal(v.get("channel").and_then(|x| x.as_str()).unwrap_or("").into());
                u.set_aviso(SharedString::new());
                u.set_previa(u.get_pantalla());
                rep::parar(&u);
                u.set_pantalla(3);
            }
        }
    });

    // «Reproducir»: reproductor propio (libmpv + proxy local); cuenta en el historial como al abrirlo en el navegador
    ui.on_reproducir({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                let _ = al_historial(&v);
            }
            rep::iniciar(&u);
        }
    });

    ui.on_ver_navegador({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                let _ = al_historial(&v);
            }
            match open::that(format!("https://www.youtube.com/watch?v={id}")) {
                Ok(_) => u.set_aviso(tr("abierto-navegador").into()),
                Err(e) => u.set_aviso(tr_t("error-navegador", &e.to_string()).into()),
            }
        }
    });

    ui.on_me_gusta_alternar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                match alternar("liked", &v) {
                    Ok(ahora) => u.set_me_gusta(ahora),
                    Err(e) => u.set_aviso(e.into()),
                }
            }
        }
    });

    ui.on_mas_tarde_alternar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                match alternar("later", &v) {
                    Ok(ahora) => u.set_mas_tarde(ahora),
                    Err(e) => u.set_aviso(e.into()),
                }
            }
        }
    });

    ui.on_entrar_suscripciones({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            marcar_novedades_vistas(&u);
            cargar_subs(&u, cache.clone(), true);
        }
    });

    ui.on_importar_subs({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |texto| {
            let u = w.upgrade().unwrap();
            // una sola linea que es un archivo .csv: se lee de ahi; si no, es el contenido pegado
            let t = texto.trim().trim_matches('"').to_string();
            let p = std::path::Path::new(&t);
            let es_archivo = !t.contains('\n') && t.to_lowercase().ends_with(".csv") && p.is_file();
            let contenido = if es_archivo {
                match std::fs::metadata(p) {
                    Ok(m) if m.len() <= 3_000_000 => std::fs::read_to_string(p).map_err(|_| tr("subs-no-leido")),
                    _ => Err(tr("subs-no-leido")),
                }
            } else {
                Ok(texto.to_string())
            };
            let r = contenido.and_then(|c| {
                // primero se mira que el texto valga: un texto malo no toca el archivo de datos
                nucleo::suscripciones::importar(&mis_subs(), &c).map_err(|_| tr("subs-csv-no"))?;
                let mut contados = (0, 0, 0);
                cambiar(|s| {
                    if let Ok((subs, imp, ya, fuera)) = nucleo::suscripciones::importar(&lista(s, "subs"), &c) {
                        s.insert("subs".into(), Value::Array(subs));
                        contados = (imp, ya, fuera);
                    }
                })?;
                Ok(contados)
            });
            match r {
                Ok((imp, ya, fuera)) => {
                    u.set_importar_abierto(false);
                    cargar_subs(&u, cache.clone(), true);
                    let mut partes: Vec<String> = Vec::new();
                    if imp > 0 {
                        partes.push(tr_n("subs-importadas", imp as i64));
                        if ya > 0 {
                            partes.push(tr_n("subs-ya-n", ya as i64));
                        }
                    } else if ya > 0 {
                        partes.push(tr("subs-ya"));
                    }
                    if fuera > 0 {
                        partes.push(tr_n("subs-fuera", fuera as i64));
                    }
                    let m = partes.join(" ");
                    u.set_aviso(m.into());
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_abrir_canal({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |id, nombre| {
            let u = w.upgrade().unwrap();
            if !nucleo::suscripciones::id_valido(id.as_str()) {
                return;
            }
            u.set_canal_id(id.clone());
            u.set_canal_nombre(nombre);
            u.set_canal_origen(u.get_pantalla());
            u.set_pantalla(8);
            cargar_canal(&u, cache.clone(), id.to_string(), 0);
        }
    });

    ui.on_canal_pestana_elegir({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |n| {
            let u = w.upgrade().unwrap();
            cargar_canal(&u, cache.clone(), u.get_canal_id().to_string(), n);
        }
    });

    // «Quitar» (canal que ya no esta en YouTube): se baja de las suscripciones y se vuelve a Suscripciones
    ui.on_canal_quitar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_canal_id().to_string();
            match cambiar(|s| {
                let mut subs = lista(s, "subs");
                subs.retain(|c| id_de(c) != id);
                s.insert("subs".into(), Value::Array(subs));
            }) {
                Ok(()) => {
                    NOVEDADES.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                    pintar_insignia(&u);
                    u.set_canal_404(false);
                    u.set_importar_abierto(false);
                    u.set_pantalla(7);
                    marcar_novedades_vistas(&u);
                    cargar_subs(&u, cache.clone(), true);
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_suscribir_alternar({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let (id, nombre) = (u.get_canal_id().to_string(), u.get_canal_nombre().to_string());
            let mut ahora = false;
            match cambiar(|s| {
                let mut subs = lista(s, "subs");
                ahora = nucleo::suscripciones::alternar(&mut subs, &id, &nombre);
                s.insert("subs".into(), Value::Array(subs));
            }) {
                Ok(()) => {
                    u.set_canal_suscrito(ahora);
                    if !ahora {
                        NOVEDADES.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                        pintar_insignia(&u);
                    }
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_entrar_biblioteca({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            u.set_aviso(SharedString::new());
            cuentas(&u);
        }
    });

    ui.on_abrir_lista_propia({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |lid| {
            let u = w.upgrade().unwrap();
            match leer() {
                Ok(s) => {
                    let ls = lista(&s, "lists");
                    match nucleo::listas::nombre(&ls, &lid) {
                        Some(n) => {
                            *LISTA_ACTUAL.lock().unwrap() = lid.to_string();
                            u.set_lista_nombre(n.into());
                            u.set_biblio(poner(&cache, &para_lista(nucleo::listas::videos(&ls, &lid))));
                        }
                        None => {
                            LISTA_ACTUAL.lock().unwrap().clear();
                            u.set_lista_nombre(tr("lista-no-existe").into());
                            u.set_biblio(ModelRc::new(VecModel::from(Vec::<Item>::new())));
                        }
                    }
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_crear_lista({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |nombre| {
            let u = w.upgrade().unwrap();
            if nucleo::listas::limpiar_nombre(&nombre).is_none() {
                return; // nombre vacio: no pasa nada (como la 3.8)
            }
            // Desde la ficha de un video la lista nace con ese video; desde Biblioteca, vacia
            let video = if u.get_pantalla() == 3 { cache.lock().unwrap().get(u.get_actual().id.as_str()).map(slim) } else { None };
            let semilla = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1);
            let mut creada = None;
            let con_video = video.is_some();
            match cambiar(|s| {
                let mut ls = lista(s, "lists");
                creada = nucleo::listas::crear(&mut ls, &nombre, video.clone(), semilla);
                s.insert("lists".into(), Value::Array(ls));
            }) {
                Ok(()) => {
                    if let Some(n) = creada {
                        u.set_nueva_abierta(false);
                        u.set_aviso(tr_t(if con_video { "lista-guardado" } else { "lista-creada" }, &n).into());
                        cuentas(&u);
                    }
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_guardar_abrir({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            u.set_aviso(SharedString::new());
            filas_guardar(&u);
        }
    });

    ui.on_guardar_en({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |lid| {
            let u = w.upgrade().unwrap();
            let Some(v) = cache.lock().unwrap().get(u.get_actual().id.as_str()).map(slim) else { return };
            let mut r = None;
            let mut nombre = String::new();
            match cambiar(|s| {
                let mut ls = lista(s, "lists");
                r = nucleo::listas::alternar_video(&mut ls, &lid, &v);
                nombre = nucleo::listas::nombre(&ls, &lid).unwrap_or_default();
                s.insert("lists".into(), Value::Array(ls));
            }) {
                Ok(()) => match r {
                    Some(true) => u.set_aviso(tr_t("lista-guardado", &nombre).into()),
                    Some(false) => u.set_aviso(tr_t("lista-quitado", &nombre).into()),
                    None => u.set_aviso(tr("lista-no-existe").into()),
                },
                Err(e) => u.set_aviso(e.into()),
            }
            filas_guardar(&u);
            cuentas(&u);
        }
    });

    ui.on_borrar_lista({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let lid = LISTA_ACTUAL.lock().unwrap().clone();
            match cambiar(|s| {
                let mut ls = lista(s, "lists");
                nucleo::listas::borrar(&mut ls, &lid);
                s.insert("lists".into(), Value::Array(ls));
            }) {
                Ok(()) => {
                    LISTA_ACTUAL.lock().unwrap().clear();
                    u.set_biblio(ModelRc::new(VecModel::from(Vec::<Item>::new())));
                    cuentas(&u);
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_bloquear_canal({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let canal = u.get_actual_canal().to_string();
            let cid = u.get_actual_canal_id().to_string();
            match cambiar(|s| {
                let mut b = lista(s, "blocked");
                let mut ids = s.get("blockedIds").and_then(|v| v.as_object()).cloned().unwrap_or_default();
                nucleo::listas::bloquear(&mut b, &mut ids, &canal, &cid);
                s.insert("blocked".into(), Value::Array(b));
                s.insert("blockedIds".into(), Value::Object(ids));
            }) {
                Ok(()) => {
                    // lo que ya esta en pantalla deja de salir al momento
                    let (bloq, bloq_ids) = bloqueados();
                    let sin = |m: ModelRc<Item>| -> ModelRc<Item> {
                        let c = cache.lock().unwrap();
                        let its: Vec<Item> = (0..m.row_count())
                            .filter_map(|k| m.row_data(k))
                            .filter(|i| c.get(i.id.as_str()).map(|v| nucleo::listas::visible(&bloq, &bloq_ids, v)).unwrap_or(true))
                            .collect();
                        ModelRc::new(VecModel::from(its))
                    };
                    u.set_inicio(sin(u.get_inicio()));
                    u.set_resultados(sin(u.get_resultados()));
                    u.set_explorados(sin(u.get_explorados()));
                    u.set_subs_items(sin(u.get_subs_items()));
                    u.set_canal_items(sin(u.get_canal_items()));
                    cuentas(&u);
                    u.set_pantalla(1); // como la 3.8: vuelve a Inicio, sin aviso
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_desbloquear({
        let w = ui.as_weak();
        move |i| {
            let u = w.upgrade().unwrap();
            match cambiar(|s| {
                let mut b = lista(s, "blocked");
                let mut ids = s.get("blockedIds").and_then(|v| v.as_object()).cloned().unwrap_or_default();
                nucleo::listas::desbloquear(&mut b, &mut ids, i.max(0) as usize);
                s.insert("blocked".into(), Value::Array(b));
                s.insert("blockedIds".into(), Value::Object(ids));
            }) {
                Ok(()) => cuentas(&u),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_abrir_lista({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |k| {
            let u = w.upgrade().unwrap();
            let clave = ["later", "liked", "history"].get(k as usize).copied().unwrap_or("later");
            match leer() {
                Ok(s) => {
                    let mut l = para_lista(lista(&s, clave));
                    l.reverse();
                    u.set_biblio(poner(&cache, &l));
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_descargar_datos({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let r = datos().and_then(|d| {
                // nunca pisa una copia anterior del mismo dia: si ya existe, le pone un numero
                let mut destino = d.ruta(&format!("Brota-mis-datos-{}.json", nucleo::datos::hoy()));
                let mut n = 2;
                while destino.exists() {
                    destino = d.ruta(&format!("Brota-mis-datos-{}-{n}.json", nucleo::datos::hoy()));
                    n += 1;
                }
                std::fs::copy(d.ruta("datos.json"), &destino).map(|_| destino).map_err(|e| tr_t("err-copiar", &e.to_string()))
            });
            match r {
                Ok(p) => u.set_aviso(tr_t("copia-guardada", &p.display().to_string()).into()),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_exportar_subs({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let r = datos().and_then(|d| {
                let subs = leer()?.get("subs").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if nucleo::suscripciones::contar(&subs) == 0 {
                    return Err(tr("subs-ninguna"));
                }
                // nunca pisa un archivo anterior del mismo dia: si ya existe, le pone un numero
                let mut destino = d.ruta(&format!("Brota-suscripciones-{}.csv", nucleo::datos::hoy()));
                let mut n = 2;
                while destino.exists() {
                    destino = d.ruta(&format!("Brota-suscripciones-{}-{n}.csv", nucleo::datos::hoy()));
                    n += 1;
                }
                std::fs::write(&destino, nucleo::suscripciones::exportar_csv(&subs)).map(|_| destino).map_err(|e| tr_t("err-copiar", &e.to_string()))
            });
            match r {
                Ok(p) => u.set_aviso(tr_t("subs-guardadas", &p.display().to_string()).into()),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_borrar_historial({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            // guardar_estado deja antes la copia del dia de datos.json (se puede recuperar de la carpeta «copias»)
            match vaciar_historial() {
                Ok(()) => u.set_aviso(tr("historial-borrado").into()),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_idioma_elegir({
        let w = ui.as_weak();
        move |i| {
            let u = w.upgrade().unwrap();
            let eleccion = if i <= 0 { None } else { Some((i - 1) as usize).filter(|&k| k < nucleo::idiomas::IDIOMAS.len()) };
            let guardado = datos().and_then(|d| nucleo::idiomas::guardar_eleccion(&d, eleccion).map_err(|e| tr_t("err-guardar", &e.to_string())));
            aplicar_idioma(&u, eleccion.unwrap_or_else(nucleo::idiomas::del_sistema), eleccion);
            if let Err(e) = guardado {
                u.set_aviso(e.into());
            }
        }
    });

    // Captura de pantalla (CI): BROTA_CAPTURA=<archivo.ppm> BROTA_PANTALLA=<0-7, 15 o 17> guarda como se ve esa pantalla y sale.
    if let Some(ruta) = std::env::var_os("BROTA_CAPTURA") {
        if let Some(n) = std::env::var("BROTA_PANTALLA").ok().and_then(|p| p.parse::<i32>().ok()) {
            // 15: Ajustes desplazado hasta abajo (para ver los ultimos botones); 17: Suscripciones con el panel de importar abierto
            ui.set_pantalla(match n { 15 => 5, 17 | 24 => 7, 19 | 20 => 4, 21 | 25 | 26 | 27 => 3, 22 | 23 => 8, 28 => 5, otro => otro });
            if n == 4 {
                cuentas(&ui);
            }
            if n == 7 || n == 17 {
                ui.set_n_subs(nucleo::suscripciones::contar(&mis_subs()) as i32);
                ui.set_importar_abierto(n == 17);
            }
            if n == 15 {
                ui.set_ajustes_y(450.0);
            }
            // 28: Ajustes con el panel «Acerca de» abierto (logo grande)
            if n == 28 {
                ui.set_acerca(true);
            }
            // 19: Biblioteca con dos listas de ejemplo (solo para la captura); 20: con el panel «Nueva lista»; 21: la ficha con el panel «Guardar»
            if n == 19 || n == 20 {
                let ej = |id: &str, t: &str, n: i64| Item { id: id.into(), titulo: t.into(), sub: tr_n("n-videos", n).into(), ..Default::default() };
                ui.set_listas_items(ModelRc::new(VecModel::from(vec![ej("a", "Música para estudiar", 12), ej("b", "Recetas", 1)])));
                ui.set_nueva_abierta(n == 20);
            }
            // 22: pagina de un canal con su ficha (de ejemplo); 23: canal que ya no esta en YouTube; 24: Suscripciones con el globo de novedades
            if n == 22 || n == 23 {
                ui.set_canal_nombre(tr("captura-canal").into());
                ui.set_canal_inicial("C".into());
                ui.set_canal_pestana(0);
                if n == 23 {
                    ui.set_canal_suscrito(true);
                    ui.set_canal_404(true);
                } else {
                    let f = nucleo::canal::Ficha { nombre: tr("captura-canal"), handle: "@canaldeejemplo".into(), seguidores: Some(1_234_567), descripcion: tr("captura-descripcion"), ..Default::default() };
                    poner_ficha(&ui, &f);
                    // imagenes de ejemplo (degradados): sin internet en las capturas, pero se ve donde van
                    ui.set_canal_avatar(imagen_de_prueba(64, 64, (48, 209, 88)));
                    ui.set_canal_tiene_avatar(true);
                    ui.set_canal_banner(imagen_de_prueba(1060, 175, (10, 132, 255)));
                    ui.set_canal_tiene_banner(true);
                    let ej = |id: &str, t: &str| Item { id: id.into(), titulo: t.into(), sub: format!("{} · 12:34", tr("captura-canal")).into(), mini: true, miniatura: imagen_de_prueba(192, 108, (255, 159, 10)) };
                    ui.set_canal_items(ModelRc::new(VecModel::from(vec![ej("a", "Un vídeo de ejemplo"), ej("b", "Otro vídeo de ejemplo")])));
                }
            }
            if n == 24 {
                ui.set_n_subs(nucleo::suscripciones::contar(&mis_subs()) as i32);
                ui.set_insignia_n(12);
                ui.set_insignia(nucleo::canal::insignia(12).into());
            }
            // 25: reproductor propio reproduciendo (cuadro de ejemplo); 26: con el menu de calidad abierto; 27: reproductor con error
            if n == 25 || n == 26 || n == 27 {
                ui.set_actual(Item { id: "x".into(), titulo: tr("captura-video").into(), sub: tr("captura-canal").into(), ..Default::default() });
                ui.set_actual_canal(tr("captura-canal").into());
                if n == 27 {
                    ui.set_rep_estado(3);
                } else {
                    ui.set_rep_estado(2);
                    ui.set_rep_cuadro(imagen_de_prueba(640, 360, (10, 132, 255)));
                    ui.set_rep_avance(0.35);
                    ui.set_rep_tiempo("1:24 / 4:02".into());
                    // Muestra el caso «pedi 1080p, el video solo llega a 720p»: aviso y calidad actual coherentes.
                    ui.set_rep_calidad_ahora("720p".into());
                    ui.set_rep_aviso(tr_t("reproductor-calidad-no-hay", "720p").into());
                    let o = |t: String, c: &str, a: bool| Tema { nombre: t.into(), clave: c.into(), activo: a };
                    ui.set_rep_menu(ModelRc::new(VecModel::from(vec![
                        o(tr("reproductor-calidad-automatica"), "auto", false),
                        o("1080p".into(), "1080", true),
                        o("720p".into(), "720", false),
                        o("480p".into(), "480", false),
                        o("360p".into(), "360", false),
                    ])));
                    ui.set_rep_menu_abierto(n == 26);
                }
            }
            if n == 21 {
                ui.set_actual(Item { id: "x".into(), titulo: tr("captura-video").into(), sub: format!("{} · 12:34", tr("captura-canal")).into(), ..Default::default() });
                ui.set_actual_canal(tr("captura-canal").into());
                let f = |t: &str, a: bool| Tema { nombre: t.into(), clave: "x".into(), activo: a };
                ui.set_guardar_filas(ModelRc::new(VecModel::from(vec![f("Música para estudiar", true), f("Recetas", false)])));
                ui.set_guardar_abierto(true);
            }
        }
        let w = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(800), move || {
            let u = w.upgrade().unwrap();
            match u.window().take_snapshot() {
                Ok(b) => {
                    let mut ppm = format!("P6\n{} {}\n255\n", b.width(), b.height()).into_bytes();
                    for p in b.as_slice() {
                        ppm.extend_from_slice(&[p.r, p.g, p.b]);
                    }
                    let _ = std::fs::write(ruta, ppm);
                }
                Err(e) => eprintln!("captura: {e}"),
            }
            let _ = slint::quit_event_loop();
        });
    }

    // Prueba de arranque (CI): abre la ventana, pinta una vez y sale. No escribe datos.
    if let Some(ruta) = std::env::var_os("BROTA_SALIR") {
        slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
            let _ = std::fs::write(ruta, "ok");
            let _ = slint::quit_event_loop();
        });
    }
    if std::env::var_os("BROTA_SALIR").is_none() && std::env::var_os("BROTA_CAPTURA").is_none() {
        vigilar_novedades(ui.as_weak());
        // las copias de imagenes no pasan de 150 MB: se borra lo mas antiguo
        std::thread::spawn(|| {
            nucleo::imagenes::limpiar(&carpeta_imagenes(), 150 * 1024 * 1024);
        });
    }
    let _temporizador_reproductor = rep::conectar(&ui);
    ui.run().unwrap();
    rep::parar_todo();
}
