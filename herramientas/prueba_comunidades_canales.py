# Prueba de comunidades (como en WhatsApp) y canales de Brota (como en YouTube), con datos en una carpeta temporal.
# Si hay FFmpeg, crea dos vídeos de 2 segundos (MP4 y AVI) para probar la subida, la conversión y la reproducción por trozos.
import base64, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error, http.cookiejar
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
server.HOME = tempfile.mkdtemp()
httpd = server.make_server(8099); threading.Thread(target=httpd.serve_forever, daemon=True).start()
B = "http://127.0.0.1:8099"


def cliente():
    return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))


def pide(op, path, body=None, metodo=None, datos=None, cab=None):
    req = urllib.request.Request(B + path, data=datos if datos is not None else json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json", **(cab or {})}, method=metodo)
    try:
        r = op.open(req); raw = r.read()
        return json.loads(raw) if r.headers.get("Content-Type") == "application/json" else {"bytes": raw, "code": r.status, "rango": r.headers.get("Content-Range"), "tipo": r.headers.get("Content-Type")}
    except urllib.error.HTTPError as e:
        return {"http": e.code, **(json.loads(e.read() or b"{}") if e.headers.get("Content-Type") == "application/json" else {})}


ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg)
A, Bt, C, D = cliente(), cliente(), cliente(), cliente()
a, b, c, d = (pide(x, "/api/perfil", {"name": n})["me"] for x, n in ((A, "Ana"), (Bt, "Beto"), (C, "Carla"), (D, "Dani")))
E = lambda: {"v": 1, "d": "a" * 16, "iv": base64.b64encode(os.urandom(12)).decode(), "ct": base64.b64encode(b"x" * 30).decode(), "k": {"a" * 16: base64.b64encode(os.urandom(60)).decode()}}

# --- Comunidades ---
ok(pide(A, "/api/comunidad", {"crear": {"name": "  "}}).get("http") == 400, "una comunidad necesita nombre")
com = pide(A, "/api/comunidad", {"crear": {"name": "Vecinos", "desc": "El barrio", "members": [b["sub"], c["sub"], "inventado"]}})["id"]
lista = pide(Bt, "/api/comunidad")
ok(len(lista) == 1 and lista[0]["name"] == "Vecinos" and lista[0]["n"] == 3 and not lista[0]["admin"], "Beto está en «Vecinos» (3 miembros, sin el inventado) y no es administrador")
ok(pide(D, "/api/comunidad") == [] and pide(D, f"/api/comunidad?id={com}").get("http") == 404, "Dani no ve la comunidad")
av = lista[0]["avisos"]
ok(pide(Bt, "/api/chat", {"c": av, "e": E()}).get("http") == 400, "en Avisos Beto no puede escribir")
ok(pide(A, "/api/chat", {"c": av, "e": E()}).get("ok"), "en Avisos la administradora sí")
ok(pide(Bt, "/api/chat", {"c": av, "react": 1, "e": "👍"}).get("ok"), "pero Beto puede reaccionar a un aviso")
ok(pide(Bt, "/api/comunidad", {"grupo": {"id": com, "name": "Fiestas"}}).get("http") == 400, "solo los administradores crean grupos")
pide(A, "/api/comunidad", {"grupo": {"id": com, "name": "Fiestas"}})
g = pide(Bt, f"/api/comunidad?id={com}")["grupos"][0]
ok(g["name"] == "Fiestas" and not g["dentro"] and g["n"] == 1, "Beto ve el grupo «Fiestas» y aún no está dentro")
pide(A, "/api/chat", {"c": g["c"], "e": E()})  # un mensaje antes de que entre Beto
time.sleep(0.01)
pide(Bt, "/api/comunidad", {"unirse": {"id": com, "c": g["c"]}})
ok(pide(Bt, f"/api/chat?c={g['c']}")["msgs"] == [], "al entrar, Beto no ve los mensajes de antes (tampoco se cifraron para él)")
pide(A, "/api/chat", {"c": g["c"], "e": E()})
ok(len(pide(Bt, f"/api/chat?c={g['c']}")["msgs"]) == 1, "y sí los nuevos")
ok(pide(D, "/api/comunidad", {"unirse": {"id": com, "c": g["c"]}}).get("http") == 404, "quien no es de la comunidad no puede entrar en sus grupos")
pide(A, "/api/comunidad", {"añadir": {"id": com, "members": [d["sub"]]}})
ok(pide(D, f"/api/comunidad?id={com}")["n"] == 4 and d["sub"] in pide(D, f"/api/chat?c={av}")["members"], "la administradora añade a Dani: entra en la comunidad y en Avisos")
ok(pide(D, f"/api/chat?c={av}")["msgs"] == [], "Dani no ve los avisos de antes de entrar")
pide(A, "/api/comunidad", {"salir": com})
info = pide(Bt, f"/api/comunidad?id={com}")
ok(info["n"] == 3 and a["sub"] not in info["gente"] and pide(A, "/api/comunidad") == [], "Ana sale de la comunidad y de sus grupos")
ok(pide(Bt, "/api/comunidad")[0]["admin"], "la comunidad no se queda sin administrador: pasa al siguiente")

# --- Canales ---
ok(pide(A, f"/api/canalb?id={a['sub']}").get("nuevo"), "Ana aún no tiene canal")
pide(A, "/api/canalb", {"crear": {"name": "Cocina de Ana", "desc": "Recetas"}})
ok(pide(Bt, "/api/canalb")[0]["name"] == "Cocina de Ana", "Beto ve el canal de Ana")
ok(pide(A, "/api/subir", metodo="PUT", datos=b"MZ\x90\x00" + bytes(500), cab={"Content-Type": "application/octet-stream"}).get("http") == 400, "un .exe disfrazado de vídeo se rechaza")
ok(pide(D, "/api/canalb", {"video": {"archivo": "x.mp4", "title": "T"}}).get("http") == 400, "sin canal no se pone ningún vídeo")
if server.FFMPEG:
    tmp = tempfile.mkdtemp()
    for ext in ("mp4", "avi"):
        subprocess.run([server.FFMPEG, "-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=duration=2:size=320x240:rate=15", "-f", "lavfi", "-i", "sine=duration=2",
                        "-shortest", "-pix_fmt", "yuv420p", os.path.join(tmp, "v." + ext)], check=True)
    mp4, avi = (open(os.path.join(tmp, "v." + e), "rb").read() for e in ("mp4", "avi"))
    r = pide(A, "/api/subir", metodo="PUT", datos=mp4, cab={"Content-Type": "video/mp4"})
    ok(r.get("estado") == "listo" and r["archivo"].endswith(".mp4"), "MP4 subido, listo al momento")
    ok(pide(Bt, "/api/canalb", {"video": {"archivo": r["archivo"], "title": "Robado"}}).get("http") == 400, "Beto no puede poner en su canal un vídeo que subió Ana")
    pide(A, "/api/canalb", {"video": {"archivo": r["archivo"], "title": "Tortilla", "desc": "Con cebolla", "dur": 2}})
    v = pide(Bt, f"/api/canalb?id={a['sub']}")["videos"][0]
    ok(v["title"] == "Tortilla" and v["poster"].endswith(".jpg") and v["estado"] == "listo", "el vídeo sale en el canal, con miniatura sacada del vídeo")
    t = pide(Bt, "/api/bvideo?id=" + v["archivo"], cab={"Range": "bytes=100-199"})
    ok(t.get("code") == 206 and len(t["bytes"]) == 100 and t["rango"] == f"bytes 100-199/{len(mp4)}" and t["tipo"] == "video/mp4", "se reproduce por trozos (para avanzar y retroceder)")
    ok(pide(cliente(), "/api/bvideo?id=" + v["archivo"]).get("http") == 404, "sin perfil no se ve")
    r2 = pide(A, "/api/subir", metodo="PUT", datos=avi, cab={"Content-Type": "video/x-msvideo"})
    ok(r2.get("estado") == "convirtiendo" and r2["archivo"].endswith(".mp4"), "AVI subido: se convierte a MP4")
    pide(A, "/api/canalb", {"video": {"archivo": r2["archivo"], "title": "Paella"}})
    for _ in range(60):
        if pide(A, "/api/subida?id=" + r2["archivo"]).get("estado") != "convirtiendo":
            break
        time.sleep(0.5)
    v2 = next(x for x in pide(Bt, f"/api/canalb?id={a['sub']}")["videos"] if x["title"] == "Paella")
    ok(v2["estado"] == "listo" and v2["poster"] and pide(Bt, "/api/bvideo?id=" + v2["archivo"]).get("code") == 200, "el AVI convertido ya se ve, con su miniatura")
    pide(Bt, "/api/canalb", {"suscribir": a["sub"]}); pide(Bt, "/api/canalb", {"visto": [a["sub"], v["id"]]})
    ch = pide(Bt, f"/api/canalb?id={a['sub']}")
    ok(ch["subs"] == 1 and ch["suscrito"] and next(x for x in ch["videos"] if x["id"] == v["id"])["vistas"] == 1, "Beto se suscribe y su visita cuenta")
    ruta = os.path.join(server.HOME, "videos", v["archivo"])
    pide(A, "/api/canalb", {"borrar": v["id"]})
    ok(not os.path.exists(ruta) and len(pide(A, f"/api/canalb?id={a['sub']}")["videos"]) == 1, "borrar un vídeo quita también su archivo")
    shutil.rmtree(tmp, ignore_errors=True)
else:
    print("(sin FFmpeg: se salta la parte de subir vídeos)")
