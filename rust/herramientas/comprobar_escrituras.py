"""T27: comprueba lo que escribió la app (BROTA_AUTOPRUEBA) en una copia de los datos de prueba.
Uso: comprobar_escrituras.py <carpeta antes> <carpeta despues>. Sale con error si algo no cuadra."""
import json, os, sys
antes, despues = sys.argv[1], sys.argv[2]
fallos = []
def ok(c, m):
    print(("OK   " if c else "FALLA ") + m)
    if not c: fallos.append(m)
def rd(d, n):
    with open(os.path.join(d, n), encoding="utf-8", newline="") as f: return f.read()
# 1) todo archivo que no es datos.json (ni copias/) queda igual byte a byte
for raiz, ds, fs in os.walk(antes):
    if "copias" in os.path.relpath(raiz, antes).split(os.sep): continue
    for f in fs:
        r = os.path.relpath(os.path.join(raiz, f), antes)
        if r == "datos.json": continue
        ok(open(os.path.join(antes, r), "rb").read() == open(os.path.join(despues, r), "rb").read(), "sin cambios: " + r)
a, d = json.loads(rd(antes, "datos.json")), json.loads(rd(despues, "datos.json"))
txt = rd(despues, "datos.json")
# 2) el archivo tiene el formato de Python (lo que escribe jsave de la 3.8): releerlo y reescribirlo da los mismos bytes
ok(json.dumps(d, ensure_ascii=False) == txt, "datos.json tiene el formato de Python (byte a byte)")
# 3) lo que debía cambiar
ok(d["interests"] == "Música, Cocina, Ciencia", "Empezar guarda los temas")
ok([v["id"] for v in d["liked"]] == ["AAAAAAAAAAA"], "Me gusta guardado")
ok([v["id"] for v in d["later"]] == ["AAAAAAAAAAA"], "Ver más tarde guardado")
ok([v["id"] for v in d["history"]] == ["BBBBBBBBBBB"] and isinstance(d["history"][0].get("t"), int), "historial: borrado y luego un vídeo nuevo, con hora")
ok(d["liked"][0]["title"] == "Vídeo X ñ 日本" and d["liked"][0]["duration"] == 125, "el vídeo se guarda con los campos de la 3.8")
ok(d["rev"] == a["rev"] + 6, "rev sube 1 por cada guardado (%s -> %s)" % (a["rev"], d["rev"]))
# 4) lo que NO debía cambiar
for k in a:
    if k not in ("interests", "liked", "later", "history", "rev"):
        ok(a[k] == d[k], "campo intacto: " + k)
# la 3.8 también reordena al cargar ({**EMPTY, **guardado}); aquí solo se exige que no se pierda ni se invente ninguna clave
ok(set(d.keys()) >= set(a.keys()), "no se pierde ninguna clave")
EMPTY = ["history", "liked", "blocked", "interests", "subs", "later", "hidden", "skips", "knobs", "wb", "insights", "lists", "shown", "genes", "rev", "claude", "reglas", "prueba", "cursos", "fed"]  # orden de server.py (EMPTY)
ok(list(d.keys()) == list(dict.fromkeys(EMPTY + list(a.keys()))), "las claves van en el orden de la 3.8 (EMPTY y luego las propias)")
# 5) la copia del día es el datos.json de antes
cop = [f for f in os.listdir(os.path.join(despues, "copias")) if f.startswith("datos-")] if os.path.isdir(os.path.join(despues, "copias")) else []
ok(len(cop) == 1, "hay copia del día de datos.json: %s" % cop)
if cop: ok(json.loads(rd(os.path.join(despues, "copias"), cop[0])) == a, "la copia del día es el datos.json original")
sys.exit(1 if fallos else 0)
