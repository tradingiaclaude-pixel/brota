# Brota: guía para agentes

Las normas completas del proyecto están en `CLAUDE.md`; aquí va lo mínimo para compilar y probar.

## Cómo probar (todo contra 127.0.0.1, nunca contra los datos de Noé)
- Servidor de desarrollo con datos temporales: `BROTA_HOME=<carpeta temporal> .venv\Scripts\python.exe server.py 8091`.
- Pruebas de Python: `python -X utf8 herramientas/prueba_robustez.py`, `prueba_cuentas.py`, `prueba_mensajes.py`, `prueba_comunidades_canales.py`, `prueba_curso.py` (todas deben acabar sin fallos).
- Interfaz: `node prueba.mjs "ruta" "expresión"` contra el 8091. No instalar Playwright.
- Tras cambiar `index.html`: `node "C:/Users/User/.claude/mods/claude-kit/skills/design-taste-frontend/scripts/lint.mjs" index.html` (0 fallos).
- No saturar YouTube: pocas peticiones y nunca en paralelo masivo.

## Cómo compilar y publicar
- Las compilaciones van a GitHub Actions (`.github/workflows/compilar.yml`): Windows, Linux y Android; sin macOS ni iOS.
- Una etiqueta `v*` compila y publica la release. Solo con el sí de Noé.
- Versión: `app.py`, `server.py`, `version.txt`, `movil/pyproject.toml` y `docs/index.html` (3 sitios).
- yt-dlp va fijado (`YTDLP_FIJA` en `server.py`, `requirements.txt` y `compilar.yml`); subirlo es un cambio de Brota con prueba y aviso.

## Normas
- Una rama por tarea (`equipo/<tarea>-<fecha>`) y una PR; nada se fusiona ni se publica sin el sí de Noé y la revisión cruzada del CPO.
- Commits pequeños; copia de `%APPDATA%\Brota` antes de abrir un `.exe` nuevo sobre el instalado.
- Estilo Apple, mínimo código, español de España; solo Windows, Linux y Android.
- Nunca secretos en el repositorio ni en los mensajes.
- Deshacer: `git revert` del commit de fusión; para una release, publicar la siguiente versión.
