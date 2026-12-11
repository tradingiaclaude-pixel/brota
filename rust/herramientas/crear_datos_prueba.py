"""Crea una carpeta de datos SINTETICA (nada de nadie) como la guardaria server.py (json.dump, ensure_ascii=False).
Uso: python crear_datos_prueba.py <carpeta>"""
import hashlib, json, os, sys

dest = sys.argv[1]
def jsave(name, data):
    p = os.path.join(dest, name)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False)

SUB = "usuario-de-prueba-1"
jsave("datos.json", {"history": [{"id": "dQw4w9WgXcQ", "title": "Canción de prueba ñandú 日本語 😀", "channel": "Canal ü", "t": 1765400000000}], "liked": [], "interests": "música \"con comillas\" y \\ barra", "rev": 7, "knobs": {"a": 0.5, "b": 1.0, "c": -2, "d": 1e-07, "e": 12345678901234567890}, "claude": True, "extra_desconocido": {"z": [1, 2, {"y": None}], "a": True}})
jsave("config.json", {"google_client_id": "x.apps.googleusercontent.com", "admins": ["a@b.c"], "ytdlp_ok": False})
jsave("clave.json", {"k": "0123456789abcdef" * 4})
jsave("usuarios.json", {SUB: {"sub": SUB, "nombre": "Ana Peña", "t": 1765000000, "correo": "ana@example.com"}})
jsave("sesiones.json", {hashlib.sha256(b"token").hexdigest(): SUB})
jsave("espera.json", [])
jsave("chat.json", {"1": {"id": 1, "msgs": [{"de": SUB, "x": "hola \u0001 \u001f \u007f tab\t nueva\nlínea", "t": 1765400000}]}})
jsave("comunidades.json", {"c1": {"admins": [SUB], "nombre": "Comunidad ✓"}})
jsave("muro.json", {"posts": []})
jsave("canales_brota.json", {})
jsave("canales/UCabcdefghijklmnopqrstuv.json", {"nombre": "Canal", "videos": [{"id": "x" * 11}] * 3})
jsave("usuarios/" + hashlib.sha256(SUB.encode()).hexdigest()[:20] + ".json", {"history": [], "rev": 3, "subs": [{"id": "UC" + "a" * 22, "name": "Ñ"}]})
print("datos de prueba en", dest)
