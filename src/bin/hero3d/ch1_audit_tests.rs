//! Chapter 1 ("水灵之谷") full-auto 100% collection playthrough & level-design audit suite.
//!
//! Unlike isolated unit tests that teleport Hero directly next to one puzzle, this suite drives
//! Hero from the real Chapter 1 spawn (`Hero::new()` + `Story::new()`) using only genuine player
//! `ActionInput` (stick movement, jump/A, Y map fast-travel, Q/E form switch) through every
//! single one of the 15 water sprites, all 5 stone lanterns, Water Spirit Mother awakening,
//! North Water Curtain, and Upper Spring Pool finale — while auditing for:
//! - unreachable or softlocking transitions,
//! - locked sprites exposed in the open with zero signposting,
//! - timed-challenge fairness / timer margins / slope & surface mismatches,
//! - intended mechanics that can be accidentally bypassed,
//! - real continuous traversal & puzzle pacing.
use super::{
    boulder::ChuteBoulder,
    encounters::{BeetleMode, Encounters},
    input::ActionInput,
    physics::Environment,
    save::Save,
    scene::{terrain, SANCTUARY_POOL, UPPER_POOL_X, UPPER_POOL_Z},
    sim::{Form, Hero},
    sound::Sfx,
    story::Story,
    works,
    world_spec::{
        tests::walk_route,
        valley_paths::{BOWL_CENTER, CHASE_LOOPS, STAIRS},
        world_spec, MountainLayerCheckpoint, SpriteCondition, SPRITE_TOTAL,
    },
};

const DT: f32 = 1.0 / 60.0;

struct AutoPlayer {
    hero: Hero,
    env: Environment,
    story: Story,
    heard: Vec<Sfx>,
    sim_secs: f32,
}

impl AutoPlayer {
    /// Genuine fresh Chapter 1 start (including opening Wake cutscene).
    fn fresh_start() -> Self {
        Self {
            hero: Hero::new(),
            env: Environment::new(),
            story: Story::new(),
            heard: Vec::new(),
            sim_secs: 0.0,
        }
    }

    /// Spawn directly at `(x, z)` for focused diagnostic audits (NOT used in the main continuous run).
    fn audit_at(x: f32, z: f32) -> Self {
        let mut hero = Hero::new();
        hero.teleport_to(x, z);
        let mut story = Story::new();
        story.skip_opening(&hero);
        story.encounters.refresh_unlocks();
        hero.unlocked_platforms = story.encounters.unlocked_platforms;
        let mut p = Self {
            hero,
            env: Environment::new(),
            story,
            heard: Vec::new(),
            sim_secs: 0.0,
        };
        p.wait(0.1);
        p
    }

    fn step_input(&mut self, mut input: ActionInput) {
        let any_move = input.move_x.hypot(input.move_y) > 0.05 || input.jump_pressed || input.interact_pressed;
        let heard = &mut self.heard;
        if self
            .story
            .handle_ui_input(DT, input, &mut self.hero, &mut |s| heard.push(s))
        {
            input = ActionInput::default();
        }
        self.hero.extra_floor = self.story.dynamic_floor_for_hero(&self.hero);
        self.hero.step(DT, input, |s| heard.push(s));
        self.story.step(
            DT,
            &mut self.hero,
            &mut self.env,
            any_move,
            None,
            &mut |s| heard.push(s),
        );
        self.sim_secs += DT;
    }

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
        for _ in 0..(secs / DT).round() as usize {
            self.frame(None, false);
        }
    }

    fn wait_until_free(&mut self, limit: f32) -> Result<(), String> {
        let start = self.sim_secs;
        while self.story.is_input_locked() {
            self.frame(None, false);
            if self.sim_secs - start > limit {
                return Err(format!("input remained locked for >{limit:.1}s"));
            }
        }
        Ok(())
    }

    fn sole(&self) -> f32 {
        self.hero.floor() + self.hero.height
    }

    fn dist2d(&self, (x, z): (f32, f32)) -> f32 {
        (self.hero.x - x).hypot(self.hero.z - z)
    }

    fn enc(&self) -> &Encounters {
        &self.story.encounters
    }

    fn press_a(&mut self) {
        self.step_input(ActionInput {
            interact_pressed: true,
            ..Default::default()
        });
    }

    /// Real player map fast travel: open map (`map_pressed`), steer cursor to `target`, confirm travel.
    fn fast_travel_to_lantern(&mut self, target: usize) -> Result<(), String> {
        self.wait_until_free(10.0)?;
        if !self.story.lanterns_lit[target] {
            return Err(format!("lantern {target} is not lit yet"));
        }
        if !self.story.can_open_map() {
            return Err("cannot open map right now".to_string());
        }
        self.step_input(ActionInput {
            map_pressed: true,
            ..Default::default()
        });
        if !self.story.fast_travel_open {
            return Err("map failed to open on map key press".to_string());
        }
        // Navigate cursor toward target lantern using real map UV directions.
        let ws = world_spec();
        let mut tries = 0;
        while self.story.fast_travel_cursor != target {
            tries += 1;
            if tries > 15 {
                // Close map cleanly before reporting failure
                self.step_input(ActionInput {
                    map_pressed: true,
                    ..Default::default()
                });
                return Err(format!(
                    "could not navigate map cursor to lantern {target} (stuck on {})",
                    self.story.fast_travel_cursor
                ));
            }
            let cur = ws.lanterns[self.story.fast_travel_cursor];
            let dst = ws.lanterns[target];
            let dx = dst.x - cur.x;
            let dz = dst.z - cur.z;
            let len = dx.hypot(dz).max(0.001);
            // Push stick for one tick, then wait for nav_cd (0.30s)
            self.step_input(ActionInput {
                move_x: dx / len,
                move_y: dz / len,
                ..Default::default()
            });
            self.wait(0.32);
        }
        if !self.story.can_travel() {
            self.step_input(ActionInput {
                map_pressed: true,
                ..Default::default()
            });
            return Ok(()); // already standing right next to that lantern
        }
        self.press_a();
        self.wait(0.1);
        self.wait_until_free(6.0)?;
        Ok(())
    }

    /// Switch elemental form (including Origin Ink) using real Q/E or L1/R1 inputs.
    fn switch_to_form(&mut self, target: Form) -> Result<(), String> {
        self.wait_until_free(8.0)?;
        for _ in 0..6 {
            if self.hero.form == target {
                self.wait(0.35);
                return Ok(());
            }
            self.step_input(ActionInput {
                next_elem_pressed: true,
                ..Default::default()
            });
            self.wait(0.05);
        }
        Err(format!(
            "could not switch to {:?} (unlocked_forms={}, current={:?})",
            target, self.hero.unlocked_forms, self.hero.form
        ))
    }

    /// Walk straight toward `goal`, jumping to bump any chasing beetle in the way.
    fn walk_direct(&mut self, goal: (f32, f32), reach: f32, max_idle: f32) -> Result<(), String> {
        let (mut best, mut idle, mut total) = (f32::INFINITY, 0.0_f32, 0.0_f32);
        while self.dist2d(goal) > reach {
            let threat = self.nearby_active_beetle(2.7);
            let jump = threat && self.hero.height < 0.05;
            self.frame(Some(goal), jump);
            total += DT;
            if total > 45.0 {
                return Err(format!(
                    "walk_direct timed out at ({:.1}, {:.1}) y={:.2} toward ({:.1}, {:.1})",
                    self.hero.x,
                    self.hero.z,
                    self.sole(),
                    goal.0,
                    goal.1
                ));
            }
            if self.story.is_input_locked() {
                continue;
            }
            let d = self.dist2d(goal);
            if d < best - 0.02 {
                (best, idle) = (d, 0.0);
            } else {
                idle += DT;
            }
            if idle > max_idle {
                return Err(format!(
                    "stuck at ({:.1}, {:.1}) y={:.2}, {:.2}m short of ({:.1}, {:.1}) (corridor_clr={:.2})",
                    self.hero.x,
                    self.hero.z,
                    self.sole(),
                    d,
                    goal.0,
                    goal.1,
                    world_spec().playable_corridor_clearance(self.hero.x, self.hero.z, self.hero.unlocked_platforms)
                ));
            }
        }
        Ok(())
    }

    fn nearby_active_beetle(&self, within: f32) -> bool {
        self.enc().beetles.iter().any(|b| {
            matches!(b.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning)
                && (self.hero.x - b.x).hypot(self.hero.z - b.z) < within
                && (self.sole() - terrain(b.x, b.z)).abs() < 2.2
        })
    }

    /// Follow shortest valid walkable route via `walk_route`, jumping up curbs/banks when needed.
    fn travel(&mut self, goal: (f32, f32), reach: f32) -> Result<(), String> {
        self.wait_until_free(10.0)?;
        let from = (self.hero.x, self.hero.z);
        let route = walk_route(from, goal, self.hero.unlocked_platforms, reach)
            .ok_or_else(|| {
                format!(
                    "no open walk_route from ({:.1}, {:.1}) to ({:.1}, {:.1}) with mask={:#x}",
                    from.0, from.1, goal.0, goal.1, self.hero.unlocked_platforms
                )
            })?;
        for &p in &route {
            if self.dist2d(goal) <= reach {
                break;
            }
            if self.walk_direct(p, 0.45, 0.9).is_err() {
                for tick in 0..50 {
                    self.frame(Some(p), matches!(tick, 0 | 16));
                }
                self.walk_direct(p, 0.65, 1.2)?;
            }
        }
        if self.dist2d(goal) > reach {
            if self.walk_direct(goal, reach, 1.0).is_err() {
                for tick in 0..50 {
                    self.frame(Some(goal), matches!(tick, 0 | 16));
                }
                self.walk_direct(goal, reach, 1.2)?;
            }
        }
        Ok(())
    }

    /// Climb one mountain layer continuously (handles mushrooms, steep banks, snow/ice, wind gusts).
    fn climb_layer(&mut self, layer: &MountainLayerCheckpoint) -> Result<f32, String> {
        let start_t = self.sim_secs;
        let goal = (layer.end[0], layer.end[2]);
        let way = walk_route(
            (self.hero.x, self.hero.z),
            goal,
            self.hero.unlocked_platforms,
            1.0,
        )
        .or_else(|| {
            walk_route(
                (layer.start[0], layer.start[2]),
                goal,
                self.hero.unlocked_platforms,
                1.0,
            )
        })
        .ok_or_else(|| format!("L{}: no open way to ({:.1}, {:.1})", layer.layer, goal.0, goal.1))?;
        let level = |p: (f32, f32)| terrain(p.0, p.1);
        let (mut at, mut stuck, mut best) = (0, 0.0_f32, f32::INFINITY);
        let mut thrown = false;
        while self.dist2d(goal) > 1.4 || (self.sole() - layer.end[1]).abs() > 1.8 {
            if self.sim_secs - start_t > 65.0 {
                return Err(format!(
                    "L{}: timed out at ({:.1}, {:.1}) y={:.1}, goal=({:.1}, {:.1}) y={:.1}",
                    layer.layer,
                    self.hero.x,
                    self.hero.z,
                    self.sole(),
                    goal.0,
                    goal.1,
                    layer.end[1]
                ));
            }
            if self.story.is_input_locked() {
                self.frame(None, false);
                continue;
            }
            let airborne = self.hero.height > 0.05;
            thrown = self.hero.vy > 9.0 || (thrown && airborne);
            while at + 1 < way.len()
                && self.dist2d(way[at]) < 0.85
                && level(way[at]) < self.sole() + 0.8
            {
                (at, best) = (at + 1, f32::INFINITY);
            }
            let ahead = way[(at + 3).min(way.len() - 1)];
            let cliff = level(ahead) - self.sole() > 1.6;
            let mushroom = world_spec()
                .mushrooms
                .iter()
                .filter(|m| (m.y - self.sole()).abs() < 2.6 && self.dist2d((m.x, m.z)) < 8.5)
                .min_by(|a, b| self.dist2d((a.x, a.z)).total_cmp(&self.dist2d((b.x, b.z))));
            if let (Some(m), true, false) = (mushroom, cliff, thrown) {
                self.frame(Some((m.x, m.z)), !airborne && self.dist2d((m.x, m.z)) < 1.6);
                continue;
            }
            // Smash any closed East Stone Gate directly ahead by stomping & kicking the nearby beetle shell into it!
            if let Some(g) = self
                .enc()
                .east_stone_gates
                .iter()
                .copied()
                .find(|g| !g.smashed && (self.sole() - g.y).abs() < 4.4 && self.dist2d((g.x, g.z)) < 14.5)
            {
                let gate_b = self
                    .enc()
                    .beetles
                    .iter()
                    .copied()
                    .filter(|b| {
                        b.arena_id == 3
                            && b.mode != BeetleMode::Carrying
                            && (terrain(b.x, b.z) - g.y).abs() < 4.5
                            && (b.x - g.x).hypot(b.z - g.z) < 18.0
                    })
                    .min_by(|a, b| (a.x - g.x).hypot(a.z - g.z).total_cmp(&(b.x - g.x).hypot(b.z - g.z)));
                if let Some(b) = gate_b {
                    match b.mode {
                        BeetleMode::ShellSliding => {
                            self.frame(None, false);
                            continue;
                        }
                        BeetleMode::ShellIdle => {
                            let (dx, dz) = (g.x - b.x, g.z - b.z);
                            let d = dx.hypot(dz).max(0.01);
                            let (dx, dz) = (dx / d, dz / d);
                            let (hx, hz) = (self.hero.x - b.x, self.hero.z - b.z);
                            let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
                            let aim = if b.cooldown <= 0.0 && along < -0.45 && side.abs() < 0.34 {
                                (b.x, b.z)
                            } else if along < 0.35 {
                                (b.x - dx * 1.45, b.z - dz * 1.45)
                            } else {
                                let s = if side >= 0.0 { 1.45 } else { -1.45 };
                                (b.x - dz * s, b.z + dx * s)
                            };
                            self.frame(Some(aim), false);
                            continue;
                        }
                        _ => {
                            let bd = self.dist2d((b.x, b.z));
                            self.frame(Some((b.x, b.z)), !airborne && bd < 3.0);
                            continue;
                        }
                    }
                }
            }
            let d = self.dist2d(way[at]);
            if d < best - 0.02 {
                (best, stuck) = (d, 0.0);
            } else {
                stuck += DT;
            }
            // Against a bank or chasing beetle: jump (stuns beetle or hops bank).
            let threat = self.nearby_active_beetle(2.7);
            let hop = (threat && !airborne)
                || (stuck > 0.28 && (!airborne || (self.hero.vy < 1.0 && stuck > 0.52)));
            if hop && airborne {
                stuck = 0.0;
            }
            self.frame(Some(if thrown { ahead } else { way[at] }), hop);
        }
        Ok(self.sim_secs - start_t)
    }

    fn light_lantern(&mut self, idx: usize) -> Result<(), String> {
        let l = world_spec().lanterns[idx];
        self.travel((l.x, l.z), 2.1)?;
        self.wait_until_free(6.0)?;
        if !self.story.lanterns_lit[idx] {
            self.press_a();
            self.wait(0.2);
            self.wait_until_free(6.0)?;
        }
        if !self.story.lanterns_lit[idx] {
            return Err(format!(
                "lantern {idx} failed to ignite at ({:.1}, {:.1}), hero=({:.1}, {:.1})",
                l.x, l.z, self.hero.x, self.hero.z
            ));
        }
        Ok(())
    }

    /// Wait at `dock` for West Creek ferry raft `idx`, board it, ride across, and disembark onto `exit`.
    fn ride_creek_raft(&mut self, idx: usize, dock: (f32, f32), exit: (f32, f32)) -> Result<(), String> {
        self.travel(dock, 1.1)?;
        let deadline = self.sim_secs + 24.0;
        while self.dist2d(exit) > 1.4 {
            if self.sim_secs > deadline {
                return Err(format!("timed out riding raft {idx} to {exit:?} from ({:.1},{:.1})", self.hero.x, self.hero.z));
            }
            let r = self.enc().rafts[idx];
            let on_raft = (self.hero.x - r.x).abs() < 1.5 && (self.hero.z - r.z).abs() < 1.2;
            let aim = if on_raft {
                if r.u > 0.94 {
                    Some(exit)
                } else if self.dist2d((r.x, r.z)) > 0.45 {
                    Some((r.x, r.z))
                } else {
                    None
                }
            } else if r.u < 0.06 {
                Some((r.x, r.z))
            } else if self.dist2d(dock) > 0.6 {
                Some(dock)
            } else {
                None
            };
            self.frame(aim, false);
        }
        Ok(())
    }

    fn push_bud(&mut self, i: usize, goal: (f32, f32), limit: f32, done: impl Fn(&Encounters) -> bool) -> Result<f32, String> {
        let start_t = self.sim_secs;
        let mut waited = 0.0_f32;
        let mut lead = None;
        while !done(self.enc()) {
            if self.story.is_input_locked() {
                self.frame(None, false);
                continue;
            }
            let bud = self.enc().burr_buds[i];
            if self.sim_secs - start_t > limit {
                return Err(format!(
                    "bud {i} stuck at ({:.1}, {:.1}) after {limit:.0}s",
                    bud.x, bud.z
                ));
            }
            if bud.in_flight {
                (lead, waited) = (None, 0.0);
                self.frame(None, false);
                continue;
            }
            waited += DT;
            let (gx, gz) = *lead.get_or_insert_with(|| {
                let way = walk_route((bud.x, bud.z), goal, self.hero.unlocked_platforms, 1.6)
                    .unwrap_or_default();
                if way.len() <= 12 {
                    goal
                } else {
                    way[9]
                }
            });
            let (dx, dz) = (gx - bud.x, gz - bud.z);
            let d = dx.hypot(dz).max(0.01);
            let (dx, dz) = (dx / d, dz / d);
            let (hx, hz) = (self.hero.x - bud.x, self.hero.z - bud.z);
            let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
            let aim = if waited > 6.0 || (along < -0.6 && side.abs() < 0.35) {
                (bud.x, bud.z)
            } else if along < 0.4 {
                (bud.x - dx * 1.7, bud.z - dz * 1.7)
            } else {
                let beside = |s: f32| (bud.x - dz * s - dx * 0.4, bud.z + dx * s - dz * 0.4);
                let tight = |p: (f32, f32)| world_spec().playable_corridor_clearance(p.0, p.1, 0);
                let (left, right) = (beside(1.7), beside(-1.7));
                if tight(left) < tight(right) { left } else { right }
            };
            self.frame(Some(aim), false);
        }
        Ok(self.sim_secs - start_t)
    }

    fn reloaded(&self) -> Self {
        let mut save = Save::default();
        self.story.write_to_save(&self.hero, &mut save);
        let mut disk = Save::default();
        disk.deserialize_for_test(&save.serialize_for_test());
        let mut p = Self {
            hero: Hero::new(),
            env: Environment::new(),
            story: Story::new(),
            heard: Vec::new(),
            sim_secs: self.sim_secs,
        };
        p.story.restore_from_save(&disk, Some(&mut p.hero));
        p.wait(0.1);
        p
    }
}

/// Shell aim solver reused for NW bowl billiard puzzle (#6) and cracked wall shortcut.
fn best_shell_angle(arena: u8, from: (f32, f32), want_wall: bool) -> f32 {
    const KICKS: usize = 72;
    let angles = |k: usize| k as f32 * std::f32::consts::TAU / KICKS as f32;
    let mut probe = AutoPlayer::audit_at(0.0, 5.2);
    probe.story.encounters.beetles.retain(|b| b.arena_id == arena);
    probe.story.encounters.beetles.truncate(1);
    let mut try_kick = |a: f32| -> bool {
        let enc = &mut probe.story.encounters;
        let shell = &mut enc.beetles[0];
        (shell.x, shell.z) = from;
        (shell.vx, shell.vz) = (a.cos() * 13.5, a.sin() * 13.5);
        shell.mode = BeetleMode::ShellSliding;
        enc.nw_chimes_rung = [false; 2];
        (enc.nw_chime_window, enc.nw_cage_broken, enc.nw_wall_broken) = (0.0, false, false);
        let mut ticks = 0;
        while enc.beetles[0].mode == BeetleMode::ShellSliding && !enc.nw_cage_broken && !enc.nw_wall_broken && ticks < 600 {
            enc.step(DT, &mut probe.hero, [0.0; 2], &mut |_| {});
            ticks += 1;
        }
        if want_wall { enc.nw_wall_broken } else { enc.nw_cage_broken }
    };
    let won: Vec<bool> = (0..KICKS).map(|k| try_kick(angles(k))).collect();
    let width = |k: usize| {
        (0..KICKS / 2)
            .take_while(|d| won[(k + d) % KICKS] && won[(k + KICKS - d) % KICKS])
            .count()
    };
    let best = (0..KICKS).max_by_key(|&k| width(k)).unwrap_or(0);
    angles(best)
}

fn play_shell_puzzle(
    p: &mut AutoPlayer,
    idx: usize,
    arena: u8,
    want_wall: bool,
    limit: f32,
    done: impl Fn(&Encounters) -> bool,
) -> Result<(f32, u32), String> {
    let start_t = p.sim_secs;
    let mut kicks = 0u32;
    let mut plan: Option<f32> = None;
    let mut runs = false;
    while !done(p.enc()) {
        if p.story.is_input_locked() {
            p.frame(None, false);
            continue;
        }
        let b = p.enc().beetles[idx];
        if p.sim_secs - start_t > limit {
            return Err(format!(
                "shell puzzle not done after {kicks} kicks (beetle at ({:.1}, {:.1}) {:?})",
                b.x, b.z, b.mode
            ));
        }
        match b.mode {
            BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning => {
                let near = p.dist2d((b.x, b.z));
                p.frame(Some((b.x, b.z)), near < 2.6 && p.hero.height < 0.01);
            }
            BeetleMode::Carrying => {
                p.frame(None, false);
            }
            BeetleMode::ShellIdle => {
                let (dz, dx) = plan
                    .get_or_insert_with(|| best_shell_angle(arena, (b.x, b.z), want_wall))
                    .sin_cos();
                let (hx, hz) = (p.hero.x - b.x, p.hero.z - b.z);
                let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
                runs = side.abs() < if runs { 0.25 } else { 0.06 }
                    && along < if runs { 0.0 } else { -1.2 };
                let goal = if runs {
                    (b.x, b.z)
                } else if along < 0.4 {
                    (b.x - dx * 2.1, b.z - dz * 2.1)
                } else {
                    let s = if side >= 0.0 { 2.1 } else { -2.1 };
                    (b.x - dz * s, b.z + dx * s)
                };
                p.frame(Some(goal), false);
            }
            BeetleMode::ShellSliding => {
                kicks += plan.take().is_some() as u32;
                runs = false;
                p.frame(None, false);
            }
        }
    }
    Ok((p.sim_secs - start_t, kicks))
}

fn round_chase_loop(bends: &[(f32, f32)], hero: (f32, f32), quarry: (f32, f32)) -> (f32, f32) {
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
    let nearest = |pt: (f32, f32)| {
        (0..ring.len())
            .min_by(|&i, &j| {
                let d = |i: usize| (ring[i].0 - pt.0).hypot(ring[i].1 - pt.1);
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

/// Attempt to run the West 8-ring timed dash (#5★) from Ring 0 along the South Loop to the Lookout Nook.
/// Returns `(completed, rings_passed, elapsed_secs, timer_remaining, detail_log)`.
fn run_west_timed_rings(p: &mut AutoPlayer) -> (bool, u8, f32, f32, Vec<String>) {
    let ws = world_spec();
    let mut log = Vec::new();
    let (sx, _sy, sz) = ws.west_ring_start;
    if let Err(e) = p.travel((sx, sz), 1.8) {
        log.push(format!("Could not walk to west_ring_start: {e}"));
        return (false, 0, 0.0, 0.0, log);
    }
    // Jump cleanly through Ring 0 to start the countdown!
    for _ in 0..90 {
        let d = p.dist2d((sx, sz));
        p.frame(Some((sx, sz)), d < 1.9 && p.hero.height < 0.05);
        if p.enc().west_rings_active {
            break;
        }
    }
    if !p.enc().west_rings_active {
        log.push(format!(
            "Jumping at ({:.1},{:.1}) y={:.2} near start ({:.1},{:.1},{:.1}) did NOT activate west_rings!",
            p.hero.x, p.hero.z, p.sole(), ws.west_ring_start.0, ws.west_ring_start.1, ws.west_ring_start.2
        ));
        return (false, 0, 0.0, 0.0, log);
    }
    let t0 = p.sim_secs;
    let mut prev_passed = 0u8;
    let mut cached_ridx = usize::MAX;
    let mut cached_way: Vec<(f32, f32)> = Vec::new();
    let mut way_at = 0usize;
    while p.enc().west_rings_active && !p.enc().west_rings_completed {
        let ridx = p.enc().west_rings_passed as usize;
        if ridx >= ws.west_rings.len() {
            break;
        }
        let (gx, gy, gz) = p.enc().west_ring_world_pos(ridx);
        if ridx != cached_ridx {
            cached_ridx = ridx;
            way_at = 0;
            cached_way = walk_route((p.hero.x, p.hero.z), (gx, gz), p.hero.unlocked_platforms, 1.2)
                .unwrap_or_default();
        }
        while way_at + 1 < cached_way.len() && p.dist2d(cached_way[way_at]) < 0.7 {
            way_at += 1;
        }
        let d2 = p.dist2d((gx, gz));
        let aim = if d2 > 2.6 && way_at < cached_way.len() {
            cached_way[way_at]
        } else {
            (gx, gz)
        };
        let need_jump = (d2 < 2.25 && p.hero.height < 0.05)
            || (p.hero.vx.hypot(p.hero.vz) < 0.8 && p.hero.height < 0.05);
        p.frame(Some(aim), need_jump);
        if p.enc().west_rings_passed > prev_passed {
            prev_passed = p.enc().west_rings_passed;
            log.push(format!(
                "  ring #{prev_passed} jumped at +{:.2}s (timer_left={:.2}s, hero=({:.1},{:.1},y={:.2}), ring_y={:.2})",
                p.sim_secs - t0,
                p.enc().west_rings_timer,
                p.hero.x,
                p.hero.z,
                p.sole(),
                gy
            ));
        }
        if p.sim_secs - t0 > 35.0 {
            log.push(format!("  hard timeout at ring #{}, hero=({:.1},{:.1},y={:.2})", ridx + 1, p.hero.x, p.hero.z, p.sole()));
            break;
        }
    }
    let elapsed = p.sim_secs - t0;
    let passed = p.enc().west_rings_passed;
    let rem = p.enc().west_rings_timer;
    let done = p.enc().west_rings_completed;
    if !done {
        log.push(format!(
            "  FAILED ring dash: passed={passed}/8, elapsed={elapsed:.2}s, timer={rem:.2}s, hero=({:.1},{:.1},y={:.2})",
            p.hero.x, p.hero.z, p.sole()
        ));
    }
    (done, passed, elapsed, rem, log)
}

/// Attempt to run the East L24 6-gate slalom (#13) from `east_slalom_start`.
fn run_east_slalom(p: &mut AutoPlayer) -> (bool, u8, f32, f32, Vec<String>) {
    let ws = world_spec();
    let mut log = Vec::new();
    let (sx, sy, sz) = ws.east_slalom_start;
    // If climbing L24 already tripped the 26s slalom clock, let the stale run expire before starting fresh at gate 0.
    let mut wait_t = 0.0;
    while p.enc().east_slalom_active && wait_t < 28.0 {
        p.frame(None, false);
        wait_t += DT;
    }
    if let Err(e) = p.travel((sx, sz), 2.2) {
        log.push(format!("Could not reach east_slalom_start: {e}"));
        return (false, 0, 0.0, 0.0, log);
    }
    if !p.enc().east_slalom_active {
        log.push(format!(
            "At ({:.1},{:.1},y={:.2}) near slalom start ({:.1},{:.1},{:.1}) but slalom did not activate",
            p.hero.x, p.hero.z, p.sole(), sx, sy, sz
        ));
        return (false, 0, 0.0, 0.0, log);
    }
    let t0 = p.sim_secs;
    let mut prev = 0u8;
    let mut cached_gidx = usize::MAX;
    let mut cached_way: Vec<(f32, f32)> = Vec::new();
    let mut way_at = 0usize;
    while p.enc().east_slalom_active && !p.enc().east_slalom_completed {
        let gidx = p.enc().east_slalom_gates_passed as usize;
        if gidx >= ws.east_slalom_gates.len() {
            break;
        }
        let (gx, gy, gz, _) = ws.east_slalom_gates[gidx];
        if gidx != cached_gidx {
            cached_gidx = gidx;
            way_at = 0;
            cached_way = walk_route((p.hero.x, p.hero.z), (gx, gz), p.hero.unlocked_platforms, 1.8)
                .unwrap_or_default();
        }
        while way_at + 1 < cached_way.len() && p.dist2d(cached_way[way_at]) < 1.2 {
            way_at += 1;
        }
        let aim = if p.dist2d((gx, gz)) > 3.5 && way_at < cached_way.len() {
            cached_way[(way_at + 2).min(cached_way.len() - 1)]
        } else {
            (gx, gz)
        };
        let hop = p.hero.vx.hypot(p.hero.vz) < 0.8 && p.hero.height < 0.05;
        p.frame(Some(aim), hop);
        if p.enc().east_slalom_gates_passed > prev {
            prev = p.enc().east_slalom_gates_passed;
            let mat = p.hero.current_surface_material();
            log.push(format!(
                "  gate #{prev} passed at +{:.2}s (timer_left={:.2}s, y={:.2} vs gate_y={:.2}, surface={:?})",
                p.sim_secs - t0,
                p.enc().east_slalom_timer,
                p.sole(),
                gy,
                mat
            ));
        }
        if p.sim_secs - t0 > 45.0 {
            break;
        }
    }
    let elapsed = p.sim_secs - t0;
    (
        p.enc().east_slalom_completed,
        p.enc().east_slalom_gates_passed,
        elapsed,
        p.enc().east_slalom_timer,
        log,
    )
}

// ============================================================================
// TEST 1: Full Continuous Chapter 1 100% Collection Playthrough (15/15 + 5 lanterns + Finale)
// ============================================================================
#[test]
fn ch1_full_15_sprite_continuous_playthrough() {
    let ws = world_spec();
    let mut p = AutoPlayer::fresh_start();
    let mut findings: Vec<String> = Vec::new();
    let mut fallback_teleports = 0usize;

    fn log_split(
        findings: &mut Vec<String>,
        label: &str,
        t0: f32,
        p: &AutoPlayer,
        ok: bool,
        note: &str,
    ) {
        let dt = p.sim_secs - t0;
        let line = format!(
            "[t={:6.1}s | +{dt:5.1}s] {:<34} | {} | sprites={:2}/15 lanterns={}/5 | {note}",
            p.sim_secs,
            label,
            if ok { "OK  " } else { "FAIL" },
            p.enc().rescued_count(),
            p.story.lit_count(),
        );
        println!("{line}");
        if !ok {
            findings.push(format!("{label}: {note}"));
        }
    }

    // --- ACT 0: Opening & Hub ---
    let t0 = p.sim_secs;
    let wake_ok = p.wait_until_free(6.0).is_ok() && p.story.opening_done;
    log_split(&mut findings, "Act0: Wake opening cutscene", t0, &p, wake_ok, &format!("spawn=({:.1},{:.1})", p.hero.x, p.hero.z));

    let t0 = p.sim_secs;
    let l0 = p.light_lantern(0);
    log_split(&mut findings, "Lantern #0 (Hub Anchor)", t0, &p, l0.is_ok(), &format!("{l0:?}"));

    // #1 Hub Burr-Bud
    let t0 = p.sim_secs;
    let bud0 = ws.burr_buds[0];
    let r1 = p
        .travel((bud0.x + 0.9, bud0.z + 0.8), 1.2)
        .and_then(|_| p.push_bud(0, SANCTUARY_POOL, 60.0, |e| e.bud_bloomed[0]))
        .and_then(|_| {
            p.wait(2.5);
            p.wait_until_free(6.0)?;
            let sp = p.enc().sprites[0];
            p.walk_direct((sp.x, sp.z), 1.4, 2.0)
        });
    log_split(
        &mut findings,
        "Sprite #1 (Hub Bud)",
        t0,
        &p,
        p.enc().sprites[0].rescued,
        &format!("res={r1:?}"),
    );

    // --- ACT 1: West Wing (#2, #5★, Lantern #3, #3, #4) ---
    // Walk out of Sanctuary Pool (jump over curb if wet) to West Approach -> Reed Island (#2)
    let t0 = p.sim_secs;
    if p.dist2d(SANCTUARY_POOL) < 5.5 {
        for tick in 0..45 {
            p.frame(Some((-6.5, 4.5)), tick == 0);
        }
    }
    let sp2 = (ws.sprites[1].x, ws.sprites[1].z);
    let r2 = p
        .ride_creek_raft(0, (-45.2, 16.8), (-66.4, 22.2))
        .and_then(|_| p.travel(sp2, 1.4));
    log_split(
        &mut findings,
        "Sprite #2 (West Raft Island)",
        t0,
        &p,
        p.enc().sprites[1].rescued,
        &format!("rode Raft 0 -> Mid-Reef -> Reed Island: {r2:?}"),
    );

    // Return to Mid-Creek Transfer Reef and ride Raft 1 to the West Bank Landing!
    let r_west_bank = p.ride_creek_raft(1, (-66.4, 22.2), (-89.0, 27.9));
    assert!(r_west_bank.is_ok(), "Riding Raft 1 to West Bank failed: {r_west_bank:?}");

    // Walk to West Lookout Nook early: verify #5★ stays hidden and uncollectible before completing all rings!
    let t0 = p.sim_secs;
    let sp5 = (ws.sprites[4].x, ws.sprites[4].z);
    let reached_sp5_early = p.travel(sp5, 1.2).is_ok();
    if reached_sp5_early && (p.enc().sprites[4].rescued || p.enc().sprite_reveal(4) > 0.05) {
        findings.push(format!(
            "UX/Signposting: Sprite #5★ at ({:.1},{:.1}) was visible/collectible before rings completed!",
            sp5.0, sp5.1
        ));
    }
    // Run the redesigned South Loop -> Lookout Nook 8-Ring Timed Dash (#5★)
    let (ok, passed, elapsed, rem, rlog) = run_west_timed_rings(&mut p);
    for l in &rlog {
        println!("  [WestRings] {l}");
    }
    if ok {
        let _ = p.walk_direct(sp5, 1.3, 2.5);
    }
    let ring_note = format!("passed={passed}/8 elapsed={elapsed:.2}s rem={rem:.2}s");
    log_split(
        &mut findings,
        "Sprite #5★ (West 8-Ring Dash)",
        t0,
        &p,
        p.enc().sprites[4].rescued,
        &ring_note,
    );

    // Climb back up to Root Bridge -> West Ridge -> skirt held boulder -> Lantern #3 -> Lever (#3)
    let t0 = p.sim_secs;
    let to_ridge = p
        .travel((-148.0, -10.6), 1.5)
        .and_then(|_| p.walk_direct((-134.0, -16.0), 2.0, 2.0))
        .and_then(|_| p.walk_direct((-120.2, -21.6), 2.0, 2.0))
        .and_then(|_| p.travel((-161.2, -45.2), 1.8))
        .and_then(|_| p.walk_direct((-166.4, -45.4), 1.6, 2.0))
        .and_then(|_| p.light_lantern(3));
    log_split(&mut findings, "Lantern #3 (West Source)", t0, &p, p.story.lanterns_lit[3], &format!("{to_ridge:?}"));

    // #3 West Rolling Boulder -> Smash Bramble
    let t0 = p.sim_secs;
    let r3 = p
        .travel((-166.4, -45.4), 1.5)
        .and_then(|_| p.walk_direct((ws.west_boulder_start.0 - 2.6, ws.west_boulder_start.1 - 0.4), 0.8, 1.5))
        .and_then(|_| p.walk_direct(ws.west_wedge_pos, 2.3, 1.5))
        .and_then(|_| {
            p.press_a();
            let mut waited = 0.0;
            while !p.enc().west_bramble_broken && waited < 14.0 {
                p.frame(None, false);
                waited += DT;
            }
            p.wait(1.0);
            p.wait_until_free(6.0)?;
            p.travel((ws.sprites[2].x, ws.sprites[2].z), 1.4)
        });
    log_split(&mut findings, "Sprite #3 (West Boulder/Bramble)", t0, &p, p.enc().sprites[2].rescued, &format!("{r3:?}"));

    // #4 West Dual-Gate Waterwheel -> Floating Dock -> Stone Drums
    let t0 = p.sim_secs;
    let r4 = p
        .travel(ws.west_wheel_debris_pos, 2.0)
        .and_then(|_| {
            p.press_a();
            p.wait(0.3);
            p.travel(ws.west_sluice_pos, 2.0)
        })
        .and_then(|_| {
            p.press_a();
            p.wait(0.5);
            p.wait_until_free(8.0)?;
            // Wait until dock finishes rising
            let mut w = 0.0;
            while (p.enc().unlocked_platforms & (1 << 3)) == 0 && w < 6.0 {
                p.frame(None, false);
                w += DT;
            }
            let dock = works::dock_deck();
            // Stand on the western side of the dock (clear of the eastern spring column) and double-jump at peak (tick 0 & 20)
            let west_edge = (dock.x - 1.8, dock.z);
            p.travel(west_edge, 1.2)?;
            let drums = ws.west_drums;
            for attempt in 0..5 {
                if p.enc().sprites[3].rescued {
                    break;
                }
                let target = if p.sole() < 3.6 { (dock.x - 1.4, dock.z) } else { drums };
                for tick in 0..60 {
                    p.frame(Some(target), matches!(tick, 0 | 20));
                    if p.enc().sprites[3].rescued {
                        break;
                    }
                }
                if attempt == 4 && !p.enc().sprites[3].rescued {
                    return Err(format!(
                        "could not climb risen dock/drums even with peak double-jump: hero=({:.1},{:.1},y={:.2}), floor={:.2}, dock=({:.1},{:.1},top={:.2}), drums=({:.1},{:.1},y={:.2})",
                        p.hero.x, p.hero.z, p.sole(), p.hero.floor(), dock.x, dock.z, dock.top_y, drums.0, drums.1, ws.sprites[3].y_hint
                    ));
                }
            }
            Ok(())
        });
    log_split(&mut findings, "Sprite #4 (West Waterwheel)", t0, &p, p.enc().sprites[3].rescued, &format!("{r4:?}"));

    // Fast travel back to Hub Lantern #0
    let t0 = p.sim_secs;
    let ft_hub1 = p.fast_travel_to_lantern(0);
    log_split(&mut findings, "Fast Travel: West -> Hub (#0)", t0, &p, ft_hub1.is_ok(), &format!("{ft_hub1:?}"));

    // --- ACT 2: Northwest Wing (#7, #6, Lantern #4, #8, #9) ---
    // Break Cracked Wall shortcut at Beetle Court (optional bonus)
    let t0 = p.sim_secs;
    let wall_res = p.travel((-31.6, -30.6), 1.5).and_then(|_| {
        let bidx = p.enc().beetles.iter().position(|b| b.arena_id == 0).unwrap();
        play_shell_puzzle(&mut p, bidx, 0, true, 60.0, |e| e.nw_wall_broken)
    });
    log_split(&mut findings, "NW Optional: Cracked Wall", t0, &p, p.enc().nw_wall_broken, &format!("{wall_res:?}"));

    // #7 NW Hide-and-Seek Chase
    let t0 = p.sim_secs;
    let r7 = p.travel(CHASE_LOOPS[0][4], 1.2).and_then(|_| {
        let start = p.sim_secs;
        let mut stage = p.enc().nw_chase_stage;
        while p.enc().nw_chase_stage < 3 {
            if p.sim_secs - start > 120.0 {
                return Err(format!("chase timed out at stage {}", p.enc().nw_chase_stage));
            }
            let wisp = p.enc().nw_wisp;
            let bends = CHASE_LOOPS[wisp.stage as usize];
            if wisp.stage != stage {
                stage = wisp.stage;
                p.travel(bends[4], 0.9)?;
                continue;
            }
            let goal = if p.dist2d((wisp.x, wisp.z)) < 3.0 {
                (wisp.x, wisp.z)
            } else {
                round_chase_loop(bends, (p.hero.x, p.hero.z), (wisp.x, wisp.z))
            };
            let dive = p.dist2d((wisp.x, wisp.z)) < 3.2 && p.hero.height < 0.01;
            p.frame(Some(goal), dive);
        }
        let perch = (p.enc().sprites[6].x, p.enc().sprites[6].z);
        p.travel(perch, 1.4)
    });
    log_split(&mut findings, "Sprite #7 (NW Chase Wisp)", t0, &p, p.enc().sprites[6].rescued, &format!("{r7:?}"));

    // #6 NW Sunken Bowl Billiard -> Double Chimes -> Shatter Cage
    let t0 = p.sim_secs;
    let r6 = p.travel((BOWL_CENTER.0 + 5.5, BOWL_CENTER.1 + 5.5), 1.5).and_then(|_| {
        let bidx = p.enc().beetles.iter().position(|b| b.arena_id == 1).unwrap();
        play_shell_puzzle(&mut p, bidx, 1, false, 150.0, |e| e.nw_cage_broken)?;
        p.wait(2.0);
        p.wait_until_free(6.0)?;
        p.travel(ws.nw_cage_pos, 1.4)
    });
    log_split(&mut findings, "Sprite #6 (NW Bowl Cage)", t0, &p, p.enc().sprites[5].rescued, &format!("{r6:?}"));

    // Lantern #4 (NW Arch)
    let t0 = p.sim_secs;
    let l4 = p.light_lantern(4);
    log_split(&mut findings, "Lantern #4 (NW Arch)", t0, &p, p.story.lanterns_lit[4], &format!("{l4:?}"));

    // #8 NW Sluice + Burr-Bud #1 + Red Mushroom Lob
    let t0 = p.sim_secs;
    let bud1 = ws.burr_buds[1];
    let shroom = ws
        .mushrooms
        .iter()
        .find(|m| m.layer == 0 && (m.x - bud1.x).hypot(m.z - bud1.z) < 16.0)
        .unwrap();
    let r8 = p
        .travel(ws.nw_sluice_pos, 2.2)
        .and_then(|_| {
            p.press_a();
            p.wait(3.2);
            p.wait_until_free(6.0)?;
            p.travel((bud1.x + 1.5, bud1.z), 1.4)
        })
        .and_then(|_| p.push_bud(1, (shroom.x, shroom.z), 160.0, |e| e.bud_bloomed[1]))
        .and_then(|_| {
            p.wait(2.5);
            p.wait_until_free(6.0)?;
            p.travel(ws.nw_dry_basin_pos, 1.5)
        });
    log_split(&mut findings, "Sprite #8 (NW Sluice+Bud)", t0, &p, p.enc().sprites[7].rescued, &format!("{r8:?}"));

    // #9 NW Musical Pads
    let t0 = p.sim_secs;
    let centre = ws.nw_music_center;
    let r9 = p.travel((centre.0, centre.1 + 3.0), 1.0).and_then(|_| {
        p.walk_direct(centre, 0.8, 1.5)?;
        p.wait(2.6);
        let tread = |p: &mut AutoPlayer, pads: &[u8]| -> Result<(), String> {
            for &pad in pads {
                p.walk_direct(ws.nw_music_pads[pad as usize], 0.6, 1.5)?;
                p.walk_direct(centre, 2.2, 1.5)?;
            }
            Ok(())
        };
        tread(&mut p, &[0, 2, 4])?;
        p.wait(4.2);
        tread(&mut p, &[1, 3, 2, 4])?;
        p.wait(2.5);
        p.wait_until_free(6.0)?;
        p.walk_direct(centre, 1.2, 1.5)
    });
    log_split(&mut findings, "Sprite #9 (NW Musical Pads)", t0, &p, p.enc().sprites[8].rescued, &format!("{r9:?}"));

    // Fast travel back to Hub Lantern #0
    let t0 = p.sim_secs;
    let ft_hub2 = p.fast_travel_to_lantern(0);
    log_split(&mut findings, "Fast Travel: NW -> Hub (#0)", t0, &p, ft_hub2.is_ok(), &format!("{ft_hub2:?}"));

    // --- ACT 3: East Wing (Continuous climb L01..L22: #10, #12★, Lantern #1, #11, #13, Lantern #2, #14) ---
    let t0 = p.sim_secs;
    let to_east_foot = p.travel((34.0, 0.0), 1.5);
    log_split(&mut findings, "East Approach -> Mountain Foot", t0, &p, to_east_foot.is_ok(), &format!("{to_east_foot:?}"));

    let mut mother_awoke_at: Option<String> = None;
    let mut check_mother = |p: &mut AutoPlayer, where_tag: &str| {
        if mother_awoke_at.is_none() && p.enc().water_mother_awakened {
            let tag = format!(
                "{where_tag} (sprites={}/15, form={:?}, locked={})",
                p.enc().rescued_count(),
                p.hero.form,
                p.story.is_input_locked()
            );
            println!("  >>> Water Spirit Mother awakened at {tag}");
            mother_awoke_at = Some(tag);
            let _ = p.wait_until_free(10.0);
        }
    };

    for layer in &ws.mountain_layers {
        let lt0 = p.sim_secs;
        let climb_res = p.climb_layer(layer);
        if let Err(e) = &climb_res {
            findings.push(format!("East Mountain climb failed at L{}: {e}", layer.layer));
            // Fallback only for this broken layer so we still audit the rest of the mountain!
            fallback_teleports += 1;
            p.hero.teleport_to_xyz(layer.end[0], layer.end[1] + 0.3, layer.end[2]);
            p.wait(0.2);
        }
        check_mother(&mut p, &format!("after L{}", layer.layer));

        match layer.layer {
            7 => {
                // Attempt #12★ tucked under Layer 07 Saddle Bridge
                let st0 = p.sim_secs;
                let sp12 = (ws.sprites[11].x, ws.sprites[11].z);
                let clr = ws.playable_corridor_clearance(sp12.0, sp12.1, p.hero.unlocked_platforms);
                let r12 = p.travel(sp12, 1.4);
                let back = p.travel((layer.end[0], layer.end[2]), 1.6);
                log_split(
                    &mut findings,
                    "Sprite #12★ (East L07 Under-Bridge)",
                    st0,
                    &p,
                    p.enc().sprites[11].rescued && back.is_ok(),
                    &format!("corridor_clr={clr:.2}, reach={r12:?}, return={back:?}"),
                );
                if back.is_err() {
                    fallback_teleports += 1;
                    p.hero.teleport_to_xyz(layer.end[0], layer.end[1] + 0.3, layer.end[2]);
                    p.wait(0.2);
                }
                check_mother(&mut p, "Sprite #12★");
            }
            8 => {
                // Knock over Shortcut Log #0 and walk straight along its deck to collect Sprite #10!
                let (lx, _, lz) = ws.east_shortcut_logs[0];
                let _ = p.travel((lx, lz), 1.8);
                p.press_a();
                p.wait(1.1);
                let sp10 = (ws.sprites[9].x, ws.sprites[9].z);
                let bridge = crate::works::log_deck(0);
                let (s, c) = bridge.yaw.sin_cos();
                let entry = (bridge.x - c * (bridge.rx - 1.6), bridge.z - s * (bridge.rx - 1.6));
                let r10 = p
                    .walk_direct(entry, 1.0, 5.0)
                    .and_then(|_| p.walk_direct(sp10, 1.2, 6.0))
                    .and_then(|_| p.walk_direct((bridge.x - c * (bridge.rx + 0.6), bridge.z - s * (bridge.rx + 0.6)), 1.2, 6.0))
                    .and_then(|_| p.travel((layer.end[0], layer.end[2]), 1.6));
                log_split(&mut findings, "Sprite #10 (East L08 Log Tip)", lt0, &p, p.enc().sprites[9].rescued, &format!("{r10:?}"));
                check_mother(&mut p, "Sprite #10");
            }
            11 => {
                // Mid-Mountain Camp: Lantern #1 + knock over Shortcut Log #1 to collect Sprite #11 at far tip!
                let st0 = p.sim_secs;
                let l1 = p.light_lantern(1);
                log_split(&mut findings, "Lantern #1 (East Mid-Camp)", st0, &p, p.story.lanterns_lit[1], &format!("{l1:?}"));
                let (lx, _, lz) = ws.east_shortcut_logs[1];
                let _ = p.travel((lx, lz), 1.8);
                p.press_a();
                p.wait(1.1);
                let sp11 = (ws.sprites[10].x, ws.sprites[10].z);
                let bridge = crate::works::log_deck(1);
                let (s, c) = bridge.yaw.sin_cos();
                let entry = (bridge.x - c * (bridge.rx - 1.6), bridge.z - s * (bridge.rx - 1.6));
                let r11 = p
                    .walk_direct(entry, 1.0, 5.0)
                    .and_then(|_| p.walk_direct(sp11, 1.2, 6.0))
                    .and_then(|_| p.walk_direct((bridge.x - c * (bridge.rx + 0.6), bridge.z - s * (bridge.rx + 0.6)), 1.2, 6.0))
                    .and_then(|_| p.travel((layer.end[0], layer.end[2]), 1.6));
                log_split(&mut findings, "Sprite #11 (East L11 Log Tip)", st0, &p, p.enc().sprites[10].rescued, &format!("{r11:?}"));
                p.wait(1.2); // allow MOTHER_STIRS if >= 12
                check_mother(&mut p, "Sprite #11");
            }
            15 => {
                // Note: climb_layer just climbed through L15! Did we pass all 6 gates?
                let st0 = p.sim_secs;
                if !p.enc().east_slalom_completed {
                    // Walk back to slalom start and run all 6 gates intentionally!
                    let (ok, passed, elapsed, rem, slog) = run_east_slalom(&mut p);
                    for l in &slog {
                        println!("  [EastSlalom] {l}");
                    }
                    if !ok {
                        findings.push(format!("East Slalom failed: passed={passed}/6 elapsed={elapsed:.2}s rem={rem:.2}s"));
                    }
                }
                let sp13 = (ws.sprites[12].x, ws.sprites[12].z);
                let r13 = p.travel(sp13, 1.4).and_then(|_| p.travel((layer.end[0], layer.end[2]), 1.6));
                log_split(
                    &mut findings,
                    "Sprite #13 (East L15 Slalom)",
                    st0,
                    &p,
                    p.enc().sprites[12].rescued,
                    &format!("slalom_done={} res={r13:?}", p.enc().east_slalom_completed),
                );
                p.wait(1.2);
                check_mother(&mut p, "Sprite #13");
            }
            22 => {
                // Summit: light Lantern #2 first, then walk & jump to #14 (verifies lit lantern no longer hijacks A/Jump!)
                let st0 = p.sim_secs;
                let l2 = p.light_lantern(2);
                log_split(&mut findings, "Lantern #2 (East Summit)", st0, &p, p.story.lanterns_lit[2], &format!("{l2:?}"));
                let sp14 = (ws.sprites[13].x, ws.sprites[13].z);
                let r14 = p.travel(sp14, 1.4);
                log_split(&mut findings, "Sprite #14 (East Summit)", st0, &p, p.enc().sprites[13].rescued, &format!("{r14:?}"));
                p.wait(1.2);
                check_mother(&mut p, "Sprite #14");
            }
            _ => {}
        }
    }

    // --- ACT 4: North Water Curtain, Sprite #15★, Upper Spring Pool Finale ---
    let t0 = p.sim_secs;
    let ft_hub3 = p.fast_travel_to_lantern(0);
    log_split(&mut findings, "Fast Travel: Summit -> Hub (#0)", t0, &p, ft_hub3.is_ok(), &format!("{ft_hub3:?}"));

    // Check Mother awakening status, then walk to the Sanctuary Pool rim and resonate to receive Form::Water!
    p.wait(1.5);
    let _ = p.wait_until_free(10.0);
    let ritual_walk = p.travel((SANCTUARY_POOL.0, SANCTUARY_POOL.1 + 5.8), 1.4);
    p.wait(0.2);
    p.press_a();
    let ritual_free = p.wait_until_free(12.0);
    log_split(
        &mut findings,
        "Water Spirit Mother Blessing Ritual",
        t0,
        &p,
        p.enc().water_mother_awakened && p.enc().water_blessing_received && p.hero.unlocked_forms >= 2,
        &format!(
            "awoke={:?}, walk={ritual_walk:?}, ritual={ritual_free:?}, forms={}",
            mother_awoke_at, p.hero.unlocked_forms
        ),
    );

    // Switch to Water form and cross North Water Curtain -> #15★ Waterfall Cleft -> Upper Spring Pool
    let t0 = p.sim_secs;
    let sw = p.switch_to_form(Form::Water);
    let sp15 = (ws.sprites[14].x, ws.sprites[14].z);
    let r15 = sw
        .and_then(|_| p.travel(sp15, 1.4))
        .and_then(|_| p.travel((STAIRS[0][0].0, STAIRS[0][0].1), 1.6));
    log_split(&mut findings, "Sprite #15★ (North Waterfall)", t0, &p, p.enc().sprites[14].rescued, &format!("{r15:?}"));

    let t0 = p.sim_secs;
    let finale = p.travel((UPPER_POOL_X, UPPER_POOL_Z), 4.0).and_then(|_| {
        p.wait(0.5);
        Ok(())
    });
    log_split(
        &mut findings,
        "Act4: Upper Spring Pool Finale",
        t0,
        &p,
        p.story.chapter_cleared,
        &format!("cleared={} y={:.2} res={finale:?}", p.story.chapter_cleared, p.sole()),
    );

    // Save & reload persistence check
    let t0 = p.sim_secs;
    let loaded = p.reloaded();
    let persist_ok = loaded.enc().rescued_count() == p.enc().rescued_count()
        && loaded.story.lit_count() == p.story.lit_count()
        && loaded.story.chapter_cleared == p.story.chapter_cleared
        && loaded.enc().water_mother_awakened == p.enc().water_mother_awakened;
    log_split(
        &mut findings,
        "Save/Reload Persistence",
        t0,
        &loaded,
        persist_ok,
        &format!(
            "sprites={}/15 lanterns={}/5 cleared={}",
            loaded.enc().rescued_count(),
            loaded.story.lit_count(),
            loaded.story.chapter_cleared
        ),
    );

    println!("\n========== CHAPTER 1 FULL PLAYTHROUGH SUMMARY ==========");
    println!(
        "Total sim time: {:.1}s ({:.2} min) | Sprites: {}/{} | Lanterns: {}/5 | Fallback teleports: {} | Findings: {}",
        p.sim_secs,
        p.sim_secs / 60.0,
        p.enc().rescued_count(),
        SPRITE_TOTAL,
        p.story.lit_count(),
        fallback_teleports,
        findings.len()
    );
    for (i, f) in findings.iter().enumerate() {
        println!("  [FINDING #{}] {f}", i + 1);
    }
    println!("========================================================\n");

    // We intentionally report all findings without silently swallowing failures:
    assert!(
        p.enc().rescued_count() == SPRITE_TOTAL && fallback_teleports == 0 && p.story.chapter_cleared,
        "Full playthrough hit issues (sprites={}/{}, fallback_teleports={}, cleared={}):\n{}",
        p.enc().rescued_count(),
        SPRITE_TOTAL,
        fallback_teleports,
        p.story.chapter_cleared,
        findings.join("\n")
    );
}

// ============================================================================
// TEST 2: Audit Locked Sprites — Reachability & Signposting Before Unlocking
// ============================================================================
#[test]
fn ch1_audit_locked_sprites_reachability_and_signposting() {
    let ws = world_spec();
    println!("\n========== AUDIT 2: LOCKED SPRITES REACHABILITY & SIGNPOSTING ==========");
    let mut exposed_without_cue = Vec::new();
    for (idx, spec) in ws.sprites.iter().enumerate() {
        let enc = Encounters::new();
        let initially_unlocked = enc.is_sprite_unlocked(spec.condition);
        let route_from_hub = walk_route((0.0, 5.2), (spec.x, spec.z), 0, 1.5).is_some();
        let clr = ws.playable_corridor_clearance(spec.x, spec.z, 0);
        let has_enclosure = matches!(
            spec.condition,
            SpriteCondition::InsideHubBud
                | SpriteCondition::BehindWestBramble
                | SpriteCondition::InsideNwCage
                | SpriteCondition::InsideNwBudBasin
                | SpriteCondition::NwMusicalPads
                | SpriteCondition::NwChaseSpirit
        );
        // Check if Hero can physically stand within touch range (<1.65m) and touch it while locked
        let p = AutoPlayer::audit_at(spec.x, spec.z);
        let d_to_sprite = (p.hero.x - p.enc().sprites[idx].x).hypot(p.hero.z - p.enc().sprites[idx].z);
        let dy = (p.sole() - p.enc().sprites[idx].y).abs();
        let reveal = p.enc().sprite_reveal(idx);
        let prompt_alpha = p.story.prompt.alpha;
        let exposed = !initially_unlocked && reveal > 0.05 && !has_enclosure && route_from_hub && d_to_sprite < 1.65 && dy < 1.8;
        println!(
            "Sprite #{:02}{} {:<22} | unlocked={:<5} | reveal={:.2} | route_from_hub={:<5} | clr={:5.2} | enclosure={:<5} | touch_d={:.2} dy={:.2} | prompt={:.2}{}",
            idx + 1,
            if spec.bonus_crown { "★" } else { " " },
            format!("{:?}", spec.condition),
            initially_unlocked,
            reveal,
            route_from_hub,
            clr,
            has_enclosure,
            d_to_sprite,
            dy,
            prompt_alpha,
            if exposed { "  <-- EXPOSED & SILENTLY LOCKED!" } else { "" }
        );
        if exposed {
            exposed_without_cue.push(format!(
                "Sprite #{:02} ({:?}) at ({:.1},{:.1}): reachable before puzzle, visible without enclosure or cue",
                idx + 1, spec.condition, spec.x, spec.z
            ));
        }
    }
    println!("Exposed silently-locked sprites: {}", exposed_without_cue.len());
    assert!(
        exposed_without_cue.is_empty(),
        "No silently-locked sprites should stand exposed in the open:\n{}",
        exposed_without_cue.join("\n")
    );
}

// ============================================================================
// TEST 3: Audit Timed Challenges (#5★ West 8-Ring Dash & #13 East Slalom)
// ============================================================================
#[test]
fn ch1_audit_timed_challenges_and_physics() {
    let ws = world_spec();
    println!("\n========== AUDIT 3: TIMED CHALLENGES & PHYSICS ==========");

    // 3A. West #5★ 8-Ring Dash: jump-through start, timeout reset & lock enforcement, and finish sightline!
    {
        let (sx, _, sz) = ws.west_ring_start;
        let mut p = AutoPlayer::audit_at(-104.6, 29.0);
        // Walking flat underneath Ring 0 must NOT start the countdown!
        let _ = p.walk_direct((sx, sz), 0.5, 1.5);
        assert!(
            !p.enc().west_rings_active,
            "Walking flat under Ring 0 must NOT trigger the countdown!"
        );
        // Jump through Ring 0 -> countdown starts & HUD alpha rises!
        for _ in 0..45 {
            p.frame(Some((sx, sz)), p.hero.height < 0.05);
            if p.enc().west_rings_active {
                break;
            }
        }
        assert!(p.enc().west_rings_active, "Jumping through Ring 0 must start the countdown!");
        p.wait(0.25);
        assert!(p.enc().hud_trial_alpha > 0.5, "Top-center countdown HUD must appear after jumping Ring 0!");

        // Let the countdown expire without completing all rings -> rings reset & #5★ stays locked/uncollectible!
        p.story.encounters.west_rings_timer = 0.05;
        p.wait(0.2);
        assert!(!p.enc().west_rings_active && p.enc().west_rings_passed == 0 && !p.enc().west_rings_completed);
        assert!(p.enc().west_rings_fail_flash > 0.0, "Fail flash should signal reset");
        let sp5 = (ws.sprites[4].x, ws.sprites[4].z);
        assert!(p.travel(sp5, 1.0).is_ok());
        p.wait(0.25);
        assert!(
            !p.enc().sprites[4].rescued && p.enc().sprite_reveal(4) < 0.01,
            "After timeout reset, Crown Sprite #5★ MUST remain hidden and uncollectible!"
        );
    }
    for after_unlocks in [false, true] {
        let mut p = AutoPlayer::audit_at(-104.6, 29.0);
        if after_unlocks {
            p.story.encounters.west_boulder = ChuteBoulder::spent();
            p.story.encounters.west_bramble_broken = true;
            p.story.encounters.west_waterwheel_active = true;
            p.story.encounters.works = works::Works::settled(&p.story.encounters);
            p.story.encounters.refresh_unlocks();
            p.hero.unlocked_platforms = p.story.encounters.unlocked_platforms;
        }
        if !after_unlocks {
            println!("West Ring start: {:?}", ws.west_ring_start);
            for (i, &(rx, ry, rz)) in ws.west_rings.iter().enumerate() {
                let (wx, wy, wz) = p.enc().west_ring_world_pos(i);
                let clr = ws.playable_corridor_clearance(rx, rz, 0);
                println!("  ring[{i}] spec=({rx:.1},{ry:.1},{rz:.1}) -> world=({wx:.1},{wy:.2},{wz:.1}) corridor_clr={clr:.2}");
            }
        }
        let (ok, passed, elapsed, rem, log) = run_west_timed_rings(&mut p);
        println!(
            "West 8-Ring Dash (after_unlocks={after_unlocks}): completed={ok}, passed={passed}/8, elapsed={elapsed:.2}s, timer_left={rem:.2}s"
        );
        for l in &log {
            println!("{l}");
        }
        assert!(ok && passed == 8, "Redesigned West 8-Ring Dash must pass 100% cleanly!");
        // Right after jumping through Ring 8, Crown Sprite #5★ must be right ahead in clear camera sight!
        let sp5 = (ws.sprites[4].x, ws.sprites[4].z);
        let dist_to_crown = p.dist2d(sp5);
        assert!(
            dist_to_crown <= 5.5 && dist_to_crown >= 1.8,
            "Crown Sprite #5★ should appear right ahead in view after Ring 8 (got {dist_to_crown:.2}m)"
        );
        p.wait(0.5);
        assert!(p.enc().sprite_reveal(4) >= 0.95, "Crown Sprite #5★ must smoothly emerge into full view!");
    }

    // 3B. East #13 L15 Ice Slalom: check elevation direction (uphill vs downhill!), surface material, timing
    let l15 = &ws.mountain_layers[14];
    println!(
        "\nEast L15 Slalom: start=({:.1},{:.1},y={:.2}) -> end=({:.1},{:.1},y={:.2}) (delta_y={:+.2}m -> {})",
        l15.start[0],
        l15.start[2],
        l15.start[1],
        l15.end[0],
        l15.end[2],
        l15.end[1],
        l15.end[1] - l15.start[1],
        if l15.end[1] > l15.start[1] { "uphill slalom" } else { "downhill" }
    );
    let mut p = AutoPlayer::audit_at(ws.east_slalom_start.0, ws.east_slalom_start.2);
    p.hero.teleport_to_xyz(ws.east_slalom_start.0, ws.east_slalom_start.1 + 0.2, ws.east_slalom_start.2);
    p.wait(0.2);
    let (ok, passed, elapsed, rem, log) = run_east_slalom(&mut p);
    println!("East Slalom run: completed={ok}, passed={passed}/6, elapsed={elapsed:.2}s, timer_left={rem:.2}s");
    for l in &log {
        println!("{l}");
    }
}

// ============================================================================
// TEST 4: Audit Intended-Mechanic Bypasses & Softlock Traps
// ============================================================================
#[test]
fn ch1_audit_mechanic_bypasses_and_traps() {
    let ws = world_spec();
    println!("\n========== AUDIT 4: MECHANIC BYPASSES & SOFTLOCK TRAPS ==========");

    // 4A. West Creek (#2): Verify Origin Ink CANNOT bypass the deep creek without riding the ferry rafts!
    {
        let mut p = AutoPlayer::audit_at(-45.2, 16.8);
        // Park both rafts out of reach at their far piers so Hero cannot board them!
        p.story.encounters.rafts[0].u = 1.0;
        p.story.encounters.rafts[0].pause = 99.0;
        p.story.encounters.rafts[1].u = 1.0;
        p.story.encounters.rafts[1].pause = 99.0;
        let to_island = p.travel((ws.sprites[1].x, ws.sprites[1].z), 1.4);
        let to_west = p.travel((-90.6, 28.4), 1.6);
        println!(
            "4A West Creek Deep-Water Gate: bypassed_to_island={} (rescued_#2={}), bypassed_to_west={}",
            to_island.is_ok(),
            p.enc().sprites[1].rescued,
            to_west.is_ok()
        );
        assert!(
            to_island.is_err() && !p.enc().sprites[1].rescued && to_west.is_err(),
            "Origin Ink Hero must NOT wade straight across deep West Creek without riding the ferry rafts!"
        );
        // Now unpark rafts and verify clean ferry crossing!
        p.story.encounters.rafts[0].u = 0.0;
        p.story.encounters.rafts[0].dir = 1.0;
        p.story.encounters.rafts[0].pause = 1.0;
        p.story.encounters.rafts[0].had_rider = false;
        p.story.encounters.rafts[1].u = 0.0;
        p.story.encounters.rafts[1].dir = 1.0;
        p.story.encounters.rafts[1].pause = 1.0;
        p.story.encounters.rafts[1].had_rider = false;
        p.wait(0.05);
        assert!(p.ride_creek_raft(0, (-45.2, 16.8), (-66.4, 22.2)).is_ok());
        assert!(p.ride_creek_raft(1, (-66.4, 22.2), (-89.0, 27.9)).is_ok());
    }

    // 4B. West Waterwheel (#4): Can Hero reach #4 before waterwheel? And AFTER waterwheel, can Hero jump from risen dock to drums?
    {
        let mut p_before = AutoPlayer::audit_at(-118.0, 13.4);
        let before_touch = p_before.walk_direct(ws.west_drums, 1.4, 1.5);
        println!(
            "4B-1 West #4 BEFORE waterwheel: walk_to_drums={before_touch:?}, rescued={} (hero_y={:.2}, sprite_y={:.2})",
            p_before.enc().sprites[3].rescued, p_before.sole(), p_before.enc().sprites[3].y
        );

        let mut p_after = AutoPlayer::audit_at(-118.0, 13.4);
        // Walk to debris -> A -> walk to sluice -> A -> wait for dock -> try climbing dock & jumping to drums!
        let step1 = p_after.travel(ws.west_wheel_debris_pos, 2.0).map(|_| {
            p_after.press_a();
            p_after.wait(0.2);
        });
        let step2 = step1.and_then(|_| p_after.travel(ws.west_sluice_pos, 2.0)).map(|_| {
            p_after.press_a();
            p_after.wait(4.5);
            let _ = p_after.wait_until_free(6.0);
        });
        let dock = works::dock_deck();
        let dock_low = works::dock_top(0.0);
        // Try walking to dock AFTER it has ALREADY risen to y=3.55! Even an early sloppy double-jump (tick 0 & 14) must succeed!
        let mut peak_sole = 0.0_f32;
        let to_dock_after = step2.and_then(|_| {
            p_after.travel((dock.x - 1.8, dock.z), 1.0)?;
            let start_floor = p_after.hero.floor();
            for tick in 0..90 {
                let goal = if p_after.sole() < 3.2 { (dock.x - 1.4, dock.z) } else { ws.west_drums };
                p_after.frame(Some(goal), matches!(tick, 0 | 14 | 50 | 64));
                peak_sole = peak_sole.max(p_after.sole());
                if p_after.enc().sprites[3].rescued {
                    break;
                }
            }
            Ok(start_floor)
        });
        println!(
            "4B-2 West #4 AFTER waterwheel (sloppy early double-jump onto {:.2}m dock, low={:.2}m): start_floor={to_dock_after:?}, peak_sole={peak_sole:.2}m, hero=({:.1},{:.1},y={:.2}), rescued_#4={}",
            dock.top_y, dock_low, p_after.hero.x, p_after.hero.z, p_after.sole(), p_after.enc().sprites[3].rescued
        );
        assert!(p_after.enc().sprites[3].rescued, "Waterwheel dock at 3.55m must be comfortably climbable after cutscene");

        // Also test: what if Hero stands ON the dock BEFORE it rises (impossible if sluice is 7m away, unless Hero sprints back during 0.8s delay)
        let mut p_ride = AutoPlayer::audit_at(dock.x, dock.z);
        p_ride.story.encounters.west_wheel_debris_cleared = true;
        p_ride.story.encounters.west_sluice_opened = true;
        p_ride.wait(4.5);
        let _ = p_ride.wait_until_free(6.0);
        let sole_on_dock = p_ride.sole();
        for tick in 0..90 {
            p_ride.frame(Some(ws.west_drums), matches!(tick, 5 | 22 | 55 | 72));
            if p_ride.enc().sprites[3].rescued {
                break;
            }
        }
        println!(
            "4B-3 West #4 jumping FROM top of risen dock (sole_on_dock={sole_on_dock:.2}m -> drums at ({:.2},{:.2},y={:.2})): hero=({:.1},{:.1},y={:.2}), rescued_#4={}",
            ws.west_drums.0, ws.west_drums.1, ws.sprites[3].y_hint, p_ride.hero.x, p_ride.hero.z, p_ride.sole(), p_ride.enc().sprites[3].rescued
        );
    }

    // 4C. East L07 Under-Bridge Cave (#12★): Reachability & returnability
    {
        let l07 = &ws.mountain_layers[6];
        let sp12 = (ws.sprites[11].x, ws.sprites[11].z);
        let clr = ws.playable_corridor_clearance(sp12.0, sp12.1, 0);
        let mut p = AutoPlayer::audit_at(l07.start[0], l07.start[2]);
        p.hero.teleport_to_xyz(l07.start[0], l07.start[1] + 0.2, l07.start[2]);
        p.wait(0.2);
        let reach = p.travel(sp12, 1.4);
        let dist_after = p.dist2d(sp12);
        let back = p.travel((l07.end[0], l07.end[2]), 1.6);
        println!(
            "4C East #12★ Under-Bridge: sprite=({:.1},{:.1},y={:.2}) corridor_clr={clr:.2}, reach={reach:?}, min_dist={dist_after:.2}, rescued={}, return_to_L07_end={back:?}",
            sp12.0, sp12.1, ws.sprites[11].y_hint, p.enc().sprites[11].rescued
        );
    }

    // 4D. East Fragile Pillars (L04, L09, L14) & Spore Abyss (L06, L10, L14, L20)
    {
        for (i, &(px, py, pz)) in ws.east_fragile_pillars.iter().enumerate() {
            let ground = terrain(px, pz);
            println!("4D-1 Fragile Pillar[{i}]: top={py:.2}, ground_below={ground:.2} (delta={:.2}m)", py - ground);
        }
        let spore_layers: Vec<u8> = ws.spores.iter().map(|s| s.layer).collect();
        println!("4D-2 Spore layers in world_spec: {spore_layers:?}");
        for &lyr in &[6usize, 10, 14, 20] {
            let l = &ws.mountain_layers[lyr - 1];
            let mut p = AutoPlayer::audit_at(l.start[0], l.start[2]);
            p.hero.teleport_to_xyz(l.start[0], l.start[1] + 0.2, l.start[2]);
            p.wait(0.2);
            p.story.encounters.spores.clear();
            let without_spores = p.climb_layer(l);
            println!("4D-3 East L{lyr} climb WITHOUT any spores: {without_spores:?}");
        }
    }

    // 4E. North Water Curtain & Waterfall Cleft (#15★): Ink blocked vs Water glides + return
    {
        let mut p = AutoPlayer::audit_at(0.0, -30.0);
        // Try walking through North Water Curtain as Ink
        for _ in 0..120 {
            p.frame(Some((0.0, -38.0)), false);
        }
        let ink_blocked_gate = p.hero.z > -34.0;
        // Unlock Water form, switch to Water, walk through gate -> #15★ cleft -> test Ink pushback -> Water collect -> stairs
        p.hero.unlocked_forms = 2;
        p.switch_to_form(Form::Water).unwrap();
        let pass_gate = p.travel((0.0, -38.5), 1.5);
        // Switch back to Ink before waterfall cleft to verify counter-current pushes Ink back
        p.switch_to_form(Form::Ink).unwrap();
        let sp15 = (ws.sprites[14].x, ws.sprites[14].z);
        let _ = p.travel((10.6, -46.4), 1.5);
        for _ in 0..90 {
            p.frame(Some(sp15), false);
        }
        let ink_blocked_cleft = !p.enc().sprites[14].rescued;
        p.switch_to_form(Form::Water).unwrap();
        let collect_15 = p.travel(sp15, 1.4);
        let return_stairs = p.travel((STAIRS[0][0].0, STAIRS[0][0].1), 1.5);
        let climb_pool = p.travel((UPPER_POOL_X, UPPER_POOL_Z), 4.0);
        println!(
            "4E North Gate & #15★: ink_blocked_gate={ink_blocked_gate}, water_pass_gate={pass_gate:?}, ink_blocked_cleft={ink_blocked_cleft}, water_collect_15={collect_15:?} (rescued={}), return_stairs={return_stairs:?}, climb_pool={climb_pool:?} (y={:.2})",
            p.enc().sprites[14].rescued,
            p.sole()
        );
    }
}

// ============================================================================
// TEST 5: Audit Water Spirit Mother Mid-Climb Awakening & Interrupt Behavior
// ============================================================================
#[test]
fn ch1_audit_mother_awakening_mid_climb() {
    let ws = world_spec();
    println!("\n========== AUDIT 5: WATER SPIRIT MOTHER MID-CLIMB AWAKENING ==========");
    // Place Hero at East L18 Camp with 11 sprites already rescued (Hub=1, West=4, NW=4, East=2)
    // so touching Sprite #11 (East 3rd) triggers Water Spirit Mother awakening far from Hub!
    let sp11 = (ws.sprites[10].x, ws.sprites[10].z);
            let mut p = AutoPlayer::audit_at(ws.east_shortcut_logs[1].0, ws.east_shortcut_logs[1].2);
    // Unlock Shortcut Log #1 so Hero walks out along the fallen tree trunk to Sprite #11!
    p.story.encounters.east_log_kicked[1] = true;
    p.story.encounters.works = crate::works::Works::settled(&p.story.encounters);
    p.story.encounters.refresh_unlocks();
    p.hero.unlocked_platforms = p.story.encounters.unlocked_platforms;
    let bridge = crate::works::log_deck(1);
    let (s, c) = bridge.yaw.sin_cos();
    let start_x = sp11.0 - c * 2.5;
    let start_z = sp11.1 - s * 2.5;
    p.hero.teleport_to_xyz(start_x, ws.sprites[10].y_hint + 0.1, start_z);
    p.wait(0.2);
    for idx in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11] {
        p.story.encounters.sprites[idx].rescued = true;
    }
    let before_pos = (p.hero.x, p.sole(), p.hero.z);
    p.walk_direct(sp11, 1.4, 1.5).unwrap();
    assert!(p.enc().sprites[10].rescued);
    // Walk around for 1.5s while MOTHER_STIRS ticks down
    p.wait(1.5);
    let woke = p.enc().water_mother_awakened;
    let form_after_wake = p.hero.form;
    let crossing_started = p.story.is_input_locked();
    let free_res = p.wait_until_free(10.0);
    let after_pos = (p.hero.x, p.sole(), p.hero.z);
    println!(
        "Mother mid-climb wake: woke={woke}, auto_form={form_after_wake:?}, cutscene_locked={crossing_started}, wait_free={free_res:?}"
    );
    println!(
        "  Hero pos before=({:.1},{:.2},{:.1}) -> after=({:.1},{:.2},{:.1}), unlocked_forms={}",
        before_pos.0, before_pos.1, before_pos.2, after_pos.0, after_pos.1, after_pos.2, p.hero.unlocked_forms
    );
    assert!(
        woke && !p.enc().water_blessing_received && p.hero.unlocked_forms == 1 && free_res.is_ok(),
        "mid-climb awakening raises the beacon without granting Water until Hero visits the Sanctuary Pool"
    );
}

// ============================================================================
// TEST 6: Audit Beetle Chase, Airborne Stomp/Headbutt Belly-Up Stun (4.5s) & Grab-Carry
// ============================================================================
#[test]
fn ch1_audit_beetle_chase_stun_belly_up_and_capture() {
    let ws = world_spec();
    println!("\n========== AUDIT 6: BEETLE CHASE, BELLY-UP STUN & GRAB-CARRY ==========");

    // 6A. East Mountain must have patrolling beetles across main path & side gullies, all on valid corridors.
    let east_indices: Vec<usize> = ws
        .beetles
        .iter()
        .enumerate()
        .filter(|(_, b)| b.arena_id == 3)
        .map(|(i, _)| i)
        .collect();
    assert!(
        east_indices.len() >= 10,
        "Expected >= 10 East Mountain beetles, found {}",
        east_indices.len()
    );
    for &i in &east_indices {
        let b = ws.beetles[i];
        let clr = ws.playable_corridor_clearance(b.home_x, b.home_z, 0);
        assert!(
            clr <= 0.10,
            "East beetle #{i} at ({:.1},{:.1}) sits outside corridor (clr={clr:.2})",
            b.home_x,
            b.home_z
        );
    }
    println!("6A East Mountain beetles verified: {} patrolling beetles all on valid corridors", east_indices.len());

    // Helper to spawn Hero on the same trail elevation `dist` metres along beetle's patrol axis.
    let spawn_beside_beetle = |idx: usize, dist: f32| -> AutoPlayer {
        let bh = ws.beetles[idx];
        let plen = bh.patrol_dx.hypot(bh.patrol_dz).max(0.01);
        let sx = bh.home_x + bh.patrol_dx / plen * dist;
        let sz = bh.home_z + bh.patrol_dz / plen * dist;
        let mut p = AutoPlayer::audit_at(sx, sz);
        p.hero.teleport_to_xyz(sx, terrain(sx, sz) + 0.15, sz);
        p.wait(0.05);
        p
    };

    // 6B. Chase + Airborne Stomp -> Belly-Up Flip (`flip -> 1.0`) -> 4.5s Recovery -> Flips Upright & Chases Again!
    {
        let idx = east_indices[0];
        let mut p = spawn_beside_beetle(idx, 4.0);
        p.wait(0.25);
        assert_eq!(p.enc().beetles[idx].mode, BeetleMode::Chase, "Beetle must chase Hero within aggro range");

        // Stomp from above!
        let b = p.enc().beetles[idx];
        p.hero.teleport_to_xyz(b.x, terrain(b.x, b.z) + 0.55, b.z);
        p.hero.height = 0.55;
        p.hero.vy = -1.8;
        p.frame(None, false);
        assert_eq!(p.enc().beetles[idx].mode, BeetleMode::ShellIdle, "Stomp must stun beetle into ShellIdle");
        assert!(p.enc().beetles[idx].stun_timer > 4.2, "Stun timer starts near 4.5s");

        // Move 4.5m aside along the lane so Hero doesn't immediately kick it (or get grabbed right on wake-up), and verify belly-up flip!
        let bh = ws.beetles[idx];
        let plen = bh.patrol_dx.hypot(bh.patrol_dz).max(0.01);
        let b = p.enc().beetles[idx];
        let aside_x = b.x + bh.patrol_dx / plen * 4.2;
        let aside_z = b.z + bh.patrol_dz / plen * 4.2;
        p.hero.teleport_to_xyz(aside_x, terrain(aside_x, aside_z) + 0.1, aside_z);
        p.wait(0.8);
        assert!(
            p.enc().beetles[idx].flip > 0.90,
            "Stunned beetle must flip belly-up (flip={:.2})",
            p.enc().beetles[idx].flip
        );
        println!("6B-1 Stomp stun -> belly-up flip={:.2}, stun_left={:.2}s", p.enc().beetles[idx].flip, p.enc().beetles[idx].stun_timer);

        // Wait until 4.5s stun expires + ~0.35s flip back upright -> must resume Chase!
        p.wait(4.15);
        assert_eq!(
            p.enc().beetles[idx].mode,
            BeetleMode::Chase,
            "After 4.5s stun, beetle must flip upright and resume chasing Hero (got {:?}, flip={:.2})",
            p.enc().beetles[idx].mode,
            p.enc().beetles[idx].flip
        );
        assert!(p.enc().beetles[idx].flip < 0.15, "Recovered beetle must be upright");
        println!("6B-2 Recovered after ~4.5s -> mode={:?}, flip={:.2}", p.enc().beetles[idx].mode, p.enc().beetles[idx].flip);
    }

    // 6C. Upward Jump Headbutt ("往上顶") from beside/below ALSO stuns chasing beetle belly-up!
    {
        let idx = east_indices[1];
        let bh = ws.beetles[idx];
        let plen = bh.patrol_dx.hypot(bh.patrol_dz).max(0.01);
        let mut p = spawn_beside_beetle(idx, 3.0);
        p.wait(0.15);
        assert_eq!(p.enc().beetles[idx].mode, BeetleMode::Chase);
        let b = p.enc().beetles[idx];
        // Jump UP right beside/underneath the beetle (`vy > 0`, rising)!
        let hx = b.x + bh.patrol_dx / plen * 0.65;
        let hz = b.z + bh.patrol_dz / plen * 0.65;
        p.hero.teleport_to_xyz(hx, terrain(hx, hz) + 0.08, hz);
        p.hero.height = 0.08;
        p.hero.vy = 5.8;
        p.frame(Some((b.x, b.z)), false);
        assert_eq!(
            p.enc().beetles[idx].mode,
            BeetleMode::ShellIdle,
            "Upward jump headbutt must stun beetle into ShellIdle"
        );
        // Touching stunned shell after cooldown kicks it into ShellSliding safely!
        p.wait(0.45);
        let b = p.enc().beetles[idx];
        let kx = b.x + bh.patrol_dx / plen * 0.55;
        let kz = b.z + bh.patrol_dz / plen * 0.55;
        p.hero.teleport_to_xyz(kx, terrain(kx, kz) + 0.05, kz);
        p.frame(Some((b.x, b.z)), false);
        assert_eq!(
            p.enc().beetles[idx].mode,
            BeetleMode::ShellSliding,
            "Touching stunned shell must kick it safely"
        );
        assert!(p.enc().grabbed_by.is_none(), "Stunned/kicked shell must never grab Hero");
        println!("6C Upward jump headbutt -> stunned & kicked safely (mode={:?})", p.enc().beetles[idx].mode);
    }

    // 6D. Grounded Hero fails to bump chasing beetle -> Grabbed, hoisted, physically carried back along trail (ZERO fog transition!)
    {
        let idx = east_indices[0];
        let mut p = spawn_beside_beetle(idx, 3.0);
        let start_pos = (p.hero.x, p.hero.z);
        // Stand completely still on the ground and let the beetle chase, grab, and carry Hero back!
        let mut saw_carrying = false;
        let mut saw_hoisted = false;
        let mut saw_cloud_return = false;
        for _ in 0..320 {
            p.frame(None, false);
            if p.enc().beetles[idx].mode == BeetleMode::Carrying {
                saw_carrying = true;
                if p.hero.height >= 0.50 {
                    saw_hoisted = true;
                }
            }
            if p.story.crossing.holds() {
                saw_cloud_return = true;
            }
            if saw_carrying && p.enc().grabbed_by.is_none() {
                break;
            }
        }
        let landed = (p.hero.x, p.hero.z);
        let moved_to_checkpoint = (landed.0 - start_pos.0).hypot(landed.1 - start_pos.1) > 8.0;
        println!(
            "6D Grab-carry (fog-free): saw_carrying={saw_carrying}, saw_hoisted={saw_hoisted}, saw_cloud_return={saw_cloud_return}, start=({:.1},{:.1}) -> drop=({:.1},{:.1})",
            start_pos.0, start_pos.1, landed.0, landed.1
        );
        assert!(saw_carrying && saw_hoisted, "Beetle must visibly hoist and carry Hero off");
        assert!(!saw_cloud_return, "Beetle carry-back must NEVER trigger fog/cloud curtain transition!");
        assert!(moved_to_checkpoint, "Beetle must physically carry Hero back to the local segment start");
        assert!(p.enc().grabbed_by.is_none() && p.enc().grab_grace > 0.0, "After drop-off Hero must be free with brief grace");
    }
}
