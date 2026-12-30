//! Prueba de ida y vuelta: lo que Python guarda, Rust lo lee y lo vuelve a guardar IGUAL (byte a byte).
//! Los datos son de prueba, creados por `cargo xtask datos-prueba` (BROTA_PRUEBA_ENTRADA);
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
        let v = di.leer(&nombre, json!("ROTO")).unwrap();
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
    let s = estado::cargar(&datos, None, true).unwrap();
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
fn archivo_ausente_da_el_valor_por_defecto_y_roto_da_error() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    fs::write(d.path().join("roto.json"), "{no es json").unwrap();
    assert!(datos.leer("roto.json", json!([])).is_err()); // roto: error, nunca vacio
    assert_eq!(datos.leer("falta.json", json!({"x": 1})).unwrap(), json!({"x": 1}));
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

#[test]
fn guardar_estado_rechaza_rev_mas_vieja_y_sube_rev() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    let mut s = estado::vacio();
    assert_eq!(estado::guardar_estado(&datos, "datos.json", &mut s).unwrap(), Some(1)); // primera vez: rev 0 -> 1
    assert_eq!(datos.leer("datos.json", json!({})).unwrap()["rev"], json!(1));
    let mut otra = estado::vacio(); // otra ventana que se quedo en rev 0
    otra.insert("interests".into(), json!("viejo"));
    assert_eq!(estado::guardar_estado(&datos, "datos.json", &mut otra).unwrap(), None);
    assert_eq!(datos.leer("datos.json", json!({})).unwrap()["interests"], json!("")); // no se piso
    let mut al_dia = estado::cargar(&datos, None, false).unwrap(); // rev 1
    al_dia.insert("interests".into(), json!("nuevo"));
    assert_eq!(estado::guardar_estado(&datos, "datos.json", &mut al_dia).unwrap(), Some(2));
    assert_eq!(datos.leer("datos.json", json!({})).unwrap()["interests"], json!("nuevo"));
    assert!(d.path().join("copias").read_dir().unwrap().count() >= 1); // copia del dia
}

#[test]
fn guardar_estado_conserva_claves_de_la_v1() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    let previo = json!({"rev": 3, "blockedIds": {"Canal": "UC123"}, "noShorts": true, "subsSeen": {"UC123": 1700000000}});
    datos.guardar("datos.json", &previo).unwrap();
    let mut s = estado::cargar(&datos, None, false).unwrap();
    s.insert("interests".into(), json!("nuevo")); // otro cambio cualquiera
    assert_eq!(estado::guardar_estado(&datos, "datos.json", &mut s).unwrap(), Some(4));
    let guardado = datos.leer("datos.json", json!({})).unwrap();
    for clave in ["blockedIds", "noShorts", "subsSeen"] {
        assert_eq!(guardado[clave], previo[clave], "{clave}");
    }
}

#[test]
fn archivo_con_nan_no_se_pierde() {
    let d = tempfile::tempdir().unwrap();
    let datos = Datos::en(d.path()).unwrap();
    let original = b"{\"rev\": 5, \"x\": NaN, \"y\": [Infinity, -Infinity], \"historial\": \"importante\"}";
    fs::write(d.path().join("datos.json"), original).unwrap();
    assert!(datos.leer("datos.json", json!({})).is_err());
    let mut s = estado::vacio();
    s.insert("rev".into(), json!(9));
    assert!(estado::guardar_estado(&datos, "datos.json", &mut s).is_err()); // no escribe encima
    assert!(estado::cargar(&datos, None, false).is_err());
    assert_eq!(fs::read(d.path().join("datos.json")).unwrap(), original); // el original sigue intacto
    let copias: Vec<_> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.starts_with("datos.json.roto-")).collect();
    assert_eq!(copias.len(), 1, "debe quedar una copia del original");
    assert_eq!(fs::read(d.path().join(&copias[0])).unwrap(), original);
}

#[test]
fn fecha_de_la_copia_en_hora_local() {
    use nucleo::datos::fecha_con_desfase;
    // 11/12/2026 23:30 UTC: en España (UTC+1) ya es 12/12; en UTC sigue siendo 11/12.
    let t = 1_797_031_800; // 2026-12-11T23:30:00Z
    assert_eq!(fecha_con_desfase(t, 0), "2026-12-11");
    assert_eq!(fecha_con_desfase(t, 3600), "2026-12-12");
    assert_eq!(fecha_con_desfase(t, -5 * 3600), "2026-12-11");
    let h = nucleo::datos::hoy();
    assert!(h.len() == 10 && h.as_bytes()[4] == b'-');
}
