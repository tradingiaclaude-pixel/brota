//! Instalacion sola de Brota en Windows, sin administrador (igual que la 3.8): copia Brota.exe a
//! `%LOCALAPPDATA%\Programs\Brota`, crea los accesos directos y el registro de «Aplicaciones instaladas»,
//! y `Brota.exe --desinstalar` lo quita. Los datos (`%APPDATA%\Brota`) nunca se tocan.
//! Las funciones que solo montan texto u ordenes son puras y se prueban en cualquier sistema.
use std::path::{Path, PathBuf};
use std::process::Command;

pub const APP: &str = "Brota";
pub const DESCRIPCION: &str = "Brota: videos, historias y mensajes con tu propio algoritmo";

/// Que hay que hacer al arrancar.
#[derive(Debug, PartialEq, Eq)]
pub enum Accion {
    Normal,
    Instalar,
    Desinstalar,
}

/// Decide la accion. Solo se instala en Windows, si el programa no esta ya en su carpeta de instalacion y nadie lo ha desactivado
/// (BROTA_SIN_INSTALAR para pruebas; BROTA_HOME y BROTA_AUTOPRUEBA tambien, porque son modos de prueba con datos aparte).
pub fn decidir(windows: bool, args: &[String], exe: &Path, destino_exe: &Path, desactivado: bool) -> Accion {
    if !windows {
        return Accion::Normal;
    }
    if args.iter().any(|a| a == "--desinstalar") {
        return Accion::Desinstalar;
    }
    if desactivado || igual(exe, destino_exe) {
        return Accion::Normal;
    }
    Accion::Instalar
}

pub fn igual(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().replace('/', "\\").to_lowercase() == b.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// `%LOCALAPPDATA%\Programs\Brota` a partir del valor de LOCALAPPDATA.
pub fn carpeta_destino(localappdata: &str) -> PathBuf {
    Path::new(localappdata).join("Programs").join(APP)
}

pub fn exe_destino(localappdata: &str) -> PathBuf {
    carpeta_destino(localappdata).join(format!("{APP}.exe"))
}

/// Dobla las comillas simples para PowerShell (una carpeta como «D'Angelo» no rompe la orden).
pub fn q(t: &str) -> String {
    t.replace('\'', "''")
}

/// Orden de PowerShell que lista los PID de otros Brota que corren DESDE la ruta instalada (nunca el propio ni su lanzador).
pub fn orden_otros(exe_dest: &str, pid: u32, ppid: u32) -> String {
    format!(
        "Get-CimInstance Win32_Process -Filter \"Name='{APP}.exe'\" | Where-Object {{ $_.ExecutablePath -eq '{}' -and $_.ProcessId -ne {pid} -and $_.ProcessId -ne {ppid} }} | ForEach-Object {{ $_.ProcessId }}",
        q(exe_dest)
    )
}

/// Orden de PowerShell que crea un acceso directo.
pub fn orden_acceso(lnk: &str, exe_dest: &str, carpeta: &str) -> String {
    format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='{}';$s.Save()",
        q(lnk),
        q(exe_dest),
        q(carpeta),
        q(exe_dest),
        q(DESCRIPCION)
    )
}

pub const CLAVE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Brota";

/// Valores del registro de «Aplicaciones instaladas»: (nombre, tipo, valor).
pub fn valores_registro(exe_dest: &str, carpeta: &str, version: &str, kb: u64) -> Vec<(String, &'static str, String)> {
    vec![
        ("DisplayName".into(), "REG_SZ", APP.into()),
        ("DisplayIcon".into(), "REG_SZ", exe_dest.into()),
        ("Publisher".into(), "REG_SZ", "Brota".into()),
        ("DisplayVersion".into(), "REG_SZ", version.into()),
        ("InstallLocation".into(), "REG_SZ", carpeta.into()),
        ("UninstallString".into(), "REG_SZ", format!("\"{exe_dest}\" --desinstalar")),
        ("EstimatedSize".into(), "REG_DWORD", kb.to_string()),
        ("NoModify".into(), "REG_DWORD", "1".into()),
    ]
}

/// La orden «brota» de Windows: el mismo programa marcado como de consola, en su propia carpeta (la que va al PATH).
pub fn orden_de_terminal(localappdata: &str) -> PathBuf {
    carpeta_destino(localappdata).join("terminal").join("brota.exe")
}

/// El mismo programa marcado como de consola: asi PowerShell y cmd esperan a que acabe y ensenan lo que dice.
/// `None` si no es un programa de Windows de ventana.
pub fn de_consola(mut datos: Vec<u8>) -> Option<Vec<u8>> {
    let pe = u32::from_le_bytes(datos.get(0x3c..0x40)?.try_into().ok()?) as usize;
    let s = pe.checked_add(92)?; // firma (4) + cabecera COFF (20) + el campo Subsystem (68) de la cabecera opcional
    if !datos.starts_with(b"MZ") || datos.get(pe..pe + 4)? != b"PE\0\0" || datos.get(s..s + 2)? != [2, 0] {
        return None;
    }
    datos[s] = 3;
    Some(datos)
}

/// El PATH con la carpeta la primera (o sin ella). Lo demas se queda como estaba.
pub fn poner_en_ruta(path: &str, carpeta: &str, poner: bool) -> String {
    let normal = |p: &str| p.trim().trim_matches('"').trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    let otras = path.split(';').filter(|p| !p.is_empty() && normal(p) != normal(carpeta));
    poner.then_some(carpeta).into_iter().chain(otras).collect::<Vec<_>>().join(";")
}

/// El PATH de la persona (no el del sistema): no pide permisos de administrador.
#[cfg(windows)]
fn cambiar_path(carpeta: &str, poner: bool) -> std::io::Result<()> {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(raiz: isize, clave: *const u16, r: u32, clase: *const u16, op: u32, permisos: u32, seg: *const c_void, hk: *mut isize, que: *mut u32) -> i32;
        fn RegQueryValueExW(hk: isize, nombre: *const u16, r: *const u32, tipo: *mut u32, datos: *mut u8, largo: *mut u32) -> i32;
        fn RegSetValueExW(hk: isize, nombre: *const u16, r: u32, tipo: u32, datos: *const u8, largo: u32) -> i32;
        fn RegCloseKey(hk: isize) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn SendMessageTimeoutW(ventana: isize, mensaje: u32, w: usize, l: *const u16, modo: u32, ms: u32, r: *mut usize) -> isize;
    }
    const HKCU: isize = 0x8000_0001_u32 as i32 as isize;
    const LEER_Y_ESCRIBIR: u32 = 0x2_001f;
    const SZ: u32 = 1;
    const EXPAND_SZ: u32 = 2;
    const NO_ESTA: i32 = 2;
    let ancho = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (entorno, nombre) = (ancho("Environment"), ancho("Path"));
    let bien = |r: i32| if r == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(r)) };
    let mut hk = 0;
    // SAFETY: los textos acaban en cero y viven hasta el final; los largos son los de sus memorias, en bytes.
    unsafe {
        bien(RegCreateKeyExW(HKCU, entorno.as_ptr(), 0, std::ptr::null(), 0, LEER_Y_ESCRIBIR, std::ptr::null(), &mut hk, std::ptr::null_mut()))?;
        let hecho = (|| {
            let (mut tipo, mut largo) = (EXPAND_SZ, 0_u32);
            let mut antes = Vec::new();
            match RegQueryValueExW(hk, nombre.as_ptr(), std::ptr::null(), &mut tipo, std::ptr::null_mut(), &mut largo) {
                NO_ESTA => tipo = EXPAND_SZ,
                r => {
                    bien(r)?;
                    antes = vec![0_u16; (largo as usize).div_ceil(2)];
                    bien(RegQueryValueExW(hk, nombre.as_ptr(), std::ptr::null(), &mut tipo, antes.as_mut_ptr().cast(), &mut largo))?;
                }
            }
            if ![SZ, EXPAND_SZ].contains(&tipo) {
                return Err(std::io::Error::other("el PATH no es un texto"));
            }
            antes.truncate(antes.iter().position(|c| *c == 0).unwrap_or(antes.len()));
            // un PATH que no se puede leer entero no se toca
            let antes = String::from_utf16(&antes).map_err(std::io::Error::other)?;
            let despues = poner_en_ruta(&antes, carpeta, poner);
            if despues != antes {
                let d = ancho(&despues);
                bien(RegSetValueExW(hk, nombre.as_ptr(), 0, tipo, d.as_ptr().cast(), (d.len() * 2) as u32))?;
                // que las terminales que se abran a partir de ahora lo vean sin cerrar sesion
                SendMessageTimeoutW(0xffff, 0x1a, 0, entorno.as_ptr(), 2, 2000, &mut 0);
            }
            Ok(())
        })();
        RegCloseKey(hk);
        hecho
    }
}

#[cfg(not(windows))]
fn cambiar_path(_: &str, _: bool) -> std::io::Result<()> {
    Ok(())
}

/// Pone (o actualiza) la orden de terminal a partir del programa instalado.
fn instalar_orden(instalado: &Path, destino: &Path) -> std::io::Result<()> {
    let carpeta = destino.parent().unwrap_or(Path::new(""));
    std::fs::create_dir_all(carpeta)?;
    let datos = de_consola(std::fs::read(instalado)?).ok_or_else(|| std::io::Error::other("no es un programa de Windows de ventana"))?;
    let nuevo = destino.with_extension("exe.nuevo");
    std::fs::write(&nuevo, datos)?;
    if destino.exists() {
        // si un agente la tiene abierta no se puede sobrescribir, pero si apartar
        std::fs::rename(destino, destino.with_extension(format!("exe.{}.viejo", chrono::Utc::now().timestamp())))?;
    }
    std::fs::rename(&nuevo, destino)?;
    for f in std::fs::read_dir(carpeta)?.flatten() {
        if f.file_name().to_string_lossy().ends_with(".viejo") {
            let _ = std::fs::remove_file(f.path()); // si sigue en uso, se quitara en la proxima actualizacion
        }
    }
    cambiar_path(&carpeta.to_string_lossy(), true)
}

/// Linux con el .tar.gz: deja «brota» en `~/.local/bin`. El .deb ya trae /usr/bin/brota. Nunca pisa un archivo.
#[cfg(unix)]
pub fn enlazar_orden(yo: &Path, casa: &Path) {
    let enlace = casa.join(".local/bin/brota");
    if Path::new("/usr/bin/brota").exists() || yo.starts_with("/opt/brota") {
        return;
    }
    if enlace.is_symlink() && !enlace.exists() {
        let _ = std::fs::remove_file(&enlace); // apuntaba a un Brota que ya no esta ahi
    }
    if !enlace.is_symlink() && !enlace.exists() {
        let _ = std::fs::create_dir_all(casa.join(".local/bin"));
        let _ = std::os::unix::fs::symlink(yo, &enlace);
    }
}

/// Linux: apunta que Brota esta abierto, para «brota --cerrar».
pub fn apuntar_pid(datos: &Path) {
    let _ = std::fs::write(datos.join("brota.pid"), std::process::id().to_string());
}

/// «brota --cerrar» (Linux): apaga el que este abierto y espera a que acabe.
pub fn cerrar(datos: &Path) {
    let Some(pid) = std::fs::read_to_string(datos.join("brota.pid")).ok().and_then(|t| t.trim().parse::<u32>().ok()) else { return };
    let programa = |r: PathBuf| std::fs::read_link(r).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().trim_end_matches(" (deleted)").to_string()));
    let suyo = format!("/proc/{pid}/exe");
    // solo si ese numero sigue siendo un Brota (tras un apagon puede ser ya de otro programa)
    if pid == std::process::id() || programa(suyo.clone().into()).is_none_or(|p| Some(p) != programa("/proc/self/exe".into())) {
        return;
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
    for _ in 0..100 {
        if std::fs::read_link(&suyo).is_err() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn sin_ventana(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn powershell(orden: &str) -> std::io::Result<std::process::Output> {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", orden]);
    sin_ventana(&mut c).output()
}

/// Cierra los otros Brota instalados (por PID, nunca por nombre). Devuelve false si no pudo comprobarlo: entonces NO se instala.
pub fn cerrar_otros(exe_dest: &Path) -> bool {
    let orden = orden_otros(&exe_dest.to_string_lossy(), std::process::id(), 0);
    let Ok(o) = powershell(&orden) else { return false };
    if !o.status.success() {
        return false;
    }
    for pid in String::from_utf8_lossy(&o.stdout).split_whitespace() {
        if pid.chars().all(|c| c.is_ascii_digit()) {
            let mut c = Command::new("taskkill");
            c.args(["/f", "/pid", pid]);
            let _ = sin_ventana(&mut c).output();
        }
    }
    true
}

fn accesos(appdata: &str, home: &str) -> Vec<String> {
    vec![
        format!(r"{appdata}\Microsoft\Windows\Start Menu\Programs\{APP}.lnk"),
        format!(r"{home}\Desktop\{APP}.lnk"),
    ]
}

/// Instala: cierra otras copias instaladas, copia (con reintentos: Windows tarda en soltar el .exe), crea accesos y registro,
/// y abre la copia instalada. Devuelve el error en palabras si algo falla; el llamador sigue entonces desde donde esta.
pub fn instalar(exe_actual: &Path, version: &str) -> Result<PathBuf, String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "sin LOCALAPPDATA")?;
    let appdata = std::env::var("APPDATA").map_err(|_| "sin APPDATA")?;
    let home = std::env::var("USERPROFILE").map_err(|_| "sin USERPROFILE")?;
    let carpeta = carpeta_destino(&local);
    let dest = exe_destino(&local);
    if !cerrar_otros(&dest) {
        return Err("no he podido comprobar ni cerrar otra copia de Brota".into());
    }
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let tam = std::fs::metadata(exe_actual).map_err(|e| e.to_string())?.len();
    let mut copiado = false;
    for _ in 0..40 {
        if std::fs::copy(exe_actual, &dest).is_ok() {
            copiado = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if !copiado || std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0) != tam {
        return Err("hay otra copia abierta que no se deja cerrar".into());
    }
    let d = dest.to_string_lossy().to_string();
    let c = carpeta.to_string_lossy().to_string();
    for lnk in accesos(&appdata, &home) {
        let _ = powershell(&orden_acceso(&lnk, &d, &c));
    }
    for (nombre, tipo, valor) in valores_registro(&d, &c, version, tam / 1024) {
        let mut cmd = Command::new("reg");
        cmd.args(["add", CLAVE, "/v", &nombre, "/t", tipo, "/d", &valor, "/f"]);
        let _ = sin_ventana(&mut cmd).output();
    }
    if let Err(e) = instalar_orden(&dest, &orden_de_terminal(&local)) {
        // que falle esto nunca deja sin Brota
        crate::registro::registrar(&crate::datos::carpeta_datos(), "poner la orden de terminal", "OSError", &e.to_string());
    }
    let mut cmd = Command::new(&dest);
    cmd.current_dir(&carpeta);
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Windows sin consola propia (el programa se compila como «de ventana»): se engancha a la consola desde la que se lanzo, si la hay,
/// para que `--version`, `--help` y los avisos se vean. Sin consola padre (doble clic) no hace nada.
pub fn enganchar_consola() {
    #[cfg(windows)]
    {
        extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        // SAFETY: llamada simple de la API de Windows, sin punteros.
        unsafe {
            AttachConsole(0xFFFF_FFFF);
        }
    }
}

/// Quita accesos, registro y la carpeta instalada. Tus datos se quedan.
pub fn desinstalar() {
    let (Ok(local), Ok(appdata), Ok(home)) = (std::env::var("LOCALAPPDATA"), std::env::var("APPDATA"), std::env::var("USERPROFILE")) else { return };
    let dest = exe_destino(&local);
    let orden = orden_de_terminal(&local);
    let _ = cerrar_otros(&dest);
    let _ = cerrar_otros(&orden); // un «brota mcp» abierto impediria borrar la carpeta
    let _ = cambiar_path(&orden.parent().unwrap_or(&dest).to_string_lossy(), false);
    for lnk in accesos(&appdata, &home) {
        let _ = std::fs::remove_file(lnk);
    }
    let mut cmd = Command::new("reg");
    cmd.args(["delete", CLAVE, "/f"]);
    let _ = sin_ventana(&mut cmd).output();
    // el .exe en uso no puede borrarse a si mismo: lo borra una consola oculta al cerrarse
    let orden = format!("ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", carpeta_destino(&local).display());
    let mut c = Command::new("cmd");
    c.arg("/c");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg(orden); // sin raw_arg Rust escaparia las comillas y cmd no las entiende
    }
    #[cfg(not(windows))]
    c.arg(orden);
    let _ = sin_ventana(&mut c).spawn();
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn solo_instala_en_windows_fuera_de_su_carpeta() {
        let dest = exe_destino(r"C:\Users\x\AppData\Local");
        assert_eq!(decidir(false, &a(&[]), Path::new("/usr/bin/Brota"), &dest, false), Accion::Normal);
        assert_eq!(decidir(true, &a(&[]), Path::new(r"C:\Descargas\Brota.exe"), &dest, false), Accion::Instalar);
        assert_eq!(decidir(true, &a(&[]), &dest, &dest, false), Accion::Normal);
        // mayusculas y barras no engañan
        assert_eq!(decidir(true, &a(&[]), Path::new("c:/users/x/appdata/local/programs/brota/brota.exe"), &dest, false), Accion::Normal);
        assert_eq!(decidir(true, &a(&[]), Path::new(r"C:\Descargas\Brota.exe"), &dest, true), Accion::Normal);
        assert_eq!(decidir(true, &a(&["--desinstalar"]), &dest, &dest, false), Accion::Desinstalar);
        assert_eq!(decidir(false, &a(&["--desinstalar"]), &dest, &dest, false), Accion::Normal);
    }

    #[test]
    fn la_ruta_es_la_misma_que_la_de_la_3_8() {
        assert_eq!(exe_destino(r"C:\L"), Path::new(r"C:\L").join("Programs").join("Brota").join("Brota.exe"));
    }

    #[test]
    fn las_ordenes_doblan_las_comillas() {
        assert!(orden_acceso("C:\\D'Angelo\\Brota.lnk", "x", "y").contains("D''Angelo"));
        let o = orden_otros("C:\\a'b\\Brota.exe", 10, 20);
        assert!(o.contains("a''b") && o.contains("-ne 10") && o.contains("-ne 20"));
        // solo cierra los de la ruta instalada, por PID
        assert!(o.contains("ExecutablePath -eq"));
        assert!(!o.to_lowercase().contains("taskkill /im"));
    }

    #[test]
    fn el_path_con_la_carpeta_la_primera() {
        let c = r"C:\L\Programs\Brota\terminal";
        let antes = r#"%USERPROFILE%\bin;"c:/l/programs/brota/terminal\";;C:\otra"#;
        assert_eq!(poner_en_ruta(antes, c, true), format!(r"{c};%USERPROFILE%\bin;C:\otra"));
        assert_eq!(poner_en_ruta(antes, c, false), r"%USERPROFILE%\bin;C:\otra");
        assert_eq!(poner_en_ruta("", c, true), c);
    }

    fn programa_de_ventana() -> Vec<u8> {
        let mut d = vec![0; 200];
        d[..2].copy_from_slice(b"MZ");
        d[0x3c] = 64;
        d[64..68].copy_from_slice(b"PE\0\0");
        d[156] = 2;
        d
    }

    #[test]
    fn la_orden_es_el_mismo_programa_de_consola_y_se_cambia_aunque_este_en_uso() {
        let d = programa_de_ventana();
        let c = de_consola(d.clone()).unwrap();
        assert_eq!(d.iter().zip(&c).filter(|(a, b)| a != b).count(), 1);
        assert!(de_consola(c).is_none() && de_consola(b"MZ".to_vec()).is_none() && de_consola(vec![255; 99]).is_none());
        #[cfg(not(windows))] // en Windows cambiaria el PATH de verdad: lo prueba la CI con el programa instalado
        {
            let t = tempfile::tempdir().unwrap();
            let (exe, orden) = (t.path().join("Brota.exe"), t.path().join("terminal/brota.exe"));
            std::fs::write(&exe, &d).unwrap();
            for _ in 0..2 {
                instalar_orden(&exe, &orden).unwrap();
            }
            assert_eq!(std::fs::read(&orden).unwrap()[156], 3);
            assert_eq!(std::fs::read_dir(t.path().join("terminal")).unwrap().count(), 1);
        }
    }

    #[cfg(unix)]
    #[test]
    fn el_enlace_de_linux_nunca_pisa_un_archivo() {
        let t = tempfile::tempdir().unwrap();
        let (yo, enlace) = (t.path().join("Brota"), t.path().join(".local/bin/brota"));
        std::fs::write(&yo, "x").unwrap();
        if Path::new("/usr/bin/brota").exists() {
            return;
        }
        enlazar_orden(&yo, t.path());
        assert_eq!(std::fs::read_link(&enlace).unwrap(), yo);
        std::fs::remove_file(&enlace).unwrap();
        std::os::unix::fs::symlink(t.path().join("no esta"), &enlace).unwrap();
        enlazar_orden(&yo, t.path());
        assert_eq!(std::fs::read_link(&enlace).unwrap(), yo);
        std::fs::remove_file(&enlace).unwrap();
        std::fs::write(&enlace, "de otro").unwrap();
        enlazar_orden(&yo, t.path());
        assert_eq!(std::fs::read_to_string(&enlace).unwrap(), "de otro");
    }

    #[test]
    fn el_registro_tiene_lo_de_la_3_8() {
        let v = valores_registro(r"C:\L\Brota.exe", r"C:\L", "1.0.0", 18000);
        let g = |n: &str| v.iter().find(|x| x.0 == n).map(|x| x.2.clone()).unwrap();
        assert_eq!(g("UninstallString"), "\"C:\\L\\Brota.exe\" --desinstalar");
        assert_eq!(g("DisplayVersion"), "1.0.0");
        assert_eq!(g("InstallLocation"), r"C:\L");
        assert_eq!(g("NoModify"), "1");
        assert!(CLAVE.starts_with("HKCU\\"));
    }
}
