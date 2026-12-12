//! Brota 4.0 (beta): app nativa en Rust con Slint. Lee y escribe los mismos datos que la 3.8 (crate `nucleo`).
//! Los videos salen de yt-dlp, que va aparte junto a Brota. Sin Python ni HTML dentro.
slint::include_modules!();

use serde_json::{json, Map, Value};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const VERSION: &str = "4.0.0-beta.1";
const TEMAS: [&str; 12] = [
    "Música", "Tecnología", "Cocina", "Ciencia", "Deportes", "Viajes", "Noticias", "Videojuegos", "Cine", "Naturaleza", "Humor",
    "Aprender",
];

type Cache = Arc<Mutex<HashMap<String, Value>>>;

// ---------- datos (mismos archivos que la 3.8) ----------

fn datos() -> Result<nucleo::datos::Datos, String> {
    nucleo::datos::Datos::estandar().map_err(|e| format!("No puedo abrir la carpeta de datos: {e}"))
}

fn leer() -> Result<Map<String, Value>, String> {
    let d = datos()?;
    nucleo::estado::cargar(&d, None, false)
        .map_err(|e| format!("No he podido leer datos.json ({e}). Si estaba roto, he dejado una copia con la extensión .roto."))
}

/// Lee lo ultimo guardado, aplica el cambio y guarda con el control de `rev` y la copia del dia (como la 3.8).
fn cambiar(f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let d = datos()?;
    let mut s = leer()?;
    f(&mut s);
    match nucleo::estado::guardar_estado(&d, "datos.json", &mut s) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err("Otra ventana de Brota guardó a la vez. Inténtalo otra vez.".into()),
        Err(e) => Err(format!("No he podido guardar: {e}")),
    }
}

fn lista(s: &Map<String, Value>, k: &str) -> Vec<Value> {
    s.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default()
}

fn id_de(v: &Value) -> &str {
    v.get("id").and_then(|x| x.as_str()).unwrap_or("")
}

fn tiene(s: &Map<String, Value>, k: &str, id: &str) -> bool {
    lista(s, k).iter().any(|v| id_de(v) == id)
}

fn slim(v: &Value) -> Value {
    let mut m = Map::new();
    for k in ["id", "title", "channel", "channel_id", "duration", "cat", "thumb"] {
        if let Some(x) = v.get(k) {
            if !x.is_null() {
                m.insert(k.into(), x.clone());
            }
        }
    }
    Value::Object(m)
}

fn alternar(k: &str, v: &Value) -> Result<bool, String> {
    let id = id_de(v).to_string();
    let mut ahora = false;
    cambiar(|s| {
        let mut l = lista(s, k);
        if l.iter().any(|x| id_de(x) == id) {
            l.retain(|x| id_de(x) != id);
        } else {
            l.push(slim(v));
            ahora = true;
        }
        s.insert(k.into(), Value::Array(l));
    })?;
    Ok(ahora)
}

fn al_historial(v: &Value) -> Result<(), String> {
    let id = id_de(v).to_string();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    cambiar(|s| {
        let mut l = lista(s, "history");
        l.retain(|x| id_de(x) != id);
        let mut e = slim(v);
        if let Value::Object(m) = &mut e {
            m.insert("t".into(), json!(t));
        }
        l.push(e);
        s.insert("history".into(), Value::Array(l));
    })
}

fn guardar_temas(texto: &str) -> Result<(), String> {
    cambiar(|s| {
        s.insert("interests".into(), Value::String(texto.to_string()));
    })
}

fn vaciar_historial() -> Result<(), String> {
    cambiar(|s| {
        s.insert("history".into(), Value::Array(vec![]));
    })
}

/// Prueba de CI sin ventana (BROTA_AUTOPRUEBA=1): hace las mismas escrituras que la app, sobre BROTA_HOME.
fn autoprueba() -> Result<(), String> {
    let x = json!({"id": "AAAAAAAAAAA", "title": "Vídeo X ñ 日本", "channel": "Canal X", "channel_id": "UCxxxxxxxxxxxxxxxxxxxxxx", "duration": 125});
    let y = json!({"id": "BBBBBBBBBBB", "title": "Vídeo Y", "channel": "Canal Y", "duration": 3700});
    guardar_temas("Música, Cocina, Ciencia")?; // Empezar
    alternar("liked", &x)?; // Me gusta
    alternar("later", &x)?; // Ver más tarde
    al_historial(&x)?; // Ver en el navegador
    vaciar_historial()?; // Borrar historial
    al_historial(&y)?; // otra vez algo en el historial
    Ok(())
}

fn temas_de(s: &Map<String, Value>) -> Vec<String> {
    s.get("interests")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

// ---------- yt-dlp (aparte, junto a Brota) ----------

fn ytdlp_ruta() -> std::path::PathBuf {
    let n = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    if let Ok(e) = std::env::current_exe() {
        if let Some(d) = e.parent() {
            let p = d.join(n);
            if p.exists() {
                return p;
            }
        }
    }
    n.into()
}

#[cfg(not(target_os = "android"))]
fn abrir_url(u: &str) -> Result<(), String> {
    open::that(u).map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
fn abrir_url(_u: &str) -> Result<(), String> {
    Err("en el móvil aún no (Próximamente)".into())
}

fn buscar_yt(consulta: &str, reciente: bool) -> Result<Vec<Value>, String> {
    let pre = if reciente { "ytsearchdate12:" } else { "ytsearch12:" };
    if cfg!(target_os = "android") {
        return Err("Buscar vídeos en el móvil: Próximamente.".into());
    }
    let mut c = std::process::Command::new(ytdlp_ruta());
    c.args(["--flat-playlist", "-J", "--no-warnings", "--ignore-errors", "--socket-timeout", "15"]).arg(format!("{pre}{consulta}"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana negra
    }
    let o = c.output().map_err(|e| format!("No encuentro yt-dlp junto a Brota ({e})."))?;
    if o.stdout.is_empty() {
        return Err("YouTube no ha respondido. Prueba otra vez en un momento.".into());
    }
    let j: Value = serde_json::from_slice(&o.stdout).map_err(|_| "No he entendido la respuesta de yt-dlp.".to_string())?;
    let mut fuera = vec![];
    for e in j["entries"].as_array().cloned().unwrap_or_default() {
        let id = e["id"].as_str().unwrap_or("");
        if id.len() != 11 {
            continue;
        }
        let canal = e["channel"].as_str().or(e["uploader"].as_str()).unwrap_or("");
        fuera.push(json!({
            "id": id, "title": e["title"].clone(), "channel": canal,
            "channel_id": e["channel_id"].clone(), "duration": e["duration"].clone()
        }));
    }
    Ok(fuera)
}

// ---------- paso de datos a la pantalla ----------

fn dur(v: &Value) -> String {
    let s = match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0) as i64,
        Value::String(t) => t.parse::<f64>().map(|x| x as i64).unwrap_or(0),
        _ => 0,
    };
    if s <= 0 {
        return String::new();
    }
    let (h, m, x) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{x:02}")
    } else {
        format!("{m}:{x:02}")
    }
}

fn item(v: &Value) -> Item {
    let t = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let d = v.get("duration").map(dur).unwrap_or_default();
    let sub = [t("channel"), d].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    Item { id: t("id").into(), titulo: t("title").into(), sub: sub.into() }
}

fn poner(cache: &Cache, vals: &[Value]) -> ModelRc<Item> {
    let mut c = cache.lock().unwrap();
    let its: Vec<Item> = vals
        .iter()
        .filter(|v| !id_de(v).is_empty())
        .map(|v| {
            c.insert(id_de(v).to_string(), v.clone());
            item(v)
        })
        .collect();
    ModelRc::new(VecModel::from(its))
}

fn modelo_temas(nombres: &[String], activos: &[String]) -> ModelRc<Tema> {
    ModelRc::new(VecModel::from(
        nombres.iter().map(|n| Tema { nombre: n.as_str().into(), activo: activos.contains(n) }).collect::<Vec<_>>(),
    ))
}

fn buscar_en_hilo(ui: &Main, cache: Cache, consulta: String, reciente: bool, en_inicio: bool) {
    ui.set_cargando(true);
    ui.set_aviso(SharedString::new());
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let r = buscar_yt(&consulta, reciente);
        let _ = w.upgrade_in_event_loop(move |u| {
            u.set_cargando(false);
            match r {
                Ok(v) => {
                    let m = poner(&cache, &v);
                    if en_inicio {
                        u.set_inicio(m);
                    } else {
                        u.set_resultados(m);
                    }
                    if v.is_empty() {
                        u.set_aviso("No hay resultados. Prueba otra palabra.".into());
                    }
                }
                Err(e) => u.set_aviso(e.into()),
            }
        });
    });
}

fn cuentas(ui: &Main) {
    if let Ok(s) = leer() {
        ui.set_n_later(lista(&s, "later").len() as i32);
        ui.set_n_liked(lista(&s, "liked").len() as i32);
        ui.set_n_hist(lista(&s, "history").len() as i32);
    }
}

pub fn arrancar() {
    if std::env::var_os("BROTA_AUTOPRUEBA").is_some() {
        match autoprueba() {
            Ok(()) => println!("autoprueba: ok"),
            Err(e) => {
                eprintln!("autoprueba: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let ui = Main::new().unwrap();
    let cache: Cache = Arc::new(Mutex::new(HashMap::new()));
    ui.set_version(VERSION.into());
    ui.set_carpeta(nucleo::datos::carpeta_datos().display().to_string().into());

    let nombres: Vec<String> = TEMAS.iter().map(|t| t.to_string()).collect();
    ui.set_temas(modelo_temas(&nombres, &[]));

    match leer() {
        Err(e) => ui.set_error(e.into()), // datos que no se pueden leer: se avisa y no se arranca "vacio"
        Ok(s) => {
            let mis = temas_de(&s);
            if mis.is_empty() {
                ui.set_pantalla(0);
            } else {
                ui.set_mis_temas(modelo_temas(&mis.iter().take(4).cloned().collect::<Vec<_>>(), &mis[..1]));
                ui.set_pantalla(1);
                if std::env::var_os("BROTA_SALIR").is_none() {
                    buscar_en_hilo(&ui, cache.clone(), mis[0].clone(), false, true);
                }
            }
        }
    }

    ui.on_tema_alternar({
        let w = ui.as_weak();
        move |i| {
            let u = w.upgrade().unwrap();
            let m = u.get_temas();
            if let Some(mut t) = m.row_data(i as usize) {
                t.activo = !t.activo;
                m.set_row_data(i as usize, t);
            }
            u.set_n_elegidos((0..m.row_count()).filter(|&k| m.row_data(k).map(|t| t.activo).unwrap_or(false)).count() as i32);
        }
    });

    ui.on_empezar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let m = u.get_temas();
            let elegidos: Vec<String> =
                (0..m.row_count()).filter_map(|k| m.row_data(k)).filter(|t| t.activo).map(|t| t.nombre.to_string()).collect();
            let texto = elegidos.join(", ");
            if let Err(e) = guardar_temas(&texto) {
                u.set_aviso(e.into());
                return;
            }
            u.set_mis_temas(modelo_temas(&elegidos, &elegidos[..1]));
            u.set_pantalla(1);
            buscar_en_hilo(&u, cache.clone(), elegidos[0].clone(), false, true);
        }
    });

    ui.on_feed({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |tema| {
            let u = w.upgrade().unwrap();
            let m = u.get_mis_temas();
            for k in 0..m.row_count() {
                if let Some(mut t) = m.row_data(k) {
                    t.activo = t.nombre == tema;
                    m.set_row_data(k, t);
                }
            }
            buscar_en_hilo(&u, cache.clone(), tema.to_string(), false, true);
        }
    });

    ui.on_buscar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |q, reciente| {
            let q = q.trim().to_string();
            if q.is_empty() {
                return;
            }
            let u = w.upgrade().unwrap();
            buscar_en_hilo(&u, cache.clone(), q, reciente, false);
        }
    });

    ui.on_abrir({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |id| {
            let u = w.upgrade().unwrap();
            let v = cache.lock().unwrap().get(id.as_str()).cloned();
            if let Some(v) = v {
                let s = leer().ok();
                u.set_me_gusta(s.as_ref().map(|s| tiene(s, "liked", id_de(&v))).unwrap_or(false));
                u.set_mas_tarde(s.as_ref().map(|s| tiene(s, "later", id_de(&v))).unwrap_or(false));
                u.set_actual(item(&v));
                u.set_aviso(SharedString::new());
                u.set_previa(u.get_pantalla());
                u.set_pantalla(3);
            }
        }
    });

    ui.on_reproducir({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                let _ = al_historial(&v);
            }
            match abrir_url(&format!("https://www.youtube.com/watch?v={id}")) {
                Ok(_) => u.set_aviso("Abierto en tu navegador.".into()),
                Err(e) => u.set_aviso(format!("No he podido abrir el navegador: {e}").into()),
            }
        }
    });

    ui.on_me_gusta_alternar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                match alternar("liked", &v) {
                    Ok(ahora) => u.set_me_gusta(ahora),
                    Err(e) => u.set_aviso(e.into()),
                }
            }
        }
    });

    ui.on_mas_tarde_alternar({
        let w = ui.as_weak();
        let cache = cache.clone();
        move || {
            let u = w.upgrade().unwrap();
            let id = u.get_actual().id.to_string();
            let v = cache.lock().unwrap().get(&id).cloned();
            if let Some(v) = v {
                match alternar("later", &v) {
                    Ok(ahora) => u.set_mas_tarde(ahora),
                    Err(e) => u.set_aviso(e.into()),
                }
            }
        }
    });

    ui.on_entrar_biblioteca({
        let w = ui.as_weak();
        move || cuentas(&w.upgrade().unwrap())
    });

    ui.on_abrir_lista({
        let w = ui.as_weak();
        let cache = cache.clone();
        move |k| {
            let u = w.upgrade().unwrap();
            let clave = ["later", "liked", "history"].get(k as usize).copied().unwrap_or("later");
            match leer() {
                Ok(s) => {
                    let mut l = lista(&s, clave);
                    l.reverse();
                    u.set_biblio(poner(&cache, &l));
                }
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_descargar_datos({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            let r = datos().and_then(|d| {
                // nunca pisa una copia anterior del mismo dia: si ya existe, le pone un numero
                let mut destino = d.ruta(&format!("Brota-mis-datos-{}.json", nucleo::datos::hoy()));
                let mut n = 2;
                while destino.exists() {
                    destino = d.ruta(&format!("Brota-mis-datos-{}-{n}.json", nucleo::datos::hoy()));
                    n += 1;
                }
                std::fs::copy(d.ruta("datos.json"), &destino).map(|_| destino).map_err(|e| format!("No he podido copiar tus datos: {e}"))
            });
            match r {
                Ok(p) => u.set_aviso(format!("Copia guardada en: {}", p.display()).into()),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    ui.on_borrar_historial({
        let w = ui.as_weak();
        move || {
            let u = w.upgrade().unwrap();
            // guardar_estado deja antes la copia del dia de datos.json (se puede recuperar de la carpeta «copias»)
            match vaciar_historial() {
                Ok(()) => u.set_aviso("Historial borrado. Hay una copia de hoy en la carpeta «copias».".into()),
                Err(e) => u.set_aviso(e.into()),
            }
        }
    });

    // Prueba de arranque (CI): abre la ventana, pinta una vez y sale. No escribe datos.
    if let Some(ruta) = std::env::var_os("BROTA_SALIR") {
        slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
            let _ = std::fs::write(ruta, "ok");
            let _ = slint::quit_event_loop();
        });
    }
    // Prueba en el emulador (CI): si existe `prueba-arranque` en la carpeta de datos, deja ahi lo que ha leido.
    let carpeta = nucleo::datos::carpeta_datos();
    if carpeta.join("prueba-arranque").exists() {
        let r = match leer() {
            Ok(s) => format!("ok historial={} liked={} temas={}", lista(&s, "history").len(), lista(&s, "liked").len(), temas_de(&s).len()),
            Err(e) => format!("error {e}"),
        };
        slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
            let _ = std::fs::write(carpeta.join("prueba-resultado.txt"), r);
        });
    }
    ui.run().unwrap();
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    // Los datos van en la carpeta privada de la app (con el mismo nucleo y los mismos JSON).
    if let Some(p) = app.internal_data_path() {
        std::env::set_var("BROTA_HOME", p.join("Brota"));
    }
    slint::android::init(app).unwrap();
    arrancar();
}
