//! Headless play-throughs: a bot steers Hero through the real game loop, lane by lane and puzzle by
//! puzzle, so a slope, shrub, stone or air-wall that stops a player stops the tests first.
use super::{
    boulder::{BoulderPhase, ChuteBoulder},
    camera,
    critters::SHELL_RADIUS,
    encounters::{BeetleMode, Encounters},
    gouache::{terrain_occludes_hero, PropInstance},
    input::ActionInput,
    physics::Environment,
    save::Save,
    scene::{terrain, CURB_HALF_WIDTH, CURB_RADIUS, CURB_TOP_Y, SANCTUARY_POOL},
    sim::{Form, Hero},
    sound::Sfx,
    story::Story,
    world_spec::{
        tests::walk_route,
        valley_paths::{BOWL_CENTER, CHASE_LOOPS, LEDGES, LEDGE_LINKS, PATHS},
        world_spec, MountainLayerCheckpoint,
    },
    wpe::{ch1_layout, PropKind},
};
use raylib_sys::Vector3 as V;

const DT: f32 = 1.0 / 60.0;

struct Bot {
    hero: Hero,
    env: Environment,
    story: Story,
    heard: Vec<Sfx>,
}

impl Bot {
    /// Hero on the ground at `(x, z)`, opening already watched.
    fn at(x: f32, z: f32) -> Self {
        Self::with(x, z, |_| {})
    }

    /// Same, with every barrier already open, the water form awake and no beetle in the way.
    fn stroller(x: f32, z: f32) -> Self {
        let mut bot = Self::with(x, z, |enc| {
            enc.beetles.clear();
            enc.spores.clear();
            for g in &mut enc.east_stone_gates {
                g.smashed = true;
                g.sink = 1.0;
            }
            enc.west_boulder = ChuteBoulder::spent();
            enc.west_wedge_flipped = true;
            enc.west_bramble_broken = true;
            enc.nw_wall_broken = true;
        });
        bot.hero.unlocked_forms = 2;
        bot
    }

    fn with(x: f32, z: f32, prepare: impl Fn(&mut Encounters)) -> Self {
        let mut hero = Hero::new();
        hero.teleport_to(x, z);
        let mut story = Story::new();
        story.skip_opening(&hero);
        prepare(&mut story.encounters);
        story.encounters.refresh_unlocks();
        hero.unlocked_platforms = story.encounters.unlocked_platforms;
        let mut bot = Self {
            hero,
            env: Environment::new(),
            story,
            heard: Vec::new(),
        };
        bot.wait(0.1);
        bot
    }

    fn step_input(&mut self, mut input: ActionInput) {
        let any_move = input.move_x != 0.0 || input.move_y != 0.0 || input.jump_pressed || input.interact_pressed;
        let heard = &mut self.heard;
        if self
            .story
            .handle_ui_input(DT, input, &mut self.hero, &mut |s| heard.push(s))
        {
            input = ActionInput::default();
        }
        self.hero.extra_floor = self.story.dynamic_floor_for_hero(&self.hero);
        // The wind grid takes most of a frame and does not matter here, so it stands still.
        self.hero.step(DT, input, |s| heard.push(s));
        self.story.step(
            DT,
            &mut self.hero,
            &mut self.env,
            any_move,
            None,
            &mut |s| heard.push(s),
        );
    }

    /// One frame of the game loop in still air, pushing the stick towards `goal`.
    fn frame(&mut self, goal: Option<(f32, f32)>, jump: bool) {
        let mut input = ActionInput {
            jump_pressed: jump,
            ..Default::default()
        };
        if let Some((x, z)) = goal {
            let (dx, dz) = (x - self.hero.x, z - self.hero.z);
            let d = dx.hypot(dz).max(0.001);
            (input.move_x, input.move_y) = (dx / d, dz / d);
        }
        self.step_input(input);
    }

    fn wait(&mut self, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            self.frame(None, false);
        }
    }

    fn sole(&self) -> f32 {
        self.hero.floor() + self.hero.height
    }

    fn distance(&self, (x, z): (f32, f32)) -> f32 {
        (self.hero.x - x).hypot(self.hero.z - z)
    }

    /// Walk to within `reach` of `goal`; says where Hero got stuck when it stops getting closer.
    fn walk(&mut self, goal: (f32, f32), reach: f32) -> Result<(), String> {
        let (mut best, mut idle) = (f32::INFINITY, 0.0_f32);
        while self.distance(goal) > reach {
            let threat = self.enc().beetles.iter().any(|b| {
                matches!(b.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning)
                    && (self.hero.x - b.x).hypot(self.hero.z - b.z) < 2.7
                    && (self.sole() - terrain(b.x, b.z)).abs() < 2.2
            });
            self.frame(Some(goal), threat && self.hero.height < 0.05);
            let d = self.distance(goal);
            if d < best - 0.02 {
                (best, idle) = (d, 0.0);
            } else if !self.story.is_input_locked() {
                idle += DT;
            }
            if idle > 1.2 {
                let h = &self.hero;
                return Err(format!(
                    "stuck at ({:.1}, {:.1}) y {:.2}, {d:.1} m short of ({:.1}, {:.1})",
                    h.x,
                    h.z,
                    self.sole(),
                    goal.0,
                    goal.1
                ));
            }
        }
        Ok(())
    }

    /// Board West Creek ferry raft `idx` at `dock`, ride it across deep water, and step off onto `exit`.
    fn ride_creek_raft(&mut self, idx: usize, dock: (f32, f32), exit: (f32, f32), forward: bool) -> Result<(), String> {
        self.walk(dock, 1.4)?;
        let (want_board_u, want_exit_u) = if forward { (0.06, 0.94) } else { (0.94, 0.06) };
        let mut secs = 0.0;
        while self.distance(exit) > 1.5 {
            if secs > 16.0 {
                return Err(format!("timed out riding raft {idx} to {exit:?}"));
            }
            secs += DT;
            let r = self.enc().rafts[idx];
            let on_raft = (self.hero.x - r.x).abs() < 1.55 && (self.hero.z - r.z).abs() < 1.25;
            let boarded_ready = if forward { r.u <= want_board_u } else { r.u >= want_board_u };
            let exit_ready = if forward { r.u >= want_exit_u } else { r.u <= want_exit_u };
            let aim = if on_raft {
                if exit_ready {
                    Some(exit)
                } else if self.distance((r.x, r.z)) > 0.45 {
                    Some((r.x, r.z))
                } else {
                    None
                }
            } else if boarded_ready {
                Some((r.x, r.z))
            } else if self.distance(dock) > 0.6 {
                Some(dock)
            } else {
                None
            };
            self.frame(aim, false);
        }
        Ok(())
    }

    /// Walk the shortest open way to within `reach` of `goal`, riding the West Creek ferries when crossing deep water.
    fn travel(&mut self, goal: (f32, f32), reach: f32) -> Result<(), String> {
        let from = (self.hero.x, self.hero.z);
        let route = walk_route(from, goal, self.hero.unlocked_platforms, reach)
            .ok_or_else(|| format!("no open way from {from:?} to {goal:?}"))?;
        let mut i = 0;
        while i < route.len() {
            let p = route[i];
            if self.distance(goal) <= reach {
                break;
            }
            // Detect crossing West Creek deep channel (west-to-east or east-to-west) and board the ferry rafts!
            if self.hero.form != Form::Water && (-88.2..-46.4).contains(&p.0) && (15.5..29.5).contains(&p.1) {
                let ahead_x = route[(i + 8).min(route.len() - 1)].0;
                if self.hero.x < -86.5 && ahead_x > p.0 {
                    self.ride_creek_raft(1, (-89.0, 27.9), (-66.4, 22.2), false)?;
                    self.ride_creek_raft(0, (-66.4, 22.2), (-45.2, 16.8), false)?;
                    while i < route.len() && route[i].0 < -45.5 {
                        i += 1;
                    }
                    continue;
                } else if self.hero.x > -47.0 && ahead_x < p.0 {
                    self.ride_creek_raft(0, (-45.2, 16.8), (-66.4, 22.2), true)?;
                    if route.iter().skip(i).any(|q| q.0 < -82.0) {
                        self.ride_creek_raft(1, (-66.4, 22.2), (-89.0, 27.9), true)?;
                        while i < route.len() && route[i].0 > -88.5 {
                            i += 1;
                        }
                    } else {
                        while i < route.len() && route[i].0 > -65.5 {
                            i += 1;
                        }
                    }
                    continue;
                }
            }
            if self.walk(p, 0.4).is_err() {
                for tick in 0..60 {
                    self.frame(Some(p), matches!(tick, 0 | 16));
                }
                self.walk(p, 0.6)?;
            }
            i += 1;
        }
        self.walk(goal, reach)
    }

    /// Press A (interact), standing still.
    fn press(&mut self) {
        self.step_input(ActionInput {
            interact_pressed: true,
            ..Default::default()
        });
    }

    /// The game quit now and started again.
    fn reloaded(&self) -> Self {
        let mut save = Save::default();
        self.story.write_to_save(&self.hero, &mut save);
        let mut disk = Save::default();
        disk.deserialize_for_test(&save.serialize_for_test());
        let mut bot = Self {
            hero: Hero::new(),
            env: Environment::new(),
            story: Story::new(),
            heard: Vec::new(),
        };
        bot.story.restore_from_save(&disk, Some(&mut bot.hero));
        bot.wait(0.1);
        bot
    }

    fn enc(&self) -> &Encounters {
        &self.story.encounters
    }

    /// Climb one mountain layer; its mushrooms throw Hero up the cliffs. Returns the seconds it took.
    fn climb(&mut self, layer: &MountainLayerCheckpoint) -> Result<f32, String> {
        let goal = (layer.end[0], layer.end[2]);
        let way = walk_route(
            (layer.start[0], layer.start[2]),
            goal,
            self.hero.unlocked_platforms,
            0.8,
        )
        .ok_or_else(|| format!("L{}: no open way", layer.layer))?;
        let level = |p: (f32, f32)| terrain(p.0, p.1);
        let (mut at, mut secs, mut stuck, mut best) = (0, 0.0_f32, 0.0_f32, f32::INFINITY);
        // In the air after a mushroom's throw.
        let mut thrown = false;
        while self.distance(goal) > 1.2 || (self.sole() - layer.end[1]).abs() > 1.5 {
            if secs > 60.0 {
                let h = &self.hero;
                return Err(format!(
                    "L{}: still at ({:.1}, {:.1}) y {:.1}",
                    layer.layer,
                    h.x,
                    h.z,
                    self.sole()
                ));
            }
            secs += DT;
            let airborne = self.hero.height > 0.05;
            thrown = self.hero.vy > 9.0 || (thrown && airborne);
            while at + 1 < way.len() && self.distance(way[at]) < 0.7 && level(way[at]) < self.sole() + 0.6 {
                (at, best) = (at + 1, f32::INFINITY);
            }
            let ahead = way[(at + 3).min(way.len() - 1)];
            // Too high to jump: go for the nearest mushroom at this level.
            let cliff = level(ahead) - self.sole() > 1.6;
            let mushroom = world_spec()
                .mushrooms
                .iter()
                .filter(|m| (m.y - self.sole()).abs() < 2.5 && self.distance((m.x, m.z)) < 8.0)
                .min_by(|a, b| self.distance((a.x, a.z)).total_cmp(&self.distance((b.x, b.z))));
            if let (Some(m), true, false) = (mushroom, cliff, thrown) {
                self.frame(Some((m.x, m.z)), !airborne && self.distance((m.x, m.z)) < 1.6);
                continue;
            }
            let d = self.distance(way[at]);
            if d < best - 0.02 {
                (best, stuck) = (d, 0.0);
            } else {
                stuck += DT;
            }
            // Against a bank: jump, and again at the top of the jump.
            let hop = stuck > 0.3 && (!airborne || (self.hero.vy < 1.0 && stuck > 0.55));
            if hop && airborne {
                stuck = 0.0;
            }
            self.frame(Some(if thrown { ahead } else { way[at] }), hop);
        }
        Ok(secs)
    }

    /// Follow a lane down its middle. A lantern or a sprite may stand right at its end.
    fn follow(&mut self, nodes: &[(f32, f32)]) -> Result<(), String> {
        let end = nodes[nodes.len() - 1];
        for pair in nodes.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let steps = ((b.0 - a.0).hypot(b.1 - a.1) / 1.5).ceil().max(1.0) as usize;
            for k in 1..=steps {
                let f = k as f32 / steps as f32;
                let goal = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
                self.walk(goal, if goal == end { 1.0 } else { 0.7 })?;
            }
        }
        Ok(())
    }
}

/// Run `job` for every item on four threads and collect the complaints.
fn sweep<T: Sync>(items: &[T], job: impl Fn(&T) -> Result<(), String> + Sync) -> Vec<String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                if let Err(why) = job(item) {
                    failed.lock().unwrap().push(why);
                }
            });
        }
    });
    failed.into_inner().unwrap()
}

#[test]
fn hero_walks_every_valley_lane_both_ways() {
    let mut lanes: Vec<Vec<(f32, f32)>> = Vec::new();
    for path in PATHS.iter().chain(LEDGE_LINKS) {
        let there: Vec<_> = path.nodes.iter().map(|n| (n.0, n.1)).collect();
        lanes.push(there.iter().rev().copied().collect());
        lanes.push(there);
    }
    // Ledges only lead down.
    lanes.extend(LEDGES.iter().map(|l| vec![(l.lip.0, l.lip.1), (l.foot.0, l.foot.1)]));
    let failed = sweep(&lanes, |lane| {
        let mut bot = Bot::stroller(lane[0].0, lane[0].1);
        if lane.iter().any(|n| n.1 < -31.0 && n.0.abs() < 16.0) {
            bot.hero.switch_form(Form::Water, true); // beyond the water curtain
        }
        bot.follow(lane)
            .map_err(|e| format!("lane {:?} -> {:?}: {e}", lane[0], lane[lane.len() - 1]))
    });
    assert!(
        failed.is_empty(),
        "{} of {} walks failed:\n{}",
        failed.len(),
        lanes.len(),
        failed.join("\n")
    );
}

#[test]
fn hero_cannot_walk_or_jump_back_up_a_ledge() {
    let failed = sweep(LEDGES, |ledge| {
        let (lip, foot) = ((ledge.lip.0, ledge.lip.1), (ledge.foot.0, ledge.foot.1));
        let mut bot = Bot::stroller(foot.0, foot.1);
        for tick in 0..480 {
            bot.frame(Some(lip), matches!(tick % 60, 5 | 22));
        }
        let top = terrain(lip.0, lip.1);
        if bot.distance(lip) < 0.8 || bot.sole() > top - 0.4 {
            return Err(format!("climbed the ledge at {lip:?}"));
        }
        Ok(())
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn props_seldom_hide_hero_on_a_lane() {
    let props: Vec<_> = ch1_layout().placements.iter().map(|p| (p.kind, PropInstance::from(p))).collect();
    let (mut steps, mut hidden) = (0, Vec::new());
    for t in world_spec().trails.iter().filter(|t| t.walkable && t.length_2d() > 0.1) {
        let n = t.length_2d().ceil() as usize;
        for k in 0..n {
            let f = k as f32 / n as f32;
            let (x, z) = (t.ax + (t.bx - t.ax) * f, t.az + (t.bz - t.az) * f);
            // Where a bridge or a pillar carries him he walks on that.
            let feet = world_spec().support_below(x, z, terrain(x, z) + 0.7, 0).0;
            let (cam, _) = camera([x, feet + 0.34, z], 0.0, 1.6);
            let hero = V::new(x, feet + 0.36, z);
            let to_hero = hero - cam.position;
            if terrain_occludes_hero(hero, cam.position) {
                continue; // The view of him is cut free there anyway.
            }
            steps += 1;
            let hides = props.iter().find(|(_, p)| p.hides_hero(feet, cam.position, to_hero));
            hidden.extend(hides.map(|&(kind, _)| (kind, x, z)));
        }
    }
    let under_trees: Vec<_> = hidden
        .iter()
        .filter(|h| matches!(h.0, PropKind::CanopyTree | PropKind::CliffTree))
        .collect();
    assert!(under_trees.is_empty(), "Tree crowns hang over a lane: {under_trees:?}");
    assert!(
        hidden.len() * 40 < steps,
        "{} of {steps} lane metres are hidden: {hidden:?}",
        hidden.len()
    );
}

#[test]
fn the_lever_sends_the_boulder_through_the_bramble_and_frees_the_sprite() {
    let ws = world_spec();
    let held = ChuteBoulder::held();
    let mut bot = Bot::at(-166.4, -45.4);

    // Leaning on the stone does nothing, and the bramble keeps its lane shut.
    for _ in 0..180 {
        bot.frame(Some((held.x, held.z)), false);
    }
    assert_eq!(bot.enc().west_boulder.phase, BoulderPhase::Held);
    let sprite = (ws.sprites[2].x, ws.sprites[2].z);
    assert!(walk_route((bot.hero.x, bot.hero.z), sprite, bot.hero.unlocked_platforms, 1.0).is_none());

    // Past the stone on its uphill side to the lever.
    bot.walk((held.x - 2.6, held.z - 0.4), 0.5).unwrap();
    bot.walk(ws.west_wedge_pos, 2.3).unwrap();
    bot.press();
    assert!(bot.enc().west_wedge_flipped);
    // Quitting before it lets go sets the lever again.
    let again = bot.reloaded();
    assert!(!again.enc().west_wedge_flipped && again.enc().west_boulder.phase == BoulderPhase::Held);

    bot.wait(1.5);
    assert_eq!(bot.enc().west_boulder.phase, BoulderPhase::Rolling);
    // Quitting while it runs finds it arrived, with the lane open.
    let mut later = bot.reloaded();
    assert_eq!(later.enc().west_boulder.phase, BoulderPhase::Spent);
    assert!(later.enc().west_bramble_broken);
    later.travel(sprite, 1.4).unwrap();
    assert!(later.enc().sprites[2].rescued);

    let mut secs = 0.0;
    let mut watched = false;
    while !bot.enc().west_bramble_broken {
        bot.frame(None, false);
        secs += DT;
        watched = bot.story.is_input_locked();
        assert!(secs < 12.0, "the bramble still stands");
    }
    assert!(watched, "the camera shows the bramble as it breaks");
    bot.wait(4.0);
    assert!(!bot.story.is_input_locked());
    bot.travel(sprite, 1.4).unwrap();
    assert!(bot.enc().sprites[2].rescued);
}

#[test]
fn the_wisp_is_caught_three_times_by_running_after_it() {
    for diving in [false, true] {
        let mut bot = Bot::at(CHASE_LOOPS[0][4].0, CHASE_LOOPS[0][4].1);
        let (mut secs, mut stage) = (0.0, 0);
        while bot.enc().nw_chase_stage < 3 {
            let wisp = bot.enc().nw_wisp;
            let bends = CHASE_LOOPS[wisp.stage as usize];
            if wisp.stage != stage {
                // It has slipped away to the next loop.
                stage = wisp.stage;
                bot.travel(bends[4], 0.7).unwrap();
                continue;
            }
            let goal = if bot.distance((wisp.x, wisp.z)) < 3.0 {
                (wisp.x, wisp.z)
            } else {
                round_the_loop(bends, (bot.hero.x, bot.hero.z), (wisp.x, wisp.z))
            };
            let dive = diving && bot.distance((wisp.x, wisp.z)) < 3.2 && bot.hero.height < 0.01;
            bot.frame(Some(goal), dive);
            secs += DT;
            let h = &bot.hero;
            assert!(
                secs < 120.0,
                "diving {diving}: tag {} still open, Hero at ({:.1}, {:.1}), wisp at ({:.1}, {:.1})",
                wisp.stage,
                h.x,
                h.z,
                wisp.x,
                wisp.z
            );
        }
        assert!(
            secs > 8.0,
            "diving {diving}: caught within {secs:.1} s, no chase at all"
        );
        assert!(bot.heard.contains(&Sfx::NpcCheer));
        let perch = (bot.enc().sprites[6].x, bot.enc().sprites[6].z);
        bot.travel(perch, 1.4).unwrap();
        assert!(bot.enc().sprites[6].rescued);
    }
}

/// Where to run next to come closer to `quarry`, keeping to the lane loop `bends`.
fn round_the_loop(bends: &[(f32, f32)], hero: (f32, f32), quarry: (f32, f32)) -> (f32, f32) {
    let n = bends.len();
    let mut ring = Vec::new();
    for i in 0..n {
        let (a, b) = (bends[i], bends[(i + 1) % n]);
        let steps = ((b.0 - a.0).hypot(b.1 - a.1) / 0.5).ceil() as usize;
        ring.extend((0..steps).map(|k| {
            let f = k as f32 / steps as f32;
            (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
        }));
    }
    let nearest = |p: (f32, f32)| {
        (0..ring.len())
            .min_by(|&i, &j| {
                let d = |i: usize| (ring[i].0 - p.0).hypot(ring[i].1 - p.1);
                d(i).total_cmp(&d(j))
            })
            .unwrap()
    };
    let (from, to, len) = (nearest(hero), nearest(quarry), ring.len());
    let ahead = (to + len - from) % len;
    let lead = 3.min(ahead.min(len - ahead));
    ring[if ahead <= len / 2 {
        (from + lead) % len
    } else {
        (from + len - lead) % len
    }]
}

#[test]
fn the_five_pads_answer_the_tune_and_raise_the_sprite() {
    let ws = world_spec();
    let centre = ws.nw_music_center;
    let mut bot = Bot::at(centre.0, centre.1 + 7.5);
    let tones = |heard: &[Sfx]| {
        heard
            .iter()
            .filter_map(|s| if let Sfx::PadTone(n) = s { Some(*n) } else { None })
            .collect::<Vec<_>>()
    };
    let tread = |bot: &mut Bot, pads: &[u8]| {
        for &p in pads {
            bot.walk(ws.nw_music_pads[p as usize], 0.6).unwrap();
            bot.walk(centre, 2.2).unwrap(); // back between the pads, short of the centre stone
        }
    };

    // The centre stone plays the first tune.
    bot.walk((centre.0, centre.1 + 2.2), 0.4).unwrap();
    bot.heard.clear();
    bot.walk(centre, 0.8).unwrap();
    bot.wait(2.6);
    assert_eq!(tones(&bot.heard), [0, 2, 4]);

    tread(&mut bot, &[0, 2, 4]);
    assert_eq!(bot.enc().nw_music_round, 1);
    // The next tune follows on its own.
    bot.heard.clear();
    bot.wait(4.5);
    assert_eq!(tones(&bot.heard), [1, 3, 2, 4]);
    // A wrong pad plays it once more and starts the count afresh.
    tread(&mut bot, &[1]);
    bot.heard.clear();
    tread(&mut bot, &[0]);
    bot.wait(4.5);
    assert_eq!(tones(&bot.heard), [0, 1, 3, 2, 4]);
    assert!(!bot.enc().nw_music_completed);

    let buried = bot.enc().sprites[8].y;
    tread(&mut bot, &[1, 3, 2, 4]);
    assert!(bot.enc().nw_music_completed);
    bot.wait(2.5);
    assert!(bot.enc().nw_music_sink > 0.99, "the centre stone has sunk away");
    assert!(
        bot.enc().sprites[8].y > buried + 0.6,
        "sprite #9 has risen from under it"
    );
    bot.walk(centre, 1.2).unwrap();
    assert!(bot.enc().sprites[8].rescued);
}

/// Walk round a bud and push it along the lanes towards `goal` until `done`, as a player would.
/// Returns the seconds it took.
fn push_bud(
    bot: &mut Bot,
    i: usize,
    goal: (f32, f32),
    limit: f32,
    done: impl Fn(&Encounters) -> bool,
) -> Result<f32, String> {
    let (mut secs, mut waited) = (0.0, 0.0);
    let mut lead = None;
    while !done(bot.enc()) {
        let bud = bot.enc().burr_buds[i];
        if secs > limit {
            return Err(format!(
                "bud {i} is still at ({:.1}, {:.1}) after {secs:.0} s",
                bud.x, bud.z
            ));
        }
        secs += DT;
        if bud.in_flight {
            (lead, waited) = (None, 0.0);
            bot.frame(None, false); // wait until it has come down
            continue;
        }
        waited += DT;
        // Round a bend push it to the next stretch of lane, not straight into the bank.
        let (gx, gz) = *lead.get_or_insert_with(|| {
            let way = walk_route((bud.x, bud.z), goal, bot.hero.unlocked_platforms, 1.6).unwrap_or_default();
            if way.len() <= 12 {
                goal
            } else {
                way[9]
            }
        });
        let (dx, dz) = (gx - bud.x, gz - bud.z);
        let d = dx.hypot(dz).max(0.01);
        let (dx, dz) = (dx / d, dz / d);
        let (hx, hz) = (bot.hero.x - bud.x, bot.hero.z - bud.z);
        let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
        let aim = if waited > 6.0 || (along < -0.6 && side.abs() < 0.35) {
            (bud.x, bud.z) // from behind; where there is no room behind it, just bump it
        } else if along < 0.4 {
            (bud.x - dx * 1.7, bud.z - dz * 1.7)
        } else {
            // Go round it, on the side with more room.
            let beside = |s: f32| (bud.x - dz * s - dx * 0.4, bud.z + dx * s - dz * 0.4);
            let tight = |p: (f32, f32)| world_spec().playable_corridor_clearance(p.0, p.1, 0);
            let (left, right) = (beside(1.7), beside(-1.7));
            if tight(left) < tight(right) {
                left
            } else {
                right
            }
        };
        bot.frame(Some(aim), false);
    }
    Ok(secs)
}

/// From the meadow Hero gets onto the curb of the sanctuary pool by just walking, all round it and without a jerk. In
/// the water it holds him back, and one jump takes him out.
#[test]
fn the_curb_of_the_pool_lets_hero_in_from_every_side_and_out_with_a_jump() {
    let sides: Vec<f32> = (0..72).map(|k| (k as f32 + 0.5) * std::f32::consts::TAU / 72.0).collect();
    let failed = sweep(&sides, |&a| {
        let at = |r: f32| (SANCTUARY_POOL.0 + a.cos() * r, SANCTUARY_POOL.1 + a.sin() * r);
        let off = |bot: &Bot| (bot.hero.x - SANCTUARY_POOL.0).hypot(bot.hero.z - SANCTUARY_POOL.1);
        let tell = |what: &str, bot: &Bot| Err(format!("{:.0} degrees: {what} at r {:.2}, y {:.2}", a.to_degrees(), off(bot), bot.sole()));
        let mut bot = Bot::at(at(6.3).0, at(6.3).1);
        let (mut sole, mut topped) = (bot.sole(), false);
        for _ in 0..240 {
            bot.frame(Some(at(2.4)), false);
            // He may drop into the water, but nothing lifts him all at once.
            if bot.sole() - sole > 0.07 {
                return tell(&format!("lifted by {:.2} m", bot.sole() - sole), &bot);
            }
            sole = bot.sole();
            topped |= (off(&bot) - CURB_RADIUS).abs() < 0.1 && (sole - CURB_TOP_Y).abs() < 0.03;
        }
        if !topped || off(&bot) > 2.6 {
            return tell("does not get in", &bot);
        }
        for _ in 0..120 {
            bot.frame(Some(at(6.3)), false);
        }
        if off(&bot) > CURB_RADIUS - CURB_HALF_WIDTH {
            return tell("walks through the curb", &bot);
        }
        for tick in 0..120 {
            bot.frame(Some(at(6.3)), tick == 0);
        }
        if off(&bot) < 6.0 {
            return tell("does not get out", &bot);
        }
        Ok(())
    });
    assert!(failed.is_empty(), "{} of {} failed:\n{}", failed.len(), sides.len(), failed.join("\n"));
}

/// Hero wades up to the Water Spirit Mother until he touches the hem of her skirt. He can hop onto it, leans against
/// her there without trembling, and gets down again.
#[test]
fn hero_can_sit_on_the_skirt_of_the_mother() {
    let sides: Vec<f32> = (0..24).map(|k| (k as f32 + 0.5) * std::f32::consts::TAU / 24.0).collect();
    let failed = sweep(&sides, |&a| {
        let at = |r: f32| (SANCTUARY_POOL.0 + a.cos() * r, SANCTUARY_POOL.1 + a.sin() * r);
        let off = |bot: &Bot| (bot.hero.x - SANCTUARY_POOL.0).hypot(bot.hero.z - SANCTUARY_POOL.1);
        let tell = |what: &str, bot: &Bot| Err(format!("{:.0} degrees: {what} at r {:.3}, y {:.3}", a.to_degrees(), off(bot), bot.sole()));
        let mut bot = Bot::at(at(2.6).0, at(2.6).1);
        let wades = bot.sole();
        for _ in 0..60 {
            bot.frame(Some(at(0.0)), false);
        }
        if !(1.74..1.84).contains(&off(&bot)) || bot.sole() > wades + 0.05 {
            return tell("does not stop at the hem", &bot);
        }
        for tick in 0..90 {
            bot.frame(Some(at(0.0)), tick == 0);
        }
        if !(1.35..1.50).contains(&off(&bot)) || !(0.78..0.86).contains(&bot.sole()) {
            return tell("does not get onto the skirt", &bot);
        }
        for _ in 0..60 {
            let (x, z, sole) = (bot.hero.x, bot.hero.z, bot.sole());
            bot.frame(Some(at(0.0)), false);
            if (bot.hero.x - x).hypot(bot.hero.z - z) > 0.004 || (bot.sole() - sole).abs() > 0.002 {
                return tell("trembles", &bot);
            }
        }
        for _ in 0..90 {
            bot.frame(Some(at(3.0)), false);
        }
        if off(&bot) < 2.6 || (bot.sole() - wades).abs() > 0.05 {
            return tell("does not get down", &bot);
        }
        Ok(())
    });
    assert!(failed.is_empty(), "{} of {} failed:\n{}", failed.len(), sides.len(), failed.join("\n"));
}

#[test]
fn both_burr_buds_can_be_pushed_to_their_water() {
    let ws = world_spec();
    // The hub bud goes into the pool.
    let bud = &ws.burr_buds[0];
    let mut bot = Bot::at(bud.x + 2.4, bud.z + 1.6);
    push_bud(&mut bot, 0, SANCTUARY_POOL, 60.0, |e| e.bud_bloomed[0]).unwrap();

    // The north-west bud needs the sluice opened first, then a lift from the red mushroom.
    let bud = &ws.burr_buds[1];
    let shroom = ws
        .mushrooms
        .iter()
        .find(|m| m.layer == 0 && (m.x - bud.x).hypot(m.z - bud.z) < 16.0)
        .unwrap();
    let mut sluice = Bot::at(-112.4, -208.4);
    sluice.travel(ws.nw_sluice_pos, 2.4).unwrap();
    sluice.press();
    sluice.wait(3.0);
    assert!(sluice.enc().nw_basin_filled);
    // However the first push goes, the bud never ends up out of reach.
    let starts: Vec<(f32, f32)> = (0..12)
        .map(|k| (k as f32 * std::f32::consts::TAU / 12.0).sin_cos())
        .collect();
    let tries: Vec<_> = starts.iter().map(|d| (bud.x + d.0 * 1.6, bud.z + d.1 * 1.6)).collect();
    let failed = sweep(&tries, |&(x, z)| {
        let mut bot = sluice.reloaded();
        bot.hero.teleport_to(x, z);
        for _ in 0..30 {
            bot.frame(Some((bud.x, bud.z)), false);
        }
        push_bud(&mut bot, 1, (shroom.x, shroom.z), 180.0, |e| e.bud_bloomed[1])
            .map(|_| ())
            .map_err(|e| format!("from ({x:.1}, {z:.1}): {e}"))
    });
    assert!(
        failed.is_empty(),
        "{} of {} failed:\n{}",
        failed.len(),
        tries.len(),
        failed.join("\n")
    );
}

/// A table to try shells on: nothing but the shell moves, and every kick starts afresh.
struct ShellTable(Bot);

impl ShellTable {
    fn new(arena: u8) -> Self {
        let mut bot = Bot::at(0.0, 5.2); // far away, out of the shell's path
        bot.story.encounters.beetles.retain(|b| b.arena_id == arena);
        bot.story.encounters.beetles.truncate(1);
        Self(bot)
    }

    /// Kick a shell lying at `from` in the direction `a`: (cage broken, wall broken).
    fn kick(&mut self, from: (f32, f32), a: f32) -> (bool, bool) {
        let enc = &mut self.0.story.encounters;
        let shell = &mut enc.beetles[0];
        (shell.x, shell.z) = from;
        (shell.vx, shell.vz) = (a.cos() * 13.5, a.sin() * 13.5);
        shell.mode = BeetleMode::ShellSliding;
        enc.nw_chimes_rung = [false; 2];
        (enc.nw_chime_window, enc.nw_cage_broken, enc.nw_wall_broken) = (0.0, false, false);
        while enc.beetles[0].mode == BeetleMode::ShellSliding && !enc.nw_cage_broken && !enc.nw_wall_broken {
            enc.step(DT, &mut self.0.hero, [0.0; 2], &mut |_| {});
        }
        (enc.nw_cage_broken, enc.nw_wall_broken)
    }
}

const KICKS: usize = 72;

fn kick_angles() -> impl Iterator<Item = f32> {
    (0..KICKS).map(|k| k as f32 * std::f32::consts::TAU / KICKS as f32)
}

#[test]
fn one_kick_off_the_bowl_wall_can_ring_both_chimes() {
    let ws = world_spec();
    let mut starts: Vec<(f32, f32)> = ws
        .beetles
        .iter()
        .filter(|b| b.arena_id == 1)
        .map(|b| (b.home_x, b.home_z))
        .collect();
    // A missed shell may come to rest anywhere in the bowl.
    starts.extend((0..14).map(|k| {
        let (s, c) = (k as f32 * 2.4).sin_cos();
        let r = 9.0 * ((k as f32 + 0.5) / 14.0).sqrt();
        (BOWL_CENTER.0 + c * r, BOWL_CENTER.1 + s * r)
    }));
    starts.retain(|p| (p.0 - ws.nw_cage_pos.0).hypot(p.1 - ws.nw_cage_pos.1) > 2.2);
    let shares = std::sync::Mutex::new(Vec::new());
    let failed = sweep(&starts, |&from| {
        let mut table = ShellTable::new(1);
        let won = kick_angles().filter(|&a| table.kick(from, a).0).count();
        shares.lock().unwrap().push(won);
        if won >= 2 {
            Ok(())
        } else {
            Err(format!("only {won} of {KICKS} kicks from {from:?} ring both"))
        }
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    let shares = shares.into_inner().unwrap();
    let mean = shares.iter().sum::<usize>() as f32 / (shares.len() * KICKS) as f32;
    assert!(
        (0.08..0.35).contains(&mean),
        "{:.0}% of blind kicks free the sprite",
        mean * 100.0
    );
}

/// Jump on a beetle, then walk round the shell and kick it the way `aim` says until `done`.
fn play_shell(
    bot: &mut Bot,
    idx: usize,
    limit: f32,
    mut aim: impl FnMut((f32, f32)) -> f32,
    done: impl Fn(&Encounters) -> bool,
) -> Result<(f32, u32), String> {
    let (mut secs, mut kicks) = (0.0, 0);
    let mut plan: Option<f32> = None;
    // Once he stands behind the shell he runs at it.
    let mut runs = false;
    while !done(bot.enc()) {
        let b = bot.enc().beetles[idx];
        if secs > limit {
            return Err(format!(
                "not done after {kicks} kicks, the shell is at ({:.1}, {:.1}), {:?}, Hero at ({:.2}, {:.2}) {:.2}",
                b.x, b.z, b.mode, bot.hero.x, bot.hero.z, bot.sole()
            ));
        }
        secs += DT;
        match b.mode {
            BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning => {
                let near = bot.distance((b.x, b.z));
                bot.frame(Some((b.x, b.z)), near < 2.6 && bot.hero.height < 0.01);
            }
            BeetleMode::Carrying => {
                bot.frame(None, false);
            }
            BeetleMode::ShellIdle => {
                let (dz, dx) = plan.get_or_insert_with(|| aim((b.x, b.z))).sin_cos();
                let (hx, hz) = (bot.hero.x - b.x, bot.hero.z - b.z);
                let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
                runs = side.abs() < if runs { 0.25 } else { 0.06 } && along < if runs { 0.0 } else { -1.2 };
                let goal = if runs {
                    (b.x, b.z)
                } else if along < 0.4 {
                    (b.x - dx * 2.1, b.z - dz * 2.1)
                } else {
                    let s = if side >= 0.0 { 2.1 } else { -2.1 };
                    (b.x - dz * s, b.z + dx * s)
                };
                bot.frame(Some(goal), false);
            }
            BeetleMode::ShellSliding => {
                kicks += plan.take().is_some() as u32;
                runs = false;
                bot.frame(None, false);
            }
        }
    }
    Ok((secs, kicks))
}

#[test]
fn hero_frees_the_caged_sprite_with_aimed_shells() {
    let ws = world_spec();
    let mut bot = Bot::at(BOWL_CENTER.0 + 6.0, BOWL_CENTER.1 + 6.5);
    let idx = bot.enc().beetles.iter().position(|b| b.arena_id == 1).unwrap();
    // The cage cannot be walked through while it stands.
    let mut table = ShellTable::new(1);
    let aim = |from| {
        // The middle of the widest run of angles that work from here.
        let won: Vec<bool> = kick_angles().map(|a| table.kick(from, a).0).collect();
        let width = |k: usize| {
            (0..KICKS / 2)
                .take_while(|d| won[(k + d) % KICKS] && won[(k + KICKS - d) % KICKS])
                .count()
        };
        let best = (0..KICKS).max_by_key(|&k| width(k)).unwrap();
        kick_angles().nth(best).unwrap()
    };
    play_shell(&mut bot, idx, 150.0, aim, |e| e.nw_cage_broken).unwrap();
    bot.wait(2.0);
    bot.travel(ws.nw_cage_pos, 1.4).unwrap();
    assert!(bot.enc().sprites[5].rescued);
}

/// The empty bowl with `n` beetles in it, and a line through it that keeps clear of the stones: `(bot, middle, way)`.
fn bowling_green(n: usize) -> (Bot, (f32, f32), (f32, f32)) {
    let ws = world_spec();
    let mut bot = Bot::at(0.0, 5.2);
    let enc = &mut bot.story.encounters;
    enc.beetles.truncate(n);
    (enc.nw_cage_broken, enc.nw_wall_broken, enc.nw_chimes_rung) = (true, true, [true; 2]);
    let posts = [ws.nw_chime_pos[0], ws.nw_chime_pos[1]];
    let room = |a: f32| {
        let away = |p: (f32, f32)| ((p.0 - BOWL_CENTER.0) * a.sin() - (p.1 - BOWL_CENTER.1) * a.cos()).abs();
        away(posts[0]).min(away(posts[1]))
    };
    let a = kick_angles().max_by(|a, b| room(*a).total_cmp(&room(*b))).unwrap();
    assert!(room(a) > 1.5);
    for b in &mut enc.beetles {
        (b.arena_id, b.kind, b.cooldown) = (1, crate::world_spec::BeetleKind::Mossy, 0.0);
        (b.home_x, b.home_z) = BOWL_CENTER;
        (b.patrol_dx, b.patrol_dz) = (0.2 * a.cos(), 0.2 * a.sin());
    }
    (bot, BOWL_CENTER, (a.cos(), a.sin()))
}

const RATES: [f32; 4] = [20.0, 30.0, 60.0, 144.0];

/// A kicked shell sends the beetle it meets on, and springs back itself. They never lie in one another.
#[test]
fn a_shell_springs_back_from_the_beetle_it_hits() {
    for fps in RATES {
        let others = [BeetleMode::ShellIdle, BeetleMode::Patrol, BeetleMode::Chase, BeetleMode::Returning];
        // Whichever of the two comes first in the list
        for (other, s, o) in others.into_iter().flat_map(|m| [(m, 0, 1), (m, 1, 0)]) {
            let (mut bot, (x, z), (dx, dz)) = bowling_green(2);
            let enc = &mut bot.story.encounters;
            (enc.beetles[s].x, enc.beetles[s].z, enc.beetles[s].mode) = (x - 4.0 * dx, z - 4.0 * dz, BeetleMode::ShellSliding);
            (enc.beetles[s].vx, enc.beetles[s].vz) = (13.5 * dx, 13.5 * dz);
            (enc.beetles[o].x, enc.beetles[o].z, enc.beetles[o].mode) = (x, z, other);
            let along = |b: &crate::encounters::BeetleState| b.vx * dx + b.vz * dz;
            let mut ticks = 0;
            while enc.beetles[o].mode != BeetleMode::ShellSliding {
                enc.step(1.0 / fps, &mut bot.hero, [0.0; 2], &mut |_| {});
                ticks += 1;
                assert!(ticks as f32 / fps < 0.6, "at {fps} it slides right through a beetle in {other:?}");
            }
            let (a, b) = (&enc.beetles[s], &enc.beetles[o]);
            let (nx, nz) = (b.x - a.x, b.z - a.z);
            let d = nx.hypot(nz);
            // Back from where the other was, and the other away from it. One on its beat may be hit off its middle.
            assert!((a.vx * nx + a.vz * nz) / d < -3.0 && (b.vx * nx + b.vz * nz) / d > 9.0, "({} {}) and ({} {}) at {fps}", a.vx, a.vz, b.vx, b.vz);
            assert!(along(b) > 6.0);
            assert!(d > 2.0 * SHELL_RADIUS - 0.02, "one lies in the other at {fps}");
        }
    }
}

/// Two shells on the way to each other both turn round, and nothing is won by it: no motes, no speed.
#[test]
fn two_shells_part_after_they_meet() {
    for fps in RATES {
        for aside in [0.0, 0.5] {
            let (mut bot, (x, z), (dx, dz)) = bowling_green(2);
            let enc = &mut bot.story.encounters;
            for (k, s) in [-1.0, 1.0].into_iter().enumerate() {
                let b = &mut enc.beetles[k];
                (b.x, b.z, b.mode) = (x + 3.0 * s * dx - 0.5 * aside * s * dz, z + 3.0 * s * dz + 0.5 * aside * s * dx, BeetleMode::ShellSliding);
                (b.vx, b.vz) = (-13.0 * s * dx, -13.0 * s * dz);
            }
            let (mut near, mut paid) = (f32::MAX, 0);
            for _ in 0..(0.45 * fps) as usize {
                paid += enc.step(1.0 / fps, &mut bot.hero, [0.0; 2], &mut |_| {}).bonus_motes.len();
                near = near.min((enc.beetles[0].x - enc.beetles[1].x).hypot(enc.beetles[0].z - enc.beetles[1].z));
            }
            let along = |b: &crate::encounters::BeetleState| b.vx * dx + b.vz * dz;
            let (a, b) = (&enc.beetles[0], &enc.beetles[1]);
            assert!(near > 2.0 * SHELL_RADIUS - 0.02, "{near} m apart at {fps}");
            assert!(along(a) < 0.0 && along(b) > 0.0, "{} and {} at {fps}", along(a), along(b));
            assert!(a.vx.hypot(a.vz) < 13.0 && b.vx.hypot(b.vz) < 13.0 && paid == 0);
        }
    }
}

/// A shell springs back from Hero, who is nudged and no more. Over his jump it slides away.
#[test]
fn a_shell_springs_back_from_hero_unless_he_jumps_it() {
    for fps in RATES {
        for jumps in [false, true] {
            let (mut bot, (x, z), (dx, dz)) = bowling_green(1);
            bot.hero.teleport_to(x, z);
            let b = &mut bot.story.encounters.beetles[0];
            (b.x, b.z, b.mode) = (x - 4.0 * dx, z - 4.0 * dz, BeetleMode::ShellSliding);
            (b.vx, b.vz) = (13.5 * dx, 13.5 * dz);
            let mut near = f32::MAX;
            for _ in 0..(0.5 * fps) as usize {
                if jumps {
                    (bot.hero.height, bot.hero.vy) = (1.4, 0.0);
                }
                bot.hero.step(1.0 / fps, ActionInput::default(), |_| {});
                bot.story.encounters.step(1.0 / fps, &mut bot.hero, [0.0; 2], &mut |_| {});
                let b = &bot.enc().beetles[0];
                near = near.min((b.x - bot.hero.x).hypot(b.z - bot.hero.z));
            }
            let b = &bot.enc().beetles[0];
            let along = b.vx * dx + b.vz * dz;
            if jumps {
                assert!(along > 9.0, "it slides on under him at {fps}: {along}");
            } else {
                assert!(along < -4.0, "it springs back at {fps}: {along}");
                assert!(near > SHELL_RADIUS + bot.hero.radius() - 0.05, "{near} m from his middle at {fps}");
                assert!((0.02..1.2).contains(&bot.distance((x, z))), "he is nudged {} m at {fps}", bot.distance((x, z)));
                assert!(bot.enc().grabbed_by.is_none());
            }
        }
    }
}

/// Ten seconds of shells all over the bowl, with Hero in the middle of it: whoever has met is apart again at once.
#[test]
fn nothing_that_moves_stays_inside_another() {
    for fps in RATES {
        let (mut bot, (x, z), _) = bowling_green(5);
        bot.hero.teleport_to(x, z);
        let mut inside = 0;
        for tick in 0..(10.0 * fps) as usize {
            // All of them set off again every two seconds.
            if tick % (2.0 * fps) as usize == 0 {
                for (k, b) in bot.story.encounters.beetles.iter_mut().enumerate() {
                    let a = k as f32 * 1.257 + tick as f32;
                    if tick == 0 {
                        (b.x, b.z) = (x + 3.5 * a.cos(), z + 3.5 * a.sin());
                    }
                    (b.mode, b.vx, b.vz) = (BeetleMode::ShellSliding, 13.0 * (a * 2.3).cos(), 13.0 * (a * 2.3).sin());
                }
            }
            bot.story.encounters.grab_grace = 1.0;
            bot.hero.step(1.0 / fps, ActionInput::default(), |_| {});
            bot.story.encounters.step(1.0 / fps, &mut bot.hero, [0.0; 2], &mut |_| {});
            let all: Vec<_> = bot.enc().beetles.iter().map(|b| b.mover()).collect();
            let deep = (0..all.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| all[i].overlap(&all[j])).fold(0.0, f32::max);
            // Three at once, or two against a stone, take a moment longer.
            inside = if deep > 0.06 { inside + 1 } else { 0 };
            assert!((inside as f32) < 2.0 + 0.10 * fps, "{deep} m deep for {inside} frames at {fps}");
        }
    }
}

/// Beetles on their feet bump into each other and part; neither walks through the other.
#[test]
fn walking_beetles_bump_and_part() {
    for fps in RATES {
        let (mut bot, (x, z), (dx, dz)) = bowling_green(2);
        // Both after Hero, who stands aside of the line between them
        bot.hero.teleport_to(x - 5.0 * dz, z + 5.0 * dx);
        let enc = &mut bot.story.encounters;
        for (k, s) in [-1.0, 1.0].into_iter().enumerate() {
            let b = &mut enc.beetles[k];
            (b.x, b.z, b.mode) = (x + 1.2 * s * dx, z + 1.2 * s * dz, BeetleMode::Chase);
        }
        let mut near = f32::MAX;
        for _ in 0..(1.2 * fps) as usize {
            enc.step(1.0 / fps, &mut bot.hero, [0.0; 2], &mut |_| {});
            near = near.min((enc.beetles[0].x - enc.beetles[1].x).hypot(enc.beetles[0].z - enc.beetles[1].z));
        }
        assert!(near > 2.0 * SHELL_RADIUS - 0.08, "{near} m apart at {fps}");
    }
}

#[test]
fn a_shell_waits_until_hero_touches_it() {
    let court = world_spec().beetles.iter().find(|b| b.arena_id == 0).unwrap();
    let mut bot = Bot::at(-31.6, -30.6);
    let shell = bot.story.encounters.beetles.iter_mut().find(|b| b.arena_id == 0).unwrap();
    (shell.x, shell.z, shell.mode) = (court.home_x, court.home_z, BeetleMode::ShellIdle);
    let mode = |bot: &Bot| bot.enc().beetles.iter().find(|b| b.arena_id == 0).unwrap().mode;
    // Thrown up by his stomp he passes over it...
    bot.hero.teleport_to_xyz(court.home_x - 0.5, 3.2, court.home_z);
    bot.hero.height = 1.6;
    bot.frame(None, false);
    assert_eq!(mode(&bot), BeetleMode::ShellIdle);
    // ...and kicks it only once he is down.
    bot.wait(0.8);
    assert_eq!(mode(&bot), BeetleMode::ShellSliding);
}

#[test]
fn hero_stomps_the_court_beetle_and_kicks_it_through_the_wall() {
    let ws = world_spec();
    let court = ws.beetles.iter().find(|b| b.arena_id == 0).unwrap();
    let mut table = ShellTable::new(0);
    let won = kick_angles()
        .filter(|&a| table.kick((court.home_x, court.home_z), a).1)
        .count();
    assert!(won >= KICKS / 12, "only {won} of {KICKS} kicks break the cracked wall");

    let wall = ws.nw_cracked_wall_pos;
    let mut bot = Bot::at(-31.6, -30.6);
    let idx = bot.enc().beetles.iter().position(|b| b.arena_id == 0).unwrap();
    let straight = |from: (f32, f32)| (wall.1 - from.1).atan2(wall.0 - from.0);
    play_shell(&mut bot, idx, 60.0, straight, |e| e.nw_wall_broken).unwrap();
    // The quick lane behind it is open now.
    bot.travel((-53.6, -55.8), 1.0).unwrap();
}

#[test]
fn hero_climbs_all_22_mountain_layers() {
    let ws = world_spec();
    assert_eq!(ws.mountain_layers.len(), 22);
    let failed = sweep(&ws.mountain_layers, |layer| {
        let mut bot = Bot::stroller(0.0, 5.2);
        bot.hero
            .teleport_to_xyz(layer.start[0], layer.start[1] + 0.2, layer.start[2]);
        bot.wait(0.3);
        bot.climb(layer).map(|_| ())
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn all_three_kicked_logs_lead_down_to_an_earlier_layer() {
    let ws = world_spec();
    let failed = sweep(&[0usize, 1, 2], |&i| {
        let (x, y, z) = ws.east_shortcut_logs[i];
        let uid = match i {
            0 => 1,
            1 => 2,
            _ => 6,
        };
        let mut bot = Bot::at(0.0, 5.2);
        bot.hero.teleport_to_xyz(x, y + 0.2, z);
        bot.wait(0.5);
        let bridge = ws.platforms.iter().find(|p| p.unlock_id == uid).unwrap();
        // Outwards along the log.
        let far = (bridge.x - x).hypot(bridge.z - z);
        let out = ((bridge.x - x) / far, (bridge.z - z) / far);
        let end = (bridge.x + out.0 * bridge.rx, bridge.z + out.1 * bridge.rx);
        // Upright, it leads nowhere.
        for _ in 0..240 {
            bot.frame(Some(end), false);
        }
        if bot.sole() < y - 1.0 {
            return Err(format!("log {i}: Hero falls before the log is down"));
        }
        bot.hero.teleport_to_xyz(x, y + 0.2, z);
        bot.wait(0.2);
        bot.press();
        if !bot.enc().east_log_kicked[i] {
            return Err(format!("log {i} cannot be kicked"));
        }
        bot.wait(1.0);
        let start = bot.sole();
        // Round the stone lantern that stands before the upper log.
        if let Some(l) = ws
            .lanterns
            .iter()
            .find(|l| (l.x - bridge.x).hypot(l.z - bridge.z) < 4.0)
        {
            for (ahead, aside) in [(-0.6, 1.9), (0.6, 1.9), (3.0, 0.0)] {
                bot.walk(
                    (l.x + out.0 * ahead - out.1 * aside, l.z + out.1 * ahead + out.0 * aside),
                    0.5,
                )?;
            }
        }
        for _ in 0..600 {
            if bot.hero.height <= 0.0 && start - bot.sole() > 5.0 {
                break;
            }
            bot.frame(Some((end.0 + out.0 * 3.0, end.1 + out.1 * 3.0)), false);
        }
        let fallen = start - bot.sole();
        if fallen < 15.0 {
            return Err(format!(
                "log {i}: Hero is only {fallen:.1} m lower, at ({:.1}, {:.1})",
                bot.hero.x, bot.hero.z
            ));
        }
        // From there, off the edge that caught him, an earlier layer leads on, and back to the pool.
        let inwards = (bot.hero.x - out.0 * 0.8, bot.hero.z - out.1 * 0.8);
        bot.walk(inwards, 0.3)?;
        bot.travel((0.0, 5.2), 1.0).map_err(|e| format!("log {i}: {e}"))
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn a_lookout_sweeps_the_mist_off_a_wide_stretch() {
    let ws = world_spec();
    let cleared = |(x, z): (f32, f32)| {
        let mut bot = Bot::at(0.0, 5.2);
        let before = bot.story.map_fog.iter().filter(|&&f| f > 128).count();
        bot.hero.teleport_to(x, z);
        bot.wait(0.2);
        bot.story.map_fog.iter().filter(|&&f| f > 128).count() - before
    };
    for &spot in &ws.lookouts {
        // A few steps back along the lane, just out of its reach.
        let lane = (0..24)
            .map(|k| (k as f32 * 0.2618).sin_cos())
            .map(|(s, c)| (spot.0 + c * 6.0, spot.1 + s * 6.0));
        let near = lane
            .filter(|p| ws.playable_corridor_clearance(p.0, p.1, 0) < -0.4)
            .map(cleared)
            .max()
            .unwrap();
        let there = cleared(spot);
        assert!(
            there as f32 > near as f32 * 1.6,
            "lookout {spot:?} clears {there} cells, the lane beside it {near}"
        );
    }
}

#[test]
fn a_save_from_the_old_map_restarts_at_the_last_lantern() {
    let ws = world_spec();
    let mut bot = Bot::at(ws.lanterns[3].x + 1.2, ws.lanterns[3].z + 1.2);
    bot.story.lanterns_lit[0] = true;
    bot.story.lanterns_lit[3] = true;
    bot.story.last_lantern = Some(3);
    bot.story.encounters.sprites[4].rescued = true;
    bot.story.encounters.burr_buds[1].x -= 3.0;
    bot.travel((-125.0, -184.8), 1.0).unwrap();
    let left = (bot.hero.x, bot.hero.z);
    let mut save = Save::default();
    bot.story.write_to_save(&bot.hero, &mut save);
    let load = |save: &Save| {
        let mut again = Bot {
            hero: Hero::new(),
            env: Environment::new(),
            story: Story::new(),
            heard: Vec::new(),
        };
        again.story.restore_from_save(save, Some(&mut again.hero));
        again
    };

    let same = load(&save);
    assert!(same.distance(left) < 0.1, "today's save goes on where Hero left");
    assert!((same.enc().burr_buds[1].x - bot.enc().burr_buds[1].x).abs() < 0.01);

    for old in [None, Some("1"), Some("2"), Some("3")] {
        match old {
            Some(v) => save.set_world("v2_layout", v),
            None => _ = save.world_state.remove("v2_layout"),
        }
        let mut again = load(&save);
        assert!(
            again.distance((ws.lanterns[3].x, ws.lanterns[3].z)) < 2.0,
            "restarts beside the last lantern"
        );
        assert!(
            (again.enc().burr_buds[1].x - ws.burr_buds[1].x).abs() < 0.01,
            "the bud is back home"
        );
        assert!(
            again.enc().sprites[4].rescued && again.story.lanterns_lit[3],
            "progress is kept"
        );
        again.travel((-125.0, -184.8), 1.0).unwrap();
    }
}

#[test]
fn east_pinecone_roller_cycles_stomp_rebounds_and_shells_smash_it() {
    use crate::encounters::PineconeMode;
    let ws = world_spec();
    assert_eq!(ws.pinecones.len(), 6);
    let mut bot = Bot::at(0.0, 5.2);
    // 1. Verify full cycle (Rolling -> Burrowing -> Hidden -> Emerging -> Rolling) without jumping
    let (mut saw_burrow, mut saw_hidden, mut saw_emerge) = (false, false, false);
    for _ in 0..(60 * 14) {
        bot.frame(None, false);
        match bot.enc().pinecones[0].mode {
            PineconeMode::Burrowing => saw_burrow = true,
            PineconeMode::Hidden => saw_hidden = true,
            PineconeMode::Emerging => saw_emerge = true,
            _ => {}
        }
        if saw_burrow && saw_hidden && saw_emerge {
            break;
        }
    }
    assert!(saw_burrow && saw_hidden && saw_emerge, "Pinecone #0 must smoothly cycle burrow/hide/emerge");

    // 2. Airborne stomp on rolling pinecone stuns it and springs Hero high!
    let mut bot = Bot::at(0.0, 5.2);
    // Wait until pinecone 0 is rolling
    while bot.enc().pinecones[0].mode != PineconeMode::Rolling {
        bot.frame(None, false);
    }
    let pc = bot.enc().pinecones[0];
    bot.hero.teleport_to_xyz(pc.x, pc.y + 0.55, pc.z);
    bot.hero.height = 0.55;
    bot.hero.vy = -1.6;
    bot.frame(None, false);
    assert_eq!(bot.enc().pinecones[0].mode, PineconeMode::Stunned, "Stomp must stun pinecone");
    assert!(bot.hero.vy >= 9.0, "Stomping pinecone must rebound Hero upward (got vy={:.2})", bot.hero.vy);

    // 3. Sliding beetle shell bowling into pinecone shatters it into bonus motes!
    let motes_before = bot.story.motes.motes.len();
    let pc = bot.enc().pinecones[1];
    let b = &mut bot.story.encounters.beetles[0];
    b.mode = BeetleMode::ShellSliding;
    (b.x, b.z) = (pc.x - 0.35, pc.z);
    (b.vx, b.vz) = (12.0, 0.0);
    bot.frame(None, false);
    assert_eq!(bot.enc().pinecones[1].mode, PineconeMode::Burrowing, "Sliding shell must knock pinecone into burrow reset");
    assert!(bot.story.motes.motes.len() > motes_before, "Shell smashing pinecone must spawn bonus motes!");
}

#[test]
fn east_wind_toad_exhales_and_stomp_opens_updraft_column() {
    use crate::encounters::ToadPhase;
    let ws = world_spec();
    assert_eq!(ws.wind_toads.len(), 6);
    let td0 = ws.wind_toads[0];
    let mut bot = Bot::at(0.0, 5.2);
    bot.hero.teleport_to_xyz(td0.x + td0.yaw.cos() * 2.2, td0.y + 0.1, td0.z + td0.yaw.sin() * 2.2);
    // Wait until it transitions Calm -> Inhale -> Blow
    let (mut saw_inhale, mut saw_blow) = (false, false);
    for _ in 0..(60 * 7) {
        bot.frame(None, false);
        match bot.enc().wind_toads[0].phase {
            ToadPhase::Inhale => saw_inhale = true,
            ToadPhase::Blow => {
                saw_blow = true;
                break;
            }
            _ => {}
        }
    }
    assert!(saw_inhale && saw_blow, "Wind Toad must telegraph Inhale before Blow");

    // Stomp on top of toad -> Squashed + 3.2s updraft launch (`vy >= 11.0`)!
    let td = bot.enc().wind_toads[0];
    bot.hero.teleport_to_xyz(td.x, td.y + 0.65, td.z);
    bot.hero.height = 0.65;
    bot.hero.vy = -1.8;
    bot.frame(None, false);
    assert_eq!(bot.enc().wind_toads[0].phase, ToadPhase::Squashed, "Stomp must squash Wind Toad");
    assert!(bot.enc().wind_toads[0].updraft_timer > 2.8, "Squashed Wind Toad must emit 3.2s updraft");
    assert!(bot.hero.vy >= 11.0, "Updraft stomp must launch Hero skyward (got vy={:.2})", bot.hero.vy);
}

#[test]
fn east_beetle_variants_shell_bowling_and_smash_piles_work() {
    use crate::world_spec::BeetleKind;
    let ws = world_spec();
    let fungus_idx = ws.beetles.iter().position(|b| b.kind == BeetleKind::FungusBack).expect("FungusBack beetle");
    let frost_idx = ws.beetles.iter().position(|b| b.kind == BeetleKind::FrostCharger).expect("FrostCharger beetle");
    assert_eq!(ws.east_smash_piles.len(), 6);

    // 1. Stomping FungusBack launches Hero like a giant spring mushroom (`vy >= 11.0`)!
    let mut bot = Bot::at(0.0, 5.2);
    let fb = bot.enc().beetles[fungus_idx];
    bot.hero.teleport_to_xyz(fb.x, terrain(fb.x, fb.z) + 0.60, fb.z);
    bot.hero.height = 0.60;
    bot.hero.vy = -1.5;
    bot.frame(None, false);
    assert!(bot.hero.vy >= 11.0, "FungusBack beetle stomp must super-bounce Hero (got vy={:.2})", bot.hero.vy);
    assert_eq!(bot.enc().beetles[fungus_idx].mode, BeetleMode::ShellIdle);

    // 2. FrostCharger enters icy charge telegraph and launches fast shell (`>= 15.0 m/s`) when kicked!
    let mut bot = Bot::at(0.0, 5.2);
    let fc = bot.enc().beetles[frost_idx];
    let plen = fc.patrol_dx.hypot(fc.patrol_dz).max(0.01);
    bot.hero.teleport_to_xyz(
        fc.home_x + fc.patrol_dx / plen * 3.2,
        terrain(fc.home_x, fc.home_z) + 0.1,
        fc.home_z + fc.patrol_dz / plen * 3.2,
    );
    bot.wait(0.25);
    assert!(bot.enc().beetles[frost_idx].charge_timer > 0.0, "FrostCharger must charge when chasing");
    bot.story.encounters.beetles[frost_idx].mode = BeetleMode::ShellIdle;
    bot.story.encounters.beetles[frost_idx].cooldown = 0.0;
    let fc = bot.enc().beetles[frost_idx];
    bot.hero.teleport_to_xyz(fc.x + 0.45, terrain(fc.x, fc.z) + 0.02, fc.z);
    bot.hero.height = 0.0;
    bot.frame(Some((fc.x, fc.z)), false);
    let speed = bot.enc().beetles[frost_idx].vx.hypot(bot.enc().beetles[frost_idx].vz);
    assert!(speed >= 15.0, "FrostCharger icy shell must kick extra fast (got {speed:.2} m/s)");

    // 3. Sliding shell smashes an East Smash Pile and awards bonus motes!
    let motes_before = bot.story.motes.motes.len();
    let pile = ws.east_smash_piles[0];
    let sh = &mut bot.story.encounters.beetles[0];
    sh.mode = BeetleMode::ShellSliding;
    (sh.x, sh.z) = (pile.x - 0.4, pile.z);
    (sh.vx, sh.vz) = (13.0, 0.0);
    bot.frame(None, false);
    assert!(bot.enc().east_smash_piles[0].smashed, "Sliding shell must shatter East Smash Pile");
    assert!(bot.story.motes.motes.len() > motes_before, "Shattering smash pile must spawn bonus motes");
}

#[test]
fn east_l02_lever_boulder_and_spring_bud_work() {
    let ws = world_spec();
    // 1. Flip East L02 lever -> downhill boulder rolls and smashes L02 pile!
    let mut bot = Bot::at(ws.east_wedge_pos.0, ws.east_wedge_pos.1);
    bot.hero.teleport_to_xyz(ws.east_wedge_pos.0, terrain(ws.east_wedge_pos.0, ws.east_wedge_pos.1) + 0.15, ws.east_wedge_pos.1);
    bot.wait(0.15);
    assert!(bot.enc().near_east_wedge, "Hero beside East L02 lever must trigger near_east_wedge");
    bot.press();
    assert!(bot.enc().east_wedge_flipped, "Pressing A must flip East L02 lever");
    bot.wait(3.2);
    assert!(bot.enc().east_boulder_u >= 0.99, "East L02 boulder must finish rolling downhill");
    assert!(bot.enc().east_smash_piles[1].smashed, "East L02 boulder must smash the L02 foothill rock pile");

    // 2. Push Burr-Bud #2 into East L02 Mountain Spring Basin -> blooms into Giant Spring Lily bounce pad!
    let mut bot = Bot::at(0.0, 5.2);
    let (px, py, pz) = ws.east_bud_basin;
    bot.story.encounters.burr_buds[2].x = px;
    bot.story.encounters.burr_buds[2].z = pz;
    bot.story.encounters.burr_buds[2].y = py + 0.25;
    bot.wait(0.8);
    assert!(bot.enc().bud_bloomed[2], "Burr-Bud #2 touching L02 Mountain Spring Basin must bloom");
    bot.hero.teleport_to_xyz(px, terrain(px, pz) + 0.55, pz);
    bot.hero.height = 0.55;
    bot.hero.vy = -1.5;
    let mut max_vy = 0.0_f32;
    for _ in 0..30 {
        bot.frame(None, false);
        max_vy = max_vy.max(bot.hero.vy);
    }
    assert!(max_vy >= 11.0, "Bloomed Spring Lily must super-bounce Hero (got vy={max_vy:.2})");
}

#[test]
fn east_stone_gates_block_until_kicked_beetle_shell_smashes_them() {
    let ws = world_spec();
    assert_eq!(ws.east_stone_gates.len(), 3);
    let g0 = ws.east_stone_gates[0];
    let mut bot = Bot::at(0.0, 5.2);
    // Keep only beetle[0] (used below as our shell) so nearby patrol beetles don't grab Hero during the gate-block check.
    bot.story.encounters.beetles.truncate(1);
    bot.story.encounters.beetles[0].home_x = 0.0;
    bot.story.encounters.beetles[0].home_z = 0.0;
    bot.story.encounters.beetles[0].x = 0.0;
    bot.story.encounters.beetles[0].z = 0.0;
    // Start 2.0m downhill of Stone Gate #0 and try walking uphill through it: must be strictly blocked!
    let sx = g0.x - g0.dir_x * 2.0;
    let sz = g0.z - g0.dir_z * 2.0;
    bot.hero.teleport_to_xyz(sx, terrain(sx, sz) + 0.1, sz);
    bot.wait(0.1);
    let goal = (g0.x + g0.dir_x * 3.0, g0.z + g0.dir_z * 3.0);
    for _ in 0..90 {
        bot.frame(Some(goal), false);
    }
    let along = (bot.hero.x - g0.x) * g0.dir_x + (bot.hero.z - g0.z) * g0.dir_z;
    assert!(along < 0.0, "Closed Stone Gate must block Hero (along={along:.2})");

    // Kick a sliding beetle shell into Stone Gate #0 -> shatters gate + awards bonus motes!
    let motes_before = bot.story.motes.motes.len();
    let b = &mut bot.story.encounters.beetles[0];
    b.mode = BeetleMode::ShellSliding;
    (b.x, b.z) = (g0.x - g0.dir_x * 1.4, g0.z - g0.dir_z * 1.4);
    (b.vx, b.vz) = (g0.dir_x * 13.0, g0.dir_z * 13.0);
    bot.wait(0.4);
    assert!(bot.enc().east_stone_gates[0].smashed, "Sliding beetle shell must smash Stone Gate #0");
    assert!(bot.story.motes.motes.len() > motes_before, "Smashing Stone Gate must spawn bonus motes");

    // Now Hero walks straight through the open archway!
    for _ in 0..90 {
        bot.frame(Some(goal), false);
    }
    let along_after = (bot.hero.x - g0.x) * g0.dir_x + (bot.hero.z - g0.z) * g0.dir_z;
    assert!(along_after > 1.0, "Hero must walk freely through smashed Stone Gate (along={along_after:.2})");
}

#[test]
fn east_chasing_spore_lifts_and_tosses_hero_safely() {
    use crate::encounters::SporeMode;
    let ws = world_spec();
    let sp0 = ws.spores[0];
    let mut bot = Bot::at(0.0, 5.2);
    bot.hero.teleport_to_xyz(sp0.home_x - 3.0, terrain(sp0.home_x - 3.0, sp0.home_z) + 0.1, sp0.home_z);
    let (mut saw_chase, mut saw_lift, mut max_height) = (false, false, 0.0_f32);
    for _ in 0..(60 * 6) {
        bot.frame(None, false);
        match bot.enc().spores[0].mode {
            SporeMode::Chasing => saw_chase = true,
            SporeMode::Lifting => {
                saw_lift = true;
                max_height = max_height.max(bot.hero.height);
            }
            SporeMode::Returning if saw_lift => break,
            _ => {}
        }
    }
    assert!(saw_chase, "Spore must actively chase nearby Hero");
    assert!(saw_lift, "Chasing spore must catch and lift Hero");
    assert!(max_height >= 2.0, "Lifting spore must hoist Hero visibly into the air (max_height={max_height:.2})");
    assert!(bot.enc().spore_grabbing.is_none() && bot.enc().grab_grace > 0.0, "Spore must release Hero with grace period");
    let clear = ws.playable_corridor_clearance(bot.hero.x, bot.hero.z, bot.hero.unlocked_platforms);
    assert!(clear <= 0.25, "Spore must toss Hero back over safe walkable ground (clear={clear:.2})");
}
