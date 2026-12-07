<p align="center"><img src="docs/img/portada.png" alt="Brota：一個你看得見、改得了演算法的 YouTube"></p>

# Brota

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md)

Brota 是一款適用於 Windows、macOS、Linux 和 Android 的應用程式（自行建置也可用於 iPhone 和 iPad），讓你用自己掌控的演算法觀看 YouTube、PeerTube 和 Internet Archive 的影片。它也為你所在網路中的人提供限時動態、訊息和群組。它在你自己的電腦上執行：你的喜好在本機計算和儲存，而不是在伺服器上。Brota 不會把統計資料、當機報告或使用資料傳送到任何地方（請見[隱私與資料](#隱私與資料)）。

**[下載 Brota 3.4](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[網站](https://tradingiaclaude-pixel.github.io/brota/)**

> 介面支援西班牙文、英文、法文、德文、中文和日文，預設跟隨系統語言，可在設定中更改。

## 為什麼

大型平台用你看不見的演算法決定你看什麼，並靠你的時間賺錢。在 Brota 中，演算法是公開的，由你來調整：

- 兩個滑桿（「老樣子 ↔ 發現新內容」、「最多人看 ↔ 最新」）會立即改變你的首頁。
- 「¿Por qué veo esto?」（為什麼我會看到這個？）顯示每則推薦背後的真實數字。
- 你可以寫下規則，例如「這週多看料理」或「晚上 10 點後不看足球」。規則在本機解析，不使用 AI，文字永遠不會離開你的電腦。目前規則需要用西班牙文撰寫。
- 演算法會自我改進（遞迴式自我改進）：它從每部影片、你看了多少以及你的媒體庫中學習，還會調整自己的學習方式。只採用在保留資料上預測更準的權重，之後若變差會自動回退，保留每個版本方便你回去，每台電腦或手機各不相同。你可以隨時在設定中關閉演算法、學習或自動改進。
- 一個小型神經網路（8 個特徵 → 最多 16 個神經元 → 一個評分）能學到單個權重看不到的組合；只有預測更準時才會啟用，並會自己調整大小和學習速度。在設定中可以看到演算法如何成長（準確率曲線），以及畫出每條連接的網路圖。經你允許，Brota 還能替你選影片：點一下，它就會持續播放你的演算法認為最合適的內容。
- 你可以設定每日上限（「Por hoy, suficiente」）、正念休息、專注模式和附 PIN 碼的兒童模式。沒有連續紀錄，也沒有讓你多看的花招。

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="為什麼你會看到這部影片：推薦背後的真實數字"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="你的演算法：個人演算法、學習、自動改進、神經網路和讓 Brota 替你選的開關"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="你的演算法如何成長：準確率曲線和畫出每條連接的神經網路"><br><em>你的演算法如何成長（範例資料）。</em></p>

## YouTube 是可選的

Brota 從三個來源取得影片，你可以在 設定 → 「影片來自哪裡」 中選擇：

- **YouTube**，透過 [yt-dlp](https://github.com/yt-dlp/yt-dlp)。Brota 會自動讓 yt-dlp 保持最新：每天從 PyPI 下載一次新版本，校驗其 SHA-256 指紋，並在下次開啟時使用。如果新版本無法啟動，Brota 會回到內建的版本。關閉 YouTube 後，Brota 完全不會連線到 YouTube 或 Google。
- **[PeerTube](https://joinpeertube.org)**，一個由成千上萬台獨立伺服器組成的自由、聯邦式影片網路，透過 [SepiaSearch](https://sepiasearch.org) 搜尋。絕不顯示成人影片。
- **[Internet Archive](https://archive.org)**，只包括採用創用 CC 授權或屬於公有領域的影片。

你的演算法對所有來源一視同仁：首頁會把它們混在一起，每張卡片都會標明來源。PeerTube 和 Internet Archive 的影片用它們自己的播放器播放，沒有廣告，詳情頁會顯示作者和授權。

**你自己的頻道網路。** 把你的 Brota 頻道設為公開，任何知道你的 Brota 位址的人都能在自己的 Brota 裡追蹤它（Brota 頻道 → 其他 Brota）。中間沒有任何伺服器：一個 Brota 直接和另一個通訊。

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="影片來自哪裡：YouTube、PeerTube 和 Internet Archive，各有開關"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="關閉 YouTube 後的首頁：來自 PeerTube 和 Internet Archive 的影片"></p>

## 功能

- 首頁、搜尋（支援語音）、訂閱、Shorts、播放清單和「Seguir viendo」（繼續觀看）。
- 使用 [SponsorBlock](https://sponsor.ajay.app) 社群資料略過贊助片段。
- 來自你訂閱頻道的限時動態。
- 為區域網路中的任何人提供附照片與語音訊息的私訊和群組。只需要一個名字：不用帳號，也不用電話號碼。端對端加密。
- 社群，和 WhatsApp 一樣：多個群組放在同一個名稱下，還有一個只有管理員能發言的「公告」群組。
- 你自己的頻道，像 YouTube 一樣：MP4、MOV、M4V、WebM、MKV 或 OGV 可直接上傳，AVI、WMV、FLV、MPEG、3GP 或 TS 會用 FFmpeg（如已安裝）轉成 MP4。你的 Brota 裡的人可以訂閱和觀看，沒有廣告。
- 試用別人的演算法一週。它以簽署過的卡片分享，包含權重、滑桿、主題和規則，絕不包含觀看紀錄。
- 把一個頻道變成一門課程：Brota 將頻道的影片從基礎到進階排序，並在每部影片後問你一個問題。
- 可選的「使用 Google 登入」，只要在 `config.json` 中填入你自己的 Google 用戶端 ID。

| 訊息 | 群組 | 每日上限 |
|---|---|---|
| ![聊天](docs/img/chat.jpg) | ![群組](docs/img/grupo.jpg) | ![上限](docs/img/limite.jpg) |

## 運作方式

![](docs/arquitectura.svg)

Brota 的架構：一切都在你的電腦上執行，唯一的瓶頸是對 YouTube 的請求（每次 1.5–3.5 秒）。給開發者的詳細說明和測量數據見[英文 README](README.md#how-it-works-for-developers)。

- `server.py`：單一檔案的本機伺服器，只使用 Python 標準函式庫和 [yt-dlp](https://github.com/yt-dlp/yt-dlp)。它不需 API 金鑰就能從 YouTube 取得影片、搜尋結果和頻道，並提供應用程式介面。
- `index.html`：整個介面都在這一個檔案裡。
- `app.py`：透過 [pywebview](https://pywebview.flowrl.com) 在獨立視窗中開啟 Brota（Windows 上使用 WebView2，macOS 上使用 WebKit）。在 Windows 上，從安裝資料夾以外執行 `Brota.exe` 會自動安裝到 `%LOCALAPPDATA%\Programs\Brota`，`Brota.exe --desinstalar` 可解除安裝並保留你的資料。在 Linux 上，如果沒有可用的視窗元件，Brota 會在瀏覽器中開啟。
- 你的資料存放在：Windows 的 `%APPDATA%\Brota`、macOS 的 `~/Library/Application Support/Brota`、Linux 的 `~/.local/share/Brota`。

## 執行

需要 Python 3.10 或更新版本。在 Windows 10 或 11 上（Windows 11 內建 WebView2）：

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

接著開啟 http://localhost:8090。請使用 `localhost` 而不是 `127.0.0.1`：在 `127.0.0.1` 上 YouTube 會封鎖部分嵌入影片。

在 macOS 或 Linux 上：

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

要建置 Windows 應用程式（`dist\Brota.exe`，一個會自動安裝和更新的單一檔案），請執行 `construir.bat`。[Compilar Brota](.github/workflows/compilar.yml) 工作流程會在 GitHub 的機器上為 Windows、macOS 和 Linux 建置 Brota：從 Actions 分頁手動啟動，或推送 `v*` 標籤，再從該次執行下載程式。macOS 應用程式未經簽署，第一次開啟時請按右鍵 → 開啟。

### 手機和平板

- **Android（手機和平板）：** [Compilar Brota](.github/workflows/compilar.yml) 工作流程也會產生 `Brota-Android.apk`。它在手機裡執行 Brota 自己的伺服器，因此不需要你的電腦。在手機上開啟 APK 即可安裝（需允許安裝這個來源的應用程式）。這是除錯版本，Google Play 不接受 Brota 這類應用程式。
- **iPhone 和 iPad：** 工作流程會為 iOS 模擬器建置應用程式，並提供 Xcode 專案（`Brota-iOS-Xcode.zip`）。要安裝到你自己的 iPhone 或 iPad，需要一台裝有 Xcode 的 Mac 和用來簽署的 Apple 帳號。App Store 不接受 Brota 這類應用程式。
- **不用安裝：** 在電腦上開啟 Ajustes →「Brota en el navegador」，在手機或平板的 Safari 或 Chrome 開啟顯示的網址，再選「加入主畫面」。

如果你在 Ajustes →「Brota en el navegador」中開啟，網路中的其他裝置可以在瀏覽器中開啟 Brota。他們以訪客身分進入：他們的喜好存放在各自的瀏覽器裡，絕不會進入你的。

## 注意事項

- Brota 與 YouTube 和 Google 沒有任何關係。它透過 yt-dlp 讀取 YouTube 的公開頁面。你必須自行確保使用方式符合 YouTube 服務條款和你所在地的法律。
- 搜尋內容仍會送到 YouTube，但不帶你的帳號。
- 如果在設定中關閉 YouTube，Brota 完全不會連線到 YouTube 或 Google。
- 訊息、照片和語音訊息採用端對端加密：執行你所用 Brota 的人能看到誰在何時傳訊息給誰，但看不到內容。金鑰保存在你的裝置上；可以在「訊息」中儲存一份有密碼保護的副本。3.1 之前的訊息仍未加密。

## 隱私與資料

Brota 沒有遙測：不會向任何伺服器傳送使用統計、當機報告或分析資料，作者也收不到。你的喜好在你的電腦上計算和儲存。你搜尋和觀看的內容會傳到 YouTube，但不帶你的帳號。

只記錄一樣東西，而且只在供他人使用的 Brota 上記錄：

| 內容 | 何時 | 用途 | 法律依據 | 保存多久 |
|---|---|---|---|---|
| 稽核紀錄：日期、事件（工作階段開始和結束、登入失敗、開啟管理面板）、你的 Brota ID 以及截短的網路位址（例如 203.0.113.0） | 當你在一台作為主機的 Brota 上有個人檔案時 | 安全與管理 | 正當利益（GDPR 第 6.1.f 條） | 90 天，只保存在主機電腦上 |

從不記錄：你看的影片、你搜尋的內容、你的訊息內容、你的完整 IP 位址、你的姓名或電子郵件。

**如何保護。** 稽核紀錄的每一行都經過簽章（HMAC-SHA256），並與上一行相連，任何修改或刪除都會被發現。檢查某一天：`python server.py verificar YYYY-MM-DD`。簽章金鑰從不離開這台電腦，所有內容 90 天後自動刪除。

**誰負責。** 執行供他人使用的 Brota 的人，是其稽核紀錄的資料控制者，必須告知使用者如何聯絡。使用者可以要求查閱、更正、刪除、反對處理或資料可攜，並可向資料保護機關申訴（在西班牙為 AEPD，aepd.es）。

**政府機關的請求。** 只有在主管機關提出有效請求時才會提供資料，只提供現有的、盡可能少的資料。在法律允許的情況下會通知當事人，每次提供都會用 `python server.py entrega "機關和文號"` 記入稽核紀錄。

法律架構：歐盟第 2016/679 號規則（GDPR）、西班牙第 3/2018 號組織法（LOPDGDD）和第 34/2002 號法律（LSSI）。本節說明程式碼如何運作，不構成法律建議。

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="加那利群島旗幟"> 在大加那利島製作</p>

## 授權

[MIT](LICENSE)
