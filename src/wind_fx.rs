//! Style #3 Wind / Gas Form ("POPCORN PUFF" — 爆米花蓬松云团) with:
//! - Compact black-orb straining tremble (`> <` eyes, zero extra particles)
//! - Instantaneous Popcorn-Pop burst (`~1.48x` fluffy cloud-floret expansion + upward kernel hop!)
//! - Buoyant Style #3 translucent Popcorn-Puff cloud/gas hybrid body (7 cohesive velvety florets,
//!   unified soft vapor core glow, 2 playful trailing mini cloudlets, ZERO borders, ZERO highlights!)
//! - Zelda: Breath of the Wild–inspired circular stamina countdown ring floating beside the hero
//!   (emerald-jade -> pulsing amber-red warning below 28% -> graceful vapor deflate back to Origin!)

use crate::fluid_hero::{FluidHero, FluidMaterial, Vec2, N_VERTS};
use raylib_sys::{self as ffi, Color};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const WIND_DURATION_SECS: f32 = 6.5;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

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

fn with_a_scale(c: Color, scale: f32) -> Color {
    Color {
        a: (c.a as f32 * scale.clamp(0.0, 1.0)).round() as u8,
        ..c
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn next_rand(state: &mut u64) -> f32 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
    ((v >> 40) as u32) as f32 / 16_777_215.0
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

/// Silky smooth GPU radial-feathered cloud/vapor puff (zero onion-ring banding, zero borders!).
fn draw_soft_puff(c: Vec2, rx: f32, ry: f32, core_col: Color, rim_col: Color, solid_frac: f32) {
    if core_col.a == 0 && rim_col.a == 0 {
        return;
    }
    const SEGS: usize = 36;
    const RINGS: usize = 8;
    let ring_col = |t: f32| -> Color {
        let base = lerp_c(core_col, rim_col, smoothstep(t));
        let alpha_mult = if t <= solid_frac {
            1.0
        } else {
            let u = ((t - solid_frac) / (1.0 - solid_frac).max(0.05)).clamp(0.0, 1.0);
            (1.0 - smoothstep(u)).powf(1.35)
        };
        Color {
            a: (base.a as f32 * alpha_mult).round() as u8,
            ..base
        }
    };

    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut cols: Vec<Color> = Vec::with_capacity(RINGS);
    for r_i in 1..=RINGS {
        let frac = r_i as f32 / RINGS as f32;
        let mut pts = Vec::with_capacity(SEGS);
        for s in 0..SEGS {
            let a = s as f32 * TAU / SEGS as f32;
            pts.push(Vec2::new(c.x + a.cos() * rx * frac, c.y + a.sin() * ry * frac));
        }
        rings.push(pts);
        cols.push(ring_col(frac));
    }

    let c0 = ring_col(0.0);
    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for s in 0..SEGS {
            let n = (s + 1) % SEGS;
            emit_tri(c, c0, rings[0][s], cols[0], rings[0][n], cols[0]);
        }
        for r_i in 0..(RINGS - 1) {
            let ca = cols[r_i];
            let cb = cols[r_i + 1];
            for s in 0..SEGS {
                let n = (s + 1) % SEGS;
                emit_tri(rings[r_i][s], ca, rings[r_i + 1][s], cb, rings[r_i + 1][n], cb);
                emit_tri(rings[r_i][s], ca, rings[r_i + 1][n], cb, rings[r_i][n], ca);
            }
        }
        ffi::rlEnd();
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WindState {
    Off,
    Straining,
    Popping,
    Floating,
    Deflating,
}

#[derive(Clone, Copy)]
struct PopCloudlet {
    pos: Vec2,
    vel: Vec2,
    r0: f32,
    r1: f32,
    age: f32,
    max_age: f32,
}

pub struct WindFx {
    pub state: WindState,
    pub strain: f32,
    pub strain_dur: f32,
    pub pop_t: f32,
    pub deflate_t: f32,
    pub stamina: f32,       // 1.0 -> 0.0 countdown fraction
    pub drain_tail: f32,    // Slightly lagging fraction for authentic BotW receding slice
    pub ring_alpha: f32,    // Smooth fade-in/out for the BotW ring
    pub rng: u64,
    cloudlets: Vec<PopCloudlet>,
    // Smooth trailing lag offset for the 2 playful companion mini cloudlets
    trail_lag: Vec2,
}

impl WindFx {
    pub fn new() -> Self {
        Self {
            state: WindState::Off,
            strain: 0.0,
            strain_dur: 0.40,
            pop_t: 0.0,
            deflate_t: 0.0,
            stamina: 0.0,
            drain_tail: 0.0,
            ring_alpha: 0.0,
            rng: 0xC10D_5A37_9B41_2D8F,
            cloudlets: Vec::new(),
            trail_lag: Vec2::default(),
        }
    }

    pub fn wind_mix(&self) -> f32 {
        match self.state {
            WindState::Off | WindState::Straining => 0.0,
            WindState::Popping => smoothstep((self.pop_t * 5.2).min(1.0)),
            WindState::Floating => 1.0,
            WindState::Deflating => (1.0 - smoothstep(self.deflate_t)).max(0.0),
        }
    }

    /// Smooth fade-in (0 -> 1) for the re-condensing black Origin orb during Wind Deflating (ZERO 1-frame snap!).
    pub fn origin_reveal(&self) -> f32 {
        match self.state {
            WindState::Deflating => smoothstep((self.deflate_t / 0.52).clamp(0.0, 1.0)),
            WindState::Off | WindState::Straining => 1.0,
            _ => 0.0,
        }
    }

    /// Popcorn-pop scale envelope: sudden radial pop (`~1.48x`) -> playful elastic settle to `1.0x`!
    pub fn pop_scale(&self) -> f32 {
        match self.state {
            WindState::Popping => {
                let t = self.pop_t.clamp(0.0, 1.0);
                if t < 0.22 {
                    let u = t / 0.22;
                    let ease = 1.0 - (1.0 - u).powi(3);
                    0.76 + 0.72 * ease // Snaps rapidly to 1.48x!
                } else {
                    let u = (t - 0.22) / 0.78;
                    let damp = (-u * 5.0).exp();
                    1.0 + 0.48 * damp * (u * 5.2).cos()
                }
            }
            WindState::Deflating => 1.0 + smoothstep(self.deflate_t) * 0.34,
            _ => 1.0,
        }
    }

    pub fn strain_jitter(&self, time: f32) -> Vec2 {
        if self.state == WindState::Straining {
            let a = (0.35 + self.strain * self.strain) * 2.6;
            Vec2::new((time * 82.0).sin() * a, (time * 98.0).cos() * a * 0.50)
        } else {
            Vec2::default()
        }
    }

    /// Starts the Origin -> Straining (`> <` inward tremble) -> Popcorn-Pop into Wind Cloud!
    pub fn start_morph_to_wind(&mut self, hero: &mut FluidHero) {
        if self.state == WindState::Off || self.state == WindState::Deflating {
            self.state = WindState::Straining;
            self.strain = 0.0;
            self.strain_dur = 0.40;
            self.pop_t = 0.0;
            self.deflate_t = 0.0;
            self.stamina = 1.0;
            self.drain_tail = 1.0;
            // Stay compact Origin Gel during the pressure-building strain, then POP into buoyant Wind!
            hero.mat = FluidMaterial::ORIGIN_GEL;
        }
    }

    /// Gently disperses the cloud back into Origin black orb (called on stamina 0% OR Hold-B).
    pub fn deflate_to_origin(&mut self, hero: &mut FluidHero) {
        if self.state == WindState::Off || self.state == WindState::Deflating {
            return;
        }
        if self.state == WindState::Straining {
            self.cancel_instant();
            hero.impact_squint = 0.0;
            hero.mat = FluidMaterial::ORIGIN_GEL;
            return;
        }
        self.state = WindState::Deflating;
        self.deflate_t = 0.0;
        hero.mat = FluidMaterial::ORIGIN_GEL;
        let c = hero.centroid();
        let r = hero.radius;
        // Release 9 clear dispersing cloudlets drifting outward as the black orb condenses back
        self.spawn_pop_cloudlets(c, r, 9, 1.05);
        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            hero.vel[i].x = hero.vel[i].x * 0.55 - rel.x * 3.4;
            hero.vel[i].y = hero.vel[i].y * 0.45 - rel.y * 3.4 + 45.0;
        }
    }

    pub fn cancel_instant(&mut self) {
        self.state = WindState::Off;
        self.strain = 0.0;
        self.pop_t = 0.0;
        self.deflate_t = 0.0;
        self.stamina = 0.0;
        self.drain_tail = 0.0;
        self.ring_alpha = 0.0;
        self.cloudlets.clear();
    }

    fn apply_strain_tremor(&self, hero: &mut FluidHero, dt: f32, floor_y: f32) {
        let p = self.strain;
        let c = hero.centroid();
        let tremor_amp = (0.28 + p * p) * 5.2;
        let jitter_x = (hero.time * 76.0).sin() * tremor_amp + (hero.time * 124.0).cos() * tremor_amp * 0.45;
        let jitter_y = (hero.time * 92.0).cos() * tremor_amp * 0.45;

        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            let local_vib = (hero.time * 90.0 + i as f32 * 1.9).sin() * tremor_amp * 0.55;
            // Compact inward kernel compression right before popping like popcorn!
            hero.vel[i].x += (-rel.x * 3.6 * p + (jitter_x + local_vib) * 26.0) * dt;
            hero.vel[i].y += (-rel.y * 2.8 * p + 120.0 * p + jitter_y * 22.0) * dt;
            if hero.pos[i].y > floor_y {
                hero.pos[i].y = floor_y;
            }
        }
        hero.impact_squint = (0.60 + p * 0.40).min(1.0);
    }

    fn trigger_popcorn_pop(&mut self, hero: &mut FluidHero) {
        self.state = WindState::Popping;
        self.pop_t = 0.0;
        self.strain = 0.0;
        self.stamina = 1.0;
        self.drain_tail = 1.0;
        hero.impact_squint = 0.0;
        hero.jump_launch_timer = 0.16;
        hero.mat = FluidMaterial::WIND_CLOUD;

        let c = hero.centroid();
        let r = hero.radius;
        // Crisp joyful popcorn-kernel POP upward off the floor + radial puff expansion!
        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            let dir_x = (rel.x / r.max(1.0)).clamp(-1.3, 1.3);
            let dir_y = (rel.y / r.max(1.0)).clamp(-1.3, 1.3);
            hero.vel[i].x = hero.vel[i].x * 0.5 + dir_x * 135.0;
            hero.vel[i].y = -255.0 + dir_y * 110.0;
        }
        // Scatter 7 plump mini popcorn-cloudlets outward in a lively 360-degree puff!
        self.spawn_pop_cloudlets(c, r, 7, 1.0);
    }

    fn spawn_pop_cloudlets(&mut self, c: Vec2, r: f32, count: usize, intensity: f32) {
        self.rng ^= (c.x.to_bits() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for k in 0..count {
            let base_a = (k as f32 / count.max(1) as f32) * TAU;
            let ang = base_a + rand_range(&mut self.rng, -0.32, 0.32);
            let dist = r * rand_range(&mut self.rng, 0.65, 1.05);
            let spd = rand_range(&mut self.rng, 95.0, 185.0) * intensity;
            let r0 = r * rand_range(&mut self.rng, 0.24, 0.36);
            self.cloudlets.push(PopCloudlet {
                pos: c.add(Vec2::new(ang.cos() * dist, ang.sin() * dist * 0.88)),
                vel: Vec2::new(ang.cos() * spd * 1.10, ang.sin() * spd - 30.0 * intensity),
                r0,
                r1: r0 * rand_range(&mut self.rng, 1.35, 1.75),
                age: 0.0,
                max_age: rand_range(&mut self.rng, 0.36, 0.62),
            });
        }
    }

    /// Steps Wind state & BotW stamina countdown. Returns `true` on the frame stamina expires to Origin!
    pub fn update(&mut self, dt: f32, hero: &mut FluidHero, floor_y: f32) -> bool {
        let mut expired_to_origin = false;

        match self.state {
            WindState::Off => {
                self.ring_alpha = (self.ring_alpha - dt * 5.0).max(0.0);
            }
            WindState::Straining => {
                self.strain = (self.strain + dt / self.strain_dur.max(0.15)).min(1.0);
                self.apply_strain_tremor(hero, dt, floor_y);
                if self.strain >= 1.0 {
                    self.trigger_popcorn_pop(hero);
                }
            }
            WindState::Popping => {
                self.pop_t += dt / 0.42;
                self.ring_alpha = (self.ring_alpha + dt * 6.5).min(1.0);
                self.stamina = (self.stamina - dt / WIND_DURATION_SECS).max(0.0);
                if self.pop_t >= 1.0 {
                    self.state = WindState::Floating;
                    self.pop_t = 1.0;
                }
            }
            WindState::Floating => {
                self.ring_alpha = (self.ring_alpha + dt * 5.5).min(1.0);
                self.stamina = (self.stamina - dt / WIND_DURATION_SECS).max(0.0);
                if self.stamina <= 0.0 {
                    self.deflate_to_origin(hero);
                    expired_to_origin = true;
                }
            }
            WindState::Deflating => {
                self.deflate_t += dt / 0.65;
                self.ring_alpha = (self.ring_alpha - dt * 4.5).max(0.0);
                if self.deflate_t >= 1.0 {
                    self.state = WindState::Off;
                    self.deflate_t = 0.0;
                }
            }
        }

        // Smooth lagging drain tail for authentic BotW stamina wheel feel
        let target_tail = (self.stamina + 0.055).min(1.0);
        if self.drain_tail < self.stamina {
            self.drain_tail = self.stamina;
        } else {
            self.drain_tail += (target_tail - self.drain_tail) * (1.0 - (-7.0 * dt).exp());
        }

        // Smooth trailing inertia for the 2 playful companion cloudlets
        let mv = hero.mean_vel();
        let target_lag = Vec2::new(
            (-mv.x / 350.0).clamp(-1.0, 1.0) * 14.0,
            (-mv.y / 300.0).clamp(-1.0, 1.0) * 10.0,
        );
        let lag_a = 1.0 - (-8.5 * dt).exp();
        self.trail_lag = self.trail_lag.lerp(target_lag, lag_a);

        // Step burst/dispersal cloudlets
        for cl in &mut self.cloudlets {
            cl.age += dt;
            let drag = (-3.6 * dt).exp();
            cl.vel = cl.vel.scale(drag);
            cl.vel.y -= 28.0 * dt; // Slight airy upward float
            cl.pos = cl.pos.add(cl.vel.scale(dt));
        }
        self.cloudlets.retain(|cl| cl.age < cl.max_age);

        expired_to_origin
    }

    /// Renders Style #3 "POPCORN PUFF" translucent cloud/gas body + popped cloudlets.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_body(
        &self,
        center: Vec2,
        vel: Vec2,
        radius: f32,
        time: f32,
        dark_bg: bool,
    ) {
        let mix = self.wind_mix();

        // Draw popped/dispersing mini cloudlets even while fading out
        let puff_base_raw = if dark_bg {
            rgba(212, 232, 252, 192)
        } else {
            rgba(162, 200, 234, 200)
        };
        let puff_edge_raw = if dark_bg {
            rgba(186, 218, 248, 138)
        } else {
            rgba(138, 184, 224, 146)
        };
        let core_glow_raw = if dark_bg {
            rgba(250, 253, 255, 196)
        } else {
            rgba(232, 245, 255, 182)
        };

        let cloudlet_core = if dark_bg {
            rgba(244, 250, 255, 212)
        } else {
            rgba(142, 194, 236, 220)
        };
        let cloudlet_edge = if dark_bg {
            rgba(186, 222, 250, 152)
        } else {
            rgba(116, 174, 224, 160)
        };

        for cl in &self.cloudlets {
            let p = (cl.age / cl.max_age).clamp(0.0, 1.0);
            let fade = (1.0 - smoothstep(p)).powf(1.15);
            let rad = cl.r0 + (cl.r1 - cl.r0) * smoothstep(p);
            draw_soft_puff(
                cl.pos,
                rad,
                rad * 0.94,
                with_a_scale(cloudlet_core, fade * 0.95),
                with_a_scale(cloudlet_edge, fade * 0.90),
                0.52,
            );
        }

        if mix <= 0.005 {
            return;
        }

        let pop_s = self.pop_scale();
        // Low-stamina subtle warning flutter in the last 28% (gentle airy thinning, never harsh!)
        let low_warn = if self.state == WindState::Floating && self.stamina < 0.28 {
            let u = 1.0 - (self.stamina / 0.28).clamp(0.0, 1.0);
            u * (0.5 + 0.5 * (time * 12.0).sin())
        } else {
            0.0
        };
        let alpha_m = mix * (1.0 - low_warn * 0.16);
        let r = radius * pop_s;

        // Subtle velocity stretch & shear so the cloud responds organically to flying/turning
        let vx_n = (vel.x / 350.0).clamp(-1.0, 1.0);
        let vy_n = (vel.y / 260.0).clamp(-1.0, 1.0);
        let sx = 1.0 + vx_n.abs() * 0.11 - vy_n.abs() * 0.05;
        let sy = 1.0 + vy_n.abs() * 0.09 - vx_n.abs() * 0.06;

        let puff_base = with_a_scale(puff_base_raw, alpha_m);
        let puff_edge = with_a_scale(puff_edge_raw, alpha_m);
        let core_glow = with_a_scale(core_glow_raw, alpha_m);
        let vapor = with_a_scale(
            if dark_bg {
                rgba(188, 224, 252, 56)
            } else {
                rgba(146, 190, 228, 48)
            },
            alpha_m,
        );

        // Soft translucent outer gas aura
        draw_soft_puff(center, r * 1.46 * sx, r * 1.32 * sy, vapor, vapor, 0.14);

        // Pass 1: 7 overlapping uniform-tone Style #3 Popcorn-Puff florets forming one cohesive fluffy silhouette!
        let florets = [
            (0.0, -0.58, 0.54, 0.50, 0.0f32),
            (-0.56, -0.34, 0.52, 0.48, 0.9),
            (0.56, -0.32, 0.50, 0.48, 1.8),
            (-0.68, 0.18, 0.50, 0.46, 2.7),
            (0.68, 0.18, 0.50, 0.46, 3.6),
            (-0.30, 0.46, 0.50, 0.44, 4.5),
            (0.32, 0.46, 0.50, 0.44, 5.4),
        ];
        for &(ox, oy, rx, ry, ph) in &florets {
            let breathe = 1.0 + (time * 2.2 + ph).sin() * 0.045;
            let pc = Vec2::new(
                center.x + ox * r * sx * breathe - vx_n * oy * r * 0.12,
                center.y + oy * r * sy * breathe,
            );
            draw_soft_puff(
                pc,
                rx * r * sx * breathe,
                ry * r * sy * breathe,
                puff_base,
                puff_edge,
                0.64,
            );
        }

        // Pass 2: One unified velvety soft cloud core glow blending all 7 florets seamlessly!
        draw_soft_puff(
            center,
            r * 1.08 * sx,
            r * 0.98 * sy,
            core_glow,
            with_a_scale(rgba(214, 234, 252, 24), alpha_m),
            0.34,
        );

        // Two playful detached mini "popcorn puff" cloudlets hovering & trailing behind movement!
        for &(ox, oy, rad, ph) in &[(-1.08, -0.56, 0.17, 0.4f32), (1.04, 0.48, 0.15, 2.2)] {
            let pc = Vec2::new(
                center.x + ox * r + self.trail_lag.x * 0.85,
                center.y + oy * r + self.trail_lag.y * 0.85 + (time * 2.8 + ph).sin() * 3.0,
            );
            draw_soft_puff(pc, rad * r, rad * r * 0.92, core_glow, puff_edge, 0.55);
        }
    }

    /// Draws the Zelda: Breath of the Wild–inspired circular stamina countdown ring right beside the hero!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_stamina_ring(
        &self,
        center: Vec2,
        radius: f32,
        time: f32,
        vw: f32,
        dark_bg: bool,
        aa_px: f32,
    ) {
        let alpha = smoothstep(self.ring_alpha);
        if alpha <= 0.01 {
            return;
        }
        let r_inner = 10.2;
        let r_outer = 16.5;
        // Position cleanly beside upper-right shoulder, clamped inside viewport bounds
        let rx = (center.x + radius * 1.62).clamp(r_outer + 12.0, vw - r_outer - 12.0);
        let ry = (center.y - radius * 0.96).clamp(r_outer + 14.0, 360.0);
        let c = Vec2::new(rx, ry);

        let frac = self.stamina.clamp(0.0, 1.0);
        let tail = self.drain_tail.clamp(frac, 1.0);
        let low = frac < 0.28;

        let draw_annulus_arc = |a0: f32, a1: f32, ri: f32, ro: f32, col: Color| {
            let col = with_a_scale(col, alpha);
            if a1 <= a0 + 1e-4 || col.a == 0 {
                return;
            }
            let segs = (((a1 - a0) / TAU) * 72.0).ceil().clamp(4.0, 72.0) as usize;
            let zero = Color { a: 0, ..col };
            let ri_aa = (ri - aa_px).max(0.5);
            let ro_aa = ro + aa_px;
            unsafe {
                ffi::rlBegin(ffi::RL_TRIANGLES as i32);
                for k in 0..segs {
                    let t0 = a0 + (a1 - a0) * (k as f32 / segs as f32);
                    let t1 = a0 + (a1 - a0) * ((k + 1) as f32 / segs as f32);
                    let (s0, c0) = t0.sin_cos();
                    let (s1, c1) = t1.sin_cos();
                    let i0 = Vec2::new(c.x + c0 * ri, c.y + s0 * ri);
                    let i1 = Vec2::new(c.x + c1 * ri, c.y + s1 * ri);
                    let o0 = Vec2::new(c.x + c0 * ro, c.y + s0 * ro);
                    let o1 = Vec2::new(c.x + c1 * ro, c.y + s1 * ro);
                    emit_tri(i0, col, o0, col, o1, col);
                    emit_tri(i0, col, o1, col, i1, col);
                    let oo0 = Vec2::new(c.x + c0 * ro_aa, c.y + s0 * ro_aa);
                    let oo1 = Vec2::new(c.x + c1 * ro_aa, c.y + s1 * ro_aa);
                    emit_tri(o0, col, oo0, zero, oo1, zero);
                    emit_tri(o0, col, oo1, zero, o1, col);
                    let ii0 = Vec2::new(c.x + c0 * ri_aa, c.y + s0 * ri_aa);
                    let ii1 = Vec2::new(c.x + c1 * ri_aa, c.y + s1 * ri_aa);
                    emit_tri(ii0, zero, i0, col, i1, col);
                    emit_tri(ii0, zero, i1, col, ii1, zero);
                }
                ffi::rlEnd();
            }
        };

        // 1. 100% pure flat translucent backing ring (zero borders, zero inner bevels!)
        let track_col = if dark_bg {
            rgba(255, 255, 255, 42)
        } else {
            rgba(0, 0, 0, 34)
        };
        draw_annulus_arc(-FRAC_PI_2, -FRAC_PI_2 + TAU, r_inner, r_outer, track_col);

        // 2. Subtle flat receding tail showing active countdown drain
        if tail > frac + 0.004 && frac > 0.005 {
            let a_start = -FRAC_PI_2 + frac * TAU;
            let a_end = -FRAC_PI_2 + tail * TAU;
            let drain_col = if low {
                rgba(232, 46, 46, 92)
            } else if dark_bg {
                rgba(0, 0, 0, 110)
            } else {
                rgba(0, 0, 0, 82)
            };
            draw_annulus_arc(a_start, a_end, r_inner, r_outer, drain_col);
        }

        // 3. Pure flat solid active arc: matte black -> vivid flat red near the end (< 28%)!
        if frac > 0.004 {
            let active_col = if low {
                let pulse = 0.5 + 0.5 * (time * 11.0).sin();
                lerp_c(rgb(228, 38, 38), rgb(252, 82, 66), pulse * 0.42)
            } else {
                rgb(12, 13, 16)
            };
            let a0 = -FRAC_PI_2;
            let a1 = a0 + frac * TAU;
            draw_annulus_arc(a0, a1, r_inner, r_outer, active_col);
        }
    }
}
