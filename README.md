<p align="center"><img src="logo.svg" width="96" alt="Brota logo"></p>

# Brota

**English** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota is an app for Windows, macOS, Linux and Android (and for iPhone and iPad if you build it yourself) that lets you watch YouTube with an algorithm you control. It also has stories, messages and group chats for the people on your network. It runs on your own computer: your tastes are calculated and stored there, not on a server. The only thing that can leave it is optional usage statistics (see [Privacy and data](#privacy-and-data)).

> The interface is in Spanish, English, French, German, Chinese and Japanese. It follows your system's language; change it in Settings.

![Welcome screen: pick three topics or more](docs/img/bienvenida.jpg)

## Why

Big platforms decide what you watch with an algorithm you can't see, and they get paid for your time. In Brota the algorithm is yours to see and change:

- Two sliders ("the usual ↔ something new", "most watched ↔ most recent") change your home feed right away.
- "Why am I seeing this?" shows the real numbers behind each recommendation.
- You can write rules like "This week, more cooking" or "No football after 22:00". They are parsed locally, with no AI, and the text never leaves your computer. For now the rules have to be written in Spanish.
- When Brota learns better weights, it tests them on data it held back and shows you what would change. Nothing changes until you accept.
- You can set a daily limit ("That's enough for today"), mindful pauses, a focus mode and a kids' profile with a PIN. There are no streaks or tricks to keep you watching.

![Your algorithm: two sliders](docs/img/settings.jpg)

## What it does

- Home feed, search (also by voice), subscriptions, Shorts, playlists and "Continue watching".
- Skips sponsor segments, using the community data from [SponsorBlock](https://sponsor.ajay.app).
- Stories from your channels.
- Messages and groups with photos and voice notes for anyone on your local network. You only need a name: no account and no phone number.
- Try someone else's algorithm for a week. It is shared as a signed card with weights, sliders, topics and rules, never your history.
- Turn a channel into a course: Brota orders a channel's videos from basic to advanced and quizzes you after each one.
- Optional "Sign in with Google" if you add your own Google client ID to `config.json`.

| Messages | Groups | Daily limit |
|---|---|---|
| ![Chat](docs/img/chat.jpg) | ![Group](docs/img/grupo.jpg) | ![Limit](docs/img/limite.jpg) |

## How it works (for developers)

![Brota's architecture: the window loads index.html, which talks over HTTP to server.py on your own computer. The server saves to disk in milliseconds and asks YouTube, through yt-dlp, for searches, video pages and streams: that call is the bottleneck.](docs/arquitectura.svg)

Brota is three files and a data folder. There is no build step for the interface and no database.

| File | What it does |
|---|---|
| `index.html` | The whole interface in one file: pages, player, chat and the **recommendation algorithm**. Your tastes are scored in the browser and saved through the server. |
| `server.py` | A local HTTP server (`ThreadingHTTPServer`, standard library only) on port 8090. It serves `index.html`, answers `/api/*`, keeps a 10-minute in-memory cache and saves your data. It calls [yt-dlp](https://github.com/yt-dlp/yt-dlp) as a library, with no API key. |
| `app.py` | Opens the server in a native window with [pywebview](https://pywebview.flowrl.com) (WebView2 on Windows, WebKit on macOS). On Windows, `Brota.exe` run from anywhere else installs itself to `%LOCALAPPDATA%\Programs\Brota`; `Brota.exe --desinstalar` removes it and keeps your data. On Linux without a window toolkit, it opens your browser. |
| Data folder | `%APPDATA%\Brota` on Windows, `~/Library/Application Support/Brota` on macOS, `~/.local/share/Brota` on Linux. Plain JSON files (`datos.json`, `chat.json`, `canales/…`), written atomically, with a daily backup of the last 7 days. |

### What happens when you open a video

1. The page asks `/api/video?id=…&h=…` for the details and, at the same time, the player asks `/api/stream` for the picture (`part=v`) and the sound (`part=a`).
2. All three requests wait on **one** yt-dlp extraction for that video and quality (a lock per video). That single extraction gives the title, description, counts and the direct stream URLs.
3. The server relays the stream to the player in 2 MB ranges, the way yt-dlp does, because YouTube throttles open-ended downloads. Normal quality is a plain redirect.
4. Comments (`/api/comments`) and sponsor segments (`/api/sponsor`, SponsorBlock) load separately, so the video never waits for them.
5. When you hover over a thumbnail for 400 ms, or the next video in autoplay is coming up, the page makes the same request in the background. By the time you click, the stream is ready.

### The bottleneck: YouTube

Everything that happens on your computer takes milliseconds. Every call to YouTube takes seconds. Measured on 6 December 2026 with `herramientas/medir.py` (Windows 11, home fibre, yt-dlp 2026.10.21):

| Step | Time | Where it goes |
|---|---:|---|
| Search, 20 results | 1.6–2.0 s | One YouTube request (flat playlist) |
| Open a video: details + stream, cold | 1.6–3.5 s | One full extraction; music videos need the JavaScript challenge solved with Node |
| Open a video that was preloaded (hover or autoplay) | **0.5 s** to the first frame | From the cache |
| Comments | 3.2 s | A second extraction, in the background |
| Save your data (22 KB) | 3 ms | Atomic JSON write |
| Load the interface | 422 KB, once | `index.html`, served locally |

Why it is the bottleneck, from first principles: YouTube has no free API for this, so yt-dlp downloads and parses the watch page, and for many videos it must also run YouTube's JavaScript challenge before the stream URL works. That is network plus parsing plus a JavaScript engine, on every new video. It also has a second cost: too many requests in a row and YouTube blocks your connection for a while ("confirm you're not a bot"). So the goal is not only to be fast but to **ask YouTube as little as possible**.

What Brota does about it:

- **3.0: one extraction per video.** Up to 2.x, opening a video made two extractions of the same video (details 1.7 s and stream 3.1 s). Now the details and the stream come from the same one, so each video costs half the requests, and preloading a video also preloads its stream (3.8 s → 0.5 s to the first frame).
- A 10-minute in-memory cache: going back, rewatching or opening the same channel again costs nothing.
- Preloading the next video and anything you hover over.
- Channel analysis runs 2 videos at a time with a pause, and stops by itself if YouTube starts refusing.

Known limits and the next steps, in order of impact:

- The cache lives in memory, so restarting Brota empties it. A small disk cache for video details (not stream URLs, which expire) would make the first minutes after opening faster.
- Comments are a second full extraction. They could come from the same one if yt-dlp fetched them cheaply, but today that doubles the time of the main request, so they stay apart.
- One lock (`DB_LOCK`) guards all JSON files. That is fine for one person or a family, not for thousands of users: the upgrade would be one lock per file or SQLite.

To measure on your own machine (a few requests, one at a time, so YouTube doesn't mind):

```powershell
.venv\Scripts\python.exe herramientas\medir.py
.venv\Scripts\python.exe herramientas\medir.py dQw4w9WgXcQ
```

It first checks, without YouTube, that the details and both halves of the stream share a single extraction.

### Developing

Run `.venv\Scripts\python.exe server.py 8091` and open http://localhost:8091. In development the data lives next to the code, so you never touch the data of the installed app. Rules the code follows: one file for the interface and one for the server, standard library only, no new dependencies.

## Run it

You need Python 3.10 or newer. On Windows 10 or 11 (WebView2 comes with Windows 11):

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Then open http://localhost:8090. Use `localhost`, not `127.0.0.1`: YouTube blocks some embeds on `127.0.0.1`.

On macOS or Linux:

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

To build the Windows app (`dist\Brota.exe`, a single file that installs and updates itself), run `construir.bat`. The [Compilar Brota](.github/workflows/compilar.yml) workflow builds Brota for Windows, macOS and Linux on GitHub's machines: start it from the Actions tab, or push a `v*` tag, and download the programs from the run. The macOS app is not signed, so the first time open it with right-click → Open.

### Phones and tablets

- **Android (phones and tablets):** the [Compilar Brota](.github/workflows/compilar.yml) workflow also builds `Brota-Android.apk`. It runs Brota's own server inside the phone, so it works without your computer. Open the APK on the phone to install it (allow installing apps from this source). It is a debug build, and Google Play does not accept apps like Brota.
- **iPhone and iPad:** the workflow builds the app for the iOS simulator and the Xcode project (`Brota-iOS-Xcode.zip`). To install it on your own iPhone or iPad you need a Mac with Xcode and an Apple account to sign it. The App Store does not accept apps like Brota.
- **Without installing anything:** turn on Settings → "Brota en el navegador" on your computer, open the address it shows in Safari or Chrome on the phone or tablet, and use "Add to Home Screen".

Other devices on your network can open Brota from their browser if you turn that on in Settings → "Brota en el navegador". They join as guests: their tastes stay in their own browser, never in yours.

## Good to know

- Brota is not affiliated with YouTube or Google. It reads public YouTube pages with yt-dlp. You are responsible for using it in line with YouTube's Terms of Service and the laws where you live.
- Searches still reach YouTube, without your account.
- Messages are stored unencrypted on the computer that runs Brota. Whoever manages that computer can read them.

## Privacy and data

The code in this repository sends nothing to any server by default. Two things are recorded, and both are explained here.

| What | When | Why | Legal basis | How long |
|---|---|---|---|---|
| Usage statistics: a random ID that changes every month, Brota version, operating system and a heartbeat every 5 minutes. The server adds your country, worked out from your IP, and a fingerprint of the IP that changes every day and cannot be reversed. The IP itself is never stored | Only if Brota has a statistics server (`TELEMETRIA_URL` in `server.py`, or `telemetria_url` in `config.json`) and you say yes. Brota asks once, with two equal buttons, and never again; you can change it in Tus datos. Never asked in the kids' profile | Count how many people use Brota at the same time and from which countries | Your consent (GDPR art. 6.1.a; Spanish LSSI art. 22.2) | 90 days |
| Crash report: error type and the file, line and function in Brota's code | Only with statistics on | Fix bugs | Your consent | 90 days |
| Audit log: date, event (session start and end, failed sign-in, opening the admin panel), your Brota ID and your truncated network (for example 203.0.113.0) | When you have a profile on a Brota that acts as host | Security and moderation | Legitimate interest (GDPR art. 6.1.f) | 90 days, on the host computer only |

Never recorded: the videos you watch, what you search for, the content of your messages, your full IP address, your name or your email. Crash reports never include the error message, because it can contain titles, links or file paths.

**How it is protected.**

- Statistics are only sent over HTTPS. The statistics server (Brota Server, which the author runs privately) stores no IP addresses and keeps only the fields above, trimmed. The IP is used on arrival for two things and then thrown away: the country, and an HMAC-SHA256 fingerprint keyed with a secret that changes every day and lives only in memory. A plain hash of an IP can be reversed by trying every address; once the day's secret is gone, this one cannot, not even by whoever runs the server. Country lookup: [IP Geolocation by DB-IP](https://db-ip.com) (CC BY 4.0), or Cloudflare's country header.
- Every line of the audit log is signed (HMAC-SHA256) and chained to the one before, so a changed or deleted line is detected. To check a day, run `python server.py verificar YYYY-MM-DD`. The signing key never leaves the computer.
- The statistics can only be read with a secret key held by whoever runs the server. Their Brota shows them as counts and a world map by country, never as individual people or exact locations.
- Everything is deleted automatically after 90 days. Turning statistics off deletes your ID.

**In the United States** (including California's CCPA/CPRA): this section is the notice at collection. The data is not sold or shared for advertising, and you can opt out at any time by turning statistics off.

**Who is responsible.** Whoever sets a statistics server, or hosts a Brota that other people use, is the data controller for that data and must tell users how to contact them. Users can ask them for access, correction, deletion, objection or portability, and complain to their data protection authority (in Spain, the AEPD at aepd.es).

**Requests from authorities.** Data is handed over only in response to a valid request from a competent authority, only what exists, and as little as possible. Where the law allows, the person affected is told, and each handover is recorded in the audit log with `python server.py entrega "authority and reference"`.

Legal framework: Regulation (EU) 2016/679 (GDPR), Spanish Organic Law 3/2018 (LOPDGDD) and Law 34/2002 (LSSI). This section describes how the code works; it is not legal advice.

## License

[MIT](LICENSE)
