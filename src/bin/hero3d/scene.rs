//! Unified `560m × 520m` Chapter 1 ("水灵之谷") scene geometry backed by `world_spec`.
//! Provides fast O(1)-bucket terrain queries, true 3D `SolidPlatform` multi-story support,
//! WPE surface material queries (`PackedSnow` / `GlazeIce` / `Stone` / `MeadowSoil` / `WoodBark`),
//! and 5 strategic Stone Lantern checkpoints.
use super::world_spec::{
    world_spec, SurfaceKind, LANTERN_COUNT as SPEC_LANTERN_COUNT, WORLD_MAX_X as SPEC_MAX_X,
    WORLD_MAX_Z as SPEC_MAX_Z, WORLD_MIN_X as SPEC_MIN_X, WORLD_MIN_Z as SPEC_MIN_Z,
};
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const WATER_LEVEL: f32 = 0.08;        // Central Sanctuary Pool
pub const CREEK_WATER_LEVEL: f32 = -0.35; // West Creek Gorge lower stream
pub const UPPER_WATER_LEVEL: f32 = 15.10; // North Upper Cliff Spring Pool

pub const POST: f32 = 1.65;
pub const POST_BASE: f32 = 0.36;
pub const LAMP_BASE: f32 = 0.44;
pub const BEAM_BOTTOM: f32 = 2.15;

pub const WORLD_MIN_X: f32 = SPEC_MIN_X;
pub const WORLD_MAX_X: f32 = SPEC_MAX_X;
pub const WORLD_MIN_Z: f32 = SPEC_MIN_Z;
pub const WORLD_MAX_Z: f32 = SPEC_MAX_Z;

/// Hero spawn & Central Hub Sanctuary Plaza (0m foot of valley).
pub const RING_CENTER: (f32, f32) = (0.0, 5.2);
pub const SANCTUARY_POOL: (f32, f32) = (0.0, -4.5);
pub const RING_RADIUS: f32 = 5.2;
pub const RING_ANGLE_OFFSET: f32 = 0.45;

/// North Water-Curtain Archway Gate (passable only in Water form once awakened!).
pub const GATE_POS: (f32, f32) = (0.0, -34.0);

/// 5 Strategic Stone Lanterns: Hub Mother Lantern + East Mid-Camp + East Snow Summit + West Creek Source + NW Ruins Arch.
pub const LANTERN_COUNT: usize = SPEC_LANTERN_COUNT;

/// North Upper Cliff Spring Pool & Waterfall coordinates.
pub const UPPER_POOL_X: f32 = 0.0;
pub const UPPER_POOL_Z: f32 = -56.0;
pub const CASCADE_PLUNGE: (f32, f32) = (3.0, -46.0);
pub const WHEEL_PLUNGE: (f32, f32) = (-112.0, 8.0);

pub fn lantern_positions() -> [(f32, f32); LANTERN_COUNT] {
    let ws = world_spec();
    std::array::from_fn(|i| (ws.lanterns[i].x, ws.lanterns[i].z))
}

pub fn standing_stone_pos(idx: usize) -> (f32, f32) {
    let a = RING_ANGLE_OFFSET + idx as f32 * (TAU / 7.0);
    (SANCTUARY_POOL.0 + a.cos() * RING_RADIUS, SANCTUARY_POOL.1 + a.sin() * RING_RADIUS)
}

/// 12 inner ring Sanctuary Pool teardrop lotus sockets (matching #39 curb segments).
pub fn sanctuary_socket_pos(idx: usize) -> (f32, f32) {
    let a = idx as f32 * (TAU / 12.0);
    (SANCTUARY_POOL.0 + a.cos() * 5.05, SANCTUARY_POOL.1 + a.sin() * 5.05)
}

/// 3 outer golden crown pedestals behind Sanctuary Pool for the 3 hidden gold-crown sprites (#5★, #12★, #15★).
pub fn sanctuary_crown_pillar_pos(idx: usize) -> (f32, f32) {
    let angles = [-2.20_f32, -1.57, -0.94];
    let a = angles[idx.min(2)];
    (SANCTUARY_POOL.0 + a.cos() * 7.15, SANCTUARY_POOL.1 + a.sin() * 7.15)
}

pub fn corridor_clearance(x: f32, z: f32) -> f32 {
    world_spec().sample_trails(x, z).0
}

pub fn water_level_at(x: f32, z: f32) -> Option<f32> {
    world_spec().water_at(x, z).map(|(_, wl, _)| wl)
}

pub fn water_tier_at(x: f32, z: f32) -> u8 {
    match world_spec().water_at(x, z) {
        Some((tier, wl, _)) if terrain(x, z) < wl - 0.02 => tier,
        _ => 0,
    }
}

pub fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    super::world_spec::smooth(lo, hi, v)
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
    pub fn scatter(rng: &mut Rng, x: f32, z: f32, yaw: std::ops::Range<f32>) -> Self {
        let (sin, cos) = rng.range(yaw.start, yaw.end).sin_cos();
        Self { x, z, sin, cos }
    }

    pub fn from_yaw(x: f32, z: f32, yaw: f32) -> Self {
        let (sin, cos) = yaw.sin_cos();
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
    0.22 * (0.65 * v).sin()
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

    fn support(&self, x: f32, z: f32, base: f32, foot_y: f32) -> f32 {
        let (u, v) = self.pose.local(x, z);
        if u.abs() > self.size[0] + 0.14
            || v.abs() > self.size[1] + 0.14
            || base >= self.top
            || self.top > foot_y + 0.65
        {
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
}

pub fn scene() -> &'static Scene {
    static MAP: OnceLock<Scene> = OnceLock::new();
    MAP.get_or_init(Scene::new)
}

impl Scene {
    fn new() -> Self {
        let mut rng = Rng(0x521a80d3);
        let ws = world_spec();
        let gate = Placement::from_yaw(GATE_POS.0, GATE_POS.1, 0.0);
        let lamps = std::array::from_fn(|i| {
            let l = ws.lanterns[i];
            let yaw = if i % 2 == 0 { 0.25..0.50 } else { -0.50..-0.20 };
            Placement::scatter(&mut rng, l.x, l.z, yaw)
        });

        let mut stones = Vec::new();
        // 1. Central Sanctuary Pool stone ring rim paving
        for k in 0..16 {
            let a = k as f32 * TAU / 16.0;
            let sx = SANCTUARY_POOL.0 + a.cos() * 5.25;
            let sz = SANCTUARY_POOL.1 + a.sin() * 5.25;
            let pose = Placement::from_yaw(sx, sz, a + 1.57);
            let top = ws.elevation(sx, sz) + 0.07;
            stones.push(Stone::new(&mut rng, pose, top, [0.85, 0.52], 0.22, true));
        }
        // 2. North staircase flagstones climbing from Sanctuary Pool up through Water-Curtain Gate
        for i in 0..22 {
            let sz = -10.5 - i as f32 * 1.45;
            let sx = path_center(sz * 0.25);
            let pose = Placement::scatter(&mut rng, sx, sz, -0.14..0.14);
            let top = ws.elevation(sx, sz) + 0.08;
            stones.push(Stone::new(&mut rng, pose, top, [0.95, 0.56], 0.22, true));
        }
        // 3. West Creek stepping stones linking Hub bank -> South Reed Island -> West Root Bank
        let creek_stones: &[(f32, f32)] = &[
            (-47.0, 18.0), (-51.5, 20.0), (-56.0, 23.5), (-59.5, 28.0), (-62.5, 32.5),
            (-65.0, 22.0), (-70.0, 23.0), (-75.5, 24.5), (-81.0, 26.5),
        ];
        for &(sx, sz) in creek_stones {
            let pose = Placement::scatter(&mut rng, sx, sz, 0.0..TAU);
            let top = CREEK_WATER_LEVEL + 0.14;
            stones.push(Stone::new(&mut rng, pose, top, [1.05, 0.88], 0.95, false));
        }
        // 4. Hub trailhead directional flagstones pointing East (Mountain), West (Creek), NW (Silvergrass)
        for &(sx, sz) in &[
            (11.0, 5.2), (16.0, 4.6), (22.0, 3.4), (28.0, 1.8),
            (-12.0, 6.4), (-19.0, 8.8), (-27.0, 11.5), (-35.0, 14.0),
            (-11.0, -7.0), (-18.0, -16.0), (-26.0, -26.0), (-34.0, -37.0),
        ] {
            let pose = Placement::scatter(&mut rng, sx, sz, -0.4..0.4);
            let top = ws.elevation(sx, sz) + 0.07;
            stones.push(Stone::new(&mut rng, pose, top, [0.76, 0.48], 0.18, true));
        }

        Self { gate, lamps, stones }
    }

    #[inline]
    pub fn terrain(&self, x: f32, z: f32) -> f32 {
        world_spec().elevation(x, z)
    }

    /// True 3D multi-story support query: returns `(support_y, SurfaceKind)` below `foot_y`.
    pub fn floor_below(&self, x: f32, z: f32, foot_y: f32, unlocked_mask: u8) -> (f32, SurfaceKind) {
        let (mut y, mut surf) = world_spec().support_below(x, z, foot_y, unlocked_mask);
        for stone in &self.stones {
            let next_y = stone.support(x, z, y, foot_y);
            if next_y > y {
                y = next_y;
                surf = SurfaceKind::Stone;
            }
        }
        (y, surf)
    }

    pub fn floor(&self, x: f32, z: f32) -> f32 {
        let base = self.terrain(x, z);
        self.floor_below(x, z, base + 2.0, 0xFF).0
    }

    pub fn water_edge_dist(&self, x: f32, z: f32, tier: u8) -> f32 {
        let ws = world_spec();
        for wb in &ws.water_bodies {
            if wb.tier == tier {
                return (-wb.sdf(x, z)).max(0.01);
            }
        }
        0.5
    }

    pub fn gate_base(&self) -> f32 {
        self.terrain(self.gate.x, self.gate.z)
    }
}

#[inline]
pub fn terrain(x: f32, z: f32) -> f32 {
    world_spec().elevation(x, z)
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
    fn world_spans_560x520m_with_distinct_water_tiers_and_3d_platforms() {
        let map = scene();
        let ws = world_spec();
        assert_eq!(water_tier_at(SANCTUARY_POOL.0, SANCTUARY_POOL.1), 1);
        assert_eq!(water_tier_at(-58.0, 20.0), 2);
        assert_eq!(water_tier_at(UPPER_POOL_X, UPPER_POOL_Z), 4);
        assert_eq!(water_tier_at(RING_CENTER.0, RING_CENTER.1), 0);
        // Verify elevated 3D platform support (West elevated Root Bridge at (-134, -16))
        let ground_y = map.terrain(-134.0, -16.0);
        let (bridge_y, surf) = map.floor_below(-134.0, -16.0, 11.2, 0xFF);
        assert!(
            bridge_y >= 10.5 && bridge_y > ground_y + 1.0 && surf == SurfaceKind::WoodBark,
            "3D Root Bridge must support hero cleanly above canyon floor: ground={ground_y:.2}, bridge={bridge_y:.2}"
        );
        assert!(ws.mountain_summit_y >= 110.0);
    }
}
