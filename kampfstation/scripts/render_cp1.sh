#!/usr/bin/env bash
# Checkpoint 1 mit einem Befehl neu rendern:
#   Build -> Frames (iGPU, Fallback CPU) -> Temp-Ton -> Encode 540p + 1080p -> Stills
# Wiederaufnahme: fertige Frames werden übersprungen, einfach erneut starten.
# Umgebungsvariablen: BACKEND=gpu|cpu  W=1920 H=1080  SHOT=scene/shot.txt
#                     MBLUR=4 (max. Teilbilder Bewegungsunschärfe, 1 = aus)
#                     OUT=checkpoints/cp1  WORK=work/cp1
set -euo pipefail
cd "$(dirname "$0")/.."
BACKEND=${BACKEND:-gpu}
W=${W:-1920}; H=${H:-1080}
SHOT=${SHOT:-scene/shot.txt}
MBLUR=${MBLUR:-4}
OUT=${OUT:-checkpoints/cp1}
WORK=${WORK:-work/cp1}
FR=$WORK/frames_${W}x${H}_mb${MBLUR}
mkdir -p "$OUT" "$WORK" "$FR"

echo "== build $(date -u +%H:%M:%S)"
nice -n 10 uv run cmake -S engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release >/dev/null
nice -n 10 uv run cmake --build build -j 10

echo "== disk"
AVAIL=$(df --output=avail -BG . | tail -1 | tr -dc 0-9)
NEED=$(( W * H * 3 * 3960 / 1000000000 + 5 ))
echo "free ${AVAIL} GB, need ~${NEED} GB"
if [ "$AVAIL" -lt "$NEED" ]; then echo "not enough disk"; exit 1; fi

echo "== frames ($BACKEND ${W}x${H}) $(date -u +%H:%M:%S)"
if [ "$BACKEND" = gpu ]; then
  sg render -c "nice -n 10 ./build/ksr render --backend gpu --mblur $MBLUR --shot $SHOT --w $W --h $H --out $FR"
else
  nice -n 10 ./build/ksr render --backend cpu --threads 10 --mblur "$MBLUR" --shot "$SHOT" --w "$W" --h "$H" --out "$FR"
fi

echo "== audio $(date -u +%H:%M:%S)"
./build/ksr camdump --shot "$SHOT" --out "$WORK/cam.csv"
nice -n 10 uv run python scripts/audio.py "$WORK/cam.csv" "$SHOT" "$WORK/temp.wav"

echo "== encode $(date -u +%H:%M:%S)"
FF=$(uv run python -c "import imageio_ffmpeg;print(imageio_ffmpeg.get_ffmpeg_exe())")
nice -n 10 "$FF" -y -loglevel error -threads 10 -framerate 24 -i "$FR/f%05d.ppm" -i "$WORK/temp.wav" \
  -vf "scale=960:540:flags=lanczos" -c:v libx264 -preset slow -crf 18 -pix_fmt yuv420p \
  -c:a aac -b:a 192k -shortest -movflags +faststart "$OUT/cp1_previz.mp4"
nice -n 10 "$FF" -y -loglevel error -threads 10 -framerate 24 -i "$FR/f%05d.ppm" -i "$WORK/temp.wav" \
  -c:v libx264 -preset medium -crf 21 -pix_fmt yuv420p \
  -c:a aac -b:a 192k -shortest -movflags +faststart "$OUT/cp1_previz_1080p.mp4"

echo "== stills $(date -u +%H:%M:%S)"
# Zeitpunkte der Hero-Stills (Sekunden)
declare -A STILLS=([01_orbit]=8 [02_oberflaeche]=52 [03_graben]=74 [04_superlaser]=127.5 [05_zerstoerung]=140)
for name in "${!STILLS[@]}"; do
  t=${STILLS[$name]}
  if [ "$BACKEND" = gpu ]; then
    sg render -c "nice -n 10 ./build/ksr still --backend gpu --shot $SHOT --t $t --w 1920 --h 1080 --out $WORK/$name.ppm"
  else
    nice -n 10 ./build/ksr still --backend cpu --threads 10 --shot "$SHOT" --t "$t" --w 1920 --h 1080 --out "$WORK/$name.ppm"
  fi
  "$FF" -y -loglevel error -i "$WORK/$name.ppm" "$OUT/cp1_still_$name.png"
done
echo "== done $(date -u +%H:%M:%S)"
ls -la "$OUT"
