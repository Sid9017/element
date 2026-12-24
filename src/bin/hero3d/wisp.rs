//! The hide-and-seek water wisp of the silvergrass lanes (#7).
//!
//! It crouches at a bend, low as a puddle. Every three seconds it pops up, wiggles and giggles, which
//! gives its place away. When Hero comes close it bolts along the lane to the next bend, faster than
//! Hero runs, and catches its breath there. Cutting through a side lane or diving at it with a jump
//! wins it back. Three tags, one per lane loop, and it gives itself up.
use super::{
    scene::terrain,
    world_spec::valley_paths::{chase_waypoints, CHASE_LOOPS, CHASE_START},
};
use std::f32::consts::PI;

/// Seconds between two peeks.
pub const PEEK_EVERY: f32 = 3.0;
/// How long it stays up when it peeks.
const PEEK_SECS: f32 = 0.95;
/// Hero closer than this startles it.
const NOTICE: f32 = 4.6;
const RUN_SPEED: f32 = 4.65;
/// Rest at a bend before it can bolt again; shorter on every loop.
const BREATHER: [f32; 3] = [0.95, 0.75, 0.6];
const HOP_LEN: f32 = 1.35;
const HOP_HEIGHT: f32 = 0.52;
const TAG_REACH: f32 = 1.65;
/// A dive with Hero off the ground reaches further.
const DIVE_REACH: f32 = 2.4;
/// Hero farther away than this cannot hear the giggle.
const EARSHOT: f32 = 26.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WispEvents {
    pub giggled: bool,
    pub bolted: bool,
    pub tagged: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Wisp {
    /// Tags so far; at 3 it waits on its perch.
    pub stage: u8,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    /// `0` = crouched like a puddle, `1` = standing up.
    pub up: f32,
    pub running: bool,
    bend: usize,
    breather: f32,
    peek_clock: f32,
    hop: f32,
}

impl Wisp {
    pub fn at_stage(stage: u8) -> Self {
        let (x, z) = chase_waypoints()[stage.min(3) as usize];
        Self {
            stage: stage.min(3),
            x,
            y: terrain(x, z),
            z,
            yaw: 0.0,
            up: if stage >= 3 { 1.0 } else { 0.0 },
            running: false,
            bend: CHASE_START,
            breather: 0.0,
            peek_clock: 0.0,
            hop: 0.0,
        }
    }

    pub fn is_caught(&self) -> bool {
        self.stage >= 3
    }

    /// `hero` is `(x, sole height, z)`; `can_tag` is false for a moment after each tag.
    pub fn step(&mut self, dt: f32, hero: (f32, f32, f32), airborne: bool, can_tag: bool) -> WispEvents {
        let mut ev = WispEvents::default();
        if self.is_caught() {
            return ev;
        }
        let bends = CHASE_LOOPS[self.stage as usize];
        let (dx, dz) = (hero.0 - self.x, hero.2 - self.z);
        let dist = dx.hypot(dz);
        let level = (hero.1 - self.y).abs() < 2.4;

        if can_tag && level && dist < if airborne { DIVE_REACH } else { TAG_REACH } {
            ev.tagged = true;
            *self = Self::at_stage(self.stage + 1);
            return ev;
        }

        if self.running {
            let (tx, tz) = bends[self.bend];
            let (gx, gz) = (tx - self.x, tz - self.z);
            let left = gx.hypot(gz);
            let step = (RUN_SPEED * dt).min(left);
            if left > 1e-3 {
                self.x += gx / left * step;
                self.z += gz / left * step;
                self.yaw = gz.atan2(gx);
            }
            self.hop += step / HOP_LEN * PI;
            self.up = (self.up + dt * 8.0).min(1.0);
            if left - step < 0.02 {
                self.running = false;
                self.breather = BREATHER[self.stage as usize];
                // Looks back over its shoulder as soon as it has arrived.
                self.peek_clock = PEEK_EVERY - PEEK_SECS;
            }
        } else {
            self.breather = (self.breather - dt).max(0.0);
            self.yaw = dz.atan2(dx);
            let was_up = self.peek_clock >= PEEK_EVERY - PEEK_SECS;
            self.peek_clock += dt;
            if self.peek_clock >= PEEK_EVERY {
                self.peek_clock -= PEEK_EVERY;
            }
            let peeking = self.peek_clock >= PEEK_EVERY - PEEK_SECS;
            if peeking && !was_up && dist < EARSHOT {
                ev.giggled = true;
            }
            let goal = if peeking { 1.0 } else { 0.0 };
            self.up += (goal - self.up) * (1.0 - (-14.0 * dt).exp());
            self.hop = 0.0;
            if self.breather <= 0.0 && level && dist < NOTICE {
                self.bend = self.way_out(bends, (dx, dz));
                self.running = true;
                self.peek_clock = 0.0;
                ev.bolted = true;
            }
        }
        self.y = terrain(self.x, self.z) + self.hop.sin().abs() * HOP_HEIGHT;
        ev
    }

    /// Whichever neighbouring bend leads away from Hero.
    fn way_out(&self, bends: &[(f32, f32)], to_hero: (f32, f32)) -> usize {
        let n = bends.len();
        let towards_hero = |i: usize| {
            let (x, z) = (bends[i].0 - self.x, bends[i].1 - self.z);
            (x * to_hero.0 + z * to_hero.1) / x.hypot(z).max(1e-3)
        };
        let (ahead, behind) = ((self.bend + 1) % n, (self.bend + n - 1) % n);
        if towards_hero(ahead) <= towards_hero(behind) {
            ahead
        } else {
            behind
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_spec::world_spec;

    const DT: f32 = 1. / 60.;
    const HERO_SPEED: f32 = 3.95;

    #[test]
    fn hides_and_peeks_every_three_seconds_while_hero_is_far() {
        let mut w = Wisp::at_stage(0);
        let start = (w.x, w.z);
        let hero = (w.x + 14.0, w.y, w.z);
        let mut giggles = Vec::new();
        let (mut low, mut high) = (1.0_f32, 0.0_f32);
        for i in 0..(12.0 / DT) as usize {
            let ev = w.step(DT, hero, false, true);
            assert!(!ev.bolted && !ev.tagged);
            if ev.giggled {
                giggles.push(i as f32 * DT);
            }
            low = low.min(w.up);
            high = high.max(w.up);
        }
        assert_eq!((w.x, w.z), start, "waits at its bend");
        assert_eq!(giggles.len(), 4, "{giggles:?}");
        assert!(
            giggles.windows(2).all(|g| (g[1] - g[0] - PEEK_EVERY).abs() < 0.05),
            "{giggles:?}"
        );
        assert!(low < 0.05 && high > 0.95, "crouches and stands up: {low:.2}..{high:.2}");
        assert!(
            (0..400).all(|_| !w.step(DT, (w.x + 60.0, w.y, w.z), false, true).giggled),
            "silent out of earshot"
        );
    }

    /// Run after the wisp along its own loop, the shorter way round, without cutting any corner.
    fn chase(stage: u8, airborne: bool) -> (f32, u32) {
        let bends = CHASE_LOOPS[stage as usize];
        let len: Vec<f32> = (0..bends.len())
            .map(|i| {
                let (a, b) = (bends[i], bends[(i + 1) % bends.len()]);
                (b.0 - a.0).hypot(b.1 - a.1)
            })
            .collect();
        let around: f32 = len.iter().sum();
        let point = |s: f32| {
            let mut s = s.rem_euclid(around);
            for i in 0..bends.len() {
                if s <= len[i] {
                    let (a, b) = (bends[i], bends[(i + 1) % bends.len()]);
                    return (a.0 + (b.0 - a.0) * s / len[i], a.1 + (b.1 - a.1) * s / len[i]);
                }
                s -= len[i];
            }
            bends[0]
        };
        let mut w = Wisp::at_stage(stage);
        // Start two bends away.
        let mut s: f32 = len[..CHASE_START].iter().sum::<f32>() + around * 0.5;
        let (mut secs, mut bolts) = (0.0, 0);
        loop {
            let near = |s: f32| (point(s).0 - w.x).hypot(point(s).1 - w.z);
            let (fwd, back) = (
                (1..200).find(|k| near(s + *k as f32 * 0.25) < 0.4),
                (1..200).find(|k| near(s - *k as f32 * 0.25) < 0.4),
            );
            let ahead = fwd.unwrap_or(999) <= back.unwrap_or(999);
            s += if ahead { HERO_SPEED * DT } else { -HERO_SPEED * DT };
            let (hx, hz) = point(s);
            let ev = w.step(DT, (hx, terrain(hx, hz), hz), airborne, true);
            bolts += ev.bolted as u32;
            secs += DT;
            if ev.tagged || secs > 60.0 {
                return (secs, bolts);
            }
        }
    }

    #[test]
    fn slips_away_at_first_but_a_steady_chase_always_catches_it() {
        let runs: Vec<(f32, u32)> = (0..3).map(|stage| chase(stage, false)).collect();
        for (stage, &(secs, bolts)) in runs.iter().enumerate() {
            assert!(
                bolts >= 2,
                "loop {stage}: walking up to it is not enough, it bolted {bolts} times"
            );
            assert!(secs < 30.0, "loop {stage}: caught after {secs:.1} s");
        }
        assert!(
            runs[2].1 >= runs[0].1,
            "the last loop is at least as long a chase: {runs:?}"
        );
        // A dive catches it no later than running.
        for stage in 0..3 {
            assert!(chase(stage, true).0 <= runs[stage as usize].0 + 0.01);
        }
    }

    #[test]
    fn keeps_to_the_lanes_on_every_loop() {
        let ws = world_spec();
        for bends in CHASE_LOOPS {
            for i in 0..bends.len() {
                let (a, b) = (bends[i], bends[(i + 1) % bends.len()]);
                for k in 0..=20 {
                    let u = k as f32 / 20.0;
                    let (x, z) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
                    let off = ws.playable_corridor_clearance(x, z, 0);
                    assert!(off < -0.6, "({x:.1}, {z:.1}) is not on an open lane: {off:.2}");
                }
            }
        }
        for (x, z) in chase_waypoints() {
            assert!(ws.playable_corridor_clearance(x, z, 0) < -0.6);
        }
    }
}
