//! Elements World Physics Engine (WPE) — Single source of truth for:
//! 1. Physical materials (density, concentration/viscosity, gravity scale, restitution, friction,
//!    air drag, water buoyancy, and Zelda-style elemental chemistry flags);
//! 2. Collision layers & response rules;
//! 3. Complete 28-asset Tripo GLB physics registry + grounding anchor profiles;
//! 4. Automatic static layout grounding & solid-solid depenetration (auto-detect & auto-fix
//!    floating tree roots, floating props, and interpenetration/clipping);
//! 5. Unified runtime solid collider table & circle depenetration for Hero and dynamic bodies;
//! 6. Two-phase elastic Bounce-Cap Mushroom simulation (`ElasticPadState`);
//! 7. Floaty, bouncy, persistent dynamic world bodies (`WpeBody`) that settle on the map and
//!    never vanish into thin air.
//!
//! Full agent-readable specification: `docs/WPE.md`.

use super::{
    encounters::{CHIME_POS, FISSURE_POS, SUNBEAM_STONES, VINE_POS},
    scene::{
        b4_cove_sdf, corridor_clearance, scene, standing_stone_pos, terrain, water_level_at, water_tier_at,
        z3_creek_sdf, z4_river_sdf, Rng, B4_WATER_LEVEL, HIDDEN_SPIRAL_POS, LAMP_BASE, POST, POST_BASE,
        RELIEF_ALCOVE_POS, RESONANCE_PILLAR_POS, RING_ANGLE_OFFSET, RING_CENTER, RING_RADIUS, ROOT_HOLLOW_POS,
        SW_COVE_CENTER, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, WATER_LEVEL, WHEEL_PLUNGE, WORLD_MAX_X,
        WORLD_MAX_Z, WORLD_MIN_X, WORLD_MIN_Z, Z4_WATER_LEVEL,
    },
};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

// ============================================================================
// 1. World Constants & Tolerances (aligned with docs/WPE.md)
// ============================================================================

pub const GRAVITY: f32 = 19.0;
pub const AIR_DENSITY: f32 = 1.225;
pub const WATER_DENSITY: f32 = 1000.0;
pub const MAX_FLOAT_GAP_M: f32 = 0.06;
pub const MAX_SOLID_CLIP_M: f32 = 0.05;
pub const SLOPE_EMBED_MARGIN_M: f32 = 0.06;
pub const SETTLE_SPEED_MPS: f32 = 0.14;
pub const SETTLE_HOLD_SECS: f32 = 0.25;

// Bounce-Cap Mushroom shared visual & physical geometry (zero cap clipping!)
pub const MUSHROOM_BASE_SCALE_XZ: f32 = 1.02;
pub const MUSHROOM_BASE_SCALE_Y: f32 = 0.62;
pub const MUSHROOM_EMBED_M: f32 = 0.04;
pub const MUSHROOM_LOCAL_CAP_Y: f32 = 1.038;
pub const MUSHROOM_COMPRESS_SECS: f32 = 0.085;
pub const MUSHROOM_REBOUND_SECS: f32 = 0.95;
pub const MUSHROOM_LAUNCH_VY: f32 = 9.4;

// ============================================================================
// 2. Physical Materials & Elemental Chemistry Matrix
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WpeMaterialId {
    Stone,
    WoodBark,
    MeadowSoil,
    VelvetMoss,
    SoftFoliage,
    BounceMushroom,
    FloralBud,
    SporePuff,
    ChitinShell,
    MossCritter,
    SpringWater,
    OriginInk,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct WpeMaterial {
    pub id: WpeMaterialId,
    /// Bulk density in kg/m³ (`< WATER_DENSITY` floats on spring water).
    pub density: f32,
    /// Substance concentration / viscosity factor (`0.0` airy gas -> `1.0` rigid solid).
    pub concentration: f32,
    /// Effective gravity multiplier (low for light airy floral buds / spore puffs).
    pub gravity_scale: f32,
    /// Coefficient of restitution / bounciness (`> 1.0` for active elastic bouncers).
    pub restitution: f32,
    /// Ground sliding/rolling friction damping rate (`1/s`).
    pub friction: f32,
    /// Aerodynamic linear drag rate (`1/s`).
    pub air_drag: f32,
    /// Elemental chemistry flags (BotW Chemistry Engine style).
    pub flammable: bool,
    pub absorbs_water: bool,
    pub conducts_resonance: bool,
    pub wind_susceptible: bool,
    pub trampleable: bool,
}

impl WpeMaterial {
    pub const fn floats_on_water(&self) -> bool {
        self.density < WATER_DENSITY
    }
}

impl WpeMaterialId {
    pub const fn props(self) -> WpeMaterial {
        match self {
            Self::Stone => WpeMaterial {
                id: self,
                density: 2500.0,
                concentration: 1.00,
                gravity_scale: 1.00,
                restitution: 0.18,
                friction: 0.85,
                air_drag: 0.06,
                flammable: false,
                absorbs_water: false,
                conducts_resonance: true,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::WoodBark => WpeMaterial {
                id: self,
                density: 640.0,
                concentration: 0.90,
                gravity_scale: 1.00,
                restitution: 0.24,
                friction: 0.78,
                air_drag: 0.10,
                flammable: true,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::MeadowSoil => WpeMaterial {
                id: self,
                density: 1650.0,
                concentration: 0.85,
                gravity_scale: 1.00,
                restitution: 0.12,
                friction: 0.90,
                air_drag: 0.05,
                flammable: false,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::VelvetMoss => WpeMaterial {
                id: self,
                density: 320.0,
                concentration: 0.55,
                gravity_scale: 0.90,
                restitution: 0.30,
                friction: 0.92,
                air_drag: 0.18,
                flammable: true,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: false,
                trampleable: true,
            },
            Self::SoftFoliage => WpeMaterial {
                id: self,
                density: 140.0,
                concentration: 0.18,
                gravity_scale: 0.45,
                restitution: 0.22,
                friction: 0.35,
                air_drag: 0.95,
                flammable: true,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: true,
                trampleable: true,
            },
            Self::BounceMushroom => WpeMaterial {
                id: self,
                density: 280.0,
                concentration: 0.42,
                gravity_scale: 1.00,
                restitution: 1.32,
                friction: 0.55,
                air_drag: 0.15,
                flammable: false,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::FloralBud => WpeMaterial {
                id: self,
                density: 165.0,
                concentration: 0.22,
                gravity_scale: 0.32,
                restitution: 0.74,
                friction: 1.85,
                air_drag: 0.82,
                flammable: true,
                absorbs_water: false,
                conducts_resonance: false,
                wind_susceptible: true,
                trampleable: false,
            },
            Self::SporePuff => WpeMaterial {
                id: self,
                density: 110.0,
                concentration: 0.15,
                gravity_scale: 0.24,
                restitution: 0.78,
                friction: 1.60,
                air_drag: 1.05,
                flammable: true,
                absorbs_water: false,
                conducts_resonance: false,
                wind_susceptible: true,
                trampleable: false,
            },
            Self::ChitinShell => WpeMaterial {
                id: self,
                density: 1350.0,
                concentration: 0.88,
                gravity_scale: 0.88,
                restitution: 0.46,
                friction: 2.60,
                air_drag: 0.18,
                flammable: false,
                absorbs_water: false,
                conducts_resonance: true,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::MossCritter => WpeMaterial {
                id: self,
                density: 920.0,
                concentration: 0.62,
                gravity_scale: 0.78,
                restitution: 0.52,
                friction: 2.35,
                air_drag: 0.28,
                flammable: false,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::SpringWater => WpeMaterial {
                id: self,
                density: WATER_DENSITY,
                concentration: 0.25,
                gravity_scale: 1.00,
                restitution: 0.08,
                friction: 0.22,
                air_drag: 0.00,
                flammable: false,
                absorbs_water: true,
                conducts_resonance: true,
                wind_susceptible: true,
                trampleable: false,
            },
            Self::OriginInk => WpeMaterial {
                id: self,
                density: 1080.0,
                concentration: 0.68,
                gravity_scale: 1.00,
                restitution: 0.28,
                friction: 0.80,
                air_drag: 0.12,
                flammable: false,
                absorbs_water: false,
                conducts_resonance: true,
                wind_susceptible: false,
                trampleable: false,
            },
        }
    }
}

/// Maps every visual material ID in `assets/scene/materials.json` to its authoritative WPE material.
#[allow(dead_code)]
pub fn material_for_visual_id(id: &str) -> Option<WpeMaterialId> {
    match id {
        "stone_slab_grey" | "stone_slab_warm" | "stone_slab_cool" | "emissive_lantern_amber" => {
            Some(WpeMaterialId::Stone)
        }
        "wood_bark_warm" | "wood_timber_warm" => Some(WpeMaterialId::WoodBark),
        "moss_velvet" | "cliff_turf_green" => Some(WpeMaterialId::VelvetMoss),
        "lily_pad_green" | "petal_blossom_pink" | "meadow_grass_velvet" => Some(WpeMaterialId::SoftFoliage),
        "terrain_meadow_shore" => Some(WpeMaterialId::MeadowSoil),
        "water_spring_turquoise" | "water_cascade_foam" | "actor_water_blue" => Some(WpeMaterialId::SpringWater),
        "actor_ink_black" => Some(WpeMaterialId::OriginInk),
        "actor_sprout_green" => Some(WpeMaterialId::MossCritter),
        _ => None,
    }
}

// ============================================================================
// 3. Collision Layers, Grounding Rules & 28-Prop Physics Registry
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionLayer {
    SolidStatic,
    WalkableDeck,
    ElasticBouncer,
    DynamicBody,
    SoftFoliage,
    #[allow(dead_code)]
    WaterSurface,
}

#[derive(Clone, Copy, Debug)]
pub enum GroundingRule {
    /// Sample center + 8 radial foot points at `radius * scale_xz`; never float above terrain.
    FootprintGrounded { radius: f32, embed: f32 },
    /// Asymmetric cliff-gripping tree whose trunk collar & upper roots sit at `collar_local_y`
    /// while front `+z` cliff roots drape down to `0.0`.
    CliffDrapedRoot {
        collar_radius: f32,
        collar_local_y: f32,
        front_root_y: f32,
        embed: f32,
    },
    /// Two-foot arch or grotto with open central passage (`±foot_x`, optional back wall `-back_z`).
    ArchTwoFoot {
        foot_x: f32,
        foot_z: f32,
        back_z: f32,
        embed: f32,
    },
    /// Floating surface prop anchored to `water_level_at(x, z) - draft`.
    WaterFloating { draft: f32 },
    /// Spanning structural prop anchored at its endpoints/supports (trough, seesaw, waterwheel).
    #[allow(dead_code)]
    BridgeSpan { embed: f32 },
    /// Simulated live at runtime via `WpeBody` or dynamic encounter logic.
    DynamicSimulated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropKind {
    Arch = 0,
    CairnLantern = 1,
    ShrineLantern = 2,
    HollowTrough = 3,
    VineRaft = 4,
    CliffTree = 5,
    MossyBoulder = 6,
    DewBasin = 7,
    Monolith = 8,
    Flagstone = 9,
    RiverPebble = 10,
    RollingBoulder = 11,
    CrackedSlab = 12,
    StoneChime = 13,
    GrottoArch = 14,
    GrassTuft = 15,
    Wildflower = 16,
    FernBush = 17,
    LilyPad = 18,
    Mushroom = 19,
    MossVines = 20,
    SoilTile = 21,
    EarthCliff = 22,
    WetFissure = 23,
    CanopyTree = 24,
    SeesawLog = 25,
    Waterwheel = 26,
    ResonantStone = 27,
}

pub const PROP_COUNT: usize = 28;

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct PropPhysicsSpec {
    pub kind: PropKind,
    pub catalog_id: &'static str,
    pub glb: &'static str,
    pub bounds_m: [f32; 3],
    pub material: WpeMaterialId,
    pub layer: CollisionLayer,
    pub grounding: GroundingRule,
    /// Horizontal blocking radius at scale `1.0` (`0.0` if non-solid or multi-collider arch).
    pub solid_radius: f32,
    /// Vertical blocking height at scale `1.0`.
    pub solid_height: f32,
}

pub const PROP_PHYSICS: [PropPhysicsSpec; PROP_COUNT] = [
    PropPhysicsSpec {
        kind: PropKind::Arch,
        catalog_id: "tripo_01_arch",
        glb: "01_dolmen_stone_arch.glb",
        bounds_m: [3.800, 2.819, 1.425],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::ArchTwoFoot { foot_x: 1.32, foot_z: 0.0, back_z: 0.0, embed: 0.12 },
        solid_radius: 0.0, // Handled by dual jamb colliders (`±POST`) + overhead lintel in sim.rs
        solid_height: 2.80,
    },
    PropPhysicsSpec {
        kind: PropKind::CairnLantern,
        catalog_id: "tripo_02_cairn",
        glb: "02_stone_lantern_cairn.glb",
        bounds_m: [0.899, 1.599, 0.892],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.42, embed: 0.08 },
        solid_radius: LAMP_BASE,
        solid_height: 1.60,
    },
    PropPhysicsSpec {
        kind: PropKind::ShrineLantern,
        catalog_id: "tripo_03_shrine",
        glb: "03_stone_lantern_shrine.glb",
        bounds_m: [0.609, 1.599, 0.611],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.30, embed: 0.08 },
        solid_radius: LAMP_BASE,
        solid_height: 1.60,
    },
    PropPhysicsSpec {
        kind: PropKind::HollowTrough,
        catalog_id: "tripo_04_trough",
        glb: "04_hollow_log_trough.glb",
        bounds_m: [1.319, 0.664, 2.951],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.12 },
        solid_radius: 0.0,
        solid_height: 0.66,
    },
    PropPhysicsSpec {
        kind: PropKind::VineRaft,
        catalog_id: "tripo_05_raft",
        glb: "05_vine_wooden_raft.glb",
        bounds_m: [1.783, 0.338, 2.150],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::WaterFloating { draft: 0.07 },
        solid_radius: 0.0,
        solid_height: 0.34,
    },
    PropPhysicsSpec {
        kind: PropKind::CliffTree,
        catalog_id: "tripo_06_tree",
        glb: "06_gnarled_cliff_tree.glb",
        bounds_m: [4.173, 3.446, 3.762],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        // Verified directly against 06_gnarled_cliff_tree.glb (r up to 2.08m):
        // arching root shoulders & back tendrils sit at local_y ≈ 0.95..1.29m;
        // grounding the full 1.95m root span at collar_local_y = 1.24 seats EVERY root tip flush into turf!
        grounding: GroundingRule::CliffDrapedRoot {
            collar_radius: 1.95,
            collar_local_y: 1.24,
            front_root_y: 0.92,
            embed: 0.16,
        },
        solid_radius: 0.95,
        solid_height: 2.20,
    },
    PropPhysicsSpec {
        kind: PropKind::MossyBoulder,
        catalog_id: "tripo_07_boulder",
        glb: "07_mossy_boulder_hero.glb",
        bounds_m: [1.543, 1.027, 1.553],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.68, embed: 0.10 },
        solid_radius: 0.62,
        solid_height: 0.98,
    },
    PropPhysicsSpec {
        kind: PropKind::DewBasin,
        catalog_id: "tripo_08_basin",
        glb: "08_dew_stone_basin.glb",
        bounds_m: [1.648, 0.385, 1.650],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::FootprintGrounded { radius: 0.78, embed: 0.08 },
        solid_radius: 0.0,
        solid_height: 0.38,
    },
    PropPhysicsSpec {
        kind: PropKind::Monolith,
        catalog_id: "tripo_09_monolith",
        glb: "09_standing_monolith.glb",
        bounds_m: [1.048, 1.400, 1.043],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.45, embed: 0.08 },
        // Shaft radius ≈ 0.34 at scale 1.0 (at Still Ring scale 0.62 -> 0.21m, crisp no-clip collision).
        solid_radius: 0.34,
        solid_height: 1.40,
    },
    PropPhysicsSpec {
        kind: PropKind::Flagstone,
        catalog_id: "tripo_10_flagstone",
        glb: "10_flagstone_slab.glb",
        bounds_m: [1.220, 0.302, 1.251],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::FootprintGrounded { radius: 0.52, embed: 0.06 },
        solid_radius: 0.0,
        solid_height: 0.30,
    },
    PropPhysicsSpec {
        kind: PropKind::RiverPebble,
        catalog_id: "tripo_11_pebbles",
        glb: "11_river_pebble_cluster.glb",
        bounds_m: [0.680, 0.323, 0.674],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.30, embed: 0.04 },
        solid_radius: 0.0,
        solid_height: 0.32,
    },
    PropPhysicsSpec {
        kind: PropKind::RollingBoulder,
        catalog_id: "tripo_12_counterweight",
        glb: "12_rolling_counterweight_stone.glb",
        bounds_m: [0.960, 0.731, 0.957],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.46,
        solid_height: 0.73,
    },
    PropPhysicsSpec {
        kind: PropKind::CrackedSlab,
        catalog_id: "tripo_13_cracked_slab",
        glb: "13_cracked_weather_slab.glb",
        bounds_m: [1.596, 0.250, 1.603],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.25,
    },
    PropPhysicsSpec {
        kind: PropKind::StoneChime,
        catalog_id: "tripo_14_chime",
        glb: "14_stone_chime_pillar.glb",
        bounds_m: [1.501, 1.497, 1.498],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.55, embed: 0.08 },
        solid_radius: 0.36,
        solid_height: 1.50,
    },
    PropPhysicsSpec {
        kind: PropKind::GrottoArch,
        catalog_id: "tripo_15_grotto",
        glb: "15_grotto_alcove_arch.glb",
        bounds_m: [3.205, 1.966, 2.021],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::ArchTwoFoot { foot_x: 1.25, foot_z: 0.40, back_z: -0.82, embed: 0.14 },
        solid_radius: 0.0, // Handled by left/right side-wall colliders so player can enter grotto mouth
        solid_height: 1.96,
    },
    PropPhysicsSpec {
        kind: PropKind::GrassTuft,
        catalog_id: "tripo_16_grass_tuft",
        glb: "16_meadow_grass_tuft.glb",
        bounds_m: [0.550, 0.308, 0.511],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.24, embed: 0.04 },
        solid_radius: 0.0,
        solid_height: 0.31,
    },
    PropPhysicsSpec {
        kind: PropKind::Wildflower,
        catalog_id: "tripo_17_wildflower",
        glb: "17_wildflower_cluster.glb",
        bounds_m: [0.594, 0.249, 0.620],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.26, embed: 0.04 },
        solid_radius: 0.0,
        solid_height: 0.25,
    },
    PropPhysicsSpec {
        kind: PropKind::FernBush,
        catalog_id: "tripo_18_fern",
        glb: "18_fern_understory_bush.glb",
        bounds_m: [1.052, 0.477, 1.004],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.42, embed: 0.05 },
        solid_radius: 0.0,
        solid_height: 0.48,
    },
    PropPhysicsSpec {
        kind: PropKind::LilyPad,
        catalog_id: "tripo_19_lily_pad",
        glb: "19_lily_pad_duckweed.glb",
        bounds_m: [0.851, 0.085, 0.715],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::WaterFloating { draft: -0.012 },
        solid_radius: 0.0,
        solid_height: 0.09,
    },
    PropPhysicsSpec {
        kind: PropKind::Mushroom,
        catalog_id: "tripo_20_mushroom",
        glb: "20_bounce_mushroom_cluster.glb",
        bounds_m: [0.954, 1.038, 0.870],
        material: WpeMaterialId::BounceMushroom,
        layer: CollisionLayer::ElasticBouncer,
        grounding: GroundingRule::FootprintGrounded { radius: 0.38, embed: MUSHROOM_EMBED_M },
        solid_radius: 0.0,
        solid_height: 1.04,
    },
    PropPhysicsSpec {
        kind: PropKind::MossVines,
        catalog_id: "tripo_21_moss_vines",
        glb: "21_moss_cushion_vines.glb",
        bounds_m: [1.348, 0.853, 1.075],
        material: WpeMaterialId::VelvetMoss,
        layer: CollisionLayer::SolidStatic,
        // One side of the vine drape hangs down ~0.40m below the cushion base; seat cushion base!
        grounding: GroundingRule::CliffDrapedRoot {
            collar_radius: 0.50,
            collar_local_y: 0.24,
            front_root_y: 0.04,
            embed: 0.08,
        },
        solid_radius: 0.52,
        solid_height: 0.80,
    },
    PropPhysicsSpec {
        kind: PropKind::SoilTile,
        catalog_id: "tripo_22_soil_tile",
        glb: "22_meadow_soil_path_tile.glb",
        bounds_m: [1.997, 0.495, 1.947],
        material: WpeMaterialId::MeadowSoil,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::FootprintGrounded { radius: 0.90, embed: 0.14 },
        solid_radius: 0.0,
        solid_height: 0.44,
    },
    PropPhysicsSpec {
        kind: PropKind::EarthCliff,
        catalog_id: "tripo_23_earth_cliff",
        glb: "23_earth_cliff_bank_module.glb",
        bounds_m: [3.201, 1.467, 2.115],
        material: WpeMaterialId::MeadowSoil,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 1.15, embed: 0.20 },
        solid_radius: 1.10, // OBB half-extents (1.50 x 0.96) + walkable grassy top built in extract_runtime_solids!
        solid_height: 1.42,
    },
    PropPhysicsSpec {
        kind: PropKind::WetFissure,
        catalog_id: "tripo_24_wet_fissure",
        glb: "24_wet_fissure_seepage_rock.glb",
        bounds_m: [2.602, 1.909, 1.944],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 1.05, embed: 0.14 },
        solid_radius: 0.0, // Fissure bounce interaction handled explicitly in encounters.rs at FISSURE_POS
        solid_height: 1.91,
    },
    PropPhysicsSpec {
        kind: PropKind::CanopyTree,
        catalog_id: "tripo_25_canopy_tree",
        glb: "25_ancient_canopy_tree.glb",
        bounds_m: [5.150, 4.907, 5.164],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        // Wide root flare (r ≈ 1.45m, local_y ≈ 0.00..0.08m); sample full root ring so downhill roots NEVER float!
        grounding: GroundingRule::FootprintGrounded { radius: 1.45, embed: 0.14 },
        solid_radius: 0.52, // Trunk collision only (canopy overhead stays walkable)
        solid_height: 4.90,
    },
    PropPhysicsSpec {
        kind: PropKind::SeesawLog,
        catalog_id: "tripo_26_seesaw_log",
        glb: "26_seesaw_log_wedge.glb",
        bounds_m: [3.603, 0.785, 1.177],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.78,
    },
    PropPhysicsSpec {
        kind: PropKind::Waterwheel,
        catalog_id: "tripo_27_waterwheel",
        glb: "27_wooden_waterwheel_mill.glb",
        bounds_m: [1.571, 1.552, 1.650],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BridgeSpan { embed: 0.10 },
        solid_radius: 0.62,
        solid_height: 1.55,
    },
    PropPhysicsSpec {
        kind: PropKind::ResonantStone,
        catalog_id: "tripo_28_resonant_stone",
        glb: "28_resonant_stone_key.glb",
        bounds_m: [0.677, 0.211, 0.681],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.30,
        solid_height: 0.21,
    },
];

pub fn prop_spec(kind: PropKind) -> &'static PropPhysicsSpec {
    &PROP_PHYSICS[kind as usize]
}

// ============================================================================
// 4. Shared Procedural Root Arch Anchors (Single Source of Truth for shrine.rs & WPE tests)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct RootArchSpec {
    pub ax: f32,
    pub az: f32,
    pub a_embed: f32,
    pub bx: f32,
    pub bz: f32,
    pub b_embed: f32,
    pub lift: f32,
    pub radius: f32,
    pub dark: bool,
}

/// All 4 Branch 3 Root-Canopy Forest arches — EVERY endpoint is embedded deep below `terrain(x, z)`
/// so ZERO procedural root ends float in mid-air!
pub const ROOT_ARCHES: [RootArchSpec; 4] = [
    RootArchSpec {
        ax: ROOT_HOLLOW_POS.0 - 10.5,
        az: ROOT_HOLLOW_POS.1 + 3.2,
        a_embed: 0.24,
        bx: ROOT_HOLLOW_POS.0 - 6.8,
        bz: ROOT_HOLLOW_POS.1 + 1.2,
        b_embed: 0.22,
        lift: 1.48,
        radius: 0.24,
        dark: true,
    },
    RootArchSpec {
        ax: ROOT_HOLLOW_POS.0 - 4.2,
        az: ROOT_HOLLOW_POS.1 - 4.6,
        a_embed: 0.24,
        bx: ROOT_HOLLOW_POS.0 - 1.5,
        bz: ROOT_HOLLOW_POS.1 - 1.8,
        b_embed: 0.22,
        lift: 1.42,
        radius: 0.25,
        dark: true,
    },
    RootArchSpec {
        ax: ROOT_HOLLOW_POS.0 + 3.8,
        az: ROOT_HOLLOW_POS.1 - 2.0,
        a_embed: 0.24,
        bx: ROOT_HOLLOW_POS.0 + 1.6,
        bz: ROOT_HOLLOW_POS.1 + 0.4,
        b_embed: 0.22,
        lift: 1.08,
        radius: 0.21,
        dark: true,
    },
    RootArchSpec {
        ax: ROOT_HOLLOW_POS.0 - 1.35,
        az: ROOT_HOLLOW_POS.1 - 0.30,
        a_embed: 0.22,
        bx: ROOT_HOLLOW_POS.0 + 1.15,
        bz: ROOT_HOLLOW_POS.1 - 0.92,
        b_embed: 0.22,
        lift: 1.32,
        radius: 0.24,
        dark: false,
    },
];

// ============================================================================
// 5. Pure-Data Static Prop Placements, Grounding & Auto-Depenetration Solver
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct PropPlacement {
    pub kind: PropKind,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    pub tint: [f32; 3],
    pub moss: f32,
    pub cull_radius: f32,
    /// Pinned gameplay landmarks (arch, lanterns, monoliths, chimes, grottoes) keep their exact `(x, z)`
    /// while non-pinned decorative props automatically yield during solid-solid depenetration.
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum SolidShape {
    Cylinder { radius: f32 },
    /// Oriented bounding box centered at `(x, z)` rotated by `yaw` (radians around +Y).
    Obb { hx: f32, hz: f32, yaw: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct SolidCollider {
    pub x: f32,
    pub z: f32,
    pub base_y: f32,
    pub top_y: f32,
    pub shape: SolidShape,
    /// When true, approaching from above (`foot_y >= top_y - 0.22`) lands smoothly on top instead of clipping.
    pub walkable_top: bool,
    /// When true, low step-up deck (raft / soil path tile): player steps smoothly onto the top without side wall block.
    pub step_up: bool,
    pub material: WpeMaterialId,
}

impl SolidCollider {
    /// Horizontal bounding radius (for quick broad-phase checks & tests).
    #[allow(dead_code)]
    pub fn approx_radius(&self) -> f32 {
        match self.shape {
            SolidShape::Cylinder { radius } => radius,
            SolidShape::Obb { hx, hz, .. } => hx.hypot(hz),
        }
    }

    /// True if `(px, pz)` lies horizontally inside the collider's footprint (with optional margin).
    pub fn contains_xz(&self, px: f32, pz: f32, margin: f32) -> bool {
        match self.shape {
            SolidShape::Cylinder { radius } => (px - self.x).hypot(pz - self.z) <= radius + margin,
            SolidShape::Obb { hx, hz, yaw } => {
                let (lx, lz) = rotate_y(px - self.x, pz - self.z, -yaw);
                lx.abs() <= hx + margin && lz.abs() <= hz + margin
            }
        }
    }

    /// Signed horizontal penetration distance (`< 0` inside solid, `> 0` clearance outside).
    #[allow(dead_code)]
    pub fn signed_dist_xz(&self, px: f32, pz: f32) -> f32 {
        match self.shape {
            SolidShape::Cylinder { radius } => (px - self.x).hypot(pz - self.z) - radius,
            SolidShape::Obb { hx, hz, yaw } => {
                let (lx, lz) = rotate_y(px - self.x, pz - self.z, -yaw);
                let qx = lx.abs() - hx;
                let qz = lz.abs() - hz;
                qx.max(0.0).hypot(qz.max(0.0)) + qx.max(qz).min(0.0)
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct WpeAuditReport {
    pub floating_fixed: usize,
    pub clipping_fixed: usize,
    pub remaining_floating: usize,
    pub remaining_clipping: usize,
    pub notes: Vec<String>,
}

#[allow(dead_code)]
pub struct ResolvedLayout {
    pub placements: Vec<PropPlacement>,
    pub solids: Vec<SolidCollider>,
    pub audit: WpeAuditReport,
}

/// Evaluate exact downhill direction (`-∇terrain`) at `(x, z)` and local slope magnitude.
pub fn terrain_gradient(x: f32, z: f32) -> (f32, f32, f32) {
    let eps = 0.45;
    let gx = (terrain(x + eps, z) - terrain(x - eps, z)) / (2.0 * eps);
    let gz = (terrain(x, z + eps) - terrain(x, z - eps)) / (2.0 * eps);
    let mag = gx.hypot(gz);
    (gx, gz, mag)
}

/// Terrain surface unit normal at `(x, z)` pointing upward (`ny > 0`).
pub fn terrain_normal(x: f32, z: f32) -> (f32, f32, f32) {
    let (gx, gz, _) = terrain_gradient(x, z);
    let len = (gx * gx + 1.0 + gz * gz).sqrt();
    (-gx / len, 1.0 / len, -gz / len)
}

fn rotate_y(lx: f32, lz: f32, yaw: f32) -> (f32, f32) {
    let (s, c) = yaw.sin_cos();
    (lx * c + lz * s, -lx * s + lz * c)
}

/// Measure how many meters the highest structural support anchor of `p` floats above its ground/water target.
/// Returns `<= 0.0` when properly grounded/embedded, or `> 0.0` when floating.
pub fn floating_gap(p: &PropPlacement) -> f32 {
    let spec = prop_spec(p.kind);
    let scale_xz = p.scale[0].max(p.scale[2]);
    let yaw = p.rot[1];
    match spec.grounding {
        GroundingRule::FootprintGrounded { radius, .. } => {
            let r = radius * scale_xz;
            let mut max_gap = p.y - terrain(p.x, p.z);
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                let (wx, wz) = rotate_y(a.cos() * r, a.sin() * r, yaw);
                let t = terrain(p.x + wx, p.z + wz);
                max_gap = max_gap.max(p.y - t);
            }
            max_gap
        }
        GroundingRule::CliffDrapedRoot {
            collar_radius,
            collar_local_y,
            front_root_y,
            ..
        } => {
            let r = collar_radius * scale_xz;
            let mut max_gap = (p.y + collar_local_y * p.scale[1]) - terrain(p.x, p.z);
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                let lx = a.cos() * r;
                let lz = a.sin() * r;
                // Local +z is the front cliff-draping root apron; back & sides sit at `collar_local_y`.
                let local_y = if lz > r * 0.35 { front_root_y } else { collar_local_y };
                let (wx, wz) = rotate_y(lx, lz, yaw);
                let t = terrain(p.x + wx, p.z + wz);
                max_gap = max_gap.max((p.y + local_y * p.scale[1]) - t);
            }
            max_gap
        }
        GroundingRule::ArchTwoFoot { foot_x, foot_z, back_z, .. } => {
            let mut max_gap = f32::NEG_INFINITY;
            let feet: &[(f32, f32)] = if back_z.abs() > 0.01 {
                &[
                    (-foot_x * p.scale[0], foot_z * p.scale[2]),
                    (foot_x * p.scale[0], foot_z * p.scale[2]),
                    (-foot_x * 0.7 * p.scale[0], back_z * p.scale[2]),
                    (foot_x * 0.7 * p.scale[0], back_z * p.scale[2]),
                    (0.0, back_z * p.scale[2]),
                ]
            } else {
                &[
                    (-foot_x * p.scale[0], foot_z * p.scale[2]),
                    (foot_x * p.scale[0], foot_z * p.scale[2]),
                ]
            };
            for &(lx, lz) in feet {
                let (wx, wz) = rotate_y(lx, lz, yaw);
                max_gap = max_gap.max(p.y - terrain(p.x + wx, p.z + wz));
            }
            max_gap
        }
        GroundingRule::WaterFloating { draft } => {
            if let Some(wl) = water_level_at(p.x, p.z) {
                (p.y - (wl - draft)).abs() - 0.05
            } else {
                p.y - terrain(p.x, p.z)
            }
        }
        GroundingRule::BridgeSpan { .. } | GroundingRule::DynamicSimulated => 0.0,
    }
}

/// Automatically orient cliff-draping roots downhill (when on a clear slope) and snap `p.y`
/// so ZERO structural roots or base anchors float above the terrain.
/// Returns `true` if `p` was modified to fix a floating violation.
pub fn ground_placement(p: &mut PropPlacement) -> bool {
    let spec = prop_spec(p.kind);
    let mut changed = false;

    // For CliffDrapedRoot on a slope, point local +z (deep hanging roots) downhill so the hanging
    // apron grips the steep embankment naturally while the trunk collar sits flush on the rim.
    if let GroundingRule::CliffDrapedRoot { .. } = spec.grounding {
        if p.kind == PropKind::CliffTree {
            let (gx, gz, slope) = terrain_gradient(p.x, p.z);
            if slope > 0.16 {
                let downhill_yaw = (-gx).atan2(-gz);
                if (p.rot[1] - downhill_yaw).abs() > 0.05 {
                    p.rot[1] = downhill_yaw;
                }
            }
        }
    }

    let gap = floating_gap(p);
    let embed = match spec.grounding {
        GroundingRule::FootprintGrounded { embed, .. }
        | GroundingRule::CliffDrapedRoot { embed, .. }
        | GroundingRule::ArchTwoFoot { embed, .. } => {
            let (_, _, slope) = terrain_gradient(p.x, p.z);
            if slope > 0.35 {
                embed + SLOPE_EMBED_MARGIN_M
            } else {
                embed
            }
        }
        GroundingRule::WaterFloating { draft } => {
            if let Some(wl) = water_level_at(p.x, p.z) {
                let target_y = wl - draft;
                if (p.y - target_y).abs() > 0.04 {
                    p.y = target_y;
                    return true;
                }
            }
            return false;
        }
        GroundingRule::BridgeSpan { .. } | GroundingRule::DynamicSimulated => return false,
    };

    if gap > -embed + 0.005 {
        let drop = gap + embed;
        if gap > MAX_FLOAT_GAP_M {
            changed = true;
        }
        p.y -= drop;
    }
    changed
}

fn placement_solid_radius(p: &PropPlacement) -> f32 {
    let spec = prop_spec(p.kind);
    if spec.layer != CollisionLayer::SolidStatic || spec.solid_radius <= 0.0 {
        return 0.0;
    }
    spec.solid_radius * p.scale[0].max(p.scale[2])
}

/// Automatically detect and fix both floating props/roots AND solid-solid interpenetration (穿模).
pub fn validate_and_fix_placements(placements: &mut [PropPlacement]) -> WpeAuditReport {
    let mut report = WpeAuditReport::default();

    // Pass 1: Ground every static prop & tree root so zero anchors float above terrain.
    for (idx, p) in placements.iter_mut().enumerate() {
        let gap_before = floating_gap(p);
        if ground_placement(p) {
            report.floating_fixed += 1;
            report.notes.push(format!(
                "grounded #{idx} {:?} at ({:.2},{:.2}) gap_before={:.3}m -> gap_after={:.3}m",
                p.kind,
                p.x,
                p.z,
                gap_before,
                floating_gap(p)
            ));
        }
    }

    // Pass 2: Iterative solid-solid horizontal depenetration (respecting pinned gameplay landmarks).
    let n = placements.len();
    for _iter in 0..8 {
        let mut any_moved = false;
        for i in 0..n {
            let ri = placement_solid_radius(&placements[i]);
            if ri <= 0.0 {
                continue;
            }
            let hi = prop_spec(placements[i].kind).solid_height * placements[i].scale[1];
            for j in (i + 1)..n {
                let rj = placement_solid_radius(&placements[j]);
                if rj <= 0.0 {
                    continue;
                }
                let hj = prop_spec(placements[j].kind).solid_height * placements[j].scale[1];
                let a = placements[i];
                let b = placements[j];
                // Check vertical interval overlap first
                if a.y + hi <= b.y + 0.05 || b.y + hj <= a.y + 0.05 {
                    continue;
                }
                let dx = b.x - a.x;
                let dz = b.z - a.z;
                let dist = dx.hypot(dz);
                let min_dist = ri + rj;
                let overlap = min_dist - dist;
                if overlap <= MAX_SOLID_CLIP_M {
                    continue;
                }
                if a.pinned && b.pinned {
                    continue;
                }
                let (nx, nz) = if dist > 0.0005 {
                    (dx / dist, dz / dist)
                } else {
                    (1.0, 0.0)
                };
                let push = overlap + 0.04;
                if a.pinned {
                    placements[j].x += nx * push;
                    placements[j].z += nz * push;
                    ground_placement(&mut placements[j]);
                } else if b.pinned {
                    placements[i].x -= nx * push;
                    placements[i].z -= nz * push;
                    ground_placement(&mut placements[i]);
                } else {
                    placements[i].x -= nx * push * 0.5;
                    placements[i].z -= nz * push * 0.5;
                    placements[j].x += nx * push * 0.5;
                    placements[j].z += nz * push * 0.5;
                    ground_placement(&mut placements[i]);
                    ground_placement(&mut placements[j]);
                }
                report.clipping_fixed += 1;
                report.notes.push(format!(
                    "depenetrated {:?}(#{i}) vs {:?}(#{j}) overlap={:.3}m",
                    a.kind, b.kind, overlap
                ));
                any_moved = true;
            }
        }
        if !any_moved {
            break;
        }
    }

    // Pass 3: Final strict audit after repair.
    for p in placements.iter() {
        if floating_gap(p) > MAX_FLOAT_GAP_M {
            report.remaining_floating += 1;
        }
    }
    for i in 0..n {
        let ri = placement_solid_radius(&placements[i]);
        if ri <= 0.0 {
            continue;
        }
        let hi = prop_spec(placements[i].kind).solid_height * placements[i].scale[1];
        for j in (i + 1)..n {
            let rj = placement_solid_radius(&placements[j]);
            if rj <= 0.0 {
                continue;
            }
            let hj = prop_spec(placements[j].kind).solid_height * placements[j].scale[1];
            let a = placements[i];
            let b = placements[j];
            if a.y + hi <= b.y + 0.05 || b.y + hj <= a.y + 0.05 {
                continue;
            }
            let dist = (b.x - a.x).hypot(b.z - a.z);
            if ri + rj - dist > MAX_SOLID_CLIP_M {
                report.remaining_clipping += 1;
            }
        }
    }
    report
}

/// Build the unified runtime solid collider + walkable deck list from resolved static placements.
/// Every rigid prop (EarthCliff, MossVines, HollowTrough, VineRaft, SoilTile, WetFissure, GrottoArch,
/// MossyBoulder, Monolith, StoneChime, CliffTree, CanopyTree, Waterwheel) gets an accurate 3D collider!
fn extract_runtime_solids(placements: &[PropPlacement]) -> Vec<SolidCollider> {
    let mut solids = Vec::with_capacity(placements.len() + 24);
    for p in placements {
        let spec = prop_spec(p.kind);
        let yaw = p.rot[1];
        let s_xz = p.scale[0].max(p.scale[2]);
        match p.kind {
            // Arch jambs & 8 Stone Lantern pedestals are resolved with exact POST_BASE / LAMP_BASE in sim.rs
            // (and mirrored into `depenetrate_against_solids` when `include_lamps_and_gate == true`).
            PropKind::Arch | PropKind::CairnLantern | PropKind::ShrineLantern => {}
            PropKind::EarthCliff => {
                // Exact rotated OBB matching 23_earth_cliff_bank_module.glb (x: ±1.50, z: ±0.96, top: 1.42)
                // Side dirt walls block cleanly; flat grassy top is walkable if the player jumps up onto it!
                solids.push(SolidCollider {
                    x: p.x,
                    z: p.z,
                    base_y: p.y,
                    top_y: p.y + 1.42 * p.scale[1],
                    shape: SolidShape::Obb {
                        hx: 1.50 * p.scale[0],
                        hz: 0.96 * p.scale[2],
                        yaw,
                    },
                    walkable_top: true,
                    step_up: false,
                    material: spec.material,
                });
            }
            PropKind::MossVines => {
                // Solid velvet-moss cushion mound (x: ±0.56, z: ±0.44, top: 0.78) — jumpable onto top!
                solids.push(SolidCollider {
                    x: p.x,
                    z: p.z,
                    base_y: p.y,
                    top_y: p.y + 0.78 * p.scale[1],
                    shape: SolidShape::Obb {
                        hx: 0.56 * p.scale[0],
                        hz: 0.44 * p.scale[2],
                        yaw,
                    },
                    walkable_top: true,
                    step_up: false,
                    material: spec.material,
                });
            }
            PropKind::HollowTrough => {
                // Solid hollow cedar log trough (x: ±0.52, z: ±1.44, top: 0.62) — walkable along top!
                solids.push(SolidCollider {
                    x: p.x,
                    z: p.z,
                    base_y: p.y,
                    top_y: p.y + 0.62 * p.scale[1],
                    shape: SolidShape::Obb {
                        hx: 0.52 * p.scale[0],
                        hz: 1.44 * p.scale[2],
                        yaw,
                    },
                    walkable_top: true,
                    step_up: false,
                    material: spec.material,
                });
            }
            PropKind::VineRaft => {
                // Floating wooden raft deck (x: ±0.78, z: ±1.02, top: 0.30) — smooth step-on deck above water!
                solids.push(SolidCollider {
                    x: p.x,
                    z: p.z,
                    base_y: p.y,
                    top_y: p.y + 0.30 * p.scale[1],
                    shape: SolidShape::Obb {
                        hx: 0.78 * p.scale[0],
                        hz: 1.02 * p.scale[2],
                        yaw,
                    },
                    walkable_top: true,
                    step_up: true,
                    material: spec.material,
                });
            }
            PropKind::SoilTile => {
                // Raised soil-path terrace pad (x: ±0.94, z: ±0.92, top: 0.44) — smooth step-on deck!
                solids.push(SolidCollider {
                    x: p.x,
                    z: p.z,
                    base_y: p.y,
                    top_y: p.y + 0.44 * p.scale[1],
                    shape: SolidShape::Obb {
                        hx: 0.94 * p.scale[0],
                        hz: 0.92 * p.scale[2],
                        yaw,
                    },
                    walkable_top: true,
                    step_up: true,
                    material: spec.material,
                });
            }
            PropKind::WetFissure => {
                // Two flanking wet canyon rock cheeks leaving the central fissure narrow slot for squish-bounce!
                for &lx in &[-0.78_f32, 0.78] {
                    let (wx, wz) = rotate_y(lx * p.scale[0], 0.0, yaw);
                    solids.push(SolidCollider {
                        x: p.x + wx,
                        z: p.z + wz,
                        base_y: p.y,
                        top_y: p.y + spec.solid_height * p.scale[1],
                        shape: SolidShape::Cylinder { radius: 0.46 * s_xz },
                        walkable_top: false,
                        step_up: false,
                        material: spec.material,
                    });
                }
            }
            PropKind::GrottoArch => {
                // Two solid side-wall rock colliders + back wall leaving the front grotto mouth walkable!
                for &(lx, lz, rad) in &[(-1.28, -0.15, 0.42_f32), (1.28, -0.15, 0.42), (0.0, -1.02, 0.52)] {
                    let (wx, wz) = rotate_y(lx * p.scale[0], lz * p.scale[2], yaw);
                    solids.push(SolidCollider {
                        x: p.x + wx,
                        z: p.z + wz,
                        base_y: p.y,
                        top_y: p.y + spec.solid_height * p.scale[1],
                        shape: SolidShape::Cylinder { radius: rad * s_xz },
                        walkable_top: false,
                        step_up: false,
                        material: spec.material,
                    });
                }
            }
            _ if spec.layer == CollisionLayer::SolidStatic => {
                let r = placement_solid_radius(p);
                if r > 0.0 {
                    solids.push(SolidCollider {
                        x: p.x,
                        z: p.z,
                        base_y: p.y,
                        top_y: p.y + spec.solid_height * p.scale[1],
                        shape: SolidShape::Cylinder { radius: r },
                        walkable_top: matches!(p.kind, PropKind::MossyBoulder),
                        step_up: false,
                        material: spec.material,
                    });
                }
            }
            _ => {}
        }
    }
    solids
}

/// Build the authored Chapter 1 static Tripo prop placement list (pure data, zero GPU calls).
pub fn build_raw_ch1_placements() -> Vec<PropPlacement> {
    let map = scene();
    let mut rng = Rng(20261222);
    let mut list = Vec::with_capacity(280);
    let mut push = |kind: PropKind, pos: [f32; 3], rot: [f32; 3], scale: [f32; 3], tint: [f32; 3], moss: f32, cull: f32, pinned: bool| {
        list.push(PropPlacement {
            kind,
            x: pos[0],
            y: pos[1],
            z: pos[2],
            rot,
            scale,
            tint,
            moss,
            cull_radius: cull,
            pinned,
        });
    };

    // --- 1. Primary Three-Boulder Archway Gate (`01_dolmen_stone_arch`) ---
    let gate_yaw = -map.gate.sin.atan2(map.gate.cos);
    push(
        PropKind::Arch,
        [map.gate.x, map.gate_base() - 0.12, map.gate.z],
        [0.0, gate_yaw, 0.0],
        [1.02, 1.00, 1.00],
        [1.0, 1.0, 1.0],
        0.0,
        4.5,
        true,
    );

    // --- 2. All 8 Interactive Touch-Ignited Stone Lanterns (`02_cairn` & `03_shrine`) ---
    for (idx, lamp) in map.lamps.iter().enumerate() {
        let kind = if idx % 2 == 0 { PropKind::ShrineLantern } else { PropKind::CairnLantern };
        let yaw = -lamp.sin.atan2(lamp.cos);
        push(
            kind,
            [lamp.x, terrain(lamp.x, lamp.z) - 0.08, lamp.z],
            [0.0, yaw, 0.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            0.0,
            2.4,
            true,
        );
        push(
            PropKind::Wildflower,
            [lamp.x + 0.65, terrain(lamp.x + 0.65, lamp.z + 0.35) - 0.04, lamp.z + 0.35],
            [0.0, idx as f32 * 1.3, 0.0],
            [0.85, 0.85, 0.85],
            [1.0, 1.0, 1.0],
            0.0,
            1.4,
            false,
        );
        push(
            PropKind::GrassTuft,
            [lamp.x - 0.58, terrain(lamp.x - 0.58, lamp.z - 0.32) - 0.04, lamp.z - 0.32],
            [0.0, idx as f32 * 2.1, 0.0],
            [0.95, 0.90, 0.95],
            [1.0, 1.0, 1.0],
            0.0,
            1.4,
            false,
        );
    }

    // --- 3. Zone 1 Stone Still Ring Centerpiece ---
    let (rx, rz) = RING_CENTER;
    let ry = terrain(rx, rz);
    push(
        PropKind::DewBasin,
        [rx, ry - 0.10, rz],
        [0.0, 0.35, 0.0],
        [1.06, 0.62, 1.06],
        [1.0, 1.0, 1.0],
        0.0,
        2.5,
        true,
    );
    for i in 0..14 {
        let a = RING_ANGLE_OFFSET * 0.5 + i as f32 * TAU / 14.0;
        let rad = 1.52 + rng.range(-0.03, 0.03);
        let fx = rx + a.cos() * rad;
        let fz = rz + a.sin() * rad;
        let fy = terrain(fx, fz);
        push(
            PropKind::Flagstone,
            [fx, fy - 0.07, fz],
            [0.0, -a + rng.range(-0.22, 0.22), 0.0],
            [0.46, 0.52, 0.42],
            [1.02, 1.00, 0.96],
            0.0,
            1.5,
            true,
        );
    }
    let mono_heights = [1.34_f32, 1.18, 1.26, 1.14];
    for idx in 0..4 {
        let (sx, sz) = standing_stone_pos(idx);
        let sy = terrain(sx, sz);
        let sc_y = mono_heights[idx] / 1.40;
        let sc_xz = 0.62 + (idx % 2) as f32 * 0.06;
        push(
            PropKind::Monolith,
            [sx, sy - 0.08, sz],
            [0.0, RING_ANGLE_OFFSET + idx as f32 * 1.55, 0.0],
            [sc_xz, sc_y, sc_xz],
            [1.0, 1.0, 1.0],
            0.0,
            2.2,
            true,
        );
        let a = RING_ANGLE_OFFSET + idx as f32 * (TAU * 0.25) + 0.28;
        let fx = rx + a.cos() * (RING_RADIUS + 0.42);
        let fz = rz + a.sin() * (RING_RADIUS + 0.42);
        push(
            PropKind::FernBush,
            [fx, terrain(fx, fz) - 0.05, fz],
            [0.0, a * 1.7, 0.0],
            [0.76, 0.72, 0.76],
            [1.0, 1.0, 1.0],
            0.0,
            1.6,
            false,
        );
        let px = sx + a.cos() * 0.42;
        let pz = sz + a.sin() * 0.42;
        push(
            PropKind::RiverPebble,
            [px, terrain(px, pz) - 0.04, pz],
            [0.0, a * 2.3, 0.0],
            [0.72, 0.68, 0.72],
            [1.0, 1.0, 1.0],
            0.0,
            1.4,
            false,
        );
    }
    for &(dx, dz, yaw_deg, sc) in &[
        (-2.9_f32, 1.5_f32, 18.0_f32, 0.95_f32),
        (2.8, 1.2, -32.0, 0.92),
        (-1.6, -2.9, 64.0, 0.88),
        (1.8, -2.7, -45.0, 0.96),
        (3.2, -1.1, 110.0, 0.90),
    ] {
        let wx = rx + dx;
        let wz = rz + dz;
        push(
            PropKind::Wildflower,
            [wx, terrain(wx, wz) - 0.04, wz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            1.4,
            false,
        );
    }
    for &(dx, dz, yaw_deg, sc) in &[
        (-3.1_f32, -2.1_f32, 12.0_f32, 1.05_f32),
        (3.3, -2.0, -54.0, 1.00),
        (-2.2, 2.7, 78.0, 0.95),
        (2.4, 2.6, -20.0, 1.02),
    ] {
        let gx = rx + dx;
        let gz = rz + dz;
        push(
            PropKind::GrassTuft,
            [gx, terrain(gx, gz) - 0.04, gz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            1.4,
            false,
        );
    }
    // Opening Cliff Tree — positioned cleanly clear of adjacent Ring boulders; WPE seats all roots flush!
    push(
        PropKind::CliffTree,
        [rx + 5.1, terrain(rx + 5.1, rz - 4.7) - 1.45, rz - 4.7],
        [0.0, 0.48, 0.0],
        [1.08, 1.08, 1.08],
        [1.0, 1.0, 1.0],
        0.0,
        5.5,
        false,
    );
    for &(dx, dz, yaw_deg, sx, sy, sz) in &[
        (-3.6_f32, -1.2_f32, 22.0_f32, 0.78_f32, 0.70_f32, 0.74_f32),
        (-2.5, -3.5, -34.0, 0.66, 0.60, 0.64),
        (2.4, -3.4, 42.0, 0.74, 0.66, 0.70),
        (3.8, 1.6, -18.0, 0.72, 0.62, 0.68),
        (-3.9, 2.2, 65.0, 0.62, 0.56, 0.60),
    ] {
        let bx = rx + dx;
        let bz = rz + dz;
        push(
            PropKind::MossyBoulder,
            [bx, terrain(bx, bz) - 0.10, bz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sx, sy, sz],
            [1.0, 1.0, 1.0],
            0.0,
            2.2,
            false,
        );
    }
    push(
        PropKind::RiverPebble,
        [HIDDEN_SPIRAL_POS.0, terrain(HIDDEN_SPIRAL_POS.0, HIDDEN_SPIRAL_POS.1) - 0.04, HIDDEN_SPIRAL_POS.1],
        [0.0, 0.4, 0.0],
        [1.15, 0.90, 1.15],
        [1.0, 1.0, 1.0],
        0.0,
        1.8,
        true,
    );

    // --- 4. Stepping Flagstones (`10_flagstone_slab`) ---
    for stone in &map.stones {
        if stone.paving {
            let yaw = -stone.pose.sin.atan2(stone.pose.cos);
            let sx = (stone.size[0] * 1.95 / 1.22).clamp(0.45, 1.15);
            let sz = (stone.size[1] * 1.95 / 1.25).clamp(0.42, 1.05);
            let sy = (stone.height / 0.22).clamp(0.45, 0.85);
            push(
                PropKind::Flagstone,
                [stone.pose.x, stone.top - stone.height * 0.88, stone.pose.z],
                [0.0, yaw, 0.0],
                [sx, sy, sz],
                [1.02, 1.00, 0.96],
                0.0,
                1.8,
                true,
            );
        }
    }
    for (i, &(sx, sz)) in SUNBEAM_STONES.iter().enumerate() {
        push(
            PropKind::Flagstone,
            [sx, terrain(sx, sz) - 0.06, sz],
            [0.0, i as f32 * 0.85, 0.0],
            [1.15, 0.85, 1.10],
            [1.08, 1.04, 0.94],
            0.0,
            2.2,
            true,
        );
    }
    push(
        PropKind::SoilTile,
        [49.2, terrain(49.2, 36.2) - 0.34, 36.2],
        [0.0, -0.58, 0.0],
        [1.25, 0.85, 1.25],
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
        true,
    );

    // --- 5. Terraced Earthen Cliff Banks (`23_earth_cliff_bank_module`) ---
    for &(cx, cz, yaw_deg, sx, sy, sz) in &[
        (51.2_f32, 47.4_f32, 145.0_f32, 1.15_f32, 0.95_f32, 1.05_f32),
        (43.8, 36.4, -125.0, 1.05, 0.92, 1.00),
        (33.2, 23.4, -35.0, 1.15, 1.00, 1.05),
        (-14.5, 22.8, 15.0, 1.20, 1.05, 1.08),
        (21.5, -6.4, -42.0, 1.15, 1.00, 1.05),
        (16.2, -57.6, 8.0, 1.28, 1.10, 1.15),
    ] {
        push(
            PropKind::EarthCliff,
            [cx, terrain(cx, cz) - 0.56, cz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sx, sy, sz],
            [1.0, 1.0, 1.0],
            0.0,
            4.5,
            false,
        );
    }

    // --- 6. Zone 5 Tri-Tone Stone Chime Pillars (`14_stone_chime_pillar`) ---
    for (i, &(cx, cz)) in CHIME_POS.iter().enumerate() {
        let sy = (1.10 + i as f32 * 0.35) / 1.50;
        push(
            PropKind::StoneChime,
            [cx, terrain(cx, cz) - 0.08, cz],
            [0.0, i as f32 * 0.9 + 0.3, 0.0],
            [0.74, sy, 0.74],
            [1.0, 1.0, 1.0],
            0.0,
            2.4,
            true,
        );
    }

    // --- 7. Zone 6 Wet Narrow Fissure & SW Grotto & Zone 8 Alcove ---
    push(
        PropKind::WetFissure,
        [FISSURE_POS.0, terrain(FISSURE_POS.0, FISSURE_POS.1) - 0.14, FISSURE_POS.1],
        [0.0, 0.42, 0.0],
        [0.95, 0.95, 0.95],
        [1.0, 1.0, 1.0],
        0.0,
        3.5,
        true,
    );
    push(
        PropKind::GrottoArch,
        [SW_COVE_CENTER.0 - 0.25, terrain(SW_COVE_CENTER.0, SW_COVE_CENTER.1) - 0.16, SW_COVE_CENTER.1 - 0.45],
        [0.0, 0.45, 0.0],
        [1.08, 1.06, 1.08],
        [1.0, 1.0, 1.0],
        0.0,
        4.5,
        true,
    );
    push(
        PropKind::FernBush,
        [
            SW_COVE_CENTER.0 - 1.55,
            terrain(SW_COVE_CENTER.0 - 1.55, SW_COVE_CENTER.1 + 0.95) - 0.05,
            SW_COVE_CENTER.1 + 0.95,
        ],
        [0.0, 0.5, 0.0],
        [0.95, 0.92, 0.95],
        [1.0, 1.0, 1.0],
        0.0,
        1.8,
        false,
    );
    push(
        PropKind::GrottoArch,
        [RELIEF_ALCOVE_POS.0, terrain(RELIEF_ALCOVE_POS.0, RELIEF_ALCOVE_POS.1) - 0.14, RELIEF_ALCOVE_POS.1 - 0.15],
        [0.0, 0.12, 0.0],
        [0.76, 0.80, 0.72],
        [1.0, 1.0, 1.0],
        0.0,
        3.5,
        true,
    );

    // --- 8. Zone 7 Twin Resonant Standing Pillars ---
    let (px, pz) = RESONANCE_PILLAR_POS;
    let py = terrain(px, pz);
    push(
        PropKind::Monolith,
        [px - 0.84, py - 0.08, pz + 0.42],
        [0.0, 0.45, 0.0],
        [0.76, 1.38, 0.76],
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
        true,
    );
    push(
        PropKind::Monolith,
        [px + 0.80, py - 0.08, pz - 0.44],
        [0.0, -0.35, 0.0],
        [0.80, 1.48, 0.80],
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
        true,
    );
    push(
        PropKind::Flagstone,
        [px, py - 0.06, pz],
        [0.0, 0.2, 0.0],
        [0.78, 0.72, 0.76],
        [0.95, 0.97, 0.96],
        0.0,
        1.8,
        true,
    );

    // --- 9. Zone 8 High Cliff Spring Hollow Log Trough & Waterwheel ---
    {
        let start = [UPPER_POOL_X - 0.5, UPPER_WATER_LEVEL + 0.04, UPPER_POOL_Z + 2.1];
        let end = [WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.35, WHEEL_PLUNGE.1];
        let mid = [
            start[0] + (end[0] - start[0]) * 0.48,
            start[1] + (end[1] - start[1]) * 0.48,
            start[2] + (end[2] - start[2]) * 0.48,
        ];
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        let dz = end[2] - start[2];
        let horiz = dx.hypot(dz).max(0.001);
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        let yaw = dx.atan2(dz);
        let pitch = (-dy).atan2(horiz);
        push(
            PropKind::HollowTrough,
            [mid[0], mid[1] - 0.16, mid[2]],
            [pitch, yaw, 0.0],
            [0.76, 0.85, (len / 2.95).clamp(0.85, 1.45)],
            [1.0, 1.0, 1.0],
            0.0,
            3.5,
            true,
        );
        push(
            PropKind::Waterwheel,
            [WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.92, WHEEL_PLUNGE.1],
            [0.0, yaw + 1.57, 0.0],
            [0.82, 0.82, 0.82],
            [1.0, 1.0, 1.0],
            0.0,
            2.8,
            true,
        );
    }
    push(
        PropKind::HollowTrough,
        [-18.6, terrain(-18.6, 17.9) - 0.14, 17.9],
        [0.26, 0.62, 0.0],
        [0.95, 0.95, 0.95],
        [1.0, 1.0, 1.0],
        0.0,
        3.2,
        true,
    );

    // --- 10. Vine-Bound Wooden Rafts & Lily Pads ---
    push(
        PropKind::VineRaft,
        [-14.2, WATER_LEVEL - 0.07, 13.8],
        [0.0, 56.0_f32.to_radians(), 0.0],
        [0.96, 0.96, 0.96],
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
        true,
    );
    push(
        PropKind::VineRaft,
        [21.4, Z4_WATER_LEVEL - 0.07, -1.6],
        [0.0, -32.0_f32.to_radians(), 0.0],
        [0.92, 0.92, 0.92],
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
        true,
    );
    let lily_obstacles: &[(f32, f32)] = &[
        (-19.8, 15.2),
        (-11.4, 12.6),
        (16.8, 4.4),
        (-14.6, -8.8),
        (-14.2, 13.8),
        (21.4, -1.6),
        super::encounters::SEESAW_PIVOT,
        super::encounters::SEESAW_NEAR,
        super::encounters::SEESAW_FAR,
    ];
    let lily_basins: &[((f32, f32), (f32, f32), f32, u8)] = &[
        ((-22.0, 9.0), (-9.0, 20.0), WATER_LEVEL, 1),
        ((14.5, -3.5), (25.0, 4.2), Z4_WATER_LEVEL, 2),
        ((-21.5, -9.5), (-13.5, -3.0), B4_WATER_LEVEL, 3),
    ];
    for &(lo, hi, wl, tier) in lily_basins {
        let mut placed = 0;
        for _ in 0..32 {
            if placed >= 8 {
                break;
            }
            let x = rng.range(lo.0, hi.0);
            let z = rng.range(lo.1, hi.1);
            if water_tier_at(x, z) != tier {
                continue;
            }
            let sdf = match tier {
                1 => z3_creek_sdf(x, z),
                2 => z4_river_sdf(x, z),
                _ => b4_cove_sdf(x, z),
            };
            if sdf > -0.68 {
                continue;
            }
            if lily_obstacles.iter().any(|&(ox, oz)| (x - ox).hypot(z - oz) < 1.55) {
                continue;
            }
            placed += 1;
            let sc = rng.range(0.62, 0.96);
            push(
                PropKind::LilyPad,
                [x, wl + 0.012, z],
                [0.0, rng.range(0.0, TAU), 0.0],
                [sc, sc * 0.75, sc],
                [1.0, 1.0, 1.0],
                0.0,
                1.6,
                false,
            );
        }
    }

    // --- 11. Ancient Canopy Woodland Trees (`25_ancient_canopy_tree`) ---
    for &(tx, tz, sc) in &[
        (64.0_f32, 46.0_f32, 0.92_f32),
        (46.0, 22.0, 0.88),
        (28.0, 23.0, 0.86),
        (2.0, 21.0, 0.90),
        (-24.0, 24.0, 0.94),
        (-6.0, 1.5, 0.86),
        (26.8, -13.8, 0.88),
        (34.0, -10.5, 0.92),
        (10.0, -24.5, 0.94),
        (-22.0, -32.0, 0.88),
        (-46.0, -36.0, 0.92),
        (-20.0, -51.5, 0.96),
        (10.0, -58.0, 0.92),
        // 4 Root-Canopy Forest Trees (Branch 3)
        (ROOT_HOLLOW_POS.0 - 10.5, ROOT_HOLLOW_POS.1 + 3.2, 0.90),
        (ROOT_HOLLOW_POS.0 - 4.2, ROOT_HOLLOW_POS.1 - 4.6, 0.94),
        (ROOT_HOLLOW_POS.0 + 4.8, ROOT_HOLLOW_POS.1 - 3.2, 0.86),
        (ROOT_HOLLOW_POS.0 - 18.0, ROOT_HOLLOW_POS.1 + 7.5, 0.82),
    ] {
        let yaw = rng.range(0.0, TAU);
        push(
            PropKind::CanopyTree,
            [tx, terrain(tx, tz) - 0.24, tz],
            [0.0, yaw, 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            6.0,
            false,
        );
        let fa = yaw + 1.2;
        let fx = tx + fa.cos() * 1.45;
        let fz = tz + fa.sin() * 1.45;
        push(
            PropKind::FernBush,
            [fx, terrain(fx, fz) - 0.05, fz],
            [0.0, fa, 0.0],
            [0.88, 0.84, 0.88],
            [1.0, 1.0, 1.0],
            0.0,
            1.8,
            false,
        );
    }

    // --- 12. Gnarled Cliff Trees (`06_gnarled_cliff_tree`) & Moss Cushions (`21`) ---
    for &(tx, tz, yaw_deg, sc) in &[
        (34.5_f32, 23.8_f32, -25.0_f32, 1.08_f32),
        (43.8, 25.5, 42.0, 0.96),
        (-10.5, 28.8, 18.0, 1.12),
        (14.5, -4.8, -42.0, 1.06),
        (-22.5, -29.8, 24.0, 1.06),
        (10.2, -56.4, -18.0, 1.12),
    ] {
        push(
            PropKind::CliffTree,
            [tx, terrain(tx, tz) - 1.12 * sc, tz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            5.5,
            false,
        );
    }
    push(
        PropKind::Flagstone,
        [ROOT_HOLLOW_POS.0, terrain(ROOT_HOLLOW_POS.0, ROOT_HOLLOW_POS.1) - 0.06, ROOT_HOLLOW_POS.1],
        [0.0, 0.42, 0.0],
        [0.86, 0.72, 0.76],
        [0.95, 0.97, 0.94],
        0.0,
        1.8,
        true,
    );
    for &(mx, mz, yaw_deg, sc) in &[
        (ROOT_HOLLOW_POS.0 - 1.6, ROOT_HOLLOW_POS.1 - 0.8, 24.0_f32, 0.92_f32),
        (ROOT_HOLLOW_POS.0 + 1.5, ROOT_HOLLOW_POS.1 - 1.1, -48.0, 0.88),
        (VINE_POS.0, VINE_POS.1, 15.0, 0.82),
        (39.2, 26.2, -30.0, 0.78),
    ] {
        push(
            PropKind::MossVines,
            [mx, terrain(mx, mz) - 0.28 * sc, mz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            2.2,
            false,
        );
    }

    // --- 13. Sculpted Tripo Velvet-Moss Boulders (`07`) ---
    for &(bx, bz, y_off, yaw_deg, sx, sy, sz) in &[
        (61.5_f32, 39.0_f32, -0.10_f32, 28.0_f32, 1.05_f32, 0.95_f32, 1.00_f32),
        (46.2, 30.8, -0.08, -22.0, 0.72, 0.64, 0.68),
        (33.0, 35.5, -0.10, 48.0, 1.00, 0.88, 0.96),
        (-13.5, 29.0, -0.10, -40.0, 1.05, 0.92, 0.98),
        (-19.8, 15.2, WATER_LEVEL - 0.22 - terrain(-19.8, 15.2), 18.0, 0.74, 0.64, 0.70),
        (-11.4, 12.6, WATER_LEVEL - 0.22 - terrain(-11.4, 12.6), -35.0, 0.70, 0.60, 0.68),
        (16.8, 4.4, Z4_WATER_LEVEL - 0.22 - terrain(16.8, 4.4), 52.0, 0.76, 0.66, 0.72),
        (-14.6, -8.8, B4_WATER_LEVEL - 0.20 - terrain(-14.6, -8.8), -15.0, 0.72, 0.62, 0.70),
        (23.5, -18.5, -0.10, 12.0, 0.98, 0.88, 0.94),
        (-28.0, -17.5, -0.10, -64.0, 1.08, 0.96, 1.02),
        (SW_COVE_CENTER.0 - 2.6, SW_COVE_CENTER.1 + 1.2, -0.10, 30.0, 0.88, 0.80, 0.84),
        (-8.6, -49.2, -0.16, -28.0, 0.92, 0.82, 0.88),
        (UPPER_POOL_X - 3.2, UPPER_POOL_Z + 1.2, -0.08, 40.0, 0.76, 0.68, 0.72),
        (UPPER_POOL_X + 3.0, UPPER_POOL_Z - 1.0, -0.08, -24.0, 0.80, 0.70, 0.76),
    ] {
        push(
            PropKind::MossyBoulder,
            [bx, terrain(bx, bz) + y_off, bz],
            [0.0, yaw_deg.to_radians(), 0.0],
            [sx, sy, sz],
            [1.0, 1.0, 1.0],
            0.0,
            2.6,
            false,
        );
    }

    list
}

/// Global cached WPE-resolved Chapter 1 layout (grounded + depenetrated + solid collider table).
pub fn ch1_layout() -> &'static ResolvedLayout {
    static LAYOUT: OnceLock<ResolvedLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        let mut placements = build_raw_ch1_placements();
        let audit = validate_and_fix_placements(&mut placements);
        let solids = extract_runtime_solids(&placements);
        ResolvedLayout {
            placements,
            solids,
            audit,
        }
    })
}

/// Walkable upper deck height from WPE static solids (EarthCliff grassy top, VineRaft, SoilTile,
/// HollowTrough, MossVines, MossyBoulder) when `foot_y` clears the step lip (`>= top_y - 0.26`) or
/// the deck is a low step-up pad (`top_y - terrain <= 0.34`).
pub fn static_deck_floor(x: f32, z: f32, foot_y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for c in &ch1_layout().solids {
        if !c.walkable_top {
            continue;
        }
        let margin = if c.step_up { 0.14 } else { 0.06 };
        if !c.contains_xz(x, z, margin) {
            continue;
        }
        if c.step_up || foot_y >= c.top_y - 0.26 {
            best = Some(best.map_or(c.top_y, |cur| cur.max(c.top_y)));
        }
    }
    best
}

/// Resolve horizontal circular penetration against all WPE static solids (cylinders AND rotated OBBs:
/// EarthCliff, MossVines, HollowTrough, trees, boulders, monoliths, chimes, grotto walls, wet fissure,
/// waterwheel). When `restitution > 0`, reflects velocity elastically!
pub fn depenetrate_against_solids(
    x: &mut f32,
    z: &mut f32,
    vx: &mut f32,
    vz: &mut f32,
    foot_y: f32,
    body_h: f32,
    radius: f32,
    restitution: f32,
    include_lamps_and_gate: bool,
) -> bool {
    let mut hit = false;
    let resolve_circle = |x: &mut f32, z: &mut f32, vx: &mut f32, vz: &mut f32, cx: f32, cz: f32, cr: f32, e: f32| -> bool {
        let dx = *x - cx;
        let dz = *z - cz;
        let d = dx.hypot(dz);
        let min_d = cr + radius;
        if d >= min_d {
            return false;
        }
        let (nx, nz) = if d > 0.00005 { (dx / d, dz / d) } else { (0.0, 1.0) };
        *x = cx + nx * min_d;
        *z = cz + nz * min_d;
        let vn = *vx * nx + *vz * nz;
        if vn < 0.0 {
            let factor = 1.0 + e;
            *vx -= factor * vn * nx;
            *vz -= factor * vn * nz;
        }
        true
    };

    let resolve_obb = |x: &mut f32, z: &mut f32, vx: &mut f32, vz: &mut f32, cx: f32, cz: f32, hx: f32, hz: f32, yaw: f32, e: f32| -> bool {
        let (lx, lz) = rotate_y(*x - cx, *z - cz, -yaw);
        let qx = lx.clamp(-hx, hx);
        let qz = lz.clamp(-hz, hz);
        let dx = lx - qx;
        let dz = lz - qz;
        let d = dx.hypot(dz);
        let (new_lx, new_lz, nlx, nlz) = if d > 0.00005 {
            if d >= radius {
                return false;
            }
            let nx = dx / d;
            let nz = dz / d;
            (qx + nx * radius, qz + nz * radius, nx, nz)
        } else {
            // Center is strictly inside the OBB — push out through the nearest side face!
            let pen_x = hx - lx.abs();
            let pen_z = hz - lz.abs();
            if pen_x < pen_z {
                let s = if lx >= 0.0 { 1.0 } else { -1.0 };
                (s * (hx + radius), lz, s, 0.0)
            } else {
                let s = if lz >= 0.0 { 1.0 } else { -1.0 };
                (lx, s * (hz + radius), 0.0, s)
            }
        };
        let (wx, wz) = rotate_y(new_lx, new_lz, yaw);
        let (nx, nz) = rotate_y(nlx, nlz, yaw);
        *x = cx + wx;
        *z = cz + wz;
        let vn = *vx * nx + *vz * nz;
        if vn < 0.0 {
            let factor = 1.0 + e;
            *vx -= factor * vn * nx;
            *vz -= factor * vn * nz;
        }
        true
    };

    for c in &ch1_layout().solids {
        // Low step-up walkable decks (VineRaft / SoilTile) let player board cleanly onto the top.
        if c.step_up {
            continue;
        }
        // If entity clears the walkable top lip, don't push it off sideways!
        let top_clearance = if c.walkable_top { 0.22 } else { 0.05 };
        if foot_y + body_h <= c.base_y + 0.06 || foot_y >= c.top_y - top_clearance {
            continue;
        }
        let surface_e = if restitution > 0.0 {
            (restitution * (0.75 + 0.5 * c.material.props().restitution)).clamp(0.15, 0.90)
        } else {
            0.0
        };
        let collided = match c.shape {
            SolidShape::Cylinder { radius: cr } => resolve_circle(x, z, vx, vz, c.x, c.z, cr, surface_e),
            SolidShape::Obb { hx, hz, yaw } => resolve_obb(x, z, vx, vz, c.x, c.z, hx, hz, yaw, surface_e),
        };
        if collided {
            hit = true;
        }
    }

    if include_lamps_and_gate {
        let map = scene();
        for lamp in map.lamps {
            let ly = terrain(lamp.x, lamp.z);
            if foot_y < ly + 1.65 && foot_y + body_h > ly {
                if resolve_circle(x, z, vx, vz, lamp.x, lamp.z, LAMP_BASE, restitution) {
                    hit = true;
                }
            }
        }
        let gy = map.gate_base();
        if foot_y < gy + 2.8 && foot_y + body_h > gy {
            for u in [-POST, POST] {
                let (px, pz) = map.gate.world(u, 0.0);
                if resolve_circle(x, z, vx, vz, px, pz, POST_BASE, restitution) {
                    hit = true;
                }
            }
        }
        for b in &map.stones {
            if !b.paving && foot_y < b.top - 0.04 {
                if resolve_circle(x, z, vx, vz, b.pose.x, b.pose.z, b.size[0] * 0.85, restitution) {
                    hit = true;
                }
            }
        }
    }
    hit
}

// ============================================================================
// 6. Two-Phase Elastic Bounce-Cap Mushroom Physics (`ElasticPadState`)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BouncePhase {
    Idle,
    Compressing(f32),
    Rebounding(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct ElasticPadState {
    pub phase: BouncePhase,
    /// Expanding spore bounce ring age (`0.0` inactive, `0.0..1.0` active).
    pub ring_age: f32,
}

impl Default for ElasticPadState {
    fn default() -> Self {
        Self {
            phase: BouncePhase::Idle,
            ring_age: 0.0,
        }
    }
}

impl ElasticPadState {
    /// Returns `(scale_xz_mult, scale_y_mult)` for unmistakable squash -> launch -> damped wobble!
    pub fn scale_factors(&self) -> (f32, f32) {
        match self.phase {
            BouncePhase::Idle => (1.0, 1.0),
            BouncePhase::Compressing(t) => {
                let u = (t / MUSHROOM_COMPRESS_SECS).clamp(0.0, 1.0);
                let dip = (u * FRAC_PI_2).sin();
                let sy = 1.0 - 0.44 * dip; // compresses deeply to 56% height!
                let sxz = 1.0 + 0.34 * dip; // bulges 34% wider under hero's weight!
                (sxz, sy)
            }
            BouncePhase::Rebounding(t) => {
                let snap = (-13.0 * t).exp() * 0.36;
                let osc = (-5.2 * t).exp() * (t * 25.0).sin() * 0.30;
                let sy = (1.0 + snap + osc).clamp(0.68, 1.40);
                let sxz = (1.0 - 0.50 * (sy - 1.0)).clamp(0.76, 1.28);
                (sxz, sy)
            }
        }
    }

    /// Exact top surface height of the bounce-cap mushroom at `(mx, mz)` matching the visual mesh!
    pub fn cap_top_y(&self, mx: f32, mz: f32) -> f32 {
        let (_, sy_mult) = self.scale_factors();
        terrain(mx, mz) - MUSHROOM_EMBED_M + MUSHROOM_BASE_SCALE_Y * MUSHROOM_LOCAL_CAP_Y * sy_mult
    }

    pub fn is_compressing(&self) -> bool {
        matches!(self.phase, BouncePhase::Compressing(_))
    }

    /// Start elastic compression when hero steps/lands on the cap.
    pub fn begin_compress(&mut self) -> bool {
        match self.phase {
            BouncePhase::Idle => {
                self.phase = BouncePhase::Compressing(0.0);
                true
            }
            // Allow immediate re-bounce once past the initial launch overshoot
            BouncePhase::Rebounding(t) if t > 0.24 => {
                self.phase = BouncePhase::Compressing(0.0);
                true
            }
            _ => false,
        }
    }

    /// Advance mushroom timer. Returns `true` on the exact frame compression finishes and should launch!
    pub fn step(&mut self, dt: f32, early_release: bool) -> bool {
        if self.ring_age > 0.0 {
            self.ring_age += dt * 1.9;
            if self.ring_age >= 1.0 {
                self.ring_age = 0.0;
            }
        }
        match self.phase {
            BouncePhase::Idle => false,
            BouncePhase::Compressing(t) => {
                let next = t + dt;
                if next >= MUSHROOM_COMPRESS_SECS || early_release {
                    self.phase = BouncePhase::Rebounding(0.0);
                    self.ring_age = 0.01;
                    true
                } else {
                    self.phase = BouncePhase::Compressing(next);
                    false
                }
            }
            BouncePhase::Rebounding(t) => {
                let next = t + dt;
                if next >= MUSHROOM_REBOUND_SECS {
                    self.phase = BouncePhase::Idle;
                } else {
                    self.phase = BouncePhase::Rebounding(next);
                }
                false
            }
        }
    }
}

// ============================================================================
// 7. Dynamic WPE Body (`WpeBody`) — Floaty Bouncy Flower Buds & Persistent Entities
// ============================================================================

/// Persistent physical body governed by WPE gravity, air drag, elastic bounce, water buoyancy,
/// and anti-clipping solid collision. Settles cleanly on the map and NEVER vanishes!
#[derive(Clone, Copy, Debug)]
pub struct WpeBody {
    /// True once displaced/launched from its initial spawn spot.
    pub active: bool,
    /// True once the body has bounced, decelerated, and come to rest on the map (still visible!).
    pub settled: bool,
    /// True while actively flying, bouncing, or sliding.
    pub in_flight: bool,
    pub material: WpeMaterialId,
    pub radius: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub age: f32,
    pub settle_timer: f32,
    pub bounce_count: u32,
    pub bounce_squash: f32,
    pub spin: f32,
    pub floating_on_water: bool,
    /// Set to `true` on the frame the body transitions into `settled` (triggers disk persistence).
    pub just_settled: bool,
}

impl WpeBody {
    pub const fn new(material: WpeMaterialId, radius: f32) -> Self {
        Self {
            active: false,
            settled: false,
            in_flight: false,
            material,
            radius,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
            age: 0.0,
            settle_timer: 0.0,
            bounce_count: 0,
            bounce_squash: 0.0,
            spin: 0.0,
            floating_on_water: false,
            just_settled: false,
        }
    }

    pub fn launch(&mut self, from: (f32, f32, f32), vel: (f32, f32, f32)) {
        self.active = true;
        self.settled = false;
        self.in_flight = true;
        self.x = from.0;
        self.y = from.1;
        self.z = from.2;
        self.vx = vel.0;
        self.vy = vel.1;
        self.vz = vel.2;
        self.age = 0.0;
        self.settle_timer = 0.0;
        self.bounce_squash = 0.55;
        self.floating_on_water = false;
        self.just_settled = false;
    }

    pub fn can_rebump(&self) -> bool {
        self.active && (self.settled || self.age > 0.32)
    }

    /// Integrate WPE gravity, aerodynamic drag/flutter, water buoyancy, terrain bounce,
    /// canyon containment, solid-prop depenetration, and gradual settle.
    pub fn step(&mut self, dt: f32, wind: [f32; 2]) {
        self.just_settled = false;
        self.bounce_squash = (self.bounce_squash - dt * 4.2).max(0.0);

        if !self.active || !self.in_flight {
            if self.active && self.floating_on_water {
                if let Some(wl) = water_level_at(self.x, self.z) {
                    self.age += dt;
                    self.y = wl + self.radius * 0.30 + (self.age * 2.6).sin() * 0.03;
                }
            }
            return;
        }

        let mat = self.material.props();
        let steps = (dt * 120.0).ceil().max(1.0) as u32;
        let sub_dt = dt / steps as f32;

        for _ in 0..steps {
            self.age += sub_dt;

            // 1. Effective gravity & airy aerodynamic drag (light floaty feel for FloralBud / SporePuff!)
            let g_eff = GRAVITY * mat.gravity_scale;
            self.vy -= g_eff * sub_dt;

            // Scale linear drag by air-density / material-density ratio for realistic light vs heavy feel
            let air_ratio = (AIR_DENSITY / 1.225).max(0.5);
            let drag_h = (-(mat.air_drag * air_ratio) * sub_dt).exp();
            self.vx *= drag_h;
            self.vz *= drag_h;
            if self.vy < 0.0 {
                // Extra gentle terminal-velocity drag on descent gives unmistakable "轻飘飘" hangtime!
                let fall_drag = (-(mat.air_drag * air_ratio * 1.15) * sub_dt).exp();
                self.vy *= fall_drag;
            } else {
                let rise_drag = (-(mat.air_drag * air_ratio * 0.45) * sub_dt).exp();
                self.vy *= rise_drag;
            }

            if mat.wind_susceptible {
                // Subtle airy flutter + breeze coupling while airborne
                let flutter = (self.age * 5.2).sin() * 0.35 * (1.0 - mat.concentration);
                self.vx += (wind[0] * 0.55 + flutter) * sub_dt;
                self.vz += (wind[1] * 0.55 - flutter * 0.7) * sub_dt;
            }

            // 2. Integrate position & spin
            self.x += self.vx * sub_dt;
            self.z += self.vz * sub_dt;
            self.y += self.vy * sub_dt;
            let h_spd = self.vx.hypot(self.vz);
            self.spin += h_spd * sub_dt / self.radius.max(0.15);

            // 3. World boundary reflection (never exits playable world!)
            let margin = 1.2;
            if self.x < WORLD_MIN_X + margin {
                self.x = WORLD_MIN_X + margin;
                self.vx = self.vx.abs() * mat.restitution.min(0.85);
            } else if self.x > WORLD_MAX_X - margin {
                self.x = WORLD_MAX_X - margin;
                self.vx = -self.vx.abs() * mat.restitution.min(0.85);
            }
            if self.z < WORLD_MIN_Z + margin {
                self.z = WORLD_MIN_Z + margin;
                self.vz = self.vz.abs() * mat.restitution.min(0.85);
            } else if self.z > WORLD_MAX_Z - margin {
                self.z = WORLD_MAX_Z - margin;
                self.vz = -self.vz.abs() * mat.restitution.min(0.85);
            }

            // 4. Keep dynamic bodies inside playable valley corridors (reflect gently off outer canyon cliffs)
            let clear = corridor_clearance(self.x, self.z);
            if clear > 1.8 {
                let (gx, gz, gmag) = terrain_gradient(self.x, self.z);
                if gmag > 0.25 {
                    // Normal pointing downhill back into the valley
                    let (nx, nz) = (-gx / gmag, -gz / gmag);
                    let vn = self.vx * nx + self.vz * nz;
                    if vn < 0.0 {
                        let e = mat.restitution.min(0.85);
                        self.vx -= (1.0 + e) * vn * nx;
                        self.vz -= (1.0 + e) * vn * nz;
                        self.x += nx * 0.06;
                        self.z += nz * 0.06;
                        self.bounce_squash = self.bounce_squash.max(0.45);
                    }
                }
            }

            // 5. Anti-clipping elastic bounce against all WPE solid props (trees, boulders, lanterns, arch jambs)
            if depenetrate_against_solids(
                &mut self.x,
                &mut self.z,
                &mut self.vx,
                &mut self.vz,
                self.y - self.radius,
                self.radius * 2.0,
                self.radius,
                mat.restitution.min(0.85),
                true,
            ) {
                self.bounce_count += 1;
                self.bounce_squash = self.bounce_squash.max(0.60);
            }

            // 6. Water buoyancy for low-density materials (`density < WATER_DENSITY`)
            self.floating_on_water = false;
            if mat.floats_on_water() {
                if let Some(wl) = water_level_at(self.x, self.z) {
                    let water_rest_y = wl + self.radius * 0.30;
                    if self.y <= water_rest_y {
                        if self.vy < -0.55 {
                            self.vy = -self.vy * (mat.restitution * 0.45);
                            self.bounce_count += 1;
                            self.bounce_squash = self.bounce_squash.max(0.45);
                        } else {
                            self.vy *= (-6.0 * sub_dt).exp();
                        }
                        self.y = water_rest_y;
                        let wdrag = (-2.6 * sub_dt).exp();
                        self.vx *= wdrag;
                        self.vz *= wdrag;
                        self.floating_on_water = true;
                    }
                }
            }

            // 7. Ground & walkable-deck elastic bounce, slope rolling, and friction settle (ZERO underground/deck clipping!)
            let base_floor = scene().floor(self.x, self.z);
            let deck = static_deck_floor(self.x, self.z, self.y - self.radius);
            let ground_y = deck.map_or(base_floor, |d| base_floor.max(d));
            let min_y = ground_y + self.radius;
            let on_ground = self.y <= min_y + 0.004;
            if self.y <= min_y {
                self.y = min_y;
                let (nx, ny, nz) = terrain_normal(self.x, self.z);
                let vn = self.vx * nx + self.vy * ny + self.vz * nz;
                if vn < -0.45 {
                    let e = mat.restitution.min(0.88);
                    self.vx -= (1.0 + e) * vn * nx;
                    self.vy -= (1.0 + e) * vn * ny;
                    self.vz -= (1.0 + e) * vn * nz;
                    // Gentle tangential energy loss on each bounce
                    self.vx *= 0.88;
                    self.vz *= 0.88;
                    self.bounce_count += 1;
                    self.bounce_squash = self.bounce_squash.max((vn.abs() * 0.18).clamp(0.28, 0.92));
                } else {
                    self.vy = self.vy.max(0.0);
                    let gf = (-mat.friction * sub_dt).exp();
                    self.vx *= gf;
                    self.vz *= gf;
                }
            }

            // 8. Check for gradual settle -> permanently rests at final map position!
            let total_spd = (self.vx * self.vx + self.vy * self.vy + self.vz * self.vz).sqrt();
            if (on_ground || self.floating_on_water) && total_spd < SETTLE_SPEED_MPS {
                self.settle_timer += sub_dt;
                if self.settle_timer >= SETTLE_HOLD_SECS {
                    self.vx = 0.0;
                    self.vy = 0.0;
                    self.vz = 0.0;
                    if !self.floating_on_water {
                        let base_f = scene().floor(self.x, self.z);
                        let deck_f = static_deck_floor(self.x, self.z, self.y - self.radius);
                        self.y = deck_f.map_or(base_f, |d| base_f.max(d)) + self.radius;
                    }
                    self.in_flight = false;
                    self.settled = true;
                    self.just_settled = true;
                    break;
                }
            } else {
                self.settle_timer = 0.0;
            }
        }
    }
}

// ============================================================================
// 8. Mandatory WPE Unit Test Suite (`./scripts/dev.sh test` — Headless CI Gate!)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encounters::{BRITTLE_POD_POS, MUSHROOMS};
    use crate::input::ActionInput;
    use crate::physics::Environment;
    use crate::save::Save;
    use crate::scene::LANTERN_POS;
    use crate::sim::Hero;
    use crate::story::Story;
    use std::path::Path;

    #[test]
    fn all_28_tripo_props_have_valid_wpe_specs_and_match_catalog() {
        assert_eq!(PROP_PHYSICS.len(), PROP_COUNT);
        for (i, spec) in PROP_PHYSICS.iter().enumerate() {
            assert_eq!(spec.kind as usize, i, "PROP_PHYSICS index mismatch for {:?}", spec.kind);
            assert!(
                spec.bounds_m.iter().all(|&b| b.is_finite() && b > 0.02),
                "invalid bounds_m for {:?}",
                spec.kind
            );
            let mat = spec.material.props();
            assert!(mat.density > 0.0 && mat.density.is_finite());
            assert!((0.0..=1.0).contains(&mat.concentration));
            assert!(mat.gravity_scale > 0.0 && mat.gravity_scale <= 2.0);
            assert!(mat.restitution >= 0.0 && mat.restitution <= 1.6);
            assert!(mat.friction >= 0.0 && mat.air_drag >= 0.0);
        }

        // Verify every visual material in `assets/scene/materials.json` maps to a WPE physical material,
        // and every Tripo prop in `PROP_PHYSICS` is registered in `assets/scene/catalog.json`!
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mat_json = std::fs::read_to_string(manifest.join("assets/scene/materials.json"))
            .expect("assets/scene/materials.json must exist");
        for line in mat_json.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("\"id\": \"") {
                if let Some(id) = rest.strip_suffix("\",") {
                    assert!(
                        material_for_visual_id(id).is_some(),
                        "materials.json visual id `{id}` is missing from wpe::material_for_visual_id — update wpe.rs & docs/WPE.md!"
                    );
                }
            }
        }
        let cat_json = std::fs::read_to_string(manifest.join("assets/scene/catalog.json"))
            .expect("assets/scene/catalog.json must exist");
        let props_dir = manifest.join("assets/scene/props");
        for spec in &PROP_PHYSICS {
            let needle = format!("\"id\": \"{}\"", spec.catalog_id);
            assert!(
                cat_json.contains(&needle),
                "Prop {:?} ({}) missing from assets/scene/catalog.json",
                spec.kind,
                spec.catalog_id
            );
            assert!(
                props_dir.join(spec.glb).is_file(),
                "Prop {:?} GLB `{}` missing from assets/scene/props/",
                spec.kind,
                spec.glb
            );
            if let GroundingRule::BridgeSpan { embed } = spec.grounding {
                assert!(embed >= 0.08, "BridgeSpan {:?} must declare embed >= 0.08m", spec.kind);
            }
        }
    }

    #[test]
    fn chemistry_rules_and_material_properties_are_consistent() {
        let all = [
            WpeMaterialId::Stone,
            WpeMaterialId::WoodBark,
            WpeMaterialId::MeadowSoil,
            WpeMaterialId::VelvetMoss,
            WpeMaterialId::SoftFoliage,
            WpeMaterialId::BounceMushroom,
            WpeMaterialId::FloralBud,
            WpeMaterialId::SporePuff,
            WpeMaterialId::ChitinShell,
            WpeMaterialId::MossCritter,
            WpeMaterialId::SpringWater,
            WpeMaterialId::OriginInk,
        ];
        for id in all {
            let m = id.props();
            assert_eq!(m.id, id);
            assert!(m.density > 0.0);
        }
        let stone = WpeMaterialId::Stone.props();
        assert!(!stone.flammable && !stone.absorbs_water && stone.conducts_resonance && !stone.trampleable);
        assert!(!stone.floats_on_water());

        let wood = WpeMaterialId::WoodBark.props();
        assert!(wood.flammable && wood.floats_on_water());

        let bud = WpeMaterialId::FloralBud.props();
        assert!(bud.floats_on_water() && bud.wind_susceptible && bud.gravity_scale < 0.45 && bud.restitution >= 0.65);

        let shroom = WpeMaterialId::BounceMushroom.props();
        assert!(shroom.restitution > 1.1 && shroom.absorbs_water);

        let foliage = WpeMaterialId::SoftFoliage.props();
        assert!(foliage.trampleable && foliage.wind_susceptible && foliage.flammable);
    }

    #[test]
    fn all_ch1_static_props_and_tree_roots_are_grounded_without_floating() {
        let layout = ch1_layout();
        assert_eq!(
            layout.audit.remaining_floating, 0,
            "WPE found {} floating static props after grounding: {:?}",
            layout.audit.remaining_floating, layout.audit.notes
        );

        let mut cliff_trees = 0;
        let mut canopy_trees = 0;
        for (idx, p) in layout.placements.iter().enumerate() {
            let gap = floating_gap(p);
            assert!(
                gap <= MAX_FLOAT_GAP_M,
                "Prop #{idx} {:?} at ({:.2}, {:.2}, {:.2}) floats by {:.3}m (max {:.3}m)",
                p.kind,
                p.x,
                p.y,
                p.z,
                gap,
                MAX_FLOAT_GAP_M
            );
            if p.kind == PropKind::CliffTree {
                cliff_trees += 1;
            } else if p.kind == PropKind::CanopyTree {
                canopy_trees += 1;
            }
        }
        assert!(cliff_trees >= 7, "expected all 7 CliffTree instances audited, got {cliff_trees}");
        assert!(canopy_trees >= 17, "expected all 17 CanopyTree instances audited, got {canopy_trees}");

        // Verify ALL Branch 3 procedural root arches in `shrine.rs` embed BOTH ends underground!
        for (i, arch) in ROOT_ARCHES.iter().enumerate() {
            let ya = terrain(arch.ax, arch.az) - arch.a_embed;
            let yb = terrain(arch.bx, arch.bz) - arch.b_embed;
            assert!(
                ya <= terrain(arch.ax, arch.az) - 0.12,
                "Root arch #{i} start end floats at y={ya:.3} vs terrain={:.3}",
                terrain(arch.ax, arch.az)
            );
            assert!(
                yb <= terrain(arch.bx, arch.bz) - 0.12,
                "Root arch #{i} target end floats at y={yb:.3} vs terrain={:.3}",
                terrain(arch.bx, arch.bz)
            );
        }
    }

    #[test]
    fn wpe_auto_detects_and_fixes_floating_roots_and_solid_clipping() {
        // 1. Reproduce the exact original floating CliffTree bug (`terrain - 0.16` with 0.94m trunk collar!)
        let tx = RING_CENTER.0 + 4.4;
        let tz = RING_CENTER.1 - 4.0;
        let floating_tree = PropPlacement {
            kind: PropKind::CliffTree,
            x: tx,
            y: terrain(tx, tz) - 0.16, // OLD buggy placement that made roots float ~0.83m in mid-air!
            z: tz,
            rot: [0.0, 0.48, 0.0],
            scale: [1.08, 1.08, 1.08],
            tint: [1.0, 1.0, 1.0],
            moss: 0.0,
            cull_radius: 5.5,
            pinned: false,
        };
        assert!(
            floating_gap(&floating_tree) > 0.70,
            "WPE must detect the old CliffTree placement as severely floating (got {:.3}m)",
            floating_gap(&floating_tree)
        );

        // 2. Inject two severely interpenetrating solid MossyBoulders right on top of each other!
        let b1 = PropPlacement {
            kind: PropKind::MossyBoulder,
            x: RING_CENTER.0 - 3.2,
            y: terrain(RING_CENTER.0 - 3.2, RING_CENTER.1) + 0.50, // also floating!
            z: RING_CENTER.1,
            rot: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            tint: [1.0, 1.0, 1.0],
            moss: 0.0,
            cull_radius: 2.2,
            pinned: false,
        };
        let b2 = PropPlacement {
            kind: PropKind::MossyBoulder,
            x: RING_CENTER.0 - 3.0, // only 0.20m apart for two 0.62m radius boulders -> 1.04m clipping!
            y: terrain(RING_CENTER.0 - 3.0, RING_CENTER.1) - 0.10,
            z: RING_CENTER.1,
            rot: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            tint: [1.0, 1.0, 1.0],
            moss: 0.0,
            cull_radius: 2.2,
            pinned: false,
        };

        let mut test_scene = vec![floating_tree, b1, b2];
        let report = validate_and_fix_placements(&mut test_scene);
        assert!(report.floating_fixed >= 2, "WPE should detect and fix both floating props: {report:?}");
        assert!(report.clipping_fixed >= 1, "WPE should detect and separate clipping boulders: {report:?}");
        assert_eq!(report.remaining_floating, 0, "Zero floating props should remain: {report:?}");
        assert_eq!(report.remaining_clipping, 0, "Zero solid clipping should remain: {report:?}");
        assert!(
            floating_gap(&test_scene[0]) <= 0.0,
            "Repaired CliffTree must be strictly grounded: gap={:.3}",
            floating_gap(&test_scene[0])
        );
        let sep = (test_scene[1].x - test_scene[2].x).hypot(test_scene[1].z - test_scene[2].z);
        assert!(
            sep >= 1.20,
            "Repaired boulders must be separated by at least 2 * 0.62m, got {sep:.3}m"
        );
    }

    #[test]
    fn resolved_ch1_layout_has_zero_clipping_and_clear_corridors() {
        let layout = ch1_layout();
        assert_eq!(
            layout.audit.remaining_clipping, 0,
            "Ch1 resolved layout must have zero solid-solid clipping: {:?}",
            layout.audit.notes
        );

        // Key gameplay spawn, fast-travel, and trigger points must never sit inside a solid collider!
        let mut key_pts: Vec<(&str, f32, f32)> = vec![
            ("RING_CENTER", RING_CENTER.0, RING_CENTER.1),
            ("BRITTLE_POD_POS", BRITTLE_POD_POS.0, BRITTLE_POD_POS.1),
            ("ROOT_HOLLOW_POS", ROOT_HOLLOW_POS.0, ROOT_HOLLOW_POS.1),
            ("SW_COVE_CENTER", SW_COVE_CENTER.0, SW_COVE_CENTER.1),
            ("RESONANCE_PILLAR_POS", RESONANCE_PILLAR_POS.0, RESONANCE_PILLAR_POS.1),
        ];
        for (i, &(lx, lz)) in LANTERN_POS.iter().enumerate() {
            key_pts.push((if i == 0 { "LANTERN_0_SPAWN" } else { "LANTERN_SPAWN" }, lx + 1.1, lz + 0.9));
        }
        for &(label, kx, kz) in &key_pts {
            let ky = terrain(kx, kz);
            for c in &layout.solids {
                if c.step_up {
                    continue;
                }
                if ky + 0.6 <= c.base_y || ky >= c.top_y {
                    continue;
                }
                let sd = c.signed_dist_xz(kx, kz);
                assert!(
                    sd > 0.22,
                    "Solid collider at ({:.2},{:.2}, {:?}) blocks {label} ({kx:.2},{kz:.2}), signed_dist={sd:.2}",
                    c.x,
                    c.z,
                    c.shape
                );
            }
        }
    }

    #[test]
    fn every_rigid_opaque_prop_has_physical_collider_or_deck() {
        // WPE Iron Law: NO rigid/solid opaque prop (Stone, WoodBark, MeadowSoil, VelvetMoss) taller
        // than 0.35m may EVER be misclassified as `SoftFoliage` (which caused EarthCliff clipping!).
        for spec in &PROP_PHYSICS {
            let rigid_mat = matches!(
                spec.material,
                WpeMaterialId::Stone | WpeMaterialId::WoodBark | WpeMaterialId::MeadowSoil | WpeMaterialId::VelvetMoss
            );
            let tall = spec.bounds_m[1] > 0.35;
            if rigid_mat && tall {
                assert_ne!(
                    spec.layer,
                    CollisionLayer::SoftFoliage,
                    "Rigid prop {:?} ({}m tall, {:?}) MUST NOT be CollisionLayer::SoftFoliage — assign SolidStatic/WalkableDeck/DynamicBody!",
                    spec.kind,
                    spec.bounds_m[1],
                    spec.material
                );
            }
        }
    }

    #[test]
    fn hero_cannot_clip_into_any_rigid_prop_in_ch1() {
        // Live simulation sweep: walk a Hero directly into EVERY tall rigid static prop in Chapter 1
        // (including all 6 EarthCliff banks, MossVines, HollowTroughs, MossyBoulders, Monoliths,
        // CliffTrees, CanopyTrees, StoneChimes, Lanterns, Waterwheel) and assert ZERO penetration!
        let layout = ch1_layout();
        let mut checked = 0usize;
        for c in &layout.solids {
            if c.step_up {
                continue;
            }
            let ground_c = terrain(c.x, c.z);
            if c.top_y - ground_c < 0.35 {
                continue;
            }
            checked += 1;
            let probe_r = c.approx_radius() + 1.1;
            // Probe from 4 cardinal world directions toward collider center!
            for dir_idx in 0..4 {
                let a = dir_idx as f32 * (TAU * 0.25);
                let sx = c.x + a.cos() * probe_r;
                let sz = c.z + a.sin() * probe_r;
                // Skip starting positions already inside another collider or far off canyon wall
                if corridor_clearance(sx, sz) > 1.2 {
                    continue;
                }
                let mut hero = Hero::new();
                hero.teleport_to(sx, sz);
                let input = ActionInput {
                    move_x: -a.cos(),
                    move_y: -a.sin(),
                    ..Default::default()
                };
                for _ in 0..45 {
                    hero.step(1. / 60., input, |_| {});
                    let sole = hero.floor() + hero.height;
                    // Hero is either standing cleanly ON TOP of a walkable surface, OR strictly OUTSIDE the solid!
                    let on_top = c.walkable_top && sole >= c.top_y - 0.24;
                    if !on_top && sole < c.top_y - 0.06 && sole + 0.55 > c.base_y + 0.08 {
                        let sd = c.signed_dist_xz(hero.x, hero.z);
                        assert!(
                            sd >= hero.radius() - 0.04,
                            "Hero clipped into {:?} solid at ({:.2},{:.2}) from dir #{dir_idx}: hero=({:.2},{:.2}, sole={:.2}, top={:.2}), signed_dist={sd:.3} < radius={:.3}",
                            c.shape,
                            c.x,
                            c.z,
                            hero.x,
                            hero.z,
                            sole,
                            c.top_y,
                            hero.radius()
                        );
                    }
                }
            }
        }
        assert!(checked >= 45, "Expected to sweep >= 45 rigid static colliders in Ch1, checked {checked}");
    }

    #[test]
    fn mushroom_bounce_compresses_launches_high_and_prevents_cap_clipping() {
        let mut env = Environment::new();
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        let (mx, mz) = MUSHROOMS[0];
        let rest_cap_top = story.encounters.shrooms[0].cap_top_y(mx, mz);
        let visual_top = terrain(mx, mz) - MUSHROOM_EMBED_M + MUSHROOM_BASE_SCALE_Y * MUSHROOM_LOCAL_CAP_Y;
        assert!(
            (rest_cap_top - visual_top).abs() < 0.005,
            "Mushroom dynamic floor ({rest_cap_top:.3}) must align strictly with visual cap top ({visual_top:.3}) to prevent clipping"
        );

        // Stand hero directly on the mushroom cap (walking on, zero jump input!)
        hero.teleport_to(mx, mz);
        hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
        assert!(
            (hero.floor() - rest_cap_top).abs() < 0.02,
            "Hero standing on mushroom must stand ON TOP of cap, not clip inside it"
        );

        let mut saw_compression = false;
        let mut min_cap_scale_y = 1.0_f32;
        let mut max_cap_scale_y = 1.0_f32;
        let mut peak_world_y = hero.floor();
        let mut max_vy = 0.0_f32;
        let mut played_boing = false;

        for _ in 0..75 {
            hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
            env.step(1. / 60., &mut hero, ActionInput::default(), |_| {});
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |sfx| {
                if sfx == crate::sound::Sfx::SquishBoing {
                    played_boing = true;
                }
            });
            let (_, sy) = story.encounters.shrooms[0].scale_factors();
            if story.encounters.shrooms[0].is_compressing() {
                saw_compression = true;
            }
            min_cap_scale_y = min_cap_scale_y.min(sy);
            max_cap_scale_y = max_cap_scale_y.max(sy);
            max_vy = max_vy.max(hero.vy);
            peak_world_y = peak_world_y.max(hero.floor() + hero.height);
        }

        assert!(saw_compression, "Standing on mushroom must trigger unmistakable compression phase first");
        assert!(min_cap_scale_y < 0.65, "Mushroom cap must visibly squash down (got min sy={min_cap_scale_y:.2})");
        assert!(max_cap_scale_y > 1.22, "Mushroom cap must visibly overshoot upward on rebound (got max sy={max_cap_scale_y:.2})");
        assert!(played_boing, "Mushroom launch must trigger SquishBoing audio");
        assert!(max_vy >= 8.8, "Mushroom must launch hero with crisp high upward impulse (got vy={max_vy:.2})");
        assert!(
            peak_world_y - rest_cap_top > 1.85,
            "Hero bounce apex above mushroom cap must be unmistakable (got {:.2}m)",
            peak_world_y - rest_cap_top
        );
    }

    #[test]
    fn floral_bud_has_floaty_gravity_bounces_settles_and_never_vanishes() {
        let mut env = Environment::new();
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        // Jump-Bump Zone 1 round flower bud (`BRITTLE_POD_POS`)
        hero.teleport_to(BRITTLE_POD_POS.0 - 0.35, BRITTLE_POD_POS.1 - 0.10);
        hero.height = 0.35;
        hero.vy = 2.0;
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});

        assert!(story.encounters.pod_fly.active, "Floral bud must launch on Jump-Bump");
        assert!(story.encounters.pod_fly.in_flight, "Floral bud must enter flight");
        assert!(!story.encounters.pod_fly.settled);

        let start_x = story.encounters.pod_fly.x;
        let start_z = story.encounters.pod_fly.z;
        let mut max_y = story.encounters.pod_fly.y;
        let mut flight_time = 0.0_f32;

        // Simulate up to 12 seconds of floaty bouncing until it comes naturally to rest on the map!
        for _ in 0..720 {
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
            let bud = &story.encounters.pod_fly;
            if bud.in_flight {
                flight_time += 1. / 60.;
            }
            max_y = max_y.max(bud.y);
            let floor = scene().floor(bud.x, bud.z);
            assert!(
                bud.y >= floor + bud.radius - 0.02 || bud.floating_on_water,
                "Floral bud must never clip underground (y={:.3}, floor={:.3})",
                bud.y,
                floor
            );
            if bud.settled {
                break;
            }
        }

        let bud = story.encounters.pod_fly;
        assert!(bud.settled, "Floral bud must gradually decelerate and settle on the map");
        assert!(bud.active, "Settled floral bud remains displaced & visible on the map (never vanishes!)");
        assert!(
            flight_time > 1.3,
            "Light floral bud should exhibit floaty hangtime > 1.3s (got {flight_time:.2}s)"
        );
        assert!(
            bud.bounce_count >= 2,
            "Bouncy floral bud should bounce at least twice before settling (got {})",
            bud.bounce_count
        );
        let travel = (bud.x - start_x).hypot(bud.z - start_z);
        assert!(travel > 2.0, "Bumped floral bud should travel across the meadow before resting (got {travel:.2}m)");
        assert!(max_y > terrain(start_x, start_z) + 1.5, "Floral bud should lift gracefully into the air");

        // Verify the settled flower bud can be bumped AGAIN from its resting spot!
        let rest_x = bud.x;
        let rest_z = bud.z;
        hero.teleport_to(rest_x - 0.35, rest_z);
        hero.height = 0.30;
        hero.vy = 2.0;
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(
            story.encounters.pod_fly.in_flight && !story.encounters.pod_fly.settled,
            "Player must be able to re-bump the resting floral bud at its new location!"
        );
    }

    #[test]
    fn full_world_interaction_state_round_trips_to_disk() {
        let mut env = Environment::new();
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        // Mutate diverse world interactions: ignite lantern, push boulder, collect pebble,
        // bump & settle round flower bud, break cracked slab, carry prop, move Dewling!
        story.lanterns_lit[0] = true;
        story.lanterns_lit[2] = true;
        story.last_lantern = Some(2);
        story.encounters.ridge_pushed = true;
        story.encounters.ridge_slide = 1.0;
        story.encounters.slab_broken = true;
        story.encounters.pebbles_found[0] = true;
        story.encounters.carried = crate::encounters::CarriedProp::HardwoodWedge;
        story.encounters.wedge_taken = true;
        story.encounters.pod_fly.launch((BRITTLE_POD_POS.0, terrain(BRITTLE_POD_POS.0, BRITTLE_POD_POS.1) + 0.5, BRITTLE_POD_POS.1), (5.2, 4.8, -2.6));
        for _ in 0..600 {
            story.encounters.pod_fly.step(1. / 60., [0.0, 0.0]);
            if story.encounters.pod_fly.settled {
                break;
            }
        }
        assert!(story.encounters.pod_fly.settled);
        let saved_bud = story.encounters.pod_fly;
        hero.teleport_to(43.2, 31.1);

        // Serialize into Save (exact string written to `progress.txt`) and parse back into a clean Save!
        let mut save = Save::default();
        story.write_to_save(&hero, &mut save);
        let serialized = save.serialize_for_test();
        let mut reloaded_save = Save::default();
        reloaded_save.deserialize_for_test(&serialized);

        // Restore into a brand-new Hero + Story and assert EVERY modified world interaction matches!
        let mut hero2 = Hero::new();
        let mut story2 = Story::new();
        story2.restore_from_save(&reloaded_save, Some(&mut hero2));

        assert!(story2.opening_done);
        assert!(story2.lanterns_lit[0] && !story2.lanterns_lit[1] && story2.lanterns_lit[2]);
        assert_eq!(story2.last_lantern, Some(2));
        assert!(story2.encounters.ridge_pushed && (story2.encounters.ridge_slide - 1.0).abs() < 0.01);
        assert!(story2.encounters.slab_broken);
        assert!(story2.encounters.pebbles_found[0] && !story2.encounters.pebbles_found[1]);
        assert_eq!(story2.encounters.carried, crate::encounters::CarriedProp::HardwoodWedge);
        assert!(story2.encounters.wedge_taken);

        let restored_bud = story2.encounters.pod_fly;
        assert!(restored_bud.active && restored_bud.settled);
        assert!((restored_bud.x - saved_bud.x).abs() < 0.01);
        assert!((restored_bud.y - saved_bud.y).abs() < 0.01);
        assert!((restored_bud.z - saved_bud.z).abs() < 0.01);
        assert!((hero2.x - 43.2).abs() < 0.02 && (hero2.z - 31.1).abs() < 0.02);

        // Ensure simulation steps cleanly after restore with zero NaN or drift
        story2.step(1. / 60., &mut hero2, &mut env, false, None, &mut |_| {});
        assert!(story2.encounters.pod_fly.x.is_finite() && story2.encounters.pod_fly.y.is_finite());
    }
}
