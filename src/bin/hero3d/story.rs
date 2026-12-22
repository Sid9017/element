//! Chapter 1 ("水灵之谷") Story, Camera Rig, 5 Strategic Stone Lanterns (A-button ignite & hub teleport),
//! Water Spirit Mother Awakening Cutscene, and Smooth Fading Key Prompts & VFX Weights.
use super::{
    encounters::Encounters,
    input::ActionInput,
    physics::Environment,
    save::Save,
    scene::{
        lantern_positions, smooth, terrain, LANTERN_COUNT, RING_CENTER, SANCTUARY_POOL, UPPER_POOL_X, UPPER_POOL_Z,
    },
    sim::Hero,
    sound::Sfx,
    world_spec::{world_spec, SPRITE_GOAL},
};
use raylib_sys::Vector3 as V;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutsceneKind {
    Wake,
    IgniteLantern(usize),
    WaterMotherAwakens,
    FinaleCleared,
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

#[derive(Clone, Copy, Debug)]
pub struct VfxFades {
    pub lantern_near: [f32; LANTERN_COUNT],
    pub lantern_beacon: [f32; LANTERN_COUNT],
    pub wayfinding: f32,
}

impl Default for VfxFades {
    fn default() -> Self {
        let mut beacon = [0.0; LANTERN_COUNT];
        beacon[0] = 1.0;
        Self {
            lantern_near: [0.0; LANTERN_COUNT],
            lantern_beacon: beacon,
            wayfinding: 0.0,
        }
    }
}

pub struct Story {
    pub encounters: Encounters,
    pub cutscene: Option<Cutscene>,
    pub opening_done: bool,
    pub chapter_cleared: bool,

    // 5 Strategic Stone Lanterns (0 = Hub Mother Anchor, 1 = East Mid-Camp, 2 = East Snow Summit, 3 = West Source, 4 = NW Arch)
    pub lanterns_lit: [bool; LANTERN_COUNT],
    pub lantern_glow: [f32; LANTERN_COUNT],
    pub last_lantern: Option<usize>,
    pub near_lit_lantern: Option<usize>,
    pub near_unlit_lantern: Option<usize>,
    pending_lantern_save: bool,
    pub fast_travel_open: bool,
    pub fast_travel_cursor: usize,
    nav_cd: f32,

    pub idle_time: f32,
    pub guide_pulse: f32,

    cam_target: [f32; 3],
    cam_vel: [f32; 3],
    cam_zoom: f32,
    cam_zoom_vel: f32,
    lead: [f32; 2],
    lead_vel: [f32; 2],
    post_cs_relax: f32,

    pub ambient_level: f32,
    pub prompt: InteractivePrompt,
    pub vfx_fades: VfxFades,
    save_cd: f32,
}

impl Story {
    pub fn new() -> Self {
        let hy = terrain(RING_CENTER.0, RING_CENTER.1);
        let init_focus = [SANCTUARY_POOL.0, hy + 0.8, SANCTUARY_POOL.1 + 2.5];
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
            cam_vel: [0.0; 3],
            cam_zoom: 0.12,
            cam_zoom_vel: 0.0,
            lead: [0.0, 0.0],
            lead_vel: [0.0, 0.0],
            post_cs_relax: 0.0,
            ambient_level: 0.85,
            prompt: InteractivePrompt {
                key: PromptKey::A,
                world_pos: [RING_CENTER.0, hy + 1.2, RING_CENTER.1],
                alpha: 0.0,
            },
            vfx_fades: VfxFades::default(),
            save_cd: 1.5,
        };
        // Short 3.2s opening framing the sleeping Water Spirit Mother in the Sanctuary Pool!
        s.cutscene = Some(Cutscene {
            kind: CutsceneKind::Wake,
            age: 0.0,
            duration: 3.2,
            focus: [SANCTUARY_POOL.0, 0.85, SANCTUARY_POOL.1 + 1.5],
            zoom: 0.10,
            golden_shift: [0.0, 0.0],
            chime_played: false,
        });
        s
    }

    pub fn skip_opening(&mut self, hero: &Hero) {
        self.opening_done = true;
        self.cutscene = None;
        let fy = hero.floor() + hero.height;
        self.cam_target = [hero.x, fy + 0.34, hero.z];
        self.cam_vel = [0.0; 3];
        self.cam_zoom = hero.zoom;
        self.cam_zoom_vel = 0.0;
    }

    pub fn is_input_locked(&self) -> bool {
        self.fast_travel_open || self.cutscene.is_some()
    }

    pub fn lit_count(&self) -> usize {
        self.lanterns_lit.iter().filter(|&&b| b).count()
    }

    #[allow(dead_code)]
    pub fn dynamic_floor(&self, x: f32, z: f32) -> Option<f32> {
        let hint = terrain(x, z) + 2.0;
        self.encounters.dynamic_floor(x, z, hint)
    }

    pub fn dynamic_floor_for_hero(&self, hero: &Hero) -> Option<f32> {
        self.encounters.dynamic_floor(hero.x, hero.z, hero.floor() + hero.height)
    }

    pub fn write_to_save(&self, hero: &Hero, save: &mut Save) {
        let mut mask = 0u8;
        for (i, &lit) in self.lanterns_lit.iter().enumerate() {
            if lit {
                mask |= 1 << i;
            }
        }
        save.ch1_lantern_mask = mask;
        save.ch1_last_lantern = self.last_lantern.unwrap_or(0);
        save.ch1_cleared = self.chapter_cleared;
        save.set_world("v2_opening", if self.opening_done { "1" } else { "0" });
        save.set_world("v2_hero_pos", format!("{:.3},{:.3},{:.3}", hero.x, hero.floor() + hero.height, hero.z));
        save.set_world("v2_unlocked_forms", hero.unlocked_forms.to_string());
        self.encounters.write_to_save(save);
    }

    pub fn restore_from_save(&mut self, save: &Save, hero: Option<&mut Hero>) {
        self.encounters.restore_from_save(save);
        let mask = save.ch1_lantern_mask;
        for i in 0..LANTERN_COUNT {
            if (mask & (1 << i)) != 0 {
                self.lanterns_lit[i] = true;
                self.lantern_glow[i] = 1.0;
            }
        }
        if mask != 0 {
            self.last_lantern = Some(save.ch1_last_lantern.min(LANTERN_COUNT - 1));
        }
        self.chapter_cleared = save.ch1_cleared;
        if save.get_world("v2_opening") == Some("1") || mask != 0 {
            self.opening_done = true;
            self.cutscene = None;
        }
        if let Some(h) = hero {
            h.unlocked_platforms = self.encounters.unlocked_platforms;
            if let Some(uf) = save.get_world("v2_unlocked_forms").and_then(|s| s.parse::<usize>().ok()) {
                h.unlocked_forms = uf.clamp(1, 5);
                h.hud_brush_span = h.unlocked_forms as f32;
            } else if self.encounters.water_mother_awakened {
                h.unlocked_forms = h.unlocked_forms.max(2);
                h.hud_brush_span = h.unlocked_forms as f32;
            }
            if let Some(raw) = save.get_world("v2_hero_pos") {
                let parts: Vec<f32> = raw.split(',').filter_map(|p| p.parse().ok()).collect();
                if parts.len() == 3 {
                    h.teleport_to_xyz(parts[0], parts[1] + 0.25, parts[2]);
                    self.skip_opening(h);
                }
            }
        }
    }

    pub fn respawn_at_checkpoint(&mut self, hero: &mut Hero) {
        let ws = world_spec();
        if let Some(idx) = self.last_lantern {
            let l = ws.lanterns[idx];
            hero.teleport_to_xyz(l.x + 1.2, l.y + 0.5, l.z + 1.2);
        } else {
            hero.teleport_to(RING_CENTER.0, RING_CENTER.1);
        }
        self.skip_opening(hero);
    }

    /// Handle A-button lantern ignition, hub/lantern fast travel, and shortcut log kicks.
    pub fn handle_ui_input(
        &mut self,
        dt: f32,
        raw: ActionInput,
        hero: &mut Hero,
        play: &mut impl FnMut(Sfx),
    ) -> bool {
        self.nav_cd = (self.nav_cd - dt).max(0.0);
        let ws = world_spec();

        if self.fast_travel_open {
            if raw.pause_pressed || raw.fuse_pressed {
                self.fast_travel_open = false;
                return true;
            }
            if self.nav_cd <= 0.0 && raw.move_x.abs() > 0.45 {
                let dir: isize = if raw.move_x > 0.0 { 1 } else { -1 };
                for step in 1..=LANTERN_COUNT {
                    let cand = (self.fast_travel_cursor as isize + dir * step as isize).rem_euclid(LANTERN_COUNT as isize) as usize;
                    if self.lanterns_lit[cand] {
                        self.fast_travel_cursor = cand;
                        self.nav_cd = 0.22;
                        play(Sfx::SwitchClick);
                        break;
                    }
                }
            }
            if raw.jump_pressed {
                let target = self.fast_travel_cursor;
                if self.lanterns_lit[target] {
                    let l = ws.lanterns[target];
                    let tx = l.x + 1.2;
                    let tz = l.z + 1.2;
                    hero.teleport_to_xyz(tx, l.y + 0.6, tz);
                    self.encounters.warp_following_sprites_to(tx, hero.floor(), tz);
                    self.last_lantern = Some(target);
                    self.fast_travel_open = false;
                    self.post_cs_relax = 1.0;
                    play(Sfx::StandingStone);
                }
            }
            return true;
        }

        if self.cutscene.is_some() {
            return true;
        }

        if raw.jump_pressed {
            // 1. Ignite nearby unlit Stone Lantern via A!
            if let Some(idx) = self.near_unlit_lantern {
                self.lanterns_lit[idx] = true;
                self.last_lantern = Some(idx);
                self.near_unlit_lantern = None;
                self.near_lit_lantern = Some(idx);
                self.pending_lantern_save = true;
                let l = ws.lanterns[idx];
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::IgniteLantern(idx),
                    age: 0.0,
                    duration: 1.9,
                    focus: [l.x, l.y + 1.0, l.z],
                    zoom: 0.36,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
                play(Sfx::FireIgnite);
                return true;
            }
            // 2. At any lit Stone Lantern with >= 2 lit lanterns -> open fast travel (defaults to Hub Foot Mother Lantern #0 when on a peak!)
            if let Some(idx) = self.near_lit_lantern {
                if self.lit_count() >= 2 {
                    self.fast_travel_open = true;
                    // Smart default cursor: if on a wing summit/end lantern, highlight Hub Mother Lantern #0 immediately!
                    self.fast_travel_cursor = if idx != 0 && self.lanterns_lit[0] {
                        0
                    } else {
                        (0..LANTERN_COUNT).find(|&i| i != idx && self.lanterns_lit[i]).unwrap_or(idx)
                    };
                    play(Sfx::SwitchClick);
                    return true;
                }
            }
            // 3. Kick mountain log shortcuts or flip West seesaw wedge via A!
            if self.encounters.try_interact_a(play) {
                self.pending_lantern_save = true;
                return true;
            }
        }
        false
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
        if any_move {
            self.idle_time = 0.0;
        } else {
            self.idle_time += dt;
        }
        self.guide_pulse = (self.guide_pulse - dt * 0.55).max(0.0);
        if self.idle_time > 4.0 {
            self.guide_pulse = 0.75;
        }

        // Advance active cutscene
        if let Some(mut cs) = self.cutscene {
            cs.age += dt;
            if !cs.chime_played && cs.age > 0.35 {
                cs.chime_played = true;
                if cs.kind == CutsceneKind::WaterMotherAwakens {
                    play(Sfx::LearnChord);
                } else if cs.kind == CutsceneKind::FinaleCleared {
                    play(Sfx::StageClear);
                }
            }
            if cs.age >= cs.duration {
                if cs.kind == CutsceneKind::Wake {
                    self.opening_done = true;
                }
                self.cutscene = None;
                self.post_cs_relax = 1.0;
            } else {
                self.cutscene = Some(cs);
            }
        }

        // Step world encounters (sprites, 3 wings, critters, mushrooms, rafts, boulder, water mother!)
        let wind = env.wind(hero.x, hero.z);
        let ev = self.encounters.step(dt, hero, wind, play);

        if ev.water_mother_just_awakened {
            self.pending_lantern_save = true;
            env.water_flow = 0.85;
            self.cutscene = Some(Cutscene {
                kind: CutsceneKind::WaterMotherAwakens,
                age: 0.0,
                duration: 3.0,
                focus: [SANCTUARY_POOL.0, 1.4, SANCTUARY_POOL.1],
                zoom: 0.25,
                golden_shift: [0.0, 0.0],
                chime_played: false,
            });
        }
        if ev.sprite_rescued.is_some() || ev.sprite_delivered_batch > 0 || ev.west_bramble_just_smashed || ev.nw_cage_just_smashed || ev.nw_basin_just_filled || ev.shortcut_unlocked {
            self.pending_lantern_save = true;
        }

        // Check North Upper Cliff Spring Pool entry (Water Morph finale exit -> Chapter 1 Cleared!)
        if !self.chapter_cleared
            && self.encounters.water_mother_awakened
            && (hero.x - UPPER_POOL_X).hypot(hero.z - UPPER_POOL_Z) < 6.2
            && hero.floor() > 13.0
        {
            self.chapter_cleared = true;
            self.pending_lantern_save = true;
            self.cutscene = Some(Cutscene {
                kind: CutsceneKind::FinaleCleared,
                age: 0.0,
                duration: 3.2,
                focus: [UPPER_POOL_X, 16.0, UPPER_POOL_Z],
                zoom: 0.18,
                golden_shift: [0.0, 0.0],
                chime_played: false,
            });
        }

        // Update 5 Stone Lantern proximity & smooth hearth glow
        let ws = world_spec();
        let sole = hero.floor() + hero.height;
        self.near_lit_lantern = None;
        self.near_unlit_lantern = None;
        for (i, l) in ws.lanterns.iter().enumerate() {
            let target_glow = if self.lanterns_lit[i] { 1.0 } else { 0.0 };
            self.lantern_glow[i] += (target_glow - self.lantern_glow[i]) * (1.0 - (-4.5 * dt).exp());
            let d = (hero.x - l.x).hypot(hero.z - l.z);
            let dy = (sole - l.y).abs();
            if d < 2.25 && dy < 2.2 {
                if self.lanterns_lit[i] {
                    self.near_lit_lantern = Some(i);
                } else {
                    self.near_unlit_lantern = Some(i);
                }
            }
        }

        self.update_prompt_and_fades(dt, hero);
        self.update_camera_rig(dt, hero);

        // Periodic / event-triggered atomic save
        self.save_cd = (self.save_cd - dt).max(0.0);
        if let Some(save_ref) = save {
            if self.pending_lantern_save && self.save_cd <= 0.0 {
                self.write_to_save(hero, save_ref);
                save_ref.store();
                self.pending_lantern_save = false;
                self.save_cd = 1.0;
            }
        }
    }

    fn update_prompt_and_fades(&mut self, dt: f32, hero: &Hero) {
        let damp = |cur: &mut f32, target: f32, speed: f32| {
            *cur += (target - *cur) * (1.0 - (-speed * dt).exp());
        };
        let ws = world_spec();
        for i in 0..LANTERN_COUNT {
            let is_near = self.near_lit_lantern == Some(i) || self.near_unlit_lantern == Some(i);
            damp(&mut self.vfx_fades.lantern_near[i], if is_near { 1.0 } else { 0.0 }, 6.0);
            let want_beacon = !self.lanterns_lit[i];
            damp(&mut self.vfx_fades.lantern_beacon[i], if want_beacon { 1.0 } else { 0.0 }, 3.5);
        }
        damp(&mut self.vfx_fades.wayfinding, self.guide_pulse, 3.0);

        // Flat black-circle white-letter `A` prompt ONLY on true press-A interactables (Stone Lanterns, Log Shortcuts, Seesaw Wedge)!
        let mut target_pos: Option<[f32; 3]> = None;
        if !self.is_input_locked() {
            if let Some(idx) = self.near_unlit_lantern {
                let l = ws.lanterns[idx];
                target_pos = Some([l.x, l.y + 1.85, l.z]);
            } else if let Some(idx) = self.near_lit_lantern {
                if self.lit_count() >= 2 {
                    let l = ws.lanterns[idx];
                    target_pos = Some([l.x, l.y + 1.85, l.z]);
                }
            } else if let Some(li) = self.encounters.near_kick_log {
                let (lx, ly, lz) = ws.east_shortcut_logs[li];
                target_pos = Some([lx, ly + 1.4, lz]);
            } else if self.encounters.near_west_wedge {
                let (wx, wz) = ws.west_wedge_pos;
                target_pos = Some([wx, terrain(wx, wz) + 1.5, wz]);
            }
        }

        if let Some(pos) = target_pos {
            let snap = self.prompt.alpha < 0.05;
            self.prompt.key = PromptKey::A;
            if snap {
                self.prompt.world_pos = pos;
            } else {
                let k = 1.0 - (-12.0 * dt).exp();
                for j in 0..3 {
                    self.prompt.world_pos[j] += (pos[j] - self.prompt.world_pos[j]) * k;
                }
            }
            damp(&mut self.prompt.alpha, 1.0, 7.5);
        } else {
            damp(&mut self.prompt.alpha, 0.0, 6.5);
        }
        let _ = hero;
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
            hero.camera[1] + 0.36,
            hero.camera[2] + self.lead[1],
        ];

        let (goal_target, goal_zoom, omega_pos, omega_zoom) = if let Some(cs) = self.cutscene {
            let tail = smooth(cs.duration - 1.0, cs.duration, cs.age);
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
            (blended, zoom, 1.85, 1.55)
        } else {
            self.post_cs_relax = (self.post_cs_relax - dt * 0.55).max(0.);
            let relax = smooth(0., 1., self.post_cs_relax);
            (follow_target, hero.zoom, 3.0 - 1.1 * relax, 2.1 - 0.65 * relax)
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

    pub fn draw(&self, hero: &Hero, focus: V, use_tripo_props: bool) {
        self.encounters.draw(hero.time, focus, use_tripo_props);
    }
}

#[allow(dead_code)]
fn _goal_ref() -> usize {
    let _ = lantern_positions();
    SPRITE_GOAL
}
