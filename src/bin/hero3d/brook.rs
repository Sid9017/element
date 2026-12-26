//! What Hero lets loose at the north-western sluice (#51): water springs out between its posts, falls over the ledge and runs
//! along the trodden lane to the foot of the dry stone bowl, which then fills from below.
//!
//! `works` knows how far the water has come. Brook and bowl are painted like the creeks: `Garden::draw` hands their meshes
//! the same material. The fall belongs to `water_fx`.
use super::{
    garden::drawn_ground,
    gpu::{Frustum, Mesh, Triangles},
    pose::Frame,
    scene::smooth,
    works::{self, Works, BASIN_DEPTH},
    world_spec::world_spec,
};
use raylib_sys::{self as rl, Color, Matrix, Vector3 as V};
use std::{f32::consts::TAU, sync::OnceLock};

/// The way it takes from the foot of the ledge, as `(x, z)`.
const WAY: [(f32, f32); 9] = [
    (-117.38, -207.86),
    (-116.8, -207.2),
    (-115.0, -207.0),
    (-113.1, -206.5),
    (-112.0, -204.6),
    (-112.1, -202.2),
    (-111.7, -200.3),
    (-112.4, -198.5),
    (-113.15, -197.45),
];
/// The share of its time that the water takes to fall from the ledge.
pub const FALLS: f32 = 0.22;
/// Metres between two points of its course.
const STEP: f32 = 0.25;
/// Half its width, and how high its surface stands over the ground.
const HALF_WIDE: f32 = 0.31;
const DEEP: f32 = 0.045;
/// Steps of its course in one piece: while it runs, one piece after the other shows.
const PIECE: usize = 3;
/// Radius of the water in the bowl; the stone hides its rim.
const BOWL: f32 = 1.31;

/// Points of its course, `STEP` apart.
fn course() -> &'static [(f32, f32)] {
    static COURSE: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    COURSE.get_or_init(|| {
        let at = |k: isize| WAY[k.clamp(0, WAY.len() as isize - 1) as usize];
        let bend = |k: isize, t: f32| {
            let ends = [at(k - 1), at(k), at(k + 1), at(k + 2)];
            let one = |[a, b, c, d]: [f32; 4]| b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
            (one(ends.map(|p| p.0)), one(ends.map(|p| p.1)))
        };
        let mut points = vec![WAY[0]];
        for k in 0..WAY.len() as isize - 1 {
            for i in 1..=40 {
                let (p, last) = (bend(k, i as f32 / 40.0), points[points.len() - 1]);
                if (p.0 - last.0).hypot(p.1 - last.1) >= STEP {
                    points.push(p);
                }
            }
        }
        points
    })
}

/// Whether it runs over the ground there, or the sluice stands there: no grass grows in its bed and before the stones.
pub fn wets(x: f32, z: f32) -> bool {
    if !(x > -121.0 && x < -110.5 && z > -212.5 && z < -196.5) {
        return false;
    }
    static FALL: OnceLock<Vec<V>> = OnceLock::new();
    let near = |px: f32, pz: f32, r: f32| (px - x).hypot(pz - z) < r;
    let (gate, turn, size) = works::sluice_stands(1);
    let gate = Frame::upright(gate, turn);
    let stones = [-1.6, -0.8, 0.0, 0.8].map(|u| gate.point([u * size, 0.0, 0.45]));
    course().iter().any(|&(px, pz)| near(px, pz, HALF_WIDE + 0.20))
        || FALL.get_or_init(|| fall().0).iter().any(|p| near(p.x, p.z, 0.85))
        || stones.iter().any(|p| near(p.x, p.z, 1.05))
}

/// The fall from the gap between the posts over the edge of the ledge to where the brook begins, every 0.1 m, and the way it
/// faces. Up to the edge the water stands level.
pub fn fall() -> (Vec<V>, V) {
    let (gate, turn, _) = works::sluice_stands(1);
    let out = V::new(turn.sin(), 0.0, turn.cos());
    // It leaps off the edge: always as high as the ground a little farther back, over all its width.
    let high = |s: f32| {
        let ground = |back: f32, aside: f32| drawn_ground(gate.x + out.x * (s - back) + out.z * aside, gate.z + out.z * (s - back) - out.x * aside);
        (0..12).map(|k| ground((k / 3) as f32 * 0.1, [-0.5, 0.0, 0.5][k % 3])).fold(f32::MIN, f32::max) + 0.05
    };
    let foot = drawn_ground(WAY[0].0, WAY[0].1) + 0.20;
    let steps = || (0..40).map(|k| -0.6 + k as f32 * 0.1);
    let edge = steps().filter(|&s| s > 0.0).max_by(|&a, &b| high(a).total_cmp(&high(b))).expect("it has an edge");
    let long = steps().find(|&s| s > edge && high(s) < foot).expect("it comes down");
    let mut low = high(edge);
    let points = steps().take_while(|&s| s <= long + 0.05).map(|s| {
        low = if s > edge { low.min(high(s)) } else { low };
        V::new(gate.x + out.x * s, low, gate.z + out.z * s)
    });
    (points.collect(), out)
}

/// Where it reaches the bowl.
pub fn ends() -> (f32, f32) {
    WAY[WAY.len() - 1]
}

/// The meshes of brook and bowl.
pub struct Brook {
    pieces: Vec<Mesh>,
    bowl: Mesh,
}

impl Brook {
    pub fn new() -> Self {
        let points = course();
        let pieces = (0..points.len() - 1).step_by(PIECE).map(|k| draft_piece(k, (k + PIECE).min(points.len() - 1)).upload());
        Self { pieces: pieces.collect(), bowl: draft_bowl().upload() }
    }

    /// Everything of it that is there and in the picture, and where to draw it.
    pub fn in_sight(&self, works: &Works) -> impl Iterator<Item = (&Mesh, Matrix)> {
        let (run, full) = (works.runs[1], works.basin);
        let come = ((run - FALLS) / (1.0 - FALLS) * self.pieces.len() as f32).ceil().max(0.0) as usize;
        let sight = Frustum::current();
        let bowl = (full > 0.0).then(|| (&self.bowl, unsafe { rl::MatrixTranslate(0.0, (full - 1.0) * BASIN_DEPTH, 0.0) }));
        let pieces = self.pieces[..come.min(self.pieces.len())].iter().map(|piece| (piece, Matrix::identity()));
        pieces.chain(bowl).filter(move |(mesh, _)| sight.sees(mesh, 0.2))
    }
}

/// From point `from` of its course to point `to`. As in the creeks, `v` is one more than the depth: below that the shader
/// trims it along the shoreline.
fn draft_piece(from: usize, to: usize) -> Triangles {
    const ACROSS: [f32; 7] = [-1.45, -1.0, -0.5, 0.0, 0.5, 1.0, 1.45];
    let points = course();
    let mut water = Triangles::default();
    for k in from..=to {
        let ((x, z), (before, after)) = (points[k], (points[k.saturating_sub(1)], points[(k + 1).min(points.len() - 1)]));
        let (dx, dz) = (after.0 - before.0, after.1 - before.1);
        let long = dx.hypot(dz);
        let s = k as f32 * STEP;
        // Broad where the fall comes down
        let wide = HALF_WIDE * (1.0 + 0.16 * (s * 1.9).sin() + 0.10 * (s * 3.7 + 1.0).sin() + 0.85 * smooth(1.3, 0.2, s));
        for off in ACROSS.map(|u| u * wide) {
            let (px, pz) = (x - dz / long * off, z + dx / long * off);
            water.lit(V::new(px, drawn_ground(px, pz) + DEEP, pz), V::new(0.0, 1.0, 0.0), Color::WHITE, [0.0, 1.0 + wide - off.abs()]);
        }
    }
    water.knit(ACROSS.len(), |_, _| true);
    water
}

/// The water in the bowl when it is full.
fn draft_bowl() -> Triangles {
    const RINGS: [f32; 6] = [0.0, 0.45, 0.85, 1.12, BOWL, BOWL + 0.08];
    const AROUND: usize = 28;
    let (x, z) = world_spec().nw_dry_basin_pos;
    let y = works::basin_water(1.0);
    let mut water = Triangles::default();
    for r in RINGS {
        for k in 0..=AROUND {
            let (s, c) = (k as f32 * TAU / AROUND as f32).sin_cos();
            water.lit(V::new(x + r * c, y, z + r * s), V::new(0.0, 1.0, 0.0), Color::WHITE, [0.0, 1.0 + BOWL - r]);
        }
    }
    water.knit(AROUND + 1, |_, _| true);
    water
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_water_falls_steadily_and_runs_to_the_bowl() {
        let (fall, _) = fall();
        assert!(fall.windows(2).all(|p| p[1].y <= p[0].y + 0.001 || (p[1] - fall[0]).length() < 1.2), "the fall rises: {fall:.2?}");
        let (edge, foot) = (fall.iter().map(|p| p.y).fold(f32::MIN, f32::max), fall[fall.len() - 1]);
        assert!(edge - foot.y > 1.2 && (foot.x - WAY[0].0).hypot(foot.z - WAY[0].1) < 0.45, "it does not come down where the brook begins: {foot:.2?}");

        // Now and then the brook runs through a hollow: a puddle, not a climb.
        let ground: Vec<f32> = course().iter().map(|&(x, z)| drawn_ground(x, z)).collect();
        let climbs = (0..ground.len()).map(|k| ground[k] - ground[..=k].iter().copied().fold(f32::MAX, f32::min)).fold(0.0, f32::max);
        assert!(climbs < 0.10, "it climbs {climbs:.2} m");
        let bowl = world_spec().nw_dry_basin_pos;
        let end = (ends().0 - bowl.0).hypot(ends().1 - bowl.1);
        assert!((BOWL..BOWL + 0.6).contains(&end), "it ends {end:.2} m from the middle of the bowl");
    }

    #[test]
    fn no_ground_looks_through_the_brook() {
        for (k, two) in course().windows(2).enumerate() {
            let [(ax, az), (bx, bz)] = [two[0], two[1]];
            let (ay, by) = (drawn_ground(ax, az) + DEEP, drawn_ground(bx, bz) + DEEP);
            for t in [0.25, 0.5, 0.75] {
                let over = ay + (by - ay) * t - drawn_ground(ax + (bx - ax) * t, az + (bz - az) * t);
                assert!(over > 0.01, "{:.1} m along its course the ground is {:.3} m over the water", k as f32 * STEP, -over);
            }
        }
    }
}
