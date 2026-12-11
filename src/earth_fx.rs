//! Style #6 (Crack-Free) Hardened Stone Block Form (`earth_fx`):
//! - Compact black-orb straining tremble (`> <` eyes, zero clutter particles)
//! - Instantaneous heavy Petrify slam (`THUD!` impact squash, micro screen-shake, flat sideways
//!   dust puffs + crisp flying geometric stone chips; if triggered mid-air, slams straight down!)
//! - Crack-free #6 Faceted Iron-Umber Stone Block (three crisp flat planes, ZERO cracks, ZERO
//!   borders, ZERO specular highlights, dead-flush on floor_y, weighty stride waddle)
//! - Clean Crumble-to-Origin revert (flat geometric stone chunks flake & tumble away as the soft
//!   matte-black Origin orb re-emerges inside!)

use crate::fluid_hero::{FluidHero, FluidMaterial, Vec2, N_VERTS};
use crate::vector_aa::draw_aa_polygon;
use raylib_sys::{self as ffi, Color};
use std::f32::consts::TAU;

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

/// Soft GPU feathered flat dust puff for stone thud impacts (zero borders!).
fn draw_dust_puff(c: Vec2, rx: f32, ry: f32, col: Color) {
    if col.a == 0 {
        return;
    }
    const SEGS: usize = 28;
    const RINGS: usize = 6;
    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut cols: Vec<Color> = Vec::with_capacity(RINGS);
    for r_i in 1..=RINGS {
        let frac = r_i as f32 / RINGS as f32;
        let mut pts = Vec::with_capacity(SEGS);
        for s in 0..SEGS {
            let a = s as f32 * TAU / SEGS as f32;
            pts.push(Vec2::new(c.x + a.cos() * rx * frac, c.y + a.sin() * ry * frac));
        }
        let fade = if frac < 0.45 {
            1.0
        } else {
            1.0 - smoothstep((frac - 0.45) / 0.55)
        };
        rings.push(pts);
        cols.push(Color {
            a: (col.a as f32 * fade).round() as u8,
            ..col
        });
    }
    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for s in 0..SEGS {
            let n = (s + 1) % SEGS;
            emit_tri(c, col, rings[0][s], cols[0], rings[0][n], cols[0]);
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
pub enum EarthState {
    Off,
    Straining,
    Petrifying,
    Solid,
    Crumbling,
}

#[derive(Clone, Copy)]
struct DustPuff {
    pos: Vec2,
    vel: Vec2,
    rx0: f32,
    rx1: f32,
    ry0: f32,
    ry1: f32,
    age: f32,
    max_age: f32,
}

#[derive(Clone, Copy)]
struct StoneChip {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    rot: f32,
    ang_vel: f32,
    tone: u8, // 0 = main, 1 = sunlit top, 2 = dark shadow
    age: f32,
    max_age: f32,
}

pub struct EarthFx {
    pub state: EarthState,
    pub strain: f32,
    pub strain_dur: f32,
    pub petrify_t: f32,
    pub crumble_t: f32,
    pub roll_angle: f32,    // True no-slip rolling angle (rad) for the 10-facet angular stone boulder!
    pub last_clunk_step: i32,
    pub impact_squash: f32, // 0..1 heavy vertical thud squash
    pub shake_energy: f32,  // 0..1 brief camera thump on heavy slam
    pub prev_airborne: bool,
    pub rng: u64,
    dust: Vec<DustPuff>,
    chips: Vec<StoneChip>,
}

impl EarthFx {
    pub fn new() -> Self {
        Self {
            state: EarthState::Off,
            strain: 0.0,
            strain_dur: 0.40,
            petrify_t: 0.0,
            crumble_t: 0.0,
            roll_angle: 0.0,
            last_clunk_step: 0,
            impact_squash: 0.0,
            shake_energy: 0.0,
            prev_airborne: false,
            rng: 0x570E_B10C_4A3D_9F21,
            dust: Vec::new(),
            chips: Vec::new(),
        }
    }

    pub fn stone_mix(&self) -> f32 {
        match self.state {
            EarthState::Off | EarthState::Straining => 0.0,
            EarthState::Petrifying => smoothstep((self.petrify_t * 5.5).min(1.0)),
            EarthState::Solid => 1.0,
            EarthState::Crumbling => (1.0 - smoothstep((self.crumble_t * 1.9).min(1.0))).max(0.0),
        }
    }

    /// Smooth reveal (0 -> 1) of the matte-black Origin orb inside the shattering stone shell (ZERO 1-frame snap!).
    pub fn origin_reveal(&self) -> f32 {
        match self.state {
            EarthState::Crumbling => smoothstep((self.crumble_t / 0.44).clamp(0.0, 1.0)),
            EarthState::Off | EarthState::Straining => 1.0,
            _ => 0.0,
        }
    }

    pub fn strain_jitter(&self, time: f32) -> Vec2 {
        if self.state == EarthState::Straining {
            let a = (0.35 + self.strain * self.strain) * 2.5;
            Vec2::new((time * 74.0).sin() * a, (time * 92.0).cos() * a * 0.42)
        } else {
            Vec2::default()
        }
    }

    /// Brief tactile ground-slam screen/body micro-shake vector on heavy stone thuds.
    pub fn impact_shake(&self, time: f32) -> Vec2 {
        if self.shake_energy > 0.01 {
            let amp = self.shake_energy * self.shake_energy * 3.8;
            Vec2::new((time * 135.0).sin() * amp * 0.55, (time * 170.0).cos() * amp)
        } else {
            Vec2::default()
        }
    }

    /// Starts Origin -> Straining (`> <` downward brace & tremble) -> Petrify into Hardened Stone Block!
    pub fn start_morph_to_earth(&mut self, hero: &mut FluidHero) {
        if self.state == EarthState::Off || self.state == EarthState::Crumbling {
            self.state = EarthState::Straining;
            self.strain = 0.0;
            self.strain_dur = 0.40;
            self.petrify_t = 0.0;
            self.crumble_t = 0.0;
            hero.mat = FluidMaterial::ORIGIN_GEL;
        }
    }

    /// Crumbles the stone shell outward into flat tumbling rock chunks as matte-black Origin re-emerges!
    pub fn crumble_to_origin(&mut self, hero: &mut FluidHero) {
        if self.state == EarthState::Off || self.state == EarthState::Crumbling {
            return;
        }
        if self.state == EarthState::Straining {
            self.cancel_instant();
            hero.impact_squint = 0.0;
            hero.mat = FluidMaterial::ORIGIN_GEL;
            return;
        }
        self.state = EarthState::Crumbling;
        self.crumble_t = 0.0;
        hero.mat = FluidMaterial::ORIGIN_GEL;
        hero.impact_squint = 0.0;

        let c = hero.centroid();
        let r = hero.radius;
        let (_, _, _, max_y) = hero.bounds();
        // Spawn 12 bold tumbling geometric stone shell chunks + floor dust!
        self.spawn_chips(c, r, 12, 1.22);
        self.spawn_side_dust(c.x, max_y, r, 0.92);

        // Light elastic relief pop as the heavy stone shell falls off the Origin orb
        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            hero.vel[i].x = hero.vel[i].x * 0.5 + rel.x * 1.4;
            hero.vel[i].y = hero.vel[i].y * 0.4 - 65.0;
        }
    }

    pub fn cancel_instant(&mut self) {
        self.state = EarthState::Off;
        self.strain = 0.0;
        self.petrify_t = 0.0;
        self.crumble_t = 0.0;
        self.roll_angle = 0.0;
        self.last_clunk_step = 0;
        self.impact_squash = 0.0;
        self.shake_energy = 0.0;
        self.dust.clear();
        self.chips.clear();
    }

    fn apply_strain_tremor(&self, hero: &mut FluidHero, dt: f32, floor_y: f32) {
        let p = self.strain;
        let c = hero.centroid();
        let tremor_amp = (0.28 + p * p) * 5.0;
        let jitter_x = (hero.time * 72.0).sin() * tremor_amp + (hero.time * 118.0).cos() * tremor_amp * 0.45;
        let jitter_y = (hero.time * 88.0).cos() * tremor_amp * 0.42;

        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            let local_vib = (hero.time * 84.0 + i as f32 * 1.8).sin() * tremor_amp * 0.52;
            // Heavy downward brace & slight wide squash before hardening into stone!
            hero.vel[i].x += (-rel.x * 1.6 * p + (jitter_x + local_vib) * 24.0) * dt;
            hero.vel[i].y += (175.0 * p - rel.y * 1.2 * p + jitter_y * 20.0) * dt;
            if hero.pos[i].y > floor_y {
                hero.pos[i].y = floor_y;
            }
        }
        hero.impact_squint = (0.60 + p * 0.40).min(1.0);
    }

    fn trigger_petrify(&mut self, hero: &mut FluidHero, floor_y: f32) {
        self.state = EarthState::Petrifying;
        self.petrify_t = 0.0;
        self.strain = 0.0;
        self.roll_angle = 0.0;
        self.last_clunk_step = 0;
        hero.impact_squint = 0.0;
        hero.mat = FluidMaterial::STONE_BLOCK;

        let c = hero.centroid();
        let r = hero.radius;
        let (_, _, _, max_y) = hero.bounds();
        let airborne = max_y < floor_y - 12.0;

        if airborne {
            // Kirby-Stone style mid-air anvil drop!
            for v in &mut hero.vel {
                v.x *= 0.25;
                v.y = v.y.max(0.0) + 460.0;
            }
            self.impact_squash = 0.35;
            self.spawn_chips(c, r, 5, 0.72);
            self.prev_airborne = true;
        } else {
            // Planted solid THUD right onto the floor!
            for v in &mut hero.vel {
                v.x *= 0.20;
                v.y = 140.0;
            }
            self.impact_squash = 1.0;
            self.shake_energy = 0.85;
            self.spawn_side_dust(c.x, floor_y, r, 1.0);
            self.spawn_chips(c, r, 5, 0.85);
            self.prev_airborne = false;
        }
    }

    fn spawn_side_dust(&mut self, cx: f32, floor_y: f32, r: f32, intensity: f32) {
        self.rng ^= (cx.to_bits() as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        for sgn in [-1.0f32, 1.0] {
            for layer in 0..2 {
                let outer = layer as f32;
                let spd = (72.0 + outer * 52.0 + rand_range(&mut self.rng, -10.0, 18.0)) * intensity;
                let rx0 = r * (0.28 + outer * 0.08) * intensity;
                let ry0 = r * (0.16 + outer * 0.04) * intensity;
                self.dust.push(DustPuff {
                    pos: Vec2::new(
                        cx + sgn * r * (0.95 + outer * 0.32),
                        floor_y - ry0 * 0.82,
                    ),
                    vel: Vec2::new(sgn * spd, -rand_range(&mut self.rng, 14.0, 32.0) * intensity),
                    rx0,
                    rx1: rx0 * (1.75 + outer * 0.35),
                    ry0,
                    ry1: ry0 * (1.65 + outer * 0.25),
                    age: 0.0,
                    max_age: rand_range(&mut self.rng, 0.36, 0.56),
                });
            }
        }
    }

    fn spawn_chips(&mut self, c: Vec2, r: f32, count: usize, intensity: f32) {
        self.rng ^= (c.y.to_bits() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        for k in 0..count {
            let base_a = -std::f32::consts::PI * 0.92
                + (k as f32 / count.max(1) as f32) * std::f32::consts::PI * 0.84;
            let ang = base_a + rand_range(&mut self.rng, -0.24, 0.24);
            let dist = r * rand_range(&mut self.rng, 0.72, 1.12);
            let spd = rand_range(&mut self.rng, 115.0, 225.0) * intensity;
            self.chips.push(StoneChip {
                pos: c.add(Vec2::new(ang.cos() * dist, ang.sin() * dist * 0.85)),
                vel: Vec2::new(ang.cos() * spd * 1.15, ang.sin() * spd - 65.0 * intensity),
                size: r * rand_range(&mut self.rng, 0.16, 0.28) * intensity.clamp(0.75, 1.15),
                rot: rand_range(&mut self.rng, 0.0, TAU),
                ang_vel: rand_range(&mut self.rng, -9.5, 9.5),
                tone: (k % 3) as u8,
                age: 0.0,
                max_age: rand_range(&mut self.rng, 0.42, 0.68),
            });
        }
    }

    pub fn update(&mut self, dt: f32, hero: &mut FluidHero, floor_y: f32) {
        match self.state {
            EarthState::Off => {}
            EarthState::Straining => {
                self.strain = (self.strain + dt / self.strain_dur.max(0.15)).min(1.0);
                self.apply_strain_tremor(hero, dt, floor_y);
                if self.strain >= 1.0 {
                    self.trigger_petrify(hero, floor_y);
                }
            }
            EarthState::Petrifying => {
                self.petrify_t += dt / 0.36;
                if self.petrify_t >= 1.0 {
                    self.state = EarthState::Solid;
                    self.petrify_t = 1.0;
                }
                self.step_rolling(dt, hero, floor_y);
                self.check_heavy_landing(hero, floor_y);
            }
            EarthState::Solid => {
                self.step_rolling(dt, hero, floor_y);
                self.check_heavy_landing(hero, floor_y);
            }
            EarthState::Crumbling => {
                self.crumble_t += dt / 0.65;
                if self.crumble_t >= 1.0 {
                    self.state = EarthState::Off;
                    self.crumble_t = 0.0;
                }
            }
        }

        // Decay impact squash & micro screen-shake cleanly
        self.impact_squash = (self.impact_squash - dt * 4.2).max(0.0);
        self.shake_energy = (self.shake_energy - dt * 5.8).max(0.0);

        // Step flat ground dust puffs
        for d in &mut self.dust {
            d.age += dt;
            let drag = (-5.2 * dt).exp();
            d.vel = d.vel.scale(drag);
            d.pos = d.pos.add(d.vel.scale(dt));
            if d.pos.y > floor_y - 2.0 {
                d.pos.y = floor_y - 2.0;
            }
        }
        self.dust.retain(|d| d.age < d.max_age);

        // Step tumbling geometric stone chips
        for ch in &mut self.chips {
            ch.age += dt;
            ch.vel.y += 980.0 * dt;
            ch.pos = ch.pos.add(ch.vel.scale(dt));
            ch.rot += ch.ang_vel * dt;
            if ch.pos.y > floor_y - ch.size * 0.45 {
                ch.pos.y = floor_y - ch.size * 0.45;
                ch.vel.y = -ch.vel.y * 0.24;
                ch.vel.x *= 0.65;
                ch.ang_vel *= 0.55;
            }
        }
        self.chips.retain(|ch| ch.age < ch.max_age);
    }

    /// Integrates true no-slip rolling angle `dθ = dx / R` and emits subtle floor dust puffs as stone facets roll!
    fn step_rolling(&mut self, dt: f32, hero: &FluidHero, floor_y: f32) {
        let mv = hero.mean_vel();
        let (_, _, _, max_y) = hero.bounds();
        let grounded = floor_y - max_y < 8.0 && hero.jump_launch_timer <= 0.0;
        let roll_r = (hero.radius * 1.02).max(12.0);
        // True no-slip rotation on ground; gentle inertial spin in mid-air
        let mult = if grounded { 1.0 } else { 0.65 };
        self.roll_angle += (mv.x * dt / roll_r) * mult;

        // When coming to a stop on ground, gently settle onto the nearest flat stone facet (real carved-stone gravity!)
        if grounded && mv.x.abs() < 14.0 {
            let facet_arc = TAU / 7.0;
            let nearest_flat = (self.roll_angle / facet_arc).round() * facet_arc;
            self.roll_angle += (nearest_flat - self.roll_angle) * (1.0 - (-10.0 * dt).exp());
        }

        // Every time a polygonal stone facet clunks onto the floor while rolling briskly, puff a tiny ground dust wisp!
        if grounded && mv.x.abs() > 75.0 {
            let facet_step = (self.roll_angle / (TAU / 7.0)).floor() as i32;
            if facet_step != self.last_clunk_step {
                self.last_clunk_step = facet_step;
                let dir = mv.x.signum();
                let c = hero.centroid();
                let rx0 = hero.radius * 0.16;
                let ry0 = hero.radius * 0.10;
                self.dust.push(DustPuff {
                    pos: Vec2::new(c.x - dir * hero.radius * 0.42, floor_y - ry0 * 0.7),
                    vel: Vec2::new(-dir * rand_range(&mut self.rng, 32.0, 58.0), -rand_range(&mut self.rng, 10.0, 22.0)),
                    rx0,
                    rx1: rx0 * 1.85,
                    ry0,
                    ry1: ry0 * 1.65,
                    age: 0.0,
                    max_age: rand_range(&mut self.rng, 0.24, 0.36),
                });
            }
        }
    }

    fn check_heavy_landing(&mut self, hero: &mut FluidHero, floor_y: f32) {
        let (_, _, _, max_y) = hero.bounds();
        let airborne = max_y < floor_y - 10.0;
        let vy = hero.mean_vel().y;
        if self.prev_airborne && !airborne && vy > 110.0 {
            let imp = ((vy - 90.0) / 380.0).clamp(0.45, 1.15);
            self.impact_squash = self.impact_squash.max(imp.min(1.0));
            self.shake_energy = self.shake_energy.max((imp * 0.95).min(1.0));
            let c = hero.centroid();
            self.spawn_side_dust(c.x, floor_y, hero.radius, imp);
            let n_chips = if imp > 0.78 { 5 } else { 3 };
            self.spawn_chips(Vec2::new(c.x, floor_y - hero.radius * 0.45), hero.radius, n_chips, imp * 0.78);
            hero.impact_squint = (imp * 0.68).clamp(0.35, 0.85);
        }
        self.prev_airborne = airborne;
    }

    /// Renders flat dust puffs & tumbling stone chips (draw cleanly around the body!).
    pub fn draw_fx(&self, dark_bg: bool, aa_px: f32) {
        let dust_base = if dark_bg {
            rgba(186, 178, 170, 138)
        } else {
            rgba(136, 128, 120, 132)
        };
        for d in &self.dust {
            let p = (d.age / d.max_age).clamp(0.0, 1.0);
            let fade = (1.0 - smoothstep(p)).powf(1.25);
            let rx = d.rx0 + (d.rx1 - d.rx0) * smoothstep(p);
            let ry = d.ry0 + (d.ry1 - d.ry0) * smoothstep(p);
            draw_dust_puff(d.pos, rx, ry, with_a_scale(dust_base, fade));
        }

        for ch in &self.chips {
            let p = (ch.age / ch.max_age).clamp(0.0, 1.0);
            let fade = (1.0 - ((p - 0.58) / 0.42).clamp(0.0, 1.0)).powf(1.2);
            let base = match ch.tone {
                0 => rgb(94, 84, 78),
                1 => rgb(128, 116, 108),
                _ => rgb(62, 55, 52),
            };
            let col = with_a_scale(base, fade);
            let raw = [(-0.92, -0.45), (0.28, -0.96), (0.98, 0.16), (-0.18, 0.88)];
            let (sr, cr) = ch.rot.sin_cos();
            let pts: Vec<Vec2> = raw
                .iter()
                .map(|&(lx, ly)| {
                    let rx = (lx * cr - ly * sr) * ch.size;
                    let ry = (lx * sr + ly * cr) * ch.size;
                    Vec2::new(ch.pos.x + rx, ch.pos.y + ry)
                })
                .collect();
            draw_aa_polygon(ch.pos, &pts, col, aa_px);
        }
    }

    /// Renders Style #6 (Crack-Free) Rolling Angular 10-Facet Round Stone Boulder!
    /// All 10 chiseled outer & inner bevel facets physically rotate by `self.roll_angle`, with live
    /// directional studio lighting and exact polygonal bottom contact on `floor_y` (real facet roll + ZERO gap!).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_body(
        &self,
        hero: &FluidHero,
        center: Vec2,
        floor_y: f32,
        aa_px: f32,
    ) -> Vec2 {
        let mix = self.stone_mix();
        if mix <= 0.005 {
            return center;
        }

        let (_, _, _, max_y) = hero.bounds();
        let grounded = floor_y - max_y < 6.0 && hero.jump_launch_timer <= 0.0;
        let r = hero.radius * 1.04;

        // Heavy thud impact squash + subtle elastic snap-in on petrification
        let pet_snap = if self.state == EarthState::Petrifying {
            let t = self.petrify_t.clamp(0.0, 1.0);
            let damp = (-t * 7.5).exp();
            0.16 * damp * (t * 10.0).cos()
        } else {
            0.0
        };
        let sq = self.impact_squash * self.impact_squash;
        let crumble_pop = if self.state == EarthState::Crumbling {
            smoothstep((self.crumble_t * 2.0).min(1.0)) * 0.16
        } else {
            0.0
        };
        let sx = (1.0 + sq * 0.22 + pet_snap + crumble_pop).clamp(0.86, 1.32);
        let sy = (1.0 - sq * 0.20 - pet_snap * 0.85 + crumble_pop).clamp(0.76, 1.24);

        // Irregular 7-sided chunky hand-chiseled round boulder (fewer, bolder, asymmetric facets — zero gem-bezel regularity!)
        const N: usize = 7;
        // Deliberately asymmetric vertex angles (deg) & radii so every side has natural rock character,
        // with vertices 1 & 2 straddling straight-down (90°) so a wide flat bottom face sits flush at roll_angle = 0!
        let base_deg: [f32; N] = [22.0, 68.0, 118.0, 166.0, 212.0, 266.0, 324.0];
        let radii: [f32; N] = [1.06, 0.99, 1.04, 1.07, 0.97, 1.05, 0.98];
        // Strongly asymmetric inner bevel depths: some faces are bold broad rock planes (0.60..0.70),
        // while others reach nearly all the way to the outer silhouette (0.94..1.00) -> ZERO uniform bezel ring!
        let inner_scales: [f32; N] = [0.64, 0.96, 0.98, 0.72, 0.62, 0.68, 0.94];
        let inner_shift = Vec2::new(-0.08 * r, 0.06 * r);

        let mut outer_rel = [Vec2::default(); N];
        let mut inner_rel = [Vec2::default(); N];
        let mut max_rel_y = f32::NEG_INFINITY;

        let (sr, cr) = self.roll_angle.sin_cos();
        let rot_shift = Vec2::new(
            inner_shift.x * cr - inner_shift.y * sr,
            inner_shift.x * sr + inner_shift.y * cr,
        );

        for i in 0..N {
            let a = base_deg[i].to_radians() + self.roll_angle;
            let (sa, ca) = a.sin_cos();
            let rad = r * radii[i];
            let ox = ca * rad * sx;
            let oy = sa * rad * sy;
            outer_rel[i] = Vec2::new(ox, oy);
            let isc = inner_scales[i];
            inner_rel[i] = Vec2::new(
                ox * isc + rot_shift.x * (1.0 - isc) * sx,
                oy * isc + rot_shift.y * (1.0 - isc) * sy,
            );
            if oy > max_rel_y {
                max_rel_y = oy;
            }
        }

        // Exact polygonal bottom contact: as bold flat faces & corners pivot past the bottom, the boulder
        // naturally clunks up & down slightly while ALWAYS touching floor_y with ZERO gap!
        let boulder_cy = if grounded {
            floor_y + 0.5 - max_rel_y
        } else {
            center.y
        };
        let boulder_c = Vec2::new(center.x, boulder_cy);

        let outer: Vec<Vec2> = outer_rel.iter().map(|v| boulder_c.add(*v)).collect();
        let inner: Vec<Vec2> = inner_rel.iter().map(|v| boulder_c.add(*v)).collect();

        // Crack-free Style #6 Iron-Umber Stone palette — quantized into only 3 bold flat planes (no regular gradient bezel!)
        let col_top = rgb(132, 120, 112);   // Broad sunlit top rock plane
        let col_mid = rgb(94, 84, 78);      // Warm iron-umber main stone mass
        let col_dark = rgb(58, 52, 49);     // Bold deep shadow rock plane

        // Base silhouette fill first (zero hairline seams!)
        draw_aa_polygon(boulder_c, &outer, with_a_scale(col_mid, mix), aa_px);

        // Draw ONLY the bold angled facets that have meaningful depth (skipping flush edges!) with crisp 3-tone stepped lighting
        let light_dir = Vec2::new(-0.36, -0.93);
        for i in 0..N {
            let j = (i + 1) % N;
            // Skip nearly-flush sides so the stone reads as a few bold chiseled planes rather than a uniform ring!
            if inner_scales[i] > 0.90 && inner_scales[j] > 0.90 {
                continue;
            }
            let mid_out = outer_rel[i].add(outer_rel[j]).scale(0.5);
            let len = mid_out.len().max(1.0);
            let nrm = mid_out.scale(1.0 / len);
            let ndotl = nrm.dot(light_dir);
            // Crisp 3-step flat rock shading (light / mid / dark) — bold, sculptural, non-repetitive!
            let facet_col = if ndotl > 0.22 {
                col_top
            } else if ndotl < -0.22 {
                col_dark
            } else {
                lerp_c(col_mid, if ndotl >= 0.0 { col_top } else { col_dark }, 0.35)
            };
            let quad = [outer[i], outer[j], inner[j], inner[i]];
            let qc = quad[0].add(quad[1]).add(quad[2]).add(quad[3]).scale(0.25);
            draw_aa_polygon(qc, &quad, with_a_scale(facet_col, mix), aa_px * 0.6);
        }

        // Unified flat main stone front face (clean open space for the 2.5D Grok eyes!)
        draw_aa_polygon(boulder_c, &inner, with_a_scale(col_mid, mix), aa_px * 0.6);

        // Return live boulder center (slightly lowered to balance Grok eyes' upward idle pitch cleanly inside front face!)
        Vec2::new(boulder_c.x, boulder_c.y + r * 0.14)
    }
}
