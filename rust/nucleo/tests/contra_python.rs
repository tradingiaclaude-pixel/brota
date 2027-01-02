//! Las pruebas HTTP de `herramientas/`, las mismas que pasa `server.py`, contra el servidor de Rust.
use std::path::Path;
use std::process::Command;

#[test]
fn las_pruebas_de_siempre_pasan_contra_el_servidor_de_rust() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let programas = Path::new(env!("CARGO_BIN_EXE_brota-servidor")).parent().unwrap();
    let python = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())).expect("hace falta Python");
    let r = Command::new(python).args(["-B", "-X", "utf8"]).arg(raiz.join("herramientas/contra_rust.py")).arg(programas).output().unwrap();
    assert!(r.status.success(), "{}\n{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
}
