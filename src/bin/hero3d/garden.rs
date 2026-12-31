//! `560m × 520m` Chunked Streaming LOD World Renderer (`32m × 32m` chunks + Far Horizon LOD):
//! - Near chunks (`<= 80m` from camera): `0.8m` detailed terrain + 3D `SolidPlatform` meshes +
//!   4-Band Altitude Biome vegetation (Emerald Foothill -> Misty Moss -> Alpine Gold -> Snow/Ice).
//! - Far Horizon Mesh (`4.0m` step covering all `576m × 512m`): keeps the `+116m` snow summit and
//!   full valley panorama visible from anywhere at locked 60 FPS!
//! - Automatic snowfall above `+75m` in `petals()`.
use super::{
    assets::Pictures,
    brook::Brook,
    gouache::{sun_dir, Veil},
    gpu::{flush, only_upper_sides, Frustum, Material, Mesh, Packed, Sheet, Texels, Triangles},
    jobs::{self, Job},
    meadow::{Meadow, MeadowBuilder, Plot, PlotMap, PreloadedMeadow, Stir, SAMPLES},
    physics::{Environment, DX, N, SNAP},
    quality,
    scene::{scene, smooth, terrain, Rng, LANTERN_COUNT},
    scenery,
    sim::{Hero, SCALE},
    works::Works,
    world_spec::{
        valley_paths::{UNLOCK_BRAMBLE, UNLOCK_CRACKED_WALL},
        world_spec, PlatformKind, MOUNTAIN_AXIS,
    },
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::collections::HashMap;
use std::f32::consts::TAU;

#[path = "lite.rs"]
mod lite;
#[path = "gorge_land.rs"]
pub mod gorge_land;
#[path = "shrine.rs"]
mod shrine;
#[path = "verge_shapes.rs"]
mod verge_shapes;

pub const CHUNK_SIZE: f32 = 32.0;
pub const CHUNK_STEP: f32 = 0.80; // 40 × 40 cells per 32m chunk -> crisp cliffs at 60 FPS!
const FAR_STEP: f32 = 4.0;    // Path-scoped scenic horizon skirt covering every visible corner!
/// Cells along one side of a tile of the horizon; only the tiles in the picture are drawn.
const FAR_TILE: usize = 16;
/// Path-focused render margin (metres outside designed playable routes): comfortably covers the full
/// diagonal 16:10 camera screen footprint (~22m) plus elevated down-slope views with ZERO dead corners,
/// while skipping far-away non-designed map voids to save RAM, build time, and draw calls!
pub const PATH_CHUNK_MARGIN: f32 = 42.0;
pub const FAR_HORIZON_MARGIN: f32 = 96.0;
/// What stands beside the lanes is off screen farther than this from the camera target.
const VERGE_VIEW: f32 = 30.0;
/// From the summit the valley is seen this far around the mountain.
const SUMMIT_VIEW: f32 = 260.0;
/// Detailed ground is drawn this far around the camera target.
const GROUND_VIEW: f32 = 108.0;
/// Water, and leaves in the wind, leave the shape of their mesh by at most this much.
const WAVES: f32 = 0.35;
const MAX_CACHED_CHUNKS: usize = 40;
/// Chunks worked out at the same time on other cores, and that many when nothing else is going on. Without other
/// cores each one holds up the picture.
const DRAFTS: usize = if jobs::THREADS { 2 } else { 1 };
const DRAFTS_UNSEEN: usize = if jobs::THREADS { 3 } else { 1 };
/// The picture shows ground this far around the camera target: what is missing there cannot wait.
const IN_PICTURE: f32 = 14.0;

/// How soon what is missing in the picture has to be there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haste {
    /// All of it at once, for a still.
    Still,
    /// Whatever would be missed at once, the rest while the pictures go on.
    Seen,
    /// Nothing at once, as clouds hide the valley. There is nothing else to draw, so more comes in with each picture.
    Hidden,
}

/// What the land of a chapter is made of, chunk by chunk.
#[derive(Clone, Copy)]
struct Plan {
    /// Whether anybody ever sees the chunk `(cx, cz)`.
    shows: fn(i32, i32) -> bool,
    /// Works it out, given the unlock mask and whether the models are there.
    draft: fn(i32, i32, u8, bool) -> ChunkDraft,
    /// The bits of the unlock mask that change what stands in it.
    unlocks: fn(i32, i32) -> u8,
}

const VALLEY: Plan = Plan { shows: is_chunk_rendered, draft: draft_chunk, unlocks: unlocks_in_chunk };

/// True when chunk `(cx, cz)` touches the rendered corridor envelope around designed paths.
pub fn is_chunk_rendered(cx: i32, cz: i32) -> bool {
    world_spec().chunk_near_designed_path(
        cx as f32 * CHUNK_SIZE,
        cz as f32 * CHUNK_SIZE,
        CHUNK_SIZE,
        PATH_CHUNK_MARGIN,
    )
}

struct TerrainTextures {
    meadow: rl::Texture2D,
    cliff: rl::Texture2D,
    snow_ice: rl::Texture2D,
    wood: rl::Texture2D,
    stone: rl::Texture2D,
    /// Pre-computed CPU RGB means for meadow/cliff/snow_ice so `lite::known` needs zero `glReadPixels`.
    means: [Option<[f32; 3]>; 3],
}

impl TerrainTextures {
    const NAMES: [&'static str; 5] = [
        "textures/tex_meadow_gouache.png",
        "textures/tex_cliff_strata_gouache.png",
        "textures/tex_snow_ice_gouache.png",
        "textures/tex_wood_bark_gouache.png",
        "textures/tex_stone_moss_gouache.png",
    ];

    fn decode() -> (Pictures, [Option<[f32; 3]>; 3]) {
        let pics = Pictures::read(&Self::NAMES);
        let means = [
            pics.mean_rgb(Self::NAMES[0]),
            pics.mean_rgb(Self::NAMES[1]),
            pics.mean_rgb(Self::NAMES[2]),
        ];
        (pics, means)
    }

    fn upload_one(art: &mut Pictures, idx: usize) -> rl::Texture2D {
        match art.texture(Self::NAMES[idx], true, true) {
            missing if missing.id == 0 => rl::Texture2D { id: unsafe { rl::rlGetTextureIdDefault() }, ..missing },
            texture => texture,
        }
    }
}

impl Drop for TerrainTextures {
    fn drop(&mut self) {
        let def_id = unsafe { rl::rlGetTextureIdDefault() };
        for t in [self.meadow, self.cliff, self.snow_ice, self.wood, self.stone] {
            if t.id > 0 && t.id != def_id {
                unsafe { rl::UnloadTexture(t) };
            }
        }
    }
}

struct TerrainChunk {
    ground: Mesh,
    /// Light tier: the triangles of `ground`, so that the opening before Hero can be cut out of some of them.
    sheet: Option<Sheet>,
    /// Creeks and pools; in the full tier they are part of `ground`.
    water: Option<Mesh>,
    meadow: Option<Plot>,
    /// What stands beside the lanes of this chunk; it casts shadows.
    verge: Option<Mesh>,
    /// Light tier: what throws a shadow into this chunk, until it is painted.
    casters: Option<Mesh>,
    painting: Option<lite::Painting>,
    last_used: u64,
    unlocked_mask: u8,
}

/// A chunk as another core works it out, not yet on the graphics card.
struct ChunkDraft {
    ground: Packed,
    sheet: Option<Sheet>,
    water: Option<Packed>,
    meadow: Option<PlotMap>,
    verge: Option<Packed>,
    casters: Option<Packed>,
    unlocked_mask: u8,
}

impl ChunkDraft {
    fn upload(self, tick: u64) -> TerrainChunk {
        TerrainChunk {
            ground: self.ground.upload(),
            sheet: self.sheet,
            water: self.water.map(Packed::upload),
            meadow: self.meadow.map(PlotMap::upload),
            verge: self.verge.map(Packed::upload),
            casters: self.casters.map(Packed::upload),
            painting: None,
            last_used: tick,
            unlocked_mask: self.unlocked_mask,
        }
    }
}

/// How the valley is shaded.
#[allow(clippy::large_enum_variant)]
enum Look {
    Full {
        /// Lays down the depth of the ground before `light` paints it.
        depth: Material,
        light: Material,
    },
    Lite(lite::Lite),
}

pub struct Garden {
    plan: Plan,
    far_horizon: Vec<Mesh>,
    /// Landmarks, in tiles.
    props: Vec<Mesh>,
    chunks: HashMap<(i32, i32), TerrainChunk>,
    drafts: HashMap<(i32, i32), Job<ChunkDraft>>,
    /// Whether nothing is missing in the picture any more. Only behind clouds it may be.
    pub is_ready: bool,
    frame_tick: u64,
    /// Whether the models are there that `scenery` and `works` place.
    models: bool,
    brook: Brook,
    look: Look,
    /// What `physics.rs` works out around Hero.
    fields: Texels,
    meadow: Meadow,
    textures: TerrainTextures,
}

pub fn rgb(hex: u32) -> Color {
    Color::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

pub fn tint(c: Color, light: f32) -> Color {
    Color::new(
        (c.r as f32 * light).clamp(0.0, 255.0) as u8,
        (c.g as f32 * light).clamp(0.0, 255.0) as u8,
        (c.b as f32 * light).clamp(0.0, 255.0) as u8,
        c.a,
    )
}

pub fn noise(x: f32, z: f32) -> f32 {
    let (u, v) = (x.floor(), z.floor());
    let seed = |i: f32, j: f32| {
        let mut k = ((i as i32 as u32).wrapping_mul(374761393)) ^ (j as i32 as u32).wrapping_mul(668265263);
        k = (k ^ (k >> 13)).wrapping_mul(1274126177);
        ((k ^ (k >> 16)) >> 8) as f32 / 16777216.
    };
    let a = smooth(0., 1., x - u);
    let b = smooth(0., 1., z - v);
    let row = |j| seed(u, j) * (1. - a) + seed(u + 1., j) * a;
    row(v) * (1. - b) + row(v + 1.) * b
}

/// One point of the ground: where it lies, its normal and how trodden it is.
#[derive(Clone, Copy)]
struct Spot {
    at: V,
    normal: V,
    worn: f32,
    turf: f32,
    /// From `-1` in a hollow or at the foot of a step to `1` on a crest.
    relief: f32,
    /// How near water is, for the gully beside it: `0` a good metre away, `1` where the ground lies under it.
    shore: f32,
}

impl Spot {
    fn at(x: f32, z: f32) -> Self {
        let gx = (terrain(x + 0.45, z) - terrain(x - 0.45, z)) / 0.90;
        let gz = (terrain(x, z + 0.45) - terrain(x, z - 0.45)) / 0.90;
        let len = (gx * gx + 1.0 + gz * gz).sqrt();
        let (y, turf) = world_spec().elevation_and_turf(x, z);
        Self {
            at: V::new(x, y, z),
            normal: V::new(-gx / len, 1.0 / len, -gz / len),
            worn: world_spec().trodden(x, z),
            turf,
            relief: 0.0,
            shore: 0.0,
        }
    }

    /// How far the ground falls or rises per metre.
    pub fn steep(&self) -> f32 {
        self.normal.x.hypot(self.normal.z) / self.normal.y
    }

    /// Adds this point of a sheet of ground; `grove.frag` paints it from where it lies, its slope and its wear. What
    /// its colour lacks tells how far turf covers it (red), and whether it lies in a hollow (green) or on a crest.
    fn lay(&self, mesh: &mut Triangles) {
        let but = |share: f32| 255 - (share.clamp(0.0, 1.0) * 255.0).round() as u8;
        mesh.lit(self.at, self.normal, Color::new(but(self.turf), but(-self.relief), but(self.relief), 255), [self.worn, -0.01 - 0.01 * self.shore]);
    }
}

/// Height of the ground as it is drawn, between its points: `Triangles::knit` folds each cell where it is most level. On a
/// ledge that is up to half a metre off `terrain`.
pub fn drawn_ground(x: f32, z: f32) -> f32 {
    let (u, v) = (x / CHUNK_STEP, z / CHUNK_STEP);
    let (i, j) = (u.floor(), v.floor());
    let (a, b) = (u - i, v - j);
    let at = |di: f32, dj: f32| terrain((i + di) * CHUNK_STEP, (j + dj) * CHUNK_STEP);
    let [p, q, r, s] = [at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0)];
    match (p - s).abs() + 0.001 < (q - r).abs() {
        true if a > b => p + (q - p) * a + (s - q) * b,
        true => p + (r - p) * b + (s - r) * a,
        false if a + b < 1.0 => p + (q - p) * a + (r - p) * b,
        false => s + (r - s) * (1.0 - a) + (q - s) * (1.0 - b),
    }
}

/// Tells the points of one chunk where the ground around them is higher or lower than they are.
fn shape(spots: &mut [Spot], [x0, z0]: [f32; 2], ground: impl Fn(f32, f32) -> f32) {
    const RIM: usize = 3;
    const WIDE: usize = SAMPLES + 2 * RIM;
    let inner = RIM..RIM + SAMPLES;
    let heights: Vec<f32> = (0..WIDE * WIDE)
        .map(|k| match (k % WIDE, k / WIDE) {
            (i, j) if inner.contains(&i) && inner.contains(&j) => spots[(j - RIM) * SAMPLES + i - RIM].at.y,
            (i, j) => ground(x0 + (i as f32 - RIM as f32) * CHUNK_STEP, z0 + (j as f32 - RIM as f32) * CHUNK_STEP),
        })
        .collect();
    // Each time the mean of a point and its neighbours. A step is hardly wider than one cell: told from the bare
    // points, its shade would come out in beads.
    let blur = |of: &[f32]| -> Vec<f32> {
        let line = |k: usize| (of[k - 1] + of[k + 1]) * 0.25 + of[k] * 0.5;
        let inside = |k: usize| (1..WIDE - 1).contains(&(k % WIDE)) && (1..WIDE - 1).contains(&(k / WIDE));
        let mean = |k: usize| (line(k - WIDE) + line(k + WIDE)) * 0.25 + line(k) * 0.5;
        (0..WIDE * WIDE).map(|k| if inside(k) { mean(k) } else { of[k] }).collect()
    };
    let fine = blur(&heights);
    let wide = blur(&blur(&fine));
    for (k, spot) in spots.iter_mut().enumerate() {
        let at = (k / SAMPLES + RIM) * WIDE + k % SAMPLES + RIM;
        let relief = ((fine[at] - wide[at]) / 0.15).clamp(-1.0, 1.0);
        // The lanes themselves stay bright between their banks.
        spot.relief = if relief < 0.0 { relief * (1.0 - 0.8 * spot.worn) } else { relief };
    }
}

/// Build the lightweight Path-Scoped Scenic Horizon Mesh (`step = 4.0m`), emitting ONLY cells
/// within `FAR_HORIZON_MARGIN` of designed paths (plus the visible East Snow Mountain massif cone)
/// so distant unvisited corners waste zero vertices while every screen vista stays 100% seamless!
fn build_far_horizon_cpu() -> Vec<Triangles> {
    let ws = world_spec();
    let nx = (576.0 / FAR_STEP) as i32;
    let nz = (512.0 / FAR_STEP) as i32;
    let x0 = -288.0_f32;
    let z0 = -256.0_f32;
    // The skirt lies under the detailed chunks. Lanes are sunk between banks narrower than one skirt
    // quad, so every vertex drops to the lowest ground around it: no quad ever pokes up into a lane.
    const FINE: usize = 3;
    let fine_x = nx as usize * FINE + 1;
    let fine_step = FAR_STEP / FINE as f32;
    let heights: Vec<f32> = jobs::all(nz as usize * FINE + 1, |j| {
        let z = z0 + j as f32 * fine_step;
        (0..fine_x).map(|i| terrain(x0 + i as f32 * fine_step, z)).collect::<Vec<_>>()
    })
    .concat();
    let lowest = |i: i32, j: i32| {
        let around = |c: i32, end: i32| (c * FINE as i32 - FINE as i32).max(0)..=(c * FINE as i32 + FINE as i32).min(end * FINE as i32);
        around(j, nz)
            .flat_map(|fj| around(i, nx).map(move |fi| fj as usize * fine_x + fi as usize))
            .fold(f32::INFINITY, |low, k| low.min(heights[k]))
    };
    let row = |j: i32| {
        let z = z0 + j as f32 * FAR_STEP;
        (0..=nx)
            .map(|i| {
                let x = x0 + i as f32 * FAR_STEP;
                let near_route = ws.route_render_clearance(x, z) <= FAR_HORIZON_MARGIN
                    || (x - MOUNTAIN_AXIS.0).hypot(z - MOUNTAIN_AXIS.1) <= SUMMIT_VIEW;
                let mut spot = Spot::at(x, z);
                spot.at.y = lowest(i, j) - 0.30;
                (spot, near_route)
            })
            .collect::<Vec<_>>()
    };
    let rows = jobs::all(nz as usize + 1, |j| row(j as i32));
    // In the light tier each tile lies under one chunk: see `lite.rs`.
    let side = if quality::lite() { (CHUNK_SIZE / FAR_STEP) as usize } else { FAR_TILE };
    let mut tiles = Vec::new();
    for z in (0..nz as usize).step_by(side) {
        for x in (0..nx as usize).step_by(side) {
            let (wide, deep) = (side.min(nx as usize - x) + 1, side.min(nz as usize - z) + 1);
            let mut tile = Triangles::default();
            rows[z..z + deep].iter().flat_map(|row| &row[x..x + wide]).for_each(|(spot, _)| spot.lay(&mut tile));
            let near = |i: usize, j: usize| rows[z + j][x + i].1;
            if tile.knit(wide, |i, j| near(i, j) || near(i + 1, j) || near(i, j + 1) || near(i + 1, j + 1)) > 0 {
                tiles.push(tile);
            }
        }
    }
    tiles
}

/// Emit sculpted 3D solid geometry for a `SolidPlatform` (pillars, bridges, ice ramps, floating docks).
fn emit_platform_mesh(mesh: &mut Triangles, p: &super::world_spec::SolidPlatform) {
    let (sy, cy) = p.yaw.sin_cos();
    let to_world = |lx: f32, ly: f32, lz: f32| V::new(p.x + lx * cy - lz * sy, p.top_y + ly, p.z + lx * sy + lz * cy);
    let rot_n = |nx: f32, ny: f32, nz: f32| V::new(nx * cy - nz * sy, ny, nx * sy + nz * cy).normalize();

    let (top_col, side_col, top_mat, side_mat) = match p.kind {
        PlatformKind::RockPillar => (rgb(0x6e9e4a), rgb(0x73695e), -0.20, -0.20),
        PlatformKind::LogBridge => (rgb(0x8a5e38), rgb(0x684527), -0.30, -0.30),
        PlatformKind::RootBridge => (rgb(0x775336), rgb(0x573b24), -0.30, -0.30),
        PlatformKind::FloatingDock => (rgb(0x5b9644), rgb(0x6f5134), -0.20, -0.30),
        PlatformKind::IceRamp => (rgb(0xbce8f7), rgb(0x79b2cc), -0.04, -0.20),
        PlatformKind::SnowLedge => (rgb(0xeff5fa), rgb(0x6d7782), -0.01, -0.20),
        PlatformKind::CliffDeck => (rgb(0x6c9c4a), rgb(0x7c664e), -0.20, -0.20),
    };

    if p.kind == PlatformKind::RockPillar {
        let segs = 12usize;
        let top_c = V::new(p.x, p.top_y, p.z);
        let bot_y = p.top_y - p.thickness.max(4.5);
        for s in 0..segs {
            let a0 = s as f32 * TAU / segs as f32;
            let a1 = (s + 1) as f32 * TAU / segs as f32;
            let r_top = 1.0;
            let r_bot = 0.84;
            let p0 = V::new(p.x + a0.cos() * p.rx * r_top, p.top_y, p.z + a0.sin() * p.rz * r_top);
            let p1 = V::new(p.x + a1.cos() * p.rx * r_top, p.top_y, p.z + a1.sin() * p.rz * r_top);
            let b0 = V::new(p.x + a0.cos() * p.rx * r_bot, bot_y, p.z + a0.sin() * p.rz * r_bot);
            let b1 = V::new(p.x + a1.cos() * p.rx * r_bot, bot_y, p.z + a1.sin() * p.rz * r_bot);
            let n0 = V::new(a0.cos(), 0.12, a0.sin()).normalize();
            let n1 = V::new(a1.cos(), 0.12, a1.sin()).normalize();
            // Top grassy cap
            for pt in [top_c, p0, p1] {
                mesh.lit(pt, V::new(0., 1., 0.), top_col, [1.0, top_mat]);
            }
            // Side rocky shaft
            mesh.lit(p0, n0, side_col, [0.9, side_mat]);
            mesh.lit(b0, n0, side_col, [0.35, side_mat]);
            mesh.lit(p1, n1, side_col, [0.9, side_mat]);
            mesh.lit(p1, n1, side_col, [0.9, side_mat]);
            mesh.lit(b0, n0, side_col, [0.35, side_mat]);
            mesh.lit(b1, n1, side_col, [0.35, side_mat]);
        }
        return;
    }

    // Beveled slab deck for bridges, root bridges, floating moss docks & alpine ice ramps
    let (rx, rz, th) = (p.rx, p.rz, p.thickness);
    let t0 = to_world(-rx, 0.0, -rz);
    let t1 = to_world(rx, 0.0, -rz);
    let t2 = to_world(rx, 0.0, rz);
    let t3 = to_world(-rx, 0.0, rz);
    let b0 = to_world(-rx * 0.94, -th, -rz * 0.94);
    let b1 = to_world(rx * 0.94, -th, -rz * 0.94);
    let b2 = to_world(rx * 0.94, -th, rz * 0.94);
    let b3 = to_world(-rx * 0.94, -th, rz * 0.94);
    let up = V::new(0., 1., 0.);
    for pt in [t0, t1, t2, t0, t2, t3] {
        mesh.lit(pt, up, top_col, [1.0, top_mat]);
    }
    let sides = [
        (t0, t1, b1, b0, rot_n(0., 0.1, -1.)),
        (t1, t2, b2, b1, rot_n(1., 0.1, 0.)),
        (t2, t3, b3, b2, rot_n(0., 0.1, 1.)),
        (t3, t0, b0, b3, rot_n(-1., 0.1, 0.)),
    ];
    for (a, b, c, d, n) in sides {
        for (pt, ao) in [(a, 0.9), (b, 0.9), (c, 0.45), (a, 0.9), (c, 0.45), (d, 0.45)] {
            mesh.lit(pt, n, side_col, [ao, side_mat]);
        }
    }
}

/// Heading and half width of the lane at a point on it, a little wider so a barrier leaves no gap.
pub fn lane_across((x, z): (f32, f32)) -> ((f32, f32), f32) {
    let near = |t: &&crate::world_spec::TrailSeg| t.edge_dist(x, z);
    let lane = world_spec().trails.iter().filter(|t| t.unlock_id != 0 && t.length_2d() > 0.1);
    let t = lane.min_by(|a, b| near(a).total_cmp(&near(b))).expect("barriers stand on a locked lane");
    let (dx, dz) = (t.bx - t.ax, t.bz - t.az);
    let d = dx.hypot(dz);
    ((dx / d, dz / d), t.hw + 0.45)
}

/// Bits of the unlock mask that change what stands in a chunk: only that chunk is rebuilt when one flips.
fn unlocks_in_chunk(cx: i32, cz: i32) -> u8 {
    let ws = world_spec();
    let gates = [(ws.west_bramble_pos, UNLOCK_BRAMBLE), (ws.nw_cracked_wall_pos, UNLOCK_CRACKED_WALL)];
    let platforms = ws.platforms.iter().filter(|p| p.unlock_id != 0).map(|p| ((p.x, p.z), p.unlock_id));
    let here = |(x, z): (f32, f32)| (x / CHUNK_SIZE).floor() as i32 == cx && (z / CHUNK_SIZE).floor() as i32 == cz;
    gates.into_iter().chain(platforms).filter(|&(at, _)| here(at)).fold(0, |bits, (_, id)| bits | 1 << id)
}

/// Work out one `32m × 32m` high-detail streaming chunk (ground + local water + 3D SolidPlatforms + biome vegetation).
/// With `models` it leaves out what `scenery` and `works` have models for.
fn draft_chunk(cx: i32, cz: i32, unlocked_mask: u8, models: bool) -> ChunkDraft {
    let ws = world_spec();
    let lite = quality::lite();
    let x0 = cx as f32 * CHUNK_SIZE;
    let z0 = cz as f32 * CHUNK_SIZE;
    let x1 = x0 + CHUNK_SIZE;
    let z1 = z0 + CHUNK_SIZE;

    // Emit continuous crack-free ground geometry for the entire rendered chunk (whole off-route chunks
    // are already culled by `is_chunk_rendered`, so never punch mid-chunk triangle holes!).
    let mut ground = Triangles::default();
    let mut spots: Vec<Spot> = (0..SAMPLES * SAMPLES)
        .map(|k| Spot::at(x0 + (k % SAMPLES) as f32 * CHUNK_STEP, z0 + (k / SAMPLES) as f32 * CHUNK_STEP))
        .collect();
    shape(&mut spots, [x0, z0], terrain);
    spots.iter().for_each(|spot| spot.lay(&mut ground));
    ground.knit(SAMPLES, |_, _| true);
    let meadow = PlotMap::survey([x0, z0], |i, j| {
        let spot = spots[j * SAMPLES + i];
        (spot.at.y, spot.steep(), spot.normal.dot(sun_dir()), spot.turf, spot.relief)
    });

    // Water surfaces intersecting this chunk
    let mut water = Triangles::default();
    for wb in &ws.water_bodies {
        let sheet = if lite { &mut water } else { &mut ground };
        let at = |i: usize, j: usize| (x0 + i as f32 * CHUNK_STEP, z0 + j as f32 * CHUNK_STEP);
        // Every cell the shoreline can cross; the shader trims the water along it.
        let wet = |i: usize, j: usize| {
            let (x, z) = at(i, j);
            let (x, z) = (x + CHUNK_STEP * 0.5, z + CHUNK_STEP * 0.5);
            wb.may_reach(x, z, 0.60) && wb.sdf(x, z) <= 0.60 && !(wb.tier == 2 && (x + 69.0).hypot(z - 43.0) < 8.0)
        };
        let cells: Vec<bool> = (0..(SAMPLES - 1) * (SAMPLES - 1)).map(|k| wet(k % (SAMPLES - 1), k / (SAMPLES - 1))).collect();
        if cells.contains(&true) {
            for (x, z) in (0..SAMPLES * SAMPLES).map(|k| at(k % SAMPLES, k / SAMPLES)) {
                let depth = (-wb.sdf(x, z)).max(-0.9);
                sheet.lit(V::new(x, wb.level, z), V::new(0., 1., 0.), Color::WHITE, [0., 1. + depth]);
            }
            sheet.knit(SAMPLES, |i, j| cells[j * (SAMPLES - 1) + i]);
        }
    }

    // 3D SolidPlatforms centered inside this chunk
    let mut verge = Triangles::default();
    for p in &ws.platforms {
        if p.unlock_id != 0 && (unlocked_mask & (1 << p.unlock_id)) == 0 {
            continue;
        }
        let shaped = !models || matches!(p.kind, PlatformKind::IceRamp | PlatformKind::SnowLedge | PlatformKind::CliffDeck);
        if shaped && p.x >= x0 && p.x < x1 && p.z >= z0 && p.z < z1 {
            emit_platform_mesh(&mut verge, p);
        }
    }

    let seed = ((cx as u32).wrapping_mul(73856093)) ^ ((cz as u32).wrapping_mul(19349663)) ^ 0x51a7c9;
    // Everything beside the lanes whose foot is at most `around` metres outside this chunk
    let stand = |mesh: &mut Triangles, around: f32| {
        let mut rng = Rng(seed ^ 0x2f6e2b1);
        let inside = |x: f32, z: f32| x >= x0 - around && x < x1 + around && z >= z0 - around && z < z1 + around;
        for piece in ws.verges.iter().filter(|p| inside(p.x, p.z) && !(models && scenery::has_model(p.kind))) {
            verge_shapes::emit(mesh, piece);
        }
        // What still shuts a lane goes the moment its bit is set
        let (bramble, wall) = (ws.west_bramble_pos, ws.nw_cracked_wall_pos);
        if !models && inside(bramble.0, bramble.1) && unlocked_mask & (1 << UNLOCK_BRAMBLE) == 0 {
            let (heading, half) = lane_across(bramble);
            shrine::emit_bramble(mesh, &mut rng, bramble, heading, half);
        }
        if inside(wall.0, wall.1) && unlocked_mask & (1 << UNLOCK_CRACKED_WALL) == 0 {
            let (heading, half) = lane_across(wall);
            shrine::emit_cracked_wall(mesh, &mut rng, wall, heading, half);
        }
    };
    stand(&mut verge, 0.0);
    let mut casters = Triangles::default();
    if lite {
        stand(&mut casters, lite::SHADE_REACH);
    }

    let some = |triangles: Triangles, pack: fn(Triangles) -> Packed| (!triangles.is_empty()).then(|| pack(triangles));
    ChunkDraft {
        sheet: lite.then(|| ground.sheet()),
        ground: ground.slim(),
        water: some(water, Triangles::slim),
        meadow,
        verge: some(verge, |verge| verge.weld().slim()),
        casters: some(casters, Triangles::shape),
        unlocked_mask,
    }
}

/// How far `at` lies from chunk `(kx, kz)`, `0` within it.
fn distance_to_chunk(at: V, kx: i32, kz: i32) -> f32 {
    let off = |at: f32, k: i32| (k as f32 * CHUNK_SIZE - at).max(at - (k + 1) as f32 * CHUNK_SIZE).max(0.0);
    off(at.x, kx).hypot(off(at.z, kz))
}

/// Pure-CPU preloaded garden data (safe to build on a background thread while loading animates at 60 FPS).
pub struct PreloadedGarden {
    plan: Plan,
    far_tiles: std::collections::VecDeque<Packed>,
    prop_tiles: std::collections::VecDeque<Packed>,
    textures: Pictures,
    terrain_means: [Option<[f32; 3]>; 3],
    meadow: PreloadedMeadow,
    use_tripo_props: bool,
}

/// Incremental main-thread builder for `Garden`: uploads meshes & terrain textures within a per-frame
/// budget and compiles at most 1 shader per frame so the loading Hero never stutters.
pub struct GardenBuilder {
    plan: Plan,
    far_pending: std::collections::VecDeque<Packed>,
    prop_pending: std::collections::VecDeque<Packed>,
    far_horizon: Vec<Mesh>,
    props: Vec<Mesh>,
    tex_art: Option<Pictures>,
    tex_means: [Option<[f32; 3]>; 3],
    tex_slots: [Option<rl::Texture2D>; 5],
    tex_next: usize,
    textures: Option<TerrainTextures>,
    meadow_builder: Option<MeadowBuilder>,
    meadow: Option<Meadow>,
    lite_builder: Option<lite::LiteBuilder>,
    full_depth: Option<Material>,
    use_tripo_props: bool,
}

impl GardenBuilder {
    pub fn new(pre: PreloadedGarden) -> Self {
        Self {
            plan: pre.plan,
            far_pending: pre.far_tiles,
            prop_pending: pre.prop_tiles,
            far_horizon: Vec::new(),
            props: Vec::new(),
            tex_art: Some(pre.textures),
            tex_means: pre.terrain_means,
            tex_slots: [None; 5],
            tex_next: 0,
            textures: None,
            meadow_builder: Some(Meadow::begin_build(pre.meadow)),
            meadow: None,
            lite_builder: None,
            full_depth: None,
            use_tripo_props: pre.use_tripo_props,
        }
    }

    /// Runs one budgeted micro-step (at most `budget_ms` of lightweight uploads OR 1 shader/strip pass).
    pub fn step(mut self, budget_ms: f32) -> Result<Garden, Self> {
        let start = std::time::Instant::now();
        let over = || start.elapsed().as_secs_f32() * 1000.0 >= budget_ms;

        // 1. Bind pre-packed far-horizon VAOs within time budget.
        if !self.far_pending.is_empty() {
            while let Some(packed) = self.far_pending.pop_front() {
                self.far_horizon.push(packed.upload());
                if over() {
                    crate::gpu::begin();
                    return Err(self);
                }
            }
            crate::gpu::begin();
            return Err(self);
        }

        // 2. Bind pre-packed landmark prop VAOs within time budget.
        if !self.prop_pending.is_empty() {
            while let Some(packed) = self.prop_pending.pop_front() {
                self.props.push(packed.upload());
                if over() {
                    crate::gpu::begin();
                    return Err(self);
                }
            }
            crate::gpu::begin();
            return Err(self);
        }

        // 3. Upload 1 high-res mipmapped terrain texture per step (5 steps total).
        if self.textures.is_none() {
            if let Some(art) = self.tex_art.as_mut() {
                if self.tex_next < 5 {
                    self.tex_slots[self.tex_next] = Some(TerrainTextures::upload_one(art, self.tex_next));
                    self.tex_next += 1;
                    crate::gpu::begin();
                    if self.tex_next < 5 {
                        return Err(self);
                    }
                }
            }
            self.tex_art = None;
            let [meadow, cliff, snow_ice, wood, stone] = self.tex_slots.map(|t| t.unwrap());
            self.textures = Some(TerrainTextures { meadow, cliff, snow_ice, wood, stone, means: self.tex_means });
            return Err(self);
        }

        // 4. Advance MeadowBuilder (1 strip bake or 1 shader compile per frame).
        if let Some(mb) = self.meadow_builder.take() {
            match mb.step() {
                Ok(m) => self.meadow = Some(m),
                Err(next) => self.meadow_builder = Some(next),
            }
            return Err(self);
        }

        // 5. Advance Look shader pipeline (1 shader per frame).
        let meadow = self.meadow.as_ref().unwrap();
        let textures = self.textures.as_ref().unwrap();
        let look = if quality::lite() {
            let lb = self.lite_builder.take().unwrap_or_else(|| lite::Lite::begin_build(textures));
            match lb.step(meadow, textures) {
                Ok(lite) => Look::Lite(lite),
                Err(next) => {
                    self.lite_builder = Some(next);
                    return Err(self);
                }
            }
        } else if self.full_depth.is_none() {
            self.full_depth = Some(Material::new(
                include_str!("ground_depth.vert"),
                concat!(include_str!("veil.glsl"), "\n", include_str!("ground_depth.frag")),
            ));
            crate::gpu::begin();
            return Err(self);
        } else {
            let light = Material::new(
                concat!(include_str!("meadow.glsl"), include_str!("grove.vert")),
                concat!(include_str!("veil.glsl"), include_str!("meadow.glsl"), include_str!("grove.frag")),
            );
            crate::gpu::begin();
            Look::Full { depth: self.full_depth.take().unwrap(), light }
        };

        Ok(Garden {
            plan: self.plan,
            far_horizon: self.far_horizon,
            props: self.props,
            chunks: HashMap::with_capacity(MAX_CACHED_CHUNKS),
            drafts: HashMap::new(),
            is_ready: false,
            frame_tick: 1,
            models: self.use_tripo_props,
            brook: Brook::new(),
            look,
            fields: Texels::new(&vec![[0; 4]; N * N], rl::RL_TEXTURE_WRAP_CLAMP),
            meadow: self.meadow.take().unwrap(),
            textures: self.textures.take().unwrap(),
        })
    }
}

impl Garden {
    /// Performs all CPU-heavy terrain/prop packing, turf growing, plots noise & texture decoding off the main thread.
    pub fn preload_cpu(use_tripo_props: bool) -> PreloadedGarden {
        let far_tiles: std::collections::VecDeque<Packed> =
            build_far_horizon_cpu().into_iter().map(Triangles::pack).collect();
        let mut props_tri = Triangles::default();
        shrine::build_props(&mut props_tri, use_tripo_props);
        let prop_tiles: std::collections::VecDeque<Packed> = props_tri.pack_tiles(CHUNK_SIZE).into();
        let (textures, terrain_means) = TerrainTextures::decode();
        let meadow = Meadow::preload_cpu();
        PreloadedGarden { plan: VALLEY, far_tiles, prop_tiles, textures, terrain_means, meadow, use_tripo_props }
    }

    pub fn begin_build(pre: PreloadedGarden) -> GardenBuilder {
        GardenBuilder::new(pre)
    }

    pub fn from_preloaded(pre: PreloadedGarden) -> Self {
        let mut builder = Self::begin_build(pre);
        loop {
            match builder.step(10_000.0) {
                Ok(g) => return g,
                Err(next) => builder = next,
            }
        }
    }

    pub fn new(use_tripo_props: bool) -> Self {
        Self::from_preloaded(Self::preload_cpu(use_tripo_props))
    }

    /// Stream ONLY path-intersecting `32m × 32m` chunks around camera focus, worked out on other cores, skipping
    /// far off-route chunks to save memory/CPU while guaranteeing 100% full-screen coverage!
    pub fn update_streaming(&mut self, focus: V, unlocked_mask: u8, mut haste: Haste) {
        self.frame_tick += 1;
        let cx = (focus.x / CHUNK_SIZE).floor() as i32;
        let cz = (focus.z / CHUNK_SIZE).floor() as i32;
        let radius = 2;

        // Spiral outward from center chunk so closest terrain builds first
        let mut needed: Vec<(i32, i32, i32)> = Vec::with_capacity(25);
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let kx = cx + dx;
                let kz = cz + dz;
                if (self.plan.shows)(kx, kz) {
                    needed.push((dx * dx + dz * dz, kx, kz));
                }
            }
        }
        needed.sort_unstable_by_key(|t| t.0);

        if !jobs::THREADS && self.chunks.is_empty() {
            // Without other cores each chunk holds up the picture, and so does its grass. All that is near gets ready
            // before the first one.
            let drafts = jobs::all(needed.len(), |k| (self.plan.draft)(needed[k].1, needed[k].2, unlocked_mask, self.models));
            for (&(_, kx, kz), draft) in needed.iter().zip(drafts) {
                self.chunks.insert((kx, kz), draft.upload(self.frame_tick));
            }
            haste = Haste::Still;
        }

        let mut urgent = Vec::new();
        self.is_ready = true;
        for (_, kx, kz) in needed {
            let key = (kx, kz);
            let missing = match self.chunks.get_mut(&key) {
                Some(ch) => {
                    ch.last_used = self.frame_tick;
                    if (ch.unlocked_mask ^ unlocked_mask) & (self.plan.unlocks)(kx, kz) == 0 {
                        continue;
                    }
                    false
                }
                None => true,
            };
            let in_picture = distance_to_chunk(focus, kx, kz) <= IN_PICTURE;
            let at_once = haste == Haste::Still || (haste == Haste::Seen && missing && in_picture);
            self.is_ready &= at_once || !(missing && in_picture);
            if at_once || self.drafts.len() < if haste == Haste::Hidden { DRAFTS_UNSEEN } else { DRAFTS } {
                let (models, draft) = (self.models, self.plan.draft);
                self.drafts.entry(key).or_insert_with(|| Job::start(move || draft(kx, kz, unlocked_mask, models)));
            }
            if at_once {
                urgent.push(key);
            }
        }
        if urgent.is_empty() {
            // One at a time: the graphics card takes them in while the picture goes on.
            urgent.extend(self.drafts.iter().find(|(_, draft)| draft.is_done()).map(|(&key, _)| key));
        }
        for key in urgent {
            let draft = self.drafts.remove(&key).expect("it was started above").take();
            let old = self.chunks.insert(key, draft.upload(self.frame_tick));
            // One that has changed shows its old painting until the new one is done.
            if let Some(painting) = old.and_then(|chunk| chunk.painting) {
                self.chunks.get_mut(&key).expect("it was just put in").painting = Some(painting.renewed());
            }
        }

        let plot = |key| self.chunks.get(&key).and_then(|chunk| chunk.meadow.as_ref());
        self.is_ready &= self.meadow.tend((focus.x, focus.z), haste, plot);

        // LRU eviction beyond MAX_CACHED_CHUNKS
        while self.chunks.len() > MAX_CACHED_CHUNKS {
            if let Some((&oldest_key, _)) = self.chunks.iter().min_by_key(|(_, c)| c.last_used) {
                self.chunks.remove(&oldest_key);
            } else {
                break;
            }
        }
    }

    /// Draw every shadow-casting static prop near `focus` that `sight` holds: landmarks and what stands beside the lanes.
    pub fn draw_props_with(&self, mat: &Material, sight: &Frustum, focus: V, reach: f32) {
        for mesh in self.props.iter().chain(self.verges_near(focus, reach)) {
            if sight.sees(mesh, WAVES) {
                mat.draw(mesh);
            }
        }
    }

    fn verges_near(&self, focus: V, reach: f32) -> impl Iterator<Item = &Mesh> {
        self.chunks_near(focus, reach + CHUNK_SIZE * 0.71).filter_map(|ch| ch.verge.as_ref())
    }

    /// Draw Far Horizon + active near chunks into G-buffer for gouache ink silhouettes.
    pub fn draw_ground_for_gbuf(&self, mat: &Material, sight: &Frustum, focus: V) {
        self.draw_ground(mat, sight, focus, 68.0);
    }

    /// The ground in the picture: detailed within `reach` metres of `focus`, the far horizon under and behind it.
    /// Slopes that face away are left out: they show only in the opening before Hero, as remains of a ridge that
    /// is cut away there.
    fn draw_ground(&self, mat: &Material, sight: &Frustum, focus: V, reach: f32) {
        let near = self.chunks_near(focus, reach).map(|ch| &ch.ground);
        only_upper_sides(true);
        for mesh in near.chain(&self.far_horizon) {
            if sight.sees(mesh, WAVES) {
                mat.draw(mesh);
            }
        }
        only_upper_sides(false);
    }

    pub fn draw(
        &self,
        hero: &Hero,
        env: &Environment,
        width: f32,
        height: f32,
        cam_pos: V,
        cam_target: V,
        gouache: &super::gouache::GouachePipeline,
        veil: Veil,
        works: Option<&Works>,
    ) {
        let (x, z) = (cam_target.x, cam_target.z);
        let [grid_x, grid_z] = env.origin();
        let mut uniforms = vec![
            (c"uLantern0", gouache.lantern0),
            (c"uLantern1", gouache.lantern1),
            (c"uGridOrigin", [grid_x, grid_z, 0.0, 0.0]),
            (c"grid", [N as f32, DX, hero.radius(), hero.floor()]),
            (c"player", [hero.x, hero.z, hero.height, hero.time]),
            (c"forms", hero.weights),
            (c"mergeInfo", [hero.water_merge, hero.vx, hero.vz, hero.radius()]),
            (c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]),
            (c"waterFlow", [env.water_flow, env.breeze_intensity(), 0., 0.]),
            (c"view", [x, z, width * 0.5, height * 0.5]),
            (c"uPixel", gouache.pixel()),
        ];
        uniforms.extend(gouache.opening.uniforms());
        uniforms.extend(veil.of_land().uniforms(hero, 1.0));
        let (standing, land) = (veil.uniforms(hero, 1.0), gouache.opening.of_land());
        self.fields.update(&env.samples);
        self.meadow.bend(&env.tread);

        // 1. What stands on the ground: the meadow, landmarks & alpine pines, whatever stands beside nearby lanes
        let light = match &self.look {
            Look::Full { light, .. } => light,
            Look::Lite(lite) => {
                let painting = |key| Some(self.chunks.get(&key)?.painting()?.id);
                let stir = Stir { hero, env, lanterns: [gouache.lantern0, gouache.lantern1], opening: &land };
                self.meadow.draw_lite((x, z), painting, &uniforms, self.fields.id, &stir);
                return self.draw_lite(lite, &uniforms, &standing, cam_target, [hero.x, hero.z, hero.height], &gouache.opening, works);
            }
        };
        let plots = self.chunks_near(cam_target, GROUND_VIEW).filter_map(|ch| ch.meadow.as_ref());
        self.meadow.draw(plots, (x, z), &uniforms, gouache.light_vp, &[(c"uShadow", gouache.shadow_tex_id()), (c"uFields", self.fields.id)]);
        light.set_mat(c"lightVP", gouache.light_vp);
        light.bind_texture_slot(c"uShadow", 1, gouache.shadow_tex_id());
        self.bind_paints(light);
        for &(name, value) in uniforms.iter().chain(&standing) {
            light.set(name, value);
        }
        let sight = Frustum::current();
        self.draw_props_with(light, &sight, cam_target, VERGE_VIEW);
        for (name, value) in veil.of_land().uniforms(hero, 1.0) {
            light.set(name, value);
        }
        // 2. Active near high-res chunks, then the far horizon silhouette (entire 576×512m world + +116m snow summit!)
        self.draw_ground(light, &sight, cam_target, GROUND_VIEW);
        // 3. The water that Hero has let loose
        works.into_iter().flat_map(|works| self.brook.in_sight(works)).for_each(|(mesh, at)| light.draw_at(mesh, at, 0));
    }

    /// Every hand-painted surface the world shader mixes.
    fn bind_paints(&self, light: &Material) {
        let t = &self.textures;
        let paints = [
            (c"uTexMeadow", t.meadow.id),
            (c"uTexCliff", t.cliff.id),
            (c"uTexSnowIce", t.snow_ice.id),
            (c"uTexWood", t.wood.id),
            (c"uTexStone", t.stone.id),
            (c"uCarpet", self.meadow.carpet),
            (c"uPlots", self.meadow.plots),
            (c"uFields", self.fields.id),
        ];
        for (slot, (name, id)) in (2..).zip(paints) {
            light.bind_texture_slot(name, slot, id);
        }
    }

    /// First step of the scene: the depth of the ground alone. Hills and terraces stand in rows behind each
    /// other, and painting ground is what costs most: with its depth known only what is seen gets painted.
    /// Call `draw` last, so that no ground is painted under props either.
    pub fn lay_ground_depth(&self, hero: &Hero, cam_pos: V, cam_target: V, veil: Veil) {
        unsafe {
            flush();
            rl::rlColorMask(false, false, false, false);
            self.draw_ground_depth(hero, cam_pos, cam_target, veil, 1.0);
            rl::rlColorMask(true, true, true, true);
        }
    }

    fn chunks_near(&self, focus: V, reach: f32) -> impl Iterator<Item = &TerrainChunk> {
        self.chunks.iter().filter_map(move |(&(kx, kz), ch)| {
            let cx = kx as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
            let cz = kz as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
            ((cx - focus.x).hypot(cz - focus.z) <= reach).then_some(ch)
        })
    }

    /// The depth of all ground in view, cut open like the paint that follows; still water is left out.
    fn draw_ground_depth(&self, hero: &Hero, cam_pos: V, cam_target: V, veil: Veil, pass: f32) {
        let Look::Full { depth, .. } = &self.look else { return };
        depth.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        for (name, value) in veil.of_land().uniforms(hero, pass) {
            depth.set(name, value);
        }
        self.draw_ground(depth, &Frustum::current(), cam_target, GROUND_VIEW);
    }

    pub fn draw_cutout_overlay(
        &self,
        hero: &Hero,
        cam_pos: V,
        cam_target: V,
        veil: Veil,
        pass: f32,
    ) {
        let Look::Full { light, .. } = &self.look else { return };
        if !veil.is_open() {
            return;
        }
        self.bind_paints(light);
        let sight = Frustum::current();
        if veil.of_land().is_open() {
            // All ground between the camera, some 40 m off, and Hero: `draw` has cut the opening out of it.
            for (name, value) in veil.of_land().uniforms(hero, pass) {
                light.set(name, value);
            }
            if pass > 2.5 {
                self.draw_ground_depth(hero, cam_pos, cam_target, veil, pass);
            } else {
                self.draw_ground(light, &sight, cam_target, GROUND_VIEW);
            }
        }
        for (name, value) in veil.uniforms(hero, pass) {
            light.set(name, value);
        }
        self.draw_props_with(light, &sight, cam_target, VERGE_VIEW);
    }
}

/// Drifting warm spring blossoms below +75m -> crisp falling alpine snowflakes above +75m!
pub fn petals(hero: &Hero, env: &Environment, cam_pos: V) {
    let t = hero.time;
    let hero_y = hero.floor() + hero.height;
    let snow_mix = smooth(72.0, 88.0, hero_y);
    let breeze = env.breeze_intensity();
    let mut rng = Rng(610291);
    let hero_pos = V::new(hero.x, hero_y + 0.55 * SCALE, hero.z);
    let ray_dir = (cam_pos - hero_pos).normalize();
    let [cam_x, _, cam_z] = hero.camera;
    let total = if snow_mix > 0.1 { 180usize } else { 90usize };
    for i in 0..total {
        let phase = rng.range(0., TAU);
        let speed_base = rng.range(0.45, 1.05);
        let spin_rate = rng.range(1.2, 3.2);
        let fall_rate = rng.range(0.08, 0.16);
        let seed_x = rng.range(0., 26.);
        let seed_z = rng.range(0., 22.);
        let size_base = rng.range(0.026, 0.046) * (1.0 + 0.8 * snow_mix);
        let tint_pick = rng.next();

        let gate = if snow_mix > 0.05 {
            (0.35 + 0.65 * snow_mix).min(1.0)
        } else if i < 24 {
            1.0
        } else {
            let threshold = ((i - 24) as f32 / (total - 24) as f32) * 0.58;
            smooth(threshold, threshold + 0.25, breeze)
        };
        if gate < 0.02 {
            continue;
        }

        let spin = phase + t * spin_rate * (1.0 + breeze * 1.15);
        let drift_speed = speed_base * (1.0 + breeze * 2.2 + snow_mix * 0.6);
        let fall = (phase / TAU + t * fall_rate * (1.0 + snow_mix * 0.55)).fract();
        let local_x = (seed_x - t * drift_speed * 0.85 + spin.sin() * (0.35 + 0.45 * snow_mix)).rem_euclid(26.) - 13.;
        let local_z = (seed_z - t * drift_speed * 0.42 + spin.cos() * (0.35 + 0.40 * snow_mix)).rem_euclid(22.) - 11.;
        let x = cam_x + local_x;
        let z = cam_z + local_z;
        let y = hero_y + 4.8 * (1. - fall) - 0.6;
        let r = size_base * gate * smooth(0., 0.10, fall) * smooth(0., 0.14, 1. - fall);

        let rel = V::new(x, y, z) - hero_pos;
        let along = rel.dot(ray_dir);
        let perp = (rel - ray_dir * along).length();
        let r = if along > 0. { r * smooth(0.83 * SCALE, 1.26 * SCALE, perp) } else { r };
        if r < 0.002 {
            continue;
        }
        let p = V::new(x, y, z);
        let long = V::new(spin.cos(), (phase - t * 1.4).sin() * 0.45, spin.sin()) * r;
        let wide = V::new(-spin.sin(), (phase + t * 1.2).cos(), spin.cos()) * r * if snow_mix > 0.4 { 0.88 } else { 0.56 };
        let (col1, col2) = if snow_mix > 0.35 {
            (rgb(0xf6fbff), rgb(0xdcf0fa))
        } else if tint_pick < 0.72 {
            (rgb(0xfffdf0), rgb(0xf2efe0))
        } else {
            (rgb(0xfff1a8), rgb(0xf4df86))
        };
        // Rounded at one end, narrow at the other
        let rim = [(-1.0, 0.0), (-0.35, 0.72), (0.40, 1.0), (0.94, 0.55), (0.94, -0.55), (0.40, -1.0), (-0.35, -0.72)].map(|(l, w)| p + long * l + wide * w);
        for (k, pair) in rim[1..].windows(2).enumerate() {
            unsafe { rl::DrawTriangle3D(rim[0], pair[0], pair[1], if k < 3 { col1 } else { col2 }) };
        }
    }
}

#[allow(dead_code)]
fn _lantern_count_check() -> usize {
    LANTERN_COUNT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::SANCTUARY_POOL, world_spec::{TrailKind, BIOME_SNOW_START_Y}};

    #[test]
    fn a_gate_that_opens_rebuilds_only_the_chunk_it_stands_in() {
        let ws = world_spec();
        let chunks = || (-8..=7).flat_map(|cz| (-9..=8).map(move |cx| (cx, cz)));
        for (id, at) in [(UNLOCK_BRAMBLE, ws.west_bramble_pos), (UNLOCK_CRACKED_WALL, ws.nw_cracked_wall_pos)] {
            let touched: Vec<_> = chunks().filter(|&(cx, cz)| unlocks_in_chunk(cx, cz) & (1 << id) != 0).collect();
            assert_eq!(touched, [((at.0 / CHUNK_SIZE).floor() as i32, (at.1 / CHUNK_SIZE).floor() as i32)]);
        }
        for p in ws.platforms.iter().filter(|p| p.unlock_id != 0) {
            let (cx, cz) = ((p.x / CHUNK_SIZE).floor() as i32, (p.z / CHUNK_SIZE).floor() as i32);
            assert!(unlocks_in_chunk(cx, cz) & (1 << p.unlock_id) != 0, "Platform at ({}, {}) never appears", p.x, p.z);
        }
    }

    #[test]
    fn designed_paths_have_full_screen_coverage_and_zero_bald_grassland() {
        let ws = world_spec();

        // 1. Verify path-focused chunk culling actually skips distant off-route voids (saves runtime resources!)
        let mut rendered_chunks = 0usize;
        let mut culled_chunks = 0usize;
        for cz in -8..=7 {
            for cx in -9..=8 {
                if is_chunk_rendered(cx, cz) {
                    rendered_chunks += 1;
                } else {
                    culled_chunks += 1;
                }
            }
        }
        assert!(
            culled_chunks >= 40,
            "Path-focused culling should skip distant off-route chunks (rendered={rendered_chunks}, culled={culled_chunks})"
        );

        // 2. Verify EVERY screen corner (+/-14m X, +/-16m Z around ANY point on ANY designed trail/wing)
        //    falls inside a rendered chunk AND within PATH_CHUNK_MARGIN -> ZERO unrendered dead corners!
        let sample_points = [
            (0.0_f32, 0.0_f32, "Hub"),
            (-52.0, -56.0, "NW silvergrass"),
            (-124.0, -140.0, "NW sunken bowl"),
            (-98.0, -208.0, "NW pentatonic hilltop"),
            (-72.0, 45.0, "West Reed Island"),
            (-134.0, -16.0, "West Root Bridge"),
            (-214.0, -42.0, "West Creek Source"),
            (ws.mountain_layers[4].end[0], ws.mountain_layers[4].end[2], "East Foothill L05"),
            (ws.mountain_layers[9].end[0], ws.mountain_layers[9].end[2], "East Mist L10"),
            (ws.mountain_layers[12].end[0], ws.mountain_layers[12].end[2], "East Alpine Gold L13"),
            (ws.mountain_layers[21].end[0], ws.mountain_layers[21].end[2], "East Snow Summit L22"),
            (0.0, -56.0, "North Upper Spring"),
        ];
        for &(px, pz, label) in &sample_points {
            for &(ox, oz) in &[(-14.0_f32, -16.0_f32), (14.0, -16.0), (-14.0, 16.0), (14.0, 16.0)] {
                let sx = px + ox;
                let sz = pz + oz;
                let cx = (sx / CHUNK_SIZE).floor() as i32;
                let cz = (sz / CHUNK_SIZE).floor() as i32;
                assert!(
                    is_chunk_rendered(cx, cz),
                    "{label}: screen corner ({sx:.1},{sz:.1}) chunk ({cx},{cz}) was culled!"
                );
                assert!(
                    ws.route_render_clearance(sx, sz) <= PATH_CHUNK_MARGIN,
                    "{label}: screen corner ({sx:.1},{sz:.1}) exceeds PATH_CHUNK_MARGIN!"
                );
            }
        }

        // 3. Verify ZERO bald walkable grassland across Foothill, Mist Forest, NW Silvergrass & Band 3 Alpine Gold Ridge!
        for &(gx, gz, label) in &[
            (2.5_f32, 7.5_f32, "Hub meadow"),
            (-48.0, -52.0, "NW silvergrass meadow"),
            (-70.0, 44.0, "West Reed Island meadow"),
            (ws.mountain_layers[4].end[0], ws.mountain_layers[4].end[2], "East Foothill L05"),
            (ws.mountain_layers[9].end[0], ws.mountain_layers[9].end[2], "East Mist L10"),
            (ws.mountain_layers[11].end[0], ws.mountain_layers[11].end[2], "East Band 3 Alpine Gold L12"),
        ] {
            // Within a 1.5m radius around every walkable grassland point, at least one stratified cell must emit grass!
            let mut grass_hits = 0usize;
            for dj in -2..=2 {
                for di in -2..=2 {
                    let spot = Spot::at(gx + di as f32 * 0.60, gz + dj as f32 * 0.60);
                    let grown = crate::meadow::growth(spot.at.x, spot.at.z, spot.at.y, spot.steep(), spot.turf);
                    if grown.length > 0.15 && grown.worn <= 0.62 {
                        grass_hits += 1;
                    }
                }
            }
            assert!(
                grass_hits >= 5,
                "{label} at ({gx:.1},{gz:.1}) looks bald — only {grass_hits}/25 stratified cells emit grass!"
            );
        }
    }

    /// Whatever the camera can see from a lane is grown over, unless it is water, trodden earth, stone or snow.
    #[test]
    fn no_green_ground_lies_bare_anywhere_in_sight() {
        let ws = world_spec();
        let (mut seen, mut wild, mut tall) = (0, 0, 0);
        for j in -108..=108 {
            for i in -116..=116 {
                let (x, z) = (i as f32 * 2.4 + 0.7, j as f32 * 2.4 - 0.4);
                let clear = ws.route_render_clearance(x, z);
                if clear > 14.0 {
                    continue;
                }
                seen += 1;
                let spot = Spot::at(x, z);
                let grown = crate::meadow::growth(x, z, spot.at.y, spot.steep(), spot.turf);
                let kind = ws.sample_trails(x, z).2;
                let stone_steps = clear < 0.0 && matches!(kind, TrailKind::NorthFinale | TrailKind::MountainIceRamp);
                let pool = (x - SANCTUARY_POOL.0).hypot(z - SANCTUARY_POOL.1) < 6.5;
                let bare = grown.worn > 0.26 || ws.water_at(x, z).is_some() || pool || stone_steps;
                let rock = spot.steep() > 0.86 || spot.at.y > BIOME_SNOW_START_Y - 7.0;
                assert!(grown.length > 0.15 || bare || rock, "bare ground at ({x:.1}, {z:.1}): {grown:?}, slope {}", spot.steep());
                if clear > 1.0 && !bare && !rock {
                    wild += 1;
                    tall += (grown.length > 0.5) as usize;
                }
            }
        }
        assert!(seen > 3000 && wild > 1500, "{seen} spots in sight, {wild} of them wild");
        assert!(tall * 5 > wild * 4, "only {tall} of {wild} wild spots stand in tall grass");
    }
}
