//! World-space mesh construction. Local bases let moving parts inherit the
//! orientation of the cart, bowl, turtle or foot they are attached to.
use super::*;
pub const MAT: f32 = 0.;
pub const WOOD: f32 = 1.;
pub const CLAY: f32 = 2.;
pub const METAL: f32 = 3.;
pub const WATER: f32 = 4.;
pub const LEAF: f32 = 5.;
pub const GLOW: f32 = 6.;
pub const ROCK: f32 = 7.;
pub const DIRT: f32 = 8.;
pub const SKY: f32 = 9.;
pub const BLADE: f32 = 10.;
pub const FOAM: f32 = 11.;
pub const EYE: f32 = 12.;

#[derive(Clone, Copy)]
pub struct Basis {
    p: V,
    x: V,
    y: V,
    z: V,
}
impl Basis {
    fn point(self, p: V) -> V {
        self.p + self.dir(p)
    }
    fn dir(self, v: V) -> V {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
}
pub struct Set {
    pub geo: Triangles,
    frame: Basis,
    pub actor: Option<Ink>,
    pub expression: [f32; 4],
}
impl Set {
    pub fn new() -> Self {
        Self {
            geo: Triangles::default(),
            frame: Basis {
                p: V::ZERO,
                x: X,
                y: Y,
                z: Z,
            },
            actor: None,
            expression: [0.; 4],
        }
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "Positional animation channels match the ink vertex shader."
    )]
    pub fn ink(&mut self, p: V, size: f32, t: f32, gaze: f32, stretch: f32, altitude: f32, vel: f32) {
        if size < 0.001 {
            return;
        }
        self.actor = Some(Ink {
            base: self.frame.point(p),
            size: self.frame.x.length() * size,
            yaw: gaze,
            pitch: 0.036 * (t * 3.).cos(),
            lift: stretch + 0.024 * (t * 4.).sin(),
            blink: blink(t),
            altitude,
            vel,
        });
    }
    pub fn group(&mut self, p: V, rotation: V, s: f32, f: impl FnOnce(&mut Set)) {
        let prev = self.frame;
        let (sx, cx) = rotation.x.sin_cos();
        let (sy, cy) = rotation.y.sin_cos();
        let (sz, cz) = rotation.z.sin_cos();
        let r = |v: V| {
            let (y, z) = (v.y * cx - v.z * sx, v.y * sx + v.z * cx);
            let (x, z) = (v.x * cy + z * sy, -v.x * sy + z * cy);
            prev.dir(vec(x * cz - y * sz, x * sz + y * cz, z) * s)
        };
        self.frame = Basis {
            p: prev.point(p),
            x: r(X),
            y: r(Y),
            z: r(Z),
        };
        f(self);
        self.frame = prev;
    }
    #[cfg(test)]
    pub fn world(&self, p: V) -> V {
        self.frame.point(p)
    }

    pub fn local(&self, world: V) -> V {
        let b = self.frame;
        let p = world - b.p;
        vec(p.dot(b.x), p.dot(b.y), p.dot(b.z)) * b.x.dot(b.x).recip()
    }
    pub fn vertex(&mut self, p: V, n: V, c: u32, kind: f32, d: f32) {
        self.geo.lit(self.frame.point(p), self.frame.dir(n), rgb(c), [kind, d])
    }
    pub fn tri(&mut self, a: V, b: V, c: V, col: u32, m: f32) {
        let n = (b - a).cross(c - a).normalize();
        for p in [a, b, c] {
            self.vertex(p, n, col, m, 0.)
        }
    }
    pub fn quad(&mut self, p: [V; 4], col: u32, m: f32) {
        let [a, b, c, d] = p;
        self.tri(a, b, c, col, m);
        self.tri(a, c, d, col, m);
    }
    pub fn block(&mut self, p: V, size: V, col: u32, m: f32) {
        let (x, y, z) = (X * size.x * 0.5, Y * size.y * 0.5, Z * size.z * 0.5);
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for s in [-1., 1.] {
                let a = p + n * s;
                self.quad([a - u * s - v, a + u * s - v, a + u * s + v, a - u * s + v], col, m)
            }
        }
    }
    pub fn beam(&mut self, a: V, b: V, thick: f32, width: f32, col: u32, m: f32) {
        let d = b - a;
        let l = d.length();
        let z = d.normalize();
        let x = if z.y.abs() > 0.98 { X } else { Y.cross(z).normalize() };
        let y = z.cross(x).normalize();
        let prev = self.frame;
        self.frame = Basis {
            p: prev.point((a + b) * 0.5),
            x: prev.dir(x),
            y: prev.dir(y),
            z: prev.dir(z),
        };
        self.block(V::ZERO, vec(width, thick, l), col, m);
        self.frame = prev;
    }
    pub fn rod(&mut self, a: V, b: V, r: f32, c: u32, m: f32) {
        self.cone(a, b, r, r, 10, c, m)
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "Two endpoints and two radii define a tapered cylinder."
    )]
    pub fn cone(&mut self, a: V, b: V, r: f32, s: f32, k: usize, c: u32, m: f32) {
        let d = (b - a).normalize();
        let u = if d.y.abs() > 0.98 { Z.cross(d) } else { Y.cross(d) }.normalize();
        let v = d.cross(u);
        let ring = |i: usize| {
            let (sn, cs) = (TAU * i as f32 / k as f32).sin_cos();
            u * cs + v * sn
        };
        let mut p = ring(0);
        for i in 1..=k {
            let q = ring(i);
            let (l, h, n, o) = (a + p * r, a + q * r, b + p * s, b + q * s);
            self.quad([l, h, o, n], c, m);
            if r > 0. {
                self.tri(a, h, l, c, m)
            }
            if s > 0. {
                self.tri(b, n, o, c, m)
            }
            p = q;
        }
    }
    pub fn orb(&mut self, p: V, r: V, c: u32, m: f32) {
        let k = if m == EYE || m == CLAY || m == MAT { 28 } else { 10 };
        self.ellipsoid(p, r, c, m, k)
    }
    pub fn ellipsoid(&mut self, p: V, r: V, c: u32, m: f32, k: usize) {
        let rings = k / 2;
        let mut last = Vec::with_capacity(k + 1);
        let mut row = Vec::with_capacity(k + 1);
        for j in 0..=rings {
            let (y, w) = (PI * (j as f32 / rings as f32 - 0.5)).sin_cos();
            for i in 0..=k {
                let (s, b) = (TAU * i as f32 / k as f32).sin_cos();
                let dir = vec(s * w, y, b * w);
                row.push((p + dir * r, (dir / r).normalize()))
            }
            if j > 0 {
                for i in 0..k {
                    let (a, b, d, e) = (last[i], last[i + 1], row[i], row[i + 1]);
                    for (v, n) in [a, b, d, b, e, d] {
                        self.vertex(v, n, c, m, 0.)
                    }
                }
            }
            std::mem::swap(&mut last, &mut row);
            row.clear();
        }
    }
    pub fn ring(&mut self, p: V, r: f32, w: f32, c: u32, m: f32) {
        self.arc(p, r, w, 0., TAU, 40, c, m)
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "The two radii and angular interval describe a torus segment."
    )]
    pub fn arc(&mut self, p: V, r: f32, w: f32, a: f32, b: f32, k: usize, c: u32, m: f32) {
        let point = |i: usize, j: usize| {
            let angle = a + (b - a) * (i as f32 / k as f32);
            let v = vec(angle.sin(), 0., angle.cos());
            let (s, co) = (j as f32 * TAU / 8.).sin_cos();
            let n = v * co + Y * s;
            (p + v * r + n * w, n)
        };
        for i in 0..k {
            for j in 0..8 {
                let (a, b, d, e) = (point(i, j), point(i + 1, j), point(i, j + 1), point(i + 1, j + 1));
                for (v, n) in [a, b, d, b, e, d] {
                    self.vertex(v, n, c, m, 0.)
                }
            }
        }
    }
    pub fn blade(&mut self, p: V, tip: V, side: V, c: u32, d: u32) {
        let mid = p.lerp(tip, 0.47) + Y * (tip.y - p.y) * 0.12;
        for (v, n, t) in [
            (p - side, c, 0.),
            (p + side, c, 0.),
            (mid - side * 0.65, d, 0.38),
            (p + side, c, 0.),
            (mid + side * 0.65, d, 0.38),
            (mid - side * 0.65, d, 0.38),
            (mid - side * 0.65, d, 0.38),
            (mid + side * 0.65, d, 0.38),
            (tip, d, 1.),
        ] {
            self.vertex(v, Y, n, BLADE, t)
        }
    }
    pub fn water(&mut self, p: V, w: f32, depth: f32) {
        let (nx, nz) = (96, 72);
        let f = |i, j| {
            p + vec(
                (i as f32 / nx as f32 - 0.5) * w,
                0.,
                (j as f32 / nz as f32 - 0.5) * depth,
            )
        };
        for j in 0..nz {
            for i in 0..nx {
                self.quad([f(i, j), f(i, j + 1), f(i + 1, j + 1), f(i + 1, j)], 0x40acad, WATER)
            }
        }
    }
}

// Open surface of revolution. Profile goes from base to lip and down
// the inside, so a cut in a bowl or tile exposes the real wall thickness.
impl Set {
    pub fn lathe(&mut self, profile: &[(f32, f32)], start: f32, end: f32, k: usize, c: u32, m: f32) {
        for seg in profile.windows(2) {
            let [(r, y), (s, z)] = [seg[0], seg[1]];
            let point = |i| {
                let a = mix(start, end, i as f32 / k as f32);
                let d = vec(a.sin(), 0., a.cos());
                (d * r + Y * y, d * s + Y * z, (d * (z - y) + Y * (r - s)).normalize())
            };
            let mut last = point(0);
            for i in 1..=k {
                let (a, b, n) = last;
                let (d, e, o) = point(i);
                for (v, w) in [(a, n), (d, o), (b, n), (d, o), (e, o), (b, n)] {
                    self.vertex(v, w, c, m, 0.);
                }
                last = (d, e, o);
            }
        }
    }
    pub fn cord(&mut self, a: V, mid: V, b: V, r: f32, c: u32, m: f32) {
        let mut prev = a;
        for i in 1..=14 {
            let u = i as f32 / 14.;
            let p = a.lerp(mid, u).lerp(mid.lerp(b, u), u);
            self.cone(prev, p, r, r, 6, c, m);
            prev = p;
        }
    }
}
pub fn tint(c: u32, k: f32) -> u32 {
    let v = super::super::garden::tint(rgb(c), k);
    (u32::from(v.r) << 16) | (u32::from(v.g) << 8) | u32::from(v.b)
}
pub const NEEDLES: f32 = 13.;
pub const PLASTER: f32 = 14.;
pub const BED: f32 = 15.;
pub const STREAM: f32 = 16.;
pub const ASH: f32 = 17.;

pub const BAMBOO: f32 = 19.;

pub const GUARDIAN: f32 = 21.;
pub const SPROUT: f32 = 22.;
pub const PUFF: f32 = 23.;
pub const CARRIER: f32 = 24.;
pub const POTTER: f32 = 25.;
// Interpolate adjacent sections including their changing width and depth.
pub type Section = [f32; 5];
pub fn section(profile: &[Section], u: f32) -> Section {
    let u = u.clamp(0., (profile.len() - 1) as f32);
    let i = u.floor() as usize;
    let t = u - i as f32;
    let end = profile.len() - 1;
    std::array::from_fn(|k| {
        let a = profile[i.saturating_sub(1)][k];
        let b = profile[i][k];
        let c = profile[(i + 1).min(end)][k];
        let d = profile[(i + 2).min(end)][k];
        b + 0.5 * t * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)))
    })
}

// Draw a smooth, two-sided patch. Sample shared vertices only once and
// evaluate normals across longitudinal and transverse profile lines.
pub fn patch(
    m: &mut Set,
    nx: usize,
    ny: usize,
    mat: f32,
    point: impl Fn(f32, f32) -> V,
    paint: impl Fn(f32, f32) -> u32,
) {
    let count = (nx + 1) * (ny + 1);
    let mut vertices = Vec::with_capacity(count);
    for j in 0..=ny {
        for i in 0..=nx {
            let u = i as f32 / nx as f32;
            let v = j as f32 / ny as f32;
            vertices.push((point(u, v), V::ZERO, paint(u, v)));
        }
    }
    for j in 0..=ny {
        for i in 0..=nx {
            let k = j * (nx + 1) + i;
            let du = vertices[k + usize::from(i < nx)].0 - vertices[k - usize::from(i > 0)].0;
            let dv = vertices[k + (nx + 1) * usize::from(j < ny)].0 - vertices[k - (nx + 1) * usize::from(j > 0)].0;
            let n = du.cross(dv);
            vertices[k].1 = if n.length() > 1e-9 { n.normalize() } else { Y };
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            let b = a + nx + 1;
            for index in [a, a + 1, b, b, a + 1, b + 1] {
                let (p, n, c) = vertices[index];
                if mat >= GUARDIAN {
                    // Encode a local face coordinate and front mask before the
                    // body transform. Ink stays glued to the turning surface.
                    let (half_width, half_height) = if mat == GUARDIAN { (1.01, 0.86) } else { (1., 1.) };
                    let x = p.x / half_width;
                    let y = p.y / half_height;
                    let mut pigment = rgb(c);
                    if p.z < 0.14 {
                        pigment.a = 0
                    }
                    m.geo
                        .lit(m.frame.point(p), m.frame.dir(n), pigment, [mat + x * 0.25, y])
                } else {
                    m.vertex(p, n, c, mat, 0.)
                }
            }
        }
    }
}
