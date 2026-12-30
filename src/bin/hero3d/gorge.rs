//! The first playable look of chapter 2: its roads as plain slabs, its six mechanisms at work. `gorge_world` moves them,
//! this file shows them.
use super::{
    actor::Actor,
    adhesion::{surface, UNDER_LEAVES},
    align_input, flat,
    garden::{rgb, tint},
    gorge_cast as cast,
    gorge_foes::{self as foes, CAGES},
    gorge_paint::Painted,
    gorge_scene::where_it_waits,
    gorge_story::Shot,
    gorge_tale::{self as tale, count},
    gorge_tour::Tour,
    gorge_travel::{draw_clouds, draw_map, LAMPS, REACH},
    gorge_works::{self as works, lift, TRACKS},
    gorge_world::{level, span, wedge, Greybox, BRIDGE_FALLS, GATE, GATE_OPENS, LATCHES, LATCH_STRIPS},
    hydro_surge::{OPENING, PONDS},
    input::{ActionInput, Controls},
    moisture_bloom::{crowns, fern_line, pads, Kind, DRINK, SOAKED, TRAIL, UNROLL},
    save::Save,
    seep_flume::{slits, way},
    sim::Form,
    view::View,
    waterfall_climb::{faces, Face, CURLS, WARNING},
    wind_draft::{Needs, DRAUGHTS, RIDGE, SAIL, TO_BASKET, TURN},
    world_spec::{smooth, SPRITE_TOTAL},
    world_spec_ch2::{gorge, leaf_sag, project, DeckLayer, How, Role, Step, CEILINGS, LEAVES, P, RIDES, STRETCHES},
};
use raylib_sys::{self as rl, Camera3D, Color, Vector3 as V};
use std::f32::consts::TAU;

pub fn run(actor: &Actor, controls: &mut Controls, capture: Option<&str>, frames: usize, speed: usize) {
    let mut world = Greybox::new();
    let mut save = Save::load();
    let autoplay = std::env::args().any(|arg| arg == "--autoplay");
    // `HERO_WIDE=1` shows more of the roads at once.
    let wide = std::env::var("HERO_WIDE").is_ok();
    let mut tour = autoplay.then(Tour::new);
    let mut told = String::new();
    // `HERO_SHOT=at:x,z,y`, as in chapter 1
    let spot = std::env::var("HERO_SHOT").ok().and_then(|shot| {
        let at: Vec<f32> = shot.strip_prefix("at:")?.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, z, y] = at[..] { Some((x, z, y)) } else { None }
    });
    match spot {
        Some(at) => world.put(at),
        None if capture.is_none() && !autoplay => world.read_from(&save),
        None => world.begin(),
    }
    if let Ok(scene) = std::env::var("HERO_STORY") {
        world.stage(&scene);
    }
    match std::env::var("HERO_FORM").as_deref() {
        Ok("water") => world.hero.switch_form(Form::Water, true),
        Ok("wind") => {
            world.hero.unlocked_forms = 3;
            world.hero.switch_form(Form::Wind, true)
        }
        _ => {}
    }
    // `ELEMENT_LOOK=plain` shows the roads as slabs and everything on them in plain shapes, as the rules see them.
    let mut painted = (std::env::var("ELEMENT_LOOK").as_deref() != Ok("plain")).then(Painted::new);
    if let Some(path) = capture {
        // `HERO_WALK=x,z` keeps the pad pushed that way until the picture is taken.
        let walks = std::env::var("HERO_WALK").ok().and_then(|way| {
            let (x, z) = way.split_once(',')?;
            Some(ActionInput { move_x: x.parse().ok()?, move_y: z.parse().ok()?, ..Default::default() })
        }).unwrap_or_default();
        for _ in 0..frames {
            let action = tour.as_mut().and_then(|t| t.next(&world, 1.0 / 60.0)).unwrap_or(walks);
            world.step(1.0 / 60.0, action, |_| {});
            painted.iter_mut().for_each(|p| p.step(1.0 / 60.0, &world));
        }
        draw(&world, actor, wide, painted.as_mut(), true);
        unsafe {
            super::gpu::flush();
            let file = std::ffi::CString::new(path).unwrap();
            let image = rl::LoadImageFromScreen();
            let saved = rl::ExportImage(image, file.as_ptr());
            rl::UnloadImage(image);
            assert!(saved, "could not export {path}");
            rl::EndDrawing();
        }
        return;
    }
    // Whoever is set down somewhere for a look does not overwrite a real journey.
    let keeps = !autoplay && spot.is_none() && std::env::var("HERO_STORY").is_err();
    let mut kept = world.milestones();
    let mut since = 0.0;
    while !unsafe { rl::WindowShouldClose() } {
        let dt = unsafe { rl::GetFrameTime() }.clamp(0.0, 0.05);
        controls.poll(dt, unsafe { rl::GetTime() });
        let raw = controls.sample_action();
        if raw.pause_pressed && !world.travel.open {
            break;
        }
        match tour.as_mut() {
            Some(tour) => {
                for _ in 0..speed {
                    let action = tour.next(&world, dt).unwrap_or_default();
                    world.step(dt, action, |_| {});
                    if !tour.lost().is_empty() && told != tour.lost() {
                        told = tour.lost().to_string();
                        println!("[autoplay] 走不下去了：{told}");
                    }
                }
                let now = tour.now();
                if now != told && tour.lost().is_empty() {
                    println!("[autoplay] {now}　风灵 {}/{SPRITE_TOTAL}　石灯 {}/5", world.sprites.count_ones(), world.lamps.count_ones());
                    told = now;
                }
            }
            // Over the map the pad points at the picture, not into the gorge.
            None => world.step(dt, if world.travel.open { raw } else { align_input(raw) }, |_| {}),
        }
        painted.iter_mut().for_each(|p| p.step(dt, &world));
        draw(&world, actor, wide, painted.as_mut(), false);
        unsafe { rl::EndDrawing() };
        // What counts is on the disk at once, everything else every few seconds.
        since += dt;
        if keeps && (kept != world.milestones() || since > 5.0 && world.stands()) {
            (kept, since) = (world.milestones(), 0.0);
            world.write_to(&mut save);
            save.store();
        }
    }
    if keeps {
        world.write_to(&mut save);
        save.store();
    }
}

pub(super) fn at((x, z, y): P) -> V {
    V::new(x, y, z)
}

/// The same on the map.
pub(super) fn paint_of(stretch: usize) -> Color {
    tint(rgb(shade(stretch)), 0.86)
}

/// Each wing in its own shade, so that one knows which road one sees above or below.
fn shade(stretch: usize) -> u32 {
    let plan = &STRETCHES[stretch];
    match plan.role {
        Role::Shortcut(_) => 0xB98B52,
        Role::Back => 0xA7ABA3,
        _ => match plan.name.as_bytes()[0] {
            b'E' => 0x8FB39A,
            b'W' => 0x86B4B8,
            b'N' => 0xB9BF8D,
            b'X' => 0xC4B7CE,
            _ => 0xC9C2AE,
        },
    }
}

/// The outline of a slab: straight sides, and a half circle round each end that no other piece of the road joins.
fn outline(l: &DeckLayer, (open_a, open_b): (bool, bool)) -> Vec<(f32, f32)> {
    const HALF: usize = 9;
    let turn = (l.b.1 - l.a.1).atan2(l.b.0 - l.a.0);
    let end = |(x, z, _): P, from: f32, round: bool| {
        let steps = if round { HALF } else { 1 };
        (0..=steps).map(move |k| from + k as f32 / steps as f32 * TAU * 0.5).map(move |a| (x + a.cos() * l.hw, z + a.sin() * l.hw))
    };
    end(l.b, turn - TAU * 0.25, open_b).chain(end(l.a, turn + TAU * 0.25, open_a)).collect()
}

/// Which ends of the layer `k` are free. Pieces of one road follow each other in the list.
fn free_ends(k: usize) -> (bool, bool) {
    let layers = &gorge().layers;
    let l = &layers[k];
    if l.a == l.b {
        return (true, true);
    }
    let road = |o: Option<&DeckLayer>| o.copied().filter(|o| o.stretch == l.stretch && o.a != o.b);
    (road(k.checked_sub(1).map(|i| &layers[i])).is_none_or(|o| o.b != l.a), road(layers.get(k + 1)).is_none_or(|o| o.a != l.b))
}

/// The wedge that fills the outer side of the bend after the layer `k`.
fn bend(k: usize) -> Option<[P; 3]> {
    let layers = &gorge().layers;
    let (l, o) = (&layers[k], layers.get(k + 1)?);
    if l.a == l.b || o.a == o.b || o.stretch != l.stretch || o.a != l.b {
        return None;
    }
    let way = |l: &DeckLayer| {
        let (dx, dz) = (l.b.0 - l.a.0, l.b.1 - l.a.1);
        let d = dx.hypot(dz);
        (dx / d, dz / d)
    };
    let ((ax, az), (bx, bz)) = (way(l), way(o));
    let out = if ax * bz - az * bx > 0.0 { l.hw } else { -l.hw };
    let (x, z, y) = l.b;
    Some([(x, z, y), (x + az * out, z - ax * out, y), (x + bz * out, z - bx * out, y)])
}

fn slab(k: usize, below: f32, alpha: f32) {
    let l = &gorge().layers[k];
    match l.mover {
        Some(leaf) if leaf < LEAVES => return leaf_blade(l, leaf, alpha),
        // The lifts are drawn with the mechanisms.
        Some(_) => return,
        None => {}
    }
    // What lies far below fades into the mist of the gorge.
    let mist = (below / 45.0).clamp(0.0, 0.75);
    let paint = |light: f32| {
        let c = tint(rgb(shade(l.stretch)), light);
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * mist) as u8;
        Color::new(mix(c.r, 0xD5), mix(c.g, 0xE4), mix(c.b, 0xE2), (alpha * 255.0) as u8)
    };
    let points = outline(l, free_ends(k));
    // Roads that meet at one height would flicker through each other.
    let lift = if STRETCHES[l.stretch].role == Role::Back { -0.03 } else { 0.006 * (l.stretch % 9) as f32 };
    let point = |(x, z): (f32, f32), down: f32| V::new(x, l.at(x, z).0 + lift - down, z);
    let middle = (0.5 * (l.a.0 + l.b.0), 0.5 * (l.a.1 + l.b.1));
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        let corner = |p: V| rl::rlVertex3f(p.x, p.y, p.z);
        for (k, &p) in points.iter().enumerate() {
            let q = points[(k + 1) % points.len()];
            let top = paint(1.0);
            rl::rlColor4ub(top.r, top.g, top.b, top.a);
            [point(middle, 0.0), point(q, 0.0), point(p, 0.0)].into_iter().for_each(corner);
            // The sides towards the sun are lighter.
            let facing = ((p.0 + q.0) * 0.5 - middle.0) * 0.4 + ((p.1 + q.1) * 0.5 - middle.1) * 0.9;
            let side = paint(if facing > 0.0 { 0.72 } else { 0.56 });
            rl::rlColor4ub(side.r, side.g, side.b, side.a);
            let (a, b, c, d) = (point(p, 0.0), point(q, 0.0), point(q, DeckLayer::THICK), point(p, DeckLayer::THICK));
            [a, b, c, a, c, d].into_iter().for_each(corner);
        }
        if let Some(wedge) = bend(k) {
            let top = paint(1.0);
            rl::rlColor4ub(top.r, top.g, top.b, top.a);
            let [m, p, q] = wedge.map(|p| at(p) + V::new(0.0, lift, 0.0));
            [m, p, q].into_iter().for_each(corner);
            let side = paint(0.64);
            rl::rlColor4ub(side.r, side.g, side.b, side.a);
            let down = V::new(0.0, DeckLayer::THICK, 0.0);
            [p, q, q - down, p, q - down, p - down].into_iter().for_each(corner);
        }
        rl::rlEnd();
    }
}

fn band(a: P, b: P, half: f32, color: Color) {
    let l = DeckLayer { a, b, hw: half, stretch: 0, unlock: 0, mover: None, surface: super::world_spec::SurfaceKind::Stone };
    let points = outline(&l, (true, true));
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        rl::rlColor4ub(color.r, color.g, color.b, color.a);
        let point = |(x, z): (f32, f32)| rl::rlVertex3f(x, l.at(x, z).0 + 0.03, z);
        let middle = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        for (k, &p) in points.iter().enumerate() {
            [middle, points[(k + 1) % points.len()], p].into_iter().for_each(point);
        }
        rl::rlEnd();
    }
}

/// Paints the frame; the caller ends it.
fn draw(world: &Greybox, actor: &Actor, wide: bool, painted: Option<&mut Painted>, still: bool) {
    let hero = &world.hero;
    let map = gorge();
    unsafe {
        let (w, h) = (rl::GetScreenWidth().max(1) as f32, rl::GetScreenHeight().max(1) as f32);
        let shot = world.story.shot(world.here()).unwrap_or(Shot { at: world.eye, zoom: 0.0, tilt: 0.0, share: 0.0 });
        let toward = |a: f32, b: f32| a + (b - a) * shot.share;
        let (x, z, y) = (toward(world.eye.0, shot.at.0), toward(world.eye.1, shot.at.1), toward(world.eye.2, shot.at.2));
        // Under a ceiling the camera comes down to look beneath its edge.
        let zoom = if wide { -2.6 } else if world.climb.is_some() { -1.6 } else { -0.6 };
        let ahead = if world.climb.is_some() { 1.6 } else { 0.7 };
        let tilt = if world.cling.is_some() { 0.55 } else { 0.0 };
        let view = View::of_tilted([x, y + ahead * (1.0 - shot.share), z], toward(zoom, shot.zoom), toward(tilt, shot.tilt), w / h);
        let cam = view.camera(0.0);
        // During a scene the camera may be far from him.
        let focus = if shot.share > 0.5 { shot.at } else { (hero.x, hero.z, hero.floor()) };
        if let Some(painted) = painted {
            let hidden = |middle: V, eye: V| {
                let sight = (eye - middle).normalize();
                let over = |l: &DeckLayer| {
                    let up = (l.a.2 + (l.b.2 - l.a.2) * 0.5 - middle.y) / sight.y;
                    (0.8..40.0).contains(&up) && l.at(middle.x + sight.x * up, middle.z + sight.z * up).1 < 0.5
                };
                map.layers.iter().filter(|l| l.mover.is_none() && l.open(hero.unlocked_platforms)).any(over)
            };
            painted.draw(world, actor, &view, focus, hidden, still.then_some(()), |_| {
                furnish(world, focus, true);
                ceilings(world);
            });
            return over_the_picture(world, &cam, w, h);
        }
        rl::BeginDrawing();
        rl::ClearBackground(rgb(0xD5E4E2));
        rl::BeginMode3D(cam);
        rl::rlDisableBackfaceCulling();
        flat::look_from(cam.position);
        let head = V::new(hero.x, hero.floor() + hero.height + 0.4, hero.z);
        let sight = (cam.position - head).normalize();
        // Whether a slab lies on the line of sight to him: it turns to glass.
        let hides = |l: &DeckLayer| {
            (1..=7).any(|k| {
                let off = (k as f32 - 4.0) * 0.45;
                let y = l.a.2 + (l.b.2 - l.a.2) * 0.5;
                let up = (y - head.y) / sight.y;
                up > 0.2 && up < 60.0 && {
                    let (x, z) = (head.x + sight.x * up + off, head.z + sight.z * up);
                    l.at(x, z).1 < 1.2
                }
            })
        };
        let reach = if wide { 90.0 } else { 45.0 };
        let reach = if shot.share > 0.0 { 70.0 } else { reach };
        let near = |l: &DeckLayer| l.at(focus.0, focus.1).1 < reach && (l.unlock == 0 || matches!(STRETCHES[l.stretch].role, Role::Shortcut(_)) && hero.unlocked_platforms & (1 << l.unlock) != 0);
        let shown = (0..map.layers.len()).filter(|&k| near(&map.layers[k]));
        let (glass, solid): (Vec<usize>, Vec<usize>) = shown.partition(|&k| shot.share < 0.5 && hides(&map.layers[k]));
        let below = |l: &DeckLayer| (head.y - l.a.2.max(l.b.2)).max(0.0);
        for &k in &solid {
            slab(k, below(&map.layers[k]), 1.0);
        }
        super::gpu::flush();
        rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
        for &(a, b, half) in map.waters() {
            band(a, b, half, rgb(0x3FB4D6).alpha(0.55));
        }
        furnish(world, focus, false);
        let shadow = if world.cling.is_some() || world.climb.is_some() { map.support_below(hero.x, hero.z, hero.floor() - 0.5, 0).0 } else { hero.floor() };
        let sole = V::new(hero.x, shadow + 0.04, hero.z);
        rl::DrawCylinderEx(sole, sole + V::new(0.0, 0.01, 0.0), 0.34, 0.34, 18, rgb(0x22302C).alpha(0.35));
        super::gpu::flush();
        rl::EndBlendMode();
        actor.draw_loading(hero, cam.position);
        super::gpu::flush();
        rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
        rl::rlDisableDepthMask();
        ceilings(world);
        for &k in &glass {
            slab(k, 0.0, 0.20);
        }
        super::gpu::flush();
        rl::rlEnableDepthMask();
        rl::EndBlendMode();
        rl::EndMode3D();
        over_the_picture(world, &cam, w, h);
    }
}

/// The map, the count, and the mist between two scenes.
fn over_the_picture(world: &Greybox, cam: &Camera3D, w: f32, h: f32) {
    draw_map(world, w, h);
    count(world, cam, w, h);
    draw_clouds(&world.travel.clouds, w, h);
    let mist = world.story.mist();
    if mist > 0.0 {
        unsafe { rl::DrawRectangle(0, 0, w as i32, h as i32, rgb(0xD5E4E2).alpha(mist)) };
    }
}

/// The wet undersides he may hang from.
fn ceilings(world: &Greybox) {
    for (k, &(a, b, half)) in CEILINGS.iter().enumerate() {
        let wet = world.damp(k) > 0.0;
        let veil = if in_the_way(world, k) { 0.25 } else { 1.0 };
        band(a, b, half, if wet { rgb(0x2BC4C9).alpha(0.38 * veil) } else { rgb(0x9A9D96).alpha(0.45 * veil) });
    }
}

pub(super) fn up(h: f32) -> V {
    V::new(0.0, h, 0.0)
}

pub(super) fn blend(a: u32, b: u32, t: f32) -> Color {
    let (a, b, t) = (rgb(a), rgb(b), t.clamp(0.0, 1.0));
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
    Color::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), 255)
}

pub(super) fn sheet(corners: [V; 4], color: Color) {
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        rl::rlColor4ub(color.r, color.g, color.b, color.a);
        for k in [0, 1, 2, 0, 2, 3] {
            rl::rlVertex3f(corners[k].x, corners[k].y, corners[k].z);
        }
        rl::rlEnd();
    }
}

pub(super) fn disc(at: V, r: f32, thick: f32, color: Color) {
    unsafe { rl::DrawCylinderEx(at, at + up(thick), r, r * 0.97, 24, color) };
}

/// A broad blade that hangs from a stem behind it and gives under his feet.
fn leaf_blade(l: &DeckLayer, leaf: usize, alpha: f32) {
    let sag = leaf_sag(leaf);
    let heart = at(l.a);
    let shape = |u: f32, side: f32| {
        // From the stem (-1) to the tip (1): it bends more towards the tip, and its edges droop.
        let wide = 1.75 * (1.0 - u * u).max(0.0).powf(0.55);
        let bend = sag * (0.55 + 0.45 * u) * (1.0 + 0.7 * u.max(0.0)) + 0.16 * side * side + 0.10 * u * u;
        heart + V::new(side * wide, -bend, u * 1.95)
    };
    let steps = 12;
    let tone = |k: usize, side: f32| {
        let c = tint(rgb(if side < 0.0 { 0x4E9A4A } else { 0x63AE52 }), 0.90 + 0.10 * (k % 2) as f32);
        Color::new(c.r, c.g, c.b, (alpha * 255.0) as u8)
    };
    for k in 0..steps {
        let (a, b) = (k as f32 / steps as f32 * 2.0 - 1.0, (k + 1) as f32 / steps as f32 * 2.0 - 1.0);
        for side in [-1.0, 1.0] {
            sheet([shape(a, 0.0), shape(b, 0.0), shape(b, side), shape(a, side)], tone(k, side));
        }
    }
    if alpha > 0.9 {
        flat::peg(shape(-1.0, 0.0), heart + V::new(0.0, 1.1, -3.6), 0.07, 0.13, 6, rgb(0x7A8F3C));
        flat::ball(shape(1.0, 0.0) - up(0.12), 0.09, rgb(0x9BE9F0));
    }
}

/// A small sign over something: which button or which form helps here.
pub(super) fn sign(at: V, time: f32, form: Option<Form>) {
    let p = at + up(1.9 + 0.12 * (time * 5.0).sin());
    match form {
        None => flat::peg(p, p + up(0.4), 0.0, 0.22, 4, rgb(0xFFFFFF)),
        Some(form) => {
            flat::ball(p, 0.24, rgb(0xFFFFFF));
            flat::ball(p + V::new(0.05, 0.05, 0.10), 0.18, rgb(match form {
                Form::Water => 0x35A9E0,
                Form::Wind => 0xBFEFE0,
                _ => 0x1C1E24,
            }));
        }
    }
}

/// A waterfall. Where the world is `painted` the water is there already, and only what is in it is drawn.
fn fall(f: &Face, world: &Greybox, painted: bool) {
    let time = world.time;
    if !painted {
        fall_water(f, time);
    }
    let high = f.high();
    for &(x, h) in &f.rocks {
        flat::egg(at(f.place(x, h)), 0.8, 0.62, rgb(0x6F7A70));
        flat::egg(at(f.place(x, h)) + up(0.22), 0.62, 0.42, rgb(0x7E9A62));
    }
    for &(a, b, h) in &f.vines {
        let mut last = at(f.place(a, h + 0.5));
        for n in 1..=8 {
            let u = n as f32 / 8.0;
            let next = at(f.place(a + (b - a) * u, h + 0.5 - 1.1 * (u * 3.0).sin() * u));
            flat::peg(last, next, 0.16, 0.14, 7, rgb(0x5F7F3A));
            last = next;
        }
    }
    for (k, &(x, h)) in f.whirls.iter().enumerate() {
        let on = f.whirl(time).is_some_and(|w| w == f.whirls[k]);
        for n in 0..if on { 14 } else { 4 } {
            let a = n as f32 * 0.9 - time * 9.0;
            let r = 0.12 + 0.06 * n as f32;
            flat::ball(at(f.place(x + a.cos() * r, h + a.sin() * r)), if on { 0.17 } else { 0.10 }, rgb(0xFFFFFF).alpha(if on { 0.95 } else { 0.5 }));
        }
    }
    let (x, h) = f.log(time);
    match h {
        Some(h) if h > 0.0 => {
            let (a, b) = (at(f.place(x - 0.75, h)), at(f.place(x + 0.75, h)));
            flat::peg(a, b, 0.26, 0.26, 10, rgb(0xB99A4E));
        }
        None => {
            // White water gives it away.
            let p = time.rem_euclid(f.logs) / WARNING;
            for k in 0..if painted { 0 } else { 5 } {
                flat::ball(at(f.place(x + (k as f32 - 2.0) * 0.3, high - 0.3 - 0.9 * p)), 0.20 + 0.16 * p, rgb(0xFFFFFF));
            }
            // Spray leaps where it comes over the edge.
            for k in 0..if painted { 22 } else { 0 } {
                let (a, u) = ((k as f32 * 2.4).sin(), (time * 2.2 + k as f32 * 0.37).fract());
                let q = f.place(x + a * (0.75 + 0.35 * u), high + 0.35 * p + (0.9 * u - 1.7 * u * u) * (0.4 + 0.6 * p));
                flat::ball(at(q), (0.05 + 0.07 * p) * (1.15 - u), rgb(0xF7FFFF).alpha(0.9 * (1.0 - u * u)));
            }
        }
        _ => {}
    }
    let climb = world.climb.as_ref().filter(|c| std::ptr::eq(&faces()[c.face], f));
    for (k, &h) in f.shrimps.iter().enumerate() {
        if climb.is_some_and(|c| c.rammed.contains(&k)) {
            continue;
        }
        let p = at(f.place(f.shrimp(k, time), h));
        // Before it spits it curls up and glows.
        let curl = (f.curl(k, time) / CURLS).min(1.0);
        let curl = if curl < 1.0 { curl } else { 0.0 };
        flat::egg(p, 0.42 - 0.10 * curl, 0.30 + 0.10 * curl, blend(0xC05A44, 0xFF9A5C, curl));
        for side in [-1.0, 1.0] {
            flat::ball(p + V::new(side * (0.34 - 0.14 * curl), 0.12 - 0.20 * curl, 0.2), 0.16, rgb(0xD98465));
        }
        if curl > 0.0 {
            flat::ball(p - up(0.34), 0.05 + 0.13 * curl, rgb(0xE8FAFF));
        }
    }
    for &(x, h, _) in climb.iter().flat_map(|c| &c.spits) {
        let p = at(f.place(x, h)) - V::new(f.into.0 * 0.2, 0.0, f.into.1 * 0.2);
        flat::ball(p, 0.20, rgb(0xFFFFFF));
        flat::peg(p, p + up(0.7), 0.13, 0.0, 6, rgb(0xE8FAFF).alpha(0.8));
    }
    if let Some(c) = climb.filter(|c| c.jet > 0.0) {
        for k in 1..6 {
            flat::ball(at(f.place(c.across, c.up - 0.4 * k as f32)), 0.26 - 0.035 * k as f32, rgb(0xFFFFFF));
        }
    }
}

/// A sheet of water with streaks that run down it.
fn fall_water(f: &Face, time: f32) {
    let edge = |x: f32, h: f32| at(f.place(x, h)) + V::new(f.into.0 * 0.5, 0.0, f.into.1 * 0.5);
    let high = f.high();
    sheet([edge(-f.half, 0.0), edge(f.half, 0.0), edge(f.half, high), edge(-f.half, high)], rgb(0x4FB6DC).alpha(0.62));
    // Streaks that run down
    for k in 0..(f.half * 5.0) as usize {
        let x = -f.half + 0.2 + k as f32 * 0.4;
        let pace = 6.0 + 2.5 * (k as f32 * 1.7).sin();
        for n in 0..(high / 4.0).ceil() as usize {
            let h = (n as f32 * 4.0 + k as f32 * 1.37 - time * pace).rem_euclid(high);
            let (a, b) = (edge(x, h), edge(x, (h + 1.3).min(high)));
            let near = V::new(-f.into.0 * 0.04, 0.0, -f.into.1 * 0.04);
            let side = V::new(f.along().0 * 0.05, 0.0, f.along().1 * 0.05);
            sheet([a - side + near, a + side + near, b + side + near, b - side + near], rgb(0xE8FAFF).alpha(0.75));
        }
    }
    for k in 0..9 {
        let x = -f.half + f.half * 2.0 * (k as f32 + 0.5) / 9.0;
        flat::ball(at(f.place(x, 0.1)) + up(0.15 * (time * 6.0 + k as f32).sin().abs()), 0.32, rgb(0xF3FCFF));
    }
}

/// He is on foot lower down and not beneath that ceiling: all it does is to hide him.
fn in_the_way(world: &Greybox, ceiling: usize) -> bool {
    let ((a, b, half), h) = (CEILINGS[ceiling], world.here());
    world.cling.is_none() && h.2 < a.2 - 2.0 && project(a, b, h.0, h.1).1 > half + 0.5
}

/// The mechanisms, creatures and finds. Where the world is `painted`, all that `gorge_scene` has models for is left out.
fn furnish(world: &Greybox, focus: P, painted: bool) {
    let (hero, map, time) = (&world.hero, gorge(), world.time);
    let here = world.here();
    let close = |p: P, reach: f32| level(p, here) < reach && (p.2 - here.2).abs() < 1.2;
    let seen = |p: P| level(p, focus) < 60.0;
    let water = hero.form == Form::Water;
    for (p, t) in &world.moisture.trail {
        disc(at(*p) + up(0.02), 0.24, 0.01, rgb(0x3C9CC8).alpha(0.4 * t / TRAIL));
    }
    for f in faces().iter().filter(|f| seen(f.foot)) {
        fall(f, world, painted);
        if close(f.foot, 3.0) && !water && world.climb.is_none() {
            sign(at(f.foot), time, Some(Form::Water));
        }
    }
    for (k, pad) in pads().iter().enumerate().filter(|(_, p)| seen(p.at)) {
        let p = at(pad.at);
        // Down in a moment, and a while of trembling after it
        let t = world.moisture.pressed[k];
        let press = 0.55 * (-5.0 * t).exp() * (t * 22.0).cos();
        match pad.kind {
            Kind::Moss => {
                let wet = (world.moisture.wet[k] / SOAKED * 4.0).min(1.0);
                let tall = (0.10 + 0.22 * wet) * (1.0 - press);
                if !painted { unsafe { rl::DrawCylinderEx(p + up(0.01), p + up(0.01 + tall), 1.2, 0.95, 24, blend(0x8C7A48, 0x2FA24C, wet)) } };
                if wet > 0.0 {
                    for n in 0..5 {
                        let a = n as f32 * 1.3 + 0.4;
                        flat::ball(p + V::new(a.cos() * 0.7, tall + 0.03, a.sin() * 0.7), 0.06, rgb(0xBDF3F2));
                    }
                } else if close(pad.at, 2.6) && !water {
                    sign(p, time, Some(Form::Water));
                }
            }
            // Once beaten the three lie in a row, flat, and spring; until then they are drawn where they fight.
            Kind::Frog => {
                if world.foes.has_won_summit() {
                    let flat_ = 0.45 * (1.0 - press.max(0.0)) - 0.03 * (time * 3.0).sin();
                    flat::egg(p + up(0.38 * flat_), 1.05, 0.55 * flat_, rgb(0x7FB04A));
                    [-0.35, 0.35].into_iter().for_each(|x| flat::ball(p + V::new(x, 0.70 * flat_ + 0.16, 0.45), 0.13, rgb(0x20261C)));
                }
            }
            Kind::Board => {
                let (ax, az) = pad.to.map_or((0.0, -1.0), |to| ((to.0 - pad.at.0) / level(pad.at, to), (to.1 - pad.at.1) / level(pad.at, to)));
                for side in [-0.5, -0.17, 0.17, 0.5] {
                    let q = p + V::new(-az * side, 0.0, ax * side);
                    flat::peg(q + V::new(-ax * 1.3, 0.08, -az * 1.3), q + V::new(ax * 1.3, 0.55 * (1.0 - press), az * 1.3), 0.14, 0.12, 8, rgb(0x6FAE5C));
                }
            }
        }
    }
    for (k, &(_, c)) in crowns().iter().enumerate().filter(|(_, c)| seen(c.1)) {
        cast::crown(at(c), world.moisture.crowns[k], time + k as f32);
    }
    for (k, l) in map.links.iter().enumerate().filter(|(_, l)| seen(l.from)) {
        let (a, b) = (at(l.from), at(l.to));
        let (ax, az) = way(l);
        match l.how {
            How::Flume => {
                for side in [-0.55_f32, -0.3, 0.0, 0.3, 0.55] {
                    let q = V::new(-az * side, side * side * 0.9 - 0.10, ax * side);
                    flat::peg(a + q, b + q, 0.17, 0.17, 6, if side == 0.0 { rgb(0x4DB9DC) } else { rgb(0xA9BE62) });
                }
                if close(l.from, 2.6) && !water {
                    sign(a, time, Some(Form::Water));
                }
            }
            How::Bridge => {
                let t = smooth(0.0, BRIDGE_FALLS, world.bridges[k]).powi(2);
                let turn = 1.25 * (1.0 - t);
                let long = level(l.from, l.to);
                // Its root lies on the far side.
                for side in [-0.9, -0.45, 0.0, 0.45, 0.9] {
                    let q = V::new(-az * side, 0.02, ax * side);
                    flat::peg(b + q, b + q + V::new(-ax * long * turn.cos(), long * turn.sin(), -az * long * turn.cos()), 0.22, 0.20, 8, rgb(0x9A7440));
                }
                let (post, fly) = (at(wedge(l)), world.bridges[k].min(1.2));
                let shake = if fly == 0.0 && world.works.shake > 0.0 { 0.08 * (time * 60.0).sin() } else { 0.0 };
                if fly < 1.2 {
                    let p = post + V::new(ax * 5.0 * fly + shake, 5.0 * fly - 7.0 * fly * fly, az * 5.0 * fly);
                    flat::peg(p, p + up(0.62), 0.32, 0.18, 6, rgb(0xE7D3A0));
                }
                if fly == 0.0 {
                    // The rope the wedge holds
                    let tip = b + V::new(-ax * long * turn.cos(), long * turn.sin(), -az * long * turn.cos());
                    flat::peg(post + up(0.5), tip, 0.035, 0.035, 5, rgb(0x7D5A34));
                    if close(l.from, 2.0) {
                        sign(post, time, Some(Form::Water));
                    }
                }
            }
            How::Fern => {
                let t = world.moisture.fern[k];
                let line = fern_line(t, level(l.from, l.to));
                let point = |(x, y): (f32, f32)| a + V::new(ax * x, y + (b.y - a.y) * (x / 7.0).clamp(0.0, 1.0), az * x);
                for n in 0..line.len() - 1 {
                    let s = n as f32 / 40.0;
                    let green = smooth(0.02 + 0.57 * s, 0.34 + 0.66 * s, t);
                    let stem = blend(0x9A6B32, 0x6FAE43, green);
                    let (p, q) = (point(line[n]), point(line[n + 1]));
                    flat::peg(p, q, 0.20 - 0.10 * s, 0.20 - 0.10 * (s + 0.025), 7, stem);
                    if n % 2 == 1 {
                        let open = smooth(0.32 + 0.72 * s, 0.60 + 0.75 * s, t);
                        let reach = (0.35 + 1.15 * open) * (std::f32::consts::PI * (0.08 + 0.9 * s)).sin().max(0.2);
                        for side in [-1.0, 1.0] {
                            let tip = p + V::new(-az * side * reach + ax * 0.35, 0.10 - 0.12 * open, ax * side * reach + az * 0.35);
                            sheet([p, p + (q - p) * 2.0, tip + (q - p), tip], blend(0x9C6A31, if side < 0.0 { 0x55944A } else { 0x3E8A44 }, green));
                        }
                    }
                }
                if t < DRINK && close(l.from, 2.6) && !water {
                    sign(a, time, Some(Form::Water));
                }
                debug_assert!(t <= UNROLL);
            }
            How::Lock | How::Pillar | How::Basket => draw_lift(world, map.lifts.iter().position(|&n| n == k).unwrap(), close(l.from, 2.6)),
            _ => {}
        }
    }
    // Cracks: a boulder across the road that leaves a hand's breadth
    for &(p, (ax, az), half) in slits().iter().filter(|s| seen(s.0)) {
        let q = V::new(-az * (half + 0.2), 0.95, ax * (half + 0.2));
        flat::peg(at(p) - V::new(q.x, -0.95, q.z), at(p) + q, 0.60, 0.60, 10, rgb(0x7C8279).alpha(0.80));
        if close(p, 2.4) && !water {
            sign(at(p) + V::new(-ax * 0.9, 0.0, -az * 0.9), time, Some(Form::Water));
        }
    }
    // Ponds, buds and waves
    for (k, &(m, _, _, basin)) in PONDS.iter().enumerate().filter(|(_, p)| seen(p.0)) {
        let bud = &world.surge.buds[k];
        let b = V::new(basin.0, m.2 - 0.1, basin.1);
        (0..14).for_each(|n| flat::ball(b + V::new((n as f32 * TAU / 14.0).cos() * 0.95, 0.05, (n as f32 * TAU / 14.0).sin() * 0.95), 0.17, rgb(0x868C82)));
        let p = V::new(bud.x, m.2 + 0.05 + 0.05 * (time * 2.0).sin(), bud.z);
        disc(p, 0.62, 0.03, rgb(0x4F9A58));
        let open = smooth(0.0, OPENING, bud.open);
        for n in 0..6 {
            let a = n as f32 * TAU / 6.0;
            let out = 0.10 + 0.50 * open;
            flat::peg(p + up(0.08), p + V::new(a.cos() * out, 0.62 - 0.32 * open, a.sin() * out), 0.15, 0.07, 6, rgb(0xF3C9D2));
        }
        if close(m, 4.5) && !water && bud.open == 0.0 {
            sign(V::new(m.0, m.2, m.1), time, Some(Form::Water));
        }
    }
    for ring in &world.surge.rings {
        for n in 0..40 {
            let point = |n: usize| {
                let a = n as f32 * TAU / 40.0;
                V::new(ring.at.0 + a.cos() * ring.r, ring.at.2 + 0.30, ring.at.1 + a.sin() * ring.r)
            };
            flat::peg(point(n), point(n + 1), 0.13, 0.13, 6, rgb(0xF2FCFF).alpha(1.0 - ring.r / 8.0));
        }
    }
    // What hangs from the ceilings, and the water that drips from the wet ones
    for (k, &(a, b, half)) in CEILINGS.iter().enumerate().filter(|(k, c)| seen(c.0) && !in_the_way(world, *k)) {
        // In the last second the drops grow scarce.
        let left = world.cling.as_ref().filter(|c| c.strip == k).map_or(world.damp(k), |c| c.left.min(world.damp(k)));
        let wet = left > 0.0;
        let (long, (ax, az)) = (level(a, b), ((b.0 - a.0) / level(a, b), (b.1 - a.1) / level(a, b)));
        for n in 0..(long * 1.6) as usize {
            let u = (n as f32 + 0.5) / (long * 1.6);
            let side = if n % 2 == 0 { 1.0 } else { -1.0 } * half * (0.72 + 0.22 * (n as f32 * 1.9).sin());
            let top = at(a) + (at(b) - at(a)) * u + V::new(-az * side, 0.0, ax * side);
            let size = 0.35 + 0.25 * (n as f32 * 2.7).sin().abs();
            flat::peg(top, top - up(size * 1.5), size * 0.42, 0.03, 7, if wet { rgb(0x5E9FA3) } else { rgb(0x9A9D96) });
            if wet && (left > 1.0 || n % 3 == 0) {
                let fall = (time * 0.8 + n as f32 * 0.37).fract();
                flat::ball(top - up(size * 1.5 + 3.2 * fall * fall), 0.07, rgb(0x6FD3EE));
            }
        }
    }
    if world.cling.is_some() {
        // His water spreads over the rock he hangs from.
        let p = V::new(hero.x, hero.floor(), hero.z);
        flat::peg(p + up(0.42), p + up(0.72), 0.26, 0.62, 16, rgb(0x2E9BE6));
        for n in 0..3 {
            let fall = (time * 1.3 + n as f32 / 3.0).fract();
            flat::ball(p + V::new(0.18 * (n as f32 - 1.0), -2.4 * fall * fall, 0.0), 0.06 * (1.2 - fall), rgb(0x6FD3EE));
        }
    }
    draw_works(world, &seen, &close);
    cast::draw(world, &seen, painted);
    for (k, &ring) in LATCHES.iter().enumerate().filter(|(_, r)| seen(**r)) {
        let t = world.latches[k];
        let swing = if t > 0.0 { 0.7 * (t * 16.0).sin() * (1.0 - t) } else { 0.05 * (time * 1.4).sin() };
        let (hung, _, _) = surface(LATCH_STRIPS[k]);
        let knot = V::new(ring.0, hung.2 - 0.05, ring.1);
        let hang = |down: f32, aside: f32| knot + V::new(swing.sin() * down + aside, -swing.cos() * down, 0.0);
        flat::peg(knot, hang(0.42, 0.0), 0.04, 0.04, 5, rgb(0x8A6436));
        (0..12).for_each(|n| {
            let a = n as f32 * TAU / 12.0;
            flat::ball(hang(0.66 + a.cos() * 0.22, a.sin() * 0.22), 0.075, if t > 0.0 { rgb(0xE8C35A) } else { rgb(0x8F958E) });
        });
        if world.cling.as_ref().is_some_and(|c| c.strip == LATCH_STRIPS[k]) && t == 0.0 && level(ring, here) < 1.3 {
            sign(at(ring) - up(3.2), time, None);
        }
    }
    // The shale gate, the draughts, the ridge and its sail
    if seen(GATE) {
        let slide = world.gate / GATE_OPENS;
        let p = at(GATE) + V::new(-0.9, 0.05, -1.7);
        flat::peg(p, p + V::new(1.8, 0.0, 0.0), 0.12, 0.12, 6, rgb(0x5D6468));
        flat::peg(p + V::new(-1.7 * slide, 0.75, 0.0), p + V::new(1.8 - 1.7 * slide, 0.75, 0.0), 0.62, 0.62, 4, rgb(0x6A7175));
        if close(GATE, 1.9) && world.gate == 0.0 && world.works.is_down(works::CAVE) {
            sign(at(GATE), time, None);
        }
        for n in 0..14 {
            let u = (n as f32 / 14.0 + time * 0.55).fract();
            let aside = ((n * 5 % 7) as f32 - 3.0) * 0.55;
            let (a, b) = (at(RIDGE.0), at(RIDGE.1));
            let p = a + (b - a) * u + V::new(aside * 0.7, 0.45 + (n % 4) as f32 * 0.4, -aside * 0.7);
            flat::peg(p, p + (b - a) * 0.11, 0.0, 0.045, 4, rgb(0xFFFFFF).alpha(0.9));
        }
        let s = at(SAIL) + V::new(1.0, 0.0, 0.6);
        flat::peg(s, s + up(3.2), 0.10, 0.08, 7, rgb(0x8A6436));
        let quarter = world.sail as f32 - 1.0 + smooth(0.0, TURN, world.sail_turns);
        let a = 2.4 + quarter * TAU * 0.25;
        let (c, z) = (a.cos(), a.sin());
        sheet([s + up(0.9), s + V::new(c * 2.0, 1.3, z * 2.0), s + V::new(c * 1.7, 2.9, z * 1.7), s + up(3.1)], rgb(0x5BA24C));
        for n in 0..4 {
            let u = (n as f32 / 4.0 + time * 0.9).fract();
            let p = s + V::new(-z * (0.5 + 4.0 * u), 1.4 + 0.4 * n as f32, c * (0.5 + 4.0 * u));
            flat::peg(p, p + V::new(-z * 0.5, 0.0, c * 0.5), 0.0, 0.05, 4, rgb(0xFFFFFF).alpha(1.0 - u));
        }
        if close(SAIL, 1.9) && world.sail != TO_BASKET {
            sign(at(SAIL), time, None);
        }
    }
    for d in DRAUGHTS.iter().filter(|d| seen(d.foot)) {
        let blows = match d.needs {
            Needs::Gate => world.gate >= GATE_OPENS,
            Needs::Nothing => true,
            Needs::Blessing => world.blessed,
        };
        for n in 0..if blows { 26 } else { 0 } {
            let u = (n as f32 * 0.0385 + time * 0.33).fract();
            let a = n as f32 * 2.4 + u * 7.0;
            let r = d.r * (0.35 + 0.6 * ((n * 7 % 10) as f32 / 10.0));
            let p = V::new(d.foot.0 + a.cos() * r, d.foot.2 + (d.top - d.foot.2) * u, d.foot.1 + a.sin() * r);
            flat::peg(p, p + up(0.7), 0.0, 0.06, 4, rgb(if d.needs == Needs::Blessing { 0xD9FFF0 } else { 0xFFFFFF }).alpha(0.9));
        }
        if blows && d.needs == Needs::Gate && close(d.foot, 2.4) && !water {
            sign(at(d.foot), time, Some(Form::Water));
        }
    }
    tale::draw(world, &seen, &close, painted);
    let lesson = world.story.intimate() > 0.2;
    // Painted, the line shows only to him who can take it: across the whole picture it would be nothing but a bar.
    let shows = |way: &[P]| !painted || level(way[0], here) < 9.0;
    for ride in RIDES.iter().filter(|r| !lesson && shows(r.way)).filter(|r| seen(r.way[0]) || seen(r.way[r.way.len() - 1])) {
        flat::peg(at(ride.way[0]) + up(0.02), at(ride.way[0]) + up(1.0), 0.16, 0.16, 8, rgb(0xB98B52));
        for w in ride.way.windows(2) {
            flat::peg(at(w[0]) + up(0.05), at(w[1]) + up(0.05), 0.07, 0.07, 6, rgb(0xB98B52));
        }
        if span(ride.way[0], here) < 2.2 {
            sign(at(ride.way[0]), time, None);
        }
    }
    for plan in STRETCHES {
        if let Role::Shortcut(bit) = plan.role {
            if span(plan.start, here) < 2.2 && hero.unlocked_platforms & (1 << bit) == 0 {
                sign(at(plan.start), time, None);
            }
        }
    }
    for (k, station) in map.stations.iter().enumerate().filter(|(_, s)| seen(s.at)) {
        // Several things at one place stand in a ring round it.
        let a = k as f32 * 2.4;
        match station.what {
            // Bellflowers, out of his reach
            Step::Prop(_) if !painted => {
                let p = at(map.verge(k));
                flat::peg(p - up(0.5), p, 0.22, 0.46, 9, rgb(0x868C82));
                for n in 0..5 {
                    let a = n as f32 * TAU / 5.0;
                    let nod = 0.06 * (time * 1.7 + n as f32).sin();
                    let tip = p + V::new(a.cos() * 0.22 + nod, 0.55 + 0.07 * (n % 3) as f32, a.sin() * 0.22);
                    flat::peg(p, tip, 0.025, 0.02, 4, rgb(0x6F9A3C));
                    flat::ball(tip, 0.08, rgb(0xE6C65C));
                }
            }
            Step::Sprite(n) if world.sprites & 1 << (n - 1) == 0 => {
                let free = world.is_free(n);
                let caged = CAGES.iter().any(|c| c.0 == n && !free);
                let p = where_it_waits(world, n) + up(1.0 + 0.12 * (time * 2.0 + a).sin());
                if !painted {
                    flat::ball(p, 0.32, rgb(if free || matches!(n, 11 | 15) { 0xA8EBD2 } else { 0x8FA8A0 }));
                }
                if !free && !caged && !matches!(n, 11 | 15) {
                    for i in 0..6 {
                        let a = i as f32 * TAU / 6.0;
                        let q = V::new(a.cos() * 0.5, 0.0, a.sin() * 0.5);
                        flat::peg(p + q - up(0.5), p + q * 0.5 + up(0.6), 0.04, 0.04, 5, rgb(0x8A6436));
                    }
                }
                if matches!(n, 5 | 10 | 14) && !painted {
                    flat::peg(p + up(0.28), p + up(0.5), 0.16, 0.24, 7, rgb(0xE9B93A));
                }
            }
            Step::Lamp(n) => {
                let p = at(LAMPS[n as usize]);
                let lit = world.lamps & 1 << n != 0;
                if !lit && level(LAMPS[n as usize], here) < REACH && world.story.scene.is_none() {
                    sign(p, time, None);
                }
                if !painted {
                    flat::peg(p, p + up(0.9), 0.2, 0.16, 6, rgb(0x7B807A));
                    flat::ball(p + up(1.1), 0.24, rgb(if lit { 0xFFD66B } else { 0x9AA09A }));
                }
                if lit && !painted {
                    // Warm light round the flame, and on the ground
                    flat::ball(p + up(1.1), 0.44 + 0.04 * (time * 5.0).sin(), rgb(0xFFE08A).alpha(0.38));
                    disc(p + up(0.05), 0.62, 0.01, rgb(0xFFE9A8).alpha(0.30));
                }
            }
            _ => {}
        }
    }
}

/// The shaft or the ropes of a lift, and the plate he stands on.
fn draw_lift(world: &Greybox, n: usize, close: bool) {
    let (l, time, all) = (lift(n), world.time, &world.works);
    let (a, risen) = (at(l.from), all.risen(n));
    let p = a + up(risen);
    let foam = |r: f32, k: usize| (0..k).for_each(|n| flat::ball(a + V::new((n as f32 * TAU / k as f32).cos() * r, 0.1 + 0.08 * (time * 9.0 + n as f32).sin(), (n as f32 * TAU / k as f32).sin() * r), 0.2, rgb(0xEEFBFF)));
    match l.how {
        How::Basket => {
            disc(p + up(0.03), 1.05, 0.10, rgb(0x9C7446));
            for n in 0..12 {
                let q = V::new((n as f32 * TAU / 12.0).cos() * 1.1, 0.0, (n as f32 * TAU / 12.0).sin() * 1.1);
                flat::peg(p + q, p + q + up(0.45), 0.05, 0.05, 5, rgb(0x7D5A34));
            }
            let runs = world.sail == TO_BASKET;
            for n in 0..4 {
                let a = n as f32 * TAU / 4.0 + if runs { time * 9.0 } else { 0.3 };
                flat::peg(p + up(2.6), p + up(2.6) + V::new(a.cos() * 1.5, 0.0, a.sin() * 1.5), 0.05, 0.22, 5, rgb(0x5FA050));
                flat::peg(p + V::new(a.cos().signum() * 0.8, 0.4, a.sin().signum() * 0.8), p + up(2.55), 0.02, 0.02, 4, rgb(0x7D5A34));
            }
            handle(world, works::CALL, if all.lifts[n].called { 1.0 } else { 0.0 }, all.lifts[n].t < 0.5);
        }
        How::Lock => {
            // Two chambers of water, and the raft on top
            if risen > 0.02 {
                unsafe { rl::DrawCylinderEx(a, p, 1.85, 1.85, 24, rgb(0x4DB4D8).alpha(0.75)) };
            }
            for n in 0..7 {
                let x = (n as f32 - 3.0) * 0.5;
                let half = (1.8_f32.powi(2) - x * x).max(0.1).sqrt();
                flat::peg(p + V::new(x, 0.02, -half), p + V::new(x, 0.02, half), 0.24, 0.24, 8, rgb(0xA47B45));
            }
            let lock = &all.lock;
            // Two marks on the wall show how high it will go.
            let post = a + V::new(-1.9, 0.0, -1.3);
            flat::peg(post - up(0.4), post + up(4.2), 0.20, 0.17, 7, rgb(0x868C82));
            for h in [1.9, 3.8] {
                flat::peg(post + V::new(-0.28, h, 0.12), post + V::new(0.28, h, 0.12), 0.07, 0.07, 6, if risen >= h - 0.05 { rgb(0x4DB4D8) } else { rgb(0xF1F4EC) });
            }
            for (gate, open) in [(works::LOW, lock.low_open), (works::HIGH, lock.high_open)] {
                handle(world, (gate.0, gate.1, gate.2 + if gate == works::HIGH { risen } else { 0.0 }), if open { 1.0 } else { 0.0 }, true);
            }
            handle(world, works::LOW_FROM_ABOVE, if lock.low_open { 1.0 } else { 0.0 }, risen > 0.1);
            // The lower gate, and what runs out under it
            let side = at(works::LOW) + V::new(1.0, 0.0, 0.8);
            flat::peg(side + up(if lock.low_open { 1.2 } else { 0.1 }), side + up(if lock.low_open { 2.2 } else { 1.1 }), 0.45, 0.45, 4, rgb(0x8A6436));
            if lock.low_open && (lock.level > 0.0 || all.has_lock_water() && lock.high_open) {
                (0..8).for_each(|n| {
                    let u = (time * 1.6 + n as f32 / 8.0).fract();
                    flat::ball(side + V::new(0.4 + 1.6 * u, 0.3 - 1.8 * u * u, 0.5 * (n as f32).sin()), 0.2, rgb(0xEEFBFF));
                });
            }
        }
        _ => {
            let runs = match STRETCHES[l.stretch].name {
                "E-02" => all.mill,
                "W-02" => world.latches[1] >= super::gorge_world::LATCH_SWINGS,
                _ => true,
            };
            disc(p + up(0.02), 1.15, 0.10, if runs { rgb(0x8FC2CF) } else { rgb(0xA5A79E) });
            if risen > 0.0 {
                flat::peg(a - up(0.4), p, 0.95, 0.95, 16, rgb(0x8E968E));
            }
            if runs {
                foam(1.3, if risen > 0.0 { 9 } else { 4 });
            }
            if !runs && close {
                // The wheel in its foot stands still.
                (0..3).for_each(|n| flat::peg(a + up(0.13), a + V::new((n as f32 * 2.1).cos() * 0.8, 0.13, (n as f32 * 2.1).sin() * 0.8), 0.05, 0.05, 5, rgb(0x6E746C)));
            }
        }
    }
}

/// A handle that stands (`0`) or lies (`1`), with the sign over it while it is of use.
fn handle(world: &Greybox, p: P, down: f32, useful: bool) {
    let foot = at(p);
    let turn = 1.1 * down - 0.2;
    disc(foot + up(0.02), 0.26, 0.16, rgb(0x868C82));
    let tip = foot + V::new(turn.sin() * 0.9, 0.15 + turn.cos() * 0.9, 0.0);
    flat::peg(foot + up(0.15), tip, 0.06, 0.05, 6, rgb(0x8A6436));
    flat::ball(tip, 0.11, rgb(0xD9553F));
    if useful && level(p, world.here()) < 1.5 && (p.2 - world.here().2).abs() < 1.0 {
        sign(foot, world.time, None);
    }
}

fn boulder(p: P, turn: f32) {
    let c = at(p) + up(works::BALL);
    flat::ball(c, works::BALL, rgb(0x8B938A));
    for n in 0..3 {
        let a = turn + n as f32 * TAU / 3.0;
        flat::ball(c + V::new(0.12, a.sin() * 0.42, a.cos() * 0.42), 0.20, rgb(0x74935A));
    }
}

/// Everything of `gorge_works` that is not a lift.
fn draw_works(world: &Greybox, seen: &impl Fn(P) -> bool, close: &impl Fn(P, f32) -> bool) {
    let (all, time, here) = (&world.works, world.time, world.here());
    let drop = |a: V, b: V, n: usize| {
        let u = (time * 0.9 + n as f32 / 7.0).fract();
        flat::ball(a + (b - a) * u, 0.13, rgb(0xDDF6FF));
    };
    // The dials: a groove points where the water runs, and there it falls.
    for (k, dial) in all.dials.iter().enumerate().filter(|(k, _)| seen(works::DIALS[*k])) {
        let c = at(works::DIALS[k]);
        disc(c + up(0.02), 0.95, 0.22, rgb(0x9AA39A));
        let a = (dial.at as f32 - 1.0 + smooth(0.0, works::DIAL_TURNS, dial.since)) * TAU * 0.25 + if k == works::EAST { 2.6 } else { 0.2 };
        flat::peg(c + up(0.27), c + V::new(a.cos() * 0.9, 0.27, a.sin() * 0.9), 0.14, 0.14, 6, rgb(0x55B7DA));
        flat::peg(c + V::new(-a.cos() * 0.3, 0.45, -a.sin() * 0.3), c + V::new(-a.cos() * 1.5, 0.45, -a.sin() * 1.5), 0.10, 0.08, 6, rgb(0x8A6436));
        let runs = dial.since >= works::DIAL_TURNS && dial.at != 3;
        if runs {
            let out = c + V::new(a.cos() * 1.0, 0.2, a.sin() * 1.0);
            let end = match (k, dial.at) {
                (works::WEST, 1) => V::new(-76.6, -5.9, 63.7),
                (works::EAST, 1) => at(works::HIGH) + V::new(-0.8, 0.2, -0.8),
                _ => out + V::new(a.cos() * 1.5, -6.0, a.sin() * 1.5),
            };
            flat::peg(out, end, 0.16, if dial.flows() { 0.34 } else { 0.05 }, 9, rgb(0x6CC9E6).alpha(0.75));
            (0..7).for_each(|n| drop(out, end, n));
        }
        if close(works::DIALS[k], 1.8) && dial.at != 1 {
            sign(c, time, None);
        }
    }
    // What stops up the lower channel, seen from the bridge
    if seen(works::PLUG) {
        let p = at(works::PLUG);
        let broken = all.is_unplugged();
        flat::peg(p - up(1.0), p + up(0.02), 1.25, 1.15, 12, rgb(0x7E8478));
        for n in 0..5 {
            let x = (n as f32 - 2.0) * 0.34;
            let lean = if broken { 1.2 * (n as f32 - 2.0) } else { 0.0 };
            flat::peg(p + V::new(x, 0.0, 0.0), p + V::new(x + lean, if broken { 0.25 } else { 1.3 }, if broken { 0.9 } else { 0.0 }), 0.17, 0.17, 8, rgb(0xC9A55A));
        }
        if broken {
            flat::peg(p + V::new(0.0, 0.2, -0.6), p + V::new(-1.2, -1.6, 3.0), 0.30, 0.5, 9, rgb(0x6CC9E6).alpha(0.75));
        }
    }
    for (k, ball) in all.balls.iter().enumerate().filter(|(k, _)| seen(TRACKS[*k].way[0])) {
        for w in TRACKS[k].way.windows(2) {
            flat::peg(at(w[0]) + up(0.02), at(w[1]) + up(0.02), 0.13, 0.13, 6, rgb(0x7E8478));
        }
        let (mut p, _) = TRACKS[k].at(ball.s);
        if k == works::BRIDGE_BALL && ball.home > 0.0 {
            p.2 = (p.2 - 9.5 * ball.home * ball.home).max(works::PLUG.2);
            p.1 += 0.5 * ball.home.min(1.0);
        } else if k == works::CAVE_BALL && ball.home > 0.0 {
            p.2 -= 0.12;
        }
        boulder(p, ball.s / works::BALL);
    }
    for (k, scale) in works::SCALES.iter().enumerate().filter(|(_, s)| seen(**s)) {
        let s = at(*scale);
        let dip = if all.is_down(k) { 0.24 } else if level(*scale, here) < 0.9 && world.stands() { 0.05 } else { 0.0 };
        // The other pan hangs over the brink.
        let arm = [V::new(2.4, 0.0, -1.0), V::new(1.9, 0.0, -1.5), V::new(2.5, 0.0, 0.4)][k];
        disc(s + up(0.03), 0.85, 0.16 - dip * 0.5, rgb(0x9BA193));
        flat::peg(s + up(0.25 - dip), s + arm + up(0.25 + dip * 2.0), 0.13, 0.13, 6, rgb(0x7D5A34));
        disc(s + arm + up(0.25 + dip * 2.0), 0.7, 0.14, rgb(0x9BA193));
        if k != works::CAVE && !all.sprung[k] && close(*scale, 2.2) {
            sign(s, time, Some(Form::Ink));
        }
    }
    // The side gate before the last chasm
    if seen(works::SIDE_GATE) {
        let p = at(works::SIDE_GATE);
        let open = smooth(0.0, 0.65, all.side_gate);
        flat::peg(p + V::new(0.5, 0.75 + 0.9 * open, -0.9), p + V::new(0.5, 0.75 + 0.9 * open, 0.9), 0.55, 0.55, 4, rgb(0x6A7175));
        if all.sprung[works::GATE_SCALE] {
            (0..10).for_each(|n| flat::ball(p + V::new(-0.2, 0.9 + 0.2 * (n as f32 * TAU / 10.0).cos(), 0.2 * (n as f32 * TAU / 10.0).sin()), 0.06, rgb(0xE8C35A)));
            if close(works::SIDE_GATE, 1.7) && all.side_gate == 0.0 {
                sign(p, time, None);
            }
        }
        for n in 0..if all.side_gate > 0.3 && all.side_gate < 6.0 { 12 } else { 0 } {
            let u = (n as f32 / 12.0 + time * 0.8).fract();
            let q = V::new(6.6 + 0.3 * (n % 5) as f32, 17.4 + 0.2 * (n % 4) as f32 - u, -7.0 + 8.5 * u);
            flat::peg(q, q + V::new(0.1, -0.1, 0.7), 0.0, 0.05, 4, rgb(0xFFFFFF).alpha(0.9));
        }
    }
    // The leaf that pours
    let (leaf, _, _) = surface(UNDER_LEAVES + works::BUCKET);
    if seen(leaf) {
        let (tip, bend) = (at(works::Works::tip()), all.bend());
        let lip = tip + V::new(0.41 * 0.9, -1.3 * bend, -0.91 * 0.9);
        flat::egg(tip + V::new(0.15, 0.15 - 0.5 * bend, -0.35), 0.75, 0.30, rgb(0x58B7D8));
        flat::peg(at(leaf) + up(0.1), lip, 0.10, 0.16, 7, rgb(0x6F9A3C));
        if (0.1..1.6).contains(&all.poured) {
            let far = smooth(0.1, 0.6, all.poured);
            flat::peg(lip, lip + V::new(0.2 * far, -(2.2 * far), -0.6 * far), 0.24, 0.45, 10, rgb(0x6CC9E6).alpha(0.8));
        }
        if world.cling.as_ref().is_some_and(|c| c.strip == UNDER_LEAVES + works::BUCKET) && all.poured == 0.0 {
            flat::ball(tip - up(0.5 + 0.1 * (time * 6.0).sin()), 0.12, rgb(0xDDF6FF));
        }
    }
    // Small jellies under the wet
    for (k, &(strip, _)) in works::JELLIES.iter().enumerate() {
        let p = works::jelly(k, all.time);
        if !seen(p) {
            continue;
        }
        if all.gone[k] > 0.0 {
            let t = 8.0 - all.gone[k];
            (0..if t < 0.8 { 6 } else { 0 }).for_each(|n| {
                let a = n as f32 * TAU / 6.0;
                flat::ball(at(p) + V::new(a.cos() * 2.2 * t, -3.0 * t * t, a.sin() * 2.2 * t), 0.14, rgb(0xBDF3F2));
            });
            continue;
        }
        let squash = 0.05 * (time * 4.0 + strip as f32).sin();
        flat::egg(at(p), 0.42 + squash, 0.32 - squash, rgb(0x3AA7B8));
        (0..5).for_each(|n| {
            let a = n as f32 * TAU / 5.0;
            let q = at(p) + V::new(a.cos() * 0.25, -0.15, a.sin() * 0.25);
            flat::peg(q, q + V::new(0.08 * (time * 3.0 + a).sin(), -0.45, 0.0), 0.05, 0.02, 5, rgb(0x7FD6DE));
        });
    }
    if seen(works::MOTHER) {
        draw_hall(world);
    }
    if seen(works::BELLS[2]) {
        draw_bells(world);
    }
    draw_rings(world);
    for (k, &(p, (ax, az), half)) in works::DOORS.iter().enumerate().filter(|(_, d)| seen(d.0)) {
        let sunk = 2.6 * smooth(0.0, works::DOOR_SINKS, all.doors[k]);
        for n in 0..4 {
            let side = (n as f32 - 1.5) * half * 0.5;
            let q = at(p) + V::new(-az * side, -sunk, ax * side);
            if sunk < 2.5 {
                flat::peg(q - up(0.2), q + up(2.1 - 0.15 * (n % 2) as f32), 0.52, 0.46, 6, rgb(if n % 2 == 0 { 0x858B84 } else { 0x7A8079 }));
            }
        }
    }
}

/// Three stalactites, and the big jelly between them.
fn draw_hall(world: &Greybox) {
    let (all, time) = (&world.works, world.time);
    for (k, c) in works::CHIMES.iter().enumerate() {
        let t = all.swing[k];
        let swing = 0.5 * (t * 9.0).sin() * (-1.1 * t).exp();
        let top = V::new(c.0, 35.5, c.1);
        let tip = top + V::new(swing.sin() * 1.5, -1.5 * swing.cos(), 0.0);
        flat::peg(top, tip, 0.42, 0.10, 9, if all.lit[k] { rgb(0xF0CF6A) } else { rgb(0xB8C4B4) });
        if !all.lit[k] && all.shaken == 0.0 {
            flat::ball(tip - up(1.6 * (time * 0.9 + k as f32 * 0.33).fract()), 0.08, rgb(0x6FD3EE));
        }
    }
    if all.rounds >= works::ROUNDS && all.shaken > 4.0 {
        return;
    }
    let p = at(works::MOTHER) + up(all.mother_height() + 0.3);
    let belly = all.shows_belly();
    let swell = if belly { 0.0 } else { 1.0 - (world.foes.spit_in / foes::SPIT_SWELLS).clamp(0.0, 1.0) };
    flat::egg(p, 1.15 + 0.28 * swell, if belly { 0.55 } else { 0.8 + 0.18 * swell }, rgb(if belly { 0xF2C9CF } else { 0x2F8FA6 }));
    // Three warts: one goes out with every round.
    for n in 0..works::ROUNDS {
        let a = n as f32 * TAU / 3.0;
        flat::ball(p + V::new(a.cos() * 0.8, 0.35, a.sin() * 0.8), 0.18, rgb(if n < all.rounds { 0x54666A } else { 0xF0CF6A }));
    }
    for n in 0..9 {
        let a = n as f32 * TAU / 9.0;
        let q = p + V::new(a.cos() * 0.8, -0.2, a.sin() * 0.8);
        let long = if belly { V::new(a.cos() * 0.8, 0.35, a.sin() * 0.8) } else { V::new(0.15 * (time * 2.0 + a).sin(), -1.0, 0.15 * (time * 2.3 + a).cos()) };
        flat::peg(q, q + long, 0.10, 0.04, 6, rgb(0x62BECB));
    }
    if belly {
        disc(at(works::MOTHER) + up(0.24), 1.5, 0.01, rgb(0x1C1E24).alpha(0.25));
    }
}

/// Two sails, three bells, and how long they have sounded together.
fn draw_bells(world: &Greybox) {
    let (all, time) = (&world.works, world.time);
    let sounds = all.rings_now();
    for (k, sail) in works::SAILS.iter().enumerate() {
        let s = at(*sail);
        flat::peg(s, s + up(3.0), 0.10, 0.08, 7, rgb(0x8A6436));
        let bell = at(works::BELLS[k]);
        let aim = (bell.z - s.z).atan2(bell.x - s.x);
        let quarter = all.sails[k].0 as f32 - 1.0 + smooth(0.0, works::SAIL_TURNS, all.sails[k].1) - works::AIM[k] as f32;
        let a = aim + quarter * TAU * 0.25;
        // The leaf stands across the wind it sends on.
        let (c, z) = (-a.sin(), a.cos());
        for side in [-1.0, 1.0] {
            sheet([s + up(0.8), s + V::new(c * 1.5 * side, 1.3, z * 1.5 * side), s + V::new(c * 1.3 * side, 2.6, z * 1.3 * side), s + up(2.9)], rgb(if side < 0.0 { 0x5BA24C } else { 0x6BB05A }));
        }
        for n in 0..6 {
            let u = (n as f32 / 6.0 + time * 0.8).fract();
            let q = s + V::new(a.cos() * (0.4 + 4.6 * u), 1.2 + 0.3 * (n % 3) as f32, a.sin() * (0.4 + 4.6 * u));
            flat::peg(q, q + V::new(a.cos() * 0.6, 0.0, a.sin() * 0.6), 0.0, 0.05, 4, rgb(0xFFFFFF).alpha(1.0 - 0.7 * u));
        }
        if level(*sail, world.here()) < 1.8 && !sounds[k] {
            sign(s, time, if world.hero.form == Form::Ink { None } else { Some(Form::Ink) });
        }
    }
    for (k, bell) in works::BELLS.iter().enumerate() {
        let b = at(*bell);
        for side in [-0.8, 0.8] {
            flat::peg(b + V::new(side, 0.0, 0.0), b + V::new(side * 0.9, 2.7, 0.0), 0.14, 0.12, 7, rgb(0x868C82));
        }
        flat::peg(b + V::new(-0.95, 2.7, 0.0), b + V::new(0.95, 2.7, 0.0), 0.13, 0.13, 7, rgb(0x868C82));
        for n in 0..3 {
            let swing = if sounds[k] { 0.22 * (time * 7.0 + n as f32).sin() } else { 0.02 * (time * 1.3).sin() };
            let top = b + V::new((n as f32 - 1.0) * 0.45, 2.6, 0.0);
            let long = 1.2 + 0.25 * n as f32;
            flat::peg(top, top + V::new(swing, -long, swing), 0.13, 0.13, 8, rgb(if sounds[k] { 0xF0CF6A } else { 0xC2A768 }));
            // Knot after knot lights up while all three sound.
            if n as f32 / 3.0 < all.together / works::TOGETHER || !all.is_shut(works::SUMMIT_DOOR) {
                flat::ball(top + up(0.35), 0.14, rgb(0xFFF1A8));
            }
        }
    }
}

/// The next ring shines, those after it are pale, and the bar over him runs out.
fn draw_rings(world: &Greybox) {
    let (all, here) = (&world.works, world.here());
    if all.crowned {
        return;
    }
    for (k, (p, r)) in works::rings().into_iter().enumerate().skip(all.ring) {
        if level(p, here) > 45.0 || all.is_shut(works::SUMMIT_DOOR) {
            continue;
        }
        let next = k == all.ring;
        let turn = world.time * if next { 1.5 } else { 0.3 };
        let r = r.min(1.2);
        for n in 0..18 {
            let a = n as f32 * TAU / 18.0 + turn;
            flat::ball(at(p) + V::new(a.cos() * r, a.sin() * r, 0.0), if next { 0.13 } else { 0.07 }, rgb(if next { 0xFFD766 } else { 0xF6F0DC }).alpha(if next { 1.0 } else { 0.7 }));
        }
    }
    if all.ring > 0 {
        let lit = (12.0 * all.left / works::TRIAL).ceil() as usize;
        for n in 0..12 {
            let a = n as f32 * TAU / 12.0;
            let q = at(here) + V::new(a.cos() * 0.7, 1.5, a.sin() * 0.7);
            flat::ball(q, 0.06, if n < lit { rgb(0xFFD766) } else { rgb(0x8E948C) });
        }
    }
}
