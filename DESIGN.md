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

> **Estado:** borrador para revisión del CPO y del CTO. No está aplicado al repositorio. Los valores marcados como «observado» salen del código; los marcados como «pendiente» no existen todavía.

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

**Pendiente:** color de error y de aviso. En el código solo aparece `#ff9f0a` dos veces, sin nombre de uso; no se puede afirmar que sea el color de error.

## Typography

Una sola familia: **Inter** (archivo `inter.woff2` en la app, `fonts/InterVariable.woff2` en la web, pesos 100 a 900).

La app declara primero `"SF Pro Text"` y `-apple-system`. En un Mac se verá San Francisco; en Windows y Linux, Inter. Es una elección intencionada, no un error.

- **Body (app):** 15px, interlineado 1.47, espaciado -0.011em. Es el texto por defecto de la app.
- **Body (web):** 17px, interlineado 1.55.
- **Label:** 14px, peso 500. Botones pequeños, chips, texto secundario.
- **Headline:** 34px, interlineado 1.1, espaciado -0.025em. **Regla observada:** el título grande de cada página de la app mide 34px (`main>h2:first-child`).
- **Pendiente:** escala completa. Los tamaños usados en la app son 11, 12, 13, 14, 15, 16, 17, 18, 22, 26, 30 y 32px, sin nombre. La web usa tamaños con `clamp()` (por ejemplo, el titular entre 30 y 50px), que el formato no admite todavía; hay que decidir cómo expresarlos.

## Layout

- **Ancho máximo del contenido:** 1100px (observado en tres reglas de la app), 820px para bloques de texto, 70ch para lectura. **Pendiente:** confirmar el ancho de cada pantalla de la web.
- **Columna lateral:** 240px en la app (`--side`).
- **Márgenes de la web:** `clamp(20px, 2.6vw, 36px)` (`--m`). No se puede escribir como token hasta resolver el `clamp()`.
- **Espacios entre elementos:** los valores que más aparecen son 6, 8, 10, 12, 14 y 16px. Los tokens `spacing` de arriba son una propuesta a partir de esos valores; **pendiente:** confirmar con el CTO antes de usarlos.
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
- **Miniaturas y paneles pequeños (`8px` a `12px`):** observado en la app.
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
2. Escala de espaciado confirmada (hoy es una propuesta).
3. Unificar el texto secundario: `#98989d` en la app, `#a1a1a6` en la web.
4. Color de error y de aviso.
5. Texto de los botones verdes en la app (`on-primary`).
6. Salida de movimiento (`surface-exit`) y nombres de las animaciones de la app.
7. Carpeta `components/` y fichas enlazadas.
8. Análisis de la web publicada con la herramienta de tokens (ver abajo).

## Herramienta de tokens sobre la web publicada

**No ejecutada.** `export_design_tokens` sobre `https://tradingiaclaude-pixel.github.io/brota/` falló: «Cannot find package 'playwright'». Instalar Playwright necesita el sí de Noé. Este borrador se hizo a partir del código local (`index.html` y `docs/index.html`), que es la fuente más fiable de los valores.
