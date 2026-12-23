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

const MAT_STONE: f32 = -0.20;
const MAT_BARK: f32 = -0.30;
const MAT_LEAF: f32 = -0.40;

fn lit_tri(m: &mut Triangles, p: [V; 3], n: [V; 3], col: Color, ao: [f32; 3], mat: f32) {
    for i in 0..3 {
        m.lit(p[i], n[i], col, [ao[i], mat]);
    }
}

fn lit_quad(m: &mut Triangles, p: [V; 4], n: [V; 4], col: Color, ao: [f32; 4], mat: f32) {
    lit_tri(m, [p[0], p[1], p[2]], [n[0], n[1], n[2]], col, [ao[0], ao[1], ao[2]], mat);
    lit_tri(m, [p[0], p[2], p[3]], [n[0], n[2], n[3]], col, [ao[0], ao[2], ao[3]], mat);
}

fn emit_flagstone(m: &mut Triangles, stone: &crate::scene::Stone) {
    let col = tint(rgb(0xd4ccb4), 0.90 + 0.14 * stone.shade);
    let side_col = tint(rgb(0x9a937f), 0.90 + 0.14 * stone.shade);
    let base_y = stone.top - stone.height;
    let center = V::new(stone.pose.x, stone.top, stone.pose.z);
    let n_up = V::new(0., 1., 0.);
    let n = stone.ring.len();
    for i in 0..n {
        let a = stone.ring[i];
        let b = stone.ring[(i + 1) % n];
        let (ax, az) = stone.pose.world(a[0], a[2]);
        let (bx, bz) = stone.pose.world(b[0], b[2]);
        let ta = V::new(ax, stone.top, az);
        let tb = V::new(bx, stone.top, bz);
        let ba = V::new(ax, base_y, az);
        let bb = V::new(bx, base_y, bz);
        lit_tri(m, [center, ta, tb], [n_up, n_up, n_up], col, [1.0, 0.95, 0.95], MAT_STONE);
        let edge = (tb - ta).cross(V::new(0., -1., 0.));
        let sn = if edge.length() > 1e-4 { edge.normalize() } else { V::new(0., 0., 1.) };
        lit_quad(m, [ta, tb, bb, ba], [sn, sn, sn, sn], side_col, [0.85, 0.85, 0.45, 0.45], MAT_STONE);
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
    let steps = 10usize;
    let sides = 6usize;
    let eval = |u: f32| -> V {
        let inv = 1.0 - u;
        p_a * (inv * inv) + mid * (2.0 * inv * u) + p_b * (u * u)
    };
    for s in 0..steps {
        let u0 = s as f32 / steps as f32;
        let u1 = (s + 1) as f32 / steps as f32;
        let c0 = eval(u0);
        let c1 = eval(u1);
        let dir = (c1 - c0).normalize();
        let ref_v = if dir.y.abs() < 0.9 { V::new(0., 1., 0.) } else { V::new(1., 0., 0.) };
        let right = dir.cross(ref_v).normalize();
        let up = right.cross(dir).normalize();
        let r0 = arch.radius * (1.18 - 0.34 * (u0 * std::f32::consts::PI).sin());
        let r1 = arch.radius * (1.18 - 0.34 * (u1 * std::f32::consts::PI).sin());
        for k in 0..sides {
            let a0 = k as f32 * TAU / sides as f32;
            let a1 = (k + 1) as f32 * TAU / sides as f32;
            let n0 = (right * a0.cos() + up * a0.sin()).normalize();
            let n1 = (right * a1.cos() + up * a1.sin()).normalize();
            let q0 = c0 + n0 * r0;
            let q1 = c0 + n1 * r0;
            let q2 = c1 + n1 * r1;
            let q3 = c1 + n0 * r1;
            lit_quad(m, [q0, q1, q2, q3], [n0, n1, n1, n0], col, [0.85, 0.85, 0.85, 0.85], MAT_BARK);
        }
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
        let tx = px + ang.cos() * (5.8 * side);
        let tz = pz + ang.sin() * (5.8 * side);
        if ws.lanterns.iter().any(|l| (tx - l.x).hypot(tz - l.z) < 9.5) {
            continue;
        }
        let ty = terrain(tx, tz);
        let sc = rng.range(0.95, 1.45);
        emit_alpine_pine(m, tx, ty, tz, sc, pine_snow_cover_for_altitude(ty));
    }
    // Iconic Full-Snow Summit Pines (#38) framing the BACK-LEFT & BACK-RIGHT (North side) of the +116m Snow Summit!
    for &(sx, sz, sc) in &[(150.0 - 4.6, -5.2, 1.45_f32), (150.0 + 4.4, -4.6, 1.20_f32)] {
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
