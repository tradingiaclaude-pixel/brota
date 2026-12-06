<p align="center"><img src="logo.svg" width="96" alt="Logo de Brota"></p>

# Brota

[English](README.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota est une application pour Windows, macOS, Linux et Android (et pour iPhone et iPad si vous la compilez vous-même) qui permet de regarder YouTube avec un algorithme que vous contrôlez. Elle propose aussi des stories, des messages et des groupes pour les personnes de votre réseau. Elle fonctionne sur votre propre ordinateur : vos goûts y sont calculés et enregistrés, pas sur un serveur. La seule chose qui peut en sortir, ce sont des statistiques d'utilisation facultatives (voir [Confidentialité et données](#confidentialité-et-données)).

> L'interface est en espagnol, anglais, français, allemand, chinois et japonais. Elle suit la langue de votre système ; changez-la dans Réglages.

![Écran d'accueil : choisissez au moins trois thèmes](docs/img/bienvenida.jpg)

## Pourquoi

Les grandes plateformes décident de ce que vous regardez avec un algorithme que vous ne voyez pas, et elles sont payées pour votre temps. Dans Brota, l'algorithme est visible et c'est vous qui le réglez :

- Deux curseurs (« comme d'habitude ↔ découvrir », « le plus vu ↔ le plus récent ») modifient tout de suite votre accueil.
- « ¿Por qué veo esto? » (pourquoi je vois ceci ?) montre les vrais chiffres derrière chaque recommandation.
- Vous pouvez écrire des règles comme « Cette semaine, plus de cuisine » ou « Pas de football après 22 h ». Elles sont interprétées sur votre ordinateur, sans IA, et le texte n'en sort jamais. Pour l'instant, les règles doivent être écrites en espagnol.
- Quand Brota apprend de meilleurs poids, il les teste sur des données mises de côté et vous montre ce qui changerait. Rien ne change tant que vous n'acceptez pas.
- Vous pouvez fixer une limite quotidienne (« Por hoy, suficiente »), des pauses conscientes, un mode concentration et un profil enfant avec code PIN. Pas de séries ni d'astuces pour vous faire regarder plus.

![Votre algorithme : deux curseurs](docs/img/settings.jpg)

## Ce que fait Brota

- Accueil, recherche (aussi à la voix), abonnements, Shorts, listes et « Seguir viendo » (reprendre la lecture).
- Saute les passages sponsorisés grâce aux données de la communauté [SponsorBlock](https://sponsor.ajay.app).
- Stories de vos chaînes.
- Messages et groupes avec photos et notes vocales pour toute personne de votre réseau local. Un prénom suffit : ni compte ni numéro de téléphone.
- Essayer l'algorithme de quelqu'un d'autre pendant une semaine. Il se partage sous forme de carte signée avec les poids, les curseurs, les thèmes et les règles, jamais l'historique.
- Transformer une chaîne en cours : Brota classe les vidéos d'une chaîne du plus simple au plus avancé et vous pose une question après chacune.
- « Se connecter avec Google », facultatif, si vous ajoutez votre propre identifiant client Google dans `config.json`.

| Messages | Groupes | Limite quotidienne |
|---|---|---|
| ![Chat](docs/img/chat.jpg) | ![Groupe](docs/img/grupo.jpg) | ![Limite](docs/img/limite.jpg) |

## Comment ça marche

![](docs/arquitectura.svg)

Architecture de Brota : tout tourne sur votre ordinateur ; le seul goulot d'étranglement, ce sont les appels à YouTube (1,5 à 3,5 s chacun). Détails pour les développeurs, mesures comprises : [README en anglais](README.md#how-it-works-for-developers).

- `server.py` : un serveur local en un seul fichier qui n'utilise que la bibliothèque standard de Python et [yt-dlp](https://github.com/yt-dlp/yt-dlp). Il récupère vidéos, recherches et chaînes sur YouTube sans clé d'API et sert l'application.
- `index.html` : toute l'interface dans un seul fichier.
- `app.py` : ouvre Brota dans sa propre fenêtre avec [pywebview](https://pywebview.flowrl.com) (WebView2 sous Windows, WebKit sous macOS). Sous Windows, lancer `Brota.exe` hors de son dossier d'installation l'installe dans `%LOCALAPPDATA%\Programs\Brota`, et `Brota.exe --desinstalar` le désinstalle en gardant vos données. Sous Linux, s'il n'y a pas de quoi dessiner la fenêtre, Brota s'ouvre dans votre navigateur.
- Vos données se trouvent dans `%APPDATA%\Brota` sous Windows, `~/Library/Application Support/Brota` sous macOS et `~/.local/share/Brota` sous Linux.

## Le lancer

Il faut Python 3.10 ou plus récent. Sous Windows 10 ou 11 (WebView2 est inclus dans Windows 11) :

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Ouvrez ensuite http://localhost:8090. Utilisez `localhost` et non `127.0.0.1` : sur `127.0.0.1`, YouTube bloque certaines vidéos intégrées.

Sous macOS ou Linux :

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

Pour créer l'application Windows (`dist\Brota.exe`, un seul fichier qui s'installe et se met à jour tout seul), lancez `construir.bat`. Le workflow [Compilar Brota](.github/workflows/compilar.yml) compile Brota pour Windows, macOS et Linux sur les machines de GitHub : lancez-le depuis l'onglet Actions, ou poussez une étiquette `v*`, puis téléchargez les programmes de l'exécution. L'application macOS n'est pas signée : la première fois, ouvrez-la avec clic droit → Ouvrir.

### Téléphones et tablettes

- **Android (téléphones et tablettes) :** le workflow [Compilar Brota](.github/workflows/compilar.yml) crée aussi `Brota-Android.apk`. Il lance le serveur de Brota dans le téléphone lui-même, donc il fonctionne sans votre ordinateur. Ouvrez l'APK sur le téléphone pour l'installer (autorisez l'installation depuis cette source). C'est une version de débogage, et Google Play n'accepte pas les applications comme Brota.
- **iPhone et iPad :** le workflow compile l'application pour le simulateur iOS et fournit le projet Xcode (`Brota-iOS-Xcode.zip`). Pour l'installer sur votre iPhone ou iPad, il faut un Mac avec Xcode et un compte Apple pour la signer. L'App Store n'accepte pas les applications comme Brota.
- **Sans rien installer :** activez Ajustes → « Brota en el navegador » sur votre ordinateur, ouvrez l'adresse affichée dans Safari ou Chrome sur le téléphone ou la tablette, puis « Ajouter à l'écran d'accueil ».

Les autres appareils de votre réseau peuvent ouvrir Brota dans leur navigateur si vous l'activez dans Ajustes → « Brota en el navegador ». Ils entrent comme invités : leurs goûts restent dans leur navigateur, jamais dans le vôtre.

## Bon à savoir

- Brota n'est pas lié à YouTube ni à Google. Il lit les pages publiques de YouTube avec yt-dlp. Vous êtes responsable de l'utiliser conformément aux conditions d'utilisation de YouTube et aux lois de votre pays.
- Les recherches arrivent quand même à YouTube, sans votre compte.
- Les messages sont enregistrés sans chiffrement sur l'ordinateur où tourne Brota. La personne qui administre cet ordinateur peut les lire.

## Confidentialité et données

Le code de ce dépôt n'envoie rien à aucun serveur par défaut. Deux choses sont enregistrées, et les deux sont expliquées ici.

| Quoi | Quand | Pourquoi | Base légale | Durée |
|---|---|---|---|---|
| Statistiques d'utilisation : un identifiant aléatoire qui change chaque mois, la version de Brota, le système d'exploitation et un signal toutes les 5 minutes. Le serveur ajoute votre pays, déduit de votre IP, et une empreinte de l'IP qui change chaque jour et ne peut pas être inversée. L'IP elle-même n'est jamais enregistrée | Seulement si Brota a un serveur de statistiques (`TELEMETRIA_URL` dans `server.py`, ou `telemetria_url` dans `config.json`) et que vous dites oui. Brota pose la question une seule fois, avec deux boutons identiques ; vous pouvez changer d'avis dans « Tus datos ». Jamais dans le profil enfant | Compter combien de personnes utilisent Brota en même temps et depuis quels pays | Votre consentement (art. 6.1.a du RGPD ; art. 22.2 de la LSSI espagnole) | 90 jours |
| Rapport de plantage : type d'erreur, et fichier, ligne et fonction du code de Brota | Seulement avec les statistiques activées | Corriger les bugs | Votre consentement | 90 jours |
| Journal d'audit : date, événement (début et fin de session, connexion échouée, ouverture du panneau d'administration), votre identifiant Brota et votre réseau tronqué (par exemple 203.0.113.0) | Si vous avez un profil sur un Brota qui sert d'hôte | Sécurité et modération | Intérêt légitime (art. 6.1.f du RGPD) | 90 jours, uniquement sur l'ordinateur hôte |

Jamais enregistré : les vidéos que vous regardez, vos recherches, le contenu de vos messages, votre adresse IP complète, votre nom ou votre e-mail. Les rapports de plantage n'incluent jamais le message d'erreur, qui peut contenir des titres, des liens ou des chemins de fichiers.

**Comment c'est protégé.**

- Les statistiques ne sont envoyées qu'en HTTPS. Le serveur de statistiques (Brota Server, que l'auteur fait tourner en privé) n'enregistre aucune adresse IP et ne garde que les champs ci-dessus, tronqués. À l'arrivée, l'IP sert à deux choses puis est jetée : le pays, et une empreinte HMAC-SHA256 calculée avec un secret qui change chaque jour et ne vit qu'en mémoire. Un simple hachage d'IP peut être inversé en essayant toutes les adresses ; une fois le secret du jour disparu, celle-ci ne le peut plus, même par la personne qui gère le serveur. Pays : [IP Geolocation by DB-IP](https://db-ip.com) (CC BY 4.0), ou l'en-tête de pays de Cloudflare.
- Chaque ligne du journal d'audit est signée (HMAC-SHA256) et chaînée à la précédente : une ligne modifiée ou supprimée est détectée. Pour vérifier un jour : `python server.py verificar AAAA-MM-JJ`. La clé de signature ne quitte jamais l'ordinateur.
- Les statistiques ne peuvent être lues qu'avec une clé secrète détenue par la personne qui gère le serveur. Son Brota les affiche sous forme de chiffres et d'une carte du monde par pays, jamais comme des personnes ni des positions exactes.
- Tout est supprimé automatiquement au bout de 90 jours. Désactiver les statistiques supprime votre identifiant.

**Aux États-Unis** (y compris le CCPA/CPRA californien) : cette section tient lieu d'avis au moment de la collecte. Les données ne sont ni vendues ni partagées à des fins publicitaires, et vous pouvez refuser à tout moment en désactivant les statistiques.

**Qui est responsable.** La personne qui met en place un serveur de statistiques, ou qui héberge un Brota utilisé par d'autres, est responsable de ces données et doit indiquer comment la contacter. Vous pouvez lui demander l'accès, la rectification, l'effacement, l'opposition ou la portabilité, et porter plainte auprès de votre autorité de protection des données (en France, la CNIL ; en Espagne, l'AEPD).

**Demandes des autorités.** Les données ne sont remises qu'en réponse à une demande valable d'une autorité compétente, uniquement celles qui existent et le moins possible. Quand la loi le permet, la personne concernée est prévenue, et chaque remise est consignée dans le journal d'audit avec `python server.py entrega "autorité et référence"`.

Cadre légal : règlement (UE) 2016/679 (RGPD), loi organique espagnole 3/2018 (LOPDGDD) et loi 34/2002 (LSSI). Cette section décrit le fonctionnement du code ; ce n'est pas un conseil juridique.

## Licence

[MIT](LICENSE)
