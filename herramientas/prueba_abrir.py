"""Abrir Brota cuando el puerto ya lo tiene alguien: tiene que salir Brota pronto y no quedarse ningún programa de más.
Arranca app.py de verdad, sin ventana y con un navegador de mentira que solo apunta la dirección. Sin internet y con datos vacíos.
    python -X utf8 herramientas/prueba_abrir.py"""
import http.client, json, os, shutil, socket, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, HTTPServer

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, RAIZ)
CASA = tempfile.mkdtemp(prefix="brota-abrir-")
os.environ["BROTA_HOME"] = CASA
import server  # noqa: E402

MAL = []
SIN_RED = "import sys, server; server.actualizar_ytdlp = server.mantenimiento = lambda *a: None; "
# el programa que se abre: app.py tal cual, como si estuviera instalado y sin pywebview
APP = SIN_RED + ("import app, webbrowser; server.FROZEN = True; sys.modules['webview'] = None; reg = sys.argv[1]; "
                 "webbrowser.open = lambda u: open(reg, 'a').write(u + '\\n'); app.abrir()")
# el Brota que ya tiene el puerto: con otra versión si se pide; se cierra solo tras contestar N veces a /api/config
DUENO = SIN_RED + """
import os, threading, time
version, veces, tras = sys.argv[1], int(sys.argv[2]), float(sys.argv[3])
server.VERSION = version
h = server.make_server(server.PORT); n = [0]; get = h.RequestHandlerClass.func.do_GET
def do_GET(self):
    get(self)
    if self.path == '/api/config':
        n[0] += 1
        if n[0] == veces: threading.Timer(tras, os._exit, (0,)).start()
h.RequestHandlerClass.func.do_GET = do_GET
print('listo', flush=True); h.serve_forever()
"""


def ok(c, que):
    print(("OK  " if c else "MAL ") + que)
    if not c:
        MAL.append(que)


def libre():
    while True:
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            p = s.getsockname()[1]
        if p < 50000:
            return p


def python(codigo, port, *args, **kw):
    casa = tempfile.mkdtemp(dir=CASA)
    return subprocess.Popen([sys.executable, "-X", "utf8", "-c", codigo, *map(str, args)], cwd=RAIZ, stderr=subprocess.DEVNULL,
                            env={**os.environ, "BROTA_HOME": casa, "BROTA_PORT": str(port)}, **kw)


def version_en(url):  # lo que vería quien mira esa dirección
    for host in ("127.0.0.1", "::1"):  # las dos son localhost: el navegador prueba ambas
        try:
            c = http.client.HTTPConnection(host, int(url.split(":")[2].split("/")[0]), timeout=2)
            c.request("GET", "/api/config")
            return json.loads(c.getresponse().read())["version"]
        except (OSError, ValueError, KeyError, TypeError, http.client.HTTPException):
            pass
    return None


def abre(port, segundos=14, veces=1):
    """Abre Brota y devuelve (programa, [(segundos, dirección)])."""
    reg = os.path.join(tempfile.mkdtemp(dir=CASA), "reg")
    open(reg, "w").close()
    t = time.monotonic()
    p, vistas = python(APP, port, reg), []
    while time.monotonic() - t < segundos and len(vistas) < veces:
        time.sleep(.05)
        vistas += [(time.monotonic() - t, u) for u in open(reg).read().split()[len(vistas):]]
    return p, vistas


def acaba(p, segundos):
    try:
        p.wait(segundos)
        return True
    except subprocess.TimeoutExpired:
        return False


def caso(nombre, tope, espera, sobra=None, **kw):
    """Abre, mira que salga Brota antes del tope y, si no le toca quedarse, que termine solo."""
    p, vistas = abre(caso.port, **kw)
    s, url = vistas[-1] if vistas else (99, "")
    v = version_en(url) if url else None
    ok(v == espera and s < tope, f"{nombre}: {f'{s:.1f} s' if vistas else 'no abre nada'}, sale {v or 'una página que no va'}" + ("" if url.startswith(f"http://localhost:{caso.port}/") else " en otro puerto"))
    if sobra is not None:
        ok(acaba(p, sobra), f"{nombre}: no deja un programa de más")
    return p, url


class Ajeno(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200), self.end_headers(), self.wfile.write(b"<h1>Otro programa</h1>")

    def log_message(self, *a):
        pass


procesos = []
try:
    YO = server.VERSION

    caso.port = libre()
    a, _ = caso("puerto libre", 6, YO)
    b, _ = caso("ya abierto, misma versión", 6, YO, sobra=4)
    procesos += [a, b]
    ok(a.poll() is None, "el primero sigue en marcha")

    def dueno(version, veces=0, tras=0):
        caso.port = libre()
        d = python(DUENO, caso.port, version, veces, tras, stdout=subprocess.PIPE)
        d.stdout.readline()
        procesos.append(d)
        return d

    d = dueno("3.8.4")
    procesos.append(caso("lo tiene otra versión que no se cierra", 6, "3.8.4", sobra=18)[0])
    ok(d.poll() is None, "y a esa no se la cierra")

    dueno("3.8.4", 1, 1)  # se está actualizando: la vieja se va al momento
    procesos.append(caso("otra versión que se cierra al momento", 6, YO)[0])

    dueno("3.8.4", 1, 5)  # la vieja tarda en irse: primero se ve ella y después la nueva
    procesos.append(caso("otra versión que tarda en cerrarse", 9, YO, veces=2)[0])

    dueno(YO, 1, .3)  # contesta que está y se cierra justo después
    procesos.append(caso("la misma versión se cierra mientras se abre", 6, YO, veces=2)[0])

    with socket.socket() as mudo:  # acepta la llamada y no contesta nunca
        caso.port = libre()
        mudo.bind(("127.0.0.1", caso.port)), mudo.listen(50)
        p, url = caso("lo tiene uno colgado", 8, YO)
        q, otra = caso("colgado, al abrir otra vez", 8, YO, sobra=4)
        procesos += [p, q]
        ok(url == otra, "y las dos veces es el mismo Brota")

    caso.port = libre()
    web = HTTPServer(("127.0.0.1", caso.port), Ajeno)
    threading.Thread(target=web.serve_forever, daemon=True).start()
    procesos.append(caso("lo tiene otro programa", 6, YO)[0])
    web.shutdown(), web.server_close()

    with socket.socket() as corta:  # un programa que no habla como una web
        caso.port = libre()
        corta.bind(("127.0.0.1", caso.port)), corta.listen(50)

        def saluda():
            try:
                while True:
                    c = corta.accept()[0]
                    c.sendall(b"SSH-2.0-nada\r\n"), c.close()
            except OSError:
                pass
        threading.Thread(target=saluda, daemon=True).start()
        procesos.append(caso("lo tiene algo que no es una web", 9, YO)[0])

    if sys.platform.startswith("linux"):  # recién actualizado: la 3.8.4 se acaba de cerrar y Linux guarda su puerto un minuto
        caso.port = libre()
        vieja = type("Vieja", (HTTPServer,), {"allow_reuse_address": False})(("127.0.0.1", caso.port), Ajeno)
        threading.Thread(target=vieja.serve_forever, daemon=True).start()
        for _ in range(5):
            c = http.client.HTTPConnection("127.0.0.1", caso.port)
            c.request("GET", "/"), c.getresponse().read(), c.close()
        vieja.shutdown(), vieja.server_close()
        try:
            server.make_server(caso.port).server_close()
            ok(False, "la prueba no ha conseguido dejar el puerto como lo deja la 3.8.4")
        except OSError:
            pass
        p, url = caso("recién cerrada la 3.8.4", 3, YO)
        procesos.append(p)
        ok(url.startswith(f"http://localhost:{caso.port}/"), "y en la misma dirección, que es donde el navegador guarda tus pesos")
        procesos.append(caso("recién cerrada la 3.8.4, al abrir otra vez", 4, YO, sobra=4)[0])
finally:
    for p in procesos:
        p.kill()
        p.wait()
    shutil.rmtree(CASA, ignore_errors=True)
print(f"{len(MAL)} fallos" if MAL else "Todo bien")
sys.exit(bool(MAL))
