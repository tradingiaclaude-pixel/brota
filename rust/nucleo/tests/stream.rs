//! `GET /api/stream`: Python (server.py) y Rust, cada uno en su servidor de verdad, piden a la vez al mismo «YouTube» de
//! mentira (en este ordenador) y tienen que contestar lo mismo, byte a byte. Sin red. Necesita `python`.
use nucleo::datos::Datos;
use nucleo::servidor::{escuchar, Estado};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

const TOTAL: usize = 5 * 1024 * 1024 + 123;

fn byte(i: usize) -> u8 {
    (i % 251) as u8
}

/// Un origen de video: atiende `&range=a-b` como YouTube. Segun la ruta, falla de distintas maneras.
fn origen(mut s: TcpStream) {
    let mut pet = [0; 4096];
    let n = s.read(&mut pet).unwrap_or(0);
    let pet = String::from_utf8_lossy(&pet[..n]).to_string();
    let ruta = pet.split_whitespace().nth(1).unwrap_or("").to_string();
    let cabeza = |s: &mut TcpStream, estado: &str, largo: usize, mas: &str| {
        let _ = s.write_all(format!("HTTP/1.1 {estado}\r\nContent-Length: {largo}\r\n{mas}Connection: close\r\n\r\n").as_bytes());
    };
    if ruta.starts_with("/caducado") {
        return cabeza(&mut s, "403 Forbidden", 0, "");
    }
    if ruta.starts_with("/salto") {
        let destino = ruta.replacen("/salto", "/video", 1);
        return cabeza(&mut s, "302 Found", 0, &format!("Location: {destino}\r\n"));
    }
    let Some((a, b)) = ruta.rsplit_once("&range=").and_then(|(_, r)| r.split_once('-')) else { return cabeza(&mut s, "400 Bad Request", 0, "") };
    let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse::<usize>().unwrap().min(TOTAL - 1));
    let datos: Vec<u8> = (a..=b).map(byte).collect();
    cabeza(&mut s, "200 OK", datos.len(), "");
    let hasta = if ruta.starts_with("/corte") { datos.len() / 2 } else { datos.len() };
    let _ = s.write_all(&datos[..hasta]);
}

fn levantar_origen() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let puerto = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || origen(s));
        }
    });
    puerto
}

fn caso(nombre: &str, ruta: &str, rango: Option<&str>, yt: Value) -> Value {
    json!({"nombre": nombre, "ruta": ruta, "rango": rango, "yt": yt, "http": [], "ips": {}, "invitado": false, "veces": 1})
}

fn casos(puerto: u16) -> Vec<Value> {
    let enlace = |tipo: &str, clen: &str| format!("http://127.0.0.1:{puerto}/{tipo}?sig=x{clen}");
    let formatos = |tipo: &str| {
        let clen = format!("&clen={TOTAL}");
        json!([["-J", json!({"title": "v", "requested_formats": [{"url": enlace(tipo, &clen), "available_at": 1}, {"url": enlace(tipo, &clen)}]}).to_string()]])
    };
    let de = |nombre: &str, parte: &str, rango: Option<&str>| caso(nombre, &format!("/api/stream?id=abcdefghijk&part={parte}"), rango, formatos("video"));
    let fin = format!("bytes={}-", TOTAL - 1);
    let fuera = format!("bytes={TOTAL}-");
    let mut l = vec![
        de("imagen sin Range", "v", None),
        de("sonido sin Range", "a", None),
        de("Range normal", "v", Some("bytes=100-199")),
        de("Range abierto", "v", Some("bytes=3000000-")),
        de("mas de 2 MB", "a", Some("bytes=10-4000000")),
        de("pasa del final", "v", Some("bytes=5000000-99999999")),
        de("ultimo byte", "v", Some(&fin)),
        de("fuera de tamano", "v", Some(&fuera)),
        de("Range enorme", "v", Some("bytes=99999999999999999999-")),
        de("Range sin principio", "v", Some("bytes=-500")),
        de("Range de otra cosa", "v", Some("items=1-2")),
        de("Range vacio", "v", Some("")),
        caso(
            "origen caido",
            "/api/stream?id=abcdefghijk&part=v",
            None,
            json!([["-J", json!({"requested_formats": [{"url": "http://127.0.0.1:1/a?clen=10"}, {"url": "http://127.0.0.1:1/b?clen=10"}]}).to_string()]]),
        ),
        caso("enlace caducado", "/api/stream?id=abcdefghijk&part=v", None, formatos("caducado")),
        caso("corte a mitad", "/api/stream?id=abcdefghijk&part=v", None, formatos("corte")),
        caso("redireccion del origen", "/api/stream?id=abcdefghijk&part=a", Some("bytes=7-77"), formatos("salto")),
        caso("sin clen", "/api/stream?id=abcdefghijk&part=v", None, json!([["-J", json!({"requested_formats": [{"url": enlace("video", "")}, {"url": enlace("video", "")}]}).to_string()]])),
        caso("sin imagen y sonido separados", "/api/stream?id=abcdefghijk&part=v", None, json!([["-J", json!({"url": "https://x/uno"}).to_string()]])),
        caso("extraccion vacia", "/api/stream?id=abcdefghijk&part=v", None, json!([])),
        caso("parte rara", "/api/stream?id=abcdefghijk&part=z", None, json!([["-g", "https://v.example/18\nhttps://v.example/otra\n"]])),
        caso("redireccion", "/api/stream?id=abcdefghijk", None, json!([["-g", "https://v.example/18?a=1&b=%20\n"]])),
        caso("redireccion sin nada", "/api/stream?id=abcdefghijk", None, json!([])),
        caso("sin id", "/api/stream", None, json!([])),
        caso("id malo", "/api/stream?id=..%2F..", None, json!([])),
        caso("id externo", "/api/stream?id=ia~peli", None, json!([])),
    ];
    let normal = |nombre: &str, h: &str, ficha: Value| caso(nombre, &format!("/api/stream?id=abcdefghijk&h={h}"), None, json!([["-J", ficha.to_string()], ["-g", "https://v.example/18\n"]]));
    l.extend([
        normal("tras fallar la alta calidad", "1080", json!({"url": "https://v.example/directo", "protocol": "https", "available_at": 1})),
        normal("directo sin protocolo", "2160", json!({"url": "https://v.example/directo"})),
        normal("lista m3u8", "1440", json!({"url": "https://v.example/a.m3u8"})),
        normal("otro protocolo", "720", json!({"url": "rtmp://v.example/a", "protocol": "rtmp"})),
        normal("con formatos separados", "1080", json!({"url": "https://v.example/directo", "requested_formats": [{}]})),
        normal("sin url", "1080", json!({})),
    ]);
    let mut tope = caso("tope de invitados", "/api/stream?id=abcdefghijk", None, json!([["-g", "https://v.example/18\n"]]));
    tope["invitado"] = json!(true);
    tope["veces"] = json!(302);
    l.push(tope);
    let mut invitado = caso("caducado para un invitado", "/api/stream?id=abcdefghijk&part=v", None, formatos("caducado"));
    invitado["invitado"] = json!(true);
    l.push(invitado);
    l
}

fn local(ip: IpAddr) -> bool {
    ip.is_loopback()
}

fn estado(c: &Value) -> (tempfile::TempDir, Estado, Arc<Mutex<Vec<Value>>>) {
    let t = tempfile::tempdir().unwrap();
    let d = Datos::en(t.path()).unwrap();
    d.guardar("config.json", &json!({"web": c["invitado"]})).unwrap();
    let mut e = Estado::nuevo(d, "3.8.1");
    let vistas = Arc::new(Mutex::new(Vec::new()));
    let (v, tabla) = (vistas.clone(), c["yt"].clone());
    e.ytdlp = Box::new(move |a| {
        v.lock().unwrap().push(json!(["yt", a]));
        let texto = a.join(" ");
        tabla.as_array().unwrap().iter().find(|p| texto.contains(p[0].as_str().unwrap())).map(|p| p[1].as_str().unwrap().to_string()).unwrap_or_default()
    });
    e.trozo = Box::new(|url| nucleo::stream::bajar_trozo(url, local));
    (t, e, vistas)
}

/// Lo que ve el reproductor: codigo, cabeceras y cuerpo.
fn pedir(puerto: u16, ruta: &str, rango: Option<&str>) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
    let rango = rango.map_or(String::new(), |r| format!("Range: {r}\r\n"));
    s.write_all(format!("GET {ruta} HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\n{rango}Connection: close\r\n\r\n").as_bytes()).unwrap();
    let mut todo = Vec::new();
    s.read_to_end(&mut todo).unwrap();
    let i = todo.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let cabeza = String::from_utf8_lossy(&todo[..i]).to_string();
    let codigo = cabeza.split_whitespace().nth(1).unwrap().parse().unwrap();
    let cabeceras = cabeza.lines().skip(1).filter_map(|l| l.split_once(':')).map(|(k, v)| (k.to_lowercase(), v.trim().to_string())).collect();
    (codigo, cabeceras, todo[i + 4..].to_vec())
}

fn python(casos: &[Value]) -> Value {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let t = tempfile::tempdir().unwrap();
    let (entrada, salida) = (t.path().join("casos.json"), t.path().join("salida.json"));
    std::fs::write(&entrada, serde_json::to_vec(casos).unwrap()).unwrap();
    let programa = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())).expect("hace falta Python para comparar con server.py");
    let hecho = Command::new(programa).args(["-B", "-X", "utf8"]).arg(raiz.join("rust/nucleo/tests/buscar_python.py")).arg(raiz.join("server.py")).arg(&entrada).arg(&salida).output().unwrap();
    assert!(hecho.status.success(), "Python: {}", String::from_utf8_lossy(&hecho.stderr));
    serde_json::from_slice(&std::fs::read(salida).unwrap()).unwrap()
}

#[test]
fn contesta_lo_mismo_que_python_byte_a_byte() {
    let casos = casos(levantar_origen());
    let de_python = python(&casos);
    let mut distintos = Vec::new();
    for (c, esperado) in casos.iter().zip(de_python.as_array().unwrap()) {
        let (_t, e, vistas) = estado(c);
        let srv = escuchar(Arc::new(e), "127.0.0.1:0").unwrap();
        for (vez, py) in esperado.as_array().unwrap().iter().enumerate() {
            vistas.lock().unwrap().clear();
            let (codigo, cabeceras, cuerpo) = pedir(srv.puerto, c["ruta"].as_str().unwrap(), c["rango"].as_str());
            let nombre = format!("{} (vez {})", c["nombre"].as_str().unwrap(), vez + 1);
            if json!(codigo) != py["codigo"] {
                distintos.push(format!("{nombre}: codigo Rust {codigo} / Python {} {}", py["codigo"], String::from_utf8_lossy(&cuerpo)));
                continue;
            }
            let cab = |n: &str| cabeceras.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str());
            // en las respuestas de error, el texto de Python no es el nuestro
            let comparar: &[&str] = match codigo {
                206 => &["Content-Type", "Content-Length", "Accept-Ranges", "Content-Range"],
                302 => &["Location"],
                _ => &[],
            };
            for n in comparar {
                if json!(cab(n)) != py["cabeceras"][*n] {
                    distintos.push(format!("{nombre}: {n}: Rust {:?} / Python {}", cab(n), py["cabeceras"][*n]));
                }
            }
            let huella: String = Sha256::digest(&cuerpo).iter().map(|b| format!("{b:02x}")).collect();
            if (codigo == 206 || codigo == 302) && json!(huella) != py["sha256"] {
                distintos.push(format!("{nombre}: los bytes no son los mismos ({} en Rust)", cuerpo.len()));
            }
            if codigo == 500 && c["invitado"] == true {
                assert_eq!(serde_json::from_slice::<Value>(&cuerpo).unwrap(), serde_json::from_str::<Value>(py["cuerpo"].as_str().unwrap()).unwrap(), "{nombre}");
            }
            let (rust, python) = (Value::Array(vistas.lock().unwrap().clone()), py["llamadas"].clone());
            if rust != python {
                distintos.push(format!("{nombre}, preguntas:\n  Rust   {rust}\n  Python {python}"));
            }
        }
    }
    assert!(distintos.is_empty(), "{}", distintos.join("\n"));
    // que la comparacion no sea de dos fallos
    let primero = |nombre: &str| &de_python[casos.iter().position(|c| c["nombre"] == nombre).unwrap()][0];
    assert_eq!(primero("imagen sin Range")["cabeceras"]["Content-Length"], "2097152");
    assert_eq!(primero("Range normal")["codigo"], 206);
    assert_eq!(primero("redireccion del origen")["codigo"], 206);
    assert_eq!(primero("redireccion")["codigo"], 302);
    assert_eq!(primero("tras fallar la alta calidad")["cabeceras"]["Location"], "https://v.example/directo");
    for nombre in ["fuera de tamano", "Range enorme"] {
        assert_eq!(primero(nombre)["codigo"], 416);
    }
    for nombre in ["origen caido", "enlace caducado", "corte a mitad"] {
        assert_eq!(primero(nombre)["codigo"], 500, "{nombre}");
    }
    assert_eq!(de_python[casos.iter().position(|c| c["nombre"] == "tope de invitados").unwrap()][301]["codigo"], 429);
}

/// Los dos trozos (y saltos) del reproductor a la vez: una sola extraccion y cada uno recibe lo suyo.
#[test]
fn varias_peticiones_a_la_vez() {
    let puerto = levantar_origen();
    let url = format!("http://127.0.0.1:{puerto}/video?clen={TOTAL}");
    let ficha = json!({"title": "v", "requested_formats": [{"url": url}, {"url": url}]}).to_string();
    let (_t, mut e, _) = estado(&json!({"invitado": false, "yt": []}));
    let veces = Arc::new(Mutex::new(0));
    let v = veces.clone();
    e.ytdlp = Box::new(move |_| {
        *v.lock().unwrap() += 1;
        std::thread::sleep(std::time::Duration::from_millis(100));
        ficha.clone()
    });
    let srv = escuchar(Arc::new(e), "127.0.0.1:0").unwrap();
    let p = srv.puerto;
    std::thread::scope(|s| {
        let hilos: Vec<_> = (0..8usize)
            .map(|i| {
                s.spawn(move || {
                    let desde = i * 600_000;
                    let parte = if i % 2 == 0 { "v" } else { "a" };
                    let (codigo, _, cuerpo) = pedir(p, &format!("/api/stream?id=abcdefghijk&part={parte}"), Some(&format!("bytes={desde}-{}", desde + 99_999)));
                    assert_eq!(codigo, 206);
                    assert_eq!(cuerpo, (desde..desde + 100_000).map(byte).collect::<Vec<u8>>());
                })
            })
            .collect();
        for h in hilos {
            h.join().unwrap();
        }
    });
    assert_eq!(*veces.lock().unwrap(), 1);
}

/// Un trozo que no llega se pide una vez mas; si YouTube dice que no, repetir no sirve.
#[test]
fn un_trozo_que_no_llega_se_pide_otra_vez() {
    use nucleo::stream::FalloTrozo;
    let ficha = json!([["-J", json!({"title": "v", "requested_formats": [{"url": "https://v.example/a?clen=10"}, {"url": "https://v.example/b?clen=10"}]}).to_string()]]);
    for (fallos, negado, codigo, pedidos) in [(1, false, 206, 2), (2, false, 500, 2), (1, true, 500, 1)] {
        let (t, mut e, _) = estado(&json!({"invitado": false, "yt": ficha}));
        let veces = Arc::new(Mutex::new(0));
        let v = veces.clone();
        e.trozo = Box::new(move |_| {
            let mut n = v.lock().unwrap();
            *n += 1;
            match *n <= fallos {
                true if negado => Err(FalloTrozo::Negado("HTTP Error 410: Gone".into())),
                true => Err(FalloTrozo::SinRespuesta("YouTube no contesta".into())),
                false => Ok(vec![7; 10]),
            }
        });
        let srv = escuchar(Arc::new(e), "127.0.0.1:0").unwrap();
        assert_eq!(pedir(srv.puerto, "/api/stream?id=abcdefghijk&part=v", None).0, codigo);
        assert_eq!(*veces.lock().unwrap(), pedidos);
        let log = std::fs::read_to_string(t.path().join("brota.log")).unwrap();
        assert_eq!(log.contains("se reintenta"), !negado, "{log}");
        assert_eq!(log.contains("fase primer_byte: "), codigo == 206, "{log}");
        assert!(log.contains("fase datos_video: ") && !log.contains("v.example"), "{log}");
    }
}
