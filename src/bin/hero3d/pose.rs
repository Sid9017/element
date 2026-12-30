//! How a rigid model, or one part of it, stands at this moment. Models have no bones: every motion is the pose of a
//! whole part, worked out from the state of the game alone. The same state always gives the same picture.
use super::wpe::PropKind;
use raylib_sys::{Matrix, Vector3 as V};

/// Where a model stands and which way its own x, y and z point there: three directions, one metre long and square to
/// each other unless it is `sheared`.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: V,
    pub x: V,
    pub y: V,
    pub z: V,
}

impl Frame {
    /// Upright; its z points to `(sin yaw, cos yaw)`.
    pub fn upright(at: V, yaw: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        Self { at, x: V::new(c, 0.0, -s), y: V::new(0.0, 1.0, 0.0), z: V::new(s, 0.0, c) }
    }

    /// Turned about x, y and z by these angles, as raylib's `MatrixRotateXYZ` does.
    pub fn turned(at: V, [x, y, z]: [f32; 3]) -> Self {
        Self::upright(at, 0.0).pitched(x).yawed(y).rolled(z)
    }

    /// Standing square on a slope whose normal is `up`; seen from above its z still points to `(sin yaw, cos yaw)`.
    pub fn on_slope(at: V, up: V, yaw: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        let y = up.normalize();
        let z = V::new(s, -(up.x * s + up.z * c) / up.y, c).normalize();
        Self { at, x: y.cross(z), y, z }
    }

    /// Turned about its own x: for `a > 0` its z dips.
    pub fn pitched(self, a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self { y: self.y * c + self.z * s, z: self.z * c - self.y * s, ..self }
    }

    /// Turned about its own y: for `a > 0` its z goes towards its x.
    pub fn yawed(self, a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self { z: self.z * c + self.x * s, x: self.x * c - self.z * s, ..self }
    }

    /// Turned about its own z: for `a > 0` its x rises.
    pub fn rolled(self, a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self { x: self.x * c + self.y * s, y: self.y * c - self.x * s, ..self }
    }

    /// Its upper parts shifted along its z against the lower ones, by `slant` metres for every metre of height.
    pub fn sheared(self, slant: f32) -> Self {
        Self { y: self.y + self.z * slant, ..self }
    }

    /// Where a point of it, `(x, up, z)`, is in the world.
    pub fn point(&self, p: [f32; 3]) -> V {
        self.at + self.x * p[0] + self.y * p[1] + self.z * p[2]
    }

    /// The same directions, but standing at a point of it.
    pub fn at_point(self, p: [f32; 3]) -> Self {
        Self { at: self.point(p), ..self }
    }

    pub fn moved(self, by: V) -> Self {
        Self { at: self.at + by, ..self }
    }
}

/// A model as it is drawn just now.
#[derive(Clone, Copy, Debug)]
pub struct Posed {
    pub kind: PropKind,
    pub frame: Frame,
    /// How it is stretched along its own axes.
    pub scale: V,
    pub tint: [f32; 3],
    /// Radius of a ball that holds all of it.
    pub cull: f32,
    /// Whether it is painted with its eyes shut, if there is such a picture of it.
    pub shut: bool,
    /// Which piece of the model this is, as `rig_gorge.py` numbers them. A model in one piece has only the first.
    pub piece: u8,
}

impl Posed {
    pub fn new(kind: PropKind, frame: Frame, cull: f32) -> Self {
        Self { kind, frame, scale: V::new(1.0, 1.0, 1.0), tint: [1.0; 3], cull, shut: false, piece: 0 }
    }

    pub fn sized(self, x: f32, y: f32, z: f32) -> Self {
        Self { scale: V::new(x, y, z), ..self }
    }

    pub fn tinted(self, tint: [f32; 3]) -> Self {
        Self { tint, ..self }
    }

    pub fn eyes_shut(self, shut: bool) -> Self {
        Self { shut, ..self }
    }

    pub fn piece(self, piece: u8) -> Self {
        Self { piece, ..self }
    }

    /// Turned by `a` about the line along `axis` through `pivot`, both in the model's own space.
    pub fn swung(self, pivot: [f32; 3], axis: [f32; 3], a: f32) -> Self {
        let (hold, f) = (self.point(pivot), self.frame);
        let line = (f.x * axis[0] + f.y * axis[1] + f.z * axis[2]).normalize();
        let (s, c) = a.sin_cos();
        let turn = |v: V| v * c + line.cross(v) * s + line * (line.dot(v) * (1.0 - c));
        Self { frame: Frame { at: hold + turn(f.at - hold), x: turn(f.x), y: turn(f.y), z: turn(f.z) }, ..self }
    }

    /// Where a point of this model is in the world, however it is stretched.
    pub fn point(&self, p: [f32; 3]) -> V {
        self.frame.point([p[0] * self.scale.x, p[1] * self.scale.y, p[2] * self.scale.z])
    }

    pub fn matrix(&self) -> Matrix {
        let Frame { at, x, y, z } = self.frame;
        let (x, y, z) = (x * self.scale.x, y * self.scale.y, z * self.scale.z);
        Matrix {
            m0: x.x, m4: y.x, m8: z.x, m12: at.x,
            m1: x.y, m5: y.y, m9: z.y, m13: at.y,
            m2: x.z, m6: y.z, m10: z.z, m14: at.z,
            m3: 0.0, m7: 0.0, m11: 0.0, m15: 1.0,
        }
    }
}

pub fn mix(a: [f32; 3], b: [f32; 3], u: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u)
}

/// The way of something let go: it starts slowly, is quickest when it arrives, and settles after two small rebounds.
/// `u` runs from 0 to 1, and so does what comes out.
pub fn falls(u: f32) -> f32 {
    const LANDS: f32 = 0.72;
    const REBOUNDS: [(f32, f32); 2] = [(0.17, 0.045), (0.11, 0.012)];
    let u = u.clamp(0.0, 1.0);
    if u < LANDS {
        return (u / LANDS).powi(2);
    }
    let mut from = LANDS;
    for (long, high) in REBOUNDS {
        if u < from + long {
            let q = (u - from) / long;
            return 1.0 - high * 4.0 * q * (1.0 - q);
        }
        from += long;
    }
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use raylib_sys as rl;

    fn close(a: V, b: V) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn a_frame_turns_a_model_as_raylib_does() {
        let at = V::new(3.0, 1.0, -2.0);
        for k in 0..12 {
            let a = k as f32 * 0.55 - 3.0;
            let m = unsafe { rl::MatrixRotateY(a) };
            let f = Frame::upright(at, a);
            assert!(close(f.x, V::new(m.m0, m.m1, m.m2)) && close(f.z, V::new(m.m8, m.m9, m.m10)));
            let upright = Frame::upright(at, 0.0);
            let pairs = unsafe { [(upright.pitched(a), rl::MatrixRotateX(a)), (upright.yawed(a), rl::MatrixRotateY(a)), (upright.rolled(a), rl::MatrixRotateZ(a))] };
            for (f, m) in pairs {
                assert!(close(f.x, V::new(m.m0, m.m1, m.m2)) && close(f.y, V::new(m.m4, m.m5, m.m6)) && close(f.z, V::new(m.m8, m.m9, m.m10)));
            }
            let all = [a, 1.3 - a, 0.4 * a];
            let (f, m) = (Frame::turned(at, all), unsafe { rl::MatrixRotateXYZ(V::new(all[0], all[1], all[2])) });
            assert!(close(f.x, V::new(m.m0, m.m1, m.m2)) && close(f.y, V::new(m.m4, m.m5, m.m6)) && close(f.z, V::new(m.m8, m.m9, m.m10)));
        }
    }

    #[test]
    fn a_frame_stays_square_on_any_slope() {
        for k in 0..64 {
            let (yaw, lean) = (k as f32 * 0.7, 0.1 + 0.008 * k as f32);
            let up = V::new(lean * (k as f32).cos(), 1.0, lean * (k as f32).sin());
            let f = Frame::on_slope(V::default(), up, yaw).pitched(0.3).rolled(-0.2).yawed(1.1);
            for (a, b) in [(f.x, f.y), (f.y, f.z), (f.z, f.x)] {
                assert!(a.dot(b).abs() < 1e-5 && (a.length() - 1.0).abs() < 1e-5);
            }
            assert!(close(f.x.cross(f.y), f.z), "it is not mirrored");
            let f = Frame::on_slope(V::default(), up, yaw);
            assert!(close(f.y, up.normalize()) && (f.z.x * yaw.cos() - f.z.z * yaw.sin()).abs() < 1e-5, "it still looks that way");
        }
    }

    #[test]
    fn what_falls_never_leaps() {
        let mut before = 0.0;
        for k in 0..=200 {
            let now = falls(k as f32 / 200.0);
            assert!((now - before).abs() < 0.016 && (0.0..=1.0).contains(&now));
            before = now;
        }
        assert_eq!((falls(0.0), falls(1.0), falls(2.0)), (0.0, 1.0, 1.0));
    }
}
