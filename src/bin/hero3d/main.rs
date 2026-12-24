//! Fixed-angle 3D fluid character & Chapter 1 winding single-spine valley for Elements.
mod actor;
mod assets;
mod boulder;
mod cinema;
mod encounters;
mod flat;
mod garden;
mod glb;
mod gouache;
mod gpu;
mod hud;
#[allow(dead_code)]
#[path = "../../input.rs"]
mod input;
mod jobs;
mod meadow;
mod morph;
mod pace;
mod physics;
mod prompts;
mod quality;
#[allow(dead_code)]
#[path = "../../save.rs"]
mod save;
mod scene;
use physics::Environment;
mod sim;
#[path = "../../sound.rs"]
mod sound;
mod story;
mod tread;
mod vfx;
mod water_fx;
mod wisp;
mod world_spec;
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
    let base_dist = (view_h * 0.5) / (fovy_deg.to_radians() * 0.5).tan();
    let dir = V::new(CAM_DIR_X, CAM_DIR_Y, CAM_DIR_Z).normalize();

    // Keep exact fixed viewing direction `dir` (zero angle drift!), while ensuring the camera lens
    // and its 1.0m near-clip frustum NEVER clip underground into steep mountain ridges behind Hero!
    let clearance_at = |d: f32| -> f32 {
        let p = target + dir * d;
        let mut max_g = scene::rough_terrain(p.x, p.z);
        for &(ox, oz) in &[(-1.6_f32, 0.0_f32), (1.6, 0.0), (0.0, -1.6), (0.0, 1.6)] {
            max_g = max_g.max(scene::rough_terrain(p.x + ox, p.z + oz));
        }
        p.y - max_g
    };

    let mut dist = base_dist;
    const MIN_CAM_CLEARANCE: f32 = 3.2;
    if clearance_at(dist) < MIN_CAM_CLEARANCE {
        // March further back along the EXACT SAME fixed viewing ray `dir` until the camera lens
        // clears all mountain ridges cleanly, adjusting `fovy` optically to keep exact screen framing (`view_h`)!
        for step in 1..=140 {
            let cand = base_dist + step as f32 * 1.4;
            if clearance_at(cand) >= MIN_CAM_CLEARANCE {
                dist = cand;
                break;
            }
        }
    }
    let eff_fovy = (2.0 * ((view_h * 0.5) / dist).atan()).to_degrees().clamp(5.0, fovy_deg);

    (
        Camera3D {
            position: target + dir * dist,
            target,
            up: V::new(0., 1., 0.),
            fovy: eff_fovy,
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

/// Draws a whole frame, which `EndDrawing` then brings to the screen.
fn draw(
    hero: &Hero,
    env: &Environment,
    story: &Story,
    hud_assets: &hud::HudAssets,
    prompts: &prompts::Prompts,
    garden: &mut garden::Garden,
    gouache: &mut gouache::GouachePipeline,
    water_fx: &water_fx::WaterFx,
    vfx_fx: &mut vfx::VfxRenderer,
    actor: &actor::Actor,
    veil: &mut gouache::Veil,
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
        garden.update_streaming(cam.target, story.encounters.unlocked_platforms, capture.is_some());

        // PASS 1 & 2: Moving 2048x2048 directional shadow map + screen-space G-buffer (normal + linear depth)
        gouache.prepare_frame(cam.target, hero, story);
        let veil_target = gouache.hero_occlusion_target(hero, cam.position);
        let veil_step = if capture.is_some() { 1.0 } else { 1.0 - (-10.0 * dt.max(1.0 / 120.0)).exp() };
        veil.follow(veil_target, veil_step);
        let veil = *veil;
        let lite = quality::lite();
        if lite {
            garden.paint(gouache, cam.target, capture.is_some());
        } else {
            gouache.render_shadow_pass(cam.target, garden);
            gouache.render_gbuf_pass(cam, hero, veil, garden);
        }

        // PASS 3: Full 3D Matte Gouache world pass (560m chunked LOD terrain, grass, Tripo GLBs, story, water FX, hero, petals/snow)
        let use_tripo = gouache.has_tripo_props();
        gouache.begin_scene_pass(cam, hero, veil);
        if !lite {
            garden.lay_ground_depth(hero, cam.position, cam.target, veil);
        }
        gouache.draw_tripo_props(cam.position, cam.target, hero, veil, hero.time);
        garden.draw(hero, env, view_h * w / h, view_h, cam.position, cam.target, gouache, veil);
        story.draw(hero, cam.target, use_tripo);
        water_fx.draw(hero, cam.position, env.water_flow, use_tripo);
        actor.draw(hero, env, cam.position);
        vfx_fx.draw(hero, env, story, cam.position, cam.target);
        garden::petals(hero, env, cam.position);
        // PASS 3b: Smooth local translucent foreground terrain & prop veil whenever foreground geometry blocks Hero!
        if veil.is_open() && !lite {
            gouache.draw_veil(hero, cam, veil, |gouache, pass| {
                garden.draw_cutout_overlay(hero, cam.position, cam.target, veil, pass);
                gouache.draw_tripo_cutout_overlay(cam.position, cam.target, hero, veil, pass, hero.time);
            });
        }
        gouache.end_scene_pass();

        // PASS 4: Matte Gouache Storybook post-process (delicate micro-silhouette + vignette + ACES) + sharp HUD
        rl::BeginDrawing();
        rl::ClearBackground(rl::Color::BLACK);
        gouache.present_post_pass(dpi_scale);
        if cfg!(target_os = "macos") {
            hud::draw(hero, story, hud_assets, prompts, cam, rw, rh, dpi_scale);
            hud::draw_fast_travel(story, hud_assets, prompts, hero.time, rw, rh);
        } else {
            hud::draw(hero, story, hud_assets, prompts, cam, w, h, 1.0);
            hud::draw_fast_travel(story, hud_assets, prompts, hero.time, w, h);
        }
        if let Some(path) = capture {
            let file = CString::new(path).unwrap();
            rl::rlDrawRenderBatchActive();
            let image = rl::LoadImageFromScreen();
            let saved = rl::ExportImage(image, file.as_ptr());
            rl::UnloadImage(image);
            assert!(saved, "could not export {path}");
        }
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
    let begun = std::time::Instant::now();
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
        flags |= F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
        if !quality::lite() {
            flags |= F::FLAG_MSAA_4X_HINT as u32;
        }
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
        if quality::lite() {
            println!("pace: light tier on a screen of {}x{}", rl::GetRenderWidth(), rl::GetRenderHeight());
        }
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
        // The sounds are composed on other cores while this one loads the pictures.
        let score = audio.then(|| jobs::Job::start(sound::compose));
        let mut controls = Controls::new();
        let mut gouache = gouache::GouachePipeline::new();
        let hud_assets = hud::HudAssets::load();
        let mut prompts = prompts::Prompts::default();
        let mut garden = garden::Garden::new(gouache.has_tripo_props());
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

        let mut sounds = score.map(|score| sound::Sounds::new(score.take(), bgm_path.as_deref()));

        if let Some(path) = capture {
            // Stills show the keyboard's prompts unless told otherwise.
            controls.pretend(match std::env::var("HERO_KEYS").as_deref() {
                Ok("handheld") => input::Device::Handheld,
                Ok("controller") => input::Device::Controller,
                _ => input::Device::Keyboard,
            });
            let ws = world_spec::world_spec();
            if let Some(shot) = capture_shot.as_deref() {
                match shot {
                    "hub" | "ring" => {
                        hero.teleport_to(0.0, 2.8);
                        story.encounters.sprites[0].rescued = true;
                        story.encounters.sprites[0].delivered = false;
                        story.encounters.warp_following_sprites_to(hero.x, hero.floor(), hero.z);
                        story.hud_droplet.sync_count(story.encounters.rescued_count());
                        story.skip_opening(&hero);
                    }
                    "hub_bud" => {
                        let b0 = ws.burr_buds[0];
                        hero.teleport_to(b0.x + 1.65, b0.z + 1.15);
                        story.skip_opening(&hero);
                    }
                    "hub_flying" => {
                        hero.teleport_to(0.0, 2.6);
                        for i in 0..4 {
                            story.encounters.sprites[i].rescued = true;
                            story.encounters.sprites[i].delivered = true;
                        }
                        story.hud_droplet.sync_count(4);
                        story.encounters.sprites[4].rescued = true;
                        story.hud_droplet.launch([hero.x + 1.2, hero.floor() + 0.8, hero.z - 0.6], false);
                        story.skip_opening(&hero);
                    }
                    "west_rings" => {
                        let (rx, ry, rz) = ws.west_ring_start;
                        hero.teleport_to_xyz(rx - 1.2, ry + 0.4, rz - 1.0);
                        story.encounters.west_rings_active = true;
                        story.encounters.west_rings_timer = 22.0;
                        story.encounters.water_mother_awakened = true;
                        for i in 0..world_spec::SPRITE_TOTAL {
                            story.encounters.sprites[i].rescued = true;
                            story.encounters.sprites[i].delivered = true;
                        }
                        story.hud_droplet.sync_count(world_spec::SPRITE_TOTAL);
                        story.skip_opening(&hero);
                    }
                    "nw_music" => {
                        let (mx, mz) = ws.nw_music_center;
                        hero.teleport_to(mx, mz + 2.6);
                        story.encounters.nw_music_pad_glow[0] = 0.95;
                        story.encounters.nw_music_pad_glow[2] = 0.72;
                        story.encounters.water_mother_awakened = true;
                        for i in 0..world_spec::SPRITE_GOAL {
                            story.encounters.sprites[i].rescued = true;
                            story.encounters.sprites[i].delivered = true;
                        }
                        story.hud_droplet.sync_count(world_spec::SPRITE_GOAL);
                        story.skip_opening(&hero);
                    }
                    "fast_travel" => {
                        hero.teleport_to(0.0, 2.8);
                        story.lanterns_lit[0] = true;
                        story.lanterns_lit[1] = true;
                        story.lanterns_lit[2] = true;
                        story.lantern_glow[0] = 1.0;
                        story.near_lit_lantern = Some(0);
                        story.fast_travel_open = true;
                        story.fast_travel_cursor = 2;
                        // Simulate mid-game exploration: Hub + East Foothill -> Mid-Camp -> Snow Peak cleared,
                        // while West Creek, NW Silvergrass Ruins & North Waterfall remain shrouded in mist!
                        story.reveal_map_uv(story::MAP_LANTERN_UV[0].0, story::MAP_LANTERN_UV[0].1, 0.19);
                        story.reveal_map_uv(0.62, 0.68, 0.13);
                        story.reveal_map_uv(0.70, 0.56, 0.14);
                        story.reveal_map_uv(story::MAP_LANTERN_UV[1].0, story::MAP_LANTERN_UV[1].1, 0.19);
                        story.reveal_map_uv(0.77, 0.34, 0.14);
                        story.reveal_map_uv(story::MAP_LANTERN_UV[2].0, story::MAP_LANTERN_UV[2].1, 0.19);
                        for i in [0, 1, 2, 4, 5, 11] {
                            story.encounters.sprites[i].rescued = true;
                            story.encounters.sprites[i].delivered = true;
                        }
                        story.encounters.sprites[3].rescued = true;
                        story.hud_droplet.sync_count(7);
                        story.skip_opening(&hero);
                    }
                    "fast_travel_start" => {
                        hero.teleport_to(0.0, 2.8);
                        story.lanterns_lit[0] = true;
                        story.lantern_glow[0] = 1.0;
                        story.near_lit_lantern = Some(0);
                        story.fast_travel_open = true;
                        story.fast_travel_cursor = 0;
                        story.skip_opening(&hero);
                    }
                    "east_alpine" => {
                        // East Band 3 Alpine Gold Ridge (~66m altitude) slope & dense golden grass audit!
                        let cp = ws.mountain_layers[20];
                        hero.teleport_to_xyz(cp.end[0], cp.end[1] + 0.4, cp.end[2]);
                        story.encounters.sprites[0].rescued = true;
                        story.hud_droplet.sync_count(1);
                        story.skip_opening(&hero);
                    }
                    "east_foot" => {
                        let m0 = ws.mushrooms[1];
                        hero.teleport_to_xyz(m0.x - 1.5, m0.y + 0.5, m0.z + 1.5);
                        story.skip_opening(&hero);
                    }
                    "east_mid" => {
                        let l1 = ws.lanterns[1];
                        hero.teleport_to_xyz(l1.x - 1.2, l1.y + 0.5, l1.z + 1.6);
                        story.lanterns_lit[1] = true;
                        story.lantern_glow[1] = 1.0;
                        story.skip_opening(&hero);
                    }
                    "east_snow" => {
                        let l2 = ws.lanterns[2];
                        hero.teleport_to_xyz(l2.x - 1.8, l2.y + 0.5, l2.z + 2.2);
                        story.lanterns_lit[0] = true;
                        story.lanterns_lit[2] = true;
                        story.lantern_glow[2] = 1.0;
                        story.skip_opening(&hero);
                    }
                    "west_creek" => {
                        let (rx, rz) = ws.west_raft_starts[0];
                        hero.teleport_to(rx + 2.2, rz + 1.5);
                        story.skip_opening(&hero);
                    }
                    "nw_ruins" => {
                        let (cx, cz) = ws.nw_cage_pos;
                        hero.teleport_to(cx + 2.2, cz + 2.8);
                        story.skip_opening(&hero);
                    }
                    "north_gate" => {
                        hero.teleport_to(scene::GATE_POS.0, scene::GATE_POS.1 + 3.2);
                        story.skip_opening(&hero);
                    }
                    // Puzzles in motion: how far they have come depends on the captured frame
                    "west_boulder" => {
                        let (lx, lz) = ws.west_wedge_pos;
                        hero.teleport_to(lx - 1.4, lz - 1.8);
                        story.skip_opening(&hero);
                        story.encounters.near_west_wedge = true;
                        story.encounters.try_interact_a(&mut |_| {});
                    }
                    "nw_wisp" => {
                        let (wx, wz) = ws.nw_chase_waypoints[0];
                        hero.teleport_to(wx + 4.9, wz - 3.6);
                        story.skip_opening(&hero);
                    }
                    "nw_chime" => {
                        let (cx, cz) = ws.nw_chime_pos[0];
                        hero.teleport_to(cx - 2.6, cz + 3.1);
                        story.skip_opening(&hero);
                        let shell = story.encounters.beetles.iter_mut().find(|b| b.arena_id == 1).unwrap();
                        (shell.x, shell.z) = (cx - 5.0, cz + 1.6);
                        (shell.vx, shell.vz) = (12.9, -4.1);
                        shell.mode = encounters::BeetleMode::ShellSliding;
                    }
                    // `at:x,z` or `at:x,z,y`: any spot in the valley, for checking a lane or a prop
                    spot if spot.starts_with("at:") => {
                        let at: Vec<f32> = spot[3..].split(',').filter_map(|v| v.parse().ok()).collect();
                        match at[..] {
                            [x, z] => hero.teleport_to(x, z),
                            [x, z, y] => hero.teleport_to_xyz(x, y, z),
                            _ => panic!("HERO_SHOT=at:x,z[,y] expected, got {spot}"),
                        }
                        story.skip_opening(&hero);
                    }
                    _ => {
                        story.skip_opening(&hero);
                    }
                }
            }
            let mut veil = gouache::Veil::default();
            let sequence = path.contains("{frame}");
            for i in 0..=frame {
                let raw = replay.map_or_else(Default::default, |f| f(i));
                let any_move = raw.move_x != 0. || raw.move_y != 0. || raw.jump_pressed;
                let action = if story.is_input_locked() {
                    Default::default()
                } else {
                    align_input(raw)
                };
                hero.extra_floor = story.dynamic_floor_for_hero(&hero);
                env.step(1. / 60., &mut hero, action, |_| {});
                story.step(1. / 60., &mut hero, &mut env, any_move, None, &mut |_| {});
                prompts.follow(&hero, &story, &controls, 1. / 60.);
                if sequence && i % 2 == 0 {
                    let filename = path.replace("{frame}", &format!("{:04}", i / 2));
                    draw(&hero, &env, &story, &hud_assets, &prompts, &mut garden, &mut gouache, &water_fx, &mut vfx_fx, &actor, &mut veil, 1. / 60., Some(&filename));
                    unsafe { rl::EndDrawing() };
                }
            }
            if !sequence {
                draw(&hero, &env, &story, &hud_assets, &prompts, &mut garden, &mut gouache, &water_fx, &mut vfx_fx, &actor, &mut veil, 1. / 60., Some(&path));
                unsafe { rl::EndDrawing() };
            }
        } else {
            #[cfg(target_os = "emscripten")]
            let mut framebuffer = unsafe { (rl::GetScreenWidth(), rl::GetScreenHeight()) };
            #[cfg(target_os = "emscripten")]
            let mut reported_screen = false;
            let mut tick = 0;
            let mut veil = gouache::Veil::default();
            let (mut pace, mut diary, mut work) = (pace::Pace::default(), pace::Diary::default(), 0.0);
            if quality::lite() {
                println!("pace: ready after {:.1} s", begun.elapsed().as_secs_f32());
            }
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
                let (took, started) = (unsafe { rl::GetFrameTime() }, std::time::Instant::now());
                if quality::lite() {
                    if let Some(step) = pace.note(took) {
                        gouache.scale = step.scale;
                        unsafe { rl::SetTargetFPS(step.fps) };
                        println!("pace: from now on {} fps at {} of the screen's sharpness", step.fps, step.scale);
                    }
                    if let Some(line) = diary.note(took, work) {
                        let step = pace.step();
                        println!("pace: {line} ({} fps at {}, Hero at {:.0},{:.0})", step.fps, step.scale, hero.x, hero.z);
                    }
                }
                let dt = took.clamp(0., 0.05);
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
                hero.extra_floor = story.dynamic_floor_for_hero(&hero);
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
                prompts.follow(&hero, &story, &controls, dt);
                draw(&hero, &env, &story, &hud_assets, &prompts, &mut garden, &mut gouache, &water_fx, &mut vfx_fx, &actor, &mut veil, dt, None);
                work = started.elapsed().as_secs_f32();
                unsafe { rl::EndDrawing() };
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

#[cfg(test)]
mod play_tests;

#[cfg(test)]
mod camera_tests {
    use super::*;

    #[test]
    fn fixed_camera_never_clips_underground_on_any_ch1_route_or_mountain_layer() {
        let ws = world_spec::world_spec();
        let mut samples: Vec<([f32; 3], String)> = vec![
            ([0.0, scene::terrain(0.0, 0.0) + 0.5, 0.0], "Hub".into()),
            ([-72.0, scene::terrain(-72.0, 45.0) + 0.5, 45.0], "West Reed Island".into()),
            ([-134.0, 11.2, -16.0], "West Root Bridge".into()),
            ([-124.0, scene::terrain(-124.0, -140.0) + 0.5, -140.0], "NW Sunken Bowl".into()),
            ([-98.0, scene::terrain(-98.0, -208.0) + 0.5, -208.0], "NW Music Hilltop".into()),
            ([0.0, 15.5, -56.0], "North Upper Spring".into()),
        ];
        for cp in &ws.mountain_layers {
            samples.push(([cp.end[0], cp.end[1] + 0.5, cp.end[2]], format!("East L{:02}", cp.layer)));
        }
        let expected_dir = V::new(CAM_DIR_X, CAM_DIR_Y, CAM_DIR_Z).normalize();
        for (target, label) in samples {
            let (cam, _) = camera(target, 0.12, 16.0 / 10.0);
            let actual_dir = (cam.position - cam.target).normalize();
            assert!(
                (actual_dir - expected_dir).length() < 0.001,
                "{label}: camera viewing angle drifted!"
            );
            let ground_at_cam = scene::terrain(cam.position.x, cam.position.z);
            assert!(
                cam.position.y >= ground_at_cam + 2.0,
                "{label}: camera clipped near terrain (cam_y={:.2}, ground_y={:.2})",
                cam.position.y,
                ground_at_cam
            );
        }
    }
}
