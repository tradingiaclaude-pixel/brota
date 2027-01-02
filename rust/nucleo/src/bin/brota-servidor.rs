//! Programa de desarrollo (T23 F1): el `index.html` de siempre sobre el servidor en Rust. No va en los instaladores
//! ni sustituye a `server.py`. Como `python server.py`: los datos quedan junto al codigo, o en `BROTA_HOME`.
//!
//! Uso: `BROTA_HOME=<carpeta temporal> cargo run -p nucleo --bin brota-servidor -- 8091`
use nucleo::arranque::{self, Arranque};
use std::path::Path;

/// La version sale de `server.py`, para no escribirla en otro sitio.
const SERVIDOR_PY: &str = include_str!("../../../../server.py");

fn version() -> &'static str {
    SERVIDOR_PY.lines().find_map(|l| l.strip_prefix("VERSION = \"")?.split('"').next()).unwrap_or("0")
}

fn main() {
    let puerto = match arranque::puerto(std::env::args().nth(1).as_deref(), std::env::var("BROTA_PORT").ok().as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Brota: {e}");
            std::process::exit(1);
        }
    };
    let codigo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("la carpeta del código").to_path_buf();
    let rutas = arranque::rutas(nucleo::datos::sistema(), false, &codigo, |k| std::env::var_os(k));
    println!("Brota en http://localhost:{puerto}");
    match arranque::arrancar(Arranque { programa: None, rutas, web: codigo, incluidos: None, version: version().into(), ip: std::net::Ipv4Addr::LOCALHOST.into(), puerto, red: ("0.0.0.0".into(), arranque::PUERTO_RED) }) {
        Ok(_en_marcha) => loop {
            std::thread::park();
        },
        Err(e) => {
            eprintln!("Brota no puede arrancar en el puerto {puerto}: {e}");
            std::process::exit(1);
        }
    }
}
