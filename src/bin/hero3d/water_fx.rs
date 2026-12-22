//! Stylized multi-tier waterfalls, hollowed-log stream ribbon, spinning raw-clay/wood
//! waterwheel, plunge-pool foam collars and single cliff droplet for Zone 8 Cliff Spring.
use super::{
    garden::{rgb, tint},
    gpu::{Material, Mesh, Triangles},
    scene::{CASCADE_PLUNGE, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, WHEEL_PLUNGE},
    sim::Hero,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::TAU;

pub struct WaterFx {
    ribbons: Mesh,
    plunge_foam: Mesh,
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

        let trough_start = V::new(UPPER_POOL_X - 0.5, UPPER_WATER_LEVEL + 0.04, UPPER_POOL_Z + 2.1);
        let trough_end = V::new(WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.35, WHEEL_PLUNGE.1);
        let l_dir = V::new(trough_end.x - trough_start.x, 0., trough_end.z - trough_start.z).normalize();
        let l_side = V::new(-l_dir.z, 0., l_dir.x).normalize();
        let mut log_pts = Vec::new();
        for i in 0..=14 {
            let t = i as f32 / 14.;
            log_pts.push((trough_start.lerp(trough_end, t), 0.16, V::new(0., 1., 0.)));
        }
        ribbon(&mut ribbons, &log_pts, l_side, 0.5);
        foam_disc(
            &mut plunge_foam,
            V::new(CASCADE_PLUNGE.0, UPPER_WATER_LEVEL - 1.5, CASCADE_PLUNGE.1),
            0.7,
            0.65,
            0.2,
        );

        Self {
            ribbons: ribbons.upload(),
            plunge_foam: plunge_foam.upload(),
            mat: Material::new(include_str!("waterfall.vert"), include_str!("waterfall.frag")),
        }
    }

    pub fn draw(&self, hero: &Hero, cam_pos: V, water_flow: f32, use_tripo_props: bool) {
        let t = hero.time;
        let flow = water_flow.clamp(0.0, 1.0);
        // Chapter 1 remains dry/stagnant (flow ~ 0.06): waterwheel stands still, single droplet falls into dry trough!
        if !use_tripo_props {
            let wheel_spin = if flow > 0.15 { t * 2.35 * flow } else { 0.42 };
            draw_waterwheel(wheel_spin);
        }

        if flow < 0.15 {
            draw_single_cliff_drop(t);
            return;
        }

        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        self.mat.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        self.mat.set(c"timeFlow", [t, 0.45 + 0.55 * flow, flow, 1.0]);
        self.mat.draw(&self.plunge_foam);
        self.mat.set(c"timeFlow", [t, 0.45 + 0.55 * flow, flow, 0.0]);
        self.mat.draw(&self.ribbons);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

/// Occasional glistening single droplet slipping from the brimming Zone 8 upper spring into the dry log trough.
fn draw_single_cliff_drop(t: f32) {
    let period = 3.4;
    let u = (t % period) / period;
    if u < 0.28 {
        let f = u / 0.28;
        let start = V::new(UPPER_POOL_X - 0.5, UPPER_WATER_LEVEL - 0.01, UPPER_POOL_Z + 2.1);
        let end = V::new(UPPER_POOL_X - 0.7, UPPER_WATER_LEVEL - 0.28, UPPER_POOL_Z + 2.85);
        let pos = V::new(
            start.x + (end.x - start.x) * f,
            start.y + (end.y - start.y) * (f * f),
            start.z + (end.z - start.z) * f,
        );
        let r = 0.042 * (1.0 - 0.25 * f);
        unsafe {
            rl::DrawSphereEx(pos, r, 8, 8, rgb(0xc8f9ff));
        }
    }
}

fn draw_waterwheel(spin: f32) {
    let log_dir = V::new(WHEEL_PLUNGE.0 - (UPPER_POOL_X - 0.5), 0., WHEEL_PLUNGE.1 - (UPPER_POOL_Z + 2.1)).normalize();
    let axle = V::new(-log_dir.z, 0., log_dir.x).normalize();
    let center = V::new(WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.28, WHEEL_PLUNGE.1);
    let r_outer = 0.42;
    let r_inner = 0.28;
    let half_w = 0.24;

    let wood = rgb(0x7c5a3d);
    let clay_rim = rgb(0xa37c5b);
    let clay_dark = rgb(0x6e5138);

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
            let dir0 = log_dir * a0.cos() + V::new(0., a0.sin(), 0.);
            let dir1 = log_dir * a1.cos() + V::new(0., a1.sin(), 0.);
            let p0_in = center + off + dir0 * r_inner;
            let p0_out = center + off + dir0 * r_outer;
            let p1_in = center + off + dir1 * r_inner;
            let p1_out = center + off + dir1 * r_outer;
            let shade = 0.82 + 0.22 * a0.sin();
            quad(p0_in, p0_out, p1_out, p1_in, tint(clay_rim, shade));
        }
    }
    for i in 0..8 {
        let a = spin + i as f32 * TAU / 8.;
        let radial = log_dir * a.cos() + V::new(0., a.sin(), 0.);
        let p_in_l = center - axle * half_w + radial * (r_inner * 0.72);
        let p_in_r = center + axle * half_w + radial * (r_inner * 0.72);
        let p_out_l = center - axle * half_w + radial * (r_outer * 1.08);
        let p_out_r = center + axle * half_w + radial * (r_outer * 1.08);
        quad(p_in_l, p_out_l, p_out_r, p_in_r, tint(wood, 0.85));
    }
    unsafe {
        rl::DrawCylinderEx(center - axle * 0.4, center + axle * 0.4, 0.06, 0.06, 8, clay_dark);
    }
}
