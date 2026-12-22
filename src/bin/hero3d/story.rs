//! Chapter 1 ("原石静环 · 初醒"): 160m × 110m winding single-spine adventure & 34-encounter state machine.
//! - Pure Origin Black from start to finish (Water form awakens in Chapter 2 after clearing Ch.1).
//! - 8 active-touch Stone Lanterns: slow critically-damped close-up ignition cutscene, atomic checkpoint save,
//!   and zero-text ink-vein fast travel between any lit lanterns.
//! - Player-originating dynamic wayfinding wisps (never spawned off-screen!).
use super::{
    encounters::{
        draw_resonant_torus, draw_wedge_mesh, lerp2, CarriedProp, Encounters, BEETLE_START, BRAMBLE_GATE_POS,
        BRITTLE_POD_POS, CHAIN1_START, CHIME_POS, CRAB_HOME, DEW_START_POS, DUAL_PAD_DEW, DUAL_PAD_HERO, FISSURE_POS,
        FLAT_STONE_PICK, FLAT_STONE_SLOT, LEECH_POS, PEBBLE_POS, PUFFSHROOM_POS, RAM_HOME, RIDGE_STONE_START,
        SEESAW_FAR, SEESAW_NEAR, SEESAW_PIVOT, SPORE_PUFF_POS, VINE_POS, WEIGHT_STONE_START,
    },
    garden::{rgb, tint},
    input::ActionInput,
    physics::Environment,
    save::Save,
    scene::{
        scene, smooth, terrain, LANTERN_COUNT, LANTERN_POS, RELIEF_ALCOVE_POS, RESONANCE_PILLAR_POS, RING_CENTER,
        ROOT_HOLLOW_POS, SW_COVE_CENTER, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, Z4_WATER_LEVEL,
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

pub struct Story {
    pub encounters: Encounters,
    pub cutscene: Option<Cutscene>,
    pub opening_done: bool,
    pub chapter_cleared: bool,

    // 8 Touch-Ignited Stone Lanterns (checkpoint + zero-text fast travel!)
    pub lanterns_lit: [bool; LANTERN_COUNT],
    pub lantern_glow: [f32; LANTERN_COUNT],
    pub last_lantern: Option<usize>,
    pub near_lit_lantern: Option<usize>,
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

    /// Handle Stone Lantern zero-text fast-travel modal & manual wayfinding call.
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

        // Open zero-text Stone Lantern Fast-Travel Map when standing near any lit lantern (with >= 1 lit)!
        if let Some(idx) = self.near_lit_lantern {
            if (input.fuse_pressed || input.cycle_shape_pressed) && self.lit_count() >= 1 && self.cutscene.is_none() {
                self.fast_travel_open = true;
                self.fast_travel_cursor = idx;
                play(Sfx::SwitchClick);
                return true;
            }
        }

        // Calling a wayfinding breeze pulse manually with Y (`cycle_shape_pressed`) away from a lantern!
        if input.cycle_shape_pressed && self.near_lit_lantern.is_none() {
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
        env.set_breeze_enabled(self.opening_done);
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

        // === ACTIVE-TOUCH STONE LANTERN IGNITION (8 Lanterns, Close-Up Cutscene + Checkpoint Save!) ===
        let mut newly_lit: Option<usize> = None;
        self.near_lit_lantern = None;
        for (idx, &(lx, lz)) in LANTERN_POS.iter().enumerate() {
            let d = (hero.x - lx).hypot(hero.z - lz);
            if self.lanterns_lit[idx] {
                if d < 2.2 {
                    self.near_lit_lantern = Some(idx);
                    self.last_lantern = Some(idx);
                }
            } else if d < 1.45 {
                self.lanterns_lit[idx] = true;
                self.last_lantern = Some(idx);
                self.near_lit_lantern = Some(idx);
                self.opening_done = true;
                newly_lit = Some(idx);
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
                break;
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
        let force_save = newly_lit.is_some() || self.encounters.immediate_save;
        let throttled_save = self.encounters.dirty && self.save_cd <= 0.0;
        if force_save || throttled_save {
            if let Some(sv) = save {
                self.write_to_save(hero, sv);
                sv.store();
                self.encounters.dirty = false;
                self.encounters.immediate_save = false;
                self.save_cd = 0.60;
            }
        }

        self.update_dewling(dt, hero);
        self.update_camera_rig(dt, hero);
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
        draw_carried_prop(self.encounters.carried, hero, use_tripo_props);

        // Alpha-blended Stone Lantern ignition flames, waiting smoke, prop auras & player-origin wayfinding wisps!
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        self.draw_lantern_fx_and_wayfinding(hero, t);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }

    fn draw_lantern_fx_and_wayfinding(&self, hero: &Hero, t: f32) {
        let next_unlit = self.next_unlit_lantern();

        // 1. Stone Lantern dynamic lighting: ONLY lit lanterns glow warm gold; ONLY the next target unlit lantern
        //    emits a gentle cool-white rising beacon wisp so the player always spots the active threshold!
        for (idx, &(lx, lz)) in LANTERN_POS.iter().enumerate() {
            let ly = terrain(lx, lz);
            let glow = self.lantern_glow[idx];
            if glow > 0.02 {
                let firebox_y = if idx % 2 == 0 { 1.13 } else { 1.02 };
                let core = V::new(lx, ly + firebox_y, lz);
                let pulse = (0.90 + 0.12 * (t * 2.8 + idx as f32).sin()) * glow;
                unsafe {
                    rl::DrawSphereEx(core, 0.16 * pulse, 10, 10, Color::new(255, 236, 156, (235. * glow) as u8));
                    rl::DrawSphereEx(core, 0.36 * pulse, 10, 10, Color::new(255, 200, 96, (95. * glow) as u8));
                    rl::DrawSphereEx(core, 0.65 * pulse, 10, 10, Color::new(255, 186, 78, (35. * glow) as u8));
                }
                // Ground checkpoint / fast-travel halo when hero stands close
                if self.near_lit_lantern == Some(idx) {
                    draw_ground_ring(V::new(lx, ly + 0.06, lz), 1.35, Color::new(255, 218, 118, 175), t);
                }
            } else if next_unlit == Some(idx) {
                // Waiting cool-silver beacon smoke curling upward above the next unlit lantern!
                for k in 0..3 {
                    let u = (t * 0.45 + k as f32 * 0.33).fract();
                    let sway = (u * TAU + t * 1.4).sin() * 0.14;
                    let p = V::new(lx + sway, ly + 1.45 + u * 2.2, lz - sway * 0.6);
                    let a = (smooth(0.0, 0.2, u) * (1.0 - smooth(0.65, 1.0, u)) * 180.0) as u8;
                    draw_spirit_wisp(p, 0.075, Color::new(210, 242, 248, a), t + k as f32);
                }
            }
        }

        // 2. Matching target-socket resonance halos when Hero carries a prop!
        match self.encounters.carried {
            CarriedProp::FlatStone => {
                draw_ground_ring(V::new(FLAT_STONE_SLOT.0, terrain(FLAT_STONE_SLOT.0, FLAT_STONE_SLOT.1) + 0.08, FLAT_STONE_SLOT.1), 0.95, Color::new(255, 240, 175, 170), t);
            }
            CarriedProp::HardwoodWedge => {
                draw_ground_ring(V::new(SEESAW_PIVOT.0, Z4_WATER_LEVEL + 0.16, SEESAW_PIVOT.1), 1.05, Color::new(255, 214, 118, 185), t);
            }
            CarriedProp::ResonantStone => {
                let (px, pz) = RESONANCE_PILLAR_POS;
                draw_ground_ring(V::new(px, terrain(px, pz) + 0.12, pz), 1.15, Color::new(158, 246, 245, 195), t);
            }
            CarriedProp::None => {}
        }

        // 3. Subtle silver halos on uncollected Hidden-A Pebbles
        for (i, &(px, pz)) in PEBBLE_POS.iter().enumerate() {
            if !self.encounters.pebbles_found[i] {
                draw_ground_ring(V::new(px, terrain(px, pz) + 0.06, pz), 0.58, Color::new(225, 248, 240, 130), t + i as f32);
            }
        }

        // 4. PLAYER-ORIGINATING Dynamic Wayfinding Breeze Wisps (NEVER spawned off-screen!):
        //    Always originates near Hero and drifts 4.5m toward the true next missing objective!
        if self.opening_done && !self.chapter_cleared {
            let (gx, gz) = self.current_objective_pos();
            let dx = gx - hero.x;
            let dz = gz - hero.z;
            let dist = dx.hypot(dz);
            if dist > 2.2 {
                let (nx, nz) = (dx / dist, dz / dist);
                let reach = dist.min(5.8);
                let boost = 0.58 + 0.42 * self.guide_pulse;
                let col = if self.encounters.carried == CarriedProp::ResonantStone || self.encounters.fissure_tried {
                    Color::new(168, 246, 252, (220. * boost) as u8)
                } else {
                    Color::new(255, 234, 152, (220. * boost) as u8)
                };
                for k in 0..3 {
                    let u = (t * 0.42 + k as f32 * 0.33).fract();
                    let d_along = 0.8 + smooth(0.0, 1.0, u) * reach;
                    let sway = (t * 2.8 + u * 5.0 + k as f32).sin() * 0.24;
                    let wx = hero.x + nx * d_along - nz * sway;
                    let wz = hero.z + nz * d_along + nx * sway;
                    let wy = terrain(wx, wz) + 0.68 + (u * PI).sin() * 0.35;
                    let fade = smooth(0.0, 0.16, u) * (1.0 - smooth(0.75, 1.0, u));
                    let c = Color::new(col.r, col.g, col.b, (col.a as f32 * fade) as u8);
                    draw_spirit_wisp(V::new(wx, wy, wz), 0.082 * (0.75 + 0.35 * boost), c, t + k as f32);
                }
            }
        }
    }
}

fn draw_spirit_wisp(pos: V, r: f32, col: Color, t: f32) {
    if col.a < 5 {
        return;
    }
    let pulse = 0.90 + 0.14 * (t * 4.5).sin();
    let core_c = Color::new(255, 255, 246, col.a);
    let halo_c = Color::new(col.r, col.g, col.b, (col.a as f32 * 0.38) as u8);
    unsafe {
        rl::DrawSphereEx(pos, r * pulse, 8, 8, core_c);
        rl::DrawSphereEx(pos, r * 2.2 * pulse, 8, 8, halo_c);
    }
}

fn draw_ground_ring(center: V, radius: f32, col: Color, t: f32) {
    const SEGS: usize = 20;
    let pulse = 0.94 + 0.08 * (t * 2.8).sin();
    let r0 = radius * 0.72 * pulse;
    let r1 = radius * pulse;
    for i in 0..SEGS {
        let a0 = i as f32 * TAU / SEGS as f32;
        let a1 = (i + 1) as f32 * TAU / SEGS as f32;
        let p00 = center + V::new(a0.cos() * r0, 0., a0.sin() * r0);
        let p01 = center + V::new(a1.cos() * r0, 0., a1.sin() * r0);
        let p10 = center + V::new(a0.cos() * r1, 0., a0.sin() * r1);
        let p11 = center + V::new(a1.cos() * r1, 0., a1.sin() * r1);
        unsafe {
            rl::DrawTriangle3D(p00, p10, p11, col);
            rl::DrawTriangle3D(p00, p11, p01, col);
        }
    }
}

fn draw_carried_prop(carried: CarriedProp, hero: &Hero, use_tripo_props: bool) {
    if carried == CarriedProp::None {
        return;
    }
    let y_head = hero.floor() + hero.height + SCALE * (1.38 + hero.lift * 0.50);
    let pos = V::new(hero.x, y_head, hero.z);
    match carried {
        CarriedProp::FlatStone => unsafe {
            rl::DrawCube(pos + V::new(0., 0.04, 0.), 0.42, 0.14, 0.36, rgb(0xd4cab0));
        },
        CarriedProp::HardwoodWedge => draw_wedge_mesh(pos + V::new(0., 0.05, 0.), 0.95),
        CarriedProp::ResonantStone => {
            if !use_tripo_props {
                draw_resonant_torus(pos + V::new(0., 0.08, 0.));
            }
        }
        CarriedProp::None => {}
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
