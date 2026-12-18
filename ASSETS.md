# Assets & Licensing

All visual art and sound effects in **Elements (元素)** are generated procedurally in code (raylib 2D vector primitives, soft-body fluid curves, procedural 3D meshes, embedded GLSL materials, and synthesized PCM audio waves).

- **Game code, procedural visuals, procedural audio, store icon (`store/icon.png`), and generated store captures**: Original work for Elements by Sid9017, licensed under the MIT License (`LICENSE`).
- **Build & web shell integration scripts**: Adapted from [gizlet/overeaten](https://github.com/gizlet/overeaten) and [gizlet/skill](https://github.com/gizlet/skill) under the MIT License.
- **Input library**: `gizlet-device-input` (MIT License, bundled in packaged `licenses/`).
- **Spring film**: The actor meshes, materials and sound are original. The five landscape layers in `src/bin/hero3d/cinema/horizon.png` come from `scripts/spring-backdrops.cjs`. To regenerate them, run the script with Node and `@napi-rs/canvas` 0.1.95 available. The desktop renderer embeds the resulting PNG.
- **Fonts**: None required (the game is 100% wordless by design).
