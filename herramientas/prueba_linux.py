"""Lo que se rompía del programa de Linux: el navegador heredaba las bibliotecas de Brota, abrirlo dos veces dejaba otro
programa esperando, no había forma de cerrarlo y tardaba un minuto en poder abrirse otra vez.
Uso: python3 herramientas/prueba_linux.py <programa Brota ya compilado>. Solo Linux; usa carpeta y puerto propios."""
import json, os, signal, subprocess, sys, tempfile, time, urllib.request

PROGRAMA, PUERTO, fallos = os.path.abspath(sys.argv[1]), 8094, []
casa = tempfile.mkdtemp(prefix="brota-linux-")
apuntes = os.path.join(casa, "navegador.log")
navegador = os.path.join(casa, "navegador")  # hace de navegador: apunta la dirección y lo que hereda
with open(navegador, "w") as f:
    f.write(f'#!/bin/sh\necho "$1 LD=$LD_LIBRARY_PATH" >> "{apuntes}"\n')
os.chmod(navegador, 0o755)
entorno = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY", "LD_LIBRARY_PATH")}
entorno.update(BROTA_HOME=os.path.join(casa, "datos"), BROTA_PORT=str(PUERTO), BROWSER=navegador)
lanzados = []


def abrir(*a):
    p = subprocess.Popen([PROGRAMA, *a], env=entorno, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    lanzados.append(p)
    return p


def responde(segundos):
    fin = time.time() + segundos
    while time.time() < fin:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{PUERTO}/api/config", timeout=2) as r:
                return "version" in json.load(r)
        except OSError:
            time.sleep(0.2)
    return False


def acaba(p, segundos):
    try:
        p.wait(segundos)
        return True
    except subprocess.TimeoutExpired:
        return False


def veces():
    time.sleep(1)
    return open(apuntes).read().splitlines() if os.path.exists(apuntes) else []


def exige(que, ok, detalle=""):
    print("bien " if ok else "MAL  ", que, "" if ok else detalle)
    if not ok:
        fallos.append(que)


try:
    uno = abrir()
    exige("arranca y responde", responde(40))
    v = veces()
    exige("abre el navegador sin pasarle sus bibliotecas", len(v) == 1 and v[0].endswith(" LD="), v)
    dos = abrir()
    exige("abrirlo otra vez enseña el que hay y no deja otro programa", acaba(dos, 30) and len(veces()) == 2 and uno.poll() is None, veces())
    exige("--cerrar termina", acaba(abrir("--cerrar"), 30))
    exige("--cerrar apaga Brota", acaba(uno, 10) and not responde(1))
    tres = abrir()
    exige("se puede volver a abrir enseguida", responde(8))
finally:
    for p in lanzados:  # cada uno con su propio grupo de procesos: solo lo que ha abierto esta prueba
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
sys.exit(1 if fallos else 0)
