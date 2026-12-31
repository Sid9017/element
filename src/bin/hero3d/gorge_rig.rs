//! The mechanisms of the gorge as models: bundles of brittle bamboo, bridges, flumes, dials and pillars of water. Each follows
//! from the state that `gorge_works`, `gorge_world`, `gorge_cairns` and `gorge_foes` keep, and nothing here changes it.
//!
//! The models are one metre long and stand on the middle of their foot. `tools/scene/rig_gorge.py` has numbered their pieces;
//! where those turn is written down here in the same space.
use super::{
    flat,
    garden::{gorge_land::ground, rgb},
    gorge::{at, up},
    gorge_cairns::FENCE,
    gorge_foes::{road, CAGES},
    gorge_herd::{bent, slices},
    gorge_scene::{put, stone, stroke, FOAM},
    gorge_works::{self as works, lift, BRIDGE_BALL, DIALS, DIAL_TURNS, EAST, PLUG, TRACKS},
    gorge_world::{level, wedge, Greybox, BRIDGE_FALLS},
    moisture_bloom::{pads, Kind},
    pose::{Frame, Posed},
    seep_flume::way,
    springboard,
    world_spec::smooth,
    world_spec_ch2::{gorge, leaf_sag, project, How, Link, LEAVES, LIFTS, P},
    wpe::{PropKind, PropPlacement},
};
use raylib_sys::Vector3 as V;
use std::{
    f32::consts::{PI, TAU},
    sync::OnceLock,
};

/// Its x points along `(x, z)`, level.
fn along(at: V, (x, z): (f32, f32)) -> Frame {
    Frame::upright(at, (-z).atan2(x))
}

// ------------------------------------------------------------------------------------------------------ brittle bamboo

/// Eight canes in a ring, one in the middle, and a rope in two halves round them.
const CANES: u8 = 8;
pub const HEART: u8 = 9;
const ROPES: [u8; 2] = [10, 11];
/// How tall a cane is, and how far out its outer foot, over which it tips.
const CANE: f32 = 0.93;
const FOOT: f32 = 0.376;
/// Seconds after the blow in which the canes tip over, then lie, and then are gone in the ground.
const TIPS: f32 = 0.80;
const LIES: f32 = 1.9;
const GONE: f32 = 2.7;

/// A bundle, `since` seconds after it burst: the rope lets go, the canes tip over outwards one after the other, lie for a while
/// and sink into the ground. `full` is the cane in the middle.
pub fn bundle(foot: Frame, [wide, tall, deep]: [f32; 3], since: Option<f32>, full: bool) -> Vec<Posed> {
    let t = since.unwrap_or(0.0);
    if t >= GONE {
        return Vec::new();
    }
    let sinks = 0.40 * wide * smooth(LIES, GONE, t);
    let whole = Posed::new(PropKind::BrittleBamboo, foot.moved(up(-0.02 - sinks)), tall.max(wide)).sized(wide, tall, deep);
    // What falls starts slowly, and lands.
    let tips = |begins: f32| ((t - begins) / (TIPS - begins)).clamp(0.0, 1.0).powi(2) * 0.5 * PI;
    let mut all: Vec<Posed> = (0..CANES)
        .map(|k| {
            let (s, c) = ((k as f32 + 0.5) * TAU / CANES as f32).sin_cos();
            // They do not all go at once.
            let late = 0.04 + 0.16 * ((k * 3 % CANES) as f32 / CANES as f32);
            whole.piece(k + 1).swung([c * FOOT, 0.0, s * FOOT], [s, 0.0, -c], tips(late))
        })
        .collect();
    if full {
        all.push(whole.piece(HEART).swung([0.0, 0.0, 0.11], [1.0, 0.0, 0.0], tips(0.24)));
    }
    let slips = smooth(0.0, 0.30, t);
    if slips < 1.0 {
        all.extend([-1.0, 1.0].into_iter().zip(ROPES).map(|(side, rope)| {
            let frame = whole.frame.at_point([0.0, -0.30 * tall * slips * slips, -side * 0.35 * deep * slips]);
            Posed { frame, ..whole }.piece(rope).sized(wide * (1.0 + 0.1 * slips), tall * (1.0 - 0.6 * slips), deep)
        }));
    }
    all
}

/// Three bundles side by side shut the hollow way below the altar. Each blow leaves them more askew.
fn fence(world: &Greybox) -> Vec<Posed> {
    const WIDE: f32 = 1.66;
    let (c, (p, (ax, az), _)) = (&world.cairns, FENCE);
    let shake = 0.05 * (world.time * 55.0).sin() * c.shaken;
    (0..3)
        .flat_map(|k| {
            let side = (k as f32 - 1.0) * 1.54;
            let (x, z) = (p.0 - az * side, p.1 + ax * side);
            let foot = V::new(x, road(x, z, p.2).unwrap_or(p.2), z);
            let askew = if c.broken > 0.0 { 0.0 } else { 0.07 * c.cracks as f32 };
            let frame = along(foot, (ax, az)).yawed(k as f32 * 1.9).rolled(-askew * (1.0 + 0.4 * k as f32) + shake).pitched(askew * (k as f32 - 1.0));
            bundle(frame, [WIDE, 3.05 + 0.12 * (k % 2) as f32, WIDE], (c.broken > 0.0).then_some(c.broken - 0.05 * k as f32), true)
        })
        .collect()
}

/// The first caged sprite looks out over a ring of canes. The burst of the cage lasts a second.
fn cage(world: &Greybox) -> Vec<Posed> {
    let p = CAGES[0].1;
    let burst = world.foes.bursts.iter().find(|b| b.0 == p).map(|b| b.1 * GONE);
    if !world.foes.cages[0] && burst.is_none() {
        return Vec::new();
    }
    bundle(Frame::upright(at(p), 0.3), [1.75, 0.92, 1.75], burst, false)
}

/// Bamboo keeps the water of the race in its spring until the second coat of the guard flies off.
fn race_gate(world: &Greybox) -> Vec<Posed> {
    let g = &world.foes.guard;
    let [a, b] = DITCHES[0].map(at);
    bundle(along(a + (b - a) * 0.20 - up(0.12), (b.x - a.x, b.z - a.z)), [1.0, 0.85, 1.35], (g.beat >= 2).then_some(g.shed[1]), true)
}

/// What stops up the lower channel until the ball falls on it from the bridge.
fn plug(world: &Greybox) -> Vec<Posed> {
    let since = world.works.balls[BRIDGE_BALL].home - 0.86;
    bundle(Frame::upright(at(PLUG) - up(0.70), 0.8), [1.9, 2.15, 1.9], (since > 0.0).then_some(since), true)
}

// ------------------------------------------------------------------------------------------------------------- bridges

/// Where a road crosses over nothing on bamboo: from, to, and half its width. The ends lie on firm ground.
pub const SPANS: [(P, P, f32); 2] = [
    // The south bridge, over the way he came in
    ((-1.35, 90.05, 4.0), (6.25, 87.75, 4.0), 2.3),
    // Between the dial and the lock
    ((104.95, 80.55, 16.0), (103.1, 76.2, 16.0), 2.1),
];

/// Whether bamboo carries the road at `(x, z)`, and no rock is wanted there.
pub fn is_spanned(x: f32, z: f32, y: f32) -> bool {
    if ditch(x, z).is_some_and(|(out, bottom)| out < 1.7 && (y - bottom).abs() < 1.0) {
        return true;
    }
    SPANS.iter().any(|&(a, b, half)| {
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dz);
        let (ahead, aside) = (((x - a.0) * dx + (z - a.1) * dz) / long, ((z - a.1) * dx - (x - a.0) * dz) / long);
        (y - a.2).abs() < 1.0 && aside.abs() < half + 1.2 && (0.0..long).contains(&ahead)
    })
}

/// The highest line of the canes of the viaduct, and how wide the six of them lie.
const VIADUCT_TOP: f32 = 0.208;
const VIADUCT_WIDE: f32 = 0.665;

fn viaducts() -> Vec<PropPlacement> {
    SPANS
        .iter()
        .flat_map(|&(a, b, half)| {
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dz);
            let (ax, az) = (dx / long, dz / long);
            // Two lie side by side, so that the canes stay round.
            [-1.0, 1.0].map(|side| {
                let wide = half / VIADUCT_WIDE;
                let middle = (at(a) + at(b)) * 0.5 + V::new(-az, 0.0, ax) * (side * half * 0.5) + up(0.015 - VIADUCT_TOP * wide);
                let turn = (-az).atan2(ax) + if side < 0.0 { PI } else { 0.0 };
                put(PropKind::BambooViaduct, middle, turn, [long + 1.0, wide, wide])
            })
        })
        .collect()
}

/// The hinge of the drawbridge, how much its deck slants as it was modelled, a point on its planks and the end of it.
const HINGE: [f32; 3] = [-0.273, 0.082, 0.0];
const SLANT: f32 = 0.172;
const PLANK: [f32; 2] = [0.0, 0.283];
const BRIDGE_END: [f32; 3] = [0.44, 0.33, 0.0];
/// From the log under its hinge to the one it comes down on.
const LOGS: (f32, f32) = (-0.27, 0.262);
/// How far each log lies from the end of its road.
const BANK: f32 = 1.15;
const RAISED: f32 = 1.12;

/// The bridge of the link `k`: its foot and its deck. Its root lies on the far side.
fn drawbridge(world: &Greybox, k: usize, l: &Link) -> [Posed; 2] {
    let (ax, az) = way(l);
    let long = (level(l.from, l.to) - 2.0 * BANK) / (LOGS.1 - LOGS.0);
    let (tall, wide) = (6.0, 10.2);
    let slant = (SLANT * tall / long).atan();
    // How high its planks lie over its foot once they are level
    let (x, y) = ((PLANK[0] - HINGE[0]) * long, (PLANK[1] - HINGE[1]) * tall);
    let planks = HINGE[1] * tall + y * slant.cos() - x * slant.sin();
    let foot = at(l.to) + V::new(-ax, 0.0, -az) * (BANK - LOGS.0 * long) + up(0.08 - planks);
    let whole = Posed::new(PropKind::Drawbridge, along(foot, (-ax, -az)), long).sized(long, tall, wide);
    // It falls faster and faster, and rebounds a little.
    let falls = super::pose::falls((world.bridges[k] / BRIDGE_FALLS).min(1.0));
    let shake = if world.bridges[k] == 0.0 && world.works.shake > 0.0 { 0.006 * (world.time * 60.0).sin() } else { 0.0 };
    [whole, whole.piece(1).swung(HINGE, [0.0, 0.0, 1.0], RAISED * (1.0 - falls) - slant + shake)]
}

/// Whether the planks of a drawbridge come down on the ground there, or a dial lies in it: nothing grows between them.
pub fn is_planked(x: f32, z: f32, y: f32) -> bool {
    DIALS.iter().any(|d| level(*d, (x, z, 0.0)) < 1.35 && (y - d.2).abs() < 1.0) || gorge().links.iter().filter(|l| l.how == How::Bridge).any(|l| {
        let (ax, az) = way(l);
        let (dx, dz) = (x - l.from.0, z - l.from.1);
        let (ahead, aside) = (dx * ax + dz * az, (dz * ax - dx * az).abs());
        aside < 1.9 && (-1.2..level(l.from, l.to) + 2.2).contains(&ahead) && (y - l.from.2).abs() < 1.0
    })
}

/// Where the rope is tied to the bridge of the link `k`.
pub fn rope_end(world: &Greybox, k: usize) -> V {
    drawbridge(world, k, &gorge().links[k])[1].point(BRIDGE_END)
}

/// The wedge that holds it up: a short pale piece of cane, which flies off when it is hit.
fn peg(world: &Greybox, k: usize, l: &Link) -> Option<Posed> {
    let ((ax, az), fly) = (way(l), world.bridges[k]);
    if fly >= 1.2 {
        return None;
    }
    let shake = if fly == 0.0 && world.works.shake > 0.0 { 0.08 * (world.time * 60.0).sin() } else { 0.0 };
    let p = at(wedge(l)) + V::new(ax, 0.0, az) * (5.0 * fly) + V::new(shake, 5.0 * fly - 7.0 * fly * fly, 0.0);
    let frame = along(p, (ax, az)).rolled(-7.0 * fly);
    Some(Posed::new(PropKind::BrittleBamboo, frame, 0.8).piece(HEART).sized(2.0, 0.78, 2.0).tinted([1.22, 1.20, 1.12]))
}

// -------------------------------------------------------------------------------------------------------------- flumes

/// The bottom inside the split cane, and how wide and high it is made.
const TROUGH: f32 = 0.085;
const FLUME: f32 = 5.0;

/// Split canes, one behind the other, from end to end, and what holds them up. They never move.
fn flumes() -> &'static [Posed] {
    static ALL: OnceLock<Vec<Posed>> = OnceLock::new();
    ALL.get_or_init(lay_flumes)
}

fn lay_flumes() -> Vec<Posed> {
    let mut all = Vec::new();
    for l in gorge().links.iter().filter(|l| l.how == How::Flume) {
        lay(&mut all, at(l.from), at(l.to), (FLUME, FLUME), &[]);
    }
    let [a, b] = SPOUT.map(at);
    lay(&mut all, a, b, (2.4, 2.4), &[]);
    for [a, b] in DITCHES {
        // Flat ones: their rims hardly stand out over the ground.
        lay(&mut all, at(a), at(b), (4.7, 1.7), &[]);
    }
    all
}

/// One flume from `a` to `b`, `(across, up)` metres to the metre of the model. Canes hold up its joints and these places besides.
fn lay(all: &mut Vec<Posed>, a: V, b: V, (size, tall): (f32, f32), props: &[f32]) {
    {
        let (long, x) = ((b - a).length(), (b - a).normalize());
        let z = x.cross(V::new(0.0, 1.0, 0.0)).normalize();
        let y = z.cross(x);
        let count = (long / 4.0).round().max(1.0);
        let each = long / count;
        for n in 0..count as usize {
            let middle = a + x * (each * (n as f32 + 0.5)) - y * (TROUGH * tall + 0.03);
            // Every other one lies the other way round.
            let turn = if n % 2 == 0 { 1.0 } else { -1.0 };
            let frame = Frame { at: middle, x: x * turn, y, z: z * turn };
            all.push(Posed::new(PropKind::BambooFlume, frame, 3.0).sized(each * 1.04, tall, size));
        }
        for u in (1..count as usize).map(|n| n as f32 / count).chain(props.iter().copied()) {
            let joint = a + x * (long * u) - y * (TROUGH * tall);
            for side in [-1.0_f32, 1.0] {
                let top = joint + z * (side * 0.124 * size) + up(0.05 * tall);
                let foot = top + z * (side * 0.35);
                let foot = V::new(foot.x, ground(foot.x, foot.z) - 0.25, foot.z);
                if top.y - foot.y < 0.9 {
                    continue; // there it lies in the ground
                }
                // A cane from the ground to the rim, leaning inwards
                let y = (top - foot).normalize();
                let ahead = x - y * x.dot(y);
                let frame = Frame { at: foot, x: ahead.normalize(), y, z: ahead.normalize().cross(y) };
                all.push(Posed::new(PropKind::BrittleBamboo, frame, 0.6 * (top - foot).length() + 0.3).piece(HEART).sized(0.95, (top - foot).length() / CANE, 0.95));
            }
        }
    }
}

// --------------------------------------------------------------------------------------------------- dials and pillars

/// The middle of the dial in its ring, how high the ring is, and how large it is made.
const DISC: [f32; 3] = [0.0, 0.0, -0.046];
const DIAL_TOP: f32 = 0.202;
const DIAL: f32 = 2.35;

/// Which way the open groove of the dial `k` points, as an angle from east over south, after `turns` quarters. The ring has two
/// gaps: before the first quarter the water just runs off, after it it is of use, and then stone shuts the groove.
fn groove(k: usize, turns: f32) -> f32 {
    turns * TAU * 0.25 + if k == EAST { -1.754 } else { 0.479 }
}

/// Where the water of each dial comes down through either gap: into a pool of its own, against the foot of the pillar, and
/// in the west into a pool on the hill or down through the skylight of the cave.
const LANDS: [[P; 2]; 2] = [[(104.85, 63.35, 19.45), (106.95, 65.2, 19.85)], [(-72.2, 63.97, 3.45), (-77.75, 65.37, -1.0)]];
/// The spring of the east comes out of the hill here, falls into the first of the pools below, and runs through a split cane to
/// the dial.
const SPRING: P = (101.4, 61.3, 23.15);
/// The same for the race.
const RACE_SOURCE: P = (116.8, -59.9, 74.05);
pub const SPOUT: [P; 2] = [(102.25, 64.65, 20.40), (104.55, 65.33, 20.14)];

/// Pools that exist only to catch water that comes down beside the roads, with their half width: that of the spring in the
/// east, what its dial lets run off, and the spring behind the bamboo below the bridge.
pub const CATCHES: [(P, f32); 6] = [
    ((101.4, 64.15, 20.60), 0.95),
    ((104.85, 63.3, 19.70), 0.75),
    ((PLUG.0, PLUG.1 - 0.35, PLUG.2), 0.80),
    // Beside the court of bamboo: the spring of the race, and the pool it runs into
    (RACE_SPRING, 0.85),
    (RACE_POOL, 1.45),
    // On the hill over the wet cave
    ((-72.3, 63.95, 3.70), 0.95),
];

/// The race through the court of bamboo begins at a spring behind it and ends in a pool, into which the guard rolls.
const RACE_SPRING: P = (117.0, -57.9, 72.50);
pub const RACE_POOL: P = (106.6, -43.85, 72.05);
/// Split canes let into the ground: from the spring to the inlet, and across the court. The bottom inside them lies a little
/// below the road.
pub const DITCHES: [[P; 2]; 2] = [[(117.20, -57.1, 72.12), (118.55, -52.45, 71.87)], [(118.95, -52.44, 71.86), (107.9, -44.75, 71.80)]];
/// Whether such a cane lies at `(x, z)`: how far beside its middle, and how high its bottom is.
pub fn ditch(x: f32, z: f32) -> Option<(f32, f32)> {
    let each = DITCHES.iter().map(|&[a, b]| {
        let (u, out) = project(a, b, x, z);
        (out, a.2 + (b.2 - a.2) * u)
    });
    each.min_by(|p, q| p.0.total_cmp(&q.0)).filter(|d| d.0 < 3.0)
}

/// Whether water leaves the dial `k` just now.
fn pours(world: &Greybox, k: usize) -> bool {
    let dial = &world.works.dials[k];
    dial.at < 2 && dial.since >= DIAL_TURNS
}

/// How far the dial has turned, in quarters.
fn quarters(world: &Greybox, k: usize) -> f32 {
    let dial = &world.works.dials[k];
    // It comes from the last one round to the first.
    let at = if dial.at == 0 { 4.0 } else { dial.at as f32 };
    at - 1.0 + smooth(0.0, DIAL_TURNS, dial.since)
}

/// A ring let into the ground with a gap where the water is of use, and the disc in it.
fn dials(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    DIALS.iter().enumerate().flat_map(move |(k, &p)| {
        // The gaps of the model lie towards its x, there the water is of use, and towards its -z.
        let useful = groove(k, 1.0);
        let foot = Frame::upright(at(p) + up(0.07 - DIAL_TOP * DIAL), -useful);
        let whole = Posed::new(PropKind::DiverterDisc, foot.at_point([0.0, 0.0, -DISC[2] * DIAL]), 1.3).sized(DIAL, DIAL, DIAL);
        [whole, whole.piece(1).swung(DISC, [0.0, 1.0, 0.0], (1.0 - quarters(world, k)) * TAU * 0.25)]
    })
}

/// How high the shaft of a pillar and its disc are made for every metre it rises, how wide, and how much of that is the disc.
const PILLAR_TALL: f32 = 1.25;
const PILLAR_WIDE: f32 = 3.4;
/// The rough stones of the disc lie a little lower than its rim: this much of that shows over the ground.
const DISC_OVER: f32 = 0.11;
const SLEEVE: f32 = 0.165;
const SLAB: f32 = 0.16;

/// The disc he stands on with its shaft, and the sleeve it comes out of. That follows it out of the ground.
fn pillars(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    (0..LIFTS).filter(|&n| lift(n).how == How::Pillar).flat_map(move |n| {
        let (l, risen) = (lift(n), world.works.risen(n));
        let tall = PILLAR_TALL * (l.to.2 - l.from.2);
        let top = at(l.from) + up(risen + DISC_OVER);
        let shaft = Posed::new(PropKind::HydraulicPillar, Frame::upright(top - up(tall), n as f32 * 1.3), tall).piece(1).sized(PILLAR_WIDE, tall, PILLAR_WIDE);
        let sleeve = (top.y - SLAB * tall).min(l.from.2 + 0.42) - SLEEVE * PILLAR_WIDE;
        let foot = Frame::upright(V::new(top.x, sleeve, top.z), n as f32 * 1.3);
        [shaft, Posed::new(PropKind::HydraulicPillar, foot, 1.4).sized(PILLAR_WIDE, PILLAR_WIDE, PILLAR_WIDE)]
    })
}

// -------------------------------------------------------------------------------------------------------------- balls

/// Where the ball `k` lies just now. One falls off the bridge at the end of its groove, one sinks into the pan of a scale.
pub fn ball(world: &Greybox, k: usize) -> P {
    let ball = &world.works.balls[k];
    let (mut p, _) = TRACKS[k].at(ball.s);
    if k == BRIDGE_BALL && ball.home > 0.0 {
        p.2 = (p.2 - 9.5 * ball.home * ball.home).max(PLUG.2);
        p.1 += 0.5 * ball.home.min(1.0);
    } else if k == works::CAVE_BALL {
        // Up onto the pan, and down with it
        let left = TRACKS[k].length() - ball.s;
        p.2 += smooth(1.35, 0.75, left) * (works::PAN_HIGH[works::CAVE] - leaf_sag(LEAVES + LIFTS + works::CAVE));
    }
    p
}

// -------------------------------------------------------------------------------------------------------------- board

/// How large it is made, and where the logs under it lie, on both sides of its middle.
const BOARD_LONG: f32 = 3.4;
const RESTS: f32 = 0.36;
/// So high it lies on four stones, or its middle would strike the ground too soon.
const BOARD_STANDS: f32 = 0.20;

/// How far a point of it lies higher than at rest, `u` along its canes, while its middle is bent down by `sag`. Beyond the logs
/// its ends rise.
fn sprung(u: f32, sag: f32) -> f32 {
    let u = u.abs();
    if u < RESTS { -sag * (1.0 - (u / RESTS).powi(2)) } else { sag * 0.7 / RESTS * (u - RESTS) }
}

/// The board, bent as it swings. It shines up when it is bent down farthest, the more the more it holds.
fn board(world: &Greybox) -> Vec<Posed> {
    let (b, l) = (&world.works.board, lift(works::BOARD));
    let shine = if b.is_ripe() { 0.10 + 0.10 * b.charge as f32 } else { 0.0 };
    lay_board(at(l.from) + up(BOARD_STANDS), way(l), b.sag(), shine)
}

fn lay_board(foot: V, to: (f32, f32), sag: f32, shine: f32) -> Vec<Posed> {
    let whole = Posed::new(PropKind::BambooRamp, along(foot, to), 2.4).sized(BOARD_LONG, BOARD_LONG, BOARD_LONG);
    bent(whole.tinted([1.0 + shine, 1.0 + shine, 1.0 + 0.5 * shine]), slices(PropKind::BambooRamp).unwrap(), |u| sprung(u, sag))
}

/// The boards that throw him as soon as he jumps. They are let into the road, so that he stands on them on the level of the road.
fn boards(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    pads().iter().enumerate().filter(|(_, p)| p.kind == Kind::Board).flat_map(|(k, pad)| {
        let to = pad.to.unwrap_or((pad.at.0, pad.at.1 - 1.0, 0.0));
        let d = level(pad.at, to).max(0.1);
        let t = world.moisture.pressed[k];
        let press = 0.30 * (-5.0 * t).exp() * (t * 22.0).cos();
        lay_board(at(pad.at) - up(0.31), ((to.0 - pad.at.0) / d, (to.1 - pad.at.1) / d), press, 0.0)
    })
}

/// When to jump, without a word: a ring closes round him and is as wide as he is at the right moment. Beside the board a drop of
/// light stands for each jump it holds.
fn beat(world: &Greybox, eye: V) {
    let (b, l) = (&world.works.board, lift(works::BOARD));
    let (ax, az) = way(l);
    let middle = at(l.from) + up(world.works.risen(works::BOARD) + 0.05);
    if b.is_under_him() {
        let off = b.off_beat();
        let wide = 0.50 + 2.4 * off.max(0.0);
        let points: Vec<V> = (0..=32).map(|k| (k as f32 / 32.0 * TAU).sin_cos()).map(|(s, c)| middle + V::new(c * wide, 0.0, s * wide)).collect();
        let (colour, alpha) = if b.is_ripe() { (0xFFE08A, 0.95) } else { (FOAM, 0.75 * smooth(-0.36, -0.10, off) * smooth(0.36, 0.20, off)) };
        for half in [&points[..=17], &points[15..]] {
            stroke(half, if b.is_ripe() { 0.10 } else { 0.055 }, eye, |_| rgb(colour).alpha(alpha));
        }
    }
    if b.is_under_him() || b.waits() {
        for n in 0..springboard::JUMPS {
            let p = at(l.from) + V::new(ax, 0.0, az) * (0.42 * (n as f32 - 1.0)) + V::new(-az, 0.0, ax) * 1.45 + up(0.55);
            let lit = n < b.charge;
            flat::ball(p, if lit { 0.17 } else { 0.09 }, rgb(if lit { 0x8FF0CB } else { 0xF7FFFA }).alpha(if lit { 0.95 } else { 0.55 }));
        }
    }
}

/// Mossy stones, turned as far as they have rolled.
fn balls(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    (0..TRACKS.len()).map(|k| {
        let rolled = world.works.balls[k].s;
        let (_, face) = TRACKS[k].at(rolled);
        stone(at(ball(world, k)) + up(works::BALL), works::BALL, face, rolled / works::BALL, k)
    })
}

// ---------------------------------------------------------------------------------------------------------- everything

/// All of it that moves or may break.
pub fn moving(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let bridges = gorge().links.iter().enumerate().filter(|(_, l)| l.how == How::Bridge);
    let bridges = bridges.flat_map(move |(k, l)| drawbridge(world, k, l).into_iter().chain(peg(world, k, l)));
    fence(world).into_iter().chain(cage(world)).chain(plug(world)).chain(race_gate(world)).chain(bridges).chain(flumes().iter().copied()).chain(dials(world)).chain(pillars(world)).chain(balls(world)).chain(board(world)).chain(boards(world))
}

pub fn standing() -> Vec<PropPlacement> {
    let mut all = viaducts();
    let l = lift(works::BOARD);
    let under = along(at(l.from), way(l));
    for (n, (x, z)) in [(-RESTS, -0.24), (-RESTS, 0.24), (RESTS, -0.24), (RESTS, 0.24)].into_iter().enumerate() {
        all.push(put(PropKind::MossyBoulder, under.point([x * BOARD_LONG, -0.10, z * BOARD_LONG]), n as f32 * 1.9, [0.46, 0.34, 0.46]));
    }
    // The spring comes out between these stones.
    for (spring, size) in [(SPRING, 1.0), (RACE_SOURCE, 0.72)] {
        for (dx, dz, up_there, turn, each) in [(-0.85, 0.05, -0.75, 0.4, 0.95), (0.85, -0.05, -0.80, 2.1, 1.0), (0.05, -0.75, -0.25, 4.0, 1.05)] {
            all.push(put(PropKind::MossyBoulder, at(spring) + V::new(dx, up_there, dz) * size, turn, [size * each; 3]));
        }
    }
    all
}

// --------------------------------------------------------------------------------------------------------------- water

const SHALLOW: u32 = 0x52D9E0;
const DEEP: u32 = 0x2FA9CF;

/// Water that leaves `from` with `v` metres a second and falls down to the height `floor`, in strands as the brush lays them.
pub fn jet(from: V, v: V, floor: f32, wide: f32, time: f32, eye: V) {
    let fall = from.y - floor;
    let long = (v.y + (v.y * v.y + 2.0 * 9.8 * fall.max(0.05)).sqrt()) / 9.8;
    let side = V::new(-v.z, 0.0, v.x).normalize();
    let point = |t: f32, aside: f32| from + v * t + side * (aside * (1.0 + 0.5 * t / long)) - up(4.9 * t * t);
    let strand = |aside: f32, wide: f32, colour: u32, alpha: f32| {
        let points: Vec<V> = (0..=16).map(|n| point(long * n as f32 / 16.0, aside)).collect();
        stroke(&points, wide, eye, |u| rgb(colour).alpha(alpha * smooth(0.0, 0.05, u + 0.02)));
    };
    strand(0.0, wide, SHALLOW, 0.42);
    strand(0.10 * wide, 0.72 * wide, DEEP, 0.40);
    strand(-0.42 * wide, 0.34 * wide, SHALLOW, 0.60);
    strand(0.48 * wide, 0.26 * wide, SHALLOW, 0.55);
    // Bright drops run down with it.
    for n in 0..7 {
        let begins = (time * 1.1 + n as f32 / 7.0).fract() * long;
        let aside = ((n * 5 % 7) as f32 / 3.0 - 1.0) * 0.55 * wide;
        let points: Vec<V> = (0..6).map(|k| point((begins + 0.07 * k as f32).min(long), aside)).collect();
        stroke(&points, 0.16 * wide, eye, |_| rgb(FOAM).alpha(0.85));
    }
    splash(V::new(0.0, 0.0, 0.0) + point(long, 0.0), 2.2 * wide, time, eye);
}

/// Rings that widen where water comes down.
pub fn splash(p: V, wide: f32, time: f32, eye: V) {
    for n in 0..3 {
        let u = (time * 0.9 + n as f32 / 3.0).fract();
        let points: Vec<V> = (0..=20)
            .map(|k| {
                let (s, c) = (k as f32 / 20.0 * TAU * 0.92 + n as f32 * 2.1).sin_cos();
                p + V::new(c * wide * (0.35 + 0.9 * u), 0.06 + 0.10 * (1.0 - u) * wide, s * wide * (0.35 + 0.9 * u))
            })
            .collect();
        stroke(&points, 0.05 + 0.05 * wide * (1.0 - u), eye, |_| rgb(FOAM).alpha(0.8 * (1.0 - u)));
    }
}

/// Water that runs in a flume from `a` to `b`, `size` times as wide as in the great ones.
pub fn run(a: V, b: V, size: f32, time: f32, eye: V) {
    let long = (b - a).length();
    let side = V::new(a.z - b.z, 0.0, b.x - a.x).normalize() * size;
    for (n, &(aside, wide, colour, alpha)) in [(0.0, 0.42, DEEP, 0.62), (-0.14, 0.17, SHALLOW, 0.55), (0.16, 0.15, SHALLOW, 0.5)].iter().enumerate() {
        let points: Vec<V> = (0..=24)
            .map(|k| {
                let u = k as f32 / 24.0;
                let sway = 0.05 * (u * long * 1.1 - time * 5.0 + n as f32 * 2.0).sin();
                a + (b - a) * u + side * (aside + sway) + up(0.05 + 0.01 * n as f32)
            })
            .collect();
        stroke(&points, wide * size, eye, |_| rgb(colour).alpha(alpha));
    }
    // Light runs along it as fast as it does.
    let many = (long * 0.8).floor();
    for n in 0..many as usize {
        let u = (n as f32 / many + time * 6.0 / long).fract();
        let p = a + (b - a) * u + side * (0.28 * (n as f32 * 2.3).sin()) + up(0.08);
        let points: Vec<V> = (0..5).map(|k| p + (b - a) * (0.16 / long * k as f32)).collect();
        stroke(&points, 0.05, eye, |_| rgb(FOAM).alpha(0.85));
    }
}

/// The water of the mechanisms: in the flumes, out of the dials and round the feet of the pillars. Blended, and without depth.
pub fn water(world: &Greybox, eye: V) {
    let (here, time) = (world.here(), world.time);
    beat(world, eye);
    let seen = |p: P| level(p, here) < 60.0;
    for l in gorge().links.iter().filter(|l| l.how == How::Flume && seen(l.from)) {
        run(at(l.from), at(l.to), 1.0, time, eye);
    }
    if seen(SPRING) {
        let (from, pool) = (at(SPRING), CATCHES[0].0);
        let to = V::new(pool.0, pool.2 - 0.25, pool.1 - 0.25);
        let long = (2.0 * (from.y - to.y) / 9.8).sqrt();
        jet(from, V::new(to.x - from.x, 0.0, to.z - from.z) * (1.0 / long), to.y, 0.42, time, eye);
        run(at(SPOUT[0]), at(SPOUT[1]), 0.5, time, eye);
    }
    if seen(RACE_SOURCE) {
        let (from, pool) = (at(RACE_SOURCE), RACE_SPRING);
        let to = V::new(pool.0, pool.2 - 0.25, pool.1 - 0.15);
        let long = (2.0 * (from.y - to.y) / 9.8).sqrt();
        jet(from, V::new(to.x - from.x, 0.0, to.z - from.z) * (1.0 / long), to.y, 0.30, time, eye);
        if world.foes.runs() {
            // It shoots into the dry canes behind the splinters, and runs for good.
            let gone = (world.foes.guard.shed[1] - 0.25) * 9.0;
            for [a, b] in DITCHES.map(|d| d.map(at)) {
                let long = (b - a).length();
                let share = if a == at(DITCHES[0][0]) { gone / long } else { (gone - 4.7) / long };
                if share > 0.05 {
                    run(a, a + (b - a) * share.min(1.0), 1.35, time, eye);
                }
            }
            if gone > 16.0 {
                splash(at(RACE_POOL) + V::new(0.75, -0.24, -0.55), 0.55, time, eye);
            }
        }
    }
    for (k, &p) in DIALS.iter().enumerate().filter(|(k, p)| seen(**p) && pours(world, *k)) {
        let way = world.works.dials[k].at as usize;
        let a = groove(k, way as f32);
        let from = at(p) + V::new(a.cos(), 0.0, a.sin()) * 0.95 + up(0.02);
        let end = at(LANDS[k][way]);
        let far = V::new(end.x - from.x, 0.0, end.z - from.z);
        let long = (2.0 * (from.y - end.y).max(0.05) / 9.8).sqrt();
        jet(from, far * (1.0 / long), end.y, 0.26, time, eye);
    }
    if world.works.is_unplugged() && seen(PLUG) {
        // It wells up out of the spring that the bamboo had stopped.
        let p = at(PLUG) + V::new(0.0, -0.22, -0.35);
        for n in 0..3 {
            let up_there = 0.10 + 0.06 * (time * 7.0 + n as f32 * 2.0).sin();
            splash(p + V::new((n as f32 * 2.1).cos() * 0.25, up_there, (n as f32 * 2.1).sin() * 0.25), 0.42, time + 0.3 * n as f32, eye);
        }
    }
    for n in (0..LIFTS).filter(|&n| lift(n).how == How::Pillar && seen(lift(n).from) && works::runs(world, n)) {
        // It wells up between the sleeve and the ground.
        if world.works.risen(n) < 0.6 {
            continue; // the disc lies on it
        }
        splash(at(lift(n).from), 1.25, 0.55 * time + n as f32 * 0.37, eye);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chapter::{within, Chapter},
        garden::gorge_land::{clear_of_roads, is_water},
        glb,
        waterfall_climb::faces,
        wpe::prop_spec,
    };

    fn pieces(kind: PropKind) -> Vec<Option<crate::gpu::Triangles>> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props").join(prop_spec(kind).glb);
        glb::pieces(&std::fs::read(file).unwrap()).unwrap()
    }

    /// The corners of a posed piece in the world.
    fn corners(posed: &Posed) -> Vec<V> {
        let all = pieces(posed.kind);
        all[posed.piece as usize].as_ref().expect("the model has that piece").points().iter().map(|p| posed.point([p.x, p.y, p.z])).collect()
    }

    fn high(posed: &Posed) -> f32 {
        corners(posed).iter().map(|p| p.y).fold(f32::MIN, f32::max)
    }

    #[test]
    fn every_piece_that_is_posed_is_there() {
        within(Chapter::Gorge, || {
            let world = Greybox::new();
            let mut kinds = std::collections::HashMap::new();
            // The board is cut into slices as it is loaded.
            for posed in moving(&world).filter(|p| p.kind != PropKind::BambooRamp) {
                let has = kinds.entry(posed.kind as usize).or_insert_with(|| pieces(posed.kind).iter().map(Option::is_some).collect::<Vec<_>>());
                assert!(has.get(posed.piece as usize) == Some(&true), "{:?} has no piece {}", posed.kind, posed.piece);
            }
        });
    }

    /// What he walks on is what one sees: the planks of the bridge once it is down, and the disc of every pillar.
    #[test]
    fn he_stands_on_what_one_sees() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            for (k, l) in gorge().links.iter().enumerate().filter(|(_, l)| l.how == How::Bridge) {
                world.bridges[k] = 9.0;
                let deck = &drawbridge(&world, k, l)[1];
                let (ax, az) = way(l);
                let long = level(l.from, l.to);
                for n in 0..=10 {
                    let (x, z) = (l.from.0 + ax * long * n as f32 / 10.0, l.from.1 + az * long * n as f32 / 10.0);
                    // The highest point of the planks near there, not of the posts beside them
                    let near = corners(deck).into_iter().filter(|p| (p.x - x).hypot(p.z - z) < 0.7).map(|p| p.y).fold(f32::MIN, f32::max);
                    assert!((near - l.from.2).abs() < 0.20, "the planks lie {:.2} m off his feet, {n} tenths on", near - l.from.2);
                }
            }
            for posed in pillars(&world).filter(|p| p.piece == 1) {
                let top = high(&posed);
                let foot = (0..LIFTS).map(|n| lift(n).from).find(|p| level(*p, (posed.frame.at.x, posed.frame.at.z, 0.0)) < 0.1).unwrap();
                assert!((top - foot.2).abs() < 0.13, "the disc lies {:.2} m off", top - foot.2);
            }
        });
    }

    /// However high it stands, the shaft still reaches into its sleeve.
    #[test]
    fn a_pillar_never_leaves_its_sleeve() {
        within(Chapter::Gorge, || {
            for n in (0..LIFTS).filter(|&n| lift(n).how == How::Pillar) {
                let l = lift(n);
                let rise = l.to.2 - l.from.2;
                let below = l.from.2 + rise + DISC_OVER - PILLAR_TALL * rise * (1.0 - SLEEVE);
                assert!(below < l.from.2 + 0.42, "pillar {n} ends {:.2} m over its sleeve", below - l.from.2 - 0.42);
            }
        });
    }

    /// The canes of a burst bundle come to lie on the ground, and later nothing is left of them.
    #[test]
    fn brittle_bamboo_falls_flat_and_goes() {
        let foot = Frame::upright(V::new(0.0, 0.0, 0.0), 0.0);
        let lying = bundle(foot, [1.66, 3.0, 1.66], Some(1.2), true);
        assert_eq!(lying.len(), CANES as usize + 1);
        for cane in &lying {
            let low = corners(cane).iter().map(|p| p.y).fold(f32::MAX, f32::min);
            assert!(high(cane) < 0.75 && low > -0.25, "cane {} lies from {low} to {}", cane.piece, high(cane));
        }
        assert!(bundle(foot, [1.66, 3.0, 1.66], Some(GONE), true).is_empty());
    }

    /// The spans begin and end on firm ground and hang in between.
    #[test]
    fn bamboo_carries_the_road_from_bank_to_bank() {
        for (a, b, _) in SPANS {
            for (p, q) in [(a, b), (b, a)] {
                let long = level(p, q);
                let (x, z) = (p.0 - (q.0 - p.0) / long * 0.35, p.1 - (q.1 - p.1) / long * 0.35);
                assert!((ground(x, z) - p.2).abs() < 0.35, "at ({x:.1}, {z:.1}) the ground lies {:.2} m off the road", ground(x, z) - p.2);
            }
            assert!(ground((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5) < a.2 - 2.0);
        }
    }

    /// Whatever comes down as a fall comes down into a pool, a brook or a flume, and never onto a road or the grass.
    #[test]
    fn everything_that_falls_is_caught() {
        for (n, f) in faces().iter().enumerate() {
            for across in [-0.6, 0.0, 0.6] {
                let (a, b) = f.along();
                let (x, z) = (f.foot.0 + f.into.0 * 1.1 + a * across * f.half, f.foot.1 + f.into.1 * 1.1 + b * across * f.half);
                assert!(is_water(x, z, f.foot.2), "fall {n} comes down on dry ground at ({x:.1}, {z:.1})");
            }
        }
        for (k, ways) in LANDS.iter().enumerate() {
            for (n, p) in ways.iter().enumerate().filter(|(n, _)| (k, *n) != (EAST, 1)) {
                // Down the shaft it falls on into the pool of the cave.
                let shaft = level(*p, super::super::gorge_caves::SHAFT) < 1.6 && is_water(super::super::gorge_caves::SKYLIGHT.0, super::super::gorge_caves::SKYLIGHT.1, super::super::gorge_caves::SKYLIGHT.2);
                assert!(shaft || is_water(p.0, p.1, p.2), "dial {k}, gap {n}: dry ground at {p:?}");
                // It goes out through the gap and not over the ring beside it.
                let (d, a) = (DIALS[k], groove(k, n as f32));
                let off = (p.1 - d.1).atan2(p.0 - d.0) - a;
                assert!(off.cos() > 0.95, "dial {k}, gap {n} points {:.0} degrees past it", off.to_degrees());
            }
        }
        let foot = (0..LIFTS).map(|n| lift(n).from).find(|p| level(*p, DIALS[EAST]) < 4.0 && lift(works::BOARD).from != *p).unwrap();
        assert!(level(LANDS[EAST][1], foot) < 0.5 * PILLAR_WIDE, "the water does not reach the pillar");
        assert!(is_water(CATCHES[0].0 .0, CATCHES[0].0 .1 - 0.25, CATCHES[0].0 .2), "the spring falls beside its pool");
        // The race runs downhill all the way from its spring into its pool.
        let way = [CATCHES[3].0, DITCHES[0][0], DITCHES[0][1], DITCHES[1][0], DITCHES[1][1]];
        assert!(way.windows(2).all(|w| w[0].2 >= w[1].2 - 0.001) && level(DITCHES[1][1], RACE_POOL) < 1.45 + 0.5);
        for (p, half) in CATCHES {
            assert!(clear_of_roads(p.0, p.1) > half - 0.2 || p.2 == PLUG.2, "a pool lies in the road at {p:?}");
        }
    }

    /// The middle of the board is where his feet are, however it swings, and its slices never part.
    #[test]
    fn the_board_bends_in_one_piece_under_his_feet() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props").join(prop_spec(PropKind::BambooRamp).glb);
            let count = slices(PropKind::BambooRamp).unwrap();
            let cut = glb::pieces(&std::fs::read(file).unwrap()).unwrap()[0].as_ref().unwrap().sliced(-0.5, 0.5, count);
            for n in 0..60 {
                world.works.board.step(1.0 / 60.0, n > 5);
                let posed: Vec<Posed> = board(&world);
                let deck = lift(works::BOARD).from.2 + world.works.risen(works::BOARD);
                let top = [count / 2 - 1, count / 2]
                    .iter()
                    .flat_map(|&k| cut[k].as_ref().unwrap().points().iter().map(|p| posed[k].point([p.x, p.y, p.z]).y).collect::<Vec<_>>())
                    .fold(f32::MIN, f32::max);
                assert!((top - deck).abs() < 0.10, "his feet are {:.2} m off the canes", deck - top);
                for k in 1..count {
                    let x = k as f32 / count as f32 - 0.5;
                    let (a, b) = (posed[k - 1].point([x, 0.1, 0.2]), posed[k].point([x, 0.1, 0.2]));
                    assert!((a - b).length() < 1e-4, "slices {} and {k} part", k - 1);
                }
            }
        });
    }
}
