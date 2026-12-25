# Pasar tu Brota de Windows a Linux Mint

Probado en el CI con datos inventados creados en Windows y abiertos en Linux Mint 27.

**En Windows, antes de borrar nada**

1. Si usas los mensajes: abre Mensajes, pulsa «Guardar una copia», pon una contraseña y guarda ese archivo en un USB. Sin él no podrás leer los mensajes antiguos.
2. Apunta el nombre de tu perfil, tal cual.
3. Cierra Brota.
4. Pulsa Windows + R, escribe `%APPDATA%\Brota` y acepta. Copia todo lo que hay dentro al USB, menos la carpeta `ventana`.

**En Linux Mint**

5. Instala `Brota-Linux.deb` (doble clic). Todavía no lo abras. Si ya lo abriste: menú, clic derecho en Brota, «Cerrar Brota».
6. En tu carpeta personal pulsa Ctrl + H para ver las carpetas ocultas y entra en `.local/share`. Crea la carpeta `Brota` si no está y pega dentro lo copiado (sustituye si pregunta).
7. Abre Brota. Deben estar tus suscripciones, historial, temas, listas y gustos.
8. En Mensajes, escribe el mismo nombre de perfil. Brota pregunta si ese perfil es el tuyo: pulsa «Sí, es el mío». Después pulsa «Recuperar una copia» con el archivo del paso 1.
9. Cuando todo esté, borra del USB la carpeta copiada: lleva tus conversaciones y tus sesiones de Brota.

**Lo que no viaja** (lo guarda el navegador, no Brota)

- Por dónde ibas en cada vídeo, el tiempo visto de cada día, las búsquedas recientes y las preferencias de pantalla.
- Si entrabas con Google, hay que volver a entrar.
- «Descargar todos mis datos» sirve para guardarlos o leerlos, pero Brota no sabe importar ese archivo: usa la carpeta.
