//! `GET /api/stream` (T23 F1): el reproductor propio. Lo mismo que la rama `/api/stream` y `chunk` de `server.py`:
//! sin `part`, una redireccion (302) al video directo; con `part=v` o `part=a`, un trozo de imagen o de sonido.
//!
//! Cada trozo es de 2 MB como mucho y entero en memoria antes de mandarlo, como en Python: si quien ve el video salta o
//! cierra, lo unico que queda en marcha es ese trozo.
//!
//! Diferencia a proposito: el trozo se pide solo a direcciones de internet, tambien tras una redireccion.
use crate::cuentas::Error;
use crate::lectura::error_de;
use crate::servidor::{vacio, Estado, Peticion, Respuesta};
use crate::video::{es_global, extraer};
use crate::web::*;
use serde_json::Value;
use std::io::Read;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::time::Duration;

const TROZO: u64 = 2 << 20;

/// Por que no ha llegado un trozo.
#[derive(Debug)]
pub enum FalloTrozo {
    /// YouTube ha contestado que no, o ha mandado otra cosa: repetir no lo arregla.
    Negado(String),
    /// Ni contesta ni acaba: se prueba otra vez.
    SinRespuesta(String),
}

/// Pide un trozo con las direcciones que `permitida` acepte (en la app, las de internet; las pruebas, las de este equipo).
pub fn bajar_trozo(url: &str, permitida: fn(IpAddr) -> bool) -> Result<Vec<u8>, FalloTrozo> {
    let agente = ureq::AgentBuilder::new()
        .resolver(move |destino: &str| -> std::io::Result<Vec<SocketAddr>> {
            let l: Vec<SocketAddr> = destino.to_socket_addrs()?.collect();
            if l.iter().all(|a| permitida(a.ip())) {
                Ok(l)
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "direccion de tu red"))
            }
        })
        .redirects(10)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(10))
        .build();
    let r = match agente.get(url).set("User-Agent", "Mozilla/5.0").set("Accept-Encoding", "identity").call() {
        Ok(r) => r,
        // como lo dice Python; nunca la direccion, que lleva la firma del enlace
        Err(ureq::Error::Status(c, r)) => return Err(FalloTrozo::Negado(format!("HTTP Error {c}: {}", r.status_text()))),
        Err(ureq::Error::Transport(t)) => return Err(FalloTrozo::SinRespuesta(format!("YouTube no contesta ({})", t.kind()))),
    };
    let mut datos = Vec::new();
    r.into_reader().take(TROZO + 1).read_to_end(&mut datos).map_err(|e| FalloTrozo::SinRespuesta(format!("Se ha cortado la descarga ({})", e.kind())))?;
    if datos.len() as u64 > TROZO {
        return Err(FalloTrozo::Negado("YouTube ha mandado mas de lo pedido".into()));
    }
    Ok(datos)
}

pub fn trozo_real(url: &str) -> Result<Vec<u8>, FalloTrozo> {
    bajar_trozo(url, es_global)
}

/// Cifras de un `Range`; una enorme se queda en el tope (Python no tiene tope y el resultado es el mismo).
fn cifra(s: &str) -> u64 {
    s.parse().unwrap_or(u64::MAX)
}

/// `re.match(r"bytes=(\d+)-(\d*)")`: desde y, si viene, hasta.
fn rango(cabecera: &str) -> Option<(u64, Option<u64>)> {
    let resto = cabecera.strip_prefix("bytes=")?;
    let n = resto.find(|c: char| !c.is_ascii_digit()).unwrap_or(resto.len());
    let (desde, resto) = resto.split_at(n);
    let resto = resto.strip_prefix('-')?;
    let hasta = &resto[..resto.find(|c: char| !c.is_ascii_digit()).unwrap_or(resto.len())];
    (!desde.is_empty()).then(|| (cifra(desde), (!hasta.is_empty()).then(|| cifra(hasta))))
}

/// `chunk` de Python: YouTube frena las descargas abiertas, asi que se pide a trozos con `&range=`.
fn trozo(e: &Estado, p: &Peticion, origen: &str, tipo: &'static str) -> Result<Respuesta, Error> {
    let total = consulta(origen).get("clen").and_then(|c| c.parse::<u64>().ok()).ok_or_else(|| error_de("el enlace no dice cuanto mide".into()))?;
    let pedido = p.cab("range").filter(|c| !c.is_empty()).unwrap_or("bytes=0-");
    let (a, hasta) = rango(pedido).ok_or_else(|| error_de("Range no valido".into()))?;
    if a >= total {
        return Ok(vacio(416));
    }
    let b = hasta.unwrap_or(total - 1).min(a.saturating_add(TROZO - 1)).min(total - 1);
    let url = format!("{origen}&range={a}-{b}");
    let datos = match (e.trozo)(&url) {
        // un trozo que no llega en 10 s se pide otra vez, en vez de dejar el video parado 30 s
        Err(FalloTrozo::SinRespuesta(m)) => {
            crate::registro::registrar(&e.datos.raiz, "trozo de video, se reintenta", "URLError", &m);
            (e.trozo)(&url)
        }
        otro => otro,
    }
    .map_err(|f| match f {
        FalloTrozo::Negado(m) | FalloTrozo::SinRespuesta(m) => error_de(m),
    })?;
    let fin = i128::from(a) + datos.len() as i128 - 1;
    let extra = vec![("Accept-Ranges", "bytes".to_string()), ("Content-Range", format!("bytes {a}-{fin}/{total}"))];
    Ok(Respuesta { codigo: 206, tipo, extra, cuerpo: datos, ..vacio(206) })
}

/// YouTube no sirve un enlace hasta `available_at` (antes da 403): se espera, 10 segundos como mucho.
fn esperar<'a>(formatos: impl Iterator<Item = &'a Value>, ahora_ms: i64) {
    let cuando = formatos.filter_map(|f| f.get("available_at").and_then(Value::as_f64)).fold(0.0, f64::max);
    let falta = (cuando - ahora_ms as f64 / 1000.0).clamp(0.0, 10.0);
    if falta > 0.0 {
        std::thread::sleep(Duration::from_secs_f64(falta));
    }
}

fn url_de(f: &Value) -> Option<&str> {
    f.get("url").and_then(Value::as_str).filter(|u| !u.is_empty())
}

fn redirigir(destino: &str) -> Result<Respuesta, Error> {
    // va en una cabecera: solo caracteres visibles
    if !destino.bytes().all(|c| (0x20..0x7f).contains(&c)) {
        return Err(error_de("yt-dlp no ha dado una direccion".into()));
    }
    Ok(Respuesta { extra: vec![("Location", destino.to_string())], ..vacio(302) })
}

pub(crate) fn r_stream(e: &Estado, p: &Peticion, ahora_ms: i64) -> Result<Respuesta, Error> {
    let t = std::time::Instant::now();
    let c = consulta(&p.ruta);
    let vid = c.get("id").map_or("", String::as_str);
    if !es_vid(vid) {
        return Ok(vacio(400));
    }
    let pedida = c.get("h").map(String::as_str);
    let h = pedida.filter(|h| matches!(*h, "1440" | "2160")).unwrap_or("1080");
    let ficha = |h: &str| {
        let d = extraer(e, vid, h, ahora_ms);
        if d.is_null() {
            Err(error_de("yt-dlp no ha contestado en JSON".into()))
        } else {
            Ok(d)
        }
    };
    if let Some(parte @ ("v" | "a")) = c.get("part").map(String::as_str) {
        // alta calidad: YouTube da imagen y sonido por separado y el navegador los junta
        let d = ficha(h)?;
        let formatos = d.get("requested_formats").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let origen: Vec<&str> = formatos.iter().filter_map(url_de).collect();
        if origen.len() < 2 {
            return Ok(vacio(404)); // el reproductor pasa solo a la calidad normal
        }
        esperar(formatos.iter(), ahora_ms);
        if parte == "a" {
            return trozo(e, p, origen[1], "audio/mp4");
        }
        let r = trozo(e, p, origen[0], "video/mp4")?;
        if p.cab("range").filter(|c| !c.is_empty()).unwrap_or("bytes=0-").starts_with("bytes=0-") {
            crate::registro::fase(&e.datos.raiz, "primer_byte", t.elapsed().as_millis(), "");
        }
        return Ok(r);
    }
    // el reproductor llega aqui tras fallar la alta calidad: la extraccion ya esta hecha
    if pedida.is_some() {
        if let Ok(d) = ficha(h) {
            let directo = !verdad(d.get("requested_formats")) && d.get("protocol").map_or(Some("https"), Value::as_str).is_some_and(|x| x.starts_with("http"));
            if let Some(u) = url_de(&d).filter(|u| directo && !u.contains("m3u8")) {
                esperar(std::iter::once(&d), ahora_ms);
                return redirigir(u);
            }
        }
    }
    let salida = (e.ytdlp)(&[txt("-f"), txt("18/b[ext=mp4]/b"), txt("-g"), format!("https://www.youtube.com/watch?v={vid}")]);
    match salida.trim().lines().next() {
        Some(u) => redirigir(u),
        None => Ok(vacio(404)),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rango_como_python() {
        assert_eq!(rango("bytes=0-"), Some((0, None)));
        assert_eq!(rango("bytes=5-9"), Some((5, Some(9))));
        assert_eq!(rango("bytes=5-9,20-"), Some((5, Some(9))));
        assert_eq!(rango("bytes=99999999999999999999-"), Some((u64::MAX, None)));
        for malo in ["bytes=-500", "bytes=a-", "items=0-", "bytes=5", " bytes=0-"] {
            assert_eq!(rango(malo), None, "{malo}");
        }
    }

    /// Sin salir del ordenador: ni directo a tu red ni llevado alli por una redireccion.
    #[test]
    fn no_se_conecta_a_tu_red() {
        use std::io::Write;
        let prohibido = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        prohibido.set_nonblocking(true).unwrap();
        let puerto = prohibido.local_addr().unwrap().port();
        assert!(trozo_real(&format!("http://127.0.0.1:{puerto}/")).is_err());
        assert!(trozo_real("file:///etc/passwd").is_err());
        // un servidor permitido (aqui, solo 127.0.0.2 no lo es) que redirige a uno que no lo es
        let salto = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let puerta = salto.local_addr().unwrap().port();
        let hilo = std::thread::spawn(move || {
            let (mut s, _) = salto.accept().unwrap();
            let _ = s.read(&mut [0; 2048]);
            let _ = s.write_all(format!("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.2:{puerto}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
        });
        let fallo = bajar_trozo(&format!("http://127.0.0.1:{puerta}/"), |ip| ip == IpAddr::from([127, 0, 0, 1]));
        hilo.join().unwrap();
        assert!(fallo.is_err());
        assert!(prohibido.accept().is_err(), "hubo una conexion");
    }
}
