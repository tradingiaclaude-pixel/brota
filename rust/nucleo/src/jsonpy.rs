//! JSON con el mismo formato de texto que `json.dump(data, f, ensure_ascii=False)` de Python:
//! separadores ", " y ": ", texto UTF-8 sin escapar, claves en su orden. Asi un archivo leido y
//! guardado por Rust queda byte a byte igual que si lo hubiera guardado la version Python.
use serde_json::ser::{Formatter, Serializer};
use serde_json::Value;
use std::io;

/// Los dos separadores que cambian entre un formato y otro; todo lo demas es igual.
struct Separadores {
    entre_elementos: &'static [u8],
    tras_clave: &'static [u8],
}

/// Como `json.dumps(x, ensure_ascii=False)`: ", " y ": ".
const CON_ESPACIOS: Separadores = Separadores { entre_elementos: b", ", tras_clave: b": " };
/// Como `json.dumps(x, separators=(",", ":"), ensure_ascii=False)`: "," y ":".
const COMPACTO: Separadores = Separadores { entre_elementos: b",", tras_clave: b":" };

impl Formatter for &Separadores {
    fn begin_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W, primero: bool) -> io::Result<()> {
        if primero { Ok(()) } else { w.write_all(self.entre_elementos) }
    }
    fn begin_object_key<W: ?Sized + io::Write>(&mut self, w: &mut W, primera: bool) -> io::Result<()> {
        if primera { Ok(()) } else { w.write_all(self.entre_elementos) }
    }
    fn begin_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        w.write_all(self.tras_clave)
    }
}

fn escribir(v: &Value, sep: &Separadores) -> String {
    let mut sal = Vec::new();
    let mut ser = Serializer::with_formatter(&mut sal, sep);
    serde::Serialize::serialize(v, &mut ser).expect("un Value siempre se puede escribir");
    String::from_utf8(sal).expect("serde_json escribe UTF-8")
}

/// Texto JSON como lo escribiria Python (con espacios: ", " y ": ").
pub fn a_texto(v: &Value) -> String {
    escribir(v, &CON_ESPACIOS)
}

/// Texto JSON compacto (sin espacios: "," y ":"), como la `firma(alg)` de `server.py` (con `sort_keys=True`).
/// Todavia no la usa ninguna firma de Rust: es la pieza para portar `firma(alg)`. OJO: no ordena las claves
/// (aqui quedan en su orden); quien firme debe ordenarlas antes. No usarla en la auditoria ni en `datos.rs`:
/// esas firmas y archivos ya guardados llevan espacios.
pub fn a_texto_compacto(v: &Value) -> String {
    escribir(v, &COMPACTO)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn leer(t: &str) -> Value {
        serde_json::from_str(t).unwrap()
    }

    #[test]
    fn formato_por_defecto_como_python() {
        let v = json!({"a": 1, "b": [1, 2], "c": {"d": "ñ"}});
        assert_eq!(a_texto(&v), r#"{"a": 1, "b": [1, 2], "c": {"d": "ñ"}}"#);
    }

    #[test]
    fn formato_compacto_sin_espacios() {
        let v = json!({"a": 1, "b": [1, 2], "c": {"d": "ñ"}});
        assert_eq!(a_texto_compacto(&v), r#"{"a":1,"b":[1,2],"c":{"d":"ñ"}}"#);
    }

    // Las esperadas de abajo salen de Python 3 (`json.dumps(json.loads(x), ensure_ascii=False)` y la
    // variante con `separators=(",", ":")`, que es como `server.py` escribe y firma).
    #[test]
    fn vacios_y_anidados() {
        for (entrada, con_espacios, compacto) in [
            ("{}", "{}", "{}"),
            ("[]", "[]", "[]"),
            (r#"{"a":{},"b":[],"c":[[],{}]}"#, r#"{"a": {}, "b": [], "c": [[], {}]}"#, r#"{"a":{},"b":[],"c":[[],{}]}"#),
            ("[true,false,null]", "[true, false, null]", "[true,false,null]"),
        ] {
            assert_eq!(a_texto(&leer(entrada)), con_espacios, "{entrada}");
            assert_eq!(a_texto_compacto(&leer(entrada)), compacto, "{entrada}");
        }
    }

    #[test]
    fn las_claves_mantienen_su_orden_no_el_alfabetico() {
        let v = leer(r#"{"z":1,"a":2,"m":{"y":1,"b":2}}"#);
        assert_eq!(a_texto(&v), r#"{"z": 1, "a": 2, "m": {"y": 1, "b": 2}}"#);
        assert_eq!(a_texto_compacto(&v), r#"{"z":1,"a":2,"m":{"y":1,"b":2}}"#);
    }

    #[test]
    fn texto_que_no_es_ascii_sale_sin_escapar() {
        assert_eq!(a_texto(&json!("ñ 😀 日本語")), "\"ñ 😀 日本語\"");
        // Un par sustituto escrito como \ud83d\ude00 se lee como un solo caracter y sale sin escapar.
        assert_eq!(a_texto(&leer(r#""\ud83d\ude00""#)), "\"😀\"");
        assert_eq!(a_texto(&leer(r#"{"k\u00e9y":"v"}"#)), r#"{"kéy": "v"}"#);
    }

    #[test]
    fn escapes_como_python() {
        // \n \t comillas y barra con su escape corto; control con \u00xx en minuscula;
        // DEL (0x7f), U+2028 y U+2029 sin escapar (ensure_ascii=False).
        let v = json!("a\nb\t\"c\"\\ \u{1}\u{1f} \u{2028}\u{2029} \u{7f}");
        assert_eq!(a_texto(&v), "\"a\\nb\\t\\\"c\\\"\\\\ \\u0001\\u001f \u{2028}\u{2029} \u{7f}\"");
        assert_eq!(a_texto(&json!("\u{8}\u{c}\r")), r#""\b\f\r""#);
        assert_eq!(a_texto(&json!({"\n": 1})), r#"{"\n": 1}"#);
    }

    #[test]
    fn numeros_escritos_por_python_salen_igual() {
        // Lo que Python guarda (1e+20, 1e-07, -0.0, 1.0...) Rust lo conserva letra a letra.
        let t = "[1.0, -0.0, 1e+20, 100000.0, 0.1, 1e-07, 12345678901234567890, 1.5e+300, 100, -3]";
        assert_eq!(a_texto(&leer(t)), t);
    }

    #[test]
    fn numero_escrito_a_mano_no_siempre_coincide_con_python() {
        // Diferencia conocida: de "1e20" Python saca 1e+20 (igual que Rust), pero de "1E5" Python saca
        // 100000.0 y Rust 1e+5. No afecta a archivos que ya escribio Python; queda anotado aqui.
        assert_eq!(a_texto(&leer("[1e20, 1E5]")), "[1e+20, 1e+5]");
    }
}
