use super::garden::rgb;
use super::{
    gpu::{Material, Mesh, Triangles},
    scene::{scene, water_tier_at, WATER_LEVEL},
    sim::{Hero, SCALE},
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

pub struct Actor {
    shell: Mesh,
    skin: Material,
}

impl Actor {
    pub fn new() -> Self {
        let mut surface = Triangles::default();
        let point = |i: usize, j: usize| {
            let (x, z) = (TAU * (i % 96) as f32 / 96.).sin_cos();
            let (y, r) = (PI * (j as f32 / 60. - 0.5)).sin_cos();
            V::new(x * r, y, z * r)
        };
        for i in 0..96 {
            for j in 0..60 {
                let (a, b, c, d) = (point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1));
                surface.flat(&[a, b, c, a, c, d], Color::WHITE);
            }
        }
        Self {
            shell: surface.upload(),
            skin: Material::new(include_str!("actor.vert"), include_str!("actor.frag")),
        }
    }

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

    pub fn draw(&self, hero: &Hero, env: &super::physics::Environment, cam_pos: V) {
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
        self.skin
            .set(c"face", [hero.gaze[0], hero.gaze[1], hero.blink, hero.turn]);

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
                self.skin.draw(&self.shell);
                rl::rlDisableBackfaceCulling();
                rl::rlEnableDepthMask();
                rl::rlEnableDepthTest();
            }
        }
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            // Enable backface culling when merged so the concave liquid skirt never double-blends over itself!
            if hero.water_merge > 0.02 {
                rl::rlEnableBackfaceCulling();
            }
        }
        self.skin.set(c"sizeAlpha", [SCALE, 1., 0., 0.]);
        self.skin.draw(&self.shell);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlDisableBackfaceCulling();
            rl::EndBlendMode();
        }
        for d in &hero.drops {
            let p = V::new(d.x, d.y, d.z);
            let r = d.remaining * 0.52 * SCALE;
            let color = if d.water { rgb(0x50d9fc) } else { rgb(0x121323) };
            unsafe {
                rl::DrawSphereEx(p, r, 8, 12, color);
            }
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
