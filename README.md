# Elements (元素)

A wordless 3D fluid physics adventure built for **Gizlet OS**, desktop (macOS & Windows), and the **gizlet.io** browser player.

## 3D campaign design

Open [一碗春水 · the interactive valley atlas](docs/spring.html) locally to explore the six proposed chapters, optional paths, story beats and before/after maps. [Campaign rules](docs/SPRING.md) cover progression and recovery.

### 一碗春水 · story film

Run `./scripts/dev.sh run -- --film` to play all 22 shots in sequence. The 100-second film runs independently of the interactive playground. Space or P pauses and resumes. O restarts. A silent machine can still play the picture. The [early animatic](docs/animatic.html) remains a reference for the original shot plan.

To export the film on a desktop with OpenGL and FFmpeg, run `./scripts/render-spring.sh` with an optional output directory. It exports a stereo score and a 1920 × 816 H.264 film at 24 fps. For individual stills, use `./scripts/dev.sh run -- --film --stills DIRECTORY 14.7 69.5 77.5` with an existing directory and timestamps in seconds.

## Playable 3D Valley (Chapter 1)

Run `./scripts/dev.sh run` (or `./scripts/dev.sh hero3d`) for the interactive 3D valley. Pass `-- --all-forms` to unlock all five forms immediately for free-form morph testing, `-- --bgm assets/audio/ch1/<track>.ogg` (or `ELEMENT_BGM=...`) to audition any seamless Chapter 1 BGM candidate, or `-- --tour` for a short automatic demonstration. Input returns control to you at any time.

The oblique 3/4 perspective camera follows the hero along a **160m × 110m winding single-spine canyon with 6 side branches**, 8 active-touch Stone Lanterns (close-up ignition cutscene, atomic checkpoint save, and zero-text ink-vein fast travel), 34 unique encounters including 9 Jump-Bump natural enemies, and player-originating wayfinding breeze wisps. Chapter 1 stays in pure Origin Ink form throughout (Water awakens at the start of Chapter 2). A spring-deformed 3D shader blends matte black Origin ink, translucent Water, floating Wind cloud (gentle descent, Space to ascend, altitude-scaled stamina countdown ring), Fire flame, and a 14-facet physically rolling polygonal Earth boulder, with multi-stage straining (`> <`), transition, and revert animations plus 3D elemental particles. [Scene interactions and simulation notes](src/bin/hero3d/PHYSICS.md) describe how the wind, wave surface, moisture and heat interact.

| Desktop | Gizlet control | Action |
| --- | --- | --- |
| WASD or arrow keys | D-pad / left stick | Move across the valley / pick lit lantern in fast-travel |
| Space | A | Jump, double jump, Jump-Bump natural enemies, ascend in Wind form, or confirm fast-travel |
| J | B | Return to Origin black ink / open or close lantern fast-travel |
| I | X | Toggle close-up camera |
| K | Y | Summon wayfinding breeze wisp / open fast-travel near a lit lantern |
| Q / E | L1 / R1 | Cycle unlocked forms in either direction |
| P / O | Start / Select | Pause or resume / respawn at latest Stone Lantern checkpoint |

Use `ELEMENT_WINDOW=1024x768` to set a desktop window size. To export a deterministic still, set `ELEMENT_CAPTURE` to a PNG path, optionally `HERO_SHOT` to a staged shot, and `HERO_FRAME` to the desired 60 Hz tick. A literal `{frame}` in the path exports a numbered sequence at 30 fps through that tick.

## Development

```bash
./scripts/dev.sh run                        # Run 3D Elements (Chapter 1)
./scripts/dev.sh run -- --all-forms         # Run with all 5 elemental forms unlocked
./scripts/dev.sh run -- --film              # Play the 22-shot Spring story film
./scripts/dev.sh test                       # Run headless physics, morph, and story tests
./scripts/dev.sh build                      # Release build
./scripts/dev.sh package                    # Package for Gizlet OS
./scripts/dev.sh package aarch64-apple-darwin  # Package for macOS Apple Silicon
./scripts/dev.sh web                        # Build dist/web/ for gizlet.io
./scripts/dev.sh shots                      # Regenerate store/ captures
```

## Key Files

- `src/bin/hero3d/` — 3D Elements engine: movement simulation (`sim.rs`), multi-stage morph transitions & 3D FX (`morph.rs`), deformable character & shaders (`actor.rs`, `actor.vert`, `actor.frag`), winding canyon & props (`scene.rs`, `garden.rs`, `shrine.rs`, `water_fx.rs`), 34-encounter & Jump-Bump system (`encounters.rs`), Chapter 1 story & Stone Lantern fast travel (`story.rs`), 2D field physics (`physics.rs`), dry-brush & Wind stamina HUD (`hud.rs`), and story film (`cinema/`)
- `src/sound.rs` — Procedural 44.1 kHz stereo synthesized audio feedback, valley ambience, and optional seamless `.ogg` BGM streaming (`--bgm` / `ELEMENT_BGM`)
- `src/save.rs` — Atomic checkpoint persistence for lit Stone Lanterns, collected pebbles, and chapter completion
- `src/input.rs` — `gizlet-device-input` integration
- `assets/audio/ch1/` & `tools/audio/` — 8 pure-acoustic (zero-strings, zero-winds) seamless-loop Chapter 1 BGM `.ogg` candidates, track catalog, Lyria 4 generation script, and 6 s spectral-matched loop processor
- `assets/scene/` & `tools/scene/` — Pure-matte storybook gouache Style Bible (`style_bible.json`), hero concepts (`concepts/`), normalized Tripo hero GLBs + Cycles AO RGBA textures (`props/`), single-source `catalog.json` / `materials.json` / `scenes/`, Blender 5.1 prop importer & env builder (`import_prop.py`, `build_env.py`), and Rust GLES 3.0 scene preview (`preview/`)
- `DESIGN.md`, `docs/SPRING.md`, `docs/PIPELINE.md`, & `docs/WPE.md` — 3D campaign design, rules, locked rendering/asset pipeline, and World Physics Engine (WPE) material/interaction/grounding/anti-clipping/persistence specification

## License

MIT License — see [LICENSE](LICENSE) and [ASSETS.md](ASSETS.md).
