"""Títulos y búsquedas en el idioma de la app, sin red (yt-dlp simulado). Uso: python -X utf8 herramientas/prueba_idioma.py"""
import json
import os
import pathlib
import re
import sys
import tempfile

raiz = pathlib.Path(__file__).resolve().parent.parent
os.environ["BROTA_HOME"] = tempfile.mkdtemp(prefix="brota-idioma-")
sys.path.insert(0, str(raiz))
import server  # noqa: E402

pedidos = []


def falso(*args):
    hl = next(a.split("=")[1] for a in args if a.startswith("youtube:lang="))
    pedidos.append(hl)
    ids = ["aaaaaaaaaaa", "bbbbbbbbbbb"] if hl in ("es", "en") else ["aaaaaaaaaaa"]  # a la segunda le falta un vídeo
    return {"channel": "Canal", "entries": [{"id": i, "title": f"{hl} {i}", "view_count": 1600000 if hl in ("es", "en") else 16} for i in ids]}


server.jget = falso
assert [server.idioma_yt(x) for x in ("es", "zh-TW", "zh-tw", "pt", "", None)] == ["es", "zh-TW", "es", "es", "es", "es"]

for pide in (lambda hl: server.search("x", 2, "", hl), lambda hl: server.channel("@x", "videos", 2, hl)["videos"]):
    server.CACHE.clear()
    for hl, esperados in (("es", ["es"]), ("en", ["en"]), ("de", ["en", "de"])):
        pedidos.clear()
        vids = pide(hl)
        assert pedidos == esperados, (hl, pedidos)  # otro idioma no coge lo guardado del anterior
        assert [v["view_count"] for v in vids] == [1600000, 1600000], (hl, vids)  # las cifras, nunca las del idioma que se leen mal
        assert [v["title"].split()[0] for v in vids] == ([hl, hl] if hl != "de" else ["de", "en"]), (hl, vids)
        pedidos.clear()
        assert pide(hl) == vids and not pedidos, (hl, "no se ha guardado")

# Explorar: cada término de búsqueda está en los 6 diccionarios (Canarias son nombres propios y va aparte)
pagina = (raiz / "index.html").read_text(encoding="utf-8")
dic = json.loads(next(l for l in pagina.splitlines() if l.startswith("const I18N = "))[len("const I18N = "):].rstrip(";"))
explorar = re.search(r"^const EXPLORE = \{(.*)\};", pagina, re.M)[1]
terminos = [t for t in re.findall(r': "([^"]*)"', explorar) if t != "Canarias"]
assert len(terminos) == 12, terminos
faltan = [(i, t) for i in dic for t in terminos if not dic[i].get(t)]
assert not faltan, faltan
assert "search(tr(EXPLORE[cat] || cat)" in pagina, "Explorar no traduce el término"
assert sorted(dic) == sorted(i for i in server.IDIOMAS_YT if i != "es")
print("Bien: idioma en búsquedas, canales y Explorar.")
