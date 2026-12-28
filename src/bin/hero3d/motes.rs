//! Collectible Roadside Spirit Light Motes ("游萤灵露 / 墨金星尘"):
//! - Deterministically scattered along the verges and guiding curves of every Chapter 1 lane
//!   (Hub, West Creek, NW Silvergrass Ruins, East 36-Layer Snow Mountain, North Finale).
//! - Magnetizes smoothly along a glowing silk arc into Hero when approached within `MAGNET_RADIUS`.
//! - Every 100 motes collected permanently expands Hero's ring stamina wheel (+15% per tier)
//!   and persists cleanly in `Save::world_state`.

use super::{
    scene::{terrain, water_tier_at, SANCTUARY_POOL},
    sim::{Hero, MOTES_PER_STAMINA_TIER},
    world_spec::{valley_paths::PATHS, world_spec},
};
use crate::{save::Save, sound::Sfx};
use std::f32::consts::TAU;

pub const MAGNET_RADIUS: f32 = 2.55;
const MAGNET_DUR: f32 = 0.28;
const STREAK_RESET_SECS: f32 = 1.65;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoteTint {
    /// Central Hub, West Creek & North: luminous morning-dew aqua-gold
    AquaGold,
    /// Northwest Silvergrass Ruins: warm lantern amber-gold
    AmberGold,
    /// East 36-Layer Snow Mountain: crisp alpine ice-star cyan
    IceStar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoteState {
    Idle,
    Magnet { start: [f32; 3], t: f32 },
    Collected,
}

#[derive(Clone, Copy, Debug)]
pub struct LightMote {
    pub home: [f32; 3],
    pub pos: [f32; 3],
    pub state: MoteState,
    pub tint: MoteTint,
    pub seed: f32,
}

pub struct MoteField {
    pub motes: Vec<LightMote>,
    pub collected_count: u32,
    streak_step: u8,
    streak_timer: f32,
    /// Top-right frameless mote progress counter fade & pop state.
    pub hud_alpha: f32,
    hud_hold: f32,
    pub hud_bump: f32,
    pub upgrade_burst_pos: Option<[f32; 3]>,
}

struct SplitMix(u64);
impl SplitMix {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    fn f01(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.f01() * (hi - lo)
    }
}

fn tint_for(x: f32, z: f32) -> MoteTint {
    if x > 22.0 {
        MoteTint::IceStar
    } else if (x < -28.0 && z < -8.0) || (x < -98.0 && z < 8.0) {
        MoteTint::AmberGold
    } else {
        MoteTint::AquaGold
    }
}

impl MoteField {
    pub fn new() -> Self {
        let mut rng = SplitMix(0xE1E3_407E_5C01);
        let mut motes: Vec<LightMote> = Vec::with_capacity(520);
        let ws = world_spec();

        let mut try_push = |x: f32, z: f32, y_hint: Option<f32>, rng: &mut SplitMix| {
            // Skip inside Sanctuary Pool interior and West Creek deep channel (Origin Ink cannot walk there)
            if (x - SANCTUARY_POOL.0).hypot(z - SANCTUARY_POOL.1) < 6.4 {
                return;
            }
            let tier = water_tier_at(x, z);
            if tier == 1 || tier == 2 {
                return;
            }
            // Maintain clean spacing so motes never pile on top of each other
            if motes.iter().any(|m| (m.home[0] - x).hypot(m.home[2] - z) < 1.65) {
                return;
            }
            let gy = y_hint.map_or_else(|| terrain(x, z), |h| terrain(x, z).max(h - 0.35));
            let hover = rng.range(0.70, 1.04);
            let home = [x, gy + hover, z];
            motes.push(LightMote {
                home,
                pos: home,
                state: MoteState::Idle,
                tint: tint_for(x, z),
                seed: rng.range(0.0, TAU * 10.0),
            });
        };

        // 1. Scatter naturally along every trodden valley path (Hub, West, NW, North)
        for p in PATHS {
            let mut side = if rng.f01() < 0.5 { 1.0f32 } else { -1.0 };
            for seg in p.nodes.windows(2) {
                let (ax, az, ay) = seg[0];
                let (bx, bz, by) = seg[1];
                let dx = bx - ax;
                let dz = bz - az;
                let len = dx.hypot(dz);
                if len < 2.2 {
                    continue;
                }
                let (nx, nz) = (-dz / len, dx / len);
                // Step organically along the lane in 2-4 mote ribbons with gentle roadside offsets
                let mut dist = rng.range(1.2, 3.0);
                while dist < len - 0.8 {
                    let u = dist / len;
                    let cx = ax + dx * u;
                    let cz = az + dz * u;
                    let cy = ay + (by - ay) * u;
                    if rng.f01() < 0.24 {
                        side = -side;
                    }
                    let lat = side * rng.range(0.18, 0.68) * p.hw.min(1.9);
                    try_push(cx + nx * lat, cz + nz * lat, Some(cy), &mut rng);
                    // Tighter spacing inside a mini-ribbon, occasional larger breath gap
                    dist += if rng.f01() < 0.68 {
                        rng.range(2.1, 3.1)
                    } else {
                        rng.range(4.2, 6.4)
                    };
                }
            }
        }

        // 2. Scatter along all 22 high-density layers of East Snow Mountain switchbacks + aerial jump arcs!
        for (li, cp) in ws.mountain_layers.iter().enumerate() {
            let [ax, ay, az] = cp.start;
            let [bx, by, bz] = cp.end;
            let dx = bx - ax;
            let dz = bz - az;
            let len = dx.hypot(dz);
            if len < 2.0 {
                continue;
            }
            let (nx, nz) = (-dz / len, dx / len);
            let mut side = if li % 2 == 0 { 1.0f32 } else { -1.0 };
            let mut dist = rng.range(1.4, 3.0);
            while dist < len - 1.0 {
                let u = dist / len;
                let cx = ax + dx * u;
                let cz = az + dz * u;
                let cy = ay + (by - ay) * u;
                if rng.f01() < 0.30 {
                    side = -side;
                }
                let lat = side * rng.range(0.28, 0.78) * 1.45;
                try_push(cx + nx * lat, cz + nz * lat, Some(cy), &mut rng);
                dist += if rng.f01() < 0.65 {
                    rng.range(2.2, 3.3)
                } else {
                    rng.range(4.2, 6.2)
                };
            }
        }
        // 3. Guiding aerial mote arcs floating directly above East spore chains & Wind Toad updrafts!
        for sp in &ws.spores {
            let home = [sp.home_x, sp.home_y + 1.55, sp.home_z];
            motes.push(LightMote {
                home,
                pos: home,
                state: MoteState::Idle,
                tint: MoteTint::IceStar,
                seed: rng.range(0.0, TAU * 10.0),
            });
        }
        for td in &ws.wind_toads {
            for k in 0..3 {
                let home = [td.x, td.y + 1.8 + k as f32 * 0.95, td.z];
                motes.push(LightMote {
                    home,
                    pos: home,
                    state: MoteState::Idle,
                    tint: MoteTint::IceStar,
                    seed: rng.range(0.0, TAU * 10.0),
                });
            }
        }
        // 4. Sparkling stamina mote trail along & at the tip of East Shortcut Log #2 (L16, unlock_id = 6)!
        if let Some(log2) = ws.platforms.iter().find(|p| p.unlock_id == 6) {
            let (s, c) = log2.yaw.sin_cos();
            for k in 0..6 {
                let u = -log2.rx * 0.45 + (k as f32 / 5.0) * (log2.rx * 1.25);
                let mx = log2.x + c * u;
                let mz = log2.z + s * u;
                let home = [mx, log2.top_y + 0.85, mz];
                motes.push(LightMote {
                    home,
                    pos: home,
                    state: MoteState::Idle,
                    tint: MoteTint::IceStar,
                    seed: rng.range(0.0, TAU * 10.0),
                });
            }
        }

        Self {
            motes,
            collected_count: 0,
            streak_step: 0,
            streak_timer: 0.0,
            hud_alpha: 0.0,
            hud_hold: 0.0,
            hud_bump: 0.0,
            upgrade_burst_pos: None,
        }
    }

    #[allow(dead_code)]
    pub fn total_count(&self) -> usize {
        self.motes.len()
    }

    /// Spawns a joyful fountain of magnetized bonus motes (from shell bowling chains, smashing
    /// rock/ice piles, stunning pinecones, squashing wind toads, or blooming mountain spring pads)
    /// that arc immediately into Hero and count toward permanent stamina wheel upgrades!
    pub fn award_bonus(&mut self, count: u32, origin: [f32; 3]) {
        for i in 0..count {
            let ang = i as f32 * (TAU / count.max(1) as f32) + origin[0] * 0.37;
            let r = 0.55 + (i % 2) as f32 * 0.35;
            let start = [
                origin[0] + ang.cos() * r,
                origin[1] + 0.45 + (i as f32) * 0.14,
                origin[2] + ang.sin() * r,
            ];
            self.motes.push(LightMote {
                home: start,
                pos: start,
                state: MoteState::Magnet { start, t: -(i as f32) * 0.14 },
                tint: tint_for(origin[0], origin[2]),
                seed: ang,
            });
        }
    }

    pub fn step(&mut self, dt: f32, hero: &mut Hero, time: f32, play: &mut impl FnMut(Sfx)) -> bool {
        self.upgrade_burst_pos = None;
        if self.streak_timer > 0.0 {
            self.streak_timer = (self.streak_timer - dt).max(0.0);
            if self.streak_timer == 0.0 {
                self.streak_step = 0;
            }
        }
        self.hud_bump = (self.hud_bump - dt * 3.8).max(0.0);
        if self.hud_hold > 0.0 {
            self.hud_hold = (self.hud_hold - dt).max(0.0);
            self.hud_alpha = (self.hud_alpha + dt * 6.0).min(1.0);
        } else {
            self.hud_alpha = (self.hud_alpha - dt * 2.2).max(0.0);
        }

        let hx = hero.x;
        let hy = hero.floor() + hero.height + 0.48;
        let hz = hero.z;
        let mut any_collected = false;

        for m in &mut self.motes {
            match m.state {
                MoteState::Collected => {}
                MoteState::Idle => {
                    // Gentle organic breathing bob
                    let bob = (time * 2.4 + m.seed).sin() * 0.12;
                    let sway = (time * 1.35 + m.seed * 0.7).cos() * 0.07;
                    m.pos = [m.home[0] + sway, m.home[1] + bob, m.home[2] - sway * 0.6];

                    let d_xz = (hx - m.pos[0]).hypot(hz - m.pos[2]);
                    let d_y = (hy - m.pos[1]).abs();
                    if d_xz < MAGNET_RADIUS && d_y < 2.2 {
                        m.state = MoteState::Magnet { start: m.pos, t: 0.0 };
                    }
                }
                MoteState::Magnet { start, mut t } => {
                    t += dt / MAGNET_DUR;
                    let u = t.clamp(0.0, 1.0);
                    let ease = u * u * (3.0 - 2.0 * u);
                    let arc = (u * std::f32::consts::PI).sin() * 0.55;
                    m.pos = [
                        start[0] + (hx - start[0]) * ease,
                        start[1] + (hy - start[1]) * ease + arc,
                        start[2] + (hz - start[2]) * ease,
                    ];
                    if t >= 1.0 || (hx - m.pos[0]).hypot(hz - m.pos[2]) < 0.45 {
                        m.state = MoteState::Collected;
                        self.collected_count += 1;
                        any_collected = true;
                        play(Sfx::MotePickup);
                        self.streak_step = (self.streak_step + 1) % 8;
                        self.streak_timer = STREAK_RESET_SECS;
                        self.hud_hold = 2.8;
                        self.hud_bump = 1.0;

                        let new_tier = self.collected_count / MOTES_PER_STAMINA_TIER;
                        if new_tier > hero.stamina_tier {
                            hero.set_stamina_tier(new_tier, true);
                            self.upgrade_burst_pos = Some([hx, hy, hz]);
                            self.hud_hold = 4.2;
                            play(Sfx::LearnChord);
                        }
                    } else {
                        m.state = MoteState::Magnet { start, t };
                    }
                }
            }
        }
        any_collected
    }

    pub fn write_to_save(&self, save: &mut Save) {
        let byte_len = self.motes.len().div_ceil(8);
        let mut bytes = vec![0u8; byte_len];
        for (i, m) in self.motes.iter().enumerate() {
            if matches!(m.state, MoteState::Collected) {
                bytes[i / 8] |= 1 << (i % 8);
            }
        }
        let mut hex = String::with_capacity(byte_len * 2);
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{b:02x}");
        }
        save.set_world("motes_bits", hex);
        save.set_world("motes_total", self.collected_count.to_string());
    }

    pub fn restore_from_save(&mut self, save: &Save, hero: &mut Hero) {
        let mut restored = 0u32;
        if let Some(hex) = save.get_world("motes_bits") {
            let bytes: Vec<u8> = hex
                .as_bytes()
                .chunks_exact(2)
                .filter_map(|pair| {
                    let s = std::str::from_utf8(pair).ok()?;
                    u8::from_str_radix(s, 16).ok()
                })
                .collect();
            for (i, m) in self.motes.iter_mut().enumerate() {
                if bytes.get(i / 8).is_some_and(|b| (b & (1 << (i % 8))) != 0) {
                    m.state = MoteState::Collected;
                    restored += 1;
                } else {
                    m.state = MoteState::Idle;
                    m.pos = m.home;
                }
            }
        }
        let saved_total = save
            .get_world("motes_total")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        self.collected_count = restored.max(saved_total);
        let tier = self.collected_count / MOTES_PER_STAMINA_TIER;
        hero.set_stamina_tier(tier, false);
        hero.stamina = hero.max_stamina();
        hero.stamina_drain_tail = hero.stamina;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motes_populate_across_valley_and_100_motes_expand_stamina_ring() {
        let mut field = MoteField::new();
        assert!(
            field.total_count() >= 350,
            "expected rich roadside coverage (>=350 motes), got {}",
            field.total_count()
        );
        // Verify all three regional color palettes exist
        assert!(field.motes.iter().any(|m| m.tint == MoteTint::AquaGold));
        assert!(field.motes.iter().any(|m| m.tint == MoteTint::AmberGold));
        assert!(field.motes.iter().any(|m| m.tint == MoteTint::IceStar));

        // Walk Hero onto 100 motes -> stamina max capacity grows by +15% and Sfx::StaminaUp plays!
        let mut hero = Hero::new();
        assert!((hero.max_stamina() - 1.0).abs() < 1e-4);
        let mut heard_upgrade = false;
        let mut heard_pickup = false;
        for i in 0..100 {
            let [mx, my, mz] = field.motes[i].home;
            hero.teleport_to_xyz(mx, my - 0.5, mz);
            for _ in 0..25 {
                field.step(1.0 / 60.0, &mut hero, i as f32 * 0.1, &mut |s| {
                    if s == Sfx::MotePickup {
                        heard_pickup = true;
                    }
                    if s == Sfx::LearnChord {
                        heard_upgrade = true;
                    }
                });
            }
        }
        assert!(heard_pickup);
        assert!(heard_upgrade, "collecting 100 motes must trigger Sfx::LearnChord");
        assert_eq!(field.collected_count, 100);
        assert_eq!(hero.stamina_tier, 1);
        assert!((hero.max_stamina() - 1.15).abs() < 1e-4);

        // Save/restore roundtrip preserves exact collected count and stamina tier
        let mut save = Save::default();
        field.write_to_save(&mut save);
        let text = save.serialize_for_test();
        let mut loaded_save = Save::default();
        loaded_save.deserialize_for_test(&text);
        let mut restored = MoteField::new();
        let mut restored_hero = Hero::new();
        restored.restore_from_save(&loaded_save, &mut restored_hero);
        assert_eq!(restored.collected_count, 100);
        assert_eq!(restored_hero.stamina_tier, 1);
        assert!((restored_hero.max_stamina() - 1.15).abs() < 1e-4);
    }

    #[test]
    fn r1_sprint_accelerates_hero_drains_stamina_and_recovers() {
        let mut hero = Hero::new();
        let walk_in = crate::input::ActionInput { move_x: 1.0, ..Default::default() };
        let sprint_in = crate::input::ActionInput {
            move_x: 1.0,
            sprint_held: true,
            sprint_pressed: true,
            ..Default::default()
        };
        let mut walker = Hero::new();
        for _ in 0..45 {
            walker.step(1.0 / 60.0, walk_in, |_| {});
        }
        let mut burst_sfx = false;
        for _ in 0..45 {
            hero.step(1.0 / 60.0, sprint_in, |s| {
                if s == Sfx::SprintBurst {
                    burst_sfx = true;
                }
            });
        }
        assert!(burst_sfx, "starting R1 sprint must play Sfx::SprintBurst");
        assert!(hero.sprinting);
        assert!(
            hero.vx > walker.vx * 1.40,
            "sprinting vx ({:.2}) should significantly exceed walking vx ({:.2})",
            hero.vx,
            walker.vx
        );
        assert!(hero.stamina < 0.90 && hero.stamina_ring_alpha > 0.5);

        // Releasing R1 lets stamina regenerate smoothly back to max
        for _ in 0..240 {
            hero.step(1.0 / 60.0, crate::input::ActionInput::default(), |_| {});
        }
        assert!(!hero.sprinting);
        assert!((hero.stamina - hero.max_stamina()).abs() < 0.02);
    }
}
