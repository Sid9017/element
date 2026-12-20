//! Fixed-angle 3D fluid character & Chapter 1 playable study for Elements.
mod actor;
mod cinema;
mod garden;
mod gpu;
mod hud;
#[allow(dead_code)]
#[path = "../../input.rs"]
mod input;
mod physics;
mod scene;
use physics::Environment;
mod sim;
#[path = "../../sound.rs"]
mod sound;
mod story;
mod water_fx;

use input::{ActionInput, Controls};
use raylib_sys::{self as rl, Camera3D, CameraProjection, ConfigFlags as F, Vector3 as V};
use sim::Hero;
use std::ffi::CString;
use story::Story;

// Lower pitch (~36.7° downward), wider 22° perspective FOV for crisp depth,
// and an ~18° horizontal oblique tilt looking from SE toward NW so every path,
// archway, stone ring, fallen-log seesaw, and creek stays diagonal & golden-ratio framed.
const CAM_DIR_X: f32 = 4.4;
const CAM_DIR_Y: f32 = 10.6;
const CAM_DIR_Z: f32 = 13.5;

fn camera(target_arr: [f32; 3], zoom: f32, aspect: f32) -> (Camera3D, f32) {
    let [x, y, z] = target_arr;
    let target = V::new(x, y, z);
    let view_h = (7.9 - zoom * 4.4) * (1.15 / aspect).clamp(1., 2.);
    let fovy_deg: f32 = 22.0;
    let dist = (view_h * 0.5) / (fovy_deg.to_radians() * 0.5).tan();
    let dir = V::new(CAM_DIR_X, CAM_DIR_Y, CAM_DIR_Z).normalize();
    (
        Camera3D {
            position: target + dir * dist,
            target,
            up: V::new(0., 1., 0.),
            fovy: fovy_deg,
            projection: CameraProjection::CAMERA_PERSPECTIVE as i32,
        },
        view_h,
    )
}

/// Rotate screen-space WASD/stick axes to match the oblique horizontal camera basis.
fn align_input(mut action: ActionInput) -> ActionInput {
    let len = CAM_DIR_X.hypot(CAM_DIR_Z);
    let (fx, fz) = (CAM_DIR_X / len, CAM_DIR_Z / len);
    let (rx, rz) = (fz, -fx);
    let (mx, my) = (action.move_x, action.move_y);
    action.move_x = mx * rx + my * fx;
    action.move_y = mx * rz + my * fz;
    action
}

fn draw(
    hero: &Hero,
    env: &Environment,
    story: &Story,
    garden: &garden::Garden,
    water_fx: &water_fx::WaterFx,
    actor: &actor::Actor,
    capture: Option<&str>,
) {
    unsafe {
        let w = rl::GetScreenWidth().max(1) as f32;
        let h = rl::GetScreenHeight().max(1) as f32;
        rl::BeginDrawing();
        rl::ClearBackground(rl::Color::new(152, 206, 198, 255));
        let dir = story.camera_directive(hero);
        let (cam, view_h) = camera(dir.target, dir.zoom, w / h);
        // Tight perspective clip planes (near=1.5m, far=160m) give >150x higher 24-bit depth precision
        // across the 64m valley, eliminating all distance Z-fighting & surface flicker!
        rl::rlSetClipPlanes(1.5, 160.0);
        rl::BeginMode3D(cam);
        rl::rlDisableBackfaceCulling();
        garden.draw(hero, env, view_h * w / h, view_h, cam.position, cam.target);
        story.draw(hero);
        water_fx.draw(hero, cam.position, env.water_flow);
        actor.draw(hero, env, cam.position);
        garden::petals(hero, env, cam.position);
        rl::rlDrawRenderBatchActive();
        rl::rlEnableBackfaceCulling();
        rl::EndMode3D();
        // BeginMode2D replaces the window scale matrix on Retina.
        if cfg!(target_os = "macos") {
            hud::draw(hero, rl::GetRenderWidth() as f32, rl::GetRenderHeight() as f32);
        } else {
            hud::draw(hero, w, h);
        }
        if let Some(path) = capture {
            let file = CString::new(path).unwrap();
            rl::rlDrawRenderBatchActive();
            let image = rl::LoadImageFromScreen();
            let saved = rl::ExportImage(image, file.as_ptr());
            rl::UnloadImage(image);
            assert!(saved, "could not export {path}");
        }
        rl::EndDrawing();
    }
}

fn size() -> Option<(i32, i32)> {
    let value = std::env::var("ELEMENT_WINDOW").ok()?;
    let (w, h) = value.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

// Reproducible Chapter 1 tour for capture verification:
// frame ~100: Opening Still Ring (short 1-slot ink HUD, oblique standing stones)
// frame ~260: Stagnant shallow creek + Dewling + oblique fallen-log seesaw + full-screen breeze & petals
// frame ~430: Cliff Spring Water Awakening (animated 2-slot brush HUD + seamless Water merge + flowing waterfall!)
fn tour(frame: usize) -> ActionInput {
    let (move_x, move_y) = match frame {
        215..=260 => (-0.92, -0.35),
        261..=320 => (-0.75, -0.55),
        _ => (0., 0.),
    };
    ActionInput {
        move_x,
        move_y,
        jump_pressed: matches!(frame, 232 | 290),
        ..Default::default()
    }
}

fn demo_input(frame: usize) -> ActionInput {
    let (move_x, move_y) = match frame {
        15..=74 => (1., 0.045),
        75..=115 => (-0.55, -1.),
        116..=153 => (-0.52, -1.),
        167..=240 => (0.55, 1.),
        241..=299 => (-1., 0.24),
        _ => (0., 0.),
    };
    ActionInput {
        move_x,
        move_y,
        jump_pressed: matches!(frame, 208 | 293),
        ..Default::default()
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--film") {
        cinema::run();
        return;
    }
    let capture = std::env::var("ELEMENT_CAPTURE").ok();
    let capture_shot = std::env::var("HERO_SHOT").ok();
    let frame = std::env::var("HERO_FRAME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(35);
    let mut replay: Option<fn(usize) -> ActionInput> = std::env::args().find_map(|arg| match arg.as_str() {
        "--tour" => Some(tour as fn(usize) -> ActionInput),
        "--field" => Some(demo_input as fn(usize) -> ActionInput),
        _ => None,
    });
    let kms = cfg!(feature = "gizlet-os");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !kms && !cfg!(target_os = "emscripten") {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }
    unsafe {
        rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_WARNING as i32);
        rl::SetConfigFlags(flags);
        let (w, h) = if kms { (0, 0) } else { size().unwrap_or((1152, 720)) };
        rl::InitWindow(w, h, c"Elements  /  Chapter 1".as_ptr());
        assert!(
            rl::IsWindowReady() && rl::rlGetShaderIdDefault() != 0,
            "3D window unavailable"
        );
        rl::SetExitKey(0);
        if !kms {
            rl::SetWindowMinSize(320, 240);
        }
        rl::SetTargetFPS(60);
    }
    let audio = capture.is_none()
        && std::env::var("ELEMENT_MUTE").as_deref() != Ok("1")
        && unsafe {
            rl::InitAudioDevice();
            rl::IsAudioDeviceReady()
        };
    {
        let mut sounds = audio.then(|| sound::Sounds::with_ambience(false));
        let mut controls = Controls::new();
        let garden = garden::Garden::new();
        let water_fx = water_fx::WaterFx::new();
        let actor = actor::Actor::new();
        let mut hero = Hero::new();
        let mut env = Environment::new();
        let mut story = Story::new();

        if let Some(path) = capture {
            // Optional staged verification shots for Chapter 1 scenes.
            if let Some(shot) = capture_shot.as_deref() {
                match shot {
                    "ring" => {
                        // Zone 1: Stone Still Ring (short 1-slot ink HUD, oblique standing stones, petals).
                        story.skip_opening(&hero);
                        env.trigger_breeze();
                    }
                    "archway" => {
                        // Zone 2: Oblique Three-Boulder Archway, unlit stone lanterns & Hidden B pebble spiral!
                        hero.x = 7.6;
                        hero.z = 3.4;
                        hero.camera = [7.6, hero.floor(), 3.4];
                        story.skip_opening(&hero);
                    }
                    "root_forest" => {
                        // Zone 4: East Root-Canopy Moss Forest with ancient trunks, arching roots & Hardwood Wedge!
                        hero.x = scene::ROOT_HOLLOW_POS.0 - 1.4;
                        hero.z = scene::ROOT_HOLLOW_POS.1 + 1.2;
                        hero.camera = [hero.x, hero.floor(), hero.z];
                        story.skip_opening(&hero);
                        env.trigger_breeze();
                    }
                    "seesaw_dewling" => {
                        // Zone 3/5: Oblique Fallen-Log Seesaw + Dewling + stagnant shallow creek + carried wedge!
                        hero.x = -5.2;
                        hero.z = 2.6;
                        hero.camera = [-5.8, 0.25, 1.8];
                        story.skip_opening(&hero);
                        story.carried = story::CarriedProp::HardwoodWedge;
                        story.stone1_pushed = true;
                        story.stone1_slide = 1.0;
                        story.stone2_slide = 1.0;
                        story.beat = story::Beat::StoneStepped;
                        env.trigger_breeze();
                    }
                    "sw_cove" => {
                        // Zone 6a + Hidden C: SW Dry Stone-Arch Cove, Pierced Resonant Stone & Moss-Shell Critter!
                        hero.x = scene::SW_COVE_CENTER.0 + 2.2;
                        hero.z = scene::SW_COVE_CENTER.1 - 1.4;
                        hero.camera = [hero.x - 0.6, hero.floor(), hero.z];
                        story.skip_opening(&hero);
                    }
                    "resonance_pillars" => {
                        // Zone 6b: Twin Resonant Standing Pillars, socket pedestal & Cliff Blockage boulders!
                        hero.x = scene::RESONANCE_PILLAR_POS.0 - 0.6;
                        hero.z = scene::RESONANCE_PILLAR_POS.1 + 1.1;
                        hero.camera = [hero.x, hero.floor(), hero.z - 0.8];
                        story.skip_opening(&hero);
                        story.carried = story::CarriedProp::ResonantStone;
                    }
                    "cliff_overlook" => {
                        // Zone 6c: High Cliff Overlook, brimming Upper Spring Pool, log trough & Hidden A/D!
                        hero.x = -4.1;
                        hero.z = -12.2;
                        hero.camera = [-6.2, 2.05, -12.6];
                        story.skip_opening(&hero);
                        story.resonance_unlocked = true;
                        story.beat = story::Beat::ResonanceOpened;
                    }
                    "water_unlock" => {
                        // Seamless Chapter 2 handoff: Water awakened in Upper Cliff Pool + roaring waterfall & wheel!
                        hero.x = scene::UPPER_POOL_X;
                        hero.z = scene::UPPER_POOL_Z;
                        hero.camera = [-9.4, 1.85, -11.4];
                        story.skip_opening(&hero);
                        story.dam_open = true;
                        env.water_flow = 1.0;
                    }
                    _ => {}
                }
            }
            let sequence = path.contains("{frame}");
            for i in 0..=frame {
                let raw = replay.map_or_else(Default::default, |f| f(i));
                let any_move = raw.move_x != 0. || raw.move_y != 0. || raw.jump_pressed;
                let action = if story.is_input_locked() {
                    Default::default()
                } else {
                    align_input(raw)
                };
                hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
                env.step(1. / 60., &mut hero, action, |_| {});
                story.step(1. / 60., &mut hero, &mut env, any_move, &mut |_| {});
                if sequence && i % 2 == 0 {
                    let filename = path.replace("{frame}", &format!("{:04}", i / 2));
                    draw(&hero, &env, &story, &garden, &water_fx, &actor, Some(&filename));
                }
            }
            if !sequence {
                draw(&hero, &env, &story, &garden, &water_fx, &actor, Some(&path));
            }
        } else {
            let mut tick = 0;
            while !unsafe { rl::WindowShouldClose() } {
                let dt = unsafe { rl::GetFrameTime() }.clamp(0., 0.05);
                controls.poll(dt, unsafe { rl::GetTime() });
                let input = controls.sample_action();
                let any_move = input.move_x != 0. || input.move_y != 0. || input.jump_pressed;
                if tick >= 1110
                    || any_move
                    || input.mold_pressed
                    || input.fuse_pressed
                    || input.next_elem_pressed
                    || input.prev_elem_pressed
                    || input.pause_pressed
                    || input.restart_pressed
                {
                    replay = None;
                }
                if input.restart_pressed {
                    story = Story::new();
                }
                let raw = replay.map_or(input, |f| f(tick));
                let action = if story.is_input_locked() {
                    ActionInput {
                        pause_pressed: raw.pause_pressed,
                        restart_pressed: raw.restart_pressed,
                        ..Default::default()
                    }
                } else {
                    align_input(raw)
                };
                let dt = if replay.is_some() { 1. / 60. } else { dt };
                hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
                env.step(dt, &mut hero, action, |effect| {
                    if let Some(sound) = &sounds {
                        sound.play(effect);
                    }
                });
                story.step(dt, &mut hero, &mut env, any_move, &mut |effect| {
                    if let Some(sound) = &sounds {
                        sound.play(effect);
                    }
                });
                if let Some(sound) = &mut sounds {
                    sound.update_ambience(!hero.paused, story.ambient_level, dt);
                    if env.take_breeze_started() {
                        sound.play_breeze(0.86);
                    }
                }
                draw(&hero, &env, &story, &garden, &water_fx, &actor, None);
                tick += 1;
            }
        }
    }
    unsafe {
        if audio {
            rl::CloseAudioDevice();
        }
        rl::CloseWindow();
    }
}
