//! Declarative `560m × 520m` Chapter 1 ("水灵之谷") world specification & spatial acceleration grid.
//!
//! Single source of truth for:
//! - Central Hub Sanctuary (`0, 0`) with Water Spirit Mother & North Water-Curtain Exit;
//! - East Wing "青菌雪峰": 36 winding switchback layers (`0m -> +115.8m`, `~1,720m` unfolded trail,
//!   4 altitude biome bands: Emerald Foothill -> Misty Moss Forest -> Alpine Gold Ridge -> Snow/Ice Peak);
//! - West Wing "碧溪古树峡谷": multi-island creek, Vine Rafts, 3D elevated Root Bridge & Root Citadel,
//!   Seesaw Wedge + 60m Rolling Boulder U-chute + Bramble Dam + Dual Waterwheel water-rise;
//! - Northwest Wing "银芒古迹群山": 3-tier pampas hills, Cracked Wall, Bowl Billiard Arena (2 Chimes +
//!   Cracked Stone Cage), Upper Dry Basin + Floaty Burr-Bud lob puzzle;
//! - 12 Water Elemental Sprites (rescue >= 8 to awaken Water Spirit Mother & learn Water Morph);
//! - 5 Strategic Stone Lanterns (Hub Foot Anchor + Mid-Mountain Camp + 3 Wing Summit/End Teleport Lanterns).
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const WORLD_MIN_X: f32 = -280.0;
pub const WORLD_MAX_X: f32 = 280.0;
pub const WORLD_MIN_Z: f32 = -260.0;
pub const WORLD_MAX_Z: f32 = 260.0;

pub const BUCKET_SIZE: f32 = 32.0;
pub const BUCKET_MIN_X: i32 = -9;
pub const BUCKET_MAX_X: i32 = 9;
pub const BUCKET_MIN_Z: i32 = -9;
pub const BUCKET_MAX_Z: i32 = 9;
const BUCKET_W: usize = (BUCKET_MAX_X - BUCKET_MIN_X + 1) as usize;
const BUCKET_H: usize = (BUCKET_MAX_Z - BUCKET_MIN_Z + 1) as usize;

/// Hero rescue threshold to awaken the Water Spirit Mother & learn Water Morph:
/// 15 total sprites (12 mainline + 3 gold-crown hidden); awakening requires >= 12 delivered AND >= 3 from each of East/West/NW wings.
pub const SPRITE_TOTAL: usize = 15;
pub const SPRITE_GOAL: usize = 12;
pub const WING_MIN_GOAL: usize = 3;

/// Altitude threshold above which East Summit periodic snow gusts blow (5s calm / 3s strong gust).
pub const EAST_WIND_START_Y: f32 = 105.0;

/// 5 Strategic Stone Lanterns (all ignited & fast-traveled via `A`).
pub const LANTERN_COUNT: usize = 5;

/// Altitude thresholds (metres) for the 4 continuous alpine climate & vegetation bands.
pub const BIOME_FOOTHILL_MAX_Y: f32 = 26.0;
pub const BIOME_MIST_FOREST_MAX_Y: f32 = 56.0;
#[allow(dead_code)]
pub const BIOME_ALPINE_GOLD_MAX_Y: f32 = 86.0;
pub const BIOME_SNOW_START_Y: f32 = 82.0;
pub const BIOME_ICE_START_Y: f32 = 94.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum AltitudeBiome {
    EmeraldFoothill, // 0..26m: lush tall emerald grass + silvergrass + wildflowers
    MistyMossForest, // 26..56m: deep pine moss + cliff boulders + mist
    AlpineGoldRidge, // 56..86m: short golden/autumn alpine grass + wind-scoured rock
    SnowIceSummit,   // 86..118m: snow pillows + slick glaze ice + snow pines + snowfall
}

#[allow(dead_code)]
pub fn altitude_biome(y: f32) -> AltitudeBiome {
    if y < BIOME_FOOTHILL_MAX_Y {
        AltitudeBiome::EmeraldFoothill
    } else if y < BIOME_MIST_FOREST_MAX_Y {
        AltitudeBiome::MistyMossForest
    } else if y < BIOME_ALPINE_GOLD_MAX_Y {
        AltitudeBiome::AlpineGoldRidge
    } else {
        AltitudeBiome::SnowIceSummit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    MeadowSoil,
    Stone,
    WoodBark,
    VelvetMoss,
    PackedSnow,
    GlazeIce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailKind {
    HubPlaza,
    MainPath,
    MountainTrail,
    MountainSteps,
    MountainMushroomCliff,
    MountainSaddle,
    MountainSnowTrail,
    MountainIceRamp,
    WestCreekBank,
    WestBoulderChute,
    NwSilvergrass,
    NwBowlArena,
    NorthFinale,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct TrailSeg {
    pub ax: f32,
    pub az: f32,
    pub ay: f32,
    pub bx: f32,
    pub bz: f32,
    pub by: f32,
    pub hw: f32,
    pub kind: TrailKind,
    /// Optional 1..=36 mountain layer index for WPE volume/reachability verification.
    pub mountain_layer: u8,
}

impl TrailSeg {
    pub fn length_2d(self) -> f32 {
        (self.bx - self.ax).hypot(self.bz - self.az)
    }

    pub fn length_3d(self) -> f32 {
        let h = self.length_2d();
        h.hypot(self.by - self.ay)
    }

    /// Returns `(signed_dist_to_edge, blended_elev, t_along)`.
    #[inline]
    pub fn eval(self, x: f32, z: f32) -> (f32, f32, f32) {
        let dx = self.bx - self.ax;
        let dz = self.bz - self.az;
        let len2 = (dx * dx + dz * dz).max(0.0001);
        let u = (((x - self.ax) * dx + (z - self.az) * dz) / len2).clamp(0.0, 1.0);
        let cx = self.ax + dx * u;
        let cz = self.az + dz * u;
        let dist = (x - cx).hypot(z - cz) - self.hw;
        let elev = match self.kind {
            // Hard mushroom cliff: sharp vertical cliff step at u = 0.55 so walking up is impossible!
            TrailKind::MountainMushroomCliff => {
                let step = smooth(0.47, 0.56, u);
                self.ay + (self.by - self.ay) * step
            }
            // Snow steps: crisp stepped terrace risers requiring double-jump timing on snow!
            TrailKind::MountainSnowTrail => {
                let s = (u * 3.0).floor() / 3.0 + smooth(0.18, 0.42, (u * 3.0).fract()) / 3.0;
                self.ay + (self.by - self.ay) * s.clamp(0.0, 1.0)
            }
            // Saddle dip: realistic dip -2.6m at mid-span before surging up!
            TrailKind::MountainSaddle => {
                let base = self.ay + (self.by - self.ay) * smooth(0.0, 1.0, u);
                let dip = (u * std::f32::consts::PI).sin().powi(2) * 2.6;
                base - dip
            }
            _ => self.ay + (self.by - self.ay) * smooth(0.0, 1.0, u),
        };
        (dist, elev, u)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum PlatformKind {
    RockPillar,
    CliffDeck,
    LogBridge,
    RootBridge,
    FloatingDock,
    SnowLedge,
    IceRamp,
}

/// True 3D solid platform / bridge / floating pillar supporting multi-story vertical overlap!
#[derive(Clone, Copy, Debug)]
pub struct SolidPlatform {
    pub x: f32,
    pub z: f32,
    pub top_y: f32,
    pub thickness: f32,
    pub rx: f32,
    pub rz: f32,
    pub yaw: f32,
    pub kind: PlatformKind,
    pub surface: SurfaceKind,
    /// Optional unlock ID (`0` = always active; `1` = East log bridge 1; `2` = East log bridge 2; `3` = West rising dock).
    pub unlock_id: u8,
}

impl SolidPlatform {
    #[inline]
    pub fn contains_xz(&self, x: f32, z: f32, margin: f32) -> bool {
        let dx = x - self.x;
        let dz = z - self.z;
        let (s, c) = self.yaw.sin_cos();
        let lx = dx * c + dz * s;
        let lz = -dx * s + dz * c;
        match self.kind {
            PlatformKind::RockPillar => (lx / (self.rx + margin)).hypot(lz / (self.rz + margin)) <= 1.0,
            _ => lx.abs() <= self.rx + margin && lz.abs() <= self.rz + margin,
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct MushroomSpec {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// `true` above +84m: alpine ice-blue Frost Bounce Mushroom!
    pub frost: bool,
    /// Optional extra launch boost for extra-tall cliff/chasm jumps.
    pub launch_vy: f32,
    /// Associated mountain layer (0 for hub/west/nw).
    pub layer: u8,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct SporeSpec {
    pub home_x: f32,
    pub home_y: f32,
    pub home_z: f32,
    pub bob_amp: f32,
    pub phase: f32,
    pub layer: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct BeetleSpec {
    pub home_x: f32,
    pub home_z: f32,
    pub patrol_dx: f32,
    pub patrol_dz: f32,
    pub arena_id: u8, // 0 = NW Lower Pasture, 1 = NW Bowl Arena, 2 = West Ridge
}

#[derive(Clone, Copy, Debug)]
pub struct BurrBudSpec {
    pub x: f32,
    pub z: f32,
    pub is_nw_puzzle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteWing {
    Hub,
    West,
    Nw,
    East,
    North,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteCondition {
    /// #1 Hub shore Burr-Bud (#33) pushed into Sanctuary Pool -> blooms open!
    InsideHubBud,
    /// #2 West Creek dual alternating vine-raft relay to South Reed Island.
    WestRaftIsland,
    /// #3 West 60m rolling boulder smashes Bramble Vine Barrier (#36).
    BehindWestBramble,
    /// #4 West dual-gate waterwheel raises floating moss dock to canopy alcove.
    WestWaterwheelLift,
    /// #5★ West hidden gold crown: 24s timed dash through 8 floating dewdrop rings (#52).
    WestTimedRings,
    /// #6 NW sunken bowl billiard ricochet ringing both Echo Chimes -> shatters Stone Cage (#37).
    InsideNwCage,
    /// #7 NW winding silvergrass trail hide-and-seek chase (tag 3 times).
    NwChaseSpirit,
    /// #8 NW north sluice fills Dry Dew Basin + red mushroom lobs Burr-Bud (#33) into basin -> blooms!
    InsideNwBudBasin,
    /// #9 NW hilltop 5-tone pentatonic mossy chime pads memory sequence.
    NwMusicalPads,
    /// #10 East L04-L08 red mushrooms + fragile mossy cliff pillars pure platforming course.
    EastPlatformCourse,
    /// #11 East L17-L18 triple Airy Spore-Bouncer mid-air chasm relay.
    EastSporeChain,
    /// #12★ East hidden gold crown tucked under Layer 12 Saddle Timber Bridge.
    EastUnderBridgeCave,
    /// #13 East L24-L25 GlazeIce downhill slalom through 6 pine-branch icicle gates + frost mushroom leap.
    EastIceSlalom,
    /// #14 East L29-L36 +105m..+120m periodic snow-gust shelter sprint to twin full-snow pine summit.
    EastWindSummit,
    /// #15★ North hidden gold crown behind side waterfall cleft (requires Form::Water upstream dive).
    NorthWaterfallDive,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct WaterSpriteSpec {
    pub id: u8,
    pub x: f32,
    pub y_hint: f32,
    pub z: f32,
    pub bonus_crown: bool,
    pub condition: SpriteCondition,
    pub wing: SpriteWing,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct LanternSpec {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub is_hub_anchor: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct WaterBodySpec {
    pub tier: u8,
    pub level: f32,
    pub ax: f32,
    pub az: f32,
    pub bx: f32,
    pub bz: f32,
    pub radius: f32,
    pub is_circle: bool,
}

impl WaterBodySpec {
    #[inline]
    pub fn sdf(&self, x: f32, z: f32) -> f32 {
        if self.is_circle {
            let d = (x - self.ax).hypot(z - self.az) - self.radius;
            let ang = (z - self.az).atan2(x - self.ax);
            d + 0.16 * (ang * 3.0 + 0.5).sin()
        } else {
            let dx = self.bx - self.ax;
            let dz = self.bz - self.az;
            let len2 = (dx * dx + dz * dz).max(0.0001);
            let u = (((x - self.ax) * dx + (z - self.az) * dz) / len2).clamp(0.0, 1.0);
            let cx = self.ax + dx * u;
            let cz = self.az + dz * u;
            (x - cx).hypot(z - cz) - self.radius + 0.45 * (x * 0.14 + z * 0.12).sin()
        }
    }
}

/// Summary metrics for automated WPE volume & mountain-climb duration tests.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct MountainLayerCheckpoint {
    pub layer: u8,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub kind: TrailKind,
    pub requires_mushroom: bool,
    pub requires_spore_chain: bool,
    pub has_snow_or_ice: bool,
}

#[allow(dead_code)]
pub struct WorldSpec {
    pub trails: Vec<TrailSeg>,
    pub platforms: Vec<SolidPlatform>,
    pub mushrooms: Vec<MushroomSpec>,
    pub spores: Vec<SporeSpec>,
    pub beetles: Vec<BeetleSpec>,
    pub burr_buds: Vec<BurrBudSpec>,
    pub sprites: [WaterSpriteSpec; SPRITE_TOTAL],
    pub lanterns: [LanternSpec; LANTERN_COUNT],
    pub water_bodies: Vec<WaterBodySpec>,
    pub mountain_layers: Vec<MountainLayerCheckpoint>,
    pub mountain_total_length_m: f32,
    pub mountain_summit_y: f32,

    // Key landmark positions
    pub hub_center: (f32, f32),
    pub sanctuary_pool: (f32, f32),
    pub north_gate: (f32, f32),
    pub upper_spring_pool: (f32, f32),
    pub waterfall_plunge: (f32, f32),
    pub west_raft_starts: [(f32, f32); 2],
    pub west_root_hollow: (f32, f32),
    pub west_boulder_start: (f32, f32),
    pub west_boulder_target: (f32, f32),
    pub west_wedge_pos: (f32, f32),
    pub west_bramble_pos: (f32, f32),
    pub west_waterwheel_pos: (f32, f32),
    pub west_wheel_debris_pos: (f32, f32),
    pub west_sluice_pos: (f32, f32),
    pub west_ring_start: (f32, f32, f32),
    pub west_rings: [(f32, f32, f32); 8],
    pub nw_cracked_wall_pos: (f32, f32),
    pub nw_cage_pos: (f32, f32),
    pub nw_chime_pos: [(f32, f32); 2],
    pub nw_dry_basin_pos: (f32, f32),
    pub nw_sluice_pos: (f32, f32),
    pub nw_chase_waypoints: [(f32, f32); 4],
    pub nw_music_center: (f32, f32),
    pub nw_music_pads: [(f32, f32); 5],
    pub east_shortcut_logs: [(f32, f32, f32); 2],
    pub east_fragile_pillars: [(f32, f32, f32); 3],
    pub east_slalom_start: (f32, f32, f32),
    pub east_slalom_gates: [(f32, f32, f32, f32); 6],
    pub east_wind_shelters: Vec<(f32, f32, f32)>,
    pub north_waterfall_cleft: (f32, f32, f32),
    /// Natural dense boundary shrubs / low ruin borders enforcing Pang-Town single winding path across flat meadows.
    pub meadow_border_hedges: Vec<(f32, f32, f32)>,

    // 32m spatial acceleration buckets for fast O(1) terrain queries across 560m × 520m
    trail_buckets: Vec<Vec<usize>>,
}

#[inline]
pub fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let t = ((v - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[inline]
fn bucket_idx(bx: i32, bz: i32) -> usize {
    let ix = (bx - BUCKET_MIN_X).clamp(0, BUCKET_W as i32 - 1) as usize;
    let iz = (bz - BUCKET_MIN_Z).clamp(0, BUCKET_H as i32 - 1) as usize;
    iz * BUCKET_W + ix
}

pub fn world_spec() -> &'static WorldSpec {
    static SPEC: OnceLock<WorldSpec> = OnceLock::new();
    SPEC.get_or_init(WorldSpec::build)
}

impl WorldSpec {
    fn build() -> Self {
        let mut trails: Vec<TrailSeg> = Vec::with_capacity(140);
        let mut platforms: Vec<SolidPlatform> = Vec::with_capacity(64);
        let mut mushrooms: Vec<MushroomSpec> = Vec::with_capacity(48);
        let mut spores: Vec<SporeSpec> = Vec::with_capacity(16);
        let mut beetles: Vec<BeetleSpec> = Vec::with_capacity(10);
        let mut burr_buds: Vec<BurrBudSpec> = Vec::with_capacity(6);
        let mut mountain_layers: Vec<MountainLayerCheckpoint> = Vec::with_capacity(40);

        let hub_center = (0.0_f32, 4.0_f32);
        let sanctuary_pool = (0.0_f32, -4.5_f32);
        let north_gate = (0.0_f32, -34.0_f32);
        let upper_spring_pool = (0.0_f32, -56.0_f32);
        let waterfall_plunge = (3.0_f32, -46.0_f32);

        // =====================================================================
        // 1. CENTRAL SANCTUARY HUB & NORTH WATER-CURTAIN EXIT (0m -> +16m)
        // =====================================================================
        // Wide sunny central meadow basin
        trails.push(TrailSeg { ax: -14.0, az: 6.0, ay: 0.25, bx: 14.0, bz: 6.0, by: 0.25, hw: 14.0, kind: TrailKind::HubPlaza, mountain_layer: 0 });
        trails.push(TrailSeg { ax: 0.0, az: 12.0, ay: 0.25, bx: 0.0, bz: -12.0, by: 0.30, hw: 14.5, kind: TrailKind::HubPlaza, mountain_layer: 0 });
        // North flagstone stairs up to Water-Curtain Archway (+4.8m) and Upper Spring Pool (+15.5m)
        trails.push(TrailSeg { ax: 0.0, az: -12.0, ay: 0.35, bx: 0.0, bz: -30.0, by: 4.50, hw: 6.2, kind: TrailKind::NorthFinale, mountain_layer: 0 });
        trails.push(TrailSeg { ax: 0.0, az: -30.0, ay: 4.50, bx: 0.0, bz: -40.0, by: 5.20, hw: 5.5, kind: TrailKind::NorthFinale, mountain_layer: 0 });
        trails.push(TrailSeg { ax: 0.0, az: -40.0, ay: 5.20, bx: 0.0, bz: -58.0, by: 15.50, hw: 6.8, kind: TrailKind::NorthFinale, mountain_layer: 0 });
        // Hidden narrow side ledge behind North Waterfall for Bonus Water Sprite #11
        trails.push(TrailSeg { ax: 4.0, az: -36.0, ay: 5.20, bx: 14.0, bz: -52.0, by: 7.40, hw: 3.4, kind: TrailKind::NorthFinale, mountain_layer: 0 });

        // Hub purposeful teaching Burr-Bud #0 (carries Sprite #1 — push into Sanctuary Pool!) + East trailhead Bounce Mushroom
        burr_buds.push(BurrBudSpec { x: 8.5, z: -2.0, is_nw_puzzle: false });
        mushrooms.push(MushroomSpec { x: 16.5, y: 0.28, z: 4.5, frost: false, launch_vy: 11.2, layer: 0 });

        // =====================================================================
        // 2. EAST WING: "青菌雪峰" — 36 WINDING ALPINE LAYERS (0m -> +116.0m)
        //    Grand conical alpine massif centered at (150, 0), base R = 116m -> summit R = 10m
        //    over 4.5 revolutions (36 distinct segments, ~23.5m radial separation = ZERO smear!).
        //    Unfolded climb length ~1,780m -> genuine 10-14 minute mountain expedition!
        // =====================================================================
        let mtn_cx = 150.0_f32;
        let mtn_cz = 0.0_f32;
        let r_start = 116.0_f32;
        let r_end = 10.0_f32;
        let start_angle = std::f32::consts::PI; // West foot of mountain facing Central Hub (x = 34, z = 0)

        // Approach path from Hub (14, 4) straight to West Mountain Trailhead (34, 0)
        trails.push(TrailSeg { ax: 12.0, az: 4.0, ay: 0.25, bx: mtn_cx - r_start, bz: mtn_cz, by: 0.55, hw: 6.5, kind: TrailKind::MainPath, mountain_layer: 0 });

        let mut cur_x = mtn_cx - r_start;
        let mut cur_z = mtn_cz;
        let mut cur_y = 0.55_f32;
        let mut mountain_total_len = 0.0_f32;

        // Track key landmark coordinates generated along the 36 mountain layers
        let mut sprite1_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut sprite2_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut sprite3_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut sprite4_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut bonus12_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut mid_lantern_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut summit_lantern_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut shortcut_log1 = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut shortcut_log2 = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut east_fragile_pillars = [(0.0_f32, 0.0_f32, 0.0_f32); 3];
        let mut east_slalom_start = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut east_slalom_gates = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); 6];
        let mut east_wind_shelters: Vec<(f32, f32, f32)> = Vec::new();

        // 36 distinct alpine layers wrapping 4.5 revolutions counterclockwise (start -> South -> East -> North -> West)
        // with organic radial zigzags so every single layer feels crooked, scenic, and varied!
        let total_turns = 4.5_f32;
        for layer_idx in 1..=36u8 {
            let k = (layer_idx - 1) as f32;
            let u0 = k / 36.0;
            let u1 = (k + 1.0) / 36.0;
            let um = (u0 + u1) * 0.5;

            let band_hw = match layer_idx {
                1..=9 => 4.2,
                10..=18 => 3.5,
                19..=27 => 2.9,
                _ => 2.8,
            };

            let is_mushroom_cliff = matches!(layer_idx, 3 | 6 | 9 | 14 | 17 | 21 | 26 | 30 | 33 | 35);
            let is_pillar_chain = matches!(layer_idx, 15 | 16);
            let is_spore_abyss = matches!(layer_idx, 22 | 25);
            let is_saddle_dip = matches!(layer_idx, 12 | 20);
            let is_ice_ramp = matches!(layer_idx, 31 | 32 | 34);
            let is_snow_trail = layer_idx >= 28 && !is_mushroom_cliff && !is_ice_ramp;

            let kind = if is_mushroom_cliff {
                TrailKind::MountainMushroomCliff
            } else if is_saddle_dip {
                TrailKind::MountainSaddle
            } else if is_ice_ramp {
                TrailKind::MountainIceRamp
            } else if is_snow_trail {
                TrailKind::MountainSnowTrail
            } else if layer_idx % 4 == 2 {
                TrailKind::MountainSteps
            } else {
                TrailKind::MountainTrail
            };

            // Vertical climb per layer: total across 36 layers reaches ~116.5m!
            // Hard mushroom cliffs rise 3.35..3.55m vertically (> 2.15m Hero double-jump limit!).
            let dy = if is_mushroom_cliff {
                if layer_idx >= 30 { 3.55 } else { 3.35 }
            } else if is_spore_abyss {
                4.20
            } else if is_pillar_chain {
                3.60
            } else if is_saddle_dip {
                2.80
            } else if is_ice_ramp {
                3.20
            } else if is_snow_trail {
                3.05
            } else {
                2.90 + ((layer_idx % 3) as f32) * 0.26
            };

            // Winding counterclockwise spiral with organic radial zigzag bends (never a sterile circle!)
            let ang_m = start_angle - um * total_turns * TAU;
            let ang_1 = start_angle - u1 * total_turns * TAU;
            let wiggle_m = ((layer_idx as f32 * 1.9).sin()) * 4.2;
            let wiggle_1 = ((layer_idx as f32 * 1.3 + 0.7).cos()) * 2.8;
            let r_m = (r_start + (r_end - r_start) * um + wiggle_m).max(8.0);
            let r_1 = (r_start + (r_end - r_start) * u1 + wiggle_1).max(7.5);

            let mid_x = mtn_cx + ang_m.cos() * r_m;
            let mid_z = mtn_cz + ang_m.sin() * r_m;
            let next_x = mtn_cx + ang_1.cos() * r_1;
            let next_z = mtn_cz + ang_1.sin() * r_1;

            let mid_y = if is_mushroom_cliff {
                cur_y + 0.12 // Level landing approach before vertical mushroom cliff!
            } else if is_saddle_dip {
                cur_y - 2.4 // Dip into mountain saddle before climbing back up!
            } else {
                cur_y + dy * 0.46
            };
            let next_y = cur_y + dy;

            let seg_a = TrailSeg {
                ax: cur_x,
                az: cur_z,
                ay: cur_y,
                bx: mid_x,
                bz: mid_z,
                by: mid_y,
                hw: band_hw,
                kind: if is_mushroom_cliff {
                    if layer_idx >= 28 { TrailKind::MountainSnowTrail } else { TrailKind::MountainTrail }
                } else {
                    kind
                },
                mountain_layer: layer_idx,
            };
            let seg_b = TrailSeg {
                ax: mid_x,
                az: mid_z,
                ay: mid_y,
                bx: next_x,
                bz: next_z,
                by: next_y,
                hw: if is_spore_abyss || is_pillar_chain { 2.5 } else { band_hw },
                kind,
                mountain_layer: layer_idx,
            };

            let layer_len = seg_a.length_3d() + seg_b.length_3d();
            mountain_total_len += layer_len;

            // Place interactive platforming features on specific layers!
            if is_mushroom_cliff {
                let mx = mid_x + (next_x - mid_x) * 0.36;
                let mz = mid_z + (next_z - mid_z) * 0.36;
                mushrooms.push(MushroomSpec {
                    x: mx,
                    y: mid_y,
                    z: mz,
                    frost: cur_y >= BIOME_SNOW_START_Y,
                    launch_vy: 11.4,
                    layer: layer_idx,
                });
            }

            if is_pillar_chain {
                for p in 0..3 {
                    let frac = 0.22 + p as f32 * 0.28;
                    let px = mid_x + (next_x - mid_x) * frac;
                    let pz = mid_z + (next_z - mid_z) * frac;
                    let py = mid_y + (next_y - mid_y) * frac + 0.55;
                    platforms.push(SolidPlatform {
                        x: px,
                        z: pz,
                        top_y: py,
                        thickness: 2.2,
                        rx: 2.0,
                        rz: 2.0,
                        yaw: 0.0,
                        kind: PlatformKind::RockPillar,
                        surface: SurfaceKind::Stone,
                        unlock_id: 0,
                    });
                    mushrooms.push(MushroomSpec {
                        x: px,
                        y: py,
                        z: pz,
                        frost: false,
                        launch_vy: 11.2,
                        layer: layer_idx,
                    });
                }
            }

            if is_spore_abyss {
                let lx = mid_x + (next_x - mid_x) * 0.22;
                let lz = mid_z + (next_z - mid_z) * 0.22;
                mushrooms.push(MushroomSpec {
                    x: lx,
                    y: mid_y + 0.1,
                    z: lz,
                    frost: false,
                    launch_vy: 11.6,
                    layer: layer_idx,
                });
                for s in 0..3 {
                    let frac = 0.36 + s as f32 * 0.20;
                    let sx = mid_x + (next_x - mid_x) * frac;
                    let sz = mid_z + (next_z - mid_z) * frac;
                    let sy = mid_y + (next_y - mid_y) * frac + 1.45;
                    spores.push(SporeSpec {
                        home_x: sx,
                        home_y: sy,
                        home_z: sz,
                        bob_amp: 0.42,
                        phase: (layer_idx as f32 * 1.1) + s as f32 * 2.1,
                        layer: layer_idx,
                    });
                }
            }

            // East L05 fragile mossy cliff pillars (#10 pure platforming obstacle course!)
            if layer_idx == 5 {
                for p in 0..3 {
                    let frac = 0.24 + p as f32 * 0.26;
                    let px = mid_x + (next_x - mid_x) * frac;
                    let pz = mid_z + (next_z - mid_z) * frac;
                    let py = mid_y + (next_y - mid_y) * frac + 0.65;
                    east_fragile_pillars[p] = (px, py, pz);
                }
            }

            // East L24 Glaze-Ice Slalom start + 6 natural pine-branch icicle gates (#13 downhill ice slalom!)
            if layer_idx == 24 {
                east_slalom_start = (cur_x, cur_y + 0.25, cur_z);
                let yaw_a = (mid_z - cur_z).atan2(mid_x - cur_x);
                let yaw_b = (next_z - mid_z).atan2(next_x - mid_x);
                for g in 0..6 {
                    let (gx, gy, gz, gyaw) = if g < 3 {
                        let f = 0.22 + g as f32 * 0.28;
                        (cur_x + (mid_x - cur_x) * f, cur_y + (mid_y - cur_y) * f + 0.1, cur_z + (mid_z - cur_z) * f, yaw_a)
                    } else {
                        let f = 0.22 + (g - 3) as f32 * 0.28;
                        (mid_x + (next_x - mid_x) * f, mid_y + (next_y - mid_y) * f + 0.1, mid_z + (next_z - mid_z) * f, yaw_b)
                    };
                    east_slalom_gates[g] = (gx, gy, gz, gyaw);
                }
            }

            // High-altitude lee-side shelters (#38 full-snow summit pines & #46 snow stone walls) above +105m for #14 periodic snow gust!
            if next_y >= EAST_WIND_START_Y - 2.0 {
                east_wind_shelters.push((mid_x, mid_y, mid_z));
                east_wind_shelters.push((next_x, next_y, next_z));
            }

            if is_saddle_dip {
                let yaw = (next_z - mid_z).atan2(next_x - mid_x);
                platforms.push(SolidPlatform {
                    x: (mid_x + next_x) * 0.5,
                    z: (mid_z + next_z) * 0.5,
                    top_y: cur_y + 0.85,
                    thickness: 0.45,
                    rx: 5.5,
                    rz: 1.45,
                    yaw,
                    kind: PlatformKind::LogBridge,
                    surface: SurfaceKind::WoodBark,
                    unlock_id: 0,
                });
                if layer_idx == 12 {
                    // Hidden Bonus Water Sprite #12 tucked right beneath Layer 12 Saddle Bridge!
                    let out_x = ang_m.cos() * 3.5;
                    let out_z = ang_m.sin() * 3.5;
                    bonus12_pos = ((mid_x + next_x) * 0.5 + out_x, cur_y - 2.1, (mid_z + next_z) * 0.5 + out_z);
                }
            }

            if is_ice_ramp {
                let ix = (mid_x + next_x) * 0.5;
                let iz = (mid_z + next_z) * 0.5;
                let iy = (mid_y + next_y) * 0.5 + 0.35;
                let yaw = (next_z - mid_z).atan2(next_x - mid_x);
                platforms.push(SolidPlatform {
                    x: ix,
                    z: iz,
                    top_y: iy,
                    thickness: 0.65,
                    rx: 4.2,
                    rz: 2.3,
                    yaw,
                    kind: PlatformKind::IceRamp,
                    surface: SurfaceKind::GlazeIce,
                    unlock_id: 0,
                });
                mushrooms.push(MushroomSpec {
                    x: next_x - (next_x - mid_x) * 0.14,
                    y: next_y - 0.15,
                    z: next_z - (next_z - mid_z) * 0.14,
                    frost: true,
                    launch_vy: 11.4,
                    layer: layer_idx,
                });
            }

            // Outward unit normal on the mountain cone for scenic overlooks & shortcuts
            let out_dx = ang_1.cos();
            let out_dz = ang_1.sin();
            match layer_idx {
                6 => {
                    let sp_x = next_x + out_dx * 8.0;
                    let sp_z = next_z + out_dz * 8.0;
                    trails.push(TrailSeg { ax: next_x, az: next_z, ay: next_y, bx: sp_x, bz: sp_z, by: next_y + 0.35, hw: 3.4, kind: TrailKind::MountainTrail, mountain_layer: 6 });
                    sprite1_pos = (sp_x, next_y + 0.35, sp_z);
                }
                8 => {
                    shortcut_log1 = (next_x + out_dx * 3.2, next_y, next_z + out_dz * 3.2);
                    platforms.push(SolidPlatform {
                        x: next_x + out_dx * 7.5,
                        z: next_z + out_dz * 7.5,
                        top_y: next_y - 1.2,
                        thickness: 0.5,
                        rx: 6.5,
                        rz: 1.4,
                        yaw: ang_1,
                        kind: PlatformKind::LogBridge,
                        surface: SurfaceKind::WoodBark,
                        unlock_id: 1,
                    });
                }
                18 => {
                    // Mid-Mountain Cloud-View Rest Camp (+56m): Sprite #2 + Mid-Mountain Lantern!
                    let camp_x = next_x + out_dx * 6.5;
                    let camp_z = next_z + out_dz * 6.5;
                    trails.push(TrailSeg { ax: next_x, az: next_z, ay: next_y, bx: camp_x, bz: camp_z, by: next_y + 0.08, hw: 6.4, kind: TrailKind::MountainTrail, mountain_layer: 18 });
                    mid_lantern_pos = (camp_x, next_y + 0.08, camp_z);
                    sprite2_pos = (camp_x - out_dz * 3.2, next_y + 0.08, camp_z + out_dx * 3.2);
                    shortcut_log2 = (next_x + out_dx * 4.0, next_y, next_z + out_dz * 4.0);
                    platforms.push(SolidPlatform {
                        x: next_x + out_dx * 9.0,
                        z: next_z + out_dz * 9.0,
                        top_y: next_y - 1.4,
                        thickness: 0.5,
                        rx: 6.8,
                        rz: 1.4,
                        yaw: ang_1,
                        kind: PlatformKind::LogBridge,
                        surface: SurfaceKind::WoodBark,
                        unlock_id: 2,
                    });
                }
                24 => {
                    let sp_x = next_x + out_dx * 7.5;
                    let sp_z = next_z + out_dz * 7.5;
                    trails.push(TrailSeg { ax: next_x, az: next_z, ay: next_y, bx: sp_x, bz: sp_z, by: next_y + 0.45, hw: 3.6, kind: TrailKind::MountainTrail, mountain_layer: 24 });
                    sprite3_pos = (sp_x, next_y + 0.45, sp_z);
                }
                36 => {
                    // +116m SNOW SUMMIT PEAK right on the crown of the alpine cone!
                    trails.push(TrailSeg { ax: next_x, az: next_z, ay: next_y, bx: mtn_cx, bz: mtn_cz, by: next_y + 0.85, hw: 9.2, kind: TrailKind::MountainSnowTrail, mountain_layer: 36 });
                    summit_lantern_pos = (mtn_cx + 2.8, next_y + 0.85, mtn_cz - 1.8);
                    sprite4_pos = (mtn_cx - 3.2, next_y + 0.85, mtn_cz + 2.4);
                }
                _ => {}
            }

            trails.push(seg_a);
            trails.push(seg_b);

            mountain_layers.push(MountainLayerCheckpoint {
                layer: layer_idx,
                start: [cur_x, cur_y, cur_z],
                end: [next_x, next_y, next_z],
                kind,
                requires_mushroom: is_mushroom_cliff || is_pillar_chain,
                requires_spore_chain: is_spore_abyss,
                has_snow_or_ice: layer_idx >= 28 || is_ice_ramp,
            });

            cur_x = next_x;
            cur_z = next_z;
            cur_y = next_y;
        }
        let mountain_summit_y = summit_lantern_pos.1;

        // =====================================================================
        // 3. WEST WING: "碧溪古树峡谷" (X ∈ [-245..-18], -2.0m -> +18.0m)
        //    Multi-Island Creek + Vine Rafts -> 3D Root Citadel & Elevated Root Bridge ->
        //    Seesaw Wedge + 60m Rolling Boulder U-Chute + Bramble Dam + Dual Waterwheel!
        // =====================================================================
        // Approach from Hub west edge to Creek Bank
        trails.push(TrailSeg { ax: -14.0, az: 6.0, ay: 0.25, bx: -42.0, bz: 16.0, by: 0.10, hw: 7.0, kind: TrailKind::WestCreekBank, mountain_layer: 0 });
        // Creek Channel & 3 Mid-Stream Islands (water level -0.35m, islands rise to +0.55m)
        trails.push(TrailSeg { ax: -42.0, az: 16.0, ay: -1.15, bx: -88.0, bz: 28.0, by: -1.15, hw: 14.0, kind: TrailKind::WestCreekBank, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -62.0, az: 38.0, ay: 0.55, bx: -76.0, bz: 48.0, by: 0.70, hw: 7.5, kind: TrailKind::WestCreekBank, mountain_layer: 0 }); // South Reed Island (Sprite #5)
        trails.push(TrailSeg { ax: -88.0, az: 28.0, ay: 0.80, bx: -128.0, bz: 14.0, by: 2.20, hw: 9.5, kind: TrailKind::WestCreekBank, mountain_layer: 0 });
        // Multi-Level Ancient Root Citadel (x: -128..-164, spiral climb +2.2m -> +9.8m)
        trails.push(TrailSeg { ax: -128.0, az: 14.0, ay: 2.20, bx: -156.0, bz: 22.0, by: 5.80, hw: 8.5, kind: TrailKind::WestCreekBank, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -156.0, az: 22.0, ay: 5.80, bx: -148.0, bz: -8.0, by: 9.80, hw: 7.2, kind: TrailKind::WestCreekBank, mountain_layer: 0 });
        // Elevated 3D Root Bridge spanning over the lower canyon toward the Boulder Ridge (+9.8m -> +12.0m)
        platforms.push(SolidPlatform {
            x: -134.0,
            z: -16.0,
            top_y: 10.6,
            thickness: 0.75,
            rx: 15.0,
            rz: 2.6,
            yaw: -0.38,
            kind: PlatformKind::RootBridge,
            surface: SurfaceKind::WoodBark,
            unlock_id: 0,
        });
        // High Boulder Ridge (+12.0m -> +17.5m) + 60m U-Chute rolling back SE into Bramble Dam & Waterwheel!
        trails.push(TrailSeg { ax: -122.0, az: -22.0, ay: 11.20, bx: -168.0, bz: -44.0, by: 17.50, hw: 7.5, kind: TrailKind::WestBoulderChute, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -168.0, az: -44.0, ay: 17.50, bx: -122.0, bz: -4.0, by: 2.80, hw: 5.6, kind: TrailKind::WestBoulderChute, mountain_layer: 0 });
        // Shortcut valley connecting smashed Bramble Dam back toward Hub & NW!
        trails.push(TrailSeg { ax: -122.0, az: -4.0, ay: 2.80, bx: -54.0, bz: -8.0, by: 1.40, hw: 5.8, kind: TrailKind::MainPath, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -54.0, az: -8.0, ay: 1.40, bx: -14.0, bz: 0.0, by: 0.30, hw: 6.2, kind: TrailKind::MainPath, mountain_layer: 0 });
        // Creek Source Shrine Terrace (+14.5m, reached via rising Waterwheel Floating Dock or upper cliff path)
        trails.push(TrailSeg { ax: -168.0, az: -44.0, ay: 17.00, bx: -214.0, bz: -42.0, by: 14.50, hw: 8.5, kind: TrailKind::WestCreekBank, mountain_layer: 0 });
        // Waterwheel Rising Moss Floating Dock (unlock_id = 3)
        platforms.push(SolidPlatform {
            x: -116.0,
            z: 8.0,
            top_y: 4.2,
            thickness: 0.55,
            rx: 4.5,
            rz: 3.4,
            yaw: 0.2,
            kind: PlatformKind::FloatingDock,
            surface: SurfaceKind::VelvetMoss,
            unlock_id: 3,
        });

        let west_raft_starts = [(-50.0, 22.0), (-76.0, 24.0)];
        let west_root_hollow = (-156.0, 20.0);
        let west_boulder_start = (-164.0, -40.0);
        let west_wedge_pos = (-148.0, -26.0);
        let west_bramble_pos = (-126.0, -7.0);
        let west_boulder_target = (-118.0, 2.0);
        let west_waterwheel_pos = (-112.0, 8.0);
        let west_wheel_debris_pos = (-115.5, 5.2);
        let west_sluice_pos = (-122.0, 12.0);
        // West #5★ 24s Timed 8-Ring Dewdrop Dash arcing from +10.6m Root Bridge down canyon bank to creek cave!
        let west_ring_start = (-134.0, 11.4, -16.0);
        let west_rings = [
            (-125.0, 11.7, -19.5),
            (-130.0, 6.2, -11.0),
            (-124.0, 4.0, -5.0),
            (-118.0, 3.6, 2.0),
            (-116.0, 3.2, 12.0),
            (-107.0, 2.6, 19.0),
            (-98.0, 2.1, 24.0),
            (-89.0, 1.8, 28.0),
        ];
        let west_lantern_pos = (-214.0, 14.50, -42.0);
        // West ridge patrolling Mossy Shell-Beetle
        beetles.push(BeetleSpec { home_x: -140.0, home_z: -28.0, patrol_dx: 5.5, patrol_dz: 3.2, arena_id: 2 });

        // =====================================================================
        // 4. NORTHWEST WING: "银芒古迹群山" (X ∈ [-190..-18], Z ∈ [-235..-42], +2m -> +22m)
        //    Pang-Town Constrained Flat-Meadow Winding Trail + 4 Distinct NW Mechanics:
        //    #6 Sunken Bowl Billiard Double-Chime -> Shatters Cracked Stone Cage (#37)
        //    #7 Winding Silvergrass Trail Hide-and-Seek Chase (3 tags)
        //    #8 North Sluice Stone Plug -> Fills Dry Dew Basin + Red Mushroom lobs Burr-Bud (#33)
        //    #9 Hilltop 5-Tone Pentatonic Mossy Chime Pads memory sequence
        // =====================================================================
        // Constrained single winding trail across flat open silvergrass meadow (hw tightened to 4.8..5.6m!)
        trails.push(TrailSeg { ax: -14.0, az: -8.0, ay: 0.40, bx: -46.0, bz: -52.0, by: 3.20, hw: 5.2, kind: TrailKind::NwSilvergrass, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -46.0, az: -52.0, ay: 3.20, bx: -88.0, bz: -86.0, by: 6.50, hw: 5.4, kind: TrailKind::NwSilvergrass, mountain_layer: 0 });
        // Stage 2: Sunken Bowl Ruins Billiard Arena (+6.5m -> +13.5m, centered at (-124, -140))
        trails.push(TrailSeg { ax: -88.0, az: -86.0, ay: 6.50, bx: -118.0, bz: -138.0, by: 13.00, hw: 5.6, kind: TrailKind::NwSilvergrass, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -118.0, az: -138.0, ay: 13.00, bx: -136.0, bz: -144.0, by: 13.20, hw: 16.5, kind: TrailKind::NwBowlArena, mountain_layer: 0 });
        // Stage 3: Upper High Arch, Dry Dew Basin, Aqueduct Sluice & Hilltop Pentatonic Ring (+13.2m -> +22.6m)
        trails.push(TrailSeg { ax: -118.0, az: -152.0, ay: 13.20, bx: -112.0, bz: -196.0, by: 21.80, hw: 5.4, kind: TrailKind::NwSilvergrass, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -112.0, az: -196.0, ay: 21.80, bx: -90.0, bz: -194.0, by: 22.40, hw: 6.2, kind: TrailKind::NwSilvergrass, mountain_layer: 0 });
        trails.push(TrailSeg { ax: -112.0, az: -196.0, ay: 21.80, bx: -98.0, bz: -208.0, by: 22.30, hw: 7.5, kind: TrailKind::NwSilvergrass, mountain_layer: 0 });

        let nw_cracked_wall_pos = (-86.0, -88.0);
        let nw_cage_pos = (-138.0, -142.0);
        let nw_chime_pos = [(-112.0, -126.0), (-124.0, -152.0)];
        let nw_dry_basin_pos = (-114.0, -196.0);
        let nw_sluice_pos = (-116.0, -205.0);
        let nw_chase_waypoints = [(-56.0, -60.0), (-72.0, -73.0), (-84.0, -84.0), (-96.0, -104.0)];
        let nw_music_center = (-98.0, -208.0);
        let nw_music_pads = std::array::from_fn(|i| {
            let a = i as f32 * (TAU / 5.0) - 0.3;
            (nw_music_center.0 + a.cos() * 4.4, nw_music_center.1 + a.sin() * 4.4)
        });
        let nw_lantern_pos = (-112.0, 22.00, -210.0);

        // NW Stage 1 & Stage 2 patrolling Mossy Shell-Beetles (non-damaging living billiard shells!)
        beetles.push(BeetleSpec { home_x: -74.0, home_z: -74.0, patrol_dx: 3.8, patrol_dz: -3.2, arena_id: 0 });
        beetles.push(BeetleSpec { home_x: -116.0, home_z: -138.0, patrol_dx: 6.5, patrol_dz: 2.0, arena_id: 1 });
        beetles.push(BeetleSpec { home_x: -126.0, home_z: -134.0, patrol_dx: -4.0, patrol_dz: 5.5, arena_id: 1 });

        // Strictly 1 NW Floaty Burr-Bud #1 (carries Sprite #8; zero idle props!) + 1 red bounce mushroom for gully lob!
        burr_buds.push(BurrBudSpec { x: -94.0, z: -194.0, is_nw_puzzle: true });
        mushrooms.push(MushroomSpec { x: -103.5, y: 22.10, z: -195.0, frost: false, launch_vy: 10.6, layer: 0 });

        // Pang-Town dense boundary shrubs (#55) & low ruin walls (#54) lining flat silvergrass meadow winding path!
        let mut meadow_border_hedges: Vec<(f32, f32, f32)> = Vec::new();
        for &(ax, az, bx, bz, hw) in &[
            (-14.0_f32, -8.0_f32, -46.0_f32, -52.0_f32, 5.6_f32),
            (-46.0, -52.0, -88.0, -86.0, 5.8),
            (-88.0, -86.0, -118.0, -138.0, 6.0),
        ] {
            let dx = bx - ax;
            let dz = bz - az;
            let len = dx.hypot(dz).max(1.0);
            let nx = -dz / len;
            let nz = dx / len;
            let steps = (len / 7.5).round().max(3.0) as usize;
            for k in 1..steps {
                let u = k as f32 / steps as f32;
                let cx = ax + dx * u;
                let cz = az + dz * u;
                meadow_border_hedges.push((cx + nx * (hw + 1.2), cz + nz * (hw + 1.2), 1.35));
                meadow_border_hedges.push((cx - nx * (hw + 1.2), cz - nz * (hw + 1.2), 1.35));
            }
        }
        let north_waterfall_cleft = (13.5, 7.40, -51.5);

        // =====================================================================
        // 5. WATER BODIES (Sanctuary Pool, West Creek, North Upper Spring Pool)
        // =====================================================================
        let water_bodies = vec![
            WaterBodySpec { tier: 1, level: 0.08, ax: sanctuary_pool.0, az: sanctuary_pool.1, bx: 0.0, bz: 0.0, radius: 4.8, is_circle: true },
            WaterBodySpec { tier: 2, level: -0.35, ax: -42.0, az: 16.0, bx: -90.0, bz: 28.0, radius: 11.0, is_circle: false },
            WaterBodySpec { tier: 3, level: 1.85, ax: -114.0, az: 5.0, bx: -124.0, bz: 12.0, radius: 8.5, is_circle: false },
            WaterBodySpec { tier: 4, level: 15.10, ax: upper_spring_pool.0, az: upper_spring_pool.1, bx: 0.0, bz: 0.0, radius: 5.4, is_circle: true },
        ];

        // =====================================================================
        // 6. ALL 15 WATER ELEMENTAL SPRITES (12 MAINLINE + 3 GOLD-CROWN HIDDEN) & 5 STONE LANTERNS
        //    Exact 1-to-1 match with Chapter 1 LDD (§04 15 Distinct Gameplay Archetypes)!
        // =====================================================================
        let sprites = [
            // #1 Hub Teaching (Burr-Bud #0 pushed into Sanctuary Pool)
            WaterSpriteSpec { id: 0, x: 4.2, y_hint: 0.35, z: -3.2, bonus_crown: false, condition: SpriteCondition::InsideHubBud, wing: SpriteWing::Hub },
            // #2 West 1/3 (Dual alternating vine-raft relay to South Reed Island)
            WaterSpriteSpec { id: 1, x: -72.0, y_hint: 0.68, z: 45.0, bonus_crown: false, condition: SpriteCondition::WestRaftIsland, wing: SpriteWing::West },
            // #3 West 2/3 (60m rolling boulder smashes Bramble Vine Barrier #36)
            WaterSpriteSpec { id: 2, x: -120.0, y_hint: 2.80, z: -4.5, bonus_crown: false, condition: SpriteCondition::BehindWestBramble, wing: SpriteWing::West },
            // #4 West 3/3 (Dual-gate waterwheel raises Floating Moss Dock to canopy alcove)
            WaterSpriteSpec { id: 3, x: -116.0, y_hint: 4.35, z: 8.0, bonus_crown: false, condition: SpriteCondition::WestWaterwheelLift, wing: SpriteWing::West },
            // #5★ West Hidden Gold Crown (24s timed dash through 8 floating dewdrop rings #52)
            WaterSpriteSpec { id: 4, x: west_rings[7].0, y_hint: west_rings[7].1, z: west_rings[7].2, bonus_crown: true, condition: SpriteCondition::WestTimedRings, wing: SpriteWing::West },
            // #6 NW 1/4 (Sunken Bowl billiard shell -> double chimes -> shatters Cracked Stone Cage #37)
            WaterSpriteSpec { id: 5, x: nw_cage_pos.0, y_hint: 13.20, z: nw_cage_pos.1, bonus_crown: false, condition: SpriteCondition::InsideNwCage, wing: SpriteWing::Nw },
            // #7 NW 2/4 (Winding silvergrass trail hide-and-seek chase, tag 3 times)
            WaterSpriteSpec { id: 6, x: nw_chase_waypoints[0].0, y_hint: 4.50, z: nw_chase_waypoints[0].1, bonus_crown: false, condition: SpriteCondition::NwChaseSpirit, wing: SpriteWing::Nw },
            // #8 NW 3/4 (North sluice plug fills Dry Dew Basin + red mushroom lobs Burr-Bud #1)
            WaterSpriteSpec { id: 7, x: nw_dry_basin_pos.0, y_hint: 21.85, z: nw_dry_basin_pos.1, bonus_crown: false, condition: SpriteCondition::InsideNwBudBasin, wing: SpriteWing::Nw },
            // #9 NW 4/4 (Hilltop 5-tone pentatonic mossy chime pads memory sequence)
            WaterSpriteSpec { id: 8, x: nw_music_center.0, y_hint: 22.35, z: nw_music_center.1, bonus_crown: false, condition: SpriteCondition::NwMusicalPads, wing: SpriteWing::Nw },
            // #10 East 1/4 (L04-L08 red mushrooms + fragile mossy cliff pillars pure platforming course)
            WaterSpriteSpec { id: 9, x: sprite1_pos.0, y_hint: sprite1_pos.1, z: sprite1_pos.2, bonus_crown: false, condition: SpriteCondition::EastPlatformCourse, wing: SpriteWing::East },
            // #11 East 2/4 (L17-L18 triple Airy Spore-Bouncer mid-air chasm relay -> Mid-Mountain Camp)
            WaterSpriteSpec { id: 10, x: sprite2_pos.0, y_hint: sprite2_pos.1, z: sprite2_pos.2, bonus_crown: false, condition: SpriteCondition::EastSporeChain, wing: SpriteWing::East },
            // #12★ East Hidden Gold Crown (Under Layer 12 Saddle Timber Bridge alcove)
            WaterSpriteSpec { id: 11, x: bonus12_pos.0, y_hint: bonus12_pos.1, z: bonus12_pos.2, bonus_crown: true, condition: SpriteCondition::EastUnderBridgeCave, wing: SpriteWing::East },
            // #13 East 3/4 (L24-L25 Glaze-Ice downhill slalom through 6 pine-branch icicle gates + frost mushroom)
            WaterSpriteSpec { id: 12, x: sprite3_pos.0, y_hint: sprite3_pos.1, z: sprite3_pos.2, bonus_crown: false, condition: SpriteCondition::EastIceSlalom, wing: SpriteWing::East },
            // #14 East 4/4 (L29-L36 periodic snow-gust shelter sprint to twin full-snow pine summit)
            WaterSpriteSpec { id: 13, x: sprite4_pos.0, y_hint: sprite4_pos.1, z: sprite4_pos.2, bonus_crown: false, condition: SpriteCondition::EastWindSummit, wing: SpriteWing::East },
            // #15★ North Hidden Gold Crown (Behind side waterfall cleft — requires Form::Water upstream dive)
            WaterSpriteSpec { id: 14, x: north_waterfall_cleft.0, y_hint: north_waterfall_cleft.1, z: north_waterfall_cleft.2, bonus_crown: true, condition: SpriteCondition::NorthWaterfallDive, wing: SpriteWing::North },
        ];

        let lanterns = [
            LanternSpec { id: 0, x: -6.8, y: 0.25, z: 2.5, is_hub_anchor: true },
            LanternSpec { id: 1, x: mid_lantern_pos.0, y: mid_lantern_pos.1, z: mid_lantern_pos.2, is_hub_anchor: false },
            LanternSpec { id: 2, x: summit_lantern_pos.0, y: summit_lantern_pos.1, z: summit_lantern_pos.2, is_hub_anchor: false },
            LanternSpec { id: 3, x: west_lantern_pos.0, y: west_lantern_pos.1, z: west_lantern_pos.2, is_hub_anchor: false },
            LanternSpec { id: 4, x: nw_lantern_pos.0, y: nw_lantern_pos.1, z: nw_lantern_pos.2, is_hub_anchor: false },
        ];

        // Build 32m spatial acceleration buckets for trails (48m margin covers full screen PATH_CHUNK_MARGIN cleanly!)
        let mut trail_buckets = vec![Vec::new(); BUCKET_W * BUCKET_H];
        let margin = 48.0_f32;
        for (idx, seg) in trails.iter().enumerate() {
            let min_x = seg.ax.min(seg.bx) - seg.hw - margin;
            let max_x = seg.ax.max(seg.bx) + seg.hw + margin;
            let min_z = seg.az.min(seg.bz) - seg.hw - margin;
            let max_z = seg.az.max(seg.bz) + seg.hw + margin;
            let bx0 = (min_x / BUCKET_SIZE).floor() as i32;
            let bx1 = (max_x / BUCKET_SIZE).floor() as i32;
            let bz0 = (min_z / BUCKET_SIZE).floor() as i32;
            let bz1 = (max_z / BUCKET_SIZE).floor() as i32;
            for bz in bz0.max(BUCKET_MIN_Z)..=bz1.min(BUCKET_MAX_Z) {
                for bx in bx0.max(BUCKET_MIN_X)..=bx1.min(BUCKET_MAX_X) {
                    trail_buckets[bucket_idx(bx, bz)].push(idx);
                }
            }
        }

        Self {
            trails,
            platforms,
            mushrooms,
            spores,
            beetles,
            burr_buds,
            sprites,
            lanterns,
            water_bodies,
            mountain_layers,
            mountain_total_length_m: mountain_total_len,
            mountain_summit_y,
            hub_center,
            sanctuary_pool,
            north_gate,
            upper_spring_pool,
            waterfall_plunge,
            west_raft_starts,
            west_root_hollow,
            west_boulder_start,
            west_boulder_target,
            west_wedge_pos,
            west_bramble_pos,
            west_waterwheel_pos,
            west_wheel_debris_pos,
            west_sluice_pos,
            west_ring_start,
            west_rings,
            nw_cracked_wall_pos,
            nw_cage_pos,
            nw_chime_pos,
            nw_dry_basin_pos,
            nw_sluice_pos,
            nw_chase_waypoints,
            nw_music_center,
            nw_music_pads,
            east_shortcut_logs: [shortcut_log1, shortcut_log2],
            east_fragile_pillars,
            east_slalom_start,
            east_slalom_gates,
            east_wind_shelters,
            north_waterfall_cleft,
            meadow_border_hedges,
            trail_buckets,
        }
    }

    /// Fast O(1)-bucket corridor evaluation returning `(clearance, blended_elev, dominant_kind)`.
    #[inline]
    pub fn sample_trails(&self, x: f32, z: f32) -> (f32, f32, TrailKind) {
        let bx = (x / BUCKET_SIZE).floor() as i32;
        let bz = (z / BUCKET_SIZE).floor() as i32;
        let bucket = &self.trail_buckets[bucket_idx(bx, bz)];
        if bucket.is_empty() {
            // Smooth alpine outer backdrop hill rising outside playable paths (far distance > 40m for path culling!)
            let radial = (x * 0.0042).hypot(z * 0.0045);
            let east_massif = smooth(18.0, 240.0, x) * (1.0 - smooth(70.0, 150.0, z.abs())) * 108.0;
            return (999.0, (2.5 + east_massif + radial * 18.0).min(120.0), TrailKind::MainPath);
        }
        let mut min_d = f32::INFINITY;
        let mut best_kind = TrailKind::MainPath;
        let mut w_sum = 0.0_f32;
        let mut h_sum = 0.0_f32;
        for &idx in bucket {
            let seg = self.trails[idx];
            let (d, elev, _) = seg.eval(x, z);
            if d < min_d {
                min_d = d;
                best_kind = seg.kind;
            }
            // Crisp exponential blending so adjacent mountain switchbacks never smear together!
            let w = (-(d.max(-1.2) + 1.2) * 1.45).exp();
            if w > 0.0002 {
                w_sum += w;
                h_sum += w * elev;
            }
        }
        let base_h = if w_sum > 0.0001 { h_sum / w_sum } else { 1.0 };
        (min_d, base_h, best_kind)
    }

    /// Analytical elevation at any `(x, z)` in the 560m × 520m valley.
    pub fn elevation(&self, x: f32, z: f32) -> f32 {
        let (clear, base_h, kind) = self.sample_trails(x, z);
        let rough = 0.05 * (0.31 * x + 0.27 * z).sin() + 0.035 * (0.53 * z - 0.24 * x).cos();
        let wall_noise = 0.55 * (x * 0.14 + z * 0.17).sin() + 0.38 * (x * 0.29 - z * 0.23).cos();

        // Solid conical East Snow Mountain massif beneath the 36 carved switchbacks so the
        // mountain stands as a grand, unmistakable +116m snow-capped peak from every vantage point!
        let mr = (x - 150.0).hypot(z);
        let cone_u = (1.0 - smooth(6.0, 126.0, mr)).clamp(0.0, 1.0);
        let ridge_flute = 1.0 + 0.06 * ((z.atan2(x - 150.0)) * 5.0 + mr * 0.04).sin();
        let cone_h = cone_u * 116.5 * ridge_flute;

        let wall_h = match kind {
            TrailKind::HubPlaza | TrailKind::NwBowlArena => 2.6,
            TrailKind::MountainSnowTrail | TrailKind::MountainIceRamp => 4.8,
            _ => 3.8,
        };
        let off_trail = smooth(-0.15, 3.8, clear);
        let mut h = if mr < 126.0 {
            // Smoothly carve the 36 winding trails directly into the solid conical alpine massif!
            let trail_cut = base_h + rough;
            trail_cut * (1.0 - off_trail) + (cone_h + wall_noise * 1.4).max(trail_cut - 2.0) * off_trail
        } else {
            base_h + rough + off_trail * (wall_h + wall_noise)
        };

        // Flatten Central Sanctuary Hub gently around (0, 0) & carve shallow Sanctuary Pool at (0, -4.5)
        let pool_d = self.water_bodies[0].sdf(x, z);
        let pool_carve = 1.0 - smooth(-0.6, 0.55, pool_d);
        h = h * (1.0 - pool_carve) + (0.08 - 0.34) * pool_carve;

        // Carve West Creek main channel (-1.15m bed under -0.35m water)
        let creek_d = self.water_bodies[1].sdf(x, z);
        let island_d = (x + 69.0).hypot(z - 43.0) - 8.0;
        if island_d > 0.0 {
            let creek_carve = (1.0 - smooth(-0.8, 0.9, creek_d)) * smooth(0.0, 2.5, island_d);
            h = h * (1.0 - creek_carve) + (-1.15 + 0.05 * rough) * creek_carve;
        }

        // Carve West Waterwheel Plunge Basin
        let wheel_d = self.water_bodies[2].sdf(x, z);
        let wheel_carve = 1.0 - smooth(-0.7, 0.8, wheel_d);
        h = h * (1.0 - wheel_carve) + (1.85 - 0.65) * wheel_carve;

        // Carve North Upper Spring Pool at (0, -56)
        let up_d = self.water_bodies[3].sdf(x, z);
        let up_carve = 1.0 - smooth(-0.6, 0.4, up_d);
        h = h * (1.0 - up_carve) + (15.10 - 0.72) * up_carve;

        // Carve gentle dish rim inside NW Bowl Ruins Arena (-124, -140) for billiard ricochets!
        let bowl_r = (x + 124.0).hypot(z + 140.0);
        if bowl_r < 19.0 {
            let dish = smooth(9.5, 16.5, bowl_r) * 2.1;
            h += dish;
        }

        h
    }

    /// Returns `(surface_y, SurfaceKind)` supporting a body whose sole is at `foot_y`,
    /// combining terrain heightfield + shallow water wading floor + active 3D `SolidPlatform` decks!
    pub fn support_below(&self, x: f32, z: f32, foot_y: f32, unlocked_mask: u8) -> (f32, SurfaceKind) {
        let mut best_y = self.elevation(x, z);
        let mut best_surf = self.terrain_surface_kind(x, best_y, z);

        // Shallow water wading floor so Hero can splash across creeks & Sanctuary Pool without sinking forever
        for wb in &self.water_bodies {
            if wb.sdf(x, z) < 0.05 {
                let wade = wb.level - 0.22;
                if wade > best_y {
                    best_y = wade;
                }
            }
        }

        // Check all 3D SolidPlatforms (bridges, floating pillars, ice ramps, root bridges)
        for p in &self.platforms {
            if p.unlock_id != 0 && (unlocked_mask & (1 << p.unlock_id)) == 0 {
                continue;
            }
            if p.contains_xz(x, z, 0.16) && p.top_y <= foot_y + 0.62 && p.top_y > best_y {
                best_y = p.top_y;
                best_surf = p.surface;
            }
        }
        (best_y, best_surf)
    }

    /// Unified WPE surface material classification for terrain at `(x, y, z)`.
    pub fn terrain_surface_kind(&self, x: f32, y: f32, z: f32) -> SurfaceKind {
        let (_, _, kind) = self.sample_trails(x, z);
        if kind == TrailKind::MountainIceRamp || y >= BIOME_ICE_START_Y && ((x * 0.22 + z * 0.19).sin() > 0.25) {
            return SurfaceKind::GlazeIce;
        }
        if y >= BIOME_SNOW_START_Y || kind == TrailKind::MountainSnowTrail {
            return SurfaceKind::PackedSnow;
        }
        match kind {
            TrailKind::NorthFinale | TrailKind::NwBowlArena | TrailKind::MountainSteps => SurfaceKind::Stone,
            TrailKind::WestCreekBank => SurfaceKind::VelvetMoss,
            _ if y >= BIOME_MIST_FOREST_MAX_Y => SurfaceKind::Stone,
            _ => SurfaceKind::MeadowSoil,
        }
    }

    /// Signed distance outside the union of ALL designed playable paths, active 3D platforms,
    /// water bodies, and interactive puzzle pockets (`<= 0.0` strictly inside playable envelope).
    /// Used by Hero's corridor air-wall containment so players can NEVER wander off-route!
    pub fn playable_corridor_clearance(&self, x: f32, z: f32, unlocked_mask: u8) -> f32 {
        let (mut min_d, _, _) = self.sample_trails(x, z);

        for wb in &self.water_bodies {
            min_d = min_d.min(wb.sdf(x, z) - 0.85);
        }
        for p in &self.platforms {
            if p.unlock_id != 0 && (unlocked_mask & (1 << p.unlock_id)) == 0 {
                continue;
            }
            let dx = x - p.x;
            let dz = z - p.z;
            let (sy, cy) = (-p.yaw).sin_cos();
            let lx = dx * cy - dz * sy;
            let lz = dx * sy + dz * cy;
            let qx = lx.abs() - p.rx;
            let qz = lz.abs() - p.rz;
            let pd = qx.max(0.0).hypot(qz.max(0.0)) + qx.max(qz).min(0.0);
            min_d = min_d.min(pd - 0.85);
        }

        // Key designed puzzle pockets & interactive nodes so every puzzle stays comfortably reachable!
        let mut pocket = |px: f32, pz: f32, r: f32| {
            let d = (x - px).hypot(z - pz) - r;
            if d < min_d {
                min_d = d;
            }
        };
        pocket(self.north_waterfall_cleft.0, self.north_waterfall_cleft.2, 5.5);
        pocket(self.west_root_hollow.0, self.west_root_hollow.1, 4.5);
        pocket(self.west_boulder_start.0, self.west_boulder_start.1, 4.5);
        pocket(self.west_wedge_pos.0, self.west_wedge_pos.1, 4.5);
        pocket(self.west_wheel_debris_pos.0, self.west_wheel_debris_pos.1, 4.5);
        pocket(self.west_sluice_pos.0, self.west_sluice_pos.1, 4.5);
        pocket(self.west_ring_start.0, self.west_ring_start.2, 4.2);
        for &(rx, _, rz) in &self.west_rings {
            pocket(rx, rz, 4.2);
        }
        pocket(self.nw_sluice_pos.0, self.nw_sluice_pos.1, 4.8);
        pocket(self.nw_dry_basin_pos.0, self.nw_dry_basin_pos.1, 4.8);
        pocket(self.nw_cage_pos.0, self.nw_cage_pos.1, 4.5);
        pocket(self.nw_music_center.0, self.nw_music_center.1, 7.6);
        for &(fx, _, fz) in &self.east_fragile_pillars {
            pocket(fx, fz, 3.8);
        }
        pocket(self.east_slalom_start.0, self.east_slalom_start.2, 4.5);
        for &(gx, _, gz, _) in &self.east_slalom_gates {
            pocket(gx, gz, 4.5);
        }
        for sp in &self.sprites {
            pocket(sp.x, sp.z, 4.0);
        }
        for l in &self.lanterns {
            pocket(l.x, l.z, 3.8);
        }
        for m in &self.mushrooms {
            pocket(m.x, m.z, 3.6);
        }
        min_d
    }

    /// Distance to any designed playable route (including unlockable shortcuts/docks),
    /// used by path-focused terrain culling so ONLY path-visible areas + full screen margins are rendered!
    pub fn route_render_clearance(&self, x: f32, z: f32) -> f32 {
        self.playable_corridor_clearance(x, z, 0xFF)
    }

    /// True if any part of the `chunk_size × chunk_size` chunk starting at `(x0, z0)` lies within
    /// `margin` metres of a designed playable path (guarantees zero unrendered dead corners in any screen
    /// while skipping far-off non-designed map regions to save runtime memory and draw calls!).
    pub fn chunk_near_designed_path(&self, x0: f32, z0: f32, chunk_size: f32, margin: f32) -> bool {
        for j in 0..=4 {
            let z = z0 + (j as f32 / 4.0) * chunk_size;
            for i in 0..=4 {
                let x = x0 + (i as f32 / 4.0) * chunk_size;
                if self.route_render_clearance(x, z) <= margin {
                    return true;
                }
            }
        }
        false
    }

    /// Distance to nearest water surface rim if inside any water body.
    pub fn water_at(&self, x: f32, z: f32) -> Option<(u8, f32, f32)> {
        for wb in &self.water_bodies {
            let d = wb.sdf(x, z);
            if d < 0.12 {
                // Exclude West Creek mid-stream reed island from creek water
                if wb.tier == 2 && (x + 69.0).hypot(z - 43.0) < 8.5 {
                    continue;
                }
                return Some((wb.tier, wb.level, (-d).max(0.01)));
            }
        }
        None
    }

    /// Helper: exact horizontal + vertical distance summary of the 36-layer mountain.
    #[allow(dead_code)]
    pub fn estimate_nonstop_climb_secs(&self) -> f32 {
        // Real average ascent speed across winding trails, vertical steps, mushroom bounce cycles,
        // pillar alignments, spore stomps, and snow/ice slip damping (~2.25 m/s effective path speed).
        let base_walk = self.mountain_total_length_m / 3.95;
        let climb_penalty = self.mountain_summit_y * 0.85;
        let feature_overhead = self.mushrooms.iter().filter(|m| m.layer > 0).count() as f32 * 4.5
            + self.spores.len() as f32 * 6.5
            + self.mountain_layers.iter().filter(|l| l.has_snow_or_ice).count() as f32 * 14.0;
        base_walk + climb_penalty + feature_overhead
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn east_snow_mountain_meets_36_layer_110m_10min_volume_budget() {
        let ws = world_spec();
        assert!(
            ws.mountain_layers.len() >= 36,
            "East snow mountain must have at least 36 layers, got {}",
            ws.mountain_layers.len()
        );
        assert!(
            ws.mountain_summit_y >= 110.0,
            "East snow mountain summit must reach >= 110m, got {:.2}m",
            ws.mountain_summit_y
        );
        assert!(
            ws.mountain_total_length_m >= 1200.0,
            "East snow mountain unfolded trail length must exceed 1,200m, got {:.1}m",
            ws.mountain_total_length_m
        );
        let climb_secs = ws.estimate_nonstop_climb_secs();
        assert!(
            climb_secs >= 580.0,
            "Estimated nonstop climb duration should be >= ~10 minutes (580s+), got {:.1}s",
            climb_secs
        );
        // Verify all 4 altitude biomes + snow & glaze ice zones exist along the climb!
        let snow_layers = ws.mountain_layers.iter().filter(|l| l.has_snow_or_ice).count();
        let mush_cliffs = ws.mountain_layers.iter().filter(|l| l.requires_mushroom).count();
        let spore_chasms = ws.mountain_layers.iter().filter(|l| l.requires_spore_chain).count();
        assert!(snow_layers >= 8, "Expected >= 8 snow/ice summit layers, got {snow_layers}");
        assert!(mush_cliffs >= 8, "Expected >= 8 mushroom-gated cliffs/pillars, got {mush_cliffs}");
        assert!(spore_chasms >= 2, "Expected >= 2 mid-air spore-bouncer chasms, got {spore_chasms}");
        assert_eq!(ws.sprites.len(), SPRITE_TOTAL);
        assert_eq!(ws.lanterns.len(), LANTERN_COUNT);
    }
}
