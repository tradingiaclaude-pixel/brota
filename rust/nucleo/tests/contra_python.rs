//! Las pruebas de `herramientas/`, las mismas que pasa la version de Python, contra los programas de Rust.
use std::path::Path;
use std::process::Command;

/// Pasa un guion de `herramientas/` y ensena lo que diga si falla.
fn guion(args: &[&str]) {
    let herramientas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../herramientas");
    let python = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())).expect("hace falta Python");
    let r = Command::new(python).args(["-B", "-X", "utf8"]).arg(herramientas.join(args[0])).args(&args[1..]).output().unwrap();
    assert!(r.status.success(), "{}\n{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
}

fn programas() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_brota-servidor")).parent().unwrap()
}

fn terminal() -> String {
    programas().join("examples").join(format!("terminal_pruebas{}", std::env::consts::EXE_SUFFIX)).to_string_lossy().into_owned()
}

#[test]
fn las_pruebas_de_siempre_pasan_contra_el_servidor_de_rust() {
    guion(&["contra_rust.py", &programas().to_string_lossy()]);
}

#[test]
fn la_prueba_de_la_terminal_y_mcp_pasa_contra_rust() {
    guion(&["prueba_terminal.py", "--orden", &terminal()]);
}

#[test]
fn la_terminal_dice_y_guarda_lo_mismo_que_la_de_python() {
    guion(&["comparar_terminal.py", &terminal()]);
}
