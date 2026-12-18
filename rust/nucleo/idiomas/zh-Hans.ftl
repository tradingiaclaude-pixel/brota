# Brota 1.0 - 简体中文（es.ftl 的译文；键和变量相同）
# $texto = 原样复制的数据（文件夹、版本、错误）；$n = 数字。

## 侧边菜单
nav-inicio = 首页
nav-explorar = 探索
nav-buscar = 搜索
nav-biblioteca = 收藏库
nav-ajustes = 设置
version-pie = 版本 { $texto }

## 打开数据时出错
error-titulo = 无法打开你的数据
error-sin-cambios = 我没有更改任何内容。你的数据保存在：{ $texto }

## 欢迎
bienvenida-titulo = 你喜欢看什么？
bienvenida-sub = 选择 3 个主题开始
boton-empezar = 开始

## 主题（datos.json 中保存的名称仍是西班牙语；只改变显示的内容）
tema-musica = 音乐
tema-tecnologia = 科技
tema-cocina = 烹饪
tema-ciencia = 科学
tema-deportes = 体育
tema-viajes = 旅行
tema-noticias = 新闻
tema-videojuegos = 电子游戏
tema-cine = 电影
tema-naturaleza = 自然
tema-humor = 幽默
tema-aprender = 学习

## 首页和搜索
inicio-titulo = 首页
inicio-vacio = 选择主题，在这里查看视频。
seguir-viendo = 继续观看
seguir-sin-titulo = 无标题视频
buscando = 搜索中…
buscar-titulo = 搜索
buscar-campo = 搜索视频
orden-relevancia = 相关性
orden-recientes = 最新
filtro-cualquiera = 任意时长
filtro-corto = 4分钟以内
filtro-medio = 4至20分钟
filtro-largo = 20分钟以上
sin-resultados = 没有结果。请换个词试试。

## 观看视频
atras = 返回
ver-navegador = 在浏览器中观看
reproductor-reproducir = 播放
reproductor-pausar = 暂停
reproductor-atrasar = 后退 10 秒
reproductor-adelantar = 快进 10 秒
reproductor-progreso = 视频进度
reproductor-volumen = 音量
reproductor-velocidad = 播放速度
reproductor-calidad = 画质
reproductor-calidad-automatica = 自动
reproductor-calidad-ahora = 自动（{ $texto }）
reproductor-calidad-no-hay = 此视频没有该画质，将以 { $texto } 播放。
reproductor-cargando = 正在加载视频…
reproductor-error = 无法在此播放该视频。
reproductor-reintentar = 重试
reproductor-sin-conexion = 无法连接。请检查网络后重试。
reproductor-abrir-youtube = 在 YouTube 上打开
reproductor-av1-cpu = 此视频使用 AV1，您的设备无法用显卡加速解码，可能更耗电。
ajustes-calidad = 默认画质
me-gusta = 点赞
ver-mas-tarde = 稍后观看
comentarios-proximamente = 评论和收听：即将推出
abierto-navegador = 已在你的浏览器中打开。
error-navegador = 无法打开浏览器：{ $texto }

## 收藏库
biblioteca-titulo = 收藏库
historial = 历史记录
n-videos = { $n } 个视频
lista-vacia = 这里还没有内容。

## 设置
ajustes-titulo = 设置
ajustes-tiempo = 时间
limite-diario = 每日限额
modo-noche = 夜间模式
ajustes-datos = 你的数据
datos-carpeta = Brota 将所有数据保存在你的电脑上，位置：{ $texto }
descargar-datos = 下载我的数据
borrar-historial = 清除历史记录
borrar-confirmar = 要清除所有历史记录吗？此操作无法撤销。
si-borrar = 是，清除
cancelar = 取消
ajustes-mas = 更多设置
idioma = 语言
idioma-auto = 自动
idioma-sin-revisar = 未审校
tu-algoritmo = 你的算法
iniciar-google = 使用 Google 登录
explorar-shorts = Shorts
mensajes-comunidades = 消息、社区和动态墙
ajustes-pie = Brota { $texto }
proximamente = 即将推出

## 提示和错误
copia-guardada = 副本已保存到：{ $texto }
historial-borrado = 历史记录已清除。“copias”文件夹中有一份今天的副本。
err-carpeta = 无法打开数据文件夹：{ $texto }
err-leer = 无法读取 datos.json（{ $texto }）。如果文件已损坏，我已保留一份扩展名为 .roto 的副本。
err-otra-ventana = 另一个 Brota 窗口同时保存了数据。请再试一次。
err-guardar = 无法保存：{ $texto }
err-copiar = 无法复制你的数据：{ $texto }
err-ytdlp = 在 Brota 旁边找不到 yt-dlp（{ $texto }）。
err-youtube = YouTube 没有响应。请稍后再试。
err-respuesta = 我无法理解 yt-dlp 的返回结果。
exportar-subs = 导出订阅（CSV）
subs-guardadas = 订阅已保存到：{ $texto }
subs-ninguna = 你还没有订阅。
ajustes-acerca = 关于
acerca-slint = Brota 使用 Slint 构建界面。
cerrar = 关闭

## Explorar
explorar-titulo = 探索
cat-tendencias = 热门
cat-musica = 音乐
cat-videojuegos = 游戏
cat-noticias = 新闻
cat-deportes = 体育
cat-aprendizaje = 学习
cat-ciencia = 科学
cat-tecnologia = 科技
cat-podcasts = 播客
cat-peliculas = 电影
cat-comedia = 喜剧
cat-cocina = 烹饪
cat-canarias = 加那利群岛
quisiste-decir = 你是不是想找
ajustes-sugerencias = 搜索建议
ajustes-sugerencias-nota = 输入时，Brota 会把你输入的内容发送给 YouTube 以获取建议（“你是不是想找”也一样）。关闭后不会发送任何内容。
nav-suscripciones = 订阅
subs-titulo = 订阅
subs-importar = 从 YouTube 导入
subs-ayuda = 导入订阅：在 Google Takeout 里只选“YouTube”→“订阅”，下载 subscriptions.csv。把内容或文件路径粘贴到这里。
subs-pega = 在此粘贴 subscriptions.csv 的内容或文件路径
subs-hacer = 导入
subs-importadas = 已导入 { $n } 个频道
subs-ya = 这些频道已在你的订阅中。
subs-csv-no = 这里没有找到频道。请使用 Google Takeout 的 subscriptions.csv。
subs-vacio = 你还没有订阅。可以从 YouTube 导入，或在频道页面订阅。
subs-sin-novedades = 你的频道暂时没有新视频。
subs-nuevo = 新
ir-canal = 前往频道
suscribirse = 订阅
suscrito = 已订阅
subs-no-leido = 无法读取该文件。
canal-vacio = 这里还没有内容。
subs-fuera = Brota 最多保存 3,000 个频道：有 { $n } 个没有放进去。
subs-ya-n = 已存在：{ $n }

## Listas propias y canales bloqueados (B5)
listas-titulo = 你的列表
lista-nueva = 新建列表
listas-ninguna = 你还没有列表。在任意视频上点“保存”，然后选择“新建列表”。
lista-nombre-titulo = 列表名称
lista-nombre-ej = 例如：学习时听的音乐
lista-crear = 创建
lista-creada = 已创建列表“{ $texto }”
lista-guardado = 已保存到“{ $texto }”
lista-quitado = 已从“{ $texto }”移除
lista-borrar = 删除列表
lista-borrar-otra = 再点一次即可删除
lista-no-existe = 这个列表已不存在。
lista-vacia-ficha = 列表为空。用“保存”添加视频。
guardar = 保存
listo = 完成
bloquear-canal = 不感兴趣的频道
bloqueados-titulo = 你不感兴趣的频道
desbloquear = 取消屏蔽
ninguno = 无。
ajustes-sin-shorts = 在列表中隐藏 Shorts

## Pagina del canal y globo de novedades (B3b)
canal-videos = 视频
canal-directos = 直播
canal-suscriptores = { $texto } 位订阅者
canal-404 = 此频道已不在 YouTube 上。
canal-quitar = 移除
canal-fallo = 无法加载该频道。请稍后再试。
subs-novedades-aria =
    { $n ->
        [one] { $n } 个新视频
       *[other] { $n } 个新视频
    }
# Textos de ejemplo solo para las capturas de pantalla (CI)
captura-video = 示例视频
captura-canal = 示例频道
captura-descripcion = 频道的示例简介。\n最多显示两行。
