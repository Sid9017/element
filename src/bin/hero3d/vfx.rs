//! Painterly Scheme C + D Particle & Spirit-Mist VFX System for Elements:
//! - Scheme C (东方水墨金箔与青烟气韵): tumbling hammered gold-leaf flakes + soft curling
//!   celadon-white & pale-gold incense/wind spirit-mist ribbons (zero hard edges).
//! - Scheme D (《对马岛》克制自然微光): ultra-soft lantern firebox hearth glow (pairing with
//!   warm lantern grass-tip bounce lighting in `grove.frag`), restrained 4-point sunlit
//!   crystalline glints on collectibles, sunlit pollen flecks, and golden mushroom spore bursts.
//! - Replaces ALL raw geometric VFX (ground rings, translucent spheres, cylinder rings).
use super::{
    boulder::BoulderPhase,
    depot::{Load, WHOLE},
    encounters::{Burst, BurstKind, Streak, CHIME_WINDOW, MUSIC_SPRITE_DEPTH},
    gpu::{flush, grain, Material},
    physics::Environment,
    pool,
    prompts::Act,
    quality,
    scene::{smooth, terrain, SANCTUARY_POOL, WATER_LEVEL},
    sim::Hero,
    story::Story,
    view::{CAM_DIR_X, CAM_DIR_Y, CAM_DIR_Z},
    world_spec::world_spec,
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

pub const VFX_KIND_HEARTH_GLOW: f32 = 0.0;
pub const VFX_KIND_GOLD_LEAF: f32 = 1.0;
pub const VFX_KIND_GLINT: f32 = 2.0;
pub const VFX_KIND_POLLEN: f32 = 3.0;
pub const VFX_KIND_MIST_RIBBON: f32 = 4.0;
pub const VFX_KIND_MOTE: f32 = 5.0;

/// Maximum vertices per dynamic GPU batch (2 batches: alpha-blended + additive).
const MAX_BATCH_QUADS: usize = 2_000;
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
    let ws = world_spec();
    for (idx, l) in ws.lanterns.iter().enumerate() {
        let (lx, lz) = (l.x, l.z);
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
    // 2. Water Spirit Mother Calling Mist Ribbons (3 turquoise wisps fanning out
    //    from the Central Sanctuary Pool toward East, West, and NW wings!)
    // -------------------------------------------------------------------------
    if in_range(SANCTUARY_POOL.0, SANCTUARY_POOL.1) {
        let mother_glow = story.encounters.water_mother_glow;
        for (wi, &(dx, dz)) in [(1.0_f32, 0.15_f32), (-1.0, 0.35), (-0.65, -0.78)].iter().enumerate() {
            let mut pts = Vec::with_capacity(12);
            let len = dx.hypot(dz);
            let (nx, nz) = (dx / len, dz / len);
            let (px_p, pz_p) = (-nz, nx);
            for s in 0..=11 {
                let u = s as f32 / 11.0;
                let reach = 2.0 + u * 11.5;
                let sway = (u * 5.2 - t * 1.4 + wi as f32 * 2.1).sin() * (0.35 + u * 0.6);
                let wx = SANCTUARY_POOL.0 + nx * reach + px_p * sway;
                let wz = SANCTUARY_POOL.1 + nz * reach + pz_p * sway;
                let wy = terrain(wx, wz) + 0.95 + (u * PI).sin() * 0.9;
                let hw = 0.14 + 0.14 * (u * PI).sin();
                pts.push((V::new(wx, wy, wz), hw));
            }
            out.push_ribbon(VfxRibbon {
                points: pts,
                color: Color::new(146, 240, 255, (118.0 * (0.55 + 0.45 * mother_glow)) as u8),
                seed: 60.0 + wi as f32 * 4.3,
                scroll_speed: 0.62,
                additive: false,
            });
        }
    }

    // -------------------------------------------------------------------------
    // 2b. The sanctuary pool: a glow over every seat that is taken, and rings on the water where droplets come down
    // -------------------------------------------------------------------------
    if in_range(SANCTUARY_POOL.0, SANCTUARY_POOL.1) {
        let enc = &story.encounters;
        // Held towards the camera, so that the stone around a light does not cut it off
        let ahead = V::new(CAM_DIR_X, CAM_DIR_Y, CAM_DIR_Z).normalize();
        let glow = |at: V, radius: f32, (r, g, b): (u8, u8, u8), alpha: f32, seed: f32| VfxBillboard {
            pos: at + ahead * (radius * 1.3),
            radius,
            color: Color::new(r, g, b, alpha as u8),
            kind: VFX_KIND_HEARTH_GLOW,
            seed,
            rot: 0.0,
            additive: false,
        };
        for (i, lit) in enc.seats().into_iter().enumerate().filter(|&(_, lit)| lit > 0.0) {
            let breath = 0.88 + 0.12 * (t * 1.6 + i as f32 * 1.3).sin();
            out.push_billboard(glow(pool::socket(i).0, 0.46, (92, 226, 255), 96.0 * lit * breath, 210.0 + i as f32 * 2.3));
        }
        for (i, lit) in enc.golden_seats().into_iter().enumerate().filter(|&(_, lit)| lit > 0.0) {
            let breath = 0.88 + 0.12 * (t * 1.4 + i as f32 * 1.9).sin();
            let at = pool::blossom(i) + V::new(0.0, 0.18, 0.0);
            out.push_billboard(VfxBillboard {
                additive: true,
                ..glow(at, 0.68, (255, 196, 84), 116.0 * lit * breath, 250.0 + i as f32 * 3.1)
            });
            for k in 0..4 {
                let seed = 262.0 + i as f32 * 11.7 + k as f32 * 2.9;
                let u = (t * 0.24 + hash1(seed)).fract();
                let (s, c) = (k as f32 * TAU / 4.0 + t * 0.4 + u).sin_cos();
                out.push_billboard(VfxBillboard {
                    pos: at + V::new(c * (0.20 + 0.16 * u), 0.05 + 0.75 * u, s * (0.20 + 0.16 * u)),
                    radius: 0.045 + 0.02 * hash1(seed + 1.1),
                    color: Color::new(255, 214, 96, (215.0 * lit * smooth(0.0, 0.18, u) * (1.0 - smooth(0.6, 1.0, u))) as u8),
                    kind: VFX_KIND_GOLD_LEAF,
                    seed,
                    rot: t * 1.5 + seed,
                    additive: false,
                });
            }
        }
        let corners = if quality::lite() { 14 } else { 24 };
        for (i, s) in enc.sprites.iter().enumerate().filter(|(_, s)| s.rescued) {
            let v = s.hop_phase.rem_euclid(1.0);
            let [x, z, out_of_water] = s.landed;
            let radius = 0.30 + 0.66 * (1.0 - (1.0 - v) * (1.0 - v));
            out.push_ribbon(VfxRibbon {
                points: (0..=corners)
                    .map(|k| {
                        // Open in front, where it swims
                        let (s, c) = (s.yaw + k as f32 * TAU / corners as f32).sin_cos();
                        (V::new(x + c * radius, WATER_LEVEL + 0.05, z + s * radius), 0.035 + 0.045 * v)
                    })
                    .collect(),
                color: Color::new(214, 250, 255, (150.0 * out_of_water * smooth(0.0, 0.10, v) * (1.0 - v)) as u8),
                seed: 280.0 + i as f32 * 1.7,
                scroll_speed: 0.3,
                additive: false,
            });
        }
    }

    // -------------------------------------------------------------------------
    // 3. Unrescued Water Elemental Sprites: Scheme D sunlit crystalline glints + mist!
    // -------------------------------------------------------------------------
    for (i, sp) in story.encounters.sprites.iter().enumerate() {
        if sp.rescued || !in_range(sp.x, sp.z) {
            continue;
        }
        // Hidden timed-trial droplets (#5★, #13) stay completely hidden until earned; the wisp sparkles only when peeking.
        let vis_factor = match sp.condition {
            crate::world_spec::SpriteCondition::WestTimedRings => story.encounters.west_rings_reveal,
            crate::world_spec::SpriteCondition::EastIceSlalom => story.encounters.east_slalom_reveal,
            crate::world_spec::SpriteCondition::NwChaseSpirit if !story.encounters.nw_wisp.is_caught() => story.encounters.nw_wisp.up,
            _ => 1.0,
        };
        let fade = 0.92 * vis_factor;
        if fade > 0.03 {
            // The last music sprite waits under its cover stone: the glints play on the stone.
            let cover = if i == 8 { MUSIC_SPRITE_DEPTH * (1.0 - story.encounters.nw_music_sink) } else { 0.0 };
            emit_collectible_aura(out, V::new(sp.x, sp.y + cover, sp.z), i as f32 * 5.7 + 1.0, t, true, fade);
        }
    }

    // Whatever answers to A and has not been used yet twinkles until Hero stands before it
    for (i, u) in story.usables().iter().enumerate() {
        if u.near || u.act == Act::OpenMap || !in_range(u.pos[0], u.pos[2]) {
            continue;
        }
        for k in 0..2 {
            let seed = 930.0 + i as f32 * 17.3 + k as f32 * 6.1;
            let turn = t * 0.42 + k as f32 * 0.5 + hash1(seed);
            // Each time somewhere else on it
            let spot = seed + turn.floor() * 2.7;
            let flash = (turn.fract() * PI).sin().powi(3);
            if flash < 0.02 {
                continue;
            }
            let pos = V::new(
                u.pos[0] + (hash1(spot) - 0.5) * 0.9,
                u.pos[1] - 0.35 - 0.55 * hash1(spot + 1.3),
                u.pos[2] + (hash1(spot + 2.9) - 0.5) * 0.5,
            );
            for (radius, color, additive) in [
                (0.40, Color::new(255, 255, 246, (250.0 * flash) as u8), false),
                (0.62, Color::new(226, 255, 170, (120.0 * flash) as u8), true),
            ] {
                let radius = radius * (0.55 + 0.45 * flash);
                out.push_billboard(VfxBillboard { pos, radius, color, kind: VFX_KIND_GLINT, seed, rot: 0.0, additive });
            }
        }
    }

    // -------------------------------------------------------------------------
    // 3b. Boulder dust, bramble splinters, splashes, and the tagged wisp's water streak
    // -------------------------------------------------------------------------
    let stone = &story.encounters.west_boulder;
    if stone.phase == BoulderPhase::Rolling && in_range(stone.x, stone.z) {
        let (hx, hz) = stone.heading;
        let stir = (stone.speed / 9.0).min(1.0);
        for k in 0..14 {
            let seed = 610.0 + k as f32 * 3.9;
            let u = (t * 1.5 + hash1(seed)).fract();
            let side = (hash1(seed + 1.7) - 0.5) * 2.0;
            let back = 0.7 + u * (1.4 + stone.speed * 0.32);
            let (px, pz) = (stone.x - hx * back - hz * side * (0.7 + u * 0.6), stone.z - hz * back + hx * side * (0.7 + u * 0.6));
            out.push_billboard(VfxBillboard {
                pos: V::new(px, terrain(px, pz) + 0.14 + u * (0.5 + 0.5 * hash1(seed + 4.1)), pz),
                radius: 0.13 + 0.26 * u,
                color: Color::new(214, 190, 148, (150.0 * stir * (1.0 - u) * smooth(0.0, 0.12, u)) as u8),
                kind: VFX_KIND_POLLEN,
                seed,
                rot: 0.0,
                additive: false,
            });
        }
    }
    for (bi, burst) in story.encounters.bursts.iter().enumerate() {
        let [bx, by, bz] = burst.pos;
        if in_range(bx, bz) {
            emit_burst(out, burst.kind, V::new(bx, by, bz), (burst.age / Burst::SECS).min(1.0), 700.0 + bi as f32 * 53.0);
        }
    }
    // A chime that still waits for the other one keeps humming.
    let enc = &story.encounters;
    let hum = if enc.nw_cage_broken { 0.0 } else { enc.nw_chime_window / CHIME_WINDOW };
    for (ci, &(cx, cz)) in world_spec().nw_chime_pos.iter().enumerate() {
        if !enc.nw_chimes_rung[ci] || hum <= 0.0 || !in_range(cx, cz) {
            continue;
        }
        for k in 0..10 {
            let seed = 860.0 + ci as f32 * 31.0 + k as f32 * 3.3;
            let u = (t * 0.7 + hash1(seed)).fract();
            let (s, c) = (k as f32 * TAU / 10.0 + t * 1.1).sin_cos();
            out.push_billboard(VfxBillboard {
                pos: V::new(cx + c * (0.75 + 0.25 * u), terrain(cx, cz) + 0.3 + 1.7 * u, cz + s * (0.75 + 0.25 * u)),
                radius: 0.09,
                color: Color::new(255, 220, 128, (220.0 * hum * smooth(0.0, 0.2, u) * (1.0 - u)) as u8),
                kind: VFX_KIND_POLLEN,
                seed,
                rot: 0.0,
                additive: true,
            });
        }
    }
    if let Some(streak) = &story.encounters.streak {
        let u = streak.age / Streak::SECS;
        let ([ax, ay, az], [cx, cy, cz]) = (streak.from, streak.to);
        let head = smooth(0.0, 0.72, u);
        let tail = smooth(0.18, 1.0, u);
        let points = (0..=14)
            .map(|k| {
                let f = k as f32 / 14.0;
                let s = tail + (head - tail) * f;
                let sway = (s * 9.0 + f * 2.0).sin() * 0.35 * (s * PI).sin();
                let p = V::new(
                    ax + (cx - ax) * s + sway,
                    ay + (cy - ay) * s + 0.45 + 2.6 * (s * PI).sin(),
                    az + (cz - az) * s - sway * 0.6,
                );
                (p, 0.05 + 0.17 * f)
            })
            .collect();
        out.push_ribbon(VfxRibbon {
            points,
            color: Color::new(128, 236, 255, (215.0 * (1.0 - smooth(0.78, 1.0, u))) as u8),
            seed: 97.0,
            scroll_speed: 1.3,
            additive: false,
        });
    }

    // -------------------------------------------------------------------------
    // 4. Bounce-Cap & Frost Mushroom Elastic Spore Bursts
    // -------------------------------------------------------------------------
    for (i, sh) in story.encounters.shrooms.iter().enumerate() {
        let age = sh.ring_age;
        if age <= 0.0 || age > 1.05 || !in_range(sh.x, sh.z) {
            continue;
        }
        let u = age.clamp(0.0, 1.0);
        let fade = 1.0 - smooth(0.28, 1.0, u);
        let cap_y = sh.cap_top_y();
        let (mx, mz) = (sh.x, sh.z);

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
                color: if sh.frost {
                    Color::new(205, 242, 255, (168.0 * fade) as u8)
                } else {
                    Color::new(252, 238, 178, (168.0 * fade) as u8)
                },
                seed: 210.0 + i as f32 * 9.0 + fr * 3.7,
                scroll_speed: 0.95,
                additive: false,
            });
        }

        for k in 0..22 {
            let fk = k as f32;
            let seed = 250.0 + i as f32 * 31.0 + fk * 4.7;
            let ang = fk * (TAU / 22.0) + (hash1(seed) - 0.5) * 0.35;
            let spd_h = 0.80 + 1.20 * hash1(seed + 1.1);
            let spd_v = 1.30 + 1.45 * hash1(seed + 2.3);
            let drag_t = 1.0 - (-u * 2.6).exp();
            let rad = 0.28 + spd_h * drag_t * 0.96;
            let rise = spd_v * drag_t * 0.88 - 0.45 * u * u;
            let pos = V::new(mx + ang.cos() * rad, (cap_y + 0.10 + rise).max(sh.base_y + 0.08), mz + ang.sin() * rad);
            let a = (fade * (205.0 + 50.0 * hash1(seed + 3.5))).clamp(0.0, 255.0) as u8;
            if a > 4 {
                out.push_billboard(VfxBillboard {
                    pos,
                    radius: (0.056 + 0.044 * hash1(seed + 5.1)) * (1.0 - 0.30 * u),
                    color: if sh.frost {
                        Color::new(210, 245, 255, a)
                    } else if k % 3 == 0 {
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

    // -------------------------------------------------------------------------
    // 7. Collectible Roadside Spirit Light Motes ("游萤灵露") + R1 Sprint Wisps
    // -------------------------------------------------------------------------
    let mote_cull = VFX_CULL_DIST + 6.0;
    for m in &story.motes.motes {
        let (is_mag, mag_start) = match m.state {
            crate::motes::MoteState::Collected => continue,
            crate::motes::MoteState::Idle => (false, m.pos),
            crate::motes::MoteState::Magnet { start, .. } => (true, start),
        };
        let d = (m.pos[0] - focus.x).hypot(m.pos[2] - focus.z);
        if d > mote_cull {
            continue;
        }
        let fade = 1.0 - smooth(mote_cull - 5.0, mote_cull, d);
        let (alpha_col, add_col) = match m.tint {
            crate::motes::MoteTint::AquaGold => (
                Color::new(72, 232, 198, (242.0 * fade) as u8),
                Color::new(255, 224, 118, (185.0 * fade) as u8),
            ),
            crate::motes::MoteTint::AmberGold => (
                Color::new(255, 192, 74, (242.0 * fade) as u8),
                Color::new(255, 236, 152, (185.0 * fade) as u8),
            ),
            crate::motes::MoteTint::IceStar => (
                Color::new(88, 206, 255, (242.0 * fade) as u8),
                Color::new(196, 240, 255, (190.0 * fade) as u8),
            ),
        };
        let pulse = 1.0 + 0.14 * (t * 2.9 + m.seed).sin();
        let rad = (if is_mag { 0.34 } else { 0.28 }) * pulse;
        let p = V::new(m.pos[0], m.pos[1], m.pos[2]);
        out.push_billboard(VfxBillboard {
            pos: p,
            radius: rad,
            color: alpha_col,
            kind: VFX_KIND_MOTE,
            seed: m.seed,
            rot: t * 0.55 + m.seed,
            additive: false,
        });
        out.push_billboard(VfxBillboard {
            pos: p,
            radius: rad * 1.42,
            color: add_col,
            kind: VFX_KIND_MOTE,
            seed: m.seed,
            rot: -t * 0.42 + m.seed,
            additive: true,
        });
        if is_mag {
            let s0 = V::new(mag_start[0], mag_start[1], mag_start[2]);
            let mid = (s0 + p) * 0.5 + V::new(0.0, 0.22, 0.0);
            out.push_ribbon(VfxRibbon {
                points: vec![(s0, 0.03), (mid, 0.085), (p, 0.045)],
                color: Color::new(255, 242, 186, (195.0 * fade) as u8),
                seed: m.seed,
                scroll_speed: 1.4,
                additive: true,
            });
        }
    }

    // Subtle luminous ink-gold breeze flecks trailing behind Hero while sprinting with R1
    if hero.sprinting {
        let speed = hero.vx.hypot(hero.vz).max(0.1);
        let bx = -hero.vx / speed;
        let bz = -hero.vz / speed;
        let h_base = V::new(hero.x, hero.floor() + hero.height + 0.30, hero.z);
        for k in 0..5 {
            let fk = k as f32;
            let u = (t * 2.8 + fk * 0.21).fract();
            let side = ((fk * 2.7 + t * 5.0).sin()) * 0.28;
            let px = h_base.x + bx * (0.28 + u * 1.35) - bz * side;
            let pz = h_base.z + bz * (0.28 + u * 1.35) + bx * side;
            let py = h_base.y + u * 0.32 + (u * PI).sin() * 0.14;
            let a = (smooth(0.0, 0.15, u) * (1.0 - smooth(0.55, 1.0, u)) * 205.0) as u8;
            out.push_billboard(VfxBillboard {
                pos: V::new(px, py, pz),
                radius: 0.065 + 0.03 * (1.0 - u),
                color: Color::new(178, 248, 224, a),
                kind: VFX_KIND_MOTE,
                seed: fk * 4.1,
                rot: t * 2.2 + fk,
                additive: true,
            });
        }
    }
}

/// One-shot spray around `at`; `u` runs from `0` to `1` over its life.
fn emit_burst(out: &mut VfxFrame, kind: BurstKind, at: V, u: f32, seed_base: f32) {
    if kind == BurstKind::Chime {
        for ring in 0..3 {
            let v = u * 1.35 - ring as f32 * 0.16;
            if !(0.0..1.0).contains(&v) {
                continue;
            }
            let r = 0.6 + 4.2 * (1.0 - (1.0 - v) * (1.0 - v));
            out.push_ribbon(VfxRibbon {
                points: (0..=28)
                    .map(|k| {
                        let (s, c) = (k as f32 * TAU / 28.0).sin_cos();
                        (V::new(at.x + c * r, at.y + 0.05 * (k as f32 * 1.9 + v * 9.0).sin(), at.z + s * r), 0.05 + 0.05 * (1.0 - v))
                    })
                    .collect(),
                color: Color::new(255, 218, 120, (210.0 * (1.0 - v) * smooth(0.0, 0.08, v)) as u8),
                seed: seed_base + ring as f32,
                scroll_speed: 0.6,
                additive: true,
            });
        }
        return;
    }
    let (count, reach, rise, fall, size) = match kind {
        BurstKind::Splinters => (34, 3.4, 3.2, 3.6, 0.10),
        BurstKind::Rubble => (30, 2.8, 2.4, 3.6, 0.13),
        BurstKind::Droplets => (22, 1.5, 2.0, 2.6, 0.075),
        BurstKind::Dust | BurstKind::Chime => (18, 2.2, 0.8, 0.2, 0.22),
    };
    let spread = 1.0 - (-u * 3.0).exp();
    let fade = 1.0 - smooth(0.45, 1.0, u);
    for k in 0..count {
        let seed = seed_base + k as f32 * 4.7;
        let ang = k as f32 * (TAU / count as f32) + (hash1(seed) - 0.5) * 0.6;
        let far = reach * (0.35 + 0.65 * hash1(seed + 1.1)) * spread;
        let (px, pz) = (at.x + ang.cos() * far, at.z + ang.sin() * far);
        let up = rise * (0.4 + 0.6 * hash1(seed + 2.3)) * spread - fall * u * u;
        let (color, flake) = match kind {
            BurstKind::Splinters if k % 3 == 0 => (Color::new(126, 164, 70, (235.0 * fade) as u8), VFX_KIND_GOLD_LEAF),
            BurstKind::Splinters => (Color::new(118, 80, 46, (240.0 * fade) as u8), VFX_KIND_GOLD_LEAF),
            BurstKind::Rubble => (Color::new(168, 162, 138, (235.0 * fade) as u8), VFX_KIND_GOLD_LEAF),
            BurstKind::Droplets => (Color::new(150, 238, 255, (235.0 * fade) as u8), VFX_KIND_POLLEN),
            BurstKind::Dust | BurstKind::Chime => (Color::new(214, 190, 148, (170.0 * fade) as u8), VFX_KIND_POLLEN),
        };
        out.push_billboard(VfxBillboard {
            pos: V::new(px, (at.y + up).max(terrain(px, pz) + 0.06), pz),
            radius: size * (0.7 + 0.6 * hash1(seed + 5.1)) * if kind == BurstKind::Dust { 1.0 + u } else { 1.0 - 0.3 * u },
            color,
            kind: flake,
            seed,
            rot: u * 7.0 + seed,
            additive: false,
        });
    }
}

fn emit_collectible_aura(out: &mut VfxFrame, base: V, seed_base: f32, t: f32, with_mist: bool, fade: f32) {
    // Scheme D: 3 restrained pulsing sunlit crystalline diamond glints, as the camera sees it on either side of the sprite and
    // over its head: none of them covers its face
    // (Paired alpha crisp star + soft additive radiance so morning-dew glints pop cleanly in daylight!)
    let right = V::new(CAM_DIR_Z, 0.0, -CAM_DIR_X).normalize();
    for k in 0..3 {
        let fk = k as f32;
        let seed = seed_base + fk * 3.17;
        let phase = (t * 0.52 + fk * 0.33 + hash1(seed)).fract();
        let pulse = (0.25 + 0.75 * smooth(0.0, 0.24, phase) * (1.0 - smooth(0.58, 1.0, phase))) * fade;
        let (aside, over) = [(0.50, 0.32), (-0.50, 0.32), (0.0, 0.95)][k];
        let aside = aside + 0.07 * (t * 0.35 + seed).sin();
        let over = over + 0.28 * hash1(seed + 2.8) * (1.0 - k as f32 * 0.5) + phase * 0.18;
        let pos = base + right * aside + V::new(0.0, over, 0.0);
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

// =============================================================================
// Dynamic GPU Batch Renderer (zero per-frame allocations, GL 3.3 / GLES 3.0)
// =============================================================================

/// One corner of a quad, laid out like `depot::WHOLE`: where it is, where in the quad, what `vfx.vert` wants to know
/// about the whole of it, and its colour.
#[repr(C)]
#[derive(Clone, Copy)]
struct Corner([f32; 3], [f32; 2], [f32; 3], [u8; 4]);

/// Quads that are laid out anew for every picture.
struct DynamicBatch {
    points: Vec<Corner>,
    /// Two triangles for each quad, always the same
    corners: Vec<u16>,
}

impl DynamicBatch {
    fn new() -> Self {
        const CORNERS: u16 = 4 * MAX_BATCH_QUADS as u16;
        let corners = (0..CORNERS).step_by(4).flat_map(|k| [k, k + 1, k + 2, k, k + 2, k + 3]).collect();
        Self { points: Vec::with_capacity(CORNERS as usize), corners }
    }

    fn clear(&mut self) {
        self.points.clear();
    }

    /// Its corners one after the other: where they are, where in the quad, their colours. `param` holds for all of it.
    fn push_quad(&mut self, at: [V; 4], uv: [[f32; 2]; 4], param: V, color: [Color; 4]) {
        if self.points.len() + 4 > 4 * MAX_BATCH_QUADS {
            return;
        }
        self.points.extend((0..4).map(|k| {
            let (p, c) = (at[k], color[k]);
            Corner([p.x, p.y, p.z], uv[k], [param.x, param.y, param.z], [c.r, c.g, c.b, c.a])
        }));
    }

    fn draw(&self, mat: &Material) {
        if self.points.is_empty() {
            return;
        }
        let quads = self.points.len() / 4;
        mat.draw_loose(&Load::new(&WHOLE, self.points.iter().copied(), &self.corners[..6 * quads]).upload());
    }
}

/// For each point of a ribbon the way from there to its edge in the picture that `eye` sees, and how much of it shows, `0..1`.
/// A bend must not be tighter than the ribbon is wide, or its inner edge folds over into a hard shard: there it narrows and
/// thins out, and widens again little by little. So it does where it runs straight at the eye, which looks like the tightest
/// of bends.
fn lay_flat(points: &[(V, f32)], eye: V, sides: &mut Vec<(V, f32)>) {
    let last = points.len() - 1;
    let seen = |p: V, way: V| {
        let out = (eye - p).normalize();
        way - out * way.dot(out)
    };
    let step = |k: usize| seen(points[k].0, points[k + 1].0 - points[k].0);
    sides.clear();
    let mut before = V::zero();
    for (i, &(p, half)) in points.iter().enumerate() {
        let side = seen(p, points[(i + 1).min(last)].0 - points[i.saturating_sub(1)].0).cross((eye - p).normalize());
        let side = side * (1.0 / side.length().max(1e-6));
        before = if side.dot(before) < 0.0 { side * -1.0 } else { side };
        // How much of its width there is room for
        let share = if last < 2 {
            1.0
        } else {
            // Its ends turn as fast as what lies beside them.
            let bend = i.clamp(1, last - 1);
            let (come, go) = (step(bend - 1), step(bend));
            let turn = (come.dot(go) / (come.length() * go.length()).max(1e-9)).clamp(-1.0, 1.0).acos();
            0.30 * (come.length() + go.length()) / (turn * half).max(1e-4)
        };
        sides.push((before * half, share.min(1.0)));
    }
    for (i, from) in (1..=last).map(|i| (i, i - 1)).chain((0..last).rev().map(|i| (i, i + 1))) {
        sides[i].1 = sides[i].1.min(sides[from].1 + 0.5 * step(i.min(from)).length() / points[i].1.max(1e-4));
    }
    for side in sides {
        *side = (side.0 * side.1, smooth(0.10, 0.60, side.1));
    }
}

pub struct VfxRenderer {
    mat: Material,
    alpha_batch: DynamicBatch,
    add_batch: DynamicBatch,
    frame: VfxFrame,
    /// Of the ribbon in hand, see `lay_flat`
    sides: Vec<(V, f32)>,
}

impl VfxRenderer {
    pub fn new() -> Self {
        Self {
            mat: Material::new(include_str!("vfx.vert"), include_str!("vfx.frag")),
            alpha_batch: DynamicBatch::new(),
            add_batch: DynamicBatch::new(),
            frame: VfxFrame::default(),
            sides: Vec::new(),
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
            let param = V::new(b.kind, b.seed, b.rot);
            let batch = if b.additive { &mut self.add_batch } else { &mut self.alpha_batch };
            let corners = [b.pos - rx - ry, b.pos + rx - ry, b.pos + rx + ry, b.pos - rx + ry];
            batch.push_quad(corners, [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]], param, [b.color; 4]);
        }

        // 2. Expand camera-facing smooth curling spirit-mist ribbons
        for r in &self.frame.ribbons {
            if r.color.a < 3 || r.points.len() < 2 {
                continue;
            }
            let n = r.points.len();
            let param = V::new(VFX_KIND_MIST_RIBBON, r.seed, r.scroll_speed);
            let batch = if r.additive { &mut self.add_batch } else { &mut self.alpha_batch };
            lay_flat(&r.points, cam_pos, &mut self.sides);
            for i in 1..n {
                let [from, to] = [i - 1, i].map(|k| {
                    let ((p, _), (side, shows)) = (r.points[k], self.sides[k]);
                    (p - side, p + side, k as f32 / (n - 1) as f32, Color { a: (r.color.a as f32 * shows) as u8, ..r.color })
                });
                batch.push_quad([from.0, from.1, to.1, to.0], [[from.2, 0.0], [from.2, 1.0], [to.2, 1.0], [to.2, 0.0]], param, [from.3, from.3, to.3, to.3]);
            }
        }

        self.mat.set(c"uTimeInfo", [hero.time, env.breeze_intensity(), 0.0, 0.0]);
        if quality::lite() {
            self.mat.bind_texture_slot(c"uNoise", 1, grain());
        }
        unsafe {
            flush();
            rl::rlDisableBackfaceCulling();
            rl::rlDisableDepthMask();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
        }
        self.alpha_batch.draw(&self.mat);
        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ADDITIVE as i32);
        }
        self.add_batch.draw(&self.mat);
        unsafe {
            flush();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vfx_emits_bounded_finite_particles_and_ribbons_for_lanterns_sprites_and_mushrooms() {
        let ws = world_spec();
        let mut hero = Hero::new();
        hero.time = 3.25;
        let env = Environment::new();
        let mut story = Story::new();
        story.skip_opening(&hero);

        // 1. Near unlit Hub Lantern #0 -> smooth proximity fade ramps up & shows A prompt
        let l0 = ws.lanterns[0];
        hero.teleport_to(l0.x + 0.6, l0.z + 0.5);
        let mut env_mut = Environment::new();
        story.step(1.0 / 60.0, &mut hero, &mut env_mut, false, None, &mut |_| {});
        assert!(story.vfx_fades.lantern_near[0] > 0.0 && story.vfx_fades.lantern_near[0] < 0.35);
        assert!(story.prompt.alpha > 0.0 && story.prompt.alpha < 0.35);
        assert_eq!(story.prompt.key, crate::story::PromptKey::A);
        story.lanterns_lit[0] = true;
        story.lantern_glow[0] = 1.0;
        for _ in 0..40 {
            story.step(1.0 / 60.0, &mut hero, &mut env_mut, false, None, &mut |_| {});
        }
        let mut frame = VfxFrame::default();
        emit_ch1_vfx(&mut frame, &hero, &env_mut, &story, V::new(l0.x, l0.y, l0.z));
        assert!(frame.billboards.iter().any(|b| b.kind == VFX_KIND_HEARTH_GLOW));
        assert!(frame.billboards.iter().any(|b| b.kind == VFX_KIND_GOLD_LEAF));
        assert!(frame.ribbons.len() >= 4);

        // 2. Unrescued Water Sprite -> emits Scheme D sunlit crystalline glints
        let sp0 = story.encounters.sprites[0];
        emit_ch1_vfx(&mut frame, &hero, &env, &story, V::new(sp0.x, sp0.y, sp0.z));
        assert!(frame.billboards.iter().any(|b| b.kind == VFX_KIND_GLINT));

        // 3. Bounce-Cap Mushroom launch -> emits spore burst & curling upward mist ribbons
        let sh0 = story.encounters.shrooms[0];
        story.encounters.shrooms[0].ring_age = 0.25;
        emit_ch1_vfx(&mut frame, &hero, &env, &story, V::new(sh0.x, sh0.base_y, sh0.z));
        assert!(frame.billboards.iter().filter(|b| b.kind == VFX_KIND_POLLEN).count() >= 15);
        assert!(frame.ribbons.len() >= 3);
        assert!(frame.billboards.len() < 1200 && frame.ribbons.len() < 96);
    }

    /// Seen from where the camera is, no piece of a sprite's mist is folded over where it shows: its two triangles face the
    /// same way.
    #[test]
    fn no_mist_folds_into_a_shard() {
        let away = V::new(CAM_DIR_X, CAM_DIR_Y, CAM_DIR_Z).normalize();
        let right = V::new(CAM_DIR_Z, 0.0, -CAM_DIR_X).normalize();
        let up = away.cross(right);
        let (mut frame, mut sides, mut broad) = (VfxFrame::default(), Vec::new(), 0);
        for k in 0..600 {
            let t = k as f32 * 0.37;
            frame.clear();
            emit_collectible_aura(&mut frame, V::zero(), (k % 9) as f32 * 5.7 + 1.0, t, true, 1.0);
            for ribbon in &frame.ribbons {
                lay_flat(&ribbon.points, away * 18.0, &mut sides);
                let edges = |i: usize| [-1.0, 1.0].map(|s| ribbon.points[i].0 + sides[i].0 * s).map(|p| (p.dot(right), p.dot(up)));
                let area = |(ax, ay): (f32, f32), (bx, by): (f32, f32), (cx, cy): (f32, f32)| ((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)) * 0.5;
                for i in 1..sides.len() {
                    let ([a, b], [d, c]) = (edges(i - 1), edges(i));
                    let (one, other) = (area(a, b, c), area(a, c, d));
                    let shows = sides[i - 1].1.max(sides[i].1);
                    assert!(one * other > 0.0 || one.abs().min(other.abs()) * shows < 2e-4, "at {t:.2} s it is folded {i} points up: {one:.4} and {other:.4} m², {shows:.2} of it show");
                    broad += (sides[i].1 > 0.9) as u32;
                }
            }
        }
        assert!(broad > 6_000, "hardly any mist is left: {broad} pieces of 12,000");
    }
}
