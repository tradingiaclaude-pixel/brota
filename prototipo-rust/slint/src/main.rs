// F0: pantallas nativas en Slint (Inicio, Ver video, Ajustes con "Buscar actualizaciones").
slint::include_modules!();
use slint::{ModelRc, SharedString, VecModel};

fn main() {
    let ui = Main::new().unwrap();
    let videos: Vec<VideoInfo> = nucleo::VIDEOS
        .iter()
        .map(|v| VideoInfo { titulo: v.titulo.into(), canal: v.canal.into(), meta: v.meta.into() })
        .collect();
    ui.set_videos(ModelRc::new(VecModel::from(videos)));
    ui.set_version(SharedString::from(nucleo::VERSION));
    let debil = ui.as_weak();
    ui.on_buscar_actualizaciones(move || {
        if let Some(u) = debil.upgrade() { u.set_estado("Buscando...".into()); }
        let debil = debil.clone();
        std::thread::spawn(move || {
            let msg = match nucleo::buscar_version() {
                Ok(v) => nucleo::mensaje_version(&v),
                Err(e) => format!("No se pudo comprobar: {e}"),
            };
            let _ = debil.upgrade_in_event_loop(move |u| u.set_estado(msg.into()));
        });
    });
    if std::env::var("F0_SALIR").is_ok() {
        slint::Timer::single_shot(std::time::Duration::from_millis(0), || {
            let _ = std::fs::write("arranque.txt", "ok");
            let _ = slint::quit_event_loop();
        });
    }
    ui.run().unwrap();
}
