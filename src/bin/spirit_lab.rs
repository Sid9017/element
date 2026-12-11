//! Elemental Fairy / Spirit Concept Preview (`spirit_lab`).
//!
//! Zelda-inspired glowing white elemental spirits mirroring our Origin black-orb protagonist:
//! - Pure luminous white floating orb + soft elemental aura glow + expressive BLACK 2.5D Grok eyes
//! - Two fluttering wings with 4 distinct elemental materials & colors:
//!     1. Fire Fairy  (焰羽翼: smooth yellow-to-red flickering flame wings)
//!     2. Water Fairy (清泉水滴翼: Style #6 translucent sea-glass aqua wings with flat bubbles)
//!     3. Earth Fairy (晶石切面翼: faceted terracotta/ochre/moss geometric mineral crystal wings)
//!     4. Wind Fairy  (流风卷羽翼: gossamer translucent mint-cyan swirling breeze ribbon wings)
//! - Plus each spirit's matching Mini Element collectible (collect 10 -> learn elemental skill)
//!   and a wordless Origin-meets-Fairy encounter preview.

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
use raylib_sys::{self as ffi, Color, ConfigFlags as F};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ffi::CString;
use vector_aa::{draw_aa_circle, draw_aa_polygon, draw_aa_var_curve, rect_fill, BLACK, WHITE};

const VW: f32 = 1280.0;
const VH: f32 = 720.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Elem {
    Fire,
    Water,
    Earth,
    Wind,
}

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

fn sample_closed_smooth(ctrl: &[(f32, f32)], sub: usize) -> Vec<(f32, f32)> {
    let n = ctrl.len();
    let mut out = Vec::with_capacity(n * sub);
    for i in 0..n {
        let p0 = ctrl[(i + n - 1) % n];
        let p1 = ctrl[i];
        let p2 = ctrl[(i + 1) % n];
        let p3 = ctrl[(i + 2) % n];
        for s in 0..sub {
            let t = s as f32 / sub as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            // Smooth Catmull-Rom spline keeps sharp flame tips crisp while rounding curves!
            let x = 0.5
                * ((2.0 * p1.0)
                    + (-p0.0 + p2.0) * t
                    + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                    + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
            let y = 0.5
                * ((2.0 * p1.1)
                    + (-p0.1 + p2.1) * t
                    + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                    + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
            out.push((x, y));
        }
    }
    out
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

/// Silky-smooth continuous GPU vertex-interpolated radial Zelda glow (ZERO onion-ring banding!)
fn draw_soft_glow(c: Vec2, r_inner: f32, r_outer: f32, col: Color, max_alpha: f32, _aa_px: f32) {
    const SEGS: usize = 64;
    const RINGS: usize = 10;
    let mut radii = [0.0f32; RINGS + 1];
    let mut alphas = [0u8; RINGS + 1];
    for k in 0..=RINGS {
        let t = k as f32 / RINGS as f32;
        radii[k] = r_inner + (r_outer - r_inner) * t;
        let a = (1.0 - t).powf(2.2) * max_alpha;
        alphas[k] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        let c_col = Color { a: alphas[0], ..col };
        // Inner solid core fan
        for i in 0..SEGS {
            let a0 = i as f32 * TAU / SEGS as f32;
            let a1 = (i + 1) as f32 * TAU / SEGS as f32;
            let p0 = Vec2::new(c.x + a0.cos() * radii[0], c.y + a0.sin() * radii[0]);
            let p1 = Vec2::new(c.x + a1.cos() * radii[0], c.y + a1.sin() * radii[0]);
            emit_tri(c, c_col, p0, c_col, p1, c_col);
        }
        // Smooth radial alpha falloff rings
        for k in 0..RINGS {
            let ca = Color { a: alphas[k], ..col };
            let cb = Color { a: alphas[k + 1], ..col };
            let ra = radii[k];
            let rb = radii[k + 1];
            for i in 0..SEGS {
                let a0 = i as f32 * TAU / SEGS as f32;
                let a1 = (i + 1) as f32 * TAU / SEGS as f32;
                let (c0, s0) = (a0.cos(), a0.sin());
                let (c1, s1) = (a1.cos(), a1.sin());
                let pa0 = Vec2::new(c.x + c0 * ra, c.y + s0 * ra);
                let pa1 = Vec2::new(c.x + c1 * ra, c.y + s1 * ra);
                let pb0 = Vec2::new(c.x + c0 * rb, c.y + s0 * rb);
                let pb1 = Vec2::new(c.x + c1 * rb, c.y + s1 * rb);
                emit_tri(pa0, ca, pb0, cb, pb1, cb);
                emit_tri(pa0, ca, pb1, cb, pa1, ca);
            }
        }
        ffi::rlEnd();
    }
}

/// Draws a smooth GPU vertex-colored gradient wing polygon from root -> tip!
fn draw_gradient_wing(
    root: Vec2,
    pts: &[Vec2],
    col_root: Color,
    col_mid: Color,
    col_tip: Color,
    max_dist: f32,
    aa_px: f32,
) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let mut cols = Vec::with_capacity(n);
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    for &p in pts {
        cx += p.x;
        cy += p.y;
        let d = (p.sub(root).len() / max_dist.max(1.0)).clamp(0.0, 1.0);
        let c = if d < 0.5 {
            lerp_c(col_root, col_mid, smoothstep(d * 2.0))
        } else {
            lerp_c(col_mid, col_tip, smoothstep((d - 0.5) * 2.0))
        };
        cols.push(c);
    }
    let cent = Vec2::new(cx / n as f32, cy / n as f32);
    let cd = (cent.sub(root).len() / max_dist.max(1.0)).clamp(0.0, 1.0);
    let c_col = if cd < 0.5 {
        lerp_c(col_root, col_mid, smoothstep(cd * 2.0))
    } else {
        lerp_c(col_mid, col_tip, smoothstep((cd - 0.5) * 2.0))
    };

    // Outward AA fringe
    let mut area = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area += a.x * b.y - b.x * a.y;
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut aa_pts = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let t = next.sub(prev);
        let l = t.len().max(1e-5);
        let nm = Vec2::new(t.y / l * sign, -t.x / l * sign);
        aa_pts.push(pts[i].add(nm.scale(aa_px * 1.05)));
    }

    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(cent, c_col, pts[i], cols[i], pts[j], cols[j]);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let zi = Color { a: 0, ..cols[i] };
            let zj = Color { a: 0, ..cols[j] };
            emit_tri(pts[i], cols[i], aa_pts[i], zi, aa_pts[j], zj);
            emit_tri(pts[i], cols[i], aa_pts[j], zj, pts[j], cols[j]);
        }
        ffi::rlEnd();
    }
}

/// Mirror-inverted 2.5D Grok eyes: crisp solid BLACK eyes on the luminous WHITE fairy orb!
fn draw_fairy_black_eyes(center: Vec2, r: f32, look: Vec2, aa_px: f32) {
    let ew = r * 0.165;
    let eh = r * 0.275;
    for sgn in [-1.0f32, 1.0] {
        let ec = Vec2::new(
            center.x + sgn * r * 0.265 + look.x * r * 0.16,
            center.y - r * 0.03 + look.y * r * 0.10,
        );
        let mut pts = Vec::with_capacity(28);
        for k in 0..28 {
            let a = k as f32 * TAU / 28.0;
            let ca = a.cos();
            let sa = a.sin();
            let sx = ca.signum() * ca.abs().powf(0.75);
            let sy = sa.signum() * sa.abs().powf(0.75);
            pts.push(Vec2::new(ec.x + sx * ew, ec.y + sy * eh));
        }
        draw_aa_polygon(ec, &pts, rgb(18, 18, 24), aa_px);
    }
}

/// Draws the two element-specific fluttering wings behind the luminous white fairy body!
fn draw_fairy_wings(elem: Elem, center: Vec2, r: f32, time: f32, aa_px: f32) {
    let flap = (time * 8.5).sin() * 0.18;
    for side in [-1.0f32, 1.0] {
        let root = Vec2::new(center.x + side * r * 0.72, center.y - r * 0.10);
        let rot = side * (-0.32 + flap);
        let xform = |lx: f32, ly: f32| -> Vec2 {
            // Mirror horizontally by `side`, then rotate by wing flap angle
            let v = Vec2::new(lx * side, ly).rot(rot);
            root.add(v.scale(r))
        };

        match elem {
            // 1. Fire Wings: silky organic curved flame-lick wings (yellow core -> fiery orange -> vivid red tips!)
            Elem::Fire => {
                let flick = (time * 10.0 + side).sin() * 0.06;
                let ctrl = [
                    (0.00, 0.14),
                    (0.28, -0.22),
                    (0.68, -0.62),
                    (1.12, -0.88 + flick),
                    (1.42, -0.94 - flick), // graceful curving upper flame tip
                    (1.20, -0.54),
                    (1.14, -0.32),
                    (1.48, -0.22 + flick), // lively outer flame tongue
                    (1.26, 0.06),
                    (0.92, 0.30),
                    (0.52, 0.42),
                    (0.16, 0.36),
                ];
                let pts: Vec<Vec2> = sample_closed_smooth(&ctrl, 3)
                    .into_iter()
                    .map(|(x, y)| xform(x, y))
                    .collect();
                draw_gradient_wing(
                    root,
                    &pts,
                    rgba(255, 224, 68, 242),
                    rgba(255, 118, 20, 238),
                    rgba(232, 24, 20, 228),
                    r * 1.55,
                    aa_px,
                );
            }

            // 2. Water Wings: silky rounded Style #6 translucent sea-glass liquid droplet wings + flat bubbles!
            Elem::Water => {
                let mut pts = Vec::with_capacity(32);
                for k in 0..32 {
                    let a = k as f32 * TAU / 32.0;
                    // Smooth organic teardrop/fin-wing curve (zero polygons/angles!)
                    let ca = a.cos();
                    let sa = a.sin();
                    let lx = 0.72 + ca * 0.72;
                    let pinch = 0.55 + 0.45 * ((ca + 1.0) * 0.5).powf(0.6);
                    let ly = -0.18 + sa * 0.56 * pinch - lx * 0.24;
                    pts.push(xform(lx, ly));
                }
                draw_gradient_wing(
                    root,
                    &pts,
                    rgba(116, 226, 246, 178),
                    rgba(58, 194, 234, 202),
                    rgba(24, 150, 214, 218),
                    r * 1.48,
                    aa_px,
                );
                // 3 tiny flat pale-aqua bubbles suspended inside the translucent water wing (zero highlights!)
                for &(bx, by, br) in &[(0.58, -0.26, 0.12), (1.02, -0.36, 0.095), (0.82, 0.02, 0.08)] {
                    draw_aa_circle(xform(bx, by), r * br, rgba(196, 248, 255, 150), aa_px);
                }
            }

            // 3. Earth Wings: faceted mineral crystal / warm terracotta-amber & jade-stone shards!
            Elem::Earth => {
                // Main angular crystal wing slab
                let main_pts = [
                    xform(0.0, 0.08),
                    xform(0.42, -0.52),
                    xform(1.16, -0.82),
                    xform(1.44, -0.22),
                    xform(1.06, 0.34),
                    xform(0.36, 0.40),
                ];
                draw_gradient_wing(
                    root,
                    &main_pts,
                    rgba(232, 176, 98, 240),
                    rgba(186, 118, 62, 242),
                    rgba(130, 78, 46, 242),
                    r * 1.48,
                    aa_px,
                );
                // Upper lighter sandstone facet plane (flat geometric mineral cut!)
                let facet_top = [
                    xform(0.04, 0.04),
                    xform(0.42, -0.52),
                    xform(1.16, -0.82),
                    xform(0.76, -0.14),
                ];
                let fc = xform(0.58, -0.36);
                draw_aa_polygon(fc, &facet_top, rgba(246, 206, 134, 155), aa_px);
                // Small floating moss-jade mineral shard accent beneath the wing tip
                let shard = [
                    xform(0.92, 0.42),
                    xform(1.24, 0.24),
                    xform(1.36, 0.52),
                    xform(1.04, 0.62),
                ];
                draw_aa_polygon(xform(1.14, 0.45), &shard, rgba(124, 184, 132, 220), aa_px);
            }

            // 4. Wind Wings: gossamer translucent mint-cyan swirling breeze ribbon wings!
            Elem::Wind => {
                // Soft airy curved translucent veil behind the ribbons
                let veil_ctrl = [
                    (0.0, 0.14),
                    (0.38, -0.44),
                    (1.04, -0.78),
                    (1.48, -0.46),
                    (1.20, 0.10),
                    (0.62, 0.36),
                ];
                let veil: Vec<Vec2> = sample_closed_smooth(&veil_ctrl, 6)
                    .into_iter()
                    .map(|(lx, ly)| xform(lx, ly))
                    .collect();
                draw_gradient_wing(
                    root,
                    &veil,
                    rgba(218, 252, 246, 125),
                    rgba(136, 236, 224, 115),
                    rgba(92, 214, 216, 85),
                    r * 1.50,
                    aa_px,
                );
                // Primary upper swirling wind ribbon curling smoothly at tip
                let mut rib1 = Vec::with_capacity(44);
                for k in 0..=43 {
                    let s = k as f32 / 43.0;
                    let (lx, ly) = if s < 0.58 {
                        let u = s / 0.58;
                        (0.05 + 1.24 * u, 0.04 - 0.68 * u.powf(0.85) - (u * PI).sin() * 0.14)
                    } else {
                        let u = (s - 0.58) / 0.42;
                        let a = FRAC_PI_2 - u * PI * 1.55;
                        (1.29 + a.cos() * 0.24, -0.88 + a.sin() * 0.24)
                    };
                    rib1.push(xform(lx, ly));
                }
                draw_aa_var_curve(
                    &rib1,
                    |s| (r * 0.17 * (s * PI).sin().powf(0.75) * (1.2 - 0.5 * s)).max(1.0),
                    rgba(118, 232, 222, 218),
                    aa_px,
                );
                // Secondary lower breeze ribbon sweeping & curling smoothly beneath
                let mut rib2 = Vec::with_capacity(38);
                for k in 0..=37 {
                    let s = k as f32 / 37.0;
                    let (lx, ly) = if s < 0.58 {
                        let u = s / 0.58;
                        (0.08 + 0.96 * u, 0.22 - 0.18 * u + (u * PI).sin() * 0.10)
                    } else {
                        let u = (s - 0.58) / 0.42;
                        let a = -FRAC_PI_2 + u * PI * 1.40;
                        (1.04 + a.cos() * 0.20, 0.24 + a.sin() * 0.20)
                    };
                    rib2.push(xform(lx, ly));
                }
                draw_aa_var_curve(
                    &rib2,
                    |s| (r * 0.13 * (s * PI).sin().powf(0.8)).max(0.85),
                    rgba(154, 242, 234, 195),
                    aa_px,
                );
            }
        }
    }
}

/// Renders one complete Zelda-inspired Elemental Fairy (luminous white orb + black Grok eyes + 2 wings).
fn draw_elemental_fairy(
    elem: Elem,
    center: Vec2,
    r: f32,
    time: f32,
    look: Vec2,
    dark_bg: bool,
    aa_px: f32,
) {
    let bob = Vec2::new(center.x, center.y + (time * 2.8).sin() * r * 0.10);
    let (aura_col, body_tint) = match elem {
        Elem::Fire => (rgb(255, 168, 72), rgb(255, 252, 244)),
        Elem::Water => (rgb(78, 210, 242), rgb(247, 253, 255)),
        Elem::Earth => (rgb(218, 168, 96), rgb(254, 250, 242)),
        Elem::Wind => (rgb(122, 236, 224), rgb(248, 255, 253)),
    };

    // Soft Zelda-style luminous elemental halo (keeps white glowing body crisp on BOTH light & dark backdrops!)
    let aura_alpha = if dark_bg { 0.44 } else { 0.34 };
    draw_soft_glow(bob, r * 0.85, r * 2.15, aura_col, aura_alpha, aa_px);
    if !dark_bg {
        // Whisper-soft shadow-tinted cushion right behind the white body on pure white bg so the white orb reads cleanly!
        draw_soft_glow(bob, r * 0.90, r * 1.38, aura_col, 0.26, aa_px);
    }

    // Two fluttering elemental wings behind the white orb
    draw_fairy_wings(elem, bob, r, time, aa_px);

    // Pure luminous white plump orb body (matching Origin hero's soft organic plumpness!)
    let mut pts = Vec::with_capacity(40);
    for i in 0..40 {
        let a = i as f32 * TAU / 40.0;
        let rx = r * 1.05;
        let ry = r * 0.96;
        pts.push(Vec2::new(bob.x + a.cos() * rx, bob.y + a.sin() * ry));
    }
    draw_aa_polygon(bob, &pts, body_tint, aa_px);

    // Expressive BLACK 2.5D Grok eyes (mirror twin of the black Origin hero's white eyes!)
    draw_fairy_black_eyes(bob, r, look, aa_px);
}

/// Draws the tiny collectible "Mini Element" (10 to collect per fairy to unlock the skill!).
fn draw_mini_element(elem: Elem, center: Vec2, r: f32, time: f32, aa_px: f32) {
    let p = Vec2::new(center.x, center.y + (time * 3.6 + center.x * 0.03).sin() * r * 0.22);
    match elem {
        Elem::Fire => {
            draw_soft_glow(p, r * 0.5, r * 1.9, rgb(255, 138, 36), 0.30, aa_px);
            let pts = [
                Vec2::new(p.x, p.y - r * 1.28),
                Vec2::new(p.x + r * 0.55, p.y - r * 0.35),
                Vec2::new(p.x + r * 0.88, p.y + r * 0.25),
                Vec2::new(p.x + r * 0.58, p.y + r * 0.88),
                Vec2::new(p.x, p.y + r * 1.02),
                Vec2::new(p.x - r * 0.62, p.y + r * 0.85),
                Vec2::new(p.x - r * 0.88, p.y + r * 0.20),
                Vec2::new(p.x - r * 0.46, p.y - r * 0.45),
            ];
            draw_aa_polygon(p, &pts, rgb(248, 52, 20), aa_px);
            draw_aa_circle(Vec2::new(p.x, p.y + r * 0.22), r * 0.48, rgb(255, 206, 38), aa_px);
        }
        Elem::Water => {
            draw_soft_glow(p, r * 0.5, r * 1.8, rgb(76, 208, 240), 0.26, aa_px);
            let mut pts = Vec::with_capacity(24);
            pts.push(Vec2::new(p.x, p.y - r * 1.24));
            for i in 1..23 {
                let t = i as f32 / 23.0;
                let a = -FRAC_PI_2 + t * TAU;
                let rx = r * 0.86 * (0.42 + 0.58 * ((a.sin() + 1.0) * 0.5).powf(0.55));
                let ry = r * 0.96;
                pts.push(Vec2::new(p.x + a.cos() * rx, p.y + r * 0.16 + a.sin() * ry));
            }
            draw_aa_polygon(Vec2::new(p.x, p.y + r * 0.22), &pts, rgba(46, 188, 228, 224), aa_px);
            draw_aa_circle(Vec2::new(p.x - r * 0.22, p.y + r * 0.28), r * 0.24, rgba(182, 244, 255, 165), aa_px);
        }
        Elem::Earth => {
            draw_soft_glow(p, r * 0.5, r * 1.7, rgb(216, 158, 86), 0.24, aa_px);
            let pts = [
                Vec2::new(p.x - r * 0.12, p.y - r * 1.12),
                Vec2::new(p.x + r * 0.82, p.y - r * 0.44),
                Vec2::new(p.x + r * 0.94, p.y + r * 0.42),
                Vec2::new(p.x + r * 0.18, p.y + r * 1.05),
                Vec2::new(p.x - r * 0.78, p.y + r * 0.62),
                Vec2::new(p.x - r * 0.88, p.y - r * 0.34),
            ];
            draw_aa_polygon(p, &pts, rgb(184, 118, 64), aa_px);
            let facet = [
                Vec2::new(p.x - r * 0.12, p.y - r * 1.12),
                Vec2::new(p.x + r * 0.82, p.y - r * 0.44),
                Vec2::new(p.x + r * 0.10, p.y + r * 0.08),
                Vec2::new(p.x - r * 0.88, p.y - r * 0.34),
            ];
            draw_aa_polygon(Vec2::new(p.x, p.y - r * 0.42), &facet, rgba(240, 194, 122, 165), aa_px);
        }
        Elem::Wind => {
            draw_soft_glow(p, r * 0.5, r * 1.8, rgb(124, 236, 224), 0.26, aa_px);
            let mut pts = Vec::with_capacity(28);
            for k in 0..=27 {
                let s = k as f32 / 27.0;
                let ang = -PI * 0.8 + s * TAU * 1.15;
                let rad = r * (1.15 - 0.85 * s);
                pts.push(Vec2::new(p.x + ang.cos() * rad, p.y + ang.sin() * rad * 0.85));
            }
            draw_aa_var_curve(
                &pts,
                |s| (r * 0.44 * (s * PI).sin().powf(0.75) * (1.15 - 0.45 * s)).max(1.0),
                rgba(116, 232, 222, 232),
                aa_px,
            );
        }
    }
}

/// Draws our Origin Black Orb protagonist for scale & visual chemistry comparison.
fn draw_origin_hero(center: Vec2, floor_y: f32, r: f32, look: Vec2, dark_bg: bool, aa_px: f32) {
    let mut pts = Vec::with_capacity(48);
    for i in 0..48 {
        let a = i as f32 * TAU / 48.0;
        let mut px = center.x + a.cos() * r * 1.09;
        let mut py = center.y + a.sin() * r * 0.94;
        if py > floor_y {
            let over = py - floor_y;
            px += a.cos() * over * 0.25;
            py = floor_y;
        }
        pts.push(Vec2::new(px, py));
    }
    if dark_bg {
        // Subtle soft dark-mode rim so black orb reads cleanly against twilight
        let exp: Vec<Vec2> = pts.iter().map(|p| center.lerp(*p, 1.03)).collect();
        draw_aa_polygon(center, &exp, rgba(255, 255, 255, 58), aa_px);
    }
    draw_aa_polygon(center, &pts, BLACK, aa_px);
    let ew = r * 0.175;
    let eh = r * 0.285;
    for sgn in [-1.0f32, 1.0] {
        let ec = Vec2::new(
            center.x + sgn * r * 0.255 + look.x * r * 0.22,
            center.y - r * 0.08 + look.y * r * 0.14,
        );
        let mut epts = Vec::with_capacity(28);
        for k in 0..28 {
            let a = k as f32 * TAU / 28.0;
            let ca = a.cos();
            let sa = a.sin();
            epts.push(Vec2::new(
                ec.x + ca.signum() * ca.abs().powf(0.74) * ew,
                ec.y + sa.signum() * sa.abs().powf(0.74) * eh,
            ));
        }
        draw_aa_polygon(ec, &epts, WHITE, aa_px);
    }
}

/// Wordless 10-slot visual quest bubble emitted by the Fairy (shows Mini Element + 10 collectible pips!).
fn draw_wordless_quest_bubble(c: Vec2, elem: Elem, collected: usize, time: f32, dark_bg: bool, aa_px: f32) {
    // Soft translucent circular cloud bubble
    let bubble_col = if dark_bg {
        rgba(255, 255, 255, 26)
    } else {
        rgba(64, 72, 88, 22)
    };
    let mut bpts = Vec::with_capacity(48);
    for k in 0..48 {
        let a = k as f32 * TAU / 48.0;
        bpts.push(Vec2::new(c.x + a.cos() * 58.0, c.y + a.sin() * 58.0));
    }
    draw_aa_polygon(c, &bpts, bubble_col, aa_px);
    // Two tiny trailing thought-bubble dots toward the fairy
    draw_aa_circle(Vec2::new(c.x - 46.0, c.y + 44.0), 6.5, bubble_col, aa_px);
    draw_aa_circle(Vec2::new(c.x - 58.0, c.y + 56.0), 3.8, bubble_col, aa_px);

    // Center: the target Mini Element icon
    draw_mini_element(elem, Vec2::new(c.x, c.y - 2.0), 14.5, time, aa_px);

    // Ring of 10 collectible pip slots around the Mini Element (zero text, pure visual count!)
    let active_col = match elem {
        Elem::Fire => rgb(255, 112, 28),
        Elem::Water => rgb(54, 198, 232),
        Elem::Earth => rgb(208, 146, 78),
        Elem::Wind => rgb(118, 232, 222),
    };
    let empty_col = if dark_bg {
        rgba(255, 255, 255, 62)
    } else {
        rgba(86, 94, 110, 68)
    };
    for i in 0..10 {
        let a = -FRAC_PI_2 + (i as f32 / 10.0) * TAU;
        let pc = Vec2::new(c.x + a.cos() * 41.0, c.y + a.sin() * 41.0);
        if i < collected {
            draw_aa_circle(pc, 4.8, active_col, aa_px);
        } else {
            draw_aa_circle(pc, 3.6, empty_col, aa_px);
        }
    }
}

fn main() {
    let capture = std::env::var("SPIRIT_CAPTURE").ok();
    let mode = std::env::var("SPIRIT_MODE").unwrap_or_else(|_| "lineup".to_string());
    let dark_bg = std::env::var("SPIRIT_DARK_BG").is_ok_and(|v| v == "1");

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
        ffi::InitWindow(1280, 720, c"Elements Spirit Preview".as_ptr());
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 16384));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetTargetFPS(60);
        batch
    };

    let mut time = 1.15f32;
    let mut frames_left = capture.as_ref().map(|_| 3usize);

    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() { 0.0 } else { unsafe { ffi::GetFrameTime() }.min(0.05) };
        time += dt;

        let (sw, sh) = unsafe {
            if cfg!(target_os = "macos") {
                (ffi::GetRenderWidth().max(1) as f32, ffi::GetRenderHeight().max(1) as f32)
            } else {
                (ffi::GetScreenWidth().max(1) as f32, ffi::GetScreenHeight().max(1) as f32)
            }
        };
        let scale = (sw / VW).min(sh / VH);
        let cam = ffi::Camera2D {
            offset: ffi::Vector2 { x: (sw - VW * scale) * 0.5, y: (sh - VH * scale) * 0.5 },
            target: ffi::Vector2 { x: 0.0, y: 0.0 },
            rotation: 0.0,
            zoom: scale,
        };
        let aa_px = 1.15 / scale.max(0.5);

        let bg_col = if dark_bg { rgb(18, 20, 30) } else { rgb(246, 248, 252) };
        let floor_col = if dark_bg { rgb(34, 36, 48) } else { rgb(24, 26, 32) };
        let label_col = if dark_bg { rgba(220, 226, 238, 175) } else { rgba(86, 92, 108, 185) };

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(bg_col);
            ffi::BeginMode2D(cam);

            if mode == "encounter" {
                // Scene preview: Origin hero meets the first Fairy (Water Fairy) with wordless 10-element quest bubble!
                let floor_y = 560.0;
                rect_fill(0.0, floor_y, VW, VH - floor_y, floor_col);

                // Origin black orb gazing up curiously at the floating white glowing Fairy
                draw_origin_hero(Vec2::new(430.0, floor_y - 46.0), floor_y, 50.0, Vec2::new(0.75, -0.55), dark_bg, aa_px);

                // Floating Water Fairy gazing warmly down at Origin
                let fairy_pos = Vec2::new(640.0, 370.0);
                draw_elemental_fairy(Elem::Water, fairy_pos, 34.0, time, Vec2::new(-0.70, 0.45), dark_bg, aa_px);

                // Wordless 10-slot collectible quest bubble (e.g., 3/10 collected preview!)
                draw_wordless_quest_bubble(Vec2::new(755.0, 232.0), Elem::Water, 3, time, dark_bg, aa_px);

                // A few sparkling Mini Water Elements hovering ahead in the level waiting to be collected!
                draw_mini_element(Elem::Water, Vec2::new(930.0, 445.0), 13.0, time + 0.4, aa_px);
                draw_mini_element(Elem::Water, Vec2::new(1025.0, 385.0), 12.0, time + 1.1, aa_px);
                draw_mini_element(Elem::Water, Vec2::new(1115.0, 430.0), 13.0, time + 1.9, aa_px);
            } else {
                // 4-Column Lineup: Fire / Water / Earth / Wind Fairies + their Mini Element + Origin scale ref!
                let floor_y = 595.0;
                rect_fill(0.0, floor_y, VW, VH - floor_y, floor_col);

                let items = [
                    (Elem::Fire, "FIRE"),
                    (Elem::Water, "WATER"),
                    (Elem::Earth, "EARTH"),
                    (Elem::Wind, "WIND"),
                ];
                let col_w = VW / 4.0;
                for (i, (elem, name)) in items.into_iter().enumerate() {
                    let cx = col_w * (i as f32 + 0.5);
                    if i > 0 {
                        let lx = col_w * i as f32;
                        draw_aa_var_curve(
                            &[Vec2::new(lx, 40.0), Vec2::new(lx, floor_y - 20.0)],
                            |_| 1.0,
                            if dark_bg { rgba(255, 255, 255, 18) } else { rgba(0, 0, 0, 14) },
                            aa_px,
                        );
                    }
                    // Top label
                    draw_mono_text(Vec2::new(cx, 66.0), name, 7.5, label_col, aa_px);

                    // Large hero-scale Elemental Fairy preview
                    draw_elemental_fairy(elem, Vec2::new(cx, 285.0), 46.0, time + i as f32 * 0.7, Vec2::new(0.0, 0.08), dark_bg, aa_px);

                    // Mini Element collectible preview floating below the Fairy
                    draw_mini_element(elem, Vec2::new(cx, 480.0), 16.0, time + i as f32 * 0.9, aa_px);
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
