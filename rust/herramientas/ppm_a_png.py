"""Convierte capturas .ppm (P6) a .png sin librerias externas. Uso: python ppm_a_png.py <carpeta>"""
import sys, glob, zlib, struct, os

def png(ancho, alto, rgb):
    def trozo(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    filas = b"".join(b"\x00" + rgb[y * ancho * 3:(y + 1) * ancho * 3] for y in range(alto))
    return (b"\x89PNG\r\n\x1a\n" + trozo(b"IHDR", struct.pack(">IIBBBBB", ancho, alto, 8, 2, 0, 0, 0))
            + trozo(b"IDAT", zlib.compress(filas, 9)) + trozo(b"IEND", b""))

for f in sorted(glob.glob(os.path.join(sys.argv[1], "*.ppm"))):
    d = open(f, "rb").read()
    partes = d.split(b"\n", 3)
    ancho, alto = map(int, partes[1].split())
    open(f[:-4] + ".png", "wb").write(png(ancho, alto, partes[3]))
    os.remove(f)
    print("ok", f[:-4] + ".png", ancho, alto)
