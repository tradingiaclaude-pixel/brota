#!/usr/bin/env bash
# F0 Android: instala el APK en el emulador, mete datos SINTETICOS en la carpeta privada de la app y mide arranque y lectura.
# Uso: probar-android.sh <apk> <carpeta-con-datos.json>
set -u
APK="$1"; DATOS="$2"; PK=com.brota.brota; ACT=$PK/android.app.NativeActivity
adb install -r "$APK" >/dev/null || { echo "no se pudo instalar el APK"; exit 1; }
adb push "$DATOS/datos.json" /data/local/tmp/datos.json >/dev/null
adb shell "run-as $PK sh -c 'mkdir -p files/Brota && cat /data/local/tmp/datos.json > files/Brota/datos.json && touch files/Brota/prueba-arranque'" || { echo "run-as falla"; exit 1; }
adb logcat -c
tiempos=()
for i in 1 2 3 4 5; do
  adb shell am force-stop $PK; sleep 1
  adb shell "run-as $PK rm -f files/Brota/prueba-resultado.txt"
  t=$(adb shell am start -W -n $ACT | tr -d '\r' | sed -n 's/^TotalTime: *//p')
  echo "arranque $i: ${t:-?} ms"; tiempos+=("${t:-0}")
  sleep 3
done
echo "resultado de la app: $(adb shell "run-as $PK cat files/Brota/prueba-resultado.txt" | tr -d '\r')"
adb shell pidof $PK >/dev/null && echo "la app sigue viva" || { echo "la app NO esta viva"; adb logcat -d | tail -60; exit 1; }
adb shell dumpsys meminfo $PK | grep -E 'TOTAL PSS|TOTAL:' | head -2
echo "tiempos: ${tiempos[*]}"
sorted=($(printf '%s\n' "${tiempos[@]}" | sort -n)); echo "mediana: ${sorted[2]} ms"
if adb logcat -d | grep -E 'FATAL EXCEPTION|AndroidRuntime|panicked' | head -5 | grep .; then echo "hay fallos en el registro"; exit 1; fi
ESPERADO=$(python3 -c "import json,sys;d=json.load(open(sys.argv[1]+'/datos.json'));print('historial=%d liked=%d' % (len(d['history']), len(d['liked'])))" "$DATOS")
LEIDO=$(adb shell "run-as $PK cat files/Brota/prueba-resultado.txt" | tr -d '\r')
echo "esperado: $ESPERADO  leido: $LEIDO"
case "$LEIDO" in "ok $ESPERADO "*) ;; *) echo "la app no ha leido los datos como son"; exit 1;; esac
echo "OK"
