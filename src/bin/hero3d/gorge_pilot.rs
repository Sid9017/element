//! Presses Hero's buttons: from step to step of a stretch, through every mechanism, with nothing a player could not do.
use super::{
    adhesion::{surface, UNDER_LEAVES},
    gorge_cairns::{ABOVE_FENCE, CAIRNS},
    gorge_caves as caves,
    gorge_foes::{self as foes, Big, Turtle, CAGES, COURT, FIRST, FROGS, PILLARS, RACE, THIRD},
    gorge_trail::{Sweeper, GATES, MOUTHS, SLOPES, STONE, SWEEPERS, WINDY},
    gorge_works::{self as works, Works, TRACKS},
    gorge_world::{level, wedge, Greybox, ALTAR, GATE, GATE_OPENS, LATCHES, LATCH_STRIPS, LATCH_SWINGS},
    hydro_surge::{CHARGE, PONDS},
    input::ActionInput,
    moisture_bloom::pads,
    seep_flume::{at_slit, slits, way},
    sim::{Form, FORMS},
    waterfall_climb::faces,
    wind_draft::{Needs, DRAUGHTS, RIDGE, SAIL, TO_BASKET, TURN},
    wpe,
    world_spec_ch2::{gorge, project, How, Link, Step, LEAVES, P, STRETCHES},
};

fn hold() -> ActionInput {
    ActionInput::default()
}

fn towards(w: &Greybox, to: P) -> ActionInput {
    let (dx, dz) = (to.0 - w.hero.x, to.1 - w.hero.z);
    let d = dx.hypot(dz);
    // He slows down before it, so that he does not run past a bend.
    let pace = (d / 0.6).min(1.0) / d.max(1e-3);
    ActionInput { move_x: dx * pace, move_y: dz * pace, ..hold() }
}

fn push((x, z): (f32, f32)) -> ActionInput {
    ActionInput { move_x: x, move_y: z, ..hold() }
}

fn press() -> ActionInput {
    ActionInput { interact_pressed: true, ..hold() }
}

/// The same, and the button that brings him nearer to `form` as long as he is not in it.
fn as_form(w: &Greybox, form: Form, action: ActionInput) -> ActionInput {
    let count = w.hero.unlocked_forms.clamp(1, 5);
    let back = FORMS[(w.hero.form as usize + count - 1) % count] == form;
    let turn = w.hero.form != form;
    ActionInput { next_elem_pressed: turn && !back, prev_elem_pressed: turn && back, ..action }
}

/// On foot to `goal`: as water through the cracks, as ink against the wind.
pub fn walk(w: &Greybox, goal: P) -> ActionInput {
    if let Some(action) = meet_turtle(w) {
        return action;
    }
    if let Some(action) = on_the_way(w, goal) {
        return action;
    }
    let (here, go) = (w.here(), round(w, towards(w, goal)));
    if slits().iter().any(|s| at_slit(s, here, 1.6).is_some()) {
        return as_form(w, Form::Water, go);
    }
    if (here.2 - RIDGE.0 .2).abs() < 1.0 && project(RIDGE.0, RIDGE.1, here.0, here.1).1 < RIDGE.2 + 0.6 {
        return as_form(w, Form::Ink, go);
    }
    go
}

/// Gates, arms, winds and stones between him and `goal`.
fn on_the_way(w: &Greybox, goal: P) -> Option<ActionInput> {
    let here = w.here();
    for (k, g) in GATES.iter().enumerate().filter(|(k, _)| !w.trail.gates[*k].done) {
        let (Some(at), Some(end)) = (g.along(here, 10.0), g.along(goal, 12.0)) else { continue };
        if at >= 0.0 || end <= 0.0 {
            continue;
        }
        let (left, up) = (w.trail.time_left(k), w.trail.gates[k].up);
        // Off the stone and through, once there is time enough for it.
        let runs = left > 0.0 && left > (-at - 0.6) / 6.0 + if w.stands() && w.hero.vx.hypot(w.hero.vz) < 2.0 { 0.18 } else { 0.0 };
        if runs && (up > 0.9 || g.stones.len() == 2) {
            return Some(ActionInput { sprint_held: true, ..as_form(w, Form::Ink, push(g.way)) });
        }
        let next = (0..g.stones.len()).min_by(|&a, &b| w.trail.gates[k].left[a].total_cmp(&w.trail.gates[k].left[b])).unwrap();
        let other = g.stones.len() == 2 && left > 0.0;
        let on = level(here, g.stones[next]) < if other { STONE - 0.1 } else { 0.25 };
        let quick = g.stones.len() == 2 && w.trail.gates[k].left.iter().any(|&l| l > 0.0);
        return Some(as_form(w, Form::Ink, if on { hold() } else { ActionInput { sprint_held: quick, ..towards(w, g.stones[next]) } }));
    }
    for (k, s) in SWEEPERS.iter().enumerate() {
        if let Some(action) = past_arm(w, k, s, goal) {
            return Some(action);
        }
    }
    for r in w.trail.slopes.iter().flat_map(|s| &s.rocks).filter(|r| !r.lost && (r.at.2 - here.2).abs() < 2.0) {
        let (d, v) = ((here.0 - r.at.0, here.1 - r.at.1), (r.v.0 - w.hero.vx, r.v.1 - w.hero.vz));
        let far = d.0.hypot(d.1).max(1e-3);
        let (closing, fast) = ((d.0 * v.0 + d.1 * v.1) / far, v.0.hypot(v.1).max(1e-3));
        let aside = (d.0 * v.1 - d.1 * v.0).abs() / fast;
        if closing > 1.0 && aside < 0.85 && (far - 0.7) / closing < 0.24 {
            return Some(ActionInput { jump_pressed: w.stands(), jump_held: true, ..towards(w, goal) });
        }
    }
    MOUTHS.iter().any(|m| m.holds(here)).then(|| {
        // The rocks he passes on their free side.
        let go = towards(w, goal);
        let rock = MOUTHS.iter().flat_map(|m| m.rocks).find(|r| {
            let (dx, dz) = (r.0 - here.0, r.1 - here.1);
            dx * go.move_x + dz * go.move_y > 0.0 && dx.hypot(dz) < 1.6 && (dz * go.move_x - dx * go.move_y).abs() < 1.05
        });
        as_form(w, Form::Ink, rock.map_or(go, |r| {
            let aside = (r.1 - here.1) * go.move_x - (r.0 - here.0) * go.move_y;
            let s = if aside >= 0.0 { -1.0 } else { 1.0 };
            ActionInput { move_x: (go.move_x * 0.35 - go.move_y * s) / 1.06, move_y: (go.move_y * 0.35 + go.move_x * s) / 1.06, ..go }
        }))
    })
}

/// Round the post on one side of the road, and over an arm that is about to reach him.
fn past_arm(w: &Greybox, k: usize, s: &Sweeper, goal: P) -> Option<ActionInput> {
    let here = w.here();
    if (here.2 - s.at.2).abs() > 2.0 {
        return None;
    }
    let along = |p: P| ((p.0 - s.at.0) * s.way.0 + (p.1 - s.at.1) * s.way.1, (p.1 - s.at.1) * s.way.0 - (p.0 - s.at.0) * s.way.1);
    let ((at, aside), (end, _)) = (along(here), along(goal));
    let edge = s.reach + 0.55;
    if at.abs() > edge + 0.8 || aside.abs() > s.reach + 1.0 || (end - at).abs() < 0.3 || (at > edge && end > at) || (at < -edge && end < at) {
        return None;
    }
    let ahead = (end - at).signum();
    let lane = if s.reach > 2.0 { 1.3 } else { 0.95 };
    let point = |u: f32| (s.at.0 + s.way.0 * u - s.way.1 * lane, s.at.1 + s.way.1 * u + s.way.0 * lane, s.at.2);
    let arrives = |p: P| (0..s.arms).filter_map(|n| s.arm(n, w.trail.time).arrives((p.0, p.1), 0.45)).fold(f32::MAX, f32::min);
    let form = |a| if k == WINDY.0 { as_form(w, Form::Ink, a) } else { a };
    // Before it he gets into his lane, and in the wind he waits for a calm.
    if at * ahead < -edge + 0.15 {
        let calm = wpe::Gusts::phase(w.trail.time + WINDY.1 as f32) == 0.0 && (w.trail.time + WINDY.1 as f32).rem_euclid(wpe::Gusts::ROUND) < 0.6;
        let start = point(-ahead * (edge + 0.05));
        if level(here, start) > 0.35 || k == WINDY.0 && !calm {
            return Some(form(if level(here, start) > 0.2 { towards(w, start) } else { hold() }));
        }
    }
    let go = towards(w, point(at + ahead * 1.2));
    let jump = w.stands() && arrives(here) < 0.17;
    Some(form(ActionInput { jump_pressed: jump, jump_held: true, ..go }))
}

/// Whatever stands in the way he passes on one side.
fn round(w: &Greybox, go: ActionInput) -> ActionInput {
    let here = w.here();
    let turtles = w.foes.turtles.iter().filter(|t| !matches!(t.mode, Turtle::Slides)).map(|t| (t.at, 1.15));
    let frogs = w.foes.frogs.iter().enumerate().filter(|(k, f)| w.foes.is_there(*k) && f.flat <= 0.0).map(|(_, f)| (f.at, 1.25));
    let guard = (!w.foes.has_won_court()).then_some((w.foes.guard.at, 1.9));
    // Heaps stand on the rim: he keeps to the middle between them.
    for s in &SLOPES {
        let blocks = s.heaps().iter().any(|p| {
            let (dx, dz) = (p.0 - here.0, p.1 - here.1);
            dx * go.move_x + dz * go.move_y > 0.0 && dx.hypot(dz) < 1.5 && (dz * go.move_x - dx * go.move_y).abs() < 0.95 && (p.2 - here.2).abs() < 1.0
        });
        if blocks {
            return ActionInput { sprint_held: go.sprint_held, ..towards(w, s.from) };
        }
    }
    let cairns = (0..CAIRNS.len()).filter(|&k| w.cairns.stands(k)).map(|k| (CAIRNS[k].0, 0.95));
    for (p, r) in turtles.chain(frogs).chain(guard).chain(cairns) {
        let (dx, dz) = (p.0 - here.0, p.1 - here.1);
        let (ahead, aside) = (dx * go.move_x + dz * go.move_y, dz * go.move_x - dx * go.move_y);
        if ahead > 0.0 && dx.hypot(dz) < r + 0.5 && aside.abs() < r && (p.2 - here.2).abs() < 0.8 {
            let s = if aside >= 0.0 { -1.0 } else { 1.0 };
            let (x, z) = (go.move_x * 0.35 - go.move_y * s, go.move_y * 0.35 + go.move_x * s);
            return ActionInput { move_x: x / 1.06, move_y: z / 1.06, ..go };
        }
    }
    go
}

/// Down on something of that height as ink: up close to it, one jump or two, and over it.
fn stomp(w: &Greybox, at: P, top: f32) -> ActionInput {
    let near = level(w.here(), at) < if top > 1.4 { 2.7 } else { 2.0 };
    if w.stands() {
        let ready = near && w.hero.form == Form::Ink;
        return as_form(w, Form::Ink, ActionInput { jump_pressed: ready, ..towards(w, at) });
    }
    let more = top > 1.4 && w.hero.vy < 0.3 && w.hero.jumps > 0;
    as_form(w, Form::Ink, ActionInput { jump_pressed: more, ..towards(w, at) })
}

/// A turtle that has seen him he meets with a jump on its shell.
fn meet_turtle(w: &Greybox) -> Option<ActionInput> {
    let here = w.here();
    let angry = |t: &&foes::Shell| matches!(t.mode, Turtle::Paws(_) | Turtle::Charges(_)) && level(t.at, here) < 4.5 && (t.at.2 - here.2).abs() < 1.6;
    let t = w.foes.turtles.iter().filter(angry).min_by(|a, b| level(a.at, here).total_cmp(&level(b.at, here)))?;
    // Where it will be when he comes down
    let ahead = if let Turtle::Charges(_) = t.mode { 0.35 } else { 0.0 };
    let at = (t.at.0 + t.face.0 * ahead, t.at.1 + t.face.1 * ahead, t.at.2);
    let wait = w.stands() && matches!(t.mode, Turtle::Paws(_)) && level(t.at, here) > 2.0;
    Some(if wait { as_form(w, Form::Ink, hold()) } else { stomp(w, at, 0.8) })
}

/// A run-up, and at a sprint into the cairn, so that its stones go where they are of use. Above the fence he does that
/// until it is broken; elsewhere once, unless the turtle comes first.
fn run_down(w: &Greybox, at: P) -> Option<ActionInput> {
    let here = w.here();
    let k = (0..CAIRNS.len()).min_by(|&a, &b| level(CAIRNS[a].0, at).total_cmp(&level(CAIRNS[b].0, at)))?;
    let (p, (ax, az)) = CAIRNS[k];
    let done = if k == ABOVE_FENCE { !w.cairns.is_fenced() } else { !w.cairns.stands(k) };
    if done {
        // The stones roll out first.
        let runs = w.cairns.all[k].rocks.iter().any(|r| r.v.0.hypot(r.v.1) > 0.4);
        return runs.then(hold);
    }
    if k != ABOVE_FENCE {
        if let Some(action) = meet_turtle(w) {
            return Some(action);
        }
    }
    let (dx, dz) = (p.0 - here.0, p.1 - here.1);
    let (ahead, aside) = (dx * ax + dz * az, dz * ax - dx * az);
    let start = (p.0 - ax * 2.5, p.1 - az * 2.5, p.2);
    let runs = ahead > 0.2 && aside.abs() < 0.30 && (w.hero.vx * ax + w.hero.vz * az > 1.0 || ahead > 2.2);
    Some(as_form(w, Form::Ink, if !w.cairns.stands(k) || runs && !w.stands() {
        if level(here, start) > 0.4 { towards(w, start) } else { hold() }
    } else if runs {
        ActionInput { sprint_held: true, ..push((ax, az)) }
    } else {
        round(w, towards(w, start))
    }))
}

/// A turtle on its back, kicked from the far side into the bamboo.
fn break_cage(w: &Greybox) -> Option<ActionInput> {
    if !w.foes.cages[0] {
        return if w.stands() { None } else { Some(hold()) };
    }
    let (t, cage) = (&w.foes.turtles[2], CAGES[0].1);
    let (dx, dz) = (cage.0 - t.at.0, cage.1 - t.at.1);
    let d = dx.hypot(dz).max(0.1);
    let spot = (t.at.0 - dx / d * 1.1, t.at.1 - dz / d * 1.1, t.at.2);
    Some(match t.mode {
        Turtle::Slides => hold(),
        Turtle::Lies(_) if !w.stands() => hold(),
        Turtle::Lies(_) if level(w.here(), spot) < 0.35 => press(),
        Turtle::Lies(_) => round(w, towards(w, spot)),
        _ => stomp(w, t.at, 0.8),
    })
}

/// Lured into a pillar, trodden on, and met head on in the race.
fn fight_court(w: &Greybox) -> Option<ActionInput> {
    let (g, here) = (&w.foes.guard, w.here());
    if g.beat >= 3 {
        return if w.stands() { None } else { Some(hold()) };
    }
    if w.is_carried() {
        return Some(hold());
    }
    if let (Big::Dazed(_), 1) = (g.mode, g.beat) {
        return Some(stomp(w, g.at, 1.75));
    }
    if g.beat < 2 {
        if let Some(action) = meet_turtle(w) {
            return Some(action);
        }
        // Behind the nearest pillar that still stands, seen from him
        let behind = |k: usize| {
            let p = PILLARS[k];
            let (dx, dz) = (p.0 - g.at.0, p.1 - g.at.1);
            let d = dx.hypot(dz).max(0.1);
            (p.0 + dx / d * 1.3, p.1 + dz / d * 1.3, p.2)
        };
        let spot = (0..4).filter(|&k| g.pillars[k] && level(g.at, PILLARS[k]) > 2.2 && level(behind(k), COURT) < 6.7).map(behind).min_by(|a, b| level(*a, here).total_cmp(&level(*b, here)));
        return Some(match spot {
            Some(spot) if level(here, spot) > 0.3 => round(w, towards(w, spot)),
            Some(_) => hold(),
            None => towards(w, COURT),
        });
    }
    // At the inlet, until he comes
    if !w.stands() {
        return Some(as_form(w, Form::Water, towards(w, RACE[0])));
    }
    let [a, b] = RACE;
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dz);
    let mouth = (a.0 - dx / d * 0.5, a.1 - dz / d * 0.5, a.2);
    let comes = level(g.at, here) < 3.4 && matches!(g.mode, Big::Charges(_));
    Some(as_form(w, Form::Water, match () {
        _ if comes && level(here, a) < 1.0 => push((dx / d, dz / d)),
        _ if level(here, mouth) > 0.35 => round(w, towards(w, mouth)),
        _ => hold(),
    }))
}

/// The wind turned on the second, up from the first, over two bugs and down on the third.
fn fight_summit(w: &Greybox) -> Option<ActionInput> {
    let (s, here) = (&w.foes.summit, w.here());
    if s.beat >= 3 {
        return if w.stands() { None } else { Some(hold()) };
    }
    if s.beat == 0 {
        let ink = |a: ActionInput| Some(as_form(w, Form::Ink, a));
        return match () {
            _ if s.sail.1 < foes::SAIL_TURNS || s.sail.0 == foes::SAIL_AIM => ink(hold()),
            _ if level(here, foes::SAIL) > 1.2 => ink(round(w, towards(w, foes::SAIL))),
            _ if w.hero.form != Form::Ink => ink(hold()),
            _ => ink(press()),
        };
    }
    let first = &w.foes.frogs[FIRST];
    if w.stands() {
        // From flat to flat it still springs.
        let on = first.flat > 0.3 && level(here, first.at) < 1.0;
        return Some(if on { ActionInput { jump_pressed: true, jump_held: true, ..towards(w, FROGS[THIRD]) } } else if first.flat > 0.3 { towards(w, first.at) } else { ActionInput { jump_held: true, ..stomp(w, first.at, 1.0) } });
    }
    let bugs = foes::guides(false);
    let to = match w.guides {
        [_, b] if b < 2.4 => FROGS[THIRD],
        [a, _] if a < 2.4 => bugs[1],
        _ if first.flat > foes::FLAT - 2.4 && here.2 > 88.6 => bugs[0],
        _ => return Some(ActionInput { jump_held: true, ..stomp(w, first.at, 1.0) }),
    };
    Some(as_form(w, Form::Ink, fly_low(w, to)))
}

/// In the air: over `to`, with the second jump once the first is spent.
fn fly(w: &Greybox, to: P) -> ActionInput {
    let spent = w.hero.vy < 0.3 && w.hero.jumps > 0 && w.here().2 < to.2 + 0.45;
    ActionInput { jump_pressed: spent, ..towards(w, to) }
}

/// The strip a leaf is that hangs round that place.
fn leaf_at(p: P) -> Option<usize> {
    let leaf = gorge().layers.iter().find(|l| l.mover.is_some_and(|k| k < LEAVES) && l.a == p)?;
    leaf.mover.map(|k| UNDER_LEAVES + k)
}

/// From the top of a leaf to its underside: off the edge towards `out`, down a little, and up again from below.
fn swing_under(w: &Greybox, strip: usize, (ox, oz): (f32, f32)) -> ActionInput {
    let (a, _, _) = surface(strip);
    let here = w.here();
    if w.stands() {
        return as_form(w, Form::Water, push((ox, oz)));
    }
    let low = here.2 < a.2 - 1.45;
    let outside = level(here, a) > 1.15;
    ActionInput { jump_pressed: low && w.hero.jumps > 0, ..if outside || low { towards(w, a) } else { hold() } }
}

/// Three jumps in a row off the board, each when it is bent down farthest. The last one carries him over the edge.
fn vault(w: &Greybox, l: &Link) -> ActionInput {
    let board = &w.works.board;
    match () {
        _ if !w.stands() && board.waits() => hold(),
        _ if !w.stands() => fly(w, l.to),
        _ if !board.is_under_him() || level(w.here(), l.from) > 0.6 => walk(w, l.from),
        _ => ActionInput { jump_pressed: board.off_beat().abs() < 0.03, ..hold() },
    }
}

/// From the top of a lift to the ledge: a short run and a jump from its edge.
fn leap_off(w: &Greybox, l: &Link, edge: f32) -> ActionInput {
    let (here, (dx, dz)) = (w.here(), way(l));
    let along = (here.0 - l.from.0) * dx + (here.1 - l.from.1) * dz;
    ActionInput { jump_pressed: along > 0.3 && level(here, l.from) > edge, ..towards(w, l.to) }
}

/// How far beside the line through a door he stands.
fn off_line(door: P, here: P) -> f32 {
    let (ax, az) = caves::way_in(door);
    ((here.0 - door.0) * az - (here.1 - door.1) * ax).abs()
}

/// Under the wet roof of the cave from bank to bank.
fn over_the_river(w: &Greybox, l: &Link) -> ActionInput {
    match &w.cling {
        Some(_) if level(w.here(), l.to) < 0.6 => ActionInput { jump_pressed: true, ..hold() },
        Some(_) => hang_towards(w, l.to),
        None if !w.stands() && (level(w.here(), l.to) < 2.4 || w.here().2 < l.from.2) => hold(),
        // From the bed of the river there is only the way back, round to where he came in.
        None if w.stands() && level(w.here(), l.from) > 3.2 => {
            let (x, z) = (w.hero.x, w.hero.z);
            walk(w, match () {
                _ if w.here().2 < l.from.2 - 0.5 && z < 125.8 => (-87.5, 126.5, -9.2),
                _ if x < -85.0 && z > 124.6 => (-84.9, 128.4, -9.2),
                _ if x < -79.5 && z > 126.6 => (-79.0, 129.0, -6.0),
                _ if z > 127.2 => (-77.0, 126.8, -6.0),
                _ if z > 125.0 => (-77.0, 124.5, -6.0),
                _ => l.from,
            })
        }
        None => up_from(w, l.from),
    }
}

/// Along the wet arch and down onto the scale as ink.
fn over_the_scale(w: &Greybox, l: &Link) -> ActionInput {
    let bucket = UNDER_LEAVES + works::BUCKET;
    let (arch, _, _) = surface(2);
    let here = w.here();
    match &w.cling {
        Some(c) if c.strip == 2 => if level(here, l.to) < 0.25 { as_form(w, Form::Ink, hold()) } else { towards(w, l.to) },
        Some(c) if c.strip == bucket => {
            if w.works.arch_wet() > 0.0 { ActionInput { jump_pressed: true, ..towards(w, l.to) } } else { towards(w, Works::tip()) }
        }
        Some(_) => ActionInput { jump_pressed: true, ..hold() },
        // He has come down on top of the brow: off it, over the court
        None if w.stands() && (here.2 - arch.2 - 1.1).abs() < 0.5 && level(here, l.from) > 2.0 => push((0.75, 0.66)),
        None if w.stands() && here.2 > arch.2 + 1.0 => swing_under(w, bucket, way(l)),
        // Once more from the ground, should he have missed the pan
        None if w.stands() => stamp(w, l.to),
        None if w.hero.form == Form::Ink => towards(w, l.to),
        None if here.2 > arch.2 + 0.5 && w.works.arch_wet() <= 0.0 => swing_under(w, bucket, way(l)),
        None => {
            // Down past the arch, and up again from below
            let goal = (arch.0 + 0.6, arch.1 - 1.4, arch.2);
            ActionInput { jump_pressed: here.2 < arch.2 - 1.3 && w.hero.jumps > 0, ..towards(w, goal) }
        }
    }
}

/// Up with both jumps and down as ink.
fn stamp(w: &Greybox, pan: P) -> ActionInput {
    let near = level(w.here(), pan) < 0.4;
    let jump = if w.stands() { near && w.hero.form == Form::Ink } else { w.hero.vy < 0.2 && w.hero.jumps > 0 };
    as_form(w, Form::Ink, ActionInput { jump_pressed: jump, ..towards(w, pan) })
}

/// Over that link, or `None` once he stands at its far end.
fn over(w: &Greybox, k: usize, l: &Link) -> Option<ActionInput> {
    let here = w.here();
    if w.stands() && level(here, l.to) < 1.4 && (here.2 - l.to.2).abs() < 0.8 && (l.how != How::Cling || l.from.2 < 0.0 || w.works.sprung[works::RAVINE]) {
        return (level(here, l.to) > 0.8).then(|| walk(w, l.to));
    }
    if w.is_carried() {
        return Some(hold());
    }
    if let Some(slide) = &w.slide {
        // Against the lean, into the middle
        let (ax, az) = way(l);
        let side = ((-slide.across - slide.lean()) * 2.0).clamp(-1.0, 1.0);
        return Some(push((-az * side, ax * side)));
    }
    if let Some(climb) = &w.climb {
        let f = &faces()[climb.face];
        let side = ((climb.best_lane(w.time) - climb.across) * 2.0).clamp(-1.0, 1.0);
        return Some(push((f.into.0 + f.along().0 * side, f.into.1 + f.along().1 * side)));
    }
    if l.how.is_door() {
        let (ax, az) = caves::way_in(l.from);
        return Some(if l.how == How::Shaft || !w.stands() || caves::holds(here.0, here.1) != caves::holds(l.from.0, l.from.1) {
            hold()
        } else if off_line(l.from, here) > 0.8 {
            walk(w, l.from)
        } else {
            push((ax, az))
        });
    }
    if l.how == How::Cling && l.from.2 < 0.0 {
        return Some(over_the_river(w, l));
    }
    if l.how == How::Cling {
        return Some(over_the_scale(w, l));
    }
    // Under this leaf hangs the fifth ring.
    let under = leaf_at(l.from).filter(|_| w.works.ring == 4 && level(works::rings()[4].0, l.from) < 0.1);
    if let Some(strip) = under {
        if w.cling.is_none() {
            return Some(swing_under(w, strip, way(l)));
        }
    }
    let off = level(here, l.from);
    let (dx, dz) = way(l);
    if w.cling.is_some() {
        // To the tip of the leaf, let go, and up again
        let along = (here.0 - l.from.0) * dx + (here.1 - l.from.1) * dz;
        return Some(ActionInput { jump_pressed: along > 1.35, ..push((dx, dz)) });
    }
    let draught = || DRAUGHTS.iter().filter(|d| d.needs != Needs::Blessing).min_by(|a, b| level(a.foot, l.from).total_cmp(&level(b.foot, l.from))).unwrap().foot;
    let risen = gorge().lifts.iter().position(|&n| n == k).map_or(0.0, |n| w.works.risen(n));
    let board = l.how == How::Leaf && pads().iter().any(|p| p.at == l.from && p.to == Some(l.to));
    Some(if w.stands() {
        match l.how {
            // Landed near the edge of the place he wanted to get to
            _ if (here.2 - l.to.2).abs() < 0.5 && (l.from.2 - l.to.2).abs() > 1.0 && level(here, l.to) < 4.0 => walk(w, l.to),
            How::Vault => vault(w, l),
            How::Frog if !w.foes.is_flat(l.from) => stomp(w, l.from, 1.0),
            How::Pillar | How::Basket if here.2 > l.from.2 + 0.3 => if risen > l.to.2 - l.from.2 - 0.05 { leap_off(w, l, 0.75) } else { hold() },
            How::Pillar | How::Basket if risen > 0.1 => hold(),
            _ if off > 0.35 && !matches!(l.how, How::Leaf | How::Glide | How::Fern | How::Bridge | How::Wind) => walk(w, l.from),
            How::Moss => {
                let wet = w.springs(here).is_some();
                if wet { ActionInput { jump_pressed: true, ..hold() } } else { as_form(w, Form::Water, hold()) }
            }
            How::Bugs | How::Frog => ActionInput { jump_pressed: true, ..push((dx, dz)) },
            How::Leaf if board => ActionInput { jump_pressed: off < 0.4, ..if off < 0.4 { push((dx, dz)) } else { walk(w, l.from) } },
            How::Falls | How::Flume => as_form(w, Form::Water, push((dx, dz))),
            How::Pillar | How::Basket => hold(),
            How::Fern if !w.is_open(k) => as_form(w, Form::Water, if off > 0.35 { walk(w, l.from) } else { hold() }),
            How::Bridge if w.bridges[k] > 0.0 && !w.is_open(k) => hold(),
            // He has missed the wedge: back for a run-up, and into it.
            How::Bridge if !w.is_open(k) => {
                let (deep, fast) = ((here.0 - l.from.0) * dx + (here.1 - l.from.1) * dz, w.hero.vx * dx + w.hero.vz * dz);
                if fast > 1.0 || deep < -1.0 { as_form(w, Form::Water, towards(w, wedge(l))) } else { towards(w, (l.from.0 - dx * 1.3, l.from.1 - dz * 1.3, l.from.2)) }
            }
            How::Fern | How::Bridge => walk(w, l.to),
            How::Wind => as_form(w, Form::Water, towards(w, draught())),
            How::Glide if w.hero.form != Form::Wind => as_form(w, Form::Wind, hold()),
            How::Glide => ActionInput { jump_pressed: here.1 < -2.4, jump_held: true, ..push((dx, dz)) },
            How::Mouth | How::Shaft => hold(),
            // Off the edge of a leaf
            How::Leaf | How::Cling => ActionInput { jump_pressed: (here.0 - l.from.0) * dx + (here.1 - l.from.1) * dz > 0.95, ..push((dx, dz)) },
        }
    } else {
        match l.how {
            How::Bugs => fly_low(w, w.next_crown(k).unwrap_or(l.to)),
            // Still on his way down onto the frog
            How::Frog if !w.foes.is_flat(l.from) && here.2 < l.from.2 + 2.0 => stomp(w, l.from, 1.0),
            How::Frog if here.2 < l.from.2 + 2.0 && w.hero.vy < 7.0 && level(here, l.from) < 1.6 => towards(w, l.from),
            How::Wind if here.2 < l.to.2 + 0.7 && level(here, l.to) > 1.8 => towards(w, draught()),
            How::Glide => ActionInput { jump_held: here.2 < l.to.2 + 1.2, ..towards(w, l.to) },
            How::Vault => vault(w, l),
            // From under one leaf to the underside of the next
            How::Leaf if here.2 < l.to.2 - 0.7 && leaf_at(l.to).is_some() => ActionInput { jump_pressed: here.2 < l.to.2 - 1.5 && w.hero.jumps > 0, ..towards(w, l.to) },
            _ => fly(w, l.to),
        }
    })
}

/// Onto a crown: he saves the second jump unless he would miss it.
fn fly_low(w: &Greybox, to: P) -> ActionInput {
    let low = w.hero.vy < -1.0 && w.hero.jumps > 0 && w.here().2 < to.2 + 0.3;
    ActionInput { jump_pressed: low, ..towards(w, to) }
}

/// Rushes at a jelly that is in his way.
fn hang_towards(w: &Greybox, to: P) -> ActionInput {
    let strip = w.cling.as_ref().map(|c| c.strip);
    let near = (0..works::JELLIES.len()).any(|k| Some(works::JELLIES[k].0) == strip && w.works.gone[k] == 0.0 && level(works::jelly(k, w.works.time), w.here()) < 1.8);
    ActionInput { sprint_held: near, ..towards(w, to) }
}

/// Up from that pad to the wet ceiling over it.
fn up_from(w: &Greybox, pad: P) -> ActionInput {
    if !w.stands() {
        ActionInput { jump_pressed: w.hero.vy < 0.3 && w.hero.jumps > 0, ..towards(w, pad) }
    } else if level(w.here(), pad) > 0.3 {
        walk(w, pad)
    } else if w.hero.form == Form::Water && w.springs(w.here()).is_some() {
        ActionInput { jump_pressed: true, ..hold() }
    } else {
        as_form(w, Form::Water, hold())
    }
}

/// The pads from which one reaches a ceiling, in the order of the west wing.
fn ceiling_pad(k: usize) -> P {
    pads().iter().filter(|p| p.to.is_none()).nth(k).unwrap().at
}

/// Up to the wet surface, along it to the ring, and down again.
fn latch(w: &Greybox, k: usize) -> Option<ActionInput> {
    let ring = LATCHES[k];
    let done = w.latches[k] >= LATCH_SWINGS;
    // From under a leaf, and from the roof over the river, he goes on without touching the ground.
    let leaf = LATCH_STRIPS[k] >= UNDER_LEAVES;
    let onwards = leaf || k == 0;
    if w.cling.is_some() {
        return match level(w.here(), ring) {
            _ if done && onwards => None,
            _ if done => Some(ActionInput { jump_pressed: true, ..hold() }),
            _ if w.latches[k] > 0.0 => Some(hold()),
            d if d < 0.5 => Some(press()),
            _ => Some(hang_towards(w, ring)),
        };
    }
    if done {
        return if w.stands() { None } else { Some(hold()) };
    }
    Some(if leaf { swing_under(w, LATCH_STRIPS[k], (0.0, 1.0)) } else { up_from(w, ceiling_pad(k)) })
}

/// Three chimes in one breath, and down on the big jelly as ink: three times.
fn ring_the_hall(w: &Greybox) -> Option<ActionInput> {
    let (all, here) = (&w.works, w.here());
    if all.rounds >= works::ROUNDS {
        return if w.stands() { None } else { Some(hold()) };
    }
    if w.cling.is_some() {
        if all.shaken > 0.0 {
            let over = level(here, works::MOTHER) < 0.35;
            return Some(if over && all.shaken > works::SHE_FALLS - 0.2 { as_form(w, Form::Ink, hold()) } else { towards(w, works::MOTHER) });
        }
        let next = (0..3).find(|&k| !all.lit[k]).unwrap_or(0);
        let c = works::CHIMES[next];
        return Some(ActionInput { sprint_held: true, ..towards(w, (c.0, c.1, here.2)) });
    }
    if w.hero.form == Form::Ink && !w.stands() {
        return Some(towards(w, works::MOTHER));
    }
    if all.shaken > 0.0 {
        return Some(as_form(w, Form::Water, if w.stands() { walk(w, ceiling_pad(2)) } else { hold() }));
    }
    Some(up_from(w, ceiling_pad(2)))
}

/// Behind the ball and against it, until it lies where it belongs.
fn push_ball(w: &Greybox, k: usize) -> ActionInput {
    let (p, (tx, tz)) = TRACKS[k].at(w.works.balls[k].s);
    let here = w.here();
    let (rx, rz) = (here.0 - p.0, here.1 - p.1);
    let (along, aside) = (rx * tx + rz * tz, rz * tx - rx * tz);
    let spot = |back: f32, side: f32| (p.0 - tx * back - tz * side, p.1 - tz * back + tx * side, p.2);
    if along < -0.5 && aside.abs() < 0.30 {
        push((tx - tz * -aside, tz + tx * -aside))
    } else if along < -0.9 {
        towards(w, spot(1.15, 0.0))
    } else {
        // Round it
        towards(w, spot(1.5, if aside >= 0.0 { 1.4 } else { -1.4 }))
    }
}

/// Wave after wave until the bud lies in its basin.
fn bring_home(w: &Greybox, pond: usize) -> Option<ActionInput> {
    if w.surge.is_open(pond) {
        return if w.stands() { None } else { Some(hold()) };
    }
    let (x, z) = w.surge.stand(pond);
    let spot = (x, z, PONDS[pond].0 .2);
    let ready = w.surge.rings.is_empty() && w.surge.is_calm(pond);
    Some(match () {
        _ if !w.stands() || w.surge.buds[pond].open > 0.0 => hold(),
        _ if w.hero.form != Form::Water => as_form(w, Form::Water, hold()),
        _ if w.surge.charge > CHARGE + 0.05 => hold(),
        _ if w.surge.charge > 0.0 => ActionInput { jump_held: true, ..hold() },
        _ if !ready => hold(),
        _ if level(w.here(), spot) > 0.3 => towards(w, spot),
        _ => ActionInput { jump_pressed: true, jump_held: true, ..hold() },
    })
}

/// What has to be done with the mechanism that stands here before he goes on.
fn work(w: &Greybox, code: &str, at: P) -> Option<ActionInput> {
    let go_and = |wanted: bool, to: P| match () {
        _ if !wanted => None,
        _ if level(w.here(), to) > 1.2 => Some(walk(w, to)),
        _ => Some(press()),
    };
    let is = |p: P| level(p, at) < 2.6 && (p.2 - at.2).abs() < 1.0;
    let all = &w.works;
    let ready = |sail: u8, aim: u8, turned: f32, sail_at: P| {
        if turned < works::SAIL_TURNS { Some(hold()) } else { go_and(sail != aim, sail_at).map(|a| as_form(w, Form::Ink, a)) }
    };
    let dial = |k: usize| match all.dials[k] {
        d if d.at == 1 && d.flows() => None,
        d if d.at == 1 || d.since < works::DIAL_TURNS => Some(hold()),
        _ => go_and(true, works::DIALS[k]),
    };
    match code {
        "M04" => dial(if at.0 > 0.0 { works::EAST } else { works::WEST }),
        "M17" if is(GATE) && w.gate < GATE_OPENS => if w.gate > 0.0 { Some(hold()) } else { go_and(true, GATE) },
        "M17" if is(works::SIDE_GATE) && !w.is_free(15) => if all.side_gate > 0.0 { Some(hold()) } else { go_and(true, works::SIDE_GATE) },
        "M16" if is(SAIL) && w.sail_turns < TURN => Some(hold()),
        "M16" if is(SAIL) => go_and(w.sail != TO_BASKET, SAIL).map(|a| as_form(w, Form::Ink, a)),
        "M16" if at.0 > -10.0 => (0..2).find_map(|k| ready(all.sails[k].0, works::AIM[k], all.sails[k].1, works::SAILS[k])),
        "M21石" => {
            let ball = [works::BRIDGE_BALL, works::CAVE_BALL, works::SUMMIT_BALL].into_iter().find(|&k| level(TRACKS[k].way[0], at) < 5.0)?;
            let done = if ball == works::SUMMIT_BALL { all.struck < 60.0 || !all.is_shut(works::SUMMIT_DOOR) } else { all.balls[ball].home > 0.0 };
            (!done).then(|| push_ball(w, ball))
        }
        // Until the door is down: once more, should the middle bell fade too soon
        "M18" if all.is_shut(works::SUMMIT_DOOR) => Some(if all.struck < 7.9 { hold() } else { push_ball(w, works::SUMMIT_BALL) }),
        "M20" if is(works::SCALES[works::GATE_SCALE]) => if all.sprung[works::GATE_SCALE] { (!w.stands()).then(hold) } else { Some(stamp(w, works::SCALES[works::GATE_SCALE])) },
        "P04" => run_down(w, at),
        "M10" => LATCHES.iter().position(|&(x, z, _)| level((x, z, 0.0), at) < 7.0 && (at.2 < 0.0 || at.0 > 100.0)).and_then(|k| latch(w, k)),
        "M11" => ring_the_hall(w),
        "M13" if works::has_pond(at) => bring_home(w, 1),
        _ => None,
    }
}

pub struct Pilot {
    pub stretch: usize,
    step: usize,
    last: usize,
    node: usize,
    stuck: f32,
}

impl Pilot {
    #[cfg(test)]
    pub fn on(stretch: usize) -> Self {
        Self::part(stretch, 0, usize::MAX)
    }

    /// Only the steps `first..last` of it.
    pub fn part(stretch: usize, first: usize, last: usize) -> Self {
        Self { stretch, step: first, last: last.min(STRETCHES[stretch].steps.len()), node: 0, stuck: 0.0 }
    }

    pub fn is_done(&self) -> bool {
        self.step >= self.last
    }

    /// Where one stands before the step `step`.
    pub fn place(stretch: usize, step: usize) -> P {
        let plan = &STRETCHES[stretch];
        plan.steps[..step.min(plan.steps.len())].iter().fold(plan.start, |here, s| match *s {
            Step::Walk(nodes) => nodes[nodes.len() - 1],
            Step::Hop(_, to) | Step::Drop(to) => to,
            _ => here,
        })
    }

    /// What he does next, or `None` at the end or when he does not get on.
    pub fn next(&mut self, w: &Greybox, dt: f32) -> Option<ActionInput> {
        let steps = STRETCHES[self.stretch].steps;
        self.stuck += dt;
        while !self.is_done() && self.stuck < 40.0 {
            let action = match steps[self.step] {
                Step::Walk(nodes) => {
                    let goal = nodes[self.node];
                    // At the foot of a fall or the mouth of a flume the water takes him before he is quite there.
                    let near = match steps.get(self.step + 1..).and_then(|s| s.iter().find(|s| matches!(s, Step::Hop(..) | Step::Walk(_)))) {
                        Some(Step::Hop(How::Falls | How::Flume, _)) if self.node + 1 == nodes.len() => 1.5,
                        // The guard waits in the middle of his court.
                        _ if goal == COURT && !w.foes.has_won_court() => 5.0,
                        // A frog sits there.
                        Some(Step::Hop(How::Frog, _)) if self.node + 1 == nodes.len() && !w.foes.is_flat(goal) => 1.9,
                        _ => 0.35,
                    };
                    if level(w.here(), goal) > near && w.climb.is_none() && w.slide.is_none() {
                        Some(walk(w, goal))
                    } else {
                        self.node += 1;
                        self.stuck = 0.0;
                        if self.node < nodes.len() {
                            continue;
                        }
                        None
                    }
                }
                // The dark takes him before he is at the bottom.
                Step::Drop(to) if w.passage.is_on() || caves::holds(w.hero.x, w.hero.z) != caves::holds(to.0, to.1) => None,
                Step::Drop(to) => (level(w.here(), to) > 0.35 || !w.stands()).then(|| towards(w, to)),
                Step::Hop(how, to) => {
                    let from = Self::place(self.stretch, self.step);
                    let k = gorge().links.iter().position(|l| l.how == how && l.from == from && l.to == to).expect("every hop is a link");
                    over(w, k, &gorge().links[k])
                }
                Step::Lamp(n) if w.lamps & 1 << n == 0 => Some(if w.stands() { press() } else { hold() }),
                Step::Sprite(2) => break_cage(w),
                Step::Guard if Self::place(self.stretch, self.step) == COURT => fight_court(w),
                Step::Guard if STRETCHES[self.stretch].name == "N-03" => fight_summit(w),
                Step::Mark(code) => work(w, code, Self::place(self.stretch, self.step)),
                _ => None,
            };
            if action.is_some() {
                return action;
            }
            (self.step, self.node, self.stuck) = (self.step + 1, 0, 0.0);
        }
        None
    }

    pub fn describe(&self) -> String {
        format!("{} step {}: {:?}", STRETCHES[self.stretch].name, self.step, STRETCHES[self.stretch].steps.get(self.step))
    }
}

/// To the altar, to be taught by the mother.
pub fn be_taught(w: &Greybox) -> Option<ActionInput> {
    if w.blessed { None } else if level(w.here(), ALTAR) > 2.0 { Some(walk(w, ALTAR)) } else { Some(press()) }
}
