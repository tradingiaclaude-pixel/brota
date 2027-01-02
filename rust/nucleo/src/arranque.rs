//! Arranque de Brota en Rust (T23 F1): las mismas reglas que `server.py` para la carpeta de datos, la nota, el puerto,
//! donde se escucha y el mantenimiento en segundo plano. Las rutas se calculan aparte, sin tocar el disco, para poder probarlas.
use crate::datos::{self, Datos};
use crate::servidor::{escuchar, ip_de_red, Estado, Servidor};
use crate::{cuentas, utiles, web, ytdlp};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `PORT` y `RED_PORT` de `server.py`.
pub const PUERTO: u16 = 8090;
pub const PUERTO_RED: u16 = 8093;

#[derive(Debug, Clone, PartialEq)]
pub struct Rutas {
    /// `HOME`: donde van los datos.
    pub datos: PathBuf,
    /// `NOTA`: la nota de Obsidian.
    pub nota: PathBuf,
    /// `VIEJO`: datos de la version de desarrollo que el programa instalado se lleva la primera vez.
    pub viejo: Option<PathBuf>,
}

/// Las rutas de `server.py`. `codigo` es la carpeta de `index.html`; solo el programa `instalado` y sin `BROTA_HOME`
/// usa archivos de la persona fuera de su carpeta de datos.
pub fn rutas(sistema: &str, instalado: bool, codigo: &Path, var: impl Fn(&str) -> Option<OsString>) -> Rutas {
    let forzada = var("BROTA_HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
    let real = instalado && forzada.is_none();
    let datos = forzada.unwrap_or_else(|| if instalado { datos::carpeta_datos_en(sistema, &var) } else { codigo.to_path_buf() });
    // `os.path.expanduser("~")`
    let casa = var(if sistema == "windows" { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let carpeta_nota = if real { casa.join("Documents/Nexo - Memoria/01 Notas") } else { datos.join("nota") };
    Rutas { nota: carpeta_nota.join("Brota - lo que veo y me gusta.md"), viejo: real.then(|| casa.join("Documents/Brota/datos.json")), datos }
}

/// El puerto: el argumento manda; si no, `BROTA_PORT`; si no, 8090. Un `BROTA_PORT` que no es un numero es un error
/// aunque haya argumento, como en Python.
pub fn puerto(argumento: Option<&str>, brota_port: Option<&str>) -> Result<u16, String> {
    let numero = |s: &str| s.trim().parse::<u16>().map_err(|_| format!("puerto no válido: {s}"));
    let de_fabrica = match brota_port.filter(|s| !s.is_empty()) {
        Some(s) => numero(s)?,
        None => PUERTO,
    };
    argumento.map_or(Ok(de_fabrica), numero)
}

fn direccion(abierta: Option<&Servidor>) -> String {
    abierta.map_or_else(String::new, |x| format!("http://{}:{}/", ip_de_red().unwrap_or_else(|| "127.0.0.1".into()), x.puerto))
}

/// La puerta a la red de casa (`lan(on)`).
struct Red {
    direccion: String,
    puerto: u16,
    abierta: Mutex<Option<Servidor>>,
}

impl Red {
    fn poner(&self, estado: &Arc<Estado>, on: bool) -> std::io::Result<String> {
        let mut s = self.abierta.lock().unwrap_or_else(|x| x.into_inner());
        if on && s.is_none() {
            *s = Some(escuchar(estado.clone(), &format!("{}:{}", self.direccion, self.puerto))?);
        } else if !on {
            if let Some(x) = s.take() {
                x.cerrar();
            }
        }
        Ok(direccion(s.as_ref()))
    }

    fn direccion(&self) -> String {
        direccion(self.abierta.lock().unwrap_or_else(|x| x.into_inner()).as_ref())
    }
}

pub struct Arranque {
    /// El programa instalado, que «Buscar actualizaciones» cambia por el nuevo. `None`: abierto desde el codigo.
    pub programa: Option<PathBuf>,
    pub rutas: Rutas,
    /// Carpeta de `index.html`.
    pub web: PathBuf,
    /// Los archivos de la pagina dentro del programa: entonces `web` no se usa.
    #[allow(clippy::type_complexity)]
    pub incluidos: Option<fn(&str) -> Option<&'static [u8]>>,
    pub version: String,
    /// 127.0.0.1 o ::1: los dos son solo este ordenador.
    pub ip: std::net::IpAddr,
    pub puerto: u16,
    /// Donde se abre la red de casa si esta encendida: fuera de las pruebas, `("0.0.0.0", PUERTO_RED)`.
    pub red: (String, u16),
}

/// `make_server`: prepara la carpeta de datos, escucha solo en este ordenador, reabre la red de casa si se quedo
/// encendida y deja en segundo plano el mantenimiento y la descarga de yt-dlp.
pub fn arrancar(a: Arranque) -> std::io::Result<(Servidor, Arc<Estado>)> {
    let t = std::time::Instant::now();
    let d = Datos::en(&a.rutas.datos)?;
    if let Some(viejo) = a.rutas.viejo.as_deref() {
        let nuevo = d.ruta("datos.json");
        if !nuevo.exists() && viejo.exists() {
            std::fs::copy(viejo, nuevo)?; // la primera vez, el programa instalado se lleva los datos de desarrollo
        }
    }
    let mut estado = Estado::nuevo(d, &a.version).con_web(a.web).con_red();
    estado.nota = a.rutas.nota;
    estado.incluidos = a.incluidos;
    estado.act.programa = a.programa;
    let red = Arc::new(Red { direccion: a.red.0, puerto: a.red.1, abierta: Mutex::new(None) });
    let puerta = red.clone();
    estado.direccion_red = Box::new(move || puerta.direccion());
    let estado = Arc::new_cyclic(|debil| {
        let (red, debil) = (red.clone(), debil.clone());
        estado.poner_red = Box::new(move |on| debil.upgrade().map_or_else(|| Ok(String::new()), |e| red.poner(&e, on)));
        estado
    });
    let servidor = escuchar(estado.clone(), &std::net::SocketAddr::new(a.ip, a.puerto).to_string())?;
    if web::verdad(estado.cfg().get("red")) {
        let _ = (estado.poner_red)(true); // otro Brota ya tiene la red abierta: se sigue sin ella
    }
    mantener(estado.clone());
    crate::registro::fase(&estado.datos.raiz, "servidor_listo", t.elapsed().as_millis(), "");
    Ok((servidor, estado))
}

/// Los hilos de fondo: la auditoria vieja se borra al cambiar el dia y yt-dlp se intenta bajar una vez al dia.
fn mantener(estado: Arc<Estado>) {
    let d = estado.datos.clone();
    std::thread::spawn(move || {
        crate::actualizar::limpiar(&std::env::temp_dir(), std::time::SystemTime::now());
        let mut hoy = String::new();
        loop {
            if hoy != datos::hoy() {
                hoy = datos::hoy();
                cuentas::al_arrancar(&d);
            }
            std::thread::sleep(Duration::from_secs(300));
        }
    });
    std::thread::spawn(move || loop {
        let d = &estado.datos;
        if utiles::ytdlp_descarga_permitida(d) && ytdlp::buscar(None, &d.raiz, cfg!(windows), |p| p.exists()).is_none() {
            (estado.bajar_ytdlp)();
        }
        std::thread::sleep(Duration::from_secs(86_400));
    });
}
