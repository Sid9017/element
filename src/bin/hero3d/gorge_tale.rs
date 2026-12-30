//! What one sees of the story of chapter 2, in plain shapes: the mother of the winds, her children on their way home and
//! round the altar, the lesson, and how many of them are found.
use super::{
    flat,
    garden::rgb,
    gorge::{at, sign, up},
    gorge_story::{nest, Scene, BEYOND, COLUMN, FLIES, MOTHER, RISES, TURNS},
    gorge_world::{Greybox, ALTAR},
    wind_draft::{Needs, DRAUGHTS},
    world_spec::{smooth, SPRITE_TOTAL},
    world_spec_ch2::P,
};
use raylib_sys::{self as rl, Camera3D, Vector2, Vector3 as V};
use std::f32::consts::TAU;

const MINT: u32 = 0xA9E4D2;
const GOLD: u32 = 0xE9B93A;
/// Those with a crown.
const CROWNS: [u8; 3] = [5, 10, 14];
/// Which sprites belong together: the first, the east, the west, the north-west, and the one at the gate.
const WINGS: [std::ops::RangeInclusive<u8>; 5] = [1..=1, 2..=5, 6..=10, 11..=14, 15..=15];

fn sprite(p: V, n: u8, size: f32) {
    flat::ball(p, 0.32 * size, rgb(0xA8EBD2));
    if CROWNS.contains(&n) {
        flat::peg(p + up(0.28 * size), p + up(0.5 * size), 0.16 * size, 0.24 * size, 7, rgb(GOLD));
    } else {
        [-0.10, 0.10].into_iter().for_each(|x| flat::peg(p + V::new(x * 0.4, 0.26, 0.0) * size, p + V::new(x * 1.6, 0.5, 0.0) * size, 0.05 * size, 0.02 * size, 5, rgb(0x6FAE43)));
    }
    [-0.10, 0.10].into_iter().for_each(|x| flat::ball(p + V::new(x + 0.05, 0.05, 0.28) * size, 0.05 * size, rgb(0x20302C)));
}

pub fn draw(world: &Greybox, seen: &impl Fn(P) -> bool, close: &impl Fn(P, f32) -> bool, painted: bool) {
    let (story, time) = (&world.story, world.time);
    // Up from where it was found, in a widening spiral of down
    for f in story.flights.iter().filter(|f| f.t < RISES) {
        let u = smooth(0.0, RISES, f.t);
        let p = at(f.from) + V::new((f.t * 9.0).cos() * 0.6 * u, 1.0 + 3.6 * u, (f.t * 9.0).sin() * 0.6 * u);
        if !painted {
            sprite(p, f.sprite, 1.0);
        }
        for k in 1..9 {
            let t = (f.t - 0.05 * k as f32).max(0.0);
            let u = smooth(0.0, RISES, t);
            flat::ball(at(f.from) + V::new((t * 9.0).cos() * 0.6 * u, 1.0 + 3.6 * u, (t * 9.0).sin() * 0.6 * u), 0.12 - 0.012 * k as f32, rgb(0xF6FBF2).alpha(0.9 - 0.09 * k as f32));
        }
    }
    if !painted && world.blessed && !story.cleared && world.sprites & 1 << 14 != 0 && seen(nest(15)) {
        // The one of the gate flies ahead from wind to wind.
        let next = DRAUGHTS.iter().filter(|d| d.needs == Needs::Blessing).find(|d| d.foot.1 < world.here().1 - 1.0);
        let p = next.map_or(V::new(8.0, 28.2, -22.5), |d| V::new(d.foot.0, d.top - 1.6, d.foot.1));
        sprite(p + V::new(0.35 * (time * 1.7).sin(), 0.25 * (time * 2.6).sin(), 0.0), 15, 1.0);
    }
    // The two gates on either side of the last chasm
    for (z, foot, wide) in [(-2.4, 16.0, 2.9), (BEYOND, 26.0, 3.7)] {
        if !seen((8.0, z, foot)) {
            continue;
        }
        let posts = [-wide, wide].map(|x| V::new(8.0 + x, foot, z));
        for p in posts {
            flat::peg(p - up(1.6), p + up(5.2), 0.75, 0.6, 9, rgb(0x7C8279));
            flat::egg(p + up(5.3), 0.85, 0.35, rgb(0x74935A));
        }
        flat::peg(posts[0] + up(5.0), posts[1] + up(5.0), 0.6, 0.6, 9, rgb(0x858B84));
        // Its shadow lies across the ground: past it he has left.
        for n in 0..12 {
            flat::egg(V::new(8.0 - wide + wide * 2.0 * (n as f32 + 0.5) / 12.0, foot + 0.06, z), 0.30, 0.012, rgb(0x4A5148).alpha(0.35));
        }
    }
    let band = story.band();
    if band > 0.0 {
        // On to the stone forest of chapter 3
        let way = |u: f32| V::new(8.0 + 2.2 * (u * 5.0).sin() * u, 26.9 + 4.0 * u * u, -23.6 - 13.0 * u);
        for n in 0..34 {
            let u = n as f32 / 34.0;
            if u < band {
                let q = way(u) + V::new(0.3 * (n as f32 * 2.1 + time).sin(), 0.15 * (n as f32 * 1.3 + time * 2.0).sin(), 0.0);
                flat::ball(q, 0.26 + 0.14 * (n as f32 * 1.7).sin().abs(), rgb(if n % 3 == 0 { 0xBFEFE0 } else { 0xFFFFFF }).alpha(0.92 - 0.5 * u));
            }
        }
        if world.sprites & 1 << 14 != 0 {
            sprite(way(0.25 + 0.55 * band) + up(0.8), 15, 1.0);
        }
    }
    if !seen(ALTAR) {
        return;
    }
    if painted {
        // All else is in `gorge_scene`.
        if story.column(world.blessed) > 0.1 && close(ALTAR, 3.2) && story.scene.is_none() {
            sign(at(ALTAR) + V::new(0.0, 0.0, 1.0), time, None);
        }
        return;
    }
    let home = story.counted(world.sprites);
    // Twelve bells light up one after the other, whichever sprite it is; three leaves are for the crowns.
    for n in 0..12u32 {
        let a = n as f32 * TAU / 12.0;
        let p = at(ALTAR) + V::new(a.cos() * 6.4, 0.0, a.sin() * 6.4);
        flat::peg(p, p + up(1.0), 0.16, 0.12, 6, rgb(0x8E948C));
        flat::ball(p + up(1.15), 0.2, rgb(if n < home.count_ones() { 0x8FF0CB } else { 0xB9A66E }));
    }
    for (k, n) in CROWNS.into_iter().enumerate() {
        let p = at(MOTHER) + V::new((k as f32 - 1.0) * 0.9, 0.05, 1.75);
        flat::egg(p, 0.26, 0.07, rgb(if home & 1 << (n - 1) != 0 { GOLD } else { 0x9BA193 }));
    }
    // Whoever is home flies round the ring; the later ones in a second round over the first.
    for (k, n) in (1..=SPRITE_TOTAL as u8).filter(|n| home & 1 << (n - 1) != 0 && !(*n == 15 && world.blessed)).enumerate() {
        let (ring, slot) = (k / 8, k % 8);
        let a = slot as f32 * TAU / 8.0 + time * if ring == 0 { 0.45 } else { -0.35 };
        let r = 5.2 - 0.9 * ring as f32;
        let round = V::new(a.cos() * r, 2.3 + 1.1 * ring as f32 + 0.2 * (time * 1.8 + k as f32).sin(), a.sin() * r);
        // During the lesson they look on from behind her, left and right.
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let row = (k / 2) as f32;
        let back = V::new(side * (2.1 + 0.62 * (row % 4.0) + 0.3 * (row / 4.0).floor()), 1.5 + 1.15 * (row / 4.0).floor() + 0.45 * (row % 2.0) + 0.1 * (time * 2.2 + k as f32).sin(), -3.4 - 0.5 * (row % 4.0));
        sprite(at(ALTAR) + round + (back - round) * story.intimate(), n, 0.8);
    }
    let risen = story.risen(world.is_awake(), world.blessed);
    let breath = (time * if risen > 0.0 { 1.6 } else { 1.2 }).sin();
    let m = at(MOTHER) + up(0.9 * risen + 0.05 * breath);
    // Three skirts of cloud, the body, and the wind curling from her head to one side
    for (k, x) in [-0.85, 0.0, 0.85].into_iter().enumerate() {
        flat::egg(m + V::new(x, 0.32, 0.25 - 0.2 * (k % 2) as f32), 0.85, 0.36 + 0.1 * risen, rgb(0xDDF3EA));
    }
    let tall = 0.62 + 0.55 * risen;
    flat::egg(m + up(0.45 + tall), 1.05, tall, rgb(MINT));
    let crown = m + V::new(0.0, 0.42 + 2.0 * tall, 0.0);
    for k in 0..7 {
        let a = k as f32 * 0.75;
        flat::ball(crown + V::new(0.15 * k as f32 * a.cos().abs(), 0.10 * k as f32 * (0.4 + 0.6 * a.sin().abs()), 0.0), 0.30 - 0.03 * k as f32, rgb(0xF6FBF2));
    }
    for x in [-0.32, 0.32] {
        let eye = m + V::new(x, 0.55 + 1.15 * tall, 0.98);
        if risen > 0.2 {
            flat::egg(eye, 0.09, 0.16, rgb(0x20302C));
        } else {
            flat::peg(eye - V::new(0.12, 0.0, 0.0), eye + V::new(0.12, -0.02, 0.0), 0.03, 0.03, 5, rgb(0x20302C));
        }
    }
    let high = story.column(world.blessed);
    if high > 0.1 {
        let c = at(ALTAR);
        flat::peg(c, c + up(high), 1.3, 1.5, 20, rgb(0xBDF7DF).alpha(0.40 * (1.0 - story.intimate())));
        for n in 0..36 {
            let u = (n as f32 / 36.0 + time * 0.22).fract();
            let a = n as f32 * 2.4 + time * 2.0 + u * 9.0;
            if u * COLUMN < high && story.intimate() < 0.3 {
                let p = c + V::new(a.cos() * 1.7, u * COLUMN, a.sin() * 1.7);
                flat::peg(p, p + V::new(-a.sin() * 0.7, 0.5, a.cos() * 0.7), 0.09, 0.02, 5, rgb(if n % 3 == 0 { 0xFFE08A } else { 0xFFFFFF }));
            }
        }
        if close(ALTAR, 3.2) && story.scene.is_none() {
            sign(c + V::new(0.0, 0.0, 1.0), time, None);
        }
    }
    if let Some((reach, left)) = story.strands() {
        let him = V::new(world.hero.x, world.hero.floor() + world.hero.height + 0.35, world.hero.z);
        for k in 0..5 {
            let side = (k as f32 - 2.0) / 2.0;
            let from = m + V::new(side * 0.9, 0.5, 0.6);
            let point = |u: f32| {
                let a = side * 2.0 + u * 7.0 + time * 3.0;
                let r = 0.75 * (u * std::f32::consts::PI).sin() + 0.45 * u;
                from + (him - from) * u + V::new(a.cos() * r, a.sin() * r * 0.7, 0.0)
            };
            for n in 0..18 {
                let (a, b) = (n as f32 / 18.0, (n + 1) as f32 / 18.0);
                if b <= reach {
                    flat::peg(point(a), point(b), 0.10 * left, 0.10 * left, 6, rgb(if k % 2 == 0 { 0xF6FBF2 } else { 0x9FE8CF }).alpha(0.9));
                }
            }
        }
    }
    if let Some((Scene::Teaches, t)) = story.scene {
        // Eight small clouds spring away from him as he turns.
        let u = (t - TURNS) / 0.7;
        for n in 0..if (0.0..1.0).contains(&u) { 8 } else { 0 } {
            let a = n as f32 * TAU / 8.0;
            let him = V::new(world.hero.x, world.hero.floor() + world.hero.height + 0.4, world.hero.z);
            flat::ball(him + V::new(a.cos() * 1.5 * u, a.sin() * 0.9 * u, 0.2), 0.24 * (1.0 - u), rgb(0xFFFFFF).alpha(1.0 - 0.6 * u));
        }
    }
}

/// Fifteen marks at the top right without a frame, wing by wing, and each sprite flies to its own.
pub fn count(world: &Greybox, cam: &Camera3D, w: f32, h: f32) {
    let story = &world.story;
    if matches!(story.scene, Some((Scene::Enters | Scene::Teaches, _))) {
        return;
    }
    let (r, home) = (h * 0.0115, story.counted(world.sprites));
    let wide = r * 2.7;
    let gap = r * 1.7;
    let all = SPRITE_TOTAL as f32 * wide + (WINGS.len() - 1) as f32 * gap;
    let mut x = w - h * 0.03 - all + wide * 0.5;
    let y = h * 0.05;
    let mut place = [(0.0f32, 0.0f32); SPRITE_TOTAL];
    for wing in WINGS {
        for n in wing {
            place[n as usize - 1] = (x, y);
            x += wide;
        }
        x += gap;
    }
    let dot = |(x, y): (f32, f32), r: f32, color: rl::Color| unsafe { rl::DrawCircleV(Vector2 { x, y }, r, color) };
    for n in 1..=SPRITE_TOTAL as u8 {
        let (p, found) = (place[n as usize - 1], home & 1 << (n - 1) != 0);
        dot(p, r * 1.25, rgb(0x2C4A44).alpha(if found { 0.85 } else { 0.30 }));
        dot(p, r * if found { 0.98 } else { 0.85 }, if found { rgb(0x8FF0CB) } else { rgb(0xD5E4E2).alpha(0.75) });
        if CROWNS.contains(&n) {
            dot((p.0, p.1 - r * 1.15), r * 0.42, rgb(if found { GOLD } else { 0x9BA193 }));
        }
    }
    for f in story.flights.iter().filter(|f| f.t >= RISES) {
        let from = unsafe { rl::GetWorldToScreen(at(f.from) + up(4.6), *cam) };
        let (to, u) = (place[f.sprite as usize - 1], smooth(RISES, FLIES, f.t));
        for k in 0..6 {
            let u = (u - 0.05 * k as f32).max(0.0);
            let bow = (u * std::f32::consts::PI).sin() * h * 0.06;
            dot((from.x + (to.0 - from.x) * u, from.y + (to.1 - from.y) * u + bow), r * (1.5 - 0.2 * k as f32), rgb(if k == 0 { 0xA8EBD2 } else { 0xF6FBF2 }).alpha(1.0 - 0.15 * k as f32));
        }
    }
}
