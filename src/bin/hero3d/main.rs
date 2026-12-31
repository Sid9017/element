//! Fixed-angle 3D fluid character & Chapter 1 winding single-spine valley for Elements.
mod actor;
mod adhesion;
mod assets;
mod atlas;
mod autoplay;
mod beat;
mod boulder;
mod brook;
mod chapter;
mod chip;
/// A browser cannot ask for the film, and its scenery would more than double the download.
#[cfg(not(target_os = "emscripten"))]
mod cinema;
mod critters;
mod crossing;
mod depot;
mod encounters;
mod flat;
mod garden;
mod glb;
mod gorge;
mod gorge_cairns;
mod gorge_cast;
mod gorge_caves;
#[allow(dead_code)]
mod gorge_motion;
mod gorge_herd;
mod gorge_mist;
mod gorge_paint;
mod gorge_rig;
mod gorge_scene;
mod gorge_pilot;
mod gorge_tour;
mod gorge_foes;
mod gorge_story;
mod gorge_tale;
mod gorge_trail;
mod gorge_travel;
mod gorge_west;
mod gorge_works;
mod gorge_world;
mod gouache;
mod gpu;
mod hud;
mod hydro_surge;
#[allow(dead_code)]
#[path = "../../input.rs"]
mod input;
mod jobs;
mod meadow;
mod mist;
mod moisture_bloom;
mod morph;
mod motes;
mod pace;
#[cfg(target_os = "emscripten")]
mod page;
mod physics;
mod pool;
mod pose;
mod prompts;
mod quality;
#[allow(dead_code)]
#[path = "../../save.rs"]
mod save;
mod scene;
mod scenery;
use physics::Environment;
mod seep_flume;
mod sim;
#[path = "../../sound.rs"]
mod sound;
mod springboard;
mod story;
mod tread;
mod vfx;
mod view;
mod water_fx;
mod waterfall_climb;
mod welcome;
mod wind_draft;
mod wisp;
mod works;
mod world_spec;
mod world_spec_ch2;
mod wpe;

use input::{ActionInput, Controls};
use pace::Part;
use raylib_sys::{self as rl, ConfigFlags as F};
use save::Save;
use sim::{Form, Hero};
use std::ffi::CString;
use story::Story;
#[cfg(test)]
use view::camera;
use view::{View, CAM_DIR_X, CAM_DIR_Z};

fn align_input(mut action: ActionInput) -> ActionInput {
    let len = CAM_DIR_X.hypot(CAM_DIR_Z);
    let (fx, fz) = (CAM_DIR_X / len, CAM_DIR_Z / len);
    let (rx, rz) = (fz, -fx);
    let (mx, my) = (action.move_x, action.move_y);
    action.move_x = mx * rx + my * fx;
    action.move_y = mx * rz + my * fz;
    action
}

/// What is left for Hero of what was pressed, once the map and the lanterns have taken theirs.
fn left_for_hero(dt: f32, raw: ActionInput, hero: &mut Hero, story: &mut Story, play: &mut impl FnMut(sound::Sfx)) -> ActionInput {
    let over_map = story.fast_travel_open;
    if story.handle_ui_input(dt, raw, hero, play) || story.is_input_locked() {
        // On the map that button closes the map.
        return ActionInput { pause_pressed: raw.pause_pressed && !over_map, ..Default::default() };
    }
    align_input(ActionInput { restart_pressed: false, ..raw })
}

/// Hero goes on by `dt`, with the air and the water around him. While the valley holds still only what the wind moves
/// goes on moving.
fn go_on(dt: f32, hero: &mut Hero, env: &mut Environment, story: &Story, action: ActionInput, play: impl FnMut(sound::Sfx)) {
    if story.holds_still() {
        hero.time += dt;
        return;
    }
    hero.extra_floor = story.dynamic_floor_for_hero(hero);
    env.step(dt, hero, action, play);
}

/// Draws a whole frame, which `EndDrawing` then brings to the screen. Returns whether the valley was painted for it.
fn draw(
    hero: &Hero,
    env: &Environment,
    story: &Story,
    hud_assets: &hud::HudAssets,
    prompts: &prompts::Prompts,
    pause_menu: &welcome::PauseMenu,
    bgm_enabled: bool,
    bgm_volume: f32,
    garden: &mut garden::Garden,
    gouache: &mut gouache::GouachePipeline,
    water_fx: &water_fx::WaterFx,
    vfx_fx: &mut vfx::VfxRenderer,
    actor: &actor::Actor,
    veil: &mut gouache::Veil,
    dt: f32,
    capture: Option<&str>,
) -> bool {
    // Behind closed clouds there is nothing to see, and a handheld need not paint what lies still under the map.
    let hidden = story.crossing.is_closed();
    let lite = quality::lite();
    let paints = !hidden && !(lite && story.fast_travel_open && capture.is_none());
    unsafe {
        let w = rl::GetScreenWidth().max(1) as f32;
        let h = rl::GetScreenHeight().max(1) as f32;
        let rw = rl::GetRenderWidth().max(1) as f32;
        let rh = rl::GetRenderHeight().max(1) as f32;
        let dpi_scale = if cfg!(target_os = "macos") { (rw / w).max(1.0) } else { 1.0 };

        let dir = story.camera_directive(hero);
        let view = View::of_tilted(dir.target, dir.zoom, dir.tilt, w / h);
        gouache.place_moving(hero, story);
        let behind = gouache.hero_occlusion_target(hero, view.usual_place());
        let veil_step = if capture.is_some() || hidden { 1.0 } else { 1.0 - (-10.0 * dt.max(1.0 / 120.0)).exp() };
        veil.follow(view.veil(behind, *veil), veil_step);
        let veil = *veil;
        let (cam, view_h) = (view.camera(veil.back), view.height);
        let mist = paints.then(|| mist::gather(hero, &view, cam.position, w / h, veil));
        pace::lap(Part::Picture);
        let haste = match () {
            _ if capture.is_some() => garden::Haste::Still,
            _ if hidden => garden::Haste::Hidden,
            _ => garden::Haste::Seen,
        };
        garden.update_streaming(cam.target, story.encounters.unlocked_platforms, haste);
        pace::lap(Part::Land);

        // PASS 1 & 2: Moving 2048x2048 directional shadow map + screen-space G-buffer (normal + linear depth)
        gouache.prepare_frame(cam.target, story);
        if lite {
            garden.paint(gouache, cam.target, haste);
        } else if paints {
            gouache.render_shadow_pass(cam.target, garden);
            gouache.render_gbuf_pass(cam, hero, veil, garden);
        }

        // PASS 3: Full 3D Matte Gouache world pass (560m chunked LOD terrain, grass, Tripo GLBs, story, water FX, hero, petals/snow)
        if let Some(mist) = mist {
            let use_tripo = gouache.has_tripo_props();
            gouache.begin_scene_pass(cam, hero, veil);
            if !lite {
                garden.lay_ground_depth(hero, cam.position, cam.target, veil);
            }
            gouache.draw_tripo_props(cam.position, cam.target, hero, veil, hero.time);
            garden.draw(hero, env, view_h * w / h, view_h, cam.position, cam.target, gouache, veil, Some(&story.encounters.works));
            story.draw(hero, cam.target, use_tripo);
            water_fx.draw(hero, cam.position, env.water_flow, use_tripo.then_some(&story.encounters.works));
            gouache.draw_living_water(cam.position, cam.target, hero, veil, hero.time);
            // Hero comes after the mist, so that it never veils him however close to the cut he stands.
            let veiled = veil.is_open() && !lite;
            let sheet = mist::Sheet::new(mist, veil, hero, &view, w / h, veiled);
            sheet.draw(0);
            actor.draw(hero, env, cam.position, sheet.before);
            vfx_fx.draw(hero, env, story, cam.position, cam.target);
            garden::petals(hero, env, cam.position);
            // PASS 3b: Smooth local translucent foreground terrain & prop veil whenever foreground geometry blocks Hero!
            if veiled {
                gouache.draw_veil(hero, cam, veil, |gouache, pass| {
                    garden.draw_cutout_overlay(hero, cam.position, cam.target, veil, pass);
                    gouache.draw_tripo_cutout_overlay(cam.position, cam.target, hero, veil, pass, hero.time);
                });
                sheet.draw(1);
            }
            gouache.end_scene_pass();
        }

        // PASS 4: Matte Gouache Storybook post-process (delicate micro-silhouette + vignette + ACES,
        // or frosted-glass blur when paused) + sharp HUD
        rl::BeginDrawing();
        rl::ClearBackground(rl::Color::BLACK);
        if !hidden {
            let (w, h) = if cfg!(target_os = "macos") { (rw, rh) } else { (w, h) };
            let blur = if hero.paused { pause_menu.blur_alpha() } else { 0.0 };
            gouache.present_post_pass(dpi_scale, blur);
            hud::draw(hero, story, hud_assets, prompts, pause_menu, bgm_enabled, bgm_volume, cam, w, h, dpi_scale);
            hud::draw_fast_travel(hero, story, hud_assets, prompts, w, h);
        }
        hud::draw_clouds(story, hud_assets, hero.time, w, h);
        if let Some(path) = capture {
            let file = CString::new(path).unwrap();
            gpu::flush();
            let image = rl::LoadImageFromScreen();
            let saved = rl::ExportImage(image, file.as_ptr());
            rl::UnloadImage(image);
            assert!(saved, "could not export {path}");
        }
    }
    paints
}

#[cfg(not(target_os = "emscripten"))]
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

/// Frames per second to aim at. In a browser `page::next_frame` keeps the time.
fn aim_at(fps: i32) {
    if !cfg!(target_os = "emscripten") {
        unsafe { rl::SetTargetFPS(fps) };
    }
}

/// Seconds between the last frame and the one to draw now, or `None` at the end. A browser says when it wants the
/// next one, and just stops asking.
fn next_frame(#[allow(unused)] fps: i32) -> Option<f32> {
    #[cfg(target_os = "emscripten")]
    return Some(page::next_frame(fps));
    #[cfg(not(target_os = "emscripten"))]
    unsafe {
        (!rl::WindowShouldClose()).then(|| rl::GetFrameTime())
    }
}

fn main() {
    let begun = std::time::Instant::now();
    #[cfg(target_os = "emscripten")]
    page::watch_over();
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
    // `--gorge-map` prints the map of chapter 2, `--chapter 2` walks through its greybox. Until that chapter is finished
    // nothing in the game itself leads there.
    if std::env::args().any(|arg| arg == "--gorge-map") {
        println!("{}", world_spec_ch2::gorge().to_json());
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--chapter=2") || args.windows(2).any(|pair| pair == ["--chapter", "2"]) {
        chapter::enter(chapter::Chapter::Gorge);
    }
    quality::tune_driver();
    #[cfg(not(target_os = "emscripten"))]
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
    let autoplay_flag = std::env::args().any(|arg| arg == "--autoplay");
    let loading_preview = std::env::args().any(|arg| arg == "--loading-preview");
    let skip_welcome = std::env::args().any(|arg| arg == "--no-welcome");
    let start_from: Option<String> = {
        let mut args = std::env::args().skip(1);
        let mut found = None;
        while let Some(arg) = args.next() {
            if arg == "--start-from" {
                found = args.next();
            } else if let Some(v) = arg.strip_prefix("--start-from=") {
                found = Some(v.to_string());
            }
        }
        found
    };
    let autoplay_speed: usize = {
        let mut args = std::env::args().skip(1);
        let mut s = 1usize;
        while let Some(arg) = args.next() {
            if arg == "--speed" {
                if let Some(v) = args.next().and_then(|v| v.parse::<usize>().ok()) {
                    s = v.clamp(1, 6);
                }
            } else if let Some(v) = arg.strip_prefix("--speed=").and_then(|v| v.parse::<usize>().ok()) {
                s = v.clamp(1, 6);
            }
        }
        s
    };
    let mut autoplay = (autoplay_flag && chapter::current() == chapter::Chapter::Valley).then(autoplay::Autoplay::new);
    let mut autoplay_paused = false;
    let mut autoplay_idle = 0.0_f32;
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
        let (w, h) = page::size();
        rl::InitWindow(w, h, c"Elements".as_ptr());
        assert!(
            rl::IsWindowReady() && rl::rlGetShaderIdDefault() != 0,
            "3D window unavailable"
        );
        if quality::paced() {
            let tier = if quality::lite() { "light" } else { "full" };
            println!("pace: {tier} tier on a screen of {}x{}", rl::GetRenderWidth(), rl::GetRenderHeight());
        }
        rl::SetExitKey(0);
        if !kms {
            rl::SetWindowMinSize(320, 240);
        }
    }
    aim_at(60);
    let audio = capture.is_none()
        && std::env::var("ELEMENT_MUTE").as_deref() != Ok("1")
        && unsafe {
            rl::InitAudioDevice();
            rl::IsAudioDeviceReady()
        };
    {
        // The sounds are composed on other cores while this one loads the pictures.
        let mut score = audio.then(|| jobs::Job::start(sound::compose));
        let mut sounds: Option<sound::Sounds> = None;
        let mut controls = Controls::new();
        let _gatherer = gpu::Gatherer::new();
        let _depot = depot::Keeper::open();
        let actor = actor::Actor::new();
        if chapter::current() == chapter::Chapter::Gorge {
            gorge::run(&actor, &mut controls, capture.as_deref(), frame, autoplay_speed);
            return;
        }

        // Fast deterministic capture path for Welcome Screen, Settings & 5-form White Loading Screen stills!
        if let Some(ref path) = capture {
            if let Some(shot) = capture_shot.as_deref() {
                if shot == "welcome" || shot == "welcome_settings" {
                    let wa = welcome::WelcomeAssets::load();
                    let mut ws_ui = welcome::WelcomeScreen::new(false);
                    if shot == "welcome_settings" {
                        ws_ui.open_settings_for_shot(1, 0.80);
                    }
                    unsafe {
                        let (vw, vh) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
                        rl::BeginDrawing();
                        ws_ui.draw(&wa, true, 0.80, vw, vh);
                        gpu::flush();
                        let file = std::ffi::CString::new(path.as_str()).unwrap();
                        let image = rl::LoadImageFromScreen();
                        let saved = rl::ExportImage(image, file.as_ptr());
                        rl::UnloadImage(image);
                        assert!(saved, "could not export {path}");
                        rl::EndDrawing();
                    }
                    return;
                }
                if let Some(idx_str) = shot.strip_prefix("loading_") {
                    if let Ok(idx) = idx_str.parse::<usize>() {
                        let mut ls = welcome::LoadingScreen::new();
                        ls.jump_to_form(idx);
                        // Step a short beat so any mid-jump / rolling pose looks lively!
                        for _ in 0..frame.min(120) {
                            ls.step(1.0 / 60.0);
                        }
                        unsafe {
                            let (vw, vh) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
                            rl::BeginDrawing();
                            ls.draw(&actor, vw, vh);
                            gpu::flush();
                            let file = std::ffi::CString::new(path.as_str()).unwrap();
                            let image = rl::LoadImageFromScreen();
                            let saved = rl::ExportImage(image, file.as_ptr());
                            rl::UnloadImage(image);
                            assert!(saved, "could not export {path}");
                            rl::EndDrawing();
                        }
                        return;
                    }
                }
            }
        }

        // Dedicated `--loading-preview` mode: continuously showcase the white loading screen & 3s 5-form cycle!
        if loading_preview {
            let mut ls = welcome::LoadingScreen::new();
            while let Some(took) = next_frame(60) {
                let dt = took.clamp(0.0, 0.05);
                controls.poll(dt, unsafe { rl::GetTime() });
                if controls.cancel_pressed() {
                    break;
                }
                ls.step(dt);
                unsafe {
                    let (vw, vh) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
                    rl::BeginDrawing();
                    ls.draw(&actor, vw, vh);
                    rl::EndDrawing();
                }
            }
            return;
        }

        struct CpuPreload {
            props: Option<Vec<gouache::DecodedProp>>,
            hud: assets::Pictures,
            water: water_fx::PreloadedWaterFx,
            garden: garden::PreloadedGarden,
        }

        let mut save_data = if autoplay_flag { Save::default() } else { Save::load() };
        let mut show_welcome = capture.is_none()
            && !autoplay_flag
            && replay.is_none()
            && !all_forms
            && start_from.is_none()
            && !skip_welcome;

        let mut welcome_assets: Option<welcome::WelcomeAssets> = None;
        let mut sound_loader: Option<sound::SoundLoader> = None;
        let mut gouache_slot: Option<gouache::GouachePipeline> = None;
        let mut hud_slot: Option<hud::HudAssets> = None;
        let mut garden_slot: Option<garden::Garden> = None;
        let mut water_slot: Option<water_fx::WaterFx> = None;
        let mut vfx_slot: Option<vfx::VfxRenderer> = None;
        let mut cpu_job: Option<jobs::Job<CpuPreload>> = None;
        let mut preloaded: Option<CpuPreload> = None;
        #[cfg(target_os = "emscripten")]
        let mut first_welcome_frame = true;

        'session: loop {
            let mut chosen = welcome::Choice::Continue;
            let mut white_enter_fade = 0.0_f32;
            let mut pre_world: Option<(Hero, Environment, Story)> = None;

            if show_welcome {
                let w_assets = welcome_assets.get_or_insert_with(welcome::WelcomeAssets::load);
                let mut welcome_ui = welcome::WelcomeScreen::new(save_data.has_ch1_progress());
                let already_loaded = gouache_slot.is_some()
                    && hud_slot.is_some()
                    && garden_slot.is_some()
                    && water_slot.is_some()
                    && vfx_slot.is_some();
                let start_cpu_job_if_ready = |cpu_job: &mut Option<jobs::Job<CpuPreload>>,
                                              preloaded: &Option<CpuPreload>,
                                              score: &Option<jobs::Job<sound::Score>>| {
                    // Wait for background audio compose (`score`) to finish before launching heavy CPU asset
                    // decoding so 4-core handhelds never oversubscribe CPU cores and starve the render thread.
                    if !already_loaded && cpu_job.is_none() && preloaded.is_none() && score.is_none() {
                        *cpu_job = Some(jobs::Job::start(|| {
                            let _ = world_spec::world_spec();
                            let _ = scene::scene();
                            let props = gouache::decode_tripo_assets();
                            let hud = hud::HudAssets::decode();
                            let water = water_fx::WaterFx::preload_cpu();
                            let garden = garden::Garden::preload_cpu(props.is_some());
                            CpuPreload { props, hud, water, garden }
                        }));
                    }
                };
                start_cpu_job_if_ready(&mut cpu_job, &preloaded, &score);

                let step_audio = |sounds: &mut Option<sound::Sounds>,
                                  score: &mut Option<jobs::Job<sound::Score>>,
                                  sound_loader: &mut Option<sound::SoundLoader>,
                                  save_data: &Save,
                                  bgm_path: Option<&str>,
                                  budget_ms: f32| {
                    if sounds.is_none() && sound_loader.is_none() && score.as_ref().is_some_and(jobs::Job::is_done) {
                        if let Some(job) = score.take() {
                            *sound_loader = Some(sound::Sounds::begin_load(job.take(), bgm_path));
                        }
                    }
                    if let Some(loader) = sound_loader.take() {
                        match loader.step(budget_ms) {
                            Ok(mut s) => {
                                s.muted = save_data.muted;
                                s.set_bgm_settings(save_data.bgm_enabled, save_data.bgm_volume);
                                *sounds = Some(s);
                            }
                            Err(next) => *sound_loader = Some(next),
                        }
                    }
                };

                'menu_loop: loop {
                    // Phase 1: Welcome Screen (flat ELEMENTS logo + 新的旅程 / 继续冒险 / 回溯记忆 / 设置 -> fade to white)
                    let mut picked: Option<welcome::Choice> = None;
                    while let Some(took) = next_frame(60) {
                        let dt = took.clamp(0.0, 0.05);
                        step_audio(&mut sounds, &mut score, &mut sound_loader, &save_data, bgm_path.as_deref(), 4.0);
                        start_cpu_job_if_ready(&mut cpu_job, &preloaded, &score);
                        controls.poll(dt, unsafe { rl::GetTime() });
                        match welcome_ui.step(
                            dt,
                            &controls,
                            &mut save_data.bgm_enabled,
                            &mut save_data.bgm_volume,
                            &mut |effect| {
                                if let Some(s) = &sounds {
                                    s.play(effect);
                                }
                            },
                        ) {
                            welcome::WelcomeEvent::SettingsChanged => {
                                if let Some(s) = &mut sounds {
                                    s.set_bgm_settings(save_data.bgm_enabled, save_data.bgm_volume);
                                }
                                save_data.store();
                            }
                            welcome::WelcomeEvent::Confirmed(c) => picked = Some(c),
                            welcome::WelcomeEvent::None => {}
                        }
                        if let Some(s) = &mut sounds {
                            let target = if welcome_ui.confirmed.is_some() {
                                None
                            } else {
                                Some(sound::BgmTrack::Welcome)
                            };
                            let fade_out = if welcome_ui.confirmed.is_some() {
                                welcome::WHITE_FADE_SECS
                            } else {
                                0.35
                            };
                            let fade_in = if welcome_ui.settings_open { 0.65 } else { 1.35 };
                            s.update_bgm(target, 1.0, fade_out, 0.25, fade_in, dt);
                        }
                        unsafe {
                            let (vw, vh) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
                            rl::BeginDrawing();
                            welcome_ui.draw(w_assets, save_data.bgm_enabled, save_data.bgm_volume, vw, vh);
                            rl::EndDrawing();
                        }
                        #[cfg(target_os = "emscripten")]
                        if first_welcome_frame {
                            first_welcome_frame = false;
                            page::playing();
                        }
                        if picked.is_some() {
                            break;
                        }
                    }
                    let Some(choice) = picked else {
                        break 'session; // Window closed on welcome screen
                    };

                    // Phase 2: Pure-White Loading Screen with compact bottom-right 3D Hero walking, jumping & morphing every 3s!
                    let mut loading = welcome::LoadingScreen::new();
                    if choice == welcome::Choice::Memories {
                        while let Some(took) = next_frame(60) {
                            let dt = took.clamp(0.0, 0.05);
                            controls.poll(dt, unsafe { rl::GetTime() });
                            loading.step(dt);
                            if let Some(s) = &mut sounds {
                                s.update_bgm(None, 1.0, 0.35, 0.0, 1.0, dt);
                            }
                            unsafe {
                                let (vw, vh) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
                                rl::BeginDrawing();
                                loading.draw(&actor, vw, vh);
                                rl::EndDrawing();
                            }
                            if loading.elapsed >= 1.5
                                || (loading.elapsed >= 0.5 && (controls.confirm_pressed() || controls.pressed(input::Button::Start)))
                            {
                                break;
                            }
                        }
                        if let Some(s) = &mut sounds {
                            s.update_bgm(None, 1.0, 0.05, 0.0, 1.0, 0.1);
                        }
                        #[cfg(not(target_os = "emscripten"))]
                        {
                            cinema::play_in_window(&mut controls);
                            if unsafe { rl::WindowShouldClose() } {
                                break 'session;
                            }
                            welcome_ui.reset_after_memories(save_data.has_ch1_progress());
                            continue 'menu_loop;
                        }
                        #[cfg(target_os = "emscripten")]
                        {
                            chosen = welcome::Choice::NewJourney;
                            white_enter_fade = 1.0;
                            break 'menu_loop;
                        }
                    }

                    // Returning to gameplay after already loading GPU assets: enter cleanly without cold showcase delay.
                    if already_loaded {
                        if let Some(s) = &mut sounds {
                            s.update_bgm(None, 1.0, 0.05, 0.0, 1.0, 0.1);
                        }
                        chosen = choice;
                        white_enter_fade = 1.0;
                        break 'menu_loop;
                    }

                    // Strictly budgeted micro-step GPU upload loop (<= 5ms on handheld / <= 8ms on desktop,
                    // at most 1 shader compilation per frame, zero glReadPixels sync stalls, and spawn-chunk
                    // pre-warm before fade-out) so the 5-form Hero stays silky smooth on every single frame!
                    let frame_budget_ms = if quality::lite() { 5.0 } else { 8.0 };
                    let mut gouache_builder: Option<gouache::GouacheBuilder> = None;
                    let mut hud_builder: Option<hud::HudBuilder> = None;
                    let mut water_builder: Option<water_fx::WaterFxBuilder> = None;
                    let mut garden_builder: Option<garden::GardenBuilder> = None;
                    let mut upload_stage: u8 = 0;
                    let mut prewarm_elapsed: f32 = 0.0;
                    let mut loading_done = false;

                    while let Some(took) = next_frame(60) {
                        let dt = took.clamp(0.0, 0.05);
                        controls.poll(dt, unsafe { rl::GetTime() });
                        loading.step(dt);
                        if let Some(s) = &mut sounds {
                            s.update_bgm(None, 1.0, 0.35, 0.0, 1.0, dt);
                        }
                        unsafe {
                            let (vw, vh) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
                            rl::BeginDrawing();
                            loading.draw(&actor, vw, vh);
                            rl::EndDrawing();
                        }

                        // Step audio loader first (4 ms max), then launch CPU decode job if not yet started.
                        let audio_busy = sounds.is_none() && (sound_loader.is_some() || score.is_some());
                        step_audio(&mut sounds, &mut score, &mut sound_loader, &save_data, bgm_path.as_deref(), 4.0);
                        start_cpu_job_if_ready(&mut cpu_job, &preloaded, &score);

                        if preloaded.is_none() && cpu_job.as_ref().is_some_and(jobs::Job::is_done) {
                            if let Some(job) = cpu_job.take() {
                                preloaded = Some(job.take());
                            }
                        }

                        // Advance at most ONE micro-step per frame after drawing Hero (never combine audio mount
                        // with GPU shader compilation in the same frame!).
                        if !loading_done && !audio_busy && (preloaded.is_some() || upload_stage > 0) {
                            match upload_stage {
                                0 => {
                                    if gouache_slot.is_none() && gouache_builder.is_none() {
                                        let props = preloaded.as_mut().and_then(|p| p.props.take());
                                        gouache_builder = Some(gouache::GouachePipeline::begin_build(props));
                                    }
                                    if let Some(gb) = gouache_builder.take() {
                                        match gb.step(frame_budget_ms) {
                                            Ok(g) => {
                                                gouache_slot = Some(g);
                                                upload_stage = 1;
                                            }
                                            Err(next) => gouache_builder = Some(next),
                                        }
                                    } else {
                                        upload_stage = 1;
                                    }
                                }
                                1 => {
                                    if hud_slot.is_none() && hud_builder.is_none() {
                                        if let Some(pre) = preloaded.as_mut() {
                                            let pics = std::mem::replace(&mut pre.hud, assets::Pictures::read(&[]));
                                            hud_builder = Some(hud::HudAssets::begin_build(pics));
                                        }
                                    }
                                    if let Some(hb) = hud_builder.take() {
                                        match hb.step(frame_budget_ms) {
                                            Ok(h) => {
                                                hud_slot = Some(h);
                                                upload_stage = 2;
                                            }
                                            Err(next) => hud_builder = Some(next),
                                        }
                                    } else {
                                        upload_stage = 2;
                                    }
                                }
                                2 => {
                                    if water_slot.is_none() && water_builder.is_none() {
                                        if let Some(pre) = preloaded.as_mut() {
                                            let w_pre = std::mem::replace(&mut pre.water, water_fx::WaterFx::preload_cpu());
                                            water_builder = Some(water_fx::WaterFx::begin_build(w_pre));
                                        }
                                    }
                                    if let Some(wb) = water_builder.take() {
                                        match wb.step() {
                                            Ok(w) => {
                                                water_slot = Some(w);
                                                upload_stage = 3;
                                            }
                                            Err(next) => water_builder = Some(next),
                                        }
                                    } else {
                                        upload_stage = 3;
                                    }
                                }
                                3 => {
                                    if vfx_slot.is_none() {
                                        vfx_slot = Some(vfx::VfxRenderer::new());
                                        gpu::begin();
                                    }
                                    upload_stage = 4;
                                }
                                4 => {
                                    if garden_slot.is_none() && garden_builder.is_none() {
                                        if let Some(pre) = preloaded.take() {
                                            garden_builder = Some(garden::Garden::begin_build(pre.garden));
                                        }
                                    }
                                    if let Some(gb) = garden_builder.take() {
                                        match gb.step(frame_budget_ms) {
                                            Ok(g) => {
                                                garden_slot = Some(g);
                                                upload_stage = 5;
                                            }
                                            Err(next) => garden_builder = Some(next),
                                        }
                                    } else {
                                        upload_stage = 5;
                                    }
                                }
                                5 => {
                                    // Build gameplay world state once inside the loading screen so exiting white
                                    // fade never stalls on Story/Encounters construction.
                                    let mut hero = Hero::new();
                                    if all_forms {
                                        hero.unlocked_forms = 5;
                                        hero.hud_brush_span = 5.0;
                                    }
                                    let env = Environment::new();
                                    let mut story = Story::new();
                                    if choice == welcome::Choice::NewJourney {
                                        save_data.reset_ch1();
                                    } else {
                                        story.restore_from_save(&save_data, Some(&mut hero));
                                    }
                                    story.sync_bgm_zone_immediate(&hero);
                                    pre_world = Some((hero, env, story));
                                    upload_stage = 6;
                                }
                                6 => {
                                    // Pre-warm spawn area terrain chunks (async, max 1 upload/frame via Haste::Hidden)
                                    // and light-tier ground paintings (max 2 strips/frame via paint_prewarm) while Hero
                                    // keeps smoothly bouncing so the very first gameplay frame is already ready with
                                    // zero frame spikes!
                                    prewarm_elapsed += dt;
                                    if let (Some(garden), Some(gouache), Some((hero, _, story))) =
                                        (garden_slot.as_mut(), gouache_slot.as_mut(), pre_world.as_ref())
                                    {
                                        let dir = story.camera_directive(hero);
                                        let target = rl::Vector3::new(dir.target[0], dir.target[1], dir.target[2]);
                                        garden.update_streaming(target, story.encounters.unlocked_platforms, garden::Haste::Hidden);
                                        if quality::lite() {
                                            gouache.prepare_frame(target, story);
                                            garden.paint_prewarm(gouache, target);
                                            gpu::begin();
                                        }
                                        if garden.is_ready || prewarm_elapsed >= 1.8 {
                                            loading_done = true;
                                        }
                                    } else {
                                        loading_done = true;
                                    }
                                }
                                _ => loading_done = true,
                            }
                        }

                        let skip_pressed = loading_done
                            && loading.elapsed >= 0.8
                            && (controls.confirm_pressed() || controls.pressed(input::Button::Start));
                        if loading_done && (loading.elapsed >= welcome::MIN_LOADING_SHOWCASE_SECS || skip_pressed) {
                            chosen = choice;
                            white_enter_fade = 1.0;
                            break 'menu_loop;
                        }
                    }
                    break 'session; // Window closed during loading
                }
            }

            let gouache = gouache_slot.get_or_insert_with(gouache::GouachePipeline::new);
            let hud_assets = hud_slot.get_or_insert_with(hud::HudAssets::load);
            let mut prompts = prompts::Prompts::default();
            let mut pause_menu = welcome::PauseMenu::default();
            let garden = garden_slot.get_or_insert_with(|| garden::Garden::new(gouache.has_tripo_props()));
            let water_fx = water_slot.get_or_insert_with(water_fx::WaterFx::new);
            let vfx_fx = vfx_slot.get_or_insert_with(vfx::VfxRenderer::new);
            let (mut hero, mut env, mut story) = if let Some(w) = pre_world.take() {
                w
            } else {
                let mut hero = Hero::new();
                if all_forms {
                    hero.unlocked_forms = 5;
                    hero.hud_brush_span = 5.0;
                }
                let env = Environment::new();
                let mut story = Story::new();
                if capture.is_none() && !autoplay_flag {
                    if chosen == welcome::Choice::NewJourney {
                        save_data.reset_ch1();
                    } else {
                        story.restore_from_save(&save_data, Some(&mut hero));
                    }
                }
                (hero, env, story)
            };
            if all_forms {
                story.skip_opening(&hero);
            }
            if let Some(stage_seed) = start_from.as_deref() {
                autoplay::seed_start_from(stage_seed, &mut hero, &mut story);
                if let Some(ap) = autoplay.as_mut() {
                    ap.sync_stage(&hero, &story);
                }
            }
            story.sync_bgm_zone_immediate(&hero);

            if sounds.is_none() {
                if let Some(mut loader) = sound_loader.take() {
                    loop {
                        match loader.step(10_000.0) {
                            Ok(mut s) => {
                                s.muted = save_data.muted;
                                s.set_bgm_settings(save_data.bgm_enabled, save_data.bgm_volume);
                                sounds = Some(s);
                                break;
                            }
                            Err(next) => loader = next,
                        }
                    }
                } else {
                    sounds = score.take().map(|job| {
                        let mut s = sound::Sounds::new(job.take(), bgm_path.as_deref());
                        s.muted = save_data.muted;
                        s.set_bgm_settings(save_data.bgm_enabled, save_data.bgm_volume);
                        s
                    });
                }
            }

            if let Some(path) = capture.as_deref() {
                // Stills show the keyboard's prompts unless told otherwise.
                controls.pretend(match std::env::var("HERO_KEYS").as_deref() {
                    Ok("handheld") => input::Device::Handheld,
                    Ok("controller") => input::Device::Controller,
                    _ => input::Device::Keyboard,
                });
                let ws = world_spec::world_spec();
                if let Some(shot) = capture_shot.as_deref() {
                    match shot {
                        "pause" => {
                            hero.teleport_to(0.0, 2.8);
                            story.lanterns_lit[0] = true;
                            story.skip_opening(&hero);
                            hero.paused = true;
                            pause_menu.open();
                            pause_menu.snap_selected(2);
                            pause_menu.saved_flash = 1.2;
                        }
                        "pause_settings" | "pause_settings_off" => {
                            hero.teleport_to(0.0, 2.8);
                            story.lanterns_lit[0] = true;
                            story.skip_opening(&hero);
                            hero.paused = true;
                            if shot == "pause_settings_off" {
                                save_data.bgm_enabled = false;
                                save_data.bgm_volume = 0.65;
                                pause_menu.open_settings_for_shot(0, save_data.bgm_volume);
                            } else {
                                save_data.bgm_enabled = true;
                                save_data.bgm_volume = 0.80;
                                pause_menu.open_settings_for_shot(1, save_data.bgm_volume);
                            }
                        }
                        "hub" | "ring" => {
                        hero.teleport_to(0.0, 2.8);
                        story.encounters.sprites[0].rescued = true;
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
                        }
                        story.hud_droplet.sync_count(4);
                        story.encounters.sprites[4].rescued = true;
                        story.hud_droplet.launch([hero.x + 1.2, hero.floor() + 0.8, hero.z - 0.6], false);
                        story.skip_opening(&hero);
                    }
                    "west_rings" => {
                        let (rx, ry, rz) = ws.west_ring_start;
                        hero.teleport_to_xyz(rx + 0.4, ry + 0.4, rz - 1.2);
                        story.encounters.west_rings_active = true;
                        story.encounters.west_rings_timer = encounters::WEST_RINGS_DURATION - 1.5;
                        story.encounters.hud_trial_alpha = 1.0;
                        story.encounters.water_mother_awakened = true;
                        for i in 0..world_spec::SPRITE_TOTAL {
                            story.encounters.sprites[i].rescued = true;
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
                        story.reveal_map_uv(atlas::MAP_LANTERN_UV[0].0, atlas::MAP_LANTERN_UV[0].1, 0.19);
                        story.reveal_map_uv(0.62, 0.68, 0.13);
                        story.reveal_map_uv(0.70, 0.56, 0.14);
                        story.reveal_map_uv(atlas::MAP_LANTERN_UV[1].0, atlas::MAP_LANTERN_UV[1].1, 0.19);
                        story.reveal_map_uv(0.77, 0.34, 0.14);
                        story.reveal_map_uv(atlas::MAP_LANTERN_UV[2].0, atlas::MAP_LANTERN_UV[2].1, 0.19);
                        for i in [0, 1, 2, 4, 5, 11] {
                            story.encounters.sprites[i].rescued = true;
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
                    // From the hub to the source in the west: the clouds close, and part from about frame 30 on
                    "travel" => {
                        hero.teleport_to(0.0, 2.8);
                        story.skip_opening(&hero);
                        (story.lanterns_lit[0], story.lanterns_lit[3]) = (true, true);
                        story.fast_travel_open = true;
                        story.fast_travel_cursor = 3;
                        story.crossing.begin(crossing::Leap::Lantern(3));
                    }
                    // The last droplet is collected on the summit, and the Water Spirit Mother wakes far below.
                    "mother_wakes" => {
                        let l2 = ws.lanterns[2];
                        hero.teleport_to_xyz(l2.x - 1.8, l2.y + 0.5, l2.z + 2.2);
                        story.skip_opening(&hero);
                        for i in 0..world_spec::SPRITE_GOAL {
                            story.encounters.sprites[i].rescued = true;
                        }
                        story.hud_droplet.sync_count(world_spec::SPRITE_GOAL);
                    }
                    "mother_beacon" | "mother_teaches_pour" | "mother_teaches_morph" => {
                        hero.teleport_to(0.0, 1.35);
                        story.skip_opening(&hero);
                        for i in 0..world_spec::SPRITE_GOAL {
                            story.encounters.sprites[i].rescued = true;
                            story.encounters.sprites[i].home = 1.0;
                            story.encounters.sprites[i].seat = 1.0;
                        }
                        story.encounters.water_mother_awakened = true;
                        story.encounters.water_mother_glow = 1.0;
                        story.encounters.water_mother_rise = 1.0;
                        story.hud_droplet.sync_count(world_spec::SPRITE_GOAL);
                        if shot != "mother_beacon" {
                            story.begin_water_blessing_ritual(&mut |_| {});
                            let ticks = if shot == "mother_teaches_pour" { 372 } else { 436 };
                            for _ in 0..ticks {
                                go_on(1. / 60., &mut hero, &mut env, &story, Default::default(), |_| {});
                                story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
                            }
                        }
                    }
                    "east_alpine" => {
                        // East Band 3 Alpine Gold Ridge (~70m altitude) slope & dense golden grass audit!
                        let cp = ws.mountain_layers[12];
                        hero.teleport_to_xyz(cp.end[0], cp.end[1] + 0.4, cp.end[2]);
                        story.encounters.sprites[0].rescued = true;
                        story.hud_droplet.sync_count(1);
                        story.skip_opening(&hero);
                    }
                    "east_l02" => {
                        // East L02 Foothill: Seesaw Lever + Boulder + Mountain Spring Basin + Burr-Bud #2!
                        let (bx, by, bz) = ws.east_bud_basin;
                        hero.teleport_to_xyz(bx - 1.6, by + 0.5, bz + 1.8);
                        story.skip_opening(&hero);
                    }
                    "east_toad" => {
                        // East L03 Wind-Puff Moss Toad + Spiky Pinecone Roller showcase!
                        let td = ws.wind_toads[0];
                        hero.teleport_to_xyz(td.x - 1.8, td.y + 0.5, td.z + 2.2);
                        story.skip_opening(&hero);
                    }
                    "east_pinecone" => {
                        // East L04 Spiky Pinecone Roller on winding trail!
                        let pc = &story.encounters.pinecones[0];
                        hero.teleport_to_xyz(pc.x - 1.6, pc.y + 0.5, pc.z + 2.0);
                        story.skip_opening(&hero);
                    }
                    "east_fungus" => {
                        // East L05 Fungus-Back Moss Beetle + Smashable Rock Pile!
                        if let Some(b) = ws.beetles.iter().find(|b| b.kind == world_spec::BeetleKind::FungusBack) {
                            hero.teleport_to_xyz(b.home_x - 1.6, scene::terrain(b.home_x, b.home_z) + 0.5, b.home_z + 2.2);
                        }
                        story.skip_opening(&hero);
                    }
                    "east_frost" => {
                        // East Zone 4 Frost-Charger Beetle + Snowstorm Crest!
                        if let Some(b) = ws.beetles.iter().find(|b| b.kind == world_spec::BeetleKind::FrostCharger) {
                            hero.teleport_to_xyz(b.home_x - 1.6, scene::terrain(b.home_x, b.home_z) + 0.5, b.home_z + 2.2);
                        }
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
                    "upper_pool" => {
                        hero.unlocked_forms = 2;
                        hero.hud_brush_span = 2.0;
                        hero.switch_form(Form::Water, true);
                        hero.teleport_to_xyz(-0.5, 15.15, -55.2);
                        story.encounters.water_mother_awakened = true;
                        story.encounters.water_blessing_received = true;
                        story.chapter_cleared = true;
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
                    // `pool:12`: by the sanctuary pool, with that many droplets on their way home
                    pool if pool.starts_with("pool:") => {
                        let home: usize = pool[5..].parse().expect("HERO_SHOT=pool:0 to pool:15 expected");
                        hero.teleport_to(0.0, 2.8);
                        for s in &mut story.encounters.sprites[..home] {
                            s.rescued = true;
                        }
                        story.hud_droplet.sync_count(home);
                        story.skip_opening(&hero);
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
            if std::env::var("HERO_CLOSE").as_deref() == Ok("1") {
                (hero.close, hero.zoom) = (true, 1.0);
            }
            // `HERO_SOLVED="wheel spring"`: what he has set going when the first frame begins
            if let Ok(list) = std::env::var("HERO_SOLVED") {
                list.split_whitespace().for_each(|what| story.encounters.solve(what));
            }
            // `HERO_FORM=water`: the form he takes in the first frame. `HERO_FORM=fire,ink`: and in frame 60 the next
            let forms: Vec<Form> = std::env::var("HERO_FORM").map_or_else(|_| vec![], |list| list.split(',').map(|form| match form {
                "ink" => Form::Ink,
                "water" => Form::Water,
                "wind" => Form::Wind,
                "fire" => Form::Fire,
                "stone" => Form::Earth,
                _ => panic!("HERO_FORM=ink, water, wind, fire or stone expected, got {form}"),
            }).collect());
            // `HERO_WALK="0,-1 2.4,-4.5! 0,2"`: he goes from spot to spot, `x,z` each, and jumps where a `!` stands
            let mut way: std::collections::VecDeque<_> = std::env::var("HERO_WALK").map_or_else(|_| Default::default(), |way| {
                way.split_whitespace().map(|spot| {
                    let (x, z) = spot.trim_end_matches('!').split_once(',').expect("HERO_WALK=x,z x,z! ... expected");
                    ((x.parse::<f32>().expect("a number"), z.parse::<f32>().expect("a number")), spot.ends_with('!'))
                }).collect()
            });
            let mut veil = gouache::Veil::default();
            let sequence = path.contains("{frame}");
            for i in 0..=frame {
                if let Some(&form) = forms.get(i / 60).filter(|_| i % 60 == 0) {
                    hero.switch_form(form, false);
                }
                let raw = replay.map_or_else(Default::default, |f| f(i));
                let mut any_move = raw.move_x != 0. || raw.move_y != 0. || raw.jump_pressed || raw.interact_pressed;
                let mut action = if story.is_input_locked() {
                    Default::default()
                } else {
                    align_input(raw)
                };
                if let Some(&((x, z), jumps)) = way.front().filter(|_| !story.is_input_locked()) {
                    let (dx, dz) = (x - hero.x, z - hero.z);
                    let d = dx.hypot(dz).max(1e-3);
                    let there = d < 0.25;
                    any_move = true;
                    action = ActionInput { move_x: dx / d, move_y: dz / d, jump_pressed: there && jumps, ..Default::default() };
                    if there {
                        way.pop_front();
                    }
                }
                go_on(1. / 60., &mut hero, &mut env, &story, action, |_| {});
                story.step(1. / 60., &mut hero, &mut env, any_move, None, &mut |_| {});
                prompts.follow(&hero, &story, &controls, 1. / 60.);
                if sequence && i % 2 == 0 {
                    let filename = path.replace("{frame}", &format!("{:04}", i / 2));
                    draw(&hero, &env, &story, hud_assets, &prompts, &pause_menu, save_data.bgm_enabled, save_data.bgm_volume, garden, gouache, water_fx, vfx_fx, &actor, &mut veil, 1. / 60., Some(&filename));
                    unsafe { rl::EndDrawing() };
                }
            }
            if !sequence {
                draw(&hero, &env, &story, hud_assets, &prompts, &pause_menu, save_data.bgm_enabled, save_data.bgm_volume, garden, gouache, water_fx, vfx_fx, &actor, &mut veil, 1. / 60., Some(path));
                unsafe { rl::EndDrawing() };
            }
            break 'session;
        } else {
            let mut return_to_welcome = false;
            #[cfg(target_os = "emscripten")]
            let mut framebuffer = unsafe { (rl::GetScreenWidth(), rl::GetScreenHeight()) };
            let mut tick = 0;
            let mut veil = gouache::Veil::default();
            // On a handheld there is one screen, and its beat tells when a picture is due.
            let refreshes = if kms { unsafe { rl::GetMonitorRefreshRate(0) } } else { 0 };
            let refreshes = if refreshes > 0 { refreshes } else { 60 };
            let mut beat = if quality::lite() { beat::find() } else { None };
            let mut trust = beat::Trust::default();
            // It takes both to know whether a picture is in time.
            let chip = if beat.is_some() { chip::Chip::find() } else { None };
            let mut orders = chip::Orders::default();
            let mut pace = if chip.is_some() { pace::Pace::with_loads(refreshes) } else { pace::Pace::on(refreshes) };
            let (mut diary, mut work) = (pace::Diary::default(), 0.0);
            // Whether the last picture tells how long the valley takes to paint
            let mut telling = true;
            if quality::paced() {
                gouache.scale = pace.step().scale;
                if chip.is_some() {
                    gouache.keep_targets(pace::Pace::scales());
                }
                let known = if beat.is_some() { format!("{refreshes} Hz") } else { "not known".into() };
                let loads = if chip.is_some() { "known" } else { "not known" };
                println!("pace: ready after {:.1} s; the beat of the screen: {known}; the loads of the chip: {loads}", begun.elapsed().as_secs_f32());
            }
            // A screen that keeps its beat says itself when the next picture is due.
            let timer = |beat: bool, fps: i32| aim_at(if beat { 0 } else { fps });
            timer(beat.is_some(), pace.step().fps);
            while let Some(took) = next_frame(pace.step().fps) {
                pace::lap(Part::Screen);
                let (started, begins) = (std::time::Instant::now(), chip::now());
                #[cfg(target_os = "emscripten")]
                {
                    let next = page::size();
                    if next != framebuffer {
                        unsafe { rl::SetWindowSize(next.0, next.1) };
                        framebuffer = next;
                    }
                }
                while let Some(load) = orders.next_done() {
                    pace.drew(load);
                    diary.drew(load);
                }
                if quality::paced() && telling {
                    pace.worked(work);
                    if let Some(step) = pace.note(took) {
                        gouache.scale = step.scale;
                        timer(beat.is_some(), step.fps);
                        println!("pace: from now on {} fps at {} of the screen's sharpness", step.fps, step.scale);
                    }
                    diary.spent(took, pace::laps());
                    if let Some(line) = diary.note(took, work) {
                        let step = pace.step();
                        println!("pace: {line} ({} fps at {}, Hero at {:.0},{:.0})", step.fps, step.scale, hero.x, hero.z);
                        if trust.look_again(beat.is_some()) {
                            beat = beat::find();
                            if beat.is_some() {
                                timer(true, step.fps);
                                println!("pace: the screen keeps its beat again");
                            }
                        }
                    }
                }
                let dt = took.clamp(0., 0.05);
                controls.poll(dt, unsafe { rl::GetTime() });
                let input = controls.sample_action();
                let user_active = input.move_x != 0.
                    || input.move_y != 0.
                    || input.jump_pressed
                    || input.interact_pressed
                    || input.sprint_held
                    || input.map_pressed
                    || input.prev_elem_pressed
                    || input.next_elem_pressed
                    || input.pause_pressed;
                if tick >= 1110 || user_active {
                    replay = None;
                }
                if user_active {
                    autoplay_idle = 0.0;
                    if autoplay.is_some() && !autoplay_paused {
                        println!("[autoplay] player took control (idle 4s to resume autopilot)");
                        autoplay_paused = true;
                    }
                } else if autoplay.is_some() && autoplay_paused && !hero.paused && !story.fast_travel_open {
                    autoplay_idle += dt;
                    if autoplay_idle >= 4.0 {
                        autoplay_paused = false;
                        autoplay_idle = 0.0;
                        if let Some(ap) = autoplay.as_mut() {
                            ap.sync_stage(&hero, &story);
                        }
                    }
                }
                let ap_active = autoplay.is_some() && !autoplay_paused;
                let substeps = if ap_active { autoplay_speed } else { 1 };
                let step_dt = if replay.is_some() || ap_active { 1. / 60. } else { dt };

                if hero.paused {
                    if let Some(action) = pause_menu.step(
                        dt,
                        &controls,
                        &mut save_data.bgm_enabled,
                        &mut save_data.bgm_volume,
                        &mut |effect| {
                            if let Some(sound) = &sounds {
                                sound.play(effect);
                            }
                        },
                    ) {
                        match action {
                            welcome::PauseAction::Resume => {
                                hero.paused = false;
                            }
                            welcome::PauseAction::Save | welcome::PauseAction::SaveBeforeWelcome => {
                                if !autoplay_flag {
                                    story.write_to_save(&hero, &mut save_data);
                                    save_data.store();
                                }
                            }
                            welcome::PauseAction::SettingsChanged => {
                                if let Some(sound) = &mut sounds {
                                    sound.set_bgm_settings(save_data.bgm_enabled, save_data.bgm_volume);
                                }
                                if !autoplay_flag {
                                    save_data.store();
                                }
                            }
                            welcome::PauseAction::ReturnWelcome => {
                                if !autoplay_flag {
                                    story.write_to_save(&hero, &mut save_data);
                                    save_data.store();
                                }
                                return_to_welcome = true;
                                break;
                            }
                        }
                    }
                } else if !story.fast_travel_open && !story.crossing.holds() && input.pause_pressed {
                    hero.paused = true;
                    pause_menu.open();
                    if let Some(sound) = &sounds {
                        sound.play(sound::Sfx::SwitchClick);
                    }
                } else {
                    for _ in 0..substeps {
                        let raw = if ap_active {
                            autoplay.as_mut().unwrap().next_input(&hero, &story, step_dt)
                        } else {
                            replay.map_or(input, |f| f(tick))
                        };
                        let any_move = raw.move_x != 0. || raw.move_y != 0. || raw.jump_pressed || raw.interact_pressed;
                        let action = left_for_hero(step_dt, raw, &mut hero, &mut story, &mut |effect| {
                            if let Some(sound) = &sounds {
                                sound.play(effect);
                            }
                        });
                        go_on(step_dt, &mut hero, &mut env, &story, action, |effect| {
                            if let Some(sound) = &sounds {
                                sound.play(effect);
                            }
                        });
                        let save_slot = (!autoplay_flag).then_some(&mut save_data);
                        story.step(
                            step_dt,
                            &mut hero,
                            &mut env,
                            any_move,
                            save_slot,
                            &mut |effect| {
                                if let Some(sound) = &sounds {
                                    sound.play(effect);
                                }
                            },
                        );
                    }
                }
                let dt = step_dt;
                if let Some(sound) = &mut sounds {
                    let bgm_target = if pause_menu.exiting_to_welcome {
                        None
                    } else {
                        Some(story.update_bgm_zone(&hero))
                    };
                    let bgm_duck = if hero.paused && pause_menu.settings_open {
                        0.92
                    } else {
                        story.bgm_duck_level(hero.paused)
                    };
                    let fade_out = if pause_menu.exiting_to_welcome {
                        welcome::WHITE_FADE_SECS
                    } else if hero.paused && pause_menu.settings_open {
                        0.35
                    } else {
                        1.60
                    };
                    let fade_in = if hero.paused && pause_menu.settings_open {
                        0.65
                    } else {
                        2.00
                    };
                    sound.update_bgm(bgm_target, bgm_duck, fade_out, 0.32, fade_in, dt);
                    sound.update_ambience(!hero.paused, story.ambient_level, dt);
                    if !hero.paused && env.take_breeze_started() {
                        sound.play_breeze(0.86);
                    }
                }
                prompts.follow(&hero, &story, &controls, dt);
                // The first picture finds everything in its place.
                let settle = if tick == 0 { 1.0 } else { dt };
                pace::lap(Part::World);
                let painted = draw(&hero, &env, &story, hud_assets, &prompts, &pause_menu, save_data.bgm_enabled, save_data.bgm_volume, garden, gouache, water_fx, vfx_fx, &actor, &mut veil, settle, None);
                if white_enter_fade > 0.0 {
                    white_enter_fade = (white_enter_fade - dt / welcome::WHITE_FADE_SECS).max(0.0);
                    let u = white_enter_fade * white_enter_fade * (3.0 - 2.0 * white_enter_fade);
                    unsafe {
                        let vw = rl::GetScreenWidth().max(rl::GetRenderWidth());
                        let vh = rl::GetScreenHeight().max(rl::GetRenderHeight());
                        rl::DrawRectangle(0, 0, vw, vh, rl::Color::new(255, 255, 255, (u * 255.0).round() as u8));
                    }
                }
                let was_telling = std::mem::replace(&mut telling, painted && story.crossing.cover() == 0.0);
                if telling && !was_telling {
                    pace.moved();
                }
                story.crossing.ready = garden.is_ready;
                pace::lap(Part::Picture);
                work = started.elapsed().as_secs_f32();
                let step = pace.step();
                if let Some(screen) = beat.as_mut() {
                    // The graphics chip gets on with the picture meanwhile.
                    gpu::begin();
                    if let Some(receipt) = chip.as_ref().filter(|_| telling).and_then(chip::Chip::receipt) {
                        orders.add(begins, chip::now(), step.scale, receipt);
                    }
                    if !screen.wait((refreshes as f32 / step.fps as f32).round().max(1.0) as u32) {
                        beat = None;
                        timer(false, step.fps);
                        println!("pace: the screen does not keep its beat, from now on a timer does");
                    }
                }
                unsafe { rl::EndDrawing() };
                #[cfg(target_os = "emscripten")]
                if tick == 0 {
                    page::playing();
                }
                depot::Keeper::next_picture();
                tick += 1;
            }
            if return_to_welcome {
                if let Some(sound) = &mut sounds {
                    sound.update_bgm(None, 1.0, 0.05, 0.0, 1.0, 0.1);
                    sound.update_ambience(false, 0.0, 1.0);
                }
                show_welcome = true;
                continue 'session;
            }
            // Persist final modified world state (including resting buds, puzzles, motes, and hero pos) cleanly on exit!
            if !autoplay_flag {
                story.write_to_save(&hero, &mut save_data);
                save_data.store();
            }
            break 'session;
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

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod play_tests;
#[cfg(test)]
mod ch1_audit_tests;
#[cfg(test)]
mod ch2_audit_tests;

#[cfg(test)]
mod camera_tests {
    use super::*;
    use raylib_sys::Vector3 as V;
    use view::CAM_DIR_Y;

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
