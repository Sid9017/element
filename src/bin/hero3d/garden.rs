use super::{
    gpu::{Material, Mesh, Triangles},
    physics::{Environment, DX, N},
    scene::{
        bank, path_center, scene, smooth, standing_stone_pos, sw_cove_sdf, terrain, upper_pool_sdf, Rng, Stone,
        CASCADE_PLUNGE, GRID, GRID_X, GRID_Z, HIDDEN_SPIRAL_POS, LAMP_BASE, POST, RELIEF_ALCOVE_POS,
        RESONANCE_PILLAR_POS, RING_ANGLE_OFFSET, RING_CENTER, RING_RADIUS, ROOT_HOLLOW_POS, SW_COVE_CENTER,
        UPPER_WATER_LEVEL, WATER_LEVEL, WHEEL_PLUNGE, WIND_WHISTLE_POS,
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
    let d = (u - path_center(v)).abs() + 0.24 * noise(x * 1.8, z * 2.1);
    // Fade the archway stepping-stone dirt trail naturally at BOTH ends (never cuts across the northern cliffs!).
    (1. - smooth(0.53, 1.05, d)) * (1. - smooth(2.4, 4.4, v)) * smooth(-4.6, -2.0, v)
}

fn near_trough_or_cascade(x: f32, z: f32) -> bool {
    let seg_d = |ax: f32, az: f32, bx: f32, bz: f32| {
        let (dx, dz) = (bx - ax, bz - az);
        let u = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0., 1.);
        (x - (ax + dx * u)).hypot(z - (az + dz * u))
    };
    seg_d(-8.55, -12.05, -9.68, -7.62) < 0.92 || seg_d(-10.45, -12.15, -11.6, -10.2) < 1.15
}

fn slope(x: f32, z: f32) -> f32 {
    (terrain(x + 0.1, z) - terrain(x - 0.1, z)).hypot(terrain(x, z + 0.1) - terrain(x, z - 0.1)) * 5.
}

fn lawn(x: f32, z: f32) -> (Color, Color, f32) {
    let patch = noise(x * 0.395 + 27., z * 0.51 + 5.) * 0.6 + noise(x * 0.95, z * 1.15) * 0.4;
    let tuft = noise(x * 2.4, z * 2.75);
    let dry = (patch + tuft * 0.18 - 0.09).clamp(0., 1.);
    let mut root = rgb(0x176954).lerp(rgb(0x8db94d), dry);
    let tip = rgb(0x62bc80).lerp(rgb(0xd9e56c), smooth(0.2, 0.94, dry));
    let dirt = path(x, z);
    root = root.lerp(rgb(0xd8c188), dirt);
    let mut shadow: f32 = 0.;
    for lamp in scene().lamps {
        let (a, b) = (lamp.x, lamp.z);
        let contact = (x - a).hypot(z - b);
        shadow = shadow.max(0.74 * (1. - smooth(0.3, 0.82, contact)));
        let cast = ((x - a - 0.55) * 0.67).hypot(z - b - 0.24);
        shadow = shadow.max(0.56 * (1. - smooth(0.38, 0.58, cast)));
    }
    let gate = scene().gate;
    for side in [-POST, POST] {
        let (px, pz) = gate.world(side, 0.);
        let v = (x - px).clamp(0., 1.44);
        let d = (x - px - v).hypot(z - pz - 0.41 * v);
        shadow = shadow.max(0.61 * (1. - smooth(0.15, 0.27, d)));
    }
    let (u, v) = gate.local(x - 1.44, z - 0.60);
    let beam = v.abs().max(u.abs() - 1.76);
    shadow = shadow.max(0.52 * (1. - smooth(0.1, 0.25, beam)));
    let dark = |c: Color| c.lerp(rgb(0x143c49), shadow);
    (
        dark(root),
        dark(tip),
        (1. - 0.85 * dirt) * (0.63 + 0.57 * tuft + 0.21 * patch),
    )
}

fn ground(mesh: &mut Triangles) {
    let map = scene();
    // 1. Lower curving turquoise creek mesh spanning the full 64m × 48m valley (skipping SW cove island & NW cliff).
    for j in -116..108 {
        let z = j as f32 * DX;
        for i in -132..24 {
            let x = i as f32 * DX;
            if x > bank(z) + 0.65 || sw_cove_sdf(x, z) < -0.45 || upper_pool_sdf(x, z) < 0.70 {
                continue;
            }
            let water = |wx: f32, wz: f32| {
                let d = map.water_edge_dist(wx, wz, 1);
                (V::new(wx, WATER_LEVEL, wz), [0., 1. + d])
            };
            let a = water(x, z);
            let b = water(x + DX, z);
            let c = water(x, z + DX);
            let d = water(x + DX, z + DX);
            for (p, uv) in [a, b, c, b, c, d] {
                mesh.vertex(p, Color::WHITE, uv);
            }
        }
    }
    // 2. High NW Upper Cliff Spring Pool mesh tightly tucked inside the stone-framed rim (zero exposed edge!).
    for j in -64..-44 {
        let z = j as f32 * DX;
        for i in -46..-22 {
            let x = i as f32 * DX;
            if upper_pool_sdf(x, z) > 0.14 {
                continue;
            }
            let water = |wx: f32, wz: f32| {
                let d = map.water_edge_dist(wx, wz, 2);
                (V::new(wx, UPPER_WATER_LEVEL, wz), [0., 1. + d])
            };
            let a = water(x, z);
            let b = water(x + DX, z);
            let c = water(x, z + DX);
            let d = water(x + DX, z + DX);
            for (p, uv) in [a, b, c, b, c, d] {
                mesh.vertex(p, Color::WHITE, uv);
            }
        }
    }

    // 2b. Stone Still Ring central Morning-Dew Basin: REAL shimmering 3-layer Voronoi-caustic water (zero pie slices!).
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
                mesh.vertex(p, Color::WHITE, uv);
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
                    mesh.vertex(p, Color::WHITE, uv);
                }
            }
        }
    }

    // 3. Smooth painterly rocky cliff & meadow terrain mesh (analytical smooth normals -> zero faceted jitter!).
    let sample = |i: i32, j: i32| {
        let (x, z) = (i as f32 * GRID, j as f32 * GRID);
        let h = map.vertex(i, j);
        let mut color = lawn(x, z).0;
        let gx = (terrain(x + 0.22, z) - terrain(x - 0.22, z)) / 0.44;
        let gz = (terrain(x, z + 0.22) - terrain(x, z - 0.22)) / 0.44;
        let steep = gx.hypot(gz);
        if steep > 0.55 {
            let len = (gx * gx + 1.0 + gz * gz).sqrt();
            let (nx, ny, nz) = (-gx / len, 1.0 / len, -gz / len);
            let sun = (nx * -0.55 + ny * 0.80 + nz * -0.24).clamp(-0.3, 1.0);
            let strata = noise(x * 1.15 + z * 0.85, h * 2.6);
            let rock = rgb(0x5a6b67).lerp(rgb(0x9e9b85), strata);
            let light = 0.86 + 0.28 * sun.max(-0.22) + 0.06 * h.min(2.4);
            color = color.lerp(tint(rock, light), smooth(0.55, 1.45, steep));
        }
        (V::new(x, h, z), color)
    };
    let row = |j| (GRID_X.start..=GRID_X.end).map(|i| sample(i, j)).collect::<Vec<_>>();
    let mut previous = row(GRID_Z.start);
    for j in GRID_Z {
        let next = row(j + 1);
        for i in 0..GRID_X.len() {
            let (a, b, c, d) = (previous[i], previous[i + 1], next[i], next[i + 1]);
            for (p, c) in [a, b, c, b, c, d] {
                mesh.vertex(p, c, [0., -0.01]);
            }
        }
        previous = next;
    }
}

fn grass(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32) {
    let (root, tip, lush) = lawn(x, z);
    let length = rng.range(0.15, 0.37) * lush;
    let tilt = rng.range(-0.22, 0.12);
    let tinting = rng.range(0.91, 1.06);
    for _ in 0..5 {
        let dx = rng.range(-0.098, 0.098);
        let dz = rng.range(-0.088, 0.088);
        let foot = V::new(x + dx, terrain(x + dx, z + dz) - 0.014, z + dz);
        let h = length * rng.range(0.67, 1.23);
        // Slightly fuller multi-pixel blade width prevents sub-pixel MSAA grass shimmer during camera glide!
        let width = rng.range(0.028, 0.054) * lush;
        let (s, c) = rng.range(-1.25, 1.25).sin_cos();
        let cross = V::new(c * width, 0., s * width);
        let lean = V::new(dx * 0.84 + h * tilt, 0., dz);
        let base = tint(root, tinting * 0.86);
        let end = tint(tip, tinting * rng.range(0.91, 1.08));
        let joint = |t: f32, side: f32| {
            let p = foot + V::new(0., h * t, 0.) + lean * t * t + cross * (1. - t * t) * side;
            (p, base.lerp(end, t), t)
        };
        let (a, b) = (joint(0., -1.), joint(0., 1.));
        let (c, d) = (joint(0.37, -1.), joint(0.37, 1.));
        let (e, f) = (joint(0.72, -1.), joint(0.72, 1.));
        let g = joint(1., 0.);
        for (p, c, t) in [a, b, c, c, b, d, c, d, e, e, d, f, e, f, g] {
            mesh.stem(p, c, foot, t);
        }
    }
}

fn flower(mesh: &mut Triangles, rng: &mut Rng, x: f32, z: f32, petal: Color) {
    let root = V::new(x, terrain(x, z), z);
    let center = root + V::new(rng.range(-0.11, 0.11), rng.range(0.25, 0.45), 0.);
    let size = rng.range(0.028, 0.060);
    if path(x, z) > 0.2 || slope(x, z) > 0.72 || upper_pool_sdf(x, z) < 0.15 {
        rng.next();
        return;
    }
    let mut vertex = |p, c, w| mesh.stem(p, c, root, w);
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

const TILE: f32 = 4.0;
impl Garden {
    pub fn new() -> Self {
        let mut rng = Rng(178920);
        let mut scenery = Triangles::default();
        ground(&mut scenery);
        shrine::build_lily_pads(&mut scenery, &mut Rng(175));
        let mut props_tri = Triangles::default();
        shrine::build_props(&mut props_tri, &mut Rng(83417));
        let mut meadow = Vec::new();
        for i in -7..8 {
            for j in -6..6 {
                let x0 = i as f32 * TILE;
                let z0 = j as f32 * TILE;
                let mut patch = Triangles::default();
                for _ in 0..460 {
                    let x = x0 + rng.next() * TILE;
                    let z = z0 + rng.next() * TILE;
                    let dry_bank = x > bank(z) + 0.25 && upper_pool_sdf(x, z) > 0.24;
                    let upper_rim = upper_pool_sdf(x, z) > 0.24 && upper_pool_sdf(x, z) < 2.2 && terrain(x, z) > 1.3;
                    let organic = (noise(x * 1.35, z * 1.35) - 0.5) * 0.45;
                    let sw_island = sw_cove_sdf(x, z) < -0.35
                        && (x - SW_COVE_CENTER.0).hypot(z - SW_COVE_CENTER.1) > 1.85 + organic;
                    let in_still_ring = (x - RING_CENTER.0).hypot(z - RING_CENTER.1) < 1.92 + organic;
                    let near_landmark = (x - RESONANCE_PILLAR_POS.0).hypot(z - RESONANCE_PILLAR_POS.1) < 1.25
                        || (x - ROOT_HOLLOW_POS.0).hypot(z - ROOT_HOLLOW_POS.1) < 1.15
                        || (x - RELIEF_ALCOVE_POS.0).hypot(z - RELIEF_ALCOVE_POS.1) < 1.15
                        || (x - HIDDEN_SPIRAL_POS.0).hypot(z - HIDDEN_SPIRAL_POS.1) < 0.72
                        || near_trough_or_cascade(x, z);
                    if (dry_bank || upper_rim || sw_island)
                        && !in_still_ring
                        && !near_landmark
                        && path(x, z) < rng.range(0.12, 0.87)
                        && slope(x, z) < 0.86
                        && scene().floor(x, z) < terrain(x, z) + 0.015
                    {
                        grass(&mut patch, &mut rng, x, z);
                    }
                }
                for _ in 0..4 {
                    let x = x0 + rng.next() * TILE;
                    let z = z0 + rng.next() * TILE;
                    if (x < bank(z) + 0.45 && sw_cove_sdf(x, z) > -0.5)
                        || path(x, z) > 0.2
                        || upper_pool_sdf(x, z) < 0.35
                    {
                        continue;
                    }
                    let color = if rng.next() < 0.73 {
                        rgb(0xfffdea)
                    } else {
                        rgb(0xffc328)
                    };
                    for _ in 0..11 {
                        let fx = x + rng.range(-0.52, 0.52);
                        let fz = z + rng.range(-0.42, 0.42);
                        if (fx > bank(fz) + 0.15 || sw_cove_sdf(fx, fz) < -0.5)
                            && upper_pool_sdf(fx, fz) > 0.28
                            && !near_trough_or_cascade(fx, fz)
                            && (fx - RING_CENTER.0).hypot(fz - RING_CENTER.1) > 1.98
                            && (fx - SW_COVE_CENTER.0).hypot(fz - SW_COVE_CENTER.1) > 1.95
                            && (fx - WIND_WHISTLE_POS.0).hypot(fz - WIND_WHISTLE_POS.1) > 0.8
                        {
                            flower(&mut patch, &mut rng, fx, fz, color);
                        }
                    }
                }
                if !patch.is_empty() {
                    meadow.push((x0 + TILE * 0.5, z0 + TILE * 0.5, patch.upload()));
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

    pub fn draw(&self, hero: &Hero, env: &Environment, width: f32, height: f32, cam_pos: V, cam_target: V) {
        let (x, z) = (cam_target.x, cam_target.z);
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
        // Generous frustum bounds anchored to the live camera target (zero cutscene/edge pop-in!).
        for (cx, cz, mesh) in &self.meadow {
            if (x - cx).abs() < width * 1.50 + TILE + 3.0
                && (z - cz).abs() < height * 1.90 + TILE + 6.0
            {
                self.light.draw(mesh);
            }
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
    // Full-screen romantic blossom petals: serene ~26 drifting petals at rest,
    // blooming up to 240 swirling oblique-sweeping petals across the ENTIRE screen during breezes!
    let total = 240usize;
    for i in 0..total {
        let phase = rng.range(0., TAU);
        let speed_base = rng.range(0.48, 1.02);
        let spin_rate = rng.range(1.4, 3.8);
        let fall_rate = rng.range(0.065, 0.125);
        let seed_x = rng.range(0., 26.);
        let seed_z = rng.range(0., 22.);
        let size_base = rng.range(0.048, 0.104);
        let tint_pick = rng.next();

        // Petals beyond the 26 calm baseline smoothly bloom in when a romantic breeze sweeps the valley.
        let gate = if i < 26 {
            1.0
        } else {
            let threshold = ((i - 26) as f32 / (total - 26) as f32) * 0.58;
            smooth(threshold, threshold + 0.25, breeze)
        };
        if gate < 0.02 {
            continue;
        }

        let spin = phase + t * spin_rate * (1.0 + breeze * 1.15);
        let drift_speed = speed_base * (1.0 + breeze * 2.45);
        let fall = (phase / TAU + t * fall_rate * (1.0 + breeze * 0.45)).fract();
        // Oblique SE -> NW full-screen drift centered on camera target so every corner blossoms!
        let local_x = (seed_x - t * drift_speed * 0.92 + spin.sin() * (0.32 + 0.35 * breeze)).rem_euclid(26.) - 13.;
        let local_z = (seed_z - t * drift_speed * 0.48 + spin.cos() * (0.34 + 0.30 * breeze)).rem_euclid(22.) - 11.;
        let x = cam_x + local_x;
        let z = cam_z + local_z;
        let lift = 0.25 * breeze * (phase + t * 2.3).sin();
        let y = terrain(x, z).max(WATER_LEVEL) + 3.9 * (1. - fall) + lift;
        let r = size_base * gate * smooth(0., 0.10, fall) * smooth(0., 0.14, 1. - fall);

        // True perspective point-to-ray distance from hero toward camera so petals never block the face.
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
            (rgb(0xfffdf0), rgb(0xf2efe0)) // luminous wildflower cream-white
        } else if tint_pick < 0.88 {
            (rgb(0xfff1a8), rgb(0xf4df86)) // sunlit buttercup gold
        } else {
            (rgb(0xffece2), rgb(0xf5dcd0)) // delicate pale meadow blossom
        };
        unsafe {
            raylib_sys::DrawTriangle3D(a, b, c, col1);
            raylib_sys::DrawTriangle3D(a, c, d, col2);
        }
    }
}
