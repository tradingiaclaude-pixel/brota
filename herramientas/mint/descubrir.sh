#!/bin/bash
# Exploración (temporal): qué pasa con los paquetes publicados en un Linux Mint 27 limpio. Corre como root en un contenedor.
# Uso: descubrir.sh <carpeta con Brota-Linux.deb y .tar.gz> <carpeta de salida>
set -u
P="$1"; O="$2"; mkdir -p "$O"; chmod 777 "$O"
export DEBIAN_FRONTEND=noninteractive
paso(){ echo; echo "=== $*"; }
paso "base"; cat /etc/os-release; [ -f /etc/upstream-release/lsb-release ] && cat /etc/upstream-release/lsb-release; ldd --version | head -1
apt-get update -qq >/dev/null
paso "qué trae la imagen"; dpkg -l firefox xdg-utils ffmpeg libfuse2t64 2>/dev/null | grep ^ii
paso "deb: dependencias y lo que arrastra"; dpkg-deb -f "$P/Brota-Linux.deb"; apt-get install -s "$P/Brota-Linux.deb" | grep -c ^Inst
apt-get install -y -qq "$P/Brota-Linux.deb" >/dev/null && echo instalado; dpkg -L brota
apt-get install -y -qq desktop-file-utils curl procps >/dev/null; desktop-file-validate /usr/share/applications/brota.desktop && echo "desktop válido"
file_(){ head -c4 "$1" | od -c | head -1; }; file_ /opt/brota/Brota
paso "entorno de pruebas"
apt-get install -y -qq firefox xvfb openbox dbus-x11 x11-utils imagemagick sway grim ffmpeg kde-cli-tools >/dev/null && echo ok
apt-cache policy firefox | head -3
id probar >/dev/null 2>&1 || useradd -m probar
mkdir -p /tmp/x && cp "$P/Brota-Linux.tar.gz" /tmp/x/ && chown -R probar /tmp/x
cat > /tmp/sesion.sh <<'S'
#!/bin/bash
# $1=x11|wayland  $2=programa  $3=salida  $4=nombre
O="$3"; N="$4"
export XDG_RUNTIME_DIR=/tmp/run-$N HOME=/home/probar; mkdir -p -m 700 $XDG_RUNTIME_DIR
export BROWSER_LOG=$O/$N-navegador.log
if [ "$1" = x11 ]; then
  Xvfb :9 -screen 0 1440x900x24 >/dev/null 2>&1 & XP=$!; export DISPLAY=:9; sleep 2; openbox >/dev/null 2>&1 & WM=$!
else
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c /dev/null >$O/$N-sway.log 2>&1 & XP=$!; WM=
  sleep 3; export WAYLAND_DISPLAY=$(cd $XDG_RUNTIME_DIR && ls wayland-? | head -1) MOZ_ENABLE_WAYLAND=1
fi
[ "$5" = kde ] && export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=$([ $1 = x11 ] && echo xcb || echo wayland)
T0=$(date +%s%N); "$2" >$O/$N-brota.log 2>&1 & BP=$!
for i in $(seq 1 60); do curl -fs http://127.0.0.1:8090/api/config >$O/$N-config.json && break; sleep 0.5; done
echo "servidor en $(( ($(date +%s%N)-T0)/1000000 )) ms"
sleep 25
echo "--- procesos"; ps -u probar -o pid,ppid,comm,args | cut -c1-200 | grep -iE "brota|firefox|xdg|kde|kioclient" | grep -v grep | head -20
FP=$(pgrep -u probar -f 'firefox' | head -1); echo "firefox pid: ${FP:-NINGUNO}"
[ -n "$FP" ] && { echo "--- entorno heredado por firefox"; tr '\0' '\n' </proc/$FP/environ | grep -E "^(LD_|_PYI|_MEI|SSL_|PYTHON|TCL|TK_)"; }
if [ "$1" = x11 ]; then import -window root $O/$N.png; xwininfo -root -tree | grep -iE "firefox|brota" | head -5; else grim $O/$N.png; fi
echo "--- segunda apertura con Brota abierto"
T0=$(date +%s); "$2" >$O/$N-brota2.log 2>&1 & B2=$!; sleep 20
echo "procesos Brota tras abrir 2 veces: $(pgrep -u probar -x Brota | wc -l)"
echo "--- logs"; tail -20 $O/$N-brota.log $O/$N-brota2.log; tail -15 /home/probar/.local/share/Brota/brota.log 2>/dev/null
for p in $B2 $BP; do kill $p 2>/dev/null; done; sleep 1
for p in $(pgrep -u probar); do [ $p != $$ ] && kill $p 2>/dev/null; done
S
chmod 755 /tmp/sesion.sh
su probar -c "cd /tmp/x && tar xzf Brota-Linux.tar.gz && ls -l"
for c in "x11 /usr/bin/brota deb-x11" "wayland /usr/bin/brota deb-wayland" "x11 /tmp/x/Brota targz-x11" "x11 /usr/bin/brota deb-kde-x11 kde" "wayland /usr/bin/brota deb-kde-wayland kde"; do
  set -- $c; paso "$3"
  rm -rf /home/probar/.mozilla /home/probar/.config/mozilla /home/probar/.local/share/Brota
  su probar -c "timeout 150 dbus-run-session /tmp/sesion.sh $1 $2 $O $3 ${4:-}" 2>&1
  pkill_(){ for p in $(pgrep -u probar); do kill -9 $p 2>/dev/null; done; }; pkill_; sleep 1
done
paso "desinstalar"; apt-get remove -y -qq brota >/dev/null; ls /opt/brota /usr/bin/brota /usr/share/applications/brota.desktop /usr/share/pixmaps/brota.png 2>&1
