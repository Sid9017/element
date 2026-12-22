use super::{
    encounters::{BRITTLE_POD_POS, MUSHROOMS, PEBBLE_POS},
    gpu::{Material, Mesh, Triangles},
    physics::{Environment, DX, N},
    scene::{
        b4_cove_sdf, corridor_clearance, path_center, scene, smooth, standing_stone_pos, terrain, upper_pool_sdf,
        water_level_at, water_tier_at, z3_creek_sdf, z4_river_sdf, Rng, Stone, B4_WATER_LEVEL, GRID, GRID_X, GRID_Z,
        HIDDEN_SPIRAL_POS, LAMP_BASE, LANTERN_POS, POST, RELIEF_ALCOVE_POS, RESONANCE_PILLAR_POS, RING_ANGLE_OFFSET,
        RING_CENTER, RING_RADIUS, ROOT_HOLLOW_POS, SW_COVE_CENTER, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL,
        WATER_LEVEL, WHEEL_PLUNGE, WIND_WHISTLE_POS, Z4_WATER_LEVEL,
    },
    sim::{Hero, SCALE},
};
use raylib_sys::{Color, Vector3 as V};
use std::f32::consts::TAU;

#[path = "shrine.rs"]
mod shrine;

pub struct Garden {
    ground: Mesh,
    props: Mesh,
    meadow: Vec<(f32, f32, Mesh)>,
    light: Material,
}

pub fn rgb(hex: u32) -> Color {
    Color::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

pub fn tint(c: Color, light: f32) -> Color {
    Color::new(
        (c.r as f32 * light) as u8,
        (c.g as f32 * light) as u8,
        (c.b as f32 * light) as u8,
        c.a,
    )
}

fn noise(x: f32, z: f32) -> f32 {
    let (u, v) = (x.floor(), z.floor());
    let seed = |i: f32, j: f32| {
        let mut k = ((i as i32 as u32).wrapping_mul(374761393)) ^ (j as i32 as u32).wrapping_mul(668265263);
        k = (k ^ (k >> 13)).wrapping_mul(1274126177);
        ((k ^ (k >> 16)) >> 8) as f32 / 16777216.
    };
    let a = smooth(0., 1., x - u);
    let b = smooth(0., 1., z - v);
    let row = |j| seed(u, j) * (1. - a) + seed(u + 1., j) * a;
    row(v) * (1. - b) + row(v + 1.) * b
}

fn path(x: f32, z: f32) -> f32 {
    let (u, v) = scene().gate.local(x, z);
    let d = (u - path_center(v)).abs() + 0.22 * noise(x * 1.8, z * 2.1);
    (1. - smooth(0.55, 1.10, d)) * (1. - smooth(2.8, 5.0, v)) * smooth(-5.0, -2.2, v)
}

fn slope(x: f32, z: f32) -> f32 {
    (terrain(x + 0.2, z) - terrain(x - 0.2, z)).hypot(terrain(x, z + 0.2) - terrain(x, z - 0.2)) * 2.5
}

fn lawn(x: f32, z: f32) -> (Color, Color, f32) {
    let patch = noise(x * 0.24 + 27., z * 0.28 + 5.) * 0.6 + noise(x * 0.75, z * 0.85) * 0.4;
    let tuft = noise(x * 2.1, z * 2.4);
    let dry = (patch + tuft * 0.15 - 0.08).clamp(0., 1.);
    // Balanced luminous spring matte gouache emerald meadow (soft harmonious contrast!)
    let mut root = rgb(0x2b8236).lerp(rgb(0x57a638), dry);
    let tip = rgb(0x4cb03a).lerp(rgb(0x98cf46), smooth(0.20, 0.94, dry));
    let dirt = path(x, z);
    root = root.lerp(rgb(0xc89d56), dirt);
    (
        root,
        tip,
        (1. - 0.82 * dirt) * (0.78 + 0.40 * tuft + 0.16 * patch),
    )
}

fn emit_water_patch(
    mesh: &mut Triangles,
    x_range: (f32, f32),
    z_range: (f32, f32),
    step: f32,
    wl: f32,
    tier: u8,
    inside: impl Fn(f32, f32) -> bool,
) {
    let map = scene();
    let nx = ((x_range.1 - x_range.0) / step).ceil() as i32;
    let nz = ((z_range.1 - z_range.0) / step).ceil() as i32;
    for j in 0..nz {
        let z = z_range.0 + j as f32 * step;
        for i in 0..nx {
            let x = x_range.0 + i as f32 * step;
            if !inside(x + step * 0.5, z + step * 0.5) {
                continue;
            }
            let water = |wx: f32, wz: f32| {
                let d = map.water_edge_dist(wx, wz, tier);
                (V::new(wx, wl, wz), [0., 1. + d])
            };
            let a = water(x, z);
            let b = water(x + step, z);
            let c = water(x, z + step);
            let d = water(x + step, z + step);
            for (p, uv) in [a, b, c, b, c, d] {
                mesh.lit(p, V::new(0., 1., 0.), Color::WHITE, uv);
            }
        }
    }
}

fn ground(mesh: &mut Triangles) {
    let map = scene();
    // 1. Multi-tier water surfaces across Z3 creek, Z4 seesaw river, B4 shy cove & Z8 high cliff spring.
    emit_water_patch(mesh, (-26.0, -5.0), (7.0, 22.5), 0.45, WATER_LEVEL, 1, |x, z| z3_creek_sdf(x, z) < 0.35);
    emit_water_patch(mesh, (13.0, 27.5), (-5.5, 5.5), 0.45, Z4_WATER_LEVEL, 2, |x, z| z4_river_sdf(x, z) < 0.35);
    emit_water_patch(mesh, (-23.0, -12.0), (-11.0, -1.5), 0.45, B4_WATER_LEVEL, 3, |x, z| b4_cove_sdf(x, z) < 0.35);
    emit_water_patch(
        mesh,
        (UPPER_POOL_X - 3.6, UPPER_POOL_X + 3.6),
        (UPPER_POOL_Z - 3.0, UPPER_POOL_Z + 3.0),
        0.35,
        UPPER_WATER_LEVEL,
        4,
        |x, z| upper_pool_sdf(x, z) < 0.16,
    );

    // 2. Stone Still Ring central Morning-Dew Basin.
    {
        let (cx, cz) = RING_CENTER;
        let wy = map.terrain(cx, cz) + 0.072;
        let r_max = 0.56_f32;
        const SEGS: usize = 24;
        const RINGS: usize = 3;
        let pt = |r: f32, s: usize| {
            let a = s as f32 * TAU / SEGS as f32;
            let wx = cx + a.cos() * r;
            let wz = cz + a.sin() * r;
            let edge_d = (r_max - r).max(0.01);
            (V::new(wx, wy, wz), [0., 1. + edge_d])
        };
        let center = (V::new(cx, wy, cz), [0., 1. + r_max]);
        let r0 = r_max / RINGS as f32;
        for s in 0..SEGS {
            let a = pt(r0, s);
            let b = pt(r0, (s + 1) % SEGS);
            for (p, uv) in [center, a, b] {
                mesh.lit(p, V::new(0., 1., 0.), Color::WHITE, uv);
            }
        }
        for ring in 1..RINGS {
            let ri = r_max * ring as f32 / RINGS as f32;
            let ro = r_max * (ring + 1) as f32 / RINGS as f32;
            for s in 0..SEGS {
                let s1 = (s + 1) % SEGS;
                let a = pt(ri, s);
                let b = pt(ri, s1);
                let c = pt(ro, s);
                let d = pt(ro, s1);
                for (p, uv) in [a, b, c, b, c, d] {
                    mesh.lit(p, V::new(0., 1., 0.), Color::WHITE, uv);
                }
            }
        }
    }

    // 3. Smooth painterly rocky canyon & meadow terrain mesh with true surface normals!
    let sample = |i: i32, j: i32| {
        let (x, z) = (i as f32 * GRID, j as f32 * GRID);
        let h = map.vertex(i, j);
        let mut color = lawn(x, z).0;
        let gx = (terrain(x + 0.35, z) - terrain(x - 0.35, z)) / 0.70;
        let gz = (terrain(x, z + 0.35) - terrain(x, z - 0.35)) / 0.70;
        let len = (gx * gx + 1.0 + gz * gz).sqrt();
        let normal = V::new(-gx / len, 1.0 / len, -gz / len);
        let steep = gx.hypot(gz);
        if steep > 0.48 {
            let strata = noise(x * 0.95 + z * 0.75, h * 2.1);
            // Warm striated earth & mossy stone canyon cliff (matches gouache concept renders)
            let earth_rock = rgb(0x6d5642).lerp(rgb(0x9a8468), strata);
            color = color.lerp(earth_rock, smooth(0.48, 1.32, steep));
        }
        (V::new(x, h, z), normal, color)
    };
    let row = |j| (GRID_X.start..=GRID_X.end).map(|i| sample(i, j)).collect::<Vec<_>>();
    let mut previous = row(GRID_Z.start);
    for j in GRID_Z {
        let next = row(j + 1);
        for i in 0..GRID_X.len() {
            let (a, b, c, d) = (previous[i], previous[i + 1], next[i], next[i + 1]);
            for (p, n, c) in [a, b, c, b, c, d] {
                mesh.lit(p, n, c, [0., -0.01]);
            }
        }
        previous = next;
    }
}

/// Option 7 lush dense tall meadow emerald grass tuft (0.34..0.60 m tall, natural upright radial splay).
fn grass(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32, edge_scale: f32) {
    let (root, tip, lush) = lawn(x, z);
    let length = rng.range(0.32, 0.58) * lush * edge_scale;
    let tilt_x = rng.range(-0.14, 0.14);
    let tilt_z = rng.range(-0.14, 0.14);
    let tinting = rng.range(0.92, 1.06);
    for _ in 0..4 {
        let dx = rng.range(-0.14, 0.14);
        let dz = rng.range(-0.13, 0.13);
        let foot = V::new(x + dx, terrain(x + dx, z + dz) - 0.020, z + dz);
        let h = length * rng.range(0.72, 1.18);
        let width = rng.range(0.042, 0.068) * lush.clamp(0.72, 1.15);
        let (s, c) = rng.range(-1.35, 1.35).sin_cos();
        let cross = V::new(c * width, 0., s * width);
        let lean = V::new(dx * 1.15 + h * tilt_x, 0., dz * 1.15 + h * tilt_z);
        // Tight root-to-terrain color match so zero bare seams show between blades and ground
        let base = tint(root, tinting * 0.94);
        let end = tint(tip, tinting * rng.range(0.94, 1.08));
        let joint = |t: f32, side: f32| {
            let p = foot + V::new(0., h * t, 0.) + lean * t * t + cross * (1. - t * t) * side;
            (p, base.lerp(end, t), t)
        };
        let (a, b) = (joint(0., -1.), joint(0., 1.));
        let (c, d) = (joint(0.46, -1.), joint(0.46, 1.));
        let g = joint(1., 0.);
        for (p, c, t) in [a, b, c, c, b, d, c, d, g] {
            mesh.stem(p, c, foot, t);
        }
    }
}

/// Option 2 tall arching Silvergrass / Susuki reed spray (0.68..1.04 m tall with slender feathery
/// multi-frond warm-wheat & champagne-silver plumes — never chunky opaque rectangles!).
fn pampas(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32) {
    let (root, _, lush) = lawn(x, z);
    let stalk_count = if rng.next() < 0.35 { 2 } else { 1 };

    // 2 slender arching olive-emerald reed leaves framing the tuft base
    for _ in 0..2 {
        let dx = rng.range(-0.10, 0.10);
        let dz = rng.range(-0.10, 0.10);
        let foot = V::new(x + dx, terrain(x + dx, z + dz) - 0.020, z + dz);
        let h = rng.range(0.48, 0.72) * lush.clamp(0.80, 1.12);
        let width = rng.range(0.024, 0.036);
        let (s, c) = rng.range(-1.4, 1.4).sin_cos();
        let cross = V::new(c * width, 0., s * width);
        let lean = V::new(
            dx * 1.7 + h * rng.range(-0.16, 0.16),
            0.,
            dz * 1.7 + h * rng.range(-0.16, 0.16),
        );
        let base = tint(root, 0.90);
        let end = rgb(0x7daa4c).lerp(rgb(0xb4b86a), rng.next());
        let joint = |t: f32, side: f32| {
            let arch_y = h * (t - 0.18 * t * t * t);
            let p = foot + V::new(0., arch_y, 0.) + lean * (t * t) + cross * (1.0 - t * t) * side;
            (p, base.lerp(end, t), t)
        };
        let (a, b) = (joint(0., -1.), joint(0., 1.));
        let (c, d) = (joint(0.48, -1.), joint(0.48, 1.));
        let g = joint(1., 0.);
        for (p, col, t) in [a, b, c, c, b, d, c, d, g] {
            mesh.stem(p, col, foot, t);
        }
    }

    // 1..2 tall slender arching silvergrass stalks with multi-frond feathery wheat-silver plumes
    for _ in 0..stalk_count {
        let dx = rng.range(-0.11, 0.11);
        let dz = rng.range(-0.11, 0.11);
        let foot = V::new(x + dx, terrain(x + dx, z + dz) - 0.024, z + dz);
        let h = rng.range(0.68, 1.02) * lush.clamp(0.84, 1.10);
        // Natural 360° organic arching direction at rest; wind gusts bend all plumes together dynamically!
        let arch_ang = rng.range(0.0, TAU);
        let arch_dir = V::new(arch_ang.cos(), 0.0, arch_ang.sin());
        let arch_reach = h * rng.range(0.18, 0.36);
        let spine = |t: f32| -> V {
            let y = h * (t * 1.12 - 0.20 * t * t * t);
            let bend = arch_reach * (t * t * 0.80 + t * t * t * 0.20);
            foot + V::new(arch_dir.x * bend, y, arch_dir.z * bend)
        };

        let stem_base = rgb(0x3a7632).lerp(root, 0.45);
        let stem_top = rgb(0x8ea45c);
        // Warm silky champagne-wheat palette (matches `grass_02_silver_pampas`, zero blown-out white!)
        let plume_base = rgb(0xb8b278);
        let plume_mid = rgb(0xdfd6aa);
        let plume_tip = rgb(0xf2ebd0);

        let horiz_side = V::new(-arch_dir.z, 0.0, arch_dir.x);
        let up_dir = V::new(0.0, 1.0, 0.0);

        // Slender curved lower culm (t = 0.0 -> 0.58)
        let stem_side = horiz_side * 0.011;
        let s0 = spine(0.0);
        let s1 = spine(0.32);
        let s2 = spine(0.58);
        let stem_mid = stem_base.lerp(stem_top, 0.55);
        for (p, col, fl) in [
            (s0 - stem_side, stem_base, 0.0),
            (s0 + stem_side, stem_base, 0.0),
            (s1 - stem_side * 0.85, stem_mid, 0.32),
            (s1 - stem_side * 0.85, stem_mid, 0.32),
            (s0 + stem_side, stem_base, 0.0),
            (s1 + stem_side * 0.85, stem_mid, 0.32),
            (s1 - stem_side * 0.85, stem_mid, 0.32),
            (s1 + stem_side * 0.85, stem_mid, 0.32),
            (s2 - stem_side * 0.65, stem_top, 0.58),
            (s2 - stem_side * 0.65, stem_top, 0.58),
            (s1 + stem_side * 0.85, stem_mid, 0.32),
            (s2 + stem_side * 0.65, stem_top, 0.58),
        ] {
            mesh.pampas(p, col, foot, fl);
        }

        // Delicate central feathery plume spine (slender 0.022m tapered wisp, NOT a chunky paddle!)
        let c_axis = (horiz_side * 0.72 + up_dir * 0.69).normalize();
        let c_w = rng.range(0.019, 0.026);
        let c_pt = |u: f32, side: f32| {
            let t = 0.50 + u * 0.50;
            let prof = (u * std::f32::consts::PI).sin().powf(0.85) * (1.0 - 0.35 * u);
            let col = if u < 0.45 {
                plume_base.lerp(plume_mid, u / 0.45)
            } else {
                plume_mid.lerp(plume_tip, (u - 0.45) / 0.55)
            };
            (spine(t) + c_axis * (c_w * prof * side), col, t)
        };
        let cp0 = c_pt(0.0, 0.0);
        let (cp1l, cp1r) = (c_pt(0.38, -1.0), c_pt(0.38, 1.0));
        let (cp2l, cp2r) = (c_pt(0.72, -1.0), c_pt(0.72, 1.0));
        let cp3 = c_pt(1.0, 0.0);
        for (p, col, fl) in [
            cp0, cp1l, cp1r,
            cp1l, cp2l, cp1r,
            cp1r, cp2l, cp2r,
            cp2l, cp3, cp2r,
        ] {
            mesh.pampas(p, col, foot, fl);
        }

        // 5 graceful ultra-slender feathery side fronds fanning off the arching stem like real susuki grass!
        for f_idx in 0..5 {
            let frac = f_idx as f32 / 4.0;
            let t_root = 0.52 + frac * 0.34;
            let side_sign = if f_idx % 2 == 0 { 1.0 } else { -1.0 };
            let root_p = spine(t_root);
            let frond_len = rng.range(0.16, 0.27) * (1.0 - 0.32 * frac);
            let frond_w = rng.range(0.010, 0.015);
            // Fan gently outward + droop gracefully along the wind arc
            let dir_f = (arch_dir * 0.78
                + horiz_side * (side_sign * rng.range(0.28, 0.52))
                + up_dir * rng.range(0.26, 0.54))
            .normalize();
            let droop = V::new(arch_dir.x * 0.08, -0.065, arch_dir.z * 0.08);
            let f_cross = dir_f.cross(up_dir);
            let f_side = if f_cross.length() > 0.05 {
                f_cross.normalize() * frond_w
            } else {
                horiz_side * frond_w
            };
            let p_mid = root_p + dir_f * (frond_len * 0.52) + droop * 0.30;
            let p_tip = root_p + dir_f * frond_len + droop;
            let c_root = plume_base.lerp(plume_mid, frac * 0.65);
            let c_mid = plume_mid.lerp(plume_tip, 0.40 + frac * 0.35);
            let c_tip = plume_tip;
            let t_mid = (t_root + 0.14).min(0.96);
            let t_tip = (t_root + 0.26).min(1.0);
            for (p, col, fl) in [
                (root_p - f_side * 0.45, c_root, t_root),
                (root_p + f_side * 0.45, c_root, t_root),
                (p_mid - f_side, c_mid, t_mid),
                (p_mid - f_side, c_mid, t_mid),
                (root_p + f_side * 0.45, c_root, t_root),
                (p_mid + f_side, c_mid, t_mid),
                (p_mid - f_side, c_mid, t_mid),
                (p_mid + f_side, c_mid, t_mid),
                (p_tip, c_tip, t_tip),
            ] {
                mesh.pampas(p, col, foot, fl);
            }
        }
    }
}

fn flower(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32, petal: Color) {
    let root = V::new(x, terrain(x, z), z);
    let center = root + V::new(rng.range(-0.14, 0.14), rng.range(0.42, 0.62), 0.);
    let size = rng.range(0.032, 0.062);
    if path(x, z) > 0.2 || slope(x, z) > 0.65 || water_level_at(x, z).is_some() {
        rng.next();
        return;
    }
    let mut vertex = |p, c, w| mesh.blossom(p, c, root, w);
    vertex(root, rgb(0x296945), 0.);
    vertex(root + V::new(0.022, 0., 0.), rgb(0x296945), 0.);
    vertex(center, rgb(0x82ac44), 1.);
    let a = rng.next() * TAU;
    for i in 0..5 {
        let (s, c) = (a + i as f32 * TAU / 5.).sin_cos();
        let end = center + V::new(s, 0.27 - c * 0.42, c * 0.86) * size;
        let w = V::new(c, s * 0.42, -s * 0.86) * size * 0.43;
        let mid = center.lerp(end, 0.62);
        let a = end + w * 0.64;
        let b = end - w * 0.64;
        for p in [center, mid + w, a, center, a, b, center, b, mid - w] {
            vertex(p, if p == center { rgb(0xffd259) } else { petal }, 1.);
        }
    }
}

const TILE: f32 = 6.0;
impl Garden {
    pub fn new(use_tripo_props: bool) -> Self {
        let mut rng = Rng(178920);
        let mut scenery = Triangles::default();
        ground(&mut scenery);
        if !use_tripo_props {
            shrine::build_lily_pads(&mut scenery, &mut Rng(175));
        }
        let mut props_tri = Triangles::default();
        shrine::build_props(&mut props_tri, &mut Rng(83417), use_tripo_props);
        let mut meadow = Vec::new();

        // Populate grass & wildflowers strictly on walkable winding corridor & branch tiles (fast startup + 60 FPS!).
        for i in -13..14 {
            for j in -10..9 {
                let x0 = i as f32 * TILE;
                let z0 = j as f32 * TILE;
                let cx = x0 + TILE * 0.5;
                let cz = z0 + TILE * 0.5;
                if corridor_clearance(cx, cz) > TILE * 0.85 {
                    continue;
                }
                let mut patch = Triangles::default();
                // 1. Option 7 Dense Tall Emerald Meadow Carpet (~2.3x tufts × 2x taller blades = lush continuous sea!)
                for _ in 0..760 {
                    let x = x0 + rng.next() * TILE;
                    let z = z0 + rng.next() * TILE;
                    let clr = corridor_clearance(x, z);
                    let organic = (noise(x * 1.2, z * 1.2) - 0.5) * 0.48;
                    if clr + organic * 0.42 > 0.65 || water_level_at(x, z).is_some() {
                        continue;
                    }
                    let edge_scale = 1.0 - 0.48 * smooth(0.05, 0.68, clr + organic * 0.35);
                    let in_still_ring = (x - RING_CENTER.0).hypot(z - RING_CENTER.1) < 2.15 + organic;
                    let near_landmark = (x - RESONANCE_PILLAR_POS.0).hypot(z - RESONANCE_PILLAR_POS.1) < 1.35
                        || (x - ROOT_HOLLOW_POS.0).hypot(z - ROOT_HOLLOW_POS.1) < 1.25
                        || (x - RELIEF_ALCOVE_POS.0).hypot(z - RELIEF_ALCOVE_POS.1) < 1.25
                        || (x - SW_COVE_CENTER.0).hypot(z - SW_COVE_CENTER.1) < 2.2
                        || (x - HIDDEN_SPIRAL_POS.0).hypot(z - HIDDEN_SPIRAL_POS.1) < 0.8
                        || LANTERN_POS.iter().any(|&(lx, lz)| (x - lx).hypot(z - lz) < 0.52)
                        || PEBBLE_POS.iter().any(|&(px, pz)| (x - px).hypot(z - pz) < 0.56)
                        || MUSHROOMS.iter().any(|&(mx, mz)| (x - mx).hypot(z - mz) < 0.62);
                    if !in_still_ring
                        && !near_landmark
                        && path(x, z) < rng.range(0.16, 0.88)
                        && slope(x, z) < 0.72
                        && scene().floor(x, z) < terrain(x, z) + 0.02
                    {
                        grass(&mut patch, &mut rng, x, z, edge_scale);
                    }
                }
                // 2. Option 2 Tall Swaying Silvergrass / Susuki Plumes in poetic localized wind drifts (~28% coverage
                //    so Option 7 emerald cel wind-highlight ribbons shine across open meadow while silver drifts frame paths!)
                for _ in 0..105 {
                    let x = x0 + rng.next() * TILE;
                    let z = z0 + rng.next() * TILE;
                    let clr = corridor_clearance(x, z);
                    let organic = (noise(x * 1.1, z * 1.1) - 0.5) * 0.55;
                    if clr + organic * 0.4 > 0.35 || water_level_at(x, z).is_some() {
                        continue;
                    }
                    let p_val = path(x, z);
                    if p_val > 0.40 || slope(x, z) > 0.58 || scene().floor(x, z) >= terrain(x, z) + 0.02 {
                        continue;
                    }
                    // Natural clustered reed drifts + lush framing along trail shoulders
                    let swath = noise(x * 0.19 + 11.3, z * 0.21 - 7.1) * 0.68
                        + noise(x * 0.52 - 3.2, z * 0.55 + 4.8) * 0.32;
                    let trail_edge = if p_val > 0.08 && p_val < 0.38 { 0.16 } else { 0.0 };
                    if swath + trail_edge < 0.56 {
                        continue;
                    }
                    let in_still_ring = (x - RING_CENTER.0).hypot(z - RING_CENTER.1) < 2.85 + organic;
                    let near_landmark = (x - RESONANCE_PILLAR_POS.0).hypot(z - RESONANCE_PILLAR_POS.1) < 1.80
                        || (x - ROOT_HOLLOW_POS.0).hypot(z - ROOT_HOLLOW_POS.1) < 1.65
                        || (x - RELIEF_ALCOVE_POS.0).hypot(z - RELIEF_ALCOVE_POS.1) < 1.65
                        || (x - SW_COVE_CENTER.0).hypot(z - SW_COVE_CENTER.1) < 2.5
                        || (x - HIDDEN_SPIRAL_POS.0).hypot(z - HIDDEN_SPIRAL_POS.1) < 1.2
                        || (x - BRITTLE_POD_POS.0).hypot(z - BRITTLE_POD_POS.1) < 1.30
                        || LANTERN_POS.iter().any(|&(lx, lz)| (x - lx).hypot(z - lz) < 1.28)
                        || PEBBLE_POS.iter().any(|&(px, pz)| (x - px).hypot(z - pz) < 1.45)
                        || MUSHROOMS.iter().any(|&(mx, mz)| (x - mx).hypot(z - mz) < 1.42);
                    if !in_still_ring && !near_landmark {
                        pampas(&mut patch, &mut rng, x, z);
                    }
                }
                // 3. Delicate ivory & golden wildflower accents rising cleanly above the emerald carpet
                for _ in 0..3 {
                    let x = x0 + rng.next() * TILE;
                    let z = z0 + rng.next() * TILE;
                    if corridor_clearance(x, z) > 0.3 || water_level_at(x, z).is_some() || path(x, z) > 0.2 {
                        continue;
                    }
                    let color = if rng.next() < 0.74 { rgb(0xfffdea) } else { rgb(0xffc834) };
                    for _ in 0..6 {
                        let fx = x + rng.range(-0.52, 0.52);
                        let fz = z + rng.range(-0.42, 0.42);
                        if corridor_clearance(fx, fz) < 0.2
                            && water_level_at(fx, fz).is_none()
                            && (fx - RING_CENTER.0).hypot(fz - RING_CENTER.1) > 2.2
                            && (fx - SW_COVE_CENTER.0).hypot(fz - SW_COVE_CENTER.1) > 2.0
                            && (fx - WIND_WHISTLE_POS.0).hypot(fz - WIND_WHISTLE_POS.1) > 0.9
                        {
                            flower(&mut patch, &mut rng, fx, fz, color);
                        }
                    }
                }
                if !patch.is_empty() {
                    meadow.push((cx, cz, patch.upload()));
                }
            }
        }
        Self {
            ground: scenery.upload(),
            props: props_tri.upload(),
            meadow,
            light: Material::new(include_str!("grove.vert"), include_str!("grove.frag")).with_fields(N),
        }
    }

    pub fn ground_mesh(&self) -> raylib_sys::Mesh {
        self.ground.raw()
    }

    pub fn props_mesh(&self) -> raylib_sys::Mesh {
        self.props.raw()
    }

    pub fn draw(
        &self,
        hero: &Hero,
        env: &Environment,
        width: f32,
        height: f32,
        cam_pos: V,
        cam_target: V,
        gouache: &super::gouache::GouachePipeline,
        cutout_strength: f32,
    ) {
        let (x, z) = (cam_target.x, cam_target.z);
        let hero_feet = hero.floor() + hero.height;
        let hero_center_y = hero_feet + 0.36;
        let cutout_mode = if cutout_strength > 0.004 { 1.0 } else { 0.0 };
        self.light.set_mat(c"lightVP", gouache.light_vp);
        self.light.bind_texture_slot(c"uShadow", 1, gouache.shadow_tex_id());
        self.light.set(c"uLantern0", gouache.lantern0);
        self.light.set(c"uLantern1", gouache.lantern1);
        self.light.set(c"uCutout", [cutout_mode, hero_center_y, hero_feet, cutout_strength]);
        self.light.set(c"player", [hero.x, hero.z, hero.height, hero.time]);
        self.light.set(c"forms", hero.weights);
        self.light.set(c"mergeInfo", [hero.water_merge, hero.vx, hero.vz, hero.radius()]);
        self.light.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        self.light.set(c"waterFlow", [env.water_flow, env.breeze_intensity(), 0., 0.]);
        self.light.fields(&env.samples);
        self.light.set(c"grid", [N as f32, DX, hero.radius(), hero.floor()]);
        self.light.set(c"view", [x, z, width * 0.5, height * 0.5]);
        self.light.draw(&self.ground);
        self.light.draw(&self.props);
        for (cx, cz, mesh) in &self.meadow {
            if (x - cx).abs() < width * 1.55 + TILE + 4.0 && (z - cz).abs() < height * 1.95 + TILE + 7.0 {
                self.light.draw(mesh);
            }
        }
    }

    /// Pass 3b: Renders ONLY the locally cut-out foreground cliff/grass veil smoothly translucent over the Hero!
    pub fn draw_cutout_overlay(
        &self,
        hero: &Hero,
        cam_target: V,
        width: f32,
        height: f32,
        cutout_strength: f32,
    ) {
        if cutout_strength <= 0.004 {
            return;
        }
        let hero_feet = hero.floor() + hero.height;
        let hero_center_y = hero_feet + 0.36;
        self.light.set(c"uCutout", [2.0, hero_center_y, hero_feet, cutout_strength]);
        unsafe {
            raylib_sys::rlDrawRenderBatchActive();
            raylib_sys::BeginBlendMode(raylib_sys::BlendMode::BLEND_ALPHA as i32);
            raylib_sys::rlDisableDepthMask();
        }
        self.light.draw(&self.ground);
        self.light.draw(&self.props);
        let (x, z) = (cam_target.x, cam_target.z);
        for (cx, cz, mesh) in &self.meadow {
            if (x - cx).abs() < width * 0.95 + TILE && (z - cz).abs() < height * 1.15 + TILE {
                self.light.draw(mesh);
            }
        }
        unsafe {
            raylib_sys::rlDrawRenderBatchActive();
            raylib_sys::rlEnableDepthMask();
            raylib_sys::EndBlendMode();
        }
    }
}

pub fn petals(hero: &Hero, env: &Environment, cam_pos: V) {
    let t = hero.time;
    let breeze = env.breeze_intensity();
    let mut rng = Rng(610291);
    let hero_pos = V::new(hero.x, hero.floor() + hero.height + 0.55 * SCALE, hero.z);
    let ray_dir = (cam_pos - hero_pos).normalize();
    let [cam_x, _, cam_z] = hero.camera;
    let total = 220usize;
    for i in 0..total {
        let phase = rng.range(0., TAU);
        let speed_base = rng.range(0.48, 1.02);
        let spin_rate = rng.range(1.4, 3.8);
        let fall_rate = rng.range(0.065, 0.125);
        let seed_x = rng.range(0., 26.);
        let seed_z = rng.range(0., 22.);
        let size_base = rng.range(0.048, 0.104);
        let tint_pick = rng.next();

        let gate = if i < 24 {
            1.0
        } else {
            let threshold = ((i - 24) as f32 / (total - 24) as f32) * 0.58;
            smooth(threshold, threshold + 0.25, breeze)
        };
        if gate < 0.02 {
            continue;
        }

        let spin = phase + t * spin_rate * (1.0 + breeze * 1.15);
        let drift_speed = speed_base * (1.0 + breeze * 2.45);
        let fall = (phase / TAU + t * fall_rate * (1.0 + breeze * 0.45)).fract();
        let local_x = (seed_x - t * drift_speed * 0.92 + spin.sin() * (0.32 + 0.35 * breeze)).rem_euclid(26.) - 13.;
        let local_z = (seed_z - t * drift_speed * 0.48 + spin.cos() * (0.34 + 0.30 * breeze)).rem_euclid(22.) - 11.;
        let x = cam_x + local_x;
        let z = cam_z + local_z;
        let lift = 0.25 * breeze * (phase + t * 2.3).sin();
        let y = terrain(x, z) + 3.8 * (1. - fall) + lift;
        let r = size_base * gate * smooth(0., 0.10, fall) * smooth(0., 0.14, 1. - fall);

        let rel = V::new(x, y, z) - hero_pos;
        let along = rel.dot(ray_dir);
        let perp = (rel - ray_dir * along).length();
        let r = if along > 0. {
            r * smooth(0.83 * SCALE, 1.26 * SCALE, perp)
        } else {
            r
        };
        if r < 0.002 {
            continue;
        }
        let [wx, wz] = env.wind(x, z);
        let p = V::new(x + 0.18 * wx, y, z + 0.18 * wz);
        let long = V::new(spin.cos(), (phase - t * 1.4).sin() * 0.45, spin.sin()) * r;
        let wide = V::new(-spin.sin(), (phase + t * 1.2).cos(), spin.cos()) * r * 0.56;
        let a = p - long;
        let b = p + long * 0.45 + wide;
        let c = p + long;
        let d = p + long * 0.45 - wide;
        let (col1, col2) = if tint_pick < 0.70 {
            (rgb(0xfffdf0), rgb(0xf2efe0))
        } else if tint_pick < 0.88 {
            (rgb(0xfff1a8), rgb(0xf4df86))
        } else {
            (rgb(0xffece2), rgb(0xf5dcd0))
        };
        unsafe {
            raylib_sys::DrawTriangle3D(a, b, c, col1);
            raylib_sys::DrawTriangle3D(a, c, d, col2);
        }
    }
}
