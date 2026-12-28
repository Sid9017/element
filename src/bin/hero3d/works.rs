//! What Hero sets going in Chapter 1: the shortcut logs (#43), the fragile pillars (#45), the ice slalom (#47, #61), the
//! moss dock at the waterwheel (#49), the two sluices (#51) and the bowl that one of them fills, the dewdrop rings (#52),
//! the chime pads and their capstone (#56, #62), the twig jam (#60), the bramble (#36) and the stone cage (#37).
//!
//! `Encounters` knows what has happened. Here is how far each of them has got since, how its models stand meanwhile, and
//! what of it Hero stands on or bumps into: always what he sees.
use super::{
    encounters::{Burst, BurstKind, Encounters, FragilePhase, FragilePillarState, PAD_MOSS, PAD_TOP, WEST_RINGS_DURATION},
    garden::{drawn_ground, lane_across},
    pose::{falls, mix, Frame, Posed},
    scene::{smooth, terrain, WHEEL_WATER_LEVEL},
    sound::Sfx,
    world_spec::{world_spec, SolidPlatform},
    wpe::PropKind,
};
use raylib_sys::Vector3 as V;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How far each of them has got, `0..1`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Works {
    /// The three East Mountain shortcut logs have fallen over the cliff (`L08`, `L11`, `L16`).
    pub logs: [f32; 3],
    /// The twigs that jammed the wheel have drifted off.
    jam: f32,
    /// The round stones of the two sluices have rolled aside, in the west and in the north-west …
    discs: [f32; 2],
    /// … and the water behind them has run down to where it is needed.
    pub runs: [f32; 2],
    /// How fast the waterwheel turns, against its full speed.
    pub wheel: f32,
    /// The dock has risen.
    pub dock: f32,
    /// The stone bowl is full.
    pub basin: f32,
    bramble: f32,
    cage: f32,
    /// How far each dewdrop ring has grown. The first one starts the dash.
    rings: [f32; 9],
    /// Seconds since Hero ran through each gate of the slalom.
    gates: [f32; 6],
    /// How brightly the crystal shines that starts it.
    crystal: f32,
}

/// Seconds that each of them takes.
const LOG_FALLS: f32 = 0.95;
const JAM_DRIFTS: f32 = 1.3;
const DISC_ROLLS: f32 = 0.65;
/// The share of its way after which a stone lets the water pass.
const ROLLED: f32 = 0.6;
const WATER_RUNS: [f32; 2] = [0.7, 0.9];
const WHEEL_STARTS: f32 = 1.4;
const DOCK_RISES: f32 = 1.5;
pub const BASIN_FILLS: f32 = 1.2;
const BRAMBLE_BREAKS: f32 = 0.95;
const CAGE_FALLS: f32 = 0.60;

/// Lets `value` go on to its end, which it reaches within `secs`. `true` in the step in which it does.
fn goes_on(value: &mut f32, secs: f32, dt: f32) -> bool {
    let before = *value;
    *value = (before + dt / secs).min(1.0);
    before < 1.0 && *value >= 1.0
}

impl Works {
    /// Everything at its end: how a loaded game finds it.
    pub fn settled(enc: &Encounters) -> Self {
        let done = |yes: bool| yes as u8 as f32;
        Self {
            logs: enc.east_log_kicked.map(done),
            jam: done(enc.west_wheel_debris_cleared),
            discs: [done(enc.west_sluice_opened), done(enc.nw_sluice_opened)],
            runs: [done(enc.west_sluice_opened), done(enc.nw_sluice_opened)],
            wheel: done(enc.west_waterwheel_active),
            dock: done(enc.west_waterwheel_active),
            basin: done(enc.nw_basin_filled),
            bramble: done(enc.west_bramble_broken),
            cage: done(enc.nw_cage_broken),
            rings: std::array::from_fn(|k| done(k == 0 && !enc.west_rings_completed)),
            gates: [9.0; 6],
            crystal: 0.0,
        }
    }

    /// Seconds until the dock is up, once stone, twigs and wheel are free.
    pub fn dock_is_up_in(&self) -> f32 {
        let left = |now: f32, goal: f32, secs: f32| (goal - now).max(0.0) * secs;
        left(self.discs[0], ROLLED, DISC_ROLLS)
            + left(self.runs[0], 0.8, WATER_RUNS[0])
            + left(self.wheel, 0.25, WHEEL_STARTS)
            + left(self.dock, 1.0, DOCK_RISES)
    }
}

/// Lets everything that Hero has set going go on for `dt` seconds.
pub fn step(enc: &mut Encounters, dt: f32, play: &mut impl FnMut(Sfx)) {
    let mut w = enc.works;
    let mut burst = |kind: BurstKind, at: V| enc.bursts.push(Burst { kind, pos: [at.x, at.y, at.z], age: 0.0 });

    for i in 0..3 {
        if enc.east_log_kicked[i] {
            let before = falls(w.logs[i]);
            goes_on(&mut w.logs[i], LOG_FALLS, dt);
            // It strikes the edge, and dust flies along it.
            if before < 0.99 && w.logs[i] >= LANDS && w.logs[i] - dt / LOG_FALLS < LANDS {
                let log = Trunk::of(i);
                for along in [0.0, 1.6, 3.4] {
                    let (x, z) = (log.pivot.x + log.out.0 * along, log.pivot.z + log.out.1 * along);
                    burst(BurstKind::Dust, V::new(x, log.pivot.y + 0.1, z));
                }
                play(Sfx::EarthThud);
            }
        }
    }

    // West: the jam drifts off, the stone rolls aside, water runs to the wheel, the wheel turns, the dock rises.
    if enc.west_wheel_debris_cleared {
        goes_on(&mut w.jam, JAM_DRIFTS, dt);
    }
    for (i, open) in [enc.west_sluice_opened, enc.nw_sluice_opened].into_iter().enumerate() {
        if open {
            goes_on(&mut w.discs[i], DISC_ROLLS, dt);
        }
        if w.discs[i] > ROLLED {
            goes_on(&mut w.runs[i], WATER_RUNS[i], dt);
        }
    }
    if enc.west_waterwheel_active && w.runs[0] > 0.8 {
        goes_on(&mut w.wheel, WHEEL_STARTS, dt);
    }
    if w.wheel > 0.25 {
        goes_on(&mut w.dock, DOCK_RISES, dt);
    }
    // North-west: the water fills the bowl from below.
    if w.runs[1] >= 1.0 {
        goes_on(&mut w.basin, BASIN_FILLS, dt);
    }

    if enc.west_bramble_broken {
        goes_on(&mut w.bramble, BRAMBLE_BREAKS, dt);
    }
    if enc.nw_cage_broken {
        goes_on(&mut w.cage, CAGE_FALLS, dt);
    }

    // The rings come one after another, and burst when Hero has jumped through them or time is up.
    for k in 0..w.rings.len() {
        let before = w.rings[k];
        let stands = match k {
            0 => !enc.west_rings_active && !enc.west_rings_completed,
            // Rings bloom in a crisp wave once Hero jumps through Ring 0; whatever stands stays until passed or reset.
            _ => enc.west_rings_active && k > enc.west_rings_passed as usize && (before > 0.0 || WEST_RINGS_DURATION - enc.west_rings_timer > 0.10 * (k - 1) as f32),
        };
        w.rings[k] = if stands { (before + dt / RING_GROWS).min(1.0) } else { (before - dt / RING_BURSTS).max(0.0) };
        if !stands && before >= 1.0 {
            burst(BurstKind::Droplets, ring_stands(k, ring_floor(k, enc.unlocked_platforms)) + V::new(0.0, RING_MIDDLE, 0.0));
        }
    }

    let passed = enc.east_slalom_gates_passed as usize;
    for (g, age) in w.gates.iter_mut().enumerate() {
        *age = if g < passed && *age < 0.0 { 0.0 } else { (*age + dt).min(9.0) };
        if g >= passed && !enc.east_slalom_completed {
            *age = -1.0; // still to come
        }
    }
    let shines = if enc.east_slalom_active { 1.0 } else { 0.0 };
    w.crystal += (shines - w.crystal) * (1.0 - (-5.0 * dt).exp());
    enc.works = w;
}

// ---------------------------------------------------------------------------------------------------------------------
// Shortcut logs (#43)
// ---------------------------------------------------------------------------------------------------------------------

/// The share of its fall after which a log strikes the edge (`pose::falls`).
const LANDS: f32 = 0.72;
/// How steeply a dead trunk stands before Hero kicks it over.
const TRUNK_LEANS: f32 = 1.16;
/// Half the length of the model, how high its axis lies and how high its upper side.
const TRUNK_HALF: f32 = 5.46;
const TRUNK_AXIS: f32 = 0.83;
const TRUNK_TOP: f32 = 1.556;
/// That much of it is in the ground while it stands, and that broad it is there.
const TRUNK_ROOT: f32 = 1.1;
pub const TRUNK_RADIUS: f32 = 0.75;

/// Where a shortcut log turns over.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    /// The point of its axis that stays where it is.
    pub pivot: V,
    /// The way it falls.
    pub out: (f32, f32),
    /// How it is stretched along its axis.
    long: f32,
}

impl Trunk {
    pub fn of(i: usize) -> Self {
        let p = log_deck(i);
        let (s, c) = p.yaw.sin_cos();
        let back = p.rx - TRUNK_ROOT;
        let pivot = V::new(p.x - c * back, p.top_y - TRUNK_TOP + TRUNK_AXIS, p.z - s * back);
        Self { pivot, out: (c, s), long: p.rx / TRUNK_HALF }
    }

    /// How it stands once it has fallen that far, `0..1`. Its rotten, broken end points outwards.
    fn posed(&self, fallen: f32) -> Posed {
        let lies = Frame::upright(self.pivot, (-self.out.0).atan2(-self.out.1));
        let root = TRUNK_HALF * self.long - TRUNK_ROOT;
        let frame = lies.pitched(TRUNK_LEANS * (1.0 - falls(fallen))).at_point([0.0, -TRUNK_AXIS, -root]);
        Posed::new(PropKind::ShortcutLog, frame, 6.2).sized(1.0, 1.0, self.long)
    }
}

/// The deck that a fallen log gives (`0 -> bit 1`, `1 -> bit 2`, `2 -> bit 6`).
pub fn log_deck(i: usize) -> &'static SolidPlatform {
    let uid = match i {
        0 => 1,
        1 => 2,
        _ => 6,
    };
    world_spec().platforms.iter().find(|p| p.unlock_id == uid).expect("every kick log becomes a bridge")
}

// ---------------------------------------------------------------------------------------------------------------------
// Fragile pillars (#45)
// ---------------------------------------------------------------------------------------------------------------------

/// Height of the model up to the moss Hero stands on, and its radius there.
const PILLAR_TOP: f32 = 1.862;
pub const PILLAR_RADIUS: f32 = 1.30;
/// How far a cracked pillar sinks: until the ground has closed completely over it.
const PILLAR_SINKS: f32 = 1.65;

impl FragilePillarState {
    /// How far it has sagged from stomps or sunk into the ground once cracked.
    pub fn sunk(&self) -> f32 {
        match self.phase {
            FragilePhase::Intact => self.hits as f32 * 0.07,
            FragilePhase::Cracked => 0.14 + (PILLAR_SINKS - 0.14) * (self.sink * self.sink),
        }
    }

    /// Height of the moss on it just now.
    pub fn top(&self) -> f32 {
        self.top_y - self.sunk()
    }
}

fn pillar(i: usize, fp: &FragilePillarState, t: f32) -> Option<Posed> {
    if fp.phase == FragilePhase::Cracked && fp.sink >= 1.0 {
        return None;
    }
    let shakes = if fp.phase == FragilePhase::Cracked {
        0.9 * (1.0 - fp.sink)
    } else if fp.hits >= 2 {
        0.35 + 0.65 * fp.shake
    } else {
        fp.shake
    };
    let sways = V::new((t * 47.0).sin(), 0.0, (t * 53.0 + 1.0).sin()) * (0.04 * shakes);
    let tilt = if fp.phase == FragilePhase::Cracked {
        0.14 * fp.sink * fp.sink
    } else if fp.hits >= 2 {
        0.045 * (t * 21.0).sin()
    } else {
        0.0
    };
    let tint = match fp.hits {
        0 => [1.0, 1.0, 1.0],
        1 => [0.96, 0.92, 0.86],
        _ => [0.90, 0.84, 0.76],
    };
    let frame = Frame::upright(V::new(fp.x, fp.top() - PILLAR_TOP, fp.z) + sways, i as f32 * 2.2 + 0.4).rolled(tilt);
    Some(Posed::new(PropKind::MossPillar, frame, 2.4).tinted(tint))
}

// ---------------------------------------------------------------------------------------------------------------------
// Ice slalom (#47, #61)
// ---------------------------------------------------------------------------------------------------------------------

/// Where the icicles hang in a gate, and how long they are.
const ICICLES_AT: [f32; 3] = [0.0, 2.333, 0.0];
const ICICLES_LONG: f32 = 0.616;

/// How a gate of the slalom stands: its arch spans the lane, which runs through it.
pub fn gate_turned(yaw: f32) -> f32 {
    -(yaw + FRAC_PI_2)
}

fn icicles(enc: &Encounters, g: usize) -> Posed {
    let (x, y, z, yaw) = world_spec().east_slalom_gates[g];
    let (t, age) = (enc.timer, enc.works.gates[g]);
    // A gust of Hero sets them swinging and ringing.
    let swings = if age >= 0.0 { 0.42 * (-1.5 * age).exp() * (6.5 * age).sin() } else { 0.0 };
    let next = enc.east_slalom_active && g == enc.east_slalom_gates_passed as usize;
    let calls = if next { 0.75 + 0.25 * (t * 5.0).sin() } else { 0.0 };
    let rung = if age >= 0.0 && (enc.east_slalom_active || enc.east_slalom_completed) { 0.45 } else { 0.0 };
    let size = 1.0 + 0.10 * calls;
    let frame = Frame::upright(V::new(x, y - GATE_FEET, z), gate_turned(yaw))
        .at_point(ICICLES_AT)
        .pitched(swings + 0.03 * (t * 1.1 + g as f32).sin())
        .at_point([0.0, -ICICLES_LONG * size, 0.0]);
    let tint = mix(mix([1.0; 3], [1.06, 1.26, 1.24], rung), [0.95, 1.55, 1.60], calls);
    Posed::new(PropKind::SlalomIcicles, frame, 0.9).sized(size, size, size).tinted(tint)
}

/// A gate stands that far below the point that `world_spec` gives it.
pub const GATE_FEET: f32 = 0.18;

/// Where the crystal stands that starts the slalom: beside the lane, on the side away from the camera.
pub fn crystal_stands() -> V {
    let (x, _, z) = world_spec().east_slalom_start;
    let (x, z) = (x + 0.25, z - 1.45);
    let foot = (0..8).map(|k| k as f32 * TAU / 8.0).map(|a| terrain(x + 0.36 * a.cos(), z + 0.36 * a.sin()));
    V::new(x, foot.fold(terrain(x, z), f32::min) - 0.10, z)
}

/// How far the crystal is turned.
pub const CRYSTAL_TURNED: f32 = 0.5;

fn crystal(enc: &Encounters) -> Posed {
    let lit = enc.works.crystal * (0.85 + 0.15 * (enc.timer * 4.0).sin());
    let frame = Frame::upright(crystal_stands(), CRYSTAL_TURNED);
    Posed::new(PropKind::IceCrystal, frame, 1.2).tinted(mix([0.92, 0.98, 1.04], [0.95, 1.55, 1.65], lit))
}

// ---------------------------------------------------------------------------------------------------------------------
// Waterwheel (#27): twig jam (#60), sluice (#51), dock (#49)
// ---------------------------------------------------------------------------------------------------------------------

/// Height of the planks over the lowest point of the dock, and how deep it lies in the water.
const DOCK_PLANKS: f32 = 0.70;
const DOCK_DRAFT: f32 = 0.35;

/// The deck the dock gives once it has risen.
pub fn dock_deck() -> &'static SolidPlatform {
    world_spec().platforms.iter().find(|p| p.unlock_id == 3).expect("the dock rises at the waterwheel")
}

/// Height of its planks when it has risen that far.
pub fn dock_top(risen: f32) -> f32 {
    let floats = WHEEL_WATER_LEVEL - DOCK_DRAFT + DOCK_PLANKS;
    floats + (dock_deck().top_y - floats) * smooth(0.0, 1.0, risen)
}

/// Half the width of the spring that carries it, along the dock and across it. It wells up under its eastern half: the
/// lane through the basin stays free.
pub const SPRING_WIDE: [f32; 2] = [1.85, 1.60];
const SPRING_ASIDE: f32 = 0.95;

/// Where the spring rises out of the water.
pub fn spring_stands() -> V {
    let p = dock_deck();
    let (s, c) = p.yaw.sin_cos();
    V::new(p.x + c * SPRING_ASIDE, WHEEL_WATER_LEVEL, p.z + s * SPRING_ASIDE)
}

/// How tall it stands while the dock has risen that far: up to the beams under the planks.
pub fn spring_tall(risen: f32) -> f32 {
    (dock_top(risen) - DOCK_PLANKS + 0.12 - WHEEL_WATER_LEVEL).max(0.0)
}

/// The current runs into its paddles from the south-west, and Hero sees it at an angle. The forks are made taller than the
/// model has them, which lifts most of the wheel out of the water.
const WHEEL_TURNED: f32 = 0.90;
const WHEEL_SIZE: f32 = 1.38;
const FORKS_TALLER: f32 = 1.20;
/// How high the axle lies over the feet of the forks in the model.
const WHEEL_HUB: f32 = 0.733;
/// How fast it turns, in radians a second: its rim is a little slower than the water.
pub const WHEEL_SPEED: f32 = 1.6;

/// Where the forks of the waterwheel stand, how they are turned, and how they are stretched.
pub fn forks_stand() -> (V, f32, [f32; 3]) {
    let (x, z) = world_spec().west_waterwheel_pos;
    (V::new(x, terrain(x, z) - 0.08, z), WHEEL_TURNED, [WHEEL_SIZE, WHEEL_SIZE * FORKS_TALLER, WHEEL_SIZE])
}

/// It turns about its axle, its lower paddles going with the current.
fn wheel(enc: &Encounters) -> Posed {
    let (feet, turn, size) = forks_stand();
    let hub = feet + V::new(0.0, WHEEL_HUB * size[1], 0.0);
    Posed::new(PropKind::Waterwheel, Frame::upright(hub, turn).rolled(enc.west_waterwheel_spin), 1.7).sized(WHEEL_SIZE, WHEEL_SIZE, WHEEL_SIZE)
}

fn dock(enc: &Encounters) -> Posed {
    let (p, risen, t) = (dock_deck(), enc.works.dock, enc.timer);
    let rocks = 0.012 * (1.0 - 0.6 * risen) + 0.02 * (PI * risen).sin();
    let at = V::new(p.x, dock_top(risen) - DOCK_PLANKS, p.z);
    let frame = Frame::upright(at, FRAC_PI_2 - p.yaw).pitched(rocks * (t * 1.3).sin()).rolled(rocks * (t * 1.05 + 0.8).cos());
    Posed::new(PropKind::MossDock, frame, 4.4)
}

fn jam(enc: &Encounters) -> Option<Posed> {
    let gone = enc.works.jam;
    let (x, z) = world_spec().west_wheel_debris_pos;
    let drifts = smooth(0.0, 0.9, gone);
    let sinks = smooth(0.35, 1.0, gone);
    let y = WHEEL_WATER_LEVEL - 0.22 + 0.015 * (enc.timer * 1.7).sin() * (1.0 - gone) - 0.60 * sinks;
    let frame = Frame::upright(V::new(x - 0.7 * drifts, y, z - 1.5 * drifts), 0.3 + 1.2 * drifts).rolled(0.35 * sinks);
    let size = 1.0 - 0.45 * sinks;
    (gone < 1.0).then(|| Posed::new(PropKind::TwigJam, frame, 1.2).sized(size, size, size))
}

/// Both sluices: how far they stand behind the point that `world_spec` gives, how they are turned, and how large they are.
/// The western one stands in the basin of the waterwheel, the north-western one on the ledge above the lane.
const SLUICES: [(f32, f32, f32); 2] = [(0.0, 0.0, 1.30), (1.35, 0.39, 1.25)];
/// The stone plugs the gap in front of the posts, and rolls that far to clear it.
const DISC_BEFORE: f32 = 0.74;
const DISC_RADIUS: f32 = 0.645;
const DISC_CLEARS: f32 = 1.42;

/// Ground under the middle of sluice `i`, how far it is turned and how large it is.
pub fn sluice_stands(i: usize) -> (V, f32, f32) {
    let ws = world_spec();
    let ((x, z), (back, turn, size)) = ([ws.west_sluice_pos, ws.nw_sluice_pos][i], SLUICES[i]);
    let (s, c) = turn.sin_cos();
    let (x, z) = (x - s * back, z - c * back);
    // Its foot goes down to the lowest ground under its corners.
    let corner = |(u, v): (f32, f32)| drawn_ground(x + (u * c + v * s) * size, z + (v * c - u * s) * size);
    let foot = [(-1.1, -0.52), (1.1, -0.52), (-1.1, 0.52), (1.1, 0.52)].map(corner).into_iter().fold(f32::INFINITY, f32::min);
    (V::new(x, foot - 0.06, z), turn, size)
}

fn disc(enc: &Encounters, i: usize) -> Posed {
    let (at, turn, size) = sluice_stands(i);
    let rolled = DISC_CLEARS * smooth(0.0, 1.0, enc.works.discs[i]);
    // Seen from the front it rolls to the side where the ground is lower.
    let side = if i == 0 { 1.0 } else { -1.0 };
    let foot = Frame::upright(at, turn).point([side * rolled * size, 0.0, DISC_BEFORE * size]);
    let y = terrain(foot.x, foot.z).max(at.y);
    // The model is a wheel that looks along x: turned square to the gap it rolls along it.
    let middle = V::new(foot.x, y + DISC_RADIUS * size - 0.05, foot.z);
    let frame = Frame::upright(middle, turn + FRAC_PI_2).pitched(side * rolled / DISC_RADIUS).at_point([0.0, -DISC_RADIUS * size, 0.0]);
    Posed::new(PropKind::SluiceDisc, frame, 1.2 * size).sized(size, size, size)
}

/// Height of the water in the stone bowl when it is that full.
pub fn basin_water(full: f32) -> f32 {
    let (x, z) = world_spec().nw_dry_basin_pos;
    terrain(x, z) + BASIN_FLOOR + BASIN_DEPTH * full
}

/// The bowl's inner floor over the ground, and how much water it holds.
pub const BASIN_FLOOR: f32 = 0.17;
pub const BASIN_DEPTH: f32 = 0.25;

// ---------------------------------------------------------------------------------------------------------------------
// Dewdrop rings (#52)
// ---------------------------------------------------------------------------------------------------------------------

const RING_GROWS: f32 = 0.30;
const RING_BURSTS: f32 = 0.35;
/// Height of its middle over its lowest drop, and how high that hangs over the ground (invites jumping through!).
pub const RING_MIDDLE: f32 = 1.32;
pub const RING_HOVERS: f32 = 0.38;
/// The wreath sits that high over the lowest drop.
const WREATH_AT: [f32; 3] = [0.0, 0.2469, 0.0];

/// Height of the floor under ring `k`; the first one starts the dash.
fn ring_floor(k: usize, unlocked: u8) -> f32 {
    let ws = world_spec();
    let (x, y, z) = if k == 0 { ws.west_ring_start } else { ws.west_rings[k - 1] };
    ws.support_below(x, z, y + 1.0, unlocked).0
}

fn ring_stands(k: usize, floor: f32) -> V {
    let ws = world_spec();
    let (x, _, z) = if k == 0 { ws.west_ring_start } else { ws.west_rings[k - 1] };
    V::new(x, floor + RING_HOVERS, z)
}

/// The way ring `k` faces: along the dash (pointing right toward Crown Sprite #5★ at the end),
/// but never so far aside that the camera would only see its edge.
fn ring_faces(k: usize) -> f32 {
    /// Where the camera looks from.
    const CAMERA: f32 = 0.315;
    let ws = world_spec();
    let at = |k: usize| {
        if k == 0 {
            (ws.west_ring_start.0, ws.west_ring_start.2)
        } else if k <= 8 {
            (ws.west_rings[k - 1].0, ws.west_rings[k - 1].2)
        } else {
            (ws.sprites[4].x, ws.sprites[4].z)
        }
    };
    let (from, to) = (at(k.saturating_sub(1)), at(k + 1));
    let way = (to.0 - from.0).atan2(to.1 - from.1);
    let off = (way - CAMERA + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
    CAMERA + off.clamp(-0.9, 0.9)
}

fn ring(enc: &Encounters, k: usize) -> impl Iterator<Item = Posed> {
    let (t, grown) = (enc.timer + 0.5 * k as f32, enc.works.rings[k]);
    let next = k == 0 || k == enc.west_rings_passed as usize + 1;
    let size = smooth(0.0, 1.0, grown) + 0.10 * (PI * grown).sin();
    let stands = ring_stands(k, ring_floor(k, enc.unlocked_platforms)) + V::new(0.0, 0.05 * (t * 2.4).sin(), 0.0);
    let middle = Frame::upright(stands, ring_faces(k)).at_point([0.0, RING_MIDDLE, 0.0]).rolled(0.05 * (t * 1.3).sin());
    let foot = middle.at_point([0.0, -RING_MIDDLE * size, 0.0]);
    let lit = if next { 0.75 + 0.25 * (t * 4.0).sin() } else { 0.0 };
    let wreath = Posed::new(PropKind::DewRing, foot.at_point(WREATH_AT.map(|v| v * size)), 1.7).tinted(mix([0.90, 0.93, 0.93], [1.08, 1.12, 1.08], lit));
    let drops = Posed::new(PropKind::DewRingDrops, foot, 1.7).tinted(mix([0.80, 0.92, 0.96], [1.05, 1.45, 1.50], lit));
    [wreath, drops].map(|p| p.sized(size, size, size)).into_iter().filter(move |_| grown > 0.02)
}

// ---------------------------------------------------------------------------------------------------------------------
// Bramble (#36), stone cage (#37), chime pads (#56, #62)
// ---------------------------------------------------------------------------------------------------------------------

/// The bramble lies across the boulder's run; the boulder presses it down the way it rolls. What is left of it goes
/// under in the ground.
fn bramble(enc: &Encounters) -> Option<Posed> {
    let broken = enc.works.bramble;
    let (x, z) = world_spec().west_bramble_pos;
    let ((hx, hz), half) = lane_across((x, z));
    let (u, gone) = (smooth(0.0, 0.4, broken), smooth(0.3, 1.0, broken));
    let at = V::new(x + hx * 0.5 * u, terrain(x, z) - 0.14 - 0.45 * gone, z + hz * 0.5 * u);
    let frame = Frame::upright(at, hx.atan2(hz)).pitched(1.25 * u + 0.25 * gone);
    let thick = (1.0 + 0.4 * u) * (1.0 - 0.92 * gone);
    (broken < 1.0).then(|| Posed::new(PropKind::Bramble, frame, 2.8).sized(half / BRAMBLE_HALF, 1.0 - 0.45 * u, thick))
}

const BRAMBLE_HALF: f32 = 2.10;

/// The cage's foot ring is level, its ground is not.
pub const CAGE_TALL: f32 = 1.30;

pub fn cage_stands() -> V {
    let (x, z) = world_spec().nw_cage_pos;
    let lowest = (0..12).map(|k| k as f32 * TAU / 12.0).map(|a| terrain(x + 1.40 * a.cos(), z + 1.40 * a.sin())).fold(f32::MAX, f32::min);
    V::new(x, lowest - 0.05, z)
}

/// It falls in and goes under in the ground.
fn cage(enc: &Encounters) -> Option<Posed> {
    let gone = enc.works.cage;
    let u = gone * gone;
    let frame = Frame::upright(cage_stands() + V::new(0.0, -1.25 * u, 0.0), 0.35).rolled(0.10 * u);
    (gone < 1.0).then(|| Posed::new(PropKind::StoneCage, frame, 2.4).sized(1.0 + 0.10 * u, CAGE_TALL * (1.0 - 0.62 * u), 1.0 + 0.10 * u))
}

/// Pads and capstone lie that deep in the turf.
const PAD_LIES: f32 = 0.018;
/// Height of the capstone's flat top in the model, how far it sinks, and its radius.
const CAPSTONE_TOP: f32 = 0.212;
const CAPSTONE_SINKS: f32 = 0.30;
pub const CAPSTONE_RADIUS: f32 = 1.0;

/// Height of the capstone over the ground around it, once it has sunk that far.
pub fn capstone_top(sunk: f32) -> f32 {
    CAPSTONE_TOP - PAD_LIES - CAPSTONE_SINKS * smooth(0.0, 1.0, sunk)
}

fn stones(enc: &Encounters) -> impl Iterator<Item = Posed> + '_ {
    let ws = world_spec();
    let pads = ws.nw_music_pads.iter().enumerate().map(|(i, &(x, z))| {
        let lit = enc.nw_music_pad_glow[i].max(if enc.nw_music_completed { 0.45 } else { 0.0 });
        let green = PAD_MOSS[i];
        let rgb = [16, 8, 0].map(|k| (green >> k & 255) as f32 / 255.0);
        let bright = rgb.iter().sum::<f32>() / 3.0;
        // Each keeps its own hue, none gets darker than the stone it is.
        let own = mix([1.0; 3], rgb.map(|c| c / bright), 0.75);
        let dips = 0.03 * enc.nw_music_pad_glow[i];
        let frame = Frame::upright(V::new(x, terrain(x, z) - PAD_LIES - dips, z), i as f32 * TAU / 5.0);
        Posed::new(PropKind::ChimePad, frame, 1.6).tinted(mix(own, [0.95, 1.65, 1.60], 0.8 * lit))
    });
    let (x, z) = ws.nw_music_center;
    let at = V::new(x, terrain(x, z) + capstone_top(enc.nw_music_sink) - CAPSTONE_TOP, z);
    pads.chain(std::iter::once(Posed::new(PropKind::ChimeCapstone, Frame::upright(at, 0.3), 1.6)))
}

// ---------------------------------------------------------------------------------------------------------------------
// All together
// ---------------------------------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------------------------------
// East Mountain Smashable Rock/Ice Piles, L02 Foothill Lever+Boulder, and L02 Mountain Spring Basin + Lily Pad
// ---------------------------------------------------------------------------------------------------------------------

fn east_smash_piles(enc: &Encounters) -> impl Iterator<Item = Posed> + '_ {
    enc.east_smash_piles.iter().filter(|p| p.sink < 1.0).map(|p| {
        let u = p.sink * p.sink;
        let kind = if p.icy { PropKind::SnowBoulder } else { PropKind::CrackedSlab };
        let sx = if p.icy { 0.65 } else { 0.92 };
        let sy = if p.icy { 0.68 } else { 0.82 } * (1.0 - 0.72 * u);
        let at = V::new(p.x, terrain(p.x, p.z) - 0.14 - 0.95 * u, p.z);
        let frame = Frame::upright(at, p.yaw).rolled(0.18 * u);
        let tint = if p.icy { [0.82, 1.06, 1.24] } else { [1.0, 0.97, 0.92] };
        Posed::new(kind, frame, 1.5).sized(sx, sy, sx).tinted(tint)
    })
}

/// East Mountain Stone Gates: permanent stone dolmen archway straddling the trail + destructible
/// upright cracked stone door slab that shatters and sinks cleanly underground when hit by a kicked shell!
fn east_stone_gates(enc: &Encounters) -> impl Iterator<Item = Posed> + '_ {
    enc.east_stone_gates.iter().flat_map(|g| {
        let yaw = g.dir_x.atan2(g.dir_z);
        let (sx, sz) = (g.dir_z, -g.dir_x);
        let mut low = terrain(g.x, g.z);
        for ax in [-2.35_f32, 2.35] {
            for az in [-0.60_f32, 0.60] {
                low = low.min(terrain(g.x + sx * ax + g.dir_x * az, g.z + sz * ax + g.dir_z * az));
            }
        }
        let arch_tint = if g.icy { [0.86, 0.96, 1.12] } else { [1.0, 0.98, 0.94] };
        let arch = Posed::new(
            PropKind::Arch,
            Frame::upright(V::new(g.x, low - 0.34, g.z), yaw),
            4.2,
        )
        .sized(1.74, 1.24, 1.05)
        .tinted(arch_tint);

        let door = (g.sink < 1.0).then(|| {
            let u = g.sink * g.sink;
            let door_mid_y = g.y + 1.10 - 3.05 * u;
            let door_tint = if g.icy { [0.76, 1.06, 1.28] } else { [0.98, 0.94, 0.88] };
            let frame = Frame::upright(V::new(g.x, door_mid_y, g.z), yaw)
                .pitched(FRAC_PI_2 + 0.25 * u)
                .rolled(0.14 * u);
            Posed::new(PropKind::CrackedSlab, frame, 2.8)
                .sized(2.18, 1.82 * (1.0 - 0.55 * u), 1.56 * (1.0 - 0.45 * u))
                .tinted(door_tint)
        });
        std::iter::once(arch).chain(door)
    })
}

fn east_l02_mechanisms(enc: &Encounters) -> impl Iterator<Item = Posed> {
    let ws = world_spec();
    let lane = ws.east_boulder_lane;
    let heading = (lane[1].0 - lane[0].0, lane[1].1 - lane[0].1);
    let yaw = (-heading.1).atan2(heading.0);
    // 1. L02 Seesaw Lever Log (#26)
    let (wx, wz) = ws.east_wedge_pos;
    let w_low = (0..6)
        .map(|k| k as f32 * TAU / 6.0)
        .map(|a| terrain(wx + 0.65 * a.cos(), wz + 0.65 * a.sin()))
        .fold(terrain(wx, wz), f32::min);
    let lever = Posed::new(
        PropKind::SeesawLog,
        Frame::upright(V::new(wx, w_low - 0.10, wz), yaw).rolled(enc.east_wedge_tilt),
        2.6,
    )
    .sized(0.88, 0.88, 0.88);
    // 2. L02 Rolling Counterweight Boulder (#12)
    let (bx, by, bz) = enc.east_boulder_pos();
    let r = 0.72;
    let boulder = Posed::new(
        PropKind::RollingBoulder,
        Frame::upright(V::new(bx, by + r - 0.08, bz), yaw)
            .rolled(-enc.east_boulder_roll)
            .at_point([0.0, -r, 0.0]),
        2.0,
    )
    .sized(1.45, 1.45, 1.45);
    // 3. L02 Mountain Spring Stone Basin (#08)
    let (px, py, pz) = ws.east_bud_basin;
    let p_low = (0..8)
        .map(|k| k as f32 * TAU / 8.0)
        .map(|a| terrain(px + 1.05 * a.cos(), pz + 1.05 * a.sin()))
        .fold(terrain(px, pz).min(py), f32::min);
    let basin = Posed::new(
        PropKind::DewBasin,
        Frame::upright(V::new(px, p_low - 0.14, pz), 0.4),
        2.2,
    )
    .sized(0.92, 0.92, 0.92);
    // 4. Giant Spring Lily Bounce Pad (#19) floating over the basin once Burr-Bud #2 blooms!
    let lily_grow = enc.bud_moods.get(2).map(|m| m.open).unwrap_or(0.0).clamp(0.02, 1.0);
    let lily = enc.bud_bloomed[2].then(|| {
        let (bulge, pressed) = enc.east_spring_pad.scale_factors();
        let top = terrain(px, pz).max(py) + 0.34;
        Posed::new(PropKind::LilyPad, Frame::upright(V::new(px, top, pz), enc.timer * 0.25), 1.8)
            .sized(1.85 * bulge * lily_grow, 1.35 * pressed * lily_grow, 1.85 * bulge * lily_grow)
            .tinted([0.92, 1.24, 1.08])
    });
    [lever, boulder, basin].into_iter().chain(lily)
}

/// All of them as they stand just now.
pub fn parts(enc: &Encounters) -> impl Iterator<Item = Posed> + '_ {
    let w = &enc.works;
    let logs = (0..3).map(|i| Trunk::of(i).posed(w.logs[i]));
    let pillars = enc.fragile_pillars.iter().enumerate().filter_map(|(i, fp)| pillar(i, fp, enc.timer));
    let slalom = (0..6).map(|g| icicles(enc, g)).chain(std::iter::once(crystal(enc)));
    let wheel = [wheel(enc), dock(enc)].into_iter().chain(jam(enc)).chain((0..2).map(|i| disc(enc, i)));
    let rings = (0..w.rings.len()).flat_map(|k| ring(enc, k));
    logs.chain(pillars)
        .chain(slalom)
        .chain(wheel)
        .chain(rings)
        .chain(bramble(enc))
        .chain(cage(enc))
        .chain(stones(enc))
        .chain(east_smash_piles(enc))
        .chain(east_stone_gates(enc))
        .chain(east_l02_mechanisms(enc))
}

impl Encounters {
    /// What of all this Hero can stand on at `(x, z)`, when his sole is `sole` high.
    pub fn works_floor(&self, x: f32, z: f32, sole: f32) -> Option<f32> {
        let ws = world_spec();
        let mut best: Option<f32> = None;
        let mut offer = |top: f32| best = Some(best.map_or(top, |cur: f32| cur.max(top)));
        for fp in &self.fragile_pillars {
            let top = fp.top();
            if fp.phase == FragilePhase::Intact
                && (x - fp.x).hypot(z - fp.z) < PILLAR_RADIUS + 0.05
                && sole >= top - 1.2
                && top <= sole + 0.72
            {
                offer(top);
            }
        }
        let (dock, top) = (dock_deck(), dock_top(self.works.dock));
        if dock.contains_xz(x, z, 0.0) && top <= sole + 0.62 && sole > top - 1.0 {
            offer(top);
        }
        if let Some(&(px, pz)) = ws.nw_music_pads.iter().find(|&&(px, pz)| (x - px).hypot(z - pz) < 1.08) {
            let top = terrain(px, pz) + PAD_TOP;
            if (top - sole).abs() < 0.6 {
                offer(top);
            }
        }
        let (mx, mz) = ws.nw_music_center;
        if (x - mx).hypot(z - mz) < CAPSTONE_RADIUS {
            let top = terrain(mx, mz) + capstone_top(self.nw_music_sink);
            if (top - sole).abs() < 0.6 {
                offer(top);
            }
        }
        best
    }

    /// What of all this stands in Hero's way, his sole `sole` high: round posts `(x, z, radius)`.
    pub fn works_posts(&self, sole: f32) -> impl Iterator<Item = (f32, f32, f32)> + '_ {
        let trunks = (0..3).filter(|&i| self.works.logs[i] < LANDS).map(Trunk::of);
        let trunks = trunks.filter(move |t| (sole - t.pivot.y).abs() < 2.4).map(|t| (t.pivot.x, t.pivot.z, TRUNK_RADIUS));
        // Once the spring stands taller than Hero's step, it pushes him aside.
        let spring = (sole + 0.62 < dock_top(self.works.dock) && spring_tall(self.works.dock) > 0.3).then(spring_stands);
        let spring = spring.into_iter().flat_map(|at| {
            let (s, c) = dock_deck().yaw.sin_cos();
            [-0.35, 0.35].map(|u| (at.x + c * u, at.z + s * u, SPRING_WIDE[1] - 0.05))
        });
        let discs = (0..2).flat_map(move |i| {
            let stone = disc(self, i);
            let (middle, reach) = (stone.point([0.0, DISC_RADIUS, 0.0]), 0.42 * stone.scale.x);
            let blocks = (sole - middle.y).abs() < 1.6;
            let (s, c) = SLUICES[i].1.sin_cos();
            [-reach, 0.0, reach].into_iter().filter(move |_| blocks).map(move |u| (middle.x + u * c, middle.z - u * s, 0.24))
        });
        let pillar_sides = self.fragile_pillars.iter().filter_map(move |fp| {
            let top = fp.top();
            (fp.phase == FragilePhase::Intact && sole < top - 0.34 && sole > top - 2.2)
                .then_some((fp.x, fp.z, PILLAR_RADIUS - 0.14))
        });
        let gate_jambs = self.east_stone_gates.iter().flat_map(move |g| {
            let (sx, sz) = (g.dir_z, -g.dir_x);
            let blocks = (sole - g.y) > -1.5 && sole < g.y + 3.2;
            [-2.58_f32, 2.58].into_iter().filter(move |_| blocks).map(move |u| (g.x + sx * u, g.z + sz * u, 0.36))
        });
        trunks.chain(discs).chain(spring).chain(pillar_sides).chain(gate_jambs)
    }
}
