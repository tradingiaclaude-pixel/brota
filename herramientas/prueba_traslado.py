#!/usr/bin/env python3
"""Traslado de datos de un Brota a otro (Windows -> Linux), siempre con datos inventados.

  python herramientas/prueba_traslado.py crear <carpeta>              en el equipo de origen: llena una carpeta de datos
  python herramientas/prueba_traslado.py comprobar <carpeta> <Brota>  en el de destino: la copia en ~/.local/share/Brota
                                                                      (en una carpeta temporal) y comprueba que está todo
"""
import base64, http.cookiejar, json, os, shutil, signal, subprocess, sys, tempfile, time, urllib.request

PUERTO = 8094
URL = f"http://127.0.0.1:{PUERTO}"
RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GUSTOS = {
    "subs": [{"id": "UC" + "a" * 22, "name": "Huerto inventado"}, {"id": "UC" + "b" * 22, "name": "Canal Ñandú 🌱"}],
    "history": [{"id": "abcdefghijk", "title": "Cómo podar un limonero", "channel": "Huerto inventado", "t": 1700000000000}],
    "lists": [{"id": "l1", "name": "Para el domingo", "videos": [{"id": "abcdefghijk", "title": "Cómo podar un limonero"}]}],
    "temas": [{"id": "t1", "nombre": "Jardinería"}],
    "liked": [{"id": "abcdefghijk", "title": "Cómo podar un limonero"}],
    "later": [{"id": "lmnopqrstuv", "title": "Riego por goteo"}],
    "interests": "huerto, pan casero",
}


class Persona:
    def __init__(self):
        self.o = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))

    def pide(self, ruta, datos=None):
        cuerpo = None if datos is None else json.dumps(datos).encode()
        try:
            r = self.o.open(urllib.request.Request(URL + ruta, cuerpo, {"Content-Type": "application/json"}), timeout=20)
        except urllib.error.HTTPError as e:
            sys.exit(f"{ruta}: {e.code} {e.read().decode(errors='replace')[:300]}")
        with r:
            return json.load(r)


def arrancar(orden, env):
    p = subprocess.Popen(orden, env=env, start_new_session=True)
    for _ in range(120):
        try:
            Persona().pide("/api/config")
            return p
        except OSError:
            time.sleep(0.5)
    parar(p)
    sys.exit("Brota no ha arrancado")


def parar(p):
    """Solo lo que ha abierto esta prueba."""
    if os.name == "nt":
        p.terminate()
    else:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    p.wait(20)


def crear(carpeta):
    os.makedirs(carpeta, exist_ok=True)
    if os.listdir(carpeta):
        sys.exit("La carpeta tiene que estar vacía")
    env = {**os.environ, "BROTA_HOME": os.path.abspath(carpeta), "BROTA_PORT": str(PUERTO)}
    p = arrancar([sys.executable, os.path.join(RAIZ, "server.py"), str(PUERTO)], env)
    try:
        ana, beto = Persona(), Persona()
        yo = ana.pide("/api/perfil", {"name": "Ana de Prueba"})["me"]["sub"]
        otro = beto.pide("/api/perfil", {"name": "Beto de Prueba"})["me"]["sub"]
        ana.pide("/api/perfil", {"clave": {"id": "00000000000000a1", "x": "A" * 43, "y": "B" * 43}})
        ana.pide("/api/canalb", {"crear": {"name": "El canal de Ana", "desc": "inventado", "publico": False}})
        cifrado = {"v": 1, "d": "00000000000000a1", "iv": "A" * 16, "ct": base64.b64encode(b"texto inventado").decode(), "k": {"00000000000000a1": "A" * 80}}
        charla = ana.pide("/api/chat", {"to": otro, "e": cifrado})["c"]
        ana.pide("/api/state", {**ana.pide("/api/state"), **GUSTOS})
        estado = ana.pide("/api/state")
        for k in GUSTOS:
            assert estado.get(k), f"no se ha guardado «{k}»"
        esperado = {"yo": yo, "charla": charla, "estado": {k: estado[k] for k in GUSTOS}}
    finally:
        parar(p)
    with open(os.path.join(carpeta, "..", "esperado.json"), "w", encoding="utf-8") as f:
        json.dump(esperado, f, ensure_ascii=False)
    print("Datos inventados en", carpeta)


def comprobar(carpeta, programa):
    with open(os.path.join(carpeta, "..", "esperado.json"), encoding="utf-8") as f:
        esperado = json.load(f)
    tmp = tempfile.mkdtemp(prefix="brota-traslado-")
    # los mismos pasos que hará una persona: la carpeta entera menos «ventana» (es del navegador de Windows) y el registro
    shutil.copytree(carpeta, os.path.join(tmp, "Brota"), ignore=shutil.ignore_patterns("ventana", "brota.log"))
    env = {k: v for k, v in os.environ.items() if k not in ("BROTA_HOME", "DISPLAY", "WAYLAND_DISPLAY")}
    env.update(HOME=tmp, XDG_DATA_HOME=tmp, BROTA_PORT=str(PUERTO), BROWSER="true")
    p = arrancar([os.path.abspath(programa)], env)
    fallos = []

    def mira(que, bien):
        print(("bien " if bien else "MAL  ") + que)
        if not bien:
            fallos.append(que)

    try:
        nuevo = Persona()  # un navegador sin cookie, como el de Linux
        estado = nuevo.pide("/api/state")
        for k, v in esperado["estado"].items():
            mira(f"gustos: {k}", estado.get(k) == v)
        aviso = nuevo.pide("/api/perfil", {"name": "ana de prueba"})
        mira("con el mismo nombre pregunta antes, sin entrar", aviso == {"existe": True} and nuevo.pide("/api/config")["me"] is None)
        yo = nuevo.pide("/api/perfil", {"name": "ana de prueba", "mio": True})["me"]
        mira("el mismo nombre recupera el perfil", yo["sub"] == esperado["yo"])
        mira("la clave pública del dispositivo sigue", "00000000000000a1" in yo.get("claves", {}))
        mira("la conversación sigue", any(c["c"] == esperado["charla"] for c in nuevo.pide("/api/chat")))
        mira("el mensaje cifrado sigue", any(m.get("e") for m in nuevo.pide("/api/chat?c=" + esperado["charla"])["msgs"]))
        mira("tu canal de Brota sigue", any(c.get("name") == "El canal de Ana" for c in nuevo.pide("/api/canalb")))
    finally:
        parar(p)
        shutil.rmtree(tmp, ignore_errors=True)
    sys.exit(f"Fallan {len(fallos)}" if fallos else 0)


if __name__ == "__main__":
    if sys.argv[1:2] == ["crear"] and len(sys.argv) == 3:
        crear(sys.argv[2])
    elif sys.argv[1:2] == ["comprobar"] and len(sys.argv) == 4:
        comprobar(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
