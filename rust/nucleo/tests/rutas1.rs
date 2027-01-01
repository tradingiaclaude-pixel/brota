//! Rutas del bloque 1 (lectura y utilidades) por la puerta de entrada de verdad: `responder`.
//! Sin red ni yt-dlp: las dos cosas se sustituyen en `Estado` por funciones de prueba.
use nucleo::cuentas::sha256_hex;
use nucleo::datos::Datos;
use nucleo::google::Consulta;
use nucleo::servidor::{responder, Estado, Peticion, Respuesta};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const ID: &str = "cliente-123.apps.googleusercontent.com";
const T: i64 = 1_800_000_000_000;
const VID: &str = "dQw4w9WgXcQ";
const UC: &str = "UCaaaaaaaaaaaaaaaaaaaaaa";

fn nuevo() -> (tempfile::TempDir, Estado) {
    let t = tempfile::tempdir().unwrap();
    let d = Datos::en(t.path()).unwrap();
    d.guardar("config.json", &json!({"google_client_id": ID, "admins": []})).unwrap();
    let mut e = Estado::nuevo(d, "3.8.1");
    e.obtener = Box::new(|_, _, _, _| Err(None)); // sin conexion, salvo que la prueba diga otra cosa
    e.ytdlp = Box::new(|_| String::new());
    (t, e)
}

fn con_obtener(e: &mut Estado, f: impl Fn(&str) -> Result<Vec<u8>, Option<u16>> + Send + Sync + 'static) -> Arc<Mutex<Vec<String>>> {
    let vistas = Arc::new(Mutex::new(Vec::new()));
    let v2 = vistas.clone();
    e.obtener = Box::new(move |url, _, _, _| {
        v2.lock().unwrap().push(url.to_string());
        f(url)
    });
    vistas
}

fn con_ytdlp(e: &mut Estado, salida: String) -> Arc<Mutex<Vec<Vec<String>>>> {
    let vistas = Arc::new(Mutex::new(Vec::new()));
    let v2 = vistas.clone();
    e.ytdlp = Box::new(move |a| {
        v2.lock().unwrap().push(a.to_vec());
        salida.clone()
    });
    vistas
}

fn get(ruta: &str) -> Peticion {
    Peticion { metodo: "GET".into(), ruta: ruta.into(), cabeceras: vec![("Host".into(), "127.0.0.1:8092".into())], cuerpo: Vec::new(), ip: "127.0.0.1".into(), puerto: 8092 }
}

fn post(ruta: &str, cuerpo: &str) -> Peticion {
    let c = vec![("Host".into(), "127.0.0.1:8092".into()), ("Content-Type".into(), "application/json".into()), ("Content-Length".into(), cuerpo.len().to_string())];
    Peticion { metodo: "POST".into(), ruta: ruta.into(), cabeceras: c, cuerpo: cuerpo.as_bytes().to_vec(), ip: "127.0.0.1".into(), puerto: 8092 }
}

fn de_fuera(mut p: Peticion) -> Peticion {
    p.ip = "192.168.1.9".into();
    p
}

fn cuerpo(r: &Respuesta) -> Value {
    serde_json::from_slice(&r.cuerpo).unwrap()
}

fn ir(e: &Estado, p: &Peticion) -> Respuesta {
    responder(e, p, T)
}

// ---------- lectura ----------

#[test]
fn suggest_devuelve_ocho_y_se_acuerda() {
    let (_t, mut e) = nuevo();
    let vistas = con_obtener(&mut e, |_| Ok(br#"["hola mundo",["hola mundo","hola a todos","a","b","c","d","e","f","g","h"]]"#.to_vec()));
    let r = ir(&e, &get("/api/suggest?q=hola+mundo"));
    assert_eq!(r.codigo, 200);
    assert_eq!(cuerpo(&r), json!(["hola mundo", "hola a todos", "a", "b", "c", "d", "e", "f"]));
    assert!(vistas.lock().unwrap()[0].ends_with("&q=hola%20mundo"));
    assert_eq!(cuerpo(&ir(&e, &get("/api/suggest?q=hola+mundo"))).as_array().unwrap().len(), 8);
    assert_eq!(vistas.lock().unwrap().len(), 1); // la segunda vez, de la memoria
    for ruta in ["/api/suggest?q=+++", "/api/suggest"] {
        assert_eq!(cuerpo(&ir(&e, &get(ruta))), json!([]));
    }
    assert_eq!(vistas.lock().unwrap().len(), 1);
}

#[test]
fn suggest_sin_red_es_lista_vacia() {
    let (_t, e) = nuevo();
    let r = ir(&e, &get("/api/suggest?q=algo"));
    assert_eq!((r.codigo, cuerpo(&r)), (200, json!([])));
}

#[test]
fn sponsor_filtra_por_video() {
    let (_t, mut e) = nuevo();
    let datos = json!([{"videoID": VID, "segments": [{"segment": [1.5, 9], "category": "sponsor", "UUID": "x"}, {"segment": [20, 30], "category": "selfpromo"}]},
                       {"videoID": "otroVideo11", "segments": [{"segment": [0, 1], "category": "sponsor"}]}]);
    let vistas = con_obtener(&mut e, move |_| Ok(serde_json::to_vec(&datos).unwrap()));
    let r = ir(&e, &get(&format!("/api/sponsor?id={VID}")));
    assert_eq!(cuerpo(&r), json!([[1.5, 9, "sponsor"], [20, 30, "selfpromo"]]));
    // solo salen 4 letras del hash, nunca el ID del video
    let url = vistas.lock().unwrap()[0].clone();
    assert!(url.contains(&format!("/skipSegments/{}?categories=", &sha256_hex(VID)[..4])), "{url}");
    assert!(!url.contains(VID));
    for ruta in ["/api/sponsor?id=corto", "/api/sponsor"] {
        assert_eq!(ir(&e, &get(ruta)).codigo, 400);
    }
}

#[test]
fn sponsor_sin_tramos_es_vacio() {
    let (_t, mut e) = nuevo();
    con_obtener(&mut e, |_| Err(Some(404)));
    assert_eq!(cuerpo(&ir(&e, &get(&format!("/api/sponsor?id={VID}")))), json!([]));
}

#[test]
fn comentarios_solo_los_de_primer_nivel() {
    let (_t, mut e) = nuevo();
    let salida = json!({"comments": [
        {"parent": "root", "author": "A", "author_thumbnail": "u", "text": "hola", "like_count": 3, "_time_text": "hace 1 dia", "is_pinned": true, "id": "zz"},
        {"parent": "c1", "author": "B", "text": "respuesta"}]});
    let vistas = con_ytdlp(&mut e, salida.to_string());
    let r = ir(&e, &get(&format!("/api/comments?id={VID}")));
    assert_eq!(r.codigo, 200);
    assert_eq!(cuerpo(&r), json!([{"author": "A", "author_thumbnail": "u", "text": "hola", "like_count": 3, "_time_text": "hace 1 dia", "is_pinned": true}]));
    let args = vistas.lock().unwrap()[0].clone();
    assert!(args.contains(&"--write-comments".to_string()));
    assert_eq!(args.last().unwrap(), &format!("https://www.youtube.com/watch?v={VID}"));
    // PeerTube e Internet Archive: sin comentarios aqui; un ID raro: 400
    assert_eq!(cuerpo(&ir(&e, &get("/api/comments?id=ia~algo"))), json!([]));
    assert_eq!(vistas.lock().unwrap().len(), 1);
    assert_eq!(ir(&e, &get("/api/comments?id=xx")).codigo, 400);
}

fn ficha_de_canal() -> String {
    json!({"channel": "Ana", "channel_id": UC, "uploader_id": "@ana", "channel_follower_count": 1200, "description": "d",
           "thumbnails": [{"id": "avatar_uncropped", "url": "https://x/a=s0"}, {"id": "banner_uncropped", "url": "https://x/b=s0"}],
           "entries": [{"id": VID, "title": "T", "duration": 10, "view_count": 5, "live_status": "not_live", "extra": 1}, {"id": "corto", "title": "no"}]})
    .to_string()
}

#[test]
fn canal_de_youtube() {
    let (_t, mut e) = nuevo();
    let vistas = con_ytdlp(&mut e, ficha_de_canal());
    let r = ir(&e, &get("/api/channel?id=@ana&tab=videos&n=100"));
    assert_eq!(r.codigo, 200);
    let v = cuerpo(&r);
    assert_eq!((v["name"].as_str(), v["handle"].as_str(), v["followers"].clone()), (Some("Ana"), Some("@ana"), json!(1200)));
    assert_eq!(v["avatar"], "https://x/a=s176");
    assert_eq!(v["banner"], "https://x/b=w1707");
    assert_eq!(v["videos"].as_array().unwrap().len(), 1);
    assert_eq!(v["videos"][0], json!({"id": VID, "title": "T", "channel": "Ana", "channel_id": UC, "duration": 10, "view_count": 5, "live_status": "not_live"}));
    let args = vistas.lock().unwrap()[0].clone();
    assert_eq!(args[0], "https://www.youtube.com/@ana/videos");
    assert!(args.contains(&"1:60".to_string())); // nunca mas de 60
    for ruta in ["/api/channel?id=@ana&tab=otra", "/api/channel?id=malo", "/api/channel?id=@ana&n=abc", "/api/channel"] {
        assert_eq!(ir(&e, &get(ruta)).codigo, 400, "{ruta}");
    }
}

#[test]
fn canal_que_ya_no_existe_solo_con_404_de_youtube() {
    let ruta = format!("/api/channel?id={UC}");
    let (_t, mut e) = nuevo();
    con_obtener(&mut e, |_| Err(Some(404)));
    assert_eq!(ir(&e, &get(&ruta)).codigo, 404);
    let (_t2, e2) = nuevo(); // sin conexion: no se dice que no existe
    assert_eq!(ir(&e2, &get(&ruta)).codigo, 200);
}

#[test]
fn imagen_de_la_cache() {
    let (_t, mut e) = nuevo();
    let foto = b"\xff\xd8\xff-foto".to_vec();
    let f2 = foto.clone();
    let vistas = con_obtener(&mut e, move |_| Ok(f2.clone()));
    let ruta = "/api/img?u=https://i.ytimg.com/vi/x/hq.jpg";
    let r = ir(&e, &get(ruta));
    assert_eq!((r.codigo, r.tipo), (200, "image/jpeg"));
    assert_eq!(r.cuerpo, foto);
    assert!(r.extra.iter().any(|(k, v)| *k == "Cache-Control" && v == "max-age=604800"));
    assert_eq!(ir(&e, &get(ruta)).cuerpo, foto);
    assert_eq!(vistas.lock().unwrap().len(), 1); // la segunda, del disco
    assert_eq!(ir(&e, &get("/api/img?u=https://evil.example.com/a.jpg")).codigo, 400);
    assert_eq!(ir(&e, &get("/api/img")).codigo, 400);
    // un invitado sin perfil la ve, pero no se guarda en el disco
    let otra = "/api/img?u=https://yt3.ggpht.com/abc";
    ir(&e, &de_fuera(get(otra)));
    ir(&e, &de_fuera(get(otra)));
    assert_eq!(vistas.lock().unwrap().len(), 3);
}

#[test]
fn imagen_sin_red_es_500() {
    let (_t, e) = nuevo();
    assert_eq!(ir(&e, &get("/api/img?u=https://i.ytimg.com/vi/x/hq.jpg")).codigo, 500);
}

fn canal_analizado(e: &Estado) {
    let v = |id: &str, titulo: &str, fecha: &str, desc: &str, frases: Value| json!({"id": id, "title": titulo, "date": fecha, "description": desc, "frases": frases});
    let videos = json!([
        v("vid00000001", "Uno", "2025-01-01", "mira https://github.com/Ana/repo-uno y https://github.com/sponsors/x https://ejemplo.org/a https://youtu.be/zz",
          json!([[0, "hoy veremos cargo y como instalar cargo en tu equipo ahora mismo"], [10, "despues compilamos un proyecto pequeño con cargo paso a paso"]])),
        v("vid00000002", "Dos", "2025-01-02", "", json!([[0, "segundo capitulo sobre cargo y sus dependencias con ejemplos claros"], [7, "vamos a revisar manifiestos bonitos y sencillos"]])),
        v("vid00000003", "Tres", "2025-01-03", "", json!([[0, "tercer episodio mezcla cargo con tokio para programar tareas asincronas"], [5, "explicamos futuros ejecutores y canales entre tareas"]])),
        v("vid00000004", "Cuatro", "2025-01-04", "", json!([[0, "cuarto episodio profundiza tokio y sus runtimes multihilo avanzados"], [9, "terminamos con medicion de rendimiento real"]])),
    ]);
    e.datos.guardar("canales/@ana.json", &json!({"name": "Ana", "t": 1700000000000i64, "videos": videos, "pendientes": 0})).unwrap();
    let pocos = json!([v("vid00000001", "Uno", "2025-01-01", "", json!([[0, "algo"]])), v("vid00000002", "Dos", "2025-01-02", "", json!([[0, "algo mas"]]))]);
    e.datos.guardar("canales/@pocos.json", &json!({"name": "Pocos", "t": 1, "videos": pocos})).unwrap();
}

#[test]
fn resumen_de_un_canal_analizado() {
    let (_t, e) = nuevo();
    canal_analizado(&e);
    let v = cuerpo(&ir(&e, &get("/api/canal?id=@ana")));
    assert_eq!(v["activo"], false);
    assert_eq!((v["analizado"].clone(), v["name"].clone(), v["videos"].clone(), v["con_texto"].clone()), (json!(true), json!("Ana"), json!(4), json!(4)));
    assert_eq!(v["repos"].as_array().unwrap().len(), 1);
    assert_eq!(v["repos"][0]["repo"], "Ana/repo-uno");
    assert_eq!(v["repos"][0]["videos"], json!([{"id": "vid00000001", "title": "Uno"}]));
    assert_eq!(v["repos"][0]["info"], Value::Null);
    assert_eq!(v["dominios"], json!([["ejemplo.org", 1]])); // youtu.be y github.com tienen su sitio aparte
    let nada = cuerpo(&ir(&e, &get("/api/canal?id=@nadie")));
    assert_eq!(nada, json!({"activo": false, "analizado": false}));
}

#[test]
fn buscar_en_un_canal() {
    let (_t, e) = nuevo();
    canal_analizado(&e);
    let v = cuerpo(&ir(&e, &get("/api/canal?id=@ana&q=tokio")));
    let ids: Vec<&str> = v.as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["vid00000003", "vid00000004"]);
    assert_eq!(v[0]["t"], 0);
    assert!(v[0]["texto"].as_str().unwrap().contains("tokio"));
    assert_eq!(cuerpo(&ir(&e, &get("/api/canal?id=@ana&q=a"))), json!([])); // una sola letra no cuenta
    assert_eq!(cuerpo(&ir(&e, &get("/api/canal?id=@ana&q=zzzzz"))), json!([]));
}

#[test]
fn curso_de_un_canal() {
    let (_t, e) = nuevo();
    canal_analizado(&e);
    let c = cuerpo(&ir(&e, &get("/api/canal?id=@ana&curso=1")));
    assert_eq!(c["curso"], true);
    assert_eq!(c["name"], "Ana");
    let lecciones = c["lecciones"].as_array().unwrap();
    assert_eq!(lecciones.len(), 4);
    for l in lecciones {
        assert!(!l["conceptos"].as_array().unwrap().is_empty());
        let p = &l["pregunta"];
        assert!(p["texto"].as_str().unwrap().contains("____"));
        let r = p["respuesta"].as_str().unwrap();
        let o: Vec<&str> = p["opciones"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
        assert!(o.len() == 4 && o.contains(&r), "{o:?}");
    }
    assert!(c["base"].as_array().unwrap().contains(&json!("cargo")));
    // las mismas preguntas cada vez
    assert_eq!(c, cuerpo(&ir(&e, &get("/api/canal?id=@ana&curso=1"))));
    let poco = cuerpo(&ir(&e, &get("/api/canal?id=@pocos&curso=1")));
    assert_eq!(poco["curso"], false);
}

#[test]
fn canal_pide_un_id_bueno_y_cierra_el_analisis_a_otras_webs() {
    let (_t, e) = nuevo();
    canal_analizado(&e);
    assert_eq!(ir(&e, &get("/api/canal?id=malo")).codigo, 400);
    assert_eq!(ir(&e, &get("/api/canal")).codigo, 400);
    let mut ajena = get("/api/canal?id=@ana&empezar=1");
    ajena.cabeceras.push(("Sec-Fetch-Site".into(), "cross-site".into()));
    assert_eq!(ir(&e, &ajena).codigo, 403);
    let mut propia = get("/api/canal?id=@ana&repos=1");
    propia.cabeceras.push(("Sec-Fetch-Site".into(), "same-origin".into()));
    assert_eq!(ir(&e, &propia).codigo, 200);
}

// ---------- utilidades ----------

#[test]
fn algoritmo_se_firma_y_se_comprueba() {
    let (_t, e) = nuevo();
    let r = ir(&e, &post("/api/algoritmo", r#"{"firmar": {"w": [1, 2], "knobs": {"explore": 0.5}, "temas": "rust", "reglas": ["a"]}}"#));
    assert_eq!(r.codigo, 200);
    let v = cuerpo(&r);
    assert_eq!(v["alg"]["de"], "El dueño de este Brota");
    assert_eq!(v["alg"]["knobs"], json!({"explore": 0.5, "fresh": 0.3}));
    let sig = v["sig"].as_str().unwrap().to_string();
    assert_eq!(sig.len(), 64);
    let bueno = json!({"comprobar": v["alg"], "sig": sig}).to_string();
    assert_eq!(cuerpo(&ir(&e, &post("/api/algoritmo", &bueno))), json!({"ok": true}));
    let mut tocado = v["alg"].clone();
    tocado["temas"] = json!("otra cosa");
    let malo = json!({"comprobar": tocado, "sig": sig}).to_string();
    assert_eq!(cuerpo(&ir(&e, &post("/api/algoritmo", &malo))), json!({"ok": false}));
    assert_eq!(cuerpo(&ir(&e, &post("/api/algoritmo", "{}"))), json!({"ok": false}));
    // un invitado sin cuenta no firma
    assert_eq!(ir(&e, &de_fuera(post("/api/algoritmo", r#"{"firmar": {}}"#))).codigo, 401);
}

#[test]
fn red_solo_la_abre_el_dueno() {
    let (_t, mut e) = nuevo();
    let llamadas = Arc::new(AtomicUsize::new(0));
    let l2 = llamadas.clone();
    e.poner_red = Box::new(move |on| {
        l2.fetch_add(1, Ordering::SeqCst);
        Ok(if on { "http://192.168.1.20:8093/".to_string() } else { String::new() })
    });
    assert_eq!(cuerpo(&ir(&e, &post("/api/red", r#"{"on": true}"#))), json!({"red": "http://192.168.1.20:8093/"}));
    let c = e.datos.leer("config.json", json!({})).unwrap();
    assert_eq!((c["red"].clone(), c["google_client_id"].clone()), (json!(true), json!(ID))); // lo demas de la configuracion se queda
    assert_eq!(cuerpo(&ir(&e, &post("/api/red", r#"{"on": false}"#))), json!({"red": ""}));
    assert_eq!(e.datos.leer("config.json", json!({})).unwrap()["red"], false);
    assert_eq!(ir(&e, &de_fuera(post("/api/red", r#"{"on": true}"#))).codigo, 403);
    assert_eq!(llamadas.load(Ordering::SeqCst), 2);
}

#[test]
fn ytdlp_automatico_o_el_que_trae_brota() {
    let (_t, mut e) = nuevo();
    let bajadas = Arc::new(AtomicUsize::new(0));
    let b2 = bajadas.clone();
    e.bajar_ytdlp = Box::new(move || {
        b2.fetch_add(1, Ordering::SeqCst);
    });
    let r = cuerpo(&ir(&e, &post("/api/ytdlp", r#"{"auto": true}"#)));
    assert_eq!((r["auto"].clone(), r["version"].clone(), r["fija"].clone()), (json!(true), json!(nucleo::ytdlp::VERSION), json!(nucleo::ytdlp::VERSION)));
    assert_eq!(bajadas.load(Ordering::SeqCst), 1);
    assert_eq!(e.datos.leer("config.json", json!({})).unwrap()["ytdlp_ok"], true);
    let r = cuerpo(&ir(&e, &post("/api/ytdlp", r#"{"auto": false}"#)));
    assert_eq!(r["auto"], false);
    assert_eq!(bajadas.load(Ordering::SeqCst), 1); // apagado: no se baja nada
    // el dueño lo ve en la configuracion; un invitado, no
    assert_eq!(cuerpo(&ir(&e, &get("/api/config")))["ytdlp"]["auto"], false);
    assert_eq!(cuerpo(&ir(&e, &de_fuera(get("/api/config"))))["ytdlp"], Value::Null);
    assert_eq!(ir(&e, &de_fuera(post("/api/ytdlp", r#"{"auto": true}"#))).codigo, 403);
}

fn con_google() -> (tempfile::TempDir, Estado) {
    let (t, mut e) = nuevo();
    e.consultar = Box::new(|c| {
        if c == "malo" {
            return Err(Consulta::Rechazado);
        }
        Ok(json!({"aud": ID, "iss": "https://accounts.google.com", "email_verified": "true", "exp": "1800003600",
                  "sub": c, "email": format!("{c}@Example.com"), "name": c.to_uppercase()}))
    });
    (t, e)
}

#[test]
fn lista_de_espera() {
    let (_t, e) = con_google();
    let r = cuerpo(&ir(&e, &post("/api/espera", r#"{"credential": "ana", "plus": true}"#)));
    assert_eq!(r, json!({"ok": true, "nuevo": true, "name": "ANA", "puesto": 1}));
    let otra_vez = cuerpo(&ir(&e, &post("/api/espera", r#"{"credential": "ana"}"#)));
    assert_eq!(otra_vez, json!({"ok": true, "nuevo": false, "name": "ANA", "puesto": 1}));
    let luis = cuerpo(&ir(&e, &post("/api/espera", r#"{"credential": "luis"}"#)));
    assert_eq!((luis["nuevo"].clone(), luis["puesto"].clone()), (json!(true), json!(2)));
    let l = e.datos.leer("espera.json", json!([])).unwrap();
    assert_eq!(l.as_array().unwrap().len(), 2);
    assert_eq!(l[0], json!({"email": "ana@example.com", "name": "ANA", "t": T, "plus": true}));
    assert_eq!(l[1]["plus"], false);
    let malo = ir(&e, &post("/api/espera", r#"{"credential": "malo"}"#));
    assert_eq!(malo.codigo, 400);
    assert_eq!(cuerpo(&malo)["error"], "token de Google no válido");
}

#[test]
fn importar_suscripciones() {
    let (_t, e) = nuevo();
    let csv = "ID del canal,URL del canal,Título del canal\nUCaaaaaaaaaaaaaaaaaaaaaa,u,Ana\nUCbbbbbbbbbbbbbbbbbbbbbb,u,Beto\nsin-id,u,x\n";
    let cuerpo_post = json!({"csv": csv}).to_string();
    let r = cuerpo(&ir(&e, &post("/api/importar-subs", &cuerpo_post)));
    assert_eq!((r["ok"].clone(), r["importados"].clone(), r["ya"].clone(), r["fuera"].clone(), r["malas"].clone()), (json!(true), json!(2), json!(0), json!(0), json!(1)));
    assert_eq!(r["subs"], json!([{"id": UC, "name": "Ana"}, {"id": "UCbbbbbbbbbbbbbbbbbbbbbb", "name": "Beto"}]));
    assert!(r["rev"].as_i64().unwrap() > 0);
    let guardado = e.datos.leer("datos.json", json!({})).unwrap();
    assert_eq!(guardado["subs"], r["subs"]);
    assert_eq!(guardado["history"], json!([])); // el resto del estado, con sus valores de siempre
    // otra vez: ya estaban
    let r2 = cuerpo(&ir(&e, &post("/api/importar-subs", &cuerpo_post)));
    assert_eq!((r2["importados"].clone(), r2["ya"].clone()), (json!(0), json!(2)));
    // lo que no vale
    let msg = |c: &str| {
        let r = ir(&e, &post("/api/importar-subs", c));
        assert_eq!(r.codigo, 400);
        cuerpo(&r)["error"].as_str().unwrap().to_string()
    };
    assert!(msg(r#"{"csv": 5}"#).starts_with("Este archivo no es el subscriptions.csv"));
    assert!(msg(r#"{}"#).starts_with("Este archivo no es el subscriptions.csv"));
    assert!(msg(r#"{"csv": "a,b,c\n1,2,3"}"#).starts_with("Este archivo no es el subscriptions.csv"));
    assert_eq!(ir(&e, &de_fuera(post("/api/importar-subs", &cuerpo_post))).codigo, 403);
}

fn release(tag: &str, assets: Value) -> Vec<u8> {
    json!({"tag_name": tag, "draft": false, "prerelease": false, "assets": assets}).to_string().into_bytes()
}

fn asset(nombre: &str) -> Value {
    json!({"name": nombre, "digest": format!("sha256:{}", "a".repeat(64)), "size": 1000})
}

fn buscar(e: &Estado) -> Value {
    cuerpo(&ir(e, &post("/api/actualizar", r#"{"accion": "buscar"}"#)))
}

#[test]
fn actualizar_hay_version_nueva() {
    let (_t, mut e) = nuevo();
    e.sistema = "windows";
    e.act.programa = Some("Brota".into());
    let r = release("v3.9.0", json!([asset("Brota.exe"), asset("Brota-Linux.tar.gz")]));
    let vistas = con_obtener(&mut e, move |_| Ok(r.clone()));
    let v = buscar(&e);
    assert_eq!(v, json!({"actual": "3.8.1", "ultima": "3.9.0", "hay": true, "enlace": "https://github.com/tradingiaclaude-pixel/brota/releases/latest", "tipo": "exe", "reinstalar": false}));
    buscar(&e);
    assert_eq!(vistas.lock().unwrap().len(), 1); // en un minuto no vuelve a preguntar
    assert!(vistas.lock().unwrap()[0].starts_with("https://api.github.com/repos/tradingiaclaude-pixel/brota/"));
}

#[test]
fn actualizar_no_ofrece_bajar_de_version() {
    let (_t, mut e) = nuevo();
    e.sistema = "linux";
    e.act.programa = Some("Brota".into());
    let r = release("v3.8.0", json!([asset("Brota-Linux.tar.gz")]));
    con_obtener(&mut e, move |_| Ok(r.clone()));
    let v = buscar(&e);
    assert_eq!((v["hay"].clone(), v["tipo"].clone()), (json!(false), json!("targz")));
}

#[test]
fn actualizar_serie_nueva_sin_archivo_es_manual() {
    let (_t, mut e) = nuevo();
    e.sistema = "windows";
    e.act.programa = Some("Brota".into());
    let r = release("v1.0.0", json!([asset("Brota-Android.apk")]));
    con_obtener(&mut e, move |_| Ok(r.clone()));
    let v = buscar(&e);
    assert_eq!((v["hay"].clone(), v["tipo"].clone(), v["ultima"].clone()), (json!(false), json!("manual"), json!("1.0.0")));
}

#[test]
fn actualizar_sin_huella_es_error_de_red() {
    let (_t, mut e) = nuevo();
    e.sistema = "windows";
    e.act.programa = Some("Brota".into());
    let r = release("v3.9.0", json!([{"name": "Brota.exe", "size": 1000}]));
    con_obtener(&mut e, move |_| Ok(r.clone()));
    assert_eq!(buscar(&e), json!({"error": "red"}));
    let (_t2, e2) = nuevo(); // sin conexion
    assert_eq!(buscar(&e2), json!({"error": "red"}));
}

#[test]
fn actualizar_borrador_o_etiqueta_rara_no_valen() {
    for cuerpo_gh in [r#"{"tag_name": "v3.9.0", "draft": true}"#, r#"{"tag_name": "nightly"}"#, r#"[1]"#, "no es json"] {
        let (_t, mut e) = nuevo();
        let c = cuerpo_gh.as_bytes().to_vec();
        con_obtener(&mut e, move |_| Ok(c.clone()));
        assert_eq!(buscar(&e), json!({"error": "red"}), "{cuerpo_gh}");
    }
}

#[test]
fn actualizar_solo_el_dueno_desde_su_ordenador() {
    let (_t, e) = nuevo();
    let p = |cuerpo: &str| post("/api/actualizar", cuerpo);
    assert_eq!(cuerpo(&ir(&e, &p(r#"{"accion": "estado"}"#))), json!({"estado": "libre", "causa": "", "pct": 0}));
    assert_eq!(ir(&e, &p(r#"{"accion": "otra"}"#)).codigo, 400);
    assert_eq!(ir(&e, &p("{}")).codigo, 400);
    let mut ajena = p(r#"{"accion": "estado"}"#);
    ajena.cabeceras.push(("Sec-Fetch-Site".into(), "cross-site".into()));
    assert_eq!(ir(&e, &ajena).codigo, 403);
    assert_eq!(ir(&e, &de_fuera(p(r#"{"accion": "estado"}"#))).codigo, 403);
    let mut otro_nombre = p(r#"{"accion": "estado"}"#);
    otro_nombre.cabeceras[0].1 = "localhost:8092".into();
    assert_eq!(ir(&e, &otro_nombre).codigo, 200);
    let (_t2, mut en_la_red) = nuevo();
    en_la_red.lan_ip = Some("192.168.1.20".into());
    let mut por_ip = p(r#"{"accion": "estado"}"#);
    por_ip.cabeceras[0].1 = "192.168.1.20:8092".into();
    assert_eq!(ir(&en_la_red, &por_ip).codigo, 403); // ni con la direccion de red de este mismo ordenador
}

#[test]
fn rutas_que_no_existen_siguen_en_404() {
    let (_t, e) = nuevo();
    assert_eq!(ir(&e, &get("/api/nada")).codigo, 404);
    assert_eq!(ir(&e, &post("/api/nada", "{}")).codigo, 404);
}

// ---------- cuanto tarda un video ----------

#[test]
fn fase_apunta_solo_milisegundos_y_solo_del_dueno() {
    let (t, e) = nuevo();
    let pide = |c: &str| ir(&e, &post("/api/fase", c)).codigo;
    for malo in ["{}", r#"{"ms": -1}"#, r#"{"ms": 600001}"#, r#"{"ms": 1.5}"#, r#"{"ms": true}"#, r#"{"ms": "9"}"#] {
        assert_eq!(pide(malo), 400, "{malo}");
    }
    assert_eq!(ir(&e, &de_fuera(post("/api/fase", r#"{"ms": 5}"#))).codigo, 403);
    let mut otra_web = post("/api/fase", r#"{"ms": 5}"#);
    otra_web.cabeceras.push(("Sec-Fetch-Site".into(), "cross-site".into()));
    assert_eq!(ir(&e, &otra_web).codigo, 403);
    assert!(!t.path().join("brota.log").exists());
    assert_eq!(pide(r#"{"ms": 1234, "titulo": "secreto"}"#), 200);
    assert_eq!(pide(r#"{"ms": 0, "oculta": true}"#), 200);
    let log = std::fs::read_to_string(t.path().join("brota.log")).unwrap();
    let lineas: Vec<&str> = log.lines().map(|l| &l[l.find("fase").unwrap()..]).collect();
    assert_eq!(lineas, ["fase reproduccion: 1234 ms", "fase reproduccion: 0 ms (ventana oculta)"]);
}
