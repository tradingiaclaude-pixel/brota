# Temas de las suscripciones y feed con fechas (servidor). Carpeta temporal, puerto libre en 127.0.0.1 y YouTube simulado: nada sale a internet.
import http.cookiejar, io, json, os, sys, tempfile, threading, urllib.error, urllib.request
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server

config = lambda **k: json.dump({"google_client_id": "prueba", **k}, open(os.path.join(server.HOME, "config.json"), "w"))
config()
server.google_user = lambda c: {"sub": "1", "email": "ana@x.com", "name": "Ana", "picture": ""}
httpd = server.make_server(0); threading.Thread(target=httpd.serve_forever, daemon=True).start()
base = "http://127.0.0.1:%d" % httpd.server_address[1]
ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg) or (cond or sys.exit(1))

def call(op, path, body=None):
    req = urllib.request.Request(base + path, data=json.dumps(body).encode() if body is not None else None, headers={"Content-Type": "application/json"})
    try:
        return json.loads(op.open(req).read())
    except urllib.error.HTTPError as e:
        return e.code

# Prueba 9: los temas siguen tras guardar y recargar
UC = "UC" + "a" * 22
TEMAS = {"temas": [{"id": "t1", "nombre": "Cocina"}], "canalTema": {UC: {"tema": "t1", "manual": True}}, "temasIgnorados": ["directo"]}
GUARDADO = {"history": [], "liked": [], "blocked": [], "interests": "", "subs": [], "later": [], "claude": False}  # lo que manda la 3.8.2

def probar(op, archivo, quien):
    ruta = os.path.join(server.HOME, archivo)
    leer = lambda: json.load(open(ruta, encoding="utf-8"))
    os.makedirs(os.path.dirname(ruta), exist_ok=True)
    viejo = {**GUARDADO, "history": [{"id": "x" * 11, "title": "v"}], "subs": [{"id": UC, "name": "Canal"}], "noShorts": False, "rev": 1}
    json.dump(viejo, open(ruta, "w", encoding="utf-8"))
    s = call(op, "/api/state")
    ok(all(s.get(k) == v for k, v in viejo.items()) and (s["temas"], s["canalTema"], s["temasIgnorados"]) == ([], {}, []), f"{quien}: datos de la 3.8.2 cargan igual, con los temas vacíos")
    ok(leer() == viejo, f"{quien}: cargar no reescribe el archivo")
    call(op, "/api/state", {**viejo})
    d = leer()
    ok(all(d.get(k) == v for k, v in viejo.items() if k != "rev") and not (set(d) & set(TEMAS)), f"{quien}: un guardado sin temas deja los datos igual y no inventa nada")
    call(op, "/api/state", {**viejo, **TEMAS, "rev": d["rev"]})
    ok(all(leer()[k] == v for k, v in TEMAS.items()) and all(call(op, "/api/state")[k] == v for k, v in TEMAS.items()), f"{quien}: temas, canalTema y temasIgnorados siguen tras guardar y recargar")
    call(op, "/api/state", {**viejo, "rev": leer()["rev"]})  # una página antigua
    ok(all(leer()[k] == v for k, v in TEMAS.items()), f"{quien}: una página antigua no los borra")
    call(op, "/api/state", {**viejo, "rev": leer()["rev"], "temas": "x", "canalTema": [1], "temasIgnorados": 3})
    ok(all(leer()[k] == v for k, v in TEMAS.items()), f"{quien}: valores con otra forma se ignoran")
    call(op, "/api/state", {**viejo, "rev": leer()["rev"], "temas": [{"id": str(i), "nombre": "n" * 90} for i in range(30)] + [{"id": 1}],
                            "canalTema": {UC: {"tema": "1", "manual": "sí"}, "c" * 200: {"tema": "1"}, "b": 3}, "temasIgnorados": [str(i) for i in range(300)] + [5]})
    d = leer()
    ok(len(d["temas"]) == 20 and len(d["temas"][0]["nombre"]) == 60 and d["canalTema"] == {UC: {"tema": "1", "manual": False}} and d["temasIgnorados"] == [str(i) for i in range(100, 300)], f"{quien}: se aplican los topes")

anon = urllib.request.build_opener()
probar(anon, "datos.json", "sin cuenta")
ana = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
call(ana, "/api/login", {"credential": "inventada"})
probar(ana, server.user_file({"sub": "1"}), "con cuenta")

# Prueba 10: lo de un invitado no llega al servidor
config(web=True)
antes = open(os.path.join(server.HOME, "datos.json"), "rb").read()
r = call(anon, "/api/state", {**GUARDADO, **TEMAS, "temas": [{"id": "g", "nombre": "Invitado"}]})
ok(r == {"ok": False} and open(os.path.join(server.HOME, "datos.json"), "rb").read() == antes, "invitado: nada se guarda en el servidor")
config()

# Prueba 16: el feed. La fecha sale solo de dentro de cada <entry>
def atom(*entradas, extra=""):
    return (f'<?xml version="1.0" encoding="UTF-8"?>{extra}<feed xmlns:yt="http://www.youtube.com/xml/schemas/2015" xmlns="http://www.w3.org/2005/Atom">'
            "<published>2007-01-01T00:00:00+00:00</published>" + "".join(entradas) + "</feed>").encode()

entrada = lambda vid, fecha, ruta="watch?v=": f'<entry><yt:videoId>{vid}</yt:videoId><title>Título &amp; {vid}</title><link rel="alternate" href="https://www.youtube.com/{ruta}{vid}"/><published>{fecha}</published></entry>'
bueno = atom(entrada("A" * 11, "2026-12-20T10:00:00+00:00"), entrada("S" * 11, "2026-12-19T10:00:00+00:00", "shorts/"), entrada("B" * 11, "2026-10-01T10:00:00+00:00"))
v = server.leer_feed(bueno)
ok([x["id"] for x in v] == ["A" * 11, "B" * 11] and v[0]["published"].startswith("2026-12-20") and v[0]["title"] == "Título & " + "A" * 11, "feed: título y fecha de cada entrada, sin Shorts ni la fecha de creación del canal")
ok(server.leer_feed(atom()) == [], "feed sin entradas: lista vacía")
ok(server.leer_feed(b"<feed><entry>") is None and server.leer_feed(b"\xff\xfe") is None, "feed roto: no se puede leer")
ok(server.leer_feed(atom(entrada("A" * 11, "2026-01-01"), extra='<!DOCTYPE feed [<!ENTITY a "b">]>')) is None, "feed con DOCTYPE o entidades: se rechaza")
ok(server.leer_feed(bueno + b" " * server.FEED_MAX) is None, "feed de más de 1 MB: se rechaza")

pedidas, respuesta = [], [bueno]
def falso(req, timeout=0):
    pedidas.append(req.full_url)
    if respuesta[0] is None:
        raise OSError("sin red")
    return io.BytesIO(respuesta[0])
server.urlopen = falso
f = call(anon, "/api/feed?id=" + UC)
ok("fallo" not in f and len(f["videos"]) == 2 and pedidas == ["https://www.youtube.com/feeds/videos.xml?channel_id=" + UC], "/api/feed pide el feed del canal")
call(anon, "/api/feed?id=" + UC)
ok(len(pedidas) == 1, "/api/feed guarda lo bueno un rato")
ok(f["ultimo"].startswith("2026-12-20"), "/api/feed: fecha del último vídeo")
respuesta[0] = atom(entrada("S" * 11, "2026-12-21T10:00:00+00:00", "shorts/"))
f = call(anon, "/api/feed?id=UC" + "s" * 22)
ok(f["videos"] == [] and f["fallo"] and f["ultimo"].startswith("2026-12-21"), "canal de solo Shorts: sin lista, pero con fecha")
for n, malo in enumerate([None, atom(), b"<html>404</html>"]):
    respuesta[0] = malo
    cid = "UC" + str(n) * 22
    ok(call(anon, "/api/feed?id=" + cid) == {"videos": [], "fallo": True}, "/api/feed: error, vacío u otra cosa = no comprobado")
n = len(pedidas); call(anon, "/api/feed?id=" + cid)
ok(len(pedidas) == n + 1, "un fallo no se guarda")
ok(all(call(anon, "/api/feed?id=" + x) == 400 for x in ["", "@canal", UC + "%0a", "UC&x=1"]) and len(pedidas) == n + 1, "un id que no empieza por UC no pide nada")
print("Todo bien")
