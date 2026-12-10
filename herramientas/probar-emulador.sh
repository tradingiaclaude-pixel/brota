#!/usr/bin/env bash
# Prueba en el emulador: instala el APK, lo abre y espera a que el servidor responda.
apk="$1"
adb install -r "$apk" || exit 1
PKG=$(adb shell pm list packages | tr -d '\r' | sed -n 's/^package:\(com\.brota.*\)/\1/p' | head -1)
echo "paquete: $PKG"; test -n "$PKG" || exit 1
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1
adb forward tcp:8090 tcp:8090
ok=0
for i in $(seq 1 60); do curl -fs http://127.0.0.1:8090/api/config >/dev/null && ok=1 && break; sleep 2; done
adb logcat -d | grep -i -E "brota|python|AndroidRuntime" | tail -30
if [ "$ok" = 1 ]; then echo "Brota arrancó en el emulador x86_64"; curl -s http://127.0.0.1:8090/api/config | head -c 300; exit 0; fi
exit 1
