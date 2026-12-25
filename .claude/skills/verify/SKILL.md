---
name: verify
description: Comprobar un cambio de Brota usándola de verdad, como un usuario, e intentar romperlo. Úsala antes de dar por hecho un cambio o abrir una PR.
---

# Verificar un cambio de Brota

Que las pruebas pasen no basta: hay que ver el cambio funcionando y tratar de romperlo. Antes, lee `PRINCIPIOS.md`.

Funciona en Windows y en Linux. En Linux, `python3` si `python` no existe.

**Nunca** el puerto 8090 (es el Brota instalado), ni sus datos, ni el perfil del navegador de nadie.

## 1. Pruebas

```
python -X utf8 .claude/skills/verify/comprobar.py
```

Ejecuta las pruebas de `herramientas/` que no piden navegador ni Brota instalado. Sin `node` las de JavaScript salen como SALTADA: dilo en el informe. Si tocaste `rust/`: `cd rust && cargo test`.

## 2. Arrancar

```
python -X utf8 .claude/skills/verify/servidor_falso.py 8765
```

Es el Brota de verdad (`server.py` e `index.html`) con datos temporales y un «YouTube» falso en este ordenador. Imprime la dirección y la de `/fallo` para romper el vídeo. Para algo que necesite YouTube real: `BROTA_HOME=<carpeta temporal> python server.py 8091` (PowerShell: `$env:BROTA_HOME="<carpeta temporal>"; python server.py 8091`), con pocas peticiones.

## 3. Usarla como un usuario

En un navegador con perfil propio y desechable, haz el recorrido entero que toca el cambio, pulsando lo que pulsaría una persona. Mira la pantalla, la consola y `brota.log` en la carpeta de datos.

## 4. Intentar romperlo

Elige lo que tenga sentido para el cambio y añade lo que se te ocurra:

- **Red:** `/fallo?modo=lento&segundos=45&veces=4`, `modo=caido&veces=99`, `modo=bien`.
- **Prisas:** pulsar dos veces, cambiar de página a mitad, recargar, atrás y adelante, dos pestañas.
- **Sitio:** ventana de 375 px, pestaña oculta, solo teclado, otro idioma.
- **Datos:** carpeta vacía, listas enormes, texto con tildes, emojis y HTML, un `datos.json` roto.
- **Quién:** invitado desde otro equipo, perfil infantil con PIN, `Host` ajeno.
- **A la vez:** dos programas guardando.

Trampas al probar el vídeo lento:
- Usa un id distinto en cada intento (`#/watch/bbbbbbbbbbb`): el navegador guarda el anterior.
- Pon el fallo desde una página sin vídeo, o lo gasta el que está sonando.
- Brota repite una vez cada trozo: para que se note hacen falta `veces=4`.
- Mide contra «no hacer nada». Un botón que desaparece el aviso no prueba que sirva.

## 5. Informar

- **Ejecutado:** órdenes y pasos, con su resultado.
- **Visto:** lo que salió en pantalla, con tiempos si importan.
- **Roto:** cada fallo con los pasos para repetirlo.
- **Sin probar:** lo que no pudiste, y por qué.

No escribas «funciona» sobre algo que no viste. Cierra solo los procesos que abriste.

Un fallo de seguridad no se cuenta en una PR ni en una incidencia: se avisa en privado al responsable.
