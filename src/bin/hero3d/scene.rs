//! The renderer and the simulation use the same seeded placements, stone
//! footprints, multi-tier water pools and triangulated height field.
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const WATER_LEVEL: f32 = -0.15;
pub const UPPER_WATER_LEVEL: f32 = 0.72;
pub const POST: f32 = 1.13;
pub const POST_BASE: f32 = 0.34;
pub const LAMP_BASE: f32 = 0.44;
pub const BEAM_BOTTOM: f32 = 1.56;
pub const GRID: f32 = 0.1;
pub const GRID_X: std::ops::Range<i32> = -100..170;
pub const GRID_Z: std::ops::Range<i32> = -180..150;

// Upper cliff spring pool center & semi-axes.
pub const UPPER_POOL_X: f32 = -2.45;
pub const UPPER_POOL_Z: f32 = -3.75;
// Waterfall & log-trough plunge targets in the lower creek.
pub const CASCADE_PLUNGE: (f32, f32) = (-4.55, -2.05);
pub const WHEEL_PLUNGE: (f32, f32) = (-3.62, -0.42);

pub fn bank(z: f32) -> f32 {
    -3.35 + 0.72 * (0.78 * z + 1.05).cos() + 0.32 * (1.48 * z - 0.65).sin()
}

/// Signed distance to the upper spring pool rim (negative inside the water).
pub fn upper_pool_sdf(x: f32, z: f32) -> f32 {
    let dx = (x - UPPER_POOL_X) / 1.48;
    let dz = (z - UPPER_POOL_Z) / 1.12;
    let angle = dz.atan2(dx);
    let wobble = 0.08 * (angle * 3.0 + 0.6).sin() + 0.05 * (angle * 5.0 - 1.1).cos();
    (dx.hypot(dz) - (1.0 + wobble)) * 1.26
}

/// Returns the water surface elevation at `(x, z)` if that point lies in a water tier.
pub fn water_level_at(x: f32, z: f32) -> Option<f32> {
    if upper_pool_sdf(x, z) < 0.08 {
        Some(UPPER_WATER_LEVEL)
    } else if x < bank(z) + 0.12 {
        Some(WATER_LEVEL)
    } else {
        None
    }
}

/// Water tier ID (`0` dry, `1` lower creek, `2` upper cliff pool) for isolated 2D waves.
pub fn water_tier_at(x: f32, z: f32) -> u8 {
    if upper_pool_sdf(x, z) < 0.0 && terrain(x, z) < UPPER_WATER_LEVEL - 0.01 {
        2
    } else if x < bank(z) + 0.1 && terrain(x, z) < WATER_LEVEL - 0.01 {
        1
    } else {
        0
    }
}

pub fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let u = ((v - lo) / (hi - lo)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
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
    0.26 * (1.28 * v).sin() + 0.09 * v
}

pub struct Stone {
    pub pose: Placement,
    pub top: f32,
    pub height: f32,
    pub size: [f32; 2],
    pub ring: [[f32; 3]; 9],
    pub shade: f32,
    pub paving: bool,
}

impl Stone {
    fn new(rng: &mut Rng, pose: Placement, top: f32, size: [f32; 2], height: f32, paving: bool) -> Self {
        let ring = std::array::from_fn(|i| {
            let (s, c) = (i as f32 * TAU / 9.).sin_cos();
            let r = rng.range(0.87, 1.08);
            [s * r * size[0], rng.range(0.28, 0.62) * height, c * r * size[1]]
        });
        Self {
            pose,
            top,
            height,
            size,
            ring,
            shade: rng.next(),
            paving,
        }
    }

    fn support(&self, x: f32, z: f32, base: f32) -> f32 {
        let (u, v) = self.pose.local(x, z);
        if u.abs() > self.size[0] + 0.13 || v.abs() > self.size[1] + 0.13 || base >= self.top {
            return base;
        }
        let mut distance = f32::NEG_INFINITY;
        for i in 0..self.ring.len() {
            let [a, _, b] = self.ring[i];
            let [c, _, d] = self.ring[(i + 1) % self.ring.len()];
            let edge = ((v - b * 0.7) * (c - a) - (u - a * 0.7) * (d - b)) / (c - a).hypot(d - b);
            distance = distance.max(edge);
        }
        let t = smooth(0., 0.19, distance);
        self.top + (base - self.top) * t
    }
}

pub struct Scene {
    pub gate: Placement,
    pub lamps: [Placement; 2],
    pub stones: Vec<Stone>,
    heights: Vec<f32>,
}

pub fn scene() -> &'static Scene {
    static MAP: OnceLock<Scene> = OnceLock::new();
    MAP.get_or_init(Scene::new)
}

fn elevation(gate: Placement, x: f32, z: f32) -> f32 {
    let (u, v) = gate.local(x, z);
    let rough = 0.042 * (1.2 * z + 0.7 * x).sin() + 0.036 * (1.6 * x - 0.4 * z).sin();
    let roll = 0.36 * (-((x - 3.6).powi(2) + (z - 3.4).powi(2)) * 0.25).exp();

    // Raised north-east boulder-gate terrace.
    let lip = (v - 0.95 + 0.36 * smooth(0.9, 1.55, -u) + 0.09 * (x * 3.8).sin())
        .max(1.15 - x + 0.14 * (z * 2.7).sin());
    let shelf = 1. - smooth(-0.18, 0.2, lip);
    let ramp = 1. - smooth(0.32, 2.85, v);
    let sides = smooth(0.63, 1.24, (u - path_center(v)).abs());
    let east_rise = 0.80 * (ramp + (shelf - ramp) * sides);

    // Upper cliff spring plateau on north-west side cradling the upper spring pool.
    let pool_d = upper_pool_sdf(x, z);
    let cliff_plateau = 1. - smooth(0.45, 1.45, pool_d);
    let north_bridge = (1. - smooth(-2.1, -0.7, z)) * smooth(-4.6, -2.6, x) * (1. - smooth(0.2, 1.9, x));
    let upper_shelf = cliff_plateau.max(north_bridge * 0.92);
    let plateau_y = 0.92 * upper_shelf;
    // Carve the upper spring basin down to y ≈ 0.42 so UPPER_WATER_LEVEL (0.72) fills it.
    let basin_carve = (1. - smooth(-0.32, 0.14, pool_d)) * 0.56;

    // Gentle stepped slope on the east side of the upper plateau so hero can walk/jump up.
    let base_turf = (0.06 + rough + roll + east_rise).max(plateau_y + 0.04 * rough) - basin_carve;

    // Carve the lower curving creek channel west of bank(z), except where the upper cliff sits!
    let creek_mask = smooth(-0.26, 0.38, x - bank(z));
    let cliff_protect = smooth(0.15, 0.55, upper_shelf);
    let land_factor = creek_mask.max(cliff_protect);
    let bed = -0.44 + 0.03 * (x * 1.4 + z * 1.1).sin();
    bed + (base_turf - bed) * land_factor
}

impl Scene {
    fn new() -> Self {
        let mut rng = Rng(0x3521a80d);
        let gate = Placement::scatter(&mut rng, 2.65, -1.75, -0.36..-0.24);
        let lamps = [
            Placement::scatter(&mut rng, 4.65, -0.65, 0.34..0.63),
            Placement::scatter(&mut rng, -0.45, -2.95, -0.69..-0.36),
        ];
        let mut map = Self {
            gate,
            lamps,
            stones: Vec::new(),
            heights: Vec::new(),
        };
        for j in GRID_Z.start..=GRID_Z.end {
            for i in GRID_X.start..=GRID_X.end {
                map.heights.push(elevation(gate, i as f32 * GRID, j as f32 * GRID));
            }
        }
        let yaw = gate.sin.atan2(gate.cos);
        // Stepping stones through the natural boulder archway.
        for i in -9..=8 {
            let v = i as f32 * 0.44;
            let (x, z) = gate.world(path_center(v) + rng.range(-0.05, 0.05), v);
            let pose = Placement::scatter(&mut rng, x, z, yaw - 0.22..yaw + 0.22);
            let top = map.terrain(x, z) + 0.075;
            map.stones
                .push(Stone::new(&mut rng, pose, top, [0.58, 0.29], 0.16, true));
        }
        // Stepping stones climbing from the meadow toward the upper cliff spring rim.
        for i in 0..7 {
            let u = i as f32 / 6.;
            let x = -0.3 - u * 0.85;
            let z = 0.2 - u * 2.45;
            let pose = Placement::scatter(&mut rng, x, z, -0.5..0.5);
            let top = map.terrain(x, z) + 0.07;
            map.stones
                .push(Stone::new(&mut rng, pose, top, [0.46, 0.28], 0.15, true));
        }
        // River boulders along the lower curving bank (foam wraps around these!).
        for center in [-6.8, -4.6, -2.55, -0.95, 0.72, 2.35, 4.25, 6.2] {
            for i in 0..4 {
                let z = center + rng.range(-0.42, 0.42);
                let x = bank(z) + rng.range(-0.32, 0.18);
                if (x - CASCADE_PLUNGE.0).hypot(z - CASCADE_PLUNGE.1) < 0.85
                    || (x - WHEEL_PLUNGE.0).hypot(z - WHEEL_PLUNGE.1) < 0.85
                {
                    continue;
                }
                let size = if i == 0 { 0.42 } else { rng.range(0.12, 0.24) };
                let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
                let height = size * 0.82;
                let top = WATER_LEVEL - 0.055 + height;
                map.stones
                    .push(Stone::new(&mut rng, pose, top, [size, size * 1.08], height, false));
            }
        }
        // Mid-stream creek boulders so player can swim around them and see foam rings.
        for &(x, z, size) in &[
            (-5.35, 1.35, 0.46),
            (-4.72, 3.25, 0.38),
            (-5.85, -0.55, 0.42),
            (-4.65, -4.45, 0.48),
        ] {
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.78;
            let top = WATER_LEVEL - 0.05 + height;
            map.stones
                .push(Stone::new(&mut rng, pose, top, [size, size * 1.06], height, false));
        }
        // Dry-stacked boulders rimming the upper spring pool (leaving south-west & south outlets open).
        for k in 0..16 {
            let angle = k as f32 * TAU / 16.;
            // Leave gaps for waterfall outlet (SW, ~2.25 rad) and log trough (S, ~1.55 rad) and east entry (~0.1 rad).
            if (angle - 2.30).abs() < 0.38 || (angle - 1.55).abs() < 0.34 || angle < 0.35 || angle > TAU - 0.35 {
                continue;
            }
            let x = UPPER_POOL_X + angle.cos() * 1.56;
            let z = UPPER_POOL_Z + angle.sin() * 1.18;
            let size = rng.range(0.28, 0.42);
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.92;
            let top = UPPER_WATER_LEVEL + height * 0.58;
            map.stones
                .push(Stone::new(&mut rng, pose, top, [size, size * 1.08], height, false));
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
            // Allow Water hero to wade slightly deeper into water beds while keeping a smooth bed floor.
            h = h.max(wl - 0.14);
        }
        self.stones
            .iter()
            .fold(h, |surface, stone| stone.support(x, z, surface))
    }

    /// Distance from `(x, z)` inside a water tier to the nearest bank rim or protruding boulder.
    pub fn water_edge_dist(&self, x: f32, z: f32, tier: u8) -> f32 {
        let mut dist = if tier == 2 {
            (-upper_pool_sdf(x, z)).max(0.01)
        } else {
            // Distance to eastern bank AND to the upper cliff base!
            let d_bank = (bank(z) - x).max(0.01);
            let d_cliff = (upper_pool_sdf(x, z) - 0.62).max(0.01);
            d_bank.min(d_cliff)
        };
        let wl = if tier == 2 { UPPER_WATER_LEVEL } else { WATER_LEVEL };
        for s in &self.stones {
            if s.paving || s.top < wl - 0.04 {
                continue;
            }
            let r = (s.size[0] + s.size[1]) * 0.46;
            let d = (x - s.pose.x).hypot(z - s.pose.z) - r;
            if d < dist {
                dist = d.max(0.01);
            }
        }
        dist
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
    fn placements_are_stable_and_the_gate_uses_local_coordinates() {
        let map = scene();
        let next = Scene::new();
        for post in [-POST, POST] {
            let world = map.gate.world(post, 0.);
            assert_eq!(world, next.gate.world(post, 0.));
            let (u, v) = map.gate.local(world.0, world.1);
            assert!((u - post).abs() < 0.0001 && v.abs() < 0.0001);
            assert!((world.1 - map.gate.z).abs() > 0.2);
        }
        assert!(map.lamps[0].sin * map.lamps[1].sin < 0.);
    }

    #[test]
    fn treads_support_the_hero_and_the_terrace_is_elevated() {
        let map = scene();
        assert!(map.gate_base() - map.floor(0., 0.) > 0.65);
        for stone in &map.stones {
            let p = stone.pose;
            assert!(map.floor(p.x, p.z) >= stone.top - 0.001);
        }
        let mut last = map.gate_base();
        for i in 0..80 {
            let v = i as f32 * 0.046;
            let (x, z) = map.gate.world(path_center(v), v);
            let y = map.floor(x, z);
            assert!((y - last).abs() < 0.14, "discontinuity at {v}");
            last = y;
        }
        assert!(map.gate_base() - last > 0.47);
    }

    #[test]
    fn upper_pool_and_lower_creek_have_distinct_water_tiers() {
        assert_eq!(water_tier_at(UPPER_POOL_X, UPPER_POOL_Z), 2);
        assert_eq!(water_level_at(UPPER_POOL_X, UPPER_POOL_Z), Some(UPPER_WATER_LEVEL));
        assert_eq!(water_tier_at(-5.2, 0.4), 1);
        assert_eq!(water_level_at(-5.2, 0.4), Some(WATER_LEVEL));
        assert_eq!(water_tier_at(0.5, 0.5), 0);
        assert_eq!(water_level_at(0.5, 0.5), None);
    }
}
