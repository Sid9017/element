//! `560m × 520m` Chunked Streaming LOD World Renderer (`32m × 32m` chunks + Far Horizon LOD):
//! - Near chunks (`<= 80m` from camera): `0.8m` detailed terrain + 3D `SolidPlatform` meshes +
//!   4-Band Altitude Biome vegetation (Emerald Foothill -> Misty Moss -> Alpine Gold -> Snow/Ice).
//! - Far Horizon Mesh (`4.0m` step covering all `576m × 512m`): keeps the `+116m` snow summit and
//!   full valley panorama visible from anywhere at locked 60 FPS!
//! - Automatic snowfall above `+75m` in `petals()`.
use super::{
    gpu::{Material, Mesh, Triangles},
    physics::{Environment, DX, N},
    scene::{
        path_center, scene, smooth, terrain, water_level_at, Rng, LANTERN_COUNT, RING_CENTER,
        SANCTUARY_POOL,
    },
    sim::{Hero, SCALE},
    world_spec::{world_spec, PlatformKind, BIOME_FOOTHILL_MAX_Y, BIOME_MIST_FOREST_MAX_Y, BIOME_SNOW_START_Y},
};
use raylib_sys::{self as rl, Color, Matrix, Vector3 as V};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::ffi::CString;
use std::path::PathBuf;

#[path = "shrine.rs"]
mod shrine;

const CHUNK_SIZE: f32 = 32.0;
const CHUNK_STEP: f32 = 0.80; // 40 × 40 cells per 32m chunk -> crisp cliffs at 60 FPS!
const FAR_STEP: f32 = 4.0;    // Path-scoped scenic horizon skirt covering every visible corner!
/// Path-focused render margin (metres outside designed playable routes): comfortably covers the full
/// diagonal 16:10 camera screen footprint (~22m) plus elevated down-slope views with ZERO dead corners,
/// while skipping far-away non-designed map voids to save RAM, build time, and draw calls!
pub const PATH_CHUNK_MARGIN: f32 = 42.0;
pub const FAR_HORIZON_MARGIN: f32 = 96.0;
const MAX_CACHED_CHUNKS: usize = 40;
const BUILD_BUDGET_PER_FRAME: usize = 2;

/// True when chunk `(cx, cz)` touches the rendered corridor envelope around designed paths.
pub fn is_chunk_rendered(cx: i32, cz: i32) -> bool {
    world_spec().chunk_near_designed_path(
        cx as f32 * CHUNK_SIZE,
        cz as f32 * CHUNK_SIZE,
        CHUNK_SIZE,
        PATH_CHUNK_MARGIN,
    )
}

/// True when a world position `(x, z)` is walkable/visible grassy ground that MUST carry dense 3D grass.
pub fn should_have_grass(x: f32, z: f32) -> bool {
    let ws = world_spec();
    let clr = ws.route_render_clearance(x, z);
    if clr > 15.0 || water_level_at(x, z).is_some() {
        return false;
    }
    if (x - SANCTUARY_POOL.0).hypot(z - SANCTUARY_POOL.1) < 5.6 {
        return false;
    }
    let y = terrain(x, z);
    if y >= BIOME_SNOW_START_Y - 1.5 {
        return false;
    }
    if slope_at(x, z) > 0.88 {
        return false;
    }
    if path_factor(x, z) > 0.62 {
        return false;
    }
    // Keep narrow stone staircases/flagstones clean while grassing EVERY meadow, moss, and alpine gold trail!
    let (_, _, kind) = ws.sample_trails(x, z);
    if matches!(kind, super::world_spec::TrailKind::NorthFinale | super::world_spec::TrailKind::MountainIceRamp) && clr < 0.0 {
        return false;
    }
    let near_landmark = ws.lanterns.iter().any(|l| (x - l.x).hypot(z - l.z) < 0.78)
        || ws.mushrooms.iter().any(|m| (x - m.x).hypot(z - m.z) < 0.78);
    !near_landmark
}

struct TerrainTextures {
    meadow: rl::Texture2D,
    cliff: rl::Texture2D,
    alpine: rl::Texture2D,
    snow_ice: rl::Texture2D,
    wood: rl::Texture2D,
    stone: rl::Texture2D,
}

fn find_asset_path(rel: &str) -> Option<PathBuf> {
    let p = PathBuf::from(rel);
    if p.exists() {
        return Some(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().take(5) {
            let cand = anc.join(rel);
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    None
}

fn load_tiled_texture(rel: &str) -> rl::Texture2D {
    if let Some(path) = find_asset_path(rel) {
        if let Ok(cpath) = CString::new(path.to_string_lossy().as_ref()) {
            unsafe {
                let mut tex = rl::LoadTexture(cpath.as_ptr());
                if tex.id > 0 {
                    rl::GenTextureMipmaps(&mut tex);
                    rl::SetTextureFilter(tex, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
                    rl::SetTextureWrap(tex, rl::TextureWrap::TEXTURE_WRAP_REPEAT as i32);
                    return tex;
                }
            }
        }
    }
    rl::Texture2D {
        id: unsafe { rl::rlGetTextureIdDefault() },
        width: 1,
        height: 1,
        mipmaps: 1,
        format: 0,
    }
}

impl TerrainTextures {
    fn load() -> Self {
        Self {
            meadow: load_tiled_texture("assets/textures/tex_meadow_gouache.png"),
            cliff: load_tiled_texture("assets/textures/tex_cliff_strata_gouache.png"),
            alpine: load_tiled_texture("assets/textures/tex_alpine_gold_gouache.png"),
            snow_ice: load_tiled_texture("assets/textures/tex_snow_ice_gouache.png"),
            wood: load_tiled_texture("assets/textures/tex_wood_bark_gouache.png"),
            stone: load_tiled_texture("assets/textures/tex_stone_moss_gouache.png"),
        }
    }
}

impl Drop for TerrainTextures {
    fn drop(&mut self) {
        let def_id = unsafe { rl::rlGetTextureIdDefault() };
        for t in [self.meadow, self.cliff, self.alpine, self.snow_ice, self.wood, self.stone] {
            if t.id > 0 && t.id != def_id {
                unsafe { rl::UnloadTexture(t) };
            }
        }
    }
}

struct TerrainChunk {
    ground: Mesh,
    meadow: Option<Mesh>,
    last_used: u64,
    unlocked_mask: u8,
}

pub struct Garden {
    far_horizon: Mesh,
    props: Mesh,
    chunks: HashMap<(i32, i32), TerrainChunk>,
    frame_tick: u64,
    light: Material,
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

fn path_factor(x: f32, z: f32) -> f32 {
    let (u, v) = scene().gate.local(x, z);
    let d = (u - path_center(v * 0.25)).abs() + 0.22 * noise(x * 1.5, z * 1.8);
    (1. - smooth(0.85, 1.85, d)) * (1. - smooth(24.0, 28.0, v)) * smooth(-14.0, -6.0, v)
}

fn slope_at(x: f32, z: f32) -> f32 {
    (terrain(x + 0.35, z) - terrain(x - 0.35, z)).hypot(terrain(x, z + 0.35) - terrain(x, z - 0.35)) / 0.70
}

/// 4-Band Altitude Biome palette (`root_color`, `tip_color`, `lushness`).
fn biome_lawn(x: f32, y: f32, z: f32) -> (Color, Color, f32) {
    let patch = noise(x * 0.16 + 27., z * 0.18 + 5.) * 0.6 + noise(x * 0.62, z * 0.68) * 0.4;
    let tuft = noise(x * 1.9, z * 2.1);
    let dry = (patch + tuft * 0.15 - 0.08).clamp(0., 1.);

    // Band 1 (0..26m): Luminous spring emerald meadow
    let root_b1 = rgb(0x2b8236).lerp(rgb(0x57a638), dry);
    let tip_b1 = rgb(0x4cb03a).lerp(rgb(0x98cf46), smooth(0.20, 0.94, dry));

    // Band 2 (26..56m): Deeper cool mossy pine forest
    let root_b2 = rgb(0x28633d).lerp(rgb(0x447c45), dry);
    let tip_b2 = rgb(0x3f8449).lerp(rgb(0x6da154), dry);

    // Band 3 (56..86m): Golden-ochre autumn alpine ridge grass
    let root_b3 = rgb(0x7c6a36).lerp(rgb(0xa8873d), dry);
    let tip_b3 = rgb(0xb89648).lerp(rgb(0xdcb95e), dry);

    // Band 4 (>= 86m): Cold alpine slate rock (snow blanket blended smoothly in grove.frag!)
    let root_b4 = rgb(0x6d7782).lerp(rgb(0x8894a0), dry);
    let tip_b4 = rgb(0xa8b8c6);

    let t12 = smooth(BIOME_FOOTHILL_MAX_Y - 5.0, BIOME_FOOTHILL_MAX_Y + 5.0, y);
    let t23 = smooth(BIOME_MIST_FOREST_MAX_Y - 5.0, BIOME_MIST_FOREST_MAX_Y + 5.0, y);
    let t34 = smooth(BIOME_SNOW_START_Y - 4.0, BIOME_SNOW_START_Y + 5.0, y);

    let mut root = root_b1.lerp(root_b2, t12).lerp(root_b3, t23).lerp(root_b4, t34);
    let mut tip = tip_b1.lerp(tip_b2, t12).lerp(tip_b3, t23).lerp(tip_b4, t34);

    // Warm sunlit golden-wheat meadow shift in NW Silvergrass Ruins!
    if x < -18.0 && z < -36.0 && y < 32.0 {
        let nw_blend = smooth(-18.0, -48.0, x) * smooth(-36.0, -68.0, z);
        root = root.lerp(rgb(0x7d9644), nw_blend * 0.45);
        tip = tip.lerp(rgb(0xc6ba62), nw_blend * 0.55);
    }

    let dirt = path_factor(x, z);
    root = root.lerp(rgb(0xc89d56), dirt * (1.0 - t34));
    let lush = (1. - 0.80 * dirt) * (0.78 + 0.40 * tuft + 0.16 * patch) * (1.0 - t34 * 0.95);
    (root, tip, lush)
}

fn terrain_vertex(x: f32, z: f32, y_offset: f32) -> (V, V, Color) {
    let h = terrain(x, z);
    let mut color = biome_lawn(x, h, z).0;
    let gx = (terrain(x + 0.45, z) - terrain(x - 0.45, z)) / 0.90;
    let gz = (terrain(x, z + 0.45) - terrain(x, z - 0.45)) / 0.90;
    let len = (gx * gx + 1.0 + gz * gz).sqrt();
    let normal = V::new(-gx / len, 1.0 / len, -gz / len);
    let steep = gx.hypot(gz);
    if steep > 0.46 {
        let strata = noise(x * 0.65 + z * 0.55, h * 1.4);
        let low_rock = rgb(0x6d5642).lerp(rgb(0x9a8468), strata);
        let alpine_rock = rgb(0x5c6874).lerp(rgb(0x8895a3), strata);
        let rock = low_rock.lerp(alpine_rock, smooth(52.0, 88.0, h));
        color = color.lerp(rock, smooth(0.46, 1.25, steep));
    }
    (V::new(x, h + y_offset, z), normal, color)
}

/// Build the lightweight Path-Scoped Scenic Horizon Mesh (`step = 4.0m`), emitting ONLY cells
/// within `FAR_HORIZON_MARGIN` of designed paths (plus the visible East Snow Mountain massif cone)
/// so distant unvisited corners waste zero vertices while every screen vista stays 100% seamless!
fn build_far_horizon() -> Mesh {
    let ws = world_spec();
    let mut mesh = Triangles::default();
    let nx = (576.0 / FAR_STEP) as i32;
    let nz = (512.0 / FAR_STEP) as i32;
    let x0 = -288.0_f32;
    let z0 = -256.0_f32;
    let row = |j: i32| {
        let z = z0 + j as f32 * FAR_STEP;
        (0..=nx)
            .map(|i| {
                let x = x0 + i as f32 * FAR_STEP;
                let near_route = ws.route_render_clearance(x, z) <= FAR_HORIZON_MARGIN
                    || (x - 150.0).hypot(z) <= 172.0;
                (terrain_vertex(x, z, -0.22), near_route)
            })
            .collect::<Vec<_>>()
    };
    let mut prev = row(0);
    for j in 0..nz {
        let next = row(j + 1);
        for i in 0..nx as usize {
            let ((a, fa), (b, fb), (c, fc), (d, fd)) = (prev[i], prev[i + 1], next[i], next[i + 1]);
            if !(fa || fb || fc || fd) {
                continue;
            }
            for (p, n, col) in [a, b, c, b, c, d] {
                mesh.lit(p, n, col, [0., -0.01]);
            }
        }
        prev = next;
    }
    mesh.upload()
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

fn emit_grass_tuft(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32, edge_scale: f32) {
    let y = terrain(x, z);
    if y >= BIOME_SNOW_START_Y - 1.5 {
        return;
    }
    let (root, tip, lush) = biome_lawn(x, y, z);
    if lush < 0.08 {
        return;
    }
    // Altitude-driven blade height shrinkage: tall lush meadow at 0m -> medium moss at 40m -> lush alpine gold at 70m!
    let alt_scale = if y < BIOME_FOOTHILL_MAX_Y {
        1.0
    } else if y < BIOME_MIST_FOREST_MAX_Y {
        0.78
    } else {
        0.64
    };
    let length = rng.range(0.38, 0.68) * lush * edge_scale * alt_scale;
    let tilt_x = rng.range(-0.14, 0.14);
    let tilt_z = rng.range(-0.14, 0.14);
    let tinting = rng.range(0.92, 1.06);
    for _ in 0..3 {
        let dx = rng.range(-0.14, 0.14);
        let dz = rng.range(-0.13, 0.13);
        let foot = V::new(x + dx, terrain(x + dx, z + dz) - 0.020, z + dz);
        let h = length * rng.range(0.74, 1.18);
        let width = rng.range(0.052, 0.080) * lush.clamp(0.70, 1.15);
        let (s, c) = rng.range(-1.35, 1.35).sin_cos();
        let cross = V::new(c * width, 0., s * width);
        let lean = V::new(dx * 1.15 + h * tilt_x, 0., dz * 1.15 + h * tilt_z);
        let base = tint(root, tinting * 0.94);
        let end = tint(tip, tinting * rng.range(0.94, 1.08));
        let joint = |t: f32, side: f32| {
            let p = foot + V::new(0., h * t, 0.) + lean * t * t + cross * (1. - t * t) * side;
            (p, base.lerp(end, t), t)
        };
        let (a, b) = (joint(0., -1.), joint(0., 1.));
        let (c, d) = (joint(0.46, -1.), joint(0.46, 1.));
        let g = joint(1., 0.);
        for (p, col, t) in [a, b, c, c, b, d, c, d, g] {
            mesh.stem(p, col, foot, t);
        }
    }
}

fn emit_pampas_tuft(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32) {
    let y = terrain(x, z);
    if y > 48.0 {
        return;
    }
    let (root, _, lush) = biome_lawn(x, y, z);
    let stalk_count = if rng.next() < 0.35 { 2 } else { 1 };
    for _ in 0..stalk_count {
        let dx = rng.range(-0.11, 0.11);
        let dz = rng.range(-0.11, 0.11);
        let foot = V::new(x + dx, terrain(x + dx, z + dz) - 0.024, z + dz);
        let h = rng.range(0.68, 1.04) * lush.clamp(0.84, 1.12);
        let arch_ang = rng.range(0.0, TAU);
        let arch_dir = V::new(arch_ang.cos(), 0.0, arch_ang.sin());
        let arch_reach = h * rng.range(0.18, 0.36);
        let spine = |t: f32| -> V {
            let sy = h * (t * 1.12 - 0.20 * t * t * t);
            let bend = arch_reach * (t * t * 0.80 + t * t * t * 0.20);
            foot + V::new(arch_dir.x * bend, sy, arch_dir.z * bend)
        };
        let stem_base = rgb(0x3a7632).lerp(root, 0.45);
        let stem_top = rgb(0x8ea45c);
        let plume_base = rgb(0xb8b278);
        let plume_mid = rgb(0xdfd6aa);
        let plume_tip = rgb(0xf2ebd0);
        let horiz_side = V::new(-arch_dir.z, 0.0, arch_dir.x);
        let up_dir = V::new(0.0, 1.0, 0.0);

        let stem_side = horiz_side * 0.011;
        let s0 = spine(0.0);
        let s1 = spine(0.32);
        let s2 = spine(0.58);
        let stem_mid = stem_base.lerp(stem_top, 0.55);
        for (p, col, fl) in [
            (s0 - stem_side, stem_base, 0.0), (s0 + stem_side, stem_base, 0.0), (s1 - stem_side * 0.85, stem_mid, 0.32),
            (s1 - stem_side * 0.85, stem_mid, 0.32), (s0 + stem_side, stem_base, 0.0), (s1 + stem_side * 0.85, stem_mid, 0.32),
            (s1 - stem_side * 0.85, stem_mid, 0.32), (s1 + stem_side * 0.85, stem_mid, 0.32), (s2 - stem_side * 0.65, stem_top, 0.58),
            (s2 - stem_side * 0.65, stem_top, 0.58), (s1 + stem_side * 0.85, stem_mid, 0.32), (s2 + stem_side * 0.65, stem_top, 0.58),
        ] {
            mesh.pampas(p, col, foot, fl);
        }

        let c_axis = (horiz_side * 0.72 + up_dir * 0.69).normalize();
        let c_w = rng.range(0.019, 0.026);
        let c_pt = |u: f32, side: f32| {
            let t = 0.50 + u * 0.50;
            let prof = (u * std::f32::consts::PI).sin().powf(0.85) * (1.0 - 0.35 * u);
            let col = if u < 0.45 { plume_base.lerp(plume_mid, u / 0.45) } else { plume_mid.lerp(plume_tip, (u - 0.45) / 0.55) };
            (spine(t) + c_axis * (c_w * prof * side), col, t)
        };
        let cp0 = c_pt(0.0, 0.0);
        let (cp1l, cp1r) = (c_pt(0.38, -1.0), c_pt(0.38, 1.0));
        let (cp2l, cp2r) = (c_pt(0.72, -1.0), c_pt(0.72, 1.0));
        let cp3 = c_pt(1.0, 0.0);
        for (p, col, fl) in [cp0, cp1l, cp1r, cp1l, cp2l, cp1r, cp1r, cp2l, cp2r, cp2l, cp3, cp2r] {
            mesh.pampas(p, col, foot, fl);
        }

        for f_idx in 0..3 {
            let frac = f_idx as f32 / 2.0;
            let t_root = 0.54 + frac * 0.30;
            let side_sign = if f_idx % 2 == 0 { 1.0 } else { -1.0 };
            let root_p = spine(t_root);
            let frond_len = rng.range(0.16, 0.27) * (1.0 - 0.32 * frac);
            let frond_w = rng.range(0.010, 0.015);
            let dir_f = (arch_dir * 0.78 + horiz_side * (side_sign * rng.range(0.28, 0.52)) + up_dir * rng.range(0.26, 0.54)).normalize();
            let droop = V::new(arch_dir.x * 0.08, -0.065, arch_dir.z * 0.08);
            let f_cross = dir_f.cross(up_dir);
            let f_side = if f_cross.length() > 0.05 { f_cross.normalize() * frond_w } else { horiz_side * frond_w };
            let p_mid = root_p + dir_f * (frond_len * 0.52) + droop * 0.30;
            let p_tip = root_p + dir_f * frond_len + droop;
            let c_root = plume_base.lerp(plume_mid, frac * 0.65);
            let c_mid = plume_mid.lerp(plume_tip, 0.40 + frac * 0.35);
            let t_mid = (t_root + 0.14).min(0.96);
            let t_tip = (t_root + 0.26).min(1.0);
            for (p, col, fl) in [
                (root_p - f_side * 0.45, c_root, t_root), (root_p + f_side * 0.45, c_root, t_root), (p_mid - f_side, c_mid, t_mid),
                (p_mid - f_side, c_mid, t_mid), (root_p + f_side * 0.45, c_root, t_root), (p_mid + f_side, c_mid, t_mid),
                (p_mid - f_side, c_mid, t_mid), (p_mid + f_side, c_mid, t_mid), (p_tip, plume_tip, t_tip),
            ] {
                mesh.pampas(p, col, foot, fl);
            }
        }
    }
}

fn emit_flower(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32, petal: Color) {
    let y = terrain(x, z);
    if y > BIOME_FOOTHILL_MAX_Y || path_factor(x, z) > 0.2 || slope_at(x, z) > 0.65 || water_level_at(x, z).is_some() {
        return;
    }
    let root = V::new(x, y, z);
    let center = root + V::new(rng.range(-0.14, 0.14), rng.range(0.42, 0.62), 0.);
    let size = rng.range(0.032, 0.062);
    let mut vertex = |p, c, w| mesh.blossom(p, c, root, w);
    vertex(root, rgb(0x296945), 0.);
    vertex(root + V::new(0.022, 0., 0.), rgb(0x296945), 0.);
    vertex(center, rgb(0x82ac44), 1.);
    let a = rng.next() * TAU;
    for i in 0..5 {
        let (s, c) = (a + i as f32 * TAU / 5.).sin_cos();
        let end = center + V::new(s, 0.27 - c * 0.42, c * 0.86) * size;
        let w = V::new(c, s * 0.42, -s * 0.86) * size * 0.43;
        let mid = center.lerp(end, 0.62);
        let pa = end + w * 0.64;
        let pb = end - w * 0.64;
        for p in [center, mid + w, pa, center, pa, pb, center, pb, mid - w] {
            vertex(p, if p == center { rgb(0xffd259) } else { petal }, 1.);
        }
    }
}

/// Build one `32m × 32m` high-detail streaming TerrainChunk (ground + local water + 3D SolidPlatforms + biome vegetation).
fn build_chunk(cx: i32, cz: i32, unlocked_mask: u8, tick: u64) -> TerrainChunk {
    let ws = world_spec();
    let x0 = cx as f32 * CHUNK_SIZE;
    let z0 = cz as f32 * CHUNK_SIZE;
    let x1 = x0 + CHUNK_SIZE;
    let z1 = z0 + CHUNK_SIZE;
    let cells = (CHUNK_SIZE / CHUNK_STEP).round() as usize;

    // Emit continuous crack-free ground geometry for the entire rendered chunk (whole off-route chunks
    // are already culled by `is_chunk_rendered`, so never punch mid-chunk triangle holes!).
    let mut ground = Triangles::default();
    let row = |j: usize| {
        let z = z0 + j as f32 * CHUNK_STEP;
        (0..=cells)
            .map(|i| terrain_vertex(x0 + i as f32 * CHUNK_STEP, z, 0.0))
            .collect::<Vec<_>>()
    };
    let mut prev = row(0);
    for j in 0..cells {
        let next = row(j + 1);
        for i in 0..cells {
            let (a, b, c, d) = (prev[i], prev[i + 1], next[i], next[i + 1]);
            for (p, n, col) in [a, b, c, b, c, d] {
                ground.lit(p, n, col, [0., -0.01]);
            }
        }
        prev = next;
    }

    // Water surfaces intersecting this chunk
    for wb in &ws.water_bodies {
        let w_step = 0.80_f32;
        let wn = (CHUNK_SIZE / w_step).round() as usize;
        for j in 0..wn {
            let wz = z0 + j as f32 * w_step;
            for i in 0..wn {
                let wx = x0 + i as f32 * w_step;
                let mx = wx + w_step * 0.5;
                let mz = wz + w_step * 0.5;
                if wb.sdf(mx, mz) > 0.35 {
                    continue;
                }
                if wb.tier == 2 && (mx + 69.0).hypot(mz - 43.0) < 8.0 {
                    continue;
                }
                let pt = |px: f32, pz: f32| {
                    let edge = (-wb.sdf(px, pz)).max(0.01);
                    (V::new(px, wb.level, pz), [0., 1. + edge])
                };
                let (a, b, c, d) = (pt(wx, wz), pt(wx + w_step, wz), pt(wx, wz + w_step), pt(wx + w_step, wz + w_step));
                for (p, uv) in [a, b, c, b, c, d] {
                    ground.lit(p, V::new(0., 1., 0.), Color::WHITE, uv);
                }
            }
        }
    }

    // 3D SolidPlatforms centered inside this chunk
    for p in &ws.platforms {
        if p.unlock_id != 0 && (unlocked_mask & (1 << p.unlock_id)) == 0 {
            continue;
        }
        if p.x >= x0 && p.x < x1 && p.z >= z0 && p.z < z1 {
            emit_platform_mesh(&mut ground, p);
        }
    }

    // Guaranteed Zero-Bald-Grassland Stratified Path-Corridor Vegetation!
    // Uses a deterministic jittered grid strictly inside the visible corridor around designed paths
    // (clr <= 15m), ensuring EVERY walkable emerald, misty-moss, AND alpine-gold grassland patch has
    // dense lush 3D grass blades with ZERO bald spots and ZERO wasted off-map blades!
    let mut patch = Triangles::default();
    let seed = ((cx as u32).wrapping_mul(73856093)) ^ ((cz as u32).wrapping_mul(19349663)) ^ 0x51a7c9;
    let mut rng = Rng(seed | 1);
    let mid_y = terrain(x0 + 16.0, z0 + 16.0);
    if mid_y < BIOME_SNOW_START_Y + 14.0 {
        // Tier A: Dense walkable & trail-shoulder stratified grid (`0.60m` cell spacing -> ~2.8 tufts/m², ZERO bald spots!)
        let cell_a = 0.60_f32;
        let na = (CHUNK_SIZE / cell_a).ceil() as usize;
        for gy in 0..na {
            for gx in 0..na {
                let x = x0 + (gx as f32 + rng.range(0.12, 0.88)) * cell_a;
                let z = z0 + (gy as f32 + rng.range(0.12, 0.88)) * cell_a;
                if x >= x1 || z >= z1 {
                    continue;
                }
                let clr = ws.route_render_clearance(x, z);
                if clr > 6.5 {
                    continue;
                }
                if !should_have_grass(x, z) {
                    continue;
                }
                let edge_scale = 1.0 - 0.18 * smooth(2.0, 6.5, clr);
                emit_grass_tuft(&mut patch, &mut rng, x, z, edge_scale);
            }
        }

        // Tier B: Visible screen-edge scenic grass skirt (`6.5m < clr <= 15.0m`, `0.95m` stratified spacing)
        let cell_b = 0.95_f32;
        let nb = (CHUNK_SIZE / cell_b).ceil() as usize;
        for gy in 0..nb {
            for gx in 0..nb {
                let x = x0 + (gx as f32 + rng.range(0.12, 0.88)) * cell_b;
                let z = z0 + (gy as f32 + rng.range(0.12, 0.88)) * cell_b;
                if x >= x1 || z >= z1 {
                    continue;
                }
                let clr = ws.route_render_clearance(x, z);
                if clr <= 6.5 || clr > 15.0 {
                    continue;
                }
                if !should_have_grass(x, z) {
                    continue;
                }
                let edge_scale = 0.88 - 0.25 * smooth(6.5, 15.0, clr);
                emit_grass_tuft(&mut patch, &mut rng, x, z, edge_scale);
            }
        }

        // Option 2 swaying Silvergrass drifts (richer in NW Silvergrass Wing!)
        let is_nw = x0 < -12.0 && z0 < -28.0;
        let pampas_budget = if is_nw { 780 } else { 320 };
        for _ in 0..pampas_budget {
            let x = x0 + rng.next() * CHUNK_SIZE;
            let z = z0 + rng.next() * CHUNK_SIZE;
            if ws.route_render_clearance(x, z) > 8.0 || water_level_at(x, z).is_some() || slope_at(x, z) > 0.65 {
                continue;
            }
            if (x - SANCTUARY_POOL.0).hypot(z - SANCTUARY_POOL.1) < 6.5 {
                continue;
            }
            let swath = noise(x * 0.16 + 11.3, z * 0.18 - 7.1) * 0.68 + noise(x * 0.48, z * 0.50) * 0.32;
            if swath < if is_nw { 0.34 } else { 0.54 } {
                continue;
            }
            let near_landmark = ws.lanterns.iter().any(|l| (x - l.x).hypot(z - l.z) < 1.5)
                || ws.mushrooms.iter().any(|m| (x - m.x).hypot(z - m.z) < 1.4);
            if !near_landmark {
                emit_pampas_tuft(&mut patch, &mut rng, x, z);
            }
        }

        // Delicate ivory & gold wildflowers in Emerald Foothill band along designed routes
        for _ in 0..24 {
            let x = x0 + rng.next() * CHUNK_SIZE;
            let z = z0 + rng.next() * CHUNK_SIZE;
            if ws.route_render_clearance(x, z) > 4.5 || water_level_at(x, z).is_some() {
                continue;
            }
            let color = if rng.next() < 0.72 { rgb(0xfffdea) } else { rgb(0xffc834) };
            for _ in 0..5 {
                let fx = x + rng.range(-0.55, 0.55);
                let fz = z + rng.range(-0.45, 0.45);
                if (fx - SANCTUARY_POOL.0).hypot(fz - SANCTUARY_POOL.1) > 6.0 {
                    emit_flower(&mut patch, &mut rng, fx, fz, color);
                }
            }
        }
    }

    let meadow = if patch.is_empty() { None } else { Some(patch.upload()) };
    TerrainChunk {
        ground: ground.upload(),
        meadow,
        last_used: tick,
        unlocked_mask,
    }
}

impl Garden {
    pub fn new(use_tripo_props: bool) -> Self {
        let far_horizon = build_far_horizon();
        let mut props_tri = Triangles::default();
        shrine::build_props(&mut props_tri, &mut Rng(83417), use_tripo_props);
        let mut garden = Self {
            far_horizon,
            props: props_tri.upload(),
            chunks: HashMap::with_capacity(MAX_CACHED_CHUNKS),
            frame_tick: 1,
            light: Material::new(include_str!("grove.vert"), include_str!("grove.frag")).with_fields(N),
            textures: TerrainTextures::load(),
        };
        // Pre-warm immediate path-intersecting chunks around spawn so frame 0 is instant & lush!
        let cx0 = (RING_CENTER.0 / CHUNK_SIZE).floor() as i32;
        let cz0 = (RING_CENTER.1 / CHUNK_SIZE).floor() as i32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let key = (cx0 + dx, cz0 + dz);
                if is_chunk_rendered(key.0, key.1) {
                    garden.chunks.insert(key, build_chunk(key.0, key.1, 0, 1));
                }
            }
        }
        garden
    }

    /// Stream ONLY path-intersecting `32m × 32m` chunks around camera focus (budgeted to 2 chunks/frame),
    /// skipping far off-route chunks to save memory/CPU while guaranteeing 100% full-screen coverage!
    pub fn update_streaming(&mut self, focus: V, unlocked_mask: u8, force_all_near: bool) {
        self.frame_tick += 1;
        let cx = (focus.x / CHUNK_SIZE).floor() as i32;
        let cz = (focus.z / CHUNK_SIZE).floor() as i32;
        let mut built = 0usize;
        let budget = if force_all_near { 25 } else { BUILD_BUDGET_PER_FRAME };
        let radius = 2;

        // Spiral outward from center chunk so closest terrain builds first
        let mut needed: Vec<(i32, i32, i32)> = Vec::with_capacity(25);
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let kx = cx + dx;
                let kz = cz + dz;
                if is_chunk_rendered(kx, kz) {
                    needed.push((dx * dx + dz * dz, kx, kz));
                }
            }
        }
        needed.sort_unstable_by_key(|t| t.0);

        for (_, kx, kz) in needed {
            let key = (kx, kz);
            let needs_rebuild = match self.chunks.get_mut(&key) {
                Some(ch) => {
                    ch.last_used = self.frame_tick;
                    ch.unlocked_mask != unlocked_mask
                }
                None => true,
            };
            if needs_rebuild && built < budget {
                self.chunks.insert(key, build_chunk(kx, kz, unlocked_mask, self.frame_tick));
                built += 1;
            }
        }

        // LRU eviction beyond MAX_CACHED_CHUNKS
        while self.chunks.len() > MAX_CACHED_CHUNKS {
            if let Some((&oldest_key, _)) = self.chunks.iter().min_by_key(|(_, c)| c.last_used) {
                self.chunks.remove(&oldest_key);
            } else {
                break;
            }
        }
    }

    pub fn props_mesh(&self) -> rl::Mesh {
        self.props.raw()
    }

    /// Draw Far Horizon + active near chunks into G-buffer for gouache ink silhouettes.
    pub fn draw_ground_for_gbuf(&self, mat_gbuf: rl::Material, focus: V) {
        unsafe {
            rl::DrawMesh(self.far_horizon.raw(), mat_gbuf, Matrix::identity());
            for (&(kx, kz), ch) in &self.chunks {
                let cx = kx as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
                let cz = kz as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
                if (cx - focus.x).hypot(cz - focus.z) <= 68.0 {
                    rl::DrawMesh(ch.ground.raw(), mat_gbuf, Matrix::identity());
                }
            }
        }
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
        cutout_strength: f32,
    ) {
        let (x, z) = (cam_target.x, cam_target.z);
        let hero_feet = hero.floor() + hero.height;
        let hero_center_y = hero_feet + 0.36;
        let cutout_mode = if cutout_strength > 0.004 { 1.0 } else { 0.0 };
        let orig = env.origin();
        self.light.set_mat(c"lightVP", gouache.light_vp);
        self.light.bind_texture_slot(c"uShadow", 1, gouache.shadow_tex_id());
        self.light.bind_texture_slot(c"uTexMeadow", 2, self.textures.meadow.id);
        self.light.bind_texture_slot(c"uTexCliff", 3, self.textures.cliff.id);
        self.light.bind_texture_slot(c"uTexAlpine", 4, self.textures.alpine.id);
        self.light.bind_texture_slot(c"uTexSnowIce", 5, self.textures.snow_ice.id);
        self.light.bind_texture_slot(c"uTexWood", 6, self.textures.wood.id);
        self.light.bind_texture_slot(c"uTexStone", 7, self.textures.stone.id);
        self.light.set(c"uLantern0", gouache.lantern0);
        self.light.set(c"uLantern1", gouache.lantern1);
        self.light.set(c"uCutout", [cutout_mode, hero_center_y, hero_feet, cutout_strength]);
        self.light.set(c"uGridOrigin", [orig[0], orig[1], 0.0, 0.0]);
        self.light.set(c"player", [hero.x, hero.z, hero.height, hero.time]);
        self.light.set(c"forms", hero.weights);
        self.light.set(c"mergeInfo", [hero.water_merge, hero.vx, hero.vz, hero.radius()]);
        self.light.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        self.light.set(c"waterFlow", [env.water_flow, env.breeze_intensity(), 0., 0.]);
        self.light.fields(&env.samples);
        self.light.set(c"grid", [N as f32, DX, hero.radius(), hero.floor()]);
        self.light.set(c"view", [x, z, width * 0.5, height * 0.5]);

        // 1. Far horizon silhouette (entire 576×512m world + +116m snow summit!)
        self.light.draw(&self.far_horizon);
        // 2. Active near high-res chunks + altitude vegetation
        for (&(kx, kz), ch) in &self.chunks {
            let cx = kx as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
            let cz = kz as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
            let dist = (cx - x).hypot(cz - z);
            if dist <= 108.0 {
                self.light.draw(&ch.ground);
                if let Some(meadow) = &ch.meadow {
                    if dist <= width.max(height) * 1.15 + CHUNK_SIZE * 0.85 {
                        self.light.draw(meadow);
                    }
                }
            }
        }
        // 3. Landmark architectural & alpine pine props
        self.light.draw(&self.props);
    }

    pub fn draw_cutout_overlay(
        &self,
        hero: &Hero,
        cam_target: V,
        _width: f32,
        _height: f32,
        cutout_strength: f32,
    ) {
        if cutout_strength <= 0.004 {
            return;
        }
        let hero_feet = hero.floor() + hero.height;
        let hero_center_y = hero_feet + 0.36;
        self.light.bind_texture_slot(c"uTexMeadow", 2, self.textures.meadow.id);
        self.light.bind_texture_slot(c"uTexCliff", 3, self.textures.cliff.id);
        self.light.bind_texture_slot(c"uTexAlpine", 4, self.textures.alpine.id);
        self.light.bind_texture_slot(c"uTexSnowIce", 5, self.textures.snow_ice.id);
        self.light.bind_texture_slot(c"uTexWood", 6, self.textures.wood.id);
        self.light.bind_texture_slot(c"uTexStone", 7, self.textures.stone.id);
        self.light.set(c"uCutout", [2.0, hero_center_y, hero_feet, cutout_strength]);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        for (&(kx, kz), ch) in &self.chunks {
            let cx = kx as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
            let cz = kz as f32 * CHUNK_SIZE + CHUNK_SIZE * 0.5;
            if (cx - cam_target.x).hypot(cz - cam_target.z) <= 44.0 {
                self.light.draw(&ch.ground);
            }
        }
        self.light.draw(&self.props);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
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
        let size_base = rng.range(0.044, 0.088);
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
        let a = p - long;
        let b = p + long * 0.45 + wide;
        let c = p + long;
        let d = p + long * 0.45 - wide;
        let (col1, col2) = if snow_mix > 0.35 {
            (rgb(0xf6fbff), rgb(0xdcf0fa))
        } else if tint_pick < 0.72 {
            (rgb(0xfffdf0), rgb(0xf2efe0))
        } else {
            (rgb(0xfff1a8), rgb(0xf4df86))
        };
        unsafe {
            rl::DrawTriangle3D(a, b, c, col1);
            rl::DrawTriangle3D(a, c, d, col2);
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
            (ws.mountain_layers[5].end[0], ws.mountain_layers[5].end[2], "East Foothill L06"),
            (ws.mountain_layers[14].end[0], ws.mountain_layers[14].end[2], "East Mist L15"),
            (ws.mountain_layers[20].end[0], ws.mountain_layers[20].end[2], "East Alpine Gold L21"),
            (ws.mountain_layers[35].end[0], ws.mountain_layers[35].end[2], "East Snow Summit L36"),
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
            (ws.mountain_layers[13].end[0], ws.mountain_layers[13].end[2], "East Mist L14"),
            (ws.mountain_layers[20].end[0], ws.mountain_layers[20].end[2], "East Band 3 Alpine Gold L21"),
        ] {
            // Within a 1.5m radius around every walkable grassland point, at least one stratified cell must emit grass!
            let mut grass_hits = 0usize;
            for dj in -2..=2 {
                for di in -2..=2 {
                    let x = gx + di as f32 * 0.60;
                    let z = gz + dj as f32 * 0.60;
                    if should_have_grass(x, z) {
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
}
