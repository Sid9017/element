//! The valley is built once per cut. The terrain extends around the camera,
//! including the part only visible reflected in the irrigation channels.
use super::*;

pub fn horizon(m: &mut Set) {
    m.block(V::ZERO, vec(136., 126., 136.), 0xffffff, SKY);
}
// Broadleaf boughs with sprays of individual leaves, not a single spherical canopy.
pub fn maple(m: &mut Set, p: V, s: f32, autumn: bool) {
    let mut r = Rng(7537 + (p.x.abs() * 15.) as u32);
    m.group(p, Y * (p.x * 0.8), s, |m| {
        let crotch = vec(0.18, 1.82, 0.08);
        m.cone(-Y * 0.45, crotch, 0.28, 0.13, 9, 0x52382c, WOOD);
        for i in 0..6 {
            let t = i as f32 * 2.4;
            let branch = vec(t.cos(), r.range(0.75, 1.94), t.sin());
            let a = crotch + branch * 0.65;
            let end = a + branch * 0.93 - Y * 0.42;
            m.cone(crotch - Y * 0.29, a, 0.14, 0.09, 7, 0x493730, WOOD);
            m.cone(a, end, 0.095, 0.032, 7, 0x493730, WOOD);
            for j in 0..6 {
                let off = vec(r.range(-0.86, 0.86), r.range(-0.16, 0.75), r.range(-0.76, 0.76));
                let p = end + off;
                m.cone(end, p, 0.034, 0.011, 5, 0x523d2d, WOOD);
                let tone = if autumn {
                    if j % 2 == 0 {
                        0xb84324
                    } else {
                        0xec8e2c
                    }
                } else if j % 2 == 0 {
                    0x689333
                } else {
                    0x94ad38
                };
                let col = tint(tone, r.range(0.52, 1.17));
                m.ellipsoid(p, vec(0.66, 0.38, 0.59), col, NEEDLES, 8);
                for _ in 0..65 {
                    let d = vec(r.range(-1., 1.), r.range(-1., 1.), r.range(-1., 1.)).normalize();
                    let b = p + d * vec(0.7, 0.44, 0.7) * r.range(0.81, 1.22);
                    let w = vec(-d.z, 0.31, d.x) * 0.076;
                    m.tri(
                        b + w,
                        b - w,
                        b + d * 0.23 - Y * 0.09,
                        tint(col, r.range(0.84, 1.38)),
                        LEAF,
                    );
                }
            }
        }
    });
}

pub fn rock(m: &mut Set, p: V, s: V, r: &mut Rng) {
    let c = tint(0x787268, r.range(0.63, 1.28));
    let top = p + Y * s.y;
    let mut prev = p + X * s.x;
    let mut high = prev.lerp(top, 0.51);
    for i in 1..=9 {
        let a = TAU * i as f32 / 9.;
        let b = p + vec(a.cos(), r.range(-0.16, 0.17), a.sin()) * s * r.range(0.79, 1.19);
        let end = b.lerp(top, r.range(0.35, 0.67)) + Y * (s.y * 0.21);
        m.quad([prev, high, end, b], c, ROCK);
        m.tri(high, top, end, if r.next() < 0.41 { 0x75804a } else { c }, ROCK);
        m.tri(prev, b, p - Y * (0.83 * s.y), tint(c, 0.73), ROCK);
        high = end;
        prev = b;
    }
}

pub fn grass(m: &mut Set, p: V, s: f32, c: u32, r: &mut Rng) {
    for _ in 0..9 {
        let a = r.next() * TAU;
        let d = vec(a.cos(), 0., a.sin());
        let foot = p + d * r.range(0.01, 0.41) * s;
        let tip = foot + (Y * r.range(0.41, 1.18) + d * r.range(0.12, 0.98)) * s;
        m.blade(
            foot,
            tip,
            d.cross(Y) * (0.078 * s),
            tint(c, 0.36),
            tint(c, r.range(0.73, 1.4)),
        );
    }
}

pub fn thicket(m: &mut Set, center: V, span: V, count: usize, dry: bool) {
    let mut r = Rng(47721 + (center.length() * 182.) as u32);
    for _ in 0..count {
        let p = center + span * vec(r.range(-0.5, 0.5), 0., r.range(-0.5, 0.5));
        let h = r.range(0.095, 0.52);
        let col = if dry {
            0xd69d47
        } else if r.next() < 0.75 {
            0xb6cc4f
        } else {
            0x609653
        };
        grass(m, p, h, col, &mut r);
        if r.next() < 0.075 {
            let b = p + vec(0.13, h * 1.4, -0.02);
            m.rod(p, b, 0.008, 0x779134, LEAF);
            if dry {
                m.cone(b - Y * 0.02, b + vec(0.16, 0.06, 0.), 0.036, 0.008, 5, 0xf9ce7c, LEAF);
            } else {
                let c = if r.next() < 0.55 { 0xffefc8 } else { 0xf8ab33 };
                for j in 0..5 {
                    let a = j as f32 * TAU / 5.;
                    let w = vec(a.sin(), a.cos(), 0.34);
                    m.tri(
                        b,
                        b + w * 0.085,
                        b + vec((a + 0.92).sin(), (a + 0.92).cos(), 0.45) * 0.06,
                        c,
                        LEAF,
                    )
                }
            }
        }
    }
}

pub fn bank(m: &mut Set, z: f32, y: f32, dry: bool) {
    let mut r = Rng(79734);
    m.block(
        vec(0., y - 0.7, z - 7.),
        vec(46., 1.4, 14.),
        if dry { 0x95754b } else { 0x526e37 },
        BED,
    );
    for i in -31..31 {
        let x = i as f32 * 0.49;
        let s = r.range(0.31, 0.86);
        rock(
            m,
            vec(x, y - 0.27, z + r.range(-0.21, 0.2)),
            vec(s, s * 0.69, s * 0.82),
            &mut r,
        );
    }
    thicket(m, vec(0., y, z - 0.82), vec(29., 0., 1.64), 720, dry);
    for side in [-1., 1.] {
        maple(m, vec(side * 8.5, y, z - 2.3), 1.48, side < 0.);
    }
}

pub fn debris(m: &mut Set, p: V, w: f32, d: f32, ash: bool) {
    let mut r = Rng(7035);
    for _ in 0..342 {
        let base = p + vec(w * r.range(-0.5, 0.5), 0., d * r.range(-0.5, 0.5));
        let s = r.range(0.008, 0.081);
        if ash {
            let a = base + vec(0.036, s * 1.77, 0.01);
            m.cone(base, a, 0.014, 0.006, 4, 0x392a26, ASH);
        } else if r.next() < 0.5 {
            rock(m, base - Y * s * 0.1, vec(s, s * 0.44, s * 0.72), &mut r);
        } else {
            let a = r.next() * TAU;
            let b = vec(a.cos(), 0.08, a.sin()) * s;
            let c = b.cross(Y) * 0.31;
            m.quad(
                [base - b, base + c + Y * 0.008, base + b, base - c],
                tint(0xbf782a, r.range(0.62, 1.22)),
                LEAF,
            );
        }
    }
}
