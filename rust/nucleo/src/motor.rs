//! Motor de video del reproductor propio (T33, F0): libmpv cargada en ejecucion y dibujo por software.
//! Nunca se enlaza: si la biblioteca no esta, `Motor::cargar` da un error y Brota sigue viva (usa el navegador).
//! Licencia: se usa una compilacion LGPL de libmpv, como biblioteca aparte y reemplazable.
//! El dibujo va a un buffer de memoria (`rgb0`): la pantalla lo convierte en imagen. Sin OpenGL ni ventana hija.
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;

type Handle = *mut c_void;

#[repr(C)]
struct Param {
    tipo: c_int,
    dato: *mut c_void,
}

#[repr(C)]
struct Evento {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}

// mpv/render.h
const PARAM_FIN: c_int = 0;
const PARAM_API: c_int = 1;
const PARAM_SW_TAM: c_int = 17;
const PARAM_SW_FORMATO: c_int = 18;
const PARAM_SW_PASO: c_int = 19;
const PARAM_SW_PUNTERO: c_int = 20;
const ACTUALIZAR_CUADRO: u64 = 1;
// mpv/client.h: eventos
pub const EV_NINGUNO: i32 = 0;
pub const EV_FIN_ARCHIVO: i32 = 7;
pub const EV_VIDEO_LISTO: i32 = 17;

type FCrear = unsafe extern "C" fn() -> Handle;
type FOpcion = unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int;
type FIniciar = unsafe extern "C" fn(Handle) -> c_int;
type FOrden = unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int;
type FCtxCrear = unsafe extern "C" fn(*mut *mut c_void, Handle, *mut Param) -> c_int;
type FCtxDibujar = unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int;
type FCtxActualizar = unsafe extern "C" fn(*mut c_void) -> u64;
type FCtxLiberar = unsafe extern "C" fn(*mut c_void);
type FDestruir = unsafe extern "C" fn(Handle);
type FEvento = unsafe extern "C" fn(Handle, f64) -> *mut Evento;
type FLeer = unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char;
type FLiberar = unsafe extern "C" fn(*mut c_void);

struct Api {
    opcion: FOpcion,
    propiedad: FOpcion,
    iniciar: FIniciar,
    orden: FOrden,
    ctx_crear: FCtxCrear,
    ctx_dibujar: FCtxDibujar,
    ctx_actualizar: FCtxActualizar,
    ctx_liberar: FCtxLiberar,
    destruir: FDestruir,
    evento: FEvento,
    leer: FLeer,
    liberar: FLiberar,
}

pub struct Motor {
    api: Api,
    h: Handle,
    ctx: *mut c_void,
    _lib: Library, // la ultima en soltarse
}

// libmpv se puede usar desde otro hilo si no se llama a la vez desde dos: el dueño lo guarda tras un Mutex.
unsafe impl Send for Motor {}

/// Nombres con los que buscar libmpv en cada sistema, de mas nuevo a mas viejo.
pub fn nombres_de_biblioteca() -> &'static [&'static str] {
    if cfg!(windows) {
        &["libmpv-2.dll", "mpv-2.dll", "mpv-1.dll"]
    } else if cfg!(target_os = "macos") {
        &["libmpv.2.dylib", "libmpv.dylib"]
    } else {
        &["libmpv.so.2", "libmpv.so.1", "libmpv.so"]
    }
}

fn c(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "texto con un byte nulo".to_string())
}

impl Motor {
    /// Carga libmpv (`ruta` = el archivo, o `None` para buscarla por su nombre en el sistema).
    pub fn cargar(ruta: Option<&Path>) -> Result<Motor, String> {
        let lib = unsafe {
            match ruta {
                Some(r) => Library::new(r).map_err(|e| format!("libmpv: {e}"))?,
                None => {
                    let mut ultimo = String::from("libmpv no esta instalada");
                    let mut hallada = None;
                    for n in nombres_de_biblioteca() {
                        match Library::new(n) {
                            Ok(l) => {
                                hallada = Some(l);
                                break;
                            }
                            Err(e) => ultimo = format!("libmpv: {e}"),
                        }
                    }
                    hallada.ok_or(ultimo)?
                }
            }
        };
        macro_rules! f {
            ($n:literal) => {
                unsafe { *lib.get($n).map_err(|e| format!("libmpv sin {}: {e}", String::from_utf8_lossy($n)))? }
            };
        }
        let crear: FCrear = f!(b"mpv_create\0");
        let api = Api {
            opcion: f!(b"mpv_set_option_string\0"),
            propiedad: f!(b"mpv_set_property_string\0"),
            iniciar: f!(b"mpv_initialize\0"),
            orden: f!(b"mpv_command\0"),
            ctx_crear: f!(b"mpv_render_context_create\0"),
            ctx_dibujar: f!(b"mpv_render_context_render\0"),
            ctx_actualizar: f!(b"mpv_render_context_update\0"),
            ctx_liberar: f!(b"mpv_render_context_free\0"),
            destruir: f!(b"mpv_terminate_destroy\0"),
            evento: f!(b"mpv_wait_event\0"),
            leer: f!(b"mpv_get_property_string\0"),
            liberar: f!(b"mpv_free\0"),
        };
        let h = unsafe { crear() };
        if h.is_null() {
            return Err("libmpv no pudo crear el reproductor".into());
        }
        let mut m = Motor { api, h, ctx: std::ptr::null_mut(), _lib: lib };
        // el dibujo va a memoria; sin teclado, raton ni terminal de mpv
        for (k, v) in [("vo", "libmpv"), ("input-default-bindings", "no"), ("input-vo-keyboard", "no"), ("osc", "no"), ("terminal", "no"), ("config", "no")] {
            m.opcion(k, v)?;
        }
        Ok(m)
    }

    /// Una opcion; solo antes de `iniciar`.
    pub fn opcion(&mut self, k: &str, v: &str) -> Result<(), String> {
        let (k, v) = (c(k)?, c(v)?);
        let r = unsafe { (self.api.opcion)(self.h, k.as_ptr(), v.as_ptr()) };
        if r < 0 { Err(format!("opcion rechazada ({r})")) } else { Ok(()) }
    }

    /// Pone en marcha el motor y crea el dibujo por software.
    pub fn iniciar(&mut self) -> Result<(), String> {
        let r = unsafe { (self.api.iniciar)(self.h) };
        if r < 0 {
            return Err(format!("libmpv no arranca ({r})"));
        }
        let api = c("sw")?;
        let mut ps = [Param { tipo: PARAM_API, dato: api.as_ptr() as *mut c_void }, Param { tipo: PARAM_FIN, dato: std::ptr::null_mut() }];
        let mut ctx: *mut c_void = std::ptr::null_mut();
        let r = unsafe { (self.api.ctx_crear)(&mut ctx, self.h, ps.as_mut_ptr()) };
        if r < 0 || ctx.is_null() {
            return Err(format!("libmpv sin dibujo por software ({r})"));
        }
        self.ctx = ctx;
        Ok(())
    }

    pub fn propiedad(&self, k: &str, v: &str) -> Result<(), String> {
        let (k, v) = (c(k)?, c(v)?);
        let r = unsafe { (self.api.propiedad)(self.h, k.as_ptr(), v.as_ptr()) };
        if r < 0 { Err(format!("propiedad rechazada ({r})")) } else { Ok(()) }
    }

    pub fn leer(&self, k: &str) -> Option<String> {
        let k = c(k).ok()?;
        let p = unsafe { (self.api.leer)(self.h, k.as_ptr()) };
        if p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { (self.api.liberar)(p as *mut c_void) };
        Some(s)
    }

    /// Una orden de mpv: `orden(&["loadfile", "<url>"])`.
    pub fn orden(&self, args: &[&str]) -> Result<(), String> {
        let cs: Vec<CString> = args.iter().map(|a| c(a)).collect::<Result<_, _>>()?;
        let mut ps: Vec<*const c_char> = cs.iter().map(|x| x.as_ptr()).collect();
        ps.push(std::ptr::null());
        let r = unsafe { (self.api.orden)(self.h, ps.as_mut_ptr()) };
        if r < 0 { Err(format!("orden rechazada ({r})")) } else { Ok(()) }
    }

    /// Espera un evento hasta `segundos`; devuelve su numero (`EV_NINGUNO` si no llego ninguno).
    pub fn evento(&self, segundos: f64) -> i32 {
        let e = unsafe { (self.api.evento)(self.h, segundos) };
        if e.is_null() { EV_NINGUNO } else { unsafe { (*e).id } }
    }

    /// Si hay un cuadro nuevo listo para dibujar.
    pub fn hay_cuadro(&self) -> bool {
        !self.ctx.is_null() && unsafe { (self.api.ctx_actualizar)(self.ctx) } & ACTUALIZAR_CUADRO != 0
    }

    /// Dibuja el cuadro actual en `buf` (ancho x alto, 4 bytes por punto: R, G, B, sin usar).
    pub fn dibujar(&self, ancho: usize, alto: usize, buf: &mut [u8]) -> Result<(), String> {
        if self.ctx.is_null() {
            return Err("sin iniciar".into());
        }
        if buf.len() < ancho * alto * 4 {
            return Err("buffer pequeño".into());
        }
        let mut tam = [ancho as c_int, alto as c_int];
        let formato = c("rgb0")?;
        let mut paso: usize = ancho * 4;
        let mut ps = [
            Param { tipo: PARAM_SW_TAM, dato: tam.as_mut_ptr() as *mut c_void },
            Param { tipo: PARAM_SW_FORMATO, dato: formato.as_ptr() as *mut c_void },
            Param { tipo: PARAM_SW_PASO, dato: &mut paso as *mut usize as *mut c_void },
            Param { tipo: PARAM_SW_PUNTERO, dato: buf.as_mut_ptr() as *mut c_void },
            Param { tipo: PARAM_FIN, dato: std::ptr::null_mut() },
        ];
        let r = unsafe { (self.api.ctx_dibujar)(self.ctx, ps.as_mut_ptr()) };
        if r < 0 { Err(format!("no pude dibujar ({r})")) } else { Ok(()) }
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        unsafe {
            if !self.ctx.is_null() {
                (self.api.ctx_liberar)(self.ctx);
            }
            (self.api.destruir)(self.h);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_la_biblioteca_da_error_y_no_se_cae() {
        let r = Motor::cargar(Some(Path::new("no-existe-libmpv.dll")));
        assert!(r.is_err());
    }

    /// Prueba real (la CI pone BROTA_LIBMPV con la ruta de libmpv): reproduce un video sintetico de ffmpeg,
    /// dibuja cuadros en memoria y mira que tengan imagen y cambien con el tiempo.
    #[test]
    fn dibuja_cuadros_reales() {
        let Some(ruta) = std::env::var_os("BROTA_LIBMPV") else {
            eprintln!("BROTA_LIBMPV sin definir: prueba del motor omitida");
            return;
        };
        let mut m = Motor::cargar(Some(Path::new(&ruta))).unwrap();
        m.opcion("ao", "null").unwrap();
        m.opcion("hwdec", "no").unwrap();
        m.iniciar().unwrap();
        m.orden(&["loadfile", "av://lavfi:testsrc=size=320x240:rate=30:duration=4"]).unwrap();
        let (an, al) = (320usize, 240usize);
        let mut buf = vec![0u8; an * al * 4];
        let mut con_imagen = 0;
        let mut distintos = 0;
        let mut anterior: Vec<u8> = vec![];
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs() < 30 && con_imagen < 6 {
            let ev = m.evento(0.05);
            if ev == EV_FIN_ARCHIVO {
                break;
            }
            if m.hay_cuadro() {
                m.dibujar(an, al, &mut buf).unwrap();
                if buf.iter().step_by(4).any(|b| *b > 40) {
                    con_imagen += 1;
                    if !anterior.is_empty() && anterior != buf {
                        distintos += 1;
                    }
                    anterior = buf.clone();
                }
            }
        }
        eprintln!("cuadros con imagen: {con_imagen}, distintos entre si: {distintos}");
        assert!(con_imagen >= 6, "libmpv no dibujo cuadros con imagen");
        assert!(distintos >= 1, "los cuadros no cambian: el video no avanza");
        // ya hay tamaño de video y se puede leer una propiedad
        assert!(m.leer("video-params/w").is_some() || m.leer("width").is_some());
    }
}
