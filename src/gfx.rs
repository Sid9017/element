//! Authentic LocoRoco visual primitives built from reference gameplay frames:
//! - Bright white/pastel skies with scalloped pastel tree canopies & floating confetti
//! - Warm orange/deep-plum spotted organic terrain with dense cyan-teal spiky grass tufts
//! - Long-stemmed dahlia & purple-petal flowers, white fern fans, spiral tendrils, ribbon winds
//! - Pure crisp circular/gelatinous characters with compact minimalist faces & head sprouts
//! - Moja-inspired fuzzy black creatures and clean white thin-outline wordless thought bubbles.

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

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
        a: (a.a as f32 + (b.a as f32 - a.a as f32) * t) as u8,
    }
}

/// Authentic LocoRoco world palettes matching the daytime cream-white + orange-spotted
/// canopy stages and the indigo giant-moon night stage.
pub struct Palette {
    pub sky_top: Color,
    pub sky_bot: Color,
    pub canopy_back: Color,
    pub canopy_front: Color,
    pub bush_far: Color,
    pub bush_near: Color,
    pub terrain_base: Color,
    pub terrain_spot_a: Color,
    pub terrain_spot_b: Color,
    pub grass_tuft: Color,
    pub ribbon_a: Color,
    pub ribbon_b: Color,
    pub flower_main: Color,
    pub flower_tip: Color,
    pub giant_moon: Option<Color>,
    pub night: bool,
}

pub fn stage_palette(theme: StageTheme, restore: f32) -> Palette {
    match theme {
        // Stage 1 (Ref Image 1 & 2): Pure white-bright backdrop, periwinkle & mint scalloped
        // overhead canopy, iconic warm orange spotted terrain, teal spiky grass, red dahlias!
        StageTheme::DripCreek => Palette {
            sky_top: rgb(252, 253, 255),
            sky_bot: rgb(246, 251, 255),
            canopy_back: rgb(150, 166, 214),
            canopy_front: rgb(164, 224, 232),
            bush_far: rgb(166, 218, 228),
            bush_near: rgb(134, 174, 206),
            terrain_base: rgb(255, 148, 0),
            terrain_spot_a: rgb(255, 126, 0),
            terrain_spot_b: rgb(255, 172, 22),
            grass_tuft: rgb(18, 128, 146),
            ribbon_a: rgba(164, 228, 246, 150),
            ribbon_b: rgba(242, 186, 236, 130),
            flower_main: rgb(238, 62, 24),
            flower_tip: rgb(255, 118, 18),
            giant_moon: None,
            night: false,
        },
        // Stage 2 (Ref Image 2): Crisp sunlit white sky, pastel lavender/sky ribbons,
        // orange-gold spotted floating islands, purple long-petal blooms!
        StageTheme::BreezeMeadow => Palette {
            sky_top: rgb(255, 255, 252),
            sky_bot: rgb(240, 249, 255),
            canopy_back: rgb(214, 234, 248),
            canopy_front: rgb(234, 244, 252),
            bush_far: rgb(184, 214, 240),
            bush_near: rgb(146, 188, 226),
            terrain_base: rgb(255, 164, 8),
            terrain_spot_a: rgb(246, 134, 0),
            terrain_spot_b: rgb(255, 192, 34),
            grass_tuft: rgb(22, 134, 142),
            ribbon_a: rgba(154, 220, 255, 150),
            ribbon_b: rgba(232, 176, 248, 135),
            flower_main: rgb(156, 72, 198),
            flower_tip: rgb(224, 116, 238),
            giant_moon: None,
            night: false,
        },
        // Stage 3 (Ref Image 3!): Deep twilight indigo sky, HUGE creamy-gold moon,
        // translucent purple & pink wind ribbons, pitch-dark chocolate spotted hills!
        StageTheme::CrackleThicket => Palette {
            sky_top: rgb(42, 62, 116),
            sky_bot: rgb(62, 86, 142),
            canopy_back: rgb(32, 48, 92),
            canopy_front: rgb(48, 72, 112),
            bush_far: rgb(54, 86, 108),
            bush_near: rgb(42, 72, 92),
            terrain_base: rgb(28, 20, 18),
            terrain_spot_a: rgb(52, 46, 22),
            terrain_spot_b: rgb(56, 24, 28),
            grass_tuft: rgb(34, 66, 86),
            ribbon_a: rgba(146, 78, 212, 135),
            ribbon_b: rgba(232, 126, 218, 125),
            flower_main: rgb(236, 48, 36),
            flower_tip: rgb(255, 166, 32),
            giant_moon: Some(rgb(244, 206, 132)),
            night: true,
        },
        // Stage 4: Warm sunlit cream sky, apricot & mint scalloped canopy, rich terracotta-gold
        // spotted clay hills with deep green fern sprouts
        StageTheme::ClayTerraces => Palette {
            sky_top: rgb(255, 250, 238),
            sky_bot: rgb(255, 238, 206),
            canopy_back: rgb(246, 188, 142),
            canopy_front: rgb(252, 214, 152),
            bush_far: rgb(232, 174, 136),
            bush_near: rgb(206, 142, 108),
            terrain_base: rgb(226, 108, 38),
            terrain_spot_a: rgb(198, 84, 28),
            terrain_spot_b: rgb(246, 138, 56),
            grass_tuft: rgb(36, 124, 88),
            ribbon_a: rgba(255, 198, 122, 130),
            ribbon_b: rgba(255, 152, 132, 115),
            flower_main: rgb(238, 74, 52),
            flower_tip: rgb(255, 208, 36),
            giant_moon: None,
            night: false,
        },
        // Stage 5: Whimsical paper-cut carnival workshop (pastel turquoise & coral canopies,
        // cobalt-and-mustard spotted clockwork earth)
        StageTheme::SymphonyWorkshop => Palette {
            sky_top: rgb(253, 250, 240),
            sky_bot: rgb(244, 240, 224),
            canopy_back: rgb(146, 194, 212),
            canopy_front: rgb(244, 178, 172),
            bush_far: rgb(174, 204, 212),
            bush_near: rgb(124, 158, 182),
            terrain_base: rgb(62, 92, 124),
            terrain_spot_a: rgb(46, 72, 104),
            terrain_spot_b: rgb(88, 124, 156),
            grass_tuft: rgb(238, 174, 24),
            ribbon_a: rgba(255, 198, 78, 135),
            ribbon_b: rgba(134, 218, 242, 130),
            flower_main: rgb(255, 168, 22),
            flower_tip: rgb(255, 92, 118),
            giant_moon: None,
            night: false,
        },
        // Stage 6: Moonlit Moja darkness transforming into radiant daylight confetti fiesta!
        StageTheme::RainbowPeak => {
            let dim = Palette {
                sky_top: rgb(36, 46, 88),
                sky_bot: rgb(58, 66, 114),
                canopy_back: rgb(32, 38, 72),
                canopy_front: rgb(50, 56, 94),
                bush_far: rgb(48, 62, 88),
                bush_near: rgb(38, 50, 74),
                terrain_base: rgb(32, 24, 28),
                terrain_spot_a: rgb(58, 42, 54),
                terrain_spot_b: rgb(52, 48, 32),
                grass_tuft: rgb(54, 78, 108),
                ribbon_a: rgba(146, 78, 212, 145),
                ribbon_b: rgba(232, 126, 218, 135),
                flower_main: rgb(168, 112, 204),
                flower_tip: rgb(224, 168, 236),
                giant_moon: Some(rgb(242, 210, 142)),
                night: true,
            };
            let bright = Palette {
                sky_top: rgb(254, 252, 255),
                sky_bot: rgb(246, 250, 255),
                canopy_back: rgb(172, 176, 236),
                canopy_front: rgb(168, 234, 232),
                bush_far: rgb(186, 228, 236),
                bush_near: rgb(148, 194, 228),
                terrain_base: rgb(255, 152, 8),
                terrain_spot_a: rgb(255, 118, 22),
                terrain_spot_b: rgb(255, 192, 24),
                grass_tuft: rgb(20, 138, 146),
                ribbon_a: rgba(255, 118, 178, 145),
                ribbon_b: rgba(102, 218, 255, 145),
                flower_main: rgb(244, 66, 36),
                flower_tip: rgb(255, 212, 24),
                giant_moon: Some(rgb(255, 228, 102)),
                night: restore < 0.45,
            };
            Palette {
                sky_top: lerp_color(dim.sky_top, bright.sky_top, restore),
                sky_bot: lerp_color(dim.sky_bot, bright.sky_bot, restore),
                canopy_back: lerp_color(dim.canopy_back, bright.canopy_back, restore),
                canopy_front: lerp_color(dim.canopy_front, bright.canopy_front, restore),
                bush_far: lerp_color(dim.bush_far, bright.bush_far, restore),
                bush_near: lerp_color(dim.bush_near, bright.bush_near, restore),
                terrain_base: lerp_color(dim.terrain_base, bright.terrain_base, restore),
                terrain_spot_a: lerp_color(dim.terrain_spot_a, bright.terrain_spot_a, restore),
                terrain_spot_b: lerp_color(dim.terrain_spot_b, bright.terrain_spot_b, restore),
                grass_tuft: lerp_color(dim.grass_tuft, bright.grass_tuft, restore),
                ribbon_a: lerp_color(dim.ribbon_a, bright.ribbon_a, restore),
                ribbon_b: lerp_color(dim.ribbon_b, bright.ribbon_b, restore),
                flower_main: lerp_color(dim.flower_main, bright.flower_main, restore),
                flower_tip: lerp_color(dim.flower_tip, bright.flower_tip, restore),
                giant_moon: Some(lerp_color(rgb(242, 210, 142), rgb(255, 232, 92), restore)),
                night: restore < 0.45,
            }
        }
    }
}

pub fn element_color(e: Element) -> Color {
    match e {
        Element::Water => rgb(24, 152, 236), // Classic blue LocoRoco (Tupley)
        Element::Wind => rgb(96, 214, 182),  // Breezy mint
        Element::Fire => rgb(236, 32, 28),   // Classic red LocoRoco (Pekeroné)
        Element::Earth => rgb(164, 114, 62), // Warm seed/earth brown
    }
}

/// Iconic LocoRoco character hues (Origin = Kulche golden yellow!).
pub fn form_colors(f: Form) -> (Color, Color) {
    match f {
        Form::Origin => (rgb(255, 206, 18), rgb(255, 166, 0)),
        Form::Water => (rgb(24, 154, 238), rgb(162, 228, 255)),
        Form::Wind => (rgb(122, 228, 198), rgb(228, 255, 248)),
        Form::Fire => (rgb(236, 30, 26), rgb(255, 194, 24)),
        Form::Earth => (rgb(154, 112, 62), rgb(92, 116, 46)),
        Form::Blaze => (rgb(255, 76, 16), rgb(255, 224, 54)),
        Form::Mud => (rgb(142, 92, 48), rgb(188, 134, 78)),
        Form::Ceramic => (rgb(218, 62, 38), rgb(255, 226, 164)),
        Form::Bubble => (rgb(78, 204, 255), rgb(248, 254, 255)),
        Form::Steam => (rgb(244, 250, 255), rgb(182, 220, 248)),
    }
}

pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, roundness: f32, col: Color) {
    unsafe {
        ffi::DrawRectangleRounded(Rectangle { x, y, width: w, height: h }, roundness, 12, col);
    }
}

pub fn rounded_rect_lines(x: f32, y: f32, w: f32, h: f32, roundness: f32, thick: f32, col: Color) {
    unsafe {
        ffi::DrawRectangleRoundedLinesEx(Rectangle { x, y, width: w, height: h }, roundness, 12, thick, col);
    }
}

pub fn circle(x: f32, y: f32, r: f32, col: Color) {
    unsafe {
        ffi::DrawCircleV(Vector2 { x, y }, r, col);
    }
}

pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32, col: Color) {
    unsafe {
        ffi::DrawEllipse(x.round() as i32, y.round() as i32, rx, ry, col);
    }
}

pub fn ellipse_lines(x: f32, y: f32, rx: f32, ry: f32, col: Color) {
    unsafe {
        ffi::DrawEllipseLines(x.round() as i32, y.round() as i32, rx, ry, col);
    }
}

pub fn circle_ring(x: f32, y: f32, inner_r: f32, outer_r: f32, col: Color) {
    unsafe {
        ffi::DrawRing(Vector2 { x, y }, inner_r, outer_r, 0.0, 360.0, 36, col);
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

/// Smooth continuous gelatinous LocoRoco body (36-segment fan: crisp, round, soft flat base).
pub fn draw_jelly_body(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    time: f32,
    wobble_amp: f32,
    flatten_bottom: f32,
    col: Color,
) {
    const N: usize = 36;
    let mut pts = [Vector2 { x: 0.0, y: 0.0 }; N + 2];
    pts[0] = Vector2 { x: cx, y: cy };
    for i in 0..=N {
        let ang = -(i as f32) * TAU / (N as f32);
        let ca = ang.cos();
        let sa = ang.sin();
        let wave = 1.0 + (ang * 2.0 + time * 4.8).sin() * wobble_amp + (ang * 3.0 - time * 3.2).cos() * (wobble_amp * 0.4);
        let mut px = ca * rx * wave;
        let mut py = sa * ry * wave;
        if sa > 0.0 {
            py *= 1.0 - flatten_bottom * sa * sa;
            px *= 1.0 + flatten_bottom * 0.45 * sa * sa;
        }
        pts[i + 1] = Vector2 { x: cx + px, y: cy + py };
    }
    unsafe {
        ffi::DrawTriangleFan(pts.as_mut_ptr(), (N + 2) as i32, col);
    }
}

/// Scalloped paper-cut tree canopy hanging from the top of the frame (Ref Image 1 signature!).
pub fn draw_scalloped_canopy(view_w: f32, base_y: f32, scroll: f32, radius: f32, col: Color, seed: i32) {
    rounded_rect(-10.0, -10.0, view_w + 20.0, base_y + 10.0, 0.0, col);
    let step = radius * 1.12;
    let offset = -((scroll % step + step) % step);
    let mut x = offset - step;
    let mut k = seed;
    while x < view_w + step * 2.0 {
        let drop = ((k * 37) % 5) as f32 * 14.0 - 18.0;
        let r = radius * (0.78 + ((k * 19) % 4) as f32 * 0.14);
        circle(x, base_y + drop, r, col);
        circle(x + r * 0.65, base_y + drop * 0.6 + 8.0, r * 0.72, col);
        x += step;
        k += 1;
    }
}

/// Scalloped background bush silhouette (Ref Image 1, 2, 3).
pub fn draw_scalloped_bushes(view_w: f32, base_y: f32, scroll: f32, radius: f32, col: Color, seed: i32) {
    rounded_rect(-10.0, base_y, view_w + 20.0, VIEW_H - base_y + 40.0, 0.0, col);
    let step = radius * 1.08;
    let offset = -((scroll % step + step) % step);
    let mut x = offset - step;
    let mut k = seed;
    while x < view_w + step * 2.0 {
        let lift = ((k * 29) % 5) as f32 * 10.0;
        let r = radius * (0.72 + ((k * 13) % 4) as f32 * 0.15);
        circle(x, base_y - lift, r, col);
        x += step;
        k += 1;
    }
}

/// Signature floating geometric confetti bits (tiny tilted squares, crosses, starbursts) from Ref Images 1 & 2!
pub fn draw_confetti_sky(view_w: f32, scroll: f32, time: f32, night: bool) {
    let cols = if night {
        [
            rgb(255, 224, 112),
            rgb(232, 134, 242),
            rgb(112, 212, 255),
            rgb(255, 118, 152),
            rgb(154, 232, 186),
        ]
    } else {
        [
            rgb(255, 68, 154),
            rgb(42, 198, 72),
            rgb(112, 76, 224),
            rgb(255, 152, 22),
            rgb(0, 168, 224),
        ]
    };
    let span = view_w + 120.0;
    for i in 0..34 {
        let raw_x = (i as f32 * 97.3 + (i * i) as f32 * 7.1 - scroll * 0.28 + time * (4.0 + (i % 4) as f32 * 2.0))
            .rem_euclid(span)
            - 40.0;
        let y = 26.0 + ((i * 53) % 270) as f32 + (time * 1.6 + i as f32).sin() * 5.0;
        let col = cols[i % cols.len()];
        match i % 3 {
            0 => {
                // Tiny paper confetti square
                rounded_rect(raw_x - 3.5, y - 3.5, 7.0, 7.0, 0.15, col);
            }
            1 => {
                // Tiny 4-petal cross flower
                line_ex(raw_x - 4.5, y, raw_x + 4.5, y, 2.5, col);
                line_ex(raw_x, y - 4.5, raw_x, y + 4.5, 2.5, col);
            }
            _ => {
                // Tiny 6-ray starburst dot
                for k in 0..3 {
                    let a = k as f32 * TAU / 6.0 + time * 0.5;
                    line_ex(
                        raw_x - a.cos() * 5.0,
                        y - a.sin() * 5.0,
                        raw_x + a.cos() * 5.0,
                        y + a.sin() * 5.0,
                        1.8,
                        col,
                    );
                }
                circle(raw_x, y, 2.2, col);
            }
        }
    }
}

/// Translucent flowing pastel wind ribbons across the sky (Ref Image 3 signature!) —
/// rendered as a single continuous triangle strip for silky, seam-free translucency.
pub fn draw_sky_ribbon(view_w: f32, y_base: f32, amp: f32, thickness: f32, time: f32, phase: f32, col: Color) {
    const STEPS: usize = 32;
    let dx = (view_w + 40.0) / STEPS as f32;
    let mut strip = [Vector2 { x: 0.0, y: 0.0 }; (STEPS + 1) * 2];
    for i in 0..=STEPS {
        let x = -20.0 + i as f32 * dx;
        let y = y_base + (x * 0.0085 + time * 0.8 + phase).sin() * amp;
        let h = thickness * (0.75 + 0.35 * (x * 0.015 + phase).cos());
        strip[i * 2] = Vector2 { x, y: y - h * 0.5 };
        strip[i * 2 + 1] = Vector2 { x, y: y + h * 0.5 };
    }
    unsafe {
        ffi::DrawTriangleStrip(strip.as_mut_ptr(), strip.len() as i32, col);
    }
}

/// Dense spiky cyan-teal LocoRoco grass fringe along terrain surfaces (Ref Images 1, 2, 3!).
pub fn draw_spiky_grass_fringe(x: f32, y: f32, width: f32, col: Color, time: f32) {
    let step = 8.5;
    let mut gx = x + 6.0;
    let mut idx = 0;
    while gx < x + width - 6.0 {
        let h = 9.0 + ((idx * 17) % 5) as f32 * 2.8;
        let sway = (time * 2.4 + gx * 0.05).sin() * 2.2 + ((idx % 3) as f32 - 1.0) * 2.5;
        tri((gx + sway, y - h), (gx - 3.2, y + 2.0), (gx + 3.2, y + 2.0), col);
        gx += step;
        idx += 1;
    }
}

/// Long-stemmed LocoRoco pom-pom dahlia flower (Ref Image 1!).
pub fn draw_dahlia_flower(base_x: f32, base_y: f32, stem_h: f32, lean: f32, main_c: Color, tip_c: Color, time: f32) {
    let sway = (time * 1.9 + base_x * 0.02).sin() * 5.0;
    let tx = base_x + lean + sway;
    let ty = base_y - stem_h;
    let mid_x = base_x + lean * 0.35 + sway * 0.4;
    let mid_y = base_y - stem_h * 0.52;
    let stem_c = rgb(98, 108, 82);
    line_ex(base_x, base_y, mid_x, mid_y, 3.2, stem_c);
    line_ex(mid_x, mid_y, tx, ty, 2.8, stem_c);

    // Multi-layered spiky pom-pom blossom petals
    let r = 20.0;
    circle(tx, ty + 4.0, r * 0.72, main_c);
    for ring in 0..2 {
        let count = if ring == 0 { 14 } else { 9 };
        let rr = if ring == 0 { r } else { r * 0.62 };
        let col = if ring == 0 { main_c } else { tip_c };
        for k in 0..count {
            let a = k as f32 * TAU / count as f32 + ring as f32 * 0.3;
            let px = tx + a.cos() * rr;
            let py = ty + a.sin() * rr;
            circle(px, py, 5.2 - ring as f32 * 1.0, col);
        }
    }
    circle(tx, ty, 5.5, tip_c);
}

/// White paper-cut radiating fern spray + spiral tendril (Ref Image 1 bottom-left!).
pub fn draw_white_fern(base_x: f32, base_y: f32, scale: f32, time: f32) {
    let col = rgba(255, 255, 255, 220);
    for k in -3i32..=3 {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * 0.34 + (time * 1.4).sin() * 0.03;
        let len = (48.0 - (k.abs() as f32) * 7.0) * scale;
        let tip_x = base_x + a.cos() * len;
        let tip_y = base_y + a.sin() * len;
        let side = a + std::f32::consts::FRAC_PI_2;
        tri(
            (tip_x, tip_y),
            (base_x + side.cos() * 4.5 * scale, base_y + side.sin() * 4.5 * scale),
            (base_x - side.cos() * 4.5 * scale, base_y - side.sin() * 4.5 * scale),
            col,
        );
    }
    // Delicate curling teal tendril beside fern
    let tx = base_x + 14.0 * scale;
    line_ex(tx, base_y, tx - 3.0 * scale, base_y - 26.0 * scale, 2.0, rgb(32, 114, 128));
    circle_ring(tx - 5.0 * scale, base_y - 31.0 * scale, 3.0 * scale, 5.2 * scale, rgb(32, 114, 128));
}

/// Moja-inspired fuzzy black silhouette creature/thorn ball (Ref Image 2 signature!).
pub fn draw_moja_puff(cx: f32, cy: f32, r: f32, time: f32, angry: bool) {
    let black = rgb(16, 14, 18);
    // Fuzzy wiggly dark petals around silhouette
    let tufts = 12;
    for k in 0..tufts {
        let a = k as f32 * TAU / tufts as f32 + (time * 2.5 + k as f32).sin() * 0.08;
        let px = cx + a.cos() * r * 0.78;
        let py = cy + a.sin() * r * 0.78;
        circle(px, py, r * 0.34, black);
    }
    circle(cx, cy, r * 0.85, black);
    // Tiny mischievous Moja eyes (crisp white dots + tiny black pupils) & little mouth
    let es = r * 0.28;
    circle(cx - es, cy - r * 0.12, r * 0.14, rgb(255, 255, 255));
    circle(cx + es, cy - r * 0.12, r * 0.14, rgb(255, 255, 255));
    circle(cx - es, cy - r * 0.10, r * 0.07, black);
    circle(cx + es, cy - r * 0.10, r * 0.07, black);
    if angry {
        line_ex(cx - es * 1.4, cy - r * 0.34, cx - es * 0.4, cy - r * 0.22, 2.0, rgb(255, 255, 255));
        line_ex(cx + es * 1.4, cy - r * 0.34, cx + es * 0.4, cy - r * 0.22, 2.0, rgb(255, 255, 255));
    }
    // Mischievous jagged grin
    ellipse(cx, cy + r * 0.22, r * 0.24, r * 0.14, rgb(255, 92, 118));
    tri((cx - r * 0.12, cy + r * 0.12), (cx - r * 0.04, cy + r * 0.24), (cx + r * 0.02, cy + r * 0.12), rgb(255, 255, 255));
}

/// Clean hand-drawn white oval speech/thought bubble with thin dark outline (Ref Image 2 signature!).
pub fn draw_loco_bubble(cx: f32, cy: f32, rx: f32, ry: f32, tail_x: f32, tail_y: f32) {
    // Little trailing dot toward speaker
    let mx = cx + (tail_x - cx) * 0.55;
    let my = cy + (tail_y - cy) * 0.55;
    circle(mx, my, 4.0, rgb(255, 255, 255));
    circle_ring(mx, my, 3.2, 4.4, rgb(42, 38, 44));
    ellipse(cx, cy, rx, ry, rgb(255, 255, 255));
    ellipse_lines(cx, cy, rx, ry, rgb(42, 38, 44));
}

/// Pure vector icon for each of the four elements (Water, Wind, Fire, Earth).
pub fn draw_element_icon(cx: f32, cy: f32, r: f32, elem: Element, active: bool) {
    let col = if active { element_color(elem) } else { rgba(196, 204, 214, 185) };
    let hi = if active { rgba(255, 255, 255, 225) } else { rgba(255, 255, 255, 90) };
    match elem {
        Element::Water => {
            circle(cx, cy + r * 0.22, r * 0.62, col);
            tri(
                (cx, cy - r * 0.88),
                (cx - r * 0.56, cy + r * 0.06),
                (cx + r * 0.56, cy + r * 0.06),
                col,
            );
            circle(cx - r * 0.18, cy + r * 0.14, r * 0.16, hi);
        }
        Element::Wind => {
            let thick = (r * 0.22).max(2.0);
            line_ex(cx - r * 0.72, cy - r * 0.28, cx + r * 0.45, cy - r * 0.28, thick, col);
            circle_ring(cx + r * 0.44, cy - r * 0.48, r * 0.12, r * 0.28, col);
            line_ex(cx - r * 0.82, cy + r * 0.14, cx + r * 0.68, cy + r * 0.14, thick, col);
            line_ex(cx - r * 0.48, cy + r * 0.52, cx + r * 0.35, cy + r * 0.52, thick, hi);
        }
        Element::Fire => {
            circle(cx, cy + r * 0.24, r * 0.62, col);
            tri(
                (cx, cy - r * 0.92),
                (cx - r * 0.58, cy + r * 0.18),
                (cx + r * 0.58, cy + r * 0.18),
                col,
            );
            circle(cx, cy + r * 0.34, r * 0.30, if active { rgb(255, 224, 32) } else { hi });
        }
        Element::Earth => {
            // Seed/earth bulb with two green leaves (Ref Image 1!)
            circle(cx, cy + r * 0.22, r * 0.58, col);
            tri(
                (cx, cy - r * 0.42),
                (cx - r * 0.50, cy + r * 0.14),
                (cx + r * 0.50, cy + r * 0.14),
                col,
            );
            let leaf = if active { rgb(56, 128, 52) } else { hi };
            ellipse(cx - r * 0.34, cy - r * 0.54, r * 0.34, r * 0.18, leaf);
            ellipse(cx + r * 0.34, cy - r * 0.54, r * 0.34, r * 0.18, leaf);
        }
    }
}

/// Crisp white vector glyph placed on colored medallions (Store icon & HUD).
pub fn draw_element_glyph_white(cx: f32, cy: f32, r: f32, elem: Element) {
    let col = rgb(255, 255, 255);
    let soft = rgba(255, 255, 255, 200);
    match elem {
        Element::Water => {
            circle(cx, cy + r * 0.22, r * 0.62, col);
            tri(
                (cx, cy - r * 0.88),
                (cx - r * 0.56, cy + r * 0.06),
                (cx + r * 0.56, cy + r * 0.06),
                col,
            );
        }
        Element::Wind => {
            let thick = (r * 0.22).max(2.4);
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
            circle(cx, cy + r * 0.34, r * 0.26, rgb(255, 212, 24));
        }
        Element::Earth => {
            circle(cx, cy + r * 0.24, r * 0.55, col);
            ellipse(cx - r * 0.34, cy - r * 0.48, r * 0.34, r * 0.18, col);
            ellipse(cx + r * 0.34, cy - r * 0.48, r * 0.34, r * 0.18, col);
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
                let ang = k as f32 * TAU / 6.0;
                circle(cx + ang.cos() * r * 0.66, cy + ang.sin() * r * 0.66, r * 0.22, col);
            }
            circle(cx, cy, r * 0.24, rgb(255, 250, 240));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceMood {
    Happy,
    Singing,
    Focused,
    Scared,
    Stunned,
    Fierce,
}

/// Authentic LocoRoco compact face (Ref Images 1, 2, 3!):
/// Tiny closely-proportioned black dots + crisp delicate curved smile or coral singing mouth!
pub fn draw_loco_face(cx: f32, cy: f32, scale: f32, look_x: f32, mood: FaceMood) {
    let dark = rgb(20, 16, 18);
    let eye_sep = 4.6 * scale;
    let lx = look_x.clamp(-1.0, 1.0) * 3.2 * scale;
    let ex_l = cx - eye_sep + lx;
    let ex_r = cx + eye_sep + lx;
    let ey = cy - 1.2 * scale;

    match mood {
        FaceMood::Stunned => {
            let t = (1.6 * scale).max(1.2);
            for ex in [ex_l, ex_r] {
                line_ex(ex - 2.0 * scale, ey - 2.0 * scale, ex + 2.0 * scale, ey + 2.0 * scale, t, dark);
                line_ex(ex + 2.0 * scale, ey - 2.0 * scale, ex - 2.0 * scale, ey + 2.0 * scale, t, dark);
            }
            ellipse(cx + lx, cy + 4.4 * scale, 3.0 * scale, 1.8 * scale, dark);
        }
        FaceMood::Scared => {
            circle(ex_l, ey, 2.4 * scale, rgb(255, 255, 255));
            circle(ex_r, ey, 2.4 * scale, rgb(255, 255, 255));
            circle(ex_l, ey, 1.1 * scale, dark);
            circle(ex_r, ey, 1.1 * scale, dark);
            ellipse(cx + lx, cy + 4.5 * scale, 2.6 * scale, 3.2 * scale, dark);
        }
        _ => {
            // Tiny iconic LocoRoco black bean eyes (NO huge anime white reflections!)
            let er = 1.65 * scale;
            ellipse(ex_l, ey, er, er * 1.28, dark);
            ellipse(ex_r, ey, er, er * 1.28, dark);

            if mood == FaceMood::Fierce {
                let t = (1.8 * scale).max(1.3);
                line_ex(ex_l - 2.6 * scale, ey - 3.2 * scale, ex_l + 2.4 * scale, ey - 1.4 * scale, t, dark);
                line_ex(ex_r + 2.6 * scale, ey - 3.2 * scale, ex_r - 2.4 * scale, ey - 1.4 * scale, t, dark);
            }

            let my = cy + 3.6 * scale;
            match mood {
                FaceMood::Happy => {
                    // Thin joyful LocoRoco arc smile (Ref Image 1 & 2)
                    let t = (1.5 * scale).max(1.2);
                    line_ex(cx - 4.4 * scale + lx, my - 0.8 * scale, cx - 1.6 * scale + lx, my + 1.6 * scale, t, dark);
                    line_ex(cx - 1.6 * scale + lx, my + 1.6 * scale, cx + 1.6 * scale + lx, my + 1.6 * scale, t, dark);
                    line_ex(cx + 1.6 * scale + lx, my + 1.6 * scale, cx + 4.4 * scale + lx, my - 0.8 * scale, t, dark);
                }
                FaceMood::Singing | FaceMood::Fierce => {
                    // Iconic bright pink-coral singing grin (Ref Image 3 blue/black LocoRoco!)
                    ellipse(cx + lx, my + 0.6 * scale, 4.6 * scale, 2.8 * scale, rgb(236, 92, 118));
                    ellipse_lines(cx + lx, my + 0.6 * scale, 4.6 * scale, 2.8 * scale, dark);
                }
                FaceMood::Focused => {
                    let t = (1.6 * scale).max(1.2);
                    line_ex(cx - 3.4 * scale + lx, my + 0.4 * scale, cx + 3.4 * scale + lx, my + 0.4 * scale, t, dark);
                }
                _ => {}
            }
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
        line_ex(cx + r * 0.32, cy - r * 0.32, cx + r * 0.82, cy + r * 0.32, 3.0, rgb(236, 42, 42));
        line_ex(cx + r * 0.82, cy - r * 0.32, cx + r * 0.32, cy + r * 0.32, 3.0, rgb(236, 42, 42));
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
