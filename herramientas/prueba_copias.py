# Volver a una copia cuando tus datos están dañados (diseno/datos-a-salvo.md): qué copias se ofrecen, que el archivo dañado
# se queda aparte, que uno sano no se toca y que nadie de fuera puede usarlo. Servidor real, datos inventados y sin internet.
import builtins, hashlib, json, os, sys, tempfile, threading, time, urllib.request, urllib.error
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: ni siquiera se lee la carpeta de datos de verdad
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
httpd = server.make_server(0)
threading.Thread(target=httpd.serve_forever, daemon=True).start()
B = f"http://127.0.0.1:{httpd.server_address[1]}"
fallos = []
HOY = time.strftime("%Y-%m-%d")
CORTADO = b'{"history": [{"id": "abc'


def ok(cond, msg):
    print(("OK  " if cond else "MAL ") + msg)
    if not cond:
        fallos.append(msg)


def ruta(*nombre):
    return os.path.join(server.HOME, *nombre)


def lee(*nombre):
    with open(ruta(*nombre), "rb") as f:
        return f.read()


def pon(x, *nombre):
    os.makedirs(os.path.dirname(ruta(*nombre)), exist_ok=True)
    with open(ruta(*nombre), "wb") as f:
        f.write(x if isinstance(x, bytes) else json.dumps(x).encode())


def limpia():
    for raiz, _, archivos in os.walk(server.HOME):
        for f in archivos:
            if f not in ("datos.lock", "brota.log"):
                os.remove(os.path.join(raiz, f))


def pide(cuerpo=None, path="/api/copias", **cab):
    r = urllib.request.Request(B + path, None if cuerpo is None else json.dumps(cuerpo).encode(), {"Content-Type": "application/json", **cab})
    try:
        with urllib.request.urlopen(r, timeout=30) as x:
            return x.status, json.loads(x.read())
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read())
        except ValueError:
            return e.code, {}


def datos(n, **k):
    return {"rev": n, "claude": False, "history": [{"id": f"video{i:06d}", "t": i} for i in range(n)], "subs": [{"id": "UC" + "a" * 22, "name": "Ana"}], "claveDeOtraVersion": {"n": n}, **k}


def apartados(nombre="datos.json"):
    return [f for f in os.listdir(os.path.dirname(ruta(nombre))) if f.startswith(os.path.basename(nombre) + ".roto-")]


def siembra(principal=CORTADO):
    limpia()
    pon(principal, "datos.json")
    pon(datos(3), "copias", "datos-2026-12-20.json")
    pon(datos(5), "copias", "datos-2026-12-22.json")
    pon(CORTADO, "copias", "datos-2026-12-23.json")  # otra copia que también se dañó
    pon([1, 2], "copias", "datos-2026-12-24.json")  # se lee, pero no son datos de Brota
    pon(datos(9), "copias", "0123456789abcdef0123-2026-12-25.json")  # de otra persona


# 1. Datos sanos: ni se ofrece ni se cambia nada
siembra(datos(7))
antes = lee("datos.json")
ok(pide() == (200, {"roto": False, "copias": []}), "datos sanos: no hay nada que recuperar")
for que in ({"dia": "2026-12-22"}, {"cero": True}):
    cod, d = pide(que)
    ok(cod == 400 and d.get("error") and lee("datos.json") == antes and not apartados(), f"datos sanos: {que} no los cambia")

# 2. Datos dañados: solo las copias que se leen, la más nueva primero, y solo las tuyas
siembra()
cod, d = pide()
ok(cod == 200 and d["roto"] and d["copias"] == [{"dia": "2026-12-22", "subs": 1, "historial": 5}, {"dia": "2026-12-20", "subs": 1, "historial": 3}],
   "dañados: se ofrecen las copias que se leen bien, con lo que tienen")
ok(server.HOME not in json.dumps(d), "la respuesta no enseña rutas del equipo")
for malo in ({"dia": "2026-12-23"}, {"dia": "2026-12-24"}, {"dia": "2026-01-01"}, {"dia": "../../datos"}, {"dia": "0123456789abcdef0123-2026-12-25"}, {"dia": 5}, {"dia": ["2026-12-22"]}, {"cero": "sí"}, {}):
    cod, d = pide(malo)
    ok(cod == 400 and d.get("error") and lee("datos.json") == CORTADO, f"{malo}: no vale y no cambia nada")

cod, d = pide({"dia": "2026-12-22"})
ok(cod == 200 and json.loads(lee("datos.json")) == datos(5), "volver a una copia: tus datos quedan como ese día, también lo que esta versión no conoce")
ok(apartados() and all(lee(f) == CORTADO for f in apartados()), "el archivo dañado se queda aparte, igual que estaba")
ok(json.loads(lee("copias", "datos-2026-12-22.json")) == datos(5), "la copia sigue en su sitio")
cod, d = pide(path="/api/state")
ok(cod == 200 and len(d["history"]) == 5, "Brota ya lee tus datos")
d["later"] = [{"id": "nuevo000000"}]
ok(pide(d, "/api/state")[0] == 200 and json.loads(lee("datos.json"))["later"], "y vuelve a guardar")
ok(pide()[1]["roto"] is False, "recuperados, ya no se ofrece nada")

# 3. Sin ninguna copia: empezar de cero sin perder el dañado
limpia()
pon(b"", "datos.json")
ok(pide() == (200, {"roto": True, "copias": []}), "archivo vacío y sin copias: se dice")
cod, _ = pide({"cero": True})
ok(cod == 200 and not os.path.exists(ruta("datos.json")) and apartados(), "empezar de cero: el dañado se queda aparte")
ok(pide(path="/api/state")[0] == 200 and pide({"history": [], "rev": 0}, "/api/state")[0] == 200, "después se puede usar y guardar")

# 4. Ocupado por otro programa no es dañado: puede estar bien, así que no se ofrece cambiarlo
siembra(datos(7))
antes = lee("datos.json")


def ocupado(f, mode="r", *a, **k):
    if os.path.basename(str(f)) == "datos.json" and not set(mode) & set("wax+"):
        raise PermissionError(13, "ocupado", str(f))
    return builtins.open(f, mode, *a, **k)


server.open = ocupado
try:
    r1, r2 = pide(), pide({"cero": True})
finally:
    del server.open
ok(r1 == (200, {"roto": False, "copias": []}) and r2[0] == 400 and lee("datos.json") == antes, "ocupado: no se da por dañado ni se cambia")

# 5. Disco lleno en plena recuperación: todo sigue como estaba y no queda nada a medias
siembra()
fsync = server.os.fsync


def lleno(fd):
    raise OSError(28, "No queda espacio")


server.os.fsync = lleno
try:
    cod, _ = pide({"dia": "2026-12-22"})
finally:
    server.os.fsync = fsync
ok(cod >= 400 and lee("datos.json") == CORTADO and not [f for f in os.listdir(server.HOME) if f.endswith(".tmp")], f"disco lleno: responde error ({cod}), el archivo sigue igual y sin temporales")
ok(pide({"dia": "2026-12-22"})[0] == 200, "con sitio otra vez, se recupera")

# 6. Se escribe en el disco antes de cambiar el archivo
orden, replace = [], server.os.replace
server.os.fsync = lambda fd: (orden.append("fsync"), fsync(fd))[1]
server.os.replace = lambda a, b: (orden.append("cambio"), replace(a, b))[1]
try:
    server.jsave("datos.json", datos(2))
finally:
    server.os.fsync, server.os.replace = fsync, replace
ok(orden == ["fsync", "cambio"], "primero al disco y luego el cambio: un apagón no deja el archivo vacío")

# 7. Las copias de cada día: se quedan siete
limpia()
pon(datos(1), "datos.json")
for n in range(1, 10):
    pon(datos(n), "copias", f"datos-2026-11-0{n}.json")
pon(datos(1), "copias", "0123456789abcdef0123-2026-11-01.json")
server.backup("datos.json")
ok(server.dias_copia("datos.json") == [HOY] + [f"2026-11-0{n}" for n in range(9, 3, -1)] and os.path.exists(ruta("copias", "0123456789abcdef0123-2026-11-01.json")),
   "se quedan las siete últimas, sin tocar las de otra persona")

# 8. Quién puede: ni otra web ni un invitado de la red
siembra()
for cab in ({"Sec-Fetch-Site": "cross-site"}, {"Host": "malo.example"}):
    ok(pide(**cab)[0] == 403 and pide({"cero": True}, **cab)[0] == 403, f"{cab}: 403")
invitado = server.Handler.guest
server.Handler.guest = lambda self: True
try:
    r1, r2 = pide(), pide({"cero": True})
finally:
    server.Handler.guest = invitado
ok(r1[0] == r2[0] == 403 and lee("datos.json") == CORTADO, "un invitado de la red: 403 y no cambia nada")

# 9. Con cuenta de Google, cada cual lo suyo
limpia()
TOKEN, SUB = "t" * 32, "persona-inventada"
suyo = server.user_file({"sub": SUB})
base = os.path.basename(suyo)[:-5]
pon(datos(7), "datos.json")
pon({hashlib.sha256(TOKEN.encode()).hexdigest(): SUB}, "sesiones.json")
pon({SUB: {"sub": SUB, "name": "Prueba", "email": "prueba@example.com"}}, "usuarios.json")
pon(CORTADO, suyo)
pon(datos(2), "copias", "datos-2026-12-22.json")
pon(datos(4), "copias", f"{base}-2026-12-21.json")
antes = lee("datos.json")
cab = {"Cookie": "brota=" + TOKEN}
ok(pide()[1] == {"roto": False, "copias": []}, "sin la sesión: los datos del equipo están bien")
ok([c["dia"] for c in pide(**cab)[1]["copias"]] == ["2026-12-21"], "con la sesión: solo sus copias")
ok(pide({"dia": "2026-12-22"}, **cab)[0] == 400 and pide({"dia": "2026-12-21"}, **cab)[0] == 200, "no puede coger la copia de otro")
ok(json.loads(lee(suyo)) == datos(4) and lee("datos.json") == antes, "recupera lo suyo sin tocar los datos del equipo")

httpd.shutdown()
print("TODO BIEN" if not fallos else f"{len(fallos)} FALLOS")
sys.exit(1 if fallos else 0)
