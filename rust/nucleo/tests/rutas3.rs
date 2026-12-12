//! Rutas del bloque 3 (media, canal propio, subir y ver videos, admin, analisis de un canal) por la puerta de entrada de verdad.
//! Sin red y sin FFmpeg: yt-dlp, GitHub, FFmpeg y el segundo plano se sustituyen en `Estado` por funciones de prueba.
use nucleo::canales::{self, Tarea};
use nucleo::cuentas::sha256_hex;
use nucleo::datos::Datos;
use nucleo::servidor::{responder, Estado, Peticion, Respuesta};
use serde_json::{json, Value};
use std::io::Cursor;
use std::sync::{Arc, Mutex};

const T: i64 = 1_800_000_000_000;
const ANA: &str = "tok-ana-0123456789abcdefghij";
const BETO: &str = "tok-beto-0123456789abcdefghi";
const MP4: &[u8] = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom0123456789abcdefghijklmnopqrstuvwxyz";
const AVI: &[u8] = b"RIFF\x10\x00\x00\x00AVI LIST0123456789";
const CANAL: &str = "UCabcdefghijklmnopqrstuv";

fn nuevo() -> (tempfile::TempDir, Estado) {
    let t = tempfile::tempdir().unwrap();
    let d = Datos::en(t.path()).unwrap();
    d.guardar("config.json", &json!({"admins": ["ana@correo.test"]})).unwrap();
    let mut e = Estado::nuevo(d, "3.8.1");
    e.obtener = Box::new(|_, _, _, _| Err(None));
    e.ytdlp = Box::new(|_| String::new());
    e.ffmpeg = false;
    (t, e)
}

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

fn duo(e: &Estado) {
    perfil(e, "ana", "Ana", ANA, json!({"email": "ana@correo.test"}));
    perfil(e, "beto", "Beto", BETO, json!({}));
}

fn pet(metodo: &str, ruta: &str, cuerpo: &[u8]) -> Peticion {
    let c = vec![("Host".into(), "127.0.0.1:8092".into()), ("Content-Type".into(), "application/json".into())];
    Peticion { metodo: metodo.into(), ruta: ruta.into(), cabeceras: c, cuerpo: cuerpo.to_vec(), ip: "127.0.0.1".into(), puerto: 8092 }
}

fn con(mut p: Peticion, tok: &str) -> Peticion {
    p.cabeceras.push(("Cookie".into(), format!("brota={tok}")));
    p
}

fn cuerpo(r: &Respuesta) -> Value {
    serde_json::from_slice(&r.cuerpo).unwrap()
}

fn leer(e: &Estado, tok: &str, ruta: &str) -> Respuesta {
    responder(e, &con(pet("GET", ruta, b""), tok), T)
}

fn enviar(e: &Estado, tok: &str, ruta: &str, v: Value) -> Respuesta {
    responder(e, &con(pet("POST", ruta, v.to_string().as_bytes()), tok), T)
}

fn subir(e: &Estado, tok: &str, ruta: &str, datos: &[u8]) -> Respuesta {
    let p = con(pet("PUT", ruta, b""), tok);
    canales::subir(e, &p, &mut Cursor::new(datos.to_vec()), Some(datos.len() as u64), T)
}

fn con_rango(e: &Estado, tok: &str, ruta: &str, rango: &str) -> Respuesta {
    let mut p = con(pet("GET", ruta, b""), tok);
    p.cabeceras.push(("Range".into(), rango.into()));
    responder(e, &p, T)
}

fn trozo(r: &Respuesta) -> Vec<u8> {
    use std::io::{Read, Seek, SeekFrom};
    let (ruta, desde, largo) = r.archivo.clone().unwrap();
    let mut f = std::fs::File::open(ruta).unwrap();
    f.seek(SeekFrom::Start(desde)).unwrap();
    let mut v = Vec::new();
    f.take(largo).read_to_end(&mut v).unwrap();
    v
}

fn ffmpeg_falso(e: &mut Estado) {
    e.ffmpeg = true;
    e.ejecutar_ffmpeg = Box::new(|args, _| {
        std::fs::write(args.last().unwrap(), b"salida de mentira").unwrap();
        true
    });
}

// ---------- media ----------

#[test]
fn media_solo_con_perfil_o_si_es_de_un_canal_publico() {
    let (t, e) = nuevo();
    duo(&e);
    std::fs::create_dir_all(t.path().join("media")).unwrap();
    let n = "0123456789abcdef01234567.jpg";
    std::fs::write(t.path().join("media").join(n), b"JPG!").unwrap();
    std::fs::write(t.path().join("media").join("0123456789abcdef01234568.m4a"), b"AUD").unwrap();
    let ruta = format!("/api/media?id={n}");
    assert_eq!(responder(&e, &pet("GET", &ruta, b""), T).codigo, 404);
    let r = leer(&e, ANA, &ruta);
    assert_eq!((r.codigo, r.tipo, r.cuerpo.as_slice()), (200, "image/jpeg", &b"JPG!"[..]));
    assert_eq!(leer(&e, ANA, "/api/media?id=0123456789abcdef01234568.m4a").tipo, "audio/mp4");
    assert_eq!(leer(&e, ANA, "/api/media?id=0123456789abcdef01234569.jpg").codigo, 404);
    assert_eq!(leer(&e, ANA, "/api/media?id=../config.json").codigo, 404);
    assert_eq!(leer(&e, ANA, "/api/media").codigo, 404);
    // la miniatura de un video de un canal publico se ve sin perfil
    e.datos.guardar("canales_brota.json", &json!({"ana": {"name": "A", "publico": true, "videos": [{"id": "x", "archivo": "v.mp4", "poster": n}]}})).unwrap();
    assert_eq!(responder(&e, &pet("GET", &ruta, b""), T).codigo, 200);
    // si el video no esta listo, no
    e.datos.guardar("canales_brota.json", &json!({"ana": {"name": "A", "publico": true, "videos": [{"id": "x", "archivo": "v.mp4", "poster": n, "estado": "convirtiendo"}]}})).unwrap();
    assert_eq!(responder(&e, &pet("GET", &ruta, b""), T).codigo, 404);
    // y si el canal es privado, tampoco
    e.datos.guardar("canales_brota.json", &json!({"ana": {"name": "A", "publico": false, "videos": [{"id": "x", "archivo": "v.mp4", "poster": n}]}})).unwrap();
    assert_eq!(responder(&e, &pet("GET", &ruta, b""), T).codigo, 404);
}

// ---------- admin ----------

#[test]
fn el_panel_de_admin_es_solo_para_admins_y_deja_rastro() {
    let (_t, e) = nuevo();
    duo(&e);
    assert_eq!(responder(&e, &pet("GET", "/api/admin", b""), T).codigo, 403);
    assert_eq!(leer(&e, BETO, "/api/admin").codigo, 403);
    e.datos.guardar("espera.json", &json!([{"email": "x@y.z"}])).unwrap();
    leer(&e, BETO, "/api/subida"); // Beto queda «en linea»
    let r = leer(&e, ANA, "/api/admin");
    assert_eq!(r.codigo, 200);
    let v = cuerpo(&r);
    assert_eq!(v["users"].as_array().unwrap().len(), 2);
    assert_eq!(v["espera"], json!([{"email": "x@y.z"}]));
    assert_eq!(v["en_linea"], json!(2));
    let r = responder(&e, &con(pet("GET", "/api/admin", b""), ANA), T + 400_000);
    assert_eq!(cuerpo(&r)["en_linea"], json!(1));
    let auditoria: String = std::fs::read_dir(e.datos.ruta("auditoria")).unwrap().filter_map(|f| f.ok()).map(|f| std::fs::read_to_string(f.path()).unwrap_or_default()).collect();
    assert!(auditoria.contains("ver_panel"), "{auditoria}");
}

// ---------- subir y ver videos ----------

#[test]
fn subir_un_mp4_lo_deja_listo_y_se_ve_por_trozos() {
    let (_t, e) = nuevo();
    duo(&e);
    let r = subir(&e, ANA, "/api/subir", MP4);
    assert_eq!(r.codigo, 200, "{}", String::from_utf8_lossy(&r.cuerpo));
    let v = cuerpo(&r);
    assert_eq!(v["estado"], json!("listo"));
    let arch = v["archivo"].as_str().unwrap().to_string();
    assert!(arch.ends_with(".mp4") && arch.len() == 28);
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/subida?id={arch}")))["estado"], json!("listo"));
    assert_eq!(cuerpo(&leer(&e, BETO, &format!("/api/subida?id={arch}"))), json!({"estado": "listo", "sub": "ana"}));
    assert_eq!(cuerpo(&responder(&e, &pet("GET", &format!("/api/subida?id={arch}"), b""), T)), json!({}));
    let ruta = format!("/api/bvideo?id={arch}");
    let r = leer(&e, ANA, &ruta);
    assert_eq!((r.codigo, r.tipo), (200, "video/mp4"));
    assert_eq!(trozo(&r), MP4);
    let r = con_rango(&e, ANA, &ruta, "bytes=4-7");
    assert_eq!(r.codigo, 206);
    assert_eq!(trozo(&r), b"ftyp");
    assert!(r.extra.contains(&("Content-Range", format!("bytes 4-7/{}", MP4.len()))));
    let r = con_rango(&e, ANA, &ruta, "bytes=-4");
    assert_eq!(trozo(&r), &MP4[MP4.len() - 4..]);
    let r = con_rango(&e, ANA, &ruta, "bytes=10-");
    assert_eq!(trozo(&r), &MP4[10..]);
    assert_eq!(con_rango(&e, ANA, &ruta, "bytes=5000-").codigo, 416);
    assert_eq!(con_rango(&e, ANA, &ruta, "bytes=0-9999").codigo, 206);
    // sin perfil o con un nombre raro, nada
    assert_eq!(responder(&e, &pet("GET", &ruta, b""), T).codigo, 404);
    assert_eq!(leer(&e, ANA, "/api/bvideo?id=../config.json").codigo, 404);
    assert_eq!(leer(&e, ANA, "/api/bvideo?id=0123456789abcdef01234567.mp4").codigo, 404);
}

#[test]
fn subir_comprueba_quien_cuanto_y_que() {
    let (t, e) = nuevo();
    duo(&e);
    let p = pet("PUT", "/api/subir", b"");
    assert_eq!(canales::subir(&e, &p, &mut Cursor::new(MP4.to_vec()), Some(MP4.len() as u64), T).codigo, 401);
    let mut p = con(pet("PUT", "/api/subir", b""), ANA);
    p.cabeceras.push(("Sec-Fetch-Site".into(), "cross-site".into()));
    assert_eq!(canales::subir(&e, &p, &mut Cursor::new(MP4.to_vec()), Some(MP4.len() as u64), T).codigo, 403);
    let ok = con(pet("PUT", "/api/subir", b""), ANA);
    assert_eq!(canales::subir(&e, &ok, &mut Cursor::new(Vec::new()), Some(0), T).codigo, 413);
    assert_eq!(canales::subir(&e, &ok, &mut Cursor::new(Vec::new()), None, T).codigo, 413);
    assert_eq!(canales::subir(&e, &ok, &mut Cursor::new(Vec::new()), Some((4u64 << 30) + 1), T).codigo, 413);
    // lo que no es un video
    let r = subir(&e, ANA, "/api/subir", b"Esto es un texto, no un video de verdad.");
    assert_eq!(r.codigo, 400);
    assert!(cuerpo(&r)["error"].as_str().unwrap().starts_with("Ese archivo no es un vídeo"));
    // la subida se corta
    let r = canales::subir(&e, &ok, &mut Cursor::new(MP4.to_vec()), Some(MP4.len() as u64 + 100), T);
    assert_eq!(r.codigo, 400);
    assert_eq!(cuerpo(&r)["error"], json!("La subida se ha cortado"));
    // avi sin ffmpeg
    let r = subir(&e, ANA, "/api/subir", AVI);
    assert_eq!(r.codigo, 400);
    assert!(cuerpo(&r)["error"].as_str().unwrap().contains("FFmpeg"));
    // no queda ningun archivo a medias
    let quedan: Vec<_> = std::fs::read_dir(t.path().join("videos")).unwrap().filter_map(|f| f.ok()).collect();
    assert!(quedan.is_empty(), "{quedan:?}");
}

#[test]
fn un_avi_se_convierte_en_segundo_plano() {
    let (t, mut e) = nuevo();
    ffmpeg_falso(&mut e);
    let tareas: Arc<Mutex<Vec<(std::path::PathBuf, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let guardadas = tareas.clone();
    let e = e.con_segundo_plano(move |t| {
        if let Tarea::Convertir { orig, vid } = t {
            guardadas.lock().unwrap().push((orig, vid));
        }
    });
    duo(&e);
    let r = subir(&e, ANA, "/api/subir", AVI);
    assert_eq!(r.codigo, 200, "{}", String::from_utf8_lossy(&r.cuerpo));
    let v = cuerpo(&r);
    assert_eq!(v["estado"], json!("convirtiendo"));
    let arch = v["archivo"].as_str().unwrap().to_string();
    assert!(arch.ends_with(".mp4"));
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/subida?id={arch}")))["estado"], json!("convirtiendo"));
    let (orig, vid) = tareas.lock().unwrap().pop().unwrap();
    assert!(orig.is_file());
    assert_eq!(format!("{vid}.mp4"), arch);
    // el video entra en el canal mientras se convierte
    enviar(&e, ANA, "/api/canalb", json!({"crear": {"name": "Mi canal"}}));
    let r = enviar(&e, ANA, "/api/canalb", json!({"video": {"archivo": arch, "title": "Mi avi"}}));
    assert_eq!(r.codigo, 200, "{}", String::from_utf8_lossy(&r.cuerpo));
    assert_eq!(cuerpo(&r)[0]["videos"][0]["estado"], json!("convirtiendo"));
    canales::ejecutar(&e, Tarea::Convertir { orig: orig.clone(), vid: vid.clone() });
    assert!(!orig.exists());
    assert!(t.path().join("videos").join(&arch).is_file());
    assert_eq!(cuerpo(&leer(&e, ANA, &format!("/api/subida?id={arch}")))["estado"], json!("listo"));
    let db = e.datos.leer("canales_brota.json", json!({})).unwrap();
    assert_eq!(db["ana"]["videos"][0]["estado"], json!("listo"));
    // con ffmpeg, la miniatura se saca sola
    let poster = db["ana"]["videos"][0]["poster"].as_str().unwrap();
    assert!(poster.ends_with(".jpg") && t.path().join("media").join(poster).is_file());
}

#[test]
fn sin_segundo_plano_la_conversion_se_rechaza_y_no_deja_restos() {
    let (t, mut e) = nuevo();
    ffmpeg_falso(&mut e);
    duo(&e);
    let r = subir(&e, ANA, "/api/subir", AVI);
    assert_eq!(r.codigo, 400, "{}", String::from_utf8_lossy(&r.cuerpo));
    let quedan: Vec<_> = std::fs::read_dir(t.path().join("videos")).unwrap().filter_map(|f| f.ok()).collect();
    assert!(quedan.is_empty(), "{quedan:?}");
}

#[test]
fn si_ffmpeg_falla_el_video_queda_en_error() {
    let (t, mut e) = nuevo();
    e.ffmpeg = true;
    e.ejecutar_ffmpeg = Box::new(|_, _| false);
    duo(&e);
    let orig = t.path().join("videos").join("0123456789abcdef01234567.orig");
    std::fs::create_dir_all(orig.parent().unwrap()).unwrap();
    std::fs::write(&orig, AVI).unwrap();
    e.datos.guardar("canales_brota.json", &json!({"ana": {"name": "A", "videos": [{"id": "0123456789abcdef01234567", "archivo": "0123456789abcdef01234567.mp4", "poster": "", "estado": "convirtiendo"}], "subs": {}}})).unwrap();
    canales::convertir(&e, &orig, "0123456789abcdef01234567");
    assert!(!orig.exists());
    let db = e.datos.leer("canales_brota.json", json!({})).unwrap();
    assert_eq!(db["ana"]["videos"][0]["estado"], json!("error"));
}

// ---------- canalb ----------

#[test]
fn tu_canal_se_crea_se_llena_y_se_vacia() {
    let (t, e) = nuevo();
    duo(&e);
    assert_eq!(responder(&e, &pet("GET", "/api/canalb", b""), T).codigo, 401);
    assert_eq!(responder(&e, &pet("POST", "/api/canalb", b"{}"), T).codigo, 401);
    assert_eq!(cuerpo(&leer(&e, ANA, "/api/canalb")), json!([]));
    assert_eq!(cuerpo(&leer(&e, ANA, "/api/canalb?id=ana")), json!({"id": "ana", "nuevo": true, "mio": true, "ffmpeg": false}));
    let r = enviar(&e, ANA, "/api/canalb", json!({"crear": {"name": "   "}}));
    assert_eq!((r.codigo, cuerpo(&r)["error"].clone()), (400, json!("Ponle un nombre a tu canal")));
    assert_eq!(enviar(&e, ANA, "/api/canalb", json!({"video": {"archivo": "a.mp4", "title": "x"}})).codigo, 400);
    let r = enviar(&e, ANA, "/api/canalb", json!({"crear": {"name": "  Mi   canal  ", "desc": " hola ", "publico": true}}));
    assert_eq!(r.codigo, 200, "{}", String::from_utf8_lossy(&r.cuerpo));
    let v = cuerpo(&r);
    assert_eq!(v[0]["name"], json!("Mi canal"));
    assert_eq!(v[0]["desc"], json!("hola"));
    assert_eq!((v[0]["publico"].clone(), v[0]["mio"].clone(), v[0]["subs"].clone()), (json!(true), json!(true), json!(0)));
    // subir un video y ponerlo
    let arch = cuerpo(&subir(&e, ANA, "/api/subir", MP4))["archivo"].as_str().unwrap().to_string();
    let beto = cuerpo(&subir(&e, BETO, "/api/subir", MP4))["archivo"].as_str().unwrap().to_string();
    let r = enviar(&e, ANA, "/api/canalb", json!({"video": {"archivo": beto, "title": "Ajeno"}}));
    assert_eq!(cuerpo(&r)["error"], json!("Ese vídeo no lo has subido tú"));
    let r = enviar(&e, ANA, "/api/canalb", json!({"video": {"archivo": arch, "title": " "}}));
    assert_eq!(cuerpo(&r)["error"], json!("Ponle un título al vídeo"));
    let r = enviar(&e, ANA, "/api/canalb", json!({"video": {"archivo": arch, "title": "Mi video", "desc": "d", "dur": 99999999}}));
    assert_eq!(r.codigo, 200, "{}", String::from_utf8_lossy(&r.cuerpo));
    let v = cuerpo(&r);
    let vid = &v[0]["videos"][0];
    assert_eq!((vid["title"].clone(), vid["dur"].clone(), vid["vistas"].clone(), vid["estado"].clone()), (json!("Mi video"), json!(86400), json!(0), json!("listo")));
    let id = vid["id"].clone();
    // un video que el navegador no manda como objeto, o una foto mala
    let r = enviar(&e, ANA, "/api/canalb", json!({"video": {"archivo": arch, "title": "Con foto", "poster": "data:image/jpeg;base64,AAAA"}}));
    assert_eq!(r.codigo, 400);
    // Beto se suscribe, ve el canal y suma una visita
    let r = enviar(&e, BETO, "/api/canalb", json!({"suscribir": "ana"}));
    assert_eq!((cuerpo(&r)[0]["subs"].clone(), cuerpo(&r)[0]["suscrito"].clone()), (json!(1), json!(true)));
    let r = enviar(&e, BETO, "/api/canalb", json!({"suscribir": "beto"}));
    assert_eq!(cuerpo(&r)["error"], json!("Ese canal no existe"));
    let r = enviar(&e, BETO, "/api/canalb", json!({"visto": ["ana", id.clone()]}));
    assert_eq!(cuerpo(&r)[0]["videos"][0]["vistas"], json!(1));
    let r = leer(&e, BETO, "/api/canalb?id=ana");
    assert_eq!((cuerpo(&r)["mio"].clone(), cuerpo(&r)["videos"][0]["vistas"].clone()), (json!(false), json!(1)));
    let r = enviar(&e, BETO, "/api/canalb", json!({"suscribir": "ana"}));
    assert_eq!(cuerpo(&r)[0]["subs"], json!(0));
    assert_eq!(enviar(&e, BETO, "/api/canalb", json!({"nada": 1})).codigo, 400);
    // borrar: se va el video y su archivo, y solo si es tuyo
    enviar(&e, BETO, "/api/canalb", json!({"borrar": id.clone()}));
    assert!(t.path().join("videos").join(&arch).is_file());
    let r = enviar(&e, ANA, "/api/canalb", json!({"borrar": id}));
    assert_eq!(cuerpo(&r)[0]["videos"], json!([]));
    assert!(!t.path().join("videos").join(&arch).exists());
}

#[test]
fn la_lista_de_canales_va_de_lo_ultimo_a_lo_primero() {
    let (_t, e) = nuevo();
    duo(&e);
    e.datos.guardar("canales_brota.json", &json!({
        "ana": {"name": "A", "t": 10, "videos": [], "subs": {}},
        "beto": {"name": "B", "t": 5, "videos": [{"id": "v", "t": 50}], "subs": {}}
    })).unwrap();
    let v = cuerpo(&leer(&e, ANA, "/api/canalb"));
    assert_eq!((v[0]["id"].clone(), v[1]["id"].clone()), (json!("beto"), json!("ana")));
}

// ---------- analizar canal ----------

fn yt_falso(e: &mut Estado) {
    e.ytdlp = Box::new(|args| {
        if args.iter().any(|a| a == "--flat-playlist") {
            json!({"title": "Canal de prueba", "entries": [{"id": "aaaaaaaaaaa", "title": "A"}, {"id": "bbbbbbbbbbb", "title": "B"}, {"id": "ccccccccccc", "title": "C"}]}).to_string()
        } else if args.iter().any(|a| a.ends_with("watch?v=ccccccccccc")) {
            String::new()
        } else {
            json!({"title": "Un video", "upload_date": "20260101", "duration": 60, "description": "el codigo en https://github.com/foo/bar y nada mas", "language": "es"}).to_string()
        }
    });
    e.obtener = Box::new(|url, _, _, _| {
        if url.contains("api.github.com/repos/foo/bar") {
            Ok(json!({"description": "una cosa", "stargazers_count": 7, "language": "Rust", "pushed_at": "2026-05-01T10:00:00Z", "archived": false}).to_string().into_bytes())
        } else {
            Err(None)
        }
    });
    e.pausa_analisis_ms = 0;
}

#[test]
fn analizar_un_canal_guarda_lo_hecho_y_lo_que_falla_se_reintenta() {
    let (_t, mut e) = nuevo();
    yt_falso(&mut e);
    duo(&e);
    canales::analizar(&e, CANAL, 50);
    let d = e.datos.leer(&format!("canales/{CANAL}.json"), json!({})).unwrap();
    assert_eq!(d["name"], json!("Canal de prueba"));
    let ids: Vec<&str> = d["videos"].as_array().unwrap().iter().map(|v| v["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb"]);
    assert_eq!(d["videos"][0]["frases"], json!([]));
    assert_eq!(d["videos"][0]["title"], json!("Un video"));
    assert_eq!(d["pendientes"], json!(1));
    let r = leer(&e, ANA, &format!("/api/canal?id={CANAL}"));
    assert_eq!(cuerpo(&r)["activo"], json!(false));
    // los repositorios que enlaza, explicados con lo que dice GitHub
    assert_eq!(d["repos_info"]["foo/bar"]["stars"], json!(7), "{d}");
    assert_eq!(d["repos_info"]["foo/bar"]["pushed"], json!("2026-05-01"));
}

#[test]
fn si_youtube_frena_se_para_y_lo_dice() {
    let (_t, mut e) = nuevo();
    e.ytdlp = Box::new(|args| if args.iter().any(|a| a == "--flat-playlist") { json!({"entries": [{"id": "aaaaaaaaaaa"}, {"id": "bbbbbbbbbbb"}, {"id": "ccccccccccc"}, {"id": "ddddddddddd"}]}).to_string() } else { String::new() });
    e.pausa_analisis_ms = 0;
    duo(&e);
    canales::analizar(&e, CANAL, 50);
    let r = cuerpo(&leer(&e, ANA, &format!("/api/canal?id={CANAL}")));
    assert_eq!(r["activo"], json!(false));
    assert!(r["error"].as_str().unwrap().contains("YouTube ha frenado"), "{r}");
    // y sin lista de videos
    let (_t2, mut e2) = nuevo();
    e2.pausa_analisis_ms = 0;
    canales::analizar(&e2, CANAL, 50);
    let r = cuerpo(&leer(&e2, ANA, &format!("/api/canal?id={CANAL}")));
    assert!(r["error"].as_str().unwrap().contains("lista de vídeos"));
}

#[test]
fn empezar_lanza_una_sola_vez_y_solo_el_dueno() {
    let (_t, mut e) = nuevo();
    yt_falso(&mut e);
    let lanzadas: Arc<Mutex<Vec<(String, usize)>>> = Arc::new(Mutex::new(Vec::new()));
    let g = lanzadas.clone();
    let e = e.con_segundo_plano(move |t| {
        if let Tarea::Analizar { cid, tanda } = t {
            g.lock().unwrap().push((cid, tanda));
        }
    });
    duo(&e);
    let r = leer(&e, ANA, &format!("/api/canal?id={CANAL}&empezar=1&max=7"));
    assert_eq!(cuerpo(&r)["activo"], json!(true));
    leer(&e, ANA, &format!("/api/canal?id={CANAL}&empezar=1"));
    assert_eq!(*lanzadas.lock().unwrap(), vec![(CANAL.to_string(), 7)]);
    // otro canal, sin max y con max enorme
    leer(&e, ANA, "/api/canal?id=@otro&empezar=1&max=9999");
    assert_eq!(lanzadas.lock().unwrap()[1], ("@otro".to_string(), 50));
    // desde otra web, no
    let mut p = con(pet("GET", &format!("/api/canal?id={CANAL}&empezar=1"), b""), ANA);
    p.cabeceras.push(("Sec-Fetch-Site".into(), "cross-site".into()));
    assert_eq!(responder(&e, &p, T).codigo, 403);
    // desde otro ordenador, no lanza nada
    let mut p = con(pet("GET", "/api/canal?id=@tercero&empezar=1", b""), ANA);
    p.ip = "192.168.1.9".into();
    responder(&e, &p, T);
    assert_eq!(lanzadas.lock().unwrap().len(), 2);
}

#[test]
fn sin_nadie_que_lo_ejecute_el_analisis_no_se_queda_activo() {
    let (_t, e) = nuevo();
    duo(&e);
    let r = leer(&e, ANA, &format!("/api/canal?id={CANAL}&empezar=1"));
    assert_eq!(cuerpo(&r)["activo"], json!(false));
}

#[test]
fn repos_explica_los_repositorios_de_un_canal_ya_analizado() {
    let (_t, mut e) = nuevo();
    yt_falso(&mut e);
    duo(&e);
    canales::analizar(&e, CANAL, 50);
    let mut d = e.datos.leer(&format!("canales/{CANAL}.json"), json!({})).unwrap();
    d["repos_info"] = json!({});
    e.datos.guardar(&format!("canales/{CANAL}.json"), &d).unwrap();
    let r = leer(&e, ANA, &format!("/api/canal?id={CANAL}&repos=1"));
    assert_eq!(r.codigo, 200);
    let d = e.datos.leer(&format!("canales/{CANAL}.json"), json!({})).unwrap();
    assert_eq!(d["repos_info"]["foo/bar"]["lang"], json!("Rust"));
    // un repositorio que no existe se apunta como tal
    e.obtener = Box::new(|_, _, _, _| Err(Some(404)));
    let mut d = d;
    d["repos_info"] = json!({});
    e.datos.guardar(&format!("canales/{CANAL}.json"), &d).unwrap();
    canales::repos_info(&e, CANAL);
    let d = e.datos.leer(&format!("canales/{CANAL}.json"), json!({})).unwrap();
    assert_eq!(d["repos_info"]["foo/bar"], json!({"desc": "", "missing": true}));
}
