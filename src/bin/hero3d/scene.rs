//! Unified 160m × 110m winding oblique single-spine Chapter 1 valley ("原石静环 · 初醒"):
//! 8 terraced sub-zones, 6 side branches, 8 touch-ignited stone lanterns, and multi-tier water basins.
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const WATER_LEVEL: f32 = 1.50; // Zone 3 stagnant shallow creek
pub const Z4_WATER_LEVEL: f32 = 2.25; // Zone 4 fallen-log seesaw river crossing
pub const B4_WATER_LEVEL: f32 = 3.35; // Branch 4 shy moss-shell cove
pub const UPPER_WATER_LEVEL: f32 = 10.75; // Zone 8 high cliff spring pool (Ch.2 Water awakening)

pub const POST: f32 = 1.32;
pub const POST_BASE: f32 = 0.36;
pub const LAMP_BASE: f32 = 0.44;
pub const BEAM_BOTTOM: f32 = 1.72;

// 168m × 124m heightfield grid covering x ∈ [-84..+84], z ∈ [-62..+62] at 0.4m spacing.
pub const GRID: f32 = 0.4;
pub const GRID_X: std::ops::Range<i32> = -210..210;
pub const GRID_Z: std::ops::Range<i32> = -155..155;

pub const WORLD_MIN_X: f32 = -78.0;
pub const WORLD_MAX_X: f32 = 78.0;
pub const WORLD_MIN_Z: f32 = -60.0;
pub const WORLD_MAX_Z: f32 = 54.0;

// Zone 1: Stone Still Ring (SE sunny meadow, oblique standing stones).
pub const RING_CENTER: (f32, f32) = (56.0, 42.0);
pub const RING_RADIUS: f32 = 2.05;
pub const RING_ANGLE_OFFSET: f32 = 0.49;

// Three-Boulder Archway Gate at threshold between Zone 1 & Zone 2.
pub const GATE_POS: (f32, f32) = (37.5, 28.0);

// 8 Touch-Ignited Stone Lanterns (one per sub-zone threshold, checkpoint + fast travel).
pub const LANTERN_COUNT: usize = 8;
pub const LANTERN_POS: [(f32, f32); LANTERN_COUNT] = [
    (41.2, 29.8),  // #1 初醒之灯 (Zone 1 exit / before Three-Boulder Archway)
    (-6.8, 24.4),  // #2 越槛之灯 (Zone 2 exit / overlook to stagnant creek & Dewling)
    (4.8, 5.4),    // #3 结伴之灯 (Zone 3 exit / mid-river island before seesaw & Root Forest)
    (17.2, -13.6), // #4 新叶之灯 (Zone 4 exit / seepage pool bank after Dewling drinks)
    (-14.8, -20.6),// #5 听溪之灯 (Zone 5 exit / before northern wet narrow fissure)
    (-37.2, -33.4),// #6 共鸣之灯 (Zone 6 exit / mid-cliff terrace below Twin Resonant Pillars)
    (1.5, -48.5),  // #7 登崖之灯 (Zone 7 exit / past Bramble Core gatekeeper)
    (14.8, -51.5), // #8 望泉终幕之灯 (Zone 8 finale overlook facing Cliff Spring Pool)
];

// Key world landmarks shared across scene.rs, shrine.rs, garden.rs, water_fx.rs & story.rs.
pub const ROOT_HOLLOW_POS: (f32, f32) = (64.0, -15.5); // Branch 3: Hardwood Wedge altar
pub const SW_COVE_CENTER: (f32, f32) = (-61.0, -4.5);  // Branch 5: Dry Stone-Arch Cave + Resonant Stone
pub const RESONANCE_PILLAR_POS: (f32, f32) = (-33.5, -36.2); // Zone 7: Twin Resonant Standing Pillars
pub const RELIEF_ALCOVE_POS: (f32, f32) = (8.2, -53.8); // Zone 8: 3-Pebble Ancient Relief Alcove
pub const WIND_WHISTLE_POS: (f32, f32) = (-55.0, -49.5); // Branch 6: Leeward Wind-Whistle Spur
pub const HIDDEN_SPIRAL_POS: (f32, f32) = (45.2, 33.0);

// Zone 8 High Cliff Spring Pool (observed at Ch.1 finale; Water form awakens in Ch.2).
pub const UPPER_POOL_X: f32 = 22.8;
pub const UPPER_POOL_Z: f32 = -54.5;
pub const CASCADE_PLUNGE: (f32, f32) = (26.2, -50.2);
pub const WHEEL_PLUNGE: (f32, f32) = (21.6, -47.2);

pub fn standing_stone_pos(idx: usize) -> (f32, f32) {
    let a = RING_ANGLE_OFFSET + idx as f32 * (TAU * 0.25);
    (RING_CENTER.0 + a.cos() * RING_RADIUS, RING_CENTER.1 + a.sin() * RING_RADIUS)
}

#[derive(Clone, Copy)]
struct Seg {
    ax: f32,
    az: f32,
    ay: f32,
    bx: f32,
    bz: f32,
    by: f32,
    hw: f32,
}

impl Seg {
    const fn new(a: (f32, f32, f32), b: (f32, f32, f32), hw: f32) -> Self {
        Self {
            ax: a.0,
            az: a.1,
            ay: a.2,
            bx: b.0,
            bz: b.1,
            by: b.2,
            hw,
        }
    }

    fn eval(self, x: f32, z: f32) -> (f32, f32) {
        let dx = self.bx - self.ax;
        let dz = self.bz - self.az;
        let len2 = (dx * dx + dz * dz).max(0.0001);
        let u = (((x - self.ax) * dx + (z - self.az) * dz) / len2).clamp(0.0, 1.0);
        let cx = self.ax + dx * u;
        let cz = self.az + dz * u;
        let dist = (x - cx).hypot(z - cz) - self.hw;
        let elev = self.ay + (self.by - self.ay) * smooth(0.0, 1.0, u);
        (dist, elev)
    }
}

/// Winding single-spine main corridor (8 terraced zones) + 6 side branches.
/// Every turn is oblique (35°–55°), strictly walled by natural canyon rims outside the corridor.
const CORRIDORS: &[Seg] = &[
    // --- MAIN SPINE (Zone 1 -> Zone 8) ---
    // Z1: Stone Still Ring -> Archway threshold (Lantern #1)
    Seg::new((56.0, 42.0, 0.20), (49.0, 36.0, 0.32), 5.6),
    Seg::new((49.0, 36.0, 0.32), (41.2, 29.8, 1.20), 4.6),
    Seg::new((41.2, 29.8, 1.20), (37.5, 28.0, 1.25), 4.4),
    // Z2: Three-Boulder Archway -> Stepped Canyon -> Lantern #2
    Seg::new((37.5, 28.0, 1.25), (25.0, 30.8, 1.55), 4.6),
    Seg::new((25.0, 30.8, 1.55), (10.0, 29.0, 1.85), 4.8),
    Seg::new((10.0, 29.0, 1.85), (-6.8, 24.4, 2.20), 4.8),
    // Z3: Stagnant Shallow Creek & Dewling -> Mid-River Island (Lantern #3)
    Seg::new((-6.8, 24.4, 2.20), (-19.5, 17.5, 1.68), 5.0),
    Seg::new((-19.5, 17.5, 1.68), (-11.5, 10.0, 1.85), 5.2),
    Seg::new((-11.5, 10.0, 1.85), (4.8, 5.4, 2.50), 4.8),
    // Z4: Fallen-Log Seesaw River Crossing -> Seepage Pool -> Lantern #4
    Seg::new((4.8, 5.4, 2.50), (17.0, 2.0, 2.55), 5.0),
    Seg::new((17.0, 2.0, 2.55), (27.5, -3.5, 2.75), 5.4),
    Seg::new((27.5, -3.5, 2.75), (17.2, -13.6, 3.60), 4.8),
    // Z5: Seepage Corridor (Chimes, Dual Pads, Rock-Ram) -> Lantern #5
    Seg::new((17.2, -13.6, 3.60), (4.0, -17.8, 4.20), 4.7),
    Seg::new((4.0, -17.8, 4.20), (-14.8, -20.6, 5.00), 4.8),
    // Z6: Wet Narrow Fissure & Cliff Approach -> Lantern #6
    Seg::new((-14.8, -20.6, 5.00), (-25.5, -26.2, 5.45), 4.8),
    Seg::new((-25.5, -26.2, 5.45), (-37.2, -33.4, 6.45), 4.8),
    // Z7: Twin Resonant Pillars -> Pendulum -> Bramble Core Boss -> Lantern #7
    Seg::new((-37.2, -33.4, 6.45), (-26.0, -40.2, 7.35), 5.0),
    Seg::new((-26.0, -40.2, 7.35), (-14.0, -44.8, 8.35), 5.2),
    Seg::new((-14.0, -44.8, 8.35), (1.5, -48.5, 9.45), 5.4),
    // Z8: Ancient Relief Alcove -> Final Overlook (Lantern #8) -> Upper Spring Pool Rim
    Seg::new((1.5, -48.5, 9.45), (14.8, -51.5, 10.60), 5.6),
    Seg::new((14.8, -51.5, 10.60), (22.8, -54.5, 10.95), 4.8),

    // --- 6 SIDE BRANCHES ---
    // Branch 1 (Z1 East): Bounce-Cap Mushroom Slope -> Pebble #1 + one-way drop back
    Seg::new((51.5, 37.8, 0.45), (61.5, 35.2, 1.35), 3.8),
    Seg::new((61.5, 35.2, 1.35), (67.5, 29.8, 2.20), 4.0),
    Seg::new((67.5, 29.8, 2.20), (50.0, 32.0, 0.90), 3.2),
    // Branch 2 (Z2 South): Wind-Gap Crumbling Stones -> Pebble #2 + shortcut stone
    Seg::new((15.0, 29.5, 1.80), (7.5, 40.2, 2.15), 3.8),
    Seg::new((7.5, 40.2, 2.15), (-3.5, 39.2, 2.55), 4.0),
    Seg::new((-3.5, 39.2, 2.55), (-3.0, 27.5, 2.20), 3.2),
    // Branch 3 (Z4 East - Required): Root-Canopy Moss Forest -> Hardwood Wedge + deadfall shortcut
    Seg::new((27.5, -3.5, 2.75), (41.0, -5.0, 3.40), 4.4),
    Seg::new((41.0, -5.0, 3.40), (54.5, -10.5, 4.25), 4.6),
    Seg::new((54.5, -10.5, 4.25), (64.0, -15.5, 4.95), 5.0),
    Seg::new((55.0, -13.0, 4.30), (26.5, -7.5, 3.10), 3.4), // return deadfall ridge
    // Branch 4 (Z5 South): Quiet Shallow Cove -> Shy Moss-Shell Critter -> Pebble #3
    Seg::new((3.0, -17.5, 4.20), (-9.5, -10.2, 3.55), 4.0),
    Seg::new((-9.5, -10.2, 3.55), (-19.5, -4.8, 3.45), 4.8),
    // Branch 5 (Z6 SW - Required): Dry Stone-Arch Cave -> Snap-Crab & Resonant Stone + gentle return
    Seg::new((-23.0, -25.0, 5.30), (-38.5, -18.0, 4.95), 4.4),
    Seg::new((-38.5, -18.0, 4.95), (-52.5, -10.0, 4.65), 4.6),
    Seg::new((-52.5, -10.0, 4.65), (-61.0, -4.5, 4.45), 5.6),
    Seg::new((-55.0, -14.5, 4.95), (-44.0, -26.5, 5.85), 3.8), // gentle encumbered return
    Seg::new((-44.0, -26.5, 5.85), (-37.2, -33.4, 6.45), 3.8),
    // Branch 6 (Z7 NW): Wind-Whistle Cliff Spur
    Seg::new((-31.0, -37.5, 6.95), (-44.5, -44.5, 7.65), 3.6),
    Seg::new((-44.5, -44.5, 7.65), (-55.0, -49.5, 8.20), 4.2),
];

/// Evaluate signed distance to the nearest walkable corridor (< 0 inside) and blended floor elevation.
fn sample_corridor(x: f32, z: f32) -> (f32, f32) {
    let mut min_d = f32::INFINITY;
    let mut w_sum = 0.0_f32;
    let mut h_sum = 0.0_f32;
    for seg in CORRIDORS {
        let (d, elev) = seg.eval(x, z);
        if d < min_d {
            min_d = d;
        }
        // Smooth inverse-exponential blending across corridor junctions
        let w = (-(d.max(-1.5) + 1.5) * 1.15).exp();
        if w > 0.0002 {
            w_sum += w;
            h_sum += w * elev;
        }
    }
    let base_h = if w_sum > 0.0001 { h_sum / w_sum } else { 1.0 };
    (min_d, base_h)
}

/// Negative inside walkable corridors/clearings, positive outside on canyon walls.
pub fn corridor_clearance(x: f32, z: f32) -> f32 {
    sample_corridor(x, z).0
}

/// Zone 3 stagnant shallow creek SDF (negative inside water).
pub fn z3_creek_sdf(x: f32, z: f32) -> f32 {
    let seg = Seg::new((-21.5, 18.0, 0.0), (-9.5, 11.2, 0.0), 3.2);
    let (d, _) = seg.eval(x, z);
    d + 0.35 * (x * 0.45 + z * 0.35).sin()
}

/// Zone 4 river crossing SDF (negative inside water beneath fallen-log seesaw).
pub fn z4_river_sdf(x: f32, z: f32) -> f32 {
    let seg = Seg::new((16.5, 2.2, 0.0), (23.8, -1.8, 0.0), 2.55);
    let (d, _) = seg.eval(x, z);
    d + 0.25 * (x * 0.55 - z * 0.40).cos()
}

/// Branch 4 quiet shallow cove SDF (negative inside water around Shy Moss-Shell Critter).
pub fn b4_cove_sdf(x: f32, z: f32) -> f32 {
    let dx = (x - (-17.5)) / 4.2;
    let dz = (z - (-6.2)) / 3.4;
    let ang = dz.atan2(dx);
    let wob = 0.11 * (ang * 3.0 + 0.4).sin();
    (dx.hypot(dz) - (1.0 + wob)) * 3.6
}

/// Signed distance to the brimming Zone 8 Upper Cliff Spring Pool rim (negative inside water).
pub fn upper_pool_sdf(x: f32, z: f32) -> f32 {
    let dx = (x - UPPER_POOL_X) / 2.85;
    let dz = (z - UPPER_POOL_Z) / 2.25;
    let angle = dz.atan2(dx);
    let wobble = 0.08 * (angle * 3.0 + 0.6).sin() + 0.05 * (angle * 5.0 - 1.1).cos();
    (dx.hypot(dz) - (1.0 + wobble)) * 2.35
}

/// Water surface elevation at `(x, z)` if inside any valley water tier.
pub fn water_level_at(x: f32, z: f32) -> Option<f32> {
    if upper_pool_sdf(x, z) < 0.12 {
        Some(UPPER_WATER_LEVEL)
    } else if b4_cove_sdf(x, z) < 0.10 {
        Some(B4_WATER_LEVEL)
    } else if z4_river_sdf(x, z) < 0.10 {
        Some(Z4_WATER_LEVEL)
    } else if z3_creek_sdf(x, z) < 0.12 {
        Some(WATER_LEVEL)
    } else {
        None
    }
}

/// Water tier ID (`0` dry, `1` Z3 creek, `2` Z4 river, `3` B4 cove, `4` Z8 upper spring).
pub fn water_tier_at(x: f32, z: f32) -> u8 {
    if upper_pool_sdf(x, z) < 0.0 && terrain(x, z) < UPPER_WATER_LEVEL - 0.02 {
        4
    } else if b4_cove_sdf(x, z) < 0.0 && terrain(x, z) < B4_WATER_LEVEL - 0.02 {
        3
    } else if z4_river_sdf(x, z) < 0.0 && terrain(x, z) < Z4_WATER_LEVEL - 0.02 {
        2
    } else if z3_creek_sdf(x, z) < 0.0 && terrain(x, z) < WATER_LEVEL - 0.02 {
        1
    } else {
        0
    }
}

pub fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let t = ((v - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy)]
pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

#[derive(Clone, Copy)]
pub struct Placement {
    pub x: f32,
    pub z: f32,
    pub sin: f32,
    pub cos: f32,
}

impl Placement {
    fn scatter(rng: &mut Rng, x: f32, z: f32, yaw: std::ops::Range<f32>) -> Self {
        let (sin, cos) = rng.range(yaw.start, yaw.end).sin_cos();
        Self { x, z, sin, cos }
    }

    pub fn world(self, u: f32, v: f32) -> (f32, f32) {
        (
            self.x + u * self.cos - v * self.sin,
            self.z + u * self.sin + v * self.cos,
        )
    }

    pub fn local(self, x: f32, z: f32) -> (f32, f32) {
        let (x, z) = (x - self.x, z - self.z);
        (x * self.cos + z * self.sin, z * self.cos - x * self.sin)
    }
}

pub fn path_center(v: f32) -> f32 {
    0.26 * (0.85 * v).sin()
}

pub struct Stone {
    pub pose: Placement,
    pub top: f32,
    pub height: f32,
    pub size: [f32; 2],
    pub shade: f32,
    pub paving: bool,
    pub ring: [[f32; 3]; 11],
}

impl Stone {
    fn new(rng: &mut Rng, pose: Placement, top: f32, size: [f32; 2], height: f32, paving: bool) -> Self {
        let mut ring = [[0.; 3]; 11];
        for (k, vertex) in ring.iter_mut().enumerate() {
            let a = k as f32 * TAU / 11.;
            let r = 0.87 + 0.19 * rng.next();
            *vertex = [a.cos() * size[0] * r, 0., a.sin() * size[1] * r];
        }
        Self {
            pose,
            top,
            height,
            size,
            shade: rng.next(),
            paving,
            ring,
        }
    }

    fn support(&self, x: f32, z: f32, base: f32) -> f32 {
        let (u, v) = self.pose.local(x, z);
        if u.abs() > self.size[0] + 0.14 || v.abs() > self.size[1] + 0.14 || base >= self.top {
            return base;
        }
        let mut gap = f32::NEG_INFINITY;
        for i in 0..self.ring.len() {
            let a = self.ring[i];
            let b = self.ring[(i + 1) % self.ring.len()];
            let (ex, ez) = (b[0] - a[0], b[2] - a[2]);
            gap = gap.max(((u - a[0]) * ez - (v - a[2]) * ex) / ex.hypot(ez));
        }
        if gap < 0.07 {
            self.top
        } else {
            base
        }
    }
}

pub struct Scene {
    pub gate: Placement,
    pub lamps: [Placement; LANTERN_COUNT],
    pub stones: Vec<Stone>,
    heights: Vec<f32>,
}

pub fn scene() -> &'static Scene {
    static MAP: OnceLock<Scene> = OnceLock::new();
    MAP.get_or_init(Scene::new)
}

fn elevation(x: f32, z: f32) -> f32 {
    let rough = 0.042 * (0.42 * z + 0.35 * x).sin() + 0.032 * (0.68 * x - 0.28 * z).cos();
    let (clear, base_h) = sample_corridor(x, z);

    // Sculpted natural canyon walls rising outside the winding single-spine & branch corridors!
    let wall_noise = 0.35 * (x * 0.24 + z * 0.19).sin() + 0.25 * (x * 0.41 - z * 0.33).cos();
    let canyon_wall = smooth(-0.2, 2.3, clear) * (3.6 + wall_noise);

    let mut h = base_h + rough + canyon_wall;

    // Flatten Stone Still Ring meadow cleanly around RING_CENTER (56, 42) so flagstones sit level.
    let ring_flat = 1.0 - smooth(2.6, 5.0, (x - RING_CENTER.0).hypot(z - RING_CENTER.1));
    h = h * (1.0 - ring_flat) + 0.20 * ring_flat;

    // Carve Zone 3 stagnant shallow creek bed (y ≈ 1.15m under WATER_LEVEL = 1.50).
    let z3_carve = 1.0 - smooth(-0.7, 0.75, z3_creek_sdf(x, z));
    h = h * (1.0 - z3_carve) + (WATER_LEVEL - 0.34 + 0.03 * rough) * z3_carve;

    // Carve Zone 4 seesaw river channel (y ≈ 1.88m under Z4_WATER_LEVEL = 2.25).
    let z4_carve = 1.0 - smooth(-0.6, 0.7, z4_river_sdf(x, z));
    h = h * (1.0 - z4_carve) + (Z4_WATER_LEVEL - 0.36 + 0.03 * rough) * z4_carve;

    // Carve Branch 4 shallow quiet cove (y ≈ 3.04m under B4_WATER_LEVEL = 3.35).
    let b4_carve = 1.0 - smooth(-0.65, 0.75, b4_cove_sdf(x, z));
    h = h * (1.0 - b4_carve) + (B4_WATER_LEVEL - 0.30 + 0.02 * rough) * b4_carve;

    // Carve Zone 8 High Cliff Spring Pool basin (y ≈ 10.15m under UPPER_WATER_LEVEL = 10.75).
    let pool_d = upper_pool_sdf(x, z);
    let upper_carve = 1.0 - smooth(-0.5, 0.25, pool_d);
    h = h * (1.0 - upper_carve) + (UPPER_WATER_LEVEL - 0.58) * upper_carve;

    h
}

impl Scene {
    fn new() -> Self {
        let mut rng = Rng(0x521a80d3);
        // Strongly oblique Three-Boulder Archway gate spanning the Zone 1 -> Zone 2 corridor.
        let gate = Placement::scatter(&mut rng, GATE_POS.0, GATE_POS.1, -0.58..-0.52);

        // 8 Touch-Ignited Stone Lanterns marking every sub-zone threshold along the winding spine.
        let lamps = std::array::from_fn(|i| {
            let (lx, lz) = LANTERN_POS[i];
            let yaw = if i % 2 == 0 { 0.22..0.52 } else { -0.55..-0.22 };
            Placement::scatter(&mut rng, lx, lz, yaw)
        });

        let mut map = Self {
            gate,
            lamps,
            stones: Vec::new(),
            heights: Vec::new(),
        };
        for j in GRID_Z.start..=GRID_Z.end {
            for i in GRID_X.start..=GRID_X.end {
                map.heights.push(elevation(i as f32 * GRID, j as f32 * GRID));
            }
        }
        let yaw = gate.sin.atan2(gate.cos);

        // 1. Stepping stones climbing obliquely through the Three-Boulder Archway!
        for i in -6..=6 {
            let v = i as f32 * 0.62;
            let (x, z) = gate.world(path_center(v) + rng.range(-0.05, 0.05), v);
            let pose = Placement::scatter(&mut rng, x, z, yaw - 0.20..yaw + 0.20);
            let top = map.terrain(x, z) + 0.07;
            map.stones.push(Stone::new(&mut rng, pose, top, [0.62, 0.34], 0.16, true));
        }

        // 2. Trail stepping stones marking key oblique climbs and branch entrances across the 8 zones!
        let trail_pts: &[(f32, f32)] = &[
            // Z1 exit approach to Lantern #1
            (50.2, 36.8), (47.4, 34.4), (44.6, 32.2), (42.5, 30.8),
            // Z2 valley stepping stones
            (31.5, 29.4), (25.0, 30.8), (18.0, 30.0), (10.0, 29.0), (1.5, 26.8), (-4.2, 25.0),
            // Z3 creek bank stones
            (-11.5, 21.8), (-16.2, 19.2), (-6.0, 8.2), (-0.5, 6.8), (3.2, 5.8),
            // Z4 seesaw approach & climb to Lantern #4
            (9.5, 4.0), (13.4, 2.8), (25.5, -2.5), (23.8, -7.2), (20.5, -10.8), (18.4, -12.6),
            // Branch 3 Root Forest ascent stones
            (33.5, -4.2), (39.5, -4.8), (46.5, -7.2), (53.0, -9.8), (59.5, -13.2),
            // Z5 Seepage corridor stones
            (11.5, -15.6), (5.0, -17.5), (-3.5, -19.0), (-11.0, -20.2),
            // Z6 Fissure approach & Branch 5 return trail
            (-19.5, -23.0), (-29.0, -28.5), (-34.0, -31.5),
            (-49.0, -21.0), (-43.5, -27.0), (-39.5, -31.2),
            // Z7 Cliff switchback climb toward Bramble Core & Lantern #7
            (-30.5, -37.8), (-24.5, -41.0), (-18.0, -43.5), (-11.5, -45.6), (-1.5, -48.0),
            // Z8 Overlook terrace flagstones
            (5.5, -49.5), (9.8, -50.6), (13.2, -51.2),
        ];
        for &(x, z) in trail_pts {
            let pose = Placement::scatter(&mut rng, x, z, -0.7..0.5);
            let top = map.terrain(x, z) + 0.08;
            map.stones.push(Stone::new(&mut rng, pose, top, [0.58, 0.36], 0.18, true));
        }

        // 3. Natural decorative boulders in Z3 creek & Z4 river bends (clear of puzzle routes).
        for &(x, z, size, wl) in &[
            (-21.2, 16.0, 0.56, WATER_LEVEL),
            (-16.0, 14.5, 0.52, WATER_LEVEL),
            (-12.8, 12.8, 0.58, WATER_LEVEL),
            (18.5, 4.2, 0.54, Z4_WATER_LEVEL),
            (22.5, -4.4, 0.56, Z4_WATER_LEVEL),
            (-15.5, -8.5, 0.52, B4_WATER_LEVEL),
        ] {
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.72;
            let top = wl - 0.04 + height;
            map.stones.push(Stone::new(&mut rng, pose, top, [size, size * 1.06], height, false));
        }

        // 4. Dry-stacked boulders rimming the Zone 8 Upper Cliff Spring Pool.
        for k in 0..20 {
            let angle = k as f32 * TAU / 20.;
            if (angle - 1.54).abs() < 0.32 || (angle - 2.35).abs() < 0.32 {
                continue;
            }
            let x = UPPER_POOL_X + angle.cos() * 2.95;
            let z = UPPER_POOL_Z + angle.sin() * 2.32;
            let size = rng.range(0.38, 0.58);
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.90;
            let top = UPPER_WATER_LEVEL + height * 0.58;
            map.stones.push(Stone::new(&mut rng, pose, top, [size, size * 1.08], height, false));
        }

        map
    }

    pub fn vertex(&self, i: i32, j: i32) -> f32 {
        let width = GRID_X.len() + 1;
        self.heights[(j - GRID_Z.start) as usize * width + (i - GRID_X.start) as usize]
    }

    pub fn terrain(&self, x: f32, z: f32) -> f32 {
        let (u, v) = (x / GRID, z / GRID);
        let i = (u.floor() as i32).clamp(GRID_X.start, GRID_X.end - 1);
        let j = (v.floor() as i32).clamp(GRID_Z.start, GRID_Z.end - 1);
        let (a, b) = ((u - i as f32).clamp(0., 1.), (v - j as f32).clamp(0., 1.));
        let east = self.vertex(i + 1, j);
        let south = self.vertex(i, j + 1);
        if a + b <= 1. {
            (1. - a - b) * self.vertex(i, j) + a * east + b * south
        } else {
            (a + b - 1.) * self.vertex(i + 1, j + 1) + (1. - b) * east + (1. - a) * south
        }
    }

    pub fn floor(&self, x: f32, z: f32) -> f32 {
        let mut h = self.terrain(x, z);
        if let Some(wl) = water_level_at(x, z) {
            h = h.max(wl - 0.16);
        }
        self.stones
            .iter()
            .fold(h, |surface, stone| stone.support(x, z, surface))
    }

    /// Distance from `(x, z)` inside a water tier to the nearest shoreline rim.
    pub fn water_edge_dist(&self, x: f32, z: f32, tier: u8) -> f32 {
        let dist = match tier {
            4 => (-upper_pool_sdf(x, z)).max(0.01),
            3 => (-b4_cove_sdf(x, z)).max(0.01),
            2 => (-z4_river_sdf(x, z)).max(0.01),
            _ => (-z3_creek_sdf(x, z)).max(0.01),
        };
        dist.max(0.01)
    }

    pub fn gate_base(&self) -> f32 {
        self.terrain(self.gate.x, self.gate.z)
    }
}

pub fn terrain(x: f32, z: f32) -> f32 {
    scene().terrain(x, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placements_are_stable_and_gate_uses_local_coords() {
        let map = scene();
        let next = Scene::new();
        for post in [-POST, POST] {
            let world = map.gate.world(post, 0.);
            assert_eq!(world, next.gate.world(post, 0.));
            let (u, v) = map.gate.local(world.0, world.1);
            assert!((u - post).abs() < 0.0001 && v.abs() < 0.0001);
        }
        assert_eq!(map.lamps.len(), LANTERN_COUNT);
    }

    #[test]
    fn winding_spine_climbs_from_ring_to_cliff_overlook_with_canyon_walls() {
        let map = scene();
        let y_ring = map.floor(RING_CENTER.0, RING_CENTER.1);
        let y_gate = map.gate_base();
        let y_overlook = map.floor(LANTERN_POS[7].0, LANTERN_POS[7].1);
        assert!(y_gate - y_ring > 0.65, "gate should rise above still ring: {y_ring} -> {y_gate}");
        assert!(y_overlook - y_ring > 9.0, "valley should climb >9m from Z1 to Z8: {y_ring} -> {y_overlook}");
        // Outside the winding corridor, canyon walls rise clearly to prevent open-field skipping.
        assert!(corridor_clearance(50.0, 10.0) > 2.0);
        assert!(corridor_clearance(RING_CENTER.0, RING_CENTER.1) < 0.0);
    }

    #[test]
    fn multi_tier_water_basins_are_distinct() {
        assert_eq!(water_tier_at(UPPER_POOL_X, UPPER_POOL_Z), 4);
        assert_eq!(water_level_at(UPPER_POOL_X, UPPER_POOL_Z), Some(UPPER_WATER_LEVEL));
        assert_eq!(water_tier_at(-17.5, -6.2), 3);
        assert_eq!(water_tier_at(20.0, 0.2), 2);
        assert_eq!(water_tier_at(-15.5, 14.5), 1);
        assert_eq!(water_tier_at(RING_CENTER.0, RING_CENTER.1), 0);
    }
}
