# Elements (元素)

A wordless 2D fluid physics puzzle-platformer mechanics prototype built for **Gizlet OS**, desktop (macOS & Windows), and the **gizlet.io** browser player.

This repository currently focuses on **core gameplay mechanics, elemental interactions, clay shaping/hardening, NPC physics, and six playable stages** using clean greybox visuals (art pass intentionally deferred). See [DESIGN.md](DESIGN.md) for the full mechanics specification.

## Six Stages

1. **Stage 1 (Water)**: Shrink into droplets to pass narrow pipes, ride water streams, and flush boulder plugs for Sprout.
2. **Stage 2 (Wind + Water)**: Ride updrafts across chasms, dive through pipes to spin a waterwheel windmill, and lift Puff across gaps.
3. **Stage 3 (Fire + Wind + Water)**: Burn dry thorns, fuse **Fire + Wind (Blaze)** to pierce wet giant brambles, and douse embers with Water so fire-shy Puff can pass.
4. **Stage 4 (Earth + Shaping + Ceramic)**: Learn **Stairs**, **Bridge**, and **Block** from molds; mold soft **Mud (Water + Earth)** for Sprout, then bake it into waterproof, heavy-duty **Ceramic (Fire + Earth)** so heavy Tubby crosses safely.
5. **Stage 5 (Workshop Pipeline)**: Pipe into the gear chamber, mold and fire a **Ceramic Gear**, ignite the forge with **Blaze**, and coordinate all four NPC types.
6. **Stage 6 (Final Gauntlet & 4-Core Boss)**: Chain all elements through a rising-hazard escape and purify four elemental cores to unlock the goal.

## Controls

All input is read through [`gizlet/device-input`](https://github.com/gizlet/device-input).

| Gizlet Control | Default Keys | Action |
| --- | --- | --- |
| D-pad / Left Stick | Arrows, W A S D | Roll, flow through pipes, glide on wind |
| A | Space, Enter, K | Jump / Confirm |
| B | Backspace, J | Fuse elements (Blaze / Mud / Ceramic / Bubble / Steam) |
| X | I | Mold or recall current learned clay shape |
| Y | U | Cycle learned shapes (Stairs, Bridge, Ramp, Block, Gear) |
| L1 / R1 | Q / E | Switch previous / next learned element |
| Start | P | Pause menu (icon-only) |
| Select | O | Quick-restart current stage |

## Development

```bash
./scripts/dev.sh run                        # Run desktop greybox build
./scripts/dev.sh hero                       # Run interactive viscoelastic fluid hero lab
./scripts/dev.sh test                       # Run unit & 6-stage headless verification tests
./scripts/dev.sh build                      # Release build
./scripts/dev.sh package                    # Package for Gizlet OS
./scripts/dev.sh package aarch64-apple-darwin  # Package for macOS Apple Silicon
./scripts/dev.sh web                        # Build dist/web/ for gizlet.io
./scripts/dev.sh shots                      # Regenerate store/ captures
```

## Key Files

- `DESIGN.md` — Mechanics-only game design specification (elements, fusions, shapes, 6 stages, NPCs, wordless prompts)
- `src/model.rs` — Elements, fused forms, learned shapes, NPC types, and world entities
- `src/levels.rs` — Layouts, molds, switches, and puzzles for all 6 stages
- `src/world.rs` — Pure physics & puzzle simulation (tested headlessly)
- `src/fluid_hero.rs` — XPBD viscoelastic fluid protagonist physics (area pressure, XSPH viscosity, B-spline contour, double jump, 2.5D gaze)
- `src/vector_aa.rs` — 256-level GPU analytical anti-aliased vector primitives & 2.5D spherical Grok eyes
- `src/bin/hero_lab.rs` — Standalone Gizlet-standard interactive fluid hero playground (`./scripts/dev.sh hero`)
- `src/render.rs` & `src/gfx.rs` — Minimal greybox geometric renderer & wordless icons
- `src/sound.rs` — Procedural synthesized audio feedback
- `src/input.rs` — `gizlet-device-input` integration

## License

MIT License — see [LICENSE](LICENSE) and [ASSETS.md](ASSETS.md).
