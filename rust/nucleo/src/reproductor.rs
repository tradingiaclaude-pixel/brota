//! Reproductor propio de Brota (T33, R1c-3a): lo que une la eleccion de calidad (`calidad`), el proxy local de trozos
//! (`proxy`) y el motor de video (`motor`, libmpv). Sin pantalla: la pantalla de Slint (R1c-3b) solo llama a esto.
//!
//! - `planificar` / `menu` / `aviso_datos`: logica pura (que pista abrir, que sale en el menu de calidad, cuanto gasta).
//! - `Adaptador`: la calidad Automatica sube y baja segun el colchon del motor (baja rapido, sube con calma).
//! - `Sesion`: un hilo dueño del motor; recibe ordenes y deja el estado y el ultimo cuadro para que la pantalla los lea.
//! - `Reproduccion`: una sesion con un video de YouTube: registra las pistas en el proxy (con direccion nueva si caducan)
//!   y abre el motor con direcciones de 127.0.0.1, nunca con las de YouTube.
//!
//! Nada de esto manda datos a ningun servicio: el proxy solo pide los trozos del video a los hosts de video de YouTube.
use crate::calidad::{self, Calidad, Capacidad, Codec, Eleccion, Pista};
use crate::motor::{Motor, EV_FIN_ARCHIVO};
use crate::proxy::{Proxy, Renovar};
use serde_json::Value;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- eleccion y menu (logica pura) ----------

/// Lo que se va a abrir y por que.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub eleccion: Eleccion,
    /// Alturas que ofrece este video (de menor a mayor).
    pub alturas: Vec<u32>,
    pub pedida: Calidad,
    /// `Some((pedida, elegida))` si la altura pedida no existe y se usa otra (aviso «No hay 2160p en este video»).
    pub aviso_no_hay: Option<(u32, u32)>,
}

impl Plan {
    pub fn altura(&self) -> u32 {
        self.eleccion.video.altura
    }

    /// Peso de lo que se abre (imagen + sonido), en kbps.
    pub fn kbps(&self) -> f64 {
        self.eleccion.video.kbps + self.eleccion.audio.as_ref().map(|a| a.kbps).unwrap_or(0.0)
    }
}

/// Elige que abrir para la calidad pedida. `None` si el video no trae ninguna pista que se pueda reproducir.
pub fn planificar(info: &Value, pedida: Calidad, cap: Capacidad, ancho_kbps: Option<f64>, max_altura: u32) -> Option<Plan> {
    let eleccion = calidad::elegir(info, pedida, cap, ancho_kbps, max_altura)?;
    let alturas = calidad::alturas(info);
    let elegida = eleccion.video.altura;
    let aviso_no_hay = match pedida {
        Calidad::Altura(q) if q != elegida => Some((q, elegida)),
        _ => None,
    };
    Some(Plan { eleccion, alturas, pedida, aviso_no_hay })
}

/// Una linea del menu de calidad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opcion {
    pub calidad: Calidad,
    /// Lleva la marca ✓.
    pub activa: bool,
}

/// El menu: «Automatica» primero y luego solo las alturas que tiene ESE video, de mayor a menor.
/// Si se pidio una altura que el video no tiene, la marcada es la que de verdad suena (`actual`).
pub fn menu(alturas: &[u32], pedida: Calidad, actual: u32) -> Vec<Opcion> {
    let mut v = vec![Opcion { calidad: Calidad::Auto, activa: pedida == Calidad::Auto }];
    let mut hs: Vec<u32> = alturas.to_vec();
    hs.sort_unstable_by(|a, b| b.cmp(a));
    hs.dedup();
    for h in hs {
        let activa = match pedida {
            Calidad::Auto => false,
            Calidad::Altura(q) => q == h || (!alturas.contains(&q) && h == actual),
        };
        v.push(Opcion { calidad: Calidad::Altura(h), activa });
    }
    v
}

/// «2K y 4K con datos moviles»: gigas por hora si la altura es 1440 o mas (formula del diseno: Mbps x 0,45), con un decimal.
pub fn aviso_datos(altura: u32, kbps: f64) -> Option<f64> {
    if altura < 1440 || kbps <= 0.0 {
        return None;
    }
    Some(((kbps / 1000.0 * 0.45) * 10.0).round() / 10.0)
}

/// Velocidad (kbps) de lo que acaba de bajar: `bytes` en `tiempo`. `None` si no hay datos o el tiempo es ridiculo.
pub fn kbps_de(bytes: u64, tiempo: Duration) -> Option<f64> {
    let s = tiempo.as_secs_f64();
    if bytes == 0 || s < 0.005 {
        return None;
    }
    Some(bytes as f64 * 8.0 / 1000.0 / s)
}

/// Verdad si lo elegido es AV1 y este equipo no lo decodifica con la grafica: gasta mas procesador y bateria.
pub fn av1_sin_ayuda(plan: &Plan, cap: Capacidad) -> bool {
    plan.eleccion.video.codec == Codec::Av1 && !cap.av1_hw
}

/// Cada cuantos segundos se mira el colchon en Automatica.
pub const SEGUNDOS_MUESTRA: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cambio {
    Sube,
    Baja,
}

/// Automatica: se le da el colchon (segundos de video ya descargados por delante) cada 10 s.
/// Baja un escalon si el colchon esta por debajo de 3 s dos veces seguidas; sube uno si pasa de 20 s tres veces
/// seguidas y han pasado al menos 60 s desde el ultimo cambio. Baja rapido, sube con calma.
#[derive(Debug, Default)]
pub struct Adaptador {
    bajos: u32,
    altos: u32,
    desde_cambio: u32,
}

impl Adaptador {
    pub fn muestra(&mut self, colchon: f64) -> Option<Cambio> {
        self.desde_cambio = self.desde_cambio.saturating_add(1);
        if colchon < 3.0 {
            self.bajos += 1;
            self.altos = 0;
        } else if colchon > 20.0 {
            self.altos += 1;
            self.bajos = 0;
        } else {
            self.bajos = 0;
            self.altos = 0;
        }
        let cambio = if self.bajos >= 2 {
            Some(Cambio::Baja)
        } else if self.altos >= 3 && self.desde_cambio >= 6 {
            Some(Cambio::Sube)
        } else {
            None
        };
        if cambio.is_some() {
            *self = Adaptador::default();
        }
        cambio
    }
}

/// Lo que se supone del equipo mientras el motor no diga otra cosa: H.264 por hardware (casi universal) y AV1 por CPU.
pub fn capacidad_probable() -> Capacidad {
    Capacidad { h264_hw: true, av1_hw: false }
}

// ---------- el motor detras de una frontera (para probar sin libmpv) ----------

/// Lo que la sesion necesita del motor. `Motor` (libmpv) lo cumple; las pruebas usan uno falso.
pub trait Mpv: Send + 'static {
    fn orden(&self, a: &[&str]) -> Result<(), String>;
    fn propiedad(&self, k: &str, v: &str) -> Result<(), String>;
    fn leer(&self, k: &str) -> Option<String>;
    fn evento(&self, segundos: f64) -> i32;
    fn hay_cuadro(&self) -> bool;
    fn dibujar(&self, ancho: usize, alto: usize, buf: &mut [u8]) -> Result<(), String>;
}

impl Mpv for Motor {
    fn orden(&self, a: &[&str]) -> Result<(), String> {
        Motor::orden(self, a)
    }
    fn propiedad(&self, k: &str, v: &str) -> Result<(), String> {
        Motor::propiedad(self, k, v)
    }
    fn leer(&self, k: &str) -> Option<String> {
        Motor::leer(self, k)
    }
    fn evento(&self, segundos: f64) -> i32 {
        Motor::evento(self, segundos)
    }
    fn hay_cuadro(&self) -> bool {
        Motor::hay_cuadro(self)
    }
    fn dibujar(&self, ancho: usize, alto: usize, buf: &mut [u8]) -> Result<(), String> {
        Motor::dibujar(self, ancho, alto, buf)
    }
}

/// Carga libmpv (la de los datos de Brota si `ruta` la trae, o la del sistema) y la deja lista para dibujar en memoria.
pub fn crear_motor(ruta: Option<&Path>) -> Result<Motor, String> {
    let mut m = Motor::cargar(ruta)?;
    // las que importan para que funcione: fuera mpv por su cuenta (youtube-dl, scripts, ventana propia)
    for (k, v) in [("ytdl", "no"), ("load-scripts", "no"), ("idle", "yes"), ("keep-open", "yes"), ("force-window", "no")] {
        m.opcion(k, v)?;
    }
    // las que ayudan; si esta version de mpv no las conoce, se sigue sin ellas
    for (k, v) in [("hwdec", "auto-safe"), ("osd-level", "0"), ("sub-auto", "no"), ("audio-display", "no"), ("demuxer-max-bytes", "150MiB"), ("demuxer-readahead-secs", "30")] {
        let _ = m.opcion(k, v);
    }
    m.iniciar()?;
    Ok(m)
}

// ---------- la sesion: un hilo dueño del motor ----------

#[derive(Clone, Debug, PartialEq)]
pub enum Orden {
    /// Abre `video` (y `audio` aparte si lo hay) desde el segundo `inicio`.
    Abrir { video: String, audio: Option<String>, inicio: f64 },
    Pausa(bool),
    /// Ir a un segundo (absoluto).
    Ir(f64),
    /// Saltar tantos segundos (negativo = atras).
    Saltar(f64),
    Velocidad(f64),
    /// 0 a 100.
    Volumen(u32),
    Silencio(bool),
    /// Tamaño en puntos al que dibujar el cuadro (el de la superficie de la pantalla).
    Tamano(u32, u32),
    Cerrar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Estado {
    pub posicion: f64,
    pub duracion: f64,
    pub pausa: bool,
    /// Esperando datos (al abrir o si se vacia el colchon).
    pub cargando: bool,
    pub terminado: bool,
    pub error: Option<String>,
    /// Segundos ya descargados por delante de la posicion.
    pub colchon: f64,
}

impl Default for Estado {
    fn default() -> Self {
        Estado { posicion: 0.0, duracion: 0.0, pausa: false, cargando: false, terminado: false, error: None, colchon: 0.0 }
    }
}

/// Un cuadro dibujado: `ancho` x `alto` puntos, 4 bytes por punto (R, G, B, sin usar).
#[derive(Clone, Debug, Default)]
pub struct Cuadro {
    pub ancho: u32,
    pub alto: u32,
    pub rgb0: Vec<u8>,
    /// Sube con cada cuadro nuevo (para saber si ya se mostro).
    pub numero: u64,
}

pub struct Sesion {
    tx: Sender<Orden>,
    estado: Arc<Mutex<Estado>>,
    cuadro: Arc<Mutex<Cuadro>>,
    hilo: Option<std::thread::JoinHandle<()>>,
}

fn num(m: &impl Mpv, k: &str) -> Option<f64> {
    m.leer(k).and_then(|t| t.trim().parse::<f64>().ok()).filter(|x| x.is_finite())
}

fn si(m: &impl Mpv, k: &str) -> bool {
    m.leer(k).map(|t| t.trim() == "yes").unwrap_or(false)
}

fn abrir_en_motor(m: &impl Mpv, video: &str, audio: Option<&str>, inicio: f64) -> Result<(), String> {
    let mut opciones = format!("start={:.3}", inicio.max(0.0));
    if let Some(a) = audio {
        opciones.push_str(&format!(",audio-file={a}"));
    }
    // mpv 0.38 o mas pide el indice (-1) antes de las opciones; las versiones anteriores no lo llevan
    m.orden(&["loadfile", video, "replace", "-1", &opciones]).or_else(|_| m.orden(&["loadfile", video, "replace", &opciones]))
}

fn hilo(m: impl Mpv, rx: Receiver<Orden>, estado: Arc<Mutex<Estado>>, cuadro: Arc<Mutex<Cuadro>>) {
    let mut tam = (640u32, 360u32);
    let mut hubo_apertura = false;
    let mut ignorar_fin = 0u32; // el cambio de calidad cierra el archivo anterior: ese aviso no es un fin
    let mut ultimo_pulso = Instant::now() - Duration::from_secs(1);
    loop {
        while let Ok(o) = rx.try_recv() {
            let r: Result<(), String> = match o {
                Orden::Cerrar => return,
                Orden::Abrir { video, audio, inicio } => {
                    let r = abrir_en_motor(&m, &video, audio.as_deref(), inicio);
                    if r.is_ok() {
                        if hubo_apertura {
                            ignorar_fin += 1;
                        }
                        hubo_apertura = true;
                        let mut e = estado.lock().unwrap_or_else(|x| x.into_inner());
                        e.cargando = true;
                        e.terminado = false;
                        e.error = None;
                        e.posicion = inicio.max(0.0);
                    }
                    r
                }
                Orden::Pausa(p) => m.propiedad("pause", if p { "yes" } else { "no" }),
                Orden::Ir(s) => m.orden(&["seek", &format!("{:.3}", s.max(0.0)), "absolute"]),
                Orden::Saltar(s) => m.orden(&["seek", &format!("{s:.3}"), "relative"]),
                Orden::Velocidad(v) => m.propiedad("speed", &format!("{:.2}", v.clamp(0.25, 4.0))),
                Orden::Volumen(v) => m.propiedad("volume", &v.min(100).to_string()),
                Orden::Silencio(s) => m.propiedad("mute", if s { "yes" } else { "no" }),
                Orden::Tamano(a, l) => {
                    tam = (a.clamp(16, 3840), l.clamp(16, 2160));
                    Ok(())
                }
            };
            if let Err(e) = r {
                estado.lock().unwrap_or_else(|x| x.into_inner()).error = Some(e);
            }
        }
        if m.evento(0.02) == EV_FIN_ARCHIVO {
            if ignorar_fin > 0 {
                ignorar_fin -= 1;
            } else {
                let mut e = estado.lock().unwrap_or_else(|x| x.into_inner());
                if si(&m, "eof-reached") {
                    e.terminado = true;
                } else if e.error.is_none() {
                    e.error = Some("no se pudo reproducir".into());
                }
                e.cargando = false;
            }
        }
        if m.hay_cuadro() {
            let mut c = cuadro.lock().unwrap_or_else(|x| x.into_inner());
            let n = tam.0 as usize * tam.1 as usize * 4;
            if c.rgb0.len() != n {
                c.rgb0 = vec![0; n];
            }
            let Cuadro { rgb0, .. } = &mut *c;
            if m.dibujar(tam.0 as usize, tam.1 as usize, rgb0).is_ok() {
                c.ancho = tam.0;
                c.alto = tam.1;
                c.numero += 1;
            }
        }
        if ultimo_pulso.elapsed() >= Duration::from_millis(250) {
            ultimo_pulso = Instant::now();
            let pos = num(&m, "time-pos");
            let mut e = estado.lock().unwrap_or_else(|x| x.into_inner());
            if let Some(p) = pos {
                e.posicion = p;
                e.cargando = si(&m, "paused-for-cache");
            }
            if let Some(d) = num(&m, "duration") {
                e.duracion = d;
            }
            e.pausa = si(&m, "pause");
            e.colchon = num(&m, "demuxer-cache-time").map(|t| (t - pos.unwrap_or(0.0)).max(0.0)).unwrap_or(0.0);
        }
    }
}

impl Sesion {
    pub fn iniciar(motor: impl Mpv) -> Sesion {
        let (tx, rx) = channel();
        let estado = Arc::new(Mutex::new(Estado::default()));
        let cuadro = Arc::new(Mutex::new(Cuadro::default()));
        let (e, c) = (estado.clone(), cuadro.clone());
        let hilo = std::thread::spawn(move || hilo(motor, rx, e, c));
        Sesion { tx, estado, cuadro, hilo: Some(hilo) }
    }

    pub fn enviar(&self, o: Orden) {
        let _ = self.tx.send(o);
    }

    pub fn estado(&self) -> Estado {
        self.estado.lock().unwrap_or_else(|x| x.into_inner()).clone()
    }

    /// El ultimo cuadro, si es mas nuevo que `visto` (el `numero` del ultimo que se mostro).
    pub fn cuadro_nuevo(&self, visto: u64) -> Option<Cuadro> {
        let c = self.cuadro.lock().unwrap_or_else(|x| x.into_inner());
        (c.numero > visto && !c.rgb0.is_empty()).then(|| c.clone())
    }
}

impl Drop for Sesion {
    fn drop(&mut self) {
        let _ = self.tx.send(Orden::Cerrar);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

// ---------- una reproduccion: un video de YouTube con su proxy ----------

/// Vuelve a preguntar a yt-dlp por el video (la direccion de YouTube caduca a las ~6 horas). Se usa en un hilo del proxy.
pub type Extraer = Arc<dyn Fn() -> Result<Value, String> + Send + Sync>;

fn pistas_de(info: &Value) -> Vec<Pista> {
    let mut v = calidad::pistas_video(info);
    v.extend(calidad::pistas_audio(info));
    v.extend(calidad::pistas_combinadas(info));
    v
}

/// Como se abre un video.
#[derive(Clone, Copy, Debug)]
pub struct Apertura {
    pub pedida: Calidad,
    pub cap: Capacidad,
    /// Tope de altura (la de la pantalla).
    pub max_altura: u32,
    /// Segundo desde el que empezar.
    pub inicio: f64,
    /// Velocidad medida de la conexion (kbps), si se midio: la usa Automatica para no pasarse.
    pub ancho_kbps: Option<f64>,
}

pub struct Reproduccion {
    sesion: Sesion,
    proxy: Arc<Proxy>,
    info: Value,
    extraer: Extraer,
    cap: Capacidad,
    max_altura: u32,
    ancho_kbps: Option<f64>,
    plan: Plan,
    direcciones: Vec<String>,
    adaptador: Adaptador,
    ultima_muestra: Instant,
}

impl Reproduccion {
    /// Abre el video con la calidad pedida, desde el segundo `inicio`.
    pub fn abrir(motor: impl Mpv, proxy: Arc<Proxy>, info: Value, extraer: Extraer, ap: Apertura) -> Result<Reproduccion, String> {
        let Apertura { pedida, cap, max_altura, inicio, ancho_kbps } = ap;
        let plan = planificar(&info, pedida, cap, ancho_kbps, max_altura).ok_or("este video no trae ninguna calidad que se pueda reproducir")?;
        let mut r = Reproduccion {
            sesion: Sesion::iniciar(motor),
            proxy,
            info,
            extraer,
            cap,
            max_altura,
            ancho_kbps,
            plan: plan.clone(),
            direcciones: vec![],
            adaptador: Adaptador::default(),
            ultima_muestra: Instant::now(),
        };
        r.poner(plan, inicio)?;
        Ok(r)
    }

    fn direccion(&mut self, p: &Pista) -> Result<String, String> {
        let (id, ext) = (p.id.clone(), self.extraer.clone());
        let renovar: Renovar = Arc::new(move || {
            let info = ext().ok()?;
            pistas_de(&info).into_iter().find(|x| x.id == id).map(|x| x.url)
        });
        let d = self.proxy.registrar(&p.url, Some(renovar))?;
        self.direcciones.push(d.clone());
        Ok(d)
    }

    fn soltar_direcciones(&mut self) {
        for d in self.direcciones.drain(..) {
            self.proxy.olvidar(&d);
        }
    }

    /// Registra las direcciones de la jugada nueva ANTES de soltar las viejas: si el registro falla, el motor sigue con las que ya tenia.
    fn poner(&mut self, plan: Plan, inicio: f64) -> Result<(), String> {
        let viejas = std::mem::take(&mut self.direcciones);
        let video = plan.eleccion.video.clone();
        let audio = plan.eleccion.audio.clone();
        let registro = self.direccion(&video).and_then(|v| match audio {
            Some(a) => self.direccion(&a).map(|d| (v.clone(), Some(d))),
            None => Ok((v.clone(), None)),
        });
        match registro {
            Ok((v, a)) => {
                for d in viejas {
                    self.proxy.olvidar(&d);
                }
                self.plan = plan;
                self.sesion.enviar(Orden::Abrir { video: v, audio: a, inicio });
                Ok(())
            }
            Err(e) => {
                self.soltar_direcciones(); // las nuevas, a medio registrar
                self.direcciones = viejas;
                Err(e)
            }
        }
    }

    /// Cambia la calidad en el segundo en que va (uno o dos segundos de corte). Devuelve el aviso «No hay X, se ve en Y», si toca.
    pub fn cambiar_calidad(&mut self, c: Calidad) -> Result<Option<(u32, u32)>, String> {
        let inicio = self.sesion.estado().posicion;
        let plan = planificar(&self.info, c, self.cap, self.ancho_kbps, self.max_altura).ok_or("sin calidades")?;
        let aviso = plan.aviso_no_hay;
        self.poner(plan, inicio)?;
        self.adaptador = Adaptador::default();
        Ok(aviso)
    }

    /// Para llamar a menudo (cada segundo, por ejemplo): en Automatica, cada 10 s mira el colchon y, si toca, cambia un escalon.
    /// Devuelve la altura nueva si cambio.
    pub fn pulso(&mut self) -> Option<u32> {
        if self.plan.pedida != Calidad::Auto || self.ultima_muestra.elapsed() < Duration::from_secs(SEGUNDOS_MUESTRA) {
            return None;
        }
        self.ultima_muestra = Instant::now();
        let e = self.sesion.estado();
        if e.pausa || e.terminado || (e.cargando && e.posicion == 0.0) {
            return None;
        }
        let nueva = match self.adaptador.muestra(e.colchon)? {
            Cambio::Baja => calidad::vecina(&self.plan.alturas, self.plan.altura(), false)?,
            Cambio::Sube => calidad::vecina(&self.plan.alturas, self.plan.altura(), true).filter(|h| *h <= self.max_altura)?,
        };
        let plan = planificar(&self.info, Calidad::Altura(nueva), self.cap, self.ancho_kbps, self.max_altura)?;
        // sigue siendo Automatica aunque se abra una altura concreta
        let mut plan = plan;
        plan.pedida = Calidad::Auto;
        plan.aviso_no_hay = None;
        let altura = plan.altura();
        self.poner(plan, e.posicion).ok()?;
        Some(altura)
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn sesion(&self) -> &Sesion {
        &self.sesion
    }
}

impl Drop for Reproduccion {
    fn drop(&mut self) {
        self.soltar_direcciones();
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn la_velocidad_se_calcula_de_lo_bajado() {
        assert_eq!(kbps_de(1_000_000, Duration::from_secs(1)), Some(8000.0));
        assert_eq!(kbps_de(0, Duration::from_secs(1)), None);
        assert_eq!(kbps_de(1_000_000, Duration::ZERO), None);
    }

    use super::*;
    use serde_json::json;

    fn f(id: &str, h: u32, vcodec: &str, acodec: &str, tbr: f64) -> Value {
        json!({"format_id": id, "url": format!("https://rr1.googlevideo.com/{id}"), "protocol": "https", "height": h, "vcodec": vcodec, "acodec": acodec, "tbr": tbr, "abr": tbr})
    }

    fn video() -> Value {
        json!({"formats": [
            f("a1", 0, "none", "mp4a", 130.0),
            f("v144", 144, "avc1", "none", 67.0),
            f("v360", 360, "avc1", "none", 449.0),
            f("v720", 720, "avc1", "none", 2402.0),
            f("v1080", 1080, "avc1", "none", 4231.0),
            f("v1440", 1440, "av01", "none", 13983.0),
            f("v2160", 2160, "vp09", "none", 24632.0),
        ]})
    }

    #[test]
    fn el_plan_trae_pista_de_imagen_y_de_sonido() {
        let p = planificar(&video(), Calidad::Altura(1080), capacidad_probable(), None, 2160).unwrap();
        assert_eq!(p.altura(), 1080);
        assert_eq!(p.eleccion.audio.as_ref().unwrap().id, "a1");
        assert_eq!(p.aviso_no_hay, None);
        assert_eq!(p.alturas, vec![144, 360, 720, 1080, 1440, 2160]);
        assert!((p.kbps() - (4231.0 + 130.0)).abs() < 0.01);
    }

    #[test]
    fn una_altura_que_no_existe_baja_a_la_mas_cercana_y_avisa() {
        let p = planificar(&video(), Calidad::Altura(480), capacidad_probable(), None, 2160).unwrap();
        assert_eq!(p.altura(), 360);
        assert_eq!(p.aviso_no_hay, Some((480, 360)));
        let p = planificar(&video(), Calidad::Altura(2160), capacidad_probable(), None, 2160).unwrap();
        assert_eq!((p.altura(), p.aviso_no_hay), (2160, None));
    }

    #[test]
    fn un_video_sin_pistas_no_se_planifica() {
        assert!(planificar(&json!({"formats": []}), Calidad::Auto, capacidad_probable(), None, 2160).is_none());
        assert!(planificar(&json!({}), Calidad::Auto, capacidad_probable(), None, 2160).is_none());
    }

    #[test]
    fn el_menu_pone_automatica_primero_y_solo_las_alturas_del_video() {
        let m = menu(&[144, 360, 720, 1080], Calidad::Altura(720), 720);
        let cs: Vec<Calidad> = m.iter().map(|o| o.calidad).collect();
        assert_eq!(cs, vec![Calidad::Auto, Calidad::Altura(1080), Calidad::Altura(720), Calidad::Altura(360), Calidad::Altura(144)]);
        assert_eq!(m.iter().filter(|o| o.activa).count(), 1);
        assert!(m[2].activa);
        // sin 1440 en la lista no sale esa linea (se oculta, no se deshabilita)
        assert!(!cs.contains(&Calidad::Altura(1440)));
    }

    #[test]
    fn el_menu_marca_automatica_o_la_que_suena_si_la_pedida_no_existe() {
        let m = menu(&[360, 720], Calidad::Auto, 720);
        assert!(m[0].activa && m.iter().filter(|o| o.activa).count() == 1);
        let m = menu(&[360, 720], Calidad::Altura(2160), 720);
        assert!(!m[0].activa);
        assert!(m.iter().find(|o| o.calidad == Calidad::Altura(720)).unwrap().activa);
        assert_eq!(m.iter().filter(|o| o.activa).count(), 1);
    }

    #[test]
    fn el_aviso_de_datos_solo_sale_en_2k_y_4k() {
        assert_eq!(aviso_datos(1080, 4000.0), None);
        assert_eq!(aviso_datos(1440, 10_000.0), Some(4.5)); // el ejemplo del diseno: ~4,5 GB por hora
        assert_eq!(aviso_datos(2160, 24_762.0), Some(11.1));
        assert_eq!(aviso_datos(2160, 0.0), None);
    }

    #[test]
    fn automatica_baja_rapido_y_sube_con_calma() {
        let mut a = Adaptador::default();
        assert_eq!(a.muestra(1.0), None);
        assert_eq!(a.muestra(2.0), Some(Cambio::Baja)); // dos seguidas por debajo de 3 s
        // un colchon normal en medio corta la racha
        assert_eq!(a.muestra(1.0), None);
        assert_eq!(a.muestra(10.0), None);
        assert_eq!(a.muestra(1.0), None);
        // sube solo tras 3 muestras altas y pasado un minuto desde el cambio
        let mut b = Adaptador::default();
        let mut r = vec![];
        for _ in 0..8 {
            r.push(b.muestra(25.0));
        }
        assert_eq!(r.iter().position(|c| *c == Some(Cambio::Sube)), Some(5)); // la 6.ª muestra = 60 s
        assert!(r[..5].iter().all(|c| c.is_none()));
    }

    // ---- motor falso ----

    #[derive(Clone, Default)]
    struct Falso {
        ordenes: Arc<Mutex<Vec<Vec<String>>>>,
        props: Arc<Mutex<Vec<(String, String)>>>,
        valores: Arc<Mutex<std::collections::HashMap<String, String>>>,
        rechazar_indice: bool,
        cuadros: Arc<Mutex<u32>>,
    }

    impl Mpv for Falso {
        fn orden(&self, a: &[&str]) -> Result<(), String> {
            if self.rechazar_indice && a.len() == 5 && a[0] == "loadfile" {
                return Err("orden rechazada (-5)".into());
            }
            self.ordenes.lock().unwrap().push(a.iter().map(|x| x.to_string()).collect());
            Ok(())
        }
        fn propiedad(&self, k: &str, v: &str) -> Result<(), String> {
            self.props.lock().unwrap().push((k.into(), v.into()));
            Ok(())
        }
        fn leer(&self, k: &str) -> Option<String> {
            self.valores.lock().unwrap().get(k).cloned()
        }
        fn evento(&self, s: f64) -> i32 {
            std::thread::sleep(Duration::from_secs_f64(s.min(0.02)));
            0
        }
        fn hay_cuadro(&self) -> bool {
            let mut n = self.cuadros.lock().unwrap();
            if *n > 0 {
                *n -= 1;
                true
            } else {
                false
            }
        }
        fn dibujar(&self, ancho: usize, alto: usize, buf: &mut [u8]) -> Result<(), String> {
            assert!(buf.len() >= ancho * alto * 4);
            buf.iter_mut().for_each(|b| *b = 7);
            Ok(())
        }
    }

    fn espera(mut cond: impl FnMut() -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(5) {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    fn proxy() -> Arc<Proxy> {
        Arc::new(Proxy::arrancar().unwrap())
    }

    fn extraer_fijo() -> Extraer {
        Arc::new(|| Ok(video()))
    }

    #[test]
    fn el_motor_solo_recibe_direcciones_locales_nunca_las_de_youtube() {
        let m = Falso::default();
        let ord = m.ordenes.clone();
        let r = Reproduccion::abrir(m, proxy(), video(), extraer_fijo(), Apertura { pedida: Calidad::Altura(1080), cap: capacidad_probable(), max_altura: 2160, inicio: 0.0, ancho_kbps: None }).unwrap();
        assert!(espera(|| !ord.lock().unwrap().is_empty()));
        let o = ord.lock().unwrap()[0].clone();
        assert_eq!(&o[..3], &["loadfile".to_string(), o[1].clone(), "replace".to_string()]);
        assert!(o[1].starts_with("http://127.0.0.1:"), "{o:?}");
        let opciones = o.last().unwrap();
        assert!(opciones.contains("start=0.000") && opciones.contains("audio-file=http://127.0.0.1:"), "{opciones}");
        assert!(!o.join(" ").contains("googlevideo"), "el motor no debe ver direcciones de YouTube");
        drop(r);
    }

    #[test]
    fn con_un_mpv_antiguo_se_abre_sin_el_indice() {
        let m = Falso { rechazar_indice: true, ..Default::default() };
        let ord = m.ordenes.clone();
        let _r = Reproduccion::abrir(m, proxy(), video(), extraer_fijo(), Apertura { pedida: Calidad::Altura(720), cap: capacidad_probable(), max_altura: 2160, inicio: 5.5, ancho_kbps: None }).unwrap();
        assert!(espera(|| !ord.lock().unwrap().is_empty()));
        let o = ord.lock().unwrap()[0].clone();
        assert_eq!(o.len(), 4);
        assert!(o[3].contains("start=5.500"));
    }

    #[test]
    fn cambiar_de_calidad_reabre_en_el_mismo_segundo_y_suelta_las_direcciones_viejas() {
        let m = Falso::default();
        let (ord, vals) = (m.ordenes.clone(), m.valores.clone());
        let mut r = Reproduccion::abrir(m, proxy(), video(), extraer_fijo(), Apertura { pedida: Calidad::Altura(1080), cap: capacidad_probable(), max_altura: 2160, inicio: 0.0, ancho_kbps: None }).unwrap();
        assert!(espera(|| ord.lock().unwrap().len() == 1));
        vals.lock().unwrap().insert("time-pos".into(), "42.5".into());
        assert!(espera(|| r.sesion().estado().posicion == 42.5));
        let aviso = r.cambiar_calidad(Calidad::Altura(480)).unwrap();
        assert_eq!(aviso, Some((480, 360)));
        assert_eq!(r.plan().altura(), 360);
        assert!(espera(|| ord.lock().unwrap().len() == 2));
        let o = ord.lock().unwrap()[1].clone();
        assert!(o.last().unwrap().starts_with("start=42.500"), "{o:?}");
        // las dos direcciones nuevas (imagen y sonido) son otras
        assert_ne!(o[1], ord.lock().unwrap()[0][1]);
    }

    #[test]
    fn si_el_registro_falla_el_motor_sigue_con_las_direcciones_viejas() {
        let m = Falso::default();
        let ord = m.ordenes.clone();
        let mut info = video();
        // la pista de 360p apunta a un sitio que el proxy no deja: registrar falla
        info["formats"][2]["url"] = json!("https://malo.example.com/v360");
        let mut r = Reproduccion::abrir(m, proxy(), info, extraer_fijo(), Apertura { pedida: Calidad::Altura(1080), cap: capacidad_probable(), max_altura: 2160, inicio: 0.0, ancho_kbps: None }).unwrap();
        assert!(espera(|| ord.lock().unwrap().len() == 1));
        let antes = r.direcciones.clone();
        let altura = r.plan().altura();
        assert!(r.cambiar_calidad(Calidad::Altura(360)).is_err());
        assert_eq!(r.direcciones, antes, "las direcciones viejas siguen registradas");
        assert_eq!(r.plan().altura(), altura);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(ord.lock().unwrap().len(), 1, "no se reabrio nada");
    }

    #[test]
    fn la_sesion_deja_el_estado_y_los_cuadros() {
        let m = Falso::default();
        let (vals, cuadros) = (m.valores.clone(), m.cuadros.clone());
        {
            let mut v = vals.lock().unwrap();
            v.insert("time-pos".into(), "3.0".into());
            v.insert("duration".into(), "100.0".into());
            v.insert("pause".into(), "yes".into());
            v.insert("demuxer-cache-time".into(), "13.0".into());
        }
        let s = Sesion::iniciar(m);
        s.enviar(Orden::Tamano(320, 180));
        *cuadros.lock().unwrap() = 2;
        assert!(espera(|| s.estado().duracion == 100.0));
        let e = s.estado();
        assert_eq!((e.posicion, e.pausa), (3.0, true));
        assert!((e.colchon - 10.0).abs() < 1e-9);
        assert!(espera(|| s.cuadro_nuevo(0).is_some()));
        let c = s.cuadro_nuevo(0).unwrap();
        assert_eq!((c.ancho, c.alto), (320, 180));
        assert_eq!(c.rgb0.len(), 320 * 180 * 4);
        assert!(c.rgb0.iter().all(|b| *b == 7));
        assert!(s.cuadro_nuevo(c.numero + 100).is_none());
    }

    #[test]
    fn las_ordenes_llegan_al_motor() {
        let m = Falso::default();
        let (props, ord) = (m.props.clone(), m.ordenes.clone());
        let s = Sesion::iniciar(m);
        s.enviar(Orden::Pausa(true));
        s.enviar(Orden::Volumen(250));
        s.enviar(Orden::Silencio(true));
        s.enviar(Orden::Velocidad(9.0));
        s.enviar(Orden::Saltar(-10.0));
        s.enviar(Orden::Ir(30.0));
        assert!(espera(|| ord.lock().unwrap().len() == 2 && props.lock().unwrap().len() == 4));
        let p = props.lock().unwrap().clone();
        assert!(p.contains(&("pause".into(), "yes".into())));
        assert!(p.contains(&("volume".into(), "100".into()))); // el tope es 100
        assert!(p.contains(&("mute".into(), "yes".into())));
        assert!(p.contains(&("speed".into(), "4.00".into()))); // el tope es 4x
        let o = ord.lock().unwrap().clone();
        assert_eq!(o[0], vec!["seek", "-10.000", "relative"]);
        assert_eq!(o[1], vec!["seek", "30.000", "absolute"]);
    }

    #[test]
    fn una_orden_rechazada_deja_el_error_en_el_estado() {
        struct Malo;
        impl Mpv for Malo {
            fn orden(&self, _: &[&str]) -> Result<(), String> {
                Err("no".into())
            }
            fn propiedad(&self, _: &str, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn leer(&self, _: &str) -> Option<String> {
                None
            }
            fn evento(&self, _: f64) -> i32 {
                std::thread::sleep(Duration::from_millis(10));
                0
            }
            fn hay_cuadro(&self) -> bool {
                false
            }
            fn dibujar(&self, _: usize, _: usize, _: &mut [u8]) -> Result<(), String> {
                Ok(())
            }
        }
        let s = Sesion::iniciar(Malo);
        s.enviar(Orden::Abrir { video: "http://127.0.0.1:1/v/x".into(), audio: None, inicio: 0.0 });
        assert!(espera(|| s.estado().error.is_some()));
    }

    #[test]
    fn al_soltar_la_sesion_el_hilo_termina() {
        let t = Instant::now();
        drop(Sesion::iniciar(Falso::default()));
        assert!(t.elapsed() < Duration::from_secs(2));
    }

    /// Prueba real (la CI pone BROTA_LIBMPV): la sesion abre con `crear_motor`, el video avanza y llegan cuadros con imagen.
    /// Usa un video sintetico de ffmpeg, sin red: comprueba la orden `loadfile` con opciones en la version real de mpv.
    #[test]
    fn con_libmpv_real_abre_avanza_y_dibuja() {
        let Some(ruta) = std::env::var_os("BROTA_LIBMPV") else {
            eprintln!("BROTA_LIBMPV sin definir: prueba del motor omitida");
            return;
        };
        let mut m = Motor::cargar(Some(Path::new(&ruta))).unwrap();
        for (k, v) in [("ytdl", "no"), ("keep-open", "yes"), ("idle", "yes"), ("ao", "null"), ("hwdec", "no")] {
            m.opcion(k, v).unwrap();
        }
        m.iniciar().unwrap();
        let s = Sesion::iniciar(m);
        s.enviar(Orden::Tamano(320, 240));
        s.enviar(Orden::Abrir { video: "av://lavfi:testsrc=size=320x240:rate=30:duration=20".into(), audio: None, inicio: 0.0 });
        assert!(espera_larga(|| s.cuadro_nuevo(0).map(|c| c.rgb0.iter().step_by(4).any(|b| *b > 40)).unwrap_or(false)), "sin cuadros con imagen: {:?}", s.estado());
        s.enviar(Orden::Pausa(true));
        assert!(espera_larga(|| s.estado().pausa));
        s.enviar(Orden::Pausa(false));
        // al cambiar de calidad el archivo anterior se cierra: no debe contar como error ni como fin
        s.enviar(Orden::Abrir { video: "av://lavfi:testsrc=size=320x240:rate=30:duration=20".into(), audio: None, inicio: 2.0 });
        assert!(espera_larga(|| s.estado().posicion >= 2.0), "no avanza: {:?}", s.estado());
        let e = s.estado();
        assert!(e.error.is_none() && !e.terminado, "{e:?}");
    }

    fn espera_larga(mut cond: impl FnMut() -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(30) {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn la_pista_vieja_se_renueva_con_la_misma_pista_del_video_nuevo() {
        // la direccion nueva sale de la misma pista (mismo format_id) de una extraccion nueva
        let nuevo = json!({"formats": [
            {"format_id": "v1080", "url": "https://rr9.googlevideo.com/nueva", "protocol": "https", "height": 1080, "vcodec": "avc1", "acodec": "none", "tbr": 4231.0}
        ]});
        let pistas = pistas_de(&nuevo);
        assert_eq!(pistas.iter().find(|p| p.id == "v1080").unwrap().url, "https://rr9.googlevideo.com/nueva");
        assert!(pistas.iter().all(|p| crate::proxy::host_permitido(&p.url)));
    }
}
