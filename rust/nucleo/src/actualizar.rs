//! «Buscar actualizaciones» (`act_*` de `server.py`): pregunta a GitHub por la ultima version, baja el archivo de este
//! sistema, comprueba su sha256 dos veces (al bajarlo y justo antes de usarlo) y lo instala.
//!
//! Solo el dueno, desde este ordenador. La pagina no manda ni direcciones ni nombres: salen de una lista cerrada y de la
//! API de la version, y cada salto de la descarga se comprueba. Android no esta aqui: su app sigue siendo la de Python.
use crate::canales::Tarea;
use crate::cuentas::Error;
use crate::servidor::{json_con, same_site, vacio, Estado, Peticion, Respuesta};
use crate::utiles::py_str;
use crate::web::verdad;
use crate::{registro, ytdlp};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const ACT_API: &str = "https://api.github.com/repos/tradingiaclaude-pixel/brota/releases/latest";
const ACT_BAJADAS: &str = "https://github.com/tradingiaclaude-pixel/brota/releases/download/";
const ACT_HOSTS: [&str; 4] = ["github.com", "api.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
const ACT_MAX: u64 = 200 << 20;
const AGENTE: &str = "Brota-Updater/1"; // sin nombre de equipo ni de persona

/// Como root: copia el .deb a su propia carpeta y comprueba el sha256 AHI; desde la carpeta del usuario podria cambiarse a mitad.
const GUION_DEB: &str = "set -e; d=$(mktemp -d /var/tmp/brota-act.XXXXXX); trap 'rm -rf \"$d\"' EXIT; install -m 0600 \"$1\" \"$d/b.deb\"; \
                         echo \"$2  $d/b.deb\" | sha256sum -c --status; apt-get install -y \"$d/b.deb\"";

type Abrir = dyn Fn(&str) -> Result<Box<dyn Read>, &'static str> + Send + Sync;
type Lanzar = dyn Fn(&Path, &[&str], Option<&Path>) -> std::io::Result<()> + Send + Sync;
type Correr = dyn Fn(&str, &[&str]) -> bool + Send + Sync;

/// Lo que toca el sistema; se cambia en las pruebas: nada se baja, se abre ni se instala de verdad.
pub struct Manos {
    /// Abre una direccion ya comprobada y la da para leerla.
    pub abrir: Box<Abrir>,
    /// Abre un programa suelto: programa, argumentos y carpeta.
    pub lanzar: Box<Lanzar>,
    /// Ejecuta una orden y espera; `true` si acaba bien.
    pub correr: Box<Correr>,
    /// Esta este programa en el PATH.
    pub hay: Box<dyn Fn(&str) -> bool + Send + Sync>,
    /// Cierra este Brota: el nuevo ya esta en marcha.
    pub salir: Box<dyn Fn() + Send + Sync>,
}

impl Default for Manos {
    fn default() -> Manos {
        Manos { abrir: Box::new(abrir_real), lanzar: Box::new(lanzar_real), correr: Box::new(correr_real), hay: Box::new(hay_real), salir: Box::new(salir_real) }
    }
}

/// Como va la actualizacion (`ACT`) y lo ultimo que dijo GitHub (`ACT_CACHE`).
#[derive(Default)]
pub struct Marcha {
    /// El programa instalado que se cambia por el nuevo. `None`: Brota abierto desde el codigo, se baja a mano.
    pub programa: Option<PathBuf>,
    pub manos: Manos,
    estado: Mutex<Avance>,
    ocupado: AtomicBool,
    cache: Mutex<Option<(i64, Info)>>,
}

#[derive(Clone)]
struct Avance {
    estado: &'static str,
    causa: &'static str,
    pct: u64,
}

impl Default for Avance {
    fn default() -> Avance {
        Avance { estado: "libre", causa: "", pct: 0 }
    }
}

impl Marcha {
    fn poner(&self, estado: &'static str, causa: &'static str, pct: u64) {
        *self.estado.lock().unwrap_or_else(|x| x.into_inner()) = Avance { estado, causa, pct };
    }

    fn json(&self) -> Value {
        let a = self.estado.lock().unwrap_or_else(|x| x.into_inner()).clone();
        json!({"estado": a.estado, "causa": a.causa, "pct": a.pct})
    }
}

/// El archivo de la version nueva: su direccion y su huella no salen de aqui.
#[derive(Clone)]
struct Archivo {
    nombre: &'static str,
    sha: String,
    tam: u64,
    url: String,
}

#[derive(Clone)]
struct Info {
    publico: Value,
    archivo: Option<Archivo>,
}

/// «v3.7.4» o «3.7.4» -> (3, 7, 4); cualquier otra cosa, `None`.
pub fn act_version(s: &str) -> Option<(u32, u32, u32)> {
    let r = s.strip_prefix('v').unwrap_or(s);
    let p: Vec<&str> = r.split('.').collect();
    if p.len() != 3 || p.iter().any(|x| x.is_empty() || x.len() > 3 || !x.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some((p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?))
}

/// Para comparar: la serie nueva (v1.x.y, la app en Rust) va POR DELANTE de cualquier 3.x.
pub fn act_orden(v: (u32, u32, u32)) -> (u32, u32, u32, u32) {
    (if v.0 == 1 { 2 } else { 1 }, v.0, v.1, v.2)
}

/// El sha256 de un `digest` de GitHub, si tiene su forma exacta.
fn huella(digest: &str) -> Option<&str> {
    digest.strip_prefix("sha256:").filter(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// `act_url_ok`: solo https, a GitHub, sin usuario y por el puerto de siempre.
fn url_ok(u: &str) -> bool {
    let Some(resto) = u.strip_prefix("https://") else { return false };
    let sitio = resto.split(['/', '?', '#', '\\']).next().unwrap_or("");
    ACT_HOSTS.contains(&sitio.strip_suffix(":443").unwrap_or(sitio))
}

/// Cada salto de la descarga se comprueba, no solo la primera direccion.
fn abrir_real(url: &str) -> Result<Box<dyn Read>, &'static str> {
    let agente = ureq::AgentBuilder::new().redirects(0).https_only(true).timeout_connect(Duration::from_secs(30)).timeout_read(Duration::from_secs(30)).build();
    let mut url = url.to_string();
    for _ in 0..10 {
        if !url_ok(&url) {
            return Err("verificar");
        }
        let r = agente.get(&url).set("User-Agent", AGENTE).set("Accept", "application/vnd.github+json").call().map_err(|_| "red")?;
        match r.status() {
            200 => return Ok(r.into_reader()),
            301 | 302 | 303 | 307 | 308 => url = r.header("location").ok_or("red")?.to_string(), // GitHub las da siempre enteras
            _ => return Err("red"),
        }
    }
    Err("red")
}

pub(crate) fn lanzar_real(programa: &Path, args: &[&str], carpeta: Option<&Path>) -> std::io::Result<()> {
    let mut c = Command::new(programa);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(d) = carpeta {
        c.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0008 | 0x0800_0000); // suelto y sin consola
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0); // cerrar este Brota no cierra el nuevo
    }
    c.spawn().map(|_| ())
}

fn correr_real(programa: &str, args: &[&str]) -> bool {
    let Ok(mut hijo) = Command::new(programa).args(args).stdin(Stdio::null()).spawn() else { return false };
    for _ in 0..900 {
        match hijo.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) => std::thread::sleep(Duration::from_secs(1)),
            Err(_) => return false,
        }
    }
    let _ = hijo.kill();
    let _ = hijo.wait();
    false
}

fn hay_real(nombre: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(nombre).is_file()))
}

fn salir_real() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(1500)); // la respuesta a la pagina ya ha salido
        std::process::exit(0);
    });
}

/// `act_tipo`: que archivo de la version nueva toca a esta copia de Brota; `None` si hay que bajarla a mano.
fn tipo(e: &Estado) -> Option<(&'static str, &'static str)> {
    let programa = e.act.programa.as_deref()?;
    match e.sistema {
        "windows" => Some(("exe", "Brota.exe")),
        "linux" if programa.starts_with("/opt/brota") => Some(("deb", "Brota-Linux.deb")),
        "linux" => Some(("targz", "Brota-Linux.tar.gz")),
        _ => None,
    }
}

/// Pregunta a GitHub por la ultima version; en un minuto no vuelve a preguntar. `Err(())` = «red».
fn act_buscar(e: &Estado, forzar: bool, ahora_ms: i64) -> Result<Info, ()> {
    if let Some((t, i)) = e.act.cache.lock().unwrap_or_else(|x| x.into_inner()).as_ref() {
        if !forzar && *t > ahora_ms - 60_000 {
            return Ok(i.clone());
        }
    }
    let b = (e.obtener)(ACT_API, AGENTE, 1 << 20, 15).map_err(|_| ())?;
    let d: Value = serde_json::from_slice(&b).map_err(|_| ())?;
    let sin_publicar = !d.is_object() || verdad(d.get("draft")) || verdad(d.get("prerelease"));
    let nueva = if sin_publicar { None } else { d.get("tag_name").and_then(Value::as_str).and_then(act_version) }.ok_or(())?;
    let actual = act_version(&e.version).unwrap_or((0, 0, 0)); // una version que no es «x.y.z» se trata como la mas vieja
    let hay = act_orden(nueva) > act_orden(actual); // solo se ofrece subir, nunca bajar
    let ultima = format!("{}.{}.{}", nueva.0, nueva.1, nueva.2);
    let tipo = tipo(e);
    let mut info = Info {
        publico: json!({"actual": e.version, "ultima": ultima, "hay": hay, "enlace": "https://github.com/tradingiaclaude-pixel/brota/releases/latest",
                        "tipo": tipo.map_or("manual", |t| t.0), "reinstalar": false}),
        archivo: None,
    };
    if let (true, Some((_, nombre))) = (hay, tipo) {
        let a = d.get("assets").and_then(Value::as_array).and_then(|l| l.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(nombre)));
        if a.is_none() && act_orden(nueva).0 == 2 {
            // la serie nueva no trae archivo para este sistema: no se ofrece ni se da error
            info.publico["hay"] = json!(false);
            info.publico["tipo"] = json!("manual");
        } else {
            let a = a.ok_or(())?;
            let digest = a.get("digest").map(py_str).unwrap_or_default();
            let sha = huella(&digest);
            let tam = a.get("size").and_then(Value::as_u64).filter(|t| (1..=ACT_MAX).contains(t));
            let (Some(sha), Some(tam)) = (sha, tam) else { return Err(()) }; // sin sha256 publicado no se instala nada
            info.archivo = Some(Archivo { nombre, sha: sha.to_string(), tam, url: format!("{ACT_BAJADAS}v{ultima}/{nombre}") });
        }
    }
    *e.act.cache.lock().unwrap_or_else(|x| x.into_inner()) = Some((ahora_ms, info.clone()));
    Ok(info)
}

/// `act_bajar`: con tope de tamano, y comprueba el sha256 que publica GitHub.
fn bajar(e: &Estado, a: &Archivo, carpeta: &Path) -> Result<PathBuf, &'static str> {
    let ruta = carpeta.join(a.nombre);
    let mut f = std::fs::File::create(&ruta).map_err(|_| "red")?;
    let mut lector = (e.act.manos.abrir)(&a.url)?;
    let (mut h, mut n, mut b) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let k = lector.read(&mut b).map_err(|_| "red")?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > a.tam {
            return Err("verificar");
        }
        h.update(&b[..k]);
        f.write_all(&b[..k]).map_err(|_| "red")?;
        e.act.poner("bajando", "", 100 * n / a.tam);
    }
    e.act.poner("comprobando", "", 100);
    if n != a.tam || hex(&h.finalize()) != a.sha {
        return Err("verificar");
    }
    Ok(ruta)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// El miembro «Brota» de un .tar.gz: solo un archivo normal y solo con ese nombre exacto.
fn sacar_brota(ruta: &Path) -> Result<Vec<u8>, &'static str> {
    let f = std::fs::File::open(ruta).map_err(|_| "instalar")?;
    let mut z = flate2::read::GzDecoder::new(std::io::BufReader::new(f));
    let mut c = [0u8; 512];
    loop {
        z.read_exact(&mut c).map_err(|_| "instalar")?;
        let texto = |r: std::ops::Range<usize>| String::from_utf8_lossy(c[r].split(|b| *b == 0).next().unwrap_or(&[])).trim().to_string();
        let nombre = texto(0..100);
        if nombre.is_empty() {
            return Err("instalar"); // se acabo y no estaba
        }
        let tam = u64::from_str_radix(&texto(124..136), 8).map_err(|_| "instalar")?;
        if nombre == "Brota" && texto(345..500).is_empty() {
            if !matches!(c[156], b'0' | 0) || tam > ACT_MAX {
                return Err("verificar");
            }
            let mut v = Vec::new();
            z.take(tam).read_to_end(&mut v).map_err(|_| "instalar")?;
            return if v.len() as u64 == tam { Ok(v) } else { Err("instalar") };
        }
        let salto = tam.div_ceil(512) * 512;
        if std::io::copy(&mut (&mut z).take(salto), &mut std::io::sink()).map_err(|_| "instalar")? != salto {
            return Err("instalar");
        }
    }
}

/// Cambia el programa por el nuevo. Linux deja cambiar uno en uso: el que corre sigue con el viejo hasta cerrarse.
fn cambiar_programa(destino: &Path, datos: &[u8]) -> std::io::Result<()> {
    let mut nuevo = destino.as_os_str().to_owned();
    nuevo.push(".nuevo");
    let nuevo = PathBuf::from(nuevo);
    std::fs::write(&nuevo, datos)?;
    #[cfg(unix)]
    std::fs::set_permissions(&nuevo, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    std::fs::rename(&nuevo, destino)
}

fn instalar(e: &Estado, tipo: &str, a: &Archivo, ruta: &Path, carpeta: &Path) -> Result<&'static str, &'static str> {
    // otra vez, justo antes de usarlo: nadie ha podido cambiarlo mientras tanto
    if ytdlp::sha256_hex(&std::fs::read(ruta).map_err(|_| "verificar")?) != a.sha {
        return Err("verificar");
    }
    e.act.poner("instalando", "", 100);
    let m = &e.act.manos;
    let lanzar = |p: &Path, args: &[&str], d: Option<&Path>| (m.lanzar)(p, args, d).map_err(|_| "otro");
    match tipo {
        "exe" => lanzar(ruta, &[], Some(carpeta))?, // al abrirse fuera de su carpeta se instala solo encima del viejo y lo cierra
        "targz" => {
            let destino = e.act.programa.as_deref().ok_or("instalar")?;
            cambiar_programa(destino, &sacar_brota(ruta)?).map_err(|_| "instalar")?; // sin permiso de escritura: se baja a mano
            lanzar(destino, &[], None)?;
        }
        _ => {
            let deb = ruta.to_str().ok_or("instalar")?;
            if (m.hay)("pkexec") && (m.hay)("apt-get") {
                if !(m.correr)("pkexec", &["/bin/sh", "-c", GUION_DEB, "sh", deb, &a.sha]) {
                    return Err("instalar");
                }
                lanzar(Path::new("/opt/brota/Brota"), &[], None)?;
            } else if (m.hay)("xdg-open") {
                lanzar(Path::new("xdg-open"), &[deb], None)?; // sin pkexec: se abre el instalador de programas del sistema
                return Ok("abierto");
            } else {
                return Err("instalar");
            }
        }
    }
    (m.salir)();
    Ok("")
}

/// Una carpeta nueva, de nombre al azar y solo del usuario.
fn carpeta_nueva() -> std::io::Result<PathBuf> {
    let d = std::env::temp_dir().join(format!("brota-act-{}", crate::cuentas::token_hex(8)));
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(&d)?;
    Ok(d)
}

/// `act_trabajo`, en segundo plano.
pub(crate) fn trabajar(e: &Estado) {
    let hecho = act_buscar(e, true, chrono::Utc::now().timestamp_millis()).map_err(|()| "red").and_then(|i| {
        let a = i.archivo.as_ref().ok_or("no_hay")?;
        let carpeta = carpeta_nueva().map_err(|x| {
            registro::registrar(&e.datos.raiz, "actualizacion", registro::de_disco(&x), &x.to_string());
            "otro"
        })?;
        e.act.poner("bajando", "", 0);
        let r = bajar(e, a, &carpeta).and_then(|ruta| instalar(e, i.publico["tipo"].as_str().unwrap_or(""), a, &ruta, &carpeta));
        if r.is_err() {
            let _ = std::fs::remove_dir_all(&carpeta);
        }
        r
    });
    match hecho {
        Ok(causa) => e.act.poner("listo", causa, 100),
        Err(causa) => e.act.poner("error", causa, 0),
    }
    e.act.ocupado.store(false, Ordering::SeqCst);
}

/// `act_limpiar`: carpetas de actualizaciones anteriores que se quedaron en el temporal.
pub(crate) fn limpiar(temporal: &Path, ahora: SystemTime) {
    for x in std::fs::read_dir(temporal).into_iter().flatten().flatten() {
        let vieja = || x.metadata().ok().filter(|m| m.is_dir())?.modified().ok().and_then(|t| ahora.duration_since(t).ok());
        if x.file_name().to_string_lossy().starts_with("brota-act-") && vieja().is_some_and(|t| t.as_secs() > 86_400) {
            let _ = std::fs::remove_dir_all(x.path());
        }
    }
}

pub(crate) fn r_actualizar(e: &Estado, p: &Peticion, s: &Value, ahora_ms: i64) -> Result<Respuesta, Error> {
    let h = p.cab("host").unwrap_or("").to_lowercase();
    let n = p.puerto;
    let host_propio = h == format!("localhost:{n}") || h == format!("127.0.0.1:{n}") || h == format!("[::1]:{n}");
    if e.invitado(p) || !same_site(p) || !host_propio {
        return Ok(vacio(403)); // ni por la red, ni con la direccion de este ordenador en la red, ni desde otra web
    }
    let r = match s.get("accion").and_then(Value::as_str) {
        Some("buscar") => act_buscar(e, false, ahora_ms).map_or_else(|()| json!({"error": "red"}), |i| i.publico),
        Some("instalar") => {
            // dos clics a la vez no lanzan dos descargas
            if !e.act.ocupado.swap(true, Ordering::SeqCst) {
                e.act.poner("bajando", "", 0);
                if !e.lanzar(Tarea::Actualizar) {
                    e.act.poner("error", "otro", 0);
                    e.act.ocupado.store(false, Ordering::SeqCst);
                }
            }
            e.act.json()
        }
        Some("estado") => e.act.json(),
        _ => return Ok(vacio(400)),
    };
    Ok(json_con(200, &r, None))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Datos;
    use std::sync::{Arc, Mutex};

    type Lanzados = Arc<Mutex<Vec<String>>>;

    fn targz(nombre: &str, tipo: u8, datos: &[u8]) -> Vec<u8> {
        let mut c = [0u8; 512];
        c[..nombre.len()].copy_from_slice(nombre.as_bytes());
        c[124..135].copy_from_slice(format!("{:011o}", datos.len()).as_bytes());
        c[156] = tipo;
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&c).unwrap();
        z.write_all(datos).unwrap();
        z.write_all(&vec![0; 512 - datos.len() % 512 + 1024]).unwrap();
        z.finish().unwrap()
    }

    /// Un Brota 3.8.1 instalado en `programa`, una GitHub de mentira con la v9.9.9 y un sistema que solo apunta lo que se le pide.
    fn estado(sistema: &'static str, programa: &Path, anunciado: Vec<u8>, bajado: Vec<u8>, hay: &'static [&'static str], va_bien: bool) -> (tempfile::TempDir, Estado, Lanzados) {
        let t = tempfile::tempdir().unwrap();
        let mut e = Estado::nuevo(Datos::en(t.path()).unwrap(), "3.8.1");
        e.sistema = sistema;
        let l: Lanzados = Arc::default();
        let (a, b, c) = (l.clone(), l.clone(), l.clone());
        let assets: Vec<Value> = ["Brota.exe", "Brota-Linux.tar.gz", "Brota-Linux.deb"]
            .iter()
            .map(|n| json!({"name": n, "size": anunciado.len(), "digest": format!("sha256:{}", ytdlp::sha256_hex(&anunciado))}))
            .collect();
        e.obtener = Box::new(move |_, _, _, _| Ok(json!({"tag_name": "v9.9.9", "assets": assets}).to_string().into_bytes()));
        e.act.programa = Some(programa.to_path_buf());
        e.act.manos = Manos {
            abrir: Box::new(move |u| {
                assert!(u.starts_with("https://github.com/tradingiaclaude-pixel/brota/releases/download/v9.9.9/Brota"), "{u}");
                Ok(Box::new(std::io::Cursor::new(bajado.clone())))
            }),
            lanzar: Box::new(move |p, args, _| {
                a.lock().unwrap().push(format!("abre {} {}", p.file_name().unwrap().to_string_lossy(), args.len()));
                Ok(())
            }),
            correr: Box::new(move |p, args| {
                b.lock().unwrap().push(format!("corre {p} {} {}", args[0], args[args.len() - 1]));
                va_bien
            }),
            hay: Box::new(move |n| hay.contains(&n)),
            salir: Box::new(move || c.lock().unwrap().push("sale".into())),
        };
        (t, e, l)
    }

    fn fin(e: &Estado) -> (String, String) {
        trabajar(e);
        let v = e.act.json();
        (v["estado"].as_str().unwrap().into(), v["causa"].as_str().unwrap().into())
    }

    fn par(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn versiones_y_orden() {
        assert_eq!(act_version("v3.7.4"), Some((3, 7, 4)));
        assert_eq!(act_version("3.10.0"), Some((3, 10, 0)));
        for raro in ["", "latest", "v3.7", "3.7.4-beta", "3.7.4.1", "v3.7.x", "../3.7.4"] {
            assert_eq!(act_version(raro), None, "{raro}");
        }
        let o = |t: &str| act_orden(act_version(t).unwrap());
        assert!(huella(&format!("sha256:{}", "a".repeat(64))).is_some());
        for mala in [format!("sha256:{}", "A".repeat(64)), "sha256:abc".into(), String::new()] {
            assert_eq!(huella(&mala), None);
        }
        assert!(o("v1.0.0") > o("v3.99.99") && o("v3.99.99") > o("v2.0.0"));
    }

    #[test]
    fn cada_salto_solo_a_github() {
        for bueno in ["https://objects.githubusercontent.com/x", "https://release-assets.githubusercontent.com/x?a=b", "https://github.com/a/b", "https://github.com:443/a"] {
            assert!(url_ok(bueno), "{bueno}");
        }
        for malo in [
            "http://github.com/a", "https://evil.com/Brota.exe", "https://github.com.evil.com/x", "https://evilgithub.com/x", "https://github.com@evil.com/x", "https://user:pw@github.com/x",
            "https://github.com:8443/x", "ftp://github.com/x", "file:///etc/passwd", "https://127.0.0.1/x", "https://evil.com\\github.com/x", "/relativa",
        ] {
            assert!(!url_ok(malo), "{malo}");
            assert!(abrir_real(malo).is_err_and(|c| c == "verificar"));
        }
    }

    #[test]
    fn windows_baja_comprueba_y_abre() {
        let (_t, e, l) = estado("windows", Path::new("Brota.exe"), b"MZnuevo".to_vec(), b"MZnuevo".to_vec(), &[], true);
        assert_eq!(fin(&e), par("listo", ""));
        assert_eq!(*l.lock().unwrap(), ["abre Brota.exe 0", "sale"]);
        for malo in [b"MZotro!".to_vec(), b"MZnuev".to_vec(), b"MZnuevoX".to_vec()] {
            let (_t, e, l) = estado("windows", Path::new("Brota.exe"), b"MZnuevo".to_vec(), malo, &[], true);
            assert_eq!(fin(&e), par("error", "verificar"));
            assert!(l.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn un_archivo_cambiado_tras_bajarlo_no_se_usa() {
        let (t, e, l) = estado("windows", Path::new("Brota.exe"), b"MZnuevo".to_vec(), b"MZnuevo".to_vec(), &[], true);
        let a = act_buscar(&e, true, 1).unwrap().archivo.unwrap();
        let ruta = bajar(&e, &a, t.path()).unwrap();
        std::fs::write(&ruta, b"MZotro!").unwrap();
        assert_eq!(instalar(&e, "exe", &a, &ruta, t.path()), Err("verificar"));
        assert!(l.lock().unwrap().is_empty());
    }

    #[test]
    fn linux_cambia_solo_el_programa() {
        let d = tempfile::tempdir().unwrap();
        let programa = d.path().join("Brota");
        let bueno = targz("Brota", b'0', b"#!nuevo");
        std::fs::write(&programa, b"viejo").unwrap();
        for malo in [targz("../../etc/Brota", b'0', b"malo"), targz("Brota", b'2', b""), b"no es un tar".to_vec()] {
            let (_t, e, l) = estado("linux", &programa, malo.clone(), malo, &[], true);
            assert_eq!(fin(&e).0, "error");
            assert!(l.lock().unwrap().is_empty());
            assert_eq!(std::fs::read(&programa).unwrap(), b"viejo");
        }
        let (_t, e, l) = estado("linux", &programa, bueno.clone(), bueno, &[], true);
        assert_eq!(fin(&e), par("listo", ""));
        assert_eq!(std::fs::read(&programa).unwrap(), b"#!nuevo");
        assert_eq!(*l.lock().unwrap(), ["abre Brota 0", "sale"]);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }

    #[test]
    fn deb_con_pkexec_sin_el_y_cancelado() {
        let opt = Path::new("/opt/brota/Brota");
        let b = || b"!<arch>".to_vec();
        let sha = ytdlp::sha256_hex(&b());
        let (_t, e, l) = estado("linux", opt, b(), b(), &["pkexec", "apt-get", "xdg-open"], true);
        assert_eq!(fin(&e), par("listo", ""));
        assert_eq!(*l.lock().unwrap(), [format!("corre pkexec /bin/sh {sha}"), "abre Brota 0".into(), "sale".into()]);
        let (_t, e, l) = estado("linux", opt, b(), b(), &["pkexec", "apt-get"], false);
        assert_eq!(fin(&e), par("error", "instalar"));
        assert_eq!(l.lock().unwrap().len(), 1);
        let (_t, e, l) = estado("linux", opt, b(), b(), &["xdg-open"], true);
        assert_eq!(fin(&e), par("listo", "abierto"));
        assert_eq!(*l.lock().unwrap(), ["abre xdg-open 1"]);
        let (_t, e, _) = estado("linux", opt, b(), b(), &[], true);
        assert_eq!(fin(&e), par("error", "instalar"));
        // primero la copia de root, luego la huella de esa copia y al final apt, sobre la copia
        let (i, h, a) = (GUION_DEB.find("install -m 0600").unwrap(), GUION_DEB.find("sha256sum -c").unwrap(), GUION_DEB.find("apt-get install -y \"$d/b.deb\"").unwrap());
        assert!(i < h && h < a);
    }

    #[test]
    fn desde_el_codigo_se_baja_a_mano() {
        let (_t, mut e, l) = estado("linux", Path::new("x"), b"x".to_vec(), b"x".to_vec(), &[], true);
        e.act.programa = None;
        assert_eq!(act_buscar(&e, true, 1).unwrap().publico["tipo"], "manual");
        assert_eq!(fin(&e), par("error", "no_hay"));
        assert!(l.lock().unwrap().is_empty());
    }

    #[test]
    fn limpia_solo_lo_viejo_y_suyo() {
        let t = tempfile::tempdir().unwrap();
        for n in ["brota-act-a", "otra-cosa"] {
            std::fs::create_dir(t.path().join(n)).unwrap();
        }
        limpiar(t.path(), SystemTime::now());
        assert!(t.path().join("brota-act-a").exists());
        limpiar(t.path(), SystemTime::now() + Duration::from_secs(90_000));
        assert!(!t.path().join("brota-act-a").exists() && t.path().join("otra-cosa").exists());
    }
}
