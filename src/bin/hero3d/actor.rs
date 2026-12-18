use super::garden::rgb;
use super::{
    gpu::{Material, Mesh, Triangles},
    scene::scene,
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
        self.skin.set(c"face", [pose.yaw, pose.pitch, pose.blink, 0.]);
        self.skin
            .set(c"sizeAlpha", [pose.size, 1., if shadow { 1. } else { 0. }, 0.]);
        self.skin.draw(&self.shell);
    }

    pub fn draw(&self, hero: &Hero, env: &super::physics::Environment) {
        let buoyancy = if hero.wet() {
            env.surface(hero.x, hero.z) * 0.65
        } else {
            0.
        };
        let base = V::new(hero.x, hero.floor() + hero.height + buoyancy, hero.z);
        self.skin.set(c"positionTime", [base.x, base.y, base.z, hero.time]);
        self.skin.set(c"motion", [hero.vx, hero.vz, hero.lift, hero.height]);
        self.skin.set(c"forms", hero.weights);
        self.skin
            .set(c"face", [hero.gaze[0], hero.gaze[1], hero.blink, hero.turn]);
        // Keep every foreground surface intact. Under the gate or behind
        // a lamp, blend the front of the actor once, then let the ordinary
        // depth-tested pass replace every unoccluded pixel.
        let map = scene();
        let behind = |p: super::scene::Placement, width: f32| {
            (hero.x - p.x).abs() < width && (p.z - hero.z) > -0.68 && (p.z - hero.z) < 3.4
        };
        if behind(map.gate, 2.23) || map.lamps.iter().any(|&p| behind(p, 0.98)) {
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
        self.skin.set(c"sizeAlpha", [SCALE, 1., 0., 0.]);
        self.skin.draw(&self.shell);
        for d in &hero.drops {
            let p = V::new(d.x, d.y, d.z);
            let r = d.remaining * 0.52 * SCALE;
            let color = if d.water { rgb(0x50d9fc) } else { rgb(0x121323) };
            unsafe {
                rl::DrawSphereEx(p, r, 8, 12, color);
            }
        }
        if hero.weights[1] > 0.1 {
            wind(base, hero);
        }
    }
}

// Two tapered currents orbit the cloud in world space, occluded by the body.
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
