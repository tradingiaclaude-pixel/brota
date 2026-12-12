"""T23 F1 paso 2: Python y Rust se comprueban entre si en cuentas y sesiones (solo datos de prueba).
  cuentas_python.py preparar CARPETA   -> el servidor Python real crea 2 perfiles con sesion, notas, clave y auditoria
  cuentas_python.py comprobar ENTRADA SALIDA -> Python lee lo que Rust anadio en SALIDA y lo da por bueno (o falla)
"""
import base64, time, http.cookiejar, json, os, sys, tempfile, threading, urllib.request
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
import server

PUERTO = 8097 if "preparar" in sys.argv[1:2] else 8098  # otro puerto al comprobar: en Linux el anterior sigue ocupado un rato


def servir(carpeta):
    server.HOME = carpeta
    httpd = server.make_server(PUERTO)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return httpd


def cliente(cookie=None):
    jar = http.cookiejar.CookieJar()
    op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
    if cookie:
        op.addheaders = [("Cookie", "brota=" + cookie)]
    return op, jar


def llamar(op, ruta, cuerpo=None):
    req = urllib.request.Request(f"http://127.0.0.1:{PUERTO}{ruta}", data=json.dumps(cuerpo).encode() if cuerpo is not None else None, headers={"Content-Type": "application/json"})
    return json.loads(op.open(req).read())


def token_de(jar):
    return next(c.value for c in jar if c.name == "brota")


def preparar(carpeta):
    os.makedirs(carpeta, exist_ok=True)
    json.dump({}, open(os.path.join(carpeta, "config.json"), "w"))
    httpd = servir(carpeta)
    a, ja = cliente()
    b, jb = cliente()
    llamar(a, "/api/perfil", {"name": "Ana Pérez 😀"})
    llamar(a, "/api/perfil", {"nota": "de viaje"})
    llamar(a, "/api/perfil", {"foto": "data:image/png;base64," + base64.b64encode(b"\x89PNG\r\n\x1a\nfoto de Python").decode()})
    llamar(a, "/api/perfil", {"clave": {"id": "00000000000000a1", "x": "A" * 43, "y": "B" * 43}})
    time.sleep(0.05)
    llamar(a, "/api/perfil", {"clave": {"id": "00000000000000a2", "x": "C" * 43, "y": "D" * 43}})
    llamar(b, "/api/perfil", {"name": "Cierra Sesión"})
    open(os.path.join(carpeta, "token_ana.txt"), "w").write(token_de(ja))
    open(os.path.join(carpeta, "token_cierra.txt"), "w").write(token_de(jb))
    httpd.shutdown()
    print("preparado:", sorted(os.listdir(carpeta)))


def comprobar(entrada, salida):
    fallos = []
    ok = lambda cond, msg: (print(("OK  " if cond else "MAL ") + msg), None if cond else fallos.append(msg))
    server.HOME = salida
    aud = os.path.join(salida, "auditoria")
    dias = sorted(n[10:20] for n in os.listdir(aud))
    ok(dias != [] and all(server.verificar_auditoria(d) is None for d in dias), f"Python da por integra la auditoria que sigue la cadena de Rust ({dias})")
    lineas = sum(len(open(os.path.join(aud, n), encoding="utf-8").read().splitlines()) for n in os.listdir(aud))
    ok(lineas >= 4, f"la auditoria tiene las lineas de Python y de Rust ({lineas})")
    ok(open(os.path.join(entrada, "clave.json"), "rb").read() == open(os.path.join(salida, "clave.json"), "rb").read(), "clave.json queda intacta")
    for n in ("usuarios.json", "sesiones.json"):
        t = open(os.path.join(salida, n), encoding="utf-8").read()
        ok(t == json.dumps(json.loads(t), ensure_ascii=False), f"{n}: mismo formato de texto que Python")
    tok = lambda n: open(os.path.join(salida, n)).read().strip()
    httpd = servir(salida)
    op, _ = cliente(tok("token_ana.txt"))
    me = llamar(op, "/api/config")["me"]
    ok(me and me["name"] == "Ana Pérez 😀" and me["nota"]["x"] == "con nota de Rust" and me["t"] > 0, "Python reconoce a Ana y ve la nota que puso Rust")
    cl = list(me["claves"])
    foto = me["picture"].rsplit("id=", 1)[-1]
    ok(me["picture"].startswith("/api/media?id=") and foto.endswith(".webp") and open(os.path.join(salida, "media", foto), "rb").read().startswith(b"RIFF"), "Python ve la foto nueva que puso Rust")
    ok(len(os.listdir(os.path.join(salida, "media"))) == 1, "la foto de Python la borro Rust: solo queda una en media/")
    ok(cl == ["00000000000000a3", "00000000000000a2", "00000000000000a1"], f"Python ve las 3 claves en orden, la de Rust primero ({cl})")
    op, _ = cliente(tok("token_rust.txt"))
    me = llamar(op, "/api/config")["me"]
    ok(me and me["name"] == "Beto Ñandú" and me["anon"] is True and me["sub"].startswith("b-"), "Python acepta la sesion y el perfil que creo Rust")
    op, _ = cliente(tok("token_google.txt"))
    cfg = llamar(op, "/api/config")
    ok(cfg["me"] and cfg["me"]["sub"] == "g-1010" and cfg["me"]["email"] == "gina@example.com" and cfg["me"]["name"] == "Gina" and cfg["admin"] is True, "Python acepta la sesion de Google que creo Rust y la ve como administradora")
    ok(cfg["google"] == "cliente-123", "Python lee el google_client_id de config.json")
    op, _ = cliente(tok("token_cierra.txt"))
    ok(llamar(op, "/api/config")["me"] is None, "la sesion que cerro Rust ya no vale en Python")
    httpd.shutdown()
    print("FALLOS: " + "; ".join(fallos) if fallos else "TODO OK")
    sys.exit(1 if fallos else 0)


if __name__ == "__main__":
    if sys.argv[1] == "preparar":
        preparar(sys.argv[2])
    else:
        comprobar(sys.argv[2], sys.argv[3])
