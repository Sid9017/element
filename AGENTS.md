# Elements (元素) — Agent Guide

Rules for coding agents working in `Sid9017/element`. See [README.md](README.md) for setup/controls, [docs/PIPELINE.md](docs/PIPELINE.md) for the locked 3D rendering and asset production pipeline, and [docs/WPE.md](docs/WPE.md) for the mandatory World Physics Engine (WPE) material, interactivity, grounding, anti-clipping, and persistence rules.

## Stack & Commands

- Language & engine: **Rust** (`edition = "2021"`, `rust-version = "1.88"`) + **`raylib-sys` 6.0** + **`gizlet-device-input`** (`v1.4.2`). Single engine across Desktop (OpenGL 3.3), Gizlet OS (OpenGL ES 3.0), and Web (WebGL 2). Do not introduce external game engines.
- Common entry points (always prefer these):
  - `./scripts/dev.sh run` — run 3D Elements (`element` binary)
  - `./scripts/dev.sh build` — release build with `--locked`
  - `./scripts/dev.sh test` — run headless physics, morph, and story tests (no display required)
  - `./scripts/dev.sh package [TARGET...]` — package `.gzl` for Gizlet OS (`aarch64-unknown-linux-gnu`), macOS, Windows, or Web, and with every native one the art they share as `.gzla` (`package art` makes only that)
  - `./scripts/dev.sh web` — build `dist/web/` for gizlet.io browser play
  - `./scripts/dev.sh shots` — regenerate `store/` cover and 4:3 screenshots

## Locked 3D Rendering & Asset Pipeline

- **Rendering architecture**: Matte Storybook Gouache pipeline (`tools/scene/preview/` -> to be integrated into `src/bin/hero3d/`): 2048px PCF directional shadows, 100% non-reflective matte environment (`RGB = delighted albedo, A = Cycles AO`), G-Buffer depth+normal subtle 2D ink contour, dedicated 2D-style character shaders, and custom GLES 3.0 water/waterfall/normal-transfer grass shaders.
- **Hero prop workflow**: ImageGen / Nano Banana isolated white-background matte concept (`assets/scene/concepts/`) → Tripo Studio (`H3.0` for solid stones/blocks, `H3.5` with Ultra off for petals, thin and open shapes, `P2.0 Smart Mesh` only where that fails; `Texture 2K ON`, `Remove Lighting ON`, `PBR OFF`, back-side verified) → `tools/scene/import_prop.py` → `assets/scene/props/<id>.{glb,_rgba.png}` → register in `assets/scene/catalog.json` & `assets/scene/scenes/<chapter>.json` → verify with `tools/scene/preview/`.
- **Environment base workflow**: Terrain, stepping slabs, 7,200-tuft normal-transfer grass, water/waterfall meshes, and `shore_sdf.png` are generated via `tools/scene/build_env.py` into `target/scene_env/` (gitignored).

## Non-Negotiable Rules

1. **Zero in-game text**: Never call `DrawText` or `DrawTextEx` anywhere in the game renderer. All menus, tutorials, prompts, NPC cues, and HUD must communicate purely through animation, icons, color, and sound.
2. **Input via `gizlet-device-input` only**: Read keyboard and controller input exclusively through `gizlet-device-input` in `src/input.rs`. Never add custom key tables or intercept reserved system keys (`Escape`, `Tab`, `F1-F12`).
3. **Responsive screen layout**: Open Gizlet OS with `InitWindow(0, 0, ...)`, desktop with resizable high-DPI flags, and compute viewport scaling from `GetScreenWidth`/`GetScreenHeight` every frame.
4. **Pure logic tests**: Keep simulation, morph, physics, and story tests in `src/bin/hero3d/sim.rs` completely decoupled from raylib window creation so `./scripts/dev.sh test` runs headlessly.
5. **Strict asset hygiene**:
   - Never commit raw multi-hundred-thousand-tri Tripo `.glb` exports or JPEG-embedded `.glb`s (`raylib-sys` expects PNG; always process through `tools/scene/import_prop.py` to PNG + Cycles AO RGBA and 2,500–5,000 tris, or 800–2,400 for scenery that stands in many places).
   - Never use AI 3D generators for water surfaces, waterfalls, grass carpets, or terrain.
   - `assets/scene/catalog.json` is the single source of truth for all scene assets and Tripo provenance; never create parallel inventory ledgers.
   - Never hardcode machine-local or session paths inside `tools/`.
   - Models, pictures and sound under `assets/` are in Git LFS by the patterns of `.gitattributes`. Give a new file type its own line there before adding the first file, and check with `git lfs ls-files`. `store/` stays in plain Git.
   - The single parts of a model put together by `tools/scene/assemble_gorge.py` are kept in `assets/scene/parts/`. After changing one, assemble its model again, so that parts and model always match.
6. **Keep `Cargo.lock` committed** and update `README.md` / `gizlet.toml` when controls or structure change.
7. **World Physics Engine (WPE) compliance (`docs/WPE.md`)**: Every newly added or modified element, 3D prop, material, texture, collider, or interactive object MUST consult [docs/WPE.md](docs/WPE.md) to determine its physical material (density, concentration/viscosity, gravity scale, restitution/bounciness, friction, air drag, buoyancy, elemental flags), collision layer, grounding policy, and disk persistence (`src/save.rs`). Register every prop in `src/bin/hero3d/wpe.rs`, never let dynamic interactive props (such as bumped flower buds) vanish on a timer instead of settling in-world, never ship floating roots/props or solid-solid clipping, and ensure `./scripts/dev.sh test` (including all `wpe::tests::*`) passes 100% before committing.
