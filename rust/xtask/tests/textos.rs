//! Las comprobaciones de textos y su guion de Python, con el repositorio de verdad y estropeandolo a proposito: los dos tienen que
//! dar por bueno lo mismo y encontrar los mismos fallos.
use std::path::Path;
use std::process::Command;

const ARCHIVOS: [&str; 8] = ["index.html", "docs/index.html", "version.txt", "app.py", "server.py", "herramientas/comprobar-app-idiomas.py", "herramientas/comprobar-web-idiomas.py", "herramientas/prueba_version.py"];

fn lineas(c: &mut Command) -> (bool, Vec<String>) {
    let r = c.output().unwrap();
    let t = format!("{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    (r.status.success(), t.lines().map(|l| l.trim_start_matches([' ', '-']).to_string()).filter(|l| !l.is_empty()).collect())
}

/// Cuantos fallos ve cada uno en esa carpeta. Los de Python que escriben un resumen llevan una linea mas.
fn compara(raiz: &Path, orden: &str, guion: &str, resumen: usize) -> usize {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let (bien_py, py) = lineas(Command::new(python).args(["-X", "utf8", "-I"]).arg(raiz.join("herramientas").join(guion)));
    let (bien_rs, rs) = lineas(Command::new(env!("CARGO_BIN_EXE_xtask")).arg(orden).arg(raiz));
    assert_eq!(bien_py, bien_rs, "{orden}\nPython: {py:#?}\nRust: {rs:#?}");
    let n = if bien_rs { 0 } else { rs.len() };
    if !bien_py {
        assert_eq!(py.len() - resumen, n, "{orden}\nPython: {py:#?}\nRust: {rs:#?}");
    }
    n
}

#[test]
fn ven_lo_mismo_que_los_guiones_de_python() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let t = tempfile::tempdir().unwrap();
    for c in ["docs", "herramientas"] {
        std::fs::create_dir(t.path().join(c)).unwrap();
    }
    for a in ARCHIVOS {
        std::fs::copy(repo.join(a), t.path().join(a)).unwrap();
    }
    let app = |n| assert_eq!(compara(t.path(), "idiomas-app", "comprobar-app-idiomas.py", 0), n);
    let web = |n| assert_eq!(compara(t.path(), "idiomas-web", "comprobar-web-idiomas.py", 1), n);
    let version = |n| assert_eq!(compara(t.path(), "version", "prueba_version.py", 0), n);
    // la web se publica aparte y puede ir una version por detras: en la copia se pone al dia para partir de una sin fallos
    let t_version = std::fs::read_to_string(t.path().join("version.txt")).unwrap();
    let nueva = t_version.split("'ProductVersion', '").nth(1).unwrap().split('\'').next().unwrap();
    let pagina = std::fs::read_to_string(t.path().join("docs/index.html")).unwrap();
    let vieja = pagina.split("const VERSION = \"").nth(1).unwrap().split('"').next().unwrap();
    std::fs::write(t.path().join("docs/index.html"), pagina.replace(vieja, nueva)).unwrap();
    app(0);
    web(0);
    version(0);

    let con = |a: &str, cambio: &dyn Fn(String) -> String, mira: &dyn Fn()| {
        let bueno = std::fs::read_to_string(t.path().join(a)).unwrap();
        let malo = cambio(bueno.clone());
        assert_ne!(bueno, malo, "{a}: el cambio no ha cambiado nada");
        std::fs::write(t.path().join(a), malo).unwrap();
        mira();
        std::fs::write(t.path().join(a), bueno).unwrap();
    };
    // seis idiomas sin un texto nuevo; lo mismo en Explorar y en las pestanas del canal; un texto vacio
    con("index.html", &|s| s + "\ntr(\"Texto \\\"inventado\\\"\") + atr(\"no cuenta\") + tr( \"Otro\" , 1) + tr(\"a medias\" + x)", &|| app(12));
    con("index.html", &|s| s.replacen("const EXPLORE = {", "const EXPLORE = {Inventada: \"x\", \"Dos palabras\": \"y\", ", 1), &|| app(12));
    con("index.html", &|s| s + "\nT(\"videos\", \"Pestaña inventada\") + T(\"a b\", \"no cuenta\")", &|| app(6));
    con("index.html", &|s| s.replacen("const I18N = {\"en\":{", "const I18N = {\"en\":{\"Vacío inventado\":\" \",", 1).replacen("const I18N = {\"en\": {", "const I18N = {\"en\": {\"Vacío inventado\": \" \", ", 1), &|| app(6));
    con("index.html", &|s| s.replacen("const VERSION = \"", "const VERSION = \"9", 1), &|| version(1));
    con("version.txt", &|s| s.replace("filevers=(", "filevers=(9").replace("'FileVersion', '", "'FileVersion', '9"), &|| version(2));
    con("app.py", &|s| s.replace("server.VERSION", "\"1.2.3\""), &|| version(2));
    con("docs/index.html", &|s| s + "<p class=\"a es\" data-t=\"clave-inventada\">x</p><div class=\"test\">", &|| web(2));
    con("docs/index.html", &|s| s + "<h1 data-t=\"titulo\">Otro título</h1><h1 data-t=\"titulo\">Sin cerrar</h2>", &|| web(1));
    con("docs/index.html", &|s| s.replacen("<script>\n// Idioma", "<script>\n// Idioma\nlet = = 1;", 1).replacen("<script>\r\n// Idioma", "<script>\r\n// Idioma\r\nlet = = 1;", 1).replace("prefers-reduced-motion: reduce", "nada"), &|| {
        // el fallo de Node ocupa varias lineas
        let (bien, l) = lineas(Command::new(env!("CARGO_BIN_EXE_xtask")).arg("idiomas-web").arg(t.path()));
        assert!(!bien && l.iter().any(|x| x.contains("sintaxis JS")) && l.iter().any(|x| x == "falta prefers-reduced-motion"), "{l:?}");
    });
    con("docs/index.html", &|s| s.replacen("const VERSION = \"", "const VERSION = \"9", 1), &|| {
        assert!(compara(t.path(), "idiomas-web", "comprobar-web-idiomas.py", 1) >= 3);
    });
}
