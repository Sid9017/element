//! Characters share one scale. Pivots are at the feet or bottom of the
//! vessel so that a nod, a foot plant and a tipped bowl stay in contact.
use super::*;

const IVORY: u32 = 0xf6db9a;
const LINE: u32 = 0x18625e;

const RED: u32 = 0xc33715;

// Unit profiles in head space. Each face is painted in surface coordinates
// before the same perspective transform as the rest of the body.
fn portrait(m: &mut Set, center: V, r: f32, material: f32, time: f32) {
    m.group(center, V::ZERO, r, |m| {
        patch(
            m,
            76,
            58,
            material,
            |u, v| {
                let a = u * TAU;
                let (y, rad) = (PI * (v - 0.5)).sin_cos();
                let (s, c) = a.sin_cos();
                let mut width = rad;
                let mut h = y;
                let mut depth = rad;
                if material == SPROUT {
                    width *= 1. - 0.185 * y;
                    depth *= 0.939 - 0.17 * y;
                    h = 1.028 * y + 0.139 * y.max(0.).powi(6);
                } else if material == PUFF {
                    let fringe = (a * 7. + time * 1.64).sin() * (rad * 2.4).sin();
                    let lobes = 0.068 * (s.atan2(y) * 11. + time * 0.434).cos();
                    let scallop = (lobes + fringe * 0.034) * (1. - ease(0.05, 0.81, c * rad));
                    width *= 1. + scallop;
                    h *= 0.989 + scallop;
                    h += y.max(0.).powi(22) * 0.117;
                    depth *= 0.82 + scallop;
                } else if material == CARRIER {
                    width *= 1.008 - 0.116 * y;
                    depth *= 0.928 - 0.104 * y;
                    h *= 0.862;
                } else {
                    h *= 1.07;
                    depth *= 0.929;
                }
                vec(s * width, h, c * depth)
            },
            |_, _| if material == SPROUT { IVORY } else { 0xfff1d3 },
        );
    })
}
pub fn shoot(m: &mut Set, p: V, s: f32, t: f32) {
    if s < 0.01 {
        return;
    }
    m.group(p, Z * ((t * 3.).cos() * 0.085), s, |m| {
        m.cord(
            V::ZERO,
            vec(-0.04, 0.17, 0.),
            vec(0.02, 0.34, 0.),
            0.018,
            0x689834,
            LEAF,
        );
        for side in [-1., 1.] {
            let point = |u: f32, w: f32| {
                let x = 0.39 * side * u;
                let y = 0.26 + (0.164 + 0.064 * side) * u + 0.093 * (PI * u).sin();
                vec(
                    x + 0.012,
                    y - 0.033 * w.abs() + w * 0.086,
                    0.12 * (u - 1.) * side - w * 0.12,
                )
            };
            let mut mid = point(0., 0.);
            for i in 0..11 {
                let a = i as f32 / 11.;
                let b = (i + 1) as f32 / 11.;
                let w = (a * PI).sin().max(0.).sqrt();
                let v = (b * PI).sin().max(0.).sqrt();
                for k in [-1., 1.] {
                    m.quad(
                        [mid, point(a, w * k), point(b, v * k), point(b, 0.)],
                        if k > 0. { 0x74a72e } else { 0xa2c741 },
                        LEAF,
                    );
                }
                let next = point(b, 0.);
                m.rod(mid, next, 0.006, 0x4a7524, LEAF);
                mid = next;
            }
        }
    });
}

pub fn sprout(m: &mut Set, p: V, t: f32, yaw: f32, lean: f32, reach: V) {
    for s in [-1., 1.] {
        m.orb(p + vec(0.15 * s, 0.063, 0.043), vec(0.117, 0.067, 0.167), 0x496237, MAT)
    }
    let a = 0.014 * (t * 4.).sin();
    m.group(
        p + Y * (0.434 + a),
        vec(lean, yaw, -0.05 + 0.036 * (t * 3.).sin()),
        1.,
        |m| {
            portrait(m, V::ZERO, 0.399, SPROUT, t);
            m.arc(-Y * 0.274, 0.323, 0.047, 0., TAU, 34, 0xb6301a, MAT);
            m.tri(
                vec(-0.219, -0.275, 0.264),
                vec(0.182, -0.272, 0.307),
                vec(0.046, -0.392, 0.314),
                0xe54a25,
                MAT,
            );
            shoot(m, vec(0., 0.423, 0.), 0.91, t + lean);
        },
    );
    for s in [-1., 1.] {
        // Keep both shoulder sockets on their own side of the torso.
        // The hands meet below the eyes, then pass the grain to the right.
        let a = p + vec(s * 0.312, 0.309, 0.091);
        let rest = a + vec(s * 0.109, -0.043 + 0.023 * (t * 4.).sin(), 0.051);
        let hold = if reach == V::ZERO {
            0.
        } else {
            let present = ease(-0.26, -0.05, (reach.x - p.x) * s);
            let release = if t < 12. { ease(9.52, 9.02, t) } else { 1. };
            present * release
        };
        let h = rest.lerp(reach + vec(s * 0.072, -0.044, -0.014), hold);
        let elbow = a.lerp(h, 0.55) + vec(s * 0.036, -0.043, 0.068 * hold);
        m.cone(a, elbow, 0.077, 0.064, 16, 0xe9b866, MAT);
        m.orb(elbow, V::ONE * 0.059, 0xe9b866, MAT);
        m.cone(elbow, h, 0.059, 0.054, 16, 0xffc979, MAT);
        m.orb(h, vec(0.088, 0.094, 0.094), 0xf4c675, MAT);
    }
}

pub fn puff(m: &mut Set, p: V, t: f32, s: f32, angle: f32) {
    m.group(p, vec(0.01, angle, 0.056 * (t * 4.).cos()), s, |m| {
        for side in [-1., 1.] {
            m.orb(vec(side * 0.115, 0.045, 0.023), vec(0.086, 0.057, 0.124), 0x863e27, MAT)
        }
        portrait(m, Y * 0.435, 0.393, PUFF, t);
        m.rod(vec(0.02, 0.074, 0.22), vec(-0.065, -0.036, 0.29), 0.032, RED, MAT)
    });
}

pub fn basket(m: &mut Set, p: V, rot: f32, full: bool) {
    m.group(p, vec(0., 0.15, rot), 1., |m| {
        m.lathe(
            &[
                (0., 0.01),
                (0.31, 0.01),
                (0.426, 0.406),
                (0.395, 0.405),
                (0.291, 0.08),
                (0., 0.08),
            ],
            0.,
            TAU,
            28,
            0x9b5e25,
            BAMBOO,
        );
        for i in 0..20 {
            let a = TAU * i as f32 / 20.;
            let d = vec(a.sin(), 0., a.cos());
            m.cone(d * 0.31, d * 0.431 + Y * 0.421, 0.017, 0.017, 5, 0xe1a340, BAMBOO);
        }
        for i in 0..7 {
            let u = i as f32 / 6.;
            m.arc(
                Y * (0.019 + u * 0.39),
                0.321 + 0.112 * u,
                if i == 6 { 0.028 } else { 0.013 },
                0.,
                TAU,
                24,
                0xd29540,
                BAMBOO,
            )
        }
        if full {
            for i in 0..3 {
                m.group(
                    Y * (0.31 + i as f32 * 0.101),
                    vec(1.57, 0.31 + i as f32 * 0.069, 0.),
                    0.69,
                    tile,
                );
            }
        }
    });
}

pub fn carrier(m: &mut Set, p: V, t: f32, step: f32) {
    m.group(p, Y * 0.51, 1., |m| {
        for s in [-1., 1.] {
            m.orb(
                vec(0.176 * s, 0.097 + 0.068 * (s * step).max(0.), 0.169 * s * step),
                vec(0.15, 0.127, 0.185),
                0x703828,
                MAT,
            );
            m.orb(vec(0.278 * s, 0.829, -0.037), vec(0.142, 0.136, 0.107), 0x833517, MAT);
        }
        portrait(m, Y * 0.486, 0.548, CARRIER, t);
        m.cord(
            vec(-0.528, 0.688, 0.096),
            vec(-0.379, 0.109, 0.71),
            vec(0.064, 0.024, 0.147),
            0.026,
            0x674025,
            WOOD,
        );
        m.cord(
            vec(-0.434, 0.426, 0.152),
            vec(-0.588, 0.345, 0.294),
            vec(-0.363, 0.284, 0.376),
            0.079,
            0xad4a22,
            MAT,
        );
    });
}

pub fn potter(m: &mut Set, p: V, t: f32) {
    m.group(p, Y * (-0.29), 1., |m| {
        m.orb(Y * 0.37, vec(0.439, 0.41, 0.35), 0x3f465a, MAT);
        portrait(m, Y * 0.786, 0.362, POTTER, t);
        m.tri(
            vec(-0.227, 0.561, 0.281),
            vec(0.184, 0.568, 0.312),
            vec(0., 0.31, 0.419),
            0xe5d3b0,
            MAT,
        );
        m.cone(Y * 1.02, Y * 1.43, 0.688, 0.047, 30, 0xc68a43, BAMBOO);
        for i in 0..5 {
            m.ring(
                Y * (1.015 + i as f32 * 0.064),
                0.683 - i as f32 * 0.098,
                0.012,
                0x81441c,
                BAMBOO,
            )
        }
        m.rod(vec(0.39, 0., 0.28), vec(0.52, 1.22, 0.28), 0.039, 0x652b12, WOOD);
        m.orb(vec(0.465, 0.69, 0.28), V::ONE * 0.091, 0xe6a054, MAT);
    });
}

pub fn seed(m: &mut Set, p: V, rot: f32) {
    m.group(p, vec(-0.14, 0.27, rot), 1., |m| {
        m.orb(V::ZERO, vec(0.149, 0.067, 0.061), 0xf59516, MAT);
        m.cone(X * 0.087, X * 0.214 + Y * 0.014, 0.046, 0.004, 8, 0xffc74a, LEAF);
        m.cord(
            -X * 0.136 + Z * 0.019,
            vec(0., 0.071, 0.079),
            X * 0.135,
            0.009,
            0xffdf64,
            MAT,
        );
        m.cord(
            -X * 0.12 + Z * 0.015,
            vec(0.04, -0.09, 0.108),
            X * 0.1,
            0.004,
            0xa14a0e,
            MAT,
        );
    })
}

pub const NOTCH: V = V {
    x: 0.285,
    y: 0.433,
    z: 0.684,
};
pub fn bowl(m: &mut Set) {
    let body = 0xf1c992;
    m.lathe(
        &[
            (0., 0.01),
            (318. / 1000., 0.01),
            (0.326, 0.078),
            (0.443, 0.118),
            (0.591, 0.213),
            (0.702, 0.33),
            (0.747, 0.438),
            (0.693, 0.438),
            (0.637, 0.339),
            (0.543, 0.251),
            (0.415, 0.186),
            (0.31, 0.146),
            (0., 0.146),
        ],
        0.,
        TAU,
        88,
        body,
        CLAY,
    );
    // Two radial cuts make an actual missing section in the rim.
    let a = 0.585;
    let b = TAU + 0.205;
    m.lathe(
        &[
            (0.747, 0.438),
            (0.795, 0.606),
            (0.79, 0.628),
            (0.739, 0.628),
            (0.693, 0.438),
        ],
        a,
        b,
        84,
        body,
        CLAY,
    );
    for t in [a, b] {
        let d = vec(t.sin(), 0., t.cos());
        m.quad(
            [
                d * 0.693 + Y * 0.438,
                d * 0.747 + Y * 0.438,
                d * 0.795 + Y * 0.628,
                d * 0.739 + Y * 0.628,
            ],
            0xaa6035,
            CLAY,
        )
    }
    m.arc(Y * 0.616, 0.767, 0.031, a, b, 84, 0x603924, CLAY);
    m.arc(Y * 0.572, 0.79, 0.009, a, b, 84, 0xcd7b29, CLAY);
    m.ring(Y * 0.435, 0.731, 0.027, LINE, CLAY);
    m.ring(Y * 0.112, 0.433, 0.012, LINE, CLAY);
    m.ring(Y * 0.033, 0.32, 0.014, 0x79381c, CLAY);
    for j in 0..9 {
        let p = |i: f32, h: f32, r: f32| {
            let a = (j as f32 + i) * TAU / 9.;
            vec(a.sin() * r, h, a.cos() * r)
        };
        let a = p(-0.5, 0.409, 0.748);
        let b = p(0., 0.256, 0.64);
        let c = p(0.5, 0.409, 0.748);
        m.cord(a, p(-0.38, 0.285, 0.727), b, 0.012, LINE, CLAY);
        m.cord(b, p(0.38, 0.285, 0.727), c, 0.012, LINE, CLAY);
        m.orb(p(0., 0.351, 0.717), vec(0.032, 0.028, 0.032), 0xba6723, CLAY);
    }
    m.cord(
        vec(-0.29, 0.167, 0.1),
        vec(0.26, 0.146, 0.07),
        vec(0.41, 0.214, 0.209),
        0.016,
        LINE,
        CLAY,
    );
}

pub fn bow(m: &mut Set, p: V, loose: f32) {
    for s in [-1., 1.] {
        let q = p + vec(0.19 * s, 0.123, 0.03) * (1. - loose);
        if loose < 0.97 {
            m.cord(p, q + X * s * 0.086, q, 0.015, RED, MAT);
            m.cord(q, q - Y * 0.14, p, 0.015, RED, MAT);
        }
        m.cord(
            p,
            p + vec(0.081 * s, -0.096, 0.02),
            p + vec(0.137 * s, -0.239, 0.078),
            0.015,
            RED,
            MAT,
        );
    }
    m.orb(p, V::ONE * 0.049, RED, MAT);
}

pub fn tile(m: &mut Set) {
    m.lathe(
        &[
            (0.48, -0.33),
            (0.48, 0.33),
            (0.395, 0.33),
            (0.395, -0.33),
            (0.48, -0.33),
        ],
        -1.41,
        1.41,
        28,
        0xb85129,
        CLAY,
    );
    for y in [-0.315, 0.315] {
        m.arc(Y * y, 0.456, 0.049, -1.41, 1.41, 28, 0xdb8444, CLAY);
    }
    for j in -1..=1 {
        let point = |i: usize| {
            let a = TAU * i as f32 / 6.;
            let b = j as f32 * 0.79 + a.cos() * 0.48;
            vec(0.491 * b.sin(), 0.21 * a.sin(), 0.491 * b.cos())
        };
        for i in 0..6 {
            m.rod(point(i), point(i + 1), 0.013, 0xffc762, CLAY)
        }
    }
}

pub fn ground_clearance(angle: f32) -> f32 {
    let (sin, cos) = angle.sin_cos();
    [
        (0.32, 0.01),
        (0.443, 0.112),
        (0.591, 0.21),
        (0.702, 0.33),
        (0.754, 0.41),
        (0.795, 0.606),
    ]
    .into_iter()
    .map(|(r, y)| r * sin - y * cos)
    .fold(0., f32::max)
        + 0.007
}
