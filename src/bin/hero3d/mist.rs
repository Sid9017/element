//! What fills the mountain where the opening cuts it off.
//!
//! On the far side of the east mountain everything that rises before Hero's lane is left out (`veil.glsl`). Many
//! lines of sight then run into the hollow mountain and end nowhere. This module follows a lattice of them, finds
//! the lost ones, and lays a sheet of mist before those. It thins out over the ground beside.
//!
//! The sheet has two layers, together as thick as one: Hero comes between them, and with him the thinned slopes that stand
//! before him (`draw_veil`). Without the upper layer their rims would lie on the mist like torn paper.
use super::{
    gouache::Veil,
    gpu::{flush, view_projection},
    jobs::Helper,
    scene::{rough_terrain, smooth},
    sim::Hero,
    view::View,
    world_spec::{CAMERA_SIDE, SIGHT_RISE},
};
use raylib_sys::{self as rl, Vector3 as V};
use std::sync::{mpsc::Receiver, OnceLock};

/// The lattice lies on the level of Hero's lane. So far apart are its columns, which run towards the camera, and its
/// rows, in a picture of the usual size.
const COLUMN: f32 = 0.8;
const ROW: f32 = 0.45;
/// How many columns lie on either side of the middle of the picture, and how many rows behind it.
const WIDE: usize = 10;
const COLUMNS: usize = 2 * WIDE + 1;
const BEHIND: usize = 20;
const ROWS: usize = 40;
/// The ground under a column is measured in such steps, so many of them, and so many of these behind the middle.
const STEP: f32 = 0.4;
const STEPS: usize = 58;
const STEPS_BEHIND: usize = 27;
/// The mist hangs so far above the ground: among the tips of the grass.
const OVER: f32 = 0.45;
/// Over so many metres it thins out.
const FADE: f32 = 1.8;
/// So much higher than the lane the ground has to be for a line of sight to end inside it. The opening leaves all that is
/// lower where it is (`Cut::shelf`), and there it would be seen.
const INSIDE: f32 = 0.25;
/// Hero's size for the mist before him, see `actor.vert`: how far he reaches to either side, and how tall he is.
const GIRTH: f32 = 0.45;
const TALL: f32 = 0.82;
/// How much of the mist belongs to the upper layer at most, and from how many metres beside Hero on. Within the first
/// distance there is none of it: he stands before the mist.
const UPPER: f32 = 0.75;
const BESIDE_HERO: (f32, f32) = (1.3, 2.3);

/// The cut through the mountain at Hero's place, and the camera that looks at it.
struct Cut {
    hero: V,
    ground: f32,
    /// From Hero to the camera, and how far that is.
    sight: V,
    distance: f32,
    /// The place of the camera: to the right, towards itself, and up.
    eye: (f32, f32, f32),
}

/// All lines of sight above one line on the ground.
struct Column {
    /// Where it runs: `u = side + lean * v`.
    side: f32,
    lean: f32,
    /// The ground under it, from far to near: how far towards the camera, how high, and where the line of sight
    /// through this spot meets the level of the lane.
    ground: [(f32, f32, f32); STEPS],
}

/// Where a line of sight ends: whether it is lost, `0..1`, and how far towards the camera it meets the ground.
#[derive(Clone, Copy, Default)]
struct End {
    lost: f32,
    ground: Option<f32>,
}

/// Where the mist lies, how bright and how thick it is there, both `0..1`, and how far it comes before everything
/// else in the picture: 1 where only the hollow mountain and splinters of its slopes can lie behind it.
#[derive(Clone, Copy, Debug, Default)]
struct Puff {
    at: [f32; 3],
    light: f32,
    thick: f32,
    first: f32,
}

/// The place `u` to the right in the picture and `v` towards the camera, and back.
fn place(u: f32, v: f32) -> (f32, f32) {
    let (x, z) = CAMERA_SIDE;
    (u * z + v * x, v * z - u * x)
}

fn place_in_picture(x: f32, z: f32) -> (f32, f32) {
    let (sx, sz) = CAMERA_SIDE;
    (x * sz - z * sx, x * sx + z * sz)
}

impl Column {
    fn u(&self, v: f32) -> f32 {
        self.side + self.lean * v
    }

    /// Is the line of sight that meets the level of the lane at `level` well inside the rock there? One that skims over
    /// the edge of a terrace is not: it looks past it, and a puff would flicker up there while the camera moves.
    fn inside(&self, cut: &Cut, level: f32) -> bool {
        let step = self.ground[1].0 - self.ground[0].0;
        let k = (((level - self.ground[0].0) / step).max(0.0) as usize).min(STEPS - 2);
        let (far, near) = (self.ground[k], self.ground[k + 1]);
        far.1 + (near.1 - far.1) * (level - far.0) / step > cut.ground + INSIDE
    }

    /// Where this line of sight ends on the ground between the steps `k - 1` and `k`, which rises to meet it there.
    fn meets(&self, cut: &Cut, k: usize, level: f32) -> Option<End> {
        let (far, near) = (self.ground[k - 1], self.ground[k]);
        let f = (level - far.2) / (near.2 - far.2);
        let (v, y) = (far.0 + (near.0 - far.0) * f, far.1 + (near.1 - far.1) * f);
        if cut.takes(place(self.u(v), v), y) {
            return None;
        }
        let lost = if self.inside(cut, level) { smooth(1.5, 4.0, cut.ground - y) } else { 0.0 };
        Some(End { lost, ground: Some(v) })
    }

    /// Follows lines of sight away from the camera. They pass through whatever is left out, and through slopes that
    /// turn their back to the camera. One that is inside the rock when it comes down to the lane is lost, unless it
    /// still meets a lane a little lower. Any other looks past the lane into the valley.
    fn ends<const N: usize>(&self, cut: &Cut, first: f32, step: f32) -> [End; N] {
        let level = |j: usize| first + j as f32 * step;
        let mut ends = [None; N];
        for k in (1..STEPS).rev() {
            let (far, near) = (self.ground[k - 1].2, self.ground[k].2);
            if far >= near {
                continue;
            }
            let row = |level: f32| (((level - first) / step).ceil().max(0.0) as usize).min(N);
            for j in row(far)..row(near) {
                ends[j] = ends[j].or_else(|| self.meets(cut, k, level(j)));
            }
        }
        std::array::from_fn(|j| ends[j].unwrap_or_else(|| End { lost: self.inside(cut, level(j)) as u8 as f32, ground: None }))
    }
}

impl Cut {
    fn new(hero: V, ground: f32, camera: V) -> Self {
        let (u, v) = place_in_picture(camera.x, camera.z);
        let sight = camera - hero;
        Self { hero, ground, sight: sight.normalize(), distance: sight.length(), eye: (u, v, camera.y) }
    }

    /// How high above the lane the ground may rise here before the opening takes it away: `shelf` of `veil.glsl`.
    fn shelf(&self, (x, z): (f32, f32)) -> f32 {
        0.45 + 0.30 * (x - self.hero.x).hypot(z - self.hero.z)
    }

    /// Does the opening take the ground away here? `mass`, `front` and `wide` of `veil.glsl`.
    fn takes(&self, at: (f32, f32), y: f32) -> bool {
        let off = V::new(at.0, y, at.1) - self.hero;
        let nearer = off.dot(self.sight);
        if nearer < 2.0 || y < self.ground + self.shelf(at) {
            return false;
        }
        let scale = self.distance / (self.distance - nearer).max(1.0);
        let right = off.x * CAMERA_SIDE.1 - off.z * CAMERA_SIDE.0;
        let up = (off.y - self.sight.y * nearer) / (1.0 - self.sight.y * self.sight.y).sqrt();
        (right * scale / 18.0).hypot((up * scale - 1.0) / 11.5) < 0.775
    }

    /// The column that passes `u` to the right at `middle`, and through the camera.
    fn column(&self, u: f32, middle: f32, step: f32) -> Column {
        let (eye_u, eye_v, eye_y) = self.eye;
        let lean = (eye_u - u) / (eye_v - middle);
        let mut column = Column { side: u - lean * middle, lean, ground: [(0.0, 0.0, 0.0); STEPS] };
        let first = (middle / step).round() - STEPS_BEHIND as f32;
        for k in 0..STEPS {
            let v = (first + k as f32) * step;
            let (x, z) = place(column.u(v), v);
            let y = rough_terrain(x, z);
            column.ground[k] = (v, y, eye_v - (eye_v - v) * (eye_y - self.ground) / (eye_y - y).max(0.5));
        }
        column
    }

    /// Where the lattice around `middle` begins, and how far apart its columns and its rows are.
    fn lattice(middle: (f32, f32), size: f32) -> ((f32, f32), f32, f32) {
        let (u, v) = place_in_picture(middle.0, middle.1);
        let (wide, row) = (COLUMN * size, ROW * size);
        ((((u / wide).round() - WIDE as f32) * wide, ((v / row).round() - BEHIND as f32) * row), wide, row)
    }

    /// How thick the mist is that comes before Hero in the picture, whose feet are `rise` above the lane: left and
    /// right of his feet, then left and right of the top of his head.
    fn before_hero(&self, mist: &[[Puff; ROWS]], middle: (f32, f32), size: f32, rise: f32) -> [f32; 4] {
        let (corner, wide, row) = Self::lattice(middle, size);
        let (u, v) = place_in_picture(self.hero.x, self.hero.z);
        [(-GIRTH, 0.0), (GIRTH, 0.0), (-GIRTH, TALL), (GIRTH, TALL)].map(|(beside, up)| {
            // The higher up, the farther behind him the line of sight comes down to the lane.
            let a = ((u + beside - corner.0) / wide).clamp(0.0, COLUMNS as f32 - 1.001);
            let b = ((v - (rise + up) / SIGHT_RISE - corner.1) / row).clamp(0.0, ROWS as f32 - 1.001);
            let (i, j, a, b) = (a as usize, b as usize, a.fract(), b.fract());
            let along = |j: usize| mist[i][j].thick * (1.0 - a) + mist[i + 1][j].thick * a;
            along(j) * (1.0 - b) + along(j + 1) * b
        })
    }

    /// The mist around `middle`. The lattice keeps its place while the camera moves.
    fn mist(&self, middle: (f32, f32), size: f32, time: f32) -> Vec<[Puff; ROWS]> {
        let v = place_in_picture(middle.0, middle.1).1;
        let (corner, wide, row) = Self::lattice(middle, size);
        let columns: [Column; COLUMNS] = std::array::from_fn(|i| self.column(corner.0 + i as f32 * wide, v, STEP * size));
        let level = |j: usize| corner.1 + j as f32 * row;
        let mut lost = [[0.0_f32; ROWS]; COLUMNS];
        let mut land = [[None; ROWS]; COLUMNS];
        for (i, column) in columns.iter().enumerate() {
            let ends: [End; ROWS] = column.ends(self, corner.1, row);
            let lost = &mut lost[i];
            for j in 0..ROWS {
                lost[j] = lost[j].max(ends[j].lost);
                land[i][j] = ends[j].ground.filter(|_| ends[j].lost < 0.5);
                if j == 0 || (ends[j].lost - ends[j - 1].lost).abs() < 0.5 {
                    continue;
                }
                // Where exactly between these two does the ground end?
                let between: [End; 7] = column.ends(self, level(j - 1) + row / 8.0, row / 8.0);
                let far = between.iter().take_while(|end| (end.lost - ends[j - 1].lost).abs() < 0.5).count() as f32;
                if ends[j].lost > ends[j - 1].lost {
                    lost[j - 1] = lost[j - 1].max(ends[j].lost - row * far / 8.0 / FADE);
                } else {
                    lost[j] = lost[j].max(ends[j - 1].lost - row * (7.0 - far) / 8.0 / FADE);
                }
            }
            for j in 1..ROWS {
                lost[j] = lost[j].max(lost[j - 1] - row / FADE);
            }
            for j in (1..ROWS).rev() {
                lost[j - 1] = lost[j - 1].max(lost[j] - row / FADE);
            }
        }
        let thick: [[f32; ROWS]; COLUMNS] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let beside = |step: usize| lost[i.saturating_sub(step)][j].max(lost[(i + step).min(COLUMNS - 1)][j]) - (step as f32 * wide - 0.5) / FADE;
                lost[i][j].max(beside(1)).max(beside(2))
            })
        });
        let (_, eye_v, eye_y) = self.eye;
        let falls = |j: usize| (eye_y - self.ground) / (eye_v - level(j));
        let hero = place_in_picture(self.hero.x, self.hero.z);
        // Around Hero it comes down to the ground, or it would hide the lane under him.
        let clear = |i: usize, j: usize| smooth(0.5, 1.6, (corner.0 + i as f32 * wide - hero.0).hypot(level(j) - hero.1 + 0.5));
        // How far towards the camera the mist hangs: over the cut, to cover what is left below it. Before that it comes
        // down among the grass.
        let depth: [[f32; ROWS]; COLUMNS] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let (column, level) = (&columns[i], level(j));
                let cut = || (0..3).fold(level, |v, _| level + (self.shelf(place(column.u(v), v)) + 0.2) / falls(j));
                let Some(land) = land[i][j] else { return cut() };
                let clear = clear(i, j);
                let grass = land + OVER * clear / falls(j);
                let climb = clear * smooth(0.25, 0.95, thick[i][j]);
                if climb > 0.0 { grass + (cut() - grass).max(0.0) * climb } else { grass }
            })
        });
        let puff = |i: usize, j: usize| {
            // Where the picture leaps from a near slope to what lies behind it, the mist hangs before both.
            let (own, leap) = (depth[i][j], if land[i][j].is_some() { 1.0 } else { 0.0 });
            let around = depth[i.saturating_sub(1)..=(i + 1).min(COLUMNS - 1)].iter().flat_map(|rows| &rows[j.saturating_sub(1)..=(j + 1).min(ROWS - 1)]);
            let v = around.fold(own, |v, &near| if near > own + leap { v.max(near) } else { v });
            let (x, z) = place(columns[i].u(v), v);
            let at = [x, eye_y - (eye_v - v) * falls(j), z];
            if thick[i][j] <= 0.0 {
                return Puff { at, light: 0.5, ..Default::default() };
            }
            let (x, z) = place(corner.0 + i as f32 * wide, level(j));
            let banks = (x * 0.62 + time * 0.21).sin() + (z * 0.83 - x * 0.35 - time * 0.17).sin();
            let curls = (x * 1.9 - z * 1.2 + time * 0.33).sin() * (z * 1.7 + x * 0.9 - time * 0.26).sin();
            let first = clear(i, j) * if land[i][j].is_none() { 1.0 } else { smooth(0.5, 0.95, thick[i][j]) };
            Puff { at, light: smooth(-1.7, 1.7, banks + 0.8 * curls), thick: smooth(0.0, 1.0, thick[i][j]), first }
        };
        (0..COLUMNS).map(|i| std::array::from_fn(|j| puff(i, j))).collect()
    }
}

/// The mist of one picture, and how thick it is before Hero. It takes a while to work out, so that is begun before the
/// picture, on another core.
pub struct Mist(Option<Receiver<(Vec<[Puff; ROWS]>, [f32; 4])>>);

pub fn gather(hero: &Hero, view: &View, camera: V, aspect: f32, veil: Veil) -> Mist {
    static HELPER: OnceLock<Helper> = OnceLock::new();
    Mist((veil.wide > 0.0).then(|| {
        let cut = Cut::new(V::new(hero.x, veil.ground + 0.36, hero.z), veil.ground, camera);
        let half = view.height * 0.5 * aspect.max(1.0) + 2.0 * COLUMN;
        let (middle, size, time) = (view.middle_at(veil.ground), (half / (WIDE as f32 * COLUMN)).max(1.0), hero.time);
        let rise = hero.floor() + hero.height - veil.ground;
        HELPER.get_or_init(Helper::new).ask(move || {
            let mist = cut.mist(middle, size, time);
            let before = cut.before_hero(&mist, middle, size, rise);
            (mist, before)
        })
    }))
}

/// A corner of the sheet: its place in the picture, its colour, how thick the lower layer is there and how thick the upper.
type Corner = ([f32; 3], [u8; 3], [u8; 2]);

/// The mist as it lies in the picture.
pub struct Sheet {
    corners: Vec<[Corner; ROWS]>,
    /// How thick it is before Hero (`Cut::before_hero`).
    pub before: [f32; 4],
}

/// How thick the lower and the upper layer are where the mist is `thick` and the upper one has this `share` of it. What lies
/// under both is as misty as under one that is `thick`.
fn layers(thick: f32, share: f32) -> [f32; 2] {
    let clear = 1.0 - thick;
    [1.0 - clear.powf(1.0 - share), 1.0 - clear.powf(share)]
}

impl Sheet {
    /// `upper` is whether anything comes between the two layers besides Hero. If not, all of the mist lies under him.
    pub fn new(mist: Mist, veil: Veil, hero: &Hero, view: &View, aspect: f32, upper: bool) -> Self {
        let Some(mist) = mist.0 else { return Self { corners: Vec::new(), before: [0.0; 4] } };
        let (mist, before) = mist.recv().expect("the mist has gathered");
        // It gathers while the slope before it dissolves.
        let open = smooth(0.05, 0.9, veil.wide);
        // From the world into the picture, where the sheet may come before everything else without changing its shape.
        let m = view_projection();
        let project = |[x, y, z]: [f32; 3]| {
            let w = m.m3 * x + m.m7 * y + m.m11 * z + m.m15;
            [(m.m0 * x + m.m4 * y + m.m8 * z + m.m12) / w, (m.m1 * x + m.m5 * y + m.m9 * z + m.m13) / w, (m.m2 * x + m.m6 * y + m.m10 * z + m.m14) / w]
        };
        let [hero_x, hero_y, _] = project([hero.x, hero.floor() + hero.height + TALL * 0.5, hero.z]);
        let corner = |p: &Puff| {
            let [x, y, depth] = project(p.at);
            let [r, g, b] = [(200., 247.), (216., 245.), (217., 235.)].map(|(dim, bright)| (dim + (bright - dim) * p.light) as u8);
            let from_hero = ((x - hero_x) * aspect).hypot(y - hero_y) * view.height * 0.5;
            let share = if upper { UPPER * p.first * smooth(BESIDE_HERO.0, BESIDE_HERO.1, from_hero) } else { 0.0 };
            ([x, y, depth - (0.98 + depth) * p.first], [r, g, b], layers(p.thick * open, share).map(|thick| (thick * 255.0).round() as u8))
        };
        Self { corners: mist.iter().map(|column| column.each_ref().map(corner)).collect(), before: before.map(|thick| thick * open) }
    }

    /// Draws one of the layers: the lower one (0) before Hero is drawn, so that he stands before the mist, the upper one (1)
    /// when the slopes before him are done.
    pub fn draw(&self, layer: usize) {
        if self.corners.is_empty() {
            return;
        }
        unsafe {
            flush();
            // As for the veil: the picture's alpha keeps the share of the scene still seen through it.
            let (over, under, add) = (rl::RL_SRC_ALPHA as i32, rl::RL_ONE_MINUS_SRC_ALPHA as i32, rl::RL_FUNC_ADD as i32);
            rl::rlSetBlendFactorsSeparate(over, under, rl::RL_ZERO as i32, under, add, add);
            rl::BeginBlendMode(rl::BlendMode::BLEND_CUSTOM_SEPARATE as i32);
            rl::rlDisableDepthMask();
            rl::rlDisableBackfaceCulling();
            if layer == 1 {
                // The depth in the picture is that of the slopes by now, however thin they are.
                rl::rlDisableDepthTest();
            }
            let camera = (rl::rlGetMatrixModelview(), rl::rlGetMatrixProjection());
            rl::rlSetMatrixModelview(rl::Matrix::identity());
            rl::rlSetMatrixProjection(rl::Matrix::identity());
            rl::rlBegin(rl::RL_QUADS as i32);
            for i in 1..COLUMNS {
                for j in 1..ROWS {
                    let quad = [(i - 1, j - 1), (i - 1, j), (i, j), (i, j - 1)].map(|(i, j)| self.corners[i][j]);
                    if quad.iter().all(|(_, _, thick)| thick[layer] == 0) {
                        continue;
                    }
                    for ([x, y, z], [r, g, b], thick) in quad {
                        rl::rlColor4ub(r, g, b, thick[layer]);
                        rl::rlVertex3f(x, y, z);
                    }
                }
            }
            rl::rlEnd();
            flush();
            rl::rlSetMatrixModelview(camera.0);
            rl::rlSetMatrixProjection(camera.1);
            rl::rlEnableDepthTest();
            rl::rlEnableBackfaceCulling();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gouache::terrain_occludes_hero, scene::terrain, world_spec::world_spec};

    /// Follows a line of sight by hand's breadths. Does it end in the hollow mountain?
    fn lost(cut: &Cut, u: f32, middle: f32, level: f32) -> bool {
        let (eye_u, eye_v, eye_y) = cut.eye;
        let look = |v: f32| {
            let at = place(u + (eye_u - u) * (v - middle) / (eye_v - middle), v);
            (at, eye_y - (eye_v - v) * (eye_y - cut.ground) / (eye_v - level), rough_terrain(at.0, at.1))
        };
        let inside = look(level).2 > cut.ground + INSIDE;
        let (_, y, ground) = look(middle + 11.0);
        let mut above = y > ground;
        for k in 1..220 {
            let (at, y, ground) = look(middle + 11.0 - k as f32 * 0.1);
            if above && y <= ground && !cut.takes(at, ground) {
                return inside && ground < cut.ground - 4.0;
            }
            above = y > ground;
        }
        inside
    }

    /// Hero at a spot of the lanes behind the mountain, with the camera and the opening come to rest.
    fn cut_at(x: f32, z: f32) -> Option<Cut> {
        let (ground, mut veil) = (terrain(x, z), Veil::default());
        let (hero, view) = (V::new(x, ground + 0.36, z), View::of([x, ground + 0.7, z], 0.12, 1.6));
        let hidden = terrain_occludes_hero(hero, view.usual_place()) as u8 as f32;
        veil.follow(view.veil(Veil { strength: hidden, land: hidden, wide: hidden, ground, back: 0.0 }, veil), 1.0);
        (veil.wide > 0.0).then(|| Cut::new(hero, ground, view.camera(veil.back).position))
    }

    #[test]
    fn two_layers_of_mist_are_as_thick_as_one() {
        for (thick, share) in (0..=20).flat_map(|t| (0..=3).map(move |s| (t as f32 / 20.0, s as f32 * 0.25))) {
            let [lower, upper] = layers(thick, share);
            assert!(((1.0 - lower) * (1.0 - upper) - (1.0 - thick)).abs() < 1e-5, "{thick} at {share}: {lower}, {upper}");
            assert!(share > 0.0 || upper == 0.0, "a layer over Hero: {upper}");
        }
    }

    #[test]
    fn mist_hides_the_hollow_mountain_and_leaves_the_lanes_clear() {
        let (mut spots, mut waded, mut hollow, mut open) = (0, 0, (0, Vec::new()), (0, Vec::new()));
        for t in world_spec().trails.iter().filter(|t| t.walkable && t.mountain_layer > 0) {
            let n = (t.length_2d() / 5.0).ceil() as usize;
            for f in (0..n).map(|k| k as f32 / n as f32) {
                let (x, z) = (t.ax + (t.bx - t.ax) * f, t.az + (t.bz - t.az) * f);
                let Some(cut) = cut_at(x, z) else { continue };
                let (u, v) = place_in_picture(x, z);
                let corner = (((u / COLUMN).round() - WIDE as f32) * COLUMN, ((v / ROW).round() - BEHIND as f32) * ROW);
                let mist = cut.mist((x, z), 1.0, 3.0);
                let thick = |u: f32, v: f32| {
                    let (a, b) = ((u - corner.0) / COLUMN, (v - corner.1) / ROW);
                    let (i, j, a, b) = (a as usize, b as usize, a.fract(), b.fract());
                    let row = |j: usize| mist[i][j].thick * (1.0 - a) + mist[i + 1][j].thick * a;
                    row(j) * (1.0 - b) + row(j + 1) * b
                };
                spots += 1;
                waded += (thick(u, v) > 0.5) as usize;
                for (a, b) in (-9..=9).flat_map(|a| (-10..=10).map(move |b| (a as f32 * 0.61, b as f32 * 0.63))) {
                    let is_lost = |a: f32, b: f32| lost(&cut, u + a, v, v + b);
                    let seen = thick(u + a, v + b);
                    if is_lost(a, b) {
                        hollow.0 += 1;
                        if seen < 0.9 {
                            hollow.1.push((x, z, a, b, seen));
                        }
                    } else if seen > 0.1 && b.abs() < 4.0 {
                        let near = (0..12).map(|k| k as f32 * 0.5236).flat_map(|w| [0.7, 1.4, 2.1, 2.8].map(|r| (a + r * w.cos(), b + r * w.sin())));
                        open.0 += 1;
                        if !near.into_iter().any(|(a, b)| is_lost(a, b)) {
                            open.1.push((x, z, a, b, seen));
                        }
                    }
                }
            }
        }
        println!("MIST {spots} spots, {waded} waded; {} lost, {} of them seen {:.1?}", hollow.0, hollow.1.len(), &hollow.1[..hollow.1.len().min(12)]);
        println!("MIST {} thin, {} of them for nothing {:.1?}", open.0, open.1.len(), &open.1[..open.1.len().min(12)]);
        assert!(spots > 40, "Along the far side the mountain has to be cut open: {spots}");
        assert!(waded * 20 < spots, "In the middle of the lane Hero stands in the mist {waded} times out of {spots}");
        assert!(hollow.1.len() * 100 < hollow.0, "{} of {} lost lines of sight show the hollow mountain", hollow.1.len(), hollow.0);
        assert!(open.1.len() * 50 < open.0, "{} of {} spots lie in the mist far from any lost line of sight", open.1.len(), open.0);
    }

    #[test]
    fn the_cut_is_the_one_the_shaders_make() {
        let (veil, lite) = (include_str!("veil.glsl"), include_str!("lite_frag.glsl"));
        for part in ["ground + 0.15 + 0.30 * away", "(shelf, shelf + 0.6, foot)", "(heroDist - 3.0, heroDist - 1.0, along)", "vec2(dx / 18.0, (dy - 1.0) / 11.5)"] {
            assert!(veil.contains(part), "`Cut::takes` no longer goes with `veil.glsl`: {part}");
        }
        assert!(lite.contains("vec2(q.x / 18.0, (q.y - 1.0) / 11.5)"));
    }

    /// What went under in the mist must not cut into Hero's outline, so his shader has to know how thick it is there.
    #[test]
    fn hero_knows_how_thick_the_mist_before_him_is() {
        let ws = world_spec();
        let (mut thick_spots, mut clear_spots) = (0, 0);
        let mut leap_spot: Option<(f32, f32)> = None;
        for t in ws.trails.iter().filter(|t| t.walkable && t.mountain_layer > 0 && t.length_2d() > 4.0) {
            // From the middle of the lane towards the camera, up to the wall of air
            for k in 0..12 {
                let near = k as f32 * 0.4;
                let (x, z) = ((t.ax + t.bx) * 0.5 + CAMERA_SIDE.0 * near, (t.az + t.bz) * 0.5 + CAMERA_SIDE.1 * near);
                if ws.playable_corridor_clearance(x, z, 0) > -0.04 {
                    break;
                }
                let Some(cut) = cut_at(x, z) else { continue };
                if leap_spot.is_none() {
                    leap_spot = Some((x, z));
                }
                let mist = cut.mist((x, z), 1.0, 3.0);
                let corners = cut.before_hero(&mist, (x, z), 1.0, 0.0);
                thick_spots += (corners[0] > 0.5) as usize;
                clear_spots += (corners[0] < 0.1) as usize;
                // Between the four corners the shader goes straight; the mist itself hardly does anything else.
                let ((left, far), wide, row) = Cut::lattice((x, z), 1.0);
                let (u, v) = place_in_picture(x, z);
                for (a, b) in (0..=4).flat_map(|a| (0..=4).map(move |b| (a as f32 * 0.25, b as f32 * 0.25))) {
                    let (i, j) = ((u + (2.0 * a - 1.0) * GIRTH - left) / wide, (v - b * TALL / SIGHT_RISE - far) / row);
                    let own = mist[i.round() as usize][j.round() as usize].thick;
                    let told = (corners[0] * (1.0 - a) + corners[1] * a) * (1.0 - b) + (corners[2] * (1.0 - a) + corners[3] * a) * b;
                    // The nearest knot of the lattice lies up to half a column away.
                    assert!((own - told).abs() < 0.5, "At {x:.1},{z:.1} the mist is {own:.2} thick, and Hero is told {told:.2}");
                }
            }
        }
        assert!(thick_spots > 40 && clear_spots > 40, "{thick_spots} spots in the mist, {clear_spots} clear of it");
        // A leap carries him up before mist that hangs farther behind.
        let (x, z) = leap_spot.expect("The slope hides Hero on the mountain");
        let (cut, middle) = (cut_at(x, z).expect("The slope hides Hero here"), (x, z));
        let mist = cut.mist(middle, 1.0, 3.0);
        let (walks, leaps) = (cut.before_hero(&mist, middle, 1.0, 0.0), cut.before_hero(&mist, middle, 1.0, TALL));
        assert_eq!(walks[2..], leaps[..2], "Where his head was, his feet are now");
    }

    #[test]
    fn hero_is_measured_the_same_way_in_his_shader() {
        let shader = include_str!("actor.vert");
        for part in [
            format!("/ {:.2} + 0.5", 2.0 * GIRTH),
            format!("(away.y - {SIGHT_RISE} * dot(away.xz, vec2({:.3}, {:.3}))) / {TALL}", CAMERA_SIDE.0, CAMERA_SIDE.1),
            format!("dot(away.xz, vec2({:.3}, -{:.3}))", CAMERA_SIDE.1, CAMERA_SIDE.0),
        ] {
            assert!(shader.contains(&part), "`Cut::before_hero` no longer goes with `actor.vert`: {part}");
        }
    }

    #[test]
    fn the_mist_stays_where_it_is_while_the_camera_moves() {
        let cut = cut_at(144.1, -49.8).expect("The slope hides Hero here");
        let step = place(COLUMN, 0.0);
        let (one, two) = (cut.mist((144.1, -49.8), 1.0, 3.0), cut.mist((144.1 + step.0, -49.8 + step.1), 1.0, 3.0));
        assert!(one[8].iter().any(|p| p.thick > 0.9) && one[8].iter().any(|p| p.thick < 0.1));
        for (a, b) in one[8].iter().zip(&two[7]) {
            assert!((0..3).all(|k| (a.at[k] - b.at[k]).abs() < 1e-3), "{:?} {:?}", a.at, b.at);
            assert!((a.thick - b.thick).abs() < 1e-3 && (a.light - b.light).abs() < 1e-3);
        }
    }
}
