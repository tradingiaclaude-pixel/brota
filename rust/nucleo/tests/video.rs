//! `GET /api/video`: Python (server.py, el de verdad) y Rust reciben las mismas peticiones y las mismas respuestas
//! inventadas de YouTube, PeerTube e Internet Archive, y tienen que contestar lo mismo y preguntar lo mismo.
//! Sin red. Necesita `python`.
use nucleo::datos::Datos;
use nucleo::servidor::{responder, Estado, Peticion};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

const T: i64 = 1_800_000_000_000;
const UUID: &str = "00000000-0000-0000-0000-000000000001";
const PUB: &str = "videos.example.org";

fn caso(nombre: &str, ruta: &str, yt: Value, http: Value) -> Value {
    json!({"nombre": nombre, "ruta": ruta, "yt": yt, "http": http, "ips": {PUB: ["93.184.216.34"]}, "invitado": false, "veces": 1})
}

fn con(mut c: Value, clave: &str, valor: Value) -> Value {
    c[clave] = valor;
    c
}

/// Lo que escribiria `yt-dlp -J` de un video inventado, con campos de sobra.
fn ficha(cambios: Value) -> Value {
    let mut d = json!({"id": "abcdefghijk", "title": "Vídeo «ñ»", "description": "Una\nprueba", "channel": "Canal", "channel_id": "UCx", "channel_follower_count": 5, "upload_date": "20260101", "view_count": 7, "like_count": null, "comment_count": 0, "duration": 61, "tags": ["a"], "live_status": "not_live", "categories": ["Ciencia"], "formats": [], "url": "sobra", "comments": []});
    for (k, v) in cambios.as_object().unwrap() {
        d[k] = v.clone();
    }
    json!([["watch?v=", d.to_string()]])
}

fn casos() -> Vec<Value> {
    let nada = || json!([]);
    let yt = |ruta: &str, nombre: &str| caso(nombre, ruta, ficha(json!({})), nada());
    let v = "/api/video?id=abcdefghijk";
    let pt = format!("/api/video?id=pt~{PUB}~{UUID}");
    let de_pt = |nombre: &str, cuerpo: Value| caso(nombre, &pt, nada(), json!([["/api/v1/videos/", cuerpo.to_string()]]));
    let completo = json!({"name": "PT", "description": "d", "channel": {"displayName": "Canal PT"}, "account": {"displayName": "Cuenta"}, "views": 3, "likes": 1, "duration": 90, "tags": ["x"], "publishedAt": "2026-03-04T05:06:07Z", "licence": {"id": 1, "label": "Attribution"}, "files": []});
    let pelado = json!({"truncatedDescription": "corta", "channel": null, "account": {"displayName": "Cuenta"}, "licence": {"label": "Unknown"}});
    let ia = |nombre: &str, ruta: &str, cuerpo: Value| caso(nombre, ruta, nada(), json!([["archive.org/metadata/", cuerpo.to_string()]]));
    let peli = json!({"metadata": {"title": "Peli", "description": " <p>Hola</p>  \n \n  <br/>mundo <> a<b ", "creator": ["Ana", "Luis"], "date": "1950-05-06", "subject": "mar; azul;; cine,a,b,c,d,e,f", "licenseurl": "http://creativecommons.org/publicdomain/mark/1.0/"}, "files": []});
    let mut l = vec![
        caso("sin id", "/api/video", nada(), nada()),
        yt("/api/video?id=corto", "id corto"),
        yt("/api/video?id=abcdefghij%2F", "id con barra"),
        yt("/api/video?id=..%2F..%2Fetc", "id con ruta"),
        yt("/api/video?id=ia~a%2Fb", "archivo con barra"),
        yt("/api/video?id=pt~127.0.0.1~x", "uuid que no vale"),
        yt(v, "video normal"),
        yt("/api/video?id=abcdefghijk&h=1440", "1440"),
        yt("/api/video?id=abcdefghijk&h=2160", "2160"),
        yt("/api/video?id=abcdefghijk&h=720", "calidad que no existe"),
        con(yt(v, "la segunda vez sale de la cache"), "veces", json!(2)),
        caso("borrado o privado", v, nada(), nada()),
        con(caso("un fallo no se guarda", v, nada(), nada()), "veces", json!(2)),
        caso("limite de edad o sin formatos", v, json!([["watch?v=", ""]]), nada()),
        caso("directo", v, ficha(json!({"live_status": "is_live", "duration": null})), nada()),
        caso("contesta null", v, json!([["watch?v=", "null"]]), nada()),
        // al dueño, Python le manda su mensaje de error interno; se compara el de un invitado, que es fijo
        con(caso("no es JSON", v, json!([["watch?v=", "ERROR: algo"]]), nada()), "invitado", json!(true)),
        con(caso("es JSON pero no una ficha", v, json!([["watch?v=", "[1]"]]), nada()), "invitado", json!(true)),
        con(con(yt(v, "tope de invitados"), "invitado", json!(true)), "veces", json!(42)),
        de_pt("peertube", completo.clone()),
        de_pt("peertube sin casi nada", pelado),
        de_pt("peertube vacio", json!({})),
        de_pt("peertube no es un objeto", json!([1])),
        de_pt("peertube con canal raro", json!({"channel": "x"})),
        caso("peertube caido o borrado", &pt, nada(), nada()),
        caso("peertube no es JSON", &pt, nada(), json!([["/api/v1/videos/", "<html>"]])),
        con(de_pt("peertube en la cache", completo.clone()), "veces", json!(2)),
        con(de_pt("nombre que apunta a tu red", completo.clone()), "ips", json!({PUB: ["192.168.1.10"]})),
        con(de_pt("una de las direcciones es local", completo.clone()), "ips", json!({PUB: ["93.184.216.34", "::1"]})),
        con(de_pt("nombre sin direccion", completo.clone()), "ips", json!({})),
        ia("archivo", "/api/video?id=ia~peli-1", peli.clone()),
        ia("archivo con signos en el nombre", "/api/video?id=ia~lista.%C3%B1_1", json!({"metadata": {"title": ["dos", "titulos"], "runtime": 75}})),
        ia("archivo sin datos", "/api/video?id=ia~borrada", json!({})),
        ia("archivo con datos raros", "/api/video?id=ia~rara", json!({"metadata": "x"})),
        caso("archivo caido", "/api/video?id=ia~peli-1", nada(), nada()),
        caso("archivo no es JSON", "/api/video?id=ia~peli-1", nada(), json!([["archive.org", "{"]])),
        con(ia("archivo en la cache", "/api/video?id=ia~peli-1", peli), "veces", json!(2)),
    ];
    // el mp4 de Internet Archive: solo cuando el item tiene un unico video
    let archivos = |nombre: &str, files: Value| ia(nombre, "/api/video?id=ia~cine", json!({"metadata": {"title": "Cine"}, "files": files}));
    let f = |nombre: &str, formato: &str| json!({"name": nombre, "format": formato, "length": "01:02:03"});
    l.extend([
        archivos("un solo video", json!([f("la peli.avi", "Cinepack"), json!({"name": "la peli_512kb.mp4", "format": "512Kb MPEG4", "original": "la peli.avi", "length": "90.5"}), f("la peli.ia.mp4", "h.264 IA"), json!({"name": "portada.jpg"})])),
        archivos("varios videos", json!([f("uno.mp4", "h.264"), f("dos.mp4", "h.264")])),
        archivos("video sin mp4", json!([f("cine.ogv", "Ogg Video")])),
        archivos("mp4 privado", json!([json!({"name": "cine.mp4", "private": "true"}), json!({"name": "cine_edit.mp4", "private": true})])),
        archivos("mp4 en carpetas y con signos", json!([f("carpeta/ñ #1?.mp4", "MPEG4")])),
        archivos("nombres raros", json!([f("../cine.mp4", "h.264"), f("a\\cine.mp4", "h.264"), f("ci\u{200b}ne.mp4", "h.264"), json!({"name": 5}), json!("x")])),
        archivos("sin duracion", json!([{"name": "CINE.MP4"}])),
        archivos("sin archivos", json!(null)),
    ]);
    for host in ["10.0.0.1", "localhost", "router", "-a.example.org", "a.123"] {
        let ruta = format!("/api/video?id=pt~{host}~{UUID}");
        l.push(con(caso(&format!("instancia {host}"), &ruta, nada(), json!([["/api/v1/videos/", completo.to_string()]])), "ips", json!({host: ["93.184.216.34"]})));
    }
    l
}

fn estado(c: &Value) -> (tempfile::TempDir, Estado, Arc<Mutex<Vec<Value>>>) {
    let t = tempfile::tempdir().unwrap();
    let d = Datos::en(t.path()).unwrap();
    d.guardar("config.json", &json!({"web": c["invitado"]})).unwrap();
    let mut e = Estado::nuevo(d, "3.8.1");
    let vistas = Arc::new(Mutex::new(Vec::new()));
    let buscar = |tabla: &Value, texto: &str| tabla.as_array().unwrap().iter().find(|p| texto.contains(p[0].as_str().unwrap())).map(|p| p[1].as_str().unwrap().to_string());
    let (v, tabla) = (vistas.clone(), c["yt"].clone());
    e.ytdlp = Box::new(move |a| {
        v.lock().unwrap().push(json!(["yt", a]));
        buscar(&tabla, &a.join(" ")).unwrap_or_default()
    });
    let (v, tabla) = (vistas.clone(), c["http"].clone());
    let ips = c["ips"].clone();
    e.resolver = Box::new(move |host| ips[host].as_array().map(|l| l.iter().map(|ip| ip.as_str().unwrap().parse().unwrap()).collect()));
    e.obtener_publico = Box::new(move |url, ua, tope, segundos| {
        let respuesta = buscar(&tabla, url);
        // Python solo anota el tope si llega a leer
        let mut anotado = vec![json!("http"), json!(url), json!(ua), json!(segundos)];
        if respuesta.is_some() {
            anotado.push(json!(tope));
        }
        v.lock().unwrap().push(Value::Array(anotado));
        respuesta.map(String::into_bytes).ok_or(None)
    });
    (t, e, vistas)
}

fn pet(ruta: &str) -> Peticion {
    Peticion { metodo: "GET".into(), ruta: ruta.into(), cabeceras: vec![("Host".into(), "127.0.0.1:8092".into())], cuerpo: Vec::new(), ip: "127.0.0.1".into(), puerto: 8092 }
}

/// Las preguntas salen a la vez: se comparan sin importar el orden.
fn en_orden(v: &[Value]) -> Vec<String> {
    let mut l: Vec<String> = v.iter().map(Value::to_string).collect();
    l.sort();
    l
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
fn contesta_y_pregunta_lo_mismo_que_python() {
    let casos = casos();
    let de_python = python(&casos);
    let mut distintos = Vec::new();
    for (c, esperado) in casos.iter().zip(de_python.as_array().unwrap()) {
        let (_t, e, vistas) = estado(c);
        for (vez, py) in esperado.as_array().unwrap().iter().enumerate() {
            vistas.lock().unwrap().clear();
            let r = responder(&e, &pet(c["ruta"].as_str().unwrap()), T + vez as i64);
            let nombre = format!("{} (vez {})", c["nombre"].as_str().unwrap(), vez + 1);
            if json!(r.codigo) != py["codigo"] {
                distintos.push(format!("{nombre}: codigo Rust {} / Python {}", r.codigo, py["codigo"]));
                continue;
            }
            if r.codigo == 200 || r.codigo == 500 {
                // como texto: asi tambien se compara el orden de los campos
                let rust = serde_json::from_slice::<Value>(&r.cuerpo).unwrap().to_string();
                let python = serde_json::from_str::<Value>(py["cuerpo"].as_str().unwrap()).unwrap().to_string();
                if rust != python {
                    distintos.push(format!("{nombre}:\n  Rust   {rust}\n  Python {python}"));
                }
            }
            let (rust, python) = (en_orden(&vistas.lock().unwrap()), en_orden(py["llamadas"].as_array().unwrap()));
            if rust != python {
                distintos.push(format!("{nombre}, preguntas:\n  Rust   {rust:?}\n  Python {python:?}"));
            }
        }
    }
    assert!(distintos.is_empty(), "{}", distintos.join("\n"));
    // que la comparacion no sea de dos vacios
    let primero = |nombre: &str| &de_python[casos.iter().position(|c| c["nombre"] == nombre).unwrap()];
    let cuerpo = |v: &Value| serde_json::from_str::<Value>(v["cuerpo"].as_str().unwrap()).unwrap();
    assert_eq!(cuerpo(&primero("video normal")[0])["title"], "Vídeo «ñ»");
    assert_eq!(cuerpo(&primero("peertube")[0])["upload_date"], "20260304");
    assert_eq!(cuerpo(&primero("archivo")[0])["title"], "Peli");
    assert_eq!(cuerpo(&primero("nombre que apunta a tu red")[0]), json!({}));
    assert_eq!(primero("nombre que apunta a tu red")[0]["llamadas"], json!([]));
    assert_eq!(primero("la segunda vez sale de la cache")[1]["llamadas"], json!([]));
    assert_eq!(primero("tope de invitados")[41]["codigo"], 429);
}

/// La ficha y el reproductor piden a la vez: una sola extraccion.
#[test]
fn a_la_vez_solo_se_extrae_una_vez() {
    let (_t, mut e, _) = estado(&json!({"invitado": false, "yt": [], "http": [], "ips": {}}));
    let veces = Arc::new(Mutex::new(0));
    let v = veces.clone();
    e.ytdlp = Box::new(move |_| {
        *v.lock().unwrap() += 1;
        std::thread::sleep(std::time::Duration::from_millis(100));
        r#"{"title": "uno"}"#.into()
    });
    std::thread::scope(|s| {
        let hilos: Vec<_> = (0..4).map(|_| s.spawn(|| responder(&e, &pet("/api/video?id=abcdefghijk"), T).codigo)).collect();
        for h in hilos {
            assert_eq!(h.join().unwrap(), 200);
        }
    });
    assert_eq!(*veces.lock().unwrap(), 1);
}
