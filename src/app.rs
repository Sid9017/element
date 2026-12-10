//! Top-level application state machine: Playable Title, Stage Select, Playing, Pause, and Store Art capture.

use crate::gfx::viewport;
use crate::input::{Button, Controls};
use crate::save::Save;
use crate::sound::{Sfx, Sounds};
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    StageSelect,
    Playing,
    Icon,
    Cover,
}

pub struct App {
    pub screen: Screen,
    pub save: Save,
    pub sounds: Option<Sounds>,
    pub world: Option<World>,
    pub paused: bool,
    pub pause_cursor: usize,
    pub stage_cursor: usize,
    pub time: f32,
    // Playable Title meadow hero state (relative to center x)
    pub title_player_x: f32,
    pub title_player_y: f32,
    pub title_player_vy: f32,
    pub title_facing: f32,
    pub title_sound_cd: f32,
}

impl App {
    pub fn new(save: Save, audio: bool) -> Self {
        let sounds = if audio { Some(Sounds::new(save.muted)) } else { None };
        let stage_cursor = save.unlocked_stage;
        Self {
            screen: Screen::Title,
            save,
            sounds,
            world: None,
            paused: false,
            pause_cursor: 0,
            stage_cursor,
            time: 0.0,
            title_player_x: 0.0,
            title_player_y: 0.0,
            title_player_vy: 0.0,
            title_facing: 1.0,
            title_sound_cd: 0.0,
        }
    }

    pub fn play_sfx(&self, sfx: Sfx) {
        if let Some(ref s) = self.sounds {
            s.play(sfx);
        }
    }

    pub fn start_stage(&mut self, idx: usize) {
        let idx = idx.min(5);
        self.world = Some(World::new(idx));
        self.screen = Screen::Playing;
        self.paused = false;
        self.pause_cursor = 0;
        self.stage_cursor = idx;
        self.play_sfx(Sfx::LearnChord);
    }

    fn toggle_mute(&mut self) {
        self.save.muted = !self.save.muted;
        if let Some(ref mut s) = self.sounds {
            s.muted = self.save.muted;
        }
        self.save.store();
        self.play_sfx(Sfx::SwitchClick);
    }

    pub fn update(&mut self, dt: f32, controls: &Controls) {
        self.time += dt;
        match self.screen {
            Screen::Icon | Screen::Cover => {}
            Screen::Title => self.update_title(dt, controls),
            Screen::StageSelect => self.update_stage_select(controls),
            Screen::Playing => self.update_playing(dt, controls),
        }
    }

    fn update_title(&mut self, dt: f32, controls: &Controls) {
        let v = viewport();
        let half_w = v.virtual_w * 0.5;
        self.title_sound_cd = (self.title_sound_cd - dt).max(0.0);

        let mx = controls.move_x();
        if mx.abs() > 0.08 {
            self.title_facing = mx.signum();
            self.title_player_x += mx * 240.0 * dt;
        }
        self.title_player_x = self.title_player_x.clamp(-half_w + 26.0, half_w - 26.0);

        // Jump in the title meadow!
        if controls.pressed(Button::A) && self.title_player_y >= -0.5 {
            self.title_player_vy = -410.0;
            self.play_sfx(Sfx::Jump);
        }
        self.title_player_vy += 960.0 * dt;
        self.title_player_y += self.title_player_vy * dt;
        if self.title_player_y > 0.0 {
            self.title_player_y = 0.0;
            self.title_player_vy = 0.0;
        }

        // Bump overhead floating sound bubble to toggle audio
        if self.title_sound_cd <= 0.0 && self.title_player_x.abs() < 34.0 && self.title_player_y < -62.0 {
            self.title_sound_cd = 0.6;
            self.title_player_vy = 120.0;
            self.toggle_mute();
        }

        // Roll into right Play arch (`▶`) or press Start to start immediately
        let right_portal_x = half_w * 0.64;
        let left_portal_x = -half_w * 0.64;
        if self.title_player_x > right_portal_x - 24.0 || controls.pressed(Button::Start) {
            self.title_player_x = 0.0;
            self.title_player_y = 0.0;
            let stage = self.save.unlocked_stage;
            self.start_stage(stage);
            return;
        }
        if self.title_player_x < left_portal_x + 24.0 || controls.pressed(Button::Select) {
            self.title_player_x = 0.0;
            self.title_player_y = 0.0;
            self.screen = Screen::StageSelect;
            self.play_sfx(Sfx::SwitchElem);
        }
    }

    fn update_stage_select(&mut self, controls: &Controls) {
        if controls.nav(Button::Left) && self.stage_cursor > 0 {
            self.stage_cursor -= 1;
            self.play_sfx(Sfx::SwitchElem);
        }
        if controls.nav(Button::Right) && self.stage_cursor < 5 {
            self.stage_cursor += 1;
            self.play_sfx(Sfx::SwitchElem);
        }
        if controls.pressed(Button::A) || controls.pressed(Button::Start) {
            if self.stage_cursor <= self.save.unlocked_stage {
                let target = self.stage_cursor;
                self.start_stage(target);
            } else {
                self.play_sfx(Sfx::EarthThud);
            }
        } else if controls.pressed(Button::B) {
            self.screen = Screen::Title;
            self.play_sfx(Sfx::SwitchElem);
        }
    }

    fn update_playing(&mut self, dt: f32, controls: &Controls) {
        let action = controls.sample_action();

        // Pause menu handling
        if self.paused {
            if action.pause_pressed || controls.pressed(Button::B) {
                self.paused = false;
                self.play_sfx(Sfx::SwitchElem);
                return;
            }
            if controls.nav(Button::Left) && self.pause_cursor > 0 {
                self.pause_cursor -= 1;
                self.play_sfx(Sfx::SwitchElem);
            }
            if controls.nav(Button::Right) && self.pause_cursor < 3 {
                self.pause_cursor += 1;
                self.play_sfx(Sfx::SwitchElem);
            }
            if controls.pressed(Button::A) {
                match self.pause_cursor {
                    0 => {
                        self.paused = false;
                        self.play_sfx(Sfx::SwitchElem);
                    }
                    1 => {
                        let idx = self.world.as_ref().map_or(0, |w| w.level.index);
                        self.start_stage(idx);
                    }
                    2 => {
                        self.paused = false;
                        self.screen = Screen::StageSelect;
                        self.play_sfx(Sfx::SwitchElem);
                    }
                    _ => self.toggle_mute(),
                }
            }
            return;
        }

        if action.pause_pressed {
            self.paused = true;
            self.pause_cursor = 0;
            self.play_sfx(Sfx::SwitchElem);
            return;
        }
        if action.restart_pressed {
            let idx = self.world.as_ref().map_or(0, |w| w.level.index);
            self.start_stage(idx);
            return;
        }

        let mut advance_next = None;
        let mut sfx_events = Vec::new();
        let mut just_cleared = None;

        if let Some(ref mut w) = self.world {
            let was_cleared = w.cleared;
            w.update(dt, action);
            sfx_events = w.take_events();
            if w.cleared && !was_cleared {
                just_cleared = Some((w.level.index, w.rescued_count()));
            }
            if w.cleared && w.clear_timer > 0.7 && (controls.pressed(Button::A) || controls.pressed(Button::Start)) {
                advance_next = Some(w.level.index + 1);
            }
        }

        for sfx in sfx_events {
            self.play_sfx(sfx);
        }
        if let Some((idx, rescued)) = just_cleared {
            self.save.mark_cleared(idx, rescued);
        }
        if let Some(next_idx) = advance_next {
            if next_idx < 6 {
                self.start_stage(next_idx);
            } else {
                self.screen = Screen::Title;
                self.title_player_x = 0.0;
                self.play_sfx(Sfx::StageClear);
            }
        }
    }
}
