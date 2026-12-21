# Assets & Licensing

Runtime visuals and sound effects in **Elements (元素)** are generated procedurally in code (procedural 3D meshes, embedded GLSL materials, and synthesized 44.1 kHz stereo PCM audio), complemented by modular art and BGM assets staged under `assets/` and `tools/`.

- **Game code, procedural visuals, procedural audio, store icon (`store/icon.png`), and generated store captures**: Original work for Elements by Sid9017, licensed under the MIT License (`LICENSE`).
- **Build & web shell integration scripts**: Adapted from [gizlet/overeaten](https://github.com/gizlet/overeaten) and [gizlet/skill](https://github.com/gizlet/skill) under the MIT License.
- **Input library**: `gizlet-device-input` (MIT License, bundled in packaged `licenses/`).
- **Chapter 1 BGM candidates (`assets/audio/ch1/`, `tools/audio/`)**: Eight whisper-soft, zero-strings, zero-winds seamless-loop `.ogg` tracks generated with Google Lyria 4 (48 kHz stereo) and processed through `tools/audio/make_seamless_loops.rs` (spectral-matched 6 s equal-power crossfade, `-18` to `-19 LUFS`). Preview any track at runtime via `ELEMENT_BGM=assets/audio/ch1/<file>.ogg ./scripts/dev.sh run` or `--bgm <path>`.
- **Stylized 3D scene pipeline (`assets/scene/`, `tools/scene_pipeline/`)**: Pure-matte storybook gouache Style Bible (`style_bible.json`), 7 white-background hero asset concept sheets (`concept_sheets/`), Tripo Studio asset ledger (`asset_inventory.json`), modular enumerable catalog/material/scene JSON schemas (`catalog.json`, `materials.json`, `showcase_scene.json`), Blender 5.1 generator (`build_asset_library_v5.py`), and Rust `raylib-sys 6.0` / GLES 3.0 stylized shader showcase lab (`tools/scene_pipeline/rust_renderer/`).
- **Spring film**: The actor meshes, materials and sound are original. The five landscape layers in `src/bin/hero3d/cinema/horizon.png` come from `scripts/spring-backdrops.cjs`. To regenerate them, run the script with Node and `@napi-rs/canvas` 0.1.95 available. The desktop renderer embeds the resulting PNG.
- **Fonts**: None required (the game is 100% wordless by design).
