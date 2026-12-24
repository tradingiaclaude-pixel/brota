# brota.log: apunta los fallos sin direcciones, correos ni rutas del equipo; no repite el mismo fallo cada segundo y se rota.
# Usa una carpeta temporal: no toca datos reales.
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()
import server

ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg) or (cond or sys.exit(1))
if os.path.isfile(server.LOG):
    os.remove(server.LOG)  # lo que apuntó la importación de yt-dlp (puede no estar instalado aquí)
leer = lambda: open(server.LOG, encoding="utf-8").read() if os.path.isfile(server.LOG) else ""

try:
    raise OSError("no se puede abrir https://ejemplo.org/video?token=SECRETO de ana@example.com en " + os.path.join(server.HOME, "datos.json"))
except Exception:
    server.registrar("prueba")
t = leer()
ok("OSError" in t and "prueba" in t, "un fallo queda apuntado con su tipo y dónde pasó")
ok("SECRETO" not in t and "ejemplo.org" not in t and "ana@example.com" not in t, "sin direcciones web ni correos")
ok(server.HOME not in t and "[datos]" in t, "sin la ruta de la carpeta de datos")
ok(len(t.splitlines()) == 1, "una línea por fallo")

try:
    raise OSError("otra vez")
except Exception:
    server.registrar("prueba")
ok(len(leer().splitlines()) == 1, "el mismo fallo no se apunta más de una vez por minuto")
try:
    raise ValueError("otro distinto")
except Exception:
    server.registrar("prueba")
ok(len(leer().splitlines()) == 2, "un fallo distinto sí")

server.registrar("fuera de un except")  # sin fallo en curso: no hace nada ni da error
ok(len(leer().splitlines()) == 2, "sin fallo en curso no escribe")

casos = [r"D:\Fotos privadas\ana.jpg", r"\\nas\familia\nomina.pdf", "/mnt/disco2/diario secreto.txt", "E:/copias/banco.csv"]
for n, ruta in enumerate(casos):  # otro disco, red o carpeta fuera de la de datos y la del usuario: entre comillas y sin ellas
    for error in (OSError(2, "No such file or directory", ruta), ValueError("no puedo leer " + ruta)):
        server._LOG_ULTIMO.clear()
        os.remove(server.LOG)
        try:
            raise error
        except Exception:
            server.registrar(f"caso {n}")
        t = leer()
        partes = ("Fotos", "privadas", "ana.jpg", "nas", "familia", "nomina", "disco2", "diario", "secreto", "copias", "banco")
        ok("[ruta]" in t and not any(p in t for p in partes), f"sin la ruta del caso {n}: {t.strip()[20:]}")
propia = OSError(2, "No such file or directory", os.path.join(server.HOME, "carpeta", "brota.db"))
ok("[datos]" in server.sin_rutas(str(propia)) and "brota.db" in server.sin_rutas(str(propia)), "lo de la carpeta de datos conserva el nombre del archivo")
ok(server.sin_rutas("1 / 2 y/o nada") == "1 / 2 y/o nada", "una barra suelta no es una ruta")

open(server.LOG, "w", encoding="utf-8").write("x" * 200_001)
try:
    raise KeyError("rota")
except Exception:
    server.registrar("rotar")
ok(os.path.isfile(server.LOG + ".1") and "KeyError" in leer() and len(leer()) < 1000, "al pasar de 200 KB se rota: queda el anterior y el nuevo es corto")

# «Tus datos»: descargar y borrar el registro, solo desde este equipo y desde la propia página
import threading, urllib.request
from functools import partial
httpd = server.ThreadingHTTPServer(("127.0.0.1", 0), partial(server.Handler, directory=server.BASE))
threading.Thread(target=httpd.serve_forever, daemon=True).start()
def pedir(ruta, datos=None, **cabeceras):
    try:
        with urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{httpd.server_address[1]}{ruta}", data=datos, headers=cabeceras), timeout=20) as r:
            return r.status, r.read().decode("utf-8")
    except urllib.error.HTTPError as e:
        return e.code, ""
codigo, texto = pedir("/api/registro")
ok(codigo == 200 and "KeyError" in texto and "xxx" in texto, "se descarga entero, el anterior y el nuevo")
ajena = {"Sec-Fetch-Site": "cross-site", "Content-Type": "application/json"}
ok(pedir("/api/registro", **ajena)[0] == 403 and pedir("/api/registro/borrar", b"{}", **ajena)[0] == 403 and leer(), "otra web no puede ni leerlo ni borrarlo")
json_ = {"Content-Type": "application/json"}
de_verdad = server.Handler.guest
server.Handler.guest = lambda self: True
ok(pedir("/api/registro")[0] == 403 and pedir("/api/registro/borrar", b"{}", **json_)[0] == 403 and leer(), "un invitado tampoco")
server.Handler.guest = de_verdad
ok(pedir("/api/registro/borrar", b"{}", **json_)[0] == 200 and not os.path.exists(server.LOG) and not os.path.exists(server.LOG + ".1"), "borrar quita el registro y el anterior")
ok(pedir("/api/registro") == (200, ""), "sin registro se descarga vacío")
httpd.shutdown()

# cambiar de página corta la conexión a medias: eso no es un fallo de Brota y no se apunta
import socket, struct, time
entro, sigue, acabo = threading.Event(), threading.Event(), threading.Event()
class Vigilado(server.Handler):
    def finish(self):
        super().finish()
        acabo.set()
httpd = server.ThreadingHTTPServer(("127.0.0.1", 0), partial(Vigilado, directory=server.BASE))
httpd.handle_error = lambda *a: acabo.set()
threading.Thread(target=httpd.serve_forever, daemon=True).start()
def cortar_a_medias(sugerir):
    for e in (entro, sigue, acabo):
        e.clear()
    server._LOG_ULTIMO.clear()
    server.suggest = sugerir
    c = socket.create_connection(("127.0.0.1", httpd.server_address[1]), timeout=10)
    c.sendall(f"GET /api/suggest?q=a HTTP/1.1\r\nHost: 127.0.0.1:{httpd.server_address[1]}\r\n\r\n".encode())
    ok(entro.wait(10), "la petición llega")
    c.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("hh" if os.name == "nt" else "ii", 1, 0))
    c.close()  # corte en seco, como el navegador al cambiar de página
    time.sleep(0.2)
    sigue.set()
    ok(acabo.wait(10), "el servidor termina la petición")
def lenta(q, lang):
    entro.set()
    sigue.wait(10)
    return ["x" * 1000]
def falla(q, lang):
    entro.set()
    sigue.wait(10)
    raise ConnectionAbortedError("YouTube ha cortado")
cortar_a_medias(lenta)
ok(leer() == "", "una conexión cortada por el navegador no se apunta: " + leer().strip()[20:])
cortar_a_medias(falla)
ok("ConnectionAbortedError: YouTube ha cortado" in leer(), "el mismo tipo de error sí se apunta si viene de otra parte, aunque el navegador ya no esté")
httpd.shutdown()

print("Todo bien")
