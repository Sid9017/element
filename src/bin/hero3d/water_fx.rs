//! Stylized North Double Waterfall, Water-Curtain Portal Veil (at North Gate, passable in Water form!),
//! and West Gorge Wooden Waterwheel cascade.
use super::{
    garden::{rgb, tint},
    gpu::{flush, grain, Frustum, Material, Mesh, Triangles},
    quality,
    scene::{terrain, CASCADE_PLUNGE, GATE_POS, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, WHEEL_PLUNGE},
    sim::Hero,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::TAU;

pub struct WaterFx {
    ribbons: Mesh,
    plunge_foam: Mesh,
    gate_curtain: Mesh,
    mat: Material,
}

fn ribbon(m: &mut Triangles, samples: &[(V, f32, V)], side_axis: V, phase: f32) {
    let n = samples.len();
    for i in 0..n - 1 {
        let v0 = i as f32 / (n - 1) as f32;
        let v1 = (i + 1) as f32 / (n - 1) as f32;
        let (p0, w0, n0) = samples[i];
        let (p1, w1, n1) = samples[i + 1];
        let cols = 6;
        for c in 0..cols {
            let u0 = c as f32 / cols as f32;
            let u1 = (c + 1) as f32 / cols as f32;
            let s0 = u0 * 2. - 1.;
            let s1 = u1 * 2. - 1.;
            let a = p0 + side_axis * (s0 * w0);
            let b = p0 + side_axis * (s1 * w0);
            let d = p1 + side_axis * (s0 * w1);
            let e = p1 + side_axis * (s1 * w1);
            let col = Color::new(255, 255, 255, (phase * 255.) as u8);
            m.lit(a, n0, col, [u0, v0]);
            m.lit(b, n0, col, [u1, v0]);
            m.lit(d, n1, col, [u0, v1]);
            m.lit(b, n0, col, [u1, v0]);
            m.lit(e, n1, col, [u1, v1]);
            m.lit(d, n1, col, [u0, v1]);
        }
    }
}

fn foam_disc(m: &mut Triangles, center: V, rx: f32, rz: f32, phase: f32) {
    let col = Color::new(255, 255, 255, (phase * 255.) as u8);
    let n = V::new(0., 1., 0.);
    let a = center + V::new(-rx, 0., -rz);
    let b = center + V::new(rx, 0., -rz);
    let c = center + V::new(rx, 0., rz);
    let d = center + V::new(-rx, 0., rz);
    m.lit(a, n, col, [0., 0.]);
    m.lit(b, n, col, [1., 0.]);
    m.lit(c, n, col, [1., 1.]);
    m.lit(a, n, col, [0., 0.]);
    m.lit(c, n, col, [1., 1.]);
    m.lit(d, n, col, [0., 1.]);
}

impl WaterFx {
    pub fn new() -> Self {
        let mut ribbons = Triangles::default();
        let mut plunge_foam = Triangles::default();
        let mut gate_curtain = Triangles::default();

        // 1. North Towering Double Waterfall tumbling from Upper Spring Pool (0, -56, +15.1m) -> Plunge (3, -46, +6.2m)
        let top = V::new(UPPER_POOL_X + 2.2, UPPER_WATER_LEVEL - 0.1, UPPER_POOL_Z + 4.5);
        let bot = V::new(CASCADE_PLUNGE.0, terrain(CASCADE_PLUNGE.0, CASCADE_PLUNGE.1) + 0.1, CASCADE_PLUNGE.1);
        let mut wf_pts = Vec::new();
        for i in 0..=14 {
            let t = i as f32 / 14.0;
            let p = V::new(
                top.x + (bot.x - top.x) * t,
                top.y + (bot.y - top.y) * (t * t * 0.65 + t * 0.35),
                top.z + (bot.z - top.z) * t,
            );
            wf_pts.push((p, 1.35 + 0.45 * t, V::new(0.15, 0.25, 0.95).normalize()));
        }
        ribbon(&mut ribbons, &wf_pts, V::new(1., 0., 0.), 0.2);
        foam_disc(&mut plunge_foam, bot + V::new(0., 0.08, 0.), 2.4, 2.0, 0.3);

        // 2. Shimmering Vertical Water-Curtain Veil filling North Archway Gate (passable ONLY in Water form!)
        let gy = terrain(GATE_POS.0, GATE_POS.1);
        let mut gate_pts = Vec::new();
        for i in 0..=8 {
            let t = i as f32 / 8.0;
            gate_pts.push((V::new(GATE_POS.0, gy + 2.55 - t * 2.55, GATE_POS.1), 1.48, V::new(0., 0., 1.)));
        }
        ribbon(&mut gate_curtain, &gate_pts, V::new(1., 0., 0.), 0.65);

        Self {
            ribbons: ribbons.upload(),
            plunge_foam: plunge_foam.upload(),
            gate_curtain: gate_curtain.upload(),
            mat: Material::new(include_str!("waterfall.vert"), include_str!("waterfall.frag")),
        }
    }

    pub fn draw(&self, hero: &Hero, cam_pos: V, water_flow: f32, use_tripo_props: bool) {
        let t = hero.time;
        let flow = water_flow.clamp(0.25, 1.0);
        if !use_tripo_props {
            let wheel_spin = t * 2.2 * flow;
            draw_west_waterwheel(wheel_spin);
        }

        let sight = Frustum::current();
        let seen = |mesh: &&Mesh| sight.sees(mesh, 0.0);
        let [foam, ribbons, curtain] = [&self.plunge_foam, &self.ribbons, &self.gate_curtain].map(|mesh| Some(mesh).filter(seen));
        if foam.or(ribbons).or(curtain).is_none() {
            return;
        }
        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        self.mat.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        if quality::lite() {
            self.mat.bind_texture_slot(c"uNoise", 1, grain());
        }
        // Gate water-curtain softens slightly when Hero is in Water form to visually invite gliding right through!
        let curtain_alpha = if hero.form == super::sim::Form::Water { 0.48 } else { 0.92 };
        for (mesh, run) in [
            (foam, [t, 0.55 + 0.45 * flow, flow, 1.0]),
            (ribbons, [t, 0.55 + 0.45 * flow, flow, 0.0]),
            (curtain, [t, 0.65, curtain_alpha, 0.0]),
        ] {
            if let Some(mesh) = mesh {
                self.mat.set(c"timeFlow", run);
                self.mat.draw(mesh);
            }
        }
        unsafe {
            flush();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

fn draw_west_waterwheel(spin: f32) {
    let center = V::new(WHEEL_PLUNGE.0, terrain(WHEEL_PLUNGE.0, WHEEL_PLUNGE.1) + 1.25, WHEEL_PLUNGE.1);
    let axle = V::new(0., 0., 1.);
    let dir_a = V::new(1., 0., 0.);
    let r_outer = 1.35;
    let r_inner = 0.95;
    let half_w = 0.55;
    let wood = rgb(0x7c5a3d);
    let clay_rim = rgb(0xa37c5b);

    let quad = |a: V, b: V, c: V, d: V, col: Color| unsafe {
        rl::DrawTriangle3D(a, b, c, col);
        rl::DrawTriangle3D(a, c, d, col);
    };

    let segs = 12;
    for side in [-half_w, half_w] {
        let off = axle * side;
        for i in 0..segs {
            let a0 = spin + i as f32 * TAU / segs as f32;
            let a1 = spin + (i + 1) as f32 * TAU / segs as f32;
            let d0 = dir_a * a0.cos() + V::new(0., a0.sin(), 0.);
            let d1 = dir_a * a1.cos() + V::new(0., a1.sin(), 0.);
            quad(center + off + d0 * r_inner, center + off + d0 * r_outer, center + off + d1 * r_outer, center + off + d1 * r_inner, tint(clay_rim, 0.84 + 0.16 * a0.sin()));
        }
    }
    for i in 0..8 {
        let a = spin + i as f32 * TAU / 8.;
        let radial = dir_a * a.cos() + V::new(0., a.sin(), 0.);
        quad(
            center - axle * half_w + radial * (r_inner * 0.72),
            center - axle * half_w + radial * (r_outer * 1.12),
            center + axle * half_w + radial * (r_outer * 1.12),
            center + axle * half_w + radial * (r_inner * 0.72),
            wood,
        );
    }
}
