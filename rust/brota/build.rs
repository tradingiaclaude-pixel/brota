fn main() {
    slint_build::compile("ui/main.slint").unwrap();
    icono();
}

#[cfg(windows)]
fn icono() {
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../brota.ico");
    r.set("ProductName", "Brota");
    r.set("FileDescription", "Brota (beta 4.0)");
    r.set("OriginalFilename", "Brota.exe");
    r.compile().unwrap();
}
#[cfg(not(windows))]
fn icono() {}
