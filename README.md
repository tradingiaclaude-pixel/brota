# Brota

**English** · [Español](README.es.md)

Brota is a desktop app for Windows that lets you watch YouTube with an algorithm you control. It also has stories, messages and group chats for the people on your network. It runs on your own computer: your tastes are calculated and stored there, not on a server.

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
- `app.py`: opens Brota in its own window (WebView2, through [pywebview](https://pywebview.flowrl.com)). When you run `Brota.exe` from outside its install folder, it installs itself to `%LOCALAPPDATA%\Programs\Brota`. `Brota.exe --desinstalar` removes it and keeps your data.
- Your data lives in `%APPDATA%\Brota`.

## Run it

You need Windows 10 or 11 (WebView2 comes with Windows 11) and Python 3.10 or newer.

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Then open http://localhost:8090. Use `localhost`, not `127.0.0.1`: YouTube blocks some embeds on `127.0.0.1`.

To build the Windows app (`dist\Brota.exe`, a single file that installs and updates itself):

```powershell
construir.bat
```

Other devices on your network can open Brota from their browser if you turn that on in Settings → "Brota en el navegador". They join as guests: their tastes stay in their own browser, never in yours.

## Good to know

- Brota is not affiliated with YouTube or Google. It reads public YouTube pages with yt-dlp. You are responsible for using it in line with YouTube's Terms of Service and the laws where you live.
- Searches still reach YouTube, without your account.
- Messages are stored unencrypted on the computer that runs Brota. Whoever manages that computer can read them.

## License

[MIT](LICENSE)
