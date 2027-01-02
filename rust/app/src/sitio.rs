//! En que puerto sale Brota (`buscar_sitio` y `relevo` de `app.py`; diseno: `diseno/abrir-siempre.md`). Antes de esperar, mira quien
//! tiene el puerto: otro Brota se ensena tal cual, y con uno colgado u otro programa se abre en otro puerto, siempre el mismo.
//! Todo escucha solo en este ordenador: 127.0.0.1 o ::1.
use nucleo::arranque::{self, Arranque, Rutas};
use nucleo::{instalar, registro, servidor};
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const AQUI: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const AQUI6: IpAddr = IpAddr::V6(Ipv6Addr::LOCALHOST);
/// Lo que puede tardar en cerrarse un Brota que se esta actualizando.
pub const RELEVO: Duration = Duration::from_secs(15);
const PASO: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq)]
pub enum Quien {
    Brota(String),
    Otro,
    /// Acepta la llamada y no contesta.
    Mudo,
    /// No hay nadie, o se esta cerrando.
    Nadie,
}

pub struct Sitio {
    /// El servidor de este programa. `None`: la pagina la sirve otro Brota.
    pub estado: Option<Arc<servidor::Estado>>,
    pub dir: SocketAddr,
}

/// Con que arrancar el servidor, las veces que haga falta.
pub struct Molde {
    pub rutas: Rutas,
    pub programa: Option<PathBuf>,
    pub incluidos: fn(&str) -> Option<&'static [u8]>,
    pub version: &'static str,
}

/// Este programa ha cogido el puerto que tenia otro Brota.
static RELEVADO: AtomicBool = AtomicBool::new(false);

pub fn quien(dir: SocketAddr, espera: Duration) -> Quien {
    // directo: ni proxy ni seguir a donde mande otro programa
    let agente = ureq::AgentBuilder::new().try_proxy_from_env(false).redirects(0).timeout_connect(espera).timeout(espera).build();
    let r = match agente.get(&format!("http://{dir}/api/config")).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(..)) => return Quien::Otro,
        Err(ureq::Error::Transport(t)) => {
            let io = std::error::Error::source(&t).and_then(|e| e.downcast_ref::<std::io::Error>()).map(std::io::Error::kind);
            return match (io, t.kind()) {
                (Some(ErrorKind::TimedOut | ErrorKind::WouldBlock), _) => Quien::Mudo,
                (_, ureq::ErrorKind::ConnectionFailed | ureq::ErrorKind::Io) => Quien::Nadie,
                _ => Quien::Otro,
            };
        }
    };
    let mut t = Vec::new();
    match std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 1 << 20), &mut t).map_err(|e| e.kind()) {
        Err(ErrorKind::TimedOut | ErrorKind::WouldBlock) => return Quien::Mudo,
        Err(_) => return Quien::Nadie,
        Ok(_) => {}
    }
    let d: serde_json::Value = serde_json::from_slice(&t).unwrap_or_default();
    match d.get("version").and_then(|v| v.as_str()).filter(|_| d.get("guest").is_some()) {
        Some(v) => Quien::Brota(v.into()),
        None => Quien::Otro,
    }
}

impl Molde {
    /// El servidor en esa direccion. `Ok(None)`: no se puede coger. `Err`: no es cosa del puerto, asi que otro no lo arregla.
    fn coger(&self, dir: SocketAddr) -> Result<Option<(Arc<servidor::Estado>, SocketAddr)>, String> {
        if TcpListener::bind(dir).is_err() {
            return Ok(None);
        }
        let rutas = self.rutas.clone();
        let datos = rutas.datos.clone();
        let a = Arranque { programa: self.programa.clone(), rutas, web: PathBuf::new(), incluidos: Some(self.incluidos), version: self.version.into(), ip: dir.ip(), puerto: dir.port(), red: ("0.0.0.0".into(), arranque::PUERTO_RED) };
        match arranque::arrancar(a) {
            Ok((servidor, estado)) => {
                if cfg!(target_os = "linux") {
                    instalar::apuntar_pid(&datos);
                }
                let dir = SocketAddr::new(dir.ip(), servidor.puerto);
                std::mem::forget(servidor); // vive lo que el programa
                Ok(Some((estado, dir)))
            }
            Err(e) if e.kind() == ErrorKind::AddrInUse => Ok(None), // otro se ha adelantado
            Err(e) => Err(format!("Brota no ha podido arrancar con su carpeta de datos ({}): {e}.", datos.display())),
        }
    }

    /// Un servidor propio, o el de otro Brota que ya se puede usar. Nunca espera mas de unos 5 s.
    pub fn buscar(&self, puerto: u16) -> Result<Sitio, String> {
        let dir = SocketAddr::new(AQUI, puerto);
        let propio = |(estado, dir)| Sitio { estado: Some(estado), dir };
        let (mut otra, mut nadie, mut mudo, mut ajeno) = (0, 0, 0, 0);
        loop {
            if let Some(x) = self.coger(dir)? {
                return Ok(propio(x));
            }
            let (veces, tope) = match quien(dir, Duration::from_millis(1500)) {
                Quien::Brota(v) if v == self.version => return Ok(Sitio { estado: None, dir }),
                Quien::Brota(_) => {
                    otra += 1;
                    if otra >= 12 {
                        return Ok(Sitio { estado: None, dir }); // otra version que no se cierra en 3 s: los datos son los mismos
                    }
                    (0, 1)
                }
                Quien::Nadie => {
                    nadie += 1;
                    if nadie >= 3 && cfg!(target_os = "linux") {
                        // nadie contesta y no deja cogerlo: la 3.8.4, al cerrarse, lo deja asi un minuto. localhost tambien es ::1
                        if let Some(s) = self.en_seis(puerto)? {
                            return Ok(s);
                        }
                    }
                    (nadie, 20)
                }
                Quien::Mudo => {
                    mudo += 1;
                    (mudo, 2)
                }
                Quien::Otro => {
                    ajeno += 1;
                    (ajeno, 4)
                }
            };
            if veces >= tope {
                break;
            }
            std::thread::sleep(PASO);
        }
        // siempre los mismos, para que la pagina encuentre lo que guardo en ellos
        let lejos = if puerto < 55000 { puerto + 10000 } else { puerto - 10000 };
        for p in lejos..lejos + 5 {
            let dir = SocketAddr::new(AQUI, p);
            if let Some(x) = self.coger(dir)? {
                return Ok(propio(x));
            }
            if quien(dir, Duration::from_millis(500)) == Quien::Brota(self.version.into()) {
                return Ok(Sitio { estado: None, dir });
            }
        }
        self.coger(SocketAddr::new(AQUI, 0))?.map(propio).ok_or_else(|| "Este ordenador no deja a Brota abrir ningún puerto. Reinicia el ordenador y vuelve a abrir Brota.".into())
    }

    /// El mismo puerto en ::1: la misma direccion para la pagina (`localhost`), aunque 127.0.0.1 lo tenga otro.
    pub fn en_seis(&self, puerto: u16) -> Result<Option<Sitio>, String> {
        let dir = SocketAddr::new(AQUI6, puerto);
        if let Some((estado, dir)) = self.coger(dir)? {
            return Ok(Some(Sitio { estado: Some(estado), dir }));
        }
        Ok((quien(dir, Duration::from_millis(500)) == Quien::Brota(self.version.into())).then_some(Sitio { estado: None, dir }))
    }

    /// Mientras Brota viva: si el que tiene el puerto lo suelta, lo coge este, y ninguna pagina se queda sin servidor.
    pub fn relevar(self, sitio: &Sitio, puerto: u16) {
        let normal = SocketAddr::new(AQUI, puerto);
        let (estado, dir) = (sitio.estado.clone(), sitio.dir);
        if estado.is_some() && dir == normal {
            return;
        }
        std::thread::spawn(move || {
            let t = Instant::now();
            if let Some(e) = estado {
                // ahi buscan a Brota la terminal y los demas: se coge tambien en cuanto quede libre
                loop {
                    if let Ok(s) = servidor::escuchar(e.clone(), &normal.to_string()) {
                        return std::mem::forget(s);
                    }
                    std::thread::sleep(PASO);
                }
            }
            loop {
                match self.coger(dir) {
                    Ok(Some(_)) => break,
                    Ok(None) => std::thread::sleep(PASO),
                    Err(e) => return registro::registrar(&self.rutas.datos, "relevar a otro Brota", "OSError", &e),
                }
            }
            RELEVADO.store(true, Ordering::Relaxed);
            // recien abierta: pudo cargar a medias, o con la version vieja. La ventana puede no estar lista todavia
            while t.elapsed() < RELEVO && !crate::instancia::decir(&self.rutas.datos, "recargar") {
                std::thread::sleep(PASO);
            }
        });
    }
}

/// ¿Hay en ese puerto un Brota de esta version?
pub fn es_version(puerto: u16, version: &str) -> bool {
    [AQUI, AQUI6].into_iter().any(|ip| quien(SocketAddr::new(ip, puerto), Duration::from_millis(1500)) == Quien::Brota(version.into()))
}

/// Espera a que este programa coja el puerto del otro.
pub fn relevado(plazo: Duration) -> bool {
    let t = Instant::now();
    while !RELEVADO.load(Ordering::Relaxed) && t.elapsed() < plazo {
        std::thread::sleep(Duration::from_millis(50));
    }
    RELEVADO.load(Ordering::Relaxed)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::{Read, Write};

    fn contesta(con: Option<&'static str>) -> SocketAddr {
        let x = TcpListener::bind((AQUI, 0)).unwrap();
        let dir = x.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut abiertas = Vec::new();
            for mut c in x.incoming().flatten() {
                if let Some(t) = con {
                    let _ = c.read(&mut [0; 2048]);
                    let _ = c.write_all(t.as_bytes());
                } else {
                    abiertas.push(c);
                }
            }
        });
        dir
    }

    #[test]
    fn distingue_a_brota_de_lo_demas() {
        let q = |con| quien(contesta(con), Duration::from_millis(400));
        assert_eq!(q(Some("HTTP/1.1 200 OK\r\nContent-Length: 32\r\n\r\n{\"version\":\"3.8.4\",\"guest\":false}")), Quien::Otro, "cortado no es JSON");
        assert_eq!(q(Some("HTTP/1.1 200 OK\r\nContent-Length: 33\r\n\r\n{\"version\":\"3.8.4\",\"guest\":false}")), Quien::Brota("3.8.4".into()));
        assert_eq!(q(Some("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")), Quien::Otro);
        assert_eq!(q(Some("HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n")), Quien::Otro);
        assert_eq!(q(Some("HTTP/1.1 302 Ve\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n")), Quien::Otro);
        assert_eq!(q(Some("SSH-2.0-nada\r\n")), Quien::Otro);
        assert_eq!(q(None), Quien::Mudo);
        #[cfg(target_os = "linux")] // en Windows, un puerto cerrado tarda en decirlo
        {
            let libre = TcpListener::bind((AQUI, 0)).unwrap().local_addr().unwrap();
            assert_eq!(quien(libre, Duration::from_millis(400)), Quien::Nadie);
        }
    }
}
