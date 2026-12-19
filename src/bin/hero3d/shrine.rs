//! Pure-natural low-poly garden props: dry-stacked mossy boulder arch,
//! uncolored natural grey stone lanterns, river boulders, hollowed mossy log trough, and lily pads.
use super::*;

fn quad(m: &mut Triangles, [a, b, c, d]: [V; 4], color: Color) {
    m.flat(&[a, b, c, a, c, d], color);
}

fn tier(m: &mut Triangles, center: V, sides: usize, bottom: (f32, f32), top: (f32, f32), c: Color) {
    let point = |i: usize, (y, r): (f32, f32)| {
        let a = (i as f32 + 0.5) * TAU / sides as f32;
        center + V::new(a.sin() * r, y, a.cos() * r)
    };
    for i in 0..sides {
        let [a, b, d, e] = [point(i, bottom), point(i + 1, bottom), point(i, top), point(i + 1, top)];
        let sun = (b - a).cross(d - a).normalize().dot(V::new(-0.55, 0.82, -0.21));
        quad(m, [a, b, e, d], tint(c, 0.75 + 0.38 * sun));
        m.flat(&[center + V::new(0., top.0, 0.), d, e], tint(c, 1.08));
    }
}

/// Faceted raw natural stone block / boulder pillar for dry-stacked archways.
fn boulder_pillar(m: &mut Triangles, center: V, rx: f32, rz: f32, y0: f32, y1: f32, c: Color, moss: bool) {
    let sides = 7;
    let ring = |y: f32, scale: f32, twist: f32| -> [V; 7] {
        std::array::from_fn(|i| {
            let a = i as f32 * TAU / sides as f32 + twist;
            let wobble = 0.88 + 0.16 * (i as f32 * 2.3 + twist * 4.0).sin();
            center + V::new(a.cos() * rx * scale * wobble, y, a.sin() * rz * scale * wobble)
        })
    };
    let b = ring(y0, 1.06, 0.1);
    let mid = ring(y0 + (y1 - y0) * 0.52, 1.02, 0.22);
    let t = ring(y1, 0.84, 0.35);
    let top_c = center + V::new(0., y1 + 0.06, 0.);
    let moss_col = rgb(0x769c52);
    for i in 0..sides {
        let j = (i + 1) % sides;
        let sun1 = (b[j] - b[i]).cross(mid[i] - b[i]).normalize().dot(V::new(-0.55, 0.82, -0.21));
        let sun2 = (mid[j] - mid[i]).cross(t[i] - mid[i]).normalize().dot(V::new(-0.55, 0.82, -0.21));
        quad(m, [b[i], b[j], mid[j], mid[i]], tint(c, 0.72 + 0.36 * sun1));
        quad(m, [mid[i], mid[j], t[j], t[i]], tint(c, 0.78 + 0.34 * sun2));
        let cap_col = if moss && i % 2 == 0 { c.lerp(moss_col, 0.58) } else { tint(c, 1.07) };
        m.flat(&[top_c, t[i], t[j]], cap_col);
    }
}

/// Pure-natural dry-stacked mossy three-boulder archway (zero paint, zero rope/metal).
fn gate(m: &mut Triangles) {
    let stone_a = rgb(0x88918d);
    let stone_b = rgb(0x9ca39b);
    let moss_stone = rgb(0x7e9664);

    // Two massive dry-stacked boulder columns.
    boulder_pillar(m, V::new(-POST, 0., 0.), 0.34, 0.32, -0.20, 0.86, stone_a, true);
    boulder_pillar(m, V::new(-POST + 0.04, 0., 0.02), 0.30, 0.28, 0.82, 1.62, stone_b, true);

    boulder_pillar(m, V::new(POST, 0., 0.), 0.35, 0.31, -0.20, 0.92, stone_b, false);
    boulder_pillar(m, V::new(POST - 0.03, 0., -0.02), 0.29, 0.28, 0.88, 1.62, stone_a, true);

    // Horizontal rough natural mossy boulder slab resting across the two boulder columns.
    let lintel = |u: f32, y: f32, z: f32| {
        let arch = 0.11 * (1. - u * u) + 0.04 * (u * 5.2).sin();
        let taper = 1.0 - 0.16 * u * u;
        V::new(u * 1.66, 1.54 + y * taper + arch, z * (0.95 + 0.12 * (u * 3.7).cos()))
    };
    let steps = 8;
    for i in 0..steps {
        let u0 = -1. + 2. * i as f32 / steps as f32;
        let u1 = -1. + 2. * (i + 1) as f32 / steps as f32;
        let h0 = 0.36 + 0.08 * (1. - u0 * u0) + 0.04 * (u0 * 7.0).cos();
        let h1 = 0.36 + 0.08 * (1. - u1 * u1) + 0.04 * (u1 * 7.0).cos();
        let d0 = 0.38 + 0.06 * (u0 * 4.3).sin();
        let d1 = 0.38 + 0.06 * (u1 * 4.3).sin();
        let top_col = if i == 1 || i == 2 || i == 5 {
            stone_b.lerp(moss_stone, 0.65)
        } else {
            stone_b.lerp(stone_a, 0.25)
        };
        quad(
            m,
            [lintel(u0, h0, d0), lintel(u0, h0, -d0), lintel(u1, h1, -d1), lintel(u1, h1, d1)],
            tint(top_col, 1.08),
        );
        quad(
            m,
            [lintel(u0, h0, d0), lintel(u0, 0., d0 * 0.86), lintel(u1, 0., d1 * 0.86), lintel(u1, h1, d1)],
            tint(stone_a, 0.80),
        );
        quad(
            m,
            [lintel(u0, h0, -d0), lintel(u0, 0., -d0 * 0.86), lintel(u1, 0., -d1 * 0.86), lintel(u1, h1, -d1)],
            tint(stone_a, 0.94),
        );
        quad(
            m,
            [lintel(u0, 0., -d0 * 0.86), lintel(u0, 0., d0 * 0.86), lintel(u1, 0., d1 * 0.86), lintel(u1, 0., -d1 * 0.86)],
            tint(stone_a, 0.58),
        );
    }
    // End caps of the natural stone lintel.
    for s in [-1.0_f32, 1.0_f32] {
        let d = 0.36;
        quad(
            m,
            [lintel(s, 0.32, -d), lintel(s, 0.32, d), lintel(s, 0., d * 0.92), lintel(s, 0., -d * 0.92)],
            tint(stone_a, 0.72),
        );
    }
}

/// Uncolored raw grey natural stacked stone lantern with warm hollow firelight.
fn lantern(m: &mut Triangles, p: V) {
    let stone = rgb(0x969d98);
    let dark = rgb(0x636e74);
    let moss = rgb(0x839f54);
    for (y, r, h, s, c) in [
        (-0.2, LAMP_BASE, 0.22, 0.38, dark),
        (0.22, 0.38, 0.32, 0.24, stone),
        (0.32, 0.20, 0.70, 0.17, stone),
        (0.68, 0.18, 0.80, 0.35, dark),
        (0.80, 0.35, 0.88, 0.34, stone),
        (0.88, 0.29, 1.20, 0.29, dark),
        (1.20, 0.48, 1.28, 0.49, dark),
        (1.28, 0.49, 1.38, 0.32, stone),
        (1.38, 0.32, 1.52, 0.14, moss),
        (1.52, 0.11, 1.62, 0.0, stone),
    ] {
        tier(m, p, if y > 0.80 && y < 1.52 { 4 } else { 7 }, (y, r), (h, s), c);
    }
    for i in 0..4 {
        let a = TAU * i as f32 / 4.;
        let mid = p + V::new(a.sin() * 0.21, 1.04, a.cos() * 0.21);
        let axis = V::new(a.cos(), 0., -a.sin());
        let h = V::new(0., 0.125, 0.);
        let l = mid - axis * 0.11;
        let r = mid + axis * 0.11;
        quad(m, [l + h, r + h, r - h, l - h], rgb(0xffc35b));
    }
}

/// Hollowed mossy fallen log trough channeling water from the upper spring pool toward the waterwheel.
fn log_trough(m: &mut Triangles) {
    let start = V::new(-2.42, UPPER_WATER_LEVEL - 0.03, -2.72);
    let end = V::new(-3.46, 0.20, -0.78);
    let dir = (end - start).normalize();
    let side = V::new(-dir.z, 0., dir.x).normalize();
    let up = V::new(0., 1., 0.);
    let bark = rgb(0x6e4b31);
    let bark_dark = rgb(0x4b3322);
    let inner_wood = rgb(0x9a7450);
    let moss = rgb(0x6f9849);

    // U-shaped cross section profile (7 points wrapping outer bark -> inner trough).
    let profile: [(f32, f32); 7] = [
        (-0.27, 0.11),
        (-0.29, -0.08),
        (-0.14, -0.17),
        (0.14, -0.17),
        (0.29, -0.08),
        (0.27, 0.11),
        (0.19, 0.12),
    ];
    let inner_profile: [(f32, f32); 5] = [
        (-0.20, 0.12),
        (-0.17, -0.03),
        (0.0, -0.06),
        (0.17, -0.03),
        (0.20, 0.12),
    ];
    let segs = 10;
    for s in 0..segs {
        let t0 = s as f32 / segs as f32;
        let t1 = (s + 1) as f32 / segs as f32;
        let p0 = start.lerp(end, t0);
        let p1 = start.lerp(end, t1);
        let pt = |base: V, (u, v): (f32, f32)| base + side * u + up * v;
        // Outer bark shell
        for k in 0..5 {
            let c = if k == 0 || k == 4 {
                if s % 2 == 0 { bark.lerp(moss, 0.55) } else { bark }
            } else {
                bark_dark
            };
            quad(
                m,
                [pt(p0, profile[k]), pt(p0, profile[k + 1]), pt(p1, profile[k + 1]), pt(p1, profile[k])],
                c,
            );
        }
        // Top lip edges (mossy)
        quad(
            m,
            [pt(p0, profile[0]), pt(p0, inner_profile[0]), pt(p1, inner_profile[0]), pt(p1, profile[0])],
            moss.lerp(bark, 0.35),
        );
        quad(
            m,
            [pt(p0, inner_profile[4]), pt(p0, profile[5]), pt(p1, profile[5]), pt(p1, inner_profile[4])],
            moss.lerp(bark, 0.45),
        );
        // Hollow interior channel
        for k in 0..4 {
            quad(
                m,
                [
                    pt(p0, inner_profile[k]),
                    pt(p0, inner_profile[k + 1]),
                    pt(p1, inner_profile[k + 1]),
                    pt(p1, inner_profile[k]),
                ],
                tint(inner_wood, 0.82 + 0.12 * (k as f32 - 1.5).abs()),
            );
        }
    }
    // Two weathered driftwood trestle posts supporting the waterwheel axle beside the creek.
    for offset in [-0.34_f32, 0.34] {
        let post_base = V::new(WHEEL_PLUNGE.0, WATER_LEVEL - 0.18, WHEEL_PLUNGE.1) + side * offset;
        boulder_pillar(m, post_base, 0.075, 0.075, 0.0, 0.58, bark_dark, false);
    }
}

fn rock(m: &mut Triangles, stone: &Stone) {
    let ring = stone.ring.map(|[x, y, z]| V::new(x, y, z));
    let up = V::new(0., stone.height, 0.);
    let cap = |v: V| up + V::new(v.x, 0., v.z) * 0.7;
    let c = if stone.paving {
        rgb(0xa3a295).lerp(rgb(0xd8cbb0), stone.shade)
    } else {
        rgb(0x6c7a82).lerp(rgb(0xb4b8a9), stone.shade)
    };
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        let light = 0.68 - a.x / stone.size[0] * 0.17 - a.z / stone.size[1] * 0.07;
        quad(m, [a, b, cap(b), cap(a)], tint(c, light + 0.12));
        quad(m, [a, b, b - up * 2., a - up * 2.], tint(c, light * 0.66));
        m.flat(&[up, cap(a), cap(b)], c);
    }
}

pub(super) fn build(m: &mut Triangles, rng: &mut Rng) {
    let map = scene();
    m.place(map.gate, map.gate_base(), gate);
    for lamp in map.lamps {
        m.place(lamp, terrain(lamp.x, lamp.z), |m| lantern(m, V::ZERO));
    }
    for stone in &map.stones {
        m.place(stone.pose, stone.top - stone.height, |m| rock(m, stone));
    }
    log_trough(m);

    // Lily pads floating gently on the lower creek.
    for _ in 0..30 {
        let z = rng.range(-7.5, 7.5);
        let x = bank(z) - rng.range(0.75, 4.2);
        if (x - CASCADE_PLUNGE.0).hypot(z - CASCADE_PLUNGE.1) < 1.05
            || (x - WHEEL_PLUNGE.0).hypot(z - WHEEL_PLUNGE.1) < 1.05
            || upper_pool_sdf(x, z) < 0.75
        {
            continue;
        }
        let radius = rng.range(0.11, 0.28);
        let a = rng.next() * TAU;
        let p = V::new(x, WATER_LEVEL + 0.015, z);
        let c = rgb(0x5ca751).lerp(rgb(0xbcdd5a), rng.next());
        let rim = |i| {
            let (s, b) = (a + i as f32 * TAU / 16.).sin_cos();
            p + V::new(s, 0.096, b) * radius
        };
        for i in 0..15 {
            for v in [p, rim(i), rim(i + 1)] {
                m.vertex(v, tint(c, 0.95 + 0.05 * (i % 2) as f32), [-1., 0.]);
            }
        }
    }
}
