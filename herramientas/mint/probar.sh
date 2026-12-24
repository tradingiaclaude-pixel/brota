#!/bin/bash
# Brota en un Linux Mint 27 limpio. Corre como root dentro del contenedor desechable del CI: no lo ejecutes fuera.
# Uso: probar.sh <repositorio> <carpeta con Brota-Linux.deb y .tar.gz> <datos de Windows> <carpeta de salida>
set -u
[ -f /.dockerenv ] || { echo "Solo en un contenedor"; exit 2; }
R="$1"; P="$2"; D="$3"; O="$4"; mkdir -p "$O"; chmod 777 "$O"
export DEBIAN_FRONTEND=noninteractive
FALLOS=0
paso(){ echo; echo "=== $*"; }
prueba(){ local que="$1"; shift; if "$@"; then echo "bien $que"; else echo "MAL  $que"; FALLOS=$((FALLOS+1)); fi; }

paso "base"; grep -E "^(PRETTY_NAME|UBUNTU_CODENAME)" /etc/os-release; ldd --version | head -n 1
apt-get update -qq >/dev/null
paso "instalar el .deb"
apt-get install -y -qq "$P/Brota-Linux.deb" >/dev/null; prueba "se instala" test -x /opt/brota/Brota
dpkg-deb -f "$P/Brota-Linux.deb"; dpkg -L brota
apt-get install -y -qq desktop-file-utils curl procps >/dev/null
prueba "entrada del menú válida" desktop-file-validate /usr/share/applications/brota.desktop
prueba "icono" test -s /usr/share/pixmaps/brota.png
paso "entorno de pruebas"
apt-get install -y -qq firefox xvfb openbox dbus-x11 imagemagick sway grim ffmpeg python3-venv >/dev/null; prueba "herramientas de prueba" command -v sway
useradd -m probar
T=/home/probar; mkdir -p $T/repo $T/tar $T/datos
cp -r "$R/herramientas" "$R/server.py" $T/repo/; cp "$P/Brota-Linux.tar.gz" $T/tar/; cp -r "$D/." $T/datos/
chown -R probar $T
su probar -c "cd $T/tar && tar xzf Brota-Linux.tar.gz"
su probar -c "python3 -m venv $T/venv && $T/venv/bin/pip install -q 'selenium>=4.30,<5'"; prueba "Selenium" test -d $T/venv/lib

for par in "deb /usr/bin/brota" "targz $T/tar/Brota"; do
  set -- $par
  paso "arranque, segunda apertura, cierre y reapertura ($1)"
  prueba "$1: sin pantalla" su probar -c "python3 $T/repo/herramientas/prueba_linux.py $2"
  paso "datos traídos de Windows ($1)"
  prueba "$1: traslado" su probar -c "python3 $T/repo/herramientas/prueba_traslado.py comprobar $T/datos/datos $2"
done

cat > $T/sesion.sh <<'S'
#!/bin/bash
# $1=x11|wayland  $2=Brota  $3=salida  $4=nombre
O="$3"; export XDG_RUNTIME_DIR=/tmp/run-$4; mkdir -p -m 700 $XDG_RUNTIME_DIR
export XDG_CURRENT_DESKTOP=KDE
if [ "$1" = x11 ]; then
  Xvfb :9 -screen 0 1440x900x24 >/dev/null 2>&1 & XP=$!; export DISPLAY=:9; sleep 2; openbox >/dev/null 2>&1 &
else
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c /dev/null >$O/$4-sway.log 2>&1 & XP=$!
  sleep 3; export WAYLAND_DISPLAY=$(cd $XDG_RUNTIME_DIR && ls wayland-? | head -n 1) MOZ_ENABLE_WAYLAND=1
fi
/home/probar/venv/bin/python /home/probar/repo/herramientas/mint/interfaz.py "$2" "$O" "$1"; R=$?
kill $XP 2>/dev/null
exit $R
S
chmod 755 $T/sesion.sh
for par in "x11 /usr/bin/brota" "wayland $T/tar/Brota"; do
  set -- $par
  paso "usar la aplicación en $1"
  prueba "interfaz en $1" su probar -c "timeout 400 dbus-run-session $T/sesion.sh $1 $2 $O $1"
done

paso "desinstalar"
apt-get remove -y -qq brota >/dev/null
for f in /opt/brota/Brota /usr/bin/brota /usr/share/applications/brota.desktop /usr/share/pixmaps/brota.png; do prueba "quitado $f" test ! -e $f; done
echo; echo "Fallos: $FALLOS"; [ $FALLOS -eq 0 ]
