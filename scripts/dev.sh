#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command=${1:-run}
if (($#)); then shift; fi
case "$command" in
  run) exec cargo run --locked --release -- "$@" ;;
  hero) exec cargo run --locked --release --bin element -- "$@" ;;
  hero3d) exec cargo run --locked --release --bin hero3d -- "$@" ;;
  prototype) exec cargo run --locked --release --bin prototype -- "$@" ;;
  fire) exec cargo run --locked --release --bin fire_lab -- "$@" ;;
  water) exec cargo run --locked --release --bin water_lab -- "$@" ;;
  test) exec cargo test --locked "$@" ;;
  build) exec cargo build --locked --release "$@" ;;
  package)
    if (($# == 0)); then set -- aarch64-unknown-linux-gnu; fi
    for target in "$@"; do
      ./scripts/package.sh "$PWD/dist/$target" "$target"
    done ;;
  web) exec bash scripts/web.sh ;;
  shots) exec bash scripts/shots.sh "$@" ;;
  *) echo "Unknown command: $command (run, hero, hero3d, test, build, package [TARGET...], web, shots)" >&2; exit 2 ;;
esac
