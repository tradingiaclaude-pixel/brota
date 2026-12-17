//! JSON con el mismo formato de texto que `json.dump(data, f, ensure_ascii=False)` de Python:
//! separadores ", " y ": ", texto UTF-8 sin escapar, claves en su orden. Asi un archivo leido y
//! guardado por Rust queda byte a byte igual que si lo hubiera guardado la version Python.
use serde_json::ser::{Formatter, Serializer};
use serde_json::Value;
use std::io;

#[derive(Clone, Copy)]
pub enum JsonFormat {
    PythonDefault,
    PythonCompact,
}

struct FormatterImpl {
    format: JsonFormat,
}

impl Formatter for FormatterImpl {
    fn begin_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else {
            match self.format {
                JsonFormat::PythonDefault => w.write_all(b", "),
                JsonFormat::PythonCompact => w.write_all(b","),
            }
        }
    }
    fn begin_object_key<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else {
            match self.format {
                JsonFormat::PythonDefault => w.write_all(b", "),
                JsonFormat::PythonCompact => w.write_all(b","),
            }
        }
    }
    fn begin_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        match self.format {
            JsonFormat::PythonDefault => w.write_all(b": "),
            JsonFormat::PythonCompact => w.write_all(b":"),
        }
    }
}

/// Texto JSON como lo escribiria Python (con espacios: ", " y ": ").
pub fn a_texto(v: &Value) -> String {
    a_texto_with_format(v, JsonFormat::PythonDefault)
}

/// Texto JSON con formato compacto (sin espacios: "," y ":"), útil para firmas.
pub fn a_texto_compact(v: &Value) -> String {
    a_texto_with_format(v, JsonFormat::PythonCompact)
}

fn a_texto_with_format(v: &Value, format: JsonFormat) -> String {
    let mut sal = Vec::new();
    let mut ser = Serializer::with_formatter(&mut sal, FormatterImpl { format });
    serde::Serialize::serialize(v, &mut ser).expect("un Value siempre se puede escribir");
    String::from_utf8(sal).expect("serde_json escribe UTF-8")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn formato_por_defecto_como_python() {
        let v = json!({"a": 1, "b": [1, 2], "c": {"d": "ñ"}});
        assert_eq!(a_texto(&v), r#"{"a": 1, "b": [1, 2], "c": {"d": "ñ"}}"#);
    }

    #[test]
    fn formato_compacto_sin_espacios() {
        let v = json!({"a": 1, "b": [1, 2], "c": {"d": "ñ"}});
        assert_eq!(a_texto_compact(&v), r#"{"a":1,"b":[1,2],"c":{"d":"ñ"}}"#);
    }
}
