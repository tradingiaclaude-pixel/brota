// F0: ventana Dioxus (webview) con lista de videos y reproduccion.
use dioxus::prelude::*;

const VIDEOS: [(&str, &str); 3] = [
    ("Video de prueba 1", "https://www.w3schools.com/html/mov_bbb.mp4"),
    ("Video de prueba 2", "https://www.w3schools.com/html/movie.mp4"),
    ("Video de prueba 3", "https://www.w3schools.com/html/mov_bbb.mp4"),
];

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut sel = use_signal(|| 0usize);
    use_effect(move || {
        if std::env::var("F0_SALIR").is_ok() {
            let _ = std::fs::write("arranque.txt", "ok");
            std::process::exit(0);
        }
    });
    rsx! {
        document::Title { "Brota" }
        div { style: "font-family:sans-serif;display:flex;gap:16px;padding:12px",
            ul { style: "list-style:none;padding:0;margin:0;min-width:200px",
                for (i, (nombre, _)) in VIDEOS.iter().enumerate() {
                    li { key: "{i}", style: "padding:8px;cursor:pointer;border-bottom:1px solid #ddd",
                        onclick: move |_| sel.set(i), "{nombre}" }
                }
            }
            video { src: "{VIDEOS[sel()].1}", controls: true, autoplay: false, width: "480" }
        }
    }
}
