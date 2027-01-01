//! `GET` y `POST /api/state`: el servidor de Python (`server.py`) y el de Rust, cada uno con su copia de los mismos
//! datos inventados en carpetas temporales, tienen que contestar y escribir lo mismo. Necesita Python en el PATH.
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

// ---------- `POST /api/state` ----------

fn enviar(puerto: u16, token: Option<&str>, tipo: &str, cuerpo: &str, host: Option<&str>) -> (u16, Option<Value>) {
    let mut r = ureq::post(&format!("http://127.0.0.1:{puerto}/api/state")).timeout(Duration::from_secs(20)).set("Content-Type", tipo);
    if let Some(t) = token {
        r = r.set("Cookie", &format!("brota={t}"));
    }
    if let Some(h) = host {
        r = r.set("Host", h);
    }
    let r = match r.send_string(cuerpo) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(e) => panic!("{e}"),
    };
    let codigo = r.status();
    // las paginas de error de Python son HTML y las de Rust van vacias: solo se compara el JSON
    let json = (r.header("Content-Type") == Some("application/json")).then(|| serde_json::from_reader(r.into_reader()).unwrap());
    (codigo, json)
}

/// Solo la cabecera, anunciando un largo que no se manda (para el 413 sin subir 4 MB).
fn anunciar(puerto: u16, largo: &str) -> String {
    use std::io::{BufRead, Write};
    let mut s = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(s, "POST /api/state HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\nContent-Type: application/json\r\nContent-Length: {largo}\r\nConnection: close\r\n\r\n").unwrap();
    let mut linea = String::new();
    std::io::BufReader::new(s).read_line(&mut linea).unwrap();
    linea.split(' ').nth(1).unwrap_or_default().to_string()
}

/// Todo lo que un guardado puede tocar: nombre y bytes.
fn disco(raiz: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut sal = std::collections::BTreeMap::new();
    let mut falta: Vec<_> = ["datos.json", "usuarios", "copias", "nota"].iter().map(|n| raiz.join(n)).collect();
    // ni un temporal olvidado, se llame como se llame
    falta.extend(std::fs::read_dir(raiz).unwrap().map(|e| e.unwrap().path()).filter(|r| r.extension().is_some_and(|x| x == "tmp")));
    while let Some(r) = falta.pop() {
        let nombre = r.strip_prefix(raiz).unwrap().to_string_lossy().replace('\\', "/");
        if r.is_dir() {
            sal.insert(format!("{nombre}/"), Vec::new());
            falta.extend(std::fs::read_dir(&r).unwrap().map(|e| e.unwrap().path()));
        } else if r.is_file() {
            sal.insert(nombre, std::fs::read(&r).unwrap());
        }
    }
    sal
}

struct Pareja {
    a: tempfile::TempDir,
    b: tempfile::TempDir,
    _python: Python,
    pp: u16,
    rust: nucleo::servidor::Servidor,
}

fn pareja(web: bool, datos: Option<&Value>) -> Pareja {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    sembrar(a.path(), web, datos, true);
    sembrar(b.path(), web, datos, true);
    let (_python, pp) = arrancar_python(a.path());
    let rust = escuchar(Arc::new(Estado::nuevo(Datos::en(b.path()).unwrap(), "prueba")), "127.0.0.1:0").unwrap();
    Pareja { a, b, _python, pp, rust }
}

impl Pareja {
    /// La misma peticion a los dos: misma respuesta y mismos archivos despues. Devuelve el codigo.
    fn igual(&self, que: &str, token: Option<&str>, tipo: &str, cuerpo: &str, host: Option<&str>) -> u16 {
        let p = enviar(self.pp, token, tipo, cuerpo, host);
        let r = enviar(self.rust.puerto, token, tipo, cuerpo, host);
        assert_eq!(r, p, "{que}: respuesta");
        self.mismos_archivos(que);
        p.0
    }

    fn json(&self, que: &str, token: Option<&str>, v: &Value) -> u16 {
        self.igual(que, token, "application/json", &v.to_string(), None)
    }

    fn mismos_archivos(&self, que: &str) {
        let (a, b) = (disco(self.a.path()), disco(self.b.path()));
        assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>(), "{que}: archivos");
        for (k, v) in &a {
            assert_eq!(String::from_utf8_lossy(&b[k]), String::from_utf8_lossy(v), "{que}: {k}");
        }
    }
}

fn guardado() -> Value {
    json!({"history": [], "blocked": ["Uno", "Dos"], "blockedIds": {"Uno": "UC1", "Dos": "UC2"}, "noShorts": true,
           "subsSeen": {"UC4": "20261201"}, "campoNuevo": {"a": [1.5, null]}, "interests": "huertos", "rev": 3, "claude": true})
}

fn video(n: usize) -> Value {
    json!({"id": format!("video{n:06}"), "title": format!("Vídeo {n} ñ 😀 \"comillas\""), "channel": format!("Canal {}", n % 7), "t": 1_700_000_000_000_u64 + n as u64 * 3_600_000})
}

/// Lo que manda la pagina, con todo relleno y mas de lo que cabe.
fn pagina(rev: u64) -> Value {
    let videos: Vec<Value> = (0..505).map(video).collect();
    let canales: Vec<Value> = (0..3).map(|n| json!({"id": format!("UC{n}"), "name": format!("Canal {n}")})).collect();
    json!({"history": videos, "liked": [video(1), video(2), {"id": "x", "title": "sin canal"}], "blocked": ["Uno"], "interests": "é".repeat(400),
           "subs": canales, "later": [video(3)], "hidden": ["a"], "skips": ["b"], "knobs": {"explore": 0.5, "fresh": 1e-7}, "wb": {"k": true},
           "insights": {"d": 12345678901234567_u64}, "lists": [{"name": "Mi lista", "items": []}], "shown": (0..200).collect::<Vec<_>>(), "genes": {},
           "rev": rev, "claude": true, "cursos": {"UC1": "ñ"}, "prueba": {"de": "Ana"},
           "fed": ["http://casa.local:8090", "https://ejemplo.org/", "http://mal/ruta", "ftp://no", 5],
           "reglas": [{"src": "más ".repeat(60), "t": 5}, "no", {"t": 1.5}], "campoQueSeDescarta": 1})
}

#[test]
fn guardar_escribe_lo_mismo_que_python() {
    let p = pareja(false, Some(&guardado()));
    assert_eq!(p.json("guardado completo", None, &pagina(3)), 200);
    let datos: Value = serde_json::from_slice(&std::fs::read(p.b.path().join("datos.json")).unwrap()).unwrap();
    assert_eq!((&datos["noShorts"], &datos["subsSeen"], &datos["blockedIds"]), (&json!(true), &json!({"UC4": "20261201"}), &json!({"Uno": "UC1"})));
    assert_eq!(p.json("rev vieja", None, &pagina(3)), 409);
    assert_eq!(p.json("parcial", None, &json!({"rev": 4, "interests": 7})), 200);
    assert_eq!(p.json("sin rev", None, &json!({})), 409);
    assert_eq!(p.json("cursos demasiado grandes", None, &json!({"rev": 5, "claude": true, "cursos": {"c": "ñ".repeat(200_000)}, "lists": "no"})), 200);
    assert_eq!(p.json("nota apagada", None, &json!({"rev": 6, "claude": false})), 200);
    assert_eq!(p.json("con Google, su archivo y sin nota", Some(DE_GOOGLE), &pagina(7)), 200);
    assert_eq!(p.json("solo nombre: como sin cuenta", Some(SOLO_NOMBRE), &pagina(7)), 200);
    // «Ocultar Shorts» que manda la web se guarda; si no es verdadero/falso, se queda lo que habia
    let rev = |p: &Pareja| serde_json::from_slice::<Value>(&std::fs::read(p.b.path().join("datos.json")).unwrap()).unwrap()["rev"].as_u64().unwrap();
    let leer = |p: &Pareja| serde_json::from_slice::<Value>(&std::fs::read(p.b.path().join("datos.json")).unwrap()).unwrap();
    assert_eq!(p.json("noShorts apagado", None, &json!({"rev": rev(&p), "noShorts": false})), 200);
    assert_eq!(leer(&p)["noShorts"], json!(false));
    assert_eq!(p.json("noShorts que no es booleano", None, &json!({"rev": rev(&p), "noShorts": "no"})), 200);
    assert_eq!(leer(&p)["noShorts"], json!(false));
    assert_eq!(p.json("sin noShorts", None, &json!({"rev": rev(&p)})), 200);
    assert_eq!(leer(&p)["noShorts"], json!(false));
    // lo visto en «Suscripciones» que manda la web se guarda; si no es un objeto, se queda lo que habia
    assert_eq!(p.json("subsSeen de la pagina", None, &json!({"rev": rev(&p), "subsSeen": {"UC9": ["z"]}})), 200);
    let datos: Value = serde_json::from_slice(&std::fs::read(p.b.path().join("datos.json")).unwrap()).unwrap();
    assert_eq!(datos["subsSeen"], json!({"UC9": ["z"]}));
    assert_eq!(p.json("subsSeen que no es un objeto", None, &json!({"rev": rev(&p), "subsSeen": [1]})), 200);
    let datos: Value = serde_json::from_slice(&std::fs::read(p.b.path().join("datos.json")).unwrap()).unwrap();
    assert_eq!(datos["subsSeen"], json!({"UC9": ["z"]}));
    p.rust.parar();
}

#[test]
fn guardar_falla_igual_que_python() {
    let p = pareja(false, Some(&guardado()));
    for (que, tipo, cuerpo, codigo) in [
        ("tipo", "text/plain", "{}", 415),
        ("no es JSON", "application/json", "{", 400),
        ("no es un objeto", "application/json", "[1]", 400),
        ("historial imposible", "application/json", r#"{"history": 5, "rev": 3}"#, 500),
        ("desbloquear sin lista", "application/json", r#"{"blocked": null, "rev": 3}"#, 500),
    ] {
        assert_eq!(p.igual(que, None, tipo, cuerpo, None), codigo, "{que}");
    }
    assert_eq!(p.igual("Host ajeno", None, "application/json", "{}", Some("malo.example:80")), 403);
    // un largo que no es un numero ya lo rechaza tiny_http (desde la 0.12.2, por seguridad) con un 400, sin llegar a Brota
    for (largo, rust) in [("4194305", "413"), ("-1", "400")] {
        assert_eq!(anunciar(p.pp, largo), "413");
        assert_eq!(anunciar(p.rust.puerto, largo), rust);
    }
    p.mismos_archivos("tras los rechazos");

    // falla a mitad de escritura: no se puede crear el `.tmp` y lo anterior queda intacto
    let antes = std::fs::read(p.b.path().join("datos.json")).unwrap();
    // los dos ponen su pid en el nombre del `.tmp` (varios programas a la vez)
    let tmps = [std::process::id(), p._python.0.id()].map(|pid| format!("datos.json.{pid}.tmp"));
    for r in [p.a.path(), p.b.path()] {
        tmps.iter().for_each(|t| std::fs::create_dir(r.join(t)).unwrap());
    }
    assert_eq!(p.json("no se puede escribir", None, &pagina(3)), 500);
    assert_eq!(std::fs::read(p.b.path().join("datos.json")).unwrap(), antes);
    for r in [p.a.path(), p.b.path()] {
        tmps.iter().for_each(|t| std::fs::remove_dir(r.join(t)).unwrap());
    }

    // falla la nota: los datos ya estan guardados y los dos avisan con un 500
    for r in [p.a.path(), p.b.path()] {
        let nota = r.join("nota").join("Brota - lo que veo y me gusta.md");
        std::fs::remove_file(&nota).unwrap();
        std::fs::create_dir(nota).unwrap();
    }
    assert_eq!(p.json("no se puede escribir la nota", None, &pagina(3)), 500);
    p.rust.parar();

    let p = pareja(true, Some(&guardado()));
    assert_eq!(p.json("invitado sin cuenta: no se guarda", None, &pagina(3)), 200);
    p.rust.parar();
}
