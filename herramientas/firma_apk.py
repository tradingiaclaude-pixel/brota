"""Imprime el SHA-256 (hex, sin dos puntos, en minúsculas) del certificado con el que está firmado un APK.
Lo usa la compilación para comprobar que el APK lleva la clave fija. Uso: python firma_apk.py Brota.apk"""
import hashlib, struct, sys


def certificado_sha256(ruta):
    d = open(ruta, "rb").read()
    eocd = d.rfind(b"PK\x05\x06")
    if eocd < 0:
        raise ValueError("no es un APK")
    cd = struct.unpack_from("<I", d, eocd + 16)[0]
    if d[cd - 16:cd] != b"APK Sig Block 42":
        raise ValueError("el APK no tiene bloque de firma v2/v3")
    tam = struct.unpack_from("<Q", d, cd - 24)[0]
    pos, fin = cd - tam - 8 + 8, cd - 24
    while pos < fin:
        n = struct.unpack_from("<Q", d, pos)[0]
        ident = struct.unpack_from("<I", d, pos + 8)[0]
        if ident in (0x7109871A, 0xF05368C0):  # firma v2 y v3
            p = pos + 12
            _firmantes, p = struct.unpack_from("<I", d, p)[0], p + 4
            _firmante, p = struct.unpack_from("<I", d, p)[0], p + 4
            _datos, p = struct.unpack_from("<I", d, p)[0], p + 4
            digests, p = struct.unpack_from("<I", d, p)[0], p + 4
            p += digests
            _certs, p = struct.unpack_from("<I", d, p)[0], p + 4
            cert, p = struct.unpack_from("<I", d, p)[0], p + 4
            return hashlib.sha256(d[p:p + cert]).hexdigest()
        pos += 8 + n
    raise ValueError("sin firma v2/v3")


if __name__ == "__main__":
    print(certificado_sha256(sys.argv[1]))
