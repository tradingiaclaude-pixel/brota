//! Datos de prueba sinteticos y las comprobaciones de la CI sobre carpetas de datos de Brota.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn guardar(dest: &Path, nombre: &str, texto: &str) -> Result<(), String> {
    let p = dest.join(nombre);
    if let Some(padre) = p.parent() {
        fs::create_dir_all(padre).map_err(|e| format!("{}: {e}", padre.display()))?;
    }
    fs::write(&p, texto).map_err(|e| format!("{}: {e}", p.display()))
}

/// Los archivos que habria guardado `server.py` (`json.dump(..., ensure_ascii=False)`), con datos inventados.
pub fn archivos_de_prueba() -> Vec<(String, String)> {
    let sub = "usuario-de-prueba-1";
    let sesion = hex(&Sha256::digest(b"token"));
    let usuario = hex(&Sha256::digest(sub.as_bytes()))[..20].to_string();
    let uc = format!("UC{}", "a".repeat(22));
    let v = |n: &str, t: String| (n.to_string(), t);
    vec![
        v("datos.json", r#"{"history": [{"id": "dQw4w9WgXcQ", "title": "Canción de prueba ñandú 日本語 😀", "channel": "Canal ü", "t": 1765400000000}], "liked": [], "interests": "música \"con comillas\" y \\ barra", "rev": 7, "knobs": {"a": 0.5, "b": 1.0, "c": -2, "d": 1e-07, "e": 12345678901234567890}, "claude": true, "extra_desconocido": {"z": [1, 2, {"y": null}], "a": true}}"#.into()),
        v("config.json", r#"{"google_client_id": "x.apps.googleusercontent.com", "admins": ["a@b.c"], "ytdlp_ok": false}"#.into()),
        v("clave.json", format!(r#"{{"k": "{}"}}"#, "0123456789abcdef".repeat(4))),
        v("usuarios.json", format!(r#"{{"{sub}": {{"sub": "{sub}", "nombre": "Ana Peña", "t": 1765000000, "correo": "ana@example.com"}}}}"#)),
        v("sesiones.json", format!(r#"{{"{sesion}": "{sub}"}}"#)),
        v("espera.json", "[]".into()),
        v("chat.json", format!("{{\"1\": {{\"id\": 1, \"msgs\": [{{\"de\": \"{sub}\", \"x\": \"hola \\u0001 \\u001f \u{7f} tab\\t nueva\\nlínea\", \"t\": 1765400000}}]}}}}")),
        v("comunidades.json", format!(r#"{{"c1": {{"admins": ["{sub}"], "nombre": "Comunidad ✓"}}}}"#)),
        v("muro.json", r#"{"posts": []}"#.into()),
        v("canales_brota.json", "{}".into()),
        v("canales/UCabcdefghijklmnopqrstuv.json", format!(r#"{{"nombre": "Canal", "videos": [{x}, {x}, {x}]}}"#, x = format!(r#"{{"id": "{}"}}"#, "x".repeat(11)))),
        (format!("usuarios/{usuario}.json"), format!(r#"{{"history": [], "rev": 3, "subs": [{{"id": "{uc}", "name": "Ñ"}}]}}"#)),
    ]
}

pub fn crear(dir: &str) -> Result<(), String> {
    let dest = Path::new(dir);
    for (n, t) in archivos_de_prueba() {
        guardar(dest, &n, &t)?;
    }
    println!("datos de prueba en {dir}");
    Ok(())
}

fn json_de(d: &Path) -> Vec<String> {
    fn rec(raiz: &Path, d: &Path, sal: &mut Vec<String>) {
        if let Ok(it) = fs::read_dir(d) {
            for e in it.flatten() {
                let p = e.path();
                if p.is_dir() {
                    rec(raiz, &p, sal);
                } else if p.extension().is_some_and(|x| x == "json") {
                    sal.push(p.strip_prefix(raiz).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    let mut s = Vec::new();
    rec(d, d, &mut s);
    s.sort();
    s
}

/// Mismos archivos `.json` con el mismo contenido y, si `por_bytes`, los mismos bytes.
pub fn comparar(a: &str, b: &str, por_bytes: bool) -> Result<(), String> {
    let (la, lb) = (json_de(Path::new(a)), json_de(Path::new(b)));
    let mut fallos = Vec::new();
    if la != lb {
        fallos.push(format!("archivos distintos: {la:?} / {lb:?}"));
    }
    for n in la.iter().filter(|n| lb.contains(n)) {
        let ta = fs::read(Path::new(a).join(n)).map_err(|e| format!("{n}: {e}"))?;
        let tb = fs::read(Path::new(b).join(n)).map_err(|e| format!("{n}: {e}"))?;
        let (ja, jb) = (serde_json::from_slice::<Value>(&ta), serde_json::from_slice::<Value>(&tb));
        if ja.is_err() || jb.is_err() || ja.unwrap() != jb.unwrap() {
            fallos.push(format!("{n}: contenido distinto"));
        } else if por_bytes && ta != tb {
            fallos.push(format!("{n}: mismo contenido pero bytes distintos"));
        }
    }
    if fallos.is_empty() {
        println!("OK: {} archivos iguales{}", la.len(), if por_bytes { " (byte a byte)" } else { "" });
        Ok(())
    } else {
        Err(fallos.join("\n"))
    }
}

fn archivos(raiz: &Path, d: &Path, sal: &mut Vec<PathBuf>) {
    if let Ok(it) = fs::read_dir(d) {
        for e in it.flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.strip_prefix(raiz).unwrap().components().any(|c| c.as_os_str() == "copias") {
                    continue;
                }
                archivos(raiz, &p, sal);
            } else {
                sal.push(p.strip_prefix(raiz).unwrap().to_path_buf());
            }
        }
    }
}

/// Lo que dejo la app tras `BROTA_AUTOPRUEBA=1` sobre una copia de los datos de prueba.
pub fn comprobar_escrituras(antes: &str, despues: &str) -> Result<(), String> {
    let (antes, despues) = (Path::new(antes), Path::new(despues));
    let mut fallos: Vec<String> = Vec::new();
    let mut ok = |c: bool, m: String| {
        println!("{}{m}", if c { "OK   " } else { "FALLA " });
        if !c {
            fallos.push(m);
        }
    };
    let leer = |d: &Path, n: &str| fs::read_to_string(d.join(n)).map_err(|e| format!("{n}: {e}"));
    let mut lista = Vec::new();
    archivos(antes, antes, &mut lista);
    lista.sort();
    for r in lista.iter().filter(|r| r.to_string_lossy() != "datos.json") {
        ok(fs::read(antes.join(r)).ok() == fs::read(despues.join(r)).ok(), format!("sin cambios: {}", r.display()));
    }
    let (ta, txt) = (leer(antes, "datos.json")?, leer(despues, "datos.json")?);
    let a: Value = serde_json::from_str(&ta).map_err(|e| e.to_string())?;
    let d: Value = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
    ok(nucleo::jsonpy::a_texto(&d) == txt, "datos.json tiene el formato de Python (byte a byte)".into());
    let ids = |k: &str| -> Vec<String> {
        d[k].as_array().map(|l| l.iter().filter_map(|v| v["id"].as_str().map(String::from)).collect()).unwrap_or_default()
    };
    ok(d["interests"] == "Música, Cocina, Ciencia", "Empezar guarda los temas".into());
    ok(ids("liked") == ["AAAAAAAAAAA"], "Me gusta guardado".into());
    ok(ids("later") == ["AAAAAAAAAAA"], "Ver más tarde guardado".into());
    ok(ids("history") == ["BBBBBBBBBBB"] && d["history"][0]["t"].is_i64(), "historial: borrado y luego un vídeo nuevo, con hora".into());
    ok(d["liked"][0]["title"] == "Vídeo X ñ 日本" && d["liked"][0]["duration"] == 125, "el vídeo se guarda con los campos de la 3.8".into());
    let (ra, rd) = (a["rev"].as_i64().unwrap_or(-100), d["rev"].as_i64().unwrap_or(-200));
    ok(rd == ra + 6, format!("rev sube 1 por cada guardado ({ra} -> {rd})"));
    let (oa, od) = (a.as_object().ok_or("datos.json no es un objeto")?, d.as_object().ok_or("datos.json no es un objeto")?);
    for (k, v) in oa.iter().filter(|(k, _)| !["interests", "liked", "later", "history", "rev"].contains(&k.as_str())) {
        ok(od.get(k) == Some(v), format!("campo intacto: {k}"));
    }
    ok(oa.keys().all(|k| od.contains_key(k)), "no se pierde ninguna clave".into());
    const EMPTY: [&str; 23] = ["history", "liked", "blocked", "interests", "subs", "later", "hidden", "skips", "knobs", "wb", "insights", "lists", "shown", "genes", "rev", "claude", "reglas", "prueba", "cursos", "fed", "temas", "canalTema", "temasIgnorados"];
    let mut esperado: Vec<&str> = EMPTY.to_vec();
    esperado.extend(oa.keys().map(String::as_str).filter(|k| !EMPTY.contains(k)));
    ok(od.keys().map(String::as_str).collect::<Vec<_>>() == esperado, "las claves van en el orden de la 3.8 (EMPTY y luego las propias)".into());
    let cop: Vec<String> = fs::read_dir(despues.join("copias"))
        .map(|it| it.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("datos-")).collect())
        .unwrap_or_default();
    ok(cop.len() == 1, format!("hay copia del día de datos.json: {cop:?}"));
    if let Some(c) = cop.first() {
        let v: Option<Value> = fs::read_to_string(despues.join("copias").join(c)).ok().and_then(|t| serde_json::from_str(&t).ok());
        ok(v.as_ref() == Some(&a), "la copia del día es el datos.json original".into());
    }
    if fallos.is_empty() { Ok(()) } else { Err(format!("{} comprobaciones fallan", fallos.len())) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal(n: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("xtask-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn los_datos_de_prueba_son_json_valido_y_estables() {
        for (n, t) in archivos_de_prueba() {
            serde_json::from_str::<Value>(&t).unwrap_or_else(|e| panic!("{n}: {e}"));
        }
        let a = archivos_de_prueba();
        assert_eq!(a, archivos_de_prueba());
        assert!(a.iter().any(|(n, _)| n == "usuarios/9aa56a2c1a0eb2563447.json"), "el nombre sale del hash del sub");
    }

    #[test]
    fn el_texto_de_los_datos_es_el_que_escribe_python() {
        // lo que guarda nucleo (formato 3.8) debe dar los mismos bytes que estos archivos
        for (n, t) in archivos_de_prueba() {
            let v: Value = serde_json::from_str(&t).unwrap();
            assert_eq!(nucleo::jsonpy::a_texto(&v), t, "{n}");
        }
    }

    #[test]
    fn comparar_detecta_igual_distinto_y_bytes() {
        let (a, b) = (temporal("a"), temporal("b"));
        crear(a.to_str().unwrap()).unwrap();
        crear(b.to_str().unwrap()).unwrap();
        comparar(a.to_str().unwrap(), b.to_str().unwrap(), true).unwrap();
        fs::write(b.join("muro.json"), r#"{"posts":[]}"#).unwrap();
        assert!(comparar(a.to_str().unwrap(), b.to_str().unwrap(), false).is_ok());
        assert!(comparar(a.to_str().unwrap(), b.to_str().unwrap(), true).is_err());
        fs::write(b.join("muro.json"), r#"{"posts":[1]}"#).unwrap();
        assert!(comparar(a.to_str().unwrap(), b.to_str().unwrap(), false).is_err());
        let _ = (fs::remove_dir_all(a), fs::remove_dir_all(b));
    }
}
