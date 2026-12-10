//! Wordless LocoRoco-inspired 2D renderer for Elements (元素):
//! - Playable interactive Title meadow with rotating 4-element emblem
//! - Animated 3-panel cave murals & NPC thought bubbles (zero text!)
//! - Soft-body squishy fluid protagonist with multi-element visuals & expressions
//! - Stage Select constellation, icon-only Pause menu, Rainbow Finale, and Store Art scenes.

use crate::app::{App, Screen};
use crate::gfx::*;
use crate::model::*;
use crate::world::World;
use raylib_sys::{self as ffi, Color};
use std::f32::consts::TAU;

pub fn draw_app(app: &App) {
    let v = viewport();
    unsafe {
        ffi::BeginDrawing();
    }
    match app.screen {
        Screen::Icon => draw_store_icon(v, app.time),
        Screen::Cover => draw_store_cover(v, app.time),
        Screen::Title => {
            unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
            draw_title_playground(app, v);
            unsafe { ffi::EndMode2D() };
        }
        Screen::StageSelect => {
            unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
            draw_stage_select(app, v);
            unsafe { ffi::EndMode2D() };
        }
        Screen::Playing => {
            if let Some(ref world) = app.world {
                let pal = stage_palette(world.level.theme, world.color_restore);
                unsafe {
                    ffi::ClearBackground(pal.sky_top);
                    ffi::BeginMode2D(camera_for_screen(v));
                }
                draw_world(world, v);
                draw_hud(world, v);
                if app.paused {
                    draw_pause_overlay(app, v);
                } else if world.cleared {
                    draw_clear_overlay(world, v);
                }
                unsafe { ffi::EndMode2D() };
            }
        }
    }
    unsafe {
        ffi::EndDrawing();
    }
}

fn draw_sky_gradient(v: Viewport, top: Color, bot: Color) {
    unsafe {
        ffi::DrawRectangleGradientV(0, 0, v.virtual_w.ceil() as i32 + 4, v.virtual_h.ceil() as i32 + 4, top, bot);
    }
}

/// Interactive zero-text Title screen: playable meadow where rolling into `▶` starts the game,
/// rolling into the 6-dot arch opens Stage Select, and bumping the floating `🔊` bubble toggles audio.
fn draw_title_playground(app: &App, v: Viewport) {
    let pal = stage_palette(StageTheme::DripCreek, 1.0);
    draw_sky_gradient(v, pal.sky_top, pal.sky_bot);

    // Smiling puffy clouds
    for i in 0..4 {
        let cx = ((i as f32 * 220.0 + app.time * 16.0) % (v.virtual_w + 180.0)) - 90.0;
        let cy = 62.0 + (i as f32 * 19.0) % 50.0;
        draw_cloud(cx, cy, 1.0);
    }

    // Soft pastel LocoRoco rolling hills
    circle(v.virtual_w * 0.22, 465.0, 220.0, pal.hill_far);
    circle(v.virtual_w * 0.78, 470.0, 240.0, pal.hill_far);
    circle(v.virtual_w * 0.50, 500.0, 260.0, pal.hill_near);

    // Ground meadow
    let floor_y = 398.0;
    rounded_rect(-20.0, floor_y, v.virtual_w + 40.0, 120.0, 0.0, pal.ground_body);
    rounded_rect(-20.0, floor_y, v.virtual_w + 40.0, 28.0, 0.0, pal.ground_top);

    // Center rotating 4-Element emblem (replaces text title!)
    let emblem_x = v.virtual_w * 0.5;
    let emblem_y = 148.0 + (app.time * 2.2).sin() * 6.0;
    circle(emblem_x, emblem_y, 74.0, rgba(255, 255, 255, 195));
    circle_ring(emblem_x, emblem_y, 68.0, 76.0, rgb(255, 217, 61));
    // Orbiting 4 cute element blobs
    for (i, elem) in Element::ALL.into_iter().enumerate() {
        let ang = app.time * 0.75 + i as f32 * TAU * 0.25 - 0.5;
        let ox = emblem_x + ang.cos() * 44.0;
        let oy = emblem_y + ang.sin() * 44.0;
        circle(ox, oy, 22.0, element_color(elem));
        circle(ox - 6.0, oy - 7.0, 6.0, rgba(255, 255, 255, 160));
        draw_face(ox, oy + 2.0, 0.62, ang.cos(), FaceMood::Happy);
    }
    // Center cute white Origin core
    circle(emblem_x, emblem_y, 20.0, rgb(255, 252, 240));
    draw_face(emblem_x, emblem_y + 1.0, 0.58, (app.time * 1.4).sin(), FaceMood::Excited);

    // Left portal: Stage Select arch (6 colored dots)
    let left_x = v.virtual_w * 0.18;
    draw_portal_arch(left_x, floor_y, rgb(255, 186, 73), app.time);
    draw_stages_icon(left_x, floor_y - 44.0, 22.0, rgb(255, 255, 255));

    // Right portal: Play arch (`▶`)
    let right_x = v.virtual_w * 0.82;
    draw_portal_arch(right_x, floor_y, rgb(76, 208, 112), app.time + 1.1);
    draw_play_icon(right_x + 3.0, floor_y - 44.0, 24.0, rgb(255, 255, 255));

    // Floating sound toggle bubble overhead (jump to bump!)
    let snd_x = v.virtual_w * 0.5;
    let snd_y = 290.0 + (app.time * 3.0).sin() * 5.0;
    circle(snd_x, snd_y, 26.0, rgba(46, 196, 241, 210));
    circle(snd_x - 8.0, snd_y - 9.0, 7.0, rgba(255, 255, 255, 170));
    draw_sound_icon(snd_x, snd_y, 14.0, app.save.muted, rgb(255, 255, 255));

    // Gentle animated directional chevron hints on ground (zero text)
    let pulse = ((app.time * 3.5).sin() * 0.5 + 0.5) * 140.0 + 90.0;
    draw_play_icon(right_x - 76.0, floor_y - 26.0, 10.0, rgba(255, 255, 255, pulse as u8));
    draw_play_icon(right_x - 56.0, floor_y - 26.0, 10.0, rgba(255, 255, 255, pulse as u8));

    // Playable title protagonist rolling on the meadow!
    let px = v.virtual_w * 0.5 + app.title_player_x;
    let py = floor_y - 22.0 + app.title_player_y;
    draw_fluid_blob(px, py, 23.0, 1.0, 1.0, Form::Origin, app.title_facing, app.time, 0.0);
}

fn draw_portal_arch(cx: f32, floor_y: f32, col: Color, time: f32) {
    let glow = 4.0 + (time * 3.2).sin() * 2.5;
    circle(cx, floor_y - 48.0, 42.0 + glow, rgba(col.r, col.g, col.b, 90));
    rounded_rect(cx - 40.0, floor_y - 90.0, 80.0, 90.0, 0.9, col);
    rounded_rect(cx - 31.0, floor_y - 80.0, 62.0, 80.0, 0.9, lerp_color(col, rgb(32, 42, 58), 0.25));
}

/// Pure-graphic 6-stage constellation selector (zero text).
fn draw_stage_select(app: &App, v: Viewport) {
    let pal = stage_palette(StageTheme::BreezeMeadow, 1.0);
    draw_sky_gradient(v, pal.sky_top, pal.sky_bot);
    for i in 0..4 {
        draw_cloud((i as f32 * 210.0 + app.time * 12.0) % (v.virtual_w + 160.0) - 80.0, 56.0 + (i % 2) as f32 * 36.0, 0.9);
    }

    // Winding path connecting 6 stage orbs
    let mut pts = [(0.0f32, 0.0f32); 6];
    let margin = v.virtual_w * 0.13;
    let span = v.virtual_w - margin * 2.0;
    for i in 0..6 {
        let x = margin + span * (i as f32 / 5.0);
        let y = 240.0 + if i % 2 == 0 { -52.0 } else { 52.0 };
        pts[i] = (x, y);
    }
    for i in 0..5 {
        let unlocked = i < app.save.unlocked_stage;
        let col = if unlocked { rgb(255, 232, 112) } else { rgba(255, 255, 255, 130) };
        line_ex(pts[i].0, pts[i].1, pts[i + 1].0, pts[i + 1].1, 8.0, col);
    }

    let orb_colors = [
        rgb(46, 196, 241),  // Stage 1 Water
        rgb(138, 232, 200), // Stage 2 Wind
        rgb(255, 96, 52),   // Stage 3 Fire
        rgb(196, 122, 68),  // Stage 4 Earth
        rgb(230, 174, 62),  // Stage 5 Workshop
        rgb(255, 112, 178), // Stage 6 Rainbow
    ];

    for i in 0..6 {
        let (x, y) = pts[i];
        let unlocked = i <= app.save.unlocked_stage;
        let selected = i == app.stage_cursor;
        let cleared = app.save.is_cleared(i);
        let r = if selected { 42.0 + (app.time * 5.0).sin() * 3.0 } else { 34.0 };

        if selected {
            circle(x, y, r + 10.0, rgba(255, 255, 255, 210));
        }
        let fill = if unlocked { orb_colors[i] } else { rgb(176, 186, 198) };
        circle(x, y, r, fill);
        circle(x - r * 0.28, y - r * 0.28, r * 0.24, rgba(255, 255, 255, 140));

        // Draw stage emblem inside each orb (zero numbers/text!)
        match i {
            0 => draw_element_icon(x, y, r * 0.56, Element::Water, unlocked),
            1 => draw_element_icon(x, y, r * 0.56, Element::Wind, unlocked),
            2 => draw_element_icon(x, y, r * 0.56, Element::Fire, unlocked),
            3 => draw_element_icon(x, y, r * 0.56, Element::Earth, unlocked),
            4 => draw_shape_icon(x, y, r * 0.56, ShapeKind::Gear, rgb(255, 255, 255)),
            _ => {
                // Rainbow crown star
                for k in 0..4 {
                    let a = k as f32 * TAU * 0.25 + app.time;
                    circle(x + a.cos() * 12.0, y + a.sin() * 12.0, 7.0, element_color(Element::ALL[k]));
                }
                circle(x, y, 8.0, rgb(255, 255, 255));
            }
        }

        // Golden checkmark crown if cleared
        if cleared {
            circle(x + r * 0.65, y - r * 0.65, 11.0, rgb(255, 217, 61));
            line_ex(x + r * 0.65 - 4.0, y - r * 0.65, x + r * 0.65 - 1.0, y - r * 0.65 + 4.0, 2.5, rgb(60, 42, 20));
            line_ex(x + r * 0.65 - 1.0, y - r * 0.65 + 4.0, x + r * 0.65 + 5.0, y - r * 0.65 - 4.0, 2.5, rgb(60, 42, 20));
        }

        // Cute mini protagonist bouncing above selected orb
        if selected {
            let bob = (app.time * 6.0).sin().abs() * 10.0;
            draw_fluid_blob(x, y - r - 24.0 - bob, 16.0, 1.0, 1.0, Form::Origin, 1.0, app.time, 0.0);
        }
    }

    // Bottom play icon pill
    let bx = v.virtual_w * 0.5;
    let by = 415.0;
    rounded_rect(bx - 42.0, by - 24.0, 84.0, 48.0, 0.9, rgb(76, 208, 112));
    draw_play_icon(bx + 2.0, by, 16.0, rgb(255, 255, 255));
}

/// Draw the live world for Playing screen (and screenshots).
pub fn draw_world(w: &World, v: Viewport) {
    let pal = stage_palette(w.level.theme, w.color_restore);
    draw_sky_gradient(v, pal.sky_top, pal.sky_bot);

    // Rainbow aurora ribbon in Stage 6 as cores are purified
    if w.level.index == 5 && w.color_restore > 0.05 {
        let bands = [
            rgb(255, 92, 92),
            rgb(255, 186, 66),
            rgb(122, 224, 96),
            rgb(46, 196, 241),
            rgb(168, 116, 255),
        ];
        for (k, c) in bands.iter().enumerate() {
            let y = 34.0 + k as f32 * 14.0 + (w.time * 1.4 + k as f32).sin() * 6.0;
            let alpha = (w.color_restore * 155.0) as u8;
            rounded_rect(-10.0, y, v.virtual_w + 20.0, 12.0, 0.5, rgba(c.r, c.g, c.b, alpha));
        }
    }

    // Parallax Layer 1: Clouds & Far Hills
    for i in 0..5 {
        let cx = ((i as f32 * 260.0 - w.cam_x * 0.16 + w.time * 8.0).rem_euclid(v.virtual_w + 220.0)) - 110.0;
        let cy = 54.0 + (i as f32 * 23.0) % 58.0;
        draw_cloud(cx, cy, 0.85);
    }
    for i in 0..7 {
        let hx = i as f32 * 240.0 - (w.cam_x * 0.25) % 240.0;
        circle(hx, 455.0, 150.0 + (i % 2) as f32 * 35.0, pal.hill_far);
    }
    for i in 0..7 {
        let hx = i as f32 * 210.0 - (w.cam_x * 0.42) % 210.0 + 60.0;
        circle(hx, 480.0, 130.0 + (i % 3) as f32 * 22.0, pal.hill_near);
    }

    // World-space camera offset + subtle juice shake
    let sx = if w.shake > 0.0 { (w.time * 52.0).sin() * w.shake * 8.0 } else { 0.0 };
    let sy = if w.shake > 0.0 { (w.time * 63.0).cos() * w.shake * 6.0 } else { 0.0 };
    let ox = -w.cam_x + sx;
    let oy = -w.cam_y + sy;

    // 1. Background Animated Murals (Wordless Tutorials!)
    for m in &w.level.murals {
        draw_mural(m.x + ox, m.y + oy, m.kind, w.time);
    }

    // 2. Wind Zones (flowing ribbons + spinning blossoms)
    for wz in &w.level.wind_zones {
        draw_wind_zone(wz, ox, oy, w.time);
    }

    // 3. Waterfalls
    for wf in &w.level.waterfalls {
        draw_waterfall(wf, ox, oy, w.time);
    }

    // 4. Platforms
    for p in &w.level.platforms {
        draw_platform(p, ox, oy, &pal);
    }

    // 5. Transparent Glass Pipes
    for pipe in &w.level.pipes {
        draw_pipe(pipe, ox, oy, w.time);
    }

    // 6. Shape Molds
    for mold in &w.level.molds {
        draw_mold(mold, ox, oy, w.time);
    }

    // 7. Switches & Gates
    for sw in &w.level.switches {
        draw_switch(sw, ox, oy, w.time);
    }
    for g in &w.level.gates {
        draw_gate(g, ox, oy);
    }

    // 8. Thorns & Embers
    for t in &w.level.thorns {
        draw_thorn(t, ox, oy, w.time);
    }
    for e in &w.level.embers {
        if e.active {
            draw_ember(e, ox, oy, w.time);
        }
    }

    // 9. Element Shrines
    for sh in &w.level.shrines {
        if !sh.collected {
            draw_shrine(sh, ox, oy, w.time);
        }
    }

    // 10. Placed Mud / Ceramic Shapes
    for ps in &w.placed_shapes {
        draw_placed_shape(ps, ox, oy, w.time);
    }

    // 11. Goal Wreath / Rainbow Fountain
    draw_goal(w, ox, oy);

    // 12. Stage 6 Boss & Rising Gray Ooze
    if let Some(ref boss) = w.level.boss {
        draw_boss(boss, ox, oy, w.time);
    }

    // 13. NPCs + Expressive Thought Bubbles
    for npc in &w.level.npcs {
        draw_npc(npc, ox, oy, w.time);
    }

    // 14. Player Soft-Body Fluid Protagonist!
    draw_fluid_blob(
        w.player.x + ox,
        w.player.y + oy,
        w.player.radius,
        w.player.squash_x,
        w.player.squash_y,
        w.player.form,
        w.player.facing,
        w.time,
        w.player.form_flash,
    );

    // Floating shape silhouette above player when cycling / learning a shape
    if w.player.shape_banner_timer > 0.0 {
        if let Some(shape) = w.player.selected_shape {
            let alpha = (w.player.shape_banner_timer.min(0.6) / 0.6 * 235.0) as u8;
            let bx = w.player.x + ox;
            let by = w.player.y + oy - w.player.radius - 38.0;
            circle(bx, by, 22.0, rgba(255, 255, 255, alpha));
            let col = if w.player.form == Form::Ceramic {
                rgb(217, 83, 56)
            } else {
                rgb(138, 90, 59)
            };
            draw_shape_icon(bx, by, 14.0, shape, col);
        }
    }

    // Celebration halo when learning a new element
    if w.player.learn_celebration > 0.0 {
        let t = 1.0 - (w.player.learn_celebration / 1.8).clamp(0.0, 1.0);
        let r = 28.0 + t * 48.0;
        let a = ((1.0 - t) * 200.0) as u8;
        circle_ring(w.player.x + ox, w.player.y + oy, r - 4.0, r, rgba(255, 240, 130, a));
    }

    // 15. Particles
    for p in &w.particles {
        let a = ((p.life / p.max_life).clamp(0.0, 1.0) * 235.0) as u8;
        let c = match p.kind {
            ParticleKind::Water => rgba(64, 212, 255, a),
            ParticleKind::Wind => rgba(220, 255, 242, a),
            ParticleKind::Fire => rgba(255, 118, 44, a),
            ParticleKind::Blaze => rgba(255, 232, 92, a),
            ParticleKind::Earth => rgba(184, 115, 68, a),
            ParticleKind::Mud => rgba(138, 90, 59, a),
            ParticleKind::Ceramic => rgba(255, 176, 112, a),
            ParticleKind::Smoke => rgba(235, 240, 248, a),
            ParticleKind::Sparkle => rgba(255, 242, 128, a),
            ParticleKind::Rainbow => {
                let hue = ((p.x + p.y + w.time * 120.0) as usize) % 4;
                let ec = element_color(Element::ALL[hue]);
                rgba(ec.r, ec.g, ec.b, a)
            }
        };
        circle(p.x + ox, p.y + oy, p.size * (0.4 + 0.6 * (p.life / p.max_life)), c);
    }
}

fn draw_cloud(cx: f32, cy: f32, s: f32) {
    let col = rgba(255, 255, 255, 215);
    circle(cx - 22.0 * s, cy + 4.0 * s, 18.0 * s, col);
    circle(cx, cy - 6.0 * s, 24.0 * s, col);
    circle(cx + 24.0 * s, cy + 4.0 * s, 18.0 * s, col);
    rounded_rect(cx - 26.0 * s, cy + 2.0 * s, 52.0 * s, 18.0 * s, 0.8, col);
}

fn draw_platform(p: &Platform, ox: f32, oy: f32, pal: &Palette) {
    let x = p.rect.x + ox;
    let y = p.rect.y + oy;
    let w = p.rect.w;
    let h = p.rect.h;
    let (top, body) = match p.style {
        PlatformStyle::Grass => (pal.ground_top, pal.ground_body),
        PlatformStyle::Stone => (rgb(164, 172, 186), rgb(118, 126, 142)),
        PlatformStyle::Clay => (rgb(232, 154, 92), rgb(176, 94, 59)),
        PlatformStyle::Metal => (rgb(230, 176, 74), rgb(78, 102, 132)),
        PlatformStyle::Rainbow => (pal.ground_top, pal.ground_body),
    };
    rounded_rect(x, y, w, h, if h < 30.0 { 0.6 } else { 0.14 }, body);
    let cap_h = h.min(18.0);
    rounded_rect(x, y, w, cap_h, if h < 30.0 { 0.6 } else { 0.25 }, top);
    // Subtle decorative pebbles / rivets
    if w >= 90.0 && h >= 40.0 {
        let step = 74.0;
        let mut gx = x + 28.0;
        while gx < x + w - 24.0 {
            circle(gx, y + 32.0, 5.0, rgba(255, 255, 255, 45));
            gx += step;
        }
    }
}

fn draw_pipe(pipe: &Pipe, ox: f32, oy: f32, time: f32) {
    let x = pipe.rect.x + ox;
    let y = pipe.rect.y + oy;
    let w = pipe.rect.w;
    let h = pipe.rect.h;
    rounded_rect(x, y, w, h, 0.35, rgba(46, 196, 241, 78));
    rounded_rect_lines(x, y, w, h, 0.35, 3.0, rgba(220, 248, 255, 210));
    // Animated flowing water droplets showing pipe direction
    let horiz = w >= h;
    let count = if horiz { (w / 46.0).max(2.0) as i32 } else { (h / 40.0).max(2.0) as i32 };
    for i in 0..count {
        let phase = (time * 1.4 + i as f32 / count as f32) % 1.0;
        let (dx, dy) = if horiz {
            let dir = if pipe.flow.0 >= 0.0 { phase } else { 1.0 - phase };
            (x + 12.0 + dir * (w - 24.0), y + h * 0.5)
        } else {
            let dir = if pipe.flow.1 <= 0.0 { 1.0 - phase } else { phase };
            (x + w * 0.5, y + 12.0 + dir * (h - 24.0))
        };
        circle(dx, dy, 4.5, rgba(255, 255, 255, 200));
    }
}

fn draw_wind_zone(wz: &WindZone, ox: f32, oy: f32, time: f32) {
    let x = wz.rect.x + ox;
    let y = wz.rect.y + oy;
    let w = wz.rect.w;
    let h = wz.rect.h;
    if !wz.active {
        // Inactive windmill silhouette at bottom
        let cx = x + w * 0.5;
        let cy = y + h - 18.0;
        circle(cx, cy, 12.0, rgba(190, 200, 210, 140));
        return;
    }
    rounded_rect(x, y, w, h, 0.25, rgba(200, 255, 240, 42));
    for i in 0..5 {
        let phase = (time * 1.3 + i as f32 * 0.21) % 1.0;
        let sx = x + ((i as f32 + 0.5) / 5.0) * w + (time * 4.0 + i as f32).sin() * 8.0;
        let sy = y + h - phase * h;
        let len = 28.0;
        line_ex(sx, sy, sx + wz.force.0 * 0.05, sy - len, 3.0, rgba(255, 255, 255, 165));
    }
}

fn draw_waterfall(wf: &Waterfall, ox: f32, oy: f32, time: f32) {
    let x = wf.rect.x + ox;
    let y = wf.rect.y + oy;
    rounded_rect(x, y, wf.rect.w, wf.rect.h, 0.3, rgba(46, 196, 241, 130));
    for i in 0..6 {
        let p = (time * 2.2 + i as f32 * 0.17) % 1.0;
        let dy = y + p * wf.rect.h;
        let dx = x + 8.0 + ((i * 13) % (wf.rect.w as i32 - 14).max(4)) as f32;
        circle(dx, dy, 4.0, rgba(232, 252, 255, 210));
    }
    // Splash foam at bottom
    circle(x + wf.rect.w * 0.5, y + wf.rect.h - 4.0, 12.0 + (time * 8.0).sin() * 2.5, rgba(235, 252, 255, 190));
}

fn draw_thorn(t: &Thorn, ox: f32, oy: f32, time: f32) {
    if t.burned && t.burn_anim >= 1.0 {
        return;
    }
    let scale = 1.0 - t.burn_anim;
    let x = t.rect.x + ox;
    let y = t.rect.y + oy + t.rect.h * (1.0 - scale) * 0.5;
    let w = t.rect.w;
    let h = t.rect.h * scale;

    let col = if t.wet_giant { rgb(78, 44, 114) } else { rgb(116, 72, 48) };
    let spike = if t.wet_giant { rgb(120, 68, 166) } else { rgb(162, 104, 62) };
    rounded_rect(x + 8.0, y, w - 16.0, h, 0.3, col);
    // Sharp thorns (visual cue for obstacle!)
    let rows = (h / 24.0).max(2.0) as i32;
    for r in 0..rows {
        let sy = y + 12.0 + r as f32 * 24.0;
        tri((x - 6.0, sy), (x + 12.0, sy - 8.0), (x + 12.0, sy + 8.0), spike);
        tri((x + w + 6.0, sy + 6.0), (x + w - 12.0, sy - 2.0), (x + w - 12.0, sy + 14.0), spike);
    }
    // Wet giant brambles drip shimmering blue water droplets -> signals "Fire alone isn't enough!"
    if t.wet_giant && !t.burned {
        for i in 0..4 {
            let p = (time * 1.1 + i as f32 * 0.27) % 1.0;
            let dx = x + 14.0 + i as f32 * ((w - 28.0) / 3.0);
            let dy = y + 14.0 + p * (h - 24.0);
            circle(dx, dy, 4.2, rgb(76, 214, 255));
        }
    }
}

fn draw_ember(e: &Ember, ox: f32, oy: f32, time: f32) {
    let x = e.rect.x + ox;
    let y = e.rect.y + oy;
    let count = (e.rect.w / 22.0).max(3.0) as i32;
    for i in 0..count {
        let fx = x + 10.0 + i as f32 * (e.rect.w - 20.0) / (count - 1).max(1) as f32;
        let flick = (time * 14.0 + i as f32 * 2.1).sin() * 4.0;
        circle(fx, y + e.rect.h - 7.0, 8.0, rgb(255, 86, 36));
        tri(
            (fx, y - 4.0 + flick),
            (fx - 7.0, y + e.rect.h - 6.0),
            (fx + 7.0, y + e.rect.h - 6.0),
            rgb(255, 198, 56),
        );
    }
}

fn draw_shrine(sh: &Shrine, ox: f32, oy: f32, time: f32) {
    let x = sh.x + ox;
    let y = sh.y + oy + (time * 3.2).sin() * 6.0;
    let col = element_color(sh.element);
    let halo = 32.0 + (time * 4.0).sin() * 5.0;
    circle(x, y, halo, rgba(col.r, col.g, col.b, 70));
    circle(x, y, 25.0, rgb(255, 255, 255));
    draw_element_icon(x, y, 18.0, sh.element, true);
}

fn draw_mold(m: &Mold, ox: f32, oy: f32, time: f32) {
    let x = m.rect.x + ox;
    let y = m.rect.y + oy;
    let pulse = (time * 3.5).sin() * 0.5 + 0.5;
    let bg = if m.learned {
        rgba(255, 232, 136, 95)
    } else {
        rgba(120, 84, 58, (90.0 + pulse * 55.0) as u8)
    };
    rounded_rect(x, y, m.rect.w, m.rect.h, 0.25, bg);
    rounded_rect_lines(
        x,
        y,
        m.rect.w,
        m.rect.h,
        0.25,
        3.0,
        if m.learned { rgb(255, 217, 61) } else { rgba(255, 240, 210, 210) },
    );
    let icon_col = if m.learned {
        rgb(255, 217, 61)
    } else {
        lerp_color(rgba(255, 245, 230, 175), rgb(138, 90, 59), m.fill_progress)
    };
    draw_shape_icon(x + m.rect.w * 0.5, y + m.rect.h * 0.5, m.rect.h.min(m.rect.w) * 0.36, m.shape, icon_col);
}

fn draw_switch(sw: &Switch, ox: f32, oy: f32, time: f32) {
    let cx = sw.rect.cx() + ox;
    let cy = sw.rect.cy() + oy;
    match sw.kind {
        SwitchKind::WaterWheel => {
            let rot = if sw.activated { time * 4.5 } else { 0.2 };
            let col = if sw.activated { rgb(46, 196, 241) } else { rgb(172, 146, 112) };
            circle_ring(cx, cy, 14.0, 22.0, col);
            for k in 0..6 {
                let a = rot + k as f32 * TAU / 6.0;
                line_ex(cx, cy, cx + a.cos() * 24.0, cy + a.sin() * 24.0, 4.5, col);
            }
            circle(cx, cy, 7.0, rgb(255, 255, 255));
        }
        SwitchKind::Lantern => {
            let col = if sw.activated { rgb(255, 196, 54) } else { rgb(104, 110, 126) };
            if sw.activated {
                circle(cx, cy, 30.0 + (time * 6.0).sin() * 4.0, rgba(255, 180, 56, 85));
            }
            rounded_rect(sw.rect.x + ox + 4.0, sw.rect.y + oy + 4.0, sw.rect.w - 8.0, sw.rect.h - 8.0, 0.45, col);
            draw_element_icon(cx, cy, 12.0, Element::Fire, sw.activated);
        }
        SwitchKind::HeavyPlate => {
            let dip = if sw.activated { 6.0 } else { 0.0 };
            let col = if sw.activated { rgb(122, 217, 87) } else { rgb(217, 83, 56) };
            rounded_rect(sw.rect.x + ox, sw.rect.y + oy + dip, sw.rect.w, sw.rect.h - dip * 0.5, 0.4, col);
        }
        SwitchKind::GearSocket => {
            let col = if sw.activated { rgb(255, 217, 61) } else { rgba(255, 232, 180, 165) };
            circle_ring(cx, cy, 24.0, 31.0, col);
            if sw.activated {
                draw_shape_icon(cx, cy, 28.0, ShapeKind::Gear, rgb(217, 83, 56));
            } else {
                // Dotted socket outline hinting a Ceramic Gear belongs here
                draw_shape_icon(cx, cy, 24.0, ShapeKind::Gear, rgba(220, 180, 140, 95));
            }
        }
        SwitchKind::BoulderPlug => {
            if !sw.activated {
                circle(cx, cy, 22.0, rgb(138, 134, 146));
                circle(cx - 6.0, cy - 6.0, 6.0, rgba(255, 255, 255, 90));
                draw_element_icon(cx, cy, 11.0, Element::Water, true);
            }
        }
    }
}

fn draw_gate(g: &Gate, ox: f32, oy: f32) {
    if g.open_ratio >= 0.99 {
        return;
    }
    let h = g.rect.h * (1.0 - g.open_ratio);
    rounded_rect(g.rect.x + ox, g.rect.y + oy, g.rect.w, h, 0.25, rgb(114, 122, 138));
    rounded_rect(g.rect.x + ox + 6.0, g.rect.y + oy + 8.0, g.rect.w - 12.0, (h - 16.0).max(4.0), 0.3, rgb(156, 166, 182));
}

fn draw_placed_shape(ps: &PlacedShape, ox: f32, oy: f32, time: f32) {
    let base = if ps.ceramic { rgb(217, 83, 56) } else { rgb(138, 90, 59) };
    let hi = if ps.ceramic { rgb(255, 234, 196) } else { rgb(188, 140, 102) };
    if ps.collapsed {
        // Comedic flattened pancake wobble
        let b = ps.bounds();
        rounded_rect(b.x + ox, ps.y + oy - 8.0, b.w, 10.0, 0.8, rgba(138, 90, 59, 180));
        return;
    }

    let wobble = if ps.ceramic { 0.0 } else { (time * 7.0).sin() * (1.0 - ps.health) * 3.0 };
    if ps.kind == ShapeKind::Gear {
        let cx = ps.x + ox;
        let cy = ps.y + oy - 34.0;
        draw_shape_icon(cx, cy, 32.0, ShapeKind::Gear, base);
        if ps.ceramic {
            circle(cx - 9.0, cy - 9.0, 6.0, hi);
        }
    } else {
        for r in ps.step_rects() {
            rounded_rect(r.x + ox + wobble, r.y + oy, r.w, r.h, 0.35, base);
            // Ceramic gleams brightly (waterproof & rock-hard!)
            if ps.ceramic {
                rounded_rect(r.x + ox + 6.0, r.y + oy + 4.0, (r.w - 12.0).max(8.0), 5.0, 0.8, hi);
            }
        }
    }
    if ps.bake_flash > 0.0 {
        let b = ps.bounds();
        let a = (ps.bake_flash * 220.0) as u8;
        rounded_rect(b.x + ox - 4.0, b.y + oy - 4.0, b.w + 8.0, b.h + 8.0, 0.35, rgba(255, 236, 160, a));
    }
}

fn draw_goal(w: &World, ox: f32, oy: f32) {
    let g = w.level.goal;
    let cx = g.cx() + ox;
    let cy = g.cy() + oy;
    let locked = w.level.boss.as_ref().is_some_and(|b| !b.defeated);
    let r = 42.0 + (w.time * 3.0).sin() * 3.5;

    if locked {
        circle_ring(cx, cy, r - 8.0, r, rgba(150, 156, 170, 160));
        return;
    }

    // LocoRoco joyful flower/rainbow wreath goal
    for k in 0..8 {
        let ang = w.time * 0.9 + k as f32 * TAU / 8.0;
        let c = element_color(Element::ALL[k % 4]);
        circle(cx + ang.cos() * (r - 6.0), cy + ang.sin() * (r - 6.0), 11.0, c);
    }
    circle(cx, cy, r - 12.0, rgba(255, 255, 255, 220));
    draw_play_icon(cx + 3.0, cy, 16.0, rgb(76, 208, 112));
}

fn draw_boss(boss: &Boss, ox: f32, oy: f32, time: f32) {
    // Rising gray ooze tide at bottom of early gauntlet
    if !boss.defeated && boss.ooze_y < 548.0 {
        rounded_rect(-20.0, boss.ooze_y + oy, 1340.0, 200.0, 0.0, rgba(64, 68, 82, 210));
        for i in 0..16 {
            let bx = i as f32 * 84.0 + ox + (time * 32.0) % 84.0;
            circle(bx, boss.ooze_y + oy, 18.0 + (time * 4.0 + i as f32).sin() * 4.0, rgba(84, 88, 106, 210));
        }
    }

    let bx = boss.x + ox;
    let by = boss.y + oy + (time * 2.4).sin() * 8.0;
    if !boss.defeated {
        let t = boss.purified_count() as f32 / 4.0;
        let body = lerp_color(rgb(72, 74, 92), rgb(255, 214, 152), t * 0.75);
        // Chunky grumpy storm blob body
        circle(bx, by, 72.0, body);
        circle(bx - 48.0, by + 22.0, 38.0, body);
        circle(bx + 48.0, by + 22.0, 38.0, body);
        let mood = if t < 0.75 { FaceMood::Fierce } else { FaceMood::Scared };
        draw_face(bx, by - 4.0, 2.2, (time * 1.6).sin(), mood);
    }

    // 4 Elemental Purification Cores orbiting the arena
    for core in &boss.cores {
        let cx = core.x + ox;
        let cy = core.y + oy + (time * 3.0 + core.x * 0.02).sin() * 6.0;
        let ec = element_color(core.element);
        if core.purified {
            circle(cx, cy, 32.0, rgba(ec.r, ec.g, ec.b, 90));
            circle(cx, cy, 22.0, ec);
            circle(cx - 6.0, cy - 6.0, 6.0, rgba(255, 255, 255, 200));
        } else {
            circle(cx, cy, 28.0 + (time * 5.0).sin() * 3.0, rgba(66, 70, 86, 215));
            circle_ring(cx, cy, 22.0, 27.0, ec);
            draw_element_icon(cx, cy, 15.0, core.element, true);
        }
        if core.flash > 0.0 {
            circle_ring(cx, cy, 26.0 + (1.0 - core.flash) * 40.0, 34.0 + (1.0 - core.flash) * 40.0, rgba(255, 255, 255, (core.flash * 220.0) as u8));
        }
    }
}

fn draw_npc(npc: &Npc, ox: f32, oy: f32, time: f32) {
    let hop = if npc.rescued { (npc.bounce_phase).sin().abs() * 12.0 } else { (npc.bounce_phase).sin().abs() * 3.5 };
    let x = npc.x + ox;
    let y = npc.y + oy - hop;
    let r = npc.radius;

    match npc.kind {
        NpcKind::Sprout => {
            // Little green bean with leaf sprout on head and tiny legs
            circle(x, y, r, rgb(124, 218, 86));
            circle(x - 5.0, y - r - 3.0, 6.0, rgb(88, 196, 72));
            circle(x + 5.0, y - r - 4.0, 5.0, rgb(146, 232, 92));
            line_ex(x - 5.0, y + r - 2.0, x - 6.0, y + r + 5.0, 3.0, rgb(52, 42, 48));
            line_ex(x + 5.0, y + r - 2.0, x + 6.0, y + r + 5.0, 3.0, rgb(52, 42, 48));
        }
        NpcKind::Tubby => {
            // Big chunky warm-yellow roller with heavy belly stripe
            circle(x, y, r, rgb(255, 194, 72));
            circle(x, y + 6.0, r * 0.65, rgb(255, 226, 146));
            circle(x - 14.0, y - 16.0, 7.0, rgb(242, 162, 54));
            circle(x + 14.0, y - 16.0, 7.0, rgb(242, 162, 54));
        }
        NpcKind::Puff => {
            // Fluffy white dandelion ball with cute petals
            for k in 0..8 {
                let a = time * 1.4 + k as f32 * TAU / 8.0;
                circle(x + a.cos() * (r * 0.65), y + a.sin() * (r * 0.65), r * 0.45, rgb(252, 250, 244));
            }
            circle(x, y, r * 0.82, rgb(255, 255, 255));
        }
        NpcKind::Artisan => {
            // Cheerful coral musician wearing a geometric yellow hat
            circle(x, y, r, rgb(255, 132, 148));
            tri((x, y - r - 14.0), (x - 13.0, y - r + 3.0), (x + 13.0, y - r + 3.0), rgb(255, 217, 61));
        }
    }

    let mood = if npc.stunned_timer > 0.0 {
        FaceMood::Stunned
    } else if npc.scared {
        FaceMood::Scared
    } else if npc.rescued {
        FaceMood::Excited
    } else {
        FaceMood::Happy
    };
    draw_face(x, y + 1.0, (r / 18.0).clamp(0.75, 1.25), 0.7, mood);

    // Expressive Wordless Thought Bubble!
    if npc.bubble_timer > 0.0 && npc.bubble_hint != HintIcon::None && !npc.rescued {
        let bx = x;
        let by = y - r - 38.0 + (time * 4.0).sin() * 3.0;
        circle(bx - 6.0, y - r - 12.0, 4.0, rgb(255, 255, 255));
        circle(bx - 2.0, y - r - 20.0, 5.5, rgb(255, 255, 255));
        rounded_rect(bx - 30.0, by - 18.0, 60.0, 36.0, 0.9, rgba(255, 255, 255, 238));
        match npc.bubble_hint {
            HintIcon::Extinguish => {
                draw_element_icon(bx - 12.0, by, 10.0, Element::Fire, true);
                line_ex(bx - 19.0, by - 7.0, bx - 5.0, by + 7.0, 2.5, rgb(255, 64, 64));
                draw_element_icon(bx + 12.0, by, 10.0, Element::Water, true);
            }
            HintIcon::MudStairs => {
                draw_shape_icon(bx, by, 13.0, ShapeKind::Stairs, rgb(138, 90, 59));
            }
            HintIcon::CeramicBridge => {
                draw_shape_icon(bx - 11.0, by, 11.0, ShapeKind::Bridge, rgb(217, 83, 56));
                draw_element_icon(bx + 14.0, by, 10.0, Element::Fire, true);
            }
            HintIcon::WindUp => {
                draw_element_icon(bx, by, 12.0, Element::Wind, true);
            }
            HintIcon::None => {}
        }
    }
}

/// Draw the LocoRoco-inspired squishy fluid protagonist with element silhouette, highlights, and face.
pub fn draw_fluid_blob(
    cx: f32,
    cy: f32,
    radius: f32,
    sx: f32,
    sy: f32,
    form: Form,
    facing: f32,
    time: f32,
    flash: f32,
) {
    let (body, hi) = form_colors(form);
    let rx = radius * sx;
    let ry = radius * sy;

    // Aura / special silhouette by form
    match form {
        Form::Blaze => {
            circle(cx, cy, radius * 1.48 + (time * 16.0).sin() * 3.0, rgba(255, 122, 28, 95));
            for k in 0..5 {
                let a = -std::f32::consts::FRAC_PI_2 + (k as f32 - 2.0) * 0.48 + (time * 14.0 + k as f32).sin() * 0.12;
                let tx = cx + a.cos() * (radius * 1.65);
                let ty = cy + a.sin() * (radius * 1.65);
                tri((tx, ty), (cx - radius * 0.55, cy), (cx + radius * 0.55, cy), rgb(255, 146, 36));
            }
        }
        Form::Fire => {
            for k in -1..=1 {
                let fk = k as f32;
                let flick = (time * 13.0 + fk * 2.0).sin() * 3.5;
                tri(
                    (cx + fk * radius * 0.48, cy - ry * 1.42 + flick),
                    (cx + fk * radius * 0.48 - radius * 0.42, cy - ry * 0.1),
                    (cx + fk * radius * 0.48 + radius * 0.42, cy - ry * 0.1),
                    body,
                );
            }
        }
        Form::Wind | Form::Bubble => {
            circle(cx, cy, radius * 1.24, rgba(hi.r, hi.g, hi.b, 95));
            if form == Form::Bubble {
                circle_ring(cx, cy, radius * 1.12, radius * 1.26, rgba(255, 255, 255, 220));
            }
        }
        _ => {}
    }

    // Soft-body wavy blob contour using overlapping circles around perimeter for silky LocoRoco roundness
    let lobes = 10;
    for i in 0..lobes {
        let a = i as f32 * TAU / lobes as f32 + time * 1.8;
        let wob = 1.0 + (a * 3.0 + time * 5.0).sin() * if form == Form::Ceramic { 0.01 } else { 0.06 };
        let px = cx + a.cos() * rx * 0.42 * wob;
        let py = cy + a.sin() * ry * 0.42 * wob;
        circle(px, py, (rx.max(ry)) * 0.64, body);
    }
    circle(cx, cy, (rx + ry) * 0.45, body);

    // Form-specific tactile detail
    match form {
        Form::Water | Form::Bubble => {
            circle(cx - rx * 0.32, cy - ry * 0.34, radius * 0.24, rgba(255, 255, 255, 210));
        }
        Form::Ceramic => {
            // Gleaming glazed ceramic diagonal sheen
            line_ex(cx - rx * 0.45, cy - ry * 0.35, cx - rx * 0.12, cy - ry * 0.55, 4.0, hi);
            circle_ring(cx, cy, radius * 0.88, radius * 1.04, rgba(255, 228, 186, 175));
        }
        Form::Earth | Form::Mud => {
            circle(cx + rx * 0.35, cy + ry * 0.25, radius * 0.16, hi);
            circle(cx - rx * 0.42, cy + ry * 0.30, radius * 0.12, rgba(70, 42, 24, 110));
        }
        Form::Fire | Form::Blaze => {
            circle(cx, cy + ry * 0.15, radius * 0.52, hi);
        }
        _ => {
            circle(cx - rx * 0.3, cy - ry * 0.32, radius * 0.2, rgba(255, 255, 255, 170));
        }
    }

    if flash > 0.0 {
        circle(cx, cy, radius * (1.0 + flash * 0.5), rgba(255, 255, 255, (flash * 190.0) as u8));
    }

    let mood = match form {
        Form::Blaze => FaceMood::Excited,
        Form::Ceramic => FaceMood::Fierce,
        Form::Mud => FaceMood::Focused,
        _ => FaceMood::Happy,
    };
    draw_face(cx, cy + 1.0, (radius / 21.0).clamp(0.62, 1.2), facing, mood);
}

/// Animated 3-frame cave mural on background walls: teaches mechanics with ZERO text!
fn draw_mural(cx: f32, cy: f32, kind: MuralKind, time: f32) {
    let w = 136.0;
    let h = 62.0;
    rounded_rect(cx - w * 0.5, cy - h * 0.5, w, h, 0.28, rgba(255, 252, 242, 165));
    rounded_rect_lines(cx - w * 0.5, cy - h * 0.5, w, h, 0.28, 2.5, rgba(160, 146, 128, 125));

    let phase = (time * 1.4) % 1.0;
    let arrow_col = rgba(120, 108, 96, 180);
    // Small arrow connecting left icon -> right result
    draw_play_icon(cx, cy, 7.0, arrow_col);

    match kind {
        MuralKind::WaterPipe => {
            draw_element_icon(cx - 38.0, cy, 15.0, Element::Water, true);
            rounded_rect(cx + 18.0, cy - 10.0, 38.0, 20.0, 0.4, rgba(46, 196, 241, 130));
            circle(cx + 22.0 + phase * 28.0, cy, 6.0, rgb(46, 196, 241));
        }
        MuralKind::WindGlide => {
            draw_element_icon(cx - 38.0, cy, 15.0, Element::Wind, true);
            let y = cy + 14.0 - phase * 28.0;
            circle(cx + 36.0, y, 10.0, rgb(168, 242, 218));
        }
        MuralKind::WaterWindMill => {
            draw_element_icon(cx - 42.0, cy, 13.0, Element::Water, true);
            draw_element_icon(cx + 36.0, cy, 14.0, Element::Wind, true);
            circle_ring(cx, cy, 10.0, 14.0, rgb(46, 196, 241));
        }
        MuralKind::FireThorns => {
            draw_element_icon(cx - 38.0, cy, 15.0, Element::Fire, true);
            let s = 1.0 - phase * 0.7;
            rounded_rect(cx + 28.0, cy - 14.0 * s, 18.0, 28.0 * s, 0.3, rgb(124, 78, 52));
        }
        MuralKind::FireWindBlaze => {
            draw_element_icon(cx - 46.0, cy, 12.0, Element::Fire, true);
            line_ex(cx - 30.0, cy, cx - 22.0, cy, 2.5, arrow_col);
            line_ex(cx - 26.0, cy - 4.0, cx - 26.0, cy + 4.0, 2.5, arrow_col);
            draw_element_icon(cx - 12.0, cy, 11.0, Element::Wind, true);
            draw_element_icon(cx + 36.0, cy, 18.0 + phase * 4.0, Element::Fire, true);
        }
        MuralKind::WaterExtinguish => {
            draw_element_icon(cx - 38.0, cy, 14.0, Element::Water, true);
            draw_element_icon(cx + 36.0, cy, 13.0, Element::Fire, phase < 0.45);
        }
        MuralKind::MudStairs => {
            draw_element_icon(cx - 48.0, cy, 11.0, Element::Water, true);
            draw_element_icon(cx - 24.0, cy, 11.0, Element::Earth, true);
            draw_shape_icon(cx + 36.0, cy, 16.0, ShapeKind::Stairs, rgb(138, 90, 59));
        }
        MuralKind::CeramicBridge => {
            draw_shape_icon(cx - 44.0, cy, 13.0, ShapeKind::Bridge, rgb(138, 90, 59));
            draw_element_icon(cx - 16.0, cy, 11.0, Element::Fire, true);
            draw_shape_icon(cx + 36.0, cy, 16.0, ShapeKind::Bridge, rgb(217, 83, 56));
        }
        MuralKind::WorkshopGear => {
            draw_shape_icon(cx - 44.0, cy, 13.0, ShapeKind::Gear, rgb(138, 90, 59));
            draw_element_icon(cx - 16.0, cy, 11.0, Element::Fire, true);
            draw_shape_icon(cx + 36.0, cy, 16.0, ShapeKind::Gear, rgb(217, 83, 56));
        }
        MuralKind::FinalPurify => {
            for (k, e) in Element::ALL.into_iter().enumerate() {
                let x = cx - 44.0 + k as f32 * 28.0;
                draw_element_icon(x, cy, 11.0 + (phase * TAU + k as f32).sin() * 2.0, e, true);
            }
        }
    }
}

/// Pure-graphic HUD: Element badges (top-left), Learned shapes + Rescued NPC smiles (top-right).
fn draw_hud(w: &World, v: Viewport) {
    // Top-left: 4 element medallions
    let base_x = 32.0;
    let base_y = 32.0;
    rounded_rect(10.0, 10.0, 174.0, 44.0, 0.9, rgba(255, 255, 255, 195));
    for (i, e) in Element::ALL.into_iter().enumerate() {
        let cx = base_x + i as f32 * 40.0;
        let cy = base_y;
        let unlocked = w.player.has_element(e);
        let active = match w.player.form {
            Form::Water => e == Element::Water,
            Form::Wind => e == Element::Wind,
            Form::Fire => e == Element::Fire,
            Form::Earth => e == Element::Earth,
            Form::Blaze => e == Element::Fire || e == Element::Wind,
            Form::Mud => e == Element::Water || e == Element::Earth,
            Form::Ceramic => e == Element::Fire || e == Element::Earth,
            Form::Bubble => e == Element::Water || e == Element::Wind,
            Form::Steam => e == Element::Water || e == Element::Fire,
            Form::Origin => false,
        };
        if active {
            circle(cx, cy, 17.0, rgba(255, 224, 92, 220));
        }
        circle(cx, cy, 14.0, if unlocked { rgb(255, 255, 255) } else { rgba(220, 226, 234, 150) });
        draw_element_icon(cx, cy, 10.5, e, unlocked);
    }

    // Top-right: Rescued NPC smile badges + Learned shape pills
    let mut rx = v.virtual_w - 28.0;
    for npc in w.level.npcs.iter().rev() {
        let bg = if npc.rescued { rgb(255, 226, 98) } else { rgba(255, 255, 255, 160) };
        circle(rx, 30.0, 14.0, bg);
        if npc.rescued {
            draw_face(rx, 31.0, 0.55, 0.0, FaceMood::Excited);
        } else {
            circle(rx, 30.0, 6.0, rgba(160, 170, 184, 180));
        }
        rx -= 34.0;
    }

    // Below NPC row: Learned shapes bar (only shown once at least 1 shape is learned)
    if w.player.unlocked_shapes != 0 {
        let mut sx = v.virtual_w - 28.0;
        for shape in ShapeKind::ALL.into_iter().rev() {
            if !w.player.has_shape(shape) {
                continue;
            }
            let sel = w.player.selected_shape == Some(shape);
            circle(sx, 66.0, if sel { 16.0 } else { 13.0 }, if sel { rgb(255, 217, 61) } else { rgba(255, 255, 255, 190) });
            let col = if w.player.form == Form::Ceramic { rgb(217, 83, 56) } else { rgb(138, 90, 59) };
            draw_shape_icon(sx, 66.0, 9.5, shape, col);
            sx -= 34.0;
        }
    }

    // Bottom-center tiny stage progress dots (6 dots)
    let dot_start = v.virtual_w * 0.5 - 45.0;
    for i in 0..6 {
        let cur = i == w.level.index;
        circle(
            dot_start + i as f32 * 18.0,
            v.virtual_h - 14.0,
            if cur { 5.5 } else { 3.5 },
            if cur { rgb(255, 255, 255) } else { rgba(255, 255, 255, 130) },
        );
    }
}

/// Pure-graphic Pause menu (Resume `▶`, Restart `↺`, Stage Select `●●●`, Sound `🔊`).
fn draw_pause_overlay(app: &App, v: Viewport) {
    rounded_rect(0.0, 0.0, v.virtual_w, v.virtual_h, 0.0, rgba(24, 30, 44, 125));
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.5;
    rounded_rect(cx - 170.0, cy - 62.0, 340.0, 124.0, 0.4, rgba(255, 252, 244, 245));
    for i in 0..4 {
        let bx = cx - 114.0 + i as f32 * 76.0;
        let sel = i == app.pause_cursor;
        let bg = if sel { rgb(255, 217, 61) } else { rgb(232, 236, 242) };
        circle(bx, cy, if sel { 31.0 } else { 26.0 }, bg);
        let fg = rgb(44, 48, 62);
        match i {
            0 => draw_play_icon(bx + 2.0, cy, 14.0, fg),
            1 => draw_restart_icon(bx, cy, 15.0, fg),
            2 => draw_stages_icon(bx, cy, 15.0, fg),
            _ => draw_sound_icon(bx, cy, 14.0, app.save.muted, fg),
        }
    }
}

/// Joyful wordless Stage Clear celebration banner.
fn draw_clear_overlay(w: &World, v: Viewport) {
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.42;
    let pop = (w.clear_timer * 3.5).min(1.0);
    rounded_rect(cx - 145.0 * pop, cy - 64.0 * pop, 290.0 * pop, 128.0 * pop, 0.45, rgba(255, 253, 244, 242));
    if pop > 0.7 {
        // Rescued chorus faces dancing across the card
        let n = w.level.npcs.len().max(1);
        for (i, npc) in w.level.npcs.iter().enumerate() {
            let nx = cx - ((n - 1) as f32 * 26.0) + i as f32 * 52.0;
            let hop = (w.time * 7.0 + i as f32).sin().abs() * 8.0;
            let col = if npc.rescued { rgb(255, 217, 61) } else { rgb(206, 212, 222) };
            circle(nx, cy - 18.0 - hop, 17.0, col);
            draw_face(nx, cy - 17.0 - hop, 0.72, 0.0, if npc.rescued { FaceMood::Excited } else { FaceMood::Happy });
        }
        // Green Continue `▶` button pulsing below
        let pulse = 1.0 + (w.time * 5.0).sin() * 0.08;
        circle(cx, cy + 32.0, 22.0 * pulse, rgb(76, 208, 112));
        draw_play_icon(cx + 2.0, cy + 32.0, 12.0, rgb(255, 255, 255));
    }
}

/// Full-bleed 512x512 Store Icon: vibrant 4-quadrant elemental spiral with joyful fluid hero in center.
fn draw_store_icon(v: Viewport, time: f32) {
    unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
    let w = v.virtual_w;
    let h = v.virtual_h;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let half = w.min(h) * 0.5;

    // Opaque full-bleed sky background to all edges (no rounded corners / transparent margins!)
    unsafe {
        ffi::DrawRectangleGradientV(0, 0, w.ceil() as i32 + 2, h.ceil() as i32 + 2, rgb(46, 196, 241), rgb(96, 224, 184));
    }
    // Colorful radial petals for the 4 elements with crisp white elemental glyphs
    let petals = [
        (Element::Water, -0.78f32),
        (Element::Wind, 0.78),
        (Element::Fire, 2.35),
        (Element::Earth, -2.35),
    ];
    for (e, ang) in petals {
        let px = cx + ang.cos() * half * 0.62;
        let py = cy + ang.sin() * half * 0.62;
        circle(px, py, half * 0.45, element_color(e));
        let gx = cx + ang.cos() * half * 0.74;
        let gy = cy + ang.sin() * half * 0.74;
        draw_element_glyph_white(gx, gy, half * 0.17, e);
    }
    // Big adorable Origin fluid protagonist dead-center with soft ring glow
    circle(cx, cy, half * 0.52, rgba(255, 255, 255, 110));
    circle(cx, cy, half * 0.47, rgb(255, 253, 245));
    circle(cx - half * 0.14, cy - half * 0.16, half * 0.10, rgba(255, 255, 255, 235));
    draw_face(cx, cy + half * 0.03, half * 0.023, 0.12, FaceMood::Excited);
    unsafe { ffi::EndMode2D() };
    let _ = time;
}

/// Full-bleed 1920x1080 16:9 Store Cover: panoramic LocoRoco world with all 4 elemental forms & friends.
fn draw_store_cover(v: Viewport, time: f32) {
    unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
    let pal = stage_palette(StageTheme::DripCreek, 1.0);
    draw_sky_gradient(v, rgb(92, 206, 255), rgb(255, 242, 212));

    // Rainbow arch across the sky
    let rcx = v.virtual_w * 0.5;
    let rcy = 430.0;
    let bands = [
        rgb(255, 92, 68),
        rgb(255, 196, 62),
        rgb(122, 222, 92),
        rgb(46, 196, 241),
    ];
    for (k, c) in bands.iter().enumerate() {
        let r = 340.0 - k as f32 * 22.0;
        circle_ring(rcx, rcy, r - 20.0, r, rgba(c.r, c.g, c.b, 165));
    }

    draw_cloud(v.virtual_w * 0.16, 86.0, 1.3);
    draw_cloud(v.virtual_w * 0.84, 96.0, 1.2);
    circle(v.virtual_w * 0.18, 460.0, 230.0, pal.hill_far);
    circle(v.virtual_w * 0.82, 465.0, 245.0, rgb(238, 172, 118));
    circle(v.virtual_w * 0.5, 510.0, 290.0, pal.hill_near);

    // Foreground meadow & terracotta bridge
    rounded_rect(-10.0, 388.0, v.virtual_w + 20.0, 110.0, 0.0, rgb(122, 217, 87));
    rounded_rect(v.virtual_w * 0.34, 376.0, v.virtual_w * 0.32, 28.0, 0.7, rgb(217, 83, 56));
    rounded_rect(v.virtual_w * 0.36, 381.0, v.virtual_w * 0.28, 6.0, 0.8, rgb(255, 234, 196));

    // Four element companion blobs leaping playfully in an arc
    let hero_y = 230.0;
    draw_fluid_blob(rcx - 210.0, hero_y + 42.0, 42.0, 1.05, 0.95, Form::Water, 1.0, time, 0.0);
    draw_fluid_blob(rcx - 86.0, hero_y - 38.0, 44.0, 0.96, 1.06, Form::Wind, 0.8, time, 0.0);
    draw_fluid_blob(rcx + 86.0, hero_y - 34.0, 44.0, 1.04, 0.98, Form::Blaze, -0.8, time, 0.0);
    draw_fluid_blob(rcx + 210.0, hero_y + 42.0, 42.0, 1.08, 0.92, Form::Ceramic, -1.0, time, 0.0);

    // Center leaping Origin hero
    draw_fluid_blob(rcx, hero_y + 38.0, 56.0, 0.95, 1.08, Form::Origin, 0.0, time, 0.0);

    // Adorable NPCs cheering on the bridge below
    let sprout = Npc::new(NpcKind::Sprout, rcx - 95.0, 360.0, rcx);
    let tubby = Npc::new(NpcKind::Tubby, rcx, 351.0, rcx);
    let puff = Npc::new(NpcKind::Puff, rcx + 95.0, 355.0, rcx);
    draw_npc(&sprout, 0.0, 0.0, time);
    draw_npc(&tubby, 0.0, 0.0, time);
    draw_npc(&puff, 0.0, 0.0, time);

    unsafe { ffi::EndMode2D() };
}
