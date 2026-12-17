//! Proxy local de trozos para el reproductor (T33, R1c-2).
//!
//! YouTube contesta 403 a las peticiones sin tope de rango (medido en el plan T33), y el motor de video
//! (libmpv) pide rangos abiertos. Este proxy escucha SOLO en 127.0.0.1, recibe la peticion del motor y la
//! convierte en peticiones a YouTube con rango acotado (1 MB), una detras de otra, sirviendo la respuesta de corrido.
//!
//! Seguridad (lista de Gate del CPO):
//! - solo loopback, y solo se atiende si la cabecera `Host` es 127.0.0.1 o localhost con nuestro puerto;
//! - solo se pide a los hosts de video de YouTube (`host_permitido`), nunca se siguen redirecciones;
//! - sin cookies, sin cuenta ni datos del usuario hacia fuera, User-Agent generico;
//! - si la direccion caduca (403) se vuelve a pedir una vez por peticion y, como mucho, 3 veces por pista;
//! - tope de conexiones a la vez y de tiempo de espera; al soltar el `Proxy` se cierra el servidor.
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Tamano de cada peticion a YouTube.
const TROZO: u64 = 1024 * 1024;
const MAX_CONEXIONES: usize = 8;
/// Cuantas veces se puede pedir una direccion nueva para una misma pista.
const MAX_RENOVACIONES: u32 = 3;

/// Da una direccion nueva para la misma pista (vuelve a preguntar a yt-dlp). `None` = no se pudo.
pub type Renovar = Arc<dyn Fn() -> Option<String> + Send + Sync>;
/// Excepcion SOLO para pruebas (YouTube simulado en 127.0.0.1). En produccion siempre dice que no.
pub type Permiso = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Solo `https://<algo>.googlevideo.com/...` o `youtube.com`: sin usuario, sin puerto, sin trucos.
pub fn host_permitido(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else { return false };
    let host = resto.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    if host.is_empty() || host.contains('@') || host.contains(':') || host.contains('\\') || url.chars().any(|c| c.is_control() || c == ' ') {
        return false;
    }
    ["googlevideo.com", "youtube.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

struct Entrada {
    url: String,
    renovar: Option<Renovar>,
    renovaciones: u32,
}

type Tabla = Arc<Mutex<HashMap<String, Entrada>>>;

pub struct Proxy {
    srv: Arc<tiny_http::Server>,
    puerto: u16,
    tabla: Tabla,
    permiso: Permiso,
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.srv.unblock();
    }
}

/// Mide la conexion bajando el primer trozo (1 MB) de una pista de YouTube. `None` si la direccion no esta permitida o falla.
pub fn medir_kbps(url: &str) -> Option<f64> {
    if !host_permitido(url) {
        return None;
    }
    let t = std::time::Instant::now();
    let r = pedir(url, 0, TROZO - 1).ok()?;
    crate::reproductor::kbps_de(r.datos.len() as u64, t.elapsed())
}

struct Trozo {
    datos: Vec<u8>,
    total: u64,
    tipo: String,
}

/// Regla unica de salida: la lista de hosts de YouTube, mas la excepcion de pruebas.
fn saliente_ok(url: &str, excepcion: &Permiso) -> bool {
    host_permitido(url) || excepcion(url)
}

fn cabecera(k: &str, v: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap_or_else(|_| tiny_http::Header::from_bytes(&b"X-Brota"[..], &b"1"[..]).unwrap())
}

/// Una peticion acotada a YouTube. `Err(codigo)`: el codigo HTTP que dio, o 0 si ni siquiera hubo respuesta.
fn pedir(url: &str, a: u64, b: u64) -> Result<Trozo, u16> {
    let agente = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(20)).build();
    let r = agente.get(url).set("Range", &format!("bytes={a}-{b}")).set("User-Agent", "Mozilla/5.0").call().map_err(|e| match e {
        ureq::Error::Status(c, _) => c,
        _ => 0,
    })?;
    if r.status() != 206 {
        return Err(502);
    }
    let total = r.header("Content-Range").and_then(|h| h.rsplit('/').next()).and_then(|t| t.trim().parse::<u64>().ok()).ok_or(502u16)?;
    if total == 0 || a >= total {
        return Err(502);
    }
    let tipo = r.header("Content-Type").unwrap_or("application/octet-stream").to_string();
    let mut datos = Vec::new();
    r.into_reader().take(b - a + 1).read_to_end(&mut datos).map_err(|_| 0u16)?;
    if datos.is_empty() {
        return Err(502);
    }
    Ok(Trozo { datos, total, tipo })
}

/// Pide un trozo; si la direccion caduco (403), pide una nueva (con tope) y lo intenta otra vez.
fn traer(tabla: &Tabla, permiso: &Permiso, token: &str, a: u64, b: u64) -> Result<Trozo, u16> {
    let url = tabla.lock().unwrap_or_else(|e| e.into_inner()).get(token).map(|e| e.url.clone()).ok_or(404u16)?;
    if !saliente_ok(&url, permiso) {
        return Err(403);
    }
    match pedir(&url, a, b) {
        Err(403) => {
            let renovar = {
                let mut t = tabla.lock().unwrap_or_else(|e| e.into_inner());
                let e = t.get_mut(token).ok_or(404u16)?;
                if e.renovaciones >= MAX_RENOVACIONES {
                    return Err(403);
                }
                e.renovaciones += 1;
                e.renovar.clone()
            };
            let nueva = renovar.and_then(|f| f()).ok_or(403u16)?;
            if !saliente_ok(&nueva, permiso) {
                return Err(403);
            }
            if let Some(e) = tabla.lock().unwrap_or_else(|e| e.into_inner()).get_mut(token) {
                e.url = nueva.clone();
            }
            pedir(&nueva, a, b)
        }
        otro => otro,
    }
}

/// Lo que sale hacia el motor: el primer trozo ya pedido y los siguientes bajo demanda.
struct Corrido {
    tabla: Tabla,
    permiso: Permiso,
    token: String,
    pos: u64,
    fin: u64, // incluido
    actual: Vec<u8>,
    desde: usize,
}

impl Read for Corrido {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.desde >= self.actual.len() {
            if self.pos > self.fin {
                return Ok(0);
            }
            let hasta = (self.pos + TROZO - 1).min(self.fin);
            let t = traer(&self.tabla, &self.permiso, &self.token, self.pos, hasta).map_err(|c| std::io::Error::other(format!("YouTube contesto {c}")))?;
            self.pos += t.datos.len() as u64;
            self.actual = t.datos;
            self.desde = 0;
        }
        let n = buf.len().min(self.actual.len() - self.desde);
        buf[..n].copy_from_slice(&self.actual[self.desde..self.desde + n]);
        self.desde += n;
        Ok(n)
    }
}

/// `bytes=a-b` o `bytes=a-`. Los rangos de sufijo (`bytes=-n`) no se usan y se rechazan.
fn parse_rango(h: &str) -> Option<(u64, Option<u64>)> {
    let r = h.trim().strip_prefix("bytes=")?;
    let (a, b) = r.split_once('-')?;
    let a: u64 = a.trim().parse().ok()?;
    let b = if b.trim().is_empty() { None } else { Some(b.trim().parse::<u64>().ok()?) };
    if b.is_some_and(|b| b < a) {
        return None;
    }
    Some((a, b))
}

fn cab_de<'a>(rq: &'a tiny_http::Request, nombre: &str) -> Option<&'a str> {
    rq.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(nombre)).map(|h| h.value.as_str())
}

fn contestar(rq: tiny_http::Request, codigo: u16) {
    let _ = rq.respond(tiny_http::Response::from_string("").with_status_code(tiny_http::StatusCode(codigo)));
}

fn atender(rq: tiny_http::Request, puerto: u16, tabla: Tabla, permiso: Permiso) {
    let host = cab_de(&rq, "host").unwrap_or("").to_ascii_lowercase();
    if host != format!("127.0.0.1:{puerto}") && host != format!("localhost:{puerto}") {
        return contestar(rq, 403);
    }
    let es_head = *rq.method() == tiny_http::Method::Head;
    if !es_head && *rq.method() != tiny_http::Method::Get {
        return contestar(rq, 405);
    }
    let ruta = rq.url().split('?').next().unwrap_or("").to_string();
    let token = match ruta.strip_prefix("/v/") {
        Some(t) if t.len() == 24 && t.bytes().all(|b| b.is_ascii_hexdigit()) => t.to_string(),
        _ => return contestar(rq, 404),
    };
    if !tabla.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&token) {
        return contestar(rq, 404);
    }
    let con_rango = cab_de(&rq, "range").map(str::to_string);
    let (a, b) = match &con_rango {
        None => (0, None),
        Some(h) => match parse_rango(h) {
            Some(r) => r,
            None => return contestar(rq, 416),
        },
    };
    let tope = if es_head { a } else { b.map_or(a + TROZO - 1, |b| b.min(a + TROZO - 1)) };
    let primero = match traer(&tabla, &permiso, &token, a, tope) {
        Ok(t) => t,
        Err(404) => return contestar(rq, 404),
        Err(416) => return contestar(rq, 416),
        Err(_) => return contestar(rq, 502),
    };
    let fin = b.map_or(primero.total - 1, |b| b.min(primero.total - 1));
    if a > fin {
        return contestar(rq, 416);
    }
    let largo = fin - a + 1;
    let mut cabs = vec![cabecera("Content-Type", &primero.tipo), cabecera("Accept-Ranges", "bytes")];
    let codigo = if con_rango.is_some() {
        cabs.push(cabecera("Content-Range", &format!("bytes {a}-{fin}/{}", primero.total)));
        206
    } else {
        200
    };
    if es_head {
        let mut r = tiny_http::Response::new(tiny_http::StatusCode(codigo), cabs, std::io::empty(), Some(0), None);
        r.add_header(cabecera("Content-Length", &largo.to_string()));
        let _ = rq.respond(r);
        return;
    }
    let mut corrido = Corrido { tabla, permiso, token, pos: a, fin, actual: Vec::new(), desde: 0 };
    // el primer trozo ya esta pedido: se recorta a lo que cubre el rango
    let sirve = primero.datos.len().min(largo as usize);
    corrido.actual = primero.datos[..sirve].to_vec();
    corrido.pos = a + sirve as u64;
    let _ = rq.respond(tiny_http::Response::new(tiny_http::StatusCode(codigo), cabs, corrido, Some(largo as usize), None));
}

impl Proxy {
    /// Arranca el proxy en `127.0.0.1` con un puerto libre. Solo sale a los hosts de `host_permitido`.
    pub fn arrancar() -> std::io::Result<Proxy> {
        Self::arrancar_interno(Arc::new(|_| false))
    }

    /// Como `arrancar`, con una excepcion extra: existe SOLO en las pruebas (YouTube simulado en 127.0.0.1).
    #[cfg(test)]
    fn arrancar_con(permiso: Permiso) -> std::io::Result<Proxy> {
        Self::arrancar_interno(permiso)
    }

    fn arrancar_interno(permiso: Permiso) -> std::io::Result<Proxy> {
        let srv = Arc::new(tiny_http::Server::http("127.0.0.1:0").map_err(|e| std::io::Error::new(std::io::ErrorKind::AddrInUse, e.to_string()))?);
        let puerto = srv.server_addr().to_ip().map(|a| a.port()).ok_or_else(|| std::io::Error::other("sin puerto"))?;
        let tabla: Tabla = Arc::new(Mutex::new(HashMap::new()));
        let activas = Arc::new(AtomicUsize::new(0));
        let (s, t, p) = (srv.clone(), tabla.clone(), permiso.clone());
        std::thread::spawn(move || {
            for rq in s.incoming_requests() {
                if activas.fetch_add(1, Ordering::SeqCst) >= MAX_CONEXIONES {
                    activas.fetch_sub(1, Ordering::SeqCst);
                    contestar(rq, 503);
                    continue;
                }
                let (t, p, activas) = (t.clone(), p.clone(), activas.clone());
                std::thread::spawn(move || {
                    atender(rq, puerto, t, p);
                    activas.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Proxy { srv, puerto, tabla, permiso })
    }

    pub fn puerto(&self) -> u16 {
        self.puerto
    }

    /// Da la direccion local con la que el motor pide esta pista. `renovar` vuelve a sacar la direccion de YouTube si caduca.
    pub fn registrar(&self, url: &str, renovar: Option<Renovar>) -> Result<String, String> {
        if !saliente_ok(url, &self.permiso) {
            return Err("direccion no permitida".into());
        }
        let mut b = [0u8; 12];
        getrandom::getrandom(&mut b).map_err(|e| e.to_string())?;
        let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
        self.tabla.lock().unwrap_or_else(|e| e.into_inner()).insert(token.clone(), Entrada { url: url.to_string(), renovar, renovaciones: 0 });
        Ok(format!("http://127.0.0.1:{}/v/{token}", self.puerto))
    }

    /// Olvida una pista (al cerrar el video).
    pub fn olvidar(&self, direccion: &str) {
        if let Some(t) = direccion.rsplit('/').next() {
            self.tabla.lock().unwrap_or_else(|e| e.into_inner()).remove(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::AtomicU32;

    const TOTAL: usize = 2_600_000; // casi 3 trozos de 1 MB

    fn byte(i: usize) -> u8 {
        (i % 251) as u8
    }

    /// Un «YouTube» de mentira: da 403 a lo que no trae rango acotado, 206 con Content-Range a lo demas.
    /// `/viejo` siempre da 403 (direccion caducada). Apunta las cabeceras que recibe.
    struct Falso {
        puerto: u16,
        cabeceras: Arc<Mutex<Vec<String>>>,
        peticiones: Arc<AtomicU32>,
    }

    fn falso() -> Falso {
        let srv = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let puerto = srv.server_addr().to_ip().unwrap().port();
        let cabeceras = Arc::new(Mutex::new(Vec::new()));
        let peticiones = Arc::new(AtomicU32::new(0));
        let (c, n) = (cabeceras.clone(), peticiones.clone());
        std::thread::spawn(move || {
            for rq in srv.incoming_requests() {
                n.fetch_add(1, Ordering::SeqCst);
                for h in rq.headers() {
                    c.lock().unwrap().push(h.field.as_str().as_str().to_ascii_lowercase());
                }
                let rango = cab_de(&rq, "range").and_then(parse_rango);
                let viejo = rq.url().starts_with("/viejo");
                match rango {
                    Some((a, Some(b))) if !viejo && (a as usize) < TOTAL => {
                        let b = (b as usize).min(TOTAL - 1);
                        let cuerpo: Vec<u8> = (a as usize..=b).map(byte).collect();
                        let r = tiny_http::Response::from_data(cuerpo)
                            .with_status_code(206)
                            .with_header(cabecera("Content-Range", &format!("bytes {a}-{b}/{TOTAL}")))
                            .with_header(cabecera("Content-Type", "video/mp4"));
                        let _ = rq.respond(r);
                    }
                    _ => contestar(rq, 403),
                }
            }
        });
        Falso { puerto, cabeceras, peticiones }
    }

    fn todo_permitido() -> Permiso {
        Arc::new(|u: &str| u.starts_with("http://127.0.0.1:"))
    }

    fn pedir_al_proxy(url: &str, rango: Option<&str>) -> Result<(u16, Vec<u8>, Option<String>), String> {
        let mut r = ureq::get(url).timeout(Duration::from_secs(20));
        if let Some(x) = rango {
            r = r.set("Range", x);
        }
        let resp = match r.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(c, _)) => return Ok((c, Vec::new(), None)),
            Err(e) => return Err(e.to_string()),
        };
        let (c, cr) = (resp.status(), resp.header("Content-Range").map(str::to_string));
        let mut v = Vec::new();
        resp.into_reader().read_to_end(&mut v).map_err(|e| e.to_string())?;
        Ok((c, v, cr))
    }

    #[test]
    fn solo_hosts_de_video_de_youtube() {
        assert!(host_permitido("https://rr1---sn-abc.googlevideo.com/videoplayback?x=1"));
        assert!(host_permitido("https://www.youtube.com/x"));
        assert!(!host_permitido("http://rr1.googlevideo.com/x"));
        assert!(!host_permitido("https://googlevideo.com.evil.com/x"));
        assert!(!host_permitido("https://evil.com/googlevideo.com"));
        assert!(!host_permitido("https://rr1.googlevideo.com@evil.com/x"));
        assert!(!host_permitido("https://rr1.googlevideo.com:8443/x"));
        assert!(!host_permitido("https://127.0.0.1/x"));
        assert!(!host_permitido(""));
    }

    #[test]
    fn el_modulo_aplica_la_lista_de_hosts_aunque_la_excepcion_diga_si() {
        let p = Proxy::arrancar_con(Arc::new(|_| true)).unwrap();
        assert!(p.registrar("https://evil.com/x", None).is_ok(), "la excepcion de pruebas deja pasar");
        let p = Proxy::arrancar().unwrap();
        assert!(p.registrar("https://evil.com/x", None).is_err());
        assert!(p.registrar("http://127.0.0.1:1/x", None).is_err());
    }

    #[test]
    fn una_renovacion_a_otro_host_se_rechaza() {
        let f = falso();
        let renovar: Renovar = Arc::new(|| Some("https://evil.com/x".to_string()));
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/viejo", f.puerto), Some(renovar)).unwrap();
        // evil.com no esta en la lista y la excepcion de pruebas solo deja 127.0.0.1
        let (c, _, _) = pedir_al_proxy(&u, Some("bytes=0-9")).unwrap();
        assert_eq!(c, 502);
    }

    #[test]
    fn total_cero_o_rango_fuera_no_desborda() {
        let srv = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let puerto = srv.server_addr().to_ip().unwrap().port();
        std::thread::spawn(move || {
            for rq in srv.incoming_requests() {
                let r = tiny_http::Response::from_data(vec![1u8]).with_status_code(206).with_header(cabecera("Content-Range", "bytes 0-0/0"));
                let _ = rq.respond(r);
            }
        });
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{puerto}/x"), None).unwrap();
        let (c, _, _) = pedir_al_proxy(&u, Some("bytes=0-")).unwrap();
        assert_eq!(c, 502);
    }

    #[test]
    fn head_no_baja_datos_y_dice_el_largo() {
        let f = falso();
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/ok", f.puerto), None).unwrap();
        let antes = f.peticiones.load(Ordering::SeqCst);
        let r = ureq::head(&u).set("Range", "bytes=0-").call().unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.header("Content-Range").unwrap(), format!("bytes 0-{}/{TOTAL}", TOTAL - 1));
        assert_eq!(f.peticiones.load(Ordering::SeqCst), antes + 1);
    }

    #[test]
    fn al_soltar_el_proxy_se_libera_el_puerto() {
        let p = Proxy::arrancar().unwrap();
        let puerto = p.puerto();
        drop(p);
        let mut libre = false;
        for _ in 0..50 {
            if std::net::TcpListener::bind(("127.0.0.1", puerto)).is_ok() {
                libre = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(libre, "el puerto sigue ocupado");
    }

    #[test]
    fn rangos_bien_y_mal_formados() {
        assert_eq!(parse_rango("bytes=0-"), Some((0, None)));
        assert_eq!(parse_rango("bytes=5-9"), Some((5, Some(9))));
        assert_eq!(parse_rango("bytes=9-5"), None);
        assert_eq!(parse_rango("bytes=-500"), None);
        assert_eq!(parse_rango("items=0-1"), None);
        assert_eq!(parse_rango("bytes=a-b"), None);
    }

    #[test]
    fn rango_abierto_se_sirve_de_corrido_con_los_mismos_bytes() {
        let f = falso();
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/ok", f.puerto), None).unwrap();
        let (c, v, cr) = pedir_al_proxy(&u, Some("bytes=1000000-")).unwrap();
        assert_eq!(c, 206);
        assert_eq!(cr.unwrap(), format!("bytes 1000000-{}/{TOTAL}", TOTAL - 1));
        assert_eq!(v.len(), TOTAL - 1_000_000);
        assert!(v.iter().enumerate().all(|(i, x)| *x == byte(1_000_000 + i)));
    }

    #[test]
    fn rango_cerrado_y_sin_rango() {
        let f = falso();
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/ok", f.puerto), None).unwrap();
        let (c, v, _) = pedir_al_proxy(&u, Some("bytes=10-19")).unwrap();
        assert_eq!((c, v), (206, (10..20).map(byte).collect::<Vec<u8>>()));
        let (c, v, cr) = pedir_al_proxy(&u, None).unwrap();
        assert_eq!((c, v.len(), cr), (200, TOTAL, None));
        let (c, _, _) = pedir_al_proxy(&u, Some("bytes=99999999-")).unwrap();
        assert_eq!(c, 502); // mas alla del final: el «YouTube» de mentira contesta 403 y el proxy da 502
    }

    #[test]
    fn rechaza_host_raro_metodo_raro_y_token_desconocido() {
        let f = falso();
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/ok", f.puerto), None).unwrap();
        let ruta = u.strip_prefix(&format!("http://127.0.0.1:{}", p.puerto())).unwrap().to_string();
        let crudo = |peticion: String| -> String {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", p.puerto())).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            s.write_all(peticion.as_bytes()).unwrap();
            let mut t = String::new();
            let _ = s.read_to_string(&mut t);
            t.lines().next().unwrap_or("").to_string()
        };
        assert!(crudo(format!("GET {ruta} HTTP/1.1\r\nHost: evil.com\r\nConnection: close\r\n\r\n")).contains(" 403"));
        assert!(crudo(format!("POST {ruta} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", p.puerto())).contains(" 405"));
        assert!(crudo(format!("GET /v/{} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", "0".repeat(24), p.puerto())).contains(" 404"));
        assert!(crudo(format!("GET /otra HTTP/1.1\r\nHost: localhost:{}\r\nConnection: close\r\n\r\n", p.puerto())).contains(" 404"));
        assert!(crudo(format!("GET {ruta} HTTP/1.1\r\nHost: localhost:{}\r\nRange: bytes=-5\r\nConnection: close\r\n\r\n", p.puerto())).contains(" 416"));
    }

    #[test]
    fn no_registra_direcciones_no_permitidas() {
        let p = Proxy::arrancar().unwrap();
        assert!(p.registrar("https://evil.com/x", None).is_err());
        assert!(p.registrar("http://127.0.0.1:1/x", None).is_err());
        assert!(p.registrar("https://rr1.googlevideo.com/videoplayback", None).is_ok());
    }

    #[test]
    fn direccion_caducada_se_renueva_una_vez_y_sigue() {
        let f = falso();
        let nueva = format!("http://127.0.0.1:{}/ok", f.puerto);
        let llamadas = Arc::new(AtomicU32::new(0));
        let l = llamadas.clone();
        let renovar: Renovar = Arc::new(move || {
            l.fetch_add(1, Ordering::SeqCst);
            Some(nueva.clone())
        });
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/viejo", f.puerto), Some(renovar)).unwrap();
        let (c, v, _) = pedir_al_proxy(&u, Some("bytes=0-99")).unwrap();
        assert_eq!((c, v.len()), (206, 100));
        assert_eq!(llamadas.load(Ordering::SeqCst), 1);
        // la nueva direccion queda: sin mas renovaciones
        let (c, _, _) = pedir_al_proxy(&u, Some("bytes=100-199")).unwrap();
        assert_eq!(c, 206);
        assert_eq!(llamadas.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn si_la_renovacion_no_arregla_nada_no_hay_bucle() {
        let f = falso();
        let viejo = format!("http://127.0.0.1:{}/viejo", f.puerto);
        let llamadas = Arc::new(AtomicU32::new(0));
        let (l, v) = (llamadas.clone(), viejo.clone());
        let renovar: Renovar = Arc::new(move || {
            l.fetch_add(1, Ordering::SeqCst);
            Some(v.clone())
        });
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&viejo, Some(renovar)).unwrap();
        for _ in 0..6 {
            let (c, _, _) = pedir_al_proxy(&u, Some("bytes=0-9")).unwrap();
            assert!(c == 502 || c == 403, "contesto {c}");
        }
        assert_eq!(llamadas.load(Ordering::SeqCst), MAX_RENOVACIONES, "tope de renovaciones por pista");
    }

    #[test]
    fn hacia_fuera_no_salen_cookies_ni_datos() {
        let f = falso();
        let p = Proxy::arrancar_con(todo_permitido()).unwrap();
        let u = p.registrar(&format!("http://127.0.0.1:{}/ok", f.puerto), None).unwrap();
        let mut r = ureq::get(&u).set("Range", "bytes=0-9").set("Cookie", "sesion=secreta").set("Authorization", "Bearer x").set("Referer", "http://127.0.0.1/");
        r = r.timeout(Duration::from_secs(10));
        r.call().unwrap();
        let vistas = f.cabeceras.lock().unwrap().clone();
        assert!(vistas.contains(&"range".to_string()) && vistas.contains(&"user-agent".to_string()));
        for prohibida in ["cookie", "authorization", "referer", "origin"] {
            assert!(!vistas.contains(&prohibida.to_string()), "salio {prohibida}");
        }
        assert!(f.peticiones.load(Ordering::SeqCst) >= 1);
    }
}
