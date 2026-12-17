<p align="center"><img src="assets/logo.svg" width="160" alt="Brota logo"></p>

<p align="center"><img src="docs/img/portada.png" alt="Brota: YouTube con un algoritmo que ves y cambias tú"></p>

# Brota

[English](README.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota es una app para Windows, macOS, Linux y Android (y para iPhone y iPad si la compilas tú) para ver vídeos de YouTube, PeerTube e Internet Archive con un algoritmo que manejas tú. También tiene historias, mensajes y grupos para la gente de tu red. Funciona en tu propio ordenador: tus gustos se calculan y se guardan ahí, no en un servidor. Brota no envía estadísticas, informes de fallos ni datos de uso a ningún sitio (mira [Privacidad y datos](#privacidad-y-datos)).

**[Descargar Brota 3.4](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[Web](https://tradingiaclaude-pixel.github.io/brota/)**

## Por qué

Las grandes plataformas deciden qué ves con un algoritmo que no puedes ver, y ganan dinero con tu tiempo. En Brota el algoritmo está a la vista y lo cambias tú:

- Dos mandos («lo de siempre ↔ descubrir cosas nuevas» y «lo más visto ↔ lo más reciente») cambian tu Inicio al momento.
- «¿Por qué veo esto?» enseña los números reales de cada recomendación.
- Puedes escribir reglas como «Esta semana, más cocina» o «Nada de fútbol después de las 22:00». Se entienden en tu equipo, sin IA, y la frase no sale de él.
- El algoritmo se mejora solo (automejora recursiva): aprende de cada vídeo, de cuánto lo ves y de tu Biblioteca, y afina también su forma de aprender. Solo aplica pesos que aciertan más con datos que ha apartado, vuelve atrás solo si después aciertan menos, guarda cada versión para que puedas volver y es distinto en cada ordenador o móvil. Puedes apagar el algoritmo, el aprendizaje o la mejora automática cuando quieras en Ajustes.
- Una red neuronal pequeña (8 rasgos → hasta 16 neuronas → una puntuación) aprende las combinaciones que los pesos sueltos no ven; solo entra si acierta más, y ajusta sola su tamaño y su velocidad de aprender. En Ajustes ves cómo crece tu algoritmo (su curva de acierto) y el dibujo de la red con cada conexión. Con tu permiso, Brota también puede elegir los vídeos por ti: un toque y sigue poniendo lo que mejor cree tu algoritmo.
- Puedes poner un límite diario («Por hoy, suficiente»), pausas conscientes, modo concentración y perfil infantil con PIN. Sin rachas ni trucos para que veas más.

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="Por qué ves este vídeo: los números reales de una recomendación"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="Tu algoritmo: interruptores del algoritmo personal, aprender, mejora automática, red neuronal y que Brota elija por ti"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="Cómo crece tu algoritmo: la curva de acierto y la red neuronal con cada conexión"><br><em>Cómo crece tu algoritmo (datos de ejemplo).</em></p>

## YouTube es opcional

Brota saca los vídeos de tres fuentes, y tú eliges cuáles en Ajustes → «De dónde salen los vídeos»:

- **YouTube**, con [yt-dlp](https://github.com/yt-dlp/yt-dlp). Brota mantiene yt-dlp al día él solo: una vez al día baja la versión nueva de PyPI, comprueba su huella SHA-256 y la usa la próxima vez que se abre. Si esa versión no arranca, Brota vuelve a la que trae. Si apagas YouTube, Brota no se conecta ni a YouTube ni a Google.
- **[PeerTube](https://joinpeertube.org)**, una red de vídeo libre y federada con miles de servidores independientes, buscada con [SepiaSearch](https://sepiasearch.org). Nunca enseña vídeos para adultos.
- **[Internet Archive](https://archive.org)**, solo vídeos con licencia Creative Commons o de dominio público.

Tu algoritmo funciona igual con todas: el Inicio las mezcla y cada tarjeta dice de dónde viene. Los vídeos de PeerTube y de Internet Archive se ven con su propio reproductor, sin anuncios, y su ficha enseña el autor y la licencia.

**Tu propia red de canales.** Marca tu canal de Brota como público y cualquiera que tenga la dirección de tu Brota podrá seguirlo desde el suyo (Canales de Brota → Otros Brota). No hay ningún servidor en medio: un Brota habla con el otro.

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="De dónde salen los vídeos: YouTube, PeerTube e Internet Archive, cada uno con su interruptor"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="El Inicio con YouTube apagado: vídeos de PeerTube y de Internet Archive"></p>

## Qué hace

- Inicio, búsqueda (también por voz), suscripciones, Shorts, listas y «Seguir viendo».
- Salta los patrocinios dentro de los vídeos con los datos de la comunidad de [SponsorBlock](https://sponsor.ajay.app).
- Historias de tus canales.
- Mensajes y grupos con fotos y notas de voz para cualquiera de tu red local. Solo hace falta un nombre: ni cuenta ni número de teléfono. Cifrados de extremo a extremo.
- Comunidades, como en WhatsApp: varios grupos bajo un nombre, con un grupo de Avisos en el que solo escriben los administradores.
- Tu propio canal, como en YouTube: sube MP4, MOV, M4V, WebM, MKV u OGV tal cual, y AVI, WMV, FLV, MPEG, 3GP o TS pasados a MP4 con FFmpeg (si está instalado). La gente de tu Brota se suscribe y los ve, sin anuncios.
- Probar el algoritmo de otra persona durante una semana. Se comparte como una tarjeta firmada con pesos, mandos, temas y reglas, nunca con el historial.
- Convertir un canal en un curso: Brota ordena los vídeos de un canal de lo básico a lo avanzado y te hace una pregunta después de cada uno.
- «Iniciar sesión con Google», opcional, si pones tu propio ID de cliente de Google en `config.json`.

| Mensajes | Grupos | Límite diario |
|---|---|---|
| ![Chat](docs/img/chat.jpg) | ![Grupo](docs/img/grupo.jpg) | ![Límite](docs/img/limite.jpg) |

## Cómo funciona (para desarrolladores)

![Arquitectura de Brota: la ventana carga index.html, que habla por HTTP con server.py en tu propio equipo. El servidor guarda en disco en milisegundos y pide a YouTube, a través de yt-dlp, búsquedas, fichas y vídeos: esa llamada es el cuello de botella.](docs/arquitectura.svg)

Brota son tres archivos y una carpeta de datos. La interfaz no se compila y no hay base de datos.

| Archivo | Qué hace |
|---|---|
| `index.html` | Toda la interfaz en un archivo: páginas, reproductor, chat y el **algoritmo de recomendación**. Tus gustos se puntúan en el navegador y se guardan a través del servidor. |
| `server.py` | Un servidor HTTP local (`ThreadingHTTPServer`, solo librería estándar) en el puerto 8090. Sirve `index.html`, contesta a `/api/*`, tiene una caché en memoria de 10 minutos y guarda tus datos. Usa [yt-dlp](https://github.com/yt-dlp/yt-dlp) como librería, sin clave de API. |
| `app.py` | Abre el servidor en una ventana propia con [pywebview](https://pywebview.flowrl.com) (WebView2 en Windows, WebKit en macOS). En Windows, `Brota.exe` abierto desde otra carpeta se instala solo en `%LOCALAPPDATA%\Programs\Brota`; `Brota.exe --desinstalar` lo quita y deja tus datos. En Linux sin entorno de ventanas, abre tu navegador. |
| Carpeta de datos | `%APPDATA%\Brota` en Windows, `~/Library/Application Support/Brota` en macOS y `~/.local/share/Brota` en Linux. Archivos JSON normales (`datos.json`, `chat.json`, `canales/…`), escritos de forma atómica, con una copia diaria de los 7 últimos días. |

### Qué pasa al abrir un vídeo

1. La página pide la ficha a `/api/video?id=…&h=…` y, a la vez, el reproductor pide a `/api/stream` la imagen (`part=v`) y el sonido (`part=a`).
2. Las tres peticiones esperan a **una sola** extracción de yt-dlp para ese vídeo y esa calidad (un candado por vídeo). De ella salen el título, la descripción, los números y los enlaces directos del vídeo.
3. El servidor pasa el vídeo al reproductor en trozos de 2 MB, como hace yt-dlp, porque YouTube frena las descargas abiertas. La calidad normal es una simple redirección.
4. Los comentarios (`/api/comments`) y los tramos de patrocinio (`/api/sponsor`, SponsorBlock) llegan aparte, así que el vídeo nunca los espera.
5. Si dejas el ratón 400 ms sobre una miniatura, o va a empezar el siguiente de la reproducción automática, la página hace esa misma petición por detrás. Cuando pulsas, el vídeo ya está listo.

### El cuello de botella: YouTube

Todo lo que pasa en tu equipo tarda milisegundos. Cada llamada a YouTube tarda segundos. Medido el 6 de diciembre de 2026 con `herramientas/medir.py` (Windows 11, fibra de casa, yt-dlp 2026.10.21):

| Paso | Tiempo | De dónde sale |
|---|---:|---|
| Buscar, 20 resultados | 1,6–2,0 s | Una petición a YouTube (lista plana) |
| Abrir un vídeo: ficha + vídeo, en frío | 1,6–3,5 s | Una extracción completa; los videoclips piden resolver el reto de JavaScript con Node |
| Abrir un vídeo ya precargado (ratón encima o reproducción automática) | **0,5 s** hasta el primer fotograma | De la caché |
| Comentarios | 3,2 s | Otra extracción, por detrás |
| Guardar tus datos (22 KB) | 3 ms | Escritura JSON atómica |
| Cargar la interfaz | 422 KB, una vez | `index.html`, servido en local |

Por qué es el cuello de botella, desde los principios: YouTube no tiene una API gratuita para esto, así que yt-dlp descarga y analiza la página del vídeo y, en muchos, además tiene que ejecutar el reto de JavaScript de YouTube para que el enlace funcione. Es red, análisis y un motor de JavaScript en cada vídeo nuevo. Y tiene un segundo coste: con demasiadas peticiones seguidas, YouTube bloquea tu conexión un rato («confirma que no eres un robot»). Por eso el objetivo no es solo ir rápido, sino **pedirle a YouTube lo menos posible**.

Lo que hace Brota:

- **3.0: una sola extracción por vídeo.** Hasta la 2.x, abrir un vídeo hacía dos extracciones del mismo vídeo (la ficha, 1,7 s, y el vídeo, 3,1 s). Ahora la ficha y el vídeo salen de la misma, así que cada vídeo cuesta la mitad de peticiones, y precargar un vídeo precarga también su imagen y su sonido (de 3,8 s a 0,5 s hasta el primer fotograma).
- Una caché en memoria de 10 minutos: volver atrás, repetir un vídeo o abrir otra vez el mismo canal no cuesta nada.
- Precarga del siguiente vídeo y de lo que tienes bajo el ratón.
- El análisis de canales va de 2 en 2 vídeos con una pausa y se para solo si YouTube empieza a frenar.

Límites conocidos y próximos pasos, por impacto:

- La caché vive en memoria: al cerrar Brota se vacía. Una pequeña caché en disco de las fichas (no de los enlaces del vídeo, que caducan) haría más rápidos los primeros minutos.
- Los comentarios son una segunda extracción completa. Podrían salir de la misma si yt-dlp los trajera barato, pero hoy eso dobla el tiempo de la petición principal, así que van aparte.
- Un solo candado (`DB_LOCK`) protege todos los JSON. Basta para una persona o una familia, no para miles de usuarios: el siguiente paso sería un candado por archivo o SQLite.

Para medirlo en tu equipo (pocas peticiones y de una en una, para no molestar a YouTube):

```powershell
.venv\Scripts\python.exe herramientas\medir.py
.venv\Scripts\python.exe herramientas\medir.py dQw4w9WgXcQ
```

Antes, comprueba sin YouTube que la ficha y las dos mitades del vídeo comparten una sola extracción.

### Desarrollar

Arranca `.venv\Scripts\python.exe server.py 8091` y abre http://localhost:8091. En desarrollo los datos viven junto al código, así que nunca tocas los del programa instalado. Reglas del código: un archivo para la interfaz y otro para el servidor, solo librería estándar y nada de dependencias nuevas.

## Cómo arrancarlo

Necesitas Python 3.10 o posterior. En Windows 10 u 11 (WebView2 ya viene con Windows 11):

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Después abre http://localhost:8090. Usa `localhost` y no `127.0.0.1`: en `127.0.0.1` YouTube bloquea algunos vídeos incrustados.

En macOS o Linux:

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

Para crear la app de Windows (`dist\Brota.exe`, un solo archivo que se instala y se actualiza solo), lanza `construir.bat`. El flujo [Compilar Brota](.github/workflows/compilar.yml) compila Brota para Windows, macOS y Linux en las máquinas de GitHub: lánzalo desde la pestaña Actions, o sube una etiqueta `v*`, y descarga los programas de esa ejecución. La app de macOS no está firmada: la primera vez, ábrela con clic derecho → Abrir.

### Móviles y tabletas

- **Android (móviles y tabletas):** el flujo [Compilar Brota](.github/workflows/compilar.yml) también crea `Brota-Android.apk`. Arranca el propio servidor de Brota dentro del móvil, así que funciona sin tu ordenador. Para instalarlo, abre el APK en el móvil (permite instalar apps de ese origen). Es una versión de depuración, y Google Play no admite apps como Brota.
- **iPhone y iPad:** el flujo compila la app para el simulador de iOS y guarda el proyecto de Xcode (`Brota-iOS-Xcode.zip`). Para instalarla en tu iPhone o iPad necesitas un Mac con Xcode y una cuenta de Apple con la que firmarla. La App Store no admite apps como Brota.
- **Sin instalar nada:** activa en tu ordenador Ajustes → «Brota en el navegador», abre en Safari o Chrome del móvil o la tableta la dirección que enseña y usa «Añadir a pantalla de inicio».

Otros dispositivos de tu red pueden abrir Brota desde el navegador si lo activas en Ajustes → «Brota en el navegador». Entran como invitados: sus gustos se quedan en su navegador, nunca en el tuyo.

## Conviene saber

- Brota no tiene relación con YouTube ni con Google. Lee las páginas públicas de YouTube con yt-dlp. Eres responsable de usarlo según las condiciones de servicio de YouTube y las leyes de donde vivas.
- Las búsquedas sí llegan a YouTube, aunque sin tu cuenta.
- Si apagas YouTube en Ajustes, Brota no se conecta ni a YouTube ni a Google.
- Los mensajes, las fotos y las notas de voz van cifrados de extremo a extremo: quien lleva el Brota que usas ve quién escribe a quién y cuándo, pero no lo que dices. La clave vive en tu dispositivo; guarda una copia con contraseña en Mensajes. Los mensajes de antes de la 3.1 siguen sin cifrar.

## Privacidad y datos

Brota no tiene telemetría: no envía estadísticas de uso, informes de fallos ni analítica a ningún servidor, tampoco a su autor. Tus gustos se calculan y se guardan en tu equipo. Lo que buscas y ves sí llega a YouTube, sin tu cuenta.

Solo se apunta una cosa, y solo en un Brota que usan otras personas:

| Qué | Cuándo | Para qué | Base legal | Cuánto tiempo |
|---|---|---|---|---|
| Registro de auditoría: fecha, evento (inicio y fin de sesión, inicio de sesión fallido, abrir el panel de administración), tu ID de Brota y tu red recortada (por ejemplo, 203.0.113.0) | Cuando tienes un perfil en un Brota que hace de anfitrión | Seguridad y moderación | Interés legítimo (art. 6.1.f del RGPD) | 90 días, solo en el ordenador anfitrión |

Nunca se apunta: los vídeos que ves, lo que buscas, el contenido de tus mensajes, tu IP completa, tu nombre ni tu correo.

**Cómo se protege.** Cada línea del registro de auditoría va firmada (HMAC-SHA256) y encadenada a la anterior, así que se nota si alguien cambia o borra una. Para comprobar un día: `python server.py verificar AAAA-MM-DD`. La clave de firma nunca sale del ordenador y todo se borra solo a los 90 días.

**Quién es responsable.** Quien lleva un Brota que usan otras personas es el responsable del tratamiento de su registro de auditoría y tiene que decir cómo contactar con él. Se le puede pedir acceso, rectificación, supresión, oposición o portabilidad, y reclamar ante la autoridad de protección de datos (en España, la AEPD, en aepd.es).

**Peticiones de las autoridades.** Los datos solo se entregan ante una petición válida de una autoridad competente, solo los que existen y los mínimos posibles. Cuando la ley lo permite se avisa a la persona afectada, y cada entrega queda apuntada en el registro de auditoría con `python server.py entrega "autoridad y referencia"`.

Marco legal: Reglamento (UE) 2016/679 (RGPD), Ley Orgánica 3/2018 (LOPDGDD) y Ley 34/2002 (LSSI). Esta sección describe cómo funciona el código; no es asesoramiento legal.

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="Bandera de Canarias"> Hecho en Gran Canaria</p>

## Licencia

[MIT](LICENSE)
