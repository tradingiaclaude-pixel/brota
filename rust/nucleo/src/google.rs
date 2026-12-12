//! Entrar con Google (T23, F1 paso 3b, 2/3): lo mismo que `google_user` y `/api/login` de `server.py`.
//!
//! Este modulo no sale a la red: quien lo llama pregunta a Google (`oauth2.googleapis.com/tokeninfo`) y le
//! pasa la respuesta. Asi todas las comprobaciones se prueban sin conexion. El cliente HTTPS llega con el
//! servidor (paso 3/3). Mismos archivos que Python: `config.json` (`google_client_id`, `admins`),
//! `usuarios.json`, `sesiones.json` y la auditoria.
//!
//! Diferencias a proposito (siempre mas estrictas): sin `sub` o sin correo el token no vale (Python daba
//! un fallo suelto) y si Google no responde no se anota un acceso fallido (tampoco lo hacia Python).
use crate::cuentas::{self, Error};
use crate::datos::Datos;
use serde_json::{json, Value};

/// Que ha pasado al preguntar a Google.
#[derive(Debug)]
pub enum Consulta {
    /// Google contesta que el token es falso o caducado (HTTP 400).
    Rechazado,
    /// No se pudo hablar con Google (sin red, tiempo agotado).
    SinRed(String),
}

fn aviso_token() -> Error {
    Error::Aviso("token de Google no válido".into())
}

/// `str(x).lower() == "true"` de Python.
fn es_verdadero(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// `int(x)` de Python para un numero o un texto numerico; `None` si no se puede.
fn entero(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Comprueba la respuesta de `tokeninfo` y devuelve `{sub, email, name, picture}`.
pub fn validar_token(info: &Value, client_id: &str, ahora_s: i64) -> Result<Value, Error> {
    let aud_ok = !client_id.is_empty() && info.get("aud").and_then(|a| a.as_str()) == Some(client_id);
    let iss_ok = matches!(info.get("iss").and_then(|a| a.as_str()), Some("accounts.google.com" | "https://accounts.google.com"));
    let exp_ok = entero(info.get("exp").or(Some(&json!(0)))).is_some_and(|e| e >= ahora_s);
    let sub = info.get("sub").and_then(|s| s.as_str()).filter(|s| !s.is_empty());
    let email = info.get("email").and_then(|s| s.as_str()).filter(|s| !s.is_empty());
    let (true, true, true, true, Some(sub), Some(email)) = (aud_ok, iss_ok, es_verdadero(info.get("email_verified")), exp_ok, sub, email) else {
        return Err(aviso_token());
    };
    let name = info.get("name").and_then(|n| n.as_str()).filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| email.split('@').next().unwrap_or("").to_string());
    let picture = info.get("picture").and_then(|p| p.as_str()).unwrap_or("");
    Ok(json!({"sub": sub, "email": email.to_lowercase(), "name": name, "picture": picture}))
}

/// `es_admin`: el correo esta en la lista `admins` de `config.json` (que tiene que ser una lista).
pub fn es_admin(d: &Datos, u: &Value) -> std::io::Result<bool> {
    let cfg = d.leer("config.json", json!({}))?;
    let Some(email) = u.get("email").and_then(|e| e.as_str()).filter(|e| !e.is_empty()) else { return Ok(false) };
    Ok(cfg.get("admins").and_then(|a| a.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(email))))
}

/// `/api/login`: comprueba el token con lo que conteste `consultar`, crea o pone al dia el perfil, abre la
/// sesion y devuelve `(perfil, es_admin, cookie)`.
pub fn entrar(d: &Datos, credencial: &str, ip: &str, ahora_ms: i64, https: bool, consultar: impl FnOnce(&str) -> Result<Value, Consulta>) -> Result<(Value, bool, String), Error> {
    let client_id = d.leer("config.json", json!({}))?.get("google_client_id").and_then(|c| c.as_str()).unwrap_or("").to_string();
    let fallo = |d: &Datos| {
        if let Err(e) = cuentas::auditar(d, "login_fallido", None, Some(ip), json!({})) {
            eprintln!("aviso: no se pudo anotar el acceso fallido en la auditoria: {e}");
        }
        aviso_token()
    };
    let info = match consultar(credencial) {
        Ok(i) => i,
        Err(Consulta::Rechazado) => return Err(fallo(d)),
        Err(Consulta::SinRed(m)) => return Err(Error::Aviso(format!("No se pudo hablar con Google: {m}"))),
    };
    let u = match validar_token(&info, &client_id, ahora_ms / 1000) {
        Ok(u) => u,
        Err(_) => return Err(fallo(d)),
    };
    cuentas::guardar_cuenta_google(d, &u, ahora_ms)?;
    let cookie = cuentas::iniciar_sesion(d, u["sub"].as_str().unwrap_or(""), ip, https)?;
    let admin = es_admin(d, &u)?;
    Ok((u, admin, cookie))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ID: &str = "cliente-123.apps.googleusercontent.com";
    const AHORA: i64 = 1_800_000_000;

    fn info() -> Value {
        json!({"aud": ID, "iss": "https://accounts.google.com", "email_verified": "true", "exp": "1800003600",
               "sub": "1010", "email": "Ana.Lopez@Example.com", "name": "Ana López", "picture": "https://x/y.jpg"})
    }
    fn datos(admins: Value) -> (tempfile::TempDir, Datos) {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        d.guardar("config.json", &json!({"google_client_id": ID, "admins": admins})).unwrap();
        (t, d)
    }

    #[test]
    fn token_valido_da_el_perfil_de_python() {
        let u = validar_token(&info(), ID, AHORA).unwrap();
        assert_eq!(u, json!({"sub": "1010", "email": "ana.lopez@example.com", "name": "Ana López", "picture": "https://x/y.jpg"}));
        // booleano real y exp numerico tambien valen; sin nombre, el de antes de la arroba tal cual viene
        let mut i = info();
        i["email_verified"] = json!(true);
        i["exp"] = json!(AHORA + 5);
        i.as_object_mut().unwrap().remove("name");
        i.as_object_mut().unwrap().remove("picture");
        let u = validar_token(&i, ID, AHORA).unwrap();
        assert_eq!((u["name"].as_str(), u["picture"].as_str()), (Some("Ana.Lopez"), Some("")));
    }

    #[test]
    fn token_malo_se_rechaza() {
        let cambia = |k: &str, v: Value| {
            let mut i = info();
            i[k] = v;
            validar_token(&i, ID, AHORA).is_err()
        };
        assert!(cambia("aud", json!("otro-cliente")));
        assert!(cambia("iss", json!("https://evil.example")));
        assert!(cambia("email_verified", json!("false")));
        assert!(cambia("email_verified", json!(false)));
        assert!(cambia("exp", json!(AHORA - 1)));
        assert!(cambia("exp", json!("mañana")));
        assert!(cambia("sub", json!("")));
        assert!(cambia("email", json!(7)));
        assert!(validar_token(&info(), "", AHORA).is_err(), "sin google_client_id nadie entra");
        assert!(validar_token(&json!({}), ID, AHORA).is_err());
    }

    #[test]
    fn entrar_crea_perfil_sesion_y_se_reconoce() {
        let (_t, d) = datos(json!(["ana.lopez@example.com"]));
        let (u, admin, cookie) = entrar(&d, "tok", "203.0.113.5", AHORA * 1000, false, |c| {
            assert_eq!(c, "tok");
            Ok(info())
        })
        .unwrap();
        assert!(admin);
        assert_eq!(u["email"], "ana.lopez@example.com");
        assert!(cookie.starts_with("brota=") && cookie.contains("HttpOnly") && !cookie.contains("Secure"));
        let token = cuentas::token_de_cookie(&cookie).unwrap();
        let yo = cuentas::quien(&d, Some(&token)).unwrap().unwrap();
        assert_eq!(yo["sub"], "1010");
        assert_eq!(yo["desde"], json!(AHORA * 1000));
        assert_eq!(yo["t"], json!(AHORA * 1000));
        let claves: Vec<&String> = yo.as_object().unwrap().keys().collect();
        assert_eq!(claves, ["desde", "sub", "email", "name", "picture", "t"]);
    }

    #[test]
    fn volver_a_entrar_conserva_lo_que_habia() {
        let (_t, d) = datos(json!([]));
        let (_, admin, c1) = entrar(&d, "t", "203.0.113.5", AHORA * 1000, true, |_| Ok(info())).unwrap();
        assert!(!admin && c1.contains("Secure"));
        let tok = cuentas::token_de_cookie(&c1).unwrap();
        cuentas::poner_nota(&d, Some(&tok), "de viaje", AHORA * 1000).unwrap();
        let mut i = info();
        i["name"] = json!("Ana L.");
        entrar(&d, "t", "203.0.113.5", AHORA * 1000 + 60_000, true, |_| Ok(i)).unwrap();
        let yo = cuentas::quien(&d, Some(&tok)).unwrap().unwrap();
        assert_eq!(yo["name"], "Ana L.");
        assert_eq!(yo["nota"]["x"], "de viaje", "la nota sigue");
        assert_eq!(yo["desde"], json!(AHORA * 1000), "«desde» no cambia");
        assert_eq!(yo["t"], json!(AHORA * 1000 + 60_000));
        assert_eq!(d.leer("usuarios.json", json!({})).unwrap().as_object().unwrap().len(), 1);
    }

    #[test]
    fn token_falso_no_crea_nada_y_queda_anotado() {
        let (_t, d) = datos(json!([]));
        for consulta in [Err(Consulta::Rechazado), Ok(json!({"aud": "otro"}))] {
            let e = entrar(&d, "x", "203.0.113.5", AHORA * 1000, false, |_| consulta).unwrap_err();
            assert_eq!(e.to_string(), "token de Google no válido");
        }
        assert!(!d.ruta("usuarios.json").exists() && !d.ruta("sesiones.json").exists());
        let aud: String = std::fs::read_dir(d.ruta("auditoria")).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        assert_eq!(aud.matches("login_fallido").count(), 2);
        // sin red: aviso distinto y sin anotar un acceso fallido
        let e = entrar(&d, "x", "203.0.113.5", AHORA * 1000, false, |_| Err(Consulta::SinRed("tiempo agotado".into()))).unwrap_err();
        assert!(e.to_string().contains("tiempo agotado"));
        let aud: String = std::fs::read_dir(d.ruta("auditoria")).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        assert_eq!(aud.matches("login_fallido").count(), 2);
    }

    #[test]
    fn admins_tiene_que_ser_una_lista() {
        let (_t, d) = datos(json!("ana.lopez@example.com"));
        assert!(!es_admin(&d, &json!({"email": "ana.lopez@example.com"})).unwrap());
        assert!(!es_admin(&d, &json!({"email": ""})).unwrap());
        d.guardar("config.json", &json!({"admins": ["a@b.c"]})).unwrap();
        assert!(es_admin(&d, &json!({"email": "a@b.c"})).unwrap());
    }
}
