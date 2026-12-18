//! The renderer and the simulation use the same seeded placements, stone
//! footprints and triangulated height field. Local +z points out of the shrine.
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const WATER_LEVEL: f32 = -0.15;
pub const POST: f32 = 1.13;
pub const POST_BASE: f32 = 0.28;
pub const LAMP_BASE: f32 = 0.44;
pub const BEAM_BOTTOM: f32 = 1.59 - 0.145 * 0.5;
pub const GRID: f32 = 0.1;
pub const GRID_X: std::ops::Range<i32> = -60..210;
pub const GRID_Z: std::ops::Range<i32> = -165..165;

pub fn bank(z: f32) -> f32 {
    -3.8 + 0.7 * (0.9 * z + 1.2).cos() + 0.28 * (1.63 * z - 0.8).sin()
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
    sin: f32,
    cos: f32,
}

impl Placement {
    // Sample yaw once, never on a render frame. New props must declare a
    // variation range; orientation is part of the placement, including physics.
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
    0.28 * (1.32 * v).sin() + 0.11 * v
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

    // Signed distance to the convex top polygon. A small sole bridges the
    // joints between adjacent treads, without hovering beside a stone.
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
    let rough = 0.046 * (1.2 * z + 0.7 * x).sin() + 0.04 * (1.6 * x - 0.4 * z).sin();
    let roll = 0.39 * (-((x + 2.12).powi(2) + (z + 3.5).powi(2)) * 0.49).exp()
        + 0.44 * (-((x - 3.9).powi(2) + (z - 3.62).powi(2)) * 0.28).exp();
    // A raised terrace with a passable central ramp. The west and south
    // lips form a ledge high enough to jump onto, or drop off.
    let lip = (v - 0.93 + 0.39 * smooth(0.92, 1.6, -u) + 0.11 * (x * 3.8).sin() + 0.06 * (x * 8.1).cos())
        .max(0.99 - x + 0.16 * (z * 2.7).sin() + 0.06 * (z * 7.5).sin());
    let shelf = 1. - smooth(-0.16, 0.18, lip);
    let ramp = 1. - smooth(0.34, 2.97, v);
    let sides = smooth(0.63, 1.24, (u - path_center(v)).abs());
    let rise = 0.82 * (ramp + (shelf - ramp) * sides);
    let turf = 0.05 + rough + roll + rise;
    -0.32 + (turf + 0.32) * smooth(-0.21, 0.42, x - bank(z))
}

impl Scene {
    fn new() -> Self {
        let mut rng = Rng(0x3521a80d);
        let gate = Placement::scatter(&mut rng, 2.72, -1.98, -0.40..-0.28);
        let lamps = [
            Placement::scatter(&mut rng, 4.89, -0.87, 0.34..0.63),
            Placement::scatter(&mut rng, -2.1, -3.56, -0.69..-0.36),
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
        for i in -12..=8 {
            let v = i as f32 * 0.435;
            let (x, z) = gate.world(path_center(v) + rng.range(-0.064, 0.064), v);
            let pose = Placement::scatter(&mut rng, x, z, yaw - 0.24..yaw + 0.23);
            let top = map.terrain(x, z) + 0.084;
            map.stones
                .push(Stone::new(&mut rng, pose, top, [0.61, 0.30], 0.17, true));
        }
        for center in [-8.2, -5.8, -3.77, -1.64, 0.36, 2.55, 5.2, 7.5] {
            for i in 0..6 {
                let z = center + rng.range(-0.49, 0.49);
                let x = bank(z) + rng.range(-0.35, 0.2);
                let size = if i == 0 { 0.44 } else { rng.range(0.08, 0.22) };
                let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
                let height = size * 0.84;
                let top = WATER_LEVEL - 0.058 + height;
                map.stones
                    .push(Stone::new(&mut rng, pose, top, [size, size * 1.13], height, false));
            }
        }
        map
    }

    pub fn vertex(&self, i: i32, j: i32) -> f32 {
        let width = GRID_X.len() + 1;
        self.heights[(j - GRID_Z.start) as usize * width + (i - GRID_X.start) as usize]
    }

    // Interpolate across the same diagonal as the two ground triangles.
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
        let h = self.terrain(x, z).max(WATER_LEVEL - 0.045);
        self.stones
            .iter()
            .fold(h, |surface, stone| stone.support(x, z, surface))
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
}
