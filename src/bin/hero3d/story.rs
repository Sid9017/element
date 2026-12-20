//! Chapter 1 ("原石静环 · 初醒"): 20–30 minute 64m × 48m 3-tier adventure & puzzle state machine.
//! Features:
//! - 6 interconnected oblique golden-ratio zones (Stone Still Ring -> Three-Boulder Archway ->
//!   Two-Tier Chained Rolling Stones -> East Root-Canopy Moss Forest -> Oblique Fallen-Log Seesaw
//!   & Wet Fissure -> SW Stone-Arch Cove, Twin Resonant Pillars, High Cliff Overlook & Water Awakening)
//! - 2 zero-inventory diegetic carried props balanced atop Origin Black's head:
//!   Hardwood Wedge (locks distant Seesaw pivot) & Pierced Resonant River Stone (unlocks Twin Pillars)
//! - 3 one-way shortcuts (Root-Forest deadfall log, Hidden B wildflower slab, Hidden C Moss-Shell bridge)
//! - 4 genuinely missable hidden branches (A: 3 River-Etched Pebbles -> Ancient Relief Alcove;
//!   B: West Pebble Spiral -> Wildflower Slab; C: Slow-Walk Shy Moss-Shell Critter -> River Bridge;
//!   D: High Cliff Leeward Wind-Whistle Rock)
//! - Critically-damped 2nd-order slow cinematic zoom-in camera rig (`smooth_damp`, zero abrupt jumps).
use super::{
    garden::{rgb, tint},
    physics::Environment,
    scene::{
        scene, smooth, standing_stone_pos, terrain, water_tier_at, HIDDEN_SPIRAL_POS, RELIEF_ALCOVE_POS,
        RESONANCE_PILLAR_POS, RING_CENTER, ROOT_HOLLOW_POS, SW_COVE_CENTER, UPPER_WATER_LEVEL, WATER_LEVEL,
        WIND_WHISTLE_POS,
    },
    sim::{Form, Hero, SCALE},
    sound::Sfx,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

// Zone 1: East-ridge loose stone step.
const RIDGE_STONE_START: (f32, f32) = (15.2, 6.2);
const RIDGE_STONE_END: (f32, f32) = (12.4, 6.8);

// Zone 3: Stagnant shallows, Dewling waiting ledge, and Two-Tier Chained Rolling Stones.
const LEDGE_WAIT_POS: (f32, f32) = (-0.8, 5.2);
const CHAIN_STONE1_START: (f32, f32) = (2.4, 6.8);
const CHAIN_STONE1_END: (f32, f32) = (0.35, 5.75);
const CHAIN_STONE2_START: (f32, f32) = (0.1, 5.6);
const CHAIN_STONE2_END: (f32, f32) = (-2.2, 4.4);
const MID_BOULDER_POS: (f32, f32) = (-4.8, 3.4);

// Zone 4: East Root-Canopy Forest shortcut deadfall return log.
const DEADFALL_PUSH_POS: (f32, f32) = (14.2, -5.2);
const DEADFALL_A: (f32, f32) = (13.8, -4.6);
const DEADFALL_B: (f32, f32) = (9.4, -2.0);

// Zone 5: Oblique fallen-log seesaw, seepage pool, and narrow wet rock fissure.
const SEESAW_NEAR: (f32, f32) = (-4.5, 3.2);
const SEESAW_PIVOT: (f32, f32) = (-6.2, 1.4);
const SEESAW_FAR: (f32, f32) = (-7.9, -0.4);
const SEEPAGE_POOL: (f32, f32) = (-7.8, -1.2);
const FISSURE_POS: (f32, f32) = (-6.4, -4.6);

// Zone 6b/6c: Mid-cliff blockage boulders, high cliff overlook, and SW upper-pool dam plug.
const CLIFF_BLOCKAGE_POS: (f32, f32) = (-3.1, -10.1);
const CLIFF_OVERLOOK: (f32, f32) = (-4.1, -12.4);
const DAM_PLUG_POS: (f32, f32) = (-10.6, -12.0);

// Hidden Branch A: 3 missable river-etched pebbles scattered across the 64m × 48m valley.
const PEBBLE_POS: [(f32, f32); 3] = [(18.6, 14.2), (21.4, -1.6), (-13.8, -8.4)];

// Hidden Branch B: wildflower-covered loose slab shortcut into Root Forest.
const WILDFLOWER_SLAB_POS: (f32, f32) = (11.6, -1.5);

// Hidden Branch C: Shy Moss-Shell Critter behind SW boulder & floating driftwood branch.
const TURTLE_START_POS: (f32, f32) = (-10.8, 7.6);
const DRIFTWOOD_POS: (f32, f32) = (-9.8, 8.2);
const TURTLE_BRIDGE_POS: (f32, f32) = (-8.2, 6.4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarriedProp {
    None,
    HardwoodWedge,
    ResonantStone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    OpeningStillness,
    ExploreRingAndGate,
    MetDewling,
    StoneStepped,
    SeesawCrossed,
    FissureTried,
    ResonanceOpened,
    CliffOverlookReached,
    WaterAwakened,
    RiverRestored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutsceneKind {
    Wake,
    MeetDewling,
    DewlingRevived,
    FissureBlocked,
    ResonanceOpen,
    ReliefUnveiled,
    CliffFinale,
    WaterAwaken,
}

#[derive(Clone, Copy, Debug)]
pub struct Cutscene {
    pub kind: CutsceneKind,
    pub age: f32,
    pub duration: f32,
    pub focus: [f32; 3],
    pub zoom: f32,
    pub golden_shift: [f32; 2],
    pub drip_played: bool,
}

pub struct CameraDirective {
    pub target: [f32; 3],
    pub zoom: f32,
}

/// Unconditionally stable 2nd-order critically damped spring (zero overshoot, velvety C1 motion).
fn smooth_damp(x: &mut f32, v: &mut f32, target: f32, omega: f32, dt: f32) {
    let f = 1.0 + omega * dt;
    let oo = omega * omega;
    let hoo = dt * oo;
    let hhoo = dt * hoo;
    let det_inv = 1.0 / (f + hhoo);
    let det_x = f * *x + dt * *v + hhoo * target;
    let det_v = *v + hoo * (target - *x);
    *x = det_x * det_inv;
    *v = det_v * det_inv;
}

pub struct Story {
    pub beat: Beat,
    pub cutscene: Option<Cutscene>,
    pub carried: CarriedProp,
    // Persistent critically-damped cinematic camera rig (zero abrupt snaps!).
    cam_target: [f32; 3],
    cam_vel: [f32; 3],
    cam_zoom: f32,
    cam_zoom_vel: f32,
    lead: [f32; 2],
    lead_vel: [f32; 2],
    post_cs_relax: f32,
    // Standing stones cooldown in Zone 1 Still Ring.
    stone_cd: [f32; 4],
    // Zone 1: East-ridge loose stone.
    pub ridge_stone_pushed: bool,
    pub ridge_stone_slide: f32,
    // Zone 3: Two-tier chained rolling stones.
    pub stone1_pushed: bool,
    pub stone1_slide: f32,
    pub stone2_slide: f32,
    stone2_splashed: bool,
    // Zone 4: Hardwood Wedge prop + Shortcut #1 deadfall return log.
    pub wedge_taken: bool,
    pub wedge_locked: bool,
    pub deadfall_toppled: bool,
    deadfall_anim: f32,
    // Zone 5: Oblique fallen-log seesaw + 2 loose river cobbles.
    pub cobbles_cleared: [bool; 2],
    cobble_fall: [f32; 2],
    pub seesaw_angle: f32,
    seesaw_creak_cd: f32,
    seesaw_progress: f32,
    // Zone 5: Narrow wet rock fissure cooldown.
    fissure_cd: f32,
    // Zone 6a/6b: Pierced Resonant River Stone + Twin Resonant Pillars unlocking cliff blockage.
    pub resonant_stone_taken: bool,
    pub resonance_unlocked: bool,
    resonance_anim: f32,
    resonance_pulse: f32,
    // Zone 6c: Upper pool SW dam plug.
    pub dam_open: bool,
    dam_burst: f32,
    // Hidden Branch A: 3 river-etched pebbles -> Northern Ancient Relief Alcove.
    pub pebbles_found: [bool; 3],
    pub alcove_open: f32,
    alcove_cutscene_done: bool,
    // Hidden Branch B: West pebble spiral -> warm dust mote -> Wildflower-covered loose slab shortcut.
    mote_active: bool,
    mote_t: f32,
    pub wildflower_shortcut: bool,
    wildflower_anim: f32,
    // Hidden Branch C: Shy Moss-Shell Critter -> River Stone Bridge shortcut.
    pub turtle_bridge: bool,
    turtle_shy: f32,
    turtle_x: f32,
    turtle_z: f32,
    driftwood_nudged: bool,
    // Hidden Branch D: Leeward Wind-Whistle Rock cooldown.
    whistle_cd: f32,
    // Dewling (露芽) live animation & world position.
    pub dew_x: f32,
    pub dew_z: f32,
    pub dew_y: f32,
    pub dew_hop: f32,
    pub dew_leaf_perk: f32,
    pub dew_yaw: f32,
    dew_timer: f32,
    // Clean natural air ambient ramp (0 during opening stillness -> 0.78 after waking).
    pub ambient_level: f32,
}

impl Story {
    pub fn new() -> Self {
        let ring_y = terrain(RING_CENTER.0, RING_CENTER.1);
        let init_focus = [RING_CENTER.0 + 0.35, ring_y + 0.16, RING_CENTER.1 - 0.22];
        let mut s = Self {
            beat: Beat::OpeningStillness,
            cutscene: None,
            carried: CarriedProp::None,
            cam_target: init_focus,
            cam_vel: [0.; 3],
            cam_zoom: 0.96,
            cam_zoom_vel: 0.,
            lead: [-0.48, -0.34],
            lead_vel: [0.; 2],
            post_cs_relax: 0.,
            stone_cd: [0.; 4],
            ridge_stone_pushed: false,
            ridge_stone_slide: 0.,
            stone1_pushed: false,
            stone1_slide: 0.,
            stone2_slide: 0.,
            stone2_splashed: false,
            wedge_taken: false,
            wedge_locked: false,
            deadfall_toppled: false,
            deadfall_anim: 0.,
            cobbles_cleared: [false; 2],
            cobble_fall: [0.; 2],
            seesaw_angle: 0.22,
            seesaw_creak_cd: 0.,
            seesaw_progress: 0.,
            fissure_cd: 0.,
            resonant_stone_taken: false,
            resonance_unlocked: false,
            resonance_anim: 0.,
            resonance_pulse: 0.,
            dam_open: false,
            dam_burst: 0.,
            pebbles_found: [false; 3],
            alcove_open: 0.,
            alcove_cutscene_done: false,
            mote_active: false,
            mote_t: 0.,
            wildflower_shortcut: false,
            wildflower_anim: 0.,
            turtle_bridge: false,
            turtle_shy: 0.,
            turtle_x: TURTLE_START_POS.0,
            turtle_z: TURTLE_START_POS.1,
            driftwood_nudged: false,
            whistle_cd: 0.,
            dew_x: LEDGE_WAIT_POS.0,
            dew_z: LEDGE_WAIT_POS.1,
            dew_y: terrain(LEDGE_WAIT_POS.0, LEDGE_WAIT_POS.1),
            dew_hop: 0.,
            dew_leaf_perk: 0.,
            dew_yaw: -2.2,
            dew_timer: 0.,
            ambient_level: 0.,
        };
        s.cutscene = Some(Cutscene {
            kind: CutsceneKind::Wake,
            age: 0.,
            duration: 4.8,
            focus: [RING_CENTER.0, ring_y + 0.16, RING_CENTER.1],
            zoom: 0.96,
            golden_shift: [0.35, -0.22],
            drip_played: false,
        });
        s
    }

    pub fn skip_opening(&mut self, hero: &Hero) {
        self.cutscene = None;
        self.beat = Beat::ExploreRingAndGate;
        self.ambient_level = 0.78;
        self.cam_target = [hero.camera[0] - 0.48, hero.camera[1] + 0.34, hero.camera[2] - 0.34];
        self.cam_vel = [0.; 3];
        self.cam_zoom = hero.zoom;
        self.cam_zoom_vel = 0.;
    }

    fn start_cutscene(&mut self, kind: CutsceneKind, duration: f32, focus: [f32; 3], zoom: f32, golden_shift: [f32; 2]) {
        self.cutscene = Some(Cutscene {
            kind,
            age: 0.,
            duration,
            focus,
            zoom,
            golden_shift,
            drip_played: false,
        });
    }

    pub fn is_input_locked(&self) -> bool {
        if let Some(cs) = self.cutscene {
            match cs.kind {
                CutsceneKind::Wake => cs.age < 1.85,
                CutsceneKind::FissureBlocked => cs.age < 0.95,
                _ => cs.age < cs.duration * 0.50,
            }
        } else {
            false
        }
    }

    /// Dynamic walkable floor support across rolling stones, seesaw log, deadfall bridge,
    /// wildflower slab shortcut, and the Shy Moss-Shell river bridge!
    pub fn dynamic_floor(&self, x: f32, z: f32) -> Option<f32> {
        let mut top: Option<f32> = None;
        let mut offer = |y: f32| {
            top = Some(top.map_or(y, |cur| cur.max(y)));
        };

        // 1. Zone 1 East-Ridge loose stone.
        let (rx, rz) = lerp2(RIDGE_STONE_START, RIDGE_STONE_END, smooth(0., 1., self.ridge_stone_slide));
        if (x - rx).hypot(z - rz) < 0.58 {
            offer(terrain(rx, rz) + 0.28);
        }

        // 2. Zone 3 Chained rolling stones (Tier 1 & Tier 2).
        let (s1x, s1z) = lerp2(CHAIN_STONE1_START, CHAIN_STONE1_END, smooth(0., 1., self.stone1_slide));
        if (x - s1x).hypot(z - s1z) < 0.56 {
            offer(terrain(s1x, s1z).max(WATER_LEVEL) + 0.26);
        }
        let (s2x, s2z) = lerp2(CHAIN_STONE2_START, CHAIN_STONE2_END, smooth(0., 1., self.stone2_slide));
        if (x - s2x).hypot(z - s2z) < 0.62 {
            offer(terrain(s2x, s2z).max(WATER_LEVEL - 0.04) + 0.28);
        }

        // 3. Zone 4 One-Way Shortcut #1: toppled Root-Forest deadfall log bridge.
        if self.deadfall_anim > 0.75 {
            let (u, dist) = seg_project(x, z, DEADFALL_A, DEADFALL_B);
            if dist < 0.52 && (-0.05..=1.05).contains(&u) {
                let ya = terrain(DEADFALL_A.0, DEADFALL_A.1) + 0.24;
                let yb = terrain(DEADFALL_B.0, DEADFALL_B.1) + 0.24;
                offer(ya + (yb - ya) * u.clamp(0., 1.));
            }
        }

        // 4. Zone 5 Oblique Fallen-Log Seesaw.
        let (u, dist) = seg_project(x, z, SEESAW_NEAR, SEESAW_FAR);
        if dist < 0.48 && (-0.06..=1.06).contains(&u) {
            let half = (SEESAW_FAR.0 - SEESAW_NEAR.0).hypot(SEESAW_FAR.1 - SEESAW_NEAR.1) * 0.52;
            let along = (u.clamp(0., 1.) - 0.5) * 2.0 * half;
            let pivot_y = WATER_LEVEL + 0.16;
            offer(pivot_y - along * self.seesaw_angle + 0.20);
        }

        // 5. Hidden Branch B Shortcut #2: Wildflower-covered loose slab stairs.
        if self.wildflower_anim > 0.65 && (x - WILDFLOWER_SLAB_POS.0).hypot(z - WILDFLOWER_SLAB_POS.1) < 0.95 {
            offer(terrain(WILDFLOWER_SLAB_POS.0, WILDFLOWER_SLAB_POS.1) + 0.34);
        }

        // 6. Hidden Branch C Shortcut #3: Shy Moss-Shell Critter dry river bridge!
        if self.turtle_bridge && (x - self.turtle_x).hypot(z - self.turtle_z) < 1.25 {
            offer(WATER_LEVEL + 0.24);
        }

        top
    }

    /// Update the critically-damped cinematic camera rig smoothly every frame (zero abrupt jumps!).
    fn update_camera_rig(&mut self, dt: f32, hero: &Hero) {
        let (goal_lx, goal_lz) = if hero.close {
            (0., 0.)
        } else {
            (-0.48 + hero.vx * 0.16, -0.34 + hero.vz * 0.16)
        };
        smooth_damp(&mut self.lead[0], &mut self.lead_vel[0], goal_lx, 1.35, dt);
        smooth_damp(&mut self.lead[1], &mut self.lead_vel[1], goal_lz, 1.35, dt);

        let follow_target = [
            hero.camera[0] + self.lead[0],
            hero.camera[1] + 0.34,
            hero.camera[2] + self.lead[1],
        ];

        let (goal_target, goal_zoom, omega_pos, omega_zoom) = if let Some(cs) = self.cutscene {
            let tail = smooth(cs.duration - 1.45, cs.duration, cs.age);
            let cs_goal = [
                cs.focus[0] + cs.golden_shift[0],
                cs.focus[1],
                cs.focus[2] + cs.golden_shift[1],
            ];
            let blended = [
                cs_goal[0] + (follow_target[0] - cs_goal[0]) * tail,
                cs_goal[1] + (follow_target[1] - cs_goal[1]) * tail,
                cs_goal[2] + (follow_target[2] - cs_goal[2]) * tail,
            ];
            let zoom = cs.zoom + (hero.zoom - cs.zoom) * tail;
            (blended, zoom, 1.42, 1.28)
        } else {
            self.post_cs_relax = (self.post_cs_relax - dt * 0.42).max(0.);
            let relax = smooth(0., 1., self.post_cs_relax);
            let op = 2.45 - 1.00 * relax;
            let oz = 1.95 - 0.65 * relax;
            (follow_target, hero.zoom, op, oz)
        };

        for k in 0..3 {
            smooth_damp(&mut self.cam_target[k], &mut self.cam_vel[k], goal_target[k], omega_pos, dt);
        }
        smooth_damp(&mut self.cam_zoom, &mut self.cam_zoom_vel, goal_zoom, omega_zoom, dt);
    }

    pub fn camera_directive(&self, _hero: &Hero) -> CameraDirective {
        CameraDirective {
            target: self.cam_target,
            zoom: self.cam_zoom,
        }
    }

    pub fn step(
        &mut self,
        dt: f32,
        hero: &mut Hero,
        env: &mut Environment,
        any_move: bool,
        play: &mut impl FnMut(Sfx),
    ) {
        if hero.paused {
            return;
        }
        self.dew_timer += dt;
        for cd in &mut self.stone_cd {
            *cd = (*cd - dt).max(0.);
        }
        self.seesaw_creak_cd = (self.seesaw_creak_cd - dt).max(0.);
        self.fissure_cd = (self.fissure_cd - dt).max(0.);
        self.whistle_cd = (self.whistle_cd - dt).max(0.);
        self.resonance_pulse = (self.resonance_pulse - dt * 0.55).max(0.);

        // Keep valley utterly still during opening stillness until Origin Black wakes!
        env.set_breeze_enabled(self.beat != Beat::OpeningStillness);
        let target_amb = if self.beat == Beat::OpeningStillness { 0.0 } else { 0.78 };
        self.ambient_level += (target_amb - self.ambient_level) * (1. - (-1.4 * dt).exp());

        // Advance active zoom-in cutscene.
        if let Some(mut cs) = self.cutscene {
            cs.age += dt;
            if cs.kind == CutsceneKind::Wake && !cs.drip_played && cs.age >= 0.55 {
                cs.drip_played = true;
                play(Sfx::CliffDrop);
            }
            if cs.kind == CutsceneKind::CliffFinale && !cs.drip_played && cs.age >= 0.95 {
                cs.drip_played = true;
                play(Sfx::CliffDrop);
            }
            let done = cs.age >= cs.duration || (any_move && !self.is_input_locked() && cs.age > 1.9);
            if done {
                if cs.kind == CutsceneKind::Wake && self.beat == Beat::OpeningStillness {
                    self.beat = Beat::ExploreRingAndGate;
                }
                self.post_cs_relax = 1.0;
                self.cutscene = None;
            } else {
                self.cutscene = Some(cs);
            }
        }

        // 1. Zone 1: Standing stones tactile resonance in Stone Still Ring + East-ridge loose stone.
        for idx in 0..4 {
            let (sx, sz) = standing_stone_pos(idx);
            let d = (hero.x - sx).hypot(hero.z - sz);
            let min_d = 0.25 + hero.radius();
            if d < min_d && d > 0.001 {
                let nx = (hero.x - sx) / d;
                let nz = (hero.z - sz) / d;
                hero.x = sx + nx * min_d;
                hero.z = sz + nz * min_d;
                let inward = (hero.vx * nx + hero.vz * nz).min(0.);
                hero.vx -= inward * nx;
                hero.vz -= inward * nz;
                if self.stone_cd[idx] <= 0. {
                    self.stone_cd[idx] = 0.85;
                    play(Sfx::StandingStone);
                }
            }
        }
        if !self.ridge_stone_pushed {
            if (hero.x - RIDGE_STONE_START.0).hypot(hero.z - RIDGE_STONE_START.1) < 0.72 && hero.height < 0.35 {
                self.ridge_stone_pushed = true;
                play(Sfx::StoneRoll);
            }
        } else if self.ridge_stone_slide < 1. {
            self.ridge_stone_slide = (self.ridge_stone_slide + dt * 1.4).min(1.);
        }

        // 2. Zone 2 -> 3: First encounter zoom-in on Dewling after crossing Three-Boulder Archway!
        if self.beat == Beat::ExploreRingAndGate && hero.x < 5.5 && hero.z < 7.8 && hero.z > -1.0 {
            self.beat = Beat::MetDewling;
            self.start_cutscene(
                CutsceneKind::MeetDewling,
                4.5,
                [LEDGE_WAIT_POS.0, terrain(LEDGE_WAIT_POS.0, LEDGE_WAIT_POS.1) + 0.32, LEDGE_WAIT_POS.1],
                0.72,
                [0.45, -0.15],
            );
        }

        // 3. Zone 3: Two-Tier Chained Rolling Stones!
        if !self.stone1_pushed {
            if (hero.x - CHAIN_STONE1_START.0).hypot(hero.z - CHAIN_STONE1_START.1) < 0.72 && hero.height < 0.35 {
                self.stone1_pushed = true;
                if (self.beat as u8) < (Beat::StoneStepped as u8) {
                    self.beat = Beat::StoneStepped;
                }
                play(Sfx::StoneRoll);
            }
        } else if self.stone1_slide < 1. {
            self.stone1_slide = (self.stone1_slide + dt * 1.35).min(1.);
            if self.stone1_slide >= 0.88 && self.stone2_slide == 0. {
                play(Sfx::StandingStone);
                play(Sfx::StoneRoll);
            }
        }
        if self.stone1_slide >= 0.88 && self.stone2_slide < 1. {
            self.stone2_slide = (self.stone2_slide + dt * 1.25).min(1.);
            if self.stone2_slide >= 1. && !self.stone2_splashed {
                self.stone2_splashed = true;
                play(Sfx::WaterDrop);
            }
        }

        // 4. Zone 4: East Root-Canopy Forest -> Pick up Hardwood Wedge + Push Deadfall Shortcut #1!
        if !self.wedge_taken && !self.wedge_locked && self.carried == CarriedProp::None {
            if (hero.x - ROOT_HOLLOW_POS.0).hypot(hero.z - ROOT_HOLLOW_POS.1) < 0.85 {
                self.wedge_taken = true;
                self.carried = CarriedProp::HardwoodWedge;
                play(Sfx::LogSeesaw);
                play(Sfx::SwitchClick);
            }
        }
        if !self.deadfall_toppled {
            if (hero.x - DEADFALL_PUSH_POS.0).hypot(hero.z - DEADFALL_PUSH_POS.1) < 0.85 && hero.height < 0.35 {
                self.deadfall_toppled = true;
                play(Sfx::LogSeesaw);
            }
        } else if self.deadfall_anim < 1. {
            self.deadfall_anim = (self.deadfall_anim + dt * 1.15).min(1.);
        }

        // 5. Zone 5: Distant Mechanism #1 — Lock Hardwood Wedge into Seesaw Pivot + Clear 2 Cobbles!
        if !self.wedge_locked && self.carried == CarriedProp::HardwoodWedge {
            if (hero.x - SEESAW_PIVOT.0).hypot(hero.z - SEESAW_PIVOT.1) < 1.15 {
                self.wedge_locked = true;
                self.carried = CarriedProp::None;
                play(Sfx::LogSeesaw);
                play(Sfx::SwitchClick);
            }
        }
        let cobble_pos = [
            (SEESAW_FAR.0 + 0.25, SEESAW_FAR.1 + 0.16),
            (SEESAW_FAR.0 - 0.12, SEESAW_FAR.1 - 0.16),
        ];
        for k in 0..2 {
            if !self.cobbles_cleared[k] {
                let (cx, cz) = cobble_pos[k];
                if (hero.x - cx).hypot(hero.z - cz) < 0.72 && hero.height < 0.42 {
                    self.cobbles_cleared[k] = true;
                    play(Sfx::StoneRoll);
                    play(Sfx::WaterDrop);
                }
            } else if self.cobble_fall[k] < 1. {
                self.cobble_fall[k] = (self.cobble_fall[k] + dt * 2.4).min(1.);
            }
        }

        let all_cobbles_off = self.cobbles_cleared[0] && self.cobbles_cleared[1];
        let ax = SEESAW_FAR.0 - SEESAW_NEAR.0;
        let az = SEESAW_FAR.1 - SEESAW_NEAR.1;
        let alen = ax.hypot(az);
        let (dx, dz) = (ax / alen, az / alen);
        let hx = hero.x - SEESAW_PIVOT.0;
        let hz = hero.z - SEESAW_PIVOT.1;
        let along = hx * dx + hz * dz;
        let across = (hx * -dz + hz * dx).abs();
        let on_seesaw = across < 0.65 && along.abs() < alen * 0.56 && hero.height < 0.35;

        let target_angle = if !all_cobbles_off {
            0.22
        } else if !self.wedge_locked {
            // Unwedged seesaw wobbles nervously until anchored with the Hardwood Wedge from Root Forest!
            if on_seesaw {
                (along / (alen * 0.45)).clamp(-1., 1.) * 0.28 + (self.dew_timer * 6.5).sin() * 0.06
            } else {
                0.14 + (self.dew_timer * 2.2).sin() * 0.04
            }
        } else if on_seesaw {
            (along / (alen * 0.54)).clamp(-1., 1.) * 0.18
        } else if (self.beat as u8) >= (Beat::SeesawCrossed as u8) {
            0.12
        } else {
            0.02
        };
        let delta_ang = (target_angle - self.seesaw_angle).abs();
        self.seesaw_angle += (target_angle - self.seesaw_angle) * (1. - (-6.5 * dt).exp());
        if delta_ang > 0.08 && self.seesaw_creak_cd <= 0. && all_cobbles_off {
            self.seesaw_creak_cd = 0.85;
            play(Sfx::LogSeesaw);
        }

        // Dewling crosses the oblique seesaw smoothly once cobbles are cleared AND Hardwood Wedge is locked!
        if self.beat == Beat::StoneStepped && all_cobbles_off && self.wedge_locked {
            if on_seesaw && along < -0.10 {
                self.seesaw_progress = (self.seesaw_progress + dt * 0.55).min(0.45);
            } else if on_seesaw && self.seesaw_progress > 0.25 {
                let hero_u = ((along / (alen * 0.52)) * 0.5 + 0.5).clamp(0., 1.);
                if hero_u > self.seesaw_progress - 0.18 {
                    self.seesaw_progress = (self.seesaw_progress + dt * 0.62).min(1.0);
                }
            } else if !on_seesaw && self.seesaw_progress > 0.05 && self.seesaw_progress < 0.88 {
                self.seesaw_progress = (self.seesaw_progress - dt * 0.85).max(0.);
            }
            if self.seesaw_progress >= 0.96 {
                self.beat = Beat::SeesawCrossed;
                play(Sfx::NpcCheer);
                play(Sfx::WaterDrop);
                self.start_cutscene(
                    CutsceneKind::DewlingRevived,
                    4.6,
                    [SEEPAGE_POOL.0, WATER_LEVEL + 0.28, SEEPAGE_POOL.1],
                    0.86,
                    [0.32, -0.18],
                );
            }
        }

        // 6. Zone 5: Narrow wet rock fissure squish-bounce!
        let d_fis = (hero.x - FISSURE_POS.0).hypot(hero.z - FISSURE_POS.1);
        if d_fis < 0.68 && hero.form == Form::Ink && hero.height < 0.35 && self.fissure_cd <= 0. {
            self.fissure_cd = 1.45;
            hero.squish = 1.0;
            let nx = (hero.x - FISSURE_POS.0) / d_fis.max(0.01);
            let nz = (hero.z - FISSURE_POS.1) / d_fis.max(0.01);
            hero.vx = nx * 2.8;
            hero.vz = nz * 2.8;
            hero.lift_speed = -4.2;
            play(Sfx::SquishBoing);
            if (self.beat as u8) < (Beat::FissureTried as u8) {
                self.beat = Beat::FissureTried;
                self.start_cutscene(
                    CutsceneKind::FissureBlocked,
                    3.2,
                    [FISSURE_POS.0 + 0.15, WATER_LEVEL + 0.32, FISSURE_POS.1 + 0.15],
                    0.80,
                    [0.18, -0.12],
                );
            }
        }

        // 7. Zone 6a -> 6b: Pick up heavy Pierced Resonant River Stone in SW Cove & slot into Twin Pillars!
        if !self.resonant_stone_taken && !self.resonance_unlocked && self.carried == CarriedProp::None {
            if (hero.x - SW_COVE_CENTER.0).hypot(hero.z - SW_COVE_CENTER.1) < 1.05 {
                self.resonant_stone_taken = true;
                self.carried = CarriedProp::ResonantStone;
                play(Sfx::StandingStone);
            }
        }
        if !self.resonance_unlocked && self.carried == CarriedProp::ResonantStone {
            if (hero.x - RESONANCE_PILLAR_POS.0).hypot(hero.z - RESONANCE_PILLAR_POS.1) < 1.05 {
                self.resonance_unlocked = true;
                self.carried = CarriedProp::None;
                hero.carry_weight = 0.0;
                self.resonance_pulse = 1.0;
                if (self.beat as u8) < (Beat::ResonanceOpened as u8) {
                    self.beat = Beat::ResonanceOpened;
                }
                play(Sfx::StandingStone);
                play(Sfx::LearnChord);
                play(Sfx::StoneRoll);
                self.start_cutscene(
                    CutsceneKind::ResonanceOpen,
                    4.4,
                    [CLIFF_BLOCKAGE_POS.0, terrain(CLIFF_BLOCKAGE_POS.0, CLIFF_BLOCKAGE_POS.1) + 0.35, CLIFF_BLOCKAGE_POS.1],
                    0.74,
                    [0.36, -0.16],
                );
            }
        }
        if self.resonance_unlocked {
            self.resonance_anim = (self.resonance_anim + dt * 0.85).min(1.);
        } else {
            // Physically bar the upper cliff switchback with loose blockage boulders until Twin Pillars sing!
            let d_blk = (hero.x - CLIFF_BLOCKAGE_POS.0).hypot(hero.z - CLIFF_BLOCKAGE_POS.1);
            let min_d = 1.15 + hero.radius();
            if d_blk < min_d && d_blk > 0.001 && hero.height < 0.95 {
                let nx = (hero.x - CLIFF_BLOCKAGE_POS.0) / d_blk;
                let nz = (hero.z - CLIFF_BLOCKAGE_POS.1) / d_blk;
                hero.x = CLIFF_BLOCKAGE_POS.0 + nx * min_d;
                hero.z = CLIFF_BLOCKAGE_POS.1 + nz * min_d;
                let inward = (hero.vx * nx + hero.vz * nz).min(0.);
                hero.vx -= inward * nx;
                hero.vz -= inward * nz;
                if self.stone_cd[0] <= 0. {
                    self.stone_cd[0] = 0.75;
                    play(Sfx::StandingStone);
                }
            }
        }

        // 8. Zone 6c: High Cliff Overlook finale zoom-in beside unlit cliff stone lantern!
        let d_overlook = (hero.x - CLIFF_OVERLOOK.0).hypot(hero.z - CLIFF_OVERLOOK.1);
        if d_overlook < 1.35 && hero.floor() > 1.85 && (self.beat as u8) < (Beat::CliffOverlookReached as u8) {
            self.beat = Beat::CliffOverlookReached;
            self.start_cutscene(
                CutsceneKind::CliffFinale,
                5.2,
                [-8.55, UPPER_WATER_LEVEL + 0.10, -11.65],
                0.70,
                [0.65, 0.35],
            );
        }

        // 9. Seamless Chapter 2 Handoff: stepping into NW Upper Cliff Spring Pool awakens Water Form!
        if hero.unlocked_forms < 2 && water_tier_at(hero.x, hero.z) == 2 && hero.floor() + hero.height < UPPER_WATER_LEVEL + 0.12 {
            hero.unlock_next_form();
            hero.form = Form::Water;
            hero.turn = 1.0;
            self.beat = Beat::WaterAwakened;
            play(Sfx::LearnChord);
            play(Sfx::WaterDrop);
            self.start_cutscene(
                CutsceneKind::WaterAwaken,
                3.8,
                [hero.x, UPPER_WATER_LEVEL + 0.18, hero.z],
                0.82,
                [0.24, -0.14],
            );
        }

        // 10. Bonus Chapter 2 payoff: swimming into SW upper-pool boulder dam bursts the whole river open!
        if !self.dam_open && hero.form == Form::Water && (hero.x - DAM_PLUG_POS.0).hypot(hero.z - DAM_PLUG_POS.1) < 1.15 {
            self.dam_open = true;
            self.beat = Beat::RiverRestored;
            play(Sfx::StoneRoll);
            play(Sfx::StageClear);
        }
        if self.dam_open {
            self.dam_burst = (self.dam_burst + dt * 0.95).min(1.);
            env.water_flow += (1.0 - env.water_flow) * (1. - (-1.8 * dt).exp());
        } else {
            env.water_flow = 0.06;
        }

        // === 4 GENUINELY MISSABLE HIDDEN BRANCHES ===
        // Hidden A: 3 River-Etched Pebbles -> Northern Ancient Relief Alcove rolls open!
        for i in 0..3 {
            if !self.pebbles_found[i] {
                let (px, pz) = PEBBLE_POS[i];
                if (hero.x - px).hypot(hero.z - pz) < 0.78 {
                    self.pebbles_found[i] = true;
                    play(Sfx::StandingStone);
                    if self.pebbles_found.iter().all(|&f| f) {
                        play(Sfx::LearnChord);
                        play(Sfx::StoneRoll);
                    }
                }
            }
        }
        if self.pebbles_found.iter().all(|&f| f) {
            self.alcove_open = (self.alcove_open + dt * 0.75).min(1.);
            if !self.alcove_cutscene_done && (hero.x - RELIEF_ALCOVE_POS.0).hypot(hero.z - RELIEF_ALCOVE_POS.1) < 2.1 {
                self.alcove_cutscene_done = true;
                self.start_cutscene(
                    CutsceneKind::ReliefUnveiled,
                    4.0,
                    [RELIEF_ALCOVE_POS.0, terrain(RELIEF_ALCOVE_POS.0, RELIEF_ALCOVE_POS.1) + 0.55, RELIEF_ALCOVE_POS.1],
                    0.82,
                    [0.24, -0.14],
                );
            }
        }

        // Hidden B: West Pebble Spiral -> warm golden dust mote guiding to Wildflower-Covered Slab Shortcut #2!
        if !self.mote_active && (hero.x - HIDDEN_SPIRAL_POS.0).hypot(hero.z - HIDDEN_SPIRAL_POS.1) < 0.65 && hero.impact > 0.1 {
            self.mote_active = true;
            self.mote_t = 0.;
            play(Sfx::SwitchClick);
        }
        if self.mote_active {
            self.mote_t += dt;
            if self.mote_t > 8.5 {
                self.mote_active = false;
            }
        }
        if !self.wildflower_shortcut {
            if (hero.x - WILDFLOWER_SLAB_POS.0).hypot(hero.z - WILDFLOWER_SLAB_POS.1) < 0.85 && hero.height < 0.35 {
                self.wildflower_shortcut = true;
                play(Sfx::StoneRoll);
            }
        } else if self.wildflower_anim < 1. {
            self.wildflower_anim = (self.wildflower_anim + dt * 1.4).min(1.);
        }

        // Hidden C: Slow-walk Shy Moss-Shell Critter -> River Stone Bridge Shortcut #3!
        let hero_speed = hero.vx.hypot(hero.vz);
        if !self.turtle_bridge {
            let d_turt = (hero.x - self.turtle_x).hypot(hero.z - self.turtle_z);
            let shy_goal = if d_turt < 3.6 && hero_speed > 1.45 { 1.0 } else { 0.0 };
            self.turtle_shy += (shy_goal - self.turtle_shy) * (1. - (-6.0 * dt).exp());
            if !self.driftwood_nudged
                && (hero.x - DRIFTWOOD_POS.0).hypot(hero.z - DRIFTWOOD_POS.1) < 0.92
                && hero_speed <= 1.45
                && self.turtle_shy < 0.55
            {
                self.driftwood_nudged = true;
                self.turtle_bridge = true;
                play(Sfx::NpcCheer);
                play(Sfx::WaterDrop);
            }
        } else {
            self.turtle_shy *= 0.9;
            self.turtle_x += (TURTLE_BRIDGE_POS.0 - self.turtle_x) * (1. - (-2.2 * dt).exp());
            self.turtle_z += (TURTLE_BRIDGE_POS.1 - self.turtle_z) * (1. - (-2.2 * dt).exp());
        }

        // Hidden D: High Cliff Leeward Wind-Whistle Rock!
        let d_whistle = (hero.x - WIND_WHISTLE_POS.0).hypot(hero.z - WIND_WHISTLE_POS.1);
        if d_whistle < 1.15 && hero_speed < 0.45 && self.whistle_cd <= 0. {
            self.whistle_cd = 7.5;
            play(Sfx::WindWhoosh);
            if env.breeze_intensity() < 0.25 {
                env.trigger_breeze();
            }
        }

        // 11. Synchronize carry weight, update Dewling & step the critically-damped cinematic camera rig!
        hero.carry_weight = match self.carried {
            CarriedProp::None => 0.0,
            CarriedProp::HardwoodWedge => 0.16,
            CarriedProp::ResonantStone => 1.0,
        };
        self.update_dewling(dt, hero);
        self.update_camera_rig(dt, hero);
    }

    fn update_dewling(&mut self, dt: f32, hero: &Hero) {
        let revived = (self.beat as u8) >= (Beat::SeesawCrossed as u8);
        let leaf_goal = if revived {
            1.0
        } else if self.stone2_slide > 0.85 {
            0.35
        } else {
            0.0
        };
        self.dew_leaf_perk += (leaf_goal - self.dew_leaf_perk) * (1. - (-6.5 * dt).exp());

        let (tx, tz) = match self.beat {
            Beat::OpeningStillness | Beat::ExploreRingAndGate | Beat::MetDewling => LEDGE_WAIT_POS,
            Beat::StoneStepped => {
                if self.stone2_slide < 0.85 {
                    LEDGE_WAIT_POS
                } else if self.seesaw_progress > 0.02 {
                    lerp2(SEESAW_NEAR, SEESAW_FAR, self.seesaw_progress)
                } else {
                    MID_BOULDER_POS
                }
            }
            Beat::SeesawCrossed => {
                if let Some(cs) = self.cutscene {
                    if cs.kind == CutsceneKind::DewlingRevived {
                        SEEPAGE_POOL
                    } else {
                        (FISSURE_POS.0 + 0.65, FISSURE_POS.1 + 0.45)
                    }
                } else {
                    (FISSURE_POS.0 + 0.65, FISSURE_POS.1 + 0.45)
                }
            }
            Beat::FissureTried => (RESONANCE_PILLAR_POS.0 - 0.5, RESONANCE_PILLAR_POS.1 + 1.0),
            Beat::ResonanceOpened | Beat::CliffOverlookReached | Beat::WaterAwakened | Beat::RiverRestored => {
                (CLIFF_OVERLOOK.0 + 0.55, CLIFF_OVERLOOK.1 + 0.40)
            }
        };

        let dx = tx - self.dew_x;
        let dz = tz - self.dew_z;
        let dist = dx.hypot(dz);
        let move_speed = if revived { 2.65 } else { 1.75 };
        if dist > 0.04 {
            let step = (move_speed * dt).min(dist);
            self.dew_x += dx / dist * step;
            self.dew_z += dz / dist * step;
            self.dew_yaw = dz.atan2(dx);
            self.dew_hop = (self.dew_timer * 10.5).sin().abs() * 0.11;
        } else {
            let look_x = hero.x - self.dew_x;
            let look_z = hero.z - self.dew_z;
            self.dew_yaw = look_z.atan2(look_x);
            if !revived && matches!(self.beat, Beat::MetDewling | Beat::ExploreRingAndGate) {
                let cyc = (self.dew_timer % 2.4) / 2.4;
                self.dew_hop = if cyc < 0.25 { (cyc / 0.25 * PI).sin() * 0.16 } else { 0. };
            } else if revived {
                self.dew_hop = ((self.dew_timer * 5.2).sin().max(0.)).powi(2) * 0.09;
            } else {
                self.dew_hop = 0.;
            }
        }
        let base_y = scene().floor(self.dew_x, self.dew_z).max(WATER_LEVEL + 0.02);
        let log_y = if self.beat == Beat::StoneStepped && self.seesaw_progress > 0.02 {
            let half = (SEESAW_FAR.0 - SEESAW_NEAR.0).hypot(SEESAW_FAR.1 - SEESAW_NEAR.1) * 0.52;
            let along = (self.seesaw_progress - 0.5) * 2.0 * half;
            WATER_LEVEL + 0.16 - along * self.seesaw_angle + 0.20
        } else {
            base_y
        };
        self.dew_y = log_y + self.dew_hop;
    }

    pub fn draw(&self, hero: &Hero) {
        let t = hero.time;
        // Zone 1 & Zone 3 rolling stones.
        draw_rolling_stone(RIDGE_STONE_START, RIDGE_STONE_END, self.ridge_stone_slide, 0.42);
        draw_rolling_stone(CHAIN_STONE1_START, CHAIN_STONE1_END, self.stone1_slide, 0.44);
        draw_rolling_stone(CHAIN_STONE2_START, CHAIN_STONE2_END, self.stone2_slide, 0.48);
        // Zone 4 Root-Forest Hardwood Wedge resting cleanly on its mossy shrine pedestal + luminous halo!
        if !self.wedge_taken && !self.wedge_locked {
            let (wx, wz) = ROOT_HOLLOW_POS;
            let wy = terrain(wx, wz) + 0.25 + (t * 2.2).sin() * 0.025;
            draw_hardwood_wedge(V::new(wx, wy, wz), 0.65 + (t * 0.6).sin() * 0.12, 1.38);
        }
        draw_deadfall_shortcut(self.deadfall_anim);
        // Zone 5 Oblique seesaw + locked wedge + cobbles + narrow wet fissure.
        draw_oblique_seesaw(self.seesaw_angle, self.wedge_locked, &self.cobbles_cleared, &self.cobble_fall);
        draw_narrow_fissure(t);
        // Zone 6a/6b Pierced Resonant Stone, Twin Pillar socket resonance, and Cliff Blockage boulders.
        if !self.resonant_stone_taken && !self.resonance_unlocked {
            let (cx, cz) = SW_COVE_CENTER;
            let cy = terrain(cx, cz) + 0.28 + (t * 2.0).sin() * 0.025;
            draw_resonant_stone(V::new(cx, cy, cz), 0.48 + t * 0.35);
        }
        if self.resonance_unlocked {
            let (px, pz) = RESONANCE_PILLAR_POS;
            draw_resonant_stone(V::new(px, terrain(px, pz) + 0.34, pz), 0.45);
            if self.resonance_pulse > 0.02 {
                draw_resonance_ring(V::new(px, terrain(px, pz) + 0.38, pz), 1.0 - self.resonance_pulse);
            }
        }
        draw_cliff_blockage(self.resonance_anim);
        // Zone 6c Dam plug & Dewling companion.
        draw_dam_plug(self.dam_burst);
        draw_dewling(self.dew_x, self.dew_y, self.dew_z, self.dew_yaw, self.dew_leaf_perk, self.dew_timer);
        // Hidden A: 3 River-Etched Pebbles & Ancient Relief Alcove capstone.
        draw_pebbles_and_alcove(&self.pebbles_found, self.alcove_open, t);
        // Hidden B: Wildflower-covered loose slab.
        draw_wildflower_slab(self.wildflower_anim);
        // Hidden C: Shy Moss-Shell Critter & floating driftwood branch.
        draw_moss_shell_critter(self.turtle_x, self.turtle_z, self.turtle_shy, self.turtle_bridge, self.driftwood_nudged, t);
        // Diegetic carried prop balanced visibly atop Origin Black's head (ZERO inventory UI!).
        draw_carried_prop(self.carried, hero);

        // Soft alpha-blended luminous halos, sunbeams, lantern fireflies & guiding spirit wisps (depth-mask off -> ZERO Z-fighting!).
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        self.draw_auras_and_wayfinding(t);
        if self.mote_active {
            draw_hidden_mote(self.mote_t);
        }
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }

    fn draw_auras_and_wayfinding(&self, t: f32) {
        // 1. Prominent warm golden aura + rising sunbeam + orbiting fireflies on Hardwood Wedge (`古木楔`)!
        if !self.wedge_taken && !self.wedge_locked {
            let (wx, wz) = ROOT_HOLLOW_POS;
            draw_prop_aura(
                V::new(wx, terrain(wx, wz) + 0.16, wz),
                0.78,
                Color::new(255, 224, 128, 175),
                Color::new(255, 196, 86, 115),
                t,
                1.75,
            );
        }
        // 2. Luminous moon-aqua aura + rising starlight pillar on Pierced Resonant River Stone (`穿孔回音石`)!
        if !self.resonant_stone_taken && !self.resonance_unlocked {
            let (cx, cz) = SW_COVE_CENTER;
            draw_prop_aura(
                V::new(cx, terrain(cx, cz) + 0.17, cz),
                0.82,
                Color::new(178, 248, 245, 175),
                Color::new(124, 225, 242, 115),
                t + 1.3,
                1.85,
            );
        }
        // 3. Matching target-socket resonance halos when Hero carries the corresponding prop!
        if self.carried == CarriedProp::HardwoodWedge && !self.wedge_locked {
            draw_prop_aura(
                V::new(SEESAW_PIVOT.0, WATER_LEVEL + 0.14, SEESAW_PIVOT.1),
                0.85,
                Color::new(255, 226, 134, 155),
                Color::new(255, 192, 82, 95),
                t * 1.15,
                1.15,
            );
        }
        if self.carried == CarriedProp::ResonantStone && !self.resonance_unlocked {
            let (px, pz) = RESONANCE_PILLAR_POS;
            draw_prop_aura(
                V::new(px, terrain(px, pz) + 0.20, pz),
                0.90,
                Color::new(176, 248, 246, 165),
                Color::new(118, 222, 240, 105),
                t * 1.15,
                1.35,
            );
        }
        // 4. Subtle silver-pearl aura rings on the 3 missable Hidden-A River-Etched Pebbles!
        for i in 0..3 {
            if !self.pebbles_found[i] {
                let (px, pz) = PEBBLE_POS[i];
                draw_prop_aura(
                    V::new(px, terrain(px, pz).max(WATER_LEVEL + 0.04) + 0.05, pz),
                    0.46,
                    Color::new(235, 248, 242, 120),
                    Color::new(186, 232, 226, 70),
                    t + i as f32 * 2.1,
                    0.72,
                );
            }
        }
        // 5. Subtle side-branch wisps: Hidden B pebble spiral shimmer, Hidden C driftwood wisp, Hidden D wind wisps!
        if !self.wildflower_shortcut {
            let (hx, hz) = HIDDEN_SPIRAL_POS;
            draw_spirit_wisp(V::new(hx, terrain(hx, hz) + 0.34 + (t * 2.2).sin() * 0.08, hz), 0.062, Color::new(255, 238, 166, 185), t);
        }
        if !self.driftwood_nudged {
            draw_spirit_wisp(
                V::new(DRIFTWOOD_POS.0, WATER_LEVEL + 0.32 + (t * 2.0).sin() * 0.08, DRIFTWOOD_POS.1),
                0.062,
                Color::new(168, 242, 198, 185),
                t + 0.9,
            );
        }
        {
            let (wx, wz) = WIND_WHISTLE_POS;
            let wy = terrain(wx, wz);
            for k in 0..3 {
                let u = (t * 0.42 + k as f32 * 0.33).fract();
                let ang = u * TAU + k as f32 * 2.1;
                let p = V::new(wx + ang.cos() * (0.14 + 0.24 * u), wy + 0.48 + u * 1.15, wz + ang.sin() * (0.14 + 0.24 * u));
                let a = (smooth(0., 0.2, u) * (1. - smooth(0.65, 1.0, u)) * 175.) as u8;
                draw_spirit_wisp(p, 0.048, Color::new(198, 248, 255, a), t + k as f32);
            }
        }
        // 6. Soft golden firefly glow halos & orbiting motes around all 9 Main-Route Stone Lanterns!
        for (idx, lamp) in scene().lamps.iter().enumerate() {
            let ly = terrain(lamp.x, lamp.z) + 1.06;
            let pulse = 0.86 + 0.14 * (t * 2.6 + idx as f32 * 1.3).sin();
            let core = V::new(lamp.x, ly, lamp.z);
            unsafe {
                rl::DrawSphereEx(core, 0.26 * pulse, 10, 10, Color::new(255, 214, 118, 56));
                rl::DrawSphereEx(core, 0.44 * pulse, 10, 10, Color::new(255, 196, 94, 24));
            }
            for k in 0..2 {
                let ang = t * (0.95 + k as f32 * 0.35) + idx as f32 * 1.7 + k as f32 * PI;
                let r = 0.46 + 0.12 * (t * 1.6 + k as f32).sin();
                let fp = core + V::new(ang.cos() * r, 0.16 * (t * 2.1 + k as f32 * 2.0).sin(), ang.sin() * r);
                draw_spirit_wisp(fp, 0.036, Color::new(255, 238, 162, 195), t + idx as f32);
            }
        }
        // 7. Gentle progressive Main-Route Guiding Spirit Wisp (`主路引导精灵光点`) drifting along the active route!
        let route: Option<((f32, f32), (f32, f32), Color)> = if self.beat == Beat::ExploreRingAndGate {
            Some(((12.4, 9.6), (8.2, 2.8), Color::new(255, 244, 186, 215)))
        } else if self.beat == Beat::MetDewling {
            Some(((4.8, 4.4), CHAIN_STONE1_START, Color::new(255, 242, 178, 215)))
        } else if self.beat == Beat::StoneStepped && !self.wedge_locked && self.carried == CarriedProp::None {
            Some(((12.2, -0.9), ROOT_HOLLOW_POS, Color::new(255, 228, 138, 215)))
        } else if self.carried == CarriedProp::HardwoodWedge {
            Some(((11.0, -0.5), SEESAW_PIVOT, Color::new(255, 228, 138, 215)))
        } else if self.beat == Beat::SeesawCrossed {
            Some((SEEPAGE_POOL, FISSURE_POS, Color::new(172, 246, 250, 215)))
        } else if self.beat == Beat::FissureTried && !self.resonance_unlocked && self.carried == CarriedProp::None {
            Some(((-8.2, 6.4), SW_COVE_CENTER, Color::new(172, 246, 250, 215)))
        } else if self.carried == CarriedProp::ResonantStone {
            Some(((-3.2, -4.1), RESONANCE_PILLAR_POS, Color::new(172, 246, 250, 215)))
        } else if matches!(self.beat, Beat::ResonanceOpened | Beat::CliffOverlookReached) {
            Some((CLIFF_OVERLOOK, (-8.6, -13.4), Color::new(176, 248, 255, 215)))
        } else {
            None
        };
        if let Some((a, b, col)) = route {
            for k in 0..2 {
                let u = (t * 0.16 + k as f32 * 0.5).fract();
                let (wx, wz) = lerp2(a, b, smooth(0., 1., u));
                let sway = (t * 2.2 + k as f32 * 2.5).sin() * 0.22;
                let wy = terrain(wx, wz).max(WATER_LEVEL + 0.15) + 0.72 + (t * 3.1 + k as f32).sin() * 0.12;
                let fade = smooth(0.0, 0.15, u) * (1.0 - smooth(0.82, 1.0, u));
                let c = Color::new(col.r, col.g, col.b, (col.a as f32 * fade) as u8);
                draw_spirit_wisp(V::new(wx + sway, wy, wz - sway * 0.6), 0.068, c, t + k as f32 * 1.4);
            }
        }
    }
}

fn lerp2(a: (f32, f32), b: (f32, f32), u: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
}

fn seg_project(x: f32, z: f32, a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dz * dz).max(0.0001);
    let u = ((x - a.0) * dx + (z - a.1) * dz) / len2;
    let cx = a.0 + dx * u.clamp(0., 1.);
    let cz = a.1 + dz * u.clamp(0., 1.);
    (u, (x - cx).hypot(z - cz))
}

fn draw_natural_boulder(center: V, yaw: f32, rx: f32, hy: f32, rz: f32, top_c: Color, side_c: Color) {
    let sides = 7usize;
    let (s, c) = yaw.sin_cos();
    let ring = |y: f32, scale: f32, twist: f32| -> [V; 7] {
        std::array::from_fn(|i| {
            let a = i as f32 * TAU / sides as f32 + twist;
            let wob = 0.88 + 0.14 * (i as f32 * 2.1 + twist * 3.0).sin();
            let u = a.cos() * rx * scale * wob;
            let v = a.sin() * rz * scale * wob;
            center + V::new(u * c - v * s, y, u * s + v * c)
        })
    };
    let bot = ring(-hy, 1.08, 0.05);
    let mid = ring(hy * 0.25, 1.0, 0.20);
    let top = ring(hy, 0.76, 0.32);
    let apex = center + V::new(0., hy * 1.12, 0.);
    let q = |a: V, b: V, d: V, e: V, col: Color| unsafe {
        rl::DrawTriangle3D(a, b, d, col);
        rl::DrawTriangle3D(a, d, e, col);
    };
    for i in 0..sides {
        let j = (i + 1) % sides;
        let shade = 0.74 + 0.26 * (i as f32 * 0.95).cos();
        q(bot[i], bot[j], mid[j], mid[i], tint(side_c, shade * 0.85));
        q(mid[i], mid[j], top[j], top[i], tint(side_c, shade * 1.04));
        unsafe {
            rl::DrawTriangle3D(apex, top[i], top[j], tint(top_c, 0.95 + 0.08 * (i % 2) as f32));
        }
    }
}

fn draw_rolling_stone(start: (f32, f32), end: (f32, f32), slide: f32, rx: f32) {
    let u = smooth(0., 1., slide);
    let (x, z) = lerp2(start, end, u);
    let y = terrain(x, z).max(WATER_LEVEL - 0.04) + 0.15 + (u * PI).sin() * 0.09;
    let yaw = 0.56 + u * 0.32;
    draw_natural_boulder(V::new(x, y, z), yaw, rx, 0.14, rx * 0.76, rgb(0xb8baa9), rgb(0x7c8682));
    if slide < 0.05 {
        unsafe {
            rl::DrawSphereEx(V::new(start.0 - 0.32, y - 0.09, start.1 - 0.16), 0.09, 7, 7, rgb(0x9ca198));
        }
    }
}

/// Single watertight 8-sided mossy fallen log (ZERO coaxial overlapping cylinders = ZERO Z-fighting!).
fn draw_mossy_log(a: V, b: V, ra: f32, rb: f32, bark: Color, moss: Color) {
    let dir = (b - a).normalize();
    let up = V::new(0., 1., 0.);
    let side = dir.cross(up).normalize();
    let n_up = side.cross(dir).normalize();
    let sides = 8usize;
    let ring = |c: V, r: f32| -> [V; 8] {
        std::array::from_fn(|k| {
            let ang = k as f32 * TAU / sides as f32;
            c + side * (ang.cos() * r) + n_up * (ang.sin() * r)
        })
    };
    let ra_pts = ring(a, ra);
    let rb_pts = ring(b, rb);
    let sun_dir = V::new(-0.55, 0.82, -0.21);
    for k in 0..sides {
        let k1 = (k + 1) % sides;
        let ang_mid = (k as f32 + 0.5) * TAU / sides as f32;
        let nrm = (ra_pts[k1] - ra_pts[k]).cross(rb_pts[k] - ra_pts[k]).normalize();
        let sun = nrm.dot(sun_dir).abs();
        let top_moss = ang_mid.sin().clamp(0., 1.);
        let col = tint(bark.lerp(moss, top_moss * 0.72), 0.72 + 0.32 * sun);
        unsafe {
            rl::DrawTriangle3D(ra_pts[k], ra_pts[k1], rb_pts[k1], col);
            rl::DrawTriangle3D(ra_pts[k], rb_pts[k1], rb_pts[k], col);
            // Solid end-caps (inner pale heartwood)
            rl::DrawTriangle3D(a, ra_pts[k1], ra_pts[k], rgb(0x9b7956));
            rl::DrawTriangle3D(b, rb_pts[k], rb_pts[k1], rgb(0x8e6e4d));
        }
    }
}

/// Soft Breath-of-the-Wild glowing spirit wisp (crisp bright core + translucent outer halo).
fn draw_spirit_wisp(pos: V, r: f32, col: Color, t: f32) {
    if col.a < 4 {
        return;
    }
    let pulse = 0.90 + 0.14 * (t * 4.5).sin();
    let core_c = Color::new(255, 255, 245, col.a);
    let halo_c = Color::new(col.r, col.g, col.b, (col.a as f32 * 0.36) as u8);
    unsafe {
        rl::DrawSphereEx(pos, r * pulse, 8, 8, core_c);
        rl::DrawSphereEx(pos, r * 2.25 * pulse, 8, 8, halo_c);
    }
}

/// Luminous ground aura rings + vertical translucent sunbeam pillar + orbiting fireflies
/// making collectible props & target sockets unmistakable on the map!
fn draw_prop_aura(base: V, radius: f32, core: Color, rim: Color, t: f32, beam_h: f32) {
    const SEGS: usize = 24;
    let pulse = 0.92 + 0.10 * (t * 2.6).sin();
    // 1. Soft breathing concentric luminous ground ring + subtle warm center glow disc
    let r_in = radius * 0.56 * pulse;
    let r_out = radius * 0.96 * pulse;
    let ring_col = Color::new(core.r, core.g, core.b, (core.a as f32 * 0.62) as u8);
    let disc_col = Color::new(rim.r, rim.g, rim.b, (rim.a as f32 * 0.34) as u8);
    let ring_y = base.y + 0.04;
    let center = V::new(base.x, ring_y, base.z);
    for i in 0..SEGS {
        let a0 = i as f32 * TAU / SEGS as f32;
        let a1 = (i + 1) as f32 * TAU / SEGS as f32;
        let p_in0 = V::new(base.x + a0.cos() * r_in, ring_y + 0.01, base.z + a0.sin() * r_in);
        let p_in1 = V::new(base.x + a1.cos() * r_in, ring_y + 0.01, base.z + a1.sin() * r_in);
        let p_out0 = V::new(base.x + a0.cos() * r_out, ring_y + 0.01, base.z + a0.sin() * r_out);
        let p_out1 = V::new(base.x + a1.cos() * r_out, ring_y + 0.01, base.z + a1.sin() * r_out);
        unsafe {
            rl::DrawTriangle3D(center, p_in0, p_in1, disc_col);
            rl::DrawTriangle3D(p_in0, p_out0, p_out1, ring_col);
            rl::DrawTriangle3D(p_in0, p_out1, p_in1, ring_col);
        }
    }
    // 2. Soft translucent rising vertical light veil / sunbeam (2 nested gently-tapered cylinders)
    let beam_col_in = Color::new(core.r, core.g, core.b, (core.a as f32 * 0.24 * pulse) as u8);
    let beam_col_out = Color::new(rim.r, rim.g, rim.b, (rim.a as f32 * 0.14 * pulse) as u8);
    let top_in = V::new(base.x, base.y + beam_h, base.z);
    let top_out = V::new(base.x, base.y + beam_h * 0.72, base.z);
    unsafe {
        rl::DrawCylinderEx(base, top_in, radius * 0.34, radius * 0.12, 12, beam_col_in);
        rl::DrawCylinderEx(base, top_out, radius * 0.62, radius * 0.24, 12, beam_col_out);
    }
    // 3. 4 rising golden/aqua firefly sparkles spiraling gently upward around the item!
    for k in 0..4 {
        let u = (t * 0.38 + k as f32 * 0.25).fract();
        let ang = u * TAU * 1.3 + k as f32 * (TAU * 0.25);
        let r = radius * (0.58 - 0.18 * u);
        let pos = V::new(base.x + ang.cos() * r, base.y + 0.18 + u * beam_h * 0.85, base.z + ang.sin() * r);
        let fade = smooth(0.0, 0.18, u) * (1.0 - smooth(0.70, 1.0, u));
        let c = Color::new(core.r, core.g, core.b, (235. * fade) as u8);
        draw_spirit_wisp(pos, 0.044, c, t + k as f32 * 1.1);
    }
}

/// Carried Prop #1: Carved ancient Hardwood Wedge (`古木楔`) — beveled golden-oak timber + mossy heel.
fn draw_hardwood_wedge(center: V, yaw: f32, scale: f32) {
    let (s, c) = yaw.sin_cos();
    let p = |u: f32, y: f32, v: f32| center + V::new((u * c - v * s) * scale, y * scale, (u * s + v * c) * scale);
    let wood_hi = rgb(0xd49d5e);
    let wood_top = rgb(0xb88148);
    let wood_side = rgb(0x7c5432);
    let moss = rgb(0x74a64c);
    let q = |a: V, b: V, d: V, e: V, col: Color| unsafe {
        rl::DrawTriangle3D(a, b, d, col);
        rl::DrawTriangle3D(a, d, e, col);
    };
    let a0 = p(-0.26, -0.06, -0.14);
    let a1 = p(-0.26, -0.06, 0.14);
    let a2 = p(-0.24, 0.16, 0.12);
    let a3 = p(-0.24, 0.16, -0.12);
    let mid_t0 = p(0.02, 0.09, -0.11);
    let mid_t1 = p(0.02, 0.09, 0.11);
    let tip0 = p(0.28, -0.05, -0.11);
    let tip1 = p(0.28, -0.05, 0.11);
    // Warm sunlit beveled carved oak top + bright ridge highlight
    q(a3, a2, mid_t1, mid_t0, wood_hi);
    q(mid_t0, mid_t1, tip1, tip0, wood_top);
    q(a0, a1, a2, a3, moss);
    q(a0, tip0, tip1, a1, tint(wood_side, 0.72));
    // Side bevel cheeks
    q(a0, a3, mid_t0, p(0.02, -0.06, -0.13), wood_side);
    q(a1, p(0.02, -0.06, 0.13), mid_t1, a2, tint(wood_side, 0.92));
    unsafe {
        rl::DrawTriangle3D(p(0.02, -0.06, -0.13), mid_t0, tip0, tint(wood_side, 0.85));
        rl::DrawTriangle3D(p(0.02, -0.06, 0.13), tip1, mid_t1, tint(wood_side, 0.96));
    }
}

/// Carried Prop #2: Pierced Resonant River Stone (`穿孔回音石`) — single watertight torus mesh (ZERO Z-fighting!).
fn draw_resonant_stone(center: V, yaw: f32) {
    let segs = 12usize;
    let tube = 6usize;
    let r_maj = 0.22;
    let r_min = 0.088;
    let (sy, cy) = yaw.sin_cos();
    let sun_dir = V::new(-0.55, 0.82, -0.21);
    let stone_a = rgb(0xa2aca4);
    let stone_b = rgb(0x6e7a7d);
    let vert = |i: usize, j: usize| -> V {
        let a = (i % segs) as f32 * TAU / segs as f32;
        let b = (j % tube) as f32 * TAU / tube as f32;
        let rad = r_maj + b.cos() * r_min;
        let ux = a.cos() * rad;
        let uz = a.sin() * rad;
        let uy = b.sin() * r_min;
        center + V::new(ux * cy - uz * sy, uy, ux * sy + uz * cy)
    };
    for i in 0..segs {
        for j in 0..tube {
            let p00 = vert(i, j);
            let p10 = vert(i + 1, j);
            let p11 = vert(i + 1, j + 1);
            let p01 = vert(i, j + 1);
            let nrm = (p10 - p00).cross(p01 - p00).normalize();
            let sun = nrm.dot(sun_dir).clamp(-0.3, 1.0);
            let base = if (i + j) % 3 == 0 { stone_b.lerp(stone_a, 0.55) } else { stone_a };
            let col = tint(base, 0.78 + 0.28 * sun);
            unsafe {
                rl::DrawTriangle3D(p00, p10, p11, col);
                rl::DrawTriangle3D(p00, p11, p01, col);
            }
        }
    }
}

fn draw_carried_prop(carried: CarriedProp, hero: &Hero) {
    if carried == CarriedProp::None {
        return;
    }
    // Snugly balanced right atop Origin Black's head (no awkward perspective floating gap!).
    let y_head = hero.floor() + hero.height + SCALE * (1.36 + hero.lift * 0.50);
    let pos = V::new(hero.x, y_head, hero.z);
    let yaw = hero.gaze[0] * 0.55;
    match carried {
        CarriedProp::HardwoodWedge => draw_hardwood_wedge(pos + V::new(0., 0.04, 0.), yaw + 0.48, 0.95),
        CarriedProp::ResonantStone => draw_resonant_stone(pos + V::new(0., 0.07, 0.), yaw),
        CarriedProp::None => {}
    }
}

fn draw_deadfall_shortcut(anim: f32) {
    let u = smooth(0., 1., anim);
    let a = V::new(DEADFALL_A.0, terrain(DEADFALL_A.0, DEADFALL_A.1) + 0.36, DEADFALL_A.1);
    let rest_b = V::new(DEADFALL_B.0, terrain(DEADFALL_B.0, DEADFALL_B.1) + 0.22, DEADFALL_B.1);
    let perched_b = a + V::new(-1.75, 1.15, 1.25);
    let b = perched_b.lerp(rest_b, u);
    draw_mossy_log(a, b, 0.27, 0.21, rgb(0x6b4b32), rgb(0x6e984a));
}

fn draw_oblique_seesaw(angle: f32, wedge_locked: bool, cleared: &[bool; 2], fall: &[f32; 2]) {
    let pivot_y = WATER_LEVEL + 0.16;
    let pivot = V::new(SEESAW_PIVOT.0, pivot_y, SEESAW_PIVOT.1);
    unsafe {
        rl::DrawSphereEx(pivot - V::new(0., 0.08, 0.), 0.28, 8, 8, rgb(0x7f888b));
    }
    if wedge_locked {
        draw_hardwood_wedge(pivot + V::new(0.22, 0.02, 0.18), -0.78, 1.0);
    }
    let ax = SEESAW_FAR.0 - SEESAW_NEAR.0;
    let az = SEESAW_FAR.1 - SEESAW_NEAR.1;
    let alen = ax.hypot(az);
    let dir = V::new(ax / alen, 0., az / alen);
    let half = alen * 0.54;
    let end_a = pivot - dir * half + V::new(0., angle * half + 0.10, 0.);
    let end_b = pivot + dir * half + V::new(0., -angle * half + 0.10, 0.);
    draw_mossy_log(end_a, end_b, 0.175, 0.165, rgb(0x735237), rgb(0x6b9549));
    let offsets = [0.68_f32, 0.86];
    let side = V::new(-dir.z, 0., dir.x);
    for k in 0..2 {
        let drop = smooth(0., 1., fall[k]);
        let along = offsets[k] * half;
        let base = pivot + dir * along + side * (if k == 0 { 0.09 } else { -0.10 });
        let y_on_log = pivot_y - angle * along + 0.27;
        let pos = V::new(
            base.x + side.x * drop * (if k == 0 { 0.72 } else { -0.72 }),
            y_on_log + (WATER_LEVEL - 0.16 - y_on_log) * (drop * drop),
            base.z + side.z * drop * (if k == 0 { 0.72 } else { -0.72 }),
        );
        if drop < 0.99 || !cleared[k] {
            unsafe {
                rl::DrawSphereEx(pos, 0.15, 8, 8, rgb(0x959c97));
            }
        }
    }
}

fn draw_narrow_fissure(t: f32) {
    let base_y = terrain(FISSURE_POS.0, FISSURE_POS.1).max(WATER_LEVEL);
    let c = V::new(FISSURE_POS.0, base_y + 0.28, FISSURE_POS.1);
    draw_natural_boulder(c + V::new(-0.38, 0., 0.18), 0.52, 0.30, 0.36, 0.28, rgb(0x798f69), rgb(0x5d6b68));
    draw_natural_boulder(c + V::new(0.32, 0.03, -0.20), 0.44, 0.29, 0.38, 0.26, rgb(0x889977), rgb(0x63726e));
    for k in 0..3 {
        let f = (t * 2.2 + k as f32 * 0.33).fract();
        let p = c + V::new((k as f32 - 1.) * 0.05, 0.26 - f * 0.52, (k as f32 - 1.) * 0.035);
        unsafe {
            rl::DrawSphereEx(p, 0.03 * (1. - 0.4 * f), 6, 6, rgb(0xaef7ff));
        }
    }
}

fn draw_cliff_blockage(open_anim: f32) {
    let u = smooth(0., 1., open_anim);
    if u > 0.98 {
        return;
    }
    let y0 = terrain(CLIFF_BLOCKAGE_POS.0, CLIFF_BLOCKAGE_POS.1);
    for &(ox, oz, rx, hy) in &[(-0.42_f32, 0.12_f32, 0.48_f32, 0.52_f32), (0.38, -0.15, 0.45, 0.46), (0.0, 0.04, 0.36, 0.62)] {
        let pos = V::new(
            CLIFF_BLOCKAGE_POS.0 + ox - u * 1.9,
            y0 + hy * 0.72 - u * u * 1.65,
            CLIFF_BLOCKAGE_POS.1 + oz + u * 0.8,
        );
        draw_natural_boulder(pos, 0.4 + u * 1.1, rx * (1. - 0.2 * u), hy * (1. - 0.2 * u), rx * 0.85, rgb(0x88938b), rgb(0x5f6b6c));
    }
}

fn draw_resonance_ring(center: V, u: f32) {
    let r = 0.4 + u * 3.8;
    let alpha = ((1.0 - u) * 195.0) as u8;
    let col = Color::new(225, 246, 240, alpha);
    let segs = 24usize;
    for i in 0..segs {
        let a0 = i as f32 * TAU / segs as f32;
        let a1 = (i + 1) as f32 * TAU / segs as f32;
        let p0 = center + V::new(a0.cos() * r, 0., a0.sin() * r);
        let p1 = center + V::new(a1.cos() * r, 0., a1.sin() * r);
        unsafe {
            rl::DrawCylinderEx(p0, p1, 0.035, 0.035, 5, col);
        }
    }
}

fn draw_dam_plug(burst: f32) {
    let b = smooth(0., 1., burst);
    if b > 0.98 {
        return;
    }
    let base = V::new(DAM_PLUG_POS.0, UPPER_WATER_LEVEL + 0.04, DAM_PLUG_POS.1);
    for (idx, (ox, oz, r)) in [(-0.26_f32, 0.16_f32, 0.36_f32), (0.24, -0.18, 0.31)].iter().enumerate() {
        let pos = base + V::new(ox - b * 1.35, -b * b * 1.15, oz + b * 0.85);
        let s = 1. - 0.32 * b;
        draw_natural_boulder(pos, 0.4 + idx as f32 * 0.9, r * s, r * 0.78 * s, r * 0.92 * s, rgb(0x889f76), rgb(0x6e7b7b));
    }
}

fn draw_pebbles_and_alcove(found: &[bool; 3], alcove_open: f32, t: f32) {
    // Uncollected river-etched pebbles gleaming subtly in the 3 quiet corners of the valley.
    for i in 0..3 {
        if !found[i] {
            let (px, pz) = PEBBLE_POS[i];
            let py = terrain(px, pz).max(WATER_LEVEL + 0.02) + 0.11 + (t * 2.5 + i as f32).sin() * 0.015;
            draw_natural_boulder(V::new(px, py, pz), 0.7 + i as f32, 0.16, 0.075, 0.13, rgb(0xd7e3d8), rgb(0x889994));
        }
    }
    // Ancient Relief Alcove capstone rolling aside when all 3 pebbles inlay!
    let (ax, az) = RELIEF_ALCOVE_POS;
    let ay = terrain(ax, az);
    let u = smooth(0., 1., alcove_open);
    // Inlaid pebble sockets at alcove threshold.
    for i in 0..3 {
        let sx = ax + (i as f32 - 1.0) * 0.38;
        let sz = az + 0.42;
        let col = if found[i] { rgb(0xd8efe6) } else { rgb(0x4b5659) };
        unsafe {
            rl::DrawSphereEx(V::new(sx, ay + 0.06, sz), 0.075, 7, 7, col);
        }
    }
    // Sliding mossy capstone door.
    if u < 0.99 {
        draw_natural_boulder(
            V::new(ax + u * 1.35, ay + 0.48, az + 0.06),
            0.22 + u * 0.5,
            0.66,
            0.52,
            0.28,
            rgb(0x7c9762),
            rgb(0x687474),
        );
    }
    // Ancient 4-element spiral carvings inside the revealed alcove wall!
    if u > 0.15 {
        let cols = [rgb(0x7cd8e6), rgb(0xd4eadf), rgb(0xe6b57c), rgb(0xa89b7e)];
        for i in 0..4 {
            let ox = (i as f32 - 1.5) * 0.30;
            let p = V::new(ax + ox, ay + 0.62, az - 0.18);
            unsafe {
                rl::DrawSphereEx(p, 0.08 * u, 8, 8, cols[i]);
            }
        }
    }
}

fn draw_wildflower_slab(anim: f32) {
    let u = smooth(0., 1., anim);
    let (wx, wz) = WILDFLOWER_SLAB_POS;
    let wy = terrain(wx, wz);
    let pos = V::new(wx, wy + 0.12 + 0.18 * u, wz);
    draw_natural_boulder(pos, 0.45 + u * 0.38, 0.72, 0.16, 0.58, rgb(0x88a463), rgb(0x6b7774));
    // Subtle sunlit wildflowers resting on the concealed slab.
    for &(ox, oz) in &[(-0.22_f32, 0.14_f32), (0.18, -0.16), (0.04, 0.24)] {
        unsafe {
            rl::DrawSphereEx(pos + V::new(ox, 0.19, oz), 0.055, 6, 6, rgb(0xfff1a4));
        }
    }
}

fn draw_moss_shell_critter(x: f32, z: f32, shy: f32, bridged: bool, nudged: bool, t: f32) {
    let y = WATER_LEVEL + 0.05;
    let center = V::new(x, y, z);
    // Wide flat mossy rock-shell dome (becomes dry bridge when coaxed!).
    let shell_r = if bridged { 1.15 } else { 0.62 };
    draw_natural_boulder(center + V::new(0., 0.10, 0.), 0.52, shell_r, 0.16, shell_r * 0.85, rgb(0x6a9a52), rgb(0x64726e));
    // Shy little pale head & stubby feet peeking out when calm!
    let peek = (1.0 - shy).clamp(0.0, 1.0);
    if peek > 0.15 {
        let head = center + V::new(shell_r * 0.78 * peek, 0.12 + (t * 3.0).sin() * 0.015, 0.18 * peek);
        unsafe {
            rl::DrawSphereEx(head, 0.13 * peek, 8, 8, rgb(0x88b074));
            rl::DrawSphereEx(head + V::new(0.08, 0.04, 0.05), 0.028 * peek, 6, 6, rgb(0x1b2622));
            rl::DrawSphereEx(head + V::new(0.08, 0.04, -0.05), 0.028 * peek, 6, 6, rgb(0x1b2622));
        }
    }
    // Floating driftwood branch cue before nudged.
    if !nudged {
        let a = V::new(DRIFTWOOD_POS.0 - 0.42, WATER_LEVEL + 0.04, DRIFTWOOD_POS.1 - 0.18);
        let b = V::new(DRIFTWOOD_POS.0 + 0.42, WATER_LEVEL + 0.04, DRIFTWOOD_POS.1 + 0.22);
        unsafe {
            rl::DrawCylinderEx(a, b, 0.07, 0.06, 7, rgb(0x7c5a3e));
        }
    }
}

fn draw_dewling(x: f32, y: f32, z: f32, yaw: f32, leaf_perk: f32, t: f32) {
    let center = V::new(x, y + 0.28, z);
    let cam_facing = (13.5_f32).atan2(4.4);
    let diff = (cam_facing - yaw + PI).rem_euclid(TAU) - PI;
    let face_yaw = yaw + diff * 0.42;
    let (s, c) = face_yaw.sin_cos();
    let fwd = V::new(c, 0., s);
    let right = V::new(-s, 0., c);

    let body_col = rgb(0x63a64c).lerp(rgb(0x6ec254), leaf_perk);
    let belly_col = rgb(0xb8e094);
    let foot_col = rgb(0x4a7d3c);
    let leaf_col = rgb(0x90a85c).lerp(rgb(0x46c83e), leaf_perk);

    unsafe {
        rl::DrawCylinder(V::new(x, y + 0.024, z), 0.24, 0.24, 0.01, 12, Color::new(28, 54, 48, 88));
        let stride = (t * 9.0).sin() * 0.035;
        rl::DrawSphereEx(center + right * 0.10 + fwd * stride - V::new(0., 0.19, 0.), 0.078, 7, 7, foot_col);
        rl::DrawSphereEx(center - right * 0.10 - fwd * stride - V::new(0., 0.19, 0.), 0.078, 7, 7, foot_col);
        rl::DrawSphereEx(center, 0.25, 12, 12, body_col);
        rl::DrawSphereEx(center + fwd * 0.07 - V::new(0., 0.02, 0.), 0.20, 10, 10, belly_col);

        let blink: f32 = if (t % 3.4) > 3.28 { 0.25 } else { 1.0 };
        for side in [-0.082_f32, 0.082] {
            let eye = center + fwd * 0.228 + right * side + V::new(0., 0.045, 0.);
            rl::DrawSphereEx(eye - fwd * 0.015, 0.052 * blink.max(0.45), 8, 8, rgb(0x1b2622));
            rl::DrawSphereEx(eye, 0.038 * blink.max(0.4), 8, 8, rgb(0xfffef4));
        }

        let stem_base = center + V::new(0., 0.22, 0.);
        let droop = (1.0 - leaf_perk) * 0.28;
        let sway = (t * 4.2).sin() * (0.025 + 0.04 * leaf_perk);
        let stem_tip = stem_base + V::new(0., 0.16 + 0.13 * leaf_perk, 0.) + right * (droop * 0.48 + sway);
        rl::DrawCylinderEx(stem_base, stem_tip, 0.026, 0.016, 6, foot_col);
        let leaf_dir = (V::new(0., 0.15 + 0.24 * leaf_perk, 0.) + right * (droop + 0.09 + sway)).normalize();
        let leaf_side = fwd * 0.115;
        let tip = stem_tip + leaf_dir * (0.23 + 0.08 * leaf_perk);
        let mid = stem_tip + leaf_dir * 0.12;
        let l = mid + leaf_side;
        let r = mid - leaf_side;
        // Single clean leaf surface (backface culling is disabled in 3D pass -> ZERO coplanar Z-fighting!).
        rl::DrawTriangle3D(stem_tip, l, tip, leaf_col);
        rl::DrawTriangle3D(stem_tip, tip, r, tint(leaf_col, 0.88));
    }
}

/// Warm golden dust mote drifting from Hidden Pebble Spiral to guide curious players to Wildflower Slab!
fn draw_hidden_mote(t: f32) {
    let u = smooth(0., 6.0, t);
    let ang = t * 2.8;
    let radius = 0.58 * smooth(4.5, 6.2, t) * (1. - smooth(7.4, 8.5, t));
    let (x, z) = lerp2(HIDDEN_SPIRAL_POS, WILDFLOWER_SLAB_POS, u);
    let px = x + ang.cos() * radius;
    let pz = z + ang.sin() * radius;
    let py = terrain(px, pz) + 0.55 + (t * 3.5).sin() * 0.14;
    let alpha = ((1. - smooth(7.2, 8.5, t)) * 225.) as u8;
    unsafe {
        rl::DrawSphereEx(V::new(px, py, pz), 0.072, 8, 8, Color::new(255, 240, 168, alpha));
        rl::DrawSphereEx(V::new(px, py, pz), 0.135, 8, 8, Color::new(255, 245, 200, alpha / 3));
    }
}
