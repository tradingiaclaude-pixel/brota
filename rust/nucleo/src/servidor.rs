//! Servidor HTTP de Brota en Rust (T23 F1, paso 3b 3/3), primera parte: el enrutador y las rutas de cuenta.
//! `responder` es una funcion pura (peticion -> respuesta) y se prueba sin red; `escuchar` la pone en un puerto.
//! Mismas rutas, cabeceras y respuestas que `server.py`: la pagina no nota la diferencia.
use crate::cuentas::{self, Error, LimiteNuevos};
use crate::datos::Datos;
use crate::web::{self, EjecutarYtdlp, Obtener};
use crate::{buscar, canales, estado, feed, google, guardar, lectura, medios, registro, social, stream, titulos, utiles, video, ytdlp};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const MAX_CUERPO: usize = 4 << 20;
const INVITADOS_A_LA_VEZ: usize = 6;

/// Lo que llega: ya separado del socket, para poder probarlo.
pub struct Peticion {
    pub metodo: String,
    /// Ruta con su `?consulta`, tal cual llega.
    pub ruta: String,
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Vec<u8>,
    pub ip: String,
    /// Puerto en el que escucha este servidor (para comprobar el `Host`).
    pub puerto: u16,
}

impl Peticion {
    #[cfg(test)]
    fn clone_para_prueba(&self) -> Peticion {
        Peticion { metodo: self.metodo.clone(), ruta: self.ruta.clone(), cabeceras: self.cabeceras.clone(), cuerpo: self.cuerpo.clone(), ip: self.ip.clone(), puerto: self.puerto }
    }
    pub(crate) fn cab(&self, nombre: &str) -> Option<&str> {
        self.cabeceras.iter().find(|(k, _)| k.eq_ignore_ascii_case(nombre)).map(|(_, v)| v.as_str())
    }
}

/// Los navegadores marcan de donde viene la peticion; las herramientas locales no mandan la cabecera (`same_site`).
pub(crate) fn same_site(p: &Peticion) -> bool {
    matches!(p.cab("sec-fetch-site").unwrap_or("none"), "same-origin" | "none")
}

pub struct Respuesta {
    pub codigo: u16,
    pub tipo: &'static str,
    pub cuerpo: Vec<u8>,
    pub cookie: Option<String>,
    /// Cabeceras propias de esta respuesta (ETag, Content-Encoding...).
    pub extra: Vec<(&'static str, String)>,
    /// Un trozo de un archivo grande que se envia sin cargarlo en memoria: `(ruta, desde, largo)`. Con esto, `cuerpo` va vacio.
    pub archivo: Option<(PathBuf, u64, u64)>,
}

pub(crate) fn vacio(codigo: u16) -> Respuesta {
    Respuesta { codigo, tipo: "text/plain; charset=utf-8", cuerpo: Vec::new(), cookie: None, extra: Vec::new(), archivo: None }
}

pub(crate) fn json_con(codigo: u16, v: &Value, cookie: Option<String>) -> Respuesta {
    Respuesta { codigo, tipo: "application/json", cuerpo: serde_json::to_vec(v).unwrap_or_default(), cookie, extra: Vec::new(), archivo: None }
}

/// Pregunta a Google por un token de «Iniciar sesion con Google»: 400 y similares = falso; sin red = aviso aparte.
pub type ConsultaGoogle = Box<dyn Fn(&str) -> Result<Value, google::Consulta> + Send + Sync>;

pub fn consultar_google_real(credencial: &str) -> Result<Value, google::Consulta> {
    match ureq::get("https://oauth2.googleapis.com/tokeninfo").query("id_token", credencial).timeout(Duration::from_secs(10)).call() {
        Ok(r) => serde_json::from_reader(r.into_reader()).map_err(|e| google::Consulta::SinRed(e.to_string())),
        Err(ureq::Error::Status(_, _)) => Err(google::Consulta::Rechazado),
        Err(e) => Err(google::Consulta::SinRed(e.to_string())),
    }
}

/// Todo lo que el servidor necesita entre peticiones.
pub struct Estado {
    pub datos: Datos,
    pub version: String,
    /// Direccion de este ordenador en la red de casa (para aceptar `Host: 192.168.x.x:puerto`), si se conoce.
    pub lan_ip: Option<String>,
    pub limite: Mutex<LimiteNuevos>,
    pub consultar: ConsultaGoogle,
    /// Carpeta con `index.html`, `hoja.png`, `logo.svg`, `manifest.json` e `inter.woff2` (lo unico que se sirve como archivo).
    pub carpeta_web: Option<PathBuf>,
    /// Los mismos archivos, dentro del programa (`brota-app`). Si esta, manda sobre la carpeta.
    pub incluidos: Option<fn(&str) -> Option<&'static [u8]>>,
    /// Alguien espera lo que la pagina guardo en el navegador (`traspaso`). Casi siempre, nadie.
    pub traspaso: Mutex<Option<crate::traspaso::Espera>>,
    /// La nota de Obsidian (`NOTA` de `server.py`). De fabrica, dentro de la carpeta de datos, como en desarrollo:
    /// quien arranque Brota instalado tiene que poner la real.
    pub nota: PathBuf,
    /// Pide una direccion de internet (se cambia en las pruebas: nada sale a la red).
    pub obtener: Obtener,
    /// Ejecuta yt-dlp (se cambia en las pruebas).
    pub ytdlp: EjecutarYtdlp,
    /// Como `obtener`, para direcciones que vienen en la peticion: nunca se conecta a tu red.
    pub obtener_publico: Obtener,
    /// Las direcciones IP de un nombre (se cambia en las pruebas).
    pub resolver: Box<dyn Fn(&str) -> Option<Vec<std::net::IpAddr>> + Send + Sync>,
    /// Pide un trozo de video o de sonido para el reproductor (se cambia en las pruebas).
    pub trozo: Box<dyn Fn(&str) -> Result<Vec<u8>, stream::FalloTrozo> + Send + Sync>,
    /// Un candado por video y calidad: una sola extraccion a la vez.
    pub(crate) extrayendo: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    /// Abre (`true`) o cierra (`false`) Brota a la red de casa y devuelve su direccion (vacia si esta cerrado). Lo conecta quien arranca el servidor.
    pub poner_red: Box<dyn Fn(bool) -> std::io::Result<String> + Send + Sync>,
    /// La direccion en la red de casa si esta abierta; vacia si no.
    pub direccion_red: Box<dyn Fn() -> String + Send + Sync>,
    /// Baja la yt-dlp fijada en segundo plano (sin esperar).
    pub bajar_ytdlp: Box<dyn Fn() + Send + Sync>,
    /// `windows`, `linux` u otro: decide que archivo de la version nueva toca (`exe` o `targz`).
    pub sistema: &'static str,
    pub(crate) cache: Mutex<HashMap<String, (i64, Value)>>,
    pub(crate) trabajos: Mutex<HashMap<String, Value>>,
    /// (idioma, video) -> `None` mientras se pide el titulo traducido, "" si no llego, o el titulo (`TITULOS`).
    pub(crate) titulos: Mutex<HashMap<(String, String), Option<Value>>>,
    /// Peticiones de titulos en marcha (como mucho 4).
    pub(crate) traduciendo: (Mutex<usize>, Condvar),
    pub(crate) resumenes: Mutex<HashMap<String, (std::time::SystemTime, Value)>>,
    /// «Buscar actualizaciones»: como va, y que programa se cambia.
    pub act: crate::actualizar::Marcha,
    /// Cuando se vio a cada persona por ultima vez (`SEEN`): «en linea».
    pub(crate) vistos: Mutex<HashMap<String, i64>>,
    /// Quien escribe en cada conversacion (`TYPING`): conversacion -> persona -> cuando.
    pub(crate) escribiendo: Mutex<HashMap<String, HashMap<String, i64>>>,
    /// Hay FFmpeg en el PATH (miniaturas y conversion de videos subidos).
    pub ffmpeg: bool,
    /// Ejecuta FFmpeg con estos argumentos y un limite en segundos; `true` si acaba bien (se cambia en las pruebas).
    pub ejecutar_ffmpeg: Box<dyn Fn(&[String], u64) -> bool + Send + Sync>,
    /// Pausa entre videos al analizar un canal, en milisegundos (YouTube frena si se pide muy deprisa).
    pub pausa_analisis_ms: u64,
    /// Cuanto espera un invitado a que haya sitio para buscar antes de recibir «ocupado» (503), en milisegundos.
    pub espera_invitado_ms: u64,
    /// Cuantas busquedas de invitados hay en marcha (`GUEST_SEM`: seis a la vez).
    invitados: (Mutex<usize>, Condvar),
    /// `SUBIDAS`: archivo subido -> quien lo subio y como va (solo esa persona lo pone en su canal).
    pub(crate) subidas: Mutex<HashMap<String, Value>>,
    /// Quien lanza lo que va en segundo plano (analizar un canal, convertir un video). Lo conecta `escuchar`; sin el, no se lanza nada.
    pub(crate) segundo_plano: Mutex<Option<Box<dyn Fn(canales::Tarea) + Send + Sync>>>,
    golpes: Mutex<HashMap<String, Vec<i64>>>,
    pagina: Mutex<Option<Pagina>>,
}

/// Un sitio de invitado ocupado; se libera al soltarlo.
struct Sitio<'a>(&'a Estado);

impl Drop for Sitio<'_> {
    fn drop(&mut self) {
        let (cuantos, libre) = &self.0.invitados;
        *cuantos.lock().unwrap_or_else(|x| x.into_inner()) -= 1;
        libre.notify_one();
    }
}

/// `index.html` ya leida: el archivo, su version comprimida y su ETag; se rehace sola si el archivo cambia.
struct Pagina {
    cambio: std::time::SystemTime,
    crudo: Arc<Vec<u8>>,
    gz: Arc<Vec<u8>>,
    etag: String,
}

/// Lo unico que se sirve como archivo (nunca los datos): ruta -> (nombre del archivo, tipo).
const ESTATICOS: [(&str, &str, &str); 6] = [
    ("/", "index.html", "text/html; charset=utf-8"),
    ("/index.html", "index.html", "text/html; charset=utf-8"),
    ("/hoja.png", "hoja.png", "image/png"),
    ("/logo.svg", "logo.svg", "image/svg+xml"),
    ("/manifest.json", "manifest.json", "application/json"),
    ("/inter.woff2", "inter.woff2", "font/woff2"),
];

/// La direccion de este ordenador en la red de casa (conectar un socket UDP no envia nada).
pub fn ip_de_red() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("10.255.255.255:1").ok()?;
    let ip = s.local_addr().ok()?.ip();
    if ip.is_unspecified() || ip.is_loopback() { None } else { Some(ip.to_string()) }
}

impl Estado {
    pub fn nuevo(datos: Datos, version: &str) -> Estado {
        let (r1, r2) = (datos.raiz.clone(), datos.raiz.clone());
        let nota = datos.raiz.join("nota").join("Brota - lo que veo y me gusta.md");
        Estado {
            nota, datos, version: version.to_string(), lan_ip: None, limite: Mutex::new(LimiteNuevos::default()), consultar: Box::new(consultar_google_real),
            carpeta_web: None,
            incluidos: None,
            traspaso: Mutex::new(None),
            obtener: Box::new(web::obtener_real),
            obtener_publico: Box::new(video::obtener_publico),
            resolver: Box::new(video::resolver_real),
            trozo: Box::new(stream::trozo_real),
            extrayendo: Mutex::new(HashMap::new()),
            ytdlp: Box::new(move |a| web::ejecutar_ytdlp(&r1, a)),
            poner_red: Box::new(|_| Ok(String::new())),
            direccion_red: Box::new(String::new),
            bajar_ytdlp: Box::new(move || {
                let raiz = r2.clone();
                std::thread::spawn(move || {
                    // sin red: se prueba otro dia
                    if let Err(m) = ytdlp::bajar(&raiz, cfg!(windows), |u, t| ytdlp::descargar_http(u, t)) {
                        registro::registrar(&raiz, "bajar yt-dlp", "OSError", &m);
                    }
                });
            }),
            sistema: if cfg!(windows) { "windows" } else if cfg!(target_os = "linux") { "linux" } else { "otro" },
            cache: Mutex::new(HashMap::new()), trabajos: Mutex::new(HashMap::new()), resumenes: Mutex::new(HashMap::new()), act: Default::default(),
            titulos: Mutex::new(HashMap::new()), traduciendo: (Mutex::new(0), Condvar::new()),
            vistos: Mutex::new(HashMap::new()), escribiendo: Mutex::new(HashMap::new()),
            ffmpeg: canales::hay_ffmpeg(), ejecutar_ffmpeg: Box::new(canales::ejecutar_ffmpeg_real), pausa_analisis_ms: 400, espera_invitado_ms: 15_000, invitados: (Mutex::new(0), Condvar::new()),
            subidas: Mutex::new(HashMap::new()), segundo_plano: Mutex::new(None),
            golpes: Mutex::new(HashMap::new()), pagina: Mutex::new(None),
        }
    }

    /// Conecta quien ejecuta lo que va en segundo plano (`escuchar` lo hace solo; las pruebas ponen uno de mentira).
    pub fn con_segundo_plano(self, f: impl Fn(canales::Tarea) + Send + Sync + 'static) -> Estado {
        *self.segundo_plano.lock().unwrap_or_else(|x| x.into_inner()) = Some(Box::new(f));
        self
    }

    /// Lanza una tarea en segundo plano; `false` si nadie la puede ejecutar.
    pub(crate) fn lanzar(&self, t: canales::Tarea) -> bool {
        match self.segundo_plano.lock().unwrap_or_else(|x| x.into_inner()).as_ref() {
            Some(f) => {
                f(t);
                true
            }
            None => false,
        }
    }

    /// Dice dónde están los archivos de la web.
    pub fn con_web(mut self, carpeta: PathBuf) -> Estado {
        self.carpeta_web = Some(carpeta);
        self
    }

    /// Averigua la direccion de red de este ordenador para aceptar `Host: 192.168.x.x:puerto`.
    pub fn con_red(mut self) -> Estado {
        self.lan_ip = ip_de_red();
        self
    }

    /// Tope por invitado y minuto (como `guest_cupo` de Python): `false` = se pasó, contestar 429.
    fn cupo(&self, ip: &str, tope: usize, ahora_ms: i64) -> bool {
        let mut g = self.golpes.lock().unwrap_or_else(|x| x.into_inner());
        let mut h: Vec<i64> = g.get(ip).map(|v| v.iter().copied().filter(|t| ahora_ms - t < 60_000).collect()).unwrap_or_default();
        if h.len() >= tope {
            g.insert(ip.to_string(), h);
            return false;
        }
        h.push(ahora_ms);
        g.insert(ip.to_string(), h);
        if g.len() > 2000 { // no crece sin fin
            g.retain(|_, v| v.last().is_some_and(|t| ahora_ms - t < 60_000));
        }
        true
    }

    /// `index.html` con su ETag y comprimida en gzip, releida solo si el archivo cambia.
    fn pagina(&self) -> Option<(Arc<Vec<u8>>, Arc<Vec<u8>>, String)> {
        let ruta = self.carpeta_web.as_ref()?.join("index.html");
        let dentro = self.incluidos.and_then(|f| f("index.html"));
        let cambio = if dentro.is_some() { std::time::SystemTime::UNIX_EPOCH } else { std::fs::metadata(&ruta).ok()?.modified().ok()? };
        let mut c = self.pagina.lock().unwrap_or_else(|x| x.into_inner());
        if c.as_ref().map_or(true, |p| p.cambio != cambio) {
            let crudo = dentro.map_or_else(|| std::fs::read(&ruta), |b| Ok(b.to_vec())).ok()?;
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
            z.write_all(&crudo).ok()?;
            let gz = z.finish().ok()?;
            let hex: String = { use sha2::{Digest, Sha256}; Sha256::digest(&crudo) }.iter().take(10).map(|b| format!("{b:02x}")).collect();
            *c = Some(Pagina { cambio, crudo: Arc::new(crudo), gz: Arc::new(gz), etag: format!("\"{hex}\"") });
        }
        c.as_ref().map(|p| (p.crudo.clone(), p.gz.clone(), p.etag.clone()))
    }

    pub(crate) fn cfg(&self) -> Value {
        self.datos.leer("config.json", json!({})).unwrap_or_else(|_| json!({}))
    }

    /// Contra el «DNS rebinding»: solo se contesta a quien llama a Brota por su nombre.
    pub(crate) fn host_ok(&self, p: &Peticion) -> bool {
        let h = p.cab("host").unwrap_or("").to_lowercase();
        let port = p.puerto;
        if h == format!("localhost:{port}") || h == format!("127.0.0.1:{port}") || h == format!("[::1]:{port}") {
            return true;
        }
        if self.lan_ip.as_ref().is_some_and(|ip| h == format!("{ip}:{port}")) {
            return true;
        }
        self.cfg().get("hosts").and_then(|x| x.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(h.as_str())))
    }

    /// Uno de los sitios para invitados; se libera al soltarlo. `None` = sigue lleno tras esperar.
    fn sitio_invitado(&self) -> Option<Sitio<'_>> {
        let (cuantos, libre) = &self.invitados;
        let g = cuantos.lock().unwrap_or_else(|x| x.into_inner());
        let espera = Duration::from_millis(self.espera_invitado_ms);
        let (mut g, _) = libre.wait_timeout_while(g, espera, |n| *n >= INVITADOS_A_LA_VEZ).unwrap_or_else(|x| x.into_inner());
        if *g >= INVITADOS_A_LA_VEZ {
            return None;
        }
        *g += 1;
        Some(Sitio(self))
    }

    /// La web publica (HTTPS): `config.json` -> `web` (como `bool()` de Python).
    fn web(&self) -> bool {
        match self.cfg().get("web") {
            None | Some(Value::Null) | Some(Value::Bool(false)) => false,
            Some(Value::Number(n)) => n.to_string().trim_start_matches('-').trim_matches(|c| c == '0' || c == '.').len() > 0,
            Some(Value::String(t)) => !t.is_empty(),
            Some(Value::Array(a)) => !a.is_empty(),
            Some(Value::Object(o)) => !o.is_empty(),
            Some(Value::Bool(true)) => true,
        }
    }

    /// Invitado = cualquiera que no este en este ordenador (o la web publica).
    pub(crate) fn invitado(&self, p: &Peticion) -> bool {
        self.web() || !(p.ip == "127.0.0.1" || p.ip == "::1")
    }
}

/// La cookie `brota=<token>` (20 o mas letras, cifras, `-` o `_`), como en Python.
pub(crate) fn token(p: &Peticion) -> Option<String> {
    cuentas::token_de_cookie(p.cab("cookie").unwrap_or(""))
}

/// El `id` de `?id=...` (vacio = no hay).
fn consulta_id(p: &Peticion) -> Option<String> {
    web::consulta(&p.ruta).get("id").cloned()
}

fn ruta_sola(p: &Peticion) -> &str {
    p.ruta.split('?').next().unwrap_or("")
}

/// El corazon del servidor: una peticion entra, una respuesta sale. `ahora_ms` se pasa de fuera para poder probar el tiempo.
pub fn responder(e: &Estado, p: &Peticion, ahora_ms: i64) -> Respuesta {
    let ruta = ruta_sola(p);
    if matches!(p.metodo.as_str(), "GET" | "HEAD") {
        if let Some((_, nombre, tipo)) = ESTATICOS.iter().find(|(r, _, _)| *r == ruta) {
            return estatico(e, p, nombre, tipo);
        }
    }
    if !ruta.starts_with("/api/") {
        return vacio(404);
    }
    if p.metodo == "GET" && matches!(ruta, "/api/search" | "/api/video" | "/api/stream" | "/api/feed" | "/api/channel" | "/api/comments") && e.invitado(p) {
        // lo que va a YouTube: tope por invitado
        if !e.cupo(&p.ip, if ruta == "/api/stream" { 300 } else { 40 }, ahora_ms) {
            return vacio(429);
        }
    }
    // y solo unas pocas busquedas y fichas de invitados a la vez
    let _sitio = if p.metodo == "GET" && matches!(ruta, "/api/search" | "/api/video" | "/api/feed") && e.invitado(p) {
        match e.sitio_invitado() {
            Some(s) => Some(s),
            None => return vacio(503),
        }
    } else {
        None
    };
    if !e.host_ok(p) {
        return vacio(403);
    }
    match (p.metodo.as_str(), ruta) {
        ("GET" | "POST", "/api/traspaso") => crate::traspaso::responder(e, p),
        ("GET", "/api/config") => config(e, p),
        ("GET", "/api/feed") => feed::r_feed(e, p, ahora_ms),
        ("GET", "/api/titulos") => titulos::r_titulos(e, p),
        ("GET", "/api/copias") => utiles::r_copias(e, p, None, ahora_ms).unwrap_or_else(|err| fallo(e, p, &err)),
        ("GET", "/api/registro") => utiles::r_registro(e, p),
        ("GET", "/api/search") => buscar::r_search(e, p, ahora_ms).unwrap_or_else(|err| fallo(e, p, &err)),
        ("GET", "/api/video") => video::r_video(e, p, ahora_ms).unwrap_or_else(|err| fallo(e, p, &err)),
        ("GET", "/api/stream") => stream::r_stream(e, p, ahora_ms).unwrap_or_else(|err| fallo(e, p, &err)),
        ("GET", "/api/state") => estado_get(e, p, ahora_ms).unwrap_or_else(|err| fallo(e, p, &err)),
        ("GET", "/api/chat" | "/api/comunidad" | "/api/muro" | "/api/federado" | "/api/fed") => {
            let r = match ruta {
                "/api/chat" => social::chat_get(e, p, ahora_ms),
                "/api/comunidad" => social::comunidad(e, p, None, consulta_id(p).as_deref(), ahora_ms),
                "/api/muro" => social::muro(e, p, None, ahora_ms),
                "/api/federado" => social::r_federado(e),
                _ => social::r_fed(e, p, ahora_ms),
            };
            r.unwrap_or_else(|err| fallo(e, p, &err))
        }
        ("GET", "/api/suggest" | "/api/sponsor" | "/api/comments" | "/api/img" | "/api/channel" | "/api/canal") => {
            let r = match ruta {
                "/api/suggest" => lectura::r_suggest(e, p, ahora_ms),
                "/api/sponsor" => lectura::r_sponsor(e, p, ahora_ms),
                "/api/comments" => lectura::r_comments(e, p, ahora_ms),
                "/api/img" => lectura::r_img(e, p),
                "/api/channel" => lectura::r_channel(e, p, ahora_ms),
                _ => lectura::r_canal(e, p),
            };
            r.unwrap_or_else(|err| fallo(e, p, &err))
        }
        ("GET", "/api/admin" | "/api/canalb" | "/api/subida" | "/api/bvideo" | "/api/media") => {
            let r = match ruta {
                "/api/admin" => canales::r_admin(e, p, ahora_ms),
                "/api/canalb" => canales::canalb(e, p, None, consulta_id(p).as_deref(), ahora_ms),
                "/api/subida" => canales::r_subida(e, p, ahora_ms),
                "/api/bvideo" => canales::r_bvideo(e, p, ahora_ms),
                _ => canales::r_media(e, p, ahora_ms),
            };
            r.unwrap_or_else(|err| fallo(e, p, &err))
        }
        ("POST", "/api/state" | "/api/login" | "/api/perfil" | "/api/logout" | "/api/algoritmo" | "/api/red" | "/api/actualizar" | "/api/importar-subs" | "/api/ytdlp" | "/api/espera" | "/api/chat" | "/api/comunidad" | "/api/muro" | "/api/canalb" | "/api/registro/borrar" | "/api/fase" | "/api/copias") => post(e, p, ruta, ahora_ms),
        ("GET" | "POST", _) => vacio(404),
        ("PUT", _) => vacio(403), // solo `/api/subir` admite PUT, y lo atiende el socket (el video no cabe en memoria)
        _ => vacio(405),
    }
}

/// Un archivo de la lista de `ESTATICOS`. La pagina va con ETag (304 si no cambió) y en gzip si el navegador lo acepta.
fn estatico(e: &Estado, p: &Peticion, nombre: &str, tipo: &'static str) -> Respuesta {
    let cabeza = p.metodo == "HEAD";
    if nombre == "index.html" {
        let Some((crudo, gz, etag)) = e.pagina() else { return vacio(404) };
        if p.cab("if-none-match") == Some(etag.as_str()) {
            return Respuesta { codigo: 304, extra: vec![("ETag", etag)], ..vacio(304) };
        }
        let usar = p.cab("accept-encoding").unwrap_or("").to_lowercase().contains("gzip");
        let mut extra = vec![("ETag", etag), ("Vary", "Accept-Encoding".to_string())];
        if usar {
            extra.push(("Content-Encoding", "gzip".to_string()));
        }
        let cuerpo = if cabeza { Vec::new() } else if usar { gz.to_vec() } else { crudo.to_vec() };
        return Respuesta { codigo: 200, tipo, cuerpo, cookie: None, extra, archivo: None };
    }
    let Some(carpeta) = e.carpeta_web.as_ref() else { return vacio(404) };
    match e.incluidos.and_then(|f| f(nombre)).map_or_else(|| std::fs::read(carpeta.join(nombre)), |b| Ok(b.to_vec())) {
        Ok(b) => Respuesta { codigo: 200, tipo, cuerpo: if cabeza { Vec::new() } else { b }, cookie: None, extra: Vec::new(), archivo: None },
        Err(_) => vacio(404),
    }
}

fn config(e: &Estado, p: &Peticion) -> Respuesta {
    let tk = token(p);
    let me = match cuentas::quien(&e.datos, tk.as_deref()) {
        Ok(m) => m,
        Err(err) => return fallo(e, p, &Error::Disco(err)),
    };
    let admin = me.as_ref().is_some_and(|u| google::es_admin(&e.datos, u).unwrap_or(false));
    let invitado = e.invitado(p);
    let google_id = e.cfg().get("google_client_id").cloned().unwrap_or_else(|| json!(""));
    json_con(
        200,
        &json!({"google": google_id, "me": me, "admin": admin, "guest": invitado, "ffmpeg": e.ffmpeg, "version": e.version, "registro": !invitado,
                "ytdlp": if invitado { Value::Null } else { utiles::ytdlp_info(e) },
                "nota": if invitado { Value::Null } else { json!({"ruta": e.nota.to_string_lossy(), "carpeta": e.nota.parent().is_some_and(|c| c.is_dir())}) },
                "red": if invitado { String::new() } else { (e.direccion_red)() }}),
        None,
    )
}

/// Lo que carga la pagina al abrir. Cada cuenta de Google tiene lo suyo; un perfil de solo nombre usa lo del dueño,
/// y un invitado sin cuenta no ve los datos de nadie.
fn estado_get(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let u = social::yo(e, p, ahora_ms)?.filter(|u| u.get("anon") != Some(&Value::Bool(true)));
    let sub = u.as_ref().and_then(|u| u.get("sub")).and_then(|s| s.as_str());
    let s = if sub.is_none() && e.invitado(p) {
        estado::vacio()
    } else {
        estado::cargar(&e.datos, sub, sub.is_none() && e.nota.is_file()).map_err(Error::Disco)?
    };
    Ok(json_con(200, &Value::Object(s), None))
}

fn estado_post(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64) -> Result<Respuesta, Error> {
    let trae_blocked = s.get("blocked").is_some();
    let s = guardar::recortar(s).map_err(Error::Disco)?;
    let u = social::yo(e, p, ahora_ms)?.filter(|u| u.get("anon") != Some(&Value::Bool(true)));
    let sub = u.as_ref().and_then(|u| u.get("sub")).and_then(|s| s.as_str());
    if sub.is_none() && e.invitado(p) {
        return Ok(json_con(200, &json!({"ok": false}), None)); // un invitado sin cuenta guarda en su navegador, nunca aqui
    }
    let nombre = sub.map_or_else(|| "datos.json".to_string(), estado::archivo_de_usuario);
    // la nota de Obsidian es solo la del dueno del equipo
    let nota = |s: &_| if sub.is_none() { guardar::escribir_nota(&e.nota, s) } else { Ok(()) };
    Ok(match estado::guardar_de_pagina(&e.datos, &nombre, s, trae_blocked, nota).map_err(Error::Disco)? {
        Some(rev) => json_con(200, &json!({"ok": true, "rev": rev}), None),
        None => json_con(409, &json!({"ok": false, "stale": true}), None), // otra ventana guardo despues
    })
}

fn fallo(e: &Estado, p: &Peticion, err: &Error) -> Respuesta {
    match err {
        Error::Aviso(m) => json_con(400, &json!({"error": m}), None),
        Error::Disco(x) => {
            let donde = if p.metodo == "POST" { "peticion POST" } else { "peticion GET" };
            registro::registrar(&e.datos.raiz, donde, registro::de_disco(x), &x.to_string());
            let m = if e.invitado(p) { "Algo ha fallado. Prueba otra vez.".to_string() } else { x.to_string() }; // a un invitado, sin rutas ni detalles del equipo
            json_con(500, &json!({"error": m}), None)
        }
    }
}

fn post(e: &Estado, p: &Peticion, ruta: &str, ahora_ms: i64) -> Respuesta {
    // obliga al navegador a preguntar antes (preflight): otra web no puede escribir aqui
    let tipo = p.cab("content-type").unwrap_or("").split(';').next().unwrap_or("").trim().to_lowercase();
    if tipo != "application/json" {
        return vacio(415);
    }
    let n: i64 = match p.cab("content-length") {
        None => 0,
        Some(x) => x.trim().parse().unwrap_or(-1),
    };
    if n < 0 || n as usize > MAX_CUERPO || p.cuerpo.len() > MAX_CUERPO {
        return vacio(413);
    }
    let s: Value = if p.cuerpo.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&p.cuerpo) {
            Ok(v) => v,
            Err(_) => return vacio(400),
        }
    };
    if !s.is_object() {
        return vacio(400);
    }
    if matches!(ruta, "/api/comunidad" | "/api/chat" | "/api/muro") && e.invitado(p) && !e.cupo(&format!("w:{}", p.ip), 60, ahora_ms) {
        // escribir tiene tope: nadie llena el disco de otro
        return json_con(429, &json!({"error": "Vas muy deprisa. Espera un minuto."}), None);
    }
    let https = e.web();
    let tk = token(p);
    if ruta == "/api/state" {
        // si algo falla, la pagina recibe un error y avisa, en vez de perder el guardado sin saberlo
        return estado_post(e, p, &s, ahora_ms).unwrap_or_else(|err| {
            let tipo = match &err {
                Error::Disco(x) => registro::de_disco(x),
                Error::Aviso(_) => "ValueError",
            };
            registro::registrar(&e.datos.raiz, "guardar estado", tipo, &err.to_string());
            json_con(500, &json!({"error": "No he podido guardar. Prueba otra vez."}), None)
        });
    }
    let r = match ruta {
        "/api/fase" => Ok(utiles::r_fase(e, p, &s)),
        "/api/copias" => utiles::r_copias(e, p, Some(&s), ahora_ms),
        "/api/registro/borrar" => utiles::r_registro_borrar(e, p),
        "/api/login" => login(e, p, &s, ahora_ms, https),
        "/api/perfil" => perfil(e, p, &s, tk.as_deref(), ahora_ms, https),
        "/api/logout" => cerrar(e, p, tk.as_deref()),
        "/api/algoritmo" => utiles::r_algoritmo(e, p, &s, ahora_ms),
        "/api/red" => utiles::r_red(e, p, &s),
        "/api/actualizar" => crate::actualizar::r_actualizar(e, p, &s, ahora_ms),
        "/api/importar-subs" => utiles::r_importar_subs(e, p, &s),
        "/api/ytdlp" => utiles::r_ytdlp(e, p, &s),
        "/api/espera" => utiles::r_espera(e, p, &s, ahora_ms),
        "/api/chat" => social::chat_post(e, p, &s, ahora_ms).inspect_err(|err| {
            if let Error::Disco(x) = err {
                registro::registrar(&e.datos.raiz, "mensaje de chat", registro::de_disco(x), &x.to_string());
            }
        }),
        "/api/comunidad" => social::comunidad(e, p, Some(&s), None, ahora_ms),
        "/api/muro" => social::muro(e, p, Some(&s), ahora_ms),
        "/api/canalb" => canales::canalb(e, p, Some(&s), None, ahora_ms),
        _ => Ok(vacio(404)),
    };
    r.unwrap_or_else(|err| fallo(e, p, &err))
}

fn login(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64, https: bool) -> Result<Respuesta, Error> {
    let credencial = match s.get("credential") {
        None => String::new(),
        Some(Value::String(c)) => c.clone(),
        Some(otro) => otro.to_string(),
    };
    let (u, admin, cookie) = google::entrar(&e.datos, &credencial, &p.ip, ahora_ms, https, |c| (e.consultar)(c))?;
    Ok(json_con(200, &json!({"me": u, "admin": admin}), Some(cookie)))
}

fn perfil(e: &Estado, p: &Peticion, s: &Value, tk: Option<&str>, ahora_ms: i64, https: bool) -> Result<Respuesta, Error> {
    let d = &e.datos;
    if let Some(f) = s.get("foto") {
        let foto = match f {
            Value::String(t) => t.clone(),
            Value::Null | Value::Bool(false) => String::new(),
            otro => otro.to_string(),
        };
        return Ok(json_con(200, &json!({"me": medios::poner_foto(d, tk, &foto)?}), None));
    }
    if s.get("clave").is_some_and(|c| c.is_object()) {
        return Ok(json_con(200, &json!({"me": medios::poner_clave(d, tk, &s["clave"], ahora_ms)?}), None));
    }
    if s.get("mensajes").is_some_and(|m| m.is_object()) {
        return Ok(json_con(200, &json!({"me": cuentas::poner_mensajes(d, tk, &s["mensajes"])?}), None));
    }
    if let Some(n) = s.get("nota") {
        let nota = match n {
            Value::String(t) => t.clone(),
            Value::Null => "None".to_string(),
            otro => otro.to_string(),
        };
        return Ok(json_con(200, &json!({"me": cuentas::poner_nota(d, tk, &nota, ahora_ms)?}), None));
    }
    let nombre = match s.get("name") {
        None => String::new(),
        Some(Value::String(t)) => t.clone(),
        Some(otro) => otro.to_string(),
    };
    let mut lim = e.limite.lock().unwrap_or_else(|x| x.into_inner());
    let mio = s.get("mio").and_then(Value::as_bool);
    Ok(match cuentas::guardar_perfil(d, tk, &nombre, mio, e.invitado(p), &p.ip, ahora_ms, &mut lim, https)? {
        Some(pf) => json_con(200, &json!({"me": pf.usuario}), pf.cookie),
        None => json_con(200, &json!({"existe": true}), None), // sin sesion ni datos del perfil
    })
}

fn cerrar(e: &Estado, p: &Peticion, tk: Option<&str>) -> Result<Respuesta, Error> {
    let cookie = cuentas::cerrar_sesion(&e.datos, tk, &p.ip)?;
    Ok(json_con(200, &json!({"ok": true}), Some(cookie)))
}

// ---------- el socket ----------

/// Un servidor en marcha. `parar` lo cierra; cada peticion va en su hilo (Google puede tardar hasta 10 s).
pub struct Servidor {
    srv: Arc<tiny_http::Server>,
    pub puerto: u16,
    hilo: std::thread::JoinHandle<()>,
}

impl Servidor {
    pub fn parar(&self) {
        self.srv.unblock();
    }

    /// Como `parar`, pero ademas suelta el puerto antes de volver.
    pub fn cerrar(self) {
        let Servidor { srv, puerto, hilo } = self;
        srv.unblock();
        let _ = hilo.join();
        let en_todas = srv.server_addr().to_ip().is_some_and(|a| a.ip().is_unspecified());
        drop(srv);
        if en_todas {
            // tiny_http se despierta a si mismo llamando a 0.0.0.0, que en Windows falla y dejaria el puerto abierto
            let _ = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], puerto).into(), Duration::from_secs(1));
        }
    }
}

fn ahora_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn cabecera(k: &str, v: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap_or_else(|_| tiny_http::Header::from_bytes(&b"X-Brota"[..], &b"1"[..]).unwrap())
}

fn atender(e: &Estado, mut rq: tiny_http::Request, puerto: u16) {
    let cabeceras: Vec<(String, String)> = rq.headers().iter().map(|h| (h.field.to_string(), h.value.to_string())).collect();
    let largo = rq.body_length().unwrap_or(0);
    let subiendo = rq.method().as_str().eq_ignore_ascii_case("PUT") && rq.url().split('?').next() == Some("/api/subir");
    let mut cuerpo = Vec::new();
    if largo <= MAX_CUERPO && !subiendo {
        let _ = rq.as_reader().take(MAX_CUERPO as u64 + 1).read_to_end(&mut cuerpo);
    }
    let p = Peticion {
        metodo: rq.method().as_str().to_uppercase(),
        ruta: rq.url().to_string(),
        cabeceras,
        cuerpo,
        ip: rq.remote_addr().map(|a| a.ip().to_string()).unwrap_or_default(),
        puerto,
    };
    let r = if subiendo {
        // el video va tal cual y no cabe en memoria: se guarda en disco a medida que llega
        let n = rq.body_length().map(|x| x as u64);
        canales::subir(e, &p, rq.as_reader(), n, ahora_ms())
    } else if largo > MAX_CUERPO {
        vacio(413)
    } else {
        responder(e, &p, ahora_ms())
    };
    let mut cabeceras = vec![cabecera("Content-Type", r.tipo)];
    for (k, v) in &r.extra {
        cabeceras.push(cabecera(k, v));
    }
    cabeceras.push(cabecera("Cache-Control", "no-cache")); // que el navegador coja siempre la ultima version
    cabeceras.push(cabecera("X-Content-Type-Options", "nosniff"));
    cabeceras.push(cabecera("Content-Security-Policy", "frame-ancestors 'self'"));
    if let Some(c) = &r.cookie {
        cabeceras.push(cabecera("Set-Cookie", c));
    }
    let trozo = r.archivo.as_ref().and_then(|(ruta, desde, largo)| {
        let mut f = std::fs::File::open(ruta).ok()?;
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(*desde)).ok()?;
        Some((f.take(*largo), *largo))
    });
    if let Some((lector, n)) = trozo {
        let resp = tiny_http::Response::new(tiny_http::StatusCode(r.codigo), cabeceras, lector, Some(n as usize), None);
        let _ = rq.respond(resp.with_chunked_threshold(usize::MAX));
    } else {
        let n = r.cuerpo.len();
        let resp = tiny_http::Response::new(tiny_http::StatusCode(r.codigo), cabeceras, std::io::Cursor::new(r.cuerpo), Some(n), None);
        let _ = rq.respond(resp.with_chunked_threshold(usize::MAX)); // con Content-Length, como Python

    }
}

/// Abre el servidor en `direccion` (por ejemplo `127.0.0.1:8092`; con puerto 0 el sistema elige uno).
pub fn escuchar(estado: Arc<Estado>, direccion: &str) -> std::io::Result<Servidor> {
    let srv = tiny_http::Server::http(direccion).map_err(|e| std::io::Error::new(std::io::ErrorKind::AddrInUse, e.to_string()))?;
    let puerto = srv.server_addr().to_ip().map_or(0, |a| a.port());
    let srv = Arc::new(srv);
    let bucle = srv.clone();
    {
        // lo que va en segundo plano necesita el estado compartido: se conecta aqui, sin dar la vuelta al Arc
        let debil = Arc::downgrade(&estado);
        *estado.segundo_plano.lock().unwrap_or_else(|x| x.into_inner()) = Some(Box::new(move |t| {
            if let Some(e) = debil.upgrade() {
                std::thread::spawn(move || canales::ejecutar(&e, t));
            }
        }));
    }
    let hilo = std::thread::spawn(move || {
        for rq in bucle.incoming_requests() {
            let e = estado.clone();
            std::thread::spawn(move || atender(&e, rq, puerto));
        }
    });
    Ok(Servidor { srv, puerto, hilo })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ID: &str = "cliente-123.apps.googleusercontent.com";

    fn estado(consulta: ConsultaGoogle) -> (tempfile::TempDir, Estado) {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        d.guardar("config.json", &json!({"google_client_id": ID, "admins": ["ana@example.com"]})).unwrap();
        let mut e = Estado::nuevo(d, "4.0.0-test");
        e.consultar = consulta;
        (t, e)
    }
    fn sin_google() -> ConsultaGoogle {
        Box::new(|_| Err(google::Consulta::Rechazado))
    }
    fn pet(metodo: &str, ruta: &str, cuerpo: &str, cookie: Option<&str>) -> Peticion {
        let mut c = vec![("Host".into(), "127.0.0.1:8092".into()), ("Content-Type".into(), "application/json".into()), ("Content-Length".into(), cuerpo.len().to_string())];
        if let Some(k) = cookie {
            c.push(("Cookie".into(), k.into()));
        }
        Peticion { metodo: metodo.into(), ruta: ruta.into(), cabeceras: c, cuerpo: cuerpo.as_bytes().to_vec(), ip: "127.0.0.1".into(), puerto: 8092 }
    }
    fn cuerpo(r: &Respuesta) -> Value {
        serde_json::from_slice(&r.cuerpo).unwrap()
    }
    fn solo_cookie(c: &str) -> String {
        c.split(';').next().unwrap().to_string()
    }

    #[test]
    fn host_raro_se_rechaza() {
        let (_t, e) = estado(sin_google());
        let mut p = pet("GET", "/api/config", "", None);
        p.cabeceras[0].1 = "evil.com:8092".into();
        assert_eq!(responder(&e, &p, 1).codigo, 403);
    }

    #[test]
    fn config_sin_sesion() {
        let (_t, e) = estado(sin_google());
        let r = responder(&e, &pet("GET", "/api/config", "", None), 1);
        assert_eq!(r.codigo, 200);
        let v = cuerpo(&r);
        assert_eq!(v["google"], ID);
        assert_eq!(v["me"], Value::Null);
        assert_eq!(v["admin"], false);
        assert_eq!(v["guest"], false);
        assert_eq!(v["version"], "4.0.0-test");
    }

    #[test]
    fn otro_ordenador_es_invitado() {
        let (_t, e) = estado(sin_google());
        let mut p = pet("GET", "/api/config", "", None);
        p.ip = "192.168.1.9".into();
        p.cabeceras[0].1 = "localhost:8092".into();
        assert_eq!(cuerpo(&responder(&e, &p, 1))["guest"], true);
    }

    #[test]
    fn post_pide_json() {
        let (_t, e) = estado(sin_google());
        let mut p = pet("POST", "/api/logout", "{}", None);
        p.cabeceras[1].1 = "text/plain".into();
        assert_eq!(responder(&e, &p, 1).codigo, 415);
        assert_eq!(responder(&e, &pet("POST", "/api/logout", "no es json", None), 1).codigo, 400);
        assert_eq!(responder(&e, &pet("POST", "/api/logout", "[1]", None), 1).codigo, 400);
        let mut g = pet("POST", "/api/logout", "{}", None);
        g.cabeceras[2].1 = "99999999".into();
        assert_eq!(responder(&e, &g, 1).codigo, 413);
    }

    #[test]
    fn perfil_sesion_y_cierre() {
        let (_t, e) = estado(sin_google());
        let r = responder(&e, &pet("POST", "/api/perfil", r#"{"name":"  Noé  "}"#, None), 1000);
        assert_eq!(r.codigo, 200);
        assert_eq!(cuerpo(&r)["me"]["name"], "Noé");
        let ck = solo_cookie(r.cookie.as_deref().expect("cookie nueva"));
        let v = cuerpo(&responder(&e, &pet("GET", "/api/config", "", Some(&ck)), 2000));
        assert_eq!(v["me"]["name"], "Noé");
        // con sesion, cambiar el nombre no abre otra sesion
        let r2 = responder(&e, &pet("POST", "/api/perfil", r#"{"name":"Nuevo"}"#, Some(&ck)), 3000);
        assert!(r2.cookie.is_none());
        assert_eq!(cuerpo(&r2)["me"]["name"], "Nuevo");
        let out = responder(&e, &pet("POST", "/api/logout", "{}", Some(&ck)), 4000);
        assert_eq!(cuerpo(&out)["ok"], true);
        assert!(out.cookie.unwrap().contains("Max-Age=0"));
        assert_eq!(cuerpo(&responder(&e, &pet("GET", "/api/config", "", Some(&ck)), 5000))["me"], Value::Null);
    }

    #[test]
    fn perfil_sin_nombre_avisa() {
        let (_t, e) = estado(sin_google());
        let r = responder(&e, &pet("POST", "/api/perfil", "{}", None), 1);
        assert_eq!(r.codigo, 400);
        assert_eq!(cuerpo(&r)["error"], "Escribe tu nombre");
    }

    #[test]
    fn login_con_google_falso_y_bueno() {
        let (_t, e) = estado(sin_google());
        let r = responder(&e, &pet("POST", "/api/login", r#"{"credential":"x"}"#, None), 1);
        assert_eq!(r.codigo, 400);
        assert_eq!(cuerpo(&r)["error"], "token de Google no válido");
        let bueno: ConsultaGoogle = Box::new(|_| {
            Ok(json!({"aud": ID, "iss": "https://accounts.google.com", "email_verified": "true", "exp": "1800003600",
                      "sub": "1010", "email": "Ana@Example.com", "name": "Ana", "picture": "https://x/y.jpg"}))
        });
        let (_t2, e2) = estado(bueno);
        let r = responder(&e2, &pet("POST", "/api/login", r#"{"credential":"ok"}"#, None), 1_800_000_000_000);
        assert_eq!(r.codigo, 200);
        let v = cuerpo(&r);
        assert_eq!(v["me"]["sub"], "1010");
        assert_eq!(v["admin"], true);
        assert!(r.cookie.unwrap().starts_with("brota="));
    }

    #[test]
    fn rutas_desconocidas() {
        let (_t, e) = estado(sin_google());
        assert_eq!(responder(&e, &pet("GET", "/api/nada", "", None), 1).codigo, 404);
        assert_eq!(responder(&e, &pet("DELETE", "/api/config", "", None), 1).codigo, 405);
        assert_eq!(responder(&e, &pet("GET", "/otra", "", None), 1).codigo, 404);
    }

    #[test]
    fn por_el_socket_de_verdad() {
        let (_t, e) = estado(sin_google());
        let s = escuchar(Arc::new(e), "127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/api/config", s.puerto);
        let r = ureq::get(&url).call().unwrap();
        assert_eq!(r.status(), 200);
        assert_eq!(r.header("X-Content-Type-Options"), Some("nosniff"));
        let v: Value = serde_json::from_reader(r.into_reader()).unwrap();
        assert_eq!(v["google"], ID);
        let m = ureq::post(&format!("http://127.0.0.1:{}/api/perfil", s.puerto)).set("Content-Type", "application/json").send_string(r#"{"name":"Ana"}"#).unwrap();
        assert!(m.header("Set-Cookie").unwrap().starts_with("brota="));
        s.parar();
    }

    fn con_web(texto: &str) -> (tempfile::TempDir, tempfile::TempDir, Estado) {
        let (t, e) = estado(sin_google());
        let w = tempfile::tempdir().unwrap();
        std::fs::write(w.path().join("index.html"), texto).unwrap();
        std::fs::write(w.path().join("logo.svg"), "<svg/>").unwrap();
        std::fs::write(w.path().join("secreto.txt"), "no").unwrap();
        let e = e.con_web(w.path().to_path_buf());
        (t, w, e)
    }

    #[test]
    fn sirve_la_pagina_y_los_archivos_de_la_lista() {
        let (_t, _w, e) = con_web("<html>hola</html>");
        for ruta in ["/", "/index.html"] {
            let r = responder(&e, &pet("GET", ruta, "", None), 0);
            assert_eq!((r.codigo, r.tipo), (200, "text/html; charset=utf-8"));
            assert_eq!(r.cuerpo, b"<html>hola</html>");
        }
        let r = responder(&e, &pet("GET", "/logo.svg", "", None), 0);
        assert_eq!((r.codigo, r.tipo), (200, "image/svg+xml"));
        // lo que existe en la carpeta pero no esta en la lista, no se sirve; ni subir de carpeta
        for ruta in ["/secreto.txt", "/../config.json", "/hoja.png", "/api"] {
            assert_eq!(responder(&e, &pet("GET", ruta, "", None), 0).codigo, 404, "{ruta}");
        }
        let h = responder(&e, &pet("HEAD", "/", "", None), 0);
        assert_eq!(h.codigo, 200);
        assert!(h.cuerpo.is_empty());
    }

    #[test]
    fn la_pagina_va_en_gzip_y_con_etag() {
        let (_t, _w, e) = con_web(&"<p>hola</p>".repeat(200));
        let mut p = pet("GET", "/", "", None);
        let r = responder(&e, &p, 0);
        let etag = r.extra.iter().find(|(k, _)| *k == "ETag").unwrap().1.clone();
        assert!(!r.extra.iter().any(|(k, _)| *k == "Content-Encoding"));
        p.cabeceras.push(("Accept-Encoding".into(), "gzip, deflate".into()));
        let z = responder(&e, &p, 0);
        assert!(z.extra.iter().any(|(k, v)| *k == "Content-Encoding" && v == "gzip"));
        assert!(z.cuerpo.len() < r.cuerpo.len());
        let mut sin = Vec::new();
        flate2::read::GzDecoder::new(&z.cuerpo[..]).read_to_end(&mut sin).unwrap();
        assert_eq!(sin, r.cuerpo);
        p.cabeceras.push(("If-None-Match".into(), etag));
        assert_eq!(responder(&e, &p, 0).codigo, 304);
    }

    #[test]
    fn un_invitado_tiene_tope_por_minuto() {
        let (_t, e) = estado(sin_google());
        let mut ajeno = pet("GET", "/api/search?q=a", "", None);
        ajeno.ip = "192.168.1.50".into();
        ajeno.cabeceras[0].1 = "127.0.0.1:8092".into();
        for i in 0..40 {
            assert_ne!(responder(&e, &ajeno, i).codigo, 429, "peticion {i}");
        }
        assert_eq!(responder(&e, &ajeno, 41).codigo, 429);
        // otro invitado no se ve afectado, y pasado el minuto se libera
        let mut otro = ajeno.clone_para_prueba();
        otro.ip = "192.168.1.51".into();
        assert_ne!(responder(&e, &otro, 42).codigo, 429);
        assert_ne!(responder(&e, &ajeno, 61_000).codigo, 429);
        // el dueño, desde su ordenador, no tiene tope
        let propio = pet("GET", "/api/search?q=a", "", None);
        for i in 0..100 {
            assert_ne!(responder(&e, &propio, i).codigo, 429);
        }
    }

    #[test]
    fn host_de_la_red_de_casa() {
        let (_t, mut e) = estado(sin_google());
        let mut p = pet("GET", "/api/config", "", None);
        p.ip = "192.168.1.50".into();
        p.cabeceras[0].1 = "192.168.1.20:8092".into();
        assert_eq!(responder(&e, &p, 0).codigo, 403); // sin conocer la direccion de red, se rechaza
        e.lan_ip = Some("192.168.1.20".into());
        let r = responder(&e, &p, 0);
        assert_eq!(r.codigo, 200);
        assert_eq!(cuerpo(&r)["guest"], true); // y entra como invitado
        p.cabeceras[0].1 = "192.168.1.99:8092".into(); // otra direccion distinta: no
        assert_eq!(responder(&e, &p, 0).codigo, 403);
    }
}
