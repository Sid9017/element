//! Chapter 2 local poses. +X root to tip, +Y up, +Z across. Metres and seconds.
//! Bind once from the imported rest mesh. Apply the instance transform *after* deformation.

use std::f32::consts::PI;

pub type Point = [f32; 3];

fn mix(a: Point, b: Point, t: f32) -> Point {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// GLBs have unit longest extent. Use the actual root and span along the binding
/// axis (X for blades, Y for flowers), including when the root isn't at the origin.
#[derive(Clone, Copy)]
pub struct Bind {
    pub root: Point,
    pub span: f32,
    pub metres: f32,
}

impl Bind {
    pub fn point(self, p: Point) -> Point {
        let scale = self.metres / self.span;
        std::array::from_fn(|i| (p[i] - self.root[i]) * scale)
    }
}

#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    // Exact underdamped step with a constant target over this physics substep.
    fn step(&mut self, dt: f32, target: f32, omega: f32, damping: f32) {
        let a = omega * damping;
        let b = omega * (1.0 - damping * damping).sqrt();
        let (sin, cos) = (b * dt).sin_cos();
        let decay = (-a * dt).exp();
        let d = self.x - target;
        self.x = target + decay * (d * cos + (self.v + a * d) * sin / b);
        self.v = decay * (self.v * cos - (omega * omega * d + a * self.v) * sin / b);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum LeafKind {
    HorizontalDewLeaf,
    ArchedDewLeaf,
}

impl LeafKind {
    pub fn length(self) -> f32 {
        match self {
            Self::HorizontalDewLeaf => 4.6,
            Self::ArchedDewLeaf => 5.4,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Load {
    Water,
    HangingWater,
    Ink,
}

/// M09. Only the WoodBark rib carries weight. Its upper and wet underside
/// anchors, leaf flesh and droplets all take the same displacement at a given s.
pub struct Leaf {
    kind: LeafKind,
    bend: [Spring; 17],
    sway: f32,
    release: Option<Point>,
}

impl Leaf {
    pub fn new(kind: LeafKind) -> Self {
        Self {
            kind,
            bend: [Spring::default(); 17],
            sway: 0.0,
            release: None,
        }
    }

    /// Normalized arc coordinate of a GLB vertex from the actual monotone rest
    /// rib, sampled at equal arc intervals. Bind upper/lower contacts the same way.
    pub fn coordinate(rib: &[Point; 17], x: f32) -> f32 {
        let i = rib.partition_point(|p| p[0] <= x).saturating_sub(1).min(15);
        let t = (x - rib[i][0]) / (rib[i + 1][0] - rib[i][0]);
        (i as f32 + t.clamp(0.0, 1.0)) / 16.0
    }

    fn segment(s: f32) -> (usize, f32) {
        let x = 16.0 * s.clamp(0.0, 1.0);
        let i = (x as usize).min(15);
        (i, x - i as f32)
    }

    fn shift(&self, i: usize) -> Point {
        [0.0, -self.bend[i].x, self.sway * (i as f32 / 16.0).powi(2)]
    }

    /// Rest position in metres, including the imported arch. Never add a second arch.
    pub fn point(&self, s: f32, [x, y, z]: Point) -> Point {
        let (i, t) = Self::segment(s);
        let [_, dy, dz] = mix(self.shift(i), self.shift(i + 1), t);
        [x, y + dy, z + dz]
    }

    /// Supply the desired 17 rest anchors (top, underside or edge). Returns the
    /// actual point and the unnormalized tangent of its current segment.
    pub fn sample(&self, rib: &[Point; 17], s: f32) -> (Point, Point) {
        let (i, t) = Self::segment(s);
        let a = self.point(i as f32 / 16.0, rib[i]);
        let b = self.point((i + 1) as f32 / 16.0, rib[i + 1]);
        (mix(a, b, t), std::array::from_fn(|j| b[j] - a[j]))
    }

    /// Pass the previous contact and signed normalized crosswind. Carry the
    /// rider by the returned delta before moving along the rib or detaching.
    pub fn step(&mut self, dt: f32, wind: f32, contact: Option<(f32, Load)>) -> Point {
        let u = contact.map_or(0.0, |(u, _)| u.clamp(0.0, 1.0));
        let before = self.point(u, [0.0; 3]);
        let ink = matches!(contact, Some((_, Load::Ink)));
        let arch = self.kind == LeafKind::ArchedDewLeaf;
        let d: f32 = if arch { 1.45 } else { 1.05 };
        // A lighter rider must not snap the previous ink deflection back in one frame.
        let stop = if ink {
            if arch {
                1.74
            } else {
                1.26
            }
        } else {
            d.max(self.bend[16].x)
        };
        let crown = if arch { 0.6 } else { 0.3 } * (PI * u).sin().powi(2);
        for (i, spring) in self.bend.iter_mut().enumerate() {
            let s = i as f32 / 16.0;
            let (a, b) = (s.min(u), s.max(u));
            let sag = d * a * a * (3.0 * b - a) * 0.5 + crown * (PI * s).sin().powi(2);
            spring.step(dt, sag * if ink { 1.2 } else { 1.0 }, 16.0, 0.64);
            if i == 16 && spring.x > stop {
                spring.x = stop;
                spring.v = 0.0;
            }
        }
        self.sway = wind.clamp(-1.0, 1.0) * if contact.is_some() { 0.04 } else { 0.18 };
        let after = self.point(u, [0.0; 3]);
        let delta: Point = std::array::from_fn(|i| after[i] - before[i]);
        self.release = contact
            .filter(|_| dt > 0.0)
            .map(|_| [0.0, (delta[1] / dt).clamp(-0.8, 0.8), delta[2] / dt]);
        delta
    }

    /// Consume once on jump/drop, including BEFORE changing HangingWater to ink.
    /// Subsequent steps use None until a fresh external contact is confirmed.
    pub fn take_release(&mut self) -> Option<Point> {
        self.release.take()
    }
}

/// M14 GiantFernBridge. Save `triggered` even if interrupted during unfurling.
#[derive(Default)]
pub struct Fern {
    elapsed: Option<f64>,
}

impl Fern {
    pub const LENGTH: f32 = 7.0;
    pub const DURATION: f32 = 1.4;

    pub fn restored(triggered: bool) -> Self {
        Self {
            elapsed: triggered.then_some(Self::DURATION as f64),
        }
    }

    pub fn triggered(&self) -> bool {
        self.elapsed.is_some()
    }

    pub fn step(&mut self, dt: f32, water_at_root: bool) {
        if water_at_root {
            self.elapsed.get_or_insert(0.0);
        }
        if let Some(t) = &mut self.elapsed {
            *t = (*t + dt as f64).min(Self::DURATION as f64);
        }
    }

    /// Gate the actual rib surface query. Never offer a deck on the moving coil.
    pub fn supports(&self, x: f32, z: f32) -> bool {
        self.elapsed == Some(Self::DURATION as f64) && (0.0..=Self::LENGTH).contains(&x) && z.abs() <= 1.4
    }

    pub fn pose(&self) -> FernPose {
        FernPose::at(self.elapsed.unwrap_or_default() as f32)
    }
}

/// Build once per frame. Integrate a tightening spiral from the unfurled part
/// towards the tip, then transport the imported vertices with their cross section.
pub struct FernPose {
    time: f32,
    spine: [Point; 65],
}

impl FernPose {
    pub fn at(time: f32) -> Self {
        let time = time.clamp(0.0, Fern::DURATION);
        let q = smooth(0.3, 1.15, time);
        let seat = smooth(1.15, 1.32, time) - 0.22 * (PI * smooth(1.32, 1.4, time)).sin();
        let lift = 0.12 * (smooth(0.0, 0.3, time) - smooth(0.3, 0.65, time)) + 0.16 * q * (1.0 - seat);
        let mut spine = [[0.0; 3]; 65];
        for i in 1..=64 {
            let s = (i as f32 - 0.5) / 64.0;
            let (sin, cos) = (3.0 * PI * (s - q).max(0.0).powf(1.4)).sin_cos();
            let [x, y, _] = spine[i - 1];
            spine[i] = [
                x + Fern::LENGTH * cos / 64.0,
                y + (Fern::LENGTH * sin + 2.0 * s * lift) / 64.0,
                0.0,
            ];
        }
        Self { time, spine }
    }

    /// Mix dry and imported wet RGB with this factor. Preserve texture AO alpha.
    pub fn wet(&self, s: f32) -> f32 {
        smooth(0.02 + 0.57 * s, 0.34 + 0.66 * s, self.time).max(0.15 * (1.0 - smooth(0.0, 0.07, s)))
    }

    pub fn rgb(&self, s: f32, dry: [f32; 3], wet: [f32; 3]) -> [f32; 3] {
        mix(dry, wet, self.wet(s))
    }

    /// Bind s=x/7 on the stem. On the 14 feather pairs use the s of their
    /// attachment for the whole feather, preserving its local longitudinal detail.
    pub fn point(&self, s: f32, rest: Point) -> Point {
        if self.time >= Fern::DURATION {
            return rest;
        }
        let s = s.clamp(0.0, 1.0);
        let i = ((64.0 * s) as usize).min(63);
        let (a, b) = (self.spine[i], self.spine[i + 1]);
        let f = 64.0 * s - i as f32;
        let [x, y, _] = mix(a, b, f);
        // Interpolate node tangents too, so thick sections stay continuous at joins.
        let tangent = |j: usize| {
            let l = j.saturating_sub(1);
            let r = (j + 1).min(64);
            std::array::from_fn(|k| (self.spine[r][k] - self.spine[l][k]) / (r - l) as f32)
        };
        let [dx, dy, _] = mix(tangent(i), tangent(i + 1), f);
        let len = dx.hypot(dy);
        let swell =
            1.0 + 0.15 * (1.0 - smooth(0.0, 0.12, s)) * (smooth(0.0, 0.3, self.time) - smooth(0.3, 0.65, self.time));
        let spread = smooth(0.4 + 0.75 * s, 0.65 + 0.75 * s, self.time);
        let (along, up) = (rest[0] - Fern::LENGTH * s, rest[1] * swell);
        [
            x + (along * dx - up * dy) / len,
            y + (along * dy + up * dx) / len,
            rest[2] * (0.12 + 0.88 * spread),
        ]
    }
}

/// CPU buffer in original GLB index order. Reuse the original UVs, indices and AO.
/// RGB multiplies the wet albedo, so a settled fern uses the untouched texture.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Vertex {
    pub position: Point,
    pub normal: Point,
    pub tint: Point,
}

/// The immutable binding and one mutable frame. Allocate once per animated instance.
pub struct PlantMesh {
    rest: Vec<Vertex>,
    frame: Vec<Vertex>,
    corners: Vec<u16>,
    length: f32,
    axis_y: f32,
    bearing: bool,
}

fn unit([x, y, z]: Point) -> Point {
    let len = (x * x + y * y + z * z).sqrt();
    if len > 1e-8 {
        [x / len, y / len, z / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

impl PlantMesh {
    /// Bottom-centred, unit X extent. Rebase to the root plane in metres without
    /// flattening the baked arch or recentering the individual cross sections.
    pub fn bind(shape: &crate::gpu::Triangles, length: f32) -> Self {
        let (lo, hi) = shape.bounds();
        let bind = Bind {
            root: [lo[0], lo[1], 0.0],
            span: hi[0] - lo[0],
            metres: length,
        };
        let rest: Vec<_> = shape
            .points()
            .iter()
            .zip(shape.normals())
            .map(|(p, n)| Vertex {
                position: bind.point([p.x, p.y, p.z]),
                normal: unit([n.x, n.y, n.z]),
                tint: [1.0; 3],
            })
            .collect();
        let axis_y = bind.point(hi)[1] * 0.5;
        Self {
            frame: rest.clone(),
            rest,
            corners: shape.corners().to_vec(),
            length,
            axis_y,
            bearing: false,
        }
    }

    pub fn vertices(&self) -> &[Vertex] {
        &self.frame
    }

    pub fn leaf(&mut self, leaf: &Leaf) {
        debug_assert_eq!(self.length, leaf.kind.length());
        self.bearing = true;
        for (v, rest) in self.frame.iter_mut().zip(&self.rest) {
            let s = rest.position[0] / self.length;
            let (i, _) = Leaf::segment(s);
            let (a, b) = (leaf.shift(i), leaf.shift(i + 1));
            let [x, y, z] = rest.normal;
            // Inverse transpose of the vertical and lateral shears along X.
            let slope = ((b[1] - a[1]) * y + (b[2] - a[2]) * z) * 16.0 / self.length;
            v.normal = unit([x - slope, y, z]);
            v.position = leaf.point(s, rest.position);
        }
    }

    pub fn fern(&mut self, fern: &Fern, dry_tint: Point) {
        debug_assert_eq!(self.length, Fern::LENGTH);
        self.bearing = fern.supports(0.0, 0.0);
        if self.bearing {
            self.frame.copy_from_slice(&self.rest);
            return;
        }
        let pose = fern.pose();
        let axis = self.axis_y;
        // Same continuous binding at every UV seam. Rotate about the middle of
        // the blade thickness rather than swinging the entire bottom-centred box.
        let deform = |p: Point| {
            let [x, y, z] = pose.point(p[0] / Fern::LENGTH, [p[0], p[1] - axis, p[2]]);
            [x, y + axis, z]
        };
        for (v, rest) in self.frame.iter_mut().zip(&self.rest) {
            let [x, y, z] = rest.position;
            let s = x / Fern::LENGTH;
            v.position = deform(rest.position);
            v.tint = pose.rgb(s, dry_tint, [1.0; 3]);
            // Columns of the deformation gradient. Only X is nonlinear, so Y
            // and Z can be differenced over a whole metre without cancellation.
            let l = (x - 0.001).max(0.0);
            let r = (x + 0.001).min(Fern::LENGTH);
            let a = deform([l, y, z]);
            let b = deform([r, y, z]);
            let up = deform([x, y + 1.0, z]);
            let side = deform([x, y, z + 1.0]);
            let [dx, dy, dz]: Point = std::array::from_fn(|i| (b[i] - a[i]) / (r - l));
            let (ux, uy, w) = (up[0] - v.position[0], up[1] - v.position[1], side[2] - v.position[2]);
            let [nx, ny, nz] = rest.normal;
            let k = nx * w - nz * dz;
            v.normal = unit([uy * k - dy * w * ny, dx * w * ny - ux * k, (dx * uy - dy * ux) * nz]);
        }
    }

    /// Query the highest or lowest triangle at an actual rib contact in this
    /// frame. For M09 the caller tests the rib footprint and water state first.
    /// M14 additionally gates the whole 2.8 m strip on the same frame's latch.
    pub fn surface(&self, x: f32, z: f32, underside: bool) -> Option<f32> {
        if !self.bearing || (self.length == Fern::LENGTH && (underside || z.abs() > 1.4)) {
            return None;
        }
        let mut hit: Option<f32> = None;
        for tri in self.corners.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| self.frame[tri[i] as usize].position);
            if x < a[0].min(b[0]).min(c[0]) || x > a[0].max(b[0]).max(c[0]) {
                continue;
            }
            let (bx, bz, cx, cz) = (b[0] - a[0], b[2] - a[2], c[0] - a[0], c[2] - a[2]);
            let det = bx * cz - bz * cx;
            if det.abs() < 1e-9 {
                continue;
            }
            let (rx, rz) = (x - a[0], z - a[2]);
            let (u, v) = ((rx * cz - rz * cx) / det, (bx * rz - bz * rx) / det);
            if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 {
                let y = a[1] + (b[1] - a[1]) * u + (c[1] - a[1]) * v;
                hit = Some(hit.map_or(y, |old| if underside { old.min(y) } else { old.max(y) }));
            }
        }
        hit
    }
}

/// Rotate in the vertical plane containing the requested XZ direction.
fn tilt([x, y, z]: Point, [a, b]: [f32; 2]) -> Point {
    let angle = a.hypot(b);
    if angle == 0.0 {
        return [x, y, z];
    }
    let (u, v) = (a / angle, b / angle);
    let (sin, cos) = angle.sin_cos();
    let along = x * u + z * v;
    let d = along * (cos - 1.0) - y * sin;
    [x + u * d, y * cos + along * sin, z + v * d]
}

/// One per AltarBell or HangingChime. AltarCurb and WindChimes stay fixed.
/// Bind with the suspension point as origin and the actual pivot-to-COM length.
#[derive(Default)]
pub struct Bell {
    axes: [Spring; 2],
    echo: f64,
}

impl Bell {
    pub fn strike(&mut self, angular_impulse: [f32; 2]) {
        for (axis, dv) in self.axes.iter_mut().zip(angular_impulse) {
            axis.v += dv;
        }
        self.echo = 8.0;
    }

    /// Gravity from WPE, local XZ wind acceleration in m/s². Returns the M18
    /// impact window only. Sustained side sources depend on their live wind path.
    pub fn step(&mut self, dt: f32, length: f32, gravity: f32, wind: [f32; 2]) -> bool {
        let omega = (gravity / length).sqrt();
        for (axis, accel) in self.axes.iter_mut().zip(wind) {
            axis.step(dt, accel.atan2(gravity), omega, 0.10);
        }
        self.echo = (self.echo - dt as f64).max(0.0);
        self.echo > 0.0
    }

    pub fn point(&self, rest: Point) -> Point {
        tilt(rest, [self.axes[0].x, self.axes[1].x])
    }
}

/// Bellflower #105. Bind each of the five stems about its own root. Pass its
/// own phase and signed XZ wind bend (radians). Soft foliage has no collider.
pub fn bellflower(rest: Point, height: f32, phase: f32, wind: [f32; 2]) -> Point {
    let w = (rest[1] / height).clamp(0.0, 1.0) * (0.88 + 0.12 * phase.sin());
    tilt(rest, [-wind[0] * w, -wind[1] * w])
}

#[cfg(test)]
mod tests {
    use super::*;
    use LeafKind::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-5, "{a} vs {b}");
    }

    #[test]
    fn leaves_follow_the_imported_top_and_underside_in_both_directions() {
        for kind in [HorizontalDewLeaf, ArchedDewLeaf] {
            let bind = Bind {
                root: [-0.5, 0.0, 0.0],
                span: 1.0,
                metres: kind.length(),
            };
            close(bind.point([0.5, 0.0, 0.0])[0], kind.length());
            for fps in [30, 60] {
                let dt = 1.0 / fps as f32;
                for (side, load) in [(0.04, Load::Water), (-0.06, Load::HangingWater)] {
                    let mut leaf = Leaf::new(kind);
                    let rib = std::array::from_fn(|i| {
                        let s = i as f32 / 16.0;
                        let arch = if kind == ArchedDewLeaf {
                            0.68 * (s * PI).sin()
                        } else {
                            0.0
                        };
                        [s * kind.length(), arch + side, 0.0]
                    });
                    for j in 0..=2 * fps {
                        let u = 1.0 - (j as f32 / fps as f32 - 1.0).abs();
                        let (before, _) = leaf.sample(&rib, u);
                        let delta = leaf.step(dt, 1.2, Some((u, load)));
                        let (after, tangent) = leaf.sample(&rib, u);
                        let rest = mix(rib[Leaf::segment(u).0], rib[Leaf::segment(u).0 + 1], Leaf::segment(u).1);
                        let vertex = leaf.point(Leaf::coordinate(&rib, rest[0]), rest);
                        for k in 0..3 {
                            close(after[k], before[k] + delta[k]);
                            close(after[k], vertex[k]);
                        }
                        assert!(tangent[0] > 0.0 && after[2] <= 0.04);
                        assert_eq!(leaf.sample(&rib, 0.0).0, rib[0]);
                    }
                }
            }
        }
    }

    #[test]
    fn arch_drops_then_recovers_and_tip_has_separate_load_stops() {
        for (kind, d, stop) in [(HorizontalDewLeaf, 1.05, 1.26), (ArchedDewLeaf, 1.45, 1.74)] {
            let mut leaf = Leaf::new(kind);
            leaf.step(2.0, 0.0, Some((0.5, Load::HangingWater)));
            let crown = if kind == ArchedDewLeaf { 0.6 } else { 0.3 };
            close(leaf.bend[8].x, d * 0.125 + crown);
            for (load, scale, max) in [(Load::Water, 1.0, d), (Load::Ink, 1.2, stop)] {
                for _ in 0..120 {
                    leaf.step(1.0 / 60.0, 0.0, Some((1.0, load)));
                    assert!(leaf.bend[16].x <= max);
                }
                close(leaf.bend[16].x, d * scale);
                close(leaf.bend[8].x, d * 0.3125 * scale);
            }
        }
    }

    #[test]
    fn drop_is_one_shot_and_rebound_stays_below_eight_percent() {
        for fps in [30, 60] {
            let dt = 1.0 / fps as f32;
            let mut leaf = Leaf::new(ArchedDewLeaf);
            leaf.step(dt, 0.0, Some((1.0, Load::HangingWater)));
            leaf.step(dt, 0.0, Some((1.0, Load::HangingWater)));
            close(leaf.take_release().unwrap()[1], -0.8);
            assert!(leaf.take_release().is_none());
            leaf.step(2.0, 0.0, Some((1.0, Load::Water)));
            leaf.take_release();
            for _ in 0..fps / 2 {
                leaf.step(dt, -1.5, None);
                assert!(leaf.bend[16].x >= -0.08 * 1.45);
                assert!(leaf.take_release().is_none());
            }
            assert!(leaf.bend[16].x.abs() < 0.01);
            close(leaf.sway, -0.18);
        }
    }

    #[test]
    fn fern_greens_from_root_and_settles_without_swapping_meshes() {
        let tip = [7.0, 0.0, 0.0];
        let dry = FernPose::at(0.0);
        assert!(dry.point(1.0, tip)[0] < 1.0);
        let soaking = FernPose::at(0.3);
        assert!(soaking.wet(0.0) > soaking.wet(0.5));
        close(soaking.wet(1.0), 0.0);
        let mut last = dry.point(1.0, tip);
        for i in 1..=1400 {
            let pose = FernPose::at(i as f32 / 1000.0);
            let p = pose.point(1.0, tip);
            assert!((p[0] - last[0]).hypot(p[1] - last[1]) < 0.04);
            assert_eq!(pose.point(0.0, [0.0; 3]), [0.0; 3]);
            if i == 1150 {
                close(p[0], 7.0);
                close(p[1], 0.16);
            }
            last = p;
        }
        assert_eq!(last, tip);
        let open = FernPose::at(1.4);
        assert_eq!(open.rgb(1.0, [0.0; 3], [1.0; 3]), [1.0; 3]);
        let feather = [3.9, 0.12, -1.6];
        assert_eq!(open.point(0.5, feather), feather);
    }

    #[test]
    fn fern_latches_once_and_reload_finishes_an_interrupted_unfurl() {
        for fps in [30, 60] {
            let mut fern = Fern::default();
            fern.step(10.0, false);
            assert!(!fern.triggered());
            for frame in 0..fps * 14 / 10 {
                assert!(!fern.supports(3.5, 0.0));
                fern.step(1.0 / fps as f32, frame == 0 || frame == 10);
                assert!(Fern::restored(fern.triggered()).supports(7.0, 1.4));
            }
            assert!(fern.supports(7.0, -1.4));
            assert!(!fern.supports(7.01, 0.0) && !fern.supports(3.0, 1.41));
            fern.step(6.0, false);
            assert!(fern.supports(0.0, 0.0));
        }
    }

    fn imported(file: &str, length: f32) -> PlantMesh {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/scene/props")
            .join(file);
        let shape = crate::glb::read(&std::fs::read(path).unwrap()).unwrap();
        let (lo, hi) = shape.bounds();
        close(lo[0], -0.5);
        close(hi[0], 0.5);
        close(lo[1], 0.0);
        PlantMesh::bind(&shape, length)
    }

    fn check_seams(mesh: &PlantMesh) {
        let mut joined = std::collections::HashMap::new();
        for (p, v) in mesh.rest.iter().zip(mesh.vertices()) {
            assert!(v.position.iter().chain(&v.tint).all(|x| x.is_finite()));
            close(v.normal.iter().map(|x| x * x).sum(), 1.0);
            if let Some(previous) = joined.insert(p.position.map(f32::to_bits), v.position) {
                assert_eq!(previous, v.position, "split UV seam");
            }
        }
        assert!(joined.len() < mesh.rest.len());
    }

    #[test]
    fn imported_leaf_ribs_move_with_the_rendered_triangles() {
        for (file, kind) in [
            ("84_horizontal_dew_leaf.glb", HorizontalDewLeaf),
            ("85_arched_dew_leaf.glb", ArchedDewLeaf),
        ] {
            let mut mesh = imported(file, kind.length());
            let mut leaf = Leaf::new(kind);
            mesh.leaf(&leaf);
            let x = kind.length() * 0.5;
            let top = mesh.surface(x, 0.0, false).unwrap();
            let bottom = mesh.surface(x, 0.0, true).unwrap();
            assert!(top > bottom);
            let ptr = mesh.vertices().as_ptr();
            for _ in 0..60 {
                leaf.step(1.0 / 60.0, 0.0, Some((0.5, Load::HangingWater)));
            }
            mesh.leaf(&leaf);
            assert_eq!(ptr, mesh.vertices().as_ptr());
            for (side, original) in [(false, top), (true, bottom)] {
                let sampled = mesh.surface(x, 0.0, side).unwrap();
                let target = leaf.point(0.5, [x, original, 0.0])[1];
                assert!((sampled - target).abs() <= 0.05 && sampled < original);
            }
            assert!(mesh
                .rest
                .iter()
                .zip(mesh.vertices())
                .any(|(a, b)| (a.normal[0] - b.normal[0]).abs() > 0.01));
            check_seams(&mesh);
        }
    }

    #[test]
    fn imported_fern_lands_on_its_actual_mesh_only_at_one_point_four_seconds() {
        let mut mesh = imported("96_curled_giant_fern_bridge.glb", Fern::LENGTH);
        let mut fern = Fern::default();
        let ptr = mesh.vertices().as_ptr();
        for frame in 0..=84 {
            mesh.fern(&fern, [1.3, 0.7, 0.4]);
            assert_eq!(ptr, mesh.vertices().as_ptr());
            assert_eq!(mesh.surface(3.5, 0.0, false).is_some(), frame == 84);
            if [0, 18, 39, 69, 83, 84].contains(&frame) {
                check_seams(&mesh);
            }
            if frame == 0 {
                assert!(mesh.vertices().iter().all(|v| v.position[0] < 3.5 && v.tint[2] < 0.6));
            }
            fern.step(1.0 / 60.0, frame == 0);
        }
        assert!(mesh.surface(3.5, 1.41, false).is_none());
        for (a, b) in mesh.rest.iter().zip(mesh.vertices()) {
            assert_eq!(a.position, b.position);
            assert_eq!(a.normal, b.normal);
            assert_eq!(b.tint, [1.0; 3]);
        }
    }

    #[test]
    fn individual_bells_and_stems_keep_their_own_pivots() {
        let mut bell = Bell::default();
        let mut idle = Bell::default();
        let bob = [0.0, -0.7, 0.0];
        bell.strike([1.0, -0.5]);
        for i in 1..=480 {
            assert_eq!(bell.step(1.0 / 60.0, 0.7, 19.0, [0.0; 2]), i < 480);
            assert!(!idle.step(1.0 / 60.0, 0.7, 19.0, [0.0; 2]));
            let [x, y, z] = bell.point(bob);
            close(x.hypot(y).hypot(z), 0.7);
            assert_eq!(idle.point(bob), bob);
            assert_eq!(bell.point([0.0; 3]), [0.0; 3]);
            if i == 10 {
                assert!(x > 0.0 && z < 0.0);
            }
        }
        assert!(bell.point(bob)[0].abs() < 0.005);
        idle.step(1.0, 0.7, 19.0, [0.0, 3.0]);
        assert!(idle.point(bob)[2] > 0.0);
        let stem = |y, phase| bellflower([0.0, y, 0.0], 0.75, phase, [0.5, -0.2]);
        assert_eq!(stem(0.0, 0.0), [0.0; 3]);
        assert!(stem(0.75, 1.0)[0] > stem(0.75, 0.0)[0]);
        assert!(stem(0.75, 0.0)[2] < 0.0);
    }
}
