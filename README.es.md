# Brota

[English](README.md) · **Español**

Brota es una app de escritorio para Windows para ver YouTube con un algoritmo que manejas tú. También tiene historias, mensajes y grupos para la gente de tu red. Funciona en tu propio ordenador: tus gustos se calculan y se guardan ahí, no en un servidor.

![Pantalla de bienvenida: elige tres temas o más](docs/img/bienvenida.jpg)

## Por qué

Las grandes plataformas deciden qué ves con un algoritmo que no puedes ver, y ganan dinero con tu tiempo. En Brota el algoritmo está a la vista y lo cambias tú:

- Dos mandos («lo de siempre ↔ descubrir cosas nuevas» y «lo más visto ↔ lo más reciente») cambian tu Inicio al momento.
- «¿Por qué veo esto?» enseña los números reales de cada recomendación.
- Puedes escribir reglas como «Esta semana, más cocina» o «Nada de fútbol después de las 22:00». Se entienden en tu equipo, sin IA, y la frase no sale de él.
- Cuando Brota aprende unos pesos mejores, los prueba con datos que ha apartado y te enseña qué cambiaría. No cambia nada hasta que aceptas.
- Puedes poner un límite diario («Por hoy, suficiente»), pausas conscientes, modo concentración y perfil infantil con PIN. Sin rachas ni trucos para que veas más.

![Tu algoritmo: dos mandos](docs/img/settings.jpg)

## Qué hace

- Inicio, búsqueda (también por voz), suscripciones, Shorts, listas y «Seguir viendo».
- Salta los patrocinios dentro de los vídeos con los datos de la comunidad de [SponsorBlock](https://sponsor.ajay.app).
- Historias de tus canales.
- Mensajes y grupos con fotos y notas de voz para cualquiera de tu red local. Solo hace falta un nombre: ni cuenta ni número de teléfono.
- Probar el algoritmo de otra persona durante una semana. Se comparte como una tarjeta firmada con pesos, mandos, temas y reglas, nunca con el historial.
- Convertir un canal en un curso: Brota ordena los vídeos de un canal de lo básico a lo avanzado y te hace una pregunta después de cada uno.
- «Iniciar sesión con Google», opcional, si pones tu propio ID de cliente de Google en `config.json`.

| Mensajes | Grupos | Límite diario |
|---|---|---|
| ![Chat](docs/img/chat.jpg) | ![Grupo](docs/img/grupo.jpg) | ![Límite](docs/img/limite.jpg) |

## Cómo funciona

- `server.py`: un servidor local de un solo archivo que solo usa la librería estándar de Python y [yt-dlp](https://github.com/yt-dlp/yt-dlp). Saca de YouTube los vídeos, las búsquedas y los canales sin clave de API, y sirve la app.
- `index.html`: toda la interfaz en un archivo.
- `app.py`: abre Brota en su propia ventana (WebView2, con [pywebview](https://pywebview.flowrl.com)). Si abres `Brota.exe` desde fuera de su carpeta de instalación, se instala solo en `%LOCALAPPDATA%\Programs\Brota`. `Brota.exe --desinstalar` lo quita y conserva tus datos.
- Tus datos están en `%APPDATA%\Brota`.

## Cómo arrancarlo

Necesitas Windows 10 u 11 (WebView2 ya viene con Windows 11) y Python 3.10 o posterior.

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Después abre http://localhost:8090. Usa `localhost` y no `127.0.0.1`: en `127.0.0.1` YouTube bloquea algunos vídeos incrustados.

Para crear la app de Windows (`dist\Brota.exe`, un solo archivo que se instala y se actualiza solo):

```powershell
construir.bat
```

Otros dispositivos de tu red pueden abrir Brota desde el navegador si lo activas en Ajustes → «Brota en el navegador». Entran como invitados: sus gustos se quedan en su navegador, nunca en el tuyo.

## Conviene saber

- Brota no tiene relación con YouTube ni con Google. Lee las páginas públicas de YouTube con yt-dlp. Eres responsable de usarlo según las condiciones de servicio de YouTube y las leyes de donde vivas.
- Las búsquedas sí llegan a YouTube, aunque sin tu cuenta.
- Los mensajes se guardan sin cifrar en el ordenador donde funciona Brota. Quien administra ese equipo puede leerlos.

## Licencia

[MIT](LICENSE)
