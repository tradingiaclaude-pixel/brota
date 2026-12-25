# Brota no escribe encima de lo que no ha podido leer (T100): un datos.json ocupado o roto no puede acabar
# sustituido por un estado vacío. Servidor real, datos inventados en una carpeta temporal y sin internet.
import builtins, json, os, sys, tempfile, threading, time, urllib.request, urllib.error
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: ni siquiera se lee la carpeta de datos de verdad
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
httpd = server.make_server(0)
threading.Thread(target=httpd.serve_forever, daemon=True).start()
B = f"http://127.0.0.1:{httpd.server_address[1]}"
fallos = []


def ok(cond, msg):
    print(("OK  " if cond else "MAL ") + msg)
    if not cond:
        fallos.append(msg)


def ruta(nombre):
    return os.path.join(server.HOME, nombre)


def crudo(nombre="datos.json"):
    with builtins.open(ruta(nombre), "rb") as f:
        return f.read()


def siembra(texto=None):
    """Datos con contenido y con la copia del día ya hecha (lo normal después del primer guardado)."""
    texto = texto or json.dumps({"rev": 5, "claude": False, "later": [{"id": "aaaaaaaaaaa"}], "claveDeOtraVersion": 1})
    with builtins.open(ruta("datos.json"), "w", encoding="utf-8") as f:
        f.write(texto)
    os.makedirs(ruta("copias"), exist_ok=True)
    with builtins.open(ruta(os.path.join("copias", f"datos-{time.strftime('%Y-%m-%d')}.json")), "w", encoding="utf-8") as f:
        f.write("{}")
    return crudo()


def pide(path, cuerpo=None):
    r = urllib.request.Request(B + path, None if cuerpo is None else json.dumps(cuerpo).encode(), {"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=30) as x:
            return x.status, json.loads(x.read())
    except urllib.error.HTTPError as e:
        return e.code, {}


VACIO = {"history": [], "later": [], "rev": 0}
CSV = {"csv": "Channel Id,Channel Url,Channel Title\nUC" + "b" * 22 + ",http://www.youtube.com/channel/UC" + "b" * 22 + ",Canal B\n"}


def sin_permiso(nombre="datos.json"):
    """Como si otro programa lo tuviera cogido: leer ese archivo da PermissionError hasta soltar."""
    def falso(f, mode="r", *a, **k):
        if os.path.basename(str(f)) == nombre and not set(mode) & set("wax+"):
            raise PermissionError(13, "ocupado", str(f))
        return builtins.open(f, mode, *a, **k)
    server.open = falso
    return lambda: delattr(server, "open")


# 1. Sin permiso de lectura durante más de 1 s
for nombre, path, cuerpo in (("guardar un estado vacío", "/api/state", VACIO), ("importar canales", "/api/importar-subs", CSV)):
    antes = siembra()
    suelta = sin_permiso()
    try:
        cod, _ = pide(path, cuerpo)
    finally:
        suelta()
    ok(cod != 200 and crudo() == antes, f"datos ocupados, {nombre}: responde error ({cod}) y el archivo no cambia")

# 2. Con un bloqueo de verdad del sistema, que se suelta cuando ya se ha dado por ilegible
antes = siembra()
if os.name == "nt":
    import ctypes
    k = ctypes.windll.kernel32
    k.CreateFileW.restype = ctypes.c_void_p
    k.CloseHandle.argtypes = [ctypes.c_void_p]
    h = k.CreateFileW(ruta("datos.json"), 0x80000000, 0, None, 3, 0x80, None)  # leer, sin compartir
    suelta = lambda: k.CloseHandle(h)
else:
    os.chmod(ruta("datos.json"), 0)
    suelta = lambda: os.path.exists(ruta("datos.json")) and os.chmod(ruta("datos.json"), 0o600)
reloj = threading.Timer(2.5, suelta)
reloj.start()
cod, _ = pide("/api/state", VACIO)
reloj.join()
if os.name != "nt" and os.geteuid() == 0:
    print("--  como root el permiso no bloquea: caso sin comprobar")
else:
    ok(cod != 200 and crudo() == antes, f"bloqueo real de 2,5 s: responde error ({cod}) y el archivo no cambia")

# 3. Archivo roto (cortado a medias, disco lleno, editado a mano)
for texto in ('{"rev": 5, "later": [{"id": "aaaa', ""):
    antes = siembra(texto or " ")
    for f in os.listdir(server.HOME):
        if ".roto-" in f:
            os.remove(ruta(f))
    cod, _ = pide("/api/state", VACIO)
    rotos = [f for f in os.listdir(server.HOME) if f.startswith("datos.json.roto-")]
    ok(cod != 200 and crudo() == antes and len(rotos) == 1 and crudo(rotos[0]) == antes,
       f"datos rotos ({len(antes)} bytes): responde error ({cod}), no cambia y deja una copia aparte")

# 4. Lo de siempre sigue: sin archivo se empieza de cero, y lo que se puede rehacer no bloquea nada
os.remove(ruta("datos.json"))
cod, d = pide("/api/state", VACIO)
ok(cod == 200 and d.get("rev") == 1, "sin datos.json, el primer guardado funciona")
for nombre in ("config.json", os.path.join("canales", "x.json")):
    os.makedirs(os.path.dirname(ruta(nombre)), exist_ok=True)
    with builtins.open(ruta(nombre), "w", encoding="utf-8") as f:
        f.write("{roto")
    ok(server.jload(nombre.replace(os.sep, "/"), {}) == {}, f"{nombre} roto sigue dando el valor por defecto")
ok(pide("/api/state")[0] == 200, "con config.json roto, Brota sigue respondiendo")

httpd.shutdown()
print("TODO BIEN" if not fallos else f"{len(fallos)} FALLOS")
sys.exit(1 if fallos else 0)
