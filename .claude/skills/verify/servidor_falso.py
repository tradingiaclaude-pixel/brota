# Brota de verdad (server.py e index.html) con datos temporales y un «YouTube» falso en este ordenador, sin internet para el vídeo.
# Sirve para usar el reproductor como un usuario y romperlo a propósito (vídeo lento, caído...).
# Trampas al probar el vídeo lento: en SKILL.md.
# Uso:  python -X utf8 .claude/skills/verify/servidor_falso.py [puerto]      (Ctrl+C para cerrar)
#       python -X utf8 .claude/skills/verify/servidor_falso.py --comprobar   (arranca, se prueba solo y sale)
import json, os, shutil, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.error import HTTPError
from urllib.parse import parse_qs, urlparse
from urllib.request import Request, urlopen

casa = tempfile.mkdtemp(prefix="brota-verify-")
os.environ["BROTA_HOME"] = casa  # antes de importar: nunca se leen los datos de verdad
sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")))
import server  # noqa: E402

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")


def muestra(nombre, args):
    """20 s de vídeo o de tono. Sin ffmpeg, bytes sueltos: las rutas responden pero el vídeo no se ve."""
    ruta = os.path.join(casa, nombre)
    if shutil.which("ffmpeg"):
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", *args, "-t", "20", "-movflags", "+faststart", ruta], check=True)
    else:
        with open(ruta, "wb") as f:
            f.write(os.urandom(100_000))
    with open(ruta, "rb") as f:
        return f.read()


MEDIOS = {"/v": ("video/mp4", muestra("v.mp4", ["-f", "lavfi", "-i", "testsrc=size=640x360:rate=25", "-pix_fmt", "yuv420p"])),
          "/a": ("audio/mp4", muestra("a.m4a", ["-f", "lavfi", "-i", "sine=frequency=440", "-c:a", "aac"]))}
FALLO = {"modo": "bien", "segundos": 0, "veces": 0}


class YouTubeFalso(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        u = urlparse(self.path)
        q = {k: v[0] for k, v in parse_qs(u.query).items()}
        if u.path == "/fallo":  # /fallo?modo=lento&segundos=15&veces=1 | modo=caido&veces=99 | modo=bien
            FALLO.update(modo=q.get("modo", "bien"), segundos=float(q.get("segundos", 15)), veces=int(q.get("veces", 99)))
            return self.responde(200, "application/json", json.dumps(FALLO).encode())
        if u.path not in MEDIOS:
            return self.responde(404, "text/plain", b"")
        if FALLO["veces"] > 0 and FALLO["modo"] != "bien":
            FALLO["veces"] -= 1
            if FALLO["modo"] == "caido":
                return self.responde(403, "text/plain", b"")
            time.sleep(FALLO["segundos"])
        tipo, datos = MEDIOS[u.path]
        a, _, b = q.get("range", f"0-{len(datos) - 1}").partition("-")
        self.responde(200, tipo, datos[int(a):int(b) + 1])

    def responde(self, codigo, tipo, datos):
        try:
            self.send_response(codigo)
            self.send_header("Content-Type", tipo)
            self.send_header("Content-Length", str(len(datos)))
            self.end_headers()
            self.wfile.write(datos)
        except OSError:
            pass  # Brota ya no esperaba: justo lo que se prueba con el vídeo lento


falso = ThreadingHTTPServer(("127.0.0.1", 0), YouTubeFalso)
threading.Thread(target=falso.serve_forever, daemon=True).start()
F = f"http://127.0.0.1:{falso.server_address[1]}"

server.extraer = lambda vid, h="1080": {
    "id": vid, "title": "Vídeo inventado de prueba", "channel": "Canal inventado", "duration": 20, "description": "Datos inventados.",
    "requested_formats": [{"url": f"{F}{r}?clen={len(MEDIOS[r][1])}"} for r in ("/v", "/a")]}
server.jget = lambda *a: {}
server.ytdlp = lambda *a: ""

comprobar = "--comprobar" in sys.argv
puerto = 0 if comprobar or len(sys.argv) < 2 else int(sys.argv[1])
if puerto == 8090:
    sys.exit("El 8090 es del Brota instalado: elige otro puerto")
httpd = server.make_server(puerto)
B = f"http://127.0.0.1:{httpd.server_address[1]}"

if not comprobar:
    print(f"Brota de prueba: {B}/#/watch/aaaaaaaaaaa\nRomper el vídeo: {F}/fallo?modo=lento&segundos=15&veces=1\nDatos temporales: {casa}", flush=True)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        sys.exit(0)

threading.Thread(target=httpd.serve_forever, daemon=True).start()


def pide(url, cabeceras=None, datos=None):
    try:
        with urlopen(Request(url, data=datos, headers=cabeceras or {}), timeout=60) as r:
            return r.status, r.read()
    except HTTPError as e:
        return e.code, b""


trozo = f"{B}/api/stream?id=aaaaaaaaaaa&part=v&h=1080"
casos = [("la página carga", pide(B + "/")[0], 200),
         ("con otro nombre de equipo no contesta", pide(B + "/api/config", {"Host": "otra.example"})[0], 403),
         ("un envío que no es JSON se rechaza", pide(B + "/api/state", {"Content-Type": "text/plain"}, b"{}")[0], 415),
         ("un id raro se rechaza", pide(B + "/api/video?id=../x")[0], 400),
         ("el vídeo llega a trozos", pide(trozo, {"Range": "bytes=0-"})[0], 206),
         ("pedir más allá del final", pide(trozo, {"Range": "bytes=999999999-"})[0], 416)]
pide(F + "/fallo?modo=lento&segundos=12&veces=1")
casos.append(("un trozo lento se pide otra vez y llega", pide(trozo, {"Range": "bytes=0-"})[0], 206))
pide(F + "/fallo?modo=caido&veces=1")
casos.append(("si YouTube dice que no, sale error", pide(trozo, {"Range": "bytes=0-"})[0], 500))
for nombre, visto, esperado in casos:
    print("BIEN" if visto == esperado else "MAL ", nombre, f"(HTTP {visto}, se esperaba {esperado})")
sys.exit(0 if all(v == e for _, v, e in casos) else 1)
