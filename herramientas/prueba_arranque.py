# Arranque del vídeo: líneas «fase» en brota.log sin datos del vídeo, segundo intento si un trozo no llega y aviso de la página.
# Uso: python -X utf8 herramientas/prueba_arranque.py   (sin internet)
import io, json, os, shutil, sys, tempfile, threading
from functools import partial
from http.server import ThreadingHTTPServer
from urllib.error import HTTPError
from urllib.request import Request, urlopen as pide_local

casa = tempfile.mkdtemp(prefix="brota-arranque-")
os.environ["BROTA_HOME"] = casa
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server  # noqa: E402


def ok(c, que):
    print(("ok: " if c else "FALLA: ") + que)
    if not c:
        sys.exit(1)


leer = lambda: open(server.LOG, encoding="utf-8").read() if os.path.isfile(server.LOG) else ""
ordenes, fallos, pedidos = [], [], []


def youtube(*args):
    ordenes.append(args)
    return {"requested_formats": [{"url": "https://video.invalid/v?clen=4"}, {"url": "https://video.invalid/a?clen=4"}]}


def trozo(req, timeout=None):
    pedidos.append(timeout)
    if fallos:
        raise fallos.pop()
    return io.BytesIO(b"abcd")


server.jget, server.urlopen = youtube, trozo
srv = ThreadingHTTPServer(("127.0.0.1", 0), partial(server.Handler, directory=server.BASE))
threading.Thread(target=srv.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{srv.server_address[1]}"


def pedir(ruta, datos=None):
    r = Request(base + ruta, data=datos, headers={"Content-Type": "application/json"} if datos is not None else {})
    try:
        with pide_local(r, timeout=20) as x:
            return x.status, x.read()
    except HTTPError as e:
        return e.code, b""


ruta = "/api/stream?id=abcdefghijk&part=v&h=1440"
fallos.append(TimeoutError("timed out"))
ok(pedir(ruta) == (206, b"abcd") and len(pedidos) == 2, "un trozo que no llega se pide otra vez y el vídeo sigue")
ok(max(pedidos) <= 10, "cada intento espera 10 s como mucho")
ok("--socket-timeout" in ordenes[0], "la extracción no espera 20 s a una conexión muda")
ok(pedir("/api/fase", b'{"ms": 8600}')[0] == 200, "la página apunta cuánto tardó en verse")
ok(pedir("/api/fase", b'{"ms": 40000, "oculta": true}')[0] == 200, "y si la ventana estaba oculta")
for malo in (b'{"ms": "1"}', b'{"ms": -1}', b'{"ms": true}', b'{}', b'{"ms": 1e99}'):
    ok(pedir("/api/fase", malo)[0] == 400, f"no apunta {malo.decode()}")
log = leer()
for paso in ("fase datos_video:", "fase primer_byte:", "fase reproduccion: 8600 ms", "fase reproduccion: 40000 ms (ventana oculta)"):
    ok(paso in log, "brota.log tiene «" + paso + "»")
ok("abcdefghijk" not in log and "video.invalid" not in log, "sin identificadores ni direcciones")
srv.shutdown()
shutil.rmtree(casa, ignore_errors=True)
