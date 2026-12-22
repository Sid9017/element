//! Chapter 1 ("原石静环 · 初醒"): 160m × 110m winding single-spine adventure & 34-encounter state machine.
//! - Pure Origin Black from start to finish (Water form awakens in Chapter 2 after clearing Ch.1).
//! - 8 active-touch Stone Lanterns: slow critically-damped close-up ignition cutscene, atomic checkpoint save,
//!   and zero-text ink-vein fast travel between any lit lanterns.
//! - Player-originating dynamic wayfinding wisps (never spawned off-screen!).
use super::{
    encounters::{
        lerp2, CarriedProp, Encounters, BEETLE_START, BRAMBLE_GATE_POS, BRAMBLE_PODS, BRITTLE_POD_POS, CHAIN1_START,
        CHIME_POS, CRAB_HOME, CRACKED_SLAB_POS, DEW_START_POS, DUAL_PAD_DEW, DUAL_PAD_HERO, FISSURE_POS,
        FLAT_STONE_PICK, FLAT_STONE_SLOT, LEECH_POS, PEBBLE_POS, PENDULUM_POS, PUFFSHROOM_POS, RAM_HOME,
        RIDGE_STONE_START, SEESAW_FAR, SEESAW_NEAR, SEESAW_PIVOT, SPORE_PUFF_POS, VINE_POS, WEIGHT_STONE_START,
    },
    garden::{rgb, tint},
    input::ActionInput,
    physics::Environment,
    save::Save,
    scene::{
        scene, smooth, terrain, LANTERN_COUNT, LANTERN_POS, RELIEF_ALCOVE_POS, RESONANCE_PILLAR_POS, RING_CENTER,
        ROOT_HOLLOW_POS, SW_COVE_CENTER, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, WIND_WHISTLE_POS,
        Z4_WATER_LEVEL,
    },
    sim::{Hero, SCALE},
    sound::Sfx,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutsceneKind {
    Wake,
    IgniteLantern(usize),
    FissureBlocked,
    ResonanceOpen,
    BossCleared,
    ReliefUnveiled,
    FinaleOverlook,
}

#[derive(Clone, Copy, Debug)]
pub struct Cutscene {
    pub kind: CutsceneKind,
    pub age: f32,
    pub duration: f32,
    pub focus: [f32; 3],
    pub zoom: f32,
    pub golden_shift: [f32; 2],
    pub chime_played: bool,
}

pub struct CameraDirective {
    pub target: [f32; 3],
    pub zoom: f32,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKey {
    A,
    #[allow(dead_code)]
    B,
}

#[derive(Clone, Copy, Debug)]
pub struct InteractivePrompt {
    pub key: PromptKey,
    pub world_pos: [f32; 3],
    pub alpha: f32,
}

/// Smoothly damped 0..1 visibility weights for all interactive VFX (eliminates sudden popping).
#[derive(Clone, Copy, Debug)]
pub struct VfxFades {
    pub lantern_near: [f32; LANTERN_COUNT],
    pub lantern_beacon: [f32; LANTERN_COUNT],
    pub socket_flat: f32,
    pub socket_wedge: f32,
    pub socket_resonant: f32,
    pub pebble: [f32; 3],
    pub pick_flat: f32,
    pub pick_wedge: f32,
    pub pick_resonant: f32,
    pub wayfinding: f32,
}

impl Default for VfxFades {
    fn default() -> Self {
        let mut beacon = [0.0; LANTERN_COUNT];
        beacon[0] = 1.0;
        Self {
            lantern_near: [0.0; LANTERN_COUNT],
            lantern_beacon: beacon,
            socket_flat: 0.0,
            socket_wedge: 0.0,
            socket_resonant: 0.0,
            pebble: [0.55; 3],
            pick_flat: 0.55,
            pick_wedge: 0.55,
            pick_resonant: 0.55,
            wayfinding: 0.0,
        }
    }
}

pub struct Story {
    pub encounters: Encounters,
    pub cutscene: Option<Cutscene>,
    pub opening_done: bool,
    pub chapter_cleared: bool,

    // 8 A-Button Stone Lanterns (press A to ignite/checkpoint save, press A again to open fast travel!)
    pub lanterns_lit: [bool; LANTERN_COUNT],
    pub lantern_glow: [f32; LANTERN_COUNT],
    pub last_lantern: Option<usize>,
    pub near_lit_lantern: Option<usize>,
    pub near_unlit_lantern: Option<usize>,
    pending_lantern_save: bool,
    pub fast_travel_open: bool,
    pub fast_travel_cursor: usize,
    nav_cd: f32,

    // Wayfinding idle pulse (auto-boosts when player pauses 4s or presses call key)
    pub idle_time: f32,
    pub guide_pulse: f32,

    // Critically-damped cinematic camera rig
    cam_target: [f32; 3],
    cam_vel: [f32; 3],
    cam_zoom: f32,
    cam_zoom_vel: f32,
    lead: [f32; 2],
    lead_vel: [f32; 2],
    post_cs_relax: f32,

    // Dewling companion live state
    pub dew_x: f32,
    pub dew_z: f32,
    pub dew_y: f32,
    pub dew_hop: f32,
    pub dew_leaf_perk: f32,
    pub dew_yaw: f32,
    dew_timer: f32,

    pub ambient_level: f32,
    pub prompt: InteractivePrompt,
    pub vfx_fades: VfxFades,
    save_cd: f32,
}

impl Story {
    pub fn new() -> Self {
        let ring_y = terrain(RING_CENTER.0, RING_CENTER.1);
        let init_focus = [RING_CENTER.0 + 0.35, ring_y + 0.16, RING_CENTER.1 - 0.22];
        let mut s = Self {
            encounters: Encounters::new(),
            cutscene: None,
            opening_done: false,
            chapter_cleared: false,
            lanterns_lit: [false; LANTERN_COUNT],
            lantern_glow: [0.0; LANTERN_COUNT],
            last_lantern: None,
            near_lit_lantern: None,
            near_unlit_lantern: None,
            pending_lantern_save: false,
            fast_travel_open: false,
            fast_travel_cursor: 0,
            nav_cd: 0.0,
            idle_time: 0.0,
            guide_pulse: 0.0,
            cam_target: init_focus,
            cam_vel: [0.; 3],
            cam_zoom: 0.94,
            cam_zoom_vel: 0.,
            lead: [-0.48, -0.34],
            lead_vel: [0.; 2],
            post_cs_relax: 0.,
            dew_x: DEW_START_POS.0,
            dew_z: DEW_START_POS.1,
            dew_y: terrain(DEW_START_POS.0, DEW_START_POS.1),
            dew_hop: 0.,
            dew_leaf_perk: 0.,
            dew_yaw: -1.8,
            dew_timer: 0.,
            ambient_level: 0.,
            prompt: InteractivePrompt {
                key: PromptKey::A,
                world_pos: [RING_CENTER.0, ring_y + 1.4, RING_CENTER.1],
                alpha: 0.0,
            },
            vfx_fades: VfxFades::default(),
            save_cd: 0.,
        };
        s.cutscene = Some(Cutscene {
            kind: CutsceneKind::Wake,
            age: 0.,
            duration: 4.5,
            focus: [RING_CENTER.0, ring_y + 0.16, RING_CENTER.1],
            zoom: 0.94,
            golden_shift: [0.35, -0.22],
            chime_played: false,
        });
        s
    }

    pub fn restore_from_save(&mut self, save: &Save, hero: Option<&mut Hero>) {
        for i in 0..LANTERN_COUNT {
            if (save.ch1_lantern_mask & (1 << i)) != 0 {
                self.lanterns_lit[i] = true;
                self.lantern_glow[i] = 1.0;
            }
        }
        if save.ch1_lantern_mask != 0 {
            self.last_lantern = Some(save.ch1_last_lantern.min(LANTERN_COUNT - 1));
        }
        self.encounters.restore_pebbles(save.ch1_pebbles);
        self.chapter_cleared = save.ch1_cleared;
        self.encounters.restore_world_state(&save.world_state);

        if let Some(dew_str) = save.get_world("dew") {
            let mut it = dew_str.split_whitespace();
            if let (Some(x), Some(z)) = (
                it.next().and_then(|v| v.parse::<f32>().ok()),
                it.next().and_then(|v| v.parse::<f32>().ok()),
            ) {
                if x.is_finite() && z.is_finite() {
                    self.dew_x = x;
                    self.dew_z = z;
                    self.dew_y = scene().floor(x, z);
                }
            }
        }

        let skip_wake = save.get_world("opening_done") == Some("1")
            || save.ch1_lantern_mask != 0
            || !save.world_state.is_empty();
        if let Some(h) = hero {
            if let Some(pos_str) = save.get_world("hero_pos") {
                let mut it = pos_str.split_whitespace();
                if let (Some(hx), Some(hz)) = (
                    it.next().and_then(|v| v.parse::<f32>().ok()),
                    it.next().and_then(|v| v.parse::<f32>().ok()),
                ) {
                    if hx.is_finite() && hz.is_finite() {
                        h.teleport_to(hx, hz);
                        let mut vx = 0.0;
                        let mut vz = 0.0;
                        let r = h.radius();
                        let fy = h.floor();
                        super::wpe::depenetrate_against_solids(
                            &mut h.x, &mut h.z, &mut vx, &mut vz, fy, SCALE * 1.4, r, 0.0, true,
                        );
                        h.extra_floor = self.dynamic_floor(h.x, h.z);
                        h.camera = [h.x, h.floor(), h.z];
                    }
                }
            }
            if skip_wake {
                self.skip_opening(h);
            }
        } else if skip_wake {
            self.cutscene = None;
            self.opening_done = true;
            self.ambient_level = 0.78;
        }
    }

    pub fn write_to_save(&self, hero: &Hero, save: &mut Save) {
        save.ch1_lantern_mask = self.lantern_mask();
        if let Some(idx) = self.last_lantern {
            save.ch1_last_lantern = idx.min(LANTERN_COUNT - 1);
        }
        save.ch1_pebbles = self.encounters.pebbles_mask();
        if self.chapter_cleared {
            save.ch1_cleared = true;
            save.cleared_mask |= 1;
            save.unlocked_stage = save.unlocked_stage.max(1);
        }
        save.set_world("opening_done", if self.opening_done { "1" } else { "0" });
        save.set_world("hero_pos", format!("{:.3} {:.3}", hero.x, hero.z));
        save.set_world("dew", format!("{:.3} {:.3}", self.dew_x, self.dew_z));
        self.encounters.write_world_state(&mut save.world_state);
    }

    pub fn lantern_mask(&self) -> u8 {
        let mut m = 0u8;
        for i in 0..LANTERN_COUNT {
            if self.lanterns_lit[i] {
                m |= 1 << i;
            }
        }
        m
    }

    pub fn lit_count(&self) -> usize {
        self.lanterns_lit.iter().filter(|&&v| v).count()
    }

    pub fn skip_opening(&mut self, hero: &Hero) {
        self.cutscene = None;
        self.opening_done = true;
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
            chime_played: false,
        });
    }

    pub fn is_input_locked(&self) -> bool {
        if self.fast_travel_open {
            return true;
        }
        if let Some(cs) = self.cutscene {
            match cs.kind {
                CutsceneKind::Wake => cs.age < 1.6,
                CutsceneKind::IgniteLantern(_) => cs.age < 1.15,
                CutsceneKind::FissureBlocked => cs.age < 0.9,
                CutsceneKind::FinaleOverlook => cs.age < 2.2,
                _ => cs.age < cs.duration * 0.45,
            }
        } else {
            false
        }
    }

    pub fn dynamic_floor(&self, x: f32, z: f32) -> Option<f32> {
        self.encounters.dynamic_floor(x, z)
    }

    /// Respawn hero cleanly at the most recently ignited Stone Lantern (or Ring if none lit yet).
    pub fn respawn_at_checkpoint(&mut self, hero: &mut Hero) {
        let (x, z) = if let Some(idx) = self.last_lantern {
            let (lx, lz) = LANTERN_POS[idx];
            (lx + 1.1, lz + 0.9)
        } else {
            RING_CENTER
        };
        hero.teleport_to(x, z);
        self.cam_target = [x - 0.48, hero.floor() + 0.34, z - 0.34];
        self.cam_vel = [0.; 3];
    }

    fn ignite_lantern(&mut self, idx: usize) {
        let (lx, lz) = LANTERN_POS[idx];
        self.lanterns_lit[idx] = true;
        self.last_lantern = Some(idx);
        self.near_lit_lantern = Some(idx);
        self.near_unlit_lantern = None;
        self.opening_done = true;
        self.pending_lantern_save = true;
        let ly = terrain(lx, lz);
        if idx == LANTERN_COUNT - 1 {
            // #34 Finale Overlook Lantern #8: ignite close-up -> glide gaze toward Zone 8 Cliff Spring!
            self.chapter_cleared = true;
            self.start_cutscene(
                CutsceneKind::FinaleOverlook,
                5.2,
                [(lx + UPPER_POOL_X) * 0.5, UPPER_WATER_LEVEL, (lz + UPPER_POOL_Z) * 0.5],
                0.76,
                [0.45, -0.18],
            );
        } else {
            // 2.8s critically-damped close-up ignition cutscene centered on the stone lantern hearth!
            self.start_cutscene(
                CutsceneKind::IgniteLantern(idx),
                2.8,
                [lx, ly + 1.04, lz],
                0.88,
                [0.22, -0.14],
            );
        }
    }

    /// Handle Stone Lantern A-button ignition/fast-travel & manual wayfinding call.
    pub fn handle_ui_input(
        &mut self,
        dt: f32,
        input: ActionInput,
        hero: &mut Hero,
        play: &mut impl FnMut(Sfx),
    ) -> bool {
        self.nav_cd = (self.nav_cd - dt).max(0.0);

        if self.fast_travel_open {
            if input.fuse_pressed || input.pause_pressed {
                self.fast_travel_open = false;
                play(Sfx::SwitchClick);
                return true;
            }
            if self.nav_cd <= 0.0 && input.move_x.abs() > 0.45 {
                let dir: isize = if input.move_x > 0.0 { 1 } else { -1 };
                for step in 1..=LANTERN_COUNT {
                    let cand = (self.fast_travel_cursor as isize + dir * step as isize)
                        .rem_euclid(LANTERN_COUNT as isize) as usize;
                    if self.lanterns_lit[cand] {
                        self.fast_travel_cursor = cand;
                        self.nav_cd = 0.22;
                        play(Sfx::SwitchClick);
                        break;
                    }
                }
            }
            if input.jump_pressed && self.lanterns_lit[self.fast_travel_cursor] {
                let idx = self.fast_travel_cursor;
                let (lx, lz) = LANTERN_POS[idx];
                hero.teleport_to(lx + 1.1, lz + 0.9);
                self.last_lantern = Some(idx);
                self.fast_travel_open = false;
                self.cam_target = [hero.x - 0.48, hero.floor() + 0.34, hero.z - 0.34];
                self.cam_vel = [0.; 3];
                play(Sfx::WindWhoosh);
                play(Sfx::LearnChord);
            }
            return true;
        }

        // 1. Press A (`jump_pressed`) near an UNLIT Stone Lantern -> ignite & save checkpoint!
        if self.cutscene.is_none() && input.jump_pressed {
            let near_unlit = self.near_unlit_lantern.or_else(|| {
                LANTERN_POS.iter().enumerate().find_map(|(idx, &(lx, lz))| {
                    (!self.lanterns_lit[idx] && (hero.x - lx).hypot(hero.z - lz) < 2.25).then_some(idx)
                })
            });
            if let Some(idx) = near_unlit {
                self.ignite_lantern(idx);
                return true;
            }
        }

        // 2. Press A (or B/Y) near any LIT Stone Lantern -> open zero-text Stone Lantern Fast-Travel / Save Map!
        if self.cutscene.is_none() && (input.jump_pressed || input.fuse_pressed || input.cycle_shape_pressed) {
            let near_lit = self.near_lit_lantern.or_else(|| {
                LANTERN_POS.iter().enumerate().find_map(|(idx, &(lx, lz))| {
                    (self.lanterns_lit[idx] && (hero.x - lx).hypot(hero.z - lz) < 2.25).then_some(idx)
                })
            });
            if let Some(idx) = near_lit {
                if self.lit_count() >= 1 {
                    self.fast_travel_open = true;
                    self.fast_travel_cursor = idx;
                    play(Sfx::SwitchClick);
                    return true;
                }
            }
        }

        // Calling a wayfinding breeze pulse manually with Y (`cycle_shape_pressed`) away from a lantern!
        if input.cycle_shape_pressed && self.near_lit_lantern.is_none() && self.near_unlit_lantern.is_none() {
            self.guide_pulse = 1.0;
            play(Sfx::StandingStone);
        }
        false
    }

    /// Compute the player's true next missing objective coordinate (always drives player-origin wisps!).
    pub fn current_objective_pos(&self) -> (f32, f32) {
        let e = &self.encounters;
        if !self.lanterns_lit[0] {
            if !e.pod_fly.active {
                return BRITTLE_POD_POS;
            }
            if !e.ridge_pushed {
                return RIDGE_STONE_START;
            }
            return LANTERN_POS[0];
        }
        if !self.lanterns_lit[1] {
            if !e.weight_on_pad {
                return WEIGHT_STONE_START;
            }
            if !e.beetle_wall_broken {
                return BEETLE_START;
            }
            if e.latch_bridge_down < 0.5 {
                return SPORE_PUFF_POS;
            }
            return LANTERN_POS[1];
        }
        if !self.lanterns_lit[2] {
            if !e.flat_stone_placed {
                return if e.carried == CarriedProp::FlatStone { FLAT_STONE_SLOT } else { FLAT_STONE_PICK };
            }
            if !e.chain1_pushed {
                return CHAIN1_START;
            }
            if !e.leech_fly.active {
                return LEECH_POS;
            }
            if !e.puff_fly.active {
                return PUFFSHROOM_POS;
            }
            return LANTERN_POS[2];
        }
        if !self.lanterns_lit[3] {
            if !e.wedge_locked {
                return match e.carried {
                    CarriedProp::HardwoodWedge => SEESAW_PIVOT,
                    _ => if !e.vine_fly.active { VINE_POS } else { ROOT_HOLLOW_POS },
                };
            }
            if !e.cobbles_cleared[0] || !e.cobbles_cleared[1] {
                return SEESAW_FAR;
            }
            if !e.dew_revived {
                return SEESAW_NEAR;
            }
            return LANTERN_POS[3];
        }
        if !self.lanterns_lit[4] {
            if !e.chime_solved {
                return CHIME_POS[0];
            }
            if !e.dual_solved {
                return DUAL_PAD_HERO;
            }
            if !e.ram_fly.active {
                return RAM_HOME;
            }
            return LANTERN_POS[4];
        }
        if !self.lanterns_lit[5] {
            if !e.fissure_tried {
                return FISSURE_POS;
            }
            if !e.resonance_unlocked {
                return match e.carried {
                    CarriedProp::ResonantStone => LANTERN_POS[5],
                    _ => if e.crab_hits < 2 { CRAB_HOME } else { SW_COVE_CENTER },
                };
            }
            return LANTERN_POS[5];
        }
        if !self.lanterns_lit[6] {
            if !e.resonance_unlocked {
                return if e.carried == CarriedProp::ResonantStone { RESONANCE_PILLAR_POS } else { SW_COVE_CENTER };
            }
            if !e.boss_cleared {
                return BRAMBLE_GATE_POS;
            }
            return LANTERN_POS[6];
        }
        LANTERN_POS[7]
    }

    /// Index of the next unlit Stone Lantern along the single-spine route.
    pub fn next_unlit_lantern(&self) -> Option<usize> {
        self.lanterns_lit.iter().position(|&lit| !lit)
    }

    pub fn step(
        &mut self,
        dt: f32,
        hero: &mut Hero,
        env: &mut Environment,
        any_move: bool,
        save: Option<&mut Save>,
        play: &mut impl FnMut(Sfx),
    ) {
        if hero.paused {
            return;
        }
        // Strictly enforce Chapter 1 rule: pure Origin Black only (Water awakens in Chapter 2!).
        hero.unlocked_forms = 1;
        hero.form = super::sim::Form::Ink;

        self.dew_timer += dt;
        self.guide_pulse = (self.guide_pulse - dt * 0.45).max(0.0);
        if any_move || hero.vx.hypot(hero.vz) > 0.35 {
            self.idle_time = 0.0;
        } else if self.opening_done && self.cutscene.is_none() && !self.fast_travel_open {
            self.idle_time += dt;
            if self.idle_time > 3.8 {
                self.guide_pulse = self.guide_pulse.max(0.85);
            }
        }

        // Smooth lantern glow ramp for lit lanterns
        for i in 0..LANTERN_COUNT {
            let goal = if self.lanterns_lit[i] { 1.0 } else { 0.0 };
            self.lantern_glow[i] += (goal - self.lantern_glow[i]) * (1. - (-3.6 * dt).exp());
        }

        // Valley wakes from stillness once opening completes or Lantern #1 ignites
        // Periodic full-screen wind gusts stay disabled (gentle ambient wind only).
        env.set_breeze_enabled(false);
        env.water_flow = 0.06; // Chapter 1 valley water stays stagnant until Ch.2!
        let target_amb = if self.opening_done { 0.78 } else { 0.0 };
        self.ambient_level += (target_amb - self.ambient_level) * (1. - (-1.4 * dt).exp());

        // Advance active critically-damped close-up cutscene
        if let Some(mut cs) = self.cutscene {
            cs.age += dt;
            if !cs.chime_played {
                match cs.kind {
                    CutsceneKind::Wake if cs.age >= 0.55 => {
                        cs.chime_played = true;
                        play(Sfx::CliffDrop);
                    }
                    CutsceneKind::IgniteLantern(_) if cs.age >= 0.42 => {
                        cs.chime_played = true;
                        play(Sfx::FireIgnite);
                        play(Sfx::LearnChord);
                    }
                    CutsceneKind::FinaleOverlook if cs.age >= 1.4 => {
                        cs.chime_played = true;
                        play(Sfx::CliffDrop);
                        play(Sfx::StageClear);
                    }
                    _ => {}
                }
            }
            let done = cs.age >= cs.duration || (any_move && !self.is_input_locked() && cs.age > 1.7);
            if done {
                if cs.kind == CutsceneKind::Wake {
                    self.opening_done = true;
                }
                self.post_cs_relax = 1.0;
                self.cutscene = None;
            } else {
                self.cutscene = Some(cs);
            }
        }

        // === STONE LANTERN PROXIMITY TRACKING (Ignite / Save / Fast-Travel triggered by pressing A!) ===
        self.near_lit_lantern = None;
        self.near_unlit_lantern = None;
        for (idx, &(lx, lz)) in LANTERN_POS.iter().enumerate() {
            let d = (hero.x - lx).hypot(hero.z - lz);
            if d < 2.25 {
                if self.lanterns_lit[idx] {
                    self.near_lit_lantern = Some(idx);
                    self.last_lantern = Some(idx);
                } else {
                    self.near_unlit_lantern = Some(idx);
                }
            }
        }

        // Step all 34 encounters & 9 Jump-Bump natural enemies
        let dew_pos = (self.dew_x, self.dew_z);
        self.encounters.step(dt, hero.time, hero, env, dew_pos, play);

        // Trigger story cutscenes for key narrative milestones
        if self.cutscene.is_none() {
            if self.encounters.fissure_just_triggered {
                self.start_cutscene(
                    CutsceneKind::FissureBlocked,
                    3.0,
                    [FISSURE_POS.0, terrain(FISSURE_POS.0, FISSURE_POS.1) + 0.4, FISSURE_POS.1],
                    0.82,
                    [0.20, -0.12],
                );
            } else if self.encounters.resonance_just_opened {
                self.start_cutscene(
                    CutsceneKind::ResonanceOpen,
                    3.8,
                    [RESONANCE_PILLAR_POS.0, terrain(RESONANCE_PILLAR_POS.0, RESONANCE_PILLAR_POS.1) + 0.6, RESONANCE_PILLAR_POS.1],
                    0.76,
                    [0.32, -0.16],
                );
            } else if self.encounters.boss_just_cleared {
                self.start_cutscene(
                    CutsceneKind::BossCleared,
                    3.4,
                    [BRAMBLE_GATE_POS.0, terrain(BRAMBLE_GATE_POS.0, BRAMBLE_GATE_POS.1) + 0.8, BRAMBLE_GATE_POS.1],
                    0.74,
                    [0.30, -0.14],
                );
            } else if self.encounters.alcove_just_opened {
                self.start_cutscene(
                    CutsceneKind::ReliefUnveiled,
                    3.8,
                    [RELIEF_ALCOVE_POS.0, terrain(RELIEF_ALCOVE_POS.0, RELIEF_ALCOVE_POS.1) + 0.6, RELIEF_ALCOVE_POS.1],
                    0.80,
                    [0.22, -0.14],
                );
            }
        }

        // Persist atomic world state save on lantern ignition, bud settle, or any world interaction!
        self.save_cd = (self.save_cd - dt).max(0.0);
        let force_save = self.pending_lantern_save || self.encounters.immediate_save;
        let throttled_save = self.encounters.dirty && self.save_cd <= 0.0;
        if force_save || throttled_save {
            if let Some(sv) = save {
                self.write_to_save(hero, sv);
                sv.store();
                self.pending_lantern_save = false;
                self.encounters.dirty = false;
                self.encounters.immediate_save = false;
                self.save_cd = 0.60;
            }
        }

        self.update_dewling(dt, hero);
        self.update_prompt_and_vfx_fades(dt, hero);
        self.update_camera_rig(dt, hero);
    }

    /// Smoothly updates proximity/state fade weights for ALL interactive VFX and the active flat key prompt.
    fn update_prompt_and_vfx_fades(&mut self, dt: f32, hero: &Hero) {
        let damp = |cur: &mut f32, target: f32, rate: f32| {
            *cur += (target - *cur) * (1.0 - (-rate * dt).exp());
            if target == 0.0 && *cur < 0.004 {
                *cur = 0.0;
            }
        };
        let next_unlit = self.next_unlit_lantern();
        for (idx, &(lx, lz)) in LANTERN_POS.iter().enumerate() {
            let d = (hero.x - lx).hypot(hero.z - lz);
            let near_goal = if self.lanterns_lit[idx] && self.cutscene.is_none() {
                1.0 - smooth(1.65, 3.65, d)
            } else {
                0.0
            };
            damp(&mut self.vfx_fades.lantern_near[idx], near_goal, 4.2);

            let beacon_goal = if !self.lanterns_lit[idx] && next_unlit == Some(idx) { 1.0 } else { 0.0 };
            damp(&mut self.vfx_fades.lantern_beacon[idx], beacon_goal, 3.2);
        }

        let e = &self.encounters;
        damp(&mut self.vfx_fades.socket_flat, if e.carried == CarriedProp::FlatStone { 1.0 } else { 0.0 }, 3.8);
        damp(&mut self.vfx_fades.socket_wedge, if e.carried == CarriedProp::HardwoodWedge { 1.0 } else { 0.0 }, 3.8);
        damp(&mut self.vfx_fades.socket_resonant, if e.carried == CarriedProp::ResonantStone { 1.0 } else { 0.0 }, 3.8);

        for (i, &(px, pz)) in PEBBLE_POS.iter().enumerate() {
            let goal = if e.pebbles_found[i] {
                0.0
            } else {
                let d = (hero.x - px).hypot(hero.z - pz);
                0.48 + 0.52 * (1.0 - smooth(1.6, 5.5, d))
            };
            damp(&mut self.vfx_fades.pebble[i], goal, 4.0);
        }
        let pick_fade = |active: bool, pos: (f32, f32)| -> f32 {
            if !active {
                0.0
            } else {
                let d = (hero.x - pos.0).hypot(hero.z - pos.1);
                0.45 + 0.55 * (1.0 - smooth(1.6, 5.5, d))
            }
        };
        damp(
            &mut self.vfx_fades.pick_flat,
            pick_fade(!e.flat_stone_placed && e.carried != CarriedProp::FlatStone, FLAT_STONE_PICK),
            4.0,
        );
        damp(
            &mut self.vfx_fades.pick_wedge,
            pick_fade(!e.wedge_taken && !e.wedge_locked, ROOT_HOLLOW_POS),
            4.0,
        );
        damp(
            &mut self.vfx_fades.pick_resonant,
            pick_fade(!e.resonant_taken && !e.resonance_unlocked, SW_COVE_CENTER),
            4.0,
        );

        let way_goal = if self.opening_done && !self.chapter_cleared && self.cutscene.is_none() && !self.fast_travel_open {
            let (gx, gz) = self.current_objective_pos();
            let d = (gx - hero.x).hypot(gz - hero.z);
            smooth(2.0, 3.2, d)
        } else {
            0.0
        };
        damp(&mut self.vfx_fades.wayfinding, way_goal, 3.5);

        // Determine nearest button-interactive object for the flat black-and-white key prompt!
        let mut best: Option<(f32, PromptKey, [f32; 3])> = None;
        let mut offer = |dist: f32, max_d: f32, key: PromptKey, pos: [f32; 3]| {
            if dist < max_d && best.map_or(true, |b| dist < b.0) {
                best = Some((dist, key, pos));
            }
        };

        if self.opening_done && !self.fast_travel_open && self.cutscene.is_none() {
            // 1. Stone Lanterns (UNLIT -> press A to light & save; LIT -> press A for fast-travel/save map!)
            if let Some(idx) = self.near_unlit_lantern {
                let (lx, lz) = LANTERN_POS[idx];
                let d = (hero.x - lx).hypot(hero.z - lz);
                offer(d, 2.25, PromptKey::A, [lx, terrain(lx, lz) + 2.05, lz]);
            }
            if let Some(idx) = self.near_lit_lantern {
                if self.lit_count() >= 1 {
                    let (lx, lz) = LANTERN_POS[idx];
                    let d = (hero.x - lx).hypot(hero.z - lz);
                    offer(d, 2.25, PromptKey::A, [lx, terrain(lx, lz) + 2.05, lz]);
                }
            }
            // 2. Floaty Round Flower Bud (initial or resting after bounce) -> A (Jump-Bump)
            {
                let (bx, by, bz) = if e.pod_fly.active {
                    (e.pod_fly.x, e.pod_fly.y, e.pod_fly.z)
                } else {
                    (BRITTLE_POD_POS.0, terrain(BRITTLE_POD_POS.0, BRITTLE_POD_POS.1) + 0.40, BRITTLE_POD_POS.1)
                };
                if !e.pod_fly.active || e.pod_fly.settled {
                    let d = (hero.x - bx).hypot(hero.z - bz);
                    offer(d, 2.35, PromptKey::A, [bx, by + 0.92, bz]);
                }
            }
            // 3. Undefeated Jump-Bump natural enemies -> A (Note: Bounce-Cap Mushrooms auto-bounce on contact, NO prompt!)
            for &(active, pos, y_off) in &[
                (e.beetle_fly.active, BEETLE_START, 1.25_f32),
                (e.spore_fly.active, SPORE_PUFF_POS, 1.55),
                (e.leech_fly.active, LEECH_POS, 1.25),
                (e.puff_fly.active, PUFFSHROOM_POS, 1.28),
                (e.vine_fly.active, VINE_POS, 1.48),
                (e.ram_fly.active, RAM_HOME, 1.35),
                (e.crab_hits >= 2 || e.crab_fly.active, CRAB_HOME, 1.45),
            ] {
                if !active {
                    let d = (hero.x - pos.0).hypot(hero.z - pos.1);
                    offer(d, 2.40, PromptKey::A, [pos.0, terrain(pos.0, pos.1) + y_off, pos.1]);
                }
            }
            // 5. Boss Bramble Pods -> A
            for (i, &(bx, bz, bh)) in BRAMBLE_PODS.iter().enumerate() {
                if !e.pods_fly[i].active {
                    let d = (hero.x - bx).hypot(hero.z - bz);
                    offer(d, 2.40, PromptKey::A, [bx, terrain(bx, bz) + bh + 0.90, bz]);
                }
            }
            // 6. Jump-Bump mechanisms (Cracked Slab, Stone Chimes, Pendulum Rock, Wind-Whistle Spur) -> A
            if !e.slab_broken {
                let d = (hero.x - CRACKED_SLAB_POS.0).hypot(hero.z - CRACKED_SLAB_POS.1);
                offer(
                    d,
                    2.10,
                    PromptKey::A,
                    [CRACKED_SLAB_POS.0, terrain(CRACKED_SLAB_POS.0, CRACKED_SLAB_POS.1) + 1.10, CRACKED_SLAB_POS.1],
                );
            }
            if !e.chime_solved {
                for (i, &(cx, cz)) in CHIME_POS.iter().enumerate() {
                    if i >= e.chime_step {
                        let d = (hero.x - cx).hypot(hero.z - cz);
                        offer(d, 2.20, PromptKey::A, [cx, terrain(cx, cz) + 1.75 + i as f32 * 0.25, cz]);
                    }
                }
            }
            if !e.pendulum_wall_broken {
                let d = (hero.x - PENDULUM_POS.0).hypot(hero.z - PENDULUM_POS.1);
                offer(
                    d,
                    2.35,
                    PromptKey::A,
                    [PENDULUM_POS.0, terrain(PENDULUM_POS.0, PENDULUM_POS.1) + 1.65, PENDULUM_POS.1],
                );
            }
            if !e.whistle_heard {
                let d = (hero.x - WIND_WHISTLE_POS.0).hypot(hero.z - WIND_WHISTLE_POS.1);
                offer(
                    d,
                    2.20,
                    PromptKey::A,
                    [WIND_WHISTLE_POS.0, terrain(WIND_WHISTLE_POS.0, WIND_WHISTLE_POS.1) + 1.35, WIND_WHISTLE_POS.1],
                );
            }
        }

        if let Some((_, key, target_pos)) = best {
            let snap = self.prompt.alpha < 0.05 || self.prompt.key != key;
            self.prompt.key = key;
            if snap {
                self.prompt.world_pos = target_pos;
            } else {
                let follow = 1.0 - (-12.0 * dt).exp();
                for k in 0..3 {
                    self.prompt.world_pos[k] += (target_pos[k] - self.prompt.world_pos[k]) * follow;
                }
            }
            damp(&mut self.prompt.alpha, 1.0, 7.5);
        } else {
            damp(&mut self.prompt.alpha, 0.0, 6.5);
        }
    }

    fn update_dewling(&mut self, dt: f32, hero: &Hero) {
        let e = &self.encounters;
        let leaf_goal = if e.dew_revived {
            1.0
        } else if e.flat_stone_placed {
            0.35
        } else {
            0.0
        };
        self.dew_leaf_perk += (leaf_goal - self.dew_leaf_perk) * (1. - (-6.0 * dt).exp());

        let (tx, tz) = if !e.flat_stone_placed {
            DEW_START_POS
        } else if !e.chain2_splashed {
            (-14.8, 15.2)
        } else if !e.dew_revived {
            if e.seesaw_progress > 0.02 {
                lerp2(SEESAW_NEAR, SEESAW_FAR, e.seesaw_progress)
            } else {
                (SEESAW_NEAR.0 - 1.2, SEESAW_NEAR.1 + 0.8)
            }
        } else if !e.dual_solved && (hero.x - DUAL_PAD_HERO.0).hypot(hero.z - DUAL_PAD_HERO.1) < 11.0 {
            DUAL_PAD_DEW
        } else if !e.fissure_tried {
            (FISSURE_POS.0 + 1.8, FISSURE_POS.1 + 1.2)
        } else if !e.resonance_unlocked {
            (RESONANCE_PILLAR_POS.0 - 1.4, RESONANCE_PILLAR_POS.1 + 1.4)
        } else if !e.boss_cleared {
            (BRAMBLE_GATE_POS.0 - 3.6, BRAMBLE_GATE_POS.1 + 1.8)
        } else {
            (LANTERN_POS[7].0 - 1.4, LANTERN_POS[7].1 + 0.8)
        };

        let dx = tx - self.dew_x;
        let dz = tz - self.dew_z;
        let dist = dx.hypot(dz);
        // Dewling waits near the edge of the player's view instead of running 20m offscreen!
        let hero_dist = (hero.x - self.dew_x).hypot(hero.z - self.dew_z);
        let allow_move = dist < 3.0 || hero_dist < 8.5 || e.seesaw_progress > 0.02;
        let move_speed = if e.dew_revived { 3.2 } else { 2.2 };
        if dist > 0.08 && allow_move {
            let step = (move_speed * dt).min(dist);
            self.dew_x += dx / dist * step;
            self.dew_z += dz / dist * step;
            self.dew_yaw = dz.atan2(dx);
            self.dew_hop = (self.dew_timer * 10.5).sin().abs() * 0.12;
        } else {
            self.dew_yaw = (hero.z - self.dew_z).atan2(hero.x - self.dew_x);
            let cyc = (self.dew_timer % 2.0) / 2.0;
            self.dew_hop = if cyc < 0.28 { (cyc / 0.28 * PI).sin() * 0.16 } else { 0.0 };
        }
        let base_y = scene().floor(self.dew_x, self.dew_z);
        let log_y = if !e.dew_revived && e.seesaw_progress > 0.02 {
            let half = (SEESAW_FAR.0 - SEESAW_NEAR.0).hypot(SEESAW_FAR.1 - SEESAW_NEAR.1) * 0.52;
            let along = (e.seesaw_progress - 0.5) * 2.0 * half;
            Z4_WATER_LEVEL + 0.22 - along * e.seesaw_angle + 0.20
        } else {
            base_y
        };
        self.dew_y = log_y + self.dew_hop;
    }

    fn update_camera_rig(&mut self, dt: f32, hero: &Hero) {
        let (goal_lx, goal_lz) = if hero.close {
            (0., 0.)
        } else {
            (-0.48 + hero.vx * 0.16, -0.34 + hero.vz * 0.16)
        };
        smooth_damp(&mut self.lead[0], &mut self.lead_vel[0], goal_lx, 1.45, dt);
        smooth_damp(&mut self.lead[1], &mut self.lead_vel[1], goal_lz, 1.45, dt);

        let follow_target = [
            hero.camera[0] + self.lead[0],
            hero.camera[1] + 0.34,
            hero.camera[2] + self.lead[1],
        ];

        let (goal_target, goal_zoom, omega_pos, omega_zoom) = if let Some(cs) = self.cutscene {
            let tail = smooth(cs.duration - 1.15, cs.duration, cs.age);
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
            (blended, zoom, 1.65, 1.45)
        } else {
            self.post_cs_relax = (self.post_cs_relax - dt * 0.45).max(0.);
            let relax = smooth(0., 1., self.post_cs_relax);
            let op = 2.65 - 1.00 * relax;
            let oz = 2.05 - 0.65 * relax;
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

    pub fn draw(&self, hero: &Hero, use_tripo_props: bool) {
        let t = hero.time;
        self.encounters.draw(t, use_tripo_props);
        draw_dewling(self.dew_x, self.dew_y, self.dew_z, self.dew_yaw, self.dew_leaf_perk, self.dew_timer);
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
        rl::DrawTriangle3D(stem_tip, mid + leaf_side, tip, leaf_col);
        rl::DrawTriangle3D(stem_tip, tip, mid - leaf_side, tint(leaf_col, 0.88));
    }
}
