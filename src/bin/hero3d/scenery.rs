//! Scenery of Chapter 1 whose models are made for one place: the steps up to the spring (#40), the bridges (#44, #48),
//! the stone pillars (#45), the landing stage (#49), the gates of the ice slalom and the crystal that starts it (#47,
//! #61), the posts of the sluices (#51), shelters from the wind (#46), columns of basalt (#42), old walls (#54), drifts
//! of silvergrass (#53), the pines (#35, #38, #41), the hollow tree that a lane leads through (#59), and the models of
//! what stands here and there beside the lanes (#50, #55, #63, #65).
//!
//! `placements` says where all of it stands, `solids` what of it Hero bumps into or walks on, and `screens` what of it
//! can hide him. Whatever moves is drawn by `works`.
use super::{
    pose::{Frame, Posed},
    scene::{smooth, terrain, Rng, CREEK_WATER_LEVEL},
    works,
    world_spec::{
        valley_paths::{Verge, BOWL_CENTER},
        verges::{landmarks, sight_limit, VergeKind, VergePiece},
        world_spec, Flight, PlatformKind, SolidPlatform, TrailKind, TrailSeg, BIOME_FOOTHILL_MAX_Y, BIOME_ICE_START_Y, BIOME_SNOW_START_Y,
        CAMERA_SIDE, FLIGHT_FREE, FLIGHT_HALF,
    },
    wpe::{off_lane_spot_among, prop_spec, Crown, PropKind, PropPlacement, SolidCollider, SolidShape},
};
use raylib_sys::{Matrix, Vector3 as V};
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    sync::OnceLock,
};

const GOLDEN: f32 = 2.399_963;

fn put(kind: PropKind, at: V, turn: f32, scale: [f32; 3]) -> PropPlacement {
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

impl PropPlacement {
    /// Lets it follow that share of the slope it stands on: its foot does, the rest still grows straight up from it.
    fn leaning(self, share: f32) -> Self {
        let r = (0.5 * self.cull_radius).max(0.4);
        let rise = |dx: f32, dz: f32| (terrain(self.x + dx, self.z + dz) - terrain(self.x - dx, self.z - dz)) / (2.0 * r);
        Self { leans: [rise(r, 0.0) * share, rise(0.0, r) * share], ..self }
    }

    /// One of many: each has a slightly different hue.
    fn varied(self, k: usize) -> Self {
        let (light, warm) = ((k as f32 * 0.618).fract() - 0.5, (k as f32 * 0.414 + 0.3).fract() - 0.5);
        Self { tint: [1.0 + 0.10 * light + 0.05 * warm, 1.0 + 0.10 * light, 1.0 + 0.10 * light - 0.05 * warm], ..self }
    }

    pub fn matrix(&self) -> Matrix {
        let at = V::new(self.x, self.y, self.z);
        let [tilt, turn, roll] = self.rot;
        let mut frame = Frame::turned(at, [tilt, turn, roll]);
        for axis in [&mut frame.x, &mut frame.z] {
            axis.y += self.leans[0] * axis.x + self.leans[1] * axis.z;
        }
        Posed::new(self.kind, frame, self.cull_radius).sized(self.scale[0], self.scale[1], self.scale[2]).matrix()
    }
}

/// Everything here, given what stands already.
pub fn placements(there: &[PropPlacement]) -> Vec<PropPlacement> {
    let mut all: Vec<PropPlacement> = Vec::with_capacity(560);
    all.extend(stairs());
    all.extend(saddle_bridges());
    all.extend(root_bridge());
    all.extend(pillars());
    all.push(landing_stage());
    all.extend(slalom());
    all.extend(sluices());
    let (at, turn, size) = works::forks_stand();
    all.push(put(PropKind::WheelForks, at, turn, size));
    all.extend(shelters());
    all.push(put(PropKind::RootCitadel, V::new(CITADEL_AT.0, CITADEL_FOOT, CITADEL_AT.1), 0.0, [1.0; 3]));
    all.extend(world_spec().verges.iter().enumerate().filter_map(|(k, v)| verge_model(k, v)));

    // What is only there for the eye looks for a free place among all that.
    let mut taken = landmarks(world_spec());
    taken.extend(there.iter().chain(&all).filter(|p| p.kind != PropKind::StairFlight).map(|p| (p.x, p.z, room(p))));
    for kind in [ring_of_ruins, buttresses, lane_ruins, pines, silvergrass] {
        let more = kind(&taken);
        taken.extend(more.iter().map(|p| (p.x, p.z, room(p))));
        all.extend(more);
    }
    all
}

/// Places that are taken, as `(x, z, radius)`.
type Taken = [(f32, f32, f32)];

/// Radius of the ground that others leave to it.
fn room(p: &PropPlacement) -> f32 {
    use PropKind::*;
    let wide = p.scale[0].max(p.scale[2]);
    wide * match p.kind {
        CanopyTree => 2.9,
        CliffTree => 1.0,
        CliffButtress => 1.7,
        MossyBoulder | Monolith | WheelForks => 1.0,
        RuinWall | SnowWall | Arch => 2.0,
        SaddleBridge | MossDock | RootBridge => 2.4,
        RootCitadel => 9.0,
        HedgeShrub => 2.4,
        DustedPine | SnowPine | GreenPine => 1.5,
        _ => 0.7,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Steps up to the spring (#40)
// ---------------------------------------------------------------------------------------------------------------------

/// Height of its uppermost tread in the model, how long the model is, and how much taller it is made: its foot goes down
/// into the last tread of the flight below, so that no ground shows between them.
const TREAD_LAST: f32 = 1.595;
const FLIGHT_LONG: f32 = 2.602;
const FLIGHT_TALL: f32 = 1.075;
/// How far it reaches under the lowest tread of the next flight.
const FLIGHT_UNDER: f32 = 0.08;
/// Hero walks up a ramp that touches the front edge of every tread; it begins that far before the first one.
const RAMP_BEFORE: f32 = 0.30;
/// How high the walls beside the steps stand over that ramp.
const WALL_TALL: f32 = 0.20;

fn stairs() -> impl Iterator<Item = PropPlacement> {
    world_spec().flights.iter().enumerate().map(|(k, f)| {
        let (s, c) = f.yaw.sin_cos();
        let long = f.run + FLIGHT_UNDER;
        let at = V::new(f.x + c * long * 0.5, f.y + f.rise - TREAD_LAST * FLIGHT_TALL, f.z + s * long * 0.5);
        put(PropKind::StairFlight, at, (-c).atan2(-s), [1.0, FLIGHT_TALL, long / FLIGHT_LONG]).varied(k)
    })
}

/// Height over the foot of `f` of what Hero walks on, `up` metres from its front edge and `aside` its middle.
pub fn ramp(run: f32, rise: f32, up: f32, aside: f32) -> Option<f32> {
    if aside > FLIGHT_HALF || !(-RAMP_BEFORE..run + 0.25).contains(&up) {
        return None;
    }
    let walls = WALL_TALL * smooth(FLIGHT_FREE - 0.32, FLIGHT_FREE, aside) * smooth(-RAMP_BEFORE, 0.1, up);
    Some((rise / run * (up + RAMP_BEFORE)).clamp(0.0, rise) + walls)
}

fn flight_solid(f: &Flight) -> SolidCollider {
    SolidCollider {
        x: f.x,
        z: f.z,
        base_y: f.y,
        top_y: f.y + f.rise + WALL_TALL,
        shape: SolidShape::Flight { run: f.run, rise: f.rise, yaw: f.yaw },
        walkable_top: true,
        step_up: true,
        material: prop_spec(PropKind::StairFlight).material,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Bridges (#44, #48)
// ---------------------------------------------------------------------------------------------------------------------

/// Height of the planks over the lowest point of the model, half its length, and where its railings stand.
const SADDLE_DECK: f32 = 0.636;
const SADDLE_HALF: f32 = 5.50;
const SADDLE_WIDE: f32 = 1.13;
const SADDLE_RAIL: f32 = 1.53;
/// The logs under it: how large they are against the shortcut log, and how far from its ends and its middle.
const POST_SIZE: f32 = 0.35;
const POST_FROM_END: f32 = 0.60;
const POST_ASIDE: f32 = 1.50;
/// Length of that log, and how high its axis lies in the model.
const LOG_LONG: f32 = 10.917;
const LOG_AXIS: f32 = 0.83;

fn is_saddle(p: &&SolidPlatform) -> bool {
    p.kind == PlatformKind::LogBridge && p.unlock_id == 0
}

fn on_deck(p: &SolidPlatform, u: f32, v: f32) -> (f32, f32) {
    let (s, c) = p.yaw.sin_cos();
    (p.x + c * u - s * v, p.z + s * u + c * v)
}

fn saddle_bridges() -> impl Iterator<Item = PropPlacement> {
    world_spec().platforms.iter().filter(is_saddle).enumerate().flat_map(|(k, p)| {
        let at = V::new(p.x, p.top_y - SADDLE_DECK, p.z);
        let bridge = put(PropKind::SaddleBridge, at, FRAC_PI_2 - p.yaw, [SADDLE_WIDE, 1.0, p.rx / SADDLE_HALF]).varied(k);
        let posts = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].into_iter().enumerate().map(move |(i, (u, v))| {
            // Upright, its sawn end carries the bridge; each is turned round its own axis by another angle.
            let (x, z) = on_deck(p, u * (p.rx - POST_FROM_END), v * POST_ASIDE);
            let spin = (4 * k + i) as f32 * GOLDEN;
            let (s, c) = spin.sin_cos();
            let off = LOG_AXIS * POST_SIZE;
            let middle = p.top_y - SADDLE_DECK + 0.06 - 0.5 * LOG_LONG * POST_SIZE;
            let post = put(PropKind::ShortcutLog, V::new(x + off * s, middle, z + off * c), 0.0, [POST_SIZE; 3]);
            PropPlacement { rot: [-FRAC_PI_2, 0.0, spin], cull_radius: 1.0, ..post }.varied(i)
        });
        std::iter::once(bridge).chain(posts)
    })
}

/// The hanging bridge is woven of sections, each that long; they are made a little longer and grow into each other.
const SECTION: f32 = 5.0;
const SECTION_LONG: f32 = 1.09;
const ROOT_DECK: f32 = 0.615;
const ROOT_WIDE: f32 = 1.04;
const ROOT_RAIL: f32 = 2.02;

fn root_deck() -> &'static SolidPlatform {
    world_spec().platforms.iter().find(|p| p.kind == PlatformKind::RootBridge).expect("the canyon has a bridge")
}

fn root_bridge() -> impl Iterator<Item = PropPlacement> {
    let p = root_deck();
    let n = (2.0 * p.rx / SECTION).round();
    (0..n as usize).map(move |k| {
        let (x, z) = on_deck(p, (k as f32 + 0.5 - 0.5 * n) * SECTION, 0.0);
        // Every other one is turned round, so that no two in a row look alike.
        let turn = FRAC_PI_2 - p.yaw + if k % 2 == 1 { PI } else { 0.0 };
        put(PropKind::RootBridge, V::new(x, p.top_y - ROOT_DECK, z), turn, [ROOT_WIDE, 1.0, SECTION_LONG]).varied(k)
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Stone pillars (#45), landing stage (#49), slalom gates and crystal (#47, #61), sluices (#51)
// ---------------------------------------------------------------------------------------------------------------------

/// Height of the moss on a pillar, and the radius of its shaft.
const PILLAR_TOP: f32 = 1.862;
const PILLAR_SHAFT: f32 = 1.27;
/// The broad ones on the mountain.
const ROCK_SIZE: f32 = 1.48;

fn is_rock(p: &&SolidPlatform) -> bool {
    p.kind == PlatformKind::RockPillar
}

/// Two drums on each other beside the waterwheel's dock: up there a droplet waits. As `[radius, height]` of each.
const DRUMS: [[f32; 2]; 2] = [[0.85, 0.86], [0.70, 0.90]];

/// Where they stand: middle and the height of the moss on the upper one.
pub fn drums_stand() -> V {
    let (x, z) = world_spec().west_drums;
    let foot = terrain(x, z) - 0.25;
    V::new(x, foot + DRUMS.iter().map(|d| d[1] * PILLAR_TOP).sum::<f32>() - 0.05, z)
}

fn pillars() -> impl Iterator<Item = PropPlacement> {
    let rocks = world_spec().platforms.iter().filter(is_rock).enumerate().map(|(k, p)| {
        let at = V::new(p.x, p.top_y - PILLAR_TOP * ROCK_SIZE, p.z);
        put(PropKind::MossPillar, at, k as f32 * GOLDEN, [ROCK_SIZE; 3]).varied(k)
    });
    let top = drums_stand();
    let mut y = terrain(top.x, top.z) - 0.25;
    let drums = DRUMS.into_iter().enumerate().map(move |(k, [wide, tall])| {
        let drum = put(PropKind::MossPillar, V::new(top.x, y, top.z), 0.7 + k as f32 * GOLDEN, [wide, tall, wide]);
        y += tall * PILLAR_TOP - 0.05;
        drum.varied(k + 2)
    });
    rocks.chain(drums)
}

/// Where Hero waits for the raft.
pub const STAGE_AT: (f32, f32) = (-44.35, 16.45);
const STAGE_SIZE: f32 = 0.60;
/// Height of its planks in the model, and where its corner posts stand.
const STAGE_PLANKS: f32 = 0.70;
const STAGE_POST: (f32, f32) = (1.98, 2.70);

fn landing_stage() -> PropPlacement {
    // The planks lie a hand's breadth over the water.
    let at = V::new(STAGE_AT.0, CREEK_WATER_LEVEL + 0.24 - STAGE_PLANKS * STAGE_SIZE, STAGE_AT.1);
    put(PropKind::MossDock, at, -0.10, [STAGE_SIZE; 3])
}

fn slalom() -> impl Iterator<Item = PropPlacement> {
    // `works` draws the crystal, which lights up; here it only stands in the way.
    let crystal = put(PropKind::IceCrystal, works::crystal_stands(), works::CRYSTAL_TURNED, [1.0; 3]);
    let gates = world_spec().east_slalom_gates.iter().enumerate().map(|(k, &(x, y, z, yaw))| {
        put(PropKind::SlalomGate, V::new(x, y - works::GATE_FEET, z), works::gate_turned(yaw), [1.0; 3]).varied(k)
    });
    gates.chain(std::iter::once(crystal))
}

fn sluices() -> impl Iterator<Item = PropPlacement> {
    (0..2).map(|i| {
        let (at, turn, size) = works::sluice_stands(i);
        put(PropKind::SluiceGate, at, turn, [size; 3]).varied(i)
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Shelters from the wind (#46)
// ---------------------------------------------------------------------------------------------------------------------

/// The gusts come from there, as `(x, z)`.
const WINDWARD: (f32, f32) = (-0.93, 0.37);
/// Its ground plan: middle and half sizes of the wall and of its two arms.
const SNOW_WALL: [([f32; 2], [f32; 2]); 3] = [([0.0, -0.65], [1.45, 0.35]), ([1.5, 0.1], [0.5, 0.9]), ([-1.5, -0.55], [0.5, 0.4])];
/// Those on the rim of the summit, which stand round its middle, and the one before the lane that leads up there.
const SUMMIT_WALLS: [((f32, f32), (f32, f32)); 5] =
    [((143.75, -0.1), (150.0, 0.0)), ((145.05, -3.9), (150.0, 0.0)), ((148.7, -6.15), (150.0, 0.0)), ((153.2, -6.25), (153.4, 0.0)), ((155.3, 3.5), (159.0, 2.5))];

/// Points of a model's own ground plan, as `(x, z)` in the world.
fn plan(at: (f32, f32), turn: f32, size: f32, boxes: &[([f32; 2], [f32; 2])]) -> impl Iterator<Item = (f32, f32)> + '_ {
    let (s, c) = turn.sin_cos();
    boxes.iter().flat_map(move |&([x, z], [hx, hz])| {
        let nine = (0..9).map(|k| ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0));
        nine.map(move |(u, v)| (size * (x + u * hx), size * (z + v * hz))).map(move |(x, z)| (at.0 + x * c + z * s, at.1 - x * s + z * c))
    })
}

/// How uneven the ground is under a model, and how far it keeps off the lanes.
fn lies(at: (f32, f32), turn: f32, size: f32, boxes: &[([f32; 2], [f32; 2])]) -> (f32, f32) {
    let ws = world_spec();
    let (mut low, mut high, mut clear) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY);
    for (x, z) in plan(at, turn, size, boxes) {
        let y = terrain(x, z);
        (low, high) = (low.min(y), high.max(y));
        clear = clear.min(ws.route_render_clearance(x, z));
    }
    (high - low, clear)
}

/// Its hollow side faces that point.
fn facing(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).atan2(to.1 - from.1)
}

/// Beside each of the lanes where the wind blows, a wall on the edge it comes over; more of them on the summit.
fn shelters() -> impl Iterator<Item = PropPlacement> {
    /// Sizes of a wall, how far away it may stand in steps of 15 cm, and how uneven its ground may be: where the lane
    /// leaves no room for a good one, a small one has to do.
    const TRIES: [(&[f32], std::ops::Range<i32>, f32); 2] = [(&[0.80, 0.71, 0.62], 0..11, 1.1), (&[0.71, 0.62, 0.55], 0..15, 1.25)];
    let ws = world_spec();
    let place = move |(x, z): (f32, f32), (sizes, away, slope): (&'static [f32], std::ops::Range<i32>, f32)| {
        let found = sizes.iter().flat_map(|&size| {
            let away = away.clone();
            (0..36).flat_map(move |i| away.clone().map(move |j| (size, i as f32 * TAU / 36.0, 0.9 + 0.15 * j as f32)))
        });
        let found = found.filter_map(|(size, a, away)| {
            let at = (x + a.cos() * away, z + a.sin() * away);
            // The way off the lane: its back is turned there, and the wind should come from there.
            let clear = |dx: f32, dz: f32| ws.route_render_clearance(at.0 + dx, at.1 + dz);
            let (ox, oz) = (clear(0.2, 0.0) - clear(-0.2, 0.0), clear(0.0, 0.2) - clear(0.0, -0.2));
            let steep = ox.hypot(oz).max(1e-3);
            let windward = (ox * WINDWARD.0 + oz * WINDWARD.1) / steep;
            let turn = (-ox).atan2(-oz);
            let (uneven, inner) = lies(at, turn, size, &SNOW_WALL);
            let ramps = ws.platforms.iter().filter(|p| p.kind == PlatformKind::IceRamp);
            let on_ice = ramps.clone().any(|p| plan(at, turn, size, &SNOW_WALL).any(|(x, z)| p.contains_xz(x, z, 0.05)));
            let near = ws.mushrooms.iter().any(|m| (m.x - at.0).hypot(m.z - at.1) < 2.6)
                || [(146.2, -8.75), (157.3, -7.6)].iter().any(|&(px, pz)| (px - at.0).hypot(pz - at.1) < 4.5)
                || ws.wind_toads.iter().any(|t| (t.x - at.0).hypot(t.z - at.1) < 2.8)
                || ws.east_smash_piles.iter().any(|p| (p.x - at.0).hypot(p.z - at.1) < 2.8)
                || ws.east_stone_gates.iter().any(|g| (g.x - at.0).hypot(g.z - at.1) < 4.9)
                || ws.verges.iter().any(|v| (v.x - at.0).hypot(v.z - at.1) < v.reach + 1.8);
            let stands = windward > 0.3 && inner > -1.125 && uneven < slope && !on_ice && !near;
            stands.then_some((1.2 * (1.0 - windward) + 1.1 * uneven + 0.35 * away - 0.6 * inner - 2.2 * size, at, turn, size))
        });
        found.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at, turn, size)| (at, turn, size))
    };
    let lanes = ws.east_wind_shelters.iter().take(8).filter_map(move |&(x, _, z)| TRIES.into_iter().find_map(|t| place((x, z), t)));
    let summit = SUMMIT_WALLS.into_iter().map(|(at, to)| (at, facing(at, to), 1.0));
    lanes.chain(summit).enumerate().map(|(k, (at, turn, size))| {
        put(PropKind::SnowWall, V::new(at.0, terrain(at.0, at.1), at.1), turn, [size; 3]).leaning(0.7).varied(k)
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// The hollow tree (#59)
// ---------------------------------------------------------------------------------------------------------------------

/// The middle of its hollow, and how deep the wall reaches. The model is bent and cut to measure for this place, see
/// `lay_out_citadel` in `tools/scene/parts.py`.
const CITADEL_AT: (f32, f32) = (-151.5, 3.0);
const CITADEL_FOOT: f32 = 4.90;
/// The wall is a piece of a ring: radius of its middle and half its thickness near the ground, and the angles between
/// which it stands, in degrees from its right side towards the back. In front it is open, and between both pieces is the
/// doorway.
const CITADEL_WALL: (f32, f32) = (6.92, 0.52);
const CITADEL_STANDS: [(f32, f32); 2] = [(-20.0, 60.5), (109.0, 195.0)];
/// From its foot: the top of the doorway, and that of the wall, by angle.
const CITADEL_DOOR: f32 = 9.35;
const CITADEL_TOP: [(f32, f32); 4] = [(-20.0, 11.0), (110.0, 11.0), (140.0, 13.8), (195.0, 12.0)];

/// The wall in short straight pieces: angle of its middle, and half its length along the ring.
fn citadel_wall() -> impl Iterator<Item = (f32, f32)> {
    CITADEL_STANDS.into_iter().flat_map(|(from, to)| {
        let n = ((to - from) / 11.0).ceil();
        let half = 0.5 * (to - from) / n;
        (0..n as usize).map(move |k| ((from + (2.0 * k as f32 + 1.0) * half).to_radians(), CITADEL_WALL.0 * half.to_radians().tan()))
    })
}

/// Whether something that wide would stand in the wall of the hollow tree or among its roots.
pub fn in_citadel_wall(x: f32, z: f32, reach: f32) -> bool {
    let (dx, dz) = (x - CITADEL_AT.0, CITADEL_AT.1 - z);
    let angle = (dz.atan2(dx).to_degrees() + 90.0).rem_euclid(360.0) - 90.0;
    let slack = (reach / CITADEL_WALL.0).to_degrees();
    let away = dx.hypot(dz) - CITADEL_WALL.0;
    (-0.9 - reach..1.7 + reach).contains(&away) && CITADEL_STANDS.iter().any(|&(from, to)| (from - slack..to + slack).contains(&angle))
}

/// What of it hides Hero: the wall, which leans inwards further up, and the wood over the doorway.
fn citadel_screens() -> &'static [([f32; 3], [f32; 3])] {
    static SCREENS: OnceLock<Vec<([f32; 3], [f32; 3])>> = OnceLock::new();
    SCREENS.get_or_init(|| {
        let upright = |a: f32, along: f32, radius: f32, from: f32, to: f32| {
            let (s, c) = a.sin_cos();
            let half = |across: f32, along_it: f32| 0.55 * across.abs() + along * along_it.abs();
            ([c * radius, 0.5 * (from + to), -s * radius], [half(c, s), 0.5 * (to - from), half(s, c)])
        };
        let top = |a: f32| {
            let (a, k) = (a.to_degrees(), CITADEL_TOP.iter().position(|t| a.to_degrees() < t.0).unwrap_or(CITADEL_TOP.len() - 1).max(1));
            let ((a0, y0), (a1, y1)) = (CITADEL_TOP[k - 1], CITADEL_TOP[k]);
            y0 + (y1 - y0) * ((a - a0) / (a1 - a0)).clamp(0.0, 1.0)
        };
        let walls = citadel_wall().flat_map(|(a, along)| [upright(a, along, CITADEL_WALL.0, 0.0, 6.5), upright(a, along, CITADEL_WALL.0 - 0.5, 6.5, top(a))]);
        let lintel = (0..4).map(|k| upright((67.0 + 12.0 * k as f32).to_radians(), 0.75, CITADEL_WALL.0 - 0.5, CITADEL_DOOR, 10.8));
        walls.chain(lintel).collect()
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// What stands here and there beside the lanes (#50, #55, #63, #65)
// ---------------------------------------------------------------------------------------------------------------------

/// Whether pieces of this kind are models; the others are shaped by `verge_shapes`.
pub fn has_model(kind: VergeKind) -> bool {
    matches!(kind, VergeKind::Thicket | VergeKind::Stump | VergeKind::Reeds | VergeKind::Snowed)
}

fn verge_model(k: usize, v: &VergePiece) -> Option<PropPlacement> {
    let own = |n: u32| (v.seed >> n & 255) as f32 / 255.0;
    let (kind, turn, wide, tall, leans) = match v.kind {
        VergeKind::Thicket => (PropKind::HedgeShrub, -v.yaw, v.reach / 1.383, v.height / 1.072, 0.90),
        VergeKind::Stump => (PropKind::TrailStump, -v.yaw, v.reach / 0.72, v.height / 0.718, 0.75),
        VergeKind::Reeds => (PropKind::Cattails, -v.yaw, v.height / 2.161, v.height / 2.161, 0.40),
        VergeKind::Snowed => (PropKind::SnowBoulder, -v.yaw, v.parts()[0].r / 0.74, v.height / 1.143, 0.85),
        _ => return None,
    };
    let (across, along) = (0.93 + 0.14 * own(3), 0.93 + 0.14 * own(11));
    let at = V::new(v.x, terrain(v.x, v.z), v.z);
    Some(put(kind, at, turn, [wide * across.min(1.0), tall, wide * along.min(1.0)]).leaning(leans).varied(k))
}

// ---------------------------------------------------------------------------------------------------------------------
// Basalt (#42), old walls (#54), silvergrass (#53), pines (#35, #38, #41)
// ---------------------------------------------------------------------------------------------------------------------

fn buttresses(taken: &Taken) -> Vec<PropPlacement> {
    let ws = world_spec();
    // On the inner side of the lanes up the mountain, where the slope rises behind them …
    let mountain = ws.mountain_layers.iter().filter(|cp| cp.layer % 2 == 0 && cp.layer < 17).map(|cp| {
        let (px, pz) = (cp.end[0], cp.end[2]);
        let d = (px - 150.0).hypot(pz).max(1.0);
        (px - (px - 150.0) / d * 5.0, pz - pz / d * 5.0)
    });
    // … at the cliff beside the north gate and along the western ridge.
    let others = [(-7.6, -36.0), (8.4, -33.0), (-160.0, -30.0), (-176.0, -52.0), (-190.0, -46.0), (-140.0, -38.0), (-204.0, -50.0)];
    let mut found: Vec<PropPlacement> = Vec::new();
    for (k, (x, z)) in mountain.chain(others).enumerate() {
        let size = 0.88 + 0.30 * (k as f32 * 0.618).fract();
        let among: Vec<_> = taken.iter().copied().chain(found.iter().map(|p| (p.x, p.z, room(p)))).collect();
        let tall = size * (0.88 + 0.34 * (k as f32 * 0.414).fract());
        // Its foot goes down to the lowest ground around, and still its head looks out of the slope behind it; its moss is
        // green, so none stand in the snow.
        let suits = |x, z| lies((x, z), 0.0, size, &[([0.0; 2], [1.2; 2])]).0 < 2.74 * tall - 0.8 && terrain(x, z) < BIOME_SNOW_START_Y - 2.0;
        let Some((x, z)) = off_lane_spot_among(x, z, 1.75 * size, Crown { height: 2.6, radius: 1.3 }, 0.6, &among, suits) else { continue };
        found.push(put(PropKind::CliffButtress, V::new(x, terrain(x, z), z), k as f32 * GOLDEN, [size, tall, size]).varied(k));
    }
    found
}

/// Radius of the circle that the old walls stand on: the bend of the model.
const RUIN_BEND: f32 = 14.8;
const RUIN_PLAN: [([f32; 2], [f32; 2]); 1] = [([0.0, 0.07], [2.15, 0.45])];

/// What is left of the wall round the stone bowl: its northern half and its sides, away from both ways in.
fn ring_of_ruins(taken: &Taken) -> Vec<PropPlacement> {
    let step = 2.0 * (2.18 / RUIN_BEND).asin();
    let ways = [58.0_f32, 276.5].map(f32::to_radians);
    (0..(TAU / step) as usize)
        .filter_map(|k| {
            let a = PI + 0.10 + k as f32 * step;
            let (s, c) = a.sin_cos();
            let off = |way: f32| (a - way + PI).rem_euclid(TAU) - PI;
            let at = (BOWL_CENTER.0 + c * RUIN_BEND, BOWL_CENTER.1 + s * RUIN_BEND);
            let turn = facing(at, BOWL_CENTER);
            let (uneven, clear) = lies(at, turn, 1.0, &RUIN_PLAN);
            // Towards the camera it would hide the bowl; here and there it has fallen down for good.
            let stands = s < 0.55 && ways.iter().all(|&w| off(w).abs() > 0.26) && clear > 0.25 && uneven < 1.1 && k % 7 != 3 && is_free(taken, at, 2.0);
            let tall = 0.86 + 0.30 * (k as f32 * 0.618).fract();
            stands.then(|| put(PropKind::RuinWall, V::new(at.0, terrain(at.0, at.1), at.1), turn, [1.0, tall, 1.0]).leaning(0.55).varied(k))
        })
        .collect()
}

/// A lane of the north-western wing, cut into steps of about a metre: point, way out to the right of it, and its half
/// width.
fn meadow_lanes() -> impl Iterator<Item = (&'static TrailSeg, usize, usize)> {
    let lanes = world_spec().trails.iter().filter(|t| t.kind == TrailKind::NwSilvergrass && t.walkable && t.length_2d() > 2.0);
    lanes.flat_map(|t| {
        let steps = t.length_2d().round() as usize;
        (0..steps).map(move |k| (t, k, steps))
    })
}

/// The point `out` metres beyond the edge of a lane, on its right side or, for `side < 0`, on its left; and the way out.
fn beside(t: &TrailSeg, k: usize, steps: usize, side: f32, out: f32) -> ((f32, f32), (f32, f32)) {
    let u = (k as f32 + 0.5) / steps as f32;
    let (dx, dz) = ((t.bx - t.ax) / t.length_2d(), (t.bz - t.az) / t.length_2d());
    let way = (-dz * side, dx * side);
    let away = t.hw + out;
    ((t.ax + (t.bx - t.ax) * u + way.0 * away, t.az + (t.bz - t.az) * u + way.1 * away), way)
}

fn is_free(taken: &Taken, (x, z): (f32, f32), r: f32) -> bool {
    let verges = world_spec().verges.iter().map(|v| (v.x, v.z, v.reach * 0.9));
    taken.iter().copied().chain(verges).all(|(tx, tz, tr)| (x - tx).hypot(z - tz) >= tr + r)
}

/// More of the old walls, behind the lanes that lead up to the bowl and on from it.
fn lane_ruins(taken: &Taken) -> Vec<PropPlacement> {
    let ws = world_spec();
    let mut found: Vec<PropPlacement> = Vec::new();
    let mut since = 0.0;
    for (t, k, steps) in meadow_lanes().filter(|(t, ..)| t.verge == Verge::Ruins) {
        since += 1.0;
        if since < 17.0 {
            continue;
        }
        let side = if t.bx > t.ax { -1.0 } else { 1.0 };
        for out in [0.75, 1.15, 1.6] {
            let (at, way) = beside(t, k, steps, side, out);
            let turn = (-way.0).atan2(-way.1);
            let (uneven, clear) = lies(at, turn, 1.0, &RUIN_PLAN);
            let behind = way.0 * CAMERA_SIDE.0 + way.1 * CAMERA_SIDE.1 < -0.25;
            if behind && clear > 0.20 && uneven < 0.45 && ws.camera_sees_ground(at.0, at.1, 1.2) && is_free(taken, at, 2.35) {
                let n = found.len();
                let tall = 0.72 + 0.34 * (n as f32 * 0.618).fract();
                found.push(put(PropKind::RuinWall, V::new(at.0, terrain(at.0, at.1), at.1), turn, [1.0, tall, 1.0]).leaning(0.6).varied(n + 3));
                since = 0.0;
                break;
            }
        }
    }
    found
}

/// Silvergrass closes in on the lanes of the north-western wing in drifts of a few clumps.
fn silvergrass(taken: &Taken) -> Vec<PropPlacement> {
    let ws = world_spec();
    let mut rng = Rng(0x53ab_19c7);
    let mut found: Vec<PropPlacement> = Vec::new();
    let mut wait = 3.0;
    for (t, k, steps) in meadow_lanes() {
        wait -= 1.0;
        if wait > 0.0 {
            continue;
        }
        let first = found.len();
        let side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let clumps = 3 + (rng.next() * 3.9) as usize;
        for side in [side, -side] {
            for _ in 0..clumps * 3 {
                let size = rng.range(0.72, 1.12);
                let (at, _) = beside(t, k, steps, side, 0.75 + 2.6 * rng.next());
                let at = (at.0 + rng.range(-2.4, 2.4), at.1 + rng.range(-2.4, 2.4));
                let ground = terrain(at.0, at.1);
                // Hero is seen through its plumes, but not through the leaves at its foot.
                let hidden = ground + 1.45 * size > sight_limit(ws, at.0, at.1, 0.3, f32::INFINITY);
                let near = found.iter().any(|p| (p.x - at.0).hypot(p.z - at.1) < 0.78 * (size + p.scale[0]));
                let uneven = lies(at, 0.0, size, &[([0.0; 2], [0.45; 2])]).0;
                let grows = ws.route_render_clearance(at.0, at.1) > 0.72 * size && uneven < 0.7 && ws.water_at(at.0, at.1).is_none();
                if hidden || near || !grows || !ws.camera_sees_ground(at.0, at.1, 0.5) || !is_free(taken, at, 0.75 * size) {
                    continue;
                }
                let n = found.len();
                found.push(put(PropKind::Silvergrass, V::new(at.0, ground, at.1), n as f32 * GOLDEN, [size, size * rng.range(0.90, 1.08), size]).leaning(0.7).varied(n));
                if found.len() - first >= clumps {
                    break;
                }
            }
            if found.len() > first {
                break;
            }
        }
        wait = if found.len() > first { rng.range(11.0, 26.0) } else { 2.0 };
    }
    found
}

/// Which pine grows at that height: green ones up to the snow line, then dusted ones, and on the summit those that
/// stand deep in snow.
fn pine_at(y: f32) -> PropKind {
    if y >= BIOME_ICE_START_Y {
        PropKind::SnowPine
    } else if y >= BIOME_SNOW_START_Y - 8.0 {
        PropKind::DustedPine
    } else {
        PropKind::GreenPine
    }
}

/// Pines on the mountain and at its foot, 4.4 to 6.8 m tall.
fn pines(taken: &Taken) -> Vec<PropPlacement> {
    const CROWN: Crown = Crown { height: 3.4, radius: 1.1 };
    let ws = world_spec();
    let mut rng = Rng(83417);
    let mut found: Vec<PropPlacement> = Vec::new();
    let mut plant = |x: f32, z: f32, tall: f32, beside_lanterns: bool| {
        let among: Vec<_> = taken.iter().copied().chain(found.iter().map(|p| (p.x, p.z, room(p)))).collect();
        // Not on the edge of a ledge, and keep wide branches clear of nearby pines, canopy trees & buttresses.
        let suits = |x, z| {
            lies((x, z), 0.0, 1.0, &[([0.0; 2], [0.42; 2])]).0 < 0.6
                && found.iter().all(|p| (x - p.x).hypot(z - p.z) >= 4.2)
                && taken.iter().all(|&(tx, tz, tr)| (x - tx).hypot(z - tz) >= tr + 2.3)
        };
        let Some((x, z)) = off_lane_spot_among(x, z, 0.9, CROWN, 0.7, &among, suits) else { return };
        if !beside_lanterns && ws.lanterns.iter().any(|l| (x - l.x).hypot(z - l.z) < 9.5) {
            return;
        }
        let (y, k) = (terrain(x, z), found.len());
        let size = tall / prop_spec(pine_at(y)).bounds_m[1];
        found.push(put(pine_at(y), V::new(x, y, z), k as f32 * GOLDEN, [size; 3]).varied(k));
    };
    // Now on the inner side of the lanes round the mountain, now on the outer one; on both where the snow begins
    for (idx, cp) in ws.mountain_layers.iter().enumerate() {
        let [px, py, pz] = cp.end;
        let (s, c) = pz.atan2(px - 150.0).sin_cos();
        if matches!(pine_at(py), PropKind::DustedPine | PropKind::SnowPine) && cp.layer < 22 {
            for side in [5.8, -5.8] {
                plant(px + c * side, pz + s * side, rng.range(4.6, 6.4), false);
            }
            continue;
        }
        if idx % 2 == 1 || cp.layer == 22 {
            continue;
        }
        let side = if idx % 4 == 0 { 5.8 } else { -5.8 };
        plant(px + c * side, pz + s * side, rng.range(4.4, 6.7), false);
        if py < BIOME_FOOTHILL_MAX_Y {
            plant(px - c * side * 1.3, pz - s * side * 1.3, rng.range(4.4, 6.0), false);
        }
    }
    // A few already grow where the way to the mountain begins …
    for (x, z, tall) in [(33.0, -9.0, 5.1), (37.0, 13.0, 6.1), (43.0, -12.5, 4.6), (47.0, 9.5, 5.4)] {
        plant(x, z, tall, true);
    }
    // … and two frame the summit, right behind its walls.
    for (x, z, tall) in [(146.2, -8.75, 6.6), (157.3, -7.6, 5.6)] {
        found.push(put(PropKind::SnowPine, V::new(x, terrain(x, z), z), x, [tall / prop_spec(PropKind::SnowPine).bounds_m[1]; 3]).varied(found.len()));
    }
    found
}

// ---------------------------------------------------------------------------------------------------------------------
// What Hero bumps into, and what hides him
// ---------------------------------------------------------------------------------------------------------------------

/// A box of a model, upright: its middle, half sizes and height, all in the model's own metres.
fn block(p: &PropPlacement, [x, z]: [f32; 2], [hx, hz]: [f32; 2], from: f32, to: f32) -> SolidCollider {
    let (s, c) = p.rot[1].sin_cos();
    let (x, z) = (x * p.scale[0], z * p.scale[2]);
    let (wx, wz) = (x * c + z * s, z * c - x * s);
    let foot = p.y + p.leans[0] * wx + p.leans[1] * wz;
    SolidCollider {
        x: p.x + wx,
        z: p.z + wz,
        base_y: foot + from * p.scale[1],
        top_y: foot + to * p.scale[1],
        shape: SolidShape::Obb { hx: hx * p.scale[0], hz: hz * p.scale[2], yaw: p.rot[1] },
        walkable_top: false,
        step_up: false,
        material: prop_spec(p.kind).material,
    }
}

fn post(p: &PropPlacement, (x, z): (f32, f32), radius: f32, base_y: f32, top_y: f32) -> SolidCollider {
    SolidCollider { x, z, base_y, top_y, shape: SolidShape::Cylinder { radius }, walkable_top: false, step_up: false, material: prop_spec(p.kind).material }
}

/// The steps up to the spring.
pub fn stair_solids() -> impl Iterator<Item = SolidCollider> {
    world_spec().flights.iter().map(flight_solid)
}

/// What Hero bumps into or walks on of a model that `placements` has put there; `None` if its kind needs no rule of its
/// own.
pub fn solids(p: &PropPlacement) -> Option<Vec<SolidCollider>> {
    let wide = p.scale[0];
    Some(match p.kind {
        // `stair_solids` has the steps; hedges, stumps and snowed-in boulders are `verge_posts`.
        PropKind::StairFlight | PropKind::HedgeShrub | PropKind::TrailStump | PropKind::SnowBoulder => Vec::new(),
        // The planks themselves are decks of `world_spec`.
        PropKind::SaddleBridge => [-1.0, 1.0].map(|v| block(p, [v * SADDLE_RAIL, 0.0], [0.10, 5.0], SADDLE_DECK, 1.35)).to_vec(),
        PropKind::RootBridge => [-1.0, 1.0].map(|v| block(p, [v * ROOT_RAIL, 0.0], [0.09, 0.5 * SECTION / SECTION_LONG], ROOT_DECK, 1.33)).to_vec(),
        PropKind::ShortcutLog => {
            let half = 0.5 * LOG_LONG * p.scale[2];
            let (s, c) = p.rot[2].sin_cos();
            let off = LOG_AXIS * wide;
            vec![post(p, (p.x - off * s, p.z - off * c), 0.76 * wide, p.y - half, p.y + half)]
        }
        PropKind::MossPillar => {
            // Hero steps up onto the broad ones from the slope beside them.
            let steps = world_spec().platforms.iter().filter(is_rock).any(|q| (q.x - p.x).hypot(q.z - p.z) < 0.5);
            let top = p.y + PILLAR_TOP * p.scale[1] - if steps { 0.57 } else { 0.0 };
            vec![SolidCollider { walkable_top: !steps, ..post(p, (p.x, p.z), PILLAR_SHAFT * wide, p.y, top) }]
        }
        PropKind::MossDock => {
            let planks = SolidCollider { walkable_top: true, step_up: true, ..block(p, [0.0, 0.0], [2.42, 3.12], 0.0, STAGE_PLANKS) };
            let corners = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
            let posts = corners.map(|(u, v)| block(p, [u * STAGE_POST.0, v * STAGE_POST.1], [0.22, 0.22], 0.0, 1.24));
            std::iter::once(planks).chain(posts).collect()
        }
        PropKind::SlalomGate => {
            let feet = [-1.35, 1.35].map(|x| block(p, [x, 0.0], [0.0; 2], 0.0, 2.4));
            feet.map(|f| SolidCollider { shape: SolidShape::Cylinder { radius: 0.38 }, ..f }).to_vec()
        }
        // The wheel between them, and their feet
        PropKind::WheelForks => vec![block(p, [0.0; 2], [0.74, 0.22], 0.0, 1.35), block(p, [0.0; 2], [0.12, 0.76], 0.0, 0.90)],
        PropKind::SluiceGate => [-0.9, 0.9].map(|x| block(p, [x, 0.0], [0.41, 0.52], 0.0, 0.87)).to_vec(),
        PropKind::SnowWall => SNOW_WALL.map(|(at, half)| block(p, at, half, 0.0, 1.28)).to_vec(),
        PropKind::RuinWall => vec![SolidCollider { walkable_top: true, ..block(p, [0.0, 0.06], [2.2, 0.30], 0.0, 1.22) }],
        PropKind::CliffButtress => vec![SolidCollider { walkable_top: true, ..post(p, (p.x, p.z), 1.42 * wide, p.y, p.y + 2.74 * p.scale[1]) }],
        PropKind::RootCitadel => {
            let piece = |(a, along): (f32, f32)| SolidCollider {
                shape: SolidShape::Obb { hx: CITADEL_WALL.1, hz: along, yaw: a },
                ..post(p, (p.x + a.cos() * CITADEL_WALL.0, p.z - a.sin() * CITADEL_WALL.0), 0.0, p.y, p.y + 11.0)
            };
            citadel_wall().map(piece).collect()
        }
        _ => return None,
    })
}

/// Boxes of a model, middle and half sizes in its own metres, behind which Hero is out of sight. Empty: it never hides
/// him, being low, thin or beside all lanes. `None`: how wide it is has to do.
pub fn screens(kind: PropKind) -> Option<&'static [([f32; 3], [f32; 3])]> {
    use PropKind::*;
    Some(match kind {
        Arch => &[([0.0, 1.40, 0.0], [1.90, 1.40, 0.72])],
        ShortcutLog => &[([0.0, 0.83, 0.0], [0.62, 0.62, 5.3])],
        RuinWall => &[([0.0, 0.52, 0.05], [2.0, 0.52, 0.30])],
        SnowWall => &[([0.0, 0.58, -0.70], [1.4, 0.58, 0.30]), ([1.5, 0.55, 0.0], [0.40, 0.55, 0.80])],
        CliffButtress => &[([0.0, 1.30, 0.0], [1.15, 1.40, 1.15])],
        // Only for whoever walks through beneath
        SaddleBridge => &[([0.0, 0.34, 0.0], [1.72, 0.27, 5.5])],
        RootBridge => &[([0.0, 0.40, 0.0], [1.75, 0.20, 2.55])],
        MossPillar => &[([0.0, 0.85, 0.0], [1.0, 0.95, 1.0])],
        // Once it has risen, for whoever wades behind it
        MossDock => &[([0.0, 0.45, 0.0], [2.4, 0.22, 3.0])],
        RootCitadel => citadel_screens(),
        // It turns about its middle.
        Waterwheel => &[([0.0; 3], [0.55, 0.55, 0.18])],
        StairFlight | SlalomGate | SlalomIcicles | SluiceGate | SluiceDisc | TwigJam | WheelForks => &[],
        DewRing | DewRingDrops | ChimePad | ChimeCapstone | IceCrystal => &[],
        Cattails | Silvergrass | HedgeShrub | TrailStump | SnowBoulder => &[],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wpe::{ch1_layout, SOLID_REACH};

    fn all_of(kind: PropKind) -> impl Iterator<Item = &'static PropPlacement> {
        ch1_layout().placements.iter().filter(move |p| p.kind == kind)
    }

    #[test]
    fn pines_and_boulders_wear_the_snow_of_their_height() {
        for kind in [PropKind::GreenPine, PropKind::DustedPine, PropKind::SnowPine] {
            assert!(all_of(kind).count() >= 5, "only {} {kind:?}", all_of(kind).count());
            for p in all_of(kind) {
                assert_eq!(kind, pine_at(terrain(p.x, p.z)), "at ({:.1}, {:.1})", p.x, p.z);
            }
        }
        // What is green stays below the snow, and drifts lie only above its edge.
        use PropKind::*;
        for p in &ch1_layout().placements {
            let y = terrain(p.x, p.z);
            match p.kind {
                HedgeShrub | CliffButtress | Silvergrass | Cattails | TrailStump | RuinWall => assert!(y < BIOME_SNOW_START_Y, "{:?} stands {y:.0} m high", p.kind),
                SnowBoulder | SnowWall => assert!(y >= BIOME_SNOW_START_Y, "{:?} stands {y:.0} m high", p.kind),
                _ => {}
            }
        }
    }

    #[test]
    fn a_wall_stands_beside_every_shelter() {
        for &(x, _, z) in &world_spec().east_wind_shelters {
            // The last one is in the lee of the chime on the summit.
            let away = all_of(PropKind::SnowWall).chain(all_of(PropKind::StoneChime)).map(|p| (p.x - x).hypot(p.z - z)).fold(f32::MAX, f32::min);
            assert!(away < 3.3, "the next wall is {away:.1} m from the shelter at ({x:.1}, {z:.1})");
        }
    }

    #[test]
    fn no_solid_is_larger_than_the_search_for_them() {
        // Hero, or a rolling boulder, adds up to a metre.
        let largest = ch1_layout().solids.iter().map(|c| c.approx_radius()).fold(0.0, f32::max);
        assert!(largest + 1.0 < SOLID_REACH, "{largest:.1} m");
    }
}
