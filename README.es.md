<p align="center"><img src="logo.svg" width="96" alt="Logo de Brota"></p>

# Brota

[English](README.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Brota es una app para Windows, macOS, Linux y Android (y para iPhone y iPad si la compilas tú) para ver YouTube con un algoritmo que manejas tú. También tiene historias, mensajes y grupos para la gente de tu red. Funciona en tu propio ordenador: tus gustos se calculan y se guardan ahí, no en un servidor. Lo único que puede salir de él son estadísticas de uso opcionales (mira [Privacidad y datos](#privacidad-y-datos)).

![Pantalla de bienvenida: elige tres temas o más](docs/img/bienvenida.jpg)

## Por qué

Las grandes plataformas deciden qué ves con un algoritmo que no puedes ver, y ganan dinero con tu tiempo. En Brota el algoritmo está a la vista y lo cambias tú:

- Dos mandos («lo de siempre ↔ descubrir cosas nuevas» y «lo más visto ↔ lo más reciente») cambian tu Inicio al momento.
- «¿Por qué veo esto?» enseña los números reales de cada recomendación.
- Puedes escribir reglas como «Esta semana, más cocina» o «Nada de fútbol después de las 22:00». Se entienden en tu equipo, sin IA, y la frase no sale de él.
- Cuando Brota aprende unos pesos mejores, los prueba con datos que ha apartado y te enseña qué cambiaría. No cambia nada hasta que aceptas.
- Puedes poner un límite diario («Por hoy, suficiente»), pausas conscientes, modo concentración y perfil infantil con PIN. Sin rachas ni trucos para que veas más.

![Tu algoritmo: dos mandos](docs/img/settings.jpg)

## Qué hace

- Inicio, búsqueda (también por voz), suscripciones, Shorts, listas y «Seguir viendo».
- Salta los patrocinios dentro de los vídeos con los datos de la comunidad de [SponsorBlock](https://sponsor.ajay.app).
- Historias de tus canales.
- Mensajes y grupos con fotos y notas de voz para cualquiera de tu red local. Solo hace falta un nombre: ni cuenta ni número de teléfono.
- Probar el algoritmo de otra persona durante una semana. Se comparte como una tarjeta firmada con pesos, mandos, temas y reglas, nunca con el historial.
- Convertir un canal en un curso: Brota ordena los vídeos de un canal de lo básico a lo avanzado y te hace una pregunta después de cada uno.
- «Iniciar sesión con Google», opcional, si pones tu propio ID de cliente de Google en `config.json`.

| Mensajes | Grupos | Límite diario |
|---|---|---|
| ![Chat](docs/img/chat.jpg) | ![Grupo](docs/img/grupo.jpg) | ![Límite](docs/img/limite.jpg) |

## Cómo funciona

- `server.py`: un servidor local de un solo archivo que solo usa la librería estándar de Python y [yt-dlp](https://github.com/yt-dlp/yt-dlp). Saca de YouTube los vídeos, las búsquedas y los canales sin clave de API, y sirve la app.
- `index.html`: toda la interfaz en un archivo.
- `app.py`: abre Brota en su propia ventana con [pywebview](https://pywebview.flowrl.com) (WebView2 en Windows, WebKit en macOS). En Windows, si abres `Brota.exe` desde fuera de su carpeta de instalación, se instala solo en `%LOCALAPPDATA%\Programs\Brota`, y `Brota.exe --desinstalar` lo quita y conserva tus datos. En Linux, si no hay con qué dibujar la ventana, Brota se abre en el navegador.
- Tus datos están en `%APPDATA%\Brota` en Windows, en `~/Library/Application Support/Brota` en macOS y en `~/.local/share/Brota` en Linux.

## Cómo arrancarlo

Necesitas Python 3.10 o posterior. En Windows 10 u 11 (WebView2 ya viene con Windows 11):

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
.venv\Scripts\python.exe server.py
```

Después abre http://localhost:8090. Usa `localhost` y no `127.0.0.1`: en `127.0.0.1` YouTube bloquea algunos vídeos incrustados.

En macOS o Linux:

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./abrir-brota.sh
```

Para crear la app de Windows (`dist\Brota.exe`, un solo archivo que se instala y se actualiza solo), lanza `construir.bat`. El flujo [Compilar Brota](.github/workflows/compilar.yml) compila Brota para Windows, macOS y Linux en las máquinas de GitHub: lánzalo desde la pestaña Actions, o sube una etiqueta `v*`, y descarga los programas de esa ejecución. La app de macOS no está firmada: la primera vez, ábrela con clic derecho → Abrir.

### Móviles y tabletas

- **Android (móviles y tabletas):** el flujo [Compilar Brota](.github/workflows/compilar.yml) también crea `Brota-Android.apk`. Arranca el propio servidor de Brota dentro del móvil, así que funciona sin tu ordenador. Para instalarlo, abre el APK en el móvil (permite instalar apps de ese origen). Es una versión de depuración, y Google Play no admite apps como Brota.
- **iPhone y iPad:** el flujo compila la app para el simulador de iOS y guarda el proyecto de Xcode (`Brota-iOS-Xcode.zip`). Para instalarla en tu iPhone o iPad necesitas un Mac con Xcode y una cuenta de Apple con la que firmarla. La App Store no admite apps como Brota.
- **Sin instalar nada:** activa en tu ordenador Ajustes → «Brota en el navegador», abre en Safari o Chrome del móvil o la tableta la dirección que enseña y usa «Añadir a pantalla de inicio».

Otros dispositivos de tu red pueden abrir Brota desde el navegador si lo activas en Ajustes → «Brota en el navegador». Entran como invitados: sus gustos se quedan en su navegador, nunca en el tuyo.

## Conviene saber

- Brota no tiene relación con YouTube ni con Google. Lee las páginas públicas de YouTube con yt-dlp. Eres responsable de usarlo según las condiciones de servicio de YouTube y las leyes de donde vivas.
- Las búsquedas sí llegan a YouTube, aunque sin tu cuenta.
- Los mensajes se guardan sin cifrar en el ordenador donde funciona Brota. Quien administra ese equipo puede leerlos.

## Privacidad y datos

El código de este repositorio no envía nada a ningún servidor de fábrica. Se registran dos cosas, y las dos se explican aquí.

| Qué | Cuándo | Para qué | Base legal | Cuánto tiempo |
|---|---|---|---|---|
| Estadísticas de uso: un número aleatorio que cambia cada mes, la versión de Brota, el sistema operativo y un latido cada 5 minutos. El servidor añade tu país, sacado de tu IP, y una huella de la IP que cambia cada día y no se puede deshacer. La IP no se guarda nunca | Solo si Brota tiene un servidor de estadísticas (`TELEMETRIA_URL` en `server.py`, o `telemetria_url` en `config.json`) y dices que sí. Brota lo pregunta una vez, con dos botones iguales, y no vuelve a preguntar; lo cambias en Tus datos. Nunca se pregunta en el perfil infantil | Contar cuánta gente usa Brota a la vez y desde qué países | Tu consentimiento (art. 6.1.a RGPD; art. 22.2 LSSI) | 90 días |
| Informe de fallo: tipo de error y archivo, línea y función del código de Brota | Solo con las estadísticas activadas | Arreglar fallos | Tu consentimiento | 90 días |
| Registro de auditoría: fecha, evento (inicio y fin de sesión, acceso fallido, apertura del panel de administración), tu ID dentro de Brota y tu red recortada (por ejemplo 203.0.113.0) | Si tienes perfil en un Brota que hace de anfitrión | Seguridad y moderación | Interés legítimo (art. 6.1.f RGPD) | 90 días, solo en el equipo anfitrión |

Nunca se registra: los vídeos que ves, lo que buscas, el contenido de tus mensajes, tu IP completa, tu nombre ni tu correo. Los informes de fallo nunca llevan el mensaje del error, porque puede contener títulos, enlaces o rutas de archivos.

**Cómo se protege.**

- Las estadísticas solo se envían por HTTPS. El servidor de estadísticas (Brota Server, que lleva su autor en privado) no guarda direcciones IP y solo conserva los campos de arriba, recortados. La IP se usa al llegar para dos cosas y se tira: el país y una huella HMAC-SHA256 con una clave que cambia cada día y solo vive en memoria. Un hash normal de una IP se deshace probando todas las direcciones; borrada la clave del día, este no, ni siquiera quien lleva el servidor. País: [IP Geolocation by DB-IP](https://db-ip.com) (CC BY 4.0), o la cabecera de país de Cloudflare.
- Cada línea del registro de auditoría va firmada (HMAC-SHA256) y encadenada con la anterior, así que se detecta si se cambia o se borra una. Para comprobar un día: `python server.py verificar AAAA-MM-DD`. La clave de firma no sale del equipo.
- Las estadísticas solo se pueden leer con una clave secreta que tiene quien lleva el servidor. Su Brota las enseña como recuentos y un mapa del mundo por países, nunca como personas concretas ni ubicaciones exactas.
- Todo se borra solo a los 90 días. Al apagar las estadísticas se borra tu número.

**En Estados Unidos** (incluida la CCPA/CPRA de California): esta sección es el aviso en el momento de la recogida. Los datos no se venden ni se comparten para publicidad, y puedes negarte cuando quieras apagando las estadísticas.

**Quién es responsable.** Quien pone un servidor de estadísticas, o aloja un Brota que usan otras personas, es el responsable de esos datos y tiene que decir cómo contactar con él. Ante esa persona puedes pedir acceso, rectificación, supresión, oposición o portabilidad, y reclamar ante la autoridad de protección de datos (en España, la AEPD, en aepd.es).

**Requerimientos de autoridades.** Solo se entregan datos ante un requerimiento válido de una autoridad competente, solo los que existan y en la medida mínima. Si la ley lo permite, se avisa a la persona afectada, y cada entrega se apunta en el registro de auditoría con `python server.py entrega "autoridad y referencia"`.

Marco legal: Reglamento (UE) 2016/679 (RGPD), Ley Orgánica 3/2018 (LOPDGDD) y Ley 34/2002 (LSSI). Esta sección describe cómo funciona el código; no es asesoría legal.

## Licencia

[MIT](LICENSE)
