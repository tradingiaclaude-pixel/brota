# Algoritmo de Brota 3.8.2: nuevo en modo prueba (T73)

Estado: diseño, pendiente de revisión del CPO. El algoritmo no se programa hasta que se apruebe.

## Qué hace la 3.8.2
1. Sigue mandando el algoritmo actual: el orden del Inicio no cambia.
2. El nuevo se entrena y se mide en el dispositivo, sin mover el Inicio y sin enviar nada.
3. Entra solo, en ese dispositivo, cuando cumple la tabla. Si no la cumple, sigue el actual. Siempre se puede volver al anterior.
4. La app dice en qué está: «reuniendo datos (X de 20 Inicios y Y de 300 parejas)», «no mejora» o «activo» (textos del CPO).
5. Las notas de la versión no dicen que recomienda mejor: dicen que lo prueba y lo activa si gana.

## El problema de hoy
- `evolve()` reparte **parejas sueltas** (`i % 5`): parejas del mismo Inicio caen en entrenamiento y en prueba, y el acierto sale inflado.
- Solo se guardan 30 Inicios (`S.shown.slice(-30)`), pocos para medir.

## Palabras
- **Inicio:** una entrada de `S.shown`: una pantalla de inicio calculada, con su fecha y hasta 24 vídeos con sus 8 rasgos.
- **Pareja:** «elegiste este y no aquel» dentro del mismo Inicio. Peso como hoy (`feedPairs`): ×2 si el primero tiene «me gusta», ×2 si el segundo se saltó u ocultó.

## Medida: una prueba hacia delante
1. **Corte.** En una fecha se congelan los dos: el actual tal como está y el nuevo entrenado solo con lo anterior.
2. **Apartados.** Todos los Inicios posteriores al corte, enteros, hasta juntar al menos 20 Inicios con pareja **y** 300 parejas. Ninguno de los dos los ha visto.
3. **Una sola medición** con esos Inicios. Para volver a medir hace falta un corte nuevo y otros 20 Inicios y 300 parejas que no se hayan usado.

La Biblioteca no tiene Inicio: solo entrena, con lo fechado antes del corte: se excluyen sus parejas de Inicios posteriores al corte. Con ella nunca se mide el acierto ni se decide si el nuevo entra: solo sirve para entrenar. Tampoco elige entre candidatos: sin 10 parejas de Inicios para validar, el actual no cambia pesos, red ni forma de aprender.

| Punto | «Entra si» se cumple **todo** |
|---|---|
| Acierto | Parejas apartadas bien ordenadas, ponderadas por su peso. Se mide exactamente el modelo que se instalaría (semilla 1, fijada aquí): sube 1 punto o más sobre el actual |
| Intervalo | Se remuestrean Inicios apartados enteros 10.000 veces, mismas parejas para los dos. El extremo bajo del intervalo del 95 % de la diferencia queda por encima de 0 |
| Olvido | En los Inicios anteriores al corte, el nuevo no baja más de 2 puntos respecto a su versión anterior |
| Tiempo | Entrenar el nuevo tarda como mucho el triple que el actual (mediana de 5, en el mismo dispositivo). Era el doble: se cambió el 22/12 porque el cálculo ya no para la pantalla y, con unas 1,8 veces medidas, el ruido del reloj podía descartar a un ganador y gastar sus 20 Inicios |
| Freno | Con el freno de tiempo puesto no se cambia nada |

Si el actual ha cambiado desde el corte, además el nuevo no pierde contra el de ahora en esos mismos Inicios (el actual puede haber aprendido de ellos, así que la regla peca de prudente), y el porcentaje que se enseña es el del que se sustituye.

Con la mejora automática apagada, la propuesta se queda hasta que se acepta, se rechaza o se enciende; mientras, no hay corte nuevo.

El punto mínimo de mejora y el intervalo se calculan contra el actual congelado en el corte; contra el de ahora solo se exige no perder. Para ver el olvido, uno de cada cinco Inicios anteriores al corte no entra en el entrenamiento del nuevo. El actual también mide solo con Inicios; si no llegan a 10 parejas, no apunta acierto ni cambia nada.

Con menos datos: «reuniendo datos». La 3.8.2 no muestra textos de estado (sin cambios de interfaz): el estado solo se guarda. Si entra, se instala ese mismo modelo medido. Límite conocido: cada nuevo intento con datos nuevos es otra ocasión de que gane por azar. El cálculo pesado (entrenar y remuestrear) va en un Worker con las mismas funciones, para no parar la pantalla; si no hay Worker se calcula donde antes. Si mientras tanto cambias o borras el algoritmo, el resultado se descarta.

## El algoritmo nuevo
- La misma red de 8 rasgos y una capa. **Parte de la red ya aprendida** (`S.genes.red`); solo si no hay ninguna empieza con 4 neuronas.
- **Crece cuando se queda corta:** una pasada es recorrer una vez, en orden aleatorio, todas las parejas de entrenamiento; son 30, como hoy. Tras la 10 y la 20 (un tercio y dos tercios: deja tiempo a que la pérdida se asiente; fijado antes de medir), si la pérdida ha bajado menos de un 1 % y el acierto de entrenamiento está por debajo del 90 %, añade 2 neuronas (tope 16). Las nuevas salen con peso de salida 0: al crecer no cambia ninguna predicción.
- **No olvida:** cada entrenamiento usa mitad parejas de los 20 Inicios más recientes y mitad de los anteriores, al azar.
- Se mantienen el interruptor `sinRed`, «¿Por qué veo esto?», el algoritmo sano (con sus topes), el freno de tiempo y la vuelta atrás.

## El algoritmo actual
No cambia, salvo su medida: aparta Inicios enteros (los más recientes) en lugar de parejas sueltas, con sus mismos umbrales. El porcentaje que enseña puede **bajar** al medirse bien; la app lo explica.

## Datos de 3.8.1
Se abren tal cual: no se borra ni se reinicia `S.genes` ni `S.shown`; solo se añaden campos. Se guardan 150 Inicios en lugar de 30 (unos cientos de KB; se mide). Los Inicios ya guardados sirven para entrenar, no para medir.

## Que no haga lenta la app
Se mide el entrenamiento en PC y, si se puede, en Android. Si bloquea la pantalla más de 1 segundo, se avisa antes de seguir.

## Lo que no demuestran las pruebas
Con parejas inventadas (semillas 1 a 5) se comprueba que el medidor y el crecimiento funcionan y se compara 3.8.1 con el nuevo en ese mundo inventado. **No demuestran que recomiende mejor a una persona real**: eso solo lo dirá la prueba en su dispositivo.

## Pasos
1. Partir por Inicio y sacar el medidor, con pruebas (Node, sin dependencias).
2. Guardar 150 Inicios, sin perder datos.
3. Red que crece y repaso; corte, prueba y texto de estado.

## Deshacer
Cada paso es una PR que se revierte con `git revert`. En la app, «volver al anterior» y el interruptor `sinRed`.
