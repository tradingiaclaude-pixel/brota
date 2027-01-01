# «Tu semana», con temas, fuentes y corrección (3.8.6)

Estado: escrito antes de programar. Pendiente del visto bueno del responsable en la PR.

## Qué hay hoy
Bienestar ya tiene «Tu semana»: minutos, cuántos vídeos viste casi enteros y los cambios del algoritmo. No dice en qué se fue el tiempo ni qué ha aprendido Brota de ti, y si se equivoca hay que escribir una regla a mano.

## Qué añade
- **En qué se fue:** minutos por tema y por fuente (YouTube, PeerTube, Internet Archive) de los últimos 7 días. Es aproximado, y se dice: sale de la duración de cada vídeo y de la parte que viste.
- **Qué cree Brota que te gusta:** los temas que más pesan ahora en tu Inicio. Cada uno con «Más» y «Menos».
- «Más» y «Menos» escriben una regla normal («Menos guitarra»), la misma que se ve y se borra en Ajustes. Pulsar otra vez la quita.

## Qué no hace
Sin rachas, metas ni comparaciones, ni siquiera con tu semana anterior. Se calcula al abrir la página y no se guarda ni se envía.

## Datos
Nada nuevo: usa el historial y las reglas que ya existen.

## Cómo se prueba
`herramientas/prueba_semana.js`: los minutos cuadran, solo cuentan 7 días, y corregir pone y quita la regla.
