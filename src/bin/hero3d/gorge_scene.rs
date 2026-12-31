//! What stands and lives in the gorge as models, and how each of them is posed: the altar with its twelve bells, the mother of
//! the winds and her children, lanterns, frogs, moss, flowers, and what grows beside the roads.
//!
//! The rules live elsewhere (`gorge_world`, `gorge_story`, `gorge_foes`, `moisture_bloom`). Here their state becomes poses,
//! and nothing here changes it. The same state always gives the same picture.
use super::{
    flat,
    garden::{
        gorge_land::{clear_of_roads, ground, RING},
        noise, rgb,
    },
    gorge::{at, up},
    gorge_cairns::RADII,
    gorge_caves as caves,
    gorge_foes::{FIRST, SECOND},
    gorge_herd as herd,
    gorge_rig as rig,
    gorge_story::{Scene, MOTHER, PUPIL, RISES},
    gorge_trail::{heart, SLOPES},
    gorge_travel::LAMPS,
    gorge_west as west,
    gorge_world::{level, Greybox, ALTAR},
    gorge_works as works,
    moisture_bloom::{pads, Kind, SOAKED},
    pose::{mix, Frame, Posed},
    scene::Rng,
    waterfall_climb::faces,
    wind_draft::{Needs, DRAUGHTS},
    world_spec::{smooth, CAMERA_SIDE, SPRITE_TOTAL},
    world_spec_ch2::{gorge, Step, P},
    wpe::{ground_placement, prop_spec, PropKind, PropPlacement},
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

/// Everything that is loaded for it.
pub const KINDS: [PropKind; 32] = [
    PropKind::WindMother, PropKind::WindSprite, PropKind::SpriteCrown, PropKind::AltarCurb, PropKind::AltarBell, PropKind::ShrineLantern,
    PropKind::WindToad, PropKind::ElasticMossPad, PropKind::Bellflower, PropKind::BambooClump, PropKind::CanopyTree, PropKind::CliffTree,
    PropKind::GreenPine, PropKind::DustedPine, PropKind::SnowPine, PropKind::MossyBoulder, PropKind::SnowBoulder, PropKind::CliffButtress,
    PropKind::RiverPebble, PropKind::FernBush, PropKind::HedgeShrub, PropKind::Wildflower, PropKind::GrassTuft, PropKind::MossVines, PropKind::LilyPad,
    PropKind::BambooViaduct, PropKind::BrittleBamboo, PropKind::Drawbridge, PropKind::BambooFlume, PropKind::DiverterDisc, PropKind::HydraulicPillar, PropKind::BambooRamp,
];

// ------------------------------------------------------------------------------------------------------------ the altar

/// The middle of each piece of the ring, in degrees from east over south, clear of all six roads. Two bells hang on each.
const PIECES: [f32; 6] = [108.2, 127.0, 145.8, 201.0, 260.0, 325.0];
const CURB_SIZE: f32 = 2.7;
/// The model is a third of a circle with this radius; `bend_curb` lays it along the ring.
const CURB_BENT: f32 = 0.458;
const CURB_HALF: f32 = 1.23;
const CURB_MIDDLE: f32 = 0.34;
/// Where its bells hang, how long they are and how they are turned, as `tools/scene/rig_gorge.py` has it.
const HOOKS: [([f32; 3], f32); 2] = [([-0.196, 0.345, -0.076], 32.0), ([0.191, 0.345, -0.085], -30.0)];
const BELL: f32 = 0.125;
/// The roads into the altar: their direction, and half their width, in degrees as seen from its middle.
pub const ROADS: [(f32, f32); 6] = [(1.0, 16.5), (41.0, 10.5), (80.0, 15.0), (173.0, 12.6), (229.0, 11.5), (291.0, 13.5)];

/// What else stands in the ring: the lantern, and the heap of stones over the slope to the west.
const TAKEN: [(f32, f32); 2] = [(67.2, 6.0), (158.0, 3.5)];

/// How the points of the curb lie once it follows the ring of the altar. What stands on it leans with it.
pub fn bend_curb(p: V, n: V) -> (V, V) {
    let ring = RING / CURB_SIZE;
    let turned = p.x.atan2(CURB_MIDDLE - p.z);
    let out = p.x.hypot(CURB_MIDDLE - p.z) - CURB_BENT;
    let new = turned * CURB_BENT / ring;
    let at = V::new((ring + out) * new.sin(), p.y, ring - (ring + out) * new.cos());
    let (s, c) = (new - turned).sin_cos();
    // From the old direction to the new one, about the upright axis
    (at, V::new(n.x * c - n.z * s, n.y, n.x * s + n.z * c))
}

fn curb(k: usize) -> Frame {
    let (s, c) = PIECES[k].to_radians().sin_cos();
    Frame::upright(at(ALTAR) + V::new(c * RING, -0.05, s * RING), (-c).atan2(-s))
}

/// Where low stones close the ring: between the pieces and the roads, as angles in radians.
pub fn rim_gaps() -> Vec<(f32, f32)> {
    let half = (CURB_HALF * CURB_BENT * CURB_SIZE / RING).to_degrees();
    let mut taken: Vec<(f32, f32)> = PIECES.iter().map(|a| (a - half, a + half)).chain(ROADS.iter().chain(&TAKEN).map(|&(a, w)| (a - w, a + w))).collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Some of them overlap.
    let mut most = f32::NEG_INFINITY;
    let ends: Vec<f32> = taken.iter().map(|t| { most = most.max(t.1); most }).collect();
    let next = |k: usize| if k + 1 < taken.len() { taken[k + 1].0 } else { taken[0].0 + 360.0 };
    (0..taken.len()).map(|k| (ends[k], next(k))).filter(|(a, b)| b - a > 3.0).map(|(a, b)| (a.to_radians(), b.to_radians())).collect()
}

/// The bells swing in the breeze that wanders round the ring; whoever has just come home sets his own going.
fn bells(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let home = world.story.counted(world.sprites).count_ones();
    let calls = world.story.column(world.blessed) > 1.0;
    let time = world.time;
    (0..12u32).map(move |n| {
        let (hook, turn) = HOOKS[n as usize % 2];
        let (bent, _) = bend_curb(V::new(hook[0], hook[1], hook[2]), V::new(0.0, 1.0, 0.0));
        let stand = curb(n as usize / 2);
        let top = stand.point([bent.x * CURB_SIZE, bent.y * CURB_SIZE, bent.z * CURB_SIZE]);
        let lit = n < home;
        // The newest one rings as long as its sprite is on the way into the count, and dies away.
        let ringing = world.story.flights.iter().map(|f| f.t).fold(0.0, f32::max);
        let rings = if lit && n + 1 == home && ringing > 0.0 { 0.5 } else { 0.0 };
        let wide = if calls { 0.30 } else if lit { 0.13 } else { 0.045 } + rings;
        let pace = if calls { 5.2 } else { 2.9 };
        let gust = 0.6 + 0.4 * (time * 0.7 - n as f32 * 0.52).sin();
        let swing = wide * gust * (time * pace + n as f32 * 1.9).sin();
        let size = BELL * CURB_SIZE;
        let hang = Frame { at: top, ..stand }.yawed(turn.to_radians()).pitched(swing).rolled(0.4 * swing * (time * 0.9 + n as f32).cos());
        let tint = if lit { [1.05, 1.42, 1.24] } else { [1.0; 3] };
        Posed::new(PropKind::AltarBell, hang.at_point([0.0, -size, 0.0]), 0.5).sized(size, size, size).tinted(tint)
    })
}

/// A drop of light in the basin under every bell that a sprite has lit.
fn bell_lights(world: &Greybox) {
    let home = world.story.counted(world.sprites).count_ones();
    for n in 0..home.min(12) {
        let (hook, _) = HOOKS[n as usize % 2];
        let (bent, _) = bend_curb(V::new(hook[0], 0.21, hook[2]), V::new(0.0, 1.0, 0.0));
        let p = curb(n as usize / 2).point([bent.x * CURB_SIZE, bent.y * CURB_SIZE, bent.z * CURB_SIZE]);
        let pulse = 0.85 + 0.15 * (world.time * 2.2 + n as f32).sin();
        flat::ball(p, 0.17 * pulse, rgb(0x8FF0CB).alpha(0.34));
        flat::ball(p, 0.085, rgb(0xD9FFF0));
    }
}

/// How tall she is, asleep and awake.
const TALL: f32 = 3.15;
/// Asleep she has sunk together to this share of it.
const LOW: f32 = 0.84;

fn mother(world: &Greybox) -> Posed {
    let (story, time) = (&world.story, world.time);
    let risen = story.risen(world.is_awake(), world.blessed);
    // Slow and deep asleep, a little quicker awake. Whatever she loses in height she gains in width.
    let breath = (time * if risen > 0.0 { 1.7 } else { 1.05 }).sin();
    let deep = 0.022 - 0.008 * risen;
    let tall = LOW + (1.0 - LOW) * smooth(0.0, 0.45, risen) + 0.05 * smooth(0.45, 1.0, risen) + deep * breath;
    let wide = 1.0 + 0.36 * (1.0 - tall);
    let lift = 0.10 * risen + 0.16 * smooth(0.45, 1.0, risen) + 0.04 * risen * (time * 1.3).sin();
    let lean = if matches!(story.scene, Some((Scene::Teaches, _))) { 0.07 * story.intimate() } else { 0.0 };
    let frame = Frame::upright(at(MOTHER) + up(lift - 0.03), 0.0).pitched(lean).rolled(0.012 * (time * 0.8).sin());
    // She blinks now and then, and before she is up her eyes stay shut.
    let blinks = (time * 0.31).fract() * 3.2 < 0.10;
    Posed::new(PropKind::WindMother, frame, 1.9).sized(TALL * wide, TALL * tall, TALL * wide).eyes_shut(risen < 0.18 || blinks).tinted([1.10, 1.10, 1.08])
}

/// Those with a crown.
const CROWNS: [u8; 3] = [5, 10, 14];
const CHILD: f32 = 0.84;
/// Where the crown sits on a child, in its own size, and how large it is there.
const CROWN_AT: f32 = 0.655;
const CROWN: f32 = 1.55;

/// One of her children hovers at `p` and looks to `yaw`; `lean` tips it into its flight.
fn child(p: V, n: u8, yaw: f32, lean: f32, time: f32, size: f32) -> impl Iterator<Item = Posed> {
    let beat = (time * 3.1 + n as f32 * 1.3).sin();
    let (tall, wide) = (1.0 + 0.045 * beat, 1.0 - 0.028 * beat);
    let s = CHILD * size;
    let frame = Frame::upright(p - up(0.42 * s), yaw).pitched(lean).rolled(0.09 * (time * 2.1 + n as f32 * 0.7).sin());
    let body = Posed::new(PropKind::WindSprite, frame, 0.6 * size).sized(s * wide, s * tall, s * wide);
    let crown = Posed { kind: PropKind::SpriteCrown, frame: frame.at_point([0.0, CROWN_AT * s * tall, 0.0]), tint: [1.42, 1.30, 1.05], cull: 0.4, ..body }.sized(CROWN * s, CROWN * s, CROWN * s);
    std::iter::once(body).chain(CROWNS.contains(&n).then_some(crown))
}

/// Towards the camera, so that one sees its face.
pub fn to_camera() -> f32 {
    CAMERA_SIDE.0.atan2(CAMERA_SIDE.1)
}

fn children(world: &Greybox) -> Vec<Posed> {
    let (story, time) = (&world.story, world.time);
    let home = story.counted(world.sprites);
    let mut all = Vec::new();
    // Up from where it was found, in a widening spiral
    for f in story.flights.iter().filter(|f| f.t < RISES) {
        let u = smooth(0.0, RISES, f.t);
        let p = at(f.from) + V::new((f.t * 9.0).cos() * 0.6 * u, 1.0 + 3.6 * u, (f.t * 9.0).sin() * 0.6 * u);
        all.extend(child(p, f.sprite, f.t * 9.0, 0.2, time, 1.0));
    }
    for (k, n) in (1..=SPRITE_TOTAL as u8).filter(|n| home & 1 << (n - 1) != 0 && !(*n == 15 && world.blessed)).enumerate() {
        let (ring, slot) = (k / 8, k % 8);
        let pace = if ring == 0 { 0.40 } else { -0.32 };
        let a = slot as f32 * TAU / 8.0 + time * pace;
        let r = 5.2 - 0.9 * ring as f32;
        let round = V::new(a.cos() * r, 1.75 + 1.15 * ring as f32 + 0.2 * (time * 1.8 + k as f32).sin(), a.sin() * r);
        // During the lesson they look on from behind her, left and right.
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let row = (k / 2) as f32;
        let back = V::new(side * (2.3 + 0.72 * (row % 4.0) + 0.3 * (row / 4.0).floor()), 0.9 + 1.05 * (row / 4.0).floor() + 0.35 * (row % 2.0) + 0.1 * (time * 2.2 + k as f32).sin(), -2.2 - 0.5 * (row % 4.0));
        let close = story.intimate();
        // On its round it looks where it flies, but never turns its back to the camera altogether.
        let (dx, dz) = (-a.sin() * pace.signum(), a.cos() * pace.signum());
        let (cx, cz) = CAMERA_SIDE;
        let share = 0.75 + 1.2 * close;
        let yaw = (dx + cx * share).atan2(dz + cz * share);
        all.extend(child(at(ALTAR) + round + (back - round) * close, n, yaw, 0.12 * (1.0 - close), time + k as f32, 1.0));
    }
    // The one of the gate flies ahead from wind to wind.
    if world.blessed && !story.cleared && world.sprites & 1 << 14 != 0 {
        let next = DRAUGHTS.iter().filter(|d| d.needs == Needs::Blessing).find(|d| d.foot.1 < world.here().1 - 1.0);
        let p = next.map_or(V::new(8.0, 28.2, -22.5), |d| V::new(d.foot.0, d.top - 1.6, d.foot.1));
        all.extend(child(p + V::new(0.35 * (time * 1.7).sin(), 0.25 * (time * 2.6).sin(), 0.0), 15, to_camera(), 0.0, time, 1.0));
    }
    all
}

// ------------------------------------------------------------------------------------------------- along the roads

/// Whoever still waits to be found.
fn waiting(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let time = world.time;
    gorge().stations.iter().enumerate().filter_map(move |(k, s)| match s.what {
        Step::Sprite(n) if world.sprites & 1 << (n - 1) == 0 => Some((k, n)),
        _ => None,
    }).flat_map(move |(k, n)| {
        let p = where_it_waits(world, n) + up(1.0 + 0.12 * (time * 2.0 + k as f32 * 2.4).sin());
        // It looks round for him once he is near.
        let him = world.here();
        let near = smooth(9.0, 5.0, (him.0 - p.x).hypot(him.1 - p.z));
        let (cx, cz) = CAMERA_SIDE;
        let d = (him.0 - p.x).hypot(him.1 - p.z).max(0.1);
        let yaw = (cx + (him.0 - p.x) / d * near * 0.8).atan2(cz + (him.1 - p.z) / d * near * 0.8);
        child(p, n, yaw, 0.0, time + n as f32, 1.0)
    })
}

/// Where the sprite `n` hovers as long as it is not found.
pub fn where_it_waits(world: &Greybox, n: u8) -> V {
    let free = world.is_free(n);
    // Two hover beyond the cliff until the wind turns.
    let far = match n {
        11 if !free => 1.0,
        // Blown in from beyond the brink
        15 if world.works.side_gate < works::BROUGHT => 1.0 - smooth(0.3, works::BROUGHT, world.works.side_gate),
        _ => 0.0,
    };
    let beyond = if n == 15 { V::new(-1.5 * far, 1.6 * far, -8.0 * far) } else { V::new(5.5 * far, 0.6 * far, 3.0 * far) };
    // One sits on the far pan of the scale in the ravine.
    if n == 9 && !free {
        return west::far_pan(works::RAVINE);
    }
    // Two sit in cages of their own a few steps away.
    let caged = super::gorge_foes::CAGES.iter().find(|c| c.0 == n && !free);
    at(caged.map_or(super::gorge_story::nest(n), |c| c.1)) + beyond
}

/// Dry moss lies flat and brown. Water makes it rise, green, and then it springs.
fn moss(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    pads().iter().enumerate().filter(|(_, p)| p.kind == Kind::Moss).map(|(k, pad)| {
        let t = world.moisture.pressed[k];
        let press = 0.55 * (-5.0 * t).exp() * (t * 22.0).cos();
        let wet = (world.moisture.wet[k] / SOAKED * 4.0).min(1.0);
        let tall = (0.11 + 0.24 * wet) * (1.0 - press);
        let wide = 2.45 * (1.0 + 0.16 * press + 0.02 * wet);
        let frame = Frame::upright(at(pad.at) - up(0.02), k as f32 * 2.1);
        Posed::new(PropKind::ElasticMossPad, frame, 1.4).sized(wide, tall / 0.389, wide).tinted(mix([1.08, 0.94, 0.74], [1.02, 1.10, 0.96], wet))
    })
}

/// A stone of the radius `size` round `middle`, that has rolled by the angle `turn` on its way.
pub fn stone(middle: V, size: f32, way: (f32, f32), turn: f32, k: usize) -> Posed {
    /// Half as high as the model of a boulder is, and its half width.
    const MIDDLE: f32 = 0.51;
    const HALF: f32 = 0.77;
    if caves::holds(middle.x, middle.z) {
        // No moss grows on the stones of a cave.
        let s = size / 0.475;
        let frame = Frame::upright(middle, way.0.atan2(way.1)).pitched(turn).yawed(k as f32 * 1.7).at_point([0.0, -0.365 * 1.24 * s, 0.0]);
        return Posed::new(PropKind::RollingBoulder, frame, size * 1.3).sized(s, 1.24 * s, s).tinted([1.0, 1.04, 1.10]);
    }
    let s = size / HALF;
    let frame = Frame::upright(middle, way.0.atan2(way.1)).pitched(turn).yawed(k as f32 * 1.7).at_point([0.0, -MIDDLE * 0.93 * s, 0.0]);
    let light = 0.94 + 0.12 * (k as f32 * 0.618).fract();
    Posed::new(PropKind::MossyBoulder, frame, size * 1.3).sized(s, 0.93 * s, s).tinted([light; 3])
}

/// The heaps above the slopes, which tremble before they let go of a stone, and the stones on their way down. A stone turns about
/// its own middle as it rolls.
fn stones(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let (trail, time) = (&world.trail, world.trail.time);
    SLOPES.iter().enumerate().flat_map(move |(k, slope)| {
        let shake = trail.shake(k);
        let heaps = slope.heaps().into_iter().enumerate().flat_map(move |(h, heap)| {
            [(0.26, 0.0, 0.20), (-0.17, 0.27, 0.20), (-0.17, -0.27, 0.20), (0.0, 0.0, 0.60)].into_iter().enumerate().map(move |(n, (ahead, aside, high))| {
                let jump = 0.05 * shake * (time * 50.0 + n as f32 * 2.0).sin();
                let (x, z) = slope.way;
                let middle = at(heap) + V::new(x * ahead - z * aside, high + jump, z * ahead + x * aside);
                stone(middle, 0.36, slope.way, 0.0, 4 * h + n)
            })
        });
        let rolling = trail.slopes[k].rocks.iter().enumerate().map(move |(n, r)| stone(at(r.at) + up(heart(r)), RADII[r.size] * r.left(), r.v, r.turn, n));
        heaps.chain(rolling)
    })
}

/// Whether the frog `k` is one of the models: beaten and on its back it still is a plain shape.
pub fn is_frog_modelled(world: &Greybox, k: usize) -> bool {
    !(k == SECOND && world.foes.summit.beat >= 1)
}

fn frogs(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let (all, time) = (&world.foes, world.time);
    all.frogs.iter().enumerate().filter(move |(k, _)| all.is_there(*k) && is_frog_modelled(world, *k)).map(move |(k, f)| {
        let size = if k >= FIRST { 1.25 } else { 1.0 };
        let puff = f.puff();
        let breath = 0.03 * (time * 2.4 + k as f32).sin();
        // Flat it fills up again little by little.
        let empty = if f.flat > 0.0 { smooth(0.0, 1.2, f.flat) } else { 0.0 };
        let shake = if f.blows() { 0.03 * (time * 40.0).sin() } else { 0.0 };
        let wide = size * (1.0 + 0.26 * puff + 0.30 * empty + breath);
        let tall = size * (1.0 + 0.16 * puff - 0.62 * empty - breath).max(0.3);
        let frame = Frame::upright(at(f.at) - up(0.03), f.face.0.atan2(f.face.1) + shake);
        Posed::new(PropKind::WindToad, frame, 1.3 * size).sized(wide, tall, wide).tinted([1.0 + 0.10 * puff, 1.0 + 0.14 * puff, 1.0])
    })
}

/// All that moves, within `reach` metres of `focus`.
pub fn moving(world: &Greybox, focus: P, reach: f32) -> impl Iterator<Item = Posed> + '_ {
    let near = move |p: &Posed| (p.frame.at.x - focus.0).hypot(p.frame.at.z - focus.1) < reach;
    let altar = std::iter::once(mother(world)).chain(bells(world));
    altar.chain(children(world)).chain(waiting(world)).chain(moss(world)).chain(frogs(world)).chain(stones(world)).chain(rig::moving(world)).chain(herd::moving(world)).chain(caves::moving(world)).chain(west::moving(world)).filter(near)
}

/// The flames of the lanterns, `[x, y, z, glow]`.
pub fn flames(world: &Greybox) -> impl Iterator<Item = [f32; 4]> + '_ {
    LAMPS.iter().enumerate().map(|(n, l)| [l.0, l.2 + 1.13, l.1, if world.lamps & 1 << n != 0 { 1.0 } else { 0.0 }])
}

// ------------------------------------------------------------------------------------------------------- what stands

pub fn put(kind: PropKind, at: V, turn: f32, scale: [f32; 3]) -> PropPlacement {
    let [wide, _, deep] = prop_spec(kind).bounds_m;
    PropPlacement {
        kind,
        x: at.x,
        y: at.y,
        z: at.z,
        rot: [0.0, turn, 0.0],
        leans: [0.0; 2],
        scale,
        tint: [1.0; 3],
        moss: 0.0,
        cull_radius: 0.5 * (wide * scale[0]).hypot(deep * scale[2]) + 0.1,
        pinned: true,
    }
}

/// Everything that never moves.
pub fn standing() -> Vec<PropPlacement> {
    let mut all: Vec<PropPlacement> = (0..PIECES.len())
        .map(|k| {
            let f = curb(k);
            put(PropKind::AltarCurb, f.at, f.z.x.atan2(f.z.z), [CURB_SIZE; 3])
        })
        .collect();
    all.extend(LAMPS.iter().enumerate().map(|(n, l)| put(PropKind::ShrineLantern, at(*l) - up(0.04), 0.4 + n as f32, [1.0; 3])));
    // Bellflowers, out of his reach
    for (k, s) in gorge().stations.iter().enumerate().filter(|(_, s)| matches!(s.what, Step::Prop(_))) {
        let p = gorge().verge(k);
        let foot = ground(p.0, p.1);
        let y = if (foot - p.2).abs() < 1.2 { foot } else { p.2 };
        all.push(put(PropKind::Bellflower, V::new(p.0, y - 0.05, p.1), s.s, [1.05; 3]));
    }
    all.extend(rig::standing());
    all.extend(caves::standing());
    all.extend(west::standing());
    all.extend(growth());
    all
}

/// Whether something `tall` metres high and `r` wide that stands on the ground at `(x, z)` would hide a road behind it.
fn screens(x: f32, z: f32, tall: f32, r: f32) -> bool {
    let foot = ground(x, z);
    let (cx, cz) = CAMERA_SIDE;
    (1..=14).map(|n| n as f32 * 0.7).any(|away| {
        [-r, 0.0, r].iter().any(|aside| {
            let (px, pz) = (x - cx * away + cz * aside, z - cz * away - cx * aside);
            clear_of_roads(px, pz) < 0.1 && foot + tall > ground(px, pz) + 0.1 + 0.746 * (away - r * 0.7).max(0.0)
        })
    })
}

/// Whether anything of the gorge itself is in the way there: another road above, a leap through the air, falling water.
fn is_taken(x: f32, z: f32, tall: f32, r: f32) -> bool {
    let y = ground(x, z);
    let over = gorge().layers.iter().any(|l| {
        let (top, out) = l.at(x, z);
        out < r + 0.4 && top > y - 0.6 && top < y + tall + 1.5
    });
    let leaps = gorge().links.iter().filter(|l| !l.how.is_door()).any(|l| {
        let (u, d) = super::world_spec_ch2::project(l.from, l.to, x, z);
        let way = l.from.2 + (l.to.2 - l.from.2) * u;
        d < r + 1.5 && way > y - 1.0 && way < y + tall + 1.0
    });
    let falls = faces().iter().any(|f| {
        let (dx, dz) = (x - f.foot.0, z - f.foot.1);
        let (into, across) = (dx * f.into.0 + dz * f.into.1, (dx * f.along().0 + dz * f.along().1).abs());
        across < f.half + 0.9 + r && (-3.0..5.0).contains(&into) && y < f.top.2 + 2.0 && y > f.foot.2 - 2.0
    });
    let lamp = LAMPS.iter().any(|&l| level(l, (x, z, 0.0)) < 1.1 + r);
    let wet = gorge().waters().iter().any(|&(a, b, half)| super::world_spec_ch2::project(a, b, x, z).1 < half + 0.5 + r * 0.6)
        || rig::CATCHES.iter().any(|&(p, half)| level(p, (x, z, 0.0)) < half + 1.6 + r);
    let altar = level(ALTAR, (x, z, 0.0)) < RING + 0.55 + r;
    over || leaps || falls || lamp || wet || altar
}

/// Trees, bamboo, rocks and flowers beside the roads. The foot of the gorge belongs to the bamboo, its middle to trees that
/// cling to the rock, its top to the snow.
fn growth() -> Vec<PropPlacement> {
    const SIDE: f32 = 1.6;
    let mut rng = Rng(0x2b7e_1516);
    let mut all: Vec<PropPlacement> = Vec::new();
    let span = |get: fn(&P) -> f32| {
        let ends = || gorge().layers.iter().flat_map(|l| [get(&l.a), get(&l.b)]);
        (((ends().fold(f32::INFINITY, f32::min) - 14.0) / SIDE) as i32, ((ends().fold(f32::NEG_INFINITY, f32::max) + 14.0) / SIDE) as i32)
    };
    let ((x0, x1), (z0, z1)) = (span(|p| p.0), span(|p| p.1));
    let mut rooms: std::collections::HashMap<(i32, i32), Vec<(f32, f32, f32)>> = Default::default();
    for j in z0..=z1 {
        for i in x0..=x1 {
            let [a, b, pick, size, turn, tone] = std::array::from_fn(|_| rng.next());
            let (x, z) = ((i as f32 + a) * SIDE, (j as f32 + b) * SIDE);
            let clear = clear_of_roads(x, z);
            if caves::holds(x, z) || caves::is_mouth(x, z) || !(0.35..11.0).contains(&clear) {
                continue;
            }
            let y = ground(x, z);
            let steep = (ground(x + 0.6, z) - ground(x - 0.6, z)).hypot(ground(x, z + 0.6) - ground(x, z - 0.6)) / 1.2;
            let grove = noise(x * 0.12 - 7.0, z * 0.12 + 3.0);
            let near = clear < 1.3;
            use PropKind::*;
            // Kind, how large, how far it takes up room, how tall, how deep in the ground
            let (kind, scale, r, tall, sunk) = match pick {
                p if p < 0.36 && grove > 0.44 && y < 40.0 && !near => {
                    let s = 3.9 + 2.3 * size;
                    (BambooClump, [s, s, s], 0.24 * s, s, 0.16)
                }
                p if p < 0.42 && y < 34.0 && clear > 3.6 => (CanopyTree, [0.85 + 0.3 * size; 3], 2.0, 4.6, 0.15),
                p if p < 0.45 && (10.0..80.0).contains(&y) && !near => (CliffTree, [0.9 + 0.35 * size; 3], 1.5, 3.6, 0.25),
                p if p < 0.45 && y >= 30.0 && !near => {
                    let kind = if y > 78.0 { SnowPine } else if y > 56.0 { DustedPine } else { GreenPine };
                    (kind, [0.7 + 0.35 * size; 3], 1.2, 4.6, 0.15)
                }
                p if p < 0.53 && !near => {
                    let s = 0.75 + 0.9 * size * size;
                    (if y > 78.0 { SnowBoulder } else { MossyBoulder }, [s * 1.05, s, s], 0.8 * s, s, 0.22 * s)
                }
                p if p < 0.66 && y < 76.0 => (FernBush, [0.95 + 0.6 * size; 3], 0.5, 0.6, 0.05),
                p if p < 0.72 && y < 60.0 && !near => (HedgeShrub, [0.5 + 0.35 * size; 3], 1.0, 0.8, 0.08),
                p if p < 0.84 => (RiverPebble, [0.7 + 0.8 * size; 3], 0.35, 0.3, 0.06),
                p if p < 0.96 && y < 76.0 => (Wildflower, [0.9 + 0.5 * size; 3], 0.35, 0.3, 0.02),
                _ => continue,
            };
            let most = if matches!(kind, MossyBoulder | SnowBoulder | RiverPebble) { 0.80 } else { 0.95 };
            if steep > most || clear < r * 0.6 + 0.2 || is_taken(x, z, tall, r) || tall > 0.7 && screens(x, z, tall, r) {
                continue;
            }
            let cell = ((x / 6.0).floor() as i32, (z / 6.0).floor() as i32);
            let crowded = (-1..=1).flat_map(|dj| (-1..=1).map(move |di| (cell.0 + di, cell.1 + dj))).filter_map(|c| rooms.get(&c)).flatten();
            if crowded.into_iter().any(|&(ox, oz, or)| (ox - x).hypot(oz - z) < or + r) {
                continue;
            }
            rooms.entry(cell).or_default().push((x, z, r));
            let mut one = put(kind, V::new(x, y - sunk, z), turn * TAU, scale);
            let (light, warm) = (tone - 0.5, size - 0.5);
            one.tint = [1.0 + 0.12 * light + 0.05 * warm, 1.0 + 0.12 * light, 1.0 + 0.12 * light - 0.05 * warm];
            if matches!(kind, MossyBoulder | SnowBoulder | RiverPebble) {
                one.tint = [1.0 + 0.10 * light; 3];
            }
            if matches!(kind, MossyBoulder) {
                one.moss = 0.35 + 0.4 * tone;
            }
            // Its foot follows the slope as WPE has it for this kind.
            ground_placement(&mut one);
            all.push(one);
        }
    }
    all
}

// --------------------------------------------------------------------------------------------------- wind to be seen

/// A ribbon of wind through these points: thin at both ends, as the brush leaves it.
pub fn stroke(points: &[V], wide: f32, eye: V, colour: impl Fn(f32) -> Color) {
    let last = (points.len() - 1) as f32;
    let rung = |k: usize| {
        let (before, after) = (points[k.saturating_sub(1)], points[(k + 1).min(points.len() - 1)]);
        let u = k as f32 / last;
        let side = (after - before).cross(eye - points[k]).normalize() * (wide * (PI * u).sin().powf(0.7));
        (points[k] - side, points[k] + side, colour(u))
    };
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        for k in 0..points.len() - 1 {
            let ((a, b, near), (d, c, far)) = (rung(k), rung(k + 1));
            for (p, c) in [(a, near), (b, near), (c, far), (a, near), (c, far), (d, far)] {
                rl::rlColor4ub(c.r, c.g, c.b, c.a);
                rl::rlVertex3f(p.x, p.y, p.z);
            }
        }
        rl::rlEnd();
    }
}

const MINT: u32 = 0xBDF7DF;
pub const FOAM: u32 = 0xF7FFFA;
const GOLD: u32 = 0xFFE08A;

/// The wind round the altar. Asleep she breathes out a few slow curls, awake it rises over the middle of the court, and in the
/// lesson five strands of it go over to him. Blended, without depth of their own.
pub fn wind(world: &Greybox, eye: V) {
    let (story, time) = (&world.story, world.time);
    let near = level(world.here(), ALTAR) < 60.0;
    if !near {
        return;
    }
    bell_lights(world);
    let risen = story.risen(world.is_awake(), world.blessed);
    let m = at(MOTHER);
    // Down drifts out from her in time with her breath.
    for k in 0..7 {
        let u = (time * 0.11 + k as f32 / 7.0).fract();
        let a = 0.9 + k as f32 * 0.898 + 0.8 * u;
        let points: Vec<V> = (0..14)
            .map(|n| {
                let v = n as f32 / 13.0;
                let (s, c) = (a + v * 1.5).sin_cos();
                let r = 1.55 + 2.5 * u + 0.25 * v;
                m + V::new(c * r, 0.35 + 0.8 * u + 0.12 * (v * 6.0 + time).sin(), s * r)
            })
            .collect();
        let alpha = 0.36 * (PI * u).sin() * (1.0 - story.intimate());
        stroke(&points, 0.075, eye, |_| rgb(FOAM).alpha(alpha));
    }
    let high = story.column(world.blessed);
    if high > 0.1 {
        let foot = at(ALTAR);
        let share = 1.0 - story.intimate();
        for k in 0..16 {
            let u = (k as f32 / 16.0 + time * 0.16).fract();
            // Most of it is near the ground, where he shall see it.
            let base = high * u * u;
            let turn = k as f32 * 2.4 + time * 1.9;
            let long = 1.1 + 2.4 * u;
            let r = 1.15 + 0.45 * (k % 3) as f32 * 0.5 + 0.5 * u;
            let points: Vec<V> = (0..18)
                .map(|n| {
                    let v = n as f32 / 17.0;
                    let (s, c) = (turn + v * 3.4).sin_cos();
                    foot + V::new(c * r, base + long * v, s * r)
                })
                .filter(|p| p.y < foot.y + high)
                .collect();
            if points.len() > 3 {
                let colour = rgb([FOAM, MINT, FOAM, GOLD][k % 4]);
                let alpha = 0.72 * share * smooth(0.0, 0.10, u) * smooth(1.0, 0.7, u);
                stroke(&points, 0.09 + 0.05 * (k % 3) as f32, eye, |_| colour.alpha(alpha));
            }
        }
        for n in 0..26 {
            let u = (n as f32 / 26.0 + time * 0.21).fract();
            let (s, c) = (n as f32 * 2.4 + time * 2.0 + u * 9.0).sin_cos();
            let p = foot + V::new(c * 1.7, high.min(14.0) * u, s * 1.7);
            flat::ball(p, 0.045 + 0.03 * (n % 3) as f32, rgb(if n % 3 == 0 { GOLD } else { 0xFFFFFF }).alpha(0.9 * share * smooth(1.0, 0.8, u)));
        }
    }
    if let Some((reach, left)) = story.strands().filter(|s| s.0 > 0.04) {
        let him = V::new(world.hero.x, world.hero.floor() + world.hero.height + 0.35, world.hero.z);
        for k in 0..5 {
            let side = (k as f32 - 2.0) / 2.0;
            let from = m + V::new(side * 1.05, 0.9 + 0.4 * risen, 1.0);
            let point = |u: f32| {
                let a = side * 2.0 + u * 7.0 + time * 3.0;
                let r = 0.75 * (u * PI).sin() + 0.45 * u;
                from + (him - from) * u + V::new(a.cos() * r, a.sin() * r * 0.7, 0.0)
            };
            let points: Vec<V> = (0..=30).map(|n| point(n as f32 / 30.0 * reach)).collect();
            stroke(&points, 0.07 * left, eye, |_| rgb(if k % 2 == 0 { FOAM } else { 0x9FE8CF }).alpha(0.9 * left));
        }
    }
    if let Some((Scene::Teaches, t)) = story.scene {
        // Small clouds spring away from him as he turns.
        let u = (t - super::gorge_story::TURNS) / 0.7;
        for n in 0..if (0.0..1.0).contains(&u) { 8 } else { 0 } {
            let a = n as f32 * TAU / 8.0;
            let him = V::new(PUPIL.0, world.hero.floor() + world.hero.height + 0.4, PUPIL.1);
            flat::ball(him + V::new(a.cos() * 1.5 * u, a.sin() * 0.9 * u, 0.2), 0.24 * (1.0 - u), rgb(0xFFFFFF).alpha(1.0 - 0.6 * u));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing of the ring reaches into the court or onto a road.
    #[test]
    fn the_ring_of_bells_leaves_every_road_open() {
        let half = CURB_HALF * CURB_BENT * CURB_SIZE / RING;
        for (k, a) in PIECES.iter().map(|a| a.to_radians()).enumerate() {
            for n in -8..=8 {
                let b = a + half * n as f32 / 8.0;
                for r in [RING - 0.30, RING, RING + 0.30] {
                    let (x, z) = (ALTAR.0 + b.cos() * r, ALTAR.1 + b.sin() * r);
                    let clear = gorge().clearance(x, z, ALTAR.2, 0xFF);
                    assert!(clear > 0.30, "piece {k} at {:.0} degrees, {r}: {clear}", b.to_degrees());
                }
            }
        }
    }

    /// The bent stone keeps its thickness and its height, and its middle its place.
    #[test]
    fn the_curb_follows_the_ring() {
        let ring = RING / CURB_SIZE;
        for (turn, out, y) in [(-1.2_f32, 0.08_f32, 0.0_f32), (0.0, 0.0, 0.2), (0.7, -0.09, 0.4)] {
            let p = V::new((CURB_BENT + out) * turn.sin(), y, CURB_MIDDLE - (CURB_BENT + out) * turn.cos());
            let (q, n) = bend_curb(p, V::new(turn.sin(), 0.0, -turn.cos()));
            let away = q.x.hypot(q.z - ring);
            assert!((away - ring - out).abs() < 1e-4 && q.y == y);
            assert!((n.x * away - q.x).abs() < 1e-3 && (n.z * away - (q.z - ring)).abs() < 1e-3, "it still faces outwards");
        }
    }

    /// Whatever grows there hides no road and stands on none.
    #[test]
    fn what_grows_leaves_the_roads_alone() {
        let all = super::super::chapter::within(super::super::chapter::Chapter::Gorge, growth);
        assert!(all.len() > 800, "{} are too few", all.len());
        let gap = |p: &PropPlacement| super::super::chapter::within(super::super::chapter::Chapter::Gorge, || super::super::wpe::floating_gap(p));
        for p in &all {
            assert!(clear_of_roads(p.x, p.z) > 0.3, "{:?} at ({}, {})", p.kind, p.x, p.z);
            assert!(gap(p) <= super::super::wpe::MAX_FLOAT_GAP_M, "{:?} floats at ({}, {})", p.kind, p.x, p.z);
        }
    }

    /// Asleep until enough of her children are home, and every one that is home wears its own face.
    #[test]
    fn she_sleeps_until_they_are_home() {
        super::super::chapter::within(super::super::chapter::Chapter::Gorge, || {
            let mut world = Greybox::new();
            world.time = 1.0;
            let her = mother(&world);
            assert!(her.shut && her.scale.y < TALL * 0.9);
            world.sprites = 0x7FFF;
            world.blessed = true;
            world.time = 1.0;
            let her = mother(&world);
            assert!(!her.shut && her.scale.y > TALL * 0.97);
            assert_eq!(children(&world).iter().filter(|p| p.kind == PropKind::SpriteCrown).count(), CROWNS.len());
        });
    }
}
