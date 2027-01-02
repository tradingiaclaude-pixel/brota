fn main() {
    println!("cargo:rerun-if-changed=../../brota.ico");
    icono();
}

#[cfg(windows)]
fn icono() {
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../brota.ico");
    r.set("ProductName", "Brota");
    r.set("FileDescription", "Brota");
    r.set("OriginalFilename", "Brota.exe");
    r.compile().unwrap();
}
#[cfg(not(windows))]
fn icono() {}
