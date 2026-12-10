---
version: alpha
name: Brota
description: Sistema visual de Brota, la app de vídeo de algoritmo visible. Estilo Apple en modo oscuro, Inter, verde de sistema como único color de acción. Valores sacados del index.html de la app y de docs/index.html de la web (3.7.0). Lo que el código no define está marcado como pendiente.
colors:
  background: "#000000"
  surface: "#1c1c1e"
  surface-raised: "#2c2c2e"
  surface-high: "#3a3a3c"
  surface-highest: "#48484a"
  text: "#f5f5f7"
  text-muted: "#98989d"
  primary: "#30d158"
  primary-hover: "#4ade73"
  primary-deep: "#1f7a35"
  primary-light: "#63e68a"
  on-primary: "#00230b"
  error: "#fca5a5"
typography:
  body-md:
    fontFamily: Inter
    fontSize: 15px
    fontWeight: 400
    lineHeight: 1.47
    letterSpacing: -0.011em
  body-lg:
    fontFamily: Inter
    fontSize: 17px
    fontWeight: 400
    lineHeight: 1.55
  label-sm:
    fontFamily: Inter
    fontSize: 14px
    fontWeight: 500
    lineHeight: 1.47
  headline-lg:
    fontFamily: Inter
    fontSize: 34px
    lineHeight: 1.1
    letterSpacing: -0.025em
rounded:
  sm: 8px
  md: 12px
  lg: 14px
  full: 9999px
spacing:
  xs: 6px
  sm: 8px
  md: 12px
  lg: 16px
motion:
  state-change:
    duration: 150ms
    delay: 0ms
    timingFunction: ease
  surface-enter:
    duration: 400ms
    delay: 0ms
    timingFunction: cubic-bezier(0.32, 0.72, 0, 1)
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.full}"
    height: 48px
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
  chip:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.full}"
  card:
    rounded: "{rounded.lg}"
---

# Brota: sistema de diseño (borrador)

> **Estado:** borrador para revisión del CPO y del CTO. Está en el repositorio como DESIGN.md; el código todavía no aplica todo lo que describe. Los valores marcados como «observado» salen del código; los marcados como «pendiente» no existen todavía.

## Overview

Brota es una app para ver vídeos con un algoritmo que ves y cambias tú. El diseño debe sentirse **tranquilo, claro y sin prisa**: el contenido va delante, nada compite con la miniatura, y el detalle está cuidado.

- **Personalidad:** estilo Apple y filosofía de Steve Jobs: foco, decir que no a lo que sobra, el contenido delante. Sin adornos que no aporten.
- **Público:** gente cansada de algoritmos invisibles, familias (perfil infantil) y desarrolladores curiosos.
- **Emoción:** control y calma. La interfaz nunca presiona: no hay rachas, ni contadores, ni colores de alarma.
- **Origen:** PRODUCT.md y CLAUDE.md del proyecto (sección de estilo, pedida por Noé el 19/11/2026).

Solo hay modo oscuro (`color-scheme: dark`). **Pendiente:** decidir si habrá modo claro.

## Colors

La paleta es casi toda neutra negra y gris, con un único verde de sistema para la acción principal.

- **Primary (`#30d158`):** el verde de sistema de Apple. Solo para la acción principal de cada pantalla y para el estado activo. Observado en la app (`--g`) y en la web (`--accent`).
- **Background (`#000000`):** fondo de app y web.
- **Surface (`#1c1c1e`, `#2c2c2e`, `#3a3a3c`, `#48484a`):** capas de superficie, de la más baja a la más alta. Observado en `--s1` a `--s4` de la app.
- **Text (`#f5f5f7`) y text-muted (`#98989d`):** texto principal y secundario de la app. **Pendiente:** la web usa `#a1a1a6` como texto secundario; hay que unificar.
- **Primary-hover (`#4ade73`), primary-deep (`#1f7a35`), primary-light (`#63e68a`):** variantes del verde. Hover observado en la web (`.btn:hover`); las otras dos en la app.
- **On-primary (`#00230b`):** texto sobre el verde en la web. **Pendiente:** confirmar el texto de los botones verdes de la app.

**Contraste (calculado con la fórmula WCAG):**

| Pareja | Ratio | Uso |
|---|---|---|
| `#f5f5f7` sobre `#000000` | 19.29:1 | texto principal |
| `#98989d` sobre `#000000` | 7.31:1 | texto secundario (cumple AA) |
| `#a1a1a6` sobre `#000000` | 8.16:1 | texto secundario de la web |
| `#30d158` sobre `#000000` | 10.39:1 | acción principal |
| `#00230b` sobre `#30d158` | 8.34:1 | texto de botón verde |
| `#98989d` sobre `#1c1c1e` | 5.93:1 | texto secundario sobre superficie (cumple AA) |

**Error (`#fca5a5`):** decisión de Noé (10/12/2026): los valores negativos de la web usan el mismo rojo de error que la app. Es el único rojo de error que declara la app (`.pcomp .count.low`, el contador al límite). El `#cc0000` de la etiqueta «en directo» no es de error. La app lo usa también en sus valores negativos (`.xrow .n.neg` y el gráfico de la red neuronal; ya en la app desde la PR #28, antes `#ff9f0a` y `#d97a06`), así web y app se ven igual. **Pendiente:** el color de aviso (`.aviso` sigue en `#ff9f0a`).

## Typography

Una sola familia: **Inter** (archivo `inter.woff2` en la app, `fonts/InterVariable.woff2` en la web, pesos 100 a 900).

La app declara primero `"SF Pro Text"` y `-apple-system`. En un Mac se verá San Francisco; en Windows y Linux, Inter. Es una elección intencionada, no un error.

- **Body (app):** 15px, interlineado 1.47, espaciado -0.011em. Es el texto por defecto de la app.
- **Body (web):** 17px, interlineado 1.55.
- **Label:** 14px, peso 500. Botones pequeños, chips, texto secundario.
- **Headline:** 34px, interlineado 1.1, espaciado -0.025em. **Regla observada:** el título grande de cada página de la app mide 34px (`main>h2:first-child`).
- **Pendiente:** escala completa. Los tamaños usados en la app son 11, 12, 13, 14, 15, 16, 17, 18, 22, 26, 30 y 32px, sin nombre. La web usa tamaños con `clamp()` (por ejemplo, el titular entre 30 y 50px), que el formato no admite todavía; hay que decidir cómo expresarlos. En la web publicada, a 1440px de ancho, los tamaños calculados son 47.52px y 158.4px, que coinciden con esos `clamp()`.

## Layout

- **Ancho máximo del contenido:** 1100px (observado en tres reglas de la app), 820px para bloques de texto, 70ch para lectura. **Pendiente:** confirmar el ancho de cada pantalla de la web.
- **Columna lateral:** 240px en la app (`--side`).
- **Márgenes de la web:** `clamp(20px, 2.6vw, 36px)` (`--m`). No se puede escribir como token hasta resolver el `clamp()`.
- **Espacios entre elementos:** los valores que más aparecen son 6, 8, 10, 12, 14 y 16px. Los tokens `spacing` de arriba son una propuesta a partir de esos valores.
- **Escala base 4px: 4, 8, 12, 16, 24, 32, 48 (aprobada por Noé el 10/12/2026).** Regla: el código nuevo usa solo esa escala. Los 6, 10 y 14 de la app se consideran heredados y se tocan al editar cada pantalla, sin migración masiva. En la web, 36 y 22 pasarían a 32 y 24 en el próximo retoque; los `clamp()` se quedan. **Cerrado:** decidido por Noé. Alternativa descartada: la escala de la app (6, 8, 10, 12, 14, 16), con más valores sueltos.
- **Puntos de corte de la app:** 600, 700, 900, 1000, 1100 y 1200px. **Pendiente:** documentar qué cambia en cada uno.
- **Puntos de corte de la web:** 860px.

## Elevation & Depth

La jerarquía se consigue sobre todo con **capas de color** (negro, gris 1, 2, 3, 4), no con sombras.

- La app usa sombras en 11 sitios: `0 8px 24px #000c`, `0 18px 44px #000c`, `0 30px 80px rgb(0 0 0 / .6)`, `24px 0 48px #000c`. Son para menús y paneles flotantes.
- La web no usa sombras (0 apariciones).
- **Pendiente:** nombrar estas sombras como niveles de elevación y decidir si la web las necesita.

## Shapes

Las formas son **redondeadas y suaves**, sin esquinas duras.

- **Pill (`999px`):** chips, botones principales e interruptores de fondo.
- **Tarjeta (`14px`):** `.card` en la app y `--r` en la web.
- **Miniaturas y paneles pequeños (`8px` a `12px`):** observado en la app. En la web publicada, tras la píldora, el radio más usado es 9px (10 veces) y después 10px (3 veces); no aparece 12px. **Origen del 9px (comprobado en `docs/index.html`, líneas 84-85 y en la web publicada):** las 5 barras de progreso de la sección «por qué» (`.why .bar`, 6px de alto) y sus 5 rellenos (`.why .bar i`), que son los 10 usos. Ese radio no es un token del sistema, y en una barra de 6px equivale a una píldora. **Propuesta:** tratarlo como píldora (`999px`) y no como `md`. **Pendiente:** decidir si `md` existe y cuánto vale.
- **Círculos (`50%`):** avatares e iconos.

**Regla:** no mezclar esquinas redondas y rectas dentro de la misma vista.

## Motion & Micro-interaction

El movimiento es **rápido y discreto**, sin adornos de decoración. **Pendiente:** comprobar si `pulse` y `listen` se repiten en bucle.

- **Estado (`state-change`):** 150ms, para cambios de color de fondo en botones y chips.
- **Entrada de superficies (`surface-enter`):** 400ms con `cubic-bezier(0.32, 0.72, 0, 1)` (`--ease` de la app). Las tarjetas entran con 550ms y un retraso de 45ms por elemento.
- **Salida (`surface-exit`):** **pendiente.** El código no define una salida propia.
- **Accesibilidad:** las dos hojas de estilo tienen `prefers-reduced-motion: reduce`, que desactiva animaciones y transiciones. La web lo hace en la línea 164 de `docs/index.html`; la app, en la línea 313 de `index.html`.
- **Animaciones con nombre en la app:** `up`, `in`, `bar`, `pulse`, `pvin`, `listen`. **Pendiente:** documentar cuáles son permanentes y cuáles puntuales.

## Voice & Content Strategy

- **Tono:** claro, directo y honesto, en tú. Sin exclamaciones (la app no tiene ningún signo «¡» en su código), sin palabras de marketing y sin prometer lo que no se cumple.
- **Mayúsculas:** frase en mayúscula inicial en botones, etiquetas y títulos («Guardar una copia», «Crear grupo», «Cerrar sesión»).
- **Verbos en botones:** frase de acción que dice el resultado («Guardar», «Crear grupo», «Borrar historial»). Evitar «OK» o «Enviar» sin más.
- **Estados vacíos:** explican qué iría ahí y dan la acción siguiente. Ejemplo observado: «Aún no tienes suscripciones. Entra en un canal y pulsa…».
- **Nombres propios de la app:** Inicio, Canal, Ajustes, Tus datos, Chat, Comunidades, Escuchar, Historias, Tu semana. Usar siempre estos nombres.
- **Honestidad:** nada de testimonios, cifras de usuarios ni prensa inventados (PRODUCT.md).
- **Idiomas:** la web está en español e inglés (`lang="es"` y `lang="en"`). La app, en el idioma que tenga el diccionario de cada pantalla. **Pendiente:** revisar que los textos nuevos estén en todos los idiomas.
- **Descargas en la web:** «Descargar para Windows», «Descargar para Linux», «Descargar para Android».

## Components

Los componentes se describen en el bloque YAML de arriba. **Pendiente:** no hay carpeta `components/` en el repositorio, así que no se pueden enlazar fichas de componentes con `@components/…`.

- **Botón principal (web):** pill, 48px de alto mínimo, texto en `on-primary`, fondo `primary`. Al pasar el ratón, `primary-hover`.
- **Chip:** pill, fondo `surface`, texto `text`, 14px (16px en la versión grande de la app).
- **Tarjeta:** esquinas de 14px. La miniatura va sin nada pegado encima.
- **Interruptor:** texto a la izquierda y el interruptor a la derecha, como en el iPhone (`.sw` en la app).
- **Enfoque de teclado:** en la web, contorno verde de 3px con 3px de separación. En la app, contorno de 2px en `--g`, o de 3px con 55% de opacidad en `:focus`. **Pendiente:** unificar.
- **Barra superior y barra de Escuchar:** las únicas superficies con cristal (desenfoque). Excepción marcada en el código con `taste-skill-ignore`.
- **Pendiente:** definir tokens de botón secundario, campo de texto, lista y casilla. El código no tiene una clase única para cada uno.

## Do's and Don'ts

- **Do** usar el verde solo para la acción principal de cada pantalla.
- **Do** dejar el contenido delante: la miniatura y el texto del vídeo mandan.
- **Do** mantener el contraste AA (4.5:1 para texto normal). Todas las parejas de la tabla de color lo cumplen; el texto principal sobre negro llega a 19.29:1.
- **Do** respetar `prefers-reduced-motion`.
- **Do** mostrar los mandos del algoritmo a la vista y todo apagable.
- **Don't** usar sombras nuevas en la web: hoy no tiene ninguna y su estilo es plano.
- **Don't** poner nada encima de las miniaturas.
- **Don't** usar cristal (desenfoque) fuera de la barra superior y de la de Escuchar.
- **Don't** mezclar esquinas redondas y rectas en la misma vista.
- **Don't** usar exclamaciones, cifras de usuarios ni testimonios.
- **Don't** poner interruptores a la izquierda del texto.

## Pendientes (resumen)

1. Escala tipográfica completa y cómo expresar los `clamp()` de la web.
2. Cerrado: escala de espaciado de base 4px (4, 8, 12, 16, 24, 32, 48); aprobada por Noé el 10/12/2026.
3. Unificar el texto secundario: `#98989d` en la app, `#a1a1a6` en la web.
4. Color de aviso (el de error ya es `#fca5a5`, en web y app).
5. Texto de los botones verdes en la app (`on-primary`).
6. Salida de movimiento (`surface-exit`) y nombres de las animaciones de la app.
7. Carpeta `components/` y fichas enlazadas.
8. Cerrado: origen de los azules y el amarillo (miniatura y pie decorativos), del radio de 9px (barras de progreso) y del Arial (los `input` sin regla de fuente, con `font: inherit` ya aplicado en la PR #18), y del `#101010` (valor por defecto de los deslizadores). La escala de espaciado (pendiente 2) ya tiene propuesta del CTO; aprobada por Noé el 10/12/2026.

## Comprobación sobre la web publicada

**Ejecutada** con `export_design_tokens` en `https://tradingiaclaude-pixel.github.io/brota/` (escritorio, 1440×900). Los valores calculados confirman el código:

- **Colores:** `#f5f5f7`, `#a1a1a6`, `#00230b`, `#30d158`, `#1c1c1e`, `#3a3a3c` y `#2c2c2e` aparecen tal cual. Aparecen también `#76767c` (6 veces), `#101010`, `#ffffff` y, con 1 uso cada uno, `#ffcc00` y tres azules (`#0768a9`, `#0b3d5c`, `#1d6f9a`).

**Origen (comprobado en `docs/index.html`):**
- **Actualizado (decisión de Noé, 10/12/2026):** ya no hay azules ni amarillo en la web. La miniatura de «por qué» usa `surface-raised` (fondo) y `primary-deep` (colina); la franja del pie usa blanco, `surface-high` y `primary`. Lo que sigue describe el estado anterior.
- `#0b3d5c` y `#1d6f9a`: la miniatura ilustrada de la sección «por qué» (`.why .th`, líneas 76-77). Eran colores de la ilustración, no tokens del sistema.
- `#0768a9`, `#ffcc00` y `#ffffff`: la franja de tres bandas del pie (`footer .flag .st`, línea 149). Es un elemento decorativo sin uso documentado en el código; no lo convierto en token.
- `#76767c`: el color de los títulos de pantalla inactivos (`.screens li button`, línea 62).
- `#ff9f0a` (no aparece en la lista de la herramienta): era el color de los valores negativos en la web (líneas 83 y 86); ahora es `error` (`#fca5a5`).
- `#101010` y `#ffffff` de los deslizadores: **son valores por defecto del navegador, no de la marca.** Comprobado en la web publicada: `input#explore` e `input#fresh` (los dos deslizadores) tienen color de texto `rgb(16,16,16)` y fondo `rgb(255,255,255)`, que son los que pone el navegador a un `input` sin estilo. No los incluyo en la paleta.
- **Tipografía:** Inter con pesos 400, 600, 650 y 700. Tamaños: 13, 14, 17, 24, 47.52 y 158.4px. Los dos últimos coinciden con los `clamp()` del código a 1440px.
- **Arial a 13.33px (comprobado en la web publicada):** son los tres `input` de la página (`input#explore`, `input#fresh` e `input#red`, el interruptor). Ninguno tiene regla de fuente, así que el navegador les pone su fuente y tamaño por defecto. **Corrección:** antes sospechaba del botón de idioma (`#lang`); la comprobación lo descarta, porque no usa Arial. **Aplicado en la PR #18:** `font: inherit` en los `input` de `docs/index.html`. No es un cambio de diseño.
- **Espaciados (comprobado en la web publicada, 1440px):** 38 valores distintos en márgenes, rellenos y separaciones. Los más repetidos son 4px (44 veces), 36px (28), 16px (24), 10px (20), 22px (18), 48px (18) y 12px (9). Varios valores son fracciones calculadas por `clamp()` (por ejemplo 60.84px o 87.744px), así que no son una escala. La lista coincide en gran parte con la de la app (6, 8, 10, 12, 14, 16px), pero no es igual.
- **Radios:** 999px (12 veces), 9px (10 veces), 14px (7 veces), 10px (3 veces), 99px, 8px, 5px, 22px y 26px.
- **Sombras y bordes:** ninguno en la web publicada.

El análisis no sustituye a `index.html`: la app no se publica en esa URL.
