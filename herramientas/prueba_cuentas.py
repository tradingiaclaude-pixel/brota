# Prueba de cuentas, lista de espera, estadísticas, panel y chat de Brota con dos usuarios simulados (sin Google ni datos reales)
import json, os, sys, tempfile, threading, urllib.request, http.cookiejar
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server

server.HOME = tempfile.mkdtemp()
json.dump({"google_client_id": "prueba", "admins": ["ana@x.com"]}, open(os.path.join(server.HOME, "config.json"), "w"))
FAKE = {"tokA": {"sub": "1", "email": "ana@x.com", "name": "Ana", "picture": ""}, "tokB": {"sub": "2", "email": "beto@x.com", "name": "Beto", "picture": ""}}
def fake(c):
    if c not in FAKE: raise ValueError("token de Google no válido")
    return FAKE[c]
server.google_user = fake
httpd = server.make_server(8096); threading.Thread(target=httpd.serve_forever, daemon=True).start()

def client():
    return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
def call(op, path, body=None):
    req = urllib.request.Request("http://127.0.0.1:8096" + path, data=json.dumps(body).encode() if body is not None else None, headers={"Content-Type": "application/json"})
    try:
        return json.loads(op.open(req).read())
    except urllib.error.HTTPError as e:
        return {"http": e.code, **(json.loads(e.read() or b"{}") if e.headers.get("Content-Type") == "application/json" else {})}

A, B, N = client(), client(), client()
ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg)
ok(call(N, "/api/login", {"credential": "falso"}).get("http") == 400, "token falso rechazado")
ok(call(A, "/api/login", {"credential": "tokA"})["admin"] is True, "Ana entra y es administradora")
ok(call(B, "/api/login", {"credential": "tokB"})["admin"] is False, "Beto entra y no administra")
call(A, "/api/state", {"interests": "fútbol"}); call(B, "/api/state", {"interests": "cocina"})
ok(call(A, "/api/state")["interests"] == "fútbol" and call(B, "/api/state")["interests"] == "cocina", "cada cuenta tiene sus gustos")
ok(call(N, "/api/state")["interests"] == "", "sin cuenta, el Brota local no ve los de nadie")
ok(call(N, "/api/chat").get("http") == 401, "sin cuenta no hay chat")
ok(call(A, "/api/chat", {"to": "nadie@x.com", "x": "hola"}).get("http") == 400, "no se puede escribir a quien no está en Brota")
# desde la 3.1 los mensajes viajan cifrados de extremo a extremo: el servidor solo guarda texto cifrado (el cifrado en sí se prueba en prueba_mensajes.py)
import base64
E = lambda: {"v": 1, "d": "a" * 16, "iv": base64.b64encode(os.urandom(12)).decode(), "ct": base64.b64encode(bytes([143]) * 40).decode(), "k": {"a" * 16: base64.b64encode(os.urandom(60)).decode()}}
c = call(A, "/api/chat", {"to": "BETO@x.com"})["c"]
ok(call(A, "/api/chat", {"c": c, "x": "Mira este gol"}).get("http") == 400, "un mensaje sin cifrar se rechaza")
ok(call(A, "/api/chat", {"c": c, "e": E()}).get("ok"), "Ana manda un mensaje cifrado")
l = call(B, "/api/chat")
ok(len(l) == 1 and l[0]["unread"] == 1 and l[0]["name"] == "Ana", "Beto ve 1 mensaje sin leer de Ana")
m = call(B, f"/api/chat?c={c}")
ok(m["msgs"][0]["e"]["ct"] and not m["msgs"][0].get("x"), "el mensaje llega cifrado, sin texto legible")
ok(call(B, "/api/chat")[0]["unread"] == 0, "al abrirlo deja de estar sin leer")
ok(call(A, f"/api/chat?c={c}")["read"] == {}, "de fábrica, Ana no ve si Beto leyó (vistos apagados)")
call(B, "/api/perfil", {"mensajes": {"vistos": True}})
ok(max(call(A, f"/api/chat?c={c}")["read"].values()) >= m["msgs"][0]["t"], "si Beto enseña sus vistos, Ana ve el doble check de leído")
call(B, "/api/chat", {"c": c, "e": E(), "q": 1})
call(B, "/api/chat", {"c": c, "react": 1, "e": "❤️"})
m = call(A, f"/api/chat?c={c}")["msgs"]
ok(m[0]["r"] == {"2": "❤️"} and m[1]["q"] == 1, "reacción y respuesta citada")
call(B, "/api/chat", {"c": c, "react": 1, "e": "❤️"}); call(B, "/api/chat", {"c": c, "react": 1, "e": "💩"})
ok(call(A, f"/api/chat?c={c}")["msgs"][0].get("r") == {}, "la misma reacción la quita y las no permitidas no entran")
call(A, "/api/chat", {"c": c, "del": 2}); call(A, "/api/chat", {"c": c, "del": 1})
m = call(A, f"/api/chat?c={c}")["msgs"]
ok(m[0].get("del") and not m[1].get("del"), "borrar para todos solo los propios")
ok(call(N, f"/api/chat?c={c}").get("http") == 401 and call(client(), "/api/chat", {"c": c, "x": "x"}).get("http") == 401, "nadie de fuera lee ni escribe")
r1, r2 = call(N, "/api/espera", {"credential": "tokB", "plus": True}), call(N, "/api/espera", {"credential": "tokB"})
ok(r1["nuevo"] and not r2["nuevo"] and r2["puesto"] == 1, "lista de espera sin repetidos")
ok(call(B, "/api/admin").get("http") == 403, "Beto no ve el panel")
adm = call(A, "/api/admin")
ok(len(adm["users"]) == 2 and len(adm["espera"]) == 1 and adm["en_linea"] == 2, "panel: usuarios, lista de espera y gente en línea")
ok("stats" not in adm and all(call(N, r, {"p": "/"}).get("http") in (404, 405) for r in ("/api/v", "/api/telemetria", "/api/uso")), "sin telemetría: el panel no trae visitas ni referencias (quitadas en 512e38b)")
call(A, "/api/logout", {}); ok(call(A, "/api/chat").get("http") == 401, "cerrar sesión")
httpd.shutdown()
