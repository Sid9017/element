//! Fixed-rate interactions in world space, with isolated multi-tier 2D wave fields
//! for both the lower curving creek and the upper cliff spring pool.
use super::{
    input::ActionInput,
    scene::{scene, smooth, water_tier_at, Rng, CASCADE_PLUNGE, POST, WHEEL_PLUNGE},
    sim::Hero,
    sound::Sfx,
};

pub const N: usize = 280;
pub const DX: f32 = 0.58;
const CELLS: usize = N * N;
const STEP: f32 = 1. / 60.;
const ORIGIN: f32 = -(N as f32) * DX * 0.5;

#[derive(Default, Clone, Copy)]
struct Site {
    water_tier: u8,
    shelter: f32,
    fuel: bool,
    damping: f32,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    wind: [f32; 2],
    rate: [f32; 2],
    bend: [f32; 2],
    height: f32,
    vertical: f32,
    pressure: f32,
    moisture: f32,
    heat: f32,
    charred: f32,
    recovery: f32,
    pressed: f32,
}

pub struct Environment {
    sites: Vec<Site>,
    cells: Vec<Cell>,
    next: Vec<Cell>,
    rng: Rng,
    /// Stochastic full-valley breeze wave state driven purely by physics (non-periodic, natural variance).
    breeze_min_quiet: f32,
    breeze_age: f32,
    breeze_dur: f32,
    breeze_strength: f32,
    breeze_dir: [f32; 2],
    breeze_active: bool,
    breeze_just_started: bool,
    breeze_level: f32,
    breeze_enabled: bool,
    /// 0.06 = Chapter 1 stagnant shallow water, 1.0 = full flowing river & waterfall.
    pub water_flow: f32,
    elapsed: f32,
    sim_time: f32,
    wet_feet: f32,
    pub samples: Vec<[f32; 4]>,
}

fn position(i: usize) -> (f32, f32) {
    (ORIGIN + (i % N) as f32 * DX, ORIGIN + (i / N) as f32 * DX)
}

fn index(x: f32, z: f32) -> usize {
    let cell = |v: f32| ((v - ORIGIN) / DX).round().clamp(1., (N - 2) as f32) as usize;
    cell(z) * N + cell(x)
}

impl Environment {
    pub fn new() -> Self {
        let map = scene();
        let sites = (0..CELLS)
            .map(|i| {
                let (x, z) = position(i);
                let ground = map.terrain(x, z);
                let h = map.floor(x, z);
                let water_tier = water_tier_at(x, z);
                let (u, v) = map.gate.local(x, z);
                let post = (u.abs() - POST).hypot(v) < 0.34;
                let lamp = map.lamps.iter().any(|lamp| (x - lamp.x).hypot(z - lamp.z) < 0.38);
                let slope = (map.terrain(x + DX, z) - ground).hypot(map.terrain(x, z + DX) - ground) / DX;
                let rim = (i % N).min(N - 1 - i % N).min(i / N).min(N - 1 - i / N) as f32;
                Site {
                    water_tier,
                    fuel: water_tier == 0 && h <= ground + 0.02 && !post && !lamp && slope < 1.2,
                    shelter: if lamp || post {
                        0.12
                    } else {
                        1. - 0.68 * smooth(0.63, 2.7, slope)
                    },
                    damping: 0.968 - 0.25 * (1. - smooth(1., 12., rim)),
                }
            })
            .collect();
        let mut env = Self {
            sites,
            cells: vec![Cell::default(); CELLS],
            next: vec![Cell::default(); CELLS],
            rng: Rng(0x93affa13),
            // Randomized lull + stochastic Poisson trigger so gusts feel organic, never metronomic.
            breeze_min_quiet: 4.5,
            breeze_age: 0.,
            breeze_dur: 7.4,
            breeze_strength: 0.9,
            breeze_dir: [-0.88, -0.47],
            breeze_active: false,
            breeze_just_started: false,
            breeze_level: 0.,
            breeze_enabled: true,
            water_flow: 0.06,
            elapsed: 0.,
            sim_time: 0.,
            wet_feet: 0.,
            samples: vec![[0.; 4]; CELLS * 2],
        };
        for c in &mut env.cells {
            c.wind = [-0.26, -0.10];
            c.bend = [-0.04, -0.015];
        }
        env
    }

    pub fn breeze_intensity(&self) -> f32 {
        self.breeze_level
    }

    pub fn set_breeze_enabled(&mut self, enabled: bool) {
        self.breeze_enabled = enabled;
    }

    pub fn trigger_breeze(&mut self) {
        self.breeze_active = true;
        self.breeze_age = 0.;
        self.breeze_dur = self.rng.range(6.2, 8.8);
        self.breeze_strength = self.rng.range(0.68, 1.12);
        // Subtle random oblique angle around SE -> NW (-152° ± 20°), never pure horizontal/vertical.
        let ang = -2.65 + self.rng.range(-0.34, 0.34);
        self.breeze_dir = [ang.cos(), ang.sin()];
        self.breeze_just_started = true;
    }

    pub fn take_breeze_started(&mut self) -> bool {
        let v = self.breeze_just_started;
        self.breeze_just_started = false;
        v
    }

    pub fn wind(&self, x: f32, z: f32) -> [f32; 2] {
        self.cells[index(x, z)].wind
    }

    pub fn surface(&self, x: f32, z: f32) -> f32 {
        self.cells[index(x, z)].height
    }

    pub fn step(&mut self, dt: f32, hero: &mut Hero, mut input: ActionInput, mut play: impl FnMut(Sfx)) {
        if input.restart_pressed {
            *hero = Hero::new();
            *self = Self::new();
            return;
        }
        let mut left = dt;
        while left > 0.000001 {
            let h = left.min(STEP);
            hero.air_velocity = self.wind(hero.x, hero.z);
            hero.step(h, input, &mut play);
            self.advance(h, hero);
            left -= h;
            input = ActionInput {
                move_x: input.move_x,
                move_y: input.move_y,
                jump_held: input.jump_held,
                ..Default::default()
            };
        }
    }

    fn advance(&mut self, dt: f32, hero: &Hero) {
        if hero.paused {
            return;
        }
        self.elapsed += dt;
        while self.elapsed >= STEP {
            self.elapsed -= STEP;
            self.tick(hero);
        }
    }

    /// Organic, non-periodic full-valley breeze driven purely through the 2D wind velocity field.
    fn update_breeze(&mut self) {
        if !self.breeze_enabled {
            self.breeze_level *= 0.94;
            return;
        }
        if self.breeze_active {
            self.breeze_age += STEP;
            if self.breeze_age >= self.breeze_dur {
                self.breeze_active = false;
                self.breeze_age = 0.;
                // Minimum quiet rest (7..14s) before stochastic probability can spark the next breeze.
                self.breeze_min_quiet = self.rng.range(7.0, 14.0);
            }
        } else if self.breeze_min_quiet > 0. {
            self.breeze_min_quiet -= STEP;
        } else {
            // Memoryless Poisson chance (~mean wait 13s after quiet rest -> natural unpredictable lulls of 8–35s!).
            if self.rng.next() < STEP / 13.0 {
                self.trigger_breeze();
            }
        }
        let target = if self.breeze_active {
            let u = (self.breeze_age / self.breeze_dur).clamp(0., 1.);
            (smooth(0.02, 0.30, u) * (1. - smooth(0.42, 0.98, u))) * self.breeze_strength
        } else {
            0.
        };
        self.breeze_level += (target - self.breeze_level) * 0.065;
    }

    fn tick(&mut self, hero: &Hero) {
        self.sim_time += STEP;
        self.update_breeze();
        let breeze = self.breeze_level;
        let [bdx, bdz] = self.breeze_dir;
        let front_s = -82.0 + (self.breeze_age / self.breeze_dur.max(1.)).clamp(0., 1.) * 164.0;
        let [water, air, fire, earth] = hero.weights;
        let wet = hero.wet();
        if wet {
            self.wet_feet = 1.;
        } else {
            self.wet_feet = (self.wet_feet - STEP * 1.4).max(0.);
        }
        let hero_tier = water_tier_at(hero.x, hero.z);
        let wl = hero.water_level().unwrap_or(super::scene::WATER_LEVEL);
        let foot = hero.floor() + hero.height;
        let immersion = if hero_tier > 0 {
            smooth(-0.02, 0.08, wl - foot)
        } else {
            0.
        };
        let proximity = 1. - smooth(0., 0.58, hero.height);
        let pace = hero.vx.hypot(hero.vz);
        let radius = hero.radius();
        let active = hero.height < 0.10;
        let t = self.sim_time;
        // Plunge ripples scale smoothly with river water_flow (near-zero in stagnant Ch.1, lively when restored!).
        let flow_k = smooth(0.15, 0.85, self.water_flow);
        let cascade_pulse = ((t * 14.2).sin() * 0.0055 + (t * 21.7).cos() * 0.0032) * flow_k;
        let wheel_pulse = ((t * 16.5).sin() * 0.0046 + (t * 9.8).cos() * 0.0028) * flow_k;

        for j in 1..N - 1 {
            for k in 1..N - 1 {
                let i = j * N + k;
                let site = self.sites[i];
                let (x, z) = position(i);
                let (dx, dz) = (x - hero.x, z - hero.z);
                let d2 = dx * dx + dz * dz;
                let near = d2 < 2.9;
                let d = if near { d2.sqrt() } else { 2. };
                let touch = proximity * (1. - smooth(0.14, radius + 0.23, d));
                let mut c = self.cells[i];

                let [wx, wz] = c.wind;
                let sx = if wx < 0. { i + 1 } else { i - 1 };
                let sz = if wz < 0. { i + N } else { i - N };
                let a = (wx.abs() * STEP / DX).min(1.);
                let b = (wz.abs() * STEP / DX).min(1.);
                let mut force = [0.; 2];
                if near {
                    let push = 1. - smooth(0.04, 0.91 + air * 0.75, d);
                    let radial = push * proximity / (0.23 + d);
                    let burst = hero.impact * (1. + earth * 1.4) * 9.;
                    let drag = 3.3 * proximity * push;
                    let spread = radial * (pace * 2.6 + air * 16. + burst);
                    let spin = air * radial * 19.;
                    force = [
                        hero.vx * drag + dx * spread + dz * spin,
                        hero.vz * drag + dz * spread - dx * spin,
                    ];
                }
                // Full-valley physics wind wave along randomized oblique direction [bdx, bdz].
                let s_coord = bdx * x + bdz * z;
                let cross = -bdz * x + bdx * z;
                let wave_band = if self.breeze_active {
                    let ds = (s_coord - front_s + 3.2 * (cross * 0.16 + t * 0.85).sin()) / 18.0;
                    (-ds * ds).exp()
                } else {
                    0.
                };
                let full_breeze = breeze * (0.62 + 1.55 * wave_band) * (0.85 + 0.15 * (s_coord * 0.62 - t * 2.2).sin());
                let eddy = 0.32 * full_breeze * (cross * 0.44 + t * 1.5).cos();
                let target_wind = [
                    -0.18 + bdx * 2.75 * full_breeze - bdz * eddy,
                    -0.07 + bdz * 2.75 * full_breeze + bdx * eddy,
                ];
                for axis in 0..2 {
                    let advect = |p: usize| self.cells[p].wind[axis];
                    let from = (advect(i) * (1. - a) + advect(sx) * a) * (1. - b)
                        + (advect(sz) * (1. - a) + advect(sx + sz - i) * a) * b;
                    let blend = if self.breeze_active { 0.045 } else { 0.022 };
                    let velocity = (from + (target_wind[axis] - from) * blend + STEP * force[axis]) * site.shelter;
                    c.wind[axis] = velocity.clamp(-5., 5.);
                }

                if site.water_tier > 0 {
                    let tier = site.water_tier;
                    let difference = |q: usize| {
                        if self.sites[q].water_tier == tier {
                            self.cells[q].height - c.height
                        } else {
                            0.
                        }
                    };
                    let axial = difference(i - 1) + difference(i + 1) + difference(i - N) + difference(i + N);
                    let diagonals =
                        difference(i - N - 1) + difference(i - N + 1) + difference(i + N - 1) + difference(i + N + 1);
                    let laplacian = (4. * axial + diagonals) / 6.;
                    // Tighter, crisper low-viscosity ripple footprint for hero & plunge points.
                    let same_tier = if tier == hero_tier { 1. } else { 0. };
                    let merge_soft = 1. - 0.45 * hero.water_merge;
                    let pressure = same_tier
                        * immersion
                        * (1. - smooth(0., radius * 0.90 + 0.18, d))
                        * (1. + earth * 0.55)
                        * merge_soft;
                    let displaced = pressure - c.pressure;
                    c.pressure = pressure;

                    let mut inflow = 0.;
                    if tier == 1 {
                        let dc = (x - CASCADE_PLUNGE.0).hypot(z - CASCADE_PLUNGE.1);
                        if dc < 0.62 {
                            inflow += cascade_pulse * (1. - smooth(0.08, 0.62, dc));
                        }
                        let dw = (x - WHEEL_PLUNGE.0).hypot(z - WHEEL_PLUNGE.1);
                        if dw < 0.52 {
                            inflow += wheel_pulse * (1. - smooth(0.06, 0.52, dw));
                        }
                    }

                    let wave_accel = 3.25_f32.powi(2) * laplacian / (DX * DX);
                    let shear = (self.cells[i - 1].wind[0] - self.cells[i + 1].wind[0] + self.cells[i - N].wind[1]
                        - self.cells[i + N].wind[1])
                        * 0.025;
                    c.vertical = (c.vertical + STEP * (wave_accel + shear)) * site.damping;
                    c.height = (c.height + STEP * c.vertical + displaced * (0.042 + hero.splash * 0.028) + inflow)
                        .clamp(-0.075, 0.075);
                    c.moisture = 1.;
                } else if site.fuel {
                    c.moisture = (c.moisture - STEP * 0.15).max(touch * (water + 0.64 * self.wet_feet).min(1.));
                    let warmth = if active && !wet {
                        fire * touch * (1. - c.moisture).powi(2)
                    } else {
                        0.
                    };
                    c.heat = (c.heat + STEP * (warmth * 17. - c.heat * (2.05 + 16. * c.moisture))).clamp(0., 1.);
                    if c.heat > 0.33 {
                        c.charred = (c.charred + STEP * (c.heat - 0.33) * 9.).min(1.);
                        c.recovery = 2.6;
                    } else {
                        c.recovery = (c.recovery - STEP).max(0.);
                        if c.recovery == 0. {
                            c.charred = (c.charred - STEP * (0.18 + 0.24 * c.moisture)).max(0.);
                        }
                    }
                    c.pressed = (c.pressed - STEP * (1.1 - 0.45 * earth)).max(touch * (0.70 + earth * 0.30));
                    for axis in 0..2 {
                        let w = c.wind[axis];
                        let dir = [dx, dz][axis] / (d + 0.04);
                        let target = (w * (0.17 + 0.050 * w.abs()) + 1.6 * touch * dir).clamp(-1.3, 1.3);
                        c.rate[axis] += STEP * (145. * (target - c.bend[axis]) - 12.5 * c.rate[axis]);
                        c.bend[axis] += STEP * c.rate[axis];
                    }
                }
                self.next[i] = c;
                self.samples[i] = [c.bend[0], c.bend[1], c.charred, c.heat];
                self.samples[CELLS + i] = [c.height, c.moisture, c.pressed, c.vertical];
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
    }
}
