#!/usr/bin/env bash
# Regenerate Gizlet Store captures (1920x1080 cover and 1024x768 4:3 screenshots)
# directly from the 3D Elements engine. store/icon.png is maintained separately as a
# dedicated 512x512 icon asset and is not overwritten by this script.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked --bin element
bin=./target/release/element
mkdir -p store

ELEMENT_WINDOW=1920x1080 HERO_SHOT=ring           HERO_FRAME=60 ELEMENT_CAPTURE=store/cover.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=lantern1       HERO_FRAME=60 ELEMENT_CAPTURE=store/stage1_water.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=root_forest    HERO_FRAME=60 ELEMENT_CAPTURE=store/stage2_wind.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=seesaw_dewling HERO_FRAME=60 ELEMENT_CAPTURE=store/stage3_fire.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=sw_cove        HERO_FRAME=60 ELEMENT_CAPTURE=store/stage4_clay.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=boss_gate      HERO_FRAME=60 ELEMENT_CAPTURE=store/stage5_workshop.png "$bin"
ELEMENT_WINDOW=1024x768  HERO_SHOT=cliff_finale   HERO_FRAME=60 ELEMENT_CAPTURE=store/stage6_rainbow.png "$bin"

# Normalize Retina 2x captures to crisp target Store dimensions on macOS
if command -v sips >/dev/null 2>&1; then
  sips -z 1080 1920 store/cover.png >/dev/null
  for f in store/stage1_water.png store/stage2_wind.png store/stage3_fire.png \
           store/stage4_clay.png store/stage5_workshop.png store/stage6_rainbow.png; do
    sips -z 768 1024 "$f" >/dev/null
  done
fi
echo "Generated Store art in store/"
