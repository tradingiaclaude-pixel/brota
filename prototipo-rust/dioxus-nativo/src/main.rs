// F0: Dioxus con su renderizador nativo (Blitz): sin webview, sin HTML en el navegador.
use dioxus::prelude::*;
use nucleo::{buscar_version, mensaje_version, VERSION, VIDEOS};

const CSS: &str = r#"
* { box-sizing: border-box; }
body { margin: 0; background: #000000; color: #f5f5f7; font-size: 15px; }
.app { display: flex; flex-direction: row; height: 100vh; }
.lateral { width: 240px; padding: 16px; display: flex; flex-direction: column; gap: 8px; }
.logo { font-size: 22px; font-weight: 600; color: #30d158; padding: 8px 12px; }
.nav { padding: 12px 16px; border-radius: 9999px; color: #98989d; }
.nav.on { color: #30d158; background: #1c1c1e; }
.main { flex: 1; padding: 32px; }
h1 { font-size: 34px; font-weight: 600; margin: 0 0 24px 0; }
.rejilla { display: flex; flex-direction: row; flex-wrap: wrap; gap: 16px; }
.card { width: 260px; background: #1c1c1e; border-radius: 14px; padding: 12px; }
.mini { height: 130px; background: #2c2c2e; border-radius: 12px; margin-bottom: 12px; }
.t { font-size: 15px; }
.m { font-size: 12px; color: #98989d; margin-top: 4px; }
.pantalla { height: 360px; background: #1c1c1e; border-radius: 14px; display: flex; align-items: center; justify-content: center; color: #98989d; }
.btn { background: #30d158; color: #00230b; font-weight: 600; padding: 14px 24px; border-radius: 9999px; }
.btn2 { background: #1c1c1e; padding: 12px 16px; border-radius: 9999px; }
.fila { display: flex; flex-direction: row; justify-content: space-between; align-items: center; padding: 16px 0; border-bottom: 1px solid #3a3a3c; }
.sw { width: 48px; height: 28px; border-radius: 9999px; background: #48484a; }
.sw.on { background: #30d158; }
"#;

#[derive(Clone, Copy, PartialEq)]
enum Pantalla { Inicio, Ver(usize), Ajustes }

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut pantalla = use_signal(|| Pantalla::Inicio);
    use_effect(move || {
        if std::env::var("F0_SALIR").is_ok() {
            let _ = std::fs::write("arranque.txt", "ok");
            std::process::exit(0);
        }
    });
    let p = pantalla();
    rsx! {
        document::Title { "Brota" }
        style { "{CSS}" }
        div { class: "app",
            div { class: "lateral",
                div { class: "logo", "Brota" }
                div { class: if p == Pantalla::Inicio { "nav on" } else { "nav" }, onclick: move |_| pantalla.set(Pantalla::Inicio), "Inicio" }
                div { class: if p == Pantalla::Ajustes { "nav on" } else { "nav" }, onclick: move |_| pantalla.set(Pantalla::Ajustes), "Ajustes" }
            }
            div { class: "main",
                match p {
                    Pantalla::Inicio => rsx! {
                        h1 { "Inicio" }
                        div { class: "rejilla",
                            for (i, v) in VIDEOS.iter().enumerate() {
                                div { key: "{i}", class: "card", onclick: move |_| pantalla.set(Pantalla::Ver(i)),
                                    div { class: "mini" }
                                    div { class: "t", "{v.titulo}" }
                                    div { class: "m", "{v.canal} · {v.meta}" }
                                }
                            }
                        }
                    },
                    Pantalla::Ver(i) => rsx! {
                        div { class: "btn2", onclick: move |_| pantalla.set(Pantalla::Inicio), "Volver" }
                        h1 { "{VIDEOS[i].titulo}" }
                        div { class: "pantalla", "Aqui ira el video (decodificador pendiente)" }
                        div { class: "m", "{VIDEOS[i].canal} · {VIDEOS[i].meta}" }
                    },
                    Pantalla::Ajustes => rsx! { Ajustes {} },
                }
            }
        }
    }
}

#[component]
fn Ajustes() -> Element {
    let mut estado = use_signal(|| String::new());
    let mut buscando = use_signal(|| false);
    rsx! {
        h1 { "Ajustes" }
        div { class: "fila", div { "Ocultar Shorts" } div { class: "sw on" } }
        div { class: "fila", div { "Vista previa al pasar el raton" } div { class: "sw" } }
        div { class: "fila",
            div { div { "Brota {VERSION}" } div { class: "m", "{estado}" } }
            div { class: "btn",
                onclick: move |_| {
                    if buscando() { return; }
                    buscando.set(true);
                    estado.set("Buscando...".to_string());
                    let (tx, rx) = futures_channel::oneshot::channel();
                    std::thread::spawn(move || { let _ = tx.send(buscar_version()); });
                    spawn(async move {
                        let r = rx.await.unwrap_or_else(|_| Err("cancelado".into()));
                        estado.set(match r { Ok(v) => mensaje_version(&v), Err(e) => format!("No se pudo comprobar: {e}") });
                        buscando.set(false);
                    });
                },
                "Buscar actualizaciones"
            }
        }
    }
}
