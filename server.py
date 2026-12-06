"""Brota (antes Open YouTube): servidor local. Saca todo de YouTube con yt-dlp (sin clave de API ni anuncios) y sirve index.html."""
import base64, hashlib, hmac, ipaddress, json, os, platform, re, secrets, shutil, subprocess, sys, threading, time, traceback
from collections import Counter
from functools import partial
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from urllib.parse import urlparse, parse_qs, quote
from urllib.error import HTTPError
from urllib.request import Request, urlopen

PORT = 8090
YTDLP = shutil.which("yt-dlp") or os.path.expanduser("~/.local/bin/yt-dlp" + (".exe" if os.name == "nt" else ""))
try:
    import yt_dlp  # dentro de Brota.exe va incluido; en desarrollo, si no está, se usa el programa yt-dlp
except ImportError:
    yt_dlp = None
FROZEN = getattr(sys, "frozen", False)
BASE = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))  # index.html e iconos (dentro del .exe)
def carpeta_datos():  # donde viven tus datos en cada sistema
    if os.name == "nt":
        return os.path.join(os.environ.get("APPDATA", os.path.expanduser("~")), "Brota")
    if sys.platform == "darwin":
        return os.path.expanduser("~/Library/Application Support/Brota")
    return os.path.join(os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share"), "Brota")


HOME = os.environ.get("BROTA_HOME") or (carpeta_datos() if FROZEN else os.path.dirname(os.path.abspath(__file__)))  # datos del usuario (en desarrollo, junto al código; en Android, la carpeta privada de la app)
os.makedirs(HOME, exist_ok=True)
CACHE = {}  # ponytail: caché en memoria de 10 min, sin límite de tamaño; basta para uso personal
HD_LOCKS = {}  # un candado por (vídeo, calidad) para la extracción en alta calidad
DATA = os.path.join(HOME, "datos.json")
VIEJO = os.path.expanduser("~/Documents/Brota/datos.json")
if FROZEN and not os.path.exists(DATA) and os.path.exists(VIEJO):
    shutil.copyfile(VIEJO, DATA)  # la primera vez, el programa instalado se lleva tus datos de la versión de desarrollo
# Nota que Claude lee en cualquier sesión (vault «Nexo - Memoria»)
NOTA = os.path.expanduser("~/Documents/Nexo - Memoria/01 Notas/Brota - lo que veo y me gusta.md")
EMPTY = {"history": [], "liked": [], "blocked": [], "interests": "", "subs": [], "later": [], "hidden": [], "skips": [], "knobs": {}, "wb": {}, "insights": {}, "lists": [], "shown": [], "genes": {}, "rev": 0, "claude": False, "reglas": [], "prueba": None, "cursos": {}}
VID = re.compile(r"^[\w-]{11}$")
CHAN = re.compile(r"^(UC[\w-]{22}|@[\w.\-]{1,100})$")
DB_LOCK = threading.Lock()  # ponytail: un candado para todos los archivos JSON; basta mientras sean cientos de usuarios, no miles
SEEN, TYPING, NUEVOS = {}, {}, {}  # NUEVOS: perfiles creados por IP en la última hora. En memoria: cuándo se vio a cada persona («en línea») y quién escribe en cada conversación
MEDIA = re.compile(r"^[0-9a-f]{24}\.(jpg|png|webp|webm|ogg|m4a)$")
MAGIC = {b"\xff\xd8\xff": "jpg", b"\x89PNG": "png", b"RIFF": "webp", b"\x1aE\xdf\xa3": "webm", b"OggS": "ogg"}


def jload(name, default):
    try:
        with open(os.path.join(HOME, name), encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def jsave(name, data):
    path = os.path.join(HOME, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False)
    for intento in range(20):  # nunca un archivo a medio escribir; en Windows falla si otro hilo lo está leyendo justo entonces
        try:
            return os.replace(path + ".tmp", path)
        except PermissionError:
            if intento == 19:
                raise
            time.sleep(0.05)


STATIC = {"/", "/index.html", "/hoja.png", "/logo.svg", "/manifest.json"}  # lo único que se sirve como archivo: nunca los datos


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
    old = sorted(f for f in os.listdir(folder) if re.fullmatch(re.escape(base) + r"-\d{4}-\d\d-\d\d\.json", f))
    for f in old[:-keep]:
        os.remove(os.path.join(folder, f))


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


# --- Telemetría opcional (apagada de fábrica; solo con un servidor de estadísticas y el sí de quien usa Brota) ---
VERSION = "3.0.0"
TELEMETRIA_URL = ""  # el servidor de estadísticas de esta compilación (vale para todas las descargas); config.json → telemetria_url lo cambia


def tel_url():
    return cfg().get("telemetria_url", TELEMETRIA_URL)


def tel_previa():  # exactamente lo que se envía: «Tus datos» lo enseña junto al interruptor
    mes = time.strftime("%Y-%m", time.gmtime())
    with DB_LOCK:
        t = jload("telemetria.json", {})
        if t.get("activa") and t.get("mes") != mes:  # un ID aleatorio nuevo cada mes: sirve para contar, no para seguir a nadie
            t.update(id=secrets.token_hex(16), mes=mes)
            jsave("telemetria.json", t)
    return {"tipo": "latido", "id": t["id"] if t.get("activa") else "(se crea al activarla)", "version": VERSION, "so": platform.system()}


def tel_estado():  # preguntado: la pregunta del Inicio sale una sola vez, y nunca más tras un sí o un no
    t = jload("telemetria.json", {})
    return {"url": tel_url(), "activa": bool(t.get("activa")), "preguntado": bool(t.get("preguntado")), "previa": tel_previa()}


def tel_enviar(tipo="latido", **extra):  # en segundo plano: sin red o sin servidor no pasa nada ni se frena Brota
    url = tel_url()
    if not (url.startswith(("https://", "http://127.0.0.1")) and jload("telemetria.json", {}).get("activa")):
        return
    cuerpo = json.dumps({**tel_previa(), "tipo": tipo, **extra}).encode()

    def post():
        try:
            urlopen(Request(url, cuerpo, {"Content-Type": "application/json", "User-Agent": "Brota"}), timeout=5).close()
        except Exception:
            pass

    threading.Thread(target=post, daemon=True).start()


def tel_fallo(e):  # tipo de error y archivo:línea función del código; nunca el mensaje, que puede llevar títulos, URLs o rutas
    tel_enviar("fallo", error=type(e).__name__,
               pila=[f"{os.path.basename(m.filename)}:{m.lineno} {m.name}" for m in traceback.extract_tb(e.__traceback__)][-15:])


# --- Registro de auditoría de sesiones: solo metadatos, nunca mensajes ni lo que se ve; se borra a los 90 días ---
AUD_DIAS = 90
AUD_EVENTOS = {"sesion_inicio", "sesion_fin", "login_fallido", "admin", "entrega_legal"}
AUD_LOCK = threading.Lock()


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
    with AUD_LOCK:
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


def mantenimiento():  # cada 5 minutos, el latido (si la telemetría está activada); una vez al día, borrar la auditoría vieja
    hoy = ""
    while True:
        tel_enviar()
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
        return {**EMPTY, **jload(user_file(u), {})}
    s = jload("datos.json", {})
    if "claude" not in s:  # de antes del interruptor: sigue como estaba solo si la nota ya existía
        s["claude"] = os.path.isfile(NOTA)
    return {**EMPTY, **s}


def sal():  # aleatoria y guardada la primera vez: con una sal adivinable, las huellas de visita se podrían deshacer probando IPs
    with DB_LOCK:
        c = jload("config.json", {})
        if not c.get("sal"):
            c["sal"] = secrets.token_hex(16)
            jsave("config.json", c)
    return c["sal"]


def visit(path, ref, who):
    """Estadísticas al estilo Umami: sin cookies ni datos personales. Un visitante es un resumen del día que no se puede deshacer."""
    day, s = time.strftime("%Y-%m-%d"), sal()
    with DB_LOCK:
        st = jload("estadisticas.json", {})
        d = st.setdefault(day, {"views": {}, "uniq": [], "refs": {}})
        path = path if re.fullmatch(r"/[a-z]{1,24}", path) else "/otra"  # solo nombres de página: nadie puede inflar el archivo con rutas inventadas
        d["views"][path] = d["views"].get(path, 0) + 1
        h = hashlib.sha256(f"{who}|{day}|{s}".encode()).hexdigest()[:12]
        if h not in d["uniq"] and len(d["uniq"]) < 5000:  # ponytail: tope de 5000 visitantes al día; más allá, el recuento se queda corto
            d["uniq"].append(h)
        host = (urlparse(ref).hostname or "")[:60]
        if host and host not in ("localhost", "127.0.0.1") and (host in d["refs"] or len(d["refs"]) < 50):
            d["refs"][host] = d["refs"].get(host, 0) + 1
        jsave("estadisticas.json", {k: st[k] for k in sorted(st)[-90:]})  # 90 días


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
    info = warning = error = debug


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
    except Exception:
        return ""


def cached(key, fn):
    if key in CACHE and time.time() - CACHE[key][0] < 600:
        return CACHE[key][1]
    val = fn()
    if val and not (isinstance(val, dict) and "title" in val and not val["title"]):  # un fallo pasajero de YouTube no se guarda 10 minutos
        CACHE[key] = (time.time(), val)
    return val


def flat(entries):
    return [{k: e.get(k) for k in ("id", "title", "channel", "channel_id", "duration", "view_count", "live_status")}
            for e in entries if e.get("id") and VID.match(e["id"])]


def search(q, n, sort):
    def get():
        if sort == "date":  # YouTube ya no ordena por fecha (y yt-dlp dejó «ytsearchdate»): lo subido esta semana; si hay poco, este mes
            for sp in ("EgIIAw%3D%3D", "EgIIBA%3D%3D"):
                l = flat(jget(f"https://www.youtube.com/results?search_query={quote(q)}&sp={sp}", "--flat-playlist", "-J", "-I", f"1:{n}").get("entries") or [])
                if len(l) >= min(8, n):
                    return l
        return flat(jget(f"ytsearch{n}:{q}", "--flat-playlist", "-J").get("entries") or [])  # y si no, por relevancia: nunca una página vacía
    return cached(("s", q, n, sort), get)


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
    except Exception as e:
        tel_fallo(e)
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
        return cached(("x", vid, h), lambda: jget("-J", "-f", fmt, f"https://www.youtube.com/watch?v={vid}"))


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


def channel(cid, tab, n):
    def get():
        base = f"https://www.youtube.com/{'channel/' + cid if cid.startswith('UC') else cid}/{tab}"
        d = jget(base, "--flat-playlist", "-J", "-I", f"1:{n}")
        thumbs = {t.get("id"): t.get("url") for t in d.get("thumbnails", [])}
        vids = flat(d.get("entries", []))
        for v in vids:
            v["channel"] = v["channel"] or d.get("channel"); v["channel_id"] = v["channel_id"] or d.get("channel_id")
        return {"name": d.get("channel"), "id": d.get("channel_id"), "handle": d.get("uploader_id"),
                "followers": d.get("channel_follower_count"), "description": d.get("description"),
                "avatar": re.sub(r"=s0$", "=s176", thumbs.get("avatar_uncropped") or "") or None,
                "banner": re.sub(r"=s0$", "=w1707", thumbs.get("banner_uncropped") or "") or None, "videos": vids}
    return cached(("c", cid, tab, n), get)


def suggest(q):
    """Sugerencias de búsqueda de YouTube (las mismas del buscador de youtube.com): predictor y corrector."""
    def get():
        url = f"https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl=es&ie=utf-8&oe=utf-8&q={quote(q)}"
        try:
            return json.loads(urlopen(Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=5).read().decode("utf-8", "replace"))[1][:8]
        except Exception:
            return []
    return cached(("g", q), get) if q.strip() else []


def sponsor(vid):
    """Tramos de publicidad dentro del vídeo según SponsorBlock. Solo se envían 4 caracteres del hash, no el ID."""
    def get():
        cats = quote(json.dumps(["sponsor", "selfpromo", "interaction"]))
        url = f"https://sponsor.ajay.app/api/skipSegments/{hashlib.sha256(vid.encode()).hexdigest()[:4]}?categories={cats}"
        try:
            data = json.loads(urlopen(Request(url, headers={"User-Agent": "OpenYouTube"}), timeout=6).read())
        except Exception:
            return []  # 404 = el vídeo no tiene tramos marcados
        return [[*s["segment"], s["category"]] for d in data if d["videoID"] == vid for s in d["segments"]]
    return cached(("sb", vid), get)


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


class Handler(SimpleHTTPRequestHandler):
    timeout = 60  # una conexión que no manda nada en un minuto se cierra: los clientes lentos no retienen hilos para siempre

    def do_GET(self):
        url = urlparse(self.path)
        qs = {k: v[0] for k, v in parse_qs(url.query).items()}
        vid, cid = qs.get("id", ""), qs.get("id", "")
        if url.path.startswith("/api/") and not self.host_ok():
            return self.send_error(403)
        try:
            if url.path == "/api/search":
                return self.json(search(qs.get("q", "")[:200], min(int(qs.get("n", 20)), 50), qs.get("sort", "")))
            if url.path == "/api/state":  # un invitado (otro dispositivo o la web) sin cuenta no ve los datos de nadie
                u = self.me()
                u = u if u and not u.get("anon") else None  # un perfil de solo nombre es para los mensajes: tus gustos siguen donde estaban
                return self.json(load_state(u) if u or not self.guest() else dict(EMPTY))
            if url.path == "/api/config":  # qué necesita saber la página: el botón de Google, quién eres, si administras y si eres invitado
                u = self.me()
                return self.json({"google": cfg().get("google_client_id", ""), "me": u, "admin": es_admin(u),
                                  "guest": self.guest(), "telemetria": None if self.guest() else tel_estado(), "uso": not self.guest() and bool(cfg().get("telemetria_token")),"nota": None if self.guest() else {"ruta": NOTA, "carpeta": os.path.isdir(os.path.dirname(NOTA))}, "red": "" if self.guest() else (f"http://{lan_ip()}:{RED_PORT}/" if "httpd" in LAN else "")})
            if url.path == "/api/uso":  # usuarios en el mundo: solo en este ordenador y con la clave del recolector (config.json → telemetria_token)
                clave, base = cfg().get("telemetria_token", ""), tel_url().rsplit("/v1/", 1)[0]
                if self.guest() or not clave or not base.startswith(("https://", "http://127.0.0.1")):  # la clave nunca viaja sin cifrar
                    return self.send_error(403)
                req = Request(base + "/v1/activos", headers={"Authorization": "Bearer " + clave, "User-Agent": "Brota"})
                return self.json(json.loads(urlopen(req, timeout=8).read()))
            if url.path == "/api/admin":  # el panel de administración, solo para los correos de config.json → admins
                u = self.me()
                if not es_admin(u):
                    return self.send_error(403)
                auditar("admin", usuario=u["sub"], ip=self.client_address[0], accion="ver_panel")  # el panel enseña cuentas: queda apuntado quién lo abre
                users = jload("usuarios.json", {})
                return self.json({"users": sorted(users.values(), key=lambda x: -x.get("t", 0)), "espera": jload("espera.json", []),
                                  "en_linea": sum(1 for t in list(SEEN.values()) if time.time() - t < 300),
                                  "stats": {k: {**v, "uniq": len(v["uniq"])} for k, v in jload("estadisticas.json", {}).items()}})
            if url.path == "/api/chat":
                return self.chat_get(qs)
            if url.path == "/api/muro":
                return self.muro(None)
            if url.path == "/api/media":  # fotos y notas de voz de los mensajes: solo para quien tiene perfil en este Brota
                name = qs.get("id", "")
                if not self.me() or not MEDIA.match(name) or not os.path.isfile(os.path.join(HOME, "media", name)):
                    return self.send_error(404)
                with open(os.path.join(HOME, "media", name), "rb") as f:
                    body = f.read()
                self.send_response(200)
                self.send_header("Content-Type", {"jpg": "image/jpeg", "png": "image/png", "webp": "image/webp", "webm": "audio/webm", "ogg": "audio/ogg", "m4a": "audio/mp4"}[name.rsplit(".", 1)[1]])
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
                return self.json(suggest(qs.get("q", "")[:100]))
            if url.path == "/api/video":
                return self.json(video(vid, qs.get("h") if qs.get("h") in ("1440", "2160") else "1080")) if VID.match(vid) else self.send_error(400)
            if url.path == "/api/comments":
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
            if url.path == "/api/channel":
                tab = qs.get("tab", "videos")
                if not CHAN.match(cid) or tab not in ("videos", "shorts", "streams"):
                    return self.send_error(400)
                return self.json(channel(cid, tab, min(int(qs.get("n", 30)), 60)))
            if url.path == "/api/stream":  # reproductor propio: vídeo directo, nunca hay anuncios
                if not VID.match(vid):
                    return self.send_error(400)
                part = qs.get("part")
                if part in ("v", "a"):  # alta calidad: YouTube da imagen y sonido por separado y el navegador los junta
                    h = qs.get("h") if qs.get("h") in ("1440", "2160") else "1080"  # más de 1080p solo en AV1, si la gráfica lo decodifica (NVIDIA RTX 30/40)
                    fmts = extraer(vid, h).get("requested_formats") or []  # la misma extracción que la ficha: si ya la pidió (o se precargó), no se vuelve a YouTube
                    src = [f["url"] for f in fmts if f.get("url")]
                    if len(src) < 2:  # sin imagen y sonido separados: el reproductor pasa solo a la calidad normal
                        return self.send_error(404)
                    # YouTube no sirve el enlace hasta unos segundos después (available_at): antes da 403
                    time.sleep(min(10, max(0, max(f.get("available_at") or 0 for f in fmts) - time.time())))
                    return self.chunk(src[part == "a"], "video/mp4" if part == "v" else "audio/mp4")
                else:
                    src = ytdlp("-f", "18/b[ext=mp4]/b", "-g", f"https://www.youtube.com/watch?v={vid}").strip().splitlines()
                if not src:
                    return self.send_error(404)
                self.send_response(302); self.send_header("Location", src[0]); self.end_headers()
                return
        except Exception as e:
            tel_fallo(e)
            return self.json({"error": str(e) if not self.guest() else "Algo ha fallado. Prueba otra vez."}, 500)  # a un invitado, sin rutas ni detalles del equipo
        if url.path not in STATIC:
            return self.send_error(404)
        return super().do_GET()

    def do_HEAD(self):
        if urlparse(self.path).path not in STATIC:
            return self.send_error(404)
        return super().do_HEAD()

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
        except Exception as e:
            tel_fallo(e)
        return f"brota={tok}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000"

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
                    if u:
                        users[u["sub"]]["name"] = name
                    else:
                        u = {"sub": "b-" + secrets.token_hex(8), "name": name, "email": "", "picture": "", "anon": True, "desde": now}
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
            if path == "/api/v":  # una visita a una página (la web y la app la mandan): ni cookies ni IP guardada
                visit(str(s.get("p", "/"))[:100], str(s.get("r", ""))[:300], self.client_address[0] + self.headers.get("User-Agent", ""))
                return self.json({"ok": True})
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
            if path == "/api/telemetria":  # el interruptor de «Tus datos»: solo desde este ordenador; al apagarla se borra el ID
                if self.guest():
                    return self.send_error(403)
                with DB_LOCK:
                    jsave("telemetria.json", {"activa": s.get("on") is True and bool(tel_url()), "preguntado": True})
                return self.json({"telemetria": tel_estado()})
        except ValueError as e:
            return self.json({"error": str(e)}, 400)
        except Exception as e:
            tel_fallo(e)
            return self.json({"error": str(e) if not self.guest() else "Algo ha fallado. Prueba otra vez."}, 500)  # a un invitado, sin rutas ni detalles del equipo
        if path != "/api/state":
            return self.send_error(404)
        try:  # si algo falla, la página recibe un error y avisa, en vez de una conexión cortada y un guardado perdido sin saberlo
            return self.guardar_estado(s)
        except Exception as e:
            tel_fallo(e)
            return self.json({"error": "No he podido guardar. Prueba otra vez."}, 500)

    def guardar_estado(self, s):
        s = {"history": s.get("history", [])[-500:], "liked": s.get("liked", [])[-300:],
             "blocked": s.get("blocked", []), "interests": str(s.get("interests", ""))[:300],
             "subs": s.get("subs", [])[:300], "later": s.get("later", [])[-300:],
             "hidden": s.get("hidden", [])[-500:], "skips": s.get("skips", [])[-300:], "knobs": s.get("knobs") if isinstance(s.get("knobs"), dict) else {},
             "wb": s.get("wb") if isinstance(s.get("wb"), dict) else {},
             "insights": s.get("insights") if isinstance(s.get("insights"), dict) else {},
             "lists": s.get("lists", [])[:100] if isinstance(s.get("lists"), list) else [],
             "shown": s.get("shown", [])[-30:] if isinstance(s.get("shown"), list) else [],  # lo que enseñó el Inicio: el algoritmo genético aprende de ahí
             "genes": s.get("genes") if isinstance(s.get("genes"), dict) else {},
             "rev": s.get("rev") if isinstance(s.get("rev"), int) else 0, "claude": s.get("claude") is True,
             "cursos": s.get("cursos") if isinstance(s.get("cursos"), dict) and len(json.dumps(s["cursos"])) < 200000 else {},  # lo aprendido en cada canal-curso
             "prueba": s.get("prueba") if isinstance(s.get("prueba"), dict) else None,  # el algoritmo de otra persona que estás probando
             "reglas": [{"src": str(r.get("src", ""))[:120], "t": r["t"] if isinstance(r.get("t"), int) else 0} for r in s.get("reglas", [])[:30] if isinstance(r, dict)] if isinstance(s.get("reglas"), list) else []}
        u = self.me()
        u = u if u and not u.get("anon") else None  # cada cuenta de Google, con sus gustos aparte; la nota de Obsidian es solo la del dueño del equipo
        if not u and self.guest():
            return self.json({"ok": False})  # un invitado sin cuenta guarda en su navegador, nunca aquí
        with DB_LOCK:
            rev = save_state(user_file(u) if u else "datos.json", s)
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
                                  "typing": typing, "me": u["sub"]})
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
                            "unread": sum(1 for m in msgs if m["f"] != u["sub"] and max(m["t"], m.get("d", {}).get(u["sub"], 0)) > seen and not m.get("del"))})
        return self.json(sorted(out, key=lambda x: -x["last"]["t"]))

    @staticmethod
    def visible(c, sub):  # lo tuyo siempre; lo de los demás, cuando llega su hora de entrega
        now = time.time() * 1000
        return [m for m in c["msgs"] if m["f"] == sub or m.get("d", {}).get(sub, 0) <= now]

    @staticmethod
    def save_media(data_url, kind):
        """Foto o nota de voz que llega como data: URL. Se comprueba qué es de verdad por sus primeros bytes, no por lo que dice ser."""
        raw = base64.b64decode(str(data_url).split(",", 1)[-1], validate=False)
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
        img = self.save_media(s["img"], "img") if s.get("img") else None  # fuera del candado: escribir el archivo puede tardar
        aud = self.save_media(s["aud"], "aud") if s.get("aud") else None
        try:
            return self._chat_post(s, u, img, aud)
        except Exception:
            for f in (img, aud):  # si el mensaje no se guarda, sus archivos tampoco se quedan
                if f and os.path.isfile(os.path.join(HOME, "media", f)):
                    os.remove(os.path.join(HOME, "media", f))
            raise

    def _chat_post(self, s, u, img, aud):
        alg = s["alg"] if isinstance(s.get("alg"), dict) and isinstance(s["alg"].get("alg"), dict) and len(json.dumps(s["alg"])) < 4000 else None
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
                return self.json({"ok": True, "c": cid})
            if "react" in s:  # una reacción por persona; la misma otra vez la quita
                m = find(s["react"])
                if m and s.get("e") in self.REACTIONS:
                    r = m.setdefault("r", {})
                    r.pop(u["sub"]) if r.get(u["sub"]) == s["e"] else r.__setitem__(u["sub"], s["e"])
            elif "del" in s:  # borrar para todos: solo los tuyos
                m = find(s["del"])
                if m and m["f"] == u["sub"]:
                    m.update(x="", v=None, img=None, aud=None, r={}, **{"del": True})
            elif s.get("x") or s.get("v") or img or aud or alg:
                v = s.get("v") if isinstance(s.get("v"), dict) and VID.match(str(s["v"].get("id", ""))) else None
                c["msgs"].append({"id": (c["msgs"][-1]["id"] + 1) if c["msgs"] else 1, "f": u["sub"], "t": now,
                                  "x": str(s.get("x", ""))[:2000] or ("Te mando mi algoritmo de Brota" if alg else ""), "alg": alg,
                                  "v": {k: str(v.get(k, ""))[:200] for k in ("id", "title", "channel")} if v else None,
                                  "img": img, "aud": aud, "dur": min(int(s.get("dur") or 0), 600) if aud else None,
                                  "q": s.get("q") if find(s.get("q")) else None})
                d = {k: next_batch(users[k]["lotes"]) for k in c["m"] if k != u["sub"] and users.get(k, {}).get("lotes")}
                if d:  # deliver_at: a quien eligió horas de entrega le llega en su próximo lote
                    c["msgs"][-1]["d"] = d
                c["msgs"] = c["msgs"][-2000:]
                TYPING.get(cid, {}).pop(u["sub"], None)
            c["read"][u["sub"]] = now
            jsave("chat.json", db)
        return self.json({"ok": True, "c": cid})

    # --- Publicaciones (como en X): frases de hasta 280 letras para todos los de este Brota, con vídeo, me gusta, republicar y respuestas ---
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
        with urlopen(Request(f"{src}&range={a}-{b}", headers={"User-Agent": "Mozilla/5.0"}), timeout=30) as r:
            data = r.read()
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
    ThreadingHTTPServer.allow_reuse_address = False  # en Windows, si no, dos servidores comparten el puerto sin avisar
    httpd = ThreadingHTTPServer(("127.0.0.1", port), partial(Handler, directory=BASE))
    if cfg().get("red"):
        try:
            lan(True)  # se quedó encendido la última vez
        except OSError:
            pass  # otro Brota ya tiene la red abierta
    if not MANT:  # un solo hilo de mantenimiento aunque se cree otro servidor
        MANT["hilo"] = threading.Thread(target=mantenimiento, daemon=True)
        MANT["hilo"].start()
    return httpd


MANT = {}


if __name__ == "__main__":  # desarrollo: python server.py 8091 (el 8090 es del Brota instalado)
    if sys.argv[1:2] in (["verificar"], ["entrega"]):  # sobre los datos del Brota instalado si existen
        instalado = carpeta_datos()
        if os.path.isdir(instalado):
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
    make_server(port).serve_forever()
