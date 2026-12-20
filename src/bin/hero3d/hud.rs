//! Dynamic dry-brush ink HUD: starts short with only Origin Black, smoothly extends
//! its brush stroke and blooms each newly unlocked element icon (no red tassel, zero text).
use super::{
    garden::rgb,
    sim::{Form, Hero, FORMS},
};
use raylib_sys::{self as rl, Color, Vector2 as P};
use std::f32::consts::TAU;

fn circle(center: P, radius: f32, c: Color) {
    unsafe {
        rl::DrawCircleV(center, radius, c);
    }
}
fn line(a: P, b: P, r: f32, c: Color) {
    unsafe {
        rl::DrawLineEx(a, b, r, c);
    }
}
fn tri(a: P, b: P, c: P, color: Color) {
    let (b, c) = if (b - a).cross(c - a) > 0. { (c, b) } else { (b, c) };
    unsafe {
        rl::DrawTriangle(a, b, c, color);
    }
}
fn diamond(p: P, r: f32, c: Color) {
    let x = P::new(r, 0.);
    let y = P::new(0., r);
    tri(p - x, p - y, p + x, c);
    tri(p - x, p + y, p + x, c);
}
fn glyph(p: P, size: f32, form: Form, c: Color) {
    if size < 0.5 {
        return;
    }
    let at = |x, y| p + P::new(x, y) * size;
    let ink = rgb(0x172433);
    match form {
        Form::Ink => {
            circle(at(0.1, -0.05), size * 0.79, c);
            tri(at(-0.95, 0.82), at(-0.68, -0.11), at(0.2, 0.72), c);
            circle(at(-1.01, 1.), size * 0.105, c);
            for x in [-0.10, 0.37] {
                line(at(x, -0.22), at(x, -0.01), 0.187 * size, ink);
                for y in [-0.22, -0.01] {
                    circle(at(x, y), 0.094 * size, ink);
                }
            }
        }
        Form::Water => {
            circle(at(0., 0.22), size * 0.71, c);
            tri(at(0., -1.08), at(-0.63, -0.1), at(0.63, -0.1), c);
            circle(at(0.10, 0.37), size * 0.38, ink);
            circle(at(0., 0.19), size * 0.425, c);
        }
        Form::Wind => {
            for (x, y, s) in [(0.24, -0.46, 1.), (-0.16, 0.49, -1.)] {
                let curve = |u: f32| {
                    let (sin, cos) = (u * TAU * 0.91).sin_cos();
                    let r = 0.46 - 0.29 * u;
                    at((x + r * sin) * s, y + s * r * cos)
                };
                line(at(-s * 0.94, y + s * 0.46), curve(0.), size * 0.168, c);
                for i in 0..26 {
                    let u = i as f32 / 26.;
                    line(curve(u), curve(u + 1. / 26.), size * (0.216 - 0.145 * u), c);
                }
            }
        }
        Form::Fire => {
            circle(at(0., 0.18), size * 0.78, c);
            tri(at(-0.08, -1.18), at(-0.61, -0.15), at(0.53, 0.03), c);
            tri(at(0.67, -0.62), at(-0.11, 0.08), at(0.77, 0.22), c);
            tri(at(-0.79, -0.48), at(-0.76, 0.32), at(-0.20, 0.05), c);
            circle(at(0., 0.57), size * 0.34, ink);
            tri(at(-0.1, -0.14), at(-0.32, 0.53), at(0.32, 0.58), ink);
        }
        Form::Earth => {
            tri(at(-1.09, 0.69), at(-0.15, -0.92), at(0.76, 0.69), c);
            tri(at(-0.26, 0.69), at(0.56, -0.49), at(1.12, 0.69), c);
            tri(at(-0.41, 0.70), at(0.10, -0.14), at(0.03, 0.70), ink);
            line(at(-0.88, 0.89), at(0.85, 0.89), 0.09 * size, c);
        }
    }
}

/// Dry-brush ink band scaled smoothly by `span` (1.0 = short Origin-only brush -> 5.0 = full band).
fn brush(span: f32) {
    let ink = rgb(0x14202c);
    let right_end = 99. + (span.clamp(1.0, 5.0) - 1.0) * 49.;
    let bristle_start = (right_end - 44.).max(44.);
    for i in -26..=26 {
        let y = i as f32;
        let jitter = (y * 34.32).cos() + (y * 5.64).sin();
        let a = P::new(28. + 1.7 * jitter, 56. + y);
        let b = P::new(right_end - 0.058 * y * y + jitter * 8.2, 53. + y * 0.77);
        let alpha = if y.abs() < 22. { 0.91 } else { 0.4 + jitter * 0.18 };
        line(a, b, 1.45, ink.alpha(alpha));
    }
    // Crisp feathered dry-brush bristle tips on the extending right edge!
    for i in 0..13 {
        let t = i as f32;
        let y = 34. + t * 3.31;
        line(
            P::new(bristle_start, y),
            P::new(right_end + 8. + 12. * (t * 4.).sin(), y + 1.4),
            0.78,
            ink.alpha(0.72),
        );
    }
}

/// Elastic pop scale (0 -> 1.24 -> 1.0) for newly unlocked skill reveal!
fn unlock_pop(u: f32) -> f32 {
    let t = u.clamp(0., 1.);
    if t < 0.62 {
        let s = t / 0.62;
        1.24 * (1. - (1. - s).powi(3))
    } else {
        let s = (t - 0.62) / 0.38;
        1.24 - 0.24 * (s * s * (3. - 2. * s))
    }
}

pub fn draw(hero: &Hero, w: f32, h: f32) {
    let scale = (h / 720.).min(w / 765.).max(0.46);
    let gold = rgb(0xffdc93);
    let ivory = rgb(0xfffae4);
    let ink = rgb(0x14202c);
    unsafe {
        rl::BeginMode2D(rl::Camera2D {
            zoom: scale,
            ..Default::default()
        });
    }
    let span = hero.hud_brush_span.clamp(1.0, 5.0);
    brush(span);

    // Two jump charges on a fine gold cord below the dry-brush ink stroke (zero red tassel).
    let cord_end = (104. + (span - 1.0) * 14.).min(138.);
    line(P::new(34., 96.), P::new(cord_end, 96.), 2., ink);
    line(P::new(34., 96.), P::new(cord_end, 96.), 1., gold);
    for i in 0..2 {
        let p = P::new(56. + i as f32 * 20., 96.);
        diamond(p, 9., ink);
        diamond(p, 6.2, gold);
        diamond(p, 4.5, if hero.jumps > i { ivory } else { ink });
    }
    diamond(P::new(cord_end + 1., 96.), 2.5, gold);

    let unlocked = hero.unlocked_forms.clamp(1, 5);
    let unlock_t = hero.hud_unlock_timer; // 0 = idle, 0.001..0.75 = active reveal animation
    let colors = [ivory, rgb(0x79deff), rgb(0x98ebc7), rgb(0xff7756), rgb(0xf4bc6d)];

    for (i, form) in FORMS.into_iter().enumerate().take(unlocked) {
        let is_newest = i + 1 == unlocked && unlock_t > 0. && unlock_t < 0.78;
        let reveal_u = if is_newest {
            ((unlock_t - 0.24) / 0.44).clamp(0., 1.)
        } else {
            1.0
        };
        let p = P::new(54. + i as f32 * 49., 55.);

        // Separator gold diamond fades in smoothly as the brush extends past it.
        if i > 0 {
            let sep_a = if is_newest {
                ((unlock_t - 0.10) / 0.22).clamp(0., 1.)
            } else {
                1.0
            };
            if sep_a > 0.02 {
                diamond(p - P::new(24.5, 0.), 1.75, gold.alpha(sep_a));
            }
        }

        // Golden unlock bloom ripple & soft ivory flash on the newly revealed skill!
        if is_newest && reveal_u > 0. && reveal_u < 1. {
            let rip_r = 10. + reveal_u * 29.;
            let rip_a = (1. - reveal_u) * 0.85;
            unsafe {
                rl::DrawRing(p, rip_r - 2.4, rip_r, 0., 360., 48, gold.alpha(rip_a));
            }
            if reveal_u < 0.45 {
                let flash_a = (1. - reveal_u / 0.45) * 0.55;
                circle(p, 18. * (0.6 + reveal_u), ivory.alpha(flash_a));
            }
        }

        let active = hero.form == form;
        if active {
            let radius = 28.5 + hero.turn * 4.;
            circle(p, radius + 2., ink);
            let edge = |t: f32| {
                let (s, c) = (TAU * t - 0.85).sin_cos();
                p + P::new(c, s) * (radius + 0.52 * (TAU * t * 5.).sin())
            };
            for j in 0..97 {
                let t = j as f32 / 100.;
                line(edge(t), edge(t + 0.01), 0.76 + 3.6 * (1. - t), gold);
            }
            unsafe {
                rl::DrawRing(p, 22.2, 23., 0., 360., 64, ivory.alpha(0.6));
            }
            diamond(p - P::new(0., radius), 3.5, ivory);
        }

        let pop = if is_newest { unlock_pop(reveal_u) } else { 1.0 };
        let base_sz = if active { 16.5 } else { 12.8 };
        glyph(p, base_sz * pop, form, colors[i].alpha(reveal_u.min(1.)));
    }

    if hero.paused {
        let center = P::new(w / (2. * scale), h / (2. * scale));
        circle(center, 43., ink.alpha(0.88));
        unsafe {
            rl::DrawRing(center, 39., 41., 0., 360., 72, gold);
        }
        for x in [-8., 8.] {
            line(center + P::new(x, -14.), center + P::new(x, 14.), 7., ivory);
        }
    }
    unsafe {
        rl::EndMode2D();
    }
}
