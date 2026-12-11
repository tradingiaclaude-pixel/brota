// F0: ventana nativa Slint con la lista de videos. Slint no trae reproductor de video propio.
slint::include_modules!();
use slint::{ModelRc, SharedString, VecModel};

fn main() {
    let ui = Main::new().unwrap();
    let nombres: Vec<SharedString> = (1..=3).map(|i| SharedString::from(format!("Video de prueba {i}"))).collect();
    ui.set_videos(ModelRc::new(VecModel::from(nombres.clone())));
    let ui2 = ui.as_weak();
    ui.on_elegir(move |i| {
        if let Some(u) = ui2.upgrade() {
            u.set_actual(nombres[i as usize].clone());
        }
    });
    if std::env::var("F0_SALIR").is_ok() {
        slint::Timer::single_shot(std::time::Duration::from_millis(0), || {
            let _ = std::fs::write("arranque.txt", "ok");
            let _ = slint::quit_event_loop();
        });
    }
    ui.run().unwrap();
}
