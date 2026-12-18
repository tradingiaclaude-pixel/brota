# Brota 1.0 - 日本語（es.ftl の訳。キーと変数は同じ）
# $texto = そのままコピーされるデータ（フォルダ、版、エラー）。$n = 数。

## サイドメニュー
nav-inicio = ホーム
nav-explorar = 探索
nav-buscar = 検索
nav-biblioteca = ライブラリ
nav-ajustes = 設定
version-pie = バージョン { $texto }

## データを開くときのエラー
error-titulo = データを開けません
error-sin-cambios = 何も変更していません。データの保存先: { $texto }

## ようこそ
bienvenida-titulo = どんな動画が好きですか？
bienvenida-sub = 最初に3つのテーマを選んでください
boton-empezar = はじめる

## テーマ（datos.json に保存される名前はスペイン語のまま。表示だけが変わります）
tema-musica = 音楽
tema-tecnologia = テクノロジー
tema-cocina = 料理
tema-ciencia = サイエンス
tema-deportes = スポーツ
tema-viajes = 旅行
tema-noticias = ニュース
tema-videojuegos = ゲーム
tema-cine = 映画
tema-naturaleza = 自然
tema-humor = お笑い
tema-aprender = 学習

## ホームと検索
inicio-titulo = ホーム
inicio-vacio = テーマを選ぶと、ここに動画が表示されます。
seguir-viendo = 続きを見る
seguir-sin-titulo = タイトルなしの動画
buscando = 検索中…
buscar-titulo = 検索
buscar-campo = 動画を検索
orden-relevancia = 関連度
orden-recientes = 新しい順
filtro-cualquiera = すべての長さ
filtro-corto = 4分未満
filtro-medio = 4〜20分
filtro-largo = 20分以上
sin-resultados = 結果がありません。別の言葉で試してください。

## 動画の視聴
atras = 戻る
ver-navegador = ブラウザで見る
reproductor-reproducir = 再生
reproductor-pausar = 一時停止
reproductor-atrasar = 10秒戻る
reproductor-adelantar = 10秒進む
reproductor-progreso = 動画の進行状況
reproductor-volumen = 音量
reproductor-velocidad = 再生速度
reproductor-calidad = 画質
reproductor-calidad-automatica = 自動
reproductor-calidad-ahora = 自動（{ $texto }）
reproductor-calidad-no-hay = この動画にはその画質がありません。{ $texto }で再生します。
reproductor-cargando = 動画を読み込み中…
reproductor-error = この動画はここでは再生できませんでした。
reproductor-reintentar = もう一度試す
reproductor-sin-conexion = 接続できません。ネットワークを確認して、もう一度お試しください。
reproductor-abrir-youtube = YouTubeで開く
reproductor-av1-cpu = この動画はAV1形式で、お使いの端末はグラフィック支援なしで再生するため、バッテリーを多く消費する場合があります。
ajustes-calidad = 標準の画質
me-gusta = 高評価
ver-mas-tarde = 後で見る
comentarios-proximamente = コメントと再生: 近日公開
abierto-navegador = ブラウザで開きました。
error-navegador = ブラウザを開けませんでした: { $texto }

## ライブラリ
biblioteca-titulo = ライブラリ
historial = 履歴
n-videos = 動画 { $n } 本
lista-vacia = まだ何もありません。

## 設定
ajustes-titulo = 設定
ajustes-tiempo = 時間
limite-diario = 1日の上限
modo-noche = ナイトモード
ajustes-datos = あなたのデータ
datos-carpeta = Brota はすべてをお使いのパソコンに保存します。保存先: { $texto }
descargar-datos = データをダウンロード
borrar-historial = 履歴を削除
borrar-confirmar = 履歴をすべて削除しますか？元に戻せません。
si-borrar = はい、削除します
cancelar = キャンセル
ajustes-mas = その他の設定
idioma = 言語
idioma-auto = 自動
idioma-sin-revisar = 未確認
tu-algoritmo = あなたのアルゴリズム
iniciar-google = Google でサインイン
explorar-shorts = Shorts
mensajes-comunidades = メッセージ、コミュニティ、ウォール
ajustes-pie = Brota { $texto }
proximamente = 近日公開

## 通知とエラー
copia-guardada = コピーを保存しました: { $texto }
historial-borrado = 履歴を削除しました。今日のコピーが「copias」フォルダにあります。
err-carpeta = データフォルダを開けません: { $texto }
err-leer = datos.json を読めませんでした（{ $texto }）。壊れていた場合は、.roto の拡張子でコピーを残しました。
err-otra-ventana = 別の Brota ウィンドウが同時に保存しました。もう一度お試しください。
err-guardar = 保存できませんでした: { $texto }
err-copiar = データをコピーできませんでした: { $texto }
err-ytdlp = Brota の隣に yt-dlp が見つかりません（{ $texto }）。
err-youtube = YouTube から応答がありません。しばらくしてからお試しください。
err-respuesta = yt-dlp の応答を理解できませんでした。
exportar-subs = 登録チャンネルをエクスポート（CSV）
subs-guardadas = 登録チャンネルを保存しました: { $texto }
subs-ninguna = 登録チャンネルはまだありません。
ajustes-acerca = このアプリについて
acerca-slint = Brota は画面の表示に Slint を使っています。
cerrar = 閉じる

## Explorar
explorar-titulo = 探索
cat-tendencias = トレンド
cat-musica = 音楽
cat-videojuegos = ゲーム
cat-noticias = ニュース
cat-deportes = スポーツ
cat-aprendizaje = 学習
cat-ciencia = 科学
cat-tecnologia = テクノロジー
cat-podcasts = ポッドキャスト
cat-peliculas = 映画
cat-comedia = コメディ
cat-cocina = 料理
cat-canarias = カナリア諸島
quisiste-decir = もしかして:
ajustes-sugerencias = 検索候補
ajustes-sugerencias-nota = 入力中、Brota は入力した文字を YouTube に送って候補を取得します（「もしかして」にも使います）。オフにすると何も送信されません。
nav-suscripciones = 登録チャンネル
subs-titulo = 登録チャンネル
subs-importar = YouTube から取り込む
subs-ayuda = 登録チャンネルを取り込むには、Google Takeout で「YouTube」→「登録チャンネル」だけを選び、subscriptions.csv をダウンロードします。その内容かファイルの場所をここに貼り付けてください。
subs-pega = subscriptions.csv の内容かファイルの場所をここに貼り付け
subs-hacer = 取り込む
subs-importadas = { $n } チャンネルを取り込みました
subs-ya = これらのチャンネルはすでに登録されています。
subs-csv-no = チャンネルが見つかりません。Google Takeout の subscriptions.csv を使ってください。
subs-vacio = 登録チャンネルはまだありません。YouTube から取り込むか、チャンネルのページで登録してください。
subs-sin-novedades = 今は新しい動画がありません。
subs-nuevo = 新着
ir-canal = チャンネルへ
suscribirse = 登録する
suscrito = 登録済み
subs-no-leido = ファイルを読めませんでした。
canal-vacio = まだ何もありません。
subs-fuera = Brota は最大 3,000 チャンネルまで保存します。{ $n } チャンネルは入りませんでした。
subs-ya-n = すでにあった数：{ $n }

## Listas propias y canales bloqueados (B5)
listas-titulo = あなたのリスト
lista-nueva = 新しいリスト
listas-ninguna = まだリストがありません。動画の「保存」を押して「新しいリスト」を選んでください。
lista-nombre-titulo = リスト名
lista-nombre-ej = 例：勉強用の音楽
lista-crear = 作成
lista-creada = リスト「{ $texto }」を作成しました
lista-guardado = 「{ $texto }」に保存しました
lista-quitado = 「{ $texto }」から削除しました
lista-borrar = リストを削除
lista-borrar-otra = もう一度押すと削除します
lista-no-existe = このリストはもうありません。
lista-vacia-ficha = リストは空です。「保存」で動画を追加してください。
guardar = 保存
listo = 完了
bloquear-canal = このチャンネルに興味がない
bloqueados-titulo = 興味のないチャンネル
desbloquear = ブロック解除
ninguno = なし。
ajustes-sin-shorts = リストでShortsを非表示

## Pagina del canal y globo de novedades (B3b)
canal-videos = 動画
canal-directos = ライブ
canal-suscriptores = チャンネル登録者 { $texto } 人
canal-404 = このチャンネルは YouTube から削除されました。
canal-quitar = 削除
canal-fallo = チャンネルを読み込めませんでした。しばらくしてからもう一度お試しください。
subs-novedades-aria =
    { $n ->
        [one] 新しい動画 { $n } 本
       *[other] 新しい動画 { $n } 本
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = サンプル動画
captura-canal = サンプルチャンネル
captura-descripcion = チャンネルの説明のサンプルです。\n最大で2行まで表示されます。
