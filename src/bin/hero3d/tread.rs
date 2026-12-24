//! Grass underfoot: a fine grid of damped springs that travels with Hero. Whatever moves through the grass
//! parts it at once and presses down what it stands on; the moment it is gone the blades spring back, swing
//! over once and are still. Nobody leaves a track. `meadow.vert` leans and shortens every blade by it.
use super::{gpu::half, scene::smooth, sim::Hero};

/// Cells along one side of the grid. It wraps around: a cell stands for every spot of the world that lies a
/// whole number of grids away, and only the one nearest to Hero counts.
pub const SIDE: usize = 64;
/// Side of one cell in metres.
pub const CELL: f32 = 0.25;

/// Swing of a blade that is let go: upright again after 0.15 s, then a fifth of the way over.
const SPRING: f32 = 12.5;
const DAMPING: f32 = 0.45;
/// Seconds in which blades give way to a body, and in which trodden ones rise again.
const GIVE: f32 = 0.030;
const RISE: f32 = 0.085;
/// Seconds in which a flash of light fades from the grass.
const FADE: f32 = 0.10;
/// How far around its middle a body parts the grass, in radii.
const REACH: f32 = 1.95;
/// A shock runs outwards this fast, in m/s, and takes hold of the grass this far around its front.
const SHOCK_SPEED: f32 = 6.5;
const SHOCK_DEPTH: f32 = 0.45;
/// Weaker leans than this are the end of a swing.
const STILL: f32 = 0.002;

/// Something that moves through the grass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    /// How far its underside is above the ground.
    pub height: f32,
    pub vx: f32,
    pub vz: f32,
}

/// A ring that runs through the grass from where something landed or burst.
#[derive(Clone, Copy, Debug)]
struct Shock {
    x: f32,
    z: f32,
    age: f32,
    force: f32,
    /// How far it gets.
    reach: f32,
    /// How brightly it lights up the blades around its origin.
    flash: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Blades {
    /// Lean of the tips, as a tangent, and how fast it changes.
    lean: [f32; 2],
    rate: [f32; 2],
    /// `0` = standing, `1` = trodden down.
    press: f32,
    flash: f32,
}

pub struct Tread {
    cells: Vec<Blades>,
    /// The rows of cells in which something may be going on
    awake: [bool; SIDE],
    /// The cell Hero is in.
    centre: (i32, i32),
    shocks: Vec<Shock>,
    /// Lean, press and flash of every cell as half floats.
    pub texels: Vec<[u16; 4]>,
    impact: f32,
    turn: f32,
    vy: f32,
}

fn slot(i: i32, j: i32) -> usize {
    j.rem_euclid(SIDE as i32) as usize * SIDE + i.rem_euclid(SIDE as i32) as usize
}

fn cell_at(v: f32) -> i32 {
    (v / CELL).round() as i32
}

impl Tread {
    pub fn new() -> Self {
        Self {
            cells: vec![Blades::default(); SIDE * SIDE],
            awake: [false; SIDE],
            centre: (0, 0),
            shocks: Vec::new(),
            texels: vec![[0; 4]; SIDE * SIDE],
            impact: 0.0,
            turn: 0.0,
            vy: 0.0,
        }
    }

    /// Something burst at `(x, z)`: the grass up to `reach` metres away is swept outwards.
    pub fn shock(&mut self, x: f32, z: f32, force: f32, reach: f32, flash: f32) {
        self.shocks.push(Shock { x, z, age: 0.0, force, reach, flash });
    }

    /// One step of `dt` seconds.
    pub fn tick(&mut self, dt: f32, hero: &Hero, others: &[Body]) {
        self.follow(hero.x, hero.z);
        self.swing(dt);
        let hero_body = Body { x: hero.x, z: hero.z, radius: hero.radius(), height: hero.height, vx: hero.vx, vz: hero.vz };
        self.feel(hero);
        for body in std::iter::once(&hero_body).chain(others) {
            self.part(dt, body);
        }
        self.blow(dt, hero);
        for mut shock in std::mem::take(&mut self.shocks) {
            self.run(dt, &shock);
            shock.age += dt;
            if shock.age * SHOCK_SPEED < shock.reach {
                self.shocks.push(shock);
            }
        }
        for ((cells, texels), awake) in self.cells.chunks(SIDE).zip(self.texels.chunks_mut(SIDE)).zip(&mut self.awake) {
            if !*awake {
                continue;
            }
            *awake = false;
            for (cell, texel) in cells.iter().zip(texels) {
                let still = *cell == Blades::default();
                *texel = if still { [0; 4] } else { [cell.lean[0], cell.lean[1], cell.press, cell.flash].map(half) };
                *awake |= !still;
            }
        }
    }

    /// Moves the grid along with Hero; cells that come to stand for new ground forget the old.
    fn follow(&mut self, x: f32, z: f32) {
        let new = (cell_at(x), cell_at(z));
        let old = std::mem::replace(&mut self.centre, new);
        let half = SIDE as i32 / 2;
        if (new.0 - old.0).abs() >= half || (new.1 - old.1).abs() >= half {
            self.cells.fill(Blades::default());
            return;
        }
        let entered = |old: i32, new: i32| if new > old { old + half..new + half } else { new - half..old - half };
        for i in entered(old.0, new.0) {
            for j in 0..SIDE as i32 {
                self.cells[slot(i, j)] = Blades::default();
            }
        }
        for j in entered(old.1, new.1) {
            for i in 0..SIDE as i32 {
                self.cells[slot(i, j)] = Blades::default();
            }
        }
    }

    fn swing(&mut self, dt: f32) {
        let (rise, fade) = ((-dt / RISE).exp(), (-dt / FADE).exp());
        let rows = self.cells.chunks_mut(SIDE).zip(&self.awake).filter(|(_, awake)| **awake);
        for cell in rows.flat_map(|(cells, _)| cells).filter(|c| **c != Blades::default()) {
            for (lean, rate) in cell.lean.iter_mut().zip(&mut cell.rate) {
                *rate -= (SPRING * SPRING * *lean + 2.0 * DAMPING * SPRING * *rate) * dt;
                *lean += *rate * dt;
            }
            cell.press *= rise;
            cell.flash *= fade;
            let still = cell.lean.iter().all(|v| v.abs() < STILL) && cell.rate.iter().all(|v| v.abs() < STILL * SPRING);
            if still && cell.press < 0.004 && cell.flash < 0.004 {
                *cell = Blades::default();
            }
        }
    }

    /// Visits the cells up to `reach` metres from `(x, z)`: the cell, the way out to it and its distance.
    fn around(&mut self, x: f32, z: f32, reach: f32, mut visit: impl FnMut(&mut Blades, [f32; 2], f32)) {
        let half = SIDE as i32 / 2;
        let span = |at: f32, centre: i32| {
            let (low, high) = (((at - reach) / CELL).ceil() as i32, ((at + reach) / CELL).floor() as i32);
            low.max(centre - half)..=high.min(centre + half - 1)
        };
        for j in span(z, self.centre.1) {
            self.awake[j.rem_euclid(SIDE as i32) as usize] = true;
            for i in span(x, self.centre.0) {
                let (dx, dz) = (i as f32 * CELL - x, j as f32 * CELL - z);
                let away = dx.hypot(dz);
                if away < reach {
                    let out = if away > 0.01 { [dx / away, dz / away] } else { [0.0; 2] };
                    visit(&mut self.cells[slot(i, j)], out, away);
                }
            }
        }
    }

    /// The blades around a body bend out of its way and stay bent as long as it is there.
    fn part(&mut self, dt: f32, body: &Body) {
        let low = 1.0 - smooth(0.02, 0.45, body.height);
        if low <= 0.0 {
            return;
        }
        let speed = body.vx.hypot(body.vz);
        let run = (speed / 2.6).min(1.0);
        let heading = if speed > 0.05 { [body.vx / speed, body.vz / speed] } else { [0.0; 2] };
        let radius = body.radius;
        let settle = 1.0 - (-dt / GIVE).exp();
        self.around(body.x, body.z, radius * REACH, |cell, out, away| {
            let near = 1.0 - away / (radius * REACH);
            // Whatever has just been passed rises behind the body instead of being pushed back again.
            let passed = run * -(out[0] * heading[0] + out[1] * heading[1]).min(0.0);
            let push = 1.5 * near.powf(1.2) * low * (1.0 - 0.80 * passed);
            let hold = settle * (1.0 - 0.85 * passed);
            bend(cell, out, push, hold);
            // The movement carries the grass along.
            bend(cell, heading, 0.45 * run * near * low, settle);
            let press = (1.0 - smooth(0.30 * radius, 0.95 * radius, away)) * low;
            cell.press += (press - cell.press).max(0.0) * settle;
        });
    }

    /// Hovering as wind, Hero blows the grass apart below him.
    fn blow(&mut self, dt: f32, hero: &Hero) {
        const WIDTH: f32 = 1.9;
        let force = hero.weights[1] * (1.0 - smooth(0.2, 2.6, hero.height));
        if force < 0.02 {
            return;
        }
        let gusty = 0.75 + 0.25 * (hero.time * 11.0).sin();
        self.around(hero.x, hero.z, WIDTH, |cell, out, away| {
            let near = 1.0 - away / WIDTH;
            for (rate, out) in cell.rate.iter_mut().zip(out) {
                *rate += out * near * force * gusty * 95.0 * dt;
            }
        });
    }

    fn run(&mut self, dt: f32, shock: &Shock) {
        let front = shock.age * SHOCK_SPEED;
        let fade = 1.0 - front / shock.reach;
        self.around(shock.x, shock.z, front + SHOCK_DEPTH, |cell, out, away| {
            let grip = 1.0 - ((away - front) / SHOCK_DEPTH).powi(2);
            if grip > 0.0 {
                for (rate, out) in cell.rate.iter_mut().zip(out) {
                    *rate += out * grip * fade * shock.force * 260.0 * dt;
                }
            }
        });
        if shock.flash > 0.0 && shock.age < 0.05 {
            self.around(shock.x, shock.z, 2.2, |cell, _, away| {
                cell.flash = cell.flash.max(shock.flash * (1.0 - smooth(0.3, 2.2, away)));
            });
        }
    }

    /// Hero lands, leaps, rebounds or changes form: a shock runs through the grass around him.
    fn feel(&mut self, hero: &Hero) {
        let changed = hero.turn > self.turn + 0.3;
        let hit = hero.impact > self.impact + 0.3;
        let leapt = hero.vy > 3.5 && self.vy < 2.0;
        if hero.height < 0.6 && (changed || hit) {
            let flash = if changed || hero.hitstop > 0.0 { 0.9 } else { 0.0 };
            self.shock(hero.x, hero.z, 0.55 + 0.35 * hero.impact.min(1.0), 1.9, flash);
        } else if leapt && hero.height < 0.3 {
            self.shock(hero.x, hero.z, 0.38, 1.2, 0.0);
        }
        (self.impact, self.turn, self.vy) = (hero.impact, hero.turn, hero.vy);
    }

    /// Whether any grass between the corners `low` and `high` is not still.
    pub fn stirs(&self, low: [f32; 2], high: [f32; 2]) -> bool {
        let half = SIDE as i32 / 2;
        let span = |low: f32, high: f32, centre: i32| cell_at(low).max(centre - half)..=cell_at(high).min(centre + half - 1);
        let across = span(low[0], high[0], self.centre.0);
        span(low[1], high[1], self.centre.1).any(|j| across.clone().any(|i| self.cells[slot(i, j)] != Blades::default()))
    }

    /// Lean, press and flash of the blades next to `(x, z)`.
    #[cfg(test)]
    fn blades(&self, x: f32, z: f32) -> Blades {
        self.cells[slot(cell_at(x), cell_at(z))]
    }
}

/// Bends blades towards `way` until they lean at least `least` that way; they are never pulled upright.
fn bend(cell: &mut Blades, way: [f32; 2], least: f32, hold: f32) {
    let lean = cell.lean[0] * way[0] + cell.lean[1] * way[1];
    if lean >= least {
        return;
    }
    let back = (cell.rate[0] * way[0] + cell.rate[1] * way[1]).min(0.0) * hold;
    for (k, way) in way.into_iter().enumerate() {
        cell.lean[k] += way * (least - lean) * hold;
        cell.rate[k] -= way * back;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn hero_at(x: f32, z: f32) -> Hero {
        let mut hero = Hero::new();
        (hero.x, hero.z) = (x, z);
        hero
    }

    fn size(b: Blades) -> f32 {
        b.lean[0].hypot(b.lean[1])
    }

    /// Runs Hero from `(3, -2)` in a straight line and returns where he ends.
    fn run(tread: &mut Tread, secs: f32, (vx, vz): (f32, f32)) -> Hero {
        let mut hero = hero_at(3.0, -2.0);
        (hero.vx, hero.vz) = (vx, vz);
        for _ in 0..(secs / DT) as usize {
            (hero.x, hero.z) = (hero.x + vx * DT, hero.z + vz * DT);
            tread.tick(DT, &hero, &[]);
        }
        hero
    }

    #[test]
    fn grass_parts_around_hero_at_once_and_only_around_him() {
        let mut tread = Tread::new();
        let hero = hero_at(3.0, -2.0);
        for _ in 0..6 {
            tread.tick(DT, &hero, &[]);
        }
        for (dx, dz) in [(0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5)] {
            let b = tread.blades(3.0 + dx, -2.0 + dz);
            assert!((b.lean[0] * dx + b.lean[1] * dz) / 0.5 > 0.15, "({dx}, {dz}) leans {:?} after 0.1 s", b.lean);
        }
        assert!(size(tread.blades(3.25, -2.0)) > size(tread.blades(3.5, -2.0)));
        assert!(tread.blades(3.0, -2.0).press > 0.7 && tread.blades(3.5, -2.0).press < 0.1);
        assert_eq!(tread.blades(4.0, -2.0), Blades::default());
        assert!(tread.stirs([2.0, -4.0], [6.0, 0.0]) && tread.stirs([3.2, -2.1], [3.3, -1.9]));
        assert!(!tread.stirs([4.0, -4.0], [8.0, 0.0]) && !tread.stirs([19.0, -4.0], [23.0, 0.0]), "nothing moves there");
    }

    #[test]
    fn grass_springs_back_swings_over_once_and_is_still() {
        let mut tread = Tread::new();
        let mut hero = hero_at(3.0, -2.0);
        for _ in 0..30 {
            tread.tick(DT, &hero, &[]);
        }
        let bent = tread.blades(3.25, -2.0).lean[0];
        hero.height = 3.0;
        let lean: Vec<f32> = (0..90)
            .map(|_| {
                tread.tick(DT, &hero, &[]);
                tread.blades(3.25, -2.0).lean[0]
            })
            .collect();
        let upright = lean.iter().position(|&v| v < 0.05 * bent).unwrap() as f32 * DT;
        assert!((0.10..0.20).contains(&upright), "upright after {upright:.2} s");
        let over = -lean.iter().copied().fold(0.0, f32::min) / bent;
        assert!((0.10..0.30).contains(&over), "swings over by {over:.2}");
        assert!(lean[48..].iter().all(|v| v.abs() < 0.04 * bent), "still swinging after 0.8 s");
        assert_eq!(tread.blades(3.25, -2.0), Blades::default());
    }

    #[test]
    fn a_run_leaves_no_track() {
        for heading in [(4.0, 0.0), (-2.4, 3.2), (0.0, -4.0)] {
            let mut tread = Tread::new();
            let hero = run(&mut tread, 2.0, heading);
            let mut wake = 0.0_f32;
            for (j, i) in (-31..32).flat_map(|j| (-31..32).map(move |i| (j, i))) {
                let (x, z) = ((cell_at(hero.x) + i) as f32 * CELL, (cell_at(hero.z) + j) as f32 * CELL);
                let (b, away) = (tread.blades(x, z), (x - hero.x).hypot(z - hero.z));
                if away > 1.6 {
                    assert!(size(b) < 0.30 && b.press < 0.05, "{b:?} still {away:.1} m behind a run {heading:?}");
                } else {
                    wake = wake.max(size(b));
                }
                assert!(away < 4.0 || size(b) < 0.03, "{b:?} still {away:.1} m behind a run {heading:?}");
            }
            assert!(wake > 0.8, "grass hardly parts for a run: {wake:.2}");
        }
    }

    #[test]
    fn blades_never_carry_over_to_new_ground() {
        let mut tread = Tread::new();
        let hero = run(&mut tread, 12.0, (3.0, 2.0));
        let awake = tread.cells.iter().filter(|c| **c != Blades::default()).count();
        assert!(awake < 220, "{awake} cells move around one Hero");
        // Far away at once, as by fast travel
        tread.tick(DT, &hero_at(hero.x + 100.0, hero.z), &[]);
        for i in 8..31 {
            assert_eq!(tread.blades(hero.x + 100.0 + i as f32 * CELL, hero.z), Blades::default());
        }
    }

    #[test]
    fn a_landing_sends_a_ring_through_the_grass() {
        let mut tread = Tread::new();
        let mut hero = hero_at(0.0, 0.0);
        (hero.height, hero.vy) = (0.5, -5.0);
        tread.tick(DT, &hero, &[]);
        (hero.height, hero.vy, hero.impact) = (0.0, 0.0, 1.0);
        let mut peak = [(0.0_f32, 0); 2];
        for k in 0..60 {
            tread.tick(DT, &hero, &[]);
            hero.impact = (hero.impact - 5.0 * DT).max(0.0);
            for (peak, x) in peak.iter_mut().zip([1.0, 1.5]) {
                let lean = tread.blades(x, 0.0).lean[0];
                if lean > peak.0 {
                    *peak = (lean, k);
                }
            }
        }
        let [near, far] = peak;
        assert!(near.0 > 0.25 && near.0 > far.0 && far.0 > 0.05, "{peak:?}");
        assert!(near.1 < far.1 && near.1 < 24, "the ring runs outwards: {peak:?}");
        assert_eq!(tread.blades(2.5, 0.0), Blades::default());
    }

    #[test]
    fn a_change_of_form_lights_up_the_grass_for_a_moment() {
        let mut tread = Tread::new();
        let mut hero = hero_at(0.0, 0.0);
        tread.tick(DT, &hero, &[]);
        hero.turn = 1.0;
        tread.tick(DT, &hero, &[]);
        assert!(tread.blades(0.5, 0.5).flash > 0.5);
        for _ in 0..20 {
            tread.tick(DT, &hero, &[]);
        }
        assert!(tread.blades(0.5, 0.5).flash < 0.08);
    }
}
