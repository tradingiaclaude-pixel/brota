# Prueba de robustez de Brota 3.6: búsqueda en Internet Archive, conversión de vídeos, límites a invitados,
# /api/fed, yt-dlp a medias y el paso a calidad normal sin pedir dos veces a YouTube.
# No sale a internet: lo que habla con YouTube, PyPI o Archive.org se sustituye por respuestas inventadas. Datos en una carpeta temporal.
import io, json, os, sys, tempfile, threading, time, urllib.request, urllib.error
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: ni siquiera se lee la carpeta de datos de verdad
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
server.HOME = tempfile.mkdtemp()
server.MANT["x"] = 1
httpd = server.make_server(8097); threading.Thread(target=httpd.serve_forever, daemon=True).start()
B = "http://127.0.0.1:8097"
ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg)
fallos = []
_ok = ok
ok = lambda cond, msg: (_ok(cond, msg), None if cond else fallos.append(msg))[0]


class SinRedirigir(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


def pide(path, cab=None):
    op = urllib.request.build_opener(SinRedirigir)
    try:
        r = op.open(urllib.request.Request(B + path, headers=cab or {}))
        return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


# --- Internet Archive: la búsqueda no se deja torcer y la licencia se vuelve a comprobar ---
pedidas = []
def falso_ia(url, *a, **k):
    pedidas.append(url)
    return {"response": {"docs": [
        {"identifier": "bueno", "title": "Libre", "licenseurl": "http://creativecommons.org/licenses/by/4.0/"},
        {"identifier": "dominio", "title": "Público", "licenseurl": ["https://creativecommons.org/publicdomain/mark/1.0/"]},
        {"identifier": "ajeno", "title": "Con derechos", "licenseurl": "http://example.com/todos-los-derechos"},
        {"identifier": "sinlicencia", "title": "Sin dato"},
        {"identifier": "../raro", "title": "Id raro", "licenseurl": "creativecommons"}]}}
server.leer_json = falso_ia
r = server.archivo('creator:"x" OR *:* AND (mediatype:software) -foo', 5)
ok([x["id"] for x in r] == ["ia~bueno", "ia~dominio"], "Archive.org: solo se quedan los vídeos con licencia Creative Commons o dominio público")
from urllib.parse import unquote
q = unquote(pedidas[-1].split("q=")[1].split("&")[0])
ok(all(c not in q.split(" AND mediatype")[0] for c in ':"*-') and "mediatype:movies AND" in q, f"la búsqueda se manda solo con palabras, sin operadores de Lucene: {q[:60]}")
ok(server.archivo('":*()', 5) == [] and len(pedidas) == 1, "una búsqueda sin ninguna palabra no llama a Archive.org")

# --- Conversión: una a la vez y la miniatura se saca sin el candado de los datos ---
os.makedirs(os.path.join(server.HOME, "videos"), exist_ok=True)
os.makedirs(os.path.join(server.HOME, "media"), exist_ok=True)
server.FFMPEG = "ffmpeg-falso"
activos, maximo, candado_en_poster = [0], [0], []
def falso_run(cmd, *a, **k):
    destino = cmd[-1]
    activos[0] += 1; maximo[0] = max(maximo[0], activos[0]); time.sleep(0.15)
    open(destino, "wb").write(b"mp4"); activos[0] -= 1
    return type("R", (), {"returncode": 0})()
def falso_poster(video):
    candado_en_poster.append(server.DB_LOCK.locked())
    nombre = f"p{len(candado_en_poster)}.jpg"; open(os.path.join(server.HOME, "media", nombre), "wb").write(b"jpg")
    return nombre
run_real, poster_real = server.subprocess.run, server.poster_ffmpeg
server.subprocess.run = falso_run; server.poster_ffmpeg = falso_poster
server.jsave("canales_brota.json", {"u1": {"name": "Canal", "videos": [
    {"id": "v1", "estado": "convirtiendo", "poster": ""}, {"id": "v2", "estado": "convirtiendo", "poster": "tiene.jpg"}, {"id": "v3", "estado": "convirtiendo", "poster": ""}]}})
for v in ("v1", "v2", "v3"):
    open(os.path.join(server.HOME, "videos", v + ".avi"), "wb").write(b"avi")
hilos = [threading.Thread(target=server.convertir, args=(os.path.join(server.HOME, "videos", v + ".avi"), v)) for v in ("v1", "v2", "v3")]
[h.start() for h in hilos]; [h.join() for h in hilos]
vs = {v["id"]: v for v in server.jload("canales_brota.json", {})["u1"]["videos"]}
ok(maximo[0] == 1, "tres conversiones a la vez: ffmpeg solo trabaja con una")
ok(candado_en_poster and not any(candado_en_poster), "la miniatura se saca con el candado de los datos libre")
ok(all(v["estado"] == "listo" for v in vs.values()) and vs["v1"]["poster"] and vs["v3"]["poster"] and vs["v2"]["poster"] == "tiene.jpg", "los tres vídeos quedan listos; el que ya tenía miniatura la conserva")
sobran = [f for f in os.listdir(os.path.join(server.HOME, "media")) if f.endswith(".jpg") and f not in (vs["v1"]["poster"], vs["v3"]["poster"])]
ok(not sobran, "la miniatura que no hizo falta se borra")
server.subprocess.run, server.poster_ffmpeg = run_real, poster_real

# --- Invitados: tope por minuto y, a la vez, como mucho los que dice el semáforo ---
server.Handler.guest = lambda self: True
vivos, pico = [0], [0]
def lenta(*a, **k):
    vivos[0] += 1; pico[0] = max(pico[0], vivos[0]); time.sleep(0.3); vivos[0] -= 1
    return []
server.buscar = lenta
server.GUEST_HITS.clear(); server.GUEST_SEM = threading.BoundedSemaphore(2)
res = []
hs = [threading.Thread(target=lambda: res.append(pide("/api/search?q=a")[0])) for _ in range(6)]
[h.start() for h in hs]; [h.join() for h in hs]
ok(res == [200] * 6 and pico[0] == 2, f"6 invitados buscando a la vez: se atienden de 2 en 2 y todos reciben respuesta (pico {pico[0]})")
server.buscar = lambda *a, **k: []
server.GUEST_HITS.clear()
codigos = [pide("/api/search?q=a")[0] for _ in range(42)]
ok(codigos[:40] == [200] * 40 and codigos[40:] == [429, 429], "un invitado puede hacer 40 búsquedas por minuto; la 41 recibe «demasiadas»")
# invitado que escribe: chat, comunidades y muro tienen tope (60 por minuto); la 61 recibe 429 aunque aún no tenga cuenta
def escribe(path):
    try:
        return urllib.request.urlopen(urllib.request.Request(B + path, data=b"{}", headers={"Content-Type": "application/json"})).status
    except urllib.error.HTTPError as e:
        return e.code
server.GUEST_HITS.clear()
cods = [escribe("/api/muro") for _ in range(62)]
ok(429 not in cods[:60] and cods[60:] == [429, 429], "un invitado que escribe: 60 por minuto en el muro; la 61 recibe «demasiadas»")
ok(escribe("/api/chat") == 429 and escribe("/api/comunidad") == 429, "el tope de escritura vale igual para chat y comunidades")
server.GUEST_HITS.clear()
hs = [threading.Thread(target=lambda: [server.guest_cupo("w:x", 50) for _ in range(20)]) for _ in range(10)]
[h.start() for h in hs]; [h.join() for h in hs]
ok(len(server.GUEST_HITS["w:x"]) == 50, "con muchos hilos a la vez el tope no se cuela: 200 intentos, 50 pasan")
server.Handler.guest = lambda self: False
server.GUEST_HITS.clear()
ok(all(pide("/api/search?q=a")[0] == 200 for _ in range(45)), "el dueño del Brota no tiene tope")

# --- /api/fed: una web ajena no puede usar tu Brota para mirar otras direcciones ---
server.leer_json = lambda *a, **k: {"canales": []}
u = "/api/fed?u=http://192.168.1.50:8090"
ok(pide(u, {"Sec-Fetch-Site": "cross-site"})[0] == 403, "/api/fed pedido desde otra web: 403")
ok(pide(u, {"Sec-Fetch-Site": "same-origin"})[0] == 200, "/api/fed pedido por la propia Brota: 200")
ok(pide(u)[0] == 200, "/api/fed pedido por una herramienta local (sin cabecera): 200")
ok(pide("/api/fed?u=http://a/b/c", {"Sec-Fetch-Site": "same-origin"})[0] == 400, "una dirección que no es de otro Brota: 400")

# --- yt-dlp: versión fija, encendida de fábrica y apagable en Ajustes; a medias no deja nada y apagada ni se llama a internet ---
import types
yt_real = server.yt_dlp
server.yt_dlp = types.SimpleNamespace(version=types.SimpleNamespace(__version__="2020.1.1"))  # una más vieja que la fijada, sin depender de tenerla instalada
server.YTDIR = os.path.join(server.HOME, "ytdlp"); os.makedirs(server.YTDIR)
class Resp:
    def __init__(s, n): s.n = n
    def read(s, k): return b"x" * min(k, s.n)
    def __enter__(s): return s
    def __exit__(s, *a): pass
pedidas_pypi = []
def pypi(url, *a, **k):
    pedidas_pypi.append(url)
    return {"urls": [{"packagetype": "bdist_wheel", "filename": "x-1-py3-none-any.whl", "url": "http://x/w", "digests": {"sha256": "0" * 64}}]}
server.leer_json = pypi
cfgp = os.path.join(server.HOME, "config.json")
guarda = lambda d: json.dump(d, open(cfgp, "w"))
guarda({"ytdlp_ok": False})
server.bajar_ytdlp()
ok(pedidas_pypi == [], "apagado en Ajustes, yt-dlp no se baja ni se llama a PyPI")
ok(server.ytd_info()["auto"] is False and server.ytd_info()["fija"] == server.YTDLP_FIJA, "Ajustes: apagado se ve apagado, con la versión fija a la vista")
guarda({})
ok(server.ytd_info()["auto"] is True, "Ajustes: de fábrica (sin tocar nada) está encendido")
for tam, texto in ((1 << 20, "huella"), (61 << 20, "pesa más")):
    server.urlopen = lambda *a, tam=tam, **k: Resp(tam)
    try:
        server.bajar_ytdlp(); error = ""
    except Exception as e:
        error = str(e)
    ok(texto in error and os.listdir(server.YTDIR) == [], f"yt-dlp {'con huella mala' if texto == 'huella' else 'demasiado grande'}: no se instala, se explica y no queda carpeta a medias")
ok(pedidas_pypi[0].endswith(f"/yt-dlp/{server.YTDLP_FIJA}/json"), "encendido de fábrica pide justo la versión fijada de yt-dlp, no «la última»")
os.makedirs(os.path.join(server.YTDIR, server.YTDLP_FIJA))
pedidas_pypi.clear(); server.bajar_ytdlp()
ok(pedidas_pypi == [], "si la versión fijada ya está bajada, no se vuelve a llamar a internet")
open(os.path.join(server.YTDIR, "actual.txt"), "w").write("9999.1.1")
os.makedirs(os.path.join(server.YTDIR, "9999.1.1"))
ok(server._ytdlp_bajada() == "", "una yt-dlp bajada de otra versión (de antes de fijarla) se ignora")
open(os.path.join(server.YTDIR, "actual.txt"), "w").write(server.YTDLP_FIJA)
ok(server._ytdlp_bajada() == os.path.join(server.YTDIR, server.YTDLP_FIJA), "la fijada, encendido de fábrica, es la que se usa")
guarda({})
ok(server._ytdlp_bajada() == os.path.join(server.YTDIR, server.YTDLP_FIJA), "quien ya tenía la fijada bajada de antes (sin decir que no) no la pierde")
server.YT_EXTRA = server._ytdlp_bajada()
ok(server.ytd_info()["auto"] is True, "y Ajustes la muestra como activada")
server.YT_EXTRA = ""
guarda({"ytdlp_ok": False})
ok(server._ytdlp_bajada() == "", "apagado en Ajustes: vuelve la que trae Brota")
guarda({"ytdlp_auto": False})
ok(server._ytdlp_bajada() == "", "el «no» de antes («no mantener al día») se respeta")
guarda({})
server.yt_dlp = yt_real

# --- Calidad normal tras fallar la alta: se reutiliza la extracción ---
llamadas = []
server.ytdlp = lambda *a: llamadas.append(a) or "https://v.example/18.mp4"
server.extraer = lambda vid, h="1080": {"url": "https://v.example/b.mp4", "protocol": "https", "available_at": 0}
s, cab, _ = pide("/api/stream?id=jNQXAC9IVRw&h=1080")
ok(s == 302 and cab["Location"] == "https://v.example/b.mp4" and not llamadas, "sin imagen y sonido por separado: se usa el mismo enlace de la extracción, sin pedir otra vez a YouTube")
server.extraer = lambda vid, h="1080": {"requested_formats": [{"url": "a"}, {"url": "b"}], "url": "https://v.example/b.mp4"}
s, cab, _ = pide("/api/stream?id=jNQXAC9IVRw&h=1080")
ok(s == 302 and cab["Location"] == "https://v.example/18.mp4" and len(llamadas) == 1, "con alta calidad disponible, la normal sigue siendo el archivo de 360p de siempre")
llamadas.clear()
server.extraer = lambda vid, h="1080": {"url": "https://v.example/manifest.m3u8", "protocol": "m3u8_native"}
s, cab, _ = pide("/api/stream?id=jNQXAC9IVRw&h=1080")
ok(s == 302 and len(llamadas) == 1, "si lo único que hay es una lista m3u8 (no se reproduce en un <video>), se pide el archivo de siempre")
llamadas.clear()
s, cab, _ = pide("/api/stream?id=jNQXAC9IVRw")
ok(s == 302 and len(llamadas) == 1, "sin &h= (oyente de audio, vistas previas) el camino de siempre no cambia")

# --- canal: si el vídeo no entra (no hay canal), la miniatura que se sacó con ffmpeg no se queda suelta en media/ ---
import http.cookiejar
json.dump({"google_client_id": "prueba"}, open(os.path.join(server.HOME, "config.json"), "w"))
server.google_user = lambda c: {"sub": "9", "email": "z@x.com", "name": "Zoe", "picture": ""}
op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
def post(path, body):
    try:
        return op.open(urllib.request.Request(B + path, data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})).status
    except urllib.error.HTTPError as e:
        return e.code
post("/api/login", {"credential": "x"})
os.makedirs(os.path.join(server.HOME, "media"), exist_ok=True)
def falsa_miniatura(video):
    open(os.path.join(server.HOME, "media", "suelta.jpg"), "wb").write(b"x")
    return "suelta.jpg"
server.poster_ffmpeg, server.FFMPEG = falsa_miniatura, "ffmpeg"
server.SUBIDAS["v1.mp4"] = {"sub": "9", "estado": "listo"}
cod = post("/api/canalb", {"video": {"archivo": "v1.mp4", "title": "Hola"}})
ok(cod == 400 and not os.path.exists(os.path.join(server.HOME, "media", "suelta.jpg")), "sin canal: «Crea antes tu canal» y la miniatura sacada se borra")

# --- la página principal: gzip, ETag y 304 ---
import gzip as _gz
orig = open(os.path.join(server.BASE, "index.html"), "rb").read()
cod, cab, cuerpo = pide("/", {"Accept-Encoding": "gzip"})
ok(cod == 200 and cab["Content-Encoding"] == "gzip" and _gz.decompress(cuerpo) == orig and len(cuerpo) < len(orig) // 2, "index.html se sirve en gzip, idéntica al descomprimirla y mucho más pequeña")
cod, cab2, cuerpo = pide("/")
ok(cod == 200 and cab2.get("Content-Encoding") is None and cuerpo == orig, "sin Accept-Encoding se sirve tal cual")
cod, cab3, cuerpo = pide("/", {"If-None-Match": cab["ETag"], "Accept-Encoding": "gzip"})
ok(cod == 304 and cuerpo == b"", "con el mismo ETag contesta 304 sin cuerpo")
cod, _, cuerpo = pide("/index.html", {"If-None-Match": '"otro"'})
ok(cod == 200 and cuerpo == orig, "con otro ETag manda la página entera")
ok(cab["Cache-Control"] == "no-cache" and cab["Vary"] == "Accept-Encoding", "sigue con no-cache (pregunta siempre) y Vary")

print("\nTodo bien" if not fallos else f"\n{len(fallos)} fallo(s)")
sys.exit(1 if fallos else 0)
