# Brota 1.0 - textos en español (idioma base). Un archivo por idioma: es, en, fr, de, zh-Hans, zh-Hant, ja.
# Todas las claves y todas las variables ($n, $texto) deben existir igual en los 7 archivos: lo comprueba el CI.
# Variables: $texto = un dato que se copia tal cual (carpeta, versión, error); $n = un número.

## Menú lateral
nav-inicio = Inicio
nav-explorar = Explorar
nav-buscar = Buscar
nav-biblioteca = Biblioteca
nav-ajustes = Ajustes
version-pie = Versión { $texto }

## Error al abrir los datos
error-titulo = No puedo abrir tus datos
error-sin-cambios = No he cambiado nada. Tus datos están en: { $texto }

## Bienvenida
bienvenida-titulo = ¿Qué te gusta ver?
bienvenida-sub = Elige 3 temas para empezar
boton-empezar = Empezar

## Temas (el nombre guardado en datos.json sigue siendo el español; aquí solo cambia lo que se ve)
tema-musica = Música
tema-tecnologia = Tecnología
tema-cocina = Cocina
tema-ciencia = Ciencia
tema-deportes = Deportes
tema-viajes = Viajes
tema-noticias = Noticias
tema-videojuegos = Videojuegos
tema-cine = Cine
tema-naturaleza = Naturaleza
tema-humor = Humor
tema-aprender = Aprender

## Inicio y Buscar
inicio-titulo = Inicio
inicio-vacio = Elige temas para ver vídeos aquí.
seguir-viendo = Seguir viendo
seguir-sin-titulo = Vídeo sin título
buscando = Buscando…
buscar-titulo = Buscar
buscar-campo = Buscar vídeos
orden-relevancia = Relevancia
orden-recientes = Más recientes
filtro-cualquiera = Cualquier duración
filtro-corto = Menos de 4 min
filtro-medio = 4 a 20 min
filtro-largo = Más de 20 min
sin-resultados = No hay resultados. Prueba otra palabra.

## Ver vídeo
atras = Atrás
ver-navegador = Ver en el navegador
reproductor-reproducir = Reproducir
reproductor-pausar = Pausar
reproductor-atrasar = Retroceder 10 segundos
reproductor-adelantar = Adelantar 10 segundos
reproductor-progreso = Progreso del vídeo
reproductor-volumen = Volumen
reproductor-velocidad = Velocidad de reproducción
reproductor-calidad = Calidad
reproductor-calidad-automatica = Automática
reproductor-calidad-ahora = Automática ({ $texto })
reproductor-calidad-no-hay = Este vídeo no ofrece esa calidad. Se ve en { $texto }.
reproductor-cargando = Cargando el vídeo…
reproductor-error = No se ha podido reproducir este vídeo aquí.
reproductor-reintentar = Probar otra vez
reproductor-sin-conexion = Sin conexión. Comprueba tu red e inténtalo otra vez.
reproductor-abrir-youtube = Abrir en YouTube
reproductor-av1-cpu = Este vídeo usa AV1 y tu equipo lo decodifica sin ayuda de la gráfica: puede gastar más batería.
ajustes-calidad = Calidad por defecto
me-gusta = Me gusta
ver-mas-tarde = Ver más tarde
comentarios-proximamente = Comentarios y Escuchar: próximamente
abierto-navegador = Abierto en tu navegador.
error-navegador = No he podido abrir el navegador: { $texto }

## Biblioteca
biblioteca-titulo = Biblioteca
historial = Historial
n-videos =
    { $n ->
        [one] { $n } vídeo
       *[other] { $n } vídeos
    }
lista-vacia = Aquí no hay nada todavía.

## Ajustes
ajustes-titulo = Ajustes
ajustes-tiempo = Tiempo
limite-diario = Límite diario
modo-noche = Modo noche
ajustes-datos = Tus datos
datos-carpeta = Brota guarda todo en tu ordenador, en: { $texto }
descargar-datos = Descargar mis datos
borrar-historial = Borrar historial
borrar-confirmar = ¿Borrar todo el historial? No se puede deshacer.
si-borrar = Sí, borrar
cancelar = Cancelar
ajustes-mas = Más ajustes
idioma = Idioma
idioma-auto = Automático
idioma-sin-revisar = sin revisar
tu-algoritmo = Tu algoritmo
iniciar-google = Iniciar sesión con Google
explorar-shorts = Shorts
mensajes-comunidades = Mensajes, Comunidades y Muro
ajustes-pie = Brota { $texto }
proximamente = Próximamente

## Avisos y errores
copia-guardada = Copia guardada en: { $texto }
historial-borrado = Historial borrado. Hay una copia de hoy en la carpeta «copias».
err-carpeta = No puedo abrir la carpeta de datos: { $texto }
err-leer = No he podido leer datos.json ({ $texto }). Si estaba roto, he dejado una copia con la extensión .roto.
err-otra-ventana = Otra ventana de Brota guardó a la vez. Inténtalo otra vez.
err-guardar = No he podido guardar: { $texto }
err-copiar = No he podido copiar tus datos: { $texto }
err-ytdlp = No encuentro yt-dlp junto a Brota ({ $texto }).
err-youtube = YouTube no ha respondido. Prueba otra vez en un momento.
err-respuesta = No he entendido la respuesta de yt-dlp.
exportar-subs = Exportar suscripciones (CSV)
subs-guardadas = Suscripciones guardadas en: { $texto }
subs-ninguna = Todavía no tienes suscripciones.
ajustes-acerca = Acerca de
acerca-slint = Brota usa Slint para su interfaz.
cerrar = Cerrar

## Explorar
explorar-titulo = Explorar
cat-tendencias = Tendencias
cat-musica = Música
cat-videojuegos = Videojuegos
cat-noticias = Noticias
cat-deportes = Deportes
cat-aprendizaje = Aprendizaje
cat-ciencia = Ciencia
cat-tecnologia = Tecnología
cat-podcasts = Podcasts
cat-peliculas = Películas
cat-comedia = Comedia
cat-cocina = Cocina
cat-canarias = Canarias
quisiste-decir = Quizás quisiste decir
ajustes-sugerencias = Sugerencias de búsqueda
ajustes-sugerencias-nota = Mientras escribes, Brota pide sugerencias a YouTube y le envía lo que escribes (también para «Quizás quisiste decir»). Apagado, no se envía nada.
nav-suscripciones = Suscripciones
subs-titulo = Suscripciones
subs-importar = Importar de YouTube
subs-ayuda = Para traer tus suscripciones: en Google Takeout elige solo «YouTube» → «suscripciones» y descarga subscriptions.csv. Pega aquí su contenido o la ruta del archivo.
subs-pega = Pega aquí el contenido de tu subscriptions.csv o la ruta del archivo
subs-hacer = Importar
subs-importadas =
    { $n ->
        [one] { $n } canal importado
       *[other] { $n } canales importados
    }
subs-ya = Esos canales ya estaban en tus suscripciones.
subs-csv-no = No encuentro ningún canal ahí. Usa el subscriptions.csv de Google Takeout.
subs-vacio = Aún no tienes suscripciones. Impórtalas de YouTube o suscríbete desde la página de un canal.
subs-sin-novedades = Tus canales no tienen vídeos nuevos ahora mismo.
subs-nuevo = Nuevo
ir-canal = Ir al canal
suscribirse = Suscribirse
suscrito = Suscrito
subs-no-leido = No se pudo leer el archivo.
canal-vacio = Nada por aquí todavía.
subs-fuera =
    Brota guarda hasta 3.000 canales: { $n ->
        [one] { $n } se ha quedado fuera.
       *[other] { $n } se han quedado fuera.
    }
subs-ya-n = Ya estaban: { $n }.

## Listas propias y canales bloqueados (B5)
listas-titulo = Tus listas
lista-nueva = Nueva lista
listas-ninguna = Aún no tienes listas. En cualquier vídeo, pulsa «Guardar» y elige «Nueva lista».
lista-nombre-titulo = Nombre de la lista
lista-nombre-ej = Por ejemplo: música para estudiar
lista-crear = Crear
lista-creada = Lista «{ $texto }» creada
lista-guardado = Guardado en «{ $texto }»
lista-quitado = Quitado de «{ $texto }»
lista-borrar = Borrar lista
lista-borrar-otra = Pulsa otra vez para borrarla
lista-no-existe = Esta lista ya no existe.
lista-vacia-ficha = Lista vacía. Añade vídeos con «Guardar».
guardar = Guardar
listo = Listo
bloquear-canal = No me interesa este canal
bloqueados-titulo = Canales que no te interesan
desbloquear = Desbloquear
ninguno = Ninguno.
ajustes-sin-shorts = Ocultar Shorts en las listas

## Pagina del canal y globo de novedades (B3b)
canal-videos = Vídeos
canal-directos = Directos
canal-suscriptores = { $texto } suscriptores
canal-404 = Este canal ya no está en YouTube.
canal-quitar = Quitar
canal-fallo = No he podido cargar el canal. Prueba otra vez en un momento.
subs-novedades-aria =
    { $n ->
        [one] { $n } vídeo nuevo
       *[other] { $n } vídeos nuevos
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = Vídeo de ejemplo
captura-canal = Canal de ejemplo
captura-descripcion = Una descripción de ejemplo del canal.\nSe queda en dos líneas como mucho.
