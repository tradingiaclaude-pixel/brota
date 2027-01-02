//! Solo para `herramientas/contra_rust.py`: el servidor de Rust, pero lo que preguntaria a internet (Google, YouTube) se lo
//! pregunta a la prueba, que escucha en este mismo ordenador. Es un ejemplo: no se compila con Brota ni va en los instaladores.
//!
//! Uso: `BROTA_HOME=<carpeta temporal> BROTA_PRUEBAS=<puerto de la prueba> servidor_pruebas <puerto>`
use nucleo::datos::Datos;
use nucleo::google::Consulta;
use nucleo::servidor::{escuchar, Estado};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

/// `Ok(texto)` o el codigo de error (`None` = sin conexion).
fn preguntar(puerto: &str, que: &str, x: &str) -> Result<String, Option<u16>> {
    let r = ureq::post(&format!("http://127.0.0.1:{puerto}/")).send_string(&json!({"que": que, "x": x}).to_string()).expect("la prueba contesta");
    let v: Value = serde_json::from_reader(r.into_reader()).expect("la prueba contesta en JSON");
    match v["ok"].as_str() {
        Some(t) => Ok(t.to_string()),
        None => Err(v["codigo"].as_u64().map(|c| c as u16).filter(|c| *c > 0)),
    }
}

fn main() {
    let casa = std::env::var("BROTA_HOME").expect("BROTA_HOME: una carpeta temporal");
    let prueba = std::env::var("BROTA_PRUEBAS").expect("BROTA_PRUEBAS: el puerto de la prueba");
    let puerto = std::env::args().nth(1).expect("el puerto");
    let codigo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("la carpeta del código");
    let mut e = Estado::nuevo(Datos::en(Path::new(&casa)).expect("la carpeta de datos"), "0.0.0").con_web(codigo.to_path_buf());
    let (a, b, c) = (prueba.clone(), prueba.clone(), prueba);
    e.consultar = Box::new(move |t| match preguntar(&a, "google", t) {
        Ok(x) => serde_json::from_str(&x).map_err(|x| Consulta::SinRed(x.to_string())),
        Err(_) => Err(Consulta::Rechazado),
    });
    e.obtener = Box::new(move |url, _, _, _| preguntar(&b, "url", url).map(String::into_bytes));
    e.obtener_publico = Box::new(|_, _, _, _| Err(None));
    e.ytdlp = Box::new(move |args| preguntar(&c, "ytdlp", &args.join(" ")).unwrap_or_default());
    e.bajar_ytdlp = Box::new(|| {});
    let _servidor = escuchar(Arc::new(e), &format!("127.0.0.1:{puerto}")).expect("el puerto está libre");
    loop {
        std::thread::park();
    }
}
