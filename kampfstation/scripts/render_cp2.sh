#!/usr/bin/env bash
# Checkpoint 2 mit einem Befehl rendern (Qualitätsstufe aus CP2 Punkt 5):
#   Build -> Frames (iGPU, Fallback CPU) -> Ton (sound.py: Musik, Foley, Raum) -> Encode 540p + 1080p -> Stills
#   Frames: SPP Samples pro Pixel (eigene Verschlusszeit + R2-Subpixelversatz),
#   bei schneller Bildbewegung bis MBLUR (Schiffe 2*MBLUR), temporales Filtern.
#   Schätzung 1080p, SPP=4: ~3–3,5 h auf nexus (iGPU).
# Wiederaufnahme: fertige Frames werden übersprungen, einfach erneut starten
# (das temporale Filter baut seine Historie aus 4 Vorlauf-Frames neu auf).
# Umgebungsvariablen: BACKEND=gpu|cpu  W=1920 H=1080  SHOT=scene/shot.txt
#                     SPP=4  MBLUR=4  TAA=1 (0 = aus)
#                     OUT=checkpoints/cp2  WORK=work/cp2/final
set -euo pipefail
cd "$(dirname "$0")/.."
BACKEND=${BACKEND:-gpu}
W=${W:-1920}; H=${H:-1080}
SHOT=${SHOT:-scene/shot.txt}
MBLUR=${MBLUR:-4}
SPP=${SPP:-4}
TAA=${TAA:-1}
OUT=${OUT:-checkpoints/cp2}
WORK=${WORK:-work/cp2/final}
FR=$WORK/frames_${W}x${H}_s${SPP}_mb${MBLUR}_taa${TAA}
Q="--spp $SPP --mblur $MBLUR"
if [ "$TAA" = 1 ]; then Q="$Q --taa"; fi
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
  sg render -c "nice -n 10 ./build/ksr render --backend gpu $Q --shot $SHOT --w $W --h $H --out $FR"
else
  nice -n 10 ./build/ksr render --backend cpu --threads 10 $Q --shot "$SHOT" --w "$W" --h "$H" --out "$FR"
fi

echo "== ton $(date -u +%H:%M:%S)"
./build/ksr camdump --shot "$SHOT" --out "$WORK/cam.csv"
./build/ksr shipdump --shot "$SHOT" --out "$WORK/ships.csv"
nice -n 10 uv run python scripts/sound.py "$WORK/cam.csv" "$WORK/ships.csv" "$SHOT" "$WORK/temp.wav" "$WORK"

echo "== encode $(date -u +%H:%M:%S)"
FF=$(uv run python -c "import imageio_ffmpeg;print(imageio_ffmpeg.get_ffmpeg_exe())")
nice -n 10 "$FF" -y -loglevel error -threads 10 -framerate 24 -i "$FR/f%05d.ppm" -i "$WORK/temp.wav" \
  -vf "scale=960:540:flags=lanczos" -c:v libx264 -preset slow -crf 18 -pix_fmt yuv420p \
  -c:a aac -b:a 192k -shortest -movflags +faststart "$OUT/cp2.mp4"
nice -n 10 "$FF" -y -loglevel error -threads 10 -framerate 24 -i "$FR/f%05d.ppm" -i "$WORK/temp.wav" \
  -c:v libx264 -preset medium -crf 21 -pix_fmt yuv420p \
  -c:a aac -b:a 192k -shortest -movflags +faststart "$OUT/cp2_1080p.mp4"

echo "== stills $(date -u +%H:%M:%S)"
# Zeitpunkte der Hero-Stills (Sekunden)
declare -A STILLS=([01_orbit]=8 [02_oberflaeche]=52 [03_graben]=74 [04_vorbeiflug]=82.45 [05_superlaser]=127.5 [06_zerstoerung]=140)
for name in "${!STILLS[@]}"; do
  t=${STILLS[$name]}
  if [ "$BACKEND" = gpu ]; then
    sg render -c "nice -n 10 ./build/ksr still --backend gpu --spp 16 --mblur 4 --shot $SHOT --t $t --w 1920 --h 1080 --out $WORK/$name.ppm"
  else
    nice -n 10 ./build/ksr still --backend cpu --threads 10 --spp 16 --mblur 4 --shot "$SHOT" --t "$t" --w 1920 --h 1080 --out "$WORK/$name.ppm"
  fi
  "$FF" -y -loglevel error -i "$WORK/$name.ppm" "$OUT/cp2_still_$name.png"
done
echo "== done $(date -u +%H:%M:%S)"
ls -la "$OUT"
