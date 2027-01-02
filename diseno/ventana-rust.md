# La ventana de Brota en Rust

## Para qué
Que el programa de Rust se abra y enseñe la página de siempre, `index.html`, sin cambiar nada de lo que se ve.

## Qué hace
`rust/app` es lo que hace `app.py`: arranca el servidor de Rust y abre una ventana con la página. Los archivos de la página van dentro del programa.

| Sistema | Con qué se ve | Si falta |
|---|---|---|
| Windows | WebView2, el mismo que usa la versión de Python | Lo dice, con el enlace para instalarlo, y se abre en el navegador |
| Linux | WebKitGTK, el del sistema, cargado al abrir | Dice el nombre del paquete y la orden para ponerlo, y se abre en el navegador |

- **Uno solo.** Al abrirlo otra vez sale al frente el que ya está, y el segundo se acaba. Lo decide `ventana.lock`, en la carpeta de datos. El sistema lo suelta solo si el programa se corta.
- **El puerto.** Hace lo mismo que `app.py` en `diseno/abrir-siempre.md`.
- **Los enlaces de fuera** van al navegador. Solo se abren direcciones `http` y `https`.

## Tus datos
La carpeta y los archivos son los de la 3.8: el historial, las listas y las suscripciones salen nada más abrirlo. No hay nada que importar y se puede volver a la versión de Python.

La página guarda además unas cosas solo en el navegador: por dónde ibas en cada vídeo, las búsquedas, los minutos de cada día, los pesos del algoritmo y algunos ajustes.

| Sistema | Dónde estaban | Qué pasa |
|---|---|---|
| Windows | En la ventana de Brota (`ventana`, en la carpeta de datos) | Se usa esa misma carpeta: siguen ahí |
| Linux | En el navegador, porque la 3.8 se abría en él | Se traspasan una vez |
| El móvil u otro ordenador de casa | En su navegador | Nada cambia: siguen ahí |

### El traspaso en Linux
La primera vez que se abre la ventana, y solo si ya había datos de Brota, se abre una pestaña en el navegador de siempre. Esa pestaña es de Brota y de la misma dirección, así que puede leer lo suyo y mandarlo a la ventana. Luego dice que ya se puede cerrar.

- Nadie lee los archivos ni los perfiles de los navegadores.
- En el navegador no se borra nada.
- Lo que ya hay en la ventana manda. Solo se añade lo que falta. En «por dónde ibas» gana, vídeo a vídeo, lo último que viste.
- No pasan las claves privadas de los mensajes cifrados: no salen del navegador en el que se crearon.
- Solo trae lo del navegador predeterminado. Si usabas Brota en otro, ponlo de predeterminado un momento y repite con `brota-app --traer-del-navegador`.
- Si otro Brota tiene el puerto 8090 (el de Blackwell, por ejemplo), la pestaña se sirve en `::1`, que para el navegador es la misma dirección.

## Quién puede usar las puertas nuevas
| Puerta | Quién | Qué puede hacer |
|---|---|---|
| `/api/traspaso` | Este ordenador, con una clave al azar que vale una vez, y solo mientras se espera. Otra web no puede | Darle a la ventana lo que la página guardó. No se escribe en el registro |
| Socket de Linux (`XDG_RUNTIME_DIR`, permisos 600) | Programas de la misma persona | Ponerla al frente en una página de Brota, cargarla otra vez o cerrarla |
| Mensaje a la ventana de Windows | Programas de la misma sesión | Lo mismo, menos cerrarla |
| `::1`, y los puertos 18090 a 18094 | Este ordenador | Lo mismo que el 8090, con las mismas comprobaciones |

## Dependencias nuevas
En Linux, ninguna. En Windows, `webview2-com` (licencia MIT), el enlace de Rust con WebView2: sin él no hay forma de enseñar la página en una ventana. Usa la misma versión de `windows` que ya estaba.

## Diferencias con la versión de Python
- En Linux, la 3.8 instalada se abre en el navegador. La de Rust tiene ventana propia.
- Al abrirla dos veces, la de Python puede dejar dos ventanas en Windows. Aquí sale al frente la que hay.

## Cómo se prueba
- `herramientas/prueba_ventana.py`: abre el programa de verdad y falla si la ventana no aparece o sale en blanco. Comprueba también el traspaso, con un navegador de mentira.
- `herramientas/abrir_contra_rust.py`: pasa `prueba_abrir.py` contra el de Rust.
- `rust/app/ci-pendiente.yml`: las mismas pruebas para la CI de Linux y Windows. Está fuera de `.github` porque falta el permiso para subirlo ahí. **Hasta entonces, la ventana de Windows compila, pero nadie la ha visto abrirse.**

## Cómo se deshace
Con `git revert`. La carpeta `ventana` se puede borrar sin perder el historial.
