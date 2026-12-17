//! Idiomas de Brota 4.0 (T28). Los textos viven en `idiomas/<codigo>.ftl` (Fluent, un archivo por idioma) y
//! van dentro del programa. Siete idiomas: es (base), en, fr, de, zh-Hans, zh-Hant y ja.
//! Si a un idioma le faltara una clave se usa el español; el CI hace que eso no pueda ocurrir.
use crate::datos::Datos;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

/// (codigo, nombre en su propio idioma). El nombre siempre se ve igual, en el idioma que sea la app.
pub const IDIOMAS: [(&str, &str); 7] = [
    ("es", "Español"),
    ("en", "English"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("zh-Hans", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("ja", "日本語"),
];

/// El texto Fluent de cada idioma, en el mismo orden que `IDIOMAS`.
pub const FTL: [&str; 7] = [
    include_str!("../idiomas/es.ftl"),
    include_str!("../idiomas/en.ftl"),
    include_str!("../idiomas/fr.ftl"),
    include_str!("../idiomas/de.ftl"),
    include_str!("../idiomas/zh-Hans.ftl"),
    include_str!("../idiomas/zh-Hant.ftl"),
    include_str!("../idiomas/ja.ftl"),
];

pub struct Idiomas {
    bundles: Vec<FluentBundle<FluentResource>>,
}

impl Default for Idiomas {
    fn default() -> Self {
        Self::new()
    }
}

impl Idiomas {
    pub fn new() -> Self {
        let bundles = IDIOMAS
            .iter()
            .zip(FTL.iter())
            .map(|((codigo, _), ftl)| {
                let li: LanguageIdentifier = codigo.parse().unwrap_or_default();
                let mut b = FluentBundle::new(vec![li]);
                b.set_use_isolating(false); // sin marcas invisibles alrededor de los datos
                let r = match FluentResource::try_new(ftl.to_string()) {
                    Ok(r) => r,
                    Err((r, _)) => r, // lo bueno se usa; el CI falla si hay algun error de sintaxis
                };
                let _ = b.add_resource(r);
                b
            })
            .collect();
        Idiomas { bundles }
    }

    fn formatear(&self, i: usize, clave: &str, args: Option<&FluentArgs>) -> String {
        for idx in [i, 0] {
            if let Some(b) = self.bundles.get(idx) {
                if let Some(p) = b.get_message(clave).and_then(|m| m.value()) {
                    let mut errores = vec![];
                    return b.format_pattern(p, args, &mut errores).into_owned();
                }
            }
        }
        clave.to_string()
    }

    /// Un texto sin datos.
    pub fn t(&self, i: usize, clave: &str) -> String {
        self.formatear(i, clave, None)
    }

    /// Un texto con un dato (`$texto`).
    pub fn con_texto(&self, i: usize, clave: &str, texto: &str) -> String {
        let mut a = FluentArgs::new();
        a.set("texto", texto.to_string());
        self.formatear(i, clave, Some(&a))
    }

    /// Un texto con un numero (`$n`), con el plural de cada idioma.
    pub fn con_n(&self, i: usize, clave: &str, n: i64) -> String {
        let mut a = FluentArgs::new();
        a.set("n", n);
        self.formatear(i, clave, Some(&a))
    }
}

/// Indice de un codigo de idioma ("de" -> 3).
pub fn indice(codigo: &str) -> Option<usize> {
    IDIOMAS.iter().position(|(c, _)| *c == codigo)
}

/// Idioma que le toca a un idioma de sistema como "es-ES", "zh_TW", "de_DE.UTF-8" o "zh-Hant-HK".
/// Si no es uno de los siete, español.
pub fn detectar(sistema: &str) -> usize {
    let bajo = sistema.to_lowercase();
    let partes: Vec<&str> = bajo.split(|c| c == '-' || c == '_' || c == '.' || c == '@').collect();
    let lengua = partes.first().copied().unwrap_or("");
    if lengua == "zh" {
        let trad = partes.iter().skip(1).any(|p| ["hant", "tw", "hk", "mo"].contains(p));
        return indice(if trad { "zh-Hant" } else { "zh-Hans" }).unwrap_or(0);
    }
    indice(lengua).unwrap_or(0)
}

/// El idioma del sistema (o español si no se puede saber).
pub fn del_sistema() -> usize {
    sys_locale::get_locale().map(|l| detectar(&l)).unwrap_or(0)
}

const ARCHIVO: &str = "idioma.txt";

/// Lo que eligio la persona en Ajustes: `Some(indice)` o `None` si esta en «Automático» (o nunca eligio).
/// Va en su propio archivo, `idioma.txt`: no toca `datos.json` ni cambia el formato de los datos.
pub fn elegido(d: &Datos) -> Option<usize> {
    let t = std::fs::read_to_string(d.ruta(ARCHIVO)).ok()?;
    indice(t.trim())
}

pub fn guardar_eleccion(d: &Datos, eleccion: Option<usize>) -> std::io::Result<()> {
    let texto = eleccion.and_then(|i| IDIOMAS.get(i)).map(|(c, _)| *c).unwrap_or("auto");
    std::fs::write(d.ruta(ARCHIVO), texto)
}

/// Idioma con el que arranca: el elegido, y si no, el del sistema.
pub fn al_arrancar(d: &Datos) -> usize {
    elegido(d).unwrap_or_else(del_sistema)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
    use std::collections::BTreeSet;

    fn variables_de_expresion(e: &InlineExpression<&str>, v: &mut BTreeSet<String>) {
        match e {
            InlineExpression::VariableReference { id } => {
                v.insert(id.name.to_string());
            }
            InlineExpression::Placeable { expression } => variables_de_expr(expression, v),
            _ => {}
        }
    }
    fn variables_de_expr(e: &Expression<&str>, v: &mut BTreeSet<String>) {
        match e {
            Expression::Inline(i) => variables_de_expresion(i, v),
            Expression::Select { selector, variants } => {
                variables_de_expresion(selector, v);
                for var in variants {
                    variables_de_patron(&var.value, v);
                }
            }
        }
    }
    fn variables_de_patron(p: &Pattern<&str>, v: &mut BTreeSet<String>) {
        for el in &p.elements {
            if let PatternElement::Placeable { expression } = el {
                variables_de_expr(expression, v);
            }
        }
    }

    /// clave -> variables que usa
    fn claves(ftl: &str) -> std::collections::BTreeMap<String, BTreeSet<String>> {
        let r = match fluent_syntax::parser::parse(ftl) {
            Ok(r) => r,
            Err((_, e)) => panic!("error de sintaxis Fluent: {e:?}"),
        };
        let mut m = std::collections::BTreeMap::new();
        for e in &r.body {
            if let Entry::Message(msg) = e {
                let mut v = BTreeSet::new();
                if let Some(p) = &msg.value {
                    variables_de_patron(p, &mut v);
                }
                m.insert(msg.id.name.to_string(), v);
            }
        }
        m
    }

    #[test]
    fn los_siete_idiomas_tienen_las_mismas_claves_y_variables() {
        let base = claves(FTL[0]);
        assert!(base.len() > 50, "el español debe tener todas las claves");
        for ((codigo, _), ftl) in IDIOMAS.iter().zip(FTL.iter()).skip(1) {
            let otro = claves(ftl);
            let faltan: Vec<_> = base.keys().filter(|k| !otro.contains_key(*k)).collect();
            let sobran: Vec<_> = otro.keys().filter(|k| !base.contains_key(*k)).collect();
            assert!(faltan.is_empty(), "{codigo}: faltan claves {faltan:?}");
            assert!(sobran.is_empty(), "{codigo}: sobran claves {sobran:?}");
            for (k, v) in &base {
                assert_eq!(&otro[k], v, "{codigo}: la clave «{k}» usa otras variables que el español");
            }
        }
    }

    #[test]
    fn ningun_texto_esta_vacio_ni_sin_traducir() {
        let i = Idiomas::new();
        let base = claves(FTL[0]);
        let con_todo = |idx: usize, k: &str| {
            let mut a = FluentArgs::new();
            a.set("texto", "DATO".to_string());
            a.set("n", 2i64);
            i.formatear(idx, k, Some(&a))
        };
        // textos que pueden ser iguales al español en otros idiomas (nombres propios, marcas, formas internacionales)
        let iguales_permitidos = ["historial", "idioma-auto", "tema-humor", "tema-cine", "tema-musica", "buscar-titulo", "ajustes-pie", "cat-podcasts", "explorar-shorts"];
        for k in base.keys() {
            let es = con_todo(0, k);
            assert!(!es.replace("DATO", "").trim().is_empty(), "es: «{k}» vacia");
            for idx in 1..IDIOMAS.len() {
                let t = con_todo(idx, k);
                let cod = IDIOMAS[idx].0;
                assert!(!t.replace("DATO", "").trim().is_empty(), "{cod}: «{k}» vacia");
                assert!(!t.contains("{$") && !t.contains("{ $"), "{cod}: «{k}» con variable sin resolver: {t}");
                if base[k].contains("texto") {
                    assert!(t.contains("DATO"), "{cod}: «{k}» no muestra el dato: {t}");
                }
                if t == es && !iguales_permitidos.contains(&k.as_str()) && es.replace("DATO", "").chars().filter(|c| c.is_alphabetic()).count() > 4 {
                    panic!("{cod}: «{k}» sigue igual que en español: {t}");
                }
            }
        }
    }

    #[test]
    fn el_plural_sigue_las_reglas_de_cada_idioma() {
        let i = Idiomas::new();
        assert_eq!(i.con_n(0, "n-videos", 1), "1 vídeo");
        assert_eq!(i.con_n(0, "n-videos", 3), "3 vídeos");
        assert!(i.con_n(1, "n-videos", 1).starts_with("1 "));
        assert!(!i.con_n(1, "n-videos", 1).ends_with('s'));
        assert!(i.con_n(1, "n-videos", 5).ends_with('s'));
        assert!(i.con_n(6, "n-videos", 1).contains('1'));
    }

    #[test]
    fn los_datos_se_copian_tal_cual() {
        let i = Idiomas::new();
        assert_eq!(i.con_texto(0, "version-pie", "1.0.0"), "Versión 1.0.0");
        for idx in 0..IDIOMAS.len() {
            assert!(i.con_texto(idx, "copia-guardada", "C:\\x\\ñ 日本").contains("C:\\x\\ñ 日本"));
        }
    }

    #[test]
    fn detecta_el_idioma_del_sistema() {
        assert_eq!(detectar("es-ES"), 0);
        assert_eq!(detectar("en_US.UTF-8"), 1);
        assert_eq!(detectar("fr-CA"), 2);
        assert_eq!(detectar("de_DE"), 3);
        assert_eq!(detectar("zh-CN"), 4);
        assert_eq!(detectar("zh"), 4);
        assert_eq!(detectar("zh-Hans-CN"), 4);
        assert_eq!(detectar("zh-TW"), 5);
        assert_eq!(detectar("zh-HK"), 5);
        assert_eq!(detectar("zh_Hant_TW"), 5);
        assert_eq!(detectar("ja-JP"), 6);
        assert_eq!(detectar("pt-BR"), 0); // no esta entre los siete: español
        assert_eq!(detectar(""), 0);
    }

    #[test]
    fn la_eleccion_se_guarda_en_su_archivo_y_automatico_la_borra_del_todo() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos { raiz: t.path().to_path_buf() };
        assert_eq!(elegido(&d), None);
        guardar_eleccion(&d, Some(3)).unwrap();
        assert_eq!(elegido(&d), Some(3));
        assert_eq!(std::fs::read_to_string(d.ruta("idioma.txt")).unwrap(), "de");
        guardar_eleccion(&d, None).unwrap();
        assert_eq!(elegido(&d), None);
        std::fs::write(d.ruta("idioma.txt"), "klingon").unwrap();
        assert_eq!(elegido(&d), None); // un valor raro se ignora, no rompe el arranque
        assert!(!d.ruta("datos.json").exists()); // nunca toca datos.json
    }

    #[test]
    fn todas_las_claves_que_usa_el_codigo_existen() {
        let base = claves(FTL[0]);
        let fuentes = [
            include_str!("../../brota/ui/main.slint"),
            include_str!("../../brota/src/main.rs"),
            include_str!("../../brota/src/rep.rs"),
        ];
        let mut usadas = BTreeSet::new();
        for f in fuentes {
            // las llamadas son siempre L.t(L.idioma, "clave"), L.tt(..), L.tn(..) en el Slint y tr("clave"), tr_t(..), tr_n(..) en Rust
            for patron in ["L.t(L.idioma, \"", "L.tt(L.idioma, \"", "L.tn(L.idioma, \"", "tr(\"", "tr_t(\"", "tr_n(\""] {
                for (p, _) in f.match_indices(patron) {
                    let tras = &f[p + patron.len()..];
                    if let Some(b) = tras.find('"') {
                        usadas.insert(tras[..b].to_string());
                    }
                }
            }
        }
        assert!(usadas.len() > 30, "deberia encontrar las claves usadas en el codigo, encontro {}", usadas.len());
        let sin_texto: Vec<_> = usadas.iter().filter(|k| !base.contains_key(*k)).collect();
        assert!(sin_texto.is_empty(), "el codigo usa claves que no existen en es.ftl: {sin_texto:?}");
        // y toda clave de es.ftl aparece escrita entre comillas en alguna parte del codigo (si no, sobra)
        let todo: String = fuentes.join("\n");
        let sin_uso: Vec<_> = base.keys().filter(|k| !todo.contains(&format!("\"{k}\""))).collect();
        assert!(sin_uso.is_empty(), "hay claves en es.ftl que el codigo no usa (¿sobran?): {sin_uso:?}");
    }
}
