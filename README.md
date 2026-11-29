<p align="center"><img src="logo.svg" width="96" alt="Brota logo"></p>

# Brota

**English** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota is an app for Windows, macOS, Linux and Android (and for iPhone and iPad if you build it yourself) that lets you watch YouTube with an algorithm you control. It also has stories, messages and group chats for the people on your network. It runs on your own computer: your tastes are calculated and stored there, not on a server. The only thing that can leave it is optional usage statistics (see [Privacy and data](#privacy-and-data)).

> The interface is in Spanish for now.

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

## How it works

- `server.py`: a single-file local server that uses only the Python standard library plus [yt-dlp](https://github.com/yt-dlp/yt-dlp). It gets videos, search results and channels from YouTube with no API key and serves the app.
- `index.html`: the whole interface in one file.
- `app.py`: opens Brota in its own window through [pywebview](https://pywebview.flowrl.com) (WebView2 on Windows, WebKit on macOS). On Windows, running `Brota.exe` from outside its install folder installs it to `%LOCALAPPDATA%\Programs\Brota`, and `Brota.exe --desinstalar` removes it and keeps your data. On Linux, if there is no window toolkit, Brota opens in your browser.
- Your data lives in `%APPDATA%\Brota` on Windows, `~/Library/Application Support/Brota` on macOS and `~/.local/share/Brota` on Linux.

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
