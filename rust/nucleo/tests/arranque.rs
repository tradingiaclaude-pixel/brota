//! El arranque de `brota-servidor` frente al de `server.py`: rutas, puerto, donde escucha y puerto ocupado.
//! Todo con carpetas de usuario inventadas: nunca los datos, la boveda ni el puerto de nadie. Necesita Python en el PATH.
use nucleo::arranque::{self, Arranque, Rutas};
use nucleo::servidor::ip_de_red;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

fn codigo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

/// Las variables que miran las dos versiones, todas dentro de `raiz`.
fn entorno(raiz: &Path) -> HashMap<&'static str, OsString> {
    ["APPDATA", "USERPROFILE", "HOME", "XDG_DATA_HOME"].into_iter().map(|k| (k, raiz.join(k).into_os_string())).collect()
}

fn con_entorno(c: &mut Command, vars: &HashMap<&'static str, OsString>) {
    for k in ["BROTA_HOME", "BROTA_PORT", "APPDATA", "USERPROFILE", "HOME", "XDG_DATA_HOME"] {
        match vars.get(k) {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c.env("PYTHONDONTWRITEBYTECODE", "1").env("PYTHONUNBUFFERED", "1").env("PYTHONUTF8", "1");
}

/// Lo que calcula `server.py` al importarlo (como programa instalado o no).
fn rutas_de_python(instalado: bool, vars: &HashMap<&'static str, OsString>) -> Value {
    let guion = "import json, sys\nif sys.argv[2] == '1': sys.frozen = True\nsys.path.insert(0, sys.argv[1])\nimport server as s\n\
                 print(json.dumps({'datos': s.HOME, 'nota': s.NOTA, 'viejo': s.VIEJO if s.REAL else None, 'puerto': s.PORT}))";
    let mut c = Command::new(PYTHON);
    c.args(["-c", guion]).arg(codigo()).arg(if instalado { "1" } else { "0" });
    con_entorno(&mut c, vars);
    let o = c.output().expect("hace falta Python");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
fn las_rutas_y_el_puerto_son_los_de_python() {
    // (nombre, instalado, BROTA_HOME, BROTA_PORT)
    let casos = [
        ("desarrollo", false, None, None),
        ("desarrollo con BROTA_HOME", false, Some("propia"), Some("8123")),
        ("instalado", true, None, Some("")),
        ("instalado con BROTA_HOME", true, Some("propia"), None),
        ("instalado con BROTA_HOME vacio", true, Some(""), None),
    ];
    for (nombre, instalado, brota_home, brota_port) in casos {
        let t = tempfile::tempdir().unwrap();
        let mut vars = entorno(t.path());
        if let Some(h) = brota_home {
            vars.insert("BROTA_HOME", if h.is_empty() { OsString::new() } else { t.path().join(h).into_os_string() });
        }
        if let Some(p) = brota_port {
            vars.insert("BROTA_PORT", p.into());
        }
        let py = rutas_de_python(instalado, &vars);
        let r = arranque::rutas(nucleo::datos::sistema(), instalado, &codigo(), |k| vars.get(k).cloned());
        let ruta = |k: &str| py[k].as_str().map(PathBuf::from);
        let esperado = Rutas { datos: ruta("datos").unwrap(), nota: ruta("nota").unwrap(), viejo: ruta("viejo") };
        assert_eq!(r, esperado, "{nombre}");
        assert_eq!(u64::from(arranque::puerto(None, brota_port).unwrap()), py["puerto"].as_u64().unwrap(), "{nombre}");
        // fuera del codigo, nada sale de la carpeta inventada
        for x in [Some(&r.datos), Some(&r.nota), r.viejo.as_ref()].into_iter().flatten() {
            assert!(x.starts_with(t.path()) || (!instalado && brota_home.is_none() && x.starts_with(codigo())), "{nombre}: {x:?}");
        }
    }
}

#[test]
fn las_carpetas_de_cada_sistema_y_el_puerto() {
    let vars = |k: &str| match k {
        "APPDATA" => Some(OsString::from("/inventada/Roaming")),
        "USERPROFILE" => Some(OsString::from("/inventada/perfil")),
        "HOME" => Some(OsString::from("/inventada/casa")),
        _ => None,
    };
    for (sistema, datos, casa) in [
        ("windows", "/inventada/Roaming/Brota", "/inventada/perfil"),
        ("macos", "/inventada/casa/Library/Application Support/Brota", "/inventada/casa"),
        ("linux", "/inventada/casa/.local/share/Brota", "/inventada/casa"),
    ] {
        let r = arranque::rutas(sistema, true, Path::new("/codigo"), vars);
        assert_eq!(r.datos, Path::new(datos));
        assert_eq!(r.nota, Path::new(casa).join("Documents/Nexo - Memoria/01 Notas/Brota - lo que veo y me gusta.md"));
        assert_eq!(r.viejo, Some(Path::new(casa).join("Documents/Brota/datos.json")));
    }
    assert_eq!(arranque::puerto(None, None), Ok(8090));
    assert_eq!(arranque::puerto(None, Some("8123")), Ok(8123));
    assert_eq!(arranque::puerto(Some("8091"), Some("8123")), Ok(8091));
    assert!(arranque::puerto(Some("ocho"), None).is_err());
    assert!(arranque::puerto(Some("8091"), Some("ocho")).is_err());
}

struct Proceso(Child);
impl Drop for Proceso {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn puerto_libre() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn abierto(dir: &str, puerto: u16) -> bool {
    let a: SocketAddr = format!("{dir}:{puerto}").parse().unwrap();
    TcpStream::connect_timeout(&a, Duration::from_millis(700)).is_ok()
}

fn esperar(que: &str, mut listo: impl FnMut() -> bool) {
    let tope = Instant::now() + Duration::from_secs(30);
    while !listo() {
        assert!(Instant::now() < tope, "{que}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Arranca `server.py` o `brota-servidor`, siempre con una carpeta de datos temporal y sin bajar yt-dlp.
fn lanzar(rust: bool, raiz: &Path, argumento: Option<&str>, brota_port: Option<&str>) -> Proceso {
    std::fs::write(raiz.join("config.json"), r#"{"ytdlp_ok": false}"#).unwrap();
    let mut c = if rust {
        Command::new(env!("CARGO_BIN_EXE_brota-servidor"))
    } else {
        let mut c = Command::new(PYTHON);
        c.arg(codigo().join("server.py"));
        c
    };
    let mut vars = entorno(raiz);
    vars.insert("BROTA_HOME", raiz.into());
    if let Some(p) = brota_port {
        vars.insert("BROTA_PORT", p.into());
    }
    con_entorno(&mut c, &vars);
    c.args(argumento).stdout(Stdio::piped()).stderr(Stdio::null());
    Proceso(c.spawn().expect("no arranca"))
}

#[test]
fn arranca_y_falla_como_python() {
    let indice = std::fs::read(codigo().join("index.html")).unwrap();
    for rust in [false, true] {
        let nombre = if rust { "rust" } else { "python" };
        for por_variable in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let puerto = puerto_libre();
            let texto = puerto.to_string();
            let mut p = lanzar(rust, t.path(), (!por_variable).then_some(texto.as_str()), por_variable.then_some(texto.as_str()));
            let mut linea = String::new();
            BufReader::new(p.0.stdout.take().unwrap()).read_line(&mut linea).unwrap();
            assert_eq!(linea.trim_end(), format!("Brota en http://localhost:{puerto}"), "{nombre}");
            esperar("no escucha", || abierto("127.0.0.1", puerto));
            let r = ureq::get(&format!("http://127.0.0.1:{puerto}/")).timeout(Duration::from_secs(10)).call().unwrap();
            let mut pagina = Vec::new();
            std::io::Read::read_to_end(&mut r.into_reader(), &mut pagina).unwrap();
            assert!(pagina == indice, "{nombre}: la pagina no es index.html");
            // solo este ordenador: ni por la direccion de la red de casa
            if let Some(ip) = ip_de_red() {
                assert!(!abierto(&ip, puerto), "{nombre} escucha en la red");
            }
        }
        // puerto ocupado y BROTA_PORT que no es un numero: se sale con error, sin buscar otro
        let ocupado = TcpListener::bind("127.0.0.1:0").unwrap();
        let texto = ocupado.local_addr().unwrap().port().to_string();
        for (argumento, variable) in [(Some(texto.as_str()), None), (None, Some("ocho"))] {
            let t = tempfile::tempdir().unwrap();
            let mut p = lanzar(rust, t.path(), argumento, variable);
            let mut estado = None;
            esperar("sigue en marcha", || {
                estado = p.0.try_wait().unwrap();
                estado.is_some()
            });
            assert!(!estado.unwrap().success(), "{nombre}");
        }
    }
}

fn pedir_red(puerto: u16, on: bool) -> Result<Value, u16> {
    match ureq::post(&format!("http://127.0.0.1:{puerto}/api/red")).timeout(Duration::from_secs(10)).set("Content-Type", "application/json").send_string(&json!({"on": on}).to_string()) {
        Ok(r) => Ok(serde_json::from_reader(r.into_reader()).unwrap()),
        Err(ureq::Error::Status(c, _)) => Err(c),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn la_red_de_casa_se_reabre_se_cierra_y_no_comparte_puerto() {
    // en `0.0.0.0` solo en CI: en un ordenador de casa, Windows preguntaria por el cortafuegos
    let mut direcciones = vec!["127.0.0.1"];
    if std::env::var_os("CI").is_some() {
        direcciones.push("0.0.0.0");
    }
    for direccion in direcciones {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("config.json"), r#"{"ytdlp_ok": false, "red": true}"#).unwrap();
        let red = puerto_libre();
        let rutas = Rutas { datos: t.path().into(), nota: t.path().join("nota/nota.md"), viejo: None };
        let (principal, estado) = arranque::arrancar(Arranque { programa: None, rutas, web: codigo(), incluidos: None, version: "0".into(), ip: std::net::Ipv4Addr::LOCALHOST.into(), puerto: 0, red: (direccion.into(), red) }).unwrap();
        assert!(abierto("127.0.0.1", red), "{direccion}: estaba encendida y no se reabre");
        assert_eq!(pedir_red(principal.puerto, false), Ok(json!({"red": ""})));
        esperar("el puerto de la red sigue abierto", || !abierto("127.0.0.1", red));
        assert_eq!(estado.datos.leer("config.json", json!({})).unwrap()["red"], json!(false));
        let url = pedir_red(principal.puerto, true).unwrap();
        assert!(url["red"].as_str().unwrap().ends_with(&format!(":{red}/")), "{url}");
        // /api/config dice la misma direccion mientras esta abierta
        let config: Value = serde_json::from_str(&ureq::get(&format!("http://127.0.0.1:{}/api/config", principal.puerto)).call().unwrap().into_string().unwrap()).unwrap();
        assert_eq!(config["red"], url["red"]);
        assert!(abierto("127.0.0.1", red));
        assert_eq!(pedir_red(principal.puerto, false), Ok(json!({"red": ""})));
        // puerto ocupado: error, como en Python
        esperar("el puerto de la red sigue abierto", || TcpListener::bind((direccion, red)).is_ok());
        let ocupado = TcpListener::bind((direccion, red)).unwrap();
        assert_eq!(pedir_red(principal.puerto, true), Err(500));
        drop(ocupado);
        principal.cerrar();
    }
}

#[test]
fn el_instalado_se_lleva_los_datos_de_desarrollo_una_sola_vez() {
    let t = tempfile::tempdir().unwrap();
    let viejo = t.path().join("viejo.json");
    std::fs::write(&viejo, "{\"rev\": 4}").unwrap();
    let datos = t.path().join("datos");
    std::fs::create_dir_all(&datos).unwrap();
    std::fs::write(datos.join("config.json"), r#"{"ytdlp_ok": false}"#).unwrap();
    let abrir = || {
        let rutas = Rutas { datos: datos.clone(), nota: datos.join("nota.md"), viejo: Some(viejo.clone()) };
        arranque::arrancar(Arranque { programa: None, rutas, web: codigo(), incluidos: None, version: "0".into(), ip: std::net::Ipv4Addr::LOCALHOST.into(), puerto: 0, red: ("127.0.0.1".into(), 0) }).unwrap().0.cerrar();
    };
    abrir();
    assert_eq!(std::fs::read(datos.join("datos.json")).unwrap(), b"{\"rev\": 4}");
    std::fs::write(&viejo, "{\"rev\": 9}").unwrap();
    abrir();
    assert_eq!(std::fs::read(datos.join("datos.json")).unwrap(), b"{\"rev\": 4}");
}
