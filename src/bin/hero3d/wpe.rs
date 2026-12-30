//! Elements World Physics Engine (WPE) — Single source of truth for:
//! 1. Physical materials (density, concentration/viscosity, gravity scale, restitution, friction,
//!    air drag, water buoyancy, and Zelda-style elemental chemistry flags);
//! 2. Collision layers & response rules;
//! 3. Complete physics registry of all Tripo models and their moving parts + grounding anchor profiles;
//! 4. Automatic static layout grounding & solid-solid depenetration (auto-detect & auto-fix
//!    floating tree roots, floating props, and interpenetration/clipping);
//! 5. Unified runtime solid collider table & circle depenetration for Hero and dynamic bodies;
//! 6. Two-phase elastic Bounce-Cap Mushroom simulation (`ElasticPadState`);
//! 7. Floaty, bouncy, persistent dynamic world bodies (`WpeBody`) that settle on the map and
//!    never vanish into thin air;
//! 8. What happens when two moving things meet (`contact`), are thrown, blown or bounced. Game code reads the result and
//!    never works out a collision of its own.
//! 9. How land and water lie: how steep a road, a bank and a stream may be, which way and how fast water runs, how it
//!    comes over an edge, and how far rock and water keep from each other. Whatever builds a scene asks here.
//!
//! Full agent-readable specification: `docs/WPE.md`.

use super::{
    chapter::{self, Chapter},
    garden::gorge_land,
    pool::{BODY_AT, MOTHER_DRAFT},
    scene::{
        corridor_clearance, sanctuary_crown_pillar_pos, scene, smooth, terrain, water_level_at, Rng, CURB_HALF_WIDTH, CURB_RADIUS,
        CURB_SEGMENTS, CURB_TOP_Y, LAMP_BASE, POST, POST_BASE, SANCTUARY_POOL, WORLD_MAX_X, WORLD_MAX_Z, WORLD_MIN_X,
        WORLD_MIN_Z,
    },
    scenery,
    world_spec::{world_spec, SurfaceKind, BIOME_FOOTHILL_MAX_Y, CAMERA_SIDE, FLIGHT_HALF, SIGHT_RISE},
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
/// Single bounce launch impulse (11.2² / 38 = 3.30m single apex, + double jump = 4.4m -> clears 3.35..3.55m hard cliffs!).
#[allow(dead_code)]
pub const MUSHROOM_LAUNCH_VY: f32 = 11.2;

// ============================================================================
// 2. Physical Materials & Elemental Chemistry Matrix
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(dead_code)]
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
    /// High-altitude powder/packed mountain snow (>= +82m): low grip & damped first-jump traction.
    PackedSnow,
    /// High-altitude alpine glaze ice (>= +94m & ice ramps): very slick glide & strongly damped first jump.
    GlazeIce,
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
    /// First-jump ground push-off efficiency (`1.0` dry stone/soil, `0.84` snow, `0.76` glaze ice).
    pub jump_traction: f32,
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

pub const fn surface_material_from_kind(kind: SurfaceKind) -> WpeMaterialId {
    match kind {
        SurfaceKind::MeadowSoil => WpeMaterialId::MeadowSoil,
        SurfaceKind::Stone => WpeMaterialId::Stone,
        SurfaceKind::WoodBark => WpeMaterialId::WoodBark,
        SurfaceKind::VelvetMoss => WpeMaterialId::VelvetMoss,
        SurfaceKind::PackedSnow => WpeMaterialId::PackedSnow,
        SurfaceKind::GlazeIce => WpeMaterialId::GlazeIce,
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
                jump_traction: 1.00,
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
                jump_traction: 1.00,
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
                jump_traction: 1.00,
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
                jump_traction: 0.98,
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
                jump_traction: 0.96,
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
                jump_traction: 1.00,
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
                jump_traction: 1.00,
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
                jump_traction: 1.00,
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
                jump_traction: 1.00,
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
                jump_traction: 1.00,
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
                jump_traction: 0.92,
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
                jump_traction: 1.00,
                flammable: false,
                absorbs_water: false,
                conducts_resonance: true,
                wind_susceptible: false,
                trampleable: false,
            },
            Self::PackedSnow => WpeMaterial {
                id: self,
                density: 420.0,
                concentration: 0.52,
                gravity_scale: 1.00,
                restitution: 0.08,
                friction: 0.28,
                air_drag: 0.12,
                jump_traction: 0.84,
                flammable: false,
                absorbs_water: true,
                conducts_resonance: false,
                wind_susceptible: false,
                trampleable: true,
            },
            Self::GlazeIce => WpeMaterial {
                id: self,
                density: 917.0,
                concentration: 0.98,
                gravity_scale: 1.00,
                restitution: 0.22,
                friction: 0.09,
                air_drag: 0.04,
                jump_traction: 0.76,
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
        "wind_cloud_mint" => Some(WpeMaterialId::SporePuff),
        "bamboo_chitin_shell" => Some(WpeMaterialId::ChitinShell),
        "dew_jelly_mantle" => Some(WpeMaterialId::MossCritter),
        "bamboo_honey" | "leaf_support_rib" => Some(WpeMaterialId::WoodBark),
        "dew_leaf_green" => Some(WpeMaterialId::SoftFoliage),
        "spring_moss_pad" => Some(WpeMaterialId::BounceMushroom),
        "dewdrop_bud_white" => Some(WpeMaterialId::FloralBud),
        _ => None,
    }
}

// ============================================================================
// 3. Collision Layers, Grounding Rules & Prop Physics Registry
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
    /// The same for something long: its whole ground plan of `2 hx` by `2 hz`, stretched as it is.
    BoxGrounded { hx: f32, hz: f32, embed: f32 },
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
    /// The two jambs of a natural arch can be at different heights and depths.
    MeshFeet { feet: [[f32; 3]; 2], embed: f32 },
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
    /// The Water Spirit Mother comes in three parts, each of which moves on its own.
    MotherBody = 28,
    MotherSkirt = 29,
    MotherRing = 30,
    WaterSprite = 31,
    SocketCurb = 32,
    CrownPedestal = 33,
    /// The blossom on the pedestal, which turns to gold.
    PedestalBlossom = 34,
    SpriteCrown = 35,
    /// The Mossy Shell-Beetle: head and legs draw back into the shell.
    BeetleShell = 36,
    BeetleHead = 37,
    /// Front left, middle right and rear left; the other three step while these stand.
    BeetleLegsA = 38,
    BeetleLegsB = 39,
    SporeBouncer = 40,
    BurrBud = 41,
    /// One petal, hinged at its root; the bud has five.
    BudPetal = 42,
    /// What the petals and the ball of pollen stand on once they come apart.
    BudSepals = 43,
    BudPollen = 44,
    FrostMushroom = 45,
    /// Three pines for three heights: green, dusted, and snowed in.
    DustedPine = 46,
    Bramble = 47,
    StoneCage = 48,
    SnowPine = 49,
    StairFlight = 50,
    GreenPine = 51,
    CliffButtress = 52,
    ShortcutLog = 53,
    SaddleBridge = 54,
    MossPillar = 55,
    SnowWall = 56,
    SlalomGate = 57,
    SlalomIcicles = 58,
    RootBridge = 59,
    MossDock = 60,
    Cattails = 61,
    SluiceGate = 62,
    SluiceDisc = 63,
    DewRing = 64,
    DewRingDrops = 65,
    Silvergrass = 66,
    RuinWall = 67,
    HedgeShrub = 68,
    ChimePad = 69,
    RootCitadel = 70,
    TwigJam = 71,
    IceCrystal = 72,
    ChimeCapstone = 73,
    TrailStump = 74,
    SnowBoulder = 75,
    WheelForks = 76,
    /// East Mountain rolling Spiky Pinecone Roller (#66).
    PineconeRoller = 77,
    /// East Mountain Wind-Puff Moss Toad (#67).
    WindToad = 78,
    // Wind Gorge. Reused models keep their original discriminants.
    WindMother = 79,
    WindSprite = 80,
    AltarCurb = 81,
    AltarBell = 82,
    BambooBossTurtle = 83,
    DewJellyfish = 84,
    MatriarchJellyfish = 85,
    SnapShrimp = 86,
    SouthCavernArch = 87,
    SkylightCavernArch = 88,
    CornerCavernArch = 89,
    BambooViaduct = 90,
    OverpassArch = 91,
    HorizontalDewLeaf = 92,
    ArchedDewLeaf = 93,
    WaterScoopLeaf = 94,
    CeilingLatch = 95,
    StalactiteChimes = 96,
    BrittleBamboo = 97,
    DiverterDisc = 98,
    WaterLock = 99,
    HydraulicPillar = 100,
    Drawbridge = 101,
    BambooFlume = 102,
    GiantFernBridge = 103,
    ElasticMossPad = 104,
    BananaSail = 105,
    ShaleGate = 106,
    WindChimes = 107,
    HangingChime = 108,
    RotorBasket = 109,
    CounterweightScale = 110,
    BambooRamp = 111,
    Bellflower = 112,
    DewdropBud = 113,
    CairnMarker = 114,
    BambooClump = 115,
    DandelionBug = 116,
}

/// The valley only needs the first part of the registry. Each separate moving piece counts once.
pub const CH1_PROP_COUNT: usize = PropKind::WindMother as usize;
pub const PROP_COUNT: usize = PropKind::DandelionBug as usize + 1;

impl PropKind {
    /// Leaves its place, comes and goes, or never holds still. Some of these kinds stand elsewhere as scenery, too.
    pub fn moves(self) -> bool {
        use PropKind::*;
        // The altar and chime frames stand still. Only the bells hanging from them swing.
        if self as usize >= CH1_PROP_COUNT {
            return !matches!(
                self,
                AltarCurb | SouthCavernArch | SkylightCavernArch | CornerCavernArch | BambooViaduct
                    | OverpassArch | BambooFlume | WindChimes
            );
        }
        let critter = matches!(
            self,
            BeetleShell
                | BeetleHead
                | BeetleLegsA
                | BeetleLegsB
                | SporeBouncer
                | BurrBud
                | BudPetal
                | BudSepals
                | BudPollen
                | PineconeRoller
                | WindToad
        );
        let water = matches!(self, MotherBody | MotherSkirt | MotherRing | WaterSprite | SpriteCrown | DewRing | DewRingDrops);
        let wood = matches!(self, VineRaft | SeesawLog | Waterwheel | Bramble | ShortcutLog | MossDock | TwigJam);
        critter || water || wood || matches!(self, RollingBoulder | StoneCage | MossPillar | SlalomIcicles | SluiceDisc)
    }
}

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
        bounds_m: [1.649, 0.384, 1.646],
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
        bounds_m: [1.575, 1.552, 1.650],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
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
    PropPhysicsSpec {
        kind: PropKind::MotherBody,
        catalog_id: "tripo_29_water_spirit_mother",
        glb: "29_water_spirit_mother.glb",
        bounds_m: [2.07, 3.65, 2.05],
        material: WpeMaterialId::SpringWater,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::WaterFloating { draft: MOTHER_DRAFT - BODY_AT[1] },
        solid_radius: 0.0, // Skirt and body stop Hero at different heights (`extract_runtime_solids`)
        solid_height: 3.45,
    },
    PropPhysicsSpec {
        kind: PropKind::MotherSkirt,
        catalog_id: "tripo_29_water_spirit_mother_skirt",
        glb: "29_water_spirit_mother_skirt.glb",
        bounds_m: [3.06, 0.84, 3.05],
        material: WpeMaterialId::SpringWater,
        layer: CollisionLayer::WaterSurface,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::MotherRing,
        catalog_id: "tripo_29_water_spirit_mother_ring",
        glb: "29_water_spirit_mother_ring.glb",
        bounds_m: [1.38, 0.16, 1.37],
        material: WpeMaterialId::SpringWater,
        layer: CollisionLayer::WaterSurface,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::WaterSprite,
        catalog_id: "tripo_30_water_sprite",
        glb: "30_water_sprite_baby.glb",
        bounds_m: [0.44, 0.78, 0.43],
        material: WpeMaterialId::SpringWater,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::SocketCurb,
        catalog_id: "tripo_39_socket_curb",
        glb: "39_sanctuary_socket_curb.glb",
        bounds_m: [1.45, 0.92, 5.25],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.55, embed: 0.12 },
        solid_radius: 0.0, // A piece of the ring (`SolidShape::Arc`)
        solid_height: 0.88,
    },
    PropPhysicsSpec {
        kind: PropKind::CrownPedestal,
        catalog_id: "tripo_57_crown_pedestal",
        glb: "57_crown_pedestal.glb",
        bounds_m: [0.65, 1.22, 0.65],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.34, embed: 0.10 },
        solid_radius: 0.30,
        solid_height: 1.45,
    },
    PropPhysicsSpec {
        kind: PropKind::PedestalBlossom,
        catalog_id: "tripo_57_crown_pedestal_blossom",
        glb: "57_crown_pedestal_blossom.glb",
        bounds_m: [0.78, 0.24, 0.79],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::SpriteCrown,
        catalog_id: "tripo_58_golden_sprite_crown",
        glb: "58_golden_sprite_crown.glb",
        bounds_m: [0.28, 0.10, 0.24],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BeetleShell,
        catalog_id: "tripo_31_mossy_shell_beetle",
        glb: "31_mossy_shell_beetle.glb",
        bounds_m: [0.896, 0.667, 0.922],
        material: WpeMaterialId::ChitinShell,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BeetleHead,
        catalog_id: "tripo_31_mossy_shell_beetle_head",
        glb: "31_mossy_shell_beetle_head.glb",
        bounds_m: [0.282, 0.316, 0.216],
        material: WpeMaterialId::ChitinShell,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BeetleLegsA,
        catalog_id: "tripo_31_mossy_shell_beetle_legs_a",
        glb: "31_mossy_shell_beetle_legs_a.glb",
        bounds_m: [0.683, 0.219, 0.739],
        material: WpeMaterialId::ChitinShell,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BeetleLegsB,
        catalog_id: "tripo_31_mossy_shell_beetle_legs_b",
        glb: "31_mossy_shell_beetle_legs_b.glb",
        bounds_m: [0.684, 0.218, 0.738],
        material: WpeMaterialId::ChitinShell,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::SporeBouncer,
        catalog_id: "tripo_32_airy_spore_bouncer",
        glb: "32_airy_spore_bouncer.glb",
        bounds_m: [0.974, 1.244, 0.938],
        material: WpeMaterialId::SporePuff,
        layer: CollisionLayer::ElasticBouncer,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BurrBud,
        catalog_id: "tripo_33_floaty_burr_bud",
        glb: "33_floaty_burr_bud.glb",
        bounds_m: [0.798, 0.739, 0.675],
        material: WpeMaterialId::FloralBud,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BudPetal,
        catalog_id: "tripo_33_floaty_burr_bud_petal",
        glb: "33_floaty_burr_bud_petal.glb",
        bounds_m: [0.340, 0.383, 0.129],
        material: WpeMaterialId::FloralBud,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BudSepals,
        catalog_id: "tripo_33_floaty_burr_bud_sepals",
        glb: "33_floaty_burr_bud_sepals.glb",
        bounds_m: [0.798, 0.217, 0.675],
        material: WpeMaterialId::FloralBud,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::BudPollen,
        catalog_id: "tripo_33_floaty_burr_bud_pollen",
        glb: "33_floaty_burr_bud_pollen.glb",
        bounds_m: [0.294, 0.172, 0.298],
        material: WpeMaterialId::FloralBud,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::FrostMushroom,
        catalog_id: "tripo_34_frost_bounce_mushroom",
        glb: "34_frost_bounce_mushroom.glb",
        bounds_m: [1.654, 0.880, 1.654],
        material: WpeMaterialId::BounceMushroom,
        layer: CollisionLayer::ElasticBouncer,
        grounding: GroundingRule::FootprintGrounded { radius: 0.64, embed: 0.08 },
        solid_radius: 0.0,
        solid_height: 1.18,
    },
    PropPhysicsSpec {
        kind: PropKind::DustedPine,
        catalog_id: "tripo_35_alpine_snow_pine",
        glb: "35_alpine_snow_pine.glb",
        bounds_m: [4.067, 5.216, 4.080],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.42, embed: 0.16 },
        solid_radius: 0.32,
        solid_height: 4.9,
    },
    PropPhysicsSpec {
        kind: PropKind::Bramble,
        catalog_id: "tripo_36_bramble_vine_barrier",
        glb: "36_bramble_vine_barrier.glb",
        bounds_m: [4.190, 2.108, 1.039],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 1.50, embed: 0.14 },
        solid_radius: 0.0,
        solid_height: 2.15,
    },
    PropPhysicsSpec {
        kind: PropKind::StoneCage,
        catalog_id: "tripo_37_cracked_stone_cage",
        glb: "37_cracked_stone_cage.glb",
        bounds_m: [2.951, 2.027, 2.941],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 1.35, embed: 0.14 },
        solid_radius: 0.0,
        solid_height: 2.0,
    },
    PropPhysicsSpec {
        kind: PropKind::SnowPine,
        catalog_id: "tripo_38_full_snow_summit_pine",
        glb: "38_full_snow_summit_pine.glb",
        bounds_m: [3.719, 5.339, 3.695],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.42, embed: 0.16 },
        solid_radius: 0.32,
        solid_height: 5.0,
    },
    PropPhysicsSpec {
        kind: PropKind::StairFlight,
        catalog_id: "tripo_40_dry_stone_stair_flight",
        glb: "40_dry_stone_stair_flight.glb",
        bounds_m: [4.799, 1.712, 2.601],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.10 },
        solid_radius: 0.0,
        solid_height: 1.55,
    },
    PropPhysicsSpec {
        kind: PropKind::GreenPine,
        catalog_id: "tripo_41_evergreen_alpine_pine",
        glb: "41_evergreen_alpine_pine.glb",
        bounds_m: [3.915, 5.194, 3.639],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.42, embed: 0.16 },
        solid_radius: 0.32,
        solid_height: 4.9,
    },
    PropPhysicsSpec {
        kind: PropKind::CliffButtress,
        catalog_id: "tripo_42_layered_cliff_buttress",
        glb: "42_layered_cliff_buttress.glb",
        bounds_m: [3.755, 2.827, 3.806],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 1.70, embed: 0.12 },
        solid_radius: 1.35,
        solid_height: 2.75,
    },
    PropPhysicsSpec {
        kind: PropKind::ShortcutLog,
        catalog_id: "tripo_43_shortcut_mossy_log",
        glb: "43_shortcut_mossy_log.glb",
        bounds_m: [2.307, 1.674, 10.917],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 1.5,
    },
    PropPhysicsSpec {
        kind: PropKind::SaddleBridge,
        catalog_id: "tripo_44_saddle_timber_bridge",
        glb: "44_saddle_timber_bridge.glb",
        bounds_m: [3.430, 1.600, 11.001],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.10 },
        solid_radius: 0.0,
        solid_height: 1.1,
    },
    PropPhysicsSpec {
        kind: PropKind::MossPillar,
        catalog_id: "tripo_45_fragile_moss_pillar",
        glb: "45_fragile_moss_pillar.glb",
        bounds_m: [2.705, 1.904, 2.705],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.20 },
        solid_radius: 0.0,
        solid_height: 3.8,
    },
    PropPhysicsSpec {
        kind: PropKind::SnowWall,
        catalog_id: "tripo_46_snowy_summit_stone_wall",
        glb: "46_snowy_summit_stone_wall.glb",
        bounds_m: [4.214, 1.363, 2.229],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BoxGrounded { hx: 1.55, hz: 0.75, embed: 0.12 },
        solid_radius: 0.0,
        solid_height: 1.35,
    },
    PropPhysicsSpec {
        kind: PropKind::SlalomGate,
        catalog_id: "tripo_47_ice_slalom_pine_gate",
        glb: "47_ice_slalom_pine_gate.glb",
        bounds_m: [3.599, 2.656, 1.288],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::ArchTwoFoot { foot_x: 1.40, foot_z: 0.0, back_z: 0.0, embed: 0.06 },
        solid_radius: 0.0,
        solid_height: 2.6,
    },
    PropPhysicsSpec {
        kind: PropKind::SlalomIcicles,
        catalog_id: "tripo_47_ice_slalom_pine_gate_icicles",
        glb: "47_ice_slalom_pine_gate_icicles.glb",
        bounds_m: [0.423, 0.617, 0.133],
        material: WpeMaterialId::GlazeIce,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::RootBridge,
        catalog_id: "tripo_48_woven_root_skybridge",
        glb: "48_woven_root_skybridge.glb",
        bounds_m: [4.365, 1.442, 4.998],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.10 },
        solid_radius: 0.0,
        solid_height: 1.2,
    },
    PropPhysicsSpec {
        kind: PropKind::MossDock,
        catalog_id: "tripo_49_mossy_timber_dock",
        glb: "49_mossy_timber_dock.glb",
        bounds_m: [4.995, 1.248, 6.403],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.75,
    },
    PropPhysicsSpec {
        kind: PropKind::Cattails,
        catalog_id: "tripo_50_creek_cattail_reeds",
        glb: "50_creek_cattail_reeds.glb",
        bounds_m: [1.725, 2.160, 1.768],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.40, embed: 0.14 },
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::SluiceGate,
        catalog_id: "tripo_51_stone_sluice_gate",
        glb: "51_stone_sluice_gate.glb",
        bounds_m: [2.601, 0.874, 1.035],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::ArchTwoFoot { foot_x: 0.90, foot_z: 0.0, back_z: 0.0, embed: 0.04 },
        solid_radius: 0.0,
        solid_height: 0.87,
    },
    PropPhysicsSpec {
        kind: PropKind::SluiceDisc,
        catalog_id: "tripo_51_stone_sluice_gate_disc",
        glb: "51_stone_sluice_gate_disc.glb",
        bounds_m: [0.378, 1.291, 1.377],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::DewRing,
        catalog_id: "tripo_52_dewdrop_ring_blossom",
        glb: "52_dewdrop_ring_blossom.glb",
        bounds_m: [2.291, 2.153, 0.457],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::DewRingDrops,
        catalog_id: "tripo_52_dewdrop_ring_blossom_drops",
        glb: "52_dewdrop_ring_blossom_drops.glb",
        bounds_m: [2.176, 1.153, 0.242],
        material: WpeMaterialId::SpringWater,
        layer: CollisionLayer::WaterSurface,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::Silvergrass,
        catalog_id: "tripo_53_silvergrass_plume_clump",
        glb: "53_silvergrass_plume_clump.glb",
        bounds_m: [2.093, 2.255, 1.899],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.45, embed: 0.12 },
        solid_radius: 0.0,
        solid_height: 0.0,
    },
    PropPhysicsSpec {
        kind: PropKind::RuinWall,
        catalog_id: "tripo_54_ruin_curved_wall_segment",
        glb: "54_ruin_curved_wall_segment.glb",
        bounds_m: [4.435, 1.247, 0.969],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BoxGrounded { hx: 2.05, hz: 0.28, embed: 0.12 },
        solid_radius: 0.0,
        solid_height: 1.25,
    },
    PropPhysicsSpec {
        kind: PropKind::HedgeShrub,
        catalog_id: "tripo_55_dense_hedge_shrub_border",
        glb: "55_dense_hedge_shrub_border.glb",
        bounds_m: [2.759, 1.072, 1.637],
        material: WpeMaterialId::VelvetMoss,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BoxGrounded { hx: 1.05, hz: 0.48, embed: 0.12 },
        solid_radius: 0.0,
        solid_height: 1.0,
    },
    PropPhysicsSpec {
        kind: PropKind::ChimePad,
        catalog_id: "tripo_56_pentatonic_chime_pad",
        glb: "56_pentatonic_chime_pad.glb",
        bounds_m: [2.102, 0.271, 2.100],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::FootprintGrounded { radius: 0.98, embed: 0.08 },
        solid_radius: 0.0,
        solid_height: 0.34,
    },
    PropPhysicsSpec {
        kind: PropKind::RootCitadel,
        catalog_id: "tripo_59_hollow_root_citadel",
        glb: "59_hollow_root_citadel.glb",
        bounds_m: [17.735, 14.230, 10.319],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BridgeSpan { embed: 0.40 },
        solid_radius: 0.0,
        solid_height: 14.2,
    },
    PropPhysicsSpec {
        kind: PropKind::TwigJam,
        catalog_id: "tripo_60_waterwheel_twig_jam",
        glb: "60_waterwheel_twig_jam.glb",
        bounds_m: [1.405, 0.713, 0.998],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::WaterFloating { draft: 0.22 },
        solid_radius: 0.0,
        solid_height: 0.8,
    },
    PropPhysicsSpec {
        kind: PropKind::IceCrystal,
        catalog_id: "tripo_61_ice_start_crystal",
        glb: "61_ice_start_crystal.glb",
        bounds_m: [0.797, 1.001, 0.778],
        material: WpeMaterialId::GlazeIce,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.36, embed: 0.04 },
        solid_radius: 0.34,
        solid_height: 1.0,
    },
    PropPhysicsSpec {
        kind: PropKind::ChimeCapstone,
        catalog_id: "tripo_62_chime_capstone",
        glb: "62_chime_capstone.glb",
        bounds_m: [2.104, 0.243, 2.098],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::FootprintGrounded { radius: 0.98, embed: 0.06 },
        solid_radius: 0.0,
        solid_height: 0.24,
    },
    PropPhysicsSpec {
        kind: PropKind::TrailStump,
        catalog_id: "tripo_63_trailside_stump",
        glb: "63_trailside_stump.glb",
        bounds_m: [1.409, 0.720, 1.342],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.50, embed: 0.12 },
        solid_radius: 0.0,
        solid_height: 0.6,
    },
    PropPhysicsSpec {
        kind: PropKind::SnowBoulder,
        catalog_id: "tripo_65_snowdrift_boulder",
        glb: "65_snowdrift_boulder.glb",
        bounds_m: [2.402, 1.144, 2.406],
        material: WpeMaterialId::PackedSnow,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.80, embed: 0.20 },
        solid_radius: 0.0,
        solid_height: 1.2,
    },
    PropPhysicsSpec {
        kind: PropKind::WheelForks,
        catalog_id: "tripo_27_waterwheel_forks",
        glb: "27_wooden_waterwheel_mill_forks.glb",
        bounds_m: [0.378, 0.926, 1.485],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BridgeSpan { embed: 0.10 },
        solid_radius: 0.0,
        solid_height: 0.93,
    },
    PropPhysicsSpec {
        kind: PropKind::PineconeRoller,
        catalog_id: "gizmodel_66_spiky_pinecone_roller",
        glb: "66_spiky_pinecone_roller.glb",
        bounds_m: [0.908, 0.886, 0.879],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.44,
        solid_height: 0.88,
    },
    PropPhysicsSpec {
        kind: PropKind::WindToad,
        catalog_id: "gizmodel_67_wind_puff_moss_toad",
        glb: "67_wind_puff_moss_toad.glb",
        bounds_m: [1.207, 0.921, 1.007],
        material: WpeMaterialId::MossCritter,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.56,
        solid_height: 0.92,
    },
    PropPhysicsSpec {
        kind: PropKind::WindMother,
        catalog_id: "gizmodel_68_wind_spirit_mother",
        glb: "68_wind_spirit_mother.glb",
        bounds_m: [0.948175, 1.0, 0.922871],
        material: WpeMaterialId::SporePuff,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.461435,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::WindSprite,
        catalog_id: "gizmodel_69_wind_sprite_baby",
        glb: "69_wind_sprite_baby.glb",
        bounds_m: [0.70524, 1.0, 0.691592],
        material: WpeMaterialId::SporePuff,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::AltarCurb,
        catalog_id: "gizmodel_71_altar_bamboo_bell_curb",
        glb: "71_altar_bamboo_bell_curb.glb",
        bounds_m: [1.0, 0.404523, 0.457054],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BoxGrounded { hx: 0.495163, hz: 0.226292, embed: 0.08 },
        solid_radius: 0.000000,
        solid_height: 0.404523,
    },
    PropPhysicsSpec {
        kind: PropKind::AltarBell,
        catalog_id: "gizmodel_71_altar_bell",
        glb: "71_altar_bell.glb",
        bounds_m: [0.285198, 1.0, 0.266024],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::BambooBossTurtle,
        catalog_id: "gizmodel_73_giant_bamboo_boss_turtle",
        glb: "73_giant_bamboo_boss_turtle.glb",
        bounds_m: [0.887571, 0.903857, 1.0],
        material: WpeMaterialId::ChitinShell,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.443785,
        solid_height: 0.903857,
    },
    PropPhysicsSpec {
        kind: PropKind::DewJellyfish,
        catalog_id: "gizmodel_75_ceiling_dew_jellyfish",
        glb: "75_ceiling_dew_jellyfish.glb",
        bounds_m: [0.941286, 1.0, 0.920731],
        material: WpeMaterialId::MossCritter,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.460365,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::MatriarchJellyfish,
        catalog_id: "gizmodel_76_stalactite_matriarch_jellyfish",
        glb: "76_stalactite_matriarch_jellyfish.glb",
        bounds_m: [0.703803, 1.0, 0.722604],
        material: WpeMaterialId::MossCritter,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.351901,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::SnapShrimp,
        catalog_id: "gizmodel_78_torrent_snap_shrimp",
        glb: "78_torrent_snap_shrimp.glb",
        bounds_m: [0.566076, 0.482245, 1.0],
        material: WpeMaterialId::ChitinShell,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.283038,
        solid_height: 0.482245,
    },
    PropPhysicsSpec {
        kind: PropKind::SouthCavernArch,
        catalog_id: "gizmodel_79_south_wide_cavern_arch",
        glb: "79_south_wide_cavern_arch.glb",
        bounds_m: [1.0, 0.612558, 0.456003],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::MeshFeet { feet: [[-0.39059, 0.004866, 0.015055], [0.368943, 0.011598, 0.000666]], embed: 0.12 },
        solid_radius: 0.000000,
        solid_height: 0.612558,
    },
    PropPhysicsSpec {
        kind: PropKind::SkylightCavernArch,
        catalog_id: "gizmodel_80_skylight_cavern_arch",
        glb: "80_skylight_cavern_arch.glb",
        bounds_m: [1.0, 0.608916, 0.515646],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::MeshFeet { feet: [[-0.401448, 0.000433, 0.044005], [0.3766, 0.000473, -0.003129]], embed: 0.12 },
        solid_radius: 0.000000,
        solid_height: 0.608916,
    },
    PropPhysicsSpec {
        kind: PropKind::CornerCavernArch,
        catalog_id: "gizmodel_81_corner_cavern_arch",
        glb: "81_corner_cavern_arch.glb",
        bounds_m: [1.0, 0.830138, 0.998497],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::MeshFeet { feet: [[-0.345289, 0.001087, -0.307351], [0.3746, 0.009333, -0.127882]], embed: 0.12 },
        solid_radius: 0.000000,
        solid_height: 0.830138,
    },
    PropPhysicsSpec {
        kind: PropKind::BambooViaduct,
        catalog_id: "gizmodel_82_slatted_bamboo_viaduct",
        glb: "82_slatted_bamboo_viaduct.glb",
        bounds_m: [1.0, 0.21947, 0.811827],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.12 },
        solid_radius: 0.000000,
        solid_height: 0.219470,
    },
    PropPhysicsSpec {
        kind: PropKind::OverpassArch,
        catalog_id: "gizmodel_83_wind_carved_overpass_arch",
        glb: "83_wind_carved_overpass_arch.glb",
        bounds_m: [1.0, 0.575276, 0.458952],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::MeshFeet { feet: [[-0.440139, 0.000331, 0.024003], [0.439446, 0.000187, 0.00292]], embed: 0.12 },
        solid_radius: 0.000000,
        solid_height: 0.575276,
    },
    PropPhysicsSpec {
        kind: PropKind::HorizontalDewLeaf,
        catalog_id: "gizmodel_84_horizontal_dew_leaf",
        glb: "84_horizontal_dew_leaf.glb",
        bounds_m: [1.0, 0.067276, 0.371948],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.067276,
    },
    PropPhysicsSpec {
        kind: PropKind::ArchedDewLeaf,
        catalog_id: "gizmodel_85_arched_dew_leaf",
        glb: "85_arched_dew_leaf.glb",
        bounds_m: [1.0, 0.198339, 0.325349],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.198339,
    },
    PropPhysicsSpec {
        kind: PropKind::WaterScoopLeaf,
        catalog_id: "gizmodel_86_water_scoop_leaf",
        glb: "86_water_scoop_leaf.glb",
        bounds_m: [1.0, 0.780198, 0.951124],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.780198,
    },
    PropPhysicsSpec {
        kind: PropKind::CeilingLatch,
        catalog_id: "gizmodel_87_vine_stone_ceiling_latch",
        glb: "87_vine_stone_ceiling_latch.glb",
        bounds_m: [0.368404, 1.0, 0.581352],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::StalactiteChimes,
        catalog_id: "gizmodel_88_stalactite_chime_trio",
        glb: "88_stalactite_chime_trio.glb",
        bounds_m: [1.0, 0.99981, 0.4445],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.999810,
    },
    PropPhysicsSpec {
        kind: PropKind::BrittleBamboo,
        catalog_id: "gizmodel_89_brittle_bamboo_bundle",
        glb: "89_brittle_bamboo_bundle.glb",
        bounds_m: [1.0, 0.962617, 0.967867],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BoxGrounded { hx: 0.373077, hz: 0.373658, embed: 0.08 },
        solid_radius: 0.000000,
        solid_height: 0.962617,
    },
    PropPhysicsSpec {
        kind: PropKind::DiverterDisc,
        catalog_id: "gizmodel_90_water_diverter_turntable",
        glb: "90_water_diverter_turntable.glb",
        bounds_m: [0.907973, 0.298024, 1.0],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::FootprintGrounded { radius: 0.492378, embed: 0.06 },
        solid_radius: 0.000000,
        solid_height: 0.298024,
    },
    PropPhysicsSpec {
        kind: PropKind::WaterLock,
        catalog_id: "gizmodel_91_two_stage_water_lock",
        glb: "91_two_stage_water_lock.glb",
        bounds_m: [0.793345, 0.658842, 1.0],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BoxGrounded { hx: 0.388059, hz: 0.500000, embed: 0.08 },
        solid_radius: 0.000000,
        solid_height: 0.658842,
    },
    PropPhysicsSpec {
        kind: PropKind::HydraulicPillar,
        catalog_id: "gizmodel_92_hydraulic_pillar_platform",
        glb: "92_hydraulic_pillar_platform.glb",
        bounds_m: [0.714341, 1.0, 0.717704],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::Drawbridge,
        catalog_id: "gizmodel_93_wedge_timber_drawbridge",
        glb: "93_wedge_timber_drawbridge.glb",
        bounds_m: [1.0, 0.479118, 0.433919],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.479118,
    },
    PropPhysicsSpec {
        kind: PropKind::BambooFlume,
        catalog_id: "gizmodel_94_hollow_bamboo_flume",
        glb: "94_hollow_bamboo_flume.glb",
        bounds_m: [1.0, 0.245446, 0.324443],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::BridgeSpan { embed: 0.12 },
        solid_radius: 0.000000,
        solid_height: 0.245446,
    },
    PropPhysicsSpec {
        kind: PropKind::GiantFernBridge,
        catalog_id: "gizmodel_96_curled_giant_fern_bridge",
        glb: "96_curled_giant_fern_bridge.glb",
        bounds_m: [1.0, 0.088416, 0.398841],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.088416,
    },
    PropPhysicsSpec {
        kind: PropKind::ElasticMossPad,
        catalog_id: "gizmodel_97_elastic_moss_pad",
        glb: "97_elastic_moss_pad.glb",
        bounds_m: [0.997402, 0.389494, 1.0],
        material: WpeMaterialId::BounceMushroom,
        layer: CollisionLayer::ElasticBouncer,
        grounding: GroundingRule::FootprintGrounded { radius: 0.517921, embed: 0.06 },
        solid_radius: 0.000000,
        solid_height: 0.389494,
    },
    PropPhysicsSpec {
        kind: PropKind::BananaSail,
        catalog_id: "gizmodel_99_eccentric_banana_sail",
        glb: "99_eccentric_banana_sail.glb",
        bounds_m: [0.373478, 1.0, 0.761344],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.198087, embed: 0.06 },
        solid_radius: 0.186739,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::ShaleGate,
        catalog_id: "gizmodel_100_shale_wind_sluice_gate",
        glb: "100_shale_wind_sluice_gate.glb",
        bounds_m: [0.943521, 1.0, 0.371545],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::WindChimes,
        catalog_id: "gizmodel_101_bamboo_stone_wind_chimes",
        glb: "101_bamboo_stone_wind_chimes.glb",
        bounds_m: [1.0, 0.260388, 0.302416],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::BoxGrounded { hx: 0.349323, hz: 0.039592, embed: 0.08 },
        solid_radius: 0.000000,
        solid_height: 0.260388,
    },
    PropPhysicsSpec {
        kind: PropKind::HangingChime,
        catalog_id: "gizmodel_101_hanging_chime",
        glb: "101_hanging_chime.glb",
        bounds_m: [0.153783, 1.0, 0.168913],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::RotorBasket,
        catalog_id: "gizmodel_102_wind_rotor_wicker_basket",
        glb: "102_wind_rotor_wicker_basket.glb",
        bounds_m: [0.879135, 1.0, 0.877208],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::CounterweightScale,
        catalog_id: "gizmodel_103_stone_counterweight_scale",
        glb: "103_stone_counterweight_scale.glb",
        bounds_m: [1.0, 0.375156, 0.284672],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::WalkableDeck,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 0.375156,
    },
    PropPhysicsSpec {
        kind: PropKind::BambooRamp,
        catalog_id: "gizmodel_104_bamboo_spring_ramp",
        glb: "104_bamboo_spring_ramp.glb",
        bounds_m: [1.0, 0.222229, 0.679316],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::ElasticBouncer,
        grounding: GroundingRule::BoxGrounded { hx: 0.411684, hz: 0.339658, embed: 0.08 },
        solid_radius: 0.000000,
        solid_height: 0.222229,
    },
    PropPhysicsSpec {
        kind: PropKind::Bellflower,
        catalog_id: "gizmodel_105_golden_bellflower_clump",
        glb: "105_golden_bellflower_clump.glb",
        bounds_m: [0.896519, 1.0, 0.851535],
        material: WpeMaterialId::SoftFoliage,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.339619, embed: 0.06 },
        solid_radius: 0.000000,
        solid_height: 0.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::DewdropBud,
        catalog_id: "gizmodel_106_dewdrop_blossom_bud",
        glb: "106_dewdrop_blossom_bud.glb",
        bounds_m: [0.935121, 1.0, 0.919855],
        material: WpeMaterialId::FloralBud,
        layer: CollisionLayer::SoftFoliage,
        grounding: GroundingRule::FootprintGrounded { radius: 0.599196, embed: 0.06 },
        solid_radius: 0.000000,
        solid_height: 0.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::CairnMarker,
        catalog_id: "gizmodel_107_stacked_cairn_marker",
        glb: "107_stacked_cairn_marker.glb",
        bounds_m: [0.571749, 1.0, 0.558499],
        material: WpeMaterialId::Stone,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.296812, embed: 0.06 },
        solid_radius: 0.279249,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::BambooClump,
        catalog_id: "gizmodel_108_emerald_bamboo_clump",
        glb: "108_emerald_bamboo_clump.glb",
        bounds_m: [0.566731, 1.0, 0.580352],
        material: WpeMaterialId::WoodBark,
        layer: CollisionLayer::SolidStatic,
        grounding: GroundingRule::FootprintGrounded { radius: 0.229532, embed: 0.06 },
        solid_radius: 0.229532,
        solid_height: 1.000000,
    },
    PropPhysicsSpec {
        kind: PropKind::DandelionBug,
        catalog_id: "gizmodel_77_dandelion_rotor_bug",
        glb: "77_dandelion_rotor_bug.glb",
        bounds_m: [0.848279, 1.0, 0.714584],
        material: WpeMaterialId::MossCritter,
        layer: CollisionLayer::DynamicBody,
        grounding: GroundingRule::DynamicSimulated,
        solid_radius: 0.000000,
        solid_height: 1.000000,
    },
];

pub fn prop_spec(kind: PropKind) -> &'static PropPhysicsSpec {
    &PROP_PHYSICS[kind as usize]
}

// ============================================================================
// 4. Shared Procedural Root Arch Anchors (Single Source of Truth for shrine.rs & WPE tests)
// ============================================================================

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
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

/// All 4 West Ancient Root Citadel arches: each spans the root spiral from bank to bank, high enough to
/// jump beneath, with EVERY endpoint embedded deep below `terrain(x, z)`.
pub const ROOT_ARCHES: [RootArchSpec; 4] = [
    RootArchSpec { ax: -156.9, az: 15.2, a_embed: 0.36, bx: -160.9, bz: 18.8, b_embed: 0.36, lift: 4.60, radius: 0.30, dark: true },
    RootArchSpec { ax: -153.7, az: 9.5, a_embed: 0.36, bx: -154.7, bz: 4.1, b_embed: 0.36, lift: 4.40, radius: 0.27, dark: true },
    RootArchSpec { ax: -147.8, az: -4.5, a_embed: 0.36, bx: -151.7, bz: -0.7, b_embed: 0.36, lift: 4.40, radius: 0.27, dark: true },
    RootArchSpec { ax: -148.1, az: -6.4, a_embed: 0.36, bx: -152.3, bz: -9.8, b_embed: 0.36, lift: 4.60, radius: 0.28, dark: false },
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
    /// Metres that its foot rises per metre towards x and towards z. What grows from it still stands upright.
    pub leans: [f32; 2],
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
    /// A piece of a closed ring of that radius: `(x, z)` is its middle, and turned by `yaw` its +x points away from
    /// the centre. It pushes only towards the centre or away from it, never along the ring, where its neighbour
    /// begins; so nothing catches on the joints. From outside, bodies get onto it by themselves where the ground is
    /// less than `CURB_CLIMB` below its top.
    Arc { radius: f32, half_width: f32, half_angle: f32, yaw: f32 },
    /// A flight of steps: `(x, z)` is the middle of its front edge, its way up is counted like the heading of a
    /// platform. It carries whoever comes from below or above, and never pushes.
    Flight { run: f32, rise: f32, yaw: f32 },
}

/// The highest edge of a curb that a walking or rolling body gets over without a jump.
pub const CURB_CLIMB: f32 = 0.30;
/// It begins to rise that far before the edge, which is a little before its side touches the stone.
const CURB_RAMP: f32 = 0.50;
/// How far its middle may lean out over the inner edge.
const CURB_LEAN: f32 = 0.08;
/// No solid is larger than that, together with whatever bumps into it.
pub const SOLID_REACH: f32 = 9.0;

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
            SolidShape::Arc { radius, half_width, half_angle, .. } => radius * half_angle.sin() + half_width,
            SolidShape::Flight { run, .. } => run.hypot(FLIGHT_HALF),
        }
    }

    /// Whether it can matter to a body at `(px, pz)`: most of them are far away.
    fn is_near(&self, px: f32, pz: f32) -> bool {
        (px - self.x).abs() < SOLID_REACH && (pz - self.z).abs() < SOLID_REACH
    }

    /// For a flight of steps: how far up it `(px, pz)` lies, and how far beside its middle.
    fn on_flight(&self, px: f32, pz: f32, yaw: f32) -> (f32, f32) {
        let ((s, c), (dx, dz)) = (yaw.sin_cos(), (px - self.x, pz - self.z));
        (dx * c + dz * s, (dz * c - dx * s).abs())
    }

    /// For a piece of a ring: the direction from the centre of the ring to `(px, pz)` and how far beyond the middle
    /// of its band that lies. `None` for other shapes, and where another piece is in charge.
    fn across_arc(&self, px: f32, pz: f32) -> Option<((f32, f32), f32)> {
        let SolidShape::Arc { radius, half_angle, yaw, .. } = self.shape else { return None };
        let (ox, oz) = rotate_y(1.0, 0.0, yaw);
        let (dx, dz) = (px - (self.x - ox * radius), pz - (self.z - oz * radius));
        let d = dx.hypot(dz);
        let (nx, nz) = if d > 1e-4 { (dx / d, dz / d) } else { (ox, oz) };
        let along = (nx * oz - nz * ox).atan2(nx * ox + nz * oz);
        // A hair wider than it is, so that no gap opens between two pieces.
        (along.abs() <= half_angle + 1e-4).then_some(((nx, nz), d - radius))
    }

    /// True if `(px, pz)` lies horizontally inside the collider's footprint (with optional margin).
    pub fn contains_xz(&self, px: f32, pz: f32, margin: f32) -> bool {
        match self.shape {
            SolidShape::Cylinder { radius } => (px - self.x).hypot(pz - self.z) <= radius + margin,
            SolidShape::Obb { hx, hz, yaw } => {
                let (lx, lz) = rotate_y(px - self.x, pz - self.z, -yaw);
                lx.abs() <= hx + margin && lz.abs() <= hz + margin
            }
            SolidShape::Arc { half_width, .. } => {
                self.across_arc(px, pz).is_some_and(|(_, off)| off.abs() <= half_width + margin)
            }
            SolidShape::Flight { run, yaw, .. } => {
                let (up, aside) = self.on_flight(px, pz, yaw);
                (-margin..=run + margin).contains(&up) && aside <= FLIGHT_HALF + margin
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
            SolidShape::Arc { half_width, .. } => {
                self.across_arc(px, pz).map_or(f32::INFINITY, |(_, off)| off.abs() - half_width)
            }
            SolidShape::Flight { run, yaw, .. } => {
                let (up, aside) = self.on_flight(px, pz, yaw);
                (-up).max(up - run).max(aside - FLIGHT_HALF)
            }
        }
    }

    /// Height of its walkable top under a body that comes to `(px, pz)` with its sole at `foot_y`. `None` where the
    /// body is beside it, or too low to get onto it.
    fn deck_at(&self, px: f32, pz: f32, foot_y: f32) -> Option<f32> {
        if let SolidShape::Arc { half_width, .. } = self.shape {
            let (_, off) = self.across_arc(px, pz)?;
            if foot_y < self.top_y - CURB_CLIMB || off < -half_width - CURB_LEAN || off >= half_width + CURB_RAMP {
                return None;
            }
            let ground = terrain(px, pz);
            return Some(ground + (self.top_y - ground).max(0.0) * (1.0 - smooth(0.0, CURB_RAMP, off - half_width)));
        }
        if let SolidShape::Flight { run, rise, yaw } = self.shape {
            let (up, aside) = self.on_flight(px, pz, yaw);
            return scenery::ramp(run, rise, up, aside).map(|h| self.base_y + h).filter(|&top| foot_y >= top - 0.5);
        }
        let margin = if self.step_up { 0.14 } else { 0.06 };
        (self.contains_xz(px, pz, margin) && (self.step_up || foot_y >= self.top_y - 0.26)).then_some(self.top_y)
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

/// The ground of the chapter at work.
fn land(x: f32, z: f32) -> f32 {
    match chapter::current() {
        Chapter::Valley => terrain(x, z),
        Chapter::Gorge => gorge_land::ground(x, z),
    }
}

/// Evaluate exact downhill direction (`-∇terrain`) at `(x, z)` and local slope magnitude.
pub fn terrain_gradient(x: f32, z: f32) -> (f32, f32, f32) {
    let eps = 0.45;
    let gx = (land(x + eps, z) - land(x - eps, z)) / (2.0 * eps);
    let gz = (land(x, z + eps) - land(x, z - eps)) / (2.0 * eps);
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
    let above_ground = |(wx, wz): (f32, f32)| p.y + p.leans[0] * wx + p.leans[1] * wz - land(p.x + wx, p.z + wz);
    match spec.grounding {
        GroundingRule::FootprintGrounded { radius, .. } => {
            let r = radius * scale_xz;
            let around = (0..8).map(|k| k as f32 * TAU / 8.0).map(|a| rotate_y(a.cos() * r, a.sin() * r, yaw));
            around.map(above_ground).fold(above_ground((0.0, 0.0)), f32::max)
        }
        GroundingRule::BoxGrounded { hx, hz, .. } => {
            let points = (0..15).map(|k| ((k % 5) as f32 * 0.5 - 1.0, (k / 5) as f32 - 1.0));
            points.map(|(u, v)| rotate_y(u * hx * p.scale[0], v * hz * p.scale[2], yaw)).map(above_ground).fold(f32::NEG_INFINITY, f32::max)
        }
        GroundingRule::CliffDrapedRoot {
            collar_radius,
            collar_local_y,
            front_root_y,
            ..
        } => {
            let r = collar_radius * scale_xz;
            let mut max_gap = (p.y + collar_local_y * p.scale[1]) - land(p.x, p.z);
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                let lx = a.cos() * r;
                let lz = a.sin() * r;
                // Local +z is the front cliff-draping root apron; back & sides sit at `collar_local_y`.
                let local_y = if lz > r * 0.35 { front_root_y } else { collar_local_y };
                let (wx, wz) = rotate_y(lx, lz, yaw);
                let t = land(p.x + wx, p.z + wz);
                max_gap = max_gap.max((p.y + local_y * p.scale[1]) - t);
            }
            max_gap
        }
        GroundingRule::MeshFeet { feet, .. } => feet
            .into_iter()
            .map(|[x, y, z]| above_ground(rotate_y(x * p.scale[0], z * p.scale[2], yaw)) + y * p.scale[1])
            .fold(f32::NEG_INFINITY, f32::max),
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
                max_gap = max_gap.max(p.y - land(p.x + wx, p.z + wz));
            }
            max_gap
        }
        GroundingRule::WaterFloating { draft } => {
            if let Some(wl) = water_level_at(p.x, p.z) {
                (p.y - (wl - draft)).abs() - 0.05
            } else {
                p.y - land(p.x, p.z)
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
        | GroundingRule::BoxGrounded { embed, .. }
        | GroundingRule::CliffDrapedRoot { embed, .. }
        | GroundingRule::MeshFeet { embed, .. }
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
/// MossyBoulder, Monolith, StoneChime, CliffTree, CanopyTree) gets an accurate 3D collider!
fn extract_runtime_solids(placements: &[PropPlacement]) -> Vec<SolidCollider> {
    let mut solids = Vec::with_capacity(placements.len() + 24);
    solids.extend(scenery::stair_solids());
    for p in placements {
        if let Some(own) = scenery::solids(p) {
            solids.extend(own);
            continue;
        }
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
            PropKind::SocketCurb => solids.push(SolidCollider {
                x: p.x,
                z: p.z,
                base_y: p.y,
                top_y: CURB_TOP_Y,
                shape: SolidShape::Arc {
                    radius: CURB_RADIUS,
                    half_width: CURB_HALF_WIDTH,
                    half_angle: std::f32::consts::PI / CURB_SEGMENTS as f32,
                    yaw,
                },
                walkable_top: true,
                step_up: false,
                material: spec.material,
            }),
            // Whoever wades up to her stops at the hem of her skirt, and can hop onto it; above it her belly holds him
            // off. She stays inside this while she breathes and when she has risen.
            PropKind::MotherBody => {
                for (radius, height, walkable_top) in [(1.42, 0.80, true), (1.00, 4.0, false)] {
                    solids.push(SolidCollider {
                        x: p.x,
                        z: p.z,
                        base_y: p.y,
                        top_y: p.y - BODY_AT[1] + height,
                        shape: SolidShape::Cylinder { radius },
                        walkable_top,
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

/// Build the authored `560m × 520m` Chapter 1 ("水灵之谷") static Tripo prop placement list
/// directly from `world_spec()` (pure data, zero GPU calls — grounded & depenetrated by WPE).
pub fn build_raw_ch1_placements() -> Vec<PropPlacement> {
    let map = scene();
    let ws = world_spec();
    let mut rng = Rng(20261222);
    let mut list = Vec::with_capacity(260);
    let mut push = |kind: PropKind, pos: [f32; 3], rot: [f32; 3], scale: [f32; 3], tint: [f32; 3], moss: f32, cull: f32, pinned: bool| {
        list.push(PropPlacement {
            kind,
            x: pos[0],
            y: pos[1],
            z: pos[2],
            rot,
            leans: [0.0; 2],
            scale,
            tint,
            moss,
            cull_radius: cull,
            pinned,
        });
    };

    // 1. North Water-Curtain Archway Gate (`01_dolmen_stone_arch`)
    let gate_yaw = -map.gate.sin.atan2(map.gate.cos);
    push(
        PropKind::Arch,
        [map.gate.x, map.gate_base() - 0.10, map.gate.z],
        [0.0, gate_yaw, 0.0],
        [1.25, 1.25, 1.15],
        [1.0, 1.0, 1.0],
        0.0,
        5.5,
        true,
    );

    // 2. All 5 Strategic Stone Lanterns (Hub Foot Anchor + Mid-Mountain + Snow Summit + West Source + NW Arch)
    for (idx, lamp) in map.lamps.iter().enumerate() {
        let kind = if idx % 2 == 0 { PropKind::ShrineLantern } else { PropKind::CairnLantern };
        let yaw = -lamp.sin.atan2(lamp.cos);
        let ly = terrain(lamp.x, lamp.z);
        push(
            kind,
            [lamp.x, ly - 0.08, lamp.z],
            [0.0, yaw, 0.0],
            [1.05, 1.05, 1.05],
            [1.0, 1.0, 1.0],
            0.0,
            2.8,
            true,
        );
        if ly < BIOME_FOOTHILL_MAX_Y {
            push(
                PropKind::Wildflower,
                [lamp.x + 0.85, terrain(lamp.x + 0.85, lamp.z + 0.45) - 0.04, lamp.z + 0.45],
                [0.0, idx as f32 * 1.3, 0.0],
                [0.9, 0.9, 0.9],
                [1.0, 1.0, 1.0],
                0.0,
                1.5,
                false,
            );
        }
    }

    // 3. Sanctuary pool: the mother in its middle, three pedestals behind it with a flagstone before each, and
    //    framing trees. The curb round it stands at the end of the list.
    push(
        PropKind::MotherBody,
        [SANCTUARY_POOL.0, 0.0, SANCTUARY_POOL.1],
        [0.0; 3],
        [1.0; 3],
        [1.0; 3],
        0.0,
        3.0,
        true,
    );
    for i in 0..3 {
        let (px, pz) = sanctuary_crown_pillar_pos(i);
        let out = (px - SANCTUARY_POOL.0, pz - SANCTUARY_POOL.1);
        let d = out.0.hypot(out.1);
        push(
            PropKind::CrownPedestal,
            [px, terrain(px, pz) - 0.10, pz],
            [0.0, i as f32 * TAU / 5.0, 0.0],
            [1.0; 3],
            [1.0; 3],
            0.0,
            1.2,
            true,
        );
        let (fx, fz) = (px - out.0 / d * 0.98, pz - out.1 / d * 0.98);
        push(PropKind::Flagstone, [fx, terrain(fx, fz) - 0.02, fz], [0.0; 3], [0.80, 0.85, 0.80], [1.0; 3], 0.0, 1.6, true);
    }
    for &(tx, tz, sc) in &[
        (-15.5, -10.5, 1.25),
        (16.0, -11.5, 1.18),
        (-16.5, 14.5, 1.15),
        (17.5, 14.0, 1.22),
        (-28.0, 2.0, 1.32),
        (26.0, -18.0, 1.28),
    ] {
        let ty = terrain(tx, tz);
        push(
            PropKind::CanopyTree,
            [tx, ty - 0.14, tz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            7.0,
            false,
        );
    }

    // 4. North Waterfall Cave Alcove (`15_grotto_alcove_arch` + `24_wet_fissure_seepage_rock`)
    push(
        PropKind::GrottoArch,
        [13.5, terrain(13.5, -51.5) - 0.12, -51.5],
        [0.0, -0.55, 0.0],
        [1.15, 1.15, 1.10],
        [1.0, 1.0, 1.0],
        0.0,
        4.5,
        true,
    );
    push(
        PropKind::WetFissure,
        [3.0, terrain(3.0, -48.5) - 0.10, -48.5],
        [0.0, 0.12, 0.0],
        [1.25, 1.20, 1.15],
        [1.0, 1.0, 1.0],
        0.0,
        4.0,
        true,
    );

    // 5. East Wing ("青菌雪峰"): Gnarled Cliff Trees, Canopy Trees, Boulders & Moss Vines across 22 Layers!
    // Keeps exact prop-kind counts (3 CanopyTree, 4 CliffTree, 9 MossyBoulder, 9 RiverPebble) so Hub/West/NW
    // `diversify_tripo_orientations` sequence IDs stay bit-exact!
    for &idx in &[0usize, 2, 4, 6, 8, 10, 12] {
        let cp = ws.mountain_layers[idx];
        let [px, _, pz] = cp.end;
        let ang = pz.atan2(px - 150.0);
        let (ox, oz) = (ang.cos(), ang.sin());
        let tx = px + ox * 6.8;
        let tz = pz + oz * 6.8;
        let ty = terrain(tx, tz);
        let kind = if idx < 5 { PropKind::CanopyTree } else { PropKind::CliffTree };
        push(
            kind,
            [tx, ty - 0.25, tz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [1.10, 1.12, 1.10],
            [1.0, 1.0, 1.0],
            0.0,
            6.2,
            false,
        );
    }
    for (k, &idx) in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17, 19].iter().enumerate() {
        let cp = ws.mountain_layers[idx];
        let [px, _, pz] = cp.end;
        let ang = pz.atan2(px - 150.0);
        let (ox, oz) = (ang.cos(), ang.sin());
        let bx = px - ox * 5.2;
        let bz = pz - oz * 5.2;
        let by = terrain(bx, bz);
        let kind = if k % 2 == 0 { PropKind::MossyBoulder } else { PropKind::RiverPebble };
        push(
            kind,
            [bx, by - 0.12, bz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [1.05, 0.95, 1.05],
            [1.0, 1.0, 1.0],
            0.0,
            3.0,
            false,
        );
    }
    // Summit Wind-Chime Monolith next to Snow Summit Lantern (+116m)!
    let sum_l = ws.lanterns[2];
    push(
        PropKind::StoneChime,
        [sum_l.x + 3.6, terrain(sum_l.x + 3.6, sum_l.z + 2.2) - 0.08, sum_l.z + 2.2],
        [0.0, -0.45, 0.0],
        [1.15, 1.25, 1.15],
        [1.0, 1.0, 1.0],
        0.0,
        3.5,
        true,
    );

    // 6. West Wing ("碧溪古树峡谷"): Ancient Root Citadel Trees, Gnarled Cliff Trees, Waterwheel & Boulders!
    for &(tx, tz, sc) in &[
        (-162.0, 22.0, 1.65),
        (-152.0, 28.0, 1.48),
        (-164.0, 10.0, 1.45),
        (-146.0, -14.0, 1.38),
        (-80.0, 48.0, 1.28),
        (-105.0, 24.0, 1.30),
        (-206.0, -34.0, 1.35),
        (-222.0, -48.0, 1.40),
    ] {
        let ty = terrain(tx, tz);
        push(
            PropKind::CanopyTree,
            [tx, ty - 0.16, tz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [sc, sc, sc],
            [1.0, 1.0, 1.0],
            0.0,
            7.5,
            false,
        );
    }
    for &(tx, tz) in &[(-154.0, 16.0), (-140.5, -1.5), (-158.0, -24.0), (-174.0, -48.0), (-74.0, 36.0)] {
        push(
            PropKind::CliffTree,
            [tx, terrain(tx, tz) - 0.3, tz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [1.15, 1.18, 1.15],
            [1.0, 1.0, 1.0],
            0.0,
            6.0,
            false,
        );
    }
    // Creek lily pads & boulders
    // (kept to the quiet north shore, clear of the drifting rafts)
    for &(lx, lz) in &[(-55.0, 13.6), (-66.5, 17.6), (-73.6, 19.1), (-79.4, 19.6)] {
        push(
            PropKind::LilyPad,
            [lx, -0.34, lz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [1.1, 1.0, 1.1],
            [1.0, 1.0, 1.0],
            0.0,
            1.8,
            true,
        );
    }
    // 7. Northwest Wing ("银芒古迹群山"): High Arch, Dry Dew Basin, 2 Chime Pillars, Standing Monoliths & Ruins!
    let nw_l = ws.lanterns[4];
    push(
        PropKind::Arch,
        [nw_l.x, terrain(nw_l.x, nw_l.z - 3.4) - 0.12, nw_l.z - 3.4],
        [0.0, 0.15, 0.0],
        [1.30, 1.30, 1.20],
        [1.0, 1.0, 1.0],
        0.0,
        5.5,
        true,
    );
    let (dbx, dbz) = ws.nw_dry_basin_pos;
    push(
        PropKind::DewBasin,
        [dbx, terrain(dbx, dbz) - 0.04, dbz],
        [0.0, 0.0, 0.0],
        [2.20, 1.65, 2.20],
        [1.0, 1.0, 1.0],
        0.0,
        3.5,
        true,
    );
    for (ci, &(cx, cz)) in ws.nw_chime_pos.iter().enumerate() {
        push(
            PropKind::StoneChime,
            [cx, terrain(cx, cz) - 0.08, cz],
            [0.0, ci as f32 * 0.9, 0.0],
            [1.10, 1.20, 1.10],
            [1.0, 1.0, 1.0],
            0.0,
            3.2,
            true,
        );
    }
    for &(mx, mz) in &[
        (-56.0, -64.0), (-78.0, -76.0), (-106.0, -120.0), (-142.0, -126.0),
        (-136.0, -158.0), (-102.0, -184.0), (-126.0, -204.0),
    ] {
        push(
            PropKind::Monolith,
            [mx, terrain(mx, mz) - 0.10, mz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [1.05, 1.15, 1.05],
            [1.0, 1.0, 1.0],
            0.0,
            3.2,
            false,
        );
    }
    for &(tx, tz) in &[(-42.0, -44.0), (-98.0, -72.0), (-148.0, -154.0), (-96.0, -212.0)] {
        push(
            PropKind::CanopyTree,
            [tx, terrain(tx, tz) - 0.16, tz],
            [0.0, rng.range(0.0, TAU), 0.0],
            [1.22, 1.22, 1.22],
            [1.0, 1.0, 1.0],
            0.0,
            6.5,
            false,
        );
    }

    // 8. Rich Trailside Botanical & Stone Dressing (FernBush, Wildflower, RiverPebble, MossVines, CrackedSlab)
    //    placed across Hub, East Foothill/Mist, West Creek, and NW Ruins for hand-crafted visual density!
    for &(fx, fz) in &[
        (-10.5, 9.2), (11.2, 8.6), (-12.4, -7.8), (12.8, -6.5),
        (-34.0, 12.0), (-48.0, 19.5), (-96.0, 22.0), (-134.0, 18.0),
        (-28.0, -28.0), (-58.0, -56.0), (-102.0, -104.0), (-118.0, -172.0),
    ] {
        let fy = terrain(fx, fz);
        push(PropKind::FernBush, [fx, fy - 0.05, fz], [0.0, 0.0, 0.0], [1.05, 1.0, 1.05], [1.0, 1.0, 1.0], 0.0, 1.8, false);
    }
    for &(px, pz) in &[
        (-8.2, -9.8), (8.6, -9.4), (-44.0, 12.5), (-66.0, 34.5), (-82.0, 32.0),
        (-124.0, 8.5), (-72.0, -64.0), (-114.0, -130.0), (-132.0, -152.0),
    ] {
        let py = terrain(px, pz);
        push(PropKind::RiverPebble, [px, py - 0.06, pz], [0.0, 0.0, 0.0], [1.0, 0.95, 1.0], [1.0, 1.0, 1.0], 0.35, 2.0, false);
    }
    for &(bx, bz) in &[
        (14.5, 4.5), (-14.8, 3.8), (-38.0, 20.5), (-112.0, 24.0),
        (-64.0, -48.0), (-130.0, -124.0), (-108.0, -182.0),
    ] {
        let by = terrain(bx, bz);
        push(PropKind::MossyBoulder, [bx, by - 0.14, bz], [0.0, 0.0, 0.0], [1.0, 0.96, 1.0], [1.0, 1.0, 1.0], 0.45, 2.8, false);
    }
    for &(mx, mz) in &[(-140.0, 10.0), (-156.5, -9.0), (-92.0, -96.0), (-110.0, -162.0)] {
        let my = terrain(mx, mz);
        push(PropKind::MossVines, [mx, my - 0.08, mz], [0.0, 0.0, 0.0], [1.05, 1.0, 1.05], [1.0, 1.0, 1.0], 0.30, 2.2, false);
    }

    // Rock screens: standing stones over a mossy boulder, tall enough to hide where a fork leads.
    for s in &ws.rock_screens {
        let k = s.r / 2.2;
        let mut stone = |kind: PropKind, dx: f32, dz: f32, wide: f32, tall: f32, moss: f32| {
            let (x, z) = (s.x + dx * k, s.z + dz * k);
            list.push(PropPlacement {
                kind,
                x,
                y: terrain(x, z) - 0.12,
                z,
                rot: [0.0; 3],
                leans: [0.0; 2],
                scale: [wide * k, tall, wide * k],
                tint: [1.0; 3],
                moss,
                cull_radius: s.h * 1.15,
                pinned: true,
            });
        };
        stone(PropKind::Monolith, -0.66, -0.18, 1.95, s.h / 1.32, 0.30);
        stone(PropKind::Monolith, 0.80, -0.66, 1.42, s.h / 2.05, 0.36);
        stone(PropKind::MossyBoulder, 0.24, 1.16, 1.24, s.h / 2.35, 0.24);
    }

    // The curb round the sanctuary pool: six pieces of one ring, all at the same height, sockets every 30 degrees.
    for k in 0..CURB_SEGMENTS {
        let a = (k as f32 + 0.25) * TAU / CURB_SEGMENTS as f32;
        list.push(PropPlacement {
            kind: PropKind::SocketCurb,
            x: SANCTUARY_POOL.0 + a.cos() * CURB_RADIUS,
            y: CURB_TOP_Y - prop_spec(PropKind::SocketCurb).solid_height,
            z: SANCTUARY_POOL.1 + a.sin() * CURB_RADIUS,
            rot: [0.0, -a, 0.0],
            leans: [0.0; 2],
            scale: [1.0; 3],
            tint: [1.0; 3],
            moss: 0.0,
            cull_radius: 3.0,
            pinned: true,
        });
    }

    // Everything that is not a landmark steps aside for the lanes.
    for p in &mut list {
        let Some((foot, crown)) = room_beside_lanes(p) else { continue };
        let sunk = p.y - terrain(p.x, p.z);
        (p.x, p.z) = off_lane_spot(p.x, p.z, foot, crown);
        p.y = terrain(p.x, p.z) + sunk;
    }
    let more = scenery::placements(&list);
    list.extend(more);
    list
}

/// Radius of the ground a prop beside the lanes takes up, and its crown. Others stand where a puzzle wants them.
pub fn room_beside_lanes(p: &PropPlacement) -> Option<(f32, Crown)> {
    let wide = p.scale[0].max(p.scale[2]);
    Some(match p.kind {
        _ if p.pinned => return None,
        PropKind::CanopyTree => (0.95 * wide, Crown { height: 4.9 * p.scale[1], radius: 2.55 * wide }),
        PropKind::CliffTree => (1.15 * wide, Crown { height: 3.4 * p.scale[1], radius: 1.9 * wide }),
        PropKind::MossyBoulder => (0.80 * wide, Crown::NONE),
        PropKind::Monolith => (0.55 * wide, Crown::NONE),
        PropKind::FernBush | PropKind::MossVines | PropKind::RiverPebble => (0.60 * wide, Crown::NONE),
        _ => return None,
    })
}

/// Leaves above a prop's foot, in metres.
#[derive(Clone, Copy)]
pub struct Crown {
    pub height: f32,
    pub radius: f32,
}

impl Crown {
    pub const NONE: Self = Self { height: 0.0, radius: 0.0 };
}

/// Nearest spot to `(x, z)` where a prop with a ground radius of `foot` leaves every lane, whatever stands
/// beside it and every crag free, on ground the camera sees. The ground its crown covers, seen from the camera, stays free of lanes too, so a tree
/// does not hang over the lane it stands beside.
pub fn off_lane_spot(x: f32, z: f32, foot: f32, crown: Crown) -> (f32, f32) {
    // Where lanes crowd together a wide crown may have to settle for less.
    [0.85, 0.55, 0.25].into_iter().find_map(|share| off_lane_spot_among(x, z, foot, crown, share, &[], |_, _| true)).unwrap_or((x, z))
}

/// The same with `share` of its crown free of lanes, apart from all that is `taken` already, as `(x, z, radius)`, and on
/// ground that `suits`. `None` if there is no room within 16 m.
pub fn off_lane_spot_among(
    x: f32,
    z: f32,
    foot: f32,
    crown: Crown,
    share: f32,
    taken: &[(f32, f32, f32)],
    suits: impl Fn(f32, f32) -> bool,
) -> Option<(f32, f32)> {
    /// Half of Hero, who walks down the middle of a lane and may brush its edge.
    const HERO: f32 = 0.36;
    let ws = world_spec();
    let apart = |px: f32, pz: f32, cx: f32, cz: f32, r: f32| (px - cx).hypot(pz - cz) >= r + foot;
    let stands = |px: f32, pz: f32| {
        ws.route_render_clearance(px, pz) >= foot + 0.30
            && water_level_at(px, pz).is_none()
            && ws.camera_sees_ground(px, pz, foot)
            && ws.verges.iter().all(|v| {
                let k = if v.kind == crate::world_spec::verges::VergeKind::Thicket { 1.12 } else { 0.85 };
                apart(px, pz, v.x, v.z, v.reach * k)
            })
            && ws.rock_screens.iter().all(|s| apart(px, pz, s.x, s.z, s.r))
            && taken.iter().all(|&(tx, tz, r)| apart(px, pz, tx, tz, r))
    };
    let clears = |px: f32, pz: f32| {
        if crown.radius == 0.0 {
            return true;
        }
        let foot_y = terrain(px, pz);
        (0..=5).all(|k| {
            // Down the sight line to the ground, which on the mountain may be a lower layer.
            let leaf_y = foot_y + crown.height * (0.25 + 0.15 * k as f32);
            let mut back = 0.0;
            while back < 26.0 && terrain(px - CAMERA_SIDE.0 * back, pz - CAMERA_SIDE.1 * back) < leaf_y - SIGHT_RISE * back {
                back += 0.5;
            }
            ws.route_render_clearance(px - CAMERA_SIDE.0 * back, pz - CAMERA_SIDE.1 * back) >= crown.radius * share + HERO
        })
    };
    let spots = (0..32).flat_map(|ring| {
        let r = ring as f32 * 0.5;
        let around = if ring == 0 { 1 } else { 8 + ring * 2 };
        (0..around).map(move |k| (k as f32 * TAU / around as f32).sin_cos()).map(move |(s, c)| (x + c * r, z + s * r))
    });
    spots.into_iter().find(|&(px, pz)| clears(px, pz) && stands(px, pz) && suits(px, pz))
}

/// Smallest unsigned angular distance between two radian angles on the circle (`[0..PI]`).
pub fn angular_diff_rad(a: f32, b: f32) -> f32 {
    let mut d = (a - b).rem_euclid(TAU);
    if d > std::f32::consts::PI {
        d = TAU - d;
    }
    d
}

/// True for organic / non-directional Tripo props that should exhibit full 360° yaw diversity,
/// varied silhouettes, and subtle natural tilt when multiple instances appear in similar scenes.
pub fn is_diversifiable_tripo_kind(kind: PropKind) -> bool {
    matches!(
        kind,
        PropKind::CanopyTree
            | PropKind::CliffTree
            | PropKind::MossyBoulder
            | PropKind::RiverPebble
            | PropKind::Flagstone
            | PropKind::Monolith
            | PropKind::GrassTuft
            | PropKind::Wildflower
            | PropKind::FernBush
            | PropKind::LilyPad
            | PropKind::MossVines
            | PropKind::CrackedSlab
    )
}

/// Enforce rich visual diversity across ALL Tripo instances of the same kind:
/// - Golden-angle (`137.5°`) stratified 360° yaw + neighborhood angular repulsion so no two nearby
///   same-kind Tripo assets (`< 26m`) ever look like clones (`min angular separation >= 42°`);
/// - Subtle natural pitch/roll tilt (within WPE grounding budget), non-uniform scale variation (`±12–16%`),
///   subtle matte-gouache warm/cool pigment tint variation (`±6%`), and varied moss density!
pub fn diversify_tripo_orientations(placements: &mut [PropPlacement]) {
    const GOLDEN_ANGLE: f32 = 2.3999632; // 137.50776° in radians
    const NEIGHBOR_RADIUS: f32 = 26.0;
    const MIN_SEP_RAD: f32 = 0.74; // ~42.4° guaranteed minimum yaw difference between same-kind neighbors

    let mut per_kind_seq = [0usize; PROP_COUNT];
    let n = placements.len();

    // Pass 1: Golden-angle yaw + organic scale, subtle tilt, warm/cool gouache tint & moss diversity
    for idx in 0..n {
        let p = &mut placements[idx];
        if !is_diversifiable_tripo_kind(p.kind) {
            continue;
        }
        let seq = per_kind_seq[p.kind as usize];
        per_kind_seq[p.kind as usize] += 1;

        let hash_u = ((p.x * 12.9898 + p.z * 78.233 + seq as f32 * 37.719).sin() * 43758.545).fract().abs();
        let hash_v = ((p.x * 39.346 - p.z * 11.135 + seq as f32 * 19.17).sin() * 24634.634).fract().abs();
        let hash_w = ((p.x * 73.156 + p.z * 52.235 + seq as f32 * 53.31).cos() * 19283.41).fract().abs();

        // Full 360° golden-angle stratified yaw
        p.rot[1] = (seq as f32 * GOLDEN_ANGLE + hash_u * 0.55).rem_euclid(TAU);

        // Subtle natural organic pitch/roll tilt (kept conservative so tall trees & cliffs stay grounded!)
        let max_tilt = match p.kind {
            PropKind::MossyBoulder | PropKind::RiverPebble | PropKind::CrackedSlab => 0.085,
            PropKind::FernBush | PropKind::Wildflower | PropKind::GrassTuft | PropKind::MossVines => 0.070,
            PropKind::Monolith | PropKind::Flagstone => 0.040,
            PropKind::CanopyTree | PropKind::CliffTree => 0.032,
            PropKind::LilyPad => 0.0,
            _ => 0.0,
        };
        p.rot[0] = (hash_v * 2.0 - 1.0) * max_tilt;
        p.rot[2] = (hash_w * 2.0 - 1.0) * max_tilt;

        // Tasteful non-uniform silhouette scale variation (preserves pinned landmark clearances)
        if !p.pinned {
            let sx = 0.88 + hash_u * 0.26;
            let sy = 0.86 + hash_v * 0.30;
            let sz = 0.88 + hash_w * 0.26;
            p.scale[0] *= sx;
            p.scale[1] *= sy;
            p.scale[2] *= sz;
            p.cull_radius *= sx.max(sy).max(sz);
        }

        // Subtle warm/cool storybook gouache pigment variation (±6%) & varied stone moss
        let warm = (hash_u - 0.5) * 0.11;
        let lum = 0.94 + hash_v * 0.12;
        p.tint = [
            (p.tint[0] * (lum + warm * 0.65)).clamp(0.84, 1.12),
            (p.tint[1] * (lum + warm * 0.20)).clamp(0.84, 1.12),
            (p.tint[2] * (lum - warm * 0.70)).clamp(0.84, 1.12),
        ];
        if matches!(p.kind, PropKind::MossyBoulder | PropKind::RiverPebble | PropKind::Monolith | PropKind::Flagstone | PropKind::CrackedSlab) {
            p.moss = (0.18 + hash_w * 0.54).clamp(0.15, 0.75);
        }
    }

    // Pass 2: Greedy neighborhood yaw de-cloning — maximize angular separation from all same-kind neighbors within 26m!
    for i in 0..n {
        if !is_diversifiable_tripo_kind(placements[i].kind) {
            continue;
        }
        let kind_i = placements[i].kind;
        let (xi, zi) = (placements[i].x, placements[i].z);
        let mut neighbor_yaws: Vec<f32> = Vec::new();
        for j in 0..i {
            if placements[j].kind == kind_i && (placements[j].x - xi).hypot(placements[j].z - zi) <= NEIGHBOR_RADIUS {
                neighbor_yaws.push(placements[j].rot[1]);
            }
        }
        if neighbor_yaws.is_empty() {
            continue;
        }
        let cur_min = neighbor_yaws
            .iter()
            .map(|&ny| angular_diff_rad(placements[i].rot[1], ny))
            .fold(f32::INFINITY, f32::min);
        if cur_min < MIN_SEP_RAD {
            // Pick the angle among 24 evenly spaced candidates that maximizes minimum distance to neighbors!
            let mut best_yaw = placements[i].rot[1];
            let mut best_min = cur_min;
            for k in 0..24 {
                let cand = (k as f32 / 24.0) * TAU + (i as f32 * 0.13);
                let dmin = neighbor_yaws
                    .iter()
                    .map(|&ny| angular_diff_rad(cand, ny))
                    .fold(f32::INFINITY, f32::min);
                if dmin > best_min {
                    best_min = dmin;
                    best_yaw = cand.rem_euclid(TAU);
                }
            }
            placements[i].rot[1] = best_yaw;
        }
    }
}

/// Global cached WPE-resolved Chapter 1 layout (diversified orientations + grounded + depenetrated + solid colliders).
pub fn ch1_layout() -> &'static ResolvedLayout {
    static LAYOUT: OnceLock<ResolvedLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        let mut placements = build_raw_ch1_placements();
        diversify_tripo_orientations(&mut placements);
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
/// HollowTrough, MossVines, MossyBoulder, the curb of the pool) when `foot_y` clears the step lip (`>= top_y - 0.26`)
/// or the deck is a low step-up pad (`top_y - terrain <= 0.34`).
pub fn static_deck_floor(x: f32, z: f32, foot_y: f32) -> Option<f32> {
    let decks = ch1_layout().solids.iter().filter(|c| c.walkable_top && c.is_near(x, z));
    decks.filter_map(|c| c.deck_at(x, z, foot_y)).reduce(f32::max)
}

/// Resolve horizontal circular penetration against all WPE static solids (cylinders, rotated OBBs and pieces of a ring:
/// EarthCliff, MossVines, HollowTrough, trees, boulders, monoliths, chimes, grotto walls, wet fissure,
/// waterwheel, the pool's curb, mother and pedestals). When `restitution > 0`, reflects velocity elastically!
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
    let bounce = |vx: &mut f32, vz: &mut f32, nx: f32, nz: f32, e: f32| {
        let vn = *vx * nx + *vz * nz;
        if vn < 0.0 {
            *vx -= (1.0 + e) * vn * nx;
            *vz -= (1.0 + e) * vn * nz;
        }
    };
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
        bounce(vx, vz, nx, nz, e);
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
        bounce(vx, vz, nx, nz, e);
        true
    };

    let resolve_arc = |x: &mut f32, z: &mut f32, vx: &mut f32, vz: &mut f32, c: &SolidCollider, half_width: f32, e: f32| -> bool {
        let Some(((nx, nz), off)) = c.across_arc(*x, *z) else { return false };
        let side = if off < 0.0 { -1.0 } else { 1.0 };
        let below = c.top_y - foot_y;
        if side > 0.0 && below <= CURB_CLIMB {
            return false; // `deck_at` lifts it onto the curb.
        }
        // A ball beside an edge: the farther it has sunk below it, the more room it needs.
        let room = if below < radius { (radius * radius - (radius - below).powi(2)).sqrt() } else { radius };
        let push = half_width + room - off.abs();
        if push <= 0.0 {
            return false;
        }
        *x += nx * side * push;
        *z += nz * side * push;
        bounce(vx, vz, nx * side, nz * side, e);
        true
    };

    for c in &ch1_layout().solids {
        // Low step-up walkable decks (VineRaft / SoilTile) let player board cleanly onto the top.
        if c.step_up || !c.is_near(*x, *z) {
            continue;
        }
        // If entity clears the walkable top lip, don't push it off sideways!
        let top_clearance = match c.shape {
            SolidShape::Arc { .. } => 0.0,
            _ if c.walkable_top => 0.22,
            _ => 0.05,
        };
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
            SolidShape::Arc { half_width, .. } => resolve_arc(x, z, vx, vz, c, half_width, surface_e),
            SolidShape::Flight { .. } => false,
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
    #[allow(dead_code)]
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
    #[allow(dead_code)]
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

    pub const fn new_resting(
        x: f32,
        y: f32,
        z: f32,
        radius: f32,
        material: WpeMaterialId,
    ) -> Self {
        Self {
            active: true,
            settled: true,
            in_flight: false,
            material,
            radius,
            x,
            y,
            z,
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

    pub fn encode(&self) -> String {
        format!(
            "{},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
            self.active as u8,
            self.settled as u8,
            self.floating_on_water as u8,
            self.x,
            self.y,
            self.z,
            self.vx,
            self.vy,
            self.vz,
        )
    }

    pub fn decode_into(&mut self, s: &str) {
        let mut parts = s.split(',');
        let parse_u8 = |p: Option<&str>| p.and_then(|v| v.parse::<u8>().ok());
        let parse_f32 = |p: Option<&str>| p.and_then(|v| v.parse::<f32>().ok());
        if let (
            Some(active),
            Some(settled),
            Some(floating),
            Some(x),
            Some(y),
            Some(z),
            Some(vx),
            Some(vy),
            Some(vz),
        ) = (
            parse_u8(parts.next()),
            parse_u8(parts.next()),
            parse_u8(parts.next()),
            parse_f32(parts.next()),
            parse_f32(parts.next()),
            parse_f32(parts.next()),
            parse_f32(parts.next()),
            parse_f32(parts.next()),
            parse_f32(parts.next()),
        ) {
            self.active = active != 0;
            self.settled = settled != 0;
            self.floating_on_water = floating != 0;
            self.in_flight = self.active && !self.settled;
            self.x = x;
            self.y = y;
            self.z = z;
            self.vx = vx;
            self.vy = vy;
            self.vz = vz;
            self.settle_timer = 0.0;
            self.just_settled = false;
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

    #[allow(dead_code)]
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

            // 4. Keep dynamic bodies inside playable valley corridors (reflect gently off outer canyon cliffs).
            //    High in the air they sail over the ridge between two lanes.
            let clear = corridor_clearance(self.x, self.z);
            if clear > 1.8 && self.y - self.radius < terrain(self.x, self.z) + 0.9 {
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
// 8. Moving things that meet, are thrown, bounced and blown (docs/WPE.md 4.1 and 9)
// ============================================================================

/// What a moving thing is to the others it may meet. Whoever comes first here gives way to whoever comes later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicClass {
    /// A shell that slides on its back.
    Shell,
    /// A stone of a cairn that has come down, a hand to two hands wide.
    Stone,
    Hero,
    /// A beetle or a turtle on its feet, or lying still.
    Beetle,
    Frog,
    /// A stone ball.
    Ball,
    /// A guard, the shaft of a lift, a post: nothing here moves it.
    Rooted,
}

/// What two that meet do to each other, always told from the one that gives way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContactRule {
    /// Alike in weight they swap the speed they had towards each other and keep that share of it.
    Swap { keeps: f32 },
    /// The first springs back with that share of its speed. The other flies off with at least `launch` metres a second,
    /// or is moved on by `nudge` more.
    Strike { back: f32, launch: f32, nudge: f32 },
    /// Each starts back that fast.
    Recoil { speed: f32 },
    /// The first pushes the other along, so many times as fast as it runs itself.
    Drive { gain: f32 },
    /// The first stops.
    Block,
}

/// The table of docs/WPE.md 4.1. There is no arm for "all others": a new class does not compile before each of its
/// meetings has been thought about.
pub const fn contact_rule(a: DynamicClass, b: DynamicClass) -> ContactRule {
    use ContactRule::*;
    use DynamicClass::*;
    match a {
        Shell => match b {
            Shell => Swap { keeps: 0.90 },
            Stone => Strike { back: 0.50, launch: 0.0, nudge: 4.0 },
            Hero => Strike { back: 0.80, launch: 0.0, nudge: 2.4 },
            Beetle => Strike { back: 0.65, launch: 11.5, nudge: 0.0 },
            Frog => Strike { back: 0.65, launch: 0.0, nudge: 0.0 },
            Ball => Strike { back: 0.50, launch: 0.0, nudge: 0.0 },
            Rooted => Strike { back: 0.80, launch: 0.0, nudge: 0.0 },
        },
        Stone => match b {
            Shell => contact_rule(b, a),
            Stone => Swap { keeps: 0.50 },
            Hero => Strike { back: 0.30, launch: 0.0, nudge: 0.4 },
            Beetle => Strike { back: 0.25, launch: 0.0, nudge: 2.0 },
            Frog => Strike { back: 0.30, launch: 0.0, nudge: 0.0 },
            Ball | Rooted => Strike { back: STONE_BOUNCE, launch: 0.0, nudge: 0.0 },
        },
        Hero => match b {
            Shell | Stone => contact_rule(b, a),
            Ball => Drive { gain: 1.12 },
            Hero | Beetle | Frog | Rooted => Block,
        },
        Beetle => match b {
            Shell | Stone | Hero => contact_rule(b, a),
            Beetle => Recoil { speed: 3.2 },
            Frog | Ball | Rooted => Block,
        },
        Frog => match b {
            Shell | Stone | Hero | Beetle => contact_rule(b, a),
            Frog | Ball | Rooted => Block,
        },
        Ball => match b {
            Shell | Stone | Hero | Beetle | Frog => contact_rule(b, a),
            Ball | Rooted => Block,
        },
        Rooted => match b {
            Shell | Stone | Hero | Beetle | Frog | Ball => contact_rule(b, a),
            Rooted => Block,
        },
    }
}

/// A moving thing as `contact` sees it: a post of that radius and height with its foot at `y`.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub class: DynamicClass,
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub vx: f32,
    pub vz: f32,
    pub radius: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    /// From the first to the second, level.
    pub n: (f32, f32),
    /// How fast they came together.
    pub closing: f32,
}

/// So much of a body's top another may graze without touching it.
pub const GRAZE: f32 = 0.25;

impl Mover {
    /// Whether their heights overlap at all.
    pub fn is_level_with(&self, o: &Mover) -> bool {
        self.y < o.y + o.height - GRAZE && o.y < self.y + self.height - GRAZE
    }

    /// How deep one is in the other.
    #[cfg(test)]
    pub fn overlap(&self, o: &Mover) -> f32 {
        if self.is_level_with(o) { (self.radius + o.radius - (o.x - self.x).hypot(o.z - self.z)).max(0.0) } else { 0.0 }
    }

    pub fn speed(&self) -> f32 {
        self.vx.hypot(self.vz)
    }

    fn shift(&mut self, (nx, nz): (f32, f32), by: f32) {
        (self.x, self.z) = (self.x + nx * by, self.z + nz * by);
    }

    fn kick(&mut self, (nx, nz): (f32, f32), by: f32) {
        (self.vx, self.vz) = (self.vx + nx * by, self.vz + nz * by);
    }
}

/// Whether one body came within `reach` of another during the last `dt`, and which way the other lay at that moment.
/// `apart` leads from the one to the other now, `v` is its speed as seen from the other. A shell that has shot right
/// through in one long frame is caught as well. `None` if they were parting.
fn meeting(apart: (f32, f32), v: (f32, f32), reach: f32, dt: f32) -> Option<(f32, f32)> {
    let before = (apart.0 + v.0 * dt, apart.1 + v.1 * dt);
    let closing = before.0 * v.0 + before.1 * v.1;
    let speed2 = v.0 * v.0 + v.1 * v.1;
    if closing <= 0.0 || speed2 < 1e-6 {
        return None;
    }
    let c = before.0 * before.0 + before.1 * before.1 - reach * reach;
    let t = if c <= 0.0 {
        0.0
    } else {
        let root = closing * closing - speed2 * c;
        if root < 0.0 {
            return None;
        }
        (closing - root.sqrt()) / speed2
    };
    if t > dt {
        return None;
    }
    let n = (before.0 - v.0 * t, before.1 - v.1 * t);
    let long = n.0.hypot(n.1);
    Some(if long > 1e-3 { (n.0 / long, n.1 / long) } else { (v.0 / speed2.sqrt(), v.1 / speed2.sqrt()) })
}

/// Two moving things after a step of `dt`: parts them if they lie in one another, and if they have met changes their
/// speeds as `contact_rule` says. The only place where that is worked out.
pub fn contact(a: &mut Mover, b: &mut Mover, dt: f32) -> Option<Impact> {
    if a.class > b.class {
        return contact(b, a, dt).map(|i| Impact { n: (-i.n.0, -i.n.1), ..i });
    }
    if !a.is_level_with(b) {
        return None;
    }
    let reach = a.radius + b.radius;
    let (apart, v) = ((b.x - a.x, b.z - a.z), (a.vx - b.vx, a.vz - b.vz));
    let d = apart.0.hypot(apart.1);
    let met = meeting(apart, v, reach, dt);
    let n = match met {
        Some(n) => n,
        None if d >= reach => return None,
        None if d > 1e-3 => (apart.0 / d, apart.1 / d),
        None => (1.0, 0.0),
    };
    // Apart along that way, until their rims touch
    let (deep, aside) = (apart.0 * n.0 + apart.1 * n.1, apart.0 * n.1 - apart.1 * n.0);
    let lack = ((reach * reach - aside * aside).max(0.0).sqrt() - deep).max(0.0) + 1e-4;
    let share = if a.class == b.class { 0.5 } else { 1.0 };
    a.shift(n, -lack * share);
    b.shift(n, lack * (1.0 - share));
    let closing = v.0 * n.0 + v.1 * n.1;
    met?;
    match contact_rule(a.class, b.class) {
        ContactRule::Swap { keeps } => {
            a.kick(n, -0.5 * (1.0 + keeps) * closing);
            b.kick(n, 0.5 * (1.0 + keeps) * closing);
        }
        ContactRule::Strike { back, launch, nudge } => {
            let fast = a.speed();
            a.kick(n, -(1.0 + back) * closing);
            if launch > 0.0 {
                (b.vx, b.vz) = (n.0 * fast.max(launch), n.1 * fast.max(launch));
            }
            b.kick(n, nudge);
        }
        ContactRule::Recoil { speed } => {
            (a.vx, a.vz) = (-n.0 * speed, -n.1 * speed);
            (b.vx, b.vz) = (n.0 * speed, n.1 * speed);
        }
        ContactRule::Drive { gain } => {
            let (pace, has) = (a.vx * n.0 + a.vz * n.1, b.vx * n.0 + b.vz * n.1);
            // Rolling at him while he backs away it comes to rest against him.
            let goal = if pace > 0.0 { gain * pace } else { pace };
            b.kick(n, (goal - has).max(0.0));
        }
        ContactRule::Block => a.kick(n, -closing),
    }
    Some(Impact { n, closing })
}

/// How fast a shell that slides slows down, per second.
pub const SHELL_DRAG: f32 = 0.30;
/// Share of its speed into a wall that a shell keeps on the rebound.
pub const SHELL_BOUNCE: f32 = 0.95;

/// Turns a speed against the normal `n` of something that stands fast. `true` if it was.
pub fn rebound(v: &mut (f32, f32), n: (f32, f32), keeps: f32) -> bool {
    let into = v.0 * n.0 + v.1 * n.1;
    if into < 0.0 {
        *v = (v.0 - (1.0 + keeps) * into * n.0, v.1 - (1.0 + keeps) * into * n.1);
    }
    into < 0.0
}

/// Share of its speed a stone of a cairn keeps when it hits something that stands fast.
pub const STONE_BOUNCE: f32 = 0.35;
/// Rolling resistance of such a stone, which is far from round.
pub const STONE_DRAG: f32 = 0.16;
/// So fast a stone has to come to turn a turtle over, and to crack brittle bamboo.
pub const STONE_TURNS: f32 = 2.4;
pub const STONE_CRACKS: f32 = 3.0;

/// A stone that rolls over ground which rises `grade` metres a metre towards +x and +z. Two sevenths of what pulls it
/// down go into its turning. On the flat it comes to rest, on a slope steeper than its resistance it gathers speed.
pub fn roll(v: &mut (f32, f32), grade: (f32, f32), dt: f32) {
    const PULL: f32 = 19.0 * 5.0 / 7.0;
    let steep = grade.0 * grade.0 + grade.1 * grade.1;
    *v = (v.0 - grade.0 * PULL / (1.0 + steep) * dt, v.1 - grade.1 * PULL / (1.0 + steep) * dt);
    let (fast, held) = (v.0.hypot(v.1), PULL * STONE_DRAG / (1.0 + steep).sqrt() * dt);
    let keeps = if fast > held { 1.0 - held / fast } else { 0.0 };
    *v = (v.0 * keeps, v.1 * keeps);
}

/// A long arm that turns close over the ground: too heavy for him to slow it down.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub post: (f32, f32),
    pub reach: f32,
    pub angle: f32,
    /// Radians a second.
    pub turns: f32,
}

impl Arm {
    pub const THICK: f32 = 0.10;
    /// Feet higher than that pass over it.
    pub const TOP: f32 = 0.30;

    /// How long until its front side reaches a body of that radius there, if it does not stop; `None` out of its reach.
    pub fn arrives(&self, (x, z): (f32, f32), radius: f32) -> Option<f32> {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let (dx, dz) = (x - self.post.0, z - self.post.1);
        let r = dx.hypot(dz);
        if r > self.reach + radius || r < 1e-3 {
            return None;
        }
        let half = ((Self::THICK + radius) / r).min(1.0).asin().min(FRAC_PI_2);
        let ahead = ((dz.atan2(dx) - self.angle) * self.turns.signum()).rem_euclid(TAU);
        Some((ahead - half).max(0.0) / self.turns.abs())
    }

    /// Whether it has run into him during the last `dt`, and which way that sends him: on with the arm and a little
    /// outwards. Who follows behind it is not hit.
    pub fn hits(&self, him: &Mover, ground: f32, dt: f32) -> Option<(f32, f32)> {
        if him.y - ground > Self::TOP {
            return None;
        }
        // From where it was a frame ago
        let was = Self { angle: self.angle - self.turns * dt, ..*self };
        was.arrives((him.x, him.z), him.radius).filter(|&t| t <= dt)?;
        let (dx, dz) = (him.x - self.post.0, him.z - self.post.1);
        let r = dx.hypot(dz);
        let ((ox, oz), way) = ((dx / r, dz / r), self.turns.signum());
        Some((0.6 * ox - 0.8 * oz * way, 0.6 * oz + 0.8 * ox * way))
    }
}

/// A wind that comes and goes.
pub struct Gusts;

impl Gusts {
    pub const PACE: f32 = 7.0;
    pub const CALM: f32 = 2.0;
    pub const WARNS: f32 = 0.8;
    pub const BLOWS: f32 = 1.8;
    pub const ROUND: f32 = Self::CALM + Self::WARNS + Self::BLOWS;

    /// `0` calm, up to `1` while it announces itself, and more than that while it blows.
    pub fn phase(time: f32) -> f32 {
        let t = time.rem_euclid(Self::ROUND) - Self::CALM;
        if t < 0.0 { 0.0 } else { t / Self::WARNS }
    }

    pub fn blows(time: f32) -> bool {
        Self::phase(time) >= 1.0
    }
}

/// Whether something of that radius at `rock` keeps the wind, which blows that way, off `(x, z)`.
pub fn in_lee(rock: (f32, f32), radius: f32, (wx, wz): (f32, f32), (x, z): (f32, f32)) -> bool {
    let (dx, dz) = (x - rock.0, z - rock.1);
    let (behind, aside) = (dx * wx + dz * wz, (dz * wx - dx * wz).abs());
    (0.0..4.0 * radius).contains(&behind) && aside < radius + 0.25
}

/// The speeds of the four stones of a cairn, from the lowest to the top one, when something runs into it that way at
/// `pace` metres a second: the higher and smaller, the faster, and each a little to one side.
pub fn topple((x, z): (f32, f32), pace: f32) -> [(f32, f32); 4] {
    let pace = pace.clamp(4.5, 7.0);
    [(0.55, -0.10), (0.70, 0.13), (0.85, -0.05), (1.0, 0.03)].map(|(share, aside): (f32, f32)| {
        let ((s, c), v) = (aside.sin_cos(), share * pace);
        ((x * c - z * s) * v, (x * s + z * c) * v)
    })
}

/// Off the back of whatever he stamps on, up from a flat frog, and up from the crown of a dandelion bug.
pub const STOMP_HOP: f32 = 5.6;
pub const FROG_SPRING: f32 = 15.4;
pub const CROWN_SPRING: f32 = 10.6;

/// What of the wind's pace a body of that form takes on: ink stands firm, but not in the air.
pub fn wind_share(form: super::sim::Form, airborne: bool) -> f32 {
    use super::sim::Form;
    match form {
        Form::Ink if airborne => 0.55,
        Form::Ink => 0.08,
        Form::Earth => 0.02,
        _ => 0.94,
    }
}

/// Hero after a blow: 2.4 m back whatever he would like, with a small hop, and never over the edge.
#[derive(Clone, Copy, Debug, Default)]
pub struct Throw {
    dir: (f32, f32),
    speed: f32,
    left: f32,
}

impl Throw {
    const SPEED: f32 = 6.7;
    const SECS: f32 = 0.36;
    pub const HOP: f32 = 3.4;
    /// Off a round back while he hops: 1.25 m, more than the shell and he need to be clear of each other.
    const SLIP: (f32, f32) = (2.5, 0.5);

    pub fn new(dir: (f32, f32)) -> Self {
        Self { dir, speed: Self::SPEED, left: Self::SECS }
    }

    /// Down the side of a dome on which he came down that way from its middle. Where `stays` says there is no road, he
    /// takes the side nearest to it that has one.
    pub fn slip(dir: (f32, f32), stays: impl Fn(f32, f32) -> bool) -> Self {
        let (speed, left) = Self::SLIP;
        let side = |eighths: f32| {
            let (s, c) = (eighths * std::f32::consts::FRAC_PI_4).sin_cos();
            (dir.0 * c - dir.1 * s, dir.0 * s + dir.1 * c)
        };
        let dir = [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0].map(side).into_iter().find(|d| stays(d.0 * speed * left, d.1 * speed * left));
        Self { dir: dir.unwrap_or_default(), speed, left }
    }

    pub fn flies(&self) -> bool {
        self.left > 0.0
    }

    /// Where he is after `dt`; `stays` says whether a place is still on the road.
    pub fn step(&mut self, dt: f32, (x, z): (f32, f32), stays: impl Fn(f32, f32) -> bool) -> (f32, f32) {
        let t = dt.min(self.left.max(0.0)) * self.speed;
        self.left -= dt;
        let (dx, dz) = (self.dir.0 * t, self.dir.1 * t);
        // At the edge he slides along it.
        [(x + dx, z + dz), (x + dx, z), (x, z + dz)].into_iter().find(|p| stays(p.0, p.1)).unwrap_or((x, z))
    }
}

// ----------------------------------------------------------------------------------------------------------------------
// How land and water lie (docs/WPE.md 5.3 and 9.2)
// ----------------------------------------------------------------------------------------------------------------------

/// The steepest road, in metres of height per metre: 30 degrees, at which loose dry earth just stays where it is.
#[cfg(test)]
pub const ROAD_GRADE: f32 = 0.58;
/// So far the ground that is drawn may lie off the ground he walks on, in the middle of a road.
pub const ROAD_GAP: f32 = 0.12;
/// Roots hold earth up to 45 degrees; beyond that there is bare rock.
pub const TURF_GRADE: f32 = 1.0;
/// The ground round still water stands at least so much higher: the sheet never ends in the air.
pub const SHORE: f32 = 0.05;
/// Between a sheet of water and whatever it runs over there is at least so much room: more than its ripples rise.
#[cfg(test)]
pub const WATER_GAP: f32 = 0.03;
/// Where it falls it keeps farther off: the rock behind it is rough.
pub const FALL_GAP: f32 = 0.10;

/// Water that runs over rock and over its edge as a thin sheet.
pub struct Stream;

impl Stream {
    /// How deep the sheet is where it leaves the rock.
    pub const SHEET: f32 = 0.03;
    /// How far its surface sinks per metre on the way there. By Manning (`n = 0.035`, 5 cm deep) it runs at 0.73 m/s then,
    /// just as fast as it leaves the edge.
    pub const GRADE: f32 = 0.035;
    /// It clings to the rock it comes down: however high the fall, it never gets farther away from the edge than this.
    pub const CLINGS: f32 = 0.30;
    /// Broken into drops it falls no faster.
    pub const FASTEST: f32 = 9.0;

    /// Metres a second at the edge: there water runs exactly as fast as a wave in it.
    pub fn brink() -> f32 {
        (GRAVITY * Self::SHEET).sqrt()
    }

    /// How far before the edge it is, `down` metres below it.
    pub fn out(down: f32) -> f32 {
        let free = Self::brink() * (2.0 * down.max(0.0) / GRAVITY).sqrt();
        free / (1.0 + free / Self::CLINGS)
    }

    /// How fast it is there.
    pub fn pace(down: f32) -> f32 {
        (Self::brink().powi(2) + 2.0 * GRAVITY * down.max(0.0)).sqrt().min(Self::FASTEST)
    }

    /// The pace of a whole fall, as the eye takes it: its height by the time it takes.
    pub fn mean_pace(high: f32) -> f32 {
        const STEPS: usize = 32;
        let step = high / STEPS as f32;
        high / (0..STEPS).map(|k| step / Self::pace((k as f32 + 0.5) * step)).sum::<f32>()
    }
}

/// Which way water between `a` and `b`, each `(x, z, height)`, runs, and how fast in a bed that deep. It only ever runs
/// downhill, and on the level it stands.
pub fn runs(a: (f32, f32, f32), b: (f32, f32, f32), deep: f32) -> Option<((f32, f32), f32)> {
    let (from, to) = if a.2 >= b.2 { (a, b) } else { (b, a) };
    let (dx, dz) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dz);
    let grade = (from.2 - to.2) / long.max(1e-3);
    // A stony bed, by Manning
    (grade > 0.002 && long > 0.1).then(|| ((dx / long, dz / long), (deep.powf(2.0 / 3.0) * grade.sqrt() / 0.035).min(2.0)))
}

/// Whether turf covers ground that steep; `help` is how much steeper than usual it may be where steps hold it.
pub fn is_turf(steep: f32, help: f32) -> bool {
    steep - help < TURF_GRADE
}

/// The first of these points of a sheet of water, `(x, height, z)`, that lies less than `gap` over the `ground`: there rock would
/// come through it.
#[cfg(test)]
pub fn breaks_through(water: impl IntoIterator<Item = (f32, f32, f32)>, gap: f32, ground: impl Fn(f32, f32) -> f32) -> Option<(f32, f32, f32)> {
    water.into_iter().find(|&(x, y, z)| ground(x, z) > y - gap)
}

/// A layer of cool mist on the ground, a little heavier than the air it lies in (docs/WPE.md 5.4 and 9.2).
pub struct Mist;

/// What a body of one form does to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir {
    /// Which share of its own speed the mist round it takes on.
    pub drags: f32,
    /// So far beyond its skin it is felt.
    pub reach: f32,
    /// Up to this height over the ground.
    pub over: f32,
    /// Metres a second it blows out to all sides.
    pub blows: f32,
    /// Share of the mist it dries up in a second.
    pub dries: f32,
}

impl Mist {
    /// How deep it lies: to the middle of Hero, who is 0.72 m high.
    pub const DEPTH: f32 = 0.40;
    /// What is left of gravity in air: the mist is 1 % heavier.
    pub const PULL: f32 = GRAVITY * 0.01;
    /// Seconds after which its eddies have used up two thirds of a movement: about as long as one of them takes to turn over.
    pub const TIRES: f32 = 1.1;
    /// Seconds in which she breathes out as much as is missing. Real mist would take minutes.
    pub const RETURNS: f32 = 5.0;
    /// How its eddies wear down every edge, in square metres a second: left alone, and so much more where it is all stirred up.
    pub const MIXES: [f32; 2] = [0.012, 0.14];
    /// Even undisturbed it runs off: she goes on breathing it out, and it leaves for the rim as fast as such a layer spreads.
    /// So many metres a second there, and which share of that right beside her.
    pub fn runs_off() -> f32 {
        Self::spreads(Self::DEPTH)
    }
    pub const LEAVES: f32 = 0.30;
    /// How much of it gets over the stones of the ring. Through the gaps where the roads come in all of it does.
    pub const SEEPS: f32 = 0.45;
    /// Seconds in which two thirds of what has run off are gone, dissolved in the warmer air over the grass.
    pub const FADES: f32 = 14.0;
    /// It cannot climb: on land so much higher than the court nothing of it is left.
    pub const CLIMBS: f32 = 0.55;
    /// Seconds in which it takes on the speed of what pushes it: it has next to no mass.
    pub const GIVES: f32 = 0.045;
    /// So much more than his own size stays free round Hero.
    pub const CLEAR: f32 = 0.10;
    /// How fast a frog that swells draws it in, right before its mouth.
    pub const GASP: f32 = 1.6;
    /// Where the wind over the altar rises: how wide its eye is, and how fast the mist runs round it.
    pub const EYE: f32 = 1.25;
    pub const SPIN: f32 = 2.4;

    /// How fast it closes a gap: like water behind a dam that has gone, but with next to no gravity.
    pub fn spreads(deep: f32) -> f32 {
        (Self::PULL * deep.max(0.0)).sqrt()
    }

    pub fn stirs(form: super::sim::Form) -> Stir {
        use super::sim::Form;
        let plain = Stir { drags: 0.60, reach: 0.45, over: Self::DEPTH, blows: 0.0, dries: 0.0 };
        match form {
            Form::Ink => plain,
            // Smooth and low, it slips through and leaves a narrow track.
            Form::Water => Stir { drags: 0.35, reach: 0.25, ..plain },
            // It is wind itself, and hovers over what it blows away.
            Form::Wind => Stir { drags: 0.90, reach: 1.60, over: 1.6, blows: 2.2, dries: 0.0 },
            Form::Fire => Stir { reach: 0.90, blows: 0.5, dries: 3.0, ..plain },
            Form::Earth => Stir { drags: 0.70, reach: 0.55, ..plain },
        }
    }

    /// How fast the air leaves from under a body that lands with that share of the hardest blow.
    pub fn ring(form: super::sim::Form, hard: f32) -> f32 {
        use super::sim::Form;
        hard * match form {
            Form::Earth => 5.2,
            Form::Wind => 4.6,
            Form::Ink | Form::Fire => 3.8,
            Form::Water => 3.0,
        }
    }

    /// Where the front of such a ring is after `age` seconds: the same air fills a longer and longer front, so `v r` stays.
    pub fn front(pace: f32, age: f32) -> f32 {
        const FROM: f32 = 0.45;
        (FROM * FROM + 2.0 * pace * FROM * age).sqrt()
    }

    pub fn front_pace(pace: f32, age: f32) -> f32 {
        pace * 0.45 / Self::front(pace, age)
    }
}

/// How a model of the layer `DynamicBody` moves. Something new without an answer fails a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Motion {
    /// Meets others through `contact`.
    Meets(DynamicClass),
    /// Goes with another model.
    PartOf(PropKind),
    /// Flies, bounces and floats as a `WpeBody`.
    Flies,
    /// Its pose follows from what has happened to a mechanism; nothing pushes it.
    Works,
    /// Still has formulas of its own: listed in docs/WPE.md 9.3 under that name.
    NotYet(&'static str),
}

#[allow(dead_code)]
pub const fn motion_of(kind: PropKind) -> Option<Motion> {
    use PropKind::*;
    Some(match kind {
        BeetleShell => Motion::Meets(DynamicClass::Beetle),
        BeetleHead | BeetleLegsA | BeetleLegsB => Motion::PartOf(BeetleShell),
        BurrBud => Motion::Flies,
        BudPetal | BudSepals | BudPollen => Motion::PartOf(BurrBud),
        ResonantStone | PedestalBlossom | SlalomIcicles | SluiceDisc | WaterSprite => Motion::Works,
        RollingBoulder => Motion::NotYet("巨石"),
        PineconeRoller => Motion::NotYet("松果滚子"),
        WindToad => Motion::NotYet("风蟾蜍"),
        BambooBossTurtle => Motion::Meets(DynamicClass::Rooted),
        WindMother | WindSprite | AltarBell | CeilingLatch | StalactiteChimes | HangingChime | DandelionBug => Motion::Works,
        DewJellyfish => Motion::NotYet("小蛸"),
        MatriarchJellyfish => Motion::NotYet("母蛸"),
        SnapShrimp => Motion::NotYet("弹石虾"),
        _ => return None,
    })
}

// ============================================================================
// 9. Mandatory WPE Unit Test Suite (`./scripts/dev.sh test` — Headless CI Gate!)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ActionInput;
    use crate::physics::Environment;
    use crate::save::Save;
    use crate::sim::{Form, Hero};
    use crate::story::Story;
    use crate::scene::RING_CENTER;
    use crate::world_spec::{world_spec, SPRITE_GOAL, SPRITE_TOTAL};
    use std::path::Path;

    const CLASSES: [DynamicClass; 7] = [DynamicClass::Shell, DynamicClass::Stone, DynamicClass::Hero, DynamicClass::Beetle, DynamicClass::Frog, DynamicClass::Ball, DynamicClass::Rooted];

    fn mover(class: DynamicClass, at: (f32, f32), v: (f32, f32)) -> Mover {
        Mover { class, x: at.0, z: at.1, y: 0.0, vx: v.0, vz: v.1, radius: 0.46, height: 0.75 }
    }

    /// Whoever meets whomever, head on, aslant or from behind, at any frame rate and whichever of the two is asked first:
    /// they meet, they do not lie in one another, and they no longer come closer.
    #[test]
    fn every_pair_of_movers_parts_after_it_meets() {
        for (i, j) in (0..49).map(|k| (k / 7, k % 7)) {
            for fps in [20.0, 30.0, 60.0, 144.0] {
                for (aside, other_v) in [(0.0, 0.0), (0.4, 0.0), (-0.7, 0.0), (0.0, -9.0), (0.3, 4.0)] {
                    let dt = 1.0 / fps;
                    let mut a = mover(CLASSES[i], (-3.0, aside), (13.5, 0.0));
                    let mut b = mover(CLASSES[j], (0.0, 0.0), (other_v, 0.0));
                    let mut met = None;
                    for _ in 0..(1.2 * fps) as usize {
                        for m in [&mut a, &mut b] {
                            (m.x, m.z) = (m.x + m.vx * dt, m.z + m.vz * dt);
                        }
                        met = contact(&mut a, &mut b, dt);
                        if met.is_some() {
                            break;
                        }
                    }
                    let what = format!("{:?} into {:?}, {aside} m aside, {other_v} m/s, {fps} fps", a.class, b.class);
                    let met = met.unwrap_or_else(|| panic!("{what}: it goes right through"));
                    assert!(a.overlap(&b) < 1e-3, "{what}: {} m deep", a.overlap(&b));
                    assert!((b.x - a.x) * met.n.0 + (b.z - a.z) * met.n.1 > 0.0, "{what}: they have changed sides");
                    let closing = (a.vx - b.vx) * met.n.0 + (a.vz - b.vz) * met.n.1;
                    assert!(closing < 1e-3, "{what}: still {closing} m/s closer");
                }
            }
        }
    }

    /// A shell comes back from whatever it hits, and nobody gains speed for nothing.
    #[test]
    fn a_shell_comes_back_from_everything_it_hits() {
        for class in CLASSES {
            let mut shell = mover(DynamicClass::Shell, (-0.8, 0.0), (13.5, 0.0));
            let mut other = mover(class, (0.0, 0.0), if class == DynamicClass::Shell { (-13.5, 0.0) } else { (0.0, 0.0) });
            contact(&mut shell, &mut other, 1.0 / 60.0).unwrap();
            assert!(shell.vx < -5.0 && shell.speed() < 13.5, "off {class:?}: {}", shell.vx);
        }
        // Over a jump it slides on, and what parts already is left alone.
        let mut shell = mover(DynamicClass::Shell, (-0.8, 0.0), (13.5, 0.0));
        let mut hero = Mover { y: 0.55, ..mover(DynamicClass::Hero, (0.0, 0.0), (0.0, 0.0)) };
        assert!(contact(&mut shell, &mut hero, 1.0 / 60.0).is_none() && shell.vx == 13.5);
        (hero.y, shell.vx) = (0.0, -13.5);
        assert!(contact(&mut shell, &mut hero, 1.0 / 60.0).is_none() && shell.vx == -13.5);
    }

    #[test]
    fn a_blow_throws_him_as_far_at_any_rate_and_never_over_the_edge() {
        for fps in [20.0, 30.0, 60.0, 144.0] {
            for edge in [f32::MAX, 1.0] {
                let mut t = Throw::new((1.0, 0.0));
                let mut at = (0.0, 0.0);
                while t.flies() {
                    at = t.step(1.0 / fps, at, |x, _| x < edge);
                }
                assert!(if edge > 9.0 { (at.0 - 2.4).abs() < 0.05 } else { (0.6..1.0).contains(&at.0) }, "{at:?} at {fps}");
            }
        }
    }

    /// It hits whoever stands before it exactly once a turn, at any rate, never from behind and never over his feet, and
    /// the jump he has is long enough to let it pass.
    #[test]
    fn a_sweeping_arm_hits_from_its_front_only() {
        for (fps, turns) in [20.0, 30.0, 60.0, 144.0].into_iter().flat_map(|f| [(f, 1.7), (f, 2.3), (f, -2.3)]) {
            let dt = 1.0 / fps;
            for r in [0.6, 1.2, 1.9] {
                let him = mover(DynamicClass::Hero, (r, 0.0), (0.0, 0.0));
                let mut arm = Arm { post: (0.0, 0.0), reach: 2.0, angle: std::f32::consts::PI, turns };
                let (mut hits, mut last) = (0, -9.0f32);
                for t in 0..(std::f32::consts::TAU / turns.abs() * fps) as usize {
                    arm.angle += turns * dt;
                    if let Some((x, z)) = arm.hits(&him, 0.0, dt) {
                        // The same stroke may touch him for several frames.
                        hits += (t as f32 * dt - last > 0.5) as u8;
                        last = t as f32 * dt;
                        assert!(x > 0.0 && z * turns > 0.0 && (x.hypot(z) - 1.0).abs() < 1e-3, "sent {x} {z}");
                    }
                }
                assert_eq!(hits, 1, "{r} m from the post at {fps}, {turns}");
                assert!(arm.hits(&Mover { y: 0.35, ..him }, 0.0, 10.0).is_none(), "over his jump");
                // Just behind it nothing happens.
                arm.angle = 0.6 * turns.signum() + ((Arm::THICK + him.radius) / r).min(1.0).asin() * turns.signum();
                assert!(arm.hits(&him, 0.0, dt).is_none());
            }
        }
        // From when it touches him to when it has passed, 1.2 m out: shorter than his jump stays over it
        let passes = 2.0 * (0.5f32 / 1.2).asin() / 1.7;
        assert!(passes < 0.53, "{passes} s");
    }

    #[test]
    fn a_gust_announces_itself_and_a_rock_keeps_it_off() {
        let at = |t: f32| Gusts::phase(t);
        assert!(at(0.5) == 0.0 && (0.0..1.0).contains(&at(2.4)) && at(2.9) >= 1.0 && at(4.65) == 0.0);
        assert!(!Gusts::blows(2.7) && Gusts::blows(3.0));
        let wind = (0.0, 1.0);
        assert!(in_lee((0.0, 0.0), 0.6, wind, (0.2, 1.5)), "behind the rock");
        assert!(!in_lee((0.0, 0.0), 0.6, wind, (0.2, -1.0)), "before it");
        assert!(!in_lee((0.0, 0.0), 0.6, wind, (1.2, 1.5)) && !in_lee((0.0, 0.0), 0.6, wind, (0.0, 3.0)));
    }

    /// On the flat it comes to rest where friction says, down a slope it gathers speed as an inclined plane says, and the
    /// frame rate has no say in either.
    #[test]
    fn a_stone_rolls_as_the_slope_says_at_any_rate() {
        let run = |v: f32, grade: f32, metres: f32, fps: f32| {
            let (mut v, mut x, mut t) = ((v, 0.0), 0.0f32, 0.0f32);
            while x < metres && t < 20.0 && (v.0 != 0.0 || t == 0.0) {
                roll(&mut v, (grade, 0.0), 1.0 / fps);
                (x, t) = (x + v.0 / fps, t + 1.0 / fps);
            }
            (x, v.0)
        };
        let pull = 19.0 * 5.0 / 7.0;
        for fps in [30.0, 60.0, 144.0] {
            let (far, _) = run(5.0, 0.0, 99.0, fps);
            assert!((far - 25.0 / (2.0 * pull * STONE_DRAG)).abs() < 0.12, "{far} m on the flat at {fps}");
            let (_, end) = run(3.0, -0.357, 4.0, fps);
            let a = pull * (0.357 / 1.1274 - STONE_DRAG / 1.0618);
            assert!((end - (9.0 + 8.0 * a).sqrt()).abs() < 0.12, "{end} m/s down the slope at {fps}");
            assert!(run(3.0, 0.357, 99.0, fps).0 < 1.0, "uphill it does not get far");
        }
        // Left alone on a gentle slope it stays where it is.
        let mut v = (0.0, 0.0);
        (0..60).for_each(|_| roll(&mut v, (0.10, 0.05), 1.0 / 60.0));
        assert_eq!(v, (0.0, 0.0));
        for (x, z) in topple((0.6, 0.8), 6.0) {
            assert!(x * 0.6 + z * 0.8 > 3.2 && x.hypot(z) <= 6.01, "all of it falls away from the blow");
        }
    }

    #[test]
    fn he_slips_off_a_dome_to_a_side_that_has_a_road() {
        for fps in [20.0, 30.0, 60.0, 144.0] {
            for (road, goal) in [(-9.0, (1.25, 0.0)), (0.5, (0.0, 1.25)), (2.0, (0.0, 0.0))] {
                // The road lies on this side of that line, or nowhere.
                let stays = |x: f32, _: f32| road < 1.0 && x < if road < 0.0 { 9.0 } else { road };
                let mut t = Throw::slip((1.0, 0.0), stays);
                let mut at = (0.0, 0.0);
                while t.flies() {
                    at = t.step(1.0 / fps, at, stays);
                }
                assert!((at.0 - goal.0).hypot(at.1 - goal.1) < 0.05, "{at:?} at {fps}, not {goal:?}");
            }
        }
    }

    /// Every model of the layer `DynamicBody` is either known to `contact` or says why not, and what is still to do is
    /// written down for whoever comes next.
    #[test]
    fn water_comes_over_an_edge_as_it_must() {
        assert!((Stream::brink() - 0.755).abs() < 0.01);
        let (mut out, mut pace) = (0.0, 0.0);
        for k in 1..=240 {
            let down = k as f32 * 0.1;
            let (o, p) = (Stream::out(down), Stream::pace(down));
            assert!(o > out && o < Stream::CLINGS, "it only ever gets farther out, but clings: {o} at {down}");
            assert!(p >= pace && p <= Stream::FASTEST);
            (out, pace) = (o, p);
        }
        // Half a metre down it falls almost straight.
        let lean = (Stream::out(0.55) - Stream::out(0.45)) / 0.1;
        assert!(lean < 0.12, "{lean}");
        assert!(Stream::mean_pace(24.0) > Stream::mean_pace(10.0) && Stream::mean_pace(24.0) < Stream::FASTEST);
    }

    #[test]
    fn mist_spreads_slowly_and_gives_way_as_the_forms_do() {
        let pace = Mist::spreads(Mist::DEPTH);
        assert!((0.2..0.4).contains(&pace), "a gap closes at a walking snail's pace, not at once: {pace}");
        // Hero is 0.72 m high: his eyes stay above it.
        assert!(Mist::DEPTH < 0.45);
        let [ink, water, wind, fire, earth] = [Form::Ink, Form::Water, Form::Wind, Form::Fire, Form::Earth].map(Mist::stirs);
        assert!(wind.reach > 2.0 * ink.reach && wind.blows > 1.0 && water.reach < ink.reach && water.drags < ink.drags);
        assert!(fire.dries > 0.0 && [ink, water, wind, earth].iter().all(|s| s.dries == 0.0), "only fire dries it up");
        assert!(Mist::ring(Form::Earth, 1.0) > Mist::ring(Form::Ink, 1.0) && Mist::ring(Form::Ink, 0.0) == 0.0);
        let (near, far) = (0.1, 0.8);
        let flux = |age: f32| Mist::front(3.8, age) * Mist::front_pace(3.8, age);
        assert!((flux(near) - flux(far)).abs() < 1e-3 && Mist::front(3.8, far) > Mist::front(3.8, near));
    }

    #[test]
    fn water_runs_downhill_and_stands_on_the_level() {
        let (low, high) = ((3.0, 4.0, 1.0), (0.0, 0.0, 1.25));
        for (a, b) in [(low, high), (high, low)] {
            let ((x, z), pace) = runs(a, b, 0.2).expect("it is steep enough");
            assert!((x - 0.6).abs() < 1e-5 && (z - 0.8).abs() < 1e-5, "towards the lower end, whichever comes first");
            assert!((1.5..=2.0).contains(&pace));
        }
        assert!(runs(low, (0.0, 0.0, 1.0), 0.2).is_none());
        assert!(runs((0.0, 0.0, 1.1), (5.0, 0.0, 1.0), 0.05).unwrap().1 < runs((0.0, 0.0, 1.3), (5.0, 0.0, 1.0), 0.05).unwrap().1);
    }

    #[test]
    fn rock_in_the_water_is_found() {
        let sheet = [(0.0, 1.0, 0.0), (1.0, 1.0, 0.0), (2.0, 1.0, 0.0)];
        assert_eq!(breaks_through(sheet, WATER_GAP, |_, _| 0.9), None);
        assert_eq!(breaks_through(sheet, WATER_GAP, |x, _| if x > 1.5 { 0.98 } else { 0.0 }), Some(sheet[2]), "too near is through");
    }

    #[test]
    fn every_dynamic_model_says_how_it_moves() {
        let spec = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/WPE.md")).unwrap();
        let debts = spec.split("### 9.3").nth(1).expect("the list of what is still to do");
        for p in PROP_PHYSICS.iter() {
            let dynamic = p.layer == CollisionLayer::DynamicBody;
            assert_eq!(motion_of(p.kind).is_some(), dynamic, "{:?} is in the layer {:?}: say in `motion_of` how it moves", p.kind, p.layer);
            if let Some(Motion::NotYet(name)) = motion_of(p.kind) {
                assert!(debts.contains(name), "{:?} is missing from docs/WPE.md 9.3 as {name}", p.kind);
            }
            if let Some(Motion::PartOf(whole)) = motion_of(p.kind) {
                assert!(!matches!(motion_of(whole), None | Some(Motion::PartOf(_))), "{:?}", p.kind);
            }
        }
        // The document names every class in its table.
        for class in CLASSES {
            assert!(spec.contains(&format!("`{class:?}`")), "docs/WPE.md 4.1 does not know {class:?}");
        }
    }

    #[test]
    fn every_tripo_prop_has_a_valid_wpe_spec_and_matches_the_catalog() {
        assert_eq!(PROP_PHYSICS.len(), PROP_COUNT);
        for (i, spec) in PROP_PHYSICS.iter().enumerate() {
            assert_eq!(spec.kind as usize, i, "PROP_PHYSICS index mismatch for {:?}", spec.kind);
            assert!(spec.bounds_m.iter().all(|&b| b.is_finite() && b > 0.02));
            let mat = spec.material.props();
            assert!(mat.density > 0.0 && mat.density.is_finite());
            assert!((0.0..=1.0).contains(&mat.concentration));
            assert!(mat.gravity_scale > 0.0 && mat.gravity_scale <= 2.0);
            assert!(mat.restitution >= 0.0 && mat.restitution <= 1.6);
            assert!(mat.friction >= 0.0 && mat.air_drag >= 0.0);
            assert!(mat.jump_traction > 0.5 && mat.jump_traction <= 1.0);
        }

        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mat_json = std::fs::read_to_string(manifest.join("assets/scene/materials.json"))
            .expect("assets/scene/materials.json must exist");
        for line in mat_json.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("\"id\": \"") {
                if let Some(id) = rest.strip_suffix("\",") {
                    assert!(material_for_visual_id(id).is_some(), "Missing material id `{id}` in wpe.rs");
                }
            }
        }
        let cat_json = std::fs::read_to_string(manifest.join("assets/scene/catalog.json"))
            .expect("assets/scene/catalog.json must exist");
        let props_dir = manifest.join("assets/scene/props");
        for spec in &PROP_PHYSICS {
            let needle = format!("\"id\": \"{}\"", spec.catalog_id);
            assert!(cat_json.contains(&needle), "Prop {:?} missing from catalog.json", spec.kind);
            assert!(props_dir.join(spec.glb).is_file(), "Prop {:?} GLB missing", spec.kind);
        }
    }

    #[test]
    fn chemistry_rules_and_snow_ice_materials_are_consistent() {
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
            WpeMaterialId::PackedSnow,
            WpeMaterialId::GlazeIce,
        ];
        for id in all {
            let m = id.props();
            assert_eq!(m.id, id);
            assert!(m.density > 0.0);
        }
        let stone = WpeMaterialId::Stone.props();
        let snow = WpeMaterialId::PackedSnow.props();
        let ice = WpeMaterialId::GlazeIce.props();
        assert!(snow.friction < stone.friction * 0.4, "PackedSnow must slip noticeably more than Stone");
        assert!(ice.friction < snow.friction * 0.5, "GlazeIce must slip much more than PackedSnow");
        assert!(snow.jump_traction < 0.90 && ice.jump_traction < snow.jump_traction);
        assert!(WpeMaterialId::FloralBud.props().floats_on_water());
        assert!(WpeMaterialId::BounceMushroom.props().restitution > 1.1);
    }

    #[test]
    fn snow_and_ice_materials_reduce_grip_and_first_jump_impulse_in_hero_sim() {
        // Measure braking slide distance and single-jump apex on dry Stone vs PackedSnow vs GlazeIce!
        let measure = |mat: WpeMaterialId| -> (f32, f32) {
            let mut hero = Hero::new();
            hero.surface_mat = Some(mat);
            hero.surface_mat_override = Some(mat);
            hero.vx = 3.8;
            let x0 = hero.x;
            for _ in 0..40 {
                hero.step(1. / 60., ActionInput::default(), |_| {});
            }
            let slide_dist = (hero.x - x0).abs();

            let mut j_hero = Hero::new();
            j_hero.surface_mat = Some(mat);
            j_hero.surface_mat_override = Some(mat);
            let mut max_h = 0.0_f32;
            for f in 0..55 {
                let inp = ActionInput { jump_pressed: f == 0, ..Default::default() };
                j_hero.step(1. / 60., inp, |_| {});
                max_h = max_h.max(j_hero.height);
            }
            (slide_dist, max_h)
        };

        let (stone_slide, stone_jump) = measure(WpeMaterialId::Stone);
        let (snow_slide, snow_jump) = measure(WpeMaterialId::PackedSnow);
        let (ice_slide, ice_jump) = measure(WpeMaterialId::GlazeIce);

        assert!(
            snow_slide > stone_slide * 1.8 && ice_slide > snow_slide * 1.8,
            "Slip hierarchy violated: stone={stone_slide:.2}m, snow={snow_slide:.2}m, ice={ice_slide:.2}m"
        );
        assert!(
            snow_jump < stone_jump - 0.22 && ice_jump < snow_jump - 0.12,
            "First-jump traction damping violated: stone={stone_jump:.2}m, snow={snow_jump:.2}m, ice={ice_jump:.2}m"
        );
    }

    #[test]
    fn east_mountain_hard_mushroom_gates_exceed_hero_double_jump_yet_clear_with_mushroom() {
        // Measure Hero pure Origin Ink double-jump apex (no mushroom):
        let mut h = Hero::new();
        let mut double_jump_apex = 0.0_f32;
        for f in 0..90 {
            let inp = ActionInput { jump_pressed: f == 0 || f == 20, ..Default::default() };
            h.step(1. / 60., inp, |_| {});
            double_jump_apex = double_jump_apex.max(h.height);
        }
        // Mushroom single launch apex + mid-air double jump:
        let mush_single_apex = (MUSHROOM_LAUNCH_VY * MUSHROOM_LAUNCH_VY) / (2.0 * GRAVITY);
        let mush_plus_double = mush_single_apex + 0.90;

        let ws = world_spec();
        let mut hard_cliff_count = 0usize;
        for cp in &ws.mountain_layers {
            if cp.kind == crate::world_spec::TrailKind::MountainMushroomCliff {
                let dy = cp.end[1] - cp.start[1];
                assert!(
                    dy > double_jump_apex + 0.5,
                    "Mountain Layer {} mushroom cliff ({dy:.2}m) must strictly exceed Hero double jump ({double_jump_apex:.2}m)!",
                    cp.layer
                );
                assert!(
                    mush_plus_double > dy + 0.45,
                    "Mountain Layer {} mushroom cliff ({dy:.2}m) must be reliably clearable via Bounce Mushroom ({mush_plus_double:.2}m)!",
                    cp.layer
                );
                hard_cliff_count += 1;
            }
        }
        assert!(hard_cliff_count >= 8, "Expected >= 8 hard mushroom-gated cliffs across 36 mountain layers");
    }

    #[test]
    fn all_ch1_static_props_are_grounded_with_zero_clipping() {
        let layout = ch1_layout();
        assert_eq!(
            layout.audit.remaining_floating, 0,
            "WPE found {} floating static props: {:?}",
            layout.audit.remaining_floating, layout.audit.notes
        );
        assert_eq!(
            layout.audit.remaining_clipping, 0,
            "WPE found {} clipping static props: {:?}",
            layout.audit.remaining_clipping, layout.audit.notes
        );
        for (idx, p) in layout.placements.iter().enumerate() {
            let gap = floating_gap(p);
            assert!(
                gap <= MAX_FLOAT_GAP_M,
                "Prop #{idx} {:?} at ({:.2},{:.2},{:.2}) floats by {:.3}m",
                p.kind, p.x, p.y, p.z, gap
            );
        }
        // Verify root arches remain strictly embedded underground
        for (i, arch) in ROOT_ARCHES.iter().enumerate() {
            let ya = terrain(arch.ax, arch.az) - arch.a_embed;
            let yb = terrain(arch.bx, arch.bz) - arch.b_embed;
            assert!(ya <= terrain(arch.ax, arch.az) - 0.12, "Root arch #{i} start floats");
            assert!(yb <= terrain(arch.bx, arch.bz) - 0.12, "Root arch #{i} end floats");
        }
    }

    #[test]
    fn wpe_auto_detects_and_fixes_floating_roots_and_solid_clipping() {
        let tx = RING_CENTER.0 + 4.4;
        let tz = RING_CENTER.1 - 4.0;
        let floating_tree = PropPlacement {
            kind: PropKind::CliffTree,
            x: tx,
            y: terrain(tx, tz) - 0.16,
            z: tz,
            rot: [0.0, 0.48, 0.0],
            leans: [0.0; 2],
            scale: [1.08, 1.08, 1.08],
            tint: [1.0, 1.0, 1.0],
            moss: 0.0,
            cull_radius: 5.5,
            pinned: false,
        };
        assert!(floating_gap(&floating_tree) > 0.70);

        let b1 = PropPlacement {
            kind: PropKind::MossyBoulder,
            x: RING_CENTER.0 - 3.2,
            y: terrain(RING_CENTER.0 - 3.2, RING_CENTER.1) + 0.50,
            z: RING_CENTER.1,
            rot: [0.0, 0.0, 0.0],
            leans: [0.0; 2],
            scale: [1.0, 1.0, 1.0],
            tint: [1.0, 1.0, 1.0],
            moss: 0.0,
            cull_radius: 2.2,
            pinned: false,
        };
        let b2 = PropPlacement {
            kind: PropKind::MossyBoulder,
            x: RING_CENTER.0 - 3.0,
            y: terrain(RING_CENTER.0 - 3.0, RING_CENTER.1) - 0.10,
            z: RING_CENTER.1,
            rot: [0.0, 0.0, 0.0],
            leans: [0.0; 2],
            scale: [1.0, 1.0, 1.0],
            tint: [1.0, 1.0, 1.0],
            moss: 0.0,
            cull_radius: 2.2,
            pinned: false,
        };
        let mut test_scene = vec![floating_tree, b1, b2];
        let report = validate_and_fix_placements(&mut test_scene);
        assert!(report.floating_fixed >= 2 && report.clipping_fixed >= 1);
        assert_eq!(report.remaining_floating, 0);
        assert_eq!(report.remaining_clipping, 0);
    }

    #[test]
    fn rescuing_sprites_awakens_water_mother_and_unlocks_water_morph_exit() {
        let mut env = Environment::new();
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        assert_eq!(hero.unlocked_forms, 1, "Hero begins Chapter 1 with Origin Ink only");
        assert!(!story.encounters.water_mother_awakened);

        // Collect enough sprites, 3 or more in each wing
        for i in 0..SPRITE_GOAL {
            story.encounters.sprites[i].rescued = true;
        }
        hero.teleport_to(SANCTUARY_POOL.0, SANCTUARY_POOL.1 + 5.5);
        let mut saw_awake = false;
        for _ in 0..60 * 8 {
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
            if story.encounters.water_mother_awakened && !saw_awake {
                saw_awake = true;
            }
            if saw_awake && !story.is_input_locked() {
                break;
            }
        }
        assert!(story.encounters.water_mother_awakened, "Collecting >= 12 Water Sprites must awaken Water Spirit Mother");
        assert!(!story.encounters.water_blessing_received && hero.unlocked_forms == 1, "Water form waits for pool rim blessing ritual");
        story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        assert!(story.encounters.near_mother_blessing);
        story.begin_water_blessing_ritual(&mut |_| {});
        for _ in 0..60 * 11 {
            hero.step(1. / 60., Default::default(), |_| {});
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        }
        assert!(story.encounters.water_blessing_received, "Resonating at Sanctuary Pool must grant the Water blessing");
        assert!(hero.unlocked_forms >= 2, "Receiving Water Mother blessing must unlock Form::Water!");
        assert_eq!(hero.form, Form::Water, "Hero should morph into Water form upon receiving the skill");

        // Verify persistence round-trip preserves rescued sprites, awakened mother, unlocked forms & resting Burr-Bud!
        let ws = world_spec();
        story.lanterns_lit[0] = true;
        story.lanterns_lit[2] = true;
        story.last_lantern = Some(2);
        story.encounters.burr_buds[0].launch((ws.burr_buds[0].x, terrain(ws.burr_buds[0].x, ws.burr_buds[0].z) + 0.5, ws.burr_buds[0].z), (4.5, 4.4, -2.0));
        for _ in 0..500 {
            story.encounters.burr_buds[0].step(1. / 60., [0.0, 0.0]);
            if story.encounters.burr_buds[0].settled {
                break;
            }
        }
        assert!(story.encounters.burr_buds[0].settled);
        let saved_bud = story.encounters.burr_buds[0];

        let mut save = Save::default();
        story.write_to_save(&hero, &mut save);
        let serialized = save.serialize_for_test();
        let mut reloaded = Save::default();
        reloaded.deserialize_for_test(&serialized);

        let mut hero2 = Hero::new();
        let mut story2 = Story::new();
        story2.restore_from_save(&reloaded, Some(&mut hero2));
        assert!(story2.encounters.water_mother_awakened);
        assert!(hero2.unlocked_forms >= 2);
        assert_eq!(story2.encounters.rescued_count(), SPRITE_GOAL);
        assert!(story2.lanterns_lit[0] && story2.lanterns_lit[2]);
        assert!((story2.encounters.burr_buds[0].x - saved_bud.x).abs() < 0.02);
        assert_eq!(story2.encounters.sprites.len(), SPRITE_TOTAL);
    }

    #[test]
    fn mushroom_bounce_compresses_and_launches_hero_end_to_end() {
        let mut env = Environment::new();
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        let sh0 = story.encounters.shrooms[0];
        let cap_y = sh0.cap_top_y();
        hero.teleport_to_xyz(sh0.x, cap_y + 0.04, sh0.z);

        let mut saw_compress = false;
        let mut peak_vy = 0.0f32;
        for _ in 0..20 {
            hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
            env.step(1. / 60., &mut hero, ActionInput::default(), |_| {});
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
            if story.encounters.shrooms[0].pad.is_compressing() {
                saw_compress = true;
            }
            peak_vy = peak_vy.max(hero.vy);
        }
        assert!(saw_compress, "Standing on a bounce mushroom must visibly compress the cap first!");
        assert!(
            peak_vy >= MUSHROOM_LAUNCH_VY - 0.5,
            "Mushroom must launch Hero with high elastic rebound vy >= {:.1}, got {peak_vy:.2}",
            MUSHROOM_LAUNCH_VY - 0.5
        );
    }

    #[test]
    fn tripo_same_kind_neighbors_have_diverse_orientations_and_scales() {
        let layout = ch1_layout();
        let mut checked_pairs = 0usize;
        for i in 0..layout.placements.len() {
            let a = layout.placements[i];
            if !is_diversifiable_tripo_kind(a.kind) {
                continue;
            }
            for j in (i + 1)..layout.placements.len() {
                let b = layout.placements[j];
                if a.kind != b.kind {
                    continue;
                }
                let dist = (a.x - b.x).hypot(a.z - b.z);
                if dist <= 24.0 {
                    checked_pairs += 1;
                    let diff_deg = angular_diff_rad(a.rot[1], b.rot[1]).to_degrees();
                    assert!(
                        diff_deg >= 28.0,
                        "Nearby same-kind Tripo {:?} (#{i} & #{j}, dist={dist:.1}m) share too-similar yaw ({diff_deg:.1}°)",
                        a.kind
                    );
                }
            }
        }
        assert!(checked_pairs >= 20, "Expected >= 20 neighboring same-kind Tripo pairs audited, got {checked_pairs}");
    }
}
