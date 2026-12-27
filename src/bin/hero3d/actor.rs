use super::{
    flat,
    garden::rgb,
    gpu::{flush, grain, Material, Mesh, Triangles},
    quality,
    scene::{scene, water_tier_at, WATER_LEVEL},
    sim::{Hero, SCALE},
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

pub struct Actor {
    shell: Mesh,
    /// The same for the forms without tongues or edges, with no more points than their outline needs.
    smooth: Option<Mesh>,
    skin: Material,
}

impl Actor {
    pub fn new() -> Self {
        const VERTEX: &str = concat!(include_str!("creek.glsl"), include_str!("actor.vert"));
        const PAINT: &str = concat!(include_str!("creek.glsl"), include_str!("lite_actor.frag"));
        Self::with(if quality::lite() { Material::new(VERTEX, PAINT) } else { Material::new(include_str!("actor.vert"), include_str!("actor.frag")) })
    }

    /// For the film he is always painted by `actor.frag`.
    pub fn for_film() -> Self {
        Self::with(Material::new(concat!(include_str!("creek.glsl"), include_str!("actor.vert")), include_str!("actor.frag")))
    }

    fn with(skin: Material) -> Self {
        let ball = |sides: usize, rings: usize| {
            let mut surface = Triangles::default();
            for j in 0..=rings {
                for i in 0..=sides {
                    let (x, z) = (TAU * (i % sides) as f32 / sides as f32).sin_cos();
                    let (y, r) = (PI * (j as f32 / rings as f32 - 0.5)).sin_cos();
                    surface.vertex(V::new(x * r, y, z * r), Color::WHITE, [0.; 2]);
                }
            }
            surface.knit(sides + 1, |_, _| true);
            surface.upload()
        };
        let (shell, smooth) = if quality::lite() { (ball(40, 24), Some(ball(28, 18))) } else { (ball(96, 60), None) };
        Self { shell, smooth, skin }
    }

    /// The ball that is bent into the shape of `hero`.
    fn ball(&self, hero: &Hero) -> &Mesh {
        let [_, _, flame, stone] = hero.weights;
        self.smooth.as_ref().filter(|_| flame + stone == 0.0).unwrap_or(&self.shell)
    }

    #[cfg(not(target_os = "emscripten"))]
    pub fn film(&self, pose: &super::cinema::Ink, cam: &super::cinema::Camera, shadow: bool, t: f32) {
        let p = pose.base;
        let view = cam.position - cam.target;
        self.skin.set(c"filmView", [view.x, view.y, view.z, cam.focus]);
        self.skin.set(c"positionTime", [p.x, p.y, p.z, t]);
        self.skin.set(c"motion", [pose.vel, 0., pose.lift, pose.altitude]);
        self.skin.set(c"forms", [0.; 4]);
        self.skin.set(c"waterMerge", [0.; 4]);
        self.skin.set(c"morphFx", [0.; 4]);
        self.skin.set(c"stoneQuat", [0., 0., 0., 1.]);
        self.skin.set(c"face", [pose.yaw, pose.pitch, pose.blink, 0.]);
        self.skin
            .set(c"sizeAlpha", [pose.size, 1., if shadow { 1. } else { 0. }, 0.]);
        self.skin.draw(&self.shell);
    }

    /// `misty` tells how thick the mist before him is, see `mist::Sheet::before`.
    pub fn draw(&self, hero: &Hero, env: &super::physics::Environment, cam_pos: V, misty: [f32; 4]) {
        let wave_h = if hero.wet() { env.surface(hero.x, hero.z) } else { 0. };
        let wl = hero.water_level().unwrap_or(WATER_LEVEL);
        let live_water_y = wl + wave_h;
        let buoyancy = if hero.wet() { wave_h * (0.65 + 0.35 * hero.water_merge) } else { 0. };
        let j = hero.morph.jitter;
        let base = V::new(
            hero.x + j[0],
            hero.floor() + hero.height + buoyancy + j[1],
            hero.z + j[2],
        );

        let tier = water_tier_at(hero.x, hero.z).max(1);
        let edge_dist = scene().water_edge_dist(hero.x, hero.z, tier);
        let speed = hero.vx.hypot(hero.vz);

        self.skin.set(c"filmView", [0.; 4]);
        self.skin.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        self.skin.set(c"positionTime", [base.x, base.y, base.z, hero.time]);
        self.skin.set(c"motion", [hero.vx, hero.vz, hero.lift, hero.height]);
        self.skin.set(c"forms", hero.weights);
        self.skin
            .set(c"waterMerge", [hero.water_merge, live_water_y, edge_dist, speed]);
        self.skin.set(c"morphFx", hero.morph.shader_uniform());
        self.skin.set(c"stoneQuat", hero.stone_quat);
        self.skin.set(c"misty", misty);
        self.skin
            .set(c"face", [hero.gaze[0], hero.gaze[1], hero.blink, hero.turn]);
        if quality::lite() {
            // From as far as the camera stands every spot on him is seen from the same side.
            let eye = (cam_pos - base - V::new(0., SCALE * 0.55, 0.)).normalize();
            let gloss = (eye + V::new(-0.46, 0.80, -0.38).normalize()).normalize();
            self.skin.set(c"uEye", [eye.x, eye.y, eye.z, 0.]);
            self.skin.set(c"uGloss", [gloss.x, gloss.y, gloss.z, 0.]);
            self.skin.set(c"waterFlow", [env.water_flow, 0., 0., 0.]);
            self.skin.bind_texture_slot(c"uNoise", 1, grain());
        }

        // Perspective-accurate silhouette check: test if prop sits near the hero -> camera ray!
        let map = scene();
        let hero_center = base + V::new(0., SCALE * 0.55, 0.);
        let to_cam = cam_pos - hero_center;
        let cam_dist = to_cam.length().max(0.01);
        let ray_dir = to_cam * (1. / cam_dist);
        let behind = |p: super::scene::Placement, y_off: f32, width: f32| {
            let prop = V::new(p.x, map.terrain(p.x, p.z) + y_off, p.z) - hero_center;
            let along = prop.dot(ray_dir);
            if along < -0.5 || along > 4.2 {
                return false;
            }
            let perp = (prop - ray_dir * along).length();
            perp < width
        };
        if behind(map.gate, 1.35, 1.85) || map.lamps.iter().any(|&p| behind(p, 0.9, 0.88)) {
            unsafe {
                rl::rlDisableDepthTest();
                rl::rlDisableDepthMask();
                rl::rlEnableBackfaceCulling();
                self.skin.set(c"sizeAlpha", [SCALE, 0.52, 0., 0.]);
                self.skin.draw(self.ball(hero));
                rl::rlDisableBackfaceCulling();
                rl::rlEnableDepthMask();
                rl::rlEnableDepthTest();
            }
        }
        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            // Enable backface culling when merged so the concave liquid skirt never double-blends over itself!
            // A handheld should not paint his far side either, which nobody sees.
            if hero.water_merge > 0.02 || quality::lite() {
                rl::rlEnableBackfaceCulling();
            }
        }
        self.skin.set(c"sizeAlpha", [SCALE, 1., 0., 0.]);
        self.skin.draw(self.ball(hero));
        unsafe {
            flush();
            rl::rlDisableBackfaceCulling();
            rl::EndBlendMode();
        }
        for d in &hero.drops {
            let p = V::new(d.x, d.y, d.z);
            let r = d.remaining * 0.52 * SCALE;
            let color = if d.water { rgb(0x50d9fc) } else { rgb(0x121323) };
            flat::ball(p, r, color);
        }
        hero.morph.draw(cam_pos);
        if hero.weights[1] > 0.005 {
            wind(base, hero);
        }
    }

    /// Draws Hero on the pure-white loading stage without reading `scene()` or `Environment`.
    pub fn draw_loading(&self, hero: &Hero, cam_pos: V) {
        let j = hero.morph.jitter;
        let base = V::new(
            hero.x + j[0],
            hero.base_floor_y + hero.height + j[1],
            hero.z + j[2],
        );
        let speed = hero.vx.hypot(hero.vz);

        self.skin.set(c"filmView", [0.; 4]);
        self.skin.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        self.skin.set(c"positionTime", [base.x, base.y, base.z, hero.time]);
        self.skin.set(c"motion", [hero.vx, hero.vz, hero.lift, hero.height]);
        self.skin.set(c"forms", hero.weights);
        self.skin.set(c"waterMerge", [0., -10., 10., speed]);
        self.skin.set(c"morphFx", hero.morph.shader_uniform());
        self.skin.set(c"stoneQuat", hero.stone_quat);
        self.skin.set(c"misty", [0.; 4]);
        self.skin
            .set(c"face", [hero.gaze[0], hero.gaze[1], hero.blink, hero.turn]);
        if quality::lite() {
            let eye = (cam_pos - base - V::new(0., SCALE * 0.55, 0.)).normalize();
            let gloss = (eye + V::new(-0.46, 0.80, -0.38).normalize()).normalize();
            self.skin.set(c"uEye", [eye.x, eye.y, eye.z, 0.]);
            self.skin.set(c"uGloss", [gloss.x, gloss.y, gloss.z, 0.]);
            self.skin.set(c"waterFlow", [0.; 4]);
            self.skin.bind_texture_slot(c"uNoise", 1, grain());
        }

        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            if quality::lite() {
                rl::rlEnableBackfaceCulling();
            }
        }
        self.skin.set(c"sizeAlpha", [SCALE, 1., 0., 0.]);
        self.skin.draw(self.ball(hero));
        unsafe {
            flush();
            rl::rlDisableBackfaceCulling();
            rl::EndBlendMode();
        }
        for d in &hero.drops {
            let p = V::new(d.x, d.y, d.z);
            let r = d.remaining * 0.52 * SCALE;
            let color = if d.water { rgb(0x50d9fc) } else { rgb(0x121323) };
            flat::ball(p, r, color);
        }
        hero.morph.draw(cam_pos);
        if hero.weights[1] > 0.005 {
            wind(base, hero);
        }
    }
}

fn wind(base: V, hero: &Hero) {
    for phase in [0., PI] {
        let edge = |u: f32, side: f32| {
            let a = phase + hero.time * 4.6 + u * 3.;
            let r = 1.05 + 0.14 * u;
            let y = 0.14 + u * 0.47 + side * (u * PI).sin() * 0.041 * hero.weights[1];
            base + V::new(r * a.cos(), y, r * a.sin()) * SCALE
        };
        for i in 0..36 {
            let a = i as f32 / 36.;
            let b = (i + 1) as f32 / 36.;
            let c = rgb(0xeaffec).alpha(0.8 * hero.weights[1]);
            unsafe {
                rl::DrawTriangle3D(edge(a, -1.), edge(a, 1.), edge(b, -1.), c);
                rl::DrawTriangle3D(edge(a, 1.), edge(b, 1.), edge(b, -1.), c);
            }
        }
    }
}
