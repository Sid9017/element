//! The ceramic guardian. Cross sections run from the plastron to the forehead,
//! and from each shoulder to a webbed foot. Eyes, glaze, claws and scutes
//! follow those surfaces so they stay registered while the guardian moves.
use super::*;

const GOLD: u32 = 0xf6b858;
const BONE: u32 = 0xeabf78;
const PATINA: f32 = 20.;

fn power(x: f32, n: f32) -> f32 {
    x.signum() * x.abs().powf(n)
}
fn bump(x: f32) -> f32 {
    (-x * x).exp()
}

// Sections run FORWARD, from a socket inside the shell through the
// throat, round cheeks and muzzle. Columns are depth, width, centre,
// height above, height below. The throat is never extruded downwards.
const HEAD: [Section; 14] = [
    [-1.691, 0.694, 0., 0.473, 0.397],
    [-1.269, 0.665, -0.026, 0.465, 0.424],
    [-0.891, 0.591, -0.073, 0.456, 0.397],
    [-0.642, 0.548, -0.084, 0.486, 0.395],
    [-0.485, 0.696, -0.023, 0.601, 0.503],
    [-0.296, 0.871, 0.009, 0.714, 0.627],
    [-0.038, 1.013, 0.011, 0.786, 0.712],
    [0.214, 1.048, 0.014, 0.788, 0.717],
    [0.448, 0.984, 0.014, 0.727, 0.666],
    [0.660, 0.835, 0.008, 0.621, 0.575],
    [0.803, 0.644, -0.016, 0.481, 0.447],
    [0.914, 0.439, -0.041, 0.326, 318. / 1000.],
    [0.972, 0.211, -0.069, 0.169, 0.161],
    [0.991, 0.001, -0.088, 0.001, 0.001],
];

struct Head {
    raised: f32,
}
impl Head {
    fn skin(&self, u: f32, a: f32, anchor: V) -> V {
        let [z, w, mid, top, bottom] = section(&HEAD, u);
        let (s, c) = a.sin_cos();
        let x = w * power(s, 0.93);
        let y = mid + power(c, 0.94) * if c > 0. { top } else { bottom };
        let cheek = bump((y + 0.16) / 0.191) * bump((x.abs() - 0.539) / 0.207);
        let socket = bump((y - 0.073) / 0.213) * bump((x.abs() - 0.41) / 0.197);
        let jaw = bump((y + 0.207) / 0.216) * bump(x / 0.49);
        let relief = ease(6., 10., u) * (0.031 * cheek - 0.019 * socket + 0.024 * jaw);
        // Skin to a fixed chest socket in world space and a moving skull.
        // Each spinal section blends attachments, preserving the cross section.
        let blend = ease(0., 4.5, u);
        let axis = vec(0., mid, z) + (anchor - Z * HEAD[0][0]) * (1. - blend);
        axis + vec(x, y - mid, relief)
    }
    fn draw(&self, m: &mut Set, open: f32, socket: V) {
        m.expression[0] = open;
        m.expression[1] = self.raised;
        let anchor = m.local(socket);
        patch(
            m,
            104,
            84,
            GUARDIAN,
            |u, v| self.skin(v * 13., u * TAU, anchor),
            |_, _| 0x65aa89,
        );
        // Woven neck band rests on the sloped throat, behind the chin.
        for (u, r, c) in [(3.12, 0.065, 0x9b3120), (3.29, 0.021, GOLD)] {
            let at = |i| self.skin(u, i as f32 * TAU / 40., anchor);
            for i in 0..40 {
                m.rod(at(i), at(i + 1), r, c, MAT)
            }
        }
    }
}

// A broad forelimb with a flexing elbow and a fan of four webbed toes.
// The wrist and sole are rings of the same mesh. The pale nails sweep
// past the knuckles and curl down to touch the sill.
const ARM: [Section; 10] = [
    [-1.99, 0.438, 0.483, 0.395, 0.36],
    [-1.56, 0.653, 0.495, 0.499, 0.453],
    [-1.111, 0.704, 0.343, 0.483, 0.523],
    [-0.678, 0.532, 0.141, 0.507, 0.463],
    [-0.337, 0.58, 0.06, 0.421, 0.362],
    [0.046, 0.716, 0.009, 0.392, 0.34],
    [0.273, 0.73, -0.046, 0.373, 0.314],
    [0.483, 0.66, -0.116, 0.296, 0.24],
    [0.647, 0.607, -0.177, 0.179, 0.153],
    [0.695, 0.483, -0.232, 0., 0.],
];

fn foot(u: f32, a: f32, lift: f32) -> V {
    let [z, w, base, top, bottom] = section(&ARM, u);
    let x = power(a.cos(), 0.885);
    let r = ease(4.5, 8.3, u);
    let lobe = -(x * PI * 4.35).cos();
    let s = a.sin();
    let y = power(s, if s < 0. { 0.646 } else { 0.85 }) * (if s < 0. { bottom } else { top });
    let angle = lift * ease(1.2, 6.1, u);
    let shoulder = 1. - ease(1., 5., u);
    vec(
        w * x - 0.273 * shoulder,
        base + y + (lobe * 0.043 - 0.024) * r * s * ease(9., 8., u) + angle * (0.192 + 0.267 * z)
            - 0.681 * lift * shoulder,
        z + r * (lobe * 0.043 - 0.181 * x * x) - angle * 0.09,
    )
}
pub fn paw(m: &mut Set, p: V, lift: f32, s: f32) {
    m.group(p, Y * 0.085, s, |m| {
        patch(
            m,
            81,
            76,
            PATINA,
            |u, v| foot(9. * u, TAU * v, lift),
            |u, v| {
                let a = (v * TAU).sin();
                if a < -0.51 {
                    0x9c955c
                } else if a < -0.35 {
                    0x425d4c
                } else if u > 0.61 {
                    0x47887b
                } else {
                    0x29665f
                }
            },
        );
        for j in [-1.5, -0.5, 0.5, 1.5] {
            let x = j * 0.456;
            let root = foot(7.364, power(x, 1. / 0.885).acos(), lift);
            patch(
                m,
                19,
                24,
                PATINA,
                |u, v| {
                    let a = v * TAU;
                    let w = (1. - u).powf(0.68);
                    root + vec(
                        0.16 * x * u + 0.134 * power(a.cos(), 0.722) * w,
                        -0.175 + 0.144 * a.sin() * w - 0.163 * u * u + 0.084 * lift * u,
                        0.382 * u - 0.052 * u * x * x,
                    )
                },
                |u, v| {
                    if u < 0.11 {
                        0x8d5d32
                    } else if u > 0.76 {
                        0xf4d491
                    } else if v < 0.5 {
                        BONE
                    } else {
                        0xb68a55
                    }
                },
            );
        }
        // Overlapping dorsal scales are bent around the wrist, with bevels.
        for row in 0..3 {
            for j in -2..=2 {
                let a = PI * 0.5 + 0.58 * j as f32;
                let start = 2.117 + 1.598 * row as f32 + 0.196 * (4 - j * j) as f32;
                patch(
                    m,
                    10,
                    9,
                    PATINA,
                    |u, v| {
                        let edge = (2. * u - 1.).abs();
                        let x = start + v * 1.72 - 0.43 * edge;
                        let b = a + (u - 0.5) * 0.551;
                        let ridge = vec(b.cos(), b.sin(), 0.17) * (0.016 + 0.066 * arc(0., 1., u) * ease(0., 0.806, v));
                        foot(x, b, lift) + ridge
                    },
                    |u, v| {
                        if v > 0.877 {
                            if row == 0 {
                                GOLD
                            } else {
                                0x89b08b
                            }
                        } else if !(0.09..=0.91).contains(&u) {
                            0x173e39
                        } else if j % 2 == 0 {
                            0x295954
                        } else {
                            0x357668
                        }
                    },
                );
            }
        }
    })
}

// The skirt overhangs the plastron. A high front arch leaves room for the
// neck. Hexagonal scutes rise away from the dark bed in staggered rows.
fn shell(a: f32, v: f32) -> V {
    let (s, c) = a.sin_cos();
    let scallop = (22. * a).cos();
    let height = 2.192 * v;
    let f = (1. - v.powf(1.67)).max(0.).powf(0.638);
    let r = f * (1. + (0.019 * scallop + 0.041) * (1. - v).powi(7));
    let arch = 0.284 * c.max(0.).powi(11);
    vec(
        3.004 * power(s, 0.955) * r,
        height - 0.342 + arch * (1. - v) + 0.062 * scallop * (1. - v).powi(6) + 0.214 * v * (1. - s.abs()),
        1.936 * c * r - 0.218 * v,
    )
}

fn carapace(m: &mut Set) {
    patch(m, 180, 32, PATINA, |u, v| shell(u * TAU, v), |_, _| 0x102d2c);
    patch(
        m,
        148,
        7,
        PATINA,
        |u, v| {
            let p = shell(u * TAU, 0.);
            p * (1. - 0.423 * v) - Y * (1.158 * v)
        },
        |_, v| if v < 0.4 { 0x62351f } else { 0x82613b },
    );
    for i in 0..22 {
        let sector = TAU / 22.;
        let center = i as f32 * sector;
        patch(
            m,
            10,
            12,
            PATINA,
            |u, v| {
                let a = center + (u - 0.5) * sector * 0.99;
                let edge = arc(0., 1., u);
                let r = 0.031 + 0.16 * (v * PI).sin();
                shell(a, 0.) + vec(a.sin() * r, -0.296 + v * 0.457 - 0.044 * edge, a.cos() * r)
            },
            |_, v| {
                if v < 0.115 || v > 0.872 {
                    GOLD
                } else if v > 0.613 {
                    0x662d17
                } else {
                    0xad4823
                }
            },
        );
    }
    for (row, (count, mid, span)) in [
        (16, 0.174, 0.211),
        (16, 0.46, 0.181),
        (12, 0.712, 0.169),
        (8, 0.902, 0.125),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..count {
            let step = TAU / count as f32;
            let center = step * (i as f32 + 0.5 * (row % 2) as f32);
            let point = |j: usize| {
                let a = j as f32 * TAU / 6.;
                (a.sin() * 0.559, a.cos())
            };
            let color = [0x206059, 0x1a595b, 0x357569, 0x28736f][(i + row) % 4];
            for j in 0..6 {
                let (x, y) = point(j);
                let (xx, yy) = point(j + 1);
                patch(
                    m,
                    8,
                    16,
                    PATINA,
                    |u, v| {
                        let a = center + mix(x, xx, u) * v * step;
                        let b = (mid + mix(y, yy, u) * span * v).clamp(0.014, 1.);
                        let lift = 0.026 + 0.119 * (1. - v.powi(3)) + 0.012 * (25. * v).cos();
                        shell(a, b) + vec(a.sin() * (1. - b), b, a.cos() * (1. - b)).normalize() * lift
                    },
                    |_, v| {
                        if v > 0.976 {
                            0x102c2c
                        } else if v > 0.908 {
                            0xd79a43
                        } else if (v - 0.734).abs() < 0.032 {
                            tint(color, 1.47)
                        } else if v < 0.195 {
                            tint(color, 1.16)
                        } else {
                            color
                        }
                    },
                )
            }
        }
    }
    // Tufts grow at the seams, leaving the frontal relief clear.
    let mut r = Rng(17827);
    for _ in 0..266 {
        let a = r.range(-PI, PI);
        let b = r.range(0.43, 0.989);
        if a.abs() < 0.69 && b < 0.84 {
            continue;
        }
        let root = shell(a, b) + Y * 0.066;
        let k = r.range(0.081, 0.255);
        hills::grass(m, root, k, 0x9baa45, &mut r);
    }
}

pub fn dam(m: &mut Set) {
    hills::bank(m, -4.7, 0.29, false);
    m.water(V::ZERO, 35., 17.);
    let mut r = Rng(3732216);
    for s in [-1., 1.] {
        hills::maple(m, vec(6.38 * s, 0.32, -5.2), 1.79, s < 0.);
        for i in 0..10 {
            for j in 0..6 {
                let x = s * (2.11 + i as f32 * 1.06 + (j % 2) as f32 * 0.36);
                let y = 0.52 * j as f32;
                let a = vec(x, y, -3.78 + r.range(-0.076, 0.076));
                if (3.1..4.61).contains(&x.abs()) && y > 1.2 {
                    continue;
                }
                m.group(a, Z * r.range(-0.024, 0.024), 1., |m| {
                    m.block(
                        V::ZERO,
                        vec(1.041, 0.511, 1.21),
                        tint(0x59645c, r.range(0.68, 1.16)),
                        ROCK,
                    );
                })
            }
        }
        for x in [2.81, 4.5] {
            let a = vec(x * s, 1.44, -2.927);
            m.block(a, vec(0.218, 3.491, 0.316), 0x6f2920, WOOD);
            m.block(a + Y * 1.512, vec(0.363, 0.161, 0.421), 0xce933e, METAL);
        }
        m.block(vec(3.64 * s, 3.18, -2.927), vec(2.52, 0.178, 0.463), 0x832818, WOOD);
        village::lantern(m, vec(3.456 * s, 3.15, -2.642), 0.887);
        hills::thicket(m, vec(5.88 * s, 2.83, -3.486), vec(2.6, 0., 0.643), 152, false);
        for _ in 0..48 {
            let x = s * r.range(4.4, 7.4);
            let z = r.range(-2.69, 0.43);
            let a = r.range(0.18, 0.627);
            hills::rock(m, vec(x, -0.169, z), V::ONE * a, &mut r)
        }
    }
    m.group(vec(-0.113, 1.116, -1.922), V::ZERO, 1., carapace);
    // Rope worn into the lip of the sill, under the near paw.
    m.block(vec(-0.817, 0.017, 0.953), vec(1.89, 0.356, 1.702), 0x665948, ROCK);
    for j in 0..3 {
        m.cord(
            vec(-1.85, 0.272, 1.21),
            vec(-0.919, 0.24, 0.823),
            vec(0.429, 0.19, 0.81) + Z * (0.053 * j as f32),
            0.037,
            0xb58443,
            BAMBOO,
        );
    }
    m.block(vec(1.37, -0.149, 0.932), vec(1.873, 0.524, 1.832), 0x5e5950, ROCK);
}

const CHEST: V = V {
    x: -0.113,
    y: 1.09,
    z: -1.52,
};
fn pose(t: f32, relax: f32) -> (V, V) {
    let breath = (t * 2.21).sin() * 0.035;
    let p = vec(
        0.283 - 0.174 * relax,
        1.177 + 0.419 * relax + breath,
        0.147 + 0.331 * relax,
    );
    let angle = vec(0.089 - 0.124 * relax, 0.178 - 0.358 * relax, 0.034 - 0.09 * relax);
    (p, angle)
}
pub fn turtle(m: &mut Set, t: f32, lift: f32, relax: f32) {
    let (p, angle) = pose(t, relax);
    let open = ease(0.114, 0.86, relax) * (1. - blink(t - 0.37));
    m.group(p, angle, 1., |m| Head { raised: relax }.draw(m, open, CHEST));
    paw(
        m,
        vec(
            -1.086 - 0.554 * relax,
            0.614 + 0.742 * lift - 0.362 * relax,
            0.897 - 0.289 * lift,
        ),
        lift,
        1.08,
    );
    paw(m, vec(1.857, 0.365, -0.038), 0., 0.947);
}

pub fn watch(m: &mut Set, at: V, t: f32) {
    m.group(at, Y * 0.91, 1., |m| paw(m, V::ZERO, 0.056, 0.909));
    let nod = ease(64., 67.9, t);
    m.group(
        vec(-2.526, 1.678 + 0.051 * (t * 3.).sin(), -1.358),
        vec(0.217 + 0.127 * nod, 1.065, 0.05),
        0.93,
        |m| Head { raised: 0.314 }.draw(m, 0.529 * (1. - blink(t + 0.48)), vec(-3.974, 1.046, -2.322)),
    );
}
pub fn model_bank(m: &mut Set) {
    m.group(vec(-4.309, 0.876, -2.661), Y * 0.863, 0.956, carapace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throat_stays_inside_shell_and_above_sill() {
        // Exercise the actual head transform at every output tick, through
        // the initial recoil as well as the entire five-second release.
        let mut set = Set::new();
        for i in 0..9 * FPS {
            let t = if i < 4 * FPS { 58. } else { 70. } + i as f32 / FPS as f32;
            let lift = ease(75., 78.157, t);
            let (head, angle) = pose(t, lift);
            set.group(head, angle, 1., |m| {
                let rig = Head { raised: lift };
                let anchor = m.local(CHEST);
                let world = |u, a| m.world(rig.skin(u, a, anchor));
                let mid = (world(0., 0.) + world(0., PI)) * 0.5;
                // The first section is deliberately a little thicker above the spine.
                assert!(mid.distance(CHEST) < 0.05, "neck anchor drift at {t}");
                for j in 0..16 {
                    let a = j as f32 * TAU / 16.;
                    let root = world(0., a);
                    assert!(
                        root.z < -0.61 && root.x.abs() < 1.1 && root.y > 0.42,
                        "exposed root at {t}"
                    );
                    for k in 0..=26 {
                        let v = world(k as f32 * 0.5, a);
                        assert!(v.y > 0.265, "throat touches the sill at {t} {v:?}");
                    }
                }
            })
        }
    }
}
