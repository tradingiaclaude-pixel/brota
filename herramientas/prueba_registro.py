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

open(server.LOG, "w", encoding="utf-8").write("x" * 200_001)
try:
    raise KeyError("rota")
except Exception:
    server.registrar("rotar")
ok(os.path.isfile(server.LOG + ".1") and "KeyError" in leer() and len(leer()) < 1000, "al pasar de 200 KB se rota: queda el anterior y el nuevo es corto")

print("Todo bien")
