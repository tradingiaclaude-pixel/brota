# Canales vacíos o cortados (no se guardan, se reintentan una vez) y títulos traducidos que llegan después. Sin internet: yt-dlp es de mentira.
import json, os, sys, tempfile, threading, time

os.environ["BROTA_HOME"] = tempfile.mkdtemp(prefix="brota-prueba-")
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import server  # noqa: E402

server.ESPERA_REINTENTO = 0
llamadas, guion = [], []
suelta = threading.Event()


def videos(titulo, n=3):
    return json.dumps({"channel": "Ana", "channel_id": "UC" + "a" * 22, "entries": [{"id": f"{titulo[0]}{i:010}" if False else f"a{i:010}", "title": f"{titulo} {i}"} for i in range(n)]})


def ytdlp(*args):
    lang = args[-1].split("=")[-1]
    llamadas.append(lang)
    if lang not in ("es", "en"):  # la petición de títulos: espera a que la prueba la suelte
        suelta.wait(5)
    r = guion.pop(0) if guion else ""
    if isinstance(r, tuple):  # ("cortado" | texto del error, respuesta)
        if r[0] == "cortado":
            server._Mudo().warning("Incomplete data received. Giving up after 3 retries")
        else:
            server.ULTIMO.error = r[0]
        r = r[1]
    return r


server.ytdlp = ytdlp


def ok(cond, que):
    if not cond:
        sys.exit("FALLA: " + que)
    print("ok:", que)


def pide(*respuestas, **k):
    llamadas.clear()
    guion[:] = respuestas
    return server.channel("@ana", k.pop("tab", "videos"), k.pop("n", 3), **k)


def espera(cond):
    for _ in range(500):
        if cond():
            return True
        time.sleep(0.01)
    return False


# 1. vacío y luego bueno
d = pide("", videos("Uno"))
ok(len(d["videos"]) == 3 and not d.get("fallo") and len(llamadas) == 2, "primera respuesta vacía y segunda buena: un reintento y sale bien")
d = pide()
ok(len(d["videos"]) == 3 and not llamadas, "lo bueno sí se guarda 10 minutos")
server.CACHE.clear()
d = pide("", "")
ok(d.get("fallo") is True and d["videos"] == [] and len(llamadas) == 2, "dos veces vacío: canal marcado como fallido, con un solo reintento")
d = pide(videos("Uno"))
ok(len(d["videos"]) == 3 and len(llamadas) == 1, "un canal fallido no se guarda: la siguiente vez se vuelve a pedir")
server.CACHE.clear()
d = pide(("cortado", videos("Uno", 1)), videos("Uno"))
ok(len(d["videos"]) == 3 and not d.get("cortado") and len(llamadas) == 2, "respuesta cortada y luego entera: se queda la entera")
server.CACHE.clear()
d = pide(("cortado", videos("Uno", 2)), "")
ok(len(d["videos"]) == 2 and d.get("cortado") is True and not server.CACHE, "cortada dos veces: se enseña lo que llegó y no se guarda")
d = pide(("This channel does not have a shorts tab", ""), tab="shorts")
ok(not d.get("fallo") and len(llamadas) == 1 and server.CACHE, "un canal sin Shorts no es un fallo ni se reintenta")
server.CACHE.clear()

# 2. la lista sale ya y el título traducido llega después, sin mover nada
suelta.clear()
d = pide(videos("Original"), json.dumps({"entries": [{"id": f"a{i:010}", "title": f"Titre {i}"} for i in (2, 0, 1)]}), hl="fr", luego=True)
ids = [v["id"] for v in d["videos"]]
ok([v["title"] for v in d["videos"]] == ["Original 0", "Original 1", "Original 2"] and all(v["tp"] for v in d["videos"]), "sale antes de tener los títulos traducidos")
ok(server.titulos_listos("fr", ids) == {"t": {}, "p": ids}, "mientras tanto, constan como pendientes")
suelta.set()
ok(espera(lambda: not server.titulos_listos("fr", ids)["p"]), "la petición de títulos termina")
ok(server.titulos_listos("fr", ids)["t"] == {i: f"Titre {n}" for n, i in enumerate(ids)}, "cada título va a su vídeo")
d = pide(hl="fr", luego=True)
ok([v["id"] for v in d["videos"]] == ids and d["videos"][1]["title"] == "Titre 1" and not llamadas, "mismo orden, ya traducido, sin pedir nada más")

# 3. si la petición de títulos falla, se queda el original
server.CACHE.clear(); server.TITULOS.clear()
suelta.set()
d = pide(videos("Original"), "", hl="de", luego=True)
ids = [v["id"] for v in d["videos"]]
ok(espera(lambda: not server.titulos_listos("de", ids)["p"]), "la petición fallida no se queda pendiente")
ok(server.titulos_listos("de", ids)["t"] == {} and [v["title"] for v in d["videos"]] == ["Original 0", "Original 1", "Original 2"], "se queda el título original")
server.CACHE.clear(); server.TITULOS.clear()
d = pide(videos("Original"), "esto no es JSON", hl="de", luego=True)
ok(espera(lambda: not d["videos"][0]["tp"]) and d["videos"][0]["title"] == "Original 0", "y también si la respuesta viene rota")

# búsqueda
server.CACHE.clear(); server.TITULOS.clear()
suelta.clear()
llamadas.clear()
guion[:] = [videos("Original"), json.dumps({"entries": [{"id": "a0000000000", "title": "Titre"}]})]
l = server.search("mar", 3, "", "fr", True)
ok(l[0]["title"] == "Original 0" and l[0]["tp"], "la búsqueda también sale antes que sus títulos")
suelta.set()
ok(espera(lambda: l[0]["title"] == "Titre") and l[1]["title"] == "Original 1", "y se traducen en su sitio")
# 4. en japonés, el vídeo que no viene en la segunda petición toma su título original, solo si está en japonés
pedidos = []
originales = {"a0000000001": "日本語のタイトル", "a0000000002": "An English title"}
server.leer_json = lambda url, *a, **k: (pedidos.append(url[-11:]), {"title": originales[url[-11:]]})[1]
server.CACHE.clear(); server.TITULOS.clear()
suelta.set()
guion[:] = [videos("Original"), json.dumps({"entries": [{"id": "a0000000000", "title": "訳"}]})]
l = server.search("mar", 3, "", "ja", True)
ok(espera(lambda: not l[0]["tp"]) and [v["title"] for v in l] == ["訳", "日本語のタイトル", "Original 2"], "el que falta sale con su título japonés; el que no lo es se queda")
ok(pedidos == ["a0000000001", "a0000000002"], "solo se piden los que faltan")
pedidos.clear()
guion[:] = [videos("Original"), ""]
d = server.lista("de", "x")
ok(not pedidos, "en los demás idiomas no se pide nada de más")
guion[:] = [videos("Original", 15), json.dumps({"entries": []})]
originales.update({f"a{i:010}": "中文标题" for i in range(15)})
d = server.lista("zh-CN", "x")
ok(len(pedidos) == 12 and d["entries"][0]["title"] == "中文标题" and d["entries"][14]["title"] == "Original 14", "en chino igual, con tope de 12")
print("Todo bien")
