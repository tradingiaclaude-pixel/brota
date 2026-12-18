# Brota 1.0 - français (traduction de es.ftl ; mêmes clés et variables)
# $texto = donnée copiée telle quelle (dossier, version, erreur) ; $n = nombre.

## Menu latéral
nav-inicio = Accueil
nav-explorar = Explorer
nav-buscar = Rechercher
nav-biblioteca = Bibliothèque
nav-ajustes = Réglages
version-pie = Version { $texto }

## Erreur à l'ouverture des données
error-titulo = Impossible d'ouvrir tes données
error-sin-cambios = Je n'ai rien modifié. Tes données se trouvent dans : { $texto }

## Bienvenue
bienvenida-titulo = Qu'est-ce que tu aimes regarder ?
bienvenida-sub = Choisis 3 thèmes pour commencer
boton-empezar = Commencer

## Thèmes (le nom enregistré dans datos.json reste en espagnol ; seul ce qui s'affiche change)
tema-musica = Musique
tema-tecnologia = Technologie
tema-cocina = Cuisine
tema-ciencia = Sciences
tema-deportes = Sport
tema-viajes = Voyages
tema-noticias = Actualités
tema-videojuegos = Jeux vidéo
tema-cine = Cinéma
tema-naturaleza = Nature
tema-humor = Humour
tema-aprender = Apprendre

## Accueil et Rechercher
inicio-titulo = Accueil
inicio-vacio = Choisis des thèmes pour voir des vidéos ici.
seguir-viendo = Reprendre la lecture
seguir-sin-titulo = Vidéo sans titre
buscando = Recherche…
buscar-titulo = Rechercher
buscar-campo = Rechercher des vidéos
orden-relevancia = Pertinence
orden-recientes = Plus récentes
filtro-cualquiera = Toute durée
filtro-corto = Moins de 4 min
filtro-medio = 4 à 20 min
filtro-largo = Plus de 20 min
sin-resultados = Aucun résultat. Essaie un autre mot.

## Voir la vidéo
atras = Retour
ver-navegador = Voir dans le navigateur
reproductor-reproducir = Lire
reproductor-pausar = Mettre en pause
reproductor-atrasar = Reculer de 10 secondes
reproductor-adelantar = Avancer de 10 secondes
reproductor-progreso = Progression de la vidéo
reproductor-volumen = Volume sonore
reproductor-velocidad = Vitesse de lecture
reproductor-calidad = Qualité
reproductor-calidad-automatica = Automatique
reproductor-calidad-ahora = Automatique ({ $texto })
reproductor-calidad-no-hay = Cette vidéo ne propose pas cette qualité. Lecture en { $texto }.
reproductor-cargando = Chargement de la vidéo…
reproductor-error = Impossible de lire cette vidéo ici.
reproductor-reintentar = Réessayer
reproductor-sin-conexion = Pas de connexion. Vérifiez votre réseau et réessayez.
reproductor-abrir-youtube = Ouvrir sur YouTube
reproductor-av1-cpu = Cette vidéo utilise AV1 et votre appareil la décode sans l'aide de la carte graphique : elle peut consommer plus de batterie.
ajustes-calidad = Qualité par défaut
me-gusta = J'aime
ver-mas-tarde = À voir plus tard
comentarios-proximamente = Commentaires et Écoute : bientôt disponible
abierto-navegador = Ouvert dans ton navigateur.
error-navegador = Impossible d'ouvrir le navigateur : { $texto }

## Bibliothèque
biblioteca-titulo = Bibliothèque
historial = Historique
n-videos =
    { $n ->
        [one] { $n } vidéo
       *[other] { $n } vidéos
    }
lista-vacia = Rien ici pour l'instant.

## Réglages
ajustes-titulo = Réglages
ajustes-tiempo = Temps
limite-diario = Limite quotidienne
modo-noche = Mode nuit
ajustes-datos = Tes données
datos-carpeta = Brota garde tout sur ton ordinateur, dans : { $texto }
descargar-datos = Télécharger mes données
borrar-historial = Vider l'historique
borrar-confirmar = Effacer tout l'historique ? C'est irréversible.
si-borrar = Oui, effacer
cancelar = Annuler
ajustes-mas = Plus de réglages
idioma = Langue
idioma-auto = Automatique
idioma-sin-revisar = non relu
tu-algoritmo = Ton algorithme
iniciar-google = Se connecter avec Google
explorar-shorts = Shorts
mensajes-comunidades = Messages, Communautés et Mur
ajustes-pie = Brota { $texto }
proximamente = Bientôt

## Avis et erreurs
copia-guardada = Copie enregistrée dans : { $texto }
historial-borrado = Historique effacé. Une copie d'aujourd'hui se trouve dans le dossier « copias ».
err-carpeta = Impossible d'ouvrir le dossier des données : { $texto }
err-leer = Impossible de lire datos.json ({ $texto }). S'il était cassé, j'ai gardé une copie avec l'extension .roto.
err-otra-ventana = Une autre fenêtre de Brota a enregistré en même temps. Réessaie.
err-guardar = Impossible d'enregistrer : { $texto }
err-copiar = Impossible de copier tes données : { $texto }
err-ytdlp = Je ne trouve pas yt-dlp à côté de Brota ({ $texto }).
err-youtube = YouTube n'a pas répondu. Réessaie dans un instant.
err-respuesta = Je n'ai pas compris la réponse de yt-dlp.
exportar-subs = Exporter les abonnements (CSV)
subs-guardadas = Abonnements enregistrés dans : { $texto }
subs-ninguna = Tu n'as pas encore d'abonnements.
ajustes-acerca = À propos
acerca-slint = Brota utilise Slint pour son interface.
cerrar = Fermer

## Explorar
explorar-titulo = Explorer
cat-tendencias = Tendances
cat-musica = Musique
cat-videojuegos = Jeux vidéo
cat-noticias = Actualités
cat-deportes = Sport
cat-aprendizaje = Apprentissage
cat-ciencia = Science
cat-tecnologia = Technologie
cat-podcasts = Podcasts
cat-peliculas = Films
cat-comedia = Comédie
cat-cocina = Cuisine
cat-canarias = Canaries
quisiste-decir = Vouliez-vous dire
ajustes-sugerencias = Suggestions de recherche
ajustes-sugerencias-nota = Pendant que vous tapez, Brota demande des suggestions à YouTube et lui envoie ce que vous tapez (aussi pour « Vouliez-vous dire »). Désactivé, rien n’est envoyé.
nav-suscripciones = Abonnements
subs-titulo = Abonnements
subs-importar = Importer depuis YouTube
subs-ayuda = Pour récupérer vos abonnements : dans Google Takeout, choisissez seulement « YouTube » → « abonnements » et téléchargez subscriptions.csv. Collez ici son contenu ou le chemin du fichier.
subs-pega = Collez ici le contenu de votre subscriptions.csv ou le chemin du fichier
subs-hacer = Importer
subs-importadas =
    { $n ->
        [one] { $n } chaîne importée
       *[other] { $n } chaînes importées
    }
subs-ya = Ces chaînes étaient déjà dans vos abonnements.
subs-csv-no = Je ne trouve aucune chaîne ici. Utilisez le subscriptions.csv de Google Takeout.
subs-vacio = Vous n’avez pas encore d’abonnements. Importez-les depuis YouTube ou abonnez-vous depuis la page d’une chaîne.
subs-sin-novedades = Vos chaînes n’ont pas de nouvelles vidéos pour le moment.
subs-nuevo = Nouveau
ir-canal = Aller à la chaîne
suscribirse = S’abonner
suscrito = Abonné
subs-no-leido = Le fichier n’a pas pu être lu.
canal-vacio = Rien ici pour l'instant.
subs-fuera =
    Brota garde jusqu’à 3 000 chaînes : { $n ->
        [one] { $n } est restée de côté.
       *[other] { $n } sont restées de côté.
    }
subs-ya-n = Déjà présentes : { $n }.

## Listas propias y canales bloqueados (B5)
listas-titulo = Tes listes
lista-nueva = Nouvelle liste
listas-ninguna = Tu n'as pas encore de liste. Sur n'importe quelle vidéo, appuie sur « Enregistrer » et choisis « Nouvelle liste ».
lista-nombre-titulo = Nom de la liste
lista-nombre-ej = Par exemple : musique pour réviser
lista-crear = Créer
lista-creada = Liste « { $texto } » créée
lista-guardado = Enregistré dans « { $texto } »
lista-quitado = Retiré de « { $texto } »
lista-borrar = Supprimer la liste
lista-borrar-otra = Appuie encore pour la supprimer
lista-no-existe = Cette liste n'existe plus.
lista-vacia-ficha = Liste vide. Ajoute des vidéos avec « Enregistrer ».
guardar = Enregistrer
listo = Terminé
bloquear-canal = Cette chaîne ne m'intéresse pas
bloqueados-titulo = Chaînes qui ne t'intéressent pas
desbloquear = Débloquer
ninguno = Aucune.
ajustes-sin-shorts = Masquer les Shorts dans les listes

## Pagina del canal y globo de novedades (B3b)
canal-videos = Vidéos
canal-directos = Directs
canal-suscriptores = { $texto } abonnés
canal-404 = Cette chaîne n'est plus sur YouTube.
canal-quitar = Retirer
canal-fallo = Je n'ai pas pu charger la chaîne. Réessaie dans un instant.
subs-novedades-aria =
    { $n ->
        [one] { $n } nouvelle vidéo
       *[other] { $n } nouvelles vidéos
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = Vidéo d'exemple
captura-canal = Chaîne d'exemple
captura-descripcion = Une description d'exemple de la chaîne.\nElle reste sur deux lignes au maximum.
