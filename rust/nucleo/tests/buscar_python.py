# Lado Python de `tests/buscar.rs` y `tests/video.rs`: levanta el servidor de verdad (server.py) en este ordenador, con una carpeta de datos
# temporal, y le hace las mismas peticiones que la prueba hace a Rust. Nada sale a internet: yt-dlp y las otras dos
# fuentes contestan lo que dice cada caso. Con "pasos" (tests/rutas.rs), cada caso hace varias peticiones distintas sin
# vaciar la memoria entre ellas. Uso: buscar_python.py <server.py> <casos.json> <salida.json>
import hashlib, http.client, importlib.util, io, json, os, socket, sys, tempfile, threading, time, urllib.error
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
    n = len(llamadas)  # en los casos de canal (tests/rutas.rs) solo hay llamadas a yt-dlp: sus avisos y respuestas van en orden
    llamadas.append(["yt", list(args)])
    for linea in (caso.get("avisos", []) + [""] * (n + 1))[n].splitlines():
        if linea.startswith("WARNING:"):
            server._Mudo().warning(linea)
        elif linea.startswith("ERROR:"):
            server.ULTIMO.error = linea
    if caso.get("lento") and caso["lento"] in " ".join(args):  # el titulo traducido tarda: la lista sale antes
        time.sleep(0.5)
    if "en_orden" in caso:
        return (caso["en_orden"] + [""] * (n + 1))[n]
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
        raise urllib.error.URLError("fuente caida")  # como sin conexion (es un OSError)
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


class Manejador(server.Handler):
    """El de siempre, pero al acabar lee lo que quede del cuerpo: si se cierra con algo sin leer, Windows a veces corta la conexión
    antes de que llegue la respuesta (WinError 10053) y la prueba falla sin motivo."""
    def finish(self):
        try:
            self.wfile.flush()
            self.connection.shutdown(socket.SHUT_WR)
            self.connection.settimeout(5)
            while self.connection.recv(65536):
                pass
        except OSError:
            pass
        super().finish()


srv = server.ThreadingHTTPServer(("127.0.0.1", 0), partial(Manejador, directory=server.BASE))
threading.Thread(target=srv.serve_forever, daemon=True).start()

def apuntado():
    """Lo que ha quedado en brota.log, sin fecha ni mensaje: «donde: Tipo», sin repetir."""
    ruta = os.path.join(casa, "brota.log")
    if not os.path.exists(ruta):
        return []
    with open(ruta, encoding="utf-8") as f:
        return sorted({": ".join(l[20:].rstrip("\n").split(": ")[:2]) for l in f})


def pasos(c):
    llamadas.clear()
    respuestas = []
    for p in c["pasos"]:
        limite = time.time() + 20
        while p.get("espera") and None in list(server.TITULOS.values()) and time.time() < limite:
            time.sleep(0.02)
        con = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=30)
        con.request(p.get("metodo", "GET"), p["ruta"], body=p.get("cuerpo"), headers=p.get("cabeceras", {}))
        r = con.getresponse()
        bruto = r.read()
        cabeceras = {k: r.getheader(k) for k in ("Content-Type", "Content-Disposition")}
        con.close()
        respuestas.append({"codigo": r.status, "cuerpo": bruto.decode("utf-8", "replace"), "cabeceras": cabeceras,
                           "registro": sorted(n for n in os.listdir(casa) if n.startswith("brota.log"))})
    time.sleep(0.8 if c.get("lento") else 0)
    return {"pasos": respuestas, "llamadas": list(llamadas), "apuntado": apuntado()}


with open(ruta_casos, encoding="utf-8") as f:
    casos = json.load(f)
salida = []
for c in casos:
    caso.clear()
    caso.update(c)
    server.CACHE.clear()
    server.GUEST_HITS.clear()
    server.TITULOS.clear()
    server._LOG_ULTIMO.clear()  # cada caso apunta lo suyo
    with open(os.path.join(casa, "config.json"), "w", encoding="utf-8") as f:
        json.dump({"web": c["invitado"]}, f)
    for nombre, texto in c.get("archivos", {}).items():
        ruta = os.path.join(casa, nombre)
        os.makedirs(os.path.dirname(ruta), exist_ok=True)
        with open(ruta, "w", encoding="utf-8", newline="") as f:
            f.write(texto)
    server.LAN.pop("httpd", None)
    if c.get("red"):  # solo lo que mira /api/config: que la red de casa está abierta
        server.LAN["httpd"] = True
    for nombre in ("brota.log", "brota.log.1"):
        ruta = os.path.join(casa, nombre)
        if os.path.exists(ruta):
            os.remove(ruta)
        if nombre in c.get("registro", {}):
            with open(ruta, "w", encoding="utf-8", newline="") as f:
                f.write(c["registro"][nombre])
    if "pasos" in c:
        salida.append(pasos(c))
        continue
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
