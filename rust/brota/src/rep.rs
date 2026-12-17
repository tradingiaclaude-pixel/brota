//! Reproductor propio en la pantalla «Ver video» (T33, R1c-3b): une la sesion de libmpv (`nucleo::reproductor`) con la ventana.
//! Los datos del video salen de yt-dlp; la imagen y el sonido pasan por el proxy local (`nucleo::proxy`).
use crate::{datos, tr, tr_t, ytdlp_asegurado, Main, Tema};
use nucleo::calidad::{self, Calidad};
use nucleo::progreso::Progreso;
use nucleo::reproductor::{self as rp, Apertura, Extraer, Orden, Reproduccion};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

static REP: Mutex<Option<Reproduccion>> = Mutex::new(None);
static PROXY: OnceLock<Arc<nucleo::proxy::Proxy>> = OnceLock::new();
/// Numero de la ultima apertura: lo que llega tarde (la persona ya salio o pidio otro video) se tira.
static APERTURA: AtomicU64 = AtomicU64::new(0);
/// Velocidades por las que pasa el boton, y la que lleva.
const VELOCIDADES: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
static VELOCIDAD: Mutex<usize> = Mutex::new(2);
/// Id del video que esta abierto (para guardar por donde va en `progreso.json`).
static ACTUAL: Mutex<String> = Mutex::new(String::new());
/// Alto de la zona del video en main.slint (px logicos) y lo que se le quita al ancho de la ventana (margenes).
const ALTO_ZONA: u32 = 300;
const MARGENES: u32 = 64;

/// «1:24» o «1:02:03».
pub fn formato(segundos: f64) -> String {
    let t = if segundos.is_finite() { segundos.max(0.0) as u64 } else { 0 };
    let (h, m, s) = (t / 3600, (t / 60) % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn etiqueta(c: Calidad) -> String {
    match c {
        Calidad::Auto => tr("reproductor-calidad-automatica"),
        Calidad::Altura(h) => format!("{h}p"),
    }
}

/// «Automatica (720p)» si se pidio Automatica; si no, solo la altura.
fn calidad_ahora(plan: &rp::Plan) -> String {
    match plan.pedida {
        Calidad::Auto => tr_t("reproductor-calidad-ahora", &format!("{}p", plan.altura())),
        Calidad::Altura(_) => format!("{}p", plan.altura()),
    }
}

fn poner_menu(u: &Main, plan: &rp::Plan) {
    let filas: Vec<Tema> = rp::menu(&plan.alturas, plan.pedida, plan.altura()).into_iter().map(|o| Tema { nombre: etiqueta(o.calidad).into(), clave: o.calidad.texto().into(), activo: o.activa }).collect();
    u.set_rep_menu(ModelRc::new(VecModel::from(filas)));
    u.set_rep_calidad_ahora(calidad_ahora(plan).into());
}

fn aviso_no_hay(aviso: Option<(u32, u32)>) -> String {
    aviso.map(|(_, real)| tr_t("reproductor-calidad-no-hay", &format!("{real}p"))).unwrap_or_default()
}

/// El aviso que se ve sobre el video: «no hay esa calidad» y, si toca, que el AV1 gastara mas en este equipo.
fn aviso_de(plan: &rp::Plan, aviso: Option<(u32, u32)>) -> String {
    let mut v = vec![];
    let a = aviso_no_hay(aviso);
    if !a.is_empty() {
        v.push(a);
    }
    if rp::av1_sin_ayuda(plan, rp::capacidad_probable()) {
        v.push(tr("reproductor-av1-cpu"));
    }
    v.join(" ")
}

/// Alto (en pixeles) de la pantalla donde esta la ventana; si no se sabe, 1080.
fn alto_de_pantalla(u: &Main) -> u32 {
    use slint::winit_030::WinitWindowAccessor;
    u.window().with_winit_window(|w| w.current_monitor().map(|m| m.size().height)).flatten().filter(|h| *h >= 480).unwrap_or(1080)
}

/// Mide la conexion con el primer megabyte de una pista cercana a 720p (solo hosts de YouTube).
fn medir(info: &Value) -> Option<f64> {
    let pistas = calidad::pistas_video(info);
    let p = pistas.iter().min_by_key(|p| (p.altura as i64 - 720).abs())?;
    nucleo::proxy::medir_kbps(&p.url)
}

/// ¿El fallo es de red? (yt-dlp o el sistema lo dicen en ingles)
fn es_de_red(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    ["unable to download", "getaddrinfo", "network", "timed out", "name or service", "connection", "no address associated", "temporary failure"].iter().any(|k| e.contains(k))
}

fn con_reproduccion<R>(f: impl FnOnce(&mut Reproduccion) -> R) -> Option<R> {
    let mut g = REP.lock().unwrap_or_else(|e| e.into_inner());
    g.as_mut().map(f)
}

fn enviar(o: Orden) {
    con_reproduccion(|r| r.sesion().enviar(o));
}

/// Todo el JSON de un video (con sus formatos), como lo da yt-dlp.
fn info_completa(id: &str) -> Result<Value, String> {
    let mut c = std::process::Command::new(ytdlp_asegurado());
    c.args(["-J", "--no-playlist", "--no-warnings", "--socket-timeout", "15"]).arg(format!("https://www.youtube.com/watch?v={id}"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana negra
    }
    let o = c.output().map_err(|e| e.to_string())?;
    if o.stdout.is_empty() {
        return Err("yt-dlp no devolvio nada".into());
    }
    serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())
}

/// Windows: la libmpv de los datos de Brota, bajandola la primera vez (version fijada, huella comprobada). Linux: la del sistema.
fn ruta_libmpv(datos: &Path) -> Result<Option<PathBuf>, String> {
    if !cfg!(windows) {
        return Ok(None);
    }
    if let Some(p) = nucleo::libmpv::encontrar(datos) {
        return Ok(Some(p));
    }
    nucleo::libmpv::bajar(datos, nucleo::ytdlp::descargar_http).map(Some)
}

fn proxy() -> Result<Arc<nucleo::proxy::Proxy>, String> {
    if let Some(p) = PROXY.get() {
        return Ok(p.clone());
    }
    let p = Arc::new(nucleo::proxy::Proxy::arrancar().map_err(|e| e.to_string())?);
    Ok(PROXY.get_or_init(|| p).clone())
}

fn abrir(id: &str, alto: u32) -> Result<Reproduccion, String> {
    let d = datos()?;
    let info = info_completa(id)?;
    let ruta = ruta_libmpv(&d.raiz)?;
    let motor = rp::crear_motor(ruta.as_deref())?;
    let id2 = id.to_string();
    let extraer: Extraer = Arc::new(move || info_completa(&id2));
    let pedida = calidad::leer(&d);
    // «Seguir viendo»: si ya habia empezado este video, sigue por donde iba
    let inicio = Progreso::leer(&d).desde(id).unwrap_or(0.0);
    let ancho_kbps = if pedida == Calidad::Auto { medir(&info) } else { None };
    let ap = Apertura { pedida, cap: rp::capacidad_probable(), max_altura: alto.min(2160), inicio, ancho_kbps };
    Reproduccion::abrir(motor, proxy()?, info, extraer, ap)
}

/// Cierra lo que haya y deja la zona del video como al entrar (con el boton «Reproducir»).
pub fn parar(u: &Main) {
    APERTURA.fetch_add(1, Ordering::SeqCst);
    let vieja = REP.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(r) = &vieja {
        guardar_avance(r);
    }
    drop(vieja); // cierra el motor y suelta las direcciones del proxy
    u.set_rep_estado(0);
    u.set_rep_cuadro(slint::Image::default());
    u.set_rep_menu_abierto(false);
    u.set_rep_aviso("".into());
    u.set_rep_pausa(false);
    u.set_rep_avance(0.0);
    u.set_rep_tiempo("".into());
    u.set_rep_velocidad("1×".into());
    *VELOCIDAD.lock().unwrap_or_else(|e| e.into_inner()) = 2;
}

/// Al cerrar Brota: que el motor no quede a medias.
pub fn parar_todo() {
    let vieja = REP.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(r) = &vieja {
        guardar_avance(r);
    }
}

/// Guarda por donde va el video abierto en `progreso.json` (solo ese archivo). Un fallo no molesta a quien mira.
fn guardar_avance(r: &Reproduccion) {
    let id = ACTUAL.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let e = r.sesion().estado();
    if id.is_empty() || e.cargando || e.error.is_some() {
        return;
    }
    let Ok(d) = datos() else { return };
    let mut p = Progreso::leer(&d);
    let cambio = if e.terminado { p.terminado(&id) } else { p.anotar(&id, e.posicion, e.duracion, nucleo::progreso::ahora_ms()) };
    if cambio {
        let _ = p.guardar(&d);
    }
}

/// «Reproducir»: abre el video actual con el reproductor propio.
pub fn iniciar(u: &Main) {
    parar(u);
    let n = APERTURA.load(Ordering::SeqCst);
    u.set_rep_estado(1);
    let id = u.get_actual().id.to_string();
    let alto = alto_de_pantalla(u);
    let id_abierto = id.clone();
    let w = u.as_weak();
    std::thread::spawn(move || {
        let r = abrir(&id, alto);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(u) = w.upgrade() else { return };
            if APERTURA.load(Ordering::SeqCst) != n {
                return; // la persona ya salio o pidio otra cosa
            }
            match r {
                Ok(r) => {
                    poner_menu(&u, r.plan());
                    u.set_rep_aviso(aviso_de(r.plan(), r.plan().aviso_no_hay).into());
                    *ACTUAL.lock().unwrap_or_else(|e| e.into_inner()) = id_abierto;
                    *REP.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                    // el estado pasa a «reproduciendo» cuando llega el primer cuadro (ver el temporizador)
                }
                Err(e) => {
                    eprintln!("reproductor: {e}");
                    u.set_rep_estado(if es_de_red(&e) { 4 } else { 3 });
                }
            }
        });
    });
}

/// Conecta los botones del reproductor y arranca el temporizador que trae cuadros y estado. Hay que guardar lo que devuelve.
pub fn conectar(ui: &Main) -> slint::Timer {
    if let Ok(d) = datos() {
        ui.set_calidad_defecto(calidad::leer(&d).texto().into());
    }
    ui.on_rep_pausar_alternar({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let pausa = !u.get_rep_pausa();
            u.set_rep_pausa(pausa);
            enviar(Orden::Pausa(pausa));
        }
    });
    ui.on_rep_saltar(|n| enviar(Orden::Saltar(n as f64)));
    ui.on_rep_buscar(|f| {
        if let Some(dur) = con_reproduccion(|r| r.sesion().estado().duracion) {
            if dur > 0.0 {
                enviar(Orden::Ir((f as f64 * dur).clamp(0.0, dur)));
            }
        }
    });
    ui.on_rep_volumen_cambiar({
        let w = ui.as_weak();
        move |f| {
            let f = f.clamp(0.0, 1.0);
            w.upgrade().unwrap().set_rep_volumen(f);
            enviar(Orden::Volumen((f * 100.0).round() as u32));
        }
    });
    ui.on_rep_velocidad_siguiente({
        let w = ui.as_weak();
        move || {
            let mut i = VELOCIDAD.lock().unwrap_or_else(|e| e.into_inner());
            *i = (*i + 1) % VELOCIDADES.len();
            let v = VELOCIDADES[*i];
            w.upgrade().unwrap().set_rep_velocidad(format!("{v}×").into());
            enviar(Orden::Velocidad(v));
        }
    });
    ui.on_rep_calidad_elegir({
        let w = ui.as_weak();
        move |c| {
            let Some(c) = Calidad::desde_texto(c.as_str()) else { return };
            let u = w.upgrade().unwrap();
            let hecho = con_reproduccion(|r| r.cambiar_calidad(c).map(|aviso| (aviso, r.plan().clone())));
            match hecho {
                Some(Ok((aviso, plan))) => {
                    if let Ok(d) = datos() {
                        let _ = calidad::guardar(&d, c); // la ultima calidad elegida se recuerda
                        u.set_calidad_defecto(c.texto().into());
                    }
                    poner_menu(&u, &plan);
                    u.set_rep_aviso(aviso_de(&plan, aviso).into());
                }
                Some(Err(e)) => {
                    eprintln!("reproductor: {e}");
                    u.set_rep_aviso(tr("reproductor-error").into());
                }
                None => {}
            }
        }
    });
    // Ajustes: calidad por defecto (la misma que se guarda al cambiarla con el menu del reproductor)
    ui.on_calidad_defecto_elegir({
        let w = ui.as_weak();
        move |c| {
            let Some(q) = Calidad::desde_texto(c.as_str()) else { return };
            if let Ok(d) = datos() {
                if calidad::guardar(&d, q).is_ok() {
                    w.upgrade().unwrap().set_calidad_defecto(q.texto().into());
                }
            }
        }
    });
    ui.on_rep_cerrar({
        let w = ui.as_weak();
        move || parar(&w.upgrade().unwrap())
    });

    let t = slint::Timer::default();
    let w = ui.as_weak();
    let (visto, apertura, ticks, tam) = (Cell::new(0u64), Cell::new(0u64), Cell::new(0u32), Cell::new((0u32, 0u32)));
    t.start(slint::TimerMode::Repeated, Duration::from_millis(33), move || {
        let Some(u) = w.upgrade() else { return };
        let ap = APERTURA.load(Ordering::SeqCst);
        if apertura.get() != ap {
            apertura.set(ap); // otra reproduccion: sus cuadros empiezan a contar de nuevo
            visto.set(0);
            tam.set((0, 0));
        }
        let n = ticks.get().wrapping_add(1);
        ticks.set(n);
        let mut g = match REP.try_lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let Some(r) = g.as_mut() else { return };
        // tamaño de la zona del video: el motor dibuja a esa medida
        let ventana = u.window();
        let ancho = (ventana.size().width as f32 / ventana.scale_factor()) as u32;
        let medida = (ancho.saturating_sub(MARGENES).max(160) & !1, ALTO_ZONA & !1);
        if tam.get() != medida {
            tam.set(medida);
            r.sesion().enviar(Orden::Tamano(medida.0, medida.1));
        }
        if let Some(c) = r.sesion().cuadro_nuevo(visto.get()) {
            visto.set(c.numero);
            if c.rgb0.len() >= (c.ancho * c.alto * 4) as usize && c.ancho > 0 && c.alto > 0 {
                let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(c.ancho, c.alto);
                for (d, s) in buf.make_mut_bytes().chunks_exact_mut(4).zip(c.rgb0.chunks_exact(4)) {
                    d.copy_from_slice(&[s[0], s[1], s[2], 255]);
                }
                u.set_rep_cuadro(slint::Image::from_rgba8(buf));
                if u.get_rep_estado() == 1 {
                    u.set_rep_estado(2);
                }
            }
        }
        if n % 3 == 0 {
            let e = r.sesion().estado();
            if e.error.is_some() {
                eprintln!("reproductor: {:?}", e.error);
                u.set_rep_estado(3);
            } else {
                u.set_rep_pausa(e.pausa);
                u.set_rep_avance(if e.duracion > 0.0 { (e.posicion / e.duracion) as f32 } else { 0.0 });
                u.set_rep_tiempo(format!("{} / {}", formato(e.posicion), formato(e.duracion)).into());
            }
        }
        if n % 150 == 0 {
            guardar_avance(r); // cada ~5 s: si Brota se cierra de golpe, se pierde poco
        }
        if n % 30 == 0 && r.pulso().is_some() {
            poner_menu(&u, r.plan());
        }
    });
    t
}

#[cfg(test)]
mod pruebas {
    use super::{es_de_red, formato};

    #[test]
    fn los_fallos_de_red_se_distinguen_de_los_demas() {
        assert!(es_de_red("ERROR: Unable to download webpage: <urlopen error [Errno 11001] getaddrinfo failed>"));
        assert!(!es_de_red("no existe el video"));
    }

    #[test]
    fn el_tiempo_se_escribe_como_en_cualquier_reproductor() {
        assert_eq!(formato(0.0), "0:00");
        assert_eq!(formato(84.7), "1:24");
        assert_eq!(formato(3723.0), "1:02:03");
        assert_eq!(formato(f64::NAN), "0:00");
        assert_eq!(formato(-5.0), "0:00");
    }
}
