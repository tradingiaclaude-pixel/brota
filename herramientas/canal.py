"""Analizar canales de YouTube y mirar repositorios de GitHub desde la terminal: para que Claude (o tú) use lo que sabe Brota.

Usa los mismos datos que la app (%APPDATA%\\Brota\\canales). Para analizar habla con el Brota abierto (puerto 8090) y,
si está cerrado, lo hace él mismo. Siempre con calma: 2 vídeos a la vez y como mucho 50 por tanda (YouTube bloquea si se le satura).

  python herramientas/canal.py canales                       los canales ya analizados
  python herramientas/canal.py analizar midudev [--max 20]   analiza (o sigue analizando) 50 vídeos de un canal: nombre de tu lista, @usuario, ID o enlace
  python herramientas/canal.py resumen midudev               vídeos, repositorios de GitHub y enlaces que más comparte
  python herramientas/canal.py buscar midudev "react 19"     en qué vídeo y en qué segundo se dice algo
  python herramientas/canal.py texto midudev VIDEO_ID        todo lo que se dice en un vídeo, con sus minutos
  python herramientas/canal.py repo owner/nombre             un repositorio de GitHub: descripción, estrellas, lenguaje y README
"""
import json, os, re, sys, time, urllib.parse, urllib.request

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server  # noqa: E402  (el mismo código que la app)

server.HOME = os.path.join(os.environ.get("APPDATA", os.path.expanduser("~")), "Brota")
APP = "http://127.0.0.1:8090"
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")


def mmss(s):
    return f"{s // 3600}:{s % 3600 // 60:02d}:{s % 60:02d}" if s >= 3600 else f"{s // 60}:{s % 60:02d}"


def resolver(c):
    """Nombre de un canal de tu lista, @usuario, ID (UC…) o enlace de YouTube → lo que entiende Brota."""
    c = c.strip()
    m = re.search(r"youtube\.com/(?:channel/(UC[\w-]{22})|(@[\w.-]+))", c)
    if m:
        return m.group(1) or m.group(2)
    if server.CANAL.match(c):
        return c
    subs = server.jload("datos.json", {}).get("subs", [])
    for s in subs:  # por el nombre, en tus suscripciones (sin tildes ni mayúsculas)
        if server.re.sub(r"\W", "", s.get("name", "").lower()) == re.sub(r"\W", "", c.lower()):
            return s["id"]
    for f in os.listdir(os.path.join(server.HOME, "canales")) if os.path.isdir(os.path.join(server.HOME, "canales")) else []:
        d = server.jload(f"canales/{f}", {})
        if re.sub(r"\W", "", (d.get("name") or "").lower()) == re.sub(r"\W", "", c.lower()):
            return d["id"]
    return "@" + re.sub(r"\s+", "", c)  # si no, se prueba como @usuario


def app(path):
    try:
        return json.loads(urllib.request.urlopen(APP + path, timeout=10).read())
    except Exception:
        return None


def analizar(cid, tanda):
    q = urllib.parse.quote(cid)
    if app(f"/api/canal?id={q}&empezar=1&max={tanda}") is not None:  # el Brota abierto lo hace (y se ve también en la app)
        while True:
            time.sleep(3)
            d = app(f"/api/canal?id={q}") or {}
            if d.get("activo"):
                print(f"  {d.get('hechos', 0)} de {d.get('total', '?')} vídeos…", flush=True)
                continue
            return d.get("error")
    print("Brota está cerrado: lo analizo yo, con calma…", flush=True)
    server.analizar(cid, tanda)
    return server.JOBS.get(cid, {}).get("error")


def main(a):
    if len(a) < 1 or a[0] in ("-h", "--help", "ayuda"):
        return print(__doc__)
    cmd = a[0]
    if cmd == "canales":
        base = os.path.join(server.HOME, "canales")
        for f in sorted(os.listdir(base)) if os.path.isdir(base) else []:
            d = server.jload(f"canales/{f}", {})
            print(f"{d.get('name')}  ({d.get('id')})  {len(d.get('videos', []))} vídeos, quedan {d.get('pendientes', 0)}")
        return
    if cmd == "repo":
        name = re.sub(r"^https?://github\.com/", "", a[1]).strip("/")
        h = {"User-Agent": "Brota", "Accept": "application/vnd.github+json"}
        r = json.loads(urllib.request.urlopen(urllib.request.Request(f"https://api.github.com/repos/{name}", headers=h), timeout=15).read())
        print(f"{r['full_name']}: {r.get('description') or ''}\n★ {r['stargazers_count']}  ·  {r.get('language') or '?'}  ·  licencia {(r.get('license') or {}).get('spdx_id', '?')}  ·  último cambio {r['pushed_at'][:10]}\n{r['html_url']}\n")
        try:
            readme = urllib.request.urlopen(urllib.request.Request(f"https://api.github.com/repos/{name}/readme", headers={**h, "Accept": "application/vnd.github.raw"}), timeout=15).read().decode("utf-8", "replace")
            print(readme[:4000] + ("\n[… README recortado]" if len(readme) > 4000 else ""))
        except Exception:
            print("(sin README)")
        return
    cid = resolver(a[1])
    if cmd == "analizar":
        tanda = int(a[a.index("--max") + 1]) if "--max" in a else server.TANDA
        err = analizar(cid, min(tanda, server.TANDA))
        if err:
            print("Aviso:", err)
        cmd = "resumen"
    r = server.canal_resumen(cid)
    if not r.get("analizado"):
        return print(f"El canal {cid} aún no está analizado. Prueba: python herramientas/canal.py analizar {a[1]}")
    if cmd == "resumen":
        print(f"{r['name']}: {r['videos']} vídeos analizados ({r['con_texto']} con lo que se dice), quedan {r['pendientes']}.")
        print("\nRepositorios de GitHub:")
        for x in r["repos"][:25]:
            print(f"  {x['repo']}  ({len(x['videos'])} vídeos)  https://github.com/{x['repo']}")
        print("\nEnlaces que más comparte:", ", ".join(f"{h} ({n})" for h, n in r["dominios"]))
        print("\nArchivo:", r["ruta"])
    elif cmd == "buscar":
        for x in server.canal_buscar(cid, a[2]):
            donde = f"en {mmss(x['t'])}" if x["t"] else "título/descripción"
            print(f"- {x['title']}  [{donde}]  https://youtu.be/{x['id']}{'?t=' + str(x['t']) if x['t'] else ''}\n    {x['texto'][:160]}")
    elif cmd == "texto":
        v = next((v for v in server.jload(f"canales/{cid}.json", {}).get("videos", []) if v["id"] == a[2]), None)
        if not v:
            return print("Ese vídeo no está en el análisis del canal.")
        print(f"{v['title']}  https://youtu.be/{v['id']}\n\n{v['description']}\n\n--- Lo que se dice ---")
        for t, txt in v.get("frases") or []:
            print(f"[{mmss(t)}] {txt}")


if __name__ == "__main__":
    main(sys.argv[1:])
