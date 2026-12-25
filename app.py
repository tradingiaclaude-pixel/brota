"""Brota como programa de Windows: arranca el servidor y lo abre en su propia ventana (WebView2, que trae Windows 11).

Al abrir Brota.exe desde fuera de su carpeta de instalación, se instala solo: copia el programa a
%LOCALAPPDATA%\\Programs\\Brota, crea los accesos directos (Escritorio e Inicio) y lo registra en
«Aplicaciones instaladas» para poder desinstalarlo. «Brota.exe --desinstalar» lo quita.
En macOS y Linux no hay instalador: se abre en su ventana (pywebview) o, si no la hay, en el navegador.
En Linux, «brota --cerrar» (o «Cerrar Brota» en el menú) apaga el que esté abierto.
"""
import json, os, shutil, signal, subprocess, sys, threading, time, urllib.request, webbrowser

WINDOWS = os.name == "nt"
LINUX = sys.platform.startswith("linux")
if WINDOWS:
    import winreg


def nombrar(app, descripcion):  # el mismo instalador vale para otro programa, con su propio nombre y carpeta
    global APP, DESCRIPCION, DESTINO, EXE_DESTINO, CLAVE, ACCESOS
    APP, DESCRIPCION = app, descripcion
    if not WINDOWS:
        return
    DESTINO = os.path.join(os.environ["LOCALAPPDATA"], "Programs", APP)
    EXE_DESTINO = os.path.join(DESTINO, f"{APP}.exe")
    CLAVE = rf"Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP}"
    ACCESOS = [os.path.join(os.environ["APPDATA"], r"Microsoft\Windows\Start Menu\Programs", f"{APP}.lnk"),
               os.path.join(os.path.expanduser("~"), "Desktop", f"{APP}.lnk")]


nombrar("Brota", "Brota: vídeos, historias y mensajes con tu propio algoritmo")


def powershell(cmd):
    subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", cmd], creationflags=subprocess.CREATE_NO_WINDOW)


def cerrar_otros():  # Windows no deja sustituir ni borrar un .exe abierto: se cierran las otras ventanas del Brota INSTALADO
    # el .exe de un solo archivo son dos procesos (lanzador y programa): nunca cerrar el propio ni su lanzador.
    # Solo se cierran los que corren desde la ruta instalada: otra copia (descargada, de prueba) se queda abierta.
    # Si PowerShell no responde NO se cierra «por nombre»: cerraría también un Brota de prueba o uno que no toca. Devuelve si pudo.
    sin_ventana = subprocess.CREATE_NO_WINDOW
    q = os.path.normpath(EXE_DESTINO).replace("'", "''")
    orden = (f"Get-CimInstance Win32_Process -Filter \"Name='{APP}.exe'\" | Where-Object {{ $_.ExecutablePath -eq '{q}' "
             f"-and $_.ProcessId -ne {os.getpid()} -and $_.ProcessId -ne {os.getppid()} }} | ForEach-Object {{ $_.ProcessId }}")
    try:
        r = subprocess.run(["powershell", "-NoProfile", "-Command", orden], capture_output=True, text=True, creationflags=sin_ventana, timeout=30)
        if r.returncode == 0:
            for pid in r.stdout.split():
                if pid.isdigit():
                    subprocess.run(["taskkill", "/f", "/pid", pid], capture_output=True, creationflags=sin_ventana)
            return True
    except (OSError, subprocess.SubprocessError):
        pass
    return False


def instalar():
    if not cerrar_otros():
        import ctypes  # sin consola: el único aviso posible es una ventanita
        ctypes.windll.user32.MessageBoxW(0, f"No he podido cerrar la otra ventana de {APP}. Ciérrala y vuelve a abrir este programa.", APP, 0x10)
        return
    os.makedirs(DESTINO, exist_ok=True)
    for intento in range(40):  # Windows tarda un momento en soltar el .exe de la ventana que se acaba de cerrar
        try:
            shutil.copyfile(sys.executable, EXE_DESTINO)
            break
        except PermissionError:
            time.sleep(0.25)
    if not os.path.isfile(EXE_DESTINO) or os.path.getsize(EXE_DESTINO) != os.path.getsize(sys.executable):
        import ctypes  # sin consola: el único aviso posible es una ventanita
        ctypes.windll.user32.MessageBoxW(0, f"No he podido instalar {APP}: hay otra copia abierta que no se deja cerrar. "
                                            "Ciérrala y vuelve a abrir este programa.", APP, 0x10)
        return
    q = lambda t: str(t).replace("'", "''")  # una carpeta como «D'Angelo» no rompe la orden de PowerShell
    for lnk in ACCESOS:
        powershell(f"$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{q(lnk)}');$s.TargetPath='{q(EXE_DESTINO)}';"
                   f"$s.WorkingDirectory='{q(DESTINO)}';$s.IconLocation='{q(EXE_DESTINO)},0';$s.Description='{q(DESCRIPCION)}';$s.Save()")
    import server  # la versión sale de UN sitio, server.VERSION (la misma que version.txt, comprobado en CI): «Aplicaciones instaladas» no se queda atrás
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, CLAVE) as k:
        for nombre, valor in {"DisplayName": APP, "DisplayIcon": EXE_DESTINO, "Publisher": "Brota", "DisplayVersion": server.VERSION,
                              "InstallLocation": DESTINO, "UninstallString": f'"{EXE_DESTINO}" --desinstalar'}.items():
            winreg.SetValueEx(k, nombre, 0, winreg.REG_SZ, valor)
        winreg.SetValueEx(k, "EstimatedSize", 0, winreg.REG_DWORD, os.path.getsize(EXE_DESTINO) // 1024)
        winreg.SetValueEx(k, "NoModify", 0, winreg.REG_DWORD, 1)
    subprocess.Popen([EXE_DESTINO], cwd=DESTINO)


def desinstalar():
    cerrar_otros()
    for lnk in ACCESOS:
        if os.path.exists(lnk):
            os.remove(lnk)
    try:
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, CLAVE)
    except OSError:
        pass
    # el .exe en uso no puede borrarse a sí mismo: lo borra una consola oculta al cerrarse; tus datos (AppData\Brota) se quedan
    subprocess.Popen(f'cmd /c timeout /t 2 /nobreak >nul & rmdir /s /q "{DESTINO}"', creationflags=subprocess.CREATE_NO_WINDOW)


def ya_abierto(port, version):  # ¿contesta en ese puerto un Brota de esta misma versión? Uno más viejo se está actualizando
    try:
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(f"http://127.0.0.1:{port}/api/config", timeout=3) as r:
            return json.load(r).get("version") == version
    except (OSError, ValueError, AttributeError):
        return False


def cerrar():  # sin ventana, cerrar la pestaña no apaga Brota: esto sí
    import server
    try:
        with open(os.path.join(server.HOME, "brota.pid")) as f:
            pid = int(f.read())
        # solo si ese número sigue siendo un Brota (tras un apagón puede ser ya de otro programa)
        if pid == os.getpid() or os.path.basename(os.readlink(f"/proc/{pid}/exe").split(" (deleted)")[0]) != os.path.basename(sys.executable):
            return
        os.kill(pid, signal.SIGTERM)
        for _ in range(100):  # hasta que suelte el puerto, para poder abrirlo otra vez enseguida
            os.kill(pid, 0)
            time.sleep(0.1)
    except (OSError, ValueError):
        pass


def abrir(ruta=""):  # ruta: la página en la que abrir («#/watch/…»), si lo pide la terminal
    import server
    port = server.PORT
    if LINUX and server.FROZEN:
        if ya_abierto(port, server.VERSION):  # abrirlo otra vez solo enseña el que hay: no deja otro programa esperando
            webbrowser.open(f"http://localhost:{port}/{ruta}")
            return
        signal.signal(signal.SIGTERM, lambda *_: server.salir())  # al cerrarlo (o la sesión) acaba de guardar antes de salir
    listo = threading.Event()

    def coger_puerto():  # mientras la ventana viva: si otro Brota tiene el puerto, se coge en cuanto lo suelte
        intento = 0
        try:
            while True:
                try:
                    httpd = server.make_server(port)
                except OSError:
                    intento += 1
                    if intento == 40:  # 10 s ocupado: la ventana se abre usando ese y aquí se sigue intentando
                        listo.set()
                    time.sleep(0.25 if intento < 40 else 1)
                    continue
                threading.Thread(target=httpd.serve_forever, daemon=True).start()
                if LINUX:
                    with open(os.path.join(server.HOME, "brota.pid"), "w") as f:
                        f.write(str(os.getpid()))
                return
        finally:
            listo.set()

    # al actualizar, la ventana vieja tarda un momento en soltar el puerto. Rendirse dejaba a la nueva sin servidor y en blanco
    # en cuanto la vieja se cerraba (21/11/2026, y el 23/12/2026 tras más de 10 s)
    threading.Thread(target=coger_puerto, daemon=True).start()
    listo.wait()
    server.fase("servidor_listo")
    # portátiles con Intel y NVIDIA: que la ventana (vídeo y animaciones) vaya por la NVIDIA, no por la gráfica integrada
    os.environ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = ("--force_high_performance_gpu " + os.environ.get("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "")).strip()
    url = f"http://localhost:{port}/{ruta}"
    try:
        import webview
        webview.settings["ALLOW_DOWNLOADS"] = True  # «Descargar tus datos» y la copia de la clave de cifrado se guardan como archivos
        ventana = webview.create_window(APP, url, width=1440, height=900, min_size=(900, 600), background_color="#000000")
        try:
            ventana.events.loaded += lambda: server.fase("ventana_lista")
        except Exception:  # apuntar el tiempo nunca deja sin ventana
            server.registrar("medir la ventana")
        webview.start(private_mode=False, storage_path=os.path.join(server.HOME, "ventana"))  # guarda ajustes y «Seguir viendo»
    except Exception:  # sin ventana (un Linux sin pywebview o sin GTK/Qt): Brota en el navegador de siempre
        webbrowser.open(url)
        threading.Event().wait()
    else:
        server.salir()  # ventana cerrada: se sale ya, para soltar el puerto


if __name__ == "__main__":
    ruta = sys.argv[sys.argv.index("--ir") + 1] if "--ir" in sys.argv[1:-1] else ""
    ruta = ruta if ruta.startswith("#/") else ""
    if sys.argv[1:2] and sys.argv[1] not in ("--desinstalar", "--cerrar", "--ir"):
        import terminal
        if sys.argv[1] in terminal.ORDENES:  # «brota buscar …», «brota mcp»
            sys.exit(terminal.main(sys.argv[1:]))
    if WINDOWS and "--desinstalar" in sys.argv:
        desinstalar()
    elif LINUX and "--cerrar" in sys.argv:
        cerrar()
    elif WINDOWS and getattr(sys, "frozen", False) and os.path.normcase(sys.executable) != os.path.normcase(EXE_DESTINO) and not os.environ.get("BROTA_SIN_INSTALAR") and not os.environ.get("BROTA_HOME"):
        instalar()  # primer arranque desde Descargas o desde dist: se instala y abre la copia instalada
    else:
        abrir(ruta)
