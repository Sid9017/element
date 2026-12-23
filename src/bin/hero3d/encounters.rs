//! Chapter 1 ("水灵之谷") Interactive World Simulation:
//! - Central Water Spirit Mother & 12 LocoRoco-style Following Water Elemental Sprites (goal >= 8 -> Water Morph!)
//! - East 36-Layer Snow Mountain: Bounce & Frost Mushrooms, Airy Spore-Bouncer mid-air chains, 2 Log Shortcuts
//! - West Creek & Root Citadel: 2 Ridable Vine Rafts, Seesaw Wedge, 60m Rolling Boulder -> Bramble Barrier -> Waterwheel
//! - NW Silvergrass Ruins: Mario-style Mossy Shell-Beetles (billiard ricochet -> Chimes / Wall / Cage) & Floaty Burr-Buds -> Dry Basin
//! - Full WPE persistence (`write_to_save` / `restore_from_save`).
use super::{
    garden::{rgb, tint},
    save::Save,
    scene::{scene, terrain, CREEK_WATER_LEVEL, SANCTUARY_POOL},
    sim::{Form, Hero, SCALE},
    sound::Sfx,
    world_spec::{world_spec, SpriteCondition, SPRITE_GOAL, SPRITE_TOTAL},
    wpe::{
        ElasticPadState, WpeBody, WpeMaterialId, MUSHROOM_BASE_SCALE_Y, MUSHROOM_EMBED_M, MUSHROOM_LOCAL_CAP_Y,
    },
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum CarriedProp {
    None,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct WaterSpriteState {
    pub id: u8,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub hop_phase: f32,
    pub rescued: bool,
    pub delivered: bool,
    pub bonus_crown: bool,
    pub condition: SpriteCondition,
}

#[derive(Clone, Copy, Debug)]
pub struct ShroomState {
    pub x: f32,
    pub base_y: f32,
    pub z: f32,
    pub frost: bool,
    pub launch_vy: f32,
    pub pad: ElasticPadState,
    pub ring_age: f32,
}

impl ShroomState {
    pub fn cap_top_y(&self) -> f32 {
        let (_, sy) = self.pad.scale_factors();
        self.base_y - MUSHROOM_EMBED_M + MUSHROOM_BASE_SCALE_Y * sy * MUSHROOM_LOCAL_CAP_Y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SporeState {
    pub home_x: f32,
    pub home_y: f32,
    pub home_z: f32,
    pub bob_amp: f32,
    pub phase: f32,
    pub squish: f32,
    pub cooldown: f32,
}

impl SporeState {
    pub fn pos(&self, t: f32) -> (f32, f32, f32) {
        let y = self.home_y + (t * 2.1 + self.phase).sin() * self.bob_amp;
        (self.home_x, y, self.home_z)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeetleMode {
    Patrol,
    ShellIdle,
    ShellSliding,
}

#[derive(Clone, Copy, Debug)]
pub struct BeetleState {
    pub home_x: f32,
    pub home_z: f32,
    pub patrol_dx: f32,
    pub patrol_dz: f32,
    pub arena_id: u8,
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub yaw: f32,
    pub phase: f32,
    pub mode: BeetleMode,
    pub cooldown: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct RaftState {
    pub x: f32,
    pub z: f32,
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
}

#[derive(Default)]
pub struct EncounterEvents {
    pub sprite_rescued: Option<usize>,
    pub sprite_delivered_batch: usize,
    pub water_mother_just_awakened: bool,
    pub water_gate_blocked: bool,
    pub west_bramble_just_smashed: bool,
    pub nw_cage_just_smashed: bool,
    pub nw_basin_just_filled: bool,
    pub shortcut_unlocked: bool,
}

#[allow(dead_code)]
pub struct Encounters {
    pub carried: CarriedProp,
    pub water_mother_awakened: bool,
    pub water_mother_glow: f32,
    pub sprites: [WaterSpriteState; SPRITE_TOTAL],
    pub shrooms: Vec<ShroomState>,
    pub spores: Vec<SporeState>,
    pub beetles: Vec<BeetleState>,
    pub burr_buds: Vec<WpeBody>,
    pub rafts: [RaftState; 2],

    // West Wing progression
    pub west_wedge_flipped: bool,
    pub west_boulder: WpeBody,
    pub west_boulder_pushed: bool,
    pub west_bramble_broken: bool,
    pub west_waterwheel_active: bool,
    pub west_waterwheel_spin: f32,

    // NW Wing progression
    pub nw_wall_broken: bool,
    pub nw_chimes_rung: [bool; 2],
    pub nw_cage_broken: bool,
    pub nw_basin_filled: bool,

    // Unlock mask for 3D SolidPlatforms (bit 1 = East Log 1, bit 2 = East Log 2, bit 3 = West Rising Dock)
    pub unlocked_platforms: u8,
    pub east_log_kicked: [bool; 2],

    pub timer: f32,
    pub near_kick_log: Option<usize>,
    pub near_west_wedge: bool,
}

impl Encounters {
    pub fn new() -> Self {
        let ws = world_spec();
        let sprites = std::array::from_fn(|i| {
            let sp = ws.sprites[i];
            let y = terrain(sp.x, sp.z).max(sp.y_hint);
            WaterSpriteState {
                id: sp.id,
                x: sp.x,
                y,
                z: sp.z,
                yaw: 0.0,
                hop_phase: i as f32 * 0.85,
                rescued: false,
                delivered: false,
                bonus_crown: sp.bonus_crown,
                condition: sp.condition,
            }
        });

        let shrooms = ws
            .mushrooms
            .iter()
            .map(|m| ShroomState {
                x: m.x,
                base_y: m.y.max(terrain(m.x, m.z)),
                z: m.z,
                frost: m.frost,
                launch_vy: m.launch_vy,
                pad: ElasticPadState::default(),
                ring_age: 2.0,
            })
            .collect();

        let spores = ws
            .spores
            .iter()
            .map(|s| SporeState {
                home_x: s.home_x,
                home_y: s.home_y,
                home_z: s.home_z,
                bob_amp: s.bob_amp,
                phase: s.phase,
                squish: 0.0,
                cooldown: 0.0,
            })
            .collect();

        let beetles = ws
            .beetles
            .iter()
            .enumerate()
            .map(|(i, b)| BeetleState {
                home_x: b.home_x,
                home_z: b.home_z,
                patrol_dx: b.patrol_dx,
                patrol_dz: b.patrol_dz,
                arena_id: b.arena_id,
                x: b.home_x,
                z: b.home_z,
                vx: 0.0,
                vz: 0.0,
                yaw: 0.0,
                phase: i as f32 * 1.4,
                mode: BeetleMode::Patrol,
                cooldown: 0.0,
            })
            .collect();

        let burr_buds = ws
            .burr_buds
            .iter()
            .map(|b| WpeBody::new_resting(b.x, terrain(b.x, b.z) + 0.32, b.z, 0.32, WpeMaterialId::FloralBud))
            .collect();

        let rafts = [
            RaftState { x: ws.west_raft_starts[0].0, z: ws.west_raft_starts[0].1, min_x: -66.0, max_x: -44.0, min_z: 14.0, max_z: 36.0 },
            RaftState { x: ws.west_raft_starts[1].0, z: ws.west_raft_starts[1].1, min_x: -92.0, max_x: -64.0, min_z: 18.0, max_z: 36.0 },
        ];

        let (bx, bz) = ws.west_boulder_start;
        let west_boulder = WpeBody::new_resting(bx, terrain(bx, bz) + 1.15, bz, 1.15, WpeMaterialId::Stone);

        Self {
            carried: CarriedProp::None,
            water_mother_awakened: false,
            water_mother_glow: 0.25,
            sprites,
            shrooms,
            spores,
            beetles,
            burr_buds,
            rafts,
            west_wedge_flipped: false,
            west_boulder,
            west_boulder_pushed: false,
            west_bramble_broken: false,
            west_waterwheel_active: false,
            west_waterwheel_spin: 0.0,
            nw_wall_broken: false,
            nw_chimes_rung: [false; 2],
            nw_cage_broken: false,
            nw_basin_filled: false,
            unlocked_platforms: 0,
            east_log_kicked: [false; 2],
            timer: 0.0,
            near_kick_log: None,
            near_west_wedge: false,
        }
    }

    pub fn rescued_count(&self) -> usize {
        self.sprites.iter().filter(|s| s.rescued).count()
    }

    pub fn delivered_count(&self) -> usize {
        self.sprites.iter().filter(|s| s.delivered).count()
    }

    pub fn dynamic_floor(&self, x: f32, z: f32, sole: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for sh in &self.shrooms {
            if (x - sh.x).hypot(z - sh.z) < 0.88 {
                let top = sh.cap_top_y();
                if sole >= sh.base_y - 0.5 && top <= sole + 0.95 {
                    best = Some(best.map_or(top, |cur| cur.max(top)));
                }
            }
        }
        for raft in &self.rafts {
            if (x - raft.x).abs() < 1.95 && (z - raft.z).abs() < 1.45 {
                let top = CREEK_WATER_LEVEL + 0.18;
                best = Some(best.map_or(top, |cur| cur.max(top)));
            }
        }
        best
    }

    /// Teleport following sprites right beside Hero when warping via Stone Lantern!
    pub fn warp_following_sprites_to(&mut self, hx: f32, hy: f32, hz: f32) {
        let mut slot = 0usize;
        for s in &mut self.sprites {
            if s.rescued && !s.delivered {
                slot += 1;
                let ang = slot as f32 * 0.9;
                s.x = hx + ang.cos() * (0.85 + 0.2 * slot as f32);
                s.z = hz + ang.sin() * (0.85 + 0.2 * slot as f32);
                s.y = hy + 0.15;
            }
        }
    }

    /// Handle A-button presses on non-lantern interactables (kickable mountain log shortcuts & West seesaw wedge).
    pub fn try_interact_a(&mut self, play: &mut impl FnMut(Sfx)) -> bool {
        if let Some(li) = self.near_kick_log {
            if !self.east_log_kicked[li] {
                self.east_log_kicked[li] = true;
                self.unlocked_platforms |= 1 << (li as u8 + 1);
                play(Sfx::LogSeesaw);
                return true;
            }
        }
        if self.near_west_wedge && !self.west_wedge_flipped {
            self.west_wedge_flipped = true;
            play(Sfx::LogSeesaw);
            return true;
        }
        false
    }

    pub fn step(
        &mut self,
        dt: f32,
        hero: &mut Hero,
        wind_at_hero: [f32; 2],
        play: &mut impl FnMut(Sfx),
    ) -> EncounterEvents {
        self.timer += dt;
        let mut ev = EncounterEvents::default();
        let ws = world_spec();
        hero.unlocked_platforms = self.unlocked_platforms;
        let sole = hero.floor() + hero.height;

        // 1. East Snow Mountain Bounce & Frost Mushrooms (two-phase elastic WPE pad!)
        for sh in &mut self.shrooms {
            sh.ring_age = (sh.ring_age + dt).min(3.0);
            let dist = (hero.x - sh.x).hypot(hero.z - sh.z);
            let cap_y = sh.cap_top_y();
            let hero_on_cap = dist < 0.92 && sole >= cap_y - 0.34 && sole <= cap_y + 0.48 && hero.vy <= 1.2;
            if hero_on_cap && !sh.pad.is_compressing() {
                sh.pad.begin_compress();
            }
            if sh.pad.is_compressing() && hero_on_cap {
                hero.squish = hero.squish.max(0.42);
            }
            let early_release = sh.pad.is_compressing() && !hero_on_cap && hero.vy > 2.2;
            let triggered = sh.pad.step(dt, early_release);
            if triggered && dist < 1.15 {
                hero.bump_rebound(sh.launch_vy);
                hero.jumps = 2; // Fresh air jumps after big mushroom spring launch!
                sh.ring_age = 0.0;
                play(Sfx::SquishBoing);
            }
        }

        // 2. East Mountain Airy Spore-Bouncers (Mario mid-air stomp chain -> high boost + full jump refresh!)
        for sp in &mut self.spores {
            sp.squish = (sp.squish - dt * 4.5).max(0.0);
            sp.cooldown = (sp.cooldown - dt).max(0.0);
            let (sx, sy, sz) = sp.pos(self.timer);
            let dist = (hero.x - sx).hypot(hero.z - sz);
            if sp.cooldown <= 0.0 && dist < 1.25 && sole >= sy - 0.55 && sole <= sy + 1.15 && hero.vy <= 2.6 {
                sp.squish = 1.0;
                sp.cooldown = 0.35;
                hero.bump_rebound(10.2);
                hero.jumps = 2;
                play(Sfx::SquishBoing);
            }
        }

        // 3. Kickable East Mountain Log Shortcuts + West Seesaw Wedge proximity
        self.near_kick_log = None;
        for (i, &(lx, ly, lz)) in ws.east_shortcut_logs.iter().enumerate() {
            if !self.east_log_kicked[i] && (hero.x - lx).hypot(hero.z - lz) < 2.4 && (sole - ly).abs() < 2.0 {
                self.near_kick_log = Some(i);
            }
        }
        self.near_west_wedge = !self.west_wedge_flipped
            && (hero.x - ws.west_wedge_pos.0).hypot(hero.z - ws.west_wedge_pos.1) < 2.6;

        // 4. West Creek Ridable Vine Rafts
        for raft in &mut self.rafts {
            if (hero.x - raft.x).abs() < 1.85 && (hero.z - raft.z).abs() < 1.35 && hero.height < 0.15 {
                let dx = hero.vx * 0.42 * dt;
                let dz = hero.vz * 0.42 * dt;
                let nx = (raft.x + dx).clamp(raft.min_x, raft.max_x);
                let nz = (raft.z + dz).clamp(raft.min_z, raft.max_z);
                hero.x += nx - raft.x;
                hero.z += nz - raft.z;
                raft.x = nx;
                raft.z = nz;
            }
        }

        // 5. West 60m Rolling Counterweight Boulder -> Bramble Barrier -> Dual Waterwheel
        if !self.west_boulder_pushed {
            let d = (hero.x - self.west_boulder.x).hypot(hero.z - self.west_boulder.z);
            if d < 1.85 && (hero.is_jump_bumping() || hero.vx.hypot(hero.vz) > 1.8) {
                self.west_boulder_pushed = true;
                let dir_x = ws.west_boulder_target.0 - self.west_boulder.x;
                let dir_z = ws.west_boulder_target.1 - self.west_boulder.z;
                let len = dir_x.hypot(dir_z).max(0.01);
                self.west_boulder.launch(
                    (self.west_boulder.x, self.west_boulder.y + 0.15, self.west_boulder.z),
                    (dir_x / len * 10.5, 1.5, dir_z / len * 10.5),
                );
                play(Sfx::Land);
            }
        } else {
            // Guide gravity downhill along the 60m canyon chute until it smashes brambles & splashes waterwheel!
            if !self.west_boulder.settled {
                let tx = ws.west_boulder_target.0 - self.west_boulder.x;
                let tz = ws.west_boulder_target.1 - self.west_boulder.z;
                let tlen = tx.hypot(tz);
                if tlen > 1.5 {
                    self.west_boulder.vx += (tx / tlen) * 8.5 * dt;
                    self.west_boulder.vz += (tz / tlen) * 8.5 * dt;
                }
                self.west_boulder.step(dt, [0.0, 0.0]);
            }
            if !self.west_bramble_broken
                && (self.west_boulder.x - ws.west_bramble_pos.0).hypot(self.west_boulder.z - ws.west_bramble_pos.1) < 4.5
            {
                self.west_bramble_broken = true;
                ev.west_bramble_just_smashed = true;
                play(Sfx::EarthThud);
            }
            if !self.west_waterwheel_active
                && (self.west_boulder.x - ws.west_waterwheel_pos.0).hypot(self.west_boulder.z - ws.west_waterwheel_pos.1) < 9.5
            {
                self.west_waterwheel_active = true;
                self.unlocked_platforms |= 1 << 3; // Raise Floating Moss Dock!
                ev.shortcut_unlocked = true;
                play(Sfx::WaterDrop);
            }
        }
        if self.west_waterwheel_active {
            self.west_waterwheel_spin += dt * 2.4;
        }

        // 6. NW Silvergrass & West Mossy Shell-Beetles (Mario Koopa-Shell Stomp + 3D Billiard Ricochet!)
        for idx in 0..self.beetles.len() {
            let mut b = self.beetles[idx];
            b.cooldown = (b.cooldown - dt).max(0.0);
            b.phase += dt * 1.15;
            let by = terrain(b.x, b.z);
            let dist = (hero.x - b.x).hypot(hero.z - b.z);

            match b.mode {
                BeetleMode::Patrol => {
                    let tx = b.home_x + b.patrol_dx * b.phase.sin();
                    let tz = b.home_z + b.patrol_dz * b.phase.sin();
                    b.yaw = (tz - b.z).atan2(tx - b.x);
                    b.x = tx;
                    b.z = tz;
                    if b.cooldown <= 0.0 && dist < 1.12 {
                        if sole > by + 0.16 && hero.vy <= 1.6 {
                            // Stomped from above -> tucks into smooth glossy Koopa shell!
                            b.mode = BeetleMode::ShellIdle;
                            b.vx = 0.0;
                            b.vz = 0.0;
                            b.cooldown = 0.35;
                            hero.bump_rebound(6.4);
                            play(Sfx::SquishBoing);
                        } else {
                            // Cozy non-damaging LocoRoco side bump apart!
                            let nx = (hero.x - b.x) / dist.max(0.01);
                            let nz = (hero.z - b.z) / dist.max(0.01);
                            hero.vx = nx * 4.5;
                            hero.vz = nz * 4.5;
                            b.cooldown = 0.40;
                            play(Sfx::Land);
                        }
                    }
                }
                BeetleMode::ShellIdle => {
                    if b.cooldown <= 0.0 && dist < 1.15 {
                        // Kick tucked shell forward at high billiard speed!
                        let dx = b.x - hero.x;
                        let dz = b.z - hero.z;
                        let len = dx.hypot(dz).max(0.01);
                        b.vx = (dx / len) * 13.5;
                        b.vz = (dz / len) * 13.5;
                        b.mode = BeetleMode::ShellSliding;
                        b.cooldown = 0.30;
                        play(Sfx::SquishBoing);
                    }
                }
                BeetleMode::ShellSliding => {
                    b.x += b.vx * dt;
                    b.z += b.vz * dt;
                    b.vx *= (-0.42 * dt).exp();
                    b.vz *= (-0.42 * dt).exp();
                    // Elastic bowl-arena rim ricochet in NW Stage 2 Arena (-124, -140, radius 15.5m)!
                    if b.arena_id == 1 {
                        let rx = b.x + 124.0;
                        let rz = b.z + 140.0;
                        let r = rx.hypot(rz);
                        if r > 14.8 {
                            let nx = rx / r;
                            let nz = rz / r;
                            b.x = -124.0 + nx * 14.8;
                            b.z = -140.0 + nz * 14.8;
                            let dot = b.vx * nx + b.vz * nz;
                            if dot > 0.0 {
                                b.vx -= 1.85 * dot * nx;
                                b.vz -= 1.85 * dot * nz;
                                play(Sfx::Land);
                            }
                        }
                    }
                    // Smash NW Cracked Stone Wall!
                    if !self.nw_wall_broken
                        && (b.x - ws.nw_cracked_wall_pos.0).hypot(b.z - ws.nw_cracked_wall_pos.1) < 3.4
                    {
                        self.nw_wall_broken = true;
                        play(Sfx::EarthThud);
                    }
                    // Ring NW Echo Stone Chimes!
                    for ci in 0..2 {
                        let (cx, cz) = ws.nw_chime_pos[ci];
                        if !self.nw_chimes_rung[ci] && (b.x - cx).hypot(b.z - cz) < 2.6 {
                            self.nw_chimes_rung[ci] = true;
                            play(Sfx::StandingStone);
                        }
                    }
                    // Smash NW Cracked Stone Cage holding Water Sprite #9!
                    if !self.nw_cage_broken && (b.x - ws.nw_cage_pos.0).hypot(b.z - ws.nw_cage_pos.1) < 3.0 {
                        self.nw_cage_broken = true;
                        ev.nw_cage_just_smashed = true;
                        play(Sfx::EarthThud);
                    }
                    if b.vx.hypot(b.vz) < 1.2 {
                        b.mode = BeetleMode::ShellIdle;
                        b.vx = 0.0;
                        b.vz = 0.0;
                    }
                }
            }
            self.beetles[idx] = b;
        }

        // 7. Floaty Burr-Buds (LocoRoco low-gravity bouncy WpeBody + NW Dry Basin Golf!)
        for (bi, bud) in self.burr_buds.iter_mut().enumerate() {
            let d = (hero.x - bud.x).hypot(hero.z - bud.z);
            if d < 1.05 && (sole - bud.y).abs() < 1.1 && (!bud.in_flight || bud.vy < 0.5) {
                let dx = bud.x - hero.x;
                let dz = bud.z - hero.z;
                let len = dx.hypot(dz).max(0.01);
                let boost = if hero.is_jump_bumping() { 1.25 } else { 0.85 };
                bud.launch(
                    (bud.x, bud.y + 0.12, bud.z),
                    ((dx / len) * 6.2 * boost + hero.vx * 0.45, 5.4 * boost, (dz / len) * 6.2 * boost + hero.vz * 0.45),
                );
                if hero.is_jump_bumping() {
                    hero.bump_rebound(4.8);
                }
                play(Sfx::SquishBoing);
            }
            bud.step(dt, wind_at_hero);
            // Check if NW Burr-Bud landed inside Dry Dew Stone Basin -> fills basin & revives Sprite #10!
            if ws.burr_buds[bi].is_nw_puzzle && !self.nw_basin_filled {
                if (bud.x - ws.nw_dry_basin_pos.0).hypot(bud.z - ws.nw_dry_basin_pos.1) < 2.8 {
                    self.nw_basin_filled = true;
                    ev.nw_basin_just_filled = true;
                    play(Sfx::WaterDrop);
                }
            }
        }

        // 8. Water Elemental Sprites: Rescue -> LocoRoco Follow Parade -> Deliver to Sanctuary Pool!
        let mut leader = (hero.x, sole, hero.z);
        let mut delivered_now = 0usize;
        let near_sanctuary = (hero.x - SANCTUARY_POOL.0).hypot(hero.z - SANCTUARY_POOL.1) < 7.8 && sole < 2.8;

        for idx in 0..SPRITE_TOTAL {
            let mut s = self.sprites[idx];
            s.hop_phase += dt * 7.2;
            let unlocked = match s.condition {
                SpriteCondition::FreeToTouch => true,
                SpriteCondition::BehindWestBramble => self.west_bramble_broken,
                SpriteCondition::InsideNwWall => self.nw_wall_broken,
                SpriteCondition::InsideNwCage => self.nw_cage_broken,
                SpriteCondition::InsideNwDryBasin => self.nw_basin_filled,
            };

            if !s.rescued {
                let ground_y = terrain(s.x, s.z).max(ws.sprites[idx].y_hint);
                let bob = if unlocked { (s.hop_phase * 0.7).sin().abs() * 0.20 } else { 0.04 * (s.hop_phase * 0.5).sin().abs() };
                s.y = ground_y + bob;
                s.yaw = (hero.z - s.z).atan2(hero.x - s.x);
                if unlocked && (hero.x - s.x).hypot(hero.z - s.z) < 1.55 && (sole - ground_y).abs() < 1.6 {
                    s.rescued = true;
                    ev.sprite_rescued = Some(idx);
                    play(Sfx::NpcCheer);
                }
            } else if !s.delivered {
                if near_sanctuary {
                    s.delivered = true;
                    delivered_now += 1;
                    play(Sfx::WaterDrop);
                } else {
                    // LocoRoco joyful hopping chain right behind Hero!
                    let dx = leader.0 - s.x;
                    let dz = leader.2 - s.z;
                    let dist = dx.hypot(dz);
                    let target_gap = 0.85;
                    if dist > 16.0 {
                        // Catch up smoothly if Hero dropped off a huge cliff
                        s.x = leader.0 - dx / dist * 2.2;
                        s.z = leader.2 - dz / dist * 2.2;
                        s.y = leader.1 + 0.2;
                    } else if dist > target_gap {
                        let spd = (dist * 4.5).clamp(3.2, 11.0);
                        let step = (spd * dt).min(dist - target_gap);
                        s.x += dx / dist * step;
                        s.z += dz / dist * step;
                        s.yaw = dz.atan2(dx);
                    }
                    let floor_y = scene().floor_below(s.x, s.z, leader.1 + 1.0, self.unlocked_platforms).0;
                    s.y = floor_y + s.hop_phase.sin().abs() * 0.24;
                    leader = (s.x, s.y, s.z);
                }
            } else {
                // Orbit joyfully in the Central Sanctuary Pool around the Water Spirit Mother!
                let ang = self.timer * 0.85 + idx as f32 * (TAU / SPRITE_TOTAL as f32);
                let orbit_r = 2.65 + 0.35 * (self.timer * 1.4 + idx as f32).sin();
                s.x = SANCTUARY_POOL.0 + ang.cos() * orbit_r;
                s.z = SANCTUARY_POOL.1 + ang.sin() * orbit_r;
                s.y = 0.14 + (self.timer * 4.5 + idx as f32).sin().abs() * 0.18;
                s.yaw = ang + PI * 0.5;
            }
            self.sprites[idx] = s;
        }
        ev.sprite_delivered_batch = delivered_now;

        // 9. Water Spirit Mother Awakening (delivered >= SPRITE_GOAL -> teaches Hero Form::Water!)
        let delivered = self.delivered_count();
        let target_glow = 0.22 + 0.78 * (delivered as f32 / SPRITE_GOAL as f32).clamp(0.0, 1.0);
        self.water_mother_glow += (target_glow - self.water_mother_glow) * (1.0 - (-3.5 * dt).exp());
        if !self.water_mother_awakened && delivered >= SPRITE_GOAL {
            self.water_mother_awakened = true;
            ev.water_mother_just_awakened = true;
            if hero.unlocked_forms < 2 {
                hero.unlock_next_form();
            }
            hero.switch_form(Form::Water, false);
            play(Sfx::LearnChord);
        }

        // 10. North Water-Curtain Gate (`GATE_POS`): Origin Ink bounces softly back; Water Form glides right through!
        let (gx, gz) = ws.north_gate;
        if (hero.x - gx).abs() < 3.4 && hero.z < gz + 0.85 && hero.z > gz - 1.8 && hero.form != Form::Water {
            hero.z = gz + 1.05;
            hero.vz = hero.vz.abs().max(2.6);
            ev.water_gate_blocked = true;
            play(Sfx::WaterDrop);
        }

        ev
    }

    pub fn write_to_save(&self, save: &mut Save) {
        let mut res_mask: u16 = 0;
        let mut del_mask: u16 = 0;
        for (i, s) in self.sprites.iter().enumerate() {
            if s.rescued {
                res_mask |= 1 << i;
            }
            if s.delivered {
                del_mask |= 1 << i;
            }
        }
        save.set_world("v2_sprites_rescued", res_mask.to_string());
        save.set_world("v2_sprites_delivered", del_mask.to_string());
        save.set_world("v2_mother_awake", if self.water_mother_awakened { "1" } else { "0" });
        save.set_world("v2_unlocked_plat", self.unlocked_platforms.to_string());
        save.set_world("v2_west_flags", format!(
            "{},{},{},{}",
            self.west_wedge_flipped as u8,
            self.west_boulder_pushed as u8,
            self.west_bramble_broken as u8,
            self.west_waterwheel_active as u8
        ));
        save.set_world("v2_west_boulder", self.west_boulder.encode());
        save.set_world("v2_nw_flags", format!(
            "{},{},{},{},{}",
            self.nw_wall_broken as u8,
            self.nw_chimes_rung[0] as u8,
            self.nw_chimes_rung[1] as u8,
            self.nw_cage_broken as u8,
            self.nw_basin_filled as u8
        ));
        for (i, bud) in self.burr_buds.iter().enumerate() {
            save.set_world(format!("v2_bud_{i}"), bud.encode());
        }
    }

    pub fn restore_from_save(&mut self, save: &Save) {
        if let Some(v) = save.get_world("v2_sprites_rescued").and_then(|s| s.parse::<u16>().ok()) {
            for (i, s) in self.sprites.iter_mut().enumerate() {
                s.rescued = (v & (1 << i)) != 0;
            }
        }
        if let Some(v) = save.get_world("v2_sprites_delivered").and_then(|s| s.parse::<u16>().ok()) {
            for (i, s) in self.sprites.iter_mut().enumerate() {
                s.delivered = (v & (1 << i)) != 0;
            }
        }
        if save.get_world("v2_mother_awake") == Some("1") {
            self.water_mother_awakened = true;
            self.water_mother_glow = 1.0;
        }
        if let Some(v) = save.get_world("v2_unlocked_plat").and_then(|s| s.parse::<u8>().ok()) {
            self.unlocked_platforms = v;
            self.east_log_kicked[0] = (v & (1 << 1)) != 0;
            self.east_log_kicked[1] = (v & (1 << 2)) != 0;
        }
        if let Some(raw) = save.get_world("v2_west_flags") {
            let p: Vec<&str> = raw.split(',').collect();
            if p.len() == 4 {
                self.west_wedge_flipped = p[0] == "1";
                self.west_boulder_pushed = p[1] == "1";
                self.west_bramble_broken = p[2] == "1";
                self.west_waterwheel_active = p[3] == "1";
            }
        }
        if let Some(enc) = save.get_world("v2_west_boulder") {
            self.west_boulder.decode_into(enc);
        }
        if let Some(raw) = save.get_world("v2_nw_flags") {
            let p: Vec<&str> = raw.split(',').collect();
            if p.len() == 5 {
                self.nw_wall_broken = p[0] == "1";
                self.nw_chimes_rung[0] = p[1] == "1";
                self.nw_chimes_rung[1] = p[2] == "1";
                self.nw_cage_broken = p[3] == "1";
                self.nw_basin_filled = p[4] == "1";
            }
        }
        for (i, bud) in self.burr_buds.iter_mut().enumerate() {
            if let Some(enc) = save.get_world(&format!("v2_bud_{i}")) {
                bud.decode_into(enc);
            }
        }
    }

    /// Render all dynamic Chapter 1 creatures, spirits, mushrooms, and puzzle props
    /// (clean stylized placeholders for Tripo #29..#37, ZERO white-box cubes/cylinders!).
    pub fn draw(&self, t: f32, focus: V, use_tripo_props: bool) {
        let ws = world_spec();
        let vis = |x: f32, z: f32, r: f32| (x - focus.x).hypot(z - focus.z) <= r;

        // 1. Water Spirit Mother (Central Sanctuary Pool — placeholder for Tripo #29)
        if vis(SANCTUARY_POOL.0, SANCTUARY_POOL.1, 45.0) {
            draw_water_spirit_mother(SANCTUARY_POOL.0, 0.08, SANCTUARY_POOL.1, self.water_mother_glow, self.water_mother_awakened, t);
            // 7 carved water-drop rim progress sockets!
            let delivered = self.delivered_count();
            for i in 0..7 {
                let (sx, sz) = super::scene::standing_stone_pos(i);
                let sy = terrain(sx, sz) + 0.14;
                let lit = i < delivered;
                let col = if lit { rgb(0x52e8ff) } else { rgb(0x6d7d82) };
                unsafe {
                    rl::DrawSphereEx(V::new(sx, sy + if lit { 0.12 } else { 0.03 }, sz), if lit { 0.24 } else { 0.18 }, 10, 10, col);
                }
            }
        }

        // 2. All 12 Water Elemental Sprites (placeholder for Tripo #30)
        for s in &self.sprites {
            if vis(s.x, s.z, 42.0) {
                draw_water_sprite(s, t);
            }
        }

        // 3. Bounce-Cap Mushrooms & Alpine Frost Mushrooms (rendered via Tripo GLB #20 when loaded; fallback otherwise!)
        if !use_tripo_props {
            for sh in &self.shrooms {
                if vis(sh.x, sh.z, 46.0) {
                    let (sxz, sy) = sh.pad.scale_factors();
                    draw_bounce_mushroom(sh.x, sh.base_y, sh.z, sxz, sy, sh.frost);
                }
            }
        }

        // 4. Airy Spore-Bouncers (placeholder for Tripo #32)
        for sp in &self.spores {
            let (sx, sy, sz) = sp.pos(t);
            if vis(sx, sz, 46.0) {
                draw_spore_bouncer(sx, sy, sz, sp.squish, t + sp.phase);
            }
        }

        // 5. Mossy Shell-Beetles (placeholder for Tripo #31)
        for b in &self.beetles {
            if vis(b.x, b.z, 46.0) {
                draw_mossy_beetle(b, t);
            }
        }

        // 6. Floaty Burr-Buds (placeholder for Tripo #33)
        for bud in &self.burr_buds {
            if vis(bud.x, bud.z, 46.0) {
                draw_burr_bud(bud.x, bud.y, bud.z, bud.radius, t);
            }
        }

        // 7. West Creek Vine Rafts, Rolling Boulder, Bramble Vine Barrier (Tripo #36), Seesaw Wedge
        if !use_tripo_props {
            for raft in &self.rafts {
                if vis(raft.x, raft.z, 46.0) {
                    draw_vine_raft(raft.x, CREEK_WATER_LEVEL + 0.08, raft.z);
                }
            }
            if vis(self.west_boulder.x, self.west_boulder.z, 55.0) {
                unsafe {
                    rl::DrawSphereEx(
                        V::new(self.west_boulder.x, self.west_boulder.y, self.west_boulder.z),
                        self.west_boulder.radius,
                        14,
                        14,
                        rgb(0x889184),
                    );
                }
            }
            if vis(ws.west_wedge_pos.0, ws.west_wedge_pos.1, 42.0) {
                let wy = terrain(ws.west_wedge_pos.0, ws.west_wedge_pos.1);
                let tilt = if self.west_wedge_flipped { 0.35 } else { -0.35 };
                unsafe {
                    rl::DrawCylinderEx(
                        V::new(ws.west_wedge_pos.0 - 1.3, wy + 0.3 - tilt, ws.west_wedge_pos.1),
                        V::new(ws.west_wedge_pos.0 + 1.3, wy + 0.3 + tilt, ws.west_wedge_pos.1),
                        0.22,
                        0.22,
                        8,
                        rgb(0x8c5e35),
                    );
                }
            }
        }
        if !self.west_bramble_broken && vis(ws.west_bramble_pos.0, ws.west_bramble_pos.1, 48.0) {
            draw_bramble_barrier(ws.west_bramble_pos.0, terrain(ws.west_bramble_pos.0, ws.west_bramble_pos.1), ws.west_bramble_pos.1);
        }

        // 8. NW Cracked Stone Wall, Cracked Stone Cage (Tripo #37), & Filled Dry Dew Basin
        if !self.nw_wall_broken && vis(ws.nw_cracked_wall_pos.0, ws.nw_cracked_wall_pos.1, 48.0) {
            draw_cracked_wall(ws.nw_cracked_wall_pos.0, terrain(ws.nw_cracked_wall_pos.0, ws.nw_cracked_wall_pos.1), ws.nw_cracked_wall_pos.1);
        }
        if !self.nw_cage_broken && vis(ws.nw_cage_pos.0, ws.nw_cage_pos.1, 48.0) {
            draw_cracked_stone_cage(ws.nw_cage_pos.0, terrain(ws.nw_cage_pos.0, ws.nw_cage_pos.1), ws.nw_cage_pos.1);
        }
        if self.nw_basin_filled && vis(ws.nw_dry_basin_pos.0, ws.nw_dry_basin_pos.1, 48.0) {
            let (bx, bz) = ws.nw_dry_basin_pos;
            let by = terrain(bx, bz) + 0.42;
            unsafe {
                rl::DrawCylinder(V::new(bx, by, bz), 1.55, 1.55, 0.08, 20, rgb(0x5ae6f2));
            }
        }
    }
}

/// Protagonist-style minimalist vertical-oval eye (solid matte single-tone oval; no pupils, specular dots, mouth, or blush).
unsafe fn draw_hero_oval_eye(center: V, radius: f32, col: Color) {
    let half_h = radius * 0.85; // width:height ≈ 1 : 1.85, matching hero actor.frag
    rl::DrawCapsule(
        center - V::new(0., half_h, 0.),
        center + V::new(0., half_h, 0.),
        radius,
        10,
        6,
        col,
    );
}

fn draw_water_spirit_mother(x: f32, y: f32, z: f32, glow: f32, awake: bool, t: f32) {
    let breathe = (t * 1.8).sin() * 0.05;
    let lift = if awake { 0.42 + (t * 2.2).sin() * 0.12 } else { 0.0 };
    let base_y = y + 0.04;
    let c = V::new(x, y + 0.92 + lift + breathe, z);
    let deep = rgb(0x289fc8).lerp(rgb(0x4ddcf0), glow);
    let body = rgb(0x5ad4ef).lerp(rgb(0x96f7ff), glow);
    let crest = rgb(0xc8fbff);
    let pearl = rgb(0xe8fdff);
    unsafe {
        // Sculpted lotus-wave water skirt resting on the sanctuary pool
        for i in 0..8 {
            let a = i as f32 * TAU / 8.0 + t * 0.25;
            let px = x + a.cos() * 1.35;
            let pz = z + a.sin() * 1.35;
            rl::DrawSphereEx(V::new(px, base_y + 0.14 + 0.04 * (t * 2.0 + i as f32).sin(), pz), 0.56, 10, 8, deep);
        }
        // Teardrop spirit body: plump lower belly -> graceful neck -> lotus crown tip
        rl::DrawSphereEx(c, 1.32 + breathe * 0.35, 20, 16, body);
        rl::DrawSphereEx(c + V::new(0., 0.95, 0.), 0.86, 16, 14, body);
        rl::DrawSphereEx(c + V::new(0., 1.62, 0.), 0.46, 14, 12, crest);
        rl::DrawSphereEx(c + V::new(0., 2.04 + breathe * 0.6, 0.), 0.22, 10, 10, pearl);
        // Floating pearlescent dewdrop halo orbiting her crown!
        for i in 0..6 {
            let a = i as f32 * TAU / 6.0 - t * 0.65;
            let r = 1.08 + 0.08 * (t * 2.4 + i as f32).sin();
            let hy = c.y + 1.32 + 0.12 * (t * 2.0 + i as f32 * 1.1).sin();
            rl::DrawSphereEx(V::new(x + a.cos() * r, hy, z + a.sin() * r), 0.12, 8, 8, pearl);
        }
        // Protagonist-style minimalist vertical-oval eyes only facing South toward Hero at Spawn
        let eye_col = rgb(0x0b263d);
        for sx in [-0.36_f32, 0.36] {
            let e = c + V::new(sx, 0.22, 1.22);
            let er = if awake { 0.115 } else { 0.085 };
            draw_hero_oval_eye(e, er, eye_col);
        }
    }
}

fn draw_water_sprite(s: &WaterSpriteState, t: f32) {
    let c = V::new(s.x, s.y + 0.32, s.z);
    let body = if s.bonus_crown { rgb(0x5ef0ff) } else { rgb(0x3ad5f7) };
    let eye = rgb(0x0b2a42);
    let (sy, cy) = s.yaw.sin_cos();
    let fwd = V::new(cy, 0., sy);
    let right = V::new(-sy, 0., cy);
    unsafe {
        rl::DrawSphereEx(c, 0.28, 12, 12, body);
        rl::DrawSphereEx(c + V::new(0., 0.24, 0.), 0.14, 10, 10, rgb(0x9ff6ff));
        for side in [-0.09_f32, 0.09] {
            draw_hero_oval_eye(c + fwd * 0.24 + right * side + V::new(0., 0.03, 0.), 0.040, eye);
        }
        if s.bonus_crown {
            let bob = (t * 4.0).sin() * 0.03;
            rl::DrawSphereEx(c + V::new(0., 0.44 + bob, 0.), 0.09, 8, 8, rgb(0xffd94a));
        }
    }
}

fn draw_bounce_mushroom(x: f32, base_y: f32, z: f32, sxz: f32, sy: f32, frost: bool) {
    let stalk_col = if frost { rgb(0xe4f4fa) } else { rgb(0xf0e4c8) };
    let cap_col = if frost { rgb(0x3ab8f0) } else { rgb(0xd94b2b) };
    let spot_col = if frost { rgb(0xffffff) } else { rgb(0xfff4d4) };
    let h = MUSHROOM_BASE_SCALE_Y * sy * MUSHROOM_LOCAL_CAP_Y;
    let r = 0.78 * sxz;
    unsafe {
        rl::DrawCylinderEx(
            V::new(x, base_y - 0.08, z),
            V::new(x, base_y + h * 0.65, z),
            0.26 * sxz,
            0.20 * sxz,
            10,
            stalk_col,
        );
        rl::DrawCylinderEx(
            V::new(x, base_y + h * 0.56, z),
            V::new(x, base_y + h, z),
            r,
            r * 0.45,
            14,
            cap_col,
        );
        rl::DrawSphereEx(V::new(x, base_y + h * 0.94, z), r * 0.48, 12, 10, cap_col);
        for i in 0..5 {
            let a = i as f32 * TAU / 5.0;
            rl::DrawSphereEx(V::new(x + a.cos() * r * 0.52, base_y + h * 0.88, z + a.sin() * r * 0.52), 0.11 * sxz, 8, 8, spot_col);
        }
    }
}

fn draw_spore_bouncer(x: f32, y: f32, z: f32, squish: f32, t: f32) {
    let sx = 1.0 + squish * 0.28;
    let sy = 1.0 - squish * 0.25;
    let c = V::new(x, y, z);
    unsafe {
        rl::DrawSphereEx(c, 0.52 * sx, 14, 12, rgb(0xffda52));
        for side in [-0.22_f32, 0.22] {
            let sway = (t * 4.5 + side * 6.0).sin() * 0.08;
            let tip = c + V::new(side * 1.4 + sway, 0.72 * sy, 0.0);
            rl::DrawCylinderEx(c + V::new(side * 0.6, 0.35 * sy, 0.0), tip, 0.03, 0.02, 6, rgb(0x9c6e14));
            rl::DrawSphereEx(tip, 0.09, 8, 8, rgb(0xfff5ad));
        }
        for side in [-0.16_f32, 0.16] {
            draw_hero_oval_eye(c + V::new(side, 0.05, 0.48 * sx), 0.058, rgb(0x1b1a22));
        }
    }
}

fn draw_mossy_beetle(b: &BeetleState, t: f32) {
    let y = terrain(b.x, b.z);
    let c = V::new(b.x, y + 0.36, b.z);
    let shell_col = match b.mode {
        BeetleMode::Patrol => rgb(0x3b8f55),
        BeetleMode::ShellIdle => rgb(0x2e7d47),
        BeetleMode::ShellSliding => rgb(0x46b868),
    };
    let spin_bob = if b.mode == BeetleMode::ShellSliding { (t * 18.0).sin().abs() * 0.06 } else { 0.0 };
    unsafe {
        rl::DrawSphereEx(c + V::new(0., spin_bob, 0.), 0.44, 12, 12, shell_col);
        rl::DrawSphereEx(c + V::new(0., 0.18 + spin_bob, 0.), 0.30, 10, 10, rgb(0x76c96e));
        if b.mode == BeetleMode::Patrol {
            let (sy, cy) = b.yaw.sin_cos();
            let fwd = V::new(cy, 0., sy);
            let right = V::new(-sy, 0., cy);
            let head = c + fwd * 0.22 - V::new(0., 0.08, 0.);
            rl::DrawSphereEx(head, 0.24, 10, 10, rgb(0x8bc96e));
            for side in [-0.095_f32, 0.095] {
                draw_hero_oval_eye(head + fwd * 0.20 + right * side + V::new(0., 0.02, 0.), 0.038, rgb(0x142419));
            }
        }
    }
}

fn draw_burr_bud(x: f32, y: f32, z: f32, r: f32, t: f32) {
    let wob = (t * 3.2 + x).sin() * 0.03;
    let c = V::new(x, y + wob, z);
    unsafe {
        rl::DrawSphereEx(c, r, 12, 12, rgb(0xe87434));
        rl::DrawSphereEx(c + V::new(0., r * 0.72, 0.), r * 0.46, 10, 10, rgb(0xf5e8c4));
        for side in [-0.10_f32, 0.10] {
            draw_hero_oval_eye(c + V::new(side, 0.02, r * 0.90), 0.034, rgb(0x211410));
        }
    }
}

fn draw_vine_raft(x: f32, y: f32, z: f32) {
    let wood = rgb(0x8c5f36);
    let dark = rgb(0x5e3c1f);
    for i in -2..=2 {
        let lz = z + i as f32 * 0.48;
        unsafe {
            rl::DrawCylinderEx(V::new(x - 1.7, y, lz), V::new(x + 1.7, y, lz), 0.22, 0.22, 8, if i % 2 == 0 { wood } else { tint(wood, 0.90) });
        }
    }
    for sx in [-1.1_f32, 1.1] {
        unsafe {
            rl::DrawCylinderEx(V::new(x + sx, y + 0.12, z - 1.15), V::new(x + sx, y + 0.12, z + 1.15), 0.08, 0.08, 6, dark);
        }
    }
}

fn draw_bramble_barrier(x: f32, y: f32, z: f32) {
    let bark = rgb(0x5c3c24);
    let dark = rgb(0x3f2716);
    for i in -2..=2 {
        let ox = i as f32 * 0.95;
        unsafe {
            rl::DrawCylinderEx(V::new(x + ox - 0.6, y - 0.1, z - 0.4), V::new(x + ox + 0.7, y + 1.7, z + 0.4), 0.24, 0.16, 7, bark);
            rl::DrawCylinderEx(V::new(x + ox + 0.6, y - 0.1, z + 0.4), V::new(x + ox - 0.7, y + 1.5, z - 0.4), 0.20, 0.14, 7, dark);
        }
    }
}

fn draw_cracked_wall(x: f32, y: f32, z: f32) {
    let stone = rgb(0x888f88);
    let crack = rgb(0x464d47);
    for i in -2..=2 {
        let ox = i as f32 * 0.95;
        let oz = -i as f32 * 0.55;
        unsafe {
            rl::DrawSphereEx(V::new(x + ox, y + 0.95, z + oz), 0.85, 10, 10, if i == 0 { crack } else { stone });
        }
    }
}

fn draw_cracked_stone_cage(x: f32, y: f32, z: f32) {
    let stone = rgb(0x9a9c8e);
    let moss = rgb(0x638f48);
    let cap = rgb(0x7e8274);
    unsafe {
        // Warm mossy weathered altar base ring
        rl::DrawCylinderEx(V::new(x, y - 0.14, z), V::new(x, y + 0.24, z), 1.48, 1.36, 8, cap);
        rl::DrawCylinderEx(V::new(x, y + 0.22, z), V::new(x, y + 0.30, z), 1.32, 1.26, 8, moss);
        // 6 sculpted inward-arching carved stone ribs converging to a weathered keystone dome!
        for i in 0..6 {
            let a = i as f32 * TAU / 6.0;
            let base = V::new(x + a.cos() * 1.22, y + 0.18, z + a.sin() * 1.22);
            let mid = V::new(x + a.cos() * 1.06, y + 1.32, z + a.sin() * 1.06);
            let top = V::new(x + a.cos() * 0.42, y + 2.12, z + a.sin() * 0.42);
            rl::DrawCylinderEx(base, mid, 0.18, 0.15, 7, stone);
            rl::DrawCylinderEx(mid, top, 0.15, 0.12, 7, cap);
        }
        // Moss-capped carved keystone crown
        rl::DrawSphereEx(V::new(x, y + 2.18, z), 0.52, 10, 8, cap);
        rl::DrawSphereEx(V::new(x, y + 2.38, z), 0.32, 8, 8, moss);
    }
}

#[allow(dead_code)]
fn _scale_ref() -> f32 {
    SCALE
}
