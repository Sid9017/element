//! What lives in the gorge and what it carries him on, as models: the leaves that give under him, the dandelion bugs over the
//! chasms, the shrimps and stones in the falls, the turtles, and the guard in his three coats of bamboo.
//!
//! The rules live in `gorge_foes`, `waterfall_climb`, `moisture_bloom` and `world_spec_ch2`; here their state becomes poses.
use super::{
    critters::{shelled, Gait},
    flat,
    garden::{gorge_land::ground, rgb},
    gorge::{at, up},
    gorge_foes::{self as foes, Big, Shell, Turtle, CAGES, PILLARS},
    gorge_rig::{bundle, splash, HEART, RACE_POOL},
    gorge_scene::{stone, to_camera},
    gorge_works::BUCKET,
    gorge_world::Greybox,
    moisture_bloom::crowns,
    pose::{Frame, Posed},
    quality,
    waterfall_climb::{faces, Face, CURLS},
    world_spec::smooth,
    world_spec_ch2::{gorge, leaf_sag, DeckLayer, LEAVES, P},
    wpe::PropKind,
};
use raylib_sys::Vector3 as V;
use std::f32::consts::{PI, TAU};

// ------------------------------------------------------------------------------------------------------ what can bend

/// A long model cut into `count` slices across its x, every point of it moved up by `lift` metres, which goes by how far along it
/// is, `-0.5..0.5`. Each slice is sheared, not turned: so its cut faces stay upright and meet those of the next one.
pub fn bent(whole: Posed, count: usize, lift: impl Fn(f32) -> f32) -> Vec<Posed> {
    let (long, frame) = (whole.scale.x, whole.frame);
    (0..count)
        .map(|k| {
            let [from, to] = [k, k + 1].map(|n| n as f32 / count as f32 - 0.5);
            let (low, high) = (lift(from), lift(to));
            let slope = (high - low) / ((to - from) * long);
            let mine = Frame { at: frame.at + frame.y * (low - slope * from * long), x: frame.x + frame.y * slope, ..frame };
            Posed { frame: mine, ..whole }.piece(k as u8)
        })
        .collect()
}

/// Into how many slices a model is cut as it is loaded, if it is one that bends. Each is drawn on its own: the light tier makes do
/// with fewer.
pub fn slices(kind: PropKind) -> Option<usize> {
    let (full, light) = match kind {
        PropKind::BambooRamp => (10, 6),
        PropKind::HorizontalDewLeaf | PropKind::ArchedDewLeaf => (14, 7),
        PropKind::GiantFernBridge => (super::gorge_west::FRONDS, super::gorge_west::FRONDS),
        _ => return None,
    };
    Some(if quality::lite() { light } else { full })
}

// ------------------------------------------------------------------------------------------------------------- leaves

/// How long a leaf is made, how thick and how wide, and how high the rib of the model lies where he stands.
struct Blade {
    kind: PropKind,
    size: [f32; 3],
    rib: f32,
}

const BLADES: [Blade; 2] = [
    Blade { kind: PropKind::HorizontalDewLeaf, size: [4.8, 4.6, 8.2], rib: 0.046 },
    Blade { kind: PropKind::ArchedDewLeaf, size: [5.2, 3.0, 9.0], rib: 0.190 },
];

/// All leaves with their numbers, but for the bowl that pours: that is one of `gorge_west`.
fn leaf_layers() -> impl Iterator<Item = (usize, &'static DeckLayer)> {
    gorge().layers.iter().filter_map(|l| l.mover.filter(|&k| k < LEAVES && k != BUCKET).map(|k| (k, l)))
}

/// How far a point `u` along the blade hangs lower than at rest while it gives by `sag` where he stands: nothing at its root, and
/// at its tip more than twice as much.
fn droop(u: f32, sag: f32) -> f32 {
    sag * ((u + 0.5) / 0.5).max(0.0).powf(1.25)
}

/// The leaf `k` with its stalk. A breeze moves its tip.
fn leaf(world: &Greybox, k: usize, l: &DeckLayer) -> Vec<Posed> {
    let blade = &BLADES[k % 2];
    let [long, thick, wide] = blade.size;
    let sag = leaf_sag(k);
    let breeze = 0.035 * (world.time * 1.3 + k as f32 * 1.9).sin();
    // Its x runs from the root to the tip, away from the rock.
    let frame = Frame::upright(at(l.a) - up(blade.rib * thick), -0.5 * PI + 0.10 * (k as f32 * 2.4).sin());
    let whole = Posed::new(blade.kind, frame, 0.6 * long).sized(long, thick, wide);
    let lift = |u: f32| -droop(u, sag) + breeze * (u + 0.5).max(0.0).powi(2) * 2.0;
    let mut all = bent(whole, slices(blade.kind).unwrap(), lift);
    // The stalk comes up out of the ground behind it, in joints as bamboo has them, and leans over a little at its top.
    let root = whole.point([-0.47, if k % 2 == 0 { 0.045 } else { 0.012 }, 0.0]);
    let foot = root - frame.x * 0.9;
    let foot = V::new(foot.x, ground(foot.x, foot.z).min(root.y - 0.6) - 0.3, foot.z);
    all.extend(stalk(root, foot, frame.x));
    all
}

/// A stalk in joints from `foot` up to `root`; `ahead` is where the leaf points.
pub fn stalk(root: V, foot: V, ahead: V) -> Vec<Posed> {
    let joints = ((root.y - foot.y) / 3.2).ceil().max(1.0) as usize;
    let on = |n: usize| {
        let u = n as f32 / joints as f32;
        V::new(foot.x + (root.x - foot.x) * u * u, foot.y + (root.y - foot.y) * u, foot.z + (root.z - foot.z) * u * u)
    };
    (0..joints).map(|n| {
        let (low, high) = (on(n), on(n + 1));
        let y = (high - low).normalize();
        let x = (ahead - y * y.dot(ahead)).normalize();
        // Thinner towards the leaf
        let thick = 2.1 - 1.0 * (n as f32 + 0.5) / joints as f32;
        let stalk = Frame { at: low, x, y, z: x.cross(y) };
        Posed::new(PropKind::BrittleBamboo, stalk, 2.4).piece(HEART).sized(thick, (high - low).length() / 0.92, thick).tinted([0.60, 0.98, 0.48])
    }).collect()
}

// ------------------------------------------------------------------------------------------------------------- the bugs

/// How large a dandelion bug is made, and how high its back, on which he lands.
const BUG: f32 = 2.05;
const BUG_BACK: f32 = 0.765;

/// A bug hovers with its back at `c`. Trodden on, it goes down, squashed, whirls once round and comes up again; `t` seconds ago.
fn bug(c: P, t: f32, time: f32) -> Posed {
    let dip = (-3.0 * t).exp() * (1.0 - (-18.0 * t).exp());
    let flat = 0.55 * (-7.0 * t).exp() * (t * 16.0).cos();
    let whirls = TAU * 2.0 * (1.0 - (-2.2 * t).exp());
    let (tall, wide) = (BUG * (1.0 - flat).max(0.4), BUG * (1.0 + 0.45 * flat));
    let bob = 0.08 * (time * 2.0).sin();
    let back = at(c) - up(0.6 * dip + bob);
    let frame = Frame::upright(back - up(BUG_BACK * tall), to_camera() + whirls + 0.22 * (time * 0.9).sin()).rolled(0.07 * (time * 1.7).sin());
    // It looks up a little, to whoever comes flying.
    let frame = frame.at_point([0.0, 0.42 * tall, 0.0]).pitched(-0.26).at_point([0.0, -0.42 * tall, 0.0]);
    Posed::new(PropKind::DandelionBug, frame, 1.8).sized(wide, tall, wide).tinted([1.42, 1.34, 1.10])
}

fn bugs(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let time = world.time;
    let row = crowns().iter().enumerate().map(move |(k, &(_, c))| bug(c, world.moisture.crowns[k], time + k as f32));
    let guides = foes::guides(world.foes.has_won_summit()).into_iter().enumerate().map(move |(k, g)| {
        let (x, y) = foes::sway(k, time);
        bug((g.0 + x, g.1, g.2 + y), world.guides[k], time + k as f32)
    });
    row.chain(guides)
}

// -------------------------------------------------------------------------------------------------------- in the falls

/// Along the falling water: up out of it, and its head down the way the water goes.
fn on_the_water(f: &Face, across: f32, high: f32) -> Frame {
    let y = V::new(-f.into.0, 0.0, -f.into.1);
    let z = up(-1.0);
    Frame { at: at(f.place(across, high)) - y * 0.30, x: y.cross(z), y, z }
}

const SHRIMP: f32 = 1.55;
/// The hinges of the two thumbs of its claws, and the lines they turn about.
const THUMBS: [([f32; 3], [f32; 3]); 2] = [([0.1736, 0.1605, 0.4286], [0.6157, 0.0, 0.7880]), ([-0.1736, 0.1605, 0.4286], [-0.6157, 0.0, 0.7880])];

/// A shrimp darts to and fro. Before it spits it draws itself together, reddens and opens its claws; then they snap shut.
fn shrimp(f: &Face, k: usize, high: f32, time: f32) -> [Posed; 3] {
    let since = f.curl(k, time);
    let curl = if since < CURLS { smooth(0.0, CURLS, since) } else { 0.0 };
    let snaps = if since < CURLS { 0.0 } else { (-9.0 * (since - CURLS)).exp() };
    let runs = f.shrimp(k, time + 0.05) - f.shrimp(k, time - 0.05);
    let frame = on_the_water(f, f.shrimp(k, time), high).yawed(-3.2 * runs).pitched(0.10 * (time * 9.0 + k as f32).sin() - 0.30 * curl + 0.25 * snaps);
    let warm = 1.0 + 0.35 * curl;
    let whole = Posed::new(PropKind::SnapShrimp, frame, 1.2)
        .sized(SHRIMP * (1.0 + 0.10 * curl), SHRIMP * (1.0 + 0.16 * curl), SHRIMP * (1.0 - 0.14 * curl + 0.10 * snaps))
        .tinted([warm, 1.0 - 0.10 * curl, 1.0 - 0.18 * curl]);
    let open = 0.10 * (time * 4.0).sin().max(0.0) + 0.75 * curl;
    let thumb = |n: usize| whole.piece(n as u8 + 1).swung(THUMBS[n].0, THUMBS[n].1, if n == 0 { -open } else { open });
    [whole, thumb(0), thumb(1)]
}

/// Stones that stand in the water, bamboo on its way down, and the shrimps he has not rammed yet.
fn in_the_falls(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let time = world.time;
    faces().iter().flat_map(move |f| {
        let climb = world.climb.as_ref().filter(|c| std::ptr::eq(&faces()[c.face], f));
        let stones = f.rocks.iter().enumerate().map(|(k, &(x, h))| {
            let middle = at(f.place(x, h)) + V::new(f.into.0, 0.0, f.into.1) * 0.35;
            stone(middle, 0.88, (f.into.0, f.into.1), 0.0, k + 1)
        });
        let (x, h) = f.log(time);
        let log = h.filter(|h| *h > 0.0).map(|h| {
            // It lies across the water and rolls as it falls.
            let side = V::new(f.along().0, 0.0, f.along().1);
            let (s, c) = (h * 1.3).sin_cos();
            let out = V::new(-f.into.0, 0.0, -f.into.1);
            let z = out * c + up(1.0) * s;
            let frame = Frame { at: at(f.place(x - 0.85, h)), x: side.cross(z), y: side, z };
            Posed::new(PropKind::BrittleBamboo, frame, 1.6).piece(HEART).sized(2.5, 1.7 / 0.93, 2.5)
        });
        let shrimps = f.shrimps.iter().enumerate().filter(move |(k, _)| !climb.is_some_and(|c| c.rammed.contains(k))).flat_map(move |(k, &h)| shrimp(f, k, h, time));
        stones.chain(log).chain(shrimps).collect::<Vec<_>>()
    })
}

// -------------------------------------------------------------------------------------------------------------- turtles

/// The mossy beetle of the valley, yellowed like old bamboo.
const TURTLE_TINT: [f32; 3] = [1.75, 1.02, 0.95];
const TURTLE: f32 = 1.18;

fn turtle(t: &Shell, time: f32) -> [Posed; 4] {
    let still = Gait { size: TURTLE, tint: TURTLE_TINT, ..Default::default() };
    let (gait, yaw) = match t.mode {
        // Shortly before it gets up it rocks.
        Turtle::Lies(s) => (Gait { flip: smooth(0.0, 0.25, s) * smooth(6.6, 6.3, s), rocks: if s > 4.5 { 0.16 * (time * 26.0).sin() } else { 0.05 * (time * 5.0).sin() }, tucked: 0.15 + 0.10 * (time * 7.0).sin(), ..still }, None),
        Turtle::Slides => (Gait { tucked: 1.0, skids: 0.8, ..still }, Some(time * 16.0)),
        Turtle::Paws(_) => (Gait { stride: (time * 4.0).rem_euclid(1.0), reach: [0.16, 0.0], bows: 0.35, rocks: 0.05 * (time * 45.0).sin(), ..still }, None),
        Turtle::Charges(_) => (Gait { stride: (time * 4.6).rem_euclid(1.0), reach: [0.22, 0.0], bows: 0.30, ..still }, None),
        Turtle::Walks => (Gait { stride: (time * 1.3).rem_euclid(1.0), reach: [0.18, 0.0], ..still }, None),
        Turtle::Rests(_) => (Gait { looks: 0.4 * (time * 1.4).sin(), ..still }, None),
    };
    // The model looks along its z.
    let stand = Frame::upright(at(t.at), yaw.unwrap_or(t.face.0.atan2(t.face.1)));
    shelled(stand, &gait)
}

// ----------------------------------------------------------------------------------------------------------- the guard

/// How large he is made. His three coats come off one after the other, the topmost first.
const GUARD: f32 = 2.7;
/// Of each coat: the point it turns about as it falls, the line, how far it turns, where it goes and how high it hops, as
/// `rig_gorge.py` has it.
const COATS: [([f32; 3], [f32; 3], f32, [f32; 3], f32); 3] = [
    ([0.0, 0.794, -0.023], [0.0, 0.0, 1.0], -130.0, [0.643, -0.685, 0.089], 0.11),
    ([0.0, 0.565, -0.009], [0.0, 0.0, 1.0], 160.0, [-0.876, -0.384, 0.0], 0.18),
    ([0.0, 0.308, 0.0], [1.0, 0.0, 0.0], -165.0, [0.0, -0.112, -0.965], 0.23),
];
/// Seconds in which a coat falls, until which it lies there, and after which it is gone in the ground.
const DROPS: f32 = 0.75;
const LIES: f32 = 1.5;
const GONE: f32 = 2.2;

/// Where the guard is `s` seconds after he has been beaten: along the race, over the edge of its pool and under.
pub fn rolls_off(world: &Greybox, s: f32) -> V {
    let (from, pool) = (at(world.foes.guard.at), at(RACE_POOL));
    let u = (s / 1.25).min(1.0);
    from + (pool - from) * u + up(0.55 * (PI * smooth(0.7, 1.0, u)).sin() - 1.9 * smooth(1.15, 1.6, s))
}

fn guard(world: &Greybox) -> Vec<Posed> {
    let (g, time) = (&world.foes.guard, world.time);
    let yaw = g.face.0.atan2(g.face.1);
    let ground = Frame::upright(at(g.at), yaw);
    let whole = |frame: Frame| Posed::new(PropKind::BambooBossTurtle, frame, GUARD);
    let mut all = Vec::new();
    // What has come off stays where he was.
    for (k, &(pivot, axis, turn, shift, hop)) in COATS.iter().enumerate().filter(|(k, _)| *k < g.beat as usize && g.shed[*k] < GONE) {
        let u = (g.shed[k] / DROPS).min(1.0);
        let sinks = 0.55 * GUARD * smooth(LIES, GONE, g.shed[k]);
        let fall = [shift[0] * u, shift[1] * u * u + hop * 4.0 * u * (1.0 - u), shift[2] * u].map(|v| v * GUARD);
        let coat = whole(ground).sized(GUARD, GUARD, GUARD).piece(k as u8 + 1).swung(pivot, axis, turn.to_radians() * u);
        all.push(Posed { frame: coat.frame.moved(ground.x * fall[0] + up(fall[1] - sinks) + ground.z * fall[2]), ..coat });
    }
    let mut frame = ground;
    let (mut tall, mut wide) = (1.0, 1.0);
    match g.mode {
        Big::Beaten(s) if s > 1.6 => return all,
        Big::Beaten(s) => {
            // Bare he spins off down the race, and into its pool.
            frame = Frame { at: rolls_off(world, s), ..ground.yawed(9.0 * s) };
        }
        Big::Sleeps => (tall, wide) = (0.86 + 0.025 * (time * 1.6).sin(), 1.05),
        Big::Dazed(s) => {
            let sits = smooth(0.0, 0.15, s) * smooth(foes::DAZED, foes::DAZED - 0.4, s);
            (tall, wide) = (1.0 - 0.14 * sits, 1.0 + 0.05 * sits);
            frame = ground.rolled(0.10 * sits * (time * 3.1).sin()).pitched(0.08 * sits * (time * 2.3).cos());
        }
        Big::Paws(_) => frame = ground.moved(ground.x * (0.05 * (time * 48.0).sin())).pitched(0.10),
        Big::Charges(s) => frame = ground.pitched(0.07).moved(up(0.07 * (s * 22.0).sin().abs())),
        Big::Rests(_) => tall = 1.0 + 0.02 * (time * 3.0).sin(),
    }
    let body = whole(frame).sized(GUARD * wide, GUARD * tall, GUARD * wide);
    all.push(body);
    all.extend((g.beat as usize..COATS.len()).map(|k| body.piece(k as u8 + 1)));
    all
}

/// The brittle pillars of his court, and the cage only he keeps shut.
fn court(world: &Greybox) -> Vec<Posed> {
    let (all, time) = (&world.foes, world.time);
    // The burst of a bundle lasts a second.
    let since = |p: P| all.bursts.iter().find(|b| b.0 == p && b.2 == 1).map(|b| b.1 * 2.7);
    let mut court: Vec<Posed> = PILLARS
        .iter()
        .enumerate()
        .filter_map(|(k, &p)| {
            let burst = since(p);
            (all.guard.pillars[k] || burst.is_some()).then(|| bundle(Frame::upright(at(p), k as f32 * 1.3), [1.05, 2.9, 1.05], burst, true))
        })
        .flatten()
        .collect();
    let (_, cage) = CAGES[1];
    if all.cages[1] || since(cage).is_some() {
        let shakes = 0.02 * (time * 2.0).sin();
        court.extend(bundle(Frame::upright(at(cage), 0.9).rolled(shakes), [1.85, 1.0, 1.85], since(cage), false).into_iter().map(|p| p.tinted([0.72, 0.98, 0.56])));
    }
    court
}

// ---------------------------------------------------------------------------------------------------------- everything

pub const KINDS: [PropKind; 9] = [
    PropKind::HorizontalDewLeaf, PropKind::ArchedDewLeaf, PropKind::DandelionBug, PropKind::SnapShrimp, PropKind::BambooBossTurtle,
    PropKind::BeetleShell, PropKind::BeetleHead, PropKind::BeetleLegsA, PropKind::BeetleLegsB,
];

pub fn moving(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let time = world.time;
    let leaves = leaf_layers().flat_map(move |(k, l)| leaf(world, k, l));
    let turtles = world.foes.turtles.iter().enumerate().flat_map(move |(k, t)| turtle(t, time + k as f32));
    leaves.chain(bugs(world)).chain(in_the_falls(world)).chain(turtles).chain(guard(world)).chain(court(world))
}

/// The dew at the tips of the leaves, and the race through the court. Blended, and without depth.
pub fn water(world: &Greybox, eye: V) {
    let time = world.time;
    let seen = |p: P| super::gorge_world::level(p, world.here()) < 45.0;
    for (k, l) in leaf_layers().filter(|(_, l)| seen(l.a)) {
        let long = BLADES[k % 2].size[0];
        let grows = (time * 0.35 + k as f32 * 0.37).fract();
        let tip = at(l.a) + V::new(0.0, -droop(0.48, leaf_sag(k)) - if k % 2 == 0 { 0.12 } else { 0.50 }, 0.47 * long);
        // A drop gathers, lets go and falls.
        let falls = (grows - 0.8).max(0.0) / 0.2;
        flat::ball(tip - up(2.6 * falls * falls), 0.10 * smooth(0.0, 0.5, grows) * (1.0 - 0.5 * falls), rgb(0xBDF3F2).alpha(0.9 * (1.0 - falls)));
    }
    if let Big::Beaten(s) = world.foes.guard.mode {
        // He sits at the bottom of the pool and blows bubbles.
        for n in 0..if (1.2..9.0).contains(&s) { 7 } else { 0 } {
            let u = (time * 0.7 + n as f32 / 7.0).fract();
            let p = at(RACE_POOL) + V::new(0.45 * (n as f32 * 2.4).sin(), -0.20 + 0.30 * u, 0.45 * (n as f32 * 3.7).cos());
            flat::ball(p, (0.07 + 0.05 * (n % 3) as f32) * (1.0 - 0.4 * u), rgb(0xEEFBFF).alpha(0.85 * (1.0 - u * u) * smooth(9.0, 8.0, s)));
        }
        if (1.1..2.6).contains(&s) {
            splash(at(RACE_POOL) - up(0.22), 1.1, time * 1.3, eye);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chapter::{within, Chapter},
        glb,
        gpu::Triangles,
        wpe::prop_spec,
    };

    /// The pieces of a model as the game loads them.
    fn pieces(kind: PropKind) -> Vec<Option<Triangles>> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props").join(prop_spec(kind).glb);
        let all = glb::pieces(&std::fs::read(file).unwrap()).unwrap();
        match slices(kind) {
            Some(count) => all[0].as_ref().unwrap().sliced(-0.5, 0.5, count),
            None => all,
        }
    }

    fn corners(posed: &Posed) -> Vec<V> {
        pieces(posed.kind)[posed.piece as usize].as_ref().expect("the model has that piece").points().iter().map(|p| posed.point([p.x, p.y, p.z])).collect()
    }

    #[test]
    fn every_piece_that_is_posed_is_there() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            world.foes.guard.beat = 3;
            let mut kinds = std::collections::HashMap::new();
            for posed in moving(&world) {
                let has = kinds.entry(posed.kind as usize).or_insert_with(|| pieces(posed.kind).iter().map(Option::is_some).collect::<Vec<_>>());
                assert!(has.get(posed.piece as usize) == Some(&true), "{:?} has no piece {}", posed.kind, posed.piece);
            }
        });
    }

    /// Where he may stand on a leaf there is leaf, at the height of his feet, however far it gives.
    #[test]
    fn a_leaf_lies_under_his_feet() {
        within(Chapter::Gorge, || {
            let world = Greybox::new();
            let mut done = 0;
            for (k, l) in leaf_layers() {
                for sag in [0.0, 0.55] {
                    crate::world_spec_ch2::sag_leaf(k, sag);
                    let points: Vec<V> = leaf(&world, k, l).iter().filter(|p| p.kind == BLADES[k % 2].kind).flat_map(corners).collect();
                    for (x, z) in [(0.0, 0.0), (0.9, 0.0), (-0.9, 0.0), (0.0, 0.8), (0.0, -0.8)] {
                        let near = points.iter().filter(|p| (p.x - l.a.0 - x).hypot(p.z - l.a.1 - z) < 0.45).map(|p| p.y).fold(f32::MIN, f32::max);
                        let off = near - (l.a.2 - sag);
                        // Towards the tip it bends down farther than under him.
                        let most = 0.30 + if z > 0.0 { 0.6 * sag } else { 0.15 * sag };
                        assert!(off.abs() < most, "leaf {k} gives by {sag}: {off:.2} m off his feet at ({x}, {z})");
                    }
                    crate::world_spec_ch2::sag_leaf(k, 0.0);
                    done += 1;
                }
            }
            assert_eq!(done, 2 * (LEAVES - 1), "all but the bowl");
        });
    }

    /// He lands on their backs behind the feelers, not in the air over them.
    #[test]
    fn the_back_of_a_bug_is_where_he_lands() {
        let c = (0.0, 0.0, 10.0);
        let points = corners(&bug(c, 9.0, 0.0));
        let back = points.iter().filter(|p| (0.25..0.7).contains(&p.x.hypot(p.z)) && p.x * to_camera().sin() + p.z * to_camera().cos() < 0.0).map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((back - c.2).abs() < 0.30, "{back}");
    }

    /// What is left of the guard gets smaller with every coat, and what has come off lies on the ground before it goes.
    #[test]
    fn the_guard_sheds_one_coat_after_the_other() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            world.foes.guard.mode = Big::Rests(0.0);
            let mut last = f32::MAX;
            for beat in 0..=2u8 {
                world.foes.guard.beat = beat;
                world.foes.guard.shed = [9.0; 3];
                let high = guard(&world).iter().flat_map(corners).map(|p| p.y).fold(f32::MIN, f32::max) - world.foes.guard.at.2;
                assert!(high < last - 0.3, "{beat} off: {high} m");
                last = high;
            }
            for k in 0..3 {
                world.foes.guard.beat = k + 1;
                world.foes.guard.shed = [9.0; 3];
                world.foes.guard.shed[k as usize] = 1.0;
                let coat = guard(&world)[0];
                let (low, high) = corners(&coat).iter().map(|p| p.y - world.foes.guard.at.2).fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
                assert!(coat.piece == k + 1 && low > -0.45 && low < 0.45, "coat {k} lies from {low} to {high}");
            }
        });
    }
}
