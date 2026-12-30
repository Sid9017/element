//! Mechanism A: as water Hero swims up a waterfall. He changes lanes, rocks stand in his way, bamboo comes down after a
//! warning, and a shrimp he rams gives him its jet.
use super::world_spec_ch2::{gorge, How, P};
use std::{f32::consts::TAU, sync::OnceLock};

const RISE: f32 = 3.6;
const DASH: f32 = 5.8;
const JET: f32 = 7.2;
const JET_SECS: f32 = 1.8;
const ACROSS: f32 = 5.4;
const GRIP: f32 = 28.0;
/// White water shows so long before a log where it will come down.
pub const WARNING: f32 = 1.1;
const LOG_SPEED: f32 = 9.0;
/// A shrimp curls up so long before it spits, and does so again and again.
pub const CURLS: f32 = 0.9;
const SPITS: f32 = 3.6;
const SPIT_FALLS: f32 = 6.0;
/// The two whirls take turns so often.
const WHIRL: f32 = 2.6;
/// The last bit he leaps.
const LEAP: f32 = 0.55;

pub struct Face {
    pub foot: P,
    pub top: P,
    pub half: f32,
    /// Level, from the foot towards the wall.
    pub into: (f32, f32),
    /// `(across, up)`
    pub rocks: Vec<(f32, f32)>,
    /// Seconds from one log to the next.
    pub logs: f32,
    /// How high each of them darts to and fro.
    pub shrimps: Vec<f32>,
    /// A vine across part of the water: `(from, to, up)`.
    pub vines: Vec<(f32, f32, f32)>,
    /// Whirls that take turns: `(across, up)`.
    pub whirls: Vec<(f32, f32)>,
}

pub fn faces() -> &'static [Face] {
    static FACES: OnceLock<Vec<Face>> = OnceLock::new();
    FACES.get_or_init(|| {
        let falls = gorge().links.iter().enumerate().filter(|(_, l)| l.how == How::Falls);
        falls.enumerate().map(|(n, (_, l))| {
            let high = l.to.2 - l.from.2;
            let (dx, dz) = (l.to.0 - l.from.0, l.to.1 - l.from.1);
            let d = dx.hypot(dz);
            // The first one teaches: narrow, with nothing but logs.
            let half = [1.7, 3.4, 3.8, 2.8, 2.0][n];
            let rocks = if n == 0 { 0 } else { ((high - 6.0) / 4.2) as usize };
            Face {
                foot: l.from,
                top: l.to,
                half,
                into: (dx / d, dz / d),
                rocks: (0..rocks).map(|k| ([-0.55, 0.45, 0.0, 0.6, -0.3][k % 5] * half, 4.5 + 4.2 * k as f32)).collect(),
                logs: (high / LOG_SPEED + WARNING + 0.5).max(3.6),
                shrimps: [&[][..], &[8.6], &[6.4, 14.8], &[], &[]][n].to_vec(),
                vines: if n == 2 { vec![(-half, 0.3, 10.8)] } else { vec![] },
                whirls: if n == 2 { vec![(-2.1, 17.0), (2.1, 17.0)] } else { vec![] },
            }
        }).collect()
    })
}

impl Face {
    pub fn high(&self) -> f32 {
        self.top.2 - self.foot.2
    }

    pub fn along(&self) -> (f32, f32) {
        (-self.into.1, self.into.0)
    }

    pub fn place(&self, across: f32, up: f32) -> P {
        let (a, b) = self.along();
        (self.foot.0 + self.into.0 * 1.2 + a * across, self.foot.1 + self.into.1 * 1.2 + b * across, self.foot.2 + up)
    }

    /// Where the log is that comes down now, and how high; none yet while the water only turns white.
    pub fn log(&self, time: f32) -> (f32, Option<f32>) {
        let (turn, phase) = ((time / self.logs).floor() as i64, time.rem_euclid(self.logs));
        let lane = ((turn * 7 + 3).rem_euclid(5) - 2) as f32 * 0.5;
        (lane * (self.half - 0.6), (phase > WARNING).then(|| self.high() - LOG_SPEED * (phase - WARNING)))
    }

    /// Which whirl turns now.
    pub fn whirl(&self, time: f32) -> Option<(f32, f32)> {
        self.whirls.get((time / (0.5 * WHIRL)) as usize % 2).copied()
    }

    /// How far shrimp `k` is in its round; it spits at `CURLS`.
    pub fn curl(&self, k: usize, time: f32) -> f32 {
        (time + 1.3 * k as f32).rem_euclid(SPITS)
    }

    pub fn shrimp(&self, k: usize, time: f32) -> f32 {
        (self.half - 0.6) * (time * 1.1 + k as f32 * TAU * 0.37).sin()
    }
}

pub struct Climb {
    pub face: usize,
    pub up: f32,
    pub across: f32,
    drift: f32,
    knocked: f32,
    /// Nothing hits him again so soon.
    spared: f32,
    pub jet: f32,
    /// The shrimps he has rammed on this climb.
    pub rammed: Vec<usize>,
    /// Balls of water on their way down: `(across, up, pace across)`.
    pub spits: Vec<(f32, f32, f32)>,
}

#[derive(Debug, PartialEq)]
pub enum End {
    Climbing,
    Top,
    Foot,
}

impl Climb {
    /// Takes to the water if he pushes towards a waterfall at its foot.
    pub fn begin((x, z, y): P, (mx, mz): (f32, f32)) -> Option<Self> {
        faces().iter().enumerate().find_map(|(face, f)| {
            let (dx, dz) = (x - f.foot.0, z - f.foot.1);
            let (deep, across) = (dx * f.into.0 + dz * f.into.1, dx * f.along().0 + dz * f.along().1);
            let up = y - f.foot.2;
            let there = (-0.9..2.2).contains(&deep) && across.abs() < f.half && (-0.5..f.high() - 1.0).contains(&up);
            (there && mx * f.into.0 + mz * f.into.1 > 0.4).then(|| Self {
                face,
                up: up.max(0.3),
                across,
                drift: 0.0,
                knocked: 0.0,
                spared: 0.0,
                jet: 0.0,
                rammed: vec![],
                spits: vec![],
            })
        })
    }

    pub fn place(&self) -> P {
        faces()[self.face].place(self.across, self.up)
    }

    pub fn step(&mut self, dt: f32, time: f32, (mx, mz): (f32, f32), dash: bool) -> End {
        let f = &faces()[self.face];
        let (push, side) = (mx * f.into.0 + mz * f.into.1, mx * f.along().0 + mz * f.along().1);
        for t in [&mut self.knocked, &mut self.spared, &mut self.jet] {
            *t = (*t - dt).max(0.0);
        }
        let rise = if self.jet > 0.0 { JET } else if dash { DASH } else { RISE };
        let climb = match push {
            _ if self.knocked > 0.0 => -10.0,
            p if p > 0.15 => rise * p.min(1.0),
            p if p < -0.15 => 5.0 * p,
            _ => 0.0,
        };
        let goal = side.clamp(-1.0, 1.0) * ACROSS;
        self.drift += (goal - self.drift).clamp(-GRIP * dt, GRIP * dt);
        self.across = (self.across + self.drift * dt).clamp(0.35 - f.half, f.half - 0.35);
        let next = self.up + climb * dt;
        // A rock holds him from below; to the side he slips past.
        let held = f.rocks.iter().any(|&(x, h)| (self.across - x).abs() < 0.95 && next < h && next > h - 0.95);
        let tied = f.vines.iter().any(|&(a, b, h)| (a..b + 0.35).contains(&self.across) && next < h && next > h - 0.7);
        if !((held || tied) && climb > 0.0) {
            self.up = next;
        }
        if self.spared <= 0.0 {
            let (x, h) = f.log(time);
            if h.is_some_and(|h| (h - self.up).abs() < 0.7) && (x - self.across).abs() < 1.0 {
                self.hit(0.3);
            }
            if f.whirl(time).is_some_and(|(x, h)| (h - self.up).abs() < 0.8 && (x - self.across).abs() < 1.0) {
                self.hit(0.3);
            }
        }
        for (k, &h) in f.shrimps.iter().enumerate() {
            let t = f.curl(k, time);
            let above = h - self.up;
            if t >= CURLS && t < CURLS + dt && (1.5..8.0).contains(&above) && !self.rammed.contains(&k) {
                let x = f.shrimp(k, time);
                self.spits.push((x, h, (self.across - x) / (above / SPIT_FALLS)));
            }
        }
        for s in &mut self.spits {
            *s = (s.0 + s.2 * dt, s.1 - SPIT_FALLS * dt, s.2);
        }
        if self.spared <= 0.0 && self.spits.iter().any(|s| (s.1 - self.up).abs() < 0.55 && (s.0 - self.across).abs() < 0.7) {
            self.hit(0.15);
        }
        let up = self.up;
        self.spits.retain(|s| s.1 > (up - 4.0).max(0.0));
        for (k, &h) in f.shrimps.iter().enumerate() {
            if self.rammed.contains(&k) || (h - self.up).abs() > 0.8 || (f.shrimp(k, time) - self.across).abs() > 0.9 {
                continue;
            }
            if self.drift.abs() > 2.5 || self.jet > 0.0 {
                self.rammed.push(k);
                self.jet = JET_SECS;
                self.spared = 0.6;
            } else if self.spared <= 0.0 {
                self.hit(0.15);
            }
        }
        if self.up > f.high() - LEAP {
            End::Top
        } else if self.up < 0.0 {
            End::Foot
        } else {
            End::Climbing
        }
    }

    fn hit(&mut self, seconds: f32) {
        self.knocked = seconds;
        self.spared = seconds + 0.6;
    }

    /// The lane someone who looks ahead would take.
    pub fn best_lane(&self, time: f32) -> f32 {
        let f = &faces()[self.face];
        let cost = |x: f32| {
            let mut c = (x - self.across).abs() * 0.6;
            for &(rx, h) in &f.rocks {
                let ahead = h - self.up;
                if (0.0..5.0).contains(&ahead) && (rx - x).abs() < 1.2 {
                    c += 9.0 - ahead;
                }
            }
            if f.vines.iter().any(|&(a, b, h)| (0.0..5.0).contains(&(h - self.up)) && (a..b + 0.6).contains(&x)) {
                c += 12.0;
            }
            if f.whirls.iter().any(|&(wx, h)| (-0.5..3.5).contains(&(h - self.up)) && (wx - x).abs() < 1.2) {
                c += 10.0;
            }
            for s in &self.spits {
                let away = s.1 - self.up;
                if (0.0..5.0).contains(&away) && (s.0 + s.2 * away / (SPIT_FALLS + RISE) - x).abs() < 1.0 {
                    c += 8.0;
                }
            }
            let (lx, h) = f.log(time);
            if h.is_none_or(|h| h > self.up - 0.8) && (lx - x).abs() < 1.4 {
                c += 14.0;
            }
            c
        };
        let lanes = (0..=12).map(|k| (f.half - 0.4) * (k as f32 / 6.0 - 1.0));
        lanes.min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn climb(face: usize, fps: f32, dodge: bool) -> f32 {
        let f = &faces()[face];
        let mut c = Climb::begin(f.foot, f.into).expect("he stands at its foot");
        let mut time = 0.0;
        while c.step(1.0 / fps, time, {
            let side = if dodge { (c.best_lane(time) - c.across).clamp(-0.4, 0.4) * 2.0 } else { 0.0 };
            (f.into.0 + f.along().0 * side, f.into.1 + f.along().1 * side)
        }, false) != End::Top {
            time += 1.0 / fps;
            assert!(time < 60.0, "he never gets up fall {face}: {:.1} m", c.up);
        }
        time
    }

    #[test]
    fn every_fall_can_be_climbed_at_any_frame_rate() {
        for face in 0..faces().len() {
            let (slow, fast) = (climb(face, 30.0, true), climb(face, 60.0, true));
            let still = (faces()[face].high() - LEAP) / RISE;
            assert!(slow < still * 1.9 + 1.0 && fast < still * 1.9 + 1.0, "fall {face}: {slow:.1} s and {fast:.1} s for {still:.1} s of water");
        }
    }

    #[test]
    fn a_log_costs_three_metres_and_never_two_at_once() {
        let f = &faces()[0];
        let mut c = Climb::begin(f.foot, f.into).unwrap();
        c.up = 6.0;
        // Straight into the next log
        let (mut time, mut low) = (0.0, f32::MAX);
        while c.spared == 0.0 {
            c.across = f.log(time).0;
            c.up = 6.0;
            c.step(1.0 / 60.0, time, (0.0, 0.0), false);
            time += 1.0 / 60.0;
            assert!(time < 10.0);
        }
        for _ in 0..50 {
            c.step(1.0 / 60.0, time, (0.0, 0.0), false);
            time += 1.0 / 60.0;
            low = low.min(c.up);
        }
        assert!((2.5..3.5).contains(&(6.0 - low)), "{low}");
    }
}
