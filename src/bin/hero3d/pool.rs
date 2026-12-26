//! The sanctuary pool: the Water Spirit Mother (#29), the droplets that live with her (#30, #58) and the seats that
//! light up for them, twelve in the stone curb (#39) and three on the pedestals behind it (#57).
//!
//! `Encounters` steps and saves all of it. Here is how it moves and looks: the models are rigid, so every motion is
//! the pose of a whole part, worked out from that state alone. The same state always gives the same picture.
use super::{
    encounters::{Encounters, WaterSpriteState},
    flat,
    garden::rgb,
    scene::{
        sanctuary_crown_pillar_pos, sanctuary_socket_pos, smooth, terrain, CURB_HALF_WIDTH, CURB_RADIUS, CURB_TOP_Y,
        SANCTUARY_POOL, WATER_LEVEL,
    },
    world_spec::{SPRITE_GOAL, SPRITE_TOTAL},
    wpe::{ch1_layout, PropKind},
};
use raylib_sys::{Color, Vector3 as V};
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    sync::OnceLock,
};

/// Where the parts of a model lie in the whole of it, `(x, up, z)`, as `tools/scene/import_prop.py` reports them. The
/// mother's body goes on below her skirt, so that nothing opens when she rises.
pub const BODY_AT: [f32; 3] = [-0.001, -0.304, -0.004];
const SKIRT_AT: [f32; 3] = [-0.001, 0.000, 0.050];
const RING_AT: [f32; 3] = [0.036, 3.275, -0.063];
const BLOSSOM_AT: [f32; 3] = [-0.003, 1.210, 0.000];
/// Where the little crown sits on a droplet, and how far it is turned there: the curl on its head hangs out over the
/// gap between two leaves.
const CROWN_AT: [f32; 3] = [0.0, 0.62, 0.0];
const CROWN_TURN: f32 = 210.0 * PI / 180.0;

/// How deep the mother's skirt lies in the water.
pub const MOTHER_DRAFT: f32 = 0.06;
/// How far she rises when she wakes, and in how many seconds.
pub const MOTHER_LIFT: f32 = 0.42;
pub const MOTHER_RISE_SECS: f32 = 1.0;

/// Seconds of one hop, on land and in the pool.
pub const HOP_SECS: f32 = 0.62;
pub const POOL_HOP_SECS: f32 = 0.86;
/// How high a droplet hops on land, and how high out of the pool.
pub const HOP_HEIGHT: f32 = 0.20;
const POOL_HOP_HEIGHT: f32 = 0.24;
/// How deep it sits in the pool, and how much deeper it dips when it lands there.
const SWIM_DRAFT: f32 = 0.22;
const SWIM_DIP: f32 = 0.09;
/// Share of a hop for which its foot stays on the ground.
const FOOT_DOWN: f32 = 0.30;

/// Droplets swim round the mother between her skirt and the curb, that far from the middle of the pool.
pub const SWIM_FROM: f32 = 1.59 + 0.22;
pub const SWIM_TO: f32 = CURB_RADIUS - CURB_HALF_WIDTH - 0.36;
/// They keep that far from Hero, middle to middle.
pub const SWIM_CLEAR: f32 = 0.74;
/// Metres per second in which one catches up with its place in the round, and in which it gets out of Hero's way.
const CATCHES_UP: f32 = 3.0;
const GIVES_WAY: f32 = 6.0;

/// One moment of a hop.
pub struct Hop {
    /// Height above the ground, as a share of the whole jump.
    pub height: f32,
    /// How far the landing presses it down, `0..1`.
    pub dip: f32,
    /// How much taller it is than at rest: it squats while its foot is down and draws itself out in flight.
    pub tall: f32,
}

/// `phase` counts hops.
pub fn hop(phase: f32) -> Hop {
    let u = phase.rem_euclid(1.0);
    if u < FOOT_DOWN {
        let dip = (PI * u / FOOT_DOWN).sin();
        Hop { height: 0.0, dip, tall: 1.09 - 0.27 * dip }
    } else {
        let q = (u - FOOT_DOWN) / (1.0 - FOOT_DOWN);
        Hop { height: 4.0 * q * (1.0 - q), dip: 0.0, tall: 1.0 + 0.09 * (2.0 * q - 1.0) * (2.0 * q - 1.0) }
    }
}

/// How high above the world's zero a droplet stands in the pool, `up` of the way out of it.
pub fn swim_height(hop: &Hop, up: f32) -> f32 {
    WATER_LEVEL - SWIM_DRAFT + POOL_HOP_HEIGHT * hop.height * up - SWIM_DIP * hop.dip - 0.62 * (1.0 - up)
}

/// Difference of two directions, `-PI..PI`.
pub fn turn_between(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn polar(a: f32, r: f32) -> (f32, f32) {
    (r * a.cos(), r * a.sin())
}

fn moved(from: (f32, f32), to: (f32, f32), most: f32) -> (f32, f32) {
    let (dx, dz) = (to.0 - from.0, to.1 - from.1);
    let share = (most / dx.hypot(dz).max(1e-6)).min(1.0);
    (from.0 + dx * share, from.1 + dz * share)
}

/// How far from the middle of the pool a droplet, now at `r`, passes Hero, who is `ahead` metres further along its way
/// and `r_hero` from the middle; `free` is where it would swim if he were not there.
fn swim_past(r: f32, free: f32, ahead: f32, r_hero: f32) -> f32 {
    const NOTICES: f32 = 1.9;
    if ahead.abs() >= NOTICES {
        return free;
    }
    let clear = SWIM_CLEAR + 0.10;
    let (outside, inside) = (r_hero + clear, r_hero - clear);
    let outer = if r >= r_hero { outside <= SWIM_TO } else { inside < SWIM_FROM };
    if outer { free.max(outside) } else { free.min(inside) }.clamp(SWIM_FROM, SWIM_TO)
}

/// Where a droplet at `at` is `dt` seconds later, if its place in the round is in the direction `ang`, `free` metres
/// from the middle of the pool, and `hero` wades there. Everything is seen from the middle of the pool. However Hero
/// moves, it swims round him, or he shoves it along; it never leaps.
pub fn swim(at: (f32, f32), ang: f32, free: f32, hero: Option<(f32, f32)>, dt: f32) -> (f32, f32) {
    let in_ring = |(x, z): (f32, f32)| {
        let r = x.hypot(z).max(1e-6);
        let k = r.clamp(SWIM_FROM, SWIM_TO) / r;
        (x * k, z * k)
    };
    let Some(hero) = hero else {
        return in_ring(moved(at, polar(ang, free), CATCHES_UP * dt));
    };
    let (r, r_hero, a_hero) = (at.0.hypot(at.1), hero.0.hypot(hero.1), hero.1.atan2(hero.0));
    let ahead = turn_between(at.1.atan2(at.0), a_hero) * r;
    let next = in_ring(moved(at, polar(ang, swim_past(r, free, ahead, r_hero)), CATCHES_UP * dt));
    let gap = |p: (f32, f32)| (p.0 - hero.0).hypot(p.1 - hero.1);
    if gap(next) >= SWIM_CLEAR {
        return next;
    }
    let k = SWIM_CLEAR / gap(next).max(1e-3);
    let mut aside = in_ring((hero.0 + (next.0 - hero.0) * k, hero.1 + (next.1 - hero.1) * k));
    if gap(aside) < SWIM_CLEAR - 1e-3 {
        // No room behind it: it slips off along the rim.
        let r = aside.0.hypot(aside.1);
        let far = ((r * r + r_hero * r_hero - SWIM_CLEAR * SWIM_CLEAR) / (2.0 * r * r_hero).max(1e-6)).clamp(-1.0, 1.0).acos();
        let side = if turn_between(a_hero, aside.1.atan2(aside.0)) < 0.0 { -1.0 } else { 1.0 };
        aside = polar(a_hero + side * far, r);
    }
    moved(at, aside, GIVES_WAY * dt)
}

/// One part of a creature or a seat: which model, where it stands, how far it is turned about x, y and z and how it is
/// stretched.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub kind: PropKind,
    pub at: V,
    pub turn: V,
    pub scale: V,
    pub tint: [f32; 3],
    pub cull: f32,
}

impl Part {
    /// Where a point of this model is in the world. The part must stand upright.
    fn point(&self, p: [f32; 3]) -> V {
        let (s, c) = self.turn.y.sin_cos();
        let (x, y, z) = (p[0] * self.scale.x, p[1] * self.scale.y, p[2] * self.scale.z);
        self.at + V::new(x * c + z * s, y, -x * s + z * c)
    }
}

fn mix(a: [f32; 3], b: [f32; 3], u: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u)
}

/// Body, skirt and ring of pearls of the Water Spirit Mother. She breathes, her skirt rocks on the water, the ring
/// turns; the more droplets are home, the brighter she is.
fn mother(enc: &Encounters) -> [Part; 3] {
    let t = enc.timer;
    let risen = smooth(0.0, 1.0, enc.water_mother_rise);
    let surge = (PI * enc.water_mother_rise).sin();
    let breath = (t * TAU / 3.8).sin();
    let tint = mix([0.80, 0.85, 0.88], [1.10, 1.12, 1.12], enc.water_mother_glow);
    // The whole of her, standing on the foot of her skirt. She looks south, where Hero wakes, as her model does.
    let whole = Part {
        kind: PropKind::MotherBody,
        at: V::new(SANCTUARY_POOL.0, WATER_LEVEL - MOTHER_DRAFT, SANCTUARY_POOL.1),
        turn: V::default(),
        scale: V::new(1.0, 1.0, 1.0),
        tint,
        cull: 3.0,
    };
    let lift = V::new(0.0, MOTHER_LIFT * risen + 0.03 * risen * (t * 1.3).sin(), 0.0);
    let (wide, tall) = (1.0 - 0.008 * breath - 0.03 * surge, 1.0 + 0.016 * breath + 0.05 * surge);
    let body = Part { at: whole.point(BODY_AT) + lift, scale: V::new(wide, tall, wide), ..whole };
    let swell = 1.0 + 0.010 * (t * 1.1).sin() + 0.05 * surge;
    let skirt = Part {
        kind: PropKind::MotherSkirt,
        at: whole.point(SKIRT_AT),
        turn: V::new(0.013 * (t * 0.9).sin(), 0.07 * (t * 0.45).sin(), 0.013 * (t * 0.73 + 1.0).sin()),
        scale: V::new(swell, 1.0, swell),
        cull: 2.4,
        ..whole
    };
    let ring = Part {
        kind: PropKind::MotherRing,
        // She breathes, and the ring with her: it hovers over the crown of her head.
        at: body.point(std::array::from_fn(|i| RING_AT[i] - BODY_AT[i])) + V::new(0.0, 0.025 * (t * 1.7).sin() + 0.06 * risen, 0.0),
        turn: V::new(0.05 * (t * 0.8).sin(), enc.water_mother_spin, 0.05 * (t * 0.8).cos()),
        tint: mix([0.92, 0.95, 0.97], [1.14, 1.15, 1.15], enc.water_mother_glow),
        cull: 1.2,
        ..whole
    };
    [body, skirt, ring]
}

/// How far a droplet has come up: out of the pool, or out of the grass it crouches in. `None` while it is out of sight.
fn risen(enc: &Encounters, i: usize) -> Option<f32> {
    let s = &enc.sprites[i];
    let covered = match i {
        0 => !enc.bud_bloomed[0],
        7 => !enc.bud_bloomed[1],
        8 => !enc.nw_music_completed,
        _ => false,
    };
    if s.rescued {
        Some(s.up()).filter(|&up| up > 0.0)
    } else if covered {
        None
    } else if i == 6 && !enc.nw_wisp.is_caught() {
        Some(enc.nw_wisp.up)
    } else {
        Some(1.0)
    }
}

/// How wide and how tall a droplet is just now.
fn figure(s: &WaterSpriteState, up: f32) -> (f32, f32) {
    let squat = if s.rescued { 1.0 } else { up };
    let tall = s.tall * (0.34 + 0.66 * squat);
    ((1.26 - 0.26 * squat) / s.tall.sqrt(), tall)
}

fn droplet(s: &WaterSpriteState, up: f32) -> Part {
    let (wide, tall) = figure(s, up);
    Part {
        kind: PropKind::WaterSprite,
        at: V::new(s.x, s.y, s.z),
        // Its model looks along +z.
        turn: V::new(0.0, FRAC_PI_2 - s.yaw, 0.0),
        scale: V::new(wide, tall, wide),
        tint: [1.0; 3],
        cull: 0.9,
    }
}

/// Everything about the pool and its droplets that moves or changes its colour.
pub fn parts(enc: &Encounters) -> impl Iterator<Item = Part> + '_ {
    let droplets = (0..SPRITE_TOTAL).filter_map(|i| Some((&enc.sprites[i], risen(enc, i)?)));
    let crowned = droplets.flat_map(|(s, up)| {
        let body = droplet(s, up);
        // The crown is pressed and drawn out with the droplet, so it never leaves the head.
        let turn = body.turn + V::new(0.0, CROWN_TURN, 0.0);
        let crown = Part { kind: PropKind::SpriteCrown, at: body.point(CROWN_AT), turn, tint: [1.42, 1.30, 1.05], cull: 0.4, ..body };
        std::iter::once(body).chain(s.bonus_crown.then_some(crown))
    });
    let gold = enc.golden_seats();
    let blossoms = (0..3).map(move |i| {
        let (at, turn) = blossom_pose(i);
        Part {
            kind: PropKind::PedestalBlossom,
            at,
            turn: V::new(0.0, turn, 0.0),
            scale: V::new(1.0, 1.0, 1.0),
            tint: mix([1.0; 3], [1.62, 1.20, 0.42], smooth(0.0, 1.0, gold[i])),
            cull: 0.9,
        }
    });
    mother(enc).into_iter().chain(crowned).chain(blossoms)
}

/// Foot of the blossom on a pedestal, and how far it is turned with it.
fn blossom_pose(i: usize) -> (V, f32) {
    static POSES: OnceLock<Vec<(V, f32)>> = OnceLock::new();
    let poses = POSES.get_or_init(|| {
        let pedestals = ch1_layout().placements.iter().filter(|p| p.kind == PropKind::CrownPedestal);
        pedestals
            .map(|p| {
                let (s, c) = p.rot[1].sin_cos();
                let [ox, up, oz] = BLOSSOM_AT;
                (V::new(p.x + ox * c + oz * s, p.y + up, p.z - ox * s + oz * c), p.rot[1])
            })
            .collect()
    });
    poses[i]
}

pub fn blossom(i: usize) -> V {
    blossom_pose(i).0
}

/// Where the light of a socket wells up: the middle of the round end of its hollow, just below the edge of the stone,
/// and the direction in which the hollow runs out to its tip.
pub fn socket(i: usize) -> (V, (f32, f32)) {
    let (x, z) = sanctuary_socket_pos(i);
    let out = ((x - SANCTUARY_POOL.0) / CURB_RADIUS, (z - SANCTUARY_POOL.1) / CURB_RADIUS);
    (V::new(x - 0.12 * out.0, CURB_TOP_Y - 0.04, z - 0.12 * out.1), out)
}

/// The light in the sockets; without models, everything else as well.
pub fn draw(enc: &Encounters, t: f32, focus: V, use_tripo_props: bool) {
    let near = |x: f32, z: f32, r: f32| (x - focus.x).hypot(z - focus.z) <= r;
    if near(SANCTUARY_POOL.0, SANCTUARY_POOL.1, 45.0) {
        if !use_tripo_props {
            draw_plain_pool(enc, t);
        }
        for (i, lit) in enc.seats().into_iter().enumerate().filter(|&(_, lit)| lit > 0.0) {
            // It wells up from the bottom of the hollow until it fills it; the stone round it gives it its outline.
            let (at, tip) = socket(i);
            let full = smooth(0.0, 0.8, lit);
            let size = 0.35 + 0.65 * full;
            let at = at - V::new(0.0, 0.10 * (1.0 - full), 0.0);
            flat::teardrop(at, tip, 0.38 * size, 0.21 * size, rgb(0x2fbfe6).lerp(rgb(0x4fdcf8), full));
            flat::teardrop(at + V::new(0.0, 0.008, 0.0), tip, 0.25 * size, 0.13 * size, rgb(0x62def8).lerp(rgb(0x84ecff), full));
        }
    }
    if !use_tripo_props {
        for (i, s) in enc.sprites.iter().enumerate() {
            if let Some(up) = risen(enc, i).filter(|_| near(s.x, s.z, 44.0)) {
                draw_plain_droplet(s, t, up);
            }
        }
    }
}

/// The mother, the curb and the pedestals as they look without their models.
fn draw_plain_pool(enc: &Encounters, t: f32) {
    draw_plain_mother(enc, t);
    for k in 0..36 {
        let (s, c) = (k as f32 * TAU / 36.0).sin_cos();
        let foot = V::new(SANCTUARY_POOL.0 + c * CURB_RADIUS, -0.2, SANCTUARY_POOL.1 + s * CURB_RADIUS);
        let shade = if k % 3 == 0 { rgb(0x8a9388) } else { rgb(0x7d867d) };
        flat::peg(foot, V::new(foot.x, CURB_TOP_Y, foot.z), 0.46, CURB_HALF_WIDTH, 7, shade);
    }
    for (i, lit) in enc.golden_seats().into_iter().enumerate() {
        let (px, pz) = sanctuary_crown_pillar_pos(i);
        let py = terrain(px, pz);
        flat::peg(V::new(px, py - 0.1, pz), V::new(px, py + 1.15, pz), 0.34, 0.28, 8, rgb(0x888f86));
        flat::ball(V::new(px, py + 1.32, pz), 0.20, rgb(0x677270).lerp(rgb(0xffd94a), lit));
    }
}

fn draw_plain_mother(enc: &Encounters, t: f32) {
    let glow = enc.water_mother_glow;
    let (x, z) = SANCTUARY_POOL;
    let breathe = (t * 1.8).sin() * 0.05;
    let lift = MOTHER_LIFT * smooth(0.0, 1.0, enc.water_mother_rise);
    let c = V::new(x, WATER_LEVEL + 0.92 + lift + breathe, z);
    let deep = rgb(0x289fc8).lerp(rgb(0x4ddcf0), glow);
    let body = rgb(0x5ad4ef).lerp(rgb(0x96f7ff), glow);
    let pearl = rgb(0xe8fdff);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0 + t * 0.25;
        let y = WATER_LEVEL + 0.18 + 0.04 * (t * 2.0 + i as f32).sin();
        flat::ball(V::new(x + a.cos() * 1.05, y, z + a.sin() * 1.05), 0.44, deep);
    }
    flat::ball(c, 0.98 + breathe * 0.35, body);
    flat::ball(c + V::new(0., 0.95, 0.), 0.76, body);
    flat::ball(c + V::new(0., 1.62, 0.), 0.42, rgb(0xc8fbff));
    flat::ball(c + V::new(0., 2.04 + breathe * 0.6, 0.), 0.22, pearl);
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + enc.water_mother_spin;
        let hy = c.y + 1.32 + 0.12 * (t * 2.0 + i as f32 * 1.1).sin();
        flat::ball(V::new(x + a.cos() * 0.96, hy, z + a.sin() * 0.96), 0.12, pearl);
    }
    for sx in [-0.30_f32, 0.30] {
        flat::pill(c + V::new(sx, 0.95, 0.70), 0.09, 0.09, 0.077, rgb(0x0b263d));
    }
}

fn draw_plain_droplet(s: &WaterSpriteState, t: f32, up: f32) {
    let c = V::new(0., 0.32, 0.);
    let body = if s.bonus_crown { rgb(0x5ef0ff) } else { rgb(0x3ad5f7) };
    let (sy, cy) = s.yaw.sin_cos();
    let fwd = V::new(cy, 0., sy);
    let right = V::new(-sy, 0., cy);
    let (wide, tall) = figure(s, up);
    let at = |p: V| V::new(s.x + p.x * wide, s.y + p.y * tall, s.z + p.z * wide);
    let egg = |p: V, r: f32, col: Color| flat::egg(at(p), r * wide, r * tall, col);
    egg(c, 0.28, body);
    egg(c + V::new(0., 0.24, 0.), 0.14, rgb(0x9ff6ff));
    for side in [-0.09_f32, 0.09] {
        let eye = c + fwd * 0.24 + right * side + V::new(0., 0.03, 0.);
        flat::pill(at(eye), 0.040 * wide, 0.040 * tall, 0.034 * tall, rgb(0x0b2a42));
    }
    if s.bonus_crown {
        egg(c + V::new(0., 0.44 + (t * 4.0).sin() * 0.03, 0.), 0.09, rgb(0xffd94a));
    }
}

/// The seats of those who are home, brightest first, so that they light up one after another round the ring.
pub fn brightest<const N: usize>(seats: impl Iterator<Item = f32>) -> [f32; N] {
    let mut all: Vec<f32> = seats.collect();
    all.sort_by(|a, b| b.total_cmp(a));
    std::array::from_fn(|i| all.get(i).copied().unwrap_or(0.0))
}

const _: () = assert!(SPRITE_GOAL == 12, "the curb has twelve sockets");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hop_never_jerks() {
        let step = 1.0 / 60.0 / HOP_SECS;
        for k in 0..600 {
            let (a, b) = (hop(k as f32 * step), hop((k + 1) as f32 * step));
            assert!((a.height - b.height).abs() * HOP_HEIGHT < 0.05 && (a.tall - b.tall).abs() < 0.12, "hop {}", k as f32 * step);
            assert!(b.height >= 0.0 && (0.80..1.12).contains(&b.tall));
            assert!((swim_height(&a, 1.0) - swim_height(&b, 1.0)).abs() < 0.06);
        }
    }

    #[test]
    fn the_crown_stays_on_the_head_of_a_droplet_however_it_is_pressed() {
        let mut enc = Encounters::new();
        enc.sprites.iter_mut().for_each(|s| s.rescued = true);
        for tick in 0..240 {
            enc.step_sanctuary(1.0 / 60.0, (0.0, 0.3, 30.0));
            let all: Vec<Part> = parts(&enc).collect();
            let crowns = all.iter().enumerate().filter(|(_, p)| p.kind == PropKind::SpriteCrown);
            let mut seen = 0;
            for (i, crown) in crowns {
                let body = &all[i - 1];
                assert_eq!(body.kind, PropKind::WaterSprite, "it is drawn right after the one who wears it");
                let up = (crown.at.y - body.at.y) / body.scale.y;
                assert!((up - CROWN_AT[1]).abs() < 1e-3 && crown.turn.y == body.turn.y + CROWN_TURN, "tick {tick}: {up}");
                assert!((crown.at.x - body.at.x).hypot(crown.at.z - body.at.z) < 0.06);
                seen += 1;
            }
            assert!(seen == if enc.sprites[4].up() > 0.0 { 3 } else { 0 }, "tick {tick}: {seen} crowns");
        }
    }
}
