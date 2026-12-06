"""Mide dónde se va el tiempo en Brota (el cuello de botella). Pocas peticiones y de una en una, para no molestar a YouTube.

  .venv\\Scripts\\python.exe herramientas/medir.py [ID_DE_VÍDEO]

Cada fila: qué se mide, cuánto tarda y de dónde sale el tiempo. Los datos son los de desarrollo (junto al código), no los tuyos.
"""
import json, os, sys, tempfile, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server  # noqa: E402

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
VID = sys.argv[1] if len(sys.argv) > 1 else "jNQXAC9IVRw"  # «Me at the zoo», el primer vídeo de YouTube: corto y siempre disponible


def t(nombre, fn):
    t0 = time.perf_counter()
    r = fn()
    ms = (time.perf_counter() - t0) * 1000
    print(f"{nombre:<48} {ms:8.0f} ms")
    return r, ms


def comprobar():  # sin YouTube: la ficha y los dos trozos del reproductor, pedidos a la vez, comparten una sola extracción
    import threading
    real, n = server.jget, []
    server.jget = lambda *a: (n.append(a), time.sleep(0.3), {"title": "T", "requested_formats": [{"url": "v"}, {"url": "a"}]})[2]
    hilos = [threading.Thread(target=f) for f in (lambda: server.video("z" * 11, "1440"), lambda: server.extraer("z" * 11, "1440"), lambda: server.extraer("z" * 11, "1440"))]
    [x.start() for x in hilos]; [x.join() for x in hilos]
    server.jget = real
    assert len(n) == 1, f"{len(n)} extracciones para un vídeo"
    print("Comprobación: ficha + vídeo directo a la vez = 1 extracción  OK\n")


comprobar()
print(f"yt-dlp {server.yt_dlp.version.__version__ if server.yt_dlp else '(ejecutable suelto)'} · vídeo {VID}\n")
t("Buscar 20 vídeos (yt-dlp, lista plana)", lambda: server.search("documental naturaleza", 20, ""))
_, ficha = t("Abrir un vídeo: ficha (una extracción de yt-dlp)", lambda: server.video(VID))
f, _ = t("  y su vídeo directo 1080p (de la misma extracción)", lambda: server.extraer(VID).get("requested_formats") or [])
espera = max([x.get("available_at") or 0 for x in f] or [0]) - time.time()
print(f"{'  espera de YouTube antes de dar el enlace':<48} {max(0, espera) * 1000:8.0f} ms")
print(f"{'  enlaces directos (imagen + sonido)':<48} {len([x for x in f if x.get('url')]):8d}")
t("La misma ficha otra vez (caché en memoria, 10 min)", lambda: server.video(VID))
t("Comentarios (otra extracción, aparte)", lambda: server.comments(VID))

# Lo local: guardar tu estado y servir la página
estado = server.jload("datos.json", server.EMPTY) or server.EMPTY
server.HOME = tempfile.mkdtemp()
t(f"Guardar tu estado ({len(json.dumps(estado)) // 1024} KB, JSON atómico)", lambda: server.jsave("datos.json", estado))
pagina = open(os.path.join(os.path.dirname(server.__file__), "index.html"), encoding="utf-8").read()
print(f"{'Tamaño de index.html (se carga una vez)':<48} {len(pagina.encode()) // 1024:8d} KB")
