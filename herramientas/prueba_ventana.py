"""La ventana de Brota en Rust, abierta de verdad: aparece, pinta la página, no se repite y se vuelve a abrir enseguida.

Uso: python herramientas/prueba_ventana.py <programa> [captura.ppm]
En Linux, dentro de xvfb-run: nunca en el escritorio de nadie. Carpetas y puerto propios, y nada de YouTube: sin perfil, Brota
enseña la bienvenida. Falla si la ventana no aparece o si sale en blanco.
"""
import ctypes, json, os, shutil, signal, socket, subprocess, sys, tempfile, time, urllib.request

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROGRAMA, PUERTO, WINDOWS = os.path.abspath(sys.argv[1]), 8095, os.name == "nt"
CAPTURA = sys.argv[2] if len(sys.argv) > 2 else None
sys.stdout.reconfigure(encoding="utf-8", errors="replace")
casa = tempfile.mkdtemp(prefix="brota-ventana-")
datos = os.path.join(casa, "datos")
os.makedirs(datos)
with open(os.path.join(datos, "config.json"), "w") as f:
    json.dump({"ytdlp_ok": False}, f)  # la prueba no baja nada
# nada del escritorio de quien la ejecuta: ni su pantalla Wayland, ni sus avisos
entorno = {k: v for k, v in os.environ.items() if k not in ("LD_LIBRARY_PATH", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DBUS_SESSION_BUS_ADDRESS")}
if os.name != "nt":
    os.mkdir(os.path.join(casa, "run"), 0o700)
    entorno.update(XDG_RUNTIME_DIR=os.path.join(casa, "run"), GDK_BACKEND="x11", DBUS_SESSION_BUS_ADDRESS="disabled:")
entorno.update(BROTA_HOME=datos, BROTA_PORT=str(PUERTO), BROTA_SIN_INSTALAR="1", PYTHONUTF8="1")
lanzados, fallos = [], []

if WINDOWS:
    from ctypes import wintypes as t
    u, g = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("gdi32")
    u.SetProcessDPIAware()
    AVISO = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
    u.GetWindowDC.restype, u.GetWindowDC.argtypes = t.HDC, [t.HWND]
    u.ReleaseDC.argtypes = [t.HWND, t.HDC]
    u.PrintWindow.argtypes = [t.HWND, t.HDC, t.UINT]
    u.PostMessageW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM]
    u.GetForegroundWindow.restype = t.HWND
    g.CreateCompatibleDC.restype, g.CreateCompatibleDC.argtypes = t.HDC, [t.HDC]
    g.CreateCompatibleBitmap.restype, g.CreateCompatibleBitmap.argtypes = t.HBITMAP, [t.HDC, ctypes.c_int, ctypes.c_int]
    g.SelectObject.argtypes = [t.HDC, t.HGDIOBJ]
    g.DeleteObject.argtypes, g.DeleteDC.argtypes = [t.HGDIOBJ], [t.HDC]
    g.GetDIBits.argtypes = [t.HDC, t.HBITMAP, t.UINT, t.UINT, ctypes.c_void_p, ctypes.c_void_p, t.UINT]

    def ventanas(titulo="Brota"):
        hay = []

        def una(h, _):
            x = ctypes.create_unicode_buffer(99)
            u.GetWindowTextW(h, x, 99)
            clase = ctypes.create_unicode_buffer(99)
            u.GetClassNameW(h, clase, 99)
            if u.IsWindowVisible(h) and x.value == titulo and (clase.value.startswith("brota-") or clase.value == "#32770"):
                hay.append((h, clase.value))
            return True
        u.EnumWindows(AVISO(una), 0)
        return [h for h, c in hay if c != "#32770"]

    def foto(h):
        r = t.RECT()
        u.GetWindowRect(h, ctypes.byref(r))
        an, al = r.right - r.left, r.bottom - r.top
        dc = u.GetWindowDC(h)
        mem, bmp = g.CreateCompatibleDC(dc), g.CreateCompatibleBitmap(dc, an, al)
        g.SelectObject(mem, bmp)
        u.PrintWindow(h, mem, 2)  # 2: también lo que pinta la tarjeta gráfica (WebView2)
        cab = (ctypes.c_uint32 * 11)(40, an, (1 << 32) - al, 1 | 32 << 16)
        px = ctypes.create_string_buffer(an * al * 4)
        g.GetDIBits(mem, bmp, 0, al, px, cab, 0)
        g.DeleteObject(bmp), g.DeleteDC(mem), u.ReleaseDC(h, dc)
        return an, al, px.raw

    def tapar(h):
        u.ShowWindow(h, 6)  # minimizada
        return lambda: None

    def al_frente(h):
        return not u.IsIconic(h) and u.GetForegroundWindow() == h

    def cerrar(h):
        u.PostMessageW(h, 0x10, 0, 0)  # WM_CLOSE, como la X
else:
    X = ctypes.CDLL("libX11.so.6")
    V, L = ctypes.c_void_p, ctypes.c_ulong
    X.XOpenDisplay.restype = V
    X.XDefaultRootWindow.restype, X.XDefaultRootWindow.argtypes = L, [V]
    X.XQueryTree.argtypes = [V, L] + [ctypes.POINTER(L)] * 2 + [ctypes.POINTER(ctypes.POINTER(L)), ctypes.POINTER(ctypes.c_uint)]
    X.XFetchName.argtypes = [V, L, ctypes.POINTER(ctypes.c_char_p)]
    X.XGetImage.restype, X.XGetImage.argtypes = V, [V, L, ctypes.c_int, ctypes.c_int, ctypes.c_uint, ctypes.c_uint, L, ctypes.c_int]
    X.XInternAtom.restype, X.XInternAtom.argtypes = L, [V, ctypes.c_char_p, ctypes.c_int]
    X.XCreateSimpleWindow.restype, X.XCreateSimpleWindow.argtypes = L, [V, L] + [ctypes.c_int] * 2 + [ctypes.c_uint] * 3 + [L, L]
    X.XGetWindowAttributes.argtypes = [V, L, V]
    X.XSendEvent.argtypes = [V, L, ctypes.c_int, ctypes.c_long, V]
    for f in (X.XMapRaised, X.XDestroyWindow):
        f.argtypes = [V, L]
    X.XSync.argtypes = [V, ctypes.c_int]
    CALLA = ctypes.CFUNCTYPE(ctypes.c_int, V, V)(lambda *_: 0)  # una ventana que se cierra mientras se mira no es un fallo
    X.XSetErrorHandler(CALLA)
    D = X.XOpenDisplay(None)
    if not D:
        sys.exit("No hay pantalla: ejecuta esta prueba con xvfb-run.")
    D = V(D)
    RAIZ = X.XDefaultRootWindow(D)

    class Datos(ctypes.Structure):  # XWindowAttributes
        _fields_ = [(n, ctypes.c_int) for n in ("x", "y", "an", "al", "borde", "prof")] + [("visual", V), ("raiz", L)] + [(n, ctypes.c_int) for n in ("clase", "bg", "wg", "bs")] + [("bp", L), ("bx", L), ("su", ctypes.c_int), ("cm", L), ("mi", ctypes.c_int), ("estado", ctypes.c_int), ("resto", ctypes.c_char * 64)]

    def medidas(w):
        a = Datos()
        return a if X.XGetWindowAttributes(D, w, ctypes.byref(a)) else None

    def apiladas():  # de la de más atrás a la de más adelante
        r, p, hijos, n = L(), L(), ctypes.POINTER(L)(), ctypes.c_uint()
        X.XSync(D, 0)
        X.XQueryTree(D, RAIZ, r, p, hijos, n)
        return [hijos[i] for i in range(n.value)]

    def ventanas():
        hay = []
        for w in apiladas():
            nombre, a = ctypes.c_char_p(), medidas(w)
            if a and a.estado == 2 and a.an >= 600 and X.XFetchName(D, w, nombre) and nombre.value == b"Brota":
                hay.append(w)
        return hay

    def foto(w):
        a = medidas(w)
        im = a and X.XGetImage(D, w, 0, 0, a.an, a.al, L(-1 & 0xffffffff), 2)
        if not im:
            return 0, 0, b""
        datos_px = ctypes.cast(im + 16, ctypes.POINTER(V))[0]  # XImage.data
        return a.an, a.al, ctypes.string_at(datos_px, a.an * a.al * 4)

    def tapar(w):
        otra = X.XCreateSimpleWindow(D, RAIZ, 0, 0, 1600, 1000, 0, 0, 0xFF0000)
        X.XMapRaised(D, otra)
        X.XSync(D, 0)
        return lambda: (X.XDestroyWindow(D, otra), X.XSync(D, 0))

    def al_frente(w):
        visibles = [x for x in apiladas() if (medidas(x) or Datos()).estado == 2]
        return bool(visibles) and visibles[-1] == w

    def cerrar(w):
        ev = (ctypes.c_long * 24)()
        ev[0], ev[4], ev[5], ev[6], ev[7] = 33, w, X.XInternAtom(D, b"WM_PROTOCOLS", 0), 32, X.XInternAtom(D, b"WM_DELETE_WINDOW", 0)
        X.XSendEvent(D, w, 0, 0, ev)
        X.XSync(D, 0)


def colores(h):  # cuántos colores distintos se ven: una ventana en blanco (o negra) tiene uno o dos
    an, al, px = foto(h)
    return len({px[i:i + 3] for i in range(0, len(px) - 3, 4 * 7)}), (an, al, px)


def abrir(*a, **mas):
    extra = {} if WINDOWS else {"start_new_session": True}
    salida = open(os.path.join(casa, f"salida{len(lanzados)}.txt"), "wb")
    p = subprocess.Popen([PROGRAMA, *a], env={**entorno, **mas}, stdout=salida, stderr=salida, **extra)
    p.salida = salida.name
    lanzados.append(p)
    return p


def espera(que, segundos=40):
    fin = time.time() + segundos
    while time.time() < fin:
        x = que()
        if x:
            return x
        time.sleep(.05)
    return que()


def exige(que, ok, detalle=""):
    print("bien " if ok else "MAL  ", que, "" if ok else detalle, flush=True)
    if not ok:
        fallos.append(que)
    return ok


def acaba(p, segundos):
    try:
        p.wait(segundos)
        return True
    except subprocess.TimeoutExpired:
        return False


def quedan(p):  # lo que siga vivo de lo que abrió (los procesos de la página también)
    if p.poll() is None or WINDOWS:
        return p.returncode is None
    try:
        os.killpg(p.pid, 0)
        return True
    except ProcessLookupError:
        return False


def registro():
    try:
        with open(os.path.join(datos, "brota.log"), encoding="utf-8") as f:
            return f.read()
    except OSError:
        return ""


def config(puerto=PUERTO):
    try:
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(f"http://127.0.0.1:{puerto}/api/config", timeout=3) as r:
            return json.load(r)
    except (OSError, ValueError):
        return {}


def guardado(carpeta):  # lo que WebKitGTK ha guardado de la página (localStorage)
    import glob, sqlite3
    for f in glob.glob(os.path.join(carpeta, "ventana", "**", "*localstorage*"), recursive=True):
        if os.path.isfile(f) and not f.endswith(("-wal", "-shm")):
            copia = tempfile.mkdtemp(dir=casa)
            for fin in ("", "-wal"):
                if os.path.exists(f + fin):
                    shutil.copy(f + fin, os.path.join(copia, "x" + fin))
            try:
                with sqlite3.connect(os.path.join(copia, "x")) as c:
                    d = {k: v.decode("utf-16-le") if isinstance(v, bytes) else v for k, v in c.execute("SELECT key, value FROM ItemTable")}
            except sqlite3.Error:
                continue
            if d:
                return d
    return {}


def aparece(que, p, desde, plazo=40):
    """La ventana sale y la página se pinta. Devuelve la ventana."""
    hay = espera(ventanas, plazo)
    t_ventana = time.time() - desde
    if not exige(f"{que}: aparece la ventana ({t_ventana:.1f} s)", hay, f"código {p.poll()}, dice: {open(p.salida, encoding='utf-8', errors='replace').read()[-600:]}\n{registro()[-600:]}"):
        return None
    pintada = espera(lambda: colores(hay[0])[0] > 40, 30)
    exige(f"{que}: y enseña la página ({time.time() - desde:.1f} s)", pintada, f"{colores(hay[0])[0]} colores\n{registro()[-600:]}")
    return hay[0]


ajeno = None
try:
    t0 = time.time()
    uno = abrir()
    v = aparece("la primera vez", uno, t0)
    exige("el registro apunta cuánto ha tardado", espera(lambda: "ventana_lista" in registro(), 20), registro())
    if v:
        if CAPTURA:
            time.sleep(1)
            an, al, px = foto(v)
            with open(CAPTURA, "wb") as f:
                f.write(b"P6 %d %d 255\n" % (an, al) + b"".join(bytes((px[i + 2], px[i + 1], px[i])) for i in range(0, len(px), 4)))
        destapar = tapar(v)
        exige("(otra ventana la tapa)", espera(lambda: not al_frente(v), 5))
        t0 = time.time()
        dos = abrir()
        exige("abrirlo otra vez no deja otro programa", acaba(dos, 15) and dos.returncode == 0 and len(ventanas()) == 1, f"código {dos.poll()}, {len(ventanas())} ventanas")
        exige(f"y trae al frente la que hay ({time.time() - t0:.1f} s)", espera(lambda: al_frente(v), 10))
        destapar()

        cerrar(v)
        t0 = time.time()
        tres = abrir()  # sin esperar a que el primero acabe
        v = aparece("nada más cerrarlo", tres, t0)
        exige("la X cierra Brota del todo", espera(lambda: not quedan(uno), 15))
        if v:
            cerrar(v)
        exige("y se cierra", espera(lambda: not quedan(tres), 15))

    # Blackwell tiene su propio Brota en el puerto, sin ventana
    ajeno = subprocess.Popen([sys.executable, os.path.join(REPO, "server.py"), str(PUERTO)], env=entorno, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    exige("(otro Brota, sin ventana, tiene el puerto)", espera(config, 30))
    t0 = time.time()
    cuatro = abrir()
    v = aparece("con el puerto cogido por otro Brota", cuatro, t0)
    exige("sin esperar a que lo suelte", v and time.time() - t0 < 8, f"{time.time() - t0:.1f} s")
    ajeno.kill()
    ajeno.wait()
    exige("si el otro se cierra, este se queda con el puerto", espera(config, 10) and cuatro.poll() is None)
    if v:
        cerrar(v)
    exige("y al cerrar la ventana no queda nada", espera(lambda: not quedan(cuatro), 15))

    with socket.socket() as s:  # un programa que no es Brota
        if not WINDOWS:
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)  # quedan conexiones recién cerradas
        s.bind(("127.0.0.1", PUERTO))
        s.listen(50)
        t0 = time.time()
        cinco = abrir()
        v = aparece("con el puerto cogido por otro programa", cinco, t0)
        exige("sale en otro puerto, siempre el mismo", espera(lambda: config(PUERTO + 10000), 10))
    exige("y cuando el otro lo suelta, también en el de siempre", espera(config, 10))
    if v:
        cerrar(v)
    exige("y se cierra", espera(lambda: not quedan(cinco), 15))

    if not WINDOWS:
        # lo que la página guardó en el navegador pasa a la ventana, una vez y sin pisar lo nuevo
        casa2 = os.path.join(casa, "traspaso")
        os.makedirs(casa2)
        for n, t in (("config.json", {"ytdlp_ok": False}), ("datos.json", {"subs": [], "history": [{"id": "inventado01", "title": "Vídeo inventado"}]})):
            with open(os.path.join(casa2, n), "w") as f:
                json.dump(t, f)
        falso = f"{sys.executable} {os.path.join(REPO, 'herramientas', 'navegador_falso.py')}"
        lanza = os.path.join(casa, "otro-navegador")
        with open(lanza, "w") as f:
            f.write(f'#!/bin/sh\nexec {falso} "$1" "{casa}/perfil.json"\n')
        os.chmod(lanza, 0o755)

        def perfil(**d):
            with open(os.path.join(casa, "perfil.json"), "w") as f:
                json.dump({k: v if isinstance(v, str) else json.dumps(v) for k, v in d.items()}, f)

        def con_ventana(que, *a):
            p = abrir(*a, BROTA_HOME=casa2, BROWSER=lanza)
            v = aparece(que, p, time.time())
            espera(lambda: guardado(casa2).get("progress"), 30)
            time.sleep(1)
            if v:
                cerrar(v)
            exige(f"{que}: se cierra", espera(lambda: not quedan(p), 15))
            return guardado(casa2)
        perfil(**{"progress": {"aaaaaaaaaaa": {"t": 70, "d": 600, "at": 2000}}, "searches": ["gatos"], "watchtime": {"2026-12-30": 50}, "mode": "embed", "sinAnuncios": "1", "fuentes": "1",
                  "brota-algoritmo": {"genes": {"marca": 7}, "shown": ["inventado01"]}, "brota-e2e-7": "privada", "brota": {"subs": ["viejo"]}})
        g = con_ventana("con datos del navegador")
        exige("están por dónde ibas, búsquedas, minutos, algoritmo y ajustes", json.loads(g.get("progress", "{}")).get("aaaaaaaaaaa", {}).get("t") == 70 and json.loads(g.get("searches", "[]")) == ["gatos"]
              and json.loads(g.get("watchtime", "{}")).get("2026-12-30") == 50 and json.loads(g.get("brota-algoritmo", "{}")).get("genes", {}).get("marca") == 7 and g.get("mode") == "embed", str(g)[:900])
        exige("y no la clave de los mensajes ni la copia vieja", "brota-e2e-7" not in g and "brota" not in g, str(list(g)))
        exige("datos.json sigue con su historial", "inventado01" in open(os.path.join(casa2, "datos.json"), encoding="utf-8").read())
        # igual si 127.0.0.1 lo tiene el Brota de Blackwell
        casa2 = os.path.join(casa, "traspaso2")
        shutil.copytree(os.path.join(casa, "traspaso"), casa2, ignore=shutil.ignore_patterns("ventana", "*.lock", "*.pid"))
        ajeno = subprocess.Popen([sys.executable, os.path.join(REPO, "server.py"), str(PUERTO)], env=entorno, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        espera(config, 30)
        g = con_ventana("con datos del navegador y otro Brota en el puerto")
        exige("también llegan", json.loads(g.get("progress", "{}")).get("aaaaaaaaaaa", {}).get("t") == 70 and g.get("mode") == "embed", str(g)[:900])
        ajeno.kill()
        ajeno.wait()
        casa2 = os.path.join(casa, "traspaso")
        os.remove(os.path.join(casa, "perfil.json"))  # si volviera a preguntar, el navegador falso lo diría
        con_ventana("la segunda vez")
        exige("la segunda vez no abre el navegador", not os.path.exists(os.path.join(casa, "perfil.json.falta")))
        perfil(progress={"aaaaaaaaaaa": {"t": 5, "d": 600, "at": 1000}, "bbbbbbbbbbb": {"t": 9, "d": 90, "at": 1500}}, mode="native", searches=["perros", "gatos"], watchtime={"2026-12-30": 20})
        g = con_ventana("repetido a mano", "--traer-del-navegador")
        pr = json.loads(g.get("progress", "{}"))
        exige("lo viejo no pisa lo nuevo y lo que falta se añade", pr.get("aaaaaaaaaaa", {}).get("t") == 70 and pr.get("bbbbbbbbbbb", {}).get("t") == 9 and g.get("mode") == "embed"
              and json.loads(g["searches"]) == ["gatos", "perros"] and json.loads(g["watchtime"])["2026-12-30"] == 50, str(g)[:900])

        # sin WebKitGTK: un archivo que no es una biblioteca ocupa su sitio
        falsa, apuntes, navegador = os.path.join(casa, "lib"), os.path.join(casa, "navegador.log"), os.path.join(casa, "navegador")
        os.makedirs(falsa)
        for n in ("libwebkit2gtk-4.1.so.0", "libwebkit2gtk-4.0.so.37"):
            open(os.path.join(falsa, n), "w").close()
        with open(navegador, "w") as f:
            f.write(f'#!/bin/sh\necho "$1" >> "{apuntes}"\nenv > "{casa}/entorno.txt"\n')
        os.chmod(navegador, 0o755)
        seis = abrir("--ir", "#/library", LD_LIBRARY_PATH=falsa, BROWSER=navegador)
        exige("sin WebKitGTK, se abre en el navegador", espera(lambda: os.path.exists(apuntes), 20) and open(apuntes).read().strip() == f"http://localhost:{PUERTO}/#/library")
        exige("el navegador no hereda los apaños de la ventana", "WEBKIT_DISABLE" not in open(os.path.join(casa, "entorno.txt")).read())
        exige("y dice qué falta y cómo ponerlo", espera(lambda: "sudo apt install libwebkit2gtk-4.1-0" in open(seis.salida, encoding="utf-8").read(), 5), open(seis.salida, encoding="utf-8").read())
        exige("--cerrar lo apaga", acaba(abrir("--cerrar"), 20) and espera(lambda: not quedan(seis), 5))
finally:
    if ajeno and ajeno.poll() is None:
        ajeno.kill()
    for p in lanzados:  # solo lo que ha abierto esta prueba
        try:
            p.kill() if WINDOWS else os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
print("todo bien" if not fallos else f"{len(fallos)} MAL")
sys.exit(1 if fallos else 0)
