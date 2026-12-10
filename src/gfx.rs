//! Responsive viewport, LocoRoco-inspired color palettes, and pure vector
//! drawing primitives. Strictly ZERO text rendering anywhere.

use crate::model::{Element, Form, ShapeKind, StageTheme};
use raylib_sys::{self as ffi, Color, Rectangle, Vector2};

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

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
        a: (a.a as f32 + (b.a as f32 - a.a as f32) * t) as u8,
    }
}

pub struct Palette {
    pub sky_top: Color,
    pub sky_bot: Color,
    pub hill_far: Color,
    pub hill_near: Color,
    pub ground_top: Color,
    pub ground_body: Color,
    pub accent: Color,
}

pub fn stage_palette(theme: StageTheme, restore: f32) -> Palette {
    match theme {
        StageTheme::DripCreek => Palette {
            sky_top: rgb(162, 232, 255),
            sky_bot: rgb(224, 249, 255),
            hill_far: rgb(142, 224, 178),
            hill_near: rgb(104, 212, 118),
            ground_top: rgb(122, 217, 87),
            ground_body: rgb(235, 206, 134),
            accent: rgb(46, 196, 241),
        },
        StageTheme::BreezeMeadow => Palette {
            sky_top: rgb(118, 208, 255),
            sky_bot: rgb(216, 244, 255),
            hill_far: rgb(186, 232, 136),
            hill_near: rgb(166, 226, 46),
            ground_top: rgb(247, 232, 102),
            ground_body: rgb(146, 208, 92),
            accent: rgb(168, 240, 212),
        },
        StageTheme::CrackleThicket => Palette {
            sky_top: rgb(62, 40, 102),
            sky_bot: rgb(122, 68, 128),
            hill_far: rgb(56, 52, 92),
            hill_near: rgb(46, 64, 87),
            ground_top: rgb(118, 86, 72),
            ground_body: rgb(58, 46, 62),
            accent: rgb(255, 107, 53),
        },
        StageTheme::ClayTerraces => Palette {
            sky_top: rgb(255, 202, 140),
            sky_bot: rgb(255, 235, 196),
            hill_far: rgb(238, 168, 118),
            hill_near: rgb(217, 142, 84),
            ground_top: rgb(228, 148, 86),
            ground_body: rgb(176, 94, 59),
            accent: rgb(217, 83, 56),
        },
        StageTheme::SymphonyWorkshop => Palette {
            sky_top: rgb(236, 226, 208),
            sky_bot: rgb(248, 243, 232),
            hill_far: rgb(196, 188, 178),
            hill_near: rgb(148, 158, 174),
            ground_top: rgb(230, 169, 62),
            ground_body: rgb(75, 101, 132),
            accent: rgb(255, 196, 54),
        },
        StageTheme::RainbowPeak => {
            let dim = Palette {
                sky_top: rgb(48, 52, 74),
                sky_bot: rgb(88, 92, 116),
                hill_far: rgb(72, 76, 96),
                hill_near: rgb(60, 64, 82),
                ground_top: rgb(120, 124, 142),
                ground_body: rgb(78, 82, 98),
                accent: rgb(255, 217, 61),
            };
            let bright = Palette {
                sky_top: rgb(92, 192, 255),
                sky_bot: rgb(255, 224, 240),
                hill_far: rgb(168, 230, 207),
                hill_near: rgb(255, 186, 136),
                ground_top: rgb(255, 217, 61),
                ground_body: rgb(124, 210, 245),
                accent: rgb(255, 102, 166),
            };
            Palette {
                sky_top: lerp_color(dim.sky_top, bright.sky_top, restore),
                sky_bot: lerp_color(dim.sky_bot, bright.sky_bot, restore),
                hill_far: lerp_color(dim.hill_far, bright.hill_far, restore),
                hill_near: lerp_color(dim.hill_near, bright.hill_near, restore),
                ground_top: lerp_color(dim.ground_top, bright.ground_top, restore),
                ground_body: lerp_color(dim.ground_body, bright.ground_body, restore),
                accent: bright.accent,
            }
        }
    }
}

pub fn element_color(e: Element) -> Color {
    match e {
        Element::Water => rgb(46, 196, 241),
        Element::Wind => rgb(138, 232, 200),
        Element::Fire => rgb(255, 90, 44),
        Element::Earth => rgb(184, 115, 68),
    }
}

pub fn form_colors(f: Form) -> (Color, Color) {
    match f {
        Form::Origin => (rgb(255, 251, 238), rgb(255, 218, 128)),
        Form::Water => (rgb(46, 196, 241), rgb(218, 248, 255)),
        Form::Wind => (rgb(168, 242, 218), rgb(255, 255, 255)),
        Form::Fire => (rgb(255, 90, 44), rgb(255, 224, 72)),
        Form::Earth => (rgb(184, 115, 68), rgb(126, 76, 44)),
        Form::Blaze => (rgb(255, 108, 26), rgb(255, 245, 178)),
        Form::Mud => (rgb(138, 90, 59), rgb(198, 152, 112)),
        Form::Ceramic => (rgb(217, 83, 56), rgb(255, 234, 196)),
        Form::Bubble => (rgb(112, 228, 255), rgb(246, 255, 255)),
        Form::Steam => (rgb(238, 246, 252), rgb(190, 218, 240)),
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

/// Pure vector icon for each of the four elements (Water, Wind, Fire, Earth).
pub fn draw_element_icon(cx: f32, cy: f32, r: f32, elem: Element, active: bool) {
    let col = if active { element_color(elem) } else { rgba(210, 216, 224, 180) };
    let hi = if active { rgba(255, 255, 255, 210) } else { rgba(255, 255, 255, 90) };
    match elem {
        Element::Water => {
            // Classic plump teardrop
            circle(cx, cy + r * 0.22, r * 0.62, col);
            tri(
                (cx, cy - r * 0.88),
                (cx - r * 0.56, cy + r * 0.06),
                (cx + r * 0.56, cy + r * 0.06),
                col,
            );
            circle(cx - r * 0.18, cy + r * 0.12, r * 0.18, hi);
        }
        Element::Wind => {
            // Flowing three-swirl gust
            let thick = (r * 0.22).max(2.0);
            line_ex(cx - r * 0.72, cy - r * 0.28, cx + r * 0.45, cy - r * 0.28, thick, col);
            circle_ring(cx + r * 0.44, cy - r * 0.48, r * 0.12, r * 0.28, col);
            line_ex(cx - r * 0.82, cy + r * 0.14, cx + r * 0.68, cy + r * 0.14, thick, col);
            line_ex(cx - r * 0.48, cy + r * 0.52, cx + r * 0.35, cy + r * 0.52, thick, hi);
        }
        Element::Fire => {
            // Playful rounded flame
            circle(cx, cy + r * 0.24, r * 0.62, col);
            tri(
                (cx, cy - r * 0.92),
                (cx - r * 0.58, cy + r * 0.18),
                (cx + r * 0.58, cy + r * 0.18),
                col,
            );
            tri(
                (cx - r * 0.48, cy - r * 0.42),
                (cx - r * 0.68, cy + r * 0.22),
                (cx - r * 0.06, cy + r * 0.12),
                col,
            );
            circle(cx, cy + r * 0.34, r * 0.32, if active { rgb(255, 224, 72) } else { hi });
        }
        Element::Earth => {
            // Rounded mountain / clay pebble
            rounded_rect(cx - r * 0.72, cy - r * 0.24, r * 1.44, r * 0.96, 0.45, col);
            tri(
                (cx - r * 0.12, cy - r * 0.82),
                (cx - r * 0.76, cy + r * 0.25),
                (cx + r * 0.52, cy + r * 0.25),
                col,
            );
            circle(cx - r * 0.24, cy + r * 0.18, r * 0.16, hi);
            circle(cx + r * 0.28, cy + r * 0.32, r * 0.12, rgba(90, 50, 26, 120));
        }
    }
}

/// High-contrast white vector glyph for element icons placed on colored medallions (e.g. Store icon).
pub fn draw_element_glyph_white(cx: f32, cy: f32, r: f32, elem: Element) {
    let col = rgb(255, 255, 255);
    let soft = rgba(255, 255, 255, 195);
    match elem {
        Element::Water => {
            circle(cx, cy + r * 0.22, r * 0.62, col);
            tri(
                (cx, cy - r * 0.88),
                (cx - r * 0.56, cy + r * 0.06),
                (cx + r * 0.56, cy + r * 0.06),
                col,
            );
            circle(cx - r * 0.16, cy + r * 0.16, r * 0.16, rgb(46, 196, 241));
        }
        Element::Wind => {
            let thick = (r * 0.22).max(3.0);
            line_ex(cx - r * 0.72, cy - r * 0.28, cx + r * 0.45, cy - r * 0.28, thick, col);
            circle_ring(cx + r * 0.44, cy - r * 0.48, r * 0.12, r * 0.28, col);
            line_ex(cx - r * 0.82, cy + r * 0.14, cx + r * 0.68, cy + r * 0.14, thick, col);
            line_ex(cx - r * 0.48, cy + r * 0.52, cx + r * 0.35, cy + r * 0.52, thick, soft);
        }
        Element::Fire => {
            circle(cx, cy + r * 0.24, r * 0.62, col);
            tri(
                (cx, cy - r * 0.92),
                (cx - r * 0.58, cy + r * 0.18),
                (cx + r * 0.58, cy + r * 0.18),
                col,
            );
            circle(cx, cy + r * 0.34, r * 0.28, rgb(255, 224, 72));
        }
        Element::Earth => {
            rounded_rect(cx - r * 0.72, cy - r * 0.20, r * 1.44, r * 0.92, 0.45, col);
            tri(
                (cx - r * 0.10, cy - r * 0.82),
                (cx - r * 0.74, cy + r * 0.25),
                (cx + r * 0.54, cy + r * 0.25),
                col,
            );
        }
    }
}

/// Pure vector silhouette icon for each learned clay shape.
pub fn draw_shape_icon(cx: f32, cy: f32, r: f32, shape: ShapeKind, col: Color) {
    match shape {
        ShapeKind::Stairs => {
            rounded_rect(cx - r * 0.8, cy + r * 0.22, r * 1.6, r * 0.45, 0.3, col);
            rounded_rect(cx - r * 0.26, cy - r * 0.22, r * 1.06, r * 0.46, 0.3, col);
            rounded_rect(cx + r * 0.24, cy - r * 0.66, r * 0.56, r * 0.46, 0.3, col);
        }
        ShapeKind::Bridge => {
            rounded_rect(cx - r * 0.92, cy - r * 0.25, r * 1.84, r * 0.44, 0.45, col);
            rounded_rect(cx - r * 0.85, cy + r * 0.05, r * 0.34, r * 0.52, 0.3, col);
            rounded_rect(cx + r * 0.51, cy + r * 0.05, r * 0.34, r * 0.52, 0.3, col);
        }
        ShapeKind::Ramp => {
            tri(
                (cx + r * 0.82, cy - r * 0.62),
                (cx - r * 0.82, cy + r * 0.62),
                (cx + r * 0.82, cy + r * 0.62),
                col,
            );
        }
        ShapeKind::Block => {
            rounded_rect(cx - r * 0.65, cy - r * 0.65, r * 1.3, r * 1.3, 0.28, col);
        }
        ShapeKind::Gear => {
            circle(cx, cy, r * 0.58, col);
            for k in 0..6 {
                let ang = k as f32 * std::f32::consts::TAU / 6.0;
                circle(cx + ang.cos() * r * 0.66, cy + ang.sin() * r * 0.66, r * 0.22, col);
            }
            circle(cx, cy, r * 0.24, rgb(255, 250, 240));
        }
    }
}

/// Cute expressive LocoRoco face (two glossy eyes, rosy cheeks, mood mouth).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceMood {
    Happy,
    Excited,
    Focused,
    Scared,
    Stunned,
    Fierce,
}

pub fn draw_face(cx: f32, cy: f32, scale: f32, look_x: f32, mood: FaceMood) {
    let eye_sep = 6.2 * scale;
    let lx = look_x.clamp(-1.0, 1.0) * 2.4 * scale;
    let ex_l = cx - eye_sep + lx;
    let ex_r = cx + eye_sep + lx;
    let ey = cy - 2.0 * scale;

    // Rosy cheeks
    circle(cx - eye_sep * 1.35 + lx * 0.5, cy + 3.8 * scale, 3.2 * scale, rgba(255, 118, 138, 130));
    circle(cx + eye_sep * 1.35 + lx * 0.5, cy + 3.8 * scale, 3.2 * scale, rgba(255, 118, 138, 130));

    let dark = rgb(36, 30, 44);
    match mood {
        FaceMood::Stunned => {
            // Spiral / X eyes
            for ex in [ex_l, ex_r] {
                line_ex(ex - 2.5 * scale, ey - 2.5 * scale, ex + 2.5 * scale, ey + 2.5 * scale, 2.0 * scale, dark);
                line_ex(ex + 2.5 * scale, ey - 2.5 * scale, ex - 2.5 * scale, ey + 2.5 * scale, 2.0 * scale, dark);
            }
            circle(cx + lx, cy + 5.2 * scale, 2.8 * scale, dark);
        }
        FaceMood::Scared => {
            circle(ex_l, ey, 3.8 * scale, rgb(255, 255, 255));
            circle(ex_r, ey, 3.8 * scale, rgb(255, 255, 255));
            circle(ex_l, ey, 1.8 * scale, dark);
            circle(ex_r, ey, 1.8 * scale, dark);
            circle(cx + lx, cy + 6.0 * scale, 3.4 * scale, dark);
        }
        _ => {
            // Glossy bead eyes
            let er = if mood == FaceMood::Excited { 3.3 * scale } else { 2.9 * scale };
            circle(ex_l, ey, er, dark);
            circle(ex_r, ey, er, dark);
            circle(ex_l - 0.9 * scale, ey - 1.0 * scale, 1.0 * scale, rgb(255, 255, 255));
            circle(ex_r - 0.9 * scale, ey - 1.0 * scale, 1.0 * scale, rgb(255, 255, 255));

            if mood == FaceMood::Fierce {
                line_ex(ex_l - 3.5 * scale, ey - 4.8 * scale, ex_l + 3.0 * scale, ey - 2.4 * scale, 2.0 * scale, dark);
                line_ex(ex_r + 3.5 * scale, ey - 4.8 * scale, ex_r - 3.0 * scale, ey - 2.4 * scale, 2.0 * scale, dark);
            }

            // Expressive mouth
            let my = cy + 4.4 * scale;
            match mood {
                FaceMood::Happy => {
                    line_ex(cx - 3.6 * scale + lx, my, cx + lx, my + 2.4 * scale, 2.0 * scale, dark);
                    line_ex(cx + lx, my + 2.4 * scale, cx + 3.6 * scale + lx, my, 2.0 * scale, dark);
                }
                FaceMood::Excited | FaceMood::Fierce => {
                    circle(cx + lx, my + 0.8 * scale, 3.5 * scale, dark);
                    circle(cx + lx, my + 2.2 * scale, 1.8 * scale, rgb(255, 116, 134));
                }
                FaceMood::Focused => {
                    line_ex(cx - 3.0 * scale + lx, my + 0.8 * scale, cx + 3.0 * scale + lx, my + 0.8 * scale, 2.0 * scale, dark);
                    // Cute little concentration tongue
                    circle(cx + 2.4 * scale + lx, my + 2.6 * scale, 1.8 * scale, rgb(255, 118, 140));
                }
                _ => {}
            }
        }
    }
}

/// Draw a pure-graphic Play triangle `▶`, Restart arrow `↺`, Speaker `🔊`, or Stage-grid icon.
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
    rounded_rect(cx - r * 0.72, cy - r * 0.28, r * 0.44, r * 0.56, 0.2, col);
    tri(
        (cx - r * 0.36, cy - r * 0.26),
        (cx - r * 0.36, cy + r * 0.26),
        (cx + r * 0.18, cy - r * 0.64),
        col,
    );
    tri(
        (cx - r * 0.36, cy + r * 0.26),
        (cx + r * 0.18, cy + r * 0.64),
        (cx + r * 0.18, cy - r * 0.64),
        col,
    );
    if muted {
        line_ex(cx + r * 0.32, cy - r * 0.32, cx + r * 0.82, cy + r * 0.32, 3.0, rgb(255, 82, 82));
        line_ex(cx + r * 0.82, cy - r * 0.32, cx + r * 0.32, cy + r * 0.32, 3.0, rgb(255, 82, 82));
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
            circle(x, y, r * 0.23, col);
        }
    }
}
