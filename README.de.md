<p align="center"><img src="logo.svg" width="96" alt="Brota-Logo"></p>

# Brota

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota ist eine App für Windows, macOS, Linux und Android (und für iPhone und iPad, wenn du sie selbst baust), mit der du YouTube mit einem Algorithmus schaust, den du selbst steuerst. Dazu gibt es Storys, Nachrichten und Gruppen für die Leute in deinem Netzwerk. Brota läuft auf deinem eigenen Computer: Deine Vorlieben werden dort berechnet und gespeichert, nicht auf einem Server. Das Einzige, was ihn verlassen kann, sind freiwillige Nutzungsstatistiken (siehe [Datenschutz und Daten](#datenschutz-und-daten)).

> Die Oberfläche gibt es auf Spanisch, Englisch, Französisch, Deutsch, Chinesisch und Japanisch. Sie folgt der Sprache deines Systems; ändern kannst du sie in den Einstellungen.

![Startbildschirm: wähle mindestens drei Themen](docs/img/bienvenida.jpg)

## Warum

Große Plattformen entscheiden mit einem Algorithmus, den du nicht siehst, was du schaust, und sie verdienen an deiner Zeit. In Brota ist der Algorithmus sichtbar, und du stellst ihn ein:

- Zwei Regler („das Übliche ↔ Neues entdecken“, „am meisten gesehen ↔ am neuesten“) ändern deine Startseite sofort.
- „¿Por qué veo esto?“ (Warum sehe ich das?) zeigt die echten Zahlen hinter jeder Empfehlung.
- Du kannst Regeln schreiben wie „Diese Woche mehr Kochen“ oder „Kein Fußball nach 22 Uhr“. Sie werden lokal ausgewertet, ohne KI, und der Text verlässt nie deinen Computer. Vorerst müssen die Regeln auf Spanisch geschrieben werden.
- Wenn Brota bessere Gewichte lernt, testet er sie an zurückgehaltenen Daten und zeigt dir, was sich ändern würde. Nichts ändert sich, bis du zustimmst.
- Du kannst ein Tageslimit setzen („Por hoy, suficiente“), achtsame Pausen, einen Fokusmodus und ein Kinderprofil mit PIN. Keine Serien und keine Tricks, damit du länger schaust.

![Dein Algorithmus: zwei Regler](docs/img/settings.jpg)

## Was Brota kann

- Startseite, Suche (auch per Sprache), Abos, Shorts, Playlists und „Seguir viendo“ (weiterschauen).
- Überspringt Sponsorenabschnitte mit den Community-Daten von [SponsorBlock](https://sponsor.ajay.app).
- Storys deiner Kanäle.
- Nachrichten und Gruppen mit Fotos und Sprachnachrichten für alle in deinem lokalen Netzwerk. Ein Name reicht: kein Konto, keine Telefonnummer.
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
- Nachrichten werden unverschlüsselt auf dem Computer gespeichert, auf dem Brota läuft. Wer diesen Computer verwaltet, kann sie lesen.

## Datenschutz und Daten

Der Code in diesem Repository sendet standardmäßig nichts an irgendeinen Server. Zwei Dinge werden erfasst, und beide werden hier erklärt.

| Was | Wann | Wozu | Rechtsgrundlage | Wie lange |
|---|---|---|---|---|
| Nutzungsstatistik: eine zufällige ID, die sich jeden Monat ändert, die Brota-Version, das Betriebssystem und ein Lebenszeichen alle 5 Minuten. Der Server ergänzt dein Land, ermittelt aus deiner IP, und einen Fingerabdruck der IP, der sich jeden Tag ändert und nicht umkehrbar ist. Die IP selbst wird nie gespeichert | Nur wenn Brota einen Statistikserver hat (`TELEMETRIA_URL` in `server.py` oder `telemetria_url` in `config.json`) und du zustimmst. Brota fragt einmal, mit zwei gleichwertigen Knöpfen, und nie wieder; ändern kannst du es unter „Tus datos“. Im Kinderprofil wird nie gefragt | Zählen, wie viele Menschen Brota gleichzeitig nutzen und aus welchen Ländern | Deine Einwilligung (Art. 6 Abs. 1 lit. a DSGVO; Art. 22.2 des spanischen LSSI) | 90 Tage |
| Absturzbericht: Fehlertyp sowie Datei, Zeile und Funktion im Code von Brota | Nur mit eingeschalteter Statistik | Fehler beheben | Deine Einwilligung | 90 Tage |
| Audit-Protokoll: Datum, Ereignis (Sitzungsbeginn und -ende, fehlgeschlagene Anmeldung, Öffnen des Admin-Panels), deine Brota-ID und dein gekürztes Netzwerk (zum Beispiel 203.0.113.0) | Wenn du ein Profil auf einem Brota hast, der als Host dient | Sicherheit und Moderation | Berechtigtes Interesse (Art. 6 Abs. 1 lit. f DSGVO) | 90 Tage, nur auf dem Host-Computer |

Nie erfasst: die Videos, die du schaust, wonach du suchst, der Inhalt deiner Nachrichten, deine vollständige IP-Adresse, dein Name oder deine E-Mail. Absturzberichte enthalten nie die Fehlermeldung, weil sie Titel, Links oder Dateipfade enthalten kann.

**So wird es geschützt.**

- Statistiken werden nur über HTTPS gesendet. Der Statistikserver (Brota Server, den der Autor privat betreibt) speichert keine IP-Adressen und behält nur die Felder oben, gekürzt. Beim Eingang wird die IP für zwei Dinge genutzt und dann verworfen: das Land und einen HMAC-SHA256-Fingerabdruck mit einem Geheimnis, das sich täglich ändert und nur im Arbeitsspeicher liegt. Ein einfacher Hash einer IP lässt sich umkehren, indem man alle Adressen ausprobiert; ist das Tagesgeheimnis weg, geht das bei diesem nicht mehr, auch nicht für den Betreiber des Servers. Länderzuordnung: [IP Geolocation by DB-IP](https://db-ip.com) (CC BY 4.0) oder der Länder-Header von Cloudflare.
- Jede Zeile des Audit-Protokolls ist signiert (HMAC-SHA256) und mit der vorherigen verkettet, sodass eine geänderte oder gelöschte Zeile auffällt. Einen Tag prüfen: `python server.py verificar JJJJ-MM-TT`. Der Signaturschlüssel verlässt nie den Computer.
- Die Statistiken lassen sich nur mit einem geheimen Schlüssel lesen, den der Betreiber des Servers hat. Sein Brota zeigt sie als Zahlen und als Weltkarte nach Ländern, nie als einzelne Personen oder genaue Orte.
- Alles wird nach 90 Tagen automatisch gelöscht. Wenn du die Statistik ausschaltest, wird deine ID gelöscht.

**In den USA** (einschließlich CCPA/CPRA in Kalifornien): Dieser Abschnitt ist der Hinweis bei der Erhebung. Die Daten werden weder verkauft noch für Werbung weitergegeben, und du kannst jederzeit widersprechen, indem du die Statistik ausschaltest.

**Wer verantwortlich ist.** Wer einen Statistikserver einrichtet oder einen Brota betreibt, den andere nutzen, ist für diese Daten verantwortlich und muss angeben, wie man ihn erreicht. Du kannst dort Auskunft, Berichtigung, Löschung, Widerspruch oder Datenübertragbarkeit verlangen und dich bei deiner Datenschutzbehörde beschweren (in Spanien bei der AEPD).

**Anfragen von Behörden.** Daten werden nur auf eine gültige Anfrage einer zuständigen Behörde herausgegeben, nur die vorhandenen und so wenig wie möglich. Soweit das Gesetz es erlaubt, wird die betroffene Person informiert, und jede Herausgabe wird mit `python server.py entrega "Behörde und Aktenzeichen"` im Audit-Protokoll festgehalten.

Rechtsrahmen: Verordnung (EU) 2016/679 (DSGVO), spanisches Organgesetz 3/2018 (LOPDGDD) und Gesetz 34/2002 (LSSI). Dieser Abschnitt beschreibt, wie der Code arbeitet; er ist keine Rechtsberatung.

## Lizenz

[MIT](LICENSE)
