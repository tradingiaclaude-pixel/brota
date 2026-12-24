//! `/api/feed`, `/api/titulos` (con `luego=1` en la busqueda y en el canal), `/api/registro` y `/api/registro/borrar`:
//! Python (server.py, el de verdad) y Rust reciben las mismas peticiones y las mismas respuestas inventadas, y tienen que
//! contestar lo mismo, preguntar lo mismo y dejar los mismos archivos. Sin red. Necesita `python`.
use nucleo::canales::{self, Tarea};
use nucleo::datos::Datos;
use nucleo::servidor::{responder, Estado, Peticion};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

const T: i64 = 1_800_000_000_000;
const CANAL: &str = "UCabcdefghijklmnopqrstuv";

fn paso(ruta: &str) -> Value {
    json!({"ruta": ruta, "cabeceras": {}})
}

fn caso(nombre: &str, pasos: Vec<Value>, yt: Value, http: Value) -> Value {
    json!({"nombre": nombre, "pasos": pasos, "yt": yt, "http": http, "invitado": false, "registro": {}, "ruta": "", "veces": 1})
}

fn con(mut c: Value, clave: &str, valor: Value) -> Value {
    c[clave] = valor;
    c
}

fn entrada(id: &str, titulo: &str, fecha: &str, enlace: &str) -> String {
    format!("<entry><yt:videoId>{id}</yt:videoId><title>{titulo}</title><link rel=\"alternate\" href=\"{enlace}\"/><published>{fecha}</published></entry>")
}

fn atom(entradas: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed xmlns:yt=\"http://www.youtube.com/xml/schemas/2015\" xmlns=\"http://www.w3.org/2005/Atom\"><title>Canal</title><published>2000-01-01</published>{entradas}</feed>")
}

fn casos_de_feed() -> Vec<Value> {
    let ruta = format!("/api/feed?id={CANAL}");
    let feed = |nombre: &str, cuerpo: &str| caso(nombre, vec![paso(&ruta)], json!([]), json!([["feeds/videos.xml", cuerpo]]));
    let ver = "https://www.youtube.com/watch?v=x";
    let normal = atom(&format!(
        "{}{}{}{}",
        entrada("short000000", "un short", "2026-05-03T00:00:00+00:00", "https://www.youtube.com/shorts/short000000"),
        entrada("abcdefghijk", "Ñandú &amp; «comillas» &#x1F331;", "2026-05-02T00:00:00+00:00", ver),
        entrada("corto", "id que no vale", "2026-05-01T00:00:00+00:00", ver),
        entrada("bcdefghijkl", "", "2026-04-30T00:00:00+00:00", ver),
    ));
    let solo_short = atom(&entrada("short000000", "s", "2026-05-03T00:00:00+00:00", "https://www.youtube.com/shorts/x"));
    vec![
        feed("feed normal", &normal),
        feed("feed sin videos", &atom("")),
        feed("feed de solo shorts", &solo_short),
        feed("feed roto", "<feed><entry>"),
        feed("feed que no es xml", "Error 404"),
        feed("feed con DOCTYPE", &format!("<!DOCTYPE x>{}", atom(""))),
        feed("feed enorme", &atom(&" ".repeat(1 << 20))),
        caso("feed caido", vec![paso(&ruta), paso(&ruta)], json!([]), json!([])),
        caso("feed en la memoria", vec![paso(&ruta), paso(&ruta)], json!([]), json!([["feeds/videos.xml", normal]])),
        caso("feed sin id", vec![paso("/api/feed"), paso("/api/feed?id=%40canal"), paso("/api/feed?id=UCcorto")], json!([]), json!([])),
        con(caso("feed, tope de invitados", vec![paso(&ruta); 42], json!([]), json!([["feeds/videos.xml", normal]])), "invitado", json!(true)),
    ]
}

fn lista(titulos: [&str; 3]) -> String {
    let e: Vec<Value> = ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc"].iter().zip(titulos).filter(|(_, t)| !t.is_empty()).map(|(i, t)| json!({"id": i, "title": t, "duration": 60, "view_count": 5})).collect();
    json!({"entries": e, "channel": "Canal", "channel_id": CANAL}).to_string()
}

fn casos_de_titulos() -> Vec<Value> {
    let idioma = |ruta: &str, hl: &str| json!({"ruta": ruta, "cabeceras": {"Cookie": format!("brota_idioma={hl}")}});
    let esperando = |ruta: &str, hl: &str| con(idioma(ruta, hl), "espera", json!(true));
    let titulos = "/api/titulos?ids=aaaaaaaaaaa,bbbbbbbbbbb,ccccccccccc,mal,aaaaaaaaaaa,zzzzzzzzzzz";
    let oembed = json!([["ccccccccccc", "{\"title\": \"これはテスト\"}"], ["aaaaaaaaaaa", "{\"title\": \"sin kana\"}"]]);
    let mut l = vec![caso("titulos sin haber buscado", vec![paso(titulos), paso("/api/titulos")], json!([]), json!([]))];
    for (nombre, ruta) in [("busqueda", "/api/search?q=hola&n=5&fuentes=yt&luego=1".to_string()), ("busqueda por fecha", "/api/search?q=hola&n=2&fuentes=yt&sort=date&luego=1".to_string()), ("canal", format!("/api/channel?id={CANAL}&tab=videos&luego=1"))] {
        for hl in ["fr", "ja", "es"] {
            let yt = json!([["youtube:lang=en", lista(["One", "Two", "Three"])], ["youtube:lang=fr", lista(["Un", "Deux", ""])], ["youtube:lang=ja", lista(["いち", "", ""])], ["youtube:lang=es", lista(["Uno", "Dos", "Tres"])]]);
            let pasos = vec![idioma(&ruta, hl), idioma(titulos, hl), esperando(titulos, hl), idioma(&ruta, hl), idioma(titulos, "de")];
            l.push(con(caso(&format!("{nombre} con luego en {hl}"), pasos, yt, oembed.clone()), "lento", json!(format!("youtube:lang={hl}"))));
        }
    }
    // sin `luego`, en japones los que faltan se piden antes de contestar
    let yt = json!([["youtube:lang=en", lista(["One", "Two", "Three"])], ["youtube:lang=ja", lista(["いち", "", ""])]]);
    l.push(caso("busqueda sin luego en ja", vec![idioma("/api/search?q=hola&n=5&fuentes=yt", "ja"), idioma(titulos, "ja")], yt, oembed));
    // si la segunda peticion falla, se queda el titulo en ingles
    let yt = json!([["youtube:lang=en", lista(["One", "Two", "Three"])]]);
    let ruta = "/api/search?q=hola&n=5&fuentes=yt&luego=1";
    l.push(con(caso("el titulo no llega", vec![idioma(ruta, "fr"), esperando(titulos, "fr"), idioma(ruta, "fr")], yt, json!([])), "lento", json!("youtube:lang=fr")));
    l
}

fn casos_de_registro() -> Vec<Value> {
    let ver = |cabeceras: Value| json!({"ruta": "/api/registro", "cabeceras": cabeceras});
    let borrar = |tipo: &str, cuerpo: &str, sitio: &str| json!({"ruta": "/api/registro/borrar", "metodo": "POST", "cuerpo": cuerpo, "cabeceras": {"Content-Type": tipo, "Sec-Fetch-Site": sitio}});
    let bueno = || borrar("application/json", "{}", "same-origin");
    let dos = || json!({"brota.log": "nuevo: ñ\n", "brota.log.1": "viejo\n"});
    let reg = |nombre: &str, pasos: Vec<Value>| con(caso(nombre, pasos, json!([]), json!([])), "registro", dos());
    vec![
        caso("sin registro", vec![ver(json!({})), bueno()], json!([]), json!([])),
        reg("ver y borrar", vec![ver(json!({"Sec-Fetch-Site": "same-origin"})), bueno(), ver(json!({}))]),
        reg("desde otra web", vec![ver(json!({"Sec-Fetch-Site": "cross-site"})), borrar("application/json", "{}", "cross-site"), ver(json!({"Sec-Fetch-Site": "same-site"}))]),
        reg("borrar mal pedido", vec![borrar("text/plain", "{}", "same-origin"), borrar("application/json", "no", "same-origin"), borrar("application/json", "[1]", "same-origin")]),
        con(reg("un invitado", vec![ver(json!({})), bueno()]), "invitado", json!(true)),
    ]
}

/// El canal: entero, vacio, sin esa pestaña y cortado («Giving up»), con lo que yt-dlp contesta y avisa en cada intento.
fn casos_de_canal() -> Vec<Value> {
    let de = |nombre: &str, tab: &str, n: u32, respuestas: Vec<String>, avisos: Vec<&str>| {
        let p = paso(&format!("/api/channel?id={CANAL}&tab={tab}&n={n}"));
        // dos veces: lo que sale mal no se guarda y se vuelve a pedir
        con(con(caso(nombre, vec![p.clone(), p], json!([]), json!([])), "en_orden", json!(respuestas)), "avisos", json!(avisos))
    };
    let rendido = "WARNING: [youtube:tab] Incomplete data received. Retrying (1/3)\nWARNING: [youtube:tab] Incomplete data received. Giving up after 3 retries\n";
    let sin = "ERROR: [youtube:tab] @canal: This channel does not have a shorts tab\n";
    let (tres, dos, uno) = (lista(["One", "Two", "Three"]), lista(["One", "Two", ""]), lista(["One", "", ""]));
    vec![
        de("canal completo", "videos", 3, vec![tres.clone()], vec![]),
        de("canal vacio", "videos", 3, vec![], vec![]),
        de("canal vacio en directos", "streams", 3, vec![], vec![]),
        de("canal sin pestaña", "shorts", 3, vec![], vec![sin]),
        de("cortado que se arregla", "videos", 5, vec![dos.clone(), tres.clone()], vec![rendido]),
        de("cortado dos veces", "videos", 5, vec![dos.clone(), uno.clone(), dos.clone(), uno.clone()], vec![rendido; 4]),
        de("cortado y luego vacio", "videos", 5, vec![dos.clone()], vec![rendido]),
        de("con los que se pedian no esta cortado", "videos", 2, vec![dos], vec![rendido]),
    ]
}

/// Fuentes caidas o que contestan otra cosa: los dos lo apuntan en `brota.log` en el mismo sitio y con el mismo tipo.
fn casos_de_fallos() -> Vec<Value> {
    let de = |nombre: &str, ruta: &str, http: Value| caso(nombre, vec![paso(ruta), paso(ruta)], json!([]), http);
    let sugerir = "/api/suggest?q=hola";
    let tramos = "/api/sponsor?id=abcdefghijk";
    let buscar = "/api/search?q=hola&n=5&fuentes=pt,ia";
    vec![
        de("sugerencias sin red", sugerir, json!([])),
        de("sugerencias rotas", sugerir, json!([["suggestqueries", "no es json"]])),
        de("tramos sin red", tramos, json!([])),
        de("tramos rotos", tramos, json!([["skipSegments", "no es json"]])),
        de("otras fuentes sin red", buscar, json!([])),
        de("otras fuentes rotas", buscar, json!([["https://", "no es json"]])),
        de("canal que no se puede comprobar", &format!("/api/canal?id={CANAL}"), json!([])),
    ]
}

/// «donde: Tipo» de cada linea de `brota.log`, sin repetir.
fn apuntado(carpeta: &Path) -> Vec<String> {
    let texto = std::fs::read_to_string(carpeta.join("brota.log")).unwrap_or_default();
    let mut l: Vec<String> = texto.lines().map(|l| l.chars().skip(20).collect::<String>().split(": ").take(2).collect::<Vec<_>>().join(": ")).collect();
    l.sort();
    l.dedup();
    l
}

type Vistas = Arc<Mutex<Vec<Value>>>;
type Tareas = Arc<Mutex<Vec<Tarea>>>;

fn estado(c: &Value) -> (tempfile::TempDir, Estado, Vistas, Tareas) {
    let t = tempfile::tempdir().unwrap();
    let d = Datos::en(t.path()).unwrap();
    d.guardar("config.json", &json!({"web": c["invitado"]})).unwrap();
    for (nombre, texto) in c["registro"].as_object().unwrap() {
        std::fs::write(t.path().join(nombre), texto.as_str().unwrap()).unwrap();
    }
    let tareas: Tareas = Arc::default();
    let pendientes = tareas.clone();
    let mut e = Estado::nuevo(d, "3.8.1").con_segundo_plano(move |x| pendientes.lock().unwrap().push(x));
    let vistas: Vistas = Arc::default();
    let buscar = |tabla: &Value, texto: &str| tabla.as_array().unwrap().iter().find(|p| texto.contains(p[0].as_str().unwrap())).map(|p| p[1].as_str().unwrap().to_string());
    let (v, tabla) = (vistas.clone(), c["yt"].clone());
    let (avisos, en_orden) = (c["avisos"].clone(), c["en_orden"].clone());
    e.ytdlp = Box::new(move |a| {
        let mut v = v.lock().unwrap();
        let n = v.len();
        v.push(json!(["yt", a]));
        nucleo::web::anotar_avisos(nucleo::web::leer_avisos(avisos[n].as_str().unwrap_or("").as_bytes()));
        if en_orden.is_array() {
            return en_orden[n].as_str().unwrap_or("").to_string();
        }
        buscar(&tabla, &a.join(" ")).unwrap_or_default()
    });
    let (v, tabla) = (vistas.clone(), c["http"].clone());
    e.obtener = Box::new(move |url, ua, _, segundos| {
        v.lock().unwrap().push(json!(["http", url, ua, segundos]));
        buscar(&tabla, url).map(String::into_bytes).ok_or(None)
    });
    (t, e, vistas, tareas)
}

fn pet(p: &Value) -> Peticion {
    let mut cabeceras = vec![("Host".to_string(), "127.0.0.1:8092".to_string())];
    cabeceras.extend(p["cabeceras"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())));
    let cuerpo = p["cuerpo"].as_str().unwrap_or("").as_bytes().to_vec();
    Peticion { metodo: p["metodo"].as_str().unwrap_or("GET").into(), ruta: p["ruta"].as_str().unwrap().into(), cabeceras, cuerpo, ip: "127.0.0.1".into(), puerto: 8092 }
}

/// Lo de detras puede salir en otro orden; de cada peticion por internet solo se compara a donde, como quien y cuanto espera.
fn en_orden(v: &[Value]) -> Vec<String> {
    let mut l: Vec<String> = v.iter().map(|x| if x[0] == "http" { json!(x.as_array().unwrap()[..4]).to_string() } else { x.to_string() }).collect();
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
fn contesta_pregunta_y_borra_lo_mismo_que_python() {
    let casos: Vec<Value> = [casos_de_feed(), casos_de_titulos(), casos_de_registro(), casos_de_canal(), casos_de_fallos()].concat();
    let de_python = python(&casos);
    let mut distintos = Vec::new();
    for (c, py) in casos.iter().zip(de_python.as_array().unwrap()) {
        let (t, e, vistas, tareas) = estado(c);
        let ejecutar = || {
            let l: Vec<Tarea> = std::mem::take(&mut *tareas.lock().unwrap());
            l.into_iter().for_each(|x| canales::ejecutar(&e, x));
        };
        for (i, (p, esperado)) in c["pasos"].as_array().unwrap().iter().zip(py["pasos"].as_array().unwrap()).enumerate() {
            if p["espera"] == json!(true) {
                ejecutar();
            }
            let r = responder(&e, &pet(p), T + i as i64);
            let nombre = format!("{} (paso {})", c["nombre"].as_str().unwrap(), i + 1);
            if json!(r.codigo) != esperado["codigo"] {
                distintos.push(format!("{nombre}: codigo Rust {} / Python {}", r.codigo, esperado["codigo"]));
                continue;
            }
            let mut archivos: Vec<String> = std::fs::read_dir(t.path()).unwrap().map(|x| x.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("brota.log")).collect();
            archivos.sort();
            if json!(archivos) != esperado["registro"] {
                distintos.push(format!("{nombre}: archivos Rust {archivos:?} / Python {}", esperado["registro"]));
            }
            if r.codigo != 200 {
                continue;
            }
            let texto = String::from_utf8_lossy(&r.cuerpo).into_owned();
            let cuerpo = esperado["cuerpo"].as_str().unwrap();
            if p["ruta"] == "/api/registro" {
                let disposicion = r.extra.iter().find(|x| x.0 == "Content-Disposition").map(|x| x.1.as_str());
                if texto != cuerpo || json!(r.tipo) != esperado["cabeceras"]["Content-Type"] || json!(disposicion) != esperado["cabeceras"]["Content-Disposition"] {
                    distintos.push(format!("{nombre}:\n  Rust   {texto:?} {} {disposicion:?}\n  Python {cuerpo:?} {}", r.tipo, esperado["cabeceras"]));
                }
                continue;
            }
            // como texto: asi tambien se compara el orden de los campos
            let rust = serde_json::from_str::<Value>(&texto).unwrap().to_string();
            let python = serde_json::from_str::<Value>(cuerpo).unwrap().to_string();
            if rust != python {
                distintos.push(format!("{nombre}:\n  Rust   {rust}\n  Python {python}"));
            }
        }
        ejecutar();
        // los casos del registro traen un brota.log inventado: ahi ya se comparan los archivos y su texto
        if c["registro"] == json!({}) && json!(apuntado(t.path())) != py["apuntado"] {
            distintos.push(format!("{}, brota.log:\n  Rust   {:?}\n  Python {}", c["nombre"].as_str().unwrap(), apuntado(t.path()), py["apuntado"]));
        }
        let (rust, python) = (en_orden(&vistas.lock().unwrap()), en_orden(py["llamadas"].as_array().unwrap()));
        if rust != python {
            distintos.push(format!("{}, preguntas:\n  Rust   {rust:?}\n  Python {python:?}", c["nombre"].as_str().unwrap()));
        }
    }
    assert!(distintos.is_empty(), "{}", distintos.join("\n"));
    // que la comparacion no sea de dos vacios
    let de = |nombre: &str, i: usize| {
        let caso = casos.iter().position(|c| c["nombre"] == nombre).unwrap();
        de_python[caso]["pasos"][i].clone()
    };
    let cuerpo = |v: Value| serde_json::from_str::<Value>(v["cuerpo"].as_str().unwrap()).unwrap();
    assert_eq!(cuerpo(de("feed normal", 0))["videos"].as_array().unwrap().len(), 2);
    assert_eq!(cuerpo(de("feed normal", 0))["ultimo"], "2026-05-03T00:00:00+00:00");
    assert_eq!(cuerpo(de("busqueda con luego en fr", 0))[0]["title"], "One");
    assert_eq!(cuerpo(de("busqueda con luego en fr", 1))["p"].as_array().unwrap().len(), 4);
    assert_eq!(cuerpo(de("canal con luego en ja", 2))["t"]["ccccccccccc"], "これはテスト");
    assert_eq!(cuerpo(de("busqueda con luego en fr", 3))[0]["title"], "Un");
    assert_eq!(de("ver y borrar", 0)["cuerpo"], "viejo\nnuevo: ñ\n");
    assert_eq!(de("ver y borrar", 1)["registro"], json!([]));
    assert_eq!(de("desde otra web", 0)["codigo"], 403);
    assert_eq!(de("feed, tope de invitados", 41)["codigo"], 429);
    assert_eq!(cuerpo(de("cortado que se arregla", 0))["videos"].as_array().unwrap().len(), 3);
    assert_eq!(cuerpo(de("cortado dos veces", 0))["cortado"], true);
    assert_eq!(cuerpo(de("cortado dos veces", 1))["cortado"], true);
    assert_eq!(cuerpo(de("canal vacio", 0))["fallo"], true);
    assert_eq!(cuerpo(de("canal sin pestaña", 0))["fallo"], Value::Null);
    let veces = |nombre: &str| de_python[casos.iter().position(|c| c["nombre"] == nombre).unwrap()]["llamadas"].as_array().unwrap().iter().filter(|x| x[0] == "yt").count(); // sin las de "¿existe el canal?"
    assert_eq!((veces("canal completo"), veces("canal sin pestaña"), veces("cortado que se arregla"), veces("cortado dos veces")), (1, 1, 2, 4));
}

/// Canales con entradas que no lo son: sin id, con id vacio o "null", o que ni siquiera son un objeto.
fn subs_sucias() -> Value {
    json!([{"id": CANAL, "name": "bueno"}, {"name": "sin id"}, {"id": ""}, {"id": "  "}, {"id": "null"}, {"id": " undefined "}, {"id": 7}, {"id": null}, "suelto", 3, null, [], {"id": "UCbcdefghijklmnopqrstuvw", "name": "otro"}])
}

#[test]
fn ajustes_y_suscripciones_como_python() {
    let ver = |ruta: &str| paso(ruta);
    let enviar = |ruta: &str, cuerpo: Value| json!({"ruta": ruta, "metodo": "POST", "cuerpo": cuerpo.to_string(), "cabeceras": {"Content-Type": "application/json", "Sec-Fetch-Site": "same-origin"}});
    let ajustes = |nombre: &str| caso(nombre, vec![ver("/api/config")], json!([]), json!([]));
    // la carpeta de Python es la misma para todos los casos: creada en uno, sigue en los siguientes
    let con_nota = |c: Value| con(c, "archivos", json!({"nota/otra.txt": ""}));
    let csv = "Channel Id,Channel Url,Channel Title\nUCcdefghijklmnopqrstuvwx,u,nuevo\n";
    let casos = vec![
        ajustes("ajustes sin carpeta de nota"),
        con_nota(ajustes("ajustes con carpeta de nota")),
        con_nota(con(ajustes("ajustes con la red abierta"), "red", json!(true))),
        con_nota(con(con(ajustes("ajustes de un invitado"), "invitado", json!(true)), "red", json!(true))),
        con(caso("suscripciones al leer", vec![ver("/api/state")], json!([]), json!([])), "archivos", json!({"datos.json": json!({"subs": subs_sucias()}).to_string()})),
        con(caso("suscripciones al guardar", vec![enviar("/api/state", json!({"subs": subs_sucias()})), ver("/api/state")], json!([]), json!([])), "archivos", json!({"datos.json": "{}"})),
        con(caso("suscripciones que no son lista", vec![enviar("/api/state", json!({"subs": {"id": CANAL}})), ver("/api/state")], json!([]), json!([])), "archivos", json!({"datos.json": "{}"})),
        con(caso("importar sobre suscripciones sucias", vec![enviar("/api/importar-subs", json!({"csv": csv})), ver("/api/state")], json!([]), json!([])), "archivos", json!({"datos.json": json!({"subs": subs_sucias()}).to_string()})),
    ];
    let de_python = python(&casos);
    // lo que depende de la carpeta temporal o del programa instalado no se compara
    let igualar = |v: &str| {
        let mut v: Value = serde_json::from_str(v).unwrap();
        for k in ["ffmpeg", "version", "ytdlp"] {
            if v.get(k).is_some_and(|x| !x.is_null()) {
                v[k] = json!("-");
            }
        }
        if let Some(ruta) = v.pointer("/nota/ruta").and_then(Value::as_str) {
            let fin: Vec<String> = Path::new(ruta).iter().rev().take(2).map(|x| x.to_string_lossy().into_owned()).collect();
            v["nota"]["ruta"] = json!(fin);
        }
        v
    };
    let mut distintos = Vec::new();
    for (c, py) in casos.iter().zip(de_python.as_array().unwrap()) {
        let (t, mut e, _, _) = estado(c);
        for (nombre, texto) in c["archivos"].as_object().into_iter().flatten() {
            let ruta = t.path().join(nombre);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, texto.as_str().unwrap()).unwrap();
        }
        if c["red"] == json!(true) {
            e.direccion_red = Box::new(|| format!("http://{}:8093/", nucleo::servidor::ip_de_red().unwrap_or_else(|| "127.0.0.1".into())));
        }
        for (i, (p, esperado)) in c["pasos"].as_array().unwrap().iter().zip(py["pasos"].as_array().unwrap()).enumerate() {
            let r = responder(&e, &pet(p), T + i as i64);
            let rust = (json!(r.codigo), igualar(&String::from_utf8_lossy(&r.cuerpo)).to_string());
            let python = (esperado["codigo"].clone(), igualar(esperado["cuerpo"].as_str().unwrap()).to_string());
            if rust != python {
                distintos.push(format!("{} (paso {}):\n  Rust   {rust:?}\n  Python {python:?}", c["nombre"].as_str().unwrap(), i + 1));
            }
        }
    }
    assert!(distintos.is_empty(), "{}", distintos.join("\n"));
    // que la comparacion no sea de dos vacios
    let cuerpo = |caso: usize, paso: usize| serde_json::from_str::<Value>(de_python[caso]["pasos"][paso]["cuerpo"].as_str().unwrap()).unwrap();
    assert_eq!(cuerpo(1, 0)["nota"]["carpeta"], true);
    assert!(cuerpo(2, 0)["red"].as_str().unwrap().starts_with("http://"));
    assert_eq!(cuerpo(3, 0)["red"], "");
    assert_eq!(cuerpo(4, 0)["subs"].as_array().unwrap().len(), 2);
    assert_eq!(cuerpo(5, 1)["subs"].as_array().unwrap().len(), 2);
    assert_eq!(cuerpo(7, 0)["subs"].as_array().unwrap().len(), 3);
}
