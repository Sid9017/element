//! Dynamic dry-brush ink HUD: starts short with only Origin Black, smoothly extends
//! its brush stroke and blooms each newly unlocked element icon (no red tassel, zero text).
use super::{
    encounters::CarriedProp,
    garden::rgb,
    scene::{LANTERN_COUNT, LANTERN_POS},
    sim::{Form, Hero, FORMS, SCALE},
    story::{InteractivePrompt, PromptKey, Story},
};
use raylib_sys::{self as rl, Camera3D, Color, Vector2 as P, Vector3 as V};
use std::f32::consts::{FRAC_PI_2, TAU};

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
    let carried = story.encounters.carried;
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

    // Subtle zero-text ink-and-gold carried relic emblem tucked beside the jump cord (replaces head-mounted prop!)
    if carried != CarriedProp::None {
        let bp = P::new(cord_end + 20., 96.);
        circle(bp, 11.5, ink.alpha(0.92));
        unsafe {
            rl::DrawRing(bp, 10.2, 11.4, 0., 360., 32, gold.alpha(0.88));
        }
        match carried {
            CarriedProp::FlatStone => {
                tri(bp + P::new(-6.5, 2.2), bp + P::new(-4.0, -3.5), bp + P::new(5.5, -2.5), rgb(0xd8cfb4));
                tri(bp + P::new(-6.5, 2.2), bp + P::new(5.5, -2.5), bp + P::new(6.8, 2.8), rgb(0xc4ba9e));
            }
            CarriedProp::HardwoodWedge => {
                tri(bp + P::new(-6.5, 3.8), bp + P::new(6.2, -4.0), bp + P::new(6.2, 3.8), rgb(0xd99e5b));
            }
            CarriedProp::ResonantStone => {
                unsafe {
                    rl::DrawRing(bp, 3.2, 6.8, 0., 360., 32, rgb(0x98eee8));
                }
            }
            CarriedProp::None => {}
        }
    }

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
    // Ultra-clean flat graphic black-circle white-letter key prompt smoothly fading above interactive objects!
    if story.prompt.alpha > 0.01 {
        draw_interact_prompt(story.prompt, cam, w / scale, h / scale, dpi_scale / scale);
    }
    unsafe {
        rl::EndMode2D();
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

    // Project 8 winding lantern world coordinates cleanly onto the zero-text ink vein card!
    let to_pt = |(lx, lz): (f32, f32)| -> P {
        let u = (lx + 50.0) / 110.0;
        let v = (lz + 60.0) / 110.0;
        P::new(
            cx - map_w * 0.45 + u.clamp(0.0, 1.0) * map_w * 0.90,
            cy - map_h * 0.42 + v.clamp(0.0, 1.0) * map_h * 0.84,
        )
    };

    for i in 0..LANTERN_COUNT - 1 {
        let a = to_pt(LANTERN_POS[i]);
        let b = to_pt(LANTERN_POS[i + 1]);
        let col = if story.lanterns_lit[i] && story.lanterns_lit[i + 1] {
            gold.alpha(0.75)
        } else {
            dim.alpha(0.45)
        };
        line(a, b, 3.2, col);
    }

    for i in 0..LANTERN_COUNT {
        let p = to_pt(LANTERN_POS[i]);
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
            circle(p, 9.5, gold);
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

    // 3 tiny blossom diamonds at bottom-center showing collected River-Etched Pebbles (zero text!)
    for i in 0..3 {
        let p = P::new(cx + (i as f32 - 1.0) * 26.0, cy + map_h * 0.5 + 4.0);
        let found = story.encounters.pebbles_found[i];
        diamond(p, 7.0, if found { ivory } else { dim.alpha(0.45) });
    }

    unsafe {
        rl::EndMode2D();
    }
}
