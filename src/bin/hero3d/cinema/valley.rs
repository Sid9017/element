use super::*;
use hills::{bank, debris, maple, thicket};
use village::{quay, row};
pub fn build(m: &mut Set, i: usize) {
    hills::horizon(m);
    match i {
        0 | 21 => village::fields(m, i == 21),
        1..=3 => {
            bank(m, -2.3, -0.48, true);
            row(m, -0.48, false);
            village::wheel(m, vec(3.32, 0.89, -3.21), 0.87, -0.15);
            m.block(vec(0., -0.83, 2.), vec(36., 0.28, 15.), 0x945f37, DIRT);
            quay(m, V::ZERO, 5.8, 2.58);
            for s in [-1., 1.] {
                thicket(m, vec(s * 3.91, -0.68, 0.24), vec(2., 0., 6.), 290, true);
                maple(m, vec(s * 4.75, -0.66, -1.76), 1.07, s < 0.);
            }
            for x in [1.93, 3.3] {
                m.block(vec(x, 0.4, -1.62), vec(0.17, 2.31, 0.18), 0x613419, WOOD)
            }
            m.block(vec(2.62, 1.48, -1.62), vec(1.99, 0.19, 0.23), 0x713e22, WOOD);
            for j in 0..4 {
                m.block(
                    vec(2.62, 0.64 - j as f32 * 0.208, -1.62),
                    vec(1.4, 0.199, 0.116),
                    0xa45b31,
                    WOOD,
                );
            }
            cast::basket(m, vec(-1.84, 0., 0.093), 0.042, false);
            let mut r = Rng(8823);
            for _ in 0..85 {
                let a = vec(r.range(-2.84, 2.83), 0.009, r.range(-1.13, 1.24));
                if a.x.abs() < 1.06 && a.z.abs() < 0.6 {
                    continue;
                }
                let d = vec(r.range(-0.086, 0.086), 0., r.range(-0.081, 0.081));
                m.quad(
                    [a - d, a + d.cross(Y) * 0.24 + Y * 0.006, a + d, a - d.cross(Y) * 0.31],
                    0xc47c24,
                    LEAF,
                );
            }
        }
        4 | 5 => {
            bank(m, -2.71, 0.04, false);
            m.water(V::ZERO, 29., 18.);
            quay(m, vec(-2.337, 0.21, 0.), 1.912, 2.1);
            maple(m, vec(-3., 0.02, -3.51), 1.27, false);
            village::house(m, vec(2.36, 0.04, -6.), -0.39, 1.28, false);
            village::lantern(m, vec(-1.38, 2.18, -1.222), 0.72);
            let mut r = Rng(8812);
            for _ in 0..62 {
                let s = r.range(0.084, 0.386);
                let x = r.range(1.12, 4.75);
                let z = r.range(-1.28, -0.85);
                hills::rock(m, vec(x, -0.09, z), vec(s, s * 0.75, s), &mut r)
            }
            thicket(m, vec(2.98, -0.04, -0.74), vec(2.31, 0., 1.), 170, false)
        }
        6..=9 => {
            bank(m, -2.4, -0.143, false);
            m.block(
                vec(0., -0.27, 1.),
                vec(32., 0.54, 9.),
                if i == 6 { 0x607e43 } else { 0x423832 },
                if i == 6 { BED } else { ASH },
            );
            for s in [-1., 1.] {
                maple(m, vec(s * 4.18, 0., -1.85), 1.17, true);
                thicket(m, vec(s * 3.4, 0., -0.17), vec(3., 0., 4.), 310, true);
                m.rod(
                    vec(s * 2.78, 0., -1.67),
                    vec(s * 2.78, 3.24, -1.67),
                    0.09,
                    0xa27d38,
                    BAMBOO,
                );
                village::lantern(m, vec(s * 2.78, 2.33, -1.55), 0.876);
            }
            thicket(m, vec(0., 0.002, -1.62), vec(6., 0., 1.35), 457, true);
            for s in [-1., 1.] {
                thicket(m, vec(s * 2.31, 0.002, 1.46), vec(2.05, 0., 0.56), 157, false);
            }
            if i == 6 {
                let mut r = Rng(4362);
                for j in -16..=16 {
                    let a = vec(j as f32 * 0.436, -0.14, r.range(-6.31, -4.2));
                    let b = a + vec(r.range(-1.97, 1.56), 6.7, 0.);
                    let radius = r.range(0.044, 0.11);
                    m.cone(a, b, radius, radius * 0.7, 7, 0x598046, BAMBOO);
                    for i in 1..9 {
                        let h = a.lerp(b, i as f32 * 0.11);
                        m.rod(h, h + Y * 0.047, radius * 1.1, 0x325337, BAMBOO);
                        let end = h + vec(r.range(-1., 1.), 0.268, 0.15);
                        m.cone(h, end, 0.024, 0.005, 5, 0x305e36, BAMBOO);
                        for _ in 0..8 {
                            let p = end.lerp(h, r.next() * 0.62);
                            let d = p + vec(r.range(-0.342, 0.365), r.range(-0.461, 0.169), r.range(-0.293, 0.23));
                            m.blade(p, d, X * 0.037, 0x2f5730, 0x7f9f36)
                        }
                    }
                }
                thicket(m, vec(0., -0.14, -3.8), vec(14., 0., 2.), 378, false);
                m.block(vec(0., 2.89, 0.), vec(7.7, 0.29, 0.31), 0x763824, WOOD);
                for j in -13..=13 {
                    m.beam(
                        vec(j as f32 * 0.323, 2.94, -1.18),
                        vec(j as f32 * 0.323, 3.16, 0.74),
                        0.143,
                        0.18,
                        0x643e28,
                        WOOD,
                    );
                }
                m.block(vec(0., 3.21, 0.), vec(9., 0.184, 2.416), 0x394856, ROCK);
                m.cord(
                    vec(-3.1, 2.755, 0.),
                    vec(0., 1.92, 0.),
                    vec(3.1, 2.755, 0.),
                    0.046,
                    0xd79c42,
                    BAMBOO,
                );
            } else {
                debris(m, vec(0., 0.006, -0.1), 5., 2.56, true);
                village::house(m, vec(-2.08, -0.139, -6.23), 0.22, 1., true);
                let mut r = Rng(783241);
                for _ in 0..66 {
                    let x = r.range(-3., 3.);
                    let z = r.range(-1.19, 1.21);
                    if z.abs() < 0.67 && x.abs() < 1.36 {
                        continue;
                    }
                    let s = r.range(0.075, 0.24);
                    hills::rock(m, vec(x, 0.01, z), vec(s, s * 0.55, s), &mut r)
                }
            }
        }
        10 | 11 => {
            bank(m, -3.49, -0.02, false);
            row(m, -0.02, true);
            maple(m, vec(-4.28, 0.03, -3.68), 1.56, true);
            m.water(Y * props::LOW, 34., 17.);
            props::bridge(m);
            if i == 11 {
                props::kiln_bridge(m)
            }
        }
        12 | 16 => guardian::dam(m),
        13 | 14 => {
            guardian::model_bank(m);
            bank(m, -4.2, -0.583, false);
            row(m, -0.583, true);
            m.water(-Y * 0.49, 38., 17.);
            quay(m, vec(0., 0., 0.04), 5.3, 2.11);
            for s in [-1., 1.] {
                m.block(vec(0.131, 0.131, 0.352 * s), vec(3.81, 0.279, 0.073), 0x955a2d, WOOD);
                m.block(vec(0.131, 0.259, 0.352 * s), vec(3.86, 0.027, 0.083), 0xe2ad57, METAL);
                for i in 0..8 {
                    let a = vec(-1.52 + 0.46 * i as f32, 0.152, 0.394 * s);
                    m.rod(a, a + Z * 0.012 * s, 0.018, 0x3c2516, METAL);
                }
                if s > 0. {
                    village::lantern(m, vec(3.15, 2., -0.924), 1.02);
                    m.rod(vec(3.15, -1., -0.924), vec(3.15, 2., -0.924), 0.083, 0x674025, WOOD);
                }
            }
            m.block(vec(0.163, 0.048, 0.), vec(3.812, 0.107, 0.637), 0x6c3d1f, WOOD);
            m.block(vec(1.678, 0.135, 0.), vec(0.374, 0.142, 0.623), 0xb57c3b, WOOD);
        }
        15 | 17 => {
            bank(m, -3.8, 0.14, false);
            m.water(V::ZERO, 35., 15.);
            for s in [-1., 1.] {
                let x = 2.02 * s;
                m.block(vec(x, 0.382, -1.58), vec(1.925, 1.002, 2.52), 0x66594b, ROCK);
                for a in [-0.52, 0.52] {
                    m.block(vec(x + a, 0.947, -1.518), vec(0.158, 0.28, 2.443), 0x965437, CLAY);
                }
                m.rod(
                    vec(x - 0.579, 0., -1.932),
                    vec(x - 0.579, 2.13, -1.932),
                    0.061,
                    0x704529,
                    WOOD,
                );
                village::lantern(m, vec(x - 0.579, 2.11, -1.786), 0.842);
                thicket(m, vec(x + s * 0.727, 0.875, -1.06), vec(0.42, 0., 1.16), 74, false);
            }
            quay(m, vec(-1.477, 0.134, 0.023), 1.216, 1.52);
            if i == 15 {
                m.block(vec(1.038, 0.641, 0.357), vec(0.274, 1.581, 0.176), 0x76472a, WOOD);
                for k in 0..12 {
                    let d = if k % 3 == 0 { 0.219 } else { 0.121 };
                    m.block(
                        vec(0.919 + d * 0.5, 0.126 + 0.107 * k as f32, 0.45),
                        vec(d, 0.021, 0.026),
                        0xfae3a2,
                        PLASTER,
                    )
                }
                m.block(vec(0.978, 0.446, 0.458), vec(0.367, 0.043, 0.032), 0x28bac1, CLAY)
            } else {
                for x in [-0.51, 0.724] {
                    m.rod(vec(x, -0.22, -0.373), vec(x, 0.29, -0.373), 0.066, 0xa1582d, WOOD);
                }
            }
        }
        18 => {
            bank(m, -2.71, 0.398, false);
            row(m, 0.398, true);
            m.water(V::ZERO, 27., 17.);
            for (x, y, z) in [(-2.24, 0.226, 0.456), (0., 0.669, -0.216), (2.041, 0.334, -0.727)] {
                quay(m, vec(x, y, z), 1.718, 1.96);
                m.rod(
                    vec(x - 0.669, 0.038, z - 0.6),
                    vec(x - 0.669, 2.42, z - 0.6),
                    0.046,
                    0x6f8034,
                    BAMBOO,
                );
                m.rod(
                    vec(x - 0.774, 2.389, z - 0.6),
                    vec(x + 0.055, 2.389, z - 0.6),
                    0.043,
                    0x72572b,
                    BAMBOO,
                )
            }
            maple(m, vec(-5.3, 0.398, -3.121), 1.338, true);
        }
        19 | 20 => {
            bank(m, -3.726, 0.18, false);
            row(m, 0.18, true);
            m.water(-Y * 0.091, 30., 13.);
            m.block(vec(-1., -0.243, 1.627), vec(14., 0.482, 4.73), 0x674537, BED);
            debris(m, vec(0.097, 0.003, 0.176), 4.694, 1.677, false);
            for s in [-1., 1.] {
                thicket(m, vec(2.33 * s, 0., 0.243), vec(0.914, 0., 1.571), 136, false);
                maple(m, vec(4.6 * s, 0.18, -4.274), 1.2, s > 0.);
            }
            village::wheel(m, vec(2.24, 1.38, -3.98), 0.87, -0.3);
        }
        _ => unreachable!(),
    }
}
