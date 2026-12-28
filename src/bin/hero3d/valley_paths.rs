//! Chapter 1 walkable path network: the hand-placed plan of every trodden lane outside the East Mountain.
//!
//! The valley reads as open meadow, but only these lanes are walkable. Widths follow the LDD
//! (`2.8–5.5 m` full width), so `hw` below is HALF of that: `1.4..=2.75`. Rooms (courts, puzzle
//! arenas, lantern terraces) are the only wider spots.
//!
//! Layout rules, borrowed from classic isometric RPG maps:
//! - a lane bends every 7–8 m, about one hero-screen, and the bend hides what comes next;
//! - neighbouring lanes lie 7–9 m apart, so the player sees the next lane but has to find the way in;
//! - every wing has forks: a `Loop` rejoins the network, a `Nook` is a short dead end with a lookout,
//!   a `Shortcut` is a way home that opens from its far side;
//! - a `Ledge` drops onto a lower lane and cannot be climbed back.
use super::{
    TrailKind::{self, *},
    FLIGHT_FREE,
};

/// Bit in the unlock mask: the rolling boulder has smashed the West bramble.
pub const UNLOCK_BRAMBLE: u8 = 4;
/// Bit in the unlock mask: a beetle shell has broken the NW cracked wall.
pub const UNLOCK_CRACKED_WALL: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathRole {
    /// Leads forward, always open.
    Main,
    /// A second way round: leaves the network and rejoins it.
    Loop,
    /// Short dead end that pays off with a lookout.
    Nook,
    /// Way home that opens from its far side.
    Shortcut,
}

/// What stands here and there beside a lane, see `verges`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verge {
    /// Nothing but its banks.
    Bare,
    /// Boulders, fallen trunks, stumps, ferns, shrubs and crooked trees.
    Wild,
    /// Old walls (#54) and standing stones among them.
    Ruins,
}

#[derive(Clone, Copy, Debug)]
pub struct PathSpec {
    pub kind: TrailKind,
    /// Half of the walkable width in metres.
    pub hw: f32,
    /// Checked by the layout tests: every wing keeps its loops, dead ends and ways home.
    #[allow(dead_code)]
    pub role: PathRole,
    pub verge: Verge,
    /// `0` = always open, otherwise the bit in the unlock mask that opens the whole lane.
    pub unlock_id: u8,
    /// Trodden centre line as `(x, z, elevation)`.
    pub nodes: &'static [(f32, f32, f32)],
}

/// A round court, arena or terrace where lanes meet.
#[derive(Clone, Copy, Debug)]
pub struct RoomSpec {
    pub kind: TrailKind,
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub r: f32,
}

/// One-way drop from `lip` down to `foot`.
#[derive(Clone, Copy, Debug)]
pub struct LedgeSpec {
    pub lip: (f32, f32, f32),
    pub foot: (f32, f32, f32),
    pub hw: f32,
    pub unlock_id: u8,
}

const fn path(kind: TrailKind, hw: f32, role: PathRole, verge: Verge, nodes: &'static [(f32, f32, f32)]) -> PathSpec {
    PathSpec { kind, hw, role, verge, unlock_id: 0, nodes }
}

use PathRole::*;
use Verge::*;

/// The climb to the upper spring: two runs of dry-stone steps (#40) with a landing between them. The second run stops
/// cleanly on the dry summit rim just outside the spring's shoreline so no stone step or rail ever clips the water.
pub const STAIRS: [[(f32, f32, f32); 2]; 2] = [
    [(-1.5, -38.8, 5.2), (-6.95, -43.37, 10.2)],
    [(-7.81, -46.02, 10.2), (-3.43, -51.62, 15.2)],
];
/// So many flights make up each run.
pub const FLIGHTS: usize = 3;

pub const PATHS: &[PathSpec] = &[
    // ---------------------------------------------------------------------
    // North stairs: sanctuary -> water-curtain gate -> upper spring
    // ---------------------------------------------------------------------
    path(NorthFinale, 1.9, Main, Bare, &[(0.0, -12.2, 0.34), (1.5, -18.0, 1.55), (-1.4, -24.0, 3.0), (0.0, -30.0, 4.5)]),
    path(NorthFinale, 2.3, Main, Bare, &[(0.0, -30.0, 4.5), (0.0, -40.0, 5.2)]),
    path(NorthFinale, FLIGHT_FREE, Main, Bare, &STAIRS[0]),
    path(NorthFinale, 2.35, Main, Bare, &[STAIRS[0][1], (-8.72, -44.86, 10.2), STAIRS[1][0]]),
    path(NorthFinale, FLIGHT_FREE, Main, Bare, &STAIRS[1]),
    path(NorthFinale, 1.9, Main, Bare, &[STAIRS[1][1], (-0.6, -55.2, 15.2)]),
    // Narrow side ledge past the waterfall to the hidden cleft (#15)
    path(NorthFinale, 1.4, Nook, Bare, &[(1.0, -38.2, 5.2), (6.2, -41.6, 5.6), (10.6, -46.4, 6.6), (13.5, -51.5, 7.4)]),

    // ---------------------------------------------------------------------
    // East approach: round the giant rock screen to the mountain foot
    // ---------------------------------------------------------------------
    path(MainPath, 1.75, Main, Wild, &[(7.8, 4.6, 0.25), (12.8, 6.6, 0.26), (17.0, 9.6, 0.30), (21.8, 8.2, 0.36), (25.6, 3.8, 0.45), (30.0, 1.2, 0.50), (34.0, 0.0, 0.55)]),
    path(MainPath, 1.45, Loop, Wild, &[(12.8, 6.6, 0.26), (15.0, 1.4, 0.30), (20.4, 0.2, 0.36), (25.6, 3.8, 0.45)]),

    // ---------------------------------------------------------------------
    // West approach: hub -> rock screen -> raft dock, with a reed-side loop
    // ---------------------------------------------------------------------
    path(WestCreekBank, 1.75, Main, Wild, &[(-7.8, 4.8, 0.25), (-13.0, 7.2, 0.24), (-17.4, 12.4, 0.20), (-24.4, 13.6, 0.16), (-29.0, 9.6, 0.14), (-35.6, 11.0, 0.08), (-41.4, 15.4, -0.05), (-45.6, 16.8, -0.30)]),
    path(WestCreekBank, 1.45, Loop, Wild, &[(-17.4, 12.4, 0.20), (-19.6, 19.4, 0.22), (-26.8, 22.4, 0.20), (-34.2, 21.0, 0.10), (-41.4, 15.4, -0.05)]),

    // Stepping-stone ford from the Mid-Creek Transfer Reef to the South Reed Island (#2)
    path(WestCreekBank, 1.5, Main, Wild, &[(-64.6, 25.6, -0.18), (-63.2, 32.0, 0.35), (-65.8, 38.2, 0.45), (-65.4, 43.6, 0.60), (-69.4, 44.8, 0.65)]),

    // ---------------------------------------------------------------------
    // West canyon: creek landing -> wheel basin fork -> root citadel spiral
    // ---------------------------------------------------------------------
    path(WestCreekBank, 1.75, Main, Wild, &[(-90.6, 28.4, -0.30), (-97.8, 32.0, 0.70), (-104.6, 29.0, 1.20), (-108.6, 22.6, 1.55), (-115.4, 25.8, 2.20), (-122.0, 23.0, 2.90), (-128.2, 27.4, 3.60), (-135.0, 24.8, 4.30), (-138.8, 18.4, 4.90), (-146.0, 16.0, 5.40), (-151.4, 20.8, 5.70), (-156.4, 19.8, 5.90)]),
    path(WestCreekBank, 1.45, Loop, Wild, &[(-104.6, 29.0, 1.20), (-106.8, 36.6, 1.70), (-114.8, 39.4, 2.40), (-122.8, 36.0, 3.10), (-128.2, 27.4, 3.60)]),
    path(WestCreekBank, 1.6, Main, Wild, &[(-108.6, 22.6, 1.55), (-113.8, 19.2, 1.70), (-118.0, 13.4, 1.55)]),
    path(WestCreekBank, 1.45, Nook, Wild, &[(-135.0, 24.8, 4.30), (-137.6, 32.2, 4.60), (-144.2, 34.8, 4.90)]),
    // Spiral up the ancient roots to the hanging bridge
    path(WestCreekBank, 1.75, Main, Wild, &[(-156.4, 19.8, 5.90), (-161.4, 14.2, 6.80), (-157.8, 7.4, 7.80), (-150.6, 6.2, 8.60), (-149.2, 0.6, 9.30), (-152.4, -5.4, 9.95), (-148.0, -10.6, 10.45)]),
    path(WestCreekBank, 1.45, Loop, Wild, &[(-138.8, 18.4, 4.90), (-139.4, 11.4, 5.20), (-143.2, 8.8, 5.40)]),

    // ---------------------------------------------------------------------
    // West ridge: bridge -> beetle ridge -> boulder head -> source shrine
    // ---------------------------------------------------------------------
    path(WestBoulderChute, 1.75, Main, Wild, &[(-120.2, -21.6, 10.60), (-116.8, -26.0, 11.10), (-120.4, -32.6, 11.80), (-128.0, -32.8, 12.60), (-133.6, -28.4, 13.10), (-140.2, -31.8, 13.90), (-146.6, -38.0, 15.00), (-150.8, -45.0, 15.80), (-158.0, -47.4, 16.60), (-166.4, -45.4, 17.40)]),
    path(WestBoulderChute, 1.45, Loop, Wild, &[(-128.0, -32.8, 12.60), (-130.8, -40.4, 13.40), (-138.6, -43.8, 14.30), (-146.6, -38.0, 15.00)]),
    path(WestCreekBank, 1.75, Main, Wild, &[(-166.4, -45.4, 17.40), (-173.2, -48.8, 17.20), (-180.4, -45.0, 16.80), (-185.0, -39.0, 16.50), (-192.4, -36.0, 15.95), (-199.8, -38.0, 15.50), (-200.8, -44.2, 15.20), (-207.4, -45.6, 14.80), (-214.0, -42.0, 14.50)]),
    path(WestCreekBank, 1.45, Loop, Wild, &[(-180.4, -45.0, 16.80), (-182.4, -53.2, 16.50), (-190.4, -56.0, 16.00), (-198.4, -52.0, 15.50), (-200.8, -44.2, 15.20)]),

    // Boulder chute (#3): one long trough under the hanging bridge down to the bramble court
    path(WestBoulderChute, 2.1, Main, Bare, &[(-166.4, -45.4, 17.40), (-150.4, -30.6, 11.60), (-136.0, -17.2, 6.50), (-127.0, -12.4, 4.70)]),
    path(WestCreekBank, 1.6, Main, Wild, &[(-117.4, -9.2, 1.90), (-119.2, -3.4, 1.70), (-118.6, 1.4, 1.60)]),
    // Way home behind the bramble
    PathSpec { kind: MainPath, hw: 1.6, role: Shortcut, verge: Wild, unlock_id: UNLOCK_BRAMBLE, nodes: &[(-117.4, -9.2, 1.90), (-108.8, -9.2, 1.90), (-103.0, -4.6, 1.85), (-95.8, -4.4, 1.80), (-91.0, -10.2, 1.80), (-83.0, -11.0, 1.80), (-77.4, -5.4, 1.80), (-69.4, -4.6, 1.85), (-64.6, -10.8, 1.95), (-56.6, -12.0, 2.10), (-50.4, -7.0, 2.30), (-45.0, -1.4, 2.50), (-37.6, -0.8, 2.75), (-32.6, -4.6, 2.95)] },
    PathSpec { kind: MainPath, hw: 1.45, role: Loop, verge: Wild, unlock_id: UNLOCK_BRAMBLE, nodes: &[(-91.0, -10.2, 1.80), (-89.4, -17.8, 2.10), (-81.6, -20.4, 2.40), (-73.8, -18.2, 2.40), (-64.6, -10.8, 1.95)] },

    // ---------------------------------------------------------------------
    // Northwest meadow: rock screen -> beetle court -> three chase loops -> stone bowl
    // ---------------------------------------------------------------------
    path(NwSilvergrass, 1.75, Main, Ruins, &[(-6.0, -10.4, 0.40), (-10.6, -15.4, 0.80), (-17.4, -16.4, 1.10), (-20.6, -22.4, 1.50), (-27.2, -23.6, 1.90), (-33.0, -27.6, 2.35), (-36.6, -36.2, 2.90)]),
    path(NwSilvergrass, 1.45, Loop, Wild, &[(-10.6, -15.4, 0.80), (-12.0, -22.6, 1.30), (-20.6, -22.4, 1.50)]),
    path(NwSilvergrass, 1.75, Main, Ruins, &[(-36.6, -36.2, 2.90), (-43.8, -37.0, 3.00), (-47.4, -30.8, 2.95), (-54.8, -30.4, 3.20), (-59.8, -36.6, 3.80), (-53.2, -42.8, 4.40), (-59.6, -49.0, 5.00), (-53.6, -55.8, 5.40)]),
    path(NwSilvergrass, 1.45, Loop, Wild, &[(-27.2, -23.6, 1.90), (-33.4, -18.2, 1.60), (-41.0, -19.4, 1.80), (-47.8, -23.6, 2.40), (-47.4, -30.8, 2.95)]),
    // Behind the cracked wall: the quick way from the beetle court
    PathSpec { kind: NwSilvergrass, hw: 1.5, role: Shortcut, verge: Wild, unlock_id: UNLOCK_CRACKED_WALL, nodes: &[(-36.6, -36.2, 2.90), (-39.6, -44.6, 3.90), (-44.2, -51.4, 4.70), (-53.6, -55.8, 5.40)] },
    // Chase loop A (two rings around one cross lane)
    path(NwSilvergrass, 1.75, Main, Ruins, &[(-53.6, -55.8, 5.40), (-60.6, -57.0, 5.70), (-66.4, -52.2, 5.50), (-74.0, -53.6, 5.70), (-77.6, -60.2, 6.20)]),
    path(NwSilvergrass, 1.6, Loop, Wild, &[(-53.6, -55.8, 5.40), (-56.4, -63.6, 6.10), (-63.8, -65.6, 6.40), (-71.6, -65.2, 6.50), (-77.6, -60.2, 6.20)]),
    path(NwSilvergrass, 1.45, Loop, Wild, &[(-60.6, -57.0, 5.70), (-63.8, -65.6, 6.40)]),
    // Chase loop B
    path(NwSilvergrass, 1.75, Main, Ruins, &[(-77.6, -60.2, 6.20), (-80.6, -67.2, 6.80), (-76.4, -73.4, 7.20), (-83.2, -78.0, 7.90), (-90.8, -81.6, 8.60)]),
    path(NwSilvergrass, 1.6, Loop, Wild, &[(-80.6, -67.2, 6.80), (-88.4, -65.8, 7.20), (-90.8, -73.2, 7.80), (-83.2, -78.0, 7.90)]),
    // East nook over the lower meadow
    path(NwSilvergrass, 1.45, Nook, Wild, &[(-76.4, -73.4, 7.20), (-68.6, -74.4, 7.15), (-61.2, -73.0, 7.10)]),
    // Chase loop C
    path(NwSilvergrass, 1.75, Main, Ruins, &[(-90.8, -81.6, 8.60), (-86.0, -87.8, 9.40), (-87.6, -95.6, 10.0), (-95.0, -98.8, 10.6), (-101.6, -104.2, 11.3), (-97.6, -110.8, 11.9), (-104.0, -116.2, 12.5), (-111.2, -114.2, 12.7), (-114.8, -121.4, 13.7), (-117.0, -129.6, 14.6)]),
    path(NwSilvergrass, 1.6, Loop, Wild, &[(-90.8, -81.6, 8.60), (-97.8, -86.0, 9.50), (-100.8, -93.0, 10.2), (-95.0, -98.8, 10.6)]),
    path(NwSilvergrass, 1.45, Nook, Wild, &[(-111.2, -114.2, 12.7), (-113.4, -106.8, 12.6), (-109.0, -101.6, 12.5)]),
    // Upper lane back over the middle meadow, ends in a drop
    path(NwSilvergrass, 1.45, Loop, Wild, &[(-86.0, -87.8, 9.40), (-78.4, -89.0, 9.90), (-71.6, -86.2, 10.0)]),

    // ---------------------------------------------------------------------
    // Northwest heights: bowl -> weathered steps -> basin (#8) / pentatonic hill (#9)
    // ---------------------------------------------------------------------
    path(NwSilvergrass, 1.75, Main, Ruins, &[(-121.8, -149.4, 14.2), (-126.4, -156.4, 15.2), (-121.4, -162.8, 16.0), (-113.4, -163.6, 16.9), (-108.8, -169.8, 18.1), (-113.6, -176.2, 19.3), (-121.6, -177.8, 20.2), (-125.0, -184.8, 21.0), (-119.8, -190.8, 21.5), (-114.0, -196.0, 21.8)]),
    path(NwSilvergrass, 1.5, Loop, Wild, &[(-125.0, -184.8, 21.0), (-128.0, -192.4, 21.6), (-124.0, -199.8, 21.9), (-119.6, -205.4, 22.0), (-112.4, -208.4, 22.0)]),
    path(NwSilvergrass, 1.6, Main, Ruins, &[(-112.4, -208.4, 22.0), (-105.4, -211.4, 22.2), (-98.0, -208.0, 22.3)]),
    path(NwSilvergrass, 1.6, Main, Ruins, &[(-98.0, -208.0, 22.3), (-93.4, -201.4, 22.4), (-91.8, -194.4, 22.4), (-97.6, -192.8, 22.3), (-103.5, -195.0, 22.1)]),
    path(NwSilvergrass, 1.45, Loop, Wild, &[(-91.8, -194.4, 22.4), (-88.8, -186.8, 21.9), (-95.0, -181.4, 21.6), (-100.6, -178.6, 21.5)]),
    // Basin court up to the lantern arch
    path(NwSilvergrass, 1.5, Loop, Ruins, &[(-114.0, -196.0, 21.8), (-111.0, -202.6, 21.9), (-112.4, -208.4, 22.0)]),
];

pub const ROOMS: &[RoomSpec] = &[
    // Sanctuary: a ring path round the pool and the south waking glade
    RoomSpec { kind: HubPlaza, x: 0.0, z: -4.5, y: 0.28, r: 8.6 },
    RoomSpec { kind: HubPlaza, x: -3.0, z: 4.6, y: 0.25, r: 5.4 },
    RoomSpec { kind: HubPlaza, x: 3.0, z: 4.6, y: 0.25, r: 5.4 },
    // North upper spring summit terrace: smooth dry mossy rim framing the r=4.55m spring pool cleanly
    RoomSpec { kind: NorthFinale, x: 0.0, z: -56.0, y: 15.28, r: 5.8 },
    // Reed island (#2)
    RoomSpec { kind: WestCreekBank, x: -70.6, z: 45.0, y: 0.65, r: 3.6 },
    // Hollow-trunk landing, boulder head, bramble court (#3) and source shrine
    RoomSpec { kind: WestCreekBank, x: -156.4, z: 19.8, y: 5.9, r: 2.8 },
    RoomSpec { kind: WestBoulderChute, x: -166.4, z: -45.4, y: 17.4, r: 3.2 },
    RoomSpec { kind: WestCreekBank, x: -117.4, z: -9.2, y: 1.9, r: 3.2 },
    RoomSpec { kind: WestCreekBank, x: -214.0, z: -42.0, y: 14.5, r: 3.6 },
    // Beetle court, stone bowl (#6), basin court (#8), lantern arch, pentatonic hill (#9), bud terrace
    RoomSpec { kind: NwSilvergrass, x: -36.6, z: -36.2, y: 2.9, r: 3.7 },
    RoomSpec { kind: NwBowlArena, x: BOWL_CENTER.0, z: BOWL_CENTER.1, y: 13.1, r: BOWL_RADIUS },
    RoomSpec { kind: NwSilvergrass, x: -114.0, z: -196.0, y: 21.8, r: 3.4 },
    RoomSpec { kind: NwSilvergrass, x: -112.4, z: -208.6, y: 22.0, r: 3.0 },
    RoomSpec { kind: NwSilvergrass, x: -98.0, z: -208.0, y: 22.3, r: 6.0 },
    RoomSpec { kind: NwSilvergrass, x: -91.8, z: -194.4, y: 22.4, r: 2.6 },
    // Lookouts at the end of each nook
    RoomSpec { kind: WestCreekBank, x: LOOKOUTS[0].0, z: LOOKOUTS[0].1, y: 4.9, r: 2.3 },
    RoomSpec { kind: NwSilvergrass, x: LOOKOUTS[1].0, z: LOOKOUTS[1].1, y: 7.1, r: 2.3 },
    RoomSpec { kind: NwSilvergrass, x: LOOKOUTS[2].0, z: LOOKOUTS[2].1, y: 12.5, r: 2.3 },
];

pub const LEDGES: &[LedgeSpec] = &[
    // Boulder chute drops into the bramble court
    LedgeSpec { lip: (-127.0, -12.4, 4.70), foot: (-121.6, -10.6, 1.90), hw: 2.1, unlock_id: 0 },
    // Root spiral drops back beside the citadel gate
    LedgeSpec { lip: (-150.6, 6.2, 8.60), foot: (-145.2, 7.8, 5.45), hw: 1.45, unlock_id: 0 },
    // Way home drops onto the west approach
    LedgeSpec { lip: (-32.6, -4.6, 2.95), foot: (-30.6, 1.0, 0.20), hw: 1.6, unlock_id: UNLOCK_BRAMBLE },
    // Upper meadow lane drops onto the east nook
    LedgeSpec { lip: (-71.6, -86.2, 10.0), foot: (-69.4, -80.6, 7.30), hw: 1.45, unlock_id: 0 },
    // Pentatonic hill drops back to the weathered steps
    LedgeSpec { lip: (-100.6, -178.6, 21.5), foot: (-104.8, -174.6, 18.6), hw: 1.45, unlock_id: 0 },
];

/// Short level run-outs that join a ledge foot to the lane below it.
pub const LEDGE_LINKS: &[PathSpec] = &[
    path(WestCreekBank, 1.45, Loop, Bare, &[(-145.2, 7.8, 5.45), (-143.2, 8.8, 5.40)]),
    PathSpec { kind: MainPath, hw: 1.6, role: Shortcut, verge: Bare, unlock_id: UNLOCK_BRAMBLE, nodes: &[(-30.6, 1.0, 0.20), (-29.0, 9.6, 0.14)] },
    path(NwSilvergrass, 1.45, Loop, Bare, &[(-69.4, -80.6, 7.30), (-68.6, -74.4, 7.15)]),
    path(NwSilvergrass, 1.45, Loop, Bare, &[(-104.8, -174.6, 18.6), (-108.8, -169.8, 18.1)]),
];

pub const BOWL_CENTER: (f32, f32) = (-124.0, -140.0);
pub const BOWL_RADIUS: f32 = 11.6;

/// Where feet have worn a trail through the wide floor of the bowl: in from the south, out to the north.
pub const BOWL_TRAIL: [(f32, f32); 5] = [(-117.0, -129.6), (-120.6, -134.6), (-125.2, -139.0), (-125.0, -144.6), (-121.8, -149.4)];

/// The boulder's line (#3): lever -> trough -> ledge -> bramble court -> alcove behind the bramble.
pub const BOULDER_RUN: [(f32, f32); 8] = [
    (-163.3, -42.5),
    (-150.4, -30.6),
    (-136.0, -17.2),
    (-127.0, -12.4),
    (-121.6, -10.6),
    (-117.4, -9.2),
    (-113.6, -9.3),
    (-111.3, -12.8),
];
/// Point of `BOULDER_RUN` at which the bramble stands.
pub const BOULDER_RUN_BRAMBLE: usize = 6;

/// Tall crags in the islands between lanes, as `(x, z, radius, height)`: they hide where a fork leads
/// until Hero has walked round them.
pub const ROCK_SCREENS: &[(f32, f32, f32, f32)] = &[
    (19.3, 4.6, 2.2, 2.7),
    (-15.4, -19.6, 1.6, 2.4),
    (-29.8, 16.4, 2.2, 2.5),
    (-51.2, -36.8, 2.3, 2.6),
    (-69.6, -59.4, 2.2, 2.5),
    (-93.4, -89.6, 2.2, 2.6),
    (-115.6, 32.2, 2.3, 2.7),
    (-117.4, -170.2, 2.2, 2.6),
];

/// Dead ends that reward the detour: arriving there clears a wide patch of map mist.
pub const LOOKOUTS: [(f32, f32); 3] = [(-144.2, 34.8), (-61.2, -73.0), (-109.0, -101.6)];

/// Where the wisp (#7) gives itself up after the third tag.
pub const CHASE_PERCH: (f32, f32) = (-97.6, -110.8);
/// Bend of each chase loop at which the wisp starts.
pub const CHASE_START: usize = 1;

/// Lane loops the hide-and-seek wisp (#7) runs around, one per tag. Neighbouring bends share a lane.
pub const CHASE_LOOPS: [&[(f32, f32)]; 3] = [
    &[(-60.6, -57.0), (-66.4, -52.2), (-74.0, -53.6), (-77.6, -60.2), (-71.6, -65.2), (-63.8, -65.6)],
    &[(-80.6, -67.2), (-88.4, -65.8), (-90.8, -73.2), (-83.2, -78.0), (-76.4, -73.4)],
    &[(-90.8, -81.6), (-97.8, -86.0), (-100.8, -93.0), (-95.0, -98.8), (-87.6, -95.6), (-86.0, -87.8)],
];

/// Hiding place at the start of each chase loop, then the perch.
pub const fn chase_waypoints() -> [(f32, f32); 4] {
    [CHASE_LOOPS[0][CHASE_START], CHASE_LOOPS[1][CHASE_START], CHASE_LOOPS[2][CHASE_START], CHASE_PERCH]
}
