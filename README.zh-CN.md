<p align="center"><img src="logo.svg" width="96" alt="Brota 标志"></p>

# Brota

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota 是一款适用于 Windows、macOS、Linux 和 Android 的应用（自行编译也可用于 iPhone 和 iPad），让你用自己掌控的算法观看 YouTube。它还为你所在网络中的人提供动态、消息和群组。它运行在你自己的电脑上：你的喜好在本机计算和保存，而不是在服务器上。唯一可能离开你电脑的，是可选的使用统计（见[隐私与数据](#隐私与数据)）。

> 界面支持西班牙语、英语、法语、德语、中文和日语，默认跟随系统语言，可在设置中更改。

![欢迎页面：至少选择三个主题](docs/img/bienvenida.jpg)

## 为什么

大型平台用你看不见的算法决定你看什么，并靠你的时间赚钱。在 Brota 中，算法是公开的，由你来调整：

- 两个滑块（"老样子 ↔ 发现新内容"、"最多观看 ↔ 最新"）会立即改变你的首页。
- "¿Por qué veo esto?"（为什么我会看到这个？）显示每条推荐背后的真实数字。
- 你可以写下规则，例如"本周多看烹饪"或"晚上 10 点后不看足球"。规则在本机解析，不使用 AI，文字永远不会离开你的电脑。目前规则需要用西班牙语书写。
- 当 Brota 学到更好的权重时，会先用预留的数据测试，并告诉你会有哪些变化。在你同意之前，什么都不会改变。
- 你可以设置每日上限（"Por hoy, suficiente"）、正念休息、专注模式以及带 PIN 码的儿童模式。没有连续打卡，也没有让你多看的花招。

![你的算法：两个滑块](docs/img/settings.jpg)

## 功能

- 首页、搜索（支持语音）、订阅、Shorts、播放列表和"Seguir viendo"（继续观看）。
- 使用 [SponsorBlock](https://sponsor.ajay.app) 社区数据跳过赞助片段。
- 来自你订阅频道的动态。
- 为本地网络中的任何人提供带照片和语音消息的私信与群组。只需一个名字：无需账号，也无需手机号。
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
- 消息以未加密的形式保存在运行 Brota 的电脑上，管理这台电脑的人可以读取。

## 隐私与数据

本仓库的代码默认不会向任何服务器发送任何内容。只记录两类信息，下面分别说明。

| 内容 | 何时 | 目的 | 法律依据 | 保存期限 |
|---|---|---|---|---|
| 使用统计：每月更换的随机 ID、Brota 版本、操作系统，以及每 5 分钟一次的心跳。服务器会补充根据 IP 推算出的国家，以及一个每天更换、无法逆推的 IP 指纹。IP 本身从不保存 | 仅当 Brota 配置了统计服务器（`server.py` 中的 `TELEMETRIA_URL`，或 `config.json` 中的 `telemetria_url`）且你同意时。Brota 只询问一次，两个按钮同等显眼，之后不再询问；你可以在"Tus datos"中更改。儿童模式下从不询问 | 统计同时使用 Brota 的人数及其所在国家 | 你的同意（GDPR 第 6.1.a 条；西班牙 LSSI 第 22.2 条） | 90 天 |
| 崩溃报告：错误类型，以及 Brota 代码中的文件、行号和函数 | 仅在开启统计时 | 修复错误 | 你的同意 | 90 天 |
| 审计日志：日期、事件（会话开始与结束、登录失败、打开管理面板）、你的 Brota ID 以及截断后的网络地址（例如 203.0.113.0） | 当你在作为主机的 Brota 上拥有个人资料时 | 安全与管理 | 正当利益（GDPR 第 6.1.f 条） | 90 天，仅保存在主机电脑上 |

从不记录：你观看的视频、你的搜索、消息内容、完整的 IP 地址、你的姓名或电子邮件。崩溃报告从不包含错误信息本身，因为其中可能含有标题、链接或文件路径。

**如何保护。**

- 统计数据只通过 HTTPS 发送。统计服务器（Brota Server，由作者私下运行）不保存任何 IP 地址，只保留上表中的字段，并做截断处理。IP 到达时只用于两件事，随后即被丢弃：推算国家，以及用每天更换、只存在于内存中的密钥计算 HMAC-SHA256 指纹。普通的 IP 哈希可以通过穷举所有地址逆推；而当天的密钥一旦消失，这个指纹就无法逆推，连服务器运营者也做不到。国家查询：[IP Geolocation by DB-IP](https://db-ip.com)（CC BY 4.0），或 Cloudflare 的国家请求头。
- 审计日志的每一行都经过签名（HMAC-SHA256）并与上一行链接，任何被修改或删除的行都会被发现。检查某一天：`python server.py verificar YYYY-MM-DD`。签名密钥永远不会离开这台电脑。
- 统计数据只能用服务器运营者持有的密钥读取。运营者的 Brota 以数字和按国家着色的世界地图展示，绝不显示具体个人或精确位置。
- 所有数据在 90 天后自动删除。关闭统计会删除你的 ID。

**在美国**（包括加州 CCPA/CPRA）：本节即为收集时的告知。数据不会被出售，也不会为广告目的共享，你可以随时关闭统计以拒绝。

**谁负责。** 设置统计服务器、或托管供他人使用的 Brota 的人，是这些数据的控制者，必须告知用户联系方式。你可以向其请求访问、更正、删除、反对或数据可携，并可向你所在地的数据保护机构投诉（在西班牙为 AEPD）。

**来自主管机关的要求。** 只有在主管机关提出有效要求时才会提供数据，只提供现有数据，并尽可能少。在法律允许的情况下会通知当事人，每次提供都会用 `python server.py entrega "机关和编号"` 记入审计日志。

法律框架：欧盟第 2016/679 号条例（GDPR）、西班牙第 3/2018 号组织法（LOPDGDD）和第 34/2002 号法（LSSI）。本节说明代码的工作方式，不构成法律建议。

## 许可证

[MIT](LICENSE)
