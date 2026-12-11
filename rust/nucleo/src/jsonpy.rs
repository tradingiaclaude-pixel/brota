//! JSON con el mismo formato de texto que `json.dump(data, f, ensure_ascii=False)` de Python:
//! separadores ", " y ": ", texto UTF-8 sin escapar, claves en su orden. Asi un archivo leido y
//! guardado por Rust queda byte a byte igual que si lo hubiera guardado la version Python.
use serde_json::ser::{Formatter, Serializer};
use serde_json::Value;
use std::io;

struct FormatoPython;

impl Formatter for FormatoPython {
    fn begin_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }
    fn begin_object_key<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }
    fn begin_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        w.write_all(b": ")
    }
}

/// Texto JSON como lo escribiria Python.
pub fn a_texto(v: &Value) -> String {
    let mut sal = Vec::new();
    let mut ser = Serializer::with_formatter(&mut sal, FormatoPython);
    serde::Serialize::serialize(v, &mut ser).expect("un Value siempre se puede escribir");
    String::from_utf8(sal).expect("serde_json escribe UTF-8")
}
