# Elements (元素) — Agent Guide

Rules for coding agents working in `Sid9017/element`. See [README.md](README.md) for setup, controls, and design overview.

## Stack & Commands

- Language & engine: Rust (`edition = "2021"`, `rust-version = "1.88"`) + `raylib-sys` 6.0 + `gizlet-device-input` (`v1.4.2`).
- Common entry points (always prefer these):
  - `./scripts/dev.sh run` — run desktop prototype
  - `./scripts/dev.sh build` — release build with `--locked`
  - `./scripts/dev.sh test` — run unit & deterministic stage-playthrough tests (no display required)
  - `./scripts/dev.sh package [TARGET...]` — package `.gzl` for Gizlet OS (`aarch64-unknown-linux-gnu`), macOS, Windows, or Web
  - `./scripts/dev.sh web` — build `dist/web/` for gizlet.io browser play
  - `./scripts/dev.sh shots` — regenerate `store/` icon, cover, and 4:3 screenshots

## Non-Negotiable Rules

1. **Zero in-game text**: Never call `DrawText` or `DrawTextEx` anywhere in the game renderer. All menus, tutorials, prompts, NPC cues, and HUD must communicate purely through animation, icons, color, and sound.
2. **Input via `gizlet-device-input` only**: Read keyboard and controller input exclusively through `gizlet-device-input` in `src/input.rs`. Never add custom key tables or intercept reserved system keys (`Escape`, `Tab`, `F1-F12`).
3. **Responsive screen layout**: Open Gizlet OS with `InitWindow(0, 0, ...)`, desktop with resizable high-DPI flags, and compute viewport scaling from `GetScreenWidth`/`GetScreenHeight` every frame (tested at 640×480, 1024×768, and widescreen).
4. **Pure logic tests**: Keep simulation and level rules in `src/model.rs`, `src/levels.rs`, and `src/world.rs` completely decoupled from raylib rendering so `./scripts/dev.sh test` verifies all 6 stages headlessly.
5. **Keep `Cargo.lock` committed** and update `README.md` / `gizlet.toml` when controls or structure change.
