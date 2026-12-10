//! Responsive viewport and minimal functional greybox primitives for Elements (元素).
//! Mechanics-only visualization: clean geometric shapes, color-coded elements, zero text.

use crate::model::{Element, Form, ShapeKind, StageTheme};
use raylib_sys::{self as ffi, Color, Rectangle, Vector2};
use std::f32::consts::TAU;

pub const VIEW_H: f32 = 480.0;

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub scale: f32,
    pub virtual_w: f32,
    pub virtual_h: f32,
}

pub fn viewport() -> Viewport {
    let (sw, sh) = unsafe {
        if cfg!(target_os = "macos") {
            (ffi::GetRenderWidth().max(1) as f32, ffi::GetRenderHeight().max(1) as f32)
        } else {
            (ffi::GetScreenWidth().max(1) as f32, ffi::GetScreenHeight().max(1) as f32)
        }
    };
    let scale = sh / VIEW_H;
    let virtual_w = sw / scale;
    Viewport {
        scale,
        virtual_w,
        virtual_h: VIEW_H,
    }
}

pub fn camera_for_screen(v: Viewport) -> ffi::Camera2D {
    ffi::Camera2D {
        offset: Vector2 { x: 0.0, y: 0.0 },
        target: Vector2 { x: 0.0, y: 0.0 },
        rotation: 0.0,
        zoom: v.scale,
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

/// Clean functional greybox palette per stage (no decorative art styling).
pub struct Palette {
    pub bg: Color,
    pub grid: Color,
    pub solid: Color,
    pub solid_top: Color,
    pub wall: Color,
}

pub fn stage_palette(theme: StageTheme, restore: f32) -> Palette {
    let _ = (theme, restore);
    Palette {
        bg: rgb(242, 244, 247),
        grid: rgb(226, 230, 236),
        solid: rgb(118, 126, 138),
        solid_top: rgb(88, 96, 108),
        wall: rgb(146, 154, 166),
    }
}

pub fn element_color(e: Element) -> Color {
    match e {
        Element::Water => rgb(36, 158, 235),
        Element::Wind => rgb(56, 198, 162),
        Element::Fire => rgb(235, 72, 46),
        Element::Earth => rgb(158, 108, 64),
    }
}

pub fn form_colors(f: Form) -> (Color, Color) {
    match f {
        Form::Origin => (rgb(66, 74, 88), rgb(220, 226, 234)),
        Form::Water => (rgb(36, 158, 235), rgb(186, 232, 255)),
        Form::Wind => (rgb(56, 198, 162), rgb(210, 248, 238)),
        Form::Fire => (rgb(235, 72, 46), rgb(255, 208, 64)),
        Form::Earth => (rgb(158, 108, 64), rgb(112, 74, 42)),
        Form::Blaze => (rgb(255, 112, 24), rgb(255, 232, 86)),
        Form::Mud => (rgb(122, 82, 48), rgb(174, 130, 88)),
        Form::Ceramic => (rgb(206, 68, 48), rgb(248, 224, 186)),
        Form::Bubble => (rgb(84, 198, 246), rgb(240, 252, 255)),
        Form::Steam => (rgb(206, 220, 234), rgb(242, 248, 255)),
    }
}

pub fn rect_fill(x: f32, y: f32, w: f32, h: f32, col: Color) {
    unsafe {
        ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, col);
    }
}

pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, roundness: f32, col: Color) {
    unsafe {
        ffi::DrawRectangleRounded(Rectangle { x, y, width: w, height: h }, roundness, 8, col);
    }
}

pub fn rounded_rect_lines(x: f32, y: f32, w: f32, h: f32, roundness: f32, thick: f32, col: Color) {
    unsafe {
        ffi::DrawRectangleRoundedLinesEx(Rectangle { x, y, width: w, height: h }, roundness, 8, thick, col);
    }
}

pub fn circle(x: f32, y: f32, r: f32, col: Color) {
    unsafe {
        ffi::DrawCircleV(Vector2 { x, y }, r, col);
    }
}

pub fn circle_ring(x: f32, y: f32, inner_r: f32, outer_r: f32, col: Color) {
    unsafe {
        ffi::DrawRing(Vector2 { x, y }, inner_r, outer_r, 0.0, 360.0, 28, col);
    }
}

pub fn line_ex(x1: f32, y1: f32, x2: f32, y2: f32, thick: f32, col: Color) {
    unsafe {
        ffi::DrawLineEx(Vector2 { x: x1, y: y1 }, Vector2 { x: x2, y: y2 }, thick, col);
    }
}

pub fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
    unsafe {
        ffi::DrawTriangle(
            Vector2 { x: a.0, y: a.1 },
            Vector2 { x: b.0, y: b.1 },
            Vector2 { x: c.0, y: c.1 },
            col,
        );
    }
}

/// Functional element symbol (Water / Wind / Fire / Earth).
pub fn draw_element_icon(cx: f32, cy: f32, r: f32, elem: Element, active: bool) {
    let col = if active { element_color(elem) } else { rgb(188, 194, 204) };
    let hi = rgb(255, 255, 255);
    match elem {
        Element::Water => {
            circle(cx, cy + r * 0.22, r * 0.58, col);
            tri((cx, cy - r * 0.85), (cx - r * 0.52, cy + r * 0.08), (cx + r * 0.52, cy + r * 0.08), col);
        }
        Element::Wind => {
            let t = (r * 0.2).max(2.0);
            line_ex(cx - r * 0.72, cy - r * 0.28, cx + r * 0.52, cy - r * 0.28, t, col);
            line_ex(cx - r * 0.80, cy + r * 0.10, cx + r * 0.72, cy + r * 0.10, t, col);
            line_ex(cx - r * 0.48, cy + r * 0.48, cx + r * 0.40, cy + r * 0.48, t, col);
        }
        Element::Fire => {
            circle(cx, cy + r * 0.24, r * 0.58, col);
            tri((cx, cy - r * 0.88), (cx - r * 0.55, cy + r * 0.18), (cx + r * 0.55, cy + r * 0.18), col);
            circle(cx, cy + r * 0.30, r * 0.26, if active { rgb(255, 224, 64) } else { hi });
        }
        Element::Earth => {
            rounded_rect(cx - r * 0.68, cy - r * 0.22, r * 1.36, r * 0.88, 0.25, col);
            tri((cx, cy - r * 0.80), (cx - r * 0.68, cy + r * 0.22), (cx + r * 0.68, cy + r * 0.22), col);
        }
    }
}

pub fn draw_element_glyph_white(cx: f32, cy: f32, r: f32, elem: Element) {
    let col = rgb(255, 255, 255);
    match elem {
        Element::Water => {
            circle(cx, cy + r * 0.22, r * 0.58, col);
            tri((cx, cy - r * 0.85), (cx - r * 0.52, cy + r * 0.08), (cx + r * 0.52, cy + r * 0.08), col);
        }
        Element::Wind => {
            let t = (r * 0.2).max(2.0);
            line_ex(cx - r * 0.72, cy - r * 0.28, cx + r * 0.52, cy - r * 0.28, t, col);
            line_ex(cx - r * 0.80, cy + r * 0.10, cx + r * 0.72, cy + r * 0.10, t, col);
            line_ex(cx - r * 0.48, cy + r * 0.48, cx + r * 0.40, cy + r * 0.48, t, col);
        }
        Element::Fire => {
            circle(cx, cy + r * 0.24, r * 0.58, col);
            tri((cx, cy - r * 0.88), (cx - r * 0.55, cy + r * 0.18), (cx + r * 0.55, cy + r * 0.18), col);
        }
        Element::Earth => {
            rounded_rect(cx - r * 0.68, cy - r * 0.22, r * 1.36, r * 0.88, 0.25, col);
            tri((cx, cy - r * 0.80), (cx - r * 0.68, cy + r * 0.22), (cx + r * 0.68, cy + r * 0.22), col);
        }
    }
}

pub fn draw_shape_icon(cx: f32, cy: f32, r: f32, shape: ShapeKind, col: Color) {
    match shape {
        ShapeKind::Stairs => {
            rect_fill(cx - r * 0.8, cy + r * 0.22, r * 1.6, r * 0.45, col);
            rect_fill(cx - r * 0.26, cy - r * 0.22, r * 1.06, r * 0.46, col);
            rect_fill(cx + r * 0.24, cy - r * 0.66, r * 0.56, r * 0.46, col);
        }
        ShapeKind::Bridge => {
            rect_fill(cx - r * 0.90, cy - r * 0.24, r * 1.80, r * 0.42, col);
            rect_fill(cx - r * 0.84, cy + r * 0.08, r * 0.30, r * 0.48, col);
            rect_fill(cx + r * 0.54, cy + r * 0.08, r * 0.30, r * 0.48, col);
        }
        ShapeKind::Ramp => {
            tri((cx + r * 0.82, cy - r * 0.62), (cx - r * 0.82, cy + r * 0.62), (cx + r * 0.82, cy + r * 0.62), col);
        }
        ShapeKind::Block => {
            rect_fill(cx - r * 0.65, cy - r * 0.65, r * 1.3, r * 1.3, col);
        }
        ShapeKind::Gear => {
            circle(cx, cy, r * 0.56, col);
            for k in 0..6 {
                let ang = k as f32 * TAU / 6.0;
                circle(cx + ang.cos() * r * 0.66, cy + ang.sin() * r * 0.66, r * 0.20, col);
            }
            circle(cx, cy, r * 0.24, rgb(242, 244, 247));
        }
    }
}

pub fn draw_play_icon(cx: f32, cy: f32, r: f32, col: Color) {
    tri(
        (cx - r * 0.45, cy - r * 0.72),
        (cx - r * 0.45, cy + r * 0.72),
        (cx + r * 0.78, cy),
        col,
    );
}

pub fn draw_restart_icon(cx: f32, cy: f32, r: f32, col: Color) {
    unsafe {
        ffi::DrawRing(Vector2 { x: cx, y: cy }, r * 0.56, r * 0.86, 40.0, 325.0, 24, col);
    }
    tri(
        (cx + r * 0.68, cy - r * 0.62),
        (cx + r * 0.16, cy - r * 0.56),
        (cx + r * 0.66, cy - r * 0.06),
        col,
    );
}

pub fn draw_sound_icon(cx: f32, cy: f32, r: f32, muted: bool, col: Color) {
    rect_fill(cx - r * 0.72, cy - r * 0.28, r * 0.44, r * 0.56, col);
    tri((cx - r * 0.36, cy - r * 0.26), (cx - r * 0.36, cy + r * 0.26), (cx + r * 0.18, cy - r * 0.64), col);
    tri((cx - r * 0.36, cy + r * 0.26), (cx + r * 0.18, cy + r * 0.64), (cx + r * 0.18, cy - r * 0.64), col);
    if muted {
        line_ex(cx + r * 0.32, cy - r * 0.32, cx + r * 0.82, cy + r * 0.32, 2.8, rgb(225, 62, 62));
        line_ex(cx + r * 0.82, cy - r * 0.32, cx + r * 0.32, cy + r * 0.32, 2.8, rgb(225, 62, 62));
    } else {
        unsafe {
            ffi::DrawRing(Vector2 { x: cx + r * 0.12, y: cy }, r * 0.34, r * 0.50, -50.0, 50.0, 12, col);
            ffi::DrawRing(Vector2 { x: cx + r * 0.12, y: cy }, r * 0.62, r * 0.78, -50.0, 50.0, 12, col);
        }
    }
}

pub fn draw_stages_icon(cx: f32, cy: f32, r: f32, col: Color) {
    for row in 0..2 {
        for col_i in 0..3 {
            let x = cx + (col_i as f32 - 1.0) * r * 0.68;
            let y = cy + (row as f32 - 0.5) * r * 0.68;
            circle(x, y, r * 0.22, col);
        }
    }
}
