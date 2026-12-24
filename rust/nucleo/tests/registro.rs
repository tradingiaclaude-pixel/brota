//! `brota.log`: `nucleo::registro` y `registrar` de `server.py` (el de verdad) reciben los mismos fallos inventados, con
//! datos privados de mentira, y tienen que dejar las mismas lineas (menos la fecha). Sin red. Necesita `python`.
use nucleo::registro::{borrar, registrar};
use std::path::Path;
use std::process::Command;

const PYTHON: &str = r#"
import importlib.util, json, os, sys
os.environ["BROTA_HOME"] = sys.argv[2]
spec = importlib.util.spec_from_file_location("server", sys.argv[1])
server = importlib.util.module_from_spec(spec)
spec.loader.exec_module(server)
with open(sys.argv[3], encoding="utf-8") as f:
    for donde, tipo, mensaje in json.load(f):
        try:
            raise type(tipo, (Exception,), {})(mensaje)
        except Exception:
            server.registrar(donde)
"#;

/// Los mensajes, con la carpeta de datos (`datos`) y la del usuario (`casa`) de cada lado.
fn fallos(datos: &str, casa: &str) -> Vec<[String; 3]> {
    let dobles = datos.replace('\\', "\\\\");
    let mensajes = [
        "<urlopen error [Errno 11001] getaddrinfo failed>".to_string(),
        "fallo en https://www.youtube.com/watch?v=abc&x=1 ahora".to_string(),
        "escribe a alguien@example.com ya".to_string(),
        "x=http://a@b.c y verhttps://x.y/z fin".to_string(),
        "http:// solo, @solo y arroba@ tambien".to_string(),
        format!("[Errno 13] Permission denied: '{dobles}\\\\estado.json'"),
        format!("no abre {datos}/sub/a.json ni {casa}/Documentos/mi nota.md del todo"),
        "[WinError 3] 'D:\\Cosas privadas\\a.txt' -> \"E:/otra cosa/b\" fin".to_string(),
        "\\\\servidor\\compartido\\x roto".to_string(),
        "leyendo /home/persona/x y algo mas".to_string(),
        "a/b sin ruta, 3 / 4 y https: no".to_string(),
        "'comillas sin ruta' y luego C:\\x\\y z".to_string(),
        "comilla 'sin cerrar en /var/tmp y sigue".to_string(),
        "varias\n   lineas\tcon  espacios".to_string(),
        "ñandú ".repeat(100),
        String::new(),
    ];
    let mut l: Vec<[String; 3]> = mensajes.into_iter().enumerate().map(|(i, m)| [format!("sitio {i}"), "OSError".to_string(), m]).collect();
    // el mismo fallo otra vez no se apunta; con otro tipo, si
    l.push(["sitio 0".into(), "OSError".into(), "repetido".into()]);
    l.push(["sitio 0".into(), "ValueError".into(), "otro tipo".into()]);
    l
}

/// Las lineas sin la fecha (`AAAA-MM-DD HH:MM:SS `), con su final de linea tal cual.
fn sin_fecha(ruta: &Path) -> Vec<String> {
    let texto = String::from_utf8(std::fs::read(ruta).unwrap()).unwrap();
    // sin yt-dlp instalado (CI), server.py ya apunta eso al cargarse
    texto.split_inclusive('\n').map(|l| l.chars().skip(20).collect()).filter(|l: &String| !l.starts_with("importar yt-dlp: ")).collect()
}

#[test]
fn apunta_lo_mismo_que_python() {
    let casa = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
    let (rust, python) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // un registro que ya pasa de 200 KB: el primer fallo lo guarda como brota.log.1
    for t in [&rust, &python] {
        std::fs::write(t.path().join("brota.log"), "x".repeat(200_001)).unwrap();
    }
    let otro = tempfile::tempdir().unwrap();
    let entrada = otro.path().join("fallos.json");
    std::fs::write(&entrada, serde_json::to_vec(&fallos(python.path().to_str().unwrap(), &casa)).unwrap()).unwrap();
    let programa = ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())).expect("hace falta Python para comparar con server.py");
    let servidor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server.py");
    let hecho = Command::new(programa).args(["-B", "-X", "utf8", "-c", PYTHON]).arg(servidor).arg(python.path()).arg(&entrada).output().unwrap();
    assert!(hecho.status.success(), "Python: {}", String::from_utf8_lossy(&hecho.stderr));
    for [donde, tipo, mensaje] in fallos(rust.path().to_str().unwrap(), &casa) {
        registrar(rust.path(), &donde, &tipo, &mensaje);
    }
    let (nuestro, suyo) = (sin_fecha(&rust.path().join("brota.log")), sin_fecha(&python.path().join("brota.log")));
    assert_eq!(nuestro, suyo);
    assert_eq!(nuestro.len(), 17); // 16 mensajes y el de otro tipo
    assert!(!nuestro.concat().contains("privadas") && !nuestro.concat().contains("example.com"));
    assert_eq!(std::fs::metadata(rust.path().join("brota.log.1")).unwrap().len(), 200_001);
    borrar(rust.path()).unwrap();
    assert!(!rust.path().join("brota.log").exists() && !rust.path().join("brota.log.1").exists());
}
