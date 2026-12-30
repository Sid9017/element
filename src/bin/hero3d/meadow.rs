//! The meadow: one closed carpet of long blades over everything green in the valley.
//!
//! A single square of turf is grown once and laid over every cell of ground in view, shifted differently in
//! each, so that no pattern shows. In the vertex shader each blade looks up the height, length, wear and
//! colour of the spot it roots in, then the wind and whatever pushes it aside. The ground below is painted
//! with the very same blades (`carpet`): wherever they stand thinner or end, no flat green shows through.
//! The light tier looks all of that up only once, see `sward.rs`.
use super::{
    brook,
    garden::{noise, Haste, CHUNK_SIZE, CHUNK_STEP},
    gouache::sun_dir,
    gpu::{begin, flush, half, smoothly, view_projection, Frustum, Material, Texels},
    quality,
    scene::{scene, smooth, terrain, Rng, SANCTUARY_POOL},
    tread::{self, Tread},
    world_spec::{world_spec, TrailKind, BIOME_FOOTHILL_MAX_Y, BIOME_MIST_FOREST_MAX_Y, BIOME_SNOW_START_Y, CAMERA_SIDE, FLIGHT_HALF},
};
use raylib_sys::{self as rl, Matrix};
use std::f32::consts::TAU;
use std::ffi::CStr;
use std::sync::Arc;

#[path = "sward.rs"]
mod sward;
pub use sward::Stir;

/// Side of the square of turf, in metres.
const CELL: f32 = 4.0;
/// Cells along one side of a chunk; `uCell` holds them all.
const CELLS: usize = (CHUNK_SIZE / CELL) as usize;
/// Points along one side of a chunk's map: those of its ground mesh, both edges included.
pub const SAMPLES: usize = (CHUNK_SIZE / CHUNK_STEP) as usize + 1;
/// Blades are drawn this far around the camera target; beyond, the painted carpet is all there is to see.
const VIEW: f32 = 34.0;
/// The same in the light tier, where they have shrunk to nothing by then. As in `sward.vert`.
const VIEW_LITE: f32 = 17.0;
/// Direction across the picture, from left to right.
const RIGHT: (f32, f32) = (CAMERA_SIDE.1, -CAMERA_SIDE.0);
/// Ground hidden behind a blade per metre of its height, as the camera looks down.
const HIDES: f32 = 1.34;

const GLSL: &str = include_str!("meadow.glsl");

/// What grows at one spot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Growth {
    /// Length of a middling blade in metres, `0` where none grows.
    pub length: f32,
    /// How trodden the ground is, `0..1`.
    pub worn: f32,
    /// Share of the silvergrass plumes that stand here, `0..1`.
    pub plumes: f32,
}

/// What grows at `(x, z)`, where the ground lies at `y` and falls by `steep` metres per metre. `turf` is that of
/// `WorldSpec`: there it covers steeper ground than elsewhere.
pub fn growth(x: f32, z: f32, y: f32, steep: f32, turf: f32) -> Growth {
    let steep = steep - 0.5 * turf;
    let ws = world_spec();
    let worn = ws.trodden(x, z);
    let pool = (x - SANCTUARY_POOL.0).hypot(z - SANCTUARY_POOL.1);
    let bare = Growth { worn, ..Default::default() };
    if y >= BIOME_SNOW_START_Y || steep >= 1.0 || pool < 5.7 || ws.water_at(x, z).is_some() {
        return bare;
    }
    let clear = ws.route_render_clearance(x, z);
    let stone_steps = |kind| matches!(kind, TrailKind::NorthFinale | TrailKind::MountainIceRamp);
    if clear < 0.0 && stone_steps(ws.sample_trails(x, z).2) {
        return bare;
    }

    // Ankle-high where Hero walks, waist-high beside the lanes.
    const LANE: f32 = 0.42;
    let wild = 0.66 + 0.26 * noise(x * 0.11 + 3.0, z * 0.12 - 9.0);
    let mut length = LANE + (wild - LANE) * smooth(0.05, 0.95, clear);
    let altitude = 1.0
        - 0.10 * smooth(BIOME_FOOTHILL_MAX_Y - 5.0, BIOME_FOOTHILL_MAX_Y + 5.0, y)
        - 0.16 * smooth(BIOME_MIST_FOREST_MAX_Y - 5.0, BIOME_MIST_FOREST_MAX_Y + 5.0, y);
    length *= altitude * (1.0 - smooth(0.86, 1.00, steep)) * (1.0 - smooth(BIOME_SNOW_START_Y - 7.0, BIOME_SNOW_START_Y - 0.5, y));
    length *= smooth(5.7, 6.5, pool);
    if clear > 0.0 {
        length = length.min(sight_limit(x, z, y));
    }
    // Low around whatever Hero has to find.
    let lanterns = ws.lanterns.iter().map(|l| (l.x, l.z, 0.80));
    let mushrooms = ws.mushrooms.iter().map(|m| (m.x, m.z, 0.80));
    let pads = ws.nw_music_pads.iter().chain([&ws.nw_music_center]).map(|p| (p.0, p.1, 1.25));
    let cage = [(ws.nw_cage_pos.0, ws.nw_cage_pos.1, 1.5)];
    for (lx, lz, r) in lanterns.chain(mushrooms).chain(pads).chain(cage) {
        length = length.min(0.20 + 0.9 * smooth(r, r + 1.6, (x - lx).hypot(z - lz)));
    }

    // Drifts of silvergrass close in on the lanes but never grow on them; the north-west wing is full of it.
    let wing = smooth(12.0, 24.0, -x) * smooth(28.0, 40.0, -z);
    let drift = noise(x * 0.16 + 11.3, z * 0.18 - 7.1) * 0.68 + noise(x * 0.48, z * 0.50) * 0.32;
    let least = 0.60 - 0.24 * wing;
    let plumes = smooth(least, least + 0.16, drift)
        * (0.45 + 0.55 * wing)
        * smooth(0.35, 1.0, clear)
        * (1.0 - smooth(7.0, 10.0, clear))
        * (1.0 - smooth(40.0, 48.0, y))
        * (1.0 - smooth(0.50, 0.75, steep));
    Growth { length, worn, plumes }
}

/// How long blades between the camera and a lane may grow without hiding Hero, who is a ball 0.72 m high:
/// from behind them a third of him may be out of sight, no more.
fn sight_limit(x: f32, z: f32, y: f32) -> f32 {
    let ws = world_spec();
    for step in 1..=4 {
        let away = step as f32 * 0.42;
        let (lx, lz) = (x - CAMERA_SIDE.0 * away, z - CAMERA_SIDE.1 * away);
        if ws.route_render_clearance(lx, lz) < -0.1 {
            return (0.25 + away / HIDES + terrain(lx, lz) - y).max(0.16);
        }
    }
    f32::INFINITY
}

/// What grows in one chunk.
pub struct PlotMap {
    corner: [f32; 2],
    base: f32,
    /// At each of its points: height above `base`, length of the grass, how trodden it is (or, below zero, how
    /// full of silvergrass) and how squarely the sun meets it.
    spots: Vec<[f32; 4]>,
    /// `None` where nothing grows.
    cells: [Option<Cell>; CELLS * CELLS],
}

/// What there is in one cell.
#[derive(Clone, Copy)]
struct Cell {
    /// Lowest and highest point of what grows here.
    span: (f32, f32),
    /// Whether any of it is silvergrass.
    silver: bool,
    /// Whether a trail runs through, with pebbles along its rim.
    trail: bool,
}

impl PlotMap {
    /// `ground` gives the height, the steepness, how squarely the sun meets the ground, how far turf covers it and
    /// its relief at each of the chunk's `SAMPLES` × `SAMPLES` points. `None` when nothing grows in the whole chunk.
    pub fn survey(corner: [f32; 2], ground: impl Fn(usize, usize) -> (f32, f32, f32, f32, f32)) -> Option<Self> {
        let [x0, z0] = corner;
        let near = |x: f32, z: f32, r: f32| {
            x > x0 - r && x < x0 + CHUNK_SIZE + r && z > z0 - r && z < z0 + CHUNK_SIZE + r
        };
        // Blades never pierce the slabs laid into the lanes or a deck close above the ground.
        let slabs: Vec<_> = scene().stones.iter().filter(|s| near(s.pose.x, s.pose.z, 1.5)).collect();
        let decks: Vec<_> = world_spec().platforms.iter().filter(|p| near(p.x, p.z, p.rx.max(p.rz) + 1.0)).collect();
        // Nor do they grow through the low walls beside the steps …
        let flights: Vec<_> = world_spec().flights.iter().filter(|f| near(f.x, f.z, f.run + FLIGHT_HALF)).collect();
        let on_steps = |x: f32, z: f32| {
            let within = |(up, aside): (f32, f32), run: f32| up > -0.35 && up < run + 0.35 && aside < FLIGHT_HALF + 0.12;
            flights.iter().any(|f| within(f.place(x, z), f.run))
        };
        // … or swallow what stands beside the lanes.
        let verges: Vec<_> = world_spec().verges.iter().filter(|v| near(v.x, v.z, v.reach + 1.0)).collect();
        let mut spots = Vec::with_capacity(SAMPLES * SAMPLES);
        for j in 0..SAMPLES {
            for i in 0..SAMPLES {
                let (x, z) = (x0 + i as f32 * CHUNK_STEP, z0 + j as f32 * CHUNK_STEP);
                let (y, steep, sun, turf, relief) = ground(i, j);
                let mut spot = growth(x, z, y, steep, turf);
                if slabs.iter().any(|s| (x - s.pose.x).hypot(z - s.pose.z) < s.size[0].max(s.size[1])) {
                    spot.length = spot.length.min(0.05);
                }
                spot.length = verges.iter().fold(spot.length, |length, v| length.min(v.trims(x, z)));
                if on_steps(x, z) || brook::wets(x, z) {
                    spot.length = 0.0;
                }
                for deck in decks.iter().filter(|p| p.contains_xz(x, z, 0.4)) {
                    spot.length = spot.length.min((deck.top_y - deck.thickness - y - 0.1).max(0.0));
                }
                spots.push((y, spot, Self::light(sun, relief)));
            }
        }
        Self::of(corner, spots)
    }

    /// How light the grass is where the sun meets the ground that squarely. As `groundLight` in `grove.frag`: hollows are
    /// darker than crests.
    pub fn light(sun: f32, relief: f32) -> f32 {
        smooth(-0.14, 0.34, sun) * (1.0 + if relief < 0.0 { 0.80 * relief } else { 0.40 * relief })
    }

    /// The same from the height, the growth and the light of each point. `None` when nothing grows in the whole chunk.
    pub fn of(corner: [f32; 2], spots: Vec<(f32, Growth, f32)>) -> Option<Self> {
        if spots.iter().all(|s| s.1.length < 0.03) {
            return None;
        }
        let base = spots.iter().fold(f32::INFINITY, |low, s| low.min(s.0));
        let per_cell = (SAMPLES - 1) / CELLS;
        let cells = std::array::from_fn(|k| {
            let (cx, cz) = (k % CELLS * per_cell, k / CELLS * per_cell);
            let here = || (cz..=cz + per_cell).flat_map(move |j| (cx..=cx + per_cell).map(move |i| j * SAMPLES + i));
            let mut span: Option<(f32, f32)> = None;
            for (y, spot, _) in here().map(|k| spots[k]).filter(|(_, spot, _)| spot.length >= 0.03) {
                let (low, high) = span.unwrap_or((y, y));
                span = Some((low.min(y), high.max(y + spot.length * 1.5)));
            }
            span.map(|span| Cell {
                span,
                silver: here().any(|k| spots[k].1.plumes > 0.0),
                trail: here().any(|k| spots[k].1.worn > 0.0),
            })
        });
        let spots = spots
            .into_iter()
            .map(|(y, spot, sun)| {
                // Plumes stand only where the ground is untrodden: one number tells both.
                let kind = if spot.worn > 0.0 { spot.worn } else { -spot.plumes };
                [y - base, spot.length, kind, sun]
            })
            .collect();
        Some(Self { corner, base, spots, cells })
    }

    pub fn upload(self) -> Plot {
        let texels = || self.spots.iter().map(|spot| spot.map(half)).collect::<Vec<_>>();
        let texture = (!quality::lite()).then(|| Texels::new(&texels(), rl::RL_TEXTURE_WRAP_CLAMP));
        Plot { texture, map: Arc::new(self) }
    }
}

/// The meadow of one chunk, ready to be drawn.
pub struct Plot {
    map: Arc<PlotMap>,
    /// `map` for the shader. The light tier does without.
    texture: Option<Texels>,
}

impl Plot {
    /// The cells of this chunk that are in the picture, nearest first, each as `uCell` wants it.
    fn cells_in(&self, view: &Frustum, focus: (f32, f32)) -> Vec<([f32; 4], Cell)> {
        let PlotMap { corner, cells, .. } = &*self.map;
        let mut found: Vec<(f32, ([f32; 4], Cell))> = Vec::new();
        for (k, cell) in cells.iter().enumerate() {
            let Some(cell) = *cell else { continue };
            let (low, high) = cell.span;
            let (x, z) = (corner[0] + (k % CELLS) as f32 * CELL, corner[1] + (k / CELLS) as f32 * CELL);
            let middle = (x + CELL * 0.5, z + CELL * 0.5);
            if (middle.0 - focus.0).hypot(middle.1 - focus.1) > VIEW {
                continue;
            }
            // Blades lean out of their cell by up to half a metre.
            if view.holds([x - 0.5, low, z - 0.5], [x + CELL + 0.5, high, z + CELL + 0.5]) {
                let [u, v] = shift((x / CELL).round() as i32, (z / CELL).round() as i32);
                found.push((middle.0 * CAMERA_SIDE.0 + middle.1 * CAMERA_SIDE.1, ([x, z, u, v], cell)));
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.into_iter().map(|c| c.1).collect()
    }
}

/// How far the turf is shifted in the cell `(cx, cz)`, as a share of its side.
fn shift(cx: i32, cz: i32) -> [f32; 2] {
    let mut k = (cx as u32).wrapping_mul(374761393) ^ (cz as u32).wrapping_mul(668265263);
    k = (k ^ (k >> 13)).wrapping_mul(1274126177);
    k ^= k >> 16;
    [(k & 0xffff) as f32 / 65536.0, (k >> 16) as f32 / 65536.0]
}

/// One corner of a blade as the vertex shader unpacks it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    /// Root in the square of turf, chance, length (`LENGTH_UNIT`).
    root: [u16; 4],
    /// Blades: share of the length, half width there, its direction. Flowers: `1`, offset from the tip (`1/16 m`).
    /// Litter: `0`, offset from the root (`1/4 m`).
    edge: [i8; 4],
    /// Lean as grown, half width (`6 cm`), lightness.
    habit: [u8; 4],
    /// Own colour, then what it is: `0` a blade in the colour of its spot, `64` litter, `127` a flower, `255` a plume.
    paint: [u8; 4],
}

const LENGTH_UNIT: f32 = 1.5;
/// How far from its middle a blade of the greatest width reaches, as in `meadow.vert`, and a row of blades in the
/// light tier.
const SPREAD: f32 = 0.06;
const SPREAD_LITE: f32 = 0.16;

/// What a square of turf is grown from. All numbers count pieces per square metre.
struct Sowing {
    blades: f32,
    /// How many of them stand side by side.
    row: usize,
    /// Half the width of a middling blade or of a row, as a share of `SPREAD`.
    width: f32,
    /// The bends of a blade below its tip: `(share of its length, share of its width there)`.
    joints: &'static [(f32, f32)],
    /// Where they stand thickest
    flowers: f32,
    plumes: f32,
    /// Along the rim of a trail
    pebbles: f32,
    slabs: f32,
    twigs: f32,
    /// Whether flowers have petals and pebbles round sides and a shade.
    fine: bool,
}

const FULL: Sowing = Sowing {
    blades: 330.0,
    row: 1,
    width: 0.46,
    joints: &[(0.0, 0.52), (0.36, 1.0), (0.72, 0.68)],
    flowers: 9.0,
    plumes: 2.6,
    pebbles: 21.0,
    slabs: 0.9,
    twigs: 1.3,
    fine: true,
};

/// Fewer and wider blades for the light tier: on a small screen they cover as much.
const LITE: Sowing = Sowing {
    blades: 104.0,
    row: 4,
    width: 0.94,
    joints: &[],
    flowers: 9.0,
    plumes: 2.2,
    pebbles: 14.0,
    slabs: 0.9,
    twigs: 0.8,
    fine: false,
};

struct Turf {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    /// Where in `indices` the grass with its flowers, the silvergrass and the litter of the trails end.
    ends: [usize; 3],
}

fn unsigned(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn signed(v: f32) -> i8 {
    (v.clamp(-1.0, 1.0) * 127.0).round() as i8
}

impl Turf {
    /// Grows one square of turf.
    fn grow(from: &Sowing) -> Self {
        let mut rng = Rng(0x6b79_31d5);
        let mut turf = Self { vertices: Vec::new(), indices: Vec::new(), ends: [0; 3] };
        let side = (CELL * (from.blades / from.row as f32).sqrt()).round() as usize;
        let mut roots: Vec<(f32, f32)> = (0..side * side)
            .map(|k| {
                let (x, z) = ((k % side) as f32 + rng.next(), (k / side) as f32 + rng.next());
                (x / side as f32 * CELL, z / side as f32 * CELL)
            })
            .collect();
        // Those nearest to the camera first: what they hide is never painted.
        roots.sort_by(|a, b| (b.0 * CAMERA_SIDE.0 + b.1 * CAMERA_SIDE.1).total_cmp(&(a.0 * CAMERA_SIDE.0 + a.1 * CAMERA_SIDE.1)));
        for (x, z) in roots {
            // Blades fan out from the middle of their tuft.
            const TUFT: f32 = 0.25;
            let out = |v: f32| (v / TUFT).fract() - 0.5;
            let fan = out(x) * RIGHT.0 + out(z) * RIGHT.1;
            let length = if rng.next() < 0.09 { rng.range(1.12, 1.34) } else { rng.range(0.70, 1.08) };
            let sideways = fan * 0.60 + rng.range(-0.26, 0.26);
            if from.row > 1 {
                turf.row(&mut rng, (x, z), length, sideways, from.width, from.row);
            } else {
                turf.blade(&mut rng, (x, z), length, (sideways, 0.0), from.width, from.joints, [0; 4]);
            }
        }
        let count = |per_metre: f32| 0..(per_metre * CELL * CELL) as usize;
        for _ in count(from.flowers) {
            turf.flower(&mut rng, from.fine);
        }
        turf.ends[0] = turf.indices.len();
        for _ in count(from.plumes) {
            turf.plume(&mut rng, from.fine);
        }
        turf.ends[1] = turf.indices.len();
        for _ in count(from.pebbles) {
            let size = 0.020 + 0.050 * rng.next().powf(2.2);
            turf.pebble(&mut rng, size, from.fine);
        }
        for _ in count(from.slabs) {
            let size = rng.range(0.10, 0.20);
            turf.pebble(&mut rng, size, from.fine);
        }
        for _ in count(from.twigs) {
            turf.twig(&mut rng);
        }
        turf.ends[2] = turf.indices.len();
        assert!(turf.vertices.len() <= u16::MAX as usize + 1, "turf too dense for 16-bit indices");
        turf
    }

    #[allow(clippy::too_many_arguments)]
    fn blade(&mut self, rng: &mut Rng, at: (f32, f32), length: f32, lean: (f32, f32), width: f32, joints: &[(f32, f32)], paint: [u8; 4]) {
        let depthways = lean.1 + rng.range(-0.22, 0.24);
        let lean = [RIGHT.0 * lean.0 + CAMERA_SIDE.0 * depthways, RIGHT.1 * lean.0 + CAMERA_SIDE.1 * depthways];
        // Seen mostly from the flat side
        let (s, c) = rng.range(-0.75, 0.75).sin_cos();
        let across = [RIGHT.0 * c - RIGHT.1 * s, RIGHT.1 * c + RIGHT.0 * s];
        let habit = [lean[0] * 0.5 + 0.5, lean[1] * 0.5 + 0.5, width * rng.range(0.78, 1.16), rng.next()].map(unsigned);
        let root = self.root(rng, at, length);
        let first = self.vertices.len() as u16;
        let ends = joints.iter().flat_map(|&(t, w)| [(t, -w), (t, w)]).chain([(1.0, 0.0)]);
        for (t, half) in ends {
            let edge = [t, half, across[0], across[1]].map(signed);
            self.vertices.push(Vertex { root, edge, habit, paint });
        }
        for k in 0..joints.len() as u16 {
            let a = first + k * 2;
            self.indices.extend([a, a + 1, a + 2]);
            if k + 1 < joints.len() as u16 {
                self.indices.extend([a + 2, a + 1, a + 3]);
            }
        }
    }

    /// `count` blades side by side, broad at the foot and as wide as half a metre has room for eight. Neighbours
    /// share the point between their feet, which makes two points per blade.
    fn row(&mut self, rng: &mut Rng, at: (f32, f32), length: f32, sideways: f32, width: f32, count: usize) {
        let (s, c) = rng.range(-0.55, 0.55).sin_cos();
        let across = [RIGHT.0 * c - RIGHT.1 * s, RIGHT.1 * c + RIGHT.0 * s];
        let root = self.root(rng, at, length);
        let light = unsigned(rng.next());
        let first = self.vertices.len() as u16;
        let place = |k: f32| k / count as f32 * 2.0 - 1.0;
        for k in 0..=count {
            let edge = [0.0, place(k as f32), across[0], across[1]].map(signed);
            self.vertices.push(Vertex { root, edge, habit: [127, 127, unsigned(width), light], paint: [0; 4] });
        }
        for k in 0..count {
            let middle = place(k as f32 + rng.range(0.30, 0.70));
            let (side, deep) = (sideways + middle * 0.16 + rng.range(-0.20, 0.20), rng.range(-0.22, 0.24));
            let lean = [RIGHT.0 * side + CAMERA_SIDE.0 * deep, RIGHT.1 * side + CAMERA_SIDE.1 * deep];
            let edge = [rng.range(0.66, 1.0), middle, across[0], across[1]].map(signed);
            let habit = [unsigned(lean[0] * 0.5 + 0.5), unsigned(lean[1] * 0.5 + 0.5), unsigned(width), light];
            self.vertices.push(Vertex { root, edge, habit, paint: [0; 4] });
            let foot = first + k as u16;
            self.indices.extend([foot, foot + 1, first + (count + 1 + k) as u16]);
        }
    }

    fn root(&self, rng: &mut Rng, (x, z): (f32, f32), length: f32) -> [u16; 4] {
        [x / CELL, z / CELL, rng.next(), length / LENGTH_UNIT].map(|v| (v.clamp(0.0, 1.0) * 65535.0) as u16)
    }

    /// A head of five petals at the tip of the grass, turned to the sky and the camera.
    fn flower(&mut self, rng: &mut Rng, fine: bool) {
        let at = (rng.next() * CELL, rng.next() * CELL);
        let length = rng.range(0.86, 1.10);
        let root = self.root(rng, at, length);
        let petal = match rng.next() {
            p if p < 0.50 => [222, 222, 200],
            p if p < 0.72 => [216, 198, 112],
            _ => [174, 176, 206],
        };
        let habit = [0.5, 0.5, 0.0, rng.next()].map(unsigned);
        let (size, turn) = (rng.range(0.018, 0.032), rng.next() * TAU);
        // Offsets count in 1/16 m; the head lies halfway between flat on the ground and facing the camera.
        let mut corner = |a: f32, r: f32, tint: [u8; 3]| {
            let (s, c) = a.sin_cos();
            let (u, v) = (c * r * 16.0, s * r * 16.0);
            let offset = [RIGHT.0 * u - CAMERA_SIDE.0 * v * 0.55, v * 0.62, RIGHT.1 * u - CAMERA_SIDE.1 * v * 0.55];
            let edge = [1.0, offset[0], offset[1], offset[2]].map(signed);
            self.vertices.push(Vertex { root, edge, habit, paint: [tint[0], tint[1], tint[2], 127] });
            self.vertices.len() as u16 - 1
        };
        if !fine {
            let corners = [0.0, 1.0, 2.0].map(|k| corner(turn + k * TAU / 3.0, size * 1.25, petal));
            self.indices.extend(corners);
            return;
        }
        let heart = corner(0.0, 0.0, [226, 206, 128]);
        let mut faces = Vec::with_capacity(30);
        for k in 0..5 {
            let a = turn + k as f32 * TAU / 5.0;
            let (left, tip, right) = (corner(a - 0.56, size * 0.82, petal), corner(a, size, petal), corner(a + 0.56, size * 0.82, petal));
            faces.extend([heart, left, tip, heart, tip, right]);
        }
        self.indices.extend(faces);
    }

    fn litter(&mut self, root: [u16; 4], [x, y, z]: [f32; 3], tone: [f32; 3], light: f32) -> u16 {
        let edge = [0.0, x * 4.0, y * 4.0, z * 4.0].map(signed);
        let [r, g, b] = tone.map(|c| (c * light * 255.0).clamp(0.0, 255.0) as u8);
        self.vertices.push(Vertex { root, edge, habit: [127; 4], paint: [r, g, b, 64] });
        self.vertices.len() as u16 - 1
    }

    /// A stone worn round by water and feet, half sunk into the rim of a trail, on the shade it throws.
    fn pebble(&mut self, rng: &mut Rng, size: f32, fine: bool) {
        let at = (rng.next() * CELL, rng.next() * CELL);
        let root = self.root(rng, at, 0.0);
        let tone = match rng.next() {
            p if p < 0.55 => [0.86, 0.76, 0.58],
            p if p < 0.80 => [0.82, 0.68, 0.56],
            _ => [0.70, 0.68, 0.60],
        };
        let tone = tone.map(|c| c * rng.range(0.92, 1.06));
        let flat = size > 0.09;
        let tall = if flat { rng.range(0.035, 0.055) } else { size * rng.range(0.55, 0.80) };
        let sides = if flat { 8 } else { 5 };
        let turn = rng.next() * TAU;
        let rim: Vec<(f32, f32)> = (0..sides)
            .map(|k| {
                let (s, c) = (turn + (k as f32 + rng.range(-0.22, 0.22)) * TAU / sides as f32).sin_cos();
                let r = size * rng.range(0.84, 1.12);
                (c * r, s * r * 0.86)
            })
            .collect();
        let sun = sun_dir();
        let light = |x: f32, y: f32, z: f32| 0.66 + 0.40 * (x * sun.x + y * sun.y + z * sun.z).max(0.0);
        let mut faces: Vec<u16> = Vec::with_capacity(sides * 18);
        let fan = |heart: u16, ring: &[u16]| -> Vec<u16> { (0..sides).flat_map(|k| [heart, ring[(k + 1) % sides], ring[k]]).collect() };
        if !fine {
            let top = self.litter(root, [0.0, tall, 0.0], tone, light(0.0, 1.0, 0.0));
            let low = |(x, z): &(f32, f32)| (*x, *z, light(x / size * 0.8, 0.6, z / size * 0.8) * 0.72);
            let ring: Vec<u16> = rim.iter().map(low).map(|(x, z, light)| self.litter(root, [x, tall * 0.1, z], tone, light)).collect();
            self.indices.extend(fan(top, &ring));
            return;
        }
        // Its shade first: whatever stands on it is painted over it.
        let (dx, dz) = (-sun.x * tall * 0.9, -sun.z * tall * 0.9);
        let dark = [0.36, 0.26, 0.16];
        let heart = self.litter(root, [dx, 0.004, dz], dark, 1.0);
        let shade: Vec<u16> = rim.iter().map(|&(x, z)| self.litter(root, [x * 1.10 + dx, 0.002, z * 1.10 + dz], dark, 1.0)).collect();
        faces.extend(fan(heart, &shade));
        let top = self.litter(root, [0.0, tall, 0.0], tone, light(0.0, 1.0, 0.0));
        let levels: &[(f32, f32, f32)] = if flat { &[(0.76, 0.98, 0.25), (0.97, 0.62, 0.80), (1.0, -0.3, 1.0)] } else { &[(0.74, 0.70, 0.60), (1.0, -0.2, 1.0)] };
        let mut last: Vec<u16> = Vec::new();
        for (level, &(wide, high, out)) in levels.iter().enumerate() {
            let ring: Vec<u16> = rim
                .iter()
                .map(|&(x, z)| {
                    let (nx, nz) = (x / size * out, z / size * out);
                    let long = (nx * nx + nz * nz + 0.5).sqrt();
                    let low = if level + 1 == levels.len() { 0.66 } else { 1.0 };
                    self.litter(root, [x * wide, tall * high, z * wide], tone, light(nx / long, 0.7 / long, nz / long) * low)
                })
                .collect();
            if level == 0 {
                faces.extend(fan(top, &ring));
            } else {
                for k in 0..sides {
                    let j = (k + 1) % sides;
                    faces.extend([last[k], last[j], ring[k], ring[k], last[j], ring[j]]);
                }
            }
            last = ring;
        }
        self.indices.extend(faces);
    }

    /// A bit of dead wood, thinner than a finger.
    fn twig(&mut self, rng: &mut Rng) {
        let at = (rng.next() * CELL, rng.next() * CELL);
        let root = self.root(rng, at, 0.0);
        let (s, c) = (rng.next() * TAU).sin_cos();
        let (long, bow) = (rng.range(0.09, 0.20), rng.range(-0.035, 0.035));
        let tone = [0.42, 0.29, 0.18].map(|v| v * rng.range(0.85, 1.15));
        let mut last = [0; 2];
        for k in 0..3 {
            let (u, v) = ((k as f32 - 1.0) * long, if k == 1 { bow } else { 0.0 });
            let ends = [-0.008, 0.008].map(|w| {
                let (x, z) = (u * c - (v + w) * s, u * s + (v + w) * c);
                self.litter(root, [x, 0.022, z], tone, if w < 0.0 { 1.15 } else { 0.80 })
            });
            if k > 0 {
                self.indices.extend([last[0], last[1], ends[0], ends[0], last[1], ends[1]]);
            }
            last = ends;
        }
    }

    /// One stalk of silvergrass: a thin stem that arches under a ragged, pale plume.
    fn plume(&mut self, rng: &mut Rng, fine: bool) {
        let at = (rng.next() * CELL, rng.next() * CELL);
        let lean = (rng.range(-0.34, 0.34), rng.range(-0.10, 0.10));
        let length = rng.range(1.18, 1.48);
        let straw = [214, 204, 160, 255];
        // Small screens show each plume as a bare scratch: there it is less bright.
        let silk = if fine { [226, 217, 186, 255] } else { [206, 196, 152, 255] };
        let slim = if fine { 0.42 } else { 0.42 * SPREAD / SPREAD_LITE };
        self.blade(rng, at, length * 0.98, lean, slim, &[(0.0, 0.55), (0.50, 0.45)], straw);
        let broad = unsigned(if fine { 1.0 } else { SPREAD / SPREAD_LITE });
        // Everything of one stalk shares its chance: it stands or is missing as a whole.
        let stem = self.vertices[self.vertices.len() - 1];
        let mut feather = |from: f32, to: f32, half: f32, side: f32| {
            let first = self.vertices.len() as u16;
            for (t, w) in [(from, side * 0.35), (from + (to - from) * 0.45, side * 0.35 + half), (from + (to - from) * 0.40, side * 0.35 - half), (to, side)] {
                let edge = [signed(t), signed(w), stem.edge[2], stem.edge[3]];
                self.vertices.push(Vertex { edge, habit: [stem.habit[0], stem.habit[1], broad, stem.habit[3]], paint: silk, ..stem });
            }
            self.indices.extend([first, first + 1, first + 2, first + 2, first + 1, first + 3]);
        };
        feather(0.54, 1.0, 0.36, 0.0);
        let sides = [(0.52, 0.74, 0.72), (0.56, 0.80, -0.78), (0.66, 0.90, 0.60), (0.70, 0.95, -0.56)];
        for &(from, to, side) in &sides[if fine { 0 } else { 2 }..] {
            feather(from, to, 0.16, side);
        }
    }
}

/// `Turf` on the graphics card.
struct Sheet {
    array: u32,
    buffers: [u32; 2],
    /// See `Turf`.
    ends: [usize; 3],
}

impl Sheet {
    fn upload(turf: &Turf) -> Self {
        const SHORTS: i32 = 0x1403; // GL_UNSIGNED_SHORT
        const BYTES: i32 = 0x1400; // GL_BYTE
        const COLOURS: i32 = rl::RL_UNSIGNED_BYTE as i32;
        unsafe {
            let array = rl::rlLoadVertexArray();
            rl::rlEnableVertexArray(array);
            let vertices = rl::rlLoadVertexBuffer(turf.vertices.as_ptr().cast(), size_of_val(&turf.vertices[..]) as i32, false);
            // The slots raylib binds to position, texture coordinate, normal and colour.
            for (slot, (kind, offset)) in [(SHORTS, 0), (BYTES, 8), (COLOURS, 12), (COLOURS, 16)].into_iter().enumerate() {
                rl::rlSetVertexAttribute(slot as u32, 4, kind, true, size_of::<Vertex>() as i32, offset);
                rl::rlEnableVertexAttribute(slot as u32);
            }
            let indices = rl::rlLoadVertexBufferElement(turf.indices.as_ptr().cast(), size_of_val(&turf.indices[..]) as i32, false);
            rl::rlDisableVertexArray();
            Self { array, buffers: [vertices, indices], ends: turf.ends }
        }
    }

    /// Draws one of the parts of the turf in as many cells.
    fn draw(&self, part: usize, copies: usize) {
        let first = if part == 0 { 0 } else { self.ends[part - 1] };
        if copies == 0 || first == self.ends[part] {
            return;
        }
        unsafe {
            rl::rlEnableVertexArray(self.array);
            rl::rlDrawVertexArrayElementsInstanced(first as i32, (self.ends[part] - first) as i32, std::ptr::null(), copies as i32);
            rl::rlDisableVertexArray();
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadVertexArray(self.array);
            for id in self.buffers {
                rl::rlUnloadVertexBuffer(id);
            }
        }
    }
}

/// Fills the whole target; `at` runs over the unit square.
pub const COVER_VS: &str = r#"
out vec2 at;
void main() {
    at = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
    gl_Position = vec4(at * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// A square texture that repeats, painted once on the graphics card.
pub fn painted(side: i32, paint: impl FnOnce()) -> u32 {
    unsafe {
        let mut target = rl::LoadRenderTexture(side, side);
        rl::BeginTextureMode(target);
        rl::ClearBackground(rl::Color::new(0, 110, 0, 255));
        rl::rlEnableDepthTest();
        rl::rlDisableBackfaceCulling();
        rl::rlDisableColorBlend();
        paint();
        rl::rlEnableColorBlend();
        rl::rlDisableDepthTest();
        rl::EndTextureMode();
        rl::GenTextureMipmaps(&mut target.texture);
        smoothly(target.texture.id, rl::RL_TEXTURE_FILTER_MIP_LINEAR, rl::RL_TEXTURE_WRAP_REPEAT);
        rl::rlUnloadFramebuffer(target.id); // the picture stays
        target.texture.id
    }
}

/// Fills the target with a shader made with `COVER_VS`.
pub fn cover(with: &Material) {
    unsafe {
        let array = rl::rlLoadVertexArray();
        rl::rlEnableShader(with.id());
        rl::rlEnableVertexArray(array);
        rl::rlDrawVertexArray(0, 3);
        rl::rlDisableVertexArray();
        rl::rlUnloadVertexArray(array);
    }
}

/// Lays the turf over level ground the way the camera sees it: r = height, g = lightness of the blade on top.
const CARPET_VS: &str = r#"
in vec4 vertexPosition;
in vec4 vertexTexCoord;
in vec4 vertexNormal;
in vec4 vertexColor;
uniform vec4 uCell[64];
out vec2 blade;
void main() {
    vec4 cell = uCell[gl_InstanceID];
    vec2 root = cell.xy + fract(vertexPosition.xy + cell.zw) * 4.0;
    vec2 across = vertexTexCoord.zw * (vertexTexCoord.y * vertexNormal.z * 0.06);
    vec3 at = meadowBlade(max(vertexTexCoord.x, 0.0), 0.38 * vertexPosition.w * 1.5, vertexNormal.xy * 2.0 - 1.0, across);
    vec2 seen = root + at.xz - CAMERA_SIDE * (at.y * 1.34);
    blade = vec2(at.y / CARPET_HEIGHT, vertexNormal.w);
    gl_Position = vec4(seen / CARPET * 2.0 - 1.0, 0.5 - at.y, 1.0); // the higher, the nearer
    if (vertexColor.a > 0.15) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    }
}
"#;
const CARPET_FS: &str = r#"
in vec2 blade;
out vec4 finalColor;
void main() {
    finalColor = vec4(blade, 0.0, 1.0);
}
"#;
const CARPET: f32 = 8.0;

/// How the grass is drawn.
#[allow(clippy::large_enum_variant)]
enum Grass {
    Full { sheet: Sheet, paint: Material },
    Lite(sward::Sward),
}

pub struct Meadow {
    grass: Grass,
    /// What the ground is painted with, see `meadow.glsl`.
    pub plots: u32,
    pub carpet: u32,
    /// How the grass around Hero bends.
    tread: Texels,
}

fn plots_seed(cx: i32, cy: i32, sx: i32, sy: i32, salt: u32) -> f32 {
    let x = cx.rem_euclid(sx) as u32;
    let y = cy.rem_euclid(sy) as u32;
    let k = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ salt.wrapping_mul(2_246_822_519);
    let k = (k ^ (k >> 13)).wrapping_mul(1_274_126_177);
    ((k ^ (k >> 16)) >> 8) as f32 / 16_777_216.0
}

fn plots_ripple(px: f32, py: f32, sx: i32, sy: i32, salt: u32) -> f32 {
    let u = px * sx as f32;
    let v = py * sy as f32;
    let ix = u.floor() as i32;
    let iy = v.floor() as i32;
    let fx = u - ix as f32;
    let fy = v - iy as f32;
    let fx = fx * fx * (3.0 - 2.0 * fx);
    let fy = fy * fy * (3.0 - 2.0 * fy);
    let a = plots_seed(ix, iy, sx, sy, salt);
    let b = plots_seed(ix + 1, iy, sx, sy, salt);
    let c = plots_seed(ix, iy + 1, sx, sy, salt);
    let d = plots_seed(ix + 1, iy + 1, sx, sy, salt);
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}

fn plots_wander(px: f32, py: f32) -> (f32, f32) {
    (
        px + (plots_ripple(px, py, 34, 34, 1) - 0.5) * 0.030 + (plots_ripple(px, py, 97, 97, 3) - 0.5) * 0.010,
        py + (plots_ripple(px, py, 34, 34, 2) - 0.5) * 0.030 + (plots_ripple(px, py, 97, 97, 4) - 0.5) * 0.010,
    )
}

fn plots_clump_at(px: f32, py: f32) -> f32 {
    let (wx, wy) = plots_wander(px, py);
    smooth(
        0.565,
        0.605,
        plots_ripple(wx, wy, 23, 37, 5) * 0.60 + plots_ripple(wx, wy, 53, 83, 6) * 0.40,
    )
}

/// Pure-CPU deterministic equivalent of `PLOTS_FS` (`512×512` RGBA8), computed off the main thread
/// so handheld GPUs skip both the ~800 ms offscreen pass and the blocking `glReadTexturePixels` readback.
fn sow_plots_cpu() -> Vec<[u8; 4]> {
    const SIDE: usize = 512;
    const PLOTS_M: f32 = 48.0;
    const CAM_SIDE: (f32, f32) = (0.310, 0.951);
    let rows: Vec<Vec<[u8; 4]>> = crate::jobs::all(SIDE, |y| {
        let ay = (y as f32 + 0.5) / SIDE as f32;
        let mut row = Vec::with_capacity(SIDE);
        for x in 0..SIDE {
            let ax = (x as f32 + 0.5) / SIDE as f32;
            let clump = plots_clump_at(ax, ay);
            let mut dark = clump;
            for k in 1..=11 {
                let away = k as f32 * 0.12;
                let sample = plots_clump_at(ax - CAM_SIDE.0 * (away / PLOTS_M), ay - CAM_SIDE.1 * (away / PLOTS_M))
                    * (1.0 - away / 1.44);
                if sample > dark {
                    dark = sample;
                }
            }
            let (px, py) = plots_wander(ax, ay);
            let light = smooth(
                0.10,
                0.84,
                plots_ripple(px, py, 5, 8, 7) * 0.42 + plots_ripple(px, py, 13, 21, 8) * 0.58,
            );
            let tone = light * (1.0 - 0.74 * dark) + (plots_ripple(ax, ay, 61, 97, 9) - 0.5) * 0.20;
            let tall = 0.66 * clump + 0.34 * plots_ripple(ax, ay, 47, 47, 10);
            let ragged = plots_ripple(ax, ay, 101, 101, 11) * 0.6 + plots_ripple(ax, ay, 128, 128, 12) * 0.4;
            let bloom = smooth(0.52, 0.80, plots_ripple(px, py, 11, 11, 13))
                * smooth(0.35, 0.75, plots_ripple(ax, ay, 43, 43, 14));
            let pack = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            row.push([pack(tone), pack(tall), pack(ragged), pack(bloom)]);
        }
        row
    });
    let mut out = Vec::with_capacity(SIDE * SIDE);
    for row in rows {
        out.extend(row);
    }
    out
}

fn upload_plots_texture(texels: &[[u8; 4]]) -> u32 {
    const SIDE: i32 = 512;
    let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
    unsafe {
        let id = rl::rlLoadTexture(texels.as_ptr().cast(), SIDE, SIDE, format, 1);
        let mut tex = rl::Texture2D { id, width: SIDE, height: SIDE, mipmaps: 1, format };
        rl::GenTextureMipmaps(&mut tex);
        smoothly(tex.id, rl::RL_TEXTURE_FILTER_MIP_LINEAR, rl::RL_TEXTURE_WRAP_REPEAT);
        tex.id
    }
}

/// Pure-CPU meadow prebuild (grown turf geometry + 512×512 plots noise), safe on background cores.
pub struct PreloadedMeadow {
    turf_full: Turf,
    turf_lite: Option<Turf>,
    plots_texels: Vec<[u8; 4]>,
}

impl PreloadedMeadow {
    pub fn compute() -> Self {
        let turf_full = Turf::grow(&FULL);
        let turf_lite = quality::lite().then(|| Turf::grow(&LITE));
        let plots_texels = sow_plots_cpu();
        Self { turf_full, turf_lite, plots_texels }
    }
}

/// Incremental main-thread builder for `Meadow`: splits carpet baking into 4 scissor strips and
/// compiles at most 1 shader per frame so the loading animation never stalls.
pub struct MeadowBuilder {
    pre: Option<PreloadedMeadow>,
    stage: u8,
    sheet: Option<Sheet>,
    plots: u32,
    tread: Option<Texels>,
    loom: Option<Material>,
    carpet_cells: Vec<[f32; 4]>,
    carpet_rt: Option<rl::RenderTexture2D>,
    carpet: u32,
    calm: Option<Material>,
    plots_cpu: Option<Arc<sward::Plots>>,
    turf_lite: Option<Arc<Turf>>,
}

impl MeadowBuilder {
    const CARPET_SIDE: i32 = 1024;
    const CARPET_STRIPS: u8 = 4;

    pub fn new(pre: PreloadedMeadow) -> Self {
        Self {
            pre: Some(pre),
            stage: 0,
            sheet: None,
            plots: 0,
            tread: None,
            loom: None,
            carpet_cells: Vec::new(),
            carpet_rt: None,
            carpet: 0,
            calm: None,
            plots_cpu: None,
            turf_lite: None,
        }
    }

    /// Executes one small GPU micro-step (at most 1 shader compile or 1 strip pass).
    pub fn step(mut self) -> Result<Meadow, Self> {
        match self.stage {
            0 => {
                let pre = self.pre.take().expect("preloaded meadow");
                self.sheet = Some(Sheet::upload(&pre.turf_full));
                self.plots = upload_plots_texture(&pre.plots_texels);
                self.plots_cpu = Some(Arc::new(sward::Plots::from_texels(512, pre.plots_texels)));
                self.turf_lite = pre.turf_lite.map(Arc::new);
                self.tread = Some(Texels::new(&[[0; 4]; tread::SIDE * tread::SIDE], rl::RL_TEXTURE_WRAP_REPEAT));
                begin();
                self.stage = 1;
                Err(self)
            }
            1 => {
                self.loom = Some(Material::new(&format!("{GLSL}{CARPET_VS}"), CARPET_FS));
                let across = (CARPET / CELL) as i32;
                self.carpet_cells = (-1..=across)
                    .flat_map(|cz| (-1..=across).map(move |cx| (cx, cz)))
                    .map(|(cx, cz)| {
                        let [u, v] = shift(cx.rem_euclid(across) + 40, cz.rem_euclid(across) + 40);
                        [cx as f32 * CELL, cz as f32 * CELL, u, v]
                    })
                    .collect();
                let target = unsafe { rl::LoadRenderTexture(Self::CARPET_SIDE, Self::CARPET_SIDE) };
                self.carpet_rt = Some(target);
                begin();
                self.stage = 2;
                Err(self)
            }
            s if s < 2 + Self::CARPET_STRIPS => {
                let strip = (s - 2) as i32;
                let h = Self::CARPET_SIDE / Self::CARPET_STRIPS as i32;
                let rt = self.carpet_rt.expect("carpet target");
                let loom = self.loom.as_ref().expect("carpet loom");
                let sheet = self.sheet.as_ref().expect("carpet sheet");
                unsafe {
                    rl::BeginTextureMode(rt);
                    // Scissor BEFORE clearing so each strip clears its own color AND depth band
                    // cleanly on tile-based mobile GPUs (Mali-G31) without relying on cross-frame depth retention.
                    rl::rlEnableScissorTest();
                    rl::rlScissor(0, h * strip, Self::CARPET_SIDE, h);
                    rl::ClearBackground(rl::Color::new(0, 110, 0, 255));
                    rl::rlEnableDepthTest();
                    rl::rlDisableBackfaceCulling();
                    rl::rlDisableColorBlend();
                    loom.set_row(c"uCell", &self.carpet_cells);
                    sheet.draw(0, self.carpet_cells.len());
                    rl::rlDisableScissorTest();
                    rl::rlEnableColorBlend();
                    rl::rlDisableDepthTest();
                    rl::EndTextureMode();
                }
                begin();
                self.stage = s + 1;
                Err(self)
            }
            s if s == 2 + Self::CARPET_STRIPS => {
                let mut rt = self.carpet_rt.take().expect("carpet target");
                self.loom = None;
                self.carpet_cells.clear();
                unsafe {
                    rl::GenTextureMipmaps(&mut rt.texture);
                    smoothly(rt.texture.id, rl::RL_TEXTURE_FILTER_MIP_LINEAR, rl::RL_TEXTURE_WRAP_REPEAT);
                    rl::rlUnloadFramebuffer(rt.id);
                }
                self.carpet = rt.texture.id;
                begin();
                self.stage = s + 1;
                Err(self)
            }
            s if s == 3 + Self::CARPET_STRIPS => {
                if quality::lite() {
                    let vertex = sward::Sward::shader_vertex();
                    self.calm = Some(Material::with("", &vertex, include_str!("meadow.frag")));
                    begin();
                    self.stage = s + 1;
                    Err(self)
                } else {
                    let vertex = format!("{}{GLSL}{}", include_str!("veil.glsl"), include_str!("meadow.vert"));
                    let paint = Material::new(&vertex, include_str!("meadow.frag"));
                    begin();
                    Ok(Meadow {
                        grass: Grass::Full { sheet: self.sheet.take().unwrap(), paint },
                        plots: self.plots,
                        carpet: self.carpet,
                        tread: self.tread.take().unwrap(),
                    })
                }
            }
            _ => {
                let vertex = sward::Sward::shader_vertex();
                let stirred = Material::with("#define STIRRED\n", &vertex, include_str!("meadow.frag"));
                let calm = self.calm.take().unwrap();
                let turf = self.turf_lite.take().unwrap_or_else(|| Arc::new(Turf::grow(&LITE)));
                let plots_cpu = self.plots_cpu.take().unwrap();
                begin();
                Ok(Meadow {
                    grass: Grass::Lite(sward::Sward::from_parts(turf, plots_cpu, calm, stirred)),
                    plots: self.plots,
                    carpet: self.carpet,
                    tread: self.tread.take().unwrap(),
                })
            }
        }
    }
}

impl Meadow {
    pub fn preload_cpu() -> PreloadedMeadow {
        PreloadedMeadow::compute()
    }

    pub fn begin_build(pre: PreloadedMeadow) -> MeadowBuilder {
        MeadowBuilder::new(pre)
    }

    /// Takes over how the grass bends in this frame.
    pub fn bend(&self, tread: &Tread) {
        self.tread.update(&tread.texels);
    }

    /// Light tier: sees to it that grass stands wherever it will soon be seen around `focus`. `plot` finds what grows
    /// in a chunk. Returns whether none is missing in the picture.
    pub fn tend<'a>(&mut self, focus: (f32, f32), haste: Haste, plot: impl Fn((i32, i32)) -> Option<&'a Plot>) -> bool {
        match &mut self.grass {
            Grass::Lite(sward) => sward.tend(focus, haste, |chunk| plot(chunk).map(|plot| &plot.map)),
            _ => true,
        }
    }

    /// Draws the grass of the light tier. `painting` finds the texture that shows the ground of a chunk in sun and
    /// shade, `uniforms` are those of the ground.
    pub fn draw_lite(
        &self,
        focus: (f32, f32),
        painting: impl Fn((i32, i32)) -> Option<u32>,
        uniforms: &[(&'static CStr, [f32; 4])],
        fields: u32,
        stir: &Stir,
    ) {
        if let Grass::Lite(sward) = &self.grass {
            sward.draw(focus, painting, uniforms, &[(c"uFields", fields), (c"uTread", self.tread.id)], stir);
        }
    }

    /// Draws the grass of `plots` in the full tier as the camera sees it, with the shadow map among the `textures`.
    /// `uniforms` are those of the ground.
    pub fn draw<'a>(
        &self,
        plots: impl Iterator<Item = &'a Plot>,
        focus: (f32, f32),
        uniforms: &[(&'static CStr, [f32; 4])],
        light_vp: Matrix,
        textures: &[(&'static CStr, u32)],
    ) {
        let Grass::Full { sheet, paint } = &self.grass else { return };
        unsafe {
            flush();
            let mvp = view_projection();
            let view = Frustum::of(&mvp);
            paint.set_mat(c"mvp", mvp);
            paint.set_mat(c"lightVP", light_vp);
            for &(name, value) in uniforms {
                paint.set(name, value);
            }
            for (slot, &(name, id)) in (1..).zip(textures.iter().chain(&[(c"uPlots", self.plots), (c"uTread", self.tread.id)])) {
                paint.bind_texture_slot(name, slot, id);
            }
            rl::rlDisableColorBlend();
            let mut plots: Vec<_> = plots.map(|p| (p, p.cells_in(&view, focus))).filter(|(_, cells)| !cells.is_empty()).collect();
            let depth = |cells: &[([f32; 4], Cell)]| cells[0].0[0] * CAMERA_SIDE.0 + cells[0].0[1] * CAMERA_SIDE.1;
            plots.sort_by(|a, b| depth(&b.1).total_cmp(&depth(&a.1)));
            for (plot, cells) in plots {
                let (map, texture) = (&plot.map, plot.texture.as_ref().expect("the full tier uploads it"));
                paint.bind_texture_slot(c"uMap", 0, texture.id);
                paint.set(c"uChunk", [map.corner[0], map.corner[1], map.base, 0.0]);
                for (part, grows) in [|_: &Cell| true, |cell: &Cell| cell.silver, |cell: &Cell| cell.trail].into_iter().enumerate() {
                    let cells: Vec<_> = cells.iter().filter(|(_, cell)| grows(cell)).map(|c| c.0).collect();
                    if !cells.is_empty() {
                        paint.set_row(c"uCell", &cells);
                        sheet.draw(part, cells.len());
                    }
                }
            }
            rl::rlEnableColorBlend();
        }
    }
}

impl Drop for Meadow {
    fn drop(&mut self) {
        unsafe {
            for texture in [self.plots, self.carpet] {
                rl::rlUnloadTexture(texture);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_sow_plots_produces_rich_varied_meadow_patches() {
        let texels = sow_plots_cpu();
        assert_eq!(texels.len(), 512 * 512);
        let mut mins = [255u8; 4];
        let mut maxs = [0u8; 4];
        for px in &texels {
            for c in 0..4 {
                mins[c] = mins[c].min(px[c]);
                maxs[c] = maxs[c].max(px[c]);
            }
        }
        // Tone, tallness, raggedness, and bloom should span wide dynamic ranges.
        assert!(maxs[0] - mins[0] > 150, "tone range too narrow: {:?}", (mins[0], maxs[0]));
        assert!(maxs[1] - mins[1] > 150, "tall range too narrow: {:?}", (mins[1], maxs[1]));
        assert!(maxs[2] - mins[2] > 100, "ragged range too narrow: {:?}", (mins[2], maxs[2]));
        assert!(maxs[3] > 150 && mins[3] == 0, "bloom should have clear patches: {:?}", (mins[3], maxs[3]));
    }
}
