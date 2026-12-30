# Prueba de «Importar de YouTube» (subscriptions.csv de Google Takeout): archivo bueno, vacío, gigante, ids falsos, repetidos, cabeceras en inglés y español,
# BOM, doble importación y un invitado de la red. Usa una carpeta temporal en 127.0.0.1: no toca datos reales ni llama a Google.
import json, os, sys, tempfile, threading, urllib.request
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server

server.HOME = tempfile.mkdtemp()
server.NOTA = os.path.join(server.HOME, "nota", "Brota.md")  # la nota de Obsidian de verdad no se toca
httpd = server.make_server(8097); threading.Thread(target=httpd.serve_forever, daemon=True).start()

def call(path, body=None):
    req = urllib.request.Request("http://127.0.0.1:8097" + path, data=json.dumps(body).encode() if body is not None else None, headers={"Content-Type": "application/json"})
    try:
        return json.loads(urllib.request.urlopen(req).read())
    except urllib.error.HTTPError as e:
        return {"http": e.code, **(json.loads(e.read() or b"{}") if e.headers.get("Content-Type") == "application/json" else {})}

ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg) or (cond or sys.exit(1))
cid = lambda n: "UC" + f"{n:022d}"
fila = lambda n, t=None: f"{cid(n)},http://www.youtube.com/channel/{cid(n)},{t or 'Canal ' + str(n)}"
ES = "ID del canal,URL del canal,Título del canal"
EN = "Channel Id,Channel Url,Channel Title"

r = call("/api/importar-subs", {"csv": "﻿" + ES + "\r\n" + fila(1) + "\r\n" + fila(2, '"Hola, mundo ""x"""') + "\r\n"})
ok(r.get("ok") and r["importados"] == 2 and r["ya"] == 0, "CSV bueno en español, con BOM y comas entre comillas: 2 canales")
ok([c["name"] for c in r["subs"]] == ["Canal 1", 'Hola, mundo "x"'], "los títulos con comas y comillas salen bien")
ok(call("/api/state")["subs"] == r["subs"] and r["rev"] >= 1, "quedan guardados en el estado")
r = call("/api/importar-subs", {"csv": EN + "\n" + fila(1) + "\n" + fila(2) + "\n" + fila(3)})
ok(r["importados"] == 1 and r["ya"] == 2 and len(r["subs"]) == 3, "cabecera en inglés; importar otra vez no duplica (1 nuevo, 2 ya tenidos)")
r = call("/api/importar-subs", {"csv": EN + "\n" + fila(1) + "\n" + fila(3)})
ok(r["importados"] == 0 and r["ya"] == 2 and len(r["subs"]) == 3, "todo repetido: 0 nuevos y nada cambia")
r = call("/api/importar-subs", {"csv": EN + "\n" + fila(4) + "\n" + fila(4, "Otro nombre") + "\n" + fila(4)})
ok(r["importados"] == 1 and len(r["subs"]) == 4, "repetidos dentro del mismo archivo cuentan una vez (se comparan por id, no por nombre)")
r = call("/api/importar-subs", {"csv": EN + "\nUCcorto,x,Falso\n" + "UC" + "!" * 22 + ",x,Falso\n@alguien,x,Falso\n" + fila(5)})
ok(r["importados"] == 1 and r["malas"] == 3 and len(r["subs"]) == 5, "ids falsos (cortos, con símbolos, @handle) se ignoran; el bueno entra")
raro = {n: f"'{t}" for n, t in ((6, "=SUMA(A1)"), (7, "+34 cocina"), (8, "-menos"), (9, "@arroba"))}
r = call("/api/importar-subs", {"csv": ES + "\n" + "\n".join(fila(n, t) for n, t in {**raro, 10: "'comillas'"}.items())})
ok([c["name"] for c in r["subs"][-5:]] == ["=SUMA(A1)", "+34 cocina", "-menos", "@arroba", "'comillas'"], "el apóstrofo que pone «Exportar CSV» contra las fórmulas se quita; los demás se quedan")
estado = call("/api/state"); estado["subs"] = estado["subs"][:5]; call("/api/state", estado)
for malo, que in [("", "vacío"), (EN + "\n", "solo cabecera"), ("hola\nmundo\n", "texto cualquiera"), (EN + "\nUCcorto,x,y\n", "solo ids falsos")]:
    r = call("/api/importar-subs", {"csv": malo})
    ok(r.get("http") == 400 and "no es el subscriptions.csv" in r["error"], f"CSV {que}: «no es el subscriptions.csv»")
ok(call("/api/importar-subs", {"csv": 5}).get("http") == 400 and call("/api/importar-subs", {}).get("http") == 400, "sin texto o con un tipo raro: 400")
antes = call("/api/state")["subs"]
gordo = EN + "\n" + "\n".join(fila(n) for n in range(10, 10 + 5001)) + "\n"
r = call("/api/importar-subs", {"csv": gordo})
ok(r.get("http") == 400 and "demasiado grande" in r["error"] and call("/api/state")["subs"] == antes, "más de 5.000 filas: mensaje y no se importa nada")
r = call("/api/importar-subs", {"csv": EN + "\n" + fila(6, "x" * (2 << 20))})
ok(r.get("http") == 400 and "demasiado grande" in r["error"] and call("/api/state")["subs"] == antes, "más de 2 MB: mensaje y no se importa nada")
r = call("/api/importar-subs", {"csv": EN + "\n" + "\n".join(fila(n) for n in range(10, 10 + 5000)) + "\n"})
ok(r.get("ok") and r["importados"] == 2995 and r["fuera"] == 2005 and len(r["subs"]) == 3000, "5.000 filas justas entran hasta el tope de 3.000 suscripciones y avisa de las que no caben")
ok(len(call("/api/state")["subs"]) == 3000, "el guardado normal ya no recorta a 300")
orig = server.Handler.guest
server.Handler.guest = lambda self: True
r = call("/api/importar-subs", {"csv": EN + "\n" + fila(9000)})
server.Handler.guest = orig
ok(r.get("http") == 403 and not any(c["id"] == cid(9000) for c in call("/api/state")["subs"]), "un invitado de la red no puede importar (403) y no cambia nada")
# canal que ya no existe: 404 solo si YouTube lo confirma; sin conexión (o con el canal vivo) sigue la respuesta normal. Sin llamar a YouTube: se sustituyen las dos consultas
canal0, existe0 = server.channel, server.canal_no_existe
server.channel = lambda cid, tab, n, *a: {"name": None, "videos": []}
server.canal_no_existe = lambda cid: True
ok(call("/api/channel?id=" + cid(1)).get("http") == 404, "canal confirmado como inexistente: 404")
server.canal_no_existe = lambda cid: False
ok(call("/api/channel?id=" + cid(1)).get("http") is None, "sin confirmación (p. ej. sin conexión): no es un 404")
server.channel = lambda cid, tab, n, *a: {"name": "Vivo", "videos": [{"id": "x"}]}
server.canal_no_existe = lambda cid: True
ok(call("/api/channel?id=" + cid(1)).get("name") == "Vivo", "canal con vídeos: nunca 404")
server.channel, server.canal_no_existe = canal0, existe0
print("Todo bien")
