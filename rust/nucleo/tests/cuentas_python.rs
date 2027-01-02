//! Cuentas y sesiones entre Python y Rust (T23 F1 paso 2). Datos de prueba, nunca de nadie.
//! `herramientas/cuentas_python.py preparar` crea la carpeta (BROTA_CUENTAS_ENTRADA) con el servidor Python real;
//! aqui Rust la lee, la continua y la deja en BROTA_CUENTAS_SALIDA para que Python la compruebe.
use nucleo::cuentas::*;
use nucleo::datos::Datos;
use serde_json::json;
use std::fs;
use std::path::Path;

fn copiar(de: &Path, a: &Path) {
    fs::create_dir_all(a).unwrap();
    for e in fs::read_dir(de).unwrap() {
        let e = e.unwrap();
        let dest = a.join(e.file_name());
        if e.file_type().unwrap().is_dir() { copiar(&e.path(), &dest) } else { fs::copy(e.path(), dest).unwrap(); }
    }
}

#[test]
fn rust_continua_lo_que_empezo_python() {
    let (Some(entrada), Some(salida)) = (std::env::var_os("BROTA_CUENTAS_ENTRADA"), std::env::var_os("BROTA_CUENTAS_SALIDA")) else {
        eprintln!("sin BROTA_CUENTAS_ENTRADA/SALIDA: se omite (la prueba completa corre en CI)");
        return;
    };
    let (entrada, salida) = (Path::new(&entrada), Path::new(&salida));
    copiar(entrada, salida);
    let d = Datos::en(salida).unwrap();
    let leer = |n: &str| fs::read_to_string(salida.join(n)).unwrap().trim().to_string();
    let (ana, cierra) = (leer("token_ana.txt"), leer("token_cierra.txt"));

    // Rust da por buena la auditoria firmada por Python
    let dias: Vec<String> = fs::read_dir(salida.join("auditoria")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy()[10..20].to_string()).collect();
    assert!(!dias.is_empty());
    for dia in &dias {
        assert_eq!(verificar_auditoria(&d, dia).unwrap(), None, "Rust no da por integra la auditoria de Python del {dia}");
    }
    // y reconoce las sesiones de Python
    let u = quien(&d, Some(&ana)).unwrap().expect("Rust no reconoce la sesion de Ana");
    assert_eq!(u["name"], "Ana Pérez 😀");
    assert_eq!(u["nota"]["x"], "de viaje");
    assert!(quien(&d, Some(&cierra)).unwrap().is_some());
    // la foto y las 2 claves que puso Python
    let pic = u["picture"].as_str().unwrap().to_string();
    let vieja = pic.rsplit("id=").next().unwrap().to_string();
    assert!(nucleo::medios::es_nombre_de_media(&vieja) && salida.join("media").join(&vieja).is_file(), "Rust no ve la foto de Python");
    assert_eq!(u["claves"].as_object().unwrap().keys().collect::<Vec<_>>(), ["00000000000000a2", "00000000000000a1"]);

    // Rust escribe: nota de Ana, perfil nuevo (con su sesion), cierre de otra sesion
    poner_nota(&d, Some(&ana), "con nota de Rust", 1_800_000_000_000).unwrap();
    // Rust cambia la foto (la de Python se borra) y anade una tercera clave
    let webp = format!("data:image/webp;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"RIFF\x10\0\0\0WEBPfoto de Rust"));
    nucleo::medios::poner_foto(&d, Some(&ana), &webp).unwrap();
    assert!(!salida.join("media").join(&vieja).exists(), "la foto de Python debia borrarse");
    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    nucleo::medios::poner_clave(&d, Some(&ana), &json!({"id": "00000000000000a3", "x": "E".repeat(43), "y": "F".repeat(43)}), ahora).unwrap();
    let mut lim = LimiteNuevos::default();
    let p = guardar_perfil(&d, None, " Beto   Ñandú ", None, false, "198.51.100.23", 1_800_000_000_500, &mut lim, false).unwrap().unwrap();
    fs::write(salida.join("token_rust.txt"), token_de_cookie(&p.cookie.unwrap()).unwrap()).unwrap();
    // Rust entra con Google (la respuesta de Google es de mentira) y Python reconoce la sesion y al administrador
    d.guardar("config.json", &json!({"google_client_id": "cliente-123", "admins": ["gina@example.com"]})).unwrap();
    let exp = (ahora / 1000 + 3600).to_string();
    let (_, admin, cookie) = nucleo::google::entrar(&d, "tok", "198.51.100.23", ahora, false, |_| {
        Ok(json!({"aud": "cliente-123", "iss": "accounts.google.com", "email_verified": "true", "exp": exp, "sub": "g-1010", "email": "Gina@Example.com", "name": "Gina", "picture": ""}))
    })
    .unwrap();
    assert!(admin);
    fs::write(salida.join("token_google.txt"), token_de_cookie(&cookie).unwrap()).unwrap();
    cerrar_sesion(&d, Some(&cierra), "198.51.100.23").unwrap();
    assert!(quien(&d, Some(&cierra)).unwrap().is_none());
    assert_eq!(quien(&d, Some(&ana)).unwrap().unwrap()["nota"], json!({"x": "con nota de Rust", "t": 1_800_000_000_000i64}));
    for dia in &dias {
        assert_eq!(verificar_auditoria(&d, dia).unwrap(), None);
    }
}
