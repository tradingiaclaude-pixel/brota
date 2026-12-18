# Brota 1.0 - 繁體中文（es.ftl 的譯文；鍵和變數相同）
# $texto = 原樣複製的資料（資料夾、版本、錯誤）；$n = 數字。

## 側邊選單
nav-inicio = 首頁
nav-explorar = 探索
nav-buscar = 搜尋
nav-biblioteca = 收藏庫
nav-ajustes = 設定
version-pie = 版本 { $texto }

## 開啟資料時出錯
error-titulo = 無法開啟你的資料
error-sin-cambios = 我沒有更改任何內容。你的資料保存在：{ $texto }

## 歡迎
bienvenida-titulo = 你喜歡看什麼？
bienvenida-sub = 選擇 3 個主題開始
boton-empezar = 開始

## 主題（datos.json 中保存的名稱仍是西班牙文；只改變顯示的內容）
tema-musica = 音樂
tema-tecnologia = 科技
tema-cocina = 烹飪
tema-ciencia = 科學
tema-deportes = 體育
tema-viajes = 旅遊
tema-noticias = 新聞
tema-videojuegos = 電子遊戲
tema-cine = 電影
tema-naturaleza = 自然
tema-humor = 幽默
tema-aprender = 學習

## 首頁與搜尋
inicio-titulo = 首頁
inicio-vacio = 選擇主題，在這裡查看影片。
seguir-viendo = 繼續觀看
seguir-sin-titulo = 無標題影片
buscando = 搜尋中…
buscar-titulo = 搜尋
buscar-campo = 搜尋影片
orden-relevancia = 相關性
orden-recientes = 最新
filtro-cualquiera = 任意時長
filtro-corto = 4分鐘以內
filtro-medio = 4至20分鐘
filtro-largo = 20分鐘以上
sin-resultados = 沒有結果。請換個詞再試。

## 觀看影片
atras = 返回
ver-navegador = 在瀏覽器中觀看
reproductor-reproducir = 播放
reproductor-pausar = 暫停
reproductor-atrasar = 後退 10 秒
reproductor-adelantar = 快轉 10 秒
reproductor-progreso = 影片進度
reproductor-volumen = 音量
reproductor-velocidad = 播放速度
reproductor-calidad = 畫質
reproductor-calidad-automatica = 自動
reproductor-calidad-ahora = 自動（{ $texto }）
reproductor-calidad-no-hay = 此影片沒有該畫質，將以 { $texto } 播放。
reproductor-cargando = 正在載入影片…
reproductor-error = 無法在此播放該影片。
reproductor-reintentar = 重試
reproductor-sin-conexion = 無法連線。請檢查網路後重試。
reproductor-abrir-youtube = 在 YouTube 上開啟
reproductor-av1-cpu = 此影片使用 AV1，您的裝置無法用顯示卡加速解碼，可能較耗電。
ajustes-calidad = 預設畫質
me-gusta = 按讚
ver-mas-tarde = 稍後觀看
comentarios-proximamente = 留言和收聽：即將推出
abierto-navegador = 已在你的瀏覽器中開啟。
error-navegador = 無法開啟瀏覽器：{ $texto }

## 收藏庫
biblioteca-titulo = 收藏庫
historial = 歷史紀錄
n-videos = { $n } 部影片
lista-vacia = 這裡還沒有內容。

## 設定
ajustes-titulo = 設定
ajustes-tiempo = 時間
limite-diario = 每日上限
modo-noche = 夜間模式
ajustes-datos = 你的資料
datos-carpeta = Brota 將所有資料保存在你的電腦上，位置：{ $texto }
descargar-datos = 下載我的資料
borrar-historial = 清除歷史紀錄
borrar-confirmar = 要清除所有歷史紀錄嗎？此操作無法復原。
si-borrar = 是，清除
cancelar = 取消
ajustes-mas = 更多設定
idioma = 語言
idioma-auto = 自動
idioma-sin-revisar = 未審校
tu-algoritmo = 你的演算法
iniciar-google = 使用 Google 登入
explorar-shorts = Shorts
mensajes-comunidades = 訊息、社群和動態牆
ajustes-pie = Brota { $texto }
proximamente = 即將推出

## 提示與錯誤
copia-guardada = 副本已儲存到：{ $texto }
historial-borrado = 歷史紀錄已清除。「copias」資料夾中有一份今天的副本。
err-carpeta = 無法開啟資料夾：{ $texto }
err-leer = 無法讀取 datos.json（{ $texto }）。如果檔案已損壞，我已保留一份副檔名為 .roto 的副本。
err-otra-ventana = 另一個 Brota 視窗同時儲存了資料。請再試一次。
err-guardar = 無法儲存：{ $texto }
err-copiar = 無法複製你的資料：{ $texto }
err-ytdlp = 在 Brota 旁邊找不到 yt-dlp（{ $texto }）。
err-youtube = YouTube 沒有回應。請稍後再試。
err-respuesta = 我看不懂 yt-dlp 的回應。
exportar-subs = 匯出訂閱（CSV）
subs-guardadas = 訂閱已儲存到：{ $texto }
subs-ninguna = 你還沒有訂閱。
ajustes-acerca = 關於
acerca-slint = Brota 使用 Slint 建構介面。
cerrar = 關閉

## Explorar
explorar-titulo = 探索
cat-tendencias = 熱門
cat-musica = 音樂
cat-videojuegos = 遊戲
cat-noticias = 新聞
cat-deportes = 體育
cat-aprendizaje = 學習
cat-ciencia = 科學
cat-tecnologia = 科技
cat-podcasts = Podcast
cat-peliculas = 電影
cat-comedia = 喜劇
cat-cocina = 烹飪
cat-canarias = 加那利群島
quisiste-decir = 你是不是想找
ajustes-sugerencias = 搜尋建議
ajustes-sugerencias-nota = 輸入時，Brota 會把你輸入的內容傳送給 YouTube 以取得建議（「你是不是想找」也一樣）。關閉後不會傳送任何內容。
nav-suscripciones = 訂閱
subs-titulo = 訂閱
subs-importar = 從 YouTube 匯入
subs-ayuda = 匯入訂閱：在 Google Takeout 中只選「YouTube」→「訂閱」，下載 subscriptions.csv。把內容或檔案路徑貼到這裡。
subs-pega = 在此貼上 subscriptions.csv 的內容或檔案路徑
subs-hacer = 匯入
subs-importadas = 已匯入 { $n } 個頻道
subs-ya = 這些頻道已在你的訂閱中。
subs-csv-no = 這裡找不到頻道。請使用 Google Takeout 的 subscriptions.csv。
subs-vacio = 你還沒有訂閱。可以從 YouTube 匯入，或在頻道頁面訂閱。
subs-sin-novedades = 你的頻道暫時沒有新影片。
subs-nuevo = 新
ir-canal = 前往頻道
suscribirse = 訂閱
suscrito = 已訂閱
subs-no-leido = 無法讀取該檔案。
canal-vacio = 這裡還沒有內容。
subs-fuera = Brota 最多儲存 3,000 個頻道：有 { $n } 個沒有放進去。
subs-ya-n = 已存在：{ $n }

## Listas propias y canales bloqueados (B5)
listas-titulo = 你的清單
lista-nueva = 新增清單
listas-ninguna = 你還沒有清單。在任何影片上點「儲存」，然後選擇「新增清單」。
lista-nombre-titulo = 清單名稱
lista-nombre-ej = 例如：讀書時聽的音樂
lista-crear = 建立
lista-creada = 已建立清單「{ $texto }」
lista-guardado = 已儲存到「{ $texto }」
lista-quitado = 已從「{ $texto }」移除
lista-borrar = 刪除清單
lista-borrar-otra = 再點一次即可刪除
lista-no-existe = 這個清單已不存在。
lista-vacia-ficha = 清單是空的。用「儲存」加入影片。
guardar = 儲存
listo = 完成
bloquear-canal = 對這個頻道沒興趣
bloqueados-titulo = 你沒興趣的頻道
desbloquear = 解除封鎖
ninguno = 無。
ajustes-sin-shorts = 在清單中隱藏 Shorts

## Pagina del canal y globo de novedades (B3b)
canal-videos = 影片
canal-directos = 直播
canal-suscriptores = { $texto } 位訂閱者
canal-404 = 此頻道已不在 YouTube 上。
canal-quitar = 移除
canal-fallo = 無法載入此頻道。請稍後再試。
subs-novedades-aria =
    { $n ->
        [one] { $n } 部新影片
       *[other] { $n } 部新影片
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = 範例影片
captura-canal = 範例頻道
captura-descripcion = 頻道的範例簡介。\n最多顯示兩行。
