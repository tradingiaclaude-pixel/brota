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
    vacios = [k for k, v in T[l].items() if v.strip() == "" and k != "sufijo" and not (k == "para" and l in ("zh-Hans", "zh-Hant", "ja"))]
    if vacios: fallos.append(f"{l}: vacios {vacios[:5]}")
cuerpo = s.split("<script>")[1 if "application/ld+json" not in s.split("<script>")[0] else 2] if False else s
usados = set(re.findall(r'data-(?:t|alt|aria)="([a-z0-9-]+)"', s)) | set(re.findall(r'"(s13[67])"', s))
for k in sorted(usados):
    if k not in claves: fallos.append(f"el HTML usa {k} y no esta en los textos")
for k in ["titulo", "descripcion", "og-descripcion", "selector-beta", "para", "resta", "nota-1", "nota-2", "nota-3"] + [f"mot-{i}" for i in range(1, 7)]:
    if k not in claves: fallos.append(f"falta {k}")
if re.search(r'class="(?:[^"]*\s)?(es|en)(?:\s[^"]*)?"', s): fallos.append('quedan clases class="es"/class="en"')
# el texto fijo del HTML (lo que ven buscadores y quien no tiene JS) debe ser el del diccionario es
for k, t in re.findall(r'<span[^>]*data-t="(s\d+)"[^>]*>([^<]*)</span>', s):
    if k in claves and t != T["es"][k]: fallos.append(f"HTML estatico de {k} distinto del diccionario es")
# la version sale de UN sitio (VERSION) y debe coincidir con el JSON de buscadores, los textos fijos y version.txt
vers = re.search(r'const VERSION = "([0-9.]+)"', s).group(1)
if re.search(r'"softwareVersion":"([0-9.]+)"', s).group(1) != vers: fallos.append("softwareVersion no coincide con VERSION")
if set(re.findall(r"<span data-v>([^<]*)</span>", s)) != {vers}: fallos.append("algun data-v no coincide con VERSION")
for l in IDIOMAS:
    if f"<span data-v>{vers}</span>" not in T[l]["s010"]: fallos.append(f"{l}: s010 no lleva la version {vers}")
vt = open(os.path.join(os.path.dirname(ruta), "..", "version.txt"), encoding="utf-8").read()
if f"StringStruct('ProductVersion', '{vers}')" not in vt: fallos.append(f"VERSION {vers} no coincide con version.txt")
if "data-i=\"s" in s: fallos.append("queda data-i=\"s…\" (choca con los botones de capturas)")
if '3.7' in T["es"].get("s043", ""): fallos.append("s043 dice 3.7")
js = "//" + s.split("<script>\n// Idioma")[1].split("</script>")[0]
with tempfile.NamedTemporaryFile("w", suffix=".js", delete=False, encoding="utf-8") as f: f.write(js)
r = subprocess.run(["node", "--check", f.name], capture_output=True, text=True)
os.unlink(f.name)
if r.returncode: fallos.append("sintaxis JS: " + r.stderr[:300])
print(f"{len(claves)} claves x {len(IDIOMAS)} idiomas; {len(fallos)} fallos")
for x in fallos: print(" -", x)
sys.exit(1 if fallos else 0)
