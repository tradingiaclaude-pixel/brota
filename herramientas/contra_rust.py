"""Pasa las pruebas de siempre (herramientas/prueba_*.py) contra el servidor de Rust, sin cambiarles una línea.

Antes, en rust/:  cargo build -p nucleo --bin brota-servidor --example servidor_pruebas
Uso:              python herramientas/contra_rust.py [carpeta de los programas]   (de fábrica, rust/target/debug)

Cada prueba cree que abre server.py. Aquí `make_server` abre un programa de Rust en su lugar, con la misma carpeta temporal:
`brota-servidor` si la prueba solo habla por HTTP, o `servidor_pruebas` si además finge algo (Google, YouTube). Ese es el
mismo servidor, pero pregunta a este programa lo que preguntaría a internet, y aquí contesta lo que la prueba haya fingido.
"""
import atexit, importlib.util, json, os, runpy, socket, subprocess, sys, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

AQUI = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.dirname(AQUI)
# Las demás cambian funciones de Python por dentro: su equivalente está en rust/nucleo/src y rust/nucleo/tests.
SOLO_HTTP = ["prueba_perfil.py", "prueba_comunidades_canales.py"]
CON_FINGIDOS = ["prueba_cuentas.py", "prueba_conservar_claves.py", "prueba_copias.py", "prueba_temas.py", "prueba_importar_subs.py"]
LINUX = {"prueba_copias.py"}  # finge un archivo ocupado y un disco lleno con permisos y límites de Linux


class Puente:
    """Entre una prueba que ha importado `server` y el programa de Rust."""
    def __init__(self, server, programa):
        self.s, self.programa, self.hijo, self.antes = server, programa, None, {}
        self.fabrica = {"guest": server.Handler.guest, "fsync": os.fsync, "channel": server.channel}
        puente = self

        class Contesta(BaseHTTPRequestHandler):
            def do_POST(self):
                p = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                cuerpo = json.dumps(puente.internet(**p)).encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(cuerpo)))
                self.end_headers()
                self.wfile.write(cuerpo)

            def log_message(self, *a):
                pass
        self.ctl = ThreadingHTTPServer(("127.0.0.1", 0), Contesta)
        threading.Thread(target=self.ctl.serve_forever, daemon=True).start()
        abrir = urllib.request.OpenerDirector.open

        def open_(op, *a, **k):  # antes de cada petición, Rust se entera de lo que la prueba acaba de fingir
            self.sincroniza()
            try:
                return abrir(op, *a, **k)
            finally:
                if self.cambia("ocupado", False):  # la prueba va a leer el archivo: vuelve a estar libre
                    os.chmod(os.path.join(self.s.HOME, "datos.json"), 0o644)
        urllib.request.OpenerDirector.open = open_

    def internet(self, que, x):
        """Lo que contestaría internet: {"ok": texto} o {"codigo": n} (0 = sin conexión)."""
        if que == "google":
            try:
                u = self.s.google_user(x)
            except ValueError:
                return {"codigo": 400}
            return {"ok": json.dumps({**u, "aud": self.s.cfg().get("google_client_id"), "iss": "accounts.google.com", "email_verified": "true", "exp": str(int(time.time()) + 600)})}
        if que == "ytdlp":
            if self.s.channel is self.fabrica["channel"]:
                return {"ok": ""}
            d = self.s.channel("", "videos", 30)
            return {"ok": json.dumps({"channel": d["name"], "entries": d["videos"]}) if d["name"] else ""}
        if self.s.channel is not self.fabrica["channel"]:
            return {"codigo": 404 if self.s.canal_no_existe("") else 0}
        try:
            return {"ok": self.s.urlopen(urllib.request.Request(x), timeout=10).read().decode("utf-8", "replace")}
        except OSError:
            return {"codigo": 0}

    def cambia(self, que, valor):
        antes, self.antes[que] = self.antes.get(que, False), valor
        return antes != valor

    def sincroniza(self):
        if not self.hijo:
            return
        invitado = self.s.Handler.guest is not self.fabrica["guest"]
        if self.cambia("invitado", invitado):
            self.s.jsave("config.json", {**self.s.cfg(), "web": invitado})
        if self.cambia("canal", self.s.canal_no_existe if self.s.channel is not self.fabrica["channel"] else False):
            self.hijo.kill()  # los dos servidores recuerdan un rato que un canal no existe: se empieza sin ese recuerdo
            self.hijo.wait()
            self.abre()
        datos = os.path.join(self.s.HOME, "datos.json")
        if self.cambia("ocupado", "open" in vars(self.s)):
            os.chmod(datos, 0 if self.antes["ocupado"] else 0o644)
        if self.cambia("lleno", os.fsync is not self.fabrica["fsync"]):
            import resource
            libre = resource.RLIM_INFINITY
            resource.prlimit(self.hijo.pid, resource.RLIMIT_FSIZE, (1 if self.antes["lleno"] else libre, libre))

    def make_server(self, puerto):
        if not puerto:
            with socket.socket() as s:
                s.bind(("127.0.0.1", 0))
                puerto = s.getsockname()[1]
        self.server_address = ("127.0.0.1", puerto)
        atexit.register(lambda: self.hijo.kill())
        return self.abre()

    def abre(self):
        entorno = {**os.environ, "BROTA_HOME": self.s.HOME, "BROTA_PRUEBAS": str(self.ctl.server_address[1])}
        # restore_signals: escribir de más da un error, como el disco lleno, en vez de cerrar el programa
        self.hijo = subprocess.Popen([self.programa, str(self.server_address[1])], env=entorno, stdout=subprocess.DEVNULL, restore_signals=False)
        for _ in range(200):
            try:
                with socket.create_connection(self.server_address, 5):
                    return self
            except OSError:
                time.sleep(0.05)
        sys.exit("el servidor de Rust no arranca")

    def serve_forever(self):
        self.hijo.wait()

    def shutdown(self):
        self.hijo.kill()

    server_close = shutdown


def una(nombre, programa):
    sys.path.insert(0, RAIZ)

    class Importa:  # en cuanto la prueba importe server, cambia quién sirve
        @staticmethod
        def find_spec(mod, ruta=None, destino=None):
            if mod != "server":
                return None
            sys.meta_path.remove(Importa)
            spec = importlib.util.find_spec("server")
            ejecutar = spec.loader.exec_module

            def con_rust(m):
                ejecutar(m)
                m.make_server = Puente(m, programa).make_server
            spec.loader.exec_module = con_rust
            return spec
    sys.meta_path.insert(0, Importa)
    sys.argv = [nombre]
    runpy.run_path(os.path.join(AQUI, nombre), run_name="__main__")


def main():
    programas = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(RAIZ, "rust", "target", "debug"))
    ext = ".exe" if os.name == "nt" else ""
    bien = mal = 0
    for nombre in SOLO_HTTP + CON_FINGIDOS:
        if nombre in LINUX and not sys.platform.startswith("linux"):
            print("SALTADA " + nombre + " (solo en Linux)")
            continue
        programa = os.path.join(programas, "brota-servidor" if nombre in SOLO_HTTP else os.path.join("examples", "servidor_pruebas")) + ext
        r = subprocess.run([sys.executable, "-X", "utf8", os.path.abspath(__file__), "--una", nombre, programa], capture_output=True, encoding="utf-8", errors="replace")
        falla = r.returncode != 0 or "MAL " in r.stdout  # alguna prueba vieja no sale con error
        bien, mal = bien + (not falla), mal + falla
        print(("MAL  " if falla else "BIEN ") + nombre)
        if falla:
            print("\n".join([l for l in r.stdout.splitlines() if l.startswith("MAL ")][:20]) + "\n" + r.stderr[-2500:])
    print(f"{bien} bien, {mal} mal")
    return 1 if mal else 0


if __name__ == "__main__":
    if sys.argv[1:2] == ["--una"]:
        una(sys.argv[2], sys.argv[3])
    else:
        sys.exit(main())
