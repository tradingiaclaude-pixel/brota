# Buscar en lo tuyo (3.8.6)

Estado: escrito antes de programar. Pendiente del visto bueno del responsable en la PR.

## Para qué
«Aquel vídeo de pan que vi hace dos semanas.» Hoy hay que bajar por el historial entero o buscarlo otra vez en YouTube.

## Qué hará
- En Biblioteca, un buscador que mira tu historial, Me gusta, Ver más tarde, tus listas y tus suscripciones, mientras escribes.
- Da igual poner tildes o mayúsculas, y el orden de las palabras. Tienen que estar todas, en el título o en el canal.
- Cada vídeo sale una vez y dice dónde está: «Historial, 12 dic», «Me gusta», «Recetas».
- Se puede mirar solo en una parte.
- En la página de resultados de siempre, una línea dice cuántos tienes tú, si hay alguno.

## Privacidad
Se busca dentro de la página. Lo que escribes en este buscador no se envía a ningún sitio ni se apunta en tus búsquedas recientes. Las miniaturas de los resultados sí se piden a YouTube, como en el resto de Brota; sin internet salen los títulos sin foto.

## Datos
No guarda nada.

## Cómo se prueba
`herramientas/prueba_lo_tuyo.js`: tildes, varias palabras, repetidos, filtros, nombres con código dentro y 5.000 vídeos en menos de 200 ms. Y que no pide nada al servidor.
