# Algoritmo de Brota 3.8.2: primero medir bien (T73)

Estado: diseño, pendiente de revisión del CPO. No se cambia `index.html` hasta que se apruebe.

## El problema de hoy
- `evolve()` reparte **parejas sueltas** entre entrenar y medir (`i % 5`). Parejas del mismo Inicio, con los mismos vídeos, caen en los dos lados y el acierto sale inflado.
- Decide con 10 parejas y 1 punto de diferencia: con tan pocas, puede ser azar.
- Solo se guardan 30 Inicios (`S.shown.slice(-30)`).

## Palabras
- **Inicio:** una entrada de `S.shown`: una pantalla de inicio calculada, con su fecha y hasta 24 vídeos con sus 8 rasgos. Siempre va entera a un lado.
- **Pareja:** «elegiste este y no aquel» dentro del mismo Inicio. Peso como hoy: ×2 si el primero tiene «me gusta», ×2 si el segundo se saltó u ocultó.

## Medida (decide si el algoritmo nuevo sustituye al de 3.8.1)
| Punto | Regla |
|---|---|
| Apartado | Los Inicios más recientes, enteros. Al menos 20 Inicios con parejas y 300 parejas |
| Fuga | Los vídeos de los Inicios apartados se quitan de las parejas de entrenamiento |
| Biblioteca | No tiene Inicio: solo sirve para entrenar, nunca para medir. Sin nada fechado después del corte |
| Acierto | Parte de las parejas apartadas bien ordenadas, ponderada por el peso de la pareja, como hoy |
| Azar | Semillas 1 a 5 (generador con semilla en lugar de `Math.random` al medir); se compara la media |
| Intervalo | Se remuestrean Inicios apartados enteros 10.000 veces, con las mismas parejas para los dos; intervalo del 95 % de la diferencia (percentiles) |
| Entra si | La media sube 1 punto o más **y** el extremo bajo del intervalo queda por encima de 0 |
| Faltan datos | «No se decide» y se queda el actual |
| Tiempo | Mediana de 5 entrenamientos con los mismos datos en el mismo equipo; el nuevo, como mucho el doble |
| Olvido | Acierto en los Inicios antiguos tras aprender de los nuevos; cae como máximo 2 puntos |

Las parejas inventadas solo prueban que el medidor funciona. Decidir necesita parejas reales: un archivo solo con números (rasgos, peso, fecha, número de Inicio), exportado por el usuario en su equipo y con su permiso. No entra en el repositorio.

## Consecuencia que hay que saber
Con 30 Inicios guardados no hay datos para decidir: apartando 20 quedan 10 para entrenar, y muchos Inicios no dan ninguna pareja. Por eso:
1. 3.8.2 guarda **150 Inicios** (unos cientos de KB en el dispositivo; se mide antes).
2. Hasta que haya datos, el resultado honesto es «no se decide»: se queda la red actual.
3. La regla de la tabla vale también para la automejora dentro de la app. Aplicará cambios con mucha menos frecuencia que hoy.

## Algoritmo candidato (se construye después del medidor)
- La misma red de 8 rasgos y una capa, que empieza con 4 neuronas y añade 2 cuando el error de entrenamiento deja de bajar, con tope 16.
- Para no olvidar: cada entrenamiento mezcla parejas antiguas y recientes.
- Sigue en el dispositivo, con su interruptor, «¿Por qué veo esto?» y vuelta atrás.

## Pasos
1. Partir por Inicio y sacar el medidor, con pruebas (Node, sin dependencias).
2. Guardar 150 Inicios.
3. Red que crece y repaso; medir contra la actual.

## Deshacer
Cada paso es una PR que se revierte con `git revert`.
