# Exportar las suscripciones a CSV (3.8.5)

Estado: rehace la #102 (de la época de la 3.8.2) sobre el código de hoy. Pendiente del visto bueno del responsable en la PR.

## Para qué
Llevarte tus canales a otra app, o guardarlos. El archivo tiene el mismo formato que el `subscriptions.csv` de Google Takeout, que Brota ya sabe importar.

## Qué hace
- Botón «Exportar CSV» en Suscripciones, si tienes canales. Se hace en tu equipo: no se pide nada a YouTube.
- Los nombres que empiezan por `=`, `+`, `-` o `@` llevan un apóstrofo delante para que una hoja de cálculo no los ejecute como fórmula. Al importar, Brota lo quita.
- Los canales sin identificador de YouTube (`UC…`) no caben en ese formato. Si hay alguno, se dice cuántos se quedan fuera.

## Una sola forma de guardar archivos
Hoy cada botón que guarda un archivo repite el mismo código. Pasa a haber una función (`bajar`) para todos: tus datos, la copia de la clave, las suscripciones y la lista de espera.

En Android, el visor de Brota no descarga archivos (lo vio el equipo en la #102). Ahí se enseña el texto con un botón para copiarlo. Así «Descargar todos mis datos», que es lo que se pide antes de reinstalar en Android, deja de no hacer nada.

## Qué no hace
- No importa el historial de Takeout.

## Cómo se prueba
- `herramientas/prueba_exportar.js`: el archivo, las fórmulas, los que se quedan fuera, ida y vuelta con el servidor de verdad, y Android.
- `herramientas/prueba_importar_subs.py`: el apóstrofo se quita al importar.
