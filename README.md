<p align="center"><img src="assets/logo.svg" width="160" alt="Brota logo"></p>

<p align="center"><img src="docs/img/portada.png" alt="Brota: YouTube with an algorithm you can see and change"></p>

# Brota

**English** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota is an app for Windows, macOS, Linux and Android (and for iPhone and iPad if you build it yourself) that lets you watch videos from YouTube, PeerTube and Internet Archive with an algorithm you control. It also has stories, messages and group chats for the people on your network. It runs on your own computer: your tastes are calculated and stored there, not on a server. Brota sends no statistics, crash reports or usage data anywhere (see [Privacy and data](#privacy-and-data)).

**[Download Brota 3.4](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[Website](https://tradingiaclaude-pixel.github.io/brota/)**

> The interface is in Spanish, English, French, German, Chinese and Japanese. It follows your system's language; change it in Settings.

## Why

Big platforms decide what you watch with an algorithm you can't see, and they get paid for your time. In Brota the algorithm is yours to see and change:

- Two sliders ("the usual ↔ something new", "most watched ↔ most recent") change your home feed right away.
- "Why am I seeing this?" shows the real numbers behind each recommendation.
- You can write rules like "This week, more cooking" or "No football after 22:00". They are parsed locally, with no AI, and the text never leaves your computer. For now the rules have to be written in Spanish.
- The algorithm improves itself (recursive self-improvement): it learns from every video, how much of it you watch, and your Library, and it also tunes the way it learns. It only applies weights that predict better on data it held back, rolls back on its own if they then do worse, keeps every version so you can go back, and is different on each computer or phone. You can turn off the algorithm, the learning or the automatic improvement at any time in Settings.
- A small neural network (8 features → up to 16 neurons → a score) learns combinations the individual weights can't see; it only kicks in if it predicts better, and it tunes its own size and learning speed. Settings shows how your algorithm grows (its accuracy curve) and draws the network with every connection. With your permission, Brota can also choose the videos for you: one tap and it keeps playing what your algorithm thinks fits best.
- You can set a daily limit ("That's enough for today"), mindful pauses, a focus mode and a kids' profile with a PIN. There are no streaks or tricks to keep you watching.

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="Why you're seeing this video: the real numbers behind a recommendation"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="Your algorithm: switches for the personal algorithm, learning, automatic improvement, the neural network and letting Brota choose"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="How your algorithm grows: the accuracy curve and the neural network with every connection"><br><em>How your algorithm grows (example data).</em></p>

## YouTube is optional

Brota gets videos from three sources, and you choose which ones in Settings → "Where your videos come from":

- **YouTube**, through [yt-dlp](https://github.com/yt-dlp/yt-dlp). Brota keeps yt-dlp up to date by itself: once a day it downloads the new version from PyPI, checks its SHA-256 fingerprint and uses it the next time it opens. If that version doesn't start, Brota goes back to the one it ships with. Turn YouTube off and Brota doesn't contact YouTube or Google at all.
- **[PeerTube](https://joinpeertube.org)**, a free, federated video network with thousands of independent servers, searched with [SepiaSearch](https://sepiasearch.org). Adult videos are never shown.
- **[Internet Archive](https://archive.org)**, only videos under Creative Commons licences or in the public domain.

Your algorithm works the same on all of them: the home feed mixes them and each card says where it comes from. Videos from PeerTube and Internet Archive play in their own player, without ads, and their page shows the author and the licence.

**Your own network of channels.** Mark your Brota channel as public and anyone with your Brota's address can follow it from their own Brota (Brota channels → Other Brotas). There's no server in between: one Brota talks to the other.

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="Where your videos come from: YouTube, PeerTube and Internet Archive, each with its own switch"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="Home with YouTube turned off: videos from PeerTube and Internet Archive"></p>

## What it does

- Home feed, search (also by voice), subscriptions, Shorts, playlists and "Continue watching".
- Skips sponsor segments, using the community data from [SponsorBlock](https://sponsor.ajay.app).
- Stories from your channels.
- Messages and groups with photos and voice notes for anyone on your local network. You only need a name: no account and no phone number. End-to-end encrypted.
- Communities, like WhatsApp: several groups under one name, with an Announcements group where only admins write.
- Your own channel, like YouTube: upload MP4, MOV, M4V, WebM, MKV or OGV as they are, and AVI, WMV, FLV, MPEG, 3GP or TS converted to MP4 with FFmpeg (if it's installed). People on your Brota subscribe and watch, with no ads.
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

### The big picture

**Today.** Brota runs on your own computer or phone. Inside there is a small local server (Python) that looks up videos, keeps your data and serves the screen.

```mermaid
flowchart TD
  P["You open Brota"] --> V1["Window on Windows or Linux"]
  P --> V2["Brota on an Android phone"]
  P --> V3["Your browser on this computer"]
  P --> V4["iPhone: installable web page, served by your computer"]
  V1 --> S["Local server (Python)"]
  V2 --> S
  V3 --> S
  V4 --> S
  S --> UI["Brota screen (HTML)"]
  S --> YT["yt-dlp: looks up YouTube videos"]
  S --> DATA["Your data: on your computer or phone"]
  S --> GOO["Google: only to sign in"]
  S --> FF["ffmpeg (optional): converts videos"]
```

How a change becomes a download:

```mermaid
flowchart LR
  COD["Code on GitHub"] --> CI["GitHub Actions builds every change"]
  CI --> W["Brota.exe for Windows"]
  CI --> L["Linux packages (.tar.gz and .deb)"]
  CI --> A["Two Android APKs"]
  CI -.-> M["Mac zip: not yet (T21), unsigned, untested on a real Mac"]
  W --> REL["Published release (tag v*)"]
  L --> REL
  A --> REL
  M -.-> REL
  REL --> YOU["You download or press Check for updates"]
```

**Possible future (plan T23, a prototype is planned, nothing is decided).** The same Brota written in Rust, with one shared core. The first step keeps today's HTML screen inside a Rust window; the Python version stays published until the Rust one does the same.

```mermaid
flowchart TD
  CORE["Brota core in Rust: search, data, encryption"] --> WINDOW["Rust window showing the same HTML screen"]
  CORE --> YT2["YouTube lookup in Rust (rusty_ytdl)"]
  YT2 -.-> YTDLP["yt-dlp as a separate backup program"]
  CORE --> DATA2["Your data: same files, nothing lost"]
  WINDOW --> WIN["Windows"]
  WINDOW --> LIN["Linux"]
  WINDOW --> AND["Android"]
  WINDOW --> MAC["Mac"]
  CORE --> IPH["iPhone: installable web page only, no App Store"]
```

```mermaid
flowchart LR
  F0["F0: prototype, Dioxus vs Slint, measured"] --> F1["F1: core in Rust, HTML screen in a Rust window"]
  F1 --> F2["F2: YouTube"]
  F2 --> F3["F3: native screen (if worth it)"]
  F3 --> F4["F4: Windows and Linux beta"]
  F4 --> F5["F5: Android and Mac"]
  F5 --> F6["F6: retire the Python version"]
```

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

### Terminal and AI agents (from the next release)

Once Brota is installed, `brota` works in the terminal (Windows and Linux): search, subscriptions, lists, history and settings, with `--json` for scripts. `brota agentes` shows how to connect Claude Code, Codex, OpenCode and Antigravity through `brota mcp`, and only writes their config with `--escribir` (keeping a backup). Deleting is not offered over MCP.

### Phones and tablets

- **Android (phones and tablets):** the [Compilar Brota](.github/workflows/compilar.yml) workflow also builds `Brota-Android.apk`. It runs Brota's own server inside the phone, so it works without your computer. Open the APK on the phone to install it (allow installing apps from this source). It is a debug build, and Google Play does not accept apps like Brota.
- **iPhone and iPad:** the workflow builds the app for the iOS simulator and the Xcode project (`Brota-iOS-Xcode.zip`). To install it on your own iPhone or iPad you need a Mac with Xcode and an Apple account to sign it. The App Store does not accept apps like Brota.
- **Without installing anything:** turn on Settings → "Brota en el navegador" on your computer, open the address it shows in Safari or Chrome on the phone or tablet, and use "Add to Home Screen".

Other devices on your network can open Brota from their browser if you turn that on in Settings → "Brota en el navegador". They join as guests: their tastes stay in their own browser, never in yours.

## Good to know

- Brota is not affiliated with YouTube or Google. It reads public YouTube pages with yt-dlp. You are responsible for using it in line with YouTube's Terms of Service and the laws where you live.
- Searches still reach YouTube, without your account.
- If you turn YouTube off in Settings, Brota doesn't contact YouTube or Google at all.
- Messages, photos and voice notes are end-to-end encrypted: whoever runs the Brota you use sees who writes to whom and when, but not what you say. The key lives on your device; save a password-protected copy in Messages. Messages sent before 3.1 stay unencrypted.

## Privacy and data

Brota has no telemetry: it sends no usage statistics, crash reports or analytics to any server, not even to its author. Your tastes are calculated and stored on your computer. What you search for and watch does reach YouTube, without your account.

Only one thing is recorded, and only on a Brota that other people use:

| What | When | Why | Legal basis | How long |
|---|---|---|---|---|
| Audit log: date, event (session start and end, failed sign-in, opening the admin panel), your Brota ID and your truncated network (for example 203.0.113.0) | When you have a profile on a Brota that acts as host | Security and moderation | Legitimate interest (GDPR art. 6.1.f) | 90 days, on the host computer only |

Never recorded: the videos you watch, what you search for, the content of your messages, your full IP address, your name or your email.

**How it is protected.** Every line of the audit log is signed (HMAC-SHA256) and chained to the one before, so a changed or deleted line is detected. To check a day, run `python server.py verificar YYYY-MM-DD`. The signing key never leaves the computer, and everything is deleted automatically after 90 days.

**Who is responsible.** Whoever hosts a Brota that other people use is the data controller for its audit log and must tell users how to contact them. Users can ask them for access, correction, deletion, objection or portability, and complain to their data protection authority (in Spain, the AEPD at aepd.es).

**Requests from authorities.** Data is handed over only in response to a valid request from a competent authority, only what exists, and as little as possible. Where the law allows, the person affected is told, and each handover is recorded in the audit log with `python server.py entrega "authority and reference"`.

Legal framework: Regulation (EU) 2016/679 (GDPR), Spanish Organic Law 3/2018 (LOPDGDD) and Law 34/2002 (LSSI). This section describes how the code works; it is not legal advice.

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="Flag of the Canary Islands"> Made in Gran Canaria</p>

## License

[MIT](LICENSE)
