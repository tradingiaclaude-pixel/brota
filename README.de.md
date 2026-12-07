<p align="center"><img src="docs/img/portada.png" alt="Brota: YouTube mit einem Algorithmus, den du siehst und änderst"></p>

# Brota

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota ist eine App für Windows, macOS, Linux und Android (und für iPhone und iPad, wenn du sie selbst baust), mit der du Videos von YouTube, PeerTube und dem Internet Archive mit einem Algorithmus schaust, den du selbst steuerst. Dazu gibt es Storys, Nachrichten und Gruppen für die Leute in deinem Netzwerk. Brota läuft auf deinem eigenen Computer: Deine Vorlieben werden dort berechnet und gespeichert, nicht auf einem Server. Brota sendet keine Statistiken, Absturzberichte oder Nutzungsdaten irgendwohin (siehe [Datenschutz und Daten](#datenschutz-und-daten)).

**[Brota 3.4 herunterladen](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[Website](https://tradingiaclaude-pixel.github.io/brota/)**

> Die Oberfläche gibt es auf Spanisch, Englisch, Französisch, Deutsch, Chinesisch und Japanisch. Sie folgt der Sprache deines Systems; ändern kannst du sie in den Einstellungen.

## Warum

Große Plattformen entscheiden mit einem Algorithmus, den du nicht siehst, was du schaust, und sie verdienen an deiner Zeit. In Brota ist der Algorithmus sichtbar, und du stellst ihn ein:

- Zwei Regler („das Übliche ↔ Neues entdecken“, „am meisten gesehen ↔ am neuesten“) ändern deine Startseite sofort.
- „¿Por qué veo esto?“ (Warum sehe ich das?) zeigt die echten Zahlen hinter jeder Empfehlung.
- Du kannst Regeln schreiben wie „Diese Woche mehr Kochen“ oder „Kein Fußball nach 22 Uhr“. Sie werden lokal ausgewertet, ohne KI, und der Text verlässt nie deinen Computer. Vorerst müssen die Regeln auf Spanisch geschrieben werden.
- Der Algorithmus verbessert sich selbst (rekursive Selbstverbesserung): Er lernt aus jedem Video, aus dem, wie viel du davon ansiehst, und aus deiner Mediathek, und er verfeinert auch seine Art zu lernen. Er übernimmt nur Gewichte, die an zurückgehaltenen Daten besser treffen, macht sie von selbst rückgängig, wenn sie danach schlechter sind, behält jede Version, damit du zurückkannst, und ist auf jedem Computer oder Handy anders. Du kannst den Algorithmus, das Lernen oder die automatische Verbesserung jederzeit in den Einstellungen ausschalten.
- Ein kleines neuronales Netz (8 Merkmale → bis zu 16 Neuronen → eine Punktzahl) lernt Kombinationen, die einzelne Gewichte nicht sehen; es greift nur ein, wenn es besser trifft, und stellt Größe und Lerntempo selbst ein. In den Einstellungen siehst du, wie dein Algorithmus wächst (seine Trefferkurve), und das Netz mit jeder Verbindung. Mit deiner Erlaubnis kann Brota auch die Videos für dich auswählen: einmal tippen, und es spielt weiter, was dein Algorithmus für am besten hält.
- Du kannst ein Tageslimit setzen („Por hoy, suficiente“), achtsame Pausen, einen Fokusmodus und ein Kinderprofil mit PIN. Keine Serien und keine Tricks, damit du länger schaust.

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="Warum du dieses Video siehst: die echten Zahlen hinter einer Empfehlung"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="Dein Algorithmus: Schalter für den persönlichen Algorithmus, das Lernen, die automatische Verbesserung, das neuronale Netz und die Auswahl durch Brota"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="Wie dein Algorithmus wächst: die Trefferkurve und das neuronale Netz mit jeder Verbindung"><br><em>Wie dein Algorithmus wächst (Beispieldaten).</em></p>

## YouTube ist optional

Brota holt Videos aus drei Quellen, und du wählst in Einstellungen → „Woher die Videos kommen“, welche:

- **YouTube**, über [yt-dlp](https://github.com/yt-dlp/yt-dlp). Brota hält yt-dlp selbst aktuell: Einmal am Tag lädt es die neue Version von PyPI, prüft ihren SHA-256-Fingerabdruck und nutzt sie beim nächsten Start. Startet diese Version nicht, kehrt Brota zur mitgelieferten zurück. Schaltest du YouTube aus, kontaktiert Brota weder YouTube noch Google.
- **[PeerTube](https://joinpeertube.org)**, ein freies, föderiertes Videonetz mit Tausenden unabhängigen Servern, durchsucht mit [SepiaSearch](https://sepiasearch.org). Videos für Erwachsene werden nie angezeigt.
- **[Internet Archive](https://archive.org)**, nur Videos unter Creative-Commons-Lizenz oder gemeinfreie.

Dein Algorithmus funktioniert bei allen gleich: Die Startseite mischt sie, und jede Karte zeigt, woher sie kommt. Videos von PeerTube und dem Internet Archive laufen in ihrem eigenen Player, ohne Werbung, und ihre Seite zeigt Urheber und Lizenz.

**Dein eigenes Kanal-Netz.** Mach deinen Brota-Kanal öffentlich, dann kann ihm jeder mit der Adresse deines Brota von seinem eigenen aus folgen (Brota-Kanäle → Andere Brotas). Kein Server dazwischen: Ein Brota spricht mit dem anderen.

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="Woher die Videos kommen: YouTube, PeerTube und Internet Archive, jeweils mit eigenem Schalter"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="Startseite mit ausgeschaltetem YouTube: Videos von PeerTube und dem Internet Archive"></p>

## Was Brota kann

- Startseite, Suche (auch per Sprache), Abos, Shorts, Playlists und „Seguir viendo“ (weiterschauen).
- Überspringt Sponsorenabschnitte mit den Community-Daten von [SponsorBlock](https://sponsor.ajay.app).
- Storys deiner Kanäle.
- Nachrichten und Gruppen mit Fotos und Sprachnachrichten für alle in deinem lokalen Netzwerk. Ein Name reicht: kein Konto, keine Telefonnummer. Ende-zu-Ende-verschlüsselt.
- Communitys wie bei WhatsApp: mehrere Gruppen unter einem Namen, mit einer Gruppe „Ankündigungen“, in der nur Admins schreiben.
- Dein eigener Kanal wie bei YouTube: Lade MP4, MOV, M4V, WebM, MKV oder OGV direkt hoch und AVI, WMV, FLV, MPEG, 3GP oder TS, die mit FFmpeg (falls installiert) in MP4 umgewandelt werden. Die Leute in deinem Brota abonnieren und schauen zu, ohne Werbung.
- Den Algorithmus einer anderen Person eine Woche lang ausprobieren. Er wird als signierte Karte mit Gewichten, Reglern, Themen und Regeln geteilt, nie mit dem Verlauf.
- Einen Kanal in einen Kurs verwandeln: Brota ordnet die Videos eines Kanals von einfach bis fortgeschritten und stellt dir nach jedem eine Frage.
- Optional „Mit Google anmelden“, wenn du deine eigene Google-Client-ID in `config.json` einträgst.

| Nachrichten | Gruppen | Tageslimit |
|---|---|---|
| ![Chat](docs/img/chat.jpg) | ![Gruppe](docs/img/grupo.jpg) | ![Limit](docs/img/limite.jpg) |

## So funktioniert es

![](docs/arquitectura.svg)

Brotas Architektur: Alles läuft auf deinem Computer; der einzige Engpass sind die Aufrufe an YouTube (je 1,5 bis 3,5 s). Details für Entwickler, mit Messungen: [englische README](README.md#how-it-works-for-developers).

- `server.py`: ein lokaler Server in einer einzigen Datei, der nur die Python-Standardbibliothek und [yt-dlp](https://github.com/yt-dlp/yt-dlp) nutzt. Er holt Videos, Suchergebnisse und Kanäle ohne API-Schlüssel von YouTube und liefert die App aus.
- `index.html`: die ganze Oberfläche in einer Datei.
- `app.py`: öffnet Brota in einem eigenen Fenster mit [pywebview](https://pywebview.flowrl.com) (WebView2 unter Windows, WebKit unter macOS). Unter Windows installiert sich `Brota.exe` beim Start außerhalb seines Installationsordners nach `%LOCALAPPDATA%\Programs\Brota`, und `Brota.exe --desinstalar` entfernt es und behält deine Daten. Unter Linux öffnet sich Brota im Browser, wenn kein Fenster-Toolkit vorhanden ist.
- Deine Daten liegen unter Windows in `%APPDATA%\Brota`, unter macOS in `~/Library/Application Support/Brota` und unter Linux in `~/.local/share/Brota`.

## Starten

Du brauchst Python 3.10 oder neuer. Unter Windows 10 oder 11 (WebView2 ist in Windows 11 enthalten):

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Öffne dann http://localhost:8090. Nimm `localhost`, nicht `127.0.0.1`: Auf `127.0.0.1` blockiert YouTube manche eingebetteten Videos.

Unter macOS oder Linux:

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

Um die Windows-App zu bauen (`dist\Brota.exe`, eine einzige Datei, die sich selbst installiert und aktualisiert), starte `construir.bat`. Der Workflow [Compilar Brota](.github/workflows/compilar.yml) baut Brota für Windows, macOS und Linux auf den Rechnern von GitHub: Starte ihn im Tab „Actions“ oder pushe einen Tag `v*`, und lade die Programme aus dem Lauf herunter. Die macOS-App ist nicht signiert: Öffne sie beim ersten Mal mit Rechtsklick → Öffnen.

### Smartphones und Tablets

- **Android (Smartphones und Tablets):** Der Workflow [Compilar Brota](.github/workflows/compilar.yml) baut auch `Brota-Android.apk`. Sie startet Brotas eigenen Server auf dem Gerät selbst und funktioniert daher ohne deinen Computer. Öffne die APK auf dem Gerät, um sie zu installieren (erlaube Apps aus dieser Quelle). Es ist eine Debug-Version, und Google Play nimmt Apps wie Brota nicht an.
- **iPhone und iPad:** Der Workflow baut die App für den iOS-Simulator und liefert das Xcode-Projekt (`Brota-iOS-Xcode.zip`). Um sie auf deinem iPhone oder iPad zu installieren, brauchst du einen Mac mit Xcode und ein Apple-Konto zum Signieren. Der App Store nimmt Apps wie Brota nicht an.
- **Ohne etwas zu installieren:** Schalte auf deinem Computer Ajustes → „Brota en el navegador“ ein, öffne die angezeigte Adresse in Safari oder Chrome auf dem Smartphone oder Tablet und wähle „Zum Home-Bildschirm“.

Andere Geräte in deinem Netzwerk können Brota im Browser öffnen, wenn du das unter Ajustes → „Brota en el navegador“ einschaltest. Sie kommen als Gäste: Ihre Vorlieben bleiben in ihrem Browser, nie in deinem.

## Gut zu wissen

- Brota hat nichts mit YouTube oder Google zu tun. Es liest öffentliche YouTube-Seiten mit yt-dlp. Du bist dafür verantwortlich, es im Einklang mit den Nutzungsbedingungen von YouTube und den Gesetzen deines Landes zu verwenden.
- Suchanfragen erreichen YouTube trotzdem, nur ohne dein Konto.
- Wenn du YouTube in den Einstellungen ausschaltest, kontaktiert Brota weder YouTube noch Google.
- Nachrichten, Fotos und Sprachnachrichten sind Ende-zu-Ende-verschlüsselt: Wer das Brota betreibt, das du nutzt, sieht, wer wem wann schreibt, aber nicht, was du schreibst. Der Schlüssel bleibt auf deinem Gerät; speichere unter Nachrichten eine passwortgeschützte Kopie. Nachrichten von vor 3.1 bleiben unverschlüsselt.

## Datenschutz und Daten

Brota hat keine Telemetrie: Es sendet keine Nutzungsstatistiken, Absturzberichte oder Analysedaten an einen Server, auch nicht an seinen Autor. Deine Vorlieben werden auf deinem Computer berechnet und gespeichert. Was du suchst und ansiehst, erreicht YouTube, aber ohne dein Konto.

Nur eine Sache wird aufgezeichnet, und nur auf einem Brota, das andere Menschen nutzen:

| Was | Wann | Wozu | Rechtsgrundlage | Wie lange |
|---|---|---|---|---|
| Audit-Protokoll: Datum, Ereignis (Sitzungsbeginn und -ende, fehlgeschlagene Anmeldung, Öffnen des Admin-Panels), deine Brota-ID und dein gekürztes Netzwerk (zum Beispiel 203.0.113.0) | Wenn du ein Profil auf einem Brota hast, das als Host dient | Sicherheit und Moderation | Berechtigtes Interesse (Art. 6 Abs. 1 lit. f DSGVO) | 90 Tage, nur auf dem Host-Computer |

Nie aufgezeichnet: die Videos, die du ansiehst, was du suchst, der Inhalt deiner Nachrichten, deine vollständige IP-Adresse, dein Name oder deine E-Mail.

**Wie es geschützt ist.** Jede Zeile des Audit-Protokolls ist signiert (HMAC-SHA256) und mit der vorherigen verkettet, sodass eine geänderte oder gelöschte Zeile auffällt. Einen Tag prüfen: `python server.py verificar JJJJ-MM-TT`. Der Signaturschlüssel verlässt nie den Computer, und alles wird nach 90 Tagen automatisch gelöscht.

**Wer verantwortlich ist.** Wer ein Brota betreibt, das andere Menschen nutzen, ist für dessen Audit-Protokoll verantwortlich und muss angeben, wie man ihn erreicht. Man kann Auskunft, Berichtigung, Löschung, Widerspruch oder Datenübertragbarkeit verlangen und sich bei der Datenschutzbehörde beschweren (in Spanien bei der AEPD, aepd.es).

**Anfragen von Behörden.** Daten werden nur auf eine gültige Anfrage einer zuständigen Behörde herausgegeben, nur was vorhanden ist und so wenig wie möglich. Wo das Gesetz es erlaubt, wird die betroffene Person informiert, und jede Herausgabe wird im Audit-Protokoll mit `python server.py entrega "Behörde und Aktenzeichen"` festgehalten.

Rechtsrahmen: Verordnung (EU) 2016/679 (DSGVO), spanisches Organgesetz 3/2018 (LOPDGDD) und Gesetz 34/2002 (LSSI). Dieser Abschnitt beschreibt, wie der Code funktioniert; er ist keine Rechtsberatung.

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="Flagge der Kanarischen Inseln"> Gemacht auf Gran Canaria</p>

## Lizenz

[MIT](LICENSE)
