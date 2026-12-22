//! Fixed-rate sliding local `80m × 80m` physics clipmap (wind, grass bending, water waves,
//! moisture & snow/grass trample) centered dynamically around Hero anywhere in the 560m × 520m world.
use super::{
    input::ActionInput,
    scene::{scene, smooth, water_tier_at, Rng, CASCADE_PLUNGE, POST, WHEEL_PLUNGE},
    sim::Hero,
    sound::Sfx,
};

/// 160 × 160 cells @ 0.50m = 80m × 80m high-precision sliding window (3x faster CPU, constant O(1) cost!).
pub const N: usize = 160;
pub const DX: f32 = 0.50;
const CELLS: usize = N * N;
const STEP: f32 = 1. / 60.;
const SNAP: f32 = 4.0; // Snap sliding window origin in 4m increments (8 cells)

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
    origin: [f32; 2],
    sites: Vec<Site>,
    cells: Vec<Cell>,
    next: Vec<Cell>,
    rng: Rng,
    breeze_min_quiet: f32,
    breeze_age: f32,
    breeze_dur: f32,
    breeze_strength: f32,
    breeze_dir: [f32; 2],
    breeze_active: bool,
    breeze_just_started: bool,
    breeze_level: f32,
    breeze_enabled: bool,
    pub water_flow: f32,
    elapsed: f32,
    sim_time: f32,
    wet_feet: f32,
    pub samples: Vec<[f32; 4]>,
}

fn sample_site(x: f32, z: f32, col: usize, row: usize) -> Site {
    let map = scene();
    let ground = map.terrain(x, z);
    let water_tier = water_tier_at(x, z);
    let (u, v) = map.gate.local(x, z);
    let post = (u.abs() - POST).hypot(v) < 0.34;
    let lamp = map.lamps.iter().any(|lamp| (x - lamp.x).hypot(z - lamp.z) < 0.38);
    let slope = (map.terrain(x + DX, z) - ground).hypot(map.terrain(x, z + DX) - ground) / DX;
    let rim = col.min(N - 1 - col).min(row).min(N - 1 - row) as f32;
    Site {
        water_tier,
        fuel: water_tier == 0 && !post && !lamp && slope < 1.2 && ground < 82.0,
        shelter: if lamp || post {
            0.12
        } else {
            1. - 0.68 * smooth(0.63, 2.7, slope)
        },
        damping: 0.968 - 0.25 * (1. - smooth(1., 12., rim)),
    }
}

impl Environment {
    pub fn new() -> Self {
        let half = (N as f32) * DX * 0.5;
        let ox = (super::scene::RING_CENTER.0 / SNAP).round() * SNAP - half;
        let oz = (super::scene::RING_CENTER.1 / SNAP).round() * SNAP - half;
        let mut env = Self {
            origin: [ox, oz],
            sites: vec![Site::default(); CELLS],
            cells: vec![Cell::default(); CELLS],
            next: vec![Cell::default(); CELLS],
            rng: Rng(0x93affa13),
            breeze_min_quiet: 4.5,
            breeze_age: 0.,
            breeze_dur: 7.4,
            breeze_strength: 0.9,
            breeze_dir: [-0.88, -0.47],
            breeze_active: false,
            breeze_just_started: false,
            breeze_level: 0.,
            breeze_enabled: false,
            water_flow: 0.22,
            elapsed: 0.,
            sim_time: 0.,
            wet_feet: 0.,
            samples: vec![[0.; 4]; CELLS * 2],
        };
        env.rebuild_sites();
        env
    }

    pub fn origin(&self) -> [f32; 2] {
        self.origin
    }

    #[inline]
    fn position(&self, i: usize) -> (f32, f32) {
        (
            self.origin[0] + (i % N) as f32 * DX,
            self.origin[1] + (i / N) as f32 * DX,
        )
    }

    #[inline]
    fn index(&self, x: f32, z: f32) -> usize {
        let col = ((x - self.origin[0]) / DX).round().clamp(1., (N - 2) as f32) as usize;
        let row = ((z - self.origin[1]) / DX).round().clamp(1., (N - 2) as f32) as usize;
        row * N + col
    }

    fn rebuild_sites(&mut self) {
        for row in 0..N {
            let z = self.origin[1] + row as f32 * DX;
            for col in 0..N {
                let x = self.origin[0] + col as f32 * DX;
                self.sites[row * N + col] = sample_site(x, z, col, row);
            }
        }
    }

    /// Recenter sliding 80m × 80m clipmap around Hero when Hero moves > 10m from center.
    fn maybe_recenter(&mut self, hero_x: f32, hero_z: f32) {
        let half = (N as f32) * DX * 0.5;
        let cx = self.origin[0] + half;
        let cz = self.origin[1] + half;
        if (hero_x - cx).abs() < 10.0 && (hero_z - cz).abs() < 10.0 {
            return;
        }
        let new_ox = (hero_x / SNAP).round() * SNAP - half;
        let new_oz = (hero_z / SNAP).round() * SNAP - half;
        let shift_x = ((new_ox - self.origin[0]) / DX).round() as isize;
        let shift_z = ((new_oz - self.origin[1]) / DX).round() as isize;
        if shift_x == 0 && shift_z == 0 {
            return;
        }
        let mut shifted_cells = vec![Cell::default(); CELLS];
        let mut shifted_sites = vec![Site::default(); CELLS];
        for row in 0..N {
            let src_row = row as isize + shift_z;
            let wz = new_oz + row as f32 * DX;
            for col in 0..N {
                let src_col = col as isize + shift_x;
                let dst = row * N + col;
                if src_row >= 0 && src_row < N as isize && src_col >= 0 && src_col < N as isize {
                    let src = (src_row as usize) * N + (src_col as usize);
                    shifted_cells[dst] = self.cells[src];
                    shifted_sites[dst] = self.sites[src];
                } else {
                    let wx = new_ox + col as f32 * DX;
                    shifted_sites[dst] = sample_site(wx, wz, col, row);
                }
            }
        }
        self.origin = [new_ox, new_oz];
        self.cells = shifted_cells;
        self.sites = shifted_sites;
    }

    pub fn breeze_intensity(&self) -> f32 {
        self.breeze_level
    }

    #[allow(dead_code)]
    pub fn set_breeze_enabled(&mut self, enabled: bool) {
        self.breeze_enabled = enabled;
    }

    #[allow(dead_code)]
    pub fn trigger_breeze(&mut self) {
        self.breeze_active = true;
        self.breeze_age = 0.;
        self.breeze_dur = self.rng.range(6.2, 8.8);
        self.breeze_strength = self.rng.range(0.68, 1.12);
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
        self.cells[self.index(x, z)].wind
    }

    #[allow(dead_code)]
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        self.cells[self.index(x, z)].height
    }

    pub fn step(&mut self, dt: f32, hero: &mut Hero, mut input: ActionInput, mut play: impl FnMut(Sfx)) {
        if input.restart_pressed {
            *hero = Hero::new();
            *self = Self::new();
            return;
        }
        self.maybe_recenter(hero.x, hero.z);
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

    fn update_breeze(&mut self) {
        if self.breeze_active {
            self.breeze_age += STEP;
            if self.breeze_age >= self.breeze_dur {
                self.breeze_active = false;
                self.breeze_age = 0.;
            }
        } else if self.breeze_enabled {
            if self.breeze_min_quiet > 0. {
                self.breeze_min_quiet -= STEP;
            } else if self.rng.next() < STEP / 13.0 {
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
        let flow_k = smooth(0.15, 0.85, self.water_flow);
        let cascade_pulse = ((t * 14.2).sin() * 0.0055 + (t * 21.7).cos() * 0.0032) * flow_k;
        let wheel_pulse = ((t * 16.5).sin() * 0.0046 + (t * 9.8).cos() * 0.0028) * flow_k;

        for j in 1..N - 1 {
            for k in 1..N - 1 {
                let i = j * N + k;
                let site = self.sites[i];
                let (x, z) = self.position(i);
                let (dx, dz) = (x - hero.x, z - hero.z);
                let d2 = dx * dx + dz * dz;
                let near = d2 < 3.2;
                let d = if near { d2.sqrt() } else { 2. };
                let touch = proximity * (1. - smooth(0.14, radius + 0.25, d));
                let mut c = self.cells[i];

                let [wx, wz] = c.wind;
                let sx = if wx < 0. { i + 1 } else { i - 1 };
                let sz = if wz < 0. { i + N } else { i - N };
                let advect = |a: [f32; 2], b: [f32; 2], s: f32| {
                    let s = (s * STEP / DX).min(0.45);
                    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]
                };
                let mut w = advect(c.wind, self.cells[sx].wind, wx.abs());
                w = advect(w, self.cells[sz].wind, wz.abs());
                let neighbors = [i - 1, i + 1, i - N, i + N];
                let avg = neighbors.iter().fold([0., 0.], |a, &n| [a[0] + self.cells[n].wind[0], a[1] + self.cells[n].wind[1]]);
                w[0] += (avg[0] * 0.25 - w[0]) * 0.16;
                w[1] += (avg[1] * 0.25 - w[1]) * 0.16;

                let mut target_w = [0.0_f32, 0.0_f32];
                if breeze > 0.005 {
                    let w_boost = breeze * 3.8 * site.shelter;
                    target_w[0] += bdx * w_boost;
                    target_w[1] += bdz * w_boost;
                }
                w[0] += (target_w[0] - w[0]) * 0.07;
                w[1] += (target_w[1] - w[1]) * 0.07;
                if near {
                    let swirl = (1. - smooth(0., 1.85, d)) * (0.28 + air * 1.45);
                    w[0] += (hero.vx * 0.55 + dx * air * 1.2) * swirl * STEP * 8.0;
                    w[1] += (hero.vz * 0.55 + dz * air * 1.2) * swirl * STEP * 8.0;
                }
                c.wind = [w[0].clamp(-6.5, 6.5), w[1].clamp(-6.5, 6.5)];

                let push_x = c.wind[0] * 0.24 * site.shelter;
                let push_z = c.wind[1] * 0.24 * site.shelter;
                let (mut bx, mut bz) = (c.bend[0], c.bend[1]);
                let (mut rx, mut rz) = (c.rate[0], c.rate[1]);
                rx += ((push_x - bx) * 26. - rx * 6.8) * STEP;
                rz += ((push_z - bz) * 26. - rz * 6.8) * STEP;
                if near && touch > 0.01 {
                    let inv = 1. / d.max(0.18);
                    rx += dx * inv * touch * 11. * STEP;
                    rz += dz * inv * touch * 11. * STEP;
                }
                bx = (bx + rx * STEP).clamp(-1.4, 1.4);
                bz = (bz + rz * STEP).clamp(-1.4, 1.4);
                c.bend = [bx, bz];
                c.rate = [rx, rz];

                let press_target = if near && active {
                    (1. - smooth(0.10, radius * 1.25, d)) * (0.55 + 0.35 * earth)
                } else {
                    0.
                };
                if press_target > c.pressed {
                    c.pressed = press_target;
                } else {
                    c.pressed = (c.pressed - STEP * 0.32).max(0.);
                }

                if site.water_tier > 0 {
                    let mut sum = 0.;
                    let mut count = 0.;
                    for &n in &neighbors {
                        if self.sites[n].water_tier == site.water_tier {
                            sum += self.cells[n].height;
                            count += 1.;
                        }
                    }
                    let lap = if count > 0. { sum / count - c.height } else { 0. };
                    let mut v = (c.vertical + lap * 46. * STEP) * site.damping;
                    if near && site.water_tier == hero_tier && immersion > 0.01 {
                        let ring = 1. - smooth(0.12, radius + 0.35, d);
                        v -= (pace * 0.42 + hero.splash * 2.8) * ring * immersion * STEP * 5.2;
                    }
                    if (x - CASCADE_PLUNGE.0).hypot(z - CASCADE_PLUNGE.1) < 1.35 {
                        v += cascade_pulse;
                    }
                    if (x - WHEEL_PLUNGE.0).hypot(z - WHEEL_PLUNGE.1) < 1.35 {
                        v += wheel_pulse;
                    }
                    c.vertical = v.clamp(-1.8, 1.8);
                    c.height = (c.height + c.vertical * STEP).clamp(-0.22, 0.22);
                    c.moisture = 1.;
                } else {
                    c.height = 0.;
                    c.vertical = 0.;
                    let add_wet = if near && (water > 0.15 || self.wet_feet > 0.05) {
                        touch * (water * 0.9 + self.wet_feet * 0.45)
                    } else {
                        0.
                    };
                    c.moisture = (c.moisture + add_wet * STEP * 2.5 - STEP * 0.11).clamp(0., 1.);
                }

                if site.fuel && fire > 0.2 && near && touch > 0.05 {
                    c.heat = (c.heat + fire * touch * STEP * 2.2 * (1. - c.moisture * 0.7)).min(1.);
                } else {
                    c.heat = (c.heat - STEP * 0.55).max(0.);
                }
                if c.heat > 0.25 {
                    c.charred = (c.charred + c.heat * STEP * 1.1).min(1.);
                    c.recovery = 0.;
                } else if c.charred > 0. {
                    c.recovery += STEP * 0.08;
                    c.charred = (c.charred - STEP * 0.045 * c.recovery.min(1.)).max(0.);
                }

                c.pressure = 0.;
                self.next[i] = c;
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
        for (i, c) in self.cells.iter().enumerate() {
            self.samples[i] = [c.bend[0], c.bend[1], c.charred, c.heat];
            self.samples[CELLS + i] = [c.height, c.moisture, c.pressed, 0.];
        }
    }
}
