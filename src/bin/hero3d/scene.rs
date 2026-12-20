//! Unified 64m × 48m three-tier Chapter 1 valley ("原石静环 · 初醒"):
//! shared deterministic heightfield, oblique landmarks, dual-tier water pools, and stone treads.
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const WATER_LEVEL: f32 = -0.15;
pub const UPPER_WATER_LEVEL: f32 = 2.05;
pub const POST: f32 = 1.24;
pub const POST_BASE: f32 = 0.36;
pub const LAMP_BASE: f32 = 0.44;
pub const BEAM_BOTTOM: f32 = 1.62;
pub const GRID: f32 = 0.2;
pub const GRID_X: std::ops::Range<i32> = -165..165; // -33m .. +33m (66m wide)
pub const GRID_Z: std::ops::Range<i32> = -135..135; // -27m .. +27m (54m deep)

// High NW cliff spring pool center & waterfall/waterwheel plunge coordinates.
pub const UPPER_POOL_X: f32 = -8.6;
pub const UPPER_POOL_Z: f32 = -13.4;
pub const CASCADE_PLUNGE: (f32, f32) = (-11.6, -10.2);
pub const WHEEL_PLUNGE: (f32, f32) = (-9.8, -7.2);

// Zone 1: Stone Still Ring (SE sunny meadow, oblique standing stones).
pub const RING_CENTER: (f32, f32) = (13.5, 11.5);
pub const RING_RADIUS: f32 = 1.95;
pub const RING_ANGLE_OFFSET: f32 = 0.49; // ~28° oblique diamond

// Key world landmarks shared with shrine.rs & story.rs.
pub const SW_COVE_CENTER: (f32, f32) = (-15.8, 9.8);
pub const ROOT_HOLLOW_POS: (f32, f32) = (19.6, -6.8);
pub const RESONANCE_PILLAR_POS: (f32, f32) = (-2.6, -7.8);
pub const RELIEF_ALCOVE_POS: (f32, f32) = (-1.2, -13.4);
pub const WIND_WHISTLE_POS: (f32, f32) = (-0.4, -14.8);
pub const HIDDEN_SPIRAL_POS: (f32, f32) = (4.6, 4.2);

pub fn standing_stone_pos(idx: usize) -> (f32, f32) {
    let a = RING_ANGLE_OFFSET + idx as f32 * (TAU * 0.25);
    (RING_CENTER.0 + a.cos() * RING_RADIUS, RING_CENTER.1 + a.sin() * RING_RADIUS)
}

/// Organically curving eastern creek bank sweeping diagonally through the western valley.
pub fn bank(z: f32) -> f32 {
    -5.1 + 1.55 * (0.21 * z + 0.75).cos() + 0.78 * (0.50 * z - 0.55).sin()
}

/// Western rocky shore of the SW dry stone-arch cove island (creates a real navigable west bank!).
pub fn sw_cove_sdf(x: f32, z: f32) -> f32 {
    let dx = (x - (-15.2)) / 5.4;
    let dz = (z - 8.4) / 5.2;
    let ang = dz.atan2(dx);
    let wob = 0.12 * (ang * 2.0 + 0.5).sin() + 0.06 * (ang * 4.0 - 0.8).cos();
    (dx.hypot(dz) - (1.0 + wob)) * 5.0
}

/// Signed distance to the brimming NW Upper Cliff Spring Pool rim (negative inside water).
pub fn upper_pool_sdf(x: f32, z: f32) -> f32 {
    let dx = (x - UPPER_POOL_X) / 2.45;
    let dz = (z - UPPER_POOL_Z) / 1.85;
    let angle = dz.atan2(dx);
    let wobble = 0.09 * (angle * 3.0 + 0.6).sin() + 0.05 * (angle * 5.0 - 1.1).cos();
    (dx.hypot(dz) - (1.0 + wobble)) * 2.05
}

/// Water surface elevation at `(x, z)` if inside either water tier.
pub fn water_level_at(x: f32, z: f32) -> Option<f32> {
    if upper_pool_sdf(x, z) < 0.10 {
        Some(UPPER_WATER_LEVEL)
    } else if x < bank(z) + 0.14 && sw_cove_sdf(x, z) > -0.15 && upper_pool_sdf(x, z) > 1.8 {
        Some(WATER_LEVEL)
    } else {
        None
    }
}

/// Water tier ID (`0` dry, `1` lower curving creek, `2` high NW cliff spring pool).
pub fn water_tier_at(x: f32, z: f32) -> u8 {
    if upper_pool_sdf(x, z) < 0.0 && terrain(x, z) < UPPER_WATER_LEVEL - 0.02 {
        2
    } else if x < bank(z) + 0.12
        && sw_cove_sdf(x, z) > -0.10
        && terrain(x, z) < WATER_LEVEL - 0.01
    {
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
    0.34 * (0.95 * v).sin() + 0.08 * v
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
    pub lamps: [Placement; 9],
    pub stones: Vec<Stone>,
    heights: Vec<f32>,
}

pub fn scene() -> &'static Scene {
    static MAP: OnceLock<Scene> = OnceLock::new();
    MAP.get_or_init(Scene::new)
}

fn elevation(gate: Placement, x: f32, z: f32) -> f32 {
    let (u, v) = gate.local(x, z);
    let rough = 0.045 * (0.65 * z + 0.45 * x).sin() + 0.038 * (0.9 * x - 0.35 * z).sin();
    let meadow_base = 0.14 + rough;

    // 1. Mid-tier Archway Terrace (Zone 2, around gate (8.2, 2.8), y ≈ 1.00m) with passable front & west return ramps.
    let lip = (v - 1.35 + 0.38 * smooth(1.0, 2.0, -u) + 0.11 * (x * 1.9).sin())
        .max(3.6 - x + 0.18 * (z * 1.4).sin());
    let shelf = 1. - smooth(-0.22, 0.28, lip);
    let ramp = 1. - smooth(0.45, 5.2, v);
    let sides = smooth(0.75, 1.55, (u - path_center(v)).abs());
    // Smooth gentle west-side walk-up ramp strictly WEST of the archway (x ∈ [2.2..6.2]) for returning from creek!
    let west_return = smooth(2.2, 5.4, x) * (1. - smooth(5.6, 7.0, x)) * (1. - smooth(1.4, 3.4, (z - 3.4).abs()));
    let gate_terrace = 0.88 * (ramp + (shelf - ramp) * sides).max(west_return * 0.96) * smooth(12.5, 4.5, z);

    // 2. East Root-Canopy Forest Highlands (Zone 4, x ∈ [11..24], z ∈ [-12..0], rising up to y ≈ 2.05m).
    // Broad gentle ramp skirt ensures jumping off ANY flank drops safely back onto walkable terrain!
    let root_d = ((x - 17.5) / 7.8).hypot((z - (-5.8)) / 6.4);
    let root_hill = 1. - smooth(0.38, 1.42, root_d);
    let root_hollow = 1. - smooth(0.0, 2.2, (x - ROOT_HOLLOW_POS.0).hypot(z - ROOT_HOLLOW_POS.1));
    let root_tier = 1.96 * root_hill - 0.12 * root_hollow;

    // Gentle east-bank stepping ridge leading from Archway (8.2, 2.8) down to Zone 3 & back up.
    let east_bank_shelf = 0.88 * (1. - smooth(0.6, 3.2, (x - 2.2).abs() * 0.30 + (z - 6.6).abs() * 0.38));

    // 3. Mid-Cliff Resonance Switchback Terrace (Zone 6b, around (-2.6, -7.8), y ≈ 1.45m).
    let mid_cliff_d = ((x - (-2.6)) / 4.2).hypot((z - (-7.8)) / 3.1);
    let mid_cliff = 1.34 * (1. - smooth(0.42, 1.25, mid_cliff_d));
    // Dry east-bank switchback ramp climbing smoothly from (-3.2, -3.8) up to (-2.6, -7.8).
    let sw_u = smooth(-3.6, -7.8, z);
    let sw_cx = -3.3 + sw_u * 0.7;
    let sw_band = 1. - smooth(0.95, 2.25, (x - sw_cx).abs());
    let switchback_low = (0.12 + 1.24 * sw_u) * sw_band * smooth(-2.8, -3.8, z) * (1. - smooth(-7.8, -9.2, z));

    // 4. High NW Cliff Spring Plateau (Zone 6c, y ≈ 2.32m) cradling the Upper Cliff Spring Basin!
    let pool_d = upper_pool_sdf(x, z);
    let cliff_plateau = 1. - smooth(0.85, 2.6, pool_d);
    let overlook_lobe = 1. - smooth(0.55, 1.55, ((x - (-3.2)) / 4.2).hypot((z - (-13.0)) / 3.1));
    let whistle_spur = 1. - smooth(0.45, 1.35, ((x - WIND_WHISTLE_POS.0) / 1.9).hypot((z - WIND_WHISTLE_POS.1) / 1.5));
    let upper_shelf = cliff_plateau.max(overlook_lobe * 0.98).max(whistle_spur * 0.96);
    let upper_y = 2.30 * upper_shelf;
    // Upper switchback ramp connecting Resonance Terrace (-2.6, -7.8, y≈1.45) up to Overlook (-4.2, -12.6, y≈2.25).
    let hi_ramp_u = smooth(-7.8, -12.4, z);
    let hi_band = 1. - smooth(1.0, 2.2, (x - (-2.6 - hi_ramp_u * 1.6)).abs());
    let switchback_hi = (1.36 + 0.92 * hi_ramp_u) * hi_band * smooth(-6.8, -8.0, z) * (1. - smooth(-12.6, -14.0, z));

    // Carve the Upper Cliff Spring Pool basin down to y ≈ 1.55m, plus tight stone-framed rim notches
    // where the hollowed log trough (S) and cliff waterfall (SW) pour directly out of the pool!
    let basin_carve = (1. - smooth(-0.45, 0.22, pool_d)) * 0.80;
    // Continuous groove right beneath the wooden log trough from pool rim (-8.65, -11.55) across the cliff brow (-9.05, -10.35)!
    let (tx0, tz0, tx1, tz1) = (-8.65_f32, -11.55_f32, -9.12_f32, -10.10_f32);
    let (tdx, tdz) = (tx1 - tx0, tz1 - tz0);
    let tu = (((x - tx0) * tdx + (z - tz0) * tdz) / (tdx * tdx + tdz * tdz)).clamp(0., 1.);
    let tdist = (x - (tx0 + tdx * tu)).hypot(z - (tz0 + tdz * tu));
    let trough_notch = (1. - smooth(0.26, 0.74, tdist)) * (0.62 + 0.46 * tu);
    let waterfall_notch = (1. - smooth(0.28, 0.78, (x - (-10.42)).hypot(z - (-11.98)))) * 0.52;

    // 5. Flatten Stone Still Ring meadow gently around (13.5, 11.5) so flagstones rest level!
    let ring_flat = 1. - smooth(2.2, 4.4, (x - RING_CENTER.0).hypot(z - RING_CENTER.1));

    let land_raw = meadow_base
        .max(0.14 + rough + gate_terrace)
        .max(0.14 + rough + east_bank_shelf)
        .max(0.14 + rough + root_tier)
        .max(0.14 + rough + mid_cliff)
        .max(0.14 + rough + switchback_low)
        .max(0.14 + rough + switchback_hi)
        .max(upper_y + 0.04 * rough)
        - basin_carve
        - trough_notch
        - waterfall_notch;
    let base_turf = land_raw * (1. - ring_flat) + 0.16 * ring_flat;

    // 6. Carve the wide curving lower creek channel west of bank(z),
    // preserving gentle walk-out pebble beach ramps so the player can ALWAYS climb back onto dry land!
    let creek_mask = smooth(-0.68, 0.72, x - bank(z));
    let sw_land = 1. - smooth(-0.65, 0.85, sw_cove_sdf(x, z));
    let cliff_protect = smooth(0.16, 0.52, upper_shelf);
    let land_factor = creek_mask.max(sw_land).max(cliff_protect);
    let bed = -0.44 + 0.032 * (x * 1.1 + z * 0.9).sin();
    let mut h = bed + (base_turf - bed) * land_factor;
    // Controlled natural outer valley ridge enclosure on the far East / South-East & North-East rim
    // so routes feel sculpted and guided rather than hitting invisible flat walls!
    let east_rim = smooth(22.2, 28.5, x) * 2.4;
    let south_rim = smooth(15.2, 22.0, z) * smooth(-6.0, 6.0, x) * 2.2;
    let north_rim = smooth(-13.8, -20.5, z) * smooth(1.5, 9.5, x) * 2.3;
    h += east_rim.max(south_rim).max(north_rim);
    // Slight rocky elevation around SW cove back wall so the natural grotto nestles into solid rock.
    let cove_back = 1. - smooth(1.2, 3.6, (x - (-17.8)).hypot(z - 11.2));
    h += 0.65 * cove_back * sw_land;
    h
}

impl Scene {
    fn new() -> Self {
        let mut rng = Rng(0x3521a80d);
        // Strongly oblique dry-stacked boulder archway (~-33° world yaw -> ~51° diagonal on screen).
        let gate = Placement::scatter(&mut rng, 8.2, 2.8, -0.60..-0.54);
        // Progressive pure-natural unpainted stone lantern chain guiding EVERY main route & branch!
        let lamps = [
            Placement::scatter(&mut rng, 10.6, 3.9, 0.34..0.63),   // 0: Archway SE flank
            Placement::scatter(&mut rng, 5.4, 1.3, -0.69..-0.36),  // 1: Archway NW flank
            Placement::scatter(&mut rng, -3.2, -12.2, -0.45..-0.18), // 2: High Cliff Overlook
            Placement::scatter(&mut rng, 11.5, 8.4, 0.25..0.55),   // 3: Stone Still Ring exit guide
            Placement::scatter(&mut rng, 1.8, 5.2, -0.55..-0.25),  // 4: Creek bank & Dewling overlook
            Placement::scatter(&mut rng, 13.8, -1.6, 0.20..0.52),  // 5: East Root Forest entrance
            Placement::scatter(&mut rng, 17.5, -5.0, -0.48..-0.20), // 6: Root Forest hollow approach
            Placement::scatter(&mut rng, -12.8, 8.6, 0.30..0.62),  // 7: SW Dry Stone-Arch Cove mouth
            Placement::scatter(&mut rng, -2.2, -4.4, -0.50..-0.22), // 8: NW Cliff Switchback base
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

        // 1. Stepping stones climbing obliquely from Stone Still Ring through the Three-Boulder Archway!
        for i in -8..=11 {
            let v = i as f32 * 0.52;
            let (x, z) = gate.world(path_center(v) + rng.range(-0.06, 0.06), v);
            let pose = Placement::scatter(&mut rng, x, z, yaw - 0.22..yaw + 0.22);
            let top = map.terrain(x, z) + 0.075;
            map.stones.push(Stone::new(&mut rng, pose, top, [0.62, 0.32], 0.16, true));
        }

        // 2. Winding stepping stones from Mid-Terrace into East Root-Canopy Moss Forest (Zone 4)
        // + south return trail descending cleanly back toward Archway & main road!
        for &(x, z) in &[
            (10.8, 0.4), (12.2, -0.9), (13.6, -2.2), (15.1, -3.5),
            (16.6, -4.7), (18.0, -5.8), (19.0, -6.4),
            // Backward high root spur toward Hidden Pebble #2 (21.4, -1.6)
            (20.4, -4.8), (21.0, -3.1),
            // Gentle south return stepping stones back to Archway terrace (guarantees zero drop trap!)
            (17.8, -0.8), (15.6, 0.6), (13.4, 1.8), (11.6, 2.5),
            // Gentle west terrace descent stones connecting Archway -> Zone 3 Creek Bank both ways!
            (5.4, 3.2), (4.2, 4.2), (3.1, 5.3),
            // SW Cove shore stepping stones leading cleanly up from creek to grotto mouth!
            (-11.4, 7.6), (-12.5, 8.2), (-13.7, 8.9), (-14.7, 9.4),
        ] {
            let pose = Placement::scatter(&mut rng, x, z, -0.7..0.4);
            let top = map.terrain(x, z) + 0.08;
            map.stones.push(Stone::new(&mut rng, pose, top, [0.54, 0.34], 0.18, true));
        }

        // 3. Oblique switchback stepping stones climbing dry NW cliff bank -> Resonance Pillars -> High Overlook!
        for &(x, z) in &[
            (-3.2, -4.1), (-3.0, -5.2), (-2.8, -6.3), (-2.6, -7.3),
            (-2.8, -8.9), (-3.1, -10.1), (-3.5, -11.3), (-4.0, -12.3),
        ] {
            let pose = Placement::scatter(&mut rng, x, z, -0.8..0.5);
            let top = map.terrain(x, z) + 0.085;
            map.stones.push(Stone::new(&mut rng, pose, top, [0.58, 0.34], 0.18, true));
        }

        // 4. Mid-creek smooth natural boulders (walkable & surrounded by lacy foam/caustics!).
        for &(x, z, size, h_mul) in &[
            (-4.8, 3.4, 0.68, 0.62),  // Key Mid-Creek Boulder beside seesaw!
            (-8.8, 1.8, 0.56, 0.72),
            (-9.6, 4.4, 0.52, 0.75),
            (-7.4, -3.2, 0.54, 0.70),
            (-11.2, -4.8, 0.58, 0.76),
            (-10.4, -1.8, 0.48, 0.74),
            (-12.2, 1.2, 0.62, 0.78),
            (-7.8, 8.6, 0.55, 0.72),
            (-11.8, 7.6, 0.64, 0.80), // Shadowed SW boulder hiding Shy Moss-Shell Critter (Hidden C)
            (-12.6, 11.4, 0.54, 0.74),
        ] {
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * h_mul;
            let top = WATER_LEVEL - 0.04 + height;
            map.stones.push(Stone::new(&mut rng, pose, top, [size, size * 1.06], height, false));
        }

        // 5. Natural riverbank boulders lining the long curving creek (clear of plunges & seesaw).
        for step in -20..=18 {
            let z = step as f32 * 1.15 + rng.range(-0.35, 0.35);
            let x = bank(z) + rng.range(-0.42, 0.22);
            if (x - CASCADE_PLUNGE.0).hypot(z - CASCADE_PLUNGE.1) < 1.3
                || (x - WHEEL_PLUNGE.0).hypot(z - WHEEL_PLUNGE.1) < 1.2
                || (x - (-4.8)).hypot(z - 3.4) < 1.4
                || (x - (-6.8)).hypot(z - 1.4) < 1.8
                || upper_pool_sdf(x, z) < 1.5
            {
                continue;
            }
            let size = rng.range(0.24, 0.46);
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.80;
            let top = WATER_LEVEL - 0.05 + height;
            map.stones.push(Stone::new(&mut rng, pose, top, [size, size * 1.08], height, false));
        }

        // 6. Dry-stacked boulders rimming the grand NW Upper Cliff Spring Pool (leaving SW & S outlets framed).
        for k in 0..22 {
            let angle = k as f32 * TAU / 22.;
            if (angle - 2.32).abs() < 0.32 || (angle - 1.54).abs() < 0.26 || angle < 0.32 || angle > TAU - 0.32 {
                continue;
            }
            let x = UPPER_POOL_X + angle.cos() * 2.58;
            let z = UPPER_POOL_Z + angle.sin() * 1.94;
            let size = rng.range(0.36, 0.56);
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.92;
            let top = UPPER_WATER_LEVEL + height * 0.58;
            map.stones.push(Stone::new(&mut rng, pose, top, [size, size * 1.08], height, false));
        }
        // Two flanking mossy spout-lip boulders framing the hollowed log trough exit cleanly!
        for &(x, z, size) in &[(-9.22_f32, -11.56_f32, 0.42_f32), (-8.04, -11.58, 0.40)] {
            let pose = Placement::scatter(&mut rng, x, z, 0.0..TAU);
            let height = size * 0.90;
            map.stones.push(Stone::new(&mut rng, pose, UPPER_WATER_LEVEL + height * 0.52, [size, size * 1.04], height, false));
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
            let d_bank = (bank(z) - x).max(0.01);
            let d_cove = sw_cove_sdf(x, z).max(0.01);
            let d_cliff = (upper_pool_sdf(x, z) - 1.45).max(0.01);
            d_bank.min(d_cove).min(d_cliff)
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
            assert!((world.1 - map.gate.z).abs() > 0.35);
        }
        assert!(map.lamps[0].sin * map.lamps[1].sin < 0.);
    }

    #[test]
    fn treads_support_the_hero_and_the_terrace_is_elevated() {
        let map = scene();
        assert!(map.gate_base() - map.floor(RING_CENTER.0, RING_CENTER.1) > 0.65);
        for stone in &map.stones {
            let p = stone.pose;
            assert!(map.floor(p.x, p.z) >= stone.top - 0.001);
        }
        let mut last = map.gate_base();
        for i in 0..80 {
            let v = i as f32 * 0.065;
            let (x, z) = map.gate.world(path_center(v), v);
            let y = map.floor(x, z);
            assert!((y - last).abs() < 0.18, "discontinuity at {v}");
            last = y;
        }
        assert!(map.gate_base() - last > 0.45);
    }

    #[test]
    fn upper_pool_and_lower_creek_have_distinct_water_tiers() {
        assert_eq!(water_tier_at(UPPER_POOL_X, UPPER_POOL_Z), 2);
        assert_eq!(water_level_at(UPPER_POOL_X, UPPER_POOL_Z), Some(UPPER_WATER_LEVEL));
        assert_eq!(water_tier_at(-8.0, 2.0), 1);
        assert_eq!(water_level_at(-8.0, 2.0), Some(WATER_LEVEL));
        assert_eq!(water_tier_at(RING_CENTER.0, RING_CENTER.1), 0);
        assert_eq!(water_level_at(RING_CENTER.0, RING_CENTER.1), None);
        assert!(terrain(ROOT_HOLLOW_POS.0, ROOT_HOLLOW_POS.1) > 1.7);
        assert!(terrain(SW_COVE_CENTER.0, SW_COVE_CENTER.1) > -0.05);
    }
}
