"""Internet Archive: cuándo se reproduce con el <video> de Brota (un solo vídeo con mp4) y cuándo no. Sin internet."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import server  # noqa: E402

f = lambda name, format="h.264", **k: {"name": name, "format": format, **k}
base = "https://archive.org/download/peli/"
uno = [f("peli.avi", "Cinepack"), f("peli.mpeg", "MPEG2"), f("peli_edit.mp4", "HiRes MPEG4"), f("peli_512kb.mp4", "512Kb MPEG4", original="peli.mpeg"),
       f("peli.mp4", original="peli.mpeg", length="596.5"), f("peli.ogv", "Ogg Video", original="peli.mpeg"), f("peli_64kb.rm", "64Kb Real Media"), f("peli.jpg", "JPEG")]
url, seg = server.mp4_unico("peli", uno)
assert url == base + "peli.mp4" and seg == server.segundos("596.5"), (url, seg)
assert server.mp4_unico("peli", uno + [f("extras.mp4")]) is None, "dos vídeos"
assert server.mp4_unico("peli", uno + [f("documental.avi", "Cinepack")]) is None, "el segundo vídeo no tiene mp4"
assert server.mp4_unico("peli", [f("a/clip.mp4"), f("b/clip.mp4")]) is None, "mismo nombre en otra carpeta"
assert server.mp4_unico("peli", [f("peli.avi", "Cinepack"), f("peli.ogv", "Ogg Video")]) is None, "sin mp4"
assert server.mp4_unico("peli", [f("peli.mp4", private="true")]) is None, "privado"
assert server.mp4_unico("peli", []) is None
assert server.mp4_unico("peli", [f("../x.mp4")]) is None and server.mp4_unico("peli", [f("a\\x.mp4")]) is None, "nombres raros"
url, _ = server.mp4_unico("peli", [f('carpeta/mi "peli" #1?.mp4')])
assert url == base + "carpeta/mi%20%22peli%22%20%231%3F.mp4", url
print("ok: Internet Archive")
