//! Fixed-rate interactions in world space. Values are simulation state,
//! independent of camera position, framerate or whether a tile is visible.
use super::{
    input::ActionInput,
    scene::{scene, smooth, Rng, POST, WATER_LEVEL},
    sim::Hero,
    sound::Sfx,
};

pub const N: usize = 240;
pub const DX: f32 = 0.1;
const CELLS: usize = N * N;
const STEP: f32 = 1. / 60.;
const ORIGIN: f32 = -(N as f32) * DX * 0.5;

#[derive(Default, Clone, Copy)]
struct Site {
    water: bool,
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
    gust_timer: f32,
    elapsed: f32,
    wet_feet: f32,
    // Two RGBA planes convey the solved state to the GPU, including actual
    // surface displacement in metres. No image assets or baked wave cycles.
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
                let water = h < WATER_LEVEL;
                let (u, v) = map.gate.local(x, z);
                let post = (u.abs() - POST).hypot(v) < 0.25;
                let lamp = map.lamps.iter().any(|lamp| (x - lamp.x).hypot(z - lamp.z) < 0.38);
                let slope = (map.terrain(x + DX, z) - ground).hypot(map.terrain(x, z + DX) - ground) / DX;
                let rim = (i % N).min(N - 1 - i % N).min(i / N).min(N - 1 - i / N) as f32;
                Site {
                    water,
                    fuel: !water && h <= ground + 0.02 && !post && !lamp && slope < 1.2,
                    shelter: if lamp || post {
                        0.12
                    } else {
                        1. - 0.68 * smooth(0.63, 2.7, slope)
                    },
                    damping: 0.988 - 0.25 * (1. - smooth(1., 12., rim)),
                }
            })
            .collect();
        let mut env = Self {
            sites,
            cells: vec![Cell::default(); CELLS],
            next: vec![Cell::default(); CELLS],
            rng: Rng(0x93affa13),
            gust_timer: 0.,
            elapsed: 0.,
            wet_feet: 0.,
            samples: vec![[0.; 4]; CELLS * 2],
        };
        for c in &mut env.cells {
            c.wind = [-1.25, 0.29];
            c.bend = [-0.25, 0.058];
        }
        for _ in 0..19 {
            env.gust();
        }
        env
    }

    pub fn wind(&self, x: f32, z: f32) -> [f32; 2] {
        self.cells[index(x, z)].wind
    }

    pub fn surface(&self, x: f32, z: f32) -> f32 {
        self.cells[index(x, z)].height
    }

    /// Both playback and live input exchange the same contact state. Split
    /// slow frames before sampling the moving body to avoid skipping a wake.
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

    // Gusts are local pressure impulses stretched across the prevailing flow.
    // They travel, turn and dissipate in the velocity field after injection.
    fn gust(&mut self) {
        let x = self.rng.range(-6., 11.);
        let z = self.rng.range(-9., 9.);
        let width = self.rng.range(0.82, 2.4);
        let strength = self.rng.range(1.2, 2.95);
        let turn = self.rng.range(-1.6, 1.6);
        for (i, c) in self.cells.iter_mut().enumerate() {
            let (px, pz) = position(i);
            let dv = (pz - z) * 0.28;
            let du = (px - x + dv * turn) / width;
            let weight = (1. - du * du - dv * dv).max(0.).powi(2);
            c.wind[0] -= strength * weight;
            c.wind[1] += (turn + du) * weight;
        }
    }

    fn tick(&mut self, hero: &Hero) {
        self.gust_timer -= STEP;
        if self.gust_timer <= 0. {
            self.gust();
            self.gust_timer = self.rng.range(0.14, 0.30);
        }
        let [water, air, fire, earth] = hero.weights;
        let wet = hero.wet();
        if wet {
            self.wet_feet = 1.;
        } else {
            self.wet_feet = (self.wet_feet - STEP * 1.4).max(0.);
        }
        let foot = hero.floor() + hero.height;
        let immersion = smooth(0., 0.044, WATER_LEVEL - foot);
        let proximity = 1. - smooth(0., 0.58, hero.height);
        let pace = hero.vx.hypot(hero.vz);
        let radius = hero.radius();
        let active = hero.height < 0.10;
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
                // Semi-Lagrangian advection. Sample the previous frame along
                // the reverse flow. The speed bound keeps the stencil local.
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
                for axis in 0..2 {
                    let advect = |p: usize| self.cells[p].wind[axis];
                    let from = (advect(i) * (1. - a) + advect(sx) * a) * (1. - b)
                        + (advect(sz) * (1. - a) + advect(sx + sz - i) * a) * b;
                    let ambient = [-1.13, 0.18][axis];
                    let velocity = (from + (ambient - from) * 0.009 + STEP * force[axis]) * site.shelter;
                    c.wind[axis] = velocity.clamp(-5., 5.);
                }

                if site.water {
                    // Damped 2D wave equation with zero normal flux at dry
                    // cells. c*dt/dx=0.40, below the 2D stability limit.
                    let difference = |q: usize| {
                        if self.sites[q].water {
                            self.cells[q].height - c.height
                        } else {
                            0.
                        }
                    };
                    let axial = difference(i - 1) + difference(i + 1) + difference(i - N) + difference(i + N);
                    let diagonals =
                        difference(i - N - 1) + difference(i - N + 1) + difference(i + N - 1) + difference(i + N + 1);
                    let laplacian = (4. * axial + diagonals) / 6.;
                    let pressure = immersion * (1. - smooth(0., radius + 0.09, d)) * (1. + earth * 0.55);
                    // Moving the submerged hull displaces water; keeping it
                    // still must not inject another impulse each frame.
                    let displaced = pressure - c.pressure;
                    c.pressure = pressure;
                    let wave_accel = 2.4_f32.powi(2) * laplacian / (DX * DX);
                    // A passing gust also perturbs the free surface.
                    let shear = (self.cells[i - 1].wind[0] - self.cells[i + 1].wind[0] + self.cells[i - N].wind[1]
                        - self.cells[i + N].wind[1])
                        * 0.055;
                    c.vertical = (c.vertical + STEP * (wave_accel + shear)) * site.damping;
                    c.height =
                        (c.height + STEP * c.vertical + displaced * (0.068 + hero.splash * 0.034)).clamp(-0.15, 0.15);
                    c.moisture = 1.;
                } else if site.fuel {
                    // Water suppresses ignition. Once the contact has passed,
                    // embers cool, then the new blades rise through the ash.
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
                    // Damped angular spring. Feet spread the stem away from
                    // contact; earth compresses it, airflow pushes the tips.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Form;

    #[test]
    fn entry_displaces_the_creek_then_reaches_a_remote_point() {
        let mut e = Environment::new();
        let mut h = Hero::new();
        h.x = -5.1;
        h.z = 1.;
        h.splash = 1.;
        assert!(h.wet());
        e.tick(&h);
        assert!(e.surface(h.x, h.z) > 0.05);
        assert!(e.surface(h.x - 1., h.z).abs() < 0.001);
        let mut peak: f32 = 0.;
        for _ in 0..38 {
            e.tick(&h);
            peak = peak.max(e.surface(h.x - 1., h.z).abs());
        }
        assert!(peak > 0.004, "wave amplitude {peak}");
        for (cell, site) in e.cells.iter().zip(&e.sites) {
            if !site.water {
                assert_eq!(cell.height, 0.);
            }
        }
    }

    #[test]
    fn walking_leaves_a_wake_and_does_not_burn_wet_grass() {
        let mut h = Hero::new();
        let mut e = Environment::new();
        let i = index(0., 0.);
        h.vx = 3.;
        h.weights[0] = 1.;
        for _ in 0..8 {
            e.tick(&h);
        }
        assert!(e.cells[i].moisture > 0.95);
        assert!(e.cells[i].wind[0] > 0.);
        h.weights = [0., 0., 1., 0.];
        h.vx = 0.;
        for _ in 0..12 {
            e.tick(&h);
        }
        assert_eq!(e.cells[i].charred, 0.);
        h.x = 2.;
        e.tick(&h);
        assert!(e.cells[i].pressed > 0.5);
        assert!(e.cells[i].rate[0].abs() > 0.001);
    }

    #[test]
    fn dry_grass_cools_then_recovers_and_immersion_extinguishes_fire() {
        let mut e = Environment::new();
        let mut h = Hero::new();
        let i = index(0., 0.);
        h.weights[2] = 1.;
        h.form = Form::Fire;
        for _ in 0..20 {
            e.tick(&h);
        }
        assert!(e.cells[i].charred > 0.95);
        h.x = -5.;
        h.z = 1.;
        e.step(STEP, &mut h, ActionInput::default(), |_| {});
        assert_eq!(h.form, Form::Ink);
        for _ in 0..82 {
            e.tick(&h);
        }
        assert!(e.cells[i].heat < 0.07 && e.cells[i].charred > 0.95);
        for _ in 0..475 {
            e.tick(&h);
        }
        assert_eq!(e.cells[i].charred, 0.);
        assert!(e.samples.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn pause_preserves_all_fields_and_reset_clears_them() {
        let mut h = Hero::new();
        let mut env = Environment::new();
        env.step(STEP, &mut h, ActionInput::default(), |_| {});
        let sample = env.samples.clone();
        env.step(
            STEP * 2.,
            &mut h,
            ActionInput {
                pause_pressed: true,
                ..Default::default()
            },
            |_| {},
        );
        assert_eq!(sample, env.samples);
        env.step(
            STEP,
            &mut h,
            ActionInput {
                restart_pressed: true,
                ..Default::default()
            },
            |_| {},
        );
        assert!(!h.paused && env.cells.iter().all(|c| c.height == 0. && c.charred == 0.));
    }
}
