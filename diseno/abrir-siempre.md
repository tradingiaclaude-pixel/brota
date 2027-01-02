# Brota se abre siempre (3.8.5)

## Para qué
Si otro programa tenía el puerto 8090, al abrir Brota pasaban 10 segundos sin ver nada. Después salía la página del otro programa, o una en blanco.

## Qué hace
Antes de esperar, mira quién tiene el puerto:

| Quién lo tiene | Qué pasa |
|---|---|
| Brota, la misma versión | Se enseña ese. Si se cierra en ese momento, lo releva el nuevo y se vuelve a abrir la página |
| Brota, otra versión | Espera 3 s por si se está actualizando. Si no se cierra, enseña ese, porque los datos son los mismos. Nunca lo cierra |
| Nadie, pero la 3.8.4 se acaba de cerrar | Linux guarda el puerto un minuto. Brota sale en menos de 1 s en la misma dirección, `localhost:8090`, por `::1` |
| Uno colgado | A los 3 s abre en otro puerto |
| Otro programa | En 1 s abre en otro puerto |

El otro puerto es siempre el mismo (18090 a 18094), así que abrir otra vez enseña el mismo Brota. En cuanto 8090 queda libre, también lo coge, para que la terminal lo encuentre.

## Quién puede usar el otro puerto
Lo mismo que el 8090: solo escucha en este equipo (127.0.0.1 o ::1), con las mismas comprobaciones.

## Lo que hay que saber
El navegador guarda tus pesos y «Seguir viendo» por dirección. En el otro puerto empiezan de nuevo; los del 8090 siguen ahí y vuelven con él. Historial, listas y suscripciones son los mismos.

## Cómo se prueba
`herramientas/prueba_abrir.py` arranca el programa de verdad en cada caso.
