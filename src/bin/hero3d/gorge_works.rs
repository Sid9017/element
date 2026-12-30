//! The works of the gorge that remember what was done to them: dials that send water somewhere, the lock and its raft,
//! pillars and the basket, balls, scales, the leaf that pours, the chimes of the deep hall and those of the summit, the
//! six rings, and the doors. Nothing here can be spoilt for good: whatever goes wrong can be done again.
use super::{
    adhesion::{HALF_DRY, UNDER_LEAVES},
    hydro_surge::PONDS,
    sim::Form,
    sound::Sfx,
    waterfall_climb::faces,
    world_spec::smooth,
    wpe::{self, DynamicClass, Mover},
    world_spec_ch2::{gorge, How, Link, LEAVES, LIFTS, P, STRETCHES},
};

/// Hero and a ball as the physics engine sees them.
pub fn hero_at(here: P, v: (f32, f32)) -> Mover {
    Mover { class: DynamicClass::Hero, x: here.0, z: here.1, y: here.2, vx: v.0, vz: v.1, radius: 0.40, height: 1.0 }
}

fn ball_at(p: P, v: (f32, f32)) -> Mover {
    Mover { class: DynamicClass::Ball, x: p.0, z: p.1, y: p.2, vx: v.0, vz: v.1, radius: BALL, height: 2.0 * BALL }
}

fn level(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn mix(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// What the works have to know about Hero.
pub struct Hand {
    pub here: P,
    pub stands: bool,
    pub form: Form,
    /// The wet surface he hangs from.
    pub strip: Option<usize>,
    /// He rushes along it.
    pub dash: bool,
    pub v: (f32, f32),
    /// The leaf or lift under his feet.
    pub mover: Option<usize>,
}

// ---------------------------------------------------------------------------------------------------------------- M04

/// East over the bridge, west over the skylight. The first quarter turn sends the water where it is needed.
pub const DIALS: [P; 2] = [(105.1, 83.7, 16.0), (-76.0, 62.0, 4.5)];
pub const EAST: usize = 0;
pub const WEST: usize = 1;
/// The dial turns, and then the water takes its time to get there.
pub const DIAL_TURNS: f32 = 0.45;
const WATER_RUNS: f32 = 0.9;

#[derive(Clone, Copy)]
pub struct Dial {
    /// Quarter turns: 0 the old way, 1 to the works, 2 to a pool, 3 shut.
    pub at: u8,
    pub since: f32,
}

impl Dial {
    pub fn turn(&mut self, on: bool) {
        *self = Self { at: (self.at + if on { 1 } else { 3 }) % 4, since: 0.0 };
    }

    pub fn flows(&self) -> bool {
        self.at == 1 && self.since >= DIAL_TURNS + WATER_RUNS
    }
}

// ---------------------------------------------------------------------------------------------------------------- M02

/// The handle of the lower gate on the bank, that of the upper gate within reach from the raft, and one more for the
/// lower gate up on the landing, which brings the raft back.
pub const LOW: P = (104.9, 78.2, 16.0);
pub const HIGH: P = (102.0, 75.0, 16.0);
pub const LOW_FROM_ABOVE: P = (104.2, 68.6, 19.8);
/// Two chambers of 1.9 m, 1.6 s each.
pub const LOCK_FULL: f32 = 3.8;
const LOCK_RISES: f32 = 1.9 / 1.6;

pub struct Lock {
    pub low_open: bool,
    pub high_open: bool,
    pub level: f32,
}

// ---------------------------------------------------------------------------------------------------------- M03, M19

pub struct Lift {
    /// `0..=1` of its way up.
    pub t: f32,
    wait: f32,
    empty: f32,
    /// Someone upstairs has asked for it.
    pub called: bool,
}

const PILLAR_WAITS: f32 = 0.7;
const PILLAR_RISES: f32 = 1.5;
const PILLAR_STAYS: f32 = 3.0;
const BASKET_WAITS: f32 = 0.5;
const BASKET_SPEED: f32 = 4.0;
const BASKET_STAYS: f32 = 6.0;
/// The lever beside the upper station.
pub const CALL: P = (-58.3, -28.2, 68.0);

/// Whether water drives the pillar `n`.
pub fn runs(world: &super::gorge_world::Greybox, n: usize) -> bool {
    match STRETCHES[lift(n).stretch].name {
        "E-02" => world.works.mill,
        "W-02" => world.latches[1] >= super::gorge_world::LATCH_SWINGS,
        _ => true,
    }
}

pub fn lift(n: usize) -> &'static Link {
    &gorge().links[gorge().lifts[n]]
}

// ---------------------------------------------------------------------------------------------------------------- M21

pub struct Track {
    /// The groove; the ball never leaves it.
    pub way: &'static [P],
}

pub const TRACKS: [Track; 3] = [
    // Over the edge of the bridge onto the bamboo that stops up the lower channel
    Track { way: &[(118.25, 90.2, 16.0), (114.6, 88.7, 16.0), (113.3, 89.5, 16.0)] },
    // Down the wind cave onto the pan of the scale
    Track { way: &[(-28.0, 1.0, 42.0), (-32.3, -2.65, 42.0), (-35.8, -7.1, 42.0)] },
    // Up to the pendant of the middle chime
    Track { way: &[(-3.14, -77.0, 96.0), (0.05, -79.47, 96.0), (3.46, -80.42, 96.0)] },
];
pub const BRIDGE_BALL: usize = 0;
pub const CAVE_BALL: usize = 1;
pub const SUMMIT_BALL: usize = 2;
pub const BALL: f32 = 0.55;
/// What the first ball breaks lies so deep below the bridge.
pub const PLUG: P = (113.3, 89.7, 9.0);

pub struct Ball {
    /// Metres along its groove.
    pub s: f32,
    pub v: f32,
    /// Seconds since it lies at its end for good.
    pub home: f32,
}

impl Track {
    pub fn length(&self) -> f32 {
        self.way.windows(2).map(|w| level(w[0], w[1])).sum()
    }

    /// Where the ball is after `s` metres, and which way the groove leads there.
    pub fn at(&self, s: f32) -> (P, (f32, f32)) {
        let mut left = s.max(0.0);
        for (k, w) in self.way.windows(2).enumerate() {
            let long = level(w[0], w[1]);
            if left <= long || k + 2 == self.way.len() {
                return (mix(w[0], w[1], (left / long).min(1.0)), ((w[1].0 - w[0].0) / long, (w[1].1 - w[0].1) / long));
            }
            left -= long;
        }
        unreachable!("a groove has two ends")
    }
}

// ---------------------------------------------------------------------------------------------------------------- M20

/// In the ravine, in the wind cave, before the north gate.
pub const SCALES: [P; 3] = [(-84.0, -37.0, 36.0), (-35.8, -7.1, 42.0), (9.2, 12.6, 16.0)];
pub const RAVINE: usize = 0;
pub const CAVE: usize = 1;
pub const GATE_SCALE: usize = 2;
/// So fast ink has to come down on it. One jump on the spot does not do.
pub const HEAVY: f32 = 7.0;
/// And so long a weight has to lie there.
const RESTS: f32 = 0.6;

// ------------------------------------------------------------------------------------------------------- M17 at X-01

/// The ring of the side gate, which the scale before the north gate lays bare.
pub const SIDE_GATE: P = (9.4, 1.4, 16.0);
/// The wind brings the last sprite to the tongue of rock so long after he has pulled.
pub const BROUGHT: f32 = 1.4;

// ---------------------------------------------------------------------------------------------------------------- M12

/// The leaf that pours, counted among the leaves, and where it gives way: over there, seen from its middle.
pub const BUCKET: usize = 7;
const BUCKET_TIP: (f32, f32) = (0.41, -0.91);
const BUCKET_HOLDS: f32 = 0.45;
const POUR_FALLS: f32 = 0.6;

// ---------------------------------------------------------------------------------------------------------------- M11

pub const HALL: usize = 3;
/// Three stalactites that ring, and the big jelly that hangs between them.
pub const CHIMES: [(f32, f32); 3] = [(-105.5, -53.2), (-110.1, -52.8), (-110.8, -57.5)];
pub const MOTHER: P = (-108.6, -54.5, 30.0);
pub const ROUNDS: u8 = 3;
/// From the first chime to the third.
const ONE_BREATH: f32 = 4.0;
/// She falls, lies there with her belly up, and swims back to the ceiling.
pub const SHE_FALLS: f32 = 0.7;
const BELLY_UP: f32 = 2.5;
const SHE_RISES: f32 = 1.2;

// ---------------------------------------------------------------------------------------------------------------- C03

/// Small jellies cruise over wet ceilings: `(strip, where they begin)`. Rushed at, one bursts into dew.
pub const JELLIES: [(usize, f32); 6] = [(0, 0.0), (0, 3.0), (UNDER_LEAVES + 1, 0.0), (UNDER_LEAVES + 3, 2.0), (HALL, 0.0), (HALL, 3.0)];
const JELLY_BACK: f32 = 8.0;

pub fn jelly(k: usize, time: f32) -> P {
    let (strip, first) = JELLIES[k];
    let (a, b, half) = super::adhesion::surface(strip);
    let long = level(a, b);
    let y = a.2 - 0.35;
    if long < 0.1 {
        let turn = first + time * 1.1;
        return (a.0 + 0.8 * turn.cos(), a.1 + 0.8 * turn.sin(), y);
    }
    // 1.8 m a second at most
    let u = 0.5 + 0.42 * (first + time * 1.8 / (0.42 * long)).sin();
    let side = 0.45 * half * if k % 2 == 0 { 1.0 } else { -1.0 };
    let (dx, dz) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
    (a.0 + (b.0 - a.0) * u - dz * side, a.1 + (b.1 - a.1) * u + dx * side, y)
}

// ---------------------------------------------------------------------------------------------------------- M16, M18

/// The two sails of the summit court, and where the wind has to blow for each to reach its chime.
pub const SAILS: [P; 2] = [(-2.18, -81.15, 96.0), (3.33, -72.32, 96.0)];
pub const AIM: [u8; 2] = [1, 3];
pub const SAIL_TURNS: f32 = 0.5;
/// Left, right and in the middle.
pub const BELLS: [P; 3] = [(2.12, -83.13, 96.0), (7.0, -75.33, 96.0), (4.16, -80.62, 96.0)];
/// The middle one swings on so long after the ball has struck it.
const RINGS_ON: f32 = 8.0;
/// All three have to sound together so long.
pub const TOGETHER: f32 = 6.0;

/// Stone doors across a road: `(where, along the road, half width)`.
pub const DOORS: [(P, (f32, f32), f32); 2] = [((7.8, -81.2, 96.0), (0.848, -0.53), 1.8), ((-113.9, -62.4, 31.1), (-0.588, -0.809), 2.0)];
pub const SUMMIT_DOOR: usize = 0;
pub const HALL_DOOR: usize = 1;
pub const DOOR_SINKS: f32 = 0.8;

// ---------------------------------------------------------------------------------------------------------------- #14

pub const TRIAL: f32 = 22.0;

/// Six rings of down: `(middle, reach)`.
pub fn rings() -> [(P, f32); 6] {
    let fall = faces().last().expect("the last fall is the one over the snow");
    [
        (fall.place(0.0, 1.6), 1.7),
        (fall.place(0.0, 9.0), 1.7),
        ((41.5, -76.5, 94.7), 1.3),
        ((46.6, -68.7, 95.4), 1.5),
        // Under the second leaf: whoever runs over it misses this one.
        ((52.0, -63.0, 93.1), 0.85),
        ((56.0, -59.0, 93.9), 1.5),
    ]
}

pub struct Works {
    pub time: f32,
    pub dials: [Dial; 2],
    pub lock: Lock,
    /// The upper chamber was full once: the wheel of the pillar behind it turns.
    pub mill: bool,
    pub lifts: Vec<Lift>,
    pub balls: [Ball; 3],
    /// Seconds something heavy lies on each scale, and whether its latch has sprung for good.
    pub weight: [f32; 3],
    pub sprung: [bool; 3],
    pub side_gate: f32,
    held: f32,
    /// Seconds since the leaf has poured, 0 while it is full.
    pub poured: f32,
    pub lit: [bool; 3],
    breath: f32,
    /// Seconds since each stalactite was struck, and since she was shaken off.
    pub swing: [f32; 3],
    pub shaken: f32,
    pub rounds: u8,
    /// Seconds until each small jelly is back.
    pub gone: [f32; JELLIES.len()],
    pub sails: [(u8, f32); 2],
    /// Seconds since the ball struck the middle bell.
    pub struck: f32,
    pub together: f32,
    /// How far each door has sunk, in seconds.
    pub doors: [f32; 2],
    /// How many rings he has, and how much time is left; `true` once he had them all.
    pub ring: usize,
    pub left: f32,
    pub crowned: bool,
    /// Something was pulled that is still held fast.
    pub shake: f32,
}

/// What the works do to him.
#[derive(Default)]
pub struct Answer {
    /// A jelly has soaked the ceiling round him, or thrown him back by so much.
    pub soaked: bool,
    pub thrown: Option<(f32, f32)>,
}

impl Works {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            dials: [Dial { at: 0, since: 9.0 }; 2],
            lock: Lock { low_open: true, high_open: false, level: 0.0 },
            mill: false,
            lifts: (0..LIFTS).map(|_| Lift { t: 0.0, wait: 0.0, empty: 0.0, called: false }).collect(),
            balls: [0.0; 3].map(|s| Ball { s, v: 0.0, home: 0.0 }),
            weight: [0.0; 3],
            sprung: [false; 3],
            side_gate: 0.0,
            held: 0.0,
            poured: 0.0,
            lit: [false; 3],
            breath: 0.0,
            swing: [9.0; 3],
            shaken: 0.0,
            rounds: 0,
            gone: [0.0; JELLIES.len()],
            sails: [(0, SAIL_TURNS); 2],
            struck: 99.0,
            together: 0.0,
            doors: [0.0; 2],
            ring: 0,
            left: 0.0,
            crowned: false,
            shake: 0.0,
        }
    }

    /// How far a lift has risen.
    pub fn risen(&self, n: usize) -> f32 {
        let l = lift(n);
        match l.how {
            How::Lock => self.lock.level,
            How::Pillar => (l.to.2 - l.from.2) * smooth(0.0, 1.0, self.lifts[n].t),
            _ => (l.to.2 - l.from.2) * self.lifts[n].t,
        }
    }

    /// Whether the stopper below the bridge is broken: only then has the lock water.
    pub fn is_unplugged(&self) -> bool {
        self.balls[BRIDGE_BALL].home > 0.9
    }

    pub fn has_lock_water(&self) -> bool {
        self.is_unplugged() && self.dials[EAST].flows()
    }

    /// Seconds the arch over the ravine stays wet.
    pub fn arch_wet(&self) -> f32 {
        if self.poured > POUR_FALLS { (POUR_FALLS + HALF_DRY - self.poured).max(0.0) } else { 0.0 }
    }

    /// Whether something heavy holds that scale down now.
    pub fn is_down(&self, scale: usize) -> bool {
        self.sprung[scale] || self.weight[scale] >= RESTS
    }

    pub fn rings_now(&self) -> [bool; 3] {
        let blown = |k: usize| self.sails[k] == (AIM[k], SAIL_TURNS);
        [blown(0), blown(1), self.struck < RINGS_ON]
    }

    pub fn is_shut(&self, door: usize) -> bool {
        self.doors[door] < DOOR_SINKS
    }

    /// She lies on her back in the pool.
    pub fn shows_belly(&self) -> bool {
        (SHE_FALLS..SHE_FALLS + BELLY_UP).contains(&self.shaken)
    }

    /// How high above the water she is.
    pub fn mother_height(&self) -> f32 {
        const HANGS: f32 = 4.4;
        match self.shaken {
            t if t <= 0.0 => HANGS,
            t if t < SHE_FALLS => HANGS * (1.0 - (t / SHE_FALLS).powi(2)),
            t => HANGS * smooth(SHE_FALLS + BELLY_UP, SHE_FALLS + BELLY_UP + SHE_RISES, t),
        }
    }

    /// Ink comes down at `(x, z, y)` with that speed.
    pub fn slam(&mut self, here: P, speed: f32, play: &mut impl FnMut(Sfx)) {
        for (k, scale) in SCALES.iter().enumerate() {
            if speed >= HEAVY && level(*scale, here) < 0.95 && (scale.2 - here.2).abs() < 0.6 && k != CAVE && !self.sprung[k] {
                self.sprung[k] = true;
                play(Sfx::StandingStone);
            }
        }
        if speed >= HEAVY && self.shows_belly() && level(MOTHER, here) < 1.5 && (here.2 - MOTHER.2).abs() < 1.2 && self.rounds < ROUNDS {
            self.rounds += 1;
            self.shaken = SHE_FALLS + BELLY_UP;
            play(Sfx::BeetleStun);
        }
    }

    /// The button beside one of the works; `None` if none of them is within reach.
    pub fn press(&mut self, h: &Hand, play: &mut impl FnMut(Sfx)) -> Option<()> {
        let near = |p: P, reach: f32| level(p, h.here) < reach && (p.2 - h.here.2).abs() < 0.8;
        for (k, at) in DIALS.iter().enumerate() {
            if near(*at, 1.6) {
                // From the north side it turns back.
                self.dials[k].turn(h.here.1 >= at.1 - 0.4);
                play(Sfx::LogSeesaw);
                return Some(());
            }
        }
        // On the raft the nearer handle is that of the upper gate.
        let high = level((HIGH.0, HIGH.1, 0.0), (h.here.0, h.here.1, 0.0)) < 1.7 && (h.here.2 - HIGH.2 - self.lock.level).abs() < 0.8;
        if high && h.mover == Some(LEAVES) {
            self.lock.high_open = !self.lock.high_open;
        } else if near(LOW, 1.5) || near(LOW_FROM_ABOVE, 1.5) {
            self.lock.low_open = !self.lock.low_open;
        } else if near(CALL, 1.5) {
            self.lifts[LIFTS - 1].called = true;
        } else if near(SIDE_GATE, 1.6) && self.side_gate == 0.0 {
            if self.sprung[GATE_SCALE] {
                self.side_gate = 0.01;
            } else {
                self.shake = 0.4;
            }
        } else if let Some(k) = SAILS.iter().position(|&s| near(s, 1.7)) {
            // Only ink stands firm enough to turn it.
            if h.form == Form::Ink && self.sails[k].1 >= SAIL_TURNS {
                self.sails[k] = ((self.sails[k].0 + 1) % 4, 0.0);
            } else {
                self.shake = 0.4;
            }
        } else {
            return None;
        }
        play(Sfx::SwitchClick);
        Some(())
    }

    /// `north`: the second latch has given the pillars their water. `wind`: the sail on the ridge blows on the basket.
    pub fn step(&mut self, dt: f32, h: &Hand, north: bool, wind: bool, play: &mut impl FnMut(Sfx)) -> Answer {
        self.time += dt;
        self.shake = (self.shake - dt).max(0.0);
        for d in &mut self.dials {
            d.since += dt;
        }
        self.fill_lock(dt);
        self.raise(dt, h, north, wind);
        self.roll(dt, h, play);
        for (k, scale) in SCALES.iter().enumerate() {
            let ball = k == CAVE && self.balls[CAVE_BALL].home > 0.0;
            // His own weight does it as well, as long as he stands there as ink.
            let ink = k == CAVE && h.stands && h.form == Form::Ink && level(*scale, h.here) < 0.75 && (scale.2 - h.here.2).abs() < 0.5;
            self.weight[k] = if ball || ink { self.weight[k] + dt } else { 0.0 };
        }
        if self.side_gate > 0.0 {
            self.side_gate += dt;
        }
        self.pour(dt, h, play);
        self.ring_bells(dt, play);
        self.run_trial(dt, h, play);
        self.shake_hall(dt, h, play);
        self.meet_jellies(dt, h, play)
    }

    fn fill_lock(&mut self, dt: f32) {
        let water = self.has_lock_water();
        let lock = &mut self.lock;
        if lock.low_open {
            lock.level = (lock.level - 2.0 * LOCK_RISES * dt).max(0.0);
        } else if lock.high_open && water {
            lock.level = (lock.level + LOCK_RISES * dt).min(LOCK_FULL);
        }
        self.mill |= lock.level >= LOCK_FULL - 0.02;
    }

    fn raise(&mut self, dt: f32, h: &Hand, north: bool, wind: bool) {
        for (n, l) in self.lifts.iter_mut().enumerate() {
            let link = lift(n);
            let basket = link.how == How::Basket;
            let runs = match link.how {
                How::Lock => continue,
                How::Basket => wind,
                _ => match STRETCHES[link.stretch].name {
                    "E-02" => self.mill,
                    "W-02" => north,
                    _ => true,
                },
            };
            let (waits, rises, stays) = if basket {
                (BASKET_WAITS, (link.to.2 - link.from.2) / BASKET_SPEED, BASKET_STAYS)
            } else {
                (PILLAR_WAITS, PILLAR_RISES, PILLAR_STAYS)
            };
            let on = h.mover == Some(LEAVES + n);
            l.empty = if on { 0.0 } else { l.empty + dt };
            l.wait = if on && runs || l.t > 0.0 { l.wait + dt } else { 0.0 };
            l.called &= runs && l.t < 1.0;
            if !runs {
                // Without its water or wind it comes down slowly.
                l.t = (l.t - 0.5 * dt / rises).max(0.0);
            } else if l.called || l.wait >= waits && l.empty < stays {
                l.t = (l.t + dt / rises).min(1.0);
                if l.called {
                    l.empty = 0.0;
                }
            } else if l.empty >= stays {
                l.t = (l.t - dt / rises).max(0.0);
            }
        }
    }

    fn roll(&mut self, dt: f32, h: &Hand, play: &mut impl FnMut(Sfx)) {
        for (k, ball) in self.balls.iter_mut().enumerate() {
            if ball.home > 0.0 {
                ball.home += dt;
                continue;
            }
            let track = &TRACKS[k];
            let (p, (tx, tz)) = track.at(ball.s);
            // He leans on it: what counts is where his next step would take him.
            let next = (h.here.0 + h.v.0 * dt, h.here.1 + h.v.1 * dt, h.here.2);
            let (mut him, mut stone) = (hero_at(next, h.v), ball_at(p, (tx * ball.v, tz * ball.v)));
            if wpe::contact(&mut him, &mut stone, dt).is_some() {
                // The groove lets it go one way only.
                ball.v = stone.vx * tx + stone.vz * tz;
            }
            let slow = 1.7 * dt;
            ball.v = if ball.v.abs() < slow { 0.0 } else { ball.v - slow * ball.v.signum() };
            ball.s += ball.v * dt;
            let long = track.length();
            if ball.s <= 0.0 {
                (ball.s, ball.v) = (0.0, -0.2 * ball.v.min(0.0));
            } else if ball.s >= long - 0.02 {
                ball.s = long;
                if k == SUMMIT_BALL {
                    if ball.v > 0.8 {
                        self.struck = 0.0;
                        play(Sfx::StandingStone);
                    }
                    (ball.s, ball.v) = (long - 0.03, -0.45 * ball.v);
                } else {
                    (ball.v, ball.home) = (0.0, dt);
                    play(if k == BRIDGE_BALL { Sfx::ObstacleSmash } else { Sfx::StoneRoll });
                }
            }
        }
    }

    /// Where he has to be so that he does not stand in a ball or in the shaft of a lift.
    pub fn keep_out(&self, here: P) -> Option<(f32, f32)> {
        let mut him = hero_at(here, (0.0, 0.0));
        for (k, b) in self.balls.iter().enumerate().filter(|(_, b)| b.home == 0.0) {
            wpe::contact(&mut him, &mut ball_at(TRACKS[k].at(b.s).0, (0.0, 0.0)), 0.0);
        }
        for n in 0..LIFTS {
            let (l, up) = (lift(n), self.risen(n));
            let (foot, height) = match l.how {
                How::Basket => (l.from.2 + up - 0.9, 0.28),
                _ => (l.from.2 - 0.3, up - 0.32),
            };
            let radius = if l.how == How::Lock { 1.8 } else { 1.05 };
            if height > 0.27 {
                let mut shaft = Mover { class: DynamicClass::Rooted, x: l.from.0, z: l.from.1, y: foot, vx: 0.0, vz: 0.0, radius, height: height + wpe::GRAZE };
                // From below the basket his head does not count.
                let mut feet = Mover { height: 0.0 + wpe::GRAZE + 0.01, ..him };
                wpe::contact(&mut feet, &mut shaft, 0.0);
                (him.x, him.z) = (feet.x, feet.z);
            }
        }
        ((him.x, him.z) != (here.0, here.1)).then_some((him.x, him.z))
    }

    fn pour(&mut self, dt: f32, h: &Hand, play: &mut impl FnMut(Sfx)) {
        if self.poured > 0.0 {
            self.poured += dt;
            if self.poured > POUR_FALLS + HALF_DRY + 0.4 {
                self.poured = 0.0;
            }
            return;
        }
        let (a, _, _) = super::adhesion::surface(UNDER_LEAVES + BUCKET);
        let out = (h.here.0 - a.0) * BUCKET_TIP.0 + (h.here.1 - a.1) * BUCKET_TIP.1;
        self.held = if h.strip == Some(UNDER_LEAVES + BUCKET) && out > 0.6 { self.held + dt } else { 0.0 };
        if self.held >= BUCKET_HOLDS {
            (self.held, self.poured) = (0.0, dt);
            play(Sfx::WaterBarrier);
        }
    }

    /// How far the leaf that pours has bent, `0..=1`.
    pub fn bend(&self) -> f32 {
        if self.poured > 0.0 { smooth(0.0, 0.4, self.poured) * (1.0 - smooth(3.0, 5.0, self.poured)) } else { 0.35 * self.held / BUCKET_HOLDS }
    }

    /// Where he has to hang to make it pour.
    pub fn tip() -> P {
        let (a, _, _) = super::adhesion::surface(UNDER_LEAVES + BUCKET);
        (a.0 + 1.05 * BUCKET_TIP.0, a.1 + 1.05 * BUCKET_TIP.1, a.2)
    }

    /// The rings start again with the first.
    pub fn give_up_trial(&mut self) {
        if !self.crowned {
            (self.ring, self.left) = (0, 0.0);
        }
    }

    fn ring_bells(&mut self, dt: f32, play: &mut impl FnMut(Sfx)) {
        for s in &mut self.sails {
            s.1 = (s.1 + dt).min(SAIL_TURNS);
        }
        self.struck += dt;
        if self.doors[SUMMIT_DOOR] > 0.0 {
            self.doors[SUMMIT_DOOR] = (self.doors[SUMMIT_DOOR] + dt).min(DOOR_SINKS);
        } else if self.rings_now() == [true; 3] {
            self.together += dt;
            if self.together >= TOGETHER {
                self.doors[SUMMIT_DOOR] = dt;
                play(Sfx::TrialGate);
            }
        } else {
            self.together = 0.0;
        }
        if self.rounds >= ROUNDS {
            self.doors[HALL_DOOR] = (self.doors[HALL_DOOR] + dt).min(DOOR_SINKS);
        }
    }

    fn run_trial(&mut self, dt: f32, h: &Hand, play: &mut impl FnMut(Sfx)) {
        if self.crowned {
            return;
        }
        if self.ring > 0 {
            self.left -= dt;
            if self.left <= 0.0 {
                self.ring = 0;
            }
        }
        let middle = (h.here.0, h.here.1, h.here.2 + 0.35);
        let through = |k: usize| rings().get(k).is_some_and(|(p, r)| level(*p, middle).hypot(p.2 - middle.2) < *r);
        if self.ring != 0 && self.ring < 3 && through(0) {
            // Back at its foot he begins anew.
            (self.ring, self.left) = (1, TRIAL);
        }
        if through(self.ring) {
            if self.ring == 0 {
                self.left = TRIAL;
            }
            play(Sfx::Droplet(self.ring as u8));
            self.ring += 1;
            if self.ring == 6 {
                self.crowned = true;
                play(Sfx::LearnChord);
            }
        }
    }

    fn shake_hall(&mut self, dt: f32, h: &Hand, play: &mut impl FnMut(Sfx)) {
        for t in &mut self.swing {
            *t += dt;
        }
        if self.shaken > 0.0 {
            self.shaken += dt;
            if self.shaken > SHE_FALLS + BELLY_UP + SHE_RISES && self.rounds < ROUNDS {
                self.shaken = 0.0;
            }
            return;
        }
        if self.lit.contains(&true) {
            self.breath += dt;
            if self.breath > ONE_BREATH {
                (self.lit, self.breath) = ([false; 3], 0.0);
            }
        }
        if h.strip == Some(HALL) && h.dash {
            for (k, c) in CHIMES.iter().enumerate() {
                if !self.lit[k] && (c.0 - h.here.0).hypot(c.1 - h.here.1) < 0.95 {
                    (self.lit[k], self.swing[k]) = (true, 0.0);
                    play(Sfx::PadTone(k as u8 * 2));
                }
            }
            if self.lit == [true; 3] {
                (self.lit, self.breath, self.shaken) = ([false; 3], 0.0, dt);
                play(Sfx::BossCore);
            }
        }
    }

    fn meet_jellies(&mut self, dt: f32, h: &Hand, play: &mut impl FnMut(Sfx)) -> Answer {
        let mut answer = Answer::default();
        for k in 0..JELLIES.len() {
            self.gone[k] = (self.gone[k] - dt).max(0.0);
            if self.gone[k] > 0.0 || h.strip != Some(JELLIES[k].0) {
                continue;
            }
            let p = jelly(k, self.time);
            let (dx, dz) = (h.here.0 - p.0, h.here.1 - p.1);
            let d = dx.hypot(dz).max(0.05);
            if d > 0.9 {
                continue;
            }
            if h.dash {
                self.gone[k] = JELLY_BACK;
                answer.soaked = true;
                play(Sfx::SquishBoing);
            } else {
                answer.thrown = Some((dx / d * (0.95 - d), dz / d * (0.95 - d)));
            }
        }
        answer
    }

    /// Everything open and at rest, as after a whole journey.
    #[cfg(test)]
    pub fn open_all(&mut self) {
        self.balls[BRIDGE_BALL] = Ball { s: TRACKS[BRIDGE_BALL].length(), v: 0.0, home: 9.0 };
        self.balls[CAVE_BALL] = Ball { s: TRACKS[CAVE_BALL].length(), v: 0.0, home: 9.0 };
        (self.mill, self.sprung, self.doors, self.rounds, self.side_gate) = (true, [true, false, true], [DOOR_SINKS; 2], ROUNDS, 9.0);
    }

    /// Whatever lasts, as numbers in a row.
    pub fn to_text(&self) -> String {
        let bit = |b: bool| b as u8 as f32;
        let mut all = vec![self.dials[0].at as f32, self.dials[1].at as f32, bit(self.lock.low_open), bit(self.lock.high_open), self.lock.level, bit(self.mill)];
        all.extend(self.balls.iter().flat_map(|b| [b.s, bit(b.home > 0.0)]));
        all.extend(self.sprung.map(bit));
        all.extend([bit(self.side_gate > 0.0), self.rounds as f32, self.sails[0].0 as f32, self.sails[1].0 as f32]);
        all.extend(self.doors.map(|d| bit(d > 0.0)));
        all.push(bit(self.crowned));
        all.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" ")
    }

    /// Anything unreadable leaves the works as they are at the beginning.
    pub fn from_text(text: &str) -> Self {
        let mut w = Self::new();
        let all: Vec<f32> = text.split(' ').filter_map(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
        let &[east, west, low, high, level, mill, a, a_home, b, b_home, c, _, ravine, cave, gate, side, rounds, left, right, summit, hall, crowned] = &all[..] else {
            return w;
        };
        let is = |v: f32| v > 0.5;
        w.dials = [east, west].map(|v| Dial { at: v as u8 % 4, since: 9.0 });
        w.lock = Lock { low_open: is(low), high_open: is(high), level: level.clamp(0.0, LOCK_FULL) };
        w.mill = is(mill);
        for (k, (s, home)) in [(a, is(a_home)), (b, is(b_home)), (c, false)].into_iter().enumerate() {
            let long = TRACKS[k].length();
            w.balls[k] = Ball { s: if home { long } else { s.clamp(0.0, long - 0.03) }, v: 0.0, home: if home { 9.0 } else { 0.0 } };
        }
        w.sprung = [ravine, cave, gate].map(is);
        w.side_gate = if is(side) { 9.0 } else { 0.0 };
        w.rounds = (rounds as u8).min(ROUNDS);
        w.sails = [left, right].map(|v| (v as u8 % 4, SAIL_TURNS));
        w.doors = [summit, hall].map(|v| if is(v) { DOOR_SINKS } else { 0.0 });
        if w.rounds == ROUNDS {
            (w.doors[HALL_DOOR], w.shaken) = (DOOR_SINKS, 9.0);
        }
        w.crowned = is(crowned);
        w
    }
}

/// How far before (`< 0`) or behind the door `(x, z)` lies, if it lies near it. Over the door there is rock.
pub fn at_door(door: usize, (x, z, y): P) -> Option<f32> {
    let (p, (ax, az), half) = DOORS[door];
    let (dx, dz) = (x - p.0, z - p.1);
    (((dz * ax - dx * az).abs() < half + 0.8) && (dx * ax + dz * az).abs() < 2.0 && (-2.5..14.0).contains(&(y - p.2))).then_some(dx * ax + dz * az)
}

/// Whether the bud of the pond with the sprite is close to that place.
pub fn has_pond(at: P) -> bool {
    level(PONDS[1].0, at) < 7.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(here: P) -> Hand {
        Hand { here, stands: true, form: Form::Ink, strip: None, dash: false, v: (0.0, 0.0), mover: None }
    }

    fn run(w: &mut Works, h: &Hand, seconds: f32) {
        for _ in 0..(seconds * 60.0).round() as usize {
            w.step(1.0 / 60.0, h, false, false, &mut |_| {});
        }
    }

    const FAR: P = (0.0, 0.0, 0.0);

    #[test]
    fn the_lock_fills_only_when_all_three_agree() {
        // Stopper, dial, lower gate shut, upper gate open: any one missing, and the raft stays down.
        for missing in 0..5 {
            let mut w = Works::new();
            w.balls[BRIDGE_BALL].home = if missing == 0 { 0.0 } else { 9.0 };
            w.dials[EAST] = Dial { at: if missing == 1 { 2 } else { 1 }, since: 9.0 };
            w.lock.low_open = missing == 2;
            w.lock.high_open = missing != 3;
            run(&mut w, &hand(FAR), 3.3);
            assert_eq!(w.lock.level > 3.75, missing == 4, "without {missing}: {} m", w.lock.level);
            assert_eq!(w.mill, missing == 4);
        }
    }

    #[test]
    fn the_raft_comes_back_and_the_wheel_keeps_turning() {
        let mut w = Works::new();
        (w.lock.level, w.lock.low_open) = (LOCK_FULL, false);
        run(&mut w, &hand(FAR), 0.1);
        w.press(&Hand { here: LOW_FROM_ABOVE, ..hand(FAR) }, &mut |_| {}).unwrap();
        run(&mut w, &hand(FAR), 2.0);
        assert!(w.lock.level == 0.0 && w.mill);
    }

    #[test]
    fn a_ball_rolls_where_it_is_pushed_and_can_be_brought_back() {
        let mut w = Works::new();
        let push = |w: &mut Works, along: f32, seconds: f32| {
            for _ in 0..(seconds * 60.0) as usize {
                let (p, (tx, tz)) = TRACKS[CAVE_BALL].at(w.balls[CAVE_BALL].s);
                let here = (p.0 - tx * 0.9 * along, p.1 - tz * 0.9 * along, p.2);
                w.step(1.0 / 60.0, &Hand { v: (tx * 3.0 * along, tz * 3.0 * along), ..hand(here) }, false, false, &mut |_| {});
            }
        };
        push(&mut w, 1.0, 1.0);
        let there = w.balls[CAVE_BALL].s;
        assert!((2.0..4.5).contains(&there), "{there}");
        push(&mut w, -1.0, 0.6);
        assert!(w.balls[CAVE_BALL].s < there - 1.0);
        assert!(!w.is_down(CAVE));
        push(&mut w, 1.0, 5.0);
        assert!(w.is_down(CAVE), "it rests on the pan");
    }

    #[test]
    fn the_door_wants_three_bells_at_once() {
        let mut w = Works::new();
        w.sails = [(AIM[0], SAIL_TURNS), (0, SAIL_TURNS)];
        w.struck = 0.0;
        run(&mut w, &hand(FAR), 7.0);
        assert!(w.is_shut(SUMMIT_DOOR), "one bell is silent");
        w.sails[1].0 = AIM[1];
        run(&mut w, &hand(FAR), 2.0);
        assert!(w.together == 0.0 && w.is_shut(SUMMIT_DOOR), "the middle one has faded");
        w.struck = 0.0;
        run(&mut w, &hand(FAR), 7.0);
        assert!(!w.is_shut(SUMMIT_DOOR));
    }

    #[test]
    fn three_chimes_in_one_breath_shake_her_off() {
        let ring = |w: &mut Works, k: usize| run(w, &Hand { strip: Some(HALL), dash: true, here: (CHIMES[k].0, CHIMES[k].1, 34.7), ..hand(FAR) }, 0.05);
        let mut w = Works::new();
        w.gone = [99.0; 6];
        ring(&mut w, 0);
        ring(&mut w, 0);
        ring(&mut w, 1);
        assert_eq!(w.shaken, 0.0, "the same one twice does not count");
        run(&mut w, &hand(FAR), 4.1);
        ring(&mut w, 2);
        assert_eq!(w.shaken, 0.0, "too late");
        for round in 1..=ROUNDS {
            (0..3).for_each(|k| ring(&mut w, k));
            w.slam(MOTHER, 9.0, &mut |_| {});
            assert_eq!(w.rounds, round - 1, "she is still falling");
            run(&mut w, &hand(FAR), 1.0);
            w.slam(MOTHER, 5.0, &mut |_| {});
            assert!(w.shows_belly());
            w.slam(MOTHER, 9.0, &mut |_| {});
            assert_eq!(w.rounds, round);
            run(&mut w, &hand(FAR), 5.0);
        }
        assert!(!w.is_shut(HALL_DOOR));
    }

    #[test]
    fn what_was_done_is_still_done_after_loading() {
        let mut w = Works::new();
        w.open_all();
        w.dials[EAST] = Dial { at: 1, since: 9.0 };
        (w.lock.low_open, w.lock.level) = (false, 1.9);
        w.sails[1].0 = 3;
        w.balls[SUMMIT_BALL].s = 2.5;
        w.crowned = true;
        let text = w.to_text();
        let back = Works::from_text(&text);
        assert_eq!(back.to_text(), text);
        assert!(back.is_unplugged() && back.dials[EAST].flows() && !back.is_shut(HALL_DOOR) && back.crowned);
        assert_eq!(Works::from_text("rubbish 1 2").to_text(), Works::new().to_text());
    }
}
