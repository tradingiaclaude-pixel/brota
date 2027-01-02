//! Un solo Brota por carpeta de datos. El primero coge `ventana.lock`, que el sistema suelta solo aunque el programa se corte.
//! El segundo le pide que se ponga al frente y se acaba. En Linux se lo pide por un socket que solo puede abrir la misma
//! persona; en Windows, con un mensaje a su ventana.
use std::fs::{File, TryLockError};
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub enum Turno {
    /// Es el primero. Mientras viva el archivo, nadie mas lo es.
    Mio(Option<File>),
    YaEnsenado,
    NoContesta,
}

/// Lo que puede pedir otro Brota. Nada mas: ni direcciones de fuera, ni archivos.
#[derive(Debug, PartialEq)]
#[cfg_attr(windows, allow(dead_code))]
pub enum Orden {
    /// La pagina (`#/…`, o vacia para dejarlo donde esta) y el permiso del escritorio para ponerse al frente.
    Ensenar(String, String),
    /// Otra vez la pagina: el servidor que tenia se ha cerrado y ya hay otro (`sitio`).
    Recargar,
    Cerrar,
}

/// Nombre corto y fijo para esta carpeta de datos.
pub fn nombre(datos: &Path) -> String {
    let entera = datos.canonicalize().unwrap_or_else(|_| datos.to_path_buf());
    // FNV-1a: solo distingue carpetas, no protege nada
    let h = entera.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("brota-{h:016x}")
}

fn candado(datos: &Path) -> std::io::Result<File> {
    File::options().read(true).write(true).create(true).truncate(false).open(datos.join("ventana.lock"))
}

pub fn unico(datos: &Path, ruta: &str) -> Turno {
    let Ok(f) = candado(datos) else { return Turno::Mio(None) }; // sin poder apuntarlo, se abre igual
    let t = Instant::now();
    loop {
        match f.try_lock() {
            Ok(()) => return Turno::Mio(Some(f)),
            Err(TryLockError::Error(_)) => return Turno::Mio(None), // un sistema sin bloqueos de archivo
            // el otro se esta abriendo (aun no escucha) o cerrando (suelta el candado enseguida)
            Err(TryLockError::WouldBlock) if decir(datos, &format!("ver {ruta}")) => return Turno::YaEnsenado,
            Err(TryLockError::WouldBlock) if t.elapsed() > Duration::from_secs(20) => return Turno::NoContesta,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Tras «--cerrar»: hasta que el otro acabe, para poder abrirlo otra vez enseguida.
pub fn esperar_cierre(datos: &Path) {
    let Ok(f) = candado(datos) else { return };
    let t = Instant::now();
    while matches!(f.try_lock(), Err(TryLockError::WouldBlock)) && t.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// «ver #/watch/…» o «cerrar». Cualquier otra cosa no es nada.
pub fn leer(texto: &str) -> Option<Orden> {
    let mut lineas = texto.lines();
    let orden = lineas.next()?;
    if orden == "cerrar" {
        return Some(Orden::Cerrar);
    }
    if orden == "recargar" {
        return Some(Orden::Recargar);
    }
    let ruta = orden.strip_prefix("ver ")?;
    let bien = |t: &str| t.len() <= 300 && !t.chars().any(char::is_control);
    let permiso = lineas.next().filter(|p| bien(p)).unwrap_or("");
    ((ruta.is_empty() || ruta.starts_with("#/")) && bien(ruta)).then(|| Orden::Ensenar(ruta.into(), permiso.into()))
}

#[cfg(windows)]
pub fn decir(datos: &Path, orden: &str) -> bool {
    crate::ventana::decir(&nombre(datos), orden)
}

/// En Windows escucha la propia ventana.
#[cfg(windows)]
pub fn escuchar(_: &Path, _: impl Fn(Orden) -> bool + Send + 'static) {}

#[cfg(unix)]
fn enchufe(datos: &Path) -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()) {
        Some(d) => d.join(format!("{}.sock", nombre(datos))),
        None => datos.join("ventana.sock"),
    }
}

#[cfg(unix)]
pub fn decir(datos: &Path, orden: &str) -> bool {
    use std::io::{Read, Write};
    let Ok(mut c) = std::os::unix::net::UnixStream::connect(enchufe(datos)) else { return false };
    let permiso = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"].iter().find_map(|v| std::env::var(v).ok()).unwrap_or_default();
    let _ = c.set_read_timeout(Some(Duration::from_secs(3)));
    let mut ok = [0; 2];
    c.write_all(format!("{orden}\n{permiso}\n").as_bytes()).is_ok() && c.shutdown(std::net::Shutdown::Write).is_ok() && c.read_exact(&mut ok).is_ok() && &ok == b"ok"
}

/// Atiende a los demas Brota hasta el final. `hacer` dice si ha podido.
#[cfg(unix)]
pub fn escuchar(datos: &Path, hacer: impl Fn(Orden) -> bool + Send + 'static) {
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    let (ruta, datos) = (enchufe(datos), datos.to_path_buf());
    let _ = std::fs::remove_file(&ruta); // de uno que se corto: el candado dice que ya no esta
    let Ok(oido) = std::os::unix::net::UnixListener::bind(&ruta) else {
        return nucleo::registro::registrar(&datos, "escuchar a otro Brota", "OSError", "no se puede crear el socket");
    };
    let _ = std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o600));
    std::thread::spawn(move || {
        for mut c in oido.incoming().flatten() {
            let _ = c.set_read_timeout(Some(Duration::from_secs(1)));
            let mut t = String::new();
            let _ = (&mut c).take(700).read_to_string(&mut t);
            let Some(orden) = leer(&t) else { continue };
            let cerrar = orden == Orden::Cerrar;
            if cerrar || hacer(orden) {
                let _ = c.write_all(b"ok");
            }
            if cerrar {
                let _ = std::fs::remove_file(&ruta);
                crate::salir(&datos);
            }
        }
    });
}

/// Ctrl+C, `kill` o el fin de la sesion: se acaba de guardar y se sale.
#[cfg(target_os = "linux")]
pub fn al_terminar(datos: PathBuf) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static PEDIDO: AtomicBool = AtomicBool::new(false);
    extern "C" fn apuntar(_: i32) {
        PEDIDO.store(true, Ordering::Relaxed);
    }
    extern "C" {
        fn signal(senal: i32, hacer: extern "C" fn(i32)) -> usize;
    }
    for s in [1, 2, 15] {
        // SAFETY: `apuntar` solo escribe un atomico, lo unico que se puede hacer dentro de una senal
        unsafe { signal(s, apuntar) };
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(100));
        if PEDIDO.load(Ordering::Relaxed) {
            crate::salir(&datos);
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_entiende_ver_una_pagina_de_brota_y_cerrar() {
        assert_eq!(leer("ver #/watch/abc\nficha\n"), Some(Orden::Ensenar("#/watch/abc".into(), "ficha".into())));
        assert_eq!(leer("ver \n\n"), Some(Orden::Ensenar(String::new(), String::new())));
        assert_eq!(leer("cerrar\n"), Some(Orden::Cerrar));
        assert_eq!(leer("recargar\n"), Some(Orden::Recargar));
        for malo in ["", "ver", "ver https://malo.example/", "ver javascript:x", "ver #/a\u{1b}[31m", "borrar"] {
            assert_eq!(leer(malo), None, "{malo:?}");
        }
        assert_eq!(leer(&format!("ver #/{}", "a".repeat(400))), None);
    }

    #[cfg(unix)]
    #[test]
    fn el_segundo_ensena_al_primero_y_al_cerrarse_otro_coge_el_sitio() {
        let t = tempfile::tempdir().unwrap();
        let Turno::Mio(Some(primero)) = unico(t.path(), "") else { panic!("el primero siempre es el primero") };
        let (tx, rx) = std::sync::mpsc::channel();
        escuchar(t.path(), move |o| tx.send(o).is_ok());
        assert!(matches!(unico(t.path(), "#/channel/x"), Turno::YaEnsenado));
        assert!(matches!(rx.recv().unwrap(), Orden::Ensenar(r, _) if r == "#/channel/x"));
        drop(primero);
        assert!(matches!(unico(t.path(), ""), Turno::Mio(Some(_))));
        let _ = std::fs::remove_file(enchufe(t.path()));
    }
}
