"""Compara dos carpetas: mismo contenido JSON y, con --bytes, mismos bytes. Uso: comparar_json.py A B [--bytes]"""
import json, os, sys

a, b, por_bytes = sys.argv[1], sys.argv[2], "--bytes" in sys.argv
def lista(d):
    return sorted(os.path.relpath(os.path.join(r, f), d).replace(os.sep, "/") for r, _, fs in os.walk(d) for f in fs if f.endswith(".json"))
la, lb = lista(a), lista(b)
fallos = []
if la != lb:
    fallos.append(f"archivos distintos: {la} / {lb}")
for n in la:
    if n not in lb:
        continue
    ta, tb = open(os.path.join(a, n), "rb").read(), open(os.path.join(b, n), "rb").read()
    if json.loads(ta) != json.loads(tb):
        fallos.append(f"{n}: contenido distinto")
    elif por_bytes and ta != tb:
        fallos.append(f"{n}: mismo contenido pero bytes distintos")
print("\n".join(fallos) if fallos else f"OK: {len(la)} archivos iguales" + (" (byte a byte)" if por_bytes else ""))
sys.exit(1 if fallos else 0)
