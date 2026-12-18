//! A dry-brush element strip, a gold ensō and two jump beads. No font atlas.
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

fn brush() {
    let ink = rgb(0x14202c);
    for i in -26..=26 {
        let y = i as f32;
        let jitter = (y * 34.32).cos() + (y * 5.64).sin();
        let a = P::new(28. + 1.7 * jitter, 56. + y);
        let b = P::new(295. - 0.063 * y * y + jitter * 9., 53. + y * 0.77);
        let alpha = if y.abs() < 22. { 0.91 } else { 0.4 + jitter * 0.18 };
        line(a, b, 1.45, ink.alpha(alpha));
    }
    for i in 0..13 {
        let t = i as f32;
        let y = 34. + t * 3.31;
        line(
            P::new(241., y),
            P::new(301. + 13. * (t * 4.).sin(), y + 1.5),
            0.78,
            ink.alpha(0.72),
        );
    }
}

pub fn draw(hero: &Hero, w: f32, h: f32) {
    let scale = (h / 720.).min(w / 765.).max(0.46);
    let gold = rgb(0xffdc93);
    let ivory = rgb(0xfffae4);
    let ink = rgb(0x14202c);
    let red = rgb(0xd8312a);
    unsafe {
        rl::BeginMode2D(rl::Camera2D {
            zoom: scale,
            ..Default::default()
        });
    }
    brush();
    // Two charges on a fine silk cord below the sumi stroke.
    line(P::new(49., 96.), P::new(133., 96.), 2., ink);
    line(P::new(49., 96.), P::new(133., 96.), 1., gold);
    for i in 0..2 {
        let p = P::new(88. + i as f32 * 20., 96.);
        diamond(p, 9., ink);
        diamond(p, 6.2, gold);
        diamond(p, 4.5, if hero.jumps > i { ivory } else { ink });
    }
    diamond(P::new(134., 96.), 2.5, gold);
    // A small vermilion knot and hanging silk threads.
    let swing = (hero.time * 2.3).sin() * 2. - hero.vx;
    for i in -5..=5 {
        let x = i as f32;
        line(
            P::new(48. + x * 0.4, 77.),
            P::new(48. + swing + x * 1.04, 118. - 0.18 * x.abs()),
            1.4,
            if i % 3 == 0 { rgb(0xff6a39) } else { red },
        );
    }
    circle(P::new(48., 94.), 4.8, red);
    line(P::new(44., 99.), P::new(52., 99.), 2., gold);
    for (i, form) in FORMS.into_iter().enumerate() {
        let active = hero.form == form;
        let p = P::new(54. + i as f32 * 49., 55.);
        if i > 0 {
            diamond(p - P::new(24.5, 0.), 1.75, gold);
        }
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
        let colors = [ivory, rgb(0x79deff), rgb(0x98ebc7), rgb(0xff7756), rgb(0xf4bc6d)];
        glyph(p, if active { 16.5 } else { 12.8 }, form, colors[i]);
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
