"""Brota en Android: arranca el mismo server.py dentro del móvil y lo enseña en una vista web a pantalla completa."""
import os
import threading

import toga


def instalar_apk(actividad, ruta):
    """Abre el instalador de Android con el APK ya comprobado (sha256). Devuelve "permiso" si falta el permiso de instalar."""
    import shutil
    from java import jclass
    Intent = jclass("android.content.Intent")
    Uri = jclass("android.net.Uri")
    Settings = jclass("android.provider.Settings")
    File = jclass("java.io.File")
    FileProvider = jclass("androidx.core.content.FileProvider")
    if not actividad.getPackageManager().canRequestPackageInstalls():
        # primera vez: lleva a la pantalla donde se permite a Brota instalar apps; al volver, el usuario pulsa «Actualizar» otra vez
        pantalla = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + actividad.getPackageName()))
        pantalla.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        actividad.startActivity(pantalla)
        return "permiso"
    carpeta = File(actividad.getCacheDir(), "brota-act")  # la única carpeta que enseña el FileProvider (file_paths.xml)
    carpeta.mkdirs()
    copia = File(carpeta, "Brota.apk")
    shutil.copyfile(ruta, str(copia.getAbsolutePath()))
    uri = FileProvider.getUriForFile(actividad, actividad.getPackageName() + ".fileprovider", copia)
    intento = Intent(Intent.ACTION_VIEW)
    intento.setDataAndType(uri, "application/vnd.android.package-archive")
    intento.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK)
    actividad.startActivity(intento)
    return "ok"


class Brota(toga.App):
    def startup(self):
        os.environ["BROTA_HOME"] = str(self.paths.data)  # tus datos, en la carpeta privada de la app
        from . import server
        try:  # el botón «Buscar actualizaciones» de Ajustes: instala el APK nuevo con el instalador de Android
            from java import jclass
            actividad = self._impl.native
            import shutil  # el APK de la actualización anterior, ya instalado, no hace falta
            shutil.rmtree(str(actividad.getCacheDir().getAbsolutePath()) + "/brota-act", ignore_errors=True)
            server.ANDROID.update({
                "instalar": lambda ruta: instalar_apk(actividad, ruta),
                "abi": str(jclass("android.os.Build").SUPPORTED_ABIS[0]),
            })
        except Exception:
            server.ANDROID.clear()  # sin esto, Ajustes enseña «Descarga la versión nueva desde la web»
        httpd = server.make_server(server.PORT)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        self.main_window = toga.MainWindow(title=self.formal_name)
        self.main_window.content = toga.WebView(url=f"http://localhost:{server.PORT}/")  # localhost, no 127.0.0.1: YouTube bloquea ahí algunos vídeos
        self.main_window.show()


def main():
    return Brota()
