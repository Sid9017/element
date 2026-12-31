//! What is left of the west wing, as models: the brow of rock over the ravine and the bowl of dew that wets it, the scales, the
//! ferns that unroll over a chasm, the buds in the two ponds, and the low cracks under which only water gets through.
//!
//! The rules live in `gorge_works`, `moisture_bloom`, `hydro_surge` and `seep_flume`; here their state becomes poses.
use super::{
    flat,
    garden::{gorge_land::ground, noise, rgb},
    gorge::{at, up},
    gorge_caves as caves,
    gorge_rig::{bundle, jet, splash},
    gorge_scene::{put, where_it_waits},
    gorge_works::{self as works, SCALES},
    gorge_world::{level, Greybox},
    hydro_surge::{OPENING, PONDS},
    moisture_bloom::fern_line,
    pose::{mix, Frame, Posed},
    seep_flume::{slits, way},
    world_spec::smooth,
    world_spec_ch2::{gorge, leaf_sag, project, How, Link, BROWS, CEILINGS, LEAVES, LIFTS, P},
    wpe::{PropKind, PropPlacement},
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::TAU;

pub const KINDS: [PropKind; 4] = [PropKind::WaterScoopLeaf, PropKind::GiantFernBridge, PropKind::CounterweightScale, PropKind::DewdropBud];

/// Its x points along `(x, z)`, level.
fn along(at: V, (x, z): (f32, f32)) -> Frame {
    Frame::upright(at, (-z).atan2(x))
}

// --------------------------------------------------------------------------------------------- the brow and its bowl of dew

/// The strip under the brow
pub const ARCH: usize = 2;
/// How the bowl is stretched, how high its bottom and its rim lie in the model, and the end of its stalk.
const BOWL: [f32; 3] = [4.4, 1.35, 4.2];
const BOTTOM: f32 = 0.27;
const LIP: [f32; 3] = [0.49, 0.755, -0.05];
const STALK: [f32; 3] = [-0.33, 0.17, 0.0];
/// Where its water comes down: a hollow on the brow. From there it seeps through the rock.
pub const PUDDLE: P = (-86.95, -30.5, 42.5);

fn bowl_layer() -> (V, f32) {
    let l = gorge().layers.iter().find(|l| l.mover == Some(works::BUCKET)).expect("that leaf hangs there");
    (at(l.a), leaf_sag(works::BUCKET))
}

/// The bowl that stands in for the leaf that pours. It tips towards the brow.
fn bowl_pose(world: &Greybox) -> Posed {
    let (heart, sag) = bowl_layer();
    let sway = 0.012 * (world.time * 1.1).sin();
    // Its bottom is what he hangs from.
    let frame = along(heart - up(sag + 0.14 + BOTTOM * BOWL[1]), works::BUCKET_TIP);
    let whole = Posed::new(PropKind::WaterScoopLeaf, frame, 0.6 * BOWL[0]).sized(BOWL[0], BOWL[1], BOWL[2]);
    whole.swung([0.0, BOTTOM, 0.0], [0.0, 0.0, 1.0], -0.30 * world.works.bend() - sway)
}

/// How full it is: it empties as it pours, and the dew gathers again.
fn fill(world: &Greybox) -> f32 {
    let t = world.works.poured;
    if t <= 0.0 { 1.0 } else { (1.0 - smooth(0.1, 1.5, t)).max(smooth(3.6, 5.4, t)) }
}

fn bowl(world: &Greybox) -> Vec<Posed> {
    let bowl = bowl_pose(world);
    let root = bowl.point(STALK);
    let foot = V::new(root.x - 0.5, ground(root.x - 0.5, root.z + 0.7) - 0.3, root.z + 0.7);
    let mut all = super::gorge_herd::stalk(root, foot, bowl.frame.x);
    all.push(bowl);
    all
}

/// Stalactites along the edge of the brow. Where they hang one can hang, too, once it is wet.
fn brow(world: &Greybox) -> impl Iterator<Item = Posed> {
    let wet = world.damp(ARCH) > 0.0;
    let (a, b, half) = CEILINGS[ARCH];
    let long = level(a, b);
    let (ax, az) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
    (0..22).map(move |n| {
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        let (u, r) = ((n / 2) as f32 / 10.0, half * (0.80 + 0.16 * noise(n as f32 * 1.7, 5.0)));
        let (x, z) = (a.0 + ax * long * u - az * side * r, a.1 + az * long * u + ax * side * r);
        caves::drop_stone(V::new(x, a.2 + 0.22, z), 0.62 + 0.6 * noise(n as f32 * 2.9, 1.0), n, false, wet)
    })
}

// ------------------------------------------------------------------------------------------------------------- the scales

/// From the pan he steps on to the other one.
const ARMS: [(f32, f32); 3] = [(1.05, 2.65), (2.1, 1.15), (1.0, 2.4)];
/// The middle of a pan from the middle of the beam, and in the beam its underside, its top and the place it turns about.
const PAN: f32 = 0.365;
const BEAM: (f32, f32) = (0.226, 0.375);
const THICK: f32 = 1.3;

/// The foot and the beam of the scale `k`.
fn scale(k: usize) -> impl Fn(f32) -> [Posed; 2] {
    let (p, arm) = (at(SCALES[k]), ARMS[k]);
    let size = arm.0.hypot(arm.1) / (2.0 * PAN);
    let high = works::PAN_HIGH[k];
    move |dip: f32| {
        let middle = p + V::new(arm.0 * 0.5, 0.0, arm.1 * 0.5);
        let frame = along(middle + up(high - BEAM.1 * THICK), (-arm.0, -arm.1));
        let whole = Posed::new(PropKind::CounterweightScale, frame, 0.6 * size).sized(size, THICK, size);
        let beam = whole.piece(1).swung([0.0, 0.2307, 0.0], [0.0, 0.0, 1.0], -(dip / (PAN * size)).asin());
        // The stone under it reaches down into the ground.
        let top = high - (BEAM.1 - BEAM.0) * THICK;
        let tall = (top + 0.45) / 0.231;
        let foot = Posed { frame: along(middle + up(top - 0.231 * tall + 0.03), (-arm.0, -arm.1)), ..whole }.sized(size, tall, size);
        [foot, beam]
    }
}

/// Whether a beam or its pans lie over that place: grass would hide them.
pub fn is_under_a_scale(x: f32, z: f32, y: f32) -> bool {
    SCALES.iter().zip(ARMS).any(|(s, (ax, az))| (y - s.2).abs() < 1.2 && project(*s, (s.0 + ax, s.1 + az, s.2), x, z).1 < 1.05)
}

/// How far the pan he steps on has gone down.
fn dip(k: usize) -> f32 {
    leaf_sag(LEAVES + LIFTS + k)
}

fn scales() -> impl Iterator<Item = Posed> {
    (0..SCALES.len()).flat_map(|k| scale(k)(dip(k)))
}

/// Where the other pan is now: there stands the cage that opens when it is thrown up.
pub fn far_pan(k: usize) -> V {
    scale(k)(dip(k))[1].point([-PAN, BEAM.1, 0.0])
}

/// The sprites that something holds fast sit behind canes, until these fall.
fn cages(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    [5_u8, 6, 8, 9, 14].into_iter().flat_map(move |n| {
        let since = world.is_free(n).then_some(world.freed[n as usize]);
        // Freed, the sprite of the ravine is with him at once, but its cage falls apart where it stood.
        let foot = if n == 9 { far_pan(works::RAVINE) } else { where_it_waits(world, n) };
        let bright = if caves::holds(foot.x, foot.z) { 1.8 } else { 1.0 };
        let canes = bundle(Frame::upright(foot + up(0.05), 0.4 + n as f32), [1.35, 0.90, 1.35], since, false);
        canes.into_iter().map(move |p| p.tinted([bright; 3]))
    })
}

// -------------------------------------------------------------------------------------------------------------- the ferns

/// Into so many slices a fern is cut; each covers two pieces of its middle line.
pub const FRONDS: usize = 20;
/// How thick it is made, and how high its rib lies in the model from its root to its tip.
const RIB: f32 = 4.2;
const RIBS: [f32; 11] = [0.030, 0.064, 0.083, 0.083, 0.077, 0.066, 0.060, 0.051, 0.048, 0.040, 0.040];

fn fern(world: &Greybox, k: usize, l: &Link) -> impl Iterator<Item = Posed> {
    let t = world.moisture.fern[k];
    let long = level(l.from, l.to);
    let line = fern_line(t, long);
    let (a, (ax, az)) = (at(l.from), way(l));
    let rise = l.to.2 - l.from.2;
    // Along its middle line, with the direction square to it there
    let on = move |n: usize| {
        let (p, q) = (line[n.saturating_sub(1)], line[(n + 1).min(line.len() - 1)]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let d = dx.hypot(dy);
        let (x, y) = line[n];
        let u = n as f32 / 40.0 * 10.0;
        let i = (u as usize).min(9);
        let rib = (RIBS[i] + (RIBS[i + 1] - RIBS[i]) * (u - i as f32)) * RIB;
        let out = V::new(-dy / d * ax, dx / d, -dy / d * az);
        // What he walks on is the top of the rib.
        (a + V::new(ax * x, y + rise * (x / long).clamp(0.0, 1.0) + 0.02, az * x) - out * rib, out)
    };
    let side = V::new(-az, 0.0, ax);
    (0..FRONDS).map(move |n| {
        let ((p, up_there), (q, _)) = (on(2 * n), on(2 * n + 2));
        let s = (n as f32 + 0.5) / FRONDS as f32;
        let green = smooth(0.02 + 0.57 * s, 0.34 + 0.66 * s, t);
        let open = 0.42 + 0.58 * smooth(0.32 + 0.72 * s, 0.60 + 0.75 * s, t);
        let from = n as f32 / FRONDS as f32 - 0.5;
        let step = (q - p).length();
        let x = (q - p) * (1.0 / step);
        let whole = step * FRONDS as f32;
        let frame = Frame { at: p - x * (from * whole), x, y: up_there, z: side };
        Posed::new(PropKind::GiantFernBridge, frame, long).sized(whole, RIB, long * open).piece(n as u8).tinted(mix([1.02, 0.66, 0.92], [0.80, 1.02, 0.86], green))
    })
}

// --------------------------------------------------------------------------------------------------------------- the buds

/// How large a bud is made, and how far its six petals lean out: every other one lies outside.
const BUD: f32 = 1.35;
const LEAN: [f32; 2] = [34.0, 52.0];
/// Water is drawn so far below the level the rules give it.
const SUNK: f32 = 0.27;

fn bud(world: &Greybox, k: usize) -> impl Iterator<Item = Posed> {
    let bud = &world.surge.buds[k];
    let (time, m) = (world.time + 3.0 * k as f32, PONDS[k].0);
    let u = (bud.open / OPENING).min(1.0);
    let afloat = V::new(bud.x, m.2 - SUNK - 0.05 + 0.03 * (time * 1.7).sin(), bud.z);
    let push = (bud.vx() * 0.10, bud.vz() * 0.10);
    let frame = Frame::upright(afloat, 0.4 + 0.12 * (time * 0.5).sin()).pitched(push.1.clamp(-0.2, 0.2)).rolled(-push.0.clamp(-0.2, 0.2) + 0.03 * (time * 1.3).sin());
    let whole = Posed::new(PropKind::DewdropBud, frame, BUD).sized(BUD, BUD, BUD);
    // The drop on its top sinks into the flower as that opens.
    let sinks = smooth(0.25, 0.8, u);
    let drop = Posed { frame: frame.at_point([0.0, -0.52 * BUD * sinks, 0.0]), ..whole }.piece(1);
    let petals = (0..6).map(move |n| {
        // One after the other round the stem, as `rig_gorge.py` has them
        let turn = (75.0 - 60.0 * n as f32).to_radians();
        let (s, c) = turn.sin_cos();
        let outer = n % 2;
        let begins = [0.30, 0.10][outer];
        whole.piece(2 + n as u8).swung([0.052 * c, 0.1444, 0.052 * s], [s, 0.0, -c], LEAN[outer].to_radians() * smooth(begins, begins + 0.68, u))
    });
    [whole, drop].into_iter().chain(petals)
}

/// Bare stones round the hollow a bud has to be driven into. Towards the middle of the pond they leave it open.
fn basin(k: usize) -> impl Iterator<Item = PropPlacement> {
    let (m, _, _, (x, z)) = PONDS[k];
    let opens = (m.1 - z).atan2(m.0 - x);
    (0..7).map(move |n| {
        let a = opens + 0.95 + (TAU - 1.9) * n as f32 / 6.0;
        let (px, pz) = (x + a.cos() * 1.28, z + a.sin() * 1.28);
        let s = 0.52 + 0.16 * noise(n as f32 * 3.1, k as f32 * 7.0);
        put(PropKind::RollingBoulder, V::new(px, (m.2 - SUNK - 0.42 * s).max(ground(px, pz) - 0.12), pz), n as f32 * 2.3, [s; 3])
    })
}

// ------------------------------------------------------------------------------------------------------------- the cracks

/// What water has room under
pub const GAP: f32 = 0.35;

/// Boulders wedged between two others right across the road: under them there is a hand's breadth.
fn crack(p: P, (ax, az): (f32, f32), half: f32) -> impl Iterator<Item = PropPlacement> {
    let turn = (-ax).atan2(-az);
    let on = move |side: f32, high: f32| V::new(p.0 - az * side, p.2 + high, p.1 + ax * side);
    let wedged = (0..3).map(move |n| {
        let k = n as f32 - 1.0;
        let wide = (2.0 * half + 1.3) / 3.0;
        put(PropKind::MossyBoulder, on(k * wide * 0.92, GAP + 0.07 * (n % 2) as f32), turn + if n == 1 { TAU * 0.5 } else { 0.0 }, [wide * 1.22 / 1.54, 1.02 + 0.22 * (n % 2) as f32, 0.70])
    });
    let feet = [-1.0_f32, 1.0].into_iter().map(move |s| {
        let q = on(s * (half + 0.95), 0.0);
        put(PropKind::MossyBoulder, V::new(q.x, ground(q.x, q.z).min(p.2 + 0.2) - 0.22, q.z), turn + s, [0.74, 0.86, 0.78])
    });
    wedged.chain(feet)
}

// ------------------------------------------------------------------------------------------------------------- everything

pub fn standing() -> Vec<PropPlacement> {
    // Stones that lie on the brow and break its line
    let top = BROWS[0].0 .2;
    let loose = [(-86.1, -34.9, 0.62, 0.3), (-85.4, -38.4, 0.85, 1.9), (-81.0, -39.3, 0.70, 4.1)].into_iter().map(move |(x, z, s, turn)| put(PropKind::MossyBoulder, V::new(x, top - 0.16 * s - if x > -83.0 { 0.2 } else { 0.0 }, z), turn, [s; 3]));
    loose.chain(slits().iter().flat_map(|&(p, way, half)| crack(p, way, half)).chain((0..PONDS.len()).flat_map(basin))).collect()
}

pub fn moving(world: &Greybox) -> impl Iterator<Item = Posed> + '_ {
    let ferns = gorge().links.iter().enumerate().filter(|(_, l)| l.how == How::Fern).flat_map(move |(k, l)| fern(world, k, l));
    bowl(world).into_iter().chain(brow(world)).chain(scales()).chain(cages(world)).chain(ferns).chain((0..PONDS.len()).flat_map(move |k| bud(world, k)))
}

/// A level sheet of water, darker towards its middle.
fn pool(middle: V, wide: f32, deep: f32, heart: Color, rim: Color) {
    const SIDES: usize = 26;
    let on = |k: usize| {
        let (s, c) = (k as f32 * TAU / SIDES as f32).sin_cos();
        middle + V::new(c * wide, 0.0, s * deep)
    };
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        for k in 0..SIDES {
            for (p, c) in [(middle, heart), (on(k + 1), rim), (on(k), rim)] {
                rl::rlColor4ub(c.r, c.g, c.b, c.a);
                rl::rlVertex3f(p.x, p.y, p.z);
            }
        }
        rl::rlEnd();
    }
}

/// The dew in the bowl and on its way down, the wet under the brow, and the gloom in the cracks. Blended, without depth of its own.
pub fn water(world: &Greybox, eye: V) {
    let (here, time, all) = (world.here(), world.time, &world.works);
    let (heart, sag) = bowl_layer();
    if level((heart.x, heart.z, 0.0), here) < 45.0 {
        let full = fill(world);
        if full > 0.04 {
            let wide = 1.15 + 0.62 * full;
            pool(heart + up(0.36 * full - 0.12 - sag), wide, wide * 0.96, rgb(0x2FA9CF).alpha(0.80), rgb(0x8CEBEA).alpha(0.72));
            for n in 0..3 {
                let t = (time * 0.35 + n as f32 / 3.0).fract();
                caves::ring(heart + V::new(0.5 * (n as f32 * 2.1).cos(), 0.38 * full - 0.11 - sag, 0.5 * (n as f32 * 2.1).sin()), 0.10 + 0.7 * t * full, 0.02, rgb(0xF7FFFA).alpha(0.6 * (1.0 - t)));
            }
        }
        let puddle = at(PUDDLE) + up(0.03);
        if (0.12..1.7).contains(&all.poured) {
            let lip = bowl_pose(world).point(LIP);
            let long = (2.0 * (lip.y - puddle.y).max(0.1) / 9.8).sqrt();
            let swell = smooth(0.1, 0.35, all.poured) * smooth(1.7, 1.2, all.poured);
            jet(lip, V::new(puddle.x - lip.x, 0.0, puddle.z - lip.z) * (1.0 / long), puddle.y, 0.15 + 0.45 * swell, time, eye);
            splash(puddle, 0.8 * swell.max(0.2), time, eye);
        }
        let stays = smooth(0.4, 1.0, all.poured) * smooth(0.0, 1.5, all.arch_wet());
        if stays > 0.0 {
            caves::glow(puddle, V::new(1.25, 0.0, 0.0), V::new(0.0, 0.0, 1.0), rgb(0x3CC4CB).alpha(0.85 * stays));
        }
        // Waiting under it he sees where he is to weigh it down.
        if world.cling.as_ref().is_some_and(|c| c.strip == super::adhesion::UNDER_LEAVES + works::BUCKET) && all.poured == 0.0 {
            caves::glow(at(works::Works::tip()) - up(0.25), V::new(0.5, 0.0, 0.0), V::new(0.0, 0.4, -0.3), rgb(0xBFFBF0).alpha(0.5 + 0.2 * (time * 5.0).sin()));
        }
        if world.damp(ARCH) > 0.0 {
            // The rock lies over it: its wet underside shines through.
            super::gpu::flush();
            unsafe { rl::rlDisableDepthTest() };
            caves::film_on(world, ARCH, time);
            super::gpu::flush();
            unsafe { rl::rlEnableDepthTest() };
            caves::drips_on(ARCH, time, |x, z| ground(x, z).max(gorge().support_below(x, z, 39.0, 0).0));
        }
    }
    for &(p, (ax, az), half) in slits().iter().filter(|s| level(s.0, here) < 40.0) {
        // Dark under the stones, and drops that fall there
        let (across, deep) = (V::new(-az, 0.0, ax) * (half + 0.5), V::new(ax, 0.0, az) * 0.75);
        for high in [0.04, 0.14] {
            caves::glow(at(p) + up(high), across, deep, rgb(0x0B1A20).alpha(0.55));
        }
        for n in 0..5 {
            let t = (time * 0.7 + n as f32 * 0.37).fract();
            let q = at(p) + across * ((n as f32 - 2.0) * 0.36) + deep * 0.95 + up(GAP * (1.0 - t * t));
            flat::ball(q, 0.035, rgb(0xBDF3F2).alpha(0.9));
        }
    }
}

/// How the brow gets thicker towards the wall it grows out of.
pub fn root(x: f32, z: f32) -> f32 {
    let (a, b, _) = BROWS[1];
    2.4 * project(a, b, x, z).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        adhesion::{BODY, UNDER_LEAVES},
        chapter::{within, Chapter},
        glb,
        gorge_herd::slices,
        input::ActionInput,
        sim::Form,
        wpe::prop_spec,
    };

    const DT: f32 = 1.0 / 60.0;

    fn pieces(kind: PropKind) -> Vec<Option<crate::gpu::Triangles>> {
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
            let mut kinds = std::collections::HashMap::new();
            for posed in moving(&Greybox::new()) {
                let has = kinds.entry(posed.kind as usize).or_insert_with(|| pieces(posed.kind).iter().map(Option::is_some).collect::<Vec<_>>());
                assert!(has.get(posed.piece as usize) == Some(&true), "{:?} has no piece {}", posed.kind, posed.piece);
            }
        });
    }

    /// From the tip of the bowl he comes under the brow at any pace, and never on top of it.
    #[test]
    fn from_the_bowl_he_drops_under_the_brow() {
        within(Chapter::Gorge, || {
            for dash in [false, true] {
                let mut world = Greybox::new();
                let (tip, bucket) = (works::Works::tip(), UNDER_LEAVES + works::BUCKET);
                world.hero.switch_form(Form::Water, true);
                world.hero.carry_to((tip.0, tip.1, 43.0 - BODY + 0.6), DT);
                world.hero.let_go(1.0);
                (0..30).for_each(|_| world.step(DT, ActionInput::default(), |_| {}));
                assert!(world.cling.as_ref().is_some_and(|c| c.strip == bucket), "he does not hang from the bowl: {:?}", world.here());
                world.works.poured = 0.7;
                let (dx, dz) = works::BUCKET_TIP;
                let ahead = ActionInput { move_x: dx, move_y: dz, sprint_held: dash, ..Default::default() };
                world.step(DT, ActionInput { jump_pressed: true, ..ahead }, |_| {});
                for _ in 0..70 {
                    // Below the edge the second jump takes him up to the wet rock.
                    let below = world.here().2 < CEILINGS[ARCH].0 .2 - 1.3 && world.hero.jumps > 0;
                    world.step(DT, if below { ActionInput { jump_pressed: true, ..Default::default() } } else { ahead }, |_| {});
                    assert!(!world.stands() || world.here().2 < 40.0, "dash {dash}: he stands on the brow at {:?}", world.here());
                    if world.cling.is_some() {
                        break;
                    }
                }
                let strip = world.cling.as_ref().map(|c| c.strip);
                assert!(strip == Some(ARCH), "dash {dash}: he is at {:?}", world.here());
            }
        });
    }

    /// The rock lies over all of the strip he hangs from, close above it, and grows out of the wall.
    #[test]
    fn the_brow_covers_what_he_hangs_from() {
        let (a, b, half) = CEILINGS[ARCH];
        for k in 2..=10 {
            let u = k as f32 / 10.0;
            for side in [-0.8, 0.0, 0.8] {
                let long = level(a, b);
                let (x, z) = (a.0 + (b.0 - a.0) * u - (b.1 - a.1) / long * side * half, a.1 + (b.1 - a.1) * u + (b.0 - a.0) / long * side * half);
                assert!(BROWS.iter().any(|&(c, d, wide)| project(c, d, x, z).1 < wide), "no rock over ({x:.1}, {z:.1})");
            }
        }
        assert!((0.6..1.6).contains(&(BROWS[0].0 .2 - a.2)));
        let (_, wall, _) = BROWS[1];
        assert!(ground(wall.0 + 1.0, wall.1) > wall.2 - 0.6, "the brow ends in the air");
        // What pours out of the bowl comes down in its hollow.
        assert!(project(BROWS[0].0, BROWS[0].1, PUDDLE.0, PUDDLE.1).1 < BROWS[0].2 - 0.3);
    }

    /// The pan he steps on is where the rules have it, goes down under a stamp of ink, and lifts the other one.
    #[test]
    fn a_pan_goes_down_with_him() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            for (k, s) in SCALES.iter().enumerate() {
                let near = |world: &Greybox| {
                    let _ = world;
                    let beam = scale(k)(dip(k))[1];
                    corners(&beam).iter().filter(|p| (p.x - s.0).hypot(p.z - s.1) < 0.3).map(|p| p.y).fold(f32::MIN, f32::max) - s.2
                };
                let (rest, far) = (near(&world), far_pan(k).y);
                assert!((rest - works::PAN_HIGH[k]).abs() < 0.06, "scale {k} lies at {rest}");
                world.works.sprung[k] = true;
                (0..60).for_each(|_| world.step(DT, ActionInput::default(), |_| {}));
                assert!(near(&world) < rest - 0.15 && far_pan(k).y > far + 0.15, "scale {k} does not tip");
                let stands = gorge().support_below(s.0, s.1, s.2 + 0.5, 0).0 - s.2;
                assert!((stands - near(&world)).abs() < 0.08, "scale {k}: he stands at {stands} and not on the pan");
            }
        });
    }

    /// Rolled up a fern is a coil at its root; open, the top of its rib is the road.
    #[test]
    fn a_fern_becomes_the_road() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            let (k, l) = gorge().links.iter().enumerate().find(|(_, l)| l.how == How::Fern).unwrap();
            let reach = |world: &Greybox| fern(world, k, l).flat_map(|p| corners(&p)).map(|p| level((p.x, p.z, 0.0), l.from)).fold(0.0, f32::max);
            assert!(reach(&world) < 4.0, "{}", reach(&world));
            world.moisture.fern[k] = crate::moisture_bloom::UNROLL;
            let points: Vec<V> = fern(&world, k, l).flat_map(|p| corners(&p)).collect();
            assert!((reach(&world) - level(l.from, l.to)).abs() < 0.4);
            for n in 1..10 {
                let u = n as f32 / 10.0;
                let (x, z, y) = (l.from.0 + (l.to.0 - l.from.0) * u, l.from.1 + (l.to.1 - l.from.1) * u, l.from.2 + (l.to.2 - l.from.2) * u);
                let top = points.iter().filter(|p| (p.x - x).hypot(p.z - z) < 0.22).map(|p| p.y).fold(f32::MIN, f32::max);
                assert!((top - y).abs() < 0.22, "at {u} its rib lies {:.2} m off", top - y);
            }
        });
    }

    /// The petals lean out as it opens and stay on their stem.
    #[test]
    fn a_bud_opens() {
        within(Chapter::Gorge, || {
            let mut world = Greybox::new();
            let wide = |world: &Greybox| {
                let all: Vec<Posed> = bud(world, 1).skip(2).collect();
                let heart = all[0].frame.at;
                all.iter().flat_map(corners).map(|p| (p.x - heart.x).hypot(p.z - heart.z)).fold(0.0, f32::max)
            };
            let shut = wide(&world);
            world.surge.open_at_once(1);
            assert!(wide(&world) > shut * 1.6, "{shut} {}", wide(&world));
        });
    }

    /// Ink does not fit under the stones, and water does.
    #[test]
    fn the_cracks_leave_a_hands_breadth() {
        for &(p, way, half) in slits() {
            let wedged: Vec<PropPlacement> = crack(p, way, half).take(3).collect();
            assert!(wedged.iter().all(|s| s.y >= p.2 + GAP - 0.01 && s.y < p.2 + 0.5));
            let wide = |s: &PropPlacement| 1.54 * s.scale[0];
            let ends = [0, 2].map(|k| level((wedged[k].x, wedged[k].z, 0.0), p) + 0.5 * wide(&wedged[k]));
            assert!(ends.iter().all(|e| *e > half + 0.4), "one gets round them: {ends:?} of {half}");
        }
    }
}
