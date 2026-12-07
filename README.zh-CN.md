<p align="center"><img src="docs/img/portada.png" alt="Brota：一个你看得见、改得了算法的 YouTube"></p>

# Brota

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota 是一款适用于 Windows、macOS、Linux 和 Android 的应用（自行编译也可用于 iPhone 和 iPad），让你用自己掌控的算法观看 YouTube、PeerTube 和 Internet Archive 的视频。它还为你所在网络中的人提供动态、消息和群组。它运行在你自己的电脑上：你的喜好在本机计算和保存，而不是在服务器上。Brota 不会把统计数据、崩溃报告或使用数据发送到任何地方（见[隐私与数据](#隐私与数据)）。

**[下载 Brota 3.4](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[网站](https://tradingiaclaude-pixel.github.io/brota/)**

> 界面支持西班牙语、英语、法语、德语、中文和日语，默认跟随系统语言，可在设置中更改。

## 为什么

大型平台用你看不见的算法决定你看什么，并靠你的时间赚钱。在 Brota 中，算法是公开的，由你来调整：

- 两个滑块（"老样子 ↔ 发现新内容"、"最多观看 ↔ 最新"）会立即改变你的首页。
- "¿Por qué veo esto?"（为什么我会看到这个？）显示每条推荐背后的真实数字。
- 你可以写下规则，例如"本周多看烹饪"或"晚上 10 点后不看足球"。规则在本机解析，不使用 AI，文字永远不会离开你的电脑。目前规则需要用西班牙语书写。
- 算法会自我改进（递归式自我改进）：它从每个视频、你看了多少以及你的媒体库中学习，还会调整自己的学习方式。只采用在预留数据上预测更准的权重，之后若变差会自动回退，保留每个版本方便你回去，每台电脑或手机各不相同。你可以随时在设置中关闭算法、学习或自动改进。
- 一个小型神经网络（8 个特征 → 最多 16 个神经元 → 一个评分）能学到单个权重看不到的组合；只有预测更准时才会启用，并会自己调整大小和学习速度。在设置中可以看到算法如何成长（准确率曲线），以及画出每条连接的网络图。经你允许，Brota 还能替你选视频：点一下，它就会持续播放你的算法认为最合适的内容。
- 你可以设置每日上限（"Por hoy, suficiente"）、正念休息、专注模式以及带 PIN 码的儿童模式。没有连续打卡，也没有让你多看的花招。

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="你为什么会看到这个视频：推荐背后的真实数字"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="你的算法：个人算法、学习、自动改进、神经网络和让 Brota 替你选的开关"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="你的算法如何成长：准确率曲线和画出每条连接的神经网络"><br><em>你的算法如何成长（示例数据）。</em></p>

## YouTube 是可选的

Brota 从三个来源获取视频，你可以在 设置 → “视频来自哪里” 中选择：

- **YouTube**，通过 [yt-dlp](https://github.com/yt-dlp/yt-dlp)。Brota 会自动让 yt-dlp 保持最新：每天从 PyPI 下载一次新版本，校验其 SHA-256 指纹，并在下次打开时使用。如果新版本无法启动，Brota 会回到自带的版本。关闭 YouTube 后，Brota 完全不会连接 YouTube 或 Google。
- **[PeerTube](https://joinpeertube.org)**，一个由成千上万台独立服务器组成的自由、联邦式视频网络，通过 [SepiaSearch](https://sepiasearch.org) 搜索。绝不显示成人视频。
- **[Internet Archive](https://archive.org)**，只包括采用知识共享许可或属于公有领域的视频。

你的算法对所有来源一视同仁：首页会把它们混在一起，每张卡片都会标明来源。PeerTube 和 Internet Archive 的视频用它们自己的播放器播放，没有广告，详情页会显示作者和许可。

**你自己的频道网络。** 把你的 Brota 频道设为公开，任何知道你的 Brota 地址的人都能在自己的 Brota 里关注它（Brota 频道 → 其他 Brota）。中间没有任何服务器：一个 Brota 直接和另一个通信。

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="视频来自哪里：YouTube、PeerTube 和 Internet Archive，各有开关"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="关闭 YouTube 后的首页：来自 PeerTube 和 Internet Archive 的视频"></p>

## 功能

- 首页、搜索（支持语音）、订阅、Shorts、播放列表和"Seguir viendo"（继续观看）。
- 使用 [SponsorBlock](https://sponsor.ajay.app) 社区数据跳过赞助片段。
- 来自你订阅频道的动态。
- 为本地网络中的任何人提供带照片和语音消息的私信与群组。只需一个名字：无需账号，也无需手机号。端到端加密。
- 社群，和 WhatsApp 一样：多个群组放在同一个名称下，还有一个只有管理员能发言的“公告”群组。
- 你自己的频道，像 YouTube 一样：MP4、MOV、M4V、WebM、MKV 或 OGV 可直接上传，AVI、WMV、FLV、MPEG、3GP 或 TS 会用 FFmpeg（如已安装）转成 MP4。你的 Brota 里的人可以订阅和观看，没有广告。
- 试用别人的算法一周。它以签名卡片的形式分享，包含权重、滑块、主题和规则，绝不包含观看记录。
- 把一个频道变成一门课程：Brota 将频道的视频从基础到进阶排序，并在每个视频后向你提一个问题。
- 可选的"使用 Google 登录"，只需在 `config.json` 中填入你自己的 Google 客户端 ID。

| 消息 | 群组 | 每日上限 |
|---|---|---|
| ![聊天](docs/img/chat.jpg) | ![群组](docs/img/grupo.jpg) | ![上限](docs/img/limite.jpg) |

## 工作原理

![](docs/arquitectura.svg)

Brota 的架构：一切都在你的电脑上运行，唯一的瓶颈是对 YouTube 的请求（每次 1.5–3.5 秒）。面向开发者的详细说明和测量数据见[英文 README](README.md#how-it-works-for-developers)。

- `server.py`：单文件本地服务器，只使用 Python 标准库和 [yt-dlp](https://github.com/yt-dlp/yt-dlp)。它无需 API 密钥即可从 YouTube 获取视频、搜索结果和频道，并提供应用界面。
- `index.html`：整个界面都在这一个文件里。
- `app.py`：通过 [pywebview](https://pywebview.flowrl.com) 在独立窗口中打开 Brota（Windows 上使用 WebView2，macOS 上使用 WebKit）。在 Windows 上，从安装目录以外运行 `Brota.exe` 会自动安装到 `%LOCALAPPDATA%\Programs\Brota`，`Brota.exe --desinstalar` 可卸载并保留你的数据。在 Linux 上，如果没有可用的窗口组件，Brota 会在浏览器中打开。
- 你的数据保存在：Windows 的 `%APPDATA%\Brota`、macOS 的 `~/Library/Application Support/Brota`、Linux 的 `~/.local/share/Brota`。

## 运行

需要 Python 3.10 或更高版本。在 Windows 10 或 11 上（Windows 11 自带 WebView2）：

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

然后打开 http://localhost:8090。请使用 `localhost` 而不是 `127.0.0.1`：在 `127.0.0.1` 上 YouTube 会屏蔽部分嵌入视频。

在 macOS 或 Linux 上：

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

要构建 Windows 应用（`dist\Brota.exe`，一个可自动安装和更新的单文件），运行 `construir.bat`。[Compilar Brota](.github/workflows/compilar.yml) 工作流会在 GitHub 的机器上为 Windows、macOS 和 Linux 构建 Brota：在 Actions 页面手动启动，或推送 `v*` 标签，然后从该次运行中下载程序。macOS 应用未签名，首次打开请右键点击 → 打开。

### 手机和平板

- **Android（手机和平板）：** [Compilar Brota](.github/workflows/compilar.yml) 工作流还会生成 `Brota-Android.apk`。它在手机内部运行 Brota 自己的服务器，因此不需要你的电脑。在手机上打开 APK 即可安装（需允许安装此来源的应用）。这是调试版本，Google Play 不接受 Brota 这类应用。
- **iPhone 和 iPad：** 工作流会为 iOS 模拟器编译应用，并提供 Xcode 项目（`Brota-iOS-Xcode.zip`）。要安装到你自己的 iPhone 或 iPad，需要一台装有 Xcode 的 Mac 和用于签名的 Apple 账号。App Store 不接受 Brota 这类应用。
- **无需安装：** 在电脑上开启 Ajustes →"Brota en el navegador"，在手机或平板的 Safari 或 Chrome 中打开显示的地址，然后选择"添加到主屏幕"。

如果你在 Ajustes → "Brota en el navegador" 中开启，网络中的其他设备可以在浏览器中打开 Brota。他们以访客身份进入：他们的喜好保存在各自的浏览器里，绝不会进入你的。

## 须知

- Brota 与 YouTube 和 Google 没有任何关联。它通过 yt-dlp 读取 YouTube 的公开页面。你需自行确保使用方式符合 YouTube 服务条款和你所在地的法律。
- 搜索内容仍会发送到 YouTube，但不带你的账号。
- 如果在设置中关闭 YouTube，Brota 完全不会连接 YouTube 或 Google。
- 消息、照片和语音消息采用端到端加密：运行你所用 Brota 的人能看到谁在何时给谁发消息，但看不到内容。密钥保存在你的设备上；可以在“消息”中保存一份有密码保护的副本。3.1 之前的消息仍未加密。

## 隐私与数据

Brota 没有遥测：不会向任何服务器发送使用统计、崩溃报告或分析数据，作者也收不到。你的喜好在你的电脑上计算和保存。你搜索和观看的内容会发送到 YouTube，但不带你的账号。

只记录一样东西，而且只在供他人使用的 Brota 上记录：

| 内容 | 何时 | 用途 | 法律依据 | 保存多久 |
|---|---|---|---|---|
| 审计日志：日期、事件（会话开始和结束、登录失败、打开管理面板）、你的 Brota ID 以及截短的网络地址（例如 203.0.113.0） | 当你在一台作为主机的 Brota 上有个人资料时 | 安全与管理 | 正当利益（GDPR 第 6.1.f 条） | 90 天，仅保存在主机电脑上 |

从不记录：你看的视频、你搜索的内容、你的消息内容、你的完整 IP 地址、你的姓名或邮箱。

**如何保护。** 审计日志的每一行都经过签名（HMAC-SHA256），并与上一行相连，任何修改或删除都会被发现。检查某一天：`python server.py verificar YYYY-MM-DD`。签名密钥从不离开这台电脑，所有内容 90 天后自动删除。

**谁负责。** 运行供他人使用的 Brota 的人，是其审计日志的数据控制者，必须告知用户如何联系。用户可以要求查阅、更正、删除、反对处理或数据可携，并可向数据保护机构投诉（在西班牙为 AEPD，aepd.es）。

**政府机关的请求。** 只有在主管机关提出有效请求时才会提供数据，只提供现有的、尽可能少的数据。在法律允许的情况下会通知相关人员，每次提供都会用 `python server.py entrega "机关和编号"` 记入审计日志。

法律框架：欧盟第 2016/679 号条例（GDPR）、西班牙第 3/2018 号组织法（LOPDGDD）和第 34/2002 号法律（LSSI）。本节说明代码如何运作，不构成法律建议。

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="加那利群岛旗帜"> 在大加那利岛制作</p>

## 许可证

[MIT](LICENSE)
