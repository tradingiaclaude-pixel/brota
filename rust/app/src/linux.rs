//! La ventana de Linux: GTK y WebKitGTK del sistema, cargados al abrir (nada que enlazar ni que instalar para compilar).
use crate::instancia::{self, Orden};
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

type P = *mut c_void;
type T = *const c_char;
/// La misma version de WebKitGTK con dos nombres, segun lo nuevo que sea el sistema.
const WEBKIT: [&str; 2] = ["libwebkit2gtk-4.1.so.0", "libwebkit2gtk-4.0.so.37"];

/// Lo que hace falta para tocar la ventana una vez abierta. Solo se usa desde el hilo de GTK.
struct Abierta {
    lib: libloading::Library,
    ventana: usize,
    vista: usize,
    base: String,
    datos: std::path::PathBuf,
    desde: Instant,
}
static ABIERTA: OnceLock<Abierta> = OnceLock::new();
/// La persona ya la ha cerrado: no puede ponerse al frente.
static CERRADA: AtomicBool = AtomicBool::new(false);

/// Lo que esta ventana ha puesto en el entorno solo para ella: no pasa a los programas que abre.
pub static SOLO_MIO: std::sync::Mutex<Vec<&str>> = std::sync::Mutex::new(Vec::new());

fn poner(nombre: &'static str, valor: &str) {
    std::env::set_var(nombre, valor);
    SOLO_MIO.lock().unwrap_or_else(|x| x.into_inner()).push(nombre);
}

/// Lo que la pagina tenia guardado en el navegador, cuando llegue.
pub type Llega = Receiver<serde_json::Map<String, serde_json::Value>>;
/// Lo que se pide al hilo de GTK: la pagina, el permiso para el frente y a quien decirle que esta hecho.
type Pedido = (String, String, Sender<()>);

fn c(t: &str) -> CString {
    CString::new(t.replace('\0', "")).unwrap_or_default()
}

/// Una funcion de GTK, GLib o WebKit con su tipo.
macro_rules! fun {
    ($lib:expr, $nombre:literal, $tipo:ty) => {
        *$lib.get::<$tipo>(concat!($nombre, "\0").as_bytes()).map_err(|_| format!("La versión de WebKitGTK de este ordenador es demasiado antigua: le falta {}. Actualiza el sistema.", $nombre))?
    };
}

pub fn abrir(base: &str, ruta: &str, datos: &Path, desde: Instant, traer: impl FnOnce() -> Option<Llega>) -> Result<(), String> {
    if ["WAYLAND_DISPLAY", "DISPLAY"].iter().all(|v| std::env::var_os(v).is_none_or(|x| x.is_empty())) {
        return Err("No hay una pantalla en la que abrir la ventana de Brota.".into());
    }
    // sin WAYLAND_DISPLAY, GTK probaria igualmente con «wayland-0»: abriria la ventana en otra pantalla distinta de la pedida
    if std::env::var_os("WAYLAND_DISPLAY").is_none_or(|x| x.is_empty()) && std::env::var_os("GDK_BACKEND").is_none() {
        poner("GDK_BACKEND", "x11");
    }
    // con el controlador de NVIDIA, WebKitGTK deja la ventana en blanco si intenta compartir memoria con la grafica
    if Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        poner("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    // SAFETY: son las bibliotecas del sistema, las que ya usa su escritorio
    let lib = WEBKIT.iter().find_map(|n| unsafe { libloading::Library::new(n) }.ok()).ok_or(
        "Para abrir Brota en su ventana falta WebKitGTK. Instálalo y vuelve a abrir Brota. En Debian, Ubuntu o Mint: sudo apt install libwebkit2gtk-4.1-0. En Fedora: sudo dnf install webkit2gtk4.1. En Arch: sudo pacman -S webkit2gtk-4.1.",
    )?;
    // SAFETY: cada funcion lleva el tipo de su documentacion; los textos viven hasta el final de la llamada y los objetos, hasta
    // que se cierra la ventana. Todo esto ocurre en un solo hilo, el de GTK.
    unsafe { preparar(lib, base, ruta, datos, desde, traer) }
}

unsafe fn preparar(lib: libloading::Library, base: &str, ruta: &str, datos: &Path, desde: Instant, traer: impl FnOnce() -> Option<Llega>) -> Result<(), String> {
    fun!(lib, "g_set_prgname", extern "C" fn(T))(c"brota".as_ptr()); // el escritorio lo empareja con brota.desktop y su icono
    if fun!(lib, "gtk_init_check", extern "C" fn(P, P) -> c_int)(std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
        return Err("No he podido conectar con la pantalla para abrir la ventana de Brota.".into());
    }
    let llega = traer(); // antes de que WebKit cree su carpeta
    let nada = std::ptr::null::<c_char>();
    // ajustes y «Seguir viendo» se guardan con los datos de Brota, no con los del navegador
    let (guardado, cache) = (c(&datos.join("ventana").to_string_lossy()), c(&datos.join("ventana/cache").to_string_lossy()));
    let gestor = fun!(lib, "webkit_website_data_manager_new", unsafe extern "C" fn(T, ...) -> P)(c"base-data-directory".as_ptr(), guardado.as_ptr(), c"base-cache-directory".as_ptr(), cache.as_ptr(), nada);
    let contexto = fun!(lib, "webkit_web_context_new_with_website_data_manager", extern "C" fn(P) -> P)(gestor);
    let ajustes = fun!(lib, "webkit_settings_new_with_settings", unsafe extern "C" fn(T, ...) -> P)(c"javascript-can-access-clipboard".as_ptr(), 1 as c_int, nada);
    // el video empieza al abrirlo, como en la ventana de Windows
    let reglas = fun!(lib, "webkit_website_policies_new_with_policies", unsafe extern "C" fn(T, ...) -> P)(c"autoplay".as_ptr(), 0 as c_int, nada);
    let tipo = fun!(lib, "webkit_web_view_get_type", extern "C" fn() -> usize)();
    let vista = fun!(lib, "g_object_new", unsafe extern "C" fn(usize, T, ...) -> P)(tipo, c"web-context".as_ptr(), contexto, c"settings".as_ptr(), ajustes, c"website-policies".as_ptr(), reglas, nada);
    fun!(lib, "webkit_web_view_set_background_color", extern "C" fn(P, *const [f64; 4]))(vista, &[0.0, 0.0, 0.0, 1.0]);

    let ventana = fun!(lib, "gtk_window_new", extern "C" fn(c_int) -> P)(0);
    fun!(lib, "gtk_window_set_title", extern "C" fn(P, T))(ventana, c"Brota".as_ptr());
    fun!(lib, "gtk_window_set_default_size", extern "C" fn(P, c_int, c_int))(ventana, 1440, 900);
    fun!(lib, "gtk_widget_set_size_request", extern "C" fn(P, c_int, c_int))(vista, 900, 600);
    fun!(lib, "gtk_container_add", extern "C" fn(P, P))(ventana, vista);

    let conectar = fun!(lib, "g_signal_connect_data", extern "C" fn(P, T, *const c_void, P, P, c_int) -> u64);
    let oir = |de: P, que: &CStr, hacer: *const c_void| conectar(de, que.as_ptr(), hacer, std::ptr::null_mut(), std::ptr::null_mut(), 0);
    oir(ventana, c"destroy", al_cerrar as *const c_void);
    oir(vista, c"load-changed", al_cargar as *const c_void);
    oir(vista, c"create", enlace_fuera as *const c_void);
    oir(vista, c"web-process-terminated", al_caer as *const c_void);
    oir(contexto, c"download-started", al_bajar as *const c_void);

    let a_todo = fun!(lib, "gtk_widget_show_all", extern "C" fn(P));
    let cargar = fun!(lib, "webkit_web_view_load_uri", extern "C" fn(P, T));
    let bucle = fun!(lib, "gtk_main", extern "C" fn());
    let _ = ABIERTA.set(Abierta { lib, ventana: ventana as usize, vista: vista as usize, base: base.into(), datos: datos.into(), desde });
    let url = format!("{base}{ruta}");
    match llega {
        None => cargar(vista, c(&url).as_ptr()),
        // la primera pagina espera un poco a lo del navegador; si llega tarde, se carga otra vez con ello
        Some(llega) => drop(std::thread::spawn(move || {
            let pronto = llega.recv_timeout(Duration::from_secs(15)).ok();
            let falta = pronto.is_none();
            empezar(pronto.map(|t| nucleo::traspaso::guion(&t)), &url);
            if let Some(t) = falta.then(|| llega.recv_timeout(Duration::from_secs(60)).ok()).flatten() {
                empezar(Some(nucleo::traspaso::guion(&t)), &url);
            }
        })),
    }
    a_todo(ventana);
    let inicio = format!("{base}{ruta}");
    instancia::escuchar(datos, move |orden| {
        let (ruta, permiso) = match orden {
            Orden::Ensenar(ruta, permiso) => (ruta, permiso),
            Orden::Recargar => return empezar(None, &inicio),
            Orden::Cerrar => return false,
        };
        // al hilo de GTK, que es el unico que puede tocar la ventana
        let (hecho, rx) = channel();
        !CERRADA.load(Ordering::Relaxed) && al_hilo::<Pedido>(al_frente, (ruta, permiso, hecho)) && rx.recv_timeout(Duration::from_secs(2)).is_ok()
    });
    bucle();
    Ok(())
}

fn en_gtk<F: Copy>(nombre: &str) -> Option<F> {
    // SAFETY: quien llama pone el tipo de la documentacion
    unsafe { ABIERTA.get()?.lib.get::<F>(nombre.as_bytes()).ok().map(|f| *f) }
}

/// `hacer` recibe `dato` en el hilo de GTK, una sola vez.
fn al_hilo<D: Send>(hacer: extern "C" fn(P) -> c_int, dato: D) -> bool {
    en_gtk::<extern "C" fn(extern "C" fn(P) -> c_int, P) -> c_uint>("g_idle_add").is_some_and(|f| f(hacer, Box::into_raw(Box::new(dato)).cast()) != 0)
}

fn empezar(guion: Option<String>, url: &str) -> bool {
    al_hilo::<(Option<String>, String)>(al_empezar, (guion, url.into()))
}

extern "C" fn al_empezar(dato: P) -> c_int {
    // SAFETY: lo creo `empezar` con este tipo y GLib llama una sola vez
    let (guion, url) = *unsafe { Box::from_raw(dato.cast::<(Option<String>, String)>()) };
    let Some(a) = ABIERTA.get().filter(|_| !CERRADA.load(Ordering::Relaxed)) else { return 0 };
    if let Some(guion) = guion {
        let gestor = en_gtk::<extern "C" fn(P) -> P>("webkit_web_view_get_user_content_manager");
        let nuevo = en_gtk::<extern "C" fn(T, c_int, c_int, *const T, *const T) -> P>("webkit_user_script_new");
        let poner = en_gtk::<extern "C" fn(P, P)>("webkit_user_content_manager_add_script");
        if let (Some(gestor), Some(nuevo), Some(poner)) = (gestor, nuevo, poner) {
            // solo en la pagina de Brota (1: no en lo que lleve dentro) y antes que sus guiones (0)
            // (el filtro de direcciones de WebKit no entiende de puertos: lo mira el guion)
            let guion = format!("if (location.origin + \"/\" === {:?}) {guion}", a.base);
            poner(gestor(a.vista as P), nuevo(c(&guion).as_ptr(), 1, 0, std::ptr::null(), std::ptr::null()));
        }
    }
    if let Some(ir) = en_gtk::<extern "C" fn(P, T)>("webkit_web_view_load_uri") {
        // a la misma pagina con otro «#» no la cargaria de nuevo
        ir(a.vista as P, c"about:blank".as_ptr());
        ir(a.vista as P, c(&url).as_ptr());
    }
    0
}

extern "C" fn al_frente(dato: P) -> c_int {
    // SAFETY: lo creo `escuchar` con `Box::into_raw` y GLib llama una sola vez
    let (ruta, permiso, hecho) = *unsafe { Box::from_raw(dato.cast::<Pedido>()) };
    let Some(a) = ABIERTA.get().filter(|_| !CERRADA.load(Ordering::Relaxed)) else { return 0 };
    if let Some(ir) = en_gtk::<extern "C" fn(P, T)>("webkit_web_view_load_uri").filter(|_| !ruta.is_empty()) {
        ir(a.vista as P, c(&format!("{}{ruta}", a.base)).as_ptr());
    }
    if let Some(f) = en_gtk::<extern "C" fn(P, T)>("gtk_window_set_startup_id").filter(|_| !permiso.is_empty()) {
        f(a.ventana as P, c(&permiso).as_ptr());
    }
    for nombre in ["gtk_window_deiconify", "gtk_window_present"] {
        if let Some(f) = en_gtk::<extern "C" fn(P)>(nombre) {
            f(a.ventana as P);
        }
    }
    let _ = hecho.send(());
    0
}

extern "C" fn al_cerrar(_: P, _: P) {
    CERRADA.store(true, Ordering::Relaxed);
    if let Some(f) = en_gtk::<extern "C" fn()>("gtk_main_quit") {
        f();
    }
}

extern "C" fn al_cargar(vista: P, paso: c_int, _: P) {
    static VECES: AtomicU32 = AtomicU32::new(0);
    let uri = en_gtk::<extern "C" fn(P) -> T>("webkit_web_view_get_uri").map(|f| f(vista)).filter(|u| !u.is_null());
    // SAFETY: un texto de WebKit que vive durante la llamada
    if paso != 3 || !uri.is_some_and(|u| unsafe { CStr::from_ptr(u) }.to_bytes().starts_with(b"http")) {
        return;
    }
    // lo del navegador se pone una vez: si luego borras el historial, no vuelve
    let gestor = en_gtk::<extern "C" fn(P) -> P>("webkit_web_view_get_user_content_manager");
    if let (Some(gestor), Some(quitar)) = (gestor, en_gtk::<extern "C" fn(P)>("webkit_user_content_manager_remove_all_scripts")) {
        quitar(gestor(vista));
    }
    // 3: WEBKIT_LOAD_FINISHED
    if let Some(a) = ABIERTA.get().filter(|_| VECES.fetch_add(1, Ordering::Relaxed) == 0) {
        nucleo::registro::fase(&a.datos, "ventana_lista", a.desde.elapsed().as_millis(), "");
    }
}

/// Los enlaces que piden otra ventana van al navegador de la persona.
extern "C" fn enlace_fuera(_: P, accion: P, _: P) -> P {
    let pedido = en_gtk::<extern "C" fn(P) -> P>("webkit_navigation_action_get_request");
    if let (Some(pedido), Some(uri)) = (pedido, en_gtk::<extern "C" fn(P) -> T>("webkit_uri_request_get_uri")) {
        let u = uri(pedido(accion));
        if !u.is_null() {
            // SAFETY: un texto de WebKit que vive mientras la peticion
            crate::navegador(&unsafe { CStr::from_ptr(u) }.to_string_lossy());
        }
    }
    std::ptr::null_mut()
}

/// Si se cae el proceso de la pagina, se carga otra vez (unas pocas: que no sea un bucle).
extern "C" fn al_caer(vista: P, _: c_int, _: P) {
    static VECES: AtomicU32 = AtomicU32::new(0);
    if let Some(a) = ABIERTA.get() {
        nucleo::registro::registrar(&a.datos, "pagina caida", "OSError", "WebKitGTK ha cerrado el proceso de la pagina");
    }
    if VECES.fetch_add(1, Ordering::Relaxed) < 3 {
        if let Some(f) = en_gtk::<extern "C" fn(P)>("webkit_web_view_reload") {
            f(vista);
        }
    }
}

extern "C" fn al_bajar(_: P, descarga: P, _: P) {
    if let Some(f) = en_gtk::<extern "C" fn(P, T, *const c_void, P, P, c_int) -> u64>("g_signal_connect_data") {
        f(descarga, c"decide-destination".as_ptr(), donde_bajar as *const c_void, std::ptr::null_mut(), std::ptr::null_mut(), 0);
    }
}

/// «Descargar tus datos» va a Descargas, con un nombre libre: WebKitGTK no guarda nada si ya hay uno igual.
extern "C" fn donde_bajar(descarga: P, sugerido: T, _: P) -> c_int {
    let dir = en_gtk::<extern "C" fn(c_int) -> T>("g_get_user_special_dir").map(|f| f(2)).filter(|d| !d.is_null()); // 2: DOWNLOAD
    // SAFETY: textos de GLib y WebKit, vivos durante la llamada
    let texto = |t: T| unsafe { CStr::from_ptr(t) }.to_string_lossy().into_owned();
    let carpeta = dir.map_or_else(nucleo::agentes::casa, |d| texto(d).into());
    let _ = std::fs::create_dir_all(&carpeta);
    let nombre = if sugerido.is_null() { String::new() } else { texto(sugerido) };
    let destino = libre(&carpeta, &nombre);
    let (Some(a_uri), Some(poner)) = (en_gtk::<extern "C" fn(T, T, P) -> T>("g_filename_to_uri"), en_gtk::<extern "C" fn(P, T)>("webkit_download_set_destination")) else { return 0 };
    let uri = a_uri(c(&destino.to_string_lossy()).as_ptr(), std::ptr::null(), std::ptr::null_mut());
    if uri.is_null() {
        return 0;
    }
    poner(descarga, uri);
    1
}

/// `datos.json`, `datos (1).json`… el primero que no exista. Del nombre solo vale la ultima parte.
fn libre(carpeta: &Path, nombre: &str) -> std::path::PathBuf {
    let n = Path::new(nombre).file_name().map_or_else(|| "brota".into(), |n| n.to_string_lossy().into_owned());
    let (tronco, fin) = n.rsplit_once('.').filter(|(t, _)| !t.is_empty()).map_or((n.as_str(), String::new()), |(t, f)| (t, format!(".{f}")));
    (0..).map(|i| carpeta.join(if i == 0 { n.clone() } else { format!("{tronco} ({i}){fin}") })).find(|p| !p.exists()).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn la_descarga_no_pisa_ni_sale_de_la_carpeta() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(super::libre(t.path(), "../../x.json"), t.path().join("x.json"));
        std::fs::write(t.path().join("x.json"), "").unwrap();
        assert_eq!(super::libre(t.path(), "x.json"), t.path().join("x (1).json"));
        assert_eq!(super::libre(t.path(), ".."), t.path().join("brota"));
    }
}
