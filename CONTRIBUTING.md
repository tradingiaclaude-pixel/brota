# Cómo colaborar en Brota

Gracias por querer ayudar. Brota es gratis y de código abierto, y cabe todo tipo de ayuda: programar, diseñar, probar, traducir o avisar de un fallo.

## Licencia

Brota usa la licencia [MIT](LICENSE). Al enviar un cambio aceptas que se publique bajo esa misma licencia. No envíes código que no sea tuyo o que tenga otra licencia.

## Avisar de un fallo o proponer una idea

Abre una [incidencia (issue)](https://github.com/tradingiaclaude-pixel/brota/issues) y cuenta:

- qué esperabas que pasara y qué pasó;
- tu sistema (Windows, Linux o Android) y la versión de Brota;
- los pasos para repetirlo, si los tienes.

No pegues contraseñas, claves ni datos personales, ni tu carpeta de datos de Brota.

## Enviar un cambio (PR)

1. Haz un *fork* del repositorio y crea una rama con un nombre claro (por ejemplo `arreglo-aviso-datos`).
2. Haz cambios pequeños y que se entiendan. Una PR por tema es mejor que una PR enorme.
3. Prueba tu cambio (mira «Compilar y probar»).
4. Abre una *pull request* hacia `main` y explica qué cambia y por qué, con palabras sencillas. Si cambia algo que se ve, añade una captura.

Si no sabes por dónde empezar, abre una incidencia y lo hablamos antes de que escribas código.

## Compilar y probar

La versión actual (Python) no necesita instalar dependencias nuevas:

- Servidor de pruebas con datos temporales, para no tocar los tuyos: `BROTA_HOME=<carpeta temporal> python server.py 8091` (en PowerShell: `$env:BROTA_HOME="<carpeta temporal>"; python server.py 8091`) y abre `http://127.0.0.1:8091`.
- Pruebas: `python -X utf8 herramientas/prueba_robustez.py`, `herramientas/prueba_cuentas.py` y `herramientas/prueba_comunidades_canales.py`. Deben acabar sin fallos.
- La versión nueva en Rust está en la carpeta `rust/`: `cd rust && cargo test -p nucleo` y `cargo test -p brota`.

Si cambias la interfaz, pruébala a mano en Windows o Linux y en un móvil si puedes.

Normas del proyecto: español de España, el mínimo código posible, sin secretos en el repositorio y sin saturar YouTube con peticiones.

## Cómo se revisa un cambio

- La rama `main` está protegida: no se suben cambios directamente (solo el responsable del proyecto puede saltarse la norma en un caso urgente), así que **todo cambio entra con una PR**.
- Las pruebas automáticas (GitHub Actions) corren según los archivos que cambies; si salen, tienen que acabar en verde. Además, alguien del equipo las ejecuta a mano antes de fusionar.
- Alguien del equipo revisa tu PR y puede pedirte cambios. Es normal, no es una crítica a ti.
- Cuando todo está bien, se fusiona. Publicar una versión nueva es una decisión aparte y la toma el responsable del proyecto.

Gracias, de verdad.
