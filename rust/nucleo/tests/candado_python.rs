//! T100: el servidor de Python (`server.py`) y el de Rust guardando A LA VEZ sobre los mismos datos inventados, en una
//! carpeta temporal. Todo guardado que contesta con su `rev` tiene que seguir ahi al final. Necesita Python en el PATH.
use nucleo::datos::Datos;
use nucleo::servidor::{escuchar, Estado};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Python(Child);
impl Drop for Python {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn arrancar_python(raiz: &Path) -> (Python, u16) {
    let puerto = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let server = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server.py");
    let python = if cfg!(windows) { "python" } else { "python3" };
    let hijo = Command::new(python).arg(server).arg(puerto.to_string()).env("BROTA_HOME", raiz).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("hace falta Python");
    let hijo = Python(hijo);
    let tope = Instant::now() + Duration::from_secs(30);
    while TcpStream::connect(("127.0.0.1", puerto)).is_err() {
        assert!(Instant::now() < tope, "server.py no arranca");
        std::thread::sleep(Duration::from_millis(100));
    }
    (hijo, puerto)
}

/// Como la pagina: lee, anade lo suyo y guarda; si otro guardo antes (409), vuelve a leer. Devuelve lo confirmado.
fn guardar_muchos(puerto: u16, quien: &str, cuantos: usize) -> Vec<String> {
    let url = format!("http://127.0.0.1:{puerto}/api/state");
    let tope = Instant::now() + Duration::from_secs(120);
    let mut hechos = Vec::new();
    while hechos.len() < cuantos {
        assert!(Instant::now() < tope, "{quien}: solo {} guardados", hechos.len());
        let r = ureq::get(&url).timeout(Duration::from_secs(20)).call().unwrap_or_else(|e| panic!("{quien}: GET {e}"));
        let mut s: Value = serde_json::from_reader(r.into_reader()).unwrap();
        let id = format!("{quien}{:07}", hechos.len());
        s["later"].as_array_mut().unwrap().push(json!({"id": id, "title": "Inventado"}));
        match ureq::post(&url).timeout(Duration::from_secs(30)).set("Content-Type", "application/json").send_string(&s.to_string()) {
            Ok(_) => hechos.push(id),
            Err(ureq::Error::Status(409, _)) => {}
            Err(e) => panic!("{quien}: POST {e}"),
        }
    }
    hechos
}

#[test]
fn python_y_rust_a_la_vez_no_pierden_nada() {
    let casa = tempfile::tempdir().unwrap();
    // sin `ytdlp_ok: false`, el servidor de Python intentaria bajar yt-dlp al arrancar
    std::fs::write(casa.path().join("config.json"), r#"{"ytdlp_ok": false}"#).unwrap();
    // con peso: leer y escribir tarda lo bastante como para que los dos se crucen
    let historial: Vec<Value> = (0..500).map(|i| json!({"id": format!("hist{i:07}"), "title": "Vídeo inventado con un título largo ".repeat(6)})).collect();
    std::fs::write(casa.path().join("datos.json"), json!({"history": historial, "later": [], "rev": 1, "claude": false}).to_string()).unwrap();
    let (_python, pp) = arrancar_python(casa.path());
    let rust = escuchar(Arc::new(Estado::nuevo(Datos::en(casa.path()).unwrap(), "prueba")), "127.0.0.1:0").unwrap();
    let pr = rust.puerto;
    // cuatro a la vez, dos por servidor: asi se cruzan muchas veces
    let hilos: Vec<_> = [(pp, "py-1"), (pr, "rs-1"), (pp, "py-2"), (pr, "rs-2")].into_iter().map(|(p, q)| std::thread::spawn(move || guardar_muchos(p, q, 60))).collect();
    let confirmados: Vec<String> = hilos.into_iter().flat_map(|h| h.join().unwrap()).collect();
    rust.parar();
    let s: Value = serde_json::from_slice(&std::fs::read(casa.path().join("datos.json")).unwrap()).unwrap();
    let quedan: HashSet<&str> = s["later"].as_array().unwrap().iter().filter_map(|v| v["id"].as_str()).collect();
    let perdidos: Vec<&String> = confirmados.iter().filter(|i| !quedan.contains(i.as_str())).collect();
    println!("confirmados {}, perdidos {}, rev {}", confirmados.len(), perdidos.len(), s["rev"]);
    assert!(perdidos.is_empty(), "{} de {} confirmados y perdidos: {perdidos:?}", perdidos.len(), confirmados.len());
}

#[test]
fn la_auditoria_de_python_y_la_de_rust_a_la_vez_no_rompen_la_cadena() {
    let casa = tempfile::tempdir().unwrap();
    let d = Datos::en(casa.path()).unwrap();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let python = if cfg!(windows) { "python" } else { "python3" };
    // Python no para hasta que Rust ha anotado lo suyo: asi se cruzan siempre, sin depender de lo rapida que sea la maquina
    let guion = "import os, sys, time; sys.path.insert(0, sys.argv[1]); import server\nprint('listo', flush=True)\nn = 0\nwhile n < 300 or not os.path.exists(sys.argv[2]):\n    server.auditar('admin', accion='python', n=n); n += 1; time.sleep(0.005)\nprint(n, flush=True)";
    let basta = casa.path().join("basta");
    let mut hijo = Python(Command::new(python).args(["-X", "utf8", "-c", guion]).arg(&raiz).arg(&basta).env("BROTA_HOME", casa.path()).stdout(Stdio::piped()).spawn().expect("hace falta Python"));
    let mut salida = std::io::BufReader::new(hijo.0.stdout.take().unwrap());
    let mut listo = String::new();
    std::io::BufRead::read_line(&mut salida, &mut listo).unwrap();
    assert_eq!(listo.trim(), "listo");
    let de_rust = 40;
    for n in 0..de_rust {
        nucleo::cuentas::auditar(&d, "admin", None, None, json!({"accion": "rust", "n": n})).unwrap();
        std::thread::sleep(Duration::from_millis(3)); // deja hueco al otro, que reintenta cada 10 ms
    }
    std::fs::write(&basta, "").unwrap();
    let mut cuenta = String::new();
    std::io::BufRead::read_line(&mut salida, &mut cuenta).unwrap();
    let de_python: usize = cuenta.trim().parse().expect("python no dice cuantas anoto");
    let fin = hijo.0.wait().unwrap();
    assert!(fin.success(), "python falló: {fin}");
    let dias: Vec<_> = std::fs::read_dir(casa.path().join("auditoria")).unwrap().map(|x| x.unwrap().file_name().into_string().unwrap()).collect();
    let mut lineas = 0;
    for n in &dias {
        let dia = n.trim_start_matches("auditoria-").trim_end_matches(".jsonl");
        assert_eq!(nucleo::cuentas::verificar_auditoria(&d, dia).unwrap(), None, "cadena rota en {n}");
        lineas += std::fs::read_to_string(casa.path().join("auditoria").join(n)).unwrap().lines().count();
    }
    println!("de python {de_python}, de rust {de_rust}");
    assert_eq!(lineas, de_python + de_rust);
}
