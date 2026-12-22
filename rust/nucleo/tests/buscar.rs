//! `GET /api/search`: Python (server.py, el de verdad) y Rust reciben las mismas peticiones y las mismas respuestas
//! inventadas de YouTube, PeerTube e Internet Archive, y tienen que contestar lo mismo y preguntar lo mismo.
//! Sin red. Necesita `python` (como las pruebas de cuentas del CI).
use nucleo::datos::Datos;
use nucleo::servidor::{responder, Estado, Peticion};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

const T: i64 = 1_800_000_000_000;

fn caso(nombre: &str, ruta: &str, yt: Value, http: Value) -> Value {
    json!({"nombre": nombre, "ruta": ruta, "yt": yt, "http": http, "invitado": false, "veces": 1})
}

fn con(mut c: Value, invitado: bool, veces: u64) -> Value {
    c["invitado"] = json!(invitado);
    c["veces"] = json!(veces);
    c
}

/// Lo que escribiria yt-dlp: `n` videos inventados, con un ID que no vale y campos de sobra.
fn videos(letra: &str, n: usize) -> String {
    let mut l: Vec<Value> = (0..n)
        .map(|i| json!({"id": format!("{letra}{i:010}"), "title": format!("Vídeo {letra} {i} «ñ»"), "channel": "Canal", "channel_id": "UCx", "duration": 61.5, "view_count": i, "url": "sobra"}))
        .collect();
    l.push(json!({"id": "corto", "title": "no vale"}));
    l.push(json!({"title": "sin id"}));
    json!({ "entries": l }).to_string()
}

fn uuid(i: usize) -> String {
    format!("00000000-0000-0000-0000-{i:012}")
}

fn peertube() -> String {
    let bueno = |i: usize| json!({"uuid": uuid(i), "name": format!("PT {i}"), "account": {"host": "Videos.Example.ORG", "displayName": "Cuenta"}, "channel": {"displayName": "Canal PT"}, "duration": 90, "views": 7, "thumbnailUrl": "https://sepia.example/x.jpg", "thumbnailPath": "/lazy-static/t.jpg"});
    let mut d = vec![bueno(1)];
    for (campo, valor) in [
        ("nsfw", json!(true)),
        ("isLive", json!(true)),
        ("account", json!({"host": "10.0.0.1"})),
        ("account", json!({"host": "localhost"})),
        ("account", json!({"host": "-malo.example.org"})),
        ("account", Value::Null),
        ("uuid", json!("corto")),
        ("uuid", Value::Null),
    ] {
        let mut v = bueno(2);
        v[campo] = valor;
        d.push(v);
    }
    let mut sin = bueno(3); // sin canal, sin miniatura segura y sin nombre
    sin["channel"] = Value::Null;
    sin["thumbnailUrl"] = json!("http://inseguro.example/x.jpg");
    sin["thumbnailPath"] = json!("/otra/t.jpg");
    sin.as_object_mut().unwrap().remove("name");
    d.push(sin);
    d.extend((4..9).map(bueno));
    json!({ "data": d }).to_string()
}

fn archivo() -> String {
    let cc = "https://creativecommons.org/licenses/by/4.0/";
    let mut d: Vec<Value> = ["6:21", "01:02:03", "381.5", "abc", "nan", "", "1:xx"]
        .iter()
        .enumerate()
        .map(|(i, t)| json!({"identifier": format!("peli-{i}"), "title": format!("Peli {i}"), "creator": "Ana", "downloads": 10 + i, "runtime": t, "licenseurl": cc}))
        .collect();
    d.push(json!({"identifier": "lista.ñ_1", "title": ["dos", "titulos"], "creator": ["Ana", "Luis"], "licenseurl": ["x", "http://creativecommons.org/publicdomain/zero/1.0/"]}));
    d.push(json!({"identifier": "sin-autor", "runtime": 75, "licenseurl": "publicdomain"}));
    d.push(json!({"identifier": "sin-licencia", "title": "no"}));
    d.push(json!({"identifier": "otra-licencia", "licenseurl": "https://example.org/all-rights"}));
    d.push(json!({"identifier": "../malo", "licenseurl": cc}));
    d.push(json!({"licenseurl": cc}));
    json!({"response": {"docs": d}}).to_string()
}

/// Un caso con la cookie de idioma que deja `index.html`; con varias, una por vez.
fn en_idioma(mut c: Value, cookies: &[&str]) -> Value {
    c["cookies"] = json!(cookies);
    c["veces"] = json!(cookies.len());
    c
}

/// Lo que contesta yt-dlp segun el idioma pedido: los mismos videos, con el titulo traducido en frances y aleman
/// (a uno le falta, y se queda en ingles).
fn por_idioma() -> Value {
    let traducidos = |prefijo: &str| {
        let l: Vec<Value> = (0..9).map(|i| json!({"id": format!("a{i:010}"), "title": if i == 3 { String::new() } else { format!("{prefijo} {i}") }, "view_count": 1})).collect();
        json!({ "entries": l }).to_string()
    };
    json!([["youtube:lang=fr", traducidos("Titre")], ["youtube:lang=de", traducidos("Titel")], ["youtube:lang=", videos("a", 12)]])
}

fn casos_de_idioma() -> Vec<Value> {
    let nada = || json!([]);
    let mut v: Vec<Value> = ["es", "en", "fr", "de", "zh-CN", "zh-TW", "ja", "it", "", "zh-Hans", "EN"]
        .iter()
        .map(|i| en_idioma(caso(&format!("idioma «{i}»"), "/api/search?q=mar", por_idioma(), nada()), &[&format!("otra=1; brota_idioma={i}")]))
        .collect();
    v.extend([
        en_idioma(caso("cambiar de idioma no sirve titulos viejos", "/api/search?q=mar", por_idioma(), nada()), &["brota_idioma=fr", "brota_idioma=es", "brota_idioma=de", "brota_idioma=fr"]),
        en_idioma(caso("por fecha, en aleman", "/api/search?q=mar&sort=date", por_idioma(), nada()), &["brota_idioma=de"]),
        en_idioma(caso("cookie con cola", "/api/search?q=mar", por_idioma(), nada()), &["x_brota_idioma=ja; brota_idioma=fr \"raro\""]),
        en_idioma(caso("canal", "/api/channel?id=@ana&n=12", por_idioma(), nada()), &["brota_idioma=fr", "brota_idioma=en"]),
        en_idioma(caso("sin lista no hay segunda peticion", "/api/channel?id=@ana", nada(), nada()), &["brota_idioma=ja"]),
        en_idioma(caso("sugerencias", "/api/suggest?q=mar", nada(), nada()), &["brota_idioma=zh-TW", "brota_idioma=ja", "brota_idioma=xx"]),
    ]);
    v
}

fn casos() -> Vec<Value> {
    let todo_yt = || json!([["ytsearch", videos("a", 12)]]);
    let ambas = || json!([["sepiasearch.org", peertube()], ["archive.org", archivo()]]);
    let nada = || json!([]);
    let vacias = || json!([["sepiasearch.org", "{\"data\": []}"], ["archive.org", "{\"response\": {\"docs\": []}}"]]);
    let mut v = vec![
        caso("consulta vacia", "/api/search", todo_yt(), ambas()),
        caso("q vacia y todas", "/api/search?q=&f=yt,pt,ia", todo_yt(), ambas()),
        caso("caracteres raros", "/api/search?q=%22%3A*+AND+%C3%B1and%C3%BA%27s+%26%2F%3F%23%3D+OR+%E6%97%A5%E6%9C%AC+NOT+a_b+%F0%9F%8C%B1+%FF+100%25&f=yt,pt,ia&n=12", todo_yt(), ambas()),
        caso("solo signos en el archivo", "/api/search?q=%3F%21+AND&f=ia", todo_yt(), ambas()),
        caso("sin resultados", "/api/search?q=zzz&f=yt,pt,ia", json!([["ytsearch", "{\"entries\": []}"]]), vacias()),
        caso("cae YouTube", "/api/search?q=mar&f=yt,pt,ia", nada(), ambas()),
        caso("cae PeerTube", "/api/search?q=mar&f=yt,pt,ia", todo_yt(), json!([["archive.org", archivo()]])),
        caso("cae el Archivo", "/api/search?q=mar&f=yt,pt,ia", todo_yt(), json!([["sepiasearch.org", peertube()]])),
        caso("caen todas", "/api/search?q=mar&f=yt,pt,ia", nada(), nada()),
        caso("contestan otra cosa", "/api/search?q=mar&f=pt,ia", nada(), json!([["sepiasearch.org", "<html>"], ["archive.org", "[1]"]])),
        caso("un resultado roto anula su fuente", "/api/search?q=mar&f=pt,ia", nada(), json!([["sepiasearch.org", "{\"data\": [{\"account\": \"x\"}]}"], ["archive.org", archivo()]])),
        caso("sin YouTube", "/api/search?q=mar&f=ia,pt&n=10&sort=date", todo_yt(), ambas()),
        caso("solo PeerTube", "/api/search?q=mar&f=pt", todo_yt(), ambas()),
        caso("fuente que no existe", "/api/search?q=mar&f=xx", todo_yt(), ambas()),
        caso("cuotas", "/api/search?q=mar&f=ia,yt,pt&n=40", todo_yt(), ambas()),
        caso("tope de 50", "/api/search?q=mar&n=900&f=yt,pt", todo_yt(), ambas()),
        caso("n con espacios", "/api/search?q=mar&n=+1_0+&f=yt,ia", todo_yt(), ambas()),
        caso("n cero", "/api/search?q=mar&n=0&f=yt,pt,ia", nada(), ambas()),
        caso("n negativo", "/api/search?q=mar&n=-7&f=yt,pt,ia", nada(), ambas()),
        caso("n que no es un numero", "/api/search?q=mar&n=abc", todo_yt(), ambas()),
        con(caso("n mala de un invitado", "/api/search?q=mar&n=1.5", todo_yt(), ambas()), true, 1),
        caso("por fecha, basta la semana", "/api/search?q=mar+azul&sort=date&n=10", json!([["EgIIAw", videos("s", 8)], ["EgIIBA", videos("m", 9)], ["ytsearch", videos("r", 3)]]), nada()),
        caso("por fecha, hace falta el mes", "/api/search?q=mar&sort=date", json!([["EgIIAw", videos("s", 2)], ["EgIIBA", videos("m", 9)], ["ytsearch", videos("r", 3)]]), nada()),
        caso("por fecha, por relevancia", "/api/search?q=mar&sort=date", json!([["EgIIAw", videos("s", 2)], ["ytsearch", videos("r", 3)]]), nada()),
        con(caso("la segunda vez sale de la cache", "/api/search?q=mar&f=yt,pt,ia", todo_yt(), ambas()), false, 2),
        con(caso("un fallo no se guarda", "/api/search?q=mar&f=yt,pt,ia", nada(), nada()), false, 2),
        con(caso("tope de invitados", "/api/search?q=mar", todo_yt(), nada()), true, 42),
    ];
    let largo = "%C3%B1".repeat(250);
    v.push(caso("consulta larga", &format!("/api/search?q={largo}"), todo_yt(), nada()));
    v.extend(casos_de_idioma());
    v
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
    e.obtener = Box::new(move |url, ua, tope, segundos| {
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
    let programa = ["python3", "python"]
        .into_iter()
        .find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success()))
        .expect("hace falta Python para comparar con server.py");
    let hecho = Command::new(programa)
        .args(["-B", "-X", "utf8"])
        .arg(raiz.join("rust/nucleo/tests/buscar_python.py"))
        .arg(raiz.join("server.py"))
        .arg(&entrada)
        .arg(&salida)
        .output()
        .unwrap();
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
            let mut p = pet(c["ruta"].as_str().unwrap());
            if let Some(l) = c["cookies"].as_array() {
                p.cabeceras.push(("Cookie".into(), l[vez % l.len()].as_str().unwrap().into()));
            }
            let r = responder(&e, &p, T + vez as i64);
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
    let primero = |nombre: &str| casos.iter().position(|c| c["nombre"] == nombre).map(|i| &de_python[i]).unwrap();
    let cuerpo = |v: &Value| serde_json::from_str::<Value>(v["cuerpo"].as_str().unwrap()).unwrap();
    assert!(cuerpo(&primero("cuotas")[0]).as_array().unwrap().iter().any(|x| x["id"].as_str().unwrap().starts_with("pt~")));
    assert!(cuerpo(&primero("cuotas")[0]).as_array().unwrap().iter().any(|x| x["id"].as_str().unwrap().starts_with("ia~")));
    assert_eq!(primero("tope de invitados")[41]["codigo"], 429);
    assert_eq!(primero("la segunda vez sale de la cache")[1]["llamadas"], json!([]));
    assert_eq!(cuerpo(&primero("caen todas")[0]), json!([]));
    assert_eq!(cuerpo(&primero("idioma «fr»")[0])[0]["title"], "Titre 0");
    assert!(cuerpo(&primero("idioma «fr»")[0])[3]["title"].as_str().unwrap().starts_with("Vídeo"));
    assert_eq!(cuerpo(&primero("canal")[0])["videos"][0]["title"], "Titre 0");
}

#[test]
fn los_invitados_esperan_sitio_y_si_no_lo_hay_ocupado() {
    let (_t, mut e, _) = estado(&json!({"invitado": true, "yt": [], "http": []}));
    e.espera_invitado_ms = 100;
    let (dentro, llegados) = mpsc::channel::<()>();
    let (soltar, puerta) = mpsc::channel::<()>();
    let (dentro, puerta) = (Mutex::new(dentro), Mutex::new(puerta));
    e.ytdlp = Box::new(move |a| {
        if a[0].ends_with(":lenta") {
            dentro.lock().unwrap().send(()).unwrap();
            let _ = puerta.lock().unwrap().recv();
        }
        String::new()
    });
    std::thread::scope(|s| {
        let lentas: Vec<_> = (0..6).map(|_| s.spawn(|| responder(&e, &pet("/api/search?q=lenta"), T).codigo)).collect();
        // una esta dentro de yt-dlp y las demas tambien ocupan su sitio
        for _ in 0..6 {
            llegados.recv().unwrap();
        }
        assert_eq!(responder(&e, &pet("/api/search?q=otra"), T).codigo, 503);
        for _ in 0..6 {
            soltar.send(()).unwrap();
        }
        for h in lentas {
            assert_eq!(h.join().unwrap(), 200);
        }
    });
    assert_eq!(responder(&e, &pet("/api/search?q=otra"), T).codigo, 200); // los sitios se liberan
}
