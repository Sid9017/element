//! What makes the long walks worth walking: gates of bamboo that stay up only for a moment after he has left their stone,
//! arms that sweep over the road, mouths of wind, and slopes down which stones come. How each moves him says `wpe`.
use super::{
    gorge_cairns::{roll_on, Rock, FLAT, RADII},
    gorge_foes::{Act, Body, Foes},
    gorge_works::hero_at,
    sound::Sfx,
    world_spec::smooth,
    world_spec_ch2::P,
    wpe::{self, in_lee, Arm, DynamicClass, Gusts, Mover},
};

// ---------------------------------------------------------------------------------------------------------------- gates

pub struct Gate {
    pub stones: &'static [P],
    /// Its middle, the way through, and half its width.
    pub at: P,
    pub way: (f32, f32),
    pub half: f32,
    /// So long each stone stays down after he has left it.
    pub holds: f32,
}

/// Reach of a stone round its middle.
pub const STONE: f32 = 0.75;
/// Half as thick as it is, with him.
const THICK: f32 = 0.6;

/// Between his walk and his sprint over that distance.
const fn holds(metres: f32) -> f32 {
    (metres - STONE) / 4.5
}

pub const GATES: [Gate; 3] = [
    Gate { stones: &[(10.70, 79.48, 4.0)], at: (7.33, 73.58, 4.0), way: (-0.4961, -0.8682), half: 2.5, holds: holds(6.8) },
    Gate { stones: &[(56.085, 47.594, 10.0)], at: (56.92, 53.435, 10.0), way: (0.1414, 0.98995), half: 2.1, holds: holds(5.9) },
    // Both stones have to be down at once.
    Gate { stones: &[(-41.82, 52.31, -6.0), (-43.31, 50.82, -6.0)], at: (-47.515, 56.515, -6.0), way: (-0.7071, 0.7071), half: 2.2, holds: holds(7.0) + 0.6 },
];

impl Gate {
    /// How far before (`< 0`) or behind it something lies, if it lies in that lane. Nobody jumps over it.
    pub fn along(&self, (x, z, y): P, reach: f32) -> Option<f32> {
        let (dx, dz) = (x - self.at.0, z - self.at.1);
        let ahead = dx * self.way.0 + dz * self.way.1;
        ((dz * self.way.0 - dx * self.way.1).abs() < self.half + 0.8 && ahead.abs() < reach && (-2.0..9.0).contains(&(y - self.at.2))).then_some(ahead)
    }
}

pub struct GateState {
    /// Seconds each stone still stays down.
    pub left: [f32; 2],
    /// `0..=1`
    pub up: f32,
    /// He has been through: it stays up.
    pub done: bool,
}

// ----------------------------------------------------------------------------------------------------------------- arms

pub struct Sweeper {
    pub at: P,
    /// Along the road.
    pub way: (f32, f32),
    pub reach: f32,
    pub arms: usize,
    pub turns: f32,
}

pub const SWEEPERS: [Sweeper; 5] = [
    Sweeper { at: (8.25, 63.0, 4.0), way: (-0.5039, -0.8638), reach: 2.4, arms: 1, turns: 1.7 },
    Sweeper { at: (132.16, 9.79, 34.0), way: (-0.4961, -0.8682), reach: 1.65, arms: 2, turns: 1.9 },
    // In the wind before the court of bamboo
    Sweeper { at: (124.75, -34.16, 72.0), way: (-0.8321, -0.5547), reach: 1.85, arms: 1, turns: 1.9 },
    Sweeper { at: (-44.6, -23.5, 52.0), way: (-0.9899, -0.1414), reach: 1.85, arms: 2, turns: -2.3 },
    // Between the ball and the springboard
    Sweeper { at: (109.55, 84.22, 16.0), way: (-0.8682, -0.4961), reach: 1.75, arms: 1, turns: 1.8 },
];
/// The one that stands in the wind of the mouth with that number.
pub const WINDY: (usize, usize) = (2, 1);
const POST: f32 = 0.22;
const POST_TOP: f32 = 0.9;

impl Sweeper {
    pub fn arm(&self, n: usize, time: f32) -> Arm {
        let angle = self.turns * time + n as f32 * std::f32::consts::TAU / self.arms as f32;
        Arm { post: (self.at.0, self.at.1), reach: self.reach, angle: angle.rem_euclid(std::f32::consts::TAU), turns: self.turns }
    }
}

// ----------------------------------------------------------------------------------------------------------------- wind

pub struct Mouth {
    /// From the end he comes from to the end the wind comes from.
    pub from: P,
    pub to: P,
    pub half: f32,
    pub rocks: &'static [(f32, f32)],
}

pub const MOUTHS: [Mouth; 3] = [
    Mouth { from: (130.4, -20.7, 72.0), to: (133.7, -26.5, 72.0), half: 1.9, rocks: &[(132.75, -23.0)] },
    Mouth { from: (127.5, -32.35, 72.0), to: (122.3, -35.8, 72.0), half: 1.9, rocks: &[] },
    Mouth { from: (21.5, -89.2, 92.7), to: (27.6, -91.8, 89.2), half: 1.8, rocks: &[(24.2, -91.3), (26.4, -90.4)] },
];
pub const ROCK: f32 = 0.6;

impl Mouth {
    /// The way the wind blows: against him.
    pub fn wind(&self) -> (f32, f32) {
        let (dx, dz) = (self.from.0 - self.to.0, self.from.1 - self.to.1);
        let d = dx.hypot(dz);
        (dx / d, dz / d)
    }

    pub fn holds(&self, (x, z, y): P) -> bool {
        let (u, d) = super::world_spec_ch2::project(self.from, self.to, x, z);
        d < self.half && (y - self.from.2 - (self.to.2 - self.from.2) * u).abs() < 3.0
    }
}

// --------------------------------------------------------------------------------------------------------------- stones

pub struct Slope {
    /// The heap they come from, and the way down.
    pub from: P,
    pub way: (f32, f32),
    /// A heap on either rim of the road, so far from its middle: nobody gets in between the two.
    pub side: f32,
    /// The stone door behind which nothing rolls while it is shut.
    pub door: Option<usize>,
}

pub const SLOPES: [Slope; 3] = [
    // From the altar down to the cairn: here he sees what stones do on a slope.
    Slope { from: (-9.6, 43.75, 3.55), way: (-0.855, 0.518), side: 2.0, door: None },
    // Down towards him on the way to the crown behind the deep hall
    Slope { from: (-120.6, -70.5, 35.75), way: (0.669, 0.743), side: 1.9, door: Some(1) },
    // Behind him down from the scale
    Slope { from: (-87.9, -39.97, 35.46), way: (-0.804, -0.595), side: 1.7, door: None },
];
pub const HEAP: f32 = 0.45;
const EVERY: f32 = 3.0;
pub const SHAKES: f32 = 0.8;
const STARTS: f32 = 2.2;
/// Which size of `RADII`
const SIZE: usize = 1;
/// So far he may be from the heap, straight on, for it to send any.
const REACH: f32 = 17.0;

impl Slope {
    /// Where its two heaps stand on the ground.
    pub fn heaps(&self) -> [P; 2] {
        [-1.0, 1.0].map(|s| {
            let (x, z) = (self.from.0 - self.way.1 * s * self.side, self.from.1 + self.way.0 * s * self.side);
            (x, z, super::world_spec_ch2::gorge().support_below(x, z, self.from.2 + 0.3, 0).0)
        })
    }
}

#[derive(Default)]
pub struct SlopeState {
    pub clock: f32,
    count: usize,
    pub rocks: Vec<Rock>,
}

pub struct Trail {
    pub time: f32,
    pub gates: [GateState; GATES.len()],
    pub slopes: [SlopeState; SLOPES.len()],
    /// After a blow he is left alone for a moment.
    safe: f32,
}

fn level(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

impl Trail {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            gates: std::array::from_fn(|_| GateState { left: [0.0; 2], up: 0.0, done: false }),
            slopes: Default::default(),
            safe: 0.0,
        }
    }

    #[cfg(test)]
    pub fn open_all(&mut self) {
        self.gates.iter_mut().for_each(|g| (g.up, g.done) = (1.0, true));
    }

    pub fn is_shut(&self, k: usize) -> bool {
        self.gates[k].up < 0.5
    }

    /// Seconds until the gate comes down, if he leaves the stones now.
    pub fn time_left(&self, k: usize) -> f32 {
        self.gates[k].left[..GATES[k].stones.len()].iter().copied().fold(f32::MAX, f32::min)
    }

    pub fn to_bits(&self) -> u16 {
        self.gates.iter().enumerate().fold(0, |bits, (k, g)| bits | (g.done as u16) << k)
    }

    pub fn from_bits(bits: u16) -> Self {
        let mut all = Self::new();
        for (k, g) in all.gates.iter_mut().enumerate() {
            g.done = bits & 1 << k != 0;
            g.up = g.done as u8 as f32;
        }
        all
    }

    pub fn step(&mut self, dt: f32, b: &Body, foes: &Foes, shut: impl Fn(usize) -> bool, play: &mut impl FnMut(Sfx)) -> Vec<Act> {
        let mut acts = vec![];
        self.time += dt;
        #[cfg(test)]
        if foes.quiet {
            self.open_all();
            return acts;
        }
        let _ = foes;
        self.safe -= dt;
        self.gate(dt, b, play);
        let touchable = !b.carried && b.strip.is_none();
        for (k, m) in MOUTHS.iter().enumerate() {
            let (wind, here) = (m.wind(), (b.here.0, b.here.1));
            for &(x, z) in m.rocks {
                let mut rock = Mover { class: DynamicClass::Rooted, x, z, y: b.here.2.min(m.from.2.max(m.to.2)), vx: 0.0, vz: 0.0, radius: ROCK, height: 1.4 };
                if touchable && m.holds(b.here) {
                    stand_off(b, &mut rock, dt, &mut acts);
                }
            }
            if touchable && m.holds(b.here) && Gusts::blows(self.time + k as f32) && !m.rocks.iter().any(|&r| in_lee(r, ROCK, wind, here)) {
                let pace = Gusts::PACE * wpe::wind_share(b.form, b.air);
                acts.push(Act::Gust(wind.0 * pace, wind.1 * pace));
            }
        }
        if touchable {
            self.sweep(dt, b, &mut acts, play);
        }
        for k in 0..SLOPES.len() {
            self.shed(k, dt, b, touchable, shut(k), &mut acts, play);
        }
        acts
    }

    fn gate(&mut self, dt: f32, b: &Body, play: &mut impl FnMut(Sfx)) {
        for (g, plan) in self.gates.iter_mut().zip(&GATES) {
            if g.done {
                g.up = (g.up + dt / 0.25).min(1.0);
                continue;
            }
            for (left, &stone) in g.left.iter_mut().zip(plan.stones) {
                let on = !b.air && !b.carried && level(stone, b.here) < STONE && (stone.2 - b.here.2).abs() < 0.5;
                if on && *left <= 0.0 {
                    play(Sfx::SwitchClick);
                }
                *left = if on { plan.holds } else { (*left - dt).max(0.0) };
            }
            let open = g.left[..plan.stones.len()].iter().all(|&l| l > 0.0);
            g.up = if open { (g.up + dt / 0.25).min(1.0) } else { (g.up - dt / 0.15).max(0.0) };
            // Once he is behind it, from whichever side he came, it no longer shuts him out.
            if plan.along(b.here, 1.1).is_some_and(|d| d > 0.0) {
                g.done = true;
                play(Sfx::ClearTwigs);
            }
        }
    }

    fn sweep(&mut self, dt: f32, b: &Body, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        for s in &SWEEPERS {
            if level(s.at, b.here) > s.reach + 1.0 || (s.at.2 - b.here.2).abs() > 3.0 {
                continue;
            }
            if Foes::lands_on(b, s.at, POST + 0.40, POST_TOP) {
                acts.push(Foes::slip(b, s.at, s.way, wpe::Throw::HOP));
                continue;
            }
            let mut post = Mover { class: DynamicClass::Rooted, x: s.at.0, z: s.at.1, y: s.at.2, vx: 0.0, vz: 0.0, radius: POST, height: POST_TOP };
            stand_off(b, &mut post, dt, acts);
            let him = hero_at(b.here, b.v);
            let blow = (0..s.arms).find_map(|n| s.arm(n, self.time).hits(&him, s.at.2, dt));
            if let Some((x, z)) = blow.filter(|_| self.safe <= 0.0) {
                self.safe = 0.7;
                acts.push(Act::Knock(x, z));
                play(Sfx::BurrBudBump);
            }
        }
    }

    fn shed(&mut self, k: usize, dt: f32, b: &Body, touchable: bool, shut: bool, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        let (plan, s) = (&SLOPES[k], &mut self.slopes[k]);
        let down = (b.here.0 - plan.from.0) * plan.way.0 + (b.here.1 - plan.from.1) * plan.way.1;
        if touchable && level(plan.from, b.here) < 3.0 {
            for (x, z, y) in plan.heaps() {
                let mut heap = Mover { class: DynamicClass::Rooted, x, z, y, vx: 0.0, vz: 0.0, radius: HEAP, height: 1.0 };
                stand_off(b, &mut heap, dt, acts);
            }
        }
        let near = !shut && down > 1.2 && level(plan.from, b.here) < REACH && (-9.0..1.5).contains(&(b.here.2 - plan.from.2));
        // Nobody there: the heap keeps still.
        s.clock = if near { s.clock + dt } else { (s.clock - dt).clamp(0.0, EVERY - SHAKES - 0.4) };
        if s.clock >= EVERY {
            s.clock = 0.0;
            // The first comes across the middle, the others keep to their side.
            let (side, over) = [(1.0, -0.45), (-0.75, 0.0), (0.75, 0.0)][s.count % 3];
            s.count += 1;
            let ((x, z, y), (ax, az)) = (plan.from, plan.way);
            s.rocks.push(Rock::rolling((x + ax * 0.5 - az * side, z + az * 0.5 + ax * side, y), (ax * STARTS - az * over, az * STARTS + ax * over), SIZE));
            play(Sfx::ClearTwigs);
        }
        for r in &mut s.rocks {
            roll_on(r, dt);
            if r.lost || !touchable {
                continue;
            }
            let v = r.v;
            let (mut stone, mut him) = (r.mover(), hero_at(b.here, b.v));
            let met = wpe::contact(&mut stone, &mut him, dt);
            r.follow(&stone);
            let pace = v.0.hypot(v.1);
            if met.is_some_and(|m| m.closing > 2.0) && pace > 1.5 && self.safe <= 0.0 {
                self.safe = 0.7;
                acts.push(Act::Knock(v.0 / pace, v.1 / pace));
                play(Sfx::BurrBudBump);
            }
        }
        // At the foot of the slope they are swallowed by the grass sooner than those of a cairn.
        s.rocks.retain(|r| r.left() > 0.0 && r.at.2 > plan.from.2 - 25.0 && (r.lost || r.v.0.hypot(r.v.1) > 0.4));
    }

    /// Where he has to be so that he does not get through a gate that is down.
    pub fn keep_out(&self, before: P, here: P) -> Option<(f32, f32)> {
        GATES.iter().enumerate().filter(|(k, g)| self.is_shut(*k) && !self.gates[*k].done && g.along(here, 2.0).is_some()).find_map(|(_, g)| {
            let (was, now) = (g.along(before, 2.0)?, g.along(here, 2.0)?);
            // From behind it gives way.
            let stops = was <= 0.0 && now > -THICK;
            stops.then_some((here.0 - g.way.0 * (now + THICK), here.1 - g.way.1 * (now + THICK)))
        })
    }

    /// How much the heap `k` trembles before it sends the next.
    pub fn shake(&self, k: usize) -> f32 {
        smooth(EVERY - SHAKES, EVERY, self.slopes[k].clock)
    }
}

/// He cannot stand in it.
fn stand_off(b: &Body, thing: &mut Mover, dt: f32, acts: &mut Vec<Act>) {
    let mut him = hero_at(b.here, b.v);
    wpe::contact(&mut him, thing, dt);
    if (him.x, him.z) != (b.here.0, b.here.1) {
        acts.push(Act::Place(him.x, him.z));
    }
}

/// The middle of a stone that lies on its flat side.
pub fn heart(r: &Rock) -> f32 {
    r.over + RADII[r.size] * FLAT
}
