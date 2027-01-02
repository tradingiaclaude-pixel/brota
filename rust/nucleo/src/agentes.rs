//! `brota agentes`: como conectar `brota mcp` a Claude Code, Codex, OpenCode y Antigravity (`agentes.py`).
//!
//! Sin --escribir solo ensena. Con --escribir guarda una copia del archivo y anade unicamente la entrada «brota»: los demas
//! servidores y ajustes se quedan como estaban. De esos archivos nunca se ensena nada que no sea «brota».
use crate::terminal::Fallo;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

const NO_SE_TOCA: &str = "El archivo no tiene la forma esperada: no se toca.";

/// `os.path.expanduser("~")`
pub fn casa() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}

fn carpeta_de(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// El programa que abre el servidor MCP (con `mcp` detras).
fn orden() -> PathBuf {
    let yo = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("brota"));
    if cfg!(windows) {
        let instalada = carpeta_de("LOCALAPPDATA").unwrap_or_default().join("Programs").join("Brota").join("terminal").join("brota.exe");
        return if instalada.is_file() { instalada } else { yo };
    }
    let enlace = Path::new("/usr/bin/brota");
    match (enlace.canonicalize(), yo.canonicalize()) {
        (Ok(a), Ok(b)) if a == b => enlace.to_path_buf(),
        _ => yo,
    }
}

struct Agente {
    id: &'static str,
    nombre: &'static str,
    archivo: PathBuf,
    /// Donde va la entrada dentro del archivo.
    claves: &'static [&'static str],
    entrada: Value,
}

/// La documentacion de cada uno, en diseno/terminal-mcp.md.
fn agentes() -> [Agente; 4] {
    let exe = orden().to_string_lossy().into_owned();
    let opencode = carpeta_de("XDG_CONFIG_HOME").unwrap_or_else(|| casa().join(".config")).join("opencode");
    let (oc, occ) = (opencode.join("opencode.json"), opencode.join("opencode.jsonc"));
    [
        Agente {
            id: "claude",
            nombre: "Claude Code",
            archivo: carpeta_de("CLAUDE_CONFIG_DIR").unwrap_or_else(casa).join(".claude.json"),
            claves: &["mcpServers"],
            entrada: json!({"type": "stdio", "command": exe, "args": ["mcp"], "env": {}}),
        },
        Agente {
            id: "codex",
            nombre: "Codex",
            archivo: carpeta_de("CODEX_HOME").unwrap_or_else(|| casa().join(".codex")).join("config.toml"),
            claves: &["mcp_servers"],
            entrada: json!({"command": exe, "args": ["mcp"]}),
        },
        Agente {
            id: "opencode",
            nombre: "OpenCode",
            archivo: if !oc.exists() && occ.exists() { occ } else { oc },
            claves: &["mcp"],
            entrada: json!({"type": "local", "command": [exe, "mcp"], "enabled": true}),
        },
        Agente {
            id: "antigravity",
            nombre: "Antigravity",
            archivo: casa().join(".gemini").join("config").join("mcp_config.json"),
            claves: &["mcpServers"],
            entrada: json!({"command": exe, "args": ["mcp"], "env": {}}),
        },
    ]
}

fn instalado(a: &Agente) -> bool {
    let carpeta = a.archivo.parent().unwrap_or(Path::new(""));
    match a.id {
        "claude" => a.archivo.exists() || casa().join(".claude").is_dir(),
        "antigravity" => carpeta.parent().is_some_and(Path::is_dir),
        _ => carpeta.is_dir(),
    }
}

fn leer(ruta: &Path) -> std::io::Result<String> {
    match std::fs::read_to_string(ruta) {
        Ok(t) => Ok(t.strip_prefix('\u{feff}').map(String::from).unwrap_or(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

fn interpretar(id: &str, texto: &str) -> Result<Value, Fallo> {
    if texto.trim().is_empty() {
        return Ok(json!({}));
    }
    if id == "codex" {
        let mal = |_| Fallo("El archivo no se entiende (TOML mal escrito): no se toca.".into());
        return texto.parse::<toml::Table>().map(|t| de_toml(toml::Value::Table(t))).map_err(mal);
    }
    let d: Value = serde_json::from_str(texto).map_err(|_| Fallo("El archivo tiene comentarios o no es JSON válido: no se toca. Añade la entrada a mano.".into()))?;
    if d.is_object() { Ok(d) } else { Err(Fallo(NO_SE_TOCA.into())) }
}

/// Solo para comparar: los numeros con decimales y las fechas, como texto.
fn de_toml(v: toml::Value) -> Value {
    match v {
        toml::Value::String(s) => s.into(),
        toml::Value::Integer(n) => n.into(),
        toml::Value::Boolean(b) => b.into(),
        toml::Value::Array(l) => l.into_iter().map(de_toml).collect(),
        toml::Value::Table(t) => Value::Object(t.into_iter().map(|(k, v)| (k, de_toml(v))).collect()),
        toml::Value::Float(f) => json!({"decimal": f.to_string()}),
        toml::Value::Datetime(f) => json!({"fecha": f.to_string()}),
    }
}

/// OpenCode 2 usa mcp.servers y el 1 usa mcp: se sigue lo que ya haya; si no hay nada, la forma que leen los dos.
fn donde(a: &Agente, d: &Value) -> &'static [&'static str] {
    let servidores = d.get("mcp").and_then(|m| m.get("servers")).and_then(Value::as_object);
    if a.id == "opencode" && servidores.is_some_and(|s| !s.contains_key("type")) { &["mcp", "servers"] } else { a.claves }
}

/// Una lista o un texto de TOML escritos como en JSON, que TOML tambien entiende.
fn toml_de(entrada: &Value) -> String {
    format!("[mcp_servers.brota]\ncommand = {}\nargs = {}\n", entrada["command"], crate::jsonpy::a_texto(&entrada["args"]))
}

fn bonito(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn fragmento(id: &str, claves: &[&str], entrada: &Value) -> String {
    if id == "codex" {
        return toml_de(entrada);
    }
    bonito(&claves.iter().rev().fold(json!({"brota": entrada}), |d, k| json!({*k: d})))
}

fn actual<'a>(d: &'a Value, claves: &[&str]) -> Option<&'a Value> {
    claves.iter().chain(&["brota"]).try_fold(d, |d, k| d.get(k)).filter(|v| !v.is_null())
}

/// El sitio donde va «brota», creandolo si falta. `None`: ahi hay otra cosa.
fn nodo<'a>(d: &'a mut Value, claves: &[&str]) -> Option<&'a mut Map<String, Value>> {
    claves.iter().try_fold(d.as_object_mut()?, |n, k| n.entry(*k).or_insert_with(|| json!({})).as_object_mut())
}

/// El mismo TOML con la entrada «brota» al final: los comentarios y lo demas no se tocan.
fn nuevo_toml(texto: &str, entrada: &Value) -> String {
    let fin = if texto.contains("\r\n") { "\r\n" } else { "\n" };
    let mut nuestra = false;
    let mut quedan = Vec::new();
    for linea in texto.lines() {
        if linea.trim_start().starts_with('[') {
            let limpia = linea.split('#').next().unwrap_or("").trim().replace([' ', '"', '\''], "");
            nuestra = limpia == "[mcp_servers.brota]" || limpia.starts_with("[mcp_servers.brota.");
        }
        if !nuestra {
            quedan.push(linea);
        }
    }
    let antes = quedan.join(fin);
    let antes = antes.trim_end();
    let hueco = if antes.is_empty() { String::new() } else { format!("{fin}{fin}") };
    format!("{antes}{hueco}{}", toml_de(entrada).replace('\n', fin))
}

fn nuevo(id: &str, texto: &str, d: &Value, claves: &[&str], entrada: &Value) -> Result<String, Fallo> {
    let nuevo = if id == "codex" {
        nuevo_toml(texto, entrada)
    } else {
        let mut copia = d.clone();
        nodo(&mut copia, claves).ok_or_else(|| Fallo(NO_SE_TOCA.into()))?.insert("brota".into(), entrada.clone());
        bonito(&copia) + "\n"
    };
    // antes de escribir: tiene que leerse, tener «brota» y todo lo demas igual
    let sin_brota = |d: &Value| {
        let mut d = d.clone();
        nodo(&mut d, claves)?.shift_remove("brota");
        Some(d)
    };
    let bien = interpretar(id, &nuevo).is_ok_and(|leido| actual(&leido, claves) == Some(entrada) && sin_brota(&leido).is_some() && sin_brota(&leido) == sin_brota(d));
    if bien { Ok(nuevo) } else { Err(Fallo("No puedo añadir la entrada sin cambiar otras cosas: añádela a mano.".into())) }
}

fn con_detras(ruta: &Path, detras: &str) -> PathBuf {
    let mut r = ruta.as_os_str().to_owned();
    r.push(detras);
    r.into()
}

/// Copia previa y cambio de una vez: nunca queda un archivo a medias. Devuelve la copia, si habia algo que copiar.
fn guardar(ruta: &Path, texto: &str) -> std::io::Result<Option<PathBuf>> {
    // si es un enlace, se cambia el archivo al que apunta, aunque todavia no exista
    let mut real = ruta.to_path_buf();
    for _ in 0..40 {
        let Ok(a) = std::fs::read_link(&real) else { break };
        real = real.parent().unwrap_or(Path::new("")).join(a);
    }
    if let Some(d) = real.parent() {
        std::fs::create_dir_all(d)?;
    }
    let antes = std::fs::metadata(&real).ok();
    let copia = match &antes {
        None => None,
        Some(m) => {
            let base = con_detras(&real, &format!(".antes-brota-{}", chrono::Local::now().format("%Y%m%d-%H%M%S")));
            let copia = std::iter::once(base.clone()).chain((2..).map(|n| con_detras(&base, &format!("-{n}")))).find(|c| !c.exists()).unwrap_or(base);
            std::fs::copy(&real, &copia)?; // con sus permisos
            if let Ok(t) = m.modified() {
                let _ = std::fs::File::options().write(true).open(&copia).and_then(|f| f.set_modified(t));
            }
            Some(copia)
        }
    };
    let tmp = con_detras(&real, ".brota.tmp");
    let _ = std::fs::remove_file(&tmp); // de un intento anterior: que no mande en los permisos
    let mut o = std::fs::File::options();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600); // ahi puede haber claves
    let escrito = o.open(&tmp).and_then(|mut f| {
        f.write_all(texto.as_bytes())?;
        f.sync_all()
    });
    let puesto = escrito.and_then(|()| match &antes {
        Some(m) => std::fs::set_permissions(&tmp, m.permissions()),
        None => Ok(()),
    });
    if let Err(e) = puesto.and_then(|()| std::fs::rename(&tmp, &real)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(copia)
}

fn uno(a: &Agente, escribir: bool) -> Value {
    let hay = instalado(a);
    let mut r = json!({"agente": a.id, "nombre": a.nombre, "archivo": a.archivo.to_string_lossy(), "instalado": hay});
    let no_se_puede = |_| Fallo("No se puede leer o escribir el archivo.".into());
    let hecho = (|| {
        let texto = leer(&a.archivo).map_err(no_se_puede)?;
        let d = interpretar(a.id, &texto)?;
        let claves = donde(a, &d);
        let mut entrada = a.entrada.clone();
        if claves.len() == 2 {
            entrada.as_object_mut().map(|e| e.shift_remove("enabled"));
        }
        r["fragmento"] = fragmento(a.id, claves, &entrada).into();
        let ya = actual(&d, claves);
        r["estado"] = if ya == Some(&entrada) { "conectado" } else if ya.is_some() { "distinto" } else { "sin conectar" }.into();
        if escribir && r["estado"] != "conectado" {
            let copia = guardar(&a.archivo, &nuevo(a.id, &texto, &d, claves, &entrada)?).map_err(no_se_puede)?;
            r["copia"] = copia.map(|c| c.to_string_lossy().into_owned()).unwrap_or_default().into();
            r["estado"] = "conectado".into();
            r["cambiado"] = true.into();
        }
        Ok(())
    })();
    if let Err(Fallo(t)) = hecho {
        if r.get("fragmento").is_none() {
            r["fragmento"] = fragmento(a.id, a.claves, &a.entrada).into();
        }
        r["estado"] = "sin conectar".into();
        r["error"] = t.into();
    }
    r
}

pub fn revisar(cuales: &[String], escribir: bool) -> Result<Value, Fallo> {
    let todos = agentes();
    if cuales.iter().any(|c| todos.iter().all(|a| a.id != c)) {
        return Err(Fallo(format!("Los agentes son: {}", todos.map(|a| a.id).join(", "))));
    }
    let elegidos = todos.iter().filter(|a| cuales.is_empty() || cuales.iter().any(|c| c == a.id));
    // sin nombrarlo, no se crea el archivo de un agente que no esta
    let lista: Vec<Value> = elegidos.map(|a| uno(a, escribir && (!cuales.is_empty() || instalado(a)))).collect();
    Ok(json!({"agentes": lista, "escrito": escribir}))
}

pub fn pintar(r: &Value) -> String {
    let mut out: Vec<String> = Vec::new();
    for a in r["agentes"].as_array().into_iter().flatten() {
        let t = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("");
        out.push(format!("{}: {}{}", t("nombre"), t("estado"), if a["instalado"] == true { "" } else { " (no lo veo en este equipo)" }));
        out.push(format!("  Archivo: {}", t("archivo")));
        if !t("error").is_empty() {
            out.push(format!("  {}", t("error")));
        }
        if !t("copia").is_empty() {
            out.push(format!("  Copia de antes: {}", t("copia")));
        }
        if a.get("cambiado").is_none() && t("estado") != "conectado" {
            out.extend(t("fragmento").trim_end().lines().map(|x| format!("  {x}")));
        }
        out.push(String::new());
    }
    if r["escrito"] != true {
        out.push("No se ha cambiado nada. Para guardarlo: brota agentes --escribir (mejor con esos programas cerrados).".into());
    }
    out.join("\n").trim_end().to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_toml_conserva_comentarios_y_cambia_solo_brota() {
        let e = json!({"command": "C:\\Brota\\brota.exe", "args": ["mcp"]});
        let antes = "a = 1 # nota\r\n\r\n[mcp_servers.\"brota\"]\r\ncommand = \"viejo\"\r\n[mcp_servers.brota.env]\r\nX = \"1\"\r\n[mcp_servers.otro] # x\r\nf = 2026-01-01\r\n";
        let d = interpretar("codex", antes).unwrap();
        let t = nuevo("codex", antes, &d, &["mcp_servers"], &e).unwrap();
        assert_eq!(t, "a = 1 # nota\r\n\r\n[mcp_servers.otro] # x\r\nf = 2026-01-01\r\n\r\n[mcp_servers.brota]\r\ncommand = \"C:\\\\Brota\\\\brota.exe\"\r\nargs = [\"mcp\"]\r\n");
    }

    #[test]
    fn si_no_se_puede_sin_tocar_lo_demas_no_se_toca() {
        let e = json!({"command": "b", "args": ["mcp"]});
        // una tabla en una linea: anadir otra detras no seria TOML valido
        let t = "mcp_servers = { otro = { command = \"x\" } }\n";
        assert!(nuevo("codex", t, &interpretar("codex", t).unwrap(), &["mcp_servers"], &e).is_err());
        let d = json!({"mcpServers": []});
        assert!(nuevo("claude", "", &d, &["mcpServers"], &e).is_err());
        assert!(interpretar("claude", "[1]").is_err() && interpretar("claude", "{} // x").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn guardar_sigue_el_enlace_y_respeta_los_permisos() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let t = tempfile::tempdir().unwrap();
        let (real, enlace) = (t.path().join("real.json"), t.path().join("enlace.json"));
        symlink("real.json", &enlace).unwrap();
        assert_eq!(guardar(&enlace, "uno").unwrap(), None);
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
        let (a, b) = (guardar(&enlace, "dos").unwrap().unwrap(), guardar(&enlace, "tres").unwrap().unwrap());
        assert!(enlace.is_symlink() && a != b);
        assert_eq!([&a, &b, &real].map(|r| std::fs::read_to_string(r).unwrap()), ["uno", "dos", "tres"]);
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 4);
    }
}
