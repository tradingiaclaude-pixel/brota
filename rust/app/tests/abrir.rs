//! `herramientas/prueba_abrir.py`, la misma que pasa app.py, contra este programa: quien tiene el puerto y que se hace con cada uno.
#![cfg(target_os = "linux")]
use std::process::Command;

#[test]
fn se_abre_siempre_como_la_version_de_python() {
    let guion = concat!(env!("CARGO_MANIFEST_DIR"), "/../../herramientas/abrir_contra_rust.py");
    let r = Command::new("python3").args(["-B", "-X", "utf8", guion, env!("CARGO_BIN_EXE_brota-app")]).output().unwrap();
    assert!(r.status.success(), "{}\n{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
}
