# Brota desde la terminal y como servidor MCP (T95)

Objetivo: usar Brota desde la terminal y conectarla a Claude Code, Codex, OpenCode y Antigravity.

## Qué es
- `terminal.py`: la orden `brota` (texto o `--json`) y `brota mcp` (stdio). Las dos usan las mismas funciones.
- `agentes.py`: `brota agentes` enseña la configuración de cada agente; con `--escribir` la guarda, con copia previa.
- Solo biblioteca estándar.

## Cómo llega a los datos
Siempre por la API local en 127.0.0.1. Con Brota abierta, la suya; cerrada, un servidor propio en un puerto libre que se va
con la orden (sin mantenimiento, sin descargas y sin abrirse a la red).

## Seguridad
- Nunca manda cookie ni llama a `/api/perfil`: solo ve `datos.json`, nunca un perfil de nombre ni una cuenta de Google.
- En modo web (todos son invitados) no enseña ni cambia nada.
- Sale solo lo nombrado en cada ficha: ni PIN, ni sesiones, ni claves, ni mensajes, ni rutas de datos.
- Textos de terceros marcados como datos, sin caracteres de control.
- Por MCP no hay `quitar` ni `dejar`; en la terminal piden confirmación (`--si`). No se borran listas ni historial.
- Con PIN de bienestar puesto, esos ajustes no se cambian desde fuera.

## Varios programas a la vez
Con Brota cerrada, cada `brota mcp` y cada orden tienen su propio servidor sobre los mismos archivos. Todo guardado del servidor
pasa por un candado del sistema (`datos.lock`, con `msvcrt` o `fcntl`) que cubre leer, comparar `rev`, copiar y guardar; el archivo
temporal es propio de cada programa. Si en 20 s no se consigue, se contesta con un error, nunca con «Guardado».

## Dónde escribe `brota agentes --escribir` (documentación oficial, 25/12/2026)
| Agente | Archivo | Entrada | Fuente |
|---|---|---|---|
| Claude Code | `~/.claude.json` (o `$CLAUDE_CONFIG_DIR/.claude.json`) | `mcpServers.brota` | code.claude.com/docs/en/mcp |
| Codex | `$CODEX_HOME/config.toml` (`~/.codex`) | `[mcp_servers.brota]` | learn.chatgpt.com/docs/extend/mcp |
| OpenCode | `~/.config/opencode/opencode.json` | `mcp.brota` (`mcp.servers.brota` si ya se usa) | opencode.ai/docs/mcp-servers |
| Antigravity | `~/.gemini/config/mcp_config.json` | `mcpServers.brota` | antigravity.google/docs/mcp |

## En la terminal
- Windows: el instalador deja `%LOCALAPPDATA%\Programs\Brota\terminal\brota.exe`, el mismo programa marcado como de
  consola (un byte de la cabecera), y pone esa carpeta la primera en el PATH de la persona. Desinstalar lo quita.
- Linux: el `.deb` ya deja `/usr/bin/brota`; con el `.tar.gz`, al abrir Brota se enlaza `~/.local/bin/brota` si no existe.

## Límites conocidos
- Una ventana abierta no refresca sola lo que se cambia desde fuera: lo carga al recargar o al guardar.
- Los gustos de una cuenta de Google (no `datos.json`) no se ven desde la terminal.
- MCP: versiones del protocolo con `initialize` (hasta 2025-11-25).
