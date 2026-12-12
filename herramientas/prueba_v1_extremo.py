# Prueba de punta a punta del recorrido de la actualizacion: 3.8.1 («Buscar actualizaciones») -> Brota.exe de la v1 -> se instala sola -> abre con los datos.
# Windows. Usa el server.py REAL de la 3.8.1 con una GitHub FALSA que sirve el Brota.exe de la v1 recien compilado, y carpetas temporales:
# LOCALAPPDATA, APPDATA y USERPROFILE apuntan a una carpeta de prueba, asi que no toca nada del usuario. (En un PC con Brota de verdad, no la lances: usa la CI.)
# Uso: python prueba_v1_extremo.py <Brota.exe de la v1>
import hashlib, io, json, os, subprocess, sys, tempfile, shutil, threading, time
from unittest import mock

EXE = os.path.abspath(sys.argv[1])
BASE = tempfile.mkdtemp(prefix="brota-e2e-")
LOCAL, ROAM, HOME = (os.path.join(BASE, d) for d in ("Local", "Roaming", "User"))
for d in (LOCAL, ROAM, os.path.join(HOME, "Desktop"), os.path.join(ROAM, r"Microsoft\Windows\Start Menu\Programs")):
    os.makedirs(d, exist_ok=True)
os.environ.update(LOCALAPPDATA=LOCAL, APPDATA=ROAM, USERPROFILE=HOME, BROTA_SALIR=os.path.join(BASE, "arranque.txt"))
for v in ("BROTA_HOME", "BROTA_SIN_INSTALAR", "BROTA_AUTOPRUEBA"):
    os.environ.pop(v, None)
AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(AQUI))
import server  # el de la 3.8.1

ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg, flush=True) or (cond or sys.exit(1))
sha = lambda b: hashlib.sha256(b).hexdigest()
DATOS = os.path.join(ROAM, "Brota")
server.HOME = DATOS  # (abierto desde el codigo, server.py usaria su propia carpeta: se fija a la de prueba)
server.NOTA = os.path.join(BASE, "nota", "Brota.md")  # la nota de Obsidian de verdad no se toca
subprocess.run([sys.executable, os.path.join(AQUI, "..", "rust", "herramientas", "crear_datos_prueba.py"), DATOS], check=True)


def instantanea():
    r = {}
    for raiz, _, fs in os.walk(DATOS):
        for f in fs:
            p = os.path.join(raiz, f)
            r[os.path.relpath(p, DATOS)] = sha(open(p, "rb").read())
    return r


antes = instantanea()
ok(len(antes) >= 8, f"datos de prueba creados ({len(antes)} archivos)")

# la «GitHub» falsa sirve la v1 de verdad
contenido = open(EXE, "rb").read()
class Resp(io.BytesIO):
    def __enter__(self): return self
    def __exit__(self, *a): self.close()
api = {"tag_name": "v1.0.0", "draft": False, "prerelease": False, "assets": [{"name": "Brota.exe", "size": len(contenido), "digest": "sha256:" + sha(contenido)}]}
class Falso:
    def open(self, req, timeout=0):
        if req.full_url == server.ACT_API:
            return Resp(json.dumps(api).encode())
        ok(req.full_url.endswith("/v1.0.0/Brota.exe"), "la descarga pide exactamente Brota.exe de la v1.0.0")
        return Resp(contenido)
server.ACT_OPENER = Falso()
salidas = []
with mock.patch.object(server, "act_tipo", lambda: "exe"), mock.patch.object(server, "act_salir", lambda: salidas.append(1)):
    server.ACT_CACHE.clear()
    info = server.act_buscar(True)
    ok(info.get("hay") and info["ultima"] == "1.0.0" and info["actual"] == "3.8.1" and info["tipo"] == "exe", "3.8.1 ofrece la v1.0.0 (Brota.exe)")
    api_vieja = dict(api, tag_name="v3.8.0"); api_ant = api; api = api_vieja
    server.ACT_CACHE.clear(); ok(server.act_buscar(True).get("hay") is False, "no ofrece bajar a la 3.8.0")
    api = api_ant; server.ACT_CACHE.clear()
    est = server.act_empezar()  # lo mismo que hace el boton
    for _ in range(120):
        if server.ACT["estado"] in ("listo", "error"):
            break
        time.sleep(0.5)
    ok(server.ACT["estado"] == "listo", f"el boton descarga, comprueba y lanza el exe (estado: {server.ACT})")
    time.sleep(2)
    ok(salidas == [1], "la 3.8.1 se cierra despues de lanzar la nueva (act_salir)")

DEST = os.path.join(LOCAL, "Programs", "Brota", "Brota.exe")
for _ in range(120):
    if os.path.exists(DEST) and os.path.exists(os.environ["BROTA_SALIR"]):
        break
    time.sleep(0.5)
ok(os.path.exists(DEST) and sha(open(DEST, "rb").read()) == sha(contenido), "la v1 se instalo sola en Programs\\Brota (sin administrador), identica a la descargada")
ok(os.path.exists(os.environ["BROTA_SALIR"]), "la copia instalada arranco y pinto la ventana")
lnks = [os.path.join(ROAM, r"Microsoft\Windows\Start Menu\Programs\Brota.lnk"), os.path.join(HOME, "Desktop", "Brota.lnk")]
ok(all(os.path.exists(l) for l in lnks), "accesos directos de Inicio y Escritorio")
clave = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Brota"
q = subprocess.run(["reg", "query", clave, "/v", "UninstallString"], capture_output=True, text=True)
ok(q.returncode == 0 and "--desinstalar" in q.stdout, "figura en «Aplicaciones instaladas»")
d = instantanea()
ok(all(d.get(k) == v for k, v in antes.items()), "los datos de antes siguen byte a byte iguales")

# yt-dlp: lo baja con la huella comprobada
r = subprocess.run([DEST, "--preparar-ytdlp"], capture_output=True, text=True, timeout=300)
ruta = r.stdout.strip()
ok(r.returncode == 0 and os.path.isfile(ruta) and ruta.startswith(DATOS), f"yt-dlp preparado en la carpeta de datos: {ruta or r.stderr}")
ok(sha(open(ruta, "rb").read()) == "ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5", "con la huella oficial de la 2026.12.06")
v = subprocess.run([ruta, "--version"], capture_output=True, text=True, timeout=60)
ok(v.stdout.strip() == "2026.12.06", "yt-dlp responde con su version")
b = subprocess.run([ruta, "--flat-playlist", "-J", "--no-warnings", "ytsearch3:musica relajante"], capture_output=True, text=True, timeout=120)
ok(b.returncode == 0 and len(json.loads(b.stdout)["entries"]) > 0, "yt-dlp encuentra videos de verdad")
d = instantanea()
ok(all(d.get(k) == v for k, v in antes.items()), "tras bajar yt-dlp, los datos de antes siguen iguales")

# desinstalar: quita lo instalado y deja los datos
subprocess.run([DEST, "--desinstalar"], timeout=60)
for _ in range(40):
    if not os.path.exists(os.path.dirname(DEST)):
        break
    time.sleep(0.5)
ok(not os.path.exists(os.path.dirname(DEST)), "--desinstalar quita la carpeta instalada")
ok(not any(os.path.exists(l) for l in lnks), "y los accesos directos")
ok(subprocess.run(["reg", "query", clave], capture_output=True).returncode != 0, "y su entrada de «Aplicaciones instaladas»")
d = instantanea()
ok(all(d.get(k) == v for k, v in antes.items()), "los datos siguen intactos tras desinstalar")
shutil.rmtree(BASE, ignore_errors=True)
print("PUNTA A PUNTA OK")
