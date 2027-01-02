//! Brota en Rust: lo que hace `app.py`. Arranca el servidor y ensena `index.html`, la pagina de siempre, en su propia ventana
//! (WebView2 en Windows, WebKitGTK en Linux). Sin ventana, en el navegador. Diseno: `diseno/ventana-rust.md`.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod instancia;
mod sitio;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod ventana;
#[cfg(windows)]
#[path = "windows.rs"]
mod ventana;

use nucleo::arranque::{self, Rutas};
use nucleo::servidor::Estado;
use nucleo::{instalar, registro, terminal};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// La version sale de `server.py`, para no escribirla en otro sitio.
const SERVIDOR_PY: &str = include_str!("../../../server.py");

fn version() -> &'static str {
    SERVIDOR_PY.lines().find_map(|l| l.strip_prefix("VERSION = \"")?.split('"').next()).unwrap_or("0")
}

/// La pagina y lo que pide, dentro del programa: un solo archivo, como el de Python.
fn incluido(nombre: &str) -> Option<&'static [u8]> {
    Some(match nombre {
        "index.html" => include_bytes!("../../../index.html"),
        "hoja.png" => include_bytes!("../../../hoja.png"),
        "logo.svg" => include_bytes!("../../../logo.svg"),
        "manifest.json" => include_bytes!("../../../manifest.json"),
        "inter.woff2" => include_bytes!("../../../inter.woff2"),
        _ => return None,
    })
}

fn main() {
    instalar::enganchar_consola();
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // «brota buscar …», «brota mcp»: la terminal, sin ventana
    if args.first().is_some_and(|a| terminal::es_orden(a)) {
        std::process::exit(terminal::main(&args, version()));
    }
    let ruta = args.iter().position(|a| a == "--ir").and_then(|i| args.get(i + 1)).filter(|r| r.starts_with("#/")).cloned().unwrap_or_default();
    if cfg!(windows) && en_windows(&args, &ruta) {
        return;
    }
    let rutas = arranque::rutas(nucleo::datos::sistema(), true, Path::new(""), |k| std::env::var_os(k));
    if cfg!(target_os = "linux") && args.iter().any(|a| a == "--cerrar") {
        if !instancia::decir(&rutas.datos, "cerrar") {
            instalar::cerrar(&rutas.datos);
        }
        instancia::esperar_cierre(&rutas.datos);
        return;
    }
    let puerto = match arranque::puerto(None, std::env::var("BROTA_PORT").ok().as_deref()) {
        Ok(p) => p,
        Err(e) => morir(&rutas.datos, &format!("BROTA_PORT no vale: {e}.")),
    };
    abrir(rutas, puerto, &ruta, cfg!(target_os = "linux") && args.iter().any(|a| a == TRAER));
}

/// Instalarse, desinstalarse o, desde la terminal, abrir la copia instalada. `true`: ya esta hecho.
fn en_windows(args: &[String], ruta: &str) -> bool {
    let (Ok(exe), Ok(local)) = (std::env::current_exe(), std::env::var("LOCALAPPDATA")) else { return false };
    let prueba = ["BROTA_SIN_INSTALAR", "BROTA_HOME"].iter().any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()));
    if !args.iter().any(|a| a == "--desinstalar") && instalar::igual(&exe, &instalar::orden_de_terminal(&local)) {
        let _ = terminal::arrancar_brota(ruta); // «brota» a secas: abre la app instalada, no se instala otra vez
        return true;
    }
    match instalar::decidir(cfg!(windows), args, &exe, &instalar::exe_destino(&local), prueba) {
        instalar::Accion::Desinstalar => instalar::desinstalar(),
        instalar::Accion::Instalar => {
            if let Err(e) = instalar::instalar(&exe, version()) {
                avisar(&format!("No he podido instalar Brota: {e}. Cierra las ventanas de Brota que tengas abiertas y vuelve a abrir este programa."));
            }
        }
        instalar::Accion::Normal => return false,
    }
    true
}

/// Repite el traspaso desde el navegador (`traspaso`), que solo se hace solo la primera vez.
const TRAER: &str = "--traer-del-navegador";

/// Solo Linux: alli la 3.8 se abria en el navegador, asi que lo que guarda la pagina esta en el. En Windows ya esta en la ventana.
/// La primera vez que hay datos de antes y ninguna ventana, se pide al navegador de la persona; nunca se leen sus archivos.
fn toca_traspaso(pedido: bool, datos: &Path) -> bool {
    let carpeta = datos.join("ventana");
    cfg!(target_os = "linux") && (pedido || carpeta.join("traspaso-pendiente").exists() || (!carpeta.exists() && datos.join("datos.json").exists()))
}

/// `estado`: el servidor de este programa, si esta en la direccion de siempre (lo guardado es de esa direccion y de ninguna otra).
fn traspaso(estado: Option<&Arc<Estado>>, datos: &Path, base: &str) -> Option<ventana::Llega> {
    let (carpeta, pendiente) = (datos.join("ventana"), datos.join("ventana/traspaso-pendiente"));
    let Some(e) = estado else {
        // esa direccion la tiene otro programa: queda para la proxima vez
        let _ = std::fs::create_dir_all(&carpeta).and_then(|()| std::fs::write(&pendiente, ""));
        return None;
    };
    let _ = std::fs::remove_file(&pendiente); // solo se intenta una vez sin que lo pidan
    let (clave, (hecho, llega)) = (nucleo::cuentas::token_hex(16), channel());
    *e.traspaso.lock().unwrap_or_else(|x| x.into_inner()) = Some(nucleo::traspaso::Espera { clave: clave.clone(), hecho });
    navegador(&format!("{base}api/traspaso?clave={clave}")).then_some(llega)
}

fn abrir(rutas: Rutas, puerto: u16, ruta: &str, traer: bool) {
    let t = Instant::now();
    let datos = rutas.datos.clone();
    if let Err(e) = std::fs::create_dir_all(&datos) {
        morir(&datos, &format!("Brota no puede usar su carpeta de datos ({}): {e}.", datos.display()));
    }
    // Uno solo por carpeta de datos: si ya hay uno, sale el suyo al frente y este se acaba
    let _unico = match instancia::unico(&datos, ruta) {
        instancia::Turno::Mio(x) => x,
        instancia::Turno::YaEnsenado => {
            if traer {
                avisar("Cierra antes Brota y repite la orden.");
            }
            return;
        }
        instancia::Turno::NoContesta => morir(&datos, "Brota ya está abierto, pero no contesta. Ciérralo y vuelve a abrirlo."),
    };
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("BROTA_HOME").is_none_or(|h| h.is_empty()) {
            if let Ok(yo) = std::env::current_exe() {
                instalar::enlazar_orden(&yo, &nucleo::agentes::casa());
            }
        }
        instancia::al_terminar(datos.clone()); // al cerrarlo (o la sesion) acaba de guardar antes de salir
    }
    let molde = sitio::Molde { rutas, programa: std::env::current_exe().ok().filter(|_| !cfg!(debug_assertions)), incluidos: incluido, version: version() };
    let mut sitio = molde.buscar(puerto).unwrap_or_else(|e| morir(&datos, &e));
    let traer = toca_traspaso(traer, &datos);
    if traer && sitio.estado.is_none() && sitio.dir.port() == puerto {
        // el otro Brota (el de Blackwell, por ejemplo) no sabe pedirlo: se hace en ::1, que para el navegador es la misma direccion
        if let Ok(Some(s)) = molde.en_seis(puerto) {
            sitio = s;
        }
    }
    let propio = sitio.estado.is_some();
    let base = format!("http://localhost:{}/", sitio.dir.port());
    molde.relevar(&sitio, puerto);
    let falta = match ventana::abrir(&base, ruta, &datos, t, || traer.then(|| traspaso(sitio.estado.as_ref().filter(|_| sitio.dir.port() == puerto), &datos, &base)).flatten()) {
        Ok(()) => salir(&datos), // ventana cerrada: se sale ya, para soltar el puerto
        Err(falta) => falta,
    };
    registro::registrar(&datos, "abrir la ventana", "OSError", &falta);
    let url = format!("{base}{ruta}");
    if !navegador(&url) {
        morir(&datos, &format!("{falta} Tampoco he encontrado un navegador para abrir Brota en {base}"));
    }
    avisar(&format!("{falta} Mientras tanto, Brota está abierto en tu navegador: {base}"));
    if !propio {
        // ya hay otro: este solo se queda un momento, por si el otro se estaba cerrando
        let plazo = if sitio::es_version(sitio.dir.port(), version()) { Duration::from_millis(1500) } else { sitio::RELEVO };
        if !sitio::relevado(plazo) {
            return;
        }
        navegador(&url);
    }
    instancia::escuchar(&datos, move |orden| match orden {
        instancia::Orden::Ensenar(r, _) => navegador(&format!("{base}{r}")),
        instancia::Orden::Recargar | instancia::Orden::Cerrar => true,
    });
    loop {
        std::thread::park();
    }
}

/// Cierra el programa ya, en cuanto acabe el guardado en curso.
pub fn salir(datos: &Path) -> ! {
    let (tx, rx) = channel();
    let d = datos.to_path_buf();
    std::thread::spawn(move || {
        let _cogido = nucleo::datos::Datos { raiz: d }.candado();
        let _ = tx.send(());
        std::thread::park();
    });
    let _ = rx.recv_timeout(Duration::from_secs(10));
    std::process::exit(0)
}

/// Lanza un programa aparte, sin esperarlo y sin dejarlo a medias en la lista de procesos.
fn lanzar(c: &mut Command) -> bool {
    #[cfg(target_os = "linux")]
    for v in ventana::SOLO_MIO.lock().unwrap_or_else(|x| x.into_inner()).iter() {
        c.env_remove(v);
    }
    match c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut h) => {
            std::thread::spawn(move || h.wait());
            true
        }
        Err(_) => false,
    }
}

/// Abre una direccion en el navegador de la persona. Solo http y https: nada que lance otro programa.
pub fn navegador(url: &str) -> bool {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return false;
    }
    if cfg!(windows) {
        return lanzar(Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]));
    }
    // `BROWSER`, como `webbrowser` de Python
    let elegido = std::env::var("BROWSER").ok().and_then(|b| b.split(':').next().filter(|x| !x.is_empty()).map(String::from));
    elegido.is_some_and(|b| lanzar(Command::new(b).arg(url))) || lanzar(Command::new("xdg-open").arg(url))
}

/// Un mensaje con palabras: en la terminal y, para quien abre Brota con el raton, en la pantalla.
fn avisar(texto: &str) {
    eprintln!("Brota: {texto}");
    #[cfg(windows)]
    ventana::mensaje(texto);
    #[cfg(not(windows))]
    lanzar(Command::new("notify-send").args(["--app-name=Brota", "--", "Brota", texto]));
}

fn morir(datos: &Path, texto: &str) -> ! {
    registro::registrar(datos, "abrir Brota", "OSError", texto);
    avisar(texto);
    std::process::exit(1)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_pagina_va_dentro_y_solo_se_abren_direcciones_web() {
        assert!(incluido("index.html").unwrap().starts_with(b"<!"));
        assert!(incluido("server.py").is_none());
        assert_ne!(version(), "0");
        for mala in ["file:///etc/passwd", "javascript:alert(1)", "-x", "ms-settings:", ""] {
            assert!(!navegador(mala));
        }
    }
}
