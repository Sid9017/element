//! Authentic LocoRoco-inspired zero-text 2D renderer for Elements (元素):
//! - White/pastel skies with scalloped canopies, drifting confetti, dahlias, white ferns & giant moon
//! - Spotted warm-orange / deep-chocolate organic terrain with spiky teal grass fringes
//! - Smooth gelatinous characters (Origin yellow, Water blue, Wind mint, Fire red, Earth leafy-seed,
//!   Blaze ribbon-aura, Mud, glazed Ceramic, Bubble) with compact minimalist LocoRoco faces
//! - Distinct LocoRoco-style NPCs (Wiggle Pillars, Onion Tubby, Winged Pata Puff, Stilt-Tree Artisan)
//! - Fuzzy black Moja brambles & boss, plus crisp white thin-outline hand-drawn thought bubbles.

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
        ffi::DrawRectangleGradientV(
            0,
            0,
            v.virtual_w.ceil() as i32 + 4,
            v.virtual_h.ceil() as i32 + 4,
            top,
            bot,
        );
    }
}

/// Draw rich LocoRoco layered backdrop: white/night sky, giant moon, scalloped canopies,
/// pastel wind ribbons, floating geometric confetti, background bushes, ferns & flowers.
fn draw_loco_backdrop(pal: &Palette, v: Viewport, cam_x: f32, time: f32) {
    draw_sky_gradient(v, pal.sky_top, pal.sky_bot);

    // Giant creamy moon (Stage 3 & Stage 6 — Ref Image 3!)
    if let Some(moon) = pal.giant_moon {
        let mx = v.virtual_w * 0.36 - (cam_x * 0.04) % 90.0;
        let my = 275.0;
        let mr = 175.0;
        circle(mx, my, mr + 9.0, lerp_color(moon, rgb(212, 168, 92), 0.35));
        circle(mx, my, mr, moon);
        // Subtle organic crater marks like Ref Image 3
        circle(mx + 42.0, my - 46.0, 14.0, lerp_color(moon, rgb(198, 152, 82), 0.28));
        tri(
            (mx - 12.0, my + 48.0),
            (mx - 24.0, my + 74.0),
            (mx + 2.0, my + 62.0),
            lerp_color(moon, rgb(198, 152, 82), 0.32),
        );
    }

    // Translucent flowing pastel wind ribbons (Ref Image 2 & 3!)
    draw_sky_ribbon(v.virtual_w, 138.0, 24.0, 26.0, time, 0.0, pal.ribbon_a);
    draw_sky_ribbon(v.virtual_w, 198.0, 28.0, 22.0, time * 1.1, 2.1, pal.ribbon_b);

    // Overhead scalloped tree canopies (Ref Image 1 daytime signature!)
    if !pal.night {
        draw_scalloped_canopy(v.virtual_w, 96.0, cam_x * 0.14, 52.0, pal.canopy_back, 3);
        draw_scalloped_canopy(v.virtual_w, 54.0, cam_x * 0.22 + 40.0, 44.0, pal.canopy_front, 11);
    } else {
        // Distant gnarled silhouetted trees (Ref Image 3!)
        let tree_x = (v.virtual_w * 0.78 - (cam_x * 0.12) % 340.0).rem_euclid(v.virtual_w + 180.0) - 60.0;
        let tc = rgb(36, 54, 96);
        tri((tree_x - 24.0, 440.0), (tree_x + 28.0, 440.0), (tree_x + 4.0, 135.0), tc);
        line_ex(tree_x, 220.0, tree_x - 75.0, 118.0, 14.0, tc);
        line_ex(tree_x + 4.0, 195.0, tree_x + 82.0, 92.0, 13.0, tc);
        line_ex(tree_x - 32.0, 174.0, tree_x - 42.0, 96.0, 9.0, tc);
    }

    // Distant scalloped bush silhouettes (Ref Images 1, 2, 3)
    draw_scalloped_bushes(v.virtual_w, 336.0, cam_x * 0.24, 38.0, pal.bush_far, 7);
    draw_scalloped_bushes(v.virtual_w, 376.0, cam_x * 0.36, 32.0, pal.bush_near, 19);

    // Decorative long-stemmed flowers & white fern fans rooted in the midground
    let flor_spacing = 230.0;
    let offset = -((cam_x * 0.45 % flor_spacing + flor_spacing) % flor_spacing);
    let mut fx = offset;
    let mut k = 0;
    while fx < v.virtual_w + flor_spacing {
        if !pal.night {
            if k % 2 == 0 {
                draw_white_fern(fx + 28.0, 405.0, 1.0, time);
                draw_dahlia_flower(fx + 96.0, 412.0, 128.0 + (k % 3) as f32 * 18.0, -18.0, pal.flower_main, pal.flower_tip, time);
            } else {
                draw_dahlia_flower(fx + 42.0, 412.0, 142.0, 14.0, pal.flower_main, pal.flower_tip, time + 0.6);
                draw_dahlia_flower(fx + 82.0, 412.0, 116.0, 22.0, pal.flower_main, pal.flower_tip, time + 1.2);
            }
        } else {
            // Quirky tilted paper-cut fence silhouette in night world (Ref Image 3!)
            let fc = rgb(28, 34, 46);
            line_ex(fx + 10.0, 360.0, fx + 120.0, 344.0, 4.0, fc);
            for p in 0..4 {
                let px = fx + 18.0 + p as f32 * 30.0;
                rounded_rect(px, 342.0 - p as f32 * 4.0, 13.0, 52.0, 0.2, fc);
            }
        }
        fx += flor_spacing;
        k += 1;
    }

    // Signature drifting geometric confetti bits everywhere!
    draw_confetti_sky(v.virtual_w, cam_x, time, pal.night);
}

/// Interactive zero-text Title screen modeled straight after Ref Images 1 & 2!
fn draw_title_playground(app: &App, v: Viewport) {
    let pal = stage_palette(StageTheme::DripCreek, 1.0);
    draw_loco_backdrop(&pal, v, app.time * 12.0, app.time);

    let floor_y = 396.0;
    // Curving warm-orange spotted LocoRoco valley framing the screen (Ref Image 1!)
    draw_spotted_terrain(
        -24.0,
        floor_y,
        v.virtual_w + 48.0,
        120.0,
        pal.terrain_base,
        pal.terrain_spot_a,
        pal.terrain_spot_b,
        pal.grass_tuft,
        true,
        app.time,
    );
    // Iconic upward curving orange valley walls on both sides!
    circle(-16.0, floor_y - 36.0, 74.0, pal.terrain_base);
    circle(v.virtual_w + 16.0, floor_y - 36.0, 74.0, pal.terrain_base);
    circle(8.0, floor_y - 44.0, 24.0, pal.terrain_spot_a);
    circle(v.virtual_w - 8.0, floor_y - 44.0, 24.0, pal.terrain_spot_a);

    // Center joyful rotating 4-Element LocoRoco chorus emblem (no text!)
    let emblem_x = v.virtual_w * 0.5;
    let emblem_y = 158.0 + (app.time * 2.0).sin() * 6.0;
    for (i, elem) in Element::ALL.into_iter().enumerate() {
        let ang = app.time * 0.7 + i as f32 * TAU * 0.25 - 0.6;
        let ox = emblem_x + ang.cos() * 58.0;
        let oy = emblem_y + ang.sin() * 52.0;
        let form = match elem {
            Element::Water => Form::Water,
            Element::Wind => Form::Wind,
            Element::Fire => Form::Fire,
            Element::Earth => Form::Earth,
        };
        draw_fluid_blob(ox, oy, 22.0, 1.0, 1.0, form, ang.cos(), app.time + i as f32, 0.0);
    }
    // Giant golden Kulche-style Origin centerpiece!
    draw_fluid_blob(emblem_x, emblem_y, 34.0, 1.02, 0.98, Form::Origin, (app.time * 1.2).sin(), app.time, 0.0);

    // Left portal: Stage Select (6-dot arch shaped like a giant seed door)
    let left_x = v.virtual_w * 0.18;
    draw_seed_portal(left_x, floor_y, rgb(164, 118, 62), app.time);
    draw_stages_icon(left_x, floor_y - 40.0, 20.0, rgb(255, 255, 255));

    // Right portal: Play (`▶`) arch
    let right_x = v.virtual_w * 0.82;
    draw_seed_portal(right_x, floor_y, rgb(238, 68, 34), app.time + 1.0);
    draw_play_icon(right_x + 3.0, floor_y - 40.0, 22.0, rgb(255, 255, 255));

    // Overhead white hand-drawn sound toggle bubble (jump to bump!)
    let snd_x = v.virtual_w * 0.5;
    let snd_y = 290.0 + (app.time * 2.8).sin() * 5.0;
    draw_loco_bubble(snd_x, snd_y, 32.0, 24.0, snd_x, snd_y + 34.0);
    draw_sound_icon(snd_x, snd_y, 13.0, app.save.muted, rgb(32, 28, 34));

    // Little cheering NPC companions on the valley floor
    let sprout = Npc::new(NpcKind::Sprout, v.virtual_w * 0.34, floor_y - 22.0, v.virtual_w);
    draw_npc(&sprout, 0.0, 0.0, app.time);

    // Playable golden Origin protagonist rolling on the valley!
    let px = v.virtual_w * 0.5 + app.title_player_x;
    let py = floor_y - 22.0 + app.title_player_y;
    draw_fluid_blob(px, py, 23.0, 1.0, 1.0, Form::Origin, app.title_facing, app.time, 0.0);
}

fn draw_seed_portal(cx: f32, floor_y: f32, col: Color, time: f32) {
    // Organic pear/seed house silhouette from Ref Image 1!
    circle(cx, floor_y - 36.0, 42.0, col);
    tri((cx, floor_y - 96.0), (cx - 38.0, floor_y - 46.0), (cx + 38.0, floor_y - 46.0), col);
    // Two dark green leaves sprouting on top
    let leaf = rgb(44, 102, 46);
    let sway = (time * 2.2).sin() * 3.0;
    ellipse(cx - 22.0 + sway, floor_y - 102.0, 22.0, 10.0, leaf);
    ellipse(cx + 22.0 + sway, floor_y - 102.0, 22.0, 10.0, leaf);
    // Dark round doorway
    circle(cx, floor_y - 40.0, 25.0, rgb(22, 18, 22));
}

/// Pure-graphic 6-stage constellation selector in LocoRoco picture-book style.
fn draw_stage_select(app: &App, v: Viewport) {
    let pal = stage_palette(StageTheme::BreezeMeadow, 1.0);
    draw_loco_backdrop(&pal, v, app.time * 8.0, app.time);

    let mut pts = [(0.0f32, 0.0f32); 6];
    let margin = v.virtual_w * 0.13;
    let span = v.virtual_w - margin * 2.0;
    for i in 0..6 {
        let x = margin + span * (i as f32 / 5.0);
        let y = 246.0 + if i % 2 == 0 { -48.0 } else { 48.0 };
        pts[i] = (x, y);
    }
    for i in 0..5 {
        let unlocked = i < app.save.unlocked_stage;
        let col = if unlocked { rgb(255, 162, 12) } else { rgb(206, 214, 224) };
        line_ex(pts[i].0, pts[i].1, pts[i + 1].0, pts[i + 1].1, 7.0, col);
    }

    let orb_colors = [
        rgb(24, 154, 238),
        rgb(96, 214, 182),
        rgb(236, 32, 28),
        rgb(164, 114, 62),
        rgb(255, 168, 22),
        rgb(236, 82, 152),
    ];

    for i in 0..6 {
        let (x, y) = pts[i];
        let unlocked = i <= app.save.unlocked_stage;
        let selected = i == app.stage_cursor;
        let cleared = app.save.is_cleared(i);
        let r = if selected { 40.0 + (app.time * 4.5).sin() * 3.0 } else { 32.0 };

        if selected {
            circle_ring(x, y, r + 4.0, r + 9.0, rgb(255, 148, 0));
        }
        let fill = if unlocked { orb_colors[i] } else { rgb(186, 194, 204) };
        circle(x, y, r, fill);

        match i {
            0 => draw_element_glyph_white(x, y, r * 0.56, Element::Water),
            1 => draw_element_glyph_white(x, y, r * 0.56, Element::Wind),
            2 => draw_element_glyph_white(x, y, r * 0.56, Element::Fire),
            3 => draw_element_glyph_white(x, y, r * 0.56, Element::Earth),
            4 => draw_shape_icon(x, y, r * 0.54, ShapeKind::Gear, rgb(255, 255, 255)),
            _ => {
                for k in 0..4 {
                    let a = k as f32 * TAU * 0.25 + app.time;
                    circle(x + a.cos() * 12.0, y + a.sin() * 12.0, 6.5, element_color(Element::ALL[k]));
                }
                circle(x, y, 8.0, rgb(255, 224, 24));
            }
        }

        if cleared {
            circle(x + r * 0.68, y - r * 0.68, 11.0, rgb(255, 206, 18));
            line_ex(x + r * 0.68 - 4.0, y - r * 0.68, x + r * 0.68 - 1.0, y - r * 0.68 + 4.0, 2.5, rgb(34, 26, 20));
            line_ex(x + r * 0.68 - 1.0, y - r * 0.68 + 4.0, x + r * 0.68 + 5.0, y - r * 0.68 - 4.0, 2.5, rgb(34, 26, 20));
        }

        if selected {
            let bob = (app.time * 5.8).sin().abs() * 10.0;
            draw_fluid_blob(x, y - r - 24.0 - bob, 16.0, 1.0, 1.0, Form::Origin, 1.0, app.time, 0.0);
        }
    }

    // Crisp play bubble button at bottom
    let bx = v.virtual_w * 0.5;
    let by = 418.0;
    circle(bx, by, 26.0, rgb(255, 148, 0));
    draw_play_icon(bx + 3.0, by, 15.0, rgb(255, 255, 255));
}

/// Draw the full LocoRoco world for Playing & Screenshots.
pub fn draw_world(w: &World, v: Viewport) {
    let pal = stage_palette(w.level.theme, w.color_restore);
    draw_loco_backdrop(&pal, v, w.cam_x, w.time);

    let sx = if w.shake > 0.0 { (w.time * 52.0).sin() * w.shake * 8.0 } else { 0.0 };
    let sy = if w.shake > 0.0 { (w.time * 63.0).cos() * w.shake * 6.0 } else { 0.0 };
    let ox = -w.cam_x + sx;
    let oy = -w.cam_y + sy;

    // 1. Wordless Hand-Drawn White Oval Cue Bubbles (replaces grey boxes!)
    for m in &w.level.murals {
        draw_mural_bubble(m.x + ox, m.y + oy, m.kind, w.time);
    }

    // 2. Wind Zones (flowing translucent LocoRoco ribbons + confetti!)
    for wz in &w.level.wind_zones {
        draw_wind_zone(wz, ox, oy, &pal, w.time);
    }

    // 3. Waterfalls
    for wf in &w.level.waterfalls {
        draw_waterfall(wf, ox, oy, w.time);
    }

    // 4. Organic Spotted LocoRoco Terrain & Floating Fruit Islands
    for p in &w.level.platforms {
        draw_platform(p, ox, oy, &pal, w.time);
    }

    // 5. Jelly Flower-Stem Pipes
    for pipe in &w.level.pipes {
        draw_pipe(pipe, ox, oy, w.time);
    }

    // 6. Shape Molds
    for mold in &w.level.molds {
        draw_mold(mold, ox, oy, w.time);
    }

    // 7. Switches & Organic Gates
    for sw in &w.level.switches {
        draw_switch(sw, ox, oy, w.time);
    }
    for g in &w.level.gates {
        draw_gate(g, ox, oy, &pal);
    }

    // 8. Moja Shadow Brambles & Embers
    for t in &w.level.thorns {
        draw_thorn_moja(t, ox, oy, w.time);
    }
    for e in &w.level.embers {
        if e.active {
            draw_ember(e, ox, oy, w.time);
        }
    }

    // 9. Element Shrines (floating glowing element fruits)
    for sh in &w.level.shrines {
        if !sh.collected {
            draw_shrine(sh, ox, oy, w.time);
        }
    }

    // 10. Placed Mud / Painted Ceramic Shapes
    for ps in &w.placed_shapes {
        draw_placed_shape(ps, ox, oy, w.time);
    }

    // 11. Goal Seed-House / Singing Wreath
    draw_goal(w, ox, oy);

    // 12. Stage 6 Giant Moja Storm Boss & Rising Ooze
    if let Some(ref boss) = w.level.boss {
        draw_boss(boss, ox, oy, w.time);
    }

    // 13. Expressive LocoRoco-style NPCs
    for npc in &w.level.npcs {
        draw_npc(npc, ox, oy, w.time);
    }

    // 14. Smooth Gelatinous LocoRoco Protagonist!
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

    // Floating shape silhouette bubble above player when cycling / learning a shape
    if w.player.shape_banner_timer > 0.0 {
        if let Some(shape) = w.player.selected_shape {
            let bx = w.player.x + ox;
            let by = w.player.y + oy - w.player.radius - 36.0;
            draw_loco_bubble(bx, by, 24.0, 20.0, bx, w.player.y + oy - w.player.radius);
            let col = if w.player.form == Form::Ceramic {
                rgb(218, 62, 38)
            } else {
                rgb(142, 92, 48)
            };
            draw_shape_icon(bx, by, 12.0, shape, col);
        }
    }

    // Musical celebration burst ring when learning an element
    if w.player.learn_celebration > 0.0 {
        let t = 1.0 - (w.player.learn_celebration / 1.8).clamp(0.0, 1.0);
        let r = 26.0 + t * 54.0;
        let a = ((1.0 - t) * 210.0) as u8;
        circle_ring(w.player.x + ox, w.player.y + oy, r - 4.0, r, rgba(255, 206, 18, a));
    }

    // 15. Confetti / Elemental Particles
    for p in &w.particles {
        let a = ((p.life / p.max_life).clamp(0.0, 1.0) * 240.0) as u8;
        let c = match p.kind {
            ParticleKind::Water => rgba(24, 154, 238, a),
            ParticleKind::Wind => rgba(122, 228, 198, a),
            ParticleKind::Fire => rgba(236, 46, 28, a),
            ParticleKind::Blaze => rgba(255, 206, 18, a),
            ParticleKind::Earth => rgba(164, 114, 62, a),
            ParticleKind::Mud => rgba(142, 92, 48, a),
            ParticleKind::Ceramic => rgba(236, 92, 54, a),
            ParticleKind::Smoke => rgba(244, 246, 252, a),
            ParticleKind::Sparkle => rgba(255, 214, 28, a),
            ParticleKind::Rainbow => {
                let hue = ((p.x + p.y + w.time * 120.0) as usize) % 4;
                let ec = element_color(Element::ALL[hue]);
                rgba(ec.r, ec.g, ec.b, a)
            }
        };
        circle(p.x + ox, p.y + oy, p.size * (0.45 + 0.55 * (p.life / p.max_life)), c);
    }
}

/// Draw iconic LocoRoco organic spotted orange/chocolate terrain + spiky teal grass fringe!
#[allow(clippy::too_many_arguments)]
fn draw_spotted_terrain(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    base: Color,
    spot_a: Color,
    spot_b: Color,
    grass: Color,
    add_grass: bool,
    time: f32,
) {
    let round = if h < 36.0 { 0.85 } else if w < 150.0 { 0.38 } else { 0.12 };
    rounded_rect(x, y, w, h, round, base);

    // Big organic tone-on-tone LocoRoco circles inside terrain body (Ref Images 1, 2, 3!)
    let step_x = 66.0;
    let step_y = 54.0;
    let mut sy = y + 26.0;
    let mut row = 0;
    while sy < y + h - 10.0 {
        let mut sx = x + 28.0 + if row % 2 == 1 { 32.0 } else { 0.0 };
        let mut col_i = 0;
        while sx < x + w - 18.0 {
            let max_r = ((x + w - sx - 6.0).min(sx - x - 6.0).min(y + h - sy - 4.0).min(sy - y - 4.0)).max(0.0);
            let r = (18.0 + ((row * 7 + col_i * 11) % 3) as f32 * 6.0).min(max_r);
            if r > 5.0 {
                let sc = if (row + col_i) % 2 == 0 { spot_a } else { spot_b };
                circle(sx, sy, r, sc);
            }
            sx += step_x;
            col_i += 1;
        }
        sy += step_y;
        row += 1;
    }

    // Spiky teal-cyan grass tufts sprouting right off the orange/dark rim (Ref Images 1, 2, 3!)
    if add_grass && w >= 46.0 {
        draw_spiky_grass_fringe(x, y, w, grass, time);
    }
}

fn draw_platform(p: &Platform, ox: f32, oy: f32, pal: &Palette, time: f32) {
    let x = p.rect.x + ox;
    let y = p.rect.y + oy;
    let w = p.rect.w;
    let h = p.rect.h;
    // Skip offscreen world boundary walls
    if p.rect.x < 0.0 || p.rect.w <= 40.0 && p.rect.h >= 500.0 {
        return;
    }
    // Floating bean/fruit islands (thin platforms or overhangs -> organic spotted LocoRoco shapes!)
    let is_ceiling_wall = p.rect.y <= 10.0 && h >= 120.0;
    let is_floating = h < 34.0;
    let add_grass = !is_ceiling_wall && (p.style != PlatformStyle::Stone || is_floating);

    let (base, sa, sb) = if is_ceiling_wall {
        // Hanging organic spotted earth arch (Ref Image 1 side curves!)
        (
            lerp_color(pal.terrain_base, rgb(186, 98, 28), 0.18),
            pal.terrain_spot_a,
            pal.terrain_spot_b,
        )
    } else if p.style == PlatformStyle::Stone && !is_floating {
        // Warm organic LocoRoco boulder/arch instead of cold grey concrete!
        (
            lerp_color(pal.terrain_base, rgb(148, 108, 68), 0.42),
            lerp_color(pal.terrain_spot_a, rgb(118, 82, 48), 0.45),
            lerp_color(pal.terrain_spot_b, rgb(182, 142, 92), 0.4),
        )
    } else {
        (pal.terrain_base, pal.terrain_spot_a, pal.terrain_spot_b)
    };

    draw_spotted_terrain(x, y, w, h, base, sa, sb, pal.grass_tuft, add_grass, time);

    // Organic bulbous caps on vertical rock/arch columns so they read like Ref Image 1 curved hills
    if is_ceiling_wall && w >= 80.0 {
        circle(x + w * 0.5, y + h - w * 0.32, w * 0.52, base);
        circle(x + w * 0.36, y + h - w * 0.38, w * 0.19, sa);
        circle(x + w * 0.68, y + h - w * 0.24, w * 0.14, sb);
    } else if p.style == PlatformStyle::Stone && w >= 80.0 && h >= 110.0 {
        circle(x + w * 0.5, y + w * 0.26, w * 0.48, base);
        circle(x + w * 0.34, y + w * 0.22, w * 0.17, sa);
        draw_spiky_grass_fringe(x + w * 0.12, y - w * 0.14, w * 0.76, pal.grass_tuft, time);
        draw_loco_face(x + w * 0.5, y + h * 0.52, 1.5, 0.0, FaceMood::Focused);
    }
}

fn draw_pipe(pipe: &Pipe, ox: f32, oy: f32, time: f32) {
    let x = pipe.rect.x + ox;
    let y = pipe.rect.y + oy;
    let w = pipe.rect.w;
    let h = pipe.rect.h;
    // Translucent aqua-mint jelly stem tube with flared flower rims
    rounded_rect(x, y, w, h, 0.55, rgba(46, 198, 246, 86));
    rounded_rect_lines(x, y, w, h, 0.55, 2.5, rgb(24, 154, 238));
    let horiz = w >= h;
    let count = if horiz { (w / 42.0).max(2.0) as i32 } else { (h / 38.0).max(2.0) as i32 };
    for i in 0..count {
        let phase = (time * 1.45 + i as f32 / count as f32) % 1.0;
        let (dx, dy) = if horiz {
            let dir = if pipe.flow.0 >= 0.0 { phase } else { 1.0 - phase };
            (x + 12.0 + dir * (w - 24.0), y + h * 0.5)
        } else {
            let dir = if pipe.flow.1 <= 0.0 { 1.0 - phase } else { phase };
            (x + w * 0.5, y + 12.0 + dir * (h - 24.0))
        };
        circle(dx, dy, 5.2, rgb(24, 154, 238));
        circle(dx - 1.5, dy - 1.5, 1.8, rgb(255, 255, 255));
    }
}

fn draw_wind_zone(wz: &WindZone, ox: f32, oy: f32, pal: &Palette, time: f32) {
    let x = wz.rect.x + ox;
    let y = wz.rect.y + oy;
    let w = wz.rect.w;
    let h = wz.rect.h;
    if !wz.active {
        let cx = x + w * 0.5;
        let cy = y + h - 20.0;
        // Waiting pinwheel flower at base
        for k in 0..5 {
            let a = k as f32 * TAU / 5.0;
            circle(cx + a.cos() * 11.0, cy + a.sin() * 11.0, 7.0, rgba(168, 184, 196, 160));
        }
        circle(cx, cy, 6.0, rgb(255, 255, 255));
        return;
    }
    // Flowing translucent pastel LocoRoco wind ribbons (Ref Image 3 style!)
    for i in 0..4 {
        let phase = (time * 1.2 + i as f32 * 0.25) % 1.0;
        let sx = x + ((i as f32 + 0.5) / 4.0) * w + (time * 3.8 + i as f32).sin() * 10.0;
        let sy = y + h - phase * h;
        let col = if i % 2 == 0 { pal.ribbon_a } else { pal.ribbon_b };
        line_ex(sx, sy, sx + wz.force.0 * 0.06, sy - 38.0, 7.0, col);
        circle(sx + 6.0, sy - 22.0, 3.2, rgb(255, 255, 255));
    }
}

fn draw_waterfall(wf: &Waterfall, ox: f32, oy: f32, time: f32) {
    let x = wf.rect.x + ox;
    let y = wf.rect.y + oy;
    rounded_rect(x, y, wf.rect.w, wf.rect.h, 0.5, rgba(24, 174, 242, 138));
    for i in 0..7 {
        let p = (time * 2.1 + i as f32 * 0.15) % 1.0;
        let dy = y + p * wf.rect.h;
        let dx = x + 8.0 + ((i * 11) % (wf.rect.w as i32 - 14).max(4)) as f32;
        circle(dx, dy, 4.5, rgba(255, 255, 255, 225));
    }
    circle(x + wf.rect.w * 0.5, y + wf.rect.h - 4.0, 14.0 + (time * 7.5).sin() * 3.0, rgba(235, 252, 255, 210));
}

/// Moja-style fuzzy black thorn cluster (Ref Image 2!) — wet giants drip cyan water beads!
fn draw_thorn_moja(t: &Thorn, ox: f32, oy: f32, time: f32) {
    if t.burned && t.burn_anim >= 1.0 {
        return;
    }
    let scale = 1.0 - t.burn_anim;
    let cx = t.rect.cx() + ox;
    let top = t.rect.y + oy;
    let h = t.rect.h * scale;
    let r = (t.rect.w * 0.44).clamp(22.0, 36.0) * scale;
    let count = ((h / (r * 1.45)).round() as i32).max(2);
    for i in 0..count {
        let cy = top + r + i as f32 * ((h - r * 2.0).max(0.0) / (count - 1).max(1) as f32);
        let sway = (time * 3.0 + i as f32 * 1.3).sin() * 3.5;
        draw_moja_puff(cx + sway, cy, r, time + i as f32, t.wet_giant);
    }
    // Wet giant Moja bramble drips vivid cyan water droplets -> clear Fire+Wind signal!
    if t.wet_giant && !t.burned {
        for i in 0..4 {
            let p = (time * 1.15 + i as f32 * 0.26) % 1.0;
            let dx = cx - r * 0.65 + i as f32 * (r * 0.44);
            let dy = top + 14.0 + p * (h - 20.0);
            circle(dx, dy, 5.0, rgb(24, 198, 255));
            tri((dx, dy - 9.0), (dx - 4.2, dy - 1.0), (dx + 4.2, dy - 1.0), rgb(24, 198, 255));
        }
    }
}

fn draw_ember(e: &Ember, ox: f32, oy: f32, time: f32) {
    let x = e.rect.x + ox;
    let y = e.rect.y + oy;
    let count = (e.rect.w / 20.0).max(3.0) as i32;
    for i in 0..count {
        let fx = x + 10.0 + i as f32 * (e.rect.w - 20.0) / (count - 1).max(1) as f32;
        let flick = (time * 13.0 + i as f32 * 2.1).sin() * 4.5;
        circle(fx, y + e.rect.h - 7.0, 8.5, rgb(236, 36, 24));
        tri(
            (fx, y - 5.0 + flick),
            (fx - 7.0, y + e.rect.h - 6.0),
            (fx + 7.0, y + e.rect.h - 6.0),
            rgb(255, 206, 22),
        );
    }
}

/// Floating LocoRoco-style elemental fruit berry shrine!
fn draw_shrine(sh: &Shrine, ox: f32, oy: f32, time: f32) {
    let x = sh.x + ox;
    let y = sh.y + oy + (time * 3.0).sin() * 6.0;
    let col = element_color(sh.element);
    // Decorative little stem & leaf on top like LocoRoco berries (Ref Image 2!)
    line_ex(x, y - 22.0, x + 2.0, y - 34.0, 2.8, rgb(44, 114, 52));
    ellipse(x + 9.0, y - 32.0, 9.0, 4.5, rgb(64, 168, 62));
    circle(x, y, 27.0 + (time * 4.0).sin() * 3.0, rgba(col.r, col.g, col.b, 55));
    circle(x, y, 22.0, col);
    draw_element_glyph_white(x, y, 13.0, sh.element);
}

fn draw_mold(m: &Mold, ox: f32, oy: f32, time: f32) {
    let x = m.rect.x + ox;
    let y = m.rect.y + oy;
    let pulse = (time * 3.2).sin() * 0.5 + 0.5;
    let bg = if m.learned {
        rgba(255, 212, 36, 125)
    } else {
        rgba(142, 92, 48, (95.0 + pulse * 55.0) as u8)
    };
    rounded_rect(x, y, m.rect.w, m.rect.h, 0.42, bg);
    rounded_rect_lines(
        x,
        y,
        m.rect.w,
        m.rect.h,
        0.42,
        2.5,
        if m.learned { rgb(255, 198, 18) } else { rgb(255, 248, 226) },
    );
    let icon_col = if m.learned {
        rgb(255, 250, 236)
    } else {
        lerp_color(rgb(255, 248, 232), rgb(142, 92, 48), m.fill_progress)
    };
    draw_shape_icon(x + m.rect.w * 0.5, y + m.rect.h * 0.5, m.rect.h.min(m.rect.w) * 0.35, m.shape, icon_col);
}

fn draw_switch(sw: &Switch, ox: f32, oy: f32, time: f32) {
    let cx = sw.rect.cx() + ox;
    let cy = sw.rect.cy() + oy;
    match sw.kind {
        SwitchKind::WaterWheel => {
            let rot = if sw.activated { time * 4.5 } else { 0.2 };
            let col = if sw.activated { rgb(24, 154, 238) } else { rgb(214, 128, 42) };
            circle_ring(cx, cy, 13.0, 21.0, col);
            for k in 0..6 {
                let a = rot + k as f32 * TAU / 6.0;
                line_ex(cx, cy, cx + a.cos() * 24.0, cy + a.sin() * 24.0, 4.5, col);
            }
            circle(cx, cy, 7.0, rgb(255, 255, 255));
        }
        SwitchKind::Lantern => {
            let col = if sw.activated { rgb(255, 206, 22) } else { rgb(120, 96, 134) };
            if sw.activated {
                circle(cx, cy, 32.0 + (time * 6.0).sin() * 4.0, rgba(255, 198, 36, 90));
            }
            circle(cx, cy, 20.0, col);
            draw_element_glyph_white(cx, cy, 11.0, Element::Fire);
        }
        SwitchKind::HeavyPlate => {
            let dip = if sw.activated { 6.0 } else { 0.0 };
            let col = if sw.activated { rgb(104, 206, 48) } else { rgb(236, 62, 38) };
            rounded_rect(sw.rect.x + ox, sw.rect.y + oy + dip, sw.rect.w, sw.rect.h - dip * 0.4, 0.7, col);
        }
        SwitchKind::GearSocket => {
            let col = if sw.activated { rgb(255, 206, 18) } else { rgb(238, 168, 56) };
            circle_ring(cx, cy, 24.0, 31.0, col);
            if sw.activated {
                draw_shape_icon(cx, cy, 28.0, ShapeKind::Gear, rgb(218, 62, 38));
            } else {
                draw_shape_icon(cx, cy, 24.0, ShapeKind::Gear, rgba(196, 152, 92, 110));
            }
        }
        SwitchKind::BoulderPlug => {
            if !sw.activated {
                circle(cx, cy, 22.0, rgb(156, 112, 62));
                circle(cx + 6.0, cy + 5.0, 7.0, rgb(134, 92, 48));
                draw_element_glyph_white(cx, cy, 11.0, Element::Water);
            }
        }
    }
}

fn draw_gate(g: &Gate, ox: f32, oy: f32, pal: &Palette) {
    if g.open_ratio >= 0.99 {
        return;
    }
    let h = g.rect.h * (1.0 - g.open_ratio);
    let col = lerp_color(pal.terrain_base, rgb(92, 54, 34), 0.45);
    rounded_rect(g.rect.x + ox, g.rect.y + oy, g.rect.w, h, 0.5, col);
    circle(g.rect.cx() + ox, g.rect.y + oy + h * 0.35, 6.0, rgb(255, 224, 128));
}

fn draw_placed_shape(ps: &PlacedShape, ox: f32, oy: f32, time: f32) {
    let base = if ps.ceramic { rgb(224, 64, 38) } else { rgb(146, 94, 48) };
    let hi = if ps.ceramic { rgb(255, 232, 156) } else { rgb(188, 132, 74) };
    if ps.collapsed {
        let b = ps.bounds();
        rounded_rect(b.x + ox, ps.y + oy - 8.0, b.w, 10.0, 0.9, rgba(146, 94, 48, 190));
        return;
    }

    let wobble = if ps.ceramic { 0.0 } else { (time * 7.0).sin() * (1.0 - ps.health) * 3.0 };
    if ps.kind == ShapeKind::Gear {
        let cx = ps.x + ox;
        let cy = ps.y + oy - 34.0;
        draw_shape_icon(cx, cy, 32.0, ShapeKind::Gear, base);
        if ps.ceramic {
            circle_ring(cx, cy, 12.0, 16.0, hi);
        }
    } else {
        for r in ps.step_rects() {
            rounded_rect(r.x + ox + wobble, r.y + oy, r.w, r.h, 0.55, base);
            if ps.ceramic {
                // Hand-painted pottery cream stripe + dots (signals waterproof baked ceramic!)
                rounded_rect(r.x + ox + 10.0, r.y + oy + 5.0, (r.w - 20.0).max(8.0), 4.5, 0.9, hi);
            } else {
                circle(r.x + ox + r.w * 0.3, r.y + oy + r.h * 0.5, 4.5, hi);
                circle(r.x + ox + r.w * 0.7, r.y + oy + r.h * 0.5, 4.5, hi);
            }
        }
    }
    if ps.bake_flash > 0.0 {
        let b = ps.bounds();
        let a = (ps.bake_flash * 210.0) as u8;
        rounded_rect(b.x + ox - 4.0, b.y + oy - 4.0, b.w + 8.0, b.h + 8.0, 0.5, rgba(255, 232, 132, a));
    }
}

fn draw_goal(w: &World, ox: f32, oy: f32) {
    let g = w.level.goal;
    let cx = g.cx() + ox;
    let bot = g.bottom() + oy;
    let locked = w.level.boss.as_ref().is_some_and(|b| !b.defeated);
    if locked {
        draw_seed_portal(cx, bot, rgb(126, 120, 144), w.time);
        return;
    }
    // Iconic Ref Image 1 giant smiling Seed-House Goal with swaying leaves & musical notes!
    draw_seed_portal(cx, bot, rgb(164, 118, 62), w.time);
    draw_play_icon(cx + 3.0, bot - 40.0, 15.0, rgb(255, 206, 18));
}

fn draw_boss(boss: &Boss, ox: f32, oy: f32, time: f32) {
    if !boss.defeated && boss.ooze_y < 548.0 {
        rounded_rect(-20.0, boss.ooze_y + oy, 1340.0, 200.0, 0.0, rgb(20, 16, 22));
        for i in 0..16 {
            let bx = i as f32 * 84.0 + ox + (time * 28.0) % 84.0;
            circle(bx, boss.ooze_y + oy, 20.0 + (time * 4.0 + i as f32).sin() * 4.0, rgb(26, 22, 30));
        }
    }

    let bx = boss.x + ox;
    let by = boss.y + oy + (time * 2.2).sin() * 8.0;
    if !boss.defeated {
        // Giant fuzzy black Moja King Boss (Ref Image 2 scaled up!)
        draw_moja_puff(bx, by, 76.0, time, true);
    }

    for core in &boss.cores {
        let cx = core.x + ox;
        let cy = core.y + oy + (time * 3.0 + core.x * 0.02).sin() * 6.0;
        let ec = element_color(core.element);
        if core.purified {
            circle(cx, cy, 30.0, rgba(ec.r, ec.g, ec.b, 85));
            circle(cx, cy, 21.0, ec);
            draw_loco_face(cx, cy + 1.0, 0.85, 0.0, FaceMood::Singing);
        } else {
            draw_moja_puff(cx, cy, 24.0, time + cx * 0.02, false);
            circle_ring(cx, cy, 22.0, 27.0, ec);
            draw_element_glyph_white(cx, cy, 12.0, core.element);
        }
        if core.flash > 0.0 {
            let r = 26.0 + (1.0 - core.flash) * 44.0;
            circle_ring(cx, cy, r - 6.0, r, rgba(255, 224, 62, (core.flash * 220.0) as u8));
        }
    }
}

/// Four genuinely distinct LocoRoco-inspired NPC silhouettes straight from Ref Images 1, 2 & 3!
fn draw_npc(npc: &Npc, ox: f32, oy: f32, time: f32) {
    let hop = if npc.rescued {
        (npc.bounce_phase).sin().abs() * 11.0
    } else {
        (npc.bounce_phase).sin().abs() * 2.8
    };
    let x = npc.x + ox;
    let bot = npc.y + npc.radius + oy - hop;
    let mood = if npc.stunned_timer > 0.0 {
        FaceMood::Stunned
    } else if npc.scared {
        FaceMood::Scared
    } else if npc.rescued {
        FaceMood::Singing
    } else {
        FaceMood::Happy
    };

    match npc.kind {
        NpcKind::Sprout => {
            // Ref Image 2 bottom-right: Wiggling tall lime/coral/orange tube pillars!
            let sway = (time * 3.8 + npc.spawn_x * 0.02).sin() * 4.5;
            let cols = [rgb(142, 206, 36), rgb(236, 48, 128), rgb(255, 134, 24)];
            for (k, c) in cols.iter().enumerate() {
                let dx = (k as f32 - 1.0) * 11.0;
                let h = if k == 1 { 34.0 } else if k == 2 { 46.0 } else { 42.0 };
                rounded_rect(x + dx - 5.5 + sway * 0.4, bot - h, 11.0, h, 0.9, *c);
                draw_loco_face(x + dx + sway * 0.4, bot - h + 9.0, 0.48, 0.5, mood);
            }
        }
        NpcKind::Tubby => {
            // Ref Image 1 center: Big heavy pear/onion seed creature with two deep-green leaves!
            let r = 27.0;
            let cy = bot - r;
            circle(x, cy + 4.0, r, rgb(156, 122, 68));
            tri((x, cy - r - 12.0), (x - r * 0.88, cy - 2.0), (x + r * 0.88, cy - 2.0), rgb(156, 122, 68));
            // Two big signature dark-green leaves on top
            let leaf = rgb(44, 102, 46);
            ellipse(x - 16.0, cy - r - 14.0, 16.0, 7.5, leaf);
            ellipse(x + 16.0, cy - r - 14.0, 16.0, 7.5, leaf);
            // Big charming single dark eye + wide grin (Ref Image 1!)
            if npc.stunned_timer > 0.0 {
                draw_loco_face(x, cy + 2.0, 1.25, 0.0, FaceMood::Stunned);
            } else {
                circle(x - 2.0, cy - 2.0, 11.5, rgb(18, 14, 16));
                line_ex(x - 11.0, cy + 14.0, x - 2.0, cy + 18.0, 2.2, rgb(18, 14, 16));
                line_ex(x - 2.0, cy + 18.0, x + 9.0, cy + 13.0, 2.2, rgb(18, 14, 16));
            }
        }
        NpcKind::Puff => {
            // Ref Image 2 top-right: Round flapping green/mint winged bird-sprite ("Pata"!)
            let cy = bot - 18.0;
            let flap = (time * 16.0).sin() * 8.0;
            let body = rgb(104, 198, 42);
            // Flapping little wings
            ellipse(x - 18.0, cy - 2.0 + flap, 9.0, 4.5, body);
            ellipse(x + 18.0, cy - 2.0 + flap, 9.0, 4.5, body);
            circle(x, cy, 16.0, body);
            // Tiny beak & expressive wide eyes
            tri((x, cy + 1.0), (x - 4.0, cy + 7.0), (x + 4.0, cy + 7.0), rgb(255, 198, 22));
            draw_loco_face(x, cy - 2.0, 0.85, 0.4, mood);
        }
        NpcKind::Artisan => {
            // Ref Image 3 left: Tall wooden Stilt-Tree Spirit with flat crown & long angled legs!
            let wood = rgb(102, 100, 48);
            let head_y = bot - 72.0;
            // Two iconic bent stilt legs
            line_ex(x - 6.0, head_y + 18.0, x - 22.0, bot - 34.0, 4.5, wood);
            line_ex(x - 22.0, bot - 34.0, x - 14.0, bot, 4.5, wood);
            line_ex(x + 6.0, head_y + 18.0, x + 22.0, bot - 34.0, 4.5, wood);
            line_ex(x + 22.0, bot - 34.0, x + 14.0, bot, 4.5, wood);
            // Flat broom-top tree head
            tri((x - 15.0, head_y - 12.0), (x - 9.0, head_y + 20.0), (x + 9.0, head_y + 20.0), wood);
            tri((x - 15.0, head_y - 12.0), (x + 9.0, head_y + 20.0), (x + 15.0, head_y - 12.0), wood);
            // Tiny startled white eyes + narrow dark O mouth (Ref Image 3!)
            circle(x - 4.5, head_y + 2.0, 2.3, rgb(255, 255, 255));
            circle(x + 4.5, head_y + 2.0, 2.3, rgb(255, 255, 255));
            circle(x - 4.5, head_y + 2.0, 1.0, rgb(18, 14, 16));
            circle(x + 4.5, head_y + 2.0, 1.0, rgb(18, 14, 16));
            ellipse(x, head_y + 11.0, 2.4, 4.6, rgb(18, 14, 16));
        }
    }

    // Crisp hand-drawn white oval thought bubble (Ref Image 2 signature!)
    if npc.bubble_timer > 0.0 && npc.bubble_hint != HintIcon::None && !npc.rescued {
        let top_y = match npc.kind {
            NpcKind::Artisan => bot - 92.0,
            NpcKind::Tubby => bot - 72.0,
            _ => bot - 54.0,
        };
        let by = top_y - 26.0 + (time * 3.6).sin() * 3.0;
        draw_loco_bubble(x, by, 30.0, 19.0, x, top_y);
        match npc.bubble_hint {
            HintIcon::Extinguish => {
                draw_element_icon(x - 12.0, by, 9.5, Element::Fire, true);
                line_ex(x - 18.0, by - 6.0, x - 6.0, by + 6.0, 2.2, rgb(236, 42, 42));
                draw_element_icon(x + 12.0, by, 9.5, Element::Water, true);
            }
            HintIcon::MudStairs => draw_shape_icon(x, by, 12.0, ShapeKind::Stairs, rgb(146, 94, 48)),
            HintIcon::CeramicBridge => {
                draw_shape_icon(x - 10.0, by, 10.5, ShapeKind::Bridge, rgb(224, 64, 38));
                draw_element_icon(x + 14.0, by, 9.5, Element::Fire, true);
            }
            HintIcon::WindUp => draw_element_icon(x, by, 11.0, Element::Wind, true),
            HintIcon::None => {}
        }
    }
}

/// Smooth, authentic LocoRoco protagonist with distinct silhouette & sprout for every element/fusion!
#[allow(clippy::too_many_arguments)]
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
    let (body, accent) = form_colors(form);
    let rx = radius * sx;
    let ry = radius * sy;

    // 1. Background element aura (subtle, clean LocoRoco paper-cut graphics)
    match form {
        Form::Blaze => {
            // Swirling translucent flame-wind ribbons behind Blaze (Ref Image 3 aesthetic!)
            circle(cx, cy, radius * 1.38 + (time * 12.0).sin() * 3.0, rgba(255, 118, 22, 95));
            circle_ring(cx, cy, radius * 1.18, radius * 1.36, rgba(255, 224, 54, 180));
        }
        Form::Bubble => {
            circle(cx, cy, radius * 1.32, rgba(162, 232, 255, 115));
            circle_ring(cx, cy, radius * 1.24, radius * 1.34, rgb(255, 255, 255));
        }
        _ => {}
    }

    // 2. Smooth continuous gelatinous body (ZERO lumpy cauliflower blobs!)
    let wob = match form {
        Form::Ceramic => 0.008,
        Form::Earth => 0.018,
        Form::Water | Form::Mud => 0.052,
        _ => 0.032,
    };
    let flat = if matches!(form, Form::Mud | Form::Origin | Form::Water) {
        0.14
    } else {
        0.07
    };
    draw_jelly_body(cx, cy, rx, ry, time, wob, flat, body);

    // 3. Signature LocoRoco head sprouts / accessories per form!
    let top_y = cy - ry * 0.94;
    let wag = (time * 5.0).sin() * 3.0;
    match form {
        Form::Origin => {
            // Classic Kulche golden yellow: cute twin curving stem hair on top (Ref Images 1 & 2!)
            line_ex(cx - 2.0, top_y + 2.0, cx + 6.0 + wag, top_y - 10.0, 2.4, body);
            circle(cx + 8.0 + wag, top_y - 10.0, 3.2, body);
            line_ex(cx - 5.0, top_y + 3.0, cx - 10.0 + wag * 0.5, top_y - 7.0, 2.0, body);
        }
        Form::Water => {
            // Classic blue Tupley: twin playful droplet ears (Ref Image 3 blue LocoRoco!)
            tri((cx - 7.0, top_y - 9.0), (cx - 10.0, top_y + 3.0), (cx - 1.0, top_y + 2.0), body);
            tri((cx + 7.0, top_y - 9.0), (cx + 1.0, top_y + 2.0), (cx + 10.0, top_y + 3.0), body);
        }
        Form::Wind => {
            // Breezy curly swirl tuft + trailing pastel tail
            line_ex(cx, top_y + 2.0, cx + wag, top_y - 9.0, 2.4, accent);
            circle_ring(cx + 4.0 + wag, top_y - 11.0, 2.5, 5.2, rgb(255, 255, 255));
        }
        Form::Fire => {
            // Classic red Pekeroné: spunky dark-crimson/gold little crest tuft (Ref Image 3 red!)
            tri((cx - 5.0, top_y - 10.0 + wag * 0.4), (cx - 8.0, top_y + 2.0), (cx, top_y + 2.0), rgb(164, 18, 18));
            tri((cx + 2.0, top_y - 13.0 - wag * 0.4), (cx - 4.0, top_y + 2.0), (cx + 6.0, top_y + 2.0), accent);
            tri((cx + 8.0, top_y - 8.0), (cx + 2.0, top_y + 2.0), (cx + 10.0, top_y + 3.0), body);
        }
        Form::Blaze => {
            // Supercharged 3-flame crown
            for k in -1..=1 {
                let fk = k as f32;
                let flick = (time * 14.0 + fk * 2.0).sin() * 3.5;
                tri(
                    (cx + fk * radius * 0.42, top_y - 15.0 + flick),
                    (cx + fk * radius * 0.42 - 7.0, top_y + 4.0),
                    (cx + fk * radius * 0.42 + 7.0, top_y + 4.0),
                    accent,
                );
            }
        }
        Form::Earth => {
            // Seed-Earth twin green leaves (Ref Image 1!)
            ellipse(cx - 8.0, top_y - 4.0, 8.5, 4.0, rgb(52, 128, 52));
            ellipse(cx + 8.0, top_y - 4.0, 8.5, 4.0, rgb(52, 128, 52));
            circle(cx + rx * 0.36, cy + ry * 0.24, radius * 0.2, rgb(128, 86, 44));
        }
        Form::Mud => {
            // One green leaf + one shiny water droplet on top!
            ellipse(cx - 7.0, top_y - 4.0, 8.0, 3.8, rgb(58, 146, 58));
            circle(cx + 8.0, top_y - 4.0, 4.5, rgb(24, 154, 238));
        }
        Form::Ceramic => {
            // Hand-painted red pottery: crisp cream glaze band + geometric dots!
            circle_ring(cx, cy, radius * 0.88, radius * 1.02, accent);
            line_ex(cx - rx * 0.45, cy - ry * 0.42, cx - rx * 0.14, cy - ry * 0.58, 3.5, accent);
        }
        Form::Bubble | Form::Steam => {
            circle(cx - rx * 0.34, cy - ry * 0.34, radius * 0.18, rgba(255, 255, 255, 215));
        }
    }

    if flash > 0.0 {
        circle(cx, cy, radius * (1.0 + flash * 0.45), rgba(255, 255, 255, (flash * 195.0) as u8));
    }

    // 4. Compact, expressive LocoRoco face (Ref Images 1, 2, 3!)
    let mood = match form {
        Form::Blaze | Form::Water => FaceMood::Singing,
        Form::Ceramic => FaceMood::Fierce,
        Form::Mud => FaceMood::Focused,
        _ => FaceMood::Happy,
    };
    draw_loco_face(cx, cy + 2.0, (radius / 20.0).clamp(0.62, 1.3), facing, mood);
}

/// Clean hand-drawn white oval mural bubble floating in the world (Ref Image 2 style — zero grey UI boxes!).
fn draw_mural_bubble(cx: f32, cy: f32, kind: MuralKind, time: f32) {
    let rx = 64.0;
    let ry = 30.0;
    let bob = (time * 2.0 + cx * 0.01).sin() * 3.0;
    let cy = cy + bob;
    ellipse(cx, cy, rx, ry, rgba(255, 255, 255, 238));
    ellipse_lines(cx, cy, rx, ry, rgb(42, 38, 44));

    let phase = (time * 1.4) % 1.0;
    let arrow = rgb(62, 56, 62);
    draw_play_icon(cx, cy, 6.5, arrow);

    match kind {
        MuralKind::WaterPipe => {
            draw_element_icon(cx - 32.0, cy, 13.0, Element::Water, true);
            rounded_rect(cx + 14.0, cy - 9.0, 34.0, 18.0, 0.6, rgba(24, 154, 238, 95));
            circle(cx + 19.0 + phase * 24.0, cy, 5.5, rgb(24, 154, 238));
        }
        MuralKind::WindGlide => {
            draw_element_icon(cx - 32.0, cy, 13.0, Element::Wind, true);
            circle(cx + 30.0, cy + 12.0 - phase * 24.0, 9.0, rgb(122, 228, 198));
        }
        MuralKind::WaterWindMill => {
            draw_element_icon(cx - 34.0, cy, 12.0, Element::Water, true);
            draw_element_icon(cx + 30.0, cy, 13.0, Element::Wind, true);
        }
        MuralKind::FireThorns => {
            draw_element_icon(cx - 32.0, cy, 13.0, Element::Fire, true);
            draw_moja_puff(cx + 30.0, cy, 12.0 * (1.0 - phase * 0.55), time, false);
        }
        MuralKind::FireWindBlaze => {
            draw_element_icon(cx - 40.0, cy, 10.5, Element::Fire, true);
            line_ex(cx - 26.0, cy, cx - 20.0, cy, 2.2, arrow);
            line_ex(cx - 23.0, cy - 3.0, cx - 23.0, cy + 3.0, 2.2, arrow);
            draw_element_icon(cx - 11.0, cy, 10.0, Element::Wind, true);
            draw_element_icon(cx + 30.0, cy, 15.0 + phase * 3.5, Element::Fire, true);
        }
        MuralKind::WaterExtinguish => {
            draw_element_icon(cx - 32.0, cy, 13.0, Element::Water, true);
            draw_element_icon(cx + 30.0, cy, 12.0, Element::Fire, phase < 0.45);
        }
        MuralKind::MudStairs => {
            draw_element_icon(cx - 40.0, cy, 10.0, Element::Water, true);
            draw_element_icon(cx - 18.0, cy, 10.0, Element::Earth, true);
            draw_shape_icon(cx + 30.0, cy, 14.0, ShapeKind::Stairs, rgb(146, 94, 48));
        }
        MuralKind::CeramicBridge => {
            draw_shape_icon(cx - 38.0, cy, 11.0, ShapeKind::Bridge, rgb(146, 94, 48));
            draw_element_icon(cx - 14.0, cy, 10.0, Element::Fire, true);
            draw_shape_icon(cx + 30.0, cy, 14.0, ShapeKind::Bridge, rgb(224, 64, 38));
        }
        MuralKind::WorkshopGear => {
            draw_shape_icon(cx - 38.0, cy, 11.0, ShapeKind::Gear, rgb(146, 94, 48));
            draw_element_icon(cx - 14.0, cy, 10.0, Element::Fire, true);
            draw_shape_icon(cx + 30.0, cy, 14.0, ShapeKind::Gear, rgb(224, 64, 38));
        }
        MuralKind::FinalPurify => {
            for (k, e) in Element::ALL.into_iter().enumerate() {
                draw_element_icon(cx - 36.0 + k as f32 * 24.0, cy, 10.0, e, true);
            }
        }
    }
}

/// Minimalist floating LocoRoco fruit HUD (ZERO glossy modern app pill boxes!).
fn draw_hud(w: &World, v: Viewport) {
    // Top-left: 4 floating elemental berries directly in the sky!
    let base_x = 30.0;
    let base_y = 30.0;
    for (i, e) in Element::ALL.into_iter().enumerate() {
        let cx = base_x + i as f32 * 38.0;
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
        let r = if active { 16.5 } else { 13.0 };
        if active {
            circle(cx, cy, r + 3.5, rgb(255, 206, 18));
        }
        if unlocked {
            circle(cx, cy, r, element_color(e));
            draw_element_glyph_white(cx, cy, r * 0.65, e);
        } else {
            circle_ring(cx, cy, r - 2.2, r, rgba(142, 152, 166, 165));
        }
    }

    // Top-right: Rescued companion smiles (tiny golden LocoRoco faces!)
    let mut rx = v.virtual_w - 26.0;
    for npc in w.level.npcs.iter().rev() {
        if npc.rescued {
            circle(rx, 28.0, 13.5, rgb(255, 206, 18));
            draw_loco_face(rx, 29.0, 0.56, 0.0, FaceMood::Singing);
        } else {
            circle(rx, 28.0, 11.5, rgba(255, 255, 255, 190));
            circle_ring(rx, 28.0, 9.8, 11.8, rgba(84, 78, 86, 130));
        }
        rx -= 32.0;
    }

    // Learned shape bubbles right beneath companions
    if w.player.unlocked_shapes != 0 {
        let mut sx = v.virtual_w - 26.0;
        for shape in ShapeKind::ALL.into_iter().rev() {
            if !w.player.has_shape(shape) {
                continue;
            }
            let sel = w.player.selected_shape == Some(shape);
            circle(sx, 62.0, if sel { 15.0 } else { 12.0 }, if sel { rgb(255, 206, 18) } else { rgb(255, 255, 255) });
            circle_ring(sx, 62.0, if sel { 13.5 } else { 10.8 }, if sel { 15.2 } else { 12.2 }, rgb(54, 48, 52));
            let col = if w.player.form == Form::Ceramic { rgb(218, 62, 38) } else { rgb(142, 92, 48) };
            draw_shape_icon(sx, 62.0, 8.8, shape, col);
            sx -= 32.0;
        }
    }

    // Bottom-center tiny stage progress dots
    let dot_start = v.virtual_w * 0.5 - 45.0;
    for i in 0..6 {
        let cur = i == w.level.index;
        circle(
            dot_start + i as f32 * 18.0,
            v.virtual_h - 14.0,
            if cur { 5.2 } else { 3.2 },
            if cur { rgb(255, 206, 18) } else { rgba(255, 255, 255, 165) },
        );
    }
}

fn draw_pause_overlay(app: &App, v: Viewport) {
    rounded_rect(0.0, 0.0, v.virtual_w, v.virtual_h, 0.0, rgba(24, 20, 32, 120));
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.5;
    ellipse(cx, cy, 185.0, 74.0, rgb(255, 255, 255));
    ellipse_lines(cx, cy, 185.0, 74.0, rgb(36, 32, 38));
    for i in 0..4 {
        let bx = cx - 114.0 + i as f32 * 76.0;
        let sel = i == app.pause_cursor;
        let bg = if sel { rgb(255, 206, 18) } else { rgb(238, 240, 244) };
        circle(bx, cy, if sel { 30.0 } else { 24.0 }, bg);
        let fg = rgb(32, 28, 34);
        match i {
            0 => draw_play_icon(bx + 2.0, cy, 14.0, fg),
            1 => draw_restart_icon(bx, cy, 15.0, fg),
            2 => draw_stages_icon(bx, cy, 15.0, fg),
            _ => draw_sound_icon(bx, cy, 14.0, app.save.muted, fg),
        }
    }
}

fn draw_clear_overlay(w: &World, v: Viewport) {
    let cx = v.virtual_w * 0.5;
    let cy = v.virtual_h * 0.42;
    let pop = (w.clear_timer * 3.5).min(1.0);
    ellipse(cx, cy, 162.0 * pop, 78.0 * pop, rgb(255, 255, 255));
    ellipse_lines(cx, cy, 162.0 * pop, 78.0 * pop, rgb(36, 32, 38));
    if pop > 0.7 {
        let n = w.level.npcs.len().max(1);
        for (i, npc) in w.level.npcs.iter().enumerate() {
            let nx = cx - ((n - 1) as f32 * 26.0) + i as f32 * 52.0;
            let hop = (w.time * 7.0 + i as f32).sin().abs() * 8.0;
            let col = if npc.rescued { rgb(255, 206, 18) } else { rgb(212, 216, 224) };
            circle(nx, cy - 18.0 - hop, 17.0, col);
            draw_loco_face(nx, cy - 17.0 - hop, 0.72, 0.0, if npc.rescued { FaceMood::Singing } else { FaceMood::Happy });
        }
        let pulse = 1.0 + (w.time * 5.0).sin() * 0.08;
        circle(cx, cy + 32.0, 22.0 * pulse, rgb(255, 148, 0));
        draw_play_icon(cx + 3.0, cy + 32.0, 12.0, rgb(255, 255, 255));
    }
}

/// Full-bleed 512x512 Store Icon: authentic LocoRoco Kulche-yellow fluid hero surrounded
/// by vivid 4-element petals, confetti bits & paper-cut teal sky!
fn draw_store_icon(v: Viewport, time: f32) {
    unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
    let w = v.virtual_w;
    let h = v.virtual_h;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let half = w.min(h) * 0.5;

    // Bright paper-cut LocoRoco backdrop with subtle scalloped top canopy
    rounded_rect(-4.0, -4.0, w + 8.0, h + 8.0, 0.0, rgb(254, 253, 248));
    draw_scalloped_canopy(w, 108.0, 20.0, 56.0, rgb(164, 224, 232), 2);
    // Warm orange spotted curved ground at bottom
    draw_spotted_terrain(-10.0, h - 102.0, w + 20.0, 120.0, rgb(255, 148, 0), rgb(255, 124, 0), rgb(255, 174, 24), rgb(18, 128, 146), true, time);
    draw_confetti_sky(w, 0.0, time, false);

    // Four element companions orbiting around our golden protagonist
    let orbit = [
        (Element::Water, -0.78f32),
        (Element::Wind, 0.78),
        (Element::Fire, 2.35),
        (Element::Earth, -2.35),
    ];
    for (e, ang) in orbit {
        let px = cx + ang.cos() * half * 0.66;
        let py = cy + ang.sin() * half * 0.62 - 6.0;
        circle(px, py, half * 0.28, element_color(e));
        draw_element_glyph_white(px, py, half * 0.16, e);
    }

    // Iconic golden-yellow LocoRoco protagonist dead-center with twin sprout hairs!
    draw_fluid_blob(cx, cy + 4.0, half * 0.48, 1.04, 0.96, Form::Origin, 0.12, time, 0.0);
    unsafe { ffi::EndMode2D() };
}

/// Full-bleed 1920x1080 16:9 Store Cover: lush LocoRoco picture-book panorama straight
/// out of Ref Images 1 & 2 (white sky, pastel scalloped canopy, confetti, dahlias,
/// spotted orange curved valley, iconic characters & NPCs!).
fn draw_store_cover(v: Viewport, time: f32) {
    unsafe { ffi::BeginMode2D(camera_for_screen(v)) };
    let pal = stage_palette(StageTheme::DripCreek, 1.0);
    draw_loco_backdrop(&pal, v, 0.0, time);

    let rcx = v.virtual_w * 0.5;
    let floor_y = 384.0;
    // Iconic curving warm-orange spotted valley (Ref Image 1!)
    draw_spotted_terrain(-20.0, floor_y, v.virtual_w + 40.0, 120.0, pal.terrain_base, pal.terrain_spot_a, pal.terrain_spot_b, pal.grass_tuft, true, time);
    circle(-24.0, floor_y - 68.0, 118.0, pal.terrain_base);
    circle(v.virtual_w + 24.0, floor_y - 68.0, 118.0, pal.terrain_base);
    circle(22.0, floor_y - 72.0, 32.0, pal.terrain_spot_a);
    circle(v.virtual_w - 22.0, floor_y - 72.0, 32.0, pal.terrain_spot_a);

    // Giant orange floating fruit island in mid-sky (Ref Image 2!)
    draw_spotted_terrain(rcx - 310.0, 238.0, 136.0, 56.0, pal.terrain_base, pal.terrain_spot_a, pal.terrain_spot_b, pal.grass_tuft, true, time);
    draw_spotted_terrain(rcx + 174.0, 248.0, 124.0, 56.0, pal.terrain_base, pal.terrain_spot_a, pal.terrain_spot_b, pal.grass_tuft, true, time);

    // Big red dahlias framing the valley (Ref Image 1!)
    draw_dahlia_flower(rcx - 250.0, floor_y, 146.0, -24.0, pal.flower_main, pal.flower_tip, time);
    draw_dahlia_flower(rcx + 245.0, floor_y, 152.0, 22.0, pal.flower_main, pal.flower_tip, time + 0.5);
    draw_dahlia_flower(rcx + 286.0, floor_y, 118.0, 28.0, pal.flower_main, pal.flower_tip, time + 1.1);

    // All 4 distinctive NPCs & Moja cameo
    let tubby = Npc::new(NpcKind::Tubby, rcx, floor_y - 24.0, rcx);
    let sprout = Npc::new(NpcKind::Sprout, rcx + 126.0, floor_y - 16.0, rcx);
    let puff = Npc::new(NpcKind::Puff, rcx + 224.0, 178.0, rcx);
    let artisan = Npc::new(NpcKind::Artisan, rcx - 178.0, floor_y - 19.0, rcx);
    draw_npc(&tubby, 0.0, 0.0, time);
    draw_npc(&sprout, 0.0, 0.0, time);
    draw_npc(&puff, 0.0, 0.0, time);
    draw_npc(&artisan, 0.0, 0.0, time);
    draw_moja_puff(rcx - 266.0, 166.0, 24.0, time, false);

    // Heroic arc of our golden Origin protagonist + Water, Wind, Blaze, Ceramic forms!
    draw_fluid_blob(rcx - 242.0, 212.0, 34.0, 1.04, 0.96, Form::Water, 0.9, time, 0.0);
    draw_fluid_blob(rcx - 98.0, 148.0, 36.0, 0.98, 1.04, Form::Wind, 0.6, time, 0.0);
    draw_fluid_blob(rcx, 196.0, 48.0, 1.03, 0.97, Form::Origin, 0.1, time, 0.0);
    draw_fluid_blob(rcx + 104.0, 148.0, 36.0, 1.04, 0.96, Form::Blaze, -0.6, time, 0.0);
    draw_fluid_blob(rcx + 236.0, 224.0, 34.0, 1.02, 0.98, Form::Ceramic, -0.9, time, 0.0);

    unsafe { ffi::EndMode2D() };
}
