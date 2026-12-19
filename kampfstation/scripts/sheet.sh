#!/usr/bin/env bash
# Kontaktabzug: rendert Zeitpunkte klein auf der iGPU und kachelt sie.
# Nutzung: scripts/sheet.sh OUT.png "t1,t2,..." [cols] [w] [h]
set -euo pipefail
cd "$(dirname "$0")/.."
KSR=${KSR:-./build/ksr}
OUT=$1; TIMES=$2; COLS=${3:-6}; W=${4:-320}; H=${5:-180}
TMP=$(mktemp -d)
sg render -c "nice -n 10 $KSR bench --backend gpu --times $TIMES --w $W --h $H --out $TMP/s" >/dev/null
FF=$(uv run python -c "import imageio_ffmpeg;print(imageio_ffmpeg.get_ffmpeg_exe())")
N=$(ls $TMP/*.ppm | wc -l); ROWS=$(( (N + COLS - 1) / COLS ))
i=0; for f in $(ls $TMP/*.ppm | sort); do cp "$f" "$TMP/in_$(printf %03d $i).ppm"; i=$((i+1)); done
$FF -y -loglevel error -framerate 1 -i "$TMP/in_%03d.ppm" -vf "drawtext=text='%{frame_num}':x=4:y=4:fontcolor=white:fontsize=12,tile=${COLS}x${ROWS}" -frames:v 1 "$OUT" 2>/dev/null \
 || $FF -y -loglevel error -framerate 1 -i "$TMP/in_%03d.ppm" -vf "tile=${COLS}x${ROWS}" -frames:v 1 "$OUT"
rm -rf "$TMP"
