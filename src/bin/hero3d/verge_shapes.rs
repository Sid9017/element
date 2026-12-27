//! The shapes of `world_spec::verges`. Each piece grows from its own seed, so no two look alike, and every
//! part of it is bedded into the ground right below.
use super::shrine::{emit_block, lit_quad, lit_tri, MAT_BARK, MAT_LEAF, MAT_PAINT, MAT_STONE};
use super::{rgb, smooth, sun_dir, terrain, tint, Rng, Triangles};
use crate::world_spec::{
    verges::{Part, VergeKind, VergePiece},
    CAMERA_SIDE,
};
use raylib_sys::{Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

const UP: V = V { x: 0.0, y: 1.0, z: 0.0 };
/// Turn between two leaves on a stem: whatever is placed by it spreads evenly and never lines up.
const GOLDEN: f32 = 2.399_963;

pub fn emit(m: &mut Triangles, piece: &VergePiece) {
    let first = m.len();
    let rng = &mut Rng(piece.seed ^ 0x35c1_9b07);
    match piece.kind {
        VergeKind::Rocks | VergeKind::Stones | VergeKind::Snowed => stones(m, rng, piece),
        VergeKind::Log => log(m, rng, piece),
        VergeKind::Stump => stump(m, rng, piece),
        VergeKind::Ferns => ferns(m, rng, piece),
        VergeKind::Thicket => thicket(m, rng, piece),
        VergeKind::Ruin => ruin(m, rng, piece),
        VergeKind::Reeds => reeds(m, rng, piece),
        VergeKind::Tree => tree(m, rng, piece),
    }
    m.stand_on(first, terrain(piece.x, piece.z));
}

fn on_ground(x: f32, z: f32) -> V {
    V::new(x, terrain(x, z), z)
}

/// Level direction at the angle `a`.
fn level(a: f32) -> V {
    V::new(a.cos(), 0.0, a.sin())
}

fn stone_tone(rng: &mut Rng) -> Color {
    tint(rgb(0xb4ab90).lerp(rgb(0x9da092), rng.next()), rng.range(0.92, 1.10))
}

fn bark_tone(rng: &mut Rng) -> Color {
    tint(rgb(0x7d5f42).lerp(rgb(0x6f6148), rng.next()), rng.range(0.90, 1.12))
}

fn stones(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let standing = piece.kind == VergeKind::Stones;
    let tone = stone_tone(rng);
    for part in piece.parts() {
        let lean = if standing { rng.range(0.06, 0.20) } else { rng.range(0.0, 0.10) };
        let lean = level(rng.range(0.0, TAU)) * lean;
        let tone = tint(tone, rng.range(0.94, 1.06));
        boulder(m, rng, part, lean, tone);
    }
}

/// A weathered boulder: a ball hewn by a dozen planes, their edges worn round, and sunk into the turf.
fn boulder(m: &mut Triangles, rng: &mut Rng, part: Part, lean: V, tone: Color) {
    const CUTS: usize = 12;
    let (segs, rings) = if part.r > 0.30 { (18, 9) } else { (9, 5) };
    let turn = rng.range(0.0, TAU);
    let cuts: [(V, f32); CUTS] = std::array::from_fn(|k| {
        let up = 1.0 - (k as f32 + rng.range(0.15, 0.85)) / CUTS as f32 * 1.35;
        let flat = (1.0 - up * up).max(0.0).sqrt();
        (level(turn + k as f32 * GOLDEN + rng.range(-0.45, 0.45)) * flat + UP * up, rng.range(0.64, 0.90))
    });
    let surface = |dir: V| {
        let hits = || cuts.iter().map(|&(n, d)| (n, dir.dot(n), d)).filter(|c| c.1 > 0.05).map(|(n, c, d)| (n, d / c));
        let reach = hits().fold(1.0_f32, |near, (_, at)| near.min(at));
        let worn = |at: f32| (-(at - reach) * 22.0).exp();
        let normal = hits().fold(dir * worn(1.0), |sum, (n, at)| sum + n * worn(at));
        (dir * reach, normal.normalize())
    };
    let (s, c) = rng.range(0.0, TAU).sin_cos();
    let deep = part.r * rng.range(0.74, 1.0);
    let tall = part.h * 0.72; // half its height; what is left lies in the turf
    let crown = surface(UP).0.y * tall;
    let ground = on_ground(part.x, part.z);
    let at = |phi: f32, th: f32| {
        let (p, n) = surface(level(th) * phi.sin() + UP * phi.cos());
        let y = p.y * tall + part.h - crown;
        let n = V::new(n.x / part.r, n.y / tall, n.z / deep).normalize();
        let (x, z) = (p.x * part.r, p.z * deep);
        let spot = ground + V::new(x * c - z * s, y, x * s + z * c) + lean * y.max(0.0);
        (spot, V::new(n.x * c - n.z * s, n.y, n.x * s + n.z * c), 0.25 + 0.75 * smooth(-0.10, part.h * 0.55, y))
    };
    shell(m, segs, rings, 2.35, at, |_| tone, MAT_STONE);
}

/// A round skin from its top down to `depth`, the angle from the zenith: `at(angle, turn)` gives point,
/// normal and light, `tone` its colour at each ring.
fn shell(m: &mut Triangles, segs: usize, rings: usize, depth: f32, at: impl Fn(f32, f32) -> (V, V, f32), tone: impl Fn(f32) -> Color, mat: f32) {
    let grid: Vec<_> = (0..=rings)
        .flat_map(|i| (0..segs).map(move |k| (i as f32 / rings as f32 * depth, k as f32 / segs as f32 * TAU)))
        .map(|(phi, th)| at(phi, th))
        .collect();
    for i in 0..rings {
        let paint = tone((i as f32 + 0.5) / rings as f32);
        for k in 0..segs {
            let next = (k + 1) % segs;
            let corners = [i * segs + k, i * segs + next, (i + 1) * segs + next, (i + 1) * segs + k].map(|g| grid[g]);
            let ([p0, p1, p2, p3], [n0, n1, n2, n3], [a0, a1, a2, a3]) = (corners.map(|c| c.0), corners.map(|c| c.1), corners.map(|c| c.2));
            if i > 0 {
                lit_tri(m, [p0, p1, p2], [n0, n1, n2], paint, [a0, a1, a2], mat);
            }
            lit_tri(m, [p0, p2, p3], [n0, n2, n3], paint, [a0, a2, a3], mat);
        }
    }
}

/// Point and radius of a curve through `spine` at `u`, `0..spine.len() - 1`.
fn along(spine: &[(V, f32)], u: f32) -> (V, f32) {
    let last = spine.len() - 1;
    let k = (u as usize).min(last - 1);
    let t = u - k as f32;
    let at = |i: isize| spine[(k as isize + i).clamp(0, last as isize) as usize];
    let ((a, _), (b, rb), (c, rc), (d, _)) = (at(-1), at(0), at(1), at(2));
    let p = (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t) + (b * 3.0 - a - c * 3.0 + d) * (t * t * t)) * 0.5;
    (p, rb + (rc - rb) * t)
}

/// Bark round `spine`, knotty by `knots` of its radius. Returns the last ring's middle, heading and radius.
fn limb(m: &mut Triangles, rng: &mut Rng, spine: &[(V, f32)], sides: usize, steps: usize, knots: f32, tone: Color) -> (V, V, f32) {
    let turns = [rng.range(0.0, TAU), rng.range(0.0, TAU)];
    let total = steps * (spine.len() - 1);
    let mut across = V::new(0.0, 0.0, 0.0);
    let mut rings: Vec<Vec<(V, V)>> = Vec::with_capacity(total + 1);
    let mut end = (spine[0].0, UP, spine[0].1);
    for s in 0..=total {
        let u = s as f32 / steps as f32;
        let (p, r) = along(spine, u);
        let (q, back) = if s == total { (along(spine, u - 0.05).0, -1.0) } else { (along(spine, u + 0.05).0, 1.0) };
        let heading = ((q - p) * back).normalize();
        // Each ring takes over the direction of the last one, so the bark never twists.
        if across.length() < 0.5 {
            across = if heading.y.abs() < 0.9 { UP } else { V::new(1.0, 0.0, 0.0) };
        }
        across = (across - heading * across.dot(heading)).normalize();
        let other = heading.cross(across);
        rings.push((0..sides).map(|k| {
            let a = k as f32 * TAU / sides as f32;
            let out = across * a.cos() + other * a.sin();
            let knot = 1.0 + knots * ((a * 2.0 + turns[0] + u * 1.9).sin() * 0.6 + (a * 3.0 - turns[1] + u * 3.7).sin() * 0.4);
            (p + out * (r * knot), out)
        }).collect());
        end = (p, heading, r);
    }
    for pair in rings.windows(2) {
        for k in 0..sides {
            let next = (k + 1) % sides;
            let [(p0, n0), (p1, n1), (p2, n2), (p3, n3)] = [pair[0][k], pair[0][next], pair[1][next], pair[1][k]];
            let light = [n0, n1, n2, n3].map(|n| 0.72 + 0.28 * n.y);
            lit_quad(m, [p0, p1, p2, p3], [n0, n1, n2, n3], tone, light, MAT_BARK);
        }
    }
    end
}

/// The sawn or broken end of a trunk: a warm heart, one dark ring, pale sapwood and a rim of bark.
fn cut(m: &mut Triangles, (at, heading, r): (V, V, f32), sides: usize, hollow: bool) {
    let across = if heading.y.abs() < 0.9 { UP } else { V::new(1.0, 0.0, 0.0) };
    let across = (across - heading * across.dot(heading)).normalize();
    let other = heading.cross(across);
    let heart = if hollow { rgb(0x2f2318) } else { rgb(0xc79a63) };
    let zones = [(0.0, 0.42, heart), (0.42, 0.50, rgb(0x9c7244)), (0.50, 0.86, rgb(0xd9b581)), (0.86, 1.02, rgb(0x5d452f))];
    for (from, to, tone) in zones {
        for k in 0..sides {
            let ring = |r: f32, k: usize| {
                let a = k as f32 * TAU / sides as f32;
                at + (across * a.cos() + other * a.sin()) * r
            };
            let quad = [ring(r * from, k), ring(r * from, k + 1), ring(r * to, k + 1), ring(r * to, k)];
            lit_quad(m, quad, [heading; 4], tone, [1.0; 4], MAT_PAINT);
        }
    }
}

fn log(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let thick = piece.height * 0.52;
    let half = piece.reach * 0.98;
    let on = |along: f32, across: f32, r: f32| {
        let (x, z) = piece.at(along, across);
        on_ground(x, z) + UP * (r * 0.74)
    };
    let bow = rng.range(-0.16, 0.16);
    let (from, to) = (thick * rng.range(0.98, 1.10), thick * rng.range(0.72, 0.88));
    let (a, b) = (on(-half, 0.0, from), on(half, 0.0, to));
    let middle = on(0.0, bow, thick);
    let middle = V::new(middle.x, middle.y.max((a.y + b.y) * 0.5 - 0.04), middle.z);
    let tone = bark_tone(rng);
    let spine = [(a, from), (middle, thick * 0.97), (b, to)];
    let end = limb(m, rng, &spine, 11, 5, 0.09, tone);
    cut(m, end, 11, false);
    let heading = (along(&spine, 0.05).0 - a).normalize();
    cut(m, (a, heading * -1.0, from), 11, rng.next() < 0.6);
    // Stubs of branches that broke off
    for k in 0..2 + (rng.next() * 2.0) as usize {
        let u = rng.range(0.35, 1.75);
        let (root, r) = along(&spine, u);
        let side = heading.cross(UP) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let out = (UP * rng.range(0.5, 1.0) + side * rng.range(0.2, 0.9) + heading * rng.range(0.1, 0.5)).normalize();
        let long = r + rng.range(0.12, 0.34);
        let stub = [(root + out * (r * 0.5), 0.075), (root + out * long, 0.05)];
        let tip = limb(m, rng, &stub, 6, 2, 0.05, tone);
        cut(m, tip, 6, false);
    }
    let shelf = rng.range(0.3, 1.5);
    for k in 0..3 {
        let (root, r) = along(&spine, shelf + k as f32 * 0.11);
        let side = (V::new(CAMERA_SIDE.0, 0.55, CAMERA_SIDE.1) + heading * rng.range(-0.3, 0.3)).normalize();
        toadstool(m, rng, root + side * (r * 0.96), 0.11);
    }
}

fn stump(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let (r, h) = (piece.reach * 0.46, piece.height);
    let ground = on_ground(piece.x, piece.z);
    let tone = bark_tone(rng);
    let lean = level(rng.range(0.0, TAU)) * 0.05;
    let around = (0..6).map(|k| level(k as f32 * TAU / 6.0) * (r * 1.4)).map(|o| terrain(ground.x + o.x, ground.z + o.z));
    let sunk = ground.y - around.fold(ground.y, f32::min) + 0.12;
    let spine = [
        (ground - UP * sunk, r * 1.34),
        (ground + UP * (h * 0.30) + lean * 0.4, r * 1.06),
        (ground + UP * h + lean, r * 0.98),
    ];
    let (top, _, wide) = limb(m, rng, &spine, 12, 3, 0.07, tone);
    cut(m, (top, (UP + lean * 2.0).normalize(), wide), 12, false);
    let turn = rng.range(0.0, TAU);
    for k in 0..5 {
        let out = level(turn + k as f32 * TAU / 5.0 + rng.range(-0.30, 0.30));
        let long = piece.reach * rng.range(0.80, 1.05);
        let bend = V::new(-out.z, 0.0, out.x) * rng.range(-0.12, 0.12);
        let far = on_ground(ground.x + out.x * long + bend.x, ground.z + out.z * long + bend.z);
        let near = on_ground(ground.x + out.x * r * 1.45, ground.z + out.z * r * 1.45);
        let root = [(ground + out * (r * 0.72) + UP * (h * 0.34), r * 0.30), (near + UP * 0.05, r * 0.24), (far - UP * 0.05, r * 0.08)];
        limb(m, rng, &root, 6, 3, 0.06, tone);
    }
    for _ in 0..3 + (rng.next() * 3.0) as usize {
        let out = level(rng.range(0.0, PI) + CAMERA_SIDE.1.atan2(CAMERA_SIDE.0) - PI * 0.5) * (piece.reach * rng.range(0.55, 0.95));
        let size = rng.range(0.14, 0.24);
        toadstool(m, rng, on_ground(ground.x + out.x, ground.z + out.z), size);
    }
}

/// `size` is its height.
fn toadstool(m: &mut Triangles, rng: &mut Rng, at: V, size: f32) {
    let cap = [rgb(0xd9853c), rgb(0xc8583f), rgb(0xe6d3a4)][(rng.next() * 2.99) as usize];
    let lean = level(rng.range(0.0, TAU)) * (size * 0.18);
    let top = at + UP * (size * 0.74) + lean;
    let stem = size * 0.11;
    for k in 0..5 {
        let [a, b] = [k, k + 1].map(|k| level(k as f32 * TAU / 5.0));
        lit_quad(m, [top + a * stem, top + b * stem, at + b * (stem * 1.3), at + a * (stem * 1.3)], [a, b, b, a], rgb(0xe9dcc0), [0.9, 0.9, 0.6, 0.6], MAT_PAINT);
    }
    let wide = size * rng.range(0.36, 0.48);
    let dome = |phi: f32, th: f32| {
        let dir = level(th) * phi.sin() + UP * phi.cos();
        (top + V::new(dir.x * wide, dir.y * size * 0.30, dir.z * wide), (dir + UP * 0.25).normalize(), 1.0 - 0.25 * phi)
    };
    shell(m, 8, 3, 1.72, dome, |ring| tint(cap, 1.08 - 0.34 * ring), MAT_PAINT);
}

/// A flower on a thin stalk; `size` is the radius of its head.
fn bloom(m: &mut Triangles, rng: &mut Rng, root: V, tall: f32, size: f32, petal: Color) {
    let top = root + UP * tall + level(rng.range(0.0, TAU)) * (tall * rng.range(0.05, 0.28));
    let side = V::new(CAMERA_SIDE.1, 0.0, -CAMERA_SIDE.0) * 0.012;
    lit_tri(m, [root - side, root + side, top], [UP; 3], rgb(0x55743a), [0.5, 0.5, 0.9], MAT_LEAF);
    // The head looks half up, half at the camera.
    let face = V::new(CAMERA_SIDE.0 * 0.55, 0.84, CAMERA_SIDE.1 * 0.55).normalize();
    let across = face.cross(UP).normalize();
    let other = face.cross(across);
    let turn = rng.range(0.0, TAU);
    let point = |a: f32, r: f32| top + (across * a.cos() + other * a.sin()) * (r * size);
    for k in 0..5 {
        let a = turn + k as f32 * TAU / 5.0;
        let petal = tint(petal, rng.range(0.94, 1.06));
        lit_quad(m, [top, point(a - 0.50, 0.80), point(a, 1.06), point(a + 0.50, 0.80)], [face; 4], petal, [0.85, 1.0, 1.0, 1.0], MAT_PAINT);
    }
    let heart = top + face * (size * 0.12);
    let rim = [0.0, 1.0, 2.0, 3.0].map(|k: f32| heart + (across * (k * PI * 0.5).cos() + other * (k * PI * 0.5).sin()) * (size * 0.26));
    lit_quad(m, rim, [face; 4], rgb(0xe8c455), [1.0; 4], MAT_PAINT);
}

fn petal_tone(rng: &mut Rng) -> Color {
    [rgb(0xf3efe0), rgb(0xf0dc8c), rgb(0xc9b6e2), rgb(0xeec0c4)][(rng.next() * 3.99) as usize]
}

fn ferns(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let ground = on_ground(piece.x, piece.z);
    let deep = rgb(0x24452b).lerp(rgb(0x2f4f2a), rng.next());
    let pale = rgb(0x4c6d33).lerp(rgb(0x657c39), rng.next());
    let fronds = 11 + (piece.reach * 5.0) as usize;
    let turn = rng.range(0.0, TAU);
    for k in 0..fronds {
        let a = turn + k as f32 * GOLDEN + rng.range(-0.2, 0.2);
        let out = level(a);
        // The outer ones hang low, those in the middle stand up.
        let inner = k as f32 / fronds as f32;
        let long = piece.reach * (1.12 - 0.42 * inner) * rng.range(0.88, 1.10);
        let rise = piece.height * (0.95 + 0.42 * inner) * rng.range(0.90, 1.08);
        let root = ground + out * 0.05 - UP * 0.03;
        frond(m, root, out, long, rise, (deep, pale));
    }
    let petal = petal_tone(rng);
    for _ in 0..2 + (rng.next() * 4.0) as usize {
        let out = level(rng.range(0.0, TAU)) * (piece.reach * rng.range(0.25, 0.95));
        let root = on_ground(ground.x + out.x, ground.z + out.z);
        let (tall, size) = (piece.height * rng.range(0.70, 1.0), rng.range(0.045, 0.070));
        bloom(m, rng, root, tall, size, petal);
    }
}

/// One feathered leaf that arches from `root` over `long` metres.
fn frond(m: &mut Triangles, root: V, out: V, long: f32, rise: f32, (deep, pale): (Color, Color)) {
    const PAIRS: usize = 9;
    let side = V::new(-out.z, 0.0, out.x);
    let rib = |t: f32| {
        let inv = 1.0 - t;
        root + (UP * (rise * 1.45) + out * (long * 0.34)) * (2.0 * inv * t) + (out * long + UP * (rise * 0.30)) * (t * t)
    };
    for k in 0..PAIRS {
        let t = 0.14 + 0.80 * k as f32 / (PAIRS - 1) as f32;
        let (near, far) = (rib(t - 0.055), rib(t + 0.055));
        let forward = (far - near).normalize();
        let wide = long * 0.30 * (PI * (0.14 + 0.80 * t)).sin();
        let tone = deep.lerp(pale, smooth(0.05, 0.95, t));
        for hand in [-1.0_f32, 1.0] {
            let tip = rib(t) + side * (wide * hand) + forward * (wide * 0.42) - UP * (wide * 0.22);
            let n = (UP * 0.80 + side * (0.40 * hand) + out * 0.15).normalize();
            lit_tri(m, [near, far, tip], [n; 3], tone, [0.45 + 0.4 * t, 0.45 + 0.4 * t, 0.75 + 0.25 * t], MAT_LEAF);
        }
    }
    let tip = rib(1.0);
    let (a, b) = (rib(0.93) - side * (long * 0.02), rib(0.93) + side * (long * 0.02));
    lit_tri(m, [a, b, tip], [UP; 3], pale, [0.9; 3], MAT_LEAF);
}

fn thicket(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let tone = rgb(0x2f5230).lerp(rgb(0x456033), rng.next());
    let leaf = rng.range(0.21, 0.27);
    let petal = petal_tone(rng);
    let blossoms = rng.next() < 0.45;
    for part in piece.parts() {
        let up = part.h * 0.60;
        let middle = on_ground(part.x, part.z) + UP * (part.h - up);
        let tone = tint(tone, rng.range(0.90, 1.10));
        foliage(m, rng, middle, V::new(part.r, up, part.r), leaf, tone);
        if blossoms {
            for _ in 0..4 {
                let dir = (level(rng.range(0.0, TAU)) + UP * rng.range(0.35, 1.4)).normalize();
                let at = middle + V::new(dir.x * part.r, dir.y * up, dir.z * part.r) * 1.04;
                let size = rng.range(0.04, 0.06);
                bloom(m, rng, at, 0.05, size, petal);
            }
        }
    }
}

/// Leaves over a dark core, like shingles and each a little askew. They catch the sun in tufts, not one by one.
fn foliage(m: &mut Triangles, rng: &mut Rng, middle: V, size: V, leaf: f32, tone: Color) {
    let scaled = |dir: V, by: f32| middle + V::new(dir.x * size.x, dir.y * size.y, dir.z * size.z) * by;
    let bumps = [rng.range(0.0, TAU), rng.range(0.0, TAU)];
    let tuft = |dir: V| {
        let (th, up) = (dir.z.atan2(dir.x), dir.y);
        (th * 3.0 + bumps[0] + up * 4.0).sin() * 0.6 + (th * 5.0 - bumps[1] - up * 7.0).sin() * 0.4
    };
    let core = |phi: f32, th: f32| {
        let dir = level(th) * phi.sin() + UP * phi.cos();
        (scaled(dir, 0.92 + 0.07 * tuft(dir)), dir, 0.75 - 0.45 * phi / 2.65)
    };
    let shade = tint(tone, 0.78);
    shell(m, 10, 6, 2.65, core, |_| shade, MAT_LEAF);
    let sunny = tone.lerp(rgb(0x7f9446), 0.60);
    let count = 30 + (size.x * (size.y + size.x) * 5.2 / (leaf * leaf)) as usize;
    for k in 0..count {
        let up = 1.0 - (k as f32 + 0.5) / count as f32 * 1.40;
        let dir = level(k as f32 * GOLDEN + rng.range(-0.25, 0.25)) * (1.0 - up * up).max(0.0).sqrt() + UP * up;
        let down = (dir * dir.y - UP + level(rng.range(0.0, TAU)) * 0.35).normalize();
        let along = (down + dir.cross(down) * rng.range(-0.8, 0.8) + dir * rng.range(0.15, 0.55)).normalize();
        let across = dir.cross(along).normalize() * (leaf * rng.range(0.24, 0.32));
        let long = leaf * rng.range(0.85, 1.30);
        let root = scaled(dir, 0.95 + 0.07 * tuft(dir) + rng.range(-0.02, 0.03)) - along * (long * 0.35);
        let (middle, tip) = (root + along * (long * 0.48) + dir * (leaf * 0.08), root + along * long);
        let lit = smooth(-0.45, 1.15, dir.dot(sun_dir()) + 0.42 * tuft(dir) + rng.range(-0.10, 0.10));
        let paint = tint(tone, 0.82).lerp(sunny, lit);
        let light = [0.62, 0.95, 1.0];
        lit_tri(m, [root, middle - across, tip], [dir; 3], paint, light, MAT_LEAF);
        lit_tri(m, [root, tip, middle + across], [dir; 3], tint(paint, 0.95), [light[0], light[2], light[1]], MAT_LEAF);
    }
}

fn ruin(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    const COURSE: f32 = 0.33;
    let [corner, long, short] = piece.arms();
    let tone = rgb(0xc6bd9e).lerp(rgb(0xb0ad98), rng.next());
    for (end, first) in [(long, true), (short, false)] {
        let (du, dv) = (end.0 - corner.0, end.1 - corner.1);
        let len = du.hypot(dv);
        let (du, dv) = (du / len, dv / len);
        let yaw = piece.yaw + dv.atan2(du);
        let mut course = 0;
        while (course as f32 + 0.35) * COURSE < piece.height {
            // The two arms take turns at reaching round the corner.
            let mut u = if first == (course % 2 == 0) { -0.26 } else { 0.30 };
            while u < len {
                let half = rng.range(0.24, 0.42);
                let middle = u + half;
                u += half * 2.0 + 0.02;
                if (course as f32 + 0.45) * COURSE > piece.wall_height(middle / len) * rng.range(0.86, 1.14) && course > 0 {
                    break;
                }
                let (x, z) = piece.at(corner.0 + du * middle, corner.1 + dv * middle);
                let sunk = if course == 0 { 0.24 } else { 0.02 };
                let foot = on_ground(x, z) + UP * (course as f32 * COURSE - sunk);
                let depth = rng.range(0.24, 0.31) * (1.0 - 0.05 * course as f32);
                emit_block(m, foot, COURSE + sunk + rng.range(-0.04, 0.04), half, depth, yaw + rng.range(-0.07, 0.07), tint(tone, rng.range(0.88, 1.12)));
            }
            course += 1;
        }
    }
    // Blocks that fell off lie inside the corner and before the wall.
    for _ in 0..3 + (rng.next() * 3.0) as usize {
        let away = level(rng.range(0.0, TAU)) * (piece.reach * rng.range(0.25, 0.85));
        let (x, z) = (piece.x + away.x, piece.z + away.z);
        let foot = on_ground(x, z) - UP * rng.range(0.06, 0.14);
        emit_block(m, foot, rng.range(0.24, 0.36), rng.range(0.16, 0.30), rng.range(0.14, 0.22), rng.range(0.0, TAU), tint(tone, rng.range(0.84, 1.04)));
    }
}

/// A grass-like blade: `wide` at its middle, bending over by `droop`.
fn blade(m: &mut Triangles, root: V, tall: f32, lean: V, wide: f32, (deep, pale): (Color, Color)) {
    let across = V::new(CAMERA_SIDE.1, 0.0, -CAMERA_SIDE.0) * (wide * 0.5);
    let at = |t: f32| root + UP * (tall * t * (1.0 - 0.12 * t)) + lean * (tall * t * t);
    let (a, b, tip) = (at(0.34), at(0.72), at(1.0));
    let n = (UP * 0.7 + V::new(CAMERA_SIDE.0, 0.0, CAMERA_SIDE.1) * 0.7).normalize();
    lit_quad(m, [root - across * 0.6, root + across * 0.6, a + across, a - across], [n; 4], deep, [0.4, 0.4, 0.7, 0.7], MAT_LEAF);
    lit_quad(m, [a - across, a + across, b + across * 0.8, b - across * 0.8], [n; 4], deep.lerp(pale, 0.5), [0.7, 0.7, 0.9, 0.9], MAT_LEAF);
    lit_tri(m, [b - across * 0.8, b + across * 0.8, tip], [n; 3], pale, [0.9, 0.9, 1.0], MAT_LEAF);
}

fn reeds(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let tones = (rgb(0x47682f), rgb(0x9bab58));
    let shallows = terrain(piece.x, piece.z) + 0.30;
    for k in 0..20 + (piece.reach * 18.0) as usize {
        let out = level(k as f32 * GOLDEN) * (piece.reach * rng.next().sqrt());
        let root = on_ground(piece.x + out.x, piece.z + out.z) - UP * 0.05;
        // They keep their feet wet and never climb the bank.
        if root.y > shallows {
            continue;
        }
        let lean = level(rng.range(0.0, TAU)) * rng.range(0.05, 0.32) + out * 0.12;
        blade(m, root, piece.height * rng.range(0.62, 1.05), lean, rng.range(0.030, 0.048), tones);
    }
    for _ in 0..3 + (rng.next() * 4.0) as usize {
        let out = level(rng.range(0.0, TAU)) * (piece.reach * 0.7 * rng.next());
        let root = on_ground(piece.x + out.x, piece.z + out.z) - UP * 0.05;
        if root.y > shallows {
            continue;
        }
        let top = root + UP * (piece.height * rng.range(0.90, 1.08)) + level(rng.range(0.0, TAU)) * 0.10;
        let point = |t: f32| root.lerp(top, t);
        let stalk = [(root, 0.012), (top, 0.007)];
        limb(m, rng, &stalk, 4, 1, 0.0, rgb(0x7d8a48));
        let (low, high) = (point(0.74), point(0.93));
        let spindle = |phi: f32, th: f32| {
            let dir = level(th) * phi.sin() + UP * phi.cos();
            let middle = low.lerp(high, 0.5 + 0.5 * phi.cos());
            (middle + level(th) * (0.030 * phi.sin().max(0.0).powf(0.45)), dir, 1.0)
        };
        shell(m, 6, 5, PI, spindle, |_| rgb(0x7a4a2a), MAT_PAINT);
    }
}

fn tree(m: &mut Triangles, rng: &mut Rng, piece: &VergePiece) {
    let ground = on_ground(piece.x, piece.z);
    let tone = tint(rgb(0x8b7355).lerp(rgb(0x7a6449), rng.next()), 1.04);
    let h = piece.height * 0.92; // its leaves reach a little above the last bough
    // The trunk swings to and fro in the plane of the picture, where one can see it.
    let right = V::new(CAMERA_SIDE.1, 0.0, -CAMERA_SIDE.0);
    let depth = V::new(CAMERA_SIDE.0, 0.0, CAMERA_SIDE.1);
    let hand = if rng.next() < 0.5 { 1.0 } else { -1.0 };
    let sway = |rng: &mut Rng, by: f32| right * (hand * by) + depth * rng.range(-0.08, 0.08);
    let trunk = [
        (ground - UP * 0.20, 0.40),
        (ground + UP * (h * 0.13) + sway(rng, 0.10), 0.275),
        (ground + UP * (h * 0.29) + sway(rng, -0.12), 0.225),
        (ground + UP * (h * 0.43) + sway(rng, 0.10), 0.200),
        (ground + UP * (h * 0.56) + sway(rng, 0.34), 0.150),
    ];
    limb(m, rng, &trunk, 10, 4, 0.13, tone);
    let turn = rng.range(0.0, TAU);
    for k in 0..6 {
        let out = level(turn + k as f32 * TAU / 6.0 + rng.range(-0.35, 0.35));
        let long = piece.reach * rng.range(0.70, 1.02);
        let swing = V::new(-out.z, 0.0, out.x) * rng.range(-0.22, 0.22);
        let near = on_ground(ground.x + out.x * long * 0.52 + swing.x, ground.z + out.z * long * 0.52 + swing.z);
        let far = on_ground(ground.x + out.x * long, ground.z + out.z * long);
        let root = [(ground + out * 0.14 + UP * 0.34, 0.15), (near + UP * 0.05, 0.105), (far - UP * 0.06, 0.03)];
        limb(m, rng, &root, 7, 4, 0.10, tone);
    }
    let leaves = rgb(0x31522d).lerp(rgb(0x435f31), rng.next());
    // Boughs: where on the trunk, which way, how far out and how much higher they end
    let boughs = [(3.95, 1.0, 1.35, 0.34), (3.55, -1.0, 1.20, 0.36), (4.0, 0.15, 0.55, 0.42), (2.6, -0.75, 0.70, 0.16)];
    for (k, (from, way, out, rise)) in boughs.into_iter().enumerate() {
        let (root, r) = along(&trunk, from);
        let heading = right * (hand * way) + depth * rng.range(-0.45, 0.45);
        let out = out * rng.range(0.85, 1.12);
        let end = root + heading * out + UP * (h * rise * rng.range(0.85, 1.1));
        let elbow = root.lerp(end, 0.45) + UP * (h * 0.045) + heading * (out * 0.10);
        let bough = [(root, r * 0.72), (elbow, r * 0.52), (end, 0.035)];
        limb(m, rng, &bough, 7, 4, 0.10, tone);
        if k == 3 {
            continue; // the lowest one is dead
        }
        for (at, wide) in [(1.0, 0.62), (0.74, 0.42)] {
            let (on, _) = along(&bough, at * 2.0);
            let aside = depth * rng.range(-0.30, 0.30) + right * rng.range(-0.16, 0.16);
            let twig = on + aside + UP * rng.range(0.06, 0.18);
            limb(m, rng, &[(on - UP * 0.01, 0.034), (twig, 0.014)], 5, 1, 0.0, tone);
            let (wide, tone) = (wide * rng.range(0.88, 1.12), tint(leaves, rng.range(0.92, 1.08)));
            spray(m, rng, twig, wide, tone);
        }
    }
}

/// A flat tuft of narrow leaves round the end of a twig: three layers, the upper ones smaller and lighter.
fn spray(m: &mut Triangles, rng: &mut Rng, middle: V, wide: f32, tone: Color) {
    let pale = tone.lerp(rgb(0x84974a), 0.55);
    for (layer, (share, lift, count)) in [(1.0, 0.0, 30), (0.74, 0.08, 24), (0.44, 0.15, 14)].into_iter().enumerate() {
        let paint = tint(tone, 0.70).lerp(pale, layer as f32 * 0.42);
        for k in 0..count {
            let out = level(k as f32 * GOLDEN + layer as f32 + rng.range(-0.3, 0.3));
            let long = wide * share * rng.range(0.34, 0.56);
            let root = middle + UP * (lift + rng.range(-0.03, 0.05)) + out * (wide * share * rng.next().sqrt() * 0.62);
            let tip = root + out * long + UP * (long * rng.range(-0.45, 0.25));
            let side = V::new(-out.z, 0.0, out.x) * (long * rng.range(0.15, 0.22));
            let waist = root.lerp(tip, 0.50) + UP * (0.06 * long);
            let n = (UP * 0.9 + out * 0.4).normalize();
            let paint = tint(paint, rng.range(0.90, 1.10));
            lit_tri(m, [root, waist - side, tip], [n; 3], paint, [0.6, 0.9, 1.0], MAT_LEAF);
            lit_tri(m, [root, tip, waist + side], [n; 3], tint(paint, 0.93), [0.6, 1.0, 0.9], MAT_LEAF);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_spec::{verges::KINDS, world_spec, SIGHT_RISE};

    #[test]
    fn every_piece_stands_on_the_ground_it_was_given() {
        for kind in KINDS {
            let grown = world_spec().verges.iter().filter(|p| p.kind == kind).take(12);
            for piece in grown {
                let mut m = Triangles::default();
                emit(&mut m, piece);
                let count = m.len() / 3;
                assert!((30..2600).contains(&count), "{kind:?} has {count} triangles");
                let ground = terrain(piece.x, piece.z);
                let (mut low, mut high, mut out) = (f32::INFINITY, f32::NEG_INFINITY, 0.0_f32);
                for (p, n) in m.points().iter().zip(m.normals()) {
                    assert!((n.length() - 1.0).abs() < 0.01, "{piece:?}: normal {n:?}");
                    low = low.min(p.y - terrain(p.x, p.z));
                    high = high.max(p.y - ground.max(terrain(p.x, p.z)));
                    out = out.max((p.x - piece.x).hypot(p.z - piece.z));
                }
                assert!(low < 0.0, "{piece:?} floats {low:.2} m above the ground");
                assert!(high < piece.height * 1.12 + 0.35, "{piece:?} is {high:.2} m high");
                let spreads = match kind {
                    VergeKind::Tree => 1.4,
                    VergeKind::Reeds => 0.45,
                    _ => 0.25,
                };
                assert!(out < piece.reach * 1.35 + spreads, "{piece:?} is {out:.2} m wide");
            }
        }
    }

    /// Follows the camera's sight lines from the buried corners of every piece until they come out of the ground.
    #[test]
    fn roots_stay_out_of_sight() {
        let covered = |p: &V| {
            (1..=25).map(|step| step as f32 * 0.2).any(|away| {
                terrain(p.x + CAMERA_SIDE.0 * away, p.z + CAMERA_SIDE.1 * away) <= p.y + away * SIGHT_RISE
            })
        };
        for piece in world_spec().verges.iter().filter(|p| p.kind != VergeKind::Reeds) {
            let mut m = Triangles::default();
            emit(&mut m, piece);
            let within = |p: &&V| (p.x - piece.x).hypot(p.z - piece.z) < piece.reach;
            let buried = m.points().iter().step_by(7).filter(within).filter(|p| p.y < terrain(p.x, p.z) - 0.02);
            for p in buried {
                assert!(covered(p), "{piece:?}: one sees under it at {p:?}");
            }
        }
    }

    /// Follows the camera's sight lines from the corners of every piece down to the lanes behind it.
    #[test]
    fn nothing_beside_a_lane_hides_hero() {
        let ws = world_spec();
        let hides = |p: &V| {
            (1..18).map(|step| step as f32 * 0.5).any(|back| {
                let (x, z) = (p.x - CAMERA_SIDE.0 * back, p.z - CAMERA_SIDE.1 * back);
                let on_lane = ws.route_render_clearance(x, z) < -0.55 && ws.water_at(x, z).is_none();
                // The upper half of Hero, where his eyes are
                on_lane && (0.36..0.72).contains(&(p.y - back * SIGHT_RISE - terrain(x, z)))
            })
        };
        for piece in &ws.verges {
            let mut m = Triangles::default();
            emit(&mut m, piece);
            let corners: Vec<&V> = m.points().iter().step_by(17).collect();
            let hidden = corners.iter().filter(|p| hides(p)).count();
            assert!(hidden * 30 <= corners.len(), "{piece:?} hides Hero with {hidden} of {} corners", corners.len());
        }
    }
}
