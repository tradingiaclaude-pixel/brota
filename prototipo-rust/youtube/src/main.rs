// F0: ¿rusty_ytdl cubre lo que Brota necesita? 20 busquedas y 5 videos reales.
use rusty_ytdl::search::{SearchOptions, SearchType, YouTube};
use rusty_ytdl::Video;
use serde_json::json;
use std::time::Instant;

const BUSQUEDAS: [&str; 20] = [
    "musica relajante", "tutorial rust", "receta de tortilla", "noticias hoy", "gatos graciosos",
    "documental naturaleza", "guitarra clasica", "como arreglar un grifo", "trailer pelicula",
    "yoga para principiantes", "partido resumen", "lofi hip hop", "charla TED", "videojuegos gameplay",
    "piano cover", "viajes japon", "ciencia explicada", "cocina vegana", "entrevista", "podcast espanol",
];
// Videos publicos muy conocidos (elegidos solo para la prueba).
const VIDEOS: [&str; 5] = [
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    "https://www.youtube.com/watch?v=jNQXAC9IVRw",
    "https://www.youtube.com/watch?v=9bZkp7q19f0",
    "https://www.youtube.com/watch?v=kJQP7kiw5Fk",
    "https://www.youtube.com/watch?v=YE7VzlLtp-4",
];

#[tokio::main]
async fn main() {
    let mut busq = vec![];
    let mut vids = vec![];
    let yt = YouTube::new().expect("YouTube::new");
    let opts = SearchOptions { limit: 10, search_type: SearchType::Video, safe_search: false };
    for q in BUSQUEDAS {
        let t = Instant::now();
        let r = yt.search(q, Some(&opts)).await;
        let ms = t.elapsed().as_millis() as u64;
        let (ok, n, err) = match &r {
            Ok(v) => (!v.is_empty(), v.len(), String::new()),
            Err(e) => (false, 0, format!("{e}")),
        };
        println!("BUSQUEDA {q:?} ok={ok} resultados={n} {ms} ms {err}");
        busq.push(json!({"q": q, "ok": ok, "resultados": n, "ms": ms, "error": err}));
    }
    for url in VIDEOS {
        let t = Instant::now();
        let res: Result<(String, usize, usize), String> = async {
            let v = Video::new(url).map_err(|e| format!("new: {e}"))?;
            let info = v.get_info().await.map_err(|e| format!("info: {e}"))?;
            let titulo = info.video_details.title.clone();
            let n = info.formats.len();
            let stream = v.stream().await.map_err(|e| format!("stream: {e}"))?;
            let chunk = stream.chunk().await.map_err(|e| format!("chunk: {e}"))?;
            Ok((titulo, n, chunk.map(|c| c.len()).unwrap_or(0)))
        }
        .await;
        let ms = t.elapsed().as_millis() as u64;
        match res {
            Ok((titulo, n, bytes)) => {
                let ok = bytes > 0;
                println!("VIDEO {url} ok={ok} formatos={n} primer_trozo={bytes} B {ms} ms {titulo:?}");
                vids.push(json!({"url": url, "ok": ok, "formatos": n, "bytes_primer_trozo": bytes, "ms": ms, "titulo": titulo}));
            }
            Err(e) => {
                println!("VIDEO {url} ok=false {ms} ms {e}");
                vids.push(json!({"url": url, "ok": false, "ms": ms, "error": e}));
            }
        }
    }
    let b_ok = busq.iter().filter(|x| x["ok"] == true).count();
    let v_ok = vids.iter().filter(|x| x["ok"] == true).count();
    println!("RESUMEN busquedas {b_ok}/20, videos {v_ok}/5");
    let sal = json!({"busquedas": busq, "videos": vids, "busquedas_ok": b_ok, "videos_ok": v_ok});
    let _ = std::fs::write("resultados.json", serde_json::to_string_pretty(&sal).unwrap());
}
