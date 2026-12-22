//! All 34 distinct Chapter 1 encounters (9 Jump-Bump natural enemies, 17 physical/chained
//! mechanisms, and 8 exploration/companion/narrative interactions) along the 8-zone winding valley.
use super::{
    garden::{rgb, tint},
    physics::Environment,
    scene::{
        smooth, standing_stone_pos, terrain, B4_WATER_LEVEL, RELIEF_ALCOVE_POS, RESONANCE_PILLAR_POS,
        ROOT_HOLLOW_POS, SW_COVE_CENTER, WATER_LEVEL, WIND_WHISTLE_POS, Z4_WATER_LEVEL,
    },
    sim::Hero,
    sound::Sfx,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

// --- Encounter world coordinates aligned strictly with scene.rs winding corridors ---
// Zone 1 & Branch 1
pub const RIDGE_STONE_START: (f32, f32) = (47.4, 34.6);
pub const RIDGE_STONE_END: (f32, f32) = (44.2, 32.0);
pub const BRITTLE_POD_POS: (f32, f32) = (50.8, 37.2);
pub const MUSHROOMS: [(f32, f32); 3] = [(56.5, 36.2), (61.5, 34.8), (65.5, 31.8)];

// Zone 2 & Branch 2
pub const PAD_POS: (f32, f32) = (31.2, 29.5);
pub const WEIGHT_STONE_START: (f32, f32) = (32.8, 31.4);
pub const WEIGHT_BRIDGE_POS: (f32, f32) = (26.2, 30.6);
pub const BEETLE_START: (f32, f32) = (20.5, 30.4);
pub const BEETLE_BARRIER: (f32, f32) = (16.5, 29.8);
pub const CRACKED_SLAB_POS: (f32, f32) = (10.2, 29.0);
pub const SPORE_PUFF_POS: (f32, f32) = (3.2, 27.6);
pub const HANGING_LATCH_POS: (f32, f32) = (-1.2, 26.2);
pub const CRUMBLE_STONES: [(f32, f32); 3] = [(10.5, 35.5), (6.5, 39.5), (1.5, 39.8)];
pub const B2_SHORTCUT_START: (f32, f32) = (-3.2, 33.5);
pub const B2_SHORTCUT_END: (f32, f32) = (-3.0, 29.0);

// Zone 3
pub const DEW_START_POS: (f32, f32) = (-18.5, 17.0);
pub const FLAT_STONE_PICK: (f32, f32) = (-12.5, 21.0);
pub const FLAT_STONE_SLOT: (f32, f32) = (-16.5, 17.8);
pub const CHAIN1_START: (f32, f32) = (-14.2, 13.8);
pub const CHAIN1_END: (f32, f32) = (-11.4, 11.4);
pub const CHAIN2_START: (f32, f32) = (-11.0, 11.0);
pub const CHAIN2_END: (f32, f32) = (-7.8, 9.2);
pub const LEECH_POS: (f32, f32) = (-5.2, 8.2);
pub const PUFFSHROOM_POS: (f32, f32) = (-0.2, 6.8);

// Zone 4 & Branch 3
pub const SEESAW_NEAR: (f32, f32) = (15.4, 2.4);
pub const SEESAW_PIVOT: (f32, f32) = (18.6, 0.8);
pub const SEESAW_FAR: (f32, f32) = (21.8, -0.8);
pub const SEEPAGE_POOL: (f32, f32) = (23.5, -7.8);
pub const VINE_POS: (f32, f32) = (36.5, -4.6);
pub const LEVER_POS: (f32, f32) = (46.5, -7.2);
pub const BURR_LANE_START: (f32, f32) = (61.0, -14.0);
pub const BURR_LANE_END: (f32, f32) = (51.0, -9.2);
pub const DEADFALL_PUSH: (f32, f32) = (57.5, -13.8);
pub const DEADFALL_END: (f32, f32) = (26.5, -7.5);

// Zone 5 & Branch 4
pub const CHIME_POS: [(f32, f32); 3] = [(12.2, -15.2), (10.0, -16.2), (7.8, -16.8)];
pub const CHIME_GATE_POS: (f32, f32) = (4.5, -17.6);
pub const DUAL_PAD_DEW: (f32, f32) = (-1.2, -18.0);
pub const DUAL_PAD_HERO: (f32, f32) = (-3.8, -19.2);
pub const DUAL_GATE_POS: (f32, f32) = (-6.5, -19.4);
pub const RAM_HOME: (f32, f32) = (-10.5, -20.0);
pub const TURTLE_START: (f32, f32) = (-17.5, -6.2);
pub const DRIFTWOOD_POS: (f32, f32) = (-15.5, -7.2);
pub const TURTLE_BRIDGE: (f32, f32) = (-18.5, -5.2);

// Zone 6 & Branch 5
pub const FISSURE_POS: (f32, f32) = (-24.2, -26.8);
pub const SUNBEAM_STONES: [(f32, f32); 4] = [(-34.5, -19.5), (-40.5, -16.8), (-46.5, -13.2), (-52.0, -9.8)];
pub const CRAB_HOME: (f32, f32) = (-58.5, -5.8);

// Zone 7 & Branch 6
pub const CLIFF_BLOCKAGE_POS: (f32, f32) = (-28.5, -38.8);
pub const PENDULUM_POS: (f32, f32) = (-21.5, -42.2);
pub const PENDULUM_WALL_POS: (f32, f32) = (-25.5, -40.2);
pub const MOTH_POS: (f32, f32) = (-9.5, -46.5);
pub const BRAMBLE_GATE_POS: (f32, f32) = (-6.5, -47.2);
pub const BRAMBLE_PODS: [(f32, f32, f32); 3] = [
    (-7.8, -46.2, 1.45),
    (-6.4, -47.2, 1.85),
    (-5.2, -48.0, 1.50),
];

// Hidden Branch A: 3 River-Etched Pebbles across Branches 1, 2 & 4
pub const PEBBLE_POS: [(f32, f32); 3] = [
    (67.5, 29.8),  // Branch 1: past Bounce-Cap Mushrooms
    (-3.5, 39.2),  // Branch 2: past Crumbling Stones
    (-20.2, -4.2), // Branch 4: past Shy Moss-Shell Critter
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarriedProp {
    None,
    FlatStone,     // #11 Dewling low-ledge helper stone
    HardwoodWedge, // Branch 3 -> #20 Seesaw pivot lock
    ResonantStone, // Branch 5 -> #29 Twin Resonant Pillars
}

/// Flying projectile state for Jump-Bumped natural enemies!
#[derive(Clone, Copy, Debug, Default)]
pub struct Knockback {
    pub active: bool,
    pub done: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub age: f32,
}

impl Knockback {
    pub fn launch(&mut self, from: (f32, f32, f32), vel: (f32, f32, f32)) {
        self.active = true;
        self.done = false;
        self.x = from.0;
        self.y = from.1;
        self.z = from.2;
        self.vx = vel.0;
        self.vy = vel.1;
        self.vz = vel.2;
        self.age = 0.0;
    }

    pub fn step(&mut self, dt: f32, gravity: f32, max_age: f32) {
        if !self.active || self.done {
            return;
        }
        self.age += dt;
        self.x += self.vx * dt;
        self.z += self.vz * dt;
        self.vy -= gravity * dt;
        self.y += self.vy * dt;
        let floor = terrain(self.x, self.z);
        if self.y < floor + 0.15 {
            self.y = floor + 0.15;
            self.vy = self.vy.abs() * 0.35;
            self.vx *= 0.85;
            self.vz *= 0.85;
        }
        if self.age >= max_age {
            self.done = true;
        }
    }
}

pub struct Encounters {
    pub carried: CarriedProp,
    // #2 Four standing stones
    pub stone_cd: [f32; 4],
    pub stones_rung: [bool; 4],
    // #3 Zone 1 exit loose stone
    pub ridge_pushed: bool,
    pub ridge_slide: f32,
    // #4 Enemy 1: Brittle Burr
    pub pod_fly: Knockback,
    // #5 Branch 1: Bounce-cap mushrooms pulse
    pub shroom_pulse: [f32; 3],
    // #6 Zone 2: Weight stone & pressure pad -> bridge
    pub weight_on_pad: bool,
    pub weight_slide: f32,
    // #7 Enemy 2: Pebble-Beetle -> smashes twig wall + bounce pad
    pub beetle_fly: Knockback,
    pub beetle_wall_broken: bool,
    // #8 Zone 2: Cracked slab broken by high drop impact
    pub slab_broken: bool,
    // #9 Enemy 3: Floating Spore-Puff -> launches into hanging latch -> drops stone bridge
    pub spore_fly: Knockback,
    pub latch_bridge_down: f32,
    // #10 Branch 2: Crumbling stepping stones + shortcut
    pub crumble_timer: [f32; 3], // 0 = solid, 0..0.8 = shaking, 0.8..4.0 = collapsed
    pub b2_shortcut: bool,
    pub b2_shortcut_slide: f32,
    // #11 Zone 3: Flat stone for Dewling low ledge
    pub flat_stone_placed: bool,
    // #12 Zone 3: Cascading domino boulders
    pub chain1_pushed: bool,
    pub chain1_slide: f32,
    pub chain2_slide: f32,
    pub chain2_splashed: bool,
    // #13 Enemy 4: Moss-Leech
    pub leech_fly: Knockback,
    // #14 Enemy 5: Puffshroom
    pub puff_fly: Knockback,
    pub puff_phase: f32,
    // #15/#20 Zone 4: Oblique seesaw + cobbles + wedge
    pub wedge_taken: bool,
    pub wedge_locked: bool,
    pub cobbles_cleared: [bool; 2],
    pub cobble_fall: [f32; 2],
    pub seesaw_angle: f32,
    pub seesaw_creak_cd: f32,
    pub seesaw_progress: f32,
    pub dew_revived: bool,
    // #16 Enemy 6: Snare Vine spore-node (Branch 3)
    pub vine_fly: Knockback,
    // #17 Branch 3: Root lever catapult
    pub lever_triggered: bool,
    pub lever_anim: f32,
    // #18 Branch 3: Rolling thorn burrs
    pub burr_t: f32,
    pub burr_bounced: Knockback,
    // #19 Branch 3: Deadfall shortcut
    pub deadfall_toppled: bool,
    pub deadfall_anim: f32,
    // #21 Zone 5: Tri-tone stone chimes (required sequence: 0, 2, 1)
    pub chime_step: usize,
    pub chime_cd: [f32; 3],
    pub chime_solved: bool,
    pub chime_gate_anim: f32,
    // #22 Zone 5: Dual pressure moss pads
    pub dual_solved: bool,
    pub dual_gate_anim: f32,
    // #23 Enemy 7: Horned Rock-Ram
    pub ram_x: f32,
    pub ram_z: f32,
    pub ram_stun: f32,
    pub ram_charge_cd: f32,
    pub ram_fly: Knockback,
    // #24 Branch 4: Shy Moss-Shell Critter
    pub turtle_bridge: bool,
    pub turtle_shy: f32,
    pub turtle_x: f32,
    pub turtle_z: f32,
    pub driftwood_nudged: bool,
    // #25 Zone 6: Narrow Wet Fissure
    pub fissure_tried: bool,
    pub fissure_cd: f32,
    pub fissure_just_triggered: bool,
    // #26/#27/#28 Branch 5: Sunbeam path, Snap-Crab Elite (2 Jump-Bumps), Resonant Stone
    pub crab_hits: u8,
    pub crab_cd: f32,
    pub crab_exposed: f32,
    pub crab_fly: Knockback,
    pub resonant_taken: bool,
    // #29 Zone 7: Twin Resonant Pillars & Cliff Blockage
    pub resonance_unlocked: bool,
    pub resonance_anim: f32,
    pub resonance_pulse: f32,
    pub resonance_just_opened: bool,
    // #30 Zone 7: Vine-Suspended Pendulum Rock (3 Jump-Bumps shatter wall to Branch 6)
    pub pendulum_level: u8,
    pub pendulum_cd: f32,
    pub pendulum_wall_broken: bool,
    // #31 Branch 6: Wind-Whistle Spur
    pub whistle_cd: f32,
    pub whistle_heard: bool,
    // #32 Enemy 9: Bramble Core Boss (Bumble-Moth rebound + 3 Jump-Bump pods!)
    pub moth_cd: f32,
    pub moth_bob: f32,
    pub pods_fly: [Knockback; 3],
    pub boss_cleared: bool,
    pub boss_just_cleared: bool,
    // #33 Hidden Branch A: 3 River-Etched Pebbles -> Ancient Relief Alcove
    pub pebbles_found: [bool; 3],
    pub alcove_open: f32,
    pub alcove_just_opened: bool,
}

impl Encounters {
    pub fn new() -> Self {
        Self {
            carried: CarriedProp::None,
            stone_cd: [0.; 4],
            stones_rung: [false; 4],
            ridge_pushed: false,
            ridge_slide: 0.,
            pod_fly: Knockback::default(),
            shroom_pulse: [0.; 3],
            weight_on_pad: false,
            weight_slide: 0.,
            beetle_fly: Knockback::default(),
            beetle_wall_broken: false,
            slab_broken: false,
            spore_fly: Knockback::default(),
            latch_bridge_down: 0.,
            crumble_timer: [0.; 3],
            b2_shortcut: false,
            b2_shortcut_slide: 0.,
            flat_stone_placed: false,
            chain1_pushed: false,
            chain1_slide: 0.,
            chain2_slide: 0.,
            chain2_splashed: false,
            leech_fly: Knockback::default(),
            puff_fly: Knockback::default(),
            puff_phase: 0.,
            wedge_taken: false,
            wedge_locked: false,
            cobbles_cleared: [false; 2],
            cobble_fall: [0.; 2],
            seesaw_angle: 0.22,
            seesaw_creak_cd: 0.,
            seesaw_progress: 0.,
            dew_revived: false,
            vine_fly: Knockback::default(),
            lever_triggered: false,
            lever_anim: 0.,
            burr_t: 0.,
            burr_bounced: Knockback::default(),
            deadfall_toppled: false,
            deadfall_anim: 0.,
            chime_step: 0,
            chime_cd: [0.; 3],
            chime_solved: false,
            chime_gate_anim: 0.,
            dual_solved: false,
            dual_gate_anim: 0.,
            ram_x: RAM_HOME.0,
            ram_z: RAM_HOME.1,
            ram_stun: 0.,
            ram_charge_cd: 0.,
            ram_fly: Knockback::default(),
            turtle_bridge: false,
            turtle_shy: 0.,
            turtle_x: TURTLE_START.0,
            turtle_z: TURTLE_START.1,
            driftwood_nudged: false,
            fissure_tried: false,
            fissure_cd: 0.,
            fissure_just_triggered: false,
            crab_hits: 0,
            crab_cd: 0.,
            crab_exposed: 0.,
            crab_fly: Knockback::default(),
            resonant_taken: false,
            resonance_unlocked: false,
            resonance_anim: 0.,
            resonance_pulse: 0.,
            resonance_just_opened: false,
            pendulum_level: 0,
            pendulum_cd: 0.,
            pendulum_wall_broken: false,
            whistle_cd: 0.,
            whistle_heard: false,
            moth_cd: 0.,
            moth_bob: 0.,
            pods_fly: [Knockback::default(); 3],
            boss_cleared: false,
            boss_just_cleared: false,
            pebbles_found: [false; 3],
            alcove_open: 0.,
            alcove_just_opened: false,
        }
    }

    pub fn pebbles_mask(&self) -> u8 {
        (self.pebbles_found[0] as u8) | ((self.pebbles_found[1] as u8) << 1) | ((self.pebbles_found[2] as u8) << 2)
    }

    pub fn restore_pebbles(&mut self, mask: u8) {
        for i in 0..3 {
            if (mask & (1 << i)) != 0 {
                self.pebbles_found[i] = true;
            }
        }
    }

    /// Dynamic floor support across all 34 movable stones, bridges, seesaws, mushrooms, and shortcuts!
    pub fn dynamic_floor(&self, x: f32, z: f32) -> Option<f32> {
        let mut top: Option<f32> = None;
        let mut offer = |y: f32| {
            top = Some(top.map_or(y, |cur| cur.max(y)));
        };

        // #3 Ridge loose stone
        let (rx, rz) = lerp2(RIDGE_STONE_START, RIDGE_STONE_END, smooth(0., 1., self.ridge_slide));
        if (x - rx).hypot(z - rz) < 0.65 {
            offer(terrain(rx, rz) + 0.34);
        }
        // #5 Bounce-cap mushrooms
        for &(mx, mz) in &MUSHROOMS {
            if (x - mx).hypot(z - mz) < 0.68 {
                offer(terrain(mx, mz) + 0.42);
            }
        }
        // #6 Pressure-pad bridge slab
        if self.weight_slide > 0.7 {
            if (x - WEIGHT_BRIDGE_POS.0).hypot(z - WEIGHT_BRIDGE_POS.1) < 1.35 {
                offer(terrain(WEIGHT_BRIDGE_POS.0, WEIGHT_BRIDGE_POS.1) + 0.36);
            }
        }
        // #9 Hanging-latch dropped stone bridge
        if self.latch_bridge_down > 0.6 {
            let (u, d) = seg_project(x, z, (1.2, 26.8), (-3.8, 25.4));
            if d < 0.95 && (-0.05..=1.05).contains(&u) {
                offer(terrain(HANGING_LATCH_POS.0, HANGING_LATCH_POS.1) + 0.28);
            }
        }
        // #10 Crumbling stepping stones (Branch 2)
        for (i, &(cx, cz)) in CRUMBLE_STONES.iter().enumerate() {
            if self.crumble_timer[i] < 0.8 && (x - cx).hypot(z - cz) < 0.85 {
                offer(terrain(cx, cz) + 0.32);
            }
        }
        if self.b2_shortcut {
            let (bx, bz) = lerp2(B2_SHORTCUT_START, B2_SHORTCUT_END, smooth(0., 1., self.b2_shortcut_slide));
            if (x - bx).hypot(z - bz) < 0.75 {
                offer(terrain(bx, bz) + 0.32);
            }
        }
        // #11 Flat stone placed for Dewling
        if self.flat_stone_placed && (x - FLAT_STONE_SLOT.0).hypot(z - FLAT_STONE_SLOT.1) < 0.75 {
            offer(terrain(FLAT_STONE_SLOT.0, FLAT_STONE_SLOT.1) + 0.30);
        }
        // #12 Domino boulders
        let (c1x, c1z) = lerp2(CHAIN1_START, CHAIN1_END, smooth(0., 1., self.chain1_slide));
        if (x - c1x).hypot(z - c1z) < 0.65 {
            offer(terrain(c1x, c1z).max(WATER_LEVEL) + 0.30);
        }
        let (c2x, c2z) = lerp2(CHAIN2_START, CHAIN2_END, smooth(0., 1., self.chain2_slide));
        if (x - c2x).hypot(z - c2z) < 0.72 {
            offer(terrain(c2x, c2z).max(WATER_LEVEL) + 0.32);
        }
        // #15/#20 Zone 4 Oblique Fallen-Log Seesaw
        let (u, d) = seg_project(x, z, SEESAW_NEAR, SEESAW_FAR);
        if d < 0.56 && (-0.06..=1.06).contains(&u) {
            let half = (SEESAW_FAR.0 - SEESAW_NEAR.0).hypot(SEESAW_FAR.1 - SEESAW_NEAR.1) * 0.52;
            let along = (u.clamp(0., 1.) - 0.5) * 2.0 * half;
            offer(Z4_WATER_LEVEL + 0.22 - along * self.seesaw_angle + 0.20);
        }
        // #17 Branch 3 Root Lever stepped log
        if self.lever_anim > 0.7 && (x - (LEVER_POS.0 + 1.8)).hypot(z - (LEVER_POS.1 - 0.8)) < 1.15 {
            offer(terrain(LEVER_POS.0 + 1.8, LEVER_POS.1 - 0.8) + 0.52);
        }
        // #19 Branch 3 Deadfall shortcut bridge
        if self.deadfall_anim > 0.7 {
            let (u, d) = seg_project(x, z, DEADFALL_PUSH, DEADFALL_END);
            if d < 0.72 && (-0.05..=1.05).contains(&u) {
                let ya = terrain(DEADFALL_PUSH.0, DEADFALL_PUSH.1) + 0.26;
                let yb = terrain(DEADFALL_END.0, DEADFALL_END.1) + 0.26;
                offer(ya + (yb - ya) * u.clamp(0., 1.));
            }
        }
        // #24 Branch 4 Shy Moss-Shell Critter river bridge
        if self.turtle_bridge && (x - self.turtle_x).hypot(z - self.turtle_z) < 1.35 {
            offer(B4_WATER_LEVEL + 0.24);
        }
        // #26 Branch 5 Sunbeam flagstones
        for &(sx, sz) in &SUNBEAM_STONES {
            if (x - sx).hypot(z - sz) < 0.95 {
                offer(terrain(sx, sz) + 0.22);
            }
        }
        top
    }

    pub fn step(
        &mut self,
        dt: f32,
        t: f32,
        hero: &mut Hero,
        env: &mut Environment,
        dew_pos: (f32, f32),
        play: &mut impl FnMut(Sfx),
    ) {
        self.fissure_just_triggered = false;
        self.resonance_just_opened = false;
        self.boss_just_cleared = false;
        self.alcove_just_opened = false;

        for cd in &mut self.stone_cd {
            *cd = (*cd - dt).max(0.);
        }
        for p in &mut self.shroom_pulse {
            *p = (*p - dt * 2.8).max(0.);
        }
        for cd in &mut self.chime_cd {
            *cd = (*cd - dt).max(0.);
        }
        self.seesaw_creak_cd = (self.seesaw_creak_cd - dt).max(0.);
        self.fissure_cd = (self.fissure_cd - dt).max(0.);
        self.ram_stun = (self.ram_stun - dt).max(0.);
        self.ram_charge_cd = (self.ram_charge_cd - dt).max(0.);
        self.crab_cd = (self.crab_cd - dt).max(0.);
        self.crab_exposed = (self.crab_exposed - dt).max(0.);
        self.resonance_pulse = (self.resonance_pulse - dt * 0.55).max(0.);
        self.pendulum_cd = (self.pendulum_cd - dt).max(0.);
        self.whistle_cd = (self.whistle_cd - dt).max(0.);
        self.moth_cd = (self.moth_cd - dt).max(0.);

        // Step flying Jump-Bumped natural enemies
        self.pod_fly.step(dt, 18.0, 1.3);
        self.beetle_fly.step(dt, 12.0, 1.8);
        self.spore_fly.step(dt, 7.5, 1.5);
        self.leech_fly.step(dt, 16.0, 1.4);
        self.puff_fly.step(dt, 11.0, 1.5);
        self.vine_fly.step(dt, 14.0, 1.3);
        self.burr_bounced.step(dt, 16.0, 1.3);
        self.ram_fly.step(dt, 16.0, 1.6);
        self.crab_fly.step(dt, 16.0, 1.6);
        for p in &mut self.pods_fly {
            p.step(dt, 16.0, 1.5);
        }

        let jump_bump = hero.is_jump_bumping();
        let hero_speed = hero.vx.hypot(hero.vz);

        // === #2 Zone 1: Four Standing Stones tactile resonance ===
        for idx in 0..4 {
            let (sx, sz) = standing_stone_pos(idx);
            let d = (hero.x - sx).hypot(hero.z - sz);
            let min_d = 0.28 + hero.radius();
            if d < min_d && d > 0.001 {
                push_hero_out(hero, sx, sz, min_d);
                if self.stone_cd[idx] <= 0. {
                    self.stone_cd[idx] = 0.85;
                    self.stones_rung[idx] = true;
                    play(Sfx::StandingStone);
                }
            }
        }

        // === #3 Zone 1: East-ridge loose stone step ===
        if !self.ridge_pushed {
            if (hero.x - RIDGE_STONE_START.0).hypot(hero.z - RIDGE_STONE_START.1) < 0.88 && hero.height < 0.4 {
                self.ridge_pushed = true;
                play(Sfx::StoneRoll);
            }
        } else {
            self.ridge_slide = (self.ridge_slide + dt * 1.4).min(1.0);
        }

        // === #4 Enemy 1: Brittle Burr (Jump-Bump launch & shatter!) ===
        if !self.pod_fly.active {
            let d = (hero.x - BRITTLE_POD_POS.0).hypot(hero.z - BRITTLE_POD_POS.1);
            if d < 0.95 {
                if jump_bump {
                    let (nx, nz) = away_dir(hero.x, hero.z, BRITTLE_POD_POS.0, BRITTLE_POD_POS.1);
                    self.pod_fly.launch(
                        (BRITTLE_POD_POS.0, terrain(BRITTLE_POD_POS.0, BRITTLE_POD_POS.1) + 0.35, BRITTLE_POD_POS.1),
                        (nx * 9.5, 5.2, nz * 9.5),
                    );
                    hero.bump_rebound(4.2);
                    play(Sfx::EarthThud);
                } else {
                    push_hero_out(hero, BRITTLE_POD_POS.0, BRITTLE_POD_POS.1, 0.95);
                }
            }
        }

        // === #5 Branch 1: Elastic Bounce-Cap Mushrooms ===
        for (i, &(mx, mz)) in MUSHROOMS.iter().enumerate() {
            if (hero.x - mx).hypot(hero.z - mz) < 0.72 && hero.height < 0.45 && hero.vy <= 0.2 && self.shroom_pulse[i] <= 0.1 {
                self.shroom_pulse[i] = 1.0;
                hero.vy = 7.6;
                hero.jumps = 2;
                hero.lift_speed = 6.5;
                play(Sfx::SquishBoing);
            }
        }

        // === #6 Zone 2: Counterweight boulder -> pressure pad ===
        if !self.weight_on_pad {
            if (hero.x - WEIGHT_STONE_START.0).hypot(hero.z - WEIGHT_STONE_START.1) < 0.92 && hero.height < 0.45 {
                self.weight_on_pad = true;
                play(Sfx::StoneRoll);
                play(Sfx::SwitchClick);
            }
        } else {
            self.weight_slide = (self.weight_slide + dt * 1.25).min(1.0);
        }

        // === #7 Enemy 2: Pebble-Beetle (Jump-Bump launches sliding shell -> smashes twig wall + bounce pad!) ===
        if !self.beetle_fly.active {
            let d = (hero.x - BEETLE_START.0).hypot(hero.z - BEETLE_START.1);
            if d < 0.95 {
                if jump_bump {
                    let dx = BEETLE_BARRIER.0 - BEETLE_START.0;
                    let dz = BEETLE_BARRIER.1 - BEETLE_START.1;
                    let len = dx.hypot(dz).max(0.01);
                    self.beetle_fly.launch(
                        (BEETLE_START.0, terrain(BEETLE_START.0, BEETLE_START.1) + 0.30, BEETLE_START.1),
                        (dx / len * 10.5, 2.2, dz / len * 10.5),
                    );
                    hero.bump_rebound(5.6); // extra bouncy beetle boost!
                    play(Sfx::SquishBoing);
                } else {
                    // Gentle defensive bump back if player walks straight into it on ground
                    push_hero_out(hero, BEETLE_START.0, BEETLE_START.1, 0.96);
                }
            }
        } else if !self.beetle_wall_broken
            && (self.beetle_fly.x - BEETLE_BARRIER.0).hypot(self.beetle_fly.z - BEETLE_BARRIER.1) < 1.3
        {
            self.beetle_wall_broken = true;
            play(Sfx::LogSeesaw);
        }
        if !self.beetle_wall_broken {
            block_gate(hero, BEETLE_BARRIER, 1.35);
        }

        // === #8 Zone 2: Cracked Weathering Slab (breaks on high-drop landing impact!) ===
        if !self.slab_broken
            && (hero.x - CRACKED_SLAB_POS.0).hypot(hero.z - CRACKED_SLAB_POS.1) < 1.05
            && hero.impact > 0.55
        {
            self.slab_broken = true;
            play(Sfx::EarthThud);
            play(Sfx::StoneRoll);
        }

        // === #9 Enemy 3: Floating Spore-Puff -> Jump-Bump billiards into Hanging Branch Latch ===
        if !self.spore_fly.active {
            let d = (hero.x - SPORE_PUFF_POS.0).hypot(hero.z - SPORE_PUFF_POS.1);
            if d < 1.15 && jump_bump {
                let dx = HANGING_LATCH_POS.0 - SPORE_PUFF_POS.0;
                let dz = HANGING_LATCH_POS.1 - SPORE_PUFF_POS.1;
                let len = dx.hypot(dz).max(0.01);
                self.spore_fly.launch(
                    (SPORE_PUFF_POS.0, terrain(SPORE_PUFF_POS.0, SPORE_PUFF_POS.1) + 0.95, SPORE_PUFF_POS.1),
                    (dx / len * 9.8, 3.4, dz / len * 9.8),
                );
                hero.bump_rebound(4.5);
                play(Sfx::SquishBoing);
            }
        } else if self.latch_bridge_down == 0.0
            && (self.spore_fly.x - HANGING_LATCH_POS.0).hypot(self.spore_fly.z - HANGING_LATCH_POS.1) < 1.5
        {
            self.latch_bridge_down = 0.01;
            play(Sfx::LogSeesaw);
            play(Sfx::SwitchClick);
        }
        if self.latch_bridge_down > 0.0 {
            self.latch_bridge_down = (self.latch_bridge_down + dt * 1.4).min(1.0);
        }

        // === #10 Branch 2: Crumbling Stepping Stones + Shortcut ===
        for (i, &(cx, cz)) in CRUMBLE_STONES.iter().enumerate() {
            if self.crumble_timer[i] == 0.0 {
                if (hero.x - cx).hypot(hero.z - cz) < 0.78 && hero.height < 0.32 {
                    self.crumble_timer[i] = 0.01;
                    play(Sfx::StandingStone);
                }
            } else {
                self.crumble_timer[i] += dt;
                if self.crumble_timer[i] > 4.0 {
                    self.crumble_timer[i] = 0.0;
                }
            }
        }
        if !self.b2_shortcut && (hero.x - B2_SHORTCUT_START.0).hypot(hero.z - B2_SHORTCUT_START.1) < 0.85 {
            self.b2_shortcut = true;
            play(Sfx::StoneRoll);
        }
        if self.b2_shortcut {
            self.b2_shortcut_slide = (self.b2_shortcut_slide + dt * 1.3).min(1.0);
        }

        // === #11 Zone 3: Carry Flat Stone to Dewling's Dry Ledge ===
        if !self.flat_stone_placed && self.carried == CarriedProp::None {
            if (hero.x - FLAT_STONE_PICK.0).hypot(hero.z - FLAT_STONE_PICK.1) < 0.95 {
                self.carried = CarriedProp::FlatStone;
                play(Sfx::StandingStone);
            }
        }
        if !self.flat_stone_placed && self.carried == CarriedProp::FlatStone {
            if (hero.x - FLAT_STONE_SLOT.0).hypot(hero.z - FLAT_STONE_SLOT.1) < 1.15 {
                self.flat_stone_placed = true;
                self.carried = CarriedProp::None;
                play(Sfx::StoneRoll);
                play(Sfx::NpcCheer);
            }
        }

        // === #12 Zone 3: Two-Tier Domino Rolling Stones ===
        if !self.chain1_pushed {
            if (hero.x - CHAIN1_START.0).hypot(hero.z - CHAIN1_START.1) < 0.88 && hero.height < 0.4 {
                self.chain1_pushed = true;
                play(Sfx::StoneRoll);
            }
        } else if self.chain1_slide < 1.0 {
            self.chain1_slide = (self.chain1_slide + dt * 1.35).min(1.0);
            if self.chain1_slide >= 0.85 && self.chain2_slide == 0.0 {
                play(Sfx::StandingStone);
                play(Sfx::StoneRoll);
            }
        }
        if self.chain1_slide >= 0.85 && self.chain2_slide < 1.0 {
            self.chain2_slide = (self.chain2_slide + dt * 1.25).min(1.0);
            if self.chain2_slide >= 1.0 && !self.chain2_splashed {
                self.chain2_splashed = true;
                play(Sfx::WaterDrop);
            }
        }

        // === #13 Enemy 4: Moss-Leech (Jump-Bump pops it off seep wall into creek!) ===
        if !self.leech_fly.active {
            let d = (hero.x - LEECH_POS.0).hypot(hero.z - LEECH_POS.1);
            if d < 0.95 && jump_bump {
                let (nx, nz) = away_dir(hero.x, hero.z, LEECH_POS.0, LEECH_POS.1);
                self.leech_fly.launch(
                    (LEECH_POS.0, terrain(LEECH_POS.0, LEECH_POS.1) + 0.35, LEECH_POS.1),
                    (nx * 9.0, 5.4, nz * 9.0),
                );
                hero.bump_rebound(4.3);
                play(Sfx::WaterDrop);
                play(Sfx::SquishBoing);
            }
        }

        // === #14 Enemy 5: Puffshroom (periodic puff; Jump-Bump during deflated window sends it flying!) ===
        self.puff_phase = (self.puff_phase + dt * 0.45).fract();
        if !self.puff_fly.active {
            let d = (hero.x - PUFFSHROOM_POS.0).hypot(hero.z - PUFFSHROOM_POS.1);
            let puffing = self.puff_phase > 0.55 && self.puff_phase < 0.85;
            if d < 1.05 {
                if jump_bump && !puffing {
                    let (nx, nz) = away_dir(hero.x, hero.z, PUFFSHROOM_POS.0, PUFFSHROOM_POS.1);
                    self.puff_fly.launch(
                        (PUFFSHROOM_POS.0, terrain(PUFFSHROOM_POS.0, PUFFSHROOM_POS.1) + 0.42, PUFFSHROOM_POS.1),
                        (nx * 9.5, 5.6, nz * 9.5),
                    );
                    hero.bump_rebound(4.5);
                    play(Sfx::SquishBoing);
                } else if puffing && d < 1.85 {
                    let (nx, nz) = away_dir(PUFFSHROOM_POS.0, PUFFSHROOM_POS.1, hero.x, hero.z);
                    hero.vx += nx * 8.0 * dt;
                    hero.vz += nz * 8.0 * dt;
                }
            }
        }

        // === #16 Enemy 6: Branch 3 Snare Vine Spore-Node ===
        if !self.vine_fly.active {
            let d = (hero.x - VINE_POS.0).hypot(hero.z - VINE_POS.1);
            if d < 1.05 {
                if jump_bump {
                    let (nx, nz) = away_dir(hero.x, hero.z, VINE_POS.0, VINE_POS.1);
                    self.vine_fly.launch(
                        (VINE_POS.0, terrain(VINE_POS.0, VINE_POS.1) + 0.72, VINE_POS.1),
                        (nx * 9.2, 5.2, nz * 9.2),
                    );
                    hero.bump_rebound(4.4);
                    play(Sfx::SquishBoing);
                } else {
                    block_gate(hero, VINE_POS, 0.95);
                }
            }
        }

        // === #17 Branch 3: Root Lever Catapult ===
        if !self.lever_triggered
            && (hero.x - LEVER_POS.0).hypot(hero.z - LEVER_POS.1) < 1.05
            && hero.impact > 0.45
        {
            self.lever_triggered = true;
            play(Sfx::LogSeesaw);
        }
        if self.lever_triggered {
            self.lever_anim = (self.lever_anim + dt * 1.4).min(1.0);
        }

        // === #18 Branch 3: Rolling Thorn Burr Lane + Hardwood Wedge Pickup ===
        self.burr_t = (self.burr_t + dt * 0.24).fract();
        let (bx, bz) = lerp2(BURR_LANE_START, BURR_LANE_END, self.burr_t);
        if !self.burr_bounced.active && (hero.x - bx).hypot(hero.z - bz) < 0.88 && jump_bump {
            let (nx, nz) = away_dir(hero.x, hero.z, bx, bz);
            self.burr_bounced.launch((bx, terrain(bx, bz) + 0.35, bz), (nx * 10.2, 4.8, nz * 10.2));
            hero.bump_rebound(4.2);
            play(Sfx::EarthThud);
        }
        if self.burr_bounced.done {
            self.burr_bounced.active = false;
            self.burr_bounced.done = false;
        }
        if !self.wedge_taken && !self.wedge_locked && self.carried == CarriedProp::None {
            if (hero.x - ROOT_HOLLOW_POS.0).hypot(hero.z - ROOT_HOLLOW_POS.1) < 1.05 {
                self.wedge_taken = true;
                self.carried = CarriedProp::HardwoodWedge;
                play(Sfx::LogSeesaw);
                play(Sfx::SwitchClick);
            }
        }

        // === #19 Branch 3: Deadfall One-Way Shortcut Log ===
        if !self.deadfall_toppled && (hero.x - DEADFALL_PUSH.0).hypot(hero.z - DEADFALL_PUSH.1) < 1.05 {
            self.deadfall_toppled = true;
            play(Sfx::LogSeesaw);
        }
        if self.deadfall_toppled {
            self.deadfall_anim = (self.deadfall_anim + dt * 1.15).min(1.0);
        }

        // === #15 / #20 Zone 4: Lock Hardwood Wedge + Clear 2 Cobbles + Escort Dewling ===
        if !self.wedge_locked && self.carried == CarriedProp::HardwoodWedge {
            if (hero.x - SEESAW_PIVOT.0).hypot(hero.z - SEESAW_PIVOT.1) < 1.35 {
                self.wedge_locked = true;
                self.carried = CarriedProp::None;
                play(Sfx::LogSeesaw);
                play(Sfx::SwitchClick);
            }
        }
        let cobble_pos = [
            (SEESAW_FAR.0 + 0.25, SEESAW_FAR.1 + 0.16),
            (SEESAW_FAR.0 - 0.15, SEESAW_FAR.1 - 0.18),
        ];
        for k in 0..2 {
            if !self.cobbles_cleared[k] {
                if (hero.x - cobble_pos[k].0).hypot(hero.z - cobble_pos[k].1) < 0.85 && hero.height < 0.45 {
                    self.cobbles_cleared[k] = true;
                    play(Sfx::StoneRoll);
                    play(Sfx::WaterDrop);
                }
            } else {
                self.cobble_fall[k] = (self.cobble_fall[k] + dt * 2.4).min(1.0);
            }
        }
        let all_cobbles_off = self.cobbles_cleared[0] && self.cobbles_cleared[1];
        let (u, d) = seg_project(hero.x, hero.z, SEESAW_NEAR, SEESAW_FAR);
        let on_seesaw = d < 0.78 && (-0.06..=1.06).contains(&u) && hero.height < 0.45;
        let target_ang = if !all_cobbles_off {
            0.22
        } else if !self.wedge_locked {
            if on_seesaw {
                (u - 0.5) * 0.48 + (t * 6.5).sin() * 0.06
            } else {
                0.14 + (t * 2.2).sin() * 0.04
            }
        } else if on_seesaw {
            (u - 0.5) * 0.28
        } else {
            0.04
        };
        let delta_ang = (target_ang - self.seesaw_angle).abs();
        self.seesaw_angle += (target_ang - self.seesaw_angle) * (1. - (-6.5 * dt).exp());
        if delta_ang > 0.08 && self.seesaw_creak_cd <= 0. && all_cobbles_off {
            self.seesaw_creak_cd = 0.85;
            play(Sfx::LogSeesaw);
        }
        // Streamlined escort: once wedge is locked & cobbles cleared, stepping anywhere onto the seesaw lets Dewling cross!
        if !self.dew_revived && all_cobbles_off && self.wedge_locked {
            if on_seesaw {
                self.seesaw_progress = (self.seesaw_progress + dt * 0.48).min(1.0);
            } else if self.seesaw_progress > 0.05 && self.seesaw_progress < 0.90 {
                self.seesaw_progress = (self.seesaw_progress - dt * 0.35).max(0.0);
            }
            if self.seesaw_progress >= 0.96 {
                self.dew_revived = true;
                play(Sfx::NpcCheer);
                play(Sfx::WaterDrop);
            }
        }

        // === #21 Zone 5: Tri-Tone Stone Chimes (sequence: 0 -> 2 -> 1) ===
        let order = [0usize, 2, 1];
        if !self.chime_solved {
            for (idx, &(cx, cz)) in CHIME_POS.iter().enumerate() {
                if (hero.x - cx).hypot(hero.z - cz) < 0.85 && self.chime_cd[idx] <= 0.0 {
                    self.chime_cd[idx] = 0.7;
                    play(Sfx::StandingStone);
                    if order[self.chime_step] == idx {
                        self.chime_step += 1;
                        if self.chime_step >= 3 {
                            self.chime_solved = true;
                            play(Sfx::LearnChord);
                            play(Sfx::StoneRoll);
                        }
                    } else {
                        self.chime_step = if idx == order[0] { 1 } else { 0 };
                    }
                }
            }
            block_gate(hero, CHIME_GATE_POS, 1.45);
        } else {
            self.chime_gate_anim = (self.chime_gate_anim + dt * 1.1).min(1.0);
        }

        // === #22 Zone 5: Dual Pressure Moss Pads (Dewling + Hero simultaneously) ===
        if !self.dual_solved {
            let dew_on = (dew_pos.0 - DUAL_PAD_DEW.0).hypot(dew_pos.1 - DUAL_PAD_DEW.1) < 1.35;
            let hero_on = (hero.x - DUAL_PAD_HERO.0).hypot(hero.z - DUAL_PAD_HERO.1) < 1.05 && hero.height < 0.3;
            if dew_on && hero_on {
                self.dual_solved = true;
                play(Sfx::SwitchClick);
                play(Sfx::StoneRoll);
            }
            block_gate(hero, DUAL_GATE_POS, 1.45);
        } else {
            self.dual_gate_anim = (self.dual_gate_anim + dt * 1.1).min(1.0);
        }

        // === #23 Enemy 7: Horned Rock-Ram (charges wall -> stuns 3s -> Jump-Bump side launch!) ===
        if !self.ram_fly.active {
            let d = (hero.x - self.ram_x).hypot(hero.z - self.ram_z);
            if self.ram_stun > 0.0 {
                if d < 1.15 && jump_bump {
                    let (nx, nz) = away_dir(hero.x, hero.z, self.ram_x, self.ram_z);
                    self.ram_fly.launch(
                        (self.ram_x, terrain(self.ram_x, self.ram_z) + 0.4, self.ram_z),
                        (nx * 10.5, 5.2, nz * 10.5),
                    );
                    hero.bump_rebound(4.6);
                    play(Sfx::EarthThud);
                }
            } else if d < 4.5 && self.ram_charge_cd <= 0.0 {
                // Rush briefly, then bonk into canyon wall and get stunned!
                self.ram_stun = 3.2;
                self.ram_charge_cd = 4.2;
                play(Sfx::EarthThud);
            } else if d < 0.95 {
                push_hero_out(hero, self.ram_x, self.ram_z, 1.05);
            }
        }

        // === #24 Branch 4: Slow-Walk Shy Moss-Shell Critter ===
        if !self.turtle_bridge {
            let d_turt = (hero.x - self.turtle_x).hypot(hero.z - self.turtle_z);
            let shy_goal = if d_turt < 3.6 && hero_speed > 1.55 { 1.0 } else { 0.0 };
            self.turtle_shy += (shy_goal - self.turtle_shy) * (1. - (-6.0 * dt).exp());
            if !self.driftwood_nudged
                && (hero.x - DRIFTWOOD_POS.0).hypot(hero.z - DRIFTWOOD_POS.1) < 1.05
                && hero_speed <= 1.55
                && self.turtle_shy < 0.55
            {
                self.driftwood_nudged = true;
                self.turtle_bridge = true;
                play(Sfx::NpcCheer);
                play(Sfx::WaterDrop);
            }
        } else {
            self.turtle_shy *= 0.9;
            self.turtle_x += (TURTLE_BRIDGE.0 - self.turtle_x) * (1. - (-2.2 * dt).exp());
            self.turtle_z += (TURTLE_BRIDGE.1 - self.turtle_z) * (1. - (-2.2 * dt).exp());
        }

        // === #25 Zone 6: Narrow Wet Fissure squish-bounce (Ch.1 Water Form foreshadowing!) ===
        let d_fis = (hero.x - FISSURE_POS.0).hypot(hero.z - FISSURE_POS.1);
        if d_fis < 0.95 && hero.height < 0.45 && self.fissure_cd <= 0.0 {
            self.fissure_cd = 1.45;
            hero.squish = 1.0;
            let (nx, nz) = away_dir(FISSURE_POS.0, FISSURE_POS.1, hero.x, hero.z);
            hero.vx = nx * 3.0;
            hero.vz = nz * 3.0;
            hero.lift_speed = -4.2;
            play(Sfx::SquishBoing);
            if !self.fissure_tried {
                self.fissure_tried = true;
                self.fissure_just_triggered = true;
            }
        }

        // === #27 Enemy 8: Snap-Crab Elite (Branch 5: 2 Jump-Bumps unlock Pierced Resonant Stone!) ===
        if self.crab_hits < 2 {
            let d = (hero.x - CRAB_HOME.0).hypot(hero.z - CRAB_HOME.1);
            if d < 3.8 && self.crab_exposed <= 0.0 && self.crab_cd <= 0.0 {
                self.crab_exposed = 2.4;
                self.crab_cd = 3.2;
                play(Sfx::StandingStone);
            }
            if d < 1.35 && jump_bump && self.crab_exposed > 0.0 {
                self.crab_hits += 1;
                self.crab_exposed = 0.0;
                hero.bump_rebound(4.8);
                play(Sfx::EarthThud);
                if self.crab_hits >= 2 {
                    self.crab_fly.launch(
                        (CRAB_HOME.0, terrain(CRAB_HOME.0, CRAB_HOME.1) + 0.45, CRAB_HOME.1),
                        (-9.5, 5.2, 6.2),
                    );
                    play(Sfx::LearnChord);
                }
            } else if d < 1.05 {
                push_hero_out(hero, CRAB_HOME.0, CRAB_HOME.1, 1.12);
            }
        } else if !self.resonant_taken && !self.resonance_unlocked && self.carried == CarriedProp::None {
            if (hero.x - SW_COVE_CENTER.0).hypot(hero.z - SW_COVE_CENTER.1) < 1.25 {
                self.resonant_taken = true;
                self.carried = CarriedProp::ResonantStone;
                play(Sfx::StandingStone);
            }
        }

        // === #29 Zone 7: Twin Resonant Standing Pillars -> blast away Cliff Blockage! ===
        if !self.resonance_unlocked && self.carried == CarriedProp::ResonantStone {
            if (hero.x - RESONANCE_PILLAR_POS.0).hypot(hero.z - RESONANCE_PILLAR_POS.1) < 1.35 {
                self.resonance_unlocked = true;
                self.carried = CarriedProp::None;
                self.resonance_pulse = 1.0;
                self.resonance_just_opened = true;
                play(Sfx::StandingStone);
                play(Sfx::LearnChord);
                play(Sfx::StoneRoll);
            }
        }
        if self.resonance_unlocked {
            self.resonance_anim = (self.resonance_anim + dt * 0.85).min(1.0);
        } else {
            block_gate(hero, CLIFF_BLOCKAGE_POS, 1.55);
        }

        // === #30 Zone 7: Vine-Suspended Pendulum Rock (3 Jump-Bumps smash wall to Branch 6!) ===
        let swing_ang = (t * (1.7 + self.pendulum_level as f32 * 0.35)).sin() * (0.45 + self.pendulum_level as f32 * 0.25);
        let px = PENDULUM_POS.0 + swing_ang.sin() * 1.4;
        let pz = PENDULUM_POS.1 + swing_ang.cos() * 0.3;
        if !self.pendulum_wall_broken && (hero.x - px).hypot(hero.z - pz) < 1.15 && jump_bump && self.pendulum_cd <= 0.0 {
            self.pendulum_cd = 0.55;
            self.pendulum_level = (self.pendulum_level + 1).min(3);
            hero.bump_rebound(4.4);
            play(Sfx::StoneRoll);
            if self.pendulum_level >= 3 {
                self.pendulum_wall_broken = true;
                play(Sfx::EarthThud);
            }
        }
        if !self.pendulum_wall_broken {
            block_gate(hero, PENDULUM_WALL_POS, 1.35);
        }

        // === #31 Branch 6: Leeward Wind-Whistle Spur ===
        if (hero.x - WIND_WHISTLE_POS.0).hypot(hero.z - WIND_WHISTLE_POS.1) < 1.35
            && hero_speed < 0.5
            && self.whistle_cd <= 0.0
        {
            self.whistle_cd = 7.5;
            self.whistle_heard = true;
            play(Sfx::WindWhoosh);
            if env.breeze_intensity() < 0.25 {
                env.trigger_breeze();
            }
        }

        // === #32 Enemy 9: Bramble Core Boss (Bumble-Moth rebound + Jump-Bump 3 suspended pods!) ===
        self.moth_bob = (t * 2.8).sin() * 0.28;
        if !self.boss_cleared {
            // Helper Bumble-Moth: Jump-Bumping gives high upward boost to reach elevated pods!
            if (hero.x - MOTH_POS.0).hypot(hero.z - MOTH_POS.1) < 1.15 && jump_bump && self.moth_cd <= 0.0 {
                self.moth_cd = 0.45;
                hero.bump_rebound(7.2);
                play(Sfx::SquishBoing);
            }
            for (i, &(bx, bz, bh)) in BRAMBLE_PODS.iter().enumerate() {
                if !self.pods_fly[i].active {
                    let d = (hero.x - bx).hypot(hero.z - bz);
                    let hero_top = hero.height + 0.65;
                    if d < 1.25 && jump_bump && hero_top >= bh - 0.55 {
                        let (nx, nz) = away_dir(hero.x, hero.z, bx, bz);
                        self.pods_fly[i].launch((bx, terrain(bx, bz) + bh, bz), (nx * 10.5, 5.5, nz * 10.5));
                        hero.bump_rebound(5.0);
                        play(Sfx::BossCore);
                    }
                }
            }
            if self.pods_fly.iter().all(|p| p.active) {
                self.boss_cleared = true;
                self.boss_just_cleared = true;
                play(Sfx::LearnChord);
                play(Sfx::StageClear);
            } else {
                block_gate(hero, BRAMBLE_GATE_POS, 1.65);
            }
        }

        // === #33 Hidden Branch A: 3 River-Etched Pebbles -> Ancient Relief Alcove ===
        for i in 0..3 {
            if !self.pebbles_found[i] {
                let (px, pz) = PEBBLE_POS[i];
                if (hero.x - px).hypot(hero.z - pz) < 0.95 {
                    self.pebbles_found[i] = true;
                    play(Sfx::StandingStone);
                    if self.pebbles_found.iter().all(|&f| f) {
                        play(Sfx::LearnChord);
                        play(Sfx::StoneRoll);
                    }
                }
            }
        }
        if self.pebbles_found.iter().all(|&f| f) {
            let prev = self.alcove_open;
            self.alcove_open = (self.alcove_open + dt * 0.75).min(1.0);
            if prev < 0.5 && self.alcove_open >= 0.5 {
                self.alcove_just_opened = true;
            }
        }

        // Synchronize carried prop weight (#28 encumbered return lowers pace & jump)
        hero.carry_weight = match self.carried {
            CarriedProp::None => 0.0,
            CarriedProp::FlatStone => 0.14,
            CarriedProp::HardwoodWedge => 0.18,
            CarriedProp::ResonantStone => 1.0,
        };
    }

    pub fn draw(&self, t: f32, use_tripo_props: bool) {
        // #3 Ridge stone
        if !use_tripo_props {
            draw_rolling_stone(RIDGE_STONE_START, RIDGE_STONE_END, self.ridge_slide, 0.48);
        }
        // #4 Enemy 1: Brittle Burr
        if !self.pod_fly.done {
            let p = if self.pod_fly.active {
                V::new(self.pod_fly.x, self.pod_fly.y, self.pod_fly.z)
            } else {
                V::new(BRITTLE_POD_POS.0, terrain(BRITTLE_POD_POS.0, BRITTLE_POD_POS.1) + 0.36, BRITTLE_POD_POS.1)
            };
            draw_enemy_orb(p, 0.42, rgb(0xb8683a), rgb(0xffe198), t);
        }
        // #5 Bounce-Cap Mushrooms
        if !use_tripo_props {
            for (i, &(mx, mz)) in MUSHROOMS.iter().enumerate() {
                let y = terrain(mx, mz);
                let s = 1.0 + self.shroom_pulse[i] * 0.25;
                unsafe {
                    rl::DrawCylinderEx(V::new(mx, y, mz), V::new(mx, y + 0.36 * s, mz), 0.14, 0.12, 8, rgb(0xe7dec8));
                    rl::DrawSphereEx(V::new(mx, y + 0.40 * s, mz), 0.44 * s, 10, 8, rgb(0xd46a4e));
                }
            }
        }
        // #6 Pressure pad & counterweight stone + raised slab
        let py = terrain(PAD_POS.0, PAD_POS.1);
        unsafe {
            rl::DrawCylinder(V::new(PAD_POS.0, py + 0.04, PAD_POS.1), 0.72, 0.75, 0.08, 12, if self.weight_on_pad { rgb(0x88c488) } else { rgb(0x9a9f98) });
        }
        if !use_tripo_props {
            draw_rolling_stone(WEIGHT_STONE_START, PAD_POS, self.weight_slide, 0.46);
        }
        if self.weight_slide > 0.2 {
            let wy = terrain(WEIGHT_BRIDGE_POS.0, WEIGHT_BRIDGE_POS.1) - 0.3 + 0.65 * self.weight_slide;
            draw_slab(V::new(WEIGHT_BRIDGE_POS.0, wy, WEIGHT_BRIDGE_POS.1), 1.25, 0.22, 1.15, rgb(0x9ea59a));
        }
        // #7 Enemy 2: Pebble-Beetle + twig barrier
        if !self.beetle_fly.done {
            let p = if self.beetle_fly.active {
                V::new(self.beetle_fly.x, self.beetle_fly.y, self.beetle_fly.z)
            } else {
                let hop = (t * 4.5).sin().abs() * 0.10;
                V::new(BEETLE_START.0, terrain(BEETLE_START.0, BEETLE_START.1) + 0.28 + hop, BEETLE_START.1)
            };
            draw_enemy_orb(p, 0.36, rgb(0x527a68), rgb(0xd4f2a6), t * 1.4);
        }
        if !self.beetle_wall_broken {
            draw_barrier_gate(BEETLE_BARRIER, rgb(0x6e4e34));
        }
        // #8 Cracked Slab
        if !self.slab_broken && !use_tripo_props {
            let sy = terrain(CRACKED_SLAB_POS.0, CRACKED_SLAB_POS.1);
            draw_slab(V::new(CRACKED_SLAB_POS.0, sy + 0.14, CRACKED_SLAB_POS.1), 1.05, 0.18, 0.95, rgb(0xc4b79c));
        }
        // #9 Enemy 3: Floating Spore-Puff + Hanging Bridge
        if !self.spore_fly.done {
            let p = if self.spore_fly.active {
                V::new(self.spore_fly.x, self.spore_fly.y, self.spore_fly.z)
            } else {
                V::new(SPORE_PUFF_POS.0, terrain(SPORE_PUFF_POS.0, SPORE_PUFF_POS.1) + 0.92 + (t * 2.8).sin() * 0.14, SPORE_PUFF_POS.1)
            };
            draw_enemy_orb(p, 0.34, rgb(0xe6d47a), rgb(0xfffbe0), t * 1.2);
        }
        if self.latch_bridge_down > 0.02 {
            let (ax, az) = (1.2_f32, 26.8_f32);
            let (bx, bz) = (-3.8_f32, 25.4_f32);
            let ya = terrain(ax, az) + 0.24;
            let yb = terrain(bx, bz) + 0.24 + (1.0 - self.latch_bridge_down) * 2.4;
            unsafe {
                rl::DrawCylinderEx(V::new(ax, ya, az), V::new(bx, yb, bz), 0.34, 0.32, 8, rgb(0x8a7d68));
            }
        }
        // #10 Branch 2 Crumbling stones + shortcut
        if !use_tripo_props {
            for (i, &(cx, cz)) in CRUMBLE_STONES.iter().enumerate() {
                if self.crumble_timer[i] < 0.8 {
                    let shake = if self.crumble_timer[i] > 0.0 { (t * 45.0).sin() * 0.08 } else { 0.0 };
                    draw_slab(V::new(cx + shake, terrain(cx, cz) + 0.24, cz), 0.78, 0.18, 0.78, rgb(0xb8ad98));
                }
            }
            draw_rolling_stone(B2_SHORTCUT_START, B2_SHORTCUT_END, self.b2_shortcut_slide, 0.52);
        }

        // #11 Flat stone pick/slot
        if !self.flat_stone_placed && self.carried != CarriedProp::FlatStone {
            draw_slab(V::new(FLAT_STONE_PICK.0, terrain(FLAT_STONE_PICK.0, FLAT_STONE_PICK.1) + 0.16, FLAT_STONE_PICK.1), 0.45, 0.14, 0.40, rgb(0xd2c8b0));
        } else if self.flat_stone_placed {
            draw_slab(V::new(FLAT_STONE_SLOT.0, terrain(FLAT_STONE_SLOT.0, FLAT_STONE_SLOT.1) + 0.22, FLAT_STONE_SLOT.1), 0.58, 0.18, 0.52, rgb(0xd2c8b0));
        }
        // #12 Domino boulders
        if !use_tripo_props {
            draw_rolling_stone(CHAIN1_START, CHAIN1_END, self.chain1_slide, 0.48);
            draw_rolling_stone(CHAIN2_START, CHAIN2_END, self.chain2_slide, 0.52);
        }

        // #13 Enemy 4: Moss-Leech
        if !self.leech_fly.done {
            let p = if self.leech_fly.active {
                V::new(self.leech_fly.x, self.leech_fly.y, self.leech_fly.z)
            } else {
                V::new(LEECH_POS.0, terrain(LEECH_POS.0, LEECH_POS.1) + 0.30, LEECH_POS.1)
            };
            draw_enemy_orb(p, 0.36, rgb(0x4c7c72), rgb(0xa8f2de), t * 2.0);
        }
        // #14 Enemy 5: Puffshroom
        if !self.puff_fly.done {
            let puffing = self.puff_phase > 0.55 && self.puff_phase < 0.85;
            let p = if self.puff_fly.active {
                V::new(self.puff_fly.x, self.puff_fly.y, self.puff_fly.z)
            } else {
                V::new(PUFFSHROOM_POS.0, terrain(PUFFSHROOM_POS.0, PUFFSHROOM_POS.1) + 0.38, PUFFSHROOM_POS.1)
            };
            let r = if puffing { 0.48 } else { 0.32 };
            draw_enemy_orb(p, r, if puffing { rgb(0xb85a68) } else { rgb(0x886878) }, rgb(0xf8dce6), t);
        }

        // #15/#20 Seesaw, Wedge & Dewling's Seepage Pool
        draw_seesaw(self.seesaw_angle, self.wedge_locked, &self.cobbles_cleared, &self.cobble_fall, use_tripo_props);
        unsafe {
            rl::DrawCylinder(
                V::new(SEEPAGE_POOL.0, terrain(SEEPAGE_POOL.0, SEEPAGE_POOL.1) + 0.04, SEEPAGE_POOL.1),
                1.15,
                1.22,
                0.04,
                16,
                rgb(0x7ad8e8),
            );
        }
        if !self.wedge_taken && !self.wedge_locked {
            let wy = terrain(ROOT_HOLLOW_POS.0, ROOT_HOLLOW_POS.1) + 0.28 + (t * 2.2).sin() * 0.03;
            draw_wedge_mesh(V::new(ROOT_HOLLOW_POS.0, wy, ROOT_HOLLOW_POS.1), 1.3);
        }

        // #16 Enemy 6: Snare Vine Spore-Node
        if !self.vine_fly.done {
            let p = if self.vine_fly.active {
                V::new(self.vine_fly.x, self.vine_fly.y, self.vine_fly.z)
            } else {
                let sw = (t * 2.4).sin() * 0.25;
                V::new(VINE_POS.0 + sw, terrain(VINE_POS.0, VINE_POS.1) + 0.72, VINE_POS.1)
            };
            if !self.vine_fly.active {
                unsafe {
                    rl::DrawCylinderEx(V::new(VINE_POS.0, terrain(VINE_POS.0, VINE_POS.1), VINE_POS.1), p, 0.14, 0.08, 7, rgb(0x4f683a));
                }
            }
            draw_enemy_orb(p, 0.32, rgb(0xd4a83e), rgb(0xfff6b8), t * 2.2);
        }

        // #17 Root lever
        let ly = terrain(LEVER_POS.0, LEVER_POS.1);
        let tilt = 0.45 - 0.90 * self.lever_anim;
        unsafe {
            rl::DrawCylinderEx(
                V::new(LEVER_POS.0 - 1.1, ly + 0.15 + tilt, LEVER_POS.1),
                V::new(LEVER_POS.0 + 1.1, ly + 0.15 - tilt, LEVER_POS.1),
                0.18, 0.15, 7, rgb(0x6d4e34),
            );
        }
        // #18 Rolling Thorn Burr
        let burr_pos = if self.burr_bounced.active {
            V::new(self.burr_bounced.x, self.burr_bounced.y, self.burr_bounced.z)
        } else {
            let (bx, bz) = lerp2(BURR_LANE_START, BURR_LANE_END, self.burr_t);
            V::new(bx, terrain(bx, bz) + 0.35, bz)
        };
        draw_enemy_orb(burr_pos, 0.36, rgb(0x8e4c36), rgb(0xffcfa0), t * 3.0);

        // #19 Deadfall shortcut
        if !use_tripo_props {
            let u = smooth(0., 1., self.deadfall_anim);
            let a = V::new(DEADFALL_PUSH.0, terrain(DEADFALL_PUSH.0, DEADFALL_PUSH.1) + 0.34, DEADFALL_PUSH.1);
            let b_rest = V::new(DEADFALL_END.0, terrain(DEADFALL_END.0, DEADFALL_END.1) + 0.24, DEADFALL_END.1);
            let b_up = a + V::new(-2.4, 2.2, 0.6);
            unsafe {
                rl::DrawCylinderEx(a, b_up.lerp(b_rest, u), 0.28, 0.22, 8, rgb(0x6b4b32));
            }
        }

        // #21 Tri-Tone Stone Chimes & Gate
        if !use_tripo_props {
            for (i, &(cx, cz)) in CHIME_POS.iter().enumerate() {
                let h = 1.1 + i as f32 * 0.35;
                let lit = self.chime_solved || i < self.chime_step;
                let col = if lit { rgb(0xaee6d8) } else { rgb(0x889492) };
                unsafe {
                    rl::DrawCylinderEx(V::new(cx, terrain(cx, cz), cz), V::new(cx, terrain(cx, cz) + h, cz), 0.22, 0.18, 8, col);
                }
            }
        }
        if self.chime_gate_anim < 0.95 {
            draw_barrier_gate(CHIME_GATE_POS, rgb(0x7c8684));
        }
        // #22 Dual Pressure Moss Pads & Gate
        for &(px, pz, col) in &[
            (DUAL_PAD_DEW.0, DUAL_PAD_DEW.1, rgb(0x62a864)),
            (DUAL_PAD_HERO.0, DUAL_PAD_HERO.1, rgb(0xb8a878)),
        ] {
            unsafe {
                rl::DrawCylinder(V::new(px, terrain(px, pz) + 0.04, pz), 0.78, 0.80, 0.08, 12, col);
            }
        }
        if self.dual_gate_anim < 0.95 {
            draw_barrier_gate(DUAL_GATE_POS, rgb(0x727e7d));
        }
        // #23 Enemy 7: Horned Rock-Ram
        if !self.ram_fly.done {
            let p = if self.ram_fly.active {
                V::new(self.ram_fly.x, self.ram_fly.y, self.ram_fly.z)
            } else {
                V::new(self.ram_x, terrain(self.ram_x, self.ram_z) + 0.42, self.ram_z)
            };
            let col = if self.ram_stun > 0.0 { rgb(0xd4b65c) } else { rgb(0x7a6258) };
            draw_enemy_orb(p, 0.44, col, rgb(0xffe8a0), t * 2.5);
        }
        // #24 Branch 4: Shy Moss-Shell Critter
        draw_moss_shell(self.turtle_x, self.turtle_z, self.turtle_shy, self.turtle_bridge, self.driftwood_nudged, t);
        // #25 Narrow Wet Fissure
        draw_narrow_fissure(t, use_tripo_props);
        // #26 Sunbeam Flagstones
        if !use_tripo_props {
            for &(sx, sz) in &SUNBEAM_STONES {
                draw_slab(V::new(sx, terrain(sx, sz) + 0.14, sz), 0.88, 0.16, 0.88, rgb(0xd8cfa8));
            }
        }
        // #27 Enemy 8: Snap-Crab Elite + Resonant Stone
        if !self.crab_fly.done {
            let p = if self.crab_fly.active {
                V::new(self.crab_fly.x, self.crab_fly.y, self.crab_fly.z)
            } else {
                V::new(CRAB_HOME.0, terrain(CRAB_HOME.0, CRAB_HOME.1) + 0.46, CRAB_HOME.1)
            };
            let col = if self.crab_exposed > 0.0 { rgb(0xe0824a) } else { rgb(0x9a4638) };
            draw_enemy_orb(p, 0.56, col, rgb(0xffd296), t * 2.0);
        }
        if !use_tripo_props && !self.resonant_taken && !self.resonance_unlocked {
            let cy = terrain(SW_COVE_CENTER.0, SW_COVE_CENTER.1) + 0.34 + (t * 2.0).sin() * 0.03;
            draw_resonant_torus(V::new(SW_COVE_CENTER.0, cy, SW_COVE_CENTER.1));
        }
        // #29 Twin Pillars & Cliff Blockage
        if !use_tripo_props && self.resonance_unlocked {
            let (px, pz) = RESONANCE_PILLAR_POS;
            draw_resonant_torus(V::new(px, terrain(px, pz) + 0.38, pz));
        }
        if self.resonance_anim < 0.96 {
            draw_barrier_gate(CLIFF_BLOCKAGE_POS, rgb(0x7c8682));
        }
        // #30 Pendulum Rock + Wall
        let swing_ang = (t * (1.7 + self.pendulum_level as f32 * 0.35)).sin() * (0.45 + self.pendulum_level as f32 * 0.25);
        let ptop = V::new(PENDULUM_POS.0, terrain(PENDULUM_POS.0, PENDULUM_POS.1) + 3.2, PENDULUM_POS.1);
        let pbot = V::new(PENDULUM_POS.0 + swing_ang.sin() * 1.4, terrain(PENDULUM_POS.0, PENDULUM_POS.1) + 0.72, PENDULUM_POS.1 + swing_ang.cos() * 0.3);
        unsafe {
            rl::DrawCylinderEx(ptop, pbot, 0.05, 0.05, 6, rgb(0x5b6c3e));
            rl::DrawSphereEx(pbot, 0.46, 10, 8, rgb(0x88928e));
        }
        if !self.pendulum_wall_broken {
            draw_barrier_gate(PENDULUM_WALL_POS, rgb(0x9e927c));
        }
        // #32 Enemy 9: Bramble Core Boss (Bumble-Moth + 3 Suspended Pods + Gate)
        if !self.boss_cleared {
            let mp = V::new(MOTH_POS.0, terrain(MOTH_POS.0, MOTH_POS.1) + 0.95 + self.moth_bob, MOTH_POS.1);
            draw_enemy_orb(mp, 0.32, rgb(0xe8e4a8), rgb(0xffffff), t * 3.5);
            if !use_tripo_props {
                draw_barrier_gate(BRAMBLE_GATE_POS, rgb(0x4c5e3a));
            }
        }
        for (i, &(bx, bz, bh)) in BRAMBLE_PODS.iter().enumerate() {
            if !self.pods_fly[i].done {
                let p = if self.pods_fly[i].active {
                    V::new(self.pods_fly[i].x, self.pods_fly[i].y, self.pods_fly[i].z)
                } else {
                    V::new(bx, terrain(bx, bz) + bh + (t * 2.2 + i as f32).sin() * 0.12, bz)
                };
                draw_enemy_orb(p, 0.38, rgb(0xd4623c), rgb(0xffe69a), t * 2.0 + i as f32);
            }
        }
        // #33 3 River-Etched Pebbles + Relief Alcove
        if !use_tripo_props {
            for (i, &(px, pz)) in PEBBLE_POS.iter().enumerate() {
                if !self.pebbles_found[i] {
                    let py = terrain(px, pz) + 0.20 + (t * 2.5 + i as f32).sin() * 0.03;
                    unsafe {
                        rl::DrawSphereEx(V::new(px, py, pz), 0.22, 10, 8, rgb(0xd8f2e8));
                    }
                }
            }
        }
        let (ax, az) = RELIEF_ALCOVE_POS;
        let ay = terrain(ax, az);
        if self.alcove_open < 0.96 {
            let col = if use_tripo_props { rgb(0x7c8a86) } else { rgb(0x748870) };
            unsafe {
                rl::DrawCube(
                    V::new(ax + self.alcove_open * 1.5, ay + 0.44, az + 0.04),
                    1.18,
                    0.96,
                    0.34,
                    col,
                );
            }
        } else {
            let cols = [rgb(0x7cd8e6), rgb(0xd4eadf), rgb(0xe6b57c), rgb(0xa89b7e)];
            for i in 0..4 {
                unsafe {
                    rl::DrawSphereEx(V::new(ax + (i as f32 - 1.5) * 0.32, ay + 0.65, az - 0.15), 0.11, 8, 8, cols[i]);
                }
            }
        }
    }
}

pub fn lerp2(a: (f32, f32), b: (f32, f32), u: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
}

pub fn seg_project(x: f32, z: f32, a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dz * dz).max(0.0001);
    let u = ((x - a.0) * dx + (z - a.1) * dz) / len2;
    let cx = a.0 + dx * u.clamp(0., 1.);
    let cz = a.1 + dz * u.clamp(0., 1.);
    (u, (x - cx).hypot(z - cz))
}

fn away_dir(fx: f32, fz: f32, tx: f32, tz: f32) -> (f32, f32) {
    let dx = tx - fx;
    let dz = tz - fz;
    let len = dx.hypot(dz);
    if len > 0.01 { (dx / len, dz / len) } else { (1.0, 0.0) }
}

fn push_hero_out(hero: &mut Hero, cx: f32, cz: f32, min_d: f32) {
    let dx = hero.x - cx;
    let dz = hero.z - cz;
    let d = dx.hypot(dz);
    if d < min_d && d > 0.0001 {
        let nx = dx / d;
        let nz = dz / d;
        hero.x = cx + nx * min_d;
        hero.z = cz + nz * min_d;
        let inward = (hero.vx * nx + hero.vz * nz).min(0.0);
        hero.vx -= inward * nx;
        hero.vz -= inward * nz;
    }
}

fn block_gate(hero: &mut Hero, pos: (f32, f32), rad: f32) {
    let d = (hero.x - pos.0).hypot(hero.z - pos.1);
    if d < rad + hero.radius() && hero.height < 1.35 {
        push_hero_out(hero, pos.0, pos.1, rad + hero.radius());
    }
}

fn draw_enemy_orb(pos: V, r: f32, body: Color, crest: Color, t: f32) {
    let p = 1.0 + 0.06 * (t * 4.5).sin();
    unsafe {
        rl::DrawSphereEx(pos, r * p, 12, 10, body);
        rl::DrawSphereEx(pos + V::new(0., r * 0.72, 0.), r * 0.42, 8, 8, crest);
    }
}

fn draw_slab(center: V, hw: f32, hy: f32, hl: f32, col: Color) {
    unsafe {
        rl::DrawCube(center, hw * 2.0, hy * 2.0, hl * 2.0, col);
        rl::DrawCubeWires(center, hw * 2.0, hy * 2.0, hl * 2.0, tint(col, 0.72));
    }
}

fn draw_barrier_gate(pos: (f32, f32), col: Color) {
    let y = terrain(pos.0, pos.1);
    unsafe {
        for ox in [-0.55_f32, 0.0, 0.55] {
            rl::DrawSphereEx(V::new(pos.0 + ox, y + 0.52, pos.1 - ox * 0.3), 0.56, 8, 8, col);
        }
    }
}

fn draw_rolling_stone(start: (f32, f32), end: (f32, f32), slide: f32, r: f32) {
    let u = smooth(0., 1., slide);
    let (x, z) = lerp2(start, end, u);
    let y = terrain(x, z) + r * 0.75 + (u * PI).sin() * 0.12;
    unsafe {
        rl::DrawSphereEx(V::new(x, y, z), r, 10, 10, rgb(0xc2c4b4));
    }
}

pub fn draw_wedge_mesh(center: V, scale: f32) {
    unsafe {
        rl::DrawCube(center, 0.48 * scale, 0.22 * scale, 0.26 * scale, rgb(0xd49d5e));
    }
}

pub fn draw_resonant_torus(center: V) {
    let segs = 12usize;
    for i in 0..segs {
        let a0 = i as f32 * TAU / segs as f32;
        let a1 = (i + 1) as f32 * TAU / segs as f32;
        let p0 = center + V::new(a0.cos() * 0.22, 0., a0.sin() * 0.22);
        let p1 = center + V::new(a1.cos() * 0.22, 0., a1.sin() * 0.22);
        unsafe {
            rl::DrawCylinderEx(p0, p1, 0.08, 0.08, 6, rgb(0x9ae2e0));
        }
    }
}

fn draw_seesaw(angle: f32, wedge_locked: bool, cleared: &[bool; 2], fall: &[f32; 2], use_tripo_props: bool) {
    let pivot = V::new(SEESAW_PIVOT.0, Z4_WATER_LEVEL + 0.22, SEESAW_PIVOT.1);
    if !use_tripo_props {
        unsafe {
            rl::DrawSphereEx(pivot - V::new(0., 0.08, 0.), 0.30, 8, 8, rgb(0x7f888b));
        }
    }
    if wedge_locked {
        draw_wedge_mesh(pivot + V::new(0.22, 0.02, 0.18), 1.0);
    }
    let ax = SEESAW_FAR.0 - SEESAW_NEAR.0;
    let az = SEESAW_FAR.1 - SEESAW_NEAR.1;
    let alen = ax.hypot(az);
    let dir = V::new(ax / alen, 0., az / alen);
    let half = alen * 0.54;
    let a = pivot - dir * half + V::new(0., angle * half + 0.12, 0.);
    let b = pivot + dir * half + V::new(0., -angle * half + 0.12, 0.);
    if !use_tripo_props {
        unsafe {
            rl::DrawCylinderEx(a, b, 0.20, 0.18, 8, rgb(0x735237));
        }
    }
    for k in 0..2 {
        let drop = smooth(0., 1., fall[k]);
        if drop < 0.99 || !cleared[k] {
            let p = b - dir * (0.25 + k as f32 * 0.35) + V::new(0., 0.24 - drop * 0.8, if k == 0 { 0.15 } else { -0.15 });
            unsafe {
                rl::DrawSphereEx(p, 0.16, 8, 8, rgb(0x959c97));
            }
        }
    }
}

fn draw_narrow_fissure(t: f32, use_tripo_props: bool) {
    let y = terrain(FISSURE_POS.0, FISSURE_POS.1);
    let c = V::new(FISSURE_POS.0, y + 0.38, FISSURE_POS.1);
    unsafe {
        if !use_tripo_props {
            rl::DrawSphereEx(c + V::new(-0.48, 0., 0.22), 0.48, 8, 8, rgb(0x6b7c74));
            rl::DrawSphereEx(c + V::new(0.45, 0., -0.22), 0.48, 8, 8, rgb(0x76887c));
        }
        for k in 0..3 {
            let f = (t * 2.2 + k as f32 * 0.33).fract();
            let p = c + V::new((k as f32 - 1.) * 0.06, 0.32 - f * 0.58, 0.);
            rl::DrawSphereEx(p, 0.036, 6, 6, rgb(0xaef7ff));
        }
    }
}

fn draw_moss_shell(x: f32, z: f32, shy: f32, bridged: bool, nudged: bool, t: f32) {
    let c = V::new(x, B4_WATER_LEVEL + 0.08, z);
    let r = if bridged { 1.18 } else { 0.64 };
    unsafe {
        rl::DrawCylinder(c, r, r * 0.82, 0.24, 12, rgb(0x6a9a52));
        let peek = (1.0 - shy).clamp(0.0, 1.0);
        if peek > 0.15 {
            let head = c + V::new(r * 0.85 * peek, 0.18 + (t * 3.0).sin() * 0.02, 0.12 * peek);
            rl::DrawSphereEx(head, 0.15 * peek, 8, 8, rgb(0x88b074));
        }
        if !nudged {
            rl::DrawCylinderEx(
                V::new(DRIFTWOOD_POS.0 - 0.45, B4_WATER_LEVEL + 0.06, DRIFTWOOD_POS.1 - 0.18),
                V::new(DRIFTWOOD_POS.0 + 0.45, B4_WATER_LEVEL + 0.06, DRIFTWOOD_POS.1 + 0.22),
                0.08, 0.07, 7, rgb(0x7c5a3e),
            );
        }
    }
}
