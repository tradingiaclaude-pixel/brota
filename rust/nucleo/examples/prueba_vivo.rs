//! Prueba en vivo del reproductor (T33): abre un video REAL de YouTube con el motor de verdad (libmpv) y el proxy local,
//! lo deja reproducir unos segundos y cuenta que paso. No abre ventana ni toca los datos de nadie.
//!
//! Uso: prueba_vivo <id_video> <calidad: auto|360|1080|2160> <segundos> <libmpv-2.dll> <yt-dlp.exe> [max_altura]
use nucleo::calidad::{Calidad, Capacidad};
use nucleo::proxy::Proxy;
use nucleo::reproductor::{self as rp, Apertura, Extraer, Orden, Reproduccion};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 6 {
        eprintln!("uso: prueba_vivo <id> <auto|360|1080|2160> <segundos> <libmpv-2.dll> <yt-dlp.exe> [max_altura]");
        std::process::exit(2);
    }
    let (id, cal, segs, dll, ytdlp) = (a[1].clone(), a[2].clone(), a[3].parse::<u64>().unwrap(), a[4].clone(), a[5].clone());
    let dll = if dll.ends_with(".7z") {
        // saca libmpv-2.dll del 7z con el mismo codigo que usa Brota
        let destino = std::path::Path::new(&dll).with_file_name("libmpv-2.dll");
        let bytes = std::fs::read(&dll).expect("leer el 7z");
        nucleo::libmpv::extraer_dll(&bytes, &destino).expect("extraer libmpv-2.dll");
        destino.to_string_lossy().to_string()
    } else {
        dll
    };
    let max_altura: u32 = a.get(6).and_then(|x| x.parse().ok()).unwrap_or(2160);
    let pedida = if cal == "auto" { Calidad::Auto } else { Calidad::Altura(cal.parse().unwrap()) };

    let id2 = id.clone();
    let extraer: Extraer = Arc::new(move || {
        let o = std::process::Command::new(&ytdlp)
            .args(["-J", "--no-playlist", "--no-warnings", "--socket-timeout", "15"])
            .arg(format!("https://www.youtube.com/watch?v={id2}"))
            .output()
            .map_err(|e| e.to_string())?;
        serde_json::from_slice(&o.stdout).map_err(|e| format!("yt-dlp: {e} {}", String::from_utf8_lossy(&o.stderr)))
    });
    let t0 = Instant::now();
    let info = extraer().expect("info del video");
    println!("info en {:.1}s: {}", t0.elapsed().as_secs_f64(), info["title"].as_str().unwrap_or("?"));

    let motor = rp::crear_motor(Some(std::path::Path::new(&dll))).expect("libmpv");
    let proxy = Arc::new(Proxy::arrancar().expect("proxy"));
    let cap: Capacidad = rp::capacidad_probable();
    println!("capacidad: {:?}", cap);
    let ap = Apertura { pedida, cap, max_altura, inicio: 0.0, ancho_kbps: None };
    let mut r = Reproduccion::abrir(motor, proxy, info, extraer, ap).expect("abrir");
    r.sesion().enviar(Orden::Tamano(1280, 720));
    let p = r.plan();
    println!("plan: pedida {:?} -> {}p {:?} ({:.0} kbps) alturas {:?} aviso {:?} audio aparte: {}", p.pedida, p.altura(), p.eleccion.video.codec, p.eleccion.video.kbps, p.alturas, p.aviso_no_hay, p.eleccion.audio.is_some());

    let inicio = Instant::now();
    let mut primer_cuadro: Option<f64> = None;
    let mut visto = 0u64;
    let mut cuadros = 0u64;
    let mut ultimo = 0u64;
    while inicio.elapsed() < Duration::from_secs(segs) {
        std::thread::sleep(Duration::from_millis(250));
        if let Some(c) = r.sesion().cuadro_nuevo(visto) {
            visto = c.numero;
            ultimo = c.numero;
            cuadros += 1;
            if primer_cuadro.is_none() {
                primer_cuadro = Some(inicio.elapsed().as_secs_f64());
                println!("primer cuadro a los {:.1}s ({}x{})", primer_cuadro.unwrap(), c.ancho, c.alto);
            }
        }
        if let Some(h) = r.pulso() {
            println!("  [Automatica] cambia a {h}p");
        }
        let e = r.sesion().estado();
        if (inicio.elapsed().as_millis() % 2000) < 260 {
            println!("t={:>4.1}s pos={:.1} dur={:.0} colchon={:.1} cargando={} pausa={} fin={} error={:?}", inicio.elapsed().as_secs_f64(), e.posicion, e.duracion, e.colchon, e.cargando, e.pausa, e.terminado, e.error);
        }
        if e.error.is_some() {
            break;
        }
    }
    let e = r.sesion().estado();
    let real = inicio.elapsed().as_secs_f64();
    println!("RESUMEN: {}p pedida={:?} pos={:.1}s en {:.1}s reales (ritmo {:.2}x), cuadros pintados {} (num {}), primer cuadro {:?}, error {:?}", r.plan().altura(), pedida, e.posicion, real, e.posicion / real.max(0.1), cuadros, ultimo, primer_cuadro, e.error);
    drop(r);
}
