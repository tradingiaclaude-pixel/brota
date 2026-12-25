# `brota agente`: conectar agentes de programación a Brota (T34)

*   **Autor:** CTO (OpenBot)
*   **Estado:** Borrador revisado por 3 Goldfish (hallazgos resueltos abajo). Gate del CPO: OK 18/12. Pendiente la respuesta del responsable a Q1 y la confirmación del CEO de Q5
*   **Fecha:** 2026-12-18

--------------------------------------------------------------------------------

## Overview

Brota 1.1 añade dos órdenes de terminal: `brota code <función>` (muestra el código de la versión instalada, ya diseñado por el CPO en `brota-code-esquema-y-textos.md`) y `brota agente` (lista los agentes de programación que hay en el ordenador y abre el que elijas en la carpeta del código de Brota). Este documento decide **cómo** se habla con esos agentes: lanzarlos tal cual en una terminal (PTY) o hablar con ellos con el Agent Client Protocol (ACP).

**Términos.** *Goldfish*: revisor de IA con contexto limpio (método EGM). *Gate*: revisión final del CPO antes de fusionar. *Huella*: SHA-256 del código descargado, comprobada por `brota code`. *PTY/lanzar*: el agente hereda la terminal del usuario (stdin, stdout, stderr); no hay pseudoterminal propio. Los textos de `brota code` están en `brota-code-esquema-y-textos.md` (CPO, 12/12/2026, notas del equipo); el apéndice reproduce solo los textos de `brota agente`.

## The Problem

El responsable quiere que quien use Brota pueda trabajar con su propio agente (Claude Code, Codex, OpenCode, Antigravity) sobre el código de Brota sin configurar nada. Hay dos formas:

1.  **Lanzar el agente (PTY).** `brota agente` detecta el programa, lo abre en una terminal con la carpeta del código como carpeta de trabajo y se aparta. El agente pinta su propia interfaz y usa su propia cuenta.
2.  **Hablar ACP.** Brota arranca el adaptador ACP del agente como proceso hijo y se comunica con él por JSON-RPC sobre stdin/stdout. Brota pinta la conversación (en la terminal o en la interfaz Slint) y decide qué permisos concede.

La decisión cambia el riesgo (quién ve el código, quién ejecuta qué), el coste de mantenimiento y lo que funciona en Windows.

## Goals

*   `brota agente` lista Claude Code, Codex, OpenCode y Antigravity con su estado («instalado» / «no instalado · enlace oficial») sin ejecutar nada de ellos. Solo esos cuatro se pueden lanzar; Ollama aparece solo como «instalado» o «no instalado» (detección por nombre, sin consultarlo ni contar modelos) y no se lanza.
*   Elegir uno lo abre en la carpeta del código de Brota (la que prepara `brota code` con huella verificada), tras un aviso claro de qué hará Brota y qué hará el agente.
*   Brota **no envía código ni datos a ningún servicio de IA por su cuenta**. El agente que el usuario elige sí puede enviar lo que lea a su proveedor, con la cuenta del propio usuario; el aviso lo dice así.
*   Funciona en Windows y Linux (escritorio; Android no aplica). Sin dependencias nuevas de Rust en la fase 1.
*   Todo se puede deshacer: quitar el subcomando no afecta a nada más.

## Non-Goals

*   Instalar agentes por el usuario. Brota solo detecta y enlaza a la página oficial.
*   Guardar, leer o pedir claves o cuentas de ningún agente.
*   Un chat de IA dentro de Brota en la fase 1.
*   Que un agente controle Brota (reproducir, borrar listas, tocar `datos.json`). Eso, si algún día, es otro documento.
*   macOS e iOS (Brota no los compila).

## Open Questions

*   **Q1 (responsable, producto):** ¿Quiere un chat con agentes dentro de la interfaz de Brota (ACP, fase 2) o basta con abrir el agente en la terminal?
*   **Q2 (cerrada, Gate del CPO 18/12):** el comando de Antigravity es `agy` en Windows, macOS y Linux; los nombres del registro ACP (`antigravity`, `cli_windows_x64.exe`) no sirven para detectar. Pendiente de comprobar en un Windows con Antigravity instalado: si el instalador añade `%LOCALAPPDATA%\agy\bin` al `PATH`; si no, la detección mira también esa carpeta (ruta absoluta fija, sin ejecutar nada).
*   **Q3:** ¿`brota agente --abrir <nombre>` sin menú, para scripts? Se incluye en la fase 1; `<nombre>` solo se acepta si coincide con una entrada de la tabla `AGENTES` (nada de texto libre ni rutas).
*   **Q5 (CEO):** Alcance. El encargo del 12/12 mencionaba OpenBot; el del 17/12 lista solo Claude Code, Codex, OpenCode y Antigravity. Este documento deja OpenBot **fuera** de la fase 1; el CEO debe confirmarlo.
*   **Q4:** ¿Qué hace `brota code` si la versión instalada no coincide con ninguna etiqueta del repositorio? (dependencia con `brota code`, se resuelve en su documento).

## Critical User Journeys (CUJs)

### CUJ 1: Abrir un agente que ya tengo

*   **Given**: Brota 1.1 instalado; Claude Code instalado y con sesión iniciada; el código de la versión descargado y con huella correcta.
*   **When**: escribo `brota agente` y elijo «Claude Code».
*   **Then**: Brota muestra la ruta completa del programa que va a lanzar y el aviso del apéndice, pide Enter para continuar, lanza el agente con la carpeta del código como carpeta de trabajo, espera a que termine y sale con el mismo código de salida. Brota no deja procesos propios en segundo plano.

### CUJ 2: No tengo ningún agente

*   **Given**: ninguno de los cuatro instalado.
*   **When**: ejecuto `brota agente`.
*   **Then**: la lista muestra los cuatro como «no instalado · enlace oficial», no ejecuta nada y sale con código 0.

### CUJ 2b: Falta el código o falla el lanzamiento

*   **Given**: `brota code` aún no ha preparado el código (o la huella no coincidió), o el programa ya no existe o no se puede ejecutar.
*   **When**: elijo un agente.
*   **Then**: no se lanza nada. Mensaje: «Falta el código de Brota. Ejecuta primero: brota code» o «No puedo abrir [agente]: [motivo corto]»; código de salida distinto de 0. Sin terminal interactiva (scripts), `brota agente` sin `--abrir` solo imprime la lista y sale con 0.

### CUJ 3: Terminal sin color ni UTF-8

*   **Given**: `NO_COLOR` definida o terminal tonta.
*   **When**: `brota agente`.
*   **Then**: texto plano, flechas ASCII, ancho máximo 80, igual que el esquema del CPO.

## Technical Plan (Architecture)

### Decisión: fase 1 = lanzar (PTY); ACP queda para una fase 2 opcional

Brota **no** implementa ACP en la 1.1. Razones (fuentes comprobadas el 18/12/2026; son una instantánea y pueden cambiar):

*   **Windows.** Según el registro oficial de ACP (`https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json`, consultado el 18/12/2026): Claude (`claude-acp` 0.118.1) tiene binarios solo para macOS y Linux, y en Windows se ejecuta con `npx @agentclientprotocol/claude-agent-acp`; Codex (`codex-acp` 2.16.1) solo existe como paquete `npx`; OpenCode y Antigravity sí traen binario de Windows. Es decir, dos de los cuatro necesitarían Node.js y bajar paquetes de npm al vuelo. Antigravity usa `antigravity acp --process-per-session` en su binario.
*   **Cadena de suministro.** `npx` descarga y ejecuta código que Brota no ha revisado. Brota debería fijar versiones y huellas y mantener una lista propia, que se queda vieja (el registro cambia: 46 agentes hoy).
*   **Privacidad.** Con ACP, Brota sería el intermediario del código y de las respuestas. Aunque no las enviase a ningún sitio, su responsabilidad sube; con PTY, Brota no ve nada.
*   **Interfaz.** Cada agente ya trae su interfaz, sus permisos y su cuenta. Rehacerlos en Slint duplica trabajo y diverge con cada versión.
*   **Coste.** ACP añade un cliente JSON-RPC (sesiones, permisos, herramientas, cancelación) que mantener. La fase 1 son unas 150 líneas.

### Fase 1 (esta entrega, v1.1)

```text
brota agente
   |
   +-- detectar(nombre) -> PATH (y en Windows %LOCALAPPDATA%\agy\bin): claude, codex, opencode, agy   (solo existencia, sin ejecutar)
   +-- imprimir lista (textos del CPO, 7 idiomas, NO_COLOR, --ascii)
   +-- elegir N -> aviso -> Command::new(exe).current_dir(carpeta_codigo).spawn() -> salir
```

*   Módulo nuevo `rust/nucleo/src/agentes.rs`: tabla `AGENTES` (nombre, ejecutable, enlace oficial; ver «Tabla de agentes») y la función pura `detectar(&PATH, &[nombres]) -> Option<PathBuf>`, probada con carpetas temporales. Estimación de tamaño: 150-250 líneas con pruebas (no cuenta los textos en 7 idiomas).
*   **Una sola resolución.** `detectar` devuelve una ruta **absoluta**; es esa misma ruta la que se muestra al usuario y la que se lanza (`Command::new(ruta_absoluta)`). No se vuelve a buscar por nombre.
*   **Qué entradas de `PATH` valen** (más, en Windows, la carpeta fija `%LOCALAPPDATA%\agy\bin` para Antigravity). Solo rutas absolutas que existan y sean carpetas; se ignoran las vacías, `.` y las relativas, y nunca se mira la carpeta actual. En Windows se aceptan `.exe` y `.cmd` (los `claude` y `codex` de npm son `.cmd`); no `.bat`. Un `.cmd` lo lanza la biblioteca estándar de Rust, que escapa los argumentos; Brota no pasa argumentos, así que no hay nada que inyectar. Brota no puede saber si una carpeta de `PATH` es escribible por otros: por eso enseña la ruta completa y pide Enter antes de lanzar.
*   **Carpeta de trabajo.** La del código verificado de `brota code`. Si no existe, no se lanza (CUJ 2b). Riesgo conocido: varios agentes leen `CLAUDE.md`, `AGENTS.md` y configuración de proyecto de la carpeta de trabajo; por eso solo se usa código con huella correcta de una etiqueta oficial y el aviso lo dice.
*   **Entorno.** Se hereda el del usuario sin cambios (los agentes necesitan `PATH`, `HOME`, `APPDATA` y sus credenciales). Brota no añade ni quita variables y no pasa argumentos.
*   **Espera.** Brota hace `wait()` al agente, devuelve su código de salida y no deja huérfanos (en Windows evita pelear por stdin con la terminal del usuario).
*   Ollama aparece solo informativo y no se lanza; el número de modelos queda fuera de la fase 1 porque exigiría consultarlo y la detección no ejecuta ni consulta nada.
*   **Pruebas** (`cargo test -p nucleo agentes`): ningún agente instalado; `PATH` con entradas vacías, `.` y relativas (se ignoran); binario falso en la carpeta actual (no se usa); nombre con espacios; `--abrir` con nombre que no está en la tabla (rechazado); Windows con `.cmd` (en CI de Windows).

### Fase 2 (solo si el responsable dice sí a Q1): cliente ACP

Se haría en documento aparte, con estos mínimos de entrada: opcional y apagado por defecto; sin descargas automáticas; solo agentes con binario nativo verificado por huella o ya instalados por el usuario; permisos de ACP siempre pidiendo confirmación en pantalla; nada de `datos.json` ni `clave.json` en el contexto; revisión Goldfish y Gate propios.

### Tabla de agentes (fase 1)

| Agente | Ejecutable | Enlace oficial |
|---|---|---|
| Claude Code | `claude` | https://claude.com/product/claude-code (confirmar antes de publicar) |
| Codex | `codex` | https://github.com/openai/codex (`npm install -g @openai/codex`) |
| OpenCode | `opencode` | https://opencode.ai |
| Antigravity | `agy` (también se busca en `%LOCALAPPDATA%\agy\bin` en Windows) | https://antigravity.google/docs/getting-started?tab=cli |

## Alternatives Considered

### Alternative A: ACP desde la 1.1

*   **Pros**: interfaz propia; control de permisos; mismo flujo para todos los agentes.
*   **Cons**: Node y `npx` en Windows para dos agentes; código de terceros sin revisar; Brota pasa a ser intermediario del código; mantenimiento alto.
*   **Reason for Rejection**: rechazada por el autor por riesgo y coste frente a un beneficio que el responsable no ha pedido todavía (Q1).

### Alternative B: Integrar la API de un solo proveedor

*   **Pros**: sencillo y controlado.
*   **Cons**: Brota enviaría datos a un servicio de IA, contra la regla de privacidad; ata a un proveedor.
*   **Reason for Rejection**: incumple el objetivo 3.

### Alternative C: No hacer nada y documentar en el README

*   **Pros**: cero código.
*   **Cons**: no cumple el encargo del responsable; el usuario debe encontrar la carpeta y los comandos.
*   **Reason for Rejection**: la fase 1 cuesta poco y se deshace borrando el subcomando.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Seguridad y privacidad:** Brota no lee claves, cuentas ni historiales de los agentes. La detección no ejecuta ningún programa (nada de `--version`). El aviso de privacidad es el del boceto. No hay telemetría.
*   **Rendimiento:** detectar cuatro nombres en `PATH` es instantáneo.
*   **Despliegue y deshacer:** viaja en la 1.1. Se deshace con `git revert` del commit de fusión y publicando la versión siguiente; quien ya tenga la 1.1 instalada sigue con la orden hasta actualizar. No escribe datos, ajustes ni claves, así que no hay migración. Lo que un agente haga dentro de la carpeta del código es cosa del agente y de la copia del usuario (el código descargado es desechable: `brota code` lo vuelve a bajar).
*   **Honestidad:** los nombres son de sus dueños; se muestra la nota de marcas del CPO.

## Apéndice: textos de pantalla (español de España; los otros 6 idiomas los traduce y revisa un nativo)

*   Lista: «Agentes que puedes conectar a Brota:» · «instalado» / «no instalado · enlace oficial» · «instalado» / «no instalado» (Ollama, solo informativo) · «Elige un número, o Enter para salir.»
*   Antes de lanzar: «Se abrirá [ruta completa] en la carpeta del código de Brota. Esa herramienta usa tu propia cuenta. Brota no envía tu código a ningún servicio; [Agente] sí puede enviar lo que lea a su proveedor. Pulsa Enter para continuar.» (Misma redacción aprobada en «Diseño v1 - referencia.md» más la aclaración sobre el agente, que añadió la revisión Goldfish.)
*   No encontrado: «No encuentro [agente] en este ordenador. Puedes instalarlo desde su página oficial: [enlace].»
*   Nota de marcas: «Los nombres son de sus dueños. Brota no tiene relación con ellos ni los respalda.»
