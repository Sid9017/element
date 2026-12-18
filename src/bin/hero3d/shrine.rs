//! Low-poly garden props, baked into the stream and terrain draw call.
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

fn beam(m: &mut Triangles, a: V, b: V, h: f32, depth: f32, c: Color) {
    let y = V::new(0., h * 0.5, 0.);
    let z = V::new(0., 0., depth * 0.5);
    quad(m, [a + y + z, a + y - z, b + y - z, b + y + z], tint(c, 1.17));
    quad(m, [a + y + z, a - y + z, b - y + z, b + y + z], tint(c, 0.88));
    quad(m, [a + y - z, a - y - z, b - y - z, b + y - z], c);
    for p in [a, b] {
        quad(m, [p + y - z, p + y + z, p - y + z, p - y - z], tint(c, 0.67));
    }
}

fn gate(m: &mut Triangles) {
    let p = V::ZERO;
    let (red, ink, gold) = (rgb(0xe54625), rgb(0x293644), rgb(0xffc566));
    for x in [-POST, POST] {
        let o = p + V::new(x, 0., 0.);
        tier(m, o, 8, (-0.16, POST_BASE), (0.22, 0.24), rgb(0x939a92));
        tier(m, o, 16, (0.21, 0.175), (0.59, 0.17), ink);
        tier(m, o, 16, (0.57, 0.178), (0.605, 0.178), gold);
        tier(m, o, 16, (0.6, 0.16), (2.02, 0.124), red);
        tier(m, o, 16, (1.91, 0.184), (2.01, 0.184), ink);
    }
    let point = |x, y| p + V::new(x, y, 0.);
    beam(m, point(-1.52, 1.59), point(1.52, 1.59), 0.145, 0.15, red);
    beam(m, point(-0.14, 1.81), point(0.14, 1.81), 0.43, 0.19, red);
    let sign = |x| point(x, 1.83) + V::new(0., 0., 0.116);
    beam(m, sign(-0.116), sign(0.116), 0.31, 0.041, gold);
    let face = V::new(0., 0., 0.025);
    beam(m, sign(-0.092) + face, sign(0.092) + face, 0.27, 0.021, ink);
    for (height, width, h, d, c) in [
        (2.02, 1.63, 0.13, 0.28, red),
        (2.1, 1.72, 0.046, 0.36, rgb(0xff8652)),
        (2.18, 1.84, 0.133, 0.46, ink),
    ] {
        let curve = |i: i32| {
            let u = i as f32 / 12.;
            point(u * width, height + 0.155 * u.powi(4))
        };
        for i in -12..12 {
            beam(m, curve(i), curve(i + 1), h, d, c);
        }
    }
    // Rice rope with paper shide, individually folded.
    let cord = |u: f32| point(u * POST, 1.235 + 0.17 * u * u) + V::new(0., 0., 0.156);
    for i in -32..32 {
        let c = if i % 2 == 0 { rgb(0xf6cc80) } else { rgb(0xc49653) };
        beam(m, cord(i as f32 / 32.), cord((i + 1) as f32 / 32.), 0.051, 0.045, c);
    }
    for x in [-0.73, -0.37, 0., 0.37, 0.73] {
        let mut a = cord(x);
        for i in 0..4 {
            let b = a + V::new(if i % 2 == 0 { 0.042 } else { -0.041 }, -0.059, 0.029);
            let width = V::new(0.055, 0., 0.);
            quad(
                m,
                [a - width, a + width, b + width, b - width],
                if i % 2 == 0 { rgb(0xfff9db) } else { rgb(0xd5dcd4) },
            );
            a = b;
        }
    }
}

fn lantern(m: &mut Triangles, p: V) {
    let stone = rgb(0x939a96);
    let dark = rgb(0x535f6c);
    let moss = rgb(0x889e51);
    for (y, r, h, s, c) in [
        (-0.2, LAMP_BASE, 0.24, 0.39, dark),
        (0.24, 0.39, 0.33, 0.22, stone),
        (0.32, 0.175, 0.72, 0.145, stone),
        (0.68, 0.165, 0.81, 0.36, dark),
        (0.81, 0.36, 0.89, 0.36, stone),
        (0.90, 0.31, 1.25, 0.31, dark),
        (1.25, 0.51, 1.32, 0.52, dark),
        (1.32, 0.52, 1.42, 0.33, stone),
        (1.42, 0.33, 1.58, 0.13, moss),
        (1.58, 0.095, 1.66, 0.138, dark),
        (1.66, 0.138, 1.78, 0., stone),
    ] {
        tier(m, p, if y > 0.81 && y < 1.6 { 4 } else { 8 }, (y, r), (h, s), c);
    }
    for i in 0..4 {
        let a = TAU * i as f32 / 4.;
        let mid = p + V::new(a.sin() * 0.222, 1.072, a.cos() * 0.222);
        let axis = V::new(a.cos(), 0., -a.sin());
        let h = V::new(0., 0.137, 0.);
        for x in [-0.1, 0., 0.1] {
            let l = mid + axis * (x - 0.04);
            let r = mid + axis * (x + 0.04);
            quad(m, [l + h, r + h, r - h, l - h], rgb(0xffbd51));
        }
    }
}

fn rock(m: &mut Triangles, stone: &Stone) {
    let ring = stone.ring.map(|[x, y, z]| V::new(x, y, z));
    let up = V::new(0., stone.height, 0.);
    let cap = |v: V| up + V::new(v.x, 0., v.z) * 0.7;
    let c = if stone.paving {
        rgb(0x9d9c8e).lerp(rgb(0xe6ce9f), stone.shade)
    } else {
        rgb(0x687783).lerp(rgb(0xbfc1aa), stone.shade)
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
    for _ in 0..38 {
        let z = rng.range(-9., 9.);
        let x = bank(z) - rng.range(0.8, 4.7);
        let radius = rng.range(0.1, 0.29);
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
