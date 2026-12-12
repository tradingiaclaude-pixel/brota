"""Recorta Noto Sans SC (licencia OFL) para que Brota pinte chino (simplificado y tradicional) y japones sin cuadraditos.
Se conservan: ASCII, latin con acentos, signos, kana, y los ideogramas de los juegos de caracteres de uso comun
(GB2312 = chino simplificado, Big5 de uso comun = tradicional, JIS X 0208 niveles 1 y 2 = japones) mas todo lo que
aparece en los .ftl. Sin hinting ni funciones de maquetacion (no hacen falta en pantalla pequena y pesan).
Uso: python recortar-fuente.py <fuente-variable.ttf> <salida.ttf> [<carpeta-con-ftl>]
Se ejecuta en GitHub Actions (.github/workflows/fuente-cjk.yml); el resultado se guarda en rust/brota/fuentes/."""
import sys, glob, os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset

entrada, salida = sys.argv[1], sys.argv[2]
ftl = sys.argv[3] if len(sys.argv) > 3 else None

chars = set()
for a, b in [(0x20, 0x7E), (0xA0, 0x17F), (0x2000, 0x206F), (0x2190, 0x21FF), (0x25A0, 0x25FF), (0x2700, 0x27BF),
             (0x3000, 0x30FF), (0x31F0, 0x31FF), (0xFF00, 0xFFEF)]:
    chars.update(chr(c) for c in range(a, b + 1))

def decodificar(codec, filas, cols):
    out = set()
    for hi in filas:
        for lo in cols:
            try:
                out.add(bytes([hi, lo]).decode(codec))
            except UnicodeDecodeError:
                pass
    return out

# GB2312 nivel 1 (B0A1-D7F9, los 3755 mas usados), Big5 de uso comun (A440-C67E, 5401) y JIS X 0208 nivel 1 (889F-9872, 2965)
chars |= decodificar("gb2312", range(0xB0, 0xD8), range(0xA1, 0xFF))
chars |= decodificar("big5", range(0xA4, 0xC6), list(range(0x40, 0x7F)) + list(range(0xA1, 0xFF)))
chars |= decodificar("big5", [0xC6], range(0x40, 0x7F))
chars |= decodificar("shift_jis", range(0x88, 0x99), list(range(0x40, 0x7F)) + list(range(0x80, 0xFD)))
if ftl:
    for f in glob.glob(os.path.join(ftl, "*.ftl")):
        chars.update(open(f, encoding="utf-8").read())
chars = {c for c in chars if c.isprintable()}

f = TTFont(entrada)
if "fvar" in f:
    f = instancer.instantiateVariableFont(f, {"wght": 400})  # un solo peso: el normal
op = subset.Options()
op.layout_features = []
op.hinting = False
op.glyph_names = False
op.notdef_outline = True
op.name_IDs = ["*"]
op.drop_tables += ["DSIG", "GDEF", "GPOS", "GSUB", "STAT", "meta"]
s = subset.Subsetter(op)
s.populate(text="".join(sorted(chars)))
s.subset(f)
# el instancer deja el nombre de la instancia por defecto («Thin»): se pone el normal, para que se llame «Noto Sans SC»
nombres = f["name"]
for n in list(nombres.names):
    if n.nameID in (16, 17, 25):
        nombres.removeNames(nameID=n.nameID)
for nid, texto in {1: "Noto Sans SC", 2: "Regular", 3: "NotoSansSC-Regular-recortada", 4: "Noto Sans SC", 6: "NotoSansSC-Regular"}.items():
    nombres.setName(texto, nid, 3, 1, 0x409)
    nombres.setName(texto, nid, 1, 0, 0)
f["OS/2"].usWeightClass = 400
f.save(salida)
print(f"caracteres pedidos: {len(chars)}; glifos: {len(f.getGlyphOrder())}; bytes: {os.path.getsize(salida)}")
print("familia:", f["name"].getDebugName(1), "| estilo:", f["name"].getDebugName(2))
