# Brota 1.0 - Deutsch (Übersetzung von es.ftl; gleiche Schlüssel und Variablen)
# $texto = Daten, die unverändert kopiert werden (Ordner, Version, Fehler); $n = Zahl.

## Seitenmenü
nav-inicio = Start
nav-explorar = Entdecken
nav-buscar = Suche
nav-biblioteca = Bibliothek
nav-ajustes = Einstellungen
version-pie = Version { $texto }

## Fehler beim Öffnen der Daten
error-titulo = Ich kann deine Daten nicht öffnen
error-sin-cambios = Ich habe nichts verändert. Deine Daten liegen in: { $texto }

## Willkommen
bienvenida-titulo = Was schaust du gern?
bienvenida-sub = Wähle 3 Themen zum Starten
boton-empezar = Loslegen

## Themen (der in datos.json gespeicherte Name bleibt Spanisch; nur die Anzeige ändert sich)
tema-musica = Musik
tema-tecnologia = Technik
tema-cocina = Kochen
tema-ciencia = Wissenschaft
tema-deportes = Sport
tema-viajes = Reisen
tema-noticias = Nachrichten
tema-videojuegos = Videospiele
tema-cine = Film
tema-naturaleza = Natur
tema-humor = Humor
tema-aprender = Lernen

## Start und Suche
inicio-titulo = Start
inicio-vacio = Wähle Themen, um hier Videos zu sehen.
seguir-viendo = Weiter ansehen
seguir-sin-titulo = Video ohne Titel
buscando = Suche läuft…
buscar-titulo = Suche
buscar-campo = Videos suchen
orden-relevancia = Relevanz
orden-recientes = Neueste
filtro-cualquiera = Beliebige Dauer
filtro-corto = Unter 4 Min.
filtro-medio = 4 bis 20 Min.
filtro-largo = Über 20 Min.
sin-resultados = Keine Ergebnisse. Probiere ein anderes Wort.

## Video ansehen
atras = Zurück
ver-navegador = Im Browser ansehen
reproductor-reproducir = Abspielen
reproductor-pausar = Anhalten
reproductor-atrasar = 10 Sekunden zurück
reproductor-adelantar = 10 Sekunden vor
reproductor-progreso = Videofortschritt
reproductor-volumen = Lautstärke
reproductor-velocidad = Wiedergabegeschwindigkeit
reproductor-calidad = Qualität
reproductor-calidad-automatica = Automatisch
reproductor-calidad-ahora = Automatisch ({ $texto })
reproductor-calidad-no-hay = Dieses Video bietet diese Qualität nicht. Wiedergabe in { $texto }.
reproductor-cargando = Video wird geladen …
reproductor-error = Dieses Video konnte hier nicht abgespielt werden.
reproductor-reintentar = Erneut versuchen
reproductor-sin-conexion = Keine Verbindung. Prüfe dein Netzwerk und versuche es erneut.
reproductor-abrir-youtube = Auf YouTube öffnen
reproductor-av1-cpu = Dieses Video nutzt AV1 und dein Gerät dekodiert es ohne Grafikhilfe: Es kann mehr Akku verbrauchen.
ajustes-calidad = Standardqualität
me-gusta = Gefällt mir
ver-mas-tarde = Später ansehen
comentarios-proximamente = Kommentare und Anhören: demnächst
abierto-navegador = Im Browser geöffnet.
error-navegador = Ich konnte den Browser nicht öffnen: { $texto }

## Bibliothek
biblioteca-titulo = Bibliothek
historial = Verlauf
n-videos =
    { $n ->
        [one] { $n } Video
       *[other] { $n } Videos
    }
lista-vacia = Hier ist noch nichts.

## Einstellungen
ajustes-titulo = Einstellungen
ajustes-tiempo = Zeit
limite-diario = Tageslimit
modo-noche = Nachtmodus
ajustes-datos = Deine Daten
datos-carpeta = Brota speichert alles auf deinem Computer, in: { $texto }
descargar-datos = Meine Daten herunterladen
borrar-historial = Verlauf löschen
borrar-confirmar = Gesamten Verlauf löschen? Das lässt sich nicht rückgängig machen.
si-borrar = Ja, löschen
cancelar = Abbrechen
ajustes-mas = Weitere Einstellungen
idioma = Sprache
idioma-auto = Automatisch
idioma-sin-revisar = ungeprüft
tu-algoritmo = Dein Algorithmus
iniciar-google = Mit Google anmelden
explorar-shorts = Shorts
mensajes-comunidades = Nachrichten, Communitys und Pinnwand
ajustes-pie = Brota { $texto }
proximamente = Demnächst

## Hinweise und Fehler
copia-guardada = Kopie gespeichert in: { $texto }
historial-borrado = Verlauf gelöscht. Im Ordner „copias“ liegt eine Kopie von heute.
err-carpeta = Ich kann den Datenordner nicht öffnen: { $texto }
err-leer = Ich konnte datos.json nicht lesen ({ $texto }). War die Datei kaputt, habe ich eine Kopie mit der Endung .roto aufbewahrt.
err-otra-ventana = Ein anderes Brota-Fenster hat gleichzeitig gespeichert. Bitte versuch es noch einmal.
err-guardar = Ich konnte nicht speichern: { $texto }
err-copiar = Ich konnte deine Daten nicht kopieren: { $texto }
err-ytdlp = Ich finde yt-dlp nicht neben Brota ({ $texto }).
err-youtube = YouTube hat nicht geantwortet. Bitte versuch es gleich noch einmal.
err-respuesta = Ich habe die Antwort von yt-dlp nicht verstanden.
exportar-subs = Abos exportieren (CSV)
subs-guardadas = Abos gespeichert in: { $texto }
subs-ninguna = Du hast noch keine Abos.
ajustes-acerca = Über Brota
acerca-slint = Brota verwendet Slint für die Oberfläche.
cerrar = Schließen

## Explorar
explorar-titulo = Entdecken
cat-tendencias = Trends
cat-musica = Musik
cat-videojuegos = Spiele
cat-noticias = Nachrichten
cat-deportes = Sport
cat-aprendizaje = Lernen
cat-ciencia = Wissenschaft
cat-tecnologia = Technik
cat-podcasts = Podcasts
cat-peliculas = Filme
cat-comedia = Comedy
cat-cocina = Kochen
cat-canarias = Kanaren
quisiste-decir = Meintest du
ajustes-sugerencias = Suchvorschläge
ajustes-sugerencias-nota = Während du tippst, fragt Brota YouTube nach Vorschlägen und sendet dorthin, was du tippst (auch für „Meintest du“). Ausgeschaltet wird nichts gesendet.
nav-suscripciones = Abos
subs-titulo = Abos
subs-importar = Von YouTube importieren
subs-ayuda = So holst du deine Abos: Wähle in Google Takeout nur „YouTube“ → „Abos“ und lade subscriptions.csv herunter. Füge hier den Inhalt oder den Dateipfad ein.
subs-pega = Füge hier den Inhalt deiner subscriptions.csv oder den Dateipfad ein
subs-hacer = Importieren
subs-importadas =
    { $n ->
        [one] { $n } Kanal importiert
       *[other] { $n } Kanäle importiert
    }
subs-ya = Diese Kanäle waren schon in deinen Abos.
subs-csv-no = Ich finde dort keinen Kanal. Nimm die subscriptions.csv von Google Takeout.
subs-vacio = Du hast noch keine Abos. Importiere sie von YouTube oder abonniere auf der Seite eines Kanals.
subs-sin-novedades = Deine Kanäle haben gerade keine neuen Videos.
subs-nuevo = Neu
ir-canal = Zum Kanal
suscribirse = Abonnieren
suscrito = Abonniert
subs-no-leido = Die Datei konnte nicht gelesen werden.
canal-vacio = Hier ist noch nichts.
subs-fuera =
    Brota speichert bis zu 3.000 Kanäle: { $n ->
        [one] { $n } blieb draußen.
       *[other] { $n } blieben draußen.
    }
subs-ya-n = Schon vorhanden: { $n }.

## Listas propias y canales bloqueados (B5)
listas-titulo = Deine Listen
lista-nueva = Neue Liste
listas-ninguna = Du hast noch keine Listen. Tippe bei einem Video auf „Speichern“ und wähle „Neue Liste“.
lista-nombre-titulo = Name der Liste
lista-nombre-ej = Zum Beispiel: Musik zum Lernen
lista-crear = Erstellen
lista-creada = Liste „{ $texto }“ erstellt
lista-guardado = Gespeichert in „{ $texto }“
lista-quitado = Aus „{ $texto }“ entfernt
lista-borrar = Liste löschen
lista-borrar-otra = Noch einmal tippen zum Löschen
lista-no-existe = Diese Liste gibt es nicht mehr.
lista-vacia-ficha = Leere Liste. Füge Videos mit „Speichern“ hinzu.
guardar = Speichern
listo = Fertig
bloquear-canal = Kanal interessiert mich nicht
bloqueados-titulo = Kanäle, die dich nicht interessieren
desbloquear = Entsperren
ninguno = Keine.
ajustes-sin-shorts = Shorts in Listen ausblenden

## Pagina del canal y globo de novedades (B3b)
canal-videos = Videos
canal-directos = Live
canal-suscriptores = { $texto } Abonnenten
canal-404 = Dieser Kanal ist nicht mehr auf YouTube.
canal-quitar = Entfernen
canal-fallo = Ich konnte den Kanal nicht laden. Versuche es gleich noch einmal.
subs-novedades-aria =
    { $n ->
        [one] { $n } neues Video
       *[other] { $n } neue Videos
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = Beispielvideo
captura-canal = Beispielkanal
captura-descripcion = Eine Beispielbeschreibung des Kanals.\nSie bleibt höchstens zweizeilig.
