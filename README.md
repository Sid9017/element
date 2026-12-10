# Elements (元素)

A wordless, LocoRoco-inspired 2D fluid physics puzzle-platformer built for **Gizlet OS**, desktop (macOS & Windows), and the **gizlet.io** browser player.

Play as a squishy, expressive fluid creature journeying across six vibrant worlds—learning **Water**, **Wind**, **Fire**, and **Earth**, fusing them into **Blaze**, **Bubble**, **Steam**, **Mud**, and **Ceramic**, and molding learned shapes to help quirky NPCs reach home. **Zero text appears anywhere in the game**: every tutorial, puzzle clue, menu, and celebration is told through animated murals, thought bubbles, expressive faces, and procedural sound.

## Six Stages

1. **Drip Creek (Water)**: Flow as droplets through narrow glass pipes, ride water currents, and flush loose stones for Short-Leg Sprout.
2. **Breeze Meadow (Wind + Water)**: Ride updrafts across chasms, dive through pipes to power windmills, and carry Dandelion Puff in a water-wind bubble.
3. **Crackle Thicket (Fire + Wind + Water)**: Burn dry thorns, fuse **Fire + Wind** into roaring Blaze to pierce wet giant brambles, and douse embers so fire-shy Puff can pass.
4. **Clay Terraces (Earth + Shaping + Ceramic)**: Learn **Stairs**, **Bridge**, and **Block** from glowing stone molds; shape soft **Mud (Water + Earth)** for Sprout, then fire it into waterproof, heavy-duty **Ceramic (Fire + Earth)** so hefty Tubby Roll crosses safely.
5. **Symphony Workshop (Full Combo Pipeline)**: Mold and fire a **Ceramic Gear**, ignite the forge with **Blaze**, ride **Steam** lifts, and coordinate all four NPC types across an interconnected clockwork puzzle.
6. **Rainbow Peak (Escape + Core Purification + Chorus)**: Outrun rising gray ooze, purify the four elemental cores of a grumpy storm blob, and celebrate in a full-cast musical finale.

## Controls

All input is read through [`gizlet/device-input`](https://github.com/gizlet/device-input).

| Gizlet Control | Default Keys | Action |
| --- | --- | --- |
| D-pad / Left Stick | Arrows, W A S D | Roll, flow through pipes, glide on wind |
| A | Space, Enter, K | Squish-jump / Confirm |
| B | Backspace, J | Fuse elements (Blaze / Mud / Ceramic / Bubble / Steam) |
| X | I | Mold or recall current learned clay shape |
| Y | U | Cycle learned shapes (Stairs, Bridge, Ramp, Block, Gear) |
| L1 / R1 | Q / E | Switch previous / next learned element |
| Start | P | Open / close icon-only pause menu |
| Select | O | Quick-restart current stage |

## Development

Prerequisites: Rust 1.88+, CMake, Python 3.11+ (for packaging), and Emscripten 7.0.1 (for web builds).

```bash
./scripts/dev.sh run                        # Run desktop build
./scripts/dev.sh test                       # Run unit & 6-stage headless verification tests
./scripts/dev.sh build                      # Release build
./scripts/dev.sh package                    # Package for Gizlet OS (needs GIZLET_RAYLIB_LIB & zig)
./scripts/dev.sh package aarch64-apple-darwin  # Package for macOS Apple Silicon
./scripts/dev.sh web                        # Build dist/web/ for gizlet.io
./scripts/dev.sh shots                      # Regenerate store/ icon, cover, and screenshots
```

## Key Files

- `src/model.rs` — Elements, fused forms, learned shapes, NPC types, and world entities
- `src/levels.rs` — Hand-crafted layouts, murals, molds, and puzzles for all 6 stages
- `src/world.rs` — Pure physics & puzzle simulation (decoupled from rendering, tested headlessly)
- `src/render.rs` & `src/gfx.rs` — LocoRoco-inspired 2D soft-body rendering, animated murals, and zero-text UI
- `src/sound.rs` — Procedural synthesized sound effects and musical chimes
- `src/input.rs` — `gizlet-device-input` integration
- `gizlet.toml` — Gizlet Store manifest and multi-platform package definitions

## License

MIT License — see [LICENSE](LICENSE) and [ASSETS.md](ASSETS.md).
