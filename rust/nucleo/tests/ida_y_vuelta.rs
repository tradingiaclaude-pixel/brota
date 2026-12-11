//! Prueba de ida y vuelta: lo que Python guarda, Rust lo lee y lo vuelve a guardar IGUAL (byte a byte).
//! Los datos son de prueba, creados por `herramientas/crear_datos_prueba.py` (BROTA_PRUEBA_ENTRADA);
//! con BROTA_PRUEBA_SALIDA se dejan los archivos de Rust para que Python los compare.
use nucleo::{datos::Datos, estado, jsonpy};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

fn jsons(d: &Path, rel: &Path, sal: &mut Vec<PathBuf>) {
    for e in fs::read_dir(d.join(rel)).unwrap() {
        let e = e.unwrap();
        let r = rel.join(e.file_name());
        if e.file_type().unwrap().is_dir() { jsons(d, &r, sal) } else if r.extension().map_or(false, |x| x == "json") { sal.push(r) }
    }
}

#[test]
fn formato_igual_que_python() {
    let v = json!({"a": [1, 2, {}], "b": {}, "c": "ñ 😀 \u{1}", "d": []});
    assert_eq!(jsonpy::a_texto(&v), "{\"a\": [1, 2, {}], \"b\": {}, \"c\": \"ñ 😀 \\u0001\", \"d\": []}");
}

#[test]
fn ida_y_vuelta_identica_a_python() {
    let Some(entrada) = std::env::var_os("BROTA_PRUEBA_ENTRADA") else {
        eprintln!("sin BROTA_PRUEBA_ENTRADA: se omite (la prueba completa corre en CI)");
        return;
    };
    let entrada = PathBuf::from(entrada);
    let salida = std::env::var_os("BROTA_PRUEBA_SALIDA").map(PathBuf::from).unwrap_or_else(|| tempfile::tempdir().unwrap().into_path());
    let (di, ds) = (Datos::en(&entrada).unwrap(), Datos::en(&salida).unwrap());
    let mut lista = vec![];
    jsons(&entrada, Path::new(""), &mut lista);
    assert!(lista.len() >= 10, "faltan archivos de prueba: {lista:?}");
    for r in lista {
        let nombre = r.to_string_lossy().replace('\\', "/");
        let v = di.leer(&nombre, json!("ROTO"));
        assert_ne!(v, json!("ROTO"), "{nombre} no se pudo leer");
        ds.guardar(&nombre, &v).unwrap();
        assert_eq!(fs::read(entrada.join(&r)).unwrap(), fs::read(salida.join(&r)).unwrap(), "{nombre}: no queda igual byte a byte");
    }
}

#[test]
fn estado_mezcla_con_los_valores_de_fabrica() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    datos.guardar("datos.json", &json!({"rev": 7, "propio": 1})).unwrap();
    let s = estado::cargar(&datos, None, true);
    assert_eq!(s["rev"], json!(7));
    assert_eq!(s["propio"], json!(1));
    assert_eq!(s["claude"], json!(true)); // no estaba: sigue como estaba la nota
    assert_eq!(s["history"], json!([]));
    let (primera, _) = s.iter().next().unwrap();
    assert_eq!(primera, "history"); // el orden de EMPTY primero, como el dict de Python
}

#[test]
fn archivo_de_usuario_como_python() {
    // sha256("usuario-de-prueba-1")[:20] se compara en CI con Python; aqui, forma y longitud.
    let f = estado::archivo_de_usuario("usuario-de-prueba-1");
    assert!(f.starts_with("usuarios/") && f.ends_with(".json") && f.len() == "usuarios/".len() + 20 + 5);
}

#[test]
fn archivo_roto_o_ausente_da_el_valor_por_defecto() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    fs::write(d.path().join("roto.json"), "{no es json").unwrap();
    assert_eq!(datos.leer("roto.json", json!([])), json!([]));
    assert_eq!(datos.leer("falta.json", json!({"x": 1})), json!({"x": 1}));
}

#[test]
fn copia_del_dia_y_se_quedan_las_ultimas() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    datos.guardar("datos.json", &json!({"rev": 1})).unwrap();
    for dia in 1..=9 {
        datos.copia_del_dia("datos.json", 7, &format!("2026-12-0{dia}")).unwrap();
    }
    datos.copia_del_dia("datos.json", 7, "2026-12-09").unwrap(); // la segunda del dia no hace nada
    let mut n: Vec<_> = fs::read_dir(d.path().join("copias")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    n.sort();
    assert_eq!(n.len(), 7);
    assert_eq!(n[0], "datos-2026-12-03.json");
}
