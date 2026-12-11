//! Flat minimalist R36S translucent-grey + pure-white Monospaced vector icons & pure-fade combo HUD.
//!
//! Visual style:
//! - 100% flat design: NO outer borders, NO inner bevel rings, NO outlines
//! - Translucent neutral-grey filled silhouettes + solid filled directional triangles
//! - Unified strict Monospaced pure-white GPU-AA vector typography on every button
//! - Pure opacity fade-in / fade-out (NO horizontal sliding)
//! - Minimal combo prompts:
//!     * Hold `R1` -> fades in single-row `[R1] + [R 4-way]` prompt
//!     * Hold/tap `B` while transformed -> fades in `[Hold B]` circular progress prompt

use crate::fluid_hero::Vec2;
use crate::vector_aa::{draw_aa_circle, draw_aa_polygon, draw_aa_var_curve, rect_fill};
use raylib_sys::Color;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroForm {
    Origin,
    Fire,
    Water,
    Wind,
    Earth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickDir {
    Up,
    Left,
    Right,
    Down,
}

impl StickDir {
    pub fn form(self) -> HeroForm {
        match self {
            StickDir::Up => HeroForm::Fire,
            StickDir::Left => HeroForm::Water,
            StickDir::Right => HeroForm::Wind,
            StickDir::Down => HeroForm::Earth,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceButton {
    A,
    B,
    X,
    Y,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShoulderButton {
    L1,
    R1,
    L2,
    R2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickMode {
    Neutral,
    Omni4Way(Option<StickDir>),
    SingleDir(StickDir),
    Click3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemButton {
    Select,
    Start,
    Fn,
}

pub struct ComboHud {
    pub r1_alpha: f32,
    r1_linger: f32,
    pub b_alpha: f32,
    b_hint_linger: f32,
    pub b_hold_progress: f32,
    pub r1_held: bool,
    pub b_held: bool,
    pub hovered_dir: Option<StickDir>,
    pub time: f32,
}

impl ComboHud {
    pub fn new() -> Self {
        Self {
            r1_alpha: 0.0,
            r1_linger: 0.0,
            b_alpha: 0.0,
            b_hint_linger: 0.0,
            b_hold_progress: 0.0,
            r1_held: false,
            b_held: false,
            hovered_dir: None,
            time: 0.0,
        }
    }

    pub fn trigger_b_hint(&mut self) {
        self.b_hint_linger = 1.05;
    }

    pub fn update(
        &mut self,
        dt: f32,
        r1_held: bool,
        b_held: bool,
        b_hold_progress: f32,
        hovered_dir: Option<StickDir>,
        is_transformed: bool,
    ) {
        self.time += dt;
        self.r1_held = r1_held;
        self.b_held = b_held;
        self.b_hold_progress = b_hold_progress.clamp(0.0, 1.0);
        if r1_held {
            self.hovered_dir = hovered_dir;
        } else if self.r1_alpha < 0.05 {
            self.hovered_dir = None;
        }

        // Pure opacity fade-in / fade-out (zero sliding):
        // R1 + R SKILL only prompts when in Origin; holding R1 while transformed cues Hold-B ORIGIN instead!
        let want_r1 = r1_held && !is_transformed;
        if want_r1 {
            self.r1_linger = 0.25;
            self.r1_alpha = (self.r1_alpha + dt * 7.2).min(1.0);
        } else if self.r1_linger > 0.0 && !is_transformed {
            self.r1_linger = (self.r1_linger - dt).max(0.0);
        } else {
            self.r1_linger = 0.0;
            self.r1_alpha = (self.r1_alpha - dt * 4.5).max(0.0);
        }

        if self.b_hint_linger > 0.0 {
            self.b_hint_linger = (self.b_hint_linger - dt).max(0.0);
        }

        let want_b = is_transformed && (b_held || r1_held || self.b_hint_linger > 0.0);
        if want_b {
            self.b_alpha = (self.b_alpha + dt * 7.5).min(1.0);
        } else {
            self.b_alpha = (self.b_alpha - dt * 4.2).max(0.0);
        }
    }

    /// Pure-fade left-side contextual combo prompts (compact 0.72x HUD scale):
    /// - Hold `R1` -> single row `[R1] + [R 4-way]  SKILL`
    /// - Hold/tap `B` while transformed -> `[Hold B]` circular progress prompt
    pub fn draw(&self, active_form: HeroForm, aa_px: f32) {
        let show_r1 = self.r1_alpha > 0.006;
        let show_b = self.b_alpha > 0.006;
        if !show_r1 && !show_b {
            return;
        }

        let s = 0.72; // Sleek compact top-left HUD scale leaving ample room for labels
        let x = 18.0;
        let row1_y = 28.0;

        if show_r1 {
            let a = smoothstep(self.r1_alpha);
            draw_shoulder_button_scaled(Vec2::new(x + 18.2 * s, row1_y), ShoulderButton::R1, s, a, self.r1_held, aa_px);
            draw_plus_symbol_scaled(Vec2::new(x + 45.5 * s, row1_y), s, a, aa_px);
            draw_analog_stick_scaled(
                Vec2::new(x + 74.0 * s, row1_y),
                true,
                StickMode::Omni4Way(self.hovered_dir),
                s,
                a,
                self.hovered_dir.is_some(),
                aa_px,
            );
            // Bold Monospaced "SKILL" label aligned cleanly to the right of the R1 + R icons
            let label_col = with_a(rgb(106, 110, 122), a * 0.88);
            draw_mono_text_left(
                Vec2::new(x + 106.0 * s, row1_y + 0.3),
                "SKILL",
                4.2 * s,
                label_col,
                aa_px,
            );
        }

        if show_b && active_form != HeroForm::Origin {
            let a = smoothstep(self.b_alpha);
            let by = if show_r1 { row1_y + 32.0 } else { row1_y };
            draw_face_button_hold_scaled(
                Vec2::new(x + 18.2 * s, by),
                FaceButton::B,
                s,
                a,
                self.b_held,
                self.b_hold_progress,
                self.time,
                aa_px,
            );
            let label_col = with_a(rgb(106, 110, 122), a * 0.88);
            draw_mono_text_left(
                Vec2::new(x + 44.0 * s, by + 0.3),
                "ORIGIN",
                4.2 * s,
                label_col,
                aa_px,
            );
        }
    }
}

// ── Complete Flat R36S Hardware Button Icon Review Sheet ───────────────────

/// Renders every flat R36S hardware button icon (translucent grey + pure white Monospaced text,
/// no borders, solid triangles) on both Light (top) and Dark (bottom) backdrops for visual audit.
#[allow(dead_code)]
pub fn draw_r36s_icon_showcase(vw: f32, vh: f32, aa_px: f32) {
    let split_y = vh * 0.5;
    rect_fill(-4.0, -4.0, vw + 8.0, split_y + 4.0, rgb(244, 245, 248));
    rect_fill(-4.0, split_y, vw + 8.0, vh - split_y + 8.0, rgb(22, 24, 32));
    draw_aa_var_curve(
        &[Vec2::new(0.0, split_y), Vec2::new(vw, split_y)],
        |_| 1.0,
        rgba(128, 134, 148, 70),
        aa_px,
    );

    for half in 0..2 {
        let oy = if half == 0 { 0.0 } else { split_y };

        // Row 1: Shoulders/Triggers (L1, L2, R1, R2) + Face Buttons (A, B, X, Y, Hold-B) + System (SEL, START, FN)
        let y1 = oy + 52.0;
        draw_shoulder_button(Vec2::new(54.0, y1), ShoulderButton::L1, 1.0, false, aa_px);
        draw_shoulder_button(Vec2::new(106.0, y1), ShoulderButton::L2, 1.0, false, aa_px);
        draw_shoulder_button(Vec2::new(158.0, y1), ShoulderButton::R1, 1.0, false, aa_px);
        draw_shoulder_button(Vec2::new(210.0, y1), ShoulderButton::R2, 1.0, false, aa_px);

        draw_face_button(Vec2::new(284.0, y1), FaceButton::A, 1.0, false, aa_px);
        draw_face_button(Vec2::new(326.0, y1), FaceButton::B, 1.0, false, aa_px);
        draw_face_button(Vec2::new(368.0, y1), FaceButton::X, 1.0, false, aa_px);
        draw_face_button(Vec2::new(410.0, y1), FaceButton::Y, 1.0, false, aa_px);
        draw_face_button_hold(Vec2::new(462.0, y1), FaceButton::B, 1.0, true, 0.68, 0.0, aa_px);

        draw_system_button(Vec2::new(528.0, y1 - 11.0), SystemButton::Select, 1.0, false, aa_px);
        draw_system_button(Vec2::new(528.0, y1 + 11.0), SystemButton::Start, 1.0, false, aa_px);
        draw_system_button(Vec2::new(590.0, y1), SystemButton::Fn, 1.0, false, aa_px);

        // Row 2: D-Pad (Neutral, Up, Down, Left, Right) + Analog Sticks (L, L-4way, L3, R, R-4way, R3)
        let y2 = oy + 124.0;
        draw_dpad(Vec2::new(56.0, y2), None, 1.0, aa_px);
        draw_dpad(Vec2::new(102.0, y2), Some(StickDir::Up), 1.0, aa_px);
        draw_dpad(Vec2::new(148.0, y2), Some(StickDir::Down), 1.0, aa_px);
        draw_dpad(Vec2::new(194.0, y2), Some(StickDir::Left), 1.0, aa_px);
        draw_dpad(Vec2::new(240.0, y2), Some(StickDir::Right), 1.0, aa_px);

        draw_analog_stick(Vec2::new(308.0, y2), false, StickMode::Neutral, 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(354.0, y2), false, StickMode::Omni4Way(None), 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(400.0, y2), false, StickMode::Click3, 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(458.0, y2), true, StickMode::Neutral, 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(506.0, y2), true, StickMode::Omni4Way(Some(StickDir::Up)), 1.0, true, aa_px);
        draw_analog_stick(Vec2::new(556.0, y2), true, StickMode::Click3, 1.0, false, aa_px);

        // Row 3: Combo Preview (R1 + R 4-way idle/lit, single-dir R sticks, Hold-B idle/filling)
        let y3 = oy + 194.0;
        draw_shoulder_button(Vec2::new(60.0, y3), ShoulderButton::R1, 1.0, false, aa_px);
        draw_plus_symbol(Vec2::new(88.5, y3), 1.0, aa_px);
        draw_analog_stick(Vec2::new(118.0, y3), true, StickMode::Omni4Way(None), 1.0, false, aa_px);

        draw_shoulder_button(Vec2::new(196.0, y3), ShoulderButton::R1, 1.0, true, aa_px);
        draw_plus_symbol(Vec2::new(224.5, y3), 1.0, aa_px);
        draw_analog_stick(Vec2::new(254.0, y3), true, StickMode::Omni4Way(Some(StickDir::Up)), 1.0, true, aa_px);

        draw_analog_stick(Vec2::new(334.0, y3), true, StickMode::SingleDir(StickDir::Up), 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(376.0, y3), true, StickMode::SingleDir(StickDir::Down), 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(418.0, y3), true, StickMode::SingleDir(StickDir::Left), 1.0, false, aa_px);
        draw_analog_stick(Vec2::new(460.0, y3), true, StickMode::SingleDir(StickDir::Right), 1.0, false, aa_px);

        draw_face_button_hold(Vec2::new(522.0, y3), FaceButton::B, 1.0, false, 0.0, 0.8, aa_px);
        draw_face_button_hold(Vec2::new(570.0, y3), FaceButton::B, 1.0, true, 0.72, 0.8, aa_px);
    }
}

// ── Flat Translucent-Grey + Pure-White Palette (Zero Borders!) ─────────────

/// Flat translucent neutral grey fill: higher opacity when active automatically deepens on light
/// backdrops AND brightens on dark backdrops!
fn flat_grey(alpha: f32, active: bool) -> Color {
    if active {
        with_a(rgb(106, 110, 122), alpha * 0.94)
    } else {
        with_a(rgb(106, 110, 122), alpha * 0.68)
    }
}

/// Solid flat triangle color: same neutral grey hue, higher opacity when lit -> deeper on light bg,
/// brighter on dark bg!
fn solid_arrow_col(alpha: f32, lit: bool) -> Color {
    if lit {
        with_a(rgb(112, 116, 128), alpha * 0.98)
    } else {
        with_a(rgb(112, 116, 128), alpha * 0.62)
    }
}

fn white_text(alpha: f32) -> Color {
    with_a(rgb(255, 255, 255), alpha * 0.98)
}

pub fn draw_shoulder_button(c: Vec2, btn: ShoulderButton, alpha: f32, active: bool, aa_px: f32) {
    draw_shoulder_button_scaled(c, btn, 1.0, alpha, active, aa_px);
}

pub fn draw_shoulder_button_scaled(
    c: Vec2,
    btn: ShoulderButton,
    s: f32,
    alpha: f32,
    active: bool,
    aa_px: f32,
) {
    let is_trigger = matches!(btn, ShoulderButton::L2 | ShoulderButton::R2);
    let is_left = matches!(btn, ShoulderButton::L1 | ShoulderButton::L2);

    let pts = if !is_trigger {
        let hw = 18.2 * s;
        let hh = 10.0 * s;
        let r_tl = (if is_left { 8.8 } else { 4.2 }) * s;
        let r_tr = (if is_left { 4.2 } else { 8.8 }) * s;
        rounded_quad_pts(c, hw, hh, r_tl, r_tr, 3.2 * s, 3.2 * s)
    } else {
        let hw = 17.0 * s;
        let hh = 11.6 * s;
        let r_tl = (if is_left { 10.0 } else { 3.8 }) * s;
        let r_tr = (if is_left { 3.8 } else { 10.0 }) * s;
        rounded_quad_pts(c, hw, hh, r_tl, r_tr, 3.4 * s, 3.4 * s)
    };

    draw_aa_polygon(c, &pts, flat_grey(alpha, active), aa_px);

    let label = match btn {
        ShoulderButton::L1 => "L1",
        ShoulderButton::R1 => "R1",
        ShoulderButton::L2 => "L2",
        ShoulderButton::R2 => "R2",
    };
    draw_mono_text(Vec2::new(c.x, c.y + 0.3 * s), label, 4.4 * s, white_text(alpha), aa_px);
}

pub fn draw_face_button(c: Vec2, btn: FaceButton, alpha: f32, active: bool, aa_px: f32) {
    draw_face_button_scaled(c, btn, 1.0, alpha, active, aa_px);
}

pub fn draw_face_button_scaled(
    c: Vec2,
    btn: FaceButton,
    s: f32,
    alpha: f32,
    active: bool,
    aa_px: f32,
) {
    let r = 11.4 * s;
    draw_aa_circle(c, r, flat_grey(alpha, active), aa_px);

    let label = match btn {
        FaceButton::A => "A",
        FaceButton::B => "B",
        FaceButton::X => "X",
        FaceButton::Y => "Y",
    };
    draw_mono_text(c, label, 4.7 * s, white_text(alpha), aa_px);
}

pub fn draw_face_button_hold(
    c: Vec2,
    btn: FaceButton,
    alpha: f32,
    held: bool,
    progress: f32,
    time: f32,
    aa_px: f32,
) {
    draw_face_button_hold_scaled(c, btn, 1.0, alpha, held, progress, time, aa_px);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_face_button_hold_scaled(
    c: Vec2,
    btn: FaceButton,
    s: f32,
    alpha: f32,
    held: bool,
    progress: f32,
    time: f32,
    aa_px: f32,
) {
    // Pure flat filling progress arc around the flat button — ZERO outer track/frame ring!
    let ring_r = 14.6 * s;
    if progress > 0.01 {
        draw_arc_ring(
            c,
            ring_r,
            -FRAC_PI_2,
            -FRAC_PI_2 + TAU * progress.clamp(0.0, 1.0),
            (2.6 * s).max(1.5),
            with_a(rgb(112, 116, 128), alpha * 0.92),
            aa_px,
        );
    } else {
        let s0 = -FRAC_PI_2 + (time * 2.1) % TAU;
        draw_arc_ring(
            c,
            ring_r,
            s0,
            s0 + PI * 0.62,
            (2.4 * s).max(1.4),
            with_a(rgb(112, 116, 128), alpha * 0.72),
            aa_px,
        );
    }
    draw_face_button_scaled(c, btn, s, alpha, held, aa_px);
}

pub fn draw_dpad(c: Vec2, active_dir: Option<StickDir>, alpha: f32, aa_px: f32) {
    let arm_len = 13.6;
    let arm_half = 4.5;
    let well = flat_grey(alpha, false);

    // Pure flat rounded cross (no outer border!)
    let horiz = rounded_quad_pts(c, arm_len, arm_half, 2.5, 2.5, 2.5, 2.5);
    let vert = rounded_quad_pts(c, arm_half, arm_len, 2.5, 2.5, 2.5, 2.5);
    draw_aa_polygon(c, &horiz, well, aa_px);
    draw_aa_polygon(c, &vert, well, aa_px);

    // Subtle flat center circle dimple
    draw_aa_circle(c, 2.3, with_a(rgb(72, 76, 86), alpha * 0.45), aa_px);

    // Solid white directional triangles on each arm (active arm highlights cleanly in pure white!)
    for dir in [StickDir::Up, StickDir::Down, StickDir::Left, StickDir::Right] {
        let is_lit = active_dir == Some(dir);
        let (dx, dy) = dir_vec(dir);
        if is_lit {
            let ac = Vec2::new(c.x + dx * 8.6, c.y + dy * 8.6);
            let (aw, ah) = if dx.abs() > 0.5 { (4.1, 3.3) } else { (3.3, 4.1) };
            let pad = rounded_quad_pts(ac, aw, ah, 1.5, 1.5, 1.5, 1.5);
            draw_aa_polygon(ac, &pad, white_text(alpha), aa_px);
        } else {
            let tc = Vec2::new(c.x + dx * 9.0, c.y + dy * 9.0);
            draw_dir_tri(tc, dx, dy, 2.3, 2.5, with_a(rgb(255, 255, 255), alpha * 0.88), aa_px);
        }
    }
}

pub fn draw_analog_stick(
    c: Vec2,
    is_right: bool,
    mode: StickMode,
    alpha: f32,
    active: bool,
    aa_px: f32,
) {
    draw_analog_stick_scaled(c, is_right, mode, 1.0, alpha, active, aa_px);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_analog_stick_scaled(
    c: Vec2,
    is_right: bool,
    mode: StickMode,
    s: f32,
    alpha: f32,
    active: bool,
    aa_px: f32,
) {
    let r = 10.8 * s;
    draw_aa_circle(c, r, flat_grey(alpha, active), aa_px);

    let gcol = white_text(alpha);
    match mode {
        StickMode::Click3 => {
            let label = if is_right { "R3" } else { "L3" };
            draw_mono_text(Vec2::new(c.x, c.y + 0.2 * s), label, 3.8 * s, gcol, aa_px);
            let cc = Vec2::new(c.x, c.y - r - 4.0 * s);
            draw_dir_tri(cc, 0.0, 1.0, 3.1 * s, 3.5 * s, solid_arrow_col(alpha, active), aa_px);
        }
        _ => {
            let label = if is_right { "R" } else { "L" };
            draw_mono_text(c, label, 4.6 * s, gcol, aa_px);
        }
    }

    match mode {
        StickMode::Neutral | StickMode::Click3 => {}
        StickMode::SingleDir(dir) => {
            let (dx, dy) = dir_vec(dir);
            draw_solid_stick_arrow(c, r, s, dx, dy, alpha, true, aa_px);
        }
        StickMode::Omni4Way(lit_dir) => {
            for dir in [StickDir::Up, StickDir::Down, StickDir::Left, StickDir::Right] {
                let (dx, dy) = dir_vec(dir);
                let is_lit = lit_dir == Some(dir);
                draw_solid_stick_arrow(c, r, s, dx, dy, alpha, is_lit, aa_px);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_solid_stick_arrow(c: Vec2, r: f32, s: f32, dx: f32, dy: f32, alpha: f32, lit: bool, aa_px: f32) {
    let dist = r + 4.4 * s;
    let tc = Vec2::new(c.x + dx * dist, c.y + dy * dist);
    let len = (if lit { 3.6 } else { 2.9 }) * s;
    let hw = len * 1.12;
    draw_dir_tri(tc, dx, dy, len, hw, solid_arrow_col(alpha, lit), aa_px);
}

pub fn draw_system_button(c: Vec2, btn: SystemButton, alpha: f32, active: bool, aa_px: f32) {
    let (hw, hh, label, h) = match btn {
        SystemButton::Fn => (14.4, 8.4, "FN", 3.4),
        SystemButton::Select => (23.0, 8.4, "SEL", 3.3),
        SystemButton::Start => (26.5, 8.4, "START", 3.0),
    };
    let pts = rounded_quad_pts(c, hw, hh, hh, hh, hh, hh);
    draw_aa_polygon(c, &pts, flat_grey(alpha, active), aa_px);
    draw_mono_text(Vec2::new(c.x, c.y + 0.1), label, h, white_text(alpha), aa_px);
}

pub fn draw_plus_symbol(c: Vec2, alpha: f32, aa_px: f32) {
    draw_plus_symbol_scaled(c, 1.0, alpha, aa_px);
}

pub fn draw_plus_symbol_scaled(c: Vec2, s: f32, alpha: f32, aa_px: f32) {
    let col = solid_arrow_col(alpha, false);
    let r = 3.8 * s;
    let sw = (2.1 * s).max(1.25);
    draw_aa_var_curve(&[Vec2::new(c.x - r, c.y), Vec2::new(c.x + r, c.y)], |_| sw, col, aa_px);
    draw_aa_var_curve(&[Vec2::new(c.x, c.y - r), Vec2::new(c.x, c.y + r)], |_| sw, col, aa_px);
}

// ── Strict Unified Geometric Bold Monospaced Vector Font ───────────────────
//
// Every character occupies an identical normalized cell `[-0.5, +0.5] × [-1.0, +1.0]`
// with fixed cell width, fixed center-to-center pitch, and bold uniform stroke weight.

const MONO_CELL_W_RATIO: f32 = 1.30; // bold-friendly cell width so inner counters stay crisp
const MONO_ADVANCE_RATIO: f32 = 1.76; // fixed center-to-center advance in units of half_h

pub fn draw_mono_text(center: Vec2, text: &str, half_h: f32, col: Color, aa_px: f32) {
    let n = text.chars().count();
    if n == 0 {
        return;
    }
    let adv = half_h * MONO_ADVANCE_RATIO;
    let total_span = (n.saturating_sub(1) as f32) * adv;
    let start_x = center.x - total_span * 0.5;
    let sw = (half_h * 0.44).max(1.20);

    for (i, ch) in text.chars().enumerate() {
        let gc = Vec2::new(start_x + i as f32 * adv, center.y);
        draw_mono_glyph(gc, ch, half_h, sw, col, aa_px);
    }
}

pub fn draw_mono_text_left(origin: Vec2, text: &str, half_h: f32, col: Color, aa_px: f32) {
    let adv = half_h * MONO_ADVANCE_RATIO;
    let half_cell = half_h * MONO_CELL_W_RATIO * 0.5;
    let sw = (half_h * 0.44).max(1.20);
    for (i, ch) in text.chars().enumerate() {
        let gc = Vec2::new(origin.x + half_cell + i as f32 * adv, origin.y);
        draw_mono_glyph(gc, ch, half_h, sw, col, aa_px);
    }
}

fn draw_mono_glyph(c: Vec2, ch: char, h: f32, sw: f32, col: Color, aa_px: f32) {
    // Normalized cell helper: x in [-0.5, +0.5], y in [-1.0, +1.0]
    let cw = h * MONO_CELL_W_RATIO;
    let pt = |nx: f32, ny: f32| Vec2::new(c.x + nx * cw, c.y + ny * h);

    match ch {
        'A' => {
            draw_aa_var_curve(&[pt(-0.48, 1.0), pt(-0.06, -1.0), pt(0.06, -1.0), pt(0.48, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.32, 0.34), pt(0.32, 0.34)], |_| sw * 0.94, col, aa_px);
        }
        'B' => {
            draw_aa_var_curve(&[pt(-0.46, 1.0), pt(-0.46, -1.0)], |_| sw, col, aa_px);
            let mut top = Vec::with_capacity(11);
            top.push(pt(-0.46, -1.0));
            for i in 0..=8 {
                let a = -FRAC_PI_2 + (i as f32 / 8.0) * PI;
                top.push(pt(0.04 + a.cos() * 0.40, -0.50 + a.sin() * 0.50));
            }
            top.push(pt(-0.46, 0.0));
            draw_aa_var_curve(&top, |_| sw, col, aa_px);

            let mut bot = Vec::with_capacity(11);
            bot.push(pt(-0.46, 0.0));
            for i in 0..=8 {
                let a = -FRAC_PI_2 + (i as f32 / 8.0) * PI;
                bot.push(pt(0.06 + a.cos() * 0.42, 0.50 + a.sin() * 0.50));
            }
            bot.push(pt(-0.46, 1.0));
            draw_aa_var_curve(&bot, |_| sw, col, aa_px);
        }
        'D' => {
            draw_aa_var_curve(&[pt(-0.46, 1.0), pt(-0.46, -1.0)], |_| sw, col, aa_px);
            let mut arc = Vec::with_capacity(14);
            arc.push(pt(-0.46, -1.0));
            for i in 0..=10 {
                let a = -FRAC_PI_2 + (i as f32 / 10.0) * PI;
                arc.push(pt(-0.04 + a.cos() * 0.50, a.sin() * 1.0));
            }
            arc.push(pt(-0.46, 1.0));
            draw_aa_var_curve(&arc, |_| sw, col, aa_px);
        }
        'E' => {
            draw_aa_var_curve(&[pt(0.46, -1.0), pt(-0.46, -1.0), pt(-0.46, 1.0), pt(0.46, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.46, 0.0), pt(0.32, 0.0)], |_| sw * 0.94, col, aa_px);
        }
        'F' => {
            draw_aa_var_curve(&[pt(0.46, -1.0), pt(-0.46, -1.0), pt(-0.46, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.46, 0.0), pt(0.32, 0.0)], |_| sw * 0.94, col, aa_px);
        }
        'G' => {
            // Bold monospaced rounded-stadium G with crisp inner horizontal spur
            let mut arc = Vec::with_capacity(22);
            for i in 0..=20 {
                let a = -0.36 - (i as f32 / 20.0) * (TAU - 0.56);
                arc.push(pt(a.cos() * 0.46, a.sin() * 1.0));
            }
            draw_aa_var_curve(&arc, |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.02, 0.12), pt(0.46, 0.12), pt(0.46, 0.96)], |_| sw * 0.95, col, aa_px);
        }
        'H' => {
            draw_aa_var_curve(&[pt(-0.46, -1.0), pt(-0.46, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.46, -1.0), pt(0.46, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.46, 0.0), pt(0.46, 0.0)], |_| sw * 0.94, col, aa_px);
        }
        'I' => {
            draw_aa_var_curve(&[pt(-0.36, -1.0), pt(0.36, -1.0)], |_| sw * 0.94, col, aa_px);
            draw_aa_var_curve(&[pt(0.0, -1.0), pt(0.0, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.36, 1.0), pt(0.36, 1.0)], |_| sw * 0.94, col, aa_px);
        }
        'K' => {
            draw_aa_var_curve(&[pt(-0.46, -1.0), pt(-0.46, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.46, -1.0), pt(-0.38, 0.08)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.14, -0.14), pt(0.48, 1.0)], |_| sw, col, aa_px);
        }
        'L' => {
            draw_aa_var_curve(&[pt(-0.44, -1.0), pt(-0.44, 1.0), pt(0.46, 1.0)], |_| sw, col, aa_px);
        }
        'N' => {
            draw_aa_var_curve(&[pt(-0.46, 1.0), pt(-0.46, -1.0), pt(0.46, 1.0), pt(0.46, -1.0)], |_| sw, col, aa_px);
        }
        'O' => {
            let mut ring = Vec::with_capacity(25);
            for i in 0..=24 {
                let a = (i as f32 / 24.0) * TAU;
                ring.push(pt(a.cos() * 0.46, a.sin() * 1.0));
            }
            draw_aa_var_curve(&ring, |_| sw, col, aa_px);
        }
        'R' => {
            draw_aa_var_curve(&[pt(-0.46, 1.0), pt(-0.46, -1.0)], |_| sw, col, aa_px);
            let mut bowl = Vec::with_capacity(11);
            bowl.push(pt(-0.46, -1.0));
            for i in 0..=8 {
                let a = -FRAC_PI_2 + (i as f32 / 8.0) * PI;
                bowl.push(pt(0.04 + a.cos() * 0.42, -0.46 + a.sin() * 0.54));
            }
            bowl.push(pt(-0.46, 0.08));
            draw_aa_var_curve(&bowl, |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.02, 0.08), pt(0.46, 1.0)], |_| sw, col, aa_px);
        }
        'S' => {
            let mut pts = Vec::with_capacity(18);
            for i in 0..=8 {
                let a = -0.22 - (i as f32 / 8.0) * (PI * 1.28);
                pts.push(pt(a.cos() * 0.44, -0.50 + a.sin() * 0.50));
            }
            for i in 1..=8 {
                let a = -FRAC_PI_2 + (i as f32 / 8.0) * (PI * 1.32);
                pts.push(pt(a.cos() * 0.46, 0.50 + a.sin() * 0.50));
            }
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        'T' => {
            draw_aa_var_curve(&[pt(-0.48, -1.0), pt(0.48, -1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.0, -1.0), pt(0.0, 1.0)], |_| sw, col, aa_px);
        }
        'W' => {
            draw_aa_var_curve(
                &[pt(-0.48, -1.0), pt(-0.26, 1.0), pt(0.0, -0.18), pt(0.26, 1.0), pt(0.48, -1.0)],
                |_| sw * 0.94,
                col,
                aa_px,
            );
        }
        'X' => {
            draw_aa_var_curve(&[pt(-0.46, -1.0), pt(0.46, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.46, -1.0), pt(-0.46, 1.0)], |_| sw, col, aa_px);
        }
        'Y' => {
            draw_aa_var_curve(&[pt(-0.48, -1.0), pt(0.0, 0.04), pt(0.48, -1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.0, 0.02), pt(0.0, 1.0)], |_| sw, col, aa_px);
        }
        'C' => {
            let mut pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let a = -0.58 - (i as f32 / 12.0) * (TAU - 1.16);
                pts.push(pt(a.cos() * 0.46, a.sin() * 1.0));
            }
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        'J' => {
            let mut pts = Vec::with_capacity(14);
            pts.push(pt(0.34, -1.0));
            pts.push(pt(0.34, 0.48));
            for i in 0..=8 {
                let a = (i as f32 / 8.0) * PI;
                pts.push(pt(-0.06 + a.cos() * 0.40, 0.48 + a.sin() * 0.52));
            }
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        'M' => {
            draw_aa_var_curve(
                &[
                    pt(-0.48, 1.0),
                    pt(-0.48, -1.0),
                    pt(0.0, 0.12),
                    pt(0.48, -1.0),
                    pt(0.48, 1.0),
                ],
                |_| sw,
                col,
                aa_px,
            );
        }
        'P' => {
            draw_aa_var_curve(&[pt(-0.42, -1.0), pt(-0.42, 1.0)], |_| sw, col, aa_px);
            let mut pts = Vec::with_capacity(14);
            pts.push(pt(-0.42, -1.0));
            for i in 0..=10 {
                let a = -FRAC_PI_2 + (i as f32 / 10.0) * PI;
                pts.push(pt(0.02 + a.cos() * 0.44, -0.46 + a.sin() * 0.54));
            }
            pts.push(pt(-0.42, 0.08));
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        'Q' => {
            let mut pts = Vec::with_capacity(22);
            for i in 0..=20 {
                let a = (i as f32 / 20.0) * TAU;
                pts.push(pt(a.cos() * 0.48, a.sin() * 1.0));
            }
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(0.10, 0.42), pt(0.52, 1.08)], |_| sw, col, aa_px);
        }
        'U' => {
            let mut pts = Vec::with_capacity(16);
            pts.push(pt(-0.46, -1.0));
            pts.push(pt(-0.46, 0.44));
            for i in 0..=10 {
                let a = PI - (i as f32 / 10.0) * PI;
                pts.push(pt(a.cos() * 0.46, 0.44 + a.sin() * 0.56));
            }
            pts.push(pt(0.46, -1.0));
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        'V' => {
            draw_aa_var_curve(&[pt(-0.48, -1.0), pt(0.0, 1.0), pt(0.48, -1.0)], |_| sw, col, aa_px);
        }
        'Z' => {
            draw_aa_var_curve(
                &[pt(-0.46, -1.0), pt(0.46, -1.0), pt(-0.46, 1.0), pt(0.46, 1.0)],
                |_| sw,
                col,
                aa_px,
            );
        }
        '0' => {
            let mut pts = Vec::with_capacity(22);
            for i in 0..=20 {
                let a = (i as f32 / 20.0) * TAU;
                pts.push(pt(a.cos() * 0.45, a.sin() * 1.0));
            }
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        '9' => {
            let mut bowl = Vec::with_capacity(18);
            for i in 0..=16 {
                let a = (i as f32 / 16.0) * TAU;
                bowl.push(pt(a.cos() * 0.45, -0.44 + a.sin() * 0.56));
            }
            draw_aa_var_curve(&bowl, |_| sw, col, aa_px);
            let mut tail = Vec::with_capacity(12);
            tail.push(pt(0.45, -0.44));
            for i in 0..=10 {
                let a = (i as f32 / 10.0) * (PI * 0.85);
                tail.push(pt(a.cos() * 0.45, 0.25 + a.sin() * 0.75));
            }
            draw_aa_var_curve(&tail, |_| sw, col, aa_px);
        }
        '.' => {
            draw_aa_circle(pt(0.0, 0.88), sw * 0.65, col, aa_px);
        }
        '!' => {
            draw_aa_var_curve(&[pt(0.0, -1.0), pt(0.0, 0.34)], |_| sw, col, aa_px);
            draw_aa_circle(pt(0.0, 0.88), sw * 0.65, col, aa_px);
        }
        '1' => {
            // Strict monospaced '1' with crisp angled flag + full-width bottom bar
            draw_aa_var_curve(&[pt(-0.36, -0.52), pt(0.04, -1.0), pt(0.04, 1.0)], |_| sw, col, aa_px);
            draw_aa_var_curve(&[pt(-0.42, 1.0), pt(0.46, 1.0)], |_| sw * 0.94, col, aa_px);
        }
        '2' => {
            let mut pts = Vec::with_capacity(14);
            for i in 0..=8 {
                let a = PI + (i as f32 / 8.0) * (PI * 1.14);
                pts.push(pt(a.cos() * 0.45, -0.46 + a.sin() * 0.54));
            }
            pts.push(pt(-0.46, 1.0));
            pts.push(pt(0.46, 1.0));
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        '3' => {
            let mut top = Vec::with_capacity(10);
            for i in 0..=8 {
                let a = -PI * 0.78 + (i as f32 / 8.0) * (PI * 1.28);
                top.push(pt(-0.02 + a.cos() * 0.44, -0.50 + a.sin() * 0.50));
            }
            draw_aa_var_curve(&top, |_| sw, col, aa_px);
            let mut bot = Vec::with_capacity(10);
            for i in 0..=8 {
                let a = -FRAC_PI_2 + (i as f32 / 8.0) * (PI * 1.32);
                bot.push(pt(-0.02 + a.cos() * 0.46, 0.50 + a.sin() * 0.50));
            }
            draw_aa_var_curve(&bot, |_| sw, col, aa_px);
        }
        '4' => {
            draw_aa_var_curve(&[pt(0.24, 1.0), pt(0.24, -1.0), pt(-0.46, 0.28), pt(0.48, 0.28)], |_| sw, col, aa_px);
        }
        '5' => {
            let mut pts = Vec::with_capacity(15);
            pts.push(pt(0.44, -1.0));
            pts.push(pt(-0.42, -1.0));
            pts.push(pt(-0.42, -0.14));
            for i in 0..=10 {
                let a = -PI * 0.65 + (i as f32 / 10.0) * (PI * 1.48);
                pts.push(pt(-0.02 + a.cos() * 0.46, 0.42 + a.sin() * 0.58));
            }
            draw_aa_var_curve(&pts, |_| sw, col, aa_px);
        }
        '6' => {
            let mut top = Vec::with_capacity(12);
            for i in 0..=10 {
                let a = -0.35 - (i as f32 / 10.0) * (PI * 0.85);
                top.push(pt(a.cos() * 0.45, -0.25 + a.sin() * 0.75));
            }
            top.push(pt(-0.45, 0.44));
            draw_aa_var_curve(&top, |_| sw, col, aa_px);
            let mut bowl = Vec::with_capacity(18);
            for i in 0..=16 {
                let a = (i as f32 / 16.0) * TAU;
                bowl.push(pt(a.cos() * 0.45, 0.44 + a.sin() * 0.56));
            }
            draw_aa_var_curve(&bowl, |_| sw, col, aa_px);
        }
        '7' => {
            draw_aa_var_curve(&[pt(-0.46, -1.0), pt(0.46, -1.0), pt(-0.14, 1.0)], |_| sw, col, aa_px);
        }
        '8' => {
            let mut top = Vec::with_capacity(18);
            for i in 0..=16 {
                let a = (i as f32 / 16.0) * TAU;
                top.push(pt(a.cos() * 0.42, -0.52 + a.sin() * 0.48));
            }
            draw_aa_var_curve(&top, |_| sw, col, aa_px);
            let mut bot = Vec::with_capacity(18);
            for i in 0..=16 {
                let a = (i as f32 / 16.0) * TAU;
                bot.push(pt(a.cos() * 0.46, 0.48 + a.sin() * 0.52));
            }
            draw_aa_var_curve(&bot, |_| sw, col, aa_px);
        }
        _ => {}
    }
}

// ── Shared Geometry Helpers ────────────────────────────────────────────────

fn dir_vec(dir: StickDir) -> (f32, f32) {
    match dir {
        StickDir::Up => (0.0, -1.0),
        StickDir::Down => (0.0, 1.0),
        StickDir::Left => (-1.0, 0.0),
        StickDir::Right => (1.0, 0.0),
    }
}

fn draw_dir_tri(center: Vec2, dx: f32, dy: f32, half_len: f32, half_w: f32, col: Color, aa_px: f32) {
    let px = -dy;
    let py = dx;
    let tip = Vec2::new(center.x + dx * half_len, center.y + dy * half_len);
    let bl = Vec2::new(center.x - dx * half_len * 0.75 + px * half_w, center.y - dy * half_len * 0.75 + py * half_w);
    let br = Vec2::new(center.x - dx * half_len * 0.75 - px * half_w, center.y - dy * half_len * 0.75 - py * half_w);
    let tc = Vec2::new((tip.x + bl.x + br.x) / 3.0, (tip.y + bl.y + br.y) / 3.0);
    draw_aa_polygon(tc, &[tip, bl, br], col, aa_px);
}

fn rounded_quad_pts(c: Vec2, hw: f32, hh: f32, r_tl: f32, r_tr: f32, r_br: f32, r_bl: f32) -> Vec<Vec2> {
    let r_tl = r_tl.min(hw).min(hh);
    let r_tr = r_tr.min(hw).min(hh);
    let r_br = r_br.min(hw).min(hh);
    let r_bl = r_bl.min(hw).min(hh);
    let corners = [
        (c.x + hw - r_tr, c.y - hh + r_tr, -FRAC_PI_2, 0.0, r_tr),
        (c.x + hw - r_br, c.y + hh - r_br, 0.0, FRAC_PI_2, r_br),
        (c.x - hw + r_bl, c.y + hh - r_bl, FRAC_PI_2, PI, r_bl),
        (c.x - hw + r_tl, c.y - hh + r_tl, PI, PI * 1.5, r_tl),
    ];
    let mut pts = Vec::with_capacity(28);
    for (cx, cy, a0, a1, rad) in corners {
        for i in 0..=5 {
            let a = a0 + (a1 - a0) * (i as f32 / 5.0);
            pts.push(Vec2::new(cx + a.cos() * rad, cy + a.sin() * rad));
        }
    }
    pts
}

fn draw_arc_ring(c: Vec2, r: f32, a0: f32, a1: f32, width: f32, col: Color, aa_px: f32) {
    let span = (a1 - a0).abs();
    if span < 0.01 {
        return;
    }
    let segs = ((span / TAU * 36.0).ceil() as usize).clamp(6, 40);
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
        pts.push(Vec2::new(c.x + a.cos() * r, c.y + a.sin() * r));
    }
    draw_aa_var_curve(&pts, |_| width, col, aa_px);
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn with_a(c: Color, alpha: f32) -> Color {
    Color {
        a: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        ..c
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
