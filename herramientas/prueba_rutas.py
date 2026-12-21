# Prueba de rutas: en desarrollo, en pruebas o con BROTA_HOME, Brota no escribe NADA fuera de la carpeta temporal
# (la nota de Obsidian de verdad incluida). Usa una carpeta de usuario inventada: aunque falle, no toca datos reales.
# Cada caso corre en un proceso aparte, porque las rutas se calculan al importar server.py.
import json, os, shutil, subprocess, sys, tempfile

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HIJO = r'''
import json, os, sys, tempfile, threading, urllib.request
tempfile.gettempdir()  # Python escribe un archivo de sondeo en la carpeta temporal la primera vez: antes de vigilar
raiz, permitido, caso = sys.argv[1:4]
fuera = []
def vigilar(ev, a):  # apunta cada escritura, borrado o cambio de nombre fuera de la carpeta permitida
    if ev == "open" and isinstance(a[0], str) and (a[2] or 0) & (os.O_WRONLY | os.O_RDWR | os.O_CREAT):
        rutas = [a[0]]
    elif ev in ("os.remove", "os.mkdir", "os.rmdir"):
        rutas = [a[0]]
    elif ev in ("os.rename", "shutil.copyfile"):
        rutas = [a[1]]
    else:
        return
    for r in rutas:
        r = os.path.normcase(os.path.abspath(os.fsdecode(r)))
        if r != os.devnull and not r.startswith(os.path.normcase(permitido) + os.sep) and not (r == os.path.normcase(permitido)):
            fuera.append(r)
sys.addaudithook(vigilar)
sys.frozen = caso == "instalado"  # «instalado» imita el .exe abierto para probar, con BROTA_HOME
sys.path.insert(0, raiz)
import server
httpd = server.make_server(0); threading.Thread(target=httpd.serve_forever, daemon=True).start()
base = "http://127.0.0.1:%d" % httpd.server_address[1]
def call(path, body):
    return json.loads(urllib.request.urlopen(urllib.request.Request(base + path, data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})).read())
os.makedirs(os.path.dirname(server.NOTA), exist_ok=True)  # con la carpeta creada, la nota SÍ se escribe: tiene que ser dentro
call("/api/state", {"claude": True, "rev": 0, "subs": [{"id": "UC" + "a" * 22, "name": "inventado"}]})
call("/api/importar-subs", {"csv": "Channel Id,Channel Url,Channel Title\nUC" + "b" * 22 + ",x,inventado 2\n"})
print(json.dumps({"fuera": fuera, "nota": server.NOTA, "escrita": os.path.isfile(server.NOTA), "datos": server.DATA}))
'''

ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg) or (cond or sys.exit(1))

for caso in ("desarrollo", "instalado"):
    base = os.path.realpath(tempfile.mkdtemp())
    usuario, datos = os.path.join(base, "usuario"), os.path.join(base, "datos")
    real = os.path.join(usuario, "Documents", "Nexo - Memoria", "01 Notas", "Brota - lo que veo y me gusta.md")
    viejo = os.path.join(usuario, "Documents", "Brota", "datos.json")
    for ruta, texto in ((real, "nota de verdad"), (viejo, '{"interests": "datos viejos"}')):
        os.makedirs(os.path.dirname(ruta), exist_ok=True)
        open(ruta, "w", encoding="utf-8").write(texto)
    env = {**os.environ, "HOME": usuario, "USERPROFILE": usuario, "APPDATA": os.path.join(usuario, "AppData"),
           "XDG_DATA_HOME": os.path.join(usuario, "xdg"), "BROTA_HOME": datos, "PYTHONDONTWRITEBYTECODE": "1", "PYTHONUTF8": "1"}
    p = subprocess.run([sys.executable, "-c", HIJO, RAIZ, datos, caso], env=env, capture_output=True, text=True, encoding="utf-8", timeout=60)
    ok(p.returncode == 0, f"{caso}: el servidor de prueba termina bien" + ("" if p.returncode == 0 else "\n" + p.stderr[-2000:]))
    r = json.loads(p.stdout.strip().splitlines()[-1])
    ok(open(real, encoding="utf-8").read() == "nota de verdad", f"{caso}: la nota de la carpeta de usuario no se toca")
    ok(not r["fuera"], f"{caso}: nada se escribe fuera de la carpeta temporal {r['fuera'][:3]}")
    ok(r["escrita"] and os.path.normcase(r["nota"]).startswith(os.path.normcase(datos)), f"{caso}: la nota de prueba se escribe dentro de BROTA_HOME")
    ok(not os.path.exists(r["datos"]) or "datos viejos" not in open(r["datos"], encoding="utf-8").read(), f"{caso}: no se copian los datos de Documentos")
# Desarrollo SIN BROTA_HOME: los datos van junto al código (aquí, una copia), nunca a la carpeta del programa instalado.
base = os.path.realpath(tempfile.mkdtemp())
codigo, usuario = os.path.join(base, "codigo"), os.path.join(base, "usuario")
os.makedirs(codigo); os.makedirs(usuario)
shutil.copy(os.path.join(RAIZ, "server.py"), codigo)
env = {**os.environ, "HOME": usuario, "USERPROFILE": usuario, "APPDATA": os.path.join(usuario, "AppData"),
       "XDG_DATA_HOME": os.path.join(usuario, "xdg"), "PYTHONDONTWRITEBYTECODE": "1", "PYTHONUTF8": "1"}
env.pop("BROTA_HOME", None)
p = subprocess.run([sys.executable, "-c", HIJO, codigo, codigo, "desarrollo"], env=env, capture_output=True, text=True, encoding="utf-8", timeout=60)
ok(p.returncode == 0, "sin BROTA_HOME: el servidor de prueba termina bien" + ("" if p.returncode == 0 else "\n" + p.stderr[-2000:]))
r = json.loads(p.stdout.strip().splitlines()[-1])
ok(not r["fuera"], f"sin BROTA_HOME: nada se escribe fuera de la carpeta del código {r['fuera'][:3]}")
ok(all(os.path.normcase(r[k]).startswith(os.path.normcase(codigo) + os.sep) for k in ("datos", "nota")), "sin BROTA_HOME: datos y nota quedan junto al código, no en la carpeta del programa instalado")
print("Todo bien")
