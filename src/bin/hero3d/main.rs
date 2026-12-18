//! Fixed-angle 3D fluid character study for Elements. Run with scripts/dev.sh hero3d.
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

use input::{ActionInput, Controls};
use raylib_sys::{self as rl, Camera3D, CameraProjection, ConfigFlags as F, Vector3 as V};
use sim::Hero;
use std::ffi::CString;

// The camera translates only. Projected screen up is (0, 0.66, -0.75).
fn camera(hero: &Hero, aspect: f32) -> Camera3D {
    let [x, y, z] = hero.camera;
    let target = V::new(x, y + 0.38, z);
    Camera3D {
        position: target + V::new(0., 15., 13.2),
        target,
        up: V::new(0., 1., 0.),
        fovy: (8.2 - hero.zoom * 4.6) * (1.15 / aspect).clamp(1., 2.),
        projection: CameraProjection::CAMERA_ORTHOGRAPHIC as i32,
    }
}

fn draw(hero: &Hero, env: &Environment, garden: &garden::Garden, actor: &actor::Actor, capture: Option<&str>) {
    unsafe {
        let w = rl::GetScreenWidth().max(1) as f32;
        let h = rl::GetScreenHeight().max(1) as f32;
        rl::BeginDrawing();
        rl::ClearBackground(rl::Color::new(98, 164, 96, 255));
        let cam = camera(hero, w / h);
        rl::BeginMode3D(cam);
        rl::rlDisableBackfaceCulling();
        garden.draw(hero, env, cam.fovy * w / h, cam.fovy);
        actor.draw(hero, env);
        garden::petals(hero, env);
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

// Fixed input frames make captures reproducible without synthesizing OS key events.
fn tour(frame: usize) -> ActionInput {
    let (move_x, move_y) = match frame {
        90..=164 => (-1., -0.32),
        165..=190 => (-1., 0.),
        218..=283 => (1., 0.65),
        305..=350 => (1., -0.3),
        394..=426 => (0.4, 1.),
        490..=537 => (-1., 0.),
        _ => (0., 0.),
    };
    ActionInput {
        move_x,
        move_y,
        jump_pressed: matches!(frame, 102 | 124 | 224 | 316 | 339 | 415 | 491),
        jump_held: (310..367).contains(&frame),
        next_elem_pressed: matches!(frame, 181 | 289 | 379 | 466 | 553),
        mold_pressed: matches!(frame, 38 | 85 | 555),
        ..Default::default()
    }
}

// Reproducible south-to-north and return crossings, including a jump
// against the lintel, the stream bank and a full scorch/regrowth cycle.
fn demo_input(frame: usize) -> ActionInput {
    let (move_x, move_y) = match frame {
        15..=74 => (1., 0.045),
        75..=115 => (-0.55, -1.),
        116..=153 => (-0.52, -1.),
        167..=240 => (0.55, 1.),
        241..=299 => (-1., 0.24),
        300..=321 => (-0.19, -1.),
        322..=407 => (-1., 0.),
        434..=499 => (1., 0.4),
        530..=579 => (1., 0.18),
        600..=625 => (-0.68, 1.),
        681..=709 => (-1., 0.),
        740..=771 => (1., 0.),
        817..=836 => (0., -1.),
        _ => (0., 0.),
    };
    ActionInput {
        move_x,
        move_y,
        jump_pressed: matches!(frame, 208 | 293 | 395 | 451 | 689 | 744 | 825),
        prev_elem_pressed: matches!(frame, 503 | 512),
        fuse_pressed: matches!(frame, 587 | 799 | 889),
        next_elem_pressed: matches!(frame, 647 | 657),
        mold_pressed: matches!(frame, 333 | 463 | 593 | 784),
        jump_held: (689..763).contains(&frame),
        ..Default::default()
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--film") {
        cinema::run();
        return;
    }
    let capture = std::env::var("ELEMENT_CAPTURE").ok();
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
        rl::InitWindow(w, h, c"Elements  /  Hero 3D".as_ptr());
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
        let sounds = audio.then(|| sound::Sounds::new(false));
        let mut controls = Controls::new();
        let garden = garden::Garden::new();
        let actor = actor::Actor::new();
        let mut hero = Hero::new();
        let mut env = Environment::new();
        if let Some(path) = capture {
            let sequence = path.contains("{frame}");
            for i in 0..=frame {
                env.step(1. / 60., &mut hero, replay.map(|f| f(i)).unwrap_or_default(), |_| {});
                if sequence && i % 2 == 0 {
                    let filename = path.replace("{frame}", &format!("{:04}", i / 2));
                    draw(&hero, &env, &garden, &actor, Some(&filename));
                }
            }
            if !sequence {
                draw(&hero, &env, &garden, &actor, Some(&path));
            }
        } else {
            let mut tick = 0;
            while !unsafe { rl::WindowShouldClose() } {
                let dt = unsafe { rl::GetFrameTime() }.clamp(0., 0.05);
                controls.poll(dt, unsafe { rl::GetTime() });
                let input = controls.sample_action();
                if tick >= 1110
                    || input.move_x != 0.
                    || input.move_y != 0.
                    || input.jump_pressed
                    || input.mold_pressed
                    || input.fuse_pressed
                    || input.next_elem_pressed
                    || input.prev_elem_pressed
                    || input.pause_pressed
                    || input.restart_pressed
                {
                    replay = None;
                }
                let action = replay.map_or(input, |f| f(tick));
                let dt = if replay.is_some() { 1. / 60. } else { dt };
                env.step(dt, &mut hero, action, |effect| {
                    if let Some(sound) = &sounds {
                        sound.play(effect);
                    }
                });
                draw(&hero, &env, &garden, &actor, None);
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
