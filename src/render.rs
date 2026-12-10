//! Minimal greybox / mechanics-focused renderer for Elements (元素).
//! Zero decorative art and zero text — clean color-coded geometry and functional
//! icons to evaluate and playtest all 6 stages and elemental interactions directly.

use crate::app::{App, Screen};
use crate::gfx::*;
use crate::model::*;
use crate::world::World;
use raylib_sys as ffi;
use std::f32::consts::TAU;

pub fn draw_app(app: &App) {
    let v = viewport();
    unsafe {
        ffi::BeginDrawing();
    }
    match app.screen {
        Screen::Icon => draw_store_icon(v),
        Screen::Cover => draw_store_cover(v),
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
                    ffi::ClearBackground(pal.bg);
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

fn draw_grid(v: Viewport, cam_x: f32, pal: &Palette) {
    rect_fill(0.0, 0.0, v.virtual_w + 4.0, v.virtual_h + 4.0, pal.bg);
    let step = 48.0;
    let ox = -(cam_x % step);
    let mut x = ox;
    while x < v.virtual_w + step {
        line_ex(x, 0.0, x, v.virtual_h, 1.0, pal.grid);
        x += step;
    }
    let mut y = 0.0;
    while y < v.virtual_h + step {
        line_ex(0.0, y, v.virtual_w, y, 1.0, pal.grid);
        y += step;
    }
}

fn draw_title_playground(app: &App, v: Viewport) {
    let pal = stage_palette(StageTheme::DripCreek, 1.0);
    draw_grid(v, 0.0, &pal);

    let floor_y = 398.0;
    rect_fill(0.0, floor_y, v.virtual_w, 120.0, pal.solid);
    rect_fill(0.0, floor_y, v.virtual_w, 8.0, pal.solid_top);

    // 4-element diagram centered above playable floor
    let cx = v.virtual_w * 0.5;
    let cy = 152.0;
    circle_ring(cx, cy, 56.0, 59.0, rgb(198, 206, 218));
    for (i, e) in Element::ALL.into_iter().enumerate() {
        let a = app.time * 0.5 + i as f32 * TAU * 0.25;
        let ox = cx + a.cos() * 56.0;
        let oy = cy + a.sin() * 56.0;
        circle(ox, oy, 20.0, element_color(e));
        draw_element_glyph_white(ox, oy, 11.0, e);
    }

    // Left portal: Stage Select
    let lx = v.virtual_w * 0.18;
    rounded_rect(lx - 34.0, floor_y - 78.0, 68.0, 78.0, 0.25, rgb(88, 96, 108));
    draw_stages_icon(lx, floor_y - 40.0, 18.0, rgb(255, 255, 255));

    // Right portal: Start (`▶`)
    let rx = v.virtual_w * 0.82;
    rounded_rect(rx - 34.0, floor_y - 78.0, 68.0, 78.0, 0.25, rgb(36, 158, 235));
    draw_play_icon(rx + 2.0, floor_y - 40.0, 18.0, rgb(255, 255, 255));

    // Sound toggle node overhead
    let sx = v.virtual_w * 0.5;
    let sy = 290.0;
    circle(sx, sy, 22.0, rgb(88, 96, 108));
    draw_sound_icon(sx, sy, 12.0, app.save.muted, rgb(255, 255, 255));

    // Playable prototype orb
    let px = v.virtual_w * 0.5 + app.title_player_x;
    let py = floor_y - 22.0 + app.title_player_y;
    draw_fluid_blob(px, py, 22.0, 1.0, 1.0, Form::Origin, app.title_facing, 0.0);
}

fn draw_stage_select(app: &App, v: Viewport) {
    let pal = stage_palette(StageTheme::BreezeMeadow, 1.0);
    draw_grid(v, 0.0, &pal);

    let margin = v.virtual_w * 0.14;
    let span = v.virtual_w - margin * 2.0;
    for i in 0..5 {
        let x0 = margin + span * (i as f32 / 5.0);
        let x1 = margin + span * ((i + 1) as f32 / 5.0);
        let col = if i < app.save.unlocked_stage { rgb(36, 158, 235) } else { rgb(200, 206, 214) };
        line_ex(x0, 240.0, x1, 240.0, 5.0, col);
    }

    for i in 0..6 {
        let x = margin + span * (i as f32 / 5.0);
        let y = 240.0;
        let unlocked = i <= app.save.unlocked_stage;
        let selected = i == app.stage_cursor;
        let cleared = app.save.is_cleared(i);
        let r = if selected { 36.0 } else { 28.0 };
        if selected {
            circle_ring(x, y, r + 4.0, r + 8.0, rgb(36, 158, 235));
        }
        let col = if !unlocked {
            rgb(186, 192, 202)
        } else if i < 4 {
            element_color(Element::ALL[i])
        } else if i == 4 {
            rgb(112, 124, 142)
        } else {
            rgb(235, 72, 46)
        };
        circle(x, y, r, col);
        match i {
            0..=3 => draw_element_glyph_white(x, y, r * 0.55, Element::ALL[i]),
            4 => draw_shape_icon(x, y, r * 0.52, ShapeKind::Gear, rgb(255, 255, 255)),
            _ => draw_play_icon(x + 2.0, y, r * 0.45, rgb(255, 255, 255)),
        }
        if cleared {
            circle(x + r * 0.72, y - r * 0.72, 9.0, rgb(56, 198, 120));
        }
    }
}

pub fn draw_world(w: &World, v: Viewport) {
    let pal = stage_palette(w.level.theme, w.color_restore);
    draw_grid(v, w.cam_x, &pal);

    let ox = -w.cam_x;
    let oy = -w.cam_y;

    // 1. Wordless formula hints
    for m in &w.level.murals {
        draw_mural_diagram(m.x + ox, m.y + oy, m.kind, w.time);
    }

    // 2. Wind zones
    for wz in &w.level.wind_zones {
        let x = wz.rect.x + ox;
        let y = wz.rect.y + oy;
        if wz.active {
            rect_fill(x, y, wz.rect.w, wz.rect.h, rgba(56, 198, 162, 55));
            rounded_rect_lines(x, y, wz.rect.w, wz.rect.h, 0.05, 2.0, rgba(56, 198, 162, 160));
            for i in 0..3 {
                let p = (w.time * 1.4 + i as f32 * 0.33) % 1.0;
                let ax = x + (i as f32 + 0.5) * (wz.rect.w / 3.0);
                let ay = y + wz.rect.h - p * wz.rect.h;
                line_ex(ax, ay, ax, ay - 22.0, 2.5, rgb(56, 198, 162));
            }
        } else {
            rounded_rect_lines(x, y, wz.rect.w, wz.rect.h, 0.05, 1.5, rgba(160, 170, 184, 120));
        }
    }

    // 3. Waterfalls
    for wf in &w.level.waterfalls {
        rect_fill(wf.rect.x + ox, wf.rect.y + oy, wf.rect.w, wf.rect.h, rgba(36, 158, 235, 110));
    }

    // 4. Platforms
    for p in &w.level.platforms {
        let col = if p.one_way { pal.wall } else { pal.solid };
        rect_fill(p.rect.x + ox, p.rect.y + oy, p.rect.w, p.rect.h, col);
        rect_fill(p.rect.x + ox, p.rect.y + oy, p.rect.w, p.rect.h.min(6.0), pal.solid_top);
    }

    // 5. Narrow pipes (Water-only passable conduits)
    for pipe in &w.level.pipes {
        let x = pipe.rect.x + ox;
        let y = pipe.rect.y + oy;
        rect_fill(x, y, pipe.rect.w, pipe.rect.h, rgba(36, 158, 235, 65));
        rounded_rect_lines(x, y, pipe.rect.w, pipe.rect.h, 0.15, 2.0, rgb(36, 158, 235));
    }

    // 6. Shape Molds
    for m in &w.level.molds {
        let x = m.rect.x + ox;
        let y = m.rect.y + oy;
        let bg = if m.learned { rgba(56, 198, 120, 75) } else { rgba(158, 108, 64, 55) };
        rect_fill(x, y, m.rect.w, m.rect.h, bg);
        rounded_rect_lines(x, y, m.rect.w, m.rect.h, 0.1, 2.0, rgb(158, 108, 64));
        draw_shape_icon(x + m.rect.w * 0.5, y + m.rect.h * 0.5, m.rect.h.min(m.rect.w) * 0.35, m.shape, rgb(122, 82, 48));
    }

    // 7. Switches & Gates
    for sw in &w.level.switches {
        let cx = sw.rect.cx() + ox;
        let cy = sw.rect.cy() + oy;
        let col = if sw.activated { rgb(56, 198, 120) } else { rgb(235, 148, 36) };
        match sw.kind {
            SwitchKind::WaterWheel | SwitchKind::BoulderPlug => {
                if !sw.activated || sw.kind == SwitchKind::WaterWheel {
                    circle(cx, cy, 18.0, col);
                    draw_element_glyph_white(cx, cy, 10.0, Element::Water);
                }
            }
            SwitchKind::Lantern => {
                rect_fill(sw.rect.x + ox, sw.rect.y + oy, sw.rect.w, sw.rect.h, col);
                draw_element_glyph_white(cx, cy, 10.0, Element::Fire);
            }
            SwitchKind::HeavyPlate => {
                let dip = if sw.activated { 5.0 } else { 0.0 };
                rect_fill(sw.rect.x + ox, sw.rect.y + oy + dip, sw.rect.w, sw.rect.h - dip * 0.4, col);
            }
            SwitchKind::GearSocket => {
                circle_ring(cx, cy, 22.0, 28.0, col);
                draw_shape_icon(cx, cy, 20.0, ShapeKind::Gear, if sw.activated { rgb(206, 68, 48) } else { rgba(140, 148, 160, 130) });
            }
        }
    }
    for g in &w.level.gates {
        if g.open_ratio < 0.99 {
            rect_fill(g.rect.x + ox, g.rect.y + oy, g.rect.w, g.rect.h * (1.0 - g.open_ratio), rgb(64, 72, 84));
        }
    }

    // 8. Thorns (dry vs wet-giant) & Embers
    for t in &w.level.thorns {
        if !t.burned {
            let col = if t.wet_giant { rgb(112, 62, 164) } else { rgb(138, 78, 44) };
            rect_fill(t.rect.x + ox, t.rect.y + oy, t.rect.w, t.rect.h, col);
            if t.wet_giant {
                // Blue droplet markers denote wet bramble requiring Blaze (Fire+Wind)
                draw_element_glyph_white(t.rect.cx() + ox, t.rect.cy() + oy, 14.0, Element::Water);
            }
        }
    }
    for e in &w.level.embers {
        if e.active {
            rect_fill(e.rect.x + ox, e.rect.y + oy, e.rect.w, e.rect.h, rgba(235, 72, 46, 200));
        }
    }

    // 9. Element Shrines
    for sh in &w.level.shrines {
        if !sh.collected {
            let x = sh.x + ox;
            let y = sh.y + oy;
            circle(x, y, 22.0, element_color(sh.element));
            draw_element_glyph_white(x, y, 12.0, sh.element);
        }
    }

    // 10. Placed Shapes (Mud vs Ceramic)
    for ps in &w.placed_shapes {
        let col = if ps.ceramic { rgb(206, 68, 48) } else { rgb(122, 82, 48) };
        if ps.collapsed {
            let b = ps.bounds();
            rect_fill(b.x + ox, ps.y + oy - 6.0, b.w, 6.0, rgba(122, 82, 48, 160));
            continue;
        }
        if ps.kind == ShapeKind::Gear {
            draw_shape_icon(ps.x + ox, ps.y + oy - 34.0, 30.0, ShapeKind::Gear, col);
        } else {
            for r in ps.step_rects() {
                rect_fill(r.x + ox, r.y + oy, r.w, r.h, col);
                if ps.ceramic {
                    rounded_rect_lines(r.x + ox, r.y + oy, r.w, r.h, 0.05, 2.5, rgb(255, 224, 152));
                }
            }
        }
    }

    // 11. Goal Zone
    let g = w.level.goal;
    let locked = w.level.boss.as_ref().is_some_and(|b| !b.defeated);
    let gcol = if locked { rgb(156, 164, 176) } else { rgb(56, 198, 120) };
    rounded_rect_lines(g.x + ox, g.y + oy, g.w, g.h, 0.15, 3.0, gcol);
    draw_play_icon(g.cx() + ox + 2.0, g.cy() + oy, 16.0, gcol);

    // 12. Stage 6 Boss Cores & Rising Hazard
    if let Some(ref boss) = w.level.boss {
        if !boss.defeated && boss.ooze_y < 548.0 {
            rect_fill(-20.0, boss.ooze_y + oy, 1340.0, 200.0, rgba(54, 58, 68, 185));
        }
        if !boss.defeated {
            circle(boss.x + ox, boss.y + oy, 64.0, rgb(64, 68, 78));
        }
        for core in &boss.cores {
            let cx = core.x + ox;
            let cy = core.y + oy;
            let ec = element_color(core.element);
            if core.purified {
                circle(cx, cy, 22.0, ec);
            } else {
                circle(cx, cy, 24.0, rgb(54, 58, 68));
                circle_ring(cx, cy, 20.0, 25.0, ec);
                draw_element_glyph_white(cx, cy, 12.0, core.element);
            }
        }
    }

    // 13. NPCs (distinct geometric silhouettes by role)
    for npc in &w.level.npcs {
        draw_npc(npc, ox, oy);
    }

    // 14. Player
    draw_fluid_blob(
        w.player.x + ox,
        w.player.y + oy,
        w.player.radius,
        w.player.squash_x,
        w.player.squash_y,
        w.player.form,
        w.player.facing,
        w.player.form_flash,
    );

    // Selected shape indicator above player
    if w.player.shape_banner_timer > 0.0 {
        if let Some(shape) = w.player.selected_shape {
            let bx = w.player.x + ox;
            let by = w.player.y + oy - w.player.radius - 30.0;
            circle(bx, by, 18.0, rgb(255, 255, 255));
            circle_ring(bx, by, 16.5, 18.5, rgb(88, 96, 108));
            let col = if w.player.form == Form::Ceramic { rgb(206, 68, 48) } else { rgb(122, 82, 48) };
            draw_shape_icon(bx, by, 10.0, shape, col);
        }
    }

    // Minimal state-feedback particles (shows burns, baking, water splashes, and bursts)
    for p in &w.particles {
        let a = ((p.life / p.max_life).clamp(0.0, 1.0) * 200.0) as u8;
        let col = match p.kind {
            ParticleKind::Water => rgba(36, 158, 235, a),
            ParticleKind::Wind => rgba(56, 198, 162, a),
            ParticleKind::Fire | ParticleKind::Blaze => rgba(235, 92, 36, a),
            ParticleKind::Earth | ParticleKind::Mud => rgba(122, 82, 48, a),
            ParticleKind::Ceramic => rgba(206, 68, 48, a),
            ParticleKind::Smoke => rgba(156, 164, 176, a),
            ParticleKind::Sparkle | ParticleKind::Rainbow => rgba(56, 198, 120, a),
        };
        circle(p.x + ox, p.y + oy, p.size * 0.7, col);
    }
}

fn draw_npc(npc: &Npc, ox: f32, oy: f32) {
    let x = npc.x + ox;
    let y = npc.y + oy;
    let r = npc.radius;
    let col = if npc.rescued {
        rgb(56, 198, 120)
    } else if npc.scared || npc.stunned_timer > 0.0 {
        rgb(235, 92, 68)
    } else {
        match npc.kind {
            NpcKind::Sprout => rgb(98, 186, 86),
            NpcKind::Tubby => rgb(224, 164, 54),
            NpcKind::Puff => rgb(98, 198, 214),
            NpcKind::Artisan => rgb(156, 118, 206),
        }
    };
    match npc.kind {
        NpcKind::Sprout => rounded_rect(x - 10.0, y - r, 20.0, r * 2.0, 0.4, col),
        NpcKind::Tubby => rounded_rect(x - r, y - r, r * 2.0, r * 2.0, 0.3, col),
        NpcKind::Puff => circle(x, y, r, col),
        NpcKind::Artisan => tri((x, y - r * 1.4), (x - r, y + r), (x + r, y + r), col),
    }

    if npc.bubble_timer > 0.0 && npc.bubble_hint != HintIcon::None && !npc.rescued {
        let by = y - r - 28.0;
        rounded_rect(x - 24.0, by - 14.0, 48.0, 28.0, 0.4, rgb(255, 255, 255));
        rounded_rect_lines(x - 24.0, by - 14.0, 48.0, 28.0, 0.4, 1.5, rgb(88, 96, 108));
        match npc.bubble_hint {
            HintIcon::Extinguish => draw_element_icon(x, by, 9.0, Element::Water, true),
            HintIcon::MudStairs => draw_shape_icon(x, by, 10.0, ShapeKind::Stairs, rgb(122, 82, 48)),
            HintIcon::CeramicBridge => {
                draw_shape_icon(x - 9.0, by, 9.0, ShapeKind::Bridge, rgb(206, 68, 48));
                draw_element_icon(x + 11.0, by, 8.0, Element::Fire, true);
            }
            HintIcon::WindUp => draw_element_icon(x, by, 9.0, Element::Wind, true),
            HintIcon::None => {}
        }
    }
}

pub fn draw_fluid_blob(
    cx: f32,
    cy: f32,
    radius: f32,
    sx: f32,
    sy: f32,
    form: Form,
    facing: f32,
    flash: f32,
) {
    let (body, accent) = form_colors(form);
    let r = radius * ((sx + sy) * 0.5);
    if matches!(form, Form::Blaze | Form::Bubble) {
        circle_ring(cx, cy, r + 2.0, r + 6.0, accent);
    }
    circle(cx, cy, r, body);
    if form == Form::Ceramic {
        circle_ring(cx, cy, r - 3.0, r + 1.0, accent);
    }
    // Minimal directional marker
    circle(cx + facing * r * 0.42, cy - r * 0.12, (r * 0.16).max(2.5), rgb(255, 255, 255));
    if flash > 0.0 {
        circle_ring(cx, cy, r + 2.0, r + 5.0 + flash * 10.0, rgba(255, 255, 255, (flash * 200.0) as u8));
    }
}

fn draw_mural_diagram(cx: f32, cy: f32, kind: MuralKind, time: f32) {
    rounded_rect(cx - 56.0, cy - 24.0, 112.0, 48.0, 0.25, rgba(255, 255, 255, 225));
    rounded_rect_lines(cx - 56.0, cy - 24.0, 112.0, 48.0, 0.25, 1.5, rgb(164, 172, 184));
    let arrow = rgb(88, 96, 108);
    draw_play_icon(cx, cy, 5.5, arrow);
    let phase = (time * 1.4) % 1.0;

    match kind {
        MuralKind::WaterPipe => {
            draw_element_icon(cx - 28.0, cy, 11.0, Element::Water, true);
            rounded_rect(cx + 12.0, cy - 7.0, 30.0, 14.0, 0.3, rgba(36, 158, 235, 90));
            circle(cx + 16.0 + phase * 22.0, cy, 4.5, rgb(36, 158, 235));
        }
        MuralKind::WindGlide => {
            draw_element_icon(cx - 28.0, cy, 11.0, Element::Wind, true);
            circle(cx + 26.0, cy + 10.0 - phase * 20.0, 7.0, rgb(56, 198, 162));
        }
        MuralKind::WaterWindMill => {
            draw_element_icon(cx - 28.0, cy, 11.0, Element::Water, true);
            draw_element_icon(cx + 26.0, cy, 11.0, Element::Wind, true);
        }
        MuralKind::FireThorns => {
            draw_element_icon(cx - 28.0, cy, 11.0, Element::Fire, true);
            rect_fill(cx + 20.0, cy - 10.0, 12.0, 20.0 * (1.0 - phase * 0.6), rgb(138, 78, 44));
        }
        MuralKind::FireWindBlaze => {
            draw_element_icon(cx - 38.0, cy, 9.0, Element::Fire, true);
            draw_element_icon(cx - 16.0, cy, 9.0, Element::Wind, true);
            draw_element_icon(cx + 26.0, cy, 13.0 + phase * 2.5, Element::Fire, true);
        }
        MuralKind::WaterExtinguish => {
            draw_element_icon(cx - 28.0, cy, 11.0, Element::Water, true);
            draw_element_icon(cx + 26.0, cy, 10.0, Element::Fire, phase < 0.45);
        }
        MuralKind::MudStairs => {
            draw_element_icon(cx - 38.0, cy, 9.0, Element::Water, true);
            draw_element_icon(cx - 18.0, cy, 9.0, Element::Earth, true);
            draw_shape_icon(cx + 26.0, cy, 12.0, ShapeKind::Stairs, rgb(122, 82, 48));
        }
        MuralKind::CeramicBridge => {
            draw_shape_icon(cx - 34.0, cy, 9.5, ShapeKind::Bridge, rgb(122, 82, 48));
            draw_element_icon(cx - 14.0, cy, 8.5, Element::Fire, true);
            draw_shape_icon(cx + 26.0, cy, 12.0, ShapeKind::Bridge, rgb(206, 68, 48));
        }
        MuralKind::WorkshopGear => {
            draw_shape_icon(cx - 34.0, cy, 9.5, ShapeKind::Gear, rgb(122, 82, 48));
            draw_element_icon(cx - 14.0, cy, 8.5, Element::Fire, true);
            draw_shape_icon(cx + 26.0, cy, 12.0, ShapeKind::Gear, rgb(206, 68, 48));
        }
        MuralKind::FinalPurify => {
            for (k, e) in Element::ALL.into_iter().enumerate() {
                draw_element_icon(cx - 33.0 + k as f32 * 22.0, cy, 8.5, e, true);
            }
        }
    }
}

fn draw_hud(w: &World, v: Viewport) {
    // Top-left: 4 element state indicators
    for (i, e) in Element::ALL.into_iter().enumerate() {
        let cx = 28.0 + i as f32 * 36.0;
        let cy = 28.0;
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
            circle_ring(cx, cy, 14.5, 17.5, rgb(44, 52, 64));
        }
        if unlocked {
            circle(cx, cy, 13.0, element_color(e));
            draw_element_glyph_white(cx, cy, 8.0, e);
        } else {
            circle_ring(cx, cy, 11.0, 13.0, rgb(176, 184, 196));
        }
    }

    // Top-right: NPC rescue counters & learned shapes
    let mut rx = v.virtual_w - 24.0;
    for npc in w.level.npcs.iter().rev() {
        let col = if npc.rescued { rgb(56, 198, 120) } else { rgb(188, 194, 204) };
        circle(rx, 26.0, 10.0, col);
        rx -= 26.0;
    }

    if w.player.unlocked_shapes != 0 {
        let mut sx = v.virtual_w - 24.0;
        for shape in ShapeKind::ALL.into_iter().rev() {
            if !w.player.has_shape(shape) {
                continue;
            }
            let sel = w.player.selected_shape == Some(shape);
            circle(sx, 58.0, if sel { 14.0 } else { 11.0 }, if sel { rgb(44, 52, 64) } else { rgb(255, 255, 255) });
            circle_ring(sx, 58.0, 11.0, 12.5, rgb(120, 128, 140));
            let col = if sel { rgb(255, 255, 255) } else { rgb(88, 96, 108) };
            draw_shape_icon(sx, 58.0, 8.0, shape, col);
            sx -= 30.0;
        }
    }

    // Bottom stage indicator dots
    let start = v.virtual_w * 0.5 - 45.0;
    for i in 0..6 {
        let cur = i == w.level.index;
        circle(start + i as f32 * 18.0, v.virtual_h - 14.0, if cur { 5.0 } else { 3.0 }, if cur { rgb(44, 52, 64) } else { rgb(176, 184, 196) });
    }
}

fn draw_pause_overlay(app: &App, v: Viewport) {
    rect_fill(0.0, 0.0, v.virtual_w, v.virtual_h, rgba(24, 28, 36, 110));
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.5;
    rounded_rect(cx - 160.0, cy - 52.0, 320.0, 104.0, 0.25, rgb(255, 255, 255));
    for i in 0..4 {
        let bx = cx - 108.0 + i as f32 * 72.0;
        let sel = i == app.pause_cursor;
        circle(bx, cy, if sel { 26.0 } else { 22.0 }, if sel { rgb(36, 158, 235) } else { rgb(228, 232, 238) });
        let fg = if sel { rgb(255, 255, 255) } else { rgb(54, 62, 74) };
        match i {
            0 => draw_play_icon(bx + 2.0, cy, 12.0, fg),
            1 => draw_restart_icon(bx, cy, 13.0, fg),
            2 => draw_stages_icon(bx, cy, 13.0, fg),
            _ => draw_sound_icon(bx, cy, 12.0, app.save.muted, fg),
        }
    }
}

fn draw_clear_overlay(w: &World, v: Viewport) {
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.45;
    rounded_rect(cx - 110.0, cy - 48.0, 220.0, 96.0, 0.25, rgb(255, 255, 255));
    rounded_rect_lines(cx - 110.0, cy - 48.0, 220.0, 96.0, 0.25, 2.0, rgb(56, 198, 120));
    let n = w.level.npcs.len().max(1);
    for (i, npc) in w.level.npcs.iter().enumerate() {
        let nx = cx - ((n - 1) as f32 * 22.0) + i as f32 * 44.0;
        circle(nx, cy - 14.0, 12.0, if npc.rescued { rgb(56, 198, 120) } else { rgb(196, 202, 212) });
    }
    circle(cx, cy + 24.0, 18.0, rgb(36, 158, 235));
    draw_play_icon(cx + 2.0, cy + 24.0, 10.0, rgb(255, 255, 255));
}

/// Minimal geometric 4-element icon (placeholder until art pass).
fn draw_store_icon(v: Viewport) {
    unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
    let w = v.virtual_w;
    let h = v.virtual_h;
    rect_fill(0.0, 0.0, w + 4.0, h + 4.0, rgb(44, 52, 64));
    let cx = w * 0.5;
    let cy = h * 0.5;
    let off = w * 0.23;
    let r = w * 0.19;
    let pts = [
        (Element::Water, cx - off, cy - off),
        (Element::Wind, cx + off, cy - off),
        (Element::Fire, cx - off, cy + off),
        (Element::Earth, cx + off, cy + off),
    ];
    for (e, px, py) in pts {
        circle(px, py, r, element_color(e));
        draw_element_glyph_white(px, py, r * 0.58, e);
    }
    unsafe { ffi::EndMode2D() };
}

/// Minimal geometric 16:9 mechanics diagram cover (placeholder until art pass).
fn draw_store_cover(v: Viewport) {
    unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
    let pal = stage_palette(StageTheme::DripCreek, 1.0);
    draw_grid(v, 0.0, &pal);
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.48;
    for (i, e) in Element::ALL.into_iter().enumerate() {
        let x = cx + (i as f32 - 1.5) * 145.0;
        circle(x, cy, 48.0, element_color(e));
        draw_element_glyph_white(x, cy, 28.0, e);
    }
    rect_fill(0.0, 396.0, v.virtual_w, 96.0, pal.solid);
    rect_fill(0.0, 396.0, v.virtual_w, 8.0, pal.solid_top);
    unsafe { ffi::EndMode2D() };
}
