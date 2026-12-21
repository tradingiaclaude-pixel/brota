# Prueba de «Buscar actualizaciones»: versión nueva, igual y vieja, descargas buenas y malas (sha256, tamaño, redirecciones), endpoint (invitado, Host, otra web),
# Windows, Linux (.tar.gz y .deb) y Android. Usa una GitHub FALSA y carpetas temporales en 127.0.0.1: no baja nada, no instala nada, no toca datos reales.
import hashlib, io, json, os, sys, tarfile, tempfile, threading, time, urllib.request
from unittest import mock
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server
PREVIAS = set(n for n in os.listdir(tempfile.gettempdir()) if n.startswith("brota-act-"))

server.HOME = tempfile.mkdtemp()
server.NOTA = os.path.join(server.HOME, "nota", "Brota.md")  # la nota de Obsidian de verdad no se toca
httpd = server.make_server(8098); threading.Thread(target=httpd.serve_forever, daemon=True).start()
ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg) or (cond or sys.exit(1))
sha = lambda b: hashlib.sha256(b).hexdigest()


def call(path, body=None, headers=None, raw=None):
    h = {"Content-Type": "application/json", **(headers or {})}
    req = urllib.request.Request("http://127.0.0.1:8098" + path, data=raw if raw is not None else json.dumps(body).encode() if body is not None else None, headers=h)
    try:
        return json.loads(urllib.request.urlopen(req).read())
    except urllib.error.HTTPError as e:
        return {"http": e.code}


# --- una GitHub falsa: la API y las descargas salen de aquí ---
CONTENIDO = {"Brota.exe": b"MZ" + os.urandom(3000), "Brota-Linux.deb": b"!<arch>" + os.urandom(3000), "Brota-Android.apk": b"PK" + os.urandom(3000),
             "Brota-Android-Tablet-Chromebook.apk": b"PK" + os.urandom(2000)}
buf = io.BytesIO()
with tarfile.open(fileobj=buf, mode="w:gz") as t:
    d = b"#!binario-nuevo"; i = tarfile.TarInfo("Brota"); i.size = len(d); t.addfile(i, io.BytesIO(d))
CONTENIDO["Brota-Linux.tar.gz"] = buf.getvalue()


class Resp(io.BytesIO):
    def __enter__(self): return self
    def __exit__(self, *a): self.close()


def release(tag="v9.9.9", **extra):
    assets = [{"name": n, "size": len(b), "digest": "sha256:" + sha(b)} for n, b in CONTENIDO.items()]
    return {"tag_name": tag, "draft": False, "prerelease": False, "assets": assets, **extra}


class Falso:
    api, caidos, vistos = None, False, []
    def open(self, req, timeout=0):
        self.vistos.append(req.full_url)
        if self.caidos:
            raise OSError("sin red")
        if req.full_url == server.ACT_API:
            return Resp(json.dumps(self.api).encode())
        nombre = req.full_url.rsplit("/", 1)[-1]
        return Resp(self.cuerpo.get(nombre, CONTENIDO[nombre]))
    cuerpo = {}
falso = Falso(); falso.api = release()
server.ACT_OPENER = falso


def buscar(**k):
    server.ACT_CACHE.clear()
    try:
        return server.act_buscar(**k)
    except server.ActError as e:
        return {"error": str(e)}


# versiones
ok(server.act_version("v3.7.4") == (3, 7, 4) and server.act_version("3.10.0") == (3, 10, 0), "«v3.7.4» y «3.10.0» se leen bien (3.10 es mayor que 3.9)")
ok(all(server.act_version(x) is None for x in ("", None, "latest", "v3.7", "3.7.4-beta", "3.7.4.1", "v3.7.x", "../3.7.4")), "versiones raras no valen")

with mock.patch.object(server, "act_tipo", lambda: "exe"):
    r = buscar()
    ok(r["hay"] and r["ultima"] == "9.9.9" and r["actual"] == server.VERSION and r["tipo"] == "exe" and not r["reinstalar"], "versión mayor: hay una nueva")
    ok(r["_a"]["url"] == server.ACT_BAJADAS + "v9.9.9/Brota.exe" and r["_a"]["sha"] == sha(CONTENIDO["Brota.exe"]), "la dirección y el sha256 los pone el servidor (lista cerrada)")
    ok(not any(k.startswith("_") for k in server.act_publico(r)), "al navegador no le llega ni la dirección ni el hash")
    falso.api = release(tag="v" + server.VERSION)
    ok(buscar()["hay"] is False, "misma versión: no hay nada nuevo")
    falso.api = release(tag="v0.0.1")
    ok(buscar()["hay"] is False, "una versión más vieja nunca se ofrece (no se baja de versión)")
    for malo, que in [(release(tag="latest"), "etiqueta rara"), (release(draft=True), "borrador"), (release(prerelease=True), "prelanzamiento"), ([1], "respuesta que no es un objeto")]:
        falso.api = malo
        ok(buscar().get("error") == "red", f"{que}: no se ofrece")
    for tocar, que in [(lambda a: a.pop("digest"), "sin sha256 publicado"), (lambda a: a.update(digest="sha256:" + "g" * 64), "sha256 mal formado"),
                       (lambda a: a.update(digest="md5:abc"), "otro tipo de hash"), (lambda a: a.update(size=0), "tamaño 0"),
                       (lambda a: a.update(size=server.ACT_MAX + 1), "tamaño mayor que el tope"), (lambda a: a.update(size="9"), "tamaño que no es número")]:
        falso.api = release(); tocar(next(a for a in falso.api["assets"] if a["name"] == "Brota.exe"))
        ok(buscar().get("error") == "red", f"{que}: no se instala nada")
    falso.api = release(); falso.api["assets"] = [a for a in falso.api["assets"] if a["name"] != "Brota.exe"]
    ok(buscar().get("error") == "red", "falta el archivo de este sistema: no se ofrece")
    falso.api = release(tag="v1.0.0"); falso.api["assets"] = [a for a in falso.api["assets"] if a["name"] != "Brota.exe"]
    r = buscar(); ok(r.get("hay") is False and "error" not in r, "la v1 sin archivo para este sistema (Android, .deb): no se ofrece y tampoco da error")
    falso.api = release(); falso.caidos = True
    ok(buscar().get("error") == "red", "sin conexión: error «red», sin romper nada")
    falso.caidos = False
    # un minuto de caché: GitHub deja 60 consultas por hora sin cuenta
    server.ACT_CACHE.clear(); falso.vistos.clear(); server.act_buscar(); server.act_buscar(); server.act_buscar()
    ok(falso.vistos.count(server.ACT_API) == 1, "tres consultas seguidas, una sola llamada a GitHub")

# cada sistema, su archivo
with mock.patch.object(server, "ANDROID", {"abi": "arm64-v8a", "instalar": lambda p: None}):
    ok(server.act_tipo() == "apk", "Android arm64 → Brota-Android.apk")
with mock.patch.object(server, "ANDROID", {"abi": "x86_64", "instalar": lambda p: None}):
    ok(server.act_tipo() == "apk-x86" and server.ACT_ARCHIVOS["apk-x86"] == "Brota-Android-Tablet-Chromebook.apk", "Android x86_64 (tableta/Chromebook) → su APK")
with mock.patch.object(server, "FROZEN", False):
    ok(server.act_tipo() is None, "Brota abierto desde el código: se baja a mano")
with mock.patch.object(server, "FROZEN", True), mock.patch.object(sys, "platform", "darwin"):
    ok(server.act_tipo() is None, "Mac: se baja a mano desde la web")
with mock.patch.object(server, "FROZEN", True), mock.patch.object(sys, "platform", "linux"), mock.patch.object(os.path, "realpath", lambda p: "/opt/brota/Brota"):
    ok(server.act_tipo() == "deb", "instalado con el .deb (/opt/brota) → .deb")
with mock.patch.object(server, "FROZEN", True), mock.patch.object(sys, "platform", "linux"), mock.patch.object(os.path, "realpath", lambda p: "/home/x/Brota"):
    ok(server.act_tipo() == "targz", "binario suelto en otra carpeta → .tar.gz")

# Android: la APK sin clave fija no se actualiza encima: hay que reinstalar una vez
with mock.patch.object(server, "ANDROID", {"abi": "arm64-v8a", "instalar": lambda p: None}):
    falso.api = release(tag="v3.8.0")
    with mock.patch.object(server, "VERSION", "3.7.3"):
        r = buscar(); ok(r["hay"] and r["reinstalar"], "Android 3.7.3 → 3.8.0 (primera con clave fija): hay que reinstalar una vez")
    with mock.patch.object(server, "VERSION", "3.8.0"):
        falso.api = release(tag="v3.8.1"); r = buscar(); ok(r["hay"] and not r["reinstalar"], "Android 3.8.0 → 3.8.1: se actualiza encima")
    with mock.patch.object(server, "VERSION", "3.7.2"):
        falso.api = release(tag="v3.7.3"); r = buscar(); ok(r["hay"] and not r["reinstalar"], "Android 3.7.2 → 3.7.3: no cruza la clave fija, sin aviso")

# Puente a la serie nueva (v1.x.y, la app en Rust): va POR DELANTE de cualquier 3.x, y nunca se ofrece bajar
for cual, tag, esperado, texto in [("3.8.1", "v1.0.0", True, "3.8.1 ve la v1.0.0 como nueva"),
                                   ("3.8.0", "v1.0.0", True, "3.8.0 también la vería como nueva"),
                                   ("3.8.1", "v1.2.3", True, "3.8.1 ve la v1.2.3 como nueva"),
                                   ("3.8.1", "v3.8.2", True, "dentro de la serie 3.x se sigue subiendo"),
                                   ("3.8.1", "v3.8.1", False, "la misma versión no es nueva"),
                                   ("3.8.1", "v3.8.0", False, "3.8.1 no baja a la 3.8.0"),
                                   ("3.8.1", "v2.0.0", False, "3.8.1 no baja a la 2.0.0 (serie vieja)"),
                                   ("3.8.1", "v3.0.0", False, "3.8.1 no baja a la 3.0.0")]:
    with mock.patch.object(server, "VERSION", cual):
        falso.api = release(tag=tag); r = buscar(); ok("error" not in r and r["hay"] is esperado, texto)
ok(server.act_orden(server.act_version("v1.0.0")) > server.act_orden(server.act_version("v3.99.99")) > server.act_orden(server.act_version("v2.0.0")), "orden: 1.x (nueva) > 3.x > 2.x")
ok(server.act_orden(None) is None, "una versión rara sigue sin valer")

# --- descarga ---
nuevo = lambda nombre="Brota.exe": {"nombre": nombre, "sha": sha(CONTENIDO[nombre]), "tam": len(CONTENIDO[nombre]), "url": server.ACT_BAJADAS + "v9.9.9/" + nombre}
carpeta = tempfile.mkdtemp()
ruta = server.act_bajar(nuevo(), carpeta)
ok(open(ruta, "rb").read() == CONTENIDO["Brota.exe"], "descarga buena: el archivo es el mismo, byte a byte")
for que, a, cuerpo in [("sha256 que no coincide", {**nuevo(), "sha": "0" * 64}, None), ("archivo más corto de lo anunciado", nuevo(), CONTENIDO["Brota.exe"][:-1]),
                       ("archivo más largo de lo anunciado", nuevo(), CONTENIDO["Brota.exe"] + b"x"), ("archivo cambiado con el mismo tamaño", nuevo(), b"MZ" + os.urandom(3000))]:
    falso.cuerpo = {"Brota.exe": cuerpo} if cuerpo is not None else {}
    try:
        server.act_bajar(a, tempfile.mkdtemp()); ok(False, que)
    except server.ActError as e:
        ok(str(e) == "verificar", f"{que}: «verificar», no se instala")
falso.cuerpo = {}
falso.caidos = True
try:
    server.act_bajar(nuevo(), tempfile.mkdtemp()); ok(False, "red caída")
except server.ActError as e:
    ok(str(e) == "red", "red caída a mitad: «red»")
falso.caidos = False

# redirecciones: cada salto se comprueba
h = server._SoloGitHub()
for url, bueno in [("https://objects.githubusercontent.com/x", True), ("https://release-assets.githubusercontent.com/x", True), ("https://github.com/a/b", True),
                   ("http://github.com/a", False), ("https://evil.com/Brota.exe", False), ("https://github.com.evil.com/x", False), ("https://evilgithub.com/x", False),
                   ("https://github.com@evil.com/x", False), ("https://user:pw@github.com/x", False), ("https://github.com:8443/x", False), ("ftp://github.com/x", False),
                   ("file:///etc/passwd", False), ("https://127.0.0.1/x", False)]:
    try:
        h.redirect_request(urllib.request.Request("https://github.com/a"), None, 302, "x", {}, url); res = True
    except server.ActError:
        res = False
    ok(res == bueno, f"redirección a {url}: {'permitida' if bueno else 'rechazada'}")

# --- endpoint ---
body = {"accion": "buscar"}
falso.api = release(); server.ACT_CACHE.clear()
r = call("/api/actualizar", body)
ok(r.get("ultima") == "9.9.9" and "_a" not in r and r["hay"], "el dueño (este ordenador) puede buscar")
ok(call("/api/actualizar", {"accion": "buscar", "url": "https://evil.com/x", "nombre": "../../x"}).get("ultima") == "9.9.9" and not any("evil" in u for u in falso.vistos), "una dirección o nombre mandado por el cliente se ignora")
ok(call("/api/actualizar", {"accion": "raro"}).get("http") == 400 and call("/api/actualizar", {}).get("http") == 400, "acción desconocida: 400")
ok(call("/api/actualizar", body, {"Host": "evil.com:8098"}).get("http") == 403, "Host de otra web (DNS rebinding): 403")
ok(call("/api/actualizar", body, {"Host": f"{server.lan_ip()}:8098"}).get("http") == 403, "ni con la dirección de este ordenador en la red: 403")
ok(call("/api/actualizar", body, {"Sec-Fetch-Site": "cross-site"}).get("http") == 403, "petición desde otra web: 403")
ok(call("/api/actualizar", body, {"Host": "localhost:8098", "Sec-Fetch-Site": "same-origin"}).get("hay"), "con «localhost» y desde la propia página: bien")
ok(call("/api/actualizar", None, {"Content-Type": "text/plain"}, raw=b'{"accion":"buscar"}').get("http") == 415, "sin JSON: 415")
orig = server.Handler.guest
server.Handler.guest = lambda self: True
ok(call("/api/actualizar", body).get("http") == 403 and call("/api/actualizar", {"accion": "instalar"}).get("http") == 403, "un invitado de la red: 403 (buscar e instalar)")
server.Handler.guest = orig
falso.caidos = True; server.ACT_CACHE.clear()
ok(call("/api/actualizar", body) == {"error": "red"}, "sin conexión: {error: red}")
falso.caidos = False


def esperar(estado=("listo", "error")):
    for _ in range(200):
        if server.ACT["estado"] in estado and not server.ACT_LOCK.locked():
            return dict(server.ACT)
        time.sleep(0.05)
    return dict(server.ACT)


def instalar(tipo, **retoques):
    """Lanza el trabajo de instalación con un sistema fingido; devuelve el estado final."""
    server.ACT_CACHE.clear(); server.ACT.update(estado="libre", causa="", pct=0)
    with mock.patch.object(server, "act_tipo", lambda: tipo), mock.patch.object(server, "act_salir", lambda: None):
        server.act_empezar(); return esperar()


# --- Windows: se abre el exe nuevo desde una carpeta propia; si cambia entre la descarga y el uso, no se abre ---
falso.api = release(); lanzados = []
with mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append((a, k))):
    est = instalar("exe")
ok(est["estado"] == "listo" and len(lanzados) == 1, "Windows: descarga, comprueba y abre el exe nuevo")
exe = lanzados[0][0][0][0]
ok(os.path.basename(os.path.dirname(exe)).startswith("brota-act-") and os.path.dirname(exe).startswith(tempfile.gettempdir()) and os.path.basename(exe) == "Brota.exe", "…desde una carpeta nueva de nombre aleatorio")
orig_bajar = server.act_bajar
def bajar_y_cambiar(a, c):
    r = orig_bajar(a, c); open(r, "ab").write(b"X"); return r  # alguien cambia el archivo después de comprobarlo
lanzados.clear()
with mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)), mock.patch.object(server, "act_bajar", bajar_y_cambiar):
    est = instalar("exe")
ok(est["estado"] == "error" and est["causa"] == "verificar" and not lanzados, "archivo cambiado justo antes de abrirlo: no se abre")
falso.cuerpo = {"Brota.exe": b"MZ" + os.urandom(3000)}
with mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
    est = instalar("exe")
ok(est["estado"] == "error" and est["causa"] == "verificar" and not lanzados, "descarga con otro sha256: no se abre")
falso.cuerpo = {}
carpetas = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith("brota-act-") and n not in PREVIAS]
ok(len(carpetas) <= 1, "las descargas rechazadas se borran")  # solo queda la del exe bueno (la usa el programa nuevo)

# --- una sola descarga a la vez ---
hilos = []
with mock.patch.object(server, "act_trabajo", lambda: (hilos.append(1), time.sleep(0.3), server.ACT_LOCK.release())):
    server.ACT.update(estado="libre")
    server.act_empezar(); server.act_empezar(); server.act_empezar(); time.sleep(0.5)
ok(len(hilos) == 1, "tres clics seguidos: una sola descarga")

# --- Linux .tar.gz: sustituye el binario en uso por el nuevo, solo el miembro «Brota» ---
d = tempfile.mkdtemp(); bin_ = os.path.join(d, "Brota"); open(bin_, "wb").write(b"viejo"); os.chmod(bin_, 0o755); lanzados.clear()
with mock.patch.object(sys, "executable", bin_), mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
    est = instalar("targz")
ok(est["estado"] == "listo" and open(bin_, "rb").read() == b"#!binario-nuevo" and lanzados and not os.path.exists(bin_ + ".nuevo"), "Linux .tar.gz: el binario queda sustituido y se vuelve a abrir")
ok(os.name == "nt" or os.access(bin_, os.X_OK), "…y sigue siendo ejecutable")
buf2 = io.BytesIO()
with tarfile.open(fileobj=buf2, mode="w:gz") as t:
    d2 = b"malo"; i = tarfile.TarInfo("../../etc/Brota"); i.size = 4; t.addfile(i, io.BytesIO(d2))
CONTENIDO["Brota-Linux.tar.gz"] = buf2.getvalue(); falso.api = release()
open(bin_, "wb").write(b"viejo"); lanzados.clear()
with mock.patch.object(sys, "executable", bin_), mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
    est = instalar("targz")
ok(est["estado"] == "error" and open(bin_, "rb").read() == b"viejo" and not lanzados, "tar.gz sin un «Brota» limpio (ruta con ../): no cambia nada")
sin = os.path.join(d, "solo-lectura"); os.makedirs(sin); b2 = os.path.join(sin, "Brota"); open(b2, "wb").write(b"viejo")
CONTENIDO["Brota-Linux.tar.gz"] = buf.getvalue(); falso.api = release()
if os.name != "nt":
    os.chmod(sin, 0o555)
    with mock.patch.object(sys, "executable", b2), mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
        est = instalar("targz")
    os.chmod(sin, 0o755)
    ok(est["estado"] == "error" and est["causa"] == "instalar" and open(b2, "rb").read() == b"viejo", "carpeta sin permiso de escritura: error «instalar», nada cambia")

# --- Linux .deb: root copia el archivo a su carpeta y comprueba el hash AHÍ, antes de apt ---
falso.api = release(); llamadas = []
def run_falso(cmd, **k):
    llamadas.append(cmd); return type("R", (), {"returncode": 0})()
with mock.patch.object(server.shutil, "which", lambda x: "/usr/bin/" + x), mock.patch.object(server.subprocess, "run", run_falso), mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
    lanzados.clear(); est = instalar("deb")
c = llamadas[0] if llamadas else []
ok(est["estado"] == "listo" and c[:3] == ["pkexec", "/bin/sh", "-c"] and c[-1] == sha(CONTENIDO["Brota-Linux.deb"]) and c[-2].endswith("Brota-Linux.deb"), ".deb: pkexec con la ruta y el sha256 del servidor")
guion = c[3]
ok(guion.index("install -m 0600") < guion.index("sha256sum -c") < guion.index("apt-get install"), ".deb: primero copia a carpeta de root, luego comprueba el hash en la copia, luego apt (sobre la copia)")
ok('apt-get install -y "$d/b.deb"' in guion and "$1\"" not in guion.split("apt-get")[1], ".deb: apt instala la copia de root, no el archivo del usuario")
def run_cancelado(cmd, **k): return type("R", (), {"returncode": 126})()
with mock.patch.object(server.shutil, "which", lambda x: "/usr/bin/" + x), mock.patch.object(server.subprocess, "run", run_cancelado), mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
    lanzados.clear(); est = instalar("deb")
ok(est["estado"] == "error" and est["causa"] == "instalar" and not lanzados, ".deb: contraseña cancelada o apt falla: error «instalar» y no se reabre nada")
con = lambda x: "/usr/bin/xdg-open" if x == "xdg-open" else None
with mock.patch.object(server.shutil, "which", con), mock.patch.object(server.subprocess, "Popen", lambda *a, **k: lanzados.append(a)):
    lanzados.clear(); est = instalar("deb")
ok(est["estado"] == "listo" and est["causa"] == "abierto" and lanzados[0][0][0] == "xdg-open", ".deb sin pkexec: se abre el instalador del sistema")
with mock.patch.object(server.shutil, "which", lambda x: None):
    est = instalar("deb")
ok(est["estado"] == "error" and est["causa"] == "instalar", ".deb sin pkexec ni xdg-open: error claro")

# --- Android: baja a la caché, comprueba y entrega la APK al instalador del sistema ---
dadas = []
with mock.patch.object(server, "ANDROID", {"abi": "arm64-v8a", "instalar": lambda p: dadas.append((p, open(p, "rb").read()))}), mock.patch.object(server, "VERSION", "3.8.0"):
    falso.api = release(tag="v3.8.1"); est = instalar("apk")
ok(est["estado"] == "listo" and est["causa"] == "android" and dadas and dadas[0][1] == CONTENIDO["Brota-Android.apk"], "Android: la APK buena llega al instalador del sistema")
dadas.clear(); falso.cuerpo = {"Brota-Android.apk": b"PK" + os.urandom(3000)}
with mock.patch.object(server, "ANDROID", {"abi": "arm64-v8a", "instalar": lambda p: dadas.append(p)}), mock.patch.object(server, "VERSION", "3.8.0"):
    est = instalar("apk")
ok(est["estado"] == "error" and est["causa"] == "verificar" and not dadas, "Android: APK con otro sha256: no se entrega al sistema")
falso.cuerpo = {}
with mock.patch.object(server, "ANDROID", {"abi": "arm64-v8a", "instalar": lambda p: "permiso"}), mock.patch.object(server, "VERSION", "3.8.0"):
    est = instalar("apk")
ok(est["estado"] == "error" and est["causa"] == "permiso_android", "Android sin permiso de «instalar apps»: se pide el permiso")
with mock.patch.object(server, "ANDROID", {"abi": "arm64-v8a", "instalar": lambda p: dadas.append(p)}), mock.patch.object(server, "VERSION", "3.7.3"):
    falso.api = release(tag="v3.8.0"); dadas.clear(); est = instalar("apk")
ok(est["estado"] == "error" and est["causa"] == "no_hay" and not dadas, "Android sin clave fija: no intenta instalar encima (hay que reinstalar)")

# --- limpieza de carpetas viejas ---
viejo = os.path.join(tempfile.gettempdir(), "brota-act-viejo"); os.makedirs(viejo); os.utime(viejo, (time.time() - 3 * 86400,) * 2)
reciente = os.path.join(tempfile.gettempdir(), "brota-act-reciente"); os.makedirs(reciente)
ajeno = os.path.join(tempfile.gettempdir(), "otra-cosa-brota-act"); os.makedirs(ajeno); os.utime(ajeno, (time.time() - 3 * 86400,) * 2)
server.act_limpiar()
ok(not os.path.exists(viejo) and os.path.exists(reciente) and os.path.exists(ajeno), "la limpieza borra solo las carpetas «brota-act-» de más de un día")
for p in (reciente, ajeno):
    os.rmdir(p)
for n in os.listdir(tempfile.gettempdir()):
    if n.startswith("brota-act-"):
        import shutil; shutil.rmtree(os.path.join(tempfile.gettempdir(), n), ignore_errors=True)
print("Todo bien")
