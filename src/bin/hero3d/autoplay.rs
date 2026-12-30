//! Live Chapter 1 full-auto 100% playthrough driver (`--autoplay`).
//!
//! Emits genuine `ActionInput` frame by frame so the real rendered desktop window visibly plays
//! through every single puzzle, beetle encounter, 15/15 water sprites, 5/5 stone lanterns, map
//! fast travel, Water Spirit Mother awakening, North Water Curtain, and Upper Spring Pool finale.
use super::{
    encounters::{BeetleMode, Encounters, FragilePhase, PineconeMode, ToadPhase},
    input::ActionInput,
    scene::{terrain, SANCTUARY_POOL, UPPER_POOL_X, UPPER_POOL_Z},
    sim::{Form, Hero},
    story::Story,
    works,
    world_spec::{
        nav::walk_route,
        valley_paths::{BOWL_CENTER, CHASE_LOOPS, STAIRS},
        world_spec, BeetleKind,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitOpening,
    LightHubLantern,
    HubBudApproach,
    HubBudPush,
    HubSpriteCollect,
    ExitPool,
    WestEastDock,
    WestRideRaft0,
    WestIsland,
    WestBackToReef,
    WestRideRaft1,
    WestToRingStart,
    WestJumpRingStart,
    WestRingsRun,
    WestRingsCollect,
    WestBackToBridgeFoot,
    WestCrossBridgeMid,
    WestCrossBridgeEast,
    WestLightLantern3,
    WestBoulderApproach,
    WestBoulderDetour,
    WestBoulderLever,
    WestBoulderWaitBramble,
    WestBoulderCollect,
    WestWheelDebris,
    WestWheelSluice,
    WestWheelWaitDock,
    WestWheelClimb,
    FastTravelHubFromWest,
    NwCourtApproach,
    NwBreakWall,
    NwChaseRun,
    NwChaseCollect,
    NwBowlApproach,
    NwBreakCage,
    NwCageCollect,
    NwLightLantern4,
    NwSluiceOpen,
    NwSluiceWait,
    NwBudApproach,
    NwBudPush,
    NwBudCollect,
    NwMusicApproach,
    NwMusicStepCentre,
    NwMusicPlay,
    NwMusicCollect,
    FastTravelHubFromNw,
    EastFootApproach,
    EastClimbLayer(usize),
    EastL02LeverApproach,
    EastL02LeverWait,
    EastL02BudApproach,
    EastL02BudPush,
    EastL02BudBounce,
    EastKickShortcutLog(usize),
    EastSprite10,
    EastBackToLayer(usize),
    EastSprite12,
    EastLightLantern1,
    EastSprite11,
    EastSlalomStart,
    EastSlalomRun,
    EastSprite13,
    EastLog2Motes,
    EastLightLantern2,
    EastSprite14,
    FastTravelHubFromSummit,
    SwitchToWater,
    NorthSprite15,
    NorthBackToStairs,
    NorthUpperPool,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EastTarget {
    StoneGate(usize),
    FragilePillar(usize),
    Pinecone(usize),
    WindToad(usize),
    BeetleStomp(usize),
    BeetleKick(usize),
}

pub struct Autoplay {
    stage: Stage,
    stage_secs: f32,
    route: Vec<(f32, f32)>,
    route_at: usize,
    route_goal: Option<(f32, f32)>,
    route_mask: u8,
    stuck_secs: f32,
    best_dist: f32,
    hop_ticks: u8,
    bud_lead: Option<(f32, f32)>,
    bud_waited: f32,
    shell_plan: Option<f32>,
    shell_runs: bool,
    chase_stage: u8,
    chase_traveling: bool,
    music_step_back: bool,
    map_cd: f32,
    thrown: bool,
    dock_tick: u8,
    ring_cached: usize,
    slalom_cached: usize,
    press_cd: f32,
    was_locked: bool,
    combat_target: Option<EastTarget>,
    combat_secs: f32,
    beetle_ignore_cd: [f32; 64],
    beetle_kick_cd: [f32; 64],
    pinecone_ignore_cd: [f32; 16],
    /// Seconds he has run after each pinecone in all: one that rolls round him just out of reach is not worth it.
    pinecone_chased: [f32; 16],
    toad_ignore_cd: [f32; 16],
    pillar_ignore_cd: [f32; 16],
    log_wait_secs: f32,
}

impl Autoplay {
    pub fn new() -> Self {
        println!("[autoplay] Chapter 1 full 15/15 autopilot started (press any key to take control; stop moving 4s to auto-resume)");
        Self {
            stage: Stage::WaitOpening,
            stage_secs: 0.0,
            route: Vec::new(),
            route_at: 0,
            route_goal: None,
            route_mask: 0xFF,
            stuck_secs: 0.0,
            best_dist: f32::INFINITY,
            hop_ticks: 0,
            bud_lead: None,
            bud_waited: 0.0,
            shell_plan: None,
            shell_runs: false,
            chase_stage: 0,
            chase_traveling: true,
            music_step_back: false,
            map_cd: 0.0,
            thrown: false,
            dock_tick: 0,
            ring_cached: usize::MAX,
            slalom_cached: usize::MAX,
            press_cd: 0.0,
            was_locked: false,
            combat_target: None,
            combat_secs: 0.0,
            beetle_ignore_cd: [0.0; 64],
            beetle_kick_cd: [0.0; 64],
            pinecone_ignore_cd: [0.0; 16],
            pinecone_chased: [0.0; 16],
            toad_ignore_cd: [0.0; 16],
            pillar_ignore_cd: [0.0; 16],
            log_wait_secs: 0.0,
        }
    }

    /// Infer the right next `Stage` from live game progress so autopilot can resume seamlessly
    /// after the player takes over manually or when starting from a mid-chapter preset.
    pub fn sync_stage(&mut self, hero: &Hero, story: &Story) {
        let ws = world_spec();
        let enc = &story.encounters;
        let sole = Self::sole(hero);
        let next = if !story.opening_done {
            Stage::WaitOpening
        } else if !story.lanterns_lit[0] {
            Stage::LightHubLantern
        } else if !enc.sprites[0].rescued {
            if enc.bud_bloomed[0] {
                Stage::HubSpriteCollect
            } else {
                Stage::HubBudApproach
            }
        } else if !enc.sprites[1].rescued {
            if hero.x < -60.0 {
                Stage::WestIsland
            } else {
                Stage::WestEastDock
            }
        } else if !enc.sprites[4].rescued {
            if enc.west_rings_completed {
                Stage::WestRingsCollect
            } else if enc.west_rings_active {
                Stage::WestRingsRun
            } else if hero.x > -80.0 {
                Stage::WestBackToReef
            } else {
                Stage::WestToRingStart
            }
        } else if !enc.west_bramble_broken {
            if hero.x < -118.0 && hero.z < -20.0 && sole > 9.5 {
                Stage::WestBoulderApproach
            } else {
                Stage::WestBackToBridgeFoot
            }
        } else if !story.lanterns_lit[3] {
            if hero.x < -118.0 && hero.z < -20.0 && sole > 9.5 {
                Stage::WestLightLantern3
            } else {
                Stage::WestBackToBridgeFoot
            }
        } else if !enc.sprites[2].rescued {
            Stage::WestBoulderCollect
        } else if !enc.sprites[3].rescued {
            if !enc.west_wheel_debris_cleared {
                Stage::WestWheelDebris
            } else if !enc.west_sluice_opened {
                Stage::WestWheelSluice
            } else {
                Stage::WestWheelWaitDock
            }
        } else if !enc.sprites[5].rescued
            || !enc.sprites[6].rescued
            || !enc.sprites[7].rescued
            || !enc.sprites[8].rescued
            || !story.lanterns_lit[4]
        {
            if hero.x < -30.0 && hero.z > -25.0 {
                Stage::FastTravelHubFromWest
            } else if !enc.nw_wall_broken && hero.z > -45.0 {
                Stage::NwCourtApproach
            } else if !enc.sprites[6].rescued {
                if enc.nw_chase_stage >= 3 {
                    Stage::NwChaseCollect
                } else {
                    Stage::NwChaseRun
                }
            } else if !enc.sprites[5].rescued {
                if enc.nw_cage_broken {
                    Stage::NwCageCollect
                } else if Self::dist2d(hero, BOWL_CENTER) < 12.0 {
                    Stage::NwBreakCage
                } else {
                    Stage::NwBowlApproach
                }
            } else if !story.lanterns_lit[4] {
                Stage::NwLightLantern4
            } else if !enc.sprites[7].rescued {
                if !enc.nw_sluice_opened {
                    Stage::NwSluiceOpen
                } else if !enc.nw_basin_filled {
                    Stage::NwSluiceWait
                } else if enc.bud_bloomed[1] {
                    Stage::NwBudCollect
                } else {
                    Stage::NwBudApproach
                }
            } else if enc.nw_music_completed {
                Stage::NwMusicCollect
            } else {
                Stage::NwMusicApproach
            }
        } else if !enc.sprites[9].rescued
            || !enc.sprites[10].rescued
            || !enc.sprites[11].rescued
            || !enc.sprites[12].rescued
            || !enc.sprites[13].rescued
            || !story.lanterns_lit[1]
            || !story.lanterns_lit[2]
        {
            if hero.x < 28.0 {
                if hero.x > 16.0 && hero.z.abs() < 16.0 {
                    Stage::EastFootApproach
                } else if Self::dist2d(hero, (0.0, 4.0)) > 26.0 && story.can_open_map() {
                    Stage::FastTravelHubFromNw
                } else {
                    Stage::EastFootApproach
                }
            } else {
                // Resume right at the nearest East Mountain climb layer!
                let mut best = 0usize;
                let mut best_d = f32::INFINITY;
                for (i, l) in ws.mountain_layers.iter().enumerate() {
                    let d = Self::dist2d(hero, (l.start[0], l.start[2])) + (sole - l.start[1]).abs() * 3.0;
                    if d < best_d {
                        best_d = d;
                        best = i;
                    }
                }
                if best == 1 && !enc.east_wedge_flipped {
                    Stage::EastL02LeverApproach
                } else if best == 1 && !enc.bud_bloomed[2] {
                    Stage::EastL02BudApproach
                } else {
                    Stage::EastClimbLayer(best)
                }
            }
        } else if hero.x > 25.0 || Self::dist2d(hero, (0.0, -25.0)) > 48.0 {
            Stage::FastTravelHubFromSummit
        } else if hero.form != Form::Water {
            Stage::SwitchToWater
        } else if !enc.sprites[14].rescued {
            Stage::NorthSprite15
        } else if !story.chapter_cleared {
            Stage::NorthUpperPool
        } else {
            Stage::Done
        };
        self.clear_route();
        self.stage = next;
        println!(
            "[autoplay] synced to {:?} | sprites={}/15 lanterns={}/5 pos=({:.1},{:.1})",
            self.stage,
            enc.rescued_count(),
            story.lit_count(),
            hero.x,
            hero.z
        );
    }

    #[cfg(test)]
    pub fn is_done(&self) -> bool {
        self.stage == Stage::Done
    }

    fn set_stage(&mut self, next: Stage, hero: &Hero, story: &Story) {
        if self.stage != next {
            println!(
                "[autoplay] {:?} -> {:?} | sprites={}/15 lanterns={}/5 pos=({:.1},{:.1})",
                self.stage,
                next,
                story.encounters.rescued_count(),
                story.lit_count(),
                hero.x,
                hero.z
            );
            self.stage = next;
            self.stage_secs = 0.0;
            self.clear_route();
            self.hop_ticks = 0;
            self.bud_lead = None;
            self.bud_waited = 0.0;
            self.shell_plan = None;
            self.shell_runs = false;
            self.thrown = false;
            self.dock_tick = 0;
            self.ring_cached = usize::MAX;
            self.slalom_cached = usize::MAX;
            self.music_step_back = false;
            self.map_cd = 0.0;
            self.combat_target = None;
            self.combat_secs = 0.0;
            self.log_wait_secs = 0.0;
        }
    }

    fn clear_route(&mut self) {
        self.route.clear();
        self.route_at = 0;
        self.route_goal = None;
        self.stuck_secs = 0.0;
        self.best_dist = f32::INFINITY;
    }

    fn steer(hero: &Hero, goal: (f32, f32), jump: bool) -> ActionInput {
        let (dx, dz) = (goal.0 - hero.x, goal.1 - hero.z);
        let d = dx.hypot(dz).max(0.001);
        ActionInput {
            move_x: dx / d,
            move_y: dz / d,
            jump_pressed: jump,
            ..Default::default()
        }
    }

    fn sole(hero: &Hero) -> f32 {
        hero.floor() + hero.height
    }

    fn dist2d(hero: &Hero, p: (f32, f32)) -> f32 {
        (hero.x - p.0).hypot(hero.z - p.1)
    }

    fn nearby_beetle_threat(hero: &Hero, enc: &Encounters, within: f32) -> bool {
        let sole = Self::sole(hero);
        enc.beetles.iter().any(|b| {
            matches!(b.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning)
                && (hero.x - b.x).hypot(hero.z - b.z) < within
                && (sole - terrain(b.x, b.z)).abs() < 2.2
        })
    }

    /// Steer along cached A* route toward `goal`, jumping over chasing beetles or steep banks.
    fn steer_route(&mut self, hero: &Hero, story: &Story, goal: (f32, f32), reach: f32, dt: f32) -> ActionInput {
        let need_plan = self.route.is_empty()
            || self.route_goal != Some(goal)
            || self.route_mask != hero.unlocked_platforms;
        if need_plan {
            self.route = walk_route((hero.x, hero.z), goal, hero.unlocked_platforms, reach).unwrap_or_default();
            self.route_at = 0;
            self.route_goal = Some(goal);
            self.route_mask = hero.unlocked_platforms;
            self.stuck_secs = 0.0;
            self.best_dist = f32::INFINITY;
        }
        while self.route_at + 1 < self.route.len() && Self::dist2d(hero, self.route[self.route_at]) < 0.50 {
            self.route_at += 1;
            self.best_dist = f32::INFINITY;
            self.stuck_secs = 0.0;
        }
        let target = if self.route_at < self.route.len() {
            self.route[self.route_at]
        } else {
            goal
        };
        let d = Self::dist2d(hero, target);
        if d < self.best_dist - 0.02 {
            self.best_dist = d;
            self.stuck_secs = 0.0;
        } else {
            self.stuck_secs += dt;
        }
        if self.stuck_secs > 2.2 {
            self.clear_route();
        }
        let threat = Self::nearby_beetle_threat(hero, &story.encounters, 2.7);
        let airborne = hero.height > 0.05;
        let mut jump = threat && !airborne;
        if self.stuck_secs > 0.55 && (!airborne || (hero.vy < 0.8 && self.stuck_secs > 0.82)) {
            jump = true;
            if airborne {
                self.stuck_secs = 0.0;
            }
        }
        Self::steer(hero, target, jump)
    }

    fn steer_direct(&mut self, hero: &Hero, story: &Story, goal: (f32, f32), dt: f32) -> ActionInput {
        let d = Self::dist2d(hero, goal);
        if d < self.best_dist - 0.02 {
            self.best_dist = d;
            self.stuck_secs = 0.0;
        } else {
            self.stuck_secs += dt;
        }
        let threat = Self::nearby_beetle_threat(hero, &story.encounters, 2.7);
        let airborne = hero.height > 0.05;
        let mut jump = threat && !airborne;
        if self.stuck_secs > 0.5 && (!airborne || (hero.vy < 0.8 && self.stuck_secs > 0.75)) {
            jump = true;
            if airborne {
                self.stuck_secs = 0.0;
            }
        }
        Self::steer(hero, goal, jump)
    }

    fn steer_fast_travel(&mut self, story: &Story, target: usize, dt: f32) -> ActionInput {
        self.map_cd = (self.map_cd - dt).max(0.0);
        if !story.fast_travel_open {
            if self.map_cd <= 0.0 && story.can_open_map() {
                self.map_cd = 0.25;
                return ActionInput {
                    map_pressed: true,
                    ..Default::default()
                };
            }
            return ActionInput::default();
        }
        if story.fast_travel_cursor == target {
            if story.can_travel() {
                return ActionInput {
                    interact_pressed: true,
                    ..Default::default()
                };
            }
            // Already standing at target lantern; close map.
            return ActionInput {
                map_pressed: true,
                ..Default::default()
            };
        }
        if self.map_cd <= 0.0 {
            let ws = world_spec();
            let cur = ws.lanterns[story.fast_travel_cursor];
            let dst = ws.lanterns[target];
            let (dx, dz) = (dst.x - cur.x, dst.z - cur.z);
            let len = dx.hypot(dz).max(0.001);
            self.map_cd = 0.34;
            return ActionInput {
                move_x: dx / len,
                move_y: dz / len,
                ..Default::default()
            };
        }
        ActionInput::default()
    }

    fn steer_push_bud(&mut self, hero: &Hero, story: &Story, i: usize, goal: (f32, f32), dt: f32) -> ActionInput {
        let bud = story.encounters.burr_buds[i];
        if bud.in_flight {
            self.bud_lead = None;
            self.bud_waited = 0.0;
            return ActionInput::default();
        }
        self.bud_waited += dt;
        let (gx, gz) = *self.bud_lead.get_or_insert_with(|| {
            let way = walk_route((bud.x, bud.z), goal, hero.unlocked_platforms, 1.6).unwrap_or_default();
            if way.len() <= 12 { goal } else { way[9] }
        });
        let (dx, dz) = (gx - bud.x, gz - bud.z);
        let d = dx.hypot(dz).max(0.01);
        let (dx, dz) = (dx / d, dz / d);
        let (hx, hz) = (hero.x - bud.x, hero.z - bud.z);
        let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
        let aim = if self.bud_waited > 6.0 || (along < -0.6 && side.abs() < 0.35) {
            (bud.x, bud.z)
        } else if along < 0.4 {
            (bud.x - dx * 1.7, bud.z - dz * 1.7)
        } else {
            let beside = |s: f32| (bud.x - dz * s - dx * 0.4, bud.z + dx * s - dz * 0.4);
            let tight = |p: (f32, f32)| world_spec().playable_corridor_clearance(p.0, p.1, 0);
            let (left, right) = (beside(1.7), beside(-1.7));
            if tight(left) < tight(right) { left } else { right }
        };
        Self::steer(hero, aim, false)
    }

    fn steer_shell(&mut self, hero: &Hero, story: &Story, arena: u8, want_wall: bool, dt: f32) -> ActionInput {
        let Some(idx) = story.encounters.beetles.iter().position(|b| b.arena_id == arena) else {
            return ActionInput::default();
        };
        let b = story.encounters.beetles[idx];
        // If another active beetle (e.g. second bowl beetle) closes in, jump-bump it first!
        let other_threat = story.encounters.beetles.iter().enumerate().any(|(i, ob)| {
            i != idx
                && matches!(ob.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning)
                && (hero.x - ob.x).hypot(hero.z - ob.z) < 2.6
        });
        if other_threat && hero.height < 0.05 {
            if let Some((_, ob)) = story
                .encounters
                .beetles
                .iter()
                .enumerate()
                .find(|&(i, ob)| i != idx && matches!(ob.mode, BeetleMode::Patrol | BeetleMode::Chase))
            {
                return Self::steer(hero, (ob.x, ob.z), true);
            }
        }
        match b.mode {
            BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning => {
                self.shell_plan = None;
                self.shell_runs = false;
                self.stuck_secs = 0.0;
                let near = Self::dist2d(hero, (b.x, b.z));
                Self::steer(hero, (b.x, b.z), near < 2.6 && hero.height < 0.01)
            }
            BeetleMode::ShellIdle => {
                if hero.vx.hypot(hero.vz) < 0.45 {
                    self.stuck_secs += dt;
                } else {
                    self.stuck_secs = 0.0;
                }
                let (dz, dx) = self
                    .shell_plan
                    .get_or_insert_with(|| {
                        solve_shell_angle(arena, (b.x, b.z), want_wall, story.encounters.nw_chimes_rung)
                    })
                    .sin_cos();
                let (hx, hz) = (hero.x - b.x, hero.z - b.z);
                let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
                self.shell_runs = self.stuck_secs > 1.2
                    || (side.abs() < if self.shell_runs { 0.25 } else { 0.06 }
                        && along < if self.shell_runs { 0.0 } else { -1.2 });
                let mut goal = if self.shell_runs {
                    (b.x, b.z)
                } else if along < 0.4 {
                    (b.x - dx * 2.1, b.z - dz * 2.1)
                } else {
                    let s = if side >= 0.0 { 2.1 } else { -2.1 };
                    (b.x - dz * s, b.z + dx * s)
                };
                if arena == 1 && !self.shell_runs {
                    // Keep the lineup spot inside the sunken bowl rim so Hero never pushes into the wall.
                    let (rx, rz) = (goal.0 - BOWL_CENTER.0, goal.1 - BOWL_CENTER.1);
                    let r = rx.hypot(rz);
                    if r > 9.8 {
                        goal = (BOWL_CENTER.0 + rx / r * 9.8, BOWL_CENTER.1 + rz / r * 9.8);
                    }
                    // If stuck against the stone cage, sidestep back toward bowl center briefly.
                    if self.stuck_secs > 0.7 && Self::dist2d(hero, world_spec().nw_cage_pos) < 3.0 {
                        goal = BOWL_CENTER;
                    }
                }
                Self::steer(hero, goal, false)
            }
            BeetleMode::ShellSliding => {
                self.shell_plan = None;
                self.shell_runs = false;
                self.stuck_secs = 0.0;
                ActionInput::default()
            }
            BeetleMode::Carrying => ActionInput::default(),
        }
    }

    fn tick_combat_cooldowns(&mut self, dt: f32) {
        for cd in &mut self.beetle_ignore_cd {
            *cd = (*cd - dt).max(0.0);
        }
        for cd in &mut self.beetle_kick_cd {
            *cd = (*cd - dt).max(0.0);
        }
        for cd in &mut self.pinecone_ignore_cd {
            *cd = (*cd - dt).max(0.0);
        }
        for cd in &mut self.toad_ignore_cd {
            *cd = (*cd - dt).max(0.0);
        }
        for cd in &mut self.pillar_ignore_cd {
            *cd = (*cd - dt).max(0.0);
        }
    }

    fn set_combat_target(&mut self, target: EastTarget, dt: f32) -> f32 {
        if self.combat_target == Some(target) {
            self.combat_secs += dt;
        } else {
            self.combat_target = Some(target);
            self.combat_secs = dt;
        }
        self.combat_secs
    }

    /// Active East Mountain combat AI: stomps Spiky Pinecone Rollers, vaults & squashes Wind-Puff Moss
    /// Toads into updrafts, jump-stomps Mossy / Fungus-Back / Frost-Charger beetles, and lines up
    /// stunned beetle shells to smash rock/ice piles or trigger shell-bowling chains.
    fn steer_east_combat(
        &mut self,
        hero: &Hero,
        story: &Story,
        ahead: (f32, f32),
        dt: f32,
    ) -> Option<ActionInput> {
        let enc = &story.encounters;
        let sole = Self::sole(hero);
        let airborne = hero.height > 0.05;

        // 0. Closed East Stone Gate directly ahead: flip & kick the patrolling beetle right into the stone door!
        let best_gate = enc
            .east_stone_gates
            .iter()
            .enumerate()
            .filter(|&(_, g)| !g.smashed && (sole - g.y).abs() < 4.4 && Self::dist2d(hero, (g.x, g.z)) < 14.5)
            .min_by(|a, b| Self::dist2d(hero, (a.1.x, a.1.z)).total_cmp(&Self::dist2d(hero, (b.1.x, b.1.z))));
        if let Some((gi, g)) = best_gate {
            let gate_beetle = enc
                .beetles
                .iter()
                .enumerate()
                .filter(|&(_, b)| {
                    b.arena_id == 3
                        && b.mode != BeetleMode::Carrying
                        && (terrain(b.x, b.z) - g.y).abs() < 4.5
                        && (b.x - g.x).hypot(b.z - g.z) < 18.0
                })
                .min_by(|a, b| (a.1.x - g.x).hypot(a.1.z - g.z).total_cmp(&(b.1.x - g.x).hypot(b.1.z - g.z)));
            if let Some((_, b)) = gate_beetle {
                let secs = self.set_combat_target(EastTarget::StoneGate(gi), dt);
                match b.mode {
                    BeetleMode::ShellSliding => {
                        return Some(ActionInput::default());
                    }
                    BeetleMode::ShellIdle => {
                        let (dx, dz) = (g.x - b.x, g.z - b.z);
                        let d = dx.hypot(dz).max(0.01);
                        let (dx, dz) = (dx / d, dz / d);
                        let (hx, hz) = (hero.x - b.x, hero.z - b.z);
                        let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
                        let ready = b.cooldown <= 0.0
                            && (secs > 3.5 || (along < -0.45 && side.abs() < 0.34));
                        let aim = if ready {
                            (b.x, b.z)
                        } else if along < 0.35 {
                            (b.x - dx * 1.45, b.z - dz * 1.45)
                        } else {
                            let s = if side >= 0.0 { 1.45 } else { -1.45 };
                            (b.x - dz * s, b.z + dx * s)
                        };
                        return Some(Self::steer(hero, aim, false));
                    }
                    BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning => {
                        let d = Self::dist2d(hero, (b.x, b.z));
                        let jump_dist = if b.kind == BeetleKind::FrostCharger { 3.2 } else { 2.6 };
                        let jump = !airborne && d < jump_dist;
                        return Some(Self::steer(hero, (b.x, b.z), jump));
                    }
                    BeetleMode::Carrying => {}
                }
            }
        }

        // 0b. Crackable Mossy Stomp Pillars (#45): hop on top & bounce 3 times to crack open stamina motes!
        let best_pillar = enc
            .fragile_pillars
            .iter()
            .enumerate()
            .filter(|&(i, fp)| {
                fp.phase == FragilePhase::Intact
                    && (i >= self.pillar_ignore_cd.len() || self.pillar_ignore_cd[i] <= 0.0)
                    && (sole - fp.top_y).abs() < 2.2
                    && Self::dist2d(hero, (fp.x, fp.z)) < 5.0
            })
            .min_by(|a, b| Self::dist2d(hero, (a.1.x, a.1.z)).total_cmp(&Self::dist2d(hero, (b.1.x, b.1.z))));
        if let Some((pi, fp)) = best_pillar {
            let secs = self.set_combat_target(EastTarget::FragilePillar(pi), dt);
            if secs > 8.5 {
                if pi < self.pillar_ignore_cd.len() {
                    self.pillar_ignore_cd[pi] = 10.0;
                }
                self.combat_target = None;
            } else {
                let d = Self::dist2d(hero, (fp.x, fp.z));
                let on_top = d < 0.85 && (sole - fp.top()).abs() < 0.42;
                let jump = if on_top {
                    !airborne
                } else {
                    !airborne && d < 2.35 && sole < fp.top() - 0.12
                };
                if d < 0.20 && !airborne {
                    return Some(ActionInput { jump_pressed: true, ..Default::default() });
                }
                return Some(Self::steer(hero, (fp.x, fp.z), jump));
            }
        }

        // 1. Spiky Pinecone Rollers (#66): actively intercept & jump-stomp unrewarded rolling pinecones!
        let best_pinecone = enc
            .pinecones
            .iter()
            .enumerate()
            .filter(|&(i, pc)| {
                pc.mode == PineconeMode::Rolling
                    && !pc.rewarded
                    && (i >= self.pinecone_ignore_cd.len() || self.pinecone_ignore_cd[i] <= 0.0)
                    && (sole - pc.y).abs() < 2.2
                    && Self::dist2d(hero, (pc.x, pc.z)) < 6.5
            })
            .min_by(|a, b| Self::dist2d(hero, (a.1.x, a.1.z)).total_cmp(&Self::dist2d(hero, (b.1.x, b.1.z))));
        if let Some((pi, pc)) = best_pinecone {
            let secs = self.set_combat_target(EastTarget::Pinecone(pi), dt);
            let chased = self.pinecone_chased.get_mut(pi).map_or(0.0, |s| {
                *s += dt;
                *s
            });
            if secs > 3.8 || chased > 12.0 {
                if pi < self.pinecone_ignore_cd.len() {
                    self.pinecone_ignore_cd[pi] = if chased > 12.0 { 45.0 } else { 6.0 };
                    if chased > 12.0 {
                        self.pinecone_chased[pi] = 0.0;
                    }
                }
                self.combat_target = None;
            } else {
                let d = Self::dist2d(hero, (pc.x, pc.z));
                let lead = if airborne { 0.06 } else { 0.14 };
                let aim = (
                    pc.x + pc.yaw.cos() * pc.speed * lead,
                    pc.z + pc.yaw.sin() * pc.speed * lead,
                );
                let jump = !airborne && d < 2.95;
                return Some(Self::steer(hero, aim, jump));
            }
        }

        // 2. Wind-Puff Moss Toads (#67): vault over Blow gust & stomp unrewarded toads to open 3.2s updraft!
        let best_toad = enc
            .wind_toads
            .iter()
            .enumerate()
            .filter(|&(i, td)| {
                td.phase != ToadPhase::Squashed
                    && !td.rewarded
                    && (i >= self.toad_ignore_cd.len() || self.toad_ignore_cd[i] <= 0.0)
                    && (sole - td.y).abs() < 2.0
                    && Self::dist2d(hero, (td.x, td.z)) < 6.5
            })
            .min_by(|a, b| Self::dist2d(hero, (a.1.x, a.1.z)).total_cmp(&Self::dist2d(hero, (b.1.x, b.1.z))));
        if let Some((ti, td)) = best_toad {
            let secs = self.set_combat_target(EastTarget::WindToad(ti), dt);
            if secs > 4.2 {
                if ti < self.toad_ignore_cd.len() {
                    self.toad_ignore_cd[ti] = 8.0;
                }
                self.combat_target = None;
            } else {
                let d = Self::dist2d(hero, (td.x, td.z));
                let blowing = td.phase == ToadPhase::Blow;
                let jump = (!airborne && d < if blowing { 5.2 } else { 2.75 })
                    || (blowing && airborne && hero.vy < 1.2 && d > 1.1 && d < 3.6);
                return Some(Self::steer(hero, (td.x, td.z), jump));
            }
        }

        // Mark shells that just started sliding so we never re-engage them on wakeup.
        if let Some(EastTarget::BeetleKick(bi)) = self.combat_target {
            if enc.beetles.get(bi).is_some_and(|b| b.mode == BeetleMode::ShellSliding) {
                if bi < self.beetle_kick_cd.len() {
                    self.beetle_kick_cd[bi] = 10.0;
                }
                if bi < self.beetle_ignore_cd.len() {
                    self.beetle_ignore_cd[bi] = 10.0;
                }
                self.combat_target = None;
                self.combat_secs = 0.0;
            }
        }

        // 3. Stunned Beetle Shell Kick -> smash rock/ice piles or bowl into nearby enemies!
        let best_shell = enc
            .beetles
            .iter()
            .enumerate()
            .filter(|&(i, b)| {
                b.arena_id == 3
                    && b.mode == BeetleMode::ShellIdle
                    && b.stun_timer > 0.75
                    && (i >= self.beetle_kick_cd.len() || self.beetle_kick_cd[i] <= 0.0)
                    && (sole - terrain(b.x, b.z)).abs() < 1.9
                    && Self::dist2d(hero, (b.x, b.z)) < 5.2
            })
            .min_by(|a, b| Self::dist2d(hero, (a.1.x, a.1.z)).total_cmp(&Self::dist2d(hero, (b.1.x, b.1.z))));
        if let Some((bi, b)) = best_shell {
            let by = terrain(b.x, b.z);
            // Pick best bowling target: unsmashed rock/ice pile > another beetle > trail ahead.
            let pile_target = enc
                .east_smash_piles
                .iter()
                .filter(|p| !p.smashed && (p.x - b.x).hypot(p.z - b.z) < 22.0 && (p.y - by).abs() < 4.5)
                .min_by(|a, c| (a.x - b.x).hypot(a.z - b.z).total_cmp(&(c.x - b.x).hypot(c.z - b.z)))
                .map(|p| (p.x, p.z));
            let enemy_target = enc
                .beetles
                .iter()
                .enumerate()
                .filter(|&(j, ob)| {
                    j != bi
                        && ob.arena_id == 3
                        && matches!(ob.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning | BeetleMode::ShellIdle)
                        && (ob.x - b.x).hypot(ob.z - b.z) < 15.0
                        && (terrain(ob.x, ob.z) - by).abs() < 2.8
                })
                .min_by(|a, c| (a.1.x - b.x).hypot(a.1.z - b.z).total_cmp(&(c.1.x - b.x).hypot(c.1.z - b.z)))
                .map(|(_, ob)| (ob.x, ob.z));
            let target = pile_target.or(enemy_target).unwrap_or(ahead);

            let secs = self.set_combat_target(EastTarget::BeetleKick(bi), dt);
            if secs > 2.6 {
                if bi < self.beetle_kick_cd.len() {
                    self.beetle_kick_cd[bi] = 10.0;
                }
                if bi < self.beetle_ignore_cd.len() {
                    self.beetle_ignore_cd[bi] = 10.0;
                }
                self.combat_target = None;
            } else {
                let (dx, dz) = (target.0 - b.x, target.1 - b.z);
                let d = dx.hypot(dz).max(0.01);
                let (dx, dz) = (dx / d, dz / d);
                let (hx, hz) = (hero.x - b.x, hero.z - b.z);
                let (along, side) = (hx * dx + hz * dz, hx * -dz + hz * dx);
                let ready = b.cooldown <= 0.0
                    && (secs > 1.5 || (along < -0.45 && side.abs() < 0.35));
                let aim = if ready {
                    (b.x, b.z)
                } else if along < 0.35 {
                    (b.x - dx * 1.45, b.z - dz * 1.45)
                } else {
                    let s = if side >= 0.0 { 1.45 } else { -1.45 };
                    (b.x - dz * s, b.z + dx * s)
                };
                return Some(Self::steer(hero, aim, false));
            }
        }

        // 4. Upright East Beetles (Mossy, Fungus-Back, Frost-Charger): actively jump-stomp!
        let best_beetle = enc
            .beetles
            .iter()
            .enumerate()
            .filter(|&(i, b)| {
                b.arena_id == 3
                    && matches!(b.mode, BeetleMode::Patrol | BeetleMode::Chase | BeetleMode::Returning)
                    && (i >= self.beetle_ignore_cd.len() || self.beetle_ignore_cd[i] <= 0.0)
                    && (sole - terrain(b.x, b.z)).abs() < 1.85
                    && Self::dist2d(hero, (b.x, b.z)) < 5.0
            })
            .min_by(|a, b| Self::dist2d(hero, (a.1.x, a.1.z)).total_cmp(&Self::dist2d(hero, (b.1.x, b.1.z))));
        if let Some((bi, b)) = best_beetle {
            let secs = self.set_combat_target(EastTarget::BeetleStomp(bi), dt);
            if secs > 3.6 {
                if bi < self.beetle_ignore_cd.len() {
                    self.beetle_ignore_cd[bi] = 9.0;
                }
                self.combat_target = None;
            } else {
                let d = Self::dist2d(hero, (b.x, b.z));
                let jump_dist = if b.kind == BeetleKind::FrostCharger { 3.15 } else { 2.55 };
                let jump = !airborne && d < jump_dist;
                return Some(Self::steer(hero, (b.x, b.z), jump));
            }
        }

        self.combat_target = None;
        self.combat_secs = 0.0;
        None
    }

    fn steer_climb_layer(&mut self, hero: &Hero, story: &Story, layer_idx: usize, dt: f32) -> (bool, ActionInput) {
        let ws = world_spec();
        let layer = &ws.mountain_layers[layer_idx];
        let goal = (layer.end[0], layer.end[2]);
        let sole = Self::sole(hero);
        if Self::dist2d(hero, goal) <= 1.4 && (sole - layer.end[1]).abs() <= 1.8 {
            return (true, ActionInput::default());
        }
        if self.route.is_empty() || self.route_goal != Some(goal) {
            self.route = walk_route((hero.x, hero.z), goal, hero.unlocked_platforms, 1.0)
                .or_else(|| walk_route((layer.start[0], layer.start[2]), goal, hero.unlocked_platforms, 1.0))
                .unwrap_or_default();
            self.route_at = 0;
            self.route_goal = Some(goal);
            self.route_mask = hero.unlocked_platforms;
            self.stuck_secs = 0.0;
            self.best_dist = f32::INFINITY;
        }
        let airborne = hero.height > 0.05;
        self.thrown = hero.vy > 8.8 || (self.thrown && airborne);
        // Fast-forward route_at to the closest reachable waypoint ahead so combat detours or high bounces
        // never pull Hero backward onto a stunned pinecone or updraft toad.
        if self.route_at + 1 < self.route.len() {
            let look_end = (self.route_at + 14).min(self.route.len());
            let mut best_i = self.route_at;
            let mut best_d = Self::dist2d(hero, self.route[best_i]);
            for i in (self.route_at + 1)..look_end {
                let wp = self.route[i];
                if terrain(wp.0, wp.1) < sole + 1.0 {
                    let d = Self::dist2d(hero, wp);
                    if d + 0.15 < best_d {
                        best_d = d;
                        best_i = i;
                    }
                }
            }
            if best_i > self.route_at {
                self.route_at = best_i;
                self.best_dist = f32::INFINITY;
            }
        }
        while self.route_at + 1 < self.route.len()
            && Self::dist2d(hero, self.route[self.route_at]) < 0.95
            && terrain(self.route[self.route_at].0, self.route[self.route_at].1) < sole + 0.8
        {
            self.route_at += 1;
            self.best_dist = f32::INFINITY;
        }
        if self.route.is_empty() {
            return (false, Self::steer(hero, goal, false));
        }
        let cur_wp = self.route[self.route_at];
        let ahead = self.route[(self.route_at + 4).min(self.route.len() - 1)];
        let cliff = terrain(ahead.0, ahead.1) - sole > 1.6;
        let mushroom = ws
            .mushrooms
            .iter()
            .filter(|m| (m.y - sole).abs() < 2.6 && Self::dist2d(hero, (m.x, m.z)) < 8.5)
            .min_by(|a, b| Self::dist2d(hero, (a.x, a.z)).total_cmp(&Self::dist2d(hero, (b.x, b.z))));
        if let (Some(m), true, false) = (mushroom, cliff, self.thrown) {
            return (false, Self::steer(hero, (m.x, m.z), !airborne && Self::dist2d(hero, (m.x, m.z)) < 1.6));
        }
        if !self.thrown && !cliff {
            if let Some(combat_input) = self.steer_east_combat(hero, story, ahead, dt) {
                self.stuck_secs = 0.0;
                return (false, combat_input);
            }
        }
        let d = Self::dist2d(hero, cur_wp);
        if d < self.best_dist - 0.02 {
            self.best_dist = d;
            self.stuck_secs = 0.0;
        } else {
            self.stuck_secs += dt;
        }
        if self.stuck_secs > 3.0 {
            self.clear_route();
        }
        let threat = Self::nearby_beetle_threat(hero, &story.encounters, 2.7);
        let hop = (threat && !airborne)
            || (self.stuck_secs > 0.28 && (!airborne || (hero.vy < 1.0 && self.stuck_secs > 0.52)));
        if hop && airborne {
            self.stuck_secs = 0.0;
        }
        (false, Self::steer(hero, if self.thrown { ahead } else { cur_wp }, hop))
    }

    pub fn next_input(&mut self, hero: &Hero, story: &Story, dt: f32) -> ActionInput {
        self.press_cd = (self.press_cd - dt).max(0.0);
        self.stage_secs += dt;
        self.tick_combat_cooldowns(dt);
        let locked = story.is_input_locked();
        if self.was_locked && !locked {
            // Returning from cutscene/clouds/capture: refresh route from Hero's new spot.
            self.clear_route();
        }
        self.was_locked = locked;
        if locked && !story.fast_travel_open {
            return ActionInput::default();
        }

        let ws = world_spec();
        let enc = &story.encounters;
        let sole = Self::sole(hero);

        match self.stage {
            Stage::WaitOpening => {
                if story.opening_done {
                    self.set_stage(Stage::LightHubLantern, hero, story);
                }
                ActionInput::default()
            }
            Stage::LightHubLantern => {
                if story.lanterns_lit[0] {
                    self.set_stage(Stage::HubBudApproach, hero, story);
                    return ActionInput::default();
                }
                let l = ws.lanterns[0];
                if story.near_unlit_lantern == Some(0) && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, (l.x, l.z), 1.9, dt)
            }
            Stage::HubBudApproach => {
                if enc.sprites[0].rescued {
                    self.set_stage(Stage::ExitPool, hero, story);
                    return ActionInput::default();
                }
                let bud0 = ws.burr_buds[0];
                let spot = (bud0.x + 0.9, bud0.z + 0.8);
                if Self::dist2d(hero, spot) < 1.3 {
                    self.set_stage(Stage::HubBudPush, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, spot, 1.2, dt)
            }
            Stage::HubBudPush => {
                if enc.bud_bloomed[0] {
                    self.set_stage(Stage::HubSpriteCollect, hero, story);
                    return ActionInput::default();
                }
                self.steer_push_bud(hero, story, 0, SANCTUARY_POOL, dt)
            }
            Stage::HubSpriteCollect => {
                if enc.sprites[0].rescued {
                    self.set_stage(Stage::ExitPool, hero, story);
                    return ActionInput::default();
                }
                if !enc.is_sprite_unlocked(enc.sprites[0].condition) || enc.bud_moods[0].open < 1.0 {
                    return ActionInput::default();
                }
                let sp = enc.sprites[0];
                self.steer_direct(hero, story, (sp.x, sp.z), dt)
            }
            Stage::ExitPool => {
                if Self::dist2d(hero, SANCTUARY_POOL) >= 5.6 {
                    self.set_stage(Stage::WestEastDock, hero, story);
                    return ActionInput::default();
                }
                let jump = hero.height < 0.05 && self.hop_ticks == 0;
                self.hop_ticks = (self.hop_ticks + 1) % 35;
                Self::steer(hero, (-6.5, 4.5), jump)
            }
            Stage::WestEastDock => {
                let dock = (-45.2, 16.8);
                if Self::dist2d(hero, dock) < 1.2 {
                    self.set_stage(Stage::WestRideRaft0, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, dock, 1.0, dt)
            }
            Stage::WestRideRaft0 => {
                let reef = (-66.4, 22.2);
                if Self::dist2d(hero, reef) < 1.4 {
                    self.set_stage(Stage::WestIsland, hero, story);
                    return ActionInput::default();
                }
                let r = enc.rafts[0];
                let on_raft = (hero.x - r.x).abs() < 1.5 && (hero.z - r.z).abs() < 1.2;
                if on_raft {
                    if r.u > 0.94 {
                        Self::steer(hero, reef, false)
                    } else if Self::dist2d(hero, (r.x, r.z)) > 0.45 {
                        Self::steer(hero, (r.x, r.z), false)
                    } else {
                        ActionInput::default()
                    }
                } else if r.u < 0.06 {
                    Self::steer(hero, (r.x, r.z), false)
                } else {
                    let dock = (-45.2, 16.8);
                    if Self::dist2d(hero, dock) > 0.6 {
                        Self::steer(hero, dock, false)
                    } else {
                        ActionInput::default()
                    }
                }
            }
            Stage::WestIsland => {
                if enc.sprites[1].rescued {
                    self.set_stage(Stage::WestBackToReef, hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[1];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::WestBackToReef => {
                let reef = (-66.4, 22.2);
                if Self::dist2d(hero, reef) < 1.3 {
                    self.set_stage(Stage::WestRideRaft1, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, reef, 1.1, dt)
            }
            Stage::WestRideRaft1 => {
                let west_pier = (-89.4, 28.0);
                if Self::dist2d(hero, west_pier) < 1.5 {
                    self.set_stage(Stage::WestToRingStart, hero, story);
                    return ActionInput::default();
                }
                let r = enc.rafts[1];
                let on_raft = (hero.x - r.x).abs() < 1.5 && (hero.z - r.z).abs() < 1.2;
                if on_raft {
                    if r.u > 0.94 {
                        Self::steer(hero, west_pier, false)
                    } else if Self::dist2d(hero, (r.x, r.z)) > 0.45 {
                        Self::steer(hero, (r.x, r.z), false)
                    } else {
                        ActionInput::default()
                    }
                } else if r.u < 0.06 {
                    Self::steer(hero, (r.x, r.z), false)
                } else {
                    let reef = (-66.4, 22.2);
                    if Self::dist2d(hero, reef) > 0.6 {
                        Self::steer(hero, reef, false)
                    } else {
                        ActionInput::default()
                    }
                }
            }
            Stage::WestToRingStart => {
                if enc.sprites[4].rescued {
                    self.set_stage(Stage::WestBackToBridgeFoot, hero, story);
                    return ActionInput::default();
                }
                if enc.west_rings_completed {
                    self.set_stage(Stage::WestRingsCollect, hero, story);
                    return ActionInput::default();
                }
                if enc.west_rings_active {
                    self.set_stage(Stage::WestRingsRun, hero, story);
                    return ActionInput::default();
                }
                let start = (ws.west_ring_start.0, ws.west_ring_start.2);
                if Self::dist2d(hero, start) < 2.2 {
                    self.set_stage(Stage::WestJumpRingStart, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, start, 1.8, dt)
            }
            Stage::WestJumpRingStart => {
                if enc.west_rings_completed {
                    self.set_stage(Stage::WestRingsCollect, hero, story);
                    return ActionInput::default();
                }
                if enc.west_rings_active {
                    self.set_stage(Stage::WestRingsRun, hero, story);
                    return ActionInput::default();
                }
                let start = (ws.west_ring_start.0, ws.west_ring_start.2);
                let d = Self::dist2d(hero, start);
                Self::steer(hero, start, d < 1.9 && hero.height < 0.05)
            }
            Stage::WestRingsRun => {
                if enc.west_rings_completed {
                    self.set_stage(Stage::WestRingsCollect, hero, story);
                    return ActionInput::default();
                }
                if !enc.west_rings_active {
                    self.set_stage(Stage::WestToRingStart, hero, story);
                    return ActionInput::default();
                }
                let ridx = enc.west_rings_passed as usize;
                let (gx, _gy, gz) = enc.west_ring_world_pos(ridx.min(ws.west_rings.len() - 1));
                if ridx != self.ring_cached {
                    self.ring_cached = ridx;
                    self.route_at = 0;
                    self.route = walk_route((hero.x, hero.z), (gx, gz), hero.unlocked_platforms, 1.2).unwrap_or_default();
                }
                while self.route_at + 1 < self.route.len() && Self::dist2d(hero, self.route[self.route_at]) < 0.65 {
                    self.route_at += 1;
                }
                let d2 = Self::dist2d(hero, (gx, gz));
                let aim = if d2 > 2.6 && self.route_at < self.route.len() {
                    self.route[self.route_at]
                } else {
                    (gx, gz)
                };
                // Jump cleanly through every floating dewdrop garland!
                let jump = (d2 < 2.25 && hero.height < 0.05)
                    || (hero.vx.hypot(hero.vz) < 0.8 && hero.height < 0.05);
                Self::steer(hero, aim, jump)
            }
            Stage::WestRingsCollect => {
                if enc.sprites[4].rescued {
                    self.set_stage(Stage::WestBackToBridgeFoot, hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[4];
                self.steer_direct(hero, story, (sp.x, sp.z), dt)
            }
            Stage::WestBackToBridgeFoot => {
                if Self::dist2d(hero, (-148.0, -10.6)) < 1.6 {
                    self.set_stage(Stage::WestCrossBridgeMid, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, (-148.0, -10.6), 1.5, dt)
            }
            Stage::WestCrossBridgeMid => {
                if Self::dist2d(hero, (-134.0, -16.0)) < 2.0 {
                    self.set_stage(Stage::WestCrossBridgeEast, hero, story);
                    return ActionInput::default();
                }
                self.steer_direct(hero, story, (-134.0, -16.0), dt)
            }
            Stage::WestCrossBridgeEast => {
                if Self::dist2d(hero, (-120.2, -21.6)) < 2.0 {
                    let next = if enc.west_bramble_broken {
                        Stage::WestLightLantern3
                    } else {
                        Stage::WestBoulderApproach
                    };
                    self.set_stage(next, hero, story);
                    return ActionInput::default();
                }
                self.steer_direct(hero, story, (-120.2, -21.6), dt)
            }
            Stage::WestLightLantern3 => {
                if story.lanterns_lit[3] {
                    let next = if enc.sprites[2].rescued {
                        Stage::WestWheelDebris
                    } else {
                        Stage::WestBoulderCollect
                    };
                    self.set_stage(next, hero, story);
                    return ActionInput::default();
                }
                let l = ws.lanterns[3];
                if story.near_unlit_lantern == Some(3) && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, (l.x, l.z), 1.9, dt)
            }
            Stage::WestBoulderApproach => {
                if enc.west_bramble_broken {
                    let next = if story.lanterns_lit[3] {
                        Stage::WestBoulderCollect
                    } else {
                        Stage::WestLightLantern3
                    };
                    self.set_stage(next, hero, story);
                    return ActionInput::default();
                }
                if Self::dist2d(hero, (-166.4, -45.4)) < 1.6 {
                    self.set_stage(Stage::WestBoulderDetour, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, (-166.4, -45.4), 1.5, dt)
            }
            Stage::WestBoulderDetour => {
                let spot = (ws.west_boulder_start.0 - 2.6, ws.west_boulder_start.1 - 0.4);
                if Self::dist2d(hero, spot) < 0.9 {
                    self.set_stage(Stage::WestBoulderLever, hero, story);
                    return ActionInput::default();
                }
                self.steer_direct(hero, story, spot, dt)
            }
            Stage::WestBoulderLever => {
                if enc.west_wedge_flipped {
                    self.set_stage(Stage::WestBoulderWaitBramble, hero, story);
                    return ActionInput::default();
                }
                if enc.near_west_wedge && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_direct(hero, story, ws.west_wedge_pos, dt)
            }
            Stage::WestBoulderWaitBramble => {
                if enc.west_bramble_broken {
                    let next = if story.lanterns_lit[3] {
                        Stage::WestBoulderCollect
                    } else {
                        Stage::WestLightLantern3
                    };
                    self.set_stage(next, hero, story);
                }
                ActionInput::default()
            }
            Stage::WestBoulderCollect => {
                if enc.sprites[2].rescued {
                    self.set_stage(Stage::WestWheelDebris, hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[2];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::WestWheelDebris => {
                if enc.west_wheel_debris_cleared {
                    self.set_stage(Stage::WestWheelSluice, hero, story);
                    return ActionInput::default();
                }
                if enc.near_west_debris && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, ws.west_wheel_debris_pos, 1.9, dt)
            }
            Stage::WestWheelSluice => {
                if enc.west_sluice_opened {
                    self.set_stage(Stage::WestWheelWaitDock, hero, story);
                    return ActionInput::default();
                }
                if enc.near_west_sluice && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, ws.west_sluice_pos, 1.9, dt)
            }
            Stage::WestWheelWaitDock => {
                if (enc.unlocked_platforms & (1 << 3)) != 0 {
                    self.set_stage(Stage::WestWheelClimb, hero, story);
                }
                ActionInput::default()
            }
            Stage::WestWheelClimb => {
                if enc.sprites[3].rescued {
                    self.set_stage(Stage::FastTravelHubFromWest, hero, story);
                    return ActionInput::default();
                }
                let dock = works::dock_deck();
                let west_edge = (dock.x - 1.8, dock.z);
                if sole < 3.2 && Self::dist2d(hero, west_edge) > 1.3 {
                    self.dock_tick = 0;
                    return self.steer_route(hero, story, west_edge, 1.1, dt);
                }
                let target = if sole < 3.2 { (dock.x - 1.4, dock.z) } else { ws.west_drums };
                let jump = matches!(self.dock_tick, 0 | 18);
                self.dock_tick = (self.dock_tick + 1) % 55;
                Self::steer(hero, target, jump)
            }
            Stage::FastTravelHubFromWest => {
                let l0 = ws.lanterns[0];
                if !story.fast_travel_open && Self::dist2d(hero, (l0.x, l0.z)) < 5.0 {
                    self.set_stage(Stage::NwCourtApproach, hero, story);
                    return ActionInput::default();
                }
                self.steer_fast_travel(story, 0, dt)
            }
            Stage::NwCourtApproach => {
                if enc.nw_wall_broken {
                    self.set_stage(Stage::NwChaseRun, hero, story);
                    return ActionInput::default();
                }
                if Self::dist2d(hero, (-31.6, -30.6)) < 1.6 {
                    self.set_stage(Stage::NwBreakWall, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, (-31.6, -30.6), 1.5, dt)
            }
            Stage::NwBreakWall => {
                if enc.nw_wall_broken {
                    self.set_stage(Stage::NwChaseRun, hero, story);
                    return ActionInput::default();
                }
                self.steer_shell(hero, story, 0, true, dt)
            }
            Stage::NwChaseRun => {
                if enc.nw_chase_stage >= 3 {
                    self.set_stage(Stage::NwChaseCollect, hero, story);
                    return ActionInput::default();
                }
                let wisp = enc.nw_wisp;
                let bends = CHASE_LOOPS[wisp.stage as usize];
                if wisp.stage != self.chase_stage {
                    self.chase_stage = wisp.stage;
                    self.chase_traveling = true;
                    self.clear_route();
                }
                if self.chase_traveling {
                    if Self::dist2d(hero, bends[4]) < 1.3 {
                        self.chase_traveling = false;
                    } else {
                        return self.steer_route(hero, story, bends[4], 1.1, dt);
                    }
                }
                let goal = if Self::dist2d(hero, (wisp.x, wisp.z)) < 3.0 {
                    (wisp.x, wisp.z)
                } else {
                    round_loop(bends, (hero.x, hero.z), (wisp.x, wisp.z))
                };
                let dive = Self::dist2d(hero, (wisp.x, wisp.z)) < 3.2 && hero.height < 0.01;
                Self::steer(hero, goal, dive)
            }
            Stage::NwChaseCollect => {
                if enc.sprites[6].rescued {
                    self.set_stage(Stage::NwBowlApproach, hero, story);
                    return ActionInput::default();
                }
                let sp = enc.sprites[6];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::NwBowlApproach => {
                if enc.nw_cage_broken {
                    self.set_stage(Stage::NwCageCollect, hero, story);
                    return ActionInput::default();
                }
                let entry = (BOWL_CENTER.0 + 5.5, BOWL_CENTER.1 + 5.5);
                if Self::dist2d(hero, entry) < 1.8 {
                    self.set_stage(Stage::NwBreakCage, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, entry, 1.6, dt)
            }
            Stage::NwBreakCage => {
                if enc.nw_cage_broken {
                    self.set_stage(Stage::NwCageCollect, hero, story);
                    return ActionInput::default();
                }
                self.steer_shell(hero, story, 1, false, dt)
            }
            Stage::NwCageCollect => {
                if enc.sprites[5].rescued {
                    self.set_stage(Stage::NwLightLantern4, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, ws.nw_cage_pos, 1.3, dt)
            }
            Stage::NwLightLantern4 => {
                if story.lanterns_lit[4] {
                    self.set_stage(Stage::NwSluiceOpen, hero, story);
                    return ActionInput::default();
                }
                let l = ws.lanterns[4];
                if story.near_unlit_lantern == Some(4) && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, (l.x, l.z), 1.9, dt)
            }
            Stage::NwSluiceOpen => {
                if enc.nw_sluice_opened {
                    self.set_stage(Stage::NwSluiceWait, hero, story);
                    return ActionInput::default();
                }
                if enc.near_nw_sluice && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, ws.nw_sluice_pos, 2.0, dt)
            }
            Stage::NwSluiceWait => {
                if enc.nw_basin_filled {
                    self.set_stage(Stage::NwBudApproach, hero, story);
                }
                ActionInput::default()
            }
            Stage::NwBudApproach => {
                if enc.bud_bloomed[1] {
                    self.set_stage(Stage::NwBudCollect, hero, story);
                    return ActionInput::default();
                }
                let bud1 = ws.burr_buds[1];
                let spot = (bud1.x + 1.5, bud1.z);
                if Self::dist2d(hero, spot) < 1.5 {
                    self.set_stage(Stage::NwBudPush, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, spot, 1.3, dt)
            }
            Stage::NwBudPush => {
                if enc.bud_bloomed[1] {
                    self.set_stage(Stage::NwBudCollect, hero, story);
                    return ActionInput::default();
                }
                let bud1 = ws.burr_buds[1];
                let shroom = ws
                    .mushrooms
                    .iter()
                    .find(|m| m.layer == 0 && (m.x - bud1.x).hypot(m.z - bud1.z) < 16.0)
                    .unwrap();
                self.steer_push_bud(hero, story, 1, (shroom.x, shroom.z), dt)
            }
            Stage::NwBudCollect => {
                if enc.sprites[7].rescued {
                    self.set_stage(Stage::NwMusicApproach, hero, story);
                    return ActionInput::default();
                }
                if !enc.is_sprite_unlocked(enc.sprites[7].condition) || enc.bud_moods[1].open < 1.0 {
                    return ActionInput::default();
                }
                self.steer_route(hero, story, ws.nw_dry_basin_pos, 1.4, dt)
            }
            Stage::NwMusicApproach => {
                if enc.sprites[8].rescued {
                    self.set_stage(Stage::FastTravelHubFromNw, hero, story);
                    return ActionInput::default();
                }
                let centre = ws.nw_music_center;
                let spot = (centre.0, centre.1 + 3.0);
                if Self::dist2d(hero, spot) < 1.2 {
                    self.set_stage(Stage::NwMusicStepCentre, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, spot, 1.1, dt)
            }
            Stage::NwMusicStepCentre => {
                let centre = ws.nw_music_center;
                if enc.nw_music_demo.is_some() || Self::dist2d(hero, centre) < 0.85 {
                    self.set_stage(Stage::NwMusicPlay, hero, story);
                    return ActionInput::default();
                }
                self.steer_direct(hero, story, centre, dt)
            }
            Stage::NwMusicPlay => {
                if enc.nw_music_completed {
                    self.set_stage(Stage::NwMusicCollect, hero, story);
                    return ActionInput::default();
                }
                let centre = ws.nw_music_center;
                if enc.nw_music_demo.is_some() {
                    // Step clear of the 1.3m center demo trigger while listening so the melody never re-triggers in a loop!
                    if Self::dist2d(hero, centre) < 1.8 {
                        return Self::steer(hero, (centre.0, centre.1 + 2.4), false);
                    }
                    return ActionInput::default();
                }
                let tune: &[u8] = if enc.nw_music_round == 0 { &[0, 2, 4] } else { &[1, 3, 2, 4] };
                let pad_pos = ws.nw_music_pads[tune[enc.nw_music_step as usize] as usize];
                if self.music_step_back {
                    if Self::dist2d(hero, centre) < 2.2 {
                        self.music_step_back = false;
                    }
                    return Self::steer(hero, centre, false);
                }
                if Self::dist2d(hero, pad_pos) < 0.65 {
                    self.music_step_back = true;
                }
                Self::steer(hero, pad_pos, false)
            }
            Stage::NwMusicCollect => {
                if enc.sprites[8].rescued {
                    self.set_stage(Stage::FastTravelHubFromNw, hero, story);
                    return ActionInput::default();
                }
                if enc.nw_music_sink < 0.95 {
                    return ActionInput::default();
                }
                self.steer_direct(hero, story, ws.nw_music_center, dt)
            }
            Stage::FastTravelHubFromNw => {
                let l0 = ws.lanterns[0];
                if !story.fast_travel_open && Self::dist2d(hero, (l0.x, l0.z)) < 5.0 {
                    self.set_stage(Stage::EastFootApproach, hero, story);
                    return ActionInput::default();
                }
                self.steer_fast_travel(story, 0, dt)
            }
            Stage::EastFootApproach => {
                if Self::dist2d(hero, (34.0, 0.0)) < 1.6 {
                    self.set_stage(Stage::EastClimbLayer(0), hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, (34.0, 0.0), 1.5, dt)
            }
            Stage::EastClimbLayer(idx) => {
                if idx == 1 && !enc.east_wedge_flipped {
                    self.set_stage(Stage::EastL02LeverApproach, hero, story);
                    return ActionInput::default();
                }
                if idx == 1 && !enc.bud_bloomed[2] {
                    self.set_stage(Stage::EastL02BudApproach, hero, story);
                    return ActionInput::default();
                }
                if idx == 14 && !enc.east_slalom_completed {
                    self.set_stage(Stage::EastSlalomStart, hero, story);
                    return ActionInput::default();
                }
                let (done, input) = self.steer_climb_layer(hero, story, idx, dt);
                if done {
                    let next = match idx {
                        6 => Stage::EastSprite12,
                        7 => Stage::EastKickShortcutLog(0),
                        10 => Stage::EastLightLantern1,
                        14 => Stage::EastSprite13,
                        15 => Stage::EastKickShortcutLog(2),
                        21 => Stage::EastLightLantern2,
                        k => Stage::EastClimbLayer(k + 1),
                    };
                    self.set_stage(next, hero, story);
                    return ActionInput::default();
                }
                input
            }
            Stage::EastL02LeverApproach => {
                if enc.east_wedge_flipped {
                    self.set_stage(Stage::EastL02LeverWait, hero, story);
                    return ActionInput::default();
                }
                if self.stage_secs > 18.0 {
                    self.set_stage(Stage::EastL02BudApproach, hero, story);
                    return ActionInput::default();
                }
                if enc.near_east_wedge && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                // Fight any beetles on the way up to the L02 seesaw lever, then pull it!
                if Self::dist2d(hero, ws.east_wedge_pos) > 3.2 {
                    if let Some(combat_input) = self.steer_east_combat(hero, story, ws.east_wedge_pos, dt) {
                        return combat_input;
                    }
                }
                self.steer_route(hero, story, ws.east_wedge_pos, 1.8, dt)
            }
            Stage::EastL02LeverWait => {
                if enc.east_boulder_u >= 0.90 || self.stage_secs > 3.2 {
                    self.set_stage(Stage::EastL02BudApproach, hero, story);
                }
                ActionInput::default()
            }
            Stage::EastL02BudApproach => {
                if enc.bud_bloomed[2] {
                    self.set_stage(Stage::EastL02BudBounce, hero, story);
                    return ActionInput::default();
                }
                if self.stage_secs > 12.0 {
                    self.set_stage(Stage::EastClimbLayer(1), hero, story);
                    return ActionInput::default();
                }
                let bud = enc.burr_buds[2];
                if Self::dist2d(hero, (bud.x, bud.z)) < 2.2 {
                    self.set_stage(Stage::EastL02BudPush, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, (bud.x, bud.z), 1.6, dt)
            }
            Stage::EastL02BudPush => {
                if enc.bud_bloomed[2] {
                    self.set_stage(Stage::EastL02BudBounce, hero, story);
                    return ActionInput::default();
                }
                if self.stage_secs > 16.0 {
                    self.set_stage(Stage::EastClimbLayer(1), hero, story);
                    return ActionInput::default();
                }
                self.steer_push_bud(hero, story, 2, (ws.east_bud_basin.0, ws.east_bud_basin.2), dt)
            }
            Stage::EastL02BudBounce => {
                if hero.vy > 8.5 || self.stage_secs > 3.2 {
                    self.set_stage(Stage::EastClimbLayer(1), hero, story);
                    return ActionInput::default();
                }
                let (bx, _, bz) = ws.east_bud_basin;
                self.steer_direct(hero, story, (bx, bz), dt)
            }
            Stage::EastKickShortcutLog(li) => {
                let (uid, next_stage, back_layer) = match li {
                    0 => (1u8, Stage::EastSprite10, 7usize),
                    1 => (2u8, Stage::EastSprite11, 10usize),
                    _ => (6u8, Stage::EastLog2Motes, 15usize),
                };
                if enc.east_log_kicked[li] {
                    self.log_wait_secs += dt;
                    if (hero.unlocked_platforms & (1 << uid)) != 0 && self.log_wait_secs >= 0.25 {
                        self.set_stage(next_stage, hero, story);
                    }
                    return ActionInput::default();
                }
                if self.stage_secs > 10.0 {
                    self.set_stage(Stage::EastBackToLayer(back_layer), hero, story);
                    return ActionInput::default();
                }
                if enc.near_kick_log == Some(li) && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                let (lx, _, lz) = ws.east_shortcut_logs[li];
                self.steer_route(hero, story, (lx, lz), 1.8, dt)
            }
            Stage::EastSprite10 => {
                if enc.sprites[9].rescued || self.stage_secs > 14.0 {
                    self.set_stage(Stage::EastBackToLayer(7), hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[9];
                let bridge = works::log_deck(0);
                let (s, c) = bridge.yaw.sin_cos();
                let entry = (bridge.x - c * (bridge.rx - 1.6), bridge.z - s * (bridge.rx - 1.6));
                let along = (hero.x - bridge.x) * c + (hero.z - bridge.z) * s;
                let across = (hero.x - bridge.x) * -s + (hero.z - bridge.z) * c;
                if along < -bridge.rx + 0.6 || across.abs() > 0.72 {
                    self.steer_direct(hero, story, entry, dt)
                } else {
                    self.steer_direct(hero, story, (sp.x, sp.z), dt)
                }
            }
            Stage::EastSprite12 => {
                if enc.sprites[11].rescued {
                    self.set_stage(Stage::EastBackToLayer(6), hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[11];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::EastLightLantern1 => {
                if story.lanterns_lit[1] {
                    self.set_stage(Stage::EastKickShortcutLog(1), hero, story);
                    return ActionInput::default();
                }
                let l = ws.lanterns[1];
                if story.near_unlit_lantern == Some(1) && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, (l.x, l.z), 1.9, dt)
            }
            Stage::EastSprite11 => {
                if enc.sprites[10].rescued || self.stage_secs > 14.0 {
                    self.set_stage(Stage::EastBackToLayer(10), hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[10];
                let bridge = works::log_deck(1);
                let (s, c) = bridge.yaw.sin_cos();
                let entry = (bridge.x - c * (bridge.rx - 1.6), bridge.z - s * (bridge.rx - 1.6));
                let along = (hero.x - bridge.x) * c + (hero.z - bridge.z) * s;
                let across = (hero.x - bridge.x) * -s + (hero.z - bridge.z) * c;
                if along < -bridge.rx + 0.6 || across.abs() > 0.72 {
                    self.steer_direct(hero, story, entry, dt)
                } else {
                    self.steer_direct(hero, story, (sp.x, sp.z), dt)
                }
            }
            Stage::EastLog2Motes => {
                let bridge = works::log_deck(2);
                let (s, c) = bridge.yaw.sin_cos();
                let entry = (bridge.x - c * (bridge.rx - 1.6), bridge.z - s * (bridge.rx - 1.6));
                let tip = (bridge.x + c * (bridge.rx - 2.2), bridge.z + s * (bridge.rx - 2.2));
                if Self::dist2d(hero, tip) < 1.1 || self.stage_secs > 8.0 {
                    self.set_stage(Stage::EastBackToLayer(15), hero, story);
                    return ActionInput::default();
                }
                let along = (hero.x - bridge.x) * c + (hero.z - bridge.z) * s;
                let across = (hero.x - bridge.x) * -s + (hero.z - bridge.z) * c;
                if along < -bridge.rx + 0.6 || across.abs() > 0.72 {
                    self.steer_direct(hero, story, entry, dt)
                } else {
                    self.steer_direct(hero, story, tip, dt)
                }
            }
            Stage::EastSlalomStart => {
                if enc.east_slalom_completed {
                    self.set_stage(Stage::EastSprite13, hero, story);
                    return ActionInput::default();
                }
                if enc.east_slalom_active {
                    self.set_stage(Stage::EastSlalomRun, hero, story);
                    return ActionInput::default();
                }
                let (sx, _, sz) = ws.east_slalom_start;
                self.steer_route(hero, story, (sx, sz), 2.0, dt)
            }
            Stage::EastSlalomRun => {
                if enc.east_slalom_completed {
                    self.set_stage(Stage::EastSprite13, hero, story);
                    return ActionInput::default();
                }
                if !enc.east_slalom_active {
                    self.set_stage(Stage::EastSlalomStart, hero, story);
                    return ActionInput::default();
                }
                let gidx = enc.east_slalom_gates_passed as usize;
                let (gx, _, gz, _) = ws.east_slalom_gates[gidx.min(ws.east_slalom_gates.len() - 1)];
                if gidx != self.slalom_cached {
                    self.slalom_cached = gidx;
                    self.route_at = 0;
                    self.route = walk_route((hero.x, hero.z), (gx, gz), hero.unlocked_platforms, 1.8).unwrap_or_default();
                }
                while self.route_at + 1 < self.route.len() && Self::dist2d(hero, self.route[self.route_at]) < 1.2 {
                    self.route_at += 1;
                }
                let aim = if Self::dist2d(hero, (gx, gz)) > 3.5 && self.route_at < self.route.len() {
                    self.route[(self.route_at + 2).min(self.route.len() - 1)]
                } else {
                    (gx, gz)
                };
                let hop = hero.vx.hypot(hero.vz) < 0.8 && hero.height < 0.05;
                Self::steer(hero, aim, hop)
            }
            Stage::EastSprite13 => {
                if enc.sprites[12].rescued {
                    self.set_stage(Stage::EastBackToLayer(14), hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[12];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::EastBackToLayer(idx) => {
                let end = ws.mountain_layers[idx].end;
                if Self::dist2d(hero, (end[0], end[2])) < 1.7 {
                    self.set_stage(Stage::EastClimbLayer(idx + 1), hero, story);
                    return ActionInput::default();
                }
                // If returning from the far tip of a fallen shortcut log, walk straight back along the trunk first!
                let on_log = match idx {
                    7 => Some(0usize),
                    10 => Some(1usize),
                    15 => Some(2usize),
                    _ => None,
                };
                if let Some(li) = on_log {
                    let bridge = works::log_deck(li);
                    let (s, c) = bridge.yaw.sin_cos();
                    let along = (hero.x - bridge.x) * c + (hero.z - bridge.z) * s;
                    let across = (hero.x - bridge.x) * -s + (hero.z - bridge.z) * c;
                    if along > -bridge.rx + 1.0 && across.abs() < 1.3 {
                        let base = (bridge.x - c * (bridge.rx + 0.6), bridge.z - s * (bridge.rx + 0.6));
                        return Self::steer(hero, base, false);
                    }
                }
                self.steer_route(hero, story, (end[0], end[2]), 1.6, dt)
            }
            Stage::EastLightLantern2 => {
                if story.lanterns_lit[2] {
                    self.set_stage(Stage::EastSprite14, hero, story);
                    return ActionInput::default();
                }
                let l = ws.lanterns[2];
                if story.near_unlit_lantern == Some(2) && self.press_cd <= 0.0 {
                    self.press_cd = 0.3;
                    return ActionInput { interact_pressed: true, ..Default::default() };
                }
                self.steer_route(hero, story, (l.x, l.z), 1.9, dt)
            }
            Stage::EastSprite14 => {
                if enc.sprites[13].rescued {
                    self.set_stage(Stage::FastTravelHubFromSummit, hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[13];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::FastTravelHubFromSummit => {
                let l0 = ws.lanterns[0];
                if !story.fast_travel_open && Self::dist2d(hero, (l0.x, l0.z)) < 5.0 {
                    self.set_stage(Stage::SwitchToWater, hero, story);
                    return ActionInput::default();
                }
                self.steer_fast_travel(story, 0, dt)
            }
            Stage::SwitchToWater => {
                if !enc.water_mother_awakened {
                    return ActionInput::default();
                }
                if !enc.water_blessing_received {
                    if enc.near_mother_blessing {
                        if self.press_cd <= 0.0 {
                            self.press_cd = 0.35;
                            return ActionInput { interact_pressed: true, ..Default::default() };
                        }
                        return ActionInput::default();
                    }
                    return self.steer_route(hero, story, (SANCTUARY_POOL.0, SANCTUARY_POOL.1 + 5.9), 1.4, dt);
                }
                if hero.unlocked_forms < 2 {
                    return ActionInput::default();
                }
                if hero.form == Form::Water {
                    self.set_stage(Stage::NorthSprite15, hero, story);
                    return ActionInput::default();
                }
                if self.press_cd <= 0.0 {
                    self.press_cd = 0.25;
                    return ActionInput { next_elem_pressed: true, ..Default::default() };
                }
                ActionInput::default()
            }
            Stage::NorthSprite15 => {
                if enc.sprites[14].rescued {
                    self.set_stage(Stage::NorthBackToStairs, hero, story);
                    return ActionInput::default();
                }
                if hero.form != Form::Water {
                    self.set_stage(Stage::SwitchToWater, hero, story);
                    return ActionInput::default();
                }
                let sp = ws.sprites[14];
                self.steer_route(hero, story, (sp.x, sp.z), 1.3, dt)
            }
            Stage::NorthBackToStairs => {
                let foot = (STAIRS[0][0].0, STAIRS[0][0].1);
                if Self::dist2d(hero, foot) < 1.7 {
                    self.set_stage(Stage::NorthUpperPool, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, foot, 1.5, dt)
            }
            Stage::NorthUpperPool => {
                if story.chapter_cleared {
                    println!(
                        "[autoplay] Chapter 1 100% cleared! ({}/15 sprites, {}/5 lanterns)",
                        enc.rescued_count(),
                        story.lit_count()
                    );
                    self.set_stage(Stage::Done, hero, story);
                    return ActionInput::default();
                }
                self.steer_route(hero, story, (UPPER_POOL_X, UPPER_POOL_Z), 3.8, dt)
            }
            Stage::Done => ActionInput::default(),
        }
    }
}

fn round_loop(bends: &[(f32, f32)], hero: (f32, f32), quarry: (f32, f32)) -> (f32, f32) {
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

fn solve_shell_angle(arena: u8, from: (f32, f32), want_wall: bool, rung: [bool; 2]) -> f32 {
    if !want_wall && (rung[0] ^ rung[1]) {
        // One chime is already resonating (45s window): kick straight at the remaining chime!
        let ci = if rung[0] { 1 } else { 0 };
        let (cx, cz) = world_spec().nw_chime_pos[ci];
        return (cz - from.1).atan2(cx - from.0);
    }
    const KICKS: usize = 72;
    const DT: f32 = 1.0 / 60.0;
    let angles = |k: usize| k as f32 * std::f32::consts::TAU / KICKS as f32;
    let mut hero = Hero::new();
    hero.teleport_to(0.0, 5.2);
    let mut enc = Encounters::new();
    enc.beetles.retain(|b| b.arena_id == arena);
    enc.beetles.truncate(1);
    let mut try_kick = |a: f32| -> bool {
        let shell = &mut enc.beetles[0];
        (shell.x, shell.z) = from;
        (shell.vx, shell.vz) = (a.cos() * 13.5, a.sin() * 13.5);
        shell.mode = BeetleMode::ShellSliding;
        enc.nw_chimes_rung = [false; 2];
        (enc.nw_chime_window, enc.nw_cage_broken, enc.nw_wall_broken) = (0.0, false, false);
        let mut ticks = 0;
        while enc.beetles[0].mode == BeetleMode::ShellSliding && !enc.nw_cage_broken && !enc.nw_wall_broken && ticks < 600 {
            enc.step(DT, &mut hero, [0.0; 2], &mut |_| {});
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
    if !want_wall && width(best) == 0 {
        let (cx, cz) = world_spec().nw_chime_pos[0];
        return (cz - from.1).atan2(cx - from.0);
    }
    angles(best)
}

/// Seed mid-chapter progress for `--start-from <nw_bowl|east|north>` so `--autoplay` can pick up
/// directly from a later wing without re-running earlier acts.
pub fn seed_start_from(which: &str, hero: &mut Hero, story: &mut Story) {
    use crate::{boulder::ChuteBoulder, critters::BudMood, wisp::Wisp};
    let ws = world_spec();
    let enc = &mut story.encounters;
    match which {
        "nw_bowl" | "east" | "north" => {
            // Hub + West Wing completed (5/15 sprites, Lantern #0 & #3) + NW wall & chase (#7 -> 6/15) + Bowl cage shattered!
            for idx in [0, 1, 2, 3, 4, 6] {
                enc.sprites[idx].rescued = true;
                enc.sprites[idx].home = 1.0;
                enc.sprites[idx].seat = 1.0;
            }
            story.lanterns_lit[0] = true;
            story.lanterns_lit[3] = true;
            story.lantern_glow[0] = 1.0;
            story.lantern_glow[3] = 1.0;
            story.last_lantern = Some(3);
            enc.bud_bloomed[0] = true;
            enc.bud_moods[0] = BudMood::new(true);
            enc.west_wedge_flipped = true;
            enc.west_boulder = ChuteBoulder::spent();
            enc.west_bramble_broken = true;
            enc.west_wheel_debris_cleared = true;
            enc.west_sluice_opened = true;
            enc.west_waterwheel_active = true;
            enc.west_rings_completed = true;
            enc.west_rings_reveal = 1.0;
            enc.nw_wall_broken = true;
            enc.nw_chase_stage = 3;
            enc.nw_wisp = Wisp::at_stage(3);
            enc.nw_chimes_rung = [true, true];
            enc.nw_cage_broken = true;
            if matches!(which, "east" | "north") {
                for idx in [5, 7, 8] {
                    enc.sprites[idx].rescued = true;
                    enc.sprites[idx].home = 1.0;
                    enc.sprites[idx].seat = 1.0;
                }
                story.lanterns_lit[4] = true;
                story.lantern_glow[4] = 1.0;
                story.last_lantern = Some(4);
                enc.nw_sluice_opened = true;
                enc.nw_basin_filled = true;
                enc.bud_bloomed[1] = true;
                enc.bud_moods[1] = BudMood::new(true);
                enc.nw_music_completed = true;
                enc.nw_music_sink = 1.0;
            }
            if which == "north" {
                for idx in [9, 10, 11, 12, 13] {
                    enc.sprites[idx].rescued = true;
                    enc.sprites[idx].home = 1.0;
                    enc.sprites[idx].seat = 1.0;
                }
                story.lanterns_lit[1] = true;
                story.lanterns_lit[2] = true;
                story.lantern_glow[1] = 1.0;
                story.lantern_glow[2] = 1.0;
                enc.east_slalom_completed = true;
                enc.east_slalom_reveal = 1.0;
                enc.east_log_kicked = [true; 3];
                for g in &mut enc.east_stone_gates {
                    g.smashed = true;
                    g.sink = 1.0;
                }
                enc.water_mother_awakened = true;
                enc.water_blessing_received = true;
                enc.water_mother_glow = 1.0;
                enc.water_mother_rise = 1.0;
                hero.unlocked_forms = 2;
                hero.hud_brush_span = 2.0;
            }
            enc.works = works::Works::settled(enc);
            enc.refresh_unlocks();
            hero.unlocked_platforms = enc.unlocked_platforms;
            story.hud_droplet.sync_count(enc.rescued_count());
            let (hx, hz) = match which {
                "nw_bowl" => (BOWL_CENTER.0 - 2.0, BOWL_CENTER.1 - 1.5),
                "east" => (26.0, 3.6),
                "north" => (0.0, -24.0),
                _ => (0.0, 5.2),
            };
            hero.teleport_to(hx, hz);
            story.reveal_map_world(ws.lanterns[3].x, ws.lanterns[3].y, ws.lanterns[3].z, 0.22);
            story.reveal_map_world(BOWL_CENTER.0, 13.1, BOWL_CENTER.1, 0.20);
            story.skip_opening(hero);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{go_on, left_for_hero, physics::Environment, world_spec::SPRITE_TOTAL};

    #[test]
    fn live_autoplay_east_mountain_combat_and_puzzles() {
        const DT: f32 = 1.0 / 60.0;
        let mut hero = Hero::new();
        let mut env = Environment::new();
        let mut story = Story::new();
        seed_start_from("east", &mut hero, &mut story);
        let mut ap = Autoplay::new();
        ap.sync_stage(&hero, &story);
        assert_eq!(ap.stage, Stage::EastFootApproach, "start-from east must head straight up East Mountain");
        let mut ticks = 0usize;
        for _ in 0..(60 * 60 * 15) {
            ticks += 1;
            let raw = ap.next_input(&hero, &story, DT);
            let any_move = raw.move_x != 0. || raw.move_y != 0. || raw.jump_pressed || raw.interact_pressed;
            let action = left_for_hero(DT, raw, &mut hero, &mut story, &mut |_| {});
            go_on(DT, &mut hero, &mut env, &story, action, |_| {});
            story.step(DT, &mut hero, &mut env, any_move, None, &mut |_| {});
            if ap.is_done() {
                break;
            }
        }
        let enc = &story.encounters;
        let pinecones_stomped = enc.pinecones.iter().filter(|p| p.rewarded).count();
        let toads_squashed = enc.wind_toads.iter().filter(|t| t.rewarded).count();
        let piles_smashed = enc.east_smash_piles.iter().filter(|p| p.smashed).count();
        let gates_smashed = enc.east_stone_gates.iter().filter(|g| g.smashed).count();
        let pillars_cracked = enc.fragile_pillars.iter().filter(|fp| fp.phase == FragilePhase::Cracked).count();
        println!(
            "[east-audit] cleared in {:.1}s | stage={:?} hero=({:.1},{:.1},{:.1}) lever={} boulder_u={:.2} bud2={} logs={:?} gates={}/{} pillars={}/{} spore_lifts={} pinecones={}/{} toads={}/{} piles={}/{} slalom={} sprites={}/15 lanterns={}/5",
            ticks as f32 * DT,
            ap.stage,
            hero.x,
            hero.floor() + hero.height,
            hero.z,
            enc.east_wedge_flipped,
            enc.east_boulder_u,
            enc.bud_bloomed[2],
            enc.east_log_kicked,
            gates_smashed,
            enc.east_stone_gates.len(),
            pillars_cracked,
            enc.fragile_pillars.len(),
            enc.spores_lifted_count,
            pinecones_stomped,
            enc.pinecones.len(),
            toads_squashed,
            enc.wind_toads.len(),
            piles_smashed,
            enc.east_smash_piles.len(),
            enc.east_slalom_completed,
            enc.rescued_count(),
            story.lit_count(),
        );
        assert!(ap.is_done() && story.chapter_cleared, "stopped at {:?}", ap.stage);
        assert!(enc.east_wedge_flipped, "L02 seesaw lever must be flipped");
        assert!(enc.bud_bloomed[2], "L02 Burr-Bud #2 must bloom in spring basin");
        assert_eq!(enc.east_log_kicked, [true, true, true], "all 3 shortcut logs must be kicked");
        assert_eq!(gates_smashed, enc.east_stone_gates.len(), "all East Stone Gates must be smashed by beetle shells");
        assert!(pillars_cracked >= 6, "must bounce-crack mossy pillars for stamina motes ({pillars_cracked}/{})", enc.fragile_pillars.len());
        assert!(enc.spores_lifted_count >= 1, "chasing spores should playfully lift Hero at least once during the climb");
        assert!(pinecones_stomped >= 4, "must stomp pinecones ({pinecones_stomped}/{})", enc.pinecones.len());
        assert!(toads_squashed >= 4, "must squash wind toads ({toads_squashed}/{})", enc.wind_toads.len());
        assert!(piles_smashed >= 2, "must smash rock/ice piles ({piles_smashed}/{})", enc.east_smash_piles.len());
    }

    #[test]
    fn live_autoplay_resumes_from_nw_bowl_and_clears_100_percent() {
        const DT: f32 = 1.0 / 60.0;
        let mut hero = Hero::new();
        let mut env = Environment::new();
        let mut story = Story::new();
        seed_start_from("nw_bowl", &mut hero, &mut story);
        let mut ap = Autoplay::new();
        ap.sync_stage(&hero, &story);
        for _ in 0..(60 * 60 * 20) {
            let raw = ap.next_input(&hero, &story, DT);
            let any_move = raw.move_x != 0. || raw.move_y != 0. || raw.jump_pressed || raw.interact_pressed;
            let action = left_for_hero(DT, raw, &mut hero, &mut story, &mut |_| {});
            go_on(DT, &mut hero, &mut env, &story, action, |_| {});
            story.step(DT, &mut hero, &mut env, any_move, None, &mut |_| {});
            if ap.is_done() {
                break;
            }
        }
        assert!(
            ap.is_done() && story.chapter_cleared && story.encounters.rescued_count() == SPRITE_TOTAL,
            "Resume from nw_bowl stopped at {:?}: sprites={}/15 lanterns={}/5 cleared={}",
            ap.stage,
            story.encounters.rescued_count(),
            story.lit_count(),
            story.chapter_cleared,
        );
    }

    #[test]
    fn live_autoplay_driver_clears_ch1_100_percent() {
        const DT: f32 = 1.0 / 60.0;
        let mut hero = Hero::new();
        let mut env = Environment::new();
        let mut story = Story::new();
        let mut ap = Autoplay::new();
        let max_ticks = 60 * 60 * 25; // up to 25 simulated minutes
        for _ in 0..max_ticks {
            let raw = ap.next_input(&hero, &story, DT);
            let any_move = raw.move_x != 0.0 || raw.move_y != 0.0 || raw.jump_pressed || raw.interact_pressed;
            let action = left_for_hero(DT, raw, &mut hero, &mut story, &mut |_| {});
            go_on(DT, &mut hero, &mut env, &story, action, |_| {});
            story.step(DT, &mut hero, &mut env, any_move, None, &mut |_| {});
            if ap.is_done() {
                break;
            }
        }
        assert!(
            ap.is_done() && story.chapter_cleared && story.encounters.rescued_count() == SPRITE_TOTAL && story.lit_count() == 5,
            "Autoplay stopped at {:?}: sprites={}/15 lanterns={}/5 cleared={} hero=({:.1},{:.1})",
            ap.stage,
            story.encounters.rescued_count(),
            story.lit_count(),
            story.chapter_cleared,
            hero.x,
            hero.z
        );
    }
}
