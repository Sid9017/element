//! Dynamic dry-brush ink HUD: starts short with only Origin Black, smoothly extends
//! its brush stroke and blooms each newly unlocked element icon (no red tassel, zero text).
use super::{
    garden::rgb,
    scene::{lantern_positions, LANTERN_COUNT},
    sim::{Form, Hero, FORMS, SCALE},
    story::{InteractivePrompt, PromptKey, Story},
    world_spec::{SPRITE_GOAL, SPRITE_TOTAL},
};
use raylib_sys::{self as rl, Camera3D, Color, Vector2 as P, Vector3 as V};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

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

pub fn draw(hero: &Hero, story: &Story, cam: Camera3D, w: f32, h: f32, dpi_scale: f32) {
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
    // BotW-inspired flat frameless circular Wind stamina countdown ring floating beside the 3D hero!
    if hero.wind_ring_alpha > 0.01 {
        draw_wind_stamina_ring(hero, cam, w / scale, h / scale, dpi_scale / scale);
    }
    // Pure-graphic zero-text water-droplet speech bubbles above nearby unbloomed Burr-Buds!
    draw_bud_droplet_bubbles(hero, story, cam, w / scale, h / scale, dpi_scale / scale);
    // Ultra-clean flat graphic black-circle white-letter key prompt smoothly fading above interactive objects!
    if story.prompt.alpha > 0.01 {
        draw_interact_prompt(story.prompt, cam, w / scale, h / scale, dpi_scale / scale);
    }
    // Frameless screen top-right water-droplet counter (`💧 x/15`, hidden at 0, zero background box) + flying orbs!
    draw_top_right_droplet_hud(hero, story, cam, w / scale, h / scale, dpi_scale / scale);
    unsafe {
        rl::EndMode2D();
    }
}

/// Crisp vector water-droplet silhouette with soft shadow & glossy specular highlight (zero `DrawText`).
fn draw_water_droplet_icon(center: P, sx: f32, sy: f32, size: f32, fill: Color, alpha: f32) {
    if alpha <= 0.005 || size <= 0.5 {
        return;
    }
    let pt = |x: f32, y: f32| center + P::new(x * size * sx, y * size * sy);
    let shadow = Color::new(10, 18, 28, (alpha * 125.0) as u8);
    let sh_off = P::new(1.3, 2.0);

    // Smooth 24-point teardrop polygon: crisp top apex (y = -1.08) + plump circular bottom belly (y = +0.92).
    // Strictly clamp sin >= 0.0 so f32 sin(PI) ≈ -8.7e-8 never produces NaN!
    const N: usize = 24;
    let mut ring = [P::new(0.0, 0.0); N];
    for (i, slot) in ring.iter_mut().enumerate() {
        let th = (i as f32 / N as f32) * TAU;
        let (rx, ry) = if th <= PI {
            let u = (th / PI).clamp(0.0, 1.0);
            let s = (u * PI).sin().max(0.0);
            let bulge = s.powf(0.68) * (0.28 + 0.66 * u.powf(0.75));
            let y = -1.08 + 2.00 * (0.5 - 0.5 * (u * PI).cos());
            (bulge, y)
        } else {
            let u = ((TAU - th) / PI).clamp(0.0, 1.0);
            let s = (u * PI).sin().max(0.0);
            let bulge = s.powf(0.68) * (0.28 + 0.66 * u.powf(0.75));
            let y = -1.08 + 2.00 * (0.5 - 0.5 * (u * PI).cos());
            (-bulge, y)
        };
        *slot = pt(rx, ry);
    }
    let mid = pt(0.0, 0.24);
    for i in 0..N {
        let a = ring[i];
        let b = ring[(i + 1) % N];
        tri(mid + sh_off, a + sh_off, b + sh_off, shadow);
    }
    let main_col = Color::new(fill.r, fill.g, fill.b, (alpha * 255.0) as u8);
    for i in 0..N {
        let a = ring[i];
        let b = ring[(i + 1) % N];
        tri(mid, a, b, main_col);
    }
    // Delicate translucent specular glint along upper-left curve
    let spec = Color::new(255, 255, 255, (alpha * 220.0) as u8);
    line(pt(-0.34, 0.20), pt(-0.20, -0.24), (size * 0.16).max(1.2), spec);
    circle(pt(-0.34, 0.20), (size * 0.085).max(0.8), spec);
    circle(pt(-0.20, -0.24), (size * 0.08).max(0.7), spec);
    circle(pt(-0.28, 0.48), (size * 0.085).max(0.8), Color::new(255, 255, 255, (alpha * 145.0) as u8));
}

/// Pure geometric rounded sans-serif vector glyphs for `'0'..'9'` and `'/'` (ZERO `DrawText`!).
fn draw_vector_glyph(origin: P, ch: char, h: f32, sw: f32, col: Color) {
    let w = h * 0.56;
    let p = |u: f32, v: f32| origin + P::new(u * w, v * h);
    let cap = sw * 0.48;
    let seg = |a: P, b: P| {
        line(a, b, sw, col);
        circle(a, cap, col);
        circle(b, cap, col);
    };
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, n: usize| {
        for i in 0..n {
            let t0 = a0 + (a1 - a0) * (i as f32 / n as f32);
            let t1 = a0 + (a1 - a0) * ((i + 1) as f32 / n as f32);
            let p0 = p(cx + t0.cos() * rx, cy + t0.sin() * ry);
            let p1 = p(cx + t1.cos() * rx, cy + t1.sin() * ry);
            line(p0, p1, sw, col);
        }
        circle(p(cx + a0.cos() * rx, cy + a0.sin() * ry), cap, col);
        circle(p(cx + a1.cos() * rx, cy + a1.sin() * ry), cap, col);
    };

    match ch {
        '0' => arc(0.50, 0.50, 0.40, 0.44, 0.0, TAU, 16),
        '1' => {
            seg(p(0.24, 0.22), p(0.54, 0.07));
            seg(p(0.54, 0.07), p(0.54, 0.93));
            seg(p(0.26, 0.93), p(0.82, 0.93));
        }
        '2' => {
            arc(0.50, 0.29, 0.37, 0.23, PI * 1.06, PI * 2.18, 10);
            seg(p(0.82, 0.41), p(0.14, 0.93));
            seg(p(0.14, 0.93), p(0.88, 0.93));
        }
        '3' => {
            arc(0.47, 0.28, 0.36, 0.22, -PI * 0.88, FRAC_PI_2, 10);
            arc(0.49, 0.72, 0.38, 0.23, -FRAC_PI_2, PI * 0.92, 10);
        }
        '4' => {
            seg(p(0.72, 0.93), p(0.72, 0.07));
            seg(p(0.72, 0.07), p(0.11, 0.65));
            seg(p(0.11, 0.65), p(0.91, 0.65));
        }
        '5' => {
            seg(p(0.82, 0.08), p(0.22, 0.08));
            seg(p(0.22, 0.08), p(0.18, 0.44));
            arc(0.48, 0.67, 0.39, 0.26, -PI * 0.72, PI * 0.88, 12);
        }
        '6' => {
            arc(0.54, 0.34, 0.38, 0.28, -PI * 0.24, -PI * 1.02, 8);
            seg(p(0.15, 0.36), p(0.15, 0.69));
            arc(0.50, 0.69, 0.36, 0.25, 0.0, TAU, 14);
        }
        '7' => {
            seg(p(0.14, 0.08), p(0.88, 0.08));
            seg(p(0.88, 0.08), p(0.36, 0.93));
        }
        '8' => {
            arc(0.50, 0.28, 0.33, 0.21, 0.0, TAU, 12);
            arc(0.50, 0.71, 0.38, 0.23, 0.0, TAU, 14);
        }
        '9' => {
            arc(0.50, 0.31, 0.36, 0.24, 0.0, TAU, 14);
            seg(p(0.86, 0.32), p(0.84, 0.66));
            arc(0.47, 0.67, 0.38, 0.26, 0.0, PI * 0.84, 8);
        }
        '/' => {
            seg(p(0.76, 0.08), p(0.24, 0.93));
        }
        _ => {}
    }
}

fn draw_vector_str_shadowed(
    mut pos: P,
    text: &str,
    h: f32,
    sw: f32,
    col: Color,
    shadow_alpha: f32,
) -> f32 {
    let sh = Color::new(10, 18, 28, (shadow_alpha * 165.0) as u8);
    let sh_off = P::new(1.5, 1.9);
    let start_x = pos.x;
    for ch in text.chars() {
        let adv = if ch == '/' { h * 0.44 } else { h * 0.65 };
        draw_vector_glyph(pos + sh_off, ch, h, sw + 0.85, sh);
        draw_vector_glyph(pos, ch, h, sw, col);
        pos.x += adv;
    }
    pos.x - start_x
}

/// Screen top-right frameless `💧 x/15` water-sprite counter (NO background box / NO border, hidden at 0)
/// + in-flight glowing water-droplet light orbs arcing from rescued sprites into the top-right droplet!
fn draw_top_right_droplet_hud(
    hero: &Hero,
    story: &Story,
    cam: Camera3D,
    vw: f32,
    vh: f32,
    to_hud: f32,
) {
    let hd = &story.hud_droplet;
    if hd.visible_alpha <= 0.004 && hd.flying.is_empty() {
        return;
    }

    // Stable top-right anchor (symmetric with top-left dry-brush band, completely frameless!)
    let icon_pos = P::new(vw - 122.0, 48.0);
    let a = hd.visible_alpha.clamp(0.0, 1.0);
    let smooth_a = a * a * (3.0 - 2.0 * a);
    let count = hd.displayed_count.min(SPRITE_TOTAL);
    let goal_met = count >= SPRITE_GOAL;
    let all_found = count >= SPRITE_TOTAL;

    // 1. Draw in-flight glowing water-droplet light orbs arcing along quadratic Bézier curves to `icon_pos`
    for orb in &hd.flying {
        let start_s = unsafe {
            rl::GetWorldToScreen(
                V::new(orb.start_world[0], orb.start_world[1] + 0.55, orb.start_world[2]),
                cam,
            )
        };
        let p0 = P::new(
            (start_s.x * to_hud).clamp(24.0, vw - 24.0),
            (start_s.y * to_hud).clamp(24.0, vh - 24.0),
        );
        let p2 = icon_pos;
        let mid = (p0 + p2) * 0.5;
        let p1 = P::new(
            (mid.x - 54.0).clamp(32.0, vw - 32.0),
            (mid.y - 105.0).clamp(18.0, vh - 32.0),
        );
        let bez = |t: f32| -> P {
            let u = t.clamp(0.0, 1.0);
            let e = if u < 0.5 {
                2.0 * u * u
            } else {
                1.0 - (-2.0 * u + 2.0).powi(2) * 0.5
            };
            let inv = 1.0 - e;
            p0 * (inv * inv) + p1 * (2.0 * inv * e) + p2 * (e * e)
        };
        let orb_col = if orb.gold_crown { rgb(0xffe184) } else { rgb(0x52ebff) };
        // 4 trailing micro sparkles
        for k in (1..=4).rev() {
            let kt = orb.t - k as f32 * 0.048;
            if kt > 0.0 && kt < 1.0 {
                let kp = bez(kt);
                let ka = (1.0 - k as f32 * 0.20).max(0.15) * (1.0 - (orb.t - 0.85).max(0.0) * 4.0).clamp(0.0, 1.0);
                circle(kp, 6.2 - k as f32 * 0.9, orb_col.alpha(ka * 0.42));
                circle(kp, 3.2 - k as f32 * 0.45, rgb(0xffffff).alpha(ka * 0.88));
            }
        }
        // Primary glowing water-droplet light orb
        let cur = bez(orb.t);
        circle(cur, 15.0, orb_col.alpha(0.24));
        circle(cur, 9.2, orb_col.alpha(0.62));
        circle(cur, 5.2, rgb(0xe8ffff).alpha(0.95));
        circle(cur, 2.8, rgb(0xffffff));
    }

    if smooth_a <= 0.005 {
        return;
    }

    // 2. Frameless milestone accent (zero backing circle or box — only tiny floating sparkle crown at 15/15!)
    if all_found {
        let pulse = 0.78 + 0.22 * (hero.time * 3.4).sin();
        diamond(icon_pos + P::new(0.0, -18.0), 3.4, rgb(0xffe799).alpha(smooth_a * pulse));
    }

    // 3. Expanding water-ripple ring on every droplet impact
    if hd.ripple_age < 0.99 {
        let r = 11.0 + hd.ripple_age * 24.0;
        let ra = (1.0 - hd.ripple_age).powi(2) * smooth_a * 0.85;
        let rip_col = if all_found { rgb(0xffe184) } else { rgb(0x6af0ff) };
        unsafe {
            rl::DrawRing(icon_pos, (r - 2.3).max(0.5), r, 0.0, 360.0, 40, rip_col.alpha(ra));
        }
    }

    // 4. Droplet icon with elastic squash-and-stretch bounce
    let b = hd.icon_bounce;
    let osc = (b * PI * 2.2).sin() * b;
    let sx = 1.0 + 0.26 * osc;
    let sy = 1.0 - 0.18 * osc + 0.14 * b;
    let drop_fill = if all_found {
        rgb(0x7af4ff)
    } else if goal_met {
        rgb(0x52ecff)
    } else {
        rgb(0x3fd8f8)
    };
    draw_water_droplet_icon(icon_pos, sx, sy, 12.2, drop_fill, smooth_a);

    // 5. Crisp frameless vector digits `x/15` with drop shadow (ZERO background box, ZERO `DrawText`)
    let num_bump = hd.num_bump;
    let num_h = 22.0 * (1.0 + num_bump * 0.20);
    let num_y = icon_pos.y - num_h * 0.50 - num_bump * 4.2;
    let num_str = count.to_string();
    let num_col = if all_found {
        rgb(0xffe8a3).alpha(smooth_a)
    } else if goal_met || num_bump > 0.15 {
        rgb(0x98f6ff).alpha(smooth_a)
    } else {
        rgb(0xfffae8).alpha(smooth_a)
    };
    let mut cur_x = icon_pos.x + 19.0;
    let adv_num = draw_vector_str_shadowed(P::new(cur_x, num_y), &num_str, num_h, 2.75, num_col, smooth_a);
    cur_x += adv_num + 1.5;

    let denom_h = 18.0;
    let denom_y = icon_pos.y - denom_h * 0.44;
    let denom_col = rgb(0xeaf6ff).alpha(smooth_a * 0.84);
    let denom_str = format!("/{}", SPRITE_TOTAL);
    draw_vector_str_shadowed(P::new(cur_x, denom_y), &denom_str, denom_h, 2.2, denom_col, smooth_a * 0.85);
}

/// Pure-graphic zero-text speech bubble with a water droplet (`💧`) hovering above nearby unbloomed Burr-Buds.
fn draw_bud_droplet_bubbles(hero: &Hero, story: &Story, cam: Camera3D, vw: f32, vh: f32, to_hud: f32) {
    for (i, bud) in story.encounters.burr_buds.iter().enumerate().take(2) {
        if story.encounters.bud_bloomed[i] {
            continue;
        }
        let raw = story.encounters.bud_near_hero[i].clamp(0.0, 1.0);
        if raw <= 0.01 {
            continue;
        }
        let a = raw * raw * (3.0 - 2.0 * raw);
        let anchor = V::new(bud.x, bud.y + 1.05, bud.z);
        let screen = unsafe { rl::GetWorldToScreen(anchor, cam) };
        let bob = (hero.time * 3.8 + i as f32 * 1.4).sin() * 2.6;
        let s = 0.86 + 0.14 * a;
        let bw = 38.0 * s;
        let bh = 32.0 * s;
        let cx = (screen.x * to_hud).clamp(bw * 0.6 + 12.0, vw - bw * 0.6 - 12.0);
        let cy = (screen.y * to_hud - 22.0 * s + bob + (1.0 - a) * 8.0)
            .clamp(bh * 0.6 + 12.0, vh - bh - 18.0);
        let rect = rl::Rectangle {
            x: cx - bw * 0.5,
            y: cy - bh * 0.5,
            width: bw,
            height: bh,
        };
        let sh_rect = rl::Rectangle {
            x: rect.x + 1.4,
            y: rect.y + 2.2,
            width: bw,
            height: bh,
        };
        let shadow = Color::new(10, 18, 28, (a * 72.0) as u8);
        let white = Color::new(255, 253, 245, (a * 246.0) as u8);
        let border = Color::new(24, 42, 56, (a * 195.0) as u8);
        unsafe {
            rl::DrawRectangleRounded(sh_rect, 0.42, 10, shadow);
        }
        // Downward pointer triangle toward the Burr-Bud
        tri(
            P::new(cx - 5.5 * s, cy + bh * 0.46),
            P::new(cx + 5.5 * s, cy + bh * 0.46),
            P::new(cx, cy + bh * 0.46 + 7.5 * s),
            white,
        );
        unsafe {
            rl::DrawRectangleRounded(rect, 0.42, 10, white);
            rl::DrawRectangleRoundedLinesEx(rect, 0.42, 10, 1.8 * s, border);
        }
        // Pure-graphic turquoise water droplet inside the speech bubble (ZERO text!)
        let pulse = 1.0 + 0.08 * (hero.time * 5.0 + i as f32).sin();
        draw_water_droplet_icon(
            P::new(cx, cy + 0.6 * s),
            pulse,
            pulse,
            8.4 * s,
            rgb(0x28ccf5),
            a,
        );
    }
}

/// Pure flat graphic-design black circular button with crisp white vector letter (`A`/`B`),
/// smoothly fading in/out above the active interactive object (ZERO dry-brush, ZERO `DrawText`).
fn draw_interact_prompt(prompt: InteractivePrompt, cam: Camera3D, vw: f32, vh: f32, to_hud: f32) {
    let raw = prompt.alpha.clamp(0.0, 1.0);
    let a = raw * raw * (3.0 - 2.0 * raw);
    if a < 0.005 {
        return;
    }
    let anchor = V::new(prompt.world_pos[0], prompt.world_pos[1], prompt.world_pos[2]);
    let screen = unsafe { rl::GetWorldToScreen(anchor, cam) };
    let s = 0.90 + 0.10 * a;
    let r = 17.5 * s;
    let cx = (screen.x * to_hud).clamp(r + 16.0, vw - r - 16.0);
    let cy = (screen.y * to_hud + (1.0 - a) * 6.0).clamp(r + 16.0, vh - r - 16.0);
    let c = P::new(cx, cy);

    // 1. Subtle flat ground-separation shadow + solid matte black circular disc
    circle(c + P::new(0.0, 1.8 * s), r + 0.8 * s, Color::new(0, 0, 0, (a * 52.0) as u8));
    circle(c, r, Color::new(15, 18, 24, (a * 242.0) as u8));

    // 2. Crisp pure-white geometric sans-serif vector glyph
    let white = Color::new(255, 255, 255, (a * 255.0) as u8);
    match prompt.key {
        PromptKey::A => {
            let sw = 2.45 * s;
            let cap = sw * 0.48;
            let apex = c + P::new(0.0, -7.1 * s);
            let bl = c + P::new(-5.7 * s, 6.7 * s);
            let br = c + P::new(5.7 * s, 6.7 * s);
            let bar_l = c + P::new(-3.6 * s, 2.3 * s);
            let bar_r = c + P::new(3.6 * s, 2.3 * s);
            line(bl, apex, sw, white);
            line(br, apex, sw, white);
            line(bar_l, bar_r, sw * 0.88, white);
            circle(apex, cap, white);
            circle(bl, cap, white);
            circle(br, cap, white);
        }
        PromptKey::B => {
            let sw = 2.35 * s;
            let cap = sw * 0.48;
            let x_stem = -4.3 * s;
            let y_top = -6.5 * s;
            let y_mid = -0.35 * s;
            let y_bot = 6.5 * s;
            let top = c + P::new(x_stem, y_top);
            let mid = c + P::new(x_stem, y_mid);
            let bot = c + P::new(x_stem, y_bot);
            let u_cx = 0.7 * s;
            let l_cx = 1.1 * s;
            line(top, bot, sw, white);
            line(top, c + P::new(u_cx, y_top), sw, white);
            line(mid, c + P::new(l_cx, y_mid), sw, white);
            line(bot, c + P::new(l_cx, y_bot), sw, white);
            circle(top, cap, white);
            circle(bot, cap, white);

            // Upper & lower right semicircular bowls via smooth explicit vector segments
            let draw_bowl = |cx_off: f32, cy_off: f32, rad: f32| {
                let segs = 14usize;
                for i in 0..segs {
                    let a0 = -FRAC_PI_2 + (i as f32 / segs as f32) * std::f32::consts::PI;
                    let a1 = -FRAC_PI_2 + ((i + 1) as f32 / segs as f32) * std::f32::consts::PI;
                    let p0 = c + P::new(cx_off + a0.cos() * rad, cy_off + a0.sin() * rad);
                    let p1 = c + P::new(cx_off + a1.cos() * rad, cy_off + a1.sin() * rad);
                    line(p0, p1, sw, white);
                }
            };
            draw_bowl(u_cx, (y_top + y_mid) * 0.5, (y_mid - y_top) * 0.5);
            draw_bowl(l_cx, (y_mid + y_bot) * 0.5, (y_bot - y_mid) * 0.5);
        }
    }
}

fn draw_wind_stamina_ring(hero: &Hero, cam: Camera3D, vw: f32, vh: f32, to_hud: f32) {
    let a = hero.wind_ring_alpha.clamp(0., 1.);
    let alpha = a * a * (3. - 2. * a);
    let fwd = (cam.target - cam.position).normalize();
    let cam_right = fwd.cross(cam.up).normalize();
    let anchor = V::new(
        hero.x,
        hero.floor() + hero.height + SCALE * 1.25,
        hero.z,
    ) + cam_right * (SCALE * 1.28);
    let screen = unsafe { rl::GetWorldToScreen(anchor, cam) };
    let r_inner = 11.0;
    let r_outer = 17.5;
    let cx = (screen.x * to_hud + 10.).clamp(r_outer + 14., vw - r_outer - 14.);
    let cy = (screen.y * to_hud - 6.).clamp(r_outer + 14., vh - r_outer - 14.);
    let center = P::new(cx, cy);

    let frac = hero.wind_stamina.clamp(0., 1.);
    let tail = hero.wind_drain_tail.clamp(frac, 1.);
    let low = frac < 0.28;

    unsafe {
        // 1. Pure flat translucent backing track (zero borders, zero bevels)
        rl::DrawRing(
            center,
            r_inner,
            r_outer,
            0.,
            360.,
            48,
            Color::new(14, 20, 28, (alpha * 78.) as u8),
        );
        // 2. Lagging drain slice showing active countdown decay
        if tail > frac + 0.004 && frac > 0.005 {
            let a0 = -90. + frac * 360.;
            let a1 = -90. + tail * 360.;
            let drain_col = if low {
                Color::new(232, 46, 46, (alpha * 115.) as u8)
            } else {
                Color::new(14, 20, 28, (alpha * 120.) as u8)
            };
            rl::DrawRing(center, r_inner, r_outer, a0, a1, 32, drain_col);
        }
        // 3. Solid flat active arc: matte charcoal-black -> pulsing vivid red below 28%
        if frac > 0.004 {
            let active_col = if low {
                let pulse = 0.5 + 0.5 * (hero.time * 11.).sin();
                Color::new(
                    (228. + 24. * pulse * 0.45) as u8,
                    (38. + 44. * pulse * 0.45) as u8,
                    (38. + 28. * pulse * 0.45) as u8,
                    (alpha * 245.) as u8,
                )
            } else {
                Color::new(14, 18, 24, (alpha * 238.) as u8)
            };
            rl::DrawRing(center, r_inner, r_outer, -90., -90. + frac * 360., 48, active_col);
        }
    }
}

/// Zero-text ink-vein Stone Lantern Fast-Travel Map overlay (drawn only while player interacts with a lit lantern).
pub fn draw_fast_travel(story: &Story, w: f32, h: f32) {
    if !story.fast_travel_open {
        return;
    }
    let scale = (h / 720.).min(w / 765.).max(0.46);
    let ink = rgb(0x14202c);
    let gold = rgb(0xffdc93);
    let amber = rgb(0xf5b942);
    let ivory = rgb(0xfffae4);
    let dim = rgb(0x55646c);
    let sw = w / scale;
    let sh = h / scale;
    let cx = sw * 0.5;
    let cy = sh * 0.5;
    let map_w = 520.0_f32;
    let map_h = 340.0_f32;

    unsafe {
        rl::BeginMode2D(rl::Camera2D {
            zoom: scale,
            ..Default::default()
        });
        rl::DrawRectangle(0, 0, sw as i32 + 2, sh as i32 + 2, ink.alpha(0.68));
        rl::DrawRectangleRounded(
            rl::Rectangle {
                x: cx - map_w * 0.5 - 26.,
                y: cy - map_h * 0.5 - 26.,
                width: map_w + 52.,
                height: map_h + 52.,
            },
            0.08,
            12,
            ink.alpha(0.92),
        );
    }

    // Project 5 Strategic Stone Lanterns (Hub Foot Anchor + 3 Wing Summits + Mid-Camp) onto zero-text ink map!
    let lpos = lantern_positions();
    let to_pt = |(lx, lz): (f32, f32)| -> P {
        let u = (lx + 240.0) / 480.0;
        let v = (lz + 230.0) / 340.0;
        P::new(
            cx - map_w * 0.44 + u.clamp(0.0, 1.0) * map_w * 0.88,
            cy - map_h * 0.42 + v.clamp(0.0, 1.0) * map_h * 0.84,
        )
    };

    // Draw hub-and-spoke golden teleport lines linking Hub Anchor #0 to every wing lantern!
    let hub_pt = to_pt(lpos[0]);
    for i in 1..LANTERN_COUNT {
        let b = to_pt(lpos[i]);
        let col = if story.lanterns_lit[0] && story.lanterns_lit[i] {
            gold.alpha(0.80)
        } else {
            dim.alpha(0.45)
        };
        line(hub_pt, b, 3.2, col);
    }

    for i in 0..LANTERN_COUNT {
        let p = to_pt(lpos[i]);
        let lit = story.lanterns_lit[i];
        let selected = story.fast_travel_cursor == i;
        let current = story.near_lit_lantern == Some(i);
        if selected {
            unsafe {
                rl::DrawRing(p, 17.5, 20.5, 0., 360., 36, ivory);
                rl::DrawRing(p, 22.0, 24.0, 0., 360., 36, gold.alpha(0.75));
            }
        }
        if lit {
            circle(p, 13.5, amber.alpha(0.32));
            circle(p, 9.5, if i == 0 { rgb(0x63e8ff) } else { gold });
            if current {
                diamond(p, 4.5, ink);
            }
        } else {
            circle(p, 7.5, ink);
            unsafe {
                rl::DrawRing(p, 6.0, 8.2, 0., 360., 24, dim);
            }
        }
    }

    // 15 tiny turquoise droplets at bottom-center showing rescued/delivered Water Sprites (gold ring = hidden bonus!)
    for (i, sp) in story.encounters.sprites.iter().enumerate() {
        let p = P::new(
            cx + (i as f32 - (SPRITE_TOTAL as f32 - 1.0) * 0.5) * 16.5,
            cy + map_h * 0.5 + 4.0,
        );
        let col = if sp.delivered {
            rgb(0x52e8ff)
        } else if sp.rescued {
            rgb(0xfff1a8)
        } else {
            dim.alpha(0.45)
        };
        if sp.bonus_crown {
            unsafe {
                rl::DrawRing(p, 6.0, 7.6, 0.0, 360.0, 20, gold.alpha(0.75));
            }
        }
        circle(p, 4.8, col);
    }

    unsafe {
        rl::EndMode2D();
    }
}
