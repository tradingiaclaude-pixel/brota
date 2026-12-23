"""Comprueba que los 6 diccionarios de la app tienen las mismas claves (y las usadas con tr("…"), las de Explorar y las pestañas del canal) sin valores vacíos.
No comprueba que todos los textos de las pantallas estén traducidos. Uso: python -X utf8 herramientas/comprobar-app-idiomas.py [index.html]"""
import json
import pathlib
import re
import sys

IDIOMAS = ["en", "fr", "de", "zh-CN", "zh-TW", "ja"]  # el español es el texto de partida

ruta = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent.parent / "index.html")
codigo = ruta.read_text(encoding="utf-8")
linea = next(l for l in codigo.splitlines() if l.startswith("const I18N = "))
dic = json.loads(linea[len("const I18N = "):].rstrip().rstrip(";"))
usadas = {json.loads(m) for m in re.findall(r'\btr\(\s*("(?:[^"\\\n]|\\.)*")\s*[,)]', codigo)}
# Las etiquetas de Explorar y las pestañas del canal se traducen solas al pintarse, sin tr("…"): se exigen aparte
explorar = next(l for l in codigo.splitlines() if l.startswith("const EXPLORE = "))
etiquetas = {a or b for a, b in re.findall(r'(?:"([^"]+)"|(\w+)): "', explorar)}
etiquetas |= set(re.findall(r'\bT\("\w+", "([^"]+)"\)', codigo))
claves = set().union(usadas, etiquetas - {"Shorts"}, *dic.values())  # «Shorts» se dice igual en todos

fallos = [f"falta el idioma {i}" for i in IDIOMAS if i not in dic]
for idioma, textos in dic.items():
    fallos += [f"{idioma}: falta {k!r}" for k in sorted(claves - set(textos))]
    fallos += [f"{idioma}: vacío {k!r}" for k, v in textos.items() if k.strip() and not v.strip()]

print("\n".join(fallos) or f"Bien: {len(claves)} textos en {len(dic)} idiomas.")
sys.exit(1 if fallos else 0)
