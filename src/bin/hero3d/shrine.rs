//! Breath-of-the-Wild / Studio Ghibli sculptural landmarks across the 64m × 48m Chapter 1 valley:
//! Every asset outputs true 3D vertex normals + BotW procedural material IDs:
//!   MAT_STONE (-0.20): weathered chiseled stone grain + strata + natural top moss
//!   MAT_GLOW  (-0.25): warm living firefly lantern core (emissive wayfinding)
//!   MAT_BARK  (-0.30): vertical fibrous gnarled tree bark & mossy roots/logs
//!   MAT_LEAF  (-0.40): BotW layered painterly leaf-card canopy with spherical crown normals & wind sway
use super::*;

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

/// Organic multi-ring rounded river boulder with smooth shading normals (ZERO boxy cylinders or pinwheel caps!).
fn sculpted_boulder(
    m: &mut Triangles,
    center: V,
    rx: f32,
    ry: f32,
    rz: f32,
    yaw: f32,
    col: Color,
    seed: f32,
) {
    const SIDES: usize = 12;
    const RINGS: usize = 5;
    let (sy, cy) = yaw.sin_cos();
    let lat_v: [f32; RINGS] = [-0.92, -0.42, 0.14, 0.66, 0.96];
    let rad_v: [f32; RINGS] = [0.62, 1.04, 1.02, 0.78, 0.34];
    let ao_v: [f32; RINGS] = [0.25, 0.65, 0.88, 0.98, 1.0];

    let mut pts = [[V::ZERO; SIDES]; RINGS];
    let mut nrms = [[V::ZERO; SIDES]; RINGS];
    for r in 0..RINGS {
        for s in 0..SIDES {
            let a = s as f32 * TAU / SIDES as f32;
            // Subtle smooth organic rock-plane undulation
            let wob = 1.0
                + 0.09 * (a * 2.0 + seed).sin()
                + 0.06 * (a * 3.0 - seed * 1.7 + r as f32 * 0.6).cos();
            let lx = a.cos() * rx * rad_v[r] * wob;
            let lz = a.sin() * rz * rad_v[r] * wob;
            let ly = lat_v[r] * ry * (1.0 + 0.04 * (a * 2.0 + seed).cos());
            let wx = lx * cy - lz * sy;
            let wz = lx * sy + lz * cy;
            pts[r][s] = center + V::new(wx, ly, wz);
            let nx = (a.cos() / rx.max(0.1)) * rad_v[r];
            let nz = (a.sin() / rz.max(0.1)) * rad_v[r];
            let ny = lat_v[r] / ry.max(0.1);
            nrms[r][s] = V::new(nx * cy - nz * sy, ny, nx * sy + nz * cy).normalize();
        }
    }
    let apex = center + V::new(0., ry * 1.02, 0.);
    let apex_n = V::new(0., 1., 0.);
    for r in 0..RINGS - 1 {
        for s in 0..SIDES {
            let s1 = (s + 1) % SIDES;
            lit_quad(
                m,
                [pts[r][s], pts[r][s1], pts[r + 1][s1], pts[r + 1][s]],
                [nrms[r][s], nrms[r][s1], nrms[r + 1][s1], nrms[r + 1][s]],
                col,
                [ao_v[r], ao_v[r], ao_v[r + 1], ao_v[r + 1]],
                MAT_STONE,
            );
        }
    }
    for s in 0..SIDES {
        let s1 = (s + 1) % SIDES;
        lit_tri(
            m,
            [apex, pts[RINGS - 1][s], pts[RINGS - 1][s1]],
            [apex_n, nrms[RINGS - 1][s], nrms[RINGS - 1][s1]],
            col,
            [1.0, 1.0, 1.0],
            MAT_STONE,
        );
    }
}

/// Ancient BotW carved standing monolith: stepped mossy plinth, tapered organic shaft with weather notch, domed crown!
fn carved_monolith(
    m: &mut Triangles,
    base: V,
    rx: f32,
    rz: f32,
    h: f32,
    lean_x: f32,
    lean_z: f32,
    yaw: f32,
    col: Color,
    seed: f32,
) {
    const SIDES: usize = 10;
    const LEVELS: usize = 6;
    let (sy, cy) = yaw.sin_cos();
    // Stepped root base -> tapered body -> subtle ancient chisel waist -> rounded shoulder -> crown
    let y_frac: [f32; LEVELS] = [-0.14, 0.14, 0.24, 0.68, 0.88, 1.0];
    let scale_v: [f32; LEVELS] = [1.24, 1.18, 0.96, 0.84, 0.72, 0.42];
    let ao_v: [f32; LEVELS] = [0.22, 0.56, 0.74, 0.92, 0.98, 1.0];

    let mut pts = [[V::ZERO; SIDES]; LEVELS];
    let mut nrms = [[V::ZERO; SIDES]; LEVELS];
    for l in 0..LEVELS {
        let yf = y_frac[l];
        let y = yf * h;
        let ox = lean_x * yf.max(0.);
        let oz = lean_z * yf.max(0.);
        for s in 0..SIDES {
            let a = s as f32 * TAU / SIDES as f32;
            let chiseled = 0.93 + 0.08 * (a * 2.0 + seed).cos() + 0.05 * (a * 3.0 - seed * 1.3).sin();
            let lx = a.cos() * rx * scale_v[l] * chiseled;
            let lz = a.sin() * rz * scale_v[l] * chiseled;
            pts[l][s] = base + V::new(ox + lx * cy - lz * sy, y, oz + lx * sy + lz * cy);
            let ny = if l >= 4 { 0.42 + 0.35 * (l - 4) as f32 } else { 0.08 };
            let nx = a.cos() * cy - a.sin() * sy;
            let nz = a.cos() * sy + a.sin() * cy;
            nrms[l][s] = V::new(nx, ny, nz).normalize();
        }
    }
    let crown = base + V::new(lean_x, h * 1.055, lean_z);
    for l in 0..LEVELS - 1 {
        for s in 0..SIDES {
            let s1 = (s + 1) % SIDES;
            lit_quad(
                m,
                [pts[l][s], pts[l][s1], pts[l + 1][s1], pts[l + 1][s]],
                [nrms[l][s], nrms[l][s1], nrms[l + 1][s1], nrms[l + 1][s]],
                col,
                [ao_v[l], ao_v[l], ao_v[l + 1], ao_v[l + 1]],
                MAT_STONE,
            );
        }
    }
    for s in 0..SIDES {
        let s1 = (s + 1) % SIDES;
        lit_tri(
            m,
            [crown, pts[LEVELS - 1][s], pts[LEVELS - 1][s1]],
            [V::new(0., 1., 0.), nrms[LEVELS - 1][s], nrms[LEVELS - 1][s1]],
            col,
            [1.0, 1.0, 1.0],
            MAT_STONE,
        );
    }
}

/// Beveled 8-sided irregular chiseled flagstone slab (smooth bevels, rooted skirt, ZERO sharp boxes!).
fn beveled_flagstone(
    m: &mut Triangles,
    center: V,
    hw: f32,
    hl: f32,
    top_y: f32,
    bot_y: f32,
    yaw: f32,
    col: Color,
    seed: f32,
) {
    const N: usize = 8;
    let (sy, cy) = yaw.sin_cos();
    let mut inner = [V::ZERO; N];
    let mut outer = [V::ZERO; N];
    let mut base = [V::ZERO; N];
    let mut out_n = [V::ZERO; N];
    for i in 0..N {
        let a = (i as f32 + 0.5) * TAU / N as f32;
        let wob = 0.90 + 0.12 * (a * 2.0 + seed).sin() + 0.05 * (a * 3.0 - seed).cos();
        let (ux, uz) = (a.cos() * hw * wob, a.sin() * hl * wob);
        let rot = |scale: f32, y: f32| {
            let x = (ux * scale) * cy - (uz * scale) * sy;
            let z = (ux * scale) * sy + (uz * scale) * cy;
            center + V::new(x, y, z)
        };
        inner[i] = rot(0.82, top_y);
        outer[i] = rot(1.0, top_y - 0.025);
        base[i] = rot(1.06, bot_y);
        let nx = a.cos() * cy - a.sin() * sy;
        let nz = a.cos() * sy + a.sin() * cy;
        out_n[i] = V::new(nx * 0.85, 0.52, nz * 0.85).normalize();
    }
    let up = V::new(0., 1., 0.);
    let top_c = center + V::new(0., top_y + 0.006, 0.);
    for i in 0..N {
        let j = (i + 1) % N;
        lit_tri(m, [top_c, inner[i], inner[j]], [up, up, up], col, [0.98, 0.94, 0.94], MAT_STONE);
        lit_quad(
            m,
            [inner[i], inner[j], outer[j], outer[i]],
            [up, up, out_n[j], out_n[i]],
            col,
            [0.94, 0.94, 0.80, 0.80],
            MAT_STONE,
        );
        let side_ni = V::new(out_n[i].x, 0.08, out_n[i].z).normalize();
        let side_nj = V::new(out_n[j].x, 0.08, out_n[j].z).normalize();
        lit_quad(
            m,
            [outer[i], outer[j], base[j], base[i]],
            [side_ni, side_nj, side_nj, side_ni],
            col,
            [0.78, 0.78, 0.28, 0.28],
            MAT_STONE,
        );
    }
}

/// Sculpted watertight organic curved branch / buttress root / arching root bridge (shared smooth rings, ZERO cracks!).
fn gnarled_tube(
    m: &mut Triangles,
    pts: &[V],
    rads: &[f32],
    aos: &[f32],
    sides: usize,
    col: Color,
    mat: f32,
) {
    let n = pts.len();
    assert!(n >= 2 && rads.len() == n && aos.len() == n);
    let up = V::new(0., 1., 0.);
    let mut rings: Vec<Vec<V>> = Vec::with_capacity(n);
    let mut nrms: Vec<Vec<V>> = Vec::with_capacity(n);
    for s in 0..n {
        let prev = pts[s.saturating_sub(1)];
        let next = pts[(s + 1).min(n - 1)];
        let fwd = (next - prev).normalize();
        let ref_up = if fwd.y.abs() > 0.92 { V::new(1., 0., 0.) } else { up };
        let side = fwd.cross(ref_up).normalize();
        let n_up = side.cross(fwd).normalize();
        let mut ring = Vec::with_capacity(sides);
        let mut r_nrm = Vec::with_capacity(sides);
        for k in 0..sides {
            let ang = k as f32 * TAU / sides as f32;
            let wob = 1.0 + 0.08 * (ang * 3.0 + s as f32 * 0.9).sin();
            let dir = (side * ang.cos() + n_up * ang.sin()).normalize();
            ring.push(pts[s] + dir * (rads[s] * wob));
            r_nrm.push(dir);
        }
        rings.push(ring);
        nrms.push(r_nrm);
    }
    for s in 0..n - 1 {
        for k in 0..sides {
            let k1 = (k + 1) % sides;
            lit_quad(
                m,
                [rings[s][k], rings[s][k1], rings[s + 1][k1], rings[s + 1][k]],
                [nrms[s][k], nrms[s][k1], nrms[s + 1][k1], nrms[s + 1][k]],
                col,
                [aos[s], aos[s], aos[s + 1], aos[s + 1]],
                mat,
            );
        }
    }
}

/// Sculpted gnarled arching root bridge with flared anchor ends and fibrous bark shading.
fn gnarled_root_arch(m: &mut Triangles, a: V, b: V, lift: f32, r_mid: f32, bark: Color) {
    const SEGS: usize = 16;
    let dir_xz = V::new(b.x - a.x, 0., b.z - a.z).normalize();
    let side = V::new(-dir_xz.z, 0., dir_xz.x);
    let up = V::new(0., 1., 0.);
    let mut pts = Vec::with_capacity(SEGS + 1);
    let mut rads = Vec::with_capacity(SEGS + 1);
    let mut aos = Vec::with_capacity(SEGS + 1);
    for s in 0..=SEGS {
        let u = s as f32 / SEGS as f32;
        let arc = (u * std::f32::consts::PI).sin();
        let bend = (u * std::f32::consts::PI).sin() * 0.32 + (u * TAU).sin() * 0.08;
        pts.push(a.lerp(b, u) + up * (arc * lift) + side * bend);
        // Thicker buttress flare at both ground anchors tapering gracefully over the arch crest!
        let flare = 1.0 + 0.55 * (1.0 - arc).powi(2);
        rads.push(r_mid * flare * (1.0 + 0.09 * (u * 9.0).sin()));
        aos.push(0.32 + 0.68 * arc.sqrt());
    }
    gnarled_tube(m, &pts, &rads, &aos, 10, bark, MAT_BARK);
}

/// BotW painterly rounded multi-lobe leaf-puff cluster whose normals follow its parent foliage cloud sphere!
fn leaf_card_cluster(
    m: &mut Triangles,
    pos: V,
    cloud_center: V,
    radius: f32,
    rng: &mut Rng,
    col: Color,
) {
    let cloud_n = (pos - cloud_center + V::new(0., 0.22, 0.)).normalize();
    let up_ref = if cloud_n.y.abs() > 0.90 { V::new(1., 0., 0.) } else { V::new(0., 1., 0.) };
    let u_ax = cloud_n.cross(up_ref).normalize();
    let v_ax = u_ax.cross(cloud_n).normalize();
    let ao = (0.48 + 0.56 * (0.5 + 0.5 * cloud_n.y)).clamp(0.36, 1.06);

    // 2 softly cupped 7-sided rounded organic foliage puffs per cluster (fluffy BotW cloud look, zero spiky diamonds!)
    const PETALS: usize = 7;
    for layer in 0..2 {
        let a0 = rng.range(0., TAU) + layer as f32 * 0.45;
        let tilt_u = rng.range(-0.22, 0.22);
        let tilt_v = rng.range(-0.22, 0.22);
        let c_off = u_ax * (tilt_u * radius) + v_ax * (tilt_v * radius) + cloud_n * (layer as f32 * radius * 0.14);
        let c = pos + c_off;
        let center_pt = c + cloud_n * (radius * 0.24);
        let r_scale = if layer == 0 { 1.0 } else { 0.80 };
        let mut rim = [V::ZERO; PETALS];
        let mut rim_n = [V::ZERO; PETALS];
        for i in 0..PETALS {
            let a = a0 + i as f32 * TAU / PETALS as f32;
            let wob = 0.82 + 0.22 * (a * 3.0 + layer as f32 * 2.1).sin();
            let dir = (u_ax * a.cos() + v_ax * a.sin()).normalize();
            let rr = radius * r_scale * wob;
            rim[i] = c + dir * rr - cloud_n * (rr * 0.12);
            rim_n[i] = (cloud_n + dir * 0.24).normalize();
        }
        for i in 0..PETALS {
            let j = (i + 1) % PETALS;
            lit_tri(
                m,
                [center_pt, rim[i], rim[j]],
                [cloud_n, rim_n[i], rim_n[j]],
                col,
                [ao, (ao * 0.94).min(1.06), (ao * 0.94).min(1.06)],
                MAT_LEAF,
            );
        }
    }
}

/// Sculpted forest understory fern rosette nestled around roots & rocks.
fn fern_rosette(m: &mut Triangles, base: V, scale: f32, rng: &mut Rng) {
    let col = rgb(0x4c8a44).lerp(rgb(0x6ea64b), rng.next());
    let fronds = 6usize;
    let a0 = rng.range(0., TAU);
    for i in 0..fronds {
        let a = a0 + i as f32 * TAU / fronds as f32 + rng.range(-0.18, 0.18);
        let dir = V::new(a.cos(), 0., a.sin());
        let side = V::new(-a.sin(), 0., a.cos());
        let len = scale * rng.range(0.42, 0.65);
        let w = len * 0.24;
        let p0 = base + V::new(0., 0.03, 0.);
        let p1 = base + dir * (len * 0.55) + V::new(0., len * 0.36, 0.);
        let p2 = base + dir * len + V::new(0., len * 0.16, 0.);
        let l1 = p1 + side * w;
        let r1 = p1 - side * w;
        let n_up = V::new(dir.x * 0.25, 0.95, dir.z * 0.25).normalize();
        lit_tri(m, [p0, l1, p2], [n_up, n_up, n_up], col, [0.35, 0.85, 1.0], MAT_LEAF);
        lit_tri(m, [p0, p2, r1], [n_up, n_up, n_up], col, [0.35, 1.0, 0.85], MAT_LEAF);
    }
}

/// Complete Breath-of-the-Wild ancient tree: organic curved trunk, flared buttress roots,
/// forked upper boughs, 45+ painterly leaf-card canopy clusters, and understory ferns!
fn botw_tree(m: &mut Triangles, rng: &mut Rng, x: f32, z: f32, trunk_r: f32, h: f32) {
    let ty = terrain(x, z);
    let bark = rgb(0x6d503a).lerp(rgb(0x5b4432), rng.next());
    let leaf_base = rgb(0x529448).lerp(rgb(0x63a64a), rng.next());

    // 1. Gently curved, flared organic trunk (7 stations × 12 radial sides, fibrous bark shader!)
    let lean_ang = rng.range(0., TAU);
    let lean_mag = rng.range(0.18, 0.42);
    let mut t_pts = Vec::with_capacity(7);
    let mut t_rads = Vec::with_capacity(7);
    let mut t_aos = Vec::with_capacity(7);
    for s in 0..7 {
        let u = s as f32 / 6.0;
        let y = ty - 0.35 + u * (h * 0.68 + 0.35);
        let sway = (u * 2.2).sin() * lean_mag * u;
        t_pts.push(V::new(x + lean_ang.cos() * sway, y, z + lean_ang.sin() * sway));
        // Wide flared root collar at ground -> sleek organic taper toward crown fork
        let flare = if u < 0.25 { 1.0 + 0.65 * (1.0 - u / 0.25).powi(2) } else { 1.0 };
        let taper = 1.0 - 0.44 * u;
        t_rads.push(trunk_r * flare * taper);
        t_aos.push(0.24 + 0.76 * smooth(0.0, 0.55, u));
    }
    gnarled_tube(m, &t_pts, &t_rads, &t_aos, 12, bark, MAT_BARK);

    // 2. 5 sweeping flared buttress roots gripping the earth around the trunk base!
    let root_base_ang = rng.range(0., TAU);
    for r in 0..5 {
        let a = root_base_ang + r as f32 * TAU / 5.0 + rng.range(-0.22, 0.22);
        let reach = trunk_r * rng.range(2.2, 3.2);
        let rx = x + a.cos() * reach;
        let rz = z + a.sin() * reach;
        let r_pts = [
            V::new(x + a.cos() * trunk_r * 0.55, ty + trunk_r * 1.15, z + a.sin() * trunk_r * 0.55),
            V::new(x + a.cos() * reach * 0.48, ty + trunk_r * 0.58, z + a.sin() * reach * 0.48),
            V::new(x + a.cos() * reach * 0.80, terrain(x + a.cos() * reach * 0.8, z + a.sin() * reach * 0.8) + 0.14, z + a.sin() * reach * 0.80),
            V::new(rx, terrain(rx, rz) - 0.12, rz),
        ];
        gnarled_tube(
            m,
            &r_pts,
            &[trunk_r * 0.46, trunk_r * 0.34, trunk_r * 0.20, trunk_r * 0.08],
            &[0.62, 0.75, 0.55, 0.20],
            7,
            bark,
            MAT_BARK,
        );
    }

    // 3. 4 curving forked upper boughs + layered BotW leaf-card canopy clouds!
    let top = *t_pts.last().unwrap();
    let bough_base = rng.range(0., TAU);
    let mut clouds: Vec<(V, f32)> = Vec::with_capacity(5);
    clouds.push((top + V::new(0., h * 0.26, 0.), trunk_r * 2.55));
    for b in 0..4 {
        let a = bough_base + b as f32 * TAU / 4.0 + rng.range(-0.28, 0.28);
        let span = trunk_r * rng.range(2.1, 3.0);
        let lift = h * rng.range(0.18, 0.30);
        let start = t_pts[5];
        let mid = start + V::new(a.cos() * span * 0.52, lift * 0.58, a.sin() * span * 0.52);
        let end = start + V::new(a.cos() * span, lift, a.sin() * span);
        gnarled_tube(
            m,
            &[start, mid, end],
            &[trunk_r * 0.42, trunk_r * 0.26, trunk_r * 0.12],
            &[0.72, 0.85, 0.92],
            7,
            bark,
            MAT_BARK,
        );
        clouds.push((end + V::new(0., 0.15, 0.), trunk_r * rng.range(1.95, 2.45)));
    }

    // Populate each canopy sub-cloud with dense, soft rounded BotW leaf-puff clouds!
    for &(cc, cr) in &clouds {
        let count = 14usize;
        for i in 0..count {
            let theta = i as f32 * 2.39996 + rng.range(-0.18, 0.18);
            let phi = ((i as f32 + 0.5) / count as f32) * 1.48 - 0.16;
            let dist = cr * rng.range(0.38, 0.86);
            let off = V::new(
                theta.cos() * phi.cos() * dist,
                phi.sin() * dist * 0.66,
                theta.sin() * phi.cos() * dist,
            );
            let tuft_col = leaf_base.lerp(rgb(0x74b852), rng.range(0.0, 0.45));
            leaf_card_cluster(m, cc + off, cc, cr * rng.range(0.32, 0.44), rng, tuft_col);
        }
    }

    // 4. Tuck 3 natural understory ferns around the tree's root collar!
    for f in 0..3 {
        let a = root_base_ang + (f as f32 + 0.5) * TAU / 3.0 + rng.range(-0.2, 0.2);
        let fx = x + a.cos() * trunk_r * 2.1;
        let fz = z + a.sin() * trunk_r * 2.1;
        fern_rosette(m, V::new(fx, terrain(fx, fz), fz), rng.range(0.85, 1.25), rng);
    }
}

/// Pure-natural sculpted dry-stacked mossy three-boulder archway (BotW weathered stone + smooth bevels).
fn gate(m: &mut Triangles) {
    let stone_a = rgb(0x88918d);
    let stone_b = rgb(0x9ca39b);

    // Organic rounded stacked pillar boulders (left & right jambs)
    sculpted_boulder(m, V::new(-POST, 0.36, 0.), 0.42, 0.56, 0.38, 0.2, stone_a, 1.1);
    sculpted_boulder(m, V::new(-POST + 0.03, 1.20, 0.02), 0.35, 0.48, 0.34, 0.7, stone_b, 2.3);
    sculpted_boulder(m, V::new(POST, 0.40, 0.), 0.43, 0.58, 0.38, -0.3, stone_b, 3.5);
    sculpted_boulder(m, V::new(POST - 0.02, 1.22, -0.02), 0.35, 0.47, 0.34, 0.4, stone_a, 4.7);

    // Massive curving organic natural stone lintel spanning the two boulder stacks!
    const SEGS: usize = 14;
    let mut pts = Vec::with_capacity(SEGS + 1);
    let mut rads = Vec::with_capacity(SEGS + 1);
    let mut aos = Vec::with_capacity(SEGS + 1);
    for i in 0..=SEGS {
        let u = -1.0 + 2.0 * i as f32 / SEGS as f32;
        let arch = 0.14 * (1.0 - u * u) + 0.03 * (u * 4.5).sin();
        pts.push(V::new(u * 1.82, 1.78 + arch, 0.04 * (u * 3.1).cos()));
        let bulge = 0.32 + 0.09 * (1.0 - u * u) - 0.06 * u.abs().powi(3);
        rads.push(bulge);
        aos.push(0.84 + 0.16 * (1.0 - u * u));
    }
    gnarled_tube(m, &pts, &rads, &aos, 10, stone_b, MAT_STONE);
}

/// Sculpted raw unpainted grey natural stone lantern with warm living firefly hearth core (main-route guide!).
fn lantern(m: &mut Triangles, p: V) {
    let stone = rgb(0x989f99);
    let dark = rgb(0x6d777c);

    let ring_tier = |m: &mut Triangles, sides: usize, y0: f32, r0: f32, y1: f32, r1: f32, c: Color, ao0: f32, ao1: f32| {
        for i in 0..sides {
            let a0 = (i as f32 + 0.5) * TAU / sides as f32;
            let a1 = ((i + 1) as f32 + 0.5) * TAU / sides as f32;
            let p00 = p + V::new(a0.sin() * r0, y0, a0.cos() * r0);
            let p01 = p + V::new(a1.sin() * r0, y0, a1.cos() * r0);
            let p10 = p + V::new(a0.sin() * r1, y1, a0.cos() * r1);
            let p11 = p + V::new(a1.sin() * r1, y1, a1.cos() * r1);
            let n0 = V::new(a0.sin(), 0.22, a0.cos()).normalize();
            let n1 = V::new(a1.sin(), 0.22, a1.cos()).normalize();
            lit_quad(m, [p00, p01, p11, p10], [n0, n1, n1, n0], c, [ao0, ao0, ao1, ao1], MAT_STONE);
            let up = V::new(0., 1., 0.);
            lit_tri(m, [p + V::new(0., y1 + 0.01, 0.), p10, p11], [up, up, up], c, [ao1, ao1, ao1], MAT_STONE);
        }
    };

    // Stepped pedestal -> tapered shaft -> firebox shelf -> cap roof -> stone finial
    ring_tier(m, 8, -0.22, LAMP_BASE, 0.20, 0.36, dark, 0.25, 0.65);
    ring_tier(m, 8, 0.20, 0.34, 0.32, 0.22, stone, 0.65, 0.80);
    ring_tier(m, 8, 0.32, 0.20, 0.72, 0.16, stone, 0.78, 0.90);
    ring_tier(m, 6, 0.70, 0.18, 0.84, 0.36, dark, 0.85, 0.92);
    ring_tier(m, 6, 0.84, 0.36, 0.90, 0.34, stone, 0.92, 0.96);

    // 4 slender raw stone corner pillars framing the open lantern chamber!
    for i in 0..4 {
        let a = (i as f32 + 0.5) * TAU / 4.0;
        let pc = p + V::new(a.sin() * 0.23, 0.89, a.cos() * 0.23);
        let top = pc + V::new(0., 0.34, 0.);
        gnarled_tube(m, &[pc, top], &[0.052, 0.048], &[0.86, 0.94], 6, dark, MAT_STONE);
    }

    // Raw unlit dark stone hearth chamber inside the lantern (`story.rs` dynamically renders blazing golden light when ignited!).
    let core_c = p + V::new(0., 1.04, 0.);
    let r = 0.11;
    for s in 0..8 {
        let a0 = s as f32 * TAU / 8.0;
        let a1 = (s + 1) as f32 * TAU / 8.0;
        let n0 = V::new(a0.cos(), 0.2, a0.sin()).normalize();
        let n1 = V::new(a1.cos(), 0.2, a1.sin()).normalize();
        let m0 = core_c + V::new(a0.cos() * r, 0., a0.sin() * r);
        let m1 = core_c + V::new(a1.cos() * r, 0., a1.sin() * r);
        let top_p = core_c + V::new(0., r * 0.9, 0.);
        let bot_p = core_c - V::new(0., r * 0.8, 0.);
        lit_tri(m, [top_p, m0, m1], [V::new(0., 1., 0.), n0, n1], rgb(0x3a4347), [0.4, 0.4, 0.4], MAT_STONE);
        lit_tri(m, [bot_p, m1, m0], [V::new(0., -1., 0.), n1, n0], rgb(0x2d3539), [0.3, 0.3, 0.3], MAT_STONE);
    }

    // Softly sloped raw grey natural stone roof cap & mossy crown
    ring_tier(m, 6, 1.22, 0.49, 1.32, 0.47, dark, 0.82, 0.96);
    ring_tier(m, 6, 1.32, 0.47, 1.48, 0.22, stone, 0.96, 1.0);
    ring_tier(m, 6, 1.48, 0.20, 1.62, 0.04, stone, 1.0, 1.0);
}

/// Zone 1: BotW-Remodeled Stone Still Ring — 24-segment carved stone basin rim (wrapping real shimmering water!),
/// 14 STRICTLY NON-OVERLAPPING beveled flagstones (ZERO Z-fighting!), 4 sculpted tapered standing monoliths & ferns!
fn still_ring(m: &mut Triangles, rng: &mut Rng) {
    let (cx, cz) = RING_CENTER;
    let cy = terrain(cx, cz);
    let stone_light = rgb(0xa3aaa0);
    let stone_mid = rgb(0x838d89);
    let stone_dark = rgb(0x667172);

    // 1. 24-segment smooth beveled circular stone basin rim surrounding the REAL shimmering water dew pool!
    const RIM: usize = 24;
    let r_in = 0.54;
    let r_crest = 0.66;
    let r_out = 0.80;
    for i in 0..RIM {
        let a0 = i as f32 * TAU / RIM as f32;
        let a1 = (i + 1) as f32 * TAU / RIM as f32;
        let wob0 = 1.0 + 0.025 * (a0 * 5.0).sin();
        let wob1 = 1.0 + 0.025 * (a1 * 5.0).sin();
        let pt = |a: f32, r: f32, y: f32| V::new(cx + a.cos() * r, cy + y, cz + a.sin() * r);
        let n_in0 = V::new(-a0.cos(), 0.45, -a0.sin()).normalize();
        let n_in1 = V::new(-a1.cos(), 0.45, -a1.sin()).normalize();
        let n_out0 = V::new(a0.cos(), 0.38, a0.sin()).normalize();
        let n_out1 = V::new(a1.cos(), 0.38, a1.sin()).normalize();
        let up = V::new(0., 1., 0.);

        let p_in_bot0 = pt(a0, r_in * wob0, 0.02);
        let p_in_bot1 = pt(a1, r_in * wob1, 0.02);
        let p_in_top0 = pt(a0, r_in * wob0, 0.115);
        let p_in_top1 = pt(a1, r_in * wob1, 0.115);
        let p_crest0 = pt(a0, r_crest * wob0, 0.128);
        let p_crest1 = pt(a1, r_crest * wob1, 0.128);
        let p_out_mid0 = pt(a0, r_out * wob0, 0.085);
        let p_out_mid1 = pt(a1, r_out * wob1, 0.085);
        let p_out_bot0 = pt(a0, (r_out + 0.08) * wob0, -0.09);
        let p_out_bot1 = pt(a1, (r_out + 0.08) * wob1, -0.09);

        // Inner wet stone wall
        lit_quad(m, [p_in_bot0, p_in_bot1, p_in_top1, p_in_top0], [n_in0, n_in1, n_in1, n_in0], stone_dark, [0.55, 0.55, 0.88, 0.88], MAT_STONE);
        // Rounded top rim lip
        lit_quad(m, [p_in_top0, p_in_top1, p_crest1, p_crest0], [up, up, up, up], stone_light, [0.92, 0.92, 1.0, 1.0], MAT_STONE);
        lit_quad(m, [p_crest0, p_crest1, p_out_mid1, p_out_mid0], [up, up, n_out1, n_out0], stone_light, [1.0, 1.0, 0.82, 0.82], MAT_STONE);
        // Outer grounded skirt
        lit_quad(m, [p_out_mid0, p_out_mid1, p_out_bot1, p_out_bot0], [n_out0, n_out1, n_out1, n_out0], stone_mid, [0.80, 0.80, 0.28, 0.28], MAT_STONE);
    }

    // 2. 14 STRICTLY NON-OVERLAPPING beveled irregular flagstones (clean 14cm mossy separation -> ZERO Z-fighting!)
    const SLABS: usize = 14;
    for i in 0..SLABS {
        let a = RING_ANGLE_OFFSET * 0.5 + i as f32 * TAU / SLABS as f32;
        let r = 1.50 + rng.range(-0.04, 0.04);
        let x = cx + a.cos() * r;
        let z = cz + a.sin() * r;
        let y = terrain(x, z);
        // hw radial ~0.27m, hl tangential ~0.24m (arc step = 0.67m -> guaranteed clean gap!)
        let hw = rng.range(0.24, 0.29);
        let hl = rng.range(0.21, 0.245);
        let col = stone_light.lerp(stone_mid, rng.range(0.0, 0.65));
        beveled_flagstone(
            m,
            V::new(x, y, z),
            hw,
            hl,
            0.078 + (i % 3) as f32 * 0.005, // subtle natural elevation variation
            -0.08,
            a + rng.range(-0.10, 0.10),
            col,
            i as f32 * 1.9,
        );
    }

    // 3. 4 Ancient Sculpted Tapered Standing Monoliths + mossy corner pebbles & fern sprigs!
    for idx in 0..4 {
        let (sx, sz) = standing_stone_pos(idx);
        let sy = terrain(sx, sz);
        let h = [1.34, 1.18, 1.26, 1.14][idx];
        let col = [stone_mid, stone_light, stone_dark.lerp(stone_mid, 0.6), stone_mid][idx];
        let lean_x = [-0.07, 0.05, 0.06, -0.04][idx];
        let lean_z = [0.05, 0.06, -0.05, -0.06][idx];
        carved_monolith(m, V::new(sx, sy, sz), 0.28, 0.22, h, lean_x, lean_z, RING_ANGLE_OFFSET + idx as f32 * 1.4, col, idx as f32 * 2.7);
        // Nestled mossy fern & small pebble beside each standing stone base
        let a = RING_ANGLE_OFFSET + idx as f32 * (TAU * 0.25) + 0.26;
        let fx = cx + a.cos() * (RING_RADIUS + 0.36);
        let fz = cz + a.sin() * (RING_RADIUS + 0.36);
        fern_rosette(m, V::new(fx, terrain(fx, fz), fz), 0.78, rng);
        let px = sx + a.cos() * 0.34;
        let pz = sz + a.sin() * 0.34;
        sculpted_boulder(m, V::new(px, terrain(px, pz) + 0.06, pz), 0.16, 0.11, 0.13, a, stone_dark, idx as f32);
    }

    // 4. Hidden Branch B: half-buried weathered river-pebble spiral + central stone cup west of archway.
    let (hx, hz) = HIDDEN_SPIRAL_POS;
    let hy = terrain(hx, hz);
    for k in 0..10 {
        let a = k as f32 * 0.72 + 0.3;
        let r = 0.24 + k as f32 * 0.052;
        let px = hx + a.cos() * r;
        let pz = hz + a.sin() * r;
        sculpted_boulder(m, V::new(px, terrain(px, pz) + 0.03, pz), 0.09, 0.06, 0.08, a, stone_light, k as f32);
    }
    sculpted_boulder(m, V::new(hx, hy + 0.04, hz), 0.18, 0.11, 0.16, 0.4, stone_dark, 9.2);
}

/// Branch 3: East Root-Canopy Moss Forest — ancient trees, arching roots, mossy pedestal for Hardwood Wedge!
fn root_forest(m: &mut Triangles, rng: &mut Rng, use_tripo_props: bool) {
    let bark = rgb(0x88684c);
    let bark_dark = rgb(0x745840);
    let (rx, rz) = ROOT_HOLLOW_POS;
    let ry = terrain(rx, rz);

    if !use_tripo_props {
        // 4 ancient trees framing the Root-Canopy Forest branch (replaced by Tripo `25_ancient_canopy_tree` when loaded).
        let trunks = [
            (rx - 10.5, rz + 3.2, 0.66_f32, 4.8_f32),
            (rx - 4.2, rz - 4.6, 0.72, 5.1),
            (rx + 4.4, rz - 2.4, 0.64, 4.6),
            (rx - 18.0, rz + 7.5, 0.56, 4.1),
        ];
        for &(tx, tz, r, h) in &trunks {
            botw_tree(m, rng, tx, tz, r, h);
        }
    }

    let arches = [
        (V::new(rx - 10.5, terrain(rx - 10.5, rz + 3.2) + 0.42, rz + 3.2), V::new(rx - 6.8, terrain(rx - 6.8, rz + 1.2) - 0.08, rz + 1.2), 1.35, 0.24),
        (V::new(rx - 4.2, terrain(rx - 4.2, rz - 4.6) + 0.60, rz - 4.6), V::new(rx - 1.5, terrain(rx - 1.5, rz - 1.8) - 0.08, rz - 1.8), 1.25, 0.25),
        (V::new(rx + 3.8, terrain(rx + 3.8, rz - 2.0) + 0.45, rz - 2.0), V::new(rx + 1.6, terrain(rx + 1.6, rz + 0.4) - 0.08, rz + 0.4), 0.90, 0.21),
    ];
    for (a, b, lift, rm) in arches {
        gnarled_root_arch(m, a, b, lift, rm, bark_dark);
    }

    gnarled_root_arch(
        m,
        V::new(rx - 1.35, ry - 0.14, rz - 0.30),
        V::new(rx + 1.15, ry - 0.14, rz - 0.92),
        1.32,
        0.24,
        bark,
    );
    if !use_tripo_props {
        beveled_flagstone(m, V::new(rx, ry, rz), 0.56, 0.48, 0.15, -0.08, 0.42, rgb(0x88938b), 5.1);
        fern_rosette(m, V::new(rx - 0.85, terrain(rx - 0.85, rz - 0.35), rz - 0.35), 1.0, rng);
        fern_rosette(m, V::new(rx + 0.88, terrain(rx + 0.88, rz - 0.68), rz - 0.68), 0.95, rng);
    }

    // Sculpted gnarled stump supporting the one-way deadfall shortcut at (57.5, -13.8).
    let sx = 57.5_f32;
    let sz = -13.8_f32;
    let sy = terrain(sx, sz);
    gnarled_tube(
        m,
        &[V::new(sx, sy - 0.22, sz), V::new(sx, sy + 0.12, sz), V::new(sx, sy + 0.44, sz)],
        &[0.54, 0.44, 0.38],
        &[0.25, 0.72, 0.96],
        10,
        bark_dark,
        MAT_BARK,
    );
}

/// Zone 6a: SW Dry Stone-Arch Cove — multi-boulder corbeled coastal grotto opening SE toward the creek!
fn sw_cove_arch(m: &mut Triangles, rng: &mut Rng) {
    let (cx, cz) = SW_COVE_CENTER;
    let cy = terrain(cx, cz);
    let stone_a = rgb(0x7c8888);
    let stone_b = rgb(0x949e98);
    let dark = rgb(0x5b6668);

    // 10 organically interlocking rounded mossy river boulders forming a deep natural grotto!
    sculpted_boulder(m, V::new(cx - 1.38, cy + 0.48, cz - 0.25), 0.72, 0.68, 0.68, 0.3, stone_a, 1.0);
    sculpted_boulder(m, V::new(cx - 1.25, cy + 1.15, cz - 0.58), 0.68, 0.58, 0.64, 0.9, stone_b, 2.0);
    sculpted_boulder(m, V::new(cx + 0.72, cy + 0.46, cz - 1.18), 0.68, 0.64, 0.62, -0.4, stone_b, 3.0);
    sculpted_boulder(m, V::new(cx + 0.42, cy + 1.12, cz - 1.28), 0.66, 0.55, 0.58, 0.6, stone_a, 4.0);
    // Solid shadowed back grotto rock wall
    sculpted_boulder(m, V::new(cx - 1.05, cy + 0.65, cz - 1.48), 0.98, 0.88, 0.78, 0.2, dark, 5.0);
    sculpted_boulder(m, V::new(cx - 0.18, cy + 0.62, cz - 1.72), 0.88, 0.82, 0.72, -0.5, dark, 6.0);
    // Corbeled overhanging mossy roof capstones
    sculpted_boulder(m, V::new(cx - 0.42, cy + 1.56, cz - 0.96), 1.38, 0.48, 0.98, 0.35, stone_b, 7.0);
    sculpted_boulder(m, V::new(cx - 0.88, cy + 1.36, cz - 1.22), 0.92, 0.44, 0.82, -0.2, stone_a, 8.0);
    // Low mossy accent rocks & coastal ferns flanking the grotto mouth
    sculpted_boulder(m, V::new(cx - 1.65, cy + 0.18, cz + 0.48), 0.42, 0.28, 0.36, 0.8, stone_a, 9.0);
    sculpted_boulder(m, V::new(cx + 1.28, cy + 0.16, cz - 0.75), 0.38, 0.24, 0.34, -0.7, stone_b, 10.0);
    fern_rosette(m, V::new(cx - 1.55, terrain(cx - 1.55, cz + 0.95), cz + 0.95), 0.95, rng);
    fern_rosette(m, V::new(cx + 1.15, terrain(cx + 1.15, cz - 0.25), cz - 0.25), 0.88, rng);

    // Carved beveled mossy shrine pedestal cradling the glowing Pierced Resonant River Stone!
    beveled_flagstone(m, V::new(cx, cy, cz), 0.56, 0.52, 0.16, -0.08, 0.3, dark.lerp(stone_a, 0.45), 11.0);
}

/// Zone 6b + Hidden A + Hidden D: Twin Resonant Standing Pillars, Ancient Relief Alcove, & Wind-Whistle Rock!
fn cliff_landmarks(m: &mut Triangles, rng: &mut Rng, use_tripo_props: bool) {
    let stone_a = rgb(0x889290);
    let stone_b = rgb(0xa0a79e);
    let stone_dark = rgb(0x626d70);

    if !use_tripo_props {
        // 1. Twin Tall Carved Resonant Standing Pillars flanking the socket altar at RESONANCE_PILLAR_POS.
        let (px, pz) = RESONANCE_PILLAR_POS;
        let py = terrain(px, pz);
        carved_monolith(m, V::new(px - 0.84, py, pz + 0.42), 0.34, 0.28, 1.92, 0.06, -0.04, 0.45, stone_a, 1.5);
        carved_monolith(m, V::new(px + 0.80, py, pz - 0.44), 0.36, 0.29, 2.08, -0.05, 0.05, -0.35, stone_b, 2.8);
        beveled_flagstone(m, V::new(px, py, pz), 0.48, 0.46, 0.20, -0.08, 0.2, stone_dark, 3.3);
        fern_rosette(m, V::new(px - 1.18, terrain(px - 1.18, pz + 0.65), pz + 0.65), 0.85, rng);

        // 2. Hidden Branch A: Deep sculpted Ancient Spring Relief Alcove at RELIEF_ALCOVE_POS.
        let (ax, az) = RELIEF_ALCOVE_POS;
        let ay = terrain(ax, az);
        carved_monolith(m, V::new(ax - 0.92, ay, az - 0.22), 0.46, 0.40, 1.54, 0.04, 0.0, 0.2, stone_dark, 4.1);
        carved_monolith(m, V::new(ax + 0.92, ay, az + 0.20), 0.46, 0.40, 1.54, -0.04, 0.0, -0.2, stone_a, 5.2);
        sculpted_boulder(m, V::new(ax, ay + 0.72, az - 0.62), 1.05, 0.82, 0.46, 0.15, stone_b, 6.3);
        sculpted_boulder(m, V::new(ax, ay + 1.56, az - 0.16), 1.24, 0.36, 0.68, 0.08, stone_a, 7.4);
    }

    // 3. Hidden Branch D: Leeward Pierced Wind-Whistle Rock fin on the cliff spur WIND_WHISTLE_POS.
    let (wx, wz) = WIND_WHISTLE_POS;
    let wy = terrain(wx, wz);
    carved_monolith(m, V::new(wx - 0.26, wy, wz + 0.12), 0.20, 0.17, 1.05, 0.06, -0.03, 0.3, stone_b, 8.1);
    carved_monolith(m, V::new(wx + 0.26, wy, wz - 0.12), 0.19, 0.17, 1.00, -0.06, 0.03, -0.3, stone_a, 9.2);
    sculpted_boulder(m, V::new(wx, wy + 1.02, wz), 0.46, 0.22, 0.24, 0.42, stone_b, 10.3);
}

/// Natural perimeter ancient woods & mossy ridge framing key bends of the 160m × 110m winding valley.
fn perimeter_woods(m: &mut Triangles, rng: &mut Rng, use_tripo_props: bool) {
    if use_tripo_props {
        return;
    }
    let stone = rgb(0x7c8684);
    for &(tx, tz, r, h) in &[
        (64.0_f32, 46.0_f32, 0.68_f32, 4.8_f32),
        (46.0, 22.0, 0.64, 4.6),
        (28.0, 23.0, 0.62, 4.5),
        (2.0, 21.0, 0.66, 4.7),
        (-24.0, 24.0, 0.68, 4.9),
        (-6.0, 1.5, 0.60, 4.4),
        (14.0, 9.5, 0.64, 4.6),
        (34.0, -10.5, 0.66, 4.8),
        (10.0, -24.5, 0.68, 4.9),
        (-22.0, -32.0, 0.62, 4.5),
        (-46.0, -36.0, 0.66, 4.8),
        (-20.0, -51.5, 0.70, 5.1),
        (10.0, -58.0, 0.66, 4.8),
    ] {
        botw_tree(m, rng, tx, tz, r, h);
    }
    for &(bx, bz, rx, ry) in &[
        (61.5_f32, 39.0_f32, 1.15_f32, 0.85_f32),
        (33.0, 35.5, 1.10, 0.80),
        (-13.5, 29.0, 1.15, 0.88),
        (23.5, -18.5, 1.10, 0.82),
        (-28.0, -17.5, 1.20, 0.90),
        (-8.0, -52.5, 1.18, 0.88),
    ] {
        sculpted_boulder(m, V::new(bx, terrain(bx, bz) + ry * 0.45, bz), rx, ry, rx * 0.82, bx * 0.5, stone, bx + bz);
    }
}

/// Hollowed mossy fallen cedar log trough pouring out of the Zone 8 high cliff spring toward the still waterwheel.
fn log_trough(m: &mut Triangles, use_tripo_props: bool) {
    let start = V::new(UPPER_POOL_X - 0.5, UPPER_WATER_LEVEL + 0.04, UPPER_POOL_Z + 2.1);
    let end = V::new(WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.35, WHEEL_PLUNGE.1);
    let dir = (end - start).normalize();
    let side = V::new(-dir.z, 0., dir.x).normalize();
    let up = V::new(0., 1., 0.);
    if !use_tripo_props {
        let bark = rgb(0x6e4b31);
        let inner_wood = rgb(0xa37c54);

        let profile: [(f32, f32); 7] = [
            (-0.29, 0.12), (-0.31, -0.09), (-0.15, -0.18), (0.15, -0.18),
            (0.31, -0.09), (0.29, 0.12), (0.20, 0.13),
        ];
        let inner_profile: [(f32, f32); 5] = [
            (-0.21, 0.13), (-0.18, -0.03), (0.0, -0.06), (0.18, -0.03), (0.21, 0.13),
        ];
        let segs = 14usize;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let p0 = start.lerp(end, t0);
            let p1 = start.lerp(end, t1);
            let pt = |base: V, (u, v): (f32, f32)| base + side * u + up * v;
            for k in 0..5 {
                let n0 = (side * profile[k].0 + up * profile[k].1).normalize();
                let n1 = (side * profile[k + 1].0 + up * profile[k + 1].1).normalize();
                lit_quad(
                    m,
                    [pt(p0, profile[k]), pt(p0, profile[k + 1]), pt(p1, profile[k + 1]), pt(p1, profile[k])],
                    [n0, n1, n1, n0],
                    bark,
                    [0.85, 0.85, 0.85, 0.85],
                    MAT_BARK,
                );
            }
            lit_quad(
                m,
                [pt(p0, profile[0]), pt(p0, inner_profile[0]), pt(p1, inner_profile[0]), pt(p1, profile[0])],
                [up, up, up, up],
                bark,
                [0.95, 0.95, 0.95, 0.95],
                MAT_BARK,
            );
            lit_quad(
                m,
                [pt(p0, inner_profile[4]), pt(p0, profile[5]), pt(p1, profile[5]), pt(p1, inner_profile[4])],
                [up, up, up, up],
                bark,
                [0.95, 0.95, 0.95, 0.95],
                MAT_BARK,
            );
            for k in 0..4 {
                lit_quad(
                    m,
                    [pt(p0, inner_profile[k]), pt(p0, inner_profile[k + 1]), pt(p1, inner_profile[k + 1]), pt(p1, inner_profile[k])],
                    [up, up, up, up],
                    inner_wood,
                    [0.72, 0.72, 0.72, 0.72],
                    MAT_BARK,
                );
            }
        }
        // Weathered driftwood support posts holding the waterwheel axle (replaced by Tripo `27_wooden_waterwheel_mill` stand)
        for offset in [-0.36_f32, 0.36] {
            let post_base = V::new(WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.72, WHEEL_PLUNGE.1) + side * offset;
            gnarled_tube(
                m,
                &[post_base, post_base + V::new(0., 0.62, 0.)],
                &[0.085, 0.068],
                &[0.45, 0.90],
                7,
                rgb(0x553b27),
                MAT_BARK,
            );
        }
    }
}

/// Sculpted paving stepping stone or rounded creek/rim boulder with BotW weathered stone grain & smooth bevels!
fn rock(m: &mut Triangles, stone: &Stone) {
    let ring = stone.ring.map(|[x, y, z]| V::new(x, y, z));
    let up = V::new(0., stone.height, 0.);
    let cap = |v: V| up + V::new(v.x, 0., v.z) * 0.74;
    let c = if stone.paving {
        rgb(0xaba99a).lerp(rgb(0xd8cbb2), stone.shade)
    } else {
        rgb(0x748288).lerp(rgb(0xb4b8aa), stone.shade)
    };
    let n_up = V::new(0., 1., 0.);
    for i in 0..ring.len() {
        let j = (i + 1) % ring.len();
        let a = ring[i];
        let b = ring[j];
        let na = V::new(a.x / stone.size[0].max(0.1), 0.42, a.z / stone.size[1].max(0.1)).normalize();
        let nb = V::new(b.x / stone.size[0].max(0.1), 0.42, b.z / stone.size[1].max(0.1)).normalize();
        let sa = V::new(na.x, 0.12, na.z).normalize();
        let sb = V::new(nb.x, 0.12, nb.z).normalize();
        lit_quad(m, [a, b, cap(b), cap(a)], [sa, sb, nb, na], c, [0.76, 0.76, 0.96, 0.96], MAT_STONE);
        lit_quad(m, [a, b, b - up * 2., a - up * 2.], [sa, sb, sb, sa], c, [0.72, 0.72, 0.28, 0.28], MAT_STONE);
        lit_tri(m, [up + V::new(0., 0.012, 0.), cap(a), cap(b)], [n_up, na, nb], c, [1.0, 0.96, 0.96], MAT_STONE);
    }
}

pub(super) fn build_props(m: &mut Triangles, rng: &mut Rng, use_tripo_props: bool) {
    let map = scene();
    if !use_tripo_props {
        m.place(map.gate, map.gate_base(), gate);
        for lamp in map.lamps {
            m.place(lamp, terrain(lamp.x, lamp.z), |m| lantern(m, V::ZERO));
        }
        still_ring(m, rng);
        sw_cove_arch(m, rng);
    }
    for stone in &map.stones {
        if use_tripo_props && stone.paving {
            continue;
        }
        m.place(stone.pose, stone.top - stone.height, |m| rock(m, stone));
    }
    root_forest(m, rng, use_tripo_props);
    cliff_landmarks(m, rng, use_tripo_props);
    perimeter_woods(m, rng, use_tripo_props);
    log_trough(m, use_tripo_props);
}

pub(super) fn build_lily_pads(m: &mut Triangles, rng: &mut Rng) {
    let basins: &[((f32, f32), (f32, f32), f32, u8)] = &[
        ((-22.0, 9.0), (-9.0, 20.0), WATER_LEVEL, 1),
        ((14.0, -3.5), (25.5, 4.5), Z4_WATER_LEVEL, 2),
        ((-21.5, -9.5), (-13.5, -3.0), B4_WATER_LEVEL, 3),
    ];
    for &(lo, hi, wl, tier) in basins {
        for _ in 0..16 {
            let x = rng.range(lo.0, hi.0);
            let z = rng.range(lo.1, hi.1);
            if water_tier_at(x, z) != tier {
                continue;
            }
            let radius = rng.range(0.16, 0.34);
            let a = rng.next() * TAU;
            let p = V::new(x, wl + 0.028, z);
            let c = rgb(0x5ca751).lerp(rgb(0xbcdd5a), rng.next());
            let rim = |i| {
                let (s, b) = (a + i as f32 * TAU / 16.).sin_cos();
                p + V::new(s, 0.096, b) * radius
            };
            for i in 0..15 {
                for v in [p, rim(i), rim(i + 1)] {
                    m.lit(v, V::new(0., 1., 0.), tint(c, 0.95 + 0.05 * (i % 2) as f32), [-1., 0.]);
                }
            }
        }
    }
}
