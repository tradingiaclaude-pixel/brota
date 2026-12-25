# Brota: guía para agentes

Brota es una app de vídeo con un servidor en Python (`server.py`) y una interfaz de una sola página (`index.html`), sin dependencias nuevas. Aquí va lo mínimo para compilar, probar y trabajar.

## Antes de tocar nada
- Principios de producto, diseño y modelo de amenazas: `PRINCIPIOS.md`.
- Para comprobar un cambio usando Brota de verdad e intentando romperlo: `.claude/skills/verify/SKILL.md`.

## Cómo probar (todo contra 127.0.0.1, nunca contra los datos de Noé)
- Servidor de desarrollo con datos temporales: `BROTA_HOME=<carpeta temporal> python server.py 8091`.
- Pruebas de Python: `python -X utf8 herramientas/prueba_robustez.py`, `herramientas/prueba_cuentas.py`, `herramientas/prueba_comunidades_canales.py`, `herramientas/prueba_actualizar.py`, `herramientas/prueba_conservar_claves.py`, `herramientas/prueba_temas.py` y `herramientas/prueba_importar_subs.py` (todas deben acabar sin fallos).
- Linux: `.github/workflows/prueba-mint.yml` instala y usa Brota en Linux Mint 27 (X11 y Wayland) y abre datos creados en Windows; pasos de traslado en `herramientas/mint/TRASLADO.md`. `brota --cerrar` lo apaga.
- Terminal y MCP: `python herramientas/prueba_terminal.py` (con `--orden <programa>` prueba el compilado); `.github/workflows/prueba-terminal.yml` lo repite en Windows y Linux. Diseño: `diseno/terminal-mcp.md`.
- Rutas: `herramientas/prueba_rutas.py` falla si Brota escribe fuera de la carpeta temporal. En desarrollo o con `BROTA_HOME` la nota de Obsidian nunca va a la ruta real.
- Temas de las suscripciones y feed: `node herramientas/prueba_temas.js` (sin navegador ni internet).
- Un canal que llega tarde no tapa otra vista: `node herramientas/prueba_canal.js` (sin navegador ni internet).
- Algoritmo (aprende, recomienda y abre datos de antes): `node herramientas/prueba_algoritmo.js` (sin dependencias; datos inventados).
- Algoritmo sano: `herramientas/prueba_sano.js` (el modo de uso está en su cabecera).
- Interfaz: probar a mano en el servidor de desarrollo; no instalar Playwright.
- Tras cambiar `index.html`, pasar el linter de diseño que use el equipo: ningún FAIL nuevo respecto a `main` (hoy `main` ya tiene 82 en sloplint; `layout/check.mjs` falla por dentro y no da resultado).
- No saturar YouTube: pocas peticiones y nunca en paralelo masivo.

## Cómo compilar y publicar
- Las compilaciones van a GitHub Actions (`.github/workflows/compilar.yml`): Windows, Linux y Android; sin macOS ni iOS.
- Una etiqueta `v*` compila y publica la release. Solo con el sí de Noé.
- Versión: `app.py`, `server.py`, `version.txt`, `movil/pyproject.toml` y `docs/index.html` (3 sitios).
- yt-dlp va fijado (`YTDLP_FIJA` en `server.py`, `requirements.txt`, `requirements-ytdlp.txt` con su huella y `movil/pyproject.toml`); subirlo es un cambio de Brota con prueba y aviso.

## Normas
- Una rama por tarea (`equipo/<tarea>-<fecha>`) y una PR; la fusión pide pruebas en verde y la revisión cruzada del CPO. Publicar (releases, web) necesita el sí de Noé.
- Commits pequeños; copia de `%APPDATA%\Brota` antes de abrir un `.exe` nuevo sobre el instalado.
- Estilo Apple, mínimo código, español de España; `index.html` y `server.py` en un solo archivo cada uno; solo Windows, Linux y Android.
- Nunca secretos en el repositorio ni en los mensajes.
- Deshacer: `git revert` del commit de fusión; para una release, publicar la siguiente versión.
- EGM: toda función o hito nuevo lleva un documento en `diseno/` (fuera de `docs/`, que se publica como web) (borrador Elephant y revisión Goldfish, método EGM de la skill del equipo) aprobado antes de programar; `egm-drift-report` antes de cada release. Va ANTES de PR, CI y Gate del CPO.
