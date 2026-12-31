//! Chapter 2: the plan keeps its own rules, and Hero can really walk it.
use crate::{
    chapter::{self, within, Chapter},
    gorge_pilot::{walk, Pilot},
    gorge_world::Greybox,
    gorge_tour::{Lattice, Tour},
    input::ActionInput,
    sim::Hero,
    world_spec_ch2::{gorge, How, Role, Step, MAX_WALK, MIN_HEADROOM, P, STRETCHES},
};
use std::collections::HashMap;

fn span(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1).hypot(b.2 - a.2)
}

fn roads(role: impl Fn(Role) -> bool) -> impl Iterator<Item = usize> {
    (0..STRETCHES.len()).filter(move |&k| role(STRETCHES[k].role))
}

#[test]
fn the_gorge_holds_what_the_design_lists() {
    let map = gorge();
    let (mut props, mut foes, mut guards) = ([0; 5], [0; 6], 0);
    let (mut sprites, mut lamps, mut marks) = (vec![], vec![], vec![]);
    for station in &map.stations {
        match station.what {
            Step::Prop(k) => props[k as usize] += 1,
            Step::Foe(k, n) => foes[k as usize] += n,
            Step::Guard => guards += 1,
            Step::Sprite(n) => sprites.push(n),
            Step::Lamp(n) => lamps.push(n),
            Step::Mark(code) => marks.push(code),
            _ => unreachable!(),
        }
    }
    sprites.sort();
    lamps.sort();
    assert_eq!(props[1..], [0, 14, 0, 0], "bellflowers, to look at only");
    assert_eq!(marks.iter().filter(|m| **m == "P04").count(), crate::gorge_cairns::CAIRNS.len(), "a cairn stands where it is of use");
    assert_eq!(foes[1..], [8, 7, 6, 8, 3], "C01 to C05");
    assert_eq!((guards, sprites, lamps), (3, (1..=15).collect(), (0..5).collect()));
    for m in 1..=21 {
        let code = format!("M{m:02}");
        assert!(marks.iter().any(|c| c.starts_with(&code)) , "{code} stands nowhere");
    }
    for end in ["甲", "乙", "丙", "丁", "戊"] {
        assert_eq!(marks.iter().filter(|c| **c == format!("M22{end}")).count(), 1);
    }
}

#[test]
fn everything_that_moves_has_its_own_number() {
    use crate::world_spec_ch2::{LEAVES, LIFTS};
    let movers: Vec<usize> = gorge().layers.iter().filter_map(|l| l.mover).collect();
    assert_eq!(movers, (0..LEAVES + LIFTS).collect::<Vec<_>>());
}

/// Whatever he can reach is of use to him. What is only to be looked at stands where he cannot touch it, and close enough
/// to be seen from the road.
#[test]
fn nothing_within_reach_is_there_for_nothing() {
    use crate::world_spec_ch2::VERGE;
    let map = gorge();
    for (k, s) in map.stations.iter().enumerate() {
        if let Step::Prop(kind) = s.what {
            assert!(kind == 2, "P0{kind} at {:?} looks as if one could use it, and does nothing", s.at);
            let p = map.verge(k);
            assert!(map.clearance(p.0, p.1, p.2 + 0.5, 0xFF) > VERGE && span(p, s.at) < 9.0, "P0{kind} at {:?} stands at {p:?}", s.at);
        }
    }
}

/// From one thing to do to the next, over the seams between the stretches.
#[test]
fn nobody_walks_far_without_anything_to_do() {
    let mut worst: Vec<String> = vec![];
    let ends = &gorge().ends;
    let mut tail: HashMap<usize, f32> = HashMap::new();
    for k in roads(|r| matches!(r, Role::Main | Role::Side)) {
        let plan = &STRETCHES[k];
        // What he has walked already when he comes to its start
        let before = roads(|r| r == Role::Main).filter(|&j| j < k && span(ends[j].0, plan.start) < 1.0).find_map(|j| tail.get(&j).copied());
        let (mut here, mut idle) = (plan.start, before.unwrap_or(0.0));
        for step in plan.steps {
            match *step {
                Step::Walk(nodes) => {
                    for &next in nodes {
                        idle += span(here, next);
                        here = next;
                        if idle > MAX_WALK {
                            worst.push(format!("{}: {idle:.1} m up to {next:?}", plan.name));
                        }
                    }
                }
                Step::Hop(_, to) | Step::Drop(to) => (here, idle) = (to, 0.0),
                // Scenery is nothing to do.
                Step::Court(_) | Step::Prop(_) => {}
                _ => idle = 0.0,
            }
        }
        tail.insert(k, idle);
    }
    assert!(worst.is_empty(), "{worst:#?}");
}

#[test]
fn roads_join_bend_and_rise_as_they_should() {
    let map = gorge();
    let mut bad: Vec<String> = vec![];
    for (k, plan) in STRETCHES.iter().enumerate() {
        let joins = |p: P| {
            let on_other = |l: &&crate::world_spec_ch2::DeckLayer| l.stretch != k && l.unlock == 0 && l.at(p.0, p.1).1 <= 0.4 && (l.at(p.0, p.1).0 - p.2).abs() < 0.35;
            k == 0 || matches!(plan.name, "秤谷溪床") || map.layers.iter().any(|l| on_other(&l))
        };
        // What lies under the leaves is reached by falling only.
        let caught = matches!(plan.name, "旋翼涧苔床" | "龛下回水沟" | "外侧雪脊" | "吊篮回风坡" | "云渊托流" | "秤谷溪床");
        if !joins(plan.start) && !caught {
            bad.push(format!("{} starts nowhere at {:?}", plan.name, plan.start));
        }
        if plan.role != Role::Main && !joins(map.ends[k].0) && plan.role != Role::Side {
            bad.push(format!("{} ends nowhere at {:?}", plan.name, map.ends[k].0));
        }
        let full = 2.0 * plan.hw;
        if plan.role == Role::Main && !(2.8..=5.2).contains(&full) {
            bad.push(format!("{} is {full} m wide", plan.name));
        }
        let mut here = plan.start;
        for step in plan.steps {
            match *step {
                Step::Walk(nodes) => {
                    for &next in nodes {
                        let level = (next.0 - here.0).hypot(next.1 - here.1);
                        let grade = (next.2 - here.2).abs() / level;
                        if grade > super::wpe::ROAD_GRADE {
                            bad.push(format!("{}: grade {grade:.2} up to {next:?}", plan.name));
                        }
                        if plan.role == Role::Main && level > 10.5 {
                            bad.push(format!("{}: {level:.1} m straight up to {next:?}", plan.name));
                        }
                        here = next;
                    }
                }
                Step::Drop(to) => {
                    if here.2 - to.2 < 3.0 {
                        bad.push(format!("{}: one climbs back up from {to:?}", plan.name));
                    }
                    here = to;
                }
                Step::Hop(_, to) => here = to,
                _ => {}
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn crossing_roads_leave_room_for_hero() {
    let map = gorge();
    let mut low: Vec<String> = vec![];
    for (i, a) in map.layers.iter().enumerate() {
        for b in &map.layers[i + 1..] {
            if a.stretch == b.stretch && [a.a, a.b].iter().any(|p| *p == b.a || *p == b.b) {
                continue; // the bend between two pieces of one road
            }
            // Along the upper one: how much air there is over the lower one, unless they are one road or a step apart
            for k in 0..=12 {
                let u = k as f32 / 12.0;
                let (x, z) = (a.a.0 + (a.b.0 - a.a.0) * u, a.a.1 + (a.b.1 - a.a.1) * u);
                let ((ya, _), (yb, out)) = (a.at(x, z), b.at(x, z));
                let air = (ya - yb).abs();
                if out < 0.0 && air > 0.62 && air < MIN_HEADROOM + crate::world_spec_ch2::DeckLayer::THICK - 0.01 {
                    low.push(format!("{} and {}: {air:.2} m apart at ({x:.1}, {z:.1})", STRETCHES[a.stretch].name, STRETCHES[b.stretch].name));
                    break;
                }
            }
        }
    }
    assert!(low.is_empty(), "{low:#?}");
}

#[test]
fn everything_in_the_gorge_can_be_reached() {
    let map = gorge();
    let lattice = Lattice::new(0);
    let seen = lattice.reach(STRETCHES[0].start, |_| true);
    let lost: Vec<String> = map.stations.iter().filter(|t| !lattice.spot(t.at).is_some_and(|s| seen.contains_key(&s))).map(|t| format!("{:?} of {}", t.what, STRETCHES[t.stretch].name)).collect();
    assert!(lost.is_empty(), "{lost:#?}");
}

/// With every shortcut shut and every mechanism at rest that does not stay as it is, the lantern at the altar is
/// within reach on foot from anywhere. The two beds that send him back up do so by themselves.
#[test]
fn hero_gets_home_on_foot_from_everywhere() {
    let map = gorge();
    let lattice = Lattice::new(0);
    let home = lattice.spot(STRETCHES[1].start).unwrap();
    let mut bad: Vec<String> = vec![];
    let everywhere = lattice.reach(STRETCHES[0].start, |_| true);
    // Backwards from home would need reversed falls; so every stretch is tried from its start, its end and its landings.
    let mut tries: Vec<(usize, P)> = STRETCHES.iter().enumerate().filter(|(_, t)| !matches!(t.role, Role::Shortcut(_))).map(|(k, t)| (k, t.start)).collect();
    tries.extend(map.ends.iter().enumerate().filter(|&(k, _)| !matches!(STRETCHES[k].role, Role::Shortcut(_))).map(|(k, e)| (k, e.0)));
    tries.extend(map.links.iter().map(|l| (l.stretch, l.to)));
    for (k, p) in tries {
        // The south pool lies before the altar: from there the way home is the way forward.
        let forward = k == 0;
        let bed = matches!(STRETCHES[k].name, "吊篮回风坡" | "云渊托流");
        let Some(from) = lattice.spot(p).filter(|s| everywhere.contains_key(s) || bed) else {
            bad.push(format!("{p:?} of {} cannot be reached at all", STRETCHES[k].name));
            continue;
        };
        let at = (from.0 as f32 * Lattice::CELL, from.1 as f32 * Lattice::CELL, lattice.height(from));
        let seen = lattice.reach(at, |how| forward || (bed && matches!(how, How::Moss | How::Wind)));
        // Beyond the last chasm the chapter is over.
        if !seen.contains_key(&home) && p != map.ends[roads(|r| r == Role::Main).last().unwrap()].0 {
            bad.push(format!("no way home from {p:?} of {}", STRETCHES[k].name));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The falls, pads and locks cannot be walked round: without them he stays near the altar.
#[test]
fn no_road_leads_past_a_mechanism() {
    let lattice = Lattice::new(0);
    let seen = lattice.reach(STRETCHES[1].start, |_| false);
    let map = gorge();
    let ahead: Vec<String> = map.stations.iter()
        .filter(|t| matches!(t.what, Step::Sprite(n) if n != 6) && lattice.spot(t.at).is_some_and(|s| seen.contains_key(&s)))
        .map(|t| format!("{:?}", t.what)).collect();
    assert!(ahead.is_empty(), "{ahead:?} without any mechanism");
}

#[test]
fn shortcuts_open_from_their_far_end_only() {
    for plan in STRETCHES {
        let Role::Shortcut(bit) = plan.role else { continue };
        let shut = Lattice::new(0);
        let open = Lattice::new(1 << bit);
        let end = gorge().ends[STRETCHES.iter().position(|s| s.name == plan.name).unwrap()].0;
        let way = |l: &Lattice, a: P, b: P| l.reach(a, |_| false).contains_key(&l.spot(b).unwrap());
        assert!(way(&open, plan.start, end) && way(&open, end, plan.start), "{} leads both ways once it is open", plan.name);
        assert!(!way(&shut, end, plan.start), "{} is no shortcut: there is a way already", plan.name);
    }
}

/// Hero himself, with his real physics, along every stretch: on foot, over the ledges and through the greybox links.
#[test]
fn hero_walks_every_stretch() {
    within(Chapter::Gorge, || {
        let mut bad: Vec<String> = vec![];
        for (k, plan) in STRETCHES.iter().enumerate() {
            let mut world = Greybox::new();
            world.hero.unlocked_platforms = 0b1010;
            world.prepare();
            world.put(plan.start);
            let mut pilot = Pilot::on(k);
            let mut ticks = 0;
            while let Some(action) = pilot.next(&world, 1.0 / 60.0) {
                world.step(1.0 / 60.0, action, |_| {});
                ticks += 1;
                assert!(ticks < 60 * 240, "{} takes for ever", plan.name);
            }
            if !pilot.is_done() {
                bad.push(format!("he gives up at {:?} on {}", world.here(), pilot.describe()));
                continue;
            }
            let (end, hero) = (gorge().ends[k].0, &world.hero);
            let off = span(end, (hero.x, hero.z, hero.floor() + hero.height));
            if off > 0.9 {
                bad.push(format!("{}: he stops at ({:.1}, {:.1}, {:.1}), {off:.1} m from {end:?}", plan.name, hero.x, hero.z, hero.floor()));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    });
}

/// The way back over every road one can walk both ways.
#[test]
fn hero_walks_the_roads_backwards() {
    within(Chapter::Gorge, || {
        let mut bad: Vec<String> = vec![];
        for plan in STRETCHES {
            let mut here = plan.start;
            for step in plan.steps {
                if let Step::Walk(nodes) = *step {
                    let mut way: Vec<P> = std::iter::once(here).chain(nodes.iter().copied()).collect();
                    way.reverse();
                    let mut world = Greybox::new();
                    world.hero.unlocked_platforms = 0xFF;
                    world.works.open_all();
                    world.foes.quiet = true;
                    world.put(way[0]);
                    for &goal in &way[1..] {
                        for _ in 0..60 * 15 {
                            if (goal.0 - world.hero.x).hypot(goal.1 - world.hero.z) < 0.35 {
                                break;
                            }
                            let action = walk(&world, goal);
                            world.step(1.0 / 60.0, action, |_| {});
                        }
                        let hero = &world.hero;
                        let off = span(goal, (hero.x, hero.z, hero.floor()));
                        if off > 0.9 {
                            bad.push(format!("{}: {off:.1} m from {goal:?}", plan.name));
                            break;
                        }
                    }
                }
                match *step {
                    Step::Walk(nodes) => here = nodes[nodes.len() - 1],
                    Step::Hop(_, to) | Step::Drop(to) => here = to,
                    _ => {}
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    });
}

#[test]
fn a_road_overhead_is_a_roof() {
    within(Chapter::Gorge, || {
        // Under the bridge of 船闸坪, on the court where the flume ends, and up on that bridge
        for at in [(103.0, 80.8, 6.0), (106.0, 83.0, 16.0), (2.3, 90.0, -1.6), (-94.0, 121.6, -6.0)] {
            let mut hero = Hero::new();
            hero.teleport_to_xyz(at.0, at.2 + 0.3, at.1);
            assert!((hero.floor() - at.2).abs() < 0.45, "{at:?}: he stands at {}", hero.floor());
            let mut peak: f32 = 0.0;
            for tick in 0..90 {
                let jump = matches!(tick, 0 | 18);
                hero.step(1.0 / 60.0, ActionInput { jump_pressed: jump, ..Default::default() }, |_| {});
                peak = peak.max(hero.floor() + hero.height - at.2);
            }
            assert!((hero.floor() - at.2).abs() < 0.45 && hero.height < 0.05, "{at:?}: he lands at {}", hero.floor());
            assert!(peak > 1.5, "{at:?}: room for both jumps, not {peak}");
            assert!(chapter::clearance(at.0, at.1, at.2, 0) <= 0.0, "{at:?}");
        }
    });
}

#[test]
fn chapter_one_is_what_it_was_while_the_gorge_is_open() {
    let valley = Hero::new();
    let gorge = within(Chapter::Gorge, Hero::new);
    let start = STRETCHES[0].start;
    assert_eq!((valley.x, valley.z), crate::scene::RING_CENTER);
    assert_eq!((gorge.x, gorge.z), (start.0, start.1));
    assert_eq!(chapter::current(), Chapter::Valley);
}

/// One journey from the south pool to the last door, never set down anywhere: all three wings, all crowns, and home by
/// the shortcuts or on foot. `--chapter 2 --autoplay` shows the same.
#[test]
fn hero_crosses_the_whole_gorge_in_one_journey() {
    // The window does not run at the rate of the tests.
    for fps in [30.0, 47.0, 60.0, 120.0, 144.0] {
        journey(1.0 / fps);
    }
}

/// Every order of the three wings gets him out of the gorge, without a single crown.
#[test]
fn every_order_of_the_wings_leads_out_without_a_crown() {
    std::thread::scope(|all| {
        for order in [['E', 'W', 'N'], ['E', 'N', 'W'], ['W', 'E', 'N'], ['W', 'N', 'E'], ['N', 'E', 'W'], ['N', 'W', 'E']] {
            all.spawn(move || {
                let world = travel(1.0 / 60.0, crate::gorge_tour::crownless(order), &format!("{order:?}"));
                assert_eq!(world.sprites, 0x7FFF & !(1 << 4 | 1 << 9 | 1 << 13), "{order:?}");
                assert!(world.blessed && world.story.cleared, "{order:?}");
            });
        }
    });
}

fn journey(dt: f32) {
    let world = travel(dt, Tour::new(), "all of it");
    assert_eq!((world.sprites, world.lamps), (0x7FFF, 0x1F));
    assert!(world.blessed && world.story.cleared && world.foes.has_won_court() && world.foes.has_won_summit());
}

/// From the first scene to the last, on that tour.
fn travel(dt: f32, mut tour: Tour, name: &str) -> Greybox {
    within(Chapter::Gorge, || {
        let (mut world, mut ticks) = (Greybox::new(), 0);
        world.begin();
        let place = |w: &Greybox| (w.hero.x, w.hero.z, w.hero.floor() + w.hero.height);
        while let Some(action) = tour.next(&world, dt) {
            let before = place(&world);
            world.step(dt, action, |_| {});
            let leap = span(before, place(&world));
            // A step up, and as fast as anything carries him; into a cave and out of it he goes while the picture is dark.
            assert!(world.passage.dark() > 0.98 || leap < 0.65 + 12.0 * dt, "{name}: he leaps {leap:.1} m from {before:?} to {:?}, {}: {}, {:.1} {:.1}", place(&world), tour.now(), tour.lost(), action.move_x, action.move_y);
            ticks += 1;
        }
        println!("{:.1} min", ticks as f32 * dt / 60.0);
        assert!(tour.is_done(), "{name}: he gives up at {:?}, {}: {}", place(&world), tour.now(), tour.lost());
        let end = gorge().ends[STRETCHES.iter().position(|s| s.name == "X-01").unwrap()].0;
        assert!(span(place(&world), end) < 3.0);
        world
    })
}

/// A lantern is lit with the button and not by walking past, once each; at the court of bamboo the first press lights it
/// and only the next one takes him down the dry bamboo. Nobody walks through it.
#[test]
fn a_lantern_is_lit_on_the_button() {
    use crate::{gorge_story::Scene, gorge_travel::{landing, LAMPS}};
    within(Chapter::Gorge, || {
        let ask = ActionInput { interact_pressed: true, ..Default::default() };
        for (n, &lamp) in LAMPS.iter().enumerate() {
            let mut world = Greybox::new();
            world.foes.quiet = true;
            world.put(landing(n));
            hold(&mut world, 0.5, ActionInput::default());
            assert!(world.lamps == 0 && !world.can_open_map(), "lantern {n} lights by itself");
            world.step(TICK, ask, |_| {});
            assert!(world.lamps == 1 << n && matches!(world.story.scene, Some((Scene::Lights, _))) && !world.is_carried());
            hold(&mut world, 1.7, ActionInput::default());
            assert!(world.story.scene.is_none() && world.stands() && span(world.here(), landing(n)) < 0.3 && world.can_open_map());
            world.step(TICK, ask, |_| {});
            assert_eq!(world.is_carried(), n == 2, "lantern {n}");
            // Straight at it from where he stands
            let mut world = Greybox::new();
            world.foes.quiet = true;
            world.put(landing(n));
            let (dx, dz) = (lamp.0 - world.here().0, lamp.1 - world.here().1);
            let d = dx.hypot(dz);
            for _ in 0..90 {
                world.step(TICK, ActionInput { move_x: dx / d, move_y: dz / d, ..Default::default() }, |_| {});
                assert!((world.here().0 - lamp.0).hypot(world.here().1 - lamp.1) > 0.6, "he stands in lantern {n}");
            }
            assert!(gorge().clearance(lamp.0, lamp.1, lamp.2, 0) < 0.0, "lantern {n} stands on its road");
        }
    });
}

/// From every lantern to every other that burns, with the pad alone: the gorge stands still while he looks, he comes down
/// on his feet, and from there he gets home. What does not burn cannot be chosen.
#[test]
fn he_travels_between_burning_lanterns() {
    use crate::gorge_travel::{landing, LANTERNS};
    within(Chapter::Gorge, || {
        let map = ActionInput { map_pressed: true, ..Default::default() };
        let go = ActionInput { interact_pressed: true, ..Default::default() };
        for fps in [30.0, 60.0, 144.0] {
            let dt = 1.0 / fps;
            for lit in 1u8..1 << LANTERNS {
                for from in (0..LANTERNS).filter(|n| lit & 1 << n != 0) {
                    let mut world = Greybox::new();
                    world.lamps = lit;
                    world.put(landing(from));
                    (0..10).for_each(|_| world.step(dt, ActionInput::default(), |_| {}));
                    world.step(dt, map, |_| {});
                    assert!(world.travel.open);
                    // Wherever the pad leads
                    let (mut found, mut open) = (vec![world.travel.cursor], vec![world.travel.cursor]);
                    while let Some(at) = open.pop() {
                        for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                            world.travel.cursor = at;
                            world.step(dt, ActionInput::default(), |_| {});
                            world.step(dt, ActionInput { move_x: x, move_y: y, ..Default::default() }, |_| {});
                            let now = world.travel.cursor;
                            assert!(lit & 1 << now != 0, "lit {lit:05b}: {now} does not burn");
                            if !found.contains(&now) {
                                found.push(now);
                                open.push(now);
                            }
                        }
                    }
                    assert_eq!(found.len() as u32, lit.count_ones(), "lit {lit:05b} from {from}");
                    if lit != 0b11111 && fps != 60.0 {
                        continue;
                    }
                    for to in (0..LANTERNS).filter(|n| lit & 1 << n != 0) {
                        let (time, beasts, here) = (world.time, world.foes.turtles.map(|t| t.at), world.here());
                        world.travel.cursor = to;
                        (0..20).for_each(|_| world.step(dt, ActionInput { jump_pressed: true, ..Default::default() }, |_| {}));
                        assert!(world.time == time && world.foes.turtles.map(|t| t.at) == beasts && world.here() == here);
                        world.step(dt, go, |_| {});
                        let stays = span(landing(to), here) < 1.0;
                        assert_eq!(world.travel.clouds.holds(), !stays, "from {from} to {to}");
                        (0..(1.5 * fps) as usize).for_each(|_| world.step(dt, ActionInput::default(), |_| {}));
                        assert!(world.travel.open == stays && world.travel.clouds.cover() == 0.0);
                        if !stays {
                            assert!(world.stands() && span(world.here(), landing(to)) < 0.4 && world.travel.last == Some(to), "to {to}: {:?}", world.here());
                            assert!(!world.hero.paused);
                            world.put(landing(from));
                            world.step(dt, map, |_| {});
                        }
                        assert!(world.travel.open);
                    }
                    // Escape only shuts the map.
                    world.step(dt, ActionInput { pause_pressed: true, cancel_pressed: true, ..Default::default() }, |_| {});
                    assert!(!world.travel.open && !world.hero.paused);
                }
            }
        }
        let lattice = Lattice::new(0);
        let home = lattice.spot(STRETCHES[1].start).unwrap();
        for n in 0..LANTERNS {
            assert!(lattice.reach(landing(n), |_| false).contains_key(&home), "from lantern {n} he does not get home on foot");
        }
    });
}

/// Nobody is torn out of a ride, a climb or a scene. Travelling ends the trial of the rings and nothing else.
#[test]
fn travelling_takes_nothing_from_him() {
    use crate::gorge_travel::landing;
    within(Chapter::Gorge, || {
        let map = ActionInput { map_pressed: true, ..Default::default() };
        let mut world = Greybox::new();
        world.lamps = 0b11111;
        world.put(landing(2));
        world.step(TICK, ActionInput { interact_pressed: true, ..Default::default() }, |_| {});
        assert!(world.is_carried());
        world.step(TICK, map, |_| {});
        assert!(!world.travel.open, "out of a ride");
        world.stage("teaches");
        world.step(TICK, map, |_| {});
        assert!(!world.travel.open, "out of the lesson");
        let mut world = Greybox::new();
        world.prepare();
        (world.lamps, world.sprites) = (0b11111, 0x0FFF);
        (world.foes.guard.beat, world.works.ring, world.works.left) = (2, 3, 9.0);
        world.put(landing(4));
        hold(&mut world, 0.2, ActionInput::default());
        let kept = world.milestones();
        world.step(TICK, map, |_| {});
        assert_eq!(world.travel.cursor, 0, "from far away he most likely wants to go home");
        world.step(TICK, ActionInput { interact_pressed: true, ..Default::default() }, |_| {});
        hold(&mut world, 1.5, ActionInput::default());
        assert!(span(world.here(), landing(0)) < 0.4);
        assert_eq!((world.milestones(), world.works.ring), (kept, 0));
        // The map and the last lantern come back with the save, and where a road has gone he starts at that lantern.
        let mut save = crate::save::Save::default();
        world.write_to(&mut save);
        save.set_world("ch2_hero", "300.00 300.00 55.00");
        let mut again = Greybox::new();
        again.read_from(&save);
        assert_eq!((again.travel.last, again.travel.seen), (Some(0), world.travel.seen));
        assert!(world.travel.seen != 0 && span(again.here(), landing(0)) < 0.4, "{:?}", again.here());
        save.set_world("ch2_lamp", "");
        again.read_from(&save);
        assert!(span(again.here(), STRETCHES[0].start) < 0.6, "{:?}", again.here());
    });
}

/// Whenever he quits, in the middle of a ride, a fight, a climb or a scene: nothing he has done is lost, no scene plays
/// again, he stands on a road, and from there he gets home on foot.
#[test]
fn he_may_quit_at_any_moment() {
    within(Chapter::Gorge, || {
        let (mut world, mut tour, mut bad) = (Greybox::new(), Tour::new(), vec![]);
        world.begin();
        let mut t = 0;
        while let Some(action) = tour.next(&world, TICK) {
            world.step(TICK, action, |_| {});
            t += 1;
            // Never at the same point of a cycle twice
            if t % 293 != 0 {
                continue;
            }
            let mut save = crate::save::Save::default();
            world.write_to(&mut save);
            let text = save.serialize_for_test();
            let mut read = crate::save::Save::default();
            read.deserialize_for_test(&text);
            let mut again = Greybox::new();
            again.read_from(&read);
            let what = format!("tick {t}, {}, {:?}", tour.now(), world.here());
            if again.milestones() != world.milestones() {
                bad.push(format!("{what}: {:?} became {:?}", world.milestones(), again.milestones()));
            }
            if again.story.scene.is_some() {
                bad.push(format!("{what}: a scene plays again"));
            }
            let mut second = crate::save::Save::default();
            again.write_to(&mut second);
            for key in ["ch2_works", "ch2_done", "ch2_foes", "ch2_fence", "ch2_gates", "ch2_story", "ch2_sprites"] {
                if second.get_world(key) != read.get_world(key) {
                    bad.push(format!("{what}: {key} {:?} became {:?}", read.get_world(key), second.get_world(key)));
                }
            }
            hold(&mut again, 1.5, ActionInput::default());
            let h = again.here();
            let lattice = Lattice::new(again.hero.unlocked_platforms);
            let beyond = h.1 < -17.0 && (h.0 - 8.0).abs() < 4.0 && h.2 > 25.0;
            let home = lattice.spot(STRETCHES[1].start).unwrap();
            let south = h.1 > 74.0 && h.0.abs() < 14.0 && h.2 < 4.5;
            let near = (-3..=3).flat_map(|i| (-3..=3).map(move |j| (h.0 + i as f32 * 0.4, h.1 + j as f32 * 0.4, h.2 + 0.2)));
            let bed = |p: P| (p.2 - 9.0).abs() < 1.0 && (p.0 - 8.0).hypot(p.1 + 11.0) < 8.0 || (p.2 - 51.0).abs() < 1.6 && (p.0 + 53.0).hypot(p.1 + 33.0) < 9.0;
            let ways = near.filter_map(|p| lattice.spot(p).map(|s| (p, s))).any(|(p, s)| {
                (lattice.height(s) - h.2).abs() < 4.4 && lattice.reach((p.0, p.1, lattice.height(s)), |how| south || bed(p) && matches!(how, How::Moss | How::Wind)).contains_key(&home)
            });
            if h.2 < -10.0 || !beyond && !ways {
                bad.push(format!("{what}: comes back to {h:?} and does not get home"));
            }
        }
        assert!(tour.is_done() && t > 30_000);
        assert!(bad.is_empty(), "{} of {}: {:#?}", bad.len(), t / 293, &bad[..bad.len().min(12)]);
    });
}

/// He comes up out of the pool, nothing he does moves him before the camera is back, but any button brings it back. It
/// happens once.
#[test]
fn he_arrives_once() {
    use crate::gorge_story::Scene;
    within(Chapter::Gorge, || {
        let go = ActionInput { move_y: -1.0, ..Default::default() };
        let mut world = Greybox::new();
        world.read_from(&crate::save::Save::default());
        let start = world.here();
        assert!(matches!(world.story.scene, Some((Scene::Enters, _))) && world.hero.form == crate::sim::Form::Water);
        hold(&mut world, 3.3, go);
        assert!(world.story.scene.is_some() && span(world.here(), start) < 0.2);
        hold(&mut world, 1.5, go);
        assert!(world.story.scene.is_none() && world.here().1 < start.1 - 2.0);
        let mut quick = Greybox::new();
        quick.begin();
        hold(&mut quick, 0.5, go);
        quick.step(TICK, ActionInput { jump_pressed: true, ..go }, |_| {});
        assert!(quick.story.scene.is_none());
        let mut save = crate::save::Save::default();
        world.write_to(&mut save);
        let mut again = Greybox::new();
        again.read_from(&save);
        assert!(again.story.scene.is_none() && again.story.opened);
    });
}

/// Twelve are not enough if a wing has only two. The one that is missing wakes her, wherever he is and once only; while she
/// wakes nothing moves, and nobody is taught anything from afar.
#[test]
fn she_wakes_once_and_only_for_three_of_each_wing() {
    use crate::gorge_story::{nest, Scene, FLIES};
    within(Chapter::Gorge, || {
        let mut world = Greybox::new();
        // Two of the east, all of the west, all of the north-west, the first and the gate: 1 + 2 + 5 + 4 + 1
        world.sprites = 1 | 0b1_0100 | 0b11_1110_0000 | 0b11_1100_0000_0000 | 1 << 14;
        assert_eq!(world.sprites.count_ones(), 13);
        hold(&mut world, 3.0, ActionInput::default());
        assert!(!world.story.woken && world.story.scene.is_none());
        // The third of the east, 80 m from the altar
        world.foes.cages[0] = false;
        world.put(nest(2));
        hold(&mut world, 0.2, ActionInput::default());
        assert!(world.sprites & 2 != 0 && !world.story.woken, "her child is still on its way");
        assert_eq!(world.story.counted(world.sprites).count_ones(), 13);
        hold(&mut world, FLIES + 0.1, ActionInput::default());
        assert!(matches!(world.story.scene, Some((Scene::Wakes, _))) && world.story.counted(world.sprites).count_ones() == 14);
        let (here, beasts) = (world.here(), world.foes.turtles.map(|t| t.at));
        hold(&mut world, 3.0, ActionInput { move_x: 1.0, sprint_held: true, jump_pressed: true, interact_pressed: true, ..Default::default() });
        assert!(world.story.scene.is_some() && world.here() == here && world.foes.turtles.map(|t| t.at) == beasts);
        hold(&mut world, 2.0, ActionInput::default());
        assert!(world.story.scene.is_none() && world.story.woken && !world.blessed && world.hero.unlocked_forms == 2);
        assert!(world.story.column(world.blessed) > 43.0);
        let mut save = crate::save::Save::default();
        world.write_to(&mut save);
        let mut again = Greybox::new();
        again.read_from(&save);
        hold(&mut again, 3.0, ActionInput::default());
        assert!(again.story.scene.is_none() && again.story.woken && again.story.column(false) > 43.0, "she does not wake twice");
    });
}

/// Before her, on the button: 5.8 s, at any rate, and he stands there as wind. Whoever leaves before it is done has learnt
/// nothing and may ask again; after that nothing is taught twice, and a crown found later is one more and no new scene.
#[test]
fn she_teaches_him_once() {
    use crate::{gorge_story::{nest, Scene, PUPIL, TURNS}, sim::Form};
    within(Chapter::Gorge, || {
        let ask = ActionInput { interact_pressed: true, ..Default::default() };
        for fps in [30.0, 60.0, 144.0] {
            let ready = || {
                let mut world = Greybox::new();
                (world.sprites, world.story.woken) = (0x7FFF & !(1 << 13), true);
                world.put((1.8, 43.6, 4.0));
                world
            };
            let run = |world: &mut Greybox, seconds: f32| (0..(seconds * fps) as usize).for_each(|_| world.step(1.0 / fps, ActionInput::default(), |_| {}));
            let mut asleep = Greybox::new();
            asleep.put((1.8, 43.6, 4.0));
            asleep.step(1.0 / fps, ask, |_| {});
            assert!(asleep.story.scene.is_none());
            let mut world = ready();
            world.step(1.0 / fps, ask, |_| {});
            assert!(matches!(world.story.scene, Some((Scene::Teaches, _))));
            // He quits too early …
            run(&mut world, TURNS - 0.3);
            assert!(!world.blessed && span(world.here(), PUPIL) < 0.8, "{:?}", world.here());
            let mut save = crate::save::Save::default();
            world.write_to(&mut save);
            let mut again = Greybox::new();
            again.read_from(&save);
            assert!(!again.blessed && again.story.woken && again.story.scene.is_none());
            // … or stays.
            run(&mut world, 0.5);
            assert!(world.blessed && world.hero.unlocked_forms == 3 && world.hero.form == Form::Wind);
            run(&mut world, Scene::Teaches.lasts() - TURNS);
            assert!(world.story.scene.is_none() && world.hero.height < 0.3 && span(world.here(), PUPIL) < 0.4, "{:?}", world.here());
            assert!(world.story.column(world.blessed) == 0.0);
            world.step(1.0 / fps, ask, |_| {});
            assert!(world.story.scene.is_none(), "not twice");
            world.works.crowned = true;
            world.put(nest(14));
            run(&mut world, 3.0);
            assert!(world.sprites == 0x7FFF && world.story.scene.is_none() && world.story.counted(world.sprites) == 0x7FFF);
        }
    });
}

/// Only who has been taught, and only past the second shadow. It is kept, and does not happen again on the next visit.
#[test]
fn the_gorge_is_left_once() {
    use crate::gorge_story::Scene;
    within(Chapter::Gorge, || {
        let mut world = Greybox::new();
        world.put((8.0, -23.0, 26.0));
        hold(&mut world, 1.0, ActionInput::default());
        assert!(world.story.scene.is_none(), "without her nobody leaves");
        world.prepare();
        world.put((8.0, -21.0, 26.0));
        hold(&mut world, 1.0, ActionInput::default());
        assert!(world.story.scene.is_none(), "not on the near side of the shadow");
        hold(&mut world, 1.0, ActionInput { move_y: -1.0, ..Default::default() });
        assert!(matches!(world.story.scene, Some((Scene::Leaves, _))) && world.story.cleared);
        hold(&mut world, 4.0, ActionInput::default());
        assert!(world.story.scene.is_none());
        let mut save = crate::save::Save::default();
        world.write_to(&mut save);
        let mut again = Greybox::new();
        again.read_from(&save);
        hold(&mut again, 2.0, ActionInput { move_y: 1.0, ..Default::default() });
        hold(&mut again, 2.0, ActionInput { move_y: -1.0, ..Default::default() });
        assert!(again.story.cleared && again.story.scene.is_none());
    });
}

const TICK: f32 = 1.0 / 60.0;

/// For so many seconds the same buttons.
fn hold(world: &mut Greybox, seconds: f32, action: ActionInput) {
    for _ in 0..(seconds / TICK).round() as usize {
        world.step(TICK, action, |_| {});
    }
}

/// Both stone doors stop him in every form, walking, sprinting and jumping, until they have sunk.
#[test]
fn nobody_gets_past_a_shut_door() {
    use crate::{gorge_works::{at_door, DOORS, DOOR_SINKS}, sim::FORMS};
    within(Chapter::Gorge, || {
        for (k, &((x, z, y), (ax, az), half)) in DOORS.iter().enumerate() {
            for form in &FORMS[..3] {
                for aside in [-0.8, 0.0, 0.8] {
                    for open in [false, true] {
                        let mut world = Greybox::new();
                        world.hero.unlocked_forms = 3;
                        world.works.doors[k] = if open { DOOR_SINKS } else { 0.0 };
                        let side = aside * half;
                        world.put((x - ax * 1.6 - az * side, z - az * 1.6 + ax * side, y));
                        world.hero.switch_form(*form, false);
                        for t in 0..60 * 3 {
                            let go = ActionInput { move_x: ax, move_y: az, sprint_held: true, jump_pressed: t % 25 == 5, jump_held: true, ..Default::default() };
                            world.step(TICK, go, |_| {});
                            if at_door(k, world.here()).is_none_or(|d| d > 0.0) {
                                break;
                            }
                        }
                        let past = at_door(k, world.here()).is_none_or(|d| d > 0.0);
                        assert_eq!(past, open, "door {k} as {} at {side}: {:?}", *form as u8, world.here());
                    }
                }
            }
        }
    });
}

/// Whoever leaves the flume off its middle gets the bridge down from the bank, but not at a stroll.
#[test]
fn a_missed_wedge_can_be_rammed() {
    use crate::{gorge_world::wedge, seep_flume::way};
    within(Chapter::Gorge, || {
        let (k, l) = gorge().links.iter().enumerate().find(|(_, l)| l.how == How::Bridge).unwrap();
        let (ax, az) = way(l);
        for (pace, falls) in [(0.5, false), (1.0, true)] {
            let mut world = Greybox::new();
            world.put((l.from.0 - ax * 1.4, l.from.1 - az * 1.4, l.from.2));
            world.hero.switch_form(crate::sim::Form::Water, false);
            hold(&mut world, 1.0, ActionInput { move_x: ax * pace, move_y: az * pace, ..Default::default() });
            hold(&mut world, 1.5, ActionInput::default());
            assert_eq!(world.is_open(k), falls, "at {pace} of his speed, wedge at {:?}", wedge(l));
        }
    });
}

/// From `metres` before the cairn (seen that way) straight at it, sprinting or walking, for so many seconds.
fn run_at(world: &mut Greybox, k: usize, (ax, az): (f32, f32), metres: f32, sprint: bool, fps: f32, seconds: f32) {
    let (x, z, y) = crate::gorge_cairns::CAIRNS[k].0;
    world.put((x - ax * metres, z - az * metres, y + 0.6));
    for t in 0..(seconds * fps) as usize {
        let go = (t as f32) < 0.75 * fps;
        let action = if go { ActionInput { move_x: ax, move_y: az, sprint_held: sprint, ..Default::default() } } else { ActionInput::default() };
        world.step(1.0 / fps, action, |_| {});
    }
}

/// Run down with a sprint, each cairn is of use: the first and the last turn the turtle before them over, the second
/// breaks the fence. At a walk it is a heap of stones that stands in the way.
#[test]
fn every_cairn_is_of_use() {
    use crate::{gorge_cairns::{ABOVE_FENCE, CAIRNS}, gorge_foes::{Turtle, TURTLES}};
    within(Chapter::Gorge, || {
        for fps in [30.0, 60.0, 144.0] {
            for (k, &(p, way)) in CAIRNS.iter().enumerate() {
                let mut world = Greybox::new();
                run_at(&mut world, k, way, 2.4, false, fps, 1.0);
                assert!(world.cairns.stands(k) && span(world.here(), p) > 0.7, "he walks through cairn {k}: {:?}", world.here());
                let mut world = Greybox::new();
                run_at(&mut world, k, way, 2.4, true, fps, 4.5);
                assert!(!world.cairns.stands(k), "cairn {k} withstands a sprint at {fps}");
                if k == ABOVE_FENCE {
                    world.put((0.0, 104.0, -2.0));
                    hold(&mut world, 9.0, ActionInput::default());
                    assert!(!world.cairns.stands(k), "it is of no use any more and yet it is back");
                    assert!(!world.cairns.is_fenced(), "the fence holds after {} hits at {fps}", world.cairns.cracks);
                } else {
                    let near = (0..TURTLES.len()).min_by(|&a, &b| span(TURTLES[a], p).total_cmp(&span(TURTLES[b], p))).unwrap();
                    let t = &world.foes.turtles[near];
                    assert!(matches!(t.mode, Turtle::Lies(_)), "turtle {near} is {:?} after cairn {k} at {fps}", t.mode);
                }
            }
        }
    });
}

/// Nobody gets past the fence without the stones, and however he wastes them, the heap grows again until it is open.
#[test]
fn the_fence_wants_the_stones_and_never_runs_out_of_them() {
    use crate::{gorge_cairns::{fence_at, ABOVE_FENCE, CAIRNS, FENCE}, sim::FORMS};
    within(Chapter::Gorge, || {
        let (p, (ax, az), half) = FENCE;
        for form in &FORMS[..3] {
            for aside in [-0.8, 0.0, 0.8] {
                let mut world = Greybox::new();
                world.hero.unlocked_forms = 3;
                world.put((p.0 - ax * 1.6 - az * half * aside, p.1 - az * 1.6 + ax * half * aside, p.2 + 0.7));
                world.hero.switch_form(*form, false);
                for t in 0..60 * 3 {
                    let go = ActionInput { move_x: ax, move_y: az, sprint_held: true, jump_pressed: t % 25 == 5, jump_held: true, ..Default::default() };
                    world.step(TICK, go, |_| {});
                    let h = world.here();
                    assert!(fence_at(h).is_none_or(|d| d < 0.0) && (h.0 - p.0) * ax + (h.1 - p.1) * az < 0.0, "{form:?} gets past at {h:?}");
                }
                assert!(world.cairns.is_fenced());
            }
        }
        let (way, back) = (CAIRNS[ABOVE_FENCE].1, 1.7);
        for turn in 1..8 {
            let (s, c) = (turn as f32 * std::f32::consts::TAU / 8.0).sin_cos();
            let mut world = Greybox::new();
            run_at(&mut world, ABOVE_FENCE, (way.0 * c - way.1 * s, way.0 * s + way.1 * c), back, true, 60.0, 14.0);
            assert!(world.cairns.stands(ABOVE_FENCE) || !world.cairns.is_fenced(), "after a run from {turn}/8 no stones are left");
            if world.cairns.is_fenced() {
                run_at(&mut world, ABOVE_FENCE, way, 2.4, true, 60.0, 4.5);
                assert!(!world.cairns.is_fenced(), "{turn}/8: {} hits", world.cairns.cracks);
            }
        }
        // Open it stays open.
        let mut world = Greybox::new();
        world.cairns.open_fence();
        let mut save = crate::save::Save::default();
        world.write_to(&mut save);
        let mut again = Greybox::new();
        again.read_from(&save);
        assert!(!again.cairns.is_fenced() && Greybox::new().cairns.is_fenced());
    });
}

/// At a walk the gate is down again before he gets there; at a sprint he gets through, and after that it lets him pass
/// both ways for good. Nobody gets under it or over it otherwise.
#[test]
fn a_gate_wants_a_sprint() {
    use crate::gorge_trail::GATES;
    within(Chapter::Gorge, || {
        for fps in [30.0, 60.0, 144.0] {
            for (k, g) in GATES.iter().enumerate() {
                for sprint in [false, true] {
                    let mut world = Greybox::new();
                    world.cairns.open_fence();
                    let last = g.stones[g.stones.len() - 1];
                    world.put(last);
                    // With two of them he comes from the other one.
                    world.trail.gates[k].left = [g.holds - 0.45; 2];
                    let steps = |s: f32| (s * fps) as usize;
                    (0..steps(0.3)).for_each(|_| world.step(1.0 / fps, ActionInput::default(), |_| {}));
                    if g.stones.len() == 2 {
                        world.trail.gates[k].left[0] = g.holds - 0.45;
                    }
                    let (dx, dz) = (g.at.0 + g.way.0 * 1.5 - last.0, g.at.1 + g.way.1 * 1.5 - last.1);
                    let d = dx.hypot(dz);
                    for t in 0..steps(3.0) {
                        let jump = !sprint && t == steps(1.2);
                        world.step(1.0 / fps, ActionInput { move_x: dx / d, move_y: dz / d, sprint_held: sprint, jump_pressed: jump, jump_held: true, ..Default::default() }, |_| {});
                    }
                    assert_eq!(g.along(world.here(), 9.0).is_none_or(|d| d > 0.0), sprint, "gate {k} at {fps}, sprint {sprint}: {:?}", world.here());
                    assert_eq!(world.trail.gates[k].done, sprint);
                    if sprint {
                        let mut save = crate::save::Save::default();
                        world.write_to(&mut save);
                        let mut again = Greybox::new();
                        again.read_from(&save);
                        assert!(again.trail.gates[k].done && !again.trail.is_shut(k));
                    }
                }
                // From behind it opens by itself: nobody is shut out on his way home.
                let mut world = Greybox::new();
                world.put((g.at.0 + g.way.0 * 0.95, g.at.1 + g.way.1 * 0.95, g.at.2));
                hold(&mut world, 1.5, ActionInput { move_x: -g.way.0, move_y: -g.way.1, ..Default::default() });
                assert!(g.along(world.here(), 9.0).is_none_or(|d| d < -1.0), "gate {k} shuts him out: {:?}", world.here());
            }
        }
    });
}

/// Whoever stands in the circle is swept out of it, not over the edge; whoever stands beside it is left alone.
#[test]
fn an_arm_sweeps_him_out_and_not_down() {
    use crate::gorge_trail::SWEEPERS;
    within(Chapter::Gorge, || {
        for fps in [30.0, 60.0, 144.0] {
            for (k, s) in SWEEPERS.iter().enumerate() {
                for n in 0..8 {
                    let (sin, cos) = (n as f32 * std::f32::consts::TAU / 8.0).sin_cos();
                    let mut world = Greybox::new();
                    world.put((s.at.0 + 1.0 * cos, s.at.1 + 1.0 * sin, s.at.2));
                    let mut hit = false;
                    for _ in 0..(6.0 * fps) as usize {
                        let was = world.here();
                        world.step(1.0 / fps, ActionInput::default(), |_| {});
                        hit |= world.hero.impact > 0.9;
                        let h = world.here();
                        assert!((h.0 - was.0).hypot(h.1 - was.1) < 0.5, "arm {k} at {fps}: he leaps from {was:?} to {h:?}");
                    }
                    assert!(hit && (world.here().2 - s.at.2).abs() < 1.5, "arm {k}, {n}/8 at {fps}: hit {hit}, {:?}", world.here());
                }
                let mut world = Greybox::new();
                let out = s.reach + 0.8;
                world.foes.turtles.iter_mut().for_each(|t| t.mode = crate::gorge_foes::Turtle::Lies(-60.0));
                world.put((s.at.0 - s.way.0 * out, s.at.1 - s.way.1 * out, s.at.2));
                let before = world.here();
                hold(&mut world, 3.0, ActionInput { ..Default::default() });
                assert!(k == crate::gorge_trail::WINDY.0 || span(world.here(), before) < 0.05, "arm {k} reaches {:?}", world.here());
            }
        }
    });
}

/// Against a gust water loses ground at a walk and ink gains it. Behind the rocks there is no wind, and nobody is blown
/// off the road.
#[test]
fn a_gust_holds_water_up_and_not_ink() {
    use crate::{gorge_trail::MOUTHS, sim::Form, wpe::Gusts};
    within(Chapter::Gorge, || {
        for (k, m) in MOUTHS.iter().enumerate() {
            let wind = m.wind();
            let gains = |form: Form, start: (f32, f32, f32), go: bool| {
                let mut world = Greybox::new();
                world.put(start);
                world.hero.switch_form(form, true);
                // Until it has just begun
                world.trail.time = Gusts::ROUND * 3.0 - k as f32 + Gusts::CALM + Gusts::WARNS;
                let before = world.here();
                hold(&mut world, if k == 1 { 0.6 } else { 1.3 }, if go { ActionInput { move_x: -wind.0, move_y: -wind.1, ..Default::default() } } else { ActionInput::default() });
                let h = world.here();
                assert!(world.hero.height < 1.0 && (h.2 - before.2).abs() < 3.0, "mouth {k}: he falls to {h:?}");
                -(h.0 - before.0) * wind.0 - (h.1 - before.1) * wind.1
            };
            let u = 0.75;
            let mid = (m.from.0 + (m.to.0 - m.from.0) * u, m.from.1 + (m.to.1 - m.from.1) * u, m.from.2 + (m.to.2 - m.from.2) * u);
            // Beside the rocks and before the arm
            let mid = if k == 1 { (m.from.0 + (m.to.0 - m.from.0) * 0.12 + 0.8 * wind.1, m.from.1 + (m.to.1 - m.from.1) * 0.12 - 0.8 * wind.0, m.from.2) } else { mid };
            let (water, ink) = (gains(Form::Water, mid, true), gains(Form::Ink, mid, true));
            assert!(ink > if k == 1 { 0.6 } else { 1.2 } && water < 0.3, "mouth {k}: ink {ink}, water {water}");
            for &(x, z) in m.rocks {
                let y = m.from.2 + (m.to.2 - m.from.2) * crate::world_spec_ch2::project(m.from, m.to, x, z).0;
                let moved = gains(Form::Water, (x + wind.0 * 1.2, z + wind.1 * 1.2, y + 0.3), false);
                assert!(moved.abs() < 0.3, "mouth {k}: behind the rock he is blown {moved} m");
            }
        }
    });
}

/// Stones come down only while he is on the slope before them, they come down all of it, and they throw him back, not off.
#[test]
fn stones_come_down_while_he_is_there() {
    use crate::gorge_trail::SLOPES;
    within(Chapter::Gorge, || {
        for (k, s) in SLOPES.iter().enumerate() {
            let spot = |far: f32, world: &Greybox| {
                let (x, z) = (s.from.0 + s.way.0 * far, s.from.1 + s.way.1 * far);
                (x, z, gorge().support_below(x, z, s.from.2 + 0.3, world.hero.unlocked_platforms).0)
            };
            for fps in [30.0, 60.0, 144.0] {
                let mut world = Greybox::new();
                world.works.open_all();
                world.put(spot(5.5, &world));
                let (mut far, mut hits) = (0.0f32, 0);
                for _ in 0..(12.0 * fps) as usize {
                    let calm = world.hero.impact < 0.5;
                    world.step(1.0 / fps, ActionInput::default(), |_| {});
                    hits += (calm && world.hero.impact > 0.9) as u32;
                    far = world.trail.slopes[k].rocks.iter().filter(|r| !r.lost).map(|r| span(r.at, s.from)).fold(far, f32::max);
                    assert!(world.hero.floor() > s.from.2 - 9.0, "slope {k}: he falls to {:?}", world.here());
                }
                assert!(far > 6.0 && hits > 0, "slope {k} at {fps}: {far} m, {hits} hits");
            }
            // Between the heaps there is room for him, between a heap and the rim there is not.
            for (n, p) in s.heaps().into_iter().enumerate() {
                let out = [-1.0, 1.0][n] * 0.9;
                let (x, z) = (p.0 - s.way.1 * out, p.1 + s.way.0 * out);
                assert!(gorge().clearance(x, z, p.2, 0) > 0.28, "slope {k}: he can squeeze in behind heap {n}");
            }
            assert!(span(s.heaps()[0], s.heaps()[1]) > 2.0 * (crate::gorge_trail::HEAP + 0.4) + 0.8);
            // Beyond the heap, and far away, nothing rolls.
            for p in [spot(-1.0, &Greybox::new()), (0.0, 104.0, -2.0)] {
                let mut world = Greybox::new();
                world.works.open_all();
                world.put(p);
                hold(&mut world, 8.0, ActionInput::default());
                assert!(world.trail.slopes[k].rocks.is_empty(), "slope {k} with him at {p:?}");
            }
        }
        let mut world = Greybox::new();
        world.put((56.2, 132.2, 32.0));
        hold(&mut world, 8.0, ActionInput::default());
        assert!(world.trail.slopes[1].rocks.is_empty(), "through the shut door");
    });
}

/// Water and wind cannot turn a shell over. They slip off its round back instead of hopping on it for ever, also where
/// the road ends beside it.
#[test]
fn he_slips_off_a_round_back() {
    use crate::gorge_foes::TURTLES;
    within(Chapter::Gorge, || {
        for (k, (x, z, y)) in TURTLES.into_iter().enumerate() {
            for (turn, form) in (0..8).flat_map(|t| [(t, crate::sim::Form::Water), (t, crate::sim::Form::Wind)]) {
                let mut world = Greybox::new();
                world.prepare();
                let (s, c) = (turn as f32 * std::f32::consts::TAU / 8.0).sin_cos();
                world.put((x + 0.25 * c, z + 0.25 * s, y));
                world.hero.height = 1.4;
                world.hero.switch_form(form, false);
                // Until he treads on it
                let trodden = (0..60).any(|_| {
                    let was = world.hero.vy;
                    world.step(TICK, ActionInput::default(), |_| {});
                    was < 0.0 && world.hero.vy > 4.0
                });
                assert!(trodden, "turtle {k}, {form:?}, {turn}: he misses it");
                let back = world.foes.turtles[k].at;
                for _ in 0..33 {
                    let was = world.here();
                    world.step(TICK, ActionInput::default(), |_| {});
                    let leap = (world.here().0 - was.0).hypot(world.here().1 - was.1);
                    assert!(leap < 0.1, "turtle {k}, {form:?}, {turn}: shoved {leap} m aside at once");
                }
                let clear = (world.here().0 - back.0).hypot(world.here().1 - back.1);
                assert!(clear > 0.95, "turtle {k}, {form:?}, {turn}: still {clear} m from its middle");
            }
        }
    });
}

/// Whatever he comes down on, a turtle on its feet or on its back, the guard, a frog or a cairn: he goes up from its
/// top and down beside it, and is not shoved out at its side in one go.
#[test]
fn whatever_he_lands_on_he_is_not_shoved_aside() {
    use crate::{gorge_cairns::CAIRNS, gorge_foes::{Turtle, COURT, FROGS, TURTLES}, sim::Form};
    within(Chapter::Gorge, || {
        for fps in [20.0, 30.0, 60.0, 144.0] {
            for (what, at) in [("turtle", TURTLES[1]), ("turtle on its back", TURTLES[1]), ("frog", FROGS[1]), ("guard", COURT), ("cairn", CAIRNS[0].0)] {
                for (form, n) in [Form::Ink, Form::Water].into_iter().flat_map(|f| (0..10).map(move |n| (f, n as f32))) {
                    let mut world = Greybox::new();
                    if what == "turtle on its back" {
                        world.foes.turtles[1].mode = Turtle::Lies(0.0);
                    }
                    world.put((at.0 + 0.08 * n, at.1, at.2));
                    world.hero.switch_form(form, true);
                    (world.hero.height, world.hero.vy) = (1.9 + 0.17 * n, -3.0);
                    for _ in 0..(1.6 * fps) as usize {
                        let was = world.here();
                        world.step(1.0 / fps, ActionInput::default(), |_| {});
                        let leap = (world.here().0 - was.0).hypot(world.here().1 - was.1);
                        assert!(leap < 7.0 / fps + 0.02, "{what}, {form:?} {n} at {fps}: {leap} m aside at once, {was:?}");
                    }
                }
            }
        }
    });
}

/// Leaning out over the rim he may still be carried back in, though never farther out.
#[test]
fn he_slips_off_a_round_back_at_the_very_rim() {
    within(Chapter::Gorge, || {
        for (k, turtle, him) in [(2, (96.7, 75.4, 6.0), (96.72, 74.95)), (5, (109.4, -43.4, 72.0), (109.12, -43.60)), (6, (-32.99, -17.92, 52.0), (-32.88, -17.81))] {
            let mut world = Greybox::new();
            world.prepare();
            world.put((him.0, him.1, turtle.2));
            world.hero.switch_form(crate::sim::Form::Water, false);
            world.hero.height = 1.4;
            world.foes.turtles[k].at = turtle;
            // It takes him a tenth of a second to come down on it, and half a second to slip off.
            hold(&mut world, 0.7, ActionInput::default());
            let h = world.here();
            assert!((h.0 - turtle.0).hypot(h.1 - turtle.1) > 0.9, "he still hops on turtle {k} at {h:?}");
            assert!(gorge().clearance(h.0, h.1, h.2, 0) < 0.3, "over the edge at {h:?}");
        }
    });
}

/// A blow costs him 2.4 m at any frame rate, wherever he would rather go, and nothing else.
#[test]
fn a_charge_throws_him_back_a_little() {
    use crate::gorge_foes::TURTLES;
    within(Chapter::Gorge, || {
        for fps in [30.0, 60.0, 144.0] {
            let mut world = Greybox::new();
            let (x, z, y) = TURTLES[5];
            world.foes.guard.beat = 3;
            world.foes.guard.mode = crate::gorge_foes::Big::Beaten(9.0);
            // The turtle on the ridge road, away from the wind
            let (x, z, y) = if y > 0.0 { TURTLES[1] } else { (x, z, y) };
            world.put((x - 2.4, z - 0.6, y));
            let (mut from, mut far) = (None, 0.0f32);
            for _ in 0..(3.0 * fps) as usize {
                let was = world.here();
                world.step(1.0 / fps, ActionInput::default(), |_| {});
                let now = world.here();
                if from.is_none() && now.2 - was.2 > 0.01 {
                    from = Some(was);
                }
                if let Some(p) = from {
                    far = far.max((now.0 - p.0).hypot(now.1 - p.1));
                }
            }
            assert!((1.9..3.0).contains(&far), "{far} m at {fps}");
        }
    });
}

/// None of these is to be had by walking up to it.
#[test]
fn a_held_sprite_stays_where_it_is() {
    within(Chapter::Gorge, || {
        for n in [2, 4, 5, 6, 8, 9, 11, 14, 15] {
            let mut world = Greybox::new();
            let at = gorge().stations.iter().find(|s| matches!(s.what, Step::Sprite(k) if k == n)).unwrap().at;
            world.put(at);
            hold(&mut world, 1.0, ActionInput::default());
            assert_eq!(world.sprites, 0, "#{n} comes along without its mechanism");
        }
    });
}

/// Water that stands about on the ridge is blown back to the landing, and stays there.
#[test]
fn the_wind_on_the_ridge_drops_nobody() {
    use crate::wind_draft::RIDGE;
    within(Chapter::Gorge, || {
        let mut world = Greybox::new();
        let (a, b) = (RIDGE.0, RIDGE.1);
        world.put(((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, a.2));
        world.hero.switch_form(crate::sim::Form::Water, false);
        hold(&mut world, 6.0, ActionInput::default());
        assert!(world.stands() && span(world.here(), b) < 1.8, "{:?}", world.here());
    });
}

/// What is done stays done when he comes back, and nobody is put down in the air.
#[test]
fn the_works_survive_saving() {
    within(Chapter::Gorge, || {
        let mut world = Greybox::new();
        world.prepare();
        world.works.open_all();
        world.put(STRETCHES[1].start);
        hold(&mut world, 3.0, ActionInput::default());
        let mut save = crate::save::Save::default();
        world.write_to(&mut save);
        let mut back = Greybox::new();
        back.read_from(&save);
        assert_eq!(back.works.to_text(), world.works.to_text());
        assert_eq!((back.sail, back.blessed, back.sprites, back.lamps), (world.sail, true, world.sprites, world.lamps));
        assert!(span(back.here(), world.here()) < 0.3);
    });
}

/// Someone who presses anything anywhere: wherever he ends up, he still gets home on foot, and nothing breaks.
#[test]
fn no_mischief_locks_him_in() {
    within(Chapter::Gorge, || {
        let mut bad: Vec<String> = vec![];
        for k in roads(|r| !matches!(r, Role::Shortcut(_))) {
            for seed in 0..std::env::var("SEEDS").map_or(2, |v| v.parse().unwrap()) {
                let mut world = Greybox::new();
                if seed % 2 == 1 {
                    world.prepare();
                }
                // Somewhere on that road
                world.put(Pilot::place(k, seed as usize * 5 % STRETCHES[k].steps.len()));
                let mut dice = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(k as u64 * 31 + seed + 1);
                let mut roll = |n: u64| {
                    dice ^= dice << 13;
                    dice ^= dice >> 7;
                    dice ^= dice << 17;
                    dice % n
                };
                for _ in 0..70 {
                    let turn = roll(16) as f32 * std::f32::consts::TAU / 16.0;
                    let still = roll(5) == 0;
                    let go = ActionInput {
                        move_x: if still { 0.0 } else { turn.cos() },
                        move_y: if still { 0.0 } else { turn.sin() },
                        sprint_held: roll(3) == 0,
                        jump_held: roll(2) == 0,
                        ..Default::default()
                    };
                    let press = ActionInput { jump_pressed: roll(2) == 0, interact_pressed: roll(3) == 0, next_elem_pressed: roll(6) == 0, ..go };
                    world.step(TICK, press, |_| {});
                    hold(&mut world, 0.1 + roll(8) as f32 * 0.1, go);
                    let h = world.here();
                    assert!(h.0.is_finite() && h.1.is_finite() && h.2.is_finite(), "{} {seed}: {h:?}", STRETCHES[k].name);
                }
                hold(&mut world, 25.0, ActionInput::default());
                // A hop he is in the middle of may end first.
                for _ in 0..60 {
                    if world.stands() {
                        break;
                    }
                    world.step(TICK, ActionInput::default(), |_| {});
                }
                let h = world.here();
                let lattice = Lattice::new(world.hero.unlocked_platforms);
                let home = lattice.spot(STRETCHES[1].start).unwrap();
                // On top of a lift or at the edge of a road he takes a step first.
                // A leaf bends under him by more than the search steps up.
                let sole = h.2 + if gorge().mover_under(h.0, h.1, h.2).is_some() { 0.6 } else { 0.0 };
                let near = (-3..=3).flat_map(|i| (-3..=3).map(move |j| (h.0 + i as f32 * 0.4, h.1 + j as f32 * 0.4, sole)));
                let bed = |p: P| (p.2 - 9.0).abs() < 1.0 && (p.0 - 8.0).hypot(p.1 + 11.0) < 8.0 || (p.2 - 51.0).abs() < 1.6 && (p.0 + 53.0).hypot(p.1 + 33.0) < 9.0;
                let south = h.1 > 74.0 && h.0.abs() < 14.0 && h.2 < 4.5;
                let beyond = h.1 < -17.0 && (h.0 - 8.0).abs() < 4.0 && h.2 > 25.0;
                let ok = beyond || near.filter_map(|p| lattice.spot(p).map(|s| (p, s))).any(|(p, s)| {
                    (lattice.height(s) - h.2).abs() < 4.4 && lattice.reach((p.0, p.1, lattice.height(s)), |how| south || bed(p) && matches!(how, How::Moss | How::Wind)).contains_key(&home)
                });
                if !ok || !world.stands() && !world.is_carried() && world.cling.is_none() && world.hero.height > 0.2 {
                    bad.push(format!("{} {seed}: stuck at {h:?} stands {}", STRETCHES[k].name, world.stands()));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    });
}
