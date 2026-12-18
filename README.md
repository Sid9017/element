# Elements (元素)

A wordless 2D fluid physics puzzle-platformer mechanics prototype built for **Gizlet OS**, desktop (macOS & Windows), and the **gizlet.io** browser player.

This repository currently focuses on **core gameplay mechanics, elemental interactions, clay shaping/hardening, NPC physics, and six playable stages** using clean greybox visuals (art pass intentionally deferred). See [DESIGN.md](DESIGN.md) for the full mechanics specification.

## 3D campaign design

Open [一碗春水 · the interactive valley atlas](docs/spring.html) locally to explore the six proposed chapters, optional paths, story beats and before/after maps. [Campaign rules](docs/SPRING.md) cover progression and recovery. This design uses the physical interactions in the desktop playground. Each chapter targets ten minutes of active play. The campaign itself has not been implemented.

### 一碗春水 · story film

Run `./scripts/dev.sh hero3d --film` to play all 22 shots in sequence. The 100-second film runs independently of the interactive playground. Space or P pauses and resumes. O restarts. A silent machine can still play the picture. The [early animatic](docs/animatic.html) remains a reference for the original shot plan.

The film uses perspective cameras, three-dimensional character rigs, a painted horizon, stepped lighting, cast shadows, reflections and depth-sensitive contour lines. The camera returns to the fixed gameplay view when you run the ordinary playground. All materials and sound are bundled.

To export the film on a desktop with OpenGL and FFmpeg, run `./scripts/render-spring.sh` with an optional output directory. It exports a stereo score and a 1920 × 816 H.264 film at 24 fps. For individual stills, use `./scripts/dev.sh hero3d --film --stills DIRECTORY 14.7 69.5 77.5` with an existing directory and timestamps in seconds.

## 3D hero demo

Run `./scripts/dev.sh hero3d` for a desktop character playground. Use `./scripts/dev.sh hero3d --tour` for a short automatic demonstration. Input returns control to you at any time. The six puzzle stages and the default `element` entry stay in 2D.

The orthographic camera follows the hero at a fixed 48.7° downward angle. A spring drives the squash and stretch of a 3D surface. Its shader blends matte black ink, water, cloud, flame and rounded stone. The garden, grass, water and wordless HUD are procedural. No external asset directory is required.

| Desktop | Gizlet control | 3D demo |
| --- | --- | --- |
| WASD or arrow keys | D-pad / left stick | Move across the meadow and shallow creek |
| Space | A | Jump, press again for a second jump, hold to glide in wind form |
| Q / E | L1 / R1 | Cycle forms in either direction |
| J | B | Return to black ink |
| I | X | Toggle close-up while keeping the camera angle |
| P / O | Start / Select | Pause or resume / reset |

Use `./scripts/dev.sh hero3d --field` to replay the gate crossing, water entry and grass recovery. [Scene interactions and simulation notes](src/bin/hero3d/PHYSICS.md) describe how the wind, wave surface, moisture and heat interact. The character is scaled to 45% of the original study. Each prop receives a seeded rotation at placement, shared by the renderer and collision simulation.

The gold circle marks the active form. The two diamonds below it show jumps remaining. Use `ELEMENT_WINDOW=1024x768` to set a desktop window size. To export a deterministic still, set `ELEMENT_CAPTURE` to a PNG path and `HERO_FRAME` to the desired 60 Hz tick with `--tour`. A literal `{frame}` in the path exports a numbered sequence at 30 fps through that tick.

## Six Stages

1. **Stage 1 (Water)**: Shrink into droplets to pass narrow pipes, ride water streams, and flush boulder plugs for Sprout.
2. **Stage 2 (Wind + Water)**: Ride updrafts across chasms, dive through pipes to spin a waterwheel windmill, and lift Puff across gaps.
3. **Stage 3 (Fire + Wind + Water)**: Burn dry thorns, fuse **Fire + Wind (Blaze)** to pierce wet giant brambles, and douse embers with Water so fire-shy Puff can pass.
4. **Stage 4 (Earth + Shaping + Ceramic)**: Learn **Stairs**, **Bridge**, and **Block** from molds; mold soft **Mud (Water + Earth)** for Sprout, then bake it into waterproof, heavy-duty **Ceramic (Fire + Earth)** so heavy Tubby crosses safely.
5. **Stage 5 (Workshop Pipeline)**: Pipe into the gear chamber, mold and fire a **Ceramic Gear**, ignite the forge with **Blaze**, and coordinate all four NPC types.
6. **Stage 6 (Final Gauntlet & 4-Core Boss)**: Chain all elements through a rising-hazard escape and purify four elemental cores to unlock the goal.

## 2D stage controls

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

- `src/bin/hero3d/` — Desktop 3D demo, movement simulation, mesh generation and embedded GLSL shaders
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
