//! Solo para las pruebas: la orden `brota` sin la ventana, que no se puede compilar en todas partes.
//! Exige `BROTA_HOME` para no tocar nunca los datos de nadie.
fn main() {
    assert!(std::env::var_os("BROTA_HOME").is_some_and(|h| !h.is_empty()), "BROTA_HOME: una carpeta temporal");
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    std::process::exit(nucleo::terminal::main(&args, "0.0.0"));
}
