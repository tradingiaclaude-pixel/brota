# Brota 1.0 - English (translation of es.ftl; same keys and variables)
# $texto = data copied as is (folder, version, error); $n = number.

## Side menu
nav-inicio = Home
nav-explorar = Explore
nav-buscar = Search
nav-biblioteca = Library
nav-ajustes = Settings
version-pie = Version { $texto }

## Error opening data
error-titulo = I can't open your data
error-sin-cambios = I haven't changed anything. Your data is in: { $texto }

## Welcome
bienvenida-titulo = What do you like to watch?
bienvenida-sub = Pick 3 topics to start
boton-empezar = Start

## Topics (the name saved in datos.json stays in Spanish; only what is shown changes)
tema-musica = Music
tema-tecnologia = Technology
tema-cocina = Cooking
tema-ciencia = Science
tema-deportes = Sports
tema-viajes = Travel
tema-noticias = News
tema-videojuegos = Video games
tema-cine = Movies
tema-naturaleza = Nature
tema-humor = Comedy
tema-aprender = Learn

## Home and Search
inicio-titulo = Home
inicio-vacio = Pick topics to see videos here.
seguir-viendo = Continue watching
seguir-sin-titulo = Untitled video
buscando = Searching…
buscar-titulo = Search
buscar-campo = Search videos
orden-relevancia = Relevance
orden-recientes = Most recent
filtro-cualquiera = Any length
filtro-corto = Under 4 min
filtro-medio = 4 to 20 min
filtro-largo = Over 20 min
sin-resultados = No results. Try another word.

## Watch video
atras = Back
ver-navegador = Watch in browser
reproductor-reproducir = Play
reproductor-pausar = Pause
reproductor-atrasar = Back 10 seconds
reproductor-adelantar = Forward 10 seconds
reproductor-progreso = Video progress
reproductor-volumen = Volume
reproductor-velocidad = Playback speed
reproductor-calidad = Quality
reproductor-calidad-automatica = Auto
reproductor-calidad-ahora = Auto ({ $texto })
reproductor-calidad-no-hay = This video does not offer that quality. Playing at { $texto }.
reproductor-cargando = Loading the video…
reproductor-error = This video could not be played here.
reproductor-reintentar = Try again
reproductor-sin-conexion = No connection. Check your network and try again.
reproductor-abrir-youtube = Open on YouTube
reproductor-av1-cpu = This video uses AV1 and your device decodes it without graphics help: it may use more battery.
ajustes-calidad = Default quality
me-gusta = Like
ver-mas-tarde = Watch later
comentarios-proximamente = Comments and Listen: coming soon
abierto-navegador = Opened in your browser.
error-navegador = I couldn't open the browser: { $texto }

## Library
biblioteca-titulo = Library
historial = History
n-videos =
    { $n ->
        [one] { $n } video
       *[other] { $n } videos
    }
lista-vacia = Nothing here yet.

## Settings
ajustes-titulo = Settings
ajustes-tiempo = Time
limite-diario = Daily limit
modo-noche = Night mode
ajustes-datos = Your data
datos-carpeta = Brota keeps everything on your computer, in: { $texto }
descargar-datos = Download my data
borrar-historial = Clear history
borrar-confirmar = Delete all history? This cannot be undone.
si-borrar = Yes, delete
cancelar = Cancel
ajustes-mas = More settings
idioma = Language
idioma-auto = Automatic
idioma-sin-revisar = unreviewed
tu-algoritmo = Your algorithm
iniciar-google = Sign in with Google
explorar-shorts = Shorts
mensajes-comunidades = Messages, Communities and Wall
ajustes-pie = Brota { $texto }
proximamente = Coming soon

## Notices and errors
copia-guardada = Copy saved in: { $texto }
historial-borrado = History deleted. There is a copy from today in the "copias" folder.
err-carpeta = I can't open the data folder: { $texto }
err-leer = I couldn't read datos.json ({ $texto }). If it was broken, I have kept a copy with the extension .roto.
err-otra-ventana = Another Brota window saved at the same time. Please try again.
err-guardar = I couldn't save: { $texto }
err-copiar = I couldn't copy your data: { $texto }
err-ytdlp = I can't find yt-dlp next to Brota ({ $texto }).
err-youtube = YouTube did not respond. Please try again in a moment.
err-respuesta = I didn't understand the yt-dlp response.
exportar-subs = Export subscriptions (CSV)
subs-guardadas = Subscriptions saved in: { $texto }
subs-ninguna = You have no subscriptions yet.
ajustes-acerca = About
acerca-slint = Brota uses Slint for its interface.
cerrar = Close

## Explorar
explorar-titulo = Explore
cat-tendencias = Trending
cat-musica = Music
cat-videojuegos = Gaming
cat-noticias = News
cat-deportes = Sports
cat-aprendizaje = Learning
cat-ciencia = Science
cat-tecnologia = Technology
cat-podcasts = Podcasts
cat-peliculas = Movies
cat-comedia = Comedy
cat-cocina = Cooking
cat-canarias = Canary Islands
quisiste-decir = Did you mean
ajustes-sugerencias = Search suggestions
ajustes-sugerencias-nota = While you type, Brota asks YouTube for suggestions and sends it what you type (also for “Did you mean”). When off, nothing is sent.
nav-suscripciones = Subscriptions
subs-titulo = Subscriptions
subs-importar = Import from YouTube
subs-ayuda = To bring your subscriptions: in Google Takeout pick only “YouTube” → “subscriptions” and download subscriptions.csv. Paste its contents here, or the path to the file.
subs-pega = Paste the contents of your subscriptions.csv or the file path here
subs-hacer = Import
subs-importadas =
    { $n ->
        [one] { $n } channel imported
       *[other] { $n } channels imported
    }
subs-ya = Those channels were already in your subscriptions.
subs-csv-no = I can't find any channel there. Use the subscriptions.csv from Google Takeout.
subs-vacio = You have no subscriptions yet. Import them from YouTube or subscribe from a channel page.
subs-sin-novedades = Your channels have no new videos right now.
subs-nuevo = New
ir-canal = Go to channel
suscribirse = Subscribe
suscrito = Subscribed
subs-no-leido = The file could not be read.
canal-vacio = Nothing here yet.
subs-fuera =
    Brota keeps up to 3,000 channels: { $n ->
        [one] { $n } was left out.
       *[other] { $n } were left out.
    }
subs-ya-n = Already there: { $n }.

## Listas propias y canales bloqueados (B5)
listas-titulo = Your lists
lista-nueva = New list
listas-ninguna = You have no lists yet. On any video, press “Save” and choose “New list”.
lista-nombre-titulo = List name
lista-nombre-ej = For example: music to study to
lista-crear = Create
lista-creada = List “{ $texto }” created
lista-guardado = Saved to “{ $texto }”
lista-quitado = Removed from “{ $texto }”
lista-borrar = Delete list
lista-borrar-otra = Press again to delete it
lista-no-existe = This list no longer exists.
lista-vacia-ficha = Empty list. Add videos with “Save”.
guardar = Save
listo = Done
bloquear-canal = Not interested in this channel
bloqueados-titulo = Channels you are not interested in
desbloquear = Unblock
ninguno = None.
ajustes-sin-shorts = Hide Shorts in lists

## Pagina del canal y globo de novedades (B3b)
canal-videos = Videos
canal-directos = Live
canal-suscriptores = { $texto } subscribers
canal-404 = This channel is no longer on YouTube.
canal-quitar = Remove
canal-fallo = I couldn't load the channel. Please try again in a moment.
subs-novedades-aria =
    { $n ->
        [one] { $n } new video
       *[other] { $n } new videos
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = Sample video
captura-canal = Sample channel
captura-descripcion = A sample channel description.\nIt stays at two lines at most.
