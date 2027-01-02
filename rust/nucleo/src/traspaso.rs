//! Lo que la pagina guarda solo en el navegador (por donde ibas en cada video, busquedas, ajustes...) pasa UNA vez a la ventana de
//! Brota. El navegador abre una pagina de este mismo origen, que lee lo suyo y lo manda: nadie toca los perfiles de los navegadores.
//! No se escribe en ningun archivo ni en el registro. Solo desde este ordenador, con una clave de un uso y mientras se espera.
use crate::servidor::{vacio, Estado, Peticion, Respuesta};
use serde_json::{Map, Value};
use std::sync::mpsc::Sender;

/// La clave de esta vez y a quien darle lo que llegue.
pub struct Espera {
    pub clave: String,
    pub hecho: Sender<Map<String, Value>>,
}

/// Las claves privadas de los mensajes no salen de su navegador, y `brota` es una copia de los datos sin servidor: los buenos son `datos.json`.
fn pasa(clave: &str) -> bool {
    clave != "brota" && !clave.starts_with("brota-e2e")
}

const PAGINA: &str = r#"<!doctype html><html lang="es"><meta charset="utf-8"><title>Brota</title>
<style>body{background:#000;color:#fff;font:17px system-ui;display:grid;place-items:center;height:90vh;text-align:center}</style><p id="p">Un momento…</p>
<script>
const d = Object.fromEntries(Object.entries(localStorage).filter(([k]) => k !== "brota" && !k.startsWith("brota-e2e")));
fetch(location.href, {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(d)}).then(r => r.ok).catch(() => false)
  .then(ok => p.textContent = ok ? "Listo: tus ajustes y por dónde ibas en cada vídeo ya están en la aplicación. Puedes cerrar esta pestaña." : "No ha llegado a tiempo. Aquí no se ha borrado nada.");
</script></html>"#;

pub(crate) fn responder(e: &Estado, p: &Peticion) -> Respuesta {
    let mut espera = e.traspaso.lock().unwrap_or_else(|x| x.into_inner());
    let clave = p.ruta.split_once("?clave=").map_or("", |(_, c)| c);
    if e.invitado(p) || !espera.as_ref().is_some_and(|x| x.clave == clave) {
        return vacio(404);
    }
    if p.metodo == "GET" {
        return Respuesta { tipo: "text/html; charset=utf-8", cuerpo: PAGINA.into(), ..vacio(200) };
    }
    // otra web no puede: el navegador tendria que preguntar antes, y aqui nadie le contesta que si
    if !crate::servidor::same_site(p) || p.cab("content-type") != Some("application/json") {
        return vacio(403);
    }
    let Ok(mut todo) = serde_json::from_slice::<Map<String, Value>>(&p.cuerpo) else { return vacio(400) };
    todo.retain(|k, v| pasa(k) && v.is_string());
    let bien = espera.take().is_some_and(|x| x.hecho.send(todo).is_ok());
    vacio(if bien { 200 } else { 404 })
}

/// Lo que la ventana ejecuta antes que la pagina. Lo que ya hay en la ventana manda: solo se anade lo que falta. En «por donde ibas»
/// gana, video a video, lo ultimo que se vio; en los minutos de cada dia, lo mayor (repetirlo no suma dos veces).
pub fn guion(todo: &Map<String, Value>) -> String {
    format!("({UNIR})({});", Value::Object(todo.clone()))
}

const UNIR: &str = r#"d => {
  const L = localStorage, leer = (t, x) => { try { return JSON.parse(t) || x; } catch { return x; } };
  for (const [k, v] of Object.entries(d)) try {
    const hay = L.getItem(k);
    if (hay === null) { L.setItem(k, v); continue; }
    if (k === "searches") { L.setItem(k, JSON.stringify([...new Set([...leer(hay, []), ...leer(v, [])])].slice(0, 20))); continue; }
    if (k !== "progress" && k !== "watchtime") continue;
    const a = leer(hay, {}), b = leer(v, {}), peso = x => k === "progress" ? x?.at || 0 : x || 0;
    for (const i in b) if (peso(b[i]) > peso(a[i])) a[i] = b[i];
    L.setItem(k, JSON.stringify(a));
  } catch {}
}"#;

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Datos;

    fn pide(metodo: &str, ruta: &str, ip: &str, mas: &[(&str, &str)], cuerpo: &str) -> Peticion {
        let mut cabeceras = vec![("Host".to_string(), "localhost:8090".to_string()), ("Content-Type".into(), "application/json".into())];
        cabeceras.extend(mas.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        Peticion { metodo: metodo.into(), ruta: ruta.into(), cabeceras, cuerpo: cuerpo.into(), ip: ip.into(), puerto: 8090 }
    }

    #[test]
    fn solo_con_la_clave_desde_aqui_y_una_vez() {
        let t = tempfile::tempdir().unwrap();
        let e = Estado::nuevo(Datos::en(t.path()).unwrap(), "0");
        let (r, yo) = ("/api/traspaso?clave=abc", "127.0.0.1");
        let da = |p: Peticion| crate::servidor::responder(&e, &p, 1).codigo;
        assert_eq!(da(pide("GET", r, yo, &[], "")), 404, "sin nadie esperando no existe");
        let (hecho, rx) = std::sync::mpsc::channel();
        *e.traspaso.lock().unwrap() = Some(Espera { clave: "abc".into(), hecho });
        assert_eq!(da(pide("GET", r, yo, &[], "")), 200);
        for malo in ["/api/traspaso", "/api/traspaso?clave=", "/api/traspaso?clave=abd"] {
            assert_eq!(da(pide("POST", malo, yo, &[], "{}")), 404, "{malo}");
        }
        assert_eq!(da(pide("POST", r, "192.168.1.9", &[], "{}")), 404, "otro aparato de casa no puede");
        assert_eq!(da(pide("POST", r, yo, &[("Sec-Fetch-Site", "cross-site")], "{}")), 403, "otra web no puede");
        assert_eq!(da(pide("POST", r, yo, &[], "[]")), 400);
        assert!(rx.try_recv().is_err());
        assert_eq!(da(pide("POST", r, yo, &[], r#"{"mode":"dark","n":1,"brota":"{}","brota-e2e-7":"privada","brota-algoritmo":"{}"}"#)), 200);
        assert_eq!(rx.try_recv().unwrap().keys().collect::<Vec<_>>(), ["mode", "brota-algoritmo"]);
        assert_eq!(da(pide("POST", r, yo, &[], "{}")), 404, "la clave vale una vez");
        assert!(!std::fs::read_dir(t.path()).unwrap().flatten().any(|x| std::fs::read(x.path()).is_ok_and(|b| b.windows(4).any(|v| v == b"dark"))), "no queda en ningun archivo");
    }
}
