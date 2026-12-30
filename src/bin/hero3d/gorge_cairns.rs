//! Cairns he can run down, and what their stones are good for: they turn a turtle over from afar, and below the slope to
//! the west they are the only thing that breaks the fence of brittle bamboo. How stones fall, roll and hit says `wpe`.
use super::{
    gorge_foes::{road, Act, Body, Foes, Turtle},
    gorge_works::hero_at,
    sim::Form,
    sound::Sfx,
    wpe::{self, DynamicClass, Mover},
    world_spec_ch2::P,
};

/// Where each stands, and which way its stones are of use.
pub const CAIRNS: [(P, (f32, f32)); 3] = [
    // Along the bridge, to the first turtle
    ((-3.4, 90.0, 4.0), (1.0, 0.0)),
    // Down the slope to the west, into the fence
    ((-30.05, 48.7, -1.375), (-0.9615, -0.2747)),
    // Along the terrace of the two turtles
    ((-35.2, -17.2, 52.0), (-0.7071, -0.7071)),
];
/// The cairn above the fence.
pub const ABOVE_FENCE: usize = 1;
/// Brittle bamboo from rim to rim: its middle, the way through, and half its width.
pub const FENCE: (P, (f32, f32), f32) = ((-34.6, 47.4, -3.0), (-0.9615, -0.2747), 2.2);
/// Hits until it gives way.
pub const HOLDS: u8 = 2;
/// Half as thick as it is, with him.
const THICK: f32 = 0.6;

pub const RADII: [f32; 4] = [0.34, 0.30, 0.25, 0.20];
/// A stone is that much flatter than it is wide.
pub const FLAT: f32 = 0.62;
const FOOT: f32 = 0.42;
/// A stone that has come to rest lies there so long, and is gone after it.
const LIES: f32 = 5.0;
const FADES: f32 = 0.8;
/// The heap grows again so long after its last stone has gone.
const AGAIN: f32 = 1.5;
const GROWS: f32 = 1.0;

fn level(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// How high the middle of stone `k` lies in the heap.
pub fn stacked(k: usize) -> f32 {
    FLAT * (2.0 * RADII[..k].iter().sum::<f32>() + RADII[k])
}

#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub at: P,
    pub v: (f32, f32),
    pub size: usize,
    /// How high it still is over the ground.
    pub over: f32,
    vy: f32,
    /// How far it has rolled.
    pub turn: f32,
    still: f32,
    /// Past the rim of the road.
    pub lost: bool,
}

impl Rock {
    pub fn rolling((x, z, y): P, v: (f32, f32), size: usize) -> Self {
        Self { at: (x, z, road(x, z, y).unwrap_or(y)), v, size, over: 0.0, vy: 0.0, turn: 0.0, still: 0.0, lost: false }
    }

    pub fn mover(&self) -> Mover {
        let r = RADII[self.size];
        Mover { class: DynamicClass::Stone, x: self.at.0, z: self.at.1, y: self.at.2 + self.over, vx: self.v.0, vz: self.v.1, radius: r, height: 2.0 * r + wpe::GRAZE }
    }

    pub fn follow(&mut self, m: &Mover) {
        (self.at.0, self.at.1, self.v) = (m.x, m.z, (m.vx, m.vz));
    }

    /// From 1 to 0 while it goes.
    pub fn left(&self) -> f32 {
        1.0 - ((self.still - LIES) / FADES).clamp(0.0, 1.0)
    }
}

pub struct Cairn {
    /// `0..=1`: how much of it is there. Only when all of it is can he run it down.
    pub grown: f32,
    pub rocks: Vec<Rock>,
    since: f32,
}

pub struct Cairns {
    pub all: [Cairn; CAIRNS.len()],
    pub cracks: u8,
    /// Seconds since it broke; `0` while it stands.
    pub broken: f32,
    /// When it was last hit.
    pub shaken: f32,
}

impl Cairns {
    pub fn new() -> Self {
        Self { all: std::array::from_fn(|_| Cairn { grown: 1.0, rocks: vec![], since: 0.0 }), cracks: 0, broken: 0.0, shaken: 0.0 }
    }

    pub fn open_fence(&mut self) {
        (self.cracks, self.broken) = (HOLDS, 9.0);
        self.all[ABOVE_FENCE].grown = 0.0;
    }

    pub fn is_fenced(&self) -> bool {
        self.broken == 0.0
    }

    pub fn stands(&self, k: usize) -> bool {
        self.all[k].grown >= 1.0
    }

    /// Down it comes that way.
    fn fall(&mut self, k: usize, dir: (f32, f32), pace: f32, play: &mut impl FnMut(Sfx)) {
        let (x, z, y) = CAIRNS[k].0;
        let cairn = &mut self.all[k];
        (cairn.grown, cairn.since) = (0.0, 0.0);
        cairn.rocks = wpe::topple(dir, pace).into_iter().enumerate().map(|(size, v)| {
            // Each already leans a little farther than the one below it.
            let out = 0.12 * size as f32;
            let at = (x + dir.0 * out, z + dir.1 * out);
            Rock { over: stacked(size) - RADII[size] * FLAT, ..Rock::rolling((at.0, at.1, y), v, size) }
        }).collect();
        play(Sfx::ObstacleSmash);
    }

    pub fn step(&mut self, dt: f32, b: &Body, foes: &mut Foes, play: &mut impl FnMut(Sfx)) -> Vec<Act> {
        let mut acts = vec![];
        #[cfg(test)]
        if foes.quiet {
            self.open_fence();
            self.all.iter_mut().for_each(|c| (c.grown, c.since) = (0.0, f32::MIN));
            return acts;
        }
        self.shaken = (self.shaken - dt).max(0.0);
        if self.broken > 0.0 {
            self.broken += dt;
        }
        let touchable = !b.carried && b.strip.is_none();
        for k in 0..CAIRNS.len() {
            self.grow(k, dt, b, foes);
            if self.stands(k) {
                self.meet_heap(k, dt, b, touchable, foes, &mut acts, play);
            }
            let mut rocks = std::mem::take(&mut self.all[k].rocks);
            for rock in &mut rocks {
                self.tumble(rock, dt, play);
                if !rock.lost {
                    if touchable {
                        push_him(rock, dt, b, &mut acts);
                    }
                    hit_turtles(rock, dt, foes);
                }
            }
            for i in 0..rocks.len() {
                let (head, tail) = rocks.split_at_mut(i + 1);
                for other in tail.iter_mut().filter(|o| !o.lost) {
                    let (mut one, mut two) = (head[i].mover(), other.mover());
                    if !head[i].lost {
                        wpe::contact(&mut one, &mut two, dt);
                        head[i].follow(&one);
                        other.follow(&two);
                    }
                }
            }
            rocks.retain(|r| r.left() > 0.0 && r.at.2 > CAIRNS[k].0 .2 - 25.0);
            self.all[k].rocks = rocks;
        }
        acts
    }

    /// Nobody is ever left without stones as long as they are of use: the heap grows again, but not under his eyes unless
    /// he still needs it for the fence. Once that is open the cairn above it has done its work and stays down.
    fn grow(&mut self, k: usize, dt: f32, b: &Body, foes: &Foes) {
        let needed = k == ABOVE_FENCE && self.is_fenced();
        let cairn = &mut self.all[k];
        if cairn.grown >= 1.0 || !cairn.rocks.is_empty() || k == ABOVE_FENCE && !needed {
            return;
        }
        cairn.since += dt;
        let p = CAIRNS[k].0;
        let room = level(p, b.here) > if needed { 1.6 } else { 24.0 } && foes.turtles.iter().all(|t| level(p, t.at) > 1.5);
        if cairn.grown > 0.0 || cairn.since > AGAIN && room {
            cairn.grown = if level(p, b.here) > 1.0 { (cairn.grown + dt / GROWS).min(1.0) } else { 0.0 };
        }
    }

    /// Whoever sprints into it, or a shell, brings it down; to all others it is a post.
    fn meet_heap(&mut self, k: usize, dt: f32, b: &Body, touchable: bool, foes: &mut Foes, acts: &mut Vec<Act>, play: &mut impl FnMut(Sfx)) {
        let p = CAIRNS[k].0;
        let mut heap = Mover { class: DynamicClass::Rooted, x: p.0, z: p.1, y: p.2, vx: 0.0, vz: 0.0, radius: FOOT, height: 1.35 };
        for t in foes.turtles.iter_mut() {
            let mut m = t.mover();
            let v = (m.vx, m.vz);
            let was = (m.x, m.z);
            let met = wpe::contact(&mut m, &mut heap, dt);
            if t.mode == Turtle::Slides && met.is_some() {
                t.follow(&m);
                let pace = v.0.hypot(v.1).max(1e-3);
                return self.fall(k, (v.0 / pace, v.1 / pace), pace, play);
            } else if (m.x, m.z) != was {
                t.follow(&m);
            }
        }
        if !touchable {
            return;
        }
        // Its top is no place to stand.
        if Foes::lands_on(b, p, FOOT + 0.40, 1.35) {
            acts.push(Foes::slip(b, p, CAIRNS[k].1, wpe::Throw::HOP));
            return;
        }
        let mut him = hero_at(b.here, b.v);
        let met = wpe::contact(&mut him, &mut heap, dt);
        let pace = b.v.0.hypot(b.v.1);
        if b.sprint && pace > 4.4 && b.form != Form::Wind && met.is_some_and(|m| m.closing > 0.6 * pace) {
            self.fall(k, (b.v.0 / pace, b.v.1 / pace), pace, play);
        } else if (him.x, him.z) != (b.here.0, b.here.1) {
            acts.push(Act::Place(him.x, him.z));
        }
    }

    /// One stone, one step: down to the ground, over it, and against the fence.
    fn tumble(&mut self, r: &mut Rock, dt: f32, play: &mut impl FnMut(Sfx)) {
        let was = r.at;
        roll_on(r, dt);
        if r.lost {
            return;
        }
        let (Some(before), Some(now), true) = (fence_at(was), fence_at(r.at), self.is_fenced()) else { return };
        let reach = 0.2 + RADII[r.size];
        if now.abs() < reach || before.signum() != now.signum() {
            let ((ax, az), side) = (FENCE.1, before.signum());
            let into = -(r.v.0 * ax + r.v.1 * az) * side;
            (r.at.0, r.at.1) = (r.at.0 + ax * (side * reach - now), r.at.1 + az * (side * reach - now));
            wpe::rebound(&mut r.v, (ax * side, az * side), wpe::STONE_BOUNCE);
            if into > wpe::STONE_CRACKS {
                self.cracks += 1;
                self.shaken = 0.5;
                play(Sfx::ClearTwigs);
                if self.cracks >= HOLDS {
                    self.broken = 1e-3;
                    play(Sfx::ObstacleSmash);
                }
            }
        }
    }

    /// Where he has to be so that he does not get through the fence, which nobody jumps over.
    pub fn keep_out(&self, before: P, here: P) -> Option<(f32, f32)> {
        let (was, now) = (fence_at(before)?, fence_at(here)?);
        let stops = self.is_fenced() && (now.abs() < THICK || was.signum() != now.signum());
        let back = was.signum() * THICK - now;
        stops.then_some((here.0 + FENCE.1 .0 * back, here.1 + FENCE.1 .1 * back))
    }
}

/// One stone, one step: down to the ground and over it, or past the rim of the road.
pub fn roll_on(r: &mut Rock, dt: f32) {
    let was = r.at;
    (r.at.0, r.at.1) = (r.at.0 + r.v.0 * dt, r.at.1 + r.v.1 * dt);
    r.turn += r.v.0.hypot(r.v.1) * dt / RADII[r.size];
    if r.lost || r.over > 0.0 {
        r.vy -= 19.0 * dt;
    }
    if r.lost {
        r.at.2 += r.vy * dt;
        return;
    }
    let Some(y) = road(r.at.0, r.at.1, was.2) else {
        (r.lost, r.at.2, r.over) = (true, was.2 + r.over, 0.0);
        return;
    };
    r.over = (r.over + r.vy * dt + was.2 - y).max(0.0);
    r.at.2 = y;
    if r.over <= 0.0 {
        r.vy = 0.0;
        let rise = |dx: f32, dz: f32| match (road(r.at.0 + dx, r.at.1 + dz, y), road(r.at.0 - dx, r.at.1 - dz, y)) {
            (Some(a), Some(b)) => (a - b) / 0.4,
            _ => 0.0,
        };
        wpe::roll(&mut r.v, (rise(0.2, 0.0), rise(0.0, 0.2)), dt);
    }
    r.still = if r.v.0.hypot(r.v.1) < 0.05 && r.over <= 0.0 { r.still + dt } else { 0.0 };
}

/// How far before (`< 0`) or behind the fence something lies, if it lies near it.
pub fn fence_at((x, z, y): P) -> Option<f32> {
    let (p, (ax, az), half) = FENCE;
    let (dx, dz) = (x - p.0, z - p.1);
    let ahead = dx * ax + dz * az;
    ((dz * ax - dx * az).abs() < half + 0.8 && ahead.abs() < 2.0 && (-2.0..9.0).contains(&(y - p.2))).then_some(ahead)
}

fn push_him(r: &mut Rock, dt: f32, b: &Body, acts: &mut Vec<Act>) {
    let (mut stone, mut him) = (r.mover(), hero_at(b.here, b.v));
    let met = wpe::contact(&mut stone, &mut him, dt);
    r.follow(&stone);
    // Only one that comes at him is felt.
    if met.is_some_and(|m| m.closing > 2.0 && r.v.0.hypot(r.v.1) > 1.0) && b.v.0.hypot(b.v.1) < 1.0 {
        acts.push(Act::Nudge(him.vx, him.vz));
    }
}

fn hit_turtles(r: &mut Rock, dt: f32, foes: &mut Foes) {
    for k in 0..foes.turtles.len() {
        let (mut stone, mut turtle) = (r.mover(), foes.turtles[k].mover());
        let was = (stone.x, stone.z, turtle.x, turtle.z);
        let met = wpe::contact(&mut stone, &mut turtle, dt);
        if met.is_none() && was == (stone.x, stone.z, turtle.x, turtle.z) {
            continue;
        }
        r.follow(&stone);
        let slides = foes.turtles[k].mode == Turtle::Slides;
        foes.turtles[k].follow(&turtle);
        if !slides && met.is_some_and(|m| m.closing > wpe::STONE_TURNS) {
            foes.turn_over(k);
        }
    }
}
