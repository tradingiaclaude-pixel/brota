# Todo Brota en Rust

Estado: escrito antes de programar (1/1/2027) y puesto al día con cada bloque. Pendiente del visto bueno del responsable en la PR.

## Qué se ha decidido
Noé ha pedido pasar todo el código de Brota a Rust. Eso contesta la pregunta 3 de `PRINCIPIOS.md`: la versión en Rust **sustituirá** a la de Python. Cuándo, y cuándo se publica, lo decide él.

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
| Instalar la versión nueva desde Ajustes (`accion: instalar`) | El servidor, sí. Falta que la ventana le diga qué programa es | pruebas de `actualizar`, con un GitHub y un sistema de mentira |
| Las pruebas de `herramientas/` que hablan por HTTP | Sí, 7 | `herramientas/contra_rust.py` |

### 2. Terminal, MCP y agentes (`terminal.py`, `agentes.py` → `rust/nucleo`)
| Función | ¿En Rust? | Prueba |
|---|---|---|
| Órdenes de `brota` | No | |
| `brota mcp` | No | |
| `brota agentes` | No | |
| La orden «brota» en el PATH (`app.py`) | No | |

### 3. Algoritmo (`index.html` → `rust/nucleo`)
| Función | ¿En Rust? | Prueba |
|---|---|---|
| Perfil, puntuación, variedad y reglas | No | |
| Algoritmo sano, modo noche y algoritmo apagado | No | |
| Aprender de lo que eliges, versiones y propuestas | No | |

### 4. Pantalla (`index.html` → `rust/brota`)
| Función | ¿En Rust? |
|---|---|
| Bienvenida, Inicio por temas, Buscar, Explorar, Canal, ficha y reproductor | Sí |
| Me gusta, Ver más tarde, historial, listas propias, canales bloqueados | Sí |
| Suscripciones, novedades, importar y exportar, idiomas, actualizar, descargar tus datos | Sí |
| Límite diario, modo noche | «Próximamente» |
| Tu algoritmo, «¿Por qué veo esto?» | «Próximamente» |
| Comentarios, Escuchar | «Próximamente» |
| Explorar Shorts | «Próximamente» |
| Entrar con Google | «Próximamente» |
| Mensajes (cifrados), comunidades y publicaciones | «Próximamente» |
| Temas de las suscripciones, círculos e historias | No |
| Curso y analizar canal | No |
| Canales de Brota, subir un vídeo, otros Brota | No |
| Tu semana, tu mes en Brota, pausas, concentración, perfil infantil | No |
| Volver a una copia dañada desde la pantalla | No |
| Panel de administración | No |

### 5. Pruebas y herramientas
| Función | ¿En Rust? |
|---|---|
| Datos de prueba, comparar JSON, capturas, firma del APK | Sí (`cargo xtask`) |
| Pruebas del servidor, la terminal y el algoritmo | Comparadas con las de Python y JavaScript |
| Android y el `.deb` | No: hoy salen de la versión de Python |

## Orden de trabajo
1. **Servidor.** Lo que falta de la tabla 1, y las pruebas HTTP de `herramientas/` contra `brota-servidor`.
2. **Terminal, MCP y agentes.** `herramientas/prueba_terminal.py --orden` tiene que pasar con el programa de Rust.
3. **Algoritmo.** Al núcleo, comparado con el de `index.html`: mismos datos, mismos números.
4. **Pantalla.** Los «Próximamente», uno a uno, y luego lo que no está.
5. **Pruebas y herramientas** que queden en Python o JavaScript.

Una PR por bloque. Un bloque se deja entero o no se deja.

## Cómo se comprueba
- `herramientas/contra_rust.py` (lo lanza `rust/nucleo/tests/contra_python.rs`) pasa las pruebas HTTP de siempre contra el servidor de Rust, sin cambiarles una línea. Algún paso de esas pruebas llama a una función de Python sin pasar por HTTP (por ejemplo, las siete copias): eso sigue probando Python, y en Rust lo cubre `rust/nucleo/tests`.
- `herramientas/prueba_terminal.py --orden <programa>` pasa la prueba de la terminal contra el de Rust.
- `cargo nextest run` compara con Python y con Node, sin internet y con datos inventados.

## Diferencias a propósito
- Una petición con `Content-Length: -1` recibe un 400 y no un 413. La rechaza antes la biblioteca `tiny_http`, desde la versión que corrige dos avisos públicos de seguridad.

## Cómo se deshace
`git revert` de la PR. No hay cambio de formato que deshacer.
