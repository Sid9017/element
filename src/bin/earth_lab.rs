//! 8-Style Hardened Stone / Earth Block Design Gallery (`earth_lab`).
//!
//! Strictly NO glossy specular highlights and NO cartoon outer borders — 8 distinct flat/geometric
//! hardened stone block concepts for the Elements protagonist, featuring:
//!   - Straining (`> <` black orb) -> Petrify Snap & Ground Thud Dust -> Heavy Hardened Stone Block -> Crumble Revert
//!
//! 8 Styles:
//!   1. Faceted Basalt     (切面玄武岩)
//!   2. Terracotta Block   (暖陶方岩)
//!   3. Mossy Monolith     (苔藓古石墩)
//!   4. Obsidian Prism     (黑曜晶块)
//!   5. Layered Sandstone  (叠层砂岩块)
//!   6. Cracked Boulder    (裂纹重岩)
//!   7. Amber Ore Block    (晶矿岩块)
//!   8. Minimal Monolith   (极简方碑石)
//!
//! Controls: 1-8 Spotlight · 0 All 8 Grid · M Toggle Morph Sequence · T Light/Dark BG · Esc Quit

#[allow(dead_code)]
#[path = "../combo_hud.rs"]
mod combo_hud;
#[allow(dead_code)]
#[path = "../fluid_hero.rs"]
mod fluid_hero;
#[allow(dead_code)]
#[path = "../vector_aa.rs"]
mod vector_aa;

use combo_hud::draw_mono_text;
use fluid_hero::Vec2;
use raylib_sys::{self as ffi, Color, ConfigFlags as F, KeyboardKey as K};
use std::f32::consts::TAU;
use std::ffi::CString;
use vector_aa::{draw_aa_polygon, draw_aa_var_curve, rect_fill, BLACK, WHITE};

const VW: f32 = 1280.0;
const VH: f32 = 720.0;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
unsafe fn emit_tri(a: Vec2, ca: Color, b: Vec2, cb: Color, c: Vec2, cc: Color) {
    let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if cross <= 0.0 {
        ffi::rlColor4ub(ca.r, ca.g, ca.b, ca.a);
        ffi::rlVertex2f(a.x, a.y);
        ffi::rlColor4ub(cb.r, cb.g, cb.b, cb.a);
        ffi::rlVertex2f(b.x, b.y);
        ffi::rlColor4ub(cc.r, cc.g, cc.b, cc.a);
        ffi::rlVertex2f(c.x, c.y);
    } else {
        ffi::rlColor4ub(ca.r, ca.g, ca.b, ca.a);
        ffi::rlVertex2f(a.x, a.y);
        ffi::rlColor4ub(cc.r, cc.g, cc.b, cc.a);
        ffi::rlVertex2f(c.x, c.y);
        ffi::rlColor4ub(cb.r, cb.g, cb.b, cb.a);
        ffi::rlVertex2f(b.x, b.y);
    }
}

/// Smooth GPU feathered flat dust puff for stone thud impacts (zero borders!).
fn draw_dust_puff(c: Vec2, rx: f32, ry: f32, col: Color) {
    const SEGS: usize = 32;
    const RINGS: usize = 6;
    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut cols: Vec<Color> = Vec::with_capacity(RINGS);
    for r_i in 1..=RINGS {
        let frac = r_i as f32 / RINGS as f32;
        let mut pts = Vec::with_capacity(SEGS);
        for s in 0..SEGS {
            let a = s as f32 * TAU / SEGS as f32;
            pts.push(Vec2::new(c.x + a.cos() * rx * frac, c.y + a.sin() * ry * frac));
        }
        let fade = if frac < 0.45 {
            1.0
        } else {
            1.0 - smoothstep((frac - 0.45) / 0.55)
        };
        rings.push(pts);
        cols.push(Color {
            a: (col.a as f32 * fade).round() as u8,
            ..col
        });
    }
    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for s in 0..SEGS {
            let n = (s + 1) % SEGS;
            emit_tri(c, col, rings[0][s], cols[0], rings[0][n], cols[0]);
        }
        for r_i in 0..(RINGS - 1) {
            let ca = cols[r_i];
            let cb = cols[r_i + 1];
            for s in 0..SEGS {
                let n = (s + 1) % SEGS;
                emit_tri(rings[r_i][s], ca, rings[r_i + 1][s], cb, rings[r_i + 1][n], cb);
                emit_tri(rings[r_i][s], ca, rings[r_i + 1][n], cb, rings[r_i][n], ca);
            }
        }
        ffi::rlEnd();
    }
}

/// Helper to draw a flat polygon from normalized local coordinates `(lx, ly)` relative to `(cx, floor_y)`.
fn draw_local_poly(cx: f32, floor_y: f32, r: f32, local: &[(f32, f32)], col: Color, aa_px: f32) {
    if local.len() < 3 {
        return;
    }
    let pts: Vec<Vec2> = local
        .iter()
        .map(|&(lx, ly)| Vec2::new(cx + lx * r, floor_y + ly * r))
        .collect();
    let mut c = Vec2::default();
    for p in &pts {
        c = c.add(*p);
    }
    c = c.scale(1.0 / pts.len() as f32);
    draw_aa_polygon(c, &pts, col, aa_px);
}

/// Expressive 2.5D Grok eyes with optional subtle "steadfast stone-brace" flat top brow (`firm`: 0..1).
fn draw_stone_eyes(center: Vec2, r: f32, firm: f32, col: Color, aa_px: f32) {
    let ew = r * 0.17;
    let eh = r * 0.27;
    for sgn in [-1.0f32, 1.0] {
        let ec = Vec2::new(center.x + sgn * r * 0.25, center.y);
        let mut pts = Vec::with_capacity(28);
        let lid_y = -eh + eh * 0.42 * firm;
        for k in 0..28 {
            let a = k as f32 * TAU / 28.0;
            let ca = a.cos();
            let sa = a.sin();
            let px = ca.signum() * ca.abs().powf(0.74) * ew;
            let mut py = sa.signum() * sa.abs().powf(0.74) * eh;
            if firm > 0.01 && py < lid_y {
                py = lid_y;
            }
            pts.push(Vec2::new(ec.x + px, ec.y + py));
        }
        draw_aa_polygon(ec, &pts, col, aa_px);
    }
}

/// Straining `> <` eyes for compact black Origin orb right before petrifying!
fn draw_strain_eyes(center: Vec2, r: f32, col: Color, aa_px: f32) {
    let w = r * 0.17;
    let h = r * 0.15;
    let lx = center.x - r * 0.25;
    let rx = center.x + r * 0.25;
    let cy = center.y - r * 0.05;
    draw_aa_var_curve(
        &[Vec2::new(lx - w, cy - h), Vec2::new(lx + w * 0.65, cy), Vec2::new(lx - w, cy + h)],
        |_| r * 0.075,
        col,
        aa_px,
    );
    draw_aa_var_curve(
        &[Vec2::new(rx + w, cy - h), Vec2::new(rx - w * 0.65, cy), Vec2::new(rx + w, cy + h)],
        |_| r * 0.075,
        col,
        aa_px,
    );
}

/// Draws one of the 8 distinct Hardened Stone Block designs seated DEAD-FLUSH on `floor_y`!
fn draw_earth_style(style: usize, cx: f32, floor_y: f32, r: f32, dark_bg: bool, aa_px: f32) {
    let eye_white = WHITE;
    let eye_dark = rgb(24, 28, 34);

    match style {
        // #1: Faceted Basalt (切面玄武岩) — chiseled dark slate geometric rock block with crisp flat planes!
        0 => {
            let body = if dark_bg { rgb(74, 80, 94) } else { rgb(56, 62, 74) };
            let top_plane = if dark_bg { rgb(118, 126, 144) } else { rgb(98, 106, 122) };
            let left_plane = if dark_bg { rgb(92, 99, 115) } else { rgb(74, 80, 95) };
            let right_shade = if dark_bg { rgb(50, 55, 66) } else { rgb(38, 42, 52) };

            let sil = [
                (-1.12, 0.01),
                (-1.18, -0.78),
                (-0.84, -1.56),
                (-0.16, -1.78),
                (0.76, -1.66),
                (1.16, -1.04),
                (1.14, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, body, aa_px);
            // Flat chiseled top-crown facet
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.84, -1.56), (-0.16, -1.78), (0.76, -1.66), (0.62, -1.26), (-0.54, -1.22)],
                top_plane,
                aa_px,
            );
            // Left bevel plane
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.12, 0.01), (-1.18, -0.78), (-0.84, -1.56), (-0.54, -1.22), (-0.68, 0.01)],
                left_plane,
                aa_px,
            );
            // Right shadow bevel plane
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.76, -1.66), (1.16, -1.04), (1.14, 0.01), (0.72, 0.01), (0.62, -1.26)],
                right_shade,
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx, floor_y - r * 0.78), r, 0.25, eye_white, aa_px);
        }

        // #2: Terracotta Block (暖陶方岩) — warm clay-ochre rounded-bevel block matching Earth Fairy!
        1 => {
            let main_col = rgb(186, 114, 66);
            let top_col = rgb(224, 158, 102);
            let side_col = rgb(146, 82, 46);
            let base_col = rgb(124, 68, 38);

            let sil = [
                (-1.14, 0.01),
                (-1.20, -1.18),
                (-0.88, -1.62),
                (0.86, -1.62),
                (1.18, -1.16),
                (1.14, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, main_col, aa_px);
            // Flat sunlit top chamfer
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.88, -1.62), (0.86, -1.62), (0.94, -1.30), (-0.96, -1.30)],
                top_col,
                aa_px,
            );
            // Right warm shadow flank
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.86, -1.62), (1.18, -1.16), (1.14, 0.01), (0.78, 0.01), (0.84, -1.30)],
                side_col,
                aa_px,
            );
            // Grounded heavy base plinth band
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.14, 0.01), (-1.15, -0.22), (1.15, -0.22), (1.14, 0.01)],
                base_col,
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx - r * 0.04, floor_y - r * 0.78), r, 0.20, eye_white, aa_px);
        }

        // #3: Mossy Monolith (苔藓古石墩) — sturdy warm-grey granite block with soft sage-moss cap!
        2 => {
            let stone = if dark_bg { rgb(138, 140, 134) } else { rgb(126, 128, 122) };
            let stone_light = if dark_bg { rgb(166, 168, 160) } else { rgb(156, 158, 150) };
            let stone_dark = if dark_bg { rgb(98, 100, 96) } else { rgb(90, 92, 88) };
            let moss_main = rgb(104, 168, 106);
            let moss_light = rgb(138, 198, 128);

            let sil = [
                (-1.14, 0.01),
                (-1.16, -1.04),
                (-0.92, -1.58),
                (0.74, -1.62),
                (1.14, -1.18),
                (1.16, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, stone, aa_px);
            // Left sunlit bevel
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.14, 0.01), (-1.16, -1.04), (-0.92, -1.58), (-0.54, -1.26), (-0.66, 0.01)],
                stone_light,
                aa_px,
            );
            // Right deeper granite flank
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.74, -1.62), (1.14, -1.18), (1.16, 0.01), (0.68, 0.01), (0.60, -1.24)],
                stone_dark,
                aa_px,
            );
            // Flat soft organic sage-moss cap draping cleanly across top-left edge
            let moss = [
                (-1.08, -1.04),
                (-0.94, -1.62),
                (-0.18, -1.68),
                (0.46, -1.64),
                (0.54, -1.42),
                (0.16, -1.32),
                (-0.14, -1.42),
                (-0.56, -1.22),
                (-0.84, -1.28),
            ];
            draw_local_poly(cx, floor_y, r, &moss, moss_main, aa_px);
            // Soft upper moss highlight patch
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.86, -1.58), (-0.18, -1.68), (0.28, -1.62), (-0.08, -1.46), (-0.72, -1.42)],
                moss_light,
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx, floor_y - r * 0.72), r, 0.22, eye_white, aa_px);
        }

        // #4: Obsidian Prism (黑曜晶块) — sharp angular deep indigo-charcoal crystal prism!
        3 => {
            let core = if dark_bg { rgb(46, 44, 66) } else { rgb(32, 30, 48) };
            let facet_l = if dark_bg { rgb(98, 92, 138) } else { rgb(78, 72, 116) };
            let facet_top = if dark_bg { rgb(138, 128, 184) } else { rgb(118, 108, 166) };
            let facet_r = if dark_bg { rgb(28, 26, 42) } else { rgb(18, 17, 28) };

            let sil = [
                (-1.08, 0.01),
                (-1.26, -0.78),
                (-0.76, -1.62),
                (0.06, -1.86),
                (0.84, -1.52),
                (1.22, -0.72),
                (1.06, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, core, aa_px);
            // Top sharp crystal ridge facet
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.76, -1.62), (0.06, -1.86), (0.84, -1.52), (0.14, -1.26), (-0.52, -1.28)],
                facet_top,
                aa_px,
            );
            // Left angular crystal plane
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.08, 0.01), (-1.26, -0.78), (-0.76, -1.62), (-0.52, -1.28), (-0.66, 0.01)],
                facet_l,
                aa_px,
            );
            // Right dark volcanic-glass plane
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.84, -1.52), (1.22, -0.72), (1.06, 0.01), (0.64, 0.01), (0.58, -1.10)],
                facet_r,
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx, floor_y - r * 0.74), r, 0.30, eye_white, aa_px);
        }

        // #5: Layered Sandstone (叠层砂岩块) — clean horizontal geological strata bands!
        4 => {
            let b1 = rgb(228, 186, 126); // top sunlit desert sand
            let b2 = rgb(206, 146, 86);  // warm ochre
            let b3 = rgb(174, 102, 58);  // terracotta stratum
            let b4 = rgb(134, 76, 46);   // deep grounded sandstone base

            // Build clean 4-band stacked chamfered sandstone block
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.94, -1.62), (0.94, -1.62), (1.14, -1.24), (-1.14, -1.24)],
                b1,
                aa_px,
            );
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.14, -1.26), (1.14, -1.26), (1.18, -0.80), (-1.18, -0.80)],
                b2,
                aa_px,
            );
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.18, -0.82), (1.18, -0.82), (1.16, -0.36), (-1.16, -0.36)],
                b3,
                aa_px,
            );
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.16, -0.38), (1.16, -0.38), (1.12, 0.01), (-1.12, 0.01)],
                b4,
                aa_px,
            );
            // Subtle right-side flat shade plane unifying the strata into 3D mass
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.74, -1.62), (0.94, -1.62), (1.18, -0.82), (1.12, 0.01), (0.74, 0.01)],
                rgba(48, 22, 10, 48),
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx - r * 0.04, floor_y - r * 0.80), r, 0.22, eye_white, aa_px);
        }

        // #6: Cracked Boulder (裂纹重岩) — dense iron-brown chunky rock with clean matte fracture lines!
        5 => {
            let main_col = rgb(94, 84, 78);
            let top_col = rgb(128, 116, 108);
            let dark_col = rgb(62, 55, 52);
            let crack_col = rgb(40, 35, 34);

            let sil = [
                (-1.16, 0.01),
                (-1.24, -0.84),
                (-0.96, -1.52),
                (-0.24, -1.70),
                (0.68, -1.64),
                (1.20, -1.04),
                (1.16, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, main_col, aa_px);
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.96, -1.52), (-0.24, -1.70), (0.68, -1.64), (0.58, -1.26), (-0.72, -1.24)],
                top_col,
                aa_px,
            );
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.68, -1.64), (1.20, -1.04), (1.16, 0.01), (0.66, 0.01), (0.58, -1.26)],
                dark_col,
                aa_px,
            );
            // Crisp flat angular rock fracture lines (conveys sheer Kirby-Stone density!)
            let crack1 = [
                Vec2::new(cx - r * 0.86, floor_y - r * 1.44),
                Vec2::new(cx - r * 0.62, floor_y - r * 1.08),
                Vec2::new(cx - r * 0.78, floor_y - r * 0.76),
                Vec2::new(cx - r * 0.56, floor_y - r * 0.50),
            ];
            draw_aa_var_curve(&crack1, |s| (r * 0.055 * (1.0 - s * 0.55)).max(1.2), crack_col, aa_px);
            let crack2 = [
                Vec2::new(cx + r * 0.92, floor_y - r * 1.24),
                Vec2::new(cx + r * 0.68, floor_y - r * 0.96),
                Vec2::new(cx + r * 0.82, floor_y - r * 0.62),
            ];
            draw_aa_var_curve(&crack2, |s| (r * 0.050 * (1.0 - s * 0.5)).max(1.1), crack_col, aa_px);
            draw_stone_eyes(Vec2::new(cx, floor_y - r * 0.76), r, 0.34, eye_white, aa_px);
        }

        // #7: Amber Ore Block (晶矿岩块) — cocoa-granite block studded with flat amber & jade mineral shards!
        6 => {
            let rock = rgb(108, 86, 72);
            let rock_top = rgb(142, 116, 98);
            let rock_shade = rgb(74, 58, 48);
            let amber_main = rgb(238, 174, 62);
            let amber_light = rgb(252, 212, 114);
            let jade_col = rgb(118, 186, 134);

            // Jutting amber crystal shard on top-right
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.28, -1.44), (0.64, -1.96), (0.98, -1.66), (0.76, -1.26)],
                amber_main,
                aa_px,
            );
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.28, -1.44), (0.64, -1.96), (0.68, -1.48)],
                amber_light,
                aa_px,
            );
            // Small jade crystal shard on upper-left shoulder
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-1.04, -1.10), (-1.28, -1.48), (-0.86, -1.56), (-0.68, -1.16)],
                jade_col,
                aa_px,
            );

            // Sturdy faceted ore boulder body
            let sil = [
                (-1.14, 0.01),
                (-1.18, -0.96),
                (-0.82, -1.58),
                (0.74, -1.56),
                (1.16, -0.98),
                (1.12, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, rock, aa_px);
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.82, -1.58), (0.74, -1.56), (0.60, -1.22), (-0.64, -1.22)],
                rock_top,
                aa_px,
            );
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.74, -1.56), (1.16, -0.98), (1.12, 0.01), (0.68, 0.01), (0.60, -1.22)],
                rock_shade,
                aa_px,
            );
            // Embedded small flat amber gem face near lower-left
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.84, -0.34), (-0.66, -0.52), (-0.54, -0.30), (-0.72, -0.16)],
                amber_main,
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx, floor_y - r * 0.78), r, 0.24, eye_white, aa_px);
        }

        // #8: Minimal Monolith (极简方碑石) — architectural chamfered limestone cube, ultra-clean stepping stone!
        _ => {
            let main_col = if dark_bg { rgb(206, 202, 194) } else { rgb(196, 192, 184) };
            let top_col = if dark_bg { rgb(236, 233, 226) } else { rgb(224, 220, 212) };
            let right_col = if dark_bg { rgb(156, 152, 146) } else { rgb(148, 144, 138) };

            let sil = [
                (-1.12, 0.01),
                (-1.12, -1.36),
                (-0.90, -1.58),
                (0.90, -1.58),
                (1.12, -1.36),
                (1.12, 0.01),
            ];
            draw_local_poly(cx, floor_y, r, &sil, main_col, aa_px);
            // Clean architectural top bevel plane
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(-0.90, -1.58), (0.90, -1.58), (0.86, -1.32), (-0.86, -1.32)],
                top_col,
                aa_px,
            );
            // Clean right shadow face
            draw_local_poly(
                cx,
                floor_y,
                r,
                &[(0.90, -1.58), (1.12, -1.36), (1.12, 0.01), (0.82, 0.01), (0.86, -1.32)],
                right_col,
                aa_px,
            );
            draw_stone_eyes(Vec2::new(cx - r * 0.06, floor_y - r * 0.76), r, 0.24, eye_dark, aa_px);
        }
    }
}

/// Renders the 4-beat Hardened Stone Transformation Sequence:
///   1. STRAIN  (`> <` trembling compact black orb)
///   2. PETRIFY (angular stone facets snapping into place + flat impact dust puffs!)
///   3. BLOCK   (solid heavy stone block planted dead-flush on the floor)
///   4. CRUMBLE (stone chips crumbling away as black Origin orb re-emerges)
fn draw_earth_morph_sheet(time: f32, dark_bg: bool, aa_px: f32) {
    let floor_y = 535.0;
    let floor_col = if dark_bg { rgb(34, 38, 50) } else { rgb(22, 26, 34) };
    let label_col = if dark_bg { rgba(220, 228, 240, 188) } else { rgba(78, 86, 102, 198) };
    let div_col = if dark_bg { rgba(255, 255, 255, 18) } else { rgba(0, 0, 0, 14) };

    rect_fill(0.0, floor_y, VW, VH - floor_y, floor_col);

    let titles = ["1. STRAIN", "2. PETRIFY!", "3. BLOCK", "4. CRUMBLE"];
    let col_w = VW / 4.0;
    for (i, title) in titles.iter().enumerate() {
        let cx = col_w * (i as f32 + 0.5);
        if i > 0 {
            let lx = col_w * i as f32;
            draw_aa_var_curve(&[Vec2::new(lx, 54.0), Vec2::new(lx, floor_y - 24.0)], |_| 1.0, div_col, aa_px);
        }
        draw_mono_text(Vec2::new(cx, 74.0), title, 7.2, label_col, aa_px);
    }

    let r = 46.0;

    // Beat 1: Straining compact black Origin orb bracing downward
    {
        let cx = col_w * 0.5;
        let cy = floor_y - r * 0.78;
        let mut pts = Vec::with_capacity(48);
        for k in 0..48 {
            let a = k as f32 * TAU / 48.0;
            let vib = 1.0 + (a * 6.0 + time * 42.0).sin() * 0.018;
            let mut px = cx + a.cos() * r * 1.12 * vib;
            let mut py = cy + a.sin() * r * 0.80 * vib;
            if py > floor_y {
                px += a.cos() * (py - floor_y) * 0.22;
                py = floor_y;
            }
            pts.push(Vec2::new(px, py));
        }
        if dark_bg {
            let rim: Vec<Vec2> = pts.iter().map(|p| Vec2::new(cx, cy).lerp(*p, 1.03)).collect();
            draw_aa_polygon(Vec2::new(cx, cy), &rim, rgba(255, 255, 255, 62), aa_px);
        }
        draw_aa_polygon(Vec2::new(cx, cy), &pts, BLACK, aa_px);
        draw_strain_eyes(Vec2::new(cx, cy), r, WHITE, aa_px);
    }

    // Beat 2: PETRIFY! Stone shell snapping over the body + wide flat ground-thud dust puffs + tiny flying rock chips!
    {
        let cx = col_w * 1.5;
        let dust_col = if dark_bg { rgba(196, 192, 184, 138) } else { rgba(146, 138, 128, 135) };
        // Sideways flat dust billows puffing off the floor from heavy stone impact
        for &(ox, oy, rx, ry) in &[
            (-1.38f32, -0.18, 0.56, 0.28),
            (-1.82, -0.10, 0.34, 0.20),
            (1.38, -0.18, 0.56, 0.28),
            (1.82, -0.10, 0.34, 0.20),
        ] {
            draw_dust_puff(Vec2::new(cx + ox * r, floor_y + oy * r), rx * r, ry * r, dust_col);
        }
        // Slightly squashed heavy landing posture (wider & denser at impact moment)
        draw_earth_style(0, cx, floor_y, r * 1.04, dark_bg, aa_px);
        // 4 tiny flat geometric stone chips popping off the corners at petrification!
        let chip_col = if dark_bg { rgb(124, 132, 150) } else { rgb(86, 92, 108) };
        for &(ox, oy, s) in &[(-1.26f32, -1.42, 0.14), (1.28, -1.52, 0.12), (-1.42, -0.78, 0.11), (1.36, -0.88, 0.13)] {
            draw_local_poly(
                cx + ox * r,
                floor_y + oy * r,
                r * s,
                &[(-1.0, -0.4), (0.2, -1.0), (1.0, 0.1), (-0.2, 0.9)],
                chip_col,
                aa_px,
            );
        }
    }

    // Beat 3: Solid heavy settled Hardened Stone Block planted flush on floor_y
    {
        let cx = col_w * 2.5;
        draw_earth_style(1, cx, floor_y, r, dark_bg, aa_px);
    }

    // Beat 4: CRUMBLE! Stone chunks flaking away cleanly as matte black Origin orb re-emerges inside!
    {
        let cx = col_w * 3.5;
        let cy = floor_y - r * 0.88;
        let mut pts = Vec::with_capacity(48);
        for k in 0..48 {
            let a = k as f32 * TAU / 48.0;
            let mut px = cx + a.cos() * r * 1.04;
            let mut py = cy + a.sin() * r * 0.92;
            if py > floor_y {
                px += a.cos() * (py - floor_y) * 0.2;
                py = floor_y;
            }
            pts.push(Vec2::new(px, py));
        }
        if dark_bg {
            let rim: Vec<Vec2> = pts.iter().map(|p| Vec2::new(cx, cy).lerp(*p, 1.03)).collect();
            draw_aa_polygon(Vec2::new(cx, cy), &rim, rgba(255, 255, 255, 62), aa_px);
        }
        draw_aa_polygon(Vec2::new(cx, cy), &pts, BLACK, aa_px);
        draw_stone_eyes(Vec2::new(cx, cy - r * 0.06), r, 0.0, WHITE, aa_px);

        // Crumbling flat terracotta/slate stone shards flaking outward & tumbling down!
        let dust_col = if dark_bg { rgba(196, 186, 174, 96) } else { rgba(154, 142, 130, 94) };
        draw_dust_puff(Vec2::new(cx - r * 0.95, floor_y - r * 0.22), r * 0.42, r * 0.22, dust_col);
        draw_dust_puff(Vec2::new(cx + r * 0.98, floor_y - r * 0.20), r * 0.42, r * 0.22, dust_col);
        for &(ox, oy, s, col) in &[
            (-1.12f32, -1.26, 0.24, rgb(186, 114, 66)),
            (1.16, -1.12, 0.22, rgb(224, 158, 102)),
            (-1.24, -0.44, 0.20, rgb(146, 82, 46)),
            (1.22, -0.36, 0.22, rgb(186, 114, 66)),
            (0.18, -1.86, 0.18, rgb(224, 158, 102)),
            (-0.78, -0.10, 0.16, rgb(124, 68, 38)),
            (0.84, -0.08, 0.16, rgb(146, 82, 46)),
        ] {
            draw_local_poly(
                cx + ox * r,
                floor_y + oy * r,
                r * s,
                &[(-0.9, -0.5), (0.3, -1.0), (1.0, 0.2), (-0.1, 0.9)],
                col,
                aa_px,
            );
        }
    }
}

fn main() {
    let capture = std::env::var("EARTH_CAPTURE").ok();
    let mode = std::env::var("EARTH_MODE").unwrap_or_else(|_| "steady".to_string());
    let mut dark_bg = std::env::var("EARTH_DARK_BG").is_ok_and(|v| v == "1");
    let mut show_morph = mode == "morph";
    let mut spotlight: Option<usize> = None;

    let mut flags = F::FLAG_VSYNC_HINT as u32
        | F::FLAG_MSAA_4X_HINT as u32
        | F::FLAG_WINDOW_RESIZABLE as u32
        | F::FLAG_WINDOW_HIGHDPI as u32;
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }

    let batch = unsafe {
        ffi::SetTraceLogLevel(ffi::TraceLogLevel::LOG_ERROR as i32);
        ffi::SetConfigFlags(flags);
        ffi::InitWindow(1280, 720, c"Elements Earth / Stone 8-Style Gallery".as_ptr());
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 24576));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetTargetFPS(60);
        batch
    };

    let mut frames_left = capture.as_ref().map(|_| 4usize);
    let mut time: f32 = 1.4;

    let names = [
        "1 FACET BASALT",
        "2 TERRACOTTA",
        "3 MOSSY STONE",
        "4 OBSIDIAN",
        "5 SANDSTONE",
        "6 CRACK ROCK",
        "7 AMBER ORE",
        "8 MONOLITH",
    ];

    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() {
            1.0 / 60.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.05)
        };
        time += dt;

        if capture.is_none() {
            unsafe {
                if ffi::IsKeyPressed(K::KEY_T as i32) {
                    dark_bg = !dark_bg;
                }
                if ffi::IsKeyPressed(K::KEY_M as i32) {
                    show_morph = !show_morph;
                }
                if ffi::IsKeyPressed(K::KEY_ZERO as i32) {
                    spotlight = None;
                }
                for k in 0..8 {
                    if ffi::IsKeyPressed(K::KEY_ONE as i32 + k as i32) {
                        spotlight = Some(k);
                        show_morph = false;
                    }
                }
            }
        }

        let (rw, rh) = unsafe { (ffi::GetRenderWidth() as f32, ffi::GetRenderHeight() as f32) };
        let scale = (rw / VW).min(rh / VH).max(0.25);
        let cam = ffi::Camera2D {
            offset: ffi::Vector2 {
                x: (rw - VW * scale) * 0.5,
                y: (rh - VH * scale) * 0.5,
            },
            target: ffi::Vector2 { x: 0.0, y: 0.0 },
            rotation: 0.0,
            zoom: scale,
        };
        let aa_px = 1.15 / scale.max(0.5);

        let bg_col = if dark_bg { rgb(18, 21, 30) } else { rgb(247, 249, 252) };
        let card_line = if dark_bg { rgba(255, 255, 255, 18) } else { rgba(20, 30, 46, 16) };
        let floor_strip = if dark_bg { rgb(36, 40, 52) } else { rgb(26, 30, 38) };
        let label_col = if dark_bg { rgba(214, 224, 238, 186) } else { rgba(74, 84, 102, 196) };

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(bg_col);
            ffi::BeginMode2D(cam);

            if show_morph {
                draw_earth_morph_sheet(time, dark_bg, aa_px);
            } else if let Some(idx) = spotlight {
                let floor_y = 530.0;
                rect_fill(0.0, floor_y, VW, VH - floor_y, floor_strip);
                draw_mono_text(Vec2::new(VW * 0.5, 68.0), names[idx], 9.0, label_col, aa_px);
                draw_earth_style(idx, VW * 0.5, floor_y, 88.0, dark_bg, aa_px);
            } else {
                // Clean 2x4 gallery grid with solid floor strips under each row
                let cw = VW / 4.0;
                let ch = VH / 2.0;
                for row in 0..2 {
                    let fy = row as f32 * ch + ch - 76.0;
                    rect_fill(0.0, fy, VW, 18.0, floor_strip);
                }
                for c_i in 1..4 {
                    let x = cw * c_i as f32;
                    draw_aa_var_curve(&[Vec2::new(x, 22.0), Vec2::new(x, VH - 22.0)], |_| 1.0, card_line, aa_px);
                }
                draw_aa_var_curve(&[Vec2::new(24.0, ch), Vec2::new(VW - 24.0, ch)], |_| 1.0, card_line, aa_px);

                for idx in 0..8 {
                    let col = idx % 4;
                    let row = idx / 4;
                    let cx = cw * (col as f32 + 0.5);
                    let floor_y = row as f32 * ch + ch - 76.0;
                    draw_mono_text(Vec2::new(cx, row as f32 * ch + 40.0), names[idx], 6.4, label_col, aa_px);
                    draw_earth_style(idx, cx, floor_y, 50.0, dark_bg, aa_px);
                }
            }

            ffi::EndMode2D();
            ffi::EndDrawing();
        }

        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let img = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(img, c.as_ptr());
                    }
                    ffi::UnloadImage(img);
                }
                break;
            }
        }
    }

    unsafe {
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch);
        ffi::CloseWindow();
    }
}
