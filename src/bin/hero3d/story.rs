//! Chapter 1 ("水灵之谷") Story, Camera Rig, 5 Strategic Stone Lanterns (A-button ignite & hub teleport),
//! Water Spirit Mother Awakening Cutscene, and Smooth Fading Key Prompts & VFX Weights.
use super::{
    atlas::{lantern_towards, world_to_map_uv, MAP_LANTERN_UV},
    critters::OPENS,
    crossing::{Crossing, Leap},
    encounters::Encounters,
    input::ActionInput,
    physics::Environment,
    prompts::Act,
    save::Save,
    scene::{
        lantern_positions, smooth, terrain, LANTERN_COUNT, RING_CENTER, SANCTUARY_POOL, UPPER_POOL_X, UPPER_POOL_Z,
        WHEEL_WATER_LEVEL,
    },
    sim::Hero,
    sound::Sfx,
    works::BASIN_FILLS,
    world_spec::{world_spec, SPRITE_GOAL},
};
use raylib_sys::Vector3 as V;

/// Resolution of the persistent parchment map exploration mask (`32 × 18` smooth `u8` reveal field:
/// `0` = unexplored mist, `255` = crystal-clear explored).
pub const MAP_FOG_W: usize = 32;
pub const MAP_FOG_H: usize = 18;
pub const MAP_FOG_LEN: usize = MAP_FOG_W * MAP_FOG_H;
/// How close to the end of a dead-end lane counts as standing on its lookout.
const LOOKOUT_REACH: f32 = 2.6;
/// This close to the hub's lantern Hero is at the hub, and the map does not suggest going there.
const AT_THE_HUB: f32 = 40.0;
/// Farther than this the camera does not sweep to the Water Spirit Mother, it goes there behind clouds.
const SWEEP: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutsceneKind {
    Wake,
    IgniteLantern(usize),
    PuzzleFocus(u8),
    WaterMotherAwakens,
    FinaleCleared,
}

impl CutsceneKind {
    /// The boulder smashes the bramble 60 m away from Hero: the camera cuts there and back instead of
    /// sweeping across the valley.
    fn is_hard_cut(self) -> bool {
        self == Self::PuzzleFocus(2)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FlyingDroplet {
    pub start_world: [f32; 3],
    pub t: f32,
    pub duration: f32,
    pub gold_crown: bool,
}

/// Version of the Chapter 1 lane layout and of what stands beside the lanes. Positions saved under another version are
/// not used.
pub const LAYOUT: &str = "3";

#[derive(Clone, Debug)]
pub struct HudDropletState {
    pub displayed_count: usize,
    pub visible_alpha: f32,
    pub icon_bounce: f32,
    pub ripple_age: f32,
    pub num_bump: f32,
    pub flying: Vec<FlyingDroplet>,
}

impl HudDropletState {
    pub fn new() -> Self {
        Self {
            displayed_count: 0,
            visible_alpha: 0.0,
            icon_bounce: 0.0,
            ripple_age: 1.0,
            num_bump: 0.0,
            flying: Vec::new(),
        }
    }

    pub fn launch(&mut self, start_world: [f32; 3], gold_crown: bool) {
        self.flying.push(FlyingDroplet {
            start_world,
            t: 0.0,
            duration: 0.72,
            gold_crown,
        });
    }

    pub fn sync_count(&mut self, count: usize) {
        self.displayed_count = count;
        self.visible_alpha = if count > 0 { 1.0 } else { 0.0 };
        self.icon_bounce = 0.0;
        self.ripple_age = 1.0;
        self.num_bump = 0.0;
        self.flying.clear();
    }

    pub fn step(&mut self, dt: f32, actual_rescued: usize, play: &mut impl FnMut(Sfx)) {
        let mut arrived = 0usize;
        self.flying.retain_mut(|orb| {
            orb.t += dt / orb.duration.max(0.05);
            if orb.t >= 1.0 {
                arrived += 1;
                false
            } else {
                true
            }
        });
        if arrived > 0 {
            self.displayed_count = (self.displayed_count + arrived).min(actual_rescued);
            self.visible_alpha = 1.0;
            self.icon_bounce = 1.0;
            self.ripple_age = 0.0;
            self.num_bump = 1.0;
            // Every sprite rescued sounds one pentatonic step higher than the last.
            play(Sfx::Droplet(self.displayed_count.saturating_sub(1) as u8));
        }
        // Keep count monotonic if sprites were rescued silently without flying orbs (e.g. direct state set)
        if self.flying.is_empty() && self.displayed_count < actual_rescued {
            self.displayed_count = actual_rescued;
        }
        let should_show = self.displayed_count > 0 || self.flying.iter().any(|f| f.t >= 0.25);
        let target_a = if should_show { 1.0 } else { 0.0 };
        self.visible_alpha += (target_a - self.visible_alpha) * (1.0 - (-7.0 * dt).exp());
        if self.visible_alpha < 0.002 && target_a == 0.0 {
            self.visible_alpha = 0.0;
        }
        self.icon_bounce = (self.icon_bounce - dt * 2.8).max(0.0);
        self.num_bump = (self.num_bump - dt * 3.1).max(0.0);
        if self.ripple_age < 1.0 {
            self.ripple_age = (self.ripple_age + dt * 1.85).min(1.0);
        }
    }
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
    pub act: Act,
    pub world_pos: [f32; 3],
    pub alpha: f32,
}

/// Something that answers to A.
#[derive(Clone, Copy, Debug)]
pub struct Usable {
    /// Where its prompt floats
    pub pos: [f32; 3],
    pub act: Act,
    /// Hero is close enough to use it now.
    pub near: bool,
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
    pub motes: crate::motes::MoteField,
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
    pub crossing: Crossing,
    /// The camera is with the Water Spirit Mother, far from Hero, who waits.
    away: bool,

    pub idle_time: f32,
    pub guide_pulse: f32,

    cam_target: [f32; 3],
    cam_vel: [f32; 3],
    cam_zoom: f32,
    cam_zoom_vel: f32,
    /// Jump straight to the camera goal on the next frame.
    cam_snap: bool,
    lead: [f32; 2],
    lead_vel: [f32; 2],
    post_cs_relax: f32,

    pub ambient_level: f32,
    pub prompt: InteractivePrompt,
    pub vfx_fades: VfxFades,
    pub hud_droplet: HudDropletState,
    /// Persistent exploration reveal mask (`0` = shrouded in fog, `255` = fully revealed) for the parchment map.
    pub map_fog: [u8; MAP_FOG_LEN],
    pub map_fog_version: u64,
    save_cd: f32,
}

impl Story {
    pub fn new() -> Self {
        let hy = terrain(RING_CENTER.0, RING_CENTER.1);
        let init_focus = [SANCTUARY_POOL.0, hy + 0.8, SANCTUARY_POOL.1 + 2.5];
        let mut s = Self {
            encounters: Encounters::new(),
            motes: crate::motes::MoteField::new(),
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
            crossing: Crossing::new(),
            away: false,
            idle_time: 0.0,
            guide_pulse: 0.0,
            cam_target: init_focus,
            cam_vel: [0.0; 3],
            cam_zoom: 0.12,
            cam_zoom_vel: 0.0,
            cam_snap: false,
            lead: [0.0, 0.0],
            lead_vel: [0.0, 0.0],
            post_cs_relax: 0.0,
            ambient_level: 0.85,
            prompt: InteractivePrompt {
                key: PromptKey::A,
                act: Act::Light,
                world_pos: [RING_CENTER.0, hy + 1.2, RING_CENTER.1],
                alpha: 0.0,
            },
            vfx_fades: VfxFades::default(),
            hud_droplet: HudDropletState::new(),
            map_fog: [0u8; MAP_FOG_LEN],
            map_fog_version: 1,
            save_cd: 1.5,
        };
        // Pre-reveal ONLY the immediate Central Sanctuary Hub clearing at start; all 3 wings & North Waterfall start veiled in mist!
        s.reveal_map_uv(0.475, 0.675, 0.145);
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
        self.cutscene.is_some() || self.holds_still() || self.encounters.grabbed_by.is_some()
    }

    /// Hero and all that lives in the valley stand still: over the open map, behind the clouds, and as long as the
    /// camera is somewhere else.
    pub fn holds_still(&self) -> bool {
        self.fast_travel_open || self.crossing.holds() || self.away
    }

    /// There is a map as soon as there is a lantern to travel to.
    pub fn can_open_map(&self) -> bool {
        self.lit_count() > 0 && !self.is_input_locked()
    }

    /// Whether A would take Hero to another place than the one where he stands.
    pub fn can_travel(&self) -> bool {
        self.lanterns_lit[self.fast_travel_cursor] && self.near_lit_lantern != Some(self.fast_travel_cursor)
    }

    /// The map opens on the lantern Hero most likely wants: from anywhere the one at the hub, from there the one
    /// he used last.
    fn open_map(&mut self, hero: &Hero) {
        let hub = world_spec().lanterns[0];
        let at_hub = (hero.x - hub.x).hypot(hero.z - hub.z) < AT_THE_HUB;
        let elsewhere = |i: &usize| self.lanterns_lit[*i] && self.near_lit_lantern != Some(*i) && !(at_hub && *i == 0);
        let lit = |i: &usize| self.lanterns_lit[*i];
        self.fast_travel_cursor = Some(0)
            .filter(elsewhere)
            .or(self.last_lantern.filter(elsewhere))
            .or_else(|| (0..LANTERN_COUNT).find(elsewhere))
            .or_else(|| (0..LANTERN_COUNT).find(lit))
            .unwrap_or(0);
        self.fast_travel_open = true;
        self.nav_cd = 0.0;
    }

    /// Back to the lantern lit or used last, behind clouds.
    pub fn return_to_checkpoint(&mut self) {
        if !self.crossing.holds() && !self.away {
            self.crossing.begin(Leap::Checkpoint);
        }
    }

    /// Hidden by the clouds, the view goes to its new place.
    fn leap(&mut self, to: Leap, hero: &mut Hero) {
        self.fast_travel_open = false;
        self.away = to == Leap::Mother;
        match to {
            Leap::Lantern(i) => {
                let l = world_spec().lanterns[i];
                hero.teleport_to_xyz(l.x + 1.2, l.y + 0.6, l.z + 1.2);
                self.last_lantern = Some(i);
                self.pending_lantern_save = true;
            }
            Leap::Checkpoint => {
                hero.paused = false;
                self.respawn_at_checkpoint(hero);
            }
            Leap::Mother => self.cutscene = Some(Self::mother_wakes()),
            Leap::Hero => self.cutscene = None,
        }
        self.post_cs_relax = 0.0;
        self.cam_snap = true;
    }

    fn mother_wakes() -> Cutscene {
        Cutscene {
            kind: CutsceneKind::WaterMotherAwakens,
            age: 0.0,
            duration: 3.0,
            focus: [SANCTUARY_POOL.0, 1.4, SANCTUARY_POOL.1],
            zoom: 0.25,
            golden_shift: [0.0, 0.0],
            chime_played: false,
        }
    }

    pub fn lit_count(&self) -> usize {
        self.lanterns_lit.iter().filter(|&&b| b).count()
    }

    /// Smoothly clear map fog around normalized parchment UV `(cu, cv)` within aspect-corrected radius `rad`.
    /// Returns `true` if any cell visibility increased (marks GPU fog mask dirty).
    pub fn reveal_map_uv(&mut self, cu: f32, cv: f32, rad: f32) -> bool {
        let aspect = MAP_FOG_W as f32 / MAP_FOG_H as f32; // ~1.78 (16:9 parchment)
        let inner = rad * 0.56;
        let outer = rad.max(0.02);
        let mut changed = false;
        for gy in 0..MAP_FOG_H {
            let v = (gy as f32 + 0.5) / MAP_FOG_H as f32;
            let dv = v - cv;
            for gx in 0..MAP_FOG_W {
                let u = (gx as f32 + 0.5) / MAP_FOG_W as f32;
                let du = (u - cu) * aspect * 0.56;
                let dist = du.hypot(dv);
                if dist < outer {
                    let vis = if dist <= inner {
                        1.0
                    } else {
                        let t = ((dist - inner) / (outer - inner)).clamp(0.0, 1.0);
                        1.0 - t * t * (3.0 - 2.0 * t)
                    };
                    let val = (vis * 255.0).round() as u8;
                    let idx = gy * MAP_FOG_W + gx;
                    if val > self.map_fog[idx] {
                        self.map_fog[idx] = val;
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.map_fog_version = self.map_fog_version.wrapping_add(1);
        }
        changed
    }

    /// Clear map fog around a 3D world position `(x, y, z)`.
    pub fn reveal_map_world(&mut self, x: f32, y: f32, z: f32, rad: f32) -> bool {
        let (u, v) = world_to_map_uv(x, y, z);
        self.reveal_map_uv(u, v, rad)
    }

    /// Query smoothed exploration visibility (`0.0` = unexplored mist, `1.0` = clearly revealed) at parchment UV `(u, v)`.
    pub fn map_visibility_at_uv(&self, u: f32, v: f32) -> f32 {
        let gx = ((u.clamp(0.0, 0.999) * MAP_FOG_W as f32) as usize).min(MAP_FOG_W - 1);
        let gy = ((v.clamp(0.0, 0.999) * MAP_FOG_H as f32) as usize).min(MAP_FOG_H - 1);
        self.map_fog[gy * MAP_FOG_W + gx] as f32 / 255.0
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
        save.set_world("v2_layout", LAYOUT);
        save.set_world("v2_opening", if self.opening_done { "1" } else { "0" });
        save.set_world("v2_hero_pos", format!("{:.3},{:.3},{:.3}", hero.x, hero.floor() + hero.height, hero.z));
        save.set_world("v2_unlocked_forms", hero.unlocked_forms.to_string());
        // Pack 32x18 fog exploration grid into compact 4-bit-per-cell hex string (`576` hex chars)
        let mut fog_hex = String::with_capacity(MAP_FOG_LEN);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &v in &self.map_fog {
            fog_hex.push(HEX[(v >> 4) as usize] as char);
        }
        save.set_world("v2_map_fog", fog_hex);
        self.encounters.write_to_save(save);
        self.motes.write_to_save(save);
    }

    pub fn restore_from_save(&mut self, save: &Save, hero: Option<&mut Hero>) {
        self.encounters.restore_from_save(save);
        self.hud_droplet.sync_count(self.encounters.rescued_count());
        let mask = save.ch1_lantern_mask;
        for i in 0..LANTERN_COUNT {
            if (mask & (1 << i)) != 0 {
                self.lanterns_lit[i] = true;
                self.lantern_glow[i] = 1.0;
                let (lu, lv) = MAP_LANTERN_UV[i];
                self.reveal_map_uv(lu, lv, 0.185);
            }
        }
        if let Some(hex) = save.get_world("v2_map_fog") {
            let bytes = hex.as_bytes();
            if bytes.len() == MAP_FOG_LEN {
                for (i, &ch) in bytes.iter().enumerate() {
                    let nib = match ch {
                        b'0'..=b'9' => ch - b'0',
                        b'a'..=b'f' => ch - b'a' + 10,
                        b'A'..=b'F' => ch - b'A' + 10,
                        _ => 0,
                    };
                    self.map_fog[i] = self.map_fog[i].max(nib * 17);
                }
                self.map_fog_version = self.map_fog_version.wrapping_add(1);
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
            self.motes.restore_from_save(save, h);
            h.unlocked_platforms = self.encounters.unlocked_platforms;
            if let Some(uf) = save.get_world("v2_unlocked_forms").and_then(|s| s.parse::<usize>().ok()) {
                h.unlocked_forms = uf.clamp(if self.encounters.water_mother_awakened { 2 } else { 1 }, 5);
                h.hud_brush_span = h.unlocked_forms as f32;
            } else if self.encounters.water_mother_awakened {
                h.unlocked_forms = h.unlocked_forms.max(2);
                h.hud_brush_span = h.unlocked_forms as f32;
            }
            if save.get_world("v2_layout") != Some(LAYOUT) {
                // Saved on an older map: that spot may lie outside today's lanes.
                if self.opening_done {
                    self.respawn_at_checkpoint(h);
                }
            } else if let Some(raw) = save.get_world("v2_hero_pos") {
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
        let ws = world_spec();

        // Nothing answers while the clouds close.
        if self.crossing.holds() {
            return true;
        }
        if self.fast_travel_open {
            if raw.pause_pressed || raw.fuse_pressed || raw.cycle_shape_pressed {
                self.fast_travel_open = false;
                play(Sfx::SwitchClick);
                return true;
            }
            // Held, the pad goes on from lantern to lantern.
            let push = raw.move_x.hypot(raw.move_y);
            self.nav_cd = if push > 0.45 { (self.nav_cd - dt).max(0.0) } else { 0.0 };
            if push > 0.45 && self.nav_cd <= 0.0 {
                let way = (raw.move_x / push, raw.move_y / push);
                if let Some(next) = lantern_towards(self.fast_travel_cursor, way, &self.lanterns_lit) {
                    self.fast_travel_cursor = next;
                    self.nav_cd = 0.30;
                    play(Sfx::SwitchClick);
                }
            }
            if raw.interact_pressed && self.can_travel() {
                self.crossing.begin(Leap::Lantern(self.fast_travel_cursor));
                play(Sfx::StandingStone);
            }
            return true;
        }

        if self.cutscene.is_some() {
            return true;
        }
        if hero.paused {
            return false;
        }

        if raw.cycle_shape_pressed && self.can_open_map() {
            self.open_map(hero);
            play(Sfx::SwitchClick);
            return true;
        }

        if raw.interact_pressed {
            // 1. Ignite nearby unlit Stone Lantern via A!
            if let Some(idx) = self.near_unlit_lantern {
                self.lanterns_lit[idx] = true;
                self.last_lantern = Some(idx);
                self.near_unlit_lantern = None;
                self.near_lit_lantern = Some(idx);
                self.pending_lantern_save = true;
                // Igniting a Stone Lantern sweeps away a wide canopy of mist around that landmark on the map!
                let (lu, lv) = MAP_LANTERN_UV[idx];
                self.reveal_map_uv(lu, lv, 0.185);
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
            // 2. Kick mountain log shortcuts, flip West seesaw wedge, clear twigs or open sluices via A!
            //    (Map fast travel uses Y/U from anywhere so jumping near a lit lantern never accidentally warps Hero.)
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
        if let Some(leap) = self.crossing.step(dt) {
            self.leap(leap, hero);
        }
        let rests = |story: &Self| story.holds_still() || hero.paused;
        if !rests(self) {
            if any_move {
                self.idle_time = 0.0;
            } else {
                self.idle_time += dt;
            }
            self.guide_pulse = (self.guide_pulse - dt * 0.55).max(0.0);
            if self.idle_time > 4.0 {
                self.guide_pulse = 0.75;
            }
        }

        // Advance active cutscene
        if let Some(mut cs) = self.cutscene.filter(|_| !rests(self) || (self.away && !self.crossing.holds())) {
            cs.age += dt;
            if !cs.chime_played && cs.age > 0.35 {
                cs.chime_played = true;
                if cs.kind == CutsceneKind::WaterMotherAwakens {
                    play(Sfx::LearnChord);
                } else if cs.kind == CutsceneKind::FinaleCleared {
                    play(Sfx::StageClear);
                }
            }
            if cs.age >= cs.duration && self.away {
                self.crossing.begin(Leap::Hero);
            } else if cs.age >= cs.duration {
                if cs.kind == CutsceneKind::Wake {
                    self.opening_done = true;
                }
                self.cutscene = None;
                self.cam_snap = cs.kind.is_hard_cut();
                self.post_cs_relax = if self.cam_snap { 0.0 } else { 1.0 };
            } else {
                self.cutscene = Some(cs);
            }
        }

        if rests(self) {
            if self.away {
                self.encounters.step_sanctuary(dt, (hero.x, hero.floor() + hero.height, hero.z));
            }
            self.hud_droplet.step(dt, self.encounters.rescued_count(), play);
            self.update_prompt_and_fades(dt, hero);
            self.update_camera_rig(dt, hero);
            return;
        }

        // Step world encounters (15 distinct sprites, 3 wings + hub + north waterfall, critters, mushrooms, rafts, boulder, water mother!)
        if self.cutscene.is_some() {
            // Beetles never ambush Hero while player input is locked by a cutscene.
            self.encounters.grab_grace = self.encounters.grab_grace.max(0.5);
        }
        let wind = env.wind(hero.x, hero.z);
        let ev = self.encounters.step(dt, hero, wind, play);
        self.encounters.stir(dt, hero, env);

        // Launch screen top-right flying water-droplet light orb whenever a sprite is rescued!
        if let Some((idx, world_pos)) = ev.sprite_rescued {
            let gold = self.encounters.sprites[idx].bonus_crown;
            self.hud_droplet.launch(world_pos, gold);
            env.tread.shock(world_pos[0], world_pos[2], 0.5, 2.4, 0.8);
        }
        self.hud_droplet.step(dt, self.encounters.rescued_count(), play);

        let ws = world_spec();
        if ev.water_mother_just_awakened {
            self.pending_lantern_save = true;
            env.water_flow = 0.85;
            if (self.cam_target[0] - SANCTUARY_POOL.0).hypot(self.cam_target[2] - SANCTUARY_POOL.1) > SWEEP {
                self.crossing.begin(Leap::Mother);
            } else {
                self.cutscene = Some(Self::mother_wakes());
            }
        } else if self.cutscene.is_none_or(|cs| cs.kind == CutsceneKind::PuzzleFocus(6) && ev.bud_just_bloomed.is_some()) {
            // Gentle causal focus cutscenes (exact fixed gameplay pitch, mild zoom only!). Each lasts until what it shows
            // is over; its last second leads back to Hero.
            if let Some((_, pos)) = ev.bud_just_bloomed {
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::PuzzleFocus(1),
                    age: 0.0,
                    duration: OPENS + 1.0,
                    focus: [pos[0], pos[1] + 0.75, pos[2]],
                    zoom: 0.28,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
            } else if ev.west_boulder_nearing {
                // Cut ahead of the boulder: it drops off the ledge into view and smashes the bramble.
                let (bx, bz) = ws.west_bramble_pos;
                self.cam_snap = true;
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::PuzzleFocus(2),
                    age: 0.0,
                    duration: 3.4,
                    focus: [bx - 3.6, terrain(bx - 3.6, bz) + 1.0, bz],
                    zoom: 0.0,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
            } else if ev.west_waterwheel_just_activated {
                // From the sluice to the wheel, with the dock that rises between them: the camera draws back a little.
                let (gate, wheel) = (ws.west_sluice_pos, ws.west_waterwheel_pos);
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::PuzzleFocus(3),
                    age: 0.0,
                    duration: self.encounters.works.dock_is_up_in() + 0.8,
                    focus: [(gate.0 + wheel.0) * 0.5, WHEEL_WATER_LEVEL + 1.1, (gate.1 + wheel.1) * 0.5 - 0.6],
                    zoom: -0.3,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
            } else if ev.nw_cage_just_smashed {
                let (cx, cz) = ws.nw_cage_pos;
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::PuzzleFocus(4),
                    age: 0.0,
                    duration: 1.5,
                    focus: [cx, terrain(cx, cz) + 1.0, cz],
                    zoom: 0.24,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
            } else if ev.nw_music_just_solved {
                let (mx, mz) = ws.nw_music_center;
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::PuzzleFocus(5),
                    age: 0.0,
                    duration: 1.5,
                    focus: [mx, terrain(mx, mz) + 1.2, mz],
                    zoom: 0.22,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
            } else if ev.nw_basin_fills {
                // The water rises in the bowl; a bud that is there hops in and blooms.
                let (bx, bz) = ws.nw_dry_basin_pos;
                self.cutscene = Some(Cutscene {
                    kind: CutsceneKind::PuzzleFocus(6),
                    age: 0.0,
                    duration: BASIN_FILLS + 1.6,
                    focus: [bx, terrain(bx, bz) + 0.9, bz],
                    zoom: 0.24,
                    golden_shift: [0.0, 0.0],
                    chime_played: false,
                });
            }
        }
        if self.motes.step(dt, hero, hero.time, play) {
            self.pending_lantern_save = true;
            if let Some(pos) = self.motes.upgrade_burst_pos {
                self.encounters.bursts.push(crate::encounters::Burst {
                    kind: crate::encounters::BurstKind::Chime,
                    pos,
                    age: 0.0,
                });
            }
        }
        if ev.sprite_rescued.is_some()
            || ev.bud_just_bloomed.is_some()
            || ev.west_bramble_just_smashed
            || ev.west_waterwheel_just_activated
            || ev.west_rings_just_completed
            || ev.nw_wall_just_smashed
            || ev.nw_cage_just_smashed
            || ev.nw_basin_just_filled
            || ev.nw_music_just_solved
            || ev.east_slalom_just_completed
            || ev.shortcut_unlocked
        {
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
        let sole = hero.floor() + hero.height;
        // Clear parchment map fog continuously wherever Hero explores in the valley!
        // Reaching a lookout at the end of a side lane sweeps the mist off a much wider stretch.
        let on_lookout = ws.lookouts.iter().any(|&(x, z)| (hero.x - x).hypot(hero.z - z) < LOOKOUT_REACH);
        let sight = if on_lookout { 0.21 } else { 0.115 };
        if self.reveal_map_world(hero.x, sole, hero.z, sight) {
            self.pending_lantern_save = true;
        }
        self.near_lit_lantern = None;
        self.near_unlit_lantern = None;
        for (i, l) in ws.lanterns.iter().enumerate() {
            let target_glow = if self.lanterns_lit[i] { 1.0 } else { 0.0 };
            if target_glow > 0.0 && self.lantern_glow[i] == 0.0 {
                env.tread.shock(l.x, l.z, 0.7, 4.0, 1.0);
            }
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

    /// Everything that answers to A and has not been used up, in the order A picks from.
    pub fn usables(&self) -> Vec<Usable> {
        let ws = world_spec();
        let enc = &self.encounters;
        let mut out = Vec::with_capacity(12);
        for (i, l) in ws.lanterns.iter().enumerate() {
            if !self.lanterns_lit[i] {
                out.push(Usable { pos: [l.x, l.y + 1.85, l.z], act: Act::Light, near: self.near_unlit_lantern == Some(i) });
            }
        }
        for (i, &(x, y, z)) in ws.east_shortcut_logs.iter().enumerate() {
            if !enc.east_log_kicked[i] {
                out.push(Usable { pos: [x, y + 1.4, z], act: Act::KickLog, near: enc.near_kick_log == Some(i) });
            }
        }
        for (used, near, (x, z), up, act) in [
            (enc.west_wedge_flipped, enc.near_west_wedge, ws.west_wedge_pos, 1.5, Act::TipLever),
            (enc.west_wheel_debris_cleared, enc.near_west_debris, ws.west_wheel_debris_pos, 1.35, Act::ClearTwigs),
            (enc.west_sluice_opened, enc.near_west_sluice, ws.west_sluice_pos, 1.45, Act::LiftSluice),
            (enc.nw_sluice_opened, enc.near_nw_sluice, ws.nw_sluice_pos, 1.45, Act::LiftSluice),
        ] {
            if !used {
                out.push(Usable { pos: [x, terrain(x, z) + up, z], act, near });
            }
        }
        out
    }

    fn update_prompt_and_fades(&mut self, dt: f32, hero: &Hero) {
        let damp = |cur: &mut f32, target: f32, speed: f32| {
            *cur += (target - *cur) * (1.0 - (-speed * dt).exp());
        };
        for i in 0..LANTERN_COUNT {
            let is_near = self.near_lit_lantern == Some(i) || self.near_unlit_lantern == Some(i);
            damp(&mut self.vfx_fades.lantern_near[i], if is_near { 1.0 } else { 0.0 }, 6.0);
            let want_beacon = !self.lanterns_lit[i];
            damp(&mut self.vfx_fades.lantern_beacon[i], if want_beacon { 1.0 } else { 0.0 }, 3.5);
        }
        damp(&mut self.vfx_fades.wayfinding, self.guide_pulse, 3.0);

        // A paper slip above what Hero can use right here
        let target = if self.is_input_locked() { None } else { self.usables().into_iter().find(|u| u.near) };
        if let Some(Usable { pos, act, .. }) = target {
            let snap = self.prompt.alpha < 0.05;
            self.prompt.key = PromptKey::A;
            self.prompt.act = act;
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
            let tail = if cs.kind.is_hard_cut() || self.away { 0.0 } else { smooth(cs.duration - 1.0, cs.duration, cs.age) };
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

        if std::mem::take(&mut self.cam_snap) {
            (self.cam_target, self.cam_vel) = (goal_target, [0.0; 3]);
            (self.cam_zoom, self.cam_zoom_vel) = (goal_zoom, 0.0);
        }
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

#[cfg(test)]
mod fog_tests {
    use super::*;
    use crate::world_spec::SPRITE_TOTAL;

    #[test]
    fn each_rescued_droplet_lands_one_note_higher() {
        let mut hud = HudDropletState::new();
        let mut heard = Vec::new();
        for rescued in 1..=SPRITE_TOTAL {
            hud.launch([0.0; 3], false);
            for _ in 0..60 {
                hud.step(1. / 60., rescued, &mut |s| heard.push(s));
            }
        }
        assert_eq!(heard, (0..SPRITE_TOTAL as u8).map(Sfx::Droplet).collect::<Vec<_>>());
    }

    #[test]
    fn map_fog_starts_shrouded_outside_hub_reveals_on_exploration_and_persists() {
        let mut hero = Hero::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        // 1. On fresh start, Hub Sanctuary Pool is revealed while East Summit, West Source & NW Ruins are shrouded in fog!
        let (hu, hv) = MAP_LANTERN_UV[0];
        let (eu, ev) = MAP_LANTERN_UV[2];
        let (wu, wv) = MAP_LANTERN_UV[3];
        let (nu, nv) = MAP_LANTERN_UV[4];
        assert!(story.map_visibility_at_uv(hu, hv) > 0.75, "Hub clearing must start revealed");
        assert!(story.map_visibility_at_uv(eu, ev) < 0.05, "East Snow Summit must start veiled in fog");
        assert!(story.map_visibility_at_uv(wu, wv) < 0.05, "West Creek Source must start veiled in fog");
        assert!(story.map_visibility_at_uv(nu, nv) < 0.05, "NW Silvergrass Ruins must start veiled in fog");

        // 2. Walking into West Creek reveals the West creek region on the parchment map while keeping NW & East foggy!
        let mut env = Environment::new();
        hero.teleport_to(-155.0, 12.0);
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        let (w_walk_u, w_walk_v) = world_to_map_uv(-155.0, hero.floor(), 12.0);
        assert!(story.map_visibility_at_uv(w_walk_u, w_walk_v) > 0.85, "Explored West trail must clear fog");
        assert!(story.map_visibility_at_uv(eu, ev) < 0.05, "Unvisited East Summit must remain veiled");

        // 3. Save round-trip persists exact explored fog mask cleanly!
        let mut save = Save::default();
        story.write_to_save(&hero, &mut save);
        let serialized = save.serialize_for_test();
        let mut reloaded = Save::default();
        reloaded.deserialize_for_test(&serialized);

        let mut story2 = Story::new();
        story2.restore_from_save(&reloaded, None);
        assert!(story2.map_visibility_at_uv(w_walk_u, w_walk_v) > 0.85, "Explored fog clearing must persist in Save");
        assert!(story2.map_visibility_at_uv(eu, ev) < 0.05, "Unexplored fog must remain shrouded after reload");
    }
}

#[cfg(test)]
mod travel_tests {
    use super::*;
    use crate::{go_on, left_for_hero, world_spec::SPRITE_GOAL};

    const DT: f32 = 1. / 60.;
    const MAP: ActionInput = ActionInput { cycle_shape_pressed: true, ..NOTHING };
    const A: ActionInput = ActionInput { interact_pressed: true, ..NOTHING };
    const NOTHING: ActionInput = ActionInput {
        move_x: 0.0,
        move_y: 0.0,
        jump_held: false,
        jump_pressed: false,
        interact_pressed: false,
        mold_pressed: false,
        fuse_pressed: false,
        cycle_shape_pressed: false,
        pause_pressed: false,
        restart_pressed: false,
        next_elem_pressed: false,
        prev_elem_pressed: false,
        sprint_held: false,
        sprint_pressed: false,
    };

    struct Play {
        hero: Hero,
        story: Story,
        env: Environment,
    }

    impl Play {
        /// Hero stands beside the lantern `at`, those of `lit` burn.
        fn beside(at: usize, lit: &[usize]) -> Self {
            let (mut hero, mut story) = (Hero::new(), Story::new());
            let l = world_spec().lanterns[at];
            hero.teleport_to_xyz(l.x + 1.2, l.y + 0.6, l.z + 1.2);
            story.skip_opening(&hero);
            for &i in lit {
                (story.lanterns_lit[i], story.lantern_glow[i]) = (true, 1.0);
            }
            let mut play = Self { hero, story, env: Environment::new() };
            play.tick(NOTHING);
            play
        }

        /// One round of the main loop.
        fn tick(&mut self, input: ActionInput) {
            let action = left_for_hero(DT, input, &mut self.hero, &mut self.story, &mut |_| {});
            go_on(DT, &mut self.hero, &mut self.env, &self.story, action, |_| {});
            self.story.step(DT, &mut self.hero, &mut self.env, false, None, &mut |_| {});
        }

        fn camera_away(&self) -> f32 {
            let [x, _, z] = self.story.cam_target;
            (x - self.hero.x).hypot(z - self.hero.z)
        }
    }

    #[test]
    fn hero_travels_out_of_sight_and_the_camera_is_there_before_him() {
        let mut play = Play::beside(4, &[0, 4]);
        play.tick(MAP);
        assert!(play.story.fast_travel_open && play.story.fast_travel_cursor == 0, "the map suggests the hub");
        play.tick(A);
        // The new place takes its time to come in.
        play.story.crossing.ready = false;
        let from = (play.hero.x, play.hero.z);
        for _ in 0..60 {
            assert!((play.hero.x, play.hero.z) == from || play.story.crossing.is_closed(), "he leaves in full view");
            play.tick(ActionInput { move_x: 1.0, jump_pressed: true, ..NOTHING });
        }
        let hub = world_spec().lanterns[0];
        assert!((play.hero.x - hub.x).hypot(play.hero.z - hub.z) < 2.0 && !play.story.fast_travel_open);
        assert!(play.story.crossing.is_closed() && play.story.is_input_locked(), "the land is not there yet");
        assert!(play.camera_away() < 1.5, "{}", play.camera_away());
        play.story.crossing.ready = true;
        play.tick(NOTHING);
        play.tick(NOTHING);
        assert!(!play.story.crossing.is_closed() && !play.story.is_input_locked(), "he may go on while the clouds part");
        assert_eq!(play.story.last_lantern, Some(0));
        // From the hub the map suggests the way back.
        for _ in 0..60 {
            play.tick(NOTHING);
        }
        play.tick(MAP);
        assert_eq!(play.story.fast_travel_cursor, 4);
    }

    #[test]
    fn the_valley_waits_while_the_map_is_open_and_during_a_pause() {
        let mut play = Play::beside(3, &[0, 3]);
        play.story.encounters.water_mother_awakened = true;
        play.story.encounters.west_rings_active = true;
        play.story.encounters.west_rings_timer = 20.0;
        let left = |play: &Play| play.story.encounters.west_rings_timer;
        play.tick(MAP);
        let before = (left(&play), play.hero.x, play.hero.z);
        for _ in 0..30 {
            play.tick(ActionInput { move_y: 1.0, ..NOTHING });
        }
        assert!(play.story.fast_travel_open);
        assert_eq!((left(&play), play.hero.x, play.hero.z), before);
        // Start closes the map, and only that.
        let start = ActionInput { pause_pressed: true, ..NOTHING };
        play.tick(start);
        assert!(!play.story.fast_travel_open && !play.hero.paused);
        play.tick(start);
        assert!(play.hero.paused);
        let before = left(&play);
        for input in [NOTHING, MAP, A, NOTHING] {
            play.tick(input);
        }
        assert!(play.hero.paused && !play.story.fast_travel_open);
        assert_eq!(left(&play), before, "the rings do not run out during a pause");
        play.tick(start);
        play.tick(NOTHING);
        assert!(!play.hero.paused && left(&play) < before);
    }

    #[test]
    fn the_mother_wakes_wherever_hero_finds_the_last_droplet() {
        // On the summit, far from the pool, and right beside it
        for (at, far) in [(2, true), (0, false)] {
            let mut play = Play::beside(at, &[at]);
            for sprite in &mut play.story.encounters.sprites[..SPRITE_GOAL] {
                sprite.rescued = true;
            }
            let stood = (play.hero.x, play.hero.z);
            let pool = |play: &Play| (play.story.cam_target[0] - SANCTUARY_POOL.0).hypot(play.story.cam_target[2] - SANCTUARY_POOL.1);
            let (mut seen, mut clouds, mut saved, mut waits) = (0, 0, false, None);
            for _ in 0..60 * 8 {
                play.tick(NOTHING);
                if play.story.holds_still() {
                    let here = (play.hero.x, play.hero.z);
                    assert_eq!(*waits.get_or_insert(here), here, "Hero moves out of sight");
                }
                clouds += play.story.crossing.is_closed() as usize;
                let shown = play.story.cutscene.is_some_and(|cs| cs.kind == CutsceneKind::WaterMotherAwakens);
                if shown && play.story.crossing.cover() == 0.0 && pool(&play) < 6.0 {
                    seen += 1;
                    if !saved {
                        // Whoever stops playing right now finds everything done.
                        saved = true;
                        let mut save = Save::default();
                        play.story.write_to_save(&play.hero, &mut save);
                        let (mut story, mut hero) = (Story::new(), Hero::new());
                        story.restore_from_save(&save, Some(&mut hero));
                        assert!(story.encounters.water_mother_awakened && hero.unlocked_forms >= 2 && !story.is_input_locked());
                        assert!((hero.x - play.hero.x).hypot(hero.z - play.hero.z) < 0.1);
                    }
                }
            }
            assert!(seen > 60, "she was in the picture for {seen} ticks only");
            assert_eq!(clouds > 0, far, "the camera sweeps there only if it is near");
            assert!(play.story.encounters.water_mother_awakened && !play.story.is_input_locked());
            // The ice of the summit lets him slide a little.
            assert!((play.hero.x - stood.0).hypot(play.hero.z - stood.1) < 2.0);
            assert!(play.hero.unlocked_forms >= 2 && play.hero.form == crate::sim::Form::Water);
            assert!(play.camera_away() < 2.5, "{}", play.camera_away());
        }
    }
}
