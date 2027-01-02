# Algoritmo de la 3.8.5: buscar mejor

Por dentro. Sin mandos, botones ni textos nuevos, y sin red neuronal. No busca que pases más tiempo: busca acertar más.

## Cómo se mide
`herramientas/medir_algoritmo.js` crea un YouTube inventado y personas inventadas de las que se sabe qué les gusta. Usan el código real de `index.html` durante 30 días. Con semilla: los mismos números cada vez.

Es una simulación. Dice si un cambio va a mejor o a peor, no cuánto acertará con una persona de verdad.

## Qué fallaba
Brota juntaba tus palabras sueltas por orden de peso: «pan» con «guitarra». Esas búsquedas traían cosas que no gustaban, y eran las mismas cada día.

## Qué cambia
1. **Búsquedas:** cada día unas pocas de tus 16 palabras con más peso, cada una con otra que suele ir con ella en lo que ves. En el mismo día no cambian.
2. **Canales:** cada día otros de tus 10 con más peso, en vez de siempre los mismos.
3. **Suscripciones:** salen todas, pero más a menudo las que de verdad ves.
4. **«Me gusta»:** uno antiguo pesa menos que uno reciente. Nunca menos del 30 %.
5. **«Porque ves…»** ya no nombra canales que sigues pero no has visto: dice «De tus suscripciones».

Las peticiones a YouTube son las mismas: unas 16 por Inicio.

## Resultado
De los 12 primeros vídeos del Inicio, cuántos gustan de verdad. Perfiles y semillas que no se usaron para ajustar, 30 por perfil. La 3.8.4 se mide tal como se publicó, con su red neuronal:

| Perfil | 3.8.4 | 3.8.5 | Gana en |
|---|---|---|---|
| Gustos claros | 88,5 % | 91,9 % | 25 de 30 |
| Gustos mezclados | 87,4 % | 91,3 % | 24 de 30 |
| Pocos datos | 90,8 % | 92,4 % | 20 de 30 |
| Gustos que cambian | 65,5 % | 70,3 % | 23 de 30 |
| Muchas suscripciones | 90,6 % | 95,0 % | 27 de 30 |

Los vídeos repetidos bajan entre 4 y 8 puntos.

**Lo que empeora un poco:** hay entre 0,1 y 0,9 temas menos por Inicio. De los gustos de cada persona, aparecen algunos menos con muchas suscripciones (del 70,1 % al 67,9 %) y con gustos mezclados (del 49,8 % al 48,2 %). Dentro del Inicio, el orden de los vídeos acierta hasta 1,7 puntos menos. Con pocos datos, la mejora es pequeña.

## Lo que se probó y se dejó fuera
- Buscar palabras sueltas o repartir por temas: peor con gustos claros o que cambian.
- Penalizar lo ya enseñado: menos repetidos, pero acierta menos en varios perfiles.
- Olvidar antes, dos memorias, no contar lo que queda debajo de lo último que abriste, y corregir por la longitud del título: sin mejora clara.
- Contar menos lo que dejas a medias: gana en unos y pierde en otros.

## Quien tenía la red neuronal
Sus datos se quedan como estaban y no se usan. El acierto que midió la red no se enseña como actual: se calla hasta la siguiente medida.

## Cómo se prueba
`herramientas/prueba_algoritmo.js`.
