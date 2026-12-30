//! The creatures of the gorge and the three guards. Nobody dies here: a turtle ends on its back, a frog flat, a guard in
//! the pool. Hero himself is only ever thrown back.
use super::{
    gorge_works::{self as works, hero_at, jelly, JELLIES, ROUNDS},
    hydro_surge::Ring,
    sim::Form,
    sound::Sfx,
    world_spec::smooth,
    wpe::{self, DynamicClass, Impact, Mover, FROG_SPRING, STOMP_HOP as HOP},
    world_spec_ch2::{gorge, P},
};
use std::f32::consts::TAU;

fn level(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn towards(a: P, b: P) -> (f32, f32) {
    let d = level(a, b).max(1e-3);
    ((b.0 - a.0) / d, (b.1 - a.1) / d)
}

/// The road under something at `(x, z)` that was at the height `y`, if it does not leave it there.
pub fn road(x: f32, z: f32, y: f32) -> Option<f32> {
    let (floor, _) = gorge().support_below(x, z, y + 0.1, 0);
    ((floor - y).abs() < 0.6).then_some(floor)
}

/// Which way the road lies from its edge at `p`, for something that is about to leave it with the speed `v`.
fn inwards(p: P, v: (f32, f32)) -> (f32, f32) {
    let mut n = (0.0, 0.0);
    for k in 0..16 {
        let (s, c) = (k as f32 * TAU / 16.0).sin_cos();
        if road(p.0 + c * 0.6, p.1 + s * 0.6, p.2).is_some() {
            n = (n.0 + c, n.1 + s);
        }
    }
    let long = n.0.hypot(n.1);
    if long > 0.3 && n.0 * v.0 + n.1 * v.1 < 0.0 {
        (n.0 / long, n.1 / long)
    } else {
        // In a corner it goes back the way it came.
        let fast = v.0.hypot(v.1).max(1e-3);
        (-v.0 / fast, -v.1 / fast)
    }
}

/// What the creatures see and feel of Hero.
pub struct Body {
    pub here: P,
    pub v: (f32, f32),
    pub vy: f32,
    pub form: Form,
    /// Neither on the ground nor held by anything.
    pub air: bool,
    /// The wet surface he hangs from.
    pub strip: Option<usize>,
    /// Something carries him: a lift counts as ground, a ride or a fall does not.
    pub carried: bool,
    pub sprint: bool,
    pub jump_held: bool,
}

/// What they do to him.
#[derive(Debug, PartialEq)]
pub enum Act {
    /// Back, that way.
    Knock(f32, f32),
    /// Straight up with that speed.
    Bounce(f32),
    /// Up with the last number for a speed, and down the side of a round back that he could not turn over.
    Slip(f32, f32, f32),
    /// The wind of a frog, in metres a second.
    Gust(f32, f32),
    /// He cannot stand in it.
    Place(f32, f32),
    /// A shell has run into him; that is his speed now.
    Nudge(f32, f32),
    LetGo,
}

/// After that he is left alone for a moment.
const SAFE: f32 = 1.1;

// ---------------------------------------------------------------------------------------------------------------- C01

/// Two of them belong to the court of the bamboo guard.
pub const TURTLES: [P; 8] = [
    (2.5, 89.4, 4.0), (45.0, 39.2, 10.0), (99.6, 81.6, 6.0), (125.0, 103.1, 12.0),
    (118.4, -48.0, 72.0), (113.0, -44.6, 72.0), (-36.4, -12.4, 52.0), (-38.6, -20.6, 52.0),
];
const SEES: f32 = 5.5;
const PAWS: f32 = 0.55;
const CHARGES: f32 = 4.2;
const ON_ITS_BACK: f32 = 6.5;
const KICKED: f32 = 9.0;
/// After a tumble it has had enough for a while.
const SULKS: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turtle {
    Walks,
    /// It scrapes the ground, `(seconds)`.
    Paws(f32),
    Charges(f32),
    Rests(f32),
    /// Belly up.
    Lies(f32),
    Slides,
}

#[derive(Clone, Copy, Debug)]
pub struct Shell {
    pub at: P,
    pub v: (f32, f32),
    pub mode: Turtle,
    pub face: (f32, f32),
    sulks: f32,
    /// How many it has knocked over in one go.
    pub combo: u8,
    fresh: f32,
    /// How fast it still starts back from another.
    recoil: (f32, f32),
}

const TURTLE_R: f32 = 0.55;
const TURTLE_TOP: f32 = 0.8;

impl Shell {
    /// The turtle as the physics engine sees it.
    pub fn mover(&self) -> Mover {
        let class = if self.mode == Turtle::Slides { DynamicClass::Shell } else { DynamicClass::Beetle };
        Mover { class, x: self.at.0, z: self.at.1, y: self.at.2, vx: self.v.0, vz: self.v.1, radius: TURTLE_R, height: TURTLE_TOP }
    }

    /// Where the engine wants it, unless that is off the road.
    pub fn follow(&mut self, m: &Mover) {
        self.v = (m.vx, m.vz);
        if let Some(y) = road(m.x, m.z, self.at.2) {
            self.at = (m.x, m.z, y);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------- C02

/// The last three are the guards of the summit.
pub const FROGS: [P; 7] = [
    (8.6, 40.2, 4.0), (-111.0, 29.5, 18.0), (-114.0, 11.0, 18.0), (-21.8, 17.6, 18.0),
    (-29.5, -56.0, 88.0), (-30.8, -66.2, 88.0), (-17.0, -65.0, 91.0),
];
pub const FIRST: usize = 4;
pub const SECOND: usize = 5;
pub const THIRD: usize = 6;
const ROUND: f32 = 3.2;
const SWELLS: f32 = 1.0;
const BLOWS: f32 = 1.2;
pub const GUST: f32 = 4.9;
pub const GUST_REACH: f32 = 7.0;
pub const FLAT: f32 = 5.5;

#[derive(Clone, Copy, Debug)]
pub struct Frog {
    pub at: P,
    pub face: (f32, f32),
    pub clock: f32,
    /// Seconds it stays flat.
    pub flat: f32,
    /// It has sneezed and looks elsewhere.
    turned: f32,
}

impl Frog {
    /// `0..=1` while it takes a breath, `1` while it blows.
    pub fn puff(&self) -> f32 {
        if self.flat > 0.0 { 0.0 } else { smooth(ROUND - SWELLS - BLOWS, ROUND - BLOWS, self.clock) }
    }

    fn mover(&self) -> Mover {
        Mover { class: DynamicClass::Frog, x: self.at.0, z: self.at.1, y: self.at.2, vx: 0.0, vz: 0.0, radius: 0.65, height: 0.75 }
    }

    pub fn blows(&self) -> bool {
        self.flat <= 0.0 && self.clock >= ROUND - BLOWS
    }
}

// ------------------------------------------------------------------------------------------------ the bamboo guard, E-05

pub const COURT: P = (114.0, -49.0, 72.0);
const COURT_R: f32 = 7.0;
/// Brittle bamboo he can be lured into.
pub const PILLARS: [P; 4] = [(119.0, -49.0, 72.0), (112.3, -44.3, 72.0), (109.0, -48.6, 72.0), (114.9, -53.9, 72.0)];
/// The race that opens when his second shell is off: from the inlet across the court.
pub const RACE: [P; 2] = [(118.6, -52.2, 72.0), (110.7, -46.7, 72.0)];
pub const CAGES: [(u8, P); 2] = [(2, (103.0, 78.3, 6.0)), (4, (111.6, -54.1, 72.0))];
const BIG: f32 = 1.25;
const BIG_PAWS: f32 = 0.9;
const BIG_CHARGES: f32 = 6.4;
pub const DAZED: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Big {
    Sleeps,
    Paws(f32),
    Charges(f32),
    Dazed(f32),
    Rests(f32),
    /// He rolls into the pool.
    Beaten(f32),
}

impl Guard {
    /// How the engine sees him; he gives way to nobody.
    fn mover(&self) -> Mover {
        let pace = if let Big::Charges(_) = self.mode { BIG_CHARGES } else { 0.0 };
        Mover { class: DynamicClass::Rooted, x: self.at.0, z: self.at.1, y: self.at.2, vx: self.face.0 * pace, vz: self.face.1 * pace, radius: BIG, height: 1.45 }
    }
}

pub struct Guard {
    pub at: P,
    pub face: (f32, f32),
    pub mode: Big,
    /// How many of his three shells are off.
    pub beat: u8,
    /// Seconds since each shell came off.
    pub shed: [f32; 3],
    pub pillars: [bool; 4],
}

// ------------------------------------------------------------------------------------------------ the three frogs, N-03

pub const SAIL: P = (-30.0, -62.6, 88.0);
/// The quarter turn that sends the wind of the first frog on to the second.
pub const SAIL_AIM: u8 = 2;
pub const SAIL_TURNS: f32 = 0.5;

pub struct Summit {
    pub sail: (u8, f32),
    /// 0: all three blow. 1: the second lies on its back. 3: the third is flat, too, and they line up as springs.
    pub beat: u8,
}

// ------------------------------------------------------------------------------------------------ the big jelly, W-05

/// She swells, and spits where he is now.
const SPITS: f32 = 3.4;
pub const SPIT_SWELLS: f32 = 0.8;
const SPIT_SPEED: f32 = 5.2;

pub struct Spit {
    pub at: P,
    pub v: P,
    left: f32,
}

pub struct Foes {
    pub time: f32,
    pub turtles: [Shell; TURTLES.len()],
    pub frogs: [Frog; FROGS.len()],
    pub guard: Guard,
    pub summit: Summit,
    /// Seconds until she spits.
    pub spit_in: f32,
    pub spits: Vec<Spit>,
    /// Bit by bit: whose dust he has had already, turtles first, then frogs, jellies, bugs, shrimps and guards.
    pub paid: u64,
    pub dust: u16,
    /// Whether the two cages are still shut.
    pub cages: [bool; CAGES.len()],
    /// Where something burst, and how long ago.
    pub bursts: Vec<(P, f32, u8)>,
    safe: f32,
    /// Layout tests want an empty road.
    #[cfg(test)]
    pub quiet: bool,
}

const PAID_FROG: u32 = 8;
const PAID_JELLY: u32 = 16;
const PAID_GUARD: u32 = 40;
/// The spring below the bridge of the east wing.
pub const PAID_SPRING: u32 = 43;

impl Foes {
    pub fn new() -> Self {
        let turtle = |at: P| {
            // It walks along its road.
            let l = gorge().layers.iter().filter(|l| l.a != l.b && l.mover.is_none() && (l.at(at.0, at.1).0 - at.2).abs() < 1.0).min_by(|a, b| a.at(at.0, at.1).1.total_cmp(&b.at(at.0, at.1).1)).expect("it lives on a road");
            Shell { at, v: (0.0, 0.0), mode: Turtle::Walks, face: towards(l.a, l.b), sulks: 0.0, combo: 0, fresh: 0.0, recoil: (0.0, 0.0) }
        };
        let frog = |k: usize| Frog { at: FROGS[k], face: (0.0, 1.0), clock: k as f32 * 0.7 % ROUND, flat: 0.0, turned: 0.0 };
        Self {
            time: 0.0,
            turtles: TURTLES.map(turtle),
            frogs: std::array::from_fn(frog),
            guard: Guard { at: COURT, face: (0.0, 1.0), mode: Big::Sleeps, beat: 0, shed: [0.0; 3], pillars: [true; 4] },
            summit: Summit { sail: (0, SAIL_TURNS), beat: 0 },
            spit_in: SPITS,
            spits: vec![],
            paid: 0,
            dust: 0,
            cages: [true; CAGES.len()],
            bursts: vec![],
            safe: 0.0,
            #[cfg(test)]
            quiet: false,
        }
    }

    pub fn pay(&mut self, who: u32, dust: u16) {
        if self.paid & 1 << who == 0 {
            self.paid |= 1 << who;
            self.dust += dust;
        }
    }

    /// Whether the frog there is flat: only then does it spring.
    pub fn is_flat(&self, at: P) -> bool {
        // Once beaten, the three of the summit lie in a row for good.
        self.summit.beat >= 3 && at.2 > 87.0 || self.frogs.iter().any(|f| f.flat > 0.0 && level(f.at, at) < 0.6 && (f.at.2 - at.2).abs() < 0.6)
    }

    pub fn has_won_summit(&self) -> bool {
        self.summit.beat >= 3
    }

    pub fn has_won_court(&self) -> bool {
        self.guard.beat >= 3
    }

    /// The race carries water as soon as his second shell is off, and from then on for good.
    pub fn runs(&self) -> bool {
        self.guard.beat >= 2
    }

    /// Whether frog `k` takes part now.
    pub fn is_there(&self, k: usize) -> bool {
        k < FIRST || !self.has_won_summit()
    }

    /// Kicks the shell beside him.
    pub fn kick(&mut self, here: P, reach: f32, play: &mut impl FnMut(Sfx)) -> bool {
        let lies = |t: &Shell| matches!(t.mode, Turtle::Lies(_)) && t.fresh <= 0.0 && (t.at.2 - here.2).abs() < 0.9;
        let Some(t) = self.turtles.iter_mut().filter(|t| lies(t) && level(t.at, here) < reach).min_by(|a, b| level(a.at, here).total_cmp(&level(b.at, here))) else { return false };
        let (x, z) = towards(here, t.at);
        (t.mode, t.v, t.combo, t.fresh) = (Turtle::Slides, (x * KICKED, z * KICKED), 0, 0.3);
        play(Sfx::BeetleKick);
        true
    }

    /// Something hard has knocked the turtle `k` onto its back.
    pub fn turn_over(&mut self, k: usize) {
        let t = &mut self.turtles[k];
        if matches!(t.mode, Turtle::Lies(_) | Turtle::Slides) {
            return;
        }
        (t.recoil, t.v) = (t.v, (0.0, 0.0));
        (t.mode, t.fresh) = (Turtle::Lies(0.0), 0.35);
        let at = t.at;
        self.pay(k as u32, 6);
        self.bursts.push((at, 0.0, 2));
    }

    /// Turns the sail of the summit court; only ink stands firm enough.
    pub fn turn_sail(&mut self, here: P, form: Form) -> Option<bool> {
        let near = level(SAIL, here) < 1.7 && (SAIL.2 - here.2).abs() < 0.8 && !self.has_won_summit();
        near.then(|| {
            let turns = form == Form::Ink && self.summit.sail.1 >= SAIL_TURNS;
            if turns {
                self.summit.sail = ((self.summit.sail.0 + 1) % 4, 0.0);
            }
            turns
        })
    }

    pub fn step(&mut self, dt: f32, b: &Body, waves: &[Ring], all: &mut works::Works, play: &mut impl FnMut(Sfx)) -> Vec<Act> {
        let mut acts = vec![];
        #[cfg(test)]
        if self.quiet {
            return acts;
        }
        self.time += dt;
        self.safe -= dt;
        for burst in &mut self.bursts {
            burst.1 += dt;
        }
        self.bursts.retain(|b| b.1 < 1.0);
        for k in 0..self.turtles.len() {
            self.walk_turtle(k, dt, b, waves, &mut acts, play);
        }
        self.meet_each_other(dt, play);
        for k in 0..self.frogs.len() {
            if self.is_there(k) {
                self.blow_frog(k, dt, b, waves, &mut acts, play);
            }
        }
        self.fight_summit(dt, play);
        self.fight_court(dt, b, &mut acts, play);
        self.rain(b, all, &mut acts, play);
        self.fight_hall(dt, b, all, &mut acts, play);
        acts
    }

    /// Throws him back unless that has just happened.
    fn knock(&mut self, from: P, b: &Body, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        if self.safe <= 0.0 && !b.carried {
            self.safe = SAFE;
            let (x, z) = towards(from, b.here);
            if b.strip.is_some() {
                acts.push(Act::LetGo);
            }
            acts.push(Act::Knock(x, z));
            play(Sfx::BurrBudBump);
        }
    }

    /// He comes down on something with that radius and height.
    pub fn lands_on(b: &Body, at: P, r: f32, top: f32) -> bool {
        b.air && !b.carried && b.vy < -0.8 && level(at, b.here) < r && (top - 0.55..top + 0.25).contains(&(b.here.2 - at.2))
    }

    /// Off a back that he has not squashed or turned over: all of them are round.
    pub fn slip(b: &Body, at: P, face: (f32, f32), hop: f32) -> Act {
        let (x, z) = if level(at, b.here) > 0.02 { towards(at, b.here) } else { face };
        Act::Slip(x, z, hop)
    }

    /// Hero and something that moves or stands there. What that does to both the engine says; `true` if they touch.
    fn touches(b: &Body, other: &mut Mover, dt: f32, acts: &mut Vec<Act>) -> bool {
        if b.carried || b.strip.is_some() {
            return false;
        }
        let before = hero_at(b.here, b.v);
        let mut him = before;
        let met: Option<Impact> = wpe::contact(&mut him, other, dt);
        let moved = (him.x, him.z) != (before.x, before.z);
        if moved {
            acts.push(Act::Place(him.x, him.z));
        }
        if met.is_some() && other.class == DynamicClass::Shell {
            acts.push(Act::Nudge(him.vx, him.vz));
        }
        moved || met.is_some()
    }

    fn walk_turtle(&mut self, k: usize, dt: f32, b: &Body, waves: &[Ring], acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        const TOP: f32 = TURTLE_TOP;
        let mut t = self.turtles[k];
        let home = TURTLES[k];
        let d = level(t.at, b.here);
        // The two of the court keep still once their master is beaten.
        let calm = (4..6).contains(&k) && self.has_won_court();
        t.sulks -= dt;
        t.fresh -= dt;
        let up = matches!(t.mode, Turtle::Walks | Turtle::Paws(_) | Turtle::Charges(_) | Turtle::Rests(_));
        let hit_by_wave = waves.iter().any(|w| (w.at.2 - t.at.2).abs() < 1.0 && (level(w.at, t.at) - w.r).abs() < 0.4);
        let trodden = up && Self::lands_on(b, t.at, 0.95, TOP);
        if trodden {
            if b.form == Form::Ink {
                acts.push(Act::Bounce(HOP));
                (t.mode, t.v, t.fresh) = (Turtle::Lies(0.0), (0.0, 0.0), 0.35);
                self.pay(k as u32, 6);
                play(Sfx::BeetleStun);
            } else {
                acts.push(Self::slip(b, t.at, t.face, HOP));
                play(Sfx::SquishBoing);
            }
        } else if up && hit_by_wave {
            (t.mode, t.v, t.fresh) = (Turtle::Lies(0.0), (0.0, 0.0), 0.35);
            self.pay(k as u32, 6);
            play(Sfx::BeetleStun);
        }
        let step = |t: &mut Shell, v: (f32, f32)| -> bool {
            // It looks a little ahead, so that it stops before the brink.
            let fast = v.0.hypot(v.1).max(1e-3);
            let next = (t.at.0 + v.0 * dt, t.at.1 + v.1 * dt);
            let ahead = road(next.0 + v.0 / fast * 0.4, next.1 + v.1 / fast * 0.4, t.at.2);
            let Some(y) = ahead.and_then(|_| road(next.0, next.1, t.at.2)) else { return false };
            t.at = (next.0, next.1, y);
            true
        };
        if t.mode != Turtle::Slides {
            let back = t.recoil;
            step(&mut t, back);
            let fade = (-7.0 * dt).exp();
            t.recoil = if back.0.hypot(back.1) < 0.1 { (0.0, 0.0) } else { (back.0 * fade, back.1 * fade) };
            // How fast it goes by itself; whoever runs into it feels that.
            let pace = match t.mode {
                Turtle::Walks => 0.8,
                Turtle::Charges(_) => CHARGES,
                _ => 0.0,
            };
            t.v = (t.face.0 * pace, t.face.1 * pace);
        }
        let mut body = t.mover();
        // On a belly he does not stay either, but nothing there throws him up.
        let on_belly = !trodden && matches!(t.mode, Turtle::Lies(_)) && Self::lands_on(b, t.at, 0.95, TOP);
        if on_belly {
            acts.push(Self::slip(b, t.at, t.face, wpe::Throw::HOP));
        }
        let touched = !trodden && !on_belly && Self::touches(b, &mut body, dt, acts);
        if touched && t.mode == Turtle::Slides {
            t.follow(&body);
            play(Sfx::BeetleKick);
        }
        t.mode = match t.mode {
            Turtle::Walks => {
                let sees = d < SEES && (b.here.2 - t.at.2).abs() < 1.2 && !b.carried && t.sulks <= 0.0 && !calm && self.safe <= 0.0;
                let far = level(home, t.at);
                if far > 1.5 {
                    // Home first; from too far away it digs itself in and comes up there.
                    t.face = towards(t.at, home);
                    if far > 9.0 && d > 16.0 {
                        t.at = home;
                    }
                }
                let v = (t.face.0 * 0.8, t.face.1 * 0.8);
                if !step(&mut t, v) {
                    t.face = (-t.face.0, -t.face.1);
                }
                if sees { Turtle::Paws(0.0) } else { Turtle::Walks }
            }
            Turtle::Paws(s) => {
                t.face = towards(t.at, b.here);
                if s + dt >= PAWS { Turtle::Charges(0.0) } else { Turtle::Paws(s + dt) }
            }
            Turtle::Charges(s) => {
                let v = (t.face.0 * CHARGES, t.face.1 * CHARGES);
                let runs = step(&mut t, v);
                if touched && !b.air {
                    self.knock(t.at, b, acts, play);
                    Turtle::Rests(0.0)
                } else if !runs || s + dt > 1.2 {
                    Turtle::Rests(0.0)
                } else {
                    Turtle::Charges(s + dt)
                }
            }
            Turtle::Rests(s) => if s + dt > 1.1 { Turtle::Walks } else { Turtle::Rests(s + dt) },
            Turtle::Lies(s) => {
                if b.sprint && b.v.0.hypot(b.v.1) > 4.4 && d < 1.15 && (b.here.2 - t.at.2).abs() < 0.8 && t.fresh <= 0.0 {
                    let (x, z) = towards(b.here, t.at);
                    (t.v, t.combo, t.fresh) = ((x * KICKED, z * KICKED), 0, 0.3);
                    play(Sfx::BeetleKick);
                    Turtle::Slides
                } else if s + dt > ON_ITS_BACK {
                    t.sulks = SULKS;
                    Turtle::Walks
                } else {
                    Turtle::Lies(s + dt)
                }
            }
            Turtle::Slides => {
                let slow = (-wpe::SHELL_DRAG * dt).exp();
                t.v = (t.v.0 * slow, t.v.1 * slow);
                let v = t.v;
                if !step(&mut t, v) {
                    let n = inwards(t.at, t.v);
                    wpe::rebound(&mut t.v, n, 0.9);
                }
                if t.v.0.hypot(t.v.1) < 3.2 || level(home, t.at) > 16.0 { Turtle::Lies(ON_ITS_BACK - 3.0) } else { Turtle::Slides }
            }
        };
        self.turtles[k] = t;
    }

    /// Turtles, frogs and shells among themselves. The engine moves them; here follows who lies on its back after it.
    fn meet_each_other(&mut self, dt: f32, play: &mut impl FnMut(Sfx)) {
        for i in 0..self.turtles.len() {
            for j in i + 1..self.turtles.len() {
                let (mut a, mut b) = (self.turtles[i].mover(), self.turtles[j].mover());
                let slide = [i, j].map(|k| self.turtles[k].mode == Turtle::Slides);
                let was = [(a.x, a.z), (b.x, b.z)];
                let met = wpe::contact(&mut a, &mut b, dt);
                if met.is_none() && was == [(a.x, a.z), (b.x, b.z)] {
                    continue;
                }
                if slide == [false; 2] {
                    for (k, m) in [(i, a), (j, b)] {
                        let t = &mut self.turtles[k];
                        t.follow(&m);
                        if met.is_some() && !matches!(t.mode, Turtle::Lies(_)) {
                            t.recoil = (m.vx, m.vz);
                        }
                    }
                    continue;
                }
                self.turtles[i].follow(&a);
                self.turtles[j].follow(&b);
                if met.is_none() {
                    continue;
                }
                self.bursts.push((self.turtles[i].at, 0.0, 2));
                play(Sfx::BeetleKick);
                if slide != [true; 2] {
                    let (shell, other) = if slide[0] { (i, j) } else { (j, i) };
                    let combo = (self.turtles[shell].combo + 1).min(12);
                    if !matches!(self.turtles[other].mode, Turtle::Lies(_)) {
                        self.pay(other as u32, 6);
                        self.dust += 4;
                    }
                    self.turtles[shell].combo = combo;
                    let o = &mut self.turtles[other];
                    (o.mode, o.combo, o.fresh, o.recoil) = (Turtle::Slides, combo, 0.3, (0.0, 0.0));
                    play(Sfx::PadTone(combo));
                }
            }
        }
        for k in 0..self.turtles.len() {
            if self.turtles[k].mode != Turtle::Slides {
                continue;
            }
            for f in 0..FIRST {
                let mut shell = self.turtles[k].mover();
                if self.frogs[f].flat <= 0.0 && wpe::contact(&mut shell, &mut self.frogs[f].mover(), dt).is_some() {
                    self.turtles[k].follow(&shell);
                    self.frogs[f].flat = FLAT;
                    self.pay(PAID_FROG + f as u32, 8);
                    play(Sfx::SporeBounce);
                }
            }
            // The second cage only its master opens.
            let at = self.turtles[k].at;
            let cage = CAGES[0].1;
            if self.cages[0] && level(cage, at) < 1.25 && (cage.2 - at.2).abs() < 1.0 {
                self.cages[0] = false;
                self.bursts.push((cage, 0.0, 1));
                play(Sfx::ObstacleSmash);
            }
        }
    }

    fn blow_frog(&mut self, k: usize, dt: f32, b: &Body, waves: &[Ring], acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        const TOP: f32 = 1.0;
        let mut f = self.frogs[k];
        f.flat = (f.flat - dt).max(0.0);
        f.turned = (f.turned - dt).max(0.0);
        let dizzy = k == SECOND && self.summit.beat >= 1;
        // The first of the summit stares at the sail, the others at him.
        let near = level(f.at, b.here) < 9.0 && (b.here.2 - f.at.2).abs() < 4.0;
        let goal = if k == FIRST { towards(f.at, SAIL) } else { towards(f.at, b.here) };
        if f.turned <= 0.0 && (near || k == FIRST) && !f.blows() {
            let turn = 1.0 - (-3.0 * dt).exp();
            let (x, z) = (f.face.0 + (goal.0 - f.face.0) * turn, f.face.1 + (goal.1 - f.face.1) * turn);
            let d = x.hypot(z).max(1e-3);
            f.face = (x / d, z / d);
        }
        f.clock = if near && f.flat <= 0.0 && !dizzy { (f.clock + dt) % ROUND } else { 0.0 };
        if waves.iter().any(|w| (w.at.2 - f.at.2).abs() < 1.0 && (level(w.at, f.at) - w.r).abs() < 0.3) && f.turned <= 0.0 && f.flat <= 0.0 {
            // It sneezes and looks aside.
            (f.face, f.turned, f.clock) = ((-f.face.1, f.face.0), 4.0, ROUND - BLOWS);
            play(Sfx::WindWhoosh);
        }
        // Squashed from above as ink, or slapped from behind as water. The third keeps its breath while the second blows.
        let firm = k == SECOND || k == THIRD && self.summit.beat < 1;
        let d = level(f.at, b.here);
        let back = (b.here.0 - f.at.0) * f.face.0 + (b.here.1 - f.at.1) * f.face.1 < -0.3 * d;
        let slapped = k < FIRST && b.form == Form::Water && !b.air && d < 1.3 && back && b.v.0.hypot(b.v.1) > 3.0 && (b.here.2 - f.at.2).abs() < 0.6;
        let trodden = f.flat <= 0.0 && Self::lands_on(b, f.at, 1.05, TOP);
        if trodden {
            if b.form == Form::Ink && !firm {
                f.flat = FLAT;
                self.pay(PAID_FROG + k as u32, 8);
                self.bursts.push((f.at, 0.0, 0));
                play(Sfx::SporeBounce);
                // Whoever holds the button rides it up at once.
                acts.push(Act::Bounce(if b.jump_held { FROG_SPRING } else { HOP }));
                if k == THIRD {
                    self.summit.beat = 3;
                    self.pay(PAID_GUARD + 2, 38);
                    play(Sfx::StageClear);
                }
            } else {
                acts.push(Self::slip(b, f.at, f.face, HOP));
                play(Sfx::SquishBoing);
            }
        } else if f.flat <= 0.0 && slapped {
            f.flat = FLAT;
            self.pay(PAID_FROG + k as u32, 8);
            self.bursts.push((f.at, 0.0, 0));
            play(Sfx::SporeBounce);
        }
        if f.blows() && !dizzy && !b.carried && b.strip.is_none() {
            let (dx, dz) = (b.here.0 - f.at.0, b.here.1 - f.at.1);
            let (deep, across) = (dx * f.face.0 + dz * f.face.1, (dz * f.face.0 - dx * f.face.1).abs());
            // In the air it catches him higher up, too.
            let high = if k == SECOND { 6.5 } else { 1.6 };
            if (0.3..GUST_REACH).contains(&deep) && across < 0.6 + 0.12 * deep && (-1.0..high).contains(&(b.here.2 - f.at.2)) {
                let hold = wpe::wind_share(b.form, b.air);
                acts.push(Act::Gust(f.face.0 * GUST * hold, f.face.1 * GUST * hold));
            }
        }
        if f.flat <= 0.0 && !trodden {
            Self::touches(b, &mut f.mover(), dt, acts);
        }
        self.frogs[k] = f;
    }

    fn fight_summit(&mut self, dt: f32, play: &mut impl FnMut(Sfx)) {
        let s = &mut self.summit;
        s.sail.1 = (s.sail.1 + dt).min(SAIL_TURNS);
        // The breath of the first, sent on by the sail, takes the second off its feet.
        let first = &self.frogs[FIRST];
        if s.beat == 0 && s.sail == (SAIL_AIM, SAIL_TURNS) && first.blows() && first.clock > ROUND - BLOWS + 0.35 {
            s.beat = 1;
            self.bursts.push((FROGS[SECOND], 0.0, 0));
            play(Sfx::BeetleStun);
        }
    }

    fn fight_court(&mut self, dt: f32, b: &Body, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        const TOP: f32 = 1.75;
        for (k, t) in self.guard.shed.iter_mut().enumerate() {
            if k < self.guard.beat as usize {
                *t += dt;
            }
        }
        let inside = level(COURT, b.here) < COURT_R + 0.6 && (b.here.2 - COURT.2).abs() < 3.5;
        let d = level(self.guard.at, b.here);
        // Down the race he meets him head on.
        if self.guard.beat == 2 && b.carried && inside && d < 1.7 {
            self.guard.beat = 3;
            self.guard.face = towards(RACE[0], RACE[1]);
            self.guard.mode = Big::Beaten(0.0);
            self.cages[1] = false;
            self.pay(PAID_GUARD, 36);
            self.bursts.extend([(self.guard.at, 0.0, 1), (CAGES[1].1, 0.0, 1)]);
            play(Sfx::StageClear);
            return;
        }
        if let Big::Dazed(_) = self.guard.mode {
            if Self::lands_on(b, self.guard.at, 1.7, TOP) {
                if b.form == Form::Ink && self.guard.beat == 1 {
                    acts.push(Act::Bounce(HOP + 1.0));
                    self.guard.beat = 2;
                    self.guard.mode = Big::Rests(-0.8);
                    self.bursts.push((self.guard.at, 0.0, 1));
                    play(Sfx::BossCore);
                } else {
                    acts.push(Self::slip(b, self.guard.at, self.guard.face, HOP));
                    play(Sfx::SquishBoing);
                }
                return;
            }
        } else if self.guard.beat < 3 && Self::lands_on(b, self.guard.at, 1.7, TOP) {
            acts.push(Self::slip(b, self.guard.at, self.guard.face, HOP));
            play(Sfx::SquishBoing);
        }
        let g = &mut self.guard;
        let daze = |g: &mut Guard| {
            g.beat = g.beat.max(1);
            g.mode = Big::Dazed(0.0);
        };
        let mut shell = false;
        for t in self.turtles.iter_mut().filter(|t| t.mode == Turtle::Slides) {
            let mut m = t.mover();
            if g.beat < 3 && wpe::contact(&mut m, &mut g.mover(), dt).is_some() {
                t.follow(&m);
                shell = true;
                play(Sfx::BeetleKick);
            }
        }
        if shell && g.beat < 2 && !matches!(g.mode, Big::Dazed(_) | Big::Sleeps) {
            daze(g);
            self.bursts.push((g.at, 0.0, 2));
            play(Sfx::BeetleStun);
            return;
        }
        g.mode = match g.mode {
            Big::Sleeps => if inside && !b.carried && d < 6.0 { Big::Rests(0.0) } else { Big::Sleeps },
            Big::Rests(s) => match () {
                _ if !inside => {
                    // He trots back to his place and waits.
                    let (x, z) = towards(g.at, COURT);
                    let far = level(g.at, COURT);
                    (g.at.0, g.at.1) = (g.at.0 + x * (3.0 * dt).min(far), g.at.1 + z * (3.0 * dt).min(far));
                    if far < 0.1 { Big::Sleeps } else { Big::Rests(0.0) }
                }
                _ if s + dt > 1.0 => Big::Paws(0.0),
                _ => Big::Rests(s + dt),
            },
            Big::Paws(s) => {
                // In the last moment he no longer turns.
                if s < BIG_PAWS - 0.25 {
                    g.face = towards(g.at, b.here);
                }
                if g.pillars == [false; 4] {
                    // New shoots
                    g.pillars = [true; 4];
                }
                if s + dt > BIG_PAWS { Big::Charges(0.0) } else { Big::Paws(s + dt) }
            }
            Big::Charges(s) => {
                let next = (g.at.0 + g.face.0 * BIG_CHARGES * dt, g.at.1 + g.face.1 * BIG_CHARGES * dt, g.at.2);
                let pillar = (0..PILLARS.len()).find(|&k| g.pillars[k] && level(PILLARS[k], next) < BIG + 0.35);
                if let Some(k) = pillar {
                    g.pillars[k] = false;
                    self.bursts.push((PILLARS[k], 0.0, 1));
                    play(Sfx::ObstacleSmash);
                    if g.beat < 2 {
                        daze(g);
                        self.guard.at = next;
                        return;
                    }
                }
                let edge = level(COURT, next) > COURT_R - BIG;
                if !edge {
                    g.at = next;
                }
                if Self::touches(b, &mut g.mover(), dt, &mut vec![]) {
                    let from = g.at;
                    g.mode = Big::Rests(0.0);
                    self.knock(from, b, acts, play);
                    return;
                }
                // Along the rim he skids a little further towards the middle side.
                if edge && (next.0 - COURT.0) * g.face.0 + (next.1 - COURT.1) * g.face.1 > 0.0 || s + dt > 2.4 { Big::Rests(0.0) } else { Big::Charges(s + dt) }
            }
            Big::Dazed(s) => if s + dt > DAZED { Big::Rests(0.0) } else { Big::Dazed(s + dt) },
            Big::Beaten(s) => Big::Beaten(s + dt),
        };
        if !matches!(self.guard.mode, Big::Beaten(_)) {
            Self::touches(b, &mut self.guard.mover(), dt, acts);
        }
    }

    /// Small jellies let bubbles fall, and burst if he jumps into them from below.
    fn rain(&mut self, b: &Body, all: &mut works::Works, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        for k in 0..JELLIES.len() {
            if all.gone[k] > 0.0 {
                // Whoever has just burst it has had its dew.
                if all.gone[k] > 7.8 {
                    self.pay(PAID_JELLY + k as u32, 8);
                }
                continue;
            }
            let p = jelly(k, all.time);
            if b.air && !b.carried && b.vy > 1.0 && level(p, b.here) < 0.9 && (0.0..1.1).contains(&(p.2 - b.here.2)) {
                all.gone[k] = 8.0;
                acts.push(Act::Bounce(1.0));
                play(Sfx::SquishBoing);
                continue;
            }
            if let Some(drop) = bubble(k, all.time) {
                if b.strip.is_none() && level(drop, b.here) < 0.65 && (-0.2..0.8).contains(&(drop.2 - b.here.2)) {
                    self.knock(drop, b, acts, play);
                }
            }
        }
    }

    fn fight_hall(&mut self, dt: f32, b: &Body, all: &works::Works, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        let her = (works::MOTHER.0, works::MOTHER.1, works::MOTHER.2 + all.mother_height());
        let sees = level(her, b.here) < 8.5 && (28.0..37.0).contains(&b.here.2) && all.rounds < ROUNDS && all.shaken <= 0.0;
        if all.rounds >= ROUNDS {
            self.pay(PAID_GUARD + 1, 40);
        }
        self.spit_in = if sees { self.spit_in - dt } else { SPITS };
        if self.spit_in <= 0.0 {
            self.spit_in = SPITS;
            let to = (b.here.0, b.here.1, b.here.2 + 0.3);
            let d = level(her, to).hypot(to.2 - her.2).max(0.1);
            let k = SPIT_SPEED / d;
            self.spits.push(Spit { at: her, v: ((to.0 - her.0) * k, (to.1 - her.1) * k, (to.2 - her.2) * k), left: 2.4 });
            play(Sfx::WaterDrop);
        }
        for i in 0..self.spits.len() {
            let s = &mut self.spits[i];
            s.at = (s.at.0 + s.v.0 * dt, s.at.1 + s.v.1 * dt, s.at.2 + s.v.2 * dt);
            s.left -= dt;
            let at = s.at;
            if s.left < 2.2 && level(at, b.here) < 0.7 && (at.2 - b.here.2 - 0.3).abs() < 0.7 {
                s.left = 0.0;
                self.knock(at, b, acts, play);
            }
        }
        self.spits.retain(|s| s.left > 0.0 && s.at.2 > 30.0);
    }

    /// Whatever lasts, as numbers in a row.
    pub fn to_text(&self) -> String {
        let cages = self.cages[0] as u8 + 2 * self.cages[1] as u8;
        format!("{} {} {} {} {cages}", self.paid, self.dust, self.guard.beat, self.summit.beat)
    }

    pub fn from_text(text: &str) -> Self {
        let mut f = Self::new();
        let all: Vec<u64> = text.split(' ').filter_map(|v| v.parse().ok()).collect();
        let &[paid, dust, guard, summit, cages] = &all[..] else { return f };
        (f.paid, f.dust) = (paid, dust.min(9999) as u16);
        f.guard.beat = guard.min(3) as u8;
        f.guard.shed = [9.0; 3];
        if f.guard.beat == 3 {
            f.guard.mode = Big::Beaten(9.0);
        }
        f.summit.beat = if summit >= 3 { 3 } else { summit.min(1) as u8 };
        f.cages = [cages & 1 != 0, cages & 2 != 0 && f.guard.beat < 3];
        f
    }

    #[cfg(test)]
    pub fn beat_all(&mut self) {
        self.guard.beat = 3;
        self.guard.mode = Big::Beaten(9.0);
        self.summit.beat = 3;
        self.cages = [false; 2];
    }
}

/// The bubble that falls from the small jelly `k` now: one every 2.8 s.
pub fn bubble(k: usize, time: f32) -> Option<P> {
    const EVERY: f32 = 2.8;
    let turn = time + k as f32 * 0.9;
    let t = turn.rem_euclid(EVERY);
    if t > 1.05 {
        return None;
    }
    let p = jelly(k, time - t);
    Some((p.0, p.1, p.2 - 0.3 - 4.2 * t * t))
}

/// The two bugs of the summit: over its court as steps to the third frog, and once it is beaten over the last chasm.
pub fn guides(won: bool) -> [P; 2] {
    if won { [(8.0, -8.0, 20.0), (8.0, -14.0, 24.0)] } else { [(-25.1, -59.2, 92.0), (-21.4, -61.8, 93.2)] }
}

/// How the crown of a guide sways.
pub fn sway(k: usize, time: f32) -> (f32, f32) {
    let a = time * 1.1 + k as f32 * 1.7;
    (0.10 * a.sin(), 0.06 * (a * 2.0).sin() * TAU / 6.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gorge_works::Works;

    const DT: f32 = 1.0 / 60.0;

    fn body(here: P) -> Body {
        Body { here, v: (0.0, 0.0), vy: 0.0, form: Form::Ink, air: false, strip: None, carried: false, sprint: false, jump_held: false }
    }

    fn run(f: &mut Foes, b: &Body, seconds: f32) -> Vec<Act> {
        let mut works = Works::new();
        (0..(seconds / DT) as usize).flat_map(|_| f.step(DT, b, &[], &mut works, &mut |_| {})).collect()
    }

    fn over(at: P, top: f32, form: Form) -> Body {
        Body { here: (at.0, at.1, at.2 + top), vy: -6.0, air: true, form, ..body(at) }
    }

    #[test]
    fn a_turtle_warns_before_it_charges() {
        let mut f = Foes::new();
        let (x, z, y) = TURTLES[2];
        let b = body((x + 2.6, z - 1.6, y));
        let acts = run(&mut f, &b, PAWS - 0.05);
        assert!(!acts.iter().any(|a| matches!(a, Act::Knock(..))) && matches!(f.turtles[2].mode, Turtle::Paws(_)));
        let acts = run(&mut f, &b, 1.2);
        assert_eq!(acts.iter().filter(|a| matches!(a, Act::Knock(..))).count(), 1, "once, and then it leaves him alone");
    }

    #[test]
    fn only_ink_turns_a_turtle_over() {
        for (form, lies) in [(Form::Water, false), (Form::Ink, true)] {
            let mut f = Foes::new();
            let acts = run(&mut f, &over(TURTLES[0], 0.7, form), DT * 1.5);
            assert_eq!(acts.contains(&Act::Bounce(HOP)), lies);
            assert_eq!(acts.iter().any(|a| matches!(a, Act::Slip(..))), !lies);
            assert_eq!(matches!(f.turtles[0].mode, Turtle::Lies(_)), lies);
            assert_eq!(f.dust, if lies { 6 } else { 0 });
        }
    }

    #[test]
    fn a_kicked_shell_stays_on_the_road_and_breaks_the_cage() {
        for turn in 0..12 {
            let mut f = Foes::new();
            f.turtles[2].mode = Turtle::Lies(0.0);
            let a = turn as f32 * TAU / 12.0;
            let at = f.turtles[2].at;
            assert!(f.kick((at.0 - a.cos(), at.1 - a.sin(), at.2), 1.4, &mut |_| {}));
            for _ in 0..240 {
                run(&mut f, &body((0.0, 0.0, 0.0)), DT * 1.5);
                let p = f.turtles[2].at;
                assert!(road(p.0, p.1, p.2).is_some() && (p.2 - 6.0).abs() < 3.0, "{turn}: {p:?}");
            }
        }
        let mut f = Foes::new();
        let cage = CAGES[0].1;
        let at = f.turtles[2].at;
        let (x, z) = towards(at, cage);
        f.turtles[2].mode = Turtle::Lies(0.0);
        f.kick((at.0 - x, at.1 - z, at.2), 1.4, &mut |_| {});
        run(&mut f, &body((0.0, 0.0, 0.0)), 1.0);
        assert!(!f.cages[0]);
    }

    /// As in chapter 1: a shell comes back from another turtle, from Hero, a frog and the guard, whoever is first in the list.
    #[test]
    fn a_shell_springs_back_here_too() {
        let far = body((0.0, 0.0, 0.0));
        let (x, z, y) = COURT;
        for (s, o) in [(4, 5), (5, 4)] {
            for lies in [false, true] {
                let mut f = Foes::new();
                f.guard.beat = 3;
                f.guard.mode = Big::Beaten(9.0);
                f.turtles[o].at = (x + 1.0, z, y);
                f.turtles[o].mode = if lies { Turtle::Lies(0.0) } else { Turtle::Rests(0.0) };
                f.turtles[s].at = (x - 3.0, z, y);
                (f.turtles[s].mode, f.turtles[s].v) = (Turtle::Slides, (KICKED, 0.0));
                run(&mut f, &far, 0.55);
                assert!(f.turtles[s].v.0 < -3.0 && f.turtles[o].v.0 > 5.0, "{:?} and {:?}", f.turtles[s], f.turtles[o]);
                assert_eq!(f.turtles[o].mode, Turtle::Slides);
            }
        }
        // Hero in its way
        let mut f = Foes::new();
        f.guard.beat = 3;
        f.guard.mode = Big::Beaten(9.0);
        f.turtles[5].at = (x, z - 5.0, y);
        f.turtles[4].at = (x - 3.0, z, y);
        (f.turtles[4].mode, f.turtles[4].v) = (Turtle::Slides, (KICKED, 0.0));
        let acts = run(&mut f, &body((x + 1.0, z, y)), 0.55);
        assert!(f.turtles[4].v.0 < -3.0 && acts.iter().any(|a| matches!(a, Act::Nudge(vx, _) if *vx > 1.0)), "{:?}", f.turtles[4]);
        assert!(!acts.iter().any(|a| matches!(a, Act::Knock(..))));
        // And the guard, who is dazed by it
        let mut f = Foes::new();
        f.guard.mode = Big::Rests(-5.0);
        f.turtles[4].at = (x - 3.5, z, y);
        (f.turtles[4].mode, f.turtles[4].v) = (Turtle::Slides, (KICKED, 0.0));
        run(&mut f, &body((x, z + 6.0, y)), 0.35);
        assert!(f.turtles[4].v.0 < -3.0 && matches!(f.guard.mode, Big::Dazed(_)), "{:?} {:?}", f.turtles[4], f.guard.mode);
    }

    #[test]
    fn a_frog_blows_water_away_and_ink_hardly() {
        let mut push = vec![];
        for form in [Form::Water, Form::Ink] {
            let mut f = Foes::new();
            let (x, z, y) = FROGS[0];
            let acts = run(&mut f, &Body { form, ..body((x - 4.0, z + 1.0, y)) }, 2.0 * ROUND);
            push.push(acts.iter().map(|a| if let Act::Gust(x, z) = a { x.hypot(*z) * DT } else { 0.0 }).sum::<f32>());
        }
        assert!(push[0] > 8.0 && push[1] < 1.0, "{push:?}");
    }

    #[test]
    fn the_bamboo_guard_falls_in_three_beats_only() {
        let mut f = Foes::new();
        // Straight on top of him, or down the race too early, does nothing.
        run(&mut f, &body((114.0, -44.5, 72.0)), 0.2);
        let at = f.guard.at;
        run(&mut f, &over(at, 1.6, Form::Ink), DT * 1.5);
        run(&mut f, &Body { carried: true, ..body(at) }, 0.1);
        assert_eq!(f.guard.beat, 0);
        // Behind a pillar: he runs into it.
        let behind = |p: P| {
            let (x, z) = towards(COURT, p);
            body((p.0 + x * 1.3, p.1 + z * 1.3, p.2))
        };
        for _ in 0..(12.0 / DT) as usize {
            run(&mut f, &behind(PILLARS[0]), DT * 1.5);
            if f.guard.beat > 0 {
                break;
            }
        }
        assert!(matches!(f.guard.mode, Big::Dazed(_)) && f.guard.beat == 1 && !f.runs());
        let at = f.guard.at;
        run(&mut f, &over(at, 1.6, Form::Water), DT * 1.5);
        assert_eq!(f.guard.beat, 1, "water only bounces off");
        run(&mut f, &over(at, 1.6, Form::Ink), DT * 1.5);
        assert!(f.guard.beat == 2 && f.runs() && f.cages[1]);
        let at = f.guard.at;
        run(&mut f, &Body { carried: true, form: Form::Water, ..body(at) }, 0.1);
        assert!(f.has_won_court() && !f.cages[1]);
    }

    #[test]
    fn the_three_frogs_want_the_wind_turned_first() {
        let mut f = Foes::new();
        let inside = body((-28.0, -60.0, 88.0));
        run(&mut f, &inside, 8.0);
        assert_eq!(f.summit.beat, 0);
        run(&mut f, &over(FROGS[THIRD], 0.9, Form::Ink), DT * 1.5);
        assert_eq!(f.summit.beat, 0, "the third keeps its breath");
        assert_eq!(f.turn_sail(SAIL, Form::Water), Some(false));
        for _ in 0..SAIL_AIM {
            assert_eq!(f.turn_sail(SAIL, Form::Ink), Some(true));
            run(&mut f, &inside, 0.6);
        }
        run(&mut f, &inside, 4.0);
        assert_eq!(f.summit.beat, 1);
        let up = run(&mut f, &Body { jump_held: true, ..over(FROGS[FIRST], 0.9, Form::Ink) }, DT * 1.5);
        assert!(up.contains(&Act::Bounce(FROG_SPRING)) && f.is_flat(FROGS[FIRST]));
        run(&mut f, &over(FROGS[THIRD], 0.9, Form::Ink), DT * 1.5);
        assert!(f.has_won_summit() && f.is_flat((-22.0, -63.0, 88.0)));
    }

    #[test]
    fn beaten_stays_beaten_after_loading() {
        let mut f = Foes::new();
        f.beat_all();
        (f.paid, f.dust) = (0b1011, 77);
        let back = Foes::from_text(&f.to_text());
        assert_eq!(back.to_text(), f.to_text());
        assert!(back.has_won_court() && back.has_won_summit() && back.dust == 77);
        assert_eq!(Foes::from_text("x").to_text(), Foes::new().to_text());
    }
}
