//! `GET /api/state`: el servidor de Python (`server.py`) y el de Rust, cada uno con su copia de los mismos
//! datos inventados en carpetas temporales, tienen que contestar lo mismo. Necesita Python en el PATH.
use nucleo::datos::Datos;
use nucleo::servidor::{escuchar, Estado};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

const DE_GOOGLE: &str = "tokenDeAnaConGoogle_00001";
const SOLO_NOMBRE: &str = "tokenDePacoSoloNombre_001";

fn hex(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn escribir(raiz: &Path, nombre: &str, v: &Value) {
    let ruta = raiz.join(nombre);
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    std::fs::write(ruta, serde_json::to_string(v).unwrap()).unwrap();
}

/// Datos inventados: dos personas con sesion (una con Google, otra solo con nombre) y lo guardado de cada una.
fn sembrar(raiz: &Path, web: bool, datos: Option<&Value>, nota: bool) {
    // sin `ytdlp_ok: false`, el servidor de Python intentaria bajar yt-dlp al arrancar
    escribir(raiz, "config.json", &json!({"ytdlp_ok": false, "web": web}));
    escribir(raiz, "usuarios.json", &json!({
        "g-ana": {"sub": "g-ana", "name": "Ana", "email": "ana@example.com"},
        "b-paco": {"sub": "b-paco", "name": "Paco", "email": "", "anon": true}
    }));
    escribir(raiz, "sesiones.json", &json!({hex(DE_GOOGLE): "g-ana", hex(SOLO_NOMBRE): "b-paco"}));
    escribir(raiz, &format!("usuarios/{}.json", &hex("g-ana")[..20]), &json!({"interests": "cosas de Ana", "rev": 7}));
    if let Some(d) = datos {
        escribir(raiz, "datos.json", d);
    }
    if nota {
        std::fs::create_dir_all(raiz.join("nota")).unwrap();
        std::fs::write(raiz.join("nota").join("Brota - lo que veo y me gusta.md"), "# inventada\n").unwrap();
    }
}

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
    let hijo = Command::new(python)
        .arg(server)
        .arg(puerto.to_string())
        .env("BROTA_HOME", raiz)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("hace falta Python");
    let hijo = Python(hijo);
    let tope = Instant::now() + Duration::from_secs(30);
    while TcpStream::connect(("127.0.0.1", puerto)).is_err() {
        assert!(Instant::now() < tope, "server.py no arranca");
        std::thread::sleep(Duration::from_millis(100));
    }
    (hijo, puerto)
}

/// Codigo y, si la respuesta es buena, su JSON. El `Host` por defecto es el de la propia direccion.
fn pedir(puerto: u16, token: Option<&str>, host: Option<&str>) -> (u16, Option<Value>) {
    let mut r = ureq::get(&format!("http://127.0.0.1:{puerto}/api/state")).timeout(Duration::from_secs(10));
    if let Some(t) = token {
        r = r.set("Cookie", &format!("brota={t}"));
    }
    if let Some(h) = host {
        r = r.set("Host", h);
    }
    match r.call() {
        Ok(r) => {
            assert_eq!(r.header("Content-Type"), Some("application/json"));
            assert_eq!(r.header("Cache-Control"), Some("no-cache"));
            (r.status(), Some(serde_json::from_reader(r.into_reader()).unwrap()))
        }
        Err(ureq::Error::Status(c, _)) => (c, None),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn state_contesta_igual_que_python() {
    // con un campo que ninguna de las dos versiones conoce: se tiene que devolver tal cual
    let lleno = json!({"history": [{"id": "abcdefghijk", "title": "Vídeo inventado ñ 😀", "channel": "Canal", "t": 1700000000000_u64}],
                       "interests": "huertos", "knobs": {"explore": 0.5}, "rev": 3, "claude": false, "campoNuevo": {"a": [1.5, null]}});
    let sin_claude = json!({"interests": "de antes del interruptor", "rev": 1});
    let casos: [(&str, bool, Option<&Value>, bool); 5] = [
        ("datos llenos", false, Some(&lleno), false),
        ("carpeta nueva", false, None, false),
        ("sin «claude» y con nota", false, Some(&sin_claude), true),
        ("sin «claude» y sin nota", false, Some(&sin_claude), false),
        ("web publica: todos invitados", true, Some(&lleno), false),
    ];
    for (nombre, web, datos, nota) in casos {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        sembrar(a.path(), web, datos, nota);
        sembrar(b.path(), web, datos, nota);
        let (_python, pp) = arrancar_python(a.path());
        let rust = escuchar(Arc::new(Estado::nuevo(Datos::en(b.path()).unwrap(), "prueba")), "127.0.0.1:0").unwrap();
        for (quien, token) in [("sin sesion", None), ("con Google", Some(DE_GOOGLE)), ("solo nombre", Some(SOLO_NOMBRE)), ("token falso", Some("tokenQueNoExiste_0000001"))] {
            let p = pedir(pp, token, None);
            let r = pedir(rust.puerto, token, None);
            assert_eq!(p.0, 200, "{nombre}, {quien}: Python");
            assert_eq!(r, p, "{nombre}, {quien}");
        }
        let p = pedir(pp, None, Some("malo.example:80"));
        assert_eq!(p.0, 403);
        assert_eq!(pedir(rust.puerto, None, Some("malo.example:80")), p, "{nombre}: Host ajeno");
        rust.parar();
    }
}
