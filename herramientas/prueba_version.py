"""La versión sale de UN sitio (server.VERSION). Comprueba que app.py la usa para «Aplicaciones instaladas»
(DisplayVersion) y que version.txt (la versión del archivo Brota.exe) y el pie de la app (index.html) dicen lo mismo."""
import os, re, sys

RAIZ = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
leer = lambda n: open(os.path.join(RAIZ, n), encoding="utf-8").read()
fallos = []
vers = re.search(r'^VERSION = "([0-9]+\.[0-9]+\.[0-9]+)"', leer("server.py"), re.M).group(1)
app = leer("app.py")
m = re.search(r'^const VERSION = "([^"]*)";', leer("index.html"), re.M)
if not m or m.group(1) != vers: fallos.append(f"index.html: VERSION es {m and m.group(1)}, no {vers}")
if re.search(r'"DisplayVersion":\s*"', app): fallos.append("app.py lleva DisplayVersion escrito a mano")
if not re.search(r'"DisplayVersion":\s*server\.VERSION', app): fallos.append("app.py no saca DisplayVersion de server.VERSION")
vt = leer("version.txt")
n = tuple(int(x) for x in vers.split("."))
for clave in ("FileVersion", "ProductVersion"):
    if f"StringStruct('{clave}', '{vers}')" not in vt: fallos.append(f"version.txt: {clave} no es {vers}")
if f"filevers=({n[0]}, {n[1]}, {n[2]}, 0)" not in vt or f"prodvers=({n[0]}, {n[1]}, {n[2]}, 0)" not in vt:
    fallos.append(f"version.txt: filevers/prodvers no son {vers}")
for f in fallos: print("FALLA", f)
if fallos: sys.exit(1)
print(f"OK  server.VERSION {vers} = app.py (DisplayVersion) = version.txt = index.html")
