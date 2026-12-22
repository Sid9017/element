//! Painterly Scheme C + D Particle & Spirit-Mist VFX System for Elements:
//! - Scheme C (东方水墨金箔与青烟气韵): tumbling hammered gold-leaf flakes + soft curling
//!   celadon-white & pale-gold incense/wind spirit-mist ribbons (zero hard edges).
//! - Scheme D (《对马岛》克制自然微光): ultra-soft lantern firebox hearth glow (pairing with
//!   warm lantern grass-tip bounce lighting in `grove.frag`), restrained 4-point sunlit
//!   crystalline glints on collectibles, sunlit pollen flecks, and golden mushroom spore bursts.
//! - Replaces ALL raw geometric VFX (ground rings, translucent spheres, cylinder rings).
use super::{
    encounters::{
        CarriedProp, FLAT_STONE_PICK, FLAT_STONE_SLOT, MUSHROOMS, PEBBLE_POS, SEESAW_PIVOT,
    },
    gpu::Material,
    physics::Environment,
    scene::{
        smooth, terrain, LANTERN_POS, RESONANCE_PILLAR_POS, ROOT_HOLLOW_POS, SW_COVE_CENTER,
        Z4_WATER_LEVEL,
    },
    sim::Hero,
    story::Story,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

pub const VFX_KIND_HEARTH_GLOW: f32 = 0.0;
pub const VFX_KIND_GOLD_LEAF: f32 = 1.0;
pub const VFX_KIND_GLINT: f32 = 2.0;
pub const VFX_KIND_POLLEN: f32 = 3.0;
pub const VFX_KIND_MIST_RIBBON: f32 = 4.0;

/// Maximum vertices per dynamic GPU batch (2 batches: alpha-blended + additive).
const MAX_BATCH_VERTS: usize = 12_000;
/// Maximum active distance from camera target to emit world-anchored VFX.
const VFX_CULL_DIST: f32 = 26.0;

#[derive(Clone, Copy, Debug)]
pub struct VfxBillboard {
    pub pos: V,
    pub radius: f32,
    pub color: Color,
    pub kind: f32,
    pub seed: f32,
    pub rot: f32,
    pub additive: bool,
}

#[derive(Clone, Debug)]
pub struct VfxRibbon {
    pub points: Vec<(V, f32)>, // (world center, half-width)
    pub color: Color,
    pub seed: f32,
    pub scroll_speed: f32,
    pub additive: bool,
}

/// Pure-Rust, headless-testable per-frame VFX emitter output (zero OpenGL dependency).
#[derive(Default)]
pub struct VfxFrame {
    pub billboards: Vec<VfxBillboard>,
    pub ribbons: Vec<VfxRibbon>,
}

impl VfxFrame {
    pub fn clear(&mut self) {
        self.billboards.clear();
        self.ribbons.clear();
    }

    fn push_billboard(&mut self, b: VfxBillboard) {
        if self.billboards.len() < 1200 {
            self.billboards.push(b);
        }
    }

    fn push_ribbon(&mut self, r: VfxRibbon) {
        if self.ribbons.len() < 96 && r.points.len() >= 2 {
            self.ribbons.push(r);
        }
    }
}

/// Deterministic lightweight hash for smooth per-mote offsets without RNG state drift.
fn hash1(n: f32) -> f32 {
    (n.sin() * 43_758.547).fract().abs()
}

/// Emit all Scheme C + D particles and curling spirit-mist ribbons for the current frame.
pub fn emit_ch1_vfx(
    out: &mut VfxFrame,
    hero: &Hero,
    env: &Environment,
    story: &Story,
    focus: V,
) {
    out.clear();
    let t = hero.time;
    let breeze = env.breeze_intensity();
    let in_range = |x: f32, z: f32| (x - focus.x).hypot(z - focus.z) <= VFX_CULL_DIST;

    // -------------------------------------------------------------------------
    // 1. Stone Lanterns (Lit hearth glow + gold-leaf embers + smoothly faded
    //    near fast-travel incense mist; Next unlit lantern smoothly faded smoke)
    // -------------------------------------------------------------------------
    let fades = &story.vfx_fades;
    for (idx, &(lx, lz)) in LANTERN_POS.iter().enumerate() {
        if !in_range(lx, lz) {
            continue;
        }
        let ly = terrain(lx, lz);
        let glow = story.lantern_glow[idx];
        let firebox_y = if idx % 2 == 0 { 1.13 } else { 1.02 };

        if glow > 0.02 {
            let core = V::new(lx, ly + firebox_y, lz);
            let pulse = (0.92 + 0.10 * (t * 2.8 + idx as f32).sin()) * glow;

            // Scheme D: Ultra-soft Gaussian firebox core + warm atmospheric spill (ZERO sphere edges!)
            // Slightly lifted forward on SE camera axis (+0.11, 0, +0.34) so it sits cleanly in front of the
            // Tripo stone lantern firebox aperture instead of getting depth-occluded inside the solid roof!
            let glow_pos = core + V::new(0.11, -0.02, 0.34);
            out.push_billboard(VfxBillboard {
                pos: glow_pos,
                radius: 0.30 * pulse,
                color: Color::new(255, 220, 118, (225.0 * glow).min(255.0) as u8),
                kind: VFX_KIND_HEARTH_GLOW,
                seed: idx as f32 * 0.71,
                rot: 0.0,
                additive: false,
            });
            out.push_billboard(VfxBillboard {
                pos: glow_pos,
                radius: 0.72 * pulse,
                color: Color::new(255, 178, 56, (128.0 * glow).min(255.0) as u8),
                kind: VFX_KIND_HEARTH_GLOW,
                seed: idx as f32 * 0.71 + 2.3,
                rot: 0.0,
                additive: true,
            });

            // Scheme C: Tumbling hammered gold-leaf embers drifting gently skyward from the firebox
            // Drawn in alpha blend so warm saturated gold leaf stays jewel-bright in daylight!
            let [wx, wz] = env.wind(lx, lz);
            for k in 0..10 {
                let fk = k as f32;
                let seed = idx as f32 * 13.7 + fk * 2.91;
                let u = (t * (0.19 + 0.08 * hash1(seed)) + hash1(seed + 4.2)).fract();
                let angle = fk * 1.9 + u * 3.8 + t * 0.55;
                let rad = 0.24 + u * 0.56 + 0.08 * (u * TAU + seed).sin();
                let px = lx + angle.cos() * rad + wx * u * 0.35;
                let pz = lz + angle.sin() * rad + wz * u * 0.35;
                let py = ly + firebox_y - 0.14 + u * 1.48;
                let env_a = smooth(0.0, 0.16, u) * (1.0 - smooth(0.68, 1.0, u));
                let alpha = (env_a * 240.0 * glow).clamp(0.0, 255.0) as u8;
                if alpha > 4 {
                    out.push_billboard(VfxBillboard {
                        pos: V::new(px, py, pz),
                        radius: 0.062 + 0.032 * hash1(seed + 1.3),
                        color: if k % 3 == 0 {
                            Color::new(255, 244, 176, alpha)
                        } else {
                            Color::new(255, 202, 76, alpha)
                        },
                        kind: VFX_KIND_GOLD_LEAF,
                        seed,
                        rot: t * (1.2 + hash1(seed + 8.0)) + seed,
                        additive: false,
                    });
                }
            }

            // Scheme C: 2 delicate curling celadon-ivory incense mist wisps lifting beside the stone eaves
            for r in 0..2 {
                let fr = r as f32;
                let mut pts = Vec::with_capacity(11);
                let base_ang = fr * PI + t * 0.22 + idx as f32;
                for s in 0..=10 {
                    let u = s as f32 / 10.0;
                    let ang = base_ang + u * 2.15;
                    let rad = 0.34 + 0.26 * (u * PI).sin() + u * 0.24;
                    let sway = (u * 4.5 - t * 1.3 + fr * 2.4).sin() * 0.10;
                    let px = lx + ang.cos() * rad + sway + wx * u * 0.28;
                    let pz = lz + ang.sin() * rad - sway * 0.6 + wz * u * 0.28;
                    let py = ly + 0.55 + u * 1.32;
                    let hw = 0.10 + 0.11 * (u * PI).sin();
                    pts.push((V::new(px, py, pz), hw));
                }
                out.push_ribbon(VfxRibbon {
                    points: pts,
                    color: Color::new(230, 244, 232, (92.0 * glow).clamp(0.0, 255.0) as u8),
                    seed: idx as f32 * 3.1 + fr * 5.3,
                    scroll_speed: 0.42,
                    additive: false,
                });
            }

            // Near lit lantern fast-travel resonance (smooth proximity + time fade, zero sudden popping!)
            let near_f = fades.lantern_near[idx];
            if near_f > 0.01 {
                for r in 0..3 {
                    let fr = r as f32;
                    let mut pts = Vec::with_capacity(13);
                    let start_ang = fr * (TAU / 3.0) + t * 0.55;
                    for s in 0..=12 {
                        let u = s as f32 / 12.0;
                        let ang = start_ang + u * 2.45;
                        let rad = (0.92 + 0.22 * (u * PI).sin() - u * 0.16) * (0.86 + 0.14 * near_f);
                        let px = lx + ang.cos() * rad;
                        let pz = lz + ang.sin() * rad;
                        let py = terrain(px, pz) + 0.22 + u * 0.72 + (u * TAU - t * 1.8).sin() * 0.06;
                        let hw = (0.11 + 0.08 * (u * PI).sin()) * (0.85 + 0.15 * near_f);
                        pts.push((V::new(px, py, pz), hw));
                    }
                    out.push_ribbon(VfxRibbon {
                        points: pts,
                        color: if r == 0 {
                            Color::new(252, 234, 168, (128.0 * near_f * glow) as u8)
                        } else {
                            Color::new(212, 242, 230, (114.0 * near_f * glow) as u8)
                        },
                        seed: idx as f32 * 4.7 + fr * 2.9,
                        scroll_speed: 0.58,
                        additive: false,
                    });
                }
                for k in 0..9 {
                    let seed = 41.0 + k as f32 * 3.7;
                    let u = (t * 0.26 + hash1(seed)).fract();
                    let ang = t * 0.65 + k as f32 * (TAU / 9.0) + u * 1.4;
                    let rad = 0.78 + 0.36 * hash1(seed + 1.1);
                    let px = lx + ang.cos() * rad;
                    let pz = lz + ang.sin() * rad;
                    let py = terrain(px, pz) + 0.22 + u * 1.15;
                    let a = (smooth(0.0, 0.18, u) * (1.0 - smooth(0.7, 1.0, u)) * 238.0 * near_f * glow) as u8;
                    if a > 3 {
                        out.push_billboard(VfxBillboard {
                            pos: V::new(px, py, pz),
                            radius: 0.064 + 0.028 * hash1(seed + 2.4),
                            color: Color::new(255, 214, 92, a),
                            kind: VFX_KIND_GOLD_LEAF,
                            seed,
                            rot: t * 1.8 + seed,
                            additive: false,
                        });
                    }
                }
            }
        }
        let beacon_f = fades.lantern_beacon[idx];
        if beacon_f > 0.01 {
            // Next unlit lantern beacon (smoothly cross-fades out when lit!)
            let [wx, wz] = env.wind(lx, lz);
            for r in 0..2 {
                let fr = r as f32;
                let mut pts = Vec::with_capacity(13);
                for s in 0..=12 {
                    let u = s as f32 / 12.0;
                    let sway_x = (u * 4.2 - t * 1.25 + fr * 3.1).sin() * (0.14 + u * 0.20);
                    let sway_z = (u * 3.4 - t * 1.05 + fr * 2.1).cos() * (0.12 + u * 0.16);
                    let px = lx + sway_x + wx * u * 0.36;
                    let pz = lz + sway_z + wz * u * 0.36;
                    let py = ly + 1.15 + u * 2.15;
                    let hw = 0.11 + 0.13 * (u * PI).sin();
                    pts.push((V::new(px, py, pz), hw));
                }
                out.push_ribbon(VfxRibbon {
                    points: pts,
                    color: Color::new(210, 244, 240, (124.0 * beacon_f) as u8),
                    seed: idx as f32 * 7.3 + fr * 4.1,
                    scroll_speed: 0.52,
                    additive: false,
                });
            }
            for k in 0..6 {
                let seed = 88.0 + idx as f32 * 5.0 + k as f32 * 3.3;
                let u = (t * 0.28 + hash1(seed)).fract();
                let sway = (u * 5.2 + t * 1.1 + seed).sin() * 0.22;
                let px = lx + sway + wx * u * 0.28;
                let pz = lz - sway * 0.65 + wz * u * 0.28;
                let py = ly + 1.20 + u * 2.05;
                let a = (smooth(0.0, 0.18, u) * (1.0 - smooth(0.72, 1.0, u)) * 185.0 * beacon_f) as u8;
                if a > 3 {
                    out.push_billboard(VfxBillboard {
                        pos: V::new(px, py, pz),
                        radius: 0.042 + 0.020 * hash1(seed + 1.9),
                        color: Color::new(224, 250, 244, a),
                        kind: if k % 2 == 0 { VFX_KIND_GOLD_LEAF } else { VFX_KIND_POLLEN },
                        seed,
                        rot: t * 1.4 + seed,
                        additive: true,
                    });
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // 2. Carried Prop Target Sockets (smoothly faded in/out!)
    // -------------------------------------------------------------------------
    if fades.socket_flat > 0.01 && in_range(FLAT_STONE_SLOT.0, FLAT_STONE_SLOT.1) {
        let f = fades.socket_flat;
        emit_socket_swirl(
            out,
            V::new(FLAT_STONE_SLOT.0, terrain(FLAT_STONE_SLOT.0, FLAT_STONE_SLOT.1), FLAT_STONE_SLOT.1),
            Color::new(236, 244, 212, (130.0 * f) as u8),
            Color::new(255, 232, 148, (215.0 * f) as u8),
            t,
            0.85,
        );
    }
    if fades.socket_wedge > 0.01 && in_range(SEESAW_PIVOT.0, SEESAW_PIVOT.1) {
        let f = fades.socket_wedge;
        emit_socket_swirl(
            out,
            V::new(SEESAW_PIVOT.0, Z4_WATER_LEVEL + 0.10, SEESAW_PIVOT.1),
            Color::new(252, 230, 168, (135.0 * f) as u8),
            Color::new(255, 214, 110, (225.0 * f) as u8),
            t,
            0.85,
        );
    }
    if fades.socket_resonant > 0.01 && in_range(RESONANCE_PILLAR_POS.0, RESONANCE_PILLAR_POS.1) {
        let f = fades.socket_resonant;
        let (px, pz) = RESONANCE_PILLAR_POS;
        emit_socket_swirl(
            out,
            V::new(px, terrain(px, pz), pz),
            Color::new(178, 244, 240, (142.0 * f) as u8),
            Color::new(222, 252, 248, (225.0 * f) as u8),
            t,
            0.85,
        );
    }

    // -------------------------------------------------------------------------
    // 3. Uncollected Hidden-A River-Etched Pebbles & Key Pickups (smoothly
    //    brightening as Hero approaches & smoothly fading away on pickup!)
    // -------------------------------------------------------------------------
    for (i, &(px, pz)) in PEBBLE_POS.iter().enumerate() {
        let f = fades.pebble[i];
        if f <= 0.01 || !in_range(px, pz) {
            continue;
        }
        let py = terrain(px, pz);
        emit_collectible_aura(out, V::new(px, py, pz), i as f32 * 5.7 + 1.0, t, true, f);
    }
    if fades.pick_flat > 0.01 && in_range(FLAT_STONE_PICK.0, FLAT_STONE_PICK.1) {
        let (px, pz) = FLAT_STONE_PICK;
        emit_collectible_aura(out, V::new(px, terrain(px, pz), pz), 31.4, t, false, fades.pick_flat);
    }
    if fades.pick_wedge > 0.01 && in_range(ROOT_HOLLOW_POS.0, ROOT_HOLLOW_POS.1) {
        let (px, pz) = ROOT_HOLLOW_POS;
        emit_collectible_aura(out, V::new(px, terrain(px, pz), pz), 47.2, t, false, fades.pick_wedge);
    }
    if fades.pick_resonant > 0.01 && in_range(SW_COVE_CENTER.0, SW_COVE_CENTER.1) {
        let (px, pz) = SW_COVE_CENTER;
        emit_collectible_aura(out, V::new(px, terrain(px, pz), pz), 63.8, t, true, fades.pick_resonant);
    }

    // -------------------------------------------------------------------------
    // 4. Player-Originating Wayfinding Breeze (smoothly faded in/out!)
    // -------------------------------------------------------------------------
    let way_f = fades.wayfinding;
    if way_f > 0.01 {
        let (gx, gz) = story.current_objective_pos();
        let dx = gx - hero.x;
        let dz = gz - hero.z;
        let dist = dx.hypot(dz);
        if dist > 0.6 {
            let (nx, nz) = (dx / dist, dz / dist);
            let (px_perp, pz_perp) = (-nz, nx);
            let boost = (0.58 + 0.42 * story.guide_pulse) * way_f;
            let reach = dist.min(5.8 + 1.2 * story.guide_pulse);
            let cool = story.encounters.carried == CarriedProp::ResonantStone || story.encounters.fissure_tried;
            let mist_primary = if cool {
                Color::new(192, 246, 244, (132.0 * boost) as u8)
            } else {
                Color::new(224, 246, 232, (124.0 * boost) as u8)
            };
            let mist_gold = if cool {
                Color::new(220, 250, 252, (108.0 * boost) as u8)
            } else {
                Color::new(254, 236, 168, (112.0 * boost) as u8)
            };
            let flake_col = if cool {
                Color::new(204, 250, 252, (220.0 * boost) as u8)
            } else {
                Color::new(255, 232, 138, (225.0 * boost) as u8)
            };

            // 2 staggered curling breeze ribbons gliding gently along the path toward objective
            for r in 0..2 {
                let fr = r as f32;
                let cycle = (t * 0.30 + fr * 0.50).fract();
                let head_u = smooth(0.0, 0.85, cycle);
                let tail_u = (head_u - 0.56).max(0.0);
                let cycle_fade = smooth(0.0, 0.14, cycle) * (1.0 - smooth(0.76, 1.0, cycle));
                if cycle_fade > 0.03 && head_u > tail_u + 0.06 {
                    let mut pts = Vec::with_capacity(14);
                    for s in 0..=13 {
                        let frac = s as f32 / 13.0;
                        let u = tail_u + (head_u - tail_u) * frac;
                        let along = 0.85 + u * reach;
                        let sway = (u * 5.8 - t * 2.1 + fr * 2.6).sin() * (0.22 + 0.16 * u)
                            + (fr - 0.5) * 0.24;
                        let wx = hero.x + nx * along + px_perp * sway;
                        let wz = hero.z + nz * along + pz_perp * sway;
                        let wy = terrain(wx, wz) + 0.62 + (u * PI).sin() * 0.34 + fr * 0.12;
                        let hw = (0.095 + 0.085 * (frac * PI).sin()) * (0.85 + 0.25 * boost);
                        pts.push((V::new(wx, wy, wz), hw));
                    }
                    let base_c = if r == 0 { mist_primary } else { mist_gold };
                    out.push_ribbon(VfxRibbon {
                        points: pts,
                        color: Color::new(base_c.r, base_c.g, base_c.b, (base_c.a as f32 * cycle_fade) as u8),
                        seed: 105.0 + fr * 6.7,
                        scroll_speed: 0.78,
                        additive: false,
                    });
                }
            }

            // 9 shimmering gold-leaf flakes & sunlit pollen flecks riding the wayfinding breeze
            for k in 0..9 {
                let fk = k as f32;
                let seed = 140.0 + fk * 4.3;
                let u = (t * (0.31 + 0.08 * hash1(seed)) + fk / 9.0).fract();
                let along = 0.80 + smooth(0.0, 1.0, u) * reach;
                let sway = (u * 6.2 - t * 2.0 + seed).sin() * 0.28 + (hash1(seed + 1.7) - 0.5) * 0.26;
                let wx = hero.x + nx * along + px_perp * sway;
                let wz = hero.z + nz * along + pz_perp * sway;
                let wy = terrain(wx, wz) + 0.58 + (u * PI).sin() * 0.38 + (hash1(seed + 3.1) - 0.5) * 0.18;
                let fade = smooth(0.0, 0.15, u) * (1.0 - smooth(0.75, 1.0, u));
                let a = (flake_col.a as f32 * fade) as u8;
                if a > 5 {
                    out.push_billboard(VfxBillboard {
                        pos: V::new(wx, wy, wz),
                        radius: if k % 3 == 0 { 0.072 } else { 0.054 } * (0.85 + 0.22 * boost),
                        color: Color::new(flake_col.r, flake_col.g, flake_col.b, a),
                        kind: if k % 3 == 2 { VFX_KIND_POLLEN } else { VFX_KIND_GOLD_LEAF },
                        seed,
                        rot: t * 2.2 + seed,
                        additive: k % 3 == 2,
                    });
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // 5. Bounce-Cap Mushroom Elastic Spore Burst (replaces flat cylinder ring!):
    //    3 upward-curling pale-gold/ivory wind-mist ribbons + 22 bursting spore
    //    dust flecks & tumbling gold-leaf petals!
    // -------------------------------------------------------------------------
    for (i, &(mx, mz)) in MUSHROOMS.iter().enumerate() {
        let age = story.encounters.shrooms[i].ring_age;
        if age <= 0.0 || !in_range(mx, mz) {
            continue;
        }
        let u = age.clamp(0.0, 1.0);
        let fade = 1.0 - smooth(0.28, 1.0, u);
        let cap_y = story.encounters.shrooms[i].cap_top_y(mx, mz);

        // 3 graceful curling wind-mist ribbons spiraling up off the elastic cap
        for r in 0..3 {
            let fr = r as f32;
            let mut pts = Vec::with_capacity(10);
            let base_ang = fr * (TAU / 3.0) + i as f32 * 1.1 + u * 2.4;
            for s in 0..=9 {
                let f = s as f32 / 9.0;
                let ang = base_ang + f * 1.85;
                let rad = 0.42 + u * 0.78 + f * 0.36;
                let py = cap_y + 0.12 + u * 0.45 + f * (0.48 + u * 0.55);
                let hw = (0.11 + 0.08 * (f * PI).sin()) * (1.0 - u * 0.35);
                pts.push((V::new(mx + ang.cos() * rad, py, mz + ang.sin() * rad), hw));
            }
            out.push_ribbon(VfxRibbon {
                points: pts,
                color: Color::new(252, 238, 178, (168.0 * fade) as u8),
                seed: 210.0 + i as f32 * 9.0 + fr * 3.7,
                scroll_speed: 0.95,
                additive: false,
            });
        }

        // 22 golden spore dust & tumbling petal/gold-leaf motes bursting buoyantly from the cap
        for k in 0..22 {
            let fk = k as f32;
            let seed = 250.0 + i as f32 * 31.0 + fk * 4.7;
            let ang = fk * (TAU / 22.0) + (hash1(seed) - 0.5) * 0.35;
            let spd_h = 0.80 + 1.20 * hash1(seed + 1.1);
            let spd_v = 1.30 + 1.45 * hash1(seed + 2.3);
            // Airy exponential drag trajectory
            let drag_t = 1.0 - (-u * 2.6).exp();
            let rad = 0.28 + spd_h * drag_t * 0.96;
            let rise = spd_v * drag_t * 0.88 - 0.45 * u * u;
            let pos = V::new(
                mx + ang.cos() * rad,
                (cap_y + 0.10 + rise).max(terrain(mx, mz) + 0.08),
                mz + ang.sin() * rad,
            );
            let a = (fade * (205.0 + 50.0 * hash1(seed + 3.5))).clamp(0.0, 255.0) as u8;
            if a > 4 {
                out.push_billboard(VfxBillboard {
                    pos,
                    radius: (0.056 + 0.044 * hash1(seed + 5.1)) * (1.0 - 0.30 * u),
                    color: if k % 3 == 0 {
                        Color::new(255, 240, 162, a)
                    } else {
                        Color::new(255, 206, 94, a)
                    },
                    kind: if k % 3 == 0 { VFX_KIND_GOLD_LEAF } else { VFX_KIND_POLLEN },
                    seed,
                    rot: u * 5.0 + seed,
                    additive: false,
                });
            }
        }
    }

    // -------------------------------------------------------------------------
    // 6. Scheme D: Subtle Ambient Sunlit Meadow Pollen Flecks (drifting softly
    //    above the tall Option 2+7 grass around camera focus)
    // -------------------------------------------------------------------------
    for k in 0..26 {
        let fk = k as f32;
        let seed = 320.0 + fk * 7.13;
        let speed = (0.42 + 0.32 * hash1(seed)) * (1.0 + breeze * 1.45);
        let lx = (hash1(seed + 1.2) * 18.0 - t * speed * 0.80).rem_euclid(18.0) - 9.0;
        let lz = (hash1(seed + 2.7) * 15.0 - t * speed * 0.58).rem_euclid(15.0) - 7.5;
        let wx = focus.x + lx;
        let wz = focus.z + lz;
        let bob = (t * (1.1 + hash1(seed + 3.9)) + seed).sin() * 0.24;
        let wy = terrain(wx, wz) + 0.55 + hash1(seed + 5.3) * 1.55 + bob;
        let edge_fade = (1.0 - smooth(6.2, 8.8, lx.abs())) * (1.0 - smooth(5.2, 7.3, lz.abs()));
        let twinkle = 0.55 + 0.45 * (t * 1.9 + seed * 3.1).sin();
        let a = (edge_fade * twinkle * 112.0) as u8;
        if a > 5 {
            out.push_billboard(VfxBillboard {
                pos: V::new(wx, wy, wz),
                radius: 0.032 + 0.024 * hash1(seed + 6.1),
                color: if k % 4 == 0 {
                    Color::new(255, 246, 188, a)
                } else {
                    Color::new(255, 253, 232, a)
                },
                kind: VFX_KIND_POLLEN,
                seed,
                rot: 0.0,
                additive: true,
            });
        }
    }
}

fn emit_collectible_aura(out: &mut VfxFrame, base: V, seed_base: f32, t: f32, with_mist: bool, fade: f32) {
    // Scheme D: 3 restrained pulsing sunlit crystalline diamond glints dancing above the river stones
    // (Paired alpha crisp star + soft additive radiance so morning-dew glints pop cleanly in daylight!)
    for k in 0..3 {
        let fk = k as f32;
        let seed = seed_base + fk * 3.17;
        let phase = (t * 0.52 + fk * 0.33 + hash1(seed)).fract();
        let pulse = (0.25 + 0.75 * smooth(0.0, 0.24, phase) * (1.0 - smooth(0.58, 1.0, phase))) * fade;
        let ang = fk * 2.1 + (t * 0.35 + seed).sin() * 0.45;
        let rad = 0.16 + 0.22 * hash1(seed + 1.4);
        let px = base.x + ang.cos() * rad;
        let pz = base.z + ang.sin() * rad;
        let py = base.y + 0.32 + 0.32 * hash1(seed + 2.8) + phase * 0.18;
        let pos = V::new(px, py, pz);
        out.push_billboard(VfxBillboard {
            pos,
            radius: 0.155 + 0.085 * pulse,
            color: Color::new(248, 255, 240, (235.0 * pulse) as u8),
            kind: VFX_KIND_GLINT,
            seed,
            rot: 0.25 + fk * 0.35,
            additive: false,
        });
        out.push_billboard(VfxBillboard {
            pos,
            radius: 0.21 + 0.09 * pulse,
            color: Color::new(210, 255, 232, (150.0 * pulse) as u8),
            kind: VFX_KIND_GLINT,
            seed,
            rot: 0.25 + fk * 0.35,
            additive: true,
        });
    }
    // Scheme C: 5 jewel-bright tumbling gold-leaf flecks lifting gently off the collectible
    for k in 0..5 {
        let seed = seed_base + 14.0 + k as f32 * 2.7;
        let u = (t * 0.22 + hash1(seed)).fract();
        let ang = t * 0.48 + k as f32 * (TAU / 5.0) + u * 1.2;
        let rad = 0.28 + 0.22 * u;
        let px = base.x + ang.cos() * rad;
        let pz = base.z + ang.sin() * rad;
        let py = base.y + 0.22 + u * 0.78;
        let a = (smooth(0.0, 0.18, u) * (1.0 - smooth(0.7, 1.0, u)) * 225.0 * fade) as u8;
        if a > 4 {
            out.push_billboard(VfxBillboard {
                pos: V::new(px, py, pz),
                radius: 0.052 + 0.024 * hash1(seed + 1.1),
                color: Color::new(255, 214, 96, a),
                kind: VFX_KIND_GOLD_LEAF,
                seed,
                rot: t * 1.6 + seed,
                additive: false,
            });
        }
    }
    // Scheme C: 2 delicate curling celadon mist wisps hugging the collectible (NO flat ring!)
    if with_mist {
        for r in 0..2 {
            let fr = r as f32;
            let mut pts = Vec::with_capacity(11);
            let start_ang = fr * PI + t * 0.42 + seed_base;
            for s in 0..=10 {
                let u = s as f32 / 10.0;
                let ang = start_ang + u * 2.45;
                let rad = 0.48 + 0.18 * (u * PI).sin();
                let px = base.x + ang.cos() * rad;
                let pz = base.z + ang.sin() * rad;
                let py = base.y + 0.24 + u * 0.52 + (u * TAU - t * 1.4).sin() * 0.04;
                let hw = 0.105 + 0.075 * (u * PI).sin();
                pts.push((V::new(px, py, pz), hw));
            }
            out.push_ribbon(VfxRibbon {
                points: pts,
                color: Color::new(212, 248, 236, (138.0 * fade) as u8),
                seed: seed_base + fr * 4.3,
                scroll_speed: 0.50,
                additive: false,
            });
        }
    }
}

fn emit_socket_swirl(
    out: &mut VfxFrame,
    base: V,
    mist_col: Color,
    flake_col: Color,
    t: f32,
    radius: f32,
) {
    for r in 0..3 {
        let fr = r as f32;
        let mut pts = Vec::with_capacity(13);
        let start_ang = fr * (TAU / 3.0) + t * 0.62;
        for s in 0..=12 {
            let u = s as f32 / 12.0;
            let ang = start_ang + u * 2.55;
            let rad = radius * (0.95 - 0.25 * u) + 0.12 * (u * PI).sin();
            let px = base.x + ang.cos() * rad;
            let pz = base.z + ang.sin() * rad;
            let py = base.y + 0.16 + u * 0.82;
            let hw = 0.10 + 0.08 * (u * PI).sin();
            pts.push((V::new(px, py, pz), hw));
        }
        out.push_ribbon(VfxRibbon {
            points: pts,
            color: mist_col,
            seed: 75.0 + fr * 3.7,
            scroll_speed: 0.64,
            additive: false,
        });
    }
    for k in 0..9 {
        let seed = 95.0 + k as f32 * 3.1;
        let u = (t * 0.30 + hash1(seed)).fract();
        let ang = t * 0.72 + k as f32 * (TAU / 9.0) + u * 1.6;
        let rad = radius * (0.45 + 0.45 * hash1(seed + 1.3));
        let px = base.x + ang.cos() * rad;
        let pz = base.z + ang.sin() * rad;
        let py = base.y + 0.18 + u * 1.15;
        let a = (smooth(0.0, 0.18, u) * (1.0 - smooth(0.72, 1.0, u)) * flake_col.a as f32) as u8;
        out.push_billboard(VfxBillboard {
            pos: V::new(px, py, pz),
            radius: 0.048 + 0.022 * hash1(seed + 2.1),
            color: Color::new(flake_col.r, flake_col.g, flake_col.b, a),
            kind: if k % 4 == 0 { VFX_KIND_GLINT } else { VFX_KIND_GOLD_LEAF },
            seed,
            rot: t * 1.9 + seed,
            additive: true,
        });
    }
}

// =============================================================================
// Dynamic GPU Batch Renderer (zero per-frame allocations, GL 3.3 / GLES 3.0)
// =============================================================================

struct DynamicBatch {
    mesh: rl::Mesh,
    pos: Vec<V>,
    uv: Vec<[f32; 2]>,
    param: Vec<V>,
    col: Vec<Color>,
}

impl DynamicBatch {
    fn new() -> Self {
        let mut pos = vec![V::ZERO; MAX_BATCH_VERTS];
        let mut uv = vec![[0.0_f32; 2]; MAX_BATCH_VERTS];
        let mut param = vec![V::ZERO; MAX_BATCH_VERTS];
        let mut col = vec![Color::WHITE; MAX_BATCH_VERTS];
        let mut mesh = rl::Mesh {
            vertexCount: MAX_BATCH_VERTS as i32,
            triangleCount: (MAX_BATCH_VERTS / 3) as i32,
            vertices: pos.as_mut_ptr().cast(),
            texcoords: uv.as_mut_ptr().cast(),
            normals: param.as_mut_ptr().cast(),
            colors: col.as_mut_ptr().cast(),
            ..Default::default()
        };
        unsafe { rl::UploadMesh(&mut mesh, true) };
        mesh.vertices = std::ptr::null_mut();
        mesh.texcoords = std::ptr::null_mut();
        mesh.normals = std::ptr::null_mut();
        mesh.colors = std::ptr::null_mut();
        mesh.vertexCount = 0;
        mesh.triangleCount = 0;
        pos.clear();
        uv.clear();
        param.clear();
        col.clear();
        Self { mesh, pos, uv, param, col }
    }

    fn clear(&mut self) {
        self.pos.clear();
        self.uv.clear();
        self.param.clear();
        self.col.clear();
    }

    fn push_quad(
        &mut self,
        p00: V,
        p10: V,
        p11: V,
        p01: V,
        uv00: [f32; 2],
        uv10: [f32; 2],
        uv11: [f32; 2],
        uv01: [f32; 2],
        param: V,
        color: Color,
    ) {
        if self.pos.len() + 6 > MAX_BATCH_VERTS {
            return;
        }
        let pts = [p00, p10, p11, p00, p11, p01];
        let uvs = [uv00, uv10, uv11, uv00, uv11, uv01];
        for i in 0..6 {
            self.pos.push(pts[i]);
            self.uv.push(uvs[i]);
            self.param.push(param);
            self.col.push(color);
        }
    }

    fn upload_and_draw(&mut self, mat: &Material) {
        let count = self.pos.len();
        if count < 3 {
            return;
        }
        unsafe {
            rl::UpdateMeshBuffer(
                self.mesh,
                0,
                self.pos.as_ptr().cast(),
                (count * std::mem::size_of::<V>()) as i32,
                0,
            );
            rl::UpdateMeshBuffer(
                self.mesh,
                1,
                self.uv.as_ptr().cast(),
                (count * std::mem::size_of::<[f32; 2]>()) as i32,
                0,
            );
            rl::UpdateMeshBuffer(
                self.mesh,
                2,
                self.param.as_ptr().cast(),
                (count * std::mem::size_of::<V>()) as i32,
                0,
            );
            rl::UpdateMeshBuffer(
                self.mesh,
                3,
                self.col.as_ptr().cast(),
                (count * std::mem::size_of::<Color>()) as i32,
                0,
            );
        }
        self.mesh.vertexCount = count as i32;
        self.mesh.triangleCount = (count / 3) as i32;
        mat.draw_raw(self.mesh);
    }
}

impl Drop for DynamicBatch {
    fn drop(&mut self) {
        unsafe { rl::UnloadMesh(self.mesh) };
    }
}

pub struct VfxRenderer {
    mat: Material,
    alpha_batch: DynamicBatch,
    add_batch: DynamicBatch,
    frame: VfxFrame,
}

impl VfxRenderer {
    pub fn new() -> Self {
        Self {
            mat: Material::new(include_str!("vfx.vert"), include_str!("vfx.frag")),
            alpha_batch: DynamicBatch::new(),
            add_batch: DynamicBatch::new(),
            frame: VfxFrame::default(),
        }
    }

    pub fn draw(
        &mut self,
        hero: &Hero,
        env: &Environment,
        story: &Story,
        cam_pos: V,
        cam_target: V,
    ) {
        emit_ch1_vfx(&mut self.frame, hero, env, story, cam_target);
        self.alpha_batch.clear();
        self.add_batch.clear();

        // Camera orthonormal basis for crisp billboard alignment
        let fwd = (cam_target - cam_pos).normalize();
        let cam_right = fwd.cross(V::new(0.0, 1.0, 0.0)).normalize();
        let cam_up = cam_right.cross(fwd).normalize();

        // 1. Expand camera-facing painterly particle billboards
        for b in &self.frame.billboards {
            if b.color.a < 3 || b.radius <= 0.0005 {
                continue;
            }
            let rx = cam_right * b.radius;
            let ry = cam_up * b.radius;
            let p00 = b.pos - rx - ry;
            let p10 = b.pos + rx - ry;
            let p11 = b.pos + rx + ry;
            let p01 = b.pos - rx + ry;
            let param = V::new(b.kind, b.seed, b.rot);
            let batch = if b.additive { &mut self.add_batch } else { &mut self.alpha_batch };
            batch.push_quad(
                p00,
                p10,
                p11,
                p01,
                [-1.0, -1.0],
                [1.0, -1.0],
                [1.0, 1.0],
                [-1.0, 1.0],
                param,
                b.color,
            );
        }

        // 2. Expand camera-facing smooth curling spirit-mist ribbons
        for r in &self.frame.ribbons {
            if r.color.a < 3 || r.points.len() < 2 {
                continue;
            }
            let n = r.points.len();
            let param = V::new(VFX_KIND_MIST_RIBBON, r.seed, r.scroll_speed);
            let batch = if r.additive { &mut self.add_batch } else { &mut self.alpha_batch };
            for i in 0..(n - 1) {
                let (p0, w0) = r.points[i];
                let (p1, w1) = r.points[i + 1];
                let t0 = if i == 0 {
                    p1 - p0
                } else {
                    p1 - r.points[i - 1].0
                };
                let t1 = if i + 2 < n {
                    r.points[i + 2].0 - p0
                } else {
                    p1 - p0
                };
                let v0 = (cam_pos - p0).normalize();
                let v1 = (cam_pos - p1).normalize();
                let side0 = {
                    let s = t0.cross(v0);
                    if s.length() > 1e-4 { s.normalize() } else { cam_right }
                };
                let side1 = {
                    let s = t1.cross(v1);
                    if s.length() > 1e-4 { s.normalize() } else { cam_right }
                };
                let u0 = i as f32 / (n - 1) as f32;
                let u1 = (i + 1) as f32 / (n - 1) as f32;
                batch.push_quad(
                    p0 - side0 * w0,
                    p0 + side0 * w0,
                    p1 + side1 * w1,
                    p1 - side1 * w1,
                    [u0, 0.0],
                    [u0, 1.0],
                    [u1, 1.0],
                    [u1, 0.0],
                    param,
                    r.color,
                );
            }
        }

        self.mat.set(c"uTimeInfo", [hero.time, env.breeze_intensity(), 0.0, 0.0]);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlDisableBackfaceCulling();
            rl::rlDisableDepthMask();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
        }
        self.alpha_batch.upload_and_draw(&self.mat);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ADDITIVE as i32);
        }
        self.add_batch.upload_and_draw(&self.mat);
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::RING_CENTER;

    #[test]
    fn vfx_emits_bounded_finite_particles_and_ribbons_for_lanterns_pebbles_wayfinding_and_mushrooms() {
        let mut hero = Hero::new();
        hero.time = 3.25;
        let env = Environment::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        // 1. Near lit lantern #0 -> smooth proximity fade ramps up (no single-frame pop!) and emits ribbons + prompt
        let (lx, lz) = LANTERN_POS[0];
        story.lanterns_lit[0] = true;
        story.lantern_glow[0] = 1.0;
        story.near_lit_lantern = Some(0);
        hero.teleport_to(lx + 0.5, lz + 0.5);
        let mut env_mut = Environment::new();
        story.step(1.0 / 60.0, &mut hero, &mut env_mut, false, None, &mut |_| {});
        let fade_1 = story.vfx_fades.lantern_near[0];
        let prompt_1 = story.prompt.alpha;
        assert!(
            fade_1 > 0.0 && fade_1 < 0.35,
            "Lantern proximity VFX must ramp smoothly, not pop straight to 1.0 (got {fade_1})"
        );
        assert!(
            prompt_1 > 0.0 && prompt_1 < 0.35,
            "Button prompt must fade in smoothly, not pop straight to 1.0 (got {prompt_1})"
        );
        assert_eq!(story.prompt.key, crate::story::PromptKey::A);
        for _ in 0..40 {
            story.step(1.0 / 60.0, &mut hero, &mut env_mut, false, None, &mut |_| {});
        }
        assert!(story.vfx_fades.lantern_near[0] > 0.85 && story.prompt.alpha > 0.90);

        let mut frame = VfxFrame::default();
        emit_ch1_vfx(&mut frame, &hero, &env_mut, &story, V::new(lx, terrain(lx, lz), lz));
        assert!(
            frame.billboards.iter().any(|b| b.kind == VFX_KIND_HEARTH_GLOW),
            "Lit lantern must emit soft Gaussian hearth glow"
        );
        assert!(
            frame.billboards.iter().any(|b| b.kind == VFX_KIND_GOLD_LEAF),
            "Lit lantern must emit Scheme C tumbling gold-leaf flakes"
        );
        assert!(
            frame.ribbons.len() >= 4,
            "Near lit lantern + wayfinding must emit curling celadon/gold spirit-mist ribbons (got {})",
            frame.ribbons.len()
        );

        // 1b. Approach interactive Flower Bud -> switches prompt smoothly to Key A, then fades out on departure
        let (bx, bz) = crate::encounters::BRITTLE_POD_POS;
        hero.teleport_to(bx + 1.1, bz + 0.9);
        for _ in 0..35 {
            story.step(1.0 / 60.0, &mut hero, &mut env_mut, false, None, &mut |_| {});
        }
        assert_eq!(story.prompt.key, crate::story::PromptKey::A);
        assert!(story.prompt.alpha > 0.85, "Flower bud proximity must fade in A prompt");
        hero.teleport_to(RING_CENTER.0, RING_CENTER.1);
        story.step(1.0 / 60.0, &mut hero, &mut env_mut, false, None, &mut |_| {});
        assert!(
            story.prompt.alpha > 0.5 && story.prompt.alpha < 0.98,
            "Leaving interactive object must fade prompt smoothly, not vanish in 1 frame (got {})",
            story.prompt.alpha
        );

        // 2. Uncollected pebble -> emits Scheme D sunlit crystalline glints + Scheme C mist
        let (px, pz) = PEBBLE_POS[0];
        emit_ch1_vfx(&mut frame, &hero, &env, &story, V::new(px, terrain(px, pz), pz));
        assert!(
            frame.billboards.iter().any(|b| b.kind == VFX_KIND_GLINT),
            "Uncollected pebble must emit Scheme D sunlit crystalline glints"
        );
        assert!(
            !frame.ribbons.is_empty(),
            "Uncollected pebble must emit delicate curling celadon mist ribbons"
        );

        // 3. Bounce-Cap Mushroom launch -> emits spore burst & curling upward mist ribbons
        let (mx, mz) = MUSHROOMS[0];
        story.encounters.shrooms[0].ring_age = 0.25;
        emit_ch1_vfx(&mut frame, &hero, &env, &story, V::new(mx, terrain(mx, mz), mz));
        let pollen_count = frame.billboards.iter().filter(|b| b.kind == VFX_KIND_POLLEN).count();
        assert!(
            pollen_count >= 15,
            "Launching mushroom must emit buoyant spore dust burst (got {pollen_count})"
        );
        assert!(
            frame.ribbons.len() >= 3,
            "Launching mushroom must emit curling upward wind-mist ribbons"
        );

        // 4. Every emitted coordinate & radius must be finite and safely within GPU batch limits
        let mut total_verts = 0usize;
        for b in &frame.billboards {
            assert!(
                b.pos.x.is_finite() && b.pos.y.is_finite() && b.pos.z.is_finite() && b.radius.is_finite() && b.radius > 0.0
            );
            total_verts += 6;
        }
        for r in &frame.ribbons {
            for &(p, w) in &r.points {
                assert!(p.x.is_finite() && p.y.is_finite() && p.z.is_finite() && w.is_finite() && w > 0.0);
            }
            total_verts += (r.points.len().saturating_sub(1)) * 6;
        }
        assert!(
            total_verts < MAX_BATCH_VERTS,
            "VFX vertex count ({total_verts}) must stay well below GPU batch cap ({MAX_BATCH_VERTS})"
        );

        // 5. At opening Still Ring with idle wait -> still clean & bounded
        hero.teleport_to(RING_CENTER.0, RING_CENTER.1);
        emit_ch1_vfx(&mut frame, &hero, &env, &story, V::new(RING_CENTER.0, terrain(RING_CENTER.0, RING_CENTER.1), RING_CENTER.1));
        assert!(frame.billboards.len() < 1200 && frame.ribbons.len() < 96);
    }
}
