#!/usr/bin/env bash
# Regenerate Gizlet Store captures (1920x1080 cover and 1024x768 4:3 screenshots)
# directly from the 3D Elements engine. store/icon.png is maintained separately as a
# dedicated 512x512 icon asset and is not overwritten by this script.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked --bin element
bin=./target/release/element
mkdir -p store

# 1920x1080 clean key-art cover composited from the painted 4-element welcome backdrop & pure-white ELEMENTS title
if command -v ffmpeg >/dev/null 2>&1; then
  ffmpeg -y -v error -i assets/ui/welcome_bg.png -i assets/ui/welcome_logo.png \
    -filter_complex "[0:v]scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080[bg];[1:v]scale=1060:-1[lg];[bg][lg]overlay=(W-w)/2:(H-h)/2-20" \
    store/cover.png
else
  ELEMENT_WINDOW=1920x1080 HERO_SHOT=mother_teaches_morph HERO_FRAME=2 ELEMENT_CAPTURE=store/cover.png "$bin"
fi
ELEMENT_WINDOW=1024x768  HERO_SHOT=mother_teaches_morph HERO_FRAME=2  ELEMENT_CAPTURE=store/stage1_water.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=north_gate           HERO_FRAME=60 ELEMENT_CAPTURE=store/stage2_wind.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=east_foot            HERO_FRAME=60 ELEMENT_CAPTURE=store/stage3_fire.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=nw_chime             HERO_FRAME=20 ELEMENT_CAPTURE=store/stage4_clay.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=fast_travel          HERO_FRAME=60 ELEMENT_CAPTURE=store/stage5_workshop.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=east_snow            HERO_FRAME=60 ELEMENT_CAPTURE=store/stage6_rainbow.png "$bin"

# Normalize Retina 2x captures to crisp target Store dimensions on macOS
if command -v sips >/dev/null 2>&1; then
  sips -z 1080 1920 store/cover.png >/dev/null
  for f in store/stage1_water.png store/stage2_wind.png store/stage3_fire.png \
           store/stage4_clay.png store/stage5_workshop.png store/stage6_rainbow.png; do
    sips -z 768 1024 "$f" >/dev/null
  done
fi
echo "Generated Store art in store/"
