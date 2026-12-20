//! Stylized multi-tier waterfalls, hollowed-log stream ribbon, spinning raw-clay/wood
//! waterwheel, plunge-pool foam collars and cartoon splash droplets.
use super::{
    garden::{rgb, tint},
    gpu::{Material, Mesh, Triangles},
    scene::{CASCADE_PLUNGE, UPPER_WATER_LEVEL, WATER_LEVEL, WHEEL_PLUNGE},
    sim::Hero,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::TAU;

pub struct WaterFx {
    ribbons: Mesh,
    plunge_foam: Mesh,
    mat: Material,
}

/// Extrude a smooth curved 3D water ribbon along a polyline of `(center, half_width, normal)`.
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

        // 1. Main mossy cliff waterfall pouring from high NW upper spring SW rim into lower creek.
        let top_w = V::new(-10.45, UPPER_WATER_LEVEL + 0.01, -12.15);
        let lip_w = V::new(-10.95, UPPER_WATER_LEVEL - 0.02, -11.45);
        let bot_w = V::new(CASCADE_PLUNGE.0, WATER_LEVEL - 0.02, CASCADE_PLUNGE.1);
        let w_dir = V::new(bot_w.x - top_w.x, 0., bot_w.z - top_w.z).normalize();
        let w_side = V::new(-w_dir.z, 0., w_dir.x).normalize();
        let mut wf_pts = Vec::new();
        for i in 0..=16 {
            let t = i as f32 / 16.;
            let p = if t < 0.22 {
                let u = t / 0.22;
                top_w.lerp(lip_w, u)
            } else {
                let u = (t - 0.22) / 0.78;
                let xz = lip_w.lerp(bot_w, u);
                let y = lip_w.y + (bot_w.y - lip_w.y) * (u * u * 0.82 + u * 0.18);
                V::new(xz.x, y, xz.z)
            };
            let half_w = 0.52 + 0.16 * t;
            let n = (w_dir * (0.35 + 0.65 * t) + V::new(0., 1. - 0.75 * t, 0.)).normalize();
            wf_pts.push((p, half_w, n));
        }
        ribbon(&mut ribbons, &wf_pts, w_side, 0.15);

        // 2. Flowing water inside the elongated hollowed mossy log trough + plunge over waterwheel.
        let log_start = V::new(-8.55, UPPER_WATER_LEVEL + 0.075, -11.95);
        let log_end = V::new(-9.68, 0.30, -7.62);
        let wheel_hit = V::new(WHEEL_PLUNGE.0, WATER_LEVEL - 0.02, WHEEL_PLUNGE.1);
        let l_dir = V::new(log_end.x - log_start.x, 0., log_end.z - log_start.z).normalize();
        let l_side = V::new(-l_dir.z, 0., l_dir.x).normalize();
        let mut log_pts = Vec::new();
        for i in 0..=16 {
            let t = i as f32 / 16.;
            let p = if t < 0.78 {
                let u = t / 0.78;
                log_start.lerp(log_end, u)
            } else {
                let u = (t - 0.78) / 0.22;
                let xz = log_end.lerp(wheel_hit, u);
                let y = log_end.y + (wheel_hit.y - log_end.y) * (u * u * 0.75 + u * 0.25);
                V::new(xz.x, y, xz.z)
            };
            let half_w = if t < 0.78 { 0.16 } else { 0.17 + 0.06 * (t - 0.78) / 0.22 };
            let n = if t < 0.78 {
                V::new(0., 1., 0.)
            } else {
                (l_dir * 0.8 + V::new(0., 0.4, 0.)).normalize()
            };
            log_pts.push((p, half_w, n));
        }
        ribbon(&mut ribbons, &log_pts, l_side, 0.62);

        // 3. Tighter, crisper aerated foam collars cleanly elevated above water-wave Z-fighting range.
        foam_disc(
            &mut plunge_foam,
            V::new(CASCADE_PLUNGE.0, WATER_LEVEL + 0.040, CASCADE_PLUNGE.1),
            0.78,
            0.70,
            0.2,
        );
        foam_disc(
            &mut plunge_foam,
            V::new(WHEEL_PLUNGE.0, WATER_LEVEL + 0.040, WHEEL_PLUNGE.1),
            0.58,
            0.52,
            0.7,
        );

        Self {
            ribbons: ribbons.upload(),
            plunge_foam: plunge_foam.upload(),
            mat: Material::new(include_str!("waterfall.vert"), include_str!("waterfall.frag")),
        }
    }

    pub fn draw(&self, hero: &Hero, cam_pos: V, water_flow: f32) {
        let t = hero.time;
        let flow = water_flow.clamp(0.0, 1.0);
        // Waterwheel stands silent & still in Chapter 1 stagnant mode, spins vigorously once river flows!
        let wheel_spin = if flow > 0.15 { t * 2.35 * flow } else { 0.42 };
        draw_waterwheel(wheel_spin, flow);

        if flow < 0.15 {
            // Chapter 1 stagnant mode: occasional single crystal water droplet slipping off the
            // upper spring lip into the dry hollow log trough!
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
        draw_splash_droplets(t, flow);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

/// Occasional glistening single droplet slipping from the brimming upper spring lip into the dry log trough.
fn draw_single_cliff_drop(t: f32) {
    let period = 3.6;
    let u = (t % period) / period;
    if u < 0.24 {
        let f = u / 0.24;
        let start = V::new(-8.55, UPPER_WATER_LEVEL - 0.01, -11.95);
        let end = V::new(-8.75, UPPER_WATER_LEVEL - 0.22, -11.35);
        let pos = V::new(
            start.x + (end.x - start.x) * f,
            start.y + (end.y - start.y) * (f * f),
            start.z + (end.z - start.z) * f,
        );
        let r = 0.036 * (1.0 - 0.25 * f);
        unsafe {
            rl::DrawSphereEx(pos, r, 8, 8, rgb(0xc8f9ff));
        }
    }
}

/// Spinning raw sun-baked clay & weathered driftwood waterwheel at the log trough outlet.
fn draw_waterwheel(spin: f32, flow: f32) {
    let log_dir = V::new(-9.68 - (-8.55), 0., -7.62 - (-12.05)).normalize();
    let axle = V::new(-log_dir.z, 0., log_dir.x).normalize();
    let center = V::new(WHEEL_PLUNGE.0 + log_dir.x * 0.05, WATER_LEVEL + 0.25, WHEEL_PLUNGE.1 + log_dir.z * 0.05);
    let r_outer = 0.34;
    let r_inner = 0.23;
    let half_w = 0.22;

    let wood = rgb(0x7c5a3d);
    let clay_rim = rgb(0xa37c5b);
    let clay_dark = rgb(0x6e5138);
    let wet_foam = rgb(0xdffbf7);

    let quad = |a: V, b: V, c: V, d: V, col: Color| unsafe {
        rl::DrawTriangle3D(a, b, c, col);
        rl::DrawTriangle3D(a, c, d, col);
    };

    // Two raw baked-clay notched wheel rims.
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
            // Outer thickness rim
            let thick = axle * (if side > 0. { 0.045 } else { -0.045 });
            quad(p0_out, p0_out + thick, p1_out + thick, p1_out, tint(clay_dark, shade));
        }
    }

    // 8 wooden paddles + wet water splash shimmer on the descending paddles.
    for i in 0..8 {
        let a = spin + i as f32 * TAU / 8.;
        let radial = log_dir * a.cos() + V::new(0., a.sin(), 0.);
        let p_in_l = center - axle * half_w + radial * (r_inner * 0.72);
        let p_in_r = center + axle * half_w + radial * (r_inner * 0.72);
        let p_out_l = center - axle * half_w + radial * (r_outer * 1.08);
        let p_out_r = center + axle * half_w + radial * (r_outer * 1.08);
        let shade = 0.78 + 0.25 * a.sin().max(-0.4);
        quad(p_in_l, p_out_l, p_out_r, p_in_r, tint(wood, shade));
        // Subtle foam drip on paddles emerging from the bottom plunge (only when flowing).
        if flow > 0.25 && a.sin() < -0.15 && a.cos() > -0.2 {
            let f0 = p_out_l.lerp(p_out_r, 0.15);
            let f1 = p_out_l.lerp(p_out_r, 0.85);
            quad(f0, f1, f1 - V::new(0., 0.08, 0.), f0 - V::new(0., 0.08, 0.), wet_foam);
        }
    }
    // Horizontal driftwood axle beam.
    unsafe {
        rl::DrawCylinderEx(
            center - axle * 0.36,
            center + axle * 0.36,
            0.055,
            0.055,
            8,
            clay_dark,
        );
    }
}

/// Finer, livelier low-viscosity cartoon spray droplets arcing out of both plunge zones.
fn draw_splash_droplets(t: f32, flow: f32) {
    let sources = [
        (V::new(CASCADE_PLUNGE.0, WATER_LEVEL + 0.025, CASCADE_PLUNGE.1), 0.36_f32, 26_usize),
        (V::new(WHEEL_PLUNGE.0, WATER_LEVEL + 0.025, WHEEL_PLUNGE.1), 0.28_f32, 16_usize),
    ];
    for (origin, spread, count) in sources {
        for i in 0..count {
            let fi = i as f32;
            let period = 0.48 + (fi * 1.73).sin().abs() * 0.28;
            let life = ((t + fi * 0.163) % period) / period;
            let ang = fi * 2.39996 + (fi * 0.37).sin() * 0.4;
            let dist = spread * (0.18 + 1.05 * life);
            let peak = 0.15 + 0.20 * (fi * 3.17).cos().abs();
            let y = origin.y + 4. * peak * life * (1. - life);
            let pos = V::new(origin.x + ang.cos() * dist, y, origin.z + ang.sin() * dist);
            let r = (0.016 + 0.015 * (fi * 5.1).sin().abs()) * (1. - life * 0.72) * (life * 7.).min(1.) * flow;
            let alpha = ((1. - life * life) * 235. * flow) as u8;
            let col = Color::new(242, 255, 252, alpha);
            unsafe {
                rl::DrawSphereEx(pos, r, 6, 8, col);
            }
        }
    }
}
