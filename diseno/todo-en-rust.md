# Todo Brota en Rust

Estado: escrito antes de programar (1/1/2027) y puesto al día con cada bloque. Pendiente del visto bueno del responsable en la PR.

## Qué se ha decidido
Noé ha pedido pasar todo el código de Brota a Rust. Eso contesta la pregunta 3 de `PRINCIPIOS.md`: la versión en Rust **sustituirá** a la de Python. Cuándo, y cuándo se publica, lo decide él.

El mismo día Noé concretó: la interfaz que quiere es **la de la 3.8.4**. Por eso:
- El programa de Rust abre una ventana con esa misma página, el `index.html` de la 3.8, sin filas, botones ni textos nuevos.
- La pantalla hecha con Slint (`rust/brota`) se queda como está. No se sigue con ella.
- Lo que la 3.8.5 cambia para proteger los datos sí se pasa. Lo que la 3.8.6 añade en pantalla («Tengo un rato», modos, buscar en lo tuyo, «Tu semana»), no.
- El algoritmo vive en `index.html`, una sola vez, y se mejora allí. No se copia al núcleo: dos copias acabarían distintas. La red neuronal de la 3.8.4 no vuelve.

## Reglas del cambio
- **Lo mismo que hoy.** Mismas órdenes, mismos textos, mismos archivos. Una diferencia a propósito se escribe aquí.
- **Tus datos no cambian de formato.** Se puede abrir la versión de Python después de la de Rust, y al revés.
- **Se compara, no se supone.** Cada pieza se prueba contra la de Python o la de JavaScript con los mismos datos.
- **Python e `index.html` se quedan** hasta que Rust haga todo lo de la tabla. La 3.8 sigue publicada.
- **La página de los invitados seguirá siendo HTML.** Quien entra desde su navegador en la red de casa necesita una página web: un navegador no entiende otra cosa. La sirve el servidor de Rust.

## Qué hace ya Rust

«Sí» quiere decir que hay una prueba que lo demuestra. «No» quiere decir que falta.

### 1. Servidor (`server.py` → `rust/nucleo`)
| Función | ¿En Rust? | Prueba |
|---|---|---|
| Datos, candado, copia diaria | Sí | `tests/ida_y_vuelta.rs`, `tests/candado_python.rs` |
| Escribir hasta el disco (`fsync`) y quitar el temporal si falla | Sí | `tests/estado_http.rs`, `prueba_copias.py` contra Rust (disco lleno) |
| Buscar, ficha, canal, comentarios, sugerencias, imágenes | Sí | `tests/buscar.rs`, `tests/video.rs`, `tests/rutas1.rs` |
| Vídeo a trozos (`/api/stream`) | Sí | `tests/stream.rs` |
| Segundo intento de un trozo y tiempos en `brota.log` (#158) | Sí | `tests/stream.rs` |
| `/api/fase` | Sí | `tests/rutas1.rs` |
| Volver a una copia (`/api/copias`) | Sí | `prueba_copias.py` contra Rust |
| «¿Es tuyo este perfil?» al pasar tus datos a otro equipo | Sí | `prueba_perfil.py` contra Rust |
| Importar el CSV que exporta Brota (apóstrofo contra fórmulas) | Sí | pruebas de `utiles` |
| Cuentas, sesiones, auditoría, Google | Sí | `tests/cuentas_python.rs`, pruebas de `cuentas` y `google` |
| Mensajes, comunidades, publicaciones, otros Brota | Sí | `tests/rutas2.rs` |
| Canales de Brota, subir vídeos, analizar canal, curso | Sí | `tests/rutas3.rs` |
| Registro de fallos | Sí | `tests/registro.rs` |
| Instalar la versión nueva desde Ajustes (`accion: instalar`) | Sí. La ventana ya le dice qué programa es | pruebas de `actualizar`, con un GitHub y un sistema de mentira |
| Las pruebas de `herramientas/` que hablan por HTTP | Sí, 7 | `herramientas/contra_rust.py` |

### 2. Terminal, MCP y agentes (`terminal.py`, `agentes.py` → `rust/nucleo`)
| Función | ¿En Rust? | Prueba |
|---|---|---|
| Órdenes de `brota` | Sí | `prueba_terminal.py` y `comparar_terminal.py` contra Rust |
| `brota mcp` | Sí | las mismas |
| `brota agentes` | Sí | las mismas, pruebas de `agentes` |
| Poner la orden «brota» en el PATH, el enlace de Linux y `--cerrar` (`app.py`) | Sí, en el núcleo | pruebas de `instalar`. Con el programa instalado de verdad, en el bloque de la ventana |

### 3. Algoritmo (`index.html`)
Se queda en la página. Las mejoras de la 3.8.5 ya van en la que enseña la ventana de Rust. Lo prueba `herramientas/prueba_algoritmo.js`.

### 4. Ventana (`app.py` → `rust/app`)
| Función | ¿En Rust? | Prueba |
|---|---|---|
| Ventana con la página de siempre, servida por Rust | Linux, sí. Windows compila, sin probar | `prueba_ventana.py` |
| Abrirse a la primera, y otra vez nada más cerrarla | Igual | `prueba_ventana.py` |
| Traer al frente la que ya está abierta | Igual | `prueba_ventana.py` |
| Abrir siempre, tenga quien tenga el puerto (3.8.5) | Sí | `prueba_abrir.py`, con `abrir_contra_rust.py` |
| Decir qué falta si no se puede abrir la ventana | Linux, sí. Windows compila, sin probar | `prueba_ventana.py` |
| Traer lo que la página guardó en el navegador (Linux) | Sí | `prueba_ventana.py`, pruebas de `traspaso` |
| Instalarse, desinstalarse y actualizarse en Windows | Escrito, sin probar con este programa | pruebas de `instalar` |

### 5. Pruebas y herramientas
| Función | ¿En Rust? |
|---|---|
| Datos de prueba, comparar JSON, capturas, firma del APK | Sí (`cargo xtask`) |
| Textos de la app y de la web en todos los idiomas, y una sola versión | Sí (`cargo xtask idiomas-app`, `idiomas-web` y `version`), comparadas con sus guiones de Python |
| Android y el `.deb` | No: hoy salen de la versión de Python |

Lo que sigue en Python o JavaScript, y por qué:

| Qué | Por qué |
|---|---|
| `server.py`, `app.py`, `terminal.py`, `agentes.py` | Son la versión publicada, y el modelo con el que se compara la de Rust |
| `prueba_*.py`, `contra_rust.py`, `comparar_terminal.py` | Prueban esa versión, y las mismas pruebas se pasan al programa de Rust |
| `prueba_*.js`, `medir_algoritmo.js` | Prueban el JavaScript de `index.html`, que se queda |
| `medir.py` | Mide `server.py` por dentro |
| `canal.py` | La página enseña esa orden en «Analizar canal», y la página no cambia |
| `comprobar-*-idiomas.py`, `prueba_version.py`, `firma_apk.py` | Ya están en Rust, pero los usa la CI. Se borran cuando la CI llame a `cargo xtask` |

## Orden de trabajo
1. **Servidor.** Lo que falta de la tabla 1, y las pruebas HTTP de `herramientas/` contra `brota-servidor`.
2. **Terminal, MCP y agentes.** `herramientas/prueba_terminal.py --orden` tiene que pasar con el programa de Rust.
3. **Ventana.** Con la página de siempre (`diseno/ventana-rust.md`).
4. **Pruebas y herramientas** que queden en Python o JavaScript.

Una PR por bloque. Un bloque se deja entero o no se deja.

## Cómo se comprueba
- `herramientas/contra_rust.py` (lo lanza `rust/nucleo/tests/contra_python.rs`) pasa las pruebas HTTP de siempre contra el servidor de Rust, sin cambiarles una línea. Algún paso de esas pruebas llama a una función de Python sin pasar por HTTP (por ejemplo, las siete copias): eso sigue probando Python, y en Rust lo cubre `rust/nucleo/tests`.
- `herramientas/prueba_terminal.py --orden <programa>` pasa la prueba de la terminal contra el de Rust.
- `herramientas/comparar_terminal.py <programa>` da las mismas órdenes y los mismos mensajes MCP a `terminal.py` y al de Rust, cada uno con su copia de los datos. Tienen que decir lo mismo y dejar los datos iguales. YouTube es de mentira.
- `cargo nextest run` compara con Python y con Node, sin internet y con datos inventados.

## Diferencias a propósito
- Una petición con `Content-Length: -1` recibe un 400 y no un 413. La rechaza antes la biblioteca `tiny_http`, desde la versión que corrige dos avisos públicos de seguridad.
- La versión de Python lleva yt-dlp dentro. La de Rust lo baja la primera vez que la terminal lo necesita, con la huella comprobada y solo si en Ajustes se permite.

## Cómo se deshace
`git revert` de la PR. No hay cambio de formato que deshacer.
