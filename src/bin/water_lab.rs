//! 8-Style Water Form Design Gallery (`./scripts/dev.sh water`).
//!
//! Strictly NO specular highlights and NO outer borders — 8 distinct pure-fluid Water material
//! and motion concepts for the Elements protagonist, animated live at 60fps:
//!   1. Pure Translucent Aqua Gradient (通透天青渐层)
//!   2. Layered Sloshing Wave Bands (分层波浪水体)
//!   3. Elemental Caustic Veins (元素城折射水纹)
//!   4. Thin Clear-Core Water Film (薄透水膜 · 中心更透)
//!   5. Flowing Drop-Crown & Sprays (流动水冠 + 离散水珠)
//!   6. Flat Bubbling Spring Water (清泉气泡水体)
//!   7. Watercolor Wash / Ghibli Pond (水彩晕染水潭)
//!   8. Deep Aquamarine Abyss (深海青碧渐变)
//!
//! Controls: 1-8 Spotlight · 0 All 8 Grid · Space Replay Morph · T Light/Dark BG · Esc Quit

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
use std::f32::consts::{PI, TAU};
use std::ffi::CString;
use vector_aa::{draw_aa_circle, draw_aa_polygon, draw_aa_var_curve, rect_fill, BLACK, WHITE};

const VW: f32 = 1280.0;
const VH: f32 = 720.0;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t).round() as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t).round() as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t).round() as u8,
        a: (a.a as f32 + (b.a as f32 - a.a as f32) * t).round() as u8,
    }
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

fn polygon_outward_normals(pts: &[Vec2]) -> Vec<Vec2> {
    let n = pts.len();
    let mut area = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area += a.x * b.y - b.x * a.y;
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let t = next.sub(prev);
        let l = t.len().max(1e-5);
        normals.push(Vec2::new(t.y / l * sign, -t.x / l * sign));
    }
    normals
}

/// Generates a soft, low-viscosity oblate fluid silhouette resting cleanly on `floor_y`.
fn build_water_contour(
    center: Vec2,
    floor_y: f32,
    r: f32,
    time: f32,
    slosh_amp: f32,
    wave_modes: (f32, f32),
    aspect_x: f32,
    aspect_y: f32,
) -> Vec<Vec2> {
    const N: usize = 64;
    let mut pts = Vec::with_capacity(N);
    let sway = (time * 2.4).sin() * r * 0.06 * slosh_amp;
    for i in 0..N {
        let ang = i as f32 * TAU / N as f32;
        let ca = ang.cos();
        let sa = ang.sin();
        // Low-viscosity liquid puddles slightly wider toward the bottom and ripples gently on top/sides
        let top_factor = ((-sa).max(0.0)).powf(0.8);
        let bottom_spread = (sa.max(0.0)).powf(1.3) * 0.14;
        let w1 = (ang * wave_modes.0 - time * 5.0).sin() * 0.042 * slosh_amp;
        let w2 = (ang * wave_modes.1 + time * 7.2).cos() * 0.024 * slosh_amp;
        let rx = r * aspect_x * (1.0 + bottom_spread + w1 + w2);
        let ry = r * aspect_y * (1.0 + (w1 - w2) * (0.65 + 0.35 * top_factor));
        let mut px = center.x + ca * rx + sway * (0.4 - sa * 0.6);
        let mut py = center.y + sa * ry;
        if py > floor_y {
            let over = py - floor_y;
            px += ca * over * 0.35;
            py = floor_y;
        }
        pts.push(Vec2::new(px, py));
    }
    pts
}

/// Draws a smooth concentric GPU radial gradient mesh inside `contour` (NO borders, NO highlights!).
fn draw_radial_water_mesh<FCol>(
    contour: &[Vec2],
    center: Vec2,
    inner_offset: Vec2,
    color_fn: FCol,
    aa_px: f32,
) where
    FCol: Fn(f32, f32, f32) -> Color, // (frac 0..1, nx, ny)
{
    let n = contour.len();
    if n < 3 {
        return;
    }
    const RINGS: usize = 12;
    let inner_c = center.add(inner_offset);
    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut cols: Vec<Vec<Color>> = Vec::with_capacity(RINGS);

    for r_idx in 1..=RINGS {
        let frac = r_idx as f32 / RINGS as f32;
        let mut pts = Vec::with_capacity(n);
        let mut rcols = Vec::with_capacity(n);
        for &p in contour {
            let rel = p.sub(center);
            let len = rel.len().max(1.0);
            let anchor = center.lerp(inner_c, 1.0 - frac);
            pts.push(anchor.add(rel.scale(frac)));
            rcols.push(color_fn(frac, rel.x / len, rel.y / len));
        }
        rings.push(pts);
        cols.push(rcols);
    }

    let c_col = color_fn(0.0, 0.0, 0.0);
    let outer_pts = &rings[RINGS - 1];
    let outer_cols = &cols[RINGS - 1];
    let normals = polygon_outward_normals(outer_pts);
    let aa_outer: Vec<Vec2> = (0..n)
        .map(|i| outer_pts[i].add(normals[i].scale(aa_px * 1.05)))
        .collect();

    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(inner_c, c_col, rings[0][i], cols[0][i], rings[0][j], cols[0][j]);
        }
        for r_idx in 0..(RINGS - 1) {
            for i in 0..n {
                let j = (i + 1) % n;
                emit_tri(
                    rings[r_idx][i],
                    cols[r_idx][i],
                    rings[r_idx + 1][i],
                    cols[r_idx + 1][i],
                    rings[r_idx + 1][j],
                    cols[r_idx + 1][j],
                );
                emit_tri(
                    rings[r_idx][i],
                    cols[r_idx][i],
                    rings[r_idx + 1][j],
                    cols[r_idx + 1][j],
                    rings[r_idx][j],
                    cols[r_idx][j],
                );
            }
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let zi = Color { a: 0, ..outer_cols[i] };
            let zj = Color { a: 0, ..outer_cols[j] };
            emit_tri(outer_pts[i], outer_cols[i], aa_outer[i], zi, aa_outer[j], zj);
            emit_tri(outer_pts[i], outer_cols[i], aa_outer[j], zj, outer_pts[j], outer_cols[j]);
        }
        ffi::rlEnd();
    }
}

/// Iconic pure-white 2.5D Grok eyes (zero outlines, floating gently inside each water style).
fn draw_simple_grok_eyes(center: Vec2, r: f32, time: f32, aa_px: f32) {
    let look_x = (time * 1.3).sin() * r * 0.08;
    let look_y = (time * 0.9).cos() * r * 0.04;
    let blink_phase = time % 4.2;
    let blink = if blink_phase > 4.02 {
        (((blink_phase - 4.02) / 0.18) * PI).sin()
    } else {
        0.0
    };
    let ew = r * 0.175;
    let eh = (r * 0.285 * (1.0 - blink * 0.86)).max(r * 0.04);

    for sgn in [-1.0f32, 1.0] {
        let ec = Vec2::new(center.x + sgn * r * 0.255 + look_x, center.y - r * 0.04 + look_y);
        let mut pts = Vec::with_capacity(28);
        for k in 0..28 {
            let a = k as f32 * TAU / 28.0;
            let ca = a.cos();
            let sa = a.sin();
            let sx = ca.signum() * ca.abs().powf(0.75);
            let sy = sa.signum() * sa.abs().powf(0.75);
            pts.push(Vec2::new(ec.x + sx * ew, ec.y + sy * eh));
        }
        draw_aa_polygon(ec, &pts, WHITE, aa_px);
    }
}

/// Draws a flat, borderless, highlight-free velocity-stretched teardrop water droplet.
fn draw_flat_water_drop(pos: Vec2, dir: Vec2, r: f32, stretch: f32, col: Color, aa_px: f32) {
    let px = -dir.y;
    let py = dir.x;
    const N: usize = 18;
    let mut pts = Vec::with_capacity(N);
    for i in 0..N {
        let a = i as f32 * TAU / N as f32;
        let ca = a.cos();
        let sa = a.sin();
        let along = if ca >= 0.0 {
            ca * r * (1.0 + (stretch - 1.0) * 0.4)
        } else {
            ca * r * (1.0 + (stretch - 1.0) * 1.4)
        };
        let taper = if ca < 0.0 { (1.0 + ca * 0.5).max(0.32) } else { 1.0 };
        let across = sa * r * 0.86 * taper;
        pts.push(Vec2::new(
            pos.x + dir.x * along + px * across,
            pos.y + dir.y * along + py * across,
        ));
    }
    draw_aa_polygon(pos, &pts, col, aa_px);
}

/// Draws splash droplets emitted during the morph burst (pure flat translucent water, NO highlights!).
fn draw_morph_splash_drops(center: Vec2, r: f32, splash_t: f32, col: Color, aa_px: f32) {
    if splash_t <= 0.0 || splash_t >= 1.0 {
        return;
    }
    let fade = (1.0 - ((splash_t - 0.52) / 0.48).clamp(0.0, 1.0)).powf(1.3);
    let specs: [(f32, f32, f32, f32); 6] = [
        (-2.55, 1.85, 0.14, 0.00),
        (-2.05, 2.20, 0.11, 0.03),
        (-1.62, 2.35, 0.09, 0.02),
        (-1.18, 2.15, 0.12, 0.04),
        (-0.62, 1.90, 0.15, 0.01),
        (-2.30, 1.45, 0.08, 0.06),
    ];
    for (ang, reach, rmult, delay) in specs {
        let p = ((splash_t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        if p <= 0.0 || p >= 1.0 {
            continue;
        }
        let vx = ang.cos() * r * reach * 1.65;
        let vy0 = ang.sin() * r * reach * 1.95 - r * 0.55;
        let g = r * 4.4;
        let x = center.x + ang.cos() * r * 0.72 + vx * p;
        let y = center.y + ang.sin() * r * 0.72 + vy0 * p + 0.5 * g * p * p;
        let v_cur = Vec2::new(vx, vy0 + g * p);
        let l = v_cur.len().max(1.0);
        let dir = v_cur.scale(1.0 / l);
        let dr = r * rmult * (1.0 - p * 0.35);
        let dcol = Color {
            a: (col.a as f32 * fade) as u8,
            ..col
        };
        draw_flat_water_drop(Vec2::new(x, y), dir, dr, 1.45, dcol, aa_px);
    }
}

/// Renders one of the 8 distinct highlight-free, border-free Water styles in a cell.
fn draw_water_style(
    idx: usize,
    center: Vec2,
    floor_y: f32,
    r: f32,
    time: f32,
    water_mix: f32,
    splash_t: f32,
    aa_px: f32,
) {
    let splash_boost = if splash_t > 0.0 && splash_t < 1.0 {
        (splash_t * PI).sin() * 1.35
    } else {
        0.0
    };
    let slosh = 1.0 + splash_boost;

    match idx {
        // 1. Pure Translucent Aqua Gradient (通透天青渐层 — ultra-clean minimalist)
        0 => {
            let contour = build_water_contour(center, floor_y, r, time, slosh, (3.0, 5.0), 1.24, 0.88);
            draw_morph_splash_drops(center, r, splash_t, rgba(52, 178, 246, 205), aa_px);
            draw_radial_water_mesh(
                &contour,
                center,
                Vec2::new(0.0, r * 0.08),
                |f, _nx, ny| {
                    let inner = rgba(132, 222, 255, 175);
                    let mid = rgba(52, 176, 246, 205);
                    let outer = rgba(24, 132, 226, 228);
                    let mut c = if f < 0.55 {
                        lerp_c(inner, mid, smoothstep(f / 0.55))
                    } else {
                        lerp_c(mid, outer, smoothstep((f - 0.55) / 0.45))
                    };
                    // Subtle warm-depth shift toward bottom
                    c = lerp_c(c, rgba(18, 110, 212, 232), ny.max(0.0) * f * 0.25);
                    lerp_c(BLACK, c, water_mix)
                },
                aa_px,
            );
            draw_simple_grok_eyes(center, r, time, aa_px);
        }

        // 2. Layered Sloshing Wave Bands (分层波浪水体 — clean depth strata sloshing inside)
        1 => {
            let contour = build_water_contour(center, floor_y, r, time + 0.7, slosh, (4.0, 6.0), 1.26, 0.86);
            draw_morph_splash_drops(center, r, splash_t, rgba(56, 184, 248, 210), aa_px);
            // Layer 1: full upper airy aqua body
            draw_aa_polygon(center, &contour, lerp_c(BLACK, rgba(114, 214, 255, 198), water_mix), aa_px);

            // Layer 2: mid-depth sloshing wave band clipped cleanly to contour
            let mid_y = center.y - r * 0.08;
            let mid_band: Vec<Vec2> = contour
                .iter()
                .map(|&p| {
                    let wave = ((p.x - center.x) * 0.075 - time * 4.2).sin() * r * 0.10 * slosh;
                    Vec2::new(p.x, p.y.max(mid_y + wave))
                })
                .collect();
            draw_aa_polygon(
                Vec2::new(center.x, center.y + r * 0.22),
                &mid_band,
                lerp_c(BLACK, rgba(44, 168, 244, 212), water_mix),
                aa_px,
            );

            // Layer 3: deep bottom water belly sloshing slightly out of phase
            let bot_y = center.y + r * 0.30;
            let bot_band: Vec<Vec2> = contour
                .iter()
                .map(|&p| {
                    let wave = ((p.x - center.x) * 0.09 + time * 3.5).cos() * r * 0.08 * slosh;
                    Vec2::new(p.x, p.y.max(bot_y + wave))
                })
                .collect();
            draw_aa_polygon(
                Vec2::new(center.x, center.y + r * 0.48),
                &bot_band,
                lerp_c(BLACK, rgba(20, 124, 220, 224), water_mix),
                aa_px,
            );
            draw_simple_grok_eyes(center, r, time + 0.4, aa_px);
        }

        // 3. Elemental Caustic Veins (元素城折射水纹 — soft internal pool-light ribbons, zero white gloss!)
        2 => {
            let contour = build_water_contour(center, floor_y, r, time + 1.4, slosh, (3.0, 7.0), 1.25, 0.87);
            draw_morph_splash_drops(center, r, splash_t, rgba(46, 188, 246, 200), aa_px);
            draw_radial_water_mesh(
                &contour,
                center,
                Vec2::new(0.0, r * 0.05),
                |f, _nx, ny| {
                    let base = lerp_c(rgba(36, 166, 238, 198), rgba(16, 118, 212, 225), smoothstep(f));
                    let c = lerp_c(base, rgba(64, 204, 248, 205), (-ny).max(0.0) * 0.28);
                    lerp_c(BLACK, c, water_mix)
                },
                aa_px,
            );
            // 3 soft drifting cyan-aqua internal caustic veins (pure refraction color, NOT white gloss!)
            if water_mix > 0.1 {
                for v_idx in 0..3 {
                    let phase = v_idx as f32 * 2.1;
                    let y_off = (-0.34 + v_idx as f32 * 0.34) * r;
                    let span = (0.76 - (v_idx as f32 - 1.0).abs() * 0.16) * r;
                    let mut pts = Vec::with_capacity(18);
                    for k in 0..=17 {
                        let s = k as f32 / 17.0;
                        let lx = (s - 0.5) * 2.0 * span;
                        let ly = y_off
                            + (s * 4.8 - time * 3.2 + phase).sin() * r * 0.12
                            + (s * 2.2 + time * 1.8).cos() * r * 0.05;
                        pts.push(Vec2::new(center.x + lx, (center.y + ly).min(floor_y - 4.0)));
                    }
                    let c_vein = rgba(136, 236, 255, (water_mix * (78.0 + v_idx as f32 * 14.0)) as u8);
                    draw_aa_var_curve(
                        &pts,
                        |s| (r * 0.14 * (s * PI).sin().powf(0.8)).max(0.6),
                        c_vein,
                        aa_px,
                    );
                }
            }
            draw_simple_grok_eyes(center, r, time + 0.9, aa_px);
        }

        // 4. Thin Clear-Core Water Film (薄透水膜 · 中心极透、边缘渐浓 — inverted optical transparency!)
        3 => {
            let contour = build_water_contour(center, floor_y, r, time + 2.0, slosh, (4.0, 5.0), 1.28, 0.85);
            draw_morph_splash_drops(center, r, splash_t, rgba(64, 198, 252, 185), aa_px);
            draw_radial_water_mesh(
                &contour,
                center,
                Vec2::new(0.0, 0.0),
                |f, _nx, _ny| {
                    // Ultra-translucent clear core -> richer saturated turquoise outer volume (seamless, zero inner spot!)
                    let clear_core = rgba(126, 222, 255, 118);
                    let mid_film = rgba(68, 194, 250, 158);
                    let thick_edge = rgba(26, 152, 238, 228);
                    let c = if f < 0.62 {
                        lerp_c(clear_core, mid_film, smoothstep(f / 0.62))
                    } else {
                        lerp_c(mid_film, thick_edge, smoothstep((f - 0.62) / 0.38))
                    };
                    lerp_c(BLACK, c, water_mix)
                },
                aa_px,
            );
            draw_simple_grok_eyes(center, r, time + 1.2, aa_px);
        }

        // 5. Flowing Drop-Crown & Floating Sprays (流动水冠 + 离散水珠 — lively splashing liquid energy)
        4 => {
            let contour = build_water_contour(center, floor_y, r, time + 2.8, slosh * 1.35, (5.0, 7.0), 1.22, 0.88);
            draw_morph_splash_drops(center, r, splash_t, rgba(42, 176, 248, 215), aa_px);
            draw_radial_water_mesh(
                &contour,
                center,
                Vec2::new(0.0, r * 0.10),
                |f, _nx, ny| {
                    let c = lerp_c(rgba(96, 212, 255, 196), rgba(28, 146, 236, 228), smoothstep(f));
                    lerp_c(BLACK, lerp_c(c, rgba(16, 118, 218, 234), ny.max(0.0) * 0.25), water_mix)
                },
                aa_px,
            );
            // 5 lively detached translucent water droplets orbiting/bouncing organically above the wavy body!
            if water_mix > 0.2 {
                let orbit_specs: [(f32, f32, f32, f32); 5] = [
                    (-2.35, 1.28, 0.145, 2.8),
                    (-1.78, 1.36, 0.105, 3.4),
                    (-1.32, 1.32, 0.130, 2.5),
                    (-0.76, 1.26, 0.115, 3.1),
                    (-2.02, 1.52, 0.075, 4.0),
                ];
                for (i, (base_a, dist_m, rm, spd)) in orbit_specs.into_iter().enumerate() {
                    let bob = (time * spd + i as f32 * 1.7).sin();
                    let ang = base_a + (time * (spd * 0.55) + i as f32).cos() * 0.16;
                    let dist = r * (dist_m + bob * 0.14);
                    let pos = Vec2::new(center.x + ang.cos() * dist * 1.12, center.y + ang.sin() * dist * 0.92);
                    let dir = Vec2::new(-ang.sin() * bob.signum(), -0.75 + bob * 0.35);
                    let l = dir.len().max(0.1);
                    let col = rgba(52, 184, 248, (water_mix * (185.0 + bob * 30.0)) as u8);
                    draw_flat_water_drop(pos, dir.scale(1.0 / l), r * rm, 1.32, col, aa_px);
                }
            }
            draw_simple_grok_eyes(center, r, time + 1.6, aa_px);
        }

        // 6. Flat Bubbling Spring Water (清泉气泡水体 — sea-glass aqua + flat translucent rising bubbles)
        5 => {
            let contour = build_water_contour(center, floor_y, r, time + 3.5, slosh, (3.0, 6.0), 1.25, 0.87);
            draw_morph_splash_drops(center, r, splash_t, rgba(58, 198, 232, 205), aa_px);
            draw_radial_water_mesh(
                &contour,
                center,
                Vec2::new(0.0, r * 0.06),
                |f, _nx, _ny| {
                    let c = lerp_c(rgba(82, 212, 238, 195), rgba(26, 158, 214, 224), smoothstep(f));
                    lerp_c(BLACK, c, water_mix)
                },
                aa_px,
            );
            // 7 flat translucent pale-aqua rising bubbles inside (ZERO white specular dots!)
            if water_mix > 0.15 {
                let bubs: [(f32, f32, f32, f32); 7] = [
                    (-0.56, 0.12, 0.105, 0.28),
                    (0.58, 0.44, 0.095, 0.24),
                    (-0.34, 0.72, 0.072, 0.32),
                    (0.32, 0.20, 0.080, 0.26),
                    (0.04, 0.84, 0.064, 0.30),
                    (-0.66, 0.56, 0.068, 0.22),
                    (0.46, 0.78, 0.060, 0.34),
                ];
                for (i, (ux, ph, rm, spd)) in bubs.into_iter().enumerate() {
                    let v = (ph + time * spd) % 1.0;
                    let fade = (v * PI).sin().powf(0.65) * water_mix;
                    let sway = (time * 3.0 + i as f32 * 1.4).sin() * r * 0.07;
                    let bx = center.x + ux * r * 0.95 + sway;
                    let by = center.y + (0.52 - v * 1.05) * r * 0.82;
                    draw_aa_circle(
                        Vec2::new(bx, by),
                        r * rm,
                        rgba(182, 244, 255, (fade * 128.0) as u8),
                        aa_px,
                    );
                }
            }
            draw_simple_grok_eyes(center, r, time + 2.0, aa_px);
        }

        // 7. Watercolor Wash / Ghibli Pond (水彩晕染 — painterly overlapping translucent aqua washes)
        6 => {
            let contour = build_water_contour(center, floor_y, r, time + 4.1, slosh, (3.0, 5.0), 1.26, 0.86);
            draw_morph_splash_drops(center, r, splash_t, rgba(72, 192, 238, 185), aa_px);
            // Base soft wash
            draw_aa_polygon(center, &contour, lerp_c(BLACK, rgba(96, 206, 246, 152), water_mix), aa_px);
            // 3 softly shifted, differently tinted translucent watercolor blobs bleeding together
            let washes: [(f32, f32, f32, Color); 3] = [
                (-0.14, 0.08, 0.94, rgba(42, 168, 238, 118)),
                (0.16, 0.10, 0.90, rgba(54, 206, 224, 115)),
                (0.02, -0.06, 0.86, rgba(32, 146, 228, 108)),
            ];
            for (i, (ox, oy, sc, wcol)) in washes.into_iter().enumerate() {
                let dx = ox * r + (time * (2.1 + i as f32 * 0.6) + i as f32 * 2.0).sin() * r * 0.08;
                let dy = oy * r + (time * (1.8 + i as f32 * 0.5) + i as f32).cos() * r * 0.05;
                let wc = Vec2::new(center.x + dx, center.y + dy);
                let wpts = build_water_contour(wc, floor_y, r * sc, time + i as f32 * 1.9, slosh * 0.9, (3.0, 5.0), 1.20, 0.85);
                draw_aa_polygon(wc, &wpts, lerp_c(BLACK, wcol, water_mix), aa_px);
            }
            draw_simple_grok_eyes(center, r, time + 2.5, aa_px);
        }

        // 8. Deep Aquamarine Abyss (深海青碧渐变 — luminous aquamarine core -> deep sapphire-teal outer)
        _ => {
            let contour = build_water_contour(center, floor_y, r, time + 4.9, slosh, (3.0, 5.0), 1.24, 0.88);
            draw_morph_splash_drops(center, r, splash_t, rgba(34, 198, 212, 215), aa_px);
            draw_radial_water_mesh(
                &contour,
                center,
                Vec2::new(0.0, r * 0.06),
                |f, _nx, ny| {
                    let core = rgba(52, 224, 216, 218);
                    let mid = rgba(18, 152, 198, 232);
                    let outer = rgba(14, 78, 158, 242);
                    let mut c = if f < 0.52 {
                        lerp_c(core, mid, smoothstep(f / 0.52))
                    } else {
                        lerp_c(mid, outer, smoothstep((f - 0.52) / 0.48))
                    };
                    c = lerp_c(c, rgba(10, 56, 128, 245), ny.max(0.0) * f * 0.24);
                    lerp_c(BLACK, c, water_mix)
                },
                aa_px,
            );
            draw_simple_grok_eyes(center, r, time + 3.0, aa_px);
        }
    }
}

fn main() {
    let capture = std::env::var("WATER_CAPTURE").ok();
    let capture_t: f32 = std::env::var("WATER_CAPTURE_TIME")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.2);
    let mut dark_bg = std::env::var("WATER_DARK_BG").is_ok_and(|v| v == "1");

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
        ffi::InitWindow(1280, 720, c"Water Form Lab (8 Styles - No Highlight / No Border) | 1-8 Zoom · 0 Grid · T BG · Space Replay".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("water_lab: failed to open graphics window");
            std::process::exit(1);
        }
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 16384));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetTargetFPS(60);
        batch
    };

    let mut time = if capture.is_some() { capture_t } else { 0.85f32 };
    let mut spotlight: Option<usize> = None;
    let mut frames_left = capture.as_ref().map(|_| 3usize);

    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() {
            0.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.05)
        };
        time += dt;

        if capture.is_none() {
            unsafe {
                if ffi::IsKeyPressed(K::KEY_T as i32) {
                    dark_bg = !dark_bg;
                }
                if ffi::IsKeyPressed(K::KEY_SPACE as i32) {
                    time = 0.0;
                }
                if ffi::IsKeyPressed(K::KEY_ZERO as i32) {
                    spotlight = None;
                }
                let num_keys = [
                    K::KEY_ONE,
                    K::KEY_TWO,
                    K::KEY_THREE,
                    K::KEY_FOUR,
                    K::KEY_FIVE,
                    K::KEY_SIX,
                    K::KEY_SEVEN,
                    K::KEY_EIGHT,
                ];
                for (i, k) in num_keys.into_iter().enumerate() {
                    if ffi::IsKeyPressed(k as i32) {
                        spotlight = if spotlight == Some(i) { None } else { Some(i) };
                    }
                }
            }
        }

        // Smooth 5.2s demo cycle: 0..0.65 Origin Black -> 0.65..1.35 Splash Morph -> 1.35..4.65 Liquid -> 4.65..5.20 Condense
        let cyc = time % 5.20;
        let (water_mix, splash_t) = if cyc < 0.65 {
            (0.0, 0.0)
        } else if cyc < 1.35 {
            let u = (cyc - 0.65) / 0.70;
            (smoothstep((u / 0.42).min(1.0)), u)
        } else if cyc < 4.65 {
            (1.0, 0.0)
        } else {
            let u = (cyc - 4.65) / 0.55;
            (1.0 - smoothstep(u), 0.0)
        };

        let (sw, sh) = unsafe {
            if cfg!(target_os = "macos") {
                (ffi::GetRenderWidth().max(1) as f32, ffi::GetRenderHeight().max(1) as f32)
            } else {
                (ffi::GetScreenWidth().max(1) as f32, ffi::GetScreenHeight().max(1) as f32)
            }
        };
        let scale = (sw / VW).min(sh / VH);
        let off_x = (sw - VW * scale) * 0.5;
        let off_y = (sh - VH * scale) * 0.5;
        let cam = ffi::Camera2D {
            offset: ffi::Vector2 { x: off_x, y: off_y },
            target: ffi::Vector2 { x: 0.0, y: 0.0 },
            rotation: 0.0,
            zoom: scale,
        };
        let aa_px = 1.15 / scale.max(0.5);

        let bg_col = if dark_bg { rgb(18, 20, 28) } else { rgb(248, 250, 253) };
        let floor_col = if dark_bg { rgb(36, 38, 50) } else { rgb(24, 26, 32) };
        let div_col = if dark_bg { rgba(255, 255, 255, 22) } else { rgba(0, 0, 0, 18) };
        let badge_bg = if dark_bg { rgba(110, 114, 128, 175) } else { rgba(104, 108, 120, 185) };

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(bg_col);
            ffi::BeginMode2D(cam);

            if let Some(idx) = spotlight {
                let floor_y = 555.0;
                rect_fill(0.0, floor_y, VW, VH - floor_y, floor_col);
                let r = 104.0;
                let center = Vec2::new(VW * 0.5, floor_y - r * 0.80);
                draw_water_style(idx, center, floor_y, r, time, water_mix, splash_t, aa_px);
                // Crisp number badge top-left
                let bc = Vec2::new(42.0, 40.0);
                draw_aa_circle(bc, 16.0, badge_bg, aa_px);
                let num = format!("{}", idx + 1);
                draw_mono_text(bc, &num, 6.5, WHITE, aa_px);
            } else {
                let cw = VW / 4.0;
                let ch = VH / 2.0;
                for idx in 0..8 {
                    let col = (idx % 4) as f32;
                    let row = (idx / 4) as f32;
                    let x0 = col * cw;
                    let y0 = row * ch;
                    let floor_y = y0 + ch - 52.0;

                    rect_fill(x0, floor_y, cw, 52.0, floor_col);
                    let r = 56.0;
                    let center = Vec2::new(x0 + cw * 0.5, floor_y - r * 0.80);
                    draw_water_style(idx, center, floor_y, r, time, water_mix, splash_t, aa_px);

                    // Clean flat number badge (1..8) top-left of each cell
                    let bc = Vec2::new(x0 + 26.0, y0 + 26.0);
                    draw_aa_circle(bc, 12.0, badge_bg, aa_px);
                    let num = format!("{}", idx + 1);
                    draw_mono_text(bc, &num, 4.8, WHITE, aa_px);
                }

                // Subtle grid hairlines
                for c in 1..4 {
                    let x = c as f32 * cw;
                    draw_aa_var_curve(&[Vec2::new(x, 0.0), Vec2::new(x, VH)], |_| 1.0, div_col, aa_px);
                }
                draw_aa_var_curve(&[Vec2::new(0.0, ch), Vec2::new(VW, ch)], |_| 1.0, div_col, aa_px);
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
