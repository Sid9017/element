//! Elements (元素): a wordless, LocoRoco-inspired 2D fluid physics puzzle-platformer
//! built on the Gizlet Rust + raylib architecture.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: progress directory (`./save` or platform app support dir).
//! - `ELEMENT_WINDOW=WxH`: desktop window size (default 960x720).
//! - `ELEMENT_CAPTURE=FILE.png` with `ELEMENT_SCENE` (`icon`, `cover`, `title`,
//!   `stage1_water`, `stage2_wind`, `stage3_fire`, `stage4_clay`,
//!   `stage5_workshop`, `stage6_rainbow`): render one frame to PNG and exit cleanly.

mod app;
mod gfx;
mod input;
mod levels;
mod model;
mod render;
mod save;
mod sound;
mod world;

use app::{App, Screen};
use model::{Element, Form, PlacedShape, ShapeKind};
use raylib_sys::{self as ffi, ConfigFlags as F};
use std::ffi::CString;

const KMS: bool = cfg!(feature = "gizlet-os");

#[cfg(target_os = "emscripten")]
fn browser_framebuffer() -> (i32, i32) {
    unsafe extern "C" {
        fn el_screen_pixels(axis: i32) -> i32;
    }
    unsafe { (el_screen_pixels(0), el_screen_pixels(1)) }
}

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--check-install") {
        let mut w = world::World::new(0);
        for _ in 0..160 {
            w.update(
                1.0 / 60.0,
                input::ActionInput {
                    move_x: 1.0,
                    ..Default::default()
                },
            );
        }
        assert!(w.player.has_element(Element::Water));
        println!("Elements check passed: learned Water and flowed to x={:.0}.", w.player.x);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("element {version}");
        return;
    }

    let capture = std::env::var("ELEMENT_CAPTURE").ok();
    let asked = env_size("ELEMENT_WINDOW");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS && !cfg!(target_os = "emscripten") {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }

    let batch = unsafe {
        ffi::SetTraceLogLevel(if KMS {
            ffi::TraceLogLevel::LOG_INFO
        } else {
            ffi::TraceLogLevel::LOG_ERROR
        } as i32);
        ffi::SetConfigFlags(flags);
        #[cfg(not(target_os = "emscripten"))]
        let (w, h) = if KMS { (0, 0) } else { asked.unwrap_or((960, 720)) };
        #[cfg(target_os = "emscripten")]
        let (w, h) = browser_framebuffer();
        ffi::InitWindow(w, h, c"Elements".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("element: failed to open graphics window");
            std::process::exit(1);
        }
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 2048));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS && !cfg!(target_os = "emscripten") {
            ffi::SetWindowMinSize(320, 240);
        }
        batch
    };

    let audio = capture.is_none()
        && std::env::var("ELEMENT_MUTE").map_or(true, |v| v != "1")
        && unsafe {
            ffi::InitAudioDevice();
            ffi::IsAudioDeviceReady()
        };

    let mut controls = input::Controls::new();
    let mut app = App::new(save::Save::load(), audio);

    let mut frames_left = capture.as_ref().map(|_| setup_capture(&mut app));

    let start = unsafe { ffi::GetTime() };
    #[cfg(target_os = "emscripten")]
    let mut framebuffer = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    #[cfg(target_os = "emscripten")]
    let mut reported_screen = None;

    while !unsafe { ffi::WindowShouldClose() } {
        #[cfg(target_os = "emscripten")]
        {
            let next = browser_framebuffer();
            if next != framebuffer {
                unsafe { ffi::SetWindowSize(next.0, next.1) };
                framebuffer = next;
            }
        }

        let dt = if capture.is_some() {
            1.0 / 60.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.05)
        };
        let now = unsafe { ffi::GetTime() } - start;
        controls.poll(dt, now);

        if capture.is_none() {
            app.update(dt, &controls);
        }

        #[cfg(target_os = "emscripten")]
        if reported_screen != Some((app.screen, app.paused)) {
            unsafe extern "C" {
                fn emscripten_run_script(script: *const std::ffi::c_char);
            }
            let script = CString::new(format!("globalThis.elScreen('{:?}', {})", app.screen, app.paused)).unwrap();
            unsafe { emscripten_run_script(script.as_ptr()) };
            reported_screen = Some((app.screen, app.paused));
        }

        render::draw_app(&app);

        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let img = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(img, c.as_ptr());
                    }
                    ffi::UnloadImage(img);
                }
                break;
            }
        }
    }

    drop(app);
    unsafe {
        if audio {
            ffi::CloseAudioDevice();
        }
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch);
        ffi::CloseWindow();
    }
}

fn setup_capture(app: &mut App) -> u32 {
    let scene = std::env::var("ELEMENT_SCENE").unwrap_or_else(|_| "cover".into());
    app.time = 1.4;
    match scene.as_str() {
        "icon" => {
            app.screen = Screen::Icon;
        }
        "cover" => {
            app.screen = Screen::Cover;
        }
        "title" => {
            app.screen = Screen::Title;
            app.title_player_x = -18.0;
        }
        "stage1_water" => {
            app.start_stage(0);
            if let Some(ref mut w) = app.world {
                w.player.unlocked_elements = Element::Water.bit();
                w.player.form = Form::Water;
                w.player.radius = 12.0;
                w.player.x = 465.0;
                w.player.y = 403.0;
                w.cam_x = 185.0;
                w.time = 2.1;
                w.spawn_burst(450.0, 402.0, model::ParticleKind::Water, 14, 90.0);
            }
        }
        "stage2_wind" => {
            app.start_stage(1);
            if let Some(ref mut w) = app.world {
                w.player.unlocked_elements = Element::Water.bit() | Element::Wind.bit();
                w.player.form = Form::Wind;
                w.player.radius = 22.0;
                w.player.x = 570.0;
                w.player.y = 250.0;
                w.cam_x = 240.0;
                w.time = 2.4;
            }
        }
        "stage3_fire" => {
            app.start_stage(2);
            if let Some(ref mut w) = app.world {
                w.player.unlocked_elements = Element::Water.bit() | Element::Wind.bit() | Element::Fire.bit();
                w.player.form = Form::Blaze;
                w.player.radius = 25.0;
                w.player.x = 910.0;
                w.player.y = 392.0;
                w.cam_x = 640.0;
                w.time = 2.8;
                w.spawn_burst(925.0, 385.0, model::ParticleKind::Blaze, 20, 120.0);
            }
        }
        "stage4_clay" => {
            app.start_stage(3);
            if let Some(ref mut w) = app.world {
                w.player.unlocked_elements =
                    Element::Water.bit() | Element::Wind.bit() | Element::Fire.bit() | Element::Earth.bit();
                w.player.unlocked_shapes = ShapeKind::Stairs.bit() | ShapeKind::Bridge.bit();
                w.player.selected_shape = Some(ShapeKind::Bridge);
                w.player.form = Form::Ceramic;
                w.player.radius = 22.0;
                w.player.x = 1585.0;
                w.player.y = 328.0;
                w.placed_shapes.push(PlacedShape {
                    kind: ShapeKind::Bridge,
                    x: 1458.0,
                    y: 374.0,
                    ceramic: true,
                    health: 1.0,
                    collapsed: false,
                    collapse_timer: 0.0,
                    bake_flash: 0.35,
                });
                w.level.npcs[1].x = 1442.0;
                w.level.npcs[1].y = 325.0;
                w.cam_x = 1170.0;
                w.time = 3.0;
            }
        }
        "stage5_workshop" => {
            app.start_stage(4);
            if let Some(ref mut w) = app.world {
                w.player.unlocked_shapes |= ShapeKind::Gear.bit();
                w.player.selected_shape = Some(ShapeKind::Gear);
                w.player.form = Form::Ceramic;
                w.player.radius = 22.0;
                w.player.x = 590.0;
                w.player.y = 406.0;
                w.level.switches[0].activated = true;
                w.level.wind_zones[0].active = true;
                w.cam_x = 340.0;
                w.time = 3.2;
            }
        }
        "stage6_rainbow" => {
            app.start_stage(5);
            if let Some(ref mut w) = app.world {
                w.player.form = Form::Blaze;
                w.player.radius = 25.0;
                w.player.x = 1710.0;
                w.player.y = 260.0;
                if let Some(ref mut boss) = w.level.boss {
                    boss.cores[0].purified = true;
                    boss.cores[1].purified = true;
                }
                w.color_restore = 0.68;
                w.cam_x = 1480.0;
                w.time = 3.5;
                w.spawn_burst(1840.0, 260.0, model::ParticleKind::Rainbow, 24, 150.0);
            }
        }
        _ => {
            app.screen = Screen::Title;
        }
    }
    4
}
