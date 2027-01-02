//! Lo que la CI mira en los textos: los idiomas de la app y de la web, y que la version sea la misma en todas partes.
//! Dicen lo mismo que `comprobar-app-idiomas.py`, `comprobar-web-idiomas.py` y `prueba_version.py` (`tests/textos.rs` los compara).
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type Fallos = Result<Vec<String>, String>;

/// La carpeta del repositorio: la que se diga o, de fabrica, la de este codigo.
pub fn comprobar(que: fn(&Path) -> Fallos, raiz: Option<&str>) -> Result<(), String> {
    let raiz = raiz.map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")), PathBuf::from);
    let fallos = que(&raiz)?;
    if fallos.is_empty() {
        println!("Bien");
        return Ok(());
    }
    Err(fallos.join("\n"))
}

fn leer(raiz: &Path, n: &str) -> Result<String, String> {
    std::fs::read_to_string(raiz.join(n)).map(|t| t.replace("\r\n", "\n")).map_err(|e| format!("{n}: {e}"))
}

/// Lo que hay entre cada `a` y el `b` que le sigue.
fn entre<'a>(s: &'a str, a: &'a str, b: &'a str) -> impl Iterator<Item = &'a str> {
    s.split(a).skip(1).filter_map(move |x| x.split_once(b).map(|(x, _)| x))
}

fn letra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Lo que sigue a cada llamada a `nombre(`, sin contar otras que solo acaben igual.
fn llamadas<'a>(s: &'a str, nombre: &'a str) -> impl Iterator<Item = &'a str> {
    s.match_indices(nombre).filter(move |(i, _)| !s[..*i].chars().next_back().is_some_and(letra)).map(move |(i, n)| &s[i + n.len()..])
}

/// Un texto entre comillas al principio de `s`, y lo que queda detras.
fn comillas(s: &str) -> Option<(String, &str)> {
    let mut it = serde_json::Deserializer::from_str(s.strip_prefix('"').map(|_| s)?).into_iter::<String>();
    let t = it.next()?.ok()?;
    Some((t, &s[it.byte_offset()..]))
}

fn linea<'a>(s: &'a str, empieza: &str) -> Result<&'a str, String> {
    s.lines().find_map(|l| l.strip_prefix(empieza)).ok_or_else(|| format!("no encuentro «{empieza}»"))
}

fn diccionario(json: &str) -> Result<Map<String, Value>, String> {
    serde_json::from_str(json).map_err(|e| format!("los textos no se pueden leer: {e}"))
}

/// Los textos de un idioma: clave y valor.
fn textos(v: &Value) -> impl Iterator<Item = (&str, &str)> {
    v.as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v.as_str().unwrap_or("")))
}

pub fn idiomas_app(raiz: &Path) -> Fallos {
    let codigo = leer(raiz, "index.html")?;
    let dic = diccionario(linea(&codigo, "const I18N = ")?.trim_end().trim_end_matches(';'))?;
    let mut claves: BTreeSet<String> = dic.values().flat_map(textos).map(|(k, _)| k.to_string()).collect();
    for resto in llamadas(&codigo, "tr(") {
        if let Some((t, _)) = comillas(resto.trim_start()).filter(|(_, r)| r.trim_start().starts_with([',', ')'])) {
            claves.insert(t);
        }
    }
    // las etiquetas de Explorar y las pestanas del canal se traducen al pintarse, sin tr("...")
    let mut etiquetas = BTreeSet::new();
    for antes in linea(&codigo, "const EXPLORE = ")?.split(": \"").collect::<Vec<_>>().split_last().map_or(&[][..], |(_, x)| x) {
        let t = match antes.strip_suffix('"') {
            Some(x) => x.rsplit('"').next().unwrap_or(""),
            None => &antes[antes.trim_end_matches(letra).len()..],
        };
        etiquetas.insert(t.to_string());
    }
    for resto in llamadas(&codigo, "T(\"") {
        if let Some((_, t)) = resto.split_once("\", \"").filter(|(x, _)| !x.is_empty() && x.chars().all(letra)) {
            etiquetas.extend(t.split_once('"').filter(|(t, r)| !t.is_empty() && r.starts_with(')')).map(|(t, _)| t.to_string()));
        }
    }
    claves.extend(etiquetas.into_iter().filter(|t| t != "Shorts" && !t.is_empty())); // «Shorts» se dice igual en todos
    let mut fallos: Vec<String> = ["en", "fr", "de", "zh-CN", "zh-TW", "ja"].iter().filter(|i| !dic.contains_key(**i)).map(|i| format!("falta el idioma {i}")).collect();
    for (idioma, t) in &dic {
        fallos.extend(claves.iter().filter(|k| t.get(k.as_str()).is_none()).map(|k| format!("{idioma}: falta «{k}»")));
        fallos.extend(textos(t).filter(|(k, v)| !k.trim().is_empty() && v.trim().is_empty()).map(|(k, _)| format!("{idioma}: vacío «{k}»")));
    }
    Ok(fallos)
}

/// `a-z`, `0-9` y `-`: como son las claves de la web.
fn clave(k: &str) -> bool {
    !k.is_empty() && k.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn numero(v: &str) -> bool {
    !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit() || c == b'.')
}

pub fn idiomas_web(raiz: &Path) -> Fallos {
    const IDIOMAS: [&str; 7] = ["es", "en", "fr", "de", "zh-Hans", "zh-Hant", "ja"];
    let s = leer(raiz, "docs/index.html")?;
    let t = entre(&s, "const T = ", ";\nconst IDIOMAS").next().ok_or("no encuentro los textos de la web")?;
    let t = diccionario(&t.replace("<\\/", "</"))?;
    let mut f = Vec::new();
    if t.keys().map(String::as_str).collect::<BTreeSet<_>>() != IDIOMAS.into() {
        f.push(format!("idiomas en T: {:?}", t.keys().collect::<Vec<_>>()));
    }
    let de = |l: &str| t.get(l).into_iter().flat_map(textos).collect::<std::collections::BTreeMap<_, _>>();
    let es = de("es");
    for l in IDIOMAS {
        let suyos = de(l);
        let (faltan, sobran): (Vec<_>, Vec<_>) = (es.keys().filter(|k| !suyos.contains_key(*k)).collect(), suyos.keys().filter(|k| !es.contains_key(*k)).collect());
        if !faltan.is_empty() || !sobran.is_empty() {
            f.push(format!("{l}: faltan {faltan:?} sobran {sobran:?}"));
        }
        let vacios: Vec<_> = suyos.iter().filter(|(_, v)| v.trim().is_empty()).map(|(k, _)| k).collect();
        if !vacios.is_empty() {
            f.push(format!("{l}: vacíos {vacios:?}"));
        }
    }
    let usados: BTreeSet<&str> = ["data-t=\"", "data-alt=\"", "data-aria=\""].iter().flat_map(|a| entre(&s, a, "\"")).filter(|k| clave(k)).collect();
    f.extend(usados.iter().filter(|k| !es.contains_key(*k)).map(|k| format!("el HTML usa {k} y no está en los textos")));
    f.extend(["titulo", "descripcion", "og-descripcion", "selector-beta", "aria-idioma", "tema-oscuro", "tema-claro"].iter().filter(|k| !es.contains_key(*k)).map(|k| format!("falta {k}")));
    if entre(&s, "class=\"", "\"").any(|c| c.split_whitespace().any(|x| x == "es" || x == "en")) {
        f.push("quedan clases class=\"es\"/class=\"en\"".into());
    }
    // el texto fijo del HTML (lo que ven buscadores y quien no tiene JS) debe ser el del diccionario es
    for trozo in s.split('<').collect::<Vec<_>>().windows(2) {
        let Some((etiqueta, texto)) = trozo[0].split_once('>') else { continue };
        let nombre = &etiqueta[..etiqueta.find(|c| !letra(c)).unwrap_or(etiqueta.len())];
        let Some(k) = entre(etiqueta, "data-t=\"", "\"").find(|k| clave(k)) else { continue };
        let cierra = trozo[1].strip_prefix('/').and_then(|x| x.strip_prefix(nombre)).is_some_and(|x| x.starts_with('>'));
        if !nombre.is_empty() && cierra && es.get(k).is_some_and(|v| *v != texto) {
            f.push(format!("HTML estático de {k} distinto del diccionario es"));
        }
    }
    let v = entre(&s, "const VERSION = \"", "\"").find(|v| numero(v)).ok_or("no encuentro VERSION")?;
    if entre(&s, "\"softwareVersion\":\"", "\"").find(|v| numero(v)) != Some(v) {
        f.push("softwareVersion no coincide con VERSION".into());
    }
    if entre(&s, "<span data-v>", "</span>").filter(|x| !x.contains('<')).collect::<BTreeSet<_>>() != [v].into() {
        f.push("algún data-v no coincide con VERSION".into());
    }
    let con_version: Vec<_> = es.iter().filter(|(_, x)| x.contains("<span data-v>")).map(|(k, _)| *k).collect();
    if con_version.is_empty() {
        f.push("ningún texto lleva <span data-v>".into());
    }
    for l in IDIOMAS {
        let suyos = de(l);
        f.extend(con_version.iter().filter(|k| !suyos.get(*k).is_some_and(|x| x.contains(&format!("<span data-v>{v}</span>")))).map(|k| format!("{l}: {k} no lleva la versión {v}")));
    }
    if !leer(raiz, "version.txt")?.contains(&format!("StringStruct('ProductVersion', '{v}')")) {
        f.push(format!("VERSION {v} no coincide con version.txt"));
    }
    if s.contains("data-i=\"s") {
        f.push("queda data-i=\"s…\" (choca con los botones de capturas)".into());
    }
    if !s.contains("prefers-reduced-motion: reduce") {
        f.push("falta prefers-reduced-motion".into());
    }
    if !s.contains("id=\"tema\"") || !s.contains("id=\"lang\"") {
        f.push("faltan el botón de tema o el selector de idioma".into());
    }
    let js = entre(&s, "<script>\n// Idioma", "</script>").next().ok_or("no encuentro el guion de la web")?;
    f.extend(sintaxis(&format!("//{js}"))?);
    Ok(f)
}

/// Lo que diga Node del guion, sin ejecutarlo.
fn sintaxis(js: &str) -> Result<Option<String>, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mal = |e: std::io::Error| format!("hace falta Node para mirar el guion de la web: {e}");
    let mut p = Command::new("node").args(["--check", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(mal)?;
    p.stdin.take().expect("con entrada").write_all(js.as_bytes()).map_err(mal)?;
    let r = p.wait_with_output().map_err(mal)?;
    Ok((!r.status.success()).then(|| format!("sintaxis JS: {}", String::from_utf8_lossy(&r.stderr).chars().take(300).collect::<String>())))
}

pub fn version(raiz: &Path) -> Fallos {
    let (app, vt) = (leer(raiz, "app.py")?, leer(raiz, "version.txt")?);
    let servidor = leer(raiz, "server.py")?;
    let v = linea(&servidor, "VERSION = \"")?.split('"').next().unwrap_or("");
    let n: Vec<&str> = v.split('.').collect();
    if n.len() != 3 || !n.iter().all(|x| numero(x)) {
        return Err(format!("server.py: VERSION es «{v}»"));
    }
    let mut f = Vec::new();
    let pagina = leer(raiz, "index.html")?;
    let suya = linea(&pagina, "const VERSION = \"").ok().and_then(|x| x.split_once("\";")).map_or("", |(x, _)| x);
    if suya != v {
        f.push(format!("index.html: VERSION es «{suya}», no {v}"));
    }
    let valores: Vec<&str> = app.split("\"DisplayVersion\":").skip(1).map(str::trim_start).collect();
    if valores.iter().any(|x| x.starts_with('"')) {
        f.push("app.py lleva DisplayVersion escrito a mano".into());
    }
    if !valores.iter().any(|x| x.starts_with("server.VERSION")) {
        f.push("app.py no saca DisplayVersion de server.VERSION".into());
    }
    f.extend(["FileVersion", "ProductVersion"].iter().filter(|c| !vt.contains(&format!("StringStruct('{c}', '{v}')"))).map(|c| format!("version.txt: {c} no es {v}")));
    let cuatro = format!("({}, 0)", n.join(", "));
    if ["filevers", "prodvers"].iter().any(|c| !vt.contains(&format!("{c}={cuatro}"))) {
        f.push(format!("version.txt: filevers/prodvers no son {v}"));
    }
    Ok(f)
}
