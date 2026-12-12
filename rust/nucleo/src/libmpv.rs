//! libmpv para el reproductor propio (T33, R1c). En Windows Brota la baja UNA vez (la primera vez que reproduces un video),
//! comprueba su huella sha256 y deja solo `libmpv-2.dll` en la carpeta de datos. Nada se baja sin que el reproductor lo necesite.
//! En Linux se usa la `libmpv` del sistema (paquete `libmpv2` o `libmpv1`).
//!
//! Licencia: la DLL es de la compilacion LGPL de mpv (https://mpv.io). Se carga en ejecucion y no va enlazada ni dentro de
//! `Brota.exe`; se puede sustituir por otra `libmpv-2.dll` copiandola en la carpeta `libmpv` de los datos de Brota.
use crate::ytdlp::sha256_hex;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static BAJANDO: Mutex<()> = Mutex::new(());

/// Aviso que se deja junto a la DLL (licencia LGPL de mpv) para que la persona lo vea y sepa que puede sustituirla.
pub const AVISO_LGPL: &str = "libmpv-2.dll es parte de mpv (https://mpv.io), compilacion LGPL v2.1 o posterior.\r\n\
Brota no la lleva dentro de Brota.exe: la carga al reproducir un video. Puedes sustituirla por otra\r\n\
libmpv-2.dll compatible copiandola en esta carpeta. Codigo fuente y licencia: https://github.com/mpv-player/mpv\r\n\
\r\n\
libmpv-2.dll is part of mpv (https://mpv.io), built under the LGPL v2.1+. Brota does not embed it in Brota.exe;\r\n\
it loads it at runtime. You can replace it with a compatible libmpv-2.dll placed in this folder.\r\n";

/// Compilacion LGPL de mpv (zhongfly/mpv-winbuild), version fijada.
pub const URL: &str = "https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-12-55de5f1627/mpv-dev-lgpl-x86_64-20261212-git-55de5f1627.7z";
pub const SHA256: &str = "2728062565f661c024bf33af574ba9cd4db8f4eefc8c64ddb75e440dc7ee8b76";
/// Tope de descarga (el archivo pesa unos 30 MB).
pub const TOPE: usize = 80 << 20;
const NOMBRE_DLL: &str = "libmpv-2.dll";

/// Donde queda la DLL dentro de la carpeta de datos.
pub fn ruta_local(datos: &Path) -> PathBuf {
    datos.join("libmpv").join(NOMBRE_DLL)
}

/// La libmpv que se debe cargar: la de los datos de Brota (Windows) si existe; `None` = que `Motor::cargar` use la del sistema.
pub fn encontrar(datos: &Path) -> Option<PathBuf> {
    let r = ruta_local(datos);
    r.is_file().then_some(r)
}

/// Saca `libmpv-2.dll` de un archivo 7z (en memoria) y la deja en `destino`.
pub fn extraer_dll(archivo_7z: &[u8], destino: &Path) -> Result<(), String> {
    let carpeta = destino.parent().ok_or("sin carpeta")?;
    std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    let tmp = carpeta.join(format!("{NOMBRE_DLL}.{}.tmp", std::process::id()));
    let mut hallada = false;
    let mut lector = sevenz_rust2::ArchiveReader::new(std::io::Cursor::new(archivo_7z), sevenz_rust2::Password::empty())
        .map_err(|e| e.to_string())?;
    lector
        .for_each_entries(|entrada, datos| {
            let nombre = entrada.name().replace('\\', "/");
            if !hallada && !entrada.is_directory() && nombre.rsplit('/').next() == Some(NOMBRE_DLL) {
                let mut f = std::fs::File::create(&tmp)?;
                std::io::copy(datos, &mut f)?;
                hallada = true;
            } else {
                // hay que leer (y tirar) el resto para llegar a la siguiente entrada
                std::io::copy(datos, &mut std::io::sink())?;
            }
            Ok(true)
        })
        .map_err(|e| e.to_string())?;
    if !hallada {
        let _ = std::fs::remove_file(&tmp);
        return Err("el archivo no trae libmpv-2.dll".into());
    }
    std::fs::rename(&tmp, destino).map_err(|e| e.to_string())?;
    std::fs::write(carpeta.join("LEEME-LGPL.txt"), AVISO_LGPL).map_err(|e| e.to_string())
}

/// Baja la libmpv fijada, comprueba la huella y la deja lista. `descargar` se inyecta (en las pruebas no hay red).
pub fn bajar(datos: &Path, descargar: impl Fn(&str, usize) -> Result<Vec<u8>, String>) -> Result<PathBuf, String> {
    let _g = BAJANDO.lock().unwrap_or_else(|e| e.into_inner()); // una sola bajada a la vez
    if let Some(ya) = encontrar(datos) {
        return Ok(ya);
    }
    let bytes = descargar(URL, TOPE)?;
    if sha256_hex(&bytes) != SHA256 {
        return Err("la huella de libmpv no coincide: no se guarda nada".into());
    }
    let destino = ruta_local(datos);
    extraer_dll(&bytes, &destino)?;
    Ok(destino)
}

/// Lee un archivo entero con tope (para las pruebas).
#[allow(dead_code)]
fn leer(ruta: &Path) -> Vec<u8> {
    let mut v = Vec::new();
    std::fs::File::open(ruta).unwrap().read_to_end(&mut v).unwrap();
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ruta_es_libmpv_dentro_de_los_datos() {
        let r = ruta_local(Path::new("datos"));
        assert!(r.ends_with(Path::new("libmpv").join("libmpv-2.dll")));
        assert_eq!(SHA256.len(), 64);
        assert!(URL.starts_with("https://github.com/"));
    }

    #[test]
    fn huella_distinta_no_guarda_nada() {
        let t = tempfile::tempdir().unwrap();
        let e = bajar(t.path(), |_, _| Ok(b"no es libmpv".to_vec())).unwrap_err();
        assert!(e.contains("huella"));
        assert!(!t.path().join("libmpv").exists());
        assert!(encontrar(t.path()).is_none());
    }

    #[test]
    fn el_aviso_habla_de_la_licencia_y_de_sustituir_la_dll() {
        assert!(AVISO_LGPL.contains("LGPL") && AVISO_LGPL.contains("sustituirla") && AVISO_LGPL.contains("replace"));
    }

    #[test]
    fn archivo_roto_da_error() {
        let t = tempfile::tempdir().unwrap();
        assert!(extraer_dll(b"basura", &ruta_local(t.path())).is_err());
    }

    /// Con red de CI: `BROTA_LIBMPV_7Z` apunta al .7z real ya bajado y comprobado; se extrae y la DLL debe cargar.
    #[test]
    fn extrae_la_dll_real() {
        let Ok(ruta) = std::env::var("BROTA_LIBMPV_7Z") else {
            eprintln!("sin BROTA_LIBMPV_7Z: prueba omitida");
            return;
        };
        let bytes = leer(Path::new(&ruta));
        assert_eq!(sha256_hex(&bytes), SHA256);
        let t = tempfile::tempdir().unwrap();
        let destino = ruta_local(t.path());
        extraer_dll(&bytes, &destino).unwrap();
        assert!(std::fs::metadata(&destino).unwrap().len() > 1_000_000);
        assert!(destino.parent().unwrap().join("LEEME-LGPL.txt").is_file());
        crate::motor::Motor::cargar(Some(&destino)).map(|_| ()).expect("la DLL extraida debe cargar");
    }
}
