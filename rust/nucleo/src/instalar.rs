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

fn igual(a: &Path, b: &Path) -> bool {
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
    let _ = cerrar_otros(&dest);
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
