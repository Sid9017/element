//! The caves of the gorge lie inside the rock. Outside one sees a mouth in the wall of the mountain; whoever walks into it comes out
//! in a hall of its own, built far from every road, where nothing of the gorge is in the picture. The dark closes over him on the
//! way in and opens round him on the way out.
//!
//! In here is what belongs to a cave alone: its doors, the way through them, the shape of its rock, and its light.
use super::{
    flat,
    garden::{
        gorge_land::{clear_of_roads, ground},
        noise, rgb,
    },
    gorge::{at, up},
    gorge_scene::put,
    gorge_works as works,
    gorge_world::{level, Greybox, LATCHES, LATCH_STRIPS},
    pose::{Frame, Posed},
    quality,
    world_spec::smooth,
    world_spec_ch2::{gorge, project, DeckLayer, How, Role, CEILINGS, P, STRETCHES},
    wpe::{PropKind, PropPlacement},
};
use raylib_sys::{self as rl, Camera3D, Color, Vector2, Vector3 as V};
use std::{f32::consts::TAU, sync::OnceLock};

// --------------------------------------------------------------------------------------------------------------- doors

/// One cave: a hall of its own in the south of the map, behind the back of whoever looks at the gorge.
struct Cave {
    /// Everything in there is rock.
    rock: ((f32, f32), (f32, f32)),
    /// `(mouth in the wall outside, door inside, which way one leaves through that)`
    doors: [(P, P, (f32, f32)); 2],
    /// Its wet roofs
    strips: &'static [usize],
    /// How high above and below its first door there may be rock in the picture
    tall: (f32, f32),
}

const CAVES: [Cave; 2] = [
    // The wet cave at the foot of the west wing
    Cave {
        rock: ((-146.0, 104.0), (-46.0, 172.0)),
        doors: [((-64.0, 60.5, -6.0), (-76.0, 128.4, -6.0), (0.0, 1.0)), ((-87.0, 61.0, -6.0), (-113.0, 128.4, -6.0), (0.0, 1.0))],
        strips: &[0, 1],
        tall: (8.2, 3.3),
    },
    // The deep hall of the matriarch. Its far door lies higher up in the same wall: out of it one drops down.
    Cave {
        rock: ((24.0, 106.0), (96.0, 184.0)),
        doors: [((-102.5, -50.8, 30.0), (71.5, 153.0, 30.0), (0.0, 1.0)), ((-111.5, -50.4, 33.4), (48.5, 120.6, 36.0), (0.0, -1.0))],
        strips: &[works::HALL],
        tall: (14.5, 1.2),
    },
];
/// So far the deep hall has been moved from where the mountain is that it lies in.
const MOVED: (f32, f32) = (171.0, 196.0);

/// The mouths in the walls of the gorge
fn mouths() -> impl Iterator<Item = P> {
    CAVES.iter().flat_map(|c| c.doors.map(|d| d.0))
}

/// Every opening in a wall that faces the camera: the mouths, and inside whatever leads out to the north.
fn arches() -> impl Iterator<Item = P> {
    mouths().chain(CAVES.iter().flat_map(|c| c.doors).filter(|d| d.2 .1 < 0.0).map(|d| d.1))
}

/// Whether the ceiling `strip` belongs to a cave.
pub fn is_roof(strip: usize) -> bool {
    CAVES.iter().any(|c| c.strips.contains(&strip))
}

/// Where the light falls in, and the water of the dial above.
pub const SKYLIGHT: P = (-99.5, 121.2, -5.8);
/// The river at the bottom: the line it runs along, and half the width of its bed.
const RIVER: (f32, f32) = (-88.2, 2.2);
const BED: f32 = -9.2;

/// Which of the caves that place lies in.
pub fn which(x: f32, z: f32) -> Option<usize> {
    CAVES.iter().position(|c| {
        let ((x0, z0), (x1, z1)) = c.rock;
        (x0..x1).contains(&x) && (z0..z1).contains(&z)
    })
}

pub fn holds(x: f32, z: f32) -> bool {
    which(x, z).is_some()
}

/// Whether this road is the floor of the hall, and neither its river nor the way out of that.
pub fn is_dry(l: &DeckLayer) -> bool {
    holds(l.a.0, l.a.1) && STRETCHES[l.stretch].role != Role::Back
}

fn floors() -> &'static [&'static DeckLayer] {
    static DRY: OnceLock<Vec<&DeckLayer>> = OnceLock::new();
    DRY.get_or_init(|| gorge().layers.iter().filter(|l| is_dry(l)).collect())
}

/// How far outside the dry floor of a cave `(x, z)` lies, below zero on it.
pub fn bank(x: f32, z: f32) -> f32 {
    floors().iter().map(|l| l.at(x, z).1).fold(f32::INFINITY, f32::min)
}

/// Where that place would lie on a map of the gorge: inside the mountain.
pub fn outside((x, z, y): P) -> P {
    match which(x, z) {
        None => (x, z, y),
        Some(0) => {
            let [(a, from, _), (b, to, _)] = CAVES[0].doors;
            let u = ((x - from.0) / (to.0 - from.0)).clamp(0.0, 1.0);
            (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u + (z - from.1) * 0.35 * smooth(0.0, 0.2, u.min(1.0 - u)), y)
        }
        Some(_) => (x - MOVED.0, z - MOVED.1, y),
    }
}

/// One side of a way into a cave or out of it.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub at: P,
    pub to: P,
    /// He falls through it, and there is no way back.
    pub shaft: bool,
}

impl Door {
    /// Which way one goes through it: into the mountain to the north, and out of it towards the light in the south.
    pub fn leads(&self) -> (f32, f32) {
        way_in(self.at)
    }

    /// Which way he walks on where he comes out.
    pub fn goes_on(&self) -> (f32, f32) {
        let (x, z) = way_in(self.to);
        (-x, -z)
    }

    fn takes(&self, (x, z, y): P, (sx, sz): (f32, f32)) -> bool {
        let (dx, dz) = (x - self.at.0, z - self.at.1);
        if self.shaft {
            return dx.hypot(dz) < 2.4 && y < self.at.2 + 2.6 && y > self.at.2 - 1.0;
        }
        let (ax, az) = self.leads();
        let (deep, aside) = (dx * ax + dz * az, (dz * ax - dx * az).abs());
        (0.5..2.6).contains(&deep) && aside < 1.8 && (y - self.at.2).abs() < 1.4 && sx * ax + sz * az > 0.2
    }
}

/// Which way leads through the door that stands there.
pub fn way_in(p: P) -> (f32, f32) {
    // Outside always into the mountain to the north
    let Some(k) = which(p.0, p.1) else { return (0.0, -1.0) };
    let far = |d: &&(P, P, (f32, f32))| level(d.1, p);
    CAVES[k].doors.iter().min_by(|a, b| far(a).total_cmp(&far(b))).expect("each has two").2
}

pub fn doors() -> &'static [Door] {
    static DOORS: OnceLock<Vec<Door>> = OnceLock::new();
    DOORS.get_or_init(|| {
        let links = gorge().links.iter().filter(|l| matches!(l.how, How::Mouth | How::Shaft));
        links
            .flat_map(|l| {
                let shaft = l.how == How::Shaft;
                let there = Door { at: l.from, to: l.to, shaft };
                [Some(there), (!shaft).then_some(Door { at: l.to, to: l.from, shaft })]
            })
            .flatten()
            .collect()
    })
}

/// The dark takes so long to close, stays so long, and opens again.
const CLOSES: f32 = 0.42;
const RESTS: f32 = 0.16;
const OPENS: f32 = 0.55;
/// So long he walks on by himself on the far side.
const WALKS_OUT: f32 = 0.30;

/// What the way through a door does with him just now.
pub enum Goes {
    /// He walks this way, whatever the pad says.
    On(f32, f32),
    /// He stands on the far side, where nobody sees him yet.
    Over(Door),
    /// Nothing moves.
    Waits,
    /// He is on his own again.
    Free,
}

#[derive(Default)]
pub struct Passage {
    way: Option<(usize, f32)>,
}

impl Passage {
    pub fn is_on(&self) -> bool {
        self.way.is_some_and(|(_, t)| t < CLOSES + RESTS + WALKS_OUT)
    }

    pub fn begin(&mut self, here: P, steer: (f32, f32)) {
        if !self.is_on() {
            if let Some(k) = doors().iter().position(|d| d.takes(here, steer)) {
                self.way = Some((k, 0.0));
            }
        }
    }

    pub fn step(&mut self, dt: f32) -> Goes {
        let Some((k, was)) = self.way else { return Goes::Free };
        let (door, t) = (doors()[k], was + dt);
        self.way = (t < CLOSES + RESTS + OPENS).then_some((k, t));
        let (ax, az) = door.leads();
        match () {
            _ if t < CLOSES => if door.shaft { Goes::On(0.0, 0.0) } else { Goes::On(ax, az) },
            _ if was < CLOSES => Goes::Over(door),
            _ if t < CLOSES + RESTS => Goes::Waits,
            _ if t < CLOSES + RESTS + WALKS_OUT => if door.shaft { Goes::On(0.0, 0.0) } else { let (x, z) = door.goes_on(); Goes::On(x, z) },
            _ => Goes::Free,
        }
    }

    /// How far the dark has closed over the picture.
    pub fn dark(&self) -> f32 {
        self.way.map_or(0.0, |(_, t)| smooth(0.0, CLOSES * 0.92, t) * (1.0 - smooth(CLOSES + RESTS, CLOSES + RESTS + OPENS, t)))
    }
}

// ---------------------------------------------------------------------------------------------------------------- rock

/// What becomes of a point of the hall: `road` is its height as the roads want it, `clear` how far outside them it is, and `most`
/// how high it may be without hiding him. Returns its height, and that of the floor there.
pub fn shape(x: f32, z: f32, road: f32, clear: f32, most: f32) -> (f32, f32) {
    let wet = which(x, z) == Some(0);
    let rough = noise(x * 0.9 + 3.0, z * 0.8 - 7.0);
    let high = if wet { 5.4 } else { 7.2 } + 2.4 * noise(x * 0.23 + 5.0, z * 0.21);
    // A passage and no field: the walls stand close beside the road, here and there a little farther out, with a skirt of
    // fallen stone at their foot.
    let begins = 0.05 + 0.75 * smooth(0.45, 0.8, noise(x * 0.42 - 1.0, z * 0.37 + 8.0));
    let wall = 0.35 * smooth(begins - 0.1, begins + 0.35, clear) + smooth(begins + 0.25, begins + 1.55, clear) * (high + 1.1 * rough);
    // The stone of the floor is worn into shallow steps and hollows.
    let worn = 0.05 * (noise(x * 1.7, z * 1.5) - 0.5);
    let (mut y, mut floor) = (road + worn + if clear > 0.0 { wall } else { 0.0 }, road);
    // The river comes out of the rock in the north and goes back into it before the camera.
    let aside = (x - RIVER.0).abs() - RIVER.1;
    if wet && clear > 0.0 && (109.0..141.5).contains(&z) && aside < 1.6 {
        floor = BED;
        let ends = smooth(109.0, 111.0, z) * smooth(141.5, 140.5, z);
        y = y.min(BED + 9.0 * (1.0 - ends) + smooth(-0.2, 1.5, aside) * 7.0);
    }
    if clear > 0.0 {
        y += (y.min((most + 0.25).max(floor + 0.05)) - y) * smooth(0.2, 0.9, clear);
    }
    (mouth(x, z, y, clear), floor)
}

/// The hill south of the mouths stays so low that the camera looks over it from its usual place.
pub fn open(x: f32, z: f32, y: f32, clear: f32) -> f32 {
    let side = (smooth(-102.0, -94.0, x) * smooth(-81.5, -84.5, x)).max(smooth(-69.5, -66.5, x) * smooth(-40.0, -50.0, x));
    // Only the shaft needs rock round it; behind that the hill is as low as elsewhere.
    let side = side.max(smooth(71.0, 80.0, z) * smooth(-102.0, -94.0, x) * smooth(-40.0, -50.0, x));
    if clear < 0.0 || side <= 0.0 || !(63.0..104.0).contains(&z) {
        return y;
    }
    let most = -5.6 + 0.40 * (z - 63.0) + 14.0 * (1.0 - side) + 14.0 * smooth(98.0, 104.0, z);
    y.min(most.max(-5.6))
}

/// The shaft over the hall: a round hole in the hill beside the dial, into which its water falls, and he after it.
pub const SHAFT: P = (-77.6, 65.4, -1.0);

/// It goes straight down between rims of rock that stand all round it.
pub fn shaft(x: f32, z: f32, y: f32, clear: f32) -> f32 {
    let r = (x - SHAFT.0).hypot(z - SHAFT.1) + 0.5 * (noise(x * 0.8, z * 0.8) - 0.5);
    let rim = 3.7 + 0.7 * noise(x * 0.7 + 3.0, z * 0.6);
    match () {
        _ if r < 1.9 || clear < 0.0 && r < 3.6 => y.min(SHAFT.2),
        _ if clear > 0.0 && r < 8.0 => y.max(rim - 5.0 * (1.0 - smooth(1.7, 2.4, r)) - 5.0 * smooth(4.0, 8.0, r)),
        _ => y,
    }
}

/// Whether anything that grew there would stand before a mouth or in it.
pub fn is_mouth(x: f32, z: f32) -> bool {
    mouths().any(|d| (x - d.0).abs() < 4.6 && (-7.0..4.5).contains(&(d.1 - z))) || (x - SHAFT.0).hypot(z - SHAFT.1) < 4.2
}

/// Before a mouth the rock stands open as far as the arch reaches, and behind it it goes up.
pub fn mouth(x: f32, z: f32, y: f32, clear: f32) -> f32 {
    arches().fold(y, |y, d| {
        let (deep, aside) = (d.1 - z, (x - d.0).abs());
        if !(-1.0..8.0).contains(&deep) || aside > 6.5 {
            return y;
        }
        if aside < 1.7 && deep < 2.9 {
            return y.min(d.2);
        }
        let back = d.2 + 5.6 * smooth(2.4, 4.0, deep) * smooth(6.5, 3.4, aside);
        let cheek = d.2 + 4.2 * smooth(0.6, 2.0, deep) * smooth(1.9, 3.0, aside) * smooth(6.5, 4.0, aside);
        if clear > 0.2 { y.max(back).max(cheek) } else { y }
    })
}

/// The roof is cut open towards the camera. What is left of it hangs out of the wall over the wet stone: `(along x, its edge in z,
/// its underside, how thick)`.
pub fn eaves(cave: usize) -> Vec<(f32, f32, f32, f32)> {
    if cave == 1 {
        // Over the back of the deep hall, up to where the way on leaves it
        let (a, b, half) = CEILINGS[works::HALL];
        return (0..=24)
            .map(|n| {
                let x = 71.6 - 0.42 * n as f32;
                let edge = (0..90).map(|k| 128.0 + 0.2 * k as f32).find(|&z| project(a, b, x, z).1 <= half).unwrap_or(142.0);
                let ends = 1.4 * smooth(69.5, 71.6, x) + 1.8 * smooth(63.5, 61.5, x);
                (x, edge + 0.7 + 1.0 * (noise(x * 0.8 + 2.0, 14.0) - 0.5) - ends, a.2 + 0.16 * noise(x * 1.3, 19.0), 0.9 + 0.7 * noise(x * 0.5, 11.0))
            })
            .collect();
    }
    let (from, to) = (-79.0_f32, -113.0_f32);
    (0..=((from - to) / 0.42) as usize)
        .map(|n| {
            let x = from - 0.42 * n as f32;
            // Along the inner side of the wet stone, and back round the skylight
            let near = CEILINGS[..2].iter().map(|&(a, b, half)| {
                let (u, _) = project(a, b, x, a.1);
                a.1 + (b.1 - a.1) * u - half
            });
            let [first, second] = std::array::from_fn(|k| near.clone().nth(k).unwrap());
            let edge = first + (second - first) * smooth(-95.0, -102.0, x);
            let sky = 2.2 * smooth(4.2, 1.5, (x - SKYLIGHT.0).abs());
            let ends = 1.6 * smooth(-81.5, -79.0, x) + 1.6 * smooth(-110.5, -113.0, x);
            let rough = noise(x * 0.8 + 2.0, 4.0) - 0.5;
            (x, edge + 0.55 + 0.8 * rough - sky - ends, -1.5 + 0.16 * noise(x * 1.3, 9.0), 0.8 + 0.7 * noise(x * 0.5, 1.0))
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------------------- models

pub const KINDS: [PropKind; 6] = [PropKind::RollingBoulder, PropKind::MatriarchJellyfish, PropKind::SouthCavernArch, PropKind::StalactiteChimes, PropKind::CeilingLatch, PropKind::DewJellyfish];

/// Where the roof of each cave hangs, to know which piece of land it is built with.
pub const ROOFS: [P; 2] = [SKYLIGHT, (66.0, 135.0, 35.5)];

/// How large the arch over a mouth is made.
const ARCH: f32 = 7.4;
/// The hole out of which the river comes.
const SOURCE: V = V { x: RIVER.0, y: BED - 0.1, z: 116.4 };

pub fn standing() -> Vec<PropPlacement> {
    arches()
        .enumerate()
        .map(|(k, d)| {
            let turned = k % 2 == 1;
            let aside = if turned { 0.15 } else { -0.15 };
            put(PropKind::SouthCavernArch, V::new(d.0 + aside, d.2 - 0.25, d.1 - 1.55), if turned { TAU * 0.5 } else { 0.0 }, [ARCH, ARCH * 1.02, ARCH * 0.98])
        })
        .collect()
}

/// Where the stalactites of the model #88 hang from their ledge, and how long they are.
const DROPS: [([f32; 3], f32); 3] = [([-0.265, 0.79, 0.01], 0.7), ([0.0, 0.78, 0.02], 0.78), ([0.265, 0.785, 0.0], 0.66)];

/// A stalactite with its root at `root`; upside down it is a stalagmite.
pub fn drop_stone(root: V, long: f32, k: usize, stands: bool, wet: bool) -> Posed {
    let (hook, tall) = DROPS[k % 3];
    let s = long / tall;
    let frame = Frame::upright(root, k as f32 * 1.9);
    let frame = if stands { frame.pitched(TAU * 0.5) } else { frame };
    let tint = if wet { [0.80, 0.98, 1.02] } else { [0.92, 0.90, 0.86] };
    Posed::new(PropKind::StalactiteChimes, frame.at_point([-hook[0] * s, -hook[1] * s, -hook[2] * s]), long + 0.4).sized(s, s, s).piece(1 + (k % 3) as u8).tinted(tint)
}

fn icicles(world: &Greybox, cave: usize) -> Vec<Posed> {
    let edge = eaves(cave);
    let mut all: Vec<Posed> = edge
        .iter()
        .enumerate()
        .step_by(2)
        .filter(|(n, _)| n % 6 != 4)
        .map(|(n, &(x, z, y, _))| {
            let wet = world.damp(if cave == 1 { works::HALL } else if x > -97.0 { 0 } else { 1 }) > 0.0;
            let long = 0.45 + 0.75 * noise(x * 2.3, 3.0) + if n % 10 == 0 { 0.35 } else { 0.0 };
            drop_stone(V::new(x, y + 0.12, z - 0.18 - 0.35 * noise(x, 7.0)), long, n / 2, false, wet)
        })
        .collect();
    // Under them others have grown up from the floor, along the walls and in groups.
    const GROUPS: [(f32, f32, f32); 15] = [
        (-79.3, 119.6, 1.7), (-83.6, 118.6, 1.2), (-85.0, 125.0, 0.9), (-91.4, 124.6, 1.1), (-96.7, 118.4, 1.8), (-103.0, 123.0, 1.0), (-104.6, 117.7, 1.5), (-108.2, 118.2, 2.0),
        (-109.6, 123.8, 0.9), (-114.4, 120.6, 1.6), (-115.4, 126.4, 1.2), (-110.4, 127.4, 0.9), (-73.6, 126.8, 1.4), (-74.2, 123.0, 1.9), (-79.4, 125.8, 0.8),
    ];
    // Round the back of the deep hall, and along the way up from it
    const HALL: [(f32, f32, f32); 13] = [
        (54.2, 141.0, 2.1), (55.0, 145.6, 1.3), (60.6, 133.6, 1.5), (63.8, 133.4, 2.4), (67.4, 135.2, 1.7), (70.0, 138.8, 2.2), (70.6, 142.8, 1.2), (72.6, 147.6, 1.6), (68.0, 150.6, 0.9),
        (74.0, 151.8, 1.4), (57.8, 131.0, 1.3), (52.8, 133.2, 1.0), (46.0, 121.8, 1.5),
    ];
    let groups: &[(f32, f32, f32)] = if cave == 1 { &HALL } else { &GROUPS };
    for (n, &(x, z, long)) in groups.iter().enumerate() {
        for (k, (dx, dz, share)) in [(0.0, 0.0, 1.0), (0.42, 0.20, 0.55), (-0.30, 0.34, 0.40)].into_iter().enumerate() {
            let (x, z) = (x + dx, z + dz);
            all.push(drop_stone(V::new(x, ground(x, z) - 0.12, z), long * share, n + k, true, false));
        }
    }
    all
}

/// The knot of the ring of #87 in its own space, and how large it is made.
const KNOT: [f32; 3] = [-0.08, 0.79, 0.0];
const LATCH: f32 = 1.15;

fn latches(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    LATCHES.iter().enumerate().map(move |(k, ring)| {
        let t = world.latches[k];
        let swing = if t > 0.0 { 0.42 * (t * 16.0).sin() * (1.0 - t) } else { 0.04 * (world.time * 1.4).sin() };
        let (hung, _, _) = super::adhesion::surface(LATCH_STRIPS[k]);
        let frame = Frame::upright(V::new(ring.0, hung.2 - 0.99 * LATCH, ring.1), 0.5 * TAU * 0.25);
        let whole = Posed::new(PropKind::CeilingLatch, frame, LATCH).sized(LATCH, LATCH, LATCH);
        // In the gloom of the cave it has to be brighter by itself.
        let bright = if k < 2 { 1.9 } else { 1.0 };
        let tint = if t > 0.0 { [1.18 * bright, 1.08 * bright, 0.82 * bright] } else { [bright; 3] };
        // It is one piece and swings by its knot: the vine never grows longer.
        whole.tinted(tint).swung(KNOT, [1.0, 0.0, 0.0], swing)
    })
}

/// How large a small jelly is made; it hangs by its crown.
const JELLY: f32 = 1.05;

fn jellies(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let all = &world.works;
    (0..works::JELLIES.len()).filter(|&k| all.gone[k] <= 0.0).map(move |k| {
        let (p, soon) = (works::jelly(k, all.time), works::jelly(k, all.time + 0.1));
        let (dx, dz) = (soon.0 - p.0, soon.1 - p.1);
        // It draws itself together and spreads again, and its arms trail behind it.
        let pulse = 0.07 * (all.time * 3.4 + k as f32).sin();
        let frame = Frame::upright(at(p) + up(0.34), 0.33);
        let y = V::new(dx * 0.64, 1.0, dz * 0.64).normalize();
        let frame = Frame { y, ..frame };
        let tall = JELLY * (1.0 + pulse);
        Posed { frame: Frame { at: frame.at - y * tall, ..frame }, ..Posed::new(PropKind::DewJellyfish, frame, JELLY) }.sized(JELLY * (1.0 - pulse), tall, JELLY * (1.0 - pulse)).tinted([if is_roof(works::JELLIES[k].0) { 2.0 } else { 1.0 }; 3])
    })
}

/// The three stalactites that ring. Struck they swing, and as long as their tone lasts they glow.
fn chimes(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let all = &world.works;
    works::CHIMES.iter().enumerate().map(move |(k, c)| {
        let t = all.swing[k];
        let swing = 0.32 * (t * 9.0).sin() * (-1.1 * t).exp();
        let (hook, tall) = DROPS[k];
        let s = CHIME / tall;
        let frame = Frame::upright(V::new(c.0, CEILINGS[works::HALL].0 .2 + 0.10, c.1), 0.4 + k as f32).rolled(swing).pitched(0.6 * swing);
        let tint = if all.lit[k] { [2.7, 2.1, 0.95] } else { [1.75, 1.95, 1.95] };
        Posed::new(PropKind::StalactiteChimes, frame.at_point([-hook[0] * s, -hook[1] * s, -hook[2] * s]), CHIME + 0.5).sized(s, s, s).piece(1 + k as u8).tinted(tint)
    })
}

/// Stone teeth close the way up out of the deep hall, until she is beaten and they sink into the ground.
fn gate(world: &Greybox) -> impl Iterator<Item = Posed> {
    let (p, (ax, az), half) = works::DOORS[works::HALL_DOOR];
    let sunk = 2.9 * smooth(0.0, works::DOOR_SINKS, world.works.doors[works::HALL_DOOR]);
    let shake = if sunk > 0.0 && sunk < 2.8 { 0.04 * (world.time * 60.0).sin() } else { 0.0 };
    (0..9).filter(move |_| sunk < 2.8).map(move |n| {
        // Two rows, one behind the gaps of the other
        let (side, back) = ((n as f32 - 4.0) * half * 0.27 + shake, if n % 2 == 0 { 0.0 } else { 0.32 });
        let long = 2.5 - 0.5 * noise(n as f32 * 3.7, 2.0) - if n % 2 == 1 { 0.45 } else { 0.0 };
        let (x, z) = (p.0 - az * side + ax * back, p.1 + ax * side + az * back);
        let mut tooth = drop_stone(V::new(x, ground(x, z) - 0.15 - sunk, z), long, n, true, false);
        // Broader than those that merely grew there
        (tooth.scale.x, tooth.scale.z) = (tooth.scale.x * 1.75, tooth.scale.z * 1.75);
        let (hook, _) = DROPS[n % 3];
        tooth.frame.at = V::new(x, ground(x, z) - 0.15 - sunk, z) - tooth.frame.x * (hook[0] * tooth.scale.x) - tooth.frame.y * (hook[1] * tooth.scale.y) - tooth.frame.z * (hook[2] * tooth.scale.z);
        tooth.tinted([1.25, 1.28, 1.30])
    })
}

/// How long the stalactites are that ring.
const CHIME: f32 = 1.9;
/// How tall the matriarch is from her crown of stone to the tips of her arms, and how high her middle hangs and lies.
const MATRIARCH: f32 = 2.9;
const HANGS: f32 = 3.95;
const LIES: f32 = 0.75;

/// Where the middle of the matriarch is, how far she has turned over (`0..=1`), and how large she still is.
fn matriarch_at(world: &Greybox) -> (V, f32, f32) {
    let all = &world.works;
    let t = all.shaken;
    let share = all.mother_height() / 4.4;
    let sway = 0.10 * (world.time * 0.9).sin() * share;
    let over = if t <= 0.0 { 0.0 } else { (smooth(0.05, works::SHE_FALLS, t) * if all.rounds >= works::ROUNDS { 1.0 } else { smooth(1.0, 0.0, share * smooth(works::SHE_FALLS + 0.1, works::SHE_FALLS + 0.2, t)) }).clamp(0.0, 1.0) };
    // Beaten for good she sinks away into her pool.
    let left = if all.rounds >= works::ROUNDS { 1.0 - smooth(3.2, 4.4, t) } else { 1.0 };
    let height = if all.rounds >= works::ROUNDS { LIES - 1.6 * (1.0 - left) } else { LIES + (HANGS - LIES) * share };
    (at(works::MOTHER) + V::new(sway, height, 0.0), over, left)
}

fn matriarch(world: &Greybox) -> Option<Posed> {
    let (middle, over, left) = matriarch_at(world);
    if left <= 0.02 {
        return None;
    }
    let (time, share) = (world.time, 1.0 - over);
    // She breathes slowly, and swells before she spits.
    let swell = share * (1.0 - (world.foes.spit_in / super::gorge_foes::SPIT_SWELLS).clamp(0.0, 1.0));
    let breath = 0.035 * (time * 1.9).sin();
    let struggle = over * 0.10 * (time * 11.0).sin();
    let wide = MATRIARCH * left * (1.0 + breath + 0.16 * swell + 0.12 * over);
    let tall = MATRIARCH * left * (1.0 - breath + 0.08 * swell - 0.28 * over);
    let frame = Frame::upright(middle, 0.33).pitched(-0.94 * TAU * 0.5 * over).rolled(struggle).at_point([0.0, -0.5 * tall, 0.0]);
    let pale = 1.9 + 0.5 * swell;
    Some(Posed::new(PropKind::MatriarchJellyfish, frame, MATRIARCH).sized(wide, tall, wide).tinted([pale, pale, pale]))
}

pub fn moving(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let inside = which(world.hero.x, world.hero.z);
    let hall = (inside == Some(1)).then(|| chimes(world).chain(matriarch(world)).chain(gate(world)));
    latches(world).chain(jellies(world)).chain(hall.into_iter().flatten()).chain(inside.map_or(Vec::new(), |k| icicles(world, k)))
}

// -------------------------------------------------------------------------------------------------------------- light

/// `(where, how far it reaches, its colour)`: what lights that cave.
fn lights(world: &Greybox, cave: usize) -> Vec<(V, f32, [f32; 3])> {
    let hero = &world.hero;
    let flicker = 1.0 + 0.03 * (world.time * 1.7).sin();
    let mut all = vec![(V::new(hero.x, hero.floor() + hero.height + 0.4, hero.z), 3.6, [0.34, 0.36, 0.36])];
    all.extend(CAVES[cave].doors.iter().map(|&(_, d, (x, z))| (at(d) + V::new(x * 1.8, 0.3, z * 1.8), 5.4, [0.86, 0.80, 0.62])));
    if cave == 0 {
        all.extend([
            (at(SKYLIGHT), 6.2, [0.92 * flicker, 0.94 * flicker, 0.80 * flicker]),
            (at(SKYLIGHT) - V::new(0.0, 0.0, 3.2), 3.6, [0.24, 0.27, 0.25]),
            (at((RIVER.0, 121.0, BED)), 5.0, [0.05, 0.22, 0.25]),
            (at((RIVER.0, 127.0, BED)), 4.5, [0.03, 0.15, 0.18]),
        ]);
        all.extend(LATCHES[..2].iter().map(|l| (at(*l) - up(0.6), 2.2, [0.16, 0.20, 0.17])));
        return all;
    }
    // The pool glows from below, she glows herself, and so does each stone as long as it sounds.
    let (middle, _, left) = matriarch_at(world);
    let pool = at((works::MOTHER.0, works::MOTHER.1, 30.0));
    all.extend([
        (pool, 9.5, [0.16, 0.42 * flicker, 0.46 * flicker]),
        (pool + V::new(0.0, 3.0, -7.0), 7.0, [0.12, 0.22, 0.26]),
        (middle, 4.5, [0.14 * left, 0.26 * left, 0.30 * left]),
        (V::new(54.5, 34.0, 130.0), 6.0, [0.18, 0.22, 0.24]),
    ]);
    all.extend(works::CHIMES.iter().zip(world.works.lit).map(|(c, lit)| (V::new(c.0, 34.4, c.1), 3.6, if lit { [0.62, 0.48, 0.16] } else { [0.12, 0.16, 0.16] })));
    all
}

/// It is never quite dark in there.
const GLOOM: [f32; 3] = [0.37, 0.45, 0.54];

/// The light of the hall, laid over what has been painted by the light of day. The picture is cut into a coarse net; for each knot
/// one looks where its ray meets the rock, and how much light comes there.
pub fn shade(world: &Greybox, cam: &Camera3D, aspect: f32) {
    let Some(cave) = which(world.eye.0, world.eye.1) else { return };
    let (floor, (above, below)) = (CAVES[cave].doors[0].1 .2, CAVES[cave].tall);
    let (across, down) = if quality::lite() { (26, 16) } else { (44, 27) };
    let ahead = (cam.target - cam.position).normalize();
    let right = ahead.cross(V::new(0.0, 1.0, 0.0)).normalize();
    let over = right.cross(ahead);
    let half = (cam.fovy.to_radians() * 0.5).tan() * 1.02;
    let lamps = lights(world, cave);
    let steps = ((above + below) / 0.52) as usize;
    let knot = |i: usize, j: usize| {
        let (u, v) = (i as f32 / across as f32 * 2.0 - 1.0, 1.0 - j as f32 / down as f32 * 2.0);
        let ray = ahead + right * (u * half * aspect) + over * (v * half);
        // Down along the ray until there is rock
        let mut hit = cam.position + ray * ((cam.position.y - floor + below) / -ray.y);
        for n in 0..=steps {
            let y = floor + above - 0.52 * n as f32;
            let p = cam.position + ray * ((cam.position.y - y) / -ray.y);
            if ground(p.x, p.z) >= y {
                // Between this step and the one before
                let (mut low, mut high) = (y, y + 0.52);
                for _ in 0..4 {
                    let middle = 0.5 * (low + high);
                    let p = cam.position + ray * ((cam.position.y - middle) / -ray.y);
                    if ground(p.x, p.z) >= middle { low = middle } else { high = middle }
                }
                hit = cam.position + ray * ((cam.position.y - low) / -ray.y);
                break;
            }
        }
        let mut light = GLOOM;
        for (from, reach, colour) in &lamps {
            let far = (hit - *from).length() / reach;
            let share = (1.0 - far * far).max(0.0).powi(2);
            (0..3).for_each(|c| light[c] += colour[c] * share);
        }
        // Upwards along the walls, and far from the hall, it fades out.
        let (road, clear) = floors().iter().map(|l| l.at(hit.x, hit.z)).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a cave has a floor");
        let deep = smooth(road + 6.4, road + 2.4, hit.y) * 0.9 + 0.1;
        // Beside the way it is darker, so that one sees the passage and not the rock it runs through.
        let near = if holds(hit.x, hit.z) { 1.0 - 0.52 * smooth(0.2, 2.0, clear.min(clear_of_roads(hit.x, hit.z))) - 0.36 * smooth(3.0, 9.0, clear) } else { 0.15 };
        let byte = |v: f32| (v * deep * near).clamp(0.0, 1.0) * 255.0;
        (cam.position + ray * 2.0, Color::new(byte(light[0]) as u8, byte(light[1]) as u8, byte(light[2]) as u8, 255))
    };
    let knots: Vec<(V, Color)> = (0..=down).flat_map(|j| (0..=across).map(move |i| (i, j))).map(|(i, j)| knot(i, j)).collect();
    unsafe {
        super::gpu::flush();
        rl::rlDisableDepthTest();
        rl::rlDisableDepthMask();
        rl::BeginBlendMode(rl::BlendMode::BLEND_MULTIPLIED as i32);
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        for j in 0..down {
            for i in 0..across {
                let k = |di: usize, dj: usize| (j + dj) * (across + 1) + i + di;
                for n in [k(0, 0), k(0, 1), k(1, 1), k(0, 0), k(1, 1), k(1, 0)] {
                    let (p, c) = knots[n];
                    rl::rlColor4ub(c.r, c.g, c.b, 255);
                    rl::rlVertex3f(p.x, p.y, p.z);
                }
            }
        }
        rl::rlEnd();
        super::gpu::flush();
        rl::EndBlendMode();
        rl::rlEnableDepthMask();
        rl::rlEnableDepthTest();
    }
}

/// A round spot with a soft rim, lying in the plane of `x` and `y`.
pub fn glow(middle: V, x: V, y: V, colour: Color) {
    const SIDES: usize = 20;
    let rim = |k: usize| {
        let (s, c) = (k as f32 * TAU / SIDES as f32).sin_cos();
        middle + x * c + y * s
    };
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        for k in 0..SIDES {
            rl::rlColor4ub(colour.r, colour.g, colour.b, colour.a);
            rl::rlVertex3f(middle.x, middle.y, middle.z);
            rl::rlColor4ub(colour.r, colour.g, colour.b, 0);
            [rim(k), rim(k + 1)].into_iter().for_each(|p| rl::rlVertex3f(p.x, p.y, p.z));
        }
        rl::rlEnd();
    }
}

/// A four-cornered sheet whose corners have colours of their own.
fn sheet(corners: [(V, Color); 4]) {
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        for k in [0, 1, 2, 0, 2, 3] {
            let (p, c) = corners[k];
            rl::rlColor4ub(c.r, c.g, c.b, c.a);
            rl::rlVertex3f(p.x, p.y, p.z);
        }
        rl::rlEnd();
    }
}

/// The dark behind an arch: the farther in, the less one sees.
fn dark(middle: V, wide: f32, tall: f32, deep: f32, soft: bool) {
    const STEPS: usize = 6;
    for n in 0..STEPS {
        let back = V::new(0.0, 0.0, -deep * n as f32 / (STEPS - 1) as f32);
        let foot = middle + back;
        // Under an arch its rim cuts off the dark; in a bare wall it fades out by itself.
        let hem = if soft { 0.0 } else { 1.0 };
        let colour = |high: f32, share: f32| rgb(0x0B1A20).alpha((0.16 + 0.12 * n as f32) * (0.72 + 0.28 * high) * share);
        let point = |side: f32, high: f32| foot + V::new(side * wide, high * tall, 0.0);
        for (a, b, near, far) in [(-0.5, -0.26, hem, 1.0), (-0.26, 0.26, 1.0, 1.0), (0.26, 0.5, 1.0, hem)] {
            for (low, high, under, over) in [(0.0, 0.55, 1.0, 1.0), (0.55, 1.0, 1.0, hem)] {
                sheet([(point(a, low), colour(low, near * under)), (point(b, low), colour(low, far * under)), (point(b, high), colour(high, far * over)), (point(a, high), colour(high, near * over))]);
            }
        }
    }
}

/// Light, water and dark: blended, and without depth of their own.
pub fn water(world: &Greybox, eye: V) {
    let (here, time) = (world.here(), world.time);
    for d in mouths().filter(|d| level(*d, here) < 45.0) {
        dark(at(d) + V::new(0.1, -0.1, -0.5), ARCH * 0.50, ARCH * 0.50, 2.2, false);
        // It breathes out a cool haze, which drips by his feet show from afar.
        for n in 0..4 {
            let t = (time * 0.22 + n as f32 * 0.25).fract();
            let p = at(d) + V::new((n as f32 * 1.9).sin() * 0.8, 0.10, -0.9 + 3.2 * t);
            glow(p, V::new(1.1 + 0.8 * t, 0.0, 0.0), V::new(0.0, 0.0, 0.55 + 0.3 * t), rgb(0xD9F2EE).alpha(0.20 * (TAU * 0.5 * t).sin()));
        }
    }
    if level(SHAFT, here) < 45.0 {
        // The deeper the hole, the less one sees of it.
        for n in 0..6 {
            let p = at(SHAFT) + up(3.6 - 0.75 * n as f32);
            (0..2).for_each(|_| glow(p, V::new(2.5, 0.0, 0.0), V::new(0.0, 0.0, 2.5), rgb(0x0B1A20).alpha(0.42)));
        }
    }
    let Some(cave) = which(here.0, here.1) else { return };
    film(world, cave, time);
    drips(world, cave, time);
    for (k, &(_, d, (x, z))) in CAVES[cave].doors.iter().enumerate() {
        glow(at(d) + V::new(x * 1.6, 0.06, z * 1.6), V::new(3.0, 0.0, 0.0), V::new(0.0, 0.0, 2.6), rgb(0xFFF1C8).alpha(0.34 + 0.03 * (time * 1.3 + k as f32).sin()));
        if z < 0.0 {
            // Seen from inside the light of day stands in the opening.
            (0..3).for_each(|n| glow(at(d) + V::new(0.1, 1.5, -2.6 + 0.5 * n as f32), V::new(1.9, 0.0, 0.0), V::new(0.0, 2.1, 0.0), rgb(0xFFF6DC).alpha(0.42)));
        }
    }
    if cave == 1 {
        return hall(world, time);
    }
    dark(SOURCE, 6.4, 5.6, 3.0, true);
    // The shaft of light, and dust that hangs in it
    let (foot, sun) = (at(SKYLIGHT) + up(0.05), V::new(0.55, 0.0, -0.9));
    let across = V::new(1.0, 0.0, 0.0);
    for n in 0..3 {
        let (low, high) = (2.3 - 0.5 * n as f32, 1.25 - 0.3 * n as f32);
        let top = foot + up(8.0) + sun * 1.6;
        let bright = |a: f32| rgb(0xFFF6D8).alpha(a);
        let part = |s: f32, a0: f32, a1: f32, s1: f32| sheet([(foot + across * (s * low), bright(a0)), (foot + across * (s1 * low), bright(a1)), (top + across * (s1 * high), bright(0.0)), (top + across * (s * high), bright(0.0))]);
        part(-1.0, 0.0, 0.17, 0.0);
        part(0.0, 0.17, 0.0, 1.0);
    }
    glow(foot, V::new(2.6, 0.0, 0.0), V::new(0.0, 0.0, 2.1), rgb(0xFFF8E0).alpha(0.26));
    for n in 0..16 {
        let (a, high) = (n as f32 * 2.4 + 0.1 * time, (n as f32 * 0.618 + time * 0.03).fract());
        let r = 1.6 * ((n * 7 % 16) as f32 / 16.0).sqrt();
        let p = foot + sun * (1.6 * high * 5.5 / 8.0) + V::new(a.cos() * r, high * 5.5, a.sin() * r * 0.6);
        flat::ball(p, 0.022, rgb(0xFFFBE8).alpha(0.75 * (high * TAU * 0.5).sin()));
    }
    // What the dial above sends down
    if world.works.dials[works::WEST].flows() {
        let from = foot + up(8.5) + V::new(0.2, 0.0, -0.2);
        super::gorge_rig::jet(from, V::new(0.0, -3.0, 0.05), SKYLIGHT.2 - 0.2, 0.42, time, eye);
        super::gorge_rig::splash(foot + V::new(0.2, -0.15, -0.1), 0.85, time, eye);
    }
}

/// The lights of the deep hall: on the matriarch one for every round she still stands, and round each stone that rings.
fn hall(world: &Greybox, time: f32) {
    let all = &world.works;
    let pool = V::new(works::MOTHER.0, 30.02, works::MOTHER.1);
    glow(pool, V::new(5.2, 0.0, 0.0), V::new(0.0, 0.0, 5.2), rgb(0x7FF3EC).alpha(0.16 + 0.03 * (time * 0.8).sin()));
    for (k, c) in works::CHIMES.iter().enumerate() {
        let tip = V::new(c.0, CEILINGS[works::HALL].0 .2 - CHIME, c.1);
        let (colour, alpha) = if all.lit[k] { (0xFFD98A, 0.55) } else { (0xBFFBF0, 0.20 + 0.05 * (time * 2.0 + k as f32 * 2.1).sin()) };
        glow(tip + up(0.7), V::new(1.25, 0.0, 0.0), V::new(0.0, 1.05, -0.8), rgb(colour).alpha(alpha));
        // Its tone spreads over the wet roof.
        for n in 0..3 {
            let t = all.swing[k] - 0.14 * n as f32;
            if (0.0..1.1).contains(&t) {
                ring(V::new(c.0, CEILINGS[works::HALL].0 .2 + 0.04, c.1), 0.4 + 3.4 * t, 0.06, rgb(0xFFE7A8).alpha(0.7 * (1.0 - t / 1.1)));
            }
        }
        if !all.lit[k] && all.shaken == 0.0 {
            let t = (time * 0.9 + k as f32 * 0.33).fract();
            flat::pill(tip - up(4.2 * t * t), 0.05, 0.055, 0.07, rgb(0xBDF3F2).alpha(0.95 * (1.0 - t)));
        }
    }
    let (middle, over, left) = matriarch_at(world);
    if left > 0.02 {
        // Upright they sit on her crown, and lying on her back round her rim.
        for n in all.rounds..works::ROUNDS {
            let a = n as f32 * TAU / 3.0 + 0.5;
            let (crown, rim) = (V::new([-0.36, 0.05, 0.42][n as usize], [1.16, 1.50, 1.16][n as usize], -0.10), V::new(a.cos() * 1.37, 0.35, a.sin() * 1.20));
            let p = middle + crown + (rim - crown) * over;
            glow(p, V::new(0.42, 0.0, 0.0), V::new(0.0, 0.34, -0.25), rgb(0xFFD98A).alpha(0.75 * left));
            flat::ball(p, 0.085 * left, rgb(0xFFF1C4));
        }
        if all.shows_belly() {
            // There he has to come down.
            let t = (time * 1.3).fract();
            ring(pool + up(0.9), 1.9 - 1.1 * t, 0.06, rgb(0xFFF1C4).alpha(0.75 * t));
        }
    }
    let since = all.shaken - works::SHE_FALLS;
    if (0.0..0.9).contains(&since) {
        // She hits the water.
        (0..3).for_each(|n| ring(pool, 0.8 + (4.6 - n as f32) * since, 0.10, rgb(0xF2FFFC).alpha(0.8 * (1.0 - since / 0.9))));
        for n in 0..14 {
            let a = n as f32 * TAU / 14.0;
            let (out, high) = (0.8 + (1.6 + 0.5 * (n % 3) as f32) * since, (4.2 + (n % 4) as f32) * since - 8.0 * since * since);
            flat::ball(pool + V::new(a.cos() * out, high.max(0.0), a.sin() * out), 0.10 * (1.0 - since), rgb(0xD9FBF8).alpha(0.9));
        }
    }
}

/// The wet stone he can hang from. The roof over it is cut away: only its water is seen, and where he hangs it draws rings.
fn film(world: &Greybox, cave: usize, time: f32) {
    CAVES[cave].strips.iter().for_each(|&k| film_on(world, k, time));
}

/// The same under one strip
pub fn film_on(world: &Greybox, k: usize, time: f32) {
    let hangs = world.cling.as_ref().map(|c| c.strip);
    let (a, b, half) = CEILINGS[k];
    // Dry stone has no film, and from far below one only sees what drips from it.
    if world.damp(k) <= 0.0 {
        return;
    }
    let near = smooth(9.0, 4.0, project(a, b, world.hero.x, world.hero.z).1) * if hangs == Some(k) { 1.0 } else { 0.42 };
    // Half dry it fails him soon: in the last second and a half it flickers and thins out.
    let left = world.cling.as_ref().filter(|c| c.strip == k).map_or(9.0, |c| c.left).min(world.damp(k));
    let near = near * smooth(-0.3, 1.5, left) * if left < 1.5 { 0.75 + 0.25 * (time * 22.0).sin() } else { 1.0 };
    let long = level(a, b);
    let (ax, az) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
    let steps = (long / 0.5) as usize;
    let point = |i: usize, side: f32| {
        let u = i as f32 / steps as f32;
        let wave = 0.10 * (i as f32 * 0.9 + side * 3.0).sin();
        at(a) + V::new(ax * long * u - az * side * (half + wave), 0.02, az * long * u + ax * side * (half + wave))
    };
    let tone = |i: usize, side: f32| {
        let ends = smooth(0.0, 0.10, i as f32 / steps as f32) * smooth(1.0, 0.90, i as f32 / steps as f32);
        let shimmer = 0.75 + 0.25 * (i as f32 * 0.7 - time * 1.3 + side * 2.0).sin();
        // It thins out towards both edges, with a brighter line shortly before them.
        rgb(if side.abs() > 0.7 { 0x9AF0EA } else { 0x3CC4CB }).alpha(near * ends * shimmer * if side.abs() > 0.95 { 0.0 } else if side.abs() > 0.7 { 0.34 } else { 0.15 })
    };
    for i in 0..steps {
        for pair in [-1.0_f32, -0.80, -0.45, 0.45, 0.80, 1.0].windows(2) {
            let (s, t) = (pair[0], pair[1]);
            sheet([(point(i, s), tone(i, s)), (point(i + 1, s), tone(i + 1, s)), (point(i + 1, t), tone(i + 1, t)), (point(i, t), tone(i, t))]);
        }
    }
    // What he can do something with up there stands before a faint light.
    let halo = |p: V, r: f32, a: f32| glow(p, V::new(r, 0.0, 0.0), V::new(0.0, 0.8 * r, -0.6 * r), rgb(0xBFFBF0).alpha(a));
    for n in (0..LATCHES.len()).filter(|&n| LATCH_STRIPS[n] == k && world.latches[n] == 0.0) {
        halo(at(LATCHES[n]) - up(0.55), 0.95, 0.34 + 0.08 * (time * 2.2).sin());
    }
    for j in (0..works::JELLIES.len()).filter(|&j| works::JELLIES[j].0 == k && world.works.gone[j] <= 0.0) {
        halo(at(works::jelly(j, world.works.time)) - up(0.2), 0.85, 0.22);
    }
    if hangs == Some(k) {
        glow(V::new(world.hero.x, a.2 + 0.02, world.hero.z), V::new(0.85, 0.0, 0.0), V::new(0.0, 0.0, 0.85), rgb(0x48B8F0).alpha(0.75));
        for n in 0..3 {
            let t = (time * 0.8 + n as f32 / 3.0).fract();
            ring(V::new(world.hero.x, a.2 + 0.03, world.hero.z), 0.35 + 1.25 * t, 0.07, rgb(0xE6FFFC).alpha(0.75 * (1.0 - t)));
        }
    }
}

pub fn ring(middle: V, r: f32, wide: f32, colour: Color) {
    const SIDES: usize = 26;
    let on = |k: usize, r: f32| {
        let (s, c) = (k as f32 * TAU / SIDES as f32).sin_cos();
        middle + V::new(c * r, 0.0, s * r)
    };
    for k in 0..SIDES {
        sheet([(on(k, r - wide), colour), (on(k + 1, r - wide), colour), (on(k + 1, r + wide), colour), (on(k, r + wide), colour)]);
    }
}

/// Beads of water let go of the wet stone, fall, and draw a ring where they hit. In the row of rings on the floor one reads from
/// below how far the wet stone reaches.
fn drips(world: &Greybox, cave: usize, time: f32) {
    let floor = |x: f32, z: f32| ground(x, z).max(if cave == 1 { 29.93 * (level((x, z, 0.0), works::MOTHER) < 5.0) as i32 as f32 } else if (x - RIVER.0).abs() < RIVER.1 { BED + 0.2 } else { -90.0 });
    CAVES[cave].strips.iter().filter(|&&k| world.damp(k) > 0.0).for_each(|&k| drips_on(k, time, floor));
}

/// The same from one strip down to `floor`
pub fn drips_on(k: usize, time: f32, floor: impl Fn(f32, f32) -> f32) {
    let (a, b, half) = CEILINGS[k];
    let long = level(a, b);
    let (ax, az) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
    let count = (long * 1.7) as usize;
    for n in 0..count {
        let (u, side) = ((n as f32 + 0.5) / count as f32, ((n * 7 % 5) as f32 / 2.0 - 1.0) * half * 0.86);
        let (x, z) = (a.0 + ax * long * u - az * side, a.1 + az * long * u + ax * side);
        let floor = floor(x, z);
        let t = (time * 0.42 + n as f32 * 0.377).fract();
        let lasts = (2.0 * (a.2 - floor).max(0.1) / 9.8).sqrt() * 0.42;
        let grows = 0.45;
        if t < grows {
            flat::ball(V::new(x, a.2 - 0.05, z), 0.065 * t / grows, rgb(0xBDF3F2));
        } else if t < grows + lasts {
            let s = (t - grows) / 0.42;
            let y = a.2 - 0.05 - 4.9 * s * s;
            flat::pill(V::new(x, y, z), 0.045, 0.05, 0.07, rgb(0xBDF3F2).alpha(0.95));
        } else {
            let s = ((t - grows - lasts) / 0.22).min(1.0);
            ring(V::new(x, floor + 0.05, z), 0.08 + 0.34 * s, 0.022, rgb(0xC9F7F4).alpha(0.8 * (1.0 - s)));
        }
    }
}

// -------------------------------------------------------------------------------------------------------- the dark door

/// The dark that closes round him on his way through a door, with a soft rim.
pub fn draw_dark(world: &Greybox, cam: &Camera3D, w: f32, h: f32) {
    let shut = world.passage.dark();
    if shut <= 0.0 {
        return;
    }
    let ink = rgb(0x0A1519);
    let hero = &world.hero;
    let middle = unsafe { rl::GetWorldToScreen(V::new(hero.x, hero.floor() + hero.height + 0.4, hero.z), *cam) };
    let middle = Vector2 { x: middle.x.clamp(0.0, w), y: middle.y.clamp(0.0, h) };
    let far = w.hypot(h) * 1.05;
    let (open, soft) = (far * (1.0 - shut).powf(1.6), far * 0.10 * (1.0 - shut).min(0.6) + h * 0.03);
    if shut >= 0.995 {
        return unsafe { rl::DrawRectangle(0, 0, w as i32 + 1, h as i32 + 1, ink) };
    }
    const SIDES: usize = 40;
    let on = |k: usize, r: f32| {
        let (s, c) = (k as f32 * TAU / SIDES as f32).sin_cos();
        // The hem of the dark is never quite round.
        let r = r * (1.0 + 0.035 * (k as f32 * TAU / SIDES as f32 * 5.0 + world.time * 2.0).sin());
        (middle.x + c * r, middle.y + s * r)
    };
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        for k in 0..SIDES {
            for (r0, r1, a0, a1) in [(open, open + soft, 0u8, 255u8), (open + soft, open + soft + far * 1.3, 255, 255)] {
                let corners = [(on(k, r0), a0), (on(k, r1), a1), (on(k + 1, r1), a1), (on(k, r0), a0), (on(k + 1, r1), a1), (on(k + 1, r0), a0)];
                for ((x, y), a) in corners.into_iter().rev() {
                    rl::rlColor4ub(ink.r, ink.g, ink.b, a);
                    rl::rlVertex2f(x, y);
                }
            }
        }
        rl::rlEnd();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chapter::{within, Chapter},
        input::ActionInput,
    };

    const DT: f32 = 1.0 / 60.0;

    fn walk(world: &mut Greybox, (x, z): (f32, f32), seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            world.step(DT, ActionInput { move_x: x, move_y: z, ..Default::default() }, |_| {});
        }
    }

    /// He pushes that way until the dark takes him, and then lets go of the pad.
    fn go_through(world: &mut Greybox, way: (f32, f32)) {
        for _ in 0..240 {
            if world.passage.is_on() {
                break;
            }
            walk(world, way, 1.5 * DT);
        }
        walk(world, (0.0, 0.0), 1.4);
    }

    /// Whoever walks into a mouth stands in the hall a moment later, and whoever turns round there comes out where he went in.
    #[test]
    fn a_mouth_leads_in_and_out_again() {
        within(Chapter::Gorge, || {
            for (outer, inner, (x, z)) in CAVES.iter().flat_map(|c| c.doors) {
                let mut world = Greybox::new();
                world.foes.quiet = true;
                world.works.open_all();
                world.put((outer.0, outer.1 + 1.0, outer.2));
                go_through(&mut world, (0.0, -1.0));
                let here = world.here();
                assert!(level(here, inner) < 4.0 && holds(here.0, here.1) && !world.passage.is_on(), "from {outer:?} he comes to {here:?}");
                go_through(&mut world, (x, z));
                let here = world.here();
                assert!(level(here, outer) < 6.0 && !holds(here.0, here.1), "from {inner:?} he comes back to {here:?}");
                assert!(world.stands() && here.2 < outer.2 + 0.3, "{here:?}");
            }
        });
    }

    /// The far door of the deep hall lies too high for him to get in there from outside.
    #[test]
    fn the_far_door_of_the_deep_hall_leads_out_only() {
        let (outer, _, _) = CAVES[1].doors[1];
        let below = gorge().support_below(-108.0, -46.2, 30.3, 0).0;
        assert!(outer.2 - below >= 3.0, "{below}");
    }

    /// Nobody goes through a door by standing in it, and the leap is hidden: when he is set down the picture is all dark.
    #[test]
    fn the_dark_is_shut_when_he_leaps() {
        within(Chapter::Gorge, || {
            let d = CAVES[0].doors[0].0;
            let mut world = Greybox::new();
            world.put((d.0, d.1 - 0.8, d.2));
            walk(&mut world, (0.0, 0.0), 1.0);
            assert!(!holds(world.hero.x, world.hero.z) && !world.passage.is_on());
            for _ in 0..240 {
                let (was, dark) = (world.here(), world.passage.dark());
                world.step(DT, ActionInput { move_y: -1.0, ..Default::default() }, |_| {});
                if level(was, world.here()) > 5.0 {
                    assert!(dark > 0.98 && world.passage.dark() > 0.98, "{dark}");
                    return;
                }
            }
            panic!("he never leaps");
        });
    }

    /// Down the shaft beside the dial one falls into the pool under the skylight, and there is no way back up.
    #[test]
    fn the_shaft_ends_in_the_pool() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            world.put((-76.6, 63.2, 4.5));
            walk(&mut world, (-0.45, 0.9), 0.8);
            walk(&mut world, (0.0, 0.0), 2.0);
            assert!(world.stands() && level(world.here(), SKYLIGHT) < 1.0 && world.hero.wet(), "{:?}", world.here());
            assert!(doors().iter().filter(|d| d.shaft).count() == 1 && doors().len() == 2 * 2 * CAVES.len() + 1);
        });
    }

    /// The hall is a passage of bare stone: walls close beside the way on the far side, nothing before it that hides him, and
    /// nothing grows there.
    #[test]
    fn the_cave_is_a_passage_of_stone() {
        for l in gorge().layers.iter().filter(|l| is_dry(l) && l.a != l.b) {
            for k in 0..=6 {
                let u = k as f32 / 6.0;
                let (x, z) = (l.a.0 + (l.b.0 - l.a.0) * u, l.a.1 + (l.b.1 - l.a.1) * u);
                let floor = l.at(x, z).0;
                let eye = V::new(x, floor + 0.36, z);
                assert!(!super::super::garden::gorge_land::hides(eye, eye + V::new(4.4, 10.6, 13.5) * 1.5), "rock hides ({x:.1}, {z:.1})");
                let wall = (0..24).any(|n| ground(x, z - 0.6 * n as f32) > floor + 3.4);
                assert!(wall, "no wall behind ({x:.1}, {z:.1})");
            }
        }
        // Wherever he is in there, stone is all the camera sees, also with the widest view.
        for l in gorge().layers.iter().filter(|l| holds(l.a.0, l.a.1)) {
            let cave = which(l.a.0, l.a.1);
            for (dx, dz) in [(-20.0, 0.0), (20.0, 0.0), (-20.0, 24.0), (20.0, 24.0), (0.0, 24.0), (0.0, -12.0)] {
                assert!([l.a, l.b].iter().all(|p| which(p.0 + dx, p.1 + dz) == cave), "one sees out of the cave from {:?}", l.a);
            }
        }
        assert!(standing().iter().all(|p| !holds(p.x, p.z) || p.kind == PropKind::SouthCavernArch), "something grows in the cave");
    }

    /// What is left of the roof hangs as high as the wet stone, and beside it: never between him and the camera.
    #[test]
    fn the_eaves_hang_behind_him() {
        for (k, cave) in CAVES.iter().enumerate() {
            for (x, z, under, _) in eaves(k) {
                for (a, b, half) in cave.strips.iter().map(|&s| CEILINGS[s]) {
                    assert!((-0.05..0.2).contains(&(under - a.2)), "{under}");
                    let (u, d) = project(a, b, x, z);
                    assert!(d > half * 0.45 || z < a.1 + (b.1 - a.1) * u, "at {x:.1} the edge lies over him");
                }
            }
        }
        // He can hang from it wherever it is wet, and beneath he has room for both his jumps.
        for (a, b, _) in CAVES.iter().flat_map(|c| c.strips).map(|&s| CEILINGS[s]) {
            for k in 0..=8 {
                let u = k as f32 / 8.0;
                assert!(ground(a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u) < a.2 - 4.0);
            }
        }
    }

    /// Every piece the caves pose is in its model.
    #[test]
    fn whatever_hangs_or_stands_there_is_in_its_model() {
        within(Chapter::Gorge, || {
            for inner in CAVES.map(|c| c.doors[0].1) {
                let mut world = Greybox::new();
                world.put(inner);
                for posed in moving(&world) {
                    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props").join(crate::wpe::prop_spec(posed.kind).glb);
                    let pieces = crate::glb::pieces(&std::fs::read(file).unwrap()).unwrap();
                    assert!(KINDS.contains(&posed.kind) && pieces.get(posed.piece as usize).is_some_and(|p| p.is_some()), "{:?} has no piece {}", posed.kind, posed.piece);
                }
            }
        });
    }

    /// The matriarch hangs under the roof with her crown up, lies in her pool on her back when he has to strike, hangs there again
    /// after that, and is gone once she is beaten.
    #[test]
    fn the_matriarch_turns_over_when_she_falls() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            world.put(CAVES[1].doors[0].1);
            let roof = CEILINGS[works::HALL].0 .2;
            let now = |world: &Greybox| (matriarch_at(world), matriarch(world).map(|p| p.frame.y.y));
            let ((middle, over, _), crown) = now(&world);
            assert!(over == 0.0 && crown.unwrap() > 0.98 && middle.y + 0.5 * MATRIARCH < roof + 0.1, "{middle:?} {crown:?}");
            for t in [0.8, 1.5, 3.0] {
                world.works.shaken = works::SHE_FALLS + t * 0.8;
                assert!(world.works.shows_belly());
                let ((middle, over, _), crown) = now(&world);
                assert!(over > 0.95 && crown.unwrap() < -0.8 && middle.y < 31.2, "after {t} s: {middle:?} {over} {crown:?}");
            }
            world.works.shaken = 0.0;
            assert!(now(&world).1.unwrap() > 0.98);
            (world.works.rounds, world.works.shaken) = (works::ROUNDS, 9.0);
            assert!(now(&world).1.is_none());
        });
    }
}
