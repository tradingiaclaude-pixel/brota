#!/bin/sh
# Brota en macOS o Linux desde el código: abre su ventana (pywebview) o, si no está instalada, el navegador.
cd "$(dirname "$0")" || exit 1
exec python3 app.py
