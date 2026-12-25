# Principios de Brota

Lo ya decidido, en corto. El detalle de diseño está en `DESIGN.md` y las normas de trabajo en `AGENTS.md`. Lo que no está decidido va al final, como pregunta: no lo decidas tú.

## Producto
- **El algoritmo es de quien usa Brota:** se ve, se explica con sus números («¿Por qué veo esto?»), se cambia y se apaga.
- **Bienestar antes que tiempo de pantalla:** pausas, límite diario, sin rachas ni trucos para retener. Ninguna función va contra esto aunque suba el uso.
- **Honestidad:** cada frase sobre privacidad o datos tiene que ser verdad. Sin cifras ni testimonios inventados.
- **Privacidad:** gustos calculados y guardados en el equipo, sin telemetría. Las búsquedas sí llegan a YouTube, sin cuenta: se dice así.
- **YouTube es una fuente más:** se puede apagar, y entonces Brota no contacta con YouTube ni Google.
- **Tus datos sobreviven a las versiones:** una versión nueva no pierde nada, y volver a la anterior tampoco.
- **No saturar YouTube.**
- **Publicar** (releases, web) lo decide el responsable del proyecto.

## Diseño
- Tranquilo, claro y sin prisa. El contenido delante; quitar antes que añadir.
- Estilo Apple en oscuro, Inter y un solo verde para la acción principal.
- Una función nueva cabe en lo que ya existe antes de añadir menús o entradas.
- Nada encima de las miniaturas. Español de España.
- Mínimo código: `index.html` y `server.py` en un archivo cada uno, biblioteca estándar, sin dependencias nuevas.

## Modelo de amenazas

**Qué se protege:** tus datos y gustos, tus mensajes, las claves y el equipo donde corre Brota.

| De quién o de qué | Qué se hace |
|---|---|
| Una web abierta en tu navegador que intenta usar tu Brota | Solo contesta si la llaman por su nombre (`Host`), comprueba de dónde viene la petición y no se deja meter en un marco |
| Otros equipos de tu red | Cerrado de fábrica; si lo abres, entran como invitados, sin ver tus datos y con tope de peticiones |
| Quien hospeda el Brota que usas | Los mensajes van cifrados de extremo a extremo; sí ve quién escribe a quién y cuándo |
| Archivos y textos que llegan de fuera | Se tratan como datos, nunca como página o programa |
| Una actualización manipulada | yt-dlp se comprueba con su huella SHA-256 |
| Alteración del registro de auditoría | Cada línea va firmada y encadenada |

**Fuera del modelo:** un programa que ya se ejecuta con tu usuario puede leer la carpeta de datos, que no va cifrada.

Todo cambio que abra una puerta nueva (una ruta, un puerto, leer un archivo o una dirección de fuera) dice en su PR quién puede usarla. Un fallo de seguridad sin arreglar no se describe en el repositorio.

## Preguntas para el responsable
1. ¿Habrá modo claro?
2. El README ofrece macOS e iPhone y las normas dicen solo Windows, Linux y Android: ¿cuál vale?
3. ¿Sustituirá la versión en Rust a la de Python, y cuándo?
4. ¿Se aceptarán patrocinios?
5. ¿Se puede anunciar Brota como «sin anuncios»?
