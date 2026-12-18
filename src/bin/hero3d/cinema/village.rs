//! Timber joinery, ceramic roof caps, shutters and the apron of the mill.
use super::*;

pub fn house(m: &mut Set, p: V, yaw: f32, scale: f32, lit: bool) {
    m.group(p, Y * yaw, scale, |m| {
        m.block(Y * 0.07, vec(3.5, 0.34, 2.8), 0x554c40, ROCK);
        m.block(Y * 1.03, vec(3.15, 1.68, 2.28), 0xe0bd89, PLASTER);
        for x in [-1.58, -0.63, 0.63, 1.58] {
            for z in [-1.15, 1.15] {
                m.block(vec(x, 1., z), vec(0.13, 1.9, 0.13), 0x512b1d, WOOD);
            }
        }
        for s in [-1., 1.] {
            for y in [0.34, 1.46, 1.84] {
                m.block(vec(0., y, s * 1.165), vec(3.46, 0.124, 0.14), 0x73422b, WOOD);
            }
            let x = s * 1.11;
            m.block(
                vec(x, 1., 1.154),
                vec(0.78, 0.73, 0.034),
                if lit { 0xf99a3a } else { 0x57362a },
                if lit { GLOW } else { WOOD },
            );
            for i in -2..=2 {
                m.block(
                    vec(x + i as f32 * 0.145, 1., 1.2),
                    vec(0.038, 0.8, 0.048),
                    0x623725,
                    WOOD,
                )
            }
            m.block(vec(x, 1., 1.2), vec(0.84, 0.046, 0.05), 0x542f20, WOOD);
            m.tri(
                vec(-1.56, 1.8, s * 1.14),
                vec(0., 2.94, s * 1.14),
                vec(1.56, 1.8, s * 1.14),
                0x9b5730,
                WOOD,
            );
            m.block(vec(0., 2.26, s * 1.17), vec(0.115, 1.08, 0.15), 0x452c24, WOOD);
            // Curved eaves, stepped shingles and prominent end caps.
            for j in 0..4 {
                let foot = |u: f32| vec(s * u * 2.12, 2.99 - 1.82 * u + 0.59 * u * u, 0.);
                let a = foot(j as f32 * 0.25);
                let b = foot((j + 1) as f32 * 0.25);
                let color = if yaw < -0.1 { 0x465a5c } else { 0x314750 };
                m.beam(a, b, 0.14, 3.16, color, ROCK);
                m.beam(
                    a + Z * 1.58 - Y * 0.09,
                    b + Z * 1.58 - Y * 0.09,
                    0.17,
                    0.13,
                    0x653226,
                    WOOD,
                );
                for i in -7..=7 {
                    let off = Z * (i as f32 * 0.217) + Y * 0.059;
                    m.cone(a + off, b + off, 0.057, 0.073, 6, tint(color, 1.24), CLAY);
                }
            }
        }
        for i in -3..=3 {
            m.block(
                vec(i as f32 * 0.157, 0.88, 1.18),
                vec(0.15, 1.25, 0.055),
                tint(0x794329, 1. + 0.12 * (i as f32 * 4.1).sin()),
                WOOD,
            )
        }
        m.rod(vec(0., 3., -1.77), vec(0., 3., 1.77), 0.134, 0x384951, CLAY);
        m.block(vec(0., 0.26, 1.46), vec(2.03, 0.19, 0.54), 0x654028, WOOD);
        m.block(vec(0., 0.12, 1.73), vec(2.24, 0.19, 0.39), 0x776355, ROCK);
        lantern(m, vec(-1.47, 1.57, 1.63), 0.68)
    });
}

pub fn lantern(m: &mut Set, p: V, s: f32) {
    m.group(p, V::ZERO, s, |m| {
        m.rod(Y * 0.14, -Y * 0.24, 0.025, 0x46271a, WOOD);
        m.orb(-Y * 0.5, vec(0.235, 0.33, 0.235), 0xfb6922, GLOW);
        for i in -3..=3 {
            let u = i as f32 * 0.26;
            m.arc(
                Y * (-0.5 + 0.33 * u),
                0.235 * (1. - u * u).sqrt(),
                0.012,
                0.,
                TAU,
                14,
                0x9a3418,
                WOOD,
            );
        }
        for y in [-0.19, -0.81] {
            m.rod(Y * (y - 0.041), Y * (y + 0.041), 0.13, 0x432620, METAL);
        }
        m.cone(-Y * 0.84, -Y * 1.12, 0.019, 0.07, 7, 0xca4a17, MAT)
    });
}

pub fn row(m: &mut Set, y: f32, lit: bool) {
    for (x, z, a, s) in [
        (-10., -7.8, 0.35, 1.3),
        (-6.45, -5.7, 0.76, 1.29),
        (-2.05, -7.8, -0.54, 0.82),
        (0.91, -9.4, 0.135, 0.72),
        (8.2, -6.7, -0.51, 1.27),
        (11.9, -8.8, -0.27, 1.07),
    ] {
        house(m, vec(x, y, z), a, s, lit)
    }
    for i in -13..13 {
        let a = vec(i as f32 * 1.15, y, -3.39);
        m.rod(a, a + Y * 0.89, 0.058, 0x6d4e30, BAMBOO);
        for h in [0.34, 0.67] {
            m.rod(a + Y * h, a + Y * h + X * 1.16, 0.036, 0x967445, BAMBOO)
        }
    }
}

pub fn wheel(m: &mut Set, p: V, scale: f32, angle: f32) {
    m.group(p, Y * (-0.29), scale, |m| {
        for s in [-1., 1.] {
            for x in [-0.73, 0.73] {
                m.beam(
                    vec(x, -2.32, s * 0.58),
                    vec(0., 0.09, s * 0.58),
                    0.16,
                    0.18,
                    0x533225,
                    WOOD,
                );
            }
            m.block(vec(0., -0.39, s * 0.58), vec(0.86, 0.12, 0.21), 0x6c4528, WOOD);
        }
        m.rod(-Z * 1.21, Z * 0.87, 0.13, 0x38322b, METAL);
        m.group(V::ZERO, Z * angle, 1., |m| {
            for s in [-1., 1.] {
                m.group(Z * (0.329 * s), X * 1.5707964, 1., |m| {
                    m.lathe(
                        &[
                            (1.68, -0.054),
                            (1.68, 0.054),
                            (1.54, 0.054),
                            (1.54, -0.054),
                            (1.68, -0.054),
                        ],
                        0.,
                        TAU,
                        48,
                        0x8c5030,
                        WOOD,
                    );
                    m.ring(Y * (s * 0.052), 1.57, 0.027, 0x443329, METAL);
                });
                m.rod(Z * (0.29 * s), Z * (0.44 * s), 0.28, 0x9b5e30, WOOD);
            }
            for i in 0..20 {
                let a = i as f32 * TAU / 20.;
                let v = vec(a.sin(), a.cos(), 0.);
                let u = v.cross(Z);
                if i % 2 == 0 {
                    m.beam(v * 0.1, v * 1.66, 0.11, 0.145, 0x66361f, WOOD);
                    m.rod(v * 1.61 + Z * 0.36, v * 1.61 + Z * 0.415, 0.043, 0xe4ad5f, METAL);
                }
                m.beam(v * 1.5, v * 1.84 + u * 0.07, 0.068, 0.72, 0x87502e, WOOD);
            }
        })
    });
}

pub fn quay(m: &mut Set, p: V, w: f32, d: f32) {
    let mut r = Rng(6019);
    for i in 0..(d / 0.35).ceil() as i32 {
        let z = d * 0.5 - i as f32 * 0.35 - 0.175;
        let b = p + Z * z;
        let edge = r.range(-0.061, 0.051);
        m.block(
            b - Y * 0.09 + X * edge,
            vec(w, 0.18, 0.34),
            tint(0x9a5d36, r.range(0.84, 1.15)),
            WOOD,
        );
        for s in [-1., 1.] {
            let a = b + X * s * (w * 0.5 - 0.18);
            m.rod(a - Y * 0.01, a + Y * 0.004, 0.026, 0x382c25, METAL)
        }
    }
    for s in [-1., 1.] {
        m.block(
            p + X * s * (w * 0.5 - 0.23) - Y * 0.24,
            vec(0.19, 0.17, d),
            0x573626,
            WOOD,
        );
        for z in [-0.36, 0.36] {
            let a = p + vec(s * (w * 0.5 - 0.23), 0., z * d);
            m.rod(a - Y * 2., a + Y * 0.11, 0.134, 0x583420, WOOD);
        }
    }
}

// The opening and closing shots share all fixed geometry down to the stones.
pub fn fields(m: &mut Set, wet: bool) {
    hills::bank(m, -1.86, 0.12, !wet);
    row(m, 0.12, wet);
    m.block(vec(0., -0.58, 3.2), vec(39., 1., 14.), 0xc18946, DIRT);
    if wet {
        m.water(Z * 4., 32., 14.)
    }
    let mut r = Rng(3415);
    for i in -4..=4 {
        let x = i as f32 * 3.57;
        m.block(vec(x, -0.1, 4.35), vec(0.39, 0.43, 12.55), 0x735533, BED);
        for _ in 0..122 {
            let p = vec(x + r.range(-0.14, 0.14), 0.102, r.range(-1.76, 10.46));
            let c = if wet { 0x9abc43 } else { 0xd59b42 };
            hills::grass(m, p, r.range(0.06, 0.34), c, &mut r);
        }
        for a in 1..7 {
            for b in 0..20 {
                let p = vec(
                    x + 0.519 * a as f32 + r.range(-0.096, 0.096),
                    -0.085,
                    b as f32 * 0.58 - 1.37,
                );
                if wet {
                    let h = r.range(0.279, 0.512);
                    if !(i == -1 && (2.65..4.66).contains(&p.z)) {
                        hills::grass(m, p, h, 0xa4d745, &mut r)
                    }
                } else {
                    hills::grass(m, p, r.range(0.06, 0.16), 0xc69146, &mut r)
                }
            }
        }
    }
    for i in -16..16 {
        let p = vec(0.68 * i as f32, -0.09, 1.34);
        hills::rock(m, p, vec(0.55, 0.26, 0.25), &mut r);
    }
    hills::maple(m, vec(-7.9, 0.08, 2.), 1.72, false);
    hills::maple(m, vec(8.64, 0., 2.), 1.51, true);
    for (x, z) in [(-5.8, 1.26), (6.4, 1.28)] {
        m.rod(vec(x, -0.18, z), vec(x, 3.46, z), 0.083, 0x6b5134, BAMBOO)
    }
    m.cord(
        vec(-5.8, 3.3, 1.26),
        vec(-6.7, 2., -1.),
        vec(-6.3, 3., -4.4),
        0.021,
        0x785133,
        WOOD,
    );
    lantern(m, vec(-5.8, 3.16, 1.26), 0.93);
    lantern(m, vec(6.4, 3.16, 1.28), 0.96);
}

pub fn homecoming(m: &mut Set, t: f32, wet: bool) {
    let elapsed = if wet { t - 96. } else { t };
    // A flock crossing the pass gives the stationary wheel its last motion.
    for i in 0..9 {
        let a = i as f32;
        let p = vec(
            -11.3 + 3.65 * elapsed - a * 0.91,
            5.5 + 0.71 * (a * 2.4).cos() + 0.42 * (t + a).sin(),
            -14.62 + a * 0.395,
        );
        for s in [-1., 1.] {
            let flap = 0.203 * (10. * t + 2.1 * a).sin();
            let k = p + vec(0.081, flap * 0.77, s * 0.238);
            m.tri(p - X * 0.11, p + X * 0.126, k, 0x292124, MAT);
            m.tri(k, k - X * 0.124, k + vec(-0.168, flap * 0.64, s * 0.26), 0x292124, MAT)
        }
    }
    if !wet {
        return;
    }
    let p = vec(
        -2.91 + elapsed * 0.483,
        0.052 + 0.03 * (t * 3.).sin(),
        3.087 + 0.166 * elapsed,
    );
    m.group(p, vec(0.04, 0.29, 0.063 * (t * 3.).sin()), 1., |m| {
        for s in [-1., 1.] {
            let a = vec(-0.613, 0.332, 0.);
            let b = vec(0.613, 0.332, 0.);
            let u = vec(-0.307, 0., s * 0.173);
            let v = vec(0.307, 0., s * 0.173);
            m.quad([a, b, v, u], if s < 0. { 0xdfc595 } else { 0xffedb9 }, PLASTER);
            m.tri(u, v, Y * 0.074, 0xe5cca7, PLASTER);
            m.tri(Y * 0.637, X * 0.381, -X * 0.381, 0xffedcc, PLASTER);
        }
    });
    m.ink(vec(0.182, 0.132, 1.24), 0.453, t, -0.31, 0.015, 0., 0.);
    cast::sprout(m, vec(-0.733, 0.148, 1.247), t, 0.59, 0.09, V::ZERO);
    props::spray(m, vec(2.51, 0.027, -0.302), t, 1.04, 0.291, 76);
}
