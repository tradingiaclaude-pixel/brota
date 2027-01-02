# Tus datos, a salvo (3.8.5)

Estado: escrito antes de programar. Pendiente del visto bueno del responsable en la PR.

## Qué falla hoy (comprobado en `main`, f45c24b)

1. **Sin salida si el archivo se daña.** Desde #163 y #169, Brota no escribe encima de un `datos.json` que no puede leer, y avisa. Es lo correcto, pero ahí se quedaba: a los 9 segundos el aviso se va, sale la bienvenida como si Brota fuera nueva y nada se guarda nunca más. Quien no sepa buscar la carpeta `copias` no puede volver.
2. **Se pierde lo último que pulsas.** Con la orden `brota` y los agentes (#160) ya es normal que otro programa guarde mientras tienes Brota abierta. Si pasa, tu siguiente cambio (un «Me gusta», un vídeo guardado) se tira y se carga lo del otro, aunque el botón siga encendido.
3. **Un apagón puede dejar el archivo vacío.** Se escribe aparte y se cambia de golpe, pero sin pedir al sistema que lo lleve al disco antes.

## Qué hará

### Recuperar una copia
- Si tus datos no se pueden leer, las páginas que los enseñan (Inicio, Suscripciones, Biblioteca, Bienestar…) dicen qué ha pasado en vez de salir vacías. Buscar y ver vídeos sigue funcionando.
- Con el archivo dañado se ofrecen las copias diarias que ya hace Brota (las 7 últimas, solo las que se leen bien), con su fecha y cuánto tienen. Sin copias, se puede empezar de cero. Las dos cosas dejan el archivo dañado aparte (`datos.json.roto-…`): no se borra nada.
- Si el archivo está bien pero ocupado, solo se ofrece volver a intentarlo.

### Unir en vez de tirar
- La página recuerda cómo estaban tus datos la última vez que coincidían con los guardados. Si otro guardó después, compara las tres versiones: lo que solo has cambiado tú se queda, lo que solo ha cambiado el otro entra, y en las listas (historial, me gusta, tus listas…) se unen por su identificador. Si los dos habéis cambiado el mismo valor suelto, vale el tuyo, que es el último.
- Después se vuelve a guardar. Como mucho, diez intentos.

### Escribir hasta el disco
- Antes de cambiar el archivo se pide al sistema que lo escriba de verdad (`fsync`). Si falla, no queda el temporal ocupando sitio.

## Puertas nuevas
`GET` y `POST /api/copias`. Solo desde este equipo y desde la propia página de Brota: un invitado de la red u otra web reciben un 403. Cada cual ve solo las copias de sus datos. Nunca cambia un archivo que se lee bien, y nunca enseña rutas.

## Qué no hace
- No recupera los mensajes ni los perfiles (`chat.json`, `usuarios.json`): de esos no hay copia diaria.
- No cambia el formato de `datos.json`: se puede volver a la 3.8.4.

## Cómo se prueba
- `herramientas/prueba_copias.py`: archivo dañado, ocupado y sano, con y sin copias, copia también dañada, invitado, otra web y cuenta de Google.
- `herramientas/prueba_unir.js`: la unión de las tres versiones, y dos programas guardando a la vez contra el servidor de verdad.
- En el navegador: dañar el archivo, recuperar la copia y pulsar «Me gusta» mientras otro programa guarda.
