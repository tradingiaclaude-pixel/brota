# «Tengo un rato» (3.8.6)

Estado: escrito antes de programar. Pendiente del visto bueno del responsable en la PR.

## Para qué
Entrar a ver algo con 15 minutos libres y salir a los 15 minutos. Hoy la reproducción automática sigue sola y quien mira la hora eres tú.

## Qué hará
- En Inicio, «Tengo un rato» con 15, 30 y 60 minutos.
- Brota prepara una lista que cabe en ese tiempo y la enseña antes de empezar: cada vídeo, por qué está, cuánto dura y el total. Nunca se pasa.
- Cada vídeo se puede quitar y entra otro que quepa. «Otra lista» la cambia entera.
- «Empezar» los pone en orden. Junto al vídeo se ve por dónde vas y lo que queda.
- Al acabar el último, Brota se para y lo dice. No sigue sola ni propone más.

## De dónde salen
De lo que ya tienes, en este orden: lo que dejaste a medias (cuenta solo lo que falta), Ver más tarde, tus listas y el Inicio que Brota ya había preparado. Si ese Inicio está hecho, no se pide nada a YouTube para hacer la lista. Solo si no lo hay, o con el perfil infantil, se prepara como al abrir Inicio.

No entran: directos, vídeos sin duración conocida, los que ya has visto, lo oculto o bloqueado, los Shorts si los tienes ocultos, ni fuentes apagadas. De noche, solo lo que guardaste y tus suscripciones. Como mucho, tres de un mismo canal.

## Bienestar
- Si tu límite diario deja menos tiempo, manda el límite, y se dice.
- No hay metas ni cuenta de ratos. No se guarda cuántas veces lo usas.

## Datos
Nada nuevo en `datos.json`. La lista en marcha se recuerda solo en la pestaña (`sessionStorage`): si recargas a mitad, sigue acabándose donde debe.

## Cómo se prueba
`herramientas/prueba_rato.js`: nunca se pasa, llena bien el hueco, respeta bloqueos, noche, límite y fuentes, quitar y cambiar, y que al final se para. Y en el navegador, hasta el final.
