#!/usr/bin/env bash
# Offline 2.5D master. Pass a directory for both the score and the movie.
set -euo pipefail
out="${1:-dist/spring}"
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$(dirname "$0")/.."
command -v ffmpeg >/dev/null
cargo build --release --locked --bin element
bin="${CARGO_TARGET_DIR:-target}/release/element"
"$bin" --film --score > "$out/spring.s16le"
ELEMENT_WINDOW=2560x1088 "$bin" --film --frames 0 2400 --shutter |
  ffmpeg -hide_banner -loglevel error -stats -n \
    -f rawvideo -pix_fmt rgba -s 2560x1088 -framerate 24 -i - \
    -f s16le -ar 24000 -ac 2 -i "$out/spring.s16le" \
    -vf 'scale=1920:816:flags=lanczos:out_color_matrix=bt709,format=yuv420p' \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
    -c:v libx264 -threads 6 -crf 15 -preset fast \
    -force_key_frames '0,6,12,17,22,26,30,35,39,43,48,52,58,62,66,70,74,79,83,87,92,96' \
    -c:a aac -ar 48000 -b:a 192k -movflags +faststart "$out/Elements-Spring.mp4"
