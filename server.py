"""Brota (antes Open YouTube): servidor local. Saca todo de YouTube con yt-dlp (sin clave de API ni anuncios) y sirve index.html."""
import base64, csv, gzip, hashlib, hmac, io, ipaddress, json, os, re, secrets, shutil, socket, subprocess, sys, tempfile, threading, time, zipfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from urllib.parse import urlparse, parse_qs, quote
from urllib.error import HTTPError
from urllib.request import HTTPRedirectHandler, Request, build_opener, urlopen
from xml.etree import ElementTree

if os.name == "nt":
    import msvcrt
else:
    import fcntl

PORT = int(os.environ.get("BROTA_PORT") or 8090)  # BROTA_PORT: para probar un Brota.exe nuevo sin tocar el instalado
YTDLP = shutil.which("yt-dlp") or os.path.expanduser("~/.local/bin/yt-dlp" + (".exe" if os.name == "nt" else ""))
FROZEN = getattr(sys, "frozen", False)
if FROZEN and sys.platform.startswith("linux"):
    # El programa de Linux lleva sus propias bibliotecas y PyInstaller las pone delante en LD_LIBRARY_PATH. Lo que Brota abre
    # (el navegador, ffmpeg, xdg-open, el instalador) tiene que usar las del sistema. Y si Brota se vuelve a abrir a sí mismo
    # al actualizarse, la copia nueva saca sus archivos de nuevo, no reutiliza los de la vieja.
    if "LD_LIBRARY_PATH_ORIG" in os.environ:
        os.environ["LD_LIBRARY_PATH"] = os.environ.pop("LD_LIBRARY_PATH_ORIG")
    else:
        os.environ.pop("LD_LIBRARY_PATH", None)
    os.environ["PYINSTALLER_RESET_ENVIRONMENT"] = "1"
BASE = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))  # index.html e iconos (dentro del .exe)
def carpeta_datos():  # donde viven tus datos en cada sistema
    if os.name == "nt":
        return os.path.join(os.environ.get("APPDATA", os.path.expanduser("~")), "Brota")
    if sys.platform == "darwin":
        return os.path.expanduser("~/Library/Application Support/Brota")
    return os.path.join(os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share"), "Brota")


HOME = os.environ.get("BROTA_HOME") or (carpeta_datos() if FROZEN else os.path.dirname(os.path.abspath(__file__)))  # datos del usuario (en desarrollo, junto al código; en Android, la carpeta privada de la app)
os.makedirs(HOME, exist_ok=True)
LOG = os.path.join(HOME, "brota.log")
_LOG_CANDADO, _LOG_ULTIMO = threading.Lock(), {}
# Rutas de cualquier disco o carpeta. Entre comillas se quita lo entrecomillado; sin comillas no se sabe dónde acaba
# (puede llevar espacios), así que se quita hasta el final del mensaje.
_RUTA = r"(?:(?<![A-Za-z])[A-Za-z]:[\\/]|(?<![\]~\\\w])\\\\|(?<![\w\]~./\\])/(?=[^/\s]))"
_RUTAS = re.compile(r"""(['"])(?:(?!\1).)*?""" + _RUTA + r"""(?:(?!\1).)*\1|""" + _RUTA + r".*", re.S)
def sin_rutas(msg):
    msg = re.sub(r"https?://\S+|\S+@\S+", "[…]", msg)
    for ruta, nombre in ((HOME, "[datos]"), (os.path.expanduser("~"), "~")):
        for forma in (ruta.replace("\\", "\\\\"), ruta):  # los errores de archivo traen las barras dobles
            msg = msg.replace(forma, nombre)
    return _RUTAS.sub("[ruta]", msg)
class ClienteSeFue(ConnectionError):
    """El navegador cerró la conexión mientras se le contestaba (al cambiar de página): no es un fallo de Brota."""
class Salida:
    """Lo que se escribe al navegador: un corte aquí es ClienteSeFue; el mismo corte en otra parte (YouTube, disco) sigue siendo un fallo."""
    def __init__(self, w):
        self.w = w
    def write(self, b):
        try:
            return self.w.write(b)
        except ConnectionError as e:
            raise ClienteSeFue(*e.args) from e
    def __getattr__(self, nombre):
        return getattr(self.w, nombre)
T0 = time.time()


def _apuntar(linea):  # con _LOG_CANDADO cogido: rota al pasar de 200 KB y añade una línea
    if os.path.isfile(LOG) and os.path.getsize(LOG) > 200_000:
        os.replace(LOG, LOG + ".1")
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(time.strftime("%Y-%m-%d %H:%M:%S") + " " + linea + "\n")


def fase(nombre, desde=None, ms=None, nota=""):
    """Cuánto tarda cada paso hasta que se ve un vídeo (servidor_listo, ventana_lista, datos_video, primer_byte, reproduccion).
    Solo el nombre del paso y los milisegundos: nunca títulos, direcciones ni identificadores."""
    try:
        with _LOG_CANDADO:
            _apuntar(f"fase {nombre}: {int(ms if ms is not None else (time.time() - (desde or T0)) * 1000)} ms{nota}")
    except Exception:
        pass  # el registro nunca debe dar un fallo propio


def registrar(donde):
    """Apunta en brota.log (en tu carpeta de datos, nunca sale de tu equipo) el fallo que se está tratando en un `except`.
    Solo el tipo de error y un mensaje corto, sin direcciones web, correos ni rutas de tu equipo. Un mismo fallo se apunta una vez por minuto
    y el archivo se rota al pasar de 200 KB (se guarda uno anterior): nunca crece sin límite ni estropea lo que se estaba haciendo."""
    try:
        e = sys.exc_info()[1]
        if e is None or isinstance(e, ClienteSeFue):
            return
        msg = " ".join(sin_rutas(str(e)).split())[:200]
        clave, ahora = (donde, type(e).__name__), time.time()
        with _LOG_CANDADO:
            if ahora - _LOG_ULTIMO.get(clave, 0) < 60:
                return
            _LOG_ULTIMO[clave] = ahora
            _apuntar(f"{donde}: {type(e).__name__}: {msg}")
    except Exception:
        pass  # el registro nunca debe dar un fallo propio
# yt-dlp: Brota.exe ya trae ESTA versión concreta (requirements.txt). Si la que se usa es más vieja, Brota baja justo esta (no «la última») salvo que lo apagues en Ajustes: nunca salta a otra versión sin que cambie Brota y se avise en Ajustes.
# Para subirla: cambiar las dos líneas de abajo, probar y publicar una versión de Brota.
YTDLP_FIJA, EJS_FIJA = "2026.12.12", "0.9.0"
YTDIR = os.path.join(HOME, "ytdlp")
def _ytdlp_apagado(c):
    """Encendido de fábrica (con la versión fija); solo se apaga si la persona lo apagó en Ajustes (o dijo «no» en el interruptor de antes)."""
    return c.get("ytdlp_ok") is False or ("ytdlp_ok" not in c and c.get("ytdlp_auto") is False)
def _ytdlp_bajada():
    try:
        with open(os.path.join(HOME, "config.json"), encoding="utf-8") as f:
            if _ytdlp_apagado(json.load(f)):
                return ""  # lo apagaste en Ajustes: la que trae Brota
    except (OSError, ValueError):
        pass
    try:
        with open(os.path.join(YTDIR, "actual.txt"), encoding="utf-8") as f:
            v = f.read().strip()
    except OSError:
        return ""
    return os.path.join(YTDIR, v) if v == YTDLP_FIJA and os.path.isdir(os.path.join(YTDIR, v)) else ""  # solo la versión fijada; una bajada de otra época se ignora
YT_EXTRA = _ytdlp_bajada()
if YT_EXTRA:
    import importlib.machinery
    class _YtdlpBajada(importlib.machinery.PathFinder):  # dentro de Brota.exe, PyInstaller encontraría antes la que va dentro: yt-dlp se busca primero aquí
        @classmethod
        def find_spec(cls, name, path=None, target=None):
            return super().find_spec(name, path or [YT_EXTRA], target) if name.split(".")[0] in ("yt_dlp", "yt_dlp_ejs") else None
    sys.meta_path.insert(0, _YtdlpBajada)
try:
    import yt_dlp
except Exception:
    registrar("importar yt-dlp")
    yt_dlp = None
    if YT_EXTRA:  # la bajada no arranca: vuelve la que trae Brota
        sys.meta_path.remove(_YtdlpBajada); YT_EXTRA = ""
        for k in [k for k in sys.modules if k.startswith("yt_dlp")]:
            del sys.modules[k]
        try:
            import yt_dlp
        except Exception:
            registrar("importar yt-dlp (bajada)")
            pass
CACHE = {}  # ponytail: caché en memoria de 10 min, sin límite de tamaño; basta para uso personal
HD_LOCKS = {}  # un candado por (vídeo, calidad) para la extracción en alta calidad
DATA = os.path.join(HOME, "datos.json")
# Solo el programa instalado, sin BROTA_HOME, toca archivos del usuario fuera de HOME. En desarrollo y en pruebas todo queda dentro de HOME.
REAL = FROZEN and not os.environ.get("BROTA_HOME")
VIEJO = os.path.expanduser("~/Documents/Brota/datos.json")
if REAL and not os.path.exists(DATA) and os.path.exists(VIEJO):
    shutil.copyfile(VIEJO, DATA)  # la primera vez, el programa instalado se lleva tus datos de la versión de desarrollo
# Nota que Claude lee en cualquier sesión (vault «Nexo - Memoria»)
NOTA = os.path.join(os.path.expanduser("~/Documents/Nexo - Memoria/01 Notas") if REAL else os.path.join(HOME, "nota"), "Brota - lo que veo y me gusta.md")
EMPTY = {"history": [], "liked": [], "blocked": [], "interests": "", "subs": [], "later": [], "hidden": [], "skips": [], "knobs": {}, "wb": {}, "insights": {}, "lists": [], "shown": [], "genes": {}, "rev": 0, "claude": False, "reglas": [], "prueba": None, "cursos": {}, "fed": [], "temas": [], "canalTema": {}, "temasIgnorados": []}
VID = re.compile(r"^[\w-]{11}$")
CHAN = re.compile(r"^(UC[\w-]{22}|@[\w.\-]{1,100})$")
ID_CANAL = re.compile(r"^UC[\w-]{22}$")  # el id de un canal de YouTube, tal como sale en el subscriptions.csv de Google Takeout
SUBS_MAX, CSV_MAX_BYTES, CSV_MAX_FILAS = 3000, 2 << 20, 5000  # Brota guarda hasta 3.000 canales; el archivo, 2 MB y 5.000 filas como mucho
MSG_CSV_NO = "Este archivo no es el subscriptions.csv de Google Takeout. Pruébalo otra vez."
MSG_CSV_GRANDE = "Este archivo es demasiado grande. El máximo es 2 MB o 5.000 canales."


class Candado:
    """Un solo escritor de los datos a la vez, entre hilos y entre programas: con Brota cerrada, cada «brota mcp» y cada orden
    levantan su propio servidor sobre los mismos archivos. El candado del sistema (datos.lock) se suelta solo si el programa muere."""

    def __init__(self):
        self.hilos, self.veces, self.fd = threading.RLock(), 0, None

    def acquire(self, timeout=20):
        fin = time.monotonic() + timeout
        if not self.hilos.acquire(timeout=timeout):
            return False
        if not self.veces:
            fd = None
            try:
                os.makedirs(HOME, exist_ok=True)
                fd = os.open(os.path.join(HOME, "datos.lock"), os.O_RDWR | os.O_CREAT, 0o600)
                while True:
                    try:
                        if os.name == "nt":
                            msvcrt.locking(fd, msvcrt.LK_NBLCK, 1)
                        else:
                            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                        break
                    except OSError:
                        if time.monotonic() >= fin:
                            os.close(fd)
                            self.hilos.release()
                            return False
                        time.sleep(0.01)
            except BaseException:
                if fd is not None:
                    os.close(fd)
                self.hilos.release()
                raise
            self.fd = fd
        self.veces += 1
        return True

    def release(self):
        self.veces -= 1
        if not self.veces:
            if os.name == "nt":
                msvcrt.locking(self.fd, msvcrt.LK_UNLCK, 1)
            os.close(self.fd)
        self.hilos.release()

    def locked(self):
        return self.veces > 0

    def __enter__(self):
        if not self.acquire():
            raise TimeoutError("Los datos de Brota están ocupados por otro programa.")

    def __exit__(self, *_):
        self.release()


DB_LOCK = Candado()  # ponytail: un candado para todos los archivos JSON; basta mientras sean cientos de usuarios, no miles
MODOS_MAX = 12  # modos del algoritmo por persona
CURSOS_MAX = 1_000_000  # lo aprendido en los canales-curso: unas 10.000 lecciones
VISTO_MAX = 2_000_000  # lo visto en «Suscripciones»: caben SUBS_MAX canales con los 40 vídeos que guarda la página (1,9 MB)
SEEN, TYPING, NUEVOS = {}, {}, {}  # NUEVOS: perfiles creados por IP en la última hora. En memoria: cuándo se vio a cada persona («en línea») y quién escribe en cada conversación
MEDIA = re.compile(r"^[0-9a-f]{24}\.(jpg|png|webp|webm|ogg|m4a|bin)$")  # .bin: foto o nota de voz cifrada de extremo a extremo
B64 = re.compile(r"^[A-Za-z0-9+/]*={0,2}$")
DEV = re.compile(r"^[0-9a-f]{16}$")  # el ID de la clave de un dispositivo
CLAVE_PUB = re.compile(r"^[A-Za-z0-9_-]{43}$")  # una coordenada de una clave pública P-256 (base64url)
MAGIC = {b"\xff\xd8\xff": "jpg", b"\x89PNG": "png", b"RIFF": "webp", b"\x1aE\xdf\xa3": "webm", b"OggS": "ogg"}


def jload(name, default):
    """El archivo, o `default` si no existe. Si existe y no se puede leer, error: dar por vacío lo que no se ha leído haría
    que el guardado siguiente lo borrara. Uno roto deja además una copia aparte (como `Datos::leer` en el núcleo de Rust)."""
    ruta = os.path.join(HOME, name)
    for intento in range(20):
        try:
            with open(ruta, encoding="utf-8") as f:
                return json.load(f)
        except FileNotFoundError:
            return default
        except PermissionError:  # Windows: otro está sustituyendo el archivo justo ahora, u otro programa lo tiene cogido
            if intento == 19:
                raise
            time.sleep(0.05)
        except ValueError:
            copia = f"{ruta}.roto-{time.strftime('%Y-%m-%d')}"
            if not os.path.exists(copia):
                shutil.copyfile(ruta, copia)
            if name == "config.json" or name.startswith("canales/"):  # los ajustes a mano y lo que se puede volver a analizar
                return default
            raise


def jsave(name, data):
    with DB_LOCK:
        _jsave(name, data)


def _jsave(name, data):
    path = os.path.join(HOME, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = f"{path}.{os.getpid()}.tmp"  # cada programa, el suyo
    try:
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False)
            f.flush()
            os.fsync(f.fileno())  # en el disco antes de cambiarlo: si no, un apagón puede dejar el archivo nuevo vacío
        for intento in range(20):  # nunca un archivo a medio escribir; en Windows falla si otro hilo lo está leyendo justo entonces
            try:
                return os.replace(tmp, path)
            except PermissionError:
                if intento == 19:
                    raise
                time.sleep(0.05)
    except BaseException:  # sin sitio en el disco: que el temporal no ocupe el que queda
        try:
            os.remove(tmp)
        except OSError:
            pass
        raise


def salir():
    """Cierra el programa ya. Sin esto, Python espera a las búsquedas y análisis en marcha y, mientras, sigue ocupando el puerto."""
    DB_LOCK.acquire(timeout=10)  # que termine el guardado en curso
    os._exit(0)


def limpiar_subs(subs):
    """Fuera las entradas que no son un canal (sin id): dejaban un «?» y el aviso de «No he podido cargar» para siempre."""
    return [c for c in subs if isinstance(c, dict) and isinstance(c.get("id"), str) and c["id"].strip() not in ("", "null", "undefined")]


def leer_subs_csv(texto):
    """subscriptions.csv de Google Takeout («ID del canal, URL del canal, Título del canal», con la cabecera en español o en inglés).
    Devuelve ([{id, name}] sin repetir, filas que no valen). No llama a nadie: el nombre y la miniatura llegan luego, al abrir el canal."""
    if len(texto.encode("utf-8", "ignore")) > CSV_MAX_BYTES:
        raise ValueError(MSG_CSV_GRANDE)
    filas = [f for f in csv.reader(io.StringIO(texto.lstrip("\ufeff"), newline="")) if any(c.strip() for c in f)]
    if len(filas) > CSV_MAX_FILAS + 1:  # +1: la cabecera
        raise ValueError(MSG_CSV_GRANDE)
    vistos, canales, malas = set(), [], 0
    for i, f in enumerate(filas):
        cid = f[0].strip() if f else ""
        if not ID_CANAL.match(cid):
            malas += i > 0  # la primera fila es la cabecera: no cuenta como mala
            continue
        if cid in vistos:
            continue
        vistos.add(cid)
        nombre = re.sub(r"^'(?=[=+\-@\t\r])", "", f[2] if len(f) > 2 else "")  # el apóstrofo que «Exportar CSV» pone contra las fórmulas
        nombre = re.sub(r"[\x00-\x1f\x7f]", " ", nombre).strip()[:100]
        canales.append({"id": cid, "name": nombre or cid})
    if not canales:
        raise ValueError(MSG_CSV_NO)
    return canales, malas


def unir_subs(actuales, nuevos):
    """Suma los canales nuevos a los que ya tienes (se comparan por id, nunca por nombre) sin pasar de SUBS_MAX."""
    subs = limpiar_subs(actuales)
    ids = {c.get("id") for c in subs}
    importados = ya = fuera = 0
    for c in nuevos:
        if c["id"] in ids:
            ya += 1
        elif len(subs) >= SUBS_MAX:
            fuera += 1
        else:
            subs.append(c); ids.add(c["id"]); importados += 1
    return subs, importados, ya, fuera


STATIC = {"/", "/index.html", "/hoja.png", "/logo.svg", "/manifest.json", "/inter.woff2"}  # lo único que se sirve como archivo: nunca los datos


def limpiar_temas(s):
    """Las claves de temas que vengan en lo guardado, con sus topes; la que no venga o no tenga su forma, ni se toca."""
    out = {}
    if isinstance(s.get("temas"), list):
        out["temas"] = [{"id": t["id"][:40], "nombre": t["nombre"][:60]} for t in s["temas"]
                        if isinstance(t, dict) and isinstance(t.get("id"), str) and t["id"] and isinstance(t.get("nombre"), str) and t["nombre"].strip()][:20]
    if isinstance(s.get("canalTema"), dict):
        out["canalTema"] = dict([(c, {"tema": v["tema"][:40], "manual": v.get("manual") is True}) for c, v in s["canalTema"].items()
                                 if len(c) <= 100 and isinstance(v, dict) and isinstance(v.get("tema"), str)][:SUBS_MAX])
    if isinstance(s.get("temasIgnorados"), list):
        out["temasIgnorados"] = [t[:60] for t in s["temasIgnorados"] if isinstance(t, str)][-200:]
    return out


def limpiar_modos(s):
    """Los modos del algoritmo (diseno/modos-algoritmo.md) que vengan en lo guardado, con sus topes; lo que no venga, ni se toca."""
    num = lambda x, hi: round(min(hi, max(0, float(x))), 3) if isinstance(x, (int, float)) else 0

    def foto(m):
        k = m.get("knobs") if isinstance(m.get("knobs"), dict) else {}
        reglas = m.get("reglas") if isinstance(m.get("reglas"), list) else []
        return {"w": [num(x, 3) for x in m["w"][:8]], "knobs": {"explore": num(k.get("explore", .3), 1), "fresh": num(k.get("fresh", .4), 1)}, "temas": str(m.get("temas", ""))[:300],
                "reglas": [{"src": str(r.get("src", ""))[:120], "t": r["t"] if isinstance(r.get("t"), int) else 0} for r in reglas[:30] if isinstance(r, dict)]}
    vale = lambda m: isinstance(m, dict) and isinstance(m.get("w"), list) and len(m["w"]) >= 8
    texto = lambda x, n: x[:n] if isinstance(x, str) and x else None
    out = {}
    if isinstance(s.get("modos"), list):
        out["modos"] = [{"id": m["id"][:40], "name": m["name"][:40], **foto(m)} for m in s["modos"] if vale(m) and texto(m.get("id"), 40) and texto(m.get("name"), 40)][:MODOS_MAX]
    if "modo" in s:
        out["modo"] = texto(s["modo"], 40)
    if "modoAntes" in s:
        out["modoAntes"] = {**foto(s["modoAntes"]), "modo": texto(s["modoAntes"].get("modo"), 40)} if vale(s["modoAntes"]) else None
    return out


def save_state(name, s):
    """Guarda el estado dentro del candado: rechaza uno más viejo (otra ventana ya guardó después) y deja una copia al día."""
    prev = jload(name, {})
    rev = int(prev.get("rev") or 0) if isinstance(prev, dict) else 0
    if int(s.get("rev") or 0) < rev:
        return None
    s["rev"] = rev + 1
    backup(name)
    jsave(name, s)
    return s["rev"]


def backup(name, keep=7):  # la primera vez que se guarda cada día, una copia de cómo estaba; se quedan las 7 últimas
    src, base = os.path.join(HOME, name), os.path.basename(name)[:-5]
    folder = os.path.join(HOME, "copias")
    dst = os.path.join(folder, f"{base}-{time.strftime('%Y-%m-%d')}.json")
    if not os.path.exists(src) or os.path.exists(dst):
        return
    os.makedirs(folder, exist_ok=True)
    shutil.copyfile(src, dst)
    for dia in dias_copia(name)[keep:]:
        os.remove(ruta_copia(name, dia))


def ruta_copia(name, dia):
    return os.path.join(HOME, "copias", f"{os.path.basename(name)[:-5]}-{dia}.json")


def dias_copia(name):  # de qué días hay copia, el más nuevo primero
    base, folder = os.path.basename(name)[:-5], os.path.join(HOME, "copias")
    hay = [re.fullmatch(re.escape(base) + r"-(\d{4}-\d\d-\d\d)\.json", f) for f in (os.listdir(folder) if os.path.isdir(folder) else [])]
    return sorted((m[1] for m in hay if m), reverse=True)


def leer_copia(name, dia):  # None si no se puede leer o no son tus datos
    try:
        with open(ruta_copia(name, dia), encoding="utf-8") as f:
            d = json.load(f)
        return d if isinstance(d, dict) else None
    except (OSError, ValueError):
        return None


_PAGINA = {}
def pagina_index():
    """(bytes, bytes en gzip, ETag) de index.html; se rehace solo si el archivo cambia."""
    try:
        ruta = os.path.join(BASE, "index.html")
        mt = os.stat(ruta).st_mtime_ns
        if _PAGINA.get("mt") != mt:
            with open(ruta, "rb") as f:
                crudo = f.read()
            _PAGINA.update(mt=mt, v=(crudo, gzip.compress(crudo, 6, mtime=0), '"' + hashlib.sha1(crudo).hexdigest()[:20] + '"'))
        return _PAGINA["v"]
    except OSError:
        return None


def cfg():  # config.json en la carpeta de datos: {"google_client_id": "...", "admins": ["correo@..."]}; el ID de cliente no es secreto
    return jload("config.json", {})


def google_user(credential):
    """Comprueba con Google el token de «Iniciar sesión con Google» y devuelve quién es."""
    d = json.loads(urlopen(f"https://oauth2.googleapis.com/tokeninfo?id_token={quote(credential)}", timeout=10).read())
    if (not cfg().get("google_client_id") or d.get("aud") != cfg()["google_client_id"] or d.get("iss") not in ("accounts.google.com", "https://accounts.google.com")
            or str(d.get("email_verified")).lower() != "true" or int(d.get("exp", 0)) < time.time()):
        raise ValueError("token de Google no válido")
    return {"sub": d["sub"], "email": d["email"].lower(), "name": d.get("name") or d["email"].split("@")[0], "picture": d.get("picture", "")}


def next_batch(hours, now=None):
    """Mensajes sin presión: la próxima hora de entrega que eligió quien recibe (hora de este equipo), en milisegundos."""
    import datetime
    now = now or datetime.datetime.now()
    today = [now.replace(hour=h, minute=0, second=0, microsecond=0) for h in sorted(hours)]
    t = next((d for d in today if d > now), today[0] + datetime.timedelta(days=1))
    return int(t.timestamp() * 1000)


def clave():  # la clave secreta de este Brota para firmar algoritmos; se crea la primera vez y nunca sale del equipo
    with DB_LOCK:
        k = jload("clave.json", {}).get("k")
        if not k:
            k = secrets.token_hex(32)
            jsave("clave.json", {"k": k})
    return k


def firma(alg):
    return hmac.new(clave().encode(), json.dumps(alg, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode(), hashlib.sha256).hexdigest()


VERSION = "3.8.5"


# --- Canales de Brota (como en YouTube): cada persona sube sus vídeos; los ven todos los de este Brota ---
VIDEOS = {"mp4": "video/mp4", "m4v": "video/mp4", "mov": "video/mp4", "webm": "video/webm", "mkv": "video/x-matroska", "ogv": "video/ogg"}  # se ven tal cual
CONVERTIR = {"avi", "wmv", "flv", "mpg", "3gp", "ts"}  # otros formatos que admite YouTube: se pasan a MP4 con FFmpeg, si está instalado
BV = re.compile(r"^[0-9a-f]{24}\.(mp4|m4v|mov|webm|mkv|ogv)$")
VIDEO_MAX = 4 << 30  # ponytail: 4 GB por vídeo; más allá, mejor subirlo comprimido
FFMPEG = shutil.which("ffmpeg")
SUBIDAS = {}  # archivo subido → quién lo subió (solo esa persona puede ponerlo en su canal)


def tipo_video(c):
    """Qué vídeo es de verdad, por sus primeros bytes y no por la extensión que dice tener."""
    if c[4:8] in (b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"):
        return "3gp" if c[8:11] == b"3gp" else "mov" if c[8:12] == b"qt  " else "mp4"
    if c.startswith(b"\x1aE\xdf\xa3"):
        return "webm" if b"webm" in c[:64] else "mkv"
    if c.startswith(b"OggS"):
        return "ogv"
    if c.startswith(b"RIFF") and c[8:11] == b"AVI":
        return "avi"
    if c.startswith(b"\x30\x26\xb2\x75\x8e\x66\xcf\x11"):
        return "wmv"
    if c.startswith(b"FLV"):
        return "flv"
    if c[:4] in (b"\x00\x00\x01\xba", b"\x00\x00\x01\xb3"):
        return "mpg"
    if c[:1] == b"\x47" and c[188:189] in (b"\x47", b""):
        return "ts"
    return None


def poster_ffmpeg(video):  # una imagen del vídeo (al segundo 1) para su miniatura, si no la trae
    name = secrets.token_hex(12) + ".jpg"
    ruta = os.path.join(HOME, "media", name)
    os.makedirs(os.path.dirname(ruta), exist_ok=True)
    r = subprocess.run([FFMPEG, "-y", "-loglevel", "error", "-ss", "1", "-i", video, "-frames:v", "1", "-vf", "scale=640:-2", ruta],
                       capture_output=True, timeout=120, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    return name if r.returncode == 0 and os.path.isfile(ruta) else ""


CONV = threading.Semaphore(1)  # una conversión a la vez: varias subidas juntas no se comen el procesador del dueño


def convertir(orig, vid):
    """AVI, WMV, FLV, MPEG, 3GP, TS o un vídeo que el navegador no reproduce: a MP4 (H.264 + AAC), que se ve en cualquier sitio."""
    dest = os.path.join(HOME, "videos", vid + ".mp4")
    try:
        with CONV:
            r = subprocess.run([FFMPEG, "-y", "-loglevel", "error", "-i", orig, "-c:v", "libx264", "-preset", "veryfast", "-crf", "23",
                                "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart", dest + ".tmp.mp4"],
                               capture_output=True, timeout=2 * 3600, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        ok = r.returncode == 0 and os.path.isfile(dest + ".tmp.mp4")
        if ok:
            os.replace(dest + ".tmp.mp4", dest)
    except (OSError, subprocess.SubprocessError):
        ok = False
    for f in (orig, dest + ".tmp.mp4"):
        if os.path.isfile(f) and f != dest:
            os.remove(f)
    poster = ""
    if ok and FFMPEG:  # la miniatura se saca fuera del candado: ffmpeg tarda y mientras nadie más podría usar Brota
        try:
            poster = poster_ffmpeg(dest)
        except (OSError, subprocess.SubprocessError):
            pass
    usado = False
    with DB_LOCK:
        db = jload("canales_brota.json", {})
        for ch in db.values():
            for v in ch.get("videos", []):
                if v["id"] == vid:
                    v["estado"] = "listo" if ok else "error"
                    if poster and not v.get("poster"):
                        v["poster"], usado = poster, True
        jsave("canales_brota.json", db)
    if poster and not usado:
        try:
            os.remove(os.path.join(HOME, "media", poster))
        except OSError:
            pass
    SUBIDAS.setdefault(vid + ".mp4", {})["estado"] = "listo" if ok else "error"


def canal_publico(sub, ch, users, yo):  # lo que ven los demás de un canal
    return {"id": sub, "name": ch["name"], "desc": ch.get("desc", ""), "picture": users.get(sub, {}).get("picture", ""), "t": ch["t"],
            "subs": len(ch.get("subs", {})), "suscrito": yo in ch.get("subs", {}), "mio": sub == yo, "publico": bool(ch.get("publico")),
            "videos": sorted(ch.get("videos", []), key=lambda v: -v["t"])}



# --- Registro de auditoría de sesiones: solo metadatos, nunca mensajes ni lo que se ve; se borra a los 90 días ---
AUD_DIAS = 90
AUD_EVENTOS = {"sesion_inicio", "sesion_fin", "login_fallido", "admin", "entrega_legal"}


def truncar_ip(ip):  # 203.0.113.77 → 203.0.113.0, e IPv6 a /48: basta para ver abusos por red sin señalar un aparato
    try:
        v = ipaddress.ip_address(ip).version
        return str(ipaddress.ip_network(f"{ip}/{24 if v == 4 else 48}", strict=False).network_address)
    except ValueError:
        return None


def aud_firma(linea):
    return hmac.new(("auditoria:" + clave()).encode(), json.dumps(linea, sort_keys=True, ensure_ascii=False).encode(), hashlib.sha256).hexdigest()


def auditar(evento, usuario=None, ip=None, **detalle):
    """Cada línea va firmada y encadenada con la anterior: verificar_auditoria() detecta si se cambia o se borra una del medio."""
    if evento not in AUD_EVENTOS:
        raise ValueError(f"evento de auditoría desconocido: {evento}")
    ahora = time.gmtime()
    ruta = os.path.join(HOME, "auditoria", time.strftime("auditoria-%Y-%m-%d.jsonl", ahora))
    with DB_LOCK:  # también entre programas: dos a la vez romperían la cadena
        os.makedirs(os.path.dirname(ruta), exist_ok=True)
        prev = "0" * 64
        if os.path.exists(ruta):  # ponytail: relee el archivo del día; con miles de eventos diarios, guardar la última firma en memoria
            with open(ruta, encoding="utf-8") as f:
                lineas = f.read().splitlines()
            if lineas:
                try:
                    prev = json.loads(lineas[-1])["firma"]
                except (ValueError, KeyError):  # línea a medias (corte de luz): se encadena con su huella y verificar() la señalará
                    prev = hashlib.sha256(lineas[-1].encode()).hexdigest()
        linea = {"ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", ahora), "evento": evento, "usuario": usuario,
                 "red": truncar_ip(ip) if ip else None, "detalle": detalle, "prev": prev}
        linea["firma"] = aud_firma(linea)
        with open(ruta, "a", encoding="utf-8") as f:
            f.write(json.dumps(linea, ensure_ascii=False) + "\n")
            f.flush()
            os.fsync(f.fileno())


def verificar_auditoria(dia):  # número de la primera línea cambiada o borrada, o None si el día está íntegro
    prev = "0" * 64
    with open(os.path.join(HOME, "auditoria", f"auditoria-{dia}.jsonl"), encoding="utf-8") as f:
        for n, texto in enumerate(f, 1):
            try:
                linea = json.loads(texto)
            except ValueError:  # línea a medias o estropeada: es la primera dañada
                return n
            firma_linea = linea.pop("firma", "") if isinstance(linea, dict) else None
            if not isinstance(firma_linea, str):
                return n
            if linea.get("prev") != prev or not hmac.compare_digest(firma_linea, aud_firma(linea)):
                return n
            prev = firma_linea
    return None


def mantenimiento():  # una vez al día, borrar la auditoría vieja (Brota no envía estadísticas ni fallos a ningún sitio)
    hoy = ""
    while True:
        if hoy != time.strftime("%Y-%m-%d"):
            hoy = time.strftime("%Y-%m-%d")
            limite = time.strftime("auditoria-%Y-%m-%d", time.gmtime(time.time() - AUD_DIAS * 86400))
            carpeta = os.path.join(HOME, "auditoria")
            for n in os.listdir(carpeta) if os.path.isdir(carpeta) else []:
                if n.startswith("auditoria-") and n[:20] < limite:
                    os.remove(os.path.join(carpeta, n))
        time.sleep(300)


def algoritmo(a, de):
    """Lo que se comparte de un algoritmo: pesos, mandos, temas y reglas. Nunca el historial."""
    num = lambda x, lo, hi: min(hi, max(lo, float(x))) if isinstance(x, (int, float)) else lo
    k = a.get("knobs") if isinstance(a.get("knobs"), dict) else {}
    return {"v": 1, "de": de, "t": int(time.time() * 1000), "w": [round(num(x, 0, 3), 3) for x in (a.get("w") or [])[:8]],
            "knobs": {n: round(num(k.get(n, .3), 0, 1), 2) for n in ("explore", "fresh")}, "temas": str(a.get("temas", ""))[:300],
            "reglas": [str(r)[:120] for r in (a.get("reglas") or [])[:10]]}


def user_file(u):
    return os.path.join("usuarios", hashlib.sha256(u["sub"].encode()).hexdigest()[:20] + ".json")


def load_state(u=None):
    if u:
        s = jload(user_file(u), {})
    else:
        s = jload("datos.json", {})
        if "claude" not in s:  # de antes del interruptor: sigue como estaba solo si la nota ya existía
            s["claude"] = os.path.isfile(NOTA)
    if isinstance(s.get("subs"), list):
        s["subs"] = limpiar_subs(s["subs"])
    return {**EMPTY, **s}


def write_note(s):
    if not os.path.isdir(os.path.dirname(NOTA)):
        return
    if not s.get("claude"):  # apagado en «Tus datos»: la nota se vacía para que Claude no siga leyendo lo de antes
        if os.path.exists(NOTA):
            with open(NOTA, "w", encoding="utf-8") as f:
                f.write("# Brota - lo que veo y me gusta\n\nApagada en Brota (Tus datos → Contárselo a Claude): ya no se copia nada aquí.\n")
        return
    canales = Counter(v["channel"] for v in s["history"] if v.get("channel"))
    for v in s["liked"]:
        canales[v.get("channel")] += 3
    link = lambda v: f"[{v['title']}](https://youtu.be/{v['id']}) · {v.get('channel')}"
    lines = ["---", "nexo_area: personal", "tags: [brota, gustos]", "---",
             "# Brota - lo que veo y me gusta", "",
             "Se reescribe sola desde Brota cada vez que veo, marco, guardo o me suscribo a algo. "
             "Claude: úsala para saber qué me gusta.", "",
             f"**Intereses declarados:** {s.get('interests') or '(ninguno)'}", "",
             "## Suscripciones"] + [f"- {c['name']}" for c in s["subs"]]
    lines += ["", "## Canales favoritos (vistos + 3 por cada 👍)"] + [f"- {c} ({n})" for c, n in canales.most_common(15) if c]
    lines += ["", "## Le gustan (👍)"] + [f"- {link(v)}" for v in s["liked"][-30:][::-1]]
    lines += ["", "## Ver más tarde"] + [f"- {link(v)}" for v in s["later"][-20:][::-1]]
    lines += ["", "## Últimos vistos"] + [f"- {time.strftime('%d/%m/%Y %H:%M', time.localtime(v.get('t', 0) / 1000))} · {link(v)}" for v in s["history"][-40:][::-1]]
    lines += ["", "## Canales bloqueados (no le interesan)"] + [f"- {c}" for c in s["blocked"]]
    with open(NOTA, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


class _Mudo:  # el .exe no tiene consola: yt-dlp no debe escribir nada
    def debug(self, m): pass
    info = error = debug

    def warning(self, m):  # «Giving up»: yt-dlp se rindió a medias y lo que devuelve puede venir cortado
        if "Giving up" in str(m):
            ULTIMO.cortado = True


ULTIMO = threading.local()  # qué pasó en la última llamada a yt-dlp de este hilo (error y si la respuesta vino cortada)


def ytdlp(*args):
    js = ["--js-runtimes", "node"] if ("-g" in args or "-f" in args) and shutil.which("node") else []  # el vídeo directo (y la extracción única que lo trae) necesita resolver los retos de YouTube
    if yt_dlp is None:
        out = subprocess.run([YTDLP, "--no-update", "--no-warnings", *js, *args],
                             capture_output=True, text=True, encoding="utf-8", timeout=90)
        return out.stdout
    try:  # mismas opciones que en la línea de órdenes, pero dentro del programa
        po = yt_dlp.parse_options(js + list(args))
        opts = {**po.ydl_opts, "quiet": True, "no_warnings": True, "noprogress": True, "logger": _Mudo(),
                "forcejson": False, "dump_single_json": False, "forceurl": False, "simulate": True}
        with yt_dlp.YoutubeDL(opts) as ydl:
            info = ydl.extract_info(po.urls[0], download=False)
            if "-g" in args:
                fmts = info.get("requested_formats") or [info]
                # YouTube no sirve el enlace hasta unos segundos después (available_at): antes da 403
                time.sleep(min(10, max(0, max(f.get("available_at") or 0 for f in fmts) - time.time())))
                return "\n".join(f["url"] for f in fmts if f.get("url"))
            return json.dumps(ydl.sanitize_info(info))
    except Exception as e:
        ULTIMO.error = str(e)
        registrar("extraer informacion de un video")
        return ""


def cached(key, fn):
    if key in CACHE and time.time() - CACHE[key][0] < 600:
        return CACHE[key][1]
    val = fn()
    mal = isinstance(val, dict) and (("title" in val and not val["title"]) or val.get("fallo") or val.get("cortado"))
    if val and not mal:  # un fallo pasajero de YouTube no se guarda 10 minutos
        CACHE[key] = (time.time(), val)
    return val


def flat(entries):
    return [{k: e.get(k) for k in ("id", "title", "channel", "channel_id", "duration", "view_count", "live_status")}
            for e in entries if e.get("id") and VID.match(e["id"])]


IDIOMAS_YT = ("es", "en", "fr", "de", "zh-CN", "zh-TW", "ja")  # los idiomas de la app


def idioma_yt(x):  # solo esos; lo demás (o nada), español
    return x if x in IDIOMAS_YT else "es"


def titulos_originales(hl, titulos, vids):
    """En japonés y chino la búsqueda no devuelve los mismos vídeos que en inglés, y al que faltaba se le quedaba el título en
    inglés aunque fuese de un canal japonés. Se pide su título original a oEmbed (uno detrás de otro, 12 como mucho por lista)
    y solo se usa si está escrito en el idioma de la app."""
    if hl not in ("ja", "zh-CN", "zh-TW"):
        return
    for i in [v["id"] for v in vids if VID.match(v.get("id") or "") and not titulos.get(v["id"])][:12]:
        try:
            t = leer_json(f"https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v={i}", timeout=4).get("title") or ""
        except Exception:  # un vídeo privado o sin red: se queda como estaba
            continue
        kana = re.search("[\u3040-\u30ff]", t)
        if kana if hl == "ja" else not kana and re.search("[\u4e00-\u9fff]", t):
            titulos[i] = t


def lista(hl, *args):
    """Pide a YouTube una lista con los títulos en el idioma de la app. En español e inglés basta una petición. En los demás,
    yt-dlp lee mal las cifras («1,6 Mio.» sale 16 en alemán y en chino o japonés se pierden): la lista y las cifras se piden
    en inglés y de la segunda petición, en el idioma, solo se cogen los títulos (una detrás de otra: no hay más a la vez)."""
    def pide(l):
        return jget(*args, "--extractor-args", f"youtube:lang={l}")
    if hl in ("es", "en"):
        return pide(hl)
    d = pide("en")
    if d.get("entries"):
        titulos = {e.get("id"): e.get("title") for e in pide(hl).get("entries") or []}
        titulos_originales(hl, titulos, d["entries"])
        for e in d["entries"]:
            e["title"] = titulos.get(e.get("id")) or e.get("title")  # el que no venga se queda como estaba
    return d


TITULOS = {}  # (idioma, vídeo) -> None mientras se pide, "" si no ha llegado, o el título traducido
TRADUCIENDO = threading.Semaphore(4)  # las peticiones de títulos van detrás, como mucho 4 a la vez


def titulos_despues(hl, vids, args):
    """La lista sale ya, con el título que trae, y el traducido se pide después (/api/titulos). Si esa petición falla, se queda el que tenía."""
    if not vids:
        return vids
    if len(TITULOS) > 5000:
        TITULOS.clear()
    for v in vids:
        v["tp"] = True
        TITULOS[(hl, v["id"])] = None

    def tarea():
        titulos = {}
        try:
            with TRADUCIENDO:
                d = jget(*args, "--extractor-args", f"youtube:lang={hl}")
            titulos = {e.get("id"): e.get("title") for e in d.get("entries") or []}
            titulos_originales(hl, titulos, vids)
        except Exception:
            registrar("pedir los titulos traducidos")
        finally:
            for v in vids:
                t = titulos.get(v["id"]) or ""
                v["title"] = t or v["title"]  # solo se cambian valores: el orden y las claves no se tocan
                v["tp"] = False
                TITULOS[(hl, v["id"])] = t

    threading.Thread(target=tarea, daemon=True).start()
    return vids


def titulos_listos(hl, ids):
    return {"t": {i: TITULOS[(hl, i)] for i in ids if TITULOS.get((hl, i))},
            "p": [i for i in ids if (hl, i) in TITULOS and TITULOS[(hl, i)] is None]}


def search(q, n, sort, hl="es", luego=False):
    despues = luego and hl not in ("es", "en")

    def pide(*args):
        l = flat(lista("en" if despues else hl, *args).get("entries") or [])
        return l, (lambda: titulos_despues(hl, l, args) if despues else l)

    def get():
        if sort == "date":  # YouTube ya no ordena por fecha (y yt-dlp dejó «ytsearchdate»): lo subido esta semana; si hay poco, este mes
            for sp in ("EgIIAw%3D%3D", "EgIIBA%3D%3D"):
                l, listo = pide(f"https://www.youtube.com/results?search_query={quote(q)}&sp={sp}", "--flat-playlist", "-J", "-I", f"1:{n}")
                if len(l) >= min(8, n):
                    return listo()
        return pide(f"ytsearch{n}:{q}", "--flat-playlist", "-J")[1]()  # y si no, por relevancia: nunca una página vacía
    return cached(("s", q, n, sort, hl, despues), get)


# --- Analizar un canal: todos sus vídeos (título, descripción y lo que se dice, con su segundo) para buscar en ellos y sacar
#     sus repositorios de GitHub y sus enlaces. Se guarda en canales/<id>.json: se consulta en Brota y Claude puede leerlo ---
CANAL = re.compile(r"^(UC[\w-]{22}|@[\w.-]{1,60})$")
JOBS, JOBS_LOCK = {}, threading.Lock()  # análisis en marcha, en memoria: cómo va cada canal
GH = re.compile(r"github\.com/([\w.-]+)/([\w.-]+)")
GH_NO = {"sponsors", "features", "about", "orgs", "topics", "settings", "marketplace", "login", "pricing"}


def frases(info):  # lo que se dice en el vídeo: subtítulos del creador o, si no hay, los automáticos, en su idioma; [segundo, texto]
    lang = info.get("language") or ""
    base = lang.split("-")[0]
    # primero la pista original («es-orig»): la de su idioma sin «-orig» suele ser una traducción automática, y YouTube las restringe
    order = [base + "-orig", lang, base, "es-orig", "en-orig", "es", "en"]
    for src in (info.get("subtitles") or {}, info.get("automatic_captions") or {}):
        for code in order:
            f = next((x for x in src.get(code, []) if x.get("ext") == "json3"), None)
            if f:
                try:
                    d = json.loads(urlopen(Request(f["url"], headers={"User-Agent": "Mozilla/5.0"}), timeout=15).read())
                except Exception:
                    registrar("bajar subtitulos")
                    return None  # falló (YouTube frena si se piden muchos seguidos): None = se reintenta la próxima vez
                out = [[e["tStartMs"] // 1000, re.sub(r"\s+", " ", "".join(s.get("utf8", "") for s in e["segs"])).strip()]
                       for e in d.get("events", []) if e.get("segs")]
                return [x for x in out if x[1]]  # sin las frases vacías (saltos de línea de los subtítulos)
    return []


TANDA, HILOS, PAUSA = 50, 2, 0.4  # 50 vídeos por vez, 2 a la vez y 0,4 s de pausa: unas 3 veces más rápido que de uno en uno.
# El 22/11/2026, 4 a la vez y 300 seguidos hicieron que YouTube bloqueara la conexión: no subir de 2 hilos.


def analizar(cid, tanda=TANDA):  # pase lo que pase, el canal no se queda «activo» para siempre
    try:
        _analizar(cid, tanda)
    except Exception:
        registrar("analisis de un canal")
        JOBS[cid] = {"activo": False, "error": "El análisis se ha parado por un fallo. Lo hecho está guardado: pulsa «Seguir analizando»."}


def _analizar(cid, tanda):
    from concurrent.futures import ThreadPoolExecutor
    name = f"canales/{cid}.json"
    prev = jload(name, {})
    old = {v["id"]: v for v in prev.get("videos", []) if v.get("frases") is not None}  # lo que falló se vuelve a intentar
    base = f"https://www.youtube.com/{'channel/' + cid if cid.startswith('UC') else cid}/videos"
    d = jget(base, "--flat-playlist", "-J", "-I", "1:300")
    lista = flat(d.get("entries") or [])
    if not lista:  # ni la lista de vídeos: YouTube está frenando o el canal no existe
        JOBS[cid] = {"activo": False, "error": "YouTube no ha dado la lista de vídeos. Si te pide confirmar que no eres un robot, espera un rato."}
        return
    nuevos = [v for v in lista if v["id"] not in old][:tanda]
    JOBS[cid] = {"activo": True, "hechos": 0, "total": len(nuevos)}
    hechos, cuenta, alto, cerrojo = dict(old), {"n": 0, "fallos": 0}, threading.Event(), threading.Lock()

    def guardar():
        vids = [hechos[v["id"]] for v in lista if v["id"] in hechos]
        jsave(name, {"id": cid, "name": d.get("channel") or d.get("title") or prev.get("name"), "t": int(time.time() * 1000), "videos": vids,
                     "pendientes": sum(1 for v in lista if v["id"] not in hechos or hechos[v["id"]].get("frases") is None),
                     "repos_info": prev.get("repos_info", {})})  # seguir analizando no borra lo que ya se sabe de sus repositorios

    def uno(v):
        if alto.is_set():
            return
        info = jget("-J", "--skip-download", f"https://www.youtube.com/watch?v={v['id']}")
        r = {"id": v["id"], "title": info["title"], "date": info.get("upload_date"), "duration": info.get("duration"),
             "description": info.get("description") or "", "frases": frases(info)} if info.get("title") else None
        with cerrojo:
            if r:
                hechos[v["id"]], cuenta["fallos"] = r, 0
            else:  # sin datos: YouTube frena; tres seguidos y se para todo, guardando lo hecho
                cuenta["fallos"] += 1
                if cuenta["fallos"] >= 3:
                    alto.set()
            cuenta["n"] += 1
            JOBS[cid]["hechos"] = cuenta["n"]
            if cuenta["n"] % 10 == 0:
                guardar()  # cada 10 vídeos, para poder buscar ya en lo hecho
        time.sleep(PAUSA)

    with ThreadPoolExecutor(HILOS) as pool:
        list(pool.map(uno, nuevos))
    guardar()
    if not alto.is_set():
        repos_info(cid)  # y, al acabar, qué es cada repositorio que enlaza
    error = "YouTube ha frenado el análisis (pide confirmar que no eres un robot). Lo hecho está guardado: espera un rato y pulsa «Seguir analizando»." if alto.is_set() else ""
    JOBS[cid] = {"activo": False, **({"error": error} if error else {})}


def repos_info(cid, n=25):
    """Descripción, estrellas, lenguaje y último cambio de sus repositorios más enlazados (API pública de GitHub: 60 consultas por hora)."""
    name = f"canales/{cid}.json"
    d = jload(name, None)
    if not d:
        return
    info = d.setdefault("repos_info", {})
    for r in canal_resumen(cid).get("repos", [])[:n]:
        k = r["repo"].lower()
        if k in info:
            continue
        try:
            g = json.loads(urlopen(Request(f"https://api.github.com/repos/{r['repo']}", headers={"User-Agent": "Brota", "Accept": "application/vnd.github+json"}), timeout=10).read())
            info[k] = {"desc": g.get("description") or "", "stars": g.get("stargazers_count"), "lang": g.get("language"),
                       "pushed": (g.get("pushed_at") or "")[:10], "archived": g.get("archived", False)}
        except HTTPError as e:
            if e.code != 404:
                break  # límite de GitHub (403/429) u otro fallo: el resto, otro rato
            info[k] = {"desc": "", "missing": True}  # no existe o es privado
        except Exception:
            registrar("descripciones de canales")
            break  # sin conexión o tiempo agotado: se reintenta la próxima vez, sin darlo por inexistente
    jsave(name, d)


RESUMENES = {}  # cid → (fecha del archivo, resumen): durante un análisis se pregunta cada 2 s y el JSON puede pesar decenas de MB


def canal_resumen(cid):
    ruta = os.path.join(HOME, "canales", f"{cid}.json")
    m = os.path.getmtime(ruta) if os.path.exists(ruta) else 0
    if cid in RESUMENES and RESUMENES[cid][0] == m:
        return RESUMENES[cid][1]
    RESUMENES[cid] = (m, _canal_resumen(cid))
    return RESUMENES[cid][1]


def _canal_resumen(cid):
    d = jload(f"canales/{cid}.json", None)
    if not d:
        return {"analizado": False}
    repos, dominios = {}, Counter()
    for v in d["videos"]:
        for owner, repo in set(GH.findall(v["description"])):
            if owner.lower() in GH_NO:
                continue
            k = f"{owner}/{repo.rstrip('.').removesuffix('.git')}"
            repos.setdefault(k.lower(), {"repo": k, "videos": []})["videos"].append({"id": v["id"], "title": v["title"]})
        for host in set(re.findall(r"https?://(?:www\.)?([\w.-]+\.\w+)", v["description"])):
            dominios[host.lower()] += 1
    return {"analizado": True, "name": d.get("name"), "t": d["t"], "videos": len(d["videos"]), "pendientes": d.get("pendientes", 0),
            "con_texto": sum(1 for v in d["videos"] if v.get("frases")),
            "repos": [{**r, "info": d.get("repos_info", {}).get(k)} for k, r in sorted(repos.items(), key=lambda kr: -len(kr[1]["videos"]))[:60]],
            "dominios": [[h, n] for h, n in dominios.most_common(18) if h not in ("youtube.com", "youtu.be", "github.com")][:15],  # GitHub tiene su propia lista
            "ruta": os.path.join(HOME, "canales", f"{cid}.json")}


def canal_buscar(cid, q):  # dónde se dice algo: en qué vídeo y en qué segundo (o en su título o descripción)
    d, words = jload(f"canales/{cid}.json", {}), [w for w in re.findall(r"\w+", q.lower()) if len(w) > 1]
    if not words:
        return []
    out = []
    for v in d.get("videos", []):
        if all(w in v["title"].lower() or w in v["description"].lower() for w in words):
            out.append({"id": v["id"], "title": v["title"], "t": 0, "texto": v["description"][:160]})
        fr = v.get("frases") or []
        for i in range(len(fr)):  # cada frase con la siguiente: una idea suele partirse en dos
            txt = fr[i][1] + " " + (fr[i + 1][1] if i + 1 < len(fr) else "")
            if all(w in txt.lower() for w in words):  # el segundo de la frase donde empieza lo buscado, no el de la anterior
                t = fr[i][0] if words[0] in fr[i][1].lower() or i + 1 >= len(fr) else fr[i + 1][0]
                out.append({"id": v["id"], "title": v["title"], "t": t, "texto": txt[:200]})
                break  # la primera vez que lo dice en cada vídeo
        if len(out) >= 60:
            break
    return out


STOPW = set("""para pero como porque cuando donde este esta estos estas este eso esos esas aqui alli algo alguien algun alguna mucho mucha muchos
muchas poco otra otro otros otras todo toda todos todas tambien entonces ahora antes despues bien vale bueno pues hacer hace hago hacemos tiene tienen
tengo tenemos puede pueden puedo podemos sobre entre desde hasta hacia tanto cada mismo misma muy menos mas solo siempre nunca vamos vais van voy
estamos estan estoy estaba sido sera seria hemos habia haber hay ser son era eran porque que quien cual cuales cosa cosas tipo forma parte manera
video videos canal gente vez veces dia dias año años aquí ahí luego ya the and that this with from have what your just like they about there their
would could should which when were been will into more some than then them these those very also here because know think going really right""".split())


def _pal(t):  # palabras de 4 letras o más, sin tildes ni mayúsculas
    import unicodedata
    t = "".join(c for c in unicodedata.normalize("NFD", t.lower()) if unicodedata.category(c) != "Mn")
    return [w for w in re.findall(r"[a-z]{4,}", t) if w not in STOPW]


def canal_curso(cid, n_conceptos=6):
    """Brota 3.0: un canal ya analizado, convertido en curso. TF-IDF con la librería estándar sobre canales/<id>.json
    (sin pedir nada a YouTube): un concepto es «base» si sale antes y en más vídeos; los vídeos van de lo básico a lo avanzado
    y cada uno trae una pregunta de rellenar el hueco sacada de una frase del propio vídeo."""
    import math, random
    d = jload(f"canales/{cid}.json", None)
    vids = sorted([v for v in (d or {}).get("videos", []) if v.get("frases")], key=lambda v: v.get("date") or "")
    if len(vids) < 3:
        return {"curso": False, "motivo": "Hacen falta al menos 3 vídeos analizados con subtítulos."}
    tf = [Counter(_pal(" ".join(x[1] for x in v["frases"]) + " " + v["title"])) for v in vids]
    N, df, first = len(vids), Counter(), {}
    for i, c in enumerate(tf):
        df.update(c.keys())
        for w in c:
            first.setdefault(w, i)
    idf = {w: math.log(N / df[w]) + 1 for w in df}
    base = {w: .6 * df[w] / N + .4 * (1 - first[w] / N) for w in df}  # en más vídeos y antes: más básico
    lecciones = []
    for i, (v, c) in enumerate(zip(vids, tf)):
        total = sum(c.values()) or 1
        top = [w for w, _ in sorted(((w, n / total * idf[w]) for w, n in c.items() if df[w] >= 2 and df[w] < N), key=lambda x: -x[1])[:n_conceptos]]
        if not top:
            continue
        propios = [w for w, _ in sorted(((w, n / total * idf[w]) for w, n in c.items() if df[w] < N), key=lambda x: -x[1])[:n_conceptos]]  # lo suyo, aunque salga solo aquí
        lecciones.append({"id": v["id"], "title": v["title"], "date": v.get("date"), "conceptos": top, "nivel": round(sum(base[w] for w in top) / len(top), 3),
                          "pregunta": pregunta(v, propios, [w for w, _ in df.most_common(200) if w not in top], random.Random(v["id"]))})
    lecciones.sort(key=lambda l: (-l["nivel"], l["date"] or ""))
    return {"curso": True, "name": d.get("name"), "lecciones": lecciones,
            "base": [w for w, _ in sorted(base.items(), key=lambda x: -x[1]) if df[w] >= 2][:12]}


def pregunta(v, conceptos, otros, rnd):  # una frase del vídeo con un concepto tapado; el segundo exacto para volver a oírla
    fr = v["frases"]
    for w in conceptos:
        for i in range(len(fr)):
            txt = " ".join(x[1] for x in fr[i:i + 2])
            if w in _pal(txt) and 8 <= len(txt.split()) <= 50:
                opciones = [w] + rnd.sample([o for o in otros if o != w], min(3, len(otros)))
                rnd.shuffle(opciones)
                return {"texto": re.sub(r"\w+", lambda m: "____" if _pal(m[0]) == [w] else m[0], txt), "respuesta": w, "opciones": opciones, "t": fr[i][0]}
    return None


def jget(*args):  # yt-dlp en JSON; lo que llega vacío (un canal sin Shorts, un formato que YouTube ya no admite) es {} y no rompe nada
    return json.loads(ytdlp(*args) or "null") or {}


def extraer(vid, h="1080"):
    """Una sola extracción por vídeo y calidad: de ella salen la ficha y el vídeo directo (imagen y sonido por separado).
    Hasta la 2.x eran dos llamadas a YouTube por vídeo (1,7 s + 3,1 s, medido el 06/12/2026 con herramientas/medir.py).
    El candado hace que la ficha y los dos trozos del reproductor, pedidos a la vez, esperen a la misma extracción."""
    fmt = (f"bv*[height<={h}][vcodec^=av01][ext=mp4]+ba[ext=m4a]/" if h != "1080" else "") + "bv*[height<=1080][vcodec^=avc1][ext=mp4]+ba[ext=m4a]/b"
    with HD_LOCKS.setdefault((vid, h), threading.Lock()):
        def pide():
            t = time.time()
            # si YouTube no contesta en 10 s se corta y yt-dlp lo vuelve a intentar (de fábrica espera 20 s cada vez)
            d = jget("-J", "--socket-timeout", "10", "-f", fmt, f"https://www.youtube.com/watch?v={vid}")
            fase("datos_video", t, nota="" if d else " (sin datos)")
            return d
        return cached(("x", vid, h), pide)


def video(vid, h="1080"):  # los detalles de la ficha, sin comentarios; salen de la misma extracción (y calidad) que el vídeo directo
    def get():
        d = extraer(vid, h)
        keep = ("id", "title", "description", "channel", "channel_id", "channel_follower_count", "upload_date",
                "view_count", "like_count", "comment_count", "duration", "tags", "live_status", "categories")
        return {k: d.get(k) for k in keep}
    return cached(("v", vid), get)


def comments(vid):  # los comentarios, aparte: la ficha se enseña sin esperarlos
    def get():
        d = jget("-J", "--skip-download", "--write-comments", "--extractor-args", "youtube:max_comments=40,40,0,0;comment_sort=top",
                 f"https://www.youtube.com/watch?v={vid}")
        return [{k: c.get(k) for k in ("author", "author_thumbnail", "text", "like_count", "_time_text", "is_pinned")}
                for c in d.get("comments") or [] if c.get("parent") == "root"]
    return cached(("cm", vid), get)


ESPERA_REINTENTO = 2  # segundos antes del único reintento de un canal que ha venido vacío o cortado


def channel(cid, tab, n, hl="es", luego=False):
    despues = luego and hl not in ("es", "en")

    def get():
        base = f"https://www.youtube.com/{'channel/' + cid if cid.startswith('UC') else cid}/{tab}"
        args = (base, "--flat-playlist", "-J", "-I", f"1:{n}")
        d, completa, cortada = {}, False, False
        for intento in (0, 1):
            ULTIMO.error, ULTIMO.cortado = "", False
            r = lista("en" if despues else hl, *args)
            hay = len(r.get("entries") or [])
            sin_pestana = not hay and "does not have a" in ULTIMO.error  # p. ej. un canal sin Shorts: vacío de verdad
            cortada_r = ULTIMO.cortado and hay < n
            if intento == 0 or hay >= len(d.get("entries") or []):
                d, cortada = r, cortada_r
            completa = sin_pestana or bool(hay and not cortada_r)
            if completa:
                break
            if not intento:
                time.sleep(ESPERA_REINTENTO)
        thumbs = {t.get("id"): t.get("url") for t in d.get("thumbnails", [])}
        vids = flat(d.get("entries", []))
        for v in vids:
            v["channel"] = v["channel"] or d.get("channel"); v["channel_id"] = v["channel_id"] or d.get("channel_id")
        out = {"name": d.get("channel"), "id": d.get("channel_id"), "handle": d.get("uploader_id"),
                "followers": d.get("channel_follower_count"), "description": d.get("description"),
                "avatar": re.sub(r"=s0$", "=s176", thumbs.get("avatar_uncropped") or "") or None,
                "banner": re.sub(r"=s0$", "=w1707", thumbs.get("banner_uncropped") or "") or None, "videos": vids}
        if not completa and not vids:
            out["fallo"] = True  # no es un canal sin vídeos: no ha cargado, y no se guarda
        elif not completa and cortada:
            out["cortado"] = True  # se enseña lo que llegó, pero no se guarda
        if despues:
            titulos_despues(hl, vids, args)
        return out
    return cached(("c", cid, tab, n, hl, despues), get)


FEED_MAX = 1 << 20
ID_UC = re.compile(r"^UC[\w-]{22}\Z")


def leer_feed(datos):
    """Los vídeos del feed público de un canal (Atom), del más nuevo al más antiguo y sin Shorts; None si no se puede leer.
    La fecha sale solo de dentro de cada <entry>: el primer <published> del archivo es el de la creación del canal."""
    if len(datos) > FEED_MAX:
        return None
    try:
        texto = datos.decode("utf-8")
        if "<!DOCTYPE" in texto or "<!ENTITY" in texto:  # un feed de verdad no los lleva: así no hay entidades que se multipliquen
            return None
        raiz = ElementTree.fromstring(texto)
    except (ValueError, ElementTree.ParseError):
        return None
    a, yt = "{http://www.w3.org/2005/Atom}", "{http://www.youtube.com/xml/schemas/2015}"
    vids = []
    for e in raiz.findall(a + "entry"):
        vid, fecha = e.findtext(yt + "videoId") or "", e.findtext(a + "published") or ""
        if not VID.match(vid) or not fecha or any("/shorts/" in l.get("href", "") for l in e.findall(a + "link")):
            continue
        vids.append({"id": vid, "title": e.findtext(a + "title") or "", "published": fecha})
    return vids


def feed(cid):
    """Los últimos vídeos de un canal con su fecha. «fallo» si no llega, no se puede leer o viene sin nada: no se sabe."""
    def get():
        try:
            with urlopen(Request(f"https://www.youtube.com/feeds/videos.xml?channel_id={cid}", headers={"User-Agent": "Mozilla/5.0"}), timeout=8) as r:
                datos = r.read(FEED_MAX + 1)
                vids = leer_feed(datos)
        except Exception:
            registrar("leer el feed de un canal")
            vids = None
        # «ultimo» cuenta también los Shorts: un canal que solo publica Shorts no está «sin publicar»
        ultimo = vids is not None and re.search(rb"<entry>.*?<published>([^<]+)</published>", datos, re.S)
        return {"videos": vids or [], **({"ultimo": ultimo[1].decode("ascii", "replace")} if ultimo else {}), **({} if vids else {"fallo": True})}
    return cached(("feed", cid), get)


def canal_no_existe(cid):
    """True solo si YouTube confirma con un 404 que el canal ya no existe; sin conexión o con cualquier otro fallo, False (no se sabe)."""
    def get():
        try:
            urlopen(Request(f"https://www.youtube.com/channel/{cid}", headers={"User-Agent": "Mozilla/5.0"}), timeout=8)
        except HTTPError as e:
            return e.code == 404
        except Exception:
            registrar("comprobar un canal")
            return None
        return False
    r = cached(("c404", cid), get)
    return r is True


def suggest(q, hl="es"):
    """Sugerencias de búsqueda de YouTube (las mismas del buscador de youtube.com): predictor y corrector."""
    def get():
        url = f"https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl={hl}&ie=utf-8&oe=utf-8&q={quote(q)}"
        try:
            return json.loads(urlopen(Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=5).read().decode("utf-8", "replace"))[1][:8]
        except Exception:
            registrar("sugerencias de busqueda")
            return []
    return cached(("g", q, hl), get) if q.strip() else []


def sponsor(vid):
    """Tramos de publicidad dentro del vídeo según SponsorBlock. Solo se envían 4 caracteres del hash, no el ID."""
    def get():
        cats = quote(json.dumps(["sponsor", "selfpromo", "interaction"]))
        url = f"https://sponsor.ajay.app/api/skipSegments/{hashlib.sha256(vid.encode()).hexdigest()[:4]}?categories={cats}"
        try:
            data = json.loads(urlopen(Request(url, headers={"User-Agent": "OpenYouTube"}), timeout=6).read())
        except Exception:
            registrar("tramos de SponsorBlock")
            return []  # 404 = el vídeo no tiene tramos marcados
        return [[*s["segment"], s["category"]] for d in data if d["videoID"] == vid for s in d["segments"]]
    return cached(("sb", vid), get)


# --- Brota 3.5: más fuentes que YouTube. PeerTube (red de vídeo libre y federada, buscada con SepiaSearch) e Internet Archive
#     (solo Creative Commons y dominio público). YouTube pasa a ser una fuente más, y se puede apagar ---
FUENTES = ("yt", "pt", "ia")
XID = re.compile(r"^(pt~[a-z0-9.-]{4,100}~[0-9a-f-]{36}|ia~[\w.-]{1,100})$")  # el ID de un vídeo de PeerTube (instancia~uuid) o de Internet Archive
PTHOST = re.compile(r"^(?=.{4,100}$)([a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,24}$")


def leer_json(url, limite=2 << 20, timeout=8):
    with urlopen(Request(url, headers={"User-Agent": "Brota"}), timeout=timeout) as r:
        return json.loads(r.read(limite).decode("utf-8", "replace"))


def host_publico(host):  # una instancia de PeerTube de internet, nunca un aparato de tu red: así nadie usa Brota para llegar a tu router
    if not PTHOST.match(host):
        return False
    try:
        return all(ipaddress.ip_address(a[4][0]).is_global for a in socket.getaddrinfo(host, 443))
    except (OSError, ValueError):
        return False


def segundos(t):  # «6:21», «01:02:03» o «381.5» → segundos
    try:
        return int(sum(float(x) * 60 ** i for i, x in enumerate(reversed(str(t).split(":"))))) if t else None
    except ValueError:
        return None


def peertube(q, n, sort):
    def get():
        orden = "-publishedAt" if sort == "date" else "-match"
        d = leer_json(f"https://sepiasearch.org/api/v1/search/videos?search={quote(q)}&start=0&count={n}&nsfw=false&sort={orden}")
        out = []
        for v in d.get("data") or []:
            host, th = ((v.get("account") or {}).get("host") or "").lower(), v.get("thumbnailUrl") or ""
            if v.get("nsfw") or v.get("isLive") or not PTHOST.match(host) or not re.match(r"^[0-9a-f-]{36}$", v.get("uuid") or ""):
                continue
            out.append({"id": f"pt~{host}~{v['uuid']}", "title": v.get("name"), "channel": (v.get("channel") or {}).get("displayName") or (v.get("account") or {}).get("displayName"),
                        "channel_id": None, "duration": v.get("duration"), "view_count": v.get("views"), "thumb": th if th.startswith("https://") else None,
                        "thumb2": f"https://{host}{v['thumbnailPath']}" if str(v.get("thumbnailPath") or "").startswith("/lazy-static/") else None})  # si el proxy de SepiaSearch falla, la de su instancia
        return out
    try:
        return cached(("pt", q, n, sort), get)
    except Exception:
        registrar("busqueda PeerTube")
        return []  # PeerTube o SepiaSearch caídos: el resto de fuentes sigue


def archivo(q, n):
    palabras = [w for w in re.findall(r"\w+", q) if w not in ("AND", "OR", "NOT", "TO")]  # solo palabras: «:», «"», «*»… cambiarían la búsqueda de Archive.org
    if not palabras:
        return []
    def get():
        consulta = f"({' '.join(palabras)}) AND mediatype:movies AND (licenseurl:*creativecommons* OR licenseurl:*publicdomain*)"  # solo lo que se puede ver y compartir libremente
        campos = "".join(f"&{quote('fl[]')}={c}" for c in ("identifier", "title", "creator", "downloads", "runtime", "licenseurl"))
        d = leer_json(f"https://archive.org/advancedsearch.php?q={quote(consulta)}{campos}&rows={n}&output=json")
        out = []
        for x in (d.get("response") or {}).get("docs") or []:
            i, cr = x.get("identifier") or "", x.get("creator")
            lic = x.get("licenseurl")
            if not re.match(r"^[\w.-]{1,100}$", i) or not re.search(r"creativecommons|publicdomain", " ".join(lic) if isinstance(lic, list) else str(lic or "")):
                continue  # el filtro de Archive.org no basta: se vuelve a comprobar la licencia de cada vídeo
            out.append({"id": "ia~" + i, "title": x.get("title") if isinstance(x.get("title"), str) else i, "channel": (", ".join(cr) if isinstance(cr, list) else cr) or "Internet Archive",
                        "channel_id": None, "duration": segundos(x.get("runtime")), "view_count": x.get("downloads"), "thumb": f"https://archive.org/services/img/{i}"})
        return out
    try:
        return cached(("ia", q, n), get)
    except Exception:
        registrar("busqueda Internet Archive")
        return []


def buscar(q, n, sort, fuentes, hl="es", luego=False):
    """Busca en las fuentes encendidas a la vez y las mezcla repartidas por la lista: con YouTube encendido, las otras ponen
    una de cada cuatro o cinco; sin YouTube, se reparten la lista entera."""
    fs = [f for f in FUENTES if f in fuentes] or ["yt"]
    if fs == ["yt"]:
        return search(q, n, sort, hl, luego)
    cuota = {"yt": n, "pt": max(3, n // 4), "ia": max(2, n // 6)} if "yt" in fs else {f: n for f in fs}
    fn = {"yt": lambda: search(q, cuota["yt"], sort, hl, luego), "pt": lambda: peertube(q, cuota["pt"], sort), "ia": lambda: archivo(q, cuota["ia"])}
    with ThreadPoolExecutor(len(fs)) as ex:
        listas = [l or [] for l in ex.map(lambda f: fn[f](), fs)]
    junta = [((i + .5) / len(l), k, v) for k, l in enumerate(listas) for i, v in enumerate(l)]  # cada una repartida a lo largo de la lista, sin amontonarse
    return [v for _, _, v in sorted(junta, key=lambda x: x[:2])]


ES_VIDEO = re.compile(r"\.(mp4|m4v|mov|avi|mkv|mpe?g|mpe|ogv|ogm|webm|wmv|flv|3gp|m2ts|mts|ts|vob|asf|rm|rmvb|divx)$", re.I)
MP4_IA = ("h.264", "h.264 IA", "h.264 HD", "MPEG4", "HiRes MPEG4", "512Kb MPEG4")  # de más a menos fiable en un navegador


def mp4_unico(ident, files):
    """El mp4 de un ítem de Internet Archive que tiene un solo vídeo (en las calidades y formatos que sea): (dirección, segundos).
    Con varios vídeos, o sin mp4, None: se queda el reproductor de Internet Archive, que los enseña todos. Ante la duda, None."""
    vs = {f["name"]: f for f in files if isinstance(f, dict) and isinstance(f.get("name"), str) and ES_VIDEO.search(f["name"])}
    def raiz(n):
        o = vs[n].get("original")
        n = o if isinstance(o, str) and o in vs else n
        return re.sub(r"([._](\d+kb|edit|h264|ia))+$", "", ES_VIDEO.sub("", n), flags=re.I)
    if len({raiz(n) for n in vs}) != 1:
        return None
    mp4 = [n for n, f in vs.items() if n.lower().endswith(".mp4") and f.get("private") not in ("true", True)
           and not any(t in ("", ".", "..") for t in n.split("/")) and "\\" not in n and n.isprintable()]
    if not mp4:
        return None
    n = min(mp4, key=lambda n: (MP4_IA.index(vs[n].get("format")) if vs[n].get("format") in MP4_IA else len(MP4_IA), n))
    return f"https://archive.org/download/{quote(ident, safe='')}/{quote(n)}", segundos(vs[n].get("length"))


def video_ext(xid):  # la ficha de un vídeo de PeerTube o de Internet Archive, con su licencia y el enlace a su página
    def get():
        if xid.startswith("pt~"):
            _, host, uuid = xid.split("~")
            if not host_publico(host):
                return {}
            d = leer_json(f"https://{host}/api/v1/videos/{uuid}")
            return {"id": xid, "title": d.get("name"), "description": d.get("description") or d.get("truncatedDescription") or "",
                    "channel": (d.get("channel") or {}).get("displayName") or (d.get("account") or {}).get("displayName"),
                    "view_count": d.get("views"), "like_count": d.get("likes"), "duration": d.get("duration"), "tags": d.get("tags") or [],
                    "upload_date": (d.get("publishedAt") or "")[:10].replace("-", ""), "licencia": "" if (d.get("licence") or {}).get("label") in (None, "", "Unknown") else d["licence"]["label"],  # sin licencia indicada, no se inventa
                    "url": f"https://{host}/videos/watch/{uuid}", "embed": f"https://{host}/videos/embed/{uuid}"}
        i = xid[3:]
        todo = leer_json(f"https://archive.org/metadata/{quote(i)}")
        d = todo.get("metadata") or {}
        uno = mp4_unico(i, todo.get("files") or [])
        propio = {"mp4": uno[0], **({"duration": uno[1]} if uno[1] else {})} if uno else {}  # para el <video> de Brota, que sí cuenta el tiempo
        txt = lambda x: ", ".join(map(str, x)) if isinstance(x, list) else str(x or "")
        return {**propio, "id": xid, "title": txt(d.get("title")) or i, "description": re.sub(r"\s+\n", "\n", re.sub(r"<[^>]+>", " ", txt(d.get("description")))).strip(),
                "channel": txt(d.get("creator")) or "Internet Archive", "upload_date": re.sub(r"\D", "", txt(d.get("date")))[:8],
                "tags": [t for t in txt(d.get("subject")).replace(";", ",").split(",") if t.strip()][:8], "licencia": txt(d.get("licenseurl")),
                "url": f"https://archive.org/details/{i}", "embed": f"https://archive.org/embed/{i}"}
    try:
        return cached(("vx", xid), get)
    except Exception:
        registrar("video de Brota")
        return {}


# --- yt-dlp al día sin pelear con YouTube: su comunidad sigue los cambios de YouTube y Brota se baja la versión nueva ---
YTD = {"nueva": ""}
_ver = lambda v: tuple(int(x) for x in re.findall(r"\d+", v or "0"))


def ytdlp_version():
    try:
        return yt_dlp.version.__version__
    except Exception:
        registrar("version de yt-dlp")
        return ""


def ytd_info():
    return {"version": ytdlp_version(), "auto": not _ytdlp_apagado(cfg()), "fija": YTDLP_FIJA, "nueva": YTD["nueva"], "bajada": bool(YT_EXTRA)}


def bajar_ytdlp():
    """Si la persona lo ha permitido en Ajustes y la yt-dlp que usa Brota es más vieja que la fijada (YTDLP_FIJA), baja esa versión
    y yt-dlp-ejs a la carpeta de datos (comprobando su huella SHA-256). Entra la próxima vez que se abra Brota; si no arrancara, Brota vuelve sola a la que trae."""
    ultima = YTDLP_FIJA
    if yt_dlp is None or _ytdlp_apagado(cfg()) or _ver(ultima) <= _ver(ytdlp_version()) or os.path.isdir(os.path.join(YTDIR, ultima)):
        return  # sin permiso, o ya está: ni siquiera se llama a internet
    tmp = os.path.join(YTDIR, ultima + ".tmp")
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    try:
        for pkg, ver in (("yt-dlp", YTDLP_FIJA), ("yt-dlp-ejs", EJS_FIJA)):
            whl = next(f for f in leer_json(f"https://pypi.org/pypi/{pkg}/{ver}/json")["urls"] if f["packagetype"] == "bdist_wheel" and f["filename"].endswith("-py3-none-any.whl"))
            tope = 60 << 20
            with urlopen(Request(whl["url"], headers={"User-Agent": "Brota"}), timeout=120) as r:
                data = r.read(tope + 1)
            if len(data) > tope:  # antes se cortaba sin avisar y la huella fallaba con un mensaje que no explicaba nada
                raise ValueError(f"{pkg} pesa más de lo esperado: no se instala")
            if hashlib.sha256(data).hexdigest() != whl["digests"]["sha256"]:
                raise ValueError(f"La huella de {pkg} no coincide: no se instala")
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                z.extractall(tmp)  # zipfile no deja escribir fuera de la carpeta (quita «..» y rutas absolutas)
    except BaseException:
        shutil.rmtree(tmp, ignore_errors=True)  # un intento a medias no se queda en el disco
        raise
    os.replace(tmp, os.path.join(YTDIR, ultima))
    with open(os.path.join(YTDIR, "actual.txt"), "w", encoding="utf-8") as f:
        f.write(ultima)
    for d in os.listdir(YTDIR):  # fuera las viejas, menos la que está en uso ahora mismo
        if d not in (ultima, os.path.basename(YT_EXTRA), "actual.txt"):
            shutil.rmtree(os.path.join(YTDIR, d), ignore_errors=True)
    YTD["nueva"] = ultima


def bajar_callado():
    try:
        bajar_ytdlp()
    except Exception:
        registrar("bajar yt-dlp")
        pass  # sin red o PyPI caído: se prueba mañana


def actualizar_ytdlp():  # una vez al día
    while True:
        bajar_callado()
        time.sleep(86400)


# --- Actualizar Brota (T22): solo con el botón de Ajustes y solo desde este ordenador. Nada se baja ni se instala sin pulsarlo ---
# Seguridad: HTTPS solo a GitHub (también en cada redirección), el cliente nunca manda URL ni nombre de archivo (el archivo sale de
# una lista cerrada y de la API de la versión), el sha256 que publica GitHub se comprueba al bajar y otra vez justo antes de instalar.
REPO = "tradingiaclaude-pixel/brota"
ACT_API = f"https://api.github.com/repos/{REPO}/releases/latest"
ACT_BAJADAS = f"https://github.com/{REPO}/releases/download/"
ACT_HOSTS = ("github.com", "api.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com")
ACT_ARCHIVOS = {"exe": "Brota.exe", "targz": "Brota-Linux.tar.gz", "deb": "Brota-Linux.deb",
                "apk": "Brota-Android.apk", "apk-x86": "Brota-Android-Tablet-Chromebook.apk"}  # lista cerrada
ACT_MAX, ACT_API_MAX = 200 << 20, 1 << 20  # una descarga no pasa de 200 MB; la respuesta de la API, de 1 MB
ACT_UA = {"User-Agent": "Brota-Updater/1", "Accept": "application/vnd.github+json"}  # sin nombre de equipo ni de persona
ANDROID_CLAVE_FIJA_DESDE = (3, 8, 0)  # primera versión con la APK firmada con la clave fija: las anteriores no se pueden actualizar encima
ANDROID = {}  # lo rellena la app de Android: {"instalar": función(ruta), "abi": "arm64-v8a"}
ACT = {"estado": "libre", "causa": "", "pct": 0}
ACT_LOCK, ACT_CACHE = threading.Lock(), {}


class ActError(Exception):  # causa corta y fija: el botón la traduce, nunca se enseña un texto del servidor
    pass


def act_url_ok(u):
    p = urlparse(u)
    return p.scheme == "https" and (p.hostname or "") in ACT_HOSTS and not p.username and p.port in (None, 443)


class _SoloGitHub(HTTPRedirectHandler):  # cada salto de la descarga se comprueba, no solo la primera dirección
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not act_url_ok(newurl):
            raise ActError("verificar")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


ACT_OPENER = build_opener(_SoloGitHub)


def act_version(s):  # «v3.7.4» o «3.7.4» → (3, 7, 4); cualquier otra cosa, None
    m = re.fullmatch(r"v?(\d{1,3})\.(\d{1,3})\.(\d{1,3})", s or "")
    return tuple(map(int, m.groups())) if m else None


def act_orden(v):  # para comparar: la serie nueva (v1.x.y, la app en Rust) va POR DELANTE de cualquier 3.x; las series 2.x y 3.x se ordenan entre sí
    return ((2 if v[0] == 1 else 1,) + v) if v else None


def act_tipo():
    """Qué archivo de la versión nueva toca a esta copia de Brota; None si hay que bajarla a mano (Mac, o Brota abierto desde el código)."""
    if ANDROID:
        return "apk-x86" if str(ANDROID.get("abi", "")).startswith("x86") else "apk"
    if not FROZEN:
        return None
    if sys.platform == "win32":
        return "exe"
    if sys.platform.startswith("linux"):
        return "deb" if os.path.realpath(sys.executable).startswith("/opt/brota/") else "targz"
    return None


def act_buscar(forzar=False):
    """Pregunta a GitHub por la última versión. Devuelve lo que hace falta para el botón; en un minuto no vuelve a preguntar."""
    ahora = time.time()
    if not forzar and ACT_CACHE.get("t", 0) > ahora - 60:
        return ACT_CACHE["r"]
    try:
        with ACT_OPENER.open(Request(ACT_API, headers=ACT_UA), timeout=15) as r:
            d = json.loads(r.read(ACT_API_MAX))
    except (OSError, ValueError, ActError):
        raise ActError("red")
    nueva = act_version(d.get("tag_name")) if isinstance(d, dict) and not d.get("draft") and not d.get("prerelease") else None
    if not nueva:
        raise ActError("red")
    actual = act_version(VERSION) or (0, 0, 0)  # una versión que no es «x.y.z» (copia de desarrollo) se trata como la más vieja
    tipo, hay = act_tipo(), act_orden(nueva) > act_orden(actual)  # solo se ofrece subir, nunca bajar a una versión vieja
    out = {"actual": VERSION, "ultima": ".".join(map(str, nueva)), "hay": hay, "enlace": f"https://github.com/{REPO}/releases/latest",
           "tipo": tipo or "manual", "reinstalar": False}
    if hay and tipo:
        a = next((x for x in d.get("assets") or [] if isinstance(x, dict) and x.get("name") == ACT_ARCHIVOS[tipo]), None)
        dg = str((a or {}).get("digest") or "")
        tam = (a or {}).get("size")
        if not a and act_orden(nueva)[0] == 2:  # la serie nueva (v1) no trae archivo para este sistema (Android, .deb): no se ofrece ni se da error
            out.update(hay=False, tipo="manual")
            ACT_CACHE.update(t=ahora, r=out)
            return out
        if not a or not re.fullmatch(r"sha256:[0-9a-f]{64}", dg) or not isinstance(tam, int) or not 0 < tam <= ACT_MAX:
            raise ActError("red")  # sin sha256 publicado no se instala nada
        out["_a"] = {"nombre": a["name"], "sha": dg[7:], "tam": tam, "url": f"{ACT_BAJADAS}v{out['ultima']}/{a['name']}"}
        out["reinstalar"] = tipo.startswith("apk") and act_orden(actual) < act_orden(ANDROID_CLAVE_FIJA_DESDE) <= act_orden(nueva)
    ACT_CACHE.update(t=ahora, r=out)
    return out


def act_publico(info):  # lo que se manda al navegador: sin la dirección ni el hash interno
    return {k: v for k, v in info.items() if not k.startswith("_")}


def act_sha(ruta):
    h = hashlib.sha256()
    with open(ruta, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def act_bajar(a, carpeta):
    """Baja el archivo a una carpeta nueva y privada, con tope de tamaño, y comprueba el sha256 que publica GitHub."""
    ruta, h, n = os.path.join(carpeta, a["nombre"]), hashlib.sha256(), 0
    try:
        with ACT_OPENER.open(Request(a["url"], headers=ACT_UA), timeout=30) as r, open(ruta, "wb") as f:
            while True:
                b = r.read(1 << 16)
                if not b:
                    break
                n += len(b)
                if n > a["tam"]:
                    raise ActError("verificar")
                h.update(b)
                f.write(b)
                ACT["pct"] = int(100 * n / a["tam"])
    except (OSError, ValueError):
        raise ActError("red")
    ACT.update(estado="comprobando", pct=100)
    if n != a["tam"] or h.hexdigest() != a["sha"]:
        raise ActError("verificar")
    return ruta


def act_salir():  # el programa nuevo ya está en marcha: este se cierra un momento después (la respuesta al navegador ya salió)
    time.sleep(1.5)
    os._exit(0)


def act_instalar(info, ruta, carpeta):
    a, tipo = info["_a"], info["tipo"]
    if act_sha(ruta) != a["sha"]:  # otra vez, justo antes de usarlo: nadie ha podido cambiarlo mientras tanto
        raise ActError("verificar")
    ACT["estado"] = "instalando"
    if tipo == "exe":  # el exe nuevo, al abrirse fuera de su carpeta, se instala solo encima del viejo y lo cierra (app.py)
        subprocess.Popen([ruta], cwd=carpeta, close_fds=True, creationflags=0x00000008 | 0x08000000)  # DETACHED_PROCESS | CREATE_NO_WINDOW
    elif tipo == "targz":
        import tarfile
        destino = os.path.realpath(sys.executable)
        try:
            with tarfile.open(ruta) as t:
                m = t.getmember("Brota")  # solo el programa, y solo con ese nombre exacto
                if not m.isfile() or m.size > ACT_MAX:
                    raise ActError("verificar")
                nuevo = destino + ".nuevo"
                with t.extractfile(m) as src, open(nuevo, "wb") as dst:
                    shutil.copyfileobj(src, dst)
            os.chmod(nuevo, 0o755)
            os.replace(nuevo, destino)  # Linux deja cambiar un programa en uso: el que corre sigue con el viejo hasta cerrarse
        except (OSError, KeyError, tarfile.TarError):
            raise ActError("instalar")  # carpeta sin permiso de escritura o archivo raro: se baja a mano
        subprocess.Popen([destino], start_new_session=True, close_fds=True)
    elif tipo == "deb":
        # root copia el .deb a su propia carpeta y comprueba el sha256 AHÍ: desde la carpeta del usuario podría cambiarse a mitad
        guion = ('set -e; d=$(mktemp -d /var/tmp/brota-act.XXXXXX); trap \'rm -rf "$d"\' EXIT; install -m 0600 "$1" "$d/b.deb"; '
                 'echo "$2  $d/b.deb" | sha256sum -c --status; apt-get install -y "$d/b.deb"')
        if shutil.which("pkexec") and shutil.which("apt-get"):
            if subprocess.run(["pkexec", "/bin/sh", "-c", guion, "sh", ruta, a["sha"]], timeout=900).returncode != 0:
                raise ActError("instalar")
            subprocess.Popen(["/opt/brota/Brota"], start_new_session=True, close_fds=True)
        elif shutil.which("xdg-open"):  # sin pkexec: se abre el instalador de programas del sistema
            subprocess.Popen(["xdg-open", ruta], start_new_session=True, close_fds=True)
            ACT.update(estado="listo", causa="abierto")
            return
        else:
            raise ActError("instalar")
    elif tipo.startswith("apk"):
        if ANDROID["instalar"](ruta) == "permiso":  # Android pide una vez «permitir instalar apps de esta fuente»
            raise ActError("permiso_android")
        ACT.update(estado="listo", causa="android")
        return
    ACT.update(estado="listo", causa="")
    if tipo in ("exe", "targz", "deb"):
        threading.Thread(target=act_salir, daemon=True).start()


def act_trabajo():
    carpeta = None
    try:
        info = act_buscar(True)
        if not info["hay"] or info["tipo"] == "manual" or info["reinstalar"]:
            raise ActError("no_hay")
        carpeta = tempfile.mkdtemp(prefix="brota-act-")  # nombre al azar y solo del usuario
        ACT.update(estado="bajando", causa="", pct=0)
        ruta = act_bajar(info["_a"], carpeta)
        act_instalar(info, ruta, carpeta)
    except ActError as e:
        ACT.update(estado="error", causa=str(e))
    except Exception:
        registrar("actualizacion")
        ACT.update(estado="error", causa="otro")
    finally:
        if carpeta and ACT["estado"] != "listo":
            shutil.rmtree(carpeta, ignore_errors=True)
        ACT_LOCK.release()


def act_empezar():
    if not ACT_LOCK.acquire(blocking=False):  # dos clics a la vez no lanzan dos descargas
        return dict(ACT)
    ACT.update(estado="bajando", causa="", pct=0)
    threading.Thread(target=act_trabajo, daemon=True).start()
    return dict(ACT)


def act_limpiar():  # carpetas de actualizaciones anteriores que se quedaron en el temporal
    base = tempfile.gettempdir()
    for n in os.listdir(base) if os.path.isdir(base) else []:
        p = os.path.join(base, n)
        if n.startswith("brota-act-") and os.path.isdir(p) and time.time() - os.path.getmtime(p) > 86400:
            shutil.rmtree(p, ignore_errors=True)


# --- Otros Brota: los canales que su dueño marca como públicos se pueden seguir desde otro Brota de la red ---
FEDURL = re.compile(r"^https?://[\w.-]{1,100}(:\d{2,5})?/?$")


def canales_federados():
    db = jload("canales_brota.json", {})
    campos = ("id", "archivo", "title", "desc", "poster", "dur", "t", "vistas")
    return {"canales": [{"id": k, "name": ch["name"], "desc": ch.get("desc", ""),
                         "videos": [{c: v.get(c) for c in campos} for v in sorted(ch.get("videos", []), key=lambda v: -v["t"]) if v.get("estado", "listo") == "listo"][:60]}
                        for k, ch in db.items() if ch.get("publico")]}


def archivo_publico(name):  # un vídeo o una miniatura de un canal público: se puede ver sin perfil en este Brota
    return any(name in (v.get("archivo"), v.get("poster")) for ch in jload("canales_brota.json", {}).values() if ch.get("publico")
               for v in ch.get("videos", []) if v.get("estado", "listo") == "listo")


IMGDIR = os.path.join(HOME, ".cache-img")
IMGHOST = re.compile(r"^https://(yt3\.googleusercontent\.com|yt3\.ggpht\.com|i\.ytimg\.com)/")


def es_admin(u):  # «admins» tiene que ser una lista: con una cadena, «"" in "yo@…"» haría administrador a cualquier perfil sin correo
    admins = cfg().get("admins", [])
    return bool(u and u.get("email") and isinstance(admins, list) and u["email"] in admins)


def image(u, guardar=True):
    """Fotos de canales y comentarios: se descargan una vez y se guardan en disco (Google limita las peticiones repetidas).
    guardar=False para invitados sin perfil: las ven, pero no pueden llenar el disco con URLs inventadas."""
    path = os.path.join(IMGDIR, hashlib.sha1(u.encode()).hexdigest())
    if not os.path.exists(path):
        data = urlopen(Request(u, headers={"User-Agent": "Mozilla/5.0"}), timeout=10).read(3 << 20)
        if not guardar:
            return data
        os.makedirs(IMGDIR, exist_ok=True)
        with open(path, "wb") as f:
            f.write(data)
    with open(path, "rb") as f:
        return f.read()


GUEST_SEM = threading.BoundedSemaphore(6)  # búsquedas y fichas que invitados piden a YouTube a la vez; el resto espera un poco o recibe «ocupado»
GUEST_HITS = {}  # dirección del invitado → cuándo pidió lo caro (último minuto)
GUEST_LOCK = threading.Lock()  # los hilos del servidor comparten GUEST_HITS: sin candado, dos peticiones a la vez podían colarse


def guest_cupo(ip, tope):  # un invitado no puede tirar de YouTube sin freno desde el Brota de otra persona
    with GUEST_LOCK:
        return _cupo(ip, tope)


def _cupo(ip, tope):
    ahora = time.time()
    h = [t for t in GUEST_HITS.get(ip, []) if ahora - t < 60]
    if len(h) >= tope:
        GUEST_HITS[ip] = h
        return False
    GUEST_HITS[ip] = h + [ahora]
    if len(GUEST_HITS) > 2000:  # no crece sin fin
        for k in [k for k, v in GUEST_HITS.items() if not v or ahora - v[-1] >= 60]:
            del GUEST_HITS[k]
    return True


class Handler(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".woff2": "font/woff2"}  # la letra Inter, servida por Brota
    timeout = 60  # una conexión que no manda nada en un minuto se cierra: los clientes lentos no retienen hilos para siempre

    def setup(self):
        super().setup()
        self.wfile = Salida(self.wfile)

    def handle(self):
        try:
            super().handle()
        except ClienteSeFue:
            pass  # ya no hay a quién contestar

    def idioma(self):  # el de la app: index.html lo deja en una cookie, así llega con cada petición
        m = re.search(r"(?:^|;\s*)brota_idioma=([\w-]+)", self.headers.get("Cookie", ""))
        return idioma_yt(m and m[1])

    def do_GET(self):
        ruta = urlparse(self.path).path
        if ruta in ("/api/search", "/api/video", "/api/stream", "/api/feed") and self.guest():  # lo que va a YouTube: tope por invitado y por Brota
            if not guest_cupo(self.client_address[0], 300 if ruta == "/api/stream" else 40):
                return self.send_error(429)
            if ruta != "/api/stream":
                if not GUEST_SEM.acquire(timeout=15):
                    return self.send_error(503)
                try:
                    return self.get_()
                finally:
                    GUEST_SEM.release()
        return self.get_()

    def get_(self):
        url = urlparse(self.path)
        qs = {k: v[0] for k, v in parse_qs(url.query).items()}
        vid, cid = qs.get("id", ""), qs.get("id", "")
        if url.path.startswith("/api/") and not self.host_ok():
            return self.send_error(403)
        try:
            if url.path == "/api/search":
                return self.json(buscar(qs.get("q", "")[:200], min(int(qs.get("n", 20)), 50), qs.get("sort", ""), qs.get("f", "yt").split(","), self.idioma(), *([True] if qs.get("luego") else [])))
            if url.path == "/api/titulos":  # los títulos traducidos que faltaban; no pide nada a YouTube
                return self.json(titulos_listos(self.idioma(), [i for i in qs.get("ids", "").split(",") if VID.match(i)][:200]))
            if url.path == "/api/federado":  # los canales que su dueño comparte con otros Brota; sin perfil, solo lo público
                return self.json(canales_federados())
            if url.path == "/api/fed":  # los canales públicos de otro Brota que sigues: lo pide tu Brota, no tu navegador
                base = qs.get("u", "")
                if self.guest() or not self.same_site() or not FEDURL.match(base):  # una web ajena no puede usar tu Brota para mirar otras direcciones
                    return self.send_error(403 if self.guest() or not self.same_site() else 400)
                return self.json(cached(("fed", base), lambda: leer_json(base.rstrip("/") + "/api/federado", 1 << 20, 6)))
            if url.path == "/api/registro":  # tu registro de errores, para descargarlo desde «Tus datos»: solo en este equipo
                if self.guest() or not self.same_site():
                    return self.send_error(403)
                texto = b"".join(open(f, "rb").read() for f in (LOG + ".1", LOG) if os.path.isfile(f))
                self.send_response(200)
                self.send_header("Content-Type", "text/plain; charset=utf-8")
                self.send_header("Content-Disposition", 'attachment; filename="brota.log"')
                self.send_header("Content-Length", str(len(texto)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                return self.wfile.write(texto)
            if url.path == "/api/state":  # un invitado (otro dispositivo o la web) sin cuenta no ve los datos de nadie
                u = self.me()
                u = u if u and not u.get("anon") else None  # un perfil de solo nombre es para los mensajes: tus gustos siguen donde estaban
                return self.json(load_state(u) if u or not self.guest() else dict(EMPTY))
            if url.path == "/api/copias":
                return self.copias()
            if url.path == "/api/config":  # qué necesita saber la página: el botón de Google, quién eres, si administras y si eres invitado
                u = self.me()
                return self.json({"google": cfg().get("google_client_id", ""), "me": u, "admin": es_admin(u),
                                  "guest": self.guest(), "ffmpeg": bool(FFMPEG), "version": VERSION, "registro": not self.guest(), "ytdlp": None if self.guest() else ytd_info(), "nota": None if self.guest() else {"ruta": NOTA, "carpeta": os.path.isdir(os.path.dirname(NOTA))}, "red": "" if self.guest() else (f"http://{lan_ip()}:{RED_PORT}/" if "httpd" in LAN else "")})
            if url.path == "/api/admin":  # el panel de administración, solo para los correos de config.json → admins
                u = self.me()
                if not es_admin(u):
                    return self.send_error(403)
                auditar("admin", usuario=u["sub"], ip=self.client_address[0], accion="ver_panel")  # el panel enseña cuentas: queda apuntado quién lo abre
                users = jload("usuarios.json", {})
                return self.json({"users": sorted(users.values(), key=lambda x: -x.get("t", 0)), "espera": jload("espera.json", []),
                                  "en_linea": sum(1 for t in list(SEEN.values()) if time.time() - t < 300)})
            if url.path == "/api/chat":
                return self.chat_get(qs)
            if url.path == "/api/comunidad":
                return self.comunidad(None, qs.get("id"))
            if url.path == "/api/canalb":
                return self.canalb(None, qs.get("id"))
            if url.path == "/api/subida":  # cómo va la conversión de un vídeo subido
                return self.json(SUBIDAS.get(qs.get("id", ""), {}) if self.me() else {})
            if url.path == "/api/bvideo":  # los vídeos de los canales de Brota, por trozos: así se puede avanzar y retroceder
                return self.bvideo(qs.get("id", ""))
            if url.path == "/api/muro":
                return self.muro(None)
            if url.path == "/api/media":  # fotos y notas de voz de los mensajes: solo para quien tiene perfil en este Brota
                name = qs.get("id", "")
                if not MEDIA.match(name) or not (self.me() or archivo_publico(name)) or not os.path.isfile(os.path.join(HOME, "media", name)):
                    return self.send_error(404)
                with open(os.path.join(HOME, "media", name), "rb") as f:
                    body = f.read()
                self.send_response(200)
                self.send_header("Content-Type", {"jpg": "image/jpeg", "png": "image/png", "webp": "image/webp", "webm": "audio/webm", "ogg": "audio/ogg", "m4a": "audio/mp4", "bin": "application/octet-stream"}[name.rsplit(".", 1)[1]])
                self.send_header("Content-Length", len(body)); self.end_headers(); self.wfile.write(body)
                return
            if url.path == "/api/img":
                u = qs.get("u", "")
                if not IMGHOST.match(u):
                    return self.send_error(400)
                body = image(u, guardar=not self.guest() or bool(self.me()))
                self.send_response(200); self.send_header("Content-Type", "image/jpeg")
                self.send_header("Content-Length", len(body)); self.send_header("Cache-Control", "max-age=604800")
                self.end_headers(); self.wfile.write(body)
                return
            if url.path == "/api/sponsor":
                return self.json(sponsor(vid)) if VID.match(vid) else self.send_error(400)
            if url.path == "/api/suggest":
                return self.json(suggest(qs.get("q", "")[:100], self.idioma()))
            if url.path == "/api/video":
                if XID.match(vid):
                    return self.json(video_ext(vid))
                return self.json(video(vid, qs.get("h") if qs.get("h") in ("1440", "2160") else "1080")) if VID.match(vid) else self.send_error(400)
            if url.path == "/api/comments":
                if XID.match(vid):
                    return self.json([])  # los comentarios de PeerTube y de Internet Archive se ven en su página
                return self.json(comments(vid)) if VID.match(vid) else self.send_error(400)
            if url.path == "/api/canal":  # analizar un canal entero: empezar (solo en este ordenador), ver cómo va, el resumen y buscar
                cid = qs.get("id", "")
                if not CANAL.match(cid):
                    return self.send_error(400)
                if (qs.get("empezar") or qs.get("repos")) and not self.same_site():
                    return self.send_error(403)  # otra web no puede lanzar análisis contra YouTube desde tu navegador
                if qs.get("empezar") and not self.guest():
                    with JOBS_LOCK:  # dos clics a la vez no lanzan dos análisis del mismo canal
                        libre = not JOBS.get(cid, {}).get("activo")
                        if libre:
                            JOBS[cid] = {"activo": True, "hechos": 0, "total": 0}
                    if libre:
                        tanda = min(TANDA, max(1, int(qs.get("max") or TANDA))) if str(qs.get("max") or "1").isdigit() else TANDA  # «&max=20»: solo los 20 últimos pendientes
                        threading.Thread(target=analizar, args=(cid, tanda), daemon=True).start()
                if qs.get("repos") and not self.guest():
                    repos_info(cid)  # la explicación de sus repositorios, para el prompt para Claude
                if qs.get("q"):
                    return self.json(canal_buscar(cid, qs["q"]))
                if qs.get("curso"):
                    return self.json(canal_curso(cid))
                return self.json({**JOBS.get(cid, {"activo": False}), **canal_resumen(cid)})
            if url.path == "/api/feed":
                if not ID_UC.match(cid):
                    return self.send_error(400)
                return self.json(feed(cid))
            if url.path == "/api/channel":
                tab = qs.get("tab", "videos")
                if not CHAN.match(cid) or tab not in ("videos", "shorts", "streams"):
                    return self.send_error(400)
                d = channel(cid, tab, min(int(qs.get("n", 30)), 60), self.idioma(), *([True] if qs.get("luego") else []))
                if not d.get("name") and not d.get("videos") and cid.startswith("UC") and canal_no_existe(cid):
                    return self.send_error(404)  # solo con el 404 de YouTube: sin conexión no se dice que el canal ya no existe
                return self.json(d)
            if url.path == "/api/stream":  # reproductor propio: vídeo directo, nunca hay anuncios
                if not VID.match(vid):
                    return self.send_error(400)
                part, t = qs.get("part"), time.time()
                if part in ("v", "a"):  # alta calidad: YouTube da imagen y sonido por separado y el navegador los junta
                    h = qs.get("h") if qs.get("h") in ("1440", "2160") else "1080"  # más de 1080p solo en AV1, si la gráfica lo decodifica (NVIDIA RTX 30/40)
                    fmts = extraer(vid, h).get("requested_formats") or []  # la misma extracción que la ficha: si ya la pidió (o se precargó), no se vuelve a YouTube
                    src = [f["url"] for f in fmts if f.get("url")]
                    if len(src) < 2:  # sin imagen y sonido separados: el reproductor pasa solo a la calidad normal
                        return self.send_error(404)
                    # YouTube no sirve el enlace hasta unos segundos después (available_at): antes da 403
                    time.sleep(min(10, max(0, max(f.get("available_at") or 0 for f in fmts) - time.time())))
                    self.chunk(src[part == "a"], "video/mp4" if part == "v" else "audio/mp4")
                    if part == "v" and (self.headers.get("Range") or "bytes=0-").startswith("bytes=0-"):
                        fase("primer_byte", t)
                    return
                else:
                    src = []
                    if qs.get("h"):  # el reproductor llega aquí tras fallar la alta calidad: la extracción ya está hecha, no se vuelve a pedir a YouTube
                        try:
                            d = extraer(vid, qs.get("h") if qs.get("h") in ("1440", "2160") else "1080")
                            if not d.get("requested_formats") and d.get("url") and "m3u8" not in d["url"] and d.get("protocol", "https").startswith("http"):
                                time.sleep(min(10, max(0, (d.get("available_at") or 0) - time.time())))
                                src = [d["url"]]
                        except Exception:
                            registrar("calidad de un video")
                            pass
                    if not src:
                        src = ytdlp("-f", "18/b[ext=mp4]/b", "-g", f"https://www.youtube.com/watch?v={vid}").strip().splitlines()
                if not src:
                    return self.send_error(404)
                self.send_response(302); self.send_header("Location", src[0]); self.end_headers()
                return
        except Exception as e:
            registrar("peticion GET")
            return self.json({"error": str(e) if not self.guest() else "Algo ha fallado. Prueba otra vez."}, 500)  # a un invitado, sin rutas ni detalles del equipo
        if url.path not in STATIC:
            return self.send_error(404)
        if url.path in ("/", "/index.html"):
            return self.pagina()
        return super().do_GET()

    def do_HEAD(self):
        path = urlparse(self.path).path
        if path not in STATIC:
            return self.send_error(404)
        if path in ("/", "/index.html"):
            return self.pagina(False)
        return super().do_HEAD()

    def pagina(self, cuerpo=True):
        """index.html (800 KB): con ETag, así el navegador no la vuelve a bajar si no ha cambiado (304), y comprimida en gzip si la acepta."""
        pg = pagina_index()
        if not pg:
            return self.send_error(404)
        crudo, gz, etag = pg
        if self.headers.get("If-None-Match") == etag:
            self.send_response(304); self.send_header("ETag", etag); self.end_headers()
            return
        usar = "gzip" in (self.headers.get("Accept-Encoding") or "").lower()
        datos = gz if usar else crudo
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8"); self.send_header("ETag", etag); self.send_header("Vary", "Accept-Encoding")
        if usar:
            self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Length", len(datos)); self.end_headers()
        if cuerpo:
            self.wfile.write(datos)

    def host_ok(self):  # contra el «DNS rebinding»: solo se contesta a quien llama a Brota por su nombre
        h, port = (self.headers.get("Host") or "").lower(), self.server.server_address[1]
        return h in (f"localhost:{port}", f"127.0.0.1:{port}", f"[::1]:{port}") or h == f"{lan_ip()}:{port}" or h in cfg().get("hosts", [])

    def same_site(self):  # los navegadores marcan de dónde viene la petición; las herramientas locales no mandan la cabecera
        return self.headers.get("Sec-Fetch-Site", "none") in ("same-origin", "none")

    def guest(self):  # invitado = cualquiera que no esté en este ordenador (o la web pública); sin cuenta, sus gustos viven en su navegador
        return cfg().get("web") or self.client_address[0] not in ("127.0.0.1", "::1")

    def token(self):
        m = re.search(r"(?:^|;\s*)brota=([\w-]{20,})", self.headers.get("Cookie", ""))
        return m[1] if m else ""

    def me(self):  # quién eres en Brota (con Google o solo con tu nombre), o None en el Brota de un solo usuario sin perfil
        sub = jload("sesiones.json", {}).get(hashlib.sha256(self.token().encode()).hexdigest()) if self.token() else None
        u = jload("usuarios.json", {}).get(sub) if sub else None  # ponytail: se leen los JSON en cada petición; basta para cientos de personas
        if u:
            SEEN[u["sub"]] = time.time()  # para «en línea»
        return u

    def session(self, sub):  # sesión que dura un año y sobrevive a reinicios; en disco solo va el resumen del token, nunca el token
        tok = secrets.token_urlsafe(32)
        with DB_LOCK:
            ss = jload("sesiones.json", {})
            ss[hashlib.sha256(tok.encode()).hexdigest()] = sub
            jsave("sesiones.json", ss)
        try:  # si la auditoría falla (disco lleno, línea dañada), la sesión ya está guardada y la cookie tiene que llegar
            auditar("sesion_inicio", usuario=sub, ip=self.client_address[0])
        except Exception:
            registrar("inicio de sesion")
            pass
        return f"brota={tok}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000" + ("; Secure" if cfg().get("web") else "")  # en la web pública (HTTPS), solo por HTTPS

    def do_POST(self):
        path = urlparse(self.path).path
        if not self.host_ok():
            return self.send_error(403)
        if (self.headers.get("Content-Type") or "").split(";")[0].strip().lower() != "application/json":
            return self.send_error(415)  # obliga al navegador a preguntar antes (preflight): otra web no puede escribir aquí
        try:
            n = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            n = -1
        if not 0 <= n <= 4 << 20:  # con -1, read() leería sin límite hasta que el otro cierre
            return self.send_error(413)
        try:
            s = json.loads(self.rfile.read(n) or "{}")
        except ValueError:
            return self.send_error(400)
        if not isinstance(s, dict):
            return self.send_error(400)
        try:
            if path == "/api/fase":  # la página dice cuánto ha tardado en verse el vídeo
                if self.guest() or not self.same_site():
                    return self.send_error(403)
                ms = s.get("ms")
                if type(ms) is not int or not 0 <= ms <= 600_000:
                    return self.send_error(400)
                fase("reproduccion", ms=ms, nota=" (ventana oculta)" if s.get("oculta") is True else "")
                return self.json({"ok": True})
            if path == "/api/copias":
                return self.copias(s)
            if path == "/api/registro/borrar":
                if self.guest() or not self.same_site():
                    return self.send_error(403)
                with _LOG_CANDADO:
                    for f in (LOG + ".1", LOG):
                        if os.path.isfile(f):
                            os.remove(f)
                    _LOG_ULTIMO.clear()
                return self.json({"ok": True})
            if path == "/api/login":  # «Iniciar sesión con Google»: Google firma quién eres y aquí se comprueba
                try:
                    u = google_user(str(s.get("credential", "")))
                except (ValueError, HTTPError) as e:  # Google contesta 400 a un token falso: también es un acceso fallido
                    auditar("login_fallido", ip=self.client_address[0])
                    raise ValueError("token de Google no válido") from e
                with DB_LOCK:
                    users = jload("usuarios.json", {})
                    users[u["sub"]] = {**users.get(u["sub"], {"desde": int(time.time() * 1000)}), **u, "t": int(time.time() * 1000)}
                    jsave("usuarios.json", users)
                return self.json({"me": u, "admin": es_admin(u)}, cookie=self.session(u["sub"]))
            if path == "/api/perfil":  # sin cuenta ni contraseña: solo tu nombre (y cambiarlo cuando quieras)
                if "foto" in s:  # foto de perfil: se comprueba que es una foto de verdad, como las de los mensajes; vacía la quita
                    u = self.me()
                    if not u:
                        raise ValueError("Elige antes tu nombre")
                    pic = "/api/media?id=" + self.save_media(s["foto"], "img") if s["foto"] else ""
                    with DB_LOCK:
                        users = jload("usuarios.json", {})
                        vieja = users[u["sub"]].get("picture", "")
                        users[u["sub"]]["picture"] = pic
                        jsave("usuarios.json", users)
                    vieja = vieja.rsplit("id=", 1)[-1]
                    if MEDIA.match(vieja) and os.path.isfile(os.path.join(HOME, "media", vieja)):
                        os.remove(os.path.join(HOME, "media", vieja))  # la foto anterior no se queda ocupando disco
                    return self.json({"me": users[u["sub"]]})
                if isinstance(s.get("clave"), dict):  # la clave pública de este dispositivo para el cifrado de extremo a extremo (la privada no sale de él)
                    u, k = self.me(), s["clave"]
                    if not u:
                        raise ValueError("Elige antes tu nombre")
                    if not (DEV.match(str(k.get("id", ""))) and CLAVE_PUB.match(str(k.get("x", ""))) and CLAVE_PUB.match(str(k.get("y", "")))):
                        raise ValueError("Esa clave no vale")
                    with DB_LOCK:
                        users = jload("usuarios.json", {})
                        cl = users[u["sub"]].setdefault("claves", {})
                        cl[k["id"]] = {"x": k["x"], "y": k["y"], "t": int(time.time() * 1000)}
                        users[u["sub"]]["claves"] = dict(sorted(cl.items(), key=lambda kv: -kv[1]["t"])[:8])  # ponytail: 8 dispositivos por persona
                        jsave("usuarios.json", users)
                    return self.json({"me": users[u["sub"]]})
                if isinstance(s.get("mensajes"), dict):  # mensajes sin presión: horas de entrega, «en línea» y vistos (apagados de fábrica)
                    u, m = self.me(), s["mensajes"]
                    if not u:
                        raise ValueError("Elige antes tu nombre")
                    lotes = sorted({h for h in m.get("lotes") or [] if isinstance(h, int) and 0 <= h <= 23})[:6]
                    with DB_LOCK:
                        users = jload("usuarios.json", {})
                        users[u["sub"]].update(lotes=lotes, presencia=m.get("presencia") is True, vistos=m.get("vistos") is True)
                        jsave("usuarios.json", users)
                    return self.json({"me": users[u["sub"]]})
                if "nota" in s:  # nota de 24 horas: una frase que tus amigos ven junto a tu nombre; vacía la quita
                    u = self.me()
                    if not u:
                        raise ValueError("Elige antes tu nombre")
                    nota = re.sub(r"\s+", " ", str(s["nota"])).strip()[:60]
                    with DB_LOCK:
                        users = jload("usuarios.json", {})
                        users[u["sub"]]["nota"] = {"x": nota, "t": int(time.time() * 1000)} if nota else None
                        jsave("usuarios.json", users)
                    return self.json({"me": users[u["sub"]]})
                name = re.sub(r"\s+", " ", str(s.get("name", ""))).strip()[:40]
                if not name:
                    raise ValueError("Escribe tu nombre")
                u, now = self.me(), int(time.time() * 1000)
                if not u:  # como mucho 20 perfiles nuevos por dirección y hora: un script no puede crear miles
                    ip = self.client_address[0]
                    NUEVOS[ip] = [t for t in NUEVOS.get(ip, []) if now - t < 36e5] + [now]
                    if len(NUEVOS[ip]) > 20:
                        raise ValueError("Demasiados perfiles nuevos desde este dispositivo. Prueba dentro de un rato.")
                with DB_LOCK:
                    users = jload("usuarios.json", {})
                    # Al pasar tus datos a otro ordenador o navegador no hay cookie. Solo en este equipo, si un perfil (no de un
                    # invitado) se llama así, se pregunta si es el tuyo: nunca se entra en él sin que lo confirmes.
                    mios = [] if u or self.guest() else [v for v in users.values() if v.get("anon") and not v.get("invitado") and v.get("name", "").casefold() == name.casefold()]
                    if len(mios) == 1 and not isinstance(s.get("mio"), bool):
                        return self.json({"existe": True})  # sin sesión ni datos del perfil
                    if u or (len(mios) == 1 and s["mio"]):
                        users[(u or (u := mios[0]))["sub"]]["name"] = name
                    else:
                        u = {"sub": "b-" + secrets.token_hex(8), "name": name, "email": "", "picture": "", "anon": True, "desde": now}
                        if self.guest():
                            u["invitado"] = True  # creado desde fuera de este equipo: aquí nunca se ofrece como tuyo
                        users[u["sub"]] = u
                    users[u["sub"]]["t"] = now
                    jsave("usuarios.json", users)
                SEEN[u["sub"]] = time.time()
                return self.json({"me": users[u["sub"]]}, cookie=None if self.token() and self.me() else self.session(u["sub"]))
            if path == "/api/logout":
                u = self.me()
                with DB_LOCK:
                    ss = jload("sesiones.json", {})
                    ss.pop(hashlib.sha256(self.token().encode()).hexdigest(), None)
                    jsave("sesiones.json", ss)
                if u:
                    auditar("sesion_fin", usuario=u["sub"], ip=self.client_address[0])
                return self.json({"ok": True}, cookie="brota=; Path=/; Max-Age=0")
            if path == "/api/espera":  # lista de espera de la web: solo nombre, correo y fecha, con el sí de la persona
                u = google_user(str(s.get("credential", "")))
                with DB_LOCK:
                    l = jload("espera.json", [])
                    nuevo = all(x["email"] != u["email"] for x in l)
                    if nuevo:
                        l.append({"email": u["email"], "name": u["name"], "t": int(time.time() * 1000), "plus": bool(s.get("plus"))})
                        jsave("espera.json", l)
                return self.json({"ok": True, "nuevo": nuevo, "name": u["name"], "puesto": next(i for i, x in enumerate(l) if x["email"] == u["email"]) + 1})
            if path in ("/api/comunidad", "/api/chat", "/api/muro") and self.guest() and not guest_cupo("w:" + self.client_address[0], 60):  # escribir tiene tope: nadie llena el disco de otro
                return self.json({"error": "Vas muy deprisa. Espera un minuto."}, 429)
            if path == "/api/comunidad":
                return self.comunidad(s)
            if path == "/api/canalb":
                return self.canalb(s)
            if path == "/api/chat":
                return self.chat_post(s)
            if path == "/api/algoritmo":  # firmar tu algoritmo para mandarlo, o comprobar que uno que te llega no se ha tocado
                u = self.me()
                if not u and self.guest():
                    return self.send_error(401)
                if isinstance(s.get("firmar"), dict):
                    alg = algoritmo(s["firmar"], u["name"] if u else "El dueño de este Brota")  # el nombre lo pone el servidor: nadie firma por otro
                    return self.json({"alg": alg, "sig": firma(alg)})
                ok = isinstance(s.get("comprobar"), dict) and hmac.compare_digest(firma(s["comprobar"]), str(s.get("sig", "")))
                return self.json({"ok": ok})
            if path == "/api/muro":
                return self.muro(s)
            if path == "/api/red":  # abrir o cerrar Brota a tu red: solo desde este ordenador
                if self.guest():
                    return self.send_error(403)
                with DB_LOCK:
                    jsave("config.json", {**cfg(), "red": bool(s.get("on"))})
                return self.json({"red": lan(bool(s.get("on")))})
            if path == "/api/actualizar":  # «Buscar actualizaciones»: solo el dueño, desde este ordenador y llamando a Brota por su nombre de siempre
                h, puerto = (self.headers.get("Host") or "").lower(), self.server.server_address[1]
                if self.guest() or not self.same_site() or h not in (f"localhost:{puerto}", f"127.0.0.1:{puerto}", f"[::1]:{puerto}"):
                    return self.send_error(403)  # ni por la red, ni con la dirección de este ordenador en la red, ni desde otra web
                accion = s.get("accion")
                if accion == "buscar":
                    try:
                        return self.json(act_publico(act_buscar()))
                    except ActError as e:
                        return self.json({"error": str(e)})
                if accion == "instalar":
                    return self.json(act_empezar())
                if accion == "estado":
                    return self.json(dict(ACT))
                return self.send_error(400)
            if path == "/api/importar-subs":  # subscriptions.csv de Google Takeout: solo desde este ordenador, sin llamar a Google
                if self.guest():
                    return self.send_error(403)
                return self.importar_subs(s)
            if path == "/api/ytdlp":  # tener yt-dlp al día sola, o quedarse con la que trae Brota: solo desde este ordenador
                if self.guest():
                    return self.send_error(403)
                with DB_LOCK:
                    jsave("config.json", {**cfg(), "ytdlp_ok": bool(s.get("auto"))})
                if s.get("auto"):
                    threading.Thread(target=bajar_callado, daemon=True).start()
                return self.json(ytd_info())
        except ValueError as e:
            return self.json({"error": str(e)}, 400)
        except Exception as e:
            registrar("peticion POST")
            return self.json({"error": str(e) if not self.guest() else "Algo ha fallado. Prueba otra vez."}, 500)  # a un invitado, sin rutas ni detalles del equipo
        if path != "/api/state":
            return self.send_error(404)
        try:  # si algo falla, la página recibe un error y avisa, en vez de una conexión cortada y un guardado perdido sin saberlo
            return self.guardar_estado(s)
        except Exception:
            registrar("guardar estado")
            return self.json({"error": "No he podido guardar. Prueba otra vez."}, 500)

    def copias(self, s=None):
        """Si el archivo de tus datos está dañado: qué copias diarias hay (s None), volver a una ({"dia"}) o empezar de cero ({"cero": true}).
        El dañado se queda aparte. Un archivo que se lee bien no se cambia nunca desde aquí."""
        if self.guest() or not self.same_site():
            return self.send_error(403)
        u = self.me()
        name = user_file(u) if u and not u.get("anon") else "datos.json"
        with DB_LOCK:
            try:
                roto = not isinstance(jload(name, {}), dict)
            except ValueError:
                roto = True
            except OSError:  # ocupado o sin permiso: puede estar bien
                roto = False
            if s is None:
                leidas = [(dia, leer_copia(name, dia)) for dia in dias_copia(name)] if roto else []
                return self.json({"roto": roto, "copias": [{"dia": dia, "subs": len(d.get("subs") or []), "historial": len(d.get("history") or [])} for dia, d in leidas if d]})
            if not roto:
                raise ValueError("Tus datos se leen bien: no hace falta recuperar nada.")
            dia = s.get("dia")
            datos = leer_copia(name, dia) if dia in dias_copia(name) else None
            if not datos and s.get("cero") is not True:
                raise ValueError("Esa copia no se puede leer. Prueba con otra.")
            ruta = os.path.join(HOME, name)
            aparte = f"{ruta}.roto-{time.strftime('%Y-%m-%d-%H%M%S')}"
            if datos:  # si no se puede guardar (disco lleno), todo sigue como estaba
                shutil.copyfile(ruta, aparte)
                jsave(name, datos)
            else:
                os.replace(ruta, aparte)
        self.json({"ok": True})

    def importar_subs(self, s):
        if not isinstance(s.get("csv"), str):
            raise ValueError(MSG_CSV_NO)
        nuevos, malas = leer_subs_csv(s["csv"])
        u = self.me()
        u = u if u and not u.get("anon") else None
        with DB_LOCK:  # se lee, se une y se guarda dentro del candado: ningún guardado de la página se pisa con este
            est = load_state(u)
            est["subs"], importados, ya, fuera = unir_subs(est.get("subs", []), nuevos)
            rev = save_state(user_file(u) if u else "datos.json", est)
            if not u:
                try:
                    write_note(est)
                except Exception:
                    registrar("nota de Obsidian")
                    pass  # la nota de Obsidian es un extra: nunca estropea la importación
        self.json({"ok": True, "importados": importados, "ya": ya, "fuera": fuera, "malas": malas, "subs": est["subs"], "rev": rev})

    def guardar_estado(self, s):
        trae_blocked = "blocked" in s  # sin «blocked» en la petición no hay forma de saber qué se desbloqueó
        crudo = s
        s = {"history": s.get("history", [])[-500:], "liked": s.get("liked", [])[-300:],
             "blocked": s.get("blocked", []), "interests": str(s.get("interests", ""))[:300],
             "subs": limpiar_subs(s.get("subs", []))[:SUBS_MAX], "later": s.get("later", [])[-300:],
             "hidden": s.get("hidden", [])[-500:], "skips": s.get("skips", [])[-300:], "knobs": s.get("knobs") if isinstance(s.get("knobs"), dict) else {},
             "wb": s.get("wb") if isinstance(s.get("wb"), dict) else {},
             "insights": s.get("insights") if isinstance(s.get("insights"), dict) else {},
             "lists": s.get("lists", [])[:100] if isinstance(s.get("lists"), list) else [],
             "shown": s.get("shown", [])[-150:] if isinstance(s.get("shown"), list) else [],  # lo que enseñó el Inicio: el algoritmo genético aprende de ahí
             "genes": s.get("genes") if isinstance(s.get("genes"), dict) else {},
             "rev": s.get("rev") if isinstance(s.get("rev"), int) else 0, "claude": s.get("claude") is True,
             "prueba": s.get("prueba") if isinstance(s.get("prueba"), dict) else None,  # el algoritmo de otra persona que estás probando
             "fed": [u for u in s.get("fed", []) if isinstance(u, str) and FEDURL.match(u)][:20] if isinstance(s.get("fed"), list) else [],  # otros Brota que sigues
             "reglas": [{"src": str(r.get("src", ""))[:120], "t": r["t"] if isinstance(r.get("t"), int) else 0} for r in s.get("reglas", [])[:30] if isinstance(r, dict)] if isinstance(s.get("reglas"), list) else []}
        if isinstance(crudo.get("cursos"), dict) and len(json.dumps(crudo["cursos"])) < CURSOS_MAX:  # lo aprendido en cada canal-curso; si no vale, se queda lo que había
            s["cursos"] = crudo["cursos"]
        if isinstance(crudo.get("noShorts"), bool):  # «Ocultar Shorts»: un solo valor en el estado, para la web y la app
            s["noShorts"] = crudo["noShorts"]
        if isinstance(crudo.get("subsSeen"), dict) and len(json.dumps(crudo["subsSeen"])) < VISTO_MAX:  # lo visto en «Suscripciones»: la web lo guarda aquí para coincidir con la app
            s["subsSeen"] = crudo["subsSeen"]
        s.update(limpiar_temas(crudo))  # temas de tus suscripciones: solo los que vengan, así una página antigua no los borra
        s.update(limpiar_modos(crudo))
        u = self.me()
        u = u if u and not u.get("anon") else None  # cada cuenta de Google, con sus gustos aparte; la nota de Obsidian es solo la del dueño del equipo
        if not u and self.guest():
            return self.json({"ok": False})  # un invitado sin cuenta guarda en su navegador, nunca aquí
        with DB_LOCK:
            nombre = user_file(u) if u else "datos.json"
            prev = jload(nombre, {})
            if isinstance(prev, dict):  # lo que esta versión no conoce (p. ej. lo de la versión en Rust) se queda como estaba en disco
                s = {**{k: v for k, v in prev.items() if k not in s}, **s}
                if trae_blocked and isinstance(s.get("blockedIds"), dict) and isinstance(prev.get("blocked"), list):  # desbloquear aquí quita también su id
                    quitados = [n for n in prev["blocked"] if n not in s["blocked"]]
                    s["blockedIds"] = {n: i for n, i in s["blockedIds"].items() if n not in quitados}
            rev = save_state(nombre, s)
            if rev and not u:
                write_note(s)
        if rev is None:  # otra ventana guardó después: esta tiene que cargar lo último antes de volver a guardar
            return self.json({"ok": False, "stale": True}, 409)
        self.json({"ok": True, "rev": rev})

    # --- Mensajes al estilo WhatsApp: con nombre o con Google; chats y grupos, texto, vídeos, fotos, notas de voz,
    #     respuestas, reacciones, vistos, en línea, escribiendo y borrar para todos ---
    REACTIONS = ("👍", "❤️", "😂", "😮", "😢", "🙏")

    @staticmethod
    def person(users, sub):
        v = users.get(sub, {})
        n = v.get("nota") or {}  # la nota solo se enseña sus primeras 24 horas
        return {"sub": sub, "name": v.get("name") or "Alguien", "picture": v.get("picture", ""), "t": v.get("t", 0),
                "claves": {k: {"x": c["x"], "y": c["y"]} for k, c in (v.get("claves") or {}).items()},  # públicas: para cifrarle los mensajes
                "online": bool(v.get("presencia")) and time.time() - SEEN.get(sub, 0) < 60,  # «en línea», solo si esa persona lo enseña
                "nota": n.get("x", "") if time.time() * 1000 - n.get("t", 0) < 864e5 else ""}

    def chat_get(self, qs):
        u = self.me()
        if not u:
            return self.send_error(401)
        users = jload("usuarios.json", {})
        if qs.get("gente"):  # a quién puedes escribir: todos los que han entrado en este Brota
            return self.json(sorted((self.person(users, k) for k in users if k != u["sub"]), key=lambda p: p["name"].lower()))
        with DB_LOCK:
            db = jload("chat.json", {})
            if qs.get("c"):
                c = db.get(qs["c"])
                if not c or u["sub"] not in c["m"]:
                    return self.send_error(404)
                if max((m.get("t", 0) for m in self.visible(c, u["sub"])), default=0) > c["read"].get(u["sub"], 0):
                    c["read"][u["sub"]] = int(time.time() * 1000)  # abrir la conversación marca los mensajes como vistos
                    jsave("chat.json", db)  # solo si hay algo nuevo: se consulta cada 3 s y el archivo tiene todas las conversaciones
                typing = [users.get(k, {}).get("name", "") for k, t in TYPING.get(qs["c"], {}).items() if k != u["sub"] and time.time() - t < 5]
                return self.json({"msgs": self.visible(c, u["sub"])[-300:], "name": c.get("name", ""), "members": {k: self.person(users, k) for k in c["m"]},
                                  "read": {k: v for k, v in c["read"].items() if k != u["sub"] and users.get(k, {}).get("vistos")},  # los vistos, solo de quien los enseña
                                  "typing": typing, "me": u["sub"],
                                  "puedo": not c.get("solo_admin") or u["sub"] in jload("comunidades.json", {}).get(c.get("com"), {}).get("admins", [])})  # en Avisos, solo los administradores
        out = []
        for cid, c in db.items():
            msgs = self.visible(c, u["sub"])
            if u["sub"] in c["m"] and (msgs or c.get("name")):
                others = [self.person(users, k) for k in c["m"] if k != u["sub"]]
                last, seen = (msgs or [{"t": c.get("t", 0), "f": "", "x": "Grupo creado"}])[-1], c["read"].get(u["sub"], 0)
                out.append({"c": cid, "name": c.get("name") or (others[0]["name"] if others else "Tú"), "group": bool(c.get("name")),
                            "picture": "" if c.get("name") else (others[0]["picture"] if others else ""), "online": not c.get("name") and others and others[0]["online"],
                            "nota": "" if c.get("name") or not others else others[0]["nota"],
                            "last": last, "lastFrom": users.get(last.get("f"), {}).get("name", ""),
                            "fk": self.person(users, last["f"])["claves"] if last.get("f") else {},  # para descifrar la vista previa en el dispositivo
                            "unread": sum(1 for m in msgs if m["f"] != u["sub"] and max(m["t"], m.get("d", {}).get(u["sub"], 0)) > seen and not m.get("del"))})
        return self.json(sorted(out, key=lambda x: -x["last"]["t"]))

    @staticmethod
    def visible(c, sub):  # lo tuyo siempre; lo de los demás, cuando llega su hora de entrega
        now, desde = time.time() * 1000, c.get("desde", {}).get(sub, 0)  # desde: cuándo entró esa persona (comunidades)
        return [m for m in c["msgs"] if (m["f"] == sub or m.get("d", {}).get(sub, 0) <= now) and m["t"] >= desde]

    @staticmethod
    def save_media(data_url, kind):
        """Foto o nota de voz que llega como data: URL. Se comprueba qué es de verdad por sus primeros bytes, no por lo que dice ser."""
        raw = base64.b64decode(str(data_url).split(",", 1)[-1], validate=False)
        if kind == "enc":  # cifrado en el dispositivo de quien lo manda: aquí solo se comprueba el tamaño
            if not raw or len(raw) > (3 << 20) + 64:
                raise ValueError("Ese archivo no vale: fotos y notas de voz de 3 MB como mucho")
            name = secrets.token_hex(12) + ".bin"
            os.makedirs(os.path.join(HOME, "media"), exist_ok=True)
            with open(os.path.join(HOME, "media", name), "wb") as f:
                f.write(raw)
            return name
        ext = next((e for sig, e in MAGIC.items() if raw.startswith(sig)), None)
        if ext == "webp" and raw[8:12] != b"WEBP":
            ext = None
        if raw[4:8] == b"ftyp" and kind == "aud":
            ext = "m4a"
        if not ext or (kind == "img") != (ext in ("jpg", "png", "webp")) or len(raw) > 3 << 20:
            raise ValueError("Ese archivo no vale: fotos JPG, PNG o WebP y notas de voz, de 3 MB como mucho")
        name = secrets.token_hex(12) + "." + ext
        os.makedirs(os.path.join(HOME, "media"), exist_ok=True)
        with open(os.path.join(HOME, "media", name), "wb") as f:
            f.write(raw)
        return name

    def chat_post(self, s):
        u = self.me()
        if not u:
            return self.send_error(401)
        if (s.get("img") or s.get("aud")) and not (s.get("to") or s.get("group")):  # el archivo solo se guarda si la conversación existe y eres de ella
            c = jload("chat.json", {}).get(str(s.get("c", "")))
            if not c or u["sub"] not in c["m"]:
                return self.send_error(404)
        cif = isinstance(s.get("e"), dict)  # «e» de texto es el emoji de una reacción; un objeto, el mensaje cifrado
        if s.get("x") or s.get("v") or s.get("alg") or ((s.get("img") or s.get("aud")) and not cif):
            raise ValueError("Los mensajes van cifrados de extremo a extremo: recarga Brota para enviar")
        e = self.cifrado(s["e"]) if cif else None
        img = self.save_media(s["img"], "enc") if s.get("img") else None  # fuera del candado: escribir el archivo puede tardar
        aud = self.save_media(s["aud"], "enc") if s.get("aud") else None
        try:
            cid = self._chat_post(s, u, img, aud, e)
        except Exception:
            registrar("mensaje de chat")
            for f in (img, aud):  # si el mensaje no se guarda, sus archivos tampoco se quedan
                if f and os.path.isfile(os.path.join(HOME, "media", f)):
                    os.remove(os.path.join(HOME, "media", f))
            raise
        # se contesta fuera del try: si el navegador corta aquí, el mensaje ya está guardado y sus archivos se quedan
        return self.json({"ok": True, "c": cid}) if cid else None

    @staticmethod
    def cifrado(e):
        """Lo único que el servidor ve de un mensaje: el texto cifrado (AES-256-GCM) y su clave envuelta para cada dispositivo.
        El texto, las fotos, las notas de voz, el vídeo compartido y el algoritmo van dentro, y solo los descifran los de la conversación."""
        ok = (isinstance(e, dict) and e.get("v") == 1 and DEV.match(str(e.get("d", ""))) and len(str(e.get("iv", ""))) == 16 and B64.match(e["iv"])
              and B64.match(str(e.get("ct", ""))) and 0 < len(e["ct"]) <= 80000 and isinstance(e.get("k"), dict) and 0 < len(e["k"]) <= 2000
              and all(DEV.match(str(d)) and isinstance(w, str) and len(w) == 80 and B64.match(w) for d, w in e["k"].items()))
        if not ok:
            raise ValueError("Ese mensaje cifrado no vale")
        return {"v": 1, "d": e["d"], "iv": e["iv"], "ct": e["ct"], "k": dict(e["k"])}

    def _chat_post(self, s, u, img, aud, e):
        """Guarda el mensaje y devuelve su conversación; None si ya se ha contestado 404."""
        with DB_LOCK:
            db, users = jload("chat.json", {}), jload("usuarios.json", {})
            now = int(time.time() * 1000)
            if s.get("to"):  # hablar con alguien de este Brota (por su perfil o por su correo de Google)
                to = str(s["to"]).strip()
                other = to if to in users else next((k for k, v in users.items() if v.get("email") and v["email"] == to.lower()), None)
                if not other or other == u["sub"]:
                    raise ValueError("Esa persona aún no ha entrado en este Brota")
                cid = hashlib.sha256("|".join(sorted([u["sub"], other])).encode()).hexdigest()[:16]
                db.setdefault(cid, {"m": sorted([u["sub"], other]), "msgs": [], "read": {}})
            elif s.get("group"):  # grupo: un nombre y quien tú elijas
                members = [k for k in dict.fromkeys(s.get("members") or []) if k in users and k != u["sub"]][:255]
                if not members:
                    raise ValueError("Elige al menos a una persona para el grupo")
                cid = secrets.token_hex(8)
                db[cid] = {"m": [u["sub"], *members], "name": str(s["group"]).strip()[:60] or "Grupo", "msgs": [], "read": {}, "t": now, "by": u["sub"]}
            else:
                cid = str(s.get("c", ""))
            c = db.get(cid)
            if not c or u["sub"] not in c["m"]:
                return self.send_error(404)
            find = lambda i: next((m for m in c["msgs"] if m["id"] == i), None)
            if s.get("typing"):  # «escribiendo…»: solo en memoria, dura 5 segundos, y solo si lo enseñas
                if users.get(u["sub"], {}).get("presencia"):
                    TYPING.setdefault(cid, {})[u["sub"]] = time.time()
                return cid
            if "react" in s:  # una reacción por persona; la misma otra vez la quita
                m = find(s["react"])
                if m and s.get("e") in self.REACTIONS:
                    r = m.setdefault("r", {})
                    r.pop(u["sub"]) if r.get(u["sub"]) == s["e"] else r.__setitem__(u["sub"], s["e"])
            elif "del" in s:  # borrar para todos: solo los tuyos
                m = find(s["del"])
                if m and m["f"] == u["sub"]:
                    for f in (m.get("img"), m.get("aud")):  # sus fotos y notas de voz se borran del disco, no solo del chat
                        if f and MEDIA.match(f) and os.path.isfile(os.path.join(HOME, "media", f)):
                            os.remove(os.path.join(HOME, "media", f))
                    m.update(x="", v=None, img=None, aud=None, e=None, alg=None, r={}, **{"del": True})
            elif e:
                if c.get("solo_admin") and u["sub"] not in jload("comunidades.json", {}).get(c.get("com"), {}).get("admins", []):
                    raise ValueError("En Avisos solo escriben los administradores de la comunidad")
                c["msgs"].append({"id": (c["msgs"][-1]["id"] + 1) if c["msgs"] else 1, "f": u["sub"], "t": now, "e": e,
                                  "img": img, "aud": aud, "dur": min(int(s.get("dur") or 0), 600) if aud else None,
                                  "q": s.get("q") if find(s.get("q")) else None})
                d = {k: next_batch(users[k]["lotes"]) for k in c["m"] if k != u["sub"] and users.get(k, {}).get("lotes")}
                if d:  # deliver_at: a quien eligió horas de entrega le llega en su próximo lote
                    c["msgs"][-1]["d"] = d
                c["msgs"] = c["msgs"][-2000:]
                TYPING.get(cid, {}).pop(u["sub"], None)
            c["read"][u["sub"]] = now
            jsave("chat.json", db)
        return cid

    # --- Publicaciones (como en X): frases de hasta 280 letras para todos los de este Brota, con vídeo, me gusta, republicar y respuestas ---
    # --- Comunidades (como en WhatsApp): varios grupos bajo un nombre, con un grupo de Avisos en el que solo escriben los administradores ---
    def comunidad(self, s, cid=None):
        u = self.me()
        if not u:
            return self.send_error(401)
        yo, now = u["sub"], int(time.time() * 1000)
        with DB_LOCK:
            db, chats, users = jload("comunidades.json", {}), jload("chat.json", {}), jload("usuarios.json", {})
            if s is not None:
                k = next((x for x in ("crear", "añadir", "grupo", "unirse", "salir") if x in s), None)
                a = s.get(k) if k else None
                com = db.get(str(a.get("id") if isinstance(a, dict) else a or ""))
                if k == "crear":
                    a = a if isinstance(a, dict) else {}
                    name = re.sub(r"\s+", " ", str(a.get("name", ""))).strip()[:60]
                    if not name:
                        raise ValueError("Ponle un nombre a la comunidad")
                    gente = [x for x in dict.fromkeys(a.get("members") or []) if x in users and x != yo][:1000]
                    cid, aid = secrets.token_hex(8), secrets.token_hex(8)
                    chats[aid] = {"m": [yo, *gente], "name": f"{name} · Avisos", "msgs": [], "read": {}, "t": now, "by": yo, "com": cid, "solo_admin": True}
                    db[cid] = {"name": name, "desc": str(a.get("desc", "")).strip()[:500], "admins": [yo], "m": [yo, *gente], "grupos": [], "avisos": aid, "t": now, "by": yo}
                elif not com or yo not in com["m"]:
                    return self.send_error(404)
                elif k == "añadir":
                    if yo not in com["admins"]:
                        raise ValueError("Solo los administradores añaden personas")
                    nuevos = [x for x in dict.fromkeys(a.get("members") or []) if x in users and x not in com["m"]]
                    com["m"] += nuevos
                    av = chats.get(com["avisos"])
                    if av:
                        av["m"] += [x for x in nuevos if x not in av["m"]]
                        av.setdefault("desde", {}).update({x: now for x in nuevos})
                elif k == "grupo":
                    if yo not in com["admins"]:
                        raise ValueError("Solo los administradores crean grupos en la comunidad")
                    name = re.sub(r"\s+", " ", str(a.get("name", ""))).strip()[:60]
                    if not name:
                        raise ValueError("Ponle un nombre al grupo")
                    g = secrets.token_hex(8)
                    chats[g] = {"m": [yo], "name": name, "msgs": [], "read": {}, "t": now, "by": yo, "com": a["id"]}
                    com["grupos"].append(g)
                elif k == "unirse":
                    g = chats.get(str(a.get("c", "")))
                    if not g or a.get("c") not in com["grupos"]:
                        return self.send_error(404)
                    if yo not in g["m"]:
                        g["m"].append(yo)
                        g.setdefault("desde", {})[yo] = now  # los mensajes de antes ni se ven ni se cifraron para ti
                elif k == "salir":
                    com["m"] = [x for x in com["m"] if x != yo]
                    com["admins"] = [x for x in com["admins"] if x != yo] or com["m"][:1]  # nunca se queda sin administrador
                    for g in [com["avisos"], *com["grupos"]]:
                        if g in chats:
                            chats[g]["m"] = [x for x in chats[g]["m"] if x != yo]
                    if not com["m"]:
                        db.pop(a, None)
                else:
                    raise ValueError("No sé qué hacer con eso")
                jsave("comunidades.json", db)
                jsave("chat.json", chats)
                if k == "crear":
                    return self.json({"ok": True, "id": cid})
            out = []
            for i, com in db.items():
                if yo in com["m"] and (not cid or cid == i):
                    out.append({"id": i, "name": com["name"], "desc": com.get("desc", ""), "n": len(com["m"]), "admin": yo in com["admins"], "avisos": com["avisos"],
                                "grupos": [{"c": g, "name": chats[g].get("name", ""), "n": len(chats[g]["m"]), "dentro": yo in chats[g]["m"]} for g in com["grupos"] if g in chats],
                                "gente": {x: self.person(users, x) for x in com["m"]} if cid else {}})
        return self.json(out[0] if cid and out else out if not cid else {"error": "No eres de esa comunidad"}, 200 if out or not cid else 404)

    # --- Tu canal (como en YouTube): crear el canal, poner los vídeos subidos, suscribirse, contar visitas, borrar ---
    def canalb(self, s, cid=None):
        u = self.me()
        if not u:
            return self.send_error(401)
        yo, now = u["sub"], int(time.time() * 1000)
        quitar, sacada = [], ""
        v0 = s.get("video") if isinstance(s, dict) else None
        if isinstance(v0, dict) and not v0.get("poster") and FFMPEG and SUBIDAS.get(str(v0.get("archivo", "")), {}).get("sub") == yo                 and SUBIDAS[str(v0["archivo"])].get("estado") == "listo":  # la miniatura del vídeo se saca antes del candado: ffmpeg tarda
            try:
                sacada = poster_ffmpeg(os.path.join(HOME, "videos", str(v0["archivo"])))
            except (OSError, subprocess.SubprocessError):
                pass
        try:
            with DB_LOCK:
                db, users = jload("canales_brota.json", {}), jload("usuarios.json", {})
                if s is not None:
                    mio = db.get(yo)
                    if isinstance(s.get("crear"), dict):  # crear o cambiar tu canal
                        name = re.sub(r"\s+", " ", str(s["crear"].get("name", ""))).strip()[:60]
                        if not name:
                            raise ValueError("Ponle un nombre a tu canal")
                        db[yo] = {**(mio or {"t": now, "videos": [], "subs": {}}), "name": name, "desc": str(s["crear"].get("desc", "")).strip()[:1000],
                                  "publico": bool(s["crear"].get("publico"))}  # público: se puede seguir desde otros Brota
                    elif isinstance(s.get("video"), dict):  # poner en tu canal un vídeo que acabas de subir
                        v = s["video"]
                        archivo = str(v.get("archivo", ""))
                        if not mio:
                            raise ValueError("Crea antes tu canal")
                        if SUBIDAS.get(archivo, {}).get("sub") != yo:
                            raise ValueError("Ese vídeo no lo has subido tú")
                        titulo = re.sub(r"\s+", " ", str(v.get("title", ""))).strip()[:100]
                        if not titulo:
                            raise ValueError("Ponle un título al vídeo")
                        poster = self.save_media(v["poster"], "img") if v.get("poster") else ""
                        poster = poster or sacada
                        mio["videos"].append({"id": archivo.split(".")[0], "archivo": archivo, "title": titulo, "desc": str(v.get("desc", "")).strip()[:5000],
                                              "poster": poster, "dur": min(max(int(v.get("dur") or 0), 0), 86400), "t": now, "vistas": 0,
                                              "estado": SUBIDAS[archivo].get("estado", "listo")})
                        SUBIDAS[archivo]["en_canal"] = True
                    elif "borrar" in s:  # borrar un vídeo tuyo: también sus archivos
                        v = next((x for x in (mio or {}).get("videos", []) if x["id"] == s["borrar"]), None)
                        if v:
                            mio["videos"].remove(v)
                            quitar += [os.path.join(HOME, "videos", v["archivo"]), os.path.join(HOME, "media", v["poster"]) if v.get("poster") else ""]
                    elif "suscribir" in s:  # suscribirse o dejarlo
                        ch = db.get(str(s["suscribir"]))
                        if not ch or s["suscribir"] == yo:
                            raise ValueError("Ese canal no existe")
                        subs = ch.setdefault("subs", {})
                        subs.pop(yo) if yo in subs else subs.__setitem__(yo, now)
                    elif isinstance(s.get("visto"), list) and len(s["visto"]) == 2:  # una visita más
                        v = next((x for x in db.get(str(s["visto"][0]), {}).get("videos", []) if x["id"] == s["visto"][1]), None)
                        if v:
                            v["vistas"] += 1
                    else:
                        raise ValueError("No sé qué hacer con eso")
                    jsave("canales_brota.json", db)
                out = [canal_publico(k, ch, users, yo) for k, ch in db.items() if not cid or k == cid]
        except ValueError:
            if sacada and os.path.isfile(os.path.join(HOME, "media", sacada)):
                os.remove(os.path.join(HOME, "media", sacada))  # si el vídeo no entra en el canal, la miniatura que se sacó no se queda suelta
            raise
        for f in quitar:
            if f and os.path.isfile(f):
                os.remove(f)
        if cid:
            return self.json(out[0] if out else {"id": cid, "nuevo": True, "mio": cid == yo, "ffmpeg": bool(FFMPEG)})
        return self.json(sorted(out, key=lambda c: -max([v["t"] for v in c["videos"]] or [c["t"]])))

    def bvideo(self, name):
        ruta = os.path.join(HOME, "videos", name)
        if not BV.match(name) or not (self.me() or archivo_publico(name)) or not os.path.isfile(ruta):
            return self.send_error(404)
        size = os.path.getsize(ruta)
        m = re.match(r"bytes=(\d*)-(\d*)", self.headers.get("Range") or "")
        a, b = (int(m[1]), min(int(m[2]) if m[2] else size - 1, size - 1)) if m and m[1] else (max(0, size - int(m[2])), size - 1) if m and m[2] else (0, size - 1)
        if a > b:
            return self.send_error(416)
        self.send_response(206 if m else 200)
        self.send_header("Content-Type", VIDEOS[name.rsplit(".", 1)[1]]); self.send_header("Accept-Ranges", "bytes"); self.send_header("Content-Length", b - a + 1)
        if m:
            self.send_header("Content-Range", f"bytes {a}-{b}/{size}")
        self.end_headers()
        with open(ruta, "rb") as f:
            f.seek(a)
            quedan = b - a + 1
            while quedan > 0:
                trozo = f.read(min(1 << 20, quedan))
                if not trozo:
                    break
                try:
                    self.wfile.write(trozo)
                except OSError:
                    break  # el reproductor ya no quería ese trozo (saltó a otro punto)
                quedan -= len(trozo)

    def do_PUT(self):
        """Subir un vídeo a tu canal. El archivo va tal cual, sin JSON; PUT obliga al navegador a preguntar antes desde otra web, así que solo puede subir Brota."""
        if not self.host_ok() or not self.same_site() or urlparse(self.path).path != "/api/subir":
            return self.send_error(403)
        u = self.me()
        if not u:
            return self.send_error(401)
        try:
            n = int(self.headers.get("Content-Length") or -1)
        except ValueError:
            n = -1
        if not 0 < n <= VIDEO_MAX:
            return self.json({"error": "El vídeo tiene que pesar menos de 4 GB"}, 413)
        os.makedirs(os.path.join(HOME, "videos"), exist_ok=True)
        vid = secrets.token_hex(12)
        tmp = os.path.join(HOME, "videos", vid + ".subiendo")
        try:
            cabeza, quedan = b"", n
            with open(tmp, "wb") as f:
                while quedan:
                    trozo = self.rfile.read(min(1 << 20, quedan))
                    if not trozo:
                        raise ValueError("La subida se ha cortado")
                    if len(cabeza) < 256:
                        cabeza += trozo[:256 - len(cabeza)]
                    f.write(trozo)
                    quedan -= len(trozo)
            tipo = tipo_video(cabeza)
            if not tipo:
                raise ValueError("Ese archivo no es un vídeo que Brota entienda: MP4, MOV, M4V, WebM, MKV, OGV, AVI, WMV, FLV, MPEG, 3GP o TS")
            convertir_ya = tipo in CONVERTIR or "convertir=1" in (urlparse(self.path).query or "")  # o el navegador avisó de que no lo reproduce
            if convertir_ya and not FFMPEG:
                raise ValueError(f"Este vídeo ({tipo.upper()}) hay que pasarlo a MP4 y para eso hace falta FFmpeg (ffmpeg.org). Instálalo o súbelo en MP4.")
            if convertir_ya:
                orig = os.path.join(HOME, "videos", vid + ".orig")
                os.replace(tmp, orig)
                SUBIDAS[vid + ".mp4"] = {"sub": u["sub"], "estado": "convirtiendo"}
                threading.Thread(target=convertir, args=(orig, vid), daemon=True).start()
                return self.json({"ok": True, "archivo": vid + ".mp4", "estado": "convirtiendo"})
            os.replace(tmp, os.path.join(HOME, "videos", f"{vid}.{tipo}"))
            SUBIDAS[f"{vid}.{tipo}"] = {"sub": u["sub"], "estado": "listo"}
            return self.json({"ok": True, "archivo": f"{vid}.{tipo}", "estado": "listo"})
        except ValueError as e:
            if os.path.isfile(tmp):
                os.remove(tmp)
            return self.json({"error": str(e)}, 400)

    def muro(self, s):
        u = self.me()
        if not u:
            return self.send_error(401)
        img = self.save_media(s["img"], "img") if s and s.get("img") else None  # fuera del candado: escribir el archivo puede tardar
        with DB_LOCK:
            db, users = jload("muro.json", []), jload("usuarios.json", {})
            if s is not None:
                find = lambda i: next((p for p in db if p["id"] == i), None)
                now = int(time.time() * 1000)
                if "like" in s or "rt" in s:  # me gusta y republicar: uno por persona; otra vez lo quita
                    k = "like" if "like" in s else "rt"
                    p = find(s[k])
                    if p:
                        d = p.setdefault(k + "s", {})
                        d.pop(u["sub"]) if u["sub"] in d else d.__setitem__(u["sub"], now)
                elif "del" in s:  # borrar: solo lo tuyo, y con sus respuestas
                    p = find(s["del"])
                    if p and p["f"] == u["sub"]:
                        db = [x for x in db if p["id"] not in (x["id"], x.get("re"))]
                else:
                    x = re.sub(r"\n{3,}", "\n\n", re.sub(r"[ \t]+", " ", str(s.get("x", "")))).strip()[:280]
                    v = s.get("v") if isinstance(s.get("v"), dict) and VID.match(str(s["v"].get("id", ""))) else None
                    if not x and not v and not img:
                        raise ValueError("Escribe algo o adjunta un vídeo o una foto")
                    db.append({"id": max(now, db[-1]["id"] + 1) if db else now, "f": u["sub"], "t": now, "x": x,  # el id es la hora: nunca se repite
                               "v": {k: str(v.get(k, ""))[:200] for k in ("id", "title", "channel")} if v else None, "img": img,
                               "re": s.get("re") if find(s.get("re")) else None, "likes": {}, "rts": {}})
                    db = db[-3000:]
                jsave("muro.json", db)
            out = db[-300:]
        subs = {p["f"] for p in out} | {k for p in out for k in p.get("rts", {})}
        return self.json({"posts": out, "people": {k: self.person(users, k) for k in subs}, "me": u["sub"]})

    def chunk(self, src, ctype):  # YouTube frena las descargas abiertas: se pide a trozos de 2 MB con &range=, como hace yt-dlp
        size = int(parse_qs(urlparse(src).query)["clen"][0])
        m = re.match(r"bytes=(\d+)-(\d*)", self.headers.get("Range") or "bytes=0-")
        a = int(m[1])
        if a >= size:
            return self.send_error(416)
        b = min(int(m[2] or size - 1), a + (2 << 20) - 1, size - 1)
        for intento in (1, 2):  # un trozo que no llega en 10 s se pide otra vez, en vez de dejar el vídeo parado 30 s
            try:
                with urlopen(Request(f"{src}&range={a}-{b}", headers={"User-Agent": "Mozilla/5.0"}), timeout=10) as r:
                    data = r.read()
                break
            except HTTPError:
                raise  # YouTube ha contestado que no: repetir no lo arregla
            except OSError:
                if intento == 2:
                    raise
                registrar("trozo de video, se reintenta")
        self.send_response(206)
        for k, v in (("Content-Type", ctype), ("Content-Length", len(data)), ("Accept-Ranges", "bytes"),
                     ("Content-Range", f"bytes {a}-{a + len(data) - 1}/{size}")):
            self.send_header(k, v)
        self.end_headers()
        try:
            self.wfile.write(data)
        except OSError:
            pass  # el reproductor ya no quería ese trozo (saltó a otro punto)

    def json(self, obj, code=200, cookie=None):
        body = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", len(body))
        if cookie:
            self.send_header("Set-Cookie", cookie)
        self.end_headers(); self.wfile.write(body)

    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")  # que el navegador coja siempre la última versión
        self.send_header("X-Content-Type-Options", "nosniff")  # un archivo subido nunca se toma por una página: así no puede robar las claves de cifrado
        self.send_header("Content-Security-Policy", "frame-ancestors 'self'")  # otra web no puede meter Brota en un marco para engañar a quien lo usa
        super().end_headers()

    def log_message(self, *a):
        pass


RED_PORT = 8093
LAN = {}  # el servidor abierto a la red de casa o de la oficina, si está encendido


def lan_ip():  # la dirección de este ordenador en la red (conectar un socket UDP no envía nada)
    import socket
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        try:
            s.connect(("10.255.255.255", 1))
            return s.getsockname()[0]
        except OSError:
            return "127.0.0.1"


def lan(on):
    """Abre o cierra Brota a los demás dispositivos de tu red: entran sin cuenta y como invitados (sus gustos, en su navegador)."""
    if on and "httpd" not in LAN:
        LAN["httpd"] = ThreadingHTTPServer(("0.0.0.0", RED_PORT), partial(Handler, directory=BASE))
        threading.Thread(target=LAN["httpd"].serve_forever, daemon=True).start()
    elif not on and "httpd" in LAN:
        LAN.pop("httpd").shutdown()
    return f"http://{lan_ip()}:{RED_PORT}/" if "httpd" in LAN else ""


def make_server(port=PORT):
    # en Windows, si no, dos servidores comparten el puerto sin avisar. En Linux y macOS nunca lo comparten, y sin reutilizar
    # la dirección Brota no podía volver a abrirse hasta un minuto después de cerrarlo
    ThreadingHTTPServer.allow_reuse_address = os.name != "nt"
    httpd = ThreadingHTTPServer(("127.0.0.1", port), partial(Handler, directory=BASE))
    if cfg().get("red"):
        try:
            lan(True)  # se quedó encendido la última vez
        except OSError:
            pass  # otro Brota ya tiene la red abierta
    if not MANT:  # un solo hilo de mantenimiento (y de yt-dlp al día) aunque se cree otro servidor
        MANT["hilo"] = threading.Thread(target=mantenimiento, daemon=True)
        MANT["hilo"].start()
        threading.Thread(target=actualizar_ytdlp, daemon=True).start()
        threading.Thread(target=act_limpiar, daemon=True).start()
    return httpd


MANT = {}


if __name__ == "__main__":  # desarrollo: python server.py 8091 (el 8090 es del Brota instalado)
    if sys.argv[1:2] in (["verificar"], ["entrega"]):  # sobre los datos del Brota instalado si existen
        instalado = carpeta_datos()
        if os.path.isdir(instalado) and not os.environ.get("BROTA_HOME"):
            HOME = instalado
        if sys.argv[1] == "verificar":  # comprobar la auditoría de un día: python server.py verificar AAAA-MM-DD
            try:
                n = verificar_auditoria(sys.argv[2])
            except FileNotFoundError:
                print("No hay registro de auditoría de ese día")
                sys.exit(2)
            print("Íntegro" if n is None else f"Cambiado o borrado desde la línea {n}")
            sys.exit(0 if n is None else 1)
        auditar("entrega_legal", referencia=" ".join(sys.argv[2:])[:200])  # python server.py entrega "autoridad y referencia"
        print("Apuntado en la auditoría de hoy")
        sys.exit(0)
    port = int(sys.argv[1]) if len(sys.argv) > 1 else PORT
    print(f"Brota en http://localhost:{port}")
    httpd = make_server(port)
    fase("servidor_listo")
    httpd.serve_forever()
