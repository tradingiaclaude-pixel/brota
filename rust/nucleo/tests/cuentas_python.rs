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

    // Rust escribe: nota de Ana, perfil nuevo (con su sesion), cierre de otra sesion
    poner_nota(&d, Some(&ana), "con nota de Rust", 1_800_000_000_000).unwrap();
    let mut lim = LimiteNuevos::default();
    let p = guardar_perfil(&d, None, " Beto   Ñandú ", "198.51.100.23", 1_800_000_000_500, &mut lim, false).unwrap();
    fs::write(salida.join("token_rust.txt"), token_de_cookie(&p.cookie.unwrap()).unwrap()).unwrap();
    cerrar_sesion(&d, Some(&cierra), "198.51.100.23").unwrap();
    assert!(quien(&d, Some(&cierra)).unwrap().is_none());
    assert_eq!(quien(&d, Some(&ana)).unwrap().unwrap()["nota"], json!({"x": "con nota de Rust", "t": 1_800_000_000_000i64}));
    for dia in &dias {
        assert_eq!(verificar_auditoria(&d, dia).unwrap(), None);
    }
}
