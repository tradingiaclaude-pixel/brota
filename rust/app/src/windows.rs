//! La ventana de Windows: WebView2, el visor que trae Windows 11 y que usa la version de Python a traves de pywebview.
//! Guarda en la misma carpeta (`ventana`) y con la misma direccion: los ajustes y lo aprendido siguen ahi.
use crate::instancia::{self, Orden};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{ContainsFullScreenElementChangedEventHandler, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, NavigationCompletedEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler, take_pwstr};
use windows::core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marca de los mensajes entre dos Brota.
const ORDEN: usize = 0x4252_4f54;

/// Lo que la ventana necesita para responder a Windows. Vive hasta que acaba el programa, en su hilo.
struct Vista {
    mando: ICoreWebView2Controller,
    pagina: ICoreWebView2,
    base: String,
    antes: std::cell::Cell<WINDOWPLACEMENT>,
}

pub fn mensaje(texto: &str) {
    // SAFETY: los textos viven durante la llamada
    unsafe { MessageBoxW(None, &HSTRING::from(texto), w!("Brota"), MB_ICONINFORMATION | MB_SETFOREGROUND) };
}

/// Le pide a la ventana de otro Brota que se ponga al frente. `false`: no hay, o aun no esta lista.
pub fn decir(clase: &str, orden: &str) -> bool {
    // SAFETY: el texto vive hasta que la otra ventana contesta (o pasan 3 s)
    unsafe {
        let Ok(h) = FindWindowW(&HSTRING::from(clase), PCWSTR::null()) else { return false };
        // este programa lo acaba de abrir la persona: puede ceder el frente
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let d = COPYDATASTRUCT { dwData: ORDEN, cbData: orden.len() as u32, lpData: orden.as_ptr() as *mut _ };
        let mut r = 0;
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&raw const d as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut r)).0 != 0 && r == 1
    }
}

/// Aqui lo que guarda la pagina ya esta en la carpeta de la ventana: no hay nada que traer.
pub type Llega = std::sync::mpsc::Receiver<serde_json::Map<String, serde_json::Value>>;

pub fn abrir(base: &str, ruta: &str, datos: &Path, desde: Instant, _: impl FnOnce() -> Option<Llega>) -> Result<(), String> {
    let mut version = PWSTR::null();
    // SAFETY: todo en este hilo, el de la ventana. WebView2 devuelve objetos contados y los textos viven durante cada llamada
    unsafe {
        let hay = GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version).is_ok() && !version.is_null() && !take_pwstr(version).is_empty();
        if !hay {
            return Err("Para abrir Brota en su ventana falta WebView2, de Microsoft. Es gratis: descárgalo en https://go.microsoft.com/fwlink/p/?LinkId=2124703, instálalo y vuelve a abrir Brota.".into());
        }
        preparar(base, ruta, datos, desde).map_err(|e| format!("Windows no ha podido abrir la ventana de Brota ({e}). Reinicia el ordenador y vuelve a abrir Brota."))
    }
}

unsafe fn preparar(base: &str, ruta: &str, datos: &Path, desde: Instant) -> Result<(), webview2_com::Error> {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    // portatiles con Intel y NVIDIA: que la ventana (video y animaciones) vaya por la NVIDIA, como en app.py
    let mas = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", format!("--force_high_performance_gpu {mas}").trim());

    let yo = GetModuleHandleW(None)?;
    let clase = HSTRING::from(instancia::nombre(datos));
    let c = WNDCLASSW {
        lpfnWndProc: Some(mensajes),
        hInstance: yo.into(),
        hIcon: LoadIconW(Some(yo.into()), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default(), // el que pone build.rs
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hbrBackground: CreateSolidBrush(COLORREF(0)),
        lpszClassName: PCWSTR(clase.as_ptr()),
        ..Default::default()
    };
    if RegisterClassW(&c) == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // 1440 × 900, o lo que quepa, en el centro
    let mut hueco = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut hueco).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))?;
    let escala = GetDpiForSystem() as i32;
    let (ancho, alto) = ((1440 * escala / 96).min(hueco.right - hueco.left), (900 * escala / 96).min(hueco.bottom - hueco.top));
    let (x, y) = (hueco.left + (hueco.right - hueco.left - ancho) / 2, hueco.top + (hueco.bottom - hueco.top - alto) / 2);
    let h = CreateWindowExW(WINDOW_EX_STYLE(0), &clase, w!("Brota"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, ancho, alto, None, None, Some(yo.into()), None)?;
    let _ = ShowWindow(h, SW_SHOWNORMAL);
    let _ = SetForegroundWindow(h);

    let guardado = HSTRING::from(datos.join("ventana").as_path());
    let (tx, rx) = std::sync::mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |listo| CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &guardado, None, &listo).map_err(webview2_com::Error::WindowsError)),
        Box::new(move |r, entorno| {
            r?;
            let _ = tx.send(entorno);
            Ok(())
        }),
    )?;
    let nada = || webview2_com::Error::WindowsError(windows::Win32::Foundation::E_POINTER.into());
    let entorno: ICoreWebView2Environment = rx.recv().ok().flatten().ok_or_else(nada)?;
    let (tx, rx) = std::sync::mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |listo| entorno.CreateCoreWebView2Controller(h, &listo).map_err(webview2_com::Error::WindowsError)),
        Box::new(move |r, mando| {
            r?;
            let _ = tx.send(mando);
            Ok(())
        }),
    )?;
    let mando: ICoreWebView2Controller = rx.recv().ok().flatten().ok_or_else(nada)?;
    let pagina = mando.CoreWebView2()?;
    if let Ok(m) = mando.cast::<ICoreWebView2Controller2>() {
        let _ = m.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 });
    }
    // lo mismo que deja quitado pywebview
    let a = pagina.Settings()?;
    a.SetAreDefaultContextMenusEnabled(false)?;
    a.SetAreDevToolsEnabled(false)?;
    a.SetIsStatusBarEnabled(false)?;
    a.SetIsZoomControlEnabled(false)?;

    let mut ficha = 0;
    let d = datos.to_path_buf();
    let primera = AtomicU32::new(0);
    pagina.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |_, _| {
            if primera.fetch_add(1, Ordering::Relaxed) == 0 {
                nucleo::registro::fase(&d, "ventana_lista", desde.elapsed().as_millis(), "");
            }
            Ok(())
        })),
        &mut ficha,
    )?;
    // los enlaces que piden otra ventana van al navegador de la persona
    pagina.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(|_, pedido| {
            if let Some(p) = pedido {
                let mut u = PWSTR::null();
                p.SetHandled(true)?;
                p.Uri(&mut u)?;
                crate::navegador(&take_pwstr(u));
            }
            Ok(())
        })),
        &mut ficha,
    )?;
    pagina.add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |p, _| {
            if let Some(p) = p {
                let mut si = BOOL(0);
                p.ContainsFullScreenElement(&mut si)?;
                pantalla_completa(h, si.as_bool());
            }
            Ok(())
        })),
        &mut ficha,
    )?;
    let d = datos.to_path_buf();
    let caidas = AtomicU32::new(0);
    pagina.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(move |p, que| {
            let (Some(p), Some(que)) = (p, que) else { return Ok(()) };
            let mut tipo = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            que.ProcessFailedKind(&mut tipo)?;
            nucleo::registro::registrar(&d, "pagina caida", "OSError", &format!("WebView2 ha cerrado un proceso (tipo {})", tipo.0));
            // se carga otra vez (unas pocas: que no sea un bucle)
            if tipo == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED && caidas.fetch_add(1, Ordering::Relaxed) < 3 {
                p.Reload()?;
            }
            Ok(())
        })),
        &mut ficha,
    )?;
    pagina.Navigate(&HSTRING::from(format!("{base}{ruta}")))?;
    let v = Box::new(Vista { mando, pagina, base: base.into(), antes: Default::default() });
    SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(v) as isize);
    ajustar(h);

    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    Ok(())
}

unsafe fn vista(h: HWND) -> Option<&'static Vista> {
    (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Vista).as_ref()
}

/// La pagina ocupa toda la ventana.
unsafe fn ajustar(h: HWND) {
    let mut r = RECT::default();
    if let Some(v) = vista(h).filter(|_| GetClientRect(h, &mut r).is_ok()) {
        let _ = v.mando.SetBounds(r);
        let _ = v.mando.SetIsVisible(true);
    }
}

unsafe fn pantalla_completa(h: HWND, si: bool) {
    let Some(v) = vista(h) else { return };
    let estilo = GetWindowLongPtrW(h, GWL_STYLE);
    let marco = WS_OVERLAPPEDWINDOW.0 as isize;
    if si && estilo & marco != 0 {
        let mut antes = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowPlacement(h, &mut antes).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            v.antes.set(antes);
            SetWindowLongPtrW(h, GWL_STYLE, estilo & !marco);
            let r = m.rcMonitor;
            let _ = SetWindowPos(h, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        }
    } else if !si && estilo & marco == 0 {
        SetWindowLongPtrW(h, GWL_STYLE, estilo | marco);
        let _ = SetWindowPlacement(h, &v.antes.get());
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
    }
}

/// Otro Brota pide que este se ponga al frente. Solo entiende una pagina de Brota (`#/…`), nunca una direccion de fuera.
unsafe fn orden(h: HWND, l: LPARAM) -> bool {
    let (Some(v), Some(d)) = (vista(h), (l.0 as *const COPYDATASTRUCT).as_ref()) else { return false };
    if d.dwData != ORDEN || d.cbData > 700 || d.lpData.is_null() {
        return false;
    }
    let texto = String::from_utf8_lossy(std::slice::from_raw_parts(d.lpData.cast::<u8>(), d.cbData as usize)).into_owned();
    let ruta = match instancia::leer(&texto) {
        Some(Orden::Ensenar(ruta, _)) => ruta,
        Some(Orden::Recargar) => return v.pagina.Reload().is_ok(),
        _ => return false,
    };
    if !ruta.is_empty() {
        let _ = v.pagina.Navigate(&HSTRING::from(format!("{}{ruta}", v.base)));
    }
    if IsIconic(h).as_bool() {
        let _ = ShowWindow(h, SW_RESTORE);
    }
    let _ = SetForegroundWindow(h);
    true
}

unsafe extern "system" fn mensajes(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COPYDATA => return LRESULT(orden(h, l).into()),
        WM_SIZE => ajustar(h),
        WM_MOVE => {
            if let Some(v) = vista(h) {
                let _ = v.mando.NotifyParentWindowPositionChanged();
            }
        }
        WM_SETFOCUS => {
            if let Some(v) = vista(h) {
                let _ = v.mando.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
        WM_GETMINMAXINFO => {
            if let Some(i) = (l.0 as *mut MINMAXINFO).as_mut() {
                let e = (GetDpiForWindow(h) as i32).max(96);
                (i.ptMinTrackSize.x, i.ptMinTrackSize.y) = (900 * e / 96, 600 * e / 96);
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            if let Some(r) = (l.0 as *const RECT).as_ref() {
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}
