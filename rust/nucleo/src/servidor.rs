//! Servidor HTTP de Brota en Rust (T23 F1, paso 3b 3/3), primera parte: el enrutador y las rutas de cuenta.
//! `responder` es una funcion pura (peticion -> respuesta) y se prueba sin red; `escuchar` la pone en un puerto.
//! Mismas rutas, cabeceras y respuestas que `server.py`: la pagina no nota la diferencia.
use crate::cuentas::{self, Error, LimiteNuevos};
use crate::datos::Datos;
use crate::{google, medios};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_CUERPO: usize = 4 << 20;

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
    fn cab(&self, nombre: &str) -> Option<&str> {
        self.cabeceras.iter().find(|(k, _)| k.eq_ignore_ascii_case(nombre)).map(|(_, v)| v.as_str())
    }
}

pub struct Respuesta {
    pub codigo: u16,
    pub tipo: &'static str,
    pub cuerpo: Vec<u8>,
    pub cookie: Option<String>,
}

fn vacio(codigo: u16) -> Respuesta {
    Respuesta { codigo, tipo: "text/plain; charset=utf-8", cuerpo: Vec::new(), cookie: None }
}

fn json_con(codigo: u16, v: &Value, cookie: Option<String>) -> Respuesta {
    Respuesta { codigo, tipo: "application/json", cuerpo: serde_json::to_vec(v).unwrap_or_default(), cookie }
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
}

impl Estado {
    pub fn nuevo(datos: Datos, version: &str) -> Estado {
        Estado { datos, version: version.to_string(), lan_ip: None, limite: Mutex::new(LimiteNuevos::default()), consultar: Box::new(consultar_google_real) }
    }

    fn cfg(&self) -> Value {
        self.datos.leer("config.json", json!({})).unwrap_or_else(|_| json!({}))
    }

    /// Contra el «DNS rebinding»: solo se contesta a quien llama a Brota por su nombre.
    fn host_ok(&self, p: &Peticion) -> bool {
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
    fn invitado(&self, p: &Peticion) -> bool {
        self.web() || !(p.ip == "127.0.0.1" || p.ip == "::1")
    }
}

/// La cookie `brota=<token>` (20 o mas letras, cifras, `-` o `_`), como en Python.
fn token(p: &Peticion) -> Option<String> {
    cuentas::token_de_cookie(p.cab("cookie").unwrap_or(""))
}

fn ruta_sola(p: &Peticion) -> &str {
    p.ruta.split('?').next().unwrap_or("")
}

/// El corazon del servidor: una peticion entra, una respuesta sale. `ahora_ms` se pasa de fuera para poder probar el tiempo.
pub fn responder(e: &Estado, p: &Peticion, ahora_ms: i64) -> Respuesta {
    let ruta = ruta_sola(p);
    if !ruta.starts_with("/api/") {
        return vacio(404);
    }
    if !e.host_ok(p) {
        return vacio(403);
    }
    match (p.metodo.as_str(), ruta) {
        ("GET", "/api/config") => config(e, p),
        ("POST", "/api/login" | "/api/perfil" | "/api/logout") => post(e, p, ruta, ahora_ms),
        ("GET" | "POST", _) => vacio(404),
        _ => vacio(405),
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
        &json!({"google": google_id, "me": me, "admin": admin, "guest": invitado, "ffmpeg": false, "version": e.version,
                "ytdlp": null, "nota": null, "red": ""}),
        None,
    )
}

fn fallo(e: &Estado, p: &Peticion, err: &Error) -> Respuesta {
    match err {
        Error::Aviso(m) => json_con(400, &json!({"error": m}), None),
        Error::Disco(x) => {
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
    let https = e.web();
    let tk = token(p);
    let r = match ruta {
        "/api/login" => login(e, p, &s, ahora_ms, https),
        "/api/perfil" => perfil(e, p, &s, tk.as_deref(), ahora_ms, https),
        _ => cerrar(e, p, tk.as_deref()),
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
    let pf = cuentas::guardar_perfil(d, tk, &nombre, &p.ip, ahora_ms, &mut lim, https)?;
    Ok(json_con(200, &json!({"me": pf.usuario}), pf.cookie))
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
}

impl Servidor {
    pub fn parar(&self) {
        self.srv.unblock();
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
    let mut cuerpo = Vec::new();
    if largo <= MAX_CUERPO {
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
    let r = if largo > MAX_CUERPO { vacio(413) } else { responder(e, &p, ahora_ms()) };
    let mut resp = tiny_http::Response::from_data(r.cuerpo).with_status_code(r.codigo);
    resp.add_header(cabecera("Content-Type", r.tipo));
    resp.add_header(cabecera("Cache-Control", "no-cache")); // que el navegador coja siempre la ultima version
    resp.add_header(cabecera("X-Content-Type-Options", "nosniff"));
    resp.add_header(cabecera("Content-Security-Policy", "frame-ancestors 'self'"));
    if let Some(c) = r.cookie {
        resp.add_header(cabecera("Set-Cookie", &c));
    }
    let _ = rq.respond(resp);
}

/// Abre el servidor en `direccion` (por ejemplo `127.0.0.1:8092`; con puerto 0 el sistema elige uno).
pub fn escuchar(estado: Arc<Estado>, direccion: &str) -> std::io::Result<Servidor> {
    let srv = tiny_http::Server::http(direccion).map_err(|e| std::io::Error::new(std::io::ErrorKind::AddrInUse, e.to_string()))?;
    let puerto = srv.server_addr().to_ip().map_or(0, |a| a.port());
    let srv = Arc::new(srv);
    let bucle = srv.clone();
    std::thread::spawn(move || {
        for rq in bucle.incoming_requests() {
            let e = estado.clone();
            std::thread::spawn(move || atender(&e, rq, puerto));
        }
    });
    Ok(Servidor { srv, puerto })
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
}
