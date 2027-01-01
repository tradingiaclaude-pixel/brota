//! Cuentas y sesiones (T23, F1 paso 2): lo mismo que `me`, `session`, `/api/perfil`, `/api/logout` y el
//! registro de auditoria de `server.py`, con los mismos archivos (`usuarios.json`, `sesiones.json`,
//! `clave.json`, `auditoria/*.jsonl`) y el mismo formato. Un Brota en Python y uno en Rust pueden
//! compartir carpeta: lo que uno escribe, el otro lo lee y lo comprueba.
//!
//! Fuera de este paso (paso 3): entrar con Google (hay que comprobar el token de Google por red).
//! Diferencia a proposito: si `usuarios.json`, `sesiones.json` o `clave.json` existen y no se pueden
//! leer, aqui se devuelve un error (y queda copia `.roto-<fecha>`); Python los tomaba por vacios y
//! los habria sobrescrito.
use crate::datos::Datos;
use crate::jsonpy;
use crate::web::verdad;
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt;
use std::io::{self, Write};
use std::net::IpAddr;


pub const AUD_DIAS: i64 = 90;
const AUD_EVENTOS: [&str; 5] = ["sesion_inicio", "sesion_fin", "login_fallido", "admin", "entrega_legal"];
const ANIO_S: i64 = 31_536_000;

/// Un aviso para la persona (mismo texto que el `ValueError` de Python) o un fallo de disco.
#[derive(Debug)]
pub enum Error {
    Aviso(String),
    Disco(io::Error),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Aviso(m) => write!(f, "{m}"),
            Error::Disco(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Disco(e)
    }
}

// ---------- piezas pequenas ----------

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn sha256_hex(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

fn azar(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    getrandom::getrandom(&mut b).expect("el sistema no da numeros al azar");
    b
}

/// Como `secrets.token_hex(n)`: 2n letras.
pub fn token_hex(n: usize) -> String {
    hex(&azar(n))
}

/// Como `secrets.token_urlsafe(n)`: base64 para URL, sin relleno (n = 32 da 43 letras).
pub fn token_urlsafe(n: usize) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in azar(n).chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(A[(v >> 18 & 63) as usize] as char);
        s.push(A[(v >> 12 & 63) as usize] as char);
        if c.len() > 1 {
            s.push(A[(v >> 6 & 63) as usize] as char);
        }
        if c.len() > 2 {
            s.push(A[(v & 63) as usize] as char);
        }
    }
    s
}

/// El token de la cabecera `Cookie` (`brota=...`, 20 letras o mas), como el `re.search` de `token()`.
pub fn token_de_cookie(cabecera: &str) -> Option<String> {
    for (i, parte) in cabecera.split(';').enumerate() {
        let parte = if i == 0 { parte } else { parte.trim_start() };
        if let Some(r) = parte.strip_prefix("brota=") {
            let t: String = r.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
            if t.len() >= 20 {
                return Some(t);
            }
        }
    }
    None
}

/// Texto de una sola linea y de largo maximo (`re.sub(r"\s+", " ", x).strip()[:max]`).
pub fn limpiar_texto(s: &str, max: usize) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

pub(crate) fn ordenado(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut claves: Vec<&String> = m.keys().collect();
            claves.sort();
            let mut o = Map::new();
            for k in claves {
                o.insert(k.clone(), ordenado(&m[k]));
            }
            Value::Object(o)
        }
        Value::Array(a) => Value::Array(a.iter().map(ordenado).collect()),
        x => x.clone(),
    }
}

pub(crate) fn hmac_hex(clave: &str, texto: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(clave.as_bytes()).expect("HMAC acepta cualquier largo de clave");
    m.update(texto.as_bytes());
    hex(&m.finalize().into_bytes())
}

/// La clave secreta de este Brota (`clave.json`). Si ya existe no se toca; si falta, se crea.
pub fn clave(d: &Datos) -> io::Result<String> {
    let _g = d.candado()?; // leer, crear y guardar, de una vez
    let v = d.leer("clave.json", json!({}))?;
    if let Some(k) = v.get("k").and_then(|k| k.as_str()).filter(|k| !k.is_empty()) {
        return Ok(k.to_string());
    }
    // Existe pero sin «k» (o vacia): antes de tocarla se deja una copia, nunca se sobrescribe sin ella.
    if d.ruta("clave.json").exists() {
        // una copia por cada vez (con sufijo -2, -3...): nunca se pisa una anterior
        let base = format!("clave.json.sin-k-{}", crate::datos::hoy());
        let mut copia = d.ruta(&base);
        let mut n = 2;
        while copia.exists() {
            copia = d.ruta(&format!("{base}-{n}"));
            n += 1;
        }
        std::fs::copy(d.ruta("clave.json"), copia)?;
    }
    let k = token_hex(32);
    d.guardar("clave.json", &json!({ "k": k }))?;
    Ok(k)
}

pub(crate) fn objeto(v: Value, nombre: &str) -> io::Result<Value> {
    if v.is_object() {
        Ok(v)
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, format!("{nombre} no es un objeto JSON")))
    }
}

// ---------- auditoria (solo metadatos; cada linea firmada y encadenada con la anterior) ----------

/// 203.0.113.77 -> 203.0.113.0 (IPv4 a /24) y IPv6 a /48. `None` si no es una IP.
pub fn truncar_ip(ip: &str) -> Option<String> {
    match ip.parse::<IpAddr>().ok()? {
        IpAddr::V4(a) => {
            let o = a.octets();
            Some(format!("{}.{}.{}.0", o[0], o[1], o[2]))
        }
        IpAddr::V6(a) => {
            let s = a.segments();
            Some(std::net::Ipv6Addr::new(s[0], s[1], s[2], 0, 0, 0, 0, 0).to_string())
        }
    }
}

fn aud_firma(clave: &str, linea: &Value) -> String {
    hmac_hex(&format!("auditoria:{clave}"), &jsonpy::a_texto(&ordenado(linea)))
}

fn archivo_aud(d: &Datos, dia: &str) -> std::path::PathBuf {
    d.raiz.join("auditoria").join(format!("auditoria-{dia}.jsonl"))
}

pub fn auditar(d: &Datos, evento: &str, usuario: Option<&str>, ip: Option<&str>, detalle: Value) -> io::Result<()> {
    auditar_en(d, evento, usuario, ip, detalle, Utc::now())
}

/// Como `auditar` de Python; `ahora` se pasa para poder probarlo con fechas fijas.
pub fn auditar_en(d: &Datos, evento: &str, usuario: Option<&str>, ip: Option<&str>, detalle: Value, ahora: DateTime<Utc>) -> io::Result<()> {
    if !AUD_EVENTOS.contains(&evento) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("evento de auditoria desconocido: {evento}")));
    }
    let _c = d.candado()?; // tambien entre programas, como `server.py`: dos a la vez romperian la cadena
    let k = clave(d)?;
    let ruta = archivo_aud(d, &ahora.format("%Y-%m-%d").to_string());
    std::fs::create_dir_all(ruta.parent().unwrap())?;
    let mut prev = "0".repeat(64);
    if ruta.exists() {
        let texto = String::from_utf8_lossy(&std::fs::read(&ruta)?).into_owned();
        if let Some(ultima) = texto.lines().last() {
            prev = match serde_json::from_str::<Value>(ultima).ok().and_then(|v| v.get("firma").and_then(|f| f.as_str()).map(String::from)) {
                Some(f) => f,
                None => sha256_hex(ultima), // linea a medias (corte de luz): se encadena con su huella y la verificacion la senala
            };
        }
    }
    let mut linea = json!({
        "ts": ahora.format("%Y-%m-%dT%H:%M:%SZ").to_string(), "evento": evento, "usuario": usuario,
        "red": ip.and_then(truncar_ip), "detalle": detalle, "prev": prev
    });
    let f = aud_firma(&k, &linea);
    linea.as_object_mut().unwrap().insert("firma".into(), Value::String(f));
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&ruta)?;
    f.write_all(format!("{}\n", jsonpy::a_texto(&linea)).as_bytes())?;
    f.flush()?;
    f.sync_all()
}

/// Numero (desde 1) de la primera linea cambiada o borrada, o `None` si el dia esta integro.
pub fn verificar_auditoria(d: &Datos, dia: &str) -> io::Result<Option<usize>> {
    let k = clave(d)?;
    let texto = String::from_utf8_lossy(&std::fs::read(archivo_aud(d, dia))?).into_owned();
    let mut prev = "0".repeat(64);
    for (i, t) in texto.lines().enumerate() {
        let n = i + 1;
        let Ok(Value::Object(mut m)) = serde_json::from_str::<Value>(t) else { return Ok(Some(n)) };
        let Some(Value::String(firma)) = m.remove("firma") else { return Ok(Some(n)) };
        let linea = Value::Object(m);
        if linea.get("prev").and_then(|p| p.as_str()) != Some(prev.as_str()) || firma != aud_firma(&k, &linea) {
            return Ok(Some(n));
        }
        prev = firma;
    }
    Ok(None)
}

/// Borra la auditoria de hace mas de 90 dias (`mantenimiento` de Python). Devuelve cuantos archivos.
pub fn purgar_auditoria(d: &Datos, ahora: DateTime<Utc>) -> io::Result<usize> {
    let limite = format!("auditoria-{}", (ahora - Duration::days(AUD_DIAS)).format("%Y-%m-%d"));
    let carpeta = d.raiz.join("auditoria");
    let mut borrados = 0;
    let Ok(rd) = std::fs::read_dir(&carpeta) else { return Ok(0) };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with("auditoria-") && n.get(..20).map_or(false, |p| p < limite.as_str()) {
            std::fs::remove_file(e.path())?;
            borrados += 1;
        }
    }
    Ok(borrados)
}

/// Lo que hace Brota al arrancar con las cuentas: borrar la auditoria de mas de 90 dias. Un fallo se avisa y no impide abrir.
pub fn al_arrancar(d: &Datos) -> usize {
    match purgar_auditoria(d, Utc::now()) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("aviso: no se pudo limpiar la auditoria vieja: {e}");
            0
        }
    }
}

// ---------- sesiones ----------

/// Quien eres con este token (la fila de `usuarios.json`), o `None`. En disco solo va el resumen del token.
pub fn quien(d: &Datos, token: Option<&str>) -> io::Result<Option<Value>> {
    let Some(t) = token.filter(|t| !t.is_empty()) else { return Ok(None) };
    let sub = d.leer("sesiones.json", json!({}))?.get(sha256_hex(t)).and_then(|s| s.as_str()).map(String::from);
    let Some(sub) = sub else { return Ok(None) };
    Ok(d.leer("usuarios.json", json!({}))?.get(&sub).cloned())
}

/// Abre una sesion de un anio y devuelve la cookie (`session` de Python).
pub fn iniciar_sesion(d: &Datos, sub: &str, ip: &str, https: bool) -> io::Result<String> {
    let tok = token_urlsafe(32);
    {
        let _c = d.candado()?;
        let mut ss = objeto(d.leer("sesiones.json", json!({}))?, "sesiones.json")?;
        ss[sha256_hex(&tok)] = Value::String(sub.to_string());
        d.guardar("sesiones.json", &ss)?;
    }
    // si la auditoria falla (disco lleno, linea danada), la sesion ya esta guardada y la cookie tiene que llegar
    if let Err(e) = auditar(d, "sesion_inicio", Some(sub), Some(ip), json!({})) {
        eprintln!("aviso: no se pudo anotar el inicio de sesion en la auditoria: {e}");
        crate::registro::registrar(&d.raiz, "inicio de sesion", crate::registro::de_disco(&e), &e.to_string());
    }
    Ok(format!("brota={tok}; Path=/; HttpOnly; SameSite=Lax; Max-Age={ANIO_S}{}", if https { "; Secure" } else { "" }))
}

/// `/api/logout`: quita la sesion y devuelve la cookie que la borra del navegador.
pub fn cerrar_sesion(d: &Datos, token: Option<&str>, ip: &str) -> io::Result<String> {
    let u = quien(d, token)?;
    {
        let _c = d.candado()?;
        let mut ss = objeto(d.leer("sesiones.json", json!({}))?, "sesiones.json")?;
        ss.as_object_mut().unwrap().remove(&sha256_hex(token.unwrap_or("")));
        d.guardar("sesiones.json", &ss)?;
    }
    if let Some(u) = u {
        if let Err(e) = auditar(d, "sesion_fin", u["sub"].as_str(), Some(ip), json!({})) {
            eprintln!("aviso: no se pudo anotar el cierre de sesion en la auditoria: {e}");
        }
    }
    Ok("brota=; Path=/; Max-Age=0".to_string())
}

// ---------- perfiles ----------

/// Perfiles nuevos por direccion en la ultima hora (`NUEVOS`): como mucho 20, para que un script no cree miles.
#[derive(Default)]
pub struct LimiteNuevos(HashMap<String, Vec<i64>>);
impl LimiteNuevos {
    /// Apunta un intento; `false` si ya son demasiados (el intento tambien cuenta, como en Python).
    pub fn registrar(&mut self, ip: &str, ahora_ms: i64) -> bool {
        let v = self.0.entry(ip.to_string()).or_default();
        v.retain(|t| ahora_ms - t < 3_600_000);
        v.push(ahora_ms);
        v.len() <= 20
    }
}

pub struct Perfil {
    pub usuario: Value,
    /// La cookie nueva, si hay que abrir sesion (perfil nuevo o sin sesion valida).
    pub cookie: Option<String>,
}

/// `/api/perfil` con `name`: crea tu perfil con solo un nombre (sin Google) o cambia el nombre del que ya tienes.
///
/// Al pasar tus datos a otro ordenador o navegador no hay cookie. Solo en este equipo, si un perfil (no de un invitado) se
/// llama asi, se pregunta si es el tuyo (`None`): nunca se entra en el sin que lo confirmes con `mio`.
#[allow(clippy::too_many_arguments)]
pub fn guardar_perfil(d: &Datos, token: Option<&str>, nombre: &str, mio: Option<bool>, invitado: bool, ip: &str, ahora_ms: i64, limite: &mut LimiteNuevos, https: bool) -> Result<Option<Perfil>, Error> {
    let nombre = limpiar_texto(nombre, 40);
    if nombre.is_empty() {
        return Err(Error::Aviso("Escribe tu nombre".into()));
    }
    let u = quien(d, token)?;
    if u.is_none() && !limite.registrar(ip, ahora_ms) {
        return Err(Error::Aviso("Demasiados perfiles nuevos desde este dispositivo. Prueba dentro de un rato.".into()));
    }
    let sub;
    let usuario;
    {
        let _c = d.candado()?;
        let mut us = objeto(d.leer("usuarios.json", json!({}))?, "usuarios.json")?;
        let ya = match &u {
            Some(u) => {
                let s = u["sub"].as_str().unwrap_or("").to_string();
                if us.get(&s).is_none() {
                    return Err(Error::Aviso("No encuentro tu perfil".into()));
                }
                Some(s)
            }
            None if invitado => None,
            None => {
                let igual = |v: &Value| verdad(v.get("anon")) && !verdad(v.get("invitado")) && v["name"].as_str().is_some_and(|n| sin_mayusculas(n) == sin_mayusculas(&nombre));
                let mut mios = us.as_object().into_iter().flatten().filter(|(_, v)| igual(v)).map(|(k, _)| k.clone());
                match (mios.next(), mios.next(), mio) {
                    (Some(_), None, None) => return Ok(None),
                    (Some(s), None, Some(true)) => Some(s),
                    _ => None,
                }
            }
        };
        sub = match ya {
            Some(s) => {
                us[&s]["name"] = Value::String(nombre);
                s
            }
            None => {
                let s = format!("b-{}", token_hex(8));
                us[&s] = json!({"sub": s, "name": nombre, "email": "", "picture": "", "anon": true, "desde": ahora_ms});
                if invitado {
                    us[&s]["invitado"] = json!(true); // creado desde fuera de este equipo: aqui nunca se ofrece como tuyo
                }
                s
            }
        };
        us[&sub]["t"] = json!(ahora_ms);
        d.guardar("usuarios.json", &us)?;
        usuario = us[&sub].clone();
    }
    let cookie = if u.is_some() { None } else { Some(iniciar_sesion(d, &sub, ip, https)?) };
    Ok(Some(Perfil { usuario, cookie }))
}

/// `casefold()` de Python para comparar nombres (con la «ß», que se abre en «ss»).
pub(crate) fn sin_mayusculas(t: &str) -> String {
    t.to_lowercase().replace('ß', "ss").replace('ς', "σ")
}

pub(crate) fn cambiar_usuario(d: &Datos, token: Option<&str>, f: impl FnOnce(&mut Value)) -> Result<Value, Error> {
    let Some(u) = quien(d, token)? else { return Err(Error::Aviso("Elige antes tu nombre".into())) };
    let sub = u["sub"].as_str().unwrap_or("").to_string();
    let _c = d.candado()?;
    let mut us = objeto(d.leer("usuarios.json", json!({}))?, "usuarios.json")?;
    if us.get(&sub).is_none() {
        return Err(Error::Aviso("No encuentro tu perfil".into()));
    }
    f(&mut us[&sub]);
    d.guardar("usuarios.json", &us)?;
    Ok(us[&sub].clone())
}

/// `/api/login`, parte del perfil: `users[sub] = {**users.get(sub, {"desde": ahora}), **u, "t": ahora}`.
pub(crate) fn guardar_cuenta_google(d: &Datos, u: &Value, ahora_ms: i64) -> io::Result<()> {
    let sub = u["sub"].as_str().unwrap_or("").to_string();
    let _c = d.candado()?;
    let mut us = objeto(d.leer("usuarios.json", json!({}))?, "usuarios.json")?;
    let mut fila = match us.get(&sub) {
        Some(f) if f.is_object() => f.clone(),
        _ => json!({"desde": ahora_ms}),
    };
    for (k, v) in u.as_object().into_iter().flatten() {
        fila[k] = v.clone();
    }
    fila["t"] = json!(ahora_ms);
    us[&sub] = fila;
    d.guardar("usuarios.json", &us)
}

/// `/api/perfil` con `nota`: la frase de 24 horas junto a tu nombre; vacia la quita.
pub fn poner_nota(d: &Datos, token: Option<&str>, nota: &str, ahora_ms: i64) -> Result<Value, Error> {
    let nota = limpiar_texto(nota, 60);
    cambiar_usuario(d, token, |u| u["nota"] = if nota.is_empty() { Value::Null } else { json!({"x": nota, "t": ahora_ms}) })
}

/// `/api/perfil` con `mensajes`: horas de entrega (0-23, hasta 6), «en linea» y vistos.
pub fn poner_mensajes(d: &Datos, token: Option<&str>, m: &Value) -> Result<Value, Error> {
    let mut lotes: Vec<i64> = m.get("lotes").and_then(|l| l.as_array()).map(|l| l.iter().filter_map(|h| h.as_i64()).filter(|h| (0..=23).contains(h)).collect()).unwrap_or_default();
    lotes.sort_unstable();
    lotes.dedup();
    lotes.truncate(6);
    let (presencia, vistos) = (m.get("presencia") == Some(&Value::Bool(true)), m.get("vistos") == Some(&Value::Bool(true)));
    cambiar_usuario(d, token, |u| {
        u["lotes"] = json!(lotes);
        u["presencia"] = json!(presencia);
        u["vistos"] = json!(vistos);
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use chrono::TimeZone;

    fn carpeta() -> (tempfile::TempDir, Datos) {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        (t, d)
    }

    fn token_de(cookie: &str) -> String {
        token_de_cookie(cookie).unwrap()
    }

    #[test]
    fn tokens_con_el_largo_de_python() {
        assert_eq!(token_urlsafe(32).len(), 43);
        assert_eq!(token_hex(8).len(), 16);
        assert_ne!(token_urlsafe(32), token_urlsafe(32));
        assert!(token_urlsafe(32).chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
    }

    #[test]
    fn cookie_como_el_regex_de_python() {
        let t = "a".repeat(43);
        assert_eq!(token_de_cookie(&format!("x=1; brota={t}; y=2")), Some(t.clone()));
        assert_eq!(token_de_cookie(&format!("brota={t}")), Some(t.clone()));
        assert_eq!(token_de_cookie("brota=corto"), None);
        assert_eq!(token_de_cookie("otrobrota=aaaaaaaaaaaaaaaaaaaaaaaaaaaa"), None);
        assert_eq!(token_de_cookie(""), None);
    }

    #[test]
    fn texto_limpio() {
        assert_eq!(limpiar_texto("  Ana \n\t  Lopez ", 40), "Ana Lopez");
        assert_eq!(limpiar_texto(&"ñ".repeat(50), 40).chars().count(), 40);
        assert_eq!(limpiar_texto("   ", 40), "");
    }

    #[test]
    fn ips_truncadas() {
        assert_eq!(truncar_ip("203.0.113.77").as_deref(), Some("203.0.113.0"));
        assert_eq!(truncar_ip("2001:db8:abcd:1234::1").as_deref(), Some("2001:db8:abcd::"));
        assert_eq!(truncar_ip("no es una ip"), None);
    }

    #[test]
    fn perfil_sesion_y_cierre() {
        let (_t, d) = carpeta();
        let mut lim = LimiteNuevos::default();
        let p = guardar_perfil(&d, None, "  Ana   Lopez ", None, false, "203.0.113.5", 1000, &mut lim, false).unwrap().unwrap();
        assert_eq!(p.usuario["name"], "Ana Lopez");
        assert_eq!(p.usuario["anon"], true);
        assert!(p.usuario["sub"].as_str().unwrap().starts_with("b-"));
        let c = p.cookie.unwrap();
        assert!(c.contains("HttpOnly") && c.contains("Max-Age=31536000") && !c.contains("Secure"));
        let tok = token_de(&c);
        // en disco solo el resumen, nunca el token
        assert!(!std::fs::read_to_string(d.ruta("sesiones.json")).unwrap().contains(&tok));
        assert_eq!(quien(&d, Some(&tok)).unwrap().unwrap()["name"], "Ana Lopez");
        // cambiar el nombre no abre otra sesion
        let p2 = guardar_perfil(&d, Some(&tok), "Ana M", None, false, "203.0.113.5", 2000, &mut lim, false).unwrap().unwrap();
        assert!(p2.cookie.is_none());
        assert_eq!(p2.usuario["name"], "Ana M");
        assert_eq!(p2.usuario["t"], 2000);
        assert_eq!(p2.usuario["desde"], 1000);
        // nota, mensajes
        let n = poner_nota(&d, Some(&tok), "  de   viaje ", 3000).unwrap();
        assert_eq!(n["nota"], json!({"x": "de viaje", "t": 3000}));
        assert_eq!(poner_nota(&d, Some(&tok), "  ", 4000).unwrap()["nota"], Value::Null);
        let m = poner_mensajes(&d, Some(&tok), &json!({"lotes": [9, 25, 9, -1, 21, "x", 3.5, 7, 12, 14, 18, 20], "presencia": true})).unwrap();
        assert_eq!((m["lotes"].clone(), m["presencia"].clone(), m["vistos"].clone()), (json!([7, 9, 12, 14, 18, 20]), json!(true), json!(false)));
        // sin sesion no se puede
        assert!(matches!(poner_nota(&d, None, "x", 1), Err(Error::Aviso(m)) if m == "Elige antes tu nombre"));
        // cerrar
        assert_eq!(cerrar_sesion(&d, Some(&tok), "203.0.113.5").unwrap(), "brota=; Path=/; Max-Age=0");
        assert!(quien(&d, Some(&tok)).unwrap().is_none());
        // el usuario sigue; solo se fue la sesion. Dos eventos de auditoria, integros
        let dia = Utc::now().format("%Y-%m-%d").to_string();
        let t = std::fs::read_to_string(d.raiz.join("auditoria").join(format!("auditoria-{dia}.jsonl"))).unwrap();
        assert_eq!(t.lines().count(), 2);
        assert!(t.contains("sesion_inicio") && t.contains("sesion_fin") && t.contains("203.0.113.0") && !t.contains("203.0.113.5"));
        assert_eq!(verificar_auditoria(&d, &dia).unwrap(), None);
    }

    #[test]
    fn https_marca_la_cookie_secure() {
        let (_t, d) = carpeta();
        assert!(iniciar_sesion(&d, "b-1", "1.2.3.4", true).unwrap().ends_with("; Secure"));
    }

    #[test]
    fn nombre_vacio_y_limite_de_perfiles_nuevos() {
        let (_t, d) = carpeta();
        let mut lim = LimiteNuevos::default();
        assert!(matches!(guardar_perfil(&d, None, "  \n ", None, false, "1.1.1.1", 1, &mut lim, false), Err(Error::Aviso(m)) if m == "Escribe tu nombre"));
        for i in 0..20 {
            assert!(guardar_perfil(&d, None, &format!("P{i}"), None, false, "1.1.1.1", 10 + i, &mut lim, false).is_ok());
        }
        assert!(matches!(guardar_perfil(&d, None, "P21", None, false, "1.1.1.1", 100, &mut lim, false), Err(Error::Aviso(m)) if m.starts_with("Demasiados perfiles")));
        assert!(guardar_perfil(&d, None, "Otra red", None, false, "9.9.9.9", 100, &mut lim, false).is_ok()); // otra direccion no cuenta
        assert!(guardar_perfil(&d, None, "Pasada la hora", None, false, "1.1.1.1", 4_000_000, &mut lim, false).is_ok());
    }

    #[test]
    fn sesion_de_otro_o_inventada_no_vale() {
        let (_t, d) = carpeta();
        assert!(quien(&d, Some(&"z".repeat(43))).unwrap().is_none());
        assert!(quien(&d, Some("")).unwrap().is_none());
        assert!(quien(&d, None).unwrap().is_none());
    }

    #[test]
    fn la_auditoria_detecta_cambios_y_borrados() {
        let (_t, d) = carpeta();
        let hora = Utc.with_ymd_and_hms(2026, 12, 12, 10, 0, 0).unwrap();
        for i in 0..4 {
            auditar_en(&d, "sesion_inicio", Some("b-1"), Some("10.0.0.9"), json!({"n": i, "ñ": "á"}), hora).unwrap();
        }
        assert_eq!(verificar_auditoria(&d, "2026-12-12").unwrap(), None);
        let ruta = archivo_aud(&d, "2026-12-12");
        let original = std::fs::read_to_string(&ruta).unwrap();
        let l: Vec<&str> = original.lines().collect();
        // cambiar un dato de la linea 2
        std::fs::write(&ruta, format!("{}\n{}\n{}\n{}\n", l[0], l[1].replace("\"n\": 1", "\"n\": 9"), l[2], l[3])).unwrap();
        assert_eq!(verificar_auditoria(&d, "2026-12-12").unwrap(), Some(2));
        // borrar una linea del medio
        std::fs::write(&ruta, format!("{}\n{}\n{}\n", l[0], l[2], l[3])).unwrap();
        assert_eq!(verificar_auditoria(&d, "2026-12-12").unwrap(), Some(2));
        // linea a medias al final
        std::fs::write(&ruta, format!("{}\n{}\n{}\n{}\n{{\"ts\": \"20", l[0], l[1], l[2], l[3])).unwrap();
        assert_eq!(verificar_auditoria(&d, "2026-12-12").unwrap(), Some(5));
        assert!(auditar_en(&d, "inventado", None, None, json!({}), hora).is_err());
    }

    #[test]
    fn purga_a_los_90_dias() {
        let (_t, d) = carpeta();
        for dia in ["2026-09-01", "2026-09-13", "2026-09-14", "2026-12-11"] {
            let h = Utc.with_ymd_and_hms(dia[..4].parse().unwrap(), dia[5..7].parse().unwrap(), dia[8..].parse().unwrap(), 1, 0, 0).unwrap();
            auditar_en(&d, "admin", None, None, json!({}), h).unwrap();
        }
        let hoy = Utc.with_ymd_and_hms(2026, 12, 12, 8, 0, 0).unwrap(); // limite: 2026-09-13
        assert_eq!(purgar_auditoria(&d, hoy).unwrap(), 1);
        let mut quedan: Vec<String> = std::fs::read_dir(d.raiz.join("auditoria")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        quedan.sort();
        assert_eq!(quedan, ["auditoria-2026-09-13.jsonl", "auditoria-2026-09-14.jsonl", "auditoria-2026-12-11.jsonl"]);
    }

    #[test]
    fn la_clave_existente_no_se_toca() {
        let (_t, d) = carpeta();
        std::fs::write(d.ruta("clave.json"), "{\"k\": \"abc\"}").unwrap();
        assert_eq!(clave(&d).unwrap(), "abc");
        assert_eq!(std::fs::read(d.ruta("clave.json")).unwrap(), b"{\"k\": \"abc\"}");
        let (_t2, d2) = carpeta();
        let k = clave(&d2).unwrap();
        assert_eq!(k.len(), 64);
        assert_eq!(clave(&d2).unwrap(), k);
    }

    #[test]
    fn clave_sin_k_deja_copia_antes_de_tocarla() {
        let (_t, d) = carpeta();
        std::fs::write(d.ruta("clave.json"), "{\"otra\": 1}").unwrap();
        let k = clave(&d).unwrap();
        assert_eq!(k.len(), 64);
        let copia = d.ruta(&format!("clave.json.sin-k-{}", crate::datos::hoy()));
        assert_eq!(std::fs::read(copia).unwrap(), b"{\"otra\": 1}");
    }

    #[test]
    fn la_copia_sin_k_no_pisa_la_anterior() {
        let (_t, d) = carpeta();
        for (i, texto) in ["{\"a\": 1}", "{\"b\": 2}", "{\"c\": 3}"].iter().enumerate() {
            std::fs::write(d.ruta("clave.json"), texto).unwrap();
            clave(&d).unwrap();
            let base = format!("clave.json.sin-k-{}", crate::datos::hoy());
            let nombre = if i == 0 { base } else { format!("{base}-{}", i + 1) };
            assert_eq!(std::fs::read(d.ruta(&nombre)).unwrap(), texto.as_bytes(), "copia {nombre}");
        }
    }

    #[test]
    fn al_arrancar_borra_solo_la_auditoria_vieja() {
        let (_t, d) = carpeta();
        let hoy = Utc::now();
        let vieja = hoy - Duration::days(120);
        auditar_en(&d, "admin", None, None, json!({}), vieja).unwrap();
        auditar_en(&d, "admin", None, None, json!({}), hoy - Duration::days(10)).unwrap();
        auditar_en(&d, "admin", None, None, json!({}), hoy).unwrap();
        assert_eq!(al_arrancar(&d), 1);
        assert!(!archivo_aud(&d, &vieja.format("%Y-%m-%d").to_string()).exists());
        assert_eq!(std::fs::read_dir(d.raiz.join("auditoria")).unwrap().count(), 2);
        assert_eq!(al_arrancar(&d), 0); // sin carpeta o sin nada viejo no pasa nada
        let (_t2, d2) = carpeta();
        assert_eq!(al_arrancar(&d2), 0);
    }

    #[test]
    fn archivos_rotos_no_se_sobrescriben() {
        let (_t, d) = carpeta();
        std::fs::write(d.ruta("usuarios.json"), "{no es json").unwrap();
        let mut lim = LimiteNuevos::default();
        assert!(guardar_perfil(&d, None, "Ana", None, false, "1.1.1.1", 1, &mut lim, false).is_err());
        assert_eq!(std::fs::read(d.ruta("usuarios.json")).unwrap(), b"{no es json");
    }
}
