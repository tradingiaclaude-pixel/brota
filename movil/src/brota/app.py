"""Brota en Android: arranca el mismo server.py dentro del móvil y lo enseña en una vista web a pantalla completa."""
import os
import threading

import toga


class Brota(toga.App):
    def startup(self):
        os.environ["BROTA_HOME"] = str(self.paths.data)  # tus datos, en la carpeta privada de la app
        from . import server
        httpd = server.make_server(server.PORT)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        self.main_window = toga.MainWindow(title=self.formal_name)
        self.main_window.content = toga.WebView(url=f"http://localhost:{server.PORT}/")  # localhost, no 127.0.0.1: YouTube bloquea ahí algunos vídeos
        self.main_window.show()


def main():
    return Brota()
