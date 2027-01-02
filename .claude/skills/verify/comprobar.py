# Ejecuta todas las pruebas de herramientas/ que no necesitan navegador ni Brota instalado, y resume.
# Uso, desde cualquier carpeta: python -X utf8 .claude/skills/verify/comprobar.py
import glob, os, shutil, subprocess, sys

RAIZ = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
# estas piden navegador (sano), un Brota instalado (linux), datos de otro sistema (traslado) o el binario de Rust (v1 y ventana)
FUERA = {"prueba_sano.js", "prueba_linux.py", "prueba_traslado.py", "prueba_v1_extremo.py", "prueba_ventana.py"}

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
pruebas = sorted(f for f in glob.glob(os.path.join(RAIZ, "herramientas", "prueba_*.*")) if os.path.basename(f) not in FUERA)
node, mal, saltadas = shutil.which("node"), [], 0
for f in pruebas:
    nombre = os.path.basename(f)
    if f.endswith(".js") and not node:
        print("SALTADA", nombre, "(falta node)")
        saltadas += 1
        continue
    orden = [node, f] if f.endswith(".js") else [sys.executable, "-X", "utf8", f]
    try:
        r = subprocess.run(orden, cwd=RAIZ, capture_output=True, encoding="utf-8", errors="replace", timeout=300)
        rc, salida = r.returncode, r.stdout + r.stderr
    except subprocess.TimeoutExpired:
        rc, salida = "tiempo agotado", ""
    print("BIEN" if rc == 0 else "MAL ", nombre, flush=True)
    if rc != 0:
        mal.append(nombre)
        print("\n".join(salida.splitlines()[-30:]))
print(f"{len(pruebas) - len(mal) - saltadas} bien, {len(mal)} mal, {saltadas} saltadas" + (f": {', '.join(mal)}" if mal else ""))
sys.exit(1 if mal else 0)
