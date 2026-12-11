# F0 - prototipo Rust de Brota (T23)

Solo pruebas. No se publica nada y no toca datos reales. Se compila en GitHub Actions
(`.github/workflows/prototipo-rust.yml`, solo a mano).

- `youtube/`: prueba `rusty_ytdl` con 20 busquedas y 5 videos reales.
- `dioxus/`: ventana con lista de videos y reproduccion (webview, sirve para el paso F1 con el HTML).
- `slint/`: ventana nativa con la misma lista.

Cada app, con la variable `F0_SALIR=1`, escribe `arranque.txt` y se cierra al pintar la primera ventana,
para medir el arranque.

Deshacer: borrar la rama o la carpeta.
