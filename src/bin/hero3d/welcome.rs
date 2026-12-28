//! Title / Welcome screen (flat minimalist `ELEMENTS` logo over V3 four-element hand-painted key art)
//! and pure-white loading screen featuring the real 3D Hero walking in place, hopping playfully, and
//! morphing every 3.0 seconds through Origin -> Water -> Fire -> Wind -> Earth.

use crate::{
    actor::Actor,
    assets,
    input::{Button, Controls},
    sim::{Form, Hero, SCALE},
    sound::Sfx,
};
use raylib_sys::{self as rl, Camera3D, CameraProjection, Color, Rectangle, Texture2D, Vector2 as V2, Vector3 as V3};
use std::f32::consts::TAU;

/// Seconds spent fading from the welcome screen to pure white (and from white into the valley).
pub const WHITE_FADE_SECS: f32 = 0.45;
/// Exact form-switch cadence on the white loading screen (3.0 s per form).
pub const FORM_CYCLE_SECS: f32 = 3.0;
/// Exact 5-form showcase order requested: 原型 / 水 / 火 / 气 / 土.
pub const LOADING_FORMS: [Form; 5] = [
    Form::Ink,   // 原型
    Form::Water, // 水
    Form::Fire,  // 火
    Form::Wind,  // 气
    Form::Earth, // 土
];
/// Minimum white-screen display duration when entering gameplay so players smoothly see the
/// walking/jumping Hero and at least the first form morph even on fast desktop hardware.
pub const MIN_LOADING_SHOWCASE_SECS: f32 = 3.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    NewJourney, // 新的旅程
    Continue,   // 继续冒险
    Memories,   // 回溯记忆
    Settings,   // 设置
}

impl Choice {
    const ALL: [Self; 4] = [Self::NewJourney, Self::Continue, Self::Memories, Self::Settings];

    fn from_index(idx: usize) -> Self {
        Self::ALL[idx.min(Self::ALL.len() - 1)]
    }
}

/// Immediate outcome of stepping [`WelcomeScreen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeEvent {
    None,
    /// User toggled BGM on/off or changed BGM volume in Settings.
    SettingsChanged,
    /// User confirmed NewJourney / Continue / Memories and the pure-white transition completed.
    Confirmed(Choice),
}

/// Immediate outcome of stepping [`SettingsMenu`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsEvent {
    None,
    Changed,
    Closed,
}

/// Minimalist shared audio Settings overlay (`背景音乐` checkbox + `音乐音量` slider + `返回`),
/// used from both the Welcome Screen and the In-Game Pause Menu.
#[derive(Default)]
pub struct SettingsMenu {
    pub selected: usize,
    cursor_pos: f32,
    slider_pos: f32,
    time: f32,
}

impl SettingsMenu {
    const ROW_COUNT: usize = 3; // 0: 背景音乐, 1: 音乐音量, 2: 返回

    pub fn open(&mut self, bgm_volume: f32) {
        self.selected = 0;
        self.cursor_pos = 0.0;
        self.slider_pos = bgm_volume.clamp(0.0, 1.0);
        self.time = 0.0;
    }

    pub fn snap_for_shot(&mut self, selected: usize, bgm_volume: f32) {
        self.selected = selected.min(Self::ROW_COUNT - 1);
        self.cursor_pos = self.selected as f32;
        self.slider_pos = bgm_volume.clamp(0.0, 1.0);
        self.time = 0.35;
    }

    pub fn step(
        &mut self,
        dt: f32,
        controls: &Controls,
        bgm_enabled: &mut bool,
        bgm_volume: &mut f32,
        play: &mut impl FnMut(Sfx),
    ) -> SettingsEvent {
        self.time += dt;
        let k = 1.0 - (-16.0 * dt).exp();
        self.cursor_pos += (self.selected as f32 - self.cursor_pos) * k;
        self.slider_pos += (bgm_volume.clamp(0.0, 1.0) - self.slider_pos) * k;

        if controls.cancel_pressed() || controls.pause_pressed() {
            play(Sfx::SwitchClick);
            return SettingsEvent::Closed;
        }
        if controls.nav(Button::Up) {
            self.selected = (self.selected + Self::ROW_COUNT - 1) % Self::ROW_COUNT;
            play(Sfx::SwitchClick);
            return SettingsEvent::None;
        }
        if controls.nav(Button::Down) {
            self.selected = (self.selected + 1) % Self::ROW_COUNT;
            play(Sfx::SwitchClick);
            return SettingsEvent::None;
        }

        match self.selected {
            0 => {
                if controls.confirm_pressed() || controls.nav(Button::Left) || controls.nav(Button::Right) {
                    *bgm_enabled = !*bgm_enabled;
                    play(Sfx::SwitchClick);
                    return SettingsEvent::Changed;
                }
            }
            1 => {
                let step = if controls.nav(Button::Left) {
                    -1.0_f32
                } else if controls.nav(Button::Right) {
                    1.0_f32
                } else {
                    0.0
                };
                if step != 0.0 {
                    let next = ((*bgm_volume * 20.0).round() + step).clamp(0.0, 20.0) / 20.0;
                    if (next - *bgm_volume).abs() > 1e-4 {
                        *bgm_volume = next;
                        play(Sfx::SwitchClick);
                        return SettingsEvent::Changed;
                    }
                }
            }
            _ => {
                if controls.confirm_pressed() {
                    play(Sfx::SwitchClick);
                    return SettingsEvent::Closed;
                }
            }
        }
        SettingsEvent::None
    }

    pub fn draw(
        &self,
        settings_sheet: Texture2D,
        bgm_enabled: bool,
        bgm_volume: f32,
        vw: f32,
        vh: f32,
        appear: f32,
    ) {
        let a = appear.clamp(0.0, 1.0);
        if a <= 0.005 {
            return;
        }
        let ui_scale = (vh / 720.0).min(vw / 820.0).clamp(0.62, 1.35);
        let cx = vw * 0.5;
        let cy = vh * 0.50;

        let title_y = cy - 118.0 * ui_scale;
        let row_ys = [
            cy - 34.0 * ui_scale,
            cy + 28.0 * ui_scale,
            cy + 102.0 * ui_scale,
        ];

        // Smoothly interpolate highlight vertical position and ribbon style across all 3 rows.
        let pos = self.cursor_pos.clamp(0.0, 2.0);
        let active_y = if pos <= 1.0 {
            row_ys[0] + (row_ys[1] - row_ys[0]) * pos
        } else {
            row_ys[1] + (row_ys[2] - row_ys[1]) * (pos - 1.0)
        };
        let back_blend = (pos - 1.0).clamp(0.0, 1.0);
        let band_w = (368.0 * (1.0 - back_blend) + 224.0 * back_blend) * ui_scale;
        let band_h = (42.0 * (1.0 - back_blend) + 34.0 * back_blend) * ui_scale;
        draw_settings_highlight_band(cx, active_y, band_w, band_h, ui_scale, self.time, back_blend, a);

        // Minimalist title ("设置") + delicate tapering hairline divider with center diamond.
        if settings_sheet.id > 0 {
            let cell_w = settings_sheet.width as f32 * 0.5;
            let cell_h = settings_sheet.height as f32 / 4.0;
            let title_w = 196.0 * ui_scale;
            let title_h = title_w * (cell_h / cell_w.max(1.0));
            unsafe {
                rl::DrawTexturePro(
                    settings_sheet,
                    Rectangle { x: cell_w, y: 0.0, width: cell_w, height: cell_h },
                    Rectangle { x: cx - title_w * 0.5, y: title_y - title_h * 0.5, width: title_w, height: title_h },
                    V2::new(0.0, 0.0),
                    0.0,
                    Color::new(255, 255, 255, (250.0 * a).round() as u8),
                );
            }

            // Hairline divider beneath title
            let div_y = title_y + 34.0 * ui_scale;
            let div_w = (296.0 * ui_scale).round() as i32;
            let div_h = (1.2 * ui_scale).round().max(1.0) as i32;
            let div_x = (cx - div_w as f32 * 0.5).round() as i32;
            let clear = Color::new(255, 254, 248, 0);
            let hair = Color::new(255, 254, 248, (118.0 * a).round() as u8);
            unsafe {
                rl::DrawRectangleGradientH(div_x, div_y.round() as i32, div_w / 2, div_h, clear, hair);
                rl::DrawRectangleGradientH(div_x + div_w / 2, div_y.round() as i32, div_w - div_w / 2, div_h, hair, clear);
            }
            draw_diamond(cx, div_y + 0.5 * ui_scale, 2.8 * ui_scale, Color::new(255, 254, 248, (185.0 * a).round() as u8));

            // Row 0 & Row 1 left-aligned labels ("背景音乐", "音乐音量") + Row 2 centered ("返回")
            let label_w = 172.0 * ui_scale;
            let label_h = label_w * (cell_h / cell_w.max(1.0));
            let label_cx = cx - 86.0 * ui_scale;
            for (row_idx, tex_row) in [(0usize, 1usize), (1usize, 2usize)] {
                let y = row_ys[row_idx];
                let is_sel = self.selected == row_idx;
                let src_x = if is_sel { cell_w } else { 0.0 };
                let dim = if row_idx == 1 && !bgm_enabled { 0.52 } else { 1.0 };
                let alpha = ((if is_sel { 255.0 } else { 216.0 }) * dim * a).round() as u8;
                unsafe {
                    rl::DrawTexturePro(
                        settings_sheet,
                        Rectangle { x: src_x, y: tex_row as f32 * cell_h, width: cell_w, height: cell_h },
                        Rectangle { x: label_cx - label_w * 0.5, y: y - label_h * 0.5, width: label_w, height: label_h },
                        V2::new(0.0, 0.0),
                        0.0,
                        Color::new(255, 255, 255, alpha),
                    );
                }
            }

            // Row 2: centered "返回"
            let is_back_sel = self.selected == 2;
            let back_w = 176.0 * ui_scale;
            let back_h = back_w * (cell_h / cell_w.max(1.0));
            let back_alpha = ((if is_back_sel { 255.0 } else { 216.0 }) * a).round() as u8;
            unsafe {
                rl::DrawTexturePro(
                    settings_sheet,
                    Rectangle { x: if is_back_sel { cell_w } else { 0.0 }, y: 3.0 * cell_h, width: cell_w, height: cell_h },
                    Rectangle { x: cx - back_w * 0.5, y: row_ys[2] - back_h * 0.5, width: back_w, height: back_h },
                    V2::new(0.0, 0.0),
                    0.0,
                    Color::new(255, 255, 255, back_alpha),
                );
            }
        }

        // Right-aligned minimalist vector controls (aligned to x_right = cx + 146 * ui_scale).
        let x_right = cx + 146.0 * ui_scale;

        // 1. Row 0: Minimalist checkbox with crisp vector checkmark (`✓`)
        let box_sz = 22.0 * ui_scale;
        let box_cx = x_right - box_sz * 0.5;
        let box_cy = row_ys[0];
        let box_rect = Rectangle {
            x: box_cx - box_sz * 0.5,
            y: box_cy - box_sz * 0.5,
            width: box_sz,
            height: box_sz,
        };
        let row0_sel = self.selected == 0;
        let border_a = (if bgm_enabled || row0_sel { 242.0 } else { 155.0 } * a).round() as u8;
        let fill_a = (if bgm_enabled { if row0_sel { 48.0 } else { 32.0 } } else { 10.0 } * a).round() as u8;
        unsafe {
            rl::DrawRectangleRounded(box_rect, 0.24, 6, Color::new(255, 254, 248, fill_a));
            rl::DrawRectangleRoundedLinesEx(
                box_rect,
                0.24,
                6,
                (1.85 * ui_scale).max(1.2),
                Color::new(255, 254, 248, border_a),
            );
        }
        if bgm_enabled {
            let p0 = V2::new(box_cx - box_sz * 0.24, box_cy + box_sz * 0.02);
            let p1 = V2::new(box_cx - box_sz * 0.05, box_cy + box_sz * 0.22);
            let p2 = V2::new(box_cx + box_sz * 0.27, box_cy - box_sz * 0.21);
            let stroke = (2.4 * ui_scale).max(1.6);
            let chk_col = Color::new(255, 254, 246, (255.0 * a).round() as u8);
            unsafe {
                rl::DrawLineEx(p0, p1, stroke, chk_col);
                rl::DrawLineEx(p1, p2, stroke, chk_col);
                rl::DrawCircleV(p1, stroke * 0.48, chk_col);
                rl::DrawCircleV(p0, stroke * 0.42, chk_col);
                rl::DrawCircleV(p2, stroke * 0.42, chk_col);
            }
        }

        // 2. Row 1: Minimalist horizontal volume slider with flat diamond thumb
        let track_x0 = cx + 8.0 * ui_scale;
        let track_x1 = x_right;
        let track_y = row_ys[1];
        let vol_u = self.slider_pos.clamp(0.0, 1.0);
        let thumb_x = track_x0 + (track_x1 - track_x0) * vol_u;
        let row1_sel = self.selected == 1;
        let en_mul = if bgm_enabled { 1.0 } else { 0.42 };
        let track_h = (2.4 * ui_scale).max(1.5);
        let fill_h = (3.0 * ui_scale).max(2.0);
        let track_col = Color::new(255, 254, 248, (76.0 * en_mul * a).round() as u8);
        let fill_col = Color::new(
            255,
            254,
            246,
            ((if row1_sel { 248.0 } else { 208.0 }) * en_mul * a).round() as u8,
        );
        unsafe {
            rl::DrawLineEx(V2::new(track_x0, track_y), V2::new(track_x1, track_y), track_h, track_col);
            rl::DrawCircleV(V2::new(track_x0, track_y), track_h * 0.5, track_col);
            rl::DrawCircleV(V2::new(track_x1, track_y), track_h * 0.5, track_col);
            if vol_u > 0.004 {
                rl::DrawLineEx(V2::new(track_x0, track_y), V2::new(thumb_x, track_y), fill_h, fill_col);
                rl::DrawCircleV(V2::new(track_x0, track_y), fill_h * 0.5, fill_col);
            }
        }
        let pulse = if row1_sel { 1.0 + 0.08 * (self.time * 3.4).sin() } else { 1.0 };
        let thumb_r = (if row1_sel { 6.3 } else { 4.9 }) * ui_scale * pulse;
        if row1_sel && bgm_enabled {
            unsafe {
                rl::DrawCircleV(
                    V2::new(thumb_x, track_y),
                    thumb_r * 1.85,
                    Color::new(255, 253, 242, (42.0 * a).round() as u8),
                );
            }
        }
        draw_diamond(
            thumb_x,
            track_y,
            thumb_r,
            Color::new(255, 254, 248, ((if row1_sel { 255.0 } else { 228.0 }) * en_mul * a).round() as u8),
        );
        let _ = bgm_volume;
    }
}

pub struct WelcomeAssets {
    bg: Texture2D,
    logo: Texture2D,
    menu: Texture2D,
    settings: Texture2D,
}

impl WelcomeAssets {
    pub fn load() -> Self {
        let mut pics = assets::Pictures::read(&[
            "ui/welcome_bg.png",
            "ui/welcome_logo.png",
            "ui/welcome_menu.png",
            "ui/settings_ui.png",
        ]);
        Self {
            bg: pics.texture("ui/welcome_bg.png", false, true),
            logo: pics.texture("ui/welcome_logo.png", false, true),
            menu: pics.texture("ui/welcome_menu.png", false, true),
            settings: pics.texture("ui/settings_ui.png", false, true),
        }
    }
}

impl Drop for WelcomeAssets {
    fn drop(&mut self) {
        unsafe {
            for t in [self.bg, self.logo, self.menu, self.settings] {
                if t.id > 0 {
                    rl::UnloadTexture(t);
                }
            }
        }
    }
}

pub struct WelcomeScreen {
    pub selected: usize,
    pub has_save: bool,
    cursor_pos: f32,
    time: f32,
    pub confirmed: Option<Choice>,
    pub fade_to_white: f32,
    pub settings_open: bool,
    pub settings: SettingsMenu,
    settings_fade: f32,
}

impl WelcomeScreen {
    pub fn new(has_save: bool) -> Self {
        let selected = if has_save { 1 } else { 0 };
        Self {
            selected,
            has_save,
            cursor_pos: selected as f32,
            time: 0.0,
            confirmed: None,
            fade_to_white: 0.0,
            settings_open: false,
            settings: SettingsMenu::default(),
            settings_fade: 0.0,
        }
    }

    pub fn open_settings_for_shot(&mut self, selected: usize, bgm_volume: f32) {
        self.settings_open = true;
        self.settings_fade = 1.0;
        self.settings.snap_for_shot(selected, bgm_volume);
    }

    #[cfg(not(target_os = "emscripten"))]
    pub fn reset_after_memories(&mut self, has_save: bool) {
        self.has_save = has_save;
        self.confirmed = None;
        self.fade_to_white = 0.0;
    }

    /// Advance welcome screen input, inline Settings overlay, and fade-to-white transition.
    pub fn step(
        &mut self,
        dt: f32,
        controls: &Controls,
        bgm_enabled: &mut bool,
        bgm_volume: &mut f32,
        play: &mut impl FnMut(Sfx),
    ) -> WelcomeEvent {
        self.time += dt;
        let k = 1.0 - (-16.0 * dt).exp();
        self.cursor_pos += (self.selected as f32 - self.cursor_pos) * k;
        let sf_goal = if self.settings_open { 1.0 } else { 0.0 };
        self.settings_fade += (sf_goal - self.settings_fade) * (1.0 - (-14.0 * dt).exp());
        if self.settings_fade < 0.005 && !self.settings_open {
            self.settings_fade = 0.0;
        }

        if let Some(choice) = self.confirmed {
            self.fade_to_white = (self.fade_to_white + dt / WHITE_FADE_SECS).min(1.0);
            return if self.fade_to_white >= 1.0 {
                WelcomeEvent::Confirmed(choice)
            } else {
                WelcomeEvent::None
            };
        }

        if self.settings_open {
            return match self.settings.step(dt, controls, bgm_enabled, bgm_volume, play) {
                SettingsEvent::Changed => WelcomeEvent::SettingsChanged,
                SettingsEvent::Closed => {
                    self.settings_open = false;
                    WelcomeEvent::None
                }
                SettingsEvent::None => WelcomeEvent::None,
            };
        }

        if controls.nav(Button::Up) {
            self.selected = (self.selected + Choice::ALL.len() - 1) % Choice::ALL.len();
            play(Sfx::SwitchClick);
        } else if controls.nav(Button::Down) {
            self.selected = (self.selected + 1) % Choice::ALL.len();
            play(Sfx::SwitchClick);
        } else if controls.confirm_pressed() || controls.pressed(Button::Start) {
            let pick = Choice::from_index(self.selected);
            if pick == Choice::Settings {
                self.settings_open = true;
                self.settings.open(*bgm_volume);
                play(Sfx::SwitchClick);
            } else {
                self.confirmed = Some(pick);
                play(Sfx::UiConfirm);
            }
        }
        WelcomeEvent::None
    }

    pub fn draw(&self, assets: &WelcomeAssets, bgm_enabled: bool, bgm_volume: f32, vw: f32, vh: f32) {
        unsafe {
            rl::ClearBackground(Color::new(220, 232, 240, 255));
        }
        // 1. Cover-scaled pure hand-painted V3 four-element panorama.
        // Anchored slightly toward left-center (0.46) so even on 4:3 R36MAX2 (640x480) and 1:1 (720x720)
        // screens, the tiny Hero on the lower-left cliff, volcano, earth arch, and waterfalls all frame cleanly.
        if assets.bg.id > 0 {
            let tw = assets.bg.width as f32;
            let th = assets.bg.height as f32;
            let scale = (vw / tw).max(vh / th);
            let src_w = vw / scale;
            let src_h = vh / scale;
            let src_x = ((tw - src_w) * 0.46).clamp(0.0, (tw - src_w).max(0.0));
            let src_y = ((th - src_h) * 0.50).clamp(0.0, (th - src_h).max(0.0));
            unsafe {
                rl::DrawTexturePro(
                    assets.bg,
                    Rectangle { x: src_x, y: src_y, width: src_w, height: src_h },
                    Rectangle { x: 0.0, y: 0.0, width: vw, height: vh },
                    V2::new(0.0, 0.0),
                    0.0,
                    Color::WHITE,
                );
            }
        }

        let ui_scale = (vh / 756.0).min(vw / 920.0).clamp(0.56, 1.5);
        let main_a = 1.0 - smoothstep(self.settings_fade);

        if main_a > 0.01 {
            // 2. Soft seamless atmospheric contrast halos (zero boxy borders) behind centered title and bottom menu.
            let title_cy = vh * 0.285 + (self.time * 1.1).sin() * (2.2 * ui_scale);
            draw_soft_ellipse(vw * 0.5, title_cy + 8.0 * ui_scale, 340.0 * ui_scale, 110.0 * ui_scale, [36, 72, 112], 0.20 * main_a);

            let menu_center_y = vh * 0.772;
            draw_soft_ellipse(vw * 0.5, menu_center_y, 230.0 * ui_scale, 134.0 * ui_scale, [16, 23, 28], 0.48 * main_a);

            // 3. Dead-center flat geometric `ELEMENTS / 元素` title logo.
            if assets.logo.id > 0 {
                let draw_w = 720.0 * ui_scale;
                let draw_h = draw_w * (assets.logo.height as f32 / assets.logo.width.max(1) as f32);
                unsafe {
                    rl::DrawTexturePro(
                        assets.logo,
                        Rectangle { x: 0.0, y: 0.0, width: assets.logo.width as f32, height: assets.logo.height as f32 },
                        Rectangle { x: vw * 0.5 - draw_w * 0.5, y: title_cy - draw_h * 0.5, width: draw_w, height: draw_h },
                        V2::new(0.0, 0.0),
                        0.0,
                        Color::new(255, 255, 255, (255.0 * main_a).round() as u8),
                    );
                }
            }

            // 4. Centered-bottom 4 flat menu items: 新的旅程 / 继续冒险 / 回溯记忆 / 设置.
            let row_gap = 40.0 * ui_scale;
            let first_y = menu_center_y - 1.5 * row_gap;
            let active_y = first_y + self.cursor_pos * row_gap;

            // Gliding flat horizontal tapering white-mist highlight band + thin flat underline + symmetrical diamonds.
            draw_flat_highlight_band(vw * 0.5, active_y, 240.0 * ui_scale, 32.0 * ui_scale, 96.0 * ui_scale, ui_scale, self.time, main_a);

            if assets.menu.id > 0 {
                let cell_w = assets.menu.width as f32 * 0.5;
                let cell_h = assets.menu.height as f32 / 4.0;
                let draw_w = 182.0 * ui_scale;
                let draw_h = draw_w * (cell_h / cell_w.max(1.0));
                for i in 0..Choice::ALL.len() {
                    let y = first_y + i as f32 * row_gap;
                    let is_sel = i == self.selected;
                    let src_x = if is_sel { cell_w } else { 0.0 };
                    let base_a = if is_sel {
                        255.0
                    } else if i == 1 && !self.has_save {
                        150.0
                    } else {
                        218.0
                    };
                    let alpha = (base_a * main_a).round() as u8;
                    unsafe {
                        rl::DrawTexturePro(
                            assets.menu,
                            Rectangle { x: src_x, y: i as f32 * cell_h, width: cell_w, height: cell_h },
                            Rectangle { x: vw * 0.5 - draw_w * 0.5, y: y - draw_h * 0.5, width: draw_w, height: draw_h },
                            V2::new(0.0, 0.0),
                            0.0,
                            Color::new(255, 255, 255, alpha),
                        );
                    }
                }
            }
        }

        // Minimalist full-screen frosted veil + Settings panel when opened from the Welcome Screen.
        if self.settings_fade > 0.01 {
            let sa = smoothstep(self.settings_fade);
            unsafe {
                rl::DrawRectangle(
                    0,
                    0,
                    vw.ceil() as i32,
                    vh.ceil() as i32,
                    Color::new(14, 22, 31, (168.0 * sa).round() as u8),
                );
            }
            self.settings.draw(assets.settings, bgm_enabled, bgm_volume, vw, vh, sa);
        }

        // 5. Smooth fade to pure white on confirm.
        if self.fade_to_white > 0.0 {
            let t = smoothstep(self.fade_to_white);
            unsafe {
                rl::DrawRectangle(0, 0, vw.ceil() as i32, vh.ceil() as i32, Color::new(255, 255, 255, (t * 255.0).round() as u8));
            }
        }
    }
}

/// Pure-white loading stage with the real 3D Hero walking in place and jumping in the bottom-right corner,
/// smoothly morphing every 3.0s through `原型 (Ink) -> 水 (Water) -> 火 (Fire) -> 气 (Wind) -> 土 (Earth)`.
pub struct LoadingScreen {
    pub hero: Hero,
    pub elapsed: f32,
    pub form_timer: f32,
    pub form_idx: usize,
    jump_timer: f32,
    crouch_timer: f32,
    walk_phase: f32,
    roll_angle: f32,
    blink_timer: f32,
    pub reveal_alpha: f32,
}

impl LoadingScreen {
    pub fn new() -> Self {
        let mut hero = Hero::new();
        hero.x = 0.0;
        hero.z = 0.0;
        hero.base_floor_y = 0.0;
        hero.height = 0.0;
        hero.unlocked_forms = 5;
        hero.form = LOADING_FORMS[0];
        hero.weights = [0.0; 4];
        hero.gaze = [0.56, 0.04];
        hero.vx = 2.6;
        hero.vz = 0.0;
        Self {
            hero,
            elapsed: 0.0,
            form_timer: 0.0,
            form_idx: 0,
            jump_timer: 0.55, // First playful hop happens quickly (~0.8s after appearing)
            crouch_timer: 0.0,
            walk_phase: 0.0,
            roll_angle: 0.0,
            blink_timer: 1.8,
            reveal_alpha: 0.0,
        }
    }

    /// Jump directly to form index `idx` (0..5) for deterministic screenshot capture or tests.
    pub fn jump_to_form(&mut self, idx: usize) {
        self.form_idx = idx % LOADING_FORMS.len();
        self.form_timer = 0.0;
        let form = LOADING_FORMS[self.form_idx];
        self.hero.form = form;
        self.hero.weights = form_weights(form);
        self.reveal_alpha = 1.0;
        self.hero.time = 1.2 + self.form_idx as f32 * 0.7;
    }

    #[cfg(test)]
    pub fn current_form(&self) -> Form {
        LOADING_FORMS[self.form_idx]
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.elapsed += dt;
        self.reveal_alpha = (self.reveal_alpha + dt / 0.22).min(1.0);
        self.hero.time += dt;
        self.hero.turn = (self.hero.turn - dt * 2.2).max(0.0);

        // 1. Cycle through 原型 -> 水 -> 火 -> 气 -> 土 every 3.0 seconds!
        self.form_timer += dt;
        if self.form_timer >= FORM_CYCLE_SECS {
            self.form_timer -= FORM_CYCLE_SECS;
            self.form_idx = (self.form_idx + 1) % LOADING_FORMS.len();
            let next = LOADING_FORMS[self.form_idx];
            self.hero.switch_form(next, false);
        }

        // 2. Step 3D morph state machine & particles on flat floor y = 0.0!
        let pos = (self.hero.x, self.hero.base_floor_y + self.hero.height, self.hero.z);
        let imp = self.hero.morph.step_flat(
            dt,
            self.hero.time,
            self.hero.form,
            &mut self.hero.weights,
            pos,
            (self.hero.vx, self.hero.vz),
            0.0,
        );
        self.hero.lift_speed += imp.lift_speed;

        // 3. In-place walking gait + periodic playful jumping!
        let grounded = self.hero.height <= 0.001 && self.hero.vy <= 0.0;
        let walk_speed = match self.hero.form {
            Form::Earth => 2.2,
            Form::Wind => 2.5,
            _ => 2.9,
        };
        self.walk_phase += dt * 8.2;
        self.hero.vx = walk_speed;
        self.hero.vz = 0.0;

        // Playful periodic hop every ~1.35 s (brief anticipation squash -> spring launch -> soft landing)
        if grounded {
            if self.crouch_timer > 0.0 {
                self.crouch_timer -= dt;
                self.hero.lift_speed -= 28.0 * dt;
                if self.crouch_timer <= 0.0 {
                    // Launch upward (crisp playful hop scaled for bottom-right loading corner)!
                    self.hero.vy = if self.hero.form == Form::Wind { 3.7 } else { 4.6 };
                    self.hero.lift_speed = 10.5;
                    self.hero.height = 0.005;
                }
            } else {
                self.jump_timer += dt;
                if self.jump_timer >= 1.35 {
                    self.jump_timer = 0.0;
                    self.crouch_timer = 0.11;
                } else {
                    // Rhythmic brisk walking bob in place!
                    let stride_bounce = (self.walk_phase).sin();
                    let target_lift = 0.055 * stride_bounce.abs() - 0.025;
                    self.hero.lift_speed += (target_lift - self.hero.lift) * 65.0 * dt;
                }
            }
        }

        // Vertical jump physics (lighter floating gravity when in Wind form)
        let gravity = if self.hero.form == Form::Wind { 9.2 } else { 17.5 };
        if self.hero.height > 0.0 || self.hero.vy > 0.0 {
            self.hero.vy -= gravity * dt;
            self.hero.height += self.hero.vy * dt;
            if self.hero.height <= 0.0 {
                self.hero.height = 0.0;
                self.hero.vy = 0.0;
                self.hero.lift_speed = -10.5; // Elastic landing squash
                if self.hero.form == Form::Earth {
                    self.hero.morph.emit_roll_dust((0.0, 0.0, 0.0), (2.2, 0.0));
                }
            }
        }

        // Damped spring for elastic squash-and-stretch (`lift`)
        let spring_k = 180.0;
        let damp = 14.0;
        self.hero.lift_speed += (-spring_k * self.hero.lift - damp * self.hero.lift_speed) * dt;
        self.hero.lift = (self.hero.lift + self.hero.lift_speed * dt).clamp(-0.34, 0.42);

        // Smooth physical rolling quaternion for Earth boulder walking in place (+X right -> roll around -Z!)
        if self.hero.weights[3] > 0.02 {
            self.roll_angle += walk_speed * dt / (SCALE * 0.78);
            let half = -self.roll_angle * 0.5;
            self.hero.stone_quat = [0.0, 0.0, half.sin(), half.cos()];
            if grounded && (self.walk_phase.sin() > 0.96) {
                self.hero.morph.emit_roll_dust((0.0, 0.0, 0.0), (walk_speed, 0.0));
            }
        }

        // Lively forward-right gaze + subtle upward glance while hopping + natural blink
        let gaze_pitch = (self.hero.vy * 0.055).clamp(-0.14, 0.24) + 0.03 * (self.walk_phase * 0.5).sin();
        self.hero.gaze = [0.56, gaze_pitch];
        self.blink_timer -= dt;
        if self.blink_timer <= 0.0 {
            self.blink_timer = 2.6 + (self.elapsed * 1.7).sin().abs() * 1.4;
        }
        self.hero.blink = if self.blink_timer < 0.12 {
            let u = self.blink_timer / 0.12;
            (u * std::f32::consts::PI).sin()
        } else {
            0.0
        };
    }

    pub fn draw(&self, actor: &Actor, vw: f32, vh: f32) {
        unsafe {
            rl::ClearBackground(Color::WHITE);
        }

        // Tight-FOV telephoto camera offset toward upper-left so Hero at world (0, y, 0) lands cleanly
        // as a compact, refined loading buddy (~8.5% of screen height) in the bottom-right corner
        // across 16:9 desktop, 4:3 R36MAX2, and 1:1 screens!
        let aspect = (vw / vh.max(1.0)).max(0.5);
        let fovy_deg = 24.0_f32;
        let dist = 20.5_f32;
        let half_h = dist * (fovy_deg.to_radians() * 0.5).tan();
        let half_w = half_h * aspect;

        // Place ground contact point neatly in the bottom-right corner (~91% X, ~89% Y).
        let margin_x = (half_w * 0.115).clamp(0.78, 1.35);
        let margin_y = half_h * 0.165;
        let target_x = -(half_w - margin_x);
        let target_y = half_h - margin_y + 0.18;
        let cam_dir = V3::new(0.0, 0.25, 0.968).normalize();
        let target = V3::new(target_x, target_y, 0.0);
        let cam_pos = target + cam_dir * dist;

        let cam = Camera3D {
            position: cam_pos,
            target,
            up: V3::new(0.0, 1.0, 0.0),
            fovy: fovy_deg,
            projection: CameraProjection::CAMERA_PERSPECTIVE as i32,
        };

        unsafe {
            rl::BeginMode3D(cam);
        }

        // Soft pale contact shadow ellipse grounded directly underneath Hero, shrinking smoothly on jumps!
        let jump_scale = (1.0 - self.hero.height * 0.34).clamp(0.38, 1.0);
        let base_r = SCALE * 0.84 * jump_scale;
        let shadow_alpha = ((0.22 * jump_scale) * self.reveal_alpha * 255.0).round() as u8;
        draw_ground_shadow_disc(V3::new(0.0, 0.002, 0.0), base_r, shadow_alpha);

        // Draw our real 3D spring-deformable Hero with active form shader, eyes, wind ribbons & morph FX!
        actor.draw_loading(&self.hero, cam_pos);

        unsafe {
            rl::EndMode3D();
        }

        // Brief white fade-in veil on entry so Hero appears softly on the white loading canvas.
        if self.reveal_alpha < 1.0 {
            let cover = (1.0 - smoothstep(self.reveal_alpha)) * 255.0;
            unsafe {
                rl::DrawRectangle(0, 0, vw.ceil() as i32, vh.ceil() as i32, Color::new(255, 255, 255, cover.round() as u8));
            }
        }
    }
}

fn form_weights(form: Form) -> [f32; 4] {
    match form {
        Form::Ink => [0.0, 0.0, 0.0, 0.0],
        Form::Water => [1.0, 0.0, 0.0, 0.0],
        Form::Wind => [0.0, 1.0, 0.0, 0.0],
        Form::Fire => [0.0, 0.0, 1.0, 0.0],
        Form::Earth => [0.0, 0.0, 0.0, 1.0],
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Layered soft elliptical halo with zero hard edges for seamless text readability over painted art.
fn draw_soft_ellipse(cx: f32, cy: f32, rx: f32, ry: f32, rgb: [u8; 3], max_alpha: f32) {
    const RINGS: usize = 8;
    for i in 0..RINGS {
        let u = (i + 1) as f32 / RINGS as f32;
        let falloff = (1.0 - u) * (1.0 - u);
        let a = (max_alpha * falloff * 0.42 * 255.0).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            unsafe {
                rl::DrawEllipse(
                    cx.round() as i32,
                    cy.round() as i32,
                    rx * u,
                    ry * u,
                    Color::new(rgb[0], rgb[1], rgb[2], a),
                );
            }
        }
    }
}

/// Choices inside the in-game pause menu (`Esc`/`P` on desktop, `Start` on handheld).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseChoice {
    Resume,        // 继续游戏
    Save,          // 保存进度
    Settings,      // 设置
    ReturnWelcome, // 退出游戏（保存并返回欢迎界面）
}

impl PauseChoice {
    const ALL: [Self; 4] = [
        Self::Resume,
        Self::Save,
        Self::Settings,
        Self::ReturnWelcome,
    ];

    fn from_index(idx: usize) -> Self {
        Self::ALL[idx.min(Self::ALL.len() - 1)]
    }
}

/// Immediate action returned by [`PauseMenu::step`] for the gameplay loop to execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    Save,
    /// User toggled BGM on/off or changed BGM volume inside Pause -> Settings.
    SettingsChanged,
    /// Save progress immediately as the pure-white exit transition starts.
    SaveBeforeWelcome,
    /// Pure-white exit transition finished; return to the welcome screen now.
    ReturnWelcome,
}

/// In-game pause menu sharing the welcome screen's flat mist highlight, diamonds, and white fade.
#[derive(Default)]
pub struct PauseMenu {
    pub selected: usize,
    cursor_pos: f32,
    time: f32,
    pub saved_flash: f32,
    pub exiting_to_welcome: bool,
    pub fade_to_white: f32,
    pub settings_open: bool,
    pub settings: SettingsMenu,
}

impl PauseMenu {
    pub fn open(&mut self) {
        self.selected = 0;
        self.cursor_pos = 0.0;
        self.time = 0.0;
        self.saved_flash = 0.0;
        self.exiting_to_welcome = false;
        self.fade_to_white = 0.0;
        self.settings_open = false;
    }

    pub fn snap_selected(&mut self, idx: usize) {
        self.selected = idx.min(PauseChoice::ALL.len() - 1);
        self.cursor_pos = self.selected as f32;
        self.time = 0.3;
    }

    pub fn open_settings_for_shot(&mut self, selected: usize, bgm_volume: f32) {
        self.open();
        self.time = 0.35;
        self.settings_open = true;
        self.settings.snap_for_shot(selected, bgm_volume);
    }

    /// Smooth frosted-glass blur strength (0 -> 1 over 0.16 s).
    pub fn blur_alpha(&self) -> f32 {
        smoothstep((self.time / 0.16).clamp(0.0, 1.0))
    }

    pub fn step(
        &mut self,
        dt: f32,
        controls: &Controls,
        bgm_enabled: &mut bool,
        bgm_volume: &mut f32,
        play: &mut impl FnMut(Sfx),
    ) -> Option<PauseAction> {
        self.time += dt;
        let k = 1.0 - (-16.0 * dt).exp();
        self.cursor_pos += (self.selected as f32 - self.cursor_pos) * k;
        self.saved_flash = (self.saved_flash - dt).max(0.0);

        if self.exiting_to_welcome {
            self.fade_to_white = (self.fade_to_white + dt / WHITE_FADE_SECS).min(1.0);
            return (self.fade_to_white >= 1.0).then_some(PauseAction::ReturnWelcome);
        }

        if self.settings_open {
            return match self.settings.step(dt, controls, bgm_enabled, bgm_volume, play) {
                SettingsEvent::Changed => Some(PauseAction::SettingsChanged),
                SettingsEvent::Closed => {
                    self.settings_open = false;
                    None
                }
                SettingsEvent::None => None,
            };
        }

        if controls.pause_pressed() || controls.cancel_pressed() {
            play(Sfx::SwitchClick);
            return Some(PauseAction::Resume);
        }
        if controls.nav(Button::Up) {
            self.selected = (self.selected + PauseChoice::ALL.len() - 1) % PauseChoice::ALL.len();
            play(Sfx::SwitchClick);
        } else if controls.nav(Button::Down) {
            self.selected = (self.selected + 1) % PauseChoice::ALL.len();
            play(Sfx::SwitchClick);
        } else if controls.confirm_pressed() {
            return match PauseChoice::from_index(self.selected) {
                PauseChoice::Resume => {
                    play(Sfx::SwitchClick);
                    Some(PauseAction::Resume)
                }
                PauseChoice::Save => {
                    self.saved_flash = 2.0;
                    play(Sfx::UiConfirm);
                    Some(PauseAction::Save)
                }
                PauseChoice::Settings => {
                    self.settings_open = true;
                    self.settings.open(*bgm_volume);
                    play(Sfx::SwitchClick);
                    None
                }
                PauseChoice::ReturnWelcome => {
                    self.exiting_to_welcome = true;
                    play(Sfx::UiConfirm);
                    Some(PauseAction::SaveBeforeWelcome)
                }
            };
        }
        None
    }

    pub fn draw_overlay(
        &self,
        seal: Texture2D,
        menu_sheet: Texture2D,
        settings_sheet: Texture2D,
        bgm_enabled: bool,
        bgm_volume: f32,
        vw: f32,
        vh: f32,
    ) {
        let appear = self.blur_alpha();
        // Delicate translucent glaze over the GPU frosted-glass background.
        unsafe {
            rl::DrawRectangle(
                0,
                0,
                vw.ceil() as i32,
                vh.ceil() as i32,
                Color::new(14, 21, 28, (34.0 * appear).round() as u8),
            );
        }
        if self.settings_open {
            self.settings.draw(settings_sheet, bgm_enabled, bgm_volume, vw, vh, appear);
            return;
        }

        let ui_scale = (vh / 720.0).min(vw / 820.0).clamp(0.62, 1.35);
        let cx = vw * 0.5;
        let cy = vh * 0.50;

        // Sumi-ink stone pause seal crowning the menu.
        if seal.id > 0 {
            let pulse = 1.0 + 0.015 * (self.time * 2.1).sin();
            let sz = 64.0 * ui_scale * pulse;
            let seal_y = cy - 134.0 * ui_scale;
            let src = Rectangle { x: 0.0, y: 0.0, width: seal.width as f32, height: seal.height as f32 };
            let shadow_dst = Rectangle { x: cx + 2.0 * ui_scale, y: seal_y + 3.0 * ui_scale, width: sz, height: sz };
            let dst = Rectangle { x: cx, y: seal_y, width: sz, height: sz };
            let a = (255.0 * appear).round() as u8;
            unsafe {
                rl::DrawTexturePro(seal, src, shadow_dst, V2::new(sz * 0.5, sz * 0.5), 0.0, Color::new(8, 13, 20, (110.0 * appear).round() as u8));
                rl::DrawTexturePro(seal, src, dst, V2::new(sz * 0.5, sz * 0.5), 0.0, Color::new(255, 255, 255, a));
            }
        }

        // Four centered choices: 继续游戏 / 保存进度 / 设置 / 退出游戏.
        let row_gap = 48.0 * ui_scale;
        let first_y = cy - 42.0 * ui_scale;
        let active_y = first_y + self.cursor_pos * row_gap;
        draw_flat_highlight_band(cx, active_y, 240.0 * ui_scale, 34.0 * ui_scale, 96.0 * ui_scale, ui_scale, self.time, appear);

        if menu_sheet.id > 0 {
            let cell_w = menu_sheet.width as f32 * 0.5;
            let cell_h = menu_sheet.height as f32 / 5.0;
            let draw_w = 186.0 * ui_scale;
            let draw_h = draw_w * (cell_h / cell_w.max(1.0));
            for i in 0..PauseChoice::ALL.len() {
                let y = first_y + i as f32 * row_gap;
                let is_sel = i == self.selected;
                let src_x = if is_sel { cell_w } else { 0.0 };
                let alpha = ((if is_sel { 255.0 } else { 216.0 }) * appear).round() as u8;
                unsafe {
                    rl::DrawTexturePro(
                        menu_sheet,
                        Rectangle { x: src_x, y: i as f32 * cell_h, width: cell_w, height: cell_h },
                        Rectangle { x: cx - draw_w * 0.5, y: y - draw_h * 0.5, width: draw_w, height: draw_h },
                        V2::new(0.0, 0.0),
                        0.0,
                        Color::new(255, 255, 255, alpha),
                    );
                }
            }

            // Soft golden "已保存进度" confirmation toast below the menu when the player saves.
            if self.saved_flash > 0.01 {
                let u = if self.saved_flash > 1.75 {
                    smoothstep((2.0 - self.saved_flash) / 0.25)
                } else {
                    smoothstep((self.saved_flash / 0.65).min(1.0))
                };
                let toast_y = first_y + (PauseChoice::ALL.len() as f32) * row_gap + 4.0 * ui_scale;
                let a = (u * 245.0 * appear).round().clamp(0.0, 255.0) as u8;
                unsafe {
                    rl::DrawTexturePro(
                        menu_sheet,
                        Rectangle { x: cell_w, y: 4.0 * cell_h, width: cell_w, height: cell_h },
                        Rectangle { x: cx - draw_w * 0.5, y: toast_y - draw_h * 0.5, width: draw_w, height: draw_h },
                        V2::new(0.0, 0.0),
                        0.0,
                        Color::new(255, 255, 255, a),
                    );
                }
            }
        }
    }

    pub fn draw_white_fade(&self, vw: f32, vh: f32) {
        if self.fade_to_white > 0.0 {
            let t = smoothstep(self.fade_to_white);
            unsafe {
                rl::DrawRectangle(0, 0, vw.ceil() as i32, vh.ceil() as i32, Color::new(255, 255, 255, (t * 255.0).round() as u8));
            }
        }
    }
}

fn draw_diamond(cx: f32, cy: f32, r: f32, col: Color) {
    unsafe {
        rl::DrawTriangle(
            V2::new(cx, cy - r),
            V2::new(cx - r, cy),
            V2::new(cx + r, cy),
            col,
        );
        rl::DrawTriangle(
            V2::new(cx - r, cy),
            V2::new(cx, cy + r),
            V2::new(cx + r, cy),
            col,
        );
    }
}

/// Pure-flat horizontal mist ribbon + thin flat underline + symmetrical flat white diamonds (`◆`).
fn draw_flat_highlight_band(cx: f32, cy: f32, w: f32, h: f32, diamond_spread: f32, s: f32, time: f32, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    let x0 = (cx - w * 0.5).round() as i32;
    let xm = cx.round() as i32;
    let y0 = (cy - h * 0.5).round() as i32;
    let half_w = (w * 0.5).round() as i32;
    let hi = h.round().max(1.0) as i32;
    let clear = Color::new(255, 254, 248, 0);
    let mist = Color::new(255, 254, 248, (46.0 * a).round() as u8);
    unsafe {
        rl::DrawRectangleGradientH(x0, y0, half_w, hi, clear, mist);
        rl::DrawRectangleGradientH(xm, y0, half_w, hi, mist, clear);
    }

    // Thin tapering flat white underline beneath the active option
    let lw = (w * 0.62).round() as i32;
    let lh = (1.5 * s).round().max(1.0) as i32;
    let lx = (cx - lw as f32 * 0.5).round() as i32;
    let ly = (cy + h * 0.5).round() as i32;
    let line_hi = Color::new(255, 254, 248, (215.0 * a).round() as u8);
    unsafe {
        rl::DrawRectangleGradientH(lx, ly, lw / 2, lh, clear, line_hi);
        rl::DrawRectangleGradientH(lx + lw / 2, ly, lw - lw / 2, lh, line_hi, clear);
    }

    // Symmetrical crisp flat white diamonds (`◆`) flanking the selected Chinese text
    let pulse = 1.0 + 0.08 * (time * 3.2).sin();
    let dr = 4.2 * s * pulse;
    let col = Color::new(255, 254, 248, (245.0 * a).round() as u8);
    for side in [-1.0_f32, 1.0] {
        draw_diamond(cx + side * diamond_spread, cy, dr, col);
    }
}

/// Settings highlight ribbon: glides seamlessly between wide setting rows (single left `◆`) and centered `返回` (twin `◆`).
fn draw_settings_highlight_band(cx: f32, cy: f32, w: f32, h: f32, s: f32, time: f32, back_blend: f32, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    let x0 = (cx - w * 0.5).round() as i32;
    let xm = cx.round() as i32;
    let y0 = (cy - h * 0.5).round() as i32;
    let half_w = (w * 0.5).round() as i32;
    let hi = h.round().max(1.0) as i32;
    let clear = Color::new(255, 254, 248, 0);
    let mist = Color::new(255, 254, 248, (42.0 * a).round() as u8);
    unsafe {
        rl::DrawRectangleGradientH(x0, y0, half_w, hi, clear, mist);
        rl::DrawRectangleGradientH(xm, y0, half_w, hi, mist, clear);
    }

    let lw = (w * (0.80 - 0.18 * back_blend)).round() as i32;
    let lh = (1.3 * s).round().max(1.0) as i32;
    let lx = (cx - lw as f32 * 0.5).round() as i32;
    let ly = (cy + h * 0.5).round() as i32;
    let line_hi = Color::new(255, 254, 248, (185.0 * a).round() as u8);
    unsafe {
        rl::DrawRectangleGradientH(lx, ly, lw / 2, lh, clear, line_hi);
        rl::DrawRectangleGradientH(lx + lw / 2, ly, lw - lw / 2, lh, line_hi, clear);
    }

    let pulse = 1.0 + 0.08 * (time * 3.2).sin();
    let dr = 3.9 * s * pulse;
    let left_spread = (172.0 * (1.0 - back_blend) + 78.0 * back_blend) * s;
    draw_diamond(cx - left_spread, cy, dr, Color::new(255, 254, 248, (240.0 * a).round() as u8));
    if back_blend > 0.05 {
        let right_a = (240.0 * smoothstep(back_blend) * a).round() as u8;
        draw_diamond(cx + 78.0 * s, cy, dr, Color::new(255, 254, 248, right_a));
    }
}

/// Soft concentric 3D shadow disc on y = 0 grounding the 3D Hero on the pure-white loading screen.
fn draw_ground_shadow_disc(center: V3, radius: f32, max_alpha: u8) {
    const SEG: usize = 24;
    unsafe {
        rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
    }
    for (r_mul, a_mul) in [(1.0_f32, 0.35_f32), (0.72, 0.45), (0.46, 0.50)] {
        let r = radius * r_mul;
        let a = (max_alpha as f32 * a_mul).round().clamp(0.0, 255.0) as u8;
        let col = Color::new(150, 162, 174, a);
        for i in 0..SEG {
            let a0 = TAU * i as f32 / SEG as f32;
            let a1 = TAU * (i + 1) as f32 / SEG as f32;
            let p0 = V3::new(center.x + r * a0.cos(), center.y, center.z + r * a0.sin());
            let p1 = V3::new(center.x + r * a1.cos(), center.y, center.z + r * a1.sin());
            unsafe {
                rl::DrawTriangle3D(center, p1, p0, col);
            }
        }
    }
    unsafe {
        rl::EndBlendMode();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_screen_cycles_all_five_forms_every_three_seconds_while_walking_and_jumping() {
        let mut ls = LoadingScreen::new();
        let dt = 1.0 / 60.0;
        let mut seen = Vec::new();
        let mut max_h_per_form = [0.0_f32; 5];
        let mut earth_rolled = false;

        for tick in 0..(60 * 16) {
            ls.step(dt);
            let fi = ls.form_idx;
            max_h_per_form[fi] = max_h_per_form[fi].max(ls.hero.height);
            if ls.current_form() == Form::Earth && ls.hero.stone_quat[2].abs() > 0.05 {
                earth_rolled = true;
            }
            // Sample mid-window of each 3-second slot (t = 0.5, 3.5, 6.5, 9.5, 12.5, 15.5)
            if matches!(tick, 30 | 210 | 390 | 570 | 750 | 930) {
                seen.push(ls.current_form());
            }
        }

        assert_eq!(
            seen,
            vec![Form::Ink, Form::Water, Form::Fire, Form::Wind, Form::Earth, Form::Ink],
            "loading Hero must cycle 原型 -> 水 -> 火 -> 气 -> 土 every 3.0s"
        );
        for (i, &mh) in max_h_per_form.iter().enumerate() {
            assert!(mh > 0.35, "Hero must visibly jump during form slot {i} (max_h={mh:.3})");
        }
        assert!(earth_rolled, "Earth boulder must roll continuously in place while walking");
        assert!(ls.hero.vx > 1.5, "Hero must maintain brisk walking gait velocity");
    }

    #[test]
    fn welcome_screen_navigates_choices_and_fades_to_white() {
        let mut w = WelcomeScreen::new(false);
        assert_eq!(w.selected, 0, "fresh game defaults to 新的旅程");
        assert_eq!(Choice::ALL.len(), 4, "welcome screen includes 设置");

        let w_saved = WelcomeScreen::new(true);
        assert_eq!(w_saved.selected, 1, "existing save defaults to 继续冒险");

        w.confirmed = Some(Choice::NewJourney);
        let controls = Controls::new();
        let (mut bgm_en, mut bgm_vol) = (true, 0.80);
        let mut done = WelcomeEvent::None;
        for _ in 0..40 {
            let ev = w.step(1.0 / 60.0, &controls, &mut bgm_en, &mut bgm_vol, &mut |_| {});
            if ev != WelcomeEvent::None {
                done = ev;
                break;
            }
        }
        assert_eq!(done, WelcomeEvent::Confirmed(Choice::NewJourney));
        assert!((w.fade_to_white - 1.0).abs() < 1e-4);
    }

    #[test]
    fn pause_menu_fades_cleanly_to_welcome_screen() {
        let mut p = PauseMenu::default();
        p.open();
        assert_eq!(p.selected, 0);
        assert_eq!(PauseChoice::ALL.len(), 4, "pause menu includes 设置");
        p.exiting_to_welcome = true;
        let controls = Controls::new();
        let (mut bgm_en, mut bgm_vol) = (true, 0.80);
        let mut done = None;
        for _ in 0..40 {
            if let Some(act) = p.step(1.0 / 60.0, &controls, &mut bgm_en, &mut bgm_vol, &mut |_| {}) {
                done = Some(act);
                break;
            }
        }
        assert_eq!(done, Some(PauseAction::ReturnWelcome));
        assert!((p.fade_to_white - 1.0).abs() < 1e-4);
    }
}
