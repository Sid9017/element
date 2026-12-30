//! The living things Hero plays with: Mossy Shell-Beetles (#31), Airy Spore-Bouncers (#32), Floaty Burr-Buds (#33) and
//! the bounce mushrooms, red (#20) and frosty (#34).
//!
//! `Encounters` steps them and knows what Hero may do with them. Here is how they move by themselves and how their
//! parts stand while they do.
use super::{
    encounters::{BeetleMode, BeetleState, Encounters, PineconeMode, PineconeState, ShroomState, SporeMode, SporeState, WindToadState},
    pool::{keep_clear, turn_between},
    pose::{Frame, Posed},
    scene::{smooth, terrain, CURB_HALF_WIDTH, CURB_RADIUS, SANCTUARY_POOL},
    world_spec::BeetleKind,
    wpe::{terrain_normal, DynamicClass, Mover, PropKind, WpeBody, MUSHROOM_BASE_SCALE_XZ, MUSHROOM_BASE_SCALE_Y, MUSHROOM_EMBED_M, MUSHROOM_LOCAL_CAP_Y},
};
use raylib_sys::Vector3 as V;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------------------------------------------------
// Mossy Shell-Beetles (#31)
// ---------------------------------------------------------------------------------------------------------------------

/// Metres per second of a beetle on its beat, and in how many seconds it gets going or stops.
const AMBLE: f32 = 1.0;
const GETS_GOING: f32 = 0.4;
/// Seconds in which it turns round at the end of its beat.
const TURNS_ROUND: f32 = 1.0;
/// How far the body goes on while three of its feet stand: straight on in metres, on the spot in radians.
const STEP: f32 = 0.20;
const STEP_ROUND: f32 = 0.46;
/// How high it lifts its feet, and how high up its legs begin, out of sight under the shell.
const STEP_HIGH: f32 = 0.05;
const HIP: f32 = 0.19;
/// Height of its belly over the ground; that far it sinks once its legs are drawn in.
const BELLY: f32 = 0.085;
/// Middle of its head, `(x, up, z)`; how far in it goes, and how far it bows then, so that the sprout on it passes under
/// the edge of the shell.
const HEAD: [f32; 3] = [0.0, 0.275, 0.40];
const HEAD_IN: f32 = 0.24;
const HEAD_BOWS: f32 = 0.95;
/// Radius of the shell, and the height of its edge and of its top over the ground.
pub const SHELL_RADIUS: f32 = 0.46;
const SHELL_EDGE: f32 = 0.22;
pub const SHELL_TOP: f32 = 0.75;
/// Vertical pivot when flipping belly-up so the rounded shell dome rests on the ground.
const SHELL_MID: f32 = SHELL_TOP * 0.5;

impl BeetleState {
    /// The beetle as the physics engine sees it.
    pub fn mover(&self) -> Mover {
        let class = if self.mode == BeetleMode::ShellSliding { DynamicClass::Shell } else { DynamicClass::Beetle };
        Mover { class, x: self.x, z: self.z, y: terrain(self.x, self.z), vx: self.vx, vz: self.vz, radius: SHELL_RADIUS, height: SHELL_TOP }
    }

    pub fn follow(&mut self, m: &Mover) {
        (self.x, self.z, self.vx, self.vz) = (m.x, m.z, m.vx, m.vz);
    }

    /// Whether Hero, `away` metres from its middle and with his sole `over` the ground, comes down on its shell.
    pub fn is_under(&self, away: f32, over: f32) -> bool {
        // His foot is that broad.
        let out = (away - 0.20).max(0.0) / SHELL_RADIUS;
        out < 1.0 && over < SHELL_EDGE + (SHELL_TOP - SHELL_EDGE) * (1.0 - out * out).sqrt() - BELLY * self.tucked + 0.05
    }

    /// Whether he runs into it from the side; he is `radius` metres broad to either side.
    pub fn is_beside(&self, away: f32, over: f32, radius: f32) -> bool {
        away < SHELL_RADIUS + radius + 0.03 && over < 0.5
    }
}

/// Where a beetle is `phase` seconds into its round between two points `2 * half` metres apart: how far from their
/// middle, how fast that grows, and how far it has turned round, `0..1`.
fn beat(phase: f32, half: f32) -> (f32, f32, f32) {
    let walk = 2.0 * half / AMBLE + GETS_GOING;
    let t = phase.rem_euclid(2.0 * (walk + TURNS_ROUND));
    let (t, back) = if t < walk + TURNS_ROUND { (t, false) } else { (t - walk - TURNS_ROUND, true) };
    let (at, speed, turned) = if t < walk {
        // It gets going evenly, walks on, and slows down just as evenly.
        let (rest, left) = (t.min(GETS_GOING), (walk - t).min(GETS_GOING));
        let gone = AMBLE * (t - rest + rest * rest / (2.0 * GETS_GOING)) - AMBLE * (GETS_GOING - left).powi(2) / (2.0 * GETS_GOING);
        (gone - half, AMBLE * rest.min(left) / GETS_GOING, 0.0)
    } else {
        (half, 0.0, smooth(0.0, 1.0, (t - walk) / TURNS_ROUND))
    };
    if back { (-at, -speed, 1.0 - turned) } else { (at, speed, turned) }
}

/// Lets a beetle go on its beat for `dt` seconds.
pub fn patrol(b: &mut BeetleState, dt: f32) {
    b.phase += dt;
    let half = b.patrol_dx.hypot(b.patrol_dz);
    let (dx, dz) = (b.patrol_dx / half, b.patrol_dz / half);
    let (at, speed, turned) = beat(b.phase, half);
    (b.x, b.z) = (b.home_x + dx * at, b.home_z + dz * at);
    (b.vx, b.vz) = (dx * speed, dz * speed);
    // It turns by the side where the camera sees its face.
    let side = if dx >= 0.0 { 1.0 } else { -1.0 };
    let yaw = dz.atan2(dx) + side * PI * turned;
    let spin = if dt > 0.0 { turn_between(b.yaw, yaw) / dt } else { 0.0 };
    // The first step of all brings it to its place; its feet have nothing to do with that.
    let spin = if spin.abs() < 12.0 { spin } else { 0.0 };
    b.yaw = yaw;

    let steps = speed.abs() / (2.0 * STEP) + spin.abs() / (2.0 * STEP_ROUND);
    b.stride = (b.stride + steps * dt).rem_euclid(1.0);
    if steps > 0.05 {
        let k = 1.0 - (-16.0 * dt).exp();
        // `spin` counts the other way round than a model turns.
        for (now, goal) in b.reach.iter_mut().zip([speed.abs() / (2.0 * steps), -spin / (2.0 * steps)]) {
            *now += (goal - *now) * k;
        }
    }
}

/// Walks or rushes a beetle towards `goal` at `speed` m/s, keeping its feet in step without sliding.
/// `clamp` constrains the candidate `(x, z)` to valid ground; returns whether it could move.
pub fn move_towards(
    b: &mut BeetleState,
    goal: (f32, f32),
    speed: f32,
    dt: f32,
    clamp: impl Fn(f32, f32) -> Option<(f32, f32)>,
) -> bool {
    let (dx, dz) = (goal.0 - b.x, goal.1 - b.z);
    let dist = dx.hypot(dz);
    if dist < 0.02 || dt <= 0.0 {
        b.vx = 0.0;
        b.vz = 0.0;
        return false;
    }
    let want_yaw = dz.atan2(dx);
    let diff = turn_between(b.yaw, want_yaw);
    let max_turn = 7.5 * dt;
    let turn = diff.clamp(-max_turn, max_turn);
    let spin = turn / dt;
    b.yaw = (b.yaw + turn).rem_euclid(TAU);

    let step_len = (speed * dt).min(dist);
    let (nx, nz) = (b.x + dx / dist * step_len, b.z + dz / dist * step_len);
    let moved = if let Some((cx, cz)) = clamp(nx, nz) {
        let actual = (cx - b.x).hypot(cz - b.z);
        b.vx = (cx - b.x) / dt;
        b.vz = (cz - b.z) / dt;
        (b.x, b.z) = (cx, cz);
        actual
    } else {
        b.vx = 0.0;
        b.vz = 0.0;
        0.0
    };
    let actual_speed = moved / dt;
    let steps = actual_speed / (2.0 * STEP) + spin.abs() / (2.0 * STEP_ROUND);
    b.stride = (b.stride + steps * dt).rem_euclid(1.0);
    if steps > 0.05 {
        let k = 1.0 - (-16.0 * dt).exp();
        for (now, target) in b.reach.iter_mut().zip([actual_speed / (2.0 * steps), -spin / (2.0 * steps)]) {
            *now += (target - *now) * k;
        }
    }
    moved > 1e-4
}

/// Draws head and legs in or lets them out, and smoothly flips the shell belly-up while stunned.
pub fn tuck(b: &mut BeetleState, _away: f32, dt: f32) {
    let stunned = matches!(b.mode, BeetleMode::ShellIdle | BeetleMode::ShellSliding);
    b.still = if b.mode == BeetleMode::ShellIdle { b.still + dt } else { 0.0 };
    // Waking up from stun: first flip upright while limbs stay tucked, then pop head & legs back out.
    let waking = b.mode == BeetleMode::ShellIdle && b.stun_timer <= 0.0;
    let (goal_tuck, pace_tuck) = if stunned {
        (1.0, 20.0)
    } else if b.mode == BeetleMode::Patrol && b.cooldown > 0.0 {
        (0.45, 14.0)
    } else {
        (0.0, 8.0)
    };
    b.tucked += (goal_tuck - b.tucked) * (1.0 - (-pace_tuck * dt).exp());

    // Only begin flipping upside-down once limbs have drawn inside the shell (keeps tucking completely clean).
    let want_flip = if b.mode == BeetleMode::ShellSliding || (b.mode == BeetleMode::ShellIdle && !waking && b.tucked >= 0.97) {
        1.0
    } else {
        0.0
    };
    let flip_pace = if want_flip > b.flip { 11.0 } else { 9.5 };
    b.flip += (want_flip - b.flip) * (1.0 - (-flip_pace * dt).exp());
    if (b.flip - want_flip).abs() < 0.005 {
        b.flip = want_flip;
    }
}

/// A shell spins as it slides, the quicker the faster it is.
pub fn slide(b: &mut BeetleState, dt: f32) {
    b.x += b.vx * dt;
    b.z += b.vz * dt;
    b.yaw = (b.yaw + 1.1 * b.vx.hypot(b.vz) * dt).rem_euclid(TAU);
}

/// How one of its two sets of legs stands, a share `stride` of a round into its steps: how far ahead, `-1..1`, and how
/// high over the ground, `0..1`.
fn foot(stride: f32) -> (f32, f32) {
    let u = stride.rem_euclid(1.0);
    if u < 0.5 {
        return (1.0 - 4.0 * u, 0.0); // it stands, and the body goes on over it
    }
    let q = 2.0 * u - 1.0;
    (2.0 * smooth(0.0, 1.0, q) - 1.0, (PI * q).sin())
}

/// How something with the shell, the head and the legs of a beetle holds itself.
#[derive(Clone, Copy)]
pub struct Gait {
    pub size: f32,
    pub tint: [f32; 3],
    /// How far head and legs are drawn in, and how far it lies on its back, `0..1`.
    pub tucked: f32,
    pub flip: f32,
    /// How far it is into the round of its steps, and how far one takes it: ahead, and round.
    pub stride: f32,
    pub reach: [f32; 2],
    /// It rocks on its back, or trembles on its feet; it turns its head; it holds it low; it leans as it slides.
    pub rocks: f32,
    pub looks: f32,
    pub bows: f32,
    pub skids: f32,
}

impl Default for Gait {
    fn default() -> Self {
        Self { size: 1.0, tint: [1.0; 3], tucked: 0.0, flip: 0.0, stride: 0.0, reach: [0.0; 2], rocks: 0.0, looks: 0.0, bows: 0.0, skids: 0.0 }
    }
}

/// Shell, head and both sets of legs, standing on `stand` and looking along its z.
pub fn shelled(stand: Frame, g: &Gait) -> [Posed; 4] {
    let (s, shut) = (g.size, g.tucked);
    let hop = 0.22 * (PI * g.flip).sin();
    let sunk = if g.flip > 0.001 {
        stand.at_point([0.0, (SHELL_MID + hop - BELLY * shut * (1.0 - g.flip)) * s, 0.0]).rolled(PI * g.flip + g.rocks).at_point([0.0, -SHELL_MID * s, 0.0])
    } else {
        stand.at_point([0.0, -BELLY * shut * s, 0.0]).rolled(g.rocks)
    };
    let walks = ((g.reach[0] / STEP).abs() + (g.reach[1] / STEP_ROUND).abs()).min(1.0) * (1.0 - shut);
    let (sway, bob) = ((TAU * g.stride).sin() * walks, (2.0 * TAU * g.stride).cos() * walks);
    let body = sunk.at_point([0.0, 0.012 * bob + 0.02 * g.skids, 0.0]).rolled(0.035 * sway + 0.06 * g.skids);
    let shell = Posed::new(PropKind::BeetleShell, body, 0.9 * s).sized(s, s, s).tinted(g.tint);
    let small = (1.0 - 0.30 * shut) * s;
    let neck = body.at_point([HEAD[0] * s, HEAD[1] * s, (HEAD[2] - HEAD_IN * shut) * s]).yawed(g.looks).pitched(0.05 * (TAU * g.stride + 0.8).sin() * walks + HEAD_BOWS * shut + g.bows);
    let head = Posed::new(PropKind::BeetleHead, neck.at_point(HEAD.map(|v| -v * small)), 0.6 * s).sized(small, small, small).tinted(g.tint);
    let legs = [(PropKind::BeetleLegsA, g.stride), (PropKind::BeetleLegsB, g.stride + 0.5)].map(|(kind, stride)| {
        let (ahead, high) = foot(stride);
        let long = (1.0 - STEP_HIGH / HIP * high * walks) * (1.0 - 0.62 * shut);
        let reach = 0.5 * g.reach[0] * ahead * (1.0 - shut);
        let legs = sunk.yawed(0.5 * g.reach[1] * ahead * (1.0 - shut)).at_point([0.0, HIP * s * (1.0 - long), reach * s]);
        let near = (1.0 - 0.32 * shut) * s;
        Posed::new(kind, legs.sheared(-reach / (HIP * long)), 0.7 * s).sized(near, long * s, near).tinted(g.tint)
    });
    [shell, head, legs[0], legs[1]]
}

fn beetle(b: &BeetleState, t: f32) -> impl Iterator<Item = Posed> {
    let shut = smooth(0.0, 1.0, b.tucked);
    let flipped = smooth(0.0, 1.0, b.flip);
    let (nx, ny, nz) = terrain_normal(b.x, b.z);
    // Its model looks along +z.
    let stand = Frame::on_slope(V::new(b.x, terrain(b.x, b.z), b.z), V::new(nx, ny, nz), FRAC_PI_2 - b.yaw);
    // While stunned, roll 180° around its horizontal midpoint so its belly faces upward, with a wake-up wobble warning.
    let wake_warn = if b.mode == BeetleMode::ShellIdle && b.stun_timer > 0.0 && b.stun_timer < 1.25 && flipped > 0.8 {
        (1.0 - b.stun_timer / 1.25) * 0.30 * (t * 26.0).sin()
    } else {
        0.0
    };
    let flip_hop = 0.22 * (PI * flipped).sin();
    let sunk = if flipped > 0.001 {
        stand
            .at_point([0.0, SHELL_MID + flip_hop - BELLY * shut * (1.0 - flipped), 0.0])
            .rolled(PI * flipped + wake_warn)
            .at_point([0.0, -SHELL_MID, 0.0])
    } else {
        stand.at_point([0.0, -BELLY * shut, 0.0])
    };
    let walks = ((b.reach[0] / STEP).abs() + (b.reach[1] / STEP_ROUND).abs()).min(1.0) * (1.0 - shut);
    let (sway, bob) = ((TAU * b.stride).sin() * walks, (2.0 * TAU * b.stride).cos() * walks);
    let skids = (b.vx.hypot(b.vz) / 13.5).min(1.0) * shut;
    let charge_shake = if b.kind == BeetleKind::FrostCharger && b.charge_timer > 0.0 && b.charge_timer < 0.45 {
        0.10 * (t * 42.0).sin()
    } else {
        0.0
    };
    let s = if b.kind == BeetleKind::FrostCharger { 1.22 } else { 1.0 };
    let tint = match b.kind {
        BeetleKind::FrostCharger => [0.68, 0.90, 1.22],
        BeetleKind::FungusBack => [0.96, 1.04, 0.88],
        BeetleKind::Mossy => [1.0, 1.0, 1.0],
    };
    let body = sunk
        .at_point([0.0, 0.012 * bob + 0.02 * skids, 0.0])
        .rolled(0.035 * sway + 0.06 * skids + charge_shake);
    let shell = Posed::new(PropKind::BeetleShell, body, 0.9 * s).sized(s, s, s).tinted(tint);
    // Optional dorsal accent: FungusBack carries a live spring red mushroom cap; FrostCharger wears an icy crest!
    // Smoothly shrinks to <0.03 before disappearing during belly-up flip so nothing ever pops out in plain sight.
    let dorsal_vis = (1.0 - flipped * 2.2).clamp(0.0, 1.0);
    let dorsal = match b.kind {
        BeetleKind::FungusBack if dorsal_vis > 0.02 => {
            let flat = pressed(b.bounce_age);
            let mw = 0.68 * (1.0 + 0.22 * flat) * dorsal_vis;
            let mh = 0.64 * (1.0 - 0.30 * flat) * dorsal_vis;
            Some(Posed::new(PropKind::Mushroom, body.at_point([0.0, 0.60, -0.02]), 0.8).sized(mw, mh, mw))
        }
        BeetleKind::FrostCharger if dorsal_vis > 0.02 => {
            let cs = dorsal_vis;
            Some(
                Posed::new(PropKind::IceCrystal, body.at_point([0.0, 0.66 * s, -0.04]), 0.7)
                    .sized(0.42 * cs, 0.40 * cs, 0.42 * cs)
                    .tinted([0.85, 1.25, 1.45]),
            )
        }
        _ => None,
    };
    // Peeping out of its shell it looks about.
    let looks = 0.55 * (t * 1.4 + b.home_x).sin() * smooth(1.6, 2.6, b.still) * (1.0 - shut);
    let nods = 0.05 * (TAU * b.stride + 0.8).sin() * walks + HEAD_BOWS * shut;
    let small = (1.0 - 0.30 * shut) * s;
    let neck = body.at_point([HEAD[0] * s, HEAD[1] * s, (HEAD[2] - HEAD_IN * shut) * s]).yawed(looks).pitched(nods);
    let head = Posed::new(PropKind::BeetleHead, neck.at_point(HEAD.map(|v| -v * small)), 0.6 * s)
        .sized(small, small, small)
        .tinted(tint);
    let legs = [(PropKind::BeetleLegsA, b.stride), (PropKind::BeetleLegsB, b.stride + 0.5)].map(|(kind, stride)| {
        let (ahead, high) = foot(stride);
        // They swing from the hip, and shorten to get off the ground.
        let long = (1.0 - STEP_HIGH / HIP * high * walks) * (1.0 - 0.62 * shut);
        let reach = 0.5 * b.reach[0] * ahead * (1.0 - shut);
        let legs = sunk.yawed(0.5 * b.reach[1] * ahead * (1.0 - shut)).at_point([0.0, HIP * s * (1.0 - long), reach * s]);
        let near = (1.0 - 0.32 * shut) * s;
        Posed::new(kind, legs.sheared(-reach / (HIP * long)), 0.7 * s)
            .sized(near, long * s, near)
            .tinted(tint)
    });
    let out = b.tucked < 0.97;
    std::iter::once(shell)
        .chain(dorsal)
        .chain([head, legs[0], legs[1]].into_iter().filter(move |_| out))
}

// ---------------------------------------------------------------------------------------------------------------------
// Spiky Pinecone Rollers (#66) & Wind-Puff Moss Toads (#67)
// ---------------------------------------------------------------------------------------------------------------------

fn pinecone(pc: &PineconeState, t: f32) -> Option<Posed> {
    if pc.mode == PineconeMode::Hidden {
        return None;
    }
    let s = pc.scale.clamp(0.02, 1.0);
    let r = 0.44 * s;
    let wobble = if pc.mode == PineconeMode::Stunned {
        0.18 * (t * 20.0).sin()
    } else {
        0.0
    };
    let center = V::new(pc.x, pc.y + r - 0.04 * s, pc.z);
    let frame = Frame::upright(center, FRAC_PI_2 - pc.yaw)
        .pitched(pc.roll_angle)
        .rolled(wobble)
        .at_point([0.0, -r, 0.0]);
    Some(Posed::new(PropKind::PineconeRoller, frame, 0.95).sized(s, s, s))
}

fn wind_toad(td: &WindToadState, t: f32) -> Posed {
    let breathe = 0.03 * (t * 2.4 + td.x * 0.3).sin();
    let swell_xz = 1.0 + 0.28 * td.puff + 0.26 * td.squash + breathe;
    let swell_y = (1.0 + 0.14 * td.puff - 0.56 * td.squash - breathe).max(0.38);
    let at = V::new(td.x, td.y - 0.04, td.z);
    let frame = Frame::upright(at, FRAC_PI_2 - td.yaw);
    let tint = if td.frost {
        [0.84, 0.98, 1.18]
    } else if td.puff > 0.3 {
        [1.0 + 0.10 * td.puff, 1.0 + 0.14 * td.puff, 1.0]
    } else {
        [1.0, 1.0, 1.0]
    };
    Posed::new(PropKind::WindToad, frame, 1.15).sized(swell_xz, swell_y, swell_xz).tinted(tint)
}

// ---------------------------------------------------------------------------------------------------------------------
// Airy Spore-Bouncers (#32)
// ---------------------------------------------------------------------------------------------------------------------

/// Height of the middle of its round body over its feet, in the model.
const SPORE_MIDDLE: f32 = 0.55;
/// Radius of its fluff, and how high its top lies over its middle.
const SPORE_RADIUS: f32 = 0.50;
const SPORE_TOP: f32 = 0.44;

impl SporeState {
    /// Whether Hero comes down on it, `away` metres from its middle and with his sole `over` that.
    pub fn is_under(&self, away: f32, over: f32, radius: f32) -> bool {
        away < SPORE_RADIUS + radius + 0.12 && (-0.55..SPORE_TOP + 0.20).contains(&over)
    }
}

/// How far something springy is pressed together `age` seconds after a step on it: all the way almost at once, then it
/// swings out.
pub fn pressed(age: f32) -> f32 {
    const DOWN: f32 = 0.06;
    if age < DOWN {
        return (FRAC_PI_2 * age / DOWN).sin();
    }
    let out = age - DOWN;
    (-6.0 * out).exp() * (17.0 * out).cos()
}

fn bouncer(s: &SporeState, t: f32) -> Posed {
    let (x, y, z) = s.pos(t);
    let flat = pressed(s.stepped_on);
    let drifts = t * 1.15 + s.phase;
    let chase_lean = if s.mode == SporeMode::Chasing { 0.22 } else { 0.0 };
    let lift_puff = if s.mode == SporeMode::Lifting { 0.16 + 0.08 * (t * 14.0).sin() } else { 0.0 };
    let at = V::new(x, y - SPORE_MIDDLE - 0.20 * flat, z);
    let frame = Frame::upright(at, FRAC_PI_2 - s.yaw + 0.18 * (drifts * 0.6).sin())
        .pitched(chase_lean + 0.07 * drifts.sin())
        .rolled(0.07 * (drifts * 0.83).cos());
    let wide = (1.0 + 0.24 * flat) * (1.0 + lift_puff);
    let tall = (1.0 - 0.32 * flat) * (1.0 + lift_puff * 0.6);
    let tint = match s.mode {
        SporeMode::Chasing => [1.08, 1.04, 0.88],
        SporeMode::Lifting => [1.14, 1.10, 0.90],
        _ => [1.0, 1.0, 1.0],
    };
    Posed::new(PropKind::SporeBouncer, frame, 1.2).sized(wide, tall, wide).tinted(tint)
}

// ---------------------------------------------------------------------------------------------------------------------
// Floaty Burr-Buds (#33)
// ---------------------------------------------------------------------------------------------------------------------

const PETALS: usize = 5;
/// Where a petal joins the bud, `(x, up, z)` for the one in front. Upright it is a piece of the closed bud; an open one
/// leans that far out.
const PETAL_AT: [f32; 3] = [0.0, 0.197, 0.236];
const PETAL_OPEN: f32 = 1.42;
/// Where the ball of pollen sits in the closed bud, how high in the open one, and how broad and flat it gets there.
const POLLEN_AT: [f32; 3] = [0.006, 0.565, 0.010];
const POLLEN_UP: f32 = 0.160;
const POLLEN_SPREADS: (f32, f32) = (1.35, 0.80);
const POLLEN_TALL: f32 = 0.173;
/// How much higher an open bud lies in the water.
const RIDES: f32 = 0.10;
/// Seconds in which a bud opens. For the first part of them it only turns its face away from us: the petals it falls
/// into have none.
pub const OPENS: f32 = 1.1;
const TURNS_AWAY: f32 = 0.28;
/// Seconds of its hop into the basin.
const HOPS_IN: f32 = 0.6;
/// An open one floats that close to the curb, and keeps that far from Hero, middle to middle.
const MOORS_AT: f32 = CURB_RADIUS - CURB_HALF_WIDTH - 0.66;
const FLOWER_CLEAR: f32 = 0.90;

/// What a bud is about besides flying, bouncing and floating, which `WpeBody` does for it.
#[derive(Clone, Copy, Debug, Default)]
pub struct BudMood {
    /// How far it leans towards +x and towards +z, in radians.
    lean: [f32; 2],
    /// The way it looks.
    yaw: f32,
    /// How far it has opened since it came down on the water, `0..1`.
    pub open: f32,
    /// On its last hop, into the basin: where from, and how much of it is done.
    hop: Option<([f32; 3], f32)>,
}

impl BudMood {
    pub fn new(open: bool) -> Self {
        Self { yaw: FRAC_PI_2, open: open as u8 as f32, ..Default::default() }
    }

    /// The bud leans the way it flies, looks at Hero, who is in the direction `hero` from it, when he is `near`, and
    /// opens once it `blooms`.
    pub fn step(&mut self, body: &WpeBody, hero: (f32, f32), near: f32, blooms: bool, dt: f32) {
        let flies = if body.in_flight && !body.floating_on_water { 0.075 } else { 0.0 };
        let k = 1.0 - (-11.0 * dt).exp();
        for (lean, speed) in self.lean.iter_mut().zip([body.vx, body.vz]) {
            *lean += ((speed * flies).clamp(-0.45, 0.45) - *lean) * k;
        }
        if blooms {
            let left = (TURNS_AWAY - self.open) * OPENS;
            self.yaw += turn_between(self.yaw, -FRAC_PI_2) * if left > dt { dt / left } else { 1.0 };
            self.open = (self.open + dt / OPENS).min(1.0);
        } else {
            let looks = if near > 0.05 { hero.1.atan2(hero.0) } else { FRAC_PI_2 };
            self.yaw += turn_between(self.yaw, looks) * (1.0 - (-(1.0 + 7.0 * near) * dt).exp());
        }
    }

    pub fn is_hopping(&self) -> bool {
        self.hop.is_some()
    }

    /// Hops from where the bud is to `goal` and takes it along. `true` once it is there.
    pub fn hop_to(&mut self, body: &mut WpeBody, goal: [f32; 3], dt: f32) -> bool {
        let (from, u) = self.hop.unwrap_or(([body.x, body.y, body.z], 0.0));
        let u = (u + dt / HOPS_IN).min(1.0);
        self.hop = (u < 1.0).then_some((from, u));
        let at = |i: usize| from[i] + (goal[i] - from[i]) * u;
        body.launch((at(0), at(1) + 3.6 * u * (1.0 - u), at(2)), ((goal[0] - from[0]) / HOPS_IN, 0.0, (goal[2] - from[2]) / HOPS_IN));
        u >= 1.0
    }
}

/// An open bud drifts on the sanctuary pool to a place close to the curb, where no droplet swims, and gives way to Hero
/// when he wades there.
pub fn moor(body: &mut WpeBody, hero: Option<(f32, f32)>, dt: f32) {
    let (mx, mz) = SANCTUARY_POOL;
    let at = (body.x - mx, body.z - mz);
    let r = at.0.hypot(at.1).max(1e-3);
    let outwards = r + ((MOORS_AT - r) * 1.2).clamp(-0.5, 0.5) * dt;
    let next = (at.0 / r * outwards, at.1 / r * outwards);
    let (x, z) = match hero.map(|(x, z)| (x - mx, z - mz)) {
        Some(hero) => keep_clear(at, next, hero, FLOWER_CLEAR, (1.9, MOORS_AT), dt),
        None => next,
    };
    (body.x, body.z) = (mx + x, mz + z);
}

/// Lets a body that has settled for good float at rest on water that stands `level` metres high.
pub fn float_on(body: &mut WpeBody, level: f32, t: f32) {
    (body.active, body.settled, body.in_flight, body.floating_on_water) = (true, true, false, true);
    (body.vx, body.vy, body.vz) = (0.0, 0.0, 0.0);
    body.y = level + 0.30 * body.radius + 0.03 * (t * 2.6).sin();
}

/// Height of the ball of pollen in an open bud: whoever sits on it sits there.
pub fn cushion(body: &WpeBody) -> f32 {
    body.y - body.radius + RIDES + POLLEN_UP + POLLEN_TALL * POLLEN_SPREADS.1
}

fn bud(enc: &Encounters, i: usize) -> impl Iterator<Item = Posed> {
    let (body, mood, t) = (&enc.burr_buds[i], &enc.bud_moods[i], enc.timer);
    let turned = (mood.open / TURNS_AWAY).min(1.0);
    let open = ((mood.open - TURNS_AWAY) / (1.0 - TURNS_AWAY)).max(0.0);
    // It trembles when Hero comes close, gets pressed where it hits something, and ducks before it opens.
    let shivers = enc.bud_near_hero[i] * (1.0 - turned);
    let flat = body.bounce_squash * (1.0 - turned) + 0.45 * (PI * turned).sin();
    let (wide, tall) = (1.0 + 0.16 * flat, 1.0 - 0.30 * flat);
    let rocks = 0.035 * smooth(0.0, 1.0, open);
    // It hangs from its middle, so that it does not lean into the ground.
    let middle = V::new(body.x, body.y + RIDES * smooth(0.0, 1.0, open), body.z);
    let lean = Frame::upright(middle, 0.0).pitched(mood.lean[1] + rocks * (t * 0.9).sin()).rolled(rocks * (t * 0.73 + 1.0).sin() - mood.lean[0]);
    let shake = lean.yawed(FRAC_PI_2 - mood.yaw + 0.10 * shivers * (t * 27.0).sin()).rolled(0.06 * shivers * (t * 31.0).sin());
    let stand = shake.at_point([0.0, -body.radius, 0.0]);
    let whole = (open <= 0.0).then(|| Posed::new(PropKind::BurrBud, stand, 0.9).sized(wide, tall, wide));
    let sepals = (open > 0.0).then(|| Posed::new(PropKind::BudSepals, stand, 0.6));
    let pollen = (open > 0.0).then(|| {
        let sinks = smooth(0.0, 0.7, open);
        let (wide, tall) = (1.0 + (POLLEN_SPREADS.0 - 1.0) * sinks, 1.0 + (POLLEN_SPREADS.1 - 1.0) * sinks);
        let at = [POLLEN_AT[0], POLLEN_AT[1] + (POLLEN_UP - POLLEN_AT[1]) * sinks, POLLEN_AT[2]];
        Posed::new(PropKind::BudPollen, stand.at_point(at), 0.4).sized(wide, tall, wide)
    });
    let petals = (0..if open > 0.0 { PETALS } else { 0 }).map(move |k| {
        let out = PETAL_OPEN * unfolded(open, k) + 0.03 * (t * 1.7 + k as f32 * 1.3).sin() * open;
        // The one they all are was cut out of the back of the bud.
        let root = stand.yawed(PI + k as f32 * TAU / PETALS as f32).at_point(PETAL_AT);
        Posed::new(PropKind::BudPetal, root.pitched(out), 0.6)
    });
    whole.into_iter().chain(sepals).chain(pollen).chain(petals)
}

/// How far petal `k` has unfolded when the bud is `open` that far: one after another, and each a little too far at first.
fn unfolded(open: f32, k: usize) -> f32 {
    let u = ((open - 0.07 * k as f32) / 0.72).clamp(0.0, 1.0);
    smooth(0.0, 1.0, u) + 0.06 * (PI * u).sin()
}

// ---------------------------------------------------------------------------------------------------------------------
// Bounce mushrooms: red (#20) and frosty (#34)
// ---------------------------------------------------------------------------------------------------------------------

/// How high the cap of a frost mushroom is. Its model has the size it needs in the game.
const FROST_CAP: f32 = 0.879;

impl ShroomState {
    /// How it is stretched while nobody stands on it: across, and in height.
    fn size(&self) -> (f32, f32) {
        if self.frost { (1.0, 1.0) } else { (MUSHROOM_BASE_SCALE_XZ, MUSHROOM_BASE_SCALE_Y) }
    }

    /// Height of the cap over the ground it grows on while nobody stands on it.
    pub fn cap_height(&self) -> f32 {
        self.size().1 * if self.frost { FROST_CAP } else { MUSHROOM_LOCAL_CAP_Y } - MUSHROOM_EMBED_M
    }

    /// Height of the middle of its cap just now.
    pub fn cap_top_y(&self) -> f32 {
        let (_, pressed) = self.pad.scale_factors();
        self.base_y - MUSHROOM_EMBED_M + (self.cap_height() + MUSHROOM_EMBED_M) * pressed
    }
}

/// Each is turned, leans and spreads a little differently; all are equally high, so that Hero stands on every cap.
fn shroom(i: usize, sh: &ShroomState) -> Posed {
    let n = i as f32;
    let ((wide, tall), (bulge, pressed)) = (sh.size(), sh.pad.scale_factors());
    let wide = wide * bulge * (1.0 + 0.07 * (n * 1.73).sin());
    let at = V::new(sh.x, sh.base_y - MUSHROOM_EMBED_M, sh.z);
    let frame = Frame::upright(at, (n * 2.3999632 + 0.45).rem_euclid(TAU)).pitched(0.045 * (n * 2.1).sin()).rolled(0.045 * (n * 1.7).cos());
    let kind = if sh.frost { PropKind::FrostMushroom } else { PropKind::Mushroom };
    Posed::new(kind, frame, 2.4).sized(wide, tall * pressed, wide)
}

/// All of them as they stand just now.
/// Shrooms come first so `model_tests` indexing `enc.shrooms[i]` always maps 1:1 ahead of dorsal mushroom beetles.
pub fn parts(enc: &Encounters) -> impl Iterator<Item = Posed> + '_ {
    let shrooms = enc.shrooms.iter().enumerate().map(|(i, sh)| shroom(i, sh));
    let beetles = enc.beetles.iter().flat_map(|b| beetle(b, enc.timer));
    let pinecones = enc.pinecones.iter().filter_map(|pc| pinecone(pc, enc.timer));
    let toads = enc.wind_toads.iter().map(|td| wind_toad(td, enc.timer));
    let bouncers = enc.spores.iter().map(|s| bouncer(s, enc.timer));
    let buds = (0..enc.burr_buds.len()).flat_map(|i| bud(enc, i));
    shrooms.chain(beetles).chain(pinecones).chain(toads).chain(bouncers).chain(buds)
}
