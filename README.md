# Elements (元素)

A wordless 3D fluid physics adventure built for **Gizlet OS**, desktop (macOS & Windows), and the **gizlet.io** browser player.

## 3D campaign design

Open [一碗春水 · the interactive valley atlas](docs/spring.html) locally to explore the six proposed chapters, optional paths, story beats and before/after maps. [Campaign rules](docs/SPRING.md) cover progression and recovery.

### 一碗春水 · story film

Run `./scripts/dev.sh run -- --film` to play all 22 shots in sequence. The 100-second film runs independently of the interactive playground. Space or P pauses and resumes. O restarts. A silent machine can still play the picture. The browser build leaves the film out. The [early animatic](docs/animatic.html) remains a reference for the original shot plan.

To export the film on a desktop with OpenGL and FFmpeg, run `./scripts/render-spring.sh` with an optional output directory. It exports a stereo score and a 1920 × 816 H.264 film at 24 fps. For individual stills, use `./scripts/dev.sh run -- --film --stills DIRECTORY 14.7 69.5 77.5` with an existing directory and timestamps in seconds.

## Playable 3D Valley (Chapter 1)

Run `./scripts/dev.sh run` (or `./scripts/dev.sh hero3d`) for the interactive 3D valley. Pass `-- --all-forms` to unlock all five forms immediately for free-form morph testing, `-- --bgm assets/audio/ch1/<track>.ogg` (or `ELEMENT_BGM=...`) to audition any seamless Chapter 1 BGM candidate, or `-- --tour` for a short automatic demonstration. Input returns control to you at any time.

The oblique 3/4 perspective camera follows the hero through a **560m × 520m valley of narrow winding lanes**: open meadow all around, but only the trodden lanes can be walked, and they fork, loop back, end in lookouts and drop over one-way ledges. The ground rises beside each lane, unevenly, right where nobody can go on. A 36-layer mountain rises in the east. There are 5 active-touch Stone Lanterns (close-up ignition cutscene, atomic checkpoint save). Once one burns, the painted map opens anywhere: it shows where the hero is, and picking a lit lantern takes him there behind a curtain of clouds. A touch collects each of the 15 water sprites, which then go home to the Sanctuary Pool by themselves; twelve of them, three from each wing, wake the Water Spirit Mother wherever the hero is. There are also Jump-Bump natural enemies, and player-originating wayfinding breeze wisps. One closed carpet of long grass covers the meadow, sways with the wind and parts around whoever walks through it. Trees and slopes that would hide the hero turn translucent. A row of key caps at the bottom right shows what the buttons can do at this moment, without words and for the device used last. Chapter 1 stays in pure Origin Ink form until the Water Spirit Mother teaches Water. A spring-deformed 3D shader blends matte black Origin ink, translucent Water, floating Wind cloud (gentle descent, X / I to ascend, altitude-scaled stamina countdown ring), Fire flame, and a 14-facet physically rolling polygonal Earth boulder, with multi-stage straining (`> <`), transition, and revert animations plus 3D elemental particles. [Scene interactions and simulation notes](src/bin/hero3d/PHYSICS.md) describe how the wind, wave surface, moisture and heat interact.

| Desktop | Gizlet control | Action |
| --- | --- | --- |
| WASD or arrow keys | D-pad / left stick | Move across the valley / navigate map & menu |
| Space | B | Jump, double jump, Jump-Bump natural enemies, ascend in Wind form |
| Double-tap direction & hold | Hold A + direction | Sprint (drains ring stamina; every 100 roadside light motes permanently expands stamina) |
| F | Tap A | Interact (light Stone Lanterns, tip levers, kick logs, clear twigs, open sluices) |
| Q / E | L1 / R1 | Cycle unlocked forms (including Origin Ink) in either direction |
| M | Y | Open / close the map once a Stone Lantern burns |
| Esc (or P) | Start | Open / close frosted-glass pause menu (Resume, Settings, Exit Game) |
| Enter / Space / F (confirm), Esc / Backspace (back) | A (confirm), B (back) | Confirm or close in menus, welcome screen, map, and story film |

Use `ELEMENT_WINDOW=1024x768` to set a desktop window size. To export a deterministic still, set `ELEMENT_CAPTURE` to a PNG path, optionally `HERO_SHOT` to a staged shot (the names are listed in `src/bin/hero3d/main.rs`; `at:x,z` or `at:x,z,y` puts the hero anywhere), `HERO_WALK` to spots he then walks to one after the other (`"0,-1.6 -2.9,-4.5 0,-7.4!"`, with a jump where a `!` stands), `HERO_CLOSE=1` for the close-up camera, `HERO_SOLVED` to the puzzles he has just set going (`"wheel spring"`, see `Encounters::solve`), and `HERO_FRAME` to the desired 60 Hz tick. A literal `{frame}` in the path exports a numbered sequence at 30 fps through that tick. `HERO_KEYS=handheld` or `controller` shows the prompts of that device in the still.

On Gizlet OS the valley is drawn in a light tier made for the Mali-G31 of the R36S family. The system tells there how long the graphics chip worked on each picture, and from that the game picks the finest picture that is ready in time: 60 fps where program and chip can keep up with that, or else an even 30 fps, at which every picture stays for two refreshes of the screen. Elsewhere it goes by the frame rate alone. `ELEMENT_QUALITY=lite` shows this tier on a desktop. It writes its frame rate to the console every ten seconds in lines that begin with `pace:`, and tells in brackets how many milliseconds of a frame went into what: input and physics (`world`), taking in new ground and grass (`land`), drawing (`picture`), and waiting for the graphics chip and the screen (`screen`). Gizlet OS lists these lines under Wi-Fi Access → Logs.

The web version is built from the same code and draws the same light tier as a handheld, whatever machine is behind the page. It needs WebGL 2. The picture gets less sharp, or goes down to 30 fps, when frames come late, and the console of the browser shows the `pace:` lines. `?quality=full` behind the address of the page picks the tier of the desktop versions.

## Development

Models, pictures and sound are in [Git LFS](https://git-lfs.com). Install it once with `git lfs install` before cloning, or run `git lfs pull` in a clone made without it.

```bash
./scripts/dev.sh run                        # Run 3D Elements (Chapter 1)
./scripts/dev.sh run -- --all-forms         # Run with all 5 elemental forms unlocked
./scripts/dev.sh run -- --film              # Play the 22-shot Spring story film
./scripts/dev.sh run -- --chapter 2         # Play the greybox of chapter 2 (add --autoplay to watch; HERO_WIDE=1 for a wider view)
./scripts/dev.sh test                       # Run headless physics, morph, and story tests
./scripts/dev.sh build                      # Release build
./scripts/dev.sh package                    # Package for Gizlet OS
./scripts/dev.sh package aarch64-apple-darwin  # Package for macOS Apple Silicon
./scripts/dev.sh package art                # Only the pictures and props all native packages share
./scripts/dev.sh web                        # Build dist/web/ for gizlet.io (needs Emscripten 7.0.1 and cwebp)
./scripts/dev.sh shots                      # Regenerate store/ captures
```

## Key Files

- `src/bin/hero3d/` — 3D Elements engine: movement simulation (`sim.rs`), multi-stage morph transitions & 3D FX (`morph.rs`), deformable character & shaders (`actor.rs`, `actor.vert`, `actor.frag`), world map and walkable lanes (`world_spec.rs`, `valley_paths.rs`), terrain & props (`scene.rs`, `garden.rs`, `shrine.rs`, `gouache.rs`, `glb.rs`, `water_fx.rs`), the meadow (`meadow.rs`) and how its grass gives way (`tread.rs`), what stands beside the lanes (`verges.rs`, `verge_shapes.rs`), the scenery whose models are made for one place, with what of it Hero walks on or bumps into (`scenery.rs`), the machines and barriers he sets going (`works.rs`), the brook that one of them lets loose (`brook.rs`), the small creatures (`critters.rs`), and how a part of a model stands at any moment (`pose.rs`), the see-through opening shared by all world shaders (`veil.glsl`), the camera that draws back behind the east mountain (`view.rs`) and the mist that fills the cut there (`mist.rs`), the light tier for handhelds and browsers (`quality.rs`, `lite.rs`), whose grass is worked out in advance (`sward.rs`), and what keeps it fluent (`pace.rs`, with `chip.rs` for the time the graphics chip takes, `beat.rs` for the refreshes of the screen and `depot.rs` for the memory that all meshes share), encounters & Jump-Bump system (`encounters.rs`) with the rolling boulder (`boulder.rs`) and the hide-and-seek wisp (`wisp.rs`), whole-chapter play-through tests (`play_tests.rs`), tests that hold the models themselves against what the game believes about them (`model_tests.rs`), Chapter 1 story & Stone Lantern fast travel (`story.rs`) with the painted map (`atlas.rs`) and the clouds that hide each leap (`crossing.rs`), 2D field physics (`physics.rs`), dry-brush & Wind stamina HUD (`hud.rs`), wordless button prompts (`prompts.rs`), what the web page does for the game (`page.rs`), and story film (`cinema/`)
- `src/bin/hero3d/world_spec_ch2.rs` and its companions — Chapter 2 greybox, reached only with `--chapter 2`: which chapter's ground Hero walks on (`chapter.rs`), its layered roads (`world_spec_ch2.rs`), the six mechanisms (`waterfall_climb.rs`, `adhesion.rs`, `seep_flume.rs`, `hydro_surge.rs`, `moisture_bloom.rs`, `wind_draft.rs`), the puzzles that remember what was done to them, from the lock to the chimes (`gorge_works.rs`), the creatures and the three guard fights (`gorge_foes.rs`, drawn in `gorge_cast.rs`), the cairns whose stones are of use when he runs them down (`gorge_cairns.rs`), the gates, sweeping arms, gusts and falling stones along the way (`gorge_trail.rs`), its stone lanterns with the map between them (`gorge_travel.rs`), its four wordless scenes (`gorge_story.rs`, drawn in `gorge_tale.rs`; `HERO_STORY=wakes`, `teaches` or `leaves` stages one for a still), the state that joins them (`gorge_world.rs`), its picture (`gorge.rs`), the walker that plays it with real input (`gorge_pilot.rs`, `gorge_tour.rs`) and its tests (`ch2_audit_tests.rs`)
- `src/sound.rs` — 44.1 kHz stereo audio engine playing 54 `earshot`-rendered SFX `.ogg` files and 5 local open-source AI BGM tracks (Magenta RT2 Base & ACE-Step-1.5) with strict non-overlapping sequential fade-out/breath/fade-in zone routing and persisted BGM toggle/volume settings
- `scripts/assets.py` — Picks the art that goes along: textures, HUD pictures and props, with the props' colours at half size. The desktop and Gizlet OS packages share it as one pack, a `.gzla` that `scripts/pack.py` zips beside them and names in their manifests by its hash. For the web package (`--web`) the pictures become WebP, and everything goes into one file, `assets.data`
- `web/` — The page around the browser build: `player.js` downloads the program and `assets.data` and fills a drop of water to show how far it is, `library.js` has what `page.rs` and `save.rs` call, and `handheld.js` & `handheld.css` draw a handheld with touch controls around the picture
- `src/save.rs` — Atomic checkpoint persistence for lit Stone Lanterns, collected pebbles, and chapter completion
- `src/input.rs` — `gizlet-device-input` integration
- `assets/audio/ch1/` & `tools/audio/` — 8 pure-acoustic (zero-strings, zero-winds) seamless-loop Chapter 1 BGM `.ogg` candidates, track catalog, Lyria 4 generation script, and 6 s spectral-matched loop processor
- `assets/scene/` & `tools/scene/` — Pure-matte storybook gouache Style Bible (`style_bible.json`), hero concepts (`concepts/`), normalized Tripo hero GLBs + Cycles AO RGBA textures (`props/`), single-source `catalog.json` / `materials.json` / `scenes/`, Blender 5.1 prop importer & env builder (`import_prop.py`, `build_env.py`), and Rust GLES 3.0 scene preview (`preview/`)
- `DESIGN.md`, `docs/SPRING.md`, `docs/PIPELINE.md`, & `docs/WPE.md` — 3D campaign design, rules, locked rendering/asset pipeline, and World Physics Engine (WPE) material/interaction/grounding/anti-clipping/persistence specification

## License

MIT License — see [LICENSE](LICENSE) and [ASSETS.md](ASSETS.md).
