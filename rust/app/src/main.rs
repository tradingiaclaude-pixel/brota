//! Brota en Rust: lo que hace `app.py`. Arranca el servidor y ensena `index.html`, la pagina de siempre, en su propia ventana
//! (WebView2 en Windows, WebKitGTK en Linux). Sin ventana, en el navegador. Diseno: `diseno/ventana-rust.md`.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod instancia;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod ventana;
#[cfg(windows)]
#[path = "windows.rs"]
mod ventana;

use nucleo::arranque::{self, Arranque, Rutas};
use nucleo::servidor::Estado;
use nucleo::{instalar, registro, terminal};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Sender};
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
fn traspaso(pedido: bool, estado: Option<&Arc<Estado>>, datos: &Path, base: &str) -> Option<ventana::Llega> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let (carpeta, pendiente) = (datos.join("ventana"), datos.join("ventana/traspaso-pendiente"));
    if !(pedido || pendiente.exists() || (!carpeta.exists() && datos.join("datos.json").exists())) {
        return None;
    }
    let Some(e) = estado else {
        // el puerto lo tiene otro Brota, que no sabe hacer esto: queda para la proxima vez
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
    let (tx, rx) = channel();
    std::thread::spawn(move || coger_puerto(rutas, puerto, tx));
    let propio = match rx.recv() {
        Ok(Ok(e)) => e,
        Ok(Err(e)) => morir(&datos, &e),
        Err(_) => morir(&datos, "Brota no ha podido arrancar. Vuelve a abrirlo."),
    };
    let base = format!("http://localhost:{puerto}/");
    let falta = match ventana::abrir(&base, ruta, &datos, t, || traspaso(traer, propio.as_ref(), &datos, &base)) {
        Ok(()) => salir(&datos), // ventana cerrada: se sale ya, para soltar el puerto
        Err(falta) => falta,
    };
    registro::registrar(&datos, "abrir la ventana", "OSError", &falta);
    if !navegador(&format!("{base}{ruta}")) {
        morir(&datos, &format!("{falta} Tampoco he encontrado un navegador para abrir Brota en {base}"));
    }
    avisar(&format!("{falta} Mientras tanto, Brota está abierto en tu navegador: {base}"));
    instancia::escuchar(&datos, move |orden| match orden {
        instancia::Orden::Ensenar(r, _) => navegador(&format!("{base}{r}")),
        instancia::Orden::Cerrar => true,
    });
    loop {
        std::thread::park();
    }
}

/// Mientras Brota viva: si el puerto lo tiene otro Brota (el que abre Blackwell, sin ventana), la ventana usa ese desde el
/// principio, y aqui se sigue intentando para no quedarse sin servidor cuando se cierre.
fn coger_puerto(rutas: Rutas, puerto: u16, tx: Sender<Result<Option<Arc<Estado>>, String>>) {
    let (datos, t) = (rutas.datos.clone(), Instant::now());
    let programa = std::env::current_exe().ok().filter(|_| !cfg!(debug_assertions));
    let mut rutas = Some(rutas);
    let (mut usando_otro, mut ocupado) = (false, true);
    loop {
        match TcpListener::bind(("127.0.0.1", puerto)) {
            Ok(x) => {
                drop(x);
                let Some(r) = rutas.take() else { return };
                let copia = Rutas { datos: r.datos.clone(), nota: r.nota.clone(), viejo: r.viejo.clone() };
                let a = Arranque { programa: programa.clone(), rutas: r, web: PathBuf::new(), incluidos: Some(incluido), version: version().into(), puerto, red: ("0.0.0.0".into(), arranque::PUERTO_RED) };
                match arranque::arrancar(a) {
                    Ok((_servidor, estado)) => {
                        if cfg!(target_os = "linux") {
                            instalar::apuntar_pid(&datos);
                        }
                        let _ = tx.send(Ok(Some(estado)));
                        loop {
                            std::thread::park(); // el servidor vive lo que el programa
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::AddrInUse => rutas = Some(copia), // otro se ha adelantado
                    Err(e) => {
                        let _ = tx.send(Err(format!("Brota no ha podido arrancar con su carpeta de datos ({}): {e}.", datos.display())));
                        return;
                    }
                }
            }
            Err(e) => ocupado = e.kind() == ErrorKind::AddrInUse, // Windows da a veces «sin permiso» cuando lo tiene otro
        }
        if !usando_otro {
            usando_otro = hay_brota(puerto);
            if usando_otro {
                let _ = tx.send(Ok(None));
            } else if t.elapsed() > Duration::from_secs(10) {
                let que = if ocupado { "Otro programa está usando" } else { "Este ordenador no deja usar" };
                let _ = tx.send(Err(format!("{que} el puerto {puerto}, el que necesita Brota. Cierra ese programa, o reinicia el ordenador, y vuelve a abrir Brota.")));
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(if usando_otro { 1000 } else { 100 }));
    }
}

/// ¿Contesta en ese puerto un Brota? Sin proxy.
fn hay_brota(puerto: u16) -> bool {
    let dir = SocketAddr::from(([127, 0, 0, 1], puerto));
    TcpStream::connect_timeout(&dir, Duration::from_millis(200)).is_ok()
        && ureq::AgentBuilder::new().try_proxy_from_env(false).redirects(0).build().get(&format!("http://{dir}/api/config")).timeout(Duration::from_secs(3)).call().is_ok_and(|r| {
            let mut t = String::new();
            let _ = std::io::Read::read_to_string(&mut std::io::Read::take(r.into_reader(), 1 << 16), &mut t);
            serde_json::from_str::<serde_json::Value>(&t).is_ok_and(|d| d.get("version").is_some() && d.get("guest").is_some())
        })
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

    #[test]
    fn un_programa_que_no_es_brota_no_pasa_por_brota() {
        let x = TcpListener::bind("127.0.0.1:0").unwrap();
        let p = x.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for c in x.incoming().flatten() {
                let _ = std::io::Write::write_all(&mut { c }, b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
            }
        });
        assert!(!hay_brota(p));
    }
}
