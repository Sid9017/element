//! 8-Style Wind / Gas Form Design Gallery (`wind_lab`).
//!
//! Strictly NO glossy highlights and NO harsh outlines — 8 distinct cloud/gas translucent hybrid
//! designs for the Elements protagonist, featuring:
//!   - Straining (`> <` black orb) -> Popcorn-Pop burst -> Floating Cloud/Gas Translucent Body
//!   - Zelda: Breath of the Wild–inspired circular stamina countdown ring beside the hero
//!
//! 8 Styles:
//!   1. Soft Cumulus Mist     (柔雾蓬松云)
//!   2. Mint Zephyr Vapor     (薄荷流岚气团)
//!   3. Popcorn Puff Cloud    (爆米花蓬松云团)
//!   4. Sky-Cotton Vapor      (晴空棉絮气云)
//!   5. Swirling Mist Vortex  (烟岚旋流气雾)
//!   6. Pearlescent Vapor     (珍珠柔雾云团)
//!   7. Feathered Breeze Haze (晨雾羽云)
//!   8. Core + Cloud Orbit    (青岚内核 + 伴飞云朵)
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
use std::f32::consts::{FRAC_PI_2, PI, TAU};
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

/// Silky smooth GPU radial-feathered cloud/vapor puff (zero onion-ring banding, zero borders!).
/// `solid_frac` controls how plush vs misty the puff is (0.0 = pure vapor mist, 0.72 = plush cloud puff).
fn draw_soft_puff(c: Vec2, rx: f32, ry: f32, core_col: Color, rim_col: Color, solid_frac: f32) {
    const SEGS: usize = 44;
    const RINGS: usize = 10;
    let ring_col = |t: f32| -> Color {
        let base = lerp_c(core_col, rim_col, smoothstep(t));
        let alpha_mult = if t <= solid_frac {
            1.0
        } else {
            let u = ((t - solid_frac) / (1.0 - solid_frac).max(0.05)).clamp(0.0, 1.0);
            (1.0 - smoothstep(u)).powf(1.35)
        };
        Color {
            a: (base.a as f32 * alpha_mult).round() as u8,
            ..base
        }
    };

    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut cols: Vec<Color> = Vec::with_capacity(RINGS);
    for r_i in 1..=RINGS {
        let frac = r_i as f32 / RINGS as f32;
        let mut pts = Vec::with_capacity(SEGS);
        for s in 0..SEGS {
            let a = s as f32 * TAU / SEGS as f32;
            pts.push(Vec2::new(c.x + a.cos() * rx * frac, c.y + a.sin() * ry * frac));
        }
        rings.push(pts);
        cols.push(ring_col(frac));
    }

    let c0 = ring_col(0.0);
    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for s in 0..SEGS {
            let n = (s + 1) % SEGS;
            emit_tri(c, c0, rings[0][s], cols[0], rings[0][n], cols[0]);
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

/// Smooth soft-edged radial gradient polygon for organic cloud-mist silhouettes.
fn draw_feathered_cloud_poly(
    center: Vec2,
    pts: &[Vec2],
    core_col: Color,
    edge_col: Color,
    feather_px: f32,
) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    const RINGS: usize = 8;
    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut cols: Vec<Color> = Vec::with_capacity(RINGS);
    for r_i in 1..=RINGS {
        let frac = r_i as f32 / RINGS as f32;
        let mut rp = Vec::with_capacity(n);
        for &p in pts {
            rp.push(center.lerp(p, frac));
        }
        rings.push(rp);
        cols.push(lerp_c(core_col, edge_col, smoothstep(frac)));
    }

    // Soft vapor feather ring outside outer contour
    let mut outer_pts = Vec::with_capacity(n);
    for &p in pts {
        let d = p.sub(center);
        let len = d.len().max(1.0);
        outer_pts.push(p.add(d.scale(feather_px / len)));
    }
    let zero_edge = Color { a: 0, ..edge_col };

    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(center, core_col, rings[0][i], cols[0], rings[0][j], cols[0]);
        }
        for r_i in 0..(RINGS - 1) {
            let ca = cols[r_i];
            let cb = cols[r_i + 1];
            for i in 0..n {
                let j = (i + 1) % n;
                emit_tri(rings[r_i][i], ca, rings[r_i + 1][i], cb, rings[r_i + 1][j], cb);
                emit_tri(rings[r_i][i], ca, rings[r_i + 1][j], cb, rings[r_i][j], ca);
            }
        }
        let last = &rings[RINGS - 1];
        let lc = cols[RINGS - 1];
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(last[i], lc, outer_pts[i], zero_edge, outer_pts[j], zero_edge);
            emit_tri(last[i], lc, outer_pts[j], zero_edge, last[j], lc);
        }
        ffi::rlEnd();
    }
}

/// Crisp expressive 2.5D Grok eyes (super-ellipses, matching our Origin / Fire / Water hero).
fn draw_grok_eyes(center: Vec2, r: f32, look: Vec2, col: Color, aa_px: f32) {
    let ew = r * 0.165;
    let eh = r * 0.265;
    for sgn in [-1.0f32, 1.0] {
        let ec = Vec2::new(
            center.x + sgn * r * 0.245 + look.x * r * 0.16,
            center.y - r * 0.04 + look.y * r * 0.12,
        );
        let mut pts = Vec::with_capacity(28);
        for k in 0..28 {
            let a = k as f32 * TAU / 28.0;
            let ca = a.cos();
            let sa = a.sin();
            pts.push(Vec2::new(
                ec.x + ca.signum() * ca.abs().powf(0.74) * ew,
                ec.y + sa.signum() * sa.abs().powf(0.74) * eh,
            ));
        }
        draw_aa_polygon(ec, &pts, col, aa_px);
    }
}

/// Straining `> <` eyes for the black Origin orb right before popcorn-popping into Wind!
fn draw_strain_eyes(center: Vec2, r: f32, col: Color, aa_px: f32) {
    let w = r * 0.17;
    let h = r * 0.15;
    let lx = center.x - r * 0.25;
    let rx = center.x + r * 0.25;
    let cy = center.y - r * 0.05;
    // Left `>`
    draw_aa_var_curve(
        &[Vec2::new(lx - w, cy - h), Vec2::new(lx + w * 0.65, cy), Vec2::new(lx - w, cy + h)],
        |_| r * 0.075,
        col,
        aa_px,
    );
    // Right `<`
    draw_aa_var_curve(
        &[Vec2::new(rx + w, cy - h), Vec2::new(rx - w * 0.65, cy), Vec2::new(rx + w, cy + h)],
        |_| r * 0.075,
        col,
        aa_px,
    );
}

/// Zelda: Breath of the Wild–inspired flat frameless circular stamina countdown ring!
/// Depletes smoothly counter-clockwise from 12 o'clock (remaining arc stays clockwise from 12 o'clock),
/// with a subtle pale "recently drained" receding wedge and amber-red warning below 28%.
fn draw_botw_stamina_ring(
    c: Vec2,
    r_inner: f32,
    r_outer: f32,
    frac: f32,
    time: f32,
    dark_bg: bool,
    aa_px: f32,
) {
    let frac = frac.clamp(0.0, 1.0);
    let low = frac < 0.28;

    let draw_annulus_arc = |a0: f32, a1: f32, ri: f32, ro: f32, col: Color| {
        if a1 <= a0 + 1e-4 {
            return;
        }
        let segs = (((a1 - a0) / TAU) * 72.0).ceil().clamp(4.0, 72.0) as usize;
        let zero = Color { a: 0, ..col };
        let ri_aa = (ri - aa_px).max(0.5);
        let ro_aa = ro + aa_px;
        unsafe {
            ffi::rlBegin(ffi::RL_TRIANGLES as i32);
            for k in 0..segs {
                let t0 = a0 + (a1 - a0) * (k as f32 / segs as f32);
                let t1 = a0 + (a1 - a0) * ((k + 1) as f32 / segs as f32);
                let (s0, c0) = t0.sin_cos();
                let (s1, c1) = t1.sin_cos();
                let i0 = Vec2::new(c.x + c0 * ri, c.y + s0 * ri);
                let i1 = Vec2::new(c.x + c1 * ri, c.y + s1 * ri);
                let o0 = Vec2::new(c.x + c0 * ro, c.y + s0 * ro);
                let o1 = Vec2::new(c.x + c1 * ro, c.y + s1 * ro);
                // Solid body
                emit_tri(i0, col, o0, col, o1, col);
                emit_tri(i0, col, o1, col, i1, col);
                // Outer AA fringe
                let oo0 = Vec2::new(c.x + c0 * ro_aa, c.y + s0 * ro_aa);
                let oo1 = Vec2::new(c.x + c1 * ro_aa, c.y + s1 * ro_aa);
                emit_tri(o0, col, oo0, zero, oo1, zero);
                emit_tri(o0, col, oo1, zero, o1, col);
                // Inner AA fringe
                let ii0 = Vec2::new(c.x + c0 * ri_aa, c.y + s0 * ri_aa);
                let ii1 = Vec2::new(c.x + c1 * ri_aa, c.y + s1 * ri_aa);
                emit_tri(ii0, zero, i0, col, i1, col);
                emit_tri(ii0, zero, i1, col, ii1, zero);
            }
            ffi::rlEnd();
        }
    };

    // 1. Subtle flat translucent dark backing ring (frameless, zero outer stroke!)
    let track_col = if dark_bg {
        rgba(24, 30, 38, 175)
    } else {
        rgba(46, 56, 68, 92)
    };
    draw_annulus_arc(-FRAC_PI_2, -FRAC_PI_2 + TAU, r_inner - 1.2, r_outer + 1.2, track_col);

    // 2. Subtle inner shadow track for clean contrast
    let empty_col = if dark_bg {
        rgba(255, 255, 255, 26)
    } else {
        rgba(255, 255, 255, 62)
    };
    draw_annulus_arc(-FRAC_PI_2, -FRAC_PI_2 + TAU, r_inner, r_outer, empty_col);

    // 3. Authentic BotW "recently drained" pale-cream receding tail ahead of the active countdown edge
    if frac > 0.01 && frac < 0.96 {
        let a_start = -FRAC_PI_2 + frac * TAU;
        let a_end = -FRAC_PI_2 + (frac + 0.065).min(1.0) * TAU;
        let drain_col = if low {
            rgba(255, 198, 176, 175)
        } else {
            rgba(232, 255, 212, 165)
        };
        draw_annulus_arc(a_start, a_end, r_inner, r_outer, drain_col);
    }

    // 4. Active remaining stamina arc (BotW luminous emerald-lime -> pulsing coral-red when low!)
    if frac > 0.005 {
        let active_col = if low {
            let pulse = 0.5 + 0.5 * (time * 11.0).sin();
            lerp_c(rgb(238, 62, 52), rgb(255, 148, 72), pulse * 0.55)
        } else {
            rgb(44, 218, 126)
        };
        let a0 = -FRAC_PI_2;
        let a1 = a0 + frac * TAU;
        draw_annulus_arc(a0, a1, r_inner, r_outer, active_col);

        // Soft bright inner-core highlight band along the stamina ring (flat, zero specular dot!)
        let core_tint = if low {
            rgba(255, 224, 196, 130)
        } else {
            rgba(182, 255, 198, 135)
        };
        let mid_r = (r_inner + r_outer) * 0.5;
        let half_w = (r_outer - r_inner) * 0.24;
        draw_annulus_arc(a0, a1, mid_r - half_w, mid_r + half_w, core_tint);
    }
}

/// Draws one of the 8 Wind / Gas translucent cloud-hybrid hero styles!
#[allow(clippy::too_many_arguments)]
fn draw_wind_style(
    style: usize,
    base_c: Vec2,
    r: f32,
    time: f32,
    dark_bg: bool,
    stamina_frac: f32,
    aa_px: f32,
) {
    // Gentle buoyant hover bob
    let bob_y = (time * 2.1 + style as f32 * 0.85).sin() * 5.0;
    let bob_x = (time * 1.3 + style as f32 * 1.1).cos() * 2.2;
    let c = Vec2::new(base_c.x + bob_x, base_c.y + bob_y);

    // Subtle soft ground shadow below the floating cloud hero
    let shadow_c = Vec2::new(base_c.x, base_c.y + r * 1.48);
    let shadow_col = if dark_bg {
        rgba(0, 0, 0, 72)
    } else {
        rgba(70, 92, 114, 34)
    };
    draw_soft_puff(shadow_c, r * 0.85, r * 0.16, shadow_col, shadow_col, 0.25);

    // Eye ink color: deep charcoal-slate pops cleanly against translucent pale clouds on BOTH dark & light BGs!
    let eye_dark = rgb(24, 34, 46);
    let eye_white = WHITE;

    match style {
        // #1: Soft Cumulus Mist (柔雾蓬松云) — plush overlapping pearl-sky cloud lobes fading into vapor!
        0 => {
            let core = if dark_bg { rgba(232, 246, 255, 198) } else { rgba(176, 214, 240, 204) };
            let mist = if dark_bg { rgba(188, 226, 252, 132) } else { rgba(142, 194, 232, 138) };
            let halo = if dark_bg { rgba(170, 220, 252, 62) } else { rgba(132, 188, 228, 66) };

            // Outer translucent gas aura
            draw_soft_puff(c, r * 1.48, r * 1.18, halo, halo, 0.18);

            // 6 organic puffy cumulus lobes blending seamlessly
            let lobes = [
                (-0.58, 0.16, 0.62, 0.56, 0.0),
                (0.60, 0.14, 0.60, 0.54, 1.2),
                (-0.32, -0.34, 0.64, 0.58, 2.1),
                (0.30, -0.36, 0.62, 0.58, 3.4),
                (0.0, 0.24, 0.72, 0.54, 4.2),
                (0.0, -0.06, 0.78, 0.68, 0.7),
            ];
            for &(ox, oy, rx, ry, ph) in &lobes {
                let d = (time * 1.9 + ph).sin() * 2.2;
                let pc = Vec2::new(c.x + ox * r + d * 0.5, c.y + oy * r + d * 0.4);
                draw_soft_puff(pc, rx * r, ry * r, core, mist, 0.56);
            }
            // Soft drifting vapor wisp trailing off the top-left
            let wisp = Vec2::new(c.x - r * 0.96, c.y - r * 0.44 + (time * 2.4).sin() * 3.0);
            draw_soft_puff(wisp, r * 0.28, r * 0.20, mist, halo, 0.30);
            draw_grok_eyes(c, r, Vec2::new(0.05, 0.0), eye_dark, aa_px);
        }

        // #2: Mint Zephyr Vapor (薄荷流岚气团) — translucent seafoam-mint gas cloud + internal breeze curls!
        1 => {
            let core = if dark_bg { rgba(188, 252, 242, 188) } else { rgba(114, 218, 206, 198) };
            let edge = if dark_bg { rgba(112, 234, 224, 128) } else { rgba(78, 196, 188, 134) };
            let aura = if dark_bg { rgba(126, 242, 232, 58) } else { rgba(96, 212, 202, 54) };

            draw_soft_puff(c, r * 1.46, r * 1.24, aura, aura, 0.14);

            // Soft undulating cloud-gas polygon
            const N: usize = 64;
            let mut pts = Vec::with_capacity(N);
            for i in 0..N {
                let a = i as f32 * TAU / N as f32;
                let puff = 1.0
                    + 0.12 * (a * 5.0 + time * 1.3).sin()
                    + 0.06 * (a * 3.0 - time * 1.8).cos();
                let rx = r * 1.16 * puff;
                let ry = r * 0.94 * puff;
                pts.push(Vec2::new(c.x + a.cos() * rx, c.y + a.sin() * ry));
            }
            draw_feathered_cloud_poly(c, &pts, core, edge, 14.0);

            // Two delicate translucent internal wind-current swirls
            let swirl_col = if dark_bg { rgba(242, 255, 252, 145) } else { rgba(240, 255, 252, 175) };
            for &(ox, oy, rad, dir) in &[(-0.42, -0.34, 0.30, 1.0f32), (0.48, 0.28, 0.26, -1.0)] {
                let mut sp = Vec::with_capacity(24);
                for k in 0..=23 {
                    let s = k as f32 / 23.0;
                    let ang = time * 1.5 * dir + s * PI * 1.35 * dir;
                    let rr = r * rad * (1.0 - 0.52 * s);
                    sp.push(Vec2::new(c.x + ox * r + ang.cos() * rr, c.y + oy * r + ang.sin() * rr * 0.72));
                }
                draw_aa_var_curve(&sp, |s| (3.2 * (s * PI).sin()).max(0.7), swirl_col, aa_px);
            }
            draw_grok_eyes(c, r, Vec2::new(0.0, 0.0), eye_dark, aa_px);
        }

        // #3: Popcorn Puff Cloud (爆米花蓬松云团) — distinct playful 7-floret popcorn cloud silhouette!
        2 => {
            let puff_base = if dark_bg { rgba(212, 232, 252, 190) } else { rgba(162, 200, 234, 198) };
            let puff_edge = if dark_bg { rgba(186, 218, 248, 138) } else { rgba(138, 184, 224, 146) };
            let core_glow = if dark_bg { rgba(250, 253, 255, 192) } else { rgba(232, 245, 255, 178) };
            let vapor = if dark_bg { rgba(188, 224, 252, 54) } else { rgba(146, 190, 228, 46) };

            draw_soft_puff(c, r * 1.44, r * 1.32, vapor, vapor, 0.14);

            // Pass 1: 7 overlapping uniform-tone popcorn florets forming one cohesive fluffy cloud silhouette
            let florets = [
                (0.0, -0.58, 0.54, 0.50, 0.0),
                (-0.56, -0.34, 0.52, 0.48, 0.9),
                (0.56, -0.32, 0.50, 0.48, 1.8),
                (-0.68, 0.18, 0.50, 0.46, 2.7),
                (0.68, 0.18, 0.50, 0.46, 3.6),
                (-0.30, 0.46, 0.50, 0.44, 4.5),
                (0.32, 0.46, 0.50, 0.44, 5.4),
            ];
            for &(ox, oy, rx, ry, ph) in &florets {
                let breathe = 1.0 + (time * 2.2 + ph).sin() * 0.045;
                let pc = Vec2::new(c.x + ox * r * breathe, c.y + oy * r * breathe);
                draw_soft_puff(pc, rx * r * breathe, ry * r * breathe, puff_base, puff_edge, 0.64);
            }
            // Pass 2: One unified soft velvety core cloud glow unifying all florets seamlessly!
            draw_soft_puff(c, r * 1.06, r * 0.96, core_glow, rgba(214, 234, 252, 24), 0.34);

            // Two tiny detached "popcorn puff" cloudlets hovering playfully nearby
            for &(ox, oy, rad, ph) in &[(-1.08, -0.56, 0.17, 0.4f32), (1.04, 0.48, 0.15, 2.2)] {
                let pc = Vec2::new(c.x + ox * r, c.y + oy * r + (time * 2.8 + ph).sin() * 3.0);
                draw_soft_puff(pc, rad * r, rad * r * 0.92, core_glow, puff_edge, 0.55);
            }
            draw_grok_eyes(c, r, Vec2::new(0.0, -0.02), eye_dark, aa_px);
        }

        // #4: Sky-Cotton Vapor (晴空棉絮气云) — Pixar Elemental Gale two-tone cerulean base -> sheer mist top!
        3 => {
            let top_mist = if dark_bg { rgba(232, 248, 255, 165) } else { rgba(176, 222, 252, 162) };
            let mid_sky = if dark_bg { rgba(154, 214, 252, 198) } else { rgba(112, 188, 240, 210) };
            let low_sky = if dark_bg { rgba(102, 182, 242, 212) } else { rgba(76, 162, 228, 222) };

            // Sheer airy vapor crown rising softly above
            for &(ox, oy, rx, ry) in &[
                (-0.34, -0.46, 0.56, 0.52),
                (0.28, -0.50, 0.54, 0.50),
                (0.0, -0.66, 0.46, 0.44),
            ] {
                let dy = (time * 2.0 + ox * 4.0).sin() * 2.6;
                draw_soft_puff(Vec2::new(c.x + ox * r, c.y + oy * r + dy), rx * r, ry * r, top_mist, rgba(164, 220, 255, 65), 0.36);
            }
            // Denser fluffy sky-blue lower cloud puffs
            for &(ox, oy, rx, ry) in &[
                (-0.56, 0.12, 0.56, 0.48),
                (0.56, 0.12, 0.56, 0.48),
                (0.0, 0.22, 0.72, 0.50),
                (0.0, -0.04, 0.78, 0.62),
            ] {
                draw_soft_puff(Vec2::new(c.x + ox * r, c.y + oy * r), rx * r, ry * r, mid_sky, low_sky, 0.62);
            }
            draw_grok_eyes(Vec2::new(c.x, c.y + r * 0.04), r, Vec2::new(0.0, 0.0), eye_white, aa_px);
        }

        // #5: Swirling Mist Vortex (烟岚旋流气雾) — translucent misty gas core + 3 curling breeze ribbons!
        4 => {
            let core = if dark_bg { rgba(206, 244, 252, 178) } else { rgba(132, 202, 222, 188) };
            let mist = if dark_bg { rgba(138, 214, 236, 98) } else { rgba(96, 178, 206, 108) };
            let rib_col = if dark_bg { rgba(226, 250, 255, 192) } else { rgba(102, 188, 214, 205) };

            draw_soft_puff(c, r * 1.42, r * 1.18, mist, rgba(140, 216, 238, 28), 0.12);
            draw_soft_puff(c, r * 1.02, r * 0.88, core, mist, 0.48);

            // 3 smooth swirling breeze ribbons orbiting & curling gracefully around the misty gas body
            for k_rib in 0..3 {
                let base_a = k_rib as f32 * (TAU / 3.0) + time * 0.9;
                let mut pts = Vec::with_capacity(34);
                for s_i in 0..=33 {
                    let s = s_i as f32 / 33.0;
                    let ang = base_a + s * PI * 1.12;
                    let rad = r * (0.86 + 0.34 * s + 0.08 * (s * PI).sin());
                    let curl = if s > 0.72 {
                        let u = (s - 0.72) / 0.28;
                        u * u * 0.42
                    } else {
                        0.0
                    };
                    let a2 = ang + curl;
                    pts.push(Vec2::new(c.x + a2.cos() * rad * 1.12, c.y + a2.sin() * rad * 0.82));
                }
                draw_aa_var_curve(&pts, |s| (r * 0.14 * (s * PI).sin().powf(0.75)).max(0.8), rib_col, aa_px);
            }
            draw_grok_eyes(c, r, Vec2::new(0.0, 0.0), eye_dark, aa_px);
        }

        // #6: Pearlescent Vapor Puffs (珍珠柔雾云团) — translucent pastel periwinkle-mist + soft inner vapor pockets!
        5 => {
            let core = if dark_bg { rgba(226, 232, 255, 198) } else { rgba(176, 188, 236, 208) };
            let edge = if dark_bg { rgba(176, 196, 248, 134) } else { rgba(138, 158, 220, 146) };
            let pocket = if dark_bg { rgba(250, 252, 255, 135) } else { rgba(236, 242, 255, 158) };

            draw_soft_puff(c, r * 1.44, r * 1.22, rgba(174, 190, 246, 56), rgba(164, 182, 242, 18), 0.15);

            // Soft pearlescent cloud contour
            const N: usize = 64;
            let mut pts = Vec::with_capacity(N);
            for i in 0..N {
                let a = i as f32 * TAU / N as f32;
                let lobe = 1.0 + 0.10 * (a * 6.0 - time * 1.0).sin() + 0.05 * (a * 3.0 + time * 1.4).cos();
                pts.push(Vec2::new(c.x + a.cos() * r * 1.14 * lobe, c.y + a.sin() * r * 0.94 * lobe));
            }
            draw_feathered_cloud_poly(c, &pts, core, edge, 12.0);

            // 5 flat translucent floating vapor pockets inside (matching Style #6 Water's calm interior rhythm!)
            for &(ox, oy, pr, ph) in &[
                (-0.46, -0.24, 0.24, 0.2f32),
                (0.48, -0.20, 0.22, 1.5),
                (-0.36, 0.30, 0.20, 2.8),
                (0.42, 0.28, 0.23, 4.1),
                (0.02, -0.44, 0.21, 5.2),
            ] {
                let pc = Vec2::new(
                    c.x + ox * r + (time * 1.4 + ph).cos() * 2.2,
                    c.y + oy * r + (time * 1.8 + ph).sin() * 2.2,
                );
                draw_soft_puff(pc, pr * r, pr * r * 0.90, pocket, pocket, 0.45);
            }
            draw_grok_eyes(c, r, Vec2::new(0.0, 0.0), eye_dark, aa_px);
        }

        // #7: Feathered Breeze Haze (晨雾羽云) — airy horizontally streaming cloud-haze with soft trailing vapor!
        6 => {
            let core = if dark_bg { rgba(220, 246, 250, 198) } else { rgba(144, 206, 224, 206) };
            let mist = if dark_bg { rgba(164, 222, 238, 120) } else { rgba(112, 184, 210, 126) };
            let tail = if dark_bg { rgba(180, 232, 244, 88) } else { rgba(126, 194, 216, 94) };

            // Soft feathered trailing vapor streaks drifting behind to the left
            for &(ox, oy, rx, ry, ph) in &[
                (-0.92, -0.18, 0.62, 0.26, 0.4f32),
                (-1.08, 0.16, 0.56, 0.22, 1.8),
                (-0.74, 0.34, 0.48, 0.22, 3.1),
            ] {
                let dy = (time * 2.4 + ph).sin() * 2.5;
                draw_soft_puff(Vec2::new(c.x + ox * r, c.y + oy * r + dy), rx * r, ry * r, tail, rgba(160, 220, 236, 16), 0.22);
            }
            // Streamlined puffy leading cloud head
            for &(ox, oy, rx, ry) in &[
                (-0.34, -0.22, 0.58, 0.46),
                (0.28, -0.28, 0.56, 0.48),
                (0.42, 0.14, 0.58, 0.46),
                (-0.24, 0.20, 0.64, 0.42),
                (0.08, -0.02, 0.78, 0.60),
            ] {
                draw_soft_puff(Vec2::new(c.x + ox * r, c.y + oy * r), rx * r, ry * r, core, mist, 0.54);
            }
            draw_grok_eyes(Vec2::new(c.x + r * 0.18, c.y), r, Vec2::new(0.42, 0.0), eye_dark, aa_px);
        }

        // #8: Translucent Core + Orbiting Cloud Puffs (青岚内核 + 伴飞云朵) — pure vapor core + 6 bobbing cotton puffs!
        _ => {
            let gas_core = if dark_bg { rgba(168, 238, 248, 166) } else { rgba(102, 198, 222, 178) };
            let gas_rim = if dark_bg { rgba(124, 218, 238, 72) } else { rgba(84, 184, 212, 82) };
            let puff_c = if dark_bg { rgba(244, 252, 255, 226) } else { rgba(196, 228, 244, 226) };
            let puff_e = if dark_bg { rgba(202, 236, 250, 152) } else { rgba(154, 206, 232, 162) };

            // Pure soft translucent gas orb core (zero hard edge!)
            draw_soft_puff(c, r * 1.18, r * 1.04, gas_core, gas_rim, 0.34);

            // 6 bobbing cotton-cloud puffs softly hugging/orbiting the translucent gas core
            for k in 0..6 {
                let a = k as f32 * (TAU / 6.0) + time * 0.45 + 0.35;
                let dist = r * (0.86 + 0.08 * (time * 2.2 + k as f32).sin());
                let pc = Vec2::new(c.x + a.cos() * dist * 1.12, c.y + a.sin() * dist * 0.88);
                let pr = r * (0.34 + 0.06 * ((k % 2) as f32));
                draw_soft_puff(pc, pr * 1.08, pr * 0.94, puff_c, puff_e, 0.62);
            }
            draw_grok_eyes(c, r, Vec2::new(0.0, 0.0), eye_dark, aa_px);
        }
    }

    // Zelda: Breath of the Wild circular stamina countdown ring floating beside the hero!
    let ring_c = Vec2::new(c.x + r * 1.54, c.y - r * 0.86);
    draw_botw_stamina_ring(ring_c, 11.5, 18.5, stamina_frac, time, dark_bg, aa_px);
}

/// Renders the 4-beat Popcorn-Pop Transformation + BotW Countdown Sequence:
///   1. STRAIN (`> <` trembling black orb)
///   2. POP!   (instantaneous popcorn puff burst!)
///   3. FLOAT  (buoyant translucent cloud/gas + 74% BotW stamina ring)
///   4. LOW    (18% BotW amber-red warning ring + thinning mist)
fn draw_popcorn_morph_sheet(time: f32, dark_bg: bool, aa_px: f32) {
    let floor_y = 535.0;
    let floor_col = if dark_bg { rgb(34, 38, 50) } else { rgb(22, 26, 34) };
    let label_col = if dark_bg { rgba(220, 228, 240, 188) } else { rgba(78, 86, 102, 198) };
    let div_col = if dark_bg { rgba(255, 255, 255, 18) } else { rgba(0, 0, 0, 14) };

    rect_fill(0.0, floor_y, VW, VH - floor_y, floor_col);

    let titles = ["1. STRAIN", "2. POP!", "3. FLOAT", "4. LOW STAMINA"];
    let col_w = VW / 4.0;
    for (i, title) in titles.iter().enumerate() {
        let cx = col_w * (i as f32 + 0.5);
        if i > 0 {
            let lx = col_w * i as f32;
            draw_aa_var_curve(&[Vec2::new(lx, 54.0), Vec2::new(lx, floor_y - 24.0)], |_| 1.0, div_col, aa_px);
        }
        draw_mono_text(Vec2::new(cx, 74.0), title, 7.2, label_col, aa_px);
    }

    // Beat 1: Straining compact black Origin orb (compressed & trembling before popping!)
    {
        let cx = col_w * 0.5;
        let r = 44.0;
        let cy = floor_y - r * 0.80;
        let mut pts = Vec::with_capacity(48);
        for k in 0..48 {
            let a = k as f32 * TAU / 48.0;
            // Slight inward squeeze & tremble
            let vib = 1.0 + (a * 7.0 + time * 40.0).sin() * 0.018;
            let mut px = cx + a.cos() * r * 1.08 * vib;
            let mut py = cy + a.sin() * r * 0.84 * vib;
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
        draw_strain_eyes(Vec2::new(cx, cy), r, WHITE, aa_px);
    }

    // Beat 2: POP! Instantaneous popcorn-style puff explosion (~1.42x burst into translucent cloud puffs!)
    {
        let cx = col_w * 1.5;
        let cy = floor_y - 120.0;
        let r = 50.0;
        let p_base = if dark_bg { rgba(212, 234, 252, 186) } else { rgba(154, 202, 236, 192) };
        let p_edge = if dark_bg { rgba(176, 220, 248, 128) } else { rgba(124, 182, 224, 134) };
        let p_glow = if dark_bg { rgba(248, 253, 255, 195) } else { rgba(226, 244, 255, 182) };
        let p_wisp = if dark_bg { rgba(212, 240, 255, 110) } else { rgba(146, 198, 232, 118) };

        // Wide sudden popcorn-pop radial vapor bloom
        draw_soft_puff(Vec2::new(cx, cy), r * 1.88, r * 1.58, p_wisp, rgba(160, 214, 246, 12), 0.12);

        // 8 outward-bursting plump popcorn-cloud florets popping open cleanly!
        for k in 0..8 {
            let a = k as f32 * (TAU / 8.0) + 0.22;
            let dist = r * (0.78 + 0.16 * (k % 2) as f32);
            let pc = Vec2::new(cx + a.cos() * dist * 1.10, cy + a.sin() * dist * 0.96);
            let pr = r * (0.50 + 0.08 * ((k + 1) % 2) as f32);
            draw_soft_puff(pc, pr, pr * 0.94, p_base, p_edge, 0.58);
        }
        // Unified luminous soft cloud center blending the florets seamlessly
        draw_soft_puff(Vec2::new(cx, cy), r * 1.16, r * 1.04, p_glow, rgba(210, 236, 252, 22), 0.34);

        // 5 tiny popped-off puff cloudlets flying radially outward
        for &(a, dist, pr) in &[
            (-2.55f32, 1.58, 0.24),
            (-1.42, 1.52, 0.20),
            (-0.42, 1.62, 0.22),
            (0.62, 1.48, 0.18),
            (2.25, 1.50, 0.21),
        ] {
            let pc = Vec2::new(cx + a.cos() * r * dist, cy + a.sin() * r * dist);
            draw_soft_puff(pc, r * pr, r * pr * 0.92, p_glow, p_edge, 0.52);
        }
        draw_grok_eyes(Vec2::new(cx, cy), r * 1.05, Vec2::new(0.0, -0.05), rgb(24, 34, 46), aa_px);
        // Fresh 100% BotW stamina ring popping in!
        draw_botw_stamina_ring(Vec2::new(cx + r * 1.62, cy - r * 0.96), 11.5, 18.5, 0.98, time, dark_bg, aa_px);
    }

    // Beat 3: Steady Buoyant Cloud/Gas Float with 72% healthy green BotW stamina ring
    {
        let cx = col_w * 2.5;
        let cy = floor_y - 168.0;
        draw_wind_style(0, Vec2::new(cx, cy), 46.0, time, dark_bg, 0.72, aa_px);
    }

    // Beat 4: Low Stamina Warning (~18% pulsing amber-red BotW stamina ring + thinning mist)
    {
        let cx = col_w * 3.5;
        let cy = floor_y - 140.0;
        draw_wind_style(1, Vec2::new(cx, cy), 43.0, time, dark_bg, 0.18, aa_px);
    }
}

fn main() {
    let capture = std::env::var("WIND_CAPTURE").ok();
    let mode = std::env::var("WIND_MODE").unwrap_or_else(|_| "steady".to_string());
    let mut dark_bg = std::env::var("WIND_DARK_BG").is_ok_and(|v| v == "1");
    let mut show_morph = mode == "pop";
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
        ffi::InitWindow(1280, 720, c"Elements Wind / Gas 8-Style Gallery".as_ptr());
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 24576));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetTargetFPS(60);
        batch
    };

    let mut frames_left = capture.as_ref().map(|_| 4usize);
    let mut time: f32 = 1.6;

    let names = [
        "1 CUMULUS MIST",
        "2 MINT ZEPHYR",
        "3 POPCORN PUFF",
        "4 SKY COTTON",
        "5 MIST VORTEX",
        "6 PEARL VAPOR",
        "7 BREEZE HAZE",
        "8 CLOUD ORBIT",
    ];
    let sample_stamina = [0.84f32, 0.72, 0.64, 0.78, 0.56, 0.68, 0.18, 0.88];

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
        let label_col = if dark_bg { rgba(214, 224, 238, 186) } else { rgba(74, 84, 102, 196) };

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(bg_col);
            ffi::BeginMode2D(cam);

            if show_morph {
                draw_popcorn_morph_sheet(time, dark_bg, aa_px);
            } else if let Some(idx) = spotlight {
                draw_mono_text(Vec2::new(VW * 0.5, 68.0), names[idx], 9.0, label_col, aa_px);
                let live_frac = 1.0 - ((time * 0.14) % 1.0);
                draw_wind_style(idx, Vec2::new(VW * 0.5, VH * 0.52), 86.0, time, dark_bg, live_frac, aa_px);
            } else {
                // Clean 2x4 gallery grid
                let cw = VW / 4.0;
                let ch = VH / 2.0;
                for c_i in 1..4 {
                    let x = cw * c_i as f32;
                    draw_aa_var_curve(&[Vec2::new(x, 22.0), Vec2::new(x, VH - 22.0)], |_| 1.0, card_line, aa_px);
                }
                draw_aa_var_curve(&[Vec2::new(24.0, ch), Vec2::new(VW - 24.0, ch)], |_| 1.0, card_line, aa_px);

                for idx in 0..8 {
                    let col = idx % 4;
                    let row = idx / 4;
                    let cx = cw * (col as f32 + 0.5);
                    let cy = ch * (row as f32 + 0.5);
                    draw_mono_text(Vec2::new(cx, row as f32 * ch + 38.0), names[idx], 6.4, label_col, aa_px);
                    let frac = if capture.is_some() {
                        sample_stamina[idx]
                    } else {
                        1.0 - ((time * 0.12 + idx as f32 * 0.13) % 1.0)
                    };
                    draw_wind_style(idx, Vec2::new(cx - 14.0, cy + 16.0), 52.0, time, dark_bg, frac, aa_px);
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
