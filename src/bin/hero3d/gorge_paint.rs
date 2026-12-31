//! The finished look of chapter 2: the gouache of the valley over the land of the gorge. `gorge.rs` moves the world and says
//! where the camera is; what has no model yet it still draws in plain shapes, in the middle of this picture.
use super::{
    actor::Actor,
    flat,
    garden::{gorge_land, Garden, Haste},
    gorge::at,
    gorge_caves as caves,
    gorge_mist::{self, Mist},
    gorge_herd as herd,
    gorge_rig as rig,
    gorge_scene as scene,
    gorge_west as west,
    gorge_world::Greybox,
    gouache::{decode_props, GouachePipeline, Veil},
    gpu::flush,
    jobs::Job,
    physics::Environment,
    quality,
    view::View,
    water_fx::{Fall, Falls},
    waterfall_climb::faces,
    world_spec_ch2::P,
    wpe::Stream,
};
use raylib_sys::{self as rl, Camera3D, Vector3 as V};

/// Models are posed this far around the middle of the picture.
const REACH: f32 = 60.0;

pub struct Painted {
    gouache: GouachePipeline,
    garden: Garden,
    env: Environment,
    veil: Veil,
    falls: Falls,
    mist: Mist,
    clouds: gorge_mist::Painted,
}

impl Painted {
    /// Needs the window. The heavy part is done on other cores.
    pub fn new() -> Self {
        let props = Job::start(|| decode_props(scene::KINDS.into_iter().chain(herd::KINDS).chain(caves::KINDS).chain(west::KINDS)));
        let stands = Job::start(scene::standing);
        let garden = Garden::from_preloaded(Garden::preload_gorge());
        let mut gouache = GouachePipeline::with(props.take());
        gouache.stand(&stands.take());
        let falls = faces().iter().map(|f| {
            let (into, side) = (V::new(f.into.0, 0.0, f.into.1), V::new(f.along().0, 0.0, f.along().1));
            let course = gorge_land::course(f).into_iter().map(|(back, up, wide)| (at(f.foot) + into * back + V::new(0.0, up, 0.0), side * (wide * f.half))).collect();
            Fall { course, foam: gorge_land::froth(f).map(|(at, long, deep)| (at, side * long, into * deep)), pace: Stream::mean_pace(f.high()) }
        });
        let mist = Mist::new();
        let clouds = gorge_mist::Painted::new(&mist);
        Self { gouache, garden, env: Environment::apart(), veil: Veil::default(), falls: Falls::new(falls), mist, clouds }
    }

    /// The grass bends under him, and the breeze of the gorge comes and goes. More of it blows once she is awake.
    pub fn step(&mut self, dt: f32, world: &Greybox) {
        let t = world.time;
        let gust = (0.5 + 0.5 * (t * 0.37).sin()) * (0.5 + 0.5 * (t * 0.13 + 1.0).sin());
        self.env.set_breeze(0.12 + 0.5 * gust + if world.story.column(world.blessed) > 1.0 { 0.3 } else { 0.0 });
        self.env.tread.tick(dt, &world.hero, &[]);
        self.mist.step(dt, world);
    }

    /// Paints the world as `view` sees it into the window, up to what lies over the picture. `hidden` tells whether a road
    /// over him hides him, `plain` draws what has no model yet. For a `still` nothing may be missing.
    pub fn draw(&mut self, world: &Greybox, actor: &Actor, view: &View, focus: P, hidden: impl Fn(V, V) -> bool, still: Option<()>, plain: impl FnOnce(&Camera3D)) {
        let hero = &world.hero;
        let (gouache, garden) = (&mut self.gouache, &mut self.garden);
        let lite = quality::lite();
        let cam = view.camera(0.0);
        gouache.pose(scene::moving(world, focus, REACH));
        let feet = hero.floor() + hero.height;
        let middle = V::new(hero.x, feet + 0.36, hero.z);
        let land = gorge_land::hides(middle, cam.position);
        let any = land || hidden(middle, cam.position) || gouache.props_hide(feet, middle, cam.position);
        let share = |on: bool| if on { 1.0 } else { 0.0 };
        // Hanging from the brow he has rock before him down to his feet, and all of it has to open.
        let under = if world.cling.as_ref().is_some_and(|c| c.strip == west::ARCH) { 2.2 } else { 0.0 };
        let target = Veil { strength: share(any), land: share(land), ground: hero.floor() - under, ..Default::default() };
        let dt = unsafe { rl::GetFrameTime() };
        self.veil.follow(target, if still.is_some() { 1.0 } else { 1.0 - (-10.0 * dt.max(1.0 / 120.0)).exp() });
        let veil = self.veil;
        let haste = if still.is_some() { Haste::Still } else { Haste::Seen };
        garden.update_streaming(cam.target, hero.unlocked_platforms, haste);
        gouache.light(cam.target, scene::flames(world));
        if lite {
            garden.paint(gouache, cam.target, haste);
        } else {
            gouache.render_shadow_pass(cam.target, garden);
            gouache.render_gbuf_pass(cam, hero, veil, garden);
        }
        unsafe {
            let (w, h) = (rl::GetScreenWidth().max(1) as f32, rl::GetScreenHeight().max(1) as f32);
            let dpi = if cfg!(target_os = "macos") { (rl::GetRenderWidth().max(1) as f32 / w).max(1.0) } else { 1.0 };
            gouache.begin_scene_pass(cam, hero, veil);
            if !lite {
                garden.lay_ground_depth(hero, cam.position, cam.target, veil);
            }
            gouache.draw_tripo_props(cam.position, cam.target, hero, veil, world.time);
            garden.draw(hero, &self.env, view.height * w / h, view.height, cam.position, cam.target, gouache, veil, None);
            self.falls.draw(world.time, cam.position);
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            flat::look_from(cam.position);
            plain(&cam);
            flush();
            rl::EndBlendMode();
            // He himself is painted after the gloom, so that he always stands out of it.
            gouache.gloom = if caves::holds(world.eye.0, world.eye.1) { 1.0 } else { 0.0 };
            caves::shade(world, &cam, w / h);
            actor.draw_loading(hero, cam.position);
            flush();
            self.clouds.draw(&self.mist, gouache, cam.position);
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
            rl::rlDisableBackfaceCulling();
            scene::wind(world, cam.position);
            rig::water(world, cam.position);
            herd::water(world, cam.position);
            caves::water(world, cam.position);
            west::water(world, cam.position);
            flush();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
            if veil.is_open() && !lite {
                gouache.draw_veil(hero, cam, veil, |gouache, pass| {
                    garden.draw_cutout_overlay(hero, cam.position, cam.target, veil, pass);
                    gouache.draw_tripo_cutout_overlay(cam.position, cam.target, hero, veil, pass, world.time);
                });
            }
            gouache.end_scene_pass();
            rl::BeginDrawing();
            rl::ClearBackground(rl::Color::BLACK);
            gouache.present_post_pass(dpi, 0.0);
        }
    }
}
