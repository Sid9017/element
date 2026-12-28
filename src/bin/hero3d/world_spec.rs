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
use std::ops::Range;
use std::sync::OnceLock;

#[path = "valley_paths.rs"]
pub mod valley_paths;
use valley_paths::{Verge, BOULDER_RUN, BOWL_CENTER, BOWL_RADIUS, BOWL_TRAIL, BOULDER_RUN_BRAMBLE, LEDGES, LEDGE_LINKS, PATHS, ROOMS, UNLOCK_BRAMBLE};
#[path = "verges.rs"]
pub mod verges;
use verges::VergePiece;

/// Where the east mountain's trail winds round, `(x, z)`.
pub const MOUNTAIN_AXIS: (f32, f32) = (150.0, 0.0);
/// No ground on the map rises higher.
pub const HIGHEST_GROUND: f32 = 126.0;
pub const WORLD_MIN_X: f32 = -280.0;
pub const WORLD_MAX_X: f32 = 280.0;
pub const WORLD_MIN_Z: f32 = -260.0;
pub const WORLD_MAX_Z: f32 = 260.0;

/// Hero rescue threshold to awaken the Water Spirit Mother & learn Water Morph:
/// 15 total sprites (12 mainline + 3 gold-crown hidden); awakening requires >= 12 collected AND >= 3 from each of East/West/NW wings.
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
    /// Sheer drop onto a lower lane: Hero may jump down but never climb back.
    OneWayLedge,
}

/// Bank that rises outside a lane edge. The camera looks north from the south, so `front`
/// (camera side) stays low enough to never hide Hero while `back` closes off the view behind.
#[derive(Clone, Copy, Debug)]
pub struct Bank {
    pub back: f32,
    pub front: f32,
    /// Metres from the lane edge to the top of the bank.
    pub run: f32,
}

impl Bank {
    pub const fn of(kind: TrailKind) -> Self {
        let (back, front, run) = match kind {
            TrailKind::NwSilvergrass => (1.15, 0.55, 2.4),
            TrailKind::NwBowlArena => (2.4, 1.4, 1.8),
            TrailKind::WestCreekBank => (2.8, 1.1, 1.8),
            TrailKind::WestBoulderChute => (2.6, 1.3, 1.7),
            TrailKind::NorthFinale => (3.4, 1.2, 2.2),
            TrailKind::HubPlaza => (2.0, 0.9, 2.2),
            TrailKind::MainPath | TrailKind::OneWayLedge => (2.0, 0.9, 1.8),
            _ => (3.0, 1.3, 2.2),
        };
        Self { back, front, run }
    }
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
    /// `0` = always open, otherwise the bit in the unlock mask that opens this lane.
    pub unlock_id: u8,
    /// `false` = only shapes the ground (creek bed); never part of the walkable corridor.
    pub walkable: bool,
    /// Half-width of the trodden dirt ribbon along the centre line (`0` = none).
    pub dirt: f32,
    pub bank: Bank,
    pub verge: Verge,
}

/// `(x, z, elevation)` of a lane node.
type Node = (f32, f32, f32);

/// How much of a lane's width is bare earth; grass grows over the rest.
const TRAIL_SHARE: f32 = 0.42;

impl TrailSeg {
    pub fn new(a: Node, b: Node, hw: f32, kind: TrailKind) -> Self {
        Self {
            ax: a.0,
            az: a.1,
            ay: a.2,
            bx: b.0,
            bz: b.1,
            by: b.2,
            hw,
            kind,
            mountain_layer: 0,
            unlock_id: 0,
            walkable: true,
            dirt: hw * TRAIL_SHARE,
            bank: Bank::of(kind),
            verge: match kind {
                TrailKind::NorthFinale | TrailKind::MountainMushroomCliff | TrailKind::MountainIceRamp | TrailKind::OneWayLedge => Verge::Bare,
                TrailKind::NwSilvergrass | TrailKind::NwBowlArena => Verge::Ruins,
                _ => Verge::Wild,
            },
        }
    }

    pub fn length_2d(self) -> f32 {
        (self.bx - self.ax).hypot(self.bz - self.az)
    }

    pub fn length_3d(self) -> f32 {
        let h = self.length_2d();
        h.hypot(self.by - self.ay)
    }

    /// Closest point on the centre line: `(u along the lane, distance, offset x, offset z)`.
    #[inline]
    pub fn project(&self, x: f32, z: f32) -> (f32, f32, f32, f32) {
        let dx = self.bx - self.ax;
        let dz = self.bz - self.az;
        let len2 = (dx * dx + dz * dz).max(0.0001);
        let u = (((x - self.ax) * dx + (z - self.az) * dz) / len2).clamp(0.0, 1.0);
        let (ox, oz) = (x - self.ax - dx * u, z - self.az - dz * u);
        (u, ox.hypot(oz), ox, oz)
    }

    #[inline]
    pub fn edge_dist(&self, x: f32, z: f32) -> f32 {
        self.project(x, z).1 - self.hw
    }

    /// Lane height at `u` along and `dist` metres away from the centre line.
    #[inline]
    pub fn elev_at(&self, u: f32, dist: f32) -> f32 {
        let rise = self.by - self.ay;
        match self.kind {
            // Hard mushroom cliff: sharp vertical cliff step at u = 0.55 so walking up is impossible!
            TrailKind::MountainMushroomCliff => self.ay + rise * smooth(0.47, 0.56, u),
            TrailKind::OneWayLedge => self.ay + rise * smooth(LEDGE_U - 0.06, LEDGE_U + 0.06, u),
            // Snow steps: crisp stepped terrace risers requiring double-jump timing on snow!
            TrailKind::MountainSnowTrail => {
                let s = (u * 3.0).floor() / 3.0 + smooth(0.18, 0.42, (u * 3.0).fract()) / 3.0;
                self.ay + rise * s.clamp(0.0, 1.0)
            }
            // Saddle dip: realistic dip -2.6m at mid-span before surging up!
            TrailKind::MountainSaddle => {
                let dip = (u * std::f32::consts::PI).sin().powi(2) * 2.6;
                self.ay + rise * smooth(0.0, 1.0, u) - dip
            }
            // Sunken billiard bowl: flat floor, rim curling up so shells roll back inside.
            TrailKind::NwBowlArena => self.ay + smooth(6.5, 12.5, dist) * 1.9,
            TrailKind::MountainTrail | TrailKind::MountainSteps | TrailKind::MountainIceRamp => {
                self.ay + rise * smooth(0.0, 1.0, u)
            }
            _ => self.ay + rise * u,
        }
    }
}

/// Where along a `OneWayLedge` the sheer face stands.
const LEDGE_U: f32 = 0.46;

/// One-way drop: may be crossed along `(nx, nz)` (downhill) but never back.
#[derive(Clone, Copy, Debug)]
pub struct OneWayDrop {
    pub x: f32,
    pub z: f32,
    pub nx: f32,
    pub nz: f32,
    pub half: f32,
}

/// Round walkable pocket around a puzzle node that sits beside its lane.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub unlock_id: u8,
}

/// Cluster of tall crags standing in the island between two lanes.
#[derive(Clone, Copy, Debug)]
pub struct RockScreen {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub h: f32,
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
    /// Radius of a round upper side, like that of a log; `0` = flat.
    pub round: f32,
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

    /// Height of its upper side at `(x, z)`.
    pub fn top_at(&self, x: f32, z: f32) -> f32 {
        if self.round == 0.0 {
            return self.top_y;
        }
        let (s, c) = self.yaw.sin_cos();
        let aside = ((z - self.z) * c - (x - self.x) * s).clamp(-self.round, self.round);
        self.top_y - self.round + (self.round * self.round - aside * aside).sqrt()
    }
}

/// A flight of dry-stone steps (#40) between two low walls.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    /// The middle of its front edge, at the foot of its lowest step.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// The way up, counted like the heading of a platform.
    pub yaw: f32,
    pub run: f32,
    pub rise: f32,
    /// The lowest one of its run: open ground lies before it.
    first: bool,
}

impl Flight {
    /// How far up its steps `(x, z)` lies, counted from their front edge, and how far beside their middle.
    pub fn place(&self, x: f32, z: f32) -> (f32, f32) {
        let ((s, c), (dx, dz)) = (self.yaw.sin_cos(), (x - self.x, z - self.z));
        (dx * c + dz * s, (dz * c - dx * s).abs())
    }
}

/// Half the width of a flight between its walls, and with them.
pub const FLIGHT_FREE: f32 = 1.60;
pub const FLIGHT_HALF: f32 = 2.40;

/// Something built into a slope. The ground is cut away under it, so that it never comes through.
#[derive(Clone, Copy, Debug)]
enum Cut {
    Deck(SolidPlatform),
    Flight(Flight),
}

impl Cut {
    /// How high the ground may lie at `(x, z)`, a point `clear` metres outside the nearest lane.
    fn lid(&self, x: f32, z: f32, clear: f32) -> Option<f32> {
        /// How much further than its edge it can matter.
        const BEYOND: f32 = 4.0;
        /// How steeply the ground may rise again behind it.
        const BANK: f32 = 1.5;
        let (at, yaw, half) = match self {
            Self::Deck(p) => ((p.x, p.z), p.yaw, p.rx),
            Self::Flight(f) => ((f.x, f.z), f.yaw, f.run),
        };
        let (dx, dz) = (x - at.0, z - at.1);
        if dx * dx + dz * dz > (half + FLIGHT_HALF + BEYOND).powi(2) {
            return None;
        }
        let (s, c) = yaw.sin_cos();
        let (along, aside) = (dx * c + dz * s, (dz * c - dx * s).abs());
        Some(match self {
            // A lane that ends on a deck comes up to its planks.
            Self::Deck(p) => {
                let off = (along.abs() - p.rx).max(0.0).hypot((aside - p.rz).max(0.0));
                p.top_y - 0.08 - 0.50 * smooth(0.0, 0.6, clear) + BANK * (off - 0.4).max(0.0)
            }
            Self::Flight(f) => {
                let up = along.clamp(0.0, f.run);
                let off = (along - up).hypot((aside - FLIGHT_HALF).max(0.0));
                // Under the steps, and a hand's breadth up the outside of the walls
                let under = -0.14 * if f.first { smooth(0.0, 0.6, along) } else { 1.0 };
                f.y + f.rise / f.run * up + under + (0.10 - under) * smooth(FLIGHT_FREE, FLIGHT_FREE + 0.3, aside) + BANK * off
            }
        })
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeetleKind {
    /// Classic Mossy Shell-Beetle: patrol/chase -> stomp belly-up -> kick shell.
    Mossy,
    /// Mid-mountain Fungus-Back Beetle: carries a live red bounce mushroom on its shell!
    /// Stomping it BOTH stuns it AND super-bounces Hero high into the air (`vy = 11.2 m/s`).
    FungusBack,
    /// High-alpine Frost-Charger Beetle (`1.22×` scale, ice-blue shell): telegraphs & charges fast;
    /// kicking its heavy frosted shell shatters ice-sealed rock piles!
    FrostCharger,
}

#[derive(Clone, Copy, Debug)]
pub struct BeetleSpec {
    pub home_x: f32,
    pub home_z: f32,
    pub patrol_dx: f32,
    pub patrol_dz: f32,
    pub arena_id: u8, // 0 = NW Lower Pasture, 1 = NW Bowl Arena, 2 = West Ridge, 3 = East Mountain
    pub kind: BeetleKind,
}

/// Rolling Spiky Pinecone Roller on steep East Mountain slopes.
#[derive(Clone, Copy, Debug)]
pub struct PineconeSpec {
    pub start: (f32, f32, f32),
    pub end: (f32, f32, f32),
    pub speed: f32,
}

/// Wind-Puff Moss Toad perched along East Mountain cliffs/bridges: puffs wind gusts,
/// and when stomped flattens to emit a temporary rising updraft launch column!
#[derive(Clone, Copy, Debug)]
pub struct WindToadSpec {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub frost: bool,
}

/// Smashable cracked rock / ice-sealed boulder pile along East Mountain bowling lanes.
#[derive(Clone, Copy, Debug)]
pub struct EastSmashPileSpec {
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub icy: bool,
}

/// Ancient mountain Stone Gate straddling an East Mountain trail directly uphill of a patrolling beetle:
/// Hero stomps the beetle and kicks its shell into the cracked stone door to smash the gate open!
#[derive(Clone, Copy, Debug)]
pub struct EastStoneGateSpec {
    pub x: f32,
    pub z: f32,
    pub dir_x: f32,
    pub dir_z: f32,
    pub icy: bool,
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

    /// Whether `(x, z)` may lie less than `out` metres off this water: a quick no for most of the valley.
    #[inline]
    pub fn may_reach(&self, x: f32, z: f32, out: f32) -> bool {
        let (bx, bz) = if self.is_circle { (self.ax, self.az) } else { (self.bx, self.bz) };
        let reach = self.radius + out + 0.46; // more than the shore ever wanders
        let near = |v: f32, a: f32, b: f32| v > a.min(b) - reach && v < a.max(b) + reach;
        near(x, self.ax, bx) && near(z, self.az, bz)
    }

    /// How far the ground at `(x, z)` is dug out for this water: `1` on its bed, `0` from `out` metres off its shore.
    #[inline]
    fn carve(&self, x: f32, z: f32, inside: f32, out: f32) -> f32 {
        if self.may_reach(x, z, out) { 1.0 - smooth(inside, out, self.sdf(x, z)) } else { 0.0 }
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
    pub pinecones: Vec<PineconeSpec>,
    pub wind_toads: Vec<WindToadSpec>,
    pub east_smash_piles: Vec<EastSmashPileSpec>,
    pub east_stone_gates: Vec<EastStoneGateSpec>,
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
    /// Two stone drums on each other in the wheel's basin: the droplet on them is within reach of the risen dock only.
    pub west_drums: (f32, f32),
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
    pub east_shortcut_logs: [(f32, f32, f32); 3],
    pub east_fragile_pillars: Vec<(f32, f32, f32)>,
    pub east_slalom_start: (f32, f32, f32),
    pub east_slalom_gates: [(f32, f32, f32, f32); 6],
    pub east_wind_shelters: Vec<(f32, f32, f32)>,
    /// Zone 1 Foothill bonus Seesaw Lever + downhill rolling boulder bowling lane on East L02.
    pub east_wedge_pos: (f32, f32),
    pub east_boulder_lane: [(f32, f32, f32); 4],
    /// Zone 1 Foothill mountain spring stone basin on East L02 where Burr-Bud #2 blooms into a giant spring pad!
    pub east_bud_basin: (f32, f32, f32),
    pub north_waterfall_cleft: (f32, f32, f32),
    /// What stands here and there beside the lanes.
    pub verges: Vec<VergePiece>,
    /// The solid parts of `verges` as `(x, z, radius)`.
    pub verge_posts: Vec<(f32, f32, f32)>,
    pub one_way_drops: Vec<OneWayDrop>,
    /// Dead ends that pay off: standing there clears a wide patch of map mist.
    pub lookouts: Vec<(f32, f32)>,
    /// Crags that hide the far side of a fork.
    pub rock_screens: Vec<RockScreen>,
    /// The steps up to the spring, from below.
    pub flights: Vec<Flight>,
    cuts: Vec<Cut>,
    pads: Vec<Pad>,

    // 4m cells listing only what can matter inside each cell, for fast O(1) queries across 560m × 520m
    ground_cells: CellIndex,
    corridor_cells: CellIndex,
}

/// Flat per-cell candidate lists over the whole world.
struct CellIndex {
    start: Vec<u32>,
    items: Vec<u16>,
}

const CELL: f32 = 4.0;
const CELLS_X: usize = ((WORLD_MAX_X - WORLD_MIN_X) / CELL) as usize;
const CELLS_Z: usize = ((WORLD_MAX_Z - WORLD_MIN_Z) / CELL) as usize;
/// Half diagonal of a cell: the farthest a point can be from its cell centre.
const CELL_REACH: f32 = CELL * std::f32::consts::FRAC_1_SQRT_2;
/// Lanes farther than this outside the nearest one no longer shape the ground.
const BLEND_REACH: f32 = 5.0;
const BLEND_RATE: f32 = 1.45;
/// Beyond this distance from any lane the backdrop hills take over.
const BACKDROP_DIST: f32 = 48.0;
/// Most lanes that may matter inside one cell.
const CELL_MAX: usize = 48;
/// Horizontal direction from Hero toward the camera.
pub const CAMERA_SIDE: (f32, f32) = (0.310, 0.951);
/// Metres the camera's sight line climbs per metre of ground on its way up to the camera.
pub const SIGHT_RISE: f32 = 0.745;
/// Hero stops this far inside the waterline: shores are banks, landings are lanes.
const SHORE_INSET: f32 = 0.35;

impl CellIndex {
    /// Lists, per cell, every item that can be the nearest one (or within `slack` of it) somewhere in
    /// that cell. `dist` returns the item's distance and whether it may bound the search.
    fn build(count: usize, slack: f32, dist: impl Fn(usize, f32, f32) -> Option<(f32, bool)>) -> Self {
        const TILE: usize = 8;
        let pick = |from: &[u16], x: f32, z: f32, reach: f32| -> Vec<u16> {
            let found: Vec<(u16, f32, bool)> =
                from.iter().filter_map(|&i| dist(i as usize, x, z).map(|(d, bounds)| (i, d, bounds))).collect();
            let nearest = found.iter().filter(|f| f.2).fold(f32::INFINITY, |m, f| m.min(f.1));
            if nearest > BACKDROP_DIST + reach - CELL_REACH {
                return Vec::new();
            }
            let limit = (nearest + reach).max(0.0) + slack + reach;
            found.iter().filter(|f| f.1 <= limit).map(|f| f.0).collect()
        };
        let all: Vec<u16> = (0..count as u16).collect();
        let tiles_x = CELLS_X.div_ceil(TILE);
        let tile_m = TILE as f32 * CELL;
        let tiles: Vec<Vec<u16>> = (0..tiles_x * CELLS_Z.div_ceil(TILE))
            .map(|t| {
                let x = WORLD_MIN_X + ((t % tiles_x) as f32 + 0.5) * tile_m;
                let z = WORLD_MIN_Z + ((t / tiles_x) as f32 + 0.5) * tile_m;
                pick(&all, x, z, CELL_REACH * TILE as f32)
            })
            .collect();
        let mut start = Vec::with_capacity(CELLS_X * CELLS_Z + 1);
        let mut items = Vec::new();
        start.push(0);
        for iz in 0..CELLS_Z {
            for ix in 0..CELLS_X {
                let x = WORLD_MIN_X + (ix as f32 + 0.5) * CELL;
                let z = WORLD_MIN_Z + (iz as f32 + 0.5) * CELL;
                let cell = pick(&tiles[(iz / TILE) * tiles_x + ix / TILE], x, z, CELL_REACH);
                assert!(cell.len() <= CELL_MAX, "{} lanes crowd one 4 m cell at ({x}, {z})", cell.len());
                items.extend_from_slice(&cell);
                start.push(items.len() as u32);
            }
        }
        Self { start, items }
    }

    #[inline]
    fn at(&self, x: f32, z: f32) -> &[u16] {
        let ix = (((x - WORLD_MIN_X) / CELL) as i32).clamp(0, CELLS_X as i32 - 1) as usize;
        let iz = (((z - WORLD_MIN_Z) / CELL) as i32).clamp(0, CELLS_Z as i32 - 1) as usize;
        let k = iz * CELLS_X + ix;
        &self.items[self.start[k] as usize..self.start[k + 1] as usize]
    }
}

/// Blended lane ground under one point, before banks and water carving.
#[derive(Clone, Copy)]
struct Ground {
    /// Signed distance to the nearest lane edge (`< 0` on the lane).
    clear: f32,
    base: f32,
    bank: f32,
    run: f32,
    /// From `-1` behind the lane to `1` between the lane and the camera.
    toward: f32,
    kind: TrailKind,
}

/// See `WorldSpec::shoulder`.
struct Shoulder {
    top: f32,
    /// How much of the step there is: `0` at the wall of air, `1` on its top.
    part: f32,
    /// `1` where grass or snow covers it, `0` where it shows earth and stone.
    turf: f32,
}

/// The shoulders beside the lanes end within this distance, and none rises higher above its lane.
const SHOULDER_REACH: f32 = 6.5;
const SHOULDER_TOP: f32 = 2.1;

#[inline]
pub fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let t = ((v - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Distance to corridor item `code` and the unlock bit it needs. Codes run through lanes, pads,
/// platforms, then water bodies.
#[inline]
fn corridor_item(
    trails: &[TrailSeg],
    pads: &[Pad],
    platforms: &[SolidPlatform],
    water: &[WaterBodySpec],
    code: usize,
    x: f32,
    z: f32,
) -> Option<(f32, u8)> {
    if let Some(seg) = trails.get(code) {
        return seg.walkable.then(|| (seg.edge_dist(x, z), seg.unlock_id));
    }
    let code = code - trails.len();
    if let Some(p) = pads.get(code) {
        return Some(((x - p.x).hypot(z - p.z) - p.r, p.unlock_id));
    }
    let code = code - pads.len();
    if let Some(p) = platforms.get(code) {
        let (dx, dz) = (x - p.x, z - p.z);
        let (sy, cy) = p.yaw.sin_cos();
        let qx = (dx * cy + dz * sy).abs() - p.rx;
        let qz = (dz * cy - dx * sy).abs() - p.rz;
        // A little room past the deck so Hero can step off its edge.
        return Some((qx.max(0.0).hypot(qz.max(0.0)) + qx.max(qz).min(0.0) - 0.35, p.unlock_id));
    }
    Some((water[code - platforms.len()].sdf(x, z) + SHORE_INSET, 0))
}

/// A trunk that Hero can kick over the edge (#43): it then lies in the direction `yaw` from a point, over those metres
/// `along` it, its upper side as high as the point.
fn trunk_bridge((x, y, z): (f32, f32, f32), yaw: f32, along: Range<f32>, unlock_id: u8) -> SolidPlatform {
    let middle = (along.start + along.end) * 0.5;
    SolidPlatform {
        x: x + yaw.cos() * middle,
        z: z + yaw.sin() * middle,
        top_y: y,
        thickness: 1.55,
        rx: (along.end - along.start) * 0.5,
        rz: 0.72,
        yaw,
        kind: PlatformKind::LogBridge,
        surface: SurfaceKind::WoodBark,
        round: 0.78,
        unlock_id,
    }
}

/// Splits a straight run into a winding lane: a bend every ~10 m, swinging to alternate sides.
fn winding_lane(a: Node, b: Node, swing: f32) -> Vec<Node> {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let bends = (len / 10.0).round().clamp(1.0, 5.0);
    bent_lane(a, b, bends as usize, (0.26 * len / bends).min(2.8) * swing)
}

/// Second way round for one winding lane: leaves at its first bend, climbs toward `peak` or dips away
/// from it (`outward`), and comes back at the last bend. Short lanes branch from their ends.
fn side_gully(lane: &[Node], peak: (f32, f32), outward: bool) -> [Node; 6] {
    let skip = usize::from(lane.len() > 4);
    let (a, b) = (lane[skip], lane[lane.len() - 1 - skip]);
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz);
    let mut up = (-dz / len, dx / len);
    if (up.0 * (peak.0 - a.0) + up.1 * (peak.1 - a.1) < 0.0) != outward {
        up = (-up.0, -up.1);
    }
    let rise = if outward { -0.5 } else { 1.0 };
    let at = |t: f32, off: f32, lift: f32| {
        (a.0 + dx * t + up.0 * off, a.1 + dz * t + up.1 * off, a.2 + (b.2 - a.2) * t + lift * rise)
    };
    let deep = (len * 0.34).clamp(6.4, 9.0);
    [a, at(0.16, deep * 0.74, 1.0), at(0.40, deep, 1.7), at(0.63, deep * 0.82, 1.5), at(0.86, deep * 0.88, 1.1), b]
}

/// Four short runs around three gates.
fn slalom_lane(a: Node, b: Node, swing: f32) -> Vec<Node> {
    bent_lane(a, b, 4, 1.3 * swing)
}

fn bent_lane(a: Node, b: Node, runs: usize, sway: f32) -> Vec<Node> {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz).max(0.001);
    (0..=runs)
        .map(|i| {
            let f = i as f32 / runs as f32;
            let off = match i {
                0 => 0.0,
                i if i == runs => 0.0,
                i if i % 2 == 0 => sway,
                _ => -sway,
            };
            (a.0 + dx * f - dz / len * off, a.1 + dz * f + dx / len * off, a.2 + (b.2 - a.2) * f)
        })
        .collect()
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
        let mut beetles: Vec<BeetleSpec> = Vec::with_capacity(16);
        let mut east_beetles: Vec<BeetleSpec> = Vec::with_capacity(12);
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
        // Every valley lane and court comes from the hand-placed plan in `valley_paths`.
        for path in PATHS.iter().chain(LEDGE_LINKS) {
            for pair in path.nodes.windows(2) {
                trails.push(TrailSeg { unlock_id: path.unlock_id, verge: path.verge, ..TrailSeg::new(pair[0], pair[1], path.hw, path.kind) });
            }
        }
        for room in ROOMS {
            let centre = (room.x, room.z, room.y);
            // Courts are worn in the middle only; the sanctuary lawn and the bowl stay green (`BOWL_TRAIL`).
            let dirt = match room.kind {
                TrailKind::HubPlaza | TrailKind::NwBowlArena => 0.0,
                _ => (room.r * 0.30).min(1.3),
            };
            trails.push(TrailSeg { dirt, ..TrailSeg::new(centre, centre, room.r, room.kind) });
        }
        let mut one_way_drops = Vec::with_capacity(LEDGES.len());
        for ledge in LEDGES {
            let (a, b) = (ledge.lip, ledge.foot);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            one_way_drops.push(OneWayDrop {
                x: a.0 + (b.0 - a.0) * LEDGE_U,
                z: a.1 + (b.1 - a.1) * LEDGE_U,
                nx: (b.0 - a.0) / len,
                nz: (b.1 - a.1) / len,
                half: ledge.hw + 1.2,
            });
            trails.push(TrailSeg { unlock_id: ledge.unlock_id, dirt: 0.0, ..TrailSeg::new(a, b, ledge.hw, TrailKind::OneWayLedge) });
        }

        // Hub purposeful teaching Burr-Bud #0 (carries Sprite #1 — push into Sanctuary Pool!) + East trailhead Bounce Mushroom
        burr_buds.push(BurrBudSpec { x: 6.9, z: -1.6, is_nw_puzzle: false });
        mushrooms.push(MushroomSpec { x: 30.6, y: 0.5, z: 2.5, frost: false, launch_vy: 11.2, layer: 0 });

        // =====================================================================
        // 2. EAST WING: "青菌雪峰" — 22 HIGH-DENSITY ALPINE LAYERS (0m -> +116.9m)
        //    Grand conical alpine massif centered at (150, 0), base R = 116m -> summit R = 10m
        //    over 2.5 revolutions (starts West facing Hub -> Mid-Camp L11 South -> Summit L22 East!).
        //    Unfolded climb length ~1,150m with FOUR distinct themed altitude zones,
        //    ZERO empty walk layers, 5 enemy archetypes (Mossy / FungusBack / FrostCharger beetles +
        //    Spiky Pinecone Rollers + Wind-Puff Moss Toads), and doubled terrain/prop interactions!
        // =====================================================================
        let (mtn_cx, mtn_cz) = MOUNTAIN_AXIS;
        let r_start = 116.0_f32;
        let r_end = 10.0_f32;
        let start_angle = std::f32::consts::PI; // West foot of mountain facing Central Hub (x = 34, z = 0)

        let mut cur_x = mtn_cx - r_start;
        let mut cur_z = mtn_cz;
        let mut cur_y = 0.55_f32;
        let mut mountain_total_len = 0.0_f32;

        // Track key landmark coordinates generated along the 22 mountain layers
        let mut sprite1_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut sprite2_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut sprite3_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut sprite4_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut bonus12_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut mid_lantern_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut summit_lantern_pos = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut shortcut_logs = [(0.0_f32, 0.0_f32, 0.0_f32); 3];
        let mut shortcut_chutes: Vec<(f32, f32, f32, u8)> = Vec::new(); // (tip_x, tip_z, top_y, uid)
        let mut east_fragile_pillars: Vec<(f32, f32, f32)> = Vec::with_capacity(9);
        let mut east_slalom_start = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut east_slalom_gates = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); 6];
        let mut east_wind_shelters: Vec<(f32, f32, f32)> = Vec::new();
        let mut pinecones: Vec<PineconeSpec> = Vec::with_capacity(8);
        let mut wind_toads: Vec<WindToadSpec> = Vec::with_capacity(8);
        let mut east_smash_piles: Vec<EastSmashPileSpec> = Vec::with_capacity(8);
        let mut east_stone_gates: Vec<EastStoneGateSpec> = Vec::with_capacity(4);
        let mut east_wedge_pos = (0.0_f32, 0.0_f32);
        let mut east_boulder_lane = [(0.0_f32, 0.0_f32, 0.0_f32); 4];
        let mut east_bud_basin = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut east_burr_bud = (0.0_f32, 0.0_f32);
        let mut lookouts: Vec<(f32, f32)> = valley_paths::LOOKOUTS.to_vec();

        const EAST_LAYERS: u8 = 22;
        let total_turns = 2.5_f32;
        // 8 hard mushroom cliffs (3.55..3.60m: > double-jump, < mushroom+double-jump) + 14 varied ascent layers -> 116.05m (+0.85m crown = 116.90m).
        let layer_dys: [f32; 22] = [
            // Zone 1 Foothill (L01..L05): 0.55 -> 24.85m (strictly inside FOOTHILLS cone!)
            5.40, 5.60, 3.55, 6.20, 3.55,
            // Zone 2 Mushroom Cliffs -> Mid-Mountain Camp (L06..L11): 24.85 -> 60.00m
            6.50, 5.80, 3.55, 6.80, 6.80, 5.70,
            // Zone 3 Cloud Sea & Ice Slalom (L12..L16): 60.00 -> 87.90m
            7.20, 3.55, 6.80, 6.80, 3.55,
            // Zone 4 Alpine Snowstorm Summit (L17..L22): 87.90 -> 116.05m (+0.85m crown = 116.90m!)
            3.55, 6.10, 3.60, 7.60, 3.60, 3.70,
        ];

        let mut push_beetle_on = |a: Node, b: Node, frac: f32, kind: BeetleKind| {
            let seg_len = (b.0 - a.0).hypot(b.1 - a.1).max(0.01);
            let half = (seg_len * 0.24).min(1.65);
            let hx = a.0 + (b.0 - a.0) * frac;
            let hz = a.1 + (b.1 - a.1) * frac;
            if east_beetles.iter().any(|ob| (ob.home_x - hx).hypot(ob.home_z - hz) < 4.2) {
                return;
            }
            east_beetles.push(BeetleSpec {
                home_x: hx,
                home_z: hz,
                patrol_dx: (b.0 - a.0) / seg_len * half,
                patrol_dz: (b.1 - a.1) / seg_len * half,
                arena_id: 3,
                kind,
            });
        };

        for layer_idx in 1..=EAST_LAYERS {
            let k = (layer_idx - 1) as f32;
            let u0 = k / EAST_LAYERS as f32;
            let u1 = (k + 1.0) / EAST_LAYERS as f32;
            let um = (u0 + u1) * 0.5;

            let band_hw = match layer_idx {
                1..=2 => 1.85,
                3..=6 => 2.0,
                7..=12 => 1.95,
                13..=17 => 1.90,
                _ => 1.85,
            };

            let is_mushroom_cliff = matches!(layer_idx, 3 | 5 | 8 | 13 | 16 | 17 | 19 | 21);
            let is_pillar_chain = layer_idx == 9;
            let is_spore_abyss = matches!(layer_idx, 6 | 10 | 14 | 20);
            let is_saddle_dip = matches!(layer_idx, 7 | 12);
            let is_ice_ramp = layer_idx == 18;
            let is_slalom = layer_idx == 15;
            let is_snow_trail = layer_idx >= 17 && !is_mushroom_cliff && !is_ice_ramp;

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

            let dy = layer_dys[(layer_idx - 1) as usize];

            // Winding counterclockwise spiral with organic radial zigzag bends (never a sterile circle!)
            let ang_m = start_angle - um * total_turns * TAU;
            let ang_1 = start_angle - u1 * total_turns * TAU;
            let wiggle_m = ((layer_idx as f32 * 1.9).sin()) * 3.4;
            let wiggle_1 = ((layer_idx as f32 * 1.3 + 0.7).cos()) * 2.2;
            let r_m = (r_start + (r_end - r_start) * um + wiggle_m).max(8.0);
            let r_1 = (r_start + (r_end - r_start) * u1 + wiggle_1).max(7.5);

            let mid_x = mtn_cx + ang_m.cos() * r_m;
            let mid_z = mtn_cz + ang_m.sin() * r_m;
            let next_x = mtn_cx + ang_1.cos() * r_1;
            let next_z = mtn_cz + ang_1.sin() * r_1;

            let mid_y = if is_mushroom_cliff {
                cur_y + 0.12 // Level run-up into sheer 3.43..3.48m mushroom-gated cliff!
            } else {
                cur_y + dy * 0.48
            };
            let next_y = cur_y + dy;

            let trail = |a: Node, b: Node, hw: f32, kind: TrailKind| TrailSeg {
                mountain_layer: layer_idx,
                dirt: if layer_idx < 17 { hw * TRAIL_SHARE } else { 0.0 },
                ..TrailSeg::new(a, b, hw, kind)
            };

            // Side gullies on select layers for lively optional detours + beetle ambushes.
            let gully_a = matches!(layer_idx, 4 | 10 | 14);
            let gully_b = matches!(layer_idx, 1 | 5 | 11);
            let outward = layer_idx == 14;
            let has_lookout = matches!(layer_idx, 3 | 12 | 18);
            let swing = if (layer_idx % 2 == 0 || gully_a) && !(gully_a && outward) { 1.0 } else { -1.0 };
            let swing_b = if gully_b && !outward { 1.0 } else { -swing };
            let approach_kind = match kind {
                TrailKind::MountainMushroomCliff if layer_idx >= 16 => TrailKind::MountainSnowTrail,
                TrailKind::MountainMushroomCliff | TrailKind::MountainSaddle => TrailKind::MountainTrail,
                TrailKind::MountainIceRamp => TrailKind::MountainSnowTrail,
                k => k,
            };
            let start = (cur_x, cur_z, cur_y);
            let mid = (mid_x, mid_z, mid_y);
            let end = (next_x, next_z, next_y);
            let straight_a = matches!(layer_idx, 2 | 9 | 14);
            let lane_a = if is_slalom {
                slalom_lane(start, mid, swing)
            } else if straight_a {
                vec![start, mid]
            } else {
                winding_lane(start, mid, swing)
            };
            let mut lane = Vec::new();
            for pair in lane_a.windows(2) {
                lane.push(trail(pair[0], pair[1], if is_slalom { 2.6 } else { band_hw }, approach_kind));
            }
            let b_len = (next_x - mid_x).hypot(next_z - mid_z);
            let along_b = |f: f32| (mid_x + (next_x - mid_x) * f, mid_z + (next_z - mid_z) * f);
            let cliff_half = (2.45 / b_len).min(0.4);
            if is_mushroom_cliff {
                let (c0, c1) = (along_b(0.5 - cliff_half), along_b(0.5 + cliff_half));
                let (foot, top) = ((c0.0, c0.1, mid_y), (c1.0, c1.1, next_y));
                for pair in winding_lane(mid, foot, -swing).windows(2) {
                    lane.push(trail(pair[0], pair[1], band_hw, approach_kind));
                }
                lane.push(trail(foot, top, band_hw, kind));
                for pair in winding_lane(top, end, swing).windows(2) {
                    lane.push(trail(pair[0], pair[1], band_hw, approach_kind));
                }
                // 1.9 m before the sheer face: straight up, then forward onto the ledge.
                let (mx, mz) = along_b(0.5 - 0.03 * 2.0 * cliff_half - 1.9 / b_len);
                mushrooms.push(MushroomSpec {
                    x: mx,
                    y: mid_y,
                    z: mz,
                    frost: layer_idx >= 16 || mid_y >= BIOME_SNOW_START_Y,
                    launch_vy: 11.5,
                    layer: layer_idx,
                });
            } else if is_slalom {
                for pair in slalom_lane(mid, end, -swing).windows(2) {
                    lane.push(trail(pair[0], pair[1], 2.6, kind));
                }
            } else if is_pillar_chain || is_spore_abyss || is_saddle_dip || is_ice_ramp || layer_idx == 4 || layer_idx == 2 {
                let hw = if is_pillar_chain { 2.3 } else { band_hw.max(1.9) };
                lane.push(trail(mid, end, hw, kind));
            } else {
                let lane_b = winding_lane(mid, end, swing_b);
                for pair in lane_b.windows(2) {
                    lane.push(trail(pair[0], pair[1], band_hw, kind));
                }
                if gully_b {
                    let g = side_gully(&lane_b, (mtn_cx, mtn_cz), outward);
                    for pair in g.windows(2) {
                        lane.push(trail(pair[0], pair[1], 1.45, TrailKind::MountainTrail));
                    }
                    if g.len() >= 2 && matches!(layer_idx, 1 | 5) {
                        let mi = g.len() / 2;
                        push_beetle_on(g[mi - 1], g[mi], 0.5, BeetleKind::Mossy);
                    }
                }
            }
            let layer_len: f32 = lane.iter().map(|seg| seg.length_3d()).sum();
            mountain_total_len += layer_len;

            if gully_a {
                let gully = side_gully(&lane_a, (mtn_cx, mtn_cz), outward);
                for pair in gully.windows(2) {
                    lane.push(trail(pair[0], pair[1], 1.45, TrailKind::MountainTrail));
                }
                if gully.len() >= 2 {
                    let mid_i = gully.len() / 2;
                    let kind = if layer_idx >= 16 { BeetleKind::FrostCharger } else { BeetleKind::Mossy };
                    push_beetle_on(gully[mid_i - 1], gully[mid_i], 0.5, kind);
                }
            }

            // =================================================================
            // HIGH-DENSITY ENEMY SQUADS ACROSS ALL 22 LAYERS (5 Archetypes!)
            // =================================================================
            let mid_seg = if lane_a.len() >= 2 {
                let i = lane_a.len() / 2;
                (lane_a[i - 1], lane_a[i])
            } else {
                (start, mid)
            };
            let first_seg = if lane_a.len() >= 2 { (lane_a[0], lane_a[1]) } else { (start, mid) };
            let last_a_seg = if lane_a.len() >= 2 {
                (lane_a[lane_a.len() - 2], lane_a[lane_a.len() - 1])
            } else {
                (start, mid)
            };

            let mut push_gate_on = |a: Node, b: Node, frac: f32, icy: bool| {
                let dx = b.0 - a.0;
                let dz = b.1 - a.1;
                let len = dx.hypot(dz).max(0.01);
                east_stone_gates.push(EastStoneGateSpec {
                    x: a.0 + dx * frac,
                    z: a.1 + dz * frac,
                    dir_x: dx / len,
                    dir_z: dz / len,
                    icy,
                });
            };

            match layer_idx {
                // Zone 1: Foothill Beetle Bowling & Stone Gate #0 Intro
                1 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.50, BeetleKind::Mossy);
                    push_beetle_on(last_a_seg.0, last_a_seg.1, 0.36, BeetleKind::Mossy);
                    push_gate_on(last_a_seg.0, last_a_seg.1, 0.84, false);
                    let px = mid_x + (next_x - mid_x) * 0.30;
                    let pz = mid_z + (next_z - mid_z) * 0.30;
                    let yaw = (next_z - mid_z).atan2(next_x - mid_x);
                    east_smash_piles.push(EastSmashPileSpec { x: px, z: pz, yaw, icy: false });
                }
                2 => {
                    // L02 Foothill Seesaw Lever + Downhill Rolling Boulder Bowling Lane (start <-> mid)!
                    let dx = mid_x - cur_x;
                    let dz = mid_z - cur_z;
                    let len = dx.hypot(dz).max(1.0);
                    let (ux, uz) = (dx / len, dz / len);
                    let (rx, rz) = (-uz, ux);
                    let b0 = (cur_x + dx * 0.88, cur_z + dz * 0.88, cur_y + (mid_y - cur_y) * 0.88);
                    let b1 = (cur_x + dx * 0.55, cur_z + dz * 0.55, cur_y + (mid_y - cur_y) * 0.55);
                    let b2 = (cur_x + dx * 0.22, cur_z + dz * 0.22, cur_y + (mid_y - cur_y) * 0.22);
                    let b3 = (cur_x + dx * 0.14 + rx * 2.2, cur_z + dz * 0.14 + rz * 2.2, cur_y + (mid_y - cur_y) * 0.14);
                    east_boulder_lane = [b0, b1, b2, b3];
                    east_wedge_pos = (b0.0 - ux * 1.15 + rx * 1.15, b0.1 - uz * 1.15 + rz * 1.15);
                    push_beetle_on(start, mid, 0.62, BeetleKind::Mossy);
                    push_beetle_on(start, mid, 0.36, BeetleKind::Mossy);
                    east_smash_piles.push(EastSmashPileSpec {
                        x: b2.0,
                        z: b2.1,
                        yaw: (-dz).atan2(-dx),
                        icy: false,
                    });
                    // L02 second half: Mountain Spring Stone Basin + Burr-Bud #2!
                    let bx = mid_x + (next_x - mid_x) * 0.62;
                    let bz = mid_z + (next_z - mid_z) * 0.62;
                    let by = mid_y + (next_y - mid_y) * 0.62;
                    let out_b = ang_1;
                    east_bud_basin = (bx + out_b.cos() * 2.8, by - 0.05, bz + out_b.sin() * 2.8);
                    east_burr_bud = (mid_x + (next_x - mid_x) * 0.48, mid_z + (next_z - mid_z) * 0.48);
                    lane.push(trail((bx, bz, by), (east_bud_basin.0, east_bud_basin.2, by), 2.1, TrailKind::MountainTrail));
                }
                5 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.50, BeetleKind::FungusBack);
                    push_beetle_on(last_a_seg.0, last_a_seg.1, 0.50, BeetleKind::Mossy);
                }
                7 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.45, BeetleKind::Mossy);
                }
                8 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.36, BeetleKind::FungusBack);
                    let px = first_seg.0.0 + (first_seg.1.0 - first_seg.0.0) * 0.84;
                    let pz = first_seg.0.1 + (first_seg.1.1 - first_seg.0.1) * 0.84;
                    let yaw = (first_seg.1.1 - first_seg.0.1).atan2(first_seg.1.0 - first_seg.0.0);
                    east_smash_piles.push(EastSmashPileSpec { x: px, z: pz, yaw, icy: false });
                    push_beetle_on(last_a_seg.0, last_a_seg.1, 0.32, BeetleKind::Mossy);
                    push_gate_on(last_a_seg.0, last_a_seg.1, 0.76, false);
                }
                11 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.45, BeetleKind::FungusBack);
                    push_beetle_on(last_a_seg.0, last_a_seg.1, 0.55, BeetleKind::Mossy);
                }
                12 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.45, BeetleKind::Mossy);
                    push_beetle_on(last_a_seg.0, last_a_seg.1, 0.55, BeetleKind::Mossy);
                    let yaw = (last_a_seg.1.1 - last_a_seg.0.1).atan2(last_a_seg.1.0 - last_a_seg.0.0);
                    east_smash_piles.push(EastSmashPileSpec {
                        x: mid_x,
                        z: mid_z,
                        yaw,
                        icy: false,
                    });
                }
                17 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.32, BeetleKind::FrostCharger);
                    push_gate_on(first_seg.0, first_seg.1, 0.84, true);
                    let yaw = (last_a_seg.1.1 - last_a_seg.0.1).atan2(last_a_seg.1.0 - last_a_seg.0.0);
                    east_smash_piles.push(EastSmashPileSpec {
                        x: mid_x,
                        z: mid_z,
                        yaw,
                        icy: true,
                    });
                }
                18 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.42, BeetleKind::FrostCharger);
                }
                20 => {
                    push_beetle_on(mid_seg.0, mid_seg.1, 0.35, BeetleKind::FrostCharger);
                    let yaw = (mid_seg.1.1 - mid_seg.0.1).atan2(mid_seg.1.0 - mid_seg.0.0);
                    east_smash_piles.push(EastSmashPileSpec {
                        x: mid_x,
                        z: mid_z,
                        yaw,
                        icy: true,
                    });
                }
                21 => {
                    push_beetle_on(first_seg.0, first_seg.1, 0.35, BeetleKind::FrostCharger);
                }
                _ => {}
            }

            // 6 Spiky Pinecone Rollers rolling downhill on clean lane_a stretches (zero beetles/pillars on lane_a!)
            if matches!(layer_idx, 4 | 6 | 10 | 13 | 16 | 19) {
                let (hi, lo) = if lane_a.len() >= 2 {
                    (lane_a[lane_a.len() - 1], lane_a[0])
                } else {
                    (mid, start)
                };
                // Leave 20% headroom at top & 8% at bottom so Wind Toads at `mid` & mushrooms stay cleanly clear!
                let sx = lo.0 + (hi.0 - lo.0) * 0.78;
                let sz = lo.1 + (hi.1 - lo.1) * 0.78;
                let sy = lo.2 + (hi.2 - lo.2) * 0.78;
                let ex = lo.0 + (hi.0 - lo.0) * 0.08;
                let ez = lo.1 + (hi.1 - lo.1) * 0.08;
                let ey = lo.2 + (hi.2 - lo.2) * 0.08;
                pinecones.push(PineconeSpec {
                    start: (sx, sy, sz),
                    end: (ex, ey, ez),
                    speed: if layer_idx >= 16 { 5.4 } else { 4.6 },
                });
            }

            // 6 Wind-Puff Moss Toads perched along cliffs/approaches (L03, L07, L10, L13, L18, L20)
            // Always placed clear of SaddleBridges, Pinecones, and L21/L22 Wind Shelters!
            if matches!(layer_idx, 3 | 7 | 10 | 13 | 18 | 20) {
                let (tx, ty, tz, face_x, face_z) = if matches!(layer_idx, 10 | 13) {
                    (mid_x, mid_y, mid_z, cur_x, cur_z)
                } else if layer_idx == 20 {
                    // Place Wind Toad #6 near L20 start (clear of L20/L21 snowstorm shelters!)
                    let a = lane_a[0];
                    let b = lane_a[1.min(lane_a.len() - 1)];
                    (a.0 + (b.0 - a.0) * 0.25, a.2 + (b.2 - a.2) * 0.25, a.1 + (b.1 - a.1) * 0.25, a.0, a.1)
                } else if lane_a.len() >= 2 {
                    let a = lane_a[lane_a.len() - 2];
                    let b = lane_a[lane_a.len() - 1];
                    let f = if is_saddle_dip { 0.58 } else { 0.85 };
                    (a.0 + (b.0 - a.0) * f, a.2 + (b.2 - a.2) * f, a.1 + (b.1 - a.1) * f, a.0, a.1)
                } else {
                    (mid_x, mid_y, mid_z, cur_x, cur_z)
                };
                let yaw = (face_z - tz).atan2(face_x - tx);
                wind_toads.push(WindToadSpec {
                    x: tx,
                    y: ty,
                    z: tz,
                    yaw,
                    frost: layer_idx >= 18,
                });
            }

            if has_lookout {
                let (x, z, y) = lane_a[lane_a.len() / 2];
                let r = (x - mtn_cx).hypot(z - mtn_cz);
                let (ox, oz) = ((x - mtn_cx) / r, (z - mtn_cz) / r);
                let bend = (x + ox * 4.2 - oz * 2.4, z + oz * 4.2 + ox * 2.4, y - 0.2);
                let rim = (x + ox * 8.6 + oz * 0.8, z + oz * 8.6 - ox * 0.8, y - 0.1);
                lane.push(trail((x, z, y), bend, 1.45, TrailKind::MountainTrail));
                lane.push(trail(bend, rim, 1.45, TrailKind::MountainTrail));
                lane.push(trail(rim, rim, 2.3, TrailKind::MountainTrail));
                lookouts.push((rim.0, rim.1));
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
                        round: 0.0,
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
                let lx = mid_x + (next_x - mid_x) * 0.20;
                let lz = mid_z + (next_z - mid_z) * 0.20;
                mushrooms.push(MushroomSpec {
                    x: lx,
                    y: mid_y + 0.1,
                    z: lz,
                    frost: layer_idx >= 16,
                    launch_vy: 11.6,
                    layer: layer_idx,
                });
                for s in 0..3 {
                    let frac = 0.36 + s as f32 * 0.20;
                    let sx = mid_x + (next_x - mid_x) * frac;
                    let sz = mid_z + (next_z - mid_z) * frac;
                    let sy = mid_y + (next_y - mid_y) * frac + 1.15;
                    spores.push(SporeSpec {
                        home_x: sx,
                        home_y: sy,
                        home_z: sz,
                        bob_amp: 0.28,
                        phase: (layer_idx as f32 * 1.1) + s as f32 * 2.1,
                        layer: layer_idx,
                    });
                }
            }

            // 3 Fragile Moss Pillar Runs (9 pillars total!) across L04 (mid..end), L09 (start..mid), L14 (start..mid)
            if matches!(layer_idx, 4 | 9 | 14) {
                let (pa, pb) = if layer_idx == 4 { (mid, end) } else { (start, mid) };
                for p in 0..3 {
                    let frac = 0.24 + p as f32 * 0.26;
                    let px = pa.0 + (pb.0 - pa.0) * frac;
                    let pz = pa.1 + (pb.1 - pa.1) * frac;
                    let py = pa.2 + (pb.2 - pa.2) * frac + 0.65;
                    east_fragile_pillars.push((px, py, pz));
                }
            }

            // East L15 Glaze-Ice Slalom start + 6 natural pine-branch icicle gates (#13)
            if is_slalom {
                east_slalom_start = (cur_x, cur_y + 0.25, cur_z);
                let gates_b = slalom_lane(mid, end, -swing);
                for g in 0..6 {
                    let half = if g < 3 { &lane_a } else { &gates_b };
                    let k = g % 3 + 1;
                    let (gx, gz, gy) = half[k];
                    let (px, pz, _) = half[k - 1];
                    let (nx, nz, _) = half[k + 1];
                    east_slalom_gates[g] = (gx, gy + 0.1, gz, (nz - pz).atan2(nx - px));
                }
            }

            // High-altitude lee-side shelters above +105m for periodic snow gust!
            if next_y >= EAST_WIND_START_Y - 2.0 && layer_idx < 22 {
                if !is_mushroom_cliff {
                    east_wind_shelters.push((mid_x, mid_y, mid_z));
                }
                if !is_spore_abyss {
                    east_wind_shelters.push((next_x, next_y, next_z));
                }
            } else if layer_idx == 22 {
                east_wind_shelters.push((next_x, next_y, next_z));
            }

            if is_saddle_dip {
                let yaw = (next_z - mid_z).atan2(next_x - mid_x);
                const HALF: f32 = 5.5;
                const ROOM: f32 = 1.41;
                let top_y = mid_y + 0.55;
                let lane_fn = |u: f32| mid_y + (next_y - mid_y) * smooth(0.0, 1.0, u) - 2.6 * (u * std::f32::consts::PI).sin().powi(2);
                let end_u = (0..=50).map(|k| 1.0 - k as f32 * 0.01).find(|&u| lane_fn(u) < top_y - ROOM).unwrap_or(0.5);
                let (x, z) = along_b(end_u - HALF / b_len);
                platforms.push(SolidPlatform {
                    x,
                    z,
                    top_y,
                    thickness: 0.45,
                    rx: HALF,
                    rz: 1.45,
                    yaw,
                    kind: PlatformKind::LogBridge,
                    surface: SurfaceKind::WoodBark,
                    round: 0.0,
                    unlock_id: 0,
                });
                if layer_idx == 7 {
                    // Hidden Bonus Water Sprite #12★ tucked right beneath Layer 07 Saddle Bridge!
                    let out_x = ang_m.cos() * 3.5;
                    let out_z = ang_m.sin() * 3.5;
                    bonus12_pos = ((mid_x + next_x) * 0.5 + out_x, lane_fn(0.5) + 0.05, (mid_z + next_z) * 0.5 + out_z);
                }
            }

            if is_ice_ramp && !is_mushroom_cliff {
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
                    rz: 1.9,
                    yaw,
                    kind: PlatformKind::IceRamp,
                    surface: SurfaceKind::GlazeIce,
                    round: 0.0,
                    unlock_id: 0,
                });
                mushrooms.push(MushroomSpec {
                    x: next_x - (next_x - mid_x) * 0.14,
                    y: next_y - 0.15,
                    z: next_z - (next_z - mid_z) * 0.14,
                    frost: layer_idx >= 16,
                    launch_vy: 11.5,
                    layer: layer_idx,
                });
            } else if is_ice_ramp && is_mushroom_cliff {
                // L21 summit approach combines GlazeIce speed strip into final frost mushroom cliff!
                let ix = (cur_x + mid_x) * 0.5;
                let iz = (cur_z + mid_z) * 0.5;
                let iy = (cur_y + mid_y) * 0.5 + 0.28;
                let yaw = (mid_z - cur_z).atan2(mid_x - cur_x);
                platforms.push(SolidPlatform {
                    x: ix,
                    z: iz,
                    top_y: iy,
                    thickness: 0.65,
                    rx: 3.6,
                    rz: 1.75,
                    yaw,
                    kind: PlatformKind::IceRamp,
                    surface: SurfaceKind::GlazeIce,
                    round: 0.0,
                    unlock_id: 0,
                });
            }

            // Outward unit normal on the mountain cone for scenic overlooks & 3 one-way shortcut logs
            let out_dx = ang_1.cos();
            let out_dz = ang_1.sin();
            match layer_idx {
                5 => {
                    let sp_x = next_x + out_dx * 6.0;
                    let sp_z = next_z + out_dz * 6.0;
                    lane.push(trail(end, (sp_x, sp_z, next_y + 0.35), 1.7, TrailKind::MountainTrail));
                    lookouts.push((sp_x, sp_z));
                }
                8 => {
                    // Shortcut Log #1 (unlock_id = 1): flat rim terrace + kicked trunk bridging to Sprite #10 at its far tip!
                    let rim_x = next_x + out_dx * 3.0;
                    let rim_z = next_z + out_dz * 3.0;
                    lane.push(trail(end, (rim_x, rim_z, next_y + 0.05), 2.0, TrailKind::MountainTrail));
                    shortcut_logs[0] = (rim_x + out_dx * 2.2, next_y, rim_z + out_dz * 2.2);
                    platforms.push(trunk_bridge((rim_x, next_y + 0.35, rim_z), ang_1, 2.2..12.8, 1));
                    sprite1_pos = (rim_x + out_dx * 10.2, next_y + 0.35, rim_z + out_dz * 10.2);
                    shortcut_chutes.push((rim_x + out_dx * 12.8, rim_z + out_dz * 12.8, next_y, 1));
                }
                11 => {
                    // Mid-Mountain Cloud-View Rest Camp (+60m, South face): Lantern #1 + Shortcut Log #2 bridging to Sprite #11!
                    let camp_x = next_x + out_dx * 6.5;
                    let camp_z = next_z + out_dz * 6.5;
                    lane.push(trail(end, (camp_x, camp_z, next_y + 0.08), 3.8, TrailKind::MountainTrail));
                    mid_lantern_pos = (camp_x, next_y + 0.08, camp_z);
                    let way = ang_1 + std::f32::consts::FRAC_PI_4;
                    shortcut_logs[1] = (camp_x + way.cos() * 2.35, next_y, camp_z + way.sin() * 2.35);
                    platforms.push(trunk_bridge((camp_x, next_y + 0.35, camp_z), way, 2.35..12.85, 2));
                    sprite2_pos = (camp_x + way.cos() * 10.3, next_y + 0.35, camp_z + way.sin() * 10.3);
                    shortcut_chutes.push((camp_x + way.cos() * 12.85, camp_z + way.sin() * 12.85, next_y, 2));
                }
                15 => {
                    let sp_x = next_x + out_dx * 5.2;
                    let sp_z = next_z + out_dz * 5.2;
                    lane.push(trail(end, (sp_x, sp_z, next_y + 0.45), 1.8, TrailKind::MountainTrail));
                    sprite3_pos = (sp_x, next_y + 0.45, sp_z);
                }
                16 => {
                    // Shortcut Log #3 (unlock_id = 6): flat rim terrace + kicked trunk dropping onto Zone 2 below!
                    let rim_x = next_x + out_dx * 3.0;
                    let rim_z = next_z + out_dz * 3.0;
                    lane.push(trail(end, (rim_x, rim_z, next_y + 0.05), 2.0, TrailKind::MountainTrail));
                    shortcut_logs[2] = (rim_x + out_dx * 2.2, next_y, rim_z + out_dz * 2.2);
                    platforms.push(trunk_bridge((rim_x, next_y + 0.35, rim_z), ang_1, 2.2..12.8, 6));
                    shortcut_chutes.push((rim_x + out_dx * 12.8, rim_z + out_dz * 12.8, next_y, 6));
                }
                22 => {
                    // +116.9m SNOW SUMMIT PEAK right on the crown of the alpine cone (approached from East +X)!
                    lane.push(trail(end, (mtn_cx, mtn_cz, next_y + 0.85), 6.4, TrailKind::MountainSnowTrail));
                    summit_lantern_pos = (mtn_cx + 2.8, next_y + 0.85, mtn_cz - 1.8);
                    sprite4_pos = (mtn_cx - 3.2, next_y + 0.85, mtn_cz + 2.4);
                }
                _ => {}
            }

            trails.extend(lane);

            mountain_layers.push(MountainLayerCheckpoint {
                layer: layer_idx,
                start: [cur_x, cur_y, cur_z],
                end: [next_x, next_y, next_z],
                kind,
                requires_mushroom: is_mushroom_cliff || is_pillar_chain,
                requires_spore_chain: is_spore_abyss,
                has_snow_or_ice: layer_idx >= 16 || is_ice_ramp,
            });

            cur_x = next_x;
            cur_z = next_z;
            cur_y = next_y;
        }
        // Connect each kicked shortcut log's drop point smoothly down to the nearest earlier-layer trail
        // via a real unlocked mountain runoff lane (stays 100% locked until the log is kicked, never breaks
        // terrain shoulders, and drops Hero >18m straight onto an earlier walkable turn!).
        for (tip_x, tip_z, top_y, uid) in shortcut_chutes {
            let mut best: Option<(f32, Node)> = None;
            for t in trails.iter().filter(|t| t.walkable && t.mountain_layer > 0 && t.unlock_id == 0) {
                for &(nx, nz, ny) in &[(t.ax, t.az, t.ay), (t.bx, t.bz, t.by)] {
                    if ny <= top_y - 18.0 {
                        let d = (nx - tip_x).hypot(nz - tip_z);
                        if d > 10.0 && best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, (nx, nz, ny)));
                        }
                    }
                }
            }
            if let Some((dist, dst)) = best {
                // Keep the drop landing strictly >18m below the trunk tip & gently sloped (<0.45) to the lower lane!
                let land_y = (dst.2 + (dist * 0.34).min(9.5)).min(top_y - 19.0);
                let run = winding_lane((tip_x, tip_z, land_y), dst, 0.5);
                for pair in run.windows(2) {
                    trails.push(TrailSeg {
                        unlock_id: uid,
                        verge: Verge::Bare,
                        mountain_layer: 0,
                        dirt: 0.0,
                        ..TrailSeg::new(pair[0], pair[1], 1.65, TrailKind::MountainTrail)
                    });
                }
            }
        }
        // Keep every patrolling East beetle's patrol path safely clear of static Mushrooms & Wind Toads!
        east_beetles.retain(|b| {
            let pts = [
                (b.home_x, b.home_z),
                (b.home_x + b.patrol_dx, b.home_z + b.patrol_dz),
                (b.home_x - b.patrol_dx, b.home_z - b.patrol_dz),
            ];
            let clear_mush = mushrooms
                .iter()
                .all(|m| pts.iter().all(|&(px, pz)| (px - m.x).hypot(pz - m.z) > 2.2));
            let clear_toad = wind_toads
                .iter()
                .all(|t| pts.iter().all(|&(px, pz)| (px - t.x).hypot(pz - t.z) > 2.2));
            clear_mush && clear_toad
        });
        let mountain_summit_y = summit_lantern_pos.1;

        // =====================================================================
        // 3. WEST WING: "碧溪古树峡谷" (X ∈ [-245..-18], -2.0m -> +18.0m)
        //    Multi-Island Creek + Vine Rafts -> 3D Root Citadel & Elevated Root Bridge ->
        //    Seesaw Wedge + 60m Rolling Boulder U-Chute + Bramble Dam + Dual Waterwheel!
        // =====================================================================
        // Creek bed: narrowed natural woodland creek (7.8m wide instead of 13m lake) for the dual vine-raft ferry relay!
        let creek_bank = Bank { back: 1.5, front: 0.9, run: 1.6 };
        trails.push(TrailSeg { walkable: false, dirt: 0.0, bank: creek_bank, ..TrailSeg::new((-49.2, 17.8, -0.35), (-86.6, 27.2, -0.35), 3.6, TrailKind::WestCreekBank) });
        // Plunge basin floor under the waterwheel
        trails.push(TrailSeg { walkable: false, dirt: 0.0, ..TrailSeg::new((-114.0, 5.0, 1.85), (-124.0, 12.0, 1.85), 5.4, TrailKind::WestCreekBank) });
        // Elevated 3D Root Bridge spanning over the lower canyon toward the Boulder Ridge (+9.8m -> +12.0m)
        platforms.push(SolidPlatform {
            x: -134.0,
            z: -16.0,
            top_y: 10.6,
            thickness: 0.75,
            rx: 15.0,
            rz: 1.9,
            yaw: -0.38,
            kind: PlatformKind::RootBridge,
            surface: SurfaceKind::WoodBark,
            round: 0.0,
            unlock_id: 0,
        });
        // Alcove behind the bramble where the spent boulder comes to rest, clear of the lane.
        trails.push(TrailSeg { walkable: false, dirt: 0.0, ..TrailSeg::new((-113.6, -10.4, 1.9), (-111.3, -12.8, 1.9), 1.7, TrailKind::MainPath) });
        // Waterwheel Rising Moss Floating Dock (unlock_id = 3)
        // Top at 3.55 m keeps it a comfortable double-jump from the basin water (1.63-1.85 m)
        // while still an easy hop up to the stone drums (4.18 m).
        platforms.push(SolidPlatform {
            x: -116.2,
            z: 8.0,
            top_y: 3.55,
            thickness: 0.55,
            rx: 3.2,
            rz: 2.5,
            yaw: 0.2,
            kind: PlatformKind::FloatingDock,
            surface: SurfaceKind::VelvetMoss,
            round: 0.0,
            unlock_id: 3,
        });

        let west_raft_starts = [(-47.6, 17.4), (-69.8, 23.1)];
        let west_root_hollow = (-156.4, 19.8);
        // The boulder plugs the mouth of its chute; the lever log is jammed under its downhill side.
        let west_boulder_start = BOULDER_RUN[0];
        let west_wedge_pos = (-164.4, -40.2);
        let west_bramble_pos = BOULDER_RUN[BOULDER_RUN_BRAMBLE];
        let west_boulder_target = BOULDER_RUN[BOULDER_RUN.len() - 1];
        let west_waterwheel_pos = crate::scene::WHEEL_PLUNGE;
        let west_wheel_debris_pos = (-115.5, 4.9);
        let west_drums = (-120.95, 8.3);
        let west_sluice_pos = (-122.0, 12.0);
        // West #5★ 20s Timed 8-Ring Dewdrop Dash: West Canyon South Loop -> Scenic Lookout Nook!
        // Every ring lies ~5-7m ahead on a continuous, two-way meadow curve (zero U-turns or one-way traps),
        // ending right at the mouth of the Lookout clearing with Crown Sprite #5★ appearing 4.2m straight ahead.
        let west_ring_start = (-105.4, 1.38, 31.8);
        let west_rings = [
            (-107.4, 1.76, 36.8),
            (-114.0, 2.33, 39.1),
            (-120.6, 2.90, 37.0),
            (-124.7, 3.28, 32.9),
            (-128.2, 3.60, 27.4),
            (-135.0, 4.30, 24.8),
            (-136.7, 4.50, 29.6),
            (-140.8, 4.76, 33.5),
        ];
        let west_lantern_pos = (-214.0, 14.50, -42.0);
        // West ridge patrolling Mossy Shell-Beetle
        beetles.push(BeetleSpec { home_x: -136.9, home_z: -30.1, patrol_dx: 2.6, patrol_dz: 1.35, arena_id: 2, kind: BeetleKind::Mossy });

        // =====================================================================
        // 4. NORTHWEST WING: "银芒古迹群山" (X ∈ [-190..-18], Z ∈ [-235..-42], +2m -> +22m)
        //    Pang-Town Constrained Flat-Meadow Winding Trail + 4 Distinct NW Mechanics:
        //    #6 Sunken Bowl Billiard Double-Chime -> Shatters Cracked Stone Cage (#37)
        //    #7 Winding Silvergrass Trail Hide-and-Seek Chase (3 tags)
        //    #8 North Sluice Stone Plug -> Fills Dry Dew Basin + Red Mushroom lobs Burr-Bud (#33)
        //    #9 Hilltop 5-Tone Pentatonic Mossy Chime Pads memory sequence
        // =====================================================================
        // Beetle court's north wall: a shell bounced into it opens the quick lane behind.
        let nw_cracked_wall_pos = (-38.2, -40.7);
        let nw_cage_pos = (-133.5, -142.5);
        // Far enough apart that one kick reaches both only by way of the bowl's wall.
        let nw_chime_pos = [(-116.9, -142.6), (-124.0, -132.4)];
        let nw_dry_basin_pos = (-114.0, -196.0);
        let nw_sluice_pos = (-117.7, -208.6);
        let nw_chase_waypoints = valley_paths::chase_waypoints();
        let nw_music_center = (-98.0, -208.0);
        let nw_music_pads = std::array::from_fn(|i| {
            let a = i as f32 * (TAU / 5.0) - 0.3;
            (nw_music_center.0 + a.cos() * 4.4, nw_music_center.1 + a.sin() * 4.4)
        });
        let nw_lantern_pos = (-112.4, 22.00, -210.0);

        // NW Stage 1 & Stage 2 patrolling Mossy Shell-Beetles (non-damaging living billiard shells!)
        beetles.push(BeetleSpec { home_x: -36.6, home_z: -36.2, patrol_dx: 1.9, patrol_dz: -0.9, arena_id: 0, kind: BeetleKind::Mossy });
        beetles.push(BeetleSpec { home_x: -119.0, home_z: -139.0, patrol_dx: 4.0, patrol_dz: 1.5, arena_id: 1, kind: BeetleKind::Mossy });
        beetles.push(BeetleSpec { home_x: -127.0, home_z: -136.0, patrol_dx: -3.0, patrol_dz: 4.0, arena_id: 1, kind: BeetleKind::Mossy });
        // Append East Mountain main-path and side-gully beetles after West/NW so earlier indices stay stable.
        beetles.extend(east_beetles);

        // NW Floaty Burr-Bud #1 (carries Sprite #8) + East Foothill Burr-Bud #2 (blooms into mountain spring bounce pad!)
        burr_buds.push(BurrBudSpec { x: -92.6, z: -193.8, is_nw_puzzle: true });
        burr_buds.push(BurrBudSpec { x: east_burr_bud.0, z: east_burr_bud.1, is_nw_puzzle: false });
        mushrooms.push(MushroomSpec { x: -103.5, y: 22.10, z: -195.0, frost: false, launch_vy: 10.6, layer: 0 });

        let north_waterfall_cleft = (13.5, 7.40, -51.5);

        // =====================================================================
        // 5. WATER BODIES (Sanctuary Pool, West Creek, North Upper Spring Pool)
        // =====================================================================
        let water_bodies = vec![
            WaterBodySpec { tier: 1, level: 0.08, ax: sanctuary_pool.0, az: sanctuary_pool.1, bx: 0.0, bz: 0.0, radius: 4.8, is_circle: true },
            WaterBodySpec { tier: 2, level: -0.35, ax: -49.2, az: 17.8, bx: -86.6, bz: 27.2, radius: 3.9, is_circle: false },
            WaterBodySpec { tier: 3, level: 1.85, ax: -114.0, az: 5.0, bx: -124.0, bz: 12.0, radius: 5.6, is_circle: false },
            WaterBodySpec { tier: 4, level: 15.10, ax: upper_spring_pool.0, az: upper_spring_pool.1, bx: 0.0, bz: 0.0, radius: 4.55, is_circle: true },
        ];

        // =====================================================================
        // 6. ALL 15 WATER ELEMENTAL SPRITES (12 MAINLINE + 3 GOLD-CROWN HIDDEN) & 5 STONE LANTERNS
        //    Exact 1-to-1 match with Chapter 1 LDD (§04 15 Distinct Gameplay Archetypes)!
        // =====================================================================
        let sprites = [
            // #1 Hub Teaching (Burr-Bud #0 pushed into Sanctuary Pool)
            WaterSpriteSpec { id: 0, x: 4.2, y_hint: 0.35, z: -3.2, bonus_crown: false, condition: SpriteCondition::InsideHubBud, wing: SpriteWing::Hub },
            // #2 West 1/3 (Dual alternating vine-raft relay to South Reed Island)
            WaterSpriteSpec { id: 1, x: -72.0, y_hint: 0.68, z: 45.4, bonus_crown: false, condition: SpriteCondition::WestRaftIsland, wing: SpriteWing::West },
            // #3 West 2/3 (60m rolling boulder smashes Bramble Vine Barrier #36)
            WaterSpriteSpec { id: 2, x: -110.2, y_hint: 1.95, z: -9.2, bonus_crown: false, condition: SpriteCondition::BehindWestBramble, wing: SpriteWing::West },
            // #4 West 3/3 (Dual-gate waterwheel raises Floating Moss Dock to canopy alcove)
            WaterSpriteSpec { id: 3, x: west_drums.0, y_hint: 4.18, z: west_drums.1, bonus_crown: false, condition: SpriteCondition::WestWaterwheelLift, wing: SpriteWing::West },
            // #5★ West Hidden Gold Crown (20s timed dash through 8 floating dewdrop rings #52 -> Lookout Nook)
            WaterSpriteSpec { id: 4, x: -143.8, y_hint: 4.92, z: 34.6, bonus_crown: true, condition: SpriteCondition::WestTimedRings, wing: SpriteWing::West },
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

        let rock_screens: Vec<RockScreen> =
            valley_paths::ROCK_SCREENS.iter().map(|&(x, z, r, h)| RockScreen { x, z, r, h }).collect();

        let mut flights = Vec::new();
        for [from, to] in valley_paths::STAIRS {
            let n = valley_paths::FLIGHTS as f32;
            let (dx, dy, dz) = ((to.0 - from.0) / n, (to.2 - from.2) / n, (to.1 - from.1) / n);
            flights.extend((0..valley_paths::FLIGHTS).map(|k| {
                let up = k as f32;
                let at = (from.0 + dx * up, from.2 + dy * up, from.1 + dz * up);
                Flight { x: at.0, y: at.1, z: at.2, yaw: dz.atan2(dx), run: dx.hypot(dz), rise: dy, first: k == 0 }
            }));
        }
        let hanging = platforms.iter().filter(|p| p.kind == PlatformKind::RootBridge).map(|&p| Cut::Deck(p));
        let cuts = hanging.chain(flights.iter().map(|&f| Cut::Flight(f))).collect();

        // Pockets around puzzle nodes that stand beside their lane.
        let mut pads: Vec<Pad> = Vec::with_capacity(64);
        let mut pad = |x: f32, z: f32, r: f32, unlock_id: u8| pads.push(Pad { x, z, r, unlock_id });
        pad(east_wedge_pos.0, east_wedge_pos.1, 1.8, 0);
        pad(east_bud_basin.0, east_bud_basin.2, 2.2, 0);
        pad(north_waterfall_cleft.0, north_waterfall_cleft.2, 2.2, 0);
        pad(-165.0, -40.9, 1.9, 0); // room to work the boulder's lever log
        pad(west_wheel_debris_pos.0, west_wheel_debris_pos.1, 2.0, 0);
        pad(west_sluice_pos.0, west_sluice_pos.1, 2.0, 0);
        for &(x, _, z) in &east_fragile_pillars {
            pad(x, z, 2.4, 0);
        }
        for sp in &sprites {
            let (r, gate) = match sp.condition {
                SpriteCondition::BehindWestBramble => (1.9, UNLOCK_BRAMBLE),
                SpriteCondition::EastPlatformCourse => (1.25, 1),
                SpriteCondition::EastSporeChain => (1.25, 2),
                _ => (1.9, 0),
            };
            pad(sp.x, sp.z, r, gate);
        }
        for l in &lanterns {
            pad(l.x, l.z, 2.2, 0);
        }
        for m in &mushrooms {
            pad(m.x, m.z, 1.8, 0);
        }

        let ground_cells = CellIndex::build(trails.len(), BLEND_REACH, |i, x, z| Some((trails[i].edge_dist(x, z), true)));
        let items = trails.len() + pads.len() + platforms.len() + water_bodies.len();
        let corridor_cells = CellIndex::build(items, 0.0, |i, x, z| {
            let (d, unlock_id) = corridor_item(&trails, &pads, &platforms, &water_bodies, i, x, z)?;
            // Locked lanes never shorten the list: with them shut, the next item must still be in it.
            Some((d, unlock_id == 0))
        });

        Self {
            trails,
            platforms,
            mushrooms,
            spores,
            beetles,
            pinecones,
            wind_toads,
            east_smash_piles,
            east_stone_gates,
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
            west_drums,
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
            east_shortcut_logs: shortcut_logs,
            east_fragile_pillars,
            east_slalom_start,
            east_slalom_gates,
            east_wind_shelters,
            east_wedge_pos,
            east_boulder_lane,
            east_bud_basin,
            north_waterfall_cleft,
            verges: Vec::new(),
            verge_posts: Vec::new(),
            one_way_drops,
            lookouts,
            rock_screens,
            flights,
            cuts,
            pads,
            ground_cells,
            corridor_cells,
        }
        .settle_on_ground()
    }

    /// Valley landmarks stand on the finished ground instead of a hand-typed height.
    fn settle_on_ground(mut self) -> Self {
        let ground: Vec<f32> = self.mushrooms.iter().map(|m| self.elevation(m.x, m.z)).collect();
        for (m, y) in self.mushrooms.iter_mut().zip(ground) {
            if m.layer == 0 {
                m.y = y;
            }
        }
        for i in 0..SPRITE_TOTAL {
            let sp = self.sprites[i];
            let on_ground = matches!(sp.wing, SpriteWing::West | SpriteWing::Nw | SpriteWing::North)
                && !matches!(sp.condition, SpriteCondition::WestWaterwheelLift);
            if on_ground {
                self.sprites[i].y_hint = self.elevation(sp.x, sp.z) + 0.05;
            }
        }
        for i in [0, 3, 4] {
            self.lanterns[i].y = self.elevation(self.lanterns[i].x, self.lanterns[i].z);
        }
        self.verges = verges::plant(&self);
        self.verge_posts = self.verges.iter().flat_map(VergePiece::parts).map(|p| (p.x, p.z, p.r)).collect();
        self
    }

    /// Fast O(1) corridor evaluation returning `(clearance, blended_elev, dominant_kind)`.
    #[inline]
    pub fn sample_trails(&self, x: f32, z: f32) -> (f32, f32, TrailKind) {
        let g = self.sample_ground(x, z);
        (g.clear, g.base, g.kind)
    }

    /// Blends the lanes around `(x, z)`: the nearest one decides, neighbours fade in within `BLEND_REACH`.
    fn sample_ground(&self, x: f32, z: f32) -> Ground {
        let cell = self.ground_cells.at(x, z);
        if cell.is_empty() {
            // Smooth alpine outer backdrop hill rising outside playable paths (strictly inside the mountain cone!)
            let mr = (x - 150.0).hypot(z);
            let radial = (x * 0.0042).hypot(z * 0.0045);
            let east_massif = (1.0 - smooth(96.0, 122.0, mr))
                * smooth(18.0, 240.0, x)
                * (1.0 - smooth(70.0, 150.0, z.abs()))
                * 108.0;
            let base = (2.5 + east_massif + radial * 18.0).min(120.0);
            return Ground { clear: 999.0, base, bank: 3.8, run: 1.8, toward: 0.0, kind: TrailKind::MainPath };
        }
        let mut near = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); CELL_MAX];
        let mut clear = f32::INFINITY;
        let mut kind = TrailKind::MainPath;
        for (slot, &idx) in near.iter_mut().zip(cell) {
            let seg = &self.trails[idx as usize];
            let (u, dist, ox, oz) = seg.project(x, z);
            let edge = dist - seg.hw;
            if edge < clear {
                clear = edge;
                kind = seg.kind;
            }
            let toward_camera = if dist > 0.001 { (ox * CAMERA_SIDE.0 + oz * CAMERA_SIDE.1) / dist } else { 0.0 };
            *slot = (edge, u, dist, toward_camera);
        }
        // Everything deeper than this inside a lane counts as fully on it.
        const CORE: f32 = -1.2;
        let floor = clear.max(CORE);
        let cutoff = (-BLEND_REACH * BLEND_RATE).exp();
        let (mut w_sum, mut base, mut bank, mut run, mut toward) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        for (&(edge, u, dist, toward_camera), &idx) in near.iter().zip(cell) {
            let over = edge.max(CORE) - floor;
            if over >= BLEND_REACH {
                continue;
            }
            let seg = &self.trails[idx as usize];
            let w = (-over * BLEND_RATE).exp() - cutoff;
            let front = smooth(-0.25, 0.45, toward_camera);
            w_sum += w;
            base += w * seg.elev_at(u, dist);
            bank += w * (seg.bank.back + (seg.bank.front - seg.bank.back) * front);
            run += w * seg.bank.run;
            toward += w * toward_camera;
        }
        let k = 1.0 / w_sum.max(1e-6);
        Ground { clear, base: base * k, bank: bank * k, run: run * k, toward: toward * k, kind }
    }

    /// How trodden the ground is: `1` on the bare earth of a trail, `0` on untouched grass.
    pub fn trodden(&self, x: f32, z: f32) -> f32 {
        // A trail is broad in one place and little more than a footpath in the next.
        let wide = 1.0 + 0.24 * (x * 0.37 + z * 0.29).sin() + 0.14 * (x * 0.71 - z * 0.83 + 1.7).sin();
        let ragged = 0.13 * (x * 1.7 + z * 0.9).sin() + 0.10 * (x * 0.8 - z * 2.1).cos();
        let worn = |half: f32, away: f32| 1.0 - smooth(half * wide - 0.35, half * wide + 0.45, away + ragged);
        let lanes = self.ground_cells.at(x, z).iter().map(|&k| &self.trails[k as usize]);
        let most = lanes.filter(|t| t.dirt > 0.0).fold(0.0_f32, |most, t| most.max(worn(t.dirt, t.project(x, z).1)));
        if (x - BOWL_CENTER.0).hypot(z - BOWL_CENTER.1) > BOWL_RADIUS + 2.0 {
            return most;
        }
        let legs = BOWL_TRAIL.windows(2).map(|leg| {
            let ((ax, az), (bx, bz)) = (leg[0], leg[1]);
            let (dx, dz) = (bx - ax, bz - az);
            let u = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
            worn(1.75 * TRAIL_SHARE, (x - ax - dx * u).hypot(z - az - dz * u))
        });
        legs.fold(most, f32::max)
    }

    /// The step in the ground behind the wall of air: nobody walks on there, and everybody should see it. `rocky` is
    /// that of `valley`.
    fn shoulder(&self, x: f32, z: f32, g: &Ground, rocky: f32) -> Shoulder {
        let wall = self.route_render_clearance(x, z);
        // Stretches of bare rock and stretches of turf take turns, and neither keeps one height for long.
        let turn = (0.37 * x - 0.29 * z + 1.2 * (0.19 * x + 0.17 * z).sin() + 2.0).sin();
        let long = (0.61 * x + 0.47 * z + 1.3 * (0.23 * z - 0.11 * x).sin()).sin();
        let short = (0.93 * x - 1.07 * z + 0.7).cos();
        // Rock shows only where one looks straight at it, or where the banks are of rock anyway. High up it lies
        // under drifts of snow: no more than a few triangles wide, bare rock would look like splinters there.
        let turf = smooth(-0.05, 0.25, turn).max(smooth(-0.78, -0.60, g.toward)) * (1.0 - rocky);
        let turf = turf.max(smooth(BIOME_SNOW_START_Y - 6.0, BIOME_SNOW_START_Y, g.base));
        let rock_top = 1.72 + 0.24 * long + 0.06 * short;
        let turf_top = 1.15 + 0.20 * long + 0.10 * short;
        // Between the camera and the lane it stays below the sight line to Hero's feet.
        let top = (rock_top + (turf_top - rock_top) * turf).min(0.58 / g.toward.max(0.2));
        let foot = 0.02 + 0.06 * short;
        // Where the valley falls away behind it, it rounds off and lets go of the slope.
        let beyond = (wall - 1.3).max(0.0);
        Shoulder { top: g.base + top - 0.45 * beyond * beyond, part: smooth(foot, foot + 0.95 + 0.30 * turf, wall), turf }
    }

    /// The valley and its mountain as they lie, before anything is stepped up or carved, and how far the bank beside
    /// the lane is steep enough there to be bare rock.
    fn valley(&self, x: f32, z: f32, g: &Ground) -> (f32, f32) {
        let rough = 0.05 * (0.31 * x + 0.27 * z).sin() + 0.035 * (0.53 * z - 0.24 * x).cos();
        let mr = (x - 150.0).hypot(z);
        let on_bank = smooth(-0.1, g.run, g.clear);
        let wall_noise = if on_bank > 0.0 || mr < 126.0 {
            0.55 * (x * 0.14 + z * 0.17).sin() + 0.38 * (x * 0.29 - z * 0.23).cos()
        } else {
            0.0
        };

        // Valley: every lane is a shallow trench between two banks.
        let bank = g.bank + wall_noise * g.bank / 3.8;
        let mut h = g.base + rough + on_bank * bank;
        let mut rocky = smooth(1.25, 1.60, bank);

        // Solid conical East Snow Mountain massif beneath the 22 carved switchbacks so the
        // mountain stands as a grand, unmistakable +116m snow-capped peak from every vantage point!
        if mr < 126.0 {
            let s_u = (1.0 - smooth(6.0, 126.0, mr)).clamp(0.0, 1.0);
            let lin_u = ((122.0 - mr) / 114.0).clamp(0.0, 1.0);
            let cone_u = s_u * 0.35 + lin_u * 0.65;
            let ridge_flute = 1.0 + 0.06 * ((z.atan2(x - 150.0)) * 5.0 + mr * 0.04).sin();
            let cone_h = cone_u * 116.5 * ridge_flute;
            // Smoothly carve the 22 winding trails directly into the solid conical alpine massif;
            // a few metres away from a lane only the bare cone remains.
            let trail_cut = rough + if g.clear > 4.674 { 1.0 } else { g.base };
            let off_trail = smooth(-0.15, 3.8, g.clear);
            let cone = (cone_h + wall_noise * 1.4).max(trail_cut - 2.0);
            let massif = trail_cut * (1.0 - off_trail) + cone * off_trail;
            let valley = smooth(108.0, 126.0, mr);
            h = massif + (h - massif) * valley;
            let steep = smooth(2.2, 3.2, cone - trail_cut);
            rocky = steep + (rocky - steep) * valley;
        }
        if mr > 112.0 && g.clear > 8.0 {
            // Outside the mountain cone and far from any valley lane, taper off-route backdrop height
            // gently into the valley foothills so higher mountain turns never project phantom plateaus.
            let taper = smooth(112.0, 124.0, mr) * smooth(8.0, 18.0, g.clear);
            h += (h.min(22.0) - h) * taper;
        }
        (h, rocky)
    }

    /// Analytical elevation at any `(x, z)` in the 560m × 520m valley.
    pub fn elevation(&self, x: f32, z: f32) -> f32 {
        self.ground::<false>(x, z).0
    }

    /// The elevation, and how far turf covers the ground there however steep it is: `1` on the grassy steps beside
    /// the lanes.
    pub fn elevation_and_turf(&self, x: f32, z: f32) -> (f32, f32) {
        self.ground::<true>(x, z)
    }

    fn ground<const TURF: bool>(&self, x: f32, z: f32) -> (f32, f32) {
        let g = self.sample_ground(x, z);
        let (mut h, rocky) = self.valley(x, z, &g);
        let mut turf = 0.0;
        // Beside the lanes the ground steps up, wherever it does not already.
        let from = if TURF { -0.8 } else { -0.05 };
        if g.clear > from && g.clear < SHOULDER_REACH && h < g.base + SHOULDER_TOP {
            let step = self.shoulder(x, z, &g, rocky);
            turf = step.turf
                * (1.0 - smooth(SHOULDER_TOP - 0.4, SHOULDER_TOP, h - g.base))
                * (1.0 - smooth(SHOULDER_REACH - 2.0, SHOULDER_REACH, g.clear));
            let lacking = step.top - h;
            if lacking > 0.0 {
                h += step.part * lacking * lacking / (lacking + 0.12);
            }
        }

        h = self.cuts.iter().filter_map(|cut| cut.lid(x, z, g.clear)).fold(h, f32::min);

        // Flatten Central Sanctuary Hub gently around (0, 0) & carve shallow Sanctuary Pool at (0, -4.5)
        let pool_carve = self.water_bodies[0].carve(x, z, -0.6, 0.55);
        h = h * (1.0 - pool_carve) + (0.08 - 0.34) * pool_carve;

        // Carve West Creek main channel (-1.15m bed under -0.35m water)
        let creek_carve = self.water_bodies[1].carve(x, z, -0.8, 0.9);
        h = h * (1.0 - creek_carve) - 1.15 * creek_carve;

        // Carve West Waterwheel Plunge Basin
        let wheel_carve = self.water_bodies[2].carve(x, z, -0.7, 0.8);
        h = h * (1.0 - wheel_carve) + (1.85 - 0.65) * wheel_carve;

        // Carve North Upper Spring Pool at (0, -56)
        let up_carve = self.water_bodies[3].carve(x, z, -0.6, 0.4);
        (h * (1.0 - up_carve) + (15.10 - 0.72) * up_carve, turf)
    }

    /// Keeps a body that dropped over a one-way ledge from crossing back up.
    /// Returns the corrected `(x, z)` and the downhill normal when `to` would climb the face.
    pub fn one_way_block(&self, from: (f32, f32), to: (f32, f32), radius: f32) -> Option<(f32, f32, f32, f32)> {
        self.one_way_drops.iter().find_map(|d| {
            let below = |p: (f32, f32)| (p.0 - d.x) * d.nx + (p.1 - d.z) * d.nz;
            let across = (to.0 - d.x) * -d.nz + (to.1 - d.z) * d.nx;
            let (was, now) = (below(from), below(to));
            let limit = was.min(radius + 0.08);
            if !(0.0..4.0).contains(&was) || now >= limit || across.abs() > d.half {
                return None;
            }
            let back = limit - now;
            Some((to.0 + d.nx * back, to.1 + d.nz * back, d.nx, d.nz))
        })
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
            let top = p.top_at(x, z);
            if top > best_y && top <= foot_y + 0.62 && p.contains_xz(x, z, 0.16) {
                best_y = top;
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
        let mut min_d = 999.0_f32;
        for &code in self.corridor_cells.at(x, z) {
            let item = corridor_item(&self.trails, &self.pads, &self.platforms, &self.water_bodies, code as usize, x, z);
            if let Some((d, unlock_id)) = item {
                if d < min_d && (unlock_id == 0 || unlocked_mask & (1 << unlock_id) != 0) {
                    min_d = d;
                }
            }
        }
        min_d
    }

    /// Distance to any designed playable route (including unlockable shortcuts/docks),
    /// used by path-focused terrain culling so ONLY path-visible areas + full screen margins are rendered!
    pub fn route_render_clearance(&self, x: f32, z: f32) -> f32 {
        self.playable_corridor_clearance(x, z, 0xFF)
    }

    /// Whether something with a ground radius of `radius` can take root at `(x, z)` and keep its roots out of
    /// sight. A slope that climbs towards the camera faster than its sight line shows only in the opening before
    /// Hero, and nothing of it is drawn there (`gpu::only_upper_sides`): the camera would look under whatever
    /// stands on it.
    pub fn camera_sees_ground(&self, x: f32, z: f32, radius: f32) -> bool {
        self.covers_roots(x, z, radius, 0.25)
    }

    /// The same for roots that reach `deep` metres into the ground.
    pub fn covers_roots(&self, x: f32, z: f32, radius: f32, deep: f32) -> bool {
        /// How far in front of them the ground may lie that covers them.
        const REACH: f32 = 3.0;
        const STEP: f32 = 0.2;
        [(0.0, 0.0), (0.0, 1.0), (0.7, 0.7), (-0.7, 0.7), (1.0, 0.0), (-1.0, 0.0)].iter().all(|&(across, near)| {
            let height = |away: f32| {
                let (across, near) = (across * radius, near * radius + away);
                self.elevation(x + CAMERA_SIDE.1 * across + CAMERA_SIDE.0 * near, z - CAMERA_SIDE.0 * across + CAMERA_SIDE.1 * near)
            };
            // Up the sight line from the roots until it comes out of the ground
            let root = height(0.0) - deep;
            (1..=(REACH / STEP) as usize).map(|k| k as f32 * STEP).any(|away| height(away) <= root + away * SIGHT_RISE)
        })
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
            if !wb.may_reach(x, z, 0.12) {
                continue;
            }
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

pub mod nav {
    use super::*;
    use std::cmp::Ordering;
    use std::collections::{BinaryHeap, HashMap};
    #[cfg(test)]
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex, OnceLock};

    pub const GRID: f32 = 0.5;
    pub const GRID_X: usize = ((WORLD_MAX_X - WORLD_MIN_X) / GRID) as usize;
    pub const GRID_Z: usize = ((WORLD_MAX_Z - WORLD_MIN_Z) / GRID) as usize;
    /// Air-wall margin used by Hero.
    pub const AIRWALL: f32 = 0.28;
    /// Steepest rise per metre Hero walks up without jumping.
    pub const WALK_GRADE: f32 = 0.9;

    pub fn grid_cell(x: f32, z: f32) -> (usize, usize) {
        let i = ((x - WORLD_MIN_X) / GRID).clamp(0.0, (GRID_X - 1) as f32) as usize;
        let j = ((z - WORLD_MIN_Z) / GRID).clamp(0.0, (GRID_Z - 1) as f32) as usize;
        (i, j)
    }

    pub fn cell_pos(i: usize, j: usize) -> (f32, f32) {
        (WORLD_MIN_X + (i as f32 + 0.5) * GRID, WORLD_MIN_Z + (j as f32 + 0.5) * GRID)
    }

    struct NavGrid {
        open: Vec<bool>,
        ground: Vec<f32>,
        sprung: Vec<bool>,
    }

    fn nav_grid(mask: u8) -> Arc<NavGrid> {
        static CACHE: OnceLock<Mutex<HashMap<u8, Arc<NavGrid>>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(hit) = cache.lock().unwrap().get(&mask).cloned() {
            return hit;
        }
        let ws = world_spec();
        let mut open = vec![false; GRID_X * GRID_Z];
        for j in 0..GRID_Z {
            for i in 0..GRID_X {
                let (x, z) = cell_pos(i, j);
                open[j * GRID_X + i] = ws.playable_corridor_clearance(x, z, mask) <= AIRWALL;
            }
        }
        let mut close = |x: f32, z: f32, reach: f32, apart: &dyn Fn(f32, f32) -> f32| {
            let (i0, j0) = grid_cell(x - reach, z - reach);
            let (i1, j1) = grid_cell(x + reach, z + reach);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let (cx, cz) = cell_pos(i, j);
                    if apart(cx, cz) < 0.38 {
                        open[j * GRID_X + i] = false;
                    }
                }
            }
        };
        for &(x, z, r) in &ws.verge_posts {
            close(x, z, r + 0.38, &|cx, cz| (cx - x).hypot(cz - z) - r);
        }
        for l in &ws.lanterns {
            let r = crate::scene::LAMP_BASE;
            close(l.x, l.z, r + 0.42, &|cx, cz| (cx - l.x).hypot(cz - l.z) - r);
        }
        for (x, z, r) in crate::boulder::lever_posts() {
            close(x, z, r + 0.38, &|cx, cz| (cx - x).hypot(cz - z) - r);
        }
        for c in crate::wpe::ch1_layout().solids.iter().filter(|c| !c.step_up) {
            let ground = ws.elevation(c.x, c.z);
            if c.top_y > ground + 0.62 && c.base_y < ground + 0.65 {
                close(c.x, c.z, c.approx_radius() + 0.38, &|cx, cz| c.signed_dist_xz(cx, cz));
            }
        }
        let mut ground = vec![0.0; GRID_X * GRID_Z];
        let mut sprung = vec![false; GRID_X * GRID_Z];
        for c in 0..GRID_X * GRID_Z {
            if open[c] {
                let (x, z) = cell_pos(c % GRID_X, c / GRID_X);
                ground[c] = ws.elevation(x, z);
                sprung[c] = ws.mushrooms.iter().any(|m| (m.x - x).hypot(m.z - z) < 7.0);
            }
        }
        let built = Arc::new(NavGrid { open, ground, sprung });
        cache.lock().unwrap().insert(mask, Arc::clone(&built));
        built
    }

    #[cfg(test)]
    pub fn walk_from(from: (f32, f32), mask: u8) -> Vec<f32> {
        walk_field(from, mask, WALK_GRADE, false)
    }

    #[cfg(test)]
    pub fn walk_field(from: (f32, f32), mask: u8, grade: f32, back: bool) -> Vec<f32> {
        let ws = world_spec();
        let grid = nav_grid(mask);
        let mut dist = vec![f32::INFINITY; GRID_X * GRID_Z];
        let (i, j) = grid_cell(from.0, from.1);
        let mut queue = VecDeque::from([(i, j)]);
        dist[j * GRID_X + i] = 0.0;
        while let Some((i, j)) = queue.pop_front() {
            let here = dist[j * GRID_X + i];
            for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (a, b) = ((i as i32 + di) as usize, (j as i32 + dj) as usize);
                if a >= GRID_X || b >= GRID_Z || !grid.open[b * GRID_X + a] {
                    continue;
                }
                let (p, q) = if back { ((a, b), (i, j)) } else { ((i, j), (a, b)) };
                let step = GRID * if di != 0 && dj != 0 { 1.414 } else { 1.0 };
                let pi = p.1 * GRID_X + p.0;
                let qi = q.1 * GRID_X + q.0;
                let rise = grid.ground[qi] - grid.ground[pi];
                if ws.one_way_block(cell_pos(p.0, p.1), cell_pos(q.0, q.1), 0.36).is_some()
                    || (rise > step * grade && !grid.sprung[pi])
                {
                    continue;
                }
                let next = here + step;
                if next + 0.001 < dist[b * GRID_X + a] {
                    dist[b * GRID_X + a] = next;
                    queue.push_back((a, b));
                }
            }
        }
        dist
    }

    #[derive(Copy, Clone)]
    struct Node {
        f: f32,
        g: f32,
        idx: usize,
    }
    impl PartialEq for Node {
        fn eq(&self, other: &Self) -> bool {
            self.f.to_bits() == other.f.to_bits()
        }
    }
    impl Eq for Node {}
    impl Ord for Node {
        fn cmp(&self, other: &Self) -> Ordering {
            other.f.total_cmp(&self.f)
        }
    }
    impl PartialOrd for Node {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    /// Shortest way on foot from `from` to within `reach` of `to`, one point every half metre.
    /// Uses A* over the cached navigation grid so live 60 fps autoplay queries run in < 1 ms.
    pub fn walk_route(from: (f32, f32), to: (f32, f32), mask: u8, reach: f32) -> Option<Vec<(f32, f32)>> {
        let ws = world_spec();
        let grid = nav_grid(mask);
        let (si, sj) = grid_cell(from.0, from.1);
        let start = sj * GRID_X + si;
        let start_y = if grid.open[start] { grid.ground[start] } else { ws.elevation(from.0, from.1) };
        let h = |i: usize, j: usize| {
            let (x, z) = cell_pos(i, j);
            (x - to.0).hypot(z - to.1)
        };
        let mut g_score = vec![f32::INFINITY; GRID_X * GRID_Z];
        let mut parent = vec![usize::MAX; GRID_X * GRID_Z];
        let mut heap = BinaryHeap::new();
        g_score[start] = 0.0;
        heap.push(Node { f: h(si, sj), g: 0.0, idx: start });
        // If Hero stands right on the lip/rim of a closed cell (e.g., landing off a bridge),
        // seed nearby open cells within 1.5 m so routing never stalls.
        if !grid.open[start] {
            for dj in -3i32..=3 {
                for di in -3i32..=3 {
                    let (a, b) = (si as i32 + di, sj as i32 + dj);
                    if a < 0 || b < 0 || a >= GRID_X as i32 || b >= GRID_Z as i32 {
                        continue;
                    }
                    let nidx = b as usize * GRID_X + a as usize;
                    if grid.open[nidx] && (grid.ground[nidx] - start_y).abs() < 1.8 {
                        let d = ((di * di + dj * dj) as f32).sqrt() * GRID;
                        if d < g_score[nidx] {
                            g_score[nidx] = d;
                            parent[nidx] = start;
                            heap.push(Node { f: d + h(a as usize, b as usize), g: d, idx: nidx });
                        }
                    }
                }
            }
        }

        let mut goal_idx = None;
        while let Some(Node { g, idx, .. }) = heap.pop() {
            if g > g_score[idx] + 0.001 {
                continue;
            }
            let (i, j) = (idx % GRID_X, idx / GRID_X);
            if h(i, j) < reach {
                goal_idx = Some(idx);
                break;
            }
            for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (a, b) = ((i as i32 + di) as usize, (j as i32 + dj) as usize);
                if a >= GRID_X || b >= GRID_Z {
                    continue;
                }
                let nidx = b * GRID_X + a;
                if !grid.open[nidx] {
                    continue;
                }
                let step = GRID * if di != 0 && dj != 0 { 1.414 } else { 1.0 };
                let rise = grid.ground[nidx] - grid.ground[idx];
                if ws.one_way_block(cell_pos(i, j), cell_pos(a, b), 0.36).is_some()
                    || (rise > step * WALK_GRADE && !grid.sprung[idx])
                {
                    continue;
                }
                let ng = g + step;
                if ng + 0.001 < g_score[nidx] {
                    g_score[nidx] = ng;
                    parent[nidx] = idx;
                    heap.push(Node { f: ng + h(a, b), g: ng, idx: nidx });
                }
            }
        }
        let mut cur = goal_idx?;
        let mut way = vec![cell_pos(cur % GRID_X, cur / GRID_X)];
        while parent[cur] != usize::MAX {
            cur = parent[cur];
            way.push(cell_pos(cur % GRID_X, cur / GRID_X));
        }
        way.reverse();
        Some(way)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::nav::{grid_cell, walk_field, walk_from, GRID, GRID_X, GRID_Z};
    pub(crate) use super::nav::walk_route;
    use super::valley_paths::PathRole;
    use super::*;

    #[test]
    fn east_snow_mountain_meets_22_layer_110m_high_density_budget() {
        let ws = world_spec();
        assert_eq!(
            ws.mountain_layers.len(),
            22,
            "East snow mountain must have exactly 22 high-density layers, got {}",
            ws.mountain_layers.len()
        );
        assert!(
            ws.mountain_summit_y >= 110.0,
            "East snow mountain summit must reach >= 110m, got {:.2}m",
            ws.mountain_summit_y
        );
        assert!(
            ws.mountain_total_length_m >= 950.0,
            "East snow mountain unfolded trail length must exceed 950m, got {:.1}m",
            ws.mountain_total_length_m
        );
        let climb_secs = ws.estimate_nonstop_climb_secs();
        assert!(
            climb_secs >= 260.0,
            "Estimated nonstop climb duration should be >= 260s, got {:.1}s",
            climb_secs
        );
        // Verify all 4 altitude biomes + high-density enemies & props exist along the 22-layer climb!
        let snow_layers = ws.mountain_layers.iter().filter(|l| l.has_snow_or_ice).count();
        let mush_cliffs = ws.mountain_layers.iter().filter(|l| l.requires_mushroom).count();
        let spore_chasms = ws.mountain_layers.iter().filter(|l| l.requires_spore_chain).count();
        assert!(snow_layers >= 6, "Expected >= 6 snow/ice summit layers, got {snow_layers}");
        assert!(mush_cliffs >= 6, "Expected >= 6 mushroom-gated cliffs/pillars, got {mush_cliffs}");
        assert!(spore_chasms >= 4, "Expected >= 4 mid-air spore-bouncer chasms, got {spore_chasms}");
        assert!(ws.pinecones.len() >= 6, "Expected >= 6 Spiky Pinecone Rollers, got {}", ws.pinecones.len());
        assert!(ws.wind_toads.len() >= 6, "Expected >= 6 Wind-Puff Moss Toads, got {}", ws.wind_toads.len());
        assert!(ws.east_smash_piles.len() >= 6, "Expected >= 6 smashable rock/ice piles, got {}", ws.east_smash_piles.len());
        assert!(ws.east_stone_gates.len() >= 3, "Expected >= 3 East Stone Gates, got {}", ws.east_stone_gates.len());
        assert!(ws.east_fragile_pillars.len() >= 9, "Expected >= 9 fragile moss pillars, got {}", ws.east_fragile_pillars.len());
        assert_eq!(ws.east_shortcut_logs.len(), 3);
        assert_eq!(ws.sprites.len(), SPRITE_TOTAL);
        assert_eq!(ws.lanterns.len(), LANTERN_COUNT);
    }

    const JUMP_GRADE: f32 = 3.6;

    /// Walking distance to the nearest open cell within `reach` metres of `(x, z)`.
    fn walked_to(dist: &[f32], x: f32, z: f32, reach: f32) -> f32 {
        let mut best = f32::INFINITY;
        let (i0, j0) = grid_cell(x - reach, z - reach);
        let (i1, j1) = grid_cell(x + reach, z + reach);
        for j in j0..=j1 {
            for i in i0..=i1 {
                best = best.min(dist[j * GRID_X + i]);
            }
        }
        best
    }

    const GATES_SHUT: u8 = 0;
    const GATES_OPEN: u8 = 0xFF;

    #[test]
    fn valley_lanes_keep_the_design_width_and_only_rooms_open_up() {
        let ws = world_spec();
        for path in PATHS.iter().chain(LEDGE_LINKS) {
            let full = path.hw * 2.0;
            assert!((2.8..=5.5).contains(&full), "Lane from {:?} is {full:.1} m wide", path.nodes[0]);
        }
        for t in ws.trails.iter().filter(|t| t.mountain_layer > 0 && t.length_2d() > 0.1) {
            let set_piece = matches!(t.mountain_layer, 2 | 9 | 11 | 15 | 22);
            assert!(t.hw * 2.0 >= 2.8 && (set_piece || t.hw * 2.0 <= 4.2), "Mountain layer {} lane is {:.1} m wide", t.mountain_layer, t.hw * 2.0);
        }
        // Measured on the ground, junctions included: most of what Hero can stand on is lane, not field.
        let (mut lane, mut wide) = (0usize, 0usize);
        for j in 0..GRID_Z / 2 {
            for i in 0..GRID_X / 2 {
                let (x, z) = (WORLD_MIN_X + i as f32 * GRID * 2.0, WORLD_MIN_Z + j as f32 * GRID * 2.0);
                if ws.playable_corridor_clearance(x, z, GATES_OPEN) > 0.0 {
                    continue;
                }
                // A spot is "wide" when a 3.4 m circle around it is walkable all round.
                let roomy = (0..12).all(|k| {
                    let (s, c) = (k as f32 * TAU / 12.0).sin_cos();
                    ws.playable_corridor_clearance(x + c * 3.4, z + s * 3.4, GATES_OPEN) <= 0.0
                });
                if roomy { wide += 1 } else { lane += 1 }
            }
        }
        let share = wide as f32 / (lane + wide) as f32;
        assert!(share < 0.10, "{:.0}% of the walkable ground is open field", share * 100.0);
    }

    #[test]
    fn every_wing_offers_forks_loops_and_dead_ends() {
        let count = |kinds: &[TrailKind], role: PathRole| PATHS.iter().filter(|p| kinds.contains(&p.kind) && p.role == role).count();
        let west = [TrailKind::WestCreekBank, TrailKind::WestBoulderChute, TrailKind::MainPath];
        let nw = [TrailKind::NwSilvergrass];
        assert!(count(&west, PathRole::Loop) >= 4 && count(&west, PathRole::Nook) >= 1);
        assert!(count(&nw, PathRole::Loop) >= 6 && count(&nw, PathRole::Nook) >= 2);
        assert!(count(&nw, PathRole::Shortcut) == 1 && count(&west, PathRole::Shortcut) == 1);
        let ws = world_spec();
        assert!(ws.lookouts.len() >= 5, "Dead ends must pay off with a lookout");
        assert!(ws.one_way_drops.len() >= 4);
        // No lane runs straight for longer than a hero-screen, except the boulder's 60 m chute.
        for path in PATHS.iter().filter(|p| p.kind != TrailKind::WestBoulderChute && p.kind != TrailKind::NorthFinale) {
            for n in path.nodes.windows(3) {
                let (a, b) = ((n[1].1 - n[0].1).atan2(n[1].0 - n[0].0), (n[2].1 - n[1].1).atan2(n[2].0 - n[1].0));
                let turn = ((b - a + TAU * 1.5) % TAU - TAU * 0.5).abs();
                let run = (n[2].0 - n[0].0).hypot(n[2].1 - n[0].1);
                assert!(turn > 0.12 || run < 14.0, "Lane runs straight past {:?}", n[1]);
            }
        }
    }

    #[test]
    fn hero_can_reach_every_sprite_lantern_and_puzzle_on_foot() {
        let ws = world_spec();
        let open = walk_from((0.0, 5.2), GATES_OPEN);
        let mut goals: Vec<(String, f32, f32, f32)> = Vec::new();
        goals.extend(ws.sprites.iter().map(|s| (format!("sprite #{}", s.id + 1), s.x, s.z, 1.0)));
        goals.extend(ws.lanterns.iter().map(|l| (format!("lantern {}", l.id), l.x, l.z, 1.0)));
        goals.extend(ws.lookouts.iter().map(|l| ("lookout".to_string(), l.0, l.1, 1.0)));
        goals.extend(ws.mushrooms.iter().map(|m| (format!("mushroom L{}", m.layer), m.x, m.z, 0.6)));
        goals.extend(ws.west_rings.iter().map(|r| ("dew ring".to_string(), r.0, r.2, 0.8)));
        goals.extend(ws.burr_buds.iter().map(|b| ("burr bud".to_string(), b.x, b.z, 1.0)));
        goals.extend(ws.nw_chase_waypoints.iter().map(|w| ("chase perch".to_string(), w.0, w.1, 0.8)));
        goals.extend(ws.nw_music_pads.iter().map(|p| ("music pad".to_string(), p.0, p.1, 0.6)));
        for (name, p, reach) in [
            ("boulder lever", ws.west_wedge_pos, 1.6),
            ("wheel debris", ws.west_wheel_debris_pos, 1.0),
            ("wheel sluice", ws.west_sluice_pos, 1.0),
            ("nw sluice", ws.nw_sluice_pos, 1.8),
            ("cage", ws.nw_cage_pos, 1.0),
        ] {
            goals.push((name.to_string(), p.0, p.1, reach));
        }
        for (name, x, z, reach) in goals {
            assert!(walked_to(&open, x, z, reach).is_finite(), "Hero cannot walk to {name} at ({x:.1}, {z:.1})");
        }
    }

    #[test]
    fn hero_can_always_walk_back_to_the_pool() {
        for mask in [GATES_SHUT, GATES_OPEN] {
            let out = walk_field((0.0, 5.2), mask, JUMP_GRADE, false);
            let home = walk_field((0.0, 5.2), mask, JUMP_GRADE, true);
            let trapped: Vec<_> = (0..out.len())
                .filter(|&c| out[c].is_finite() && !home[c].is_finite())
                .map(|c| (WORLD_MIN_X + (c % GRID_X) as f32 * GRID, WORLD_MIN_Z + (c / GRID_X) as f32 * GRID))
                .collect();
            assert!(trapped.is_empty(), "gates {mask:#x}: no way back from {} spots, such as {:?}", trapped.len(), &trapped[..trapped.len().min(12)]);
        }
    }

    #[test]
    fn bramble_and_cracked_wall_keep_their_lanes_shut_until_broken() {
        let ws = world_spec();
        let shut = walk_from((0.0, 5.2), GATES_SHUT);
        let bramble = &ws.sprites[2];
        assert!(!walked_to(&shut, bramble.x, bramble.z, 1.0).is_finite(), "Sprite #3 must stay behind the bramble");
        assert!(!walked_to(&shut, -44.2, -51.4, 0.6).is_finite(), "Quick lane must stay behind the cracked wall");
        // Sprites #10 and #11 sit at the far tips of knocked-down East shortcut logs #0 and #1!
        for &id in &[9usize, 10] {
            let sp = &ws.sprites[id];
            assert!(!walked_to(&shut, sp.x, sp.z, 1.0).is_finite(), "Sprite #{} must stay locked until its shortcut log falls", id + 1);
        }
        // Everything else needs neither gate nor kicked log.
        for s in ws.sprites.iter().filter(|s| !matches!(s.id, 2 | 9 | 10)) {
            assert!(walked_to(&shut, s.x, s.z, 1.0).is_finite(), "Sprite #{} must not need a gate", s.id + 1);
        }
        // Opening them shortens the way.
        let open = walk_from((0.0, 5.2), GATES_OPEN);
        let (slow, quick) = (walked_to(&shut, -53.6, -55.8, 0.6), walked_to(&open, -53.6, -55.8, 0.6));
        assert!(quick + 15.0 < slow, "Cracked wall saves only {:.0} m", slow - quick);
        let court = (ws.west_bramble_pos.0 - 3.0, ws.west_bramble_pos.1);
        let (long, home) = (walk_from(court, GATES_SHUT), walk_from(court, GATES_OPEN));
        let (long, home) = (walked_to(&long, 0.0, 5.2, 0.6), walked_to(&home, 0.0, 5.2, 0.6));
        assert!(home + 15.0 < long, "Way home behind the bramble saves only {:.0} m ({long:.0} vs {home:.0})", long - home);
    }

    #[test]
    fn ledges_let_hero_drop_but_never_climb_back() {
        let ws = world_spec();
        for d in &ws.one_way_drops {
            let above = (d.x - d.nx * 1.2, d.z - d.nz * 1.2);
            let below = (d.x + d.nx * 1.2, d.z + d.nz * 1.2);
            assert!(ws.elevation(above.0, above.1) > ws.elevation(below.0, below.1) + 2.2, "Ledge at ({}, {}) is too low", d.x, d.z);
            let step = |p: (f32, f32), s: f32| (p.0 + d.nx * s, p.1 + d.nz * s);
            // Walking off the lip is free all the way down.
            let mut p = above;
            for _ in 0..40 {
                assert!(ws.one_way_block(p, step(p, 0.066), 0.365).is_none());
                p = step(p, 0.066);
            }
            // Pushing back up stops at the foot of the face.
            for _ in 0..80 {
                let next = step(p, -0.066);
                p = ws.one_way_block(p, next, 0.365).map_or(next, |b| (b.0, b.1));
            }
            let rest = (p.0 - d.x) * d.nx + (p.1 - d.z) * d.nz;
            assert!(rest > 0.3, "Hero climbed the ledge at ({}, {}) to {rest:.2}", d.x, d.z);
        }
    }

    #[test]
    fn mountain_turns_never_touch_so_no_layer_can_be_skipped() {
        let ws = world_spec();
        // With the two kick-down logs still up, the only way to the summit is the whole climb.
        let foot = ws.mountain_layers[0].start;
        let dist = walk_from((foot[0], foot[2]), GATES_SHUT);
        let mut walked = 0.0_f32;
        for cp in &ws.mountain_layers {
            let d = walked_to(&dist, cp.end[0], cp.end[2], 0.6);
            assert!(d.is_finite() && d > walked, "Layer {} is reached after {d:.0} m, before layer {} ({walked:.0} m)", cp.layer, cp.layer - 1);
            walked = d;
        }
        assert!(walked >= 900.0, "Summit is only {walked:.0} m of walking away");
    }

    /// Nobody shall wonder why there is no way on: wherever Hero is held back, the ground rises before him.
    #[test]
    fn the_ground_steps_up_where_hero_is_held_back() {
        let ws = world_spec();
        let clear = |x: f32, z: f32| ws.route_render_clearance(x, z);
        let edges = crate::jobs::all(1040, |j| {
            let z = -260.0 + j as f32 * 0.5;
            let mut edges = Vec::new();
            for x in (0..1120).map(|i| -280.0 + i as f32 * 0.5) {
                let away = clear(x, z);
                if !(0.0..0.5).contains(&away) {
                    continue;
                }
                let (dx, dz) = (clear(x + 0.3, z) - clear(x - 0.3, z), clear(x, z + 0.3) - clear(x, z - 0.3));
                let len = dx.hypot(dz);
                let (nx, nz) = (dx / len, dz / len);
                let at = |far: f32| (x + nx * (far - away), z + nz * (far - away));
                let (lane, behind) = (at(-0.17), at(1.08));
                let over = |(x, z)| ws.water_at(x, z).is_some() || ws.platforms.iter().any(|p| p.contains_xz(x, z, 0.3));
                // Between two lanes that meet there is no room for a step, and none belongs on a shore or a deck.
                if len < 0.3 || clear(behind.0, behind.1) < 0.9 || over(lane) || over(behind) {
                    continue;
                }
                let rise = ws.elevation(behind.0, behind.1) - ws.elevation(lane.0, lane.1);
                edges.push((rise, nx * CAMERA_SIDE.0 + nz * CAMERA_SIDE.1, x, z));
            }
            edges
        })
        .concat();
        let share = |picked: &dyn Fn(f32, f32) -> bool, enough: f32| {
            let picked: Vec<_> = edges.iter().filter(|e| picked(e.1, e.2)).collect();
            picked.iter().filter(|e| e.0 >= enough).count() as f32 / picked.len() as f32
        };
        assert!(edges.len() > 8000, "only {} places found", edges.len());
        for (place, east) in [("valley", false), ("mountain", true)] {
            let here = |x: f32| (x > 38.0) == east;
            assert!(share(&|side, x| here(x) && side < 0.3, 0.6) > 0.95, "{place}: behind and beside the lanes");
            assert!(share(&|side, x| here(x) && side >= 0.3, 0.3) > 0.95, "{place}: before the lanes");
        }
    }
}
