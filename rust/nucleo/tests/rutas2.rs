//! Rutas del bloque 2 (chat, comunidades, muro y canales federados) por la puerta de entrada de verdad: `responder`.
//! Sin red: la conexion a otro Brota se sustituye en `Estado` por una funcion de prueba. Los mensajes llevan texto
//! cifrado de mentira (el servidor solo comprueba la forma, nunca lo abre).
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use nucleo::cuentas::sha256_hex;
use nucleo::datos::Datos;
use nucleo::servidor::{responder, Estado, Peticion, Respuesta};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const T: i64 = 1_800_000_000_000;
const ANA: &str = "tok-ana-0123456789abcdefghij";
const BETO: &str = "tok-beto-0123456789abcdefghi";
const CARLOS: &str = "tok-carlos-0123456789abcdefg";
const VID: &str = "dQw4w9WgXcQ";
const FOTO_CIFRADA: &str = "data:application/octet-stream;base64,QUJDRA==";

fn nuevo() -> (tempfile::TempDir, Estado) {
    let t = tempfile::tempdir().unwrap();
    let d = Datos::en(t.path()).unwrap();
    d.guardar("config.json", &json!({"admins": []})).unwrap();
    let mut e = Estado::nuevo(d, "3.8.1");
    e.obtener = Box::new(|_, _, _, _| Err(None));
    e.ytdlp = Box::new(|_| String::new());
    (t, e)
}

/// Un perfil con su sesion (como los deja `/api/perfil`).
fn perfil(e: &Estado, sub: &str, nombre: &str, tok: &str, extra: Value) {
    let mut us = e.datos.leer("usuarios.json", json!({})).unwrap();
    let mut u = json!({"sub": sub, "name": nombre, "picture": "", "t": T, "claves": {}});
    for (k, v) in extra.as_object().unwrap() {
        u[k.as_str()] = v.clone();
    }
    us[sub] = u;
    e.datos.guardar("usuarios.json", &us).unwrap();
    let mut ss = e.datos.leer("sesiones.json", json!({})).unwrap();
    ss[sha256_hex(tok).as_str()] = json!(sub);
    e.datos.guardar("sesiones.json", &ss).unwrap();
}

fn trio(e: &Estado) {
    perfil(e, "ana", "Ana", ANA, json!({}));
    perfil(e, "beto", "Beto", BETO, json!({}));
    perfil(e, "carlos", "Carlos", CARLOS, json!({}));
}

fn get(ruta: &str) -> Peticion {
    Peticion { metodo: "GET".into(), ruta: ruta.into(), cabeceras: vec![("Host".into(), "127.0.0.1:8092".into())], cuerpo: Vec::new(), ip: "127.0.0.1".into(), puerto: 8092 }
}

fn post(ruta: &str, cuerpo: &str) -> Peticion {
    let c = vec![("Host".into(), "127.0.0.1:8092".into()), ("Content-Type".into(), "application/json".into()), ("Content-Length".into(), cuerpo.len().to_string())];
    Peticion { metodo: "POST".into(), ruta: ruta.into(), cabeceras: c, cuerpo: cuerpo.as_bytes().to_vec(), ip: "127.0.0.1".into(), puerto: 8092 }
}

fn con(mut p: Peticion, tok: &str) -> Peticion {
    p.cabeceras.push(("Cookie".into(), format!("brota={tok}")));
    p
}

fn cuerpo(r: &Respuesta) -> Value {
    serde_json::from_slice(&r.cuerpo).unwrap()
}

fn leer(e: &Estado, tok: &str, ruta: &str) -> Respuesta {
    responder(e, &con(get(ruta), tok), T)
}

fn leer_en(e: &Estado, tok: &str, ruta: &str, t: i64) -> Respuesta {
    responder(e, &con(get(ruta), tok), t)
}

fn enviar(e: &Estado, tok: &str, ruta: &str, v: Value) -> Respuesta {
    responder(e, &con(post(ruta, &v.to_string()), tok), T)
}

fn enviar_en(e: &Estado, tok: &str, ruta: &str, v: Value, t: i64) -> Respuesta {
    responder(e, &con(post(ruta, &v.to_string()), tok), t)
}

fn cifra() -> Value {
    json!({"v": 1, "d": "0123456789abcdef", "iv": "AAAAAAAAAAAAAAAA", "ct": "QUJDRA==", "k": {"0123456789abcdef": "A".repeat(80)}})
}

fn mensaje(e: &Estado, tok: &str, extra: Value) -> Respuesta {
    let mut v = json!({"e": cifra()});
    for (k, x) in extra.as_object().unwrap() {
        v[k.as_str()] = x.clone();
    }
    enviar(e, tok, "/api/chat", v)
}

fn archivos_media(t: &tempfile::TempDir) -> Vec<String> {
    match std::fs::read_dir(t.path().join("media")) {
        Ok(d) => d.filter_map(|f| f.ok()).map(|f| f.file_name().to_string_lossy().to_string()).collect(),
        Err(_) => Vec::new(),
    }
}

// ---------- chat ----------

#[test]
fn el_chat_pide_perfil() {
    let (_t, e) = nuevo();
    assert_eq!(responder(&e, &get("/api/chat"), T).codigo, 401);
    assert_eq!(responder(&e, &post("/api/chat", "{}"), T).codigo, 401);
    assert_eq!(responder(&e, &get("/api/comunidad"), T).codigo, 401);
    assert_eq!(responder(&e, &get("/api/muro"), T).codigo, 401);
}

#[test]
fn dos_personas_hablan_y_el_servidor_solo_ve_texto_cifrado() {
    let (_t, e) = nuevo();
    perfil(&e, "ana", "Ana", ANA, json!({}));
    perfil(&e, "beto", "Beto", BETO, json!({"vistos": true}));
    let r = mensaje(&e, ANA, json!({"to": "beto"}));
    assert_eq!(r.codigo, 200);
    let c = cuerpo(&r)["c"].as_str().unwrap().to_string();
    assert_eq!(c.len(), 16);
    // la conversacion es la misma si Beto escribe a Ana
    let mut v = json!({"to": "ana"});
    v["e"] = cifra();
    assert_eq!(cuerpo(&enviar_en(&e, BETO, "/api/chat", v, T + 1000))["c"], c);

    let lista = cuerpo(&leer_en(&e, ANA, "/api/chat", T + 2000));
    assert_eq!(lista.as_array().unwrap().len(), 1);
    assert_eq!(lista[0]["name"], "Beto");
    assert_eq!(lista[0]["group"], false);
    assert_eq!(lista[0]["unread"], 1);
    assert_eq!(lista[0]["last"]["e"]["ct"], "QUJDRA==");

    let conv = cuerpo(&leer_en(&e, ANA, &format!("/api/chat?c={c}"), T + 2000));
    assert_eq!(conv["msgs"].as_array().unwrap().len(), 2);
    assert_eq!(conv["msgs"][1]["id"], 2);
    assert_eq!(conv["me"], "ana");
    assert_eq!(conv["puedo"], true);
    assert_eq!(conv["members"].as_object().unwrap().len(), 2);
    let lista = cuerpo(&leer_en(&e, ANA, "/api/chat", T + 3000));
    assert_eq!(lista[0]["unread"], 0); // abrirla la marca como vista
    leer_en(&e, BETO, &format!("/api/chat?c={c}"), T + 4000);
    // Beto ensena sus vistos: Ana ve hasta donde ha leido
    let conv = cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")));
    assert!(conv["read"].get("beto").is_some());
    assert!(conv["read"].get("ana").is_none());
}

#[test]
fn texto_sin_cifrar_o_mal_cifrado_se_rechaza() {
    let (_t, e) = nuevo();
    trio(&e);
    for v in [json!({"to": "beto", "x": "hola"}), json!({"to": "beto", "v": {"id": VID}}), json!({"to": "beto", "alg": {"a": 1}})] {
        let r = enviar(&e, ANA, "/api/chat", v);
        assert_eq!(r.codigo, 400);
        assert!(cuerpo(&r)["error"].as_str().unwrap().contains("cifrados de extremo a extremo"));
    }
    let mut mala = cifra();
    mala["iv"] = json!("corto");
    let r = enviar(&e, ANA, "/api/chat", json!({"to": "beto", "e": mala}));
    assert_eq!((r.codigo, cuerpo(&r)["error"].as_str().unwrap().to_string()), (400, "Ese mensaje cifrado no vale".to_string()));
    let r = enviar(&e, ANA, "/api/chat", json!({"to": "nadie", "e": cifra()}));
    assert_eq!(r.codigo, 400);
    assert!(cuerpo(&r)["error"].as_str().unwrap().contains("a\u{fa}n no ha entrado"));
    let r = enviar(&e, ANA, "/api/chat", json!({"to": "ana", "e": cifra()})); // a ti mismo, no
    assert_eq!(r.codigo, 400);
    // nada de eso dejo una conversacion
    assert_eq!(cuerpo(&leer(&e, ANA, "/api/chat")), json!([]));
}

#[test]
fn se_escribe_por_el_correo_de_google() {
    let (_t, e) = nuevo();
    perfil(&e, "ana", "Ana", ANA, json!({}));
    perfil(&e, "g-1", "Gema", BETO, json!({"email": "gema@example.com"}));
    let r = mensaje(&e, ANA, json!({"to": "Gema@Example.com"}));
    assert_eq!(r.codigo, 200);
    let lista = cuerpo(&leer(&e, BETO, "/api/chat"));
    assert_eq!(lista[0]["name"], "Ana");
}

#[test]
fn responder_reaccionar_y_borrar() {
    let (t, e) = nuevo();
    trio(&e);
    let c = cuerpo(&mensaje(&e, ANA, json!({"to": "beto"})))["c"].as_str().unwrap().to_string();
    let r = mensaje(&e, BETO, json!({"c": c, "q": 1}));
    assert_eq!(r.codigo, 200);
    mensaje(&e, BETO, json!({"c": c, "q": 99})); // responde a un mensaje que no existe: sin respuesta
    let conv = cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")));
    assert_eq!(conv["msgs"][1]["q"], 1);
    assert_eq!(conv["msgs"][2]["q"], Value::Null);

    // reaccion: una por persona, la misma otra vez la quita, y solo de las permitidas
    let corazon = "\u{2764}\u{FE0F}";
    enviar(&e, BETO, "/api/chat", json!({"c": c, "react": 1, "e": corazon}));
    let conv = cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")));
    assert_eq!(conv["msgs"][0]["r"], json!({"beto": corazon}));
    enviar(&e, BETO, "/api/chat", json!({"c": c, "react": 1, "e": "\u{1F44D}"})); // cambia la suya
    let conv = cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")));
    assert_eq!(conv["msgs"][0]["r"], json!({"beto": "\u{1F44D}"}));
    enviar(&e, BETO, "/api/chat", json!({"c": c, "react": 1, "e": "\u{1F44D}"}));
    enviar(&e, BETO, "/api/chat", json!({"c": c, "react": 1, "e": "x"})); // no es de la lista
    let conv = cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")));
    assert_eq!(conv["msgs"][0]["r"], json!({}));

    // borrar para todos: solo lo tuyo, con sus archivos
    let r = mensaje(&e, ANA, json!({"c": c, "img": FOTO_CIFRADA}));
    assert_eq!(r.codigo, 200);
    assert_eq!(archivos_media(&t).len(), 1);
    enviar(&e, BETO, "/api/chat", json!({"c": c, "del": 4})); // la foto es de Ana
    assert_eq!(archivos_media(&t).len(), 1);
    enviar(&e, ANA, "/api/chat", json!({"c": c, "del": 4}));
    assert_eq!(archivos_media(&t).len(), 0);
    let conv = cuerpo(&leer(&e, BETO, &format!("/api/chat?c={c}")));
    assert_eq!(conv["msgs"][3]["del"], true);
    assert_eq!(conv["msgs"][3]["e"], Value::Null);
    assert_eq!(conv["msgs"][3]["img"], Value::Null);
    assert_eq!(conv["msgs"][3]["x"], "");
}

#[test]
fn fotos_y_notas_de_voz_cifradas() {
    let (t, e) = nuevo();
    trio(&e);
    let c = cuerpo(&mensaje(&e, ANA, json!({"to": "beto"})))["c"].as_str().unwrap().to_string();
    let r = mensaje(&e, ANA, json!({"c": c, "aud": FOTO_CIFRADA, "dur": 9999}));
    assert_eq!(r.codigo, 200);
    let conv = cuerpo(&leer(&e, BETO, &format!("/api/chat?c={c}")));
    assert_eq!(conv["msgs"][1]["dur"], 600);
    let nombre = conv["msgs"][1]["aud"].as_str().unwrap().to_string();
    assert!(nombre.ends_with(".bin") && nombre.len() == 28);
    assert_eq!(std::fs::read(t.path().join("media").join(&nombre)).unwrap(), b"ABCD");
    // sin cifrar: no
    let r = enviar(&e, ANA, "/api/chat", json!({"c": c, "img": FOTO_CIFRADA}));
    assert_eq!(r.codigo, 400);
    // demasiado grande
    let grande = format!("data:application/octet-stream;base64,{}", STANDARD.encode(vec![7u8; (3 << 20) + 65]));
    let r = mensaje(&e, ANA, json!({"c": c, "img": grande}));
    assert!(r.codigo == 400 || r.codigo == 413, "{}", r.codigo); // o el archivo, o el cuerpo entero, pasan del tope
    // quien no es de la conversacion no guarda nada
    let antes = archivos_media(&t).len();
    let r = mensaje(&e, CARLOS, json!({"c": c, "img": FOTO_CIFRADA}));
    assert_eq!(r.codigo, 404);
    assert_eq!(archivos_media(&t).len(), antes);
    // si el mensaje no se guarda (mensaje mal cifrado tras la foto), la foto tampoco se queda
    let mut mala = cifra();
    mala["ct"] = json!("");
    let r = enviar(&e, ANA, "/api/chat", json!({"c": c, "img": FOTO_CIFRADA, "e": mala}));
    assert_eq!(r.codigo, 400);
    assert_eq!(archivos_media(&t).len(), antes);
}

#[test]
fn grupos() {
    let (_t, e) = nuevo();
    trio(&e);
    let r = mensaje(&e, ANA, json!({"group": "  Fiesta ", "members": ["beto", "beto", "nadie", "ana"]}));
    assert_eq!(r.codigo, 200);
    let c = cuerpo(&r)["c"].as_str().unwrap().to_string();
    let lista = cuerpo(&leer(&e, BETO, "/api/chat"));
    assert_eq!((lista[0]["name"].clone(), lista[0]["group"].clone(), lista[0]["picture"].clone()), (json!("Fiesta"), json!(true), json!("")));
    let conv = cuerpo(&leer(&e, BETO, &format!("/api/chat?c={c}")));
    assert_eq!(conv["name"], "Fiesta");
    assert_eq!(conv["members"].as_object().unwrap().len(), 2);
    assert_eq!(cuerpo(&leer(&e, CARLOS, "/api/chat")), json!([])); // Carlos no es del grupo
    assert_eq!(leer(&e, CARLOS, &format!("/api/chat?c={c}")).codigo, 404);
    assert_eq!(mensaje(&e, CARLOS, json!({"c": c})).codigo, 404);
    let r = mensaje(&e, ANA, json!({"group": "Solos", "members": []}));
    assert_eq!(r.codigo, 400);
    assert_eq!(cuerpo(&r)["error"], "Elige al menos a una persona para el grupo");
    let r = mensaje(&e, ANA, json!({"group": "   ", "members": ["carlos"]}));
    assert_eq!(cuerpo(&leer(&e, CARLOS, "/api/chat"))[0]["name"], "Grupo");
    assert_eq!(r.codigo, 200);
}

#[test]
fn quien_esta_y_quien_escribe() {
    let (_t, e) = nuevo();
    perfil(&e, "ana", "Ana", ANA, json!({}));
    perfil(&e, "beto", "Beto", BETO, json!({"presencia": true}));
    let c = cuerpo(&mensaje(&e, ANA, json!({"to": "beto"})))["c"].as_str().unwrap().to_string();
    // Beto da senales de vida y de que escribe
    leer(&e, BETO, "/api/chat");
    let r = enviar(&e, BETO, "/api/chat", json!({"c": c, "typing": true}));
    assert_eq!(cuerpo(&r), json!({"ok": true, "c": c}));
    let gente = cuerpo(&leer(&e, ANA, "/api/chat?gente=1"));
    assert_eq!(gente.as_array().unwrap().len(), 1);
    assert_eq!((gente[0]["name"].clone(), gente[0]["online"].clone()), (json!("Beto"), json!(true)));
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")))["typing"], json!(["Beto"]));
    // a los 10 segundos ya no escribe; a los 2 minutos ya no esta en linea
    assert_eq!(cuerpo(&leer_en(&e, ANA, &format!("/api/chat?c={c}"), T + 10_000))["typing"], json!([]));
    assert_eq!(cuerpo(&leer_en(&e, ANA, "/api/chat?gente=1", T + 120_000))[0]["online"], false);
    // Ana no ensena que escribe
    enviar(&e, ANA, "/api/chat", json!({"c": c, "typing": true}));
    assert_eq!(cuerpo(&leer(&e, BETO, &format!("/api/chat?c={c}")))["typing"], json!([]));
}

#[test]
fn mensajes_sin_presion_llegan_en_su_lote() {
    let (_t, e) = nuevo();
    perfil(&e, "ana", "Ana", ANA, json!({}));
    perfil(&e, "beto", "Beto", BETO, json!({"lotes": [9, 21]}));
    let c = cuerpo(&mensaje(&e, ANA, json!({"to": "beto"})))["c"].as_str().unwrap().to_string();
    let en_disco = e.datos.leer("chat.json", json!({})).unwrap();
    let entrega = en_disco[c.as_str()]["msgs"][0]["d"]["beto"].as_i64().unwrap();
    assert!(entrega > T && entrega <= T + 25 * 3_600_000, "{entrega}");
    // quien lo manda lo ve ya; quien lo recibe, cuando llega su hora
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/chat?c={c}")))["msgs"].as_array().unwrap().len(), 1);
    assert_eq!(cuerpo(&leer(&e, BETO, "/api/chat")), json!([]));
    assert_eq!(leer(&e, BETO, &format!("/api/chat?c={c}")).codigo, 200);
    assert_eq!(cuerpo(&leer(&e, BETO, &format!("/api/chat?c={c}")))["msgs"], json!([]));
    let pasado = T + 3 * 86_400_000;
    assert_eq!(cuerpo(&leer_en(&e, BETO, "/api/chat", pasado))[0]["unread"], 1);
    assert_eq!(cuerpo(&leer_en(&e, BETO, &format!("/api/chat?c={c}"), pasado))["msgs"].as_array().unwrap().len(), 1);
}

#[test]
fn escribir_tiene_tope_para_invitados() {
    let (_t, e) = nuevo();
    let mut ultimo = 0;
    for _ in 0..61 {
        let mut p = post("/api/muro", "{}");
        p.ip = "192.168.1.9".into();
        ultimo = responder(&e, &p, T).codigo;
    }
    assert_eq!(ultimo, 429);
    let mut p = post("/api/chat", "{}");
    p.ip = "192.168.1.9".into();
    let r = responder(&e, &p, T);
    assert_eq!((r.codigo, cuerpo(&r)["error"].clone()), (429, json!("Vas muy deprisa. Espera un minuto.")));
    let mut otro = post("/api/chat", "{}");
    otro.ip = "192.168.1.10".into();
    assert_eq!(responder(&e, &otro, T).codigo, 401); // otro invitado, otro cupo
    assert_eq!(responder(&e, &post("/api/chat", "{}"), T).codigo, 401); // el dueno, sin tope
}

// ---------- comunidades ----------

#[test]
fn comunidad_de_principio_a_fin() {
    let (_t, e) = nuevo();
    trio(&e);
    let r = enviar(&e, ANA, "/api/comunidad", json!({"crear": {"name": " Mi   club ", "desc": " de cine ", "members": ["beto", "beto", "nadie"]}}));
    assert_eq!(r.codigo, 200);
    let id = cuerpo(&r)["id"].as_str().unwrap().to_string();
    let l = cuerpo(&leer(&e, ANA, "/api/comunidad"));
    assert_eq!(l.as_array().unwrap().len(), 1);
    assert_eq!((l[0]["name"].clone(), l[0]["desc"].clone(), l[0]["n"].clone(), l[0]["admin"].clone()), (json!("Mi club"), json!("de cine"), json!(2), json!(true)));
    assert_eq!(l[0]["gente"], json!({})); // la lista no trae la gente; la comunidad sola, si
    assert_eq!(cuerpo(&leer(&e, BETO, "/api/comunidad"))[0]["admin"], false);
    assert_eq!(cuerpo(&leer(&e, CARLOS, "/api/comunidad")), json!([]));
    let sola = cuerpo(&leer(&e, ANA, &format!("/api/comunidad?id={id}")));
    assert_eq!(sola["gente"].as_object().unwrap().len(), 2);
    let r = leer(&e, CARLOS, &format!("/api/comunidad?id={id}"));
    assert_eq!((r.codigo, cuerpo(&r)["error"].clone()), (404, json!("No eres de esa comunidad")));

    // Avisos: solo escriben los administradores
    let avisos = l[0]["avisos"].as_str().unwrap().to_string();
    let r = mensaje(&e, BETO, json!({"c": avisos}));
    assert_eq!(r.codigo, 400);
    assert_eq!(cuerpo(&r)["error"], "En Avisos solo escriben los administradores de la comunidad");
    assert_eq!(mensaje(&e, ANA, json!({"c": avisos})).codigo, 200);
    assert_eq!(cuerpo(&leer(&e, BETO, &format!("/api/chat?c={avisos}")))["puedo"], false);
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/chat?c={avisos}")))["puedo"], true);

    // solo los administradores anaden; quien entra despues no ve lo de antes
    let r = enviar(&e, BETO, "/api/comunidad", json!({"a\u{f1}adir": {"id": id, "members": ["carlos"]}}));
    assert_eq!(r.codigo, 400);
    assert_eq!(cuerpo(&r)["error"], "Solo los administradores a\u{f1}aden personas");
    let r = enviar_en(&e, ANA, "/api/comunidad", json!({"a\u{f1}adir": {"id": id, "members": ["carlos", "beto"]}}), T + 1000);
    assert_eq!(r.codigo, 200);
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/comunidad?id={id}")))["n"], 3);
    assert_eq!(cuerpo(&leer_en(&e, CARLOS, &format!("/api/chat?c={avisos}"), T + 2000))["msgs"], json!([]));
    assert_eq!(cuerpo(&leer_en(&e, BETO, &format!("/api/chat?c={avisos}"), T + 2000))["msgs"].as_array().unwrap().len(), 1);

    // grupos de la comunidad: los crea un administrador y se entra con «unirse»
    let r = enviar(&e, BETO, "/api/comunidad", json!({"grupo": {"id": id, "name": "Cine"}}));
    assert_eq!(cuerpo(&r)["error"], "Solo los administradores crean grupos en la comunidad");
    let r = enviar(&e, ANA, "/api/comunidad", json!({"grupo": {"id": id, "name": "  "}}));
    assert_eq!(cuerpo(&r)["error"], "Ponle un nombre al grupo");
    let l = cuerpo(&enviar(&e, ANA, "/api/comunidad", json!({"grupo": {"id": id, "name": "Cine"}})));
    let g = l[0]["grupos"][0]["c"].as_str().unwrap().to_string();
    assert_eq!((l[0]["grupos"][0]["name"].clone(), l[0]["grupos"][0]["n"].clone(), l[0]["grupos"][0]["dentro"].clone()), (json!("Cine"), json!(1), json!(true)));
    let l = cuerpo(&enviar(&e, BETO, "/api/comunidad", json!({"unirse": {"id": id, "c": g}})));
    assert_eq!((l[0]["grupos"][0]["n"].clone(), l[0]["grupos"][0]["dentro"].clone()), (json!(2), json!(true)));
    assert_eq!(enviar(&e, BETO, "/api/comunidad", json!({"unirse": {"id": id, "c": "no-es-un-grupo"}})).codigo, 404);
    assert_eq!(enviar(&e, CARLOS, "/api/comunidad", json!({"unirse": {"id": "otra", "c": g}})).codigo, 404);
    assert_eq!(enviar(&e, CARLOS, "/api/comunidad", json!({"hola": 1})).codigo, 404);

    // salir: la comunidad nunca se queda sin administrador y, sin nadie, desaparece
    let l = cuerpo(&enviar(&e, ANA, "/api/comunidad", json!({"salir": id})));
    assert_eq!(l, json!([]));
    let en_disco = e.datos.leer("comunidades.json", json!({})).unwrap();
    assert_eq!(en_disco[id.as_str()]["admins"], json!(["beto"]));
    assert_eq!(en_disco[id.as_str()]["m"], json!(["beto", "carlos"]));
    let chats = e.datos.leer("chat.json", json!({})).unwrap();
    assert_eq!(chats[avisos.as_str()]["m"], json!(["beto", "carlos"]));
    enviar(&e, BETO, "/api/comunidad", json!({"salir": id}));
    enviar(&e, CARLOS, "/api/comunidad", json!({"salir": id}));
    assert_eq!(e.datos.leer("comunidades.json", json!({})).unwrap(), json!({}));
}

#[test]
fn comunidad_sin_nombre_no_se_crea() {
    let (_t, e) = nuevo();
    trio(&e);
    let r = enviar(&e, ANA, "/api/comunidad", json!({"crear": {"name": "   "}}));
    assert_eq!((r.codigo, cuerpo(&r)["error"].clone()), (400, json!("Ponle un nombre a la comunidad")));
    assert_eq!(cuerpo(&leer(&e, ANA, "/api/comunidad")), json!([]));
}

// ---------- muro ----------

#[test]
fn muro_publicar_responder_gustar_y_borrar() {
    let (_t, e) = nuevo();
    trio(&e);
    let r = enviar(&e, ANA, "/api/muro", json!({"x": "  hola \t  mundo\n\n\n\nfin "}));
    assert_eq!(r.codigo, 200);
    let m = cuerpo(&r);
    assert_eq!(m["posts"][0]["x"], "hola mundo\n\nfin");
    assert_eq!(m["posts"][0]["id"], T);
    assert_eq!(m["me"], "ana");
    assert_eq!(m["people"]["ana"]["name"], "Ana");
    let m = cuerpo(&enviar(&e, BETO, "/api/muro", json!({"x": "bien dicho", "re": T})));
    assert_eq!(m["posts"][1]["re"], T);
    assert_eq!(m["posts"][1]["id"], T + 1); // el id es la hora y nunca se repite
    assert_eq!(m["people"].as_object().unwrap().len(), 2);
    // una respuesta a algo que no existe queda suelta
    let m = cuerpo(&enviar(&e, BETO, "/api/muro", json!({"x": "huerfana", "re": 5})));
    assert_eq!(m["posts"][2]["re"], Value::Null);

    // me gusta y republicar: uno por persona; otra vez lo quita
    let m = cuerpo(&enviar(&e, BETO, "/api/muro", json!({"like": T})));
    assert_eq!(m["posts"][0]["likes"], json!({"beto": T}));
    let m = cuerpo(&enviar(&e, CARLOS, "/api/muro", json!({"rt": T})));
    assert_eq!(m["posts"][0]["rts"], json!({"carlos": T}));
    assert!(m["people"].get("carlos").is_some()); // quien republica sale en la gente
    let m = cuerpo(&enviar(&e, BETO, "/api/muro", json!({"like": T})));
    assert_eq!(m["posts"][0]["likes"], json!({}));

    // borrar: solo lo tuyo, y con sus respuestas
    let m = cuerpo(&enviar(&e, BETO, "/api/muro", json!({"del": T})));
    assert_eq!(m["posts"].as_array().unwrap().len(), 3);
    let m = cuerpo(&enviar(&e, ANA, "/api/muro", json!({"del": T})));
    let ids: Vec<i64> = m["posts"].as_array().unwrap().iter().map(|p| p["id"].as_i64().unwrap()).collect();
    assert_eq!(ids.len(), 1);
    assert_eq!(m["posts"][0]["x"], "huerfana");
}

#[test]
fn muro_con_video_y_con_foto() {
    let (t, e) = nuevo();
    trio(&e);
    let r = enviar(&e, ANA, "/api/muro", json!({"x": "", "v": {"id": "corto"}}));
    assert_eq!((r.codigo, cuerpo(&r)["error"].clone()), (400, json!("Escribe algo o adjunta un v\u{ed}deo o una foto")));
    let r = enviar(&e, ANA, "/api/muro", json!({"v": {"id": VID, "title": "Un video", "channel": "Canal", "otro": 1}}));
    assert_eq!(cuerpo(&r)["posts"][0]["v"], json!({"id": VID, "title": "Un video", "channel": "Canal"}));
    // foto: se comprueba lo que es de verdad
    let falsa = format!("data:image/png;base64,{}", STANDARD.encode(b"no soy una foto"));
    assert_eq!(enviar(&e, ANA, "/api/muro", json!({"img": falsa})).codigo, 400);
    assert_eq!(archivos_media(&t).len(), 0);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&[0u8; 32]);
    let r = enviar(&e, ANA, "/api/muro", json!({"img": format!("data:image/png;base64,{}", STANDARD.encode(&png))}));
    assert_eq!(r.codigo, 200);
    let nombre = cuerpo(&r)["posts"][1]["img"].as_str().unwrap().to_string();
    assert!(nombre.ends_with(".png"));
    assert!(t.path().join("media").join(nombre).is_file());
}

// ---------- canales federados ----------

fn con_canales(e: &Estado) {
    e.datos
        .guardar(
            "canales_brota.json",
            &json!({
                "c1": {"name": "Uno", "desc": "el primero", "publico": true, "dueno": "ana", "videos": [
                    {"id": "a", "archivo": "a.webm", "title": "A", "t": 1, "estado": "listo", "privado": "x"},
                    {"id": "b", "archivo": "b.webm", "title": "B", "poster": "b.jpg", "t": 5, "estado": "listo", "vistas": 3},
                    {"id": "c", "title": "C", "t": 9, "estado": "convirtiendo"},
                    {"id": "d", "title": "D", "t": 2}]},
                "c2": {"name": "Dos", "publico": false, "videos": [{"id": "z", "t": 1}]},
            }),
        )
        .unwrap();
}

#[test]
fn federado_ensena_solo_lo_publico_y_sin_perfil() {
    let (_t, e) = nuevo();
    con_canales(&e);
    let r = responder(&e, &get("/api/federado"), T);
    assert_eq!(r.codigo, 200);
    let v = cuerpo(&r);
    assert_eq!(v["canales"].as_array().unwrap().len(), 1);
    let c = &v["canales"][0];
    assert_eq!((c["id"].clone(), c["name"].clone(), c["desc"].clone()), (json!("c1"), json!("Uno"), json!("el primero")));
    assert!(c.get("dueno").is_none());
    let ids: Vec<&str> = c["videos"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["b", "d", "a"]); // mas nuevos primero; el que se esta convirtiendo no sale
    assert!(c["videos"][2].get("privado").is_none());
    assert_eq!(c["videos"][2]["poster"], Value::Null);
    assert_eq!(c["videos"][0]["vistas"], 3);
    // tambien se ve desde fuera, sin cookie
    let mut fuera = get("/api/federado");
    fuera.ip = "192.168.1.9".into();
    assert_eq!(responder(&e, &fuera, T).codigo, 200);
    // sin canales
    let (_t2, vacio) = nuevo();
    assert_eq!(cuerpo(&responder(&vacio, &get("/api/federado"), T)), json!({"canales": []}));
}

#[test]
fn fed_lee_otro_brota_y_se_acuerda() {
    let (_t, mut e) = nuevo();
    let vistas = Arc::new(Mutex::new(Vec::new()));
    let v2 = vistas.clone();
    e.obtener = Box::new(move |url, ua, tope, seg| {
        v2.lock().unwrap().push((url.to_string(), ua.to_string(), tope, seg));
        Ok(br#"{"canales": [{"id": "x", "name": "Ajeno", "desc": "", "videos": []}]}"#.to_vec())
    });
    let r = responder(&e, &get("/api/fed?u=http%3A%2F%2F192.168.1.5%3A8092%2F"), T);
    assert_eq!(r.codigo, 200);
    assert_eq!(cuerpo(&r)["canales"][0]["name"], "Ajeno");
    assert_eq!(vistas.lock().unwrap()[0], ("http://192.168.1.5:8092/api/federado".to_string(), "Brota".to_string(), 1 << 20, 6));
    responder(&e, &get("/api/fed?u=http%3A%2F%2F192.168.1.5%3A8092%2F"), T + 1000);
    assert_eq!(vistas.lock().unwrap().len(), 1); // diez minutos de memoria
    responder(&e, &get("/api/fed?u=http%3A%2F%2F192.168.1.5%3A8092%2F"), T + 700_000);
    assert_eq!(vistas.lock().unwrap().len(), 2);
    // direcciones que no son de un Brota, y quien no puede pedirlo
    assert_eq!(responder(&e, &get("/api/fed?u=http%3A%2F%2Fx.org%2Fruta"), T).codigo, 400);
    assert_eq!(responder(&e, &get("/api/fed"), T).codigo, 400);
    assert_eq!(responder(&e, &get("/api/fed?u=file%3A%2F%2F%2Fetc"), T).codigo, 400);
    let mut fuera = get("/api/fed?u=http%3A%2F%2Fx.org");
    fuera.ip = "192.168.1.9".into();
    assert_eq!(responder(&e, &fuera, T).codigo, 403);
    let mut otra_web = get("/api/fed?u=http%3A%2F%2Fx.org");
    otra_web.cabeceras.push(("Sec-Fetch-Site".into(), "cross-site".into()));
    assert_eq!(responder(&e, &otra_web, T).codigo, 403);
    assert_eq!(vistas.lock().unwrap().len(), 2); // y no llamaron a nadie
}

#[test]
fn fed_sin_conexion_o_con_basura_da_error_y_no_se_guarda() {
    let (_t, mut e) = nuevo();
    let r = responder(&e, &get("/api/fed?u=http%3A%2F%2Fx.org"), T);
    assert_eq!(r.codigo, 500);
    assert!(cuerpo(&r)["error"].is_string());
    e.obtener = Box::new(|_, _, _, _| Ok(b"esto no es json".to_vec()));
    assert_eq!(responder(&e, &get("/api/fed?u=http%3A%2F%2Fx.org"), T).codigo, 500);
    e.obtener = Box::new(|_, _, _, _| Ok(br#"{"canales": []}"#.to_vec()));
    assert_eq!(responder(&e, &get("/api/fed?u=http%3A%2F%2Fx.org"), T).codigo, 200); // los fallos no se quedaron en la memoria
}
