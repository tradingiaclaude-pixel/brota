"""La orden «brota» de Rust contra terminal.py: las mismas órdenes y los mismos mensajes MCP, con los mismos datos.

Uso: python herramientas/comparar_terminal.py <programa de Rust>

Cada una trabaja sobre su copia de los datos y los dos tienen que decir lo mismo, salir con el mismo código y dejar los datos
iguales. YouTube es de mentira: un server.py con respuestas grabadas. Todo, también la carpeta personal, es de usar y tirar.
"""
import json, os, re, shutil, socket, subprocess, sys, tempfile, time

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RUST = os.path.abspath(sys.argv[1])
CANAL_A, CANAL_N = "UC" + "a" * 22, "UC" + "n" * 22
V = lambda i, t, **k: {"id": i, "title": t, "channel": "Canal A", "channel_id": CANAL_A, **k}
SEMILLA = {"history": [V("visto000001", "Vídeo visto", duration=3725), V("visto000002", "Otro «raro» 😀 \x1b[31m\u202e", duration=59.9, thumb="t", cat="Música"), 7],
           "subs": [{"id": CANAL_A, "name": "Canal A"}, {"id": "UC" + "b" * 22, "name": "Ñandú"}, {"id": "UC" + "c" * 22, "name": "Doble"}, {"id": "UC" + "d" * 22, "name": "doble"}],
           "lists": [{"id": "abc1234", "name": "Para cenar", "items": [V("visto000003", "Cena")]}, {"id": "l2", "name": "Igual"}, {"id": "l3", "name": "igual", "items": []}],
           "later": [V("visto000001", "Vídeo visto")], "liked": [], "blocked": ["Bloqueado"], "hidden": [{"id": "oculto00001"}], "claveDeOtraVersion": {"valor": 1.50}, "rev": 3}
DE_SEMILLA = [l["id"] for l in SEMILLA["lists"]]
FALSO = f"""
import sys
sys.path.insert(0, {REPO!r})
import server
from functools import partial
from http.server import ThreadingHTTPServer
V = [{{"id": "nuevo000001", "title": "Receta \\x1b[31mroja\\u202e", "channel": "Cocina", "channel_id": {CANAL_N!r}, "duration": 61, "view_count": 0}},
     {{"id": "nuevo000002", "title": "No sale", "channel": "Bloqueado"}}, {{"id": "oculto00001", "title": "No sale"}},
     {{"id": "nuevo000003", "title": "En directo", "channel": "Cocina", "live_status": "is_live", "duration": None}}]
server.buscar = lambda q, n, *a, **k: [{{"id": "q", "title": f"{{q}}|{{n}}"}}] + V
server.video = lambda vid, *a, **k: {{}} if vid.startswith("nada") else {{"id": vid, "title": "Ficha " + vid, "channel": "Cocina", "description": "Línea\\n" + "ñ" * 2000, "upload_date": "20260101", "duration": 5, "categories": ["Comida"]}}
server.channel = lambda cid, tab, n, *a, **k: {{"id": {CANAL_N!r}, "name": "Canal Nuevo", "handle": "@nuevo", "followers": 12, "description": f"{{cid}}|{{tab}}|{{n}}", "avatar": "https://x/a", "videos": V}}
ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), partial(server.Handler, directory=server.BASE)).serve_forever()
"""
ORDENES = """
ayuda
-h
--json
buscar -h
canal --help
añadir -h
ajustes --hel
zz
buscar
buscar a -n
buscar a -n x
buscar a --n 3
canal
canal x --tipo z
canal x --tipo
video a b
video --zz a
lista
anadir
anadir x
dejar --si=1 x
listas
listas --json
suscripciones
suscripciones --json
historial
historial -n 1 --json
historial -n -4
historial -n 99999999999999999999999
lista Para¬cenar
lista ver-mas-tarde --json
lista Ver¬más¬tarde
lista ME-GUSTA
lista igual
lista l2
lista nada --json
buscar receta
buscar receta rápida&a=b/c?d#e+f -n 99 --json
buscar -n3 receta
buscar ¬
video nuevo000001
video https://youtu.be/nuevo000001?t=5 --json
video https://www.youtube.com/shorts/nuevo000001
video https://example.com/watch?v=nuevo000001
video corto
video nada0000001 --json
canal @nuevo
canal @nuevo --tipo shorts -n 4 --json
canal ñandÚ --json
canal doble
canal https://www.youtube.com/channel/UCaaaaaaaaaaaaaaaaaaaaaa/videos --json
canal nadie
anadir Para¬cenar visto000001
anadir Para¬cenar visto000001
anadir para¬cenar https://www.youtube.com/watch?v=nuevo000009&t=1 --json
añadir me-gusta visto000002
anadir l2 visto000002
anadir Nueva visto000001
anadir ¬ visto000001 --crear
anadir --crear Nueva¬lista visto000001
anadir ver-mas-tarde nada0000001
quitar Para¬cenar visto000001
quitar Para¬cenar visto000001 --si
quitar Para¬cenar visto000001 --si
quitar nada visto000001 --si
seguir @nuevo
seguir @nuevo --json
seguir no¬es
dejar Ñandú
dejar ñandú --si
dejar UCbbbbbbbbbbbbbbbbbbbbbb --si
dejar @nuevo --si
ajustes
ajustes --json
ajustes explorar
ajustes explorar 0,856
ajustes explorar 1
ajustes explorar 1.1
ajustes explorar nan
ajustes recientes ,5 --json
ajustes intereses cocina, música
ajustes sin-shorts SÍ
ajustes modo-noche quizá
ajustes modo-noche off
ajustes concentracion 1
ajustes limite-diario 45
ajustes limite-diario 60
ajustes nada 1
ajustes
agentes zz
agentes
agentes --json
agentes opencode --escribir
agentes --escribir --json
agentes
agentes codex claude --json
"""
LLAMADAS = [("buscar", {"texto": "x", "n": "3"}), ("buscar", {"texto": 5, "n": 2.9}), ("buscar", {"texto": ""}), ("buscar", {"texto": " "}), ("buscar", None), ("video", {"video": "nuevo000001"}),
            ("canal", {"canal": "Ñandú", "n": True, "tipo": "streams"}), ("canal", {"canal": "@x", "tipo": "zz"}), ("suscripciones", {"sobra": 1}), ("listas", {}), ("lista", {"nombre": "Para cenar"}), ("lista", {}),
            ("historial", {"n": None}), ("historial", {"n": "x"}), ("anadir_a_lista", {"lista": "De agente", "video": "nuevo000001"}), ("anadir_a_lista", {"lista": "me-gusta", "video": "nuevo000007", "crear": True}),
            ("seguir", {"canal": "@nuevo"}), ("ajustes", {}), ("cambiar_ajuste", {"nombre": "explorar", "valor": 0.25}), ("cambiar_ajuste", {"nombre": "pausas", "valor": False}), ("cambiar_ajuste", {"nombre": "pausas"}), ("quitar", {})]
pide = lambda metodo, i=1, **p: json.dumps({"jsonrpc": "2.0", "id": i, "method": metodo, "params": p}, ensure_ascii=False)
MENSAJES = [pide("initialize", protocolVersion="2025-03-26"), pide("initialize", protocolVersion="9"), '{"jsonrpc":"2.0","method":"notifications/initialized"}', "", "no es json", "[]", "7", '{"id":1}', '{"id":1,"method":7}',
            '{"id":"ñ","method":"ping","params":[]}', '{"id":null,"method":"ping"}', '{"id":1.5,"method":"nada"}', pide("tools/list"), pide("tools/call"), pide("tools/call", name="ñ")] + [pide("tools/call", i, name=n, arguments=a) for i, (n, a) in enumerate(LLAMADAS)]


def escribir(ruta, texto):
    os.makedirs(os.path.dirname(ruta), exist_ok=True)
    with open(ruta, "w", encoding="utf-8", newline="") as f:
        f.write(texto)


class Lado:
    """Uno de los dos programas, con sus datos, su carpeta personal y su server.py de mentira."""
    def __init__(self, tmp, nombre, orden):
        self.orden, self.casa, self.datos = orden, os.path.join(tmp, nombre, "casa"), os.path.join(tmp, nombre, "datos")
        escribir(os.path.join(self.datos, "datos.json"), json.dumps(SEMILLA))
        escribir(os.path.join(self.casa, ".claude.json"), json.dumps({"a": 1.50, "ñ": [], "mcpServers": {"otro": {"command": "x"}, "brota": {"command": "viejo"}}}))
        escribir(os.path.join(self.casa, ".codex", "config.toml"), 'model = "m"  # nota\r\nf = 2026-01-01\r\n\r\n[mcp_servers.otro]\r\ncommand = "x"\r\n')
        escribir(os.path.join(self.casa, ".config", "opencode", "opencode.json"), json.dumps({"mcp": {"servers": {"otro": {"type": "remote"}}}}))
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            self.puerto = s.getsockname()[1]
        self.entorno = {k: v for k, v in os.environ.items() if k not in ("CLAUDE_CONFIG_DIR", "CODEX_HOME", "XDG_CONFIG_HOME", "DISPLAY", "WAYLAND_DISPLAY")}  # sin pantalla: que nunca se abra una ventana
        self.entorno.update(BROTA_HOME=self.datos, BROTA_PORT=str(self.puerto), HOME=self.casa, USERPROFILE=self.casa, PYTHONUTF8="1", COLUMNS="80", NO_COLOR="1")
        falso = os.path.join(tmp, "falso.py")
        escribir(falso, FALSO)
        self.servidor = subprocess.Popen([sys.executable, falso, str(self.puerto)], env=self.entorno, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(200):
            try:
                socket.create_connection(("127.0.0.1", self.puerto), 5).close()
                return
            except OSError:
                time.sleep(.05)
        sys.exit("el servidor de mentira no arranca")

    def corre(self, *args, entrada=b""):
        r = subprocess.run([*self.orden, *args], env=self.entorno, input=entrada, capture_output=True, timeout=120)
        return r.returncode, self.igualar(r.stdout), self.igualar(r.stderr)

    def igualar(self, t):
        """Lo que por fuerza es distinto: las carpetas, el programa, la hora de las copias y el número de versión."""
        t = t.decode("utf-8", "replace").replace("\r\n", "\n")
        dentro = lambda x: json.dumps(x)[1:-1]
        for a, b in ((self.casa, "CASA"), (self.datos, "DATOS"), (self.orden[0], "PROGRAMA"), (RUST, "PROGRAMA"), (os.path.join(REPO, "terminal.py"), "GUION")):
            for forma in (dentro(dentro(a)), dentro(a), a):  # en Windows cada JSON dobla las barras, y «fragmento» es un JSON dentro de otro
                t = t.replace(forma, b)
        t = re.sub(r'\\*"GUION\\*",(\\n)?\s*', "", t)  # Python lleva el programa y el guion
        for l in json.loads(self.guardado(False))["lists"]:
            if l["id"] not in DE_SEMILLA:
                t = t.replace(l["id"], "AL AZAR")
        t = re.sub(r"\(choose from .*?\)", lambda m: m[0].replace("'", ""), t)  # las comillas dependen de la versión de Python
        return re.sub(r'("version": ")[^"]*', r"\1", re.sub(r"antes-brota-\d{8}-\d{6}(-\d+)?", "antes-brota", t))

    def guardado(self, igualar=True):
        with open(os.path.join(self.datos, "datos.json"), encoding="utf-8") as f:
            d = json.load(f)
        for l in d["lists"]:
            if igualar and l["id"] not in DE_SEMILLA:
                l["id"] = f"{len(l['id'])} letras al azar"
        return json.dumps(d, ensure_ascii=False)

    def configuraciones(self):
        out = {}
        for carpeta, _, archivos in os.walk(self.casa):
            for n in archivos:
                with open(os.path.join(carpeta, n), "rb") as f:
                    out[self.igualar(os.path.join(carpeta, n).encode())] = self.igualar(f.read())
        return out


tmp = os.path.realpath(tempfile.mkdtemp(prefix="brota-comparar-"))
lados, mal = [], []
try:
    lanzador = os.path.join(tmp, "lanzador.py")
    escribir(lanzador, f"import sys\nsys.path.insert(0, {REPO!r})\nimport terminal\nsys.exit(terminal.main(sys.argv[1:]))\n")
    lados = [Lado(tmp, "python", [sys.executable, lanzador]), Lado(tmp, "rust", [RUST])]

    def compara(que, mirar):
        a, b = (mirar(x) for x in lados)
        if a != b:
            mal.append(que)
            print(f"MAL   {que}\n  python: {str(a)[:1500]}\n  rust:   {str(b)[:1500]}")

    ordenes = [o.split() for o in ORDENES.strip().splitlines()]
    for o in ordenes:
        o = [x.replace("¬", " ") for x in o]
        compara("brota " + " ".join(o), lambda x: x.corre(*o))
        compara("los datos, tras brota " + " ".join(o), Lado.guardado)
    compara("los archivos de los agentes", Lado.configuraciones)
    entrada = "\n".join(MENSAJES).encode() + b"\n\xff\n"
    salidas = [x.corre("mcp", entrada=entrada) for x in lados]
    lineas = [s[1].splitlines() for s in salidas]
    if len(lineas[0]) != len(lineas[1]) or len(lineas[0]) < len(LLAMADAS) or salidas[0][0] != salidas[1][0]:
        mal.append("mcp")
        print("MAL   mcp: no contestan a lo mismo", len(lineas[0]), len(lineas[1]), salidas[0][2][-500:], salidas[1][2][-500:])
    for a, b in zip(*lineas):
        if a != b:
            mal.append("mcp")
            print(f"MAL   mcp\n  python: {a[:1500]}\n  rust:   {b[:1500]}")
    compara("los datos, tras mcp", Lado.guardado)
    print(f"{len(ordenes)} órdenes y {len(MENSAJES) + 1} mensajes MCP comparados: {len(mal)} distintos")
finally:
    for x in lados:
        x.servidor.kill()
        x.servidor.wait()
    shutil.rmtree(tmp, ignore_errors=True)
sys.exit(1 if mal else 0)
