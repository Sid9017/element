//! Style #6 Flat Bubbling Spring Water Puddle & Strain-to-Melt Transformation.
//!
//! Strictly NO specular highlights and NO outer borders:
//! - Strain (`Straining`): pure black orb compresses & trembles with `> <` eyes (matching Fire's strain!)
//! - Melt-Splash (`Splashing`): viscosity drops to ultra-low `FluidMaterial::WATER` (`0.012`),
//!   collapsing & spreading wide into a sloshy flat puddle while tossing flat translucent water drops
//! - Steady Puddle (`Liquid`): Style #6 sea-glass aqua radial gradient + soft capillary top ripples
//!   + flat translucent pale-aqua rising bubbles inside the flattened puddle silhouette
//! - Condense (`Condensing`): smoothly gathers back into the compact black Origin Gel orb

use crate::fluid_hero::{FluidHero, FluidMaterial, Vec2, N_VERTS};
use crate::vector_aa::{draw_aa_circle, draw_aa_polygon, BLACK};
use raylib_sys::{self as ffi, Color};
use std::f32::consts::{PI, TAU};

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t).round() as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t).round() as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t).round() as u8,
        a: (a.a as f32 + (b.a as f32 - a.a as f32) * t).round() as u8,
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn next_rand(state: &mut u64) -> f32 {
    let mut x = *state;
    if x == 0 {
        x = 0xD1B5_4A32_D192_ED03;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    ((x >> 40) as f32) / ((1u32 << 24) as f32)
}

fn rand_range(state: &mut u64, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * next_rand(state)
}

#[inline]
unsafe fn emit_tri(a: Vec2, ca: Color, b: Vec2, cb: Color, c: Vec2, cc: Color) {
    let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if cross <= 0.0 {
        ffi::rlColor4ub(ca.r, ca.g, ca.b, ca.a);
        ffi::rlVertex2f(a.x, a.y);
        ffi::rlColor4ub(cb.r, cb.g, cb.b, cb.a);
        ffi::rlVertex2f(b.x, b.y);
        ffi::rlColor4ub(cc.r, cc.g, cc.b, cc.a);
        ffi::rlVertex2f(c.x, c.y);
    } else {
        ffi::rlColor4ub(ca.r, ca.g, ca.b, ca.a);
        ffi::rlVertex2f(a.x, a.y);
        ffi::rlColor4ub(cc.r, cc.g, cc.b, cc.a);
        ffi::rlVertex2f(c.x, c.y);
        ffi::rlColor4ub(cb.r, cb.g, cb.b, cb.a);
        ffi::rlVertex2f(b.x, b.y);
    }
}

fn polygon_outward_normals(pts: &[Vec2]) -> Vec<Vec2> {
    let n = pts.len();
    let mut area = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area += a.x * b.y - b.x * a.y;
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let t = next.sub(prev);
        let l = t.len().max(1e-5);
        normals.push(Vec2::new(t.y / l * sign, -t.x / l * sign));
    }
    normals
}

#[derive(Clone, Copy)]
pub struct WaterDrop {
    pos: Vec2,
    vel: Vec2,
    radius: f32,
    age: f32,
    max_age: f32,
}

#[derive(Clone, Copy)]
struct FlatBubble {
    ux: f32,    // normalized horizontal position across puddle (-0.68..0.68)
    phase: f32, // vertical cycle 0..1
    speed: f32,
    wobble: f32,
    r_mult: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WaterState {
    Off,
    Straining,
    Splashing,
    Liquid,
    Condensing,
}

pub struct WaterFx {
    pub state: WaterState,
    pub strain: f32,
    strain_dur: f32,
    pub splash_t: f32,
    pub condense_t: f32,
    splash_energy: f32,
    prev_airborne: bool,
    rng: u64,
    drops: Vec<WaterDrop>,
    bubbles: [FlatBubble; 7],
}

impl WaterFx {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ (d.as_secs().wrapping_mul(0x517C_C1B7)))
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self {
            state: WaterState::Off,
            strain: 0.0,
            strain_dur: 0.42,
            splash_t: 0.0,
            condense_t: 0.0,
            splash_energy: 0.0,
            prev_airborne: false,
            rng: seed | 1,
            drops: Vec::with_capacity(14),
            bubbles: [
                FlatBubble { ux: -0.58, phase: 0.12, speed: 0.28, wobble: 0.6, r_mult: 0.105 },
                FlatBubble { ux: 0.60, phase: 0.44, speed: 0.24, wobble: 2.1, r_mult: 0.095 },
                FlatBubble { ux: -0.34, phase: 0.72, speed: 0.32, wobble: 3.4, r_mult: 0.072 },
                FlatBubble { ux: 0.34, phase: 0.20, speed: 0.26, wobble: 4.8, r_mult: 0.080 },
                FlatBubble { ux: 0.04, phase: 0.84, speed: 0.30, wobble: 1.5, r_mult: 0.064 },
                FlatBubble { ux: -0.68, phase: 0.56, speed: 0.22, wobble: 5.2, r_mult: 0.068 },
                FlatBubble { ux: 0.48, phase: 0.78, speed: 0.34, wobble: 2.9, r_mult: 0.060 },
            ],
        }
    }

    pub fn water_mix(&self) -> f32 {
        match self.state {
            WaterState::Off | WaterState::Straining => 0.0,
            WaterState::Splashing => smoothstep((self.splash_t / 0.28).min(1.0)),
            WaterState::Liquid => 1.0,
            WaterState::Condensing => (1.0 - smoothstep(self.condense_t)).max(0.0),
        }
    }

    pub fn strain_jitter(&self, time: f32) -> Vec2 {
        if self.state == WaterState::Straining {
            let a = (0.35 + self.strain * self.strain) * 2.5;
            Vec2::new((time * 76.0).sin() * a, (time * 94.0).cos() * a * 0.45)
        } else {
            Vec2::default()
        }
    }

    /// Starts the Origin -> Strain (`> <` tremble) -> Melt into low-viscosity Puddle sequence!
    pub fn start_morph_to_water(&mut self, hero: &mut FluidHero) {
        if self.state == WaterState::Off || self.state == WaterState::Condensing {
            self.state = WaterState::Straining;
            self.strain = 0.0;
            self.strain_dur = 0.42;
            self.splash_t = 0.0;
            self.condense_t = 0.0;
            // Stay compact Origin Gel during the straining phase, then drop viscosity at melt!
            hero.mat = FluidMaterial::ORIGIN_GEL;
        }
    }

    fn apply_strain_tremor(&self, hero: &mut FluidHero, dt: f32, floor_y: f32) {
        let p = self.strain;
        let c = hero.centroid();
        let tremor_amp = (0.25 + p * p) * 5.0;
        let jitter_x = (hero.time * 72.0).sin() * tremor_amp + (hero.time * 119.0).cos() * tremor_amp * 0.45;
        let jitter_y = (hero.time * 89.0).cos() * tremor_amp * 0.40;

        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            let local_vib = (hero.time * 86.0 + i as f32 * 1.7).sin() * tremor_amp * 0.55;
            // Slight inward squeeze & downward brace before melting flat into a puddle!
            hero.vel[i].x += (-rel.x * 2.4 * p + (jitter_x + local_vib) * 26.0) * dt;
            hero.vel[i].y += (145.0 * p - rel.y * 1.4 * p + jitter_y * 20.0) * dt;
            if hero.pos[i].y > floor_y {
                hero.pos[i].y = floor_y;
            }
        }
        hero.impact_squint = (0.55 + p * 0.45).min(1.0);
    }

    fn trigger_puddle_melt(&mut self, hero: &mut FluidHero) {
        self.state = WaterState::Splashing;
        self.splash_t = 0.0;
        self.strain = 0.0;
        self.splash_energy = 1.0;
        hero.impact_squint = 0.0;
        // Drop viscosity dramatically so the body collapses & spreads into a runny puddle!
        hero.mat = FluidMaterial::WATER;

        let c = hero.centroid();
        let r = hero.radius;
        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            let nx = (rel.x / r.max(1.0)).clamp(-1.4, 1.4);
            let ny = (rel.y / r.max(1.0)).clamp(-1.4, 1.4);
            // Melt outward horizontally into a wide puddle while the top slumps down smoothly without pinching corners!
            let spread_x = nx * 195.0;
            let collapse_y = if ny < 0.0 { 115.0 * (-ny) } else { 20.0 };
            let ripple = (nx * 4.5).sin() * 42.0;
            hero.vel[i].x += spread_x;
            hero.vel[i].y += collapse_y + ripple;
        }

        // Toss 5..7 flat translucent spring-water teardrops out from the puddle splash!
        let n_drops = 5 + (next_rand(&mut self.rng) * 3.0) as usize;
        self.spawn_splash_drops(c, r, n_drops, 1.0);
    }

    pub fn condense_to_origin(&mut self, hero: &mut FluidHero) {
        if self.state == WaterState::Off || self.state == WaterState::Condensing {
            return;
        }
        if self.state == WaterState::Straining {
            self.cancel_instant();
            hero.impact_squint = 0.0;
            hero.mat = FluidMaterial::ORIGIN_GEL;
            return;
        }
        self.state = WaterState::Condensing;
        self.condense_t = 0.0;
        self.splash_energy = 0.85;
        hero.mat = FluidMaterial::ORIGIN_GEL;
        // Gather the wide flat puddle smoothly inward along the ground into the upright black Origin orb + splash droplets!
        let c = hero.centroid();
        let r = hero.radius;
        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            hero.vel[i].x = -rel.x * 2.6;
            hero.vel[i].y = 0.0;
        }
        self.spawn_splash_drops(c, r, 8, 1.12);
    }

    pub fn cancel_instant(&mut self) {
        self.state = WaterState::Off;
        self.strain = 0.0;
        self.splash_t = 0.0;
        self.condense_t = 0.0;
        self.splash_energy = 0.0;
        self.drops.clear();
    }

    fn spawn_splash_drops(&mut self, c: Vec2, r: f32, count: usize, intensity: f32) {
        self.rng ^= (c.x.to_bits() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        for _ in 0..count {
            let ang = rand_range(&mut self.rng, -2.84, -0.30);
            let dist = r * rand_range(&mut self.rng, 0.78, 1.15);
            let spd = rand_range(&mut self.rng, 135.0, 265.0) * intensity;
            let radius = rand_range(&mut self.rng, 4.0, 8.2) * (0.78 + 0.25 * intensity);
            self.drops.push(WaterDrop {
                pos: c.add(Vec2::new(ang.cos() * dist, ang.sin() * dist * 0.78)),
                vel: Vec2::new(
                    ang.cos() * spd * 1.18,
                    ang.sin() * spd - rand_range(&mut self.rng, 55.0, 115.0) * intensity,
                ),
                radius,
                age: 0.0,
                max_age: rand_range(&mut self.rng, 0.44, 0.74),
            });
        }
    }

    pub fn update(&mut self, dt: f32, hero: &mut FluidHero, floor_y: f32) {
        match self.state {
            WaterState::Off => {}
            WaterState::Straining => {
                self.strain = (self.strain + dt / self.strain_dur.max(0.15)).min(1.0);
                self.apply_strain_tremor(hero, dt, floor_y);
                if self.strain >= 1.0 {
                    self.trigger_puddle_melt(hero);
                }
            }
            WaterState::Splashing => {
                self.splash_t += dt / 0.58;
                if self.splash_t >= 1.0 {
                    self.state = WaterState::Liquid;
                    self.splash_t = 1.0;
                }
            }
            WaterState::Liquid => {
                // Micro-splash flat droplets when landing hard back into a puddle!
                let (_, _, _, max_y) = hero.bounds();
                let airborne = max_y < floor_y - 10.0;
                let vy = hero.mean_vel().y;
                if self.prev_airborne && !airborne && vy > 130.0 {
                    let imp = ((vy - 110.0) / 360.0).clamp(0.4, 1.0);
                    self.splash_energy = (self.splash_energy + imp * 0.75).min(1.0);
                    let n = 2 + (imp * 3.0) as usize;
                    self.spawn_splash_drops(hero.centroid(), hero.radius, n, imp * 0.82);
                }
                self.prev_airborne = airborne;
            }
            WaterState::Condensing => {
                self.condense_t += dt / 0.62;
                // Keep condensing puddle grounded smoothly instead of popping high into the air from shape-match rebound!
                if self.condense_t < 0.45 {
                    for v in &mut hero.vel {
                        if v.y < -45.0 {
                            v.y = -45.0;
                        }
                    }
                }
                if self.condense_t >= 1.0 {
                    self.state = WaterState::Off;
                    self.condense_t = 0.0;
                }
            }
        }

        self.splash_energy = (self.splash_energy - dt * 1.9).max(0.0);

        let vx_norm = (hero.mean_vel().x / hero.mat.max_speed.max(1.0)).clamp(-1.2, 1.2);
        for b in &mut self.bubbles {
            b.phase = (b.phase + dt * b.speed) % 1.0;
            // Internal rolling circulation: upper bubbles roll forward with the wave, lower bubbles circulate back!
            let height_sign = (b.phase - 0.42) * 2.0; // negative near floor, positive near crown
            b.ux += vx_norm * height_sign * dt * 1.15;
            if b.ux > 0.72 {
                b.ux -= 1.44;
            } else if b.ux < -0.72 {
                b.ux += 1.44;
            }
        }

        for d in &mut self.drops {
            d.age += dt;
            d.vel.y += 560.0 * dt;
            d.vel.x *= (1.0 - dt * 0.75).max(0.0);
            d.pos = d.pos.add(d.vel.scale(dt));
            if d.pos.y > floor_y - 1.5 {
                d.pos.y = floor_y - 1.5;
                d.age = d.age.max(d.max_age * 0.86);
            }
        }
        self.drops.retain(|d| d.age < d.max_age);
    }

    pub fn draw_drops(&self, aa_px: f32) {
        for d in &self.drops {
            draw_flat_water_drop(d, aa_px);
        }
    }

    /// Style #6 Flat Bubbling Spring Water Puddle — strictly ZERO specular highlights, ZERO borders!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_body(
        &self,
        contour: &[Vec2],
        center: Vec2,
        vel: Vec2,
        radius: f32,
        time: f32,
        floor_y: f32,
        aa_px: f32,
    ) {
        let mix = self.water_mix();
        if mix <= 0.005 {
            return;
        }
        let n = contour.len();
        if n < 3 {
            return;
        }

        // Silky calm edge when idle (ZERO tremble!); smooth rolling capillary waves ONLY during splash or horizontal rolling!
        let speed = vel.x.abs();
        let move_ripple = ((speed - 28.0) / 340.0).clamp(0.0, 1.0);
        let ripple_amp = (self.splash_energy * 3.8 + move_ripple * 2.1) * mix;
        let mut rippled: Vec<Vec2> = Vec::with_capacity(n);
        for &p in contour {
            let mut q = p;
            if ripple_amp > 0.05 {
                let rel = p.sub(center);
                let len = rel.len().max(1.0);
                let ang = rel.y.atan2(rel.x);
                let floor_gap = ((floor_y - p.y) / 14.0).clamp(0.0, 1.0);
                let wave = (ang * 3.0 - time * 4.5).sin() * 0.7 + (ang * 5.0 + time * 5.8).cos() * 0.3;
                let disp = wave * ripple_amp * floor_gap;
                q = p.add(rel.scale(disp / len));
            }
            if q.y > floor_y + 0.6 {
                q.y = floor_y + 0.6;
            }
            rippled.push(q);
        }

        // Compute live puddle bounding box FIRST so inner gradient center stays strictly inside the puddle
        // (eliminates any chance of ring self-intersection!) and bubbles fit cleanly inside the wide flat puddle!
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for &p in &rippled {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let hw = ((max_x - min_x) * 0.5).max(14.0);
        let hh = ((max_y - min_y) * 0.5).max(10.0);
        let box_c = Vec2::new((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);

        // 14-ring concentric smooth Style #6 sea-glass aqua radial gradient (ZERO borders, ZERO highlights!)
        const RINGS: usize = 14;
        let inner_c = Vec2::new(box_c.x, min_y + (max_y - min_y) * 0.56);
        let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
        let mut ring_cols: Vec<Color> = Vec::with_capacity(RINGS);

        for r_idx in 1..=RINGS {
            let frac = r_idx as f32 / RINGS as f32;
            let mut pts = Vec::with_capacity(n);
            for &p in &rippled {
                let rel = p.sub(box_c);
                let anchor = box_c.lerp(inner_c, 1.0 - frac);
                pts.push(anchor.add(rel.scale(frac)));
            }
            rings.push(pts);
            let col = lerp_c(rgba(82, 212, 238, 196), rgba(26, 158, 214, 224), smoothstep(frac));
            ring_cols.push(lerp_c(BLACK, col, mix));
        }

        let center_col = lerp_c(BLACK, rgba(82, 212, 238, 196), mix);
        let outer_pts = &rings[RINGS - 1];
        let outer_col = ring_cols[RINGS - 1];
        let outer_zero = Color { a: 0, ..outer_col };
        let normals = polygon_outward_normals(outer_pts);
        let aa_outer: Vec<Vec2> = (0..n)
            .map(|i| outer_pts[i].add(normals[i].scale(aa_px * 1.05)))
            .collect();

        unsafe {
            ffi::rlBegin(ffi::RL_TRIANGLES as i32);
            for i in 0..n {
                let j = (i + 1) % n;
                emit_tri(inner_c, center_col, rings[0][i], ring_cols[0], rings[0][j], ring_cols[0]);
            }
            for r_idx in 0..(RINGS - 1) {
                let ca = ring_cols[r_idx];
                let cb = ring_cols[r_idx + 1];
                let ra = &rings[r_idx];
                let rb = &rings[r_idx + 1];
                for i in 0..n {
                    let j = (i + 1) % n;
                    emit_tri(ra[i], ca, rb[i], cb, rb[j], cb);
                    emit_tri(ra[i], ca, rb[j], cb, ra[j], ca);
                }
            }
            for i in 0..n {
                let j = (i + 1) % n;
                emit_tri(outer_pts[i], outer_col, aa_outer[i], outer_zero, aa_outer[j], outer_zero);
                emit_tri(outer_pts[i], outer_col, aa_outer[j], outer_zero, outer_pts[j], outer_col);
            }
            ffi::rlEnd();
        }

        // 7 flat translucent pale-aqua rising bubbles inside the puddle (ZERO white shine dots!)
        for b in &self.bubbles {
            let fade = (b.phase * PI).sin().powf(0.65) * mix;
            if fade < 0.05 {
                continue;
            }
            let sway = (time * 3.0 + b.wobble).sin() * hw * 0.05;
            let bx = box_c.x + b.ux * hw * 0.92 + sway;
            let by = box_c.y + (0.64 - b.phase * 1.28) * hh * 0.85;
            let rel_n = ((bx - box_c.x) / hw).powi(2) + ((by - box_c.y) / hh).powi(2);
            if rel_n < 0.66 {
                let br = radius * b.r_mult * (0.72 + 0.28 * (hh / radius).clamp(0.45, 1.1));
                draw_aa_circle(
                    Vec2::new(bx, by),
                    br,
                    rgba(182, 244, 255, (fade * 126.0) as u8),
                    aa_px,
                );
            }
        }
    }
}

/// Pure flat, highlight-free, border-free velocity-stretched spring-water teardrop.
fn draw_flat_water_drop(d: &WaterDrop, aa_px: f32) {
    let p = (d.age / d.max_age).clamp(0.0, 1.0);
    if p >= 1.0 {
        return;
    }
    let fade = (1.0 - ((p - 0.52) / 0.48).clamp(0.0, 1.0)).powf(1.3);
    let r = d.radius * (1.0 - p * 0.36);
    if r < 1.0 {
        return;
    }
    let spd = d.vel.len();
    let (dx, dy) = if spd > 8.0 {
        (d.vel.x / spd, d.vel.y / spd)
    } else {
        (0.0, 1.0)
    };
    let stretch = (1.0 + (spd / 280.0).min(0.80)).clamp(1.0, 1.80);
    let px = -dy;
    let py = dx;

    const N: usize = 18;
    let mut pts = Vec::with_capacity(N);
    for i in 0..N {
        let a = i as f32 * TAU / N as f32;
        let ca = a.cos();
        let sa = a.sin();
        let along = if ca >= 0.0 {
            ca * r * (1.0 + (stretch - 1.0) * 0.42)
        } else {
            ca * r * (1.0 + (stretch - 1.0) * 1.40)
        };
        let taper = if ca < 0.0 { (1.0 + ca * 0.48).max(0.34) } else { 1.0 };
        let across = sa * r * 0.86 * taper;
        pts.push(Vec2::new(
            d.pos.x + dx * along + px * across,
            d.pos.y + dy * along + py * across,
        ));
    }
    let col = rgba(52, 192, 230, (fade * 208.0) as u8);
    draw_aa_polygon(d.pos, &pts, col, aa_px);
}
