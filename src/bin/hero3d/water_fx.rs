//! Stylized North Double Waterfall, Water-Curtain Portal Veil (at North Gate, passable in Water form!),
//! and West Gorge Wooden Waterwheel cascade: once its sluice is open a current runs through the basin to the wheel, and a
//! spring wells up under the moss dock and carries it.
use super::{
    brook,
    garden::{rgb, tint},
    gpu::{flush, grain, Frustum, Material, Mesh, Triangles},
    quality,
    scene::{smooth, terrain, CASCADE_PLUNGE, GATE_POS, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, WHEEL_PLUNGE, WHEEL_WATER_LEVEL},
    sim::Hero,
    view::{CAM_DIR_X, CAM_DIR_Z},
    works::{self, Works},
    world_spec::world_spec,
};
use raylib_sys::{self as rl, Color, Matrix, Vector3 as V};
use std::f32::consts::TAU;

/// How `waterfall.frag` draws water that closes all round: without sides, and with a foot that breaks up.
const SKIRT: f32 = 0.25;

pub struct WaterFx {
    ribbons: Mesh,
    plunge_foam: Mesh,
    gate_curtain: Mesh,
    /// The current from the western sluice to the wheel, and the fall under the north-western one.
    current: Mesh,
    fall: Mesh,
    /// Foam where water comes down or presses through, each with its middle: at the western sluice, in the pool under the
    /// other one, at the foot of the stone bowl, under the wheel, and where the fall springs out of the ground.
    gushes: [Mesh; 5],
    /// The spring under the dock, one metre tall, and the foam around it.
    spring: Mesh,
    spring_foam: Mesh,
    mat: Material,
}

fn ribbon(m: &mut Triangles, samples: &[(V, f32, V)], side_axis: V, phase: f32) {
    let last = (samples.len() - 1) as f32;
    let samples: Vec<Rung> = samples.iter().enumerate().map(|(i, &(at, wide, normal))| Rung { at, side: side_axis * wide, normal, v: i as f32 / last }).collect();
    strip(m, &samples, phase);
}

/// Water runs from rung to rung: its middle, half its width as a vector, which way it faces, and how far down it is,
/// `0..1`. Near the end it turns to foam.
struct Rung {
    at: V,
    side: V,
    normal: V,
    v: f32,
}

fn strip(m: &mut Triangles, samples: &[Rung], phase: f32) {
    for pair in samples.windows(2) {
        let [Rung { at: p0, side: w0, normal: n0, v: v0 }, Rung { at: p1, side: w1, normal: n1, v: v1 }] = pair else { unreachable!() };
        let (p0, w0, n0, v0, p1, w1, n1, v1) = (*p0, *w0, *n0, *v0, *p1, *w1, *n1, *v1);
        let cols = 6;
        for c in 0..cols {
            let u0 = c as f32 / cols as f32;
            let u1 = (c + 1) as f32 / cols as f32;
            let s0 = u0 * 2. - 1.;
            let s1 = u1 * 2. - 1.;
            let a = p0 + w0 * s0;
            let b = p0 + w0 * s1;
            let d = p1 + w1 * s0;
            let e = p1 + w1 * s1;
            let col = Color::new(255, 255, 255, (phase * 255.) as u8);
            m.lit(a, n0, col, [u0, v0]);
            m.lit(b, n0, col, [u1, v0]);
            m.lit(d, n1, col, [u0, v1]);
            m.lit(b, n0, col, [u1, v0]);
            m.lit(e, n1, col, [u1, v1]);
            m.lit(d, n1, col, [u0, v1]);
        }
    }
}

fn foam_disc(m: &mut Triangles, center: V, rx: f32, rz: f32, phase: f32) {
    let col = Color::new(255, 255, 255, (phase * 255.) as u8);
    let n = V::new(0., 1., 0.);
    let a = center + V::new(-rx, 0., -rz);
    let b = center + V::new(rx, 0., -rz);
    let c = center + V::new(rx, 0., rz);
    let d = center + V::new(-rx, 0., rz);
    m.lit(a, n, col, [0., 0.]);
    m.lit(b, n, col, [1., 0.]);
    m.lit(c, n, col, [1., 1.]);
    m.lit(a, n, col, [0., 0.]);
    m.lit(c, n, col, [1., 1.]);
    m.lit(d, n, col, [0., 1.]);
}

/// Waterfalls that come over the edge of a rock and down its face. `Falls` of the gorge are all of this kind.
pub struct Falls {
    /// Each with the pace of its pattern.
    curtains: Vec<(Mesh, f32)>,
    foam: Vec<Mesh>,
    mat: Material,
}

/// The course of one of them, from its spring to its pool: the middle of the water and half its width as a vector. And its foam:
/// the middle, and how far it reaches both ways.
pub struct Fall {
    pub course: Vec<(V, V)>,
    pub foam: [(V, V, V); 3],
    /// Metres a second, as `wpe::Stream` has it for that height.
    pub pace: f32,
}

impl Fall {
    fn draft(&self, phase: f32) -> (Triangles, Triangles) {
        let way = &self.course;
        // The pattern runs evenly over its whole length.
        let mut gone = vec![0.0];
        way.windows(2).for_each(|p| gone.push(gone[gone.len() - 1] + (p[1].0 - p[0].0).length()));
        let all = gone[gone.len() - 1];
        let rungs: Vec<Rung> = way
            .iter()
            .enumerate()
            .map(|(k, &(at, side))| {
                let along = (way[(k + 1).min(way.len() - 1)].0 - way[k.saturating_sub(1)].0).normalize();
                let across = way[way.len() - 1].1.normalize();
                // Up while it lies on the rock, and out from the wall where it falls
                Rung { at, side, normal: along.cross(across), v: gone[k] / all }
            })
            .collect();
        let mut curtain = Triangles::default();
        strip(&mut curtain, &rungs, phase);
        let mut foam = Triangles::default();
        for (k, &(at, long, deep)) in self.foam.iter().enumerate() {
            let col = Color::new(255, 255, 255, ((phase + 0.3 * k as f32).fract() * 255.0) as u8);
            let corner = |u: f32, v: f32| (at + long * (2.0 * u - 1.0) + deep * (2.0 * v - 1.0) + V::new(0.0, 0.006 * k as f32, 0.0), [u, v]);
            for (at, uv) in [corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 0.), corner(1., 1.), corner(0., 1.)] {
                foam.lit(at, V::new(0.0, 1.0, 0.0), col, uv);
            }
        }
        (curtain, foam)
    }
}

impl Falls {
    /// Needs the window.
    pub fn new(all: impl Iterator<Item = Fall>) -> Self {
        // `waterfall.frag` lays its pattern 4.8 times over the whole length and moves it by 3 at the pace 1.
        let pattern = |fall: &Fall| fall.pace * 4.8 / 3.0 / fall.course.windows(2).map(|p| (p[1].0 - p[0].0).length()).sum::<f32>();
        let (curtains, foam) = all
            .enumerate()
            .map(|(k, fall)| (pattern(&fall), fall.draft(0.2 + 0.15 * k as f32)))
            .map(|(pace, (c, f))| ((c.pack().upload(), pace), f.pack().upload()))
            .unzip();
        Self { curtains, foam, mat: Material::new(include_str!("waterfall.vert"), include_str!("waterfall.frag")) }
    }

    pub fn draw(&self, time: f32, cam_pos: V) {
        let sight = Frustum::current();
        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        self.mat.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.0]);
        if quality::lite() {
            self.mat.bind_texture_slot(c"uNoise", 1, grain());
        }
        let falling = self.curtains.iter().map(|(mesh, pace)| (mesh, [time, *pace, 0.92, 0.0]));
        for (mesh, run) in falling.chain(self.foam.iter().map(|mesh| (mesh, [time, 0.8, 0.9, 1.0]))).filter(|(mesh, _)| sight.sees(mesh, 0.5)) {
            self.mat.set(c"timeFlow", run);
            self.mat.draw_at(mesh, Matrix::identity(), 0);
        }
        unsafe {
            flush();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

/// The way of the western current, as `(x, z)`: round the southern side of the dock, whatever is left of the sluice, and
/// square into the paddles of the wheel.
pub const CURRENT: [(f32, f32); 9] = [(-122.0, 12.2), (-121.95, 13.3), (-120.9, 14.3), (-119.0, 14.2), (-117.1, 13.35), (-115.3, 12.3), (-113.9, 11.0), (-112.7, 9.3), (-111.4, 7.65)];

fn draft_current() -> Triangles {
    let mut m = Triangles::default();
    let y = WHEEL_WATER_LEVEL + 0.035;
    let along = |k: usize, t: f32| {
        // Quadratic bends between the middles of its legs
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        let (a, b, c) = (mid(CURRENT[k - 1], CURRENT[k]), CURRENT[k], mid(CURRENT[k], CURRENT[k + 1]));
        let (p, q) = ((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), (b.0 + (c.0 - b.0) * t, b.1 + (c.1 - b.1) * t));
        (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)
    };
    let points: Vec<(f32, f32)> = (1..CURRENT.len() - 1).flat_map(|k| (0..8).map(move |i| along(k, i as f32 / 8.0))).collect();
    let last = points.len() - 1;
    let rungs: Vec<Rung> = (0..=last)
        .map(|i| {
            let (before, after) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
            let (dx, dz) = (after.0 - before.0, after.1 - before.1);
            let s = i as f32 / last as f32;
            let wide = (0.62 - 0.14 * s) * smooth(-0.10, 0.10, s) * smooth(1.06, 0.84, s) * (1.0 + 0.10 * (s * 17.0).sin()) / dx.hypot(dz);
            // Foam only where it meets the wheel
            Rung { at: V::new(points[i].0, y, points[i].1), side: V::new(-dz * wide, 0.0, dx * wide), normal: V::new(0.0, 1.0, 0.0), v: 0.10 + 0.72 * s + 0.18 * smooth(0.90, 1.0, s) }
        })
        .collect();
    strip(&mut m, &rungs, 0.45);
    m
}

fn draft_fall() -> Triangles {
    let mut m = Triangles::default();
    let (points, out) = brook::fall();
    let last = (points.len() - 1) as f32;
    let on = |k: f32| {
        let i = (k as usize).min(points.len() - 2);
        points[i] + (points[i + 1] - points[i]) * (k - i as f32)
    };
    // It springs out of the ground: its head is round, and has more rungs than the rest.
    let rungs = [0.0, 0.1, 0.3, 0.6, 1.0, 1.5].into_iter().chain((2..points.len()).map(|k| k as f32));
    let rungs: Vec<Rung> = rungs
        .map(|k| {
            let (before, after) = (on((k - 1.0).max(0.0)), on((k + 1.0).min(last)));
            let steep = (before.y - after.y) / (after - before).length();
            // It lands in the pool: only the last bit of it thins out.
            let v = if k < last { 0.93 * k / (last - 1.0) } else { 1.0 };
            let head = (1.0 - (1.0 - (on(k) - points[0]).length() / 0.5).max(0.0).powi(2)).sqrt();
            let wide = head * (0.56 - 0.10 * smooth(0.1, 0.4, v) + 0.14 * smooth(0.5, 1.0, v));
            Rung { at: on(k), side: V::new(out.z, 0.0, -out.x) * wide, normal: (out * steep + V::new(0.0, 1.0 - steep * 0.8, 0.0)).normalize(), v }
        })
        .collect();
    strip(&mut m, &rungs, 0.15);
    m
}

/// A skirt of water all around a spring that stands one metre tall, its foot at the origin. It is drawn from its back to its
/// front, which hides the rest. At the back the pattern has its seam.
fn draft_spring() -> Triangles {
    const AROUND: i32 = 40;
    const DOWN: usize = 12;
    /// So many ribbons side by side go once around it: the water is as fine as theirs.
    const RIBBONS: f32 = 7.0;
    let mut m = Triangles::default();
    let front = CAM_DIR_Z.atan2(CAM_DIR_X);
    let corner = |k: i32, i: usize| {
        let (round, v) = (k as f32 / AROUND as f32, i as f32 / DOWN as f32);
        let (s, c) = (front + round * TAU).sin_cos();
        // It spreads under the planks, falls, and spreads again where it meets the water, here more and there less.
        let uneven = 0.05 * (round * TAU * 3.0 + 0.6).sin() + 0.03 * (round * TAU * 7.0 + 2.1).sin();
        let reach = 0.92 + 0.10 * smooth(0.25, 0.0, v) + 0.34 * v.powi(3) + uneven * v;
        let at = V::new(c * works::SPRING_WIDE[0] * reach, 1.0 - v, s * works::SPRING_WIDE[1] * reach);
        (at, V::new(c, 0.25 + 1.5 * v.powi(4), s).normalize(), [(round + 0.5) * RIBBONS, v])
    };
    let col = Color::new(255, 255, 255, 94);
    for step in (0..AROUND / 2).rev() {
        for k in [step, -step - 1] {
            for i in 0..DOWN {
                let [a, b, d, e] = [(k, i), (k + 1, i), (k, i + 1), (k + 1, i + 1)].map(|(k, i)| corner(k, i));
                for (at, normal, uv) in [a, b, d, b, e, d] {
                    m.lit(at, normal, col, uv);
                }
            }
        }
    }
    m
}

/// Pure-CPU pre-packed water meshes safe to build on a background thread.
pub struct PreloadedWaterFx {
    ribbons: crate::gpu::Packed,
    plunge_foam: crate::gpu::Packed,
    gate_curtain: crate::gpu::Packed,
    current: crate::gpu::Packed,
    fall: crate::gpu::Packed,
    gushes: [crate::gpu::Packed; 5],
    spring: crate::gpu::Packed,
    spring_foam: crate::gpu::Packed,
}

/// Two-step builder for `WaterFx`: Step 0 binds pre-packed VAOs, Step 1 compiles the waterfall shader.
pub struct WaterFxBuilder {
    pre: Option<PreloadedWaterFx>,
    ribbons: Option<Mesh>,
    plunge_foam: Option<Mesh>,
    gate_curtain: Option<Mesh>,
    current: Option<Mesh>,
    fall: Option<Mesh>,
    gushes: Option<[Mesh; 5]>,
    spring: Option<Mesh>,
    spring_foam: Option<Mesh>,
}

impl WaterFxBuilder {
    pub fn new(pre: PreloadedWaterFx) -> Self {
        Self {
            pre: Some(pre),
            ribbons: None,
            plunge_foam: None,
            gate_curtain: None,
            current: None,
            fall: None,
            gushes: None,
            spring: None,
            spring_foam: None,
        }
    }

    pub fn step(mut self) -> Result<WaterFx, Self> {
        if let Some(pre) = self.pre.take() {
            self.ribbons = Some(pre.ribbons.upload());
            self.plunge_foam = Some(pre.plunge_foam.upload());
            self.gate_curtain = Some(pre.gate_curtain.upload());
            self.current = Some(pre.current.upload());
            self.fall = Some(pre.fall.upload());
            self.gushes = Some(pre.gushes.map(crate::gpu::Packed::upload));
            self.spring = Some(pre.spring.upload());
            self.spring_foam = Some(pre.spring_foam.upload());
            crate::gpu::begin();
            return Err(self);
        }
        let mat = Material::new(include_str!("waterfall.vert"), include_str!("waterfall.frag"));
        crate::gpu::begin();
        Ok(WaterFx {
            ribbons: self.ribbons.take().unwrap(),
            plunge_foam: self.plunge_foam.take().unwrap(),
            gate_curtain: self.gate_curtain.take().unwrap(),
            current: self.current.take().unwrap(),
            fall: self.fall.take().unwrap(),
            gushes: self.gushes.take().unwrap(),
            spring: self.spring.take().unwrap(),
            spring_foam: self.spring_foam.take().unwrap(),
            mat,
        })
    }
}

impl WaterFx {
    pub fn preload_cpu() -> PreloadedWaterFx {
        let mut ribbons = Triangles::default();
        let mut plunge_foam = Triangles::default();
        let mut gate_curtain = Triangles::default();

        // 1. North Towering Double Waterfall tumbling from Upper Spring Pool (0, -56, +15.1m) -> Plunge (3, -46, +6.2m)
        let top = V::new(UPPER_POOL_X + 1.9, UPPER_WATER_LEVEL - 0.1, UPPER_POOL_Z + 4.0);
        let bot = V::new(CASCADE_PLUNGE.0, terrain(CASCADE_PLUNGE.0, CASCADE_PLUNGE.1) + 0.1, CASCADE_PLUNGE.1);
        let mut wf_pts = Vec::new();
        for i in 0..=14 {
            let t = i as f32 / 14.0;
            let p = V::new(
                top.x + (bot.x - top.x) * t,
                top.y + (bot.y - top.y) * (t * t * 0.65 + t * 0.35),
                top.z + (bot.z - top.z) * t,
            );
            wf_pts.push((p, 1.35 + 0.45 * t, V::new(0.15, 0.25, 0.95).normalize()));
        }
        ribbon(&mut ribbons, &wf_pts, V::new(1., 0., 0.), 0.2);
        foam_disc(&mut plunge_foam, bot + V::new(0., 0.08, 0.), 2.4, 2.0, 0.3);

        // 2. Shimmering Vertical Water-Curtain Veil filling North Archway Gate (passable ONLY in Water form!)
        let gy = terrain(GATE_POS.0, GATE_POS.1);
        let mut gate_pts = Vec::new();
        for i in 0..=8 {
            let t = i as f32 / 8.0;
            gate_pts.push((V::new(GATE_POS.0, gy + 2.55 - t * 2.55, GATE_POS.1), 1.48, V::new(0., 0., 1.)));
        }
        ribbon(&mut gate_curtain, &gate_pts, V::new(1., 0., 0.), 0.65);

        let gushes = gushes().map(|(at, reach, phase)| {
            let mut foam = Triangles::default();
            foam_disc(&mut foam, at, reach, reach * 0.85, phase);
            foam.pack()
        });
        let mut spring_foam = Triangles::default();
        foam_disc(&mut spring_foam, works::spring_stands() + V::new(0.0, 0.05, 0.0), works::SPRING_WIDE[0] * 1.9, works::SPRING_WIDE[1] * 1.9, 0.75);

        PreloadedWaterFx {
            ribbons: ribbons.pack(),
            plunge_foam: plunge_foam.pack(),
            gate_curtain: gate_curtain.pack(),
            current: draft_current().pack(),
            fall: draft_fall().pack(),
            gushes,
            spring: draft_spring().pack(),
            spring_foam: spring_foam.pack(),
        }
    }

    pub fn begin_build(pre: PreloadedWaterFx) -> WaterFxBuilder {
        WaterFxBuilder::new(pre)
    }

    pub fn new() -> Self {
        let mut builder = Self::begin_build(Self::preload_cpu());
        loop {
            match builder.step() {
                Ok(w) => return w,
                Err(next) => builder = next,
            }
        }
    }

    /// `works`: what Hero has set going, once the models are there that belong to it.
    pub fn draw(&self, hero: &Hero, cam_pos: V, water_flow: f32, works: Option<&Works>) {
        let t = hero.time;
        let flow = water_flow.clamp(0.25, 1.0);
        if works.is_none() {
            let wheel_spin = t * 2.2 * flow;
            draw_west_waterwheel(wheel_spin);
        }

        let still = Matrix::identity();
        // Gate water-curtain softens slightly when Hero is in Water form to visually invite gliding right through!
        let curtain_alpha = if hero.form == super::sim::Form::Water { 0.48 } else { 0.92 };
        // Mesh, how it runs, where it stands
        let mut runs = vec![
            (&self.plunge_foam, [t, 0.55 + 0.45 * flow, flow, 1.0], still),
            (&self.ribbons, [t, 0.55 + 0.45 * flow, flow, 0.0], still),
            (&self.gate_curtain, [t, 0.65, curtain_alpha, 0.0], still),
        ];
        if let Some(works) = works {
            // Foam as strong as `share`; a ribbon that has run as far as `share`.
            let foam = |share: f32, speed: f32| [t, speed, 1.0, 2.0 - share.clamp(0.0, 1.0)];
            let run = |share: f32| [t, 0.55, 0.80, -1.15 * share];
            let (west, north_west) = (works.runs[0], works.runs[1]);
            let strong = [smooth(0.0, 0.3, west), smooth(brook::FALLS, 0.35, north_west), smooth(0.9, 1.0, north_west), works.wheel, smooth(0.0, 0.12, north_west)];
            for (mesh, share) in self.gushes.iter().zip(strong).filter(|(_, share)| *share > 0.0) {
                runs.push((mesh, foam(share, 0.8), still));
            }
            let running = [(&self.current, west), (&self.fall, (north_west / brook::FALLS).min(1.0))];
            runs.extend(running.into_iter().filter(|(_, share)| *share > 0.0).map(|(mesh, share)| (mesh, run(share), still)));
            let tall = works::spring_tall(works.dock);
            if tall > 0.05 {
                let foot = works::spring_stands();
                let stands = unsafe { rl::MatrixMultiply(rl::MatrixScale(1.0, tall, 1.0), rl::MatrixTranslate(foot.x, foot.y, foot.z)) };
                runs.push((&self.spring_foam, foam(smooth(0.05, 0.4, tall), 0.8), still));
                runs.push((&self.spring, [t, 0.60, 0.95 * smooth(0.05, 0.25, tall), SKIRT], stands));
            }
        }
        let sight = Frustum::current();
        // The spring is drawn elsewhere than its mesh lies: ask for the foam around its foot.
        runs.retain(|&(mesh, ..)| sight.sees(if std::ptr::eq(mesh, &self.spring) { &self.spring_foam } else { mesh }, 2.4));
        if runs.is_empty() {
            return;
        }
        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
        }
        self.mat.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.]);
        if quality::lite() {
            self.mat.bind_texture_slot(c"uNoise", 1, grain());
        }
        for (mesh, run, at) in runs {
            self.mat.set(c"timeFlow", run);
            self.mat.draw_at(mesh, at, 0);
        }
        unsafe {
            flush();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

/// Where water presses out: middle, reach and phase of the foam.
fn gushes() -> [(V, f32, f32); 5] {
    let ws = world_spec();
    let on_ground = |x: f32, z: f32| V::new(x, terrain(x, z) + 0.07, z);
    let (fall, bowl) = (brook::fall().0, brook::ends());
    let over = V::new(0.0, 0.02, 0.0);
    [
        (V::new(ws.west_sluice_pos.0, WHEEL_WATER_LEVEL + 0.05, ws.west_sluice_pos.1 + 0.9), 1.5, 0.2),
        (fall[fall.len() - 1] + over, 0.72, 0.6),
        (on_ground(bowl.0, bowl.1), 0.75, 0.9),
        (V::new(WHEEL_PLUNGE.0, WHEEL_WATER_LEVEL + 0.05, WHEEL_PLUNGE.1), 1.7, 0.4),
        (fall[4] + over, 0.52, 0.35),
    ]
}

fn draw_west_waterwheel(spin: f32) {
    let center = V::new(WHEEL_PLUNGE.0, terrain(WHEEL_PLUNGE.0, WHEEL_PLUNGE.1) + 1.25, WHEEL_PLUNGE.1);
    let axle = V::new(0., 0., 1.);
    let dir_a = V::new(1., 0., 0.);
    let r_outer = 1.35;
    let r_inner = 0.95;
    let half_w = 0.55;
    let wood = rgb(0x7c5a3d);
    let clay_rim = rgb(0xa37c5b);

    let quad = |a: V, b: V, c: V, d: V, col: Color| unsafe {
        rl::DrawTriangle3D(a, b, c, col);
        rl::DrawTriangle3D(a, c, d, col);
    };

    let segs = 12;
    for side in [-half_w, half_w] {
        let off = axle * side;
        for i in 0..segs {
            let a0 = spin + i as f32 * TAU / segs as f32;
            let a1 = spin + (i + 1) as f32 * TAU / segs as f32;
            let d0 = dir_a * a0.cos() + V::new(0., a0.sin(), 0.);
            let d1 = dir_a * a1.cos() + V::new(0., a1.sin(), 0.);
            quad(center + off + d0 * r_inner, center + off + d0 * r_outer, center + off + d1 * r_outer, center + off + d1 * r_inner, tint(clay_rim, 0.84 + 0.16 * a0.sin()));
        }
    }
    for i in 0..8 {
        let a = spin + i as f32 * TAU / 8.;
        let radial = dir_a * a.cos() + V::new(0., a.sin(), 0.);
        quad(
            center - axle * half_w + radial * (r_inner * 0.72),
            center - axle * half_w + radial * (r_outer * 1.12),
            center + axle * half_w + radial * (r_outer * 1.12),
            center + axle * half_w + radial * (r_inner * 0.72),
            wood,
        );
    }
}
