<p align="center"><img src="docs/img/portada.png" alt="Brota：アルゴリズムを見て、変えられる YouTube"></p>

# Brota

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語**

Brota は Windows・macOS・Linux・Android 向けのアプリで（自分でビルドすれば iPhone と iPad でも使えます）、自分で操作できるアルゴリズムで YouTube・PeerTube・Internet Archive の動画を見られます。同じネットワークにいる人とのストーリー、メッセージ、グループ機能もあります。動作するのはあなた自身のパソコンの中で、好みはサーバーではなくそこで計算・保存されます。Brota は統計、クラッシュレポート、利用データをどこにも送信しません（[プライバシーとデータ](#プライバシーとデータ)を参照）。

**[Brota 3.4 をダウンロード](https://github.com/tradingiaclaude-pixel/brota/releases/latest)** · [Windows](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota.exe) · [macOS](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-macOS.zip) · [Linux](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Linux.tar.gz) · [Android](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-Android.apk) · [iOS (Xcode)](https://github.com/tradingiaclaude-pixel/brota/releases/latest/download/Brota-iOS-Xcode.zip) · **[ウェブサイト](https://tradingiaclaude-pixel.github.io/brota/)**

> 画面はスペイン語、英語、フランス語、ドイツ語、中国語、日本語に対応しています。システムの言語に合わせて表示され、設定で変更できます。

## なぜ Brota か

大手プラットフォームは、あなたには見えないアルゴリズムで見るものを決め、あなたの時間で収益を得ています。Brota ではアルゴリズムが見える形になっていて、調整するのはあなたです。

- 2 本のスライダー（「いつもの ↔ 新しい発見」「よく見られている ↔ 新しい」）で、ホームがすぐに変わります。
- 「¿Por qué veo esto?」（なぜこれが表示されるの？）で、各おすすめの裏にある実際の数値がわかります。
- 「今週は料理を多めに」「22 時以降はサッカーなし」のようなルールを書けます。ルールは AI を使わずにパソコン内で解釈され、文章が外に出ることはありません。今のところルールはスペイン語で書く必要があります。
- アルゴリズムは自分で改善します（再帰的自己改善）。動画ごとの視聴量やライブラリから学び、学び方そのものも調整します。取っておいたデータでより当たる重みだけを適用し、その後悪くなれば自動で元に戻し、すべてのバージョンを残していつでも戻せます。パソコンやスマホごとに異なります。アルゴリズム、学習、自動改善は設定でいつでもオフにできます。
- 小さなニューラルネットワーク（特徴 8 個 → 最大 16 ニューロン → スコア 1 つ）が、個々の重みでは見えない組み合わせを学びます。より当たる場合だけ使われ、サイズと学習速度も自分で調整します。設定ではアルゴリズムの成長（正答率の曲線）と、すべてのつながりを描いたネットワークを見られます。許可すれば、Brota が動画を選ぶこともでき、ワンタップでアルゴリズムが一番合うと考えるものを再生し続けます。
- 1 日の上限（「Por hoy, suficiente」）、意識的な休憩、集中モード、PIN 付きの子どもプロフィールを設定できます。連続記録や、長く見させるための仕掛けはありません。

<p align="center"><img src="docs/img/por-que.jpg" width="41%" alt="この動画が表示される理由：おすすめの裏にある実際の数字"> <img src="docs/img/tu-algoritmo.jpg" width="58%" alt="あなたのアルゴリズム：個人アルゴリズム、学習、自動改善、ニューラルネットワーク、Brota に選ばせる、の各スイッチ"></p>

<p align="center"><img src="docs/img/algoritmo.jpg" width="80%" alt="アルゴリズムの成長：正答率の曲線と、すべてのつながりを描いたニューラルネットワーク"><br><em>アルゴリズムの成長（サンプルデータ）。</em></p>

## YouTube はオプション

Brota は 3 つの取得元から動画を集めます。どれを使うかは 設定 → 「動画の取得元」 で選べます。

- **YouTube**：[yt-dlp](https://github.com/yt-dlp/yt-dlp) を使います。Brota は yt-dlp を自動で最新に保ちます。1 日 1 回 PyPI から新しい版をダウンロードし、SHA-256 の指紋を確認して、次に起動したときに使います。その版が起動しなければ、同梱の版に戻ります。YouTube をオフにすると、Brota は YouTube にも Google にも接続しません。
- **[PeerTube](https://joinpeertube.org)**：何千もの独立したサーバーからなる、自由で連合型の動画ネットワーク。[SepiaSearch](https://sepiasearch.org) で検索します。成人向け動画は表示しません。
- **[Internet Archive](https://archive.org)**：クリエイティブ・コモンズのライセンスかパブリックドメインの動画だけ。

アルゴリズムはどの取得元でも同じように働きます。ホームではそれらが混ざり、各カードに取得元が表示されます。PeerTube と Internet Archive の動画は、それぞれのプレーヤーで広告なしに再生され、詳細には作者とライセンスが表示されます。

**自分たちのチャンネルのネットワーク。** Brota のチャンネルを公開にすると、あなたの Brota のアドレスを知っている人なら誰でも自分の Brota からフォローできます（Brota のチャンネル → ほかの Brota）。間にサーバーはなく、Brota どうしが直接やり取りします。

<p align="center"><img src="docs/img/fuentes.jpg" width="55%" alt="動画の取得元：YouTube、PeerTube、Internet Archive。それぞれにスイッチがあります"> <img src="docs/img/sin-youtube.jpg" width="44%" alt="YouTube をオフにしたホーム：PeerTube と Internet Archive の動画"></p>

## できること

- ホーム、検索（音声にも対応）、登録チャンネル、ショート、プレイリスト、「Seguir viendo」（続きを見る）。
- [SponsorBlock](https://sponsor.ajay.app) のコミュニティデータでスポンサー区間をスキップ。
- 登録チャンネルのストーリー。
- ローカルネットワーク内の誰とでも、写真やボイスメッセージ付きのメッセージとグループ。名前だけで使えて、アカウントも電話番号も不要です。エンドツーエンドで暗号化されています。
- WhatsApp のようなコミュニティ：複数のグループをひとつの名前でまとめ、管理者だけが書ける「お知らせ」グループがあります。
- YouTube のような自分のチャンネル：MP4、MOV、M4V、WebM、MKV、OGV はそのままアップロードでき、AVI、WMV、FLV、MPEG、3GP、TS は FFmpeg（インストール済みの場合）で MP4 に変換します。あなたの Brota の人が広告なしで登録・視聴できます。
- 他の人のアルゴリズムを 1 週間試せます。重み・スライダー・テーマ・ルールを署名付きカードとして共有し、視聴履歴は決して含みません。
- チャンネルを講座に：Brota がチャンネルの動画を基礎から応用の順に並べ、1 本ごとに問題を出します。
- `config.json` に自分の Google クライアント ID を入れれば、任意で「Google でログイン」も使えます。

| メッセージ | グループ | 1 日の上限 |
|---|---|---|
| ![チャット](docs/img/chat.jpg) | ![グループ](docs/img/grupo.jpg) | ![上限](docs/img/limite.jpg) |

## 仕組み

![](docs/arquitectura.svg)

Brota のアーキテクチャ：すべてあなたのパソコンで動き、唯一のボトルネックは YouTube へのリクエスト（1 回 1.5〜3.5 秒）です。開発者向けの詳細と測定結果は[英語の README](README.md#how-it-works-for-developers) をご覧ください。

- `server.py`：Python 標準ライブラリと [yt-dlp](https://github.com/yt-dlp/yt-dlp) だけを使う、1 ファイルのローカルサーバー。API キーなしで YouTube から動画・検索結果・チャンネルを取得し、アプリを配信します。
- `index.html`：画面のすべてを 1 ファイルに収めています。
- `app.py`：[pywebview](https://pywebview.flowrl.com) で Brota を専用ウィンドウに開きます（Windows では WebView2、macOS では WebKit）。Windows ではインストール先以外から `Brota.exe` を起動すると `%LOCALAPPDATA%\Programs\Brota` に自動でインストールされ、`Brota.exe --desinstalar` でデータを残したままアンインストールできます。Linux でウィンドウを描く仕組みがない場合は、ブラウザで開きます。
- データの保存先は、Windows が `%APPDATA%\Brota`、macOS が `~/Library/Application Support/Brota`、Linux が `~/.local/share/Brota` です。

## 起動方法

Python 3.10 以降が必要です。Windows 10 または 11（Windows 11 には WebView2 が入っています）の場合：

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

そのあと http://localhost:8090 を開きます。`127.0.0.1` ではなく `localhost` を使ってください。`127.0.0.1` では YouTube が一部の埋め込み動画をブロックします。

macOS または Linux の場合：

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

Windows 版アプリ（`dist\Brota.exe`、自分でインストールと更新を行う単一ファイル）を作るには `construir.bat` を実行します。[Compilar Brota](.github/workflows/compilar.yml) ワークフローは GitHub のマシン上で Windows・macOS・Linux 版をビルドします。Actions タブから手動で実行するか `v*` タグを push し、その実行結果からプログラムをダウンロードしてください。macOS 版は署名されていないため、初回は右クリック →「開く」で起動します。

### スマートフォンとタブレット

- **Android（スマートフォンとタブレット）：** [Compilar Brota](.github/workflows/compilar.yml) ワークフローは `Brota-Android.apk` も作ります。端末の中で Brota 自身のサーバーを動かすので、パソコンなしで使えます。端末で APK を開いてインストールしてください（この提供元からのアプリを許可します）。デバッグ版で、Google Play は Brota のようなアプリを受け付けません。
- **iPhone と iPad：** ワークフローは iOS シミュレーター用にアプリをビルドし、Xcode プロジェクト（`Brota-iOS-Xcode.zip`）を用意します。自分の iPhone や iPad に入れるには、Xcode の入った Mac と署名用の Apple アカウントが必要です。App Store は Brota のようなアプリを受け付けません。
- **何もインストールせずに：** パソコンで Ajustes →「Brota en el navegador」をオンにし、スマートフォンやタブレットの Safari か Chrome で表示されたアドレスを開いて「ホーム画面に追加」を選びます。

Ajustes →「Brota en el navegador」をオンにすると、ネットワーク内の他の端末からブラウザで Brota を開けます。ゲストとして入るので、その人の好みはその人のブラウザに残り、あなたの側には入りません。

## 知っておきたいこと

- Brota は YouTube や Google とは関係ありません。yt-dlp で YouTube の公開ページを読み込んでいます。YouTube の利用規約とお住まいの地域の法律に沿って使う責任は利用者にあります。
- 検索内容は YouTube に届きますが、あなたのアカウントは使いません。
- 設定で YouTube をオフにすると、Brota は YouTube にも Google にも一切接続しません。
- メッセージ、写真、ボイスメッセージはエンドツーエンドで暗号化されます。あなたが使う Brota の運営者には、誰がいつ誰に送ったかは見えますが、内容は見えません。鍵はあなたの端末にあり、「メッセージ」でパスワード付きのコピーを保存できます。3.1 より前のメッセージは暗号化されないままです。

## プライバシーとデータ

Brota にはテレメトリーがありません。利用統計、クラッシュレポート、アクセス解析をどのサーバーにも送信せず、作者にも届きません。好みはあなたのパソコンで計算・保存されます。検索した内容や視聴した動画は YouTube に届きますが、あなたのアカウントは使いません。

記録されるのは 1 つだけで、ほかの人が使う Brota の場合に限ります。

| 内容 | いつ | 目的 | 法的根拠 | 保存期間 |
|---|---|---|---|---|
| 監査ログ：日時、イベント（セッションの開始と終了、ログイン失敗、管理パネルを開いたこと）、あなたの Brota ID、短縮したネットワーク（例：203.0.113.0） | ホストとして動く Brota にプロフィールがある場合 | セキュリティとモデレーション | 正当な利益（GDPR 第 6 条 1 項 f） | 90 日間、ホストのパソコンにのみ保存 |

記録しないもの：視聴した動画、検索した内容、メッセージの内容、完全な IP アドレス、名前、メールアドレス。

**保護の仕組み。** 監査ログの各行は署名され（HMAC-SHA256）、前の行とつながっているため、変更や削除があれば分かります。ある日を確認するには `python server.py verificar YYYY-MM-DD`。署名鍵がパソコンの外に出ることはなく、すべて 90 日後に自動で削除されます。

**責任者。** ほかの人が使う Brota を運営する人が、その監査ログのデータ管理者であり、連絡方法を利用者に知らせる必要があります。利用者はアクセス、訂正、削除、異議、データポータビリティを求めることができ、データ保護当局に申し立てることもできます（スペインでは AEPD、aepd.es）。

**当局からの要請。** データを提供するのは、権限のある当局から正当な要請があった場合だけで、存在するものを必要最小限に限ります。法律が許す場合は本人に知らせ、提供のたびに `python server.py entrega "当局と参照番号"` で監査ログに記録します。

法的枠組み：規則（EU）2016/679（GDPR）、スペイン組織法 3/2018（LOPDGDD）、法律 34/2002（LSSI）。このセクションはコードの動作を説明するもので、法的助言ではありません。

<p align="center"><img src="docs/img/canarias.svg" width="22" alt="カナリア諸島の旗"> グラン・カナリア島生まれ</p>

## ライセンス

[MIT](LICENSE)
