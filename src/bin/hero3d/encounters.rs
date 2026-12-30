//! Chapter 1 ("水灵之谷") Interactive World Simulation:
//! - Central Water Spirit Mother & 15 Water Elemental Sprites (12 mainline + 3 gold-crown hidden): a touch collects
//!   a droplet, it swims home to her pool by itself, and she wakes wherever Hero is (>= 12 collected AND >= 3 from
//!   each of East, West, and NW wings -> Form::Water!)
//! - 15 Completely Distinct Pure-Nature Gameplay Archetypes (zero wasted props, zero killable monsters):
//!   #1 Hub Shore Burr-Bud (shake + water-droplet bubble -> push into Sanctuary Pool -> bloom!)
//!   #2 West Dual Alternating Vine-Raft Relay -> South Reed Island
//!   #3 West Lever Log holds a boulder -> pull it: the boulder runs a 60m chute -> smashes the Bramble Barrier (#36)
//!   #4 West Dual-Gate Waterwheel (clear axle debris + open sluice) -> Raises Floating Moss Dock (#49)
//!   #5★ West 24s Timed Dash through 8 Floating Dewdrop Rings (#52)
//!   #6 NW Sunken Bowl Billiard Shell (#31) -> Double Echo Chimes -> Shatters Cracked Stone Cage (#37)
//!   #7 NW Winding Silvergrass Hide-and-Seek: a wisp that peeks, giggles, bolts along the lanes (3 tags)
//!   #8 NW North Aqueduct Sluice Plug (#51) -> Fills Dry Dew Basin + Red Mushroom lobs Burr-Bud (#33)
//!   #9 NW Hilltop 5-Tone Pentatonic Mossy Chime Pads (#56): hear a 3-note, then a 4-note tune and play it back
//!   #10 East Pure Platforming Obstacle Course (Red Mushrooms + Fragile Mossy Cliff Pillars #45)
//!   #11 East Triple Airy Spore-Bouncer (#32) Mid-Air Chasm Relay
//!   #12★ East Under-Bridge Hidden Alcove beneath Layer 12 Saddle Timber Bridge (#44)
//!   #13 East Glaze-Ice Downhill Slalom through 6 Pine-Branch Icicle Gates (#47) + Frost Mushroom (#34)
//!   #14 East High-Altitude Periodic Snow-Gust (5s calm / 3s gust) Shelter Sprint behind #38 Pines & #46 Walls
//!   #15★ North Side Waterfall Upstream Counter-Current Dive (requires Form::Water!)
//! - Full WPE persistence (`write_to_save` / `restore_from_save`).
use super::{
    boulder::{lever_posts, BoulderPhase, ChuteBoulder, BOULDER_FLAT, BOULDER_RADIUS, LEVER_HEIGHT},
    critters::{self, BudMood, SHELL_RADIUS, SHELL_TOP},
    flat,
    garden::{rgb, tint},
    physics::Environment,
    pool::{self, hop, swim, swim_height, turn_between, HOP_HEIGHT, HOP_SECS, MOTHER_RISE_SECS, POOL_HOP_SECS},
    save::Save,
    scene::{
        scene, smooth, terrain, CREEK_WATER_LEVEL, CURB_HALF_WIDTH, CURB_RADIUS, SANCTUARY_POOL, WATER_LEVEL,
    },
    sim::{Form, Hero, SCALE},
    sound::Sfx,
    story::LAYOUT,
    tread::Body,
    world_spec::{
        valley_paths::{BOWL_CENTER, BOWL_RADIUS, UNLOCK_BRAMBLE, UNLOCK_CRACKED_WALL},
        world_spec, BeetleKind, SpriteCondition, SpriteWing, EAST_WIND_START_Y, SPRITE_GOAL, SPRITE_TOTAL, WING_MIN_GOAL,
    },
    wisp::Wisp,
    works::{self, Works, PILLAR_RADIUS},
    wpe::{self, DynamicClass, ElasticPadState, Mover, WpeBody, WpeMaterialId, MUSHROOM_BASE_SCALE_Y, MUSHROOM_LOCAL_CAP_Y},
};
use raylib_sys::{Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

/// Mossy Shell-Beetle chase, airborne-stun, and direct trail carry-back tuning.
pub const BEETLE_AGGRO_RANGE: f32 = 8.5;
const BEETLE_AGGRO_DY: f32 = 2.4;
const BEETLE_ESCAPE_RANGE: f32 = 13.5;
const BEETLE_LEASH: f32 = 18.0;
const BEETLE_CHASE_SPEED: f32 = 3.6;
const BEETLE_RETURN_SPEED: f32 = 3.2;
const BEETLE_CARRY_SPEED_MIN: f32 = 7.5;
const BEETLE_CARRY_SPEED_MAX: f32 = 13.5;
const BEETLE_CARRY_TARGET_SECS: f32 = 1.85;
const BEETLE_CARRY_MAX_SECS: f32 = 3.5;
pub const BEETLE_STUN_SECS: f32 = 4.5;
const BEETLE_SLIDE_REST_STUN: f32 = BEETLE_STUN_SECS;
const BEETLE_GRAB_GRACE: f32 = 2.0;
/// Fixed countdown durations (seconds) for West 8-Ring Dewdrop Dash (#5★) and East 6-Gate Ice Slalom (#13).
pub const WEST_RINGS_DURATION: f32 = 20.0;
pub const EAST_SLALOM_DURATION: f32 = 26.0;
/// Seconds for a timed-trial reward droplet (#5★, #13) to spring up into view after completion.
const REWARD_REVEAL_SECS: f32 = 0.45;
/// A shell passing this close sets a chime ringing.
const CHIME_REACH: f32 = 2.0;
const CHIME_POST: f32 = 0.40;
/// The second chime has to answer the first within this many seconds (generous 45s resonance window!).
pub const CHIME_WINDOW: f32 = 45.0;
const CAGE_RADIUS: f32 = 1.45;

const NW_MUSIC_ROUND0: [u8; 3] = [0, 2, 4];
const NW_MUSIC_ROUND1: [u8; 4] = [1, 3, 2, 4];
/// Seconds before the first note of a tune, between two notes, and before the tune repeats.
const TUNE_LEAD_IN: f32 = 0.35;
const TUNE_NOTE_GAP: f32 = 0.62;
const TUNE_REST: f32 = 1.6;
/// Pause that separates the tune from Hero's own last note.
const TUNE_BREAK: f32 = 0.9;

/// How far the lever log leans while it holds the boulder, and how it leans once pulled.
const LEVER_TILT: f32 = 0.24;

/// How far sprite #9 waits below the ground until its tune is played.
pub const MUSIC_SPRITE_DEPTH: f32 = 0.85;
/// Seconds a collected droplet takes to come home; for the last part of the way it rises from the pool.
const HOMEWARD: f32 = 1.2;
const RISES: f32 = 0.6;
/// By then its head breaks the surface.
const EMERGES: f32 = 0.76;
/// Seconds in which its seat lights up once it is home.
const SEAT_LIGHTS: f32 = 0.5;
/// The Water Spirit Mother wakes this long after the last droplet she needed was collected, in seconds. By then its
/// light has reached the counter.
const MOTHER_STIRS: f32 = 1.2;

/// A short burst of particles, drawn by `vfx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstKind {
    Splinters,
    Rubble,
    Droplets,
    Dust,
    /// Golden sound rings of a chime.
    Chime,
}

#[derive(Clone, Copy, Debug)]
pub struct Burst {
    pub kind: BurstKind,
    pub pos: [f32; 3],
    pub age: f32,
}

impl Burst {
    pub const SECS: f32 = 1.1;
}

/// The tagged wisp darting off to its next hiding place, drawn by `vfx` as a streak of water.
#[derive(Clone, Copy, Debug)]
pub struct Streak {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub age: f32,
}

impl Streak {
    pub const SECS: f32 = 1.2;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum CarriedProp {
    None,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct WaterSpriteState {
    pub id: u8,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    /// Counts its hops.
    pub hop_phase: f32,
    /// How much taller it is just now than at rest.
    pub tall: f32,
    /// Collected. From then on it lives in the sanctuary pool.
    pub rescued: bool,
    /// How far it has come home since: in the last part of the way, up to `1`, it rises from the pool.
    pub home: f32,
    /// How brightly its seat glows, once it is home.
    pub seat: f32,
    /// Where it last came down on the water, `(x, z)`, and how far it was out of it by then, `0..1`.
    pub landed: [f32; 3],
    pub bonus_crown: bool,
    pub condition: SpriteCondition,
    pub wing: SpriteWing,
}

impl WaterSpriteState {
    /// How far it has come up out of the pool, `0..1`.
    pub fn up(&self) -> f32 {
        smooth(RISES, 1.0, self.home)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ShroomState {
    pub x: f32,
    pub base_y: f32,
    pub z: f32,
    pub frost: bool,
    pub launch_vy: f32,
    pub pad: ElasticPadState,
    pub ring_age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SporeMode {
    Idle,
    Chasing,
    Lifting,
    Returning,
}

#[derive(Clone, Copy, Debug)]
pub struct SporeState {
    pub home_x: f32,
    pub home_y: f32,
    pub home_z: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub bob_amp: f32,
    pub phase: f32,
    pub mode: SporeMode,
    pub mode_timer: f32,
    pub lift_start: [f32; 3],
    pub lift_drop: [f32; 3],
    /// Seconds since Hero last bounced on or got tossed by it.
    pub stepped_on: f32,
    pub cooldown: f32,
}

impl SporeState {
    pub fn pos(&self, t: f32) -> (f32, f32, f32) {
        let bob = match self.mode {
            SporeMode::Lifting => (t * 14.0).sin() * 0.08,
            SporeMode::Chasing => (t * 4.2 + self.phase).sin() * (self.bob_amp * 0.55),
            _ => (t * 2.1 + self.phase).sin() * self.bob_amp,
        };
        (self.x, self.y + bob, self.z)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragilePhase {
    Intact,
    Cracked,
}

#[derive(Clone, Copy, Debug)]
pub struct FragilePillarState {
    pub x: f32,
    pub top_y: f32,
    pub z: f32,
    pub phase: FragilePhase,
    /// Number of jump-stomps landed on top (`0..=3`; cracks open on the 3rd jump!).
    pub hits: u8,
    /// Visual impact shake timer (`0..1`).
    pub shake: f32,
    /// `0..1` smooth collapse into the ground once cracked open.
    pub sink: f32,
    /// Brief debounce between counted bounces so one landing never double-counts.
    pub hit_cd: f32,
    /// Whether Hero was standing on top on the previous tick (detects fresh jump landings).
    pub hero_on_top: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeetleMode {
    Patrol,
    Chase,
    Returning,
    ShellIdle,
    ShellSliding,
    Carrying,
}

#[derive(Clone, Copy, Debug)]
pub struct BeetleState {
    pub home_x: f32,
    pub home_z: f32,
    pub patrol_dx: f32,
    pub patrol_dz: f32,
    pub arena_id: u8,
    pub kind: BeetleKind,
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub yaw: f32,
    pub phase: f32,
    pub mode: BeetleMode,
    pub cooldown: f32,
    /// How far it is into the round of its steps, `0..1`, and how far one step takes it: ahead, and round.
    pub stride: f32,
    pub reach: [f32; 2],
    /// How far head and legs are drawn into the shell, `0..1`.
    pub tucked: f32,
    /// Seconds its shell has lain still.
    pub still: f32,
    /// Seconds remaining belly-up in `ShellIdle` before flipping upright and resuming chase.
    pub stun_timer: f32,
    /// Belly-up roll progress: `0.0` = upright, `1.0` = flipped upside-down (`肚子朝上`).
    pub flip: f32,
    /// Elapsed seconds while carrying Hero off in `Carrying`.
    pub carry_timer: f32,
    /// Direction the beetle scurries while visibly carrying Hero away.
    pub carry_dir: [f32; 2],
    /// FrostCharger charge telegraph progress (`0..=0.45s` tremble before high-speed snow rush).
    pub charge_timer: f32,
    /// Seconds since Hero bounced off a `FungusBack` beetle's dorsal bounce mushroom.
    pub bounce_age: f32,
    /// Active Shell Bowling combo depth (for rising pentatonic chime & bonus mote fountains).
    pub bowling_combo: u8,
    /// How fast it still starts back from a beetle it has bumped into.
    pub recoil: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PineconeMode {
    Rolling,
    Stunned,
    Burrowing,
    Hidden,
    Emerging,
}

#[derive(Clone, Copy, Debug)]
pub struct PineconeState {
    pub start: (f32, f32, f32),
    pub end: (f32, f32, f32),
    pub speed: f32,
    pub u: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub roll_angle: f32,
    pub yaw: f32,
    pub mode: PineconeMode,
    pub timer: f32,
    pub scale: f32,
    pub cooldown: f32,
    pub dust_cd: f32,
    pub rewarded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToadPhase {
    Calm,
    Inhale,
    Blow,
    Squashed,
}

#[derive(Clone, Copy, Debug)]
pub struct WindToadState {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub frost: bool,
    pub phase: ToadPhase,
    pub timer: f32,
    /// `0..1` cheek & body inflation during Inhale/Blow.
    pub puff: f32,
    /// `0..1` vertical squash after Hero stomps it.
    pub squash: f32,
    /// Remaining seconds of active rising Wind Updraft Column above the squashed toad!
    pub updraft_timer: f32,
    pub cooldown: f32,
    pub rewarded: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct EastSmashPileState {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub icy: bool,
    pub smashed: bool,
    /// `0..1` smooth collapse into ground once smashed (never pops out in plain sight).
    pub sink: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EastStoneGateState {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub dir_x: f32,
    pub dir_z: f32,
    pub icy: bool,
    pub smashed: bool,
    /// `0..1` smooth collapse of the inner cracked stone door into the ground once smashed.
    pub sink: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct RaftState {
    pub x: f32,
    pub z: f32,
    pub start: (f32, f32),
    pub end: (f32, f32),
    /// `0.0` = docked at `start`, `1.0` = docked at `end`.
    pub u: f32,
    /// `+1.0` gliding `start -> end`, `-1.0` gliding `end -> start`.
    pub dir: f32,
    /// Remaining dock wait seconds at either pier.
    pub pause: f32,
    /// Whether Hero was already riding on the previous tick (so arriving keeps full dock disembark pause).
    pub had_rider: bool,
}

#[derive(Default)]
pub struct EncounterEvents {
    pub sprite_rescued: Option<(usize, [f32; 3])>,
    pub water_mother_just_awakened: bool,
    pub water_gate_blocked: bool,
    pub bud_just_bloomed: Option<(usize, [f32; 3])>,
    /// The boulder is about to burst into the bramble court.
    pub west_boulder_nearing: bool,
    pub west_bramble_just_smashed: bool,
    pub west_waterwheel_just_activated: bool,
    pub west_rings_just_completed: bool,
    pub nw_wall_just_smashed: bool,
    pub nw_cage_just_smashed: bool,
    /// The water has come down to the stone bowl and begins to rise in it.
    pub nw_basin_fills: bool,
    pub nw_basin_just_filled: bool,
    pub nw_music_just_solved: bool,
    pub east_slalom_just_completed: bool,
    pub shortcut_unlocked: bool,
    /// Bonus mote fountains awarded by combat bowling chains, smashing rock/ice piles, pinecones & wind toads.
    pub bonus_motes: Vec<(u32, [f32; 3])>,
}

/// Pure body-language posture offsets for Water Spirit Mother during awakening & wordless dialogue.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotherAnim {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub lift: f32,
    pub stretch: f32,
    pub joy: f32,
}

#[allow(dead_code)]
pub struct Encounters {
    pub carried: CarriedProp,
    pub water_mother_awakened: bool,
    /// Hero has returned to the Sanctuary Pool rim, resonated with Mother, and received Form::Water.
    pub water_blessing_received: bool,
    /// Hero is standing close enough to the Sanctuary Pool rim to trigger the Water Mother blessing ritual.
    pub near_mother_blessing: bool,
    /// `0..=1` progress of the close-up `WaterMotherTeaches` pouring & morph phase.
    pub ritual_progress: f32,
    /// Pure body-language animation offsets for Mother (look left/right, joyful hops, talking nods).
    pub mother_anim: MotherAnim,
    pub water_mother_glow: f32,
    /// How far she has risen since she woke, `0..1`.
    pub water_mother_rise: f32,
    /// How far her ring of pearls has turned.
    pub water_mother_spin: f32,
    /// Seconds since enough droplets are home for her to wake
    mother_stirs: f32,
    pub sprites: [WaterSpriteState; SPRITE_TOTAL],
    pub shrooms: Vec<ShroomState>,
    pub spores: Vec<SporeState>,
    pub beetles: Vec<BeetleState>,
    pub pinecones: Vec<PineconeState>,
    pub wind_toads: Vec<WindToadState>,
    pub east_smash_piles: Vec<EastSmashPileState>,
    pub east_stone_gates: Vec<EastStoneGateState>,
    pub burr_buds: Vec<WpeBody>,
    pub bud_moods: [BudMood; 3],
    pub bud_bloomed: [bool; 3],
    pub bud_near_hero: [f32; 3],
    /// East L02 Mountain Spring Lily bounce pad activated once Burr-Bud #2 blooms in the stone basin!
    pub east_spring_pad: ElasticPadState,
    pub east_spring_ring_age: f32,
    /// East L02 Foothill Seesaw Lever + Downhill Rolling Boulder bowling lane.
    pub east_wedge_flipped: bool,
    pub east_wedge_tilt: f32,
    pub east_boulder_u: f32,
    pub east_boulder_roll: f32,
    pub east_boulder_rumble: f32,
    pub near_east_wedge: bool,
    pub rafts: [RaftState; 2],
    /// Last dry dock/reef/shore spot near West Creek where Hero stood (buoyant deep-water return target).
    last_creek_safe: [f32; 3],
    /// Continuous seconds Hero has been immersed in the deep West Creek channel (prevents 1-tick edge snaps).
    creek_sink_secs: f32,

    // East Wing mechanics (3×3 fragile pillars, L15 ice slalom, periodic snow gusts)
    pub fragile_pillars: Vec<FragilePillarState>,
    pub east_slalom_active: bool,
    pub east_slalom_gates_passed: u8,
    pub east_slalom_timer: f32,
    pub east_slalom_completed: bool,
    /// Smooth `0..1` reveal for #13 once the slalom is completed (hidden beforehand).
    pub east_slalom_reveal: f32,
    pub east_slalom_fail_flash: f32,
    pub east_slalom_win_flash: f32,
    pub east_slalom_pass_pulse: f32,
    pub east_wind_cycle_t: f32,

    // West Wing progression (#3 boulder/bramble, #4 dual-gate waterwheel, #5★ timed 8 dewdrop rings)
    pub west_wedge_flipped: bool,
    /// Lean of the lever log, eased towards its new side after the pull.
    pub west_wedge_tilt: f32,
    pub west_boulder: ChuteBoulder,
    west_rumble: f32,
    pub west_bramble_broken: bool,
    pub west_wheel_debris_cleared: bool,
    pub west_sluice_opened: bool,
    pub west_waterwheel_active: bool,
    pub west_waterwheel_spin: f32,
    pub west_rings_active: bool,
    pub west_rings_timer: f32,
    pub west_rings_passed: u8,
    pub west_rings_completed: bool,
    /// Smooth `0..1` reveal for #5★ once the 8-ring dash is completed (hidden beforehand).
    pub west_rings_reveal: f32,
    pub west_rings_fail_flash: f32,
    pub west_rings_win_flash: f32,
    pub west_rings_pass_pulse: f32,
    /// Smooth `0..1` visibility alpha for the top-center timed-trial countdown HUD.
    pub hud_trial_alpha: f32,
    /// Index of the beetle currently carrying Hero back along the trail (`None` during normal play).
    pub grabbed_by: Option<usize>,
    /// Index of the chasing Airy Spore currently hoisting Hero into the air before tossing them down.
    pub spore_grabbing: Option<usize>,
    /// Count of playful spore lift-and-toss captures (telemetry / test verification).
    pub spores_lifted_count: u32,
    /// Brief invulnerability after a beetle or spore releases Hero.
    pub grab_grace: f32,
    /// Active walkable waypoints for the beetle carrying Hero back (zero fog transition!).
    carry_route: Vec<(f32, f32)>,
    carry_route_at: usize,
    carry_speed: f32,
    carry_dust_cd: f32,
    /// Per-beetle return waypoints after dropping Hero off so it trots smoothly around bends back home.
    return_routes: Vec<Vec<(f32, f32)>>,

    // NW Wing progression (#6 bowl chimes/cage, #7 hide-and-seek chase, #8 sluice + bud basin, #9 pentatonic pads)
    pub nw_wall_broken: bool,
    pub nw_chimes_rung: [bool; 2],
    pub nw_chime_window: f32,
    pub nw_cage_broken: bool,
    pub nw_chase_stage: u8,
    pub nw_chase_cooldown: f32,
    pub nw_wisp: Wisp,
    pub nw_sluice_opened: bool,
    pub nw_basin_filled: bool,
    pub nw_music_round: u8,
    pub nw_music_step: u8,
    /// Seconds into the tune being demonstrated; negative while it waits to begin.
    pub nw_music_demo: Option<f32>,
    pub nw_music_completed: bool,
    /// `0` = the centre stone covers sprite #9, `1` = it has sunk away.
    pub nw_music_sink: f32,
    pub nw_music_pad_glow: [f32; 5],
    nw_music_last_pad: Option<usize>,

    // Unlock mask for 3D SolidPlatforms (bit 1 = East Log 1, bit 2 = East Log 2, bit 3 = West Dock, bit 6 = East Log 3)
    pub unlocked_platforms: u8,
    pub east_log_kicked: [bool; 3],
    /// How far all that Hero has set going has got.
    pub works: Works,

    pub bursts: Vec<Burst>,
    pub streak: Option<Streak>,

    pub timer: f32,
    pub near_kick_log: Option<usize>,
    pub near_west_wedge: bool,
    pub near_west_debris: bool,
    pub near_west_sluice: bool,
    pub near_nw_sluice: bool,
}

impl Encounters {
    pub fn new() -> Self {
        let ws = world_spec();
        let sprites = std::array::from_fn(|i| {
            let sp = ws.sprites[i];
            let y = terrain(sp.x, sp.z).max(sp.y_hint);
            WaterSpriteState {
                id: sp.id,
                x: sp.x,
                y,
                z: sp.z,
                yaw: 0.0,
                hop_phase: i as f32 * 0.19,
                tall: 1.0,
                rescued: false,
                home: 0.0,
                seat: 0.0,
                landed: [0.0; 3],
                bonus_crown: sp.bonus_crown,
                condition: sp.condition,
                wing: sp.wing,
            }
        });

        let shrooms = ws
            .mushrooms
            .iter()
            .map(|m| ShroomState {
                x: m.x,
                base_y: m.y.max(terrain(m.x, m.z)),
                z: m.z,
                frost: m.frost,
                launch_vy: m.launch_vy,
                pad: ElasticPadState::default(),
                ring_age: 2.0,
            })
            .collect();

        let spores = ws
            .spores
            .iter()
            .map(|s| SporeState {
                home_x: s.home_x,
                home_y: s.home_y,
                home_z: s.home_z,
                x: s.home_x,
                y: s.home_y,
                z: s.home_z,
                yaw: 0.0,
                bob_amp: s.bob_amp,
                phase: s.phase,
                mode: SporeMode::Idle,
                mode_timer: 0.0,
                lift_start: [s.home_x, s.home_y, s.home_z],
                lift_drop: [s.home_x, s.home_y, s.home_z],
                stepped_on: 9.0,
                cooldown: 0.0,
            })
            .collect();

        let fragile_pillars: Vec<FragilePillarState> = ws
            .east_fragile_pillars
            .iter()
            .map(|&(px, py, pz)| {
                let top_y = py.max(terrain(px, pz) + 0.65);
                FragilePillarState {
                    x: px,
                    top_y,
                    z: pz,
                    phase: FragilePhase::Intact,
                    hits: 0,
                    shake: 0.0,
                    sink: 0.0,
                    hit_cd: 0.0,
                    hero_on_top: false,
                }
            })
            .collect();

        let beetles: Vec<BeetleState> = ws
            .beetles
            .iter()
            .enumerate()
            .map(|(i, b)| BeetleState {
                home_x: b.home_x,
                home_z: b.home_z,
                patrol_dx: b.patrol_dx,
                patrol_dz: b.patrol_dz,
                arena_id: b.arena_id,
                kind: b.kind,
                x: b.home_x,
                z: b.home_z,
                vx: 0.0,
                vz: 0.0,
                yaw: 0.0,
                phase: i as f32 * 1.4,
                mode: BeetleMode::Patrol,
                cooldown: 0.0,
                stride: 0.0,
                reach: [0.0; 2],
                tucked: 0.0,
                still: 0.0,
                stun_timer: BEETLE_STUN_SECS,
                flip: 0.0,
                carry_timer: 0.0,
                carry_dir: [0.0, 0.0],
                charge_timer: 0.0,
                bounce_age: 5.0,
                bowling_combo: 0,
                recoil: [0.0; 2],
            })
            .collect();

        let pinecones: Vec<PineconeState> = ws
            .pinecones
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let u = (i as f32 * 0.23).fract() * 0.65;
                let x = p.start.0 + (p.end.0 - p.start.0) * u;
                let z = p.start.2 + (p.end.2 - p.start.2) * u;
                let y = terrain(x, z);
                let yaw = (p.end.2 - p.start.2).atan2(p.end.0 - p.start.0);
                PineconeState {
                    start: p.start,
                    end: p.end,
                    speed: p.speed,
                    u,
                    x,
                    y,
                    z,
                    roll_angle: 0.0,
                    yaw,
                    mode: PineconeMode::Rolling,
                    timer: 0.0,
                    scale: 1.0,
                    cooldown: 0.0,
                    dust_cd: 0.0,
                    rewarded: false,
                }
            })
            .collect();

        let wind_toads: Vec<WindToadState> = ws
            .wind_toads
            .iter()
            .enumerate()
            .map(|(i, t)| WindToadState {
                x: t.x,
                y: terrain(t.x, t.z).max(t.y - 0.15),
                z: t.z,
                yaw: t.yaw,
                frost: t.frost,
                phase: ToadPhase::Calm,
                timer: 1.2 + (i as f32 * 0.37).fract() * 1.0,
                puff: 0.0,
                squash: 0.0,
                updraft_timer: 0.0,
                cooldown: 0.0,
                rewarded: false,
            })
            .collect();

        let east_smash_piles: Vec<EastSmashPileState> = ws
            .east_smash_piles
            .iter()
            .map(|p| EastSmashPileState {
                x: p.x,
                y: terrain(p.x, p.z),
                z: p.z,
                yaw: p.yaw,
                icy: p.icy,
                smashed: false,
                sink: 0.0,
            })
            .collect();

        let east_stone_gates: Vec<EastStoneGateState> = ws
            .east_stone_gates
            .iter()
            .map(|g| EastStoneGateState {
                x: g.x,
                y: terrain(g.x, g.z),
                z: g.z,
                dir_x: g.dir_x,
                dir_z: g.dir_z,
                icy: g.icy,
                smashed: false,
                sink: 0.0,
            })
            .collect();

        let burr_buds = ws
            .burr_buds
            .iter()
            .map(|b| WpeBody::new_resting(b.x, terrain(b.x, b.z) + 0.32, b.z, 0.32, WpeMaterialId::FloralBud))
            .collect();

        let rafts = [
            // Raft 0: East Wooden Dock (-47.6, 17.4) <-> Mid-Creek Transfer Reef (-63.8, 21.5)
            RaftState {
                x: -47.6,
                z: 17.4,
                start: (-47.6, 17.4),
                end: (-63.8, 21.5),
                u: 0.0,
                dir: 1.0,
                pause: 1.85,
                had_rider: false,
            },
            // Raft 1: Mid-Creek Transfer Reef (-69.0, 22.9) <-> West Bank Landing (-86.4, 27.2)
            RaftState {
                x: -86.4,
                z: 27.2,
                start: (-69.0, 22.9),
                end: (-86.4, 27.2),
                u: 1.0,
                dir: -1.0,
                pause: 1.85,
                had_rider: false,
            },
        ];

        let return_routes = vec![Vec::new(); beetles.len()];

        let mut enc = Self {
            carried: CarriedProp::None,
            water_mother_awakened: false,
            water_blessing_received: false,
            near_mother_blessing: false,
            ritual_progress: 0.0,
            mother_anim: MotherAnim::default(),
            water_mother_glow: 0.25,
            water_mother_rise: 0.0,
            water_mother_spin: 0.0,
            mother_stirs: 0.0,
            sprites,
            shrooms,
            spores,
            beetles,
            pinecones,
            wind_toads,
            east_smash_piles,
            east_stone_gates,
            burr_buds,
            bud_moods: [BudMood::new(false); 3],
            bud_bloomed: [false; 3],
            bud_near_hero: [0.0; 3],
            east_spring_pad: ElasticPadState::default(),
            east_spring_ring_age: 2.0,
            east_wedge_flipped: false,
            east_wedge_tilt: -LEVER_TILT,
            east_boulder_u: 0.0,
            east_boulder_roll: 0.0,
            east_boulder_rumble: 0.0,
            near_east_wedge: false,
            rafts,
            last_creek_safe: [-44.8, 0.05, 16.6],
            creek_sink_secs: 0.0,
            fragile_pillars,
            east_slalom_active: false,
            east_slalom_gates_passed: 0,
            east_slalom_timer: 0.0,
            east_slalom_completed: false,
            east_slalom_reveal: 0.0,
            east_slalom_fail_flash: 0.0,
            east_slalom_win_flash: 0.0,
            east_slalom_pass_pulse: 0.0,
            east_wind_cycle_t: 0.0,
            west_wedge_flipped: false,
            west_wedge_tilt: -LEVER_TILT,
            west_boulder: ChuteBoulder::held(),
            west_rumble: 0.0,
            west_bramble_broken: false,
            west_wheel_debris_cleared: false,
            west_sluice_opened: false,
            west_waterwheel_active: false,
            west_waterwheel_spin: 0.0,
            west_rings_active: false,
            west_rings_timer: 0.0,
            west_rings_passed: 0,
            west_rings_completed: false,
            west_rings_reveal: 0.0,
            west_rings_fail_flash: 0.0,
            west_rings_win_flash: 0.0,
            west_rings_pass_pulse: 0.0,
            hud_trial_alpha: 0.0,
            grabbed_by: None,
            spore_grabbing: None,
            spores_lifted_count: 0,
            grab_grace: 0.0,
            carry_route: Vec::new(),
            carry_route_at: 0,
            carry_speed: BEETLE_CARRY_SPEED_MIN,
            carry_dust_cd: 0.0,
            return_routes,
            nw_wall_broken: false,
            nw_chimes_rung: [false; 2],
            nw_chime_window: 0.0,
            nw_cage_broken: false,
            nw_chase_stage: 0,
            nw_chase_cooldown: 0.0,
            nw_wisp: Wisp::at_stage(0),
            nw_sluice_opened: false,
            nw_basin_filled: false,
            nw_music_round: 0,
            nw_music_step: 0,
            nw_music_demo: None,
            nw_music_completed: false,
            nw_music_sink: 0.0,
            nw_music_pad_glow: [0.0; 5],
            nw_music_last_pad: None,
            unlocked_platforms: 0,
            east_log_kicked: [false; 3],
            works: Works::default(),
            bursts: Vec::new(),
            streak: None,
            timer: 0.0,
            near_kick_log: None,
            near_west_wedge: false,
            near_west_debris: false,
            near_west_sluice: false,
            near_nw_sluice: false,
        };
        enc.works = Works::settled(&enc);
        enc
    }

    pub fn rescued_count(&self) -> usize {
        self.sprites.iter().filter(|s| s.rescued).count()
    }

    /// Returns `(east, west, nw)`: how many have been collected in each wing.
    pub fn wing_rescued_counts(&self) -> (usize, usize, usize) {
        let of = |wing| self.sprites.iter().filter(|s| s.rescued && s.wing == wing).count();
        (of(SpriteWing::East), of(SpriteWing::West), of(SpriteWing::Nw))
    }

    /// Awakening threshold: >= 12 collected in total AND >= 3 in each of East, West, and NW wings!
    pub fn can_awaken_mother(&self) -> bool {
        let (east, west, nw) = self.wing_rescued_counts();
        self.rescued_count() >= SPRITE_GOAL
            && east >= WING_MIN_GOAL
            && west >= WING_MIN_GOAL
            && nw >= WING_MIN_GOAL
    }

    /// Keep the unlock mask in step with the story: lanes open the moment their puzzle is solved, decks once they have
    /// come to rest.
    pub fn refresh_unlocks(&mut self) {
        for (bit, open) in [
            (1, self.works.logs[0] >= 1.0),
            (2, self.works.logs[1] >= 1.0),
            (3, self.works.dock >= 1.0),
            (UNLOCK_BRAMBLE, self.west_bramble_broken),
            (UNLOCK_CRACKED_WALL, self.nw_wall_broken),
            (6, self.works.logs[2] >= 1.0),
        ] {
            if open {
                self.unlocked_platforms |= 1 << bit;
            }
        }
    }

    /// Current East Summit periodic snow-gust intensity (`0.0` during 5s calm window, smooth `0..1` during 3s gust).
    pub fn east_wind_gust_strength(&self) -> f32 {
        let cyc = self.east_wind_cycle_t.rem_euclid(8.0);
        if cyc < 5.0 {
            0.0
        } else {
            let u = (cyc - 5.0) / 3.0;
            (u * PI).sin().clamp(0.0, 1.0)
        }
    }

    /// Returns `true` when `(x, y, z)` is tucked behind an East Summit `#38` full-snow pine or `#46` snow stone wall.
    pub fn is_sheltered_from_east_wind(&self, x: f32, y: f32, z: f32) -> bool {
        let ws = world_spec();
        ws.east_wind_shelters
            .iter()
            .any(|&(sx, sy, sz)| (x - sx).hypot(z - sz) < 2.8 && (y - sy).abs() < 3.2)
    }

    /// Exact live world center of the starting Dewdrop Ring (Ring 0), matching `works::ring`.
    pub fn west_ring_start_world_pos(&self) -> (f32, f32, f32) {
        let (rx, ry, rz) = world_spec().west_ring_start;
        let floor_y = scene().floor_below(rx, rz, ry + 2.5, self.unlocked_platforms).0;
        (rx, floor_y + works::RING_HOVERS + works::RING_MIDDLE, rz)
    }

    /// Exact live world center of West Timed Dewdrop Ring `idx` (`0..8`), matching `works::ring`.
    pub fn west_ring_world_pos(&self, idx: usize) -> (f32, f32, f32) {
        let (rx, ry, rz) = world_spec().west_rings[idx];
        let floor_y = scene().floor_below(rx, rz, ry + 2.5, self.unlocked_platforms).0;
        (rx, floor_y + works::RING_HOVERS + works::RING_MIDDLE, rz)
    }

    /// True only when Hero genuinely jumps through the floating garland aperture (walking flat underneath does NOT count).
    fn hero_jumped_through_ring(hero: &Hero, sole: f32, ring_center: (f32, f32, f32)) -> bool {
        let d_xz = (hero.x - ring_center.0).hypot(hero.z - ring_center.2);
        let hero_mid_y = sole + 0.38;
        hero.height >= 0.22 && d_xz < 1.85 && (hero_mid_y - ring_center.1).abs() < 1.35
    }

    /// Everything here that moves through the grass parts it, and every burst sweeps it aside.
    /// `dt` is the length of the step just taken.
    pub fn stir(&self, dt: f32, hero: &Hero, env: &mut Environment) {
        let near = |x: f32, z: f32| (x - hero.x).hypot(z - hero.z) < 10.0;
        let body = |x: f32, foot: f32, z: f32, radius: f32, (vx, vz): (f32, f32)| {
            near(x, z).then(|| Body { x, z, radius, height: (foot - terrain(x, z)).max(0.0), vx, vz })
        };
        env.bodies.clear();
        env.bodies.extend(self.beetles.iter().filter_map(|b| body(b.x, terrain(b.x, b.z), b.z, SHELL_RADIUS, (b.vx, b.vz))));
        env.bodies.extend(self.burr_buds.iter().filter_map(|b| body(b.x, b.y - b.radius, b.z, b.radius, (b.vx, b.vz))));
        env.bodies.extend(
            self.sprites
                .iter()
                .enumerate()
                .filter(|&(i, s)| !s.rescued && self.sprite_reveal(i) > 0.05)
                .filter_map(|(_, s)| body(s.x, s.y, s.z, 0.26, (0.0, 0.0))),
        );
        let stone = &self.west_boulder;
        let way = (stone.heading.0 * stone.speed, stone.heading.1 * stone.speed);
        env.bodies.extend(body(stone.x, stone.y - BOULDER_FLAT, stone.z, BOULDER_RADIUS * 0.8, way));
        for burst in self.bursts.iter().filter(|b| b.age <= dt && near(b.pos[0], b.pos[2])) {
            let (force, reach, flash) = match burst.kind {
                BurstKind::Dust | BurstKind::Splinters | BurstKind::Rubble => (0.95, 3.2, 0.0),
                BurstKind::Droplets => (0.45, 1.6, 0.35),
                BurstKind::Chime => (0.60, 3.0, 0.9),
            };
            env.tread.shock(burst.pos[0], burst.pos[2], force, reach, flash);
        }
    }

    /// The bud in which droplet `i` waits.
    pub fn bud_of(&self, i: usize) -> Option<usize> {
        match self.sprites[i].condition {
            SpriteCondition::InsideHubBud => Some(0),
            SpriteCondition::InsideNwBudBasin => Some(1),
            _ => None,
        }
    }

    /// How far an unrescued sprite `i` has emerged into view (`0.0` = hidden until its timed trial or
    /// bud/capstone unlocks it; `1.0` = fully visible). Shared by `pool`, `vfx`, and `stir`.
    pub fn sprite_reveal(&self, i: usize) -> f32 {
        let s = &self.sprites[i];
        if s.rescued {
            return s.up();
        }
        if let Some(bud) = self.bud_of(i) {
            return smooth(0.5, 1.0, self.bud_moods[bud].open);
        }
        match s.condition {
            SpriteCondition::WestTimedRings => self.west_rings_reveal,
            SpriteCondition::EastIceSlalom => self.east_slalom_reveal,
            SpriteCondition::NwMusicalPads => if self.nw_music_completed { 1.0 } else { 0.0 },
            SpriteCondition::NwChaseSpirit => if self.nw_wisp.is_caught() { 1.0 } else { self.nw_wisp.up },
            _ => 1.0,
        }
    }

    pub fn is_sprite_unlocked(&self, cond: SpriteCondition) -> bool {
        match cond {
            SpriteCondition::InsideHubBud => self.bud_bloomed[0],
            SpriteCondition::WestRaftIsland => true,
            SpriteCondition::BehindWestBramble => self.west_bramble_broken,
            SpriteCondition::WestWaterwheelLift => self.west_waterwheel_active,
            SpriteCondition::WestTimedRings => self.west_rings_completed,
            SpriteCondition::InsideNwCage => self.nw_cage_broken,
            SpriteCondition::NwChaseSpirit => self.nw_chase_stage >= 3,
            SpriteCondition::InsideNwBudBasin => self.bud_bloomed[1] && self.nw_basin_filled,
            SpriteCondition::NwMusicalPads => self.nw_music_completed,
            SpriteCondition::EastPlatformCourse => true,
            SpriteCondition::EastSporeChain => true,
            SpriteCondition::EastUnderBridgeCave => true,
            SpriteCondition::EastIceSlalom => self.east_slalom_completed,
            SpriteCondition::EastWindSummit => true,
            SpriteCondition::NorthWaterfallDive => true,
        }
    }

    pub fn dynamic_floor(&self, x: f32, z: f32, sole: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for sh in &self.shrooms {
            if (x - sh.x).hypot(z - sh.z) < 0.88 {
                let top = sh.cap_top_y();
                if sole >= sh.base_y - 0.5 && top <= sole + 0.95 {
                    best = Some(best.map_or(top, |cur| cur.max(top)));
                }
            }
        }
        if let Some(top) = self.works_floor(x, z, sole) {
            best = Some(best.map_or(top, |cur| cur.max(top)));
        }
        for raft in &self.rafts {
            if (x - raft.x).abs() < 1.75 && (z - raft.z).abs() < 1.40 {
                let top = CREEK_WATER_LEVEL + 0.18;
                best = Some(best.map_or(top, |cur| cur.max(top)));
            }
        }
        if let Some(top) = self.west_boulder.standing_top(x, z).filter(|&top| sole >= top - 0.35) {
            best = Some(best.map_or(top, |cur| cur.max(top)));
        }
        best
    }

    /// Handle A-button presses on non-lantern interactables (shortcut logs, seesaw wedge, waterwheel debris, sluice gates).
    pub fn try_interact_a(&mut self, play: &mut impl FnMut(Sfx)) -> bool {
        if let Some(li) = self.near_kick_log {
            if !self.east_log_kicked[li] {
                self.east_log_kicked[li] = true;
                play(Sfx::LogSeesaw);
                return true;
            }
        }
        if self.near_west_wedge && !self.west_wedge_flipped {
            self.west_wedge_flipped = true;
            self.west_boulder.loosen();
            play(Sfx::LogSeesaw);
            return true;
        }
        if self.near_east_wedge && !self.east_wedge_flipped {
            self.east_wedge_flipped = true;
            self.east_boulder_rumble = 0.0;
            play(Sfx::LogSeesaw);
            return true;
        }
        if self.near_west_debris && !self.west_wheel_debris_cleared {
            self.west_wheel_debris_cleared = true;
            play(Sfx::ClearTwigs);
            return true;
        }
        if self.near_west_sluice && !self.west_sluice_opened {
            self.west_sluice_opened = true;
            play(Sfx::SluiceOpen);
            return true;
        }
        if self.near_nw_sluice && !self.nw_sluice_opened {
            self.nw_sluice_opened = true;
            play(Sfx::SluiceOpen);
            return true;
        }
        false
    }

    fn smash_bramble(&mut self) {
        self.west_bramble_broken = true;
        self.goes_to_pieces(world_spec().west_bramble_pos, 0.8, BurstKind::Splinters);
    }

    fn smash_cage(&mut self) {
        self.nw_cage_broken = true;
        self.goes_to_pieces(world_spec().nw_cage_pos, 1.0, BurstKind::Rubble);
    }

    /// Pieces fly from a point that high above the ground, and dust rises.
    fn goes_to_pieces(&mut self, (x, z): (f32, f32), up: f32, pieces: BurstKind) {
        for (kind, up) in [(pieces, up), (BurstKind::Dust, 0.4 * up)] {
            self.bursts.push(Burst { kind, pos: [x, terrain(x, z) + up, z], age: 0.0 });
        }
    }

    /// As if Hero had just done his part of it: for pictures of what follows.
    pub fn solve(&mut self, what: &str) {
        match what {
            "logs" => self.east_log_kicked = [true; 3],
            "wheel" => (self.west_wheel_debris_cleared, self.west_sluice_opened) = (true, true),
            "spring" => self.nw_sluice_opened = true,
            "bramble" => self.smash_bramble(),
            "cage" => self.smash_cage(),
            "rings" => (self.west_rings_active, self.west_rings_timer) = (true, WEST_RINGS_DURATION),
            "slalom" => (self.east_slalom_active, self.east_slalom_timer) = (true, EAST_SLALOM_DURATION),
            "chimes" => self.nw_music_completed = true,
            "gates" => {
                for g in &mut self.east_stone_gates {
                    g.smashed = true;
                }
            }
            "pillars" => {
                for fp in &mut self.fragile_pillars {
                    fp.phase = FragilePhase::Cracked;
                    fp.hits = 3;
                }
            }
            _ => panic!("logs, wheel, spring, bramble, cage, rings, slalom, chimes, gates or pillars expected, got {what}"),
        }
    }

    pub fn step(
        &mut self,
        dt: f32,
        hero: &mut Hero,
        wind_at_hero: [f32; 2],
        play: &mut impl FnMut(Sfx),
    ) -> EncounterEvents {
        self.timer += dt;
        self.east_wind_cycle_t += dt;
        self.nw_chase_cooldown = (self.nw_chase_cooldown - dt).max(0.0);
        if self.grab_grace > 0.0 {
            self.grab_grace = (self.grab_grace - dt).max(0.0);
        }
        if self.west_rings_completed {
            self.west_rings_reveal = (self.west_rings_reveal + dt / REWARD_REVEAL_SECS).min(1.0);
        }
        if self.east_slalom_completed {
            self.east_slalom_reveal = (self.east_slalom_reveal + dt / REWARD_REVEAL_SECS).min(1.0);
        }
        self.west_rings_fail_flash = (self.west_rings_fail_flash - dt).max(0.0);
        self.west_rings_win_flash = (self.west_rings_win_flash - dt).max(0.0);
        self.west_rings_pass_pulse = (self.west_rings_pass_pulse - dt * 3.5).max(0.0);
        self.east_slalom_fail_flash = (self.east_slalom_fail_flash - dt).max(0.0);
        self.east_slalom_win_flash = (self.east_slalom_win_flash - dt).max(0.0);
        self.east_slalom_pass_pulse = (self.east_slalom_pass_pulse - dt * 3.5).max(0.0);
        let want_trial_hud = self.west_rings_active
            || self.west_rings_fail_flash > 0.0
            || self.west_rings_win_flash > 0.0
            || self.east_slalom_active
            || self.east_slalom_fail_flash > 0.0
            || self.east_slalom_win_flash > 0.0;
        let hud_rate = if want_trial_hud { 9.0 } else { 4.2 };
        let hud_target = if want_trial_hud { 1.0 } else { 0.0 };
        self.hud_trial_alpha += (hud_target - self.hud_trial_alpha) * (1.0 - (-hud_rate * dt).exp());
        if self.nw_chime_window > 0.0 {
            self.nw_chime_window = (self.nw_chime_window - dt).max(0.0);
            if self.nw_chime_window == 0.0 && !self.nw_cage_broken {
                self.nw_chimes_rung = [false; 2];
            }
        }
        for g in &mut self.nw_music_pad_glow {
            *g = (*g - dt * 1.4).max(0.0);
        }

        let mut ev = EncounterEvents::default();
        let ws = world_spec();
        works::step(self, dt, play);
        self.refresh_unlocks();
        hero.unlocked_platforms = self.unlocked_platforms;
        let sole = hero.floor() + hero.height;

        // 0. Boulders, trunks and old walls beside the winding lanes: Hero slides along them.
        let body = hero.radius();
        let verges = ws.verge_posts.iter().map(|&(x, z, r)| (x, z, r + body));
        let lever_top = terrain(ws.west_wedge_pos.0, ws.west_wedge_pos.1) + LEVER_HEIGHT;
        let lever = lever_posts().into_iter().filter(|_| sole < lever_top).map(|(x, z, r)| (x, z, r + body));
        let works = self.works_posts(sole).map(|(x, z, r)| (x, z, r + body));
        for (hx, hz, min_d) in verges.chain(lever).chain(works) {
            let dx = hero.x - hx;
            let dz = hero.z - hz;
            let dist = dx.hypot(dz);
            if dist < min_d && dist > 0.0001 {
                let nx = dx / dist;
                let nz = dz / dist;
                hero.x = hx + nx * min_d;
                hero.z = hz + nz * min_d;
                let vn = hero.vx * nx + hero.vz * nz;
                if vn < 0.0 {
                    hero.vx -= vn * nx;
                    hero.vz -= vn * nz;
                }
            }
        }

        // 1. Bounce & Frost Mushrooms (two-phase elastic WPE pad — launches Hero AND bounces NW Burr-Bud!)
        for sh in &mut self.shrooms {
            sh.ring_age = (sh.ring_age + dt).min(3.0);
            let dist = (hero.x - sh.x).hypot(hero.z - sh.z);
            let cap_y = sh.cap_top_y();
            let hero_on_cap = dist < 0.92 && sole >= cap_y - 0.34 && sole <= cap_y + 0.48 && hero.vy <= 1.2;
            if hero_on_cap && !sh.pad.is_compressing() {
                sh.pad.begin_compress();
            }
            if sh.pad.is_compressing() && hero_on_cap {
                hero.squish = hero.squish.max(0.42);
            }
            let early_release = sh.pad.is_compressing() && !hero_on_cap && hero.vy > 2.2;
            let triggered = sh.pad.step(dt, early_release);
            if triggered && dist < 1.15 {
                hero.bump_rebound(sh.launch_vy);
                hero.jumps = 2;
                sh.ring_age = 0.0;
                play(Sfx::SquishBoing);
            }
        }

        // 2. East Crackable Mossy Stomp Pillars (#45): bounce on top 3 times -> cracks open & showers stamina motes!
        for fp in &mut self.fragile_pillars {
            fp.shake = (fp.shake - dt * 1.9).max(0.0);
            fp.hit_cd = (fp.hit_cd - dt).max(0.0);
            match fp.phase {
                FragilePhase::Intact => {
                    let top = fp.top();
                    let on_top = (hero.x - fp.x).hypot(hero.z - fp.z) < PILLAR_RADIUS + 0.10
                        && (sole - top).abs() < 0.44
                        && hero.vy <= 0.6;
                    if on_top && !fp.hero_on_top && fp.hit_cd <= 0.0 {
                        fp.hits = fp.hits.saturating_add(1);
                        fp.hit_cd = 0.22;
                        hero.squish = hero.squish.max(0.42);
                        if fp.hits >= 3 {
                            fp.phase = FragilePhase::Cracked;
                            fp.shake = 1.0;
                            self.bursts.push(Burst { kind: BurstKind::Rubble, pos: [fp.x, top + 0.15, fp.z], age: 0.0 });
                            self.bursts.push(Burst { kind: BurstKind::Dust, pos: [fp.x, top - 0.1, fp.z], age: 0.0 });
                            self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [fp.x, top + 0.35, fp.z], age: 0.0 });
                            ev.bonus_motes.push((6, [fp.x, top + 0.45, fp.z]));
                            hero.bump_rebound(5.8);
                            hero.jumps = 2;
                            play(Sfx::ObstacleSmash);
                        } else if fp.hits == 2 {
                            fp.shake = 0.85;
                            self.bursts.push(Burst { kind: BurstKind::Rubble, pos: [fp.x, top - 0.1, fp.z], age: 0.0 });
                            self.bursts.push(Burst { kind: BurstKind::Dust, pos: [fp.x, top - 0.15, fp.z], age: 0.0 });
                            play(Sfx::FragilePillar);
                        } else {
                            fp.shake = 0.55;
                            self.bursts.push(Burst { kind: BurstKind::Dust, pos: [fp.x, top - 0.15, fp.z], age: 0.0 });
                            play(Sfx::EarthThud);
                        }
                    }
                    fp.hero_on_top = on_top;
                }
                FragilePhase::Cracked => {
                    fp.hero_on_top = false;
                    if fp.sink < 1.0 {
                        fp.sink = (fp.sink + dt / 0.55).min(1.0);
                    }
                }
            }
        }

        // 3. East Mountain Chasing Airy Spore-Puffs (#32): playfully chase Hero, hoist them up & toss them down
        //    over safe walkable ground (zero damage, just a whimsical hindrance; jump-stomp on top still bounces!).
        const SPORE_AGGRO: f32 = 7.5;
        const SPORE_LEASH: f32 = 11.5;
        const SPORE_CHASE_SPEED: f32 = 3.7;
        const SPORE_RETURN_SPEED: f32 = 4.2;
        const SPORE_LIFT_SECS: f32 = 1.05;
        let unlocked_now = self.unlocked_platforms;
        for idx in 0..self.spores.len() {
            let mut sp = self.spores[idx];
            sp.stepped_on += dt;
            sp.cooldown = (sp.cooldown - dt).max(0.0);
            let hero_targetable =
                self.grabbed_by.is_none() && self.spore_grabbing.is_none() && self.grab_grace <= 0.0;
            match sp.mode {
                SporeMode::Idle => {
                    sp.x += (sp.home_x - sp.x) * (1.0 - (-6.0 * dt).exp());
                    sp.y += (sp.home_y - sp.y) * (1.0 - (-6.0 * dt).exp());
                    sp.z += (sp.home_z - sp.z) * (1.0 - (-6.0 * dt).exp());
                    let dist_home = (hero.x - sp.home_x).hypot(hero.z - sp.home_z);
                    if sp.cooldown <= 0.0
                        && hero_targetable
                        && dist_home < SPORE_AGGRO
                        && (sole - sp.home_y).abs() < 3.4
                    {
                        sp.mode = SporeMode::Chasing;
                        sp.mode_timer = 0.0;
                    }
                }
                SporeMode::Chasing => {
                    sp.mode_timer += dt;
                    let (dx, dz) = (hero.x - sp.x, hero.z - sp.z);
                    let dist = dx.hypot(dz);
                    let from_home = (sp.x - sp.home_x).hypot(sp.z - sp.home_z);
                    let target_y = (sole + 0.72).max(terrain(sp.x, sp.z) + 0.72);
                    if dist > 0.05 {
                        sp.yaw = turned_towards(sp.yaw, dz.atan2(dx), 1.0 - (-8.0 * dt).exp());
                        let step = (SPORE_CHASE_SPEED * dt).min(dist);
                        sp.x += dx / dist * step;
                        sp.z += dz / dist * step;
                    }
                    sp.y += (target_y - sp.y) * (1.0 - (-5.0 * dt).exp());
                    if !hero_targetable || from_home > SPORE_LEASH || dist > 10.0 || sp.mode_timer > 6.5 {
                        sp.mode = SporeMode::Returning;
                        sp.mode_timer = 0.0;
                    } else {
                        let (_, sy, _) = sp.pos(self.timer);
                        let over = sole - sy;
                        let stomp_top = sp.cooldown <= 0.0
                            && sp.is_under(dist, over, hero.radius())
                            && over > 0.18
                            && hero.height > 0.12
                            && hero.vy <= 2.6;
                        if stomp_top {
                            // Counterplay: bouncing cleanly on its fluffy crown rebounds Hero skyward!
                            sp.stepped_on = 0.0;
                            sp.cooldown = 3.2;
                            sp.mode = SporeMode::Returning;
                            sp.mode_timer = 0.0;
                            hero.bump_rebound(10.2);
                            hero.jumps = 2;
                            play(Sfx::SporeBounce);
                        } else if sp.cooldown <= 0.0 && dist < 0.88 && (sole + 0.35 - sy).abs() < 0.95 {
                            // Caught Hero! Pick a guaranteed-safe walkable drop spot so we never toss off-cliff.
                            let safe = |tx: f32, tz: f32| {
                                ws.playable_corridor_clearance(tx, tz, unlocked_now) < -0.55
                                    && ws.water_at(tx, tz).is_none()
                                    && (terrain(tx, tz) - terrain(hero.x, hero.z)).abs() < 2.2
                            };
                            let (bx, bz) = (sp.home_x - hero.x, sp.home_z - hero.z);
                            let blen = bx.hypot(bz).max(0.01);
                            let cand = (hero.x + bx / blen * 1.8, hero.z + bz / blen * 1.8);
                            let (drop_x, drop_z) = if safe(cand.0, cand.1) { cand } else { (hero.x, hero.z) };
                            sp.mode = SporeMode::Lifting;
                            sp.mode_timer = 0.0;
                            sp.stepped_on = 0.0;
                            sp.lift_start = [hero.x, sole + 0.85, hero.z];
                            sp.lift_drop = [drop_x, terrain(drop_x, drop_z), drop_z];
                            self.spore_grabbing = Some(idx);
                            self.spores_lifted_count += 1;
                            self.bursts.push(Burst { kind: BurstKind::Dust, pos: [hero.x, sole + 0.4, hero.z], age: 0.0 });
                            play(Sfx::SporeBounce);
                        }
                    }
                }
                SporeMode::Lifting => {
                    sp.mode_timer += dt;
                    let u = (sp.mode_timer / SPORE_LIFT_SECS).clamp(0.0, 1.0);
                    let lift_arc = smooth(0.0, 0.84, u);
                    sp.x = sp.lift_start[0] + (sp.lift_drop[0] - sp.lift_start[0]) * lift_arc;
                    sp.z = sp.lift_start[2] + (sp.lift_drop[2] - sp.lift_start[2]) * lift_arc;
                    let ground = terrain(sp.x, sp.z);
                    let apex_y = ground + 4.15;
                    sp.y = sp.lift_start[1] * (1.0 - lift_arc) + apex_y * lift_arc;

                    // Hero dangles playfully right underneath the buoyant spore!
                    hero.x = sp.x;
                    hero.z = sp.z;
                    hero.vx = 0.0;
                    hero.vz = 0.0;
                    hero.vy = 0.0;
                    hero.base_floor_y = ground;
                    hero.deck_floor = crate::wpe::static_deck_floor(sp.x, sp.z, ground);
                    hero.height = (sp.y - 0.88 - hero.floor()).max(0.45);
                    hero.squish = -0.15 + 0.14 * (sp.mode_timer * 16.0).sin();

                    if sp.mode_timer >= SPORE_LIFT_SECS {
                        // Playful toss down onto safe ground — zero damage, brief grab grace!
                        hero.vy = 2.4;
                        hero.vx = 0.0;
                        hero.vz = 0.0;
                        hero.jumps = 2;
                        hero.squish = 0.35;
                        self.spore_grabbing = None;
                        self.grab_grace = 2.6;
                        sp.mode = SporeMode::Returning;
                        sp.mode_timer = 0.0;
                        sp.cooldown = 5.5;
                        sp.stepped_on = 0.0;
                        self.bursts.push(Burst { kind: BurstKind::Dust, pos: [sp.x, sp.y - 0.5, sp.z], age: 0.0 });
                        play(Sfx::SporeBounce);
                    }
                }
                SporeMode::Returning => {
                    let (dx, dy, dz) = (sp.home_x - sp.x, sp.home_y - sp.y, sp.home_z - sp.z);
                    let d = (dx * dx + dy * dy + dz * dz).sqrt();
                    if d < 0.16 {
                        (sp.x, sp.y, sp.z) = (sp.home_x, sp.home_y, sp.home_z);
                        sp.mode = SporeMode::Idle;
                        sp.mode_timer = 0.0;
                    } else {
                        let step = (SPORE_RETURN_SPEED * dt).min(d);
                        sp.x += dx / d * step;
                        sp.y += dy / d * step;
                        sp.z += dz / d * step;
                        if dx.hypot(dz) > 0.05 {
                            sp.yaw = turned_towards(sp.yaw, dz.atan2(dx), 1.0 - (-6.0 * dt).exp());
                        }
                    }
                }
            }
            self.spores[idx] = sp;
        }

        // 4. East Glaze-Ice Downhill Slalom 6 Pine Gates (#13)
        if !self.east_slalom_completed {
            let (sx, sy, sz) = ws.east_slalom_start;
            if !self.east_slalom_active && (hero.x - sx).hypot(hero.z - sz) < 2.8 && (sole - sy).abs() < 2.6 {
                self.east_slalom_active = true;
                self.east_slalom_gates_passed = 0;
                self.east_slalom_timer = EAST_SLALOM_DURATION;
                self.east_slalom_fail_flash = 0.0;
                self.east_slalom_win_flash = 0.0;
                self.east_slalom_pass_pulse = 1.0;
                play(Sfx::TrialGate);
            }
            if self.east_slalom_active {
                self.east_slalom_timer = (self.east_slalom_timer - dt).max(0.0);
                let gidx = self.east_slalom_gates_passed as usize;
                if gidx < ws.east_slalom_gates.len() && self.east_slalom_timer > 0.0 {
                    let (gx, gy, gz, _) = ws.east_slalom_gates[gidx];
                    if (hero.x - gx).hypot(hero.z - gz) < 2.8 && (sole - gy).abs() < 3.0 {
                        self.east_slalom_gates_passed += 1;
                        self.east_slalom_pass_pulse = 1.0;
                        play(Sfx::TrialGate);
                        if self.east_slalom_gates_passed as usize >= ws.east_slalom_gates.len() {
                            self.east_slalom_completed = true;
                            self.east_slalom_active = false;
                            self.east_slalom_win_flash = 0.95;
                            ev.east_slalom_just_completed = true;
                            let sp = ws.sprites[12];
                            self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [sp.x, sp.y_hint + 0.4, sp.z], age: 0.0 });
                            play(Sfx::LearnChord);
                        }
                    }
                }
                if self.east_slalom_timer <= 0.0 && !self.east_slalom_completed {
                    self.east_slalom_active = false;
                    self.east_slalom_gates_passed = 0;
                    self.east_slalom_timer = 0.0;
                    self.east_slalom_fail_flash = 0.95;
                    play(Sfx::SwitchElem);
                }
            }
        }

        // 5. East High-Altitude Periodic Snow-Gust (#14: >= +105m, 5s calm / 3s gust; #38 pines & #46 walls shelter!)
        if sole >= EAST_WIND_START_Y {
            let gust = self.east_wind_gust_strength();
            if gust > 0.05 && !self.is_sheltered_from_east_wind(hero.x, sole, hero.z) {
                hero.vx += gust * 5.2 * dt;
                hero.vz -= gust * 2.1 * dt;
            }
        }

        // 6. Proximity prompts for press-A natural mechanisms (+ Jump-Bump knocks upright shortcut logs!)
        self.near_kick_log = None;
        for (i, &(lx, ly, lz)) in ws.east_shortcut_logs.iter().enumerate() {
            let d = (hero.x - lx).hypot(hero.z - lz);
            if !self.east_log_kicked[i] && d < 2.4 && (sole - ly).abs() < 2.2 {
                self.near_kick_log = Some(i);
                if d < 1.95 && (hero.is_jump_bumping() || hero.height > 0.14) {
                    self.east_log_kicked[i] = true;
                    ev.shortcut_unlocked = true;
                    self.bursts.push(Burst { kind: BurstKind::Dust, pos: [lx, ly + 0.5, lz], age: 0.0 });
                    play(Sfx::LogSeesaw);
                }
            }
        }
        self.near_west_wedge = !self.west_wedge_flipped
            && (hero.x - ws.west_wedge_pos.0).hypot(hero.z - ws.west_wedge_pos.1) < 2.6;
        self.near_east_wedge = !self.east_wedge_flipped
            && (hero.x - ws.east_wedge_pos.0).hypot(hero.z - ws.east_wedge_pos.1) < 2.6
            && (sole - terrain(ws.east_wedge_pos.0, ws.east_wedge_pos.1)).abs() < 2.2;
        self.near_west_debris = !self.west_wheel_debris_cleared
            && (hero.x - ws.west_wheel_debris_pos.0).hypot(hero.z - ws.west_wheel_debris_pos.1) < 2.4;
        self.near_west_sluice = !self.west_sluice_opened
            && (hero.x - ws.west_sluice_pos.0).hypot(hero.z - ws.west_sluice_pos.1) < 2.4;
        self.near_nw_sluice = !self.nw_sluice_opened
            && (hero.x - ws.nw_sluice_pos.0).hypot(hero.z - ws.nw_sluice_pos.1) < 2.6;
        let pool_dist = (hero.x - SANCTUARY_POOL.0).hypot(hero.z - SANCTUARY_POOL.1);
        self.near_mother_blessing = self.water_mother_awakened
            && !self.water_blessing_received
            && pool_dist < CURB_RADIUS + 2.6;

        // 7. West Creek Dual Alternating Ferry Vine Rafts (#2) + Deep-Water Buoyant Return
        //    Raft 0 shuttles East Wooden Dock <-> Mid-Creek Transfer Reef;
        //    Raft 1 shuttles Mid-Creek Transfer Reef <-> West Bank Landing Stone.
        const RAFT_SPEED: f32 = 4.8;
        const RAFT_DOCK_PAUSE: f32 = 1.85;
        let mut on_any_raft = false;
        for raft in &mut self.rafts {
            let hero_riding = (hero.x - raft.x).abs() < 1.75 && (hero.z - raft.z).abs() < 1.40 && hero.height < 0.22;
            if hero_riding {
                on_any_raft = true;
                // Only shorten dock wait when Hero FRESHLY boards a waiting ferry — never when just arriving!
                if !raft.had_rider && raft.pause > 0.35 {
                    raft.pause = 0.35;
                }
            }
            raft.had_rider = hero_riding;
            let prev_x = raft.x;
            let prev_z = raft.z;
            if raft.pause > 0.0 {
                raft.pause = (raft.pause - dt).max(0.0);
            } else {
                let seg_len = (raft.end.0 - raft.start.0).hypot(raft.end.1 - raft.start.1).max(0.1);
                // Smooth ease near either pier so boarding & stepping off feels calm and natural.
                let edge_ease = (0.45 + 0.55 * (raft.u * PI).sin().max(0.0).sqrt()).clamp(0.45, 1.0);
                let du = (RAFT_SPEED * edge_ease / seg_len) * dt * raft.dir;
                raft.u = (raft.u + du).clamp(0.0, 1.0);
                if raft.u <= 0.0 {
                    raft.u = 0.0;
                    raft.dir = 1.0;
                    raft.pause = RAFT_DOCK_PAUSE;
                } else if raft.u >= 1.0 {
                    raft.u = 1.0;
                    raft.dir = -1.0;
                    raft.pause = RAFT_DOCK_PAUSE;
                }
            }
            raft.x = raft.start.0 + (raft.end.0 - raft.start.0) * raft.u;
            raft.z = raft.start.1 + (raft.end.1 - raft.start.1) * raft.u;
            if hero_riding {
                hero.x += raft.x - prev_x;
                hero.z += raft.z - prev_z;
            }
        }
        // Track last safe dry dock/reef/bank near West Creek; splash into deep channel gently buoys Origin Ink back!
        let creek_sdf = ws.water_bodies[1].sdf(hero.x, hero.z);
        if !on_any_raft && hero.height <= 0.08 && creek_sdf < 6.5 && sole >= CREEK_WATER_LEVEL + 0.06 {
            self.last_creek_safe = [hero.x, sole, hero.z];
        }
        let on_dry_shore = (hero.x > -46.1 && hero.z < 19.2)
            || (hero.x < -89.2 && hero.z > 26.2)
            || (hero.x + 64.6).hypot(hero.z - 25.6) < 1.35;
        if hero.form != Form::Water
            && !on_any_raft
            && !on_dry_shore
            && creek_sdf < -0.25
            && sole <= CREEK_WATER_LEVEL + 0.04
        {
            self.creek_sink_secs += dt;
            if self.creek_sink_secs >= 0.28 {
                self.creek_sink_secs = 0.0;
                self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [hero.x, CREEK_WATER_LEVEL + 0.15, hero.z], age: 0.0 });
                let [sx, sy, sz] = self.last_creek_safe;
                hero.x = sx;
                hero.z = sz;
                hero.vx = 0.0;
                hero.vz = 0.0;
                hero.base_floor_y = scene().floor_below(sx, sz, sy + 0.8, self.unlocked_platforms).0;
                hero.deck_floor = crate::wpe::static_deck_floor(sx, sz, hero.base_floor_y);
                hero.height = 0.24;
                hero.vy = 4.4;
                hero.jumps = 2;
                hero.splash = 1.0;
                play(Sfx::WaterDrop);
            }
        } else {
            self.creek_sink_secs = 0.0;
        }

        // 8. West Lever Log -> 60m Boulder Run -> Bramble (#3) & Dual-Gate Waterwheel (#4)
        let lean = if self.west_wedge_flipped { LEVER_TILT } else { -LEVER_TILT };
        self.west_wedge_tilt += (lean - self.west_wedge_tilt) * (1.0 - (-11.0 * dt).exp());
        let roll = self.west_boulder.step(dt);
        let stone = [self.west_boulder.x, self.west_boulder.y, self.west_boulder.z];
        let in_earshot = (hero.x - stone[0]).hypot(hero.z - stone[2]) < 36.0;
        if self.west_boulder.phase == BoulderPhase::Rolling {
            self.west_rumble -= dt;
            if self.west_rumble <= 0.0 && in_earshot {
                self.west_rumble = 0.85;
                play(Sfx::StoneRoll);
            }
        }
        ev.west_boulder_nearing = roll.nearing;
        if roll.thud {
            self.bursts.push(Burst { kind: BurstKind::Dust, pos: stone, age: 0.0 });
            if in_earshot {
                play(Sfx::EarthThud);
            }
        }
        if roll.smashed_bramble {
            self.smash_bramble();
            ev.west_bramble_just_smashed = true;
            play(Sfx::ObstacleSmash);
        }
        if self.west_boulder.shove(hero, sole) {
            play(Sfx::BurrBudBump);
        }
        // Dual-gate waterwheel activation (#4): debris cleared + sluice opened!
        if !self.west_waterwheel_active && self.west_wheel_debris_cleared && self.west_sluice_opened {
            self.west_waterwheel_active = true;
            ev.west_waterwheel_just_activated = true;
            ev.shortcut_unlocked = true;
            play(Sfx::SluiceOpen);
        }
        if self.west_waterwheel_active {
            self.west_waterwheel_spin += dt * works::WHEEL_SPEED * self.works.wheel;
        }

        // 9. West 20s Timed 8-Ring Dewdrop Dash (#5★):
        //    Jumping through Ring 0 starts the top-center countdown and blooms Rings 1..=8 along the South Loop
        //    straight to the Scenic Lookout Nook. All 8 rings must be jumped before time runs out, or the rings
        //    reset and Crown Sprite #5★ stays locked and hidden.
        if !self.west_rings_completed {
            let start_pos = self.west_ring_start_world_pos();
            if !self.west_rings_active
                && self.west_rings_fail_flash <= 0.0
                && Self::hero_jumped_through_ring(hero, sole, start_pos)
            {
                self.west_rings_active = true;
                self.west_rings_timer = WEST_RINGS_DURATION;
                self.west_rings_passed = 0;
                self.west_rings_fail_flash = 0.0;
                self.west_rings_win_flash = 0.0;
                self.west_rings_pass_pulse = 1.0;
                play(Sfx::TrialGate);
            }
            if self.west_rings_active {
                self.west_rings_timer = (self.west_rings_timer - dt).max(0.0);
                let ridx = self.west_rings_passed as usize;
                if ridx < ws.west_rings.len() && self.west_rings_timer > 0.0 {
                    let ring_pos = self.west_ring_world_pos(ridx);
                    if Self::hero_jumped_through_ring(hero, sole, ring_pos) {
                        self.west_rings_passed += 1;
                        self.west_rings_pass_pulse = 1.0;
                        play(Sfx::TrialGate);
                        if self.west_rings_passed as usize >= ws.west_rings.len() {
                            self.west_rings_completed = true;
                            self.west_rings_active = false;
                            self.west_rings_win_flash = 0.95;
                            ev.west_rings_just_completed = true;
                            let sp = ws.sprites[4];
                            self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [sp.x, sp.y_hint + 0.45, sp.z], age: 0.0 });
                            play(Sfx::LearnChord);
                        }
                    }
                }
                if self.west_rings_timer <= 0.0 && !self.west_rings_completed {
                    // Countdown expired before all rings were jumped: reset all rings & keep #5★ locked!
                    self.west_rings_active = false;
                    self.west_rings_passed = 0;
                    self.west_rings_timer = 0.0;
                    self.west_rings_fail_flash = 0.95;
                    play(Sfx::SwitchElem);
                }
            }
        }

        // 10. Mossy Shell-Beetles (#31, all wings including East Mountain):
        //     - Actively chase Hero when in sight; if Hero fails to jump-bump/headbutt them, they grab
        //       Hero onto their back and physically scurry Hero back along the trail (NO fog transition!)
        //       to the local segment entrance, pop Hero gently onto their feet, and trot back home.
        //     - Airborne stomp, downward dive, or upward jump headbutt stuns them belly-up (`flip -> 1`)
        //       for 4.5s before they flip back upright and resume chasing; while stunned Hero can safely
        //       pass or kick the shell (billiard chimes / cracked wall / clear narrow mountain lanes).
        for idx in 0..self.beetles.len() {
            let mut b = self.beetles[idx];
            b.cooldown = (b.cooldown - dt).max(0.0);
            let unlocked = self.unlocked_platforms;
            let cage_blocks = !self.nw_cage_broken;
            let (arena_id, home, cur_y) = (b.arena_id, (b.home_x, b.home_z), terrain(b.x, b.z));
            let cur_home_d = (b.x - home.0).hypot(b.z - home.1);
            let clamp_beetle = |nx: f32, nz: f32| -> Option<(f32, f32)> {
                if arena_id == 1 {
                    let rim = BOWL_RADIUS - SHELL_RADIUS;
                    let (rx, rz) = (nx - BOWL_CENTER.0, nz - BOWL_CENTER.1);
                    let r = rx.hypot(rz);
                    let (mut cx, mut cz) = if r > rim {
                        (BOWL_CENTER.0 + rx / r * rim, BOWL_CENTER.1 + rz / r * rim)
                    } else {
                        (nx, nz)
                    };
                    if cage_blocks {
                        let (dx, dz) = (cx - ws.nw_cage_pos.0, cz - ws.nw_cage_pos.1);
                        let d = dx.hypot(dz).max(0.001);
                        let keep = CAGE_RADIUS + SHELL_RADIUS;
                        if d < keep {
                            (cx, cz) = (ws.nw_cage_pos.0 + dx / d * keep, ws.nw_cage_pos.1 + dz / d * keep);
                        }
                    }
                    Some((cx, cz))
                } else {
                    let next_home_d = (nx - home.0).hypot(nz - home.1);
                    // Never block a beetle that is walking back closer to home from beyond its leash.
                    if next_home_d > BEETLE_LEASH && next_home_d >= cur_home_d {
                        return None;
                    }
                    if ws.playable_corridor_clearance(nx, nz, unlocked) > 0.18 {
                        return None;
                    }
                    if (terrain(nx, nz) - cur_y).abs() > 0.75 {
                        return None;
                    }
                    Some((nx, nz))
                }
            };

            let by = cur_y;
            let dist_before = (hero.x - b.x).hypot(hero.z - b.z);
            let dy_before = (sole - by).abs();
            let hero_targetable =
                self.grabbed_by.is_none() && self.spore_grabbing.is_none() && self.grab_grace <= 0.0;

            if matches!(b.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning) && b.recoil != [0.0; 2] {
                if let Some(at) = clamp_beetle(b.x + b.recoil[0] * dt, b.z + b.recoil[1] * dt) {
                    (b.x, b.z) = at;
                }
                let fade = (-7.0 * dt).exp();
                b.recoil = b.recoil.map(|v| if v.abs() < 0.05 { 0.0 } else { v * fade });
            } else {
                b.recoil = [0.0; 2];
            }

            match b.mode {
                BeetleMode::Patrol => {
                    if hero_targetable && dist_before < BEETLE_AGGRO_RANGE && dy_before < BEETLE_AGGRO_DY {
                        b.mode = BeetleMode::Chase;
                    } else {
                        critters::patrol(&mut b, dt);
                    }
                }
                BeetleMode::Chase => {
                    if !hero_targetable
                        || dist_before > BEETLE_ESCAPE_RANGE
                        || dy_before > 4.0
                        || (b.x - home.0).hypot(b.z - home.1) > BEETLE_LEASH - 0.3
                    {
                        b.charge_timer = 0.0;
                        b.mode = BeetleMode::Returning;
                    } else if b.kind == BeetleKind::FrostCharger {
                        // Frost-Charger Beetle telegraphs for 0.45s with snow dust before rushing fast!
                        if b.charge_timer < 0.45 {
                            b.charge_timer += dt;
                            let want = (hero.z - b.z).atan2(hero.x - b.x);
                            b.yaw = turned_towards(b.yaw, want, 1.0 - (-10.0 * dt).exp());
                            if b.charge_timer >= 0.45 {
                                self.bursts.push(Burst { kind: BurstKind::Dust, pos: [b.x, cur_y + 0.25, b.z], age: 0.0 });
                                play(Sfx::SprintBurst);
                            }
                        } else {
                            critters::move_towards(&mut b, (hero.x, hero.z), 5.6, dt, &clamp_beetle);
                        }
                    } else {
                        critters::move_towards(&mut b, (hero.x, hero.z), BEETLE_CHASE_SPEED, dt, &clamp_beetle);
                    }
                }
                BeetleMode::Returning => {
                    if b.cooldown <= 0.0
                        && hero_targetable
                        && dist_before < BEETLE_AGGRO_RANGE * 0.85
                        && dy_before < BEETLE_AGGRO_DY
                    {
                        self.return_routes[idx].clear();
                        b.mode = BeetleMode::Chase;
                    } else if !self.return_routes[idx].is_empty() {
                        while let Some(&wp) = self.return_routes[idx].last() {
                            if (b.x - wp.0).hypot(b.z - wp.1) < 0.85 {
                                self.return_routes[idx].pop();
                            } else {
                                break;
                            }
                        }
                        if let Some(&wp) = self.return_routes[idx].last() {
                            critters::move_towards(&mut b, wp, BEETLE_RETURN_SPEED * 1.45, dt, &|nx, nz| Some((nx, nz)));
                        } else {
                            b.mode = BeetleMode::Patrol;
                        }
                    } else if (b.x - home.0).hypot(b.z - home.1) < 0.75 {
                        (b.x, b.z, b.vx, b.vz) = (home.0, home.1, 0.0, 0.0);
                        b.mode = BeetleMode::Patrol;
                    } else if !critters::move_towards(&mut b, home, BEETLE_RETURN_SPEED, dt, &clamp_beetle) {
                        b.mode = BeetleMode::Patrol;
                    }
                }
                BeetleMode::Carrying => {
                    b.carry_timer += dt;
                    self.carry_dust_cd = (self.carry_dust_cd - dt).max(0.0);
                    let mut arrived = false;
                    if !self.carry_route.is_empty() {
                        while self.carry_route_at + 1 < self.carry_route.len()
                            && (b.x - self.carry_route[self.carry_route_at].0)
                                .hypot(b.z - self.carry_route[self.carry_route_at].1)
                                < 0.85
                        {
                            self.carry_route_at += 1;
                        }
                        let goal = self.carry_route[self.carry_route_at];
                        critters::move_towards(&mut b, goal, self.carry_speed, dt, &|nx, nz| Some((nx, nz)));
                        let last = *self.carry_route.last().unwrap();
                        if (b.x - last.0).hypot(b.z - last.1) < 0.90 {
                            arrived = true;
                        }
                    } else {
                        let goal = (b.x + b.carry_dir[0] * 3.0, b.z + b.carry_dir[1] * 3.0);
                        critters::move_towards(&mut b, goal, BEETLE_CARRY_SPEED_MIN, dt, &clamp_beetle);
                        if b.carry_timer >= 1.25 {
                            arrived = true;
                        }
                    }
                    if self.carry_dust_cd <= 0.0 {
                        self.carry_dust_cd = 0.24;
                        self.bursts.push(Burst {
                            kind: BurstKind::Dust,
                            pos: [b.x, terrain(b.x, b.z) + 0.15, b.z],
                            age: 0.0,
                        });
                    }
                    // Hoist Hero visibly onto the beetle's back while it scurries along the trail!
                    let ground = terrain(b.x, b.z);
                    hero.x = b.x;
                    hero.z = b.z;
                    hero.vx = 0.0;
                    hero.vz = 0.0;
                    hero.vy = 0.0;
                    hero.base_floor_y = ground;
                    hero.deck_floor = crate::wpe::static_deck_floor(b.x, b.z, ground);
                    hero.height = (ground + SHELL_TOP + 0.08 - hero.floor()).max(0.55);
                    hero.squish = 0.35 * (b.carry_timer * 18.0).sin().abs();

                    if arrived || b.carry_timer >= BEETLE_CARRY_MAX_SECS {
                        // Drop Hero right here cleanly — ZERO fog/cloud transition!
                        hero.height = 0.18;
                        hero.vy = 4.2;
                        hero.vx = 0.0;
                        hero.vz = 0.0;
                        hero.jumps = 2;
                        hero.squish = 0.45;
                        self.grabbed_by = None;
                        self.grab_grace = BEETLE_GRAB_GRACE;
                        b.cooldown = 1.8;
                        b.mode = BeetleMode::Returning;
                        // Save reversed trail waypoints (stack: pop from back) so beetle trots back home cleanly.
                        let mut ret = Vec::with_capacity(self.carry_route_at + 2);
                        ret.push(home);
                        for &pt in self.carry_route.iter().take(self.carry_route_at + 1) {
                            ret.push(pt);
                        }
                        self.return_routes[idx] = ret;
                        self.carry_route.clear();
                        self.carry_route_at = 0;
                        self.bursts.push(Burst {
                            kind: BurstKind::Dust,
                            pos: [hero.x, ground + 0.28, hero.z],
                            age: 0.0,
                        });
                        play(Sfx::BeetleGrab);
                    }
                }
                BeetleMode::ShellIdle | BeetleMode::ShellSliding => {}
            }

            let dist = (hero.x - b.x).hypot(hero.z - b.z);
            let over = sole - terrain(b.x, b.z);
            let (under, beside) = (b.is_under(dist, over), b.is_beside(dist, over, hero.radius()));
            // Stun trigger: airborne stomp, downward dive/jump-bump, OR rising jump headbutt from below/side!
            let headbutt = dist < SHELL_RADIUS + hero.radius() + 0.12
                && over < SHELL_TOP + 0.18
                && hero.height > 0.03
                && hero.vy > 0.15;
            let airborne_bump = (under && over > 0.14 && hero.vy <= 2.4)
                || headbutt
                || ((under || beside) && hero.is_jump_bumping());

            b.bounce_age = (b.bounce_age + dt).min(5.0);
            match b.mode {
                BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning => {
                    if b.cooldown <= 0.0 && (under || beside || headbutt) {
                        if airborne_bump {
                            b.mode = BeetleMode::ShellIdle;
                            b.vx = 0.0;
                            b.vz = 0.0;
                            b.cooldown = 0.35;
                            b.stun_timer = BEETLE_STUN_SECS;
                            b.charge_timer = 0.0;
                            b.bowling_combo = 0;
                            self.return_routes[idx].clear();
                            if b.kind == BeetleKind::FungusBack {
                                // Fungus-Back Beetle doubles as a living mobile bounce mushroom!
                                b.bounce_age = 0.0;
                                hero.bump_rebound(11.2);
                                hero.jumps = 2;
                                self.bursts.push(Burst {
                                    kind: BurstKind::Droplets,
                                    pos: [b.x, terrain(b.x, b.z) + 0.65, b.z],
                                    age: 0.0,
                                });
                                play(Sfx::SquishBoing);
                            } else {
                                hero.bump_rebound(6.4);
                                hero.jumps = 2;
                                self.bursts.push(Burst {
                                    kind: BurstKind::Dust,
                                    pos: [b.x, terrain(b.x, b.z) + 0.4, b.z],
                                    age: 0.0,
                                });
                                play(Sfx::BeetleStun);
                            }
                        } else if hero_targetable && beside {
                            // Grounded Hero failed to bump the beetle -> grabbed and physically carried back!
                            b.mode = BeetleMode::Carrying;
                            b.carry_timer = 0.0;
                            b.vx = 0.0;
                            b.vz = 0.0;
                            self.return_routes[idx].clear();
                            let dest = local_capture_checkpoint(&b);
                            let (cdx, cdz) = (dest[0] - b.x, dest[2] - b.z);
                            let clen = cdx.hypot(cdz).max(0.001);
                            b.carry_dir = [cdx / clen, cdz / clen];
                            let route = crate::world_spec::nav::walk_route(
                                (b.x, b.z),
                                (dest[0], dest[2]),
                                unlocked,
                                1.4,
                            )
                            .unwrap_or_default();
                            let path_len: f32 = route
                                .windows(2)
                                .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
                                .sum();
                            self.carry_speed = (path_len / BEETLE_CARRY_TARGET_SECS)
                                .clamp(BEETLE_CARRY_SPEED_MIN, BEETLE_CARRY_SPEED_MAX);
                            self.carry_route = route;
                            self.carry_route_at = 0;
                            self.carry_dust_cd = 0.0;
                            self.grabbed_by = Some(idx);
                            self.bursts.push(Burst {
                                kind: BurstKind::Dust,
                                pos: [hero.x, sole + 0.3, hero.z],
                                age: 0.0,
                            });
                            play(Sfx::BeetleGrab);
                        }
                    }
                }
                BeetleMode::ShellIdle => {
                    b.stun_timer = (b.stun_timer - dt).max(0.0);
                    if b.stun_timer <= 0.0 {
                        // Flips back upright first, then immediately resumes chasing if Hero is nearby!
                        if b.flip <= 0.08 {
                            b.flip = 0.0;
                            b.cooldown = 0.25;
                            b.mode = if hero_targetable && dist < BEETLE_AGGRO_RANGE && over.abs() < BEETLE_AGGRO_DY {
                                BeetleMode::Chase
                            } else {
                                BeetleMode::Returning
                            };
                            play(Sfx::BeetleStun);
                        }
                    } else if b.cooldown <= 0.0 && (under || beside) {
                        // Safe while stunned: touching it kicks the upside-down shell away!
                        let dx = b.x - hero.x;
                        let dz = b.z - hero.z;
                        let len = dx.hypot(dz).max(0.01);
                        let kick_speed = if b.kind == BeetleKind::FrostCharger { 16.0 } else { 13.5 };
                        b.vx = (dx / len) * kick_speed;
                        b.vz = (dz / len) * kick_speed;
                        b.mode = BeetleMode::ShellSliding;
                        b.bowling_combo = 0;
                        b.cooldown = 0.30;
                        play(Sfx::BeetleKick);
                    }
                }
                BeetleMode::ShellSliding => {
                    critters::slide(&mut b, dt);
                    // Hero stands in its way, unless he is in the air over it.
                    if self.grabbed_by.is_none() {
                        let mut him = Mover { class: DynamicClass::Hero, x: hero.x, z: hero.z, y: sole, vx: hero.vx, vz: hero.vz, radius: hero.radius() + 0.03, height: 1.0 };
                        let mut shell = b.mover();
                        if wpe::contact(&mut shell, &mut him, dt).is_some() {
                            b.follow(&shell);
                            (hero.vx, hero.vz) = (him.vx, him.vz);
                            hero.impact = hero.impact.max(0.6);
                            play(Sfx::BeetleKick);
                        }
                    }
                    b.vx *= (-wpe::SHELL_DRAG * dt).exp();
                    b.vz *= (-wpe::SHELL_DRAG * dt).exp();
                    if b.arena_id == 1 {
                        // Sunken bowl: shells curve back off the round rim.
                        let rim = BOWL_RADIUS - SHELL_RADIUS;
                        let rx = b.x - BOWL_CENTER.0;
                        let rz = b.z - BOWL_CENTER.1;
                        let r = rx.hypot(rz);
                        if r > rim {
                            (b.x, b.z) = (BOWL_CENTER.0 + rx / r * rim, BOWL_CENTER.1 + rz / r * rim);
                            if rebound(&mut b, (-rx / r, -rz / r)) {
                                play(Sfx::BeetleKick);
                            }
                        }
                        // So do the chimes, and the cage as long as it stands.
                        let cage = (!self.nw_cage_broken).then_some((ws.nw_cage_pos, CAGE_RADIUS));
                        for (post, r) in ws.nw_chime_pos.map(|p| (p, CHIME_POST)).into_iter().chain(cage) {
                            if ricochet_off_post(&mut b, post, r + SHELL_RADIUS) {
                                play(Sfx::BeetleKick);
                            }
                        }
                    } else if ricochet_off_lane(&mut b, self.unlocked_platforms) {
                        play(Sfx::BeetleKick);
                    }
                    if !self.nw_wall_broken
                        && (b.x - ws.nw_cracked_wall_pos.0).hypot(b.z - ws.nw_cracked_wall_pos.1) < 2.6
                    {
                        self.nw_wall_broken = true;
                        ev.nw_wall_just_smashed = true;
                        let (x, z) = ws.nw_cracked_wall_pos;
                        self.bursts.push(Burst { kind: BurstKind::Rubble, pos: [x, terrain(x, z) + 0.8, z], age: 0.0 });
                        play(Sfx::ObstacleSmash);
                    }
                    for ci in 0..2 {
                        let (cx, cz) = ws.nw_chime_pos[ci];
                        if !self.nw_cage_broken && !self.nw_chimes_rung[ci] && (b.x - cx).hypot(b.z - cz) < CHIME_REACH {
                            self.nw_chimes_rung[ci] = true;
                            self.nw_chime_window = CHIME_WINDOW;
                            self.bursts.push(Burst { kind: BurstKind::Chime, pos: [cx, terrain(cx, cz) + 1.1, cz], age: 0.0 });
                            play(Sfx::StandingStone);
                            // Resonant double-chime shockwave shatters Cracked Stone Cage (#37)!
                            if self.nw_chimes_rung[0] && self.nw_chimes_rung[1] && !self.nw_cage_broken {
                                self.smash_cage();
                                ev.nw_cage_just_smashed = true;
                                play(Sfx::ObstacleSmash);
                            }
                        }
                    }
                    // Shell Bowling: sliding shells smash East cracked rock & ice-sealed piles!
                    let speed_now = b.vx.hypot(b.vz);
                    for pile in &mut self.east_smash_piles {
                        if !pile.smashed && (b.x - pile.x).hypot(b.z - pile.z) < 1.85 {
                            let can_break = !pile.icy || b.kind == BeetleKind::FrostCharger || speed_now >= 10.5;
                            if can_break {
                                pile.smashed = true;
                                self.bursts.push(Burst { kind: BurstKind::Rubble, pos: [pile.x, pile.y + 0.6, pile.z], age: 0.0 });
                                self.bursts.push(Burst { kind: BurstKind::Dust, pos: [pile.x, pile.y + 0.3, pile.z], age: 0.0 });
                                ev.bonus_motes.push((6, [pile.x, pile.y + 0.5, pile.z]));
                                play(Sfx::ObstacleSmash);
                            }
                        }
                    }
                    // Shell Bowling: sliding shells smash East Stone Gates wide open!
                    for gate in &mut self.east_stone_gates {
                        if !gate.smashed
                            && (b.x - gate.x).hypot(b.z - gate.z) < 2.25
                            && (terrain(b.x, b.z) - gate.y).abs() < 3.4
                        {
                            gate.smashed = true;
                            self.bursts.push(Burst { kind: BurstKind::Rubble, pos: [gate.x, gate.y + 1.0, gate.z], age: 0.0 });
                            self.bursts.push(Burst { kind: BurstKind::Dust, pos: [gate.x, gate.y + 0.5, gate.z], age: 0.0 });
                            self.bursts.push(Burst { kind: BurstKind::Chime, pos: [gate.x, gate.y + 1.3, gate.z], age: 0.0 });
                            ev.bonus_motes.push((6, [gate.x, gate.y + 1.0, gate.z]));
                            play(Sfx::ObstacleSmash);
                        }
                    }
                    if speed_now < 1.2 {
                        b.mode = BeetleMode::ShellIdle;
                        b.stun_timer = BEETLE_SLIDE_REST_STUN;
                        b.vx = 0.0;
                        b.vz = 0.0;
                    }
                }
                BeetleMode::Carrying => {}
            }
            critters::tuck(&mut b, dist, dt);
            self.beetles[idx] = b;
        }

        // 10b. Beetles meet. What that does to them is up to `wpe::contact`; here follows who lies on its back after it,
        //      and what Shell Bowling pays.
        for i in 0..self.beetles.len() {
            for j in i + 1..self.beetles.len() {
                let (a, b) = (self.beetles[i], self.beetles[j]);
                if [a.mode, b.mode].contains(&BeetleMode::Carrying) {
                    continue;
                }
                let (mut ma, mut mb) = (a.mover(), b.mover());
                let met = wpe::contact(&mut ma, &mut mb, dt);
                let slide = [a.mode, b.mode].map(|m| m == BeetleMode::ShellSliding);
                if slide == [false; 2] {
                    for (k, m) in [(i, &ma), (j, &mb)] {
                        let bk = &mut self.beetles[k];
                        let stays = match bk.arena_id {
                            1 => (m.x - BOWL_CENTER.0).hypot(m.z - BOWL_CENTER.1) < BOWL_RADIUS - SHELL_RADIUS,
                            _ => ws.playable_corridor_clearance(m.x, m.z, self.unlocked_platforms) <= 0.18,
                        };
                        if stays {
                            (bk.x, bk.z) = (m.x, m.z);
                        }
                        if met.is_some() && bk.mode != BeetleMode::ShellIdle {
                            bk.recoil = [m.vx, m.vz];
                        }
                    }
                    if met.is_some() {
                        play(Sfx::BurrBudBump);
                    }
                    continue;
                }
                self.beetles[i].follow(&ma);
                self.beetles[j].follow(&mb);
                let Some(impact) = met else { continue };
                let (x, z) = (a.x + impact.n.0 * SHELL_RADIUS, a.z + impact.n.1 * SHELL_RADIUS);
                let gy = terrain(x, z);
                self.bursts.push(Burst { kind: BurstKind::Dust, pos: [x, gy + 0.4, z], age: 0.0 });
                play(Sfx::BeetleKick);
                if slide == [true; 2] {
                    continue;
                }
                let (shell, other) = if slide[0] { (i, j) } else { (j, i) };
                let combo = (self.beetles[shell].bowling_combo + 1).min(12);
                self.beetles[shell].bowling_combo = combo;
                let o = &mut self.beetles[other];
                (o.mode, o.tucked, o.flip) = (BeetleMode::ShellSliding, 1.0, 1.0);
                (o.cooldown, o.bowling_combo) = (0.25, combo);
                let (x, z) = (o.x, o.z);
                self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [x, gy + 0.6, z], age: 0.0 });
                ev.bonus_motes.push((4, [x, gy + 0.5, z]));
                play(Sfx::Droplet(combo.min(14)));
            }
        }

        // 10c. East Mountain Spiky Pinecone Rollers (#66): continuous downhill roll -> burrow -> sprout at top!
        for pc in &mut self.pinecones {
            pc.cooldown = (pc.cooldown - dt).max(0.0);
            pc.dust_cd = (pc.dust_cd - dt).max(0.0);
            let run_len = (pc.end.0 - pc.start.0).hypot(pc.end.2 - pc.start.2).max(2.0);
            match pc.mode {
                PineconeMode::Rolling => {
                    pc.scale = 1.0;
                    pc.u += (pc.speed / run_len) * dt;
                    pc.roll_angle += (pc.speed / 0.44) * dt;
                    if pc.u >= 1.0 {
                        pc.u = 1.0;
                        pc.mode = PineconeMode::Burrowing;
                        pc.timer = 0.42;
                    }
                    pc.x = pc.start.0 + (pc.end.0 - pc.start.0) * pc.u;
                    pc.z = pc.start.2 + (pc.end.2 - pc.start.2) * pc.u;
                    pc.y = terrain(pc.x, pc.z);
                    if pc.dust_cd <= 0.0 && (hero.x - pc.x).hypot(hero.z - pc.z) < 20.0 {
                        pc.dust_cd = 0.45;
                        self.bursts.push(Burst { kind: BurstKind::Dust, pos: [pc.x, pc.y + 0.12, pc.z], age: 0.0 });
                    }
                }
                PineconeMode::Stunned => {
                    pc.timer -= dt;
                    if pc.timer <= 0.0 {
                        pc.mode = PineconeMode::Rolling;
                    }
                }
                PineconeMode::Burrowing => {
                    pc.timer -= dt;
                    pc.scale = (pc.timer / 0.42).clamp(0.02, 1.0);
                    if pc.timer <= 0.0 {
                        pc.scale = 0.02;
                        pc.mode = PineconeMode::Hidden;
                        pc.timer = 0.35;
                    }
                }
                PineconeMode::Hidden => {
                    pc.timer -= dt;
                    if pc.timer <= 0.0 {
                        pc.u = 0.0;
                        pc.x = pc.start.0;
                        pc.z = pc.start.2;
                        pc.y = terrain(pc.x, pc.z);
                        pc.scale = 0.02;
                        pc.mode = PineconeMode::Emerging;
                        pc.timer = 0.42;
                    }
                }
                PineconeMode::Emerging => {
                    pc.timer -= dt;
                    pc.scale = (1.0 - pc.timer / 0.42).clamp(0.02, 1.0);
                    if pc.timer <= 0.0 {
                        pc.scale = 1.0;
                        pc.mode = PineconeMode::Rolling;
                    }
                }
            }
            if matches!(pc.mode, PineconeMode::Rolling | PineconeMode::Stunned) {
                // Sliding beetle shell smashes Pinecone Roller into woody splinters + 5 bonus motes!
                let hit_by_shell = self
                    .beetles
                    .iter()
                    .any(|b| b.mode == BeetleMode::ShellSliding && (b.x - pc.x).hypot(b.z - pc.z) < 1.05);
                if hit_by_shell {
                    pc.mode = PineconeMode::Burrowing;
                    pc.timer = 0.30;
                    self.bursts.push(Burst { kind: BurstKind::Splinters, pos: [pc.x, pc.y + 0.5, pc.z], age: 0.0 });
                    ev.bonus_motes.push((5, [pc.x, pc.y + 0.5, pc.z]));
                    play(Sfx::ObstacleSmash);
                    continue;
                }
                let dist = (hero.x - pc.x).hypot(hero.z - pc.z);
                let over = sole - pc.y;
                if pc.cooldown <= 0.0 && dist < 0.85 && over > -0.35 && over < 1.15 {
                    let stomped = over > 0.28 || hero.is_jump_bumping() || hero.height > 0.14;
                    if stomped {
                        pc.mode = PineconeMode::Stunned;
                        pc.timer = 3.5;
                        pc.cooldown = 0.35;
                        hero.bump_rebound(9.2);
                        hero.jumps = 2;
                        self.bursts.push(Burst { kind: BurstKind::Dust, pos: [pc.x, pc.y + 0.55, pc.z], age: 0.0 });
                        if !pc.rewarded {
                            pc.rewarded = true;
                            ev.bonus_motes.push((3, [pc.x, pc.y + 0.65, pc.z]));
                        }
                        play(Sfx::BeetleStun);
                    } else if pc.mode == PineconeMode::Rolling {
                        // Gentle playful knock-hop back (zero damage, zero trap!)
                        let away = dist.max(0.01);
                        hero.vx = ((hero.x - pc.x) / away) * 3.8;
                        hero.vz = ((hero.z - pc.z) / away) * 3.8;
                        hero.bump_rebound(4.0);
                        pc.cooldown = 0.55;
                        play(Sfx::BurrBudBump);
                    }
                }
            }
        }

        // 10d. East Mountain Wind-Puff Moss Toads (#67): Inhale -> Blow gust -> Stomp to squash & open 3.2s Updraft!
        for td in &mut self.wind_toads {
            td.cooldown = (td.cooldown - dt).max(0.0);
            td.updraft_timer = (td.updraft_timer - dt).max(0.0);
            let k_ease = 1.0 - (-11.0 * dt).exp();
            match td.phase {
                ToadPhase::Calm => {
                    td.puff += (0.0 - td.puff) * k_ease;
                    td.squash += (0.0 - td.squash) * k_ease;
                    td.timer -= dt;
                    if td.timer <= 0.0 {
                        td.phase = ToadPhase::Inhale;
                        td.timer = 0.95;
                    }
                }
                ToadPhase::Inhale => {
                    td.puff = (td.puff + dt / 0.85).min(1.0);
                    td.squash += (0.0 - td.squash) * k_ease;
                    td.timer -= dt;
                    if td.timer <= 0.0 {
                        td.phase = ToadPhase::Blow;
                        td.timer = 1.60;
                        if (hero.x - td.x).hypot(hero.z - td.z) < 16.0 {
                            play(Sfx::SprintBurst);
                        }
                    }
                }
                ToadPhase::Blow => {
                    let target_puff = (0.72 + 0.16 * (self.timer * 14.0).sin()).clamp(0.0, 1.0);
                    td.puff += (target_puff - td.puff) * k_ease;
                    td.squash += (0.0 - td.squash) * k_ease;
                    td.timer -= dt;
                    // Push low Hero gently back along toad's facing cone (`7.5m` reach, jump right over it!).
                    let (fx, fz) = (td.yaw.cos(), td.yaw.sin());
                    let (dx, dz) = (hero.x - td.x, hero.z - td.z);
                    let along = dx * fx + dz * fz;
                    let aside = (-dx * fz + dz * fx).abs();
                    if (0.5..7.5).contains(&along) && aside < 1.55 && (sole - td.y).abs() < 1.55 && hero.height < 1.15 {
                        let falloff = 1.0 - (along / 7.5);
                        hero.vx += fx * 9.5 * falloff * dt;
                        hero.vz += fz * 9.5 * falloff * dt;
                    }
                    if td.timer <= 0.0 {
                        td.phase = ToadPhase::Calm;
                        td.timer = 2.20;
                    }
                }
                ToadPhase::Squashed => {
                    td.puff += (0.0 - td.puff) * k_ease;
                    td.squash += (1.0 - td.squash) * (1.0 - (-16.0 * dt).exp());
                    td.timer -= dt;
                    if td.timer <= 0.0 {
                        td.phase = ToadPhase::Calm;
                        td.timer = 1.80;
                    }
                }
            }
            let dist = (hero.x - td.x).hypot(hero.z - td.z);
            let over = sole - td.y;
            let hit_by_shell = td.phase != ToadPhase::Squashed
                && self.beetles.iter().any(|b| b.mode == BeetleMode::ShellSliding && (b.x - td.x).hypot(b.z - td.z) < 1.15);
            let stomped = td.cooldown <= 0.0
                && td.phase != ToadPhase::Squashed
                && dist < 0.98
                && over > 0.22
                && over < 1.35
                && hero.vy <= 2.4;
            if stomped || hit_by_shell {
                td.phase = ToadPhase::Squashed;
                td.timer = 3.2;
                td.updraft_timer = 3.2;
                td.cooldown = 0.35;
                if stomped {
                    hero.bump_rebound(11.4);
                    hero.jumps = 2;
                }
                self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [td.x, td.y + 0.65, td.z], age: 0.0 });
                if !td.rewarded {
                    td.rewarded = true;
                    ev.bonus_motes.push((3, [td.x, td.y + 1.1, td.z]));
                }
                play(Sfx::SporeBounce);
            } else if td.updraft_timer > 0.0 && td.cooldown <= 0.0 && dist < 1.45 && (-0.3..4.0).contains(&over) && hero.vy <= 3.6 {
                // Active rising Wind Updraft Column lifts Hero cleanly to aerial motes / overlook ledges!
                td.cooldown = 0.35;
                hero.bump_rebound(11.4);
                hero.jumps = 2;
                play(Sfx::SporeBounce);
            }
        }

        // 10e. East Smash Piles & Stone Gates collapse smoothly into ground once smashed; closed Stone Gates block Hero!
        for pile in &mut self.east_smash_piles {
            if pile.smashed && pile.sink < 1.0 {
                pile.sink = (pile.sink + dt / 0.60).min(1.0);
            }
        }
        for gate in &mut self.east_stone_gates {
            if gate.smashed {
                if gate.sink < 1.0 {
                    gate.sink = (gate.sink + dt / 0.60).min(1.0);
                }
            } else {
                // Solid stone door blocks passage across the full trail width until smashed by a kicked beetle shell.
                let dx = hero.x - gate.x;
                let dz = hero.z - gate.z;
                let along = dx * gate.dir_x + dz * gate.dir_z;
                let across = dx * gate.dir_z - dz * gate.dir_x;
                let half_thick = 0.72 + hero.radius();
                if across.abs() < 2.85 + hero.radius()
                    && along.abs() < half_thick
                    && sole > gate.y - 2.4
                    && sole < gate.y + 4.4
                {
                    let side = if along >= 0.0 { 1.0 } else { -1.0 };
                    let push = side * half_thick - along;
                    hero.x += gate.dir_x * push;
                    hero.z += gate.dir_z * push;
                    let vn = hero.vx * gate.dir_x + hero.vz * gate.dir_z;
                    if vn * side < 0.0 {
                        hero.vx -= vn * gate.dir_x;
                        hero.vz -= vn * gate.dir_z;
                    }
                }
            }
        }
        let east_lean = if self.east_wedge_flipped { LEVER_TILT } else { -LEVER_TILT };
        self.east_wedge_tilt += (east_lean - self.east_wedge_tilt) * (1.0 - (-11.0 * dt).exp());
        if self.east_wedge_flipped && self.east_boulder_u < 1.0 {
            let prev = self.east_boulder_pos();
            self.east_boulder_u = (self.east_boulder_u + dt / 2.85).min(1.0);
            let now = self.east_boulder_pos();
            let moved = (now.0 - prev.0).hypot(now.2 - prev.2);
            self.east_boulder_roll += moved / 0.72;
            self.east_boulder_rumble -= dt;
            if self.east_boulder_rumble <= 0.0 && (hero.x - now.0).hypot(hero.z - now.2) < 34.0 {
                self.east_boulder_rumble = 0.65;
                self.bursts.push(Burst { kind: BurstKind::Dust, pos: [now.0, now.1 + 0.15, now.2], age: 0.0 });
                play(Sfx::StoneRoll);
            }
            // Bowl any patrolling beetles along L02 into flying shells + smash L02 rock pile!
            for b in &mut self.beetles {
                if !matches!(b.mode, BeetleMode::ShellSliding | BeetleMode::Carrying)
                    && (b.x - now.0).hypot(b.z - now.2) < 2.0
                {
                    let dx = (now.0 - prev.0).signum();
                    let dz = (now.2 - prev.2).signum();
                    let len = dx.hypot(dz).max(0.01);
                    b.mode = BeetleMode::ShellSliding;
                    b.tucked = 1.0;
                    b.flip = 1.0;
                    b.vx = (dx / len) * 13.0;
                    b.vz = (dz / len) * 13.0;
                    b.cooldown = 0.35;
                    let gy = terrain(b.x, b.z);
                    self.bursts.push(Burst { kind: BurstKind::Dust, pos: [b.x, gy + 0.4, b.z], age: 0.0 });
                    ev.bonus_motes.push((4, [b.x, gy + 0.6, b.z]));
                    play(Sfx::BeetleKick);
                }
            }
            for pile in &mut self.east_smash_piles {
                if !pile.smashed && (pile.x - now.0).hypot(pile.z - now.2) < 2.2 {
                    pile.smashed = true;
                    self.bursts.push(Burst { kind: BurstKind::Rubble, pos: [pile.x, pile.y + 0.6, pile.z], age: 0.0 });
                    ev.bonus_motes.push((6, [pile.x, pile.y + 0.5, pile.z]));
                    play(Sfx::ObstacleSmash);
                }
            }
        }
        // East L02 Mountain Spring Lily Bounce Pad (once Burr-Bud #2 blooms in `east_bud_basin`!)
        self.east_spring_ring_age = (self.east_spring_ring_age + dt).min(3.0);
        if self.bud_bloomed[2] {
            let (bx, by, bz) = ws.east_bud_basin;
            let pad_y = terrain(bx, bz).max(by) + 0.42;
            let d = (hero.x - bx).hypot(hero.z - bz);
            let on_pad = d < 1.20 && sole >= pad_y - 0.45 && sole <= pad_y + 0.55 && hero.vy <= 1.2;
            if on_pad && !self.east_spring_pad.is_compressing() {
                self.east_spring_pad.begin_compress();
            }
            let early = self.east_spring_pad.is_compressing() && !on_pad && hero.vy > 2.2;
            if self.east_spring_pad.step(dt, early) && d < 1.35 {
                hero.bump_rebound(11.6);
                hero.jumps = 2;
                self.east_spring_ring_age = 0.0;
                play(Sfx::SquishBoing);
            }
        }
        if !self.nw_cage_broken {
            let (dx, dz) = (hero.x - ws.nw_cage_pos.0, hero.z - ws.nw_cage_pos.1);
            let (d, keep) = (dx.hypot(dz).max(0.01), CAGE_RADIUS + hero.radius());
            if d < keep {
                (hero.x, hero.z) = (ws.nw_cage_pos.0 + dx / d * keep, ws.nw_cage_pos.1 + dz / d * keep);
            }
        }

        // 11. NW Winding Silvergrass Hide-and-Seek (#7): tag the playful water wisp three times
        if self.nw_chase_stage < 3 {
            let was = [self.nw_wisp.x, self.nw_wisp.y, self.nw_wisp.z];
            let seen = self.nw_wisp.step(dt, (hero.x, sole, hero.z), hero.is_jump_bumping(), self.nw_chase_cooldown <= 0.0);
            if seen.tagged {
                self.nw_chase_stage = self.nw_wisp.stage;
                self.nw_chase_cooldown = 0.45;
                self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [was[0], was[1] + 0.4, was[2]], age: 0.0 });
                self.streak = Some(Streak { from: was, to: [self.nw_wisp.x, self.nw_wisp.y, self.nw_wisp.z], age: 0.0 });
                play(Sfx::NpcCheer);
            }
            (self.sprites[6].x, self.sprites[6].z) = (self.nw_wisp.x, self.nw_wisp.z);
        }
        self.age_bursts(dt);
        if let Some(streak) = &mut self.streak {
            streak.age += dt;
        }
        self.streak = self.streak.filter(|s| s.age < Streak::SECS);

        // 12. NW Hilltop 5-Tone Pentatonic Chime Pads (#9): standing on the centre stone plays the tune,
        //     treading the pads in the same order answers it
        if !self.nw_music_completed {
            let tune: &[u8] = if self.nw_music_round == 0 { &NW_MUSIC_ROUND0 } else { &NW_MUSIC_ROUND1 };
            let stepped_pad = (hero.height < 0.25)
                .then(|| ws.nw_music_pads.iter().position(|&(px, pz)| (hero.x - px).hypot(hero.z - pz) < 1.35))
                .flatten();
            if let Some(pi) = stepped_pad.filter(|_| self.nw_music_last_pad != stepped_pad) {
                self.nw_music_demo = None;
                self.nw_music_pad_glow[pi] = 1.0;
                play(Sfx::PadTone(pi as u8));
                if pi == tune[self.nw_music_step as usize] as usize {
                    self.nw_music_step += 1;
                } else {
                    // A wrong note starts over; it may itself be the first note of a new try.
                    self.nw_music_step = (pi == tune[0] as usize) as u8;
                    self.nw_music_demo = Some(-TUNE_BREAK);
                    play(Sfx::Land);
                }
                if self.nw_music_step as usize == tune.len() {
                    self.nw_music_step = 0;
                    if self.nw_music_round == 0 {
                        self.nw_music_round = 1;
                        self.nw_music_demo = Some(-TUNE_BREAK);
                        play(Sfx::NpcCheer);
                    } else {
                        self.nw_music_completed = true;
                        self.nw_music_demo = None;
                        ev.nw_music_just_solved = true;
                        play(Sfx::LearnChord);
                    }
                }
            }
            self.nw_music_last_pad = stepped_pad;

            let (mcx, mcz) = ws.nw_music_center;
            if self.nw_music_demo.is_none() && !self.nw_music_completed && (hero.x - mcx).hypot(hero.z - mcz) < 1.3 {
                self.nw_music_demo = Some(0.0);
            }
            if let Some(t) = self.nw_music_demo {
                let tune: &[u8] = if self.nw_music_round == 0 { &NW_MUSIC_ROUND0 } else { &NW_MUSIC_ROUND1 };
                for (i, &pad) in tune.iter().enumerate() {
                    let at = TUNE_LEAD_IN + i as f32 * TUNE_NOTE_GAP;
                    if t < at && t + dt >= at {
                        self.nw_music_pad_glow[pad as usize] = 1.0;
                        play(Sfx::PadTone(pad));
                    }
                }
                let end = TUNE_LEAD_IN + tune.len() as f32 * TUNE_NOTE_GAP + TUNE_REST;
                self.nw_music_demo = Some(t + dt).filter(|&t| t < end);
            }
        } else {
            self.nw_music_sink = (self.nw_music_sink + dt * 0.9).min(1.0);
        }

        // 12b. Opening NW Aqueduct Stone Sluice (#51) visibly fills the Dry Dew Basin FIRST!
        if !self.nw_basin_filled {
            let full = self.works.basin;
            ev.nw_basin_fills = full > 0.0 && full <= dt / works::BASIN_FILLS;
            if full >= 1.0 {
                self.nw_basin_filled = true;
                ev.nw_basin_just_filled = true;
                play(Sfx::SluiceOpen);
            }
        }

        // 13. 3 Purposeful Floaty Burr-Buds (#0 Hub Teaching + #1 NW Sluice+Basin + #2 East L02 Spring Basin!)
        for bi in 0..self.burr_buds.len().min(3) {
            let bloomed = self.bud_bloomed[bi];
            let is_nw = ws.burr_buds[bi].is_nw_puzzle;
            let is_east = bi == 2;
            let (bud, mood) = (&mut self.burr_buds[bi], &mut self.bud_moods[bi]);
            let d_hero = (hero.x - bud.x).hypot(hero.z - bud.z);
            let want_bubble = !bloomed && !mood.is_hopping() && d_hero < 3.2 && (sole - bud.y).abs() < 2.2;
            let k = 1.0 - (-8.0 * dt).exp();
            self.bud_near_hero[bi] += ((if want_bubble { 1.0 } else { 0.0 }) - self.bud_near_hero[bi]) * k;
            mood.step(bud, (hero.x - bud.x, hero.z - bud.z), self.bud_near_hero[bi], bloomed, dt);

            let (basin_x, basin_z) = ws.nw_dry_basin_pos;
            let basin_water = works::basin_water(self.works.basin);
            let (eb_x, eb_y, eb_z) = ws.east_bud_basin;
            let east_water = terrain(eb_x, eb_z).max(eb_y) + 0.36;
            if bloomed {
                // Open, it stays on its water for good.
                if is_nw {
                    critters::float_on(bud, basin_water, self.timer);
                } else if is_east {
                    critters::float_on(bud, east_water, self.timer);
                } else {
                    critters::moor(bud, (sole < WATER_LEVEL + 0.6).then_some((hero.x, hero.z)), dt);
                    critters::float_on(bud, WATER_LEVEL, self.timer);
                }
                continue;
            }
            if is_nw && self.nw_basin_filled && (mood.is_hopping() || (bud.x - basin_x).hypot(bud.z - basin_z) < 2.8) {
                // Bud #1 (NW upper terrace) hops into the water-filled Dry Dew Basin -> blooms open & frees Sprite #8!
                if mood.hop_to(bud, [basin_x, basin_water + 0.30 * bud.radius, basin_z], dt) {
                    self.bud_bloomed[1] = true;
                    ev.bud_just_bloomed = Some((1, [bud.x, bud.y + 0.4, bud.z]));
                    self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [bud.x, basin_water, bud.z], age: 0.0 });
                    play(Sfx::BurrBudBloom);
                }
                continue;
            }
            if is_east && (mood.is_hopping() || (bud.x - eb_x).hypot(bud.z - eb_z) < 2.2) {
                // Bud #2 (East Foothill L02) hops into the mountain spring basin -> blooms into giant spring bounce pad!
                if mood.hop_to(bud, [eb_x, east_water + 0.30 * bud.radius, eb_z], dt) {
                    self.bud_bloomed[2] = true;
                    self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [eb_x, east_water + 0.25, eb_z], age: 0.0 });
                    ev.bonus_motes.push((5, [eb_x, east_water + 0.6, eb_z]));
                    play(Sfx::BurrBudBloom);
                }
                continue;
            }

            if d_hero < hero.radius() + bud.radius + 0.08 && (sole - bud.y).abs() < 1.1 && (!bud.in_flight || bud.vy < 0.5) {
                let dx = bud.x - hero.x;
                let dz = bud.z - hero.z;
                let len = dx.hypot(dz).max(0.01);
                let boost = if hero.is_jump_bumping() { 1.25 } else { 0.85 };
                bud.launch(
                    (bud.x, bud.y + 0.12, bud.z),
                    (
                        (dx / len) * 6.2 * boost + hero.vx * 0.45,
                        5.4 * boost,
                        (dz / len) * 6.2 * boost + hero.vz * 0.45,
                    ),
                );
                if hero.is_jump_bumping() {
                    hero.bump_rebound(4.8);
                }
                play(Sfx::BurrBudBump);
            }
            // Allow NW Burr-Bud #1 to bounce off any red bounce mushroom across the gully toward the basin!
            if is_nw {
                for sh in &mut self.shrooms {
                    if !sh.frost && (bud.x - sh.x).hypot(bud.z - sh.z) < 1.15 && (bud.y - sh.cap_top_y()).abs() < 0.75 {
                        let tx = basin_x - bud.x;
                        let tz = basin_z - bud.z;
                        let tlen = tx.hypot(tz).max(0.01);
                        bud.launch((bud.x, bud.y + 0.25, bud.z), (tx / tlen * 7.8, 7.6, tz / tlen * 7.8));
                        sh.ring_age = 0.0;
                        play(Sfx::SquishBoing);
                        break;
                    }
                }
            }
            bud.step(dt, wind_at_hero);
            let spec = &ws.burr_buds[bi];
            let goal = if is_nw {
                ws.nw_dry_basin_pos
            } else if is_east {
                (ws.east_bud_basin.0, ws.east_bud_basin.2)
            } else {
                SANCTUARY_POOL
            };
            keep_bud_in_reach(bud, (spec.x, spec.z), goal, (hero.x, hero.z), dt);

            if !is_nw && !is_east {
                // Bud #0 (Hub shore) comes down on the water inside the curb -> blooms open & frees Sprite #1!
                let within = (bud.x - SANCTUARY_POOL.0).hypot(bud.z - SANCTUARY_POOL.1) < CURB_RADIUS - CURB_HALF_WIDTH;
                if within && bud.y - bud.radius < WATER_LEVEL + 0.30 {
                    self.bud_bloomed[0] = true;
                    ev.bud_just_bloomed = Some((0, [bud.x, bud.y.max(0.18) + 0.4, bud.z]));
                    self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [bud.x, WATER_LEVEL, bud.z], age: 0.0 });
                    play(Sfx::BurrBudBloom);
                }
            }
        }

        // 14. North Side Waterfall Upstream Counter-Current (#15★: blocks Origin Ink, Form::Water glides upstream!)
        let (nwx, nwy, nwz) = ws.north_waterfall_cleft;
        let d_cleft = (hero.x - nwx).hypot(hero.z - nwz);
        if d_cleft < 4.2 && (sole - nwy).abs() < 3.0 && hero.form != Form::Water {
            let nx = (hero.x - nwx) / d_cleft.max(0.01);
            let nz = (hero.z - nwz) / d_cleft.max(0.01);
            hero.x = nwx + nx * 4.25;
            hero.z = nwz + nz * 4.25;
            hero.vx = nx * 3.2;
            hero.vz = nz * 3.2;
            play(Sfx::WaterBarrier);
        }

        // 15. The Water Elemental Sprites that still wait somewhere: a touch collects them.
        for idx in 0..SPRITE_TOTAL {
            let mut s = self.sprites[idx];
            if s.rescued {
                continue;
            }
            s.hop_phase += dt / HOP_SECS;
            let mut unlocked = self.is_sprite_unlocked(s.condition);
            let mut ground_y = terrain(s.x, s.z).max(ws.sprites[idx].y_hint);
            if let Some(bi) = self.bud_of(idx) {
                // It rides in its bud, and leaps out once that is open.
                let bud = &self.burr_buds[bi];
                (s.x, s.z) = (bud.x, bud.z);
                ground_y = critters::cushion(bud);
                unlocked &= self.bud_moods[bi].open >= 1.0;
            }
            let bob = if unlocked {
                let hop = hop(s.hop_phase);
                s.tall = hop.tall;
                hop.height * HOP_HEIGHT
            } else {
                // Shut in, it only fidgets.
                let fidget = (s.hop_phase * 2.2).sin();
                s.tall = 1.0 + 0.03 * fidget;
                0.04 * fidget.abs()
            };
            s.y = ground_y + bob;
            s.yaw = turned_towards(s.yaw, (hero.z - s.z).atan2(hero.x - s.x), 1.0 - (-9.0 * dt).exp());
            if idx == 6 && !unlocked {
                (s.y, s.yaw) = (self.nw_wisp.y, self.nw_wisp.yaw);
            }
            if idx == 8 {
                // Rises out of the ground as the centre stone sinks away.
                s.y -= MUSIC_SPRITE_DEPTH * (1.0 - self.nw_music_sink);
            }
            let can_touch = unlocked
                && self.sprite_reveal(idx) >= 0.35
                && (s.condition != SpriteCondition::NorthWaterfallDive || hero.form == Form::Water);
            if can_touch && (hero.x - s.x).hypot(hero.z - s.z) < 1.65 && (sole - ground_y).abs() < 1.8 {
                s.rescued = true;
                ev.sprite_rescued = Some((idx, [s.x, s.y + 0.45, s.z]));
                self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [s.x, s.y + 0.4, s.z], age: 0.0 });
                play(Sfx::NpcCheer);
            }
            self.sprites[idx] = s;
        }
        self.step_pool(dt, (hero.x, sole, hero.z));

        // 16. Water Spirit Mother Awakening (>= 12 collected AND East/West/NW each >= 3)
        // She wakes and raises a Calling Light Pillar over the Sanctuary Pool; Hero returns to
        // the pool rim and resonates (F / A) to trigger the close-up teaching ritual for Form::Water.
        if !self.water_mother_awakened && self.can_awaken_mother() {
            self.mother_stirs += dt;
            if self.mother_stirs >= MOTHER_STIRS {
                self.water_mother_awakened = true;
                ev.water_mother_just_awakened = true;
            }
        }

        // 17. North Water-Curtain Gate (`GATE_POS`): Origin Ink bounces softly back; Water Form glides right through!
        let (gx, gz) = ws.north_gate;
        if (hero.x - gx).abs() < 3.4 && hero.z < gz + 0.85 && hero.z > gz - 1.8 && hero.form != Form::Water {
            hero.z = gz + 1.05;
            hero.vz = hero.vz.abs().max(2.6);
            ev.water_gate_blocked = true;
            play(Sfx::WaterBarrier);
        }

        ev
    }

    /// Only the sanctuary pool goes on; everything else in the valley holds still.
    pub fn step_sanctuary(&mut self, dt: f32, hero: (f32, f32, f32)) {
        self.timer += dt;
        self.age_bursts(dt);
        self.step_pool(dt, hero);
    }

    fn age_bursts(&mut self, dt: f32) {
        for b in &mut self.bursts {
            b.age += dt;
        }
        self.bursts.retain(|b| b.age < Burst::SECS);
    }

    /// The collected droplets dance around the Water Spirit Mother, who glows the brighter the more of them are home.
    /// They swim round `hero`, `(x, sole height, z)`, when he wades among them.
    fn step_pool(&mut self, dt: f32, hero: (f32, f32, f32)) {
        let (hx, hz) = (hero.0 - SANCTUARY_POOL.0, hero.2 - SANCTUARY_POOL.1);
        let wader = (hx.hypot(hz) < CURB_RADIUS && hero.1 < WATER_LEVEL + 0.75).then_some((hx, hz));
        for (idx, s) in self.sprites.iter_mut().enumerate().filter(|(_, s)| s.rescued) {
            let was = s.home;
            s.home = (s.home + dt / HOMEWARD).min(1.0);
            if s.home >= 1.0 {
                s.seat = (s.seat + dt / SEAT_LIGHTS).min(1.0);
            }
            let hops = s.hop_phase.floor();
            let joy_hop = 1.0 + 0.65 * self.mother_anim.joy;
            s.hop_phase += (dt / POOL_HOP_SECS) * joy_hop;
            let ang = self.timer * 0.50 + idx as f32 * (TAU / SPRITE_TOTAL as f32);
            let free = 2.65 + 0.35 * (self.timer * 1.1 + idx as f32).sin();
            let from = (s.x - SANCTUARY_POOL.0, s.z - SANCTUARY_POOL.1);
            let to = if s.up() > 0.0 && from.0.hypot(from.1) < CURB_RADIUS {
                let to = swim(from, ang, free, wader, dt);
                let (dx, dz) = (to.0 - from.0, to.1 - from.1);
                if dx.hypot(dz) > 0.2 * dt {
                    s.yaw = turned_towards(s.yaw, dz.atan2(dx), 1.0 - (-8.0 * dt).exp());
                }
                to
            } else {
                // Nobody sees yet where it is.
                s.yaw = ang + PI * 0.5;
                (free * ang.cos(), free * ang.sin())
            };
            (s.x, s.z) = (SANCTUARY_POOL.0 + to.0, SANCTUARY_POOL.1 + to.1);
            let hop = hop(s.hop_phase);
            s.tall = hop.tall;
            s.y = swim_height(&hop, s.up());
            if s.hop_phase.floor() > hops {
                s.landed = [s.x, s.z, s.up()];
            }
            if was < EMERGES && s.home >= EMERGES {
                self.bursts.push(Burst { kind: BurstKind::Droplets, pos: [s.x, WATER_LEVEL + 0.1, s.z], age: 0.0 });
            }
        }
        let target_glow = 0.22 + 0.78 * (self.rescued_count() as f32 / SPRITE_GOAL as f32).clamp(0.0, 1.0);
        self.water_mother_glow += (target_glow - self.water_mother_glow) * (1.0 - (-3.5 * dt).exp());
        if self.water_mother_awakened {
            self.water_mother_rise = (self.water_mother_rise + dt / MOTHER_RISE_SECS).min(1.0);
        }
        self.water_mother_spin = (self.water_mother_spin + dt * (0.30 + 0.75 * self.water_mother_rise)).rem_euclid(TAU);
    }

    /// How brightly each of the twelve sockets in the curb glows: one for every droplet that is home, whichever it is.
    pub fn seats(&self) -> [f32; SPRITE_GOAL] {
        pool::brightest(self.sprites.iter().map(|s| s.seat))
    }

    /// The same for the three pedestals, which wait for the droplets with a crown.
    pub fn golden_seats(&self) -> [f32; 3] {
        pool::brightest(self.sprites.iter().filter(|s| s.bonus_crown).map(|s| s.seat))
    }

    /// Current live world `(x, y, z)` of the East L02 Foothill rolling boulder along its 4-node bowling lane.
    pub fn east_boulder_pos(&self) -> (f32, f32, f32) {
        let lane = world_spec().east_boulder_lane;
        let scaled = self.east_boulder_u.clamp(0.0, 1.0) * 3.0;
        let seg = (scaled.floor() as usize).min(2);
        let t = (scaled - seg as f32).clamp(0.0, 1.0);
        let a = lane[seg];
        let b = lane[seg + 1];
        let x = a.0 + (b.0 - a.0) * t;
        let z = a.1 + (b.1 - a.1) * t;
        (x, terrain(x, z), z)
    }

    pub fn write_to_save(&self, save: &mut Save) {
        let mut res_mask: u16 = 0;
        for (i, s) in self.sprites.iter().enumerate() {
            if s.rescued {
                res_mask |= 1 << i;
            }
        }
        save.set_world("v2_sprites_rescued", res_mask.to_string());
        save.set_world("v2_mother_awake", if self.water_mother_awakened { "1" } else { "0" });
        save.set_world("v2_water_blessing", if self.water_blessing_received { "1" } else { "0" });
        // A log on its way down has fallen by the time the game is loaded.
        let falling = ((self.east_log_kicked[0] as u8) << 1)
            | ((self.east_log_kicked[1] as u8) << 2)
            | ((self.east_log_kicked[2] as u8) << 6);
        save.set_world("v2_unlocked_plat", (self.unlocked_platforms | falling).to_string());
        save.set_world(
            "v2_west_flags",
            format!(
                "{},{},{},{},{},{},{}",
                self.west_wedge_flipped as u8,
                matches!(self.west_boulder.phase, BoulderPhase::Rolling | BoulderPhase::Spent) as u8,
                self.west_bramble_broken as u8,
                self.west_waterwheel_active as u8,
                self.west_wheel_debris_cleared as u8,
                self.west_sluice_opened as u8,
                self.west_rings_completed as u8,
            ),
        );
        save.set_world(
            "v2_nw_flags",
            format!(
                "{},{},{},{},{},{},{},{}",
                self.nw_wall_broken as u8,
                self.nw_chimes_rung[0] as u8,
                self.nw_chimes_rung[1] as u8,
                self.nw_cage_broken as u8,
                self.nw_basin_filled as u8,
                self.nw_chase_stage,
                self.nw_sluice_opened as u8,
                self.nw_music_completed as u8,
            ),
        );
        let mut pile_mask: u16 = 0;
        for (i, p) in self.east_smash_piles.iter().enumerate() {
            if p.smashed {
                pile_mask |= 1 << i;
            }
        }
        let mut gate_mask: u16 = 0;
        for (i, g) in self.east_stone_gates.iter().enumerate() {
            if g.smashed {
                gate_mask |= 1 << i;
            }
        }
        let mut pillar_mask: u16 = 0;
        for (i, fp) in self.fragile_pillars.iter().enumerate() {
            if fp.phase == FragilePhase::Cracked {
                pillar_mask |= 1 << i;
            }
        }
        save.set_world(
            "v2_extra_flags",
            format!(
                "{},{},{},{},{},{},{},{}",
                self.bud_bloomed[0] as u8,
                self.bud_bloomed[1] as u8,
                self.east_slalom_completed as u8,
                self.bud_bloomed[2] as u8,
                self.east_wedge_flipped as u8,
                pile_mask,
                gate_mask,
                pillar_mask,
            ),
        );
        for (i, bud) in self.burr_buds.iter().enumerate() {
            save.set_world(format!("v2_bud_{i}"), bud.encode());
        }
    }

    pub fn restore_from_save(&mut self, save: &Save) {
        if let Some(v) = save.get_world("v2_sprites_rescued").and_then(|s| s.parse::<u16>().ok()) {
            for (i, s) in self.sprites.iter_mut().enumerate() {
                s.rescued = (v & (1 << i)) != 0;
                s.home = if s.rescued { 1.0 } else { 0.0 };
                s.seat = s.home;
            }
        }
        if save.get_world("v2_mother_awake") == Some("1") {
            self.water_mother_awakened = true;
            self.water_mother_glow = 1.0;
            self.water_mother_rise = 1.0;
        }
        self.water_blessing_received = match save.get_world("v2_water_blessing") {
            Some("1") => true,
            Some("0") => false,
            _ => self.water_mother_awakened,
        };
        if let Some(v) = save.get_world("v2_unlocked_plat").and_then(|s| s.parse::<u8>().ok()) {
            self.unlocked_platforms = v;
            self.east_log_kicked[0] = (v & (1 << 1)) != 0;
            self.east_log_kicked[1] = (v & (1 << 2)) != 0;
            self.east_log_kicked[2] = (v & (1 << 6)) != 0;
        }
        if let Some(raw) = save.get_world("v2_west_flags") {
            let p: Vec<&str> = raw.split(',').collect();
            if p.len() >= 4 {
                // The run always ends the same way: saved on its way down, the boulder has arrived.
                // Pulled but not yet moving (an older save), the lever is simply set again.
                let has_run = p[1] == "1" || p[2] == "1";
                self.west_wedge_flipped = has_run;
                self.west_wedge_tilt = if has_run { LEVER_TILT } else { -LEVER_TILT };
                self.west_boulder = if has_run { ChuteBoulder::spent() } else { ChuteBoulder::held() };
                self.west_bramble_broken = has_run;
                self.west_waterwheel_active = p[3] == "1";
            }
            if p.len() >= 7 {
                self.west_wheel_debris_cleared = p[4] == "1";
                self.west_sluice_opened = p[5] == "1";
                self.west_rings_completed = p[6] == "1";
            }
        }
        if let Some(raw) = save.get_world("v2_nw_flags") {
            let p: Vec<&str> = raw.split(',').collect();
            if p.len() >= 5 {
                self.nw_wall_broken = p[0] == "1";
                self.nw_cage_broken = p[3] == "1";
                // A chime that was still waiting for the other one has long fallen silent.
                self.nw_chimes_rung = [self.nw_cage_broken; 2];
                self.nw_basin_filled = p[4] == "1";
            }
            if p.len() >= 8 {
                self.nw_chase_stage = p[5].parse::<u8>().unwrap_or(0).min(3);
                self.nw_sluice_opened = p[6] == "1";
                self.nw_music_completed = p[7] == "1";
                self.nw_music_sink = if self.nw_music_completed { 1.0 } else { 0.0 };
            }
        }
        self.nw_wisp = Wisp::at_stage(self.nw_chase_stage);
        if !self.sprites[6].rescued {
            (self.sprites[6].x, self.sprites[6].z) = (self.nw_wisp.x, self.nw_wisp.z);
        }
        if let Some(raw) = save.get_world("v2_extra_flags") {
            let p: Vec<&str> = raw.split(',').collect();
            if p.len() >= 3 {
                self.bud_bloomed[0] = p[0] == "1";
                self.bud_bloomed[1] = p[1] == "1";
                self.east_slalom_completed = p[2] == "1";
            }
            if p.len() >= 6 {
                self.bud_bloomed[2] = p[3] == "1";
                self.east_wedge_flipped = p[4] == "1";
                self.east_wedge_tilt = if self.east_wedge_flipped { LEVER_TILT } else { -LEVER_TILT };
                self.east_boulder_u = if self.east_wedge_flipped { 1.0 } else { 0.0 };
                let mask = p[5].parse::<u16>().unwrap_or(0);
                for (i, pile) in self.east_smash_piles.iter_mut().enumerate() {
                    pile.smashed = (mask & (1 << i)) != 0;
                    pile.sink = if pile.smashed { 1.0 } else { 0.0 };
                }
            }
            if p.len() >= 8 {
                let gmask = p[6].parse::<u16>().unwrap_or(0);
                for (i, gate) in self.east_stone_gates.iter_mut().enumerate() {
                    gate.smashed = (gmask & (1 << i)) != 0;
                    gate.sink = if gate.smashed { 1.0 } else { 0.0 };
                }
                let pmask = p[7].parse::<u16>().unwrap_or(0);
                for (i, fp) in self.fragile_pillars.iter_mut().enumerate() {
                    if (pmask & (1 << i)) != 0 {
                        fp.phase = FragilePhase::Cracked;
                        fp.hits = 3;
                        fp.sink = 1.0;
                    }
                }
            }
        }
        // What had been set going when the game was saved has come to its end meanwhile.
        self.nw_basin_filled |= self.nw_sluice_opened;
        self.west_waterwheel_active |= self.west_wheel_debris_cleared && self.west_sluice_opened;
        self.west_rings_reveal = if self.west_rings_completed { 1.0 } else { 0.0 };
        self.east_slalom_reveal = if self.east_slalom_completed { 1.0 } else { 0.0 };
        self.bud_moods = self.bud_bloomed.map(BudMood::new);
        self.works = Works::settled(self);
        let same_map = save.get_world("v2_layout") == Some(LAYOUT);
        for (i, bud) in self.burr_buds.iter_mut().enumerate() {
            // A bud saved on an older map starts again from home, unless it has already bloomed.
            if let Some(enc) = save.get_world(&format!("v2_bud_{i}")).filter(|_| same_map || self.bud_bloomed[i.min(2)]) {
                bud.decode_into(enc);
            }
        }
    }

    /// Draws the pool and all droplets, and, where the Tripo models are missing, plain shapes for everything that
    /// `critters` and `works` would move.
    pub fn draw(&self, t: f32, focus: V, use_tripo_props: bool) {
        let ws = world_spec();
        let vis = |x: f32, z: f32, r: f32| (x - focus.x).hypot(z - focus.z) <= r;

        // 1. + 2. The sanctuary pool, and all 15 droplets wherever they are
        pool::draw(self, t, focus, use_tripo_props);

        if use_tripo_props {
            return; // all the rest are models: `critters::parts`, `works::parts`
        }

        // 3. Bounce & Frost Mushrooms (#20 / #34)
        for sh in &self.shrooms {
            if vis(sh.x, sh.z, 46.0) {
                let (sxz, sy) = sh.pad.scale_factors();
                draw_bounce_mushroom(sh.x, sh.base_y, sh.z, sxz, sy, sh.frost);
            }
        }

        // 4. East Crackable Mossy Stomp Pillars (#45 — shudders on jumps 1..2, collapses on jump 3!)
        for fp in &self.fragile_pillars {
            if fp.sink < 1.0 && vis(fp.x, fp.z, 46.0) {
                let jitter = if fp.shake > 0.05 || fp.hits >= 2 {
                    (t * 48.0).sin() * 0.06
                } else {
                    0.0
                };
                draw_fragile_pillar(fp.x + jitter, fp.top(), fp.z, fp.hits >= 2 || fp.shake > 0.1);
            }
        }

        // 5. Airy Spore-Bouncers (#32)
        for sp in &self.spores {
            let (sx, sy, sz) = sp.pos(t);
            if vis(sx, sz, 46.0) {
                draw_spore_bouncer(sx, sy, sz, critters::pressed(sp.stepped_on), t + sp.phase);
            }
        }

        // 6. East Glaze-Ice Slalom Pine Gates (#47)
        if !self.east_slalom_completed {
            let (sx, sy, sz) = ws.east_slalom_start;
            if vis(sx, sz, 48.0) {
                flat::ball(V::new(sx, sy + 0.35, sz), 0.38, if self.east_slalom_active { rgb(0x74f2ff) } else { rgb(0x47b5dc) });
            }
            for (gi, &(gx, gy, gz, gyaw)) in ws.east_slalom_gates.iter().enumerate() {
                if vis(gx, gz, 50.0) {
                    let passed = (gi as u8) < self.east_slalom_gates_passed;
                    let next = self.east_slalom_active && (gi as u8) == self.east_slalom_gates_passed;
                    draw_slalom_pine_gate(gx, gy, gz, gyaw, passed, next);
                }
            }
        }

        // 7. Mossy Shell-Beetles (#31)
        for b in &self.beetles {
            if vis(b.x, b.z, 46.0) {
                draw_mossy_beetle(b, t);
            }
        }

        // 8. Purposeful Floaty Burr-Buds (#33 — trembles when Hero approaches, blooms flat when opened in water!)
        for (bi, bud) in self.burr_buds.iter().enumerate() {
            if vis(bud.x, bud.z, 46.0) {
                let shake = self.bud_near_hero[bi.min(1)];
                let bloomed = self.bud_bloomed[bi.min(1)];
                draw_burr_bud(bud.x, bud.y, bud.z, bud.radius, t, shake, bloomed);
            }
        }

        // 9. West Creek Vine Rafts, Rolling Boulder, Bramble (#36), Dual-Gate Sluice (#51) & 8 Dewdrop Rings (#52)
        for raft in &self.rafts {
            if vis(raft.x, raft.z, 46.0) {
                draw_vine_raft(raft.x, CREEK_WATER_LEVEL + 0.08, raft.z);
            }
        }
        if vis(self.west_boulder.x, self.west_boulder.z, 55.0) {
            flat::ball(V::new(self.west_boulder.x, self.west_boulder.y, self.west_boulder.z), BOULDER_RADIUS, rgb(0x889184));
        }
        if vis(ws.west_wedge_pos.0, ws.west_wedge_pos.1, 42.0) {
            let wy = terrain(ws.west_wedge_pos.0, ws.west_wedge_pos.1);
            let tilt = self.west_wedge_tilt * 1.45;
            flat::peg(V::new(ws.west_wedge_pos.0 - 1.3, wy + 0.3 - tilt, ws.west_wedge_pos.1), V::new(ws.west_wedge_pos.0 + 1.3, wy + 0.3 + tilt, ws.west_wedge_pos.1), 0.22, 0.22, 8, rgb(0x8c5e35));
        }
        if !self.west_wheel_debris_cleared && vis(ws.west_wheel_debris_pos.0, ws.west_wheel_debris_pos.1, 44.0) {
            let (dx, dz) = ws.west_wheel_debris_pos;
            flat::ball(V::new(dx, terrain(dx, dz) + 0.52, dz), 0.65, rgb(0x6d5841));
        }
        if vis(ws.west_sluice_pos.0, ws.west_sluice_pos.1, 44.0) {
            draw_stone_sluice(ws.west_sluice_pos.0, terrain(ws.west_sluice_pos.0, ws.west_sluice_pos.1), ws.west_sluice_pos.1, self.west_sluice_opened);
        }
        // West 8 Floating Dewdrop Rings (#52)
        if !self.west_rings_completed {
            if !self.west_rings_active {
                let (sx, sy, sz) = self.west_ring_start_world_pos();
                if vis(sx, sz, 48.0) {
                    draw_dewdrop_ring(sx, sy, sz, true, t);
                }
            }
            if self.west_rings_active {
                for ri in 0..ws.west_rings.len() {
                    let (rx, ry, rz) = self.west_ring_world_pos(ri);
                    if (ri as u8) >= self.west_rings_passed && vis(rx, rz, 56.0) {
                        draw_dewdrop_ring(rx, ry, rz, (ri as u8) == self.west_rings_passed, t + ri as f32 * 0.5);
                    }
                }
            }
        }

        // 10. NW Stone Cage (#37), Aqueduct Sluice (#51), Filled Basin, 5 Pentatonic Chime Pads (#56) & Boundary Hedges (#55)
        if !self.nw_cage_broken && vis(ws.nw_cage_pos.0, ws.nw_cage_pos.1, 48.0) {
            draw_cracked_stone_cage(ws.nw_cage_pos.0, terrain(ws.nw_cage_pos.0, ws.nw_cage_pos.1), ws.nw_cage_pos.1);
        }
        if vis(ws.nw_sluice_pos.0, ws.nw_sluice_pos.1, 46.0) {
            draw_stone_sluice(ws.nw_sluice_pos.0, terrain(ws.nw_sluice_pos.0, ws.nw_sluice_pos.1), ws.nw_sluice_pos.1, self.nw_sluice_opened);
        }
        if (self.nw_sluice_opened || self.nw_basin_filled) && vis(ws.nw_dry_basin_pos.0, ws.nw_dry_basin_pos.1, 48.0) {
            let (bx, bz) = ws.nw_dry_basin_pos;
            let by = terrain(bx, bz) + 0.42;
            flat::peg(V::new(bx, by, bz), V::new(bx, by, bz) + V::new(0., 0.08, 0.), 1.55, 1.55, 20, rgb(0x5ae6f2));
        }
        if vis(ws.nw_music_center.0, ws.nw_music_center.1, 48.0) {
            let (mcx, mcz) = ws.nw_music_center;
            let mcy = terrain(mcx, mcz);
            flat::peg(V::new(mcx, mcy + 0.02 - 0.30 * self.nw_music_sink, mcz), V::new(mcx, mcy + 0.02 - 0.30 * self.nw_music_sink, mcz) + V::new(0., 0.22, 0.), 1.05, 0.95, 16, rgb(0x889488));
            for (pi, &(px, pz)) in ws.nw_music_pads.iter().enumerate() {
                draw_pentatonic_pad(px, terrain(px, pz), pz, pi, self.nw_music_pad_glow[pi], self.nw_music_completed);
            }
        }
    }
}

/// `yaw` turned by the share `k` of the way towards `goal`, round the shorter side.
fn turned_towards(yaw: f32, goal: f32, k: f32) -> f32 {
    yaw + turn_between(yaw, goal) * k
}

/// Unit direction from `(x, z)` back into the open lanes.
fn way_into_lane(x: f32, z: f32, unlocked: u8) -> Option<(f32, f32)> {
    let ws = world_spec();
    let clearance = |x: f32, z: f32| ws.playable_corridor_clearance(x, z, unlocked);
    let e = 0.3;
    let gx = clearance(x + e, z) - clearance(x - e, z);
    let gz = clearance(x, z + e) - clearance(x, z - e);
    let g = gx.hypot(gz);
    (g >= 1e-4).then(|| (-gx / g, -gz / g))
}

/// Keep a loose bud where Hero can follow it. Near the ground the edge of the open lanes turns it back;
/// one stranded far from both its home and its goal is at home again as soon as Hero sees neither place.
fn keep_bud_in_reach(bud: &mut WpeBody, home: (f32, f32), goal: (f32, f32), hero: (f32, f32), dt: f32) {
    /// Metres from Hero beyond which nothing is in the picture, not even on a broad screen.
    const OUT_OF_SIGHT: f32 = 13.0;
    let from = |p: (f32, f32)| (bud.x - p.0).hypot(bud.z - p.1);
    let unseen = from(hero).min((home.0 - hero.0).hypot(home.1 - hero.1)) > OUT_OF_SIGHT;
    if bud.settled && from(home) > 14.0 && from(goal) > 6.0 && unseen {
        bud.launch((home.0, terrain(home.0, home.1) + 3.4, home.1), (0.0, 0.0, 0.0));
        return;
    }
    let over = world_spec().playable_corridor_clearance(bud.x, bud.z, 0) + bud.radius * 0.5;
    if over <= 0.0 || bud.y - terrain(bud.x, bud.z) > 1.1 {
        return;
    }
    let Some((nx, nz)) = way_into_lane(bud.x, bud.z, 0) else {
        return;
    };
    let push = over.min(3.5 * dt);
    bud.x += nx * push;
    bud.z += nz * push;
    let vn = bud.vx * nx + bud.vz * nz;
    if vn < 0.0 {
        bud.vx -= 1.5 * vn * nx;
        bud.vz -= 1.5 * vn * nz;
    }
    if bud.settled && !bud.floating_on_water {
        bud.y = terrain(bud.x, bud.z) + bud.radius;
    }
}

/// Bounce a sliding shell off the edge of the open lanes. Returns `true` on an actual rebound.
fn ricochet_off_lane(b: &mut BeetleState, unlocked: u8) -> bool {
    let over = world_spec().playable_corridor_clearance(b.x, b.z, unlocked) + SHELL_RADIUS;
    if over <= 0.0 {
        return false;
    }
    let Some((nx, nz)) = way_into_lane(b.x, b.z, unlocked) else {
        return false;
    };
    b.x += nx * over;
    b.z += nz * over;
    rebound(b, (nx, nz))
}

/// Bounce a sliding shell off a round stone that it may not come closer to than `keep`.
fn ricochet_off_post(b: &mut BeetleState, post: (f32, f32), keep: f32) -> bool {
    let (dx, dz) = (b.x - post.0, b.z - post.1);
    let d = dx.hypot(dz).max(0.01);
    if d >= keep {
        return false;
    }
    (b.x, b.z) = (post.0 + dx / d * keep, post.1 + dz / d * keep);
    rebound(b, (dx / d, dz / d))
}

/// Turn a shell moving against the normal `n` back. Returns `true` if it was.
fn rebound(b: &mut BeetleState, n: (f32, f32)) -> bool {
    let mut v = (b.vx, b.vz);
    let turned = wpe::rebound(&mut v, n, wpe::SHELL_BOUNCE);
    (b.vx, b.vz) = v;
    turned
}

/// Protagonist-style minimalist vertical-oval eye (solid matte single-tone oval; no pupils, specular dots, mouth, or blush).
fn draw_hero_oval_eye(center: V, radius: f32, col: Color) {
    flat::pill(center, radius, radius, radius * 0.85, col);
}

fn draw_bounce_mushroom(x: f32, base_y: f32, z: f32, sxz: f32, sy: f32, frost: bool) {
    let stalk_col = if frost { rgb(0xe4f4fa) } else { rgb(0xf0e4c8) };
    let cap_col = if frost { rgb(0x3ab8f0) } else { rgb(0xd94b2b) };
    let spot_col = if frost { rgb(0xffffff) } else { rgb(0xfff4d4) };
    let h = MUSHROOM_BASE_SCALE_Y * sy * MUSHROOM_LOCAL_CAP_Y;
    let r = 0.78 * sxz;
    flat::peg(V::new(x, base_y - 0.08, z), V::new(x, base_y + h * 0.65, z), 0.26 * sxz, 0.20 * sxz, 10, stalk_col);
    flat::peg(V::new(x, base_y + h * 0.56, z), V::new(x, base_y + h, z), r, r * 0.45, 14, cap_col);
    flat::ball(V::new(x, base_y + h * 0.94, z), r * 0.48, cap_col);
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0;
        flat::ball(V::new(x + a.cos() * r * 0.52, base_y + h * 0.88, z + a.sin() * r * 0.52), 0.11 * sxz, spot_col);
    }
}

fn draw_fragile_pillar(x: f32, top_y: f32, z: f32, trembling: bool) {
    let rock = if trembling { rgb(0x9a8f7c) } else { rgb(0x838a84) };
    let moss = rgb(0x6da64a);
    flat::peg(V::new(x, top_y - 3.6, z), V::new(x, top_y - 0.12, z), 0.92, 1.15, 8, rock);
    flat::peg(V::new(x, top_y - 0.16, z), V::new(x, top_y, z), 1.22, 1.18, 10, moss);
}

fn draw_spore_bouncer(x: f32, y: f32, z: f32, squish: f32, t: f32) {
    let sx = 1.0 + squish * 0.28;
    let sy = 1.0 - squish * 0.25;
    let c = V::new(x, y, z);
    flat::ball(c, 0.52 * sx, rgb(0xffda52));
    for side in [-0.22_f32, 0.22] {
        let sway = (t * 4.5 + side * 6.0).sin() * 0.08;
        let tip = c + V::new(side * 1.4 + sway, 0.72 * sy, 0.0);
        flat::peg(c + V::new(side * 0.6, 0.35 * sy, 0.0), tip, 0.03, 0.02, 6, rgb(0x9c6e14));
        flat::ball(tip, 0.09, rgb(0xfff5ad));
    }
    for side in [-0.16_f32, 0.16] {
        draw_hero_oval_eye(c + V::new(side, 0.05, 0.48 * sx), 0.058, rgb(0x1b1a22));
    }
}

fn draw_slalom_pine_gate(x: f32, y: f32, z: f32, yaw: f32, passed: bool, next: bool) {
    let (sy, cy) = yaw.sin_cos();
    let right = V::new(-sy, 0., cy);
    let bark = rgb(0x5f4228);
    let pine = if passed { rgb(0x88c99a) } else { rgb(0x3a6d4b) };
    let ice = if next { rgb(0x80f4ff) } else { rgb(0xb8e6fa) };
    let left_base = V::new(x, y - 0.1, z) - right * 1.6;
    let right_base = V::new(x, y - 0.1, z) + right * 1.6;
    let crest = V::new(x, y + 2.8, z);
    flat::peg(left_base, crest, 0.18, 0.12, 7, bark);
    flat::peg(right_base, crest, 0.18, 0.12, 7, bark);
    flat::ball(left_base + V::new(0., 1.1, 0.) + right * 0.4, 0.45, pine);
    flat::ball(right_base + V::new(0., 1.1, 0.) - right * 0.4, 0.45, pine);
    flat::ball(crest - V::new(0., 0.35, 0.), 0.22, ice);
}

fn local_capture_checkpoint(b: &BeetleState) -> [f32; 3] {
    let ws = world_spec();
    match b.arena_id {
        0 => [-27.2, terrain(-27.2, -23.6) + 0.25, -23.6],
        1 => [-117.0, terrain(-117.0, -129.6) + 0.25, -129.6],
        2 => [-120.2, terrain(-120.2, -21.6) + 0.25, -21.6],
        _ => {
            // East Mountain: start of this beetle's own layer (or previous layer if too close),
            // ~10-22m back along the continuous walkable trail so the beetle physically carries Hero back!
            let by = terrain(b.home_x, b.home_z);
            let mut best_layer = 0usize;
            let mut best_d = f32::INFINITY;
            for (i, l) in ws.mountain_layers.iter().enumerate() {
                let mx = (l.start[0] + l.end[0]) * 0.5;
                let mz = (l.start[2] + l.end[2]) * 0.5;
                let my = (l.start[1] + l.end[1]) * 0.5;
                let d = (b.home_x - mx).hypot(b.home_z - mz) + (by - my).abs() * 3.0;
                if d < best_d {
                    best_d = d;
                    best_layer = i;
                }
            }
            let target = ws.mountain_layers[best_layer].start;
            let chosen = if (b.x - target[0]).hypot(b.z - target[2]) < 7.0 && best_layer > 0 {
                ws.mountain_layers[best_layer - 1].start
            } else {
                target
            };
            [chosen[0], chosen[1] + 0.25, chosen[2]]
        }
    }
}

fn draw_mossy_beetle(b: &BeetleState, t: f32) {
    let y = terrain(b.x, b.z);
    let c = V::new(b.x, y + 0.36, b.z);
    let shell_col = match b.mode {
        BeetleMode::Patrol | BeetleMode::Returning => rgb(0x3b8f55),
        BeetleMode::Chase | BeetleMode::Carrying => rgb(0x52a85c),
        BeetleMode::ShellIdle => rgb(0x2e7d47),
        BeetleMode::ShellSliding => rgb(0x46b868),
    };
    let spin_bob = if b.mode == BeetleMode::ShellSliding { (t * 18.0).sin().abs() * 0.06 } else { 0.0 };
    flat::ball(c + V::new(0., spin_bob, 0.), 0.44, shell_col);
    let dome_off = if b.flip > 0.5 { -0.14 } else { 0.18 };
    flat::ball(c + V::new(0., dome_off + spin_bob, 0.), 0.30, rgb(0x76c96e));
    if matches!(b.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning | BeetleMode::Carrying) {
        let (sy, cy) = b.yaw.sin_cos();
        let fwd = V::new(cy, 0., sy);
        let right = V::new(-sy, 0., cy);
        let head = c + fwd * 0.22 - V::new(0., 0.08, 0.);
        flat::ball(head, 0.24, rgb(0x8bc96e));
        for side in [-0.095_f32, 0.095] {
            draw_hero_oval_eye(head + fwd * 0.20 + right * side + V::new(0., 0.02, 0.), 0.038, rgb(0x142419));
        }
    }
}

fn draw_burr_bud(x: f32, y: f32, z: f32, r: f32, t: f32, shake: f32, bloomed: bool) {
    let tremble = if !bloomed && shake > 0.05 { (t * 26.0).sin() * 0.05 * shake } else { 0.0 };
    let wob = (t * 3.2 + x).sin() * 0.03;
    let c = V::new(x + tremble, y + wob, z);
    if bloomed {
        // Opened petals floating cleanly on water!
        for i in 0..5 {
            let a = i as f32 * TAU / 5.0 + t * 0.35;
            flat::ball(c + V::new(a.cos() * r * 0.9, -0.08, a.sin() * r * 0.9), r * 0.45, rgb(0xe88a4a));
        }
    } else {
        flat::ball(c, r, rgb(0xe87434));
        flat::ball(c + V::new(0., r * 0.72, 0.), r * 0.46, rgb(0xf5e8c4));
        for side in [-0.10_f32, 0.10] {
            draw_hero_oval_eye(c + V::new(side, 0.02, r * 0.90), 0.034, rgb(0x211410));
        }
    }
}

fn draw_stone_sluice(x: f32, y: f32, z: f32, opened: bool) {
    let stone = rgb(0x848b84);
    let plug = rgb(0x6d7d69);
    let offset = if opened { 1.35 } else { 0.0 };
    flat::peg(V::new(x - 1.1, y - 0.1, z), V::new(x - 1.1, y + 1.2, z), 0.42, 0.38, 6, stone);
    flat::peg(V::new(x + 1.1, y - 0.1, z), V::new(x + 1.1, y + 1.2, z), 0.42, 0.38, 6, stone);
    flat::ball(V::new(x + offset, y + 0.55, z), 0.62, plug);
}

fn draw_dewdrop_ring(x: f32, y: f32, z: f32, active_next: bool, t: f32) {
    let bob = (t * 3.0).sin() * 0.12;
    let vine = rgb(0x6e9e5c);
    let drop = if active_next { rgb(0x7ef4ff) } else { rgb(0x3ec5e8) };
    let r = 1.08;
    for i in 0..12 {
        let a = i as f32 * TAU / 12.0;
        let p = V::new(x + a.cos() * r, y + bob + a.sin() * r, z);
        flat::ball(p, if i % 2 == 0 { 0.14 } else { 0.09 }, if i % 2 == 0 { drop } else { vine });
    }
}

/// Height of a chime pad above the ground it lies on.
pub const PAD_TOP: f32 = 0.24;
/// Moss of the five chime pads: each note has its own green.
pub const PAD_MOSS: [u32; 5] = [0x5f8443, 0x5b8a78, 0x98985a, 0xa58b5c, 0x827d92];

fn draw_pentatonic_pad(x: f32, y: f32, z: f32, note: usize, glow: f32, solved: bool) {
    let moss = rgb(PAD_MOSS[note]);
    let lit = glow.max(if solved { 0.6 } else { 0.0 });
    let ring = moss.lerp(rgb(0xa8f8ff), lit * 0.9);
    flat::peg(V::new(x, y - 0.12, z), V::new(x, y - 0.12, z) + V::new(0., PAD_TOP + 0.10, 0.), 1.12, 1.05, 16, rgb(0x848d83));
    flat::peg(V::new(x, y + PAD_TOP - 0.03, z), V::new(x, y + PAD_TOP - 0.03, z) + V::new(0., 0.035, 0.), 0.82, 0.78, 16, ring);
}

fn draw_vine_raft(x: f32, y: f32, z: f32) {
    let wood = rgb(0x8c5f36);
    let dark = rgb(0x5e3c1f);
    for i in -2..=2 {
        let lz = z + i as f32 * 0.48;
        flat::peg(V::new(x - 1.7, y, lz), V::new(x + 1.7, y, lz), 0.22, 0.22, 8, if i % 2 == 0 { wood } else { tint(wood, 0.90) });
    }
    for sx in [-1.1_f32, 1.1] {
        flat::peg(V::new(x + sx, y + 0.12, z - 1.15), V::new(x + sx, y + 0.12, z + 1.15), 0.08, 0.08, 6, dark);
    }
}

fn draw_cracked_stone_cage(x: f32, y: f32, z: f32) {
    let stone = rgb(0x9a9c8e);
    let moss = rgb(0x638f48);
    let cap = rgb(0x7e8274);
    flat::peg(V::new(x, y - 0.14, z), V::new(x, y + 0.24, z), 1.48, 1.36, 8, cap);
    flat::peg(V::new(x, y + 0.22, z), V::new(x, y + 0.30, z), 1.32, 1.26, 8, stone);
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0;
        let base = V::new(x + a.cos() * 1.22, y + 0.18, z + a.sin() * 1.22);
        let mid = V::new(x + a.cos() * 1.06, y + 1.32, z + a.sin() * 1.06);
        let top = V::new(x + a.cos() * 0.42, y + 2.12, z + a.sin() * 0.42);
        flat::peg(base, mid, 0.18, 0.15, 7, stone);
        flat::peg(mid, top, 0.15, 0.12, 7, cap);
    }
    flat::ball(V::new(x, y + 2.18, z), 0.52, cap);
    flat::ball(V::new(x, y + 2.38, z), 0.32, moss);
}

#[allow(dead_code)]
fn _scale_ref() -> f32 {
    SCALE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        scene::CURB_TOP_Y,
        story::{CutsceneKind, Story},
        wpe::PropKind,
    };

    #[test]
    fn awakening_requires_12_total_and_3_per_wing() {
        let mut enc = Encounters::new();
        let mut hero = Hero::new();

        // Collect 12 sprites total, but only 2 from East (Hub=1, West=4, NW=4, East=2, North=1 -> 12 total)
        for idx in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 14] {
            enc.sprites[idx].rescued = true;
        }
        assert_eq!(enc.rescued_count(), 12);
        assert_eq!(enc.wing_rescued_counts(), (2, 4, 4));
        assert!(!enc.can_awaken_mother(), "Must NOT awaken Mother with only 2 East sprites");
        for _ in 0..180 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        }
        assert!(!enc.water_mother_awakened);
        assert_eq!(hero.unlocked_forms, 1);

        // Collect 3rd East sprite -> now East=3, West=4, NW=4, total=13 >= 12 -> awakens, once its light has reached
        // the counter!
        enc.sprites[11].rescued = true;
        assert!(enc.can_awaken_mother());
        let waited = (1..=120).find(|_| enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {}).water_mother_just_awakened);
        assert!((60..=90).contains(&waited.expect("she wakes")), "{waited:?}");
        assert!(enc.water_mother_awakened);
        assert!(!enc.water_blessing_received, "blessing waits until Hero resonates at the Sanctuary Pool");
        assert_eq!(hero.unlocked_forms, 1);
        assert_eq!(hero.form, Form::Ink);
    }

    #[test]
    fn a_touch_collects_a_droplet_and_it_goes_home_by_itself() {
        let ws = world_spec();
        let mut enc = Encounters::new();
        let mut hero = Hero::new();
        let spot = ws.sprites[1];
        hero.teleport_to_xyz(spot.x, spot.y_hint, spot.z);
        let ev = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(matches!(ev.sprite_rescued, Some((1, _))) && enc.rescued_count() == 1);
        assert!(enc.bursts.iter().any(|b| b.kind == BurstKind::Droplets), "it splashes where it was");

        // Hero goes on alone: from the first moment the droplet is in the pool, where it rises little by little.
        let mut before = 0.0;
        for tick in 0..90 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            let s = enc.sprites[1];
            assert!((s.x - hero.x).hypot(s.z - hero.z) > 40.0, "tick {tick}: it follows Hero");
            assert!((s.x - SANCTUARY_POOL.0).hypot(s.z - SANCTUARY_POOL.1) < 3.2);
            assert!(s.home >= before && (tick > 10 || smooth(RISES, 1.0, s.home) == 0.0));
            before = s.home;
        }
        assert_eq!(before, 1.0);
        assert_eq!(enc.rescued_count(), 1, "nothing is lost or counted twice");
    }

    /// Everything that is drawn at the pool, `(kind, place)`.
    fn poses(enc: &Encounters) -> Vec<(PropKind, V)> {
        pool::parts(enc).map(|p| (p.kind, p.frame.at)).collect()
    }

    fn height_of(enc: &Encounters, kind: PropKind) -> f32 {
        poses(enc).iter().find(|(k, _)| *k == kind).expect("it is drawn").1.y
    }

    #[test]
    fn every_droplet_that_comes_home_lights_one_more_seat() {
        let mut enc = Encounters::new();
        let mut hero = Hero::new();
        let lit = |enc: &Encounters| enc.seats().iter().filter(|&&s| s >= 1.0).count();
        for (n, idx) in [3, 0, 7, 10].into_iter().enumerate() {
            enc.sprites[idx].rescued = true;
            let (mut before, mut first) = (enc.seats(), None);
            for tick in 0..120 {
                enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
                let now = enc.seats();
                assert!((0..12).all(|i| now[i] >= before[i] && now[i] - before[i] < 0.05), "a light never jumps: {now:?}");
                if now[n] > 0.0 {
                    first.get_or_insert(tick);
                }
                before = now;
            }
            assert!((60..90).contains(&first.unwrap()), "it lights up once the droplet is home, not before: {first:?}");
            assert_eq!(lit(&enc), n + 1);
        }
        assert_eq!(enc.golden_seats(), [0.0; 3], "none of them wears a crown");
        enc.sprites[4].rescued = true;
        for _ in 0..120 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        }
        assert_eq!((lit(&enc), enc.golden_seats()), (5, [1.0, 0.0, 0.0]));

        let mut save = Save::default();
        enc.write_to_save(&mut save);
        let mut again = Encounters::new();
        again.restore_from_save(&save);
        assert_eq!((lit(&again), again.golden_seats()), (5, [1.0, 0.0, 0.0]), "nothing lights up anew after loading");
    }

    #[test]
    fn the_mother_rises_in_a_second_and_stays_up_after_loading() {
        let mut enc = Encounters::new();
        let mut hero = Hero::new();
        for s in &mut enc.sprites[..12] {
            s.rescued = true;
        }
        while !enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {}).water_mother_just_awakened {}
        let (skirt, low) = (height_of(&enc, PropKind::MotherSkirt), height_of(&enc, PropKind::MotherBody));
        let mut before = poses(&enc);
        let swims = |kind| matches!(kind, PropKind::WaterSprite | PropKind::SpriteCrown);
        for tick in 0..240 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            let now = poses(&enc);
            for (a, b) in before.iter().zip(&now).filter(|(a, b)| a.0 == b.0 && !swims(a.0)) {
                assert!((a.1 - b.1).length() < 0.03, "tick {tick}: {:?} leaps", a.0);
            }
            assert!((height_of(&enc, PropKind::MotherSkirt) - skirt).abs() < 1e-4, "the skirt stays on the water");
            before = now;
            if tick >= 62 {
                let up = height_of(&enc, PropKind::MotherBody) - low;
                assert!((up - pool::MOTHER_LIFT).abs() < 0.05, "tick {tick}: she has risen by {up}");
            }
        }
        let mut save = Save::default();
        enc.write_to_save(&mut save);
        let mut again = Encounters::new();
        again.restore_from_save(&save);
        assert!(height_of(&again, PropKind::MotherBody) - low > pool::MOTHER_LIFT - 0.05);
    }

    #[test]
    fn droplets_swim_round_hero_without_leaping() {
        const DT: f32 = 1. / 60.;
        // He stands somewhere in the pool, wades round it with them and against them, or straight through it.
        type Way = Box<dyn Fn(f32) -> (f32, f32)>;
        let mut ways: Vec<Way> = Vec::new();
        for r in [1.9_f32, 2.3, 2.7, 3.1, 3.5, 3.9, 4.25] {
            ways.push(Box::new(move |_| (0.0, r)));
            for speed in [1.8_f32, -1.8] {
                ways.push(Box::new(move |t| ((t * speed / r).cos() * r, (t * speed / r).sin() * r)));
            }
        }
        ways.push(Box::new(|t| (1.9, (t * 0.5).sin() * 3.6)));
        for (w, way) in ways.iter().enumerate() {
            let mut enc = Encounters::new();
            enc.sprites.iter_mut().for_each(|s| s.rescued = true);
            let mut before: Option<Vec<(f32, f32)>> = None;
            let mut touched = 0;
            for tick in 0..60 * 25 {
                let (hx, hz) = way(tick as f32 * DT);
                enc.step_sanctuary(DT, (SANCTUARY_POOL.0 + hx, -0.14, SANCTUARY_POOL.1 + hz));
                if enc.sprites[0].home < 1.0 {
                    continue;
                }
                let now: Vec<_> = enc.sprites.iter().map(|s| (s.x - SANCTUARY_POOL.0, s.z - SANCTUARY_POOL.1)).collect();
                for (i, &(x, z)) in now.iter().enumerate() {
                    let r = x.hypot(z);
                    assert!((pool::SWIM_FROM - 0.12..pool::SWIM_TO + 0.01).contains(&r), "way {w}: droplet {i} is {r} m from the middle");
                    let gap = (x - hx).hypot(z - hz);
                    assert!(gap > 0.50, "way {w}, tick {tick}: droplet {i} is {gap} m from Hero's middle");
                    touched += (gap < pool::SWIM_CLEAR - 0.05) as usize;
                    if let Some(before) = &before {
                        let step = (x - before[i].0).hypot(z - before[i].1);
                        assert!(step < 0.105, "way {w}, tick {tick}: droplet {i} leaps {step} m");
                    }
                }
                before = Some(now);
            }
            assert!(touched < 60 * 25 * 15 / 100, "way {w}: too close to him for {touched} pictures");
        }
    }

    /// Until 0.1.0-dev.30 droplets followed Hero until he brought them to the pool.
    #[test]
    fn droplets_that_followed_hero_in_an_old_save_count_as_collected() {
        let mut save = Save::default();
        save.set_world("v2_sprites_rescued", 0b0111_1111_1111_u16.to_string());
        save.set_world("v2_sprites_delivered", 0b0011_u16.to_string());
        save.set_world("v2_mother_awake", "0");
        let mut enc = Encounters::new();
        enc.restore_from_save(&save);
        assert_eq!(enc.rescued_count(), 11);
        assert!(!enc.can_awaken_mother());
        save.set_world("v2_sprites_rescued", 0b1111_1111_1111_u16.to_string());
        enc.restore_from_save(&save);
        assert!(enc.can_awaken_mother());
        let mut hero = Hero::new();
        let woke = (0..120).any(|_| enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {}).water_mother_just_awakened);
        assert!(woke, "nobody has to be brought home any more");
    }

    #[test]
    fn purposeful_two_burr_buds_show_droplet_bubble_and_bloom_in_water() {
        let ws = world_spec();
        let mut enc = Encounters::new();
        let mut hero = Hero::new();
        assert_eq!(enc.burr_buds.len(), 3, "Strictly 3 purposeful Burr-Buds (Hub #1, NW #8, East L02 Spring Bounce Lily)");

        // 1. Approach Hub Burr-Bud #0 -> water-droplet speech bubble proximity fades in
        let b0 = enc.burr_buds[0];
        hero.teleport_to(b0.x + 1.8, b0.z + 1.2);
        for _ in 0..30 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        }
        assert!(enc.bud_near_hero[0] > 0.75, "Proximity must raise bud_near_hero[0] for droplet bubble");
        assert!(!enc.is_sprite_unlocked(SpriteCondition::InsideHubBud));

        // Lying on the stone curb, it is not in the water yet.
        (enc.burr_buds[0].x, enc.burr_buds[0].z) = (SANCTUARY_POOL.0 + CURB_RADIUS, SANCTUARY_POOL.1);
        enc.burr_buds[0].y = CURB_TOP_Y + enc.burr_buds[0].radius;
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(!enc.bud_bloomed[0]);

        // 2. Push Hub Burr-Bud #0 into Sanctuary Pool -> blooms & unlocks Sprite #1
        enc.burr_buds[0].x = SANCTUARY_POOL.0 + 1.2;
        enc.burr_buds[0].z = SANCTUARY_POOL.1 + 1.0;
        enc.burr_buds[0].y = WATER_LEVEL + enc.burr_buds[0].radius;
        let ev = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.bud_bloomed[0]);
        assert!(matches!(ev.bud_just_bloomed, Some((0, _))));
        assert!(enc.is_sprite_unlocked(SpriteCondition::InsideHubBud));

        // 3. NW Burr-Bud #1 in Dry Dew Basin BEFORE opening sluice -> must NOT bloom!
        let (bx, bz) = ws.nw_dry_basin_pos;
        enc.burr_buds[1].x = bx;
        enc.burr_buds[1].z = bz;
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(!enc.bud_bloomed[1]);
        assert!(!enc.nw_basin_filled);

        // 4. Open NW sluice via A-key -> basin fills first, then Burr-Bud #1 blooms & frees Sprite #8!
        let (sx, sz) = ws.nw_sluice_pos;
        hero.teleport_to(sx + 0.8, sz + 0.8);
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.near_nw_sluice);
        assert!(enc.try_interact_a(&mut |_| {}));
        // One after the other: the water arrives, the bowl fills, the bud hops in and blooms.
        let mut order = Vec::new();
        for tick in 0..60 * 5 {
            let ev = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            assert!(!enc.bud_bloomed[1] || enc.nw_basin_filled, "it blooms on water only");
            order.extend(ev.nw_basin_fills.then_some(("fills", tick)));
            order.extend(ev.nw_basin_just_filled.then_some(("full", tick)));
            order.extend(matches!(ev.bud_just_bloomed, Some((1, _))).then_some(("blooms", tick)));
        }
        assert_eq!(order.iter().map(|o| o.0).collect::<Vec<_>>(), ["fills", "full", "blooms"], "{order:?}");
        assert!(order[2].1 < 60 * 4, "{order:?}");
        assert!(enc.is_sprite_unlocked(SpriteCondition::InsideNwBudBasin));
    }

    #[test]
    fn west_dual_gate_waterwheel_and_24s_timed_8_rings_work() {
        let ws = world_spec();
        let mut enc = Encounters::new();
        let mut hero = Hero::new();

        // 1. Dual-gate waterwheel (#4): debris alone is insufficient
        let (dx, dz) = ws.west_wheel_debris_pos;
        hero.teleport_to(dx + 0.5, dz + 0.5);
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.near_west_debris);
        assert!(enc.try_interact_a(&mut |_| {}));
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(!enc.west_waterwheel_active, "Waterwheel needs BOTH debris cleared AND sluice opened");

        // Open West stone sluice -> activates waterwheel & raises dock (unlock_id = 3)
        let (sx, sz) = ws.west_sluice_pos;
        hero.teleport_to(sx + 0.5, sz + 0.5);
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.near_west_sluice);
        assert!(enc.try_interact_a(&mut |_| {}));
        let ev_w = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.west_waterwheel_active);
        assert!(ev_w.west_waterwheel_just_activated);
        // First the water has to reach the wheel. Then the dock rises, and carries Hero up if he stands on it.
        let (deck, low) = (works::dock_deck(), works::dock_top(0.0));
        assert_eq!(enc.unlocked_platforms & (1 << 3), 0);
        assert_eq!(enc.dynamic_floor(deck.x, deck.z, low), Some(low));
        let (mut top, mut ticks) = (low, 0);
        while enc.unlocked_platforms & (1 << 3) == 0 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            let now = enc.dynamic_floor(deck.x, deck.z, top).expect("it never slips away from under him");
            assert!((0.0..0.05).contains(&(now - top)), "it rises smoothly, not by {} m at once", now - top);
            (top, ticks) = (now, ticks + 1);
            assert!(ticks < 60 * 5, "the dock never arrives");
        }
        assert_eq!(top, deck.top_y);
        assert!(enc.is_sprite_unlocked(SpriteCondition::WestWaterwheelLift));

        // 2. 20s Timed 8-Ring Dewdrop Dash (#5★): walking underneath does NOT start it; jumping through Ring 0 does!
        let (rx, ry, rz) = enc.west_ring_start_world_pos();
        hero.teleport_to_xyz(rx, ry, rz);
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(!enc.west_rings_active, "walking flat under Ring 0 must NOT start the ring countdown");
        hero.height = 0.95;
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.west_rings_active);
        assert!(enc.west_rings_timer > WEST_RINGS_DURATION - 1.0);
        // Letting the timer expire resets the rings and keeps Crown Sprite #5★ locked!
        enc.west_rings_timer = 0.005;
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(!enc.west_rings_active && enc.west_rings_passed == 0 && !enc.west_rings_completed);
        assert!(!enc.is_sprite_unlocked(SpriteCondition::WestTimedRings));
        // Wait for the brief reset flash to clear, then retry by jumping through Ring 0 and all 8 rings!
        for _ in 0..60 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        }
        hero.teleport_to_xyz(rx, ry, rz);
        hero.height = 0.95;
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.west_rings_active);
        let mut completed_ev = false;
        for ri in 0..ws.west_rings.len() {
            let (gx, gy, gz) = enc.west_ring_world_pos(ri);
            hero.teleport_to_xyz(gx, gy, gz);
            hero.height = 0.95;
            let ev_r = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            if ev_r.west_rings_just_completed {
                completed_ev = true;
            }
        }
        assert!(completed_ev && enc.west_rings_completed);
        assert!(enc.is_sprite_unlocked(SpriteCondition::WestTimedRings));
    }

    #[test]
    fn nw_hide_and_seek_chase_and_5_tone_pentatonic_pads_work() {
        let ws = world_spec();
        let mut enc = Encounters::new();
        let mut hero = Hero::new();

        // 1. Hide-and-seek 3 tags (#7)
        assert!(!enc.is_sprite_unlocked(SpriteCondition::NwChaseSpirit));
        for stage in 0..3usize {
            let (wx, wz) = ws.nw_chase_waypoints[stage];
            hero.teleport_to(wx, wz);
            enc.nw_chase_cooldown = 0.0;
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            assert_eq!(enc.nw_chase_stage, (stage + 1) as u8);
        }
        assert!(enc.is_sprite_unlocked(SpriteCondition::NwChaseSpirit));
        let final_wp = ws.nw_chase_waypoints[3];
        assert!((enc.sprites[6].x - final_wp.0).abs() < 0.01 && (enc.sprites[6].z - final_wp.1).abs() < 0.01);

        // 2. 5-tone pentatonic chime pads (#9)
        let step_pad = |enc: &mut Encounters, hero: &mut Hero, pad: usize| -> EncounterEvents {
            let (px, pz) = ws.nw_music_pads[pad];
            hero.teleport_to(px, pz);
            let ev = enc.step(1. / 60., hero, [0.0, 0.0], &mut |_| {});
            // Step off pad cleanly before next note
            hero.teleport_to(ws.nw_music_center.0, ws.nw_music_center.1);
            enc.step(1. / 60., hero, [0.0, 0.0], &mut |_| {});
            ev
        };
        // Round 0: [0, 2, 4]
        for &p in &NW_MUSIC_ROUND0 {
            step_pad(&mut enc, &mut hero, p as usize);
        }
        assert_eq!(enc.nw_music_round, 1);
        // Wrong note resets step cleanly
        step_pad(&mut enc, &mut hero, 0);
        assert_eq!(enc.nw_music_step, 0);
        // Round 1: [1, 3, 2, 4]
        let mut solved = false;
        for &p in &NW_MUSIC_ROUND1 {
            if step_pad(&mut enc, &mut hero, p as usize).nw_music_just_solved {
                solved = true;
            }
        }
        assert!(solved && enc.nw_music_completed);
        assert!(enc.is_sprite_unlocked(SpriteCondition::NwMusicalPads));
    }

    #[test]
    fn east_fragile_pillars_ice_slalom_and_periodic_snow_gust_shelter_work() {
        let ws = world_spec();
        let mut enc = Encounters::new();
        let mut hero = Hero::new();

        // 1. Crackable Mossy Stomp Pillar (#45): 3 jump-stomps crack it open, collapse it underground & drop motes!
        let fp0 = enc.fragile_pillars[0];
        let mut total_motes = 0u32;
        for hit in 1..=3u8 {
            // Start cleanly airborne well above the pillar top
            hero.teleport_to_xyz(fp0.x, fp0.top_y + 2.0, fp0.z);
            hero.extra_floor = None;
            hero.height = 2.0;
            hero.vy = 0.0;
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            // Land onto top of pillar
            let top_now = enc.fragile_pillars[0].top();
            hero.teleport_to_xyz(fp0.x, top_now, fp0.z);
            hero.extra_floor = enc.dynamic_floor(fp0.x, fp0.z, top_now);
            hero.height = 0.0;
            hero.vy = -1.2;
            let ev = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            total_motes += ev.bonus_motes.iter().map(|(n, _)| *n).sum::<u32>();
            assert_eq!(enc.fragile_pillars[0].hits, hit);
            // Jump back up off the pillar and wait out hit debounce
            for _ in 0..16 {
                hero.extra_floor = None;
                hero.height = 2.0;
                enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
            }
        }
        assert_eq!(enc.fragile_pillars[0].phase, FragilePhase::Cracked);
        assert!(total_motes >= 6, "cracking mossy pillar must reward stamina motes (got {total_motes})");
        for _ in 0..45 {
            enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        }
        assert!(enc.fragile_pillars[0].sink >= 1.0);
        assert!(enc.fragile_pillars[0].top() < terrain(fp0.x, fp0.z), "the ground has closed over it");
        assert!(enc.dynamic_floor(fp0.x, fp0.z, fp0.top_y).is_none());

        // 2. East 6-Gate Glaze-Ice Downhill Slalom (#13)
        let (sx, sy, sz) = ws.east_slalom_start;
        hero.teleport_to_xyz(sx, sy, sz);
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.east_slalom_active);
        let mut slalom_done = false;
        for &(gx, gy, gz, _) in &ws.east_slalom_gates {
            hero.teleport_to_xyz(gx, gy, gz);
            if enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {}).east_slalom_just_completed {
                slalom_done = true;
            }
        }
        assert!(slalom_done && enc.east_slalom_completed);
        assert!(enc.is_sprite_unlocked(SpriteCondition::EastIceSlalom));

        // 3. East High-Altitude Periodic Snow-Gust (#14): unsheltered pushed vs sheltered protected
        enc.east_wind_cycle_t = 6.5; // Peak of 3s gust window (5s..8s)
        assert!(enc.east_wind_gust_strength() > 0.9);
        let shelter = ws.east_wind_shelters[0];
        // Unsheltered 8m away at +108m
        hero.teleport_to_xyz(shelter.0 + 8.0, EAST_WIND_START_Y + 3.0, shelter.2);
        hero.vx = 0.0;
        enc.step(0.25, &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(hero.vx > 0.5, "Unsheltered Hero at >= +105m must be pushed by periodic snow gust");

        // Sheltered behind #38 full-snow pine / #46 stone wall
        hero.teleport_to_xyz(shelter.0 + 0.8, shelter.1.max(EAST_WIND_START_Y + 1.0), shelter.2 + 0.8);
        hero.vx = 0.0;
        enc.east_wind_cycle_t = 6.5;
        assert!(enc.is_sheltered_from_east_wind(hero.x, hero.floor() + hero.height, hero.z));
        enc.step(0.25, &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(hero.vx.abs() < 0.01, "Sheltered Hero must stay protected from snow gust");
    }

    #[test]
    fn north_waterfall_cleft_blocks_ink_and_admits_water_form() {
        let ws = world_spec();
        let (nwx, nwy, nwz) = ws.north_waterfall_cleft;
        let mut enc = Encounters::new();
        let mut hero = Hero::new();

        // Origin Ink gets pushed back out of waterfall cleft and cannot rescue #15★
        hero.form = Form::Ink;
        hero.teleport_to_xyz(nwx + 1.0, nwy, nwz + 1.0);
        enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!((hero.x - nwx).hypot(hero.z - nwz) >= 4.1);
        assert!(!enc.sprites[14].rescued);

        // Form::Water glides upstream and rescues Gold Crown Sprite #15★!
        hero.unlocked_forms = 2;
        hero.form = Form::Water;
        hero.teleport_to_xyz(nwx, nwy, nwz);
        let ev = enc.step(1. / 60., &mut hero, [0.0, 0.0], &mut |_| {});
        assert!(enc.sprites[14].rescued);
        assert!(matches!(ev.sprite_rescued, Some((14, _))));
    }

    #[test]
    fn top_right_hud_droplet_hidden_at_zero_then_flies_and_bumps_on_rescue() {
        let ws = world_spec();
        let mut env = Environment::new();
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        // Hidden at 0!
        assert_eq!(story.hud_droplet.displayed_count, 0);
        assert_eq!(story.hud_droplet.visible_alpha, 0.0);
        assert!(story.hud_droplet.flying.is_empty());

        // Rescue West Reed Island sprite #2 via normal Story::step
        let sp1 = ws.sprites[1];
        hero.teleport_to_xyz(sp1.x, sp1.y_hint, sp1.z);
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(story.encounters.sprites[1].rescued);
        assert_eq!(story.hud_droplet.flying.len(), 1, "Rescuing a sprite must launch a flying droplet orb");
        assert_eq!(story.hud_droplet.displayed_count, 0, "Counter waits until flying droplet lands!");

        // Advance ~0.80s so the orb completes its 0.72s Bézier flight and lands on the top-right icon
        for _ in 0..48 {
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        }
        assert!(story.hud_droplet.flying.is_empty());
        assert_eq!(story.hud_droplet.displayed_count, 1);
        assert!(story.hud_droplet.visible_alpha > 0.9);
        assert!(story.hud_droplet.icon_bounce > 0.0 || story.hud_droplet.ripple_age < 1.0);

        // Trigger a puzzle causal focus cutscene and confirm it lasts ~1.5s
        story.encounters.bud_bloomed[0] = false;
        story.encounters.burr_buds[0].x = SANCTUARY_POOL.0;
        story.encounters.burr_buds[0].z = SANCTUARY_POOL.1;
        story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        assert!(matches!(story.cutscene.map(|c| c.kind), Some(CutsceneKind::PuzzleFocus(1))));
    }

    #[test]
    fn a_stranded_bud_goes_home_while_hero_sees_neither_place() {
        let (home, goal) = ((0.0, 0.0), (0.0, -20.0));
        // It lies 40 m from home; Hero stands beside it, at home, and half way.
        for (hero, goes) in [(39.0, false), (1.0, false), (20.0, true)] {
            let mut bud = Encounters::new().burr_buds[0];
            (bud.x, bud.z, bud.settled) = (40.0, 0.0, true);
            keep_bud_in_reach(&mut bud, home, goal, (hero, 0.0), 1. / 60.);
            assert_eq!(bud.x.hypot(bud.z) < 1.0, goes, "Hero {hero} m from its home");
        }
    }

    #[test]
    fn all_15_sprites_and_new_puzzle_flags_persist_across_save_roundtrip() {
        let hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        story.encounters.sprites[0].rescued = true;
        story.encounters.sprites[14].rescued = true;
        story.encounters.bud_bloomed = [true, true, true];
        story.encounters.west_wheel_debris_cleared = true;
        story.encounters.west_sluice_opened = true;
        story.encounters.west_rings_completed = true;
        story.encounters.nw_chase_stage = 2;
        story.encounters.nw_sluice_opened = true;
        story.encounters.nw_music_completed = true;
        story.encounters.east_slalom_completed = true;

        let mut save = Save::default();
        story.write_to_save(&hero, &mut save);
        let text = save.serialize_for_test();
        let mut reloaded = Save::default();
        reloaded.deserialize_for_test(&text);

        let mut hero2 = Hero::new();
        let mut story2 = Story::new();
        story2.restore_from_save(&reloaded, Some(&mut hero2));

        assert!(story2.encounters.sprites[0].rescued);
        assert!(story2.encounters.sprites[14].rescued && !story2.encounters.sprites[1].rescued);
        let at_home = story2.encounters.sprites.iter().filter(|s| s.home == 1.0).count();
        assert_eq!(at_home, 2, "what was collected before is in the pool from the start");
        assert_eq!(story2.encounters.bud_bloomed, [true, true, true]);
        assert!(story2.encounters.west_wheel_debris_cleared && story2.encounters.west_sluice_opened);
        assert!(story2.encounters.west_rings_completed);
        assert_eq!(story2.encounters.nw_chase_stage, 2);
        let wp2 = world_spec().nw_chase_waypoints[2];
        assert!((story2.encounters.sprites[6].x - wp2.0).abs() < 0.01);
        assert!(story2.encounters.nw_sluice_opened && story2.encounters.nw_music_completed);
        assert!(story2.encounters.east_slalom_completed);
        assert_eq!(story2.hud_droplet.displayed_count, 2);
        assert_eq!(story2.hud_droplet.visible_alpha, 1.0);
    }
}
