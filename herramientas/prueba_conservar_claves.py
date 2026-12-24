# La 3.8 comparte datos.json con la versión en Rust: al guardar no puede borrar las claves que no conoce.
# Usa una carpeta temporal y un puerto libre en 127.0.0.1: no toca datos reales ni llama a Google.
import http.cookiejar, json, os, sys, tempfile, threading, urllib.request
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server

json.dump({"google_client_id": "prueba"}, open(os.path.join(server.HOME, "config.json"), "w"))
server.google_user = lambda c: {"sub": "1", "email": "ana@x.com", "name": "Ana", "picture": ""}
httpd = server.make_server(0); threading.Thread(target=httpd.serve_forever, daemon=True).start()
base = "http://127.0.0.1:%d" % httpd.server_address[1]

def call(op, path, body=None):
    req = urllib.request.Request(base + path, data=json.dumps(body).encode() if body is not None else None, headers={"Content-Type": "application/json"})
    return json.loads(op.open(req).read())

ok = lambda cond, msg: print(("OK  " if cond else "MAL ") + msg) or (cond or sys.exit(1))
DE_RUST = {"blockedIds": {"Canal X": "UC" + "x" * 22}, "noShorts": True, "subsSeen": {"UC" + "a" * 22: "abc"}, "inventada": [1, {"b": 2}]}
# lo que manda la interfaz 3.8 al guardar: ninguna de las claves de arriba
GUARDADO = {"history": [], "liked": [], "blocked": ["Canal X"], "interests": "nuevo", "subs": [], "later": [], "claude": False}
CSV = "Channel Id,Channel Url,Channel Title\nUC" + "b" * 22 + ",x,inventado\n"

def probar(op, archivo, quien):
    ruta = os.path.join(server.HOME, archivo)
    leer = lambda: json.load(open(ruta, encoding="utf-8"))
    os.makedirs(os.path.dirname(ruta), exist_ok=True)
    json.dump({**DE_RUST, "blocked": ["Canal X"], "interests": "viejo", "rev": 3}, open(ruta, "w", encoding="utf-8"))
    r = call(op, "/api/state", {**GUARDADO, "rev": 3, "intrusa": "x"})
    d = leer()
    ok(r.get("ok") and d["interests"] == "nuevo" and d["rev"] == 4, f"{quien}: el guardado normal entra")
    ok(all(d.get(k) == v for k, v in DE_RUST.items()), f"{quien}: las claves que la 3.8 no conoce siguen iguales (faltan o cambian: {[k for k, v in DE_RUST.items() if d.get(k) != v]})")
    ok("intrusa" not in d, f"{quien}: una clave desconocida que llega en la petición no se guarda")
    ok(call(op, "/api/importar-subs", {"csv": CSV}).get("importados") == 1, f"{quien}: la importación de suscripciones entra")
    d = leer()
    ok(all(d.get(k) == v for k, v in DE_RUST.items()), f"{quien}: la importación también las conserva")

    call(op, "/api/state", {**{k: v for k, v in GUARDADO.items() if k != "blocked"}, "rev": d["rev"]})
    d = leer()
    ok(d["blockedIds"] == DE_RUST["blockedIds"], f"{quien}: un guardado sin «blocked» no borra los ids bloqueados")
    call(op, "/api/state", {**GUARDADO, "rev": d["rev"]})  # vuelve a estar bloqueado por nombre
    d = leer()
    call(op, "/api/state", {**GUARDADO, "blocked": [], "rev": d["rev"]})
    ok(leer()["blockedIds"] == {} and leer()["subsSeen"] == DE_RUST["subsSeen"], f"{quien}: desbloquear un canal quita también su id, y nada más")

    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "noShorts": False})
    ok(leer()["noShorts"] is False, f"{quien}: «Ocultar Shorts» que manda la web se guarda en el servidor")
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "noShorts": "no"})
    ok(leer()["noShorts"] is False, f"{quien}: un «noShorts» que no es verdadero/falso se ignora")
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"]})
    ok(leer()["noShorts"] is False, f"{quien}: un guardado sin «noShorts» no lo borra")
    visto = {"UC" + "c" * 22: ["v1", "v2"]}
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "subsSeen": visto})
    ok(leer()["subsSeen"] == visto, f"{quien}: lo visto en «Suscripciones» que manda la web se guarda en el servidor")
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "subsSeen": [1]})
    ok(leer()["subsSeen"] == visto, f"{quien}: un «subsSeen» que no es un objeto se ignora")
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"]})
    ok(leer()["subsSeen"] == visto, f"{quien}: un guardado sin «subsSeen» no lo borra")
    lleno = {"UC%022d" % i: ["v%010d" % j for j in range(40)] for i in range(server.SUBS_MAX)}  # lo más que guarda la página: 40 por canal
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "subsSeen": lleno})
    ok(leer()["subsSeen"] == lleno, f"{quien}: lo visto de {server.SUBS_MAX} canales también se guarda")
    curso = lambda n: {"UC" + "c" * 22: {"name": "Curso", "hechos": {"v%010d" % i: ["concepto"] * 6 for i in range(n)}}}
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "cursos": curso(3000)})  # unos 270 KB
    ok(leer()["cursos"] == curso(3000), f"{quien}: lo aprendido en 3000 lecciones se guarda")
    for que, cursos in (("que no cabe", curso(20000)), ("que no es un objeto", [1])):
        call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "cursos": cursos})
        ok(leer()["cursos"] == curso(3000), f"{quien}: un «cursos» {que} no borra lo aprendido")
    call(op, "/api/state", {**GUARDADO, "rev": leer()["rev"], "cursos": {}})
    ok(leer()["cursos"] == {}, f"{quien}: un «cursos» vacío sí se guarda")

probar(urllib.request.build_opener(), "datos.json", "sin cuenta")
ana = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
call(ana, "/api/login", {"credential": "inventada"})
probar(ana, server.user_file({"sub": "1"}), "con cuenta")
print("Todo bien")
