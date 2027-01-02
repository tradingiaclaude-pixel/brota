"""Un navegador de mentira para `prueba_ventana.py`: WebKitGTK con un perfil inventado, sin ventana a la vista.

Uso: navegador_falso.py <dirección> <perfil.json>: pone ese localStorage y abre la página, como si ya estuviera ahí de antes.
"""
import ctypes, json, os, sys

url, perfil = sys.argv[1:]
try:
    with open(perfil) as f:
        d = json.load(f)
except OSError:
    open(perfil + ".falta", "w").close()
    sys.exit(1)
for n in ("libwebkit2gtk-4.1.so.0", "libwebkit2gtk-4.0.so.37"):
    try:
        W = ctypes.CDLL(n)
        break
    except OSError:
        pass
os.environ["WEBKIT_DISABLE_DMABUF_RENDERER"] = "1"
P = ctypes.c_void_p


def f(nombre, *a, da=P):
    x = getattr(W, nombre)
    x.argtypes, x.restype = a, da
    return x


f("gtk_init", P, P)(None, None)
contexto = f("webkit_web_context_new_ephemeral")()
vista = f("webkit_web_view_new_with_context", P)(contexto)
guion = f"Object.entries({json.dumps(d)}).forEach(([k, v]) => localStorage.setItem(k, v));"
f("webkit_user_content_manager_add_script", P, P)(f("webkit_web_view_get_user_content_manager", P)(vista), f("webkit_user_script_new", ctypes.c_char_p, ctypes.c_int, ctypes.c_int, P, P)(guion.encode(), 1, 0, None, None))
ventana = f("gtk_offscreen_window_new")()
f("gtk_container_add", P, P)(ventana, vista)
f("gtk_widget_show_all", P)(ventana)
f("webkit_web_view_load_uri", P, ctypes.c_char_p)(vista, url.encode())
SALIR = ctypes.CFUNCTYPE(ctypes.c_int, P)(lambda _: f("gtk_main_quit", da=None)() or 0)
f("g_timeout_add_seconds", ctypes.c_uint, P, P, da=ctypes.c_uint)(8, SALIR, None)
f("gtk_main", da=None)()
