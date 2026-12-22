# Lado Python de `tests/buscar.rs` y `tests/video.rs`: levanta el servidor de verdad (server.py) en este ordenador, con una carpeta de datos
# temporal, y le hace las mismas peticiones que la prueba hace a Rust. Nada sale a internet: yt-dlp y las otras dos
# fuentes contestan lo que dice cada caso. Uso: buscar_python.py <server.py> <casos.json> <salida.json>
import hashlib, http.client, importlib.util, io, json, os, socket, sys, tempfile, threading
from functools import partial

ruta_servidor, ruta_casos, ruta_salida = sys.argv[1:4]
casa = tempfile.mkdtemp(prefix="brota-prueba-")
os.environ["BROTA_HOME"] = casa
spec = importlib.util.spec_from_file_location("server", ruta_servidor)
server = importlib.util.module_from_spec(spec)
spec.loader.exec_module(server)
if os.path.abspath(server.HOME) != os.path.abspath(casa):
    sys.exit("server.py no usa la carpeta temporal")

caso, llamadas = {}, []


def responde(tabla, texto):
    return next((r for trozo, r in tabla if trozo in texto), None)


def ytdlp(*args):
    llamadas.append(["yt", list(args)])
    return responde(caso["yt"], " ".join(args)) or ""


class Cuerpo(io.BytesIO):
    def __init__(self, datos, anotar):
        super().__init__(datos)
        self.anotar = anotar

    def read(self, n=-1):
        self.anotar.append(n)
        return super().read(n)


def urlopen(req, timeout=None):
    if req.full_url.startswith("http://127.0.0.1:"):  # el servidor de mentira de tests/stream.rs: se baja de verdad
        return urlopen_real(req, timeout=timeout)
    anotado = ["http", req.full_url, req.get_header("User-agent"), timeout]
    llamadas.append(anotado)
    datos = responde(caso["http"], req.full_url)
    if datos is None:
        raise OSError("fuente caida")
    return Cuerpo(datos.encode("utf-8"), anotado)


dns = socket.getaddrinfo


def getaddrinfo(host, port, *a, **k):
    if host == "127.0.0.1":
        return dns(host, port, *a, **k)
    if host not in caso.get("ips", {}):
        raise socket.gaierror("nombre inventado sin direccion")
    return [(None, None, None, "", (ip, port)) for ip in caso["ips"][host]]


urlopen_real = server.urlopen
server.ytdlp, server.urlopen, socket.getaddrinfo = ytdlp, urlopen, getaddrinfo
srv = server.ThreadingHTTPServer(("127.0.0.1", 0), partial(server.Handler, directory=server.BASE))
threading.Thread(target=srv.serve_forever, daemon=True).start()

with open(ruta_casos, encoding="utf-8") as f:
    casos = json.load(f)
salida = []
for c in casos:
    caso.clear()
    caso.update(c)
    server.CACHE.clear()
    server.GUEST_HITS.clear()
    with open(os.path.join(casa, "config.json"), "w", encoding="utf-8") as f:
        json.dump({"web": c["invitado"]}, f)
    respuestas = []
    for _ in range(c["veces"]):
        llamadas.clear()
        con = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=30)
        cabeceras = {"Range": c["rango"]} if c.get("rango") is not None else {}
        if c.get("cookies"):  # una por vez, en orden
            cabeceras["Cookie"] = c["cookies"][_ % len(c["cookies"])]
        con.request("GET", c["ruta"], headers=cabeceras)
        r = con.getresponse()
        bruto = r.read()
        cuerpo = bruto.decode("utf-8", "replace")
        cabeceras = {k: r.getheader(k) for k in ("Content-Type", "Content-Length", "Accept-Ranges", "Content-Range", "Location")}
        con.close()
        respuestas.append({"codigo": r.status, "cuerpo": cuerpo, "llamadas": list(llamadas), "cabeceras": cabeceras, "sha256": hashlib.sha256(bruto).hexdigest()})
    salida.append(respuestas)
srv.shutdown()
with open(ruta_salida, "w", encoding="utf-8") as f:
    json.dump(salida, f)
