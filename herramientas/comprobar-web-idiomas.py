"""Prueba de la web (docs/index.html): los 7 idiomas tienen los mismos textos y el script no esta roto.
Uso: python -X utf8 -I herramientas/comprobar-web-idiomas.py"""
import json, re, subprocess, sys, tempfile, os
ruta = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "index.html")
s = open(ruta, encoding="utf-8").read()
fallos = []
IDIOMAS = ["es", "en", "fr", "de", "zh-Hans", "zh-Hant", "ja"]
m = re.search(r"const T = (\{.*?\});\nconst IDIOMAS", s, re.S)
T = json.loads(m.group(1).replace("<\\/", "</"))
if sorted(T) != sorted(IDIOMAS): fallos.append(f"idiomas en T: {sorted(T)}")
claves = set(T["es"])
for l in IDIOMAS:
    if set(T[l]) != claves: fallos.append(f"{l}: faltan {sorted(claves - set(T[l]))[:5]} sobran {sorted(set(T[l]) - claves)[:5]}")
    vacios = [k for k, v in T[l].items() if v.strip() == ""]
    if vacios: fallos.append(f"{l}: vacios {vacios[:5]}")
cuerpo = s.split("<script>")[1 if "application/ld+json" not in s.split("<script>")[0] else 2] if False else s
usados = set(re.findall(r'data-(?:t|alt|aria)="([a-z0-9-]+)"', s))
for k in sorted(usados):
    if k not in claves: fallos.append(f"el HTML usa {k} y no esta en los textos")
for k in ["titulo", "descripcion", "og-descripcion", "selector-beta", "aria-idioma", "tema-oscuro", "tema-claro"]:
    if k not in claves: fallos.append(f"falta {k}")
if re.search(r'class="(?:[^"]*\s)?(es|en)(?:\s[^"]*)?"', s): fallos.append('quedan clases class="es"/class="en"')
# el texto fijo del HTML (lo que ven buscadores y quien no tiene JS) debe ser el del diccionario es
for _, k, t in re.findall(r'<(\w+)[^>]*data-t="([a-z0-9-]+)"[^>]*>([^<]*)</\1>', s):
    if k in claves and t != T["es"][k]: fallos.append(f"HTML estatico de {k} distinto del diccionario es")
# la version sale de UN sitio (VERSION) y debe coincidir con el JSON de buscadores, los textos fijos y version.txt
vers = re.search(r'const VERSION = "([0-9.]+)"', s).group(1)
if re.search(r'"softwareVersion":"([0-9.]+)"', s).group(1) != vers: fallos.append("softwareVersion no coincide con VERSION")
if set(re.findall(r"<span data-v>([^<]*)</span>", s)) != {vers}: fallos.append("algun data-v no coincide con VERSION")
con_version = [k for k, v in T["es"].items() if "<span data-v>" in v]
if not con_version: fallos.append("ningun texto lleva <span data-v>")
for l in IDIOMAS:
    for k in con_version:
        if f"<span data-v>{vers}</span>" not in T[l][k]: fallos.append(f"{l}: {k} no lleva la version {vers}")
vt = open(os.path.join(os.path.dirname(ruta), "..", "version.txt"), encoding="utf-8").read()
if f"StringStruct('ProductVersion', '{vers}')" not in vt: fallos.append(f"VERSION {vers} no coincide con version.txt")
if "data-i=\"s" in s: fallos.append("queda data-i=\"s…\" (choca con los botones de capturas)")
if "prefers-reduced-motion: reduce" not in s: fallos.append("falta prefers-reduced-motion")
if 'id="tema"' not in s or 'id="lang"' not in s: fallos.append("faltan el boton de tema o el selector de idioma")
js = "//" + s.split("<script>\n// Idioma")[1].split("</script>")[0]
with tempfile.NamedTemporaryFile("w", suffix=".js", delete=False, encoding="utf-8") as f: f.write(js)
r = subprocess.run(["node", "--check", f.name], capture_output=True, text=True)
os.unlink(f.name)
if r.returncode: fallos.append("sintaxis JS: " + r.stderr[:300])
print(f"{len(claves)} claves x {len(IDIOMAS)} idiomas; {len(fallos)} fallos")
for x in fallos: print(" -", x)
sys.exit(1 if fallos else 0)
