"""Pasa `prueba_abrir.py`, sin cambiarle una línea, contra el programa de Rust (Linux).

Uso: python herramientas/abrir_contra_rust.py <brota-app>
La prueba abre app.py sin ventana y con un navegador de mentira. Aquí, en su lugar, se abre el de Rust igual: sin pantalla y con
un `BROWSER` que solo apunta la dirección. El Brota que ya tenía el puerto sigue siendo el de Python.
"""
import os, sys

AQUI = os.path.dirname(os.path.abspath(__file__))
PRUEBA = os.path.join(AQUI, "prueba_abrir.py")
RUST = f"""
import json, os, sys
casa, reg = os.environ["BROTA_HOME"], sys.argv[1]
with open(os.path.join(casa, "config.json"), "w") as f:
    json.dump({{"ytdlp_ok": False}}, f)  # la prueba no baja nada
navegador = os.path.join(casa, "navegador")
with open(navegador, "w") as f:
    f.write('#!/bin/sh\\necho "$1" >> ' + reg + '\\n')
os.chmod(navegador, 0o755)
fuera = ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET")
e = {{k: v for k, v in os.environ.items() if k not in fuera}}
e.update(BROWSER=navegador, XDG_RUNTIME_DIR=casa, DBUS_SESSION_BUS_ADDRESS="disabled:")
os.execve({os.path.abspath(sys.argv[1])!r}, ["brota-app"], e)
"""
with open(PRUEBA, encoding="utf-8") as f:
    codigo = f.read()
marca = "\nMAL = []\n"
if codigo.count(marca) != 1 or "\nAPP = " not in codigo:
    sys.exit("prueba_abrir.py ha cambiado de forma: hay que mirar este guion")
antes, despues = codigo.split("\n\ndef ok(", 1)
sys.argv = [PRUEBA]
exec(compile(antes + f"\nAPP = {RUST!r}\n\n\ndef ok(" + despues, PRUEBA, "exec"), {"__name__": "__main__", "__file__": PRUEBA})
