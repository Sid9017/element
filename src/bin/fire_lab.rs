//! Interactive 8-Style Fire Morph & Ignition Gallery (`./scripts/dev.sh fire`).
//!
//! Compares 8 distinct animated transitions from the monochrome XPBD fluid black orb
//! -> Charge / Strain ("憋劲") -> Explosive Ignition -> Sustained Fire Form:
//!   1. Elemental Ember   (Pixar Elemental multi-layer luminous fluid flame + rising detached drops)
//!   2. Magma Crack       (Volcanic glowing fissures cracking the black shell -> charcoal shards shatter)
//!   3. Calcifer Spirit   (Ghibli playful blue-base flame with lively whipping tongues)
//!   4. Promare Geometric (Trigger-style sharp neon triangular/rhombus pop-art blaze)
//!   5. Blue-Core Plasma  (Hyper-hot blue/violet gas-jet ignition + electric arcs)
//!   6. Ink-Core Flame    (Black fluid core preserved inside roaring red-gold outer fire cloak)
//!   7. Liquid Oil-Drop   (Silky non-Newtonian molten sun-teardrop with warm breathing glow)
//!   8. Cel-Shaded Comic  (Cuphead/Adventure-Time bouncy layered fireball puffs + comic ring)
//!
//! Controls:
//!   Gallery view: Click any tile or press 1-8 to inspect & play full-screen; Space replays all.
//!   Solo play:    Arrows/WASD roll, Space/Up double-jump, Hold F/J/B charge & ignite (tap to toggle),
//!                 Q/E switch style 1-8, 0/Esc/Backspace return to 8-tile gallery.

#[allow(dead_code)]
#[path = "../fluid_hero.rs"]
mod fluid_hero;
#[allow(dead_code)]
#[path = "../input.rs"]
mod input;
#[allow(dead_code)]
#[path = "../vector_aa.rs"]
mod vector_aa;

use fluid_hero::{FluidHero, FluidMaterial, HeroControl, Vec2, N_VERTS};
use raylib_sys::{self as ffi, Color, ConfigFlags as F, KeyboardKey as K, MouseButton, Rectangle, Vector2};
use std::ffi::CString;
use std::f32::consts::{PI, TAU};
use vector_aa::{draw_aa_circle, draw_aa_expanded_polygon, draw_aa_polygon, draw_aa_var_curve, BLACK, WHITE};

const CYCLE_IDLE: f32 = 0.75;
const CYCLE_CHARGE: f32 = 1.30; // 0.75..2.05
const CYCLE_IGNITE: f32 = 0.45; // 2.05..2.50
const CYCLE_BURN: f32 = 2.60;   // 2.50..5.10
const CYCLE_COOL: f32 = 0.65;   // 5.10..5.75
const CYCLE_TOTAL: f32 = CYCLE_IDLE + CYCLE_CHARGE + CYCLE_IGNITE + CYCLE_BURN + CYCLE_COOL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FireStyle {
    ElementalEmber = 0,
    MagmaCrack = 1,
    CalciferSpirit = 2,
    PromareGeometric = 3,
    BlueCorePlasma = 4,
    InkCoreFlame = 5,
    LiquidOilDrop = 6,
    CelComicPuffs = 7,
}

impl FireStyle {
    const ALL: [FireStyle; 8] = [
        FireStyle::ElementalEmber,
        FireStyle::MagmaCrack,
        FireStyle::CalciferSpirit,
        FireStyle::PromareGeometric,
        FireStyle::BlueCorePlasma,
        FireStyle::InkCoreFlame,
        FireStyle::LiquidOilDrop,
        FireStyle::CelComicPuffs,
    ];

    fn title(self) -> &'static str {
        match self {
            FireStyle::ElementalEmber => "1. Elemental Ember",
            FireStyle::MagmaCrack => "2. Magma Crack",
            FireStyle::CalciferSpirit => "3. Calcifer Spirit",
            FireStyle::PromareGeometric => "4. Promare Geo",
            FireStyle::BlueCorePlasma => "5. Blue-Core Plasma",
            FireStyle::InkCoreFlame => "6. Ink-Core Flame",
            FireStyle::LiquidOilDrop => "7. Liquid Oil-Drop",
            FireStyle::CelComicPuffs => "8. Cel Comic Puffs",
        }
    }

    fn bg_color(self) -> Color {
        match self {
            FireStyle::ElementalEmber => rgb(20, 18, 28),
            FireStyle::MagmaCrack => rgb(24, 18, 20),
            FireStyle::CalciferSpirit => rgb(22, 22, 34),
            FireStyle::PromareGeometric => rgb(18, 16, 30),
            FireStyle::BlueCorePlasma => rgb(12, 18, 32),
            FireStyle::InkCoreFlame => rgb(244, 240, 232),
            FireStyle::LiquidOilDrop => rgb(24, 18, 16),
            FireStyle::CelComicPuffs => rgb(246, 242, 234),
        }
    }

    fn floor_color(self) -> Color {
        match self {
            FireStyle::InkCoreFlame | FireStyle::CelComicPuffs => rgb(24, 22, 26),
            _ => rgb(42, 38, 52),
        }
    }

    fn label_color(self) -> Color {
        match self {
            FireStyle::InkCoreFlame | FireStyle::CelComicPuffs => rgb(28, 26, 32),
            _ => rgb(236, 234, 242),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MorphPhase {
    Idle,
    Charging(u16), // 0..1000
    Igniting(u16), // 0..1000
    Burning,
    Cooling(u16),  // 0..1000
}

#[derive(Clone, Copy)]
struct Spark {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    life: f32,
    max_life: f32,
    col: Color,
    rot: f32,
    vrot: f32,
    shape: u8, // 0=drop/circle, 1=shard/quad, 2=diamond, 3=smoke, 4=ring
}

struct StyleDemo {
    style: FireStyle,
    hero: FluidHero,
    sparks: Vec<Spark>,
    cycle_t: f32,
    prev_ignited: bool,
    rng: u32,
    // Interactive solo state
    solo_charge: f32,
    solo_igniting: f32,
    solo_burning: bool,
    solo_cooling: f32,
    shake: f32,
}

fn next_rand(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state as f32) / (u32::MAX as f32)
}

impl StyleDemo {
    fn new(style: FireStyle, cx: f32, floor_y: f32, radius: f32) -> Self {
        Self {
            style,
            hero: FluidHero::new(FluidMaterial::ORIGIN_GEL, cx, floor_y, radius),
            sparks: Vec::with_capacity(128),
            cycle_t: 0.0,
            prev_ignited: false,
            rng: 0xF1A3_0017 ^ ((style as u32 + 1) * 7919),
            solo_charge: 0.0,
            solo_igniting: 0.0,
            solo_burning: false,
            solo_cooling: 0.0,
            shake: 0.0,
        }
    }

    fn reset(&mut self, cx: f32, floor_y: f32, radius: f32) {
        self.hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, cx, floor_y, radius);
        self.sparks.clear();
        self.cycle_t = 0.0;
        self.prev_ignited = false;
        self.solo_charge = 0.0;
        self.solo_igniting = 0.0;
        self.solo_burning = false;
        self.solo_cooling = 0.0;
        self.shake = 0.0;
    }

    fn rand(&mut self) -> f32 {
        next_rand(&mut self.rng)
    }

    fn phase_from_cycle(&self) -> (MorphPhase, f32) {
        let t = self.cycle_t;
        if t < CYCLE_IDLE {
            (MorphPhase::Idle, 0.0)
        } else if t < CYCLE_IDLE + CYCLE_CHARGE {
            let p = ((t - CYCLE_IDLE) / CYCLE_CHARGE).clamp(0.0, 1.0);
            (MorphPhase::Charging((p * 1000.0) as u16), p)
        } else if t < CYCLE_IDLE + CYCLE_CHARGE + CYCLE_IGNITE {
            let p = ((t - CYCLE_IDLE - CYCLE_CHARGE) / CYCLE_IGNITE).clamp(0.0, 1.0);
            (MorphPhase::Igniting((p * 1000.0) as u16), p)
        } else if t < CYCLE_IDLE + CYCLE_CHARGE + CYCLE_IGNITE + CYCLE_BURN {
            (MorphPhase::Burning, 1.0)
        } else {
            let p = ((t - CYCLE_IDLE - CYCLE_CHARGE - CYCLE_IGNITE - CYCLE_BURN) / CYCLE_COOL).clamp(0.0, 1.0);
            (MorphPhase::Cooling((p * 1000.0) as u16), p)
        }
    }

    fn phase_solo(&self) -> (MorphPhase, f32) {
        if self.solo_igniting > 0.0 {
            let p = 1.0 - self.solo_igniting;
            (MorphPhase::Igniting((p * 1000.0) as u16), p)
        } else if self.solo_burning {
            (MorphPhase::Burning, 1.0)
        } else if self.solo_cooling > 0.0 {
            let p = 1.0 - self.solo_cooling;
            (MorphPhase::Cooling((p * 1000.0) as u16), p)
        } else if self.solo_charge > 0.01 {
            (MorphPhase::Charging((self.solo_charge * 1000.0) as u16), self.solo_charge)
        } else {
            (MorphPhase::Idle, 0.0)
        }
    }

    fn apply_charge_physics(&mut self, p: f32, floor_y: f32, dt: f32) {
        let c = self.hero.centroid();
        let tremor = p * p * 3.8;
        let pulse = match self.style {
            // Cel comic does rhythmic 3-beat puff-squish-puff!
            FireStyle::CelComicPuffs => (p * TAU * 3.0).sin() * 0.28,
            // Liquid oil melts flat downward before rising
            FireStyle::LiquidOilDrop => -0.35 * p,
            // Magma swells slightly while vibrating under pressure
            FireStyle::MagmaCrack => 0.14 * p,
            _ => -0.24 * p,
        };
        let shake_x = (self.hero.time * 58.0 + self.style as usize as f32).sin() * tremor;
        for i in 0..N_VERTS {
            let rel = self.hero.pos[i].sub(c);
            let pull_x = if self.style == FireStyle::LiquidOilDrop {
                rel.x * (0.28 * p)
            } else {
                rel.x * pulse * 0.45
            };
            let pull_y = if self.style == FireStyle::LiquidOilDrop {
                120.0 * p
            } else {
                -rel.y * (0.35 * p) + 85.0 * p
            };
            self.hero.vel[i].x += (pull_x * 6.0 + shake_x * 26.0) * dt;
            self.hero.vel[i].y += pull_y * dt;
            if self.hero.pos[i].y > floor_y {
                self.hero.pos[i].y = floor_y;
            }
        }
        // Straining `> <` eyes during charge!
        self.hero.impact_squint = (0.35 + p * 0.65).min(1.0);

        // Emit style-specific pre-ignition charge particles
        if self.rand() < (0.18 + p * 0.52) {
            let ang = self.rand() * TAU;
            let r = self.hero.radius * (1.2 + self.rand() * 0.9);
            match self.style {
                FireStyle::ElementalEmber | FireStyle::BlueCorePlasma => {
                    // Inward-sucked luminous embers / plasma sparks
                    let start = Vec2::new(c.x + ang.cos() * r * 1.4, c.y + ang.sin() * r * 1.1);
                    let to_c = c.sub(start).scale(3.4);
                    let col = if self.style == FireStyle::BlueCorePlasma {
                        rgb(92, 224, 255)
                    } else {
                        rgb(255, 198, 72)
                    };
                    let size = 2.2 + next_rand(&mut self.rng) * 2.5;
                    self.sparks.push(Spark {
                        pos: start,
                        vel: to_c,
                        size,
                        life: 0.30,
                        max_life: 0.30,
                        col,
                        rot: 0.0,
                        vrot: 0.0,
                        shape: 0,
                    });
                }
                FireStyle::MagmaCrack | FireStyle::CelComicPuffs => {
                    // Rising steam / dark comic smoke curls + sizzling sparks
                    let is_smoke = next_rand(&mut self.rng) < 0.55;
                    let px = c.x + (next_rand(&mut self.rng) - 0.5) * self.hero.radius * 1.2;
                    let vx = (next_rand(&mut self.rng) - 0.5) * 40.0;
                    let vy = -70.0 - next_rand(&mut self.rng) * 65.0;
                    let size = if is_smoke {
                        5.0 + next_rand(&mut self.rng) * 4.5
                    } else {
                        2.5 + next_rand(&mut self.rng) * 2.0
                    };
                    self.sparks.push(Spark {
                        pos: Vec2::new(px, c.y - self.hero.radius * 0.55),
                        vel: Vec2::new(vx, vy),
                        size,
                        life: 0.42,
                        max_life: 0.42,
                        col: if is_smoke { rgba(92, 86, 98, 175) } else { rgb(255, 186, 48) },
                        rot: 0.0,
                        vrot: 0.0,
                        shape: if is_smoke { 3 } else { 0 },
                    });
                }
                FireStyle::PromareGeometric => {
                    let start = Vec2::new(c.x + ang.cos() * r * 1.35, c.y + ang.sin() * r * 1.35);
                    let to_c = c.sub(start).scale(3.8);
                    let col = if next_rand(&mut self.rng) < 0.5 { rgb(255, 58, 168) } else { rgb(56, 236, 255) };
                    let size = 4.0 + next_rand(&mut self.rng) * 3.0;
                    self.sparks.push(Spark {
                        pos: start,
                        vel: to_c,
                        size,
                        life: 0.28,
                        max_life: 0.28,
                        col,
                        rot: ang,
                        vrot: 7.0,
                        shape: 2,
                    });
                }
                _ => {
                    let px = c.x + (next_rand(&mut self.rng) - 0.5) * self.hero.radius;
                    let vx = (next_rand(&mut self.rng) - 0.5) * 50.0;
                    let vy = -60.0 - next_rand(&mut self.rng) * 75.0;
                    let size = 2.5 + next_rand(&mut self.rng) * 2.6;
                    self.sparks.push(Spark {
                        pos: Vec2::new(px, c.y - self.hero.radius * 0.6),
                        vel: Vec2::new(vx, vy),
                        size,
                        life: 0.35,
                        max_life: 0.35,
                        col: rgb(255, 164, 48),
                        rot: 0.0,
                        vrot: 0.0,
                        shape: 0,
                    });
                }
            }
        }
    }

    fn trigger_ignition_burst(&mut self) {
        let c = self.hero.centroid();
        self.shake = 1.0;
        self.hero.double_jump_pop = 1.0;
        self.hero.impact_squint = 0.0;

        // Explosive radial pop + upward hop on the XPBD soft body!
        for i in 0..N_VERTS {
            let dir = self.hero.pos[i].sub(c);
            let len = dir.len().max(1.0);
            let n = dir.scale(1.0 / len);
            let burst_spd = match self.style {
                FireStyle::MagmaCrack | FireStyle::PromareGeometric => 240.0,
                FireStyle::LiquidOilDrop => 150.0,
                _ => 195.0,
            };
            self.hero.vel[i].x += n.x * burst_spd;
            self.hero.vel[i].y += n.y * burst_spd - 250.0;
        }

        // Style-specific explosion particles
        let count = match self.style {
            FireStyle::MagmaCrack => 28,
            FireStyle::PromareGeometric => 24,
            _ => 22,
        };
        for k in 0..count {
            let ang = (k as f32 / count as f32) * TAU + (self.rand() - 0.5) * 0.25;
            let spd = 110.0 + self.rand() * 190.0;
            let (col, shape, size) = match self.style {
                FireStyle::MagmaCrack => {
                    if k % 2 == 0 {
                        (rgb(18, 16, 20), 1, 6.0 + self.rand() * 5.0) // Shattering black charcoal shell shards!
                    } else {
                        (rgb(255, 152, 24), 0, 3.5 + self.rand() * 3.5)
                    }
                }
                FireStyle::PromareGeometric => {
                    let c = match k % 3 {
                        0 => rgb(255, 58, 168),
                        1 => rgb(64, 240, 255),
                        _ => rgb(255, 224, 72),
                    };
                    (c, 2, 5.5 + self.rand() * 4.5)
                }
                FireStyle::BlueCorePlasma => {
                    let c = if k % 3 == 0 { WHITE } else if k % 3 == 1 { rgb(68, 222, 255) } else { rgb(146, 86, 255) };
                    (c, 0, 3.5 + self.rand() * 3.5)
                }
                FireStyle::CelComicPuffs => {
                    let c = if k % 2 == 0 { rgb(255, 108, 28) } else { rgb(255, 224, 52) };
                    (c, 0, 7.0 + self.rand() * 5.0)
                }
                _ => {
                    let c = if k % 3 == 0 { rgb(255, 242, 160) } else if k % 3 == 1 { rgb(255, 134, 28) } else { rgb(255, 62, 24) };
                    (c, 0, 3.8 + self.rand() * 4.0)
                }
            };
            let life = 0.45 + next_rand(&mut self.rng) * 0.42;
            let rot = next_rand(&mut self.rng) * TAU;
            let vrot = (next_rand(&mut self.rng) - 0.5) * 14.0;
            self.sparks.push(Spark {
                pos: c.add(Vec2::new(ang.cos() * 12.0, ang.sin() * 10.0)),
                vel: Vec2::new(ang.cos() * spd, ang.sin() * spd - 90.0),
                size,
                life,
                max_life: 0.85,
                col,
                rot,
                vrot,
                shape,
            });
        }
    }

    fn emit_burning_particles(&mut self) {
        let c = self.hero.centroid();
        let mv = self.hero.mean_vel();
        let r = self.hero.radius;
        if self.rand() > 0.58 {
            return;
        }
        let ox = (self.rand() - 0.5) * r * 1.15;
        let oy = -r * (0.55 + self.rand() * 0.45);
        let (col, shape, size, vy) = match self.style {
            FireStyle::ElementalEmber => {
                // Signature Pixar Elemental detached rising flame droplets!
                let c = if self.rand() < 0.35 {
                    rgb(255, 228, 86)
                } else if self.rand() < 0.75 {
                    rgb(255, 118, 26)
                } else {
                    rgb(245, 58, 22)
                };
                (c, 0, 4.2 + self.rand() * 4.5, -105.0 - self.rand() * 90.0)
            }
            FireStyle::MagmaCrack => {
                if self.rand() < 0.35 {
                    (rgb(22, 18, 22), 1, 4.0 + self.rand() * 3.0, -75.0 - self.rand() * 55.0)
                } else {
                    (rgb(255, 134, 24), 0, 3.0 + self.rand() * 3.2, -95.0 - self.rand() * 75.0)
                }
            }
            FireStyle::CalciferSpirit => {
                let c = if self.rand() < 0.25 { rgb(84, 178, 255) } else { rgb(255, 198, 42) };
                (c, 0, 3.2 + self.rand() * 3.0, -110.0 - self.rand() * 80.0)
            }
            FireStyle::PromareGeometric => {
                let c = if self.rand() < 0.45 {
                    rgb(255, 54, 168)
                } else if self.rand() < 0.8 {
                    rgb(56, 238, 255)
                } else {
                    rgb(255, 228, 72)
                };
                (c, 2, 4.5 + self.rand() * 3.8, -125.0 - self.rand() * 95.0)
            }
            FireStyle::BlueCorePlasma => {
                let c = if self.rand() < 0.45 {
                    rgb(92, 234, 255)
                } else if self.rand() < 0.8 {
                    rgb(148, 88, 255)
                } else {
                    WHITE
                };
                (c, 0, 3.0 + self.rand() * 3.2, -145.0 - self.rand() * 110.0)
            }
            FireStyle::InkCoreFlame => {
                let c = if self.rand() < 0.5 { rgb(255, 76, 24) } else { rgb(255, 206, 36) };
                (c, 0, 3.6 + self.rand() * 3.4, -105.0 - self.rand() * 80.0)
            }
            FireStyle::LiquidOilDrop => {
                // Very sparse, gentle glowing golden fireflies
                if self.rand() < 0.55 {
                    return;
                }
                (rgb(255, 232, 132), 0, 2.5 + self.rand() * 2.2, -68.0 - self.rand() * 45.0)
            }
            FireStyle::CelComicPuffs => {
                let c = if self.rand() < 0.55 { rgb(255, 112, 24) } else { rgb(255, 218, 42) };
                (c, 0, 6.2 + self.rand() * 5.2, -92.0 - self.rand() * 68.0)
            }
        };
        let vx = -mv.x * 0.25 + (next_rand(&mut self.rng) - 0.5) * 34.0;
        let life = 0.36 + next_rand(&mut self.rng) * 0.36;
        let rot = next_rand(&mut self.rng) * TAU;
        let vrot = (next_rand(&mut self.rng) - 0.5) * 9.0;
        self.sparks.push(Spark {
            pos: Vec2::new(c.x + ox, c.y + oy),
            vel: Vec2::new(vx, vy),
            size,
            life,
            max_life: 0.72,
            col,
            rot,
            vrot,
            shape,
        });
    }

    fn update_sparks(&mut self, dt: f32) {
        let drag = if self.style == FireStyle::MagmaCrack { 140.0 } else { -30.0 };
        for s in &mut self.sparks {
            s.pos.x += s.vel.x * dt;
            s.pos.y += s.vel.y * dt;
            if s.shape == 1 {
                s.vel.y += 380.0 * dt; // Heavy charcoal shards fall under gravity!
            } else {
                s.vel.y += drag * dt;
            }
            s.rot += s.vrot * dt;
            s.life -= dt;
        }
        self.sparks.retain(|s| s.life > 0.0);
        if self.sparks.len() > 140 {
            let cut = self.sparks.len() - 140;
            self.sparks.drain(0..cut);
        }
    }

    fn step_gallery(&mut self, dt: f32, floor_y: f32, min_x: f32, max_x: f32) {
        self.shake = (self.shake - dt * 2.8).max(0.0);
        self.cycle_t = (self.cycle_t + dt) % CYCLE_TOTAL;
        let (phase, p) = self.phase_from_cycle();
        match phase {
            MorphPhase::Idle => {
                self.prev_ignited = false;
                self.hero.mat = FluidMaterial::ORIGIN_GEL;
            }
            MorphPhase::Charging(_) => {
                self.prev_ignited = false;
                self.apply_charge_physics(p, floor_y, dt);
            }
            MorphPhase::Igniting(_) => {
                if !self.prev_ignited {
                    self.prev_ignited = true;
                    self.trigger_ignition_burst();
                }
                self.emit_burning_particles();
            }
            MorphPhase::Burning => {
                self.emit_burning_particles();
            }
            MorphPhase::Cooling(_) => {
                self.prev_ignited = false;
            }
        }
        let ctrl = HeroControl {
            move_x: 0.0,
            jump_pressed: false,
            jump_held: false,
        };
        self.hero.step(dt, ctrl, floor_y, min_x, max_x);
        self.update_sparks(dt);
    }

    fn step_solo(
        &mut self,
        dt: f32,
        ctrl: HeroControl,
        charge_held: bool,
        toggle_pressed: bool,
        floor_y: f32,
        min_x: f32,
        max_x: f32,
    ) {
        self.shake = (self.shake - dt * 2.8).max(0.0);
        if self.solo_igniting > 0.0 {
            self.solo_igniting = (self.solo_igniting - dt / CYCLE_IGNITE).max(0.0);
            self.emit_burning_particles();
        } else if self.solo_burning {
            self.emit_burning_particles();
            if toggle_pressed {
                self.solo_burning = false;
                self.solo_cooling = 1.0;
            }
        } else if self.solo_cooling > 0.0 {
            self.solo_cooling = (self.solo_cooling - dt / CYCLE_COOL).max(0.0);
        } else if charge_held {
            self.solo_charge = (self.solo_charge + dt / 0.85).min(1.0);
            self.apply_charge_physics(self.solo_charge, floor_y, dt);
            if self.solo_charge >= 1.0 {
                self.solo_charge = 0.0;
                self.solo_burning = true;
                self.solo_igniting = 1.0;
                self.trigger_ignition_burst();
            }
        } else if self.solo_charge > 0.35 {
            // Releasing after partial strain still ignites snappily!
            self.solo_charge = 0.0;
            self.solo_burning = true;
            self.solo_igniting = 1.0;
            self.trigger_ignition_burst();
        } else {
            self.solo_charge = (self.solo_charge - dt * 2.5).max(0.0);
        }

        // Fire form feels slightly lighter & nimbler when burning
        let mut mat = FluidMaterial::ORIGIN_GEL;
        if self.solo_burning {
            mat.gravity_scale = 0.88;
            mat.max_speed = 365.0;
            mat.jump_speed = 625.0;
        }
        self.hero.mat = mat;
        self.hero.step(dt, ctrl, floor_y, min_x, max_x);
        self.update_sparks(dt);
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
        a: (a.a as f32 + (b.a as f32 - a.a as f32) * t) as u8,
    }
}

/// Soft multi-ring additive radial glow — gives Pixar Elemental luminous translucency without hard dark rims.
fn draw_soft_glow(center: Vec2, max_r: f32, col: Color, intensity: f32, aa_px: f32) {
    if intensity <= 0.01 {
        return;
    }
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::BeginBlendMode(ffi::BlendMode::BLEND_ADDITIVE as i32);
    }
    for k in 0..5 {
        let f = (k as f32 + 1.0) / 5.0;
        let r = max_r * (0.35 + 0.65 * f);
        let a = ((1.0 - f * 0.78).powi(2) * intensity * col.a as f32).clamp(0.0, 255.0) as u8;
        draw_aa_circle(center, r, Color { a, ..col }, aa_px);
    }
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::EndBlendMode();
    }
}

/// Graceful S-curving tapered flame tongue rising from the hero's silhouette (Pixar Elemental & Ghibli lick!).
#[allow(clippy::too_many_arguments)]
fn draw_flame_tongue(
    base: Vec2,
    height: f32,
    base_width: f32,
    lean_x: f32,
    time: f32,
    phase: f32,
    col: Color,
    aa_px: f32,
) {
    if height < 4.0 || base_width < 2.0 {
        return;
    }
    let segs = 14;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = i as f32 / segs as f32; // 0 = root, 1 = sharp tip
        let wave = (u * 3.8 - time * 9.5 + phase).sin() * base_width * 0.65 * u;
        let drift = lean_x * u * u;
        pts.push(Vec2::new(base.x + wave + drift, base.y - height * u));
    }
    draw_aa_var_curve(
        &pts,
        |u| {
            let taper = (1.0 - u).powf(0.82);
            (base_width * taper).max(0.8)
        },
        col,
        aa_px,
    );
}

/// Morphs the live XPBD B-Spline contour upward into organic rising flame tongues
/// driven by traveling multi-harmonic waves + real hero velocity drag!
#[allow(clippy::too_many_arguments)]
fn build_flame_layer(
    contour: &[Vec2],
    center: Vec2,
    vel: Vec2,
    radius: f32,
    time: f32,
    scale_x: f32,
    lift_top: f32,
    tongue_amp: f32,
    freq: f32,
    phase: f32,
    sharpness: f32,
) -> Vec<Vec2> {
    let drag_x = (-vel.x * 0.085).clamp(-radius * 0.75, radius * 0.75);
    contour
        .iter()
        .map(|&p| {
            let rel = p.sub(center);
            let ny = rel.y / radius.max(1.0); // -1 at top, +1 at bottom
            let top_w = ((-ny).max(0.0)).powf(1.35);
            let ang = rel.y.atan2(rel.x);
            let w1 = (ang * freq - time * 8.5 + phase).sin();
            let w2 = (ang * (freq + 2.0) + time * 11.2 - phase * 1.4).sin();
            let lick = (0.55 * w1 + 0.45 * w2) * 0.5 + 0.5;
            let lick_shaped = lick.powf(sharpness);

            // Taper slightly near tip while pulling upward into vivid tongues
            let pinch = 1.0 - top_w * 0.24;
            let sway = (time * 6.4 + phase + ny * 2.2).sin() * radius * 0.14 * top_w;
            let x = center.x + rel.x * scale_x * pinch + (drag_x + sway) * top_w;
            let y = center.y + rel.y * (1.0 + 0.06 * top_w) - top_w * (lift_top + tongue_amp * lick_shaped) * radius;
            Vec2::new(x, y)
        })
        .collect()
}

/// Draw crisp stylized eyes with configurable color so eyes stay super expressive on bright flames too!
fn draw_styled_eyes(hero: &FluidHero, center: Vec2, floor_y: f32, eye_col: Color, outline_col: Option<Color>, aa_px: f32) {
    let (_, _, _, max_y) = hero.bounds();
    let half_w = hero.eye_half_w;
    let half_h = hero.eye_half_h;
    let lean_x = hero.eye_lean;
    let mv = hero.mean_vel();
    let airborne = ((floor_y - max_y) / 24.0).clamp(0.0, 1.0);
    let speed_signed = hero.eye_speed;
    let vy_norm = (mv.y / 650.0).clamp(-0.34, 0.28);
    let roll_z = 0.08 * speed_signed * (1.0 - airborne)
        + vy_norm * 0.28 * speed_signed.clamp(-1.0, 1.0) * airborne;

    let eye_specs = [
        (hero.face_yaw - 0.31, hero.face_pitch),
        (hero.face_yaw + 0.31, hero.face_pitch),
    ];
    let r_scale = hero.radius / 54.0;

    let project = |eyaw: f32, epitch: f32, du: f32, dv: f32| -> Vec2 {
        let (sr, cr) = roll_z.sin_cos();
        let rdu = du * cr - dv * sr;
        let rdv = du * sr + dv * cr;
        let (sy, cy) = eyaw.sin_cos();
        let (sp, cp) = epitch.sin_cos();
        let nx = sy * cp;
        let ny = sp;
        let nz = cy * cp;
        let (tux, tuy, tuz) = (cy, 0.0f32, -sy);
        let (tvx, tvy, tvz) = (-sy * sp, cp, -cy * sp);
        let r = (rdu * rdu + rdv * rdv).sqrt();
        let (p3x, p3y, p3z) = if r > 1e-5 {
            let dx = tux * (rdu / r) + tvx * (rdv / r);
            let dy = tuy * (rdu / r) + tvy * (rdv / r);
            let dz = tuz * (rdu / r) + tvz * (rdv / r);
            let (sr2, cr2) = r.sin_cos();
            let qx = nx * cr2 + dx * sr2;
            let qy = ny * cr2 + dy * sr2;
            let qz = nz * cr2 + dz * sr2;
            let l = (qx * qx + qy * qy + qz * qz).sqrt().max(1e-6);
            (qx / l, qy / l, qz / l)
        } else {
            (nx, ny, nz)
        };
        const CAM_D: f32 = 3.8;
        let persp = (CAM_D - 1.0) / (CAM_D - p3z.clamp(-0.9, 0.99));
        let px = p3x * persp;
        let py = p3y * persp;
        let rx = half_w * 0.88;
        let ry = half_h * 0.88;
        let shear_x = -py * lean_x * half_w * 0.22;
        Vec2::new(center.x + px * rx + shear_x, center.y + py * ry)
    };

    for (idx, (eyaw, epitch)) in eye_specs.into_iter().enumerate() {
        let depth_scale = eyaw.cos().clamp(0.55, 1.0);
        let hw = 0.215;
        let hh = 0.370;

        if airborne > 0.35 {
            let segs = 22;
            let pop = 1.0 + hero.double_jump_pop * 0.22;
            let mut pts = Vec::with_capacity(segs + 1);
            for k in 0..=segs {
                let t = k as f32 / segs as f32;
                let u = (t - 0.5) * 2.0 * hw * 0.88;
                let v = hh * 0.22 - (1.0 - (t * 2.0 - 1.0).powi(2)) * hh * 0.66 * pop;
                pts.push(project(eyaw, epitch, u, v));
            }
            let w_scale = (0.78 + 0.22 * depth_scale) * r_scale;
            if let Some(oc) = outline_col {
                draw_aa_var_curve(&pts, |t| (4.4 + 6.4 * (t * PI).sin().powf(0.85)) * w_scale, oc, aa_px);
            }
            draw_aa_var_curve(&pts, |t| (2.5 + 5.8 * (t * PI).sin().powf(0.85)) * w_scale, eye_col, aa_px);
        } else if hero.impact_squint > 0.30 {
            let sgn = if idx == 0 { 1.0 } else { -1.0 };
            let segs = 16;
            let mut pts = Vec::with_capacity(segs + 1);
            for k in 0..=segs {
                let t = k as f32 / segs as f32;
                let u0 = -sgn * hw * 0.90;
                let um = sgn * hw * 0.84;
                let (u, v) = if t < 0.5 {
                    let s = t * 2.0;
                    let q = s * s * (3.0 - 2.0 * s);
                    (u0 + (um - u0) * q, -hh * 0.50 * (1.0 - s))
                } else {
                    let s = (t - 0.5) * 2.0;
                    let q = s * s * (3.0 - 2.0 * s);
                    (um + (u0 - um) * q, hh * 0.50 * s)
                };
                pts.push(project(eyaw, epitch, u, v));
            }
            let w_scale = (0.78 + 0.22 * depth_scale) * r_scale;
            if let Some(oc) = outline_col {
                draw_aa_var_curve(&pts, |t| (4.2 + 5.2 * (t * PI).sin().powf(0.75)) * w_scale, oc, aa_px);
            }
            draw_aa_var_curve(&pts, |t| (2.5 + 4.7 * (t * PI).sin().powf(0.75)) * w_scale, eye_col, aa_px);
        } else {
            let cur_hh = (hh * (1.0 - hero.blink_amount * 0.85)).max(0.055);
            let cur_hw = hw * (1.0 + hero.blink_amount * 0.14);
            let eye_c = project(eyaw, epitch, 0.0, 0.0);
            let samples = 30;
            let mut poly = Vec::with_capacity(samples);
            for k in 0..samples {
                let a = k as f32 * TAU / samples as f32;
                let ca = a.cos();
                let sa = a.sin();
                let u = ca.signum() * ca.abs().powf(0.74) * cur_hw;
                let v = sa.signum() * sa.abs().powf(0.74) * cur_hh;
                poly.push(project(eyaw, epitch, u, v));
            }
            if let Some(oc) = outline_col {
                draw_aa_expanded_polygon(eye_c, &poly, 1.8 * r_scale + 0.6, oc, aa_px);
            }
            draw_aa_polygon(eye_c, &poly, eye_col, aa_px);
        }
    }
}

fn draw_demo(demo: &StyleDemo, phase: MorphPhase, p: f32, floor_y: f32, aa_px: f32) {
    let (contour, raw_center, _) = demo.hero.sample_bspline_contour(floor_y, 5);
    let shake_off = if demo.shake > 0.0 {
        Vec2::new(
            (demo.hero.time * 62.0).sin() * demo.shake * 4.0,
            (demo.hero.time * 74.0).cos() * demo.shake * 3.0,
        )
    } else {
        Vec2::default()
    };
    let center = raw_center.add(shake_off);
    let shifted: Vec<Vec2> = contour.iter().map(|pt| pt.add(shake_off)).collect();
    let mv = demo.hero.mean_vel();
    let t = demo.hero.time;
    let r = demo.hero.radius;

    // Flame intensity 0.0 (black orb) .. 1.0 (full burning fire)
    let flame_amt = match phase {
        MorphPhase::Idle => 0.0,
        MorphPhase::Charging(_) => 0.0,
        MorphPhase::Igniting(_) => (p * 1.4).min(1.0),
        MorphPhase::Burning => 1.0,
        MorphPhase::Cooling(_) => (1.0 - p).max(0.0),
    };
    let charge_amt = match phase {
        MorphPhase::Charging(_) => p,
        _ => 0.0,
    };
    let ignite_p = match phase {
        MorphPhase::Igniting(_) => Some(p),
        _ => None,
    };

    // Draw background shockwaves / glow halos first
    if let Some(ip) = ignite_p {
        let wave_r = r * (0.9 + ip * 2.1);
        let alpha = ((1.0 - ip) * 210.0) as u8;
        let ring_col = match demo.style {
            FireStyle::BlueCorePlasma => rgba(88, 226, 255, alpha),
            FireStyle::PromareGeometric => rgba(255, 58, 168, alpha),
            FireStyle::LiquidOilDrop => rgba(255, 224, 112, alpha),
            _ => rgba(255, 168, 42, alpha),
        };
        if demo.style == FireStyle::PromareGeometric {
            // Sharp rotating diamond shockwave
            let pts: Vec<Vec2> = (0..4)
                .map(|k| {
                    let a = k as f32 * TAU * 0.25 + ip * 0.8;
                    Vec2::new(center.x + a.cos() * wave_r, center.y + a.sin() * wave_r)
                })
                .collect();
            draw_aa_polygon(center, &pts, rgba(ring_col.r, ring_col.g, ring_col.b, alpha / 2), aa_px);
        } else {
            unsafe {
                ffi::DrawRing(
                    Vector2 { x: center.x, y: center.y },
                    (wave_r - 7.0 * (1.0 - ip)).max(1.0),
                    wave_r,
                    0.0,
                    360.0,
                    36,
                    ring_col,
                );
            }
        }
    }

    // Main style-specific body rendering!
    match demo.style {
        // 1. Pixar Elemental: Multi-layer luminous translucent liquid-gas flames + S-curving ribbons + additive glow!
        FireStyle::ElementalEmber => {
            if flame_amt > 0.02 {
                let drag = (-mv.x * 0.09).clamp(-r * 0.8, r * 0.8);
                // Soft Pixar additive radiance aura
                draw_soft_glow(center.add(Vec2::new(0.0, -r * 0.30)), r * 2.15 * flame_amt, rgba(255, 118, 28, 95), flame_amt, aa_px);
                // Rising S-curve translucent outer flame wisps (Ember's signature silhouette!)
                for (ox, h, bw, ph) in [
                    (-0.46f32, 1.45f32, 0.44f32, 0.2f32),
                    (0.0, 1.92, 0.56, 1.6),
                    (0.46, 1.38, 0.42, 3.1),
                    (-0.22, 1.68, 0.36, 4.5),
                    (0.24, 1.62, 0.36, 5.4),
                ] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.28)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag + ox * r * 0.25,
                        t,
                        ph,
                        rgba(255, 74, 20, (210.0 * flame_amt) as u8),
                        aa_px,
                    );
                }
                let outer = build_flame_layer(&shifted, center, mv, r, t, 1.12, 0.72 * flame_amt, 0.48 * flame_amt, 3.0, 0.0, 1.4);
                draw_aa_polygon(center, &outer, rgba(255, 82, 22, (235.0 * flame_amt) as u8), aa_px);
                // Mid luminous tangerine tongue layer
                for (ox, h, bw, ph) in [(-0.28f32, 1.25f32, 0.34f32, 0.9f32), (0.04, 1.52, 0.42, 2.2), (0.30, 1.18, 0.32, 3.8)] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.18)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag * 0.75,
                        t * 1.15,
                        ph,
                        rgba(255, 166, 26, (240.0 * flame_amt) as u8),
                        aa_px,
                    );
                }
                let mid = build_flame_layer(&shifted, center, mv, r, t * 1.18, 0.96, 0.44 * flame_amt, 0.32 * flame_amt, 4.0, 1.7, 1.5);
                draw_aa_polygon(center, &mid, rgba(255, 168, 28, (245.0 * flame_amt) as u8), aa_px);
                // Radiant white-lemon inner core
                let core = build_flame_layer(&shifted, center, mv, r, t * 1.35, 0.72, 0.22 * flame_amt, 0.16 * flame_amt, 3.0, 3.1, 1.2);
                draw_aa_polygon(center, &core, rgba(255, 248, 178, (248.0 * flame_amt) as u8), aa_px);
                draw_soft_glow(center.add(Vec2::new(0.0, -r * 0.10)), r * 0.95 * flame_amt, rgba(255, 240, 150, 75), flame_amt, aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, rgb(52, 24, 14), Some(rgb(255, 252, 224)), aa_px);
            } else {
                let glow_col = lerp_c(BLACK, rgb(120, 28, 12), charge_amt * 0.7);
                draw_soft_glow(center, r * (0.9 + charge_amt * 0.8), rgba(255, 128, 32, 90), charge_amt, aa_px);
                draw_aa_expanded_polygon(center, &shifted, 1.6, rgba(255, 130, 36, (charge_amt * 220.0) as u8), aa_px);
                draw_aa_polygon(center, &shifted, glow_col, aa_px);
                if charge_amt > 0.1 {
                    draw_soft_glow(center, r * (0.45 + charge_amt * 0.55), rgba(255, 212, 82, 135), charge_amt, aa_px);
                }
                let ec = lerp_c(WHITE, rgb(255, 236, 132), charge_amt);
                draw_styled_eyes(&demo.hero, center, floor_y, ec, None, aa_px);
            }
        }

        // 2. Magma Crack: Black basalt shell cracks with glowing orange fissures -> shatters into fire!
        FireStyle::MagmaCrack => {
            if flame_amt > 0.02 {
                let drag = (-mv.x * 0.08).clamp(-r * 0.7, r * 0.7);
                draw_soft_glow(center, r * 1.85 * flame_amt, rgba(255, 84, 18, 85), flame_amt, aa_px);
                for (ox, h, bw, ph) in [(-0.42f32, 1.25f32, 0.36f32, 0.5f32), (0.0, 1.62, 0.48, 2.0), (0.42, 1.20, 0.34, 3.6)] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.24)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag,
                        t * 1.1,
                        ph,
                        rgb(236, 52, 14),
                        aa_px,
                    );
                }
                let outer = build_flame_layer(&shifted, center, mv, r, t, 1.10, 0.56 * flame_amt, 0.40 * flame_amt, 5.0, 0.4, 1.6);
                draw_aa_polygon(center, &outer, rgb(236, 56, 16), aa_px);
                let mid = build_flame_layer(&shifted, center, mv, r, t * 1.2, 0.90, 0.30 * flame_amt, 0.24 * flame_amt, 4.0, 2.0, 1.4);
                draw_aa_polygon(center, &mid, rgb(255, 168, 28), aa_px);
                let core = build_flame_layer(&shifted, center, mv, r, t, 0.58, 0.12 * flame_amt, 0.10 * flame_amt, 3.0, 0.0, 1.2);
                draw_aa_polygon(center, &core, rgb(255, 246, 182), aa_px);
                // Floating dark charred crust flakes orbiting the rim
                for k in 0..4 {
                    let a = t * 2.2 + k as f32 * TAU * 0.25;
                    let p_f = Vec2::new(center.x + a.cos() * r * 1.12, center.y + a.sin() * r * 0.82 - r * 0.15);
                    draw_aa_circle(p_f, 4.2, rgb(28, 22, 24), aa_px);
                }
                draw_styled_eyes(&demo.hero, center, floor_y, rgb(34, 16, 12), Some(rgb(255, 232, 146)), aa_px);
            } else {
                draw_aa_expanded_polygon(center, &shifted, 1.4, rgba(255, 108, 22, (charge_amt * 200.0) as u8), aa_px);
                draw_aa_polygon(center, &shifted, BLACK, aa_px);
                if charge_amt > 0.05 {
                    let crack_c = lerp_c(rgb(255, 86, 18), rgb(255, 242, 136), charge_amt);
                    for k in 0..5 {
                        let a = k as f32 * TAU / 5.0 + 0.35;
                        let reach = r * (0.25 + charge_amt * 0.72);
                        let mid = center.add(Vec2::new((a + 0.22).cos() * reach * 0.52, (a + 0.22).sin() * reach * 0.46));
                        let tip = center.add(Vec2::new(a.cos() * reach, a.sin() * reach * 0.85));
                        draw_aa_var_curve(&[center, mid, tip], |u| (1.2 + charge_amt * 3.6) * (1.0 - u * 0.7), crack_c, aa_px);
                    }
                }
                let ec = lerp_c(WHITE, rgb(255, 198, 56), charge_amt);
                draw_styled_eyes(&demo.hero, center, floor_y, ec, None, aa_px);
            }
        }

        // 3. Calcifer (Studio Ghibli): Whipping asymmetric flame tails + soft glowing blue hearth base!
        FireStyle::CalciferSpirit => {
            if flame_amt > 0.02 {
                let drag = (-mv.x * 0.10).clamp(-r * 0.85, r * 0.85);
                draw_soft_glow(center.add(Vec2::new(0.0, -r * 0.25)), r * 1.9 * flame_amt, rgba(255, 132, 26, 70), flame_amt, aa_px);
                for (ox, h, bw, ph) in [
                    (-0.52f32, 1.55f32, 0.38f32, 0.4f32),
                    (-0.12, 2.05, 0.52, 1.8),
                    (0.32, 1.70, 0.42, 3.2),
                    (0.58, 1.25, 0.30, 4.9),
                ] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.18)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag + ox * r * 0.35,
                        t * 1.25,
                        ph,
                        rgb(248, 82, 20),
                        aa_px,
                    );
                }
                let outer = build_flame_layer(&shifted, center, mv, r, t * 1.25, 1.04, 0.62 * flame_amt, 0.45 * flame_amt, 3.0, 0.9, 1.6);
                draw_aa_polygon(center, &outer, rgb(248, 86, 22), aa_px);
                let mid = build_flame_layer(&shifted, center, mv, r, t * 1.15, 0.86, 0.46 * flame_amt, 0.34 * flame_amt, 4.0, 2.2, 1.3);
                draw_aa_polygon(center, &mid, rgb(255, 224, 54), aa_px);
                // Soft blue hearth glow at the lower rim (doesn't overlap eyes!)
                let base_c = Vec2::new(center.x, center.y + r * 0.54);
                draw_soft_glow(base_c, r * 0.85 * flame_amt, rgba(64, 178, 255, 165), flame_amt, aa_px);
                draw_styled_eyes(&demo.hero, center.add(Vec2::new(0.0, -4.0)), floor_y, WHITE, Some(rgb(36, 20, 14)), aa_px);
            } else {
                draw_aa_expanded_polygon(center, &shifted, 1.2, rgba(255, 255, 255, 90), aa_px);
                draw_aa_polygon(center, &shifted, BLACK, aa_px);
                if charge_amt > 0.12 {
                    draw_flame_tongue(
                        Vec2::new(center.x, center.y - r * 0.65),
                        r * (0.55 + charge_amt * 0.95),
                        r * 0.42 * charge_amt,
                        0.0,
                        t * 1.8,
                        0.0,
                        rgb(76, 188, 255),
                        aa_px,
                    );
                }
                draw_styled_eyes(&demo.hero, center, floor_y, WHITE, None, aa_px);
            }
        }

        // 4. Promare / Studio Trigger: Sharp neon geometric triangular/faceted blaze!
        FireStyle::PromareGeometric => {
            if flame_amt > 0.02 {
                // Sharp polygonal outer neon-magenta & tangerine shards
                let n = 11;
                let mut outer = Vec::with_capacity(n);
                let mut inner = Vec::with_capacity(n);
                for k in 0..n {
                    let a = k as f32 * TAU / n as f32 - PI * 0.5;
                    let spike = if k % 2 == 0 { 1.48 } else { 0.88 };
                    let top_boost = if a.sin() < 0.0 { 1.0 + (-a.sin()) * 0.55 } else { 0.85 };
                    let jitter = 1.0 + (t * 14.0 + k as f32 * 2.1).sin() * 0.16;
                    let rx = r * spike * jitter * flame_amt;
                    let ry = r * spike * top_boost * jitter * flame_amt;
                    outer.push(Vec2::new(center.x + a.cos() * rx, center.y + a.sin() * ry));
                    inner.push(Vec2::new(center.x + a.cos() * rx * 0.68, center.y + a.sin() * ry * 0.68));
                }
                draw_aa_polygon(center, &outer, rgb(255, 52, 148), aa_px);
                draw_aa_polygon(center, &inner, rgb(255, 166, 32), aa_px);
                // Crisp cyan-white geometric diamond core
                let core_r = r * 0.56 * flame_amt;
                let core = [
                    Vec2::new(center.x, center.y - core_r * 1.25),
                    Vec2::new(center.x + core_r * 0.92, center.y),
                    Vec2::new(center.x, center.y + core_r * 0.88),
                    Vec2::new(center.x - core_r * 0.92, center.y),
                ];
                draw_aa_polygon(center, &core, rgb(124, 248, 255), aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, rgb(24, 16, 42), Some(WHITE), aa_px);
            } else {
                // Contracting neon cyan/pink geometric charging triangle ring
                if charge_amt > 0.05 {
                    let rr = r * (1.85 - charge_amt * 0.72);
                    let pts: Vec<Vec2> = (0..3)
                        .map(|k| {
                            let a = k as f32 * TAU / 3.0 + t * 5.0;
                            Vec2::new(center.x + a.cos() * rr, center.y + a.sin() * rr)
                        })
                        .collect();
                    draw_aa_polygon(center, &pts, rgba(255, 54, 168, (charge_amt * 170.0) as u8), aa_px);
                }
                draw_aa_expanded_polygon(center, &shifted, 1.6, rgb(64, 240, 255), aa_px);
                draw_aa_polygon(center, &shifted, BLACK, aa_px);
                let ec = lerp_c(WHITE, rgb(92, 246, 255), charge_amt);
                draw_styled_eyes(&demo.hero, center, floor_y, ec, None, aa_px);
            }
        }

        // 5. Blue-Core Plasma: Ultra-hot Elemental Ember angry blue/violet jet flame!
        FireStyle::BlueCorePlasma => {
            if flame_amt > 0.02 {
                let drag = (-mv.x * 0.08).clamp(-r * 0.75, r * 0.75);
                draw_soft_glow(center.add(Vec2::new(0.0, -r * 0.32)), r * 2.25 * flame_amt, rgba(96, 82, 255, 105), flame_amt, aa_px);
                for (ox, h, bw, ph) in [(-0.36f32, 1.65f32, 0.36f32, 0.3f32), (0.0, 2.20, 0.48, 1.9), (0.36, 1.62, 0.34, 3.5)] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.22)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag,
                        t * 1.55,
                        ph,
                        rgba(132, 68, 255, 225),
                        aa_px,
                    );
                }
                let outer = build_flame_layer(&shifted, center, mv, r, t * 1.45, 1.10, 0.82 * flame_amt, 0.54 * flame_amt, 4.0, 0.5, 1.8);
                draw_aa_polygon(center, &outer, rgba(132, 68, 255, 225), aa_px);
                for (ox, h, bw, ph) in [(-0.18f32, 1.32f32, 0.28f32, 1.1f32), (0.12, 1.52, 0.34, 2.7)] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.16)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag * 0.7,
                        t * 1.65,
                        ph,
                        rgb(42, 206, 255),
                        aa_px,
                    );
                }
                let mid = build_flame_layer(&shifted, center, mv, r, t * 1.6, 0.94, 0.54 * flame_amt, 0.36 * flame_amt, 5.0, 2.0, 1.5);
                draw_aa_polygon(center, &mid, rgb(42, 198, 255), aa_px);
                let core = build_flame_layer(&shifted, center, mv, r, t * 1.8, 0.68, 0.28 * flame_amt, 0.18 * flame_amt, 3.0, 3.4, 1.2);
                draw_aa_polygon(center, &core, rgb(236, 252, 255), aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, rgb(18, 36, 86), Some(WHITE), aa_px);
            } else {
                draw_soft_glow(center, r * (0.9 + charge_amt * 0.8), rgba(64, 218, 255, 105), charge_amt, aa_px);
                let rim = rgba(64, 218, 255, (50.0 + charge_amt * 205.0) as u8);
                draw_aa_expanded_polygon(center, &shifted, 1.5 + charge_amt * 3.5, rim, aa_px);
                draw_aa_polygon(center, &shifted, lerp_c(BLACK, rgb(18, 28, 64), charge_amt * 0.7), aa_px);
                if charge_amt > 0.25 {
                    let a = t * 19.0;
                    let p0 = center.add(Vec2::new(a.cos() * r * 0.9, a.sin() * r * 0.8));
                    let p1 = center.add(Vec2::new((a + 0.5).cos() * r * 1.25, (a + 0.5).sin() * r * 1.15));
                    let p2 = center.add(Vec2::new((a + 1.0).cos() * r * 0.95, (a + 1.0).sin() * r * 0.85));
                    draw_aa_var_curve(&[p0, p1, p2], |_| 2.0 * charge_amt, rgb(146, 242, 255), aa_px);
                }
                let ec = lerp_c(WHITE, rgb(146, 246, 255), charge_amt);
                draw_styled_eyes(&demo.hero, center, floor_y, ec, None, aa_px);
            }
        }

        // 6. Ink-Core Shadow Flame: Preserves the iconic black fluid core inside a roaring red-gold fire cloak!
        FireStyle::InkCoreFlame => {
            if flame_amt > 0.02 {
                let drag = (-mv.x * 0.09).clamp(-r * 0.8, r * 0.8);
                for (ox, h, bw, ph) in [
                    (-0.56f32, 1.48f32, 0.42f32, 0.2f32),
                    (-0.08, 1.98, 0.54, 1.5),
                    (0.46, 1.54, 0.44, 2.9),
                ] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.20)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag + ox * r * 0.2,
                        t * 1.25,
                        ph,
                        rgb(242, 54, 22),
                        aa_px,
                    );
                }
                let outer = build_flame_layer(&shifted, center, mv, r, t * 1.25, 1.24, 0.78 * flame_amt, 0.54 * flame_amt, 4.0, 0.2, 1.5);
                draw_aa_polygon(center, &outer, rgb(242, 54, 22), aa_px);
                for (ox, h, bw, ph) in [(-0.28f32, 1.18f32, 0.30f32, 0.8f32), (0.18, 1.34, 0.36, 2.2)] {
                    draw_flame_tongue(
                        center.add(Vec2::new(ox * r, -r * 0.14)),
                        h * r * flame_amt,
                        bw * r * flame_amt,
                        drag * 0.7,
                        t * 1.35,
                        ph,
                        rgb(255, 204, 34),
                        aa_px,
                    );
                }
                let mid = build_flame_layer(&shifted, center, mv, r, t * 1.35, 1.10, 0.48 * flame_amt, 0.36 * flame_amt, 5.0, 1.8, 1.3);
                draw_aa_polygon(center, &mid, rgb(255, 204, 34), aa_px);
                // Original black fluid hero remains unmistakable at the heart!
                draw_aa_polygon(center, &shifted, BLACK, aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, rgb(255, 248, 210), None, aa_px);
            } else {
                let boil = build_flame_layer(&shifted, center, mv, r, t * 1.5, 1.0 + charge_amt * 0.14, 0.28 * charge_amt, 0.34 * charge_amt, 6.0, 0.0, 1.8);
                draw_aa_expanded_polygon(center, &boil, 1.6, rgba(255, 92, 24, (charge_amt * 230.0) as u8), aa_px);
                draw_aa_polygon(center, &boil, BLACK, aa_px);
                let ec = lerp_c(WHITE, rgb(255, 218, 62), charge_amt);
                draw_styled_eyes(&demo.hero, center, floor_y, ec, None, aa_px);
            }
        }

        // 7. Liquid Oil-Drop: Silky non-Newtonian molten teardrop with warm breathing glow!
        FireStyle::LiquidOilDrop => {
            if flame_amt > 0.02 {
                let breath = 1.0 + (t * 4.5).sin() * 0.05;
                let drag = (-mv.x * 0.07).clamp(-r * 0.65, r * 0.65);
                draw_soft_glow(center.add(Vec2::new(0.0, -r * 0.25)), r * 2.25 * breath * flame_amt, rgba(255, 158, 32, 95), flame_amt, aa_px);
                draw_flame_tongue(
                    center.add(Vec2::new(0.0, -r * 0.30)),
                    r * 1.55 * flame_amt,
                    r * 0.84 * flame_amt,
                    drag,
                    t * 0.72,
                    0.0,
                    rgb(255, 132, 22),
                    aa_px,
                );
                let outer = build_flame_layer(&shifted, center, mv, r, t * 0.75, 1.02, 0.72 * flame_amt, 0.16 * flame_amt, 1.0, 0.0, 1.1);
                draw_aa_polygon(center, &outer, rgb(255, 128, 22), aa_px);
                let inner = build_flame_layer(&shifted, center, mv, r, t * 0.85, 0.82, 0.42 * flame_amt, 0.10 * flame_amt, 1.0, 0.6, 1.1);
                draw_aa_polygon(center, &inner, rgb(255, 226, 98), aa_px);
                draw_soft_glow(center.add(Vec2::new(0.0, r * 0.04)), r * 0.78 * flame_amt, rgba(255, 250, 212, 110), flame_amt, aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, rgb(76, 36, 12), None, aa_px);
            } else {
                draw_soft_glow(center, r * (0.85 + charge_amt * 0.75), rgba(255, 198, 72, 90), charge_amt, aa_px);
                draw_aa_expanded_polygon(center, &shifted, 1.3, rgba(255, 198, 72, (charge_amt * 190.0) as u8), aa_px);
                draw_aa_polygon(center, &shifted, BLACK, aa_px);
                if charge_amt > 0.15 {
                    let drop_r = r * (0.20 + charge_amt * 0.44);
                    draw_aa_circle(center.add(Vec2::new(0.0, -r * 0.15 * charge_amt)), drop_r, rgba(255, 214, 78, (charge_amt * 235.0) as u8), aa_px);
                }
                draw_styled_eyes(&demo.hero, center, floor_y, WHITE, None, aa_px);
            }
        }

        // 8. Cel-Shaded Comic Puffs: Bouncy layered circular fireball puffs (Cuphead / Adventure Time)!
        FireStyle::CelComicPuffs => {
            if flame_amt > 0.02 {
                // Dark comic ink outline silhouette around bouncy circular puffs
                let puffs = [
                    (0.0f32, -0.88f32, 0.56f32, 0.0f32),
                    (-0.56, -0.45, 0.52, 1.3),
                    (0.56, -0.45, 0.52, 2.6),
                    (-0.34, -0.10, 0.62, 3.8),
                    (0.34, -0.10, 0.62, 5.1),
                ];
                // Pass 1: crisp black comic outline
                draw_aa_expanded_polygon(center, &shifted, 4.0, BLACK, aa_px);
                for (ox, oy, rad, ph) in puffs {
                    let bob = (t * 9.0 + ph).sin() * 0.12;
                    let p_c = Vec2::new(
                        center.x + ox * r * flame_amt - mv.x * 0.04,
                        center.y + (oy - bob) * r * flame_amt,
                    );
                    draw_aa_circle(p_c, r * (rad + bob * 0.35) * flame_amt + 3.2, BLACK, aa_px);
                }
                // Pass 2: bright comic orange-red fill
                draw_aa_polygon(center, &shifted, rgb(255, 84, 24), aa_px);
                for (ox, oy, rad, ph) in puffs {
                    let bob = (t * 9.0 + ph).sin() * 0.12;
                    let p_c = Vec2::new(
                        center.x + ox * r * flame_amt - mv.x * 0.04,
                        center.y + (oy - bob) * r * flame_amt,
                    );
                    draw_aa_circle(p_c, r * (rad + bob * 0.35) * flame_amt, rgb(255, 84, 24), aa_px);
                }
                // Pass 3: sunny yellow inner cel-highlight puffs
                draw_aa_circle(center.add(Vec2::new(0.0, -r * 0.15)), r * 0.72 * flame_amt, rgb(255, 218, 42), aa_px);
                draw_aa_circle(center.add(Vec2::new(0.0, -r * 0.58)), r * 0.36 * flame_amt, rgb(255, 218, 42), aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, WHITE, Some(BLACK), aa_px);
            } else {
                let rim = if charge_amt > 0.5 { rgb(255, 112, 24) } else { WHITE };
                draw_aa_expanded_polygon(center, &shifted, 2.0 + charge_amt * 2.5, rim, aa_px);
                draw_aa_polygon(center, &shifted, BLACK, aa_px);
                draw_styled_eyes(&demo.hero, center, floor_y, WHITE, None, aa_px);
            }
        }
    }

    // Draw sparks & debris on top
    for s in &demo.sparks {
        let ratio = (s.life / s.max_life).clamp(0.0, 1.0);
        let col = Color {
            a: (s.col.a as f32 * ratio) as u8,
            ..s.col
        };
        let sz = s.size * (0.45 + 0.55 * ratio);
        match s.shape {
            1 => {
                // Rotating angular charcoal shard
                let pts: Vec<Vec2> = (0..4)
                    .map(|k| {
                        let a = s.rot + k as f32 * TAU * 0.25 + if k % 2 == 0 { 0.2 } else { -0.2 };
                        Vec2::new(s.pos.x + a.cos() * sz, s.pos.y + a.sin() * sz * 0.72)
                    })
                    .collect();
                draw_aa_polygon(s.pos, &pts, col, aa_px);
            }
            2 => {
                // Sharp neon diamond
                let pts: Vec<Vec2> = (0..4)
                    .map(|k| {
                        let a = s.rot + k as f32 * TAU * 0.25;
                        let mult = if k % 2 == 0 { 1.35 } else { 0.65 };
                        Vec2::new(s.pos.x + a.cos() * sz * mult, s.pos.y + a.sin() * sz * mult)
                    })
                    .collect();
                draw_aa_polygon(s.pos, &pts, col, aa_px);
            }
            _ => {
                draw_aa_circle(s.pos, sz, col, aa_px);
            }
        }
    }
}

fn draw_text_c(text: &str, x: i32, y: i32, size: i32, col: Color) {
    if let Ok(c) = CString::new(text) {
        unsafe { ffi::DrawText(c.as_ptr(), x, y, size, col) };
    }
}

fn main() {
    let capture = std::env::var("FIRE_LAB_CAPTURE").ok();
    let capture_t: f32 = std::env::var("FIRE_LAB_TIME")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.85);

    let mut flags = F::FLAG_VSYNC_HINT as u32 | F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32;
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }

    let batch = unsafe {
        ffi::SetTraceLogLevel(ffi::TraceLogLevel::LOG_ERROR as i32);
        ffi::SetConfigFlags(flags);
        ffi::InitWindow(1280, 760, c"Elements Fire Morph Gallery (1-8 Solo Play · Space Replay)".as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("fire_lab: failed to open window");
            std::process::exit(1);
        }
        let mut batch = Box::new(ffi::rlLoadRenderBatch(64, 4096));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        batch
    };

    let tile_w = 320.0f32;
    let tile_h = 380.0f32;
    let tile_floor = 296.0f32;
    let mut demos: Vec<StyleDemo> = FireStyle::ALL
        .into_iter()
        .map(|s| StyleDemo::new(s, tile_w * 0.5, tile_floor, 42.0))
        .collect();

    let mut solo_idx: Option<usize> = None;
    let mut solo_demo = StyleDemo::new(FireStyle::ElementalEmber, 640.0, 560.0, 58.0);

    // Pre-step for deterministic capture if requested
    if capture.is_some() {
        let steps = (capture_t * 60.0).round() as usize;
        for _ in 0..steps {
            for d in &mut demos {
                d.step_gallery(1.0 / 60.0, tile_floor, 18.0, tile_w - 18.0);
            }
        }
    }
    let mut capture_frames = capture.as_ref().map(|_| 3usize);

    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() {
            1.0 / 60.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.05)
        };
        let sw = unsafe { ffi::GetScreenWidth().max(1) as f32 };
        let sh = unsafe { ffi::GetScreenHeight().max(1) as f32 };

        if capture.is_none() {
            unsafe {
                // Number keys 1..8 open solo play; 0 / Esc / Backspace return to gallery
                let keys = [
                    K::KEY_ONE,
                    K::KEY_TWO,
                    K::KEY_THREE,
                    K::KEY_FOUR,
                    K::KEY_FIVE,
                    K::KEY_SIX,
                    K::KEY_SEVEN,
                    K::KEY_EIGHT,
                ];
                for (i, &k) in keys.iter().enumerate() {
                    if ffi::IsKeyPressed(k as i32) {
                        solo_idx = Some(i);
                        solo_demo = StyleDemo::new(FireStyle::ALL[i], sw * 0.5, sh * 0.78, 60.0);
                    }
                }
                if solo_idx.is_some()
                    && (ffi::IsKeyPressed(K::KEY_ZERO as i32)
                        || ffi::IsKeyPressed(K::KEY_ESCAPE as i32)
                        || ffi::IsKeyPressed(K::KEY_BACKSPACE as i32))
                {
                    solo_idx = None;
                }
            }
        }

        if let Some(idx) = solo_idx {
            let floor_y = sh * 0.78;
            let (move_x, jump_p, jump_h, charge_h, toggle_p, prev_s, next_s, reset_p) = unsafe {
                let mut mx = 0.0f32;
                if ffi::IsKeyDown(K::KEY_LEFT as i32) || ffi::IsKeyDown(K::KEY_A as i32) {
                    mx -= 1.0;
                }
                if ffi::IsKeyDown(K::KEY_RIGHT as i32) || ffi::IsKeyDown(K::KEY_D as i32) {
                    mx += 1.0;
                }
                (
                    mx,
                    ffi::IsKeyPressed(K::KEY_SPACE as i32) || ffi::IsKeyPressed(K::KEY_UP as i32) || ffi::IsKeyPressed(K::KEY_W as i32) || ffi::IsKeyPressed(K::KEY_K as i32),
                    ffi::IsKeyDown(K::KEY_SPACE as i32) || ffi::IsKeyDown(K::KEY_UP as i32) || ffi::IsKeyDown(K::KEY_W as i32) || ffi::IsKeyDown(K::KEY_K as i32),
                    ffi::IsKeyDown(K::KEY_F as i32) || ffi::IsKeyDown(K::KEY_J as i32) || ffi::IsKeyDown(K::KEY_B as i32),
                    ffi::IsKeyPressed(K::KEY_F as i32) || ffi::IsKeyPressed(K::KEY_J as i32) || ffi::IsKeyPressed(K::KEY_B as i32),
                    ffi::IsKeyPressed(K::KEY_Q as i32),
                    ffi::IsKeyPressed(K::KEY_E as i32),
                    ffi::IsKeyPressed(K::KEY_R as i32) || ffi::IsKeyPressed(K::KEY_O as i32),
                )
            };
            if prev_s {
                let ni = (idx + 7) % 8;
                solo_idx = Some(ni);
                solo_demo.style = FireStyle::ALL[ni];
            } else if next_s {
                let ni = (idx + 1) % 8;
                solo_idx = Some(ni);
                solo_demo.style = FireStyle::ALL[ni];
            } else if reset_p {
                solo_demo.reset(sw * 0.5, floor_y, 60.0);
            }

            solo_demo.step_solo(
                dt,
                HeroControl {
                    move_x,
                    jump_pressed: jump_p,
                    jump_held: jump_h,
                },
                charge_h,
                toggle_p,
                floor_y,
                32.0,
                sw - 32.0,
            );
            let (phase, p) = solo_demo.phase_solo();

            unsafe {
                ffi::BeginDrawing();
                ffi::ClearBackground(solo_demo.style.bg_color());
                ffi::DrawRectangleRec(Rectangle { x: 0.0, y: floor_y, width: sw, height: sh - floor_y + 4.0 }, solo_demo.style.floor_color());
                draw_demo(&solo_demo, phase, p, floor_y, 1.15);

                let lc = solo_demo.style.label_color();
                draw_text_c(solo_demo.style.title(), 26, 22, 28, lc);
                draw_text_c(
                    "Hold [F / J] Strain -> Ignite  |  [Arrows/WASD] Roll  |  [Space] Double-Jump  |  [Q/E] Prev/Next  |  [Esc] Back to 8-Grid",
                    26,
                    58,
                    16,
                    Color { a: 185, ..lc },
                );
                ffi::EndDrawing();
            }
        } else {
            // 4x2 Gallery Overview
            let cell_w = sw / 4.0;
            let cell_h = sh / 2.0;
            if capture.is_none() {
                unsafe {
                    if ffi::IsKeyPressed(K::KEY_SPACE as i32) || ffi::IsKeyPressed(K::KEY_R as i32) {
                        for d in &mut demos {
                            d.reset(tile_w * 0.5, tile_floor, 42.0);
                        }
                    }
                    if ffi::IsMouseButtonPressed(MouseButton::MOUSE_BUTTON_LEFT as i32) {
                        let m = ffi::GetMousePosition();
                        let col = (m.x / cell_w).floor() as i32;
                        let row = (m.y / cell_h).floor() as i32;
                        if (0..4).contains(&col) && (0..2).contains(&row) {
                            let i = (row * 4 + col) as usize;
                            solo_idx = Some(i);
                            solo_demo = StyleDemo::new(FireStyle::ALL[i], sw * 0.5, sh * 0.78, 60.0);
                        }
                    }
                }
                for d in &mut demos {
                    d.step_gallery(dt, tile_floor, 18.0, tile_w - 18.0);
                }
            }

            unsafe {
                ffi::BeginDrawing();
                ffi::ClearBackground(rgb(14, 14, 18));

                for (i, d) in demos.iter().enumerate() {
                    let col_i = (i % 4) as f32;
                    let row_i = (i / 4) as f32;
                    let vx = col_i * cell_w;
                    let vy = row_i * cell_h;

                    // Scissor & transform each tile to its virtual 320x380 stage
                    ffi::BeginScissorMode(vx as i32, vy as i32, cell_w.ceil() as i32, cell_h.ceil() as i32);
                    let scale = (cell_w / tile_w).min(cell_h / tile_h);
                    let ox = vx + (cell_w - tile_w * scale) * 0.5;
                    let oy = vy + (cell_h - tile_h * scale) * 0.5;
                    let cam = ffi::Camera2D {
                        offset: Vector2 { x: ox, y: oy },
                        target: Vector2 { x: 0.0, y: 0.0 },
                        rotation: 0.0,
                        zoom: scale,
                    };
                    ffi::DrawRectangleRec(Rectangle { x: vx, y: vy, width: cell_w, height: cell_h }, d.style.bg_color());
                    ffi::BeginMode2D(cam);

                    ffi::DrawRectangleRec(
                        Rectangle { x: -40.0, y: tile_floor, width: tile_w + 80.0, height: tile_h - tile_floor + 60.0 },
                        d.style.floor_color(),
                    );
                    let (phase, p) = d.phase_from_cycle();
                    draw_demo(d, phase, p, tile_floor, 1.1 / scale.max(0.5));

                    // Clean phase indicator bar at bottom of tile
                    let bar_w = tile_w - 36.0;
                    let prog = d.cycle_t / CYCLE_TOTAL;
                    let phase_col = match phase {
                        MorphPhase::Idle => rgb(120, 128, 140),
                        MorphPhase::Charging(_) => rgb(255, 196, 48),
                        MorphPhase::Igniting(_) => WHITE,
                        MorphPhase::Burning => rgb(255, 86, 32),
                        MorphPhase::Cooling(_) => rgb(110, 146, 186),
                    };
                    ffi::DrawRectangleRec(Rectangle { x: 18.0, y: tile_h - 18.0, width: bar_w, height: 5.0 }, rgba(128, 128, 140, 80));
                    ffi::DrawRectangleRec(Rectangle { x: 18.0, y: tile_h - 18.0, width: bar_w * prog, height: 5.0 }, phase_col);

                    ffi::EndMode2D();

                    // Tile header label & subtle divider
                    let lc = d.style.label_color();
                    draw_text_c(d.style.title(), (vx + 14.0) as i32, (vy + 12.0) as i32, 18, lc);
                    let phase_tag = match phase {
                        MorphPhase::Idle => "IDLE",
                        MorphPhase::Charging(_) => "STRAIN...",
                        MorphPhase::Igniting(_) => "IGNITE!",
                        MorphPhase::Burning => "FIRE FORM",
                        MorphPhase::Cooling(_) => "COOL",
                    };
                    draw_text_c(phase_tag, (vx + cell_w - 94.0) as i32, (vy + 14.0) as i32, 13, Color { a: 185, ..lc });
                    ffi::DrawRectangleLinesEx(Rectangle { x: vx, y: vy, width: cell_w, height: cell_h }, 1.0, rgba(120, 124, 140, 90));
                    ffi::EndScissorMode();
                }

                ffi::EndDrawing();
            }
        }

        if let (Some(path), Some(n)) = (&capture, &mut capture_frames) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let img = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(img, c.as_ptr());
                    }
                    ffi::UnloadImage(img);
                }
                break;
            }
        }
    }

    unsafe {
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch);
        ffi::CloseWindow();
    }
}
