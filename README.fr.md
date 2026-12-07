<p align="center"><img src="docs/img/portada.png" alt="Brota : YouTube avec un algorithme que vous voyez et modifiez"></p>

# Brota

[English](README.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota est une application pour Windows, macOS, Linux et Android (et pour iPhone et iPad si vous la compilez vous-même) qui permet de regarder des vidéos de YouTube, PeerTube et Internet Archive avec un algorithme que vous contrôlez. Elle propose aussi des stories, des messages et des groupes pour les personnes de votre réseau. Elle fonctionne sur votre propre ordinateur : vos goûts y sont calculés et enregistrés, pas sur un serveur. Brota n'envoie ni statistiques, ni rapports de plantage, ni données d'utilisation nulle part (voir [Confidentialité et données](#confidentialité-et-données)).

**[Télécharger Brota 3.4](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[Site web](https://tradingiaclaude-pixel.github.io/brota/)**

> L'interface est en espagnol, anglais, français, allemand, chinois et japonais. Elle suit la langue de votre système ; changez-la dans Réglages.

## Pourquoi

Les grandes plateformes décident de ce que vous regardez avec un algorithme que vous ne voyez pas, et elles sont payées pour votre temps. Dans Brota, l'algorithme est visible et c'est vous qui le réglez :

- Deux curseurs (« comme d'habitude ↔ découvrir », « le plus vu ↔ le plus récent ») modifient tout de suite votre accueil.
- « ¿Por qué veo esto? » (pourquoi je vois ceci ?) montre les vrais chiffres derrière chaque recommandation.
- Vous pouvez écrire des règles comme « Cette semaine, plus de cuisine » ou « Pas de football après 22 h ». Elles sont interprétées sur votre ordinateur, sans IA, et le texte n'en sort jamais. Pour l'instant, les règles doivent être écrites en espagnol.
- L'algorithme s'améliore tout seul (auto-amélioration récursive) : il apprend de chaque vidéo, de la part que vous en regardez et de votre Bibliothèque, et il affine aussi sa façon d'apprendre. Il n'applique que des poids qui prédisent mieux sur des données mises de côté, revient en arrière tout seul s'ils font moins bien ensuite, garde chaque version pour que vous puissiez y revenir et diffère sur chaque ordinateur ou téléphone. Vous pouvez désactiver l'algorithme, l'apprentissage ou l'amélioration automatique à tout moment dans Réglages.
- Un petit réseau de neurones (8 caractéristiques → jusqu'à 16 neurones → un score) apprend les combinaisons que les poids seuls ne voient pas ; il n'intervient que s'il prédit mieux et ajuste lui-même sa taille et sa vitesse d'apprentissage. Réglages montre comment votre algorithme grandit (sa courbe de justesse) et dessine le réseau avec chaque connexion. Avec votre permission, Brota peut aussi choisir les vidéos pour vous : un appui et il continue avec ce que votre algorithme juge le mieux.
- Vous pouvez fixer une limite quotidienne (« Por hoy, suficiente »), des pauses conscientes, un mode concentration et un profil enfant avec code PIN. Pas de séries ni d'astuces pour vous faire regarder plus.

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="Pourquoi vous voyez cette vidéo : les vrais chiffres d'une recommandation"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="Votre algorithme : interrupteurs de l'algorithme personnel, de l'apprentissage, de l'amélioration automatique, du réseau de neurones et du choix par Brota"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="Comment votre algorithme grandit : la courbe de justesse et le réseau de neurones avec chaque connexion"><br><em>Comment votre algorithme grandit (données d'exemple).</em></p>

## YouTube est facultatif

Brota trouve les vidéos dans trois sources, et vous choisissez lesquelles dans Réglages → « D’où viennent les vidéos » :

- **YouTube**, via [yt-dlp](https://github.com/yt-dlp/yt-dlp). Brota garde yt-dlp à jour tout seul : une fois par jour, il télécharge la nouvelle version depuis PyPI, vérifie son empreinte SHA-256 et l’utilise à la prochaine ouverture. Si cette version ne démarre pas, Brota revient à celle qu’il contient. Désactivez YouTube et Brota ne contacte ni YouTube ni Google.
- **[PeerTube](https://joinpeertube.org)**, un réseau vidéo libre et fédéré de milliers de serveurs indépendants, interrogé via [SepiaSearch](https://sepiasearch.org). Les vidéos pour adultes ne sont jamais affichées.
- **[Internet Archive](https://archive.org)**, uniquement les vidéos sous licence Creative Commons ou du domaine public.

Votre algorithme fonctionne de la même façon pour toutes : l’accueil les mélange et chaque vignette indique sa provenance. Les vidéos de PeerTube et d’Internet Archive se lisent dans leur propre lecteur, sans publicité, et leur page affiche l’auteur et la licence.

**Votre propre réseau de chaînes.** Rendez votre chaîne Brota publique et toute personne qui a l’adresse de votre Brota pourra la suivre depuis le sien (Chaînes Brota → Autres Brota). Aucun serveur au milieu : un Brota parle à l’autre.

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="D’où viennent les vidéos : YouTube, PeerTube et Internet Archive, chacun avec son interrupteur"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="L’accueil avec YouTube désactivé : des vidéos de PeerTube et d’Internet Archive"></p>

## Ce que fait Brota

- Accueil, recherche (aussi à la voix), abonnements, Shorts, listes et « Seguir viendo » (reprendre la lecture).
- Saute les passages sponsorisés grâce aux données de la communauté [SponsorBlock](https://sponsor.ajay.app).
- Stories de vos chaînes.
- Messages et groupes avec photos et notes vocales pour toute personne de votre réseau local. Un prénom suffit : ni compte ni numéro de téléphone. Chiffrés de bout en bout.
- Communautés, comme sur WhatsApp : plusieurs groupes sous un même nom, avec un groupe d'Annonces où seuls les administrateurs écrivent.
- Votre propre chaîne, comme sur YouTube : mettez en ligne des MP4, MOV, M4V, WebM, MKV ou OGV tels quels, et des AVI, WMV, FLV, MPEG, 3GP ou TS convertis en MP4 avec FFmpeg (s'il est installé). Les personnes de votre Brota s'abonnent et regardent, sans publicité.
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
- Si vous désactivez YouTube dans Réglages, Brota ne contacte ni YouTube ni Google.
- Les messages, les photos et les notes vocales sont chiffrés de bout en bout : la personne qui fait tourner le Brota que vous utilisez voit qui écrit à qui et quand, mais pas ce que vous dites. La clé reste sur votre appareil ; gardez-en une copie protégée par mot de passe dans Messages. Les messages d'avant la 3.1 restent non chiffrés.

## Confidentialité et données

Brota n'a pas de télémétrie : il n'envoie ni statistiques d'utilisation, ni rapports de plantage, ni mesures d'audience à aucun serveur, pas même à son auteur. Vos goûts sont calculés et enregistrés sur votre ordinateur. Ce que vous cherchez et regardez arrive bien à YouTube, sans votre compte.

Une seule chose est enregistrée, et seulement sur un Brota utilisé par d'autres personnes :

| Quoi | Quand | Pourquoi | Base légale | Durée |
|---|---|---|---|---|
| Journal d'audit : date, événement (début et fin de session, échec de connexion, ouverture du panneau d'administration), votre identifiant Brota et votre réseau tronqué (par exemple 203.0.113.0) | Quand vous avez un profil sur un Brota qui sert d'hôte | Sécurité et modération | Intérêt légitime (art. 6.1.f du RGPD) | 90 jours, uniquement sur l'ordinateur hôte |

Jamais enregistré : les vidéos que vous regardez, ce que vous cherchez, le contenu de vos messages, votre adresse IP complète, votre nom ou votre e-mail.

**Comment c'est protégé.** Chaque ligne du journal d'audit est signée (HMAC-SHA256) et chaînée à la précédente : une ligne modifiée ou supprimée est détectée. Pour vérifier un jour : `python server.py verificar AAAA-MM-JJ`. La clé de signature ne quitte jamais l'ordinateur, et tout est effacé automatiquement au bout de 90 jours.

**Qui est responsable.** La personne qui héberge un Brota utilisé par d'autres est responsable du traitement de son journal d'audit et doit indiquer comment la contacter. On peut lui demander l'accès, la rectification, l'effacement, l'opposition ou la portabilité, et porter plainte auprès de l'autorité de protection des données (en Espagne, l'AEPD sur aepd.es).

**Demandes des autorités.** Les données ne sont remises que sur demande valable d'une autorité compétente, uniquement celles qui existent et le moins possible. Quand la loi le permet, la personne concernée est prévenue, et chaque remise est consignée dans le journal d'audit avec `python server.py entrega "autorité et référence"`.

Cadre légal : règlement (UE) 2016/679 (RGPD), loi organique espagnole 3/2018 (LOPDGDD) et loi 34/2002 (LSSI). Cette section décrit le fonctionnement du code ; ce n'est pas un conseil juridique.

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="Drapeau des Canaries"> Fait à Grande Canarie</p>

## Licence

[MIT](LICENSE)
