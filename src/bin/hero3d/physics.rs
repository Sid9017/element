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
use std::ops::Range;

/// Cells along one side of the window. The picture shows 8 m around Hero; waves die out over the outer 6 m.
pub const N: usize = 80;
pub const DX: f32 = POINT_STEP;
const CELLS: usize = N * N;
const STEP: f32 = 1. / 60.;
/// The window follows Hero in steps of this many metres.
pub const SNAP: f32 = 1.0;

/// How strongly water that Hero has pushed down finds back to its level: a pool he swims in for long would run dry.
const REFILL: f32 = 6.0;

/// Farther than the root of this from Hero nothing he does reaches a cell.
const NEAR: f32 = 3.2;

#[derive(Default, Clone, Copy)]
struct Site {
    water_tier: u8,
    fuel: bool,
    /// What falls into the water here: 1 the cascade, 2 what the wheel lifts.
    plunge: u8,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Cell {
    height: f32,
    vertical: f32,
    moisture: f32,
    heat: f32,
    charred: f32,
    recovery: f32,
}

impl Cell {
    /// Nothing is going on here: dry, cold and green.
    fn asleep(&self) -> bool {
        self.moisture == 0. && self.heat == 0. && self.charred == 0.
    }

    fn sample(&self) -> [u16; 4] {
        [self.height, self.moisture, self.charred, self.heat].map(half)
    }
}

/// The wind of all cells. Eastward and southward speeds lie apart, so that several cells can be worked out at a time.
#[derive(Clone, Debug, PartialEq)]
struct Air([Vec<f32>; 2]);

impl Air {
    fn still() -> Self {
        Self([vec![0.; CELLS], vec![0.; CELLS]])
    }

    fn row(&self, axis: usize, j: usize) -> &[f32; N] {
        self.0[axis][j * N..][..N].try_into().unwrap()
    }

    fn is_still(&self, j: usize) -> bool {
        [0, 1].iter().all(|&axis| self.row(axis, j).iter().fold(true, |still, &v| still & (v == 0.)))
    }
}

/// What Hero and the breeze do to the fields in one step.
struct Stir {
    at: [f32; 2],
    speed: [f32; 2],
    weights: [f32; 4],
    radius: f32,
    splash: f32,
    /// How near he is to the ground, `0..1`.
    nearness: f32,
    wet_feet: f32,
    /// The water he is over, and how deep he is in it.
    tier: u8,
    immersion: f32,
    breeze: f32,
    toward: [f32; 2],
    cascade: f32,
    wheel: f32,
    /// The cells he may reach
    cols: Range<usize>,
    rows: Range<usize>,
}

/// How the air of one row moves on in one step. `gust` is what Hero stirs up there.
fn blow_row(old: &Air, j: usize, toward: [f32; 2], shelter: &[f32; N], gust: &[[f32; N]; 2], new: [&mut [f32; N]; 2]) {
    let (here, above, below) = ([0, 1].map(|a| old.row(a, j)), [0, 1].map(|a| old.row(a, j - 1)), [0, 1].map(|a| old.row(a, j + 1)));
    let limit = |v: f32| if v.abs() < 0.001 { 0. } else { v.clamp(-6.5, 6.5) };
    let [new_x, new_z] = new;
    for k in 1..N - 1 {
        let (x, z) = (here[0][k], here[1][k]);
        // The wind brings along what blows where it comes from.
        let from = |own: f32, there: f32, speed: f32| own + (there - own) * (speed * STEP / DX).min(0.45);
        let next = |a: usize, own: f32| {
            let side = if x < 0. { here[a][k + 1] } else { here[a][k - 1] };
            let ahead = if z < 0. { below[a][k] } else { above[a][k] };
            let w = from(from(own, side, x.abs()), ahead, z.abs());
            let around = here[a][k - 1] + here[a][k + 1] + above[a][k] + below[a][k];
            let w = w + (around * 0.25 - w) * 0.16;
            w + (toward[a] * shelter[k] - w) * 0.07 + gust[a][k]
        };
        new_x[k] = limit(next(0, x));
        new_z[k] = limit(next(1, z));
    }
}

pub struct Environment {
    origin: [f32; 2],
    sites: Vec<Site>,
    /// How much of the wind reaches a cell.
    shelter: Vec<f32>,
    /// Cells under water but for the rim of the window, and which of their neighbours belong to the same water: one
    /// bit each for west, east, north and south.
    waters: Vec<(u16, u8)>,
    /// How much of its speed the water keeps in every step: less towards the rim of the window.
    damping: Vec<f32>,
    cells: Vec<Cell>,
    /// The rows of cells without any ground that is wet, hot or burnt
    dry: [bool; N],
    air: Air,
    /// The air before the last step.
    air_before: Air,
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

/// What a cell is like, and how much of the wind reaches it.
fn sample_site(x: f32, z: f32) -> (Site, f32) {
    let map = scene();
    let (i, j) = ((x / DX).round() as i32, (z / DX).round() as i32);
    let ground = ground_point(i, j);
    let water_tier = water_tier_over(x, z, || ground);
    let (u, v) = map.gate.local(x, z);
    let post = (u.abs() - POST).hypot(v) < 0.34;
    let lamp = map.lamps.iter().any(|lamp| (x - lamp.x).hypot(z - lamp.z) < 0.38);
    let slope = (ground_point(i + 1, j) - ground).hypot(ground_point(i, j + 1) - ground) / DX;
    let below = |(px, pz): (f32, f32)| (x - px).hypot(z - pz) < 1.35;
    let site = Site {
        water_tier,
        fuel: water_tier == 0 && !post && !lamp && slope < 1.2 && ground < 82.0,
        plunge: below(CASCADE_PLUNGE) as u8 + 2 * below(WHEEL_PLUNGE) as u8,
    };
    (site, if lamp || post { 0.12 } else { 1. - 0.68 * smooth(0.63, 2.7, slope) })
}

fn damping_at(col: usize, row: usize) -> f32 {
    let rim = col.min(N - 1 - col).min(row).min(N - 1 - row) as f32;
    0.968 - 0.25 * (1. - smooth(1., 12., rim))
}

/// Moves all `cells` by whole cells; what comes in from outside is made by `fresh(col, row)`.
fn slide<T: Copy>(cells: &mut Vec<T>, by: (isize, isize), mut fresh: impl FnMut(usize, usize) -> T) {
    let known = |by: isize| (-by).clamp(0, N as isize) as usize..(N as isize - by).clamp(0, N as isize) as usize;
    let (cols, rows) = (known(by.0), known(by.1));
    let mut new = Vec::with_capacity(CELLS);
    for row in 0..N {
        let cols = if rows.contains(&row) { cols.clone() } else { N..N };
        new.extend((0..cols.start).map(|col| fresh(col, row)));
        if !cols.is_empty() {
            let from = (row as isize + by.1) as usize * N + (cols.start as isize + by.0) as usize;
            new.extend_from_slice(&cells[from..from + cols.len()]);
        }
        new.extend((cols.end..N).map(|col| fresh(col, row)));
    }
    *cells = new;
}

impl Environment {
    pub fn new() -> Self {
        let half = (N as f32) * DX * 0.5;
        let ox = (super::scene::RING_CENTER.0 / SNAP).round() * SNAP - half;
        let oz = (super::scene::RING_CENTER.1 / SNAP).round() * SNAP - half;
        let mut env = Self {
            origin: [ox, oz],
            sites: vec![Site::default(); CELLS],
            shelter: vec![1.; CELLS],
            waters: Vec::new(),
            damping: (0..CELLS).map(|i| damping_at(i % N, i / N)).collect(),
            cells: vec![Cell::default(); CELLS],
            dry: [false; N],
            air: Air::still(),
            air_before: Air::still(),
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

    /// Where no ground gets wet or burns, and no water gives way: the gorge has that in its own rules. Its window lies
    /// beyond every map, so that no shader finds anything in it. Only the grass is bent, and the breeze blows.
    pub fn apart() -> Self {
        Self {
            origin: [1.0e6; 2],
            sites: Vec::new(),
            shelter: Vec::new(),
            waters: Vec::new(),
            damping: Vec::new(),
            cells: Vec::new(),
            dry: [true; N],
            air: Air([Vec::new(), Vec::new()]),
            air_before: Air([Vec::new(), Vec::new()]),
            rng: Rng(0x93affa13),
            breeze_min_quiet: 0.,
            breeze_age: 0.,
            breeze_dur: 0.,
            breeze_strength: 0.,
            breeze_dir: [-0.88, -0.47],
            breeze_active: false,
            breeze_just_started: false,
            breeze_level: 0.,
            breeze_enabled: false,
            water_flow: 0.45,
            elapsed: 0.,
            sim_time: 0.,
            wet_feet: 0.,
            samples: vec![[0; 4]; CELLS],
            tread: Tread::new(),
            bodies: Vec::new(),
        }
    }

    /// How strongly the breeze blows, `0..1`, where the rules of another chapter say so.
    pub fn set_breeze(&mut self, level: f32) {
        self.breeze_level = level;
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
            (self.sites[i], self.shelter[i]) = sample_site(x, z);
        }
        self.join_waters();
    }

    fn join_waters(&mut self) {
        let tier = |i: usize| self.sites[i].water_tier;
        let inner = (1..N - 1).flat_map(|j| (1..N - 1).map(move |k| j * N + k));
        self.waters = inner
            .filter(|&i| tier(i) > 0)
            .map(|i| (i as u16, [i - 1, i + 1, i - N, i + N].iter().enumerate().map(|(bit, &n)| ((tier(n) == tier(i)) as u8) << bit).sum()))
            .collect();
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
        slide(&mut self.cells, by, |_, _| Cell::default());
        slide(&mut self.samples, by, |_, _| [0; 4]);
        self.dry = [false; N];
        self.air.0.iter_mut().for_each(|speeds| slide(speeds, by, |_, _| 0.));
        // Nothing is worked out along the rim, so there everything comes to rest.
        for i in (0..CELLS).filter(|i| [i % N, i / N].iter().any(|&at| at == 0 || at == N - 1)) {
            (self.cells[i].height, self.cells[i].vertical) = (0., 0.);
            self.samples[i] = self.cells[i].sample();
            self.air.0.iter_mut().for_each(|speeds| speeds[i] = 0.);
        }
        let mut sheltered = Vec::new();
        slide(&mut self.sites, by, |col, row| {
            let (site, shelter) = sample_site(new_x + col as f32 * DX, new_z + row as f32 * DX);
            sheltered.push(shelter);
            site
        });
        let mut sheltered = sheltered.into_iter();
        slide(&mut self.shelter, by, |_, _| sheltered.next().expect("as many as there are new sites"));
        self.join_waters();
    }

    /// Whether the ground between the corners `low` and `high` is wet, burnt or hot. Where water stands it always
    /// is wet: that does not count.
    pub fn marks(&self, low: [f32; 2], high: [f32; 2]) -> bool {
        let span = |c: usize| {
            let at = |v: f32| (v - self.origin[c]) / DX;
            at(low[c]).floor().max(0.0) as usize..(at(high[c]).ceil().max(-1.0) + 1.0).min(N as f32) as usize
        };
        let marked = |i: usize| {
            let (cell, site) = (&self.cells[i], &self.sites[i]);
            site.water_tier == 0 && (cell.moisture > 0.0 || cell.charred > 0.0 || cell.heat > 0.0)
        };
        span(1).any(|row| !self.dry[row] && span(0).any(|col| marked(row * N + col)))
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
        let i = self.index(x, z);
        [self.air.0[0][i], self.air.0[1][i]]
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
        self.wet_feet = if hero.wet() { 1. } else { (self.wet_feet - STEP * 1.4).max(0.) };
        let stir = self.stir(hero);
        self.blow(&stir);
        self.wave(&stir);
        self.soak_and_burn(&stir);
        self.tread.tick(STEP, hero, &self.bodies);
    }

    fn stir(&self, hero: &Hero) -> Stir {
        let tier = water_tier_at(hero.x, hero.z);
        let level = hero.water_level().unwrap_or(super::scene::WATER_LEVEL);
        let t = self.sim_time;
        let flow = smooth(0.15, 0.85, self.water_flow);
        let around = |c: usize, at: f32| {
            let (at, reach) = ((at - self.origin[c]) / DX, NEAR.sqrt() / DX);
            (at - reach).ceil().clamp(1., N as f32) as usize..((at + reach).floor() + 1.).clamp(0., (N - 1) as f32) as usize
        };
        Stir {
            at: [hero.x, hero.z],
            speed: [hero.vx, hero.vz],
            weights: hero.weights,
            radius: hero.radius(),
            splash: hero.splash,
            nearness: 1. - smooth(0., 0.58, hero.height),
            wet_feet: self.wet_feet,
            tier,
            immersion: if tier > 0 { smooth(-0.02, 0.08, level - hero.floor() - hero.height) } else { 0. },
            breeze: self.breeze_level,
            toward: self.breeze_dir,
            cascade: ((t * 14.2).sin() * 0.0055 + (t * 21.7).cos() * 0.0032) * flow,
            wheel: ((t * 16.5).sin() * 0.0046 + (t * 9.8).cos() * 0.0028) * flow,
            cols: around(0, hero.x),
            rows: around(1, hero.z),
        }
    }

    /// How far cell `i` is from Hero, eastward and southward, if he can reach it.
    fn off(&self, i: usize, stir: &Stir) -> Option<[f32; 2]> {
        if !stir.rows.contains(&(i / N)) || !stir.cols.contains(&(i % N)) {
            return None;
        }
        let (x, z) = self.position(i);
        let off = [x - stir.at[0], z - stir.at[1]];
        (off[0] * off[0] + off[1] * off[1] < NEAR).then_some(off)
    }

    fn blow(&mut self, stir: &Stir) {
        std::mem::swap(&mut self.air, &mut self.air_before);
        let before = &self.air_before;
        let windy = stir.breeze > 0.005;
        let toward = stir.toward.map(|v| if windy { v * stir.breeze * 3.8 } else { 0. });
        let air = stir.weights[1];
        let still: [bool; N] = std::array::from_fn(|j| before.is_still(j));
        for j in 1..N - 1 {
            let mut gust = [[0.; N]; 2];
            if stir.rows.contains(&j) {
                for k in stir.cols.clone() {
                    if let Some(off) = self.off(j * N + k, stir) {
                        let swirl = (1. - smooth(0., 1.85, off[0].hypot(off[1]))) * (0.28 + air * 1.45);
                        for a in 0..2 {
                            gust[a][k] = (stir.speed[a] * 0.55 + off[a] * air * 1.2) * swirl * STEP * 8.0;
                        }
                    }
                }
            }
            let [new_x, new_z] = &mut self.air.0;
            let new = [new_x, new_z].map(|speeds| -> &mut [f32; N] { (&mut speeds[j * N..][..N]).try_into().unwrap() });
            if windy || !still[j - 1] || !still[j] || !still[j + 1] || gust != [[0.; N]; 2] {
                blow_row(before, j, toward, self.shelter[j * N..][..N].try_into().unwrap(), &gust, new);
            } else {
                new.into_iter().for_each(|row| row.fill(0.));
            }
        }
    }

    /// Waves: first all speeds change, then all heights.
    fn wave(&mut self, stir: &Stir) {
        let pace = stir.speed[0].hypot(stir.speed[1]);
        for &(i, kin) in &self.waters {
            let i = i as usize;
            let (mut sum, mut count) = (0., 0.);
            for (bit, n) in [i - 1, i + 1, i - N, i + N].into_iter().enumerate() {
                if kin >> bit & 1 == 1 {
                    sum += self.cells[n].height;
                    count += 1.;
                }
            }
            let (c, site) = (&self.cells[i], &self.sites[i]);
            let lap = if count > 0. { sum / count - c.height } else { 0. };
            let mut v = (c.vertical + (lap * 46. - c.height * REFILL) * STEP) * self.damping[i];
            if site.water_tier == stir.tier && stir.immersion > 0.01 {
                if let Some(off) = self.off(i, stir) {
                    let ring = 1. - smooth(0.12, stir.radius + 0.35, off[0].hypot(off[1]));
                    v -= (pace * 0.42 + stir.splash * 2.8) * ring * stir.immersion * STEP * 5.2;
                }
            }
            if site.plunge & 1 != 0 {
                v += stir.cascade;
            }
            if site.plunge & 2 != 0 {
                v += stir.wheel;
            }
            self.cells[i].vertical = v.clamp(-1.8, 1.8);
        }
        for &(i, _) in &self.waters {
            let c = &mut self.cells[i as usize];
            c.height = (c.height + c.vertical * STEP).clamp(-0.22, 0.22);
            if c.vertical.abs() < 1e-5 && c.height.abs() < 1e-5 {
                (c.vertical, c.height) = (0., 0.);
            }
            c.moisture = 1.;
            self.samples[i as usize] = c.sample();
        }
    }

    /// The ground gets wet under wet feet, and burns under fiery ones.
    fn soak_and_burn(&mut self, stir: &Stir) {
        let [water, _, fire, _] = stir.weights;
        let rows: Vec<usize> = (1..N - 1).filter(|j| !self.dry[*j] || stir.rows.contains(j)).collect();
        rows.iter().for_each(|&j| self.dry[j] = true);
        for i in rows.into_iter().flat_map(|j| j * N + 1..j * N + N - 1) {
            let off = self.off(i, stir);
            if off.is_none() && self.cells[i].asleep() || self.sites[i].water_tier > 0 {
                continue;
            }
            let touch = off.map_or(0., |[x, z]| stir.nearness * (1. - smooth(0.14, stir.radius + 0.25, x.hypot(z))));
            let c = &mut self.cells[i];
            let add_wet = if water > 0.15 || stir.wet_feet > 0.05 { touch * (water * 0.9 + stir.wet_feet * 0.45) } else { 0. };
            c.moisture = (c.moisture + add_wet * STEP * 2.5 - STEP * 0.11).clamp(0., 1.);
            if self.sites[i].fuel && fire > 0.2 && touch > 0.05 {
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
            self.dry[i / N] &= c.asleep();
            self.samples[i] = c.sample();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Form;

    /// The air and all cells after one step, worked out cell by cell from what was before it.
    fn plain(env: &Environment, stir: &Stir) -> (Air, Vec<Cell>) {
        let [water, air, fire, _] = stir.weights;
        let wind = |i: usize| [env.air.0[0][i], env.air.0[1][i]];
        let (mut winds, mut cells) = (env.air.clone(), env.cells.clone());
        for i in (1..N - 1).flat_map(|j| (1..N - 1).map(move |k| j * N + k)) {
            let (site, damping, mut c) = (env.sites[i], env.damping[i], env.cells[i]);
            let (x, z) = env.position(i);
            let (dx, dz) = (x - stir.at[0], z - stir.at[1]);
            let d = dx.hypot(dz);
            let near = d * d < NEAR;
            let touch = if near { stir.nearness * (1. - smooth(0.14, stir.radius + 0.25, d)) } else { 0. };
            let neighbors = [i - 1, i + 1, i - N, i + N];

            let around = neighbors.map(wind);
            let [wx, wz] = wind(i);
            let advect = |a: [f32; 2], b: [f32; 2], s: f32| {
                let s = (s * STEP / DX).min(0.45);
                [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]
            };
            let mut w = advect(wind(i), around[(wx < 0.) as usize], wx.abs());
            w = advect(w, around[2 + (wz < 0.) as usize], wz.abs());
            for a in 0..2 {
                let mean = around.iter().map(|n| n[a]).sum::<f32>() * 0.25;
                w[a] += (mean - w[a]) * 0.16;
                let toward = if stir.breeze > 0.005 { stir.toward[a] * stir.breeze * 3.8 * env.shelter[i] } else { 0. };
                w[a] += (toward - w[a]) * 0.07;
                if near {
                    let swirl = (1. - smooth(0., 1.85, d)) * (0.28 + air * 1.45);
                    w[a] += (stir.speed[a] * 0.55 + [dx, dz][a] * air * 1.2) * swirl * STEP * 8.0;
                }
                winds.0[a][i] = if w[a].abs() < 0.001 { 0. } else { w[a].clamp(-6.5, 6.5) };
            }

            if site.water_tier > 0 {
                let kin: Vec<f32> = neighbors.iter().filter(|&&n| env.sites[n].water_tier == site.water_tier).map(|&n| env.cells[n].height).collect();
                let lap = if kin.is_empty() { 0. } else { kin.iter().sum::<f32>() / kin.len() as f32 - c.height };
                let mut v = (c.vertical + (lap * 46. - c.height * REFILL) * STEP) * damping;
                if near && site.water_tier == stir.tier && stir.immersion > 0.01 {
                    let ring = 1. - smooth(0.12, stir.radius + 0.35, d);
                    v -= (stir.speed[0].hypot(stir.speed[1]) * 0.42 + stir.splash * 2.8) * ring * stir.immersion * STEP * 5.2;
                }
                if (x - CASCADE_PLUNGE.0).hypot(z - CASCADE_PLUNGE.1) < 1.35 {
                    v += stir.cascade;
                }
                if (x - WHEEL_PLUNGE.0).hypot(z - WHEEL_PLUNGE.1) < 1.35 {
                    v += stir.wheel;
                }
                c.vertical = v.clamp(-1.8, 1.8);
                c.height = (c.height + c.vertical * STEP).clamp(-0.22, 0.22);
                if c.vertical.abs() < 1e-5 && c.height.abs() < 1e-5 {
                    (c.vertical, c.height) = (0., 0.);
                }
                c.moisture = 1.;
            } else {
                let add_wet = if water > 0.15 || stir.wet_feet > 0.05 { touch * (water * 0.9 + stir.wet_feet * 0.45) } else { 0. };
                c.moisture = (c.moisture + add_wet * STEP * 2.5 - STEP * 0.11).clamp(0., 1.);
                let burns = site.fuel && fire > 0.2 && touch > 0.05;
                c.heat = if burns { (c.heat + fire * touch * STEP * 2.2 * (1. - c.moisture * 0.7)).min(1.) } else { (c.heat - STEP * 0.55).max(0.) };
                if c.heat > 0.25 {
                    c.charred = (c.charred + c.heat * STEP * 1.1).min(1.);
                    c.recovery = 0.;
                } else if c.charred > 0. {
                    c.recovery += STEP * 0.08;
                    c.charred = (c.charred - STEP * 0.045 * c.recovery.min(1.)).max(0.);
                }
            }
            cells[i] = c;
        }
        (winds, cells)
    }

    #[test]
    fn fields_come_out_as_if_worked_out_cell_by_cell() {
        let mut met = [false; 5]; // wind, waves, wet, hot and burnt ground
        for (x, z, form) in [(2.6, -2.2, Form::Water), (3.0, -46.0, Form::Ink), (-72.0, 45.0, Form::Wind), (79.6, -56.5, Form::Fire), (-98.0, -205.0, Form::Fire)] {
            let mut hero = Hero::new();
            hero.teleport_to(x, z);
            hero.weights = [Form::Water, Form::Wind, Form::Fire, Form::Earth].map(|f| (f == form) as u8 as f32);
            let mut env = Environment::new();
            for k in 0..260 {
                // He walks in a circle wide enough for the window to follow him.
                let turn = k as f32 * 0.05;
                (hero.x, hero.z) = (x + 1.6 * turn.cos(), z + 1.6 * turn.sin());
                (hero.vx, hero.vz) = (-3.0 * turn.sin(), 3.0 * turn.cos());
                if k == 60 {
                    env.trigger_breeze();
                }
                env.maybe_recenter(hero.x, hero.z);
                env.sim_time += STEP;
                env.update_breeze();
                env.wet_feet = if k < 130 { 1. } else { 0. };
                let stir = env.stir(&hero);
                let (air, cells) = plain(&env, &stir);
                env.blow(&stir);
                env.wave(&stir);
                env.soak_and_burn(&stir);
                for i in 0..CELLS {
                    let wind = [0, 1].map(|a| (env.air.0[a][i], air.0[a][i]));
                    // Where one of them has just died down the other may still be a hair above.
                    assert!(wind.iter().all(|(a, b)| (a - b).abs() < 1.1e-3), "wind {wind:?} in cell {i} at {x},{z} after {k} steps");
                    let (a, b) = (env.cells[i], cells[i]);
                    let pairs = [(a.height, b.height), (a.vertical, b.vertical), (a.moisture, b.moisture), (a.heat, b.heat), (a.charred, b.charred), (a.recovery, b.recovery)];
                    assert!(pairs.iter().all(|(a, b)| (a - b).abs() < 1e-5), "{a:?} instead of {b:?} in cell {i} at {x},{z} after {k} steps");
                    for (met, v) in met.iter_mut().zip([wind[0].0, 5.0 * a.height, a.moisture, a.heat, a.charred]) {
                        *met |= v.abs() > 0.05;
                    }
                }
            }
        }
        assert_eq!(met, [true; 5]);
    }

    #[test]
    fn what_is_known_slides_along_and_the_rest_is_made_anew() {
        let place = |col: isize, row: isize| (col, row);
        let there = |by: (isize, isize)| -> Vec<(isize, isize)> { (0..CELLS as isize).map(|i| place(i % N as isize + by.0, i / N as isize + by.1)).collect() };
        for by in [(0, 0), (2, 0), (-2, 4), (3, -5), (-79, 79), (80, 0), (0, -80), (400, -700)] {
            let (mut cells, mut made) = (there((0, 0)), Vec::new());
            slide(&mut cells, by, |col, row| {
                made.push((col, row));
                place(col as isize + by.0, row as isize + by.1)
            });
            assert_eq!(cells, there(by), "moved by {by:?}");
            let left = |by: isize| (N as isize - by.abs()).max(0);
            assert_eq!(made.len() as isize, CELLS as isize - left(by.0) * left(by.1), "moved by {by:?}");
        }
    }

    #[test]
    fn fire_and_wet_feet_leave_marks_and_standing_water_does_not() {
        let mut hero = Hero::new();
        let mut env = Environment::new();
        let walk = |env: &mut Environment, hero: &mut Hero, weights: [f32; 4]| {
            for _ in 0..60 {
                hero.weights = weights;
                env.advance(STEP * 1.001, hero);
            }
        };
        // Dry meadow on the east foothill
        let foot_end = crate::world_spec::world_spec().mountain_layers[0].end;
        hero.teleport_to(foot_end[0], foot_end[2]);
        env.maybe_recenter(hero.x, hero.z);
        let near = |hero: &Hero, r: f32| ([hero.x - r, hero.z - r], [hero.x + r, hero.z + r]);
        let (low, high) = near(&hero, 1.0);
        assert!(!env.marks(low, high), "untouched");
        walk(&mut env, &mut hero, [0., 0., 1., 0.]);
        assert!(env.marks(low, high), "burnt");
        assert!(!env.marks([low[0] + 6.0, low[1]], [high[0] + 6.0, high[1]]), "six metres away it is still green");
        assert!(!env.marks([low[0] + 500.0, low[1]], [high[0] + 500.0, high[1]]), "nothing is known out there");
        // Somewhere in the pool, with nothing but water around
        hero.teleport_to(2.6, -2.2);
        env.maybe_recenter(hero.x, hero.z);
        let wet = |i: usize| [i, i - 2, i + 2, i - 2 * N, i + 2 * N].iter().all(|i| env.waters.iter().any(|w| *w == (*i as u16, 15)));
        let middle = (2 * N..CELLS - 2 * N).find(|&i| wet(i)).expect("the pool is wide enough");
        let (x, z) = env.position(middle);
        walk(&mut env, &mut hero, [1., 0., 0., 0.]);
        assert!(env.samples[middle][1] > 0, "it is wet there");
        let (low, high) = ([x - 0.1, z - 0.1], [x + 0.1, z + 0.1]);
        assert!(!env.marks(low, high), "but that is no mark");
    }

    #[test]
    fn a_pool_keeps_its_level_however_long_hero_swims_in_it() {
        let (middle, r, speed) = (super::super::scene::SANCTUARY_POOL, 2.9, 3.0);
        let mut hero = Hero::new();
        hero.weights = [1., 0., 0., 0.];
        hero.teleport_to(middle.0 + r, middle.1);
        let mut env = Environment::new();
        env.maybe_recenter(hero.x, hero.z);
        for tick in 0..60 * 16 {
            let (s, c) = (tick as f32 * STEP * speed / r).sin_cos();
            if tick < 60 * 12 {
                (hero.x, hero.z, hero.vx, hero.vz) = (middle.0 + r * c, middle.1 + r * s, -speed * s, speed * c);
            } else {
                (hero.x, hero.z, hero.vx, hero.vz) = (middle.0, middle.1 + 10.0, 0., 0.);
            }
            env.maybe_recenter(hero.x, hero.z);
            env.advance(STEP, &hero);
            let pool: Vec<f32> = env.waters.iter().map(|&(i, _)| env.cells[i as usize].height).collect();
            let mean = pool.iter().sum::<f32>() / pool.len() as f32;
            assert!(pool.len() > 200 && mean.abs() < 0.03, "after {tick} steps it stands {mean} m off its level");
            if tick == 60 * 16 - 1 {
                assert!(pool.iter().all(|h| h.abs() < 0.01), "it calms down once he has left");
            }
        }
    }
}
