//! Sculpted landmark props for the `560m × 520m` Valley of the Water Spirit:
//! - Central Sanctuary Pool flagstones & standing rim monoliths;
//! - North Water-Curtain Archway framing the Chapter 2 exit;
//! - West Creek stepping stones, Ancient Root Citadel arches;
//! - Stylized Alpine Snow Pines along the 36-layer East Mountain (+26m -> +116m):
//!   - Bare evergreen pines (+20m -> +74m)
//!   - Snow-dusted Alpine Snow Pines (+74m -> +94m, placeholder until Tripo #35)
//!   - Fully snow-blanketed Summit Pines (+94m -> +116m, placeholder until Tripo #38)
//! - NW Silvergrass Ruin Arch & chime monoliths.
use super::*;
use crate::world_spec::{world_spec, BIOME_FOOTHILL_MAX_Y, BIOME_ICE_START_Y, BIOME_SNOW_START_Y};

pub const MAT_STONE: f32 = -0.20;
pub const MAT_BARK: f32 = -0.30;
pub const MAT_LEAF: f32 = -0.40;
/// Plain matte paint: petals, toadstools, cut wood.
pub const MAT_PAINT: f32 = -0.50;
const PINE_CROWN: crate::wpe::Crown = crate::wpe::Crown { height: 2.4, radius: 0.8 };

pub fn lit_tri(m: &mut Triangles, p: [V; 3], n: [V; 3], col: Color, ao: [f32; 3], mat: f32) {
    for i in 0..3 {
        m.lit(p[i], n[i], col, [ao[i], mat]);
    }
}

pub fn lit_quad(m: &mut Triangles, p: [V; 4], n: [V; 4], col: Color, ao: [f32; 4], mat: f32) {
    lit_tri(m, [p[0], p[1], p[2]], [n[0], n[1], n[2]], col, [ao[0], ao[1], ao[2]], mat);
    lit_tri(m, [p[0], p[2], p[3]], [n[0], n[2], n[3]], col, [ao[0], ao[2], ao[3]], mat);
}

/// A flat stone worn round by feet: its rim slopes down into the ground.
fn emit_flagstone(m: &mut Triangles, stone: &crate::scene::Stone) {
    const UP: V = V { x: 0.0, y: 1.0, z: 0.0 };
    let col = tint(rgb(0xd0c6aa), 0.90 + 0.14 * stone.shade);
    let n = stone.ring.len();
    let at = |k: usize, wide: f32, y: f32| {
        let [u, _, v] = stone.ring[k % n];
        let (x, z) = stone.pose.world(u * wide, v * wide);
        V::new(x, y, z)
    };
    let centre = V::new(stone.pose.x, stone.top, stone.pose.z);
    let out = |k: usize, up: f32| {
        let away = at(k, 1.0, 0.0) - at(k, 0.0, 0.0);
        (away.normalize() + UP * up).normalize()
    };
    // Share of the width, height, how far the surface faces up there, light
    let levels = [(0.80, stone.top - 0.006, 5.0, 1.0), (0.95, stone.top - 0.032, 0.9, 0.88), (1.0, stone.top - 0.075, 0.25, 0.60), (1.0, stone.top - stone.height, 0.0, 0.30)];
    for k in 0..n {
        let ring = |(wide, y, up, light): (f32, f32, f32, f32)| [k, k + 1].map(|k| (at(k, wide, y), out(k, up), light));
        let [a, b] = ring(levels[0]);
        lit_tri(m, [centre, a.0, b.0], [UP, a.1, b.1], col, [1.0, a.2, b.2], MAT_STONE);
        for pair in levels.windows(2) {
            let ([a, b], [d, c]) = (ring(pair[0]), ring(pair[1]));
            lit_quad(m, [a.0, b.0, c.0, d.0], [a.1, b.1, c.1, d.1], col, [a.2, b.2, c.2, d.2], MAT_STONE);
        }
    }
}

/// Altitude-driven snow coverage tier for East Mountain alpine pines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PineSnowCover {
    /// Lower mist forest & alpine ridge (< +74m): deep evergreen boughs.
    Bare,
    /// Snowline transition (+74m .. +94m): snow-dusted pine (placeholder for Tripo #35 `35_alpine_snow_pine.glb`).
    Dusted,
    /// High-altitude ice/summit band (>= +94m): completely snow-blanketed pine (placeholder for Tripo #38 `38_full_snow_summit_pine.glb`).
    FullBlanket,
}

/// Choose pine snow coverage band by ground altitude (`y` in metres).
#[inline]
pub fn pine_snow_cover_for_altitude(y: f32) -> PineSnowCover {
    if y >= BIOME_ICE_START_Y {
        PineSnowCover::FullBlanket
    } else if y >= BIOME_SNOW_START_Y - 8.0 {
        PineSnowCover::Dusted
    } else {
        PineSnowCover::Bare
    }
}

/// Sculpted stylized Alpine Pine placeholder:
/// - `Bare`: evergreen conifer
/// - `Dusted`: Tripo #35 (`35_alpine_snow_pine.glb`)
/// - `FullBlanket`: Tripo #38 (`38_full_snow_summit_pine.glb`) — completely snow-enveloped high-altitude summit pine
fn emit_alpine_pine(m: &mut Triangles, x: f32, y: f32, z: f32, scale: f32, cover: PineSnowCover) {
    let first = m.len();
    let trunk_r = 0.23 * scale;
    let trunk_h = 1.65 * scale;
    let segs = 8usize;
    let bark = rgb(0x5b402c);
    for s in 0..segs {
        let a0 = s as f32 * TAU / segs as f32;
        let a1 = (s + 1) as f32 * TAU / segs as f32;
        let p0 = V::new(x + a0.cos() * trunk_r, y - 0.30, z + a0.sin() * trunk_r);
        let p1 = V::new(x + a1.cos() * trunk_r, y - 0.30, z + a1.sin() * trunk_r);
        let t0 = V::new(x + a0.cos() * trunk_r * 0.55, y + trunk_h, z + a0.sin() * trunk_r * 0.55);
        let t1 = V::new(x + a1.cos() * trunk_r * 0.55, y + trunk_h, z + a1.sin() * trunk_r * 0.55);
        let n0 = V::new(a0.cos(), 0.12, a0.sin()).normalize();
        let n1 = V::new(a1.cos(), 0.12, a1.sin()).normalize();
        lit_quad(m, [t0, t1, p1, p0], [n0, n1, n1, n0], bark, [0.9, 0.9, 0.4, 0.4], MAT_BARK);
    }

    let deep_pine = match cover {
        PineSnowCover::Bare => rgb(0x28693b),
        PineSnowCover::Dusted => rgb(0x1f5946),
        PineSnowCover::FullBlanket => rgb(0xcbddea), // cool ice-blue shaded snow underside
    };
    let snow_cap = rgb(0xf2f7fb);
    let snow_mound = rgb(0xe4eff7);

    // Subtle snow drift collar around trunk base for completely snow-covered summit pines
    if cover == PineSnowCover::FullBlanket {
        let collar_r = 0.72 * scale;
        let collar_apex = V::new(x, y + 0.34 * scale, z);
        for s in 0..segs {
            let a0 = s as f32 * TAU / segs as f32;
            let a1 = (s + 1) as f32 * TAU / segs as f32;
            let b0 = V::new(x + a0.cos() * collar_r, y - 0.10, z + a0.sin() * collar_r);
            let b1 = V::new(x + a1.cos() * collar_r, y - 0.10, z + a1.sin() * collar_r);
            let n0 = V::new(a0.cos() * 0.55, 0.84, a0.sin() * 0.55).normalize();
            let n1 = V::new(a1.cos() * 0.55, 0.84, a1.sin() * 0.55).normalize();
            lit_tri(m, [collar_apex, b0, b1], [V::new(0., 1., 0.), n0, n1], snow_mound, [1.0, 0.88, 0.88], MAT_STONE);
        }
    }

    let tiers = [
        (1.10, 1.62, 1.38),
        (2.05, 1.32, 1.30),
        (2.92, 0.96, 1.16),
        (3.68, 0.60, 0.98),
    ];
    for (by, rad, h) in tiers {
        let puff = if cover == PineSnowCover::FullBlanket { 1.07 } else { 1.0 };
        let base_y = y + by * scale;
        let apex = V::new(x, base_y + h * puff * scale, z);
        for s in 0..segs {
            let a0 = s as f32 * TAU / segs as f32;
            let a1 = (s + 1) as f32 * TAU / segs as f32;
            let p0 = V::new(x + a0.cos() * rad * puff * scale, base_y, z + a0.sin() * rad * puff * scale);
            let p1 = V::new(x + a1.cos() * rad * puff * scale, base_y, z + a1.sin() * rad * puff * scale);
            let n0 = V::new(a0.cos() * 0.80, 0.60, a0.sin() * 0.80).normalize();
            let n1 = V::new(a1.cos() * 0.80, 0.60, a1.sin() * 0.80).normalize();
            match cover {
                PineSnowCover::Bare => {
                    lit_tri(m, [apex, p0, p1], [V::new(0., 0.85, 0.), n0, n1], deep_pine, [0.98, 0.68, 0.68], MAT_LEAF);
                }
                PineSnowCover::Dusted => {
                    lit_tri(m, [apex, p0, p1], [V::new(0., 0.85, 0.), n0, n1], deep_pine, [0.98, 0.68, 0.68], MAT_LEAF);
                    // Crisp snow pillow resting on the upper mantle of each bough
                    let s0 = apex.lerp(p0, 0.48) + V::new(0., 0.04 * scale, 0.);
                    let s1 = apex.lerp(p1, 0.48) + V::new(0., 0.04 * scale, 0.);
                    let s_apex = apex + V::new(0., 0.06 * scale, 0.);
                    lit_tri(
                        m,
                        [s_apex, s0, s1],
                        [V::new(0., 1., 0.), V::new(a0.cos() * 0.3, 0.95, a0.sin() * 0.3).normalize(), V::new(a1.cos() * 0.3, 0.95, a1.sin() * 0.3).normalize()],
                        snow_cap,
                        [1.0, 0.94, 0.94],
                        MAT_STONE,
                    );
                }
                PineSnowCover::FullBlanket => {
                    // Entire canopy enveloped in heavy sculpted matte snow with cool ice-blue shaded lower skirt
                    let mid0 = apex.lerp(p0, 0.74) + V::new(0., 0.05 * scale, 0.);
                    let mid1 = apex.lerp(p1, 0.74) + V::new(0., 0.05 * scale, 0.);
                    let top_apex = apex + V::new(0., 0.07 * scale, 0.);
                    let nm0 = V::new(a0.cos() * 0.45, 0.89, a0.sin() * 0.45).normalize();
                    let nm1 = V::new(a1.cos() * 0.45, 0.89, a1.sin() * 0.45).normalize();
                    lit_tri(m, [top_apex, mid0, mid1], [V::new(0., 1., 0.), nm0, nm1], snow_cap, [1.0, 0.96, 0.96], MAT_STONE);
                    lit_quad(m, [mid0, mid1, p1, p0], [nm0, nm1, n1, n0], deep_pine, [0.95, 0.95, 0.78, 0.78], MAT_STONE);
                }
            }
        }
    }
    m.stand_on(first, y);
}

/// Worn stone block with a chamfered top, standing on `foot`.
pub fn emit_block(m: &mut Triangles, foot: V, h: f32, half: f32, depth: f32, yaw: f32, col: Color) {
    let (s, c) = yaw.sin_cos();
    let at = |u: f32, y: f32, v: f32| foot + V::new(u * c - v * s, y, u * s + v * c);
    let dir = |u: f32, y: f32, v: f32| V::new(u * c - v * s, y, u * s + v * c).normalize();
    let chamfer = 0.055_f32;
    let ring = |inset: f32, y: f32| {
        let (a, b) = (half - inset, depth - inset);
        [at(-a, y, -b), at(a, y, -b), at(a, y, b), at(-a, y, b)]
    };
    let (low, shoulder, top) = (ring(0.0, 0.0), ring(0.0, h - chamfer), ring(chamfer, h));
    let up = V::new(0.0, 1.0, 0.0);
    lit_quad(m, top, [up; 4], col, [1.0; 4], MAT_STONE);
    let sides = [dir(0.0, 0.0, -1.0), dir(1.0, 0.0, 0.0), dir(0.0, 0.0, 1.0), dir(-1.0, 0.0, 0.0)];
    for (i, n) in sides.into_iter().enumerate() {
        let j = (i + 1) % 4;
        let slant = (n + up).normalize();
        lit_quad(m, [top[i], top[j], shoulder[j], shoulder[i]], [slant; 4], col, [1.0, 1.0, 0.9, 0.9], MAT_STONE);
        lit_quad(m, [shoulder[i], shoulder[j], low[j], low[i]], [n; 4], tint(col, 0.94), [0.9, 0.9, 0.35, 0.35], MAT_STONE);
    }
}

/// Sculpted grounded Ancient Root Arch for the West Ancient Root Citadel (strictly anchored via `wpe::ROOT_ARCHES`!).
fn emit_root_arch(m: &mut Triangles, arch: &crate::wpe::RootArchSpec) {
    let ya = terrain(arch.ax, arch.az) - arch.a_embed;
    let yb = terrain(arch.bx, arch.bz) - arch.b_embed;
    let p_a = V::new(arch.ax, ya, arch.az);
    let p_b = V::new(arch.bx, yb, arch.bz);
    let mid = V::new(
        (arch.ax + arch.bx) * 0.5,
        ya.max(yb) + arch.lift,
        (arch.az + arch.bz) * 0.5,
    );
    let col = if arch.dark { rgb(0x5a3e28) } else { rgb(0x6e4d32) };
    let thick = |u: f32| arch.radius * (1.18 - 0.34 * (u * std::f32::consts::PI).sin());
    emit_stem(m, [p_a, mid, p_b], thick, 10, 6, col);
}

/// Point on the bend `a` -> `b` pulled towards `mid`.
fn bend(p: [V; 3], u: f32) -> V {
    let inv = 1.0 - u;
    p[0] * (inv * inv) + p[1] * (2.0 * inv * u) + p[2] * (u * u)
}

/// Unit right and up of a stem that runs along `dir`.
fn stem_frame(dir: V) -> (V, V) {
    let ref_v = if dir.y.abs() < 0.9 { V::new(0., 1., 0.) } else { V::new(1., 0., 0.) };
    let right = dir.cross(ref_v).normalize();
    (right, right.cross(dir).normalize())
}

/// Bark tube along a bend, `thick(u)` in radius.
fn emit_stem(m: &mut Triangles, p: [V; 3], thick: impl Fn(f32) -> f32, steps: usize, sides: usize, col: Color) {
    for s in 0..steps {
        let u0 = s as f32 / steps as f32;
        let u1 = (s + 1) as f32 / steps as f32;
        let (c0, c1) = (bend(p, u0), bend(p, u1));
        let (right, up) = stem_frame((c1 - c0).normalize());
        let (r0, r1) = (thick(u0), thick(u1));
        for k in 0..sides {
            let a0 = k as f32 * TAU / sides as f32;
            let a1 = (k + 1) as f32 * TAU / sides as f32;
            let n0 = (right * a0.cos() + up * a0.sin()).normalize();
            let n1 = (right * a1.cos() + up * a1.sin()).normalize();
            let quad = [c0 + n0 * r0, c0 + n1 * r0, c1 + n1 * r1, c1 + n0 * r1];
            lit_quad(m, quad, [n0, n1, n1, n0], col, [0.85; 4], MAT_BARK);
        }
    }
}

/// Thorn thicket (#36) shutting a lane that runs along `heading`: stems arching from verge to verge,
/// set with thorns and a few leaves.
pub fn emit_bramble(m: &mut Triangles, rng: &mut Rng, (x, z): (f32, f32), (hx, hz): (f32, f32), half: f32) {
    let foot = |across: f32, along: f32| {
        let (px, pz) = (x - hz * across + hx * along, z + hx * across + hz * along);
        V::new(px, terrain(px, pz) - 0.16, pz)
    };
    const STEMS: usize = 18;
    for k in 0..STEMS {
        let across = (k as f32 / (STEMS - 1) as f32 * 2.0 - 1.0) * half;
        let reach = rng.range(1.0, 2.3) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let a = foot(across, rng.range(-0.50, 0.50));
        let b = foot((across + reach).clamp(-half * 1.08, half * 1.08), rng.range(-0.55, 0.55));
        let mid = (a + b) * 0.5 + V::new(hx, 0.0, hz) * rng.range(-0.7, 0.7) + V::new(0.0, rng.range(2.1, 4.1), 0.0);
        let (root, hue) = (rng.range(0.06, 0.13), rng.next());
        let col = tint(rgb(0x7a4d42).lerp(rgb(0x54422f), hue), 0.88 + 0.24 * rng.next());
        let thick = |u: f32| root * (1.0 - 0.45 * u);
        emit_stem(m, [a, mid, b], thick, 9, 5, col);
        for t in 0..8 {
            let u = (t as f32 + rng.range(0.2, 0.8)) / 8.0;
            let on = bend([a, mid, b], u);
            let dir = (bend([a, mid, b], u + 0.02) - on).normalize();
            let (right, up) = stem_frame(dir);
            let ang = rng.range(0.0, TAU);
            let out = (right * ang.cos() + up * ang.sin()).normalize();
            let side = dir.cross(out);
            if t % 3 == 1 {
                // Leaf on a short stalk
                let (root, tip) = (on + out * thick(u), on + out * rng.range(0.20, 0.30) + dir * 0.10);
                let leaf = tint(rgb(0x6f8a3c).lerp(rgb(0x9a7a3a), rng.next() * 0.7), 1.0);
                lit_tri(m, [root - side * 0.09, root + side * 0.09, tip], [out; 3], leaf, [0.7, 0.7, 1.0], MAT_LEAF);
                continue;
            }
            // Hooked thorn: three-sided spike leaning along the stem
            let tip = on + out * (thick(u) + rng.range(0.13, 0.21)) + dir * 0.06;
            let base = [0.0, 1.0, 2.0].map(|q: f32| {
                let (s, c) = (q * TAU / 3.0).sin_cos();
                (on + out * (thick(u) * 0.7) + (dir * c + side * s) * 0.042, (dir * c + side * s).normalize())
            });
            for q in 0..3 {
                let ((p0, n0), (p1, n1)) = (base[q], base[(q + 1) % 3]);
                lit_tri(m, [p0, p1, tip], [n0, n1, out], rgb(0xc9a679), [0.7, 0.7, 1.0], MAT_BARK);
            }
        }
    }
}

/// Loose wall shutting a lane that runs along `heading`: taller than a ruin and split by a jagged
/// crack, so it reads as something a kicked shell can bring down.
pub fn emit_cracked_wall(m: &mut Triangles, rng: &mut Rng, (x, z): (f32, f32), (hx, hz): (f32, f32), half: f32) {
    let yaw = hx.atan2(-hz);
    let (s, c) = yaw.sin_cos();
    let ground = terrain(x, z);
    let course_h = 0.36_f32;
    let crack = [-0.10_f32, 0.24, -0.06, 0.34, 0.12];
    let mut block = |u: f32, v: f32, bottom: f32, h: f32, half: f32, depth: f32, turn: f32, shade: f32| {
        let (px, pz) = (x + c * u - s * v, z + s * u + c * v);
        let foot = V::new(px, ground + bottom, pz);
        emit_block(m, foot, h, half, depth, yaw + turn, tint(rgb(0xb3ab92), shade));
    };
    for (course, split) in crack.into_iter().enumerate() {
        let bottom = course as f32 * course_h - if course == 0 { 0.30 } else { 0.02 };
        let top = (course + 1) as f32 * course_h + rng.range(-0.03, 0.03);
        for side in [-1.0_f32, 1.0] {
            // The two halves lean away from the crack.
            let gap = 0.08 + 0.03 * course as f32;
            let mut u = gap;
            let end = half - side * split - course as f32 * 0.07;
            while u < end - 0.10 {
                let wide = rng.range(0.24, 0.42).min((end - u) * 0.5);
                let depth = rng.range(0.24, 0.31);
                block(split + side * (u + wide), rng.range(-0.03, 0.03), bottom, top - bottom, wide, depth, rng.range(-0.06, 0.06), 0.88 + 0.24 * rng.next());
                u += wide * 2.0 + 0.025;
            }
        }
    }
    // Darkness inside the crack, and chips that already fell out of it.
    block(0.10, 0.0, -0.2, course_h * 4.9, 0.42, 0.13, 0.0, 0.12);
    for (u, v) in [(-0.35, 0.52), (0.25, 0.66), (0.62, 0.48), (0.05, -0.55)] {
        block(u, v, -0.05, 0.17, 0.12, 0.10, rng.range(0.0, TAU), 1.0);
    }
}

pub fn build_props(m: &mut Triangles, rng: &mut Rng, _use_tripo_props: bool) {
    let map = scene();
    let ws = world_spec();

    // 1. All scene flagstones & stepping stones
    for stone in &map.stones {
        emit_flagstone(m, stone);
    }

    // 2. Grounded West Ancient Root Citadel arches (from WPE single source of truth)
    for arch in &crate::wpe::ROOT_ARCHES {
        emit_root_arch(m, arch);
    }

    // 3. Stylized Alpine Pines flanking the 36-layer East Mountain across Mist Forest, Gold Ridge & Snow Summit!
    for (idx, cp) in ws.mountain_layers.iter().enumerate() {
        if idx % 2 != 0 && cp.layer != 36 {
            continue;
        }
        let px = cp.end[0];
        let py = cp.end[1];
        let pz = cp.end[2];
        if py < BIOME_FOOTHILL_MAX_Y - 6.0 || cp.layer == 36 {
            continue;
        }
        let ang = pz.atan2(px - 150.0);
        let side = if idx % 4 == 0 { 1.0 } else { -1.0 };
        let (tx, tz) = crate::wpe::off_lane_spot(px + ang.cos() * (5.8 * side), pz + ang.sin() * (5.8 * side), 0.9, PINE_CROWN);
        if ws.lanterns.iter().any(|l| (tx - l.x).hypot(tz - l.z) < 9.5) {
            continue;
        }
        let ty = terrain(tx, tz);
        let sc = rng.range(0.95, 1.45);
        emit_alpine_pine(m, tx, ty, tz, sc, pine_snow_cover_for_altitude(ty));
    }
    // Iconic Full-Snow Summit Pines (#38) framing the BACK-LEFT & BACK-RIGHT (North side) of the +116m Snow Summit!
    for &(sx, sz, sc) in &[(150.0 - 4.6, -5.2, 1.45_f32), (150.0 + 4.4, -4.6, 1.20_f32)] {
        let (sx, sz) = crate::wpe::off_lane_spot(sx, sz, 0.9, PINE_CROWN);
        emit_alpine_pine(m, sx, terrain(sx, sz), sz, sc, PineSnowCover::FullBlanket);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpine_pines_transition_to_full_snow_blanket_at_high_altitude() {
        assert_eq!(pine_snow_cover_for_altitude(40.0), PineSnowCover::Bare);
        assert_eq!(pine_snow_cover_for_altitude(73.9), PineSnowCover::Bare);
        assert_eq!(pine_snow_cover_for_altitude(74.0), PineSnowCover::Dusted);
        assert_eq!(pine_snow_cover_for_altitude(88.0), PineSnowCover::Dusted);
        assert_eq!(pine_snow_cover_for_altitude(BIOME_ICE_START_Y), PineSnowCover::FullBlanket);
        assert_eq!(pine_snow_cover_for_altitude(116.0), PineSnowCover::FullBlanket);
    }
}
