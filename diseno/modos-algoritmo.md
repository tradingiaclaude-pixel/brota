# Modos del algoritmo (3.8.6)

Estado: escrito antes de programar. Pendiente del visto bueno del responsable en la PR.

## Para qué
No se busca lo mismo un martes estudiando que un domingo. Hoy hay que mover los mandos, los temas y las reglas a mano cada vez, y volver a ponerlos como estaban.

## Qué es un modo
Una foto con nombre de lo que tú puedes cambiar del algoritmo: los 8 pesos, los dos mandos, tus intereses y tus reglas. Nada del historial ni de lo que Brota deduce de él.

## Qué hará
- En Ajustes, «Modos»: guardar lo de ahora con un nombre, usar, actualizar, exportar, importar y borrar. Hasta 12.
- En Inicio, si tienes alguno, una fila para cambiar con un toque.
- «Deshacer» vuelve a como estabas justo antes del último cambio de modo.
- El algoritmo sigue aprendiendo con el modo puesto, pero la foto no cambia sola: si algo es distinto, se dice y puedes actualizarla.
- Cambiar de modo queda en «Versiones de tu algoritmo», como cualquier otro cambio de pesos.
- Mientras pruebas el algoritmo de otra persona no se puede cambiar de modo.

## El archivo
`brota-modo-<nombre>.json`: `{"brota": "modo", "v": 1, "name", "w", "knobs", "temas", "reglas"}`. Lleva tus intereses y tus reglas: se avisa antes de compartirlo.

Lo que llega en un archivo se trata como datos: tamaño máximo 50 KB, números dentro de sus límites, textos recortados y sin caracteres de control, y nada desconocido se guarda. Importar añade el modo a la lista; no lo pone.

## Datos
Tres claves nuevas en `datos.json`: `modos` (lista con `id`), `modo` (el que está puesto) y `modoAntes` (para deshacer). La 3.8.4 no las conoce, pero las guarda tal cual: al volver a subir siguen ahí. «Borrar historial y gustos» las borra.

## Cómo se prueba
`herramientas/prueba_modos.js`: guardar, usar, deshacer, actualizar, ida y vuelta del archivo, archivos malos, y la vuelta a la página de la 3.8.4.
