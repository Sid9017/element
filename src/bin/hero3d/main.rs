//! Fixed-angle 3D fluid character & Chapter 1 winding single-spine valley for Elements.
mod actor;
mod cinema;
mod encounters;
mod garden;
mod gouache;
mod gpu;
mod hud;
#[allow(dead_code)]
#[path = "../../input.rs"]
mod input;
mod morph;
mod physics;
#[allow(dead_code)]
#[path = "../../save.rs"]
mod save;
mod scene;
use physics::Environment;
mod sim;
#[path = "../../sound.rs"]
mod sound;
mod story;
mod vfx;
mod water_fx;
mod wpe;

use input::{ActionInput, Controls};
use raylib_sys::{self as rl, Camera3D, CameraProjection, ConfigFlags as F, Vector3 as V};
use save::Save;
use sim::Hero;
use std::ffi::CString;
use story::Story;

// Lower pitch (~36.7° downward), wider 22° perspective FOV for crisp depth,
// and an ~18° horizontal oblique tilt looking from SE toward NW.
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
    gouache: &mut gouache::GouachePipeline,
    water_fx: &water_fx::WaterFx,
    vfx_fx: &mut vfx::VfxRenderer,
    actor: &actor::Actor,
    cutout_strength: &mut f32,
    dt: f32,
    capture: Option<&str>,
) {
    unsafe {
        let w = rl::GetScreenWidth().max(1) as f32;
        let h = rl::GetScreenHeight().max(1) as f32;
        let rw = rl::GetRenderWidth().max(1) as f32;
        let rh = rl::GetRenderHeight().max(1) as f32;
        let dpi_scale = if cfg!(target_os = "macos") { (rw / w).max(1.0) } else { 1.0 };

        let dir = story.camera_directive(hero);
        let (cam, view_h) = camera(dir.target, dir.zoom, w / h);

        // PASS 1 & 2: Moving 2048x2048 directional shadow map + screen-space G-buffer (normal + linear depth)
        gouache.prepare_frame(cam.target, hero, story);
        let cutout_target = gouache.hero_occlusion_target(hero, cam.position);
        if capture.is_some() {
            *cutout_strength = cutout_target;
        } else {
            let alpha_step = 1.0 - (-10.0 * dt.max(1.0 / 120.0)).exp();
            *cutout_strength += (cutout_target - *cutout_strength) * alpha_step;
            if *cutout_strength < 0.002 && cutout_target == 0.0 {
                *cutout_strength = 0.0;
            }
        }
        let cutout = *cutout_strength;
        gouache.render_shadow_pass(cam.target, garden.props_mesh());
        gouache.render_gbuf_pass(cam, hero, cutout, garden.ground_mesh(), garden.props_mesh());

        // PASS 3: Full 3D Matte Gouache world pass (terrain, grass, 28 Tripo hero GLBs, story, water FX, hero, petals)
        let use_tripo = gouache.has_tripo_props();
        gouache.begin_scene_pass(cam);
        garden.draw(hero, env, view_h * w / h, view_h, cam.position, cam.target, gouache, cutout);
        gouache.draw_tripo_props(cam.position, cam.target, hero, cutout, hero.time);
        story.draw(hero, use_tripo);
        water_fx.draw(hero, cam.position, env.water_flow, use_tripo);
        actor.draw(hero, env, cam.position);
        vfx_fx.draw(hero, env, story, cam.position, cam.target);
        garden::petals(hero, env, cam.position);
        // PASS 3b: Smooth local translucent foreground terrain & prop veil whenever foreground geometry blocks Hero!
        if cutout > 0.004 {
            garden.draw_cutout_overlay(hero, cam.target, view_h * w / h, view_h, cutout);
            gouache.draw_tripo_cutout_overlay(cam.position, cam.target, hero, cutout, hero.time);
        }
        gouache.end_scene_pass();

        // PASS 4: Matte Gouache Storybook post-process (delicate micro-silhouette + vignette + ACES) + sharp HUD
        rl::BeginDrawing();
        rl::ClearBackground(rl::Color::BLACK);
        gouache.present_post_pass(dpi_scale);
        if cfg!(target_os = "macos") {
            hud::draw(hero, story.encounters.carried, cam, rw, rh, dpi_scale);
            hud::draw_fast_travel(story, rw, rh);
        } else {
            hud::draw(hero, story.encounters.carried, cam, w, h, 1.0);
            hud::draw_fast_travel(story, w, h);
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

#[cfg(target_os = "emscripten")]
fn browser_framebuffer() -> (i32, i32) {
    unsafe extern "C" {
        fn el_screen_pixels(axis: i32) -> i32;
    }
    unsafe { (el_screen_pixels(0), el_screen_pixels(1)) }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("element {version}");
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--check-install") {
        let mut hero = Hero::new();
        let x0 = hero.x;
        for _ in 0..24 {
            hero.step(
                1. / 60.,
                ActionInput {
                    move_x: 1.,
                    ..Default::default()
                },
                |_| {},
            );
        }
        assert!(hero.x > x0 + 0.5);
        println!("element 3d check passed: moved to x={:.2}.", hero.x);
        return;
    }
    if std::env::args().any(|arg| arg == "--film") {
        cinema::run();
        return;
    }
    let all_forms = std::env::args().any(|arg| arg == "--all-forms");
    let bgm_path = {
        let mut args = std::env::args().skip(1);
        let mut cli_bgm = None;
        while let Some(arg) = args.next() {
            if arg == "--bgm" {
                cli_bgm = args.next();
                break;
            } else if let Some(val) = arg.strip_prefix("--bgm=") {
                cli_bgm = Some(val.to_string());
                break;
            }
        }
        // BGM disabled by default (wind-only ambience); still opt-in via `--bgm` or `ELEMENT_BGM`.
        cli_bgm.or_else(|| std::env::var("ELEMENT_BGM").ok().filter(|v| !v.is_empty()))
    };
    let capture = std::env::var("ELEMENT_CAPTURE").ok();
    let capture_shot = std::env::var("HERO_SHOT").ok();
    let frame = std::env::var("HERO_FRAME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(35);
    let mut replay: Option<fn(usize) -> ActionInput> = std::env::args().find_map(|arg| match arg.as_str() {
        "--tour" => Some(tour as fn(usize) -> ActionInput),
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
        #[cfg(not(target_os = "emscripten"))]
        let (w, h) = if kms { (0, 0) } else { size().unwrap_or((1152, 720)) };
        #[cfg(target_os = "emscripten")]
        let (w, h) = browser_framebuffer();
        rl::InitWindow(w, h, c"Elements".as_ptr());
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
        let mut sounds = audio.then(|| sound::Sounds::with_ambience_and_bgm(false, bgm_path.as_deref()));
        let mut controls = Controls::new();
        let mut gouache = gouache::GouachePipeline::new();
        let garden = garden::Garden::new(gouache.has_tripo_props());
        let water_fx = water_fx::WaterFx::new();
        let mut vfx_fx = vfx::VfxRenderer::new();
        let actor = actor::Actor::new();
        let mut hero = Hero::new();
        if all_forms {
            hero.unlocked_forms = 5;
            hero.hud_brush_span = 5.0;
        }
        let mut env = Environment::new();
        let mut save_data = Save::load();
        let mut story = Story::new();
        if capture.is_none() {
            story.restore_from_save(&save_data, Some(&mut hero));
        }
        if all_forms {
            story.skip_opening(&hero);
        }

        if let Some(path) = capture {
            if let Some(shot) = capture_shot.as_deref() {
                match shot {
                    "ring" => {
                        story.skip_opening(&hero);
                    }
                    "mushrooms" => {
                        let (mx, mz) = encounters::MUSHROOMS[0];
                        hero.teleport_to(mx - 1.2, mz + 0.8);
                        story.skip_opening(&hero);
                        story.encounters.shrooms[0].ring_age = 0.02;
                    }
                    "pebble" => {
                        let (px, pz) = encounters::PEBBLE_POS[0];
                        hero.teleport_to(px - 0.9, pz + 0.9);
                        story.skip_opening(&hero);
                    }
                    "bud" => {
                        let (bx, bz) = encounters::BRITTLE_POD_POS;
                        hero.teleport_to(bx + 1.4, bz + 1.0);
                        story.skip_opening(&hero);
                    }
                    "lantern1" => {
                        let (lx, lz) = scene::LANTERN_POS[0];
                        hero.teleport_to(lx + 0.6, lz + 0.85);
                        story.lanterns_lit[0] = true;
                        story.lantern_glow[0] = 1.0;
                        story.near_lit_lantern = Some(0);
                        story.skip_opening(&hero);
                    }
                    "cliff_occlude" => {
                        hero.teleport_to(35.0, 32.8);
                        story.lanterns_lit[0] = true;
                        story.lantern_glow[0] = 1.0;
                        story.encounters.carried = encounters::CarriedProp::FlatStone;
                        story.skip_opening(&hero);
                    }
                    "seesaw_dewling" => {
                        hero.teleport_to(encounters::SEESAW_NEAR.0, encounters::SEESAW_NEAR.1);
                        story.skip_opening(&hero);
                        story.encounters.carried = encounters::CarriedProp::HardwoodWedge;
                    }
                    "root_forest" => {
                        hero.teleport_to(scene::ROOT_HOLLOW_POS.0 - 1.8, scene::ROOT_HOLLOW_POS.1 + 1.4);
                        story.skip_opening(&hero);
                    }
                    "sw_cove" => {
                        hero.teleport_to(scene::SW_COVE_CENTER.0 + 2.4, scene::SW_COVE_CENTER.1 - 1.2);
                        story.skip_opening(&hero);
                    }
                    "boss_gate" => {
                        hero.teleport_to(encounters::MOTH_POS.0, encounters::MOTH_POS.1 + 1.2);
                        story.skip_opening(&hero);
                    }
                    "chimes" => {
                        let (cx, cz) = encounters::CHIME_POS[1];
                        hero.teleport_to(cx, cz + 1.8);
                        story.skip_opening(&hero);
                    }
                    "fissure" => {
                        let (fx, fz) = encounters::FISSURE_POS;
                        hero.teleport_to(fx + 0.6, fz + 1.6);
                        story.skip_opening(&hero);
                    }
                    "waterwheel" => {
                        let (wx, wz) = scene::WHEEL_PLUNGE;
                        hero.teleport_to(wx - 2.6, wz + 0.4);
                        story.skip_opening(&hero);
                    }
                    "cliff_finale" => {
                        let (lx, lz) = scene::LANTERN_POS[7];
                        hero.teleport_to(lx - 0.5, lz + 0.5);
                        story.skip_opening(&hero);
                    }
                    _ => {}
                }
            }
            let mut cutout_strength = 0.0_f32;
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
                story.step(1. / 60., &mut hero, &mut env, any_move, None, &mut |_| {});
                if sequence && i % 2 == 0 {
                    let filename = path.replace("{frame}", &format!("{:04}", i / 2));
                    draw(&hero, &env, &story, &garden, &mut gouache, &water_fx, &mut vfx_fx, &actor, &mut cutout_strength, 1. / 60., Some(&filename));
                }
            }
            if !sequence {
                draw(&hero, &env, &story, &garden, &mut gouache, &water_fx, &mut vfx_fx, &actor, &mut cutout_strength, 1. / 60., Some(&path));
            }
        } else {
            #[cfg(target_os = "emscripten")]
            let mut framebuffer = unsafe { (rl::GetScreenWidth(), rl::GetScreenHeight()) };
            #[cfg(target_os = "emscripten")]
            let mut reported_screen = false;
            let mut tick = 0;
            let mut cutout_strength = 0.0_f32;
            while !unsafe { rl::WindowShouldClose() } {
                #[cfg(target_os = "emscripten")]
                {
                    let next = browser_framebuffer();
                    if next != framebuffer {
                        unsafe { rl::SetWindowSize(next.0, next.1) };
                        framebuffer = next;
                    }
                    if !reported_screen {
                        unsafe extern "C" {
                            fn emscripten_run_script(script: *const std::ffi::c_char);
                        }
                        unsafe { emscripten_run_script(c"globalThis.elScreen('Playing', false)".as_ptr()) };
                        reported_screen = true;
                    }
                }
                let dt = unsafe { rl::GetFrameTime() }.clamp(0., 0.05);
                controls.poll(dt, unsafe { rl::GetTime() });
                let input = controls.sample_action();
                let any_move = input.move_x != 0. || input.move_y != 0. || input.jump_pressed;
                if tick >= 1110
                    || any_move
                    || input.mold_pressed
                    || input.fuse_pressed
                    || input.cycle_shape_pressed
                    || input.pause_pressed
                    || input.restart_pressed
                {
                    replay = None;
                }
                if input.restart_pressed {
                    // Restart cleanly at the most recently ignited Stone Lantern checkpoint!
                    story.respawn_at_checkpoint(&mut hero);
                    if all_forms {
                        hero.unlocked_forms = 5;
                        hero.hud_brush_span = 5.0;
                    }
                }
                let raw = replay.map_or(input, |f| f(tick));
                let dt = if replay.is_some() { 1. / 60. } else { dt };

                let ui_consumed = story.handle_ui_input(dt, raw, &mut hero, &mut |effect| {
                    if let Some(sound) = &sounds {
                        sound.play(effect);
                    }
                });

                let action = if ui_consumed || story.is_input_locked() {
                    ActionInput {
                        pause_pressed: raw.pause_pressed,
                        ..Default::default()
                    }
                } else {
                    align_input(ActionInput {
                        restart_pressed: false,
                        ..raw
                    })
                };
                hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
                env.step(dt, &mut hero, action, |effect| {
                    if let Some(sound) = &sounds {
                        sound.play(effect);
                    }
                });
                story.step(
                    dt,
                    &mut hero,
                    &mut env,
                    any_move,
                    Some(&mut save_data),
                    &mut |effect| {
                        if let Some(sound) = &sounds {
                            sound.play(effect);
                        }
                    },
                );
                if let Some(sound) = &mut sounds {
                    sound.update_ambience(!hero.paused, story.ambient_level, dt);
                    if env.take_breeze_started() {
                        sound.play_breeze(0.86);
                    }
                }
                draw(&hero, &env, &story, &garden, &mut gouache, &water_fx, &mut vfx_fx, &actor, &mut cutout_strength, dt, None);
                tick += 1;
            }
            // Persist final modified world state (including resting buds, puzzles, and hero pos) cleanly on exit!
            story.write_to_save(&hero, &mut save_data);
            save_data.store();
        }
    }
    unsafe {
        if audio {
            rl::CloseAudioDevice();
        }
        rl::CloseWindow();
    }
}
