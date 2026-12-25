"""`brota agentes`: cómo conectar `brota mcp` a Claude Code, Codex, OpenCode y Antigravity.

Sin --escribir solo enseña. Con --escribir guarda una copia del archivo y añade únicamente la entrada «brota»:
los demás servidores y ajustes se quedan como estaban. De esos archivos nunca se enseña nada que no sea «brota».
"""
import json, os, shutil, sys, time

import server
from terminal import Fallo

try:
    import tomllib  # Python 3.11 o posterior
except ImportError:
    tomllib = None


def orden():
    """El programa y los argumentos que abren el servidor MCP."""
    if not server.FROZEN:
        return sys.executable, [os.path.join(os.path.dirname(os.path.abspath(__file__)), "terminal.py"), "mcp"]
    yo = sys.executable
    if os.name == "nt":
        instalada = os.path.join(os.environ.get("LOCALAPPDATA", ""), "Programs", "Brota", "terminal", "brota.exe")
        yo = instalada if os.path.isfile(instalada) else yo
    elif os.path.realpath("/usr/bin/brota") == os.path.realpath(yo):
        yo = "/usr/bin/brota"
    return yo, ["mcp"]


def _casa(*partes):
    return os.path.join(os.path.expanduser("~"), *partes)


def agentes():
    """id: (nombre, archivo, dónde va la entrada, entrada). La documentación de cada uno, en docs/designs/terminal-mcp.md."""
    exe, args = orden()
    claude = os.environ.get("CLAUDE_CONFIG_DIR")
    opencode = os.path.join(os.environ.get("XDG_CONFIG_HOME") or _casa(".config"), "opencode")
    oc = os.path.join(opencode, "opencode.json")
    if not os.path.exists(oc) and os.path.exists(oc + "c"):
        oc += "c"
    return {
        "claude": ("Claude Code", os.path.join(claude, ".claude.json") if claude else _casa(".claude.json"), ("mcpServers",),
                   {"type": "stdio", "command": exe, "args": args, "env": {}}),
        "codex": ("Codex", os.path.join(os.environ.get("CODEX_HOME") or _casa(".codex"), "config.toml"), ("mcp_servers",),
                  {"command": exe, "args": args}),
        "opencode": ("OpenCode", oc, ("mcp",), {"type": "local", "command": [exe, *args], "enabled": True}),
        "antigravity": ("Antigravity", _casa(".gemini", "config", "mcp_config.json"), ("mcpServers",),
                        {"command": exe, "args": args, "env": {}}),
    }


def _instalado(ident, ruta):
    carpeta = os.path.dirname(ruta)
    if ident == "claude":
        return os.path.exists(ruta) or os.path.isdir(_casa(".claude"))
    if ident == "antigravity":
        return os.path.isdir(os.path.dirname(carpeta))
    return os.path.isdir(carpeta)


def _leer(ruta):
    if not os.path.exists(ruta):
        return ""
    with open(ruta, encoding="utf-8-sig", newline="") as f:
        return f.read()


def _interpretar(ident, texto):
    if not texto.strip():
        return {}
    if ident == "codex":
        if not tomllib:
            raise Fallo("Para tocar el archivo de Codex hace falta Python 3.11 o posterior.")
        try:
            return tomllib.loads(texto)
        except ValueError:
            raise Fallo("El archivo no se entiende (TOML mal escrito): no se toca.")
    try:
        d = json.loads(texto)
    except ValueError:
        raise Fallo("El archivo tiene comentarios o no es JSON válido: no se toca. Añade la entrada a mano.")
    if not isinstance(d, dict):
        raise Fallo("El archivo no tiene la forma esperada: no se toca.")
    return d


def _donde(ident, d, claves):
    """OpenCode 2 usa mcp.servers y el 1 usa mcp: se sigue lo que ya haya; si no hay nada, la forma que leen los dos."""
    if ident == "opencode" and isinstance(d.get("mcp"), dict) and isinstance(d["mcp"].get("servers"), dict) and "type" not in d["mcp"]["servers"]:
        return ("mcp", "servers")
    return claves


def _entrada(claves, entrada):
    if claves == ("mcp", "servers"):
        return {k: v for k, v in entrada.items() if k != "enabled"}
    return entrada


def _toml(entrada):
    q = lambda x: json.dumps(x, ensure_ascii=False)
    return "[mcp_servers.brota]\ncommand = " + q(entrada["command"]) + "\nargs = [" + ", ".join(q(a) for a in entrada["args"]) + "]\n"


def fragmento(ident, claves, entrada):
    if ident == "codex":
        return _toml(entrada)
    d = {"brota": entrada}
    for k in reversed(claves):
        d = {k: d}
    return json.dumps(d, ensure_ascii=False, indent=2)


def _actual(d, claves):
    for k in (*claves, "brota"):
        d = d.get(k) if isinstance(d, dict) else None
    return d


def _nuevo_toml(texto, entrada):
    fin = "\r\n" if "\r\n" in texto else "\n"
    quedan, nuestra = [], False
    for linea in texto.splitlines():
        limpia = linea.split("#")[0].strip().replace(" ", "").replace('"', "").replace("'", "")
        if linea.lstrip().startswith("["):
            nuestra = limpia == "[mcp_servers.brota]" or limpia.startswith("[mcp_servers.brota.")
        if not nuestra:
            quedan.append(linea)
    antes = fin.join(quedan).rstrip()
    return (antes + fin + fin if antes else "") + _toml(entrada).replace("\n", fin)


def _sin_brota(d, claves):
    d = json.loads(json.dumps(d, default=str))
    nodo = d
    for k in claves:
        nodo = nodo.setdefault(k, {})
    nodo.pop("brota", None)
    return d


def _nuevo(ident, texto, d, claves, entrada):
    if ident == "codex":
        nuevo = _nuevo_toml(texto, entrada)
    else:
        copia = json.loads(json.dumps(d))
        nodo = copia
        for k in claves:
            nodo = nodo.setdefault(k, {})
            if not isinstance(nodo, dict):
                raise Fallo("El archivo no tiene la forma esperada: no se toca.")
        nodo["brota"] = entrada
        nuevo = json.dumps(copia, ensure_ascii=False, indent=2) + "\n"
    try:  # antes de escribir: tiene que leerse, tener «brota» y todo lo demás igual
        leido = _interpretar(ident, nuevo)
        bien = _actual(leido, claves) == entrada and _sin_brota(leido, claves) == _sin_brota(d, claves)
    except (Fallo, AttributeError):
        bien = False
    if not bien:
        raise Fallo("No puedo añadir la entrada sin cambiar otras cosas: añádela a mano.")
    return nuevo


def _guardar(ruta, texto):
    """Copia previa y cambio de una vez: nunca queda un archivo a medias."""
    real = os.path.realpath(ruta)  # si es un enlace, se cambia el archivo al que apunta
    os.makedirs(os.path.dirname(real), exist_ok=True)
    copia = ""
    if os.path.exists(real):
        base = f"{real}.antes-brota-{time.strftime('%Y%m%d-%H%M%S')}"
        copia, n = base, 1
        while os.path.exists(copia):
            n += 1
            copia = f"{base}-{n}"
        shutil.copy2(real, copia)
    tmp = real + ".brota.tmp"
    with open(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8", newline="") as f:
        f.write(texto)
    if copia:
        shutil.copymode(real, tmp)
    os.replace(tmp, real)
    return copia


def revisar(cuales=(), escribir=False):
    todos = agentes()
    raros = [c for c in cuales if c not in todos]
    if raros:
        raise Fallo("Los agentes son: " + ", ".join(todos))
    out = []
    for ident, (nombre, ruta, claves, entrada) in todos.items():
        if cuales and ident not in cuales:
            continue
        r = {"agente": ident, "nombre": nombre, "archivo": ruta, "instalado": _instalado(ident, ruta)}
        try:
            texto = _leer(ruta)
            d = _interpretar(ident, texto)
            claves = _donde(ident, d, claves)
            entrada = _entrada(claves, entrada)
            r["fragmento"] = fragmento(ident, claves, entrada)
            ya = _actual(d, claves)
            r["estado"] = "conectado" if ya == entrada else "distinto" if ya is not None else "sin conectar"
            if escribir and r["estado"] != "conectado" and (cuales or r["instalado"]):
                r["copia"] = _guardar(ruta, _nuevo(ident, texto, d, claves, entrada))
                r["estado"] = "conectado"
                r["cambiado"] = True
        except (Fallo, OSError, UnicodeError) as e:
            r.setdefault("fragmento", fragmento(ident, claves, entrada))
            r["estado"] = "sin conectar"
            r["error"] = str(e) if isinstance(e, Fallo) else "No se puede leer o escribir el archivo."
        out.append(r)
    return {"agentes": out, "escrito": escribir}


def pintar(r):
    out = []
    for a in r["agentes"]:
        out.append(f"{a['nombre']}: {a['estado']}" + ("" if a["instalado"] else " (no lo veo en este equipo)"))
        out.append(f"  Archivo: {a['archivo']}")
        if a.get("error"):
            out.append(f"  {a['error']}")
        if a.get("copia"):
            out.append(f"  Copia de antes: {a['copia']}")
        if not a.get("cambiado") and a["estado"] != "conectado":
            out += ["  " + x for x in a["fragmento"].rstrip().splitlines()]
        out.append("")
    if not r["escrito"]:
        out.append("No se ha cambiado nada. Para guardarlo: brota agentes --escribir (mejor con esos programas cerrados).")
    return "\n".join(out).rstrip()
