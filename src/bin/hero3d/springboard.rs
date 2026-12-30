//! M02: a raft of bamboo that swings under him like a diving board. Whoever jumps when it is bent down farthest gets back what it
//! holds and a little more, and comes down harder: the third time in a row it throws him up to the road above.
//!
//! It only knows time, not places. `gorge_works` says when he stands on it, `gorge_world` gives him the speed.
use std::f32::consts::TAU;

/// Seconds of one swing, down and up. It is bent down farthest after a quarter of that.
pub const SWING: f32 = 0.72;
/// So many seconds before and after that still count.
pub const LENIENT: f32 = 0.12;
/// In a row. The last one throws him forwards, too.
pub const JUMPS: u8 = 3;
/// How high each of them lifts him, in metres, and a jump at the wrong moment.
const LIFTS: [f32; JUMPS as usize] = [1.0, 2.0, 4.7];
const STUMBLES: f32 = 0.5;
/// How far it swings with none, one or two of them stored.
const DEPTHS: [f32; JUMPS as usize] = [0.10, 0.20, 0.31];
/// How far his weight alone bends it, and how high it lies over the road without him.
const WEIGHT: f32 = 0.03;
pub const LIES: f32 = 0.56;
/// Twice the way he falls in a second as ink or water.
const FALLS: f32 = 38.0;
/// It swings on under him, but loses one jump whenever he has let so many seconds go by, and all of them once he is gone so long.
const PATIENCE: f32 = 1.7;
const FORGETS: f32 = 1.6;

#[derive(Clone, Copy, Default, Debug)]
pub struct Springboard {
    /// Good jumps in a row, `0..JUMPS`.
    pub charge: u8,
    /// He stands on it.
    on: bool,
    /// Seconds since he came down on it, or since he left it.
    since: f32,
    /// Seconds he has only stood there.
    idle: f32,
    /// How far it was bent when he left it.
    bent: f32,
    /// The last jump was a good one, and it was the last of the row: he is on his way up to the road.
    pub thrown: bool,
}

/// What a jump from it comes to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leap {
    /// Metres a second straight up.
    pub speed: f32,
    pub good: bool,
    /// The last of the row: forwards as well.
    pub over: bool,
}

impl Springboard {
    pub fn step(&mut self, dt: f32, on: bool) {
        if on != self.on {
            self.bent = self.sag();
            (self.on, self.since, self.idle) = (on, 0.0, 0.0);
            self.thrown &= !on;
        }
        self.since += dt;
        if on {
            self.idle += dt;
            if self.idle > PATIENCE {
                (self.idle, self.charge) = (0.0, self.charge.saturating_sub(1));
            }
        } else if self.since > FORGETS {
            self.charge = 0;
        }
    }

    /// Seconds to the moment it is bent down farthest, or below zero since then: whichever is nearer.
    pub fn off_beat(&self) -> f32 {
        let past = (self.since - 0.25 * SWING).rem_euclid(SWING);
        if past < 0.5 * SWING { -past } else { SWING - past }
    }

    /// Whether a jump would count just now.
    pub fn is_ripe(&self) -> bool {
        self.on && self.off_beat().abs() <= LENIENT
    }

    pub fn is_under_him(&self) -> bool {
        self.on
    }

    /// He is in the air between two jumps, and comes down on it again unless he steers away.
    pub fn waits(&self) -> bool {
        !self.on && !self.thrown && self.since < FORGETS && self.charge > 0
    }

    /// He jumps off it. Off the beat he only stumbles and loses one of the jumps he had.
    pub fn jump(&mut self) -> Leap {
        let good = self.is_ripe();
        self.bent = self.sag();
        let high = if good { LIFTS[self.charge as usize] } else { STUMBLES };
        let over = good && self.charge + 1 == JUMPS;
        self.charge = match () {
            _ if over => 0,
            _ if good => self.charge + 1,
            _ => self.charge.saturating_sub(1),
        };
        (self.on, self.since, self.idle, self.thrown) = (false, 0.0, 0.0, over);
        Leap { speed: (FALLS * high).sqrt(), good, over }
    }

    /// How far its middle is bent down just now, in metres.
    pub fn sag(&self) -> f32 {
        let depth = DEPTHS[self.charge as usize];
        let wave = (TAU * self.since / SWING).sin();
        if self.on {
            // Down deeper than up, for his weight
            WEIGHT + depth * if wave > 0.0 { wave } else { 0.45 * wave }
        } else {
            // Empty it swings on for a moment from where he left it, and never catches up with his feet.
            self.bent * (TAU * self.since / SWING).cos() * (-3.2 * self.since).exp()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets it swing under him until the beat is `off` seconds away, and jumps.
    fn jump_at(b: &mut Springboard, off: f32, fps: f32) -> Leap {
        b.step(1.0 / fps, true);
        while (b.off_beat() - off).abs() > 0.51 / fps {
            b.step(1.0 / fps, true);
        }
        let leap = b.jump();
        // Up and down again
        let flight = 4.0 * leap.speed / FALLS;
        (0..(flight * fps) as usize).for_each(|_| b.step(1.0 / fps, false));
        leap
    }

    fn high(leap: Leap) -> f32 {
        leap.speed * leap.speed / FALLS
    }

    #[test]
    fn three_in_a_row_reach_the_road_above_and_nothing_less_does() {
        // One jump in the air, and the foot that steps up
        const MORE: f32 = 0.84 + 0.62;
        for fps in [20.0, 30.0, 60.0, 120.0] {
            let mut b = Springboard::default();
            let all: Vec<Leap> = (0..3).map(|_| jump_at(&mut b, 0.0, fps)).collect();
            assert!(all.iter().all(|l| l.good) && all[2].over && !all[1].over, "{fps}: {all:?}");
            assert!(high(all[2]) > 3.8 + 0.4, "{} m", high(all[2]));
            assert!(high(all[1]) + MORE < 3.8 - 0.2, "two and a jump in the air are enough");
        }
    }

    #[test]
    fn a_miss_costs_one_step_and_no_more() {
        let mut b = Springboard::default();
        jump_at(&mut b, 0.0, 60.0);
        jump_at(&mut b, 0.0, 60.0);
        assert_eq!(b.charge, 2);
        let miss = jump_at(&mut b, 0.25, 60.0);
        assert!(!miss.good && b.charge == 1);
        assert!(jump_at(&mut b, 0.0, 60.0).good && jump_at(&mut b, 0.0, 60.0).over);
    }

    #[test]
    fn a_little_early_or_late_still_counts() {
        for off in [-0.10, 0.10] {
            assert!(jump_at(&mut Springboard::default(), off, 60.0).good, "{off}");
        }
        for off in [-0.17, 0.17, 0.3] {
            assert!(!jump_at(&mut Springboard::default(), off, 60.0).good, "{off}");
        }
    }

    #[test]
    fn it_forgets_whoever_stands_about_or_goes() {
        let mut b = Springboard::default();
        jump_at(&mut b, 0.0, 60.0);
        jump_at(&mut b, 0.0, 60.0);
        (0..110).for_each(|_| b.step(1.0 / 60.0, true));
        assert_eq!(b.charge, 1, "one swing after the other fades");
        (0..100).for_each(|_| b.step(1.0 / 60.0, false));
        assert_eq!(b.charge, 0);
    }

    /// It never bends below the road it lies on, and hardly springs up so high that he could not step onto it.
    #[test]
    fn it_stays_between_the_road_and_his_foot() {
        for charge in 0..JUMPS {
            for on in [false, true] {
                for k in 0..200 {
                    let b = Springboard { charge, on, since: k as f32 * 0.01, bent: if on { 0.0 } else { 0.34 }, ..Default::default() };
                    let lies = LIES - b.sag();
                    // At rest he can step onto it; while he is on it, it takes him along.
                    let most = if on || k < 100 { 0.75 } else { 0.62 };
                    assert!((0.20..most).contains(&lies), "{lies} m with {charge}, on it: {on}");
                }
            }
        }
    }

    /// As it springs back it stays behind him, or it would catch him again at once.
    #[test]
    fn it_never_catches_up_with_his_feet() {
        for fps in [30.0, 60.0, 144.0] {
            for charge in 0..JUMPS {
                let mut b = Springboard { charge, ..Default::default() };
                while !(b.is_under_him() && b.off_beat().abs() < 0.6 / fps) {
                    b.step(1.0 / fps, true);
                }
                let from = LIES - b.sag();
                let speed = b.jump().speed;
                for k in 1..(0.4 * fps) as usize {
                    b.step(1.0 / fps, false);
                    let t = k as f32 / fps;
                    assert!(from + speed * t - 0.25 * FALLS * t * t > LIES - b.sag(), "{fps}, {charge}: after {t} s");
                }
            }
        }
    }
}
