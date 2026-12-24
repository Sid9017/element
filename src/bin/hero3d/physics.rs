//! Wind, waves, moisture, heat and burnt grass at a fixed rate in a window of `40m × 40m` that travels with
//! Hero through the 560m × 520m world. How grass bends is up to `tread.rs`.
use super::{
    gpu::half,
    input::ActionInput,
    scene::{ground_point, scene, smooth, water_tier_at, water_tier_over, Rng, CASCADE_PLUNGE, POINT_STEP, POST, WHEEL_PLUNGE},
    sim::Hero,
    sound::Sfx,
    tread::{Body, Tread},
};

/// Cells along one side of the window. The picture shows 8 m around Hero; waves die out over the outer 6 m.
pub const N: usize = 80;
pub const DX: f32 = POINT_STEP;
const CELLS: usize = N * N;
const STEP: f32 = 1. / 60.;
/// The window follows Hero in steps of this many metres.
const SNAP: f32 = 1.0;

#[derive(Default, Clone, Copy)]
struct Site {
    water_tier: u8,
    fuel: bool,
    shelter: f32,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    wind: [f32; 2],
    height: f32,
    vertical: f32,
    moisture: f32,
    heat: f32,
    charred: f32,
    recovery: f32,
}

impl Cell {
    /// Nothing is going on here: no wind, dry, cold and green.
    fn asleep(&self) -> bool {
        self.wind == [0.; 2] && self.moisture == 0. && self.heat == 0. && self.charred == 0.
    }
}

pub struct Environment {
    origin: [f32; 2],
    sites: Vec<Site>,
    /// How much of its speed the water keeps in every step: less towards the rim of the window.
    damping: Vec<f32>,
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
    /// Height of the water, moisture, how charred the ground is and its heat, cell by cell, as half floats.
    pub samples: Vec<[u16; 4]>,
    /// How the grass around Hero bends.
    pub tread: Tread,
    /// Whatever else moves through it.
    pub bodies: Vec<Body>,
}

fn sample_site(x: f32, z: f32) -> Site {
    let map = scene();
    let (i, j) = ((x / DX).round() as i32, (z / DX).round() as i32);
    let ground = ground_point(i, j);
    let water_tier = water_tier_over(x, z, || ground);
    let (u, v) = map.gate.local(x, z);
    let post = (u.abs() - POST).hypot(v) < 0.34;
    let lamp = map.lamps.iter().any(|lamp| (x - lamp.x).hypot(z - lamp.z) < 0.38);
    let slope = (ground_point(i + 1, j) - ground).hypot(ground_point(i, j + 1) - ground) / DX;
    Site {
        water_tier,
        fuel: water_tier == 0 && !post && !lamp && slope < 1.2 && ground < 82.0,
        shelter: if lamp || post {
            0.12
        } else {
            1. - 0.68 * smooth(0.63, 2.7, slope)
        },
    }
}

fn damping_at(col: usize, row: usize) -> f32 {
    let rim = col.min(N - 1 - col).min(row).min(N - 1 - row) as f32;
    0.968 - 0.25 * (1. - smooth(1., 12., rim))
}

/// Fills `new` with `old` moved by whole cells; what comes in from outside is made by `fresh(col, row)`.
fn slide<T: Copy>(old: &[T], new: &mut [T], by: (isize, isize), fresh: impl Fn(usize, usize) -> T) {
    let inside = |at: usize, by: isize| (at as isize + by >= 0 && at as isize + by < N as isize).then(|| (at as isize + by) as usize);
    for row in 0..N {
        let from = inside(row, by.1);
        for col in 0..N {
            new[row * N + col] = match (inside(col, by.0), from) {
                (Some(c), Some(r)) => old[r * N + c],
                _ => fresh(col, row),
            };
        }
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
            damping: (0..CELLS).map(|i| damping_at(i % N, i / N)).collect(),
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
            samples: vec![[0; 4]; CELLS],
            tread: Tread::new(),
            bodies: Vec::new(),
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
        for i in 0..CELLS {
            let (x, z) = self.position(i);
            self.sites[i] = sample_site(x, z);
        }
    }

    /// Moves the window along as soon as Hero is a metre off its middle.
    fn maybe_recenter(&mut self, hero_x: f32, hero_z: f32) {
        let half = (N as f32) * DX * 0.5;
        let [x, z] = self.origin;
        if (hero_x - x - half).abs() < SNAP && (hero_z - z - half).abs() < SNAP {
            return;
        }
        self.origin = [hero_x, hero_z].map(|v| (v / SNAP).round() * SNAP - half);
        let [new_x, new_z] = self.origin;
        let by = (((new_x - x) / DX).round() as isize, ((new_z - z) / DX).round() as isize);
        slide(&self.cells, &mut self.next, by, |_, _| Cell::default());
        std::mem::swap(&mut self.cells, &mut self.next);
        let old = self.sites.clone();
        slide(&old, &mut self.sites, by, |col, row| sample_site(new_x + col as f32 * DX, new_z + row as f32 * DX));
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
        let [water, air, fire, _] = hero.weights;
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
                let mut c = self.cells[i];
                let neighbors = [i - 1, i + 1, i - N, i + N];
                let winds = neighbors.map(|n| self.cells[n].wind);
                if !near && breeze <= 0.005 && site.water_tier == 0 && c.asleep() && winds == [[0.; 2]; 4] {
                    self.next[i] = c;
                    continue;
                }
                let d = if near { d2.sqrt() } else { 2. };
                let touch = if near { proximity * (1. - smooth(0.14, radius + 0.25, d)) } else { 0. };

                let [wx, wz] = c.wind;
                let advect = |a: [f32; 2], b: [f32; 2], s: f32| {
                    let s = (s * STEP / DX).min(0.45);
                    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]
                };
                let mut w = advect(c.wind, winds[(wx < 0.) as usize], wx.abs());
                w = advect(w, winds[2 + (wz < 0.) as usize], wz.abs());
                let avg = winds.iter().fold([0., 0.], |a, n| [a[0] + n[0], a[1] + n[1]]);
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
                c.wind = w.map(|v| if v.abs() < 0.001 { 0. } else { v.clamp(-6.5, 6.5) });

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
                    let mut v = (c.vertical + lap * 46. * STEP) * self.damping[i];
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
                    if c.vertical.abs() < 1e-5 && c.height.abs() < 1e-5 {
                        (c.vertical, c.height) = (0., 0.);
                    }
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

                self.next[i] = c;
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
        for (c, sample) in self.cells.iter().zip(&mut self.samples) {
            let shown = [c.height, c.moisture, c.charred, c.heat];
            *sample = if shown == [0.; 4] { [0; 4] } else { shown.map(half) };
        }
        self.tread.tick(STEP, hero, &self.bodies);
    }
}
