//! Working parts of the irrigation system.
use super::*;

pub fn gate(m: &mut Set, open: f32) {
    for i in 0..7 {
        m.block(
            vec(-0.375, 0.05 + open + i as f32 * 0.178, -1.41),
            vec(1.94, 0.171, 0.145),
            if i % 2 == 0 { 0x774623 } else { 0x935331 },
            WOOD,
        )
    }
    for s in [-1., 1.] {
        let x = -0.375 + s * 1.019;
        m.block(vec(x, 0.728, -1.41), vec(0.217, 3., 0.33), 0x55331c, WOOD);
        m.block(vec(x, 0.663, -1.41), vec(0.26, 0.22, 0.377), 0x463631, METAL);
        let a = vec(x - s * 0.411, 1.196 + open, -1.41);
        m.rod(a, a + Y * (0.99 - open), 0.027, 0x9e713c, BAMBOO);
        m.block(
            vec(x - s * 0.33, 0.59 + open, -1.315),
            vec(0.11, 1.23, 0.05),
            0x352821,
            METAL,
        );
    }
    m.block(vec(-0.375, 2.11, -1.41), vec(2.8, 0.192, 0.39), 0x65381f, WOOD);
}

pub fn cascade(m: &mut Set, p: V, width: f32, fall: f32, t: f32) {
    if fall < 0.01 || width < 0.005 {
        return;
    }
    let edge = |x: f32, u: f32| {
        let offset = x * width;
        let v = t * 5. + offset * 14. - u * 9.;
        let wave = 0.009 * v.sin() + 0.012 * (v * 2.).sin();
        p + vec(
            offset * (1. + u * 0.078),
            -fall * u * u,
            0.49 * u + wave * width.min(1.),
        )
    };
    for i in 0..27 {
        let a = i as f32 / 27. - 0.5;
        for j in 0..8 {
            let b = j as f32 / 8.;
            m.quad(
                [
                    edge(a, b),
                    edge(a + 1. / 27., b),
                    edge(a + 1. / 27., b + 0.125),
                    edge(a, b + 0.125),
                ],
                if i % 7 == 0 { 0x85c9cc } else { 0x69b4b7 },
                STREAM,
            )
        }
    }
    spray(m, p + vec(0., -fall, 0.51), t, width, 0.268, 97);
    let mut rng = Rng(71103);
    for _ in 0..63 {
        let d = rng.range(-0.54, 0.54);
        let u = (rng.next() + t * 1.41).fract();
        let a = edge(d, u) + Z * 0.018;
        let b = edge(d, (u + 0.064).min(1.)) + Z * 0.019;
        m.cone(a, b, 0.009, 0.004, 4, 0xbdedf1, FOAM);
    }
}

pub fn spray(m: &mut Set, p: V, t: f32, w: f32, h: f32, n: i32) {
    let mut r = Rng(348153);
    for _ in 0..n {
        let u = (r.next() + t * r.range(1.35, 2.6)).fract();
        let size = r.range(0.009, 0.031) * (1. - u * 0.71);
        let point = p + vec(
            r.range(-w, w) * 0.55,
            r.range(h * 0.21, h) * arc(0., 1., u),
            r.range(-0.07, 0.4) * u,
        );
        m.ellipsoid(point, vec(size, size * 1.24, size), 0xd4f0e8, FOAM, 8)
    }
}

pub fn bell(m: &mut Set, p: V, angle: f32, clapper: f32, s: f32) {
    m.group(p, Z * angle, s, |m| {
        m.rod(V::ZERO, -Y * 0.253, 0.015, 0x732313, MAT);
        m.group(-Y * 0.241, X * 1.57, 1., |m| {
            m.ring(V::ZERO, 0.049, 0.016, 0xd5974f, METAL)
        });
        m.lathe(
            &[
                (0., -0.259),
                (0.13, -0.275),
                (0.238, -0.344),
                (0.306, -0.472),
                (0.322, -0.602),
                (0.37, -0.729),
                (0.361, -0.757),
                (0.317, -0.748),
                (0.269, -0.566),
                (0.214, -0.416),
                (0., -0.331),
            ],
            0.,
            TAU,
            42,
            0x1d786d,
            CLAY,
        );
        for (h, r) in [(0.738, 0.352), (0.673, 0.344), (0.341, 0.228)] {
            m.ring(-Y * h, r, 0.019, 0xe4ab51, METAL)
        }
        for i in 0..8 {
            let a = i as f32 * TAU / 8.;
            let d = vec(a.sin(), 0., a.cos());
            m.orb(d * 0.316 - Y * 0.542, V::ONE * 0.031, 0xdf9638, METAL);
        }
        if clapper > 0. {
            m.group(-Y * 0.376, Z * (angle * 1.63), 1., |m| {
                m.rod(V::ZERO, -Y * 0.631, 0.013, 0xaf371a, MAT);
                m.orb(-Y * 0.474, vec(0.076, 0.112, 0.071), 0xd2862e, METAL);
                m.group(-Y * 0.63, Z * angle, 1., |m| {
                    let e = vec(0.105, 0., 0.019);
                    let b = vec(-0.237 * angle, -0.52, 0.096);
                    m.quad([-e, e, b + e, b - e], 0xffe5ad, PLASTER);
                    m.beam(Z * 0.013, b + Z * 0.013, 0.014, 0.03, 0xc2451e, MAT);
                    m.beam(b * 0.77 - e, b * 0.77 + e, 0.021, 0.036, 0xbe4415, MAT);
                })
            });
        }
    });
}

pub const HIGH: f32 = 0.448;
pub const LOW: f32 = -1.031;
pub fn bridge(m: &mut Set) {
    for s in [-1., 1.] {
        m.block(vec(s * 4.45, -0.624, 0.), vec(3.98, 1.97, 3.1), 0x917455, ROCK);
        m.block(vec(s * 4.45, 0.398, 0.), vec(3.98, 0.1, 3.1), 0x83623e, BED);
        for z in [-1.38, 1.38] {
            for i in 0..6 {
                m.block(
                    vec(s * (2.98 + i as f32 * 0.6), -0.49, z),
                    vec(0.576, 1.71, 0.317),
                    0x635b4e,
                    ROCK,
                )
            }
        }
        hills::thicket(m, vec(s * 4.3, HIGH, -1.01), vec(3.2, 0., 0.94), 144, false);
        village::lantern(m, vec(s * 3.66, 1.86, -0.81), 0.745);
        m.rod(
            vec(s * 3.66, 0.41, -0.81),
            vec(s * 3.66, 1.87, -0.81),
            0.055,
            0x794c27,
            BAMBOO,
        );
    }
}
pub fn kiln_bridge(m: &mut Set) {
    for s in [-1., 1.] {
        let center = vec(1.23 * s, LOW, 0.04);
        m.group(center, X * (-PI * 0.5), 1., |m| {
            m.lathe(
                &[
                    (1.31, -0.68),
                    (1.31, 0.68),
                    (1.043, 0.68),
                    (1.043, -0.68),
                    (1.31, -0.68),
                ],
                -1.57,
                1.57,
                38,
                0xa84e27,
                CLAY,
            );
            for i in 0..17 {
                let b = -1.57 + i as f32 * PI / 17.;
                let a = b + 0.008;
                let e = b + PI / 17.;
                m.lathe(
                    &[(1.32, -0.702), (1.014, -0.702), (1.014, -0.67)],
                    a,
                    e,
                    4,
                    if i == 8 {
                        0xdf9547
                    } else {
                        tint(0xc36a32, 1. + 0.11 * (b * 14.).sin())
                    },
                    CLAY,
                )
            }
            m.arc(-Y * 0.711, 1.067, 0.028, -1.57, 1.57, 38, 0xf2b454, CLAY);
        })
    }
    for i in -8..=8 {
        m.block(
            vec(i as f32 * 0.308, HIGH - 0.106, 0.021),
            vec(0.302, 0.209, 1.46),
            if i % 2 == 0 { 0xa56440 } else { 0xbb7141 },
            CLAY,
        );
    }
    for z in [-0.678, 0.721] {
        m.block(vec(0., HIGH - 0.11, z), vec(5.14, 0.039, 0.063), 0x573329, WOOD)
    }
    for x in [-2.3, 0., 2.3] {
        m.block(vec(x, -0.68, 0.), vec(0.47, 0.68, 1.43), 0x7f4530, ROCK);
    }
}
