use super::*;
pub const CUTS: [f32; 23] = [
    0., 6., 12., 17., 22., 26., 30., 35., 39., 43., 48., 52., 58., 62., 66., 70., 74., 79., 83., 87., 92., 96., 100.,
];
pub fn shot_at(t: f32) -> (usize, f32) {
    let i = (CUTS.partition_point(|x| *x <= t).saturating_sub(1)).min(CUTS.len() - 2);
    (i, t - CUTS[i])
}
fn village_view(m: &mut Set, u: f32, t: f32, wet: bool) -> Camera {
    let d = if wet { 1. - u * 0.22 } else { u / 6. };
    let mut c = Camera::new(
        vec(-2.3 + 2. * d, 1.335 + 1.34 * d, 14.3 - 3.1 * d),
        vec(0.87 + d * 0.42, 1.85 - 0.13 * d, -1.04),
        30.,
    );
    village::wheel(
        m,
        vec(2.78, 1.83, -0.59),
        1.1,
        if wet { -1.6 * u } else { 1.8 * (1. - ease(-3., 3.74, u)) },
    );
    village::homecoming(m, t, wet);
    if wet {
        c.water = Some(0.);
        c.ripple = [-1.54, 3.6, (t - 96.) * 0.47, 0.034];
    }
    c.width = 25.;
    c.aperture = 5.;
    c
}

use cast::*;
const CUP: V = V { x: 0.15, y: 0., z: 0. };
fn opening(m: &mut Set, i: usize, u: f32, t: f32) -> Camera {
    let mut c = match i {
        1 => Camera::new(
            vec(-1.62 + u * 0.275, 1.083 + u * 0.129, 4.519 - u * 0.173),
            vec(-0.528 + 0.084 * u, 0.568, 0.),
            24.3,
        ),
        2 => Camera::new(
            vec(0.68 - u * 0.16, 2.14 - u * 0.172, 1.44 + u * 0.011),
            vec(0.071, 0.38 + u * 0.022, 0.013),
            29.,
        ),
        _ => {
            let lift = arc(0.01, 1.83, u);
            let away = ease(0., 2.27, u);
            Camera::new(
                vec(-0.16 + away * 1.52, 1.21 + away * 0.75, 2.03 + away * 2.27),
                vec(0.136 + 0.64 * away, 0.5 + lift * 1.27 - 0.16 * away, 0.),
                26. + 6. * away,
            )
        }
    };
    c.light = vec(-0.35, 1., -0.48).normalize();
    c.aperture = if i == 2 { 19. } else { 14. };
    if i == 2 {
        c.exposure = 0.991;
    }
    let lay = ease(6.812, 8.582, t);
    let pull = ease(8.75, 9.57, t);
    let spr = vec(-1.193 + 0.142 * lay, 0., 0.112);
    let hand = vec(
        -1.609 + lay * 0.989,
        0.469 - 0.142 * arc(6.812, 8.511, t) + 0.377 * ease(7.74, 8.639, t),
        0.208 + 0.354 * arc(6.643, 8.864, t),
    );
    let grain = hand.lerp(vec(0.382, 0.233, -0.012), ease(8.69, 9.42, t))
        + Y * (0.181 * arc(8.69, 9.42, t) + 0.124 * arc(9.42, 9.76, t) + 0.042 * arc(9.76, 9.96, t));
    // Turn the body before lifting the seed across the eyeline.
    let turn = ease(6.933, 8.233, t);
    let rest = spr + vec(0.432, 0.27, 0.152);
    let hold = hand.lerp(rest, pull);
    sprout(
        m,
        spr,
        t,
        -0.73 + 1.32 * turn + 0.192 * ease(16., 18.39, t),
        -0.102 + 0.175 * pull - 0.487 * arc(16.92, 18.86, t),
        if t < 9.55 { hold } else { V::ZERO },
    );
    m.group(CUP, V::ZERO, 1., bowl);
    seed(m, grain, 0.47 + lay * 0.4 + ease(8.72, 9.42, t) * 2.56);
    if i == 1 {
        c.focus = c.position.distance(hand.lerp(CUP + Y * 0.38, ease(8., 9.68, t)));
        m.orb(vec(-0.09, 0.165, -0.015), vec(0.124, 0.021, 0.109), 0x151321, EYE);
    } else if i == 2 {
        let awaken = ease(0.33, 2.36, u);
        let prep = ease(4.18, 5., u);
        let p = vec(-0.069, 0.159, 0.036);
        let k = 0.092 + 0.224 * awaken;
        m.orb(p, vec(0.141, 0.031, 0.126), 0x12131c, EYE);
        for j in 0..7 {
            let f = j as f32 / 7.;
            let r = (0.014 + 0.026 * (1. - f)) * ease(1.931, 0.876, u);
            let x = ease(f * 0.64, 0.93 + f, u);
            if r > 0.001 {
                m.orb(
                    vec(-0.372 + 0.32 * x, 0.18 + 0.239 * (1. - x).powi(2), 0.254 - 0.18 * x),
                    V::ONE * r,
                    0x12131c,
                    EYE,
                );
            }
        }
        m.ink(
            p,
            k,
            t,
            0.4 * (2.3 * u).sin(),
            -0.63 * (1. - awaken) - 0.29 * prep,
            0.,
            0.,
        );
        if let Some(a) = &mut m.actor {
            a.blink = (1. - ease(1.1, 1.34, u)).max(blink(t)).max(prep);
            a.pitch = 0.09 + 0.31 * ease(3., 4., u)
        }
        c.focus = c.position.distance(p + Y * (k * 0.77) + Z * 0.102);
    } else {
        let jump = arc(0.01, 1.83, u);
        let b = arc(1.83, 2.47, u);
        let x = ease(0.1, 1.86, u);
        let h = jump * 1.63 + b * 0.274 + arc(2.47, 2.83, u) * 0.069;
        let squash = -0.29 * (1. - ease(0., 0.126, u)) + 0.237 * arc(0.06, 0.68, u)
            - 0.27 * arc(1.772, 2.04, u)
            - 0.11 * arc(2.43, 2.59, u);
        m.ink(
            vec(-0.069 + 1.558 * x, 0.159 * (1. - x) + h, 0.036 + x * 0.298),
            0.315,
            t,
            0.53 - 0.97 * ease(2.6, 3.17, u) + 0.96 * ease(3.66, 4.44, u),
            squash,
            h,
            jump * 1.85,
        );
        for j in 0..6 {
            let f = j as f32 / 6.;
            let u = u - 0.025 * j as f32;
            let s = 0.032 * arc(0., 1.1, u);
            if s > 0.001 {
                m.orb(
                    vec(
                        -0.12 + 0.42 * u + 0.156 * (f * TAU).cos(),
                        0.26 + arc(0.12, 1.33, u) * (1.3 - 0.61 * f),
                        0.068 + 0.143 * (f * TAU).sin(),
                    ),
                    V::ONE * s,
                    0x161823,
                    EYE,
                )
            }
        }
    }
    c
}
fn motes(m: &mut Set, t: f32, night: bool) {
    let mut r = Rng(35664);
    for i in 0..if night { 156 } else { 91 } {
        let a = r.next() * TAU;
        let x = (r.range(0., 16.) + t * if night { 0.094 } else { 0.36 }).rem_euclid(16.) - 8.;
        let y = r.range(0.053, 3.7) + 0.16 * (a + t * 1.7).sin();
        let z = r.range(-6., 1.57) + 0.32 * (t * 0.58 + a).cos();
        let w = r.range(0.003, 0.014) * (0.27 + 0.73 * (t * 2.2 + a).cos().abs());
        m.ellipsoid(
            vec(x, y, z),
            V::ONE * w,
            if night && i % 3 != 1 { 0xffb62c } else { 0xffedbc },
            GLOW,
            4,
        );
    }
}

use props::*;
fn sluice(m: &mut Set, i: usize, u: f32, t: f32) -> Camera {
    let opening = ease(22.05, 24.18, t);
    gate(m, opening * 0.872);
    let jam = ease(27.68, 28.63, t);
    village::wheel(
        m,
        vec(1.87, 1.034, -1.83),
        0.632,
        -0.62 * t + 0.62 * (t - 28.62).max(0.) + 0.08 * (u * 10.).sin() * jam,
    );
    let stick = vec(1.024, 0.59, -1.33);
    m.group(stick, Z * (0.23 - 0.52 * jam), 1., |m| {
        m.rod(-X * 0.72, X * 0.46, 0.047, 0x916124, BAMBOO);
        for i in -2..=1 {
            m.rod(
                X * (i as f32 * 0.27),
                X * (i as f32 * 0.27 + 0.024),
                0.058,
                0x563918,
                BAMBOO,
            )
        }
        m.rod(X * 0.16, X * 0.52 + Y * 0.32, 0.024, 0x9c8539, BAMBOO);
    });
    sprout(m, vec(-1.94, 0.21, 0.01), t, 0.62, 0.17 - 0.37 * opening, V::ZERO);
    let raft = vec(
        -0.61 + opening * 0.62,
        -0.238 + opening * 0.166 + 0.027 * (t * 3.1).sin(),
        -0.56 + 0.962 * opening,
    );
    m.group(raft, Z * (0.043 * (t * 3.).sin()), 1., |m| {
        bowl(m);
        m.arc(Y * 0.489, 0.77, 0.016, 0.586, 5.84, 60, 0xcd3919, MAT);
        bow(m, vec(-0.354, 0.48, 0.703), 0.);
        seed(m, vec(-0.386, 0.631, 0.611), 0.21);
        let h = 0.578 - 0.154 * ease(25.96, 27.6, t);
        m.cone(Y * (h - 0.027), Y * h, 0.681, 0.681, 50, 0x399aa0, CLAY);
        for j in 0..10 {
            let v = t - 25.73 - j as f32 * 0.172;
            if (0. ..0.39).contains(&v) {
                m.orb(
                    NOTCH + vec(0.018 * (v * 34.).sin(), 0.07 - v * v * 3.1, 0.05 + v * 0.43),
                    vec(0.029, 0.049, 0.028),
                    0x86d3d3,
                    CLAY,
                );
            }
        }
    });
    m.ink(vec(1.12, 0.014, 0.091), 0.321, t, -0.39 + 0.95 * jam, 0., 0., 0.);
    if opening > 0.01 {
        cascade(m, vec(-0.347, 0.247, -1.31), 1.718 * opening, 0.23, t)
    }
    let mut c = if i == 4 {
        Camera::new(
            vec(-1.1 + u * 0.264, 1.18 - u * 0.161, 4.92 - u * 0.35),
            vec(-0.251, 0.657, -0.305),
            29.,
        )
    } else {
        let rack = ease(1.3, 3.36, u);
        let mut c = Camera::new(
            vec(0.872 + u * 0.203, 0.524 + u * 0.196, 2.14 + u * 0.078),
            vec(0.454 + 0.904 * rack, 0.313 + 0.438 * rack, 0.267 - 1.515 * rack),
            26.,
        );
        c.focus = c.position.distance((raft + NOTCH).lerp(stick, rack));
        c.aperture = 18.;
        c
    };
    c.water = Some(0.);
    c.ripple = [0.303, 1.29, ((t - 26.).max(0.) * 1.8) % 1.2, 0.04 * arc(25.85, 28.5, t)];
    c
}

fn bells(m: &mut Set, u: f32, t: f32) -> Camera {
    for j in 0..3 {
        let a = j as f32;
        let x = 1.42 * (a - 1.);
        let v = u - 0.36 - 1.2 * a;
        let k = v.max(0.);
        let swing = 0.086 * (3. * t + a * 0.9).sin() + 0.336 * (k * 5.9).sin() * (-0.86 * k).exp();
        bell(m, vec(x, 2.714, 0.), swing, if j == 2 && v < 0. { 0. } else { 1. }, 1.);
    }
    let give = ease(0.03, 2.77, u);
    let pos = vec(
        1.896 - 0.081 * give,
        0.83 + 0.506 * give - 0.32 * ease(3.09, 4.94, u) + 0.071 * (t * 4.).sin(),
        0.232,
    );
    puff(m, pos, t, 0.816, -0.78);
    if u < 2.76 {
        let p = (pos + vec(-318. / 1000., 0.364, 0.14)).lerp(vec(1.42, 1.856, 0.), give * give);
        m.orb(p, V::ONE * 0.092, 0xd27727, METAL);
        m.block(p - Y * 0.286, vec(0.18, 0.413, 0.021), 0xffd999, PLASTER)
    }
    let mut c = Camera::new(
        vec(-2.86 + u * 0.878, 1.286 + 0.142 * u, 4.72 - u * 0.143),
        vec(-0.64 + u * 0.364, 1.805 - 0.18 * ease(3., 5., u), 0.),
        28.,
    );
    c.night = 0.68;
    c.glow = [0.4, 1.96, 1.321, 0.635];
    c
}

fn ashes(m: &mut Set, i: usize, u: f32, t: f32) -> Camera {
    let mut c = match i {
        7 => {
            let d = ease(0.14, 2.31, u);
            let leaf = vec(-1.79 + 2.261 * d, 1.58 - 0.935 * d + 0.13 * (u * 5.).sin(), 0.378);
            let recoil = arc(1.86, 2.93, u);
            let p = vec(0.579 + 0.284 * recoil, 0.283 * (1. - d) + 0.236 * recoil, 0.022);
            puff(m, p, t, 1. - 0.265 * recoil, -0.39);
            let bottom = leaf.lerp(vec(0.59, 0.046, 0.289), ease(2.15, 3.28, u));
            m.group(bottom, vec(0.45 + d * 0.6, u * 2., u * 1.64), 1., |m| {
                m.orb(V::ZERO, vec(0.179, 0.018, 0.086), 0x5a2514, ASH);
                m.rod(-X * 0.229, X * 0.165, 0.008, 0xfb5d0c, GLOW)
            });
            Camera::new(
                vec(-0.7 + 0.264 * u, 0.78, 3.61 - 0.193 * u),
                vec(-0.48 + d * 1.09, 0.971 - d * 0.43, 0.),
                27.,
            )
        }
        8 => {
            let step = ease(0.66, 3.21, u);
            let x = 0.79 - 0.958 * step;
            puff(
                m,
                vec(x, 0.159 * arc(0.74, 1.65, u) + 0.107 * arc(1.93, 2.82, u), 0.),
                t,
                1.,
                -0.49,
            );
            m.ink(vec(-0.951, 0., -0.107), 0.392, t, 0.41, -0.059 * step, 0., 0.);
            Camera::new(
                vec(-1.09 + u * 0.451, 0.633 + 0.089 * u, 4.118 - 0.287 * u),
                vec(x * 0.41 - 0.344, 0.358, 0.107),
                25.,
            )
        }
        _ => {
            let push = ease(0.286, 2.27, u);
            puff(m, vec(1.241, 0., -0.39), t, 0.924, -0.71);
            m.ink(vec(-0.971, 0., -0.236), 0.33, t, 0.59, 0.13 * arc(1., 3., u), 0., 0.);
            let at = vec(0.14, 0.327 * push - 0.189, 0.124);
            m.group(at, vec(-1.07, 0.32, -0.32 * push), 0.787, tile);
            shoot(m, vec(-0.326, 0., 0.27), push * 0.87, t);
            for j in 0..19 {
                let f = j as f32 * 2.4;
                let d = vec(f.cos(), 0., f.sin());
                let p = vec(0.1, 0.013, 0.11) + d * (0.096 + 0.286 * push) + Y * (arc(0.23, 1.74, u) * 0.16);
                m.ellipsoid(p, vec(0.091, 0.037, 0.085), 0x443534, ASH, 7);
            }
            let mut c = Camera::new(
                vec(0.76 - u * 0.254, 0.677 + u * 0.15, 2.612 + 0.155 * u),
                vec(-0.1, 0.236, 0.07),
                24.,
            );
            c.focus = c.position.distance(at + Z * 0.186);
            c
        }
    };
    c.night = 0.886;
    c.glow = [
        0.118,
        0.262,
        0.537,
        if i == 7 {
            0.116 + 0.24 * arc(0.46, 2.34, u)
        } else if i == 8 {
            0.241 - 0.132 * ease(0., 2., u)
        } else {
            0.268
        },
    ];
    for j in 0..64 {
        let a = j as f32 * 2.399;
        let p = vec(a.sin() * 1.5, 0.027, a.cos() * 0.78);
        let rise = (0.5 + 0.5 * (a * 8.1 + t * 1.7).sin()) * ease(39.98, 42.11, t);
        m.ellipsoid(
            p + Y * rise,
            vec(0.015, 0.009, 0.011),
            if t < 40. { 0xfc4c0a } else { 0xe6f635 },
            GLOW,
            6,
        )
    }
    c
}

fn crossing(m: &mut Set, failed: bool, u: f32, t: f32) -> Camera {
    let (x, y) = if failed {
        let fall = ease(1.02, 1.73, u);
        for s in [-1., 1.] {
            let a = vec(s * 2.51, HIGH - 0.113, 0.);
            let b = vec(s * 0.057, HIGH - 0.113 - 1.37 * fall, 0.);
            m.beam(a, b, 0.223, 1.29, 0x865032, ROCK);
            for j in 0..4 {
                let p = a.lerp(b, j as f32 * 0.25);
                m.beam(p - Z * 0.651, p + Z * 0.651, 0.029, 0.025, 0x4c3729, WOOD);
            }
        }
        let x = -1.08 + 1.14 * ease(-0.61, 1.55, u);
        let y = HIGH - 1.643 * fall + 0.055 * arc(1.83, 2.34, u);
        let fly = ease(1.19, 2.8, u);
        basket(
            m,
            vec(
                x + 3.04 * fly,
                HIGH + 0.917 * (1. - fly) + 0.535 * arc(1.19, 2.8, u) + 0.122 * arc(2.8, 3.26, u),
                0.14,
            ),
            fly * TAU,
            false,
        );
        if u > 1.48 && u < 2.51 {
            spray(m, Y * LOW, t, 1.44, arc(1.48, 2.51, u) * 0.911, 131)
        }
        (x, y)
    } else {
        let x = -3.27 + 6.281 * ease(-0.95, 6.14, u);
        let y = HIGH + 0.061 * (7. * u).sin().abs();
        basket(m, vec(x, y + 0.878, 0.02), 0.074 * (u * 7.).sin(), true);
        (x, y)
    };
    carrier(m, vec(x, y, 0.), t, (u * 7.).sin());
    m.ink(
        vec(3.78, HIGH, 0.319),
        0.366,
        t,
        -0.51,
        0.151 * arc(1.31, 2.21, u),
        0.,
        0.,
    );
    let mut c = Camera::new(
        vec(-1.55 + 0.513 * u, 1.006 + u * 0.133, 8.32),
        vec(x * 0.236, 0.28, 0.),
        27.,
    );
    c.ripple = [0.09, 0.31, (u - 1.45) * 1.822, if failed { 0.147 } else { 0.023 }];
    c.water = Some(LOW);
    c.aperture = 8.;
    c.exposure = if failed { 0.968 } else { 1.073 };
    c
}

fn dam(m: &mut Set, stop: bool, u: f32, t: f32) -> Camera {
    let lift = if stop {
        1. - ease(0.09, 0.92, u)
    } else {
        ease(0.534, 2.824, u)
    };
    let free = if stop { 0. } else { ease(1., 4.157, u) };
    guardian::turtle(m, t, lift, free);
    let drop = if stop { arc(0.69, 1.73, u) } else { 0. };
    let ink = vec(0.653 + 0.382 * ease(0.836, 1.679, u), 0.127 + drop * 0.368, 1.337);
    m.ink(ink, 0.376, t, -0.76, 0.21 * drop, drop, drop * 1.623);
    for s in [-1., 1.] {
        cascade(
            m,
            vec(3.619 * s, 1.32, -2.988),
            if stop { 0.092 } else { 1.02 },
            1.331,
            t,
        )
    }
    let mut c = if stop {
        if u > 0.784 && u < 2.271 {
            spray(
                m,
                vec(-0.524, 0.116, 1.821),
                t,
                1.584,
                0.788 * arc(0.781, 2.271, u),
                106,
            )
        }
        cascade(
            m,
            vec(-0.217, 0.217, 1.551),
            0.36 + 0.442 * ease(0.879, 1.476, u),
            0.228,
            t,
        );
        let shake = 0.064 * arc(0.81, 1.3, u) * (78. * u).sin();
        let mut c = Camera::new(
            vec(1.02 - u * 0.232, 0.35 + shake, 4.543 - 0.260 * u),
            vec(0.076, 0.879 - 0.403 * ease(0., 1.48, u) + shake * 0.42, 1.12),
            30.,
        );
        c.glow = [-0.684, 0.614, 1.971, 0.304];
        c.night = 0.948;
        c.ripple = [-0.547, 1.28, (u - 0.81) * 2.84, 0.103];
        c
    } else {
        let d = ease(0., 4.684, u);
        let mut c = Camera::new(
            vec(
                -1.82 + 2.386 * d - 2.52 * arc(0.08, 4.62, u),
                0.945 + 1.443 * d,
                3.24 + 5.397 * d,
            ),
            vec(-0.83 + 0.76 * d, 0.533 + 0.911 * d, 1.18 - 1.6 * d),
            27.4,
        );
        c.glow = [-0.68, 1.673, 2.58, 0.91 - d * 0.434];
        c.night = 0.817 - 0.519 * d;
        c.aperture = 13. - 7. * d;
        c.ripple = [-0.693, 1.29, 1.39 * u, 0.086];
        if u > 1.2 && u < 4.32 {
            let mut r = Rng(8456);
            for _ in 0..38 {
                let a = (r.next() + t * 1.32).fract();
                let p = vec(r.range(-1.44, -0.33), 0.084 + lift * (1. - a * a), r.range(1., 1.53));
                m.ellipsoid(p, vec(0.014, 0.037, 0.014) * ease(4.32, 3.26, u), 0xa0dbd4, FOAM, 6)
            }
        }
        c
    };
    c.water = Some(0.);
    c
}

fn miniature(m: &mut Set, t: f32) -> Camera {
    let v = t - 62.;
    let tilt = ease(1.767, 2.28, v) - 0.082 * arc(2.3, 2.63, v);
    let a = vec(0.711, 0.204, 0.021);
    m.group(a, Z * (-1.571 * tilt), 1., |m| {
        village::house(m, vec(-0.189, 0., 0.), 0.05, 0.125, true)
    });
    // A front moving along the demonstration gutter. It reaches the pivot
    // of the house just before the impact sound and drains after the slam.
    let front = -1.719 + 3.456 * ease(0.136, 2.766, v);
    let h = 0.128 + 0.117 * arc(0.073, 4.462, v) - 0.18 * ease(4., 4.8, v);
    if v < 4.8 {
        for i in 0..157 {
            let edge = |j: i32, k: f32| {
                let x = mix(-1.75, front, j as f32 / 157.);
                vec(
                    x,
                    h + 0.012 * (x * 26. - v * 11. + k * 5.).sin() + 0.076 * ease(front - 0.243, front, x),
                    k,
                )
            };
            m.quad(
                [edge(i, 0.32), edge(i + 1, 0.32), edge(i + 1, -0.32), edge(i, -0.32)],
                0x57b6b8,
                STREAM,
            );
        }
        if v < 2.77 {
            spray(
                m,
                vec(front, h, 0.164),
                t,
                0.258,
                0.183 * arc(1.45, 2.626, v) + 0.041,
                24,
            )
        }
    }
    let cut = ease(4.02, 7.81, v);
    let paw = vec(-1.324, 0.54 + 0.447 * (1. - ease(2.5, 4.6, v)), -0.093);
    guardian::watch(m, paw, t);
    m.ink(
        vec(1.473, 0.008, 0.544),
        0.287,
        t,
        -0.556,
        -0.099 * arc(4.02, 6.24, v),
        0.,
        0.,
    );
    let subject = vec(0.697, 0.347, 0.057);
    let mut c = if v < 4. {
        let move_in = ease(0.011, 1.844, v);
        let mut c = Camera::new(
            vec(-1.63 + 2.02 * move_in, 0.458 + 0.13 * move_in, 1.184 + 0.236 * move_in),
            vec(-0.683 + 1.28 * move_in + 0.323 * tilt, 0.371, 0.),
            24.,
        );
        c.focus = c.position.distance(vec(-0.585, 0.31, 0.).lerp(subject, move_in));
        c.aperture = 27.;
        c
    } else {
        let mut c = Camera::new(
            vec(0.39 + 0.735 * cut, 0.588 + 1.76 * cut, 1.42 + 4.953 * cut),
            vec(0.92 - 1.197 * cut, 0.371 + 0.521 * cut, -0.641 * cut),
            24. + 7. * cut,
        );
        c.aperture = 19. - 16. * cut;
        c
    };
    c.glow = [0.969, 0.876, 0.461, 0.385];
    c.water = Some(-0.49);
    c.night = 0.81;
    c
}

const TIE: V = V {
    x: -0.385,
    y: 0.522,
    z: 0.637,
};
fn departure(m: &mut Set, u: f32, t: f32, untie: bool) -> Camera {
    let rise = ease(0., 2.824, u);
    let shift = if untie { 0. } else { rise * 0.481 };
    let p = vec(-0.339 + shift, 0.013 + 0.019 * (t * 3.).sin(), 0.296);
    let knot = if untie { ease(0.31, 1.864, u) } else { 0. };
    m.group(
        p,
        vec(
            0.003,
            0.143 - 0.103 * rise,
            if untie {
                0.049 * (t * 2.).sin()
            } else {
                0.174 * (1. - rise)
            },
        ),
        1.,
        |m| {
            bowl(m);
            let at = TIE + vec(-0.525 * knot, 0.128 * knot, 0.002);
            if knot < 0.886 {
                m.arc(
                    Y * 0.499,
                    0.771,
                    0.013,
                    0.598 + knot * 2.,
                    5.782 - knot * 2.6,
                    42,
                    0xc93b12,
                    MAT,
                )
            }
            bow(m, at, knot);
            let slip = if untie { ease(1.339, 2.956, u) } else { 0. };
            seed(
                m,
                (TIE + Y * 0.147).lerp(vec(0.085, 0.202, 0.063), slip)
                    + Y * (0.116 * arc(1.396, 2.037, u) + 0.056 * arc(2.976, 3.288, u)),
                0.15 + slip * 4.,
            )
        },
    );
    sprout(
        m,
        vec(-1.379, 0.139, 0.338),
        t,
        0.422,
        -0.201 + 0.24 * rise,
        if untie {
            p + TIE + vec(-0.504 * knot, 0.13 * knot, 0.117)
        } else {
            V::ZERO
        },
    );
    for s in [-1., 1.] {
        let w = if untie { 0.683 } else { 0.572 + s * 0.374 * (1. - rise) };
        cascade(m, vec(s * 2.01, 0.926, -0.271), w, 0.93, t)
    }
    let mut c = if untie {
        Camera::new(
            vec(-1.103 + 0.28 * u, 1.168 + 0.343 * u, 3.924 - u * 0.241),
            vec(-0.771 + rise * 0.334, 0.524, 0.327),
            26.,
        )
    } else {
        let mut c = Camera::new(
            vec(1.16 + 0.44 * rise, 0.762 + 0.26 * rise, 5.196 - 1.865 * rise),
            vec(0.167 + 0.406 * rise, 0.546, 0.522),
            25.,
        );
        c.focus = c.position.distance((p + NOTCH).lerp(vec(1.012, 0.452, 0.453), rise));
        c
    };
    c.night = if untie { 0.24 } else { 0.752 };
    c.water = Some(0.);
    c.glow = [0.64, 1.055, 1.533, 0.325];
    c
}

fn escort(m: &mut Set, u: f32, t: f32) -> Camera {
    for (i, p) in [
        vec(-2.24, 0.226, 0.456),
        vec(0., 0.669, -0.216),
        vec(2.041, 0.334, -0.727),
    ]
    .into_iter()
    .enumerate()
    {
        let beat = u - i as f32 * 0.84;
        let swing = 0.37 * (beat.max(0.) * 7.33).sin() * (-0.713 * beat.max(0.)).exp();
        bell(m, vec(p.x - 0.481, 2.39, p.z - 0.568), swing, 1., 0.498);
        let response = arc(0.11, 0.896, beat);
        match i {
            0 => carrier(m, p + Y * (0.16 * response), t, response),
            1 => puff(m, p + Y * (0.088 + 0.277 * response), t, 0.973, -0.242),
            _ => potter(m, p + Y * (0.124 * response), t),
        }
    }
    let d = ease(-0.12, 3.912, u);
    let mut c = Camera::new(
        vec(-3.896 + 6.741 * d, 1.43 + 0.516 * d, 5.97 + 0.714 * d),
        vec(-1.293 + 2.056 * d, 1.026, 0.14),
        26.,
    );
    c.water = Some(0.);
    c
}

fn planting(m: &mut Set, u: f32, t: f32, returning: bool) -> Camera {
    let tip = ease(87.38, 89.923, t);
    let a = 1.223 * tip;
    // Pivot on whichever part of the turned outside is touching the soil.
    let bowl_pos = vec(-0.45 + 0.242 * tip, ground_clearance(a), 0.102);
    m.group(bowl_pos, vec(0., 1.174, -a), 1., bowl);
    let land = vec(0.765, 0.056, 0.158);
    let shoot_at = vec(0.72, -0.008, 0.151);
    let spr = vec(-1.548 + 0.57 * tip, 0.008, 0.378);
    let jump = arc(94.021, 95.057, t);
    sprout(m, spr, t, 0.392, 0.135 * tip - 0.439 * jump, V::ZERO);
    let mut c = if !returning {
        let leave = ease(88.827, 89.767, t);
        let x = 0.066 + 0.737 * leave;
        let y = 0.217 + 0.332 * leave.powi(3);
        let grain = bowl_pos + vec(x * a.cos() + y * a.sin(), y * a.cos() - x * a.sin(), 0.014);
        let drop = ease(89.766, 90.146, t);
        let p = grain.lerp(land, drop) + Y * (0.069 * arc(90.131, 90.46, t));
        seed(m, p, -0.36 - 2.146 * tip - 0.512 * drop);
        let mut c = Camera::new(
            vec(0.464 + u * 0.283, 2.729 - 0.369 * u, 3.313 - 0.229 * u),
            vec(-0.414 + tip * 0.905, 0.419 - 0.146 * tip, 0.),
            26.,
        );
        c.focus = c.position.distance(p);
        c
    } else {
        let rise = ease(0.122, 2.299, u);
        seed(m, land - Y * (rise * 0.062), -3.018);
        shoot(m, shoot_at, rise * 1.51, t);
        let ink = vec(1.076 + 0.125 * jump, 0.554 * jump, 0.449);
        m.ink(
            ink,
            0.36 * ease(1.63, 2.252, u),
            t,
            -0.476 + 0.39 * ease(3.1, 3.81, u),
            -0.26 * arc(1.823, 2.176, u) - 0.19 * arc(2.964, 3.238, u),
            jump,
            0.,
        );
        if let Some(a) = &mut m.actor {
            a.blink = a.blink.max(arc(3.318, 3.591, u));
        }
        Camera::new(
            vec(1.998 - u * 0.347, 0.525 + u * 0.261, 1.665 + u * 0.518),
            vec(0.842 - 0.691 * ease(1.224, 3.97, u), 0.264 + 0.262 * jump, 0.127),
            26.,
        )
    };
    c.water = Some(-0.091);
    c
}

pub fn stage(m: &mut Set, i: usize, u: f32, t: f32) -> Camera {
    let c = match i {
        0 | 21 => village_view(m, u, t, i == 21),
        1..=3 => opening(m, i, u, t),
        4 | 5 => sluice(m, i, u, t),
        6 => bells(m, u, t),
        7..=9 => ashes(m, i, u, t),
        10 | 11 => crossing(m, i == 10, u, t),
        12 | 16 => dam(m, i == 12, u, t),
        13 | 14 => miniature(m, t),
        15 | 17 => departure(m, u, t, i == 17),
        18 => escort(m, u, t),
        19 | 20 => planting(m, u, t, i == 20),
        _ => unreachable!(),
    };
    if let Some(actor) = &mut m.actor {
        actor.yaw *= 0.84;
        actor.pitch += match i {
            2 => 0.684,
            3 => 0.278 - 0.386 * arc(0.01, 1.83, u),
            12 | 16 => 0.263,
            20 => 0.241 - 0.164 * arc(2.021, 3.057, u),
            _ => 0.102,
        };
    }
    motes(m, t, c.night > 0.43);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shutter_samples_never_cross_an_edit() {
        let mut counts = [0; 22];
        for n in 0..FPS * LENGTH {
            let time = n as f32 / FPS as f32;
            let (shot, local) = shot_at(time);
            assert!(local >= 0. && local < CUTS[shot + 1] - CUTS[shot]);
            counts[shot] += 1;
            for fraction in [0.125, 0.375] {
                assert_eq!(shot_at((n as f32 + fraction) / FPS as f32).0, shot);
            }
        }
        for (duration, count) in CUTS.windows(2).zip(counts) {
            assert_eq!(count, ((duration[1] - duration[0]) * FPS as f32) as u32)
        }
    }

    #[test]
    fn all_cameras_have_positive_focus_and_valid_geometry() {
        for (i, cut) in CUTS.windows(2).enumerate() {
            for u in [0., 0.5, 0.999] {
                let t = mix(cut[0], cut[1], u);
                let mut set = Set::new();
                let cam = stage(&mut set, i, t - cut[0], t);
                let view = cam.camera(false);
                assert!(cam.focus > 0.05 && cam.focus < 120.);
                assert!(view.position.distance(view.target) > 0.05);
                assert!(view.fovy > 1. && view.fovy < 90.);
                assert!(!set.geo.is_empty());
                if let Some(y) = cam.water {
                    assert!(view.position.y > y)
                }
            }
        }
    }
}
