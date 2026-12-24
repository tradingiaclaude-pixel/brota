#!/bin/bash
# Hace Brota-Linux.deb (Ubuntu, Linux Mint y Debian) con el programa que ya compiló PyInstaller.
# Uso: herramientas/hacer-deb.sh <versión> <programa Brota> <carpeta de salida>
# Instala en /opt/brota, deja el comando «brota», el icono y la entrada del menú. Los datos de cada
# persona se quedan en su carpeta personal, así que quitar el paquete no borra nada suyo.
set -euo pipefail
VERSION="$1"; PROGRAMA="$2"; SALIDA="$3"
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
T="$(mktemp -d)"; chmod 755 "$T"; trap 'rm -rf "$T"' EXIT
install -D -m 0755 "$PROGRAMA" "$T/opt/brota/Brota"
mkdir -p "$T/usr/bin" && ln -s /opt/brota/Brota "$T/usr/bin/brota"
install -D -m 0644 "$RAIZ/hoja.png" "$T/usr/share/pixmaps/brota.png"
install -D -m 0644 "$RAIZ/LICENSE" "$T/usr/share/doc/brota/copyright"
install -D -m 0644 /dev/stdin "$T/usr/share/applications/brota.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Brota
Comment=Vídeos con un algoritmo que ves y cambias tú
Comment[en]=Videos with an algorithm you can see and change
Exec=/opt/brota/Brota
Icon=brota
Terminal=false
Categories=AudioVideo;Video;Network;
Actions=cerrar;

[Desktop Action cerrar]
Name=Cerrar Brota
Name[en]=Quit Brota
Exec=/opt/brota/Brota --cerrar
DESK
TAM=$(du -sk "$T" | cut -f1)
install -d "$T/DEBIAN"
cat > "$T/DEBIAN/control" <<CTL
Package: brota
Version: $VERSION
Architecture: amd64
Maintainer: Brota <noreply@github.com>
Installed-Size: $TAM
Depends: libc6 (>= 2.35), xdg-utils
Recommends: ffmpeg
Section: video
Priority: optional
Homepage: https://github.com/tradingiaclaude-pixel/brota
Description: Vídeos con un algoritmo que ves y cambias tú
 Brota es una app gratuita, sin anuncios y sin cuenta. Se abre en tu navegador.
CTL
mkdir -p "$SALIDA"
dpkg-deb --root-owner-group --build "$T" "$SALIDA/Brota-Linux.deb" >/dev/null
dpkg-deb --info "$SALIDA/Brota-Linux.deb" | sed -n '1,/Description/p'
ls -l "$SALIDA/Brota-Linux.deb"
