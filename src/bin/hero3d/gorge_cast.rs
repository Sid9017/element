//! The creatures and guards of chapter 2 in plain shapes until their models arrive. Each shows what it is about to do, and
//! when it can be beaten: `gorge_foes` decides, this file only draws.
use super::{
    flat,
    garden::rgb,
    gorge::{at, blend, disc, sheet, sign, up},
    gorge_cairns::{self as cairns, CAIRNS, FENCE, FLAT, RADII},
    gorge_foes::{self as foes, Big, Frog, Shell, Turtle, CAGES, DAZED, FIRST, PILLARS, RACE, SECOND},
    gorge_scene::is_frog_modelled,
    gorge_trail::{self as trail, GATES, MOUTHS, SLOPES, SWEEPERS},
    gorge_works as works,
    gorge_world::{level, Greybox},
    sim::Form,
    world_spec::smooth,
    wpe::{in_lee, Gusts},
    world_spec_ch2::{project, P},
};
use raylib_sys::Vector3 as V;
use std::f32::consts::TAU;

const BAMBOO: u32 = 0xC9A55A;
const WHITE: u32 = 0xFFFFFF;
/// Marks on the ground lie over the slabs, some of which are drawn a little higher than others.
const MARK: f32 = 0.06;

fn turned((x, z): (f32, f32), ahead: f32, aside: f32, h: f32) -> V {
    V::new(x * ahead - z * aside, h, z * ahead + x * aside)
}

fn ring(n: usize, r: f32, turn: f32) -> impl Iterator<Item = V> {
    (0..n).map(move |k| {
        let (s, c) = (k as f32 * TAU / n as f32 + turn).sin_cos();
        V::new(c * r, 0.0, s * r)
    })
}

/// Circling over whoever is dazed. They grow scarce as he comes round: `left` runs from 1 to 0.
fn stars(over: V, r: f32, time: f32, left: f32) {
    let n = (6.0 * left).ceil().clamp(1.0, 6.0) as usize;
    ring(n, r, time * 4.0).for_each(|q| flat::ball(over + q, 0.10, rgb(0xFFD766)));
}

/// Dust kicked up behind somebody.
fn dust(foot: V, face: (f32, f32), time: f32, size: f32) {
    for n in 0..5 {
        let u = (time * 2.6 + n as f32 * 0.2).fract();
        let q = turned(face, -(0.5 + 1.1 * u) * size, (n as f32 - 2.0) * 0.22 * size, 0.10 + 0.45 * u * size);
        flat::ball(foot + q, 0.16 * size * (1.2 - u), rgb(0xE9E2CF).alpha(0.8 * (1.0 - u)));
    }
}

/// White streaks beside somebody who runs.
fn streaks(middle: V, face: (f32, f32), wide: f32) {
    for side in [-1.0, -0.4, 0.4, 1.0] {
        let q = middle + turned(face, -0.9 * wide, side * wide, 0.0);
        flat::peg(q, q + turned(face, -1.3 * wide, 0.0, 0.0), 0.05, 0.0, 4, rgb(WHITE).alpha(0.85));
    }
}

/// Everybody, and what they throw. `seen` says what is near enough to be drawn.
pub fn draw(world: &Greybox, seen: &impl Fn(P) -> bool, painted: bool) {
    let (all, time, here) = (&world.foes, world.time, world.here());
    for (k, t) in all.turtles.iter().enumerate().filter(|(_, t)| seen(t.at)) {
        turtle(t, time + k as f32, level(t.at, here) < 1.6 && (t.at.2 - here.2).abs() < 1.0, painted);
    }
    for (k, f) in all.frogs.iter().enumerate().filter(|(k, f)| all.is_there(*k) && seen(f.at)) {
        frog(f, k == SECOND && all.summit.beat >= 1, if k >= FIRST { 1.25 } else { 1.0 }, time + k as f32, painted && is_frog_modelled(world, k));
    }
    if seen(foes::COURT) {
        court(world, painted);
    }
    if seen(foes::SAIL) {
        summit_sail(world);
    }
    for (k, g) in foes::guides(all.has_won_summit()).into_iter().enumerate().filter(|(_, g)| !painted && seen(*g)) {
        let (x, y) = foes::sway(k, time);
        crown(at(g) + V::new(x, y, 0.0), world.guides[k], time + k as f32);
    }
    for (k, &(n, p)) in CAGES.iter().enumerate().filter(|(_, c)| seen(c.1)) {
        if all.cages[k] && !painted {
            cage(at(p), n == 2);
        }
    }
    for (k, (c, &(p, way))) in world.cairns.all.iter().zip(&CAIRNS).enumerate().filter(|(_, (_, c))| seen(c.0)) {
        if c.grown > 0.0 {
            heap(p, c.grown, k as f32);
        }
        // Old scrapes in the ground tell which way the stones ran.
        let of_use = k != cairns::ABOVE_FENCE || world.cairns.is_fenced();
        for n in 1..if of_use { 7 } else { 1 } {
            let (x, z) = (p.0 + way.0 * (0.5 + 0.6 * n as f32), p.1 + way.1 * (0.5 + 0.6 * n as f32));
            if let Some(y) = foes::road(x, z, p.2 - if k == cairns::ABOVE_FENCE { 0.21 * n as f32 } else { 0.0 }) {
                disc(V::new(x, y + MARK, z), 0.24 - 0.02 * n as f32, 0.01, rgb(0x4A5148).alpha(0.40 - 0.04 * n as f32));
            }
        }
        for r in &c.rocks {
            pebble(r);
        }
    }
    draw_trail(world, seen, painted);
    if seen(FENCE.0) && !painted {
        fence(world);
    }
    for s in &all.spits {
        let p = at(s.at);
        flat::ball(p, 0.26, rgb(0x57C4D8));
        let back = V::new(s.v.0, s.v.2, s.v.1) * 0.07;
        (1..4).for_each(|n| flat::ball(p - back * n as f32, 0.22 - 0.05 * n as f32, rgb(0xBDF3F2).alpha(0.8)));
    }
    for k in 0..works::JELLIES.len() {
        if world.works.gone[k] > 0.0 {
            continue;
        }
        // Where it will burst shows before it does.
        if let Some(b) = foes::bubble(k, all.time).filter(|b| seen(*b)) {
            flat::ball(at(b), 0.24, rgb(0xBDF3F2).alpha(0.85));
            let (floor, _) = super::world_spec_ch2::gorge().support_below(b.0, b.1, b.2, 0);
            if b.2 - floor < 8.0 {
                disc(V::new(b.0, floor + 0.03, b.1), 0.34, 0.01, rgb(0x22302C).alpha(0.30));
            }
        }
    }
    for &(p, t, kind) in all.bursts.iter().filter(|b| seen(b.0)) {
        burst(at(p), t, kind);
    }
}

fn turtle(t: &Shell, time: f32, near: bool, painted: bool) {
    let foot = at(t.at);
    let shell = |c: V, tall: f32, turn: f32| {
        if painted {
            return;
        }
        flat::egg(c, 0.55, tall, rgb(0x55743F));
        // Bright scutes, so that one sees it turn
        ring(6, 0.36, turn).for_each(|q| flat::ball(c + q + up(tall * 0.62), 0.12, rgb(0x8FAE58)));
        flat::ball(c + up(tall * 0.86), 0.14, rgb(0x8FAE58));
    };
    match t.mode {
        Turtle::Lies(s) => {
            // Belly up; shortly before it gets up it rocks.
            let rock = if s > 4.5 { 0.16 * (time * 26.0).sin() } else { 0.04 * (time * 5.0).sin() };
            if !painted {
                flat::egg(foot + up(0.26), 0.55, 0.26, rgb(0x55743F));
                flat::egg(foot + V::new(rock, 0.40, 0.0), 0.44, 0.16, rgb(0xE8D9A0));
            }
            for (n, q) in ring(4, 0.34, TAU / 8.0).enumerate().filter(|_| !painted) {
                let kick = 0.10 * (time * 9.0 + n as f32 * 1.7).sin();
                flat::peg(foot + q + up(0.42), foot + q * 1.35 + V::new(kick, 0.72, kick), 0.08, 0.06, 6, rgb(0x7B8F56));
            }
            stars(foot + up(1.0), 0.35, time, 1.0 - s / 6.5);
            if near {
                sign(foot, time, None);
            }
        }
        Turtle::Slides => {
            shell(foot + up(0.30), 0.34, time * 16.0);
            let d = t.v.0.hypot(t.v.1).max(1e-3);
            streaks(foot + up(0.3), (t.v.0 / d, t.v.1 / d), 0.55);
        }
        mode => {
            let (low, shake) = match mode {
                Turtle::Paws(_) => (0.12, 0.05 * (time * 45.0).sin()),
                Turtle::Rests(_) => (0.08, 0.0),
                _ => (0.0, 0.0),
            };
            let pace = match mode {
                Turtle::Walks => 7.0,
                Turtle::Charges(_) | Turtle::Paws(_) => 26.0,
                _ => 0.0,
            };
            let turn = t.face.1.atan2(t.face.0);
            shell(foot + turned(t.face, 0.0, shake, 0.34 - low * 0.4), 0.44, turn);
            for (n, (ahead, aside)) in [(0.34, 0.36), (0.34, -0.36), (-0.34, 0.36), (-0.34, -0.36)].into_iter().enumerate().filter(|_| !painted) {
                let step = 0.12 * (time * pace + if n % 3 == 0 { 0.0 } else { TAU * 0.5 }).sin();
                flat::ball(foot + turned(t.face, ahead + step, aside, 0.10), 0.13, rgb(0x7B8F56));
            }
            // Head down before it charges
            let head = foot + turned(t.face, 0.60, shake, 0.42 - low * 1.6);
            if !painted {
                flat::ball(head, 0.20, rgb(0x93A766));
            }
            [-0.10, 0.10].into_iter().filter(|_| !painted).for_each(|s| flat::ball(head + turned(t.face, 0.13, s, 0.09), 0.055, rgb(0x20261C)));
            match mode {
                Turtle::Paws(s) => {
                    dust(foot, t.face, time, 0.8);
                    flat::ball(foot + up(1.05 + 0.2 * s), 0.10 + 0.12 * s, rgb(0xD9553F));
                }
                Turtle::Charges(_) => streaks(foot + up(0.35), t.face, 0.5),
                Turtle::Rests(_) => (0..2).for_each(|n| {
                    let u = (time * 1.4 + n as f32 * 0.5).fract();
                    flat::ball(head + turned(t.face, 0.2 + 0.3 * u, 0.0, 0.1 + 0.4 * u), 0.10 * (1.2 - u), rgb(WHITE).alpha(1.0 - u));
                }),
                _ => {}
            }
        }
    }
}

/// Of one that is `modelled` only its breath is drawn.
fn frog(f: &Frog, on_its_back: bool, size: f32, time: f32, modelled: bool) {
    let foot = at(f.at);
    if on_its_back {
        flat::egg(foot + up(0.34 * size), 0.72 * size, 0.36 * size, rgb(0xDDE6A8));
        for (n, q) in ring(4, 0.55 * size, TAU / 8.0).enumerate() {
            let kick = 0.12 * (time * 8.0 + n as f32).sin();
            flat::peg(foot + q + up(0.4), foot + q * 1.25 + V::new(kick, 0.85, 0.0), 0.10, 0.07, 6, rgb(0x7FB04A));
        }
        return stars(foot + up(1.25), 0.45, time, 1.0);
    }
    let puff = f.puff();
    let lies = f.flat > 0.0;
    // Flat it fills up again little by little.
    let full = if lies { 0.28 + 0.72 * smooth(1.2, 0.0, f.flat) } else { 1.0 + 0.04 * (time * 3.0).sin() };
    let (wide, tall) = (size * (0.62 + 0.26 * puff + 0.28 * (1.0 - full).max(0.0)), size * (0.44 + 0.22 * puff) * full);
    if !modelled {
        flat::egg(foot + up(tall), wide, tall, blend(0x7FB04A, 0xB7D977, puff));
    }
    for side in if modelled { &[][..] } else { &[-1.0, 1.0] } {
        let eye = foot + turned(f.face, 0.30 * size, side * 0.28 * size, tall * 1.85);
        flat::ball(eye, 0.15 * size, rgb(0x9CC860));
        flat::ball(eye + turned(f.face, 0.10, 0.0, 0.04), 0.08 * size, rgb(0x20261C));
        // Cheeks
        flat::ball(foot + turned(f.face, 0.42 * wide, side * 0.72 * wide, tall * 0.8), (0.12 + 0.30 * puff) * size * full, rgb(0xE9EFC0));
    }
    let mouth = foot + turned(f.face, wide * 0.95, 0.0, tall * 0.95);
    if f.blows() {
        if !modelled {
            flat::ball(mouth, 0.16 * size, rgb(0x5A2E2A));
        }
        for n in 0..14 {
            let u = (time * 1.5 + n as f32 / 14.0).fract();
            let aside = ((n * 5 % 9) as f32 / 4.0 - 1.0) * (0.3 + 0.12 * 6.5 * u);
            let p = mouth + turned(f.face, 6.2 * u, aside, 0.10 * (n % 4) as f32);
            flat::peg(p, p + turned(f.face, 0.75, 0.0, 0.0), 0.0, 0.055, 4, rgb(WHITE).alpha(0.95 - 0.6 * u));
        }
    } else if puff > 0.02 {
        // It draws breath.
        for n in 0..6 {
            let u = 1.0 - (time * 2.2 + n as f32 / 6.0).fract();
            flat::ball(mouth + turned(f.face, 1.6 * u, 0.5 * u * (n as f32 - 2.5) / 2.5, 0.0), 0.05, rgb(WHITE).alpha(0.9));
        }
    }
}

/// The bamboo guard with whatever shells he still wears, the brittle pillars round him and the race across his court.
fn court(world: &Greybox, painted: bool) {
    let (g, time, here) = (&world.foes.guard, world.time, world.here());
    for (k, &p) in PILLARS.iter().enumerate().filter(|_| !painted) {
        for (n, q) in ring(4, 0.20, k as f32).enumerate() {
            let high = if g.pillars[k] { 2.7 + 0.2 * (n % 3) as f32 } else { 0.25 + 0.12 * (n % 3) as f32 };
            flat::peg(at(p) + q, at(p) + q + up(high), 0.15, 0.14, 8, rgb(if n % 2 == 0 { 0xD8B968 } else { BAMBOO }));
        }
    }
    let (a, b) = (at(RACE[0]), at(RACE[1]));
    let along = (b - a).normalize();
    let side = V::new(-along.z, 0.0, along.x) * 0.55;
    let runs = world.foes.runs();
    let lift = up(0.05);
    if !painted {
        sheet([a - side + lift, a + side + lift, b + side + lift, b - side + lift], if runs { rgb(0x3FB4D6) } else { rgb(0x8B8F80) });
    }
    for n in 0..if runs && !painted { 14 } else { 0 } {
        let u = (time * 0.9 + n as f32 / 14.0).fract();
        flat::ball(a + (b - a) * u + side * (0.8 * (n as f32 * 1.7).sin()) + up(0.08), 0.13, rgb(0xEEFBFF));
    }
    if g.beat == 2 && level(RACE[0], here) < 5.0 && world.under_way.is_none() {
        sign(a, time, Some(Form::Water));
    }
    let (mut foot, mut turn, mut sunk) = (at(g.at), g.face.1.atan2(g.face.0), 0.0);
    let mut shake = 0.0;
    match g.mode {
        Big::Beaten(s) if s > 1.6 => return,
        Big::Beaten(s) => {
            foot = if painted { super::gorge_herd::rolls_off(world, s) } else { foot + turned(g.face, 3.4 * s, 0.0, 0.0) };
            turn += 9.0 * s;
            sunk = 1.6 * smooth(0.9, 1.6, s);
            (0..9).for_each(|n| flat::ball(foot + turned(g.face, 0.0, 1.2 * (n as f32 * 1.9).sin(), 0.2 + 0.8 * (time * 7.0 + n as f32).sin().abs()), 0.2, rgb(0xEEFBFF)));
        }
        Big::Paws(_) => shake = 0.07 * (time * 48.0).sin(),
        _ => {}
    }
    let dazed = matches!(g.mode, Big::Dazed(_));
    let squat = match g.mode {
        Big::Sleeps => 0.80 + 0.03 * (time * 1.6).sin(),
        Big::Dazed(_) => 0.78,
        _ => 1.0,
    };
    let c = foot + turned(g.face, 0.0, shake, 0.72 * squat - sunk);
    if !painted {
        flat::egg(c, 0.86, 0.74 * squat, rgb(0x7A3F33));
    }
    // One coat of bamboo inside the other; each that comes off falls outwards.
    for (k, (r, high, color)) in [(1.22, 0.78, 0xD8B968), (1.06, 0.96, 0xB9934A), (0.92, 1.12, 0x8FA257)].into_iter().enumerate().filter(|_| !painted) {
        let off = k < g.beat as usize;
        let t = g.shed[k];
        if off && t > 1.1 || matches!(g.mode, Big::Beaten(_)) && !off {
            continue;
        }
        for (n, q) in ring(12, r, turn).enumerate() {
            // A gap in front, for the face
            if !off && (n == 0 || n == 11) {
                continue;
            }
            let (out, down) = if off { (1.0 + 2.2 * t, 2.2 * t - 5.5 * t * t) } else { (1.0, 0.0) };
            let p = foot + V::new(q.x * out, (0.12 + down).max(0.05) - sunk, q.z * out) + turned(g.face, 0.0, shake, 0.0);
            let lean = if off { q * (1.2 * t) } else { q * -0.16 };
            flat::peg(p, p + lean + up(high * squat * if off { (1.0 - 0.8 * t).max(0.15) } else { 1.0 }), 0.17, 0.15, 7, rgb(color));
        }
    }
    let head = foot + turned(g.face, 0.95, shake, 0.70 * squat - sunk - if matches!(g.mode, Big::Paws(_)) { 0.22 } else { 0.0 });
    if !painted {
        flat::ball(head, 0.36, rgb(0x9A5A44));
    }
    for s in [-0.17, 0.17].into_iter().filter(|_| !painted) {
        let eye = head + turned(g.face, 0.26, s, 0.14);
        flat::ball(eye, if matches!(g.mode, Big::Sleeps) { 0.04 } else { 0.10 }, rgb(if matches!(g.mode, Big::Paws(_) | Big::Charges(_)) { 0xFFB03A } else { 0xF6F0DC }));
        flat::peg(head + turned(g.face, 0.2, s, 0.2), head + turned(g.face, 0.55, s * 2.2, 0.45), 0.08, 0.02, 6, rgb(0xE8D9A0));
    }
    match g.mode {
        Big::Paws(s) => {
            dust(foot, g.face, time, 1.6);
            // Where he will run
            for n in 1..=((s / 0.9 * 7.0) as usize).min(7) {
                disc(foot + turned(g.face, 1.0 + 0.8 * n as f32, 0.0, 0.04), 0.16, 0.01, rgb(0xD9553F).alpha(0.8));
            }
        }
        Big::Charges(_) => streaks(foot + up(0.8), g.face, 1.2),
        Big::Dazed(s) => {
            stars(foot + up(1.95), 0.7, time, 1.0 - s / DAZED);
            if g.beat == 1 {
                sign(foot + up(0.6), time, Some(Form::Ink));
            }
        }
        _ => {}
    }
    debug_assert!(!dazed || g.beat > 0);
}

/// The leaf that sends the breath of the first frog on.
fn summit_sail(world: &Greybox) {
    let (all, time) = (&world.foes, world.time);
    let s = at(foes::SAIL);
    let second = at(foes::FROGS[SECOND]);
    let aim = (second.z - s.z).atan2(second.x - s.x);
    let (at_, since) = all.summit.sail;
    let a = aim + (at_ as f32 - 1.0 + smooth(0.0, foes::SAIL_TURNS, since) - foes::SAIL_AIM as f32) * TAU * 0.25;
    let (c, z) = (-a.sin(), a.cos());
    flat::peg(s, s + up(3.0), 0.10, 0.08, 7, rgb(0x8A6436));
    for side in [-1.0, 1.0] {
        sheet([s + up(0.8), s + V::new(c * 1.5 * side, 1.3, z * 1.5 * side), s + V::new(c * 1.3 * side, 2.6, z * 1.3 * side), s + up(2.9)], rgb(if side < 0.0 { 0x5BA24C } else { 0x6BB05A }));
    }
    if all.has_won_summit() {
        return;
    }
    if all.frogs[FIRST].blows() {
        for n in 0..8 {
            let u = (n as f32 / 8.0 + time * 1.2).fract();
            let q = s + V::new(a.cos() * (0.4 + 4.6 * u), 0.8 + 0.3 * (n % 4) as f32, a.sin() * (0.4 + 4.6 * u));
            flat::peg(q, q + V::new(a.cos() * 0.6, 0.0, a.sin() * 0.6), 0.0, 0.05, 4, rgb(WHITE).alpha(1.0 - 0.7 * u));
        }
    }
    if all.summit.beat == 0 && level(foes::SAIL, world.here()) < 1.7 {
        sign(s, time, if world.hero.form == Form::Ink { None } else { Some(Form::Ink) });
    }
}

/// The crown of a dandelion bug; `t` seconds ago somebody trod on it.
pub fn crown(c: V, t: f32, time: f32) {
    let p = c - up(0.6 * (-3.0 * t).exp() * (1.0 - (-18.0 * t).exp()) + 0.08 * (time * 2.0).sin());
    flat::egg(p - up(0.35), 0.24, 0.26, rgb(0xB98F3A));
    for n in 0..12 {
        let a = n as f32 * TAU / 12.0 + 0.3 * (time * 1.3 + n as f32).sin();
        let r = 0.95 + 0.12 * (time * 2.3 + n as f32 * 1.9).sin();
        flat::peg(p - up(0.2), p + V::new(a.cos() * r, 0.05, a.sin() * r), 0.03, 0.09, 5, rgb(0xFBF3DA));
    }
}

/// One stone on its way.
fn pebble(r: &cairns::Rock) {
    let size = RADII[r.size] * r.left();
    let c = at(r.at) + up(trail::heart(r));
    flat::egg(c, size, size * FLAT * (1.0 + 0.25 * r.turn.sin().abs()), rgb(0x8C918C));
    let d = r.v.0.hypot(r.v.1).max(1e-3);
    let (s, k) = r.turn.sin_cos();
    flat::ball(c + turned((r.v.0 / d, r.v.1 / d), k * size * 0.75, 0.0, s * size * FLAT * 0.8), size * 0.36, rgb(0x74935A));
}

/// Gates, arms, winds and the heaps the stones come from.
fn draw_trail(world: &Greybox, seen: &impl Fn(P) -> bool, painted: bool) {
    let (t, time) = (&world.trail, world.trail.time);
    for (k, g) in GATES.iter().enumerate().filter(|(_, g)| seen(g.at)) {
        let state = &t.gates[k];
        for (n, &stone) in g.stones.iter().enumerate() {
            let down = state.done || state.left[n] > 0.0;
            disc(at(stone) + up(0.02), trail::STONE + 0.08, if down { 0.05 } else { 0.14 }, rgb(0x868C82));
            disc(at(stone) + up(if down { 0.07 } else { 0.16 }), trail::STONE - 0.15, 0.02, rgb(if down { 0x8FF0CB } else { 0xB9BFB0 }));
        }
        // Bamboo that goes down into the road, and hangs on a beam while it is up
        let across = V::new(-g.way.1, 0.0, g.way.0);
        let posts = [-1.0, 1.0].map(|s| at(g.at) + across * (s * g.half));
        posts.iter().for_each(|&p| flat::peg(p, p + up(3.4), 0.20, 0.17, 8, rgb(0x7D5A34)));
        flat::peg(posts[0] + up(3.3), posts[1] + up(3.3), 0.13, 0.13, 7, rgb(0x7D5A34));
        let lift = 2.5 * state.up;
        for n in 0..11 {
            let p = at(g.at) + across * ((n as f32 / 5.0 - 1.0) * (g.half - 0.25)) + up(lift);
            flat::peg(p, p + up(2.6 - lift * 0.68), 0.15, 0.15, 8, rgb(if n % 2 == 0 { 0x9DB65E } else { 0x86A34E }));
        }
        // A trail of lights leads from the stone to the gate, and goes out behind him: so long it still stays up.
        let left = if state.done { 1.0 } else { (t.time_left(k) / g.holds).clamp(0.0, 1.0) };
        let first = g.stones.iter().fold(V::new(0.0, 0.0, 0.0), |sum, &s| sum + at(s)) * (1.0 / g.stones.len() as f32);
        for n in 0..7 {
            let p = first + (at(g.at) - first) * (0.17 + 0.8 * n as f32 / 6.0) + up(MARK);
            let lit = left * 7.0 > (6 - n) as f32;
            disc(p, 0.20, 0.015, rgb(0x5E665C));
            disc(p + up(0.02), if lit { 0.15 } else { 0.10 }, 0.015, rgb(if lit { 0xFFD766 } else { 0x9AA398 }));
        }
    }
    for s in SWEEPERS.iter().filter(|s| seen(s.at)) {
        let c = at(s.at);
        // The circle it sweeps clean
        for q in ring(30, s.reach, 0.0) {
            disc(c + q + up(MARK), 0.07, 0.01, rgb(0x4A5148).alpha(0.45));
        }
        flat::peg(c, c + up(0.9), 0.22, 0.17, 9, rgb(0x8E948C));
        flat::ball(c + up(0.95), 0.15, rgb(0xD9553F));
        for n in 0..s.arms {
            let a = s.arm(n, time);
            let out = V::new(a.angle.cos(), 0.0, a.angle.sin());
            let tip = c + out * s.reach + up(0.16);
            flat::peg(c + up(0.16), tip, 0.12, 0.09, 8, rgb(BAMBOO));
            flat::ball(tip, 0.14, rgb(0xD9553F));
            for u in [0.45, 0.7, 0.95] {
                let p = c + out * (s.reach * u) + up(0.14);
                let back = V::new(out.z, 0.0, -out.x) * s.turns.signum();
                flat::peg(p + back * 0.18, p + back * (0.25 + 0.5 * u), 0.05, 0.0, 4, rgb(WHITE).alpha(0.75));
            }
        }
    }
    for (k, m) in MOUTHS.iter().enumerate().filter(|(_, m)| seen(m.from)) {
        let (wind, phase) = (m.wind(), Gusts::phase(time + k as f32));
        let (from, to) = (at(m.to), at(m.from));
        for &(x, z) in m.rocks {
            let y = m.from.2 + (m.to.2 - m.from.2) * project(m.from, m.to, x, z).0;
            flat::egg(V::new(x, y + 0.5, z), trail::ROCK, 0.75, rgb(0x7C8279));
            flat::egg(V::new(x, y + 1.05, z), 0.36, 0.16, rgb(0x74935A));
        }
        let n = if phase >= 1.0 { 30 } else { (6.0 * phase) as usize };
        for i in 0..n {
            let u = (i as f32 * 0.137 + time * if phase >= 1.0 { 1.3 } else { 0.4 }).fract();
            let aside = ((i * 7 % 11) as f32 / 5.0 - 1.0) * m.half;
            let p = from + (to - from) * u + turned(wind, 0.0, aside, 0.25 + 0.3 * (i % 5) as f32);
            // Behind a rock there is none.
            if m.rocks.iter().any(|&r| in_lee(r, trail::ROCK + 0.25, wind, (p.x, p.z))) {
                continue;
            }
            flat::peg(p, p + turned(wind, 0.9, 0.0, 0.0), 0.0, 0.055, 4, rgb(WHITE).alpha(0.9));
        }
        // Two pennants of grass show it before one feels it.
        for s in [-1.0, 1.0] {
            let p = from + turned(wind, 0.0, s * (m.half + 0.1), 0.0);
            let tip = p + turned(wind, 0.25 + 0.65 * phase.min(1.0), 0.0, 1.5 - 0.45 * phase.min(1.0) + 0.06 * (time * 14.0).sin() * phase.min(1.5));
            flat::peg(p, p + up(1.1), 0.05, 0.04, 5, rgb(0x6F9A3C));
            flat::peg(p + up(1.1), tip, 0.10, 0.02, 5, rgb(0xE6C65C));
        }
    }
    for (k, s) in SLOPES.iter().enumerate().filter(|(_, s)| seen(s.from)) {
        let shake = t.shake(k);
        for heap in s.heaps() {
            for (n, (ahead, aside, high)) in [(0.24, 0.0, 0.2), (-0.16, 0.24, 0.2), (-0.16, -0.24, 0.2), (0.0, 0.0, 0.62)].into_iter().enumerate() {
                let jump = 0.07 * shake * (time * 50.0 + n as f32 * 2.0).sin();
                if painted {
                    continue;
                }
                flat::egg(at(heap) + turned(s.way, ahead, aside, high + jump), 0.36, 0.27, rgb(if n % 2 == 0 { 0x8C918C } else { 0xA0A59C }));
            }
            if shake > 0.0 {
                dust(at(heap), (-s.way.0, -s.way.1), time, 0.9);
            }
        }
        if !painted {
            t.slopes[k].rocks.iter().for_each(pebble);
        }
    }
}

/// Four pebbles on each other, moss on the topmost.
fn heap(p: P, grown: f32, turn: f32) {
    for (k, r) in RADII.into_iter().enumerate() {
        let size = r * smooth(0.2 * k as f32, 0.4 + 0.2 * k as f32, grown);
        let aside = V::new((turn + 2.1 * k as f32).cos() * 0.04, cairns::stacked(k), (turn + 2.1 * k as f32).sin() * 0.04);
        flat::egg(at(p) + aside, size, size * FLAT, rgb(if k % 2 == 0 { 0x8C918C } else { 0xA0A59C }));
    }
    if grown >= 1.0 {
        flat::egg(at(p) + up(cairns::stacked(3) + 0.10), 0.13, 0.05, rgb(0x74935A));
    }
}

/// Bamboo from rim to rim, taller than he can jump. It leans and splits with the first hit.
fn fence(world: &Greybox) {
    let (c, time) = (&world.cairns, world.time);
    let (p, (ax, az), half) = FENCE;
    if c.broken > 1.0 {
        return;
    }
    let shake = 0.10 * (time * 55.0).sin() * c.shaken;
    for n in 0..13 {
        let side = (n as f32 / 6.0 - 1.0) * (half + 0.1);
        let (x, z) = (p.0 - az * side, p.1 + ax * side);
        let foot = V::new(x, foes::road(x, z, p.2).unwrap_or(p.2), z);
        let lean = 0.35 * c.cracks as f32 * (n as f32 * 2.3).sin() + shake;
        let gone = c.broken.min(1.0);
        let tip = foot + V::new(ax * (lean + 3.2 * gone), (3.1 + 0.25 * (n % 3) as f32) * (1.0 - gone * gone), az * (lean + 3.2 * gone));
        flat::peg(foot, tip, 0.17 * (1.0 - 0.5 * gone), 0.15 * (1.0 - 0.5 * gone), 8, rgb(if n % 2 == 0 { 0xD8B968 } else { BAMBOO }));
    }
    if c.broken == 0.0 {
        for h in [0.7, 1.9] {
            let q = V::new(-az * (half + 0.1), 0.0, ax * (half + 0.1));
            flat::peg(at(p) - q + up(h), at(p) + q + up(h), 0.06, 0.06, 6, rgb(0x7D5A34));
        }
    }
}

/// A sprite's cage: bamboo that a shell breaks, or the vines the guard keeps shut.
fn cage(p: V, brittle: bool) {
    let color = rgb(if brittle { 0xD8B968 } else { 0x6E7F3C });
    ring(9, 0.62, 0.0).for_each(|q| flat::peg(p + q, p + q * 0.55 + up(1.75), 0.07, 0.06, 6, color));
    for h in [0.35, 1.05] {
        let r = 0.62 - 0.16 * h;
        let hoop: Vec<V> = ring(12, r, 0.0).collect();
        (0..12).for_each(|n| flat::peg(p + hoop[n] + up(h), p + hoop[(n + 1) % 12] + up(h), 0.05, 0.05, 5, rgb(0x7D5A34)));
    }
}

/// `0`: air out of a frog. `1`: splinters. `2`: shell on shell.
fn burst(p: V, t: f32, kind: u8) {
    let gone = 1.0 - t;
    match kind {
        0 => ring(10, 0.4 + 2.4 * t, 0.3).for_each(|q| flat::ball(p + q + up(0.35 + 0.4 * t), 0.26 * gone, rgb(WHITE).alpha(0.8 * gone))),
        1 => {
            for (n, q) in ring(9, 0.3 + 2.6 * t, 0.7).enumerate() {
                let c = p + q + up((0.7 + (2.0 + 0.4 * (n % 3) as f32) * t - 6.0 * t * t).max(0.06));
                let (s, k) = (t * 11.0 + n as f32).sin_cos();
                let half = V::new(k * 0.24, s * 0.16, s * 0.2);
                flat::peg(c - half, c + half, 0.07, 0.07, 6, rgb(if n % 2 == 0 { BAMBOO } else { 0xE6CB86 }));
            }
        }
        _ => {
            if t < 0.35 {
                ring(8, 0.3 + 3.4 * t, 0.2).for_each(|q| flat::peg(p + q * 0.6 + up(0.45), p + q + up(0.5), 0.0, 0.09, 4, rgb(0xFFE08A)));
            }
        }
    }
}
