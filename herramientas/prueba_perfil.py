"""Quién puede volver a entrar en un perfil de solo nombre (datos inventados, carpeta temporal, puerto propio).

«Este equipo» es 127.0.0.1; 127.0.0.2 llega como un invitado de la red.
"""
import http.client, json, os, sys, tempfile, threading

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ["BROTA_HOME"] = tempfile.mkdtemp()  # antes de importar: nada apunta a carpetas de verdad
import server

httpd = server.make_server(0)  # un puerto libre
threading.Thread(target=httpd.serve_forever, daemon=True).start()
PUERTO = httpd.server_address[1]
fallos = []


class Persona:
    def __init__(self, desde="127.0.0.1"):
        self.desde, self.cookie = desde, ""

    def pide(self, ruta, datos=None):
        c = http.client.HTTPConnection("127.0.0.1", PUERTO, timeout=20, source_address=(self.desde, 0))
        cabeceras = {"Content-Type": "application/json", **({"Cookie": self.cookie} if self.cookie else {})}
        c.request("GET" if datos is None else "POST", ruta, None if datos is None else json.dumps(datos), cabeceras)
        r = c.getresponse()
        if r.getheader("Set-Cookie", "").startswith("brota="):
            self.cookie = r.getheader("Set-Cookie").split(";")[0]
        cuerpo = r.read()
        c.close()
        assert r.status == 200, (ruta, r.status, cuerpo[:200])
        return json.loads(cuerpo)


def mira(que, bien):
    print(("bien " if bien else "MAL  ") + que)
    if not bien:
        fallos.append(que)


def nombre(persona, texto, **mas):
    return persona.pide("/api/perfil", {"name": texto, **mas})


yo = nombre(Persona(), "Lola de Prueba")["me"]["sub"]

sin = Persona()
mira("sin confirmar no da sesión ni datos", nombre(sin, "lola de prueba") == {"existe": True} and not sin.cookie)
si = Persona()
mira("«sí» recupera el perfil", nombre(si, "lola de prueba", mio=True)["me"]["sub"] == yo and bool(si.cookie))
for mas in ({}, {"mio": True}):
    fuera = Persona("127.0.0.2")
    r = nombre(fuera, "Lola de Prueba", **mas)
    mira(f"un invitado no recupera ni sabe que existe {mas}", "existe" not in r and r["me"]["sub"] != yo)
# los dos perfiles de invitado de arriba se llaman igual y no cuentan: aquí solo sigue habiendo uno propio
mira("los invitados no cuentan", nombre(Persona(), "Lola de Prueba") == {"existe": True})

for i, mas in enumerate(({}, {"mio": True})):  # el caso del Gate: el perfil lo crea un invitado
    suyo = nombre(Persona("127.0.0.2"), f"Ana {i}")["me"]["sub"]
    r = nombre(Persona(), f"ANA {i}", **mas)
    mira(f"desde aquí no se entra en el perfil de un invitado {mas}", "existe" not in r and r["me"]["sub"] != suyo)

nombre(Persona(), "Pepe")
otro = nombre(Persona(), "pepe", mio=False)["me"]["sub"]
r = nombre(Persona(), "Pepe", mio=True)
mira("«no» crea otro y, con dos iguales, se crea uno nuevo sin preguntar", "existe" not in r and r["me"]["sub"] != otro)
mira("con dos iguales tampoco pregunta", "existe" not in nombre(Persona(), "pepe"))

httpd.shutdown()
sys.exit(f"Fallan {len(fallos)}" if fallos else 0)
