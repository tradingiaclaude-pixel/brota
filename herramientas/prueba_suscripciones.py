"""Dos fallos de «Suscripciones» (23/12/2026), con datos y puerto de usar y tirar. Uso: python -X utf8 herramientas/prueba_suscripciones.py
1) La ventana se quedaba sin servidor si el Brota anterior tardaba más de 10 s en soltar el puerto.
2) Una suscripción sin id dejaba un canal «?» y el aviso de carga para siempre."""
import json, os, socket, subprocess, sys, tempfile, time, urllib.request

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# la ventana de verdad se cambia por una de mentira, que se «cierra» cuando aparece un archivo dejando una búsqueda a medias
VENTANA = """
import os, sys, time, types
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, sys.argv[1])
def start(**k):
    while not os.path.exists(sys.argv[2]):
        time.sleep(.1)
    ThreadPoolExecutor(1).submit(time.sleep, 60)
sys.modules["webview"] = types.SimpleNamespace(settings={}, create_window=lambda *a, **k: None, start=start)
import app
app.abrir()
"""


def puerto_libre():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def pedir(port, ruta, datos=None):
    req = urllib.request.Request(f"http://127.0.0.1:{port}{ruta}", json.dumps(datos).encode() if datos is not None else None,
                                 {"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=2) as r:
        return json.load(r)


def esperar(port, segundos):
    fin = time.time() + segundos
    while time.time() < fin:
        try:
            return pedir(port, "/api/state")
        except OSError:
            time.sleep(.2)
    return None


def entorno(home, port):
    return {**os.environ, "BROTA_HOME": home, "BROTA_PORT": str(port), "PYTHONUTF8": "1"}


def prueba_puerto(tmp):
    port, cerrar = puerto_libre(), os.path.join(tmp, "cerrar")
    otro = socket.socket()  # el Brota anterior, que aún tiene el puerto
    otro.bind(("127.0.0.1", port))
    otro.listen()
    p = subprocess.Popen([sys.executable, "-c", VENTANA, RAIZ, cerrar], env=entorno(os.path.join(tmp, "uno"), port))
    try:
        time.sleep(13)
        otro.close()
        assert esperar(port, 8) is not None, "el puerto quedó libre y la ventana se ha quedado sin servidor"
        open(cerrar, "w").close()
        try:
            p.wait(10)
        except subprocess.TimeoutExpired:
            raise AssertionError("ventana cerrada y el programa sigue vivo, ocupando el puerto") from None
    finally:
        otro.close()
        p.kill()
        p.wait()


def prueba_canal_fantasma(tmp):
    home, port = os.path.join(tmp, "dos"), puerto_libre()
    os.makedirs(home)
    buenos = [{"id": "UC" + "a" * 22, "name": "Uno", "avatar": "https://yt3.ggpht.com/a"}, {"id": "@dos", "name": "Dos"}]
    estado = {"subs": [buenos[0], {"id": None, "name": None}, "suelto", {"name": "sin id"}, {"id": ""}, buenos[1]],
              "liked": [{"id": "abcdefghijk", "title": "t"}], "interests": "pan", "claude": False, "rev": 3, "otraClave": {"x": 1}}
    with open(os.path.join(home, "datos.json"), "w", encoding="utf-8") as f:
        json.dump(estado, f)
    p = subprocess.Popen([sys.executable, os.path.join(RAIZ, "server.py"), str(port)], env=entorno(home, port), stdout=subprocess.DEVNULL)
    try:
        leido = esperar(port, 15)
        assert leido["subs"] == buenos, f"al leer: {leido['subs']}"
        assert all(leido[k] == estado[k] for k in estado if k != "subs"), "la limpieza ha cambiado otra cosa"
        assert pedir(port, "/api/state", {**leido, "subs": estado["subs"]})["ok"]
        with open(os.path.join(home, "datos.json"), encoding="utf-8") as f:
            disco = json.load(f)
        assert disco["subs"] == buenos, f"al guardar: {disco['subs']}"
        assert all(disco[k] == estado[k] for k in ("liked", "interests", "otraClave"))
    finally:
        p.kill()
        p.wait()


if __name__ == "__main__":
    fallos = 0
    for prueba in (prueba_puerto, prueba_canal_fantasma):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            try:
                prueba(tmp)
                print("BIEN", prueba.__name__)
            except AssertionError as e:
                fallos += 1
                print("FALLO", prueba.__name__, e)
    sys.exit(1 if fallos else 0)
