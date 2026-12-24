//! The boulder of the West chute (#3).
//!
//! A lever log holds it at the mouth of a steep trough. Touching it does nothing; pulling the lever
//! rocks it loose. It then runs down the trough, drops off the ledge into the bramble court, smashes
//! the bramble (#36) in its way and rolls into the alcove behind, clear of every lane.
//!
//! The run follows one fixed line, so it always ends the same way, and a save only has to remember
//! whether it has happened.
use super::{
    scene::terrain,
    sim::Hero,
    world_spec::{
        valley_paths::{BOULDER_RUN, BOULDER_RUN_BRAMBLE},
        world_spec,
    },
};
use std::{f32::consts::TAU, sync::OnceLock};

pub const BOULDER_RADIUS: f32 = 1.15;
/// Half height while the stone lies on its flat side.
pub const BOULDER_FLAT: f32 = 0.88;
/// How long it rocks on the lever before it lets go.
const LOOSEN_SECS: f32 = 0.45;
/// Depth to which it beds into the turf.
const BEDDING: f32 = 0.06;
const GRAVITY: f32 = 18.0;
const TOP_SPEED: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoulderPhase {
    /// Held by the lever log.
    Held,
    /// Lever pulled: rocking for this many more seconds.
    Loosened(f32),
    Rolling,
    /// At rest in the alcove for good.
    Spent,
}

#[derive(Clone, Copy, Debug)]
pub struct ChuteBoulder {
    pub phase: BoulderPhase,
    /// Centre of the stone.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Heading and roll angle for drawing.
    pub heading: (f32, f32),
    pub roll: f32,
    pub speed: f32,
    /// Metres travelled along the run.
    travelled: f32,
    vy: f32,
    floor: f32,
    airborne: bool,
}

/// What happened to the boulder during one step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoulderEvents {
    pub released: bool,
    /// About to drop into the bramble court.
    pub nearing: bool,
    pub thud: bool,
    pub smashed_bramble: bool,
}

/// Length of the run, marks along it, and roll per metre.
struct RunLine {
    length: f32,
    /// Where the camera cuts ahead to the bramble court.
    nearing: f32,
    bramble: f32,
    turn: f32,
}

fn run_line() -> &'static RunLine {
    static LINE: OnceLock<RunLine> = OnceLock::new();
    LINE.get_or_init(|| {
        let upto = |n: usize| {
            BOULDER_RUN[..=n]
                .windows(2)
                .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
                .sum::<f32>()
        };
        let length = upto(BOULDER_RUN.len() - 1);
        // Whole turns only: it starts and ends lying on its flat side.
        let turns = (length / (TAU * 0.5 * (BOULDER_RADIUS + BOULDER_FLAT))).round();
        let bramble = upto(BOULDER_RUN_BRAMBLE) - BOULDER_RADIUS * 0.8;
        RunLine {
            length,
            nearing: bramble - 20.0,
            bramble,
            turn: turns * TAU / length,
        }
    })
}

/// Point on the run after `s` metres, with every corner rounded off.
fn run_point(s: f32) -> (f32, f32) {
    let length = run_line().length;
    let s = s.clamp(0.0, length);
    let on_line = |s: f32| {
        let mut left = s;
        for p in BOULDER_RUN.windows(2) {
            let (dx, dz) = (p[1].0 - p[0].0, p[1].1 - p[0].1);
            let len = dx.hypot(dz);
            if left <= len {
                return (p[0].0 + dx * left / len, p[0].1 + dz * left / len);
            }
            left -= len;
        }
        BOULDER_RUN[BOULDER_RUN.len() - 1]
    };
    let w = 1.6_f32.min(s).min(length - s);
    let (a, b, c) = (on_line(s - w), on_line(s), on_line(s + w));
    ((a.0 + 2.0 * b.0 + c.0) * 0.25, (a.1 + 2.0 * b.1 + c.1) * 0.25)
}

fn run_heading(s: f32) -> (f32, f32) {
    let length = run_line().length;
    let (a, b) = (run_point((s - 0.4).max(0.0)), run_point((s + 0.4).min(length)));
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dz).max(1e-4);
    (dx / d, dz / d)
}

/// Unit direction of the lever log, from its fulcrum to the downhill foot of the boulder it holds.
pub fn lever_heading() -> (f32, f32) {
    let (lx, lz) = world_spec().west_wedge_pos;
    let (bx, bz) = BOULDER_RUN[0];
    let (dx, dz) = (bx + 0.8 - lx, bz + 0.8 - lz);
    let d = dx.hypot(dz);
    (dx / d, dz / d)
}

/// The lever log as a row of upright posts `(x, z, radius)`.
pub fn lever_posts() -> [(f32, f32, f32); 6] {
    let (lx, lz) = world_spec().west_wedge_pos;
    let (hx, hz) = lever_heading();
    std::array::from_fn(|k| {
        let along = (k as f32 - 2.5) * 0.68;
        (lx + hx * along, lz + hz * along, 0.34)
    })
}

/// Height of the lever log above the ground at its fulcrum.
pub const LEVER_HEIGHT: f32 = 0.85;

impl ChuteBoulder {
    pub fn held() -> Self {
        Self::resting_at(0.0, BoulderPhase::Held)
    }

    pub fn spent() -> Self {
        Self::resting_at(run_line().length, BoulderPhase::Spent)
    }

    fn resting_at(s: f32, phase: BoulderPhase) -> Self {
        let mut b = Self {
            phase,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            heading: (1.0, 0.0),
            roll: 0.0,
            speed: 0.0,
            travelled: s,
            vy: 0.0,
            floor: 0.0,
            airborne: false,
        };
        b.place();
        b.y = b.floor;
        b
    }

    pub fn is_solid_rest(&self) -> bool {
        matches!(self.phase, BoulderPhase::Held | BoulderPhase::Spent)
    }

    /// The lever has been pulled.
    pub fn loosen(&mut self) {
        if self.phase == BoulderPhase::Held {
            self.phase = BoulderPhase::Loosened(LOOSEN_SECS);
        }
    }

    /// Follow `travelled`: position, heading, roll and the height at which the ground carries the stone.
    fn place(&mut self) {
        let (x, z) = run_point(self.travelled);
        self.heading = run_heading(self.travelled);
        (self.x, self.z) = (x, z);
        self.roll = self.travelled * run_line().turn;
        // A flattened stone rises and sinks as it tumbles; on uneven ground its highest contact counts.
        let (sin, cos) = self.roll.sin_cos();
        let half = (BOULDER_FLAT * cos).hypot(BOULDER_RADIUS * sin);
        self.floor = [-0.7_f32, -0.35, 0.0, 0.35, 0.7]
            .iter()
            .map(|&d| {
                let d = d * half;
                terrain(x + self.heading.0 * d, z + self.heading.1 * d) + (half * half - d * d).sqrt()
            })
            .fold(f32::MIN, f32::max)
            - BEDDING;
    }

    pub fn step(&mut self, dt: f32) -> BoulderEvents {
        let mut ev = BoulderEvents::default();
        match self.phase {
            BoulderPhase::Held | BoulderPhase::Spent => {}
            BoulderPhase::Loosened(left) => {
                self.roll = ((LOOSEN_SECS - left) * 26.0).sin() * 0.07;
                if left > dt {
                    self.phase = BoulderPhase::Loosened(left - dt);
                } else {
                    self.phase = BoulderPhase::Rolling;
                    self.speed = 1.2;
                    ev.released = true;
                }
            }
            BoulderPhase::Rolling => {
                let line = run_line();
                let before = self.travelled;
                if !self.airborne {
                    let (hx, hz) = self.heading;
                    let fall =
                        terrain(self.x - hx * 0.8, self.z - hz * 0.8) - terrain(self.x + hx * 0.8, self.z + hz * 0.8);
                    let grade = (fall / 1.6).clamp(-0.5, 0.5);
                    self.speed = (self.speed + (GRAVITY * 0.55 * grade - 0.6) * dt).clamp(1.2, TOP_SPEED);
                }
                // Brakes so that it stops exactly at the end of the run.
                self.speed = self.speed.min((9.0 * (line.length - before)).sqrt());
                self.travelled = (before + self.speed * dt).min(line.length);
                ev.nearing = before < line.nearing && self.travelled >= line.nearing;
                if before < line.bramble && self.travelled >= line.bramble {
                    self.speed *= 0.5;
                    ev.smashed_bramble = true;
                }

                let old_floor = self.floor;
                self.place();
                let ground_vy = (self.floor - old_floor) / dt.max(1e-4);
                let free_vy = self.vy - GRAVITY * dt;
                let free_y = self.y + self.vy * dt - 0.5 * GRAVITY * dt * dt;
                if free_y > self.floor + 1e-3 {
                    (self.y, self.vy, self.airborne) = (free_y, free_vy, true);
                } else {
                    let impact = ground_vy - free_vy;
                    self.y = self.floor;
                    self.vy = ground_vy;
                    if self.airborne && impact > 2.0 {
                        self.vy += impact * 0.22;
                        ev.thud = impact > 4.0;
                    } else {
                        self.airborne = false;
                    }
                }
                if line.length - self.travelled < 0.03 {
                    *self = Self::spent();
                }
            }
        }
        ev
    }

    /// Height of the flat top, for standing on the stone while it rests.
    pub fn standing_top(&self, x: f32, z: f32) -> Option<f32> {
        (self.is_solid_rest() && (x - self.x).hypot(z - self.z) < 0.85).then_some(self.y + BOULDER_FLAT * 0.94)
    }

    /// Keep Hero out of the stone. A rolling boulder shoves Hero aside, off its line, unharmed.
    /// Returns `true` when it has just bowled Hero aside.
    pub fn shove(&self, hero: &mut Hero, sole: f32) -> bool {
        let (dx, dz) = (hero.x - self.x, hero.z - self.z);
        let d = dx.hypot(dz);
        let min_d = BOULDER_RADIUS * 0.94 + hero.radius();
        if d >= min_d || sole > self.y + BOULDER_FLAT * 0.72 {
            return false;
        }
        let (nx, nz) = if self.phase == BoulderPhase::Rolling {
            let (hx, hz) = self.heading;
            let side = if dx * -hz + dz * hx >= 0.0 { 1.0 } else { -1.0 };
            (-hz * side, hx * side)
        } else if d > 1e-3 {
            (dx / d, dz / d)
        } else {
            (0.0, 1.0)
        };
        if self.phase == BoulderPhase::Rolling {
            hero.x += nx * (min_d - d).max(0.05);
            hero.z += nz * (min_d - d).max(0.05);
            (hero.vx, hero.vz) = (nx * 4.2, nz * 4.2);
            if hero.vy < 1.0 {
                hero.bump_rebound(4.4);
                return true;
            }
            return false;
        }
        hero.x = self.x + nx * min_d;
        hero.z = self.z + nz * min_d;
        let vn = hero.vx * nx + hero.vz * nz;
        if vn < 0.0 {
            hero.vx -= vn * nx;
            hero.vz -= vn * nz;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_put_until_loosened_then_runs_the_chute_through_the_bramble() {
        let ws = world_spec();
        let mut b = ChuteBoulder::held();
        for _ in 0..600 {
            assert_eq!(b.step(1. / 60.), BoulderEvents::default());
        }
        assert_eq!((b.x, b.z), ws.west_boulder_start, "a held boulder never creeps");

        b.loosen();
        let (mut released, mut smashed, mut thuds, mut secs) = (0, 0, 0, 0.0_f32);
        let mut last = (b.x, b.y, b.z);
        while b.phase != BoulderPhase::Spent {
            let ev = b.step(1. / 60.);
            secs += 1. / 60.;
            released += ev.released as u32;
            thuds += ev.thud as u32;
            if ev.smashed_bramble {
                smashed += 1;
                let d = (b.x - ws.west_bramble_pos.0).hypot(b.z - ws.west_bramble_pos.1);
                assert!(d < BOULDER_RADIUS + 0.4, "bramble breaks on contact, not {d:.1} m away");
            }
            let hop = (b.x - last.0).hypot(b.z - last.2);
            assert!(
                hop <= TOP_SPEED / 60. + 0.02,
                "no jump along the run: {hop:.2} m in one frame"
            );
            assert!(
                (b.y - last.1).abs() < 0.35,
                "no jump in height: {:.2} m in one frame",
                b.y - last.1
            );
            let above = b.y - terrain(b.x, b.z);
            assert!(
                above > BOULDER_FLAT * 0.6,
                "sinks into the ground at {:?}: {above:.2}",
                (b.x, b.z)
            );
            assert!(above < 4.2, "flies away at {:?}: {above:.2}", (b.x, b.z));
            last = (b.x, b.y, b.z);
            assert!(secs < 14.0, "the run takes too long");
        }
        assert_eq!((released, smashed), (1, 1));
        assert!(thuds >= 1, "drops off the ledge with a thud");
        assert!(secs > 5.0, "the run is long enough to watch: {secs:.1} s");
        assert!((b.x - ws.west_boulder_target.0).hypot(b.z - ws.west_boulder_target.1) < 0.01);

        // At rest it blocks no lane, not even the one it has just opened.
        let room = ws.playable_corridor_clearance(b.x, b.z, 0xff);
        assert!(room > BOULDER_RADIUS, "rests on a lane: {room:.2}");
    }

    #[test]
    fn hero_cannot_enter_a_held_boulder_and_is_bowled_aside_by_a_rolling_one() {
        let mut b = ChuteBoulder::held();
        let mut hero = Hero::new();
        hero.teleport_to(b.x + 0.4, b.z);
        let sole = hero.floor();
        b.shove(&mut hero, sole);
        assert!((hero.x - b.x).hypot(hero.z - b.z) >= BOULDER_RADIUS * 0.94 + hero.radius() - 0.01);
        assert_eq!(b.phase, BoulderPhase::Held, "touching it does not set it off");

        b.loosen();
        while b.phase != BoulderPhase::Rolling || b.speed < 6.0 {
            b.step(1. / 60.);
        }
        hero.teleport_to(b.x + b.heading.0 * 1.2, b.z + b.heading.1 * 1.2);
        let sole = hero.floor();
        assert!(b.shove(&mut hero, sole));
        let along = hero.vx * b.heading.0 + hero.vz * b.heading.1;
        assert!(
            along.abs() < 0.1 && hero.vx.hypot(hero.vz) > 3.0,
            "thrown sideways, not carried along"
        );
    }
}
