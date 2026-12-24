#!/usr/bin/env python3
"""Usa Brota de verdad en el Firefox de Mint, dentro de una pantalla virtual (solo en el contenedor del CI).

  interfaz.py <Brota> <carpeta de capturas> <x11|wayland>

Lo marcado MAL hace fallar; lo marcado «sin comprobar» depende de YouTube, que suele cerrar la puerta a los servidores.
"""
import glob, os, subprocess, sys, tempfile, time

from selenium import webdriver
from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.support.ui import WebDriverWait

PUERTO = 8094
URL = f"http://127.0.0.1:{PUERTO}/"
programa, capturas, sistema = sys.argv[1:4]
casa = tempfile.mkdtemp(prefix="brota-interfaz-")
descargas = os.path.join(casa, "descargas")
os.makedirs(descargas)
video = os.path.join(casa, "prueba.mp4")
subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=25", "-f", "lavfi", "-i", "sine=frequency=440",
                "-t", "90", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", video], check=True)
# Brota sin pantalla: deja solo el servidor; la ventana la pone este Firefox
env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
env.update(BROTA_HOME=os.path.join(casa, "datos"), BROTA_PORT=str(PUERTO), BROWSER="true")
fallos, brota = [], None


def mira(que, prueba, obligatoria=True):
    try:
        bien = bool(prueba())
        detalle = ""
    except Exception as e:
        bien, detalle = False, f"  ({type(e).__name__}: {str(e).splitlines()[0][:150] if str(e) else ''})"
    print(f"{'bien' if bien else 'MAL ' if obligatoria else 'sin comprobar'} [{sistema}] {que}{detalle}", flush=True)
    if not bien and obligatoria:
        fallos.append(que)
    return bien


def arrancar():
    global brota
    brota = subprocess.Popen([programa], env=env)
    for _ in range(60):
        if subprocess.run(["curl", "-fs", "-o", "/dev/null", URL + "api/config"]).returncode == 0:
            return True
        time.sleep(0.5)
    return False


def foto(nombre):
    ruta = os.path.join(capturas, f"{sistema}-{nombre}.png")
    subprocess.run(["grim", ruta] if sistema == "wayland" else ["import", "-window", "root", ruta], check=False)


mira("Brota arranca", arrancar)
opciones = webdriver.FirefoxOptions()
if os.path.exists("/usr/lib/firefox/firefox"):
    opciones.binary_location = "/usr/lib/firefox/firefox"
for k, v in {"browser.download.folderList": 2, "browser.download.dir": descargas, "browser.download.useDownloadDir": True,
             "media.autoplay.default": 0, "full-screen-api.warning.timeout": 0}.items():
    opciones.set_preference(k, v)
d = webdriver.Firefox(options=opciones)
d.set_window_size(1400, 860)
espera = WebDriverWait(d, 30)
js = d.execute_script


def esperar(condicion):
    return espera.until(lambda _: condicion())


def uno(selector):
    return d.find_element(By.CSS_SELECTOR, selector)


def pedir(ruta, cuerpo):
    return d.execute_async_script("const [r, b, fin] = arguments; fetch(r, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(b)})"
                                  ".then(x => x.json()).then(fin, e => fin({error: String(e)}))", ruta, cuerpo)


def bienvenida():
    d.get(URL)
    for b in esperar(lambda: d.find_elements(By.CSS_SELECTOR, ".onb .chip"))[:3]:
        b.click()
    uno("#onbGo").click()
    return esperar(lambda: not d.find_elements(By.CSS_SELECTOR, ".onb"))


mira("la ventana abre y la bienvenida funciona", bienvenida)
foto("inicio")

canal = {}


def subir():
    yo = pedir("/api/perfil", {"name": "Prueba"})["me"]["sub"]
    pedir("/api/canalb", {"crear": {"name": "Canal de prueba"}})
    d.get(URL)
    # el archivo se sube como lo hace la página: PUT con el fichero tal cual
    js("const i = document.createElement('input'); i.type = 'file'; i.id = 'f'; document.body.append(i)")
    uno("#f").send_keys(video)
    r = d.execute_async_script("const fin = arguments[0]; fetch('/api/subir', {method: 'PUT', body: document.getElementById('f').files[0]}).then(r => r.json()).then(fin)")
    pedir("/api/canalb", {"video": {"archivo": r["archivo"], "title": "Carta de ajuste", "dur": 90}})
    canal.update(sub=yo, video=r["archivo"].split(".")[0])
    return True


mira("subir un vídeo a tu canal", subir)


def reproduce():
    d.get(f"{URL}#/bv/{canal['sub']}/{canal['video']}")
    esperar(lambda: d.find_elements(By.CSS_SELECTOR, "#main video"))
    js("const v = document.querySelector('#main video'); v.play()")
    return esperar(lambda: js("return document.querySelector('#main video').currentTime > 2"))


mira("el vídeo se reproduce (H.264 y AAC)", reproduce)
foto("video")


def completa():
    ActionChains(d).double_click(uno("#main video")).perform()
    esperar(lambda: js("return !!document.fullscreenElement"))
    time.sleep(1)
    foto("pantalla-completa")
    ActionChains(d).double_click(uno("#main video")).perform()
    return esperar(lambda: js("return !document.fullscreenElement"))


mira("pantalla completa: entra y sale", completa)


def youtube():
    d.get(URL + "#/watch/aqz-KE-bpKQ")  # Big Buck Bunny
    time.sleep(20)
    foto("youtube")
    js("location.hash = '#/'")
    esperar(lambda: d.find_elements(By.ID, "mini"))
    foto("mini")
    return True


mira("mini reproductor (necesita que YouTube deje reproducir aquí)", youtube, obligatoria=False)


def actualizaciones():
    d.get(URL + "#/settings")
    boton = esperar(lambda: d.find_elements(By.ID, "actBuscar"))[0]
    js("arguments[0].scrollIntoView({block: 'center'})", boton)
    antes = js("return document.getElementById('main').innerText")
    boton.click()
    esperar(lambda: js("return document.getElementById('main').innerText") != antes and uno("#actBuscar").is_enabled())
    foto("actualizaciones")
    return True


mira("«Buscar actualizaciones» contesta", actualizaciones)


def descarga():
    js("exportData()")
    return esperar(lambda: [f for f in glob.glob(descargas + "/*.json") if os.path.getsize(f)])


mira("descargar tus datos deja el archivo", descarga)


def reabrir():
    subprocess.run([programa, "--cerrar"], env=env, check=True, timeout=30)
    brota.wait(20)
    if not arrancar():
        return False
    d.get(URL + f"#/bcanal/{canal['sub']}")
    return esperar(lambda: "Carta de ajuste" in uno("#main").text)


mira("cerrar del todo y volver a abrir conserva tus cosas", reabrir)
foto("reabierto")
d.quit()
subprocess.run([programa, "--cerrar"], env=env, check=False, timeout=30)
try:
    brota.wait(20)
except subprocess.TimeoutExpired:
    brota.kill()
sys.exit(f"Fallan {len(fallos)}" if fallos else 0)
