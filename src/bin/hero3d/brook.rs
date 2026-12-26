//! What Hero lets loose at the north-western sluice (#51): water springs out between its posts and falls over the ledge into a
//! small pool. From there it runs along the trodden lane to the foot of the dry stone bowl, which then fills from below.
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

/// The way it takes from the middle of the pool below the ledge, as `(x, z)`.
const WAY: [(f32, f32); 9] = [
    (-117.22, -207.44),
    (-116.4, -207.12),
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
/// Radius of the pool, and at which step of its course the brook comes out from under it.
const POOL: f32 = 0.72;
const OUT_OF_POOL: usize = 2;
/// Steps of its course in one piece: while it runs, one piece after the other rises out of the ground, so many metres.
const PIECE: usize = 3;
const RISE: f32 = 0.08;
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
        || near(WAY[0].0, WAY[0].1, POOL + 0.30)
        || stones.iter().any(|p| near(p.x, p.z, 1.05))
}

/// The fall from the gap between the posts over the edge of the ledge into the pool, every 0.1 m, and the way it faces. Up to
/// the edge the water stands level.
pub fn fall() -> (Vec<V>, V) {
    let (gate, turn, _) = works::sluice_stands(1);
    let out = V::new(turn.sin(), 0.0, turn.cos());
    // It leaps off the edge: always as high as the ground a little farther back, over all its width.
    let high = |s: f32| {
        let ground = |back: f32, aside: f32| drawn_ground(gate.x + out.x * (s - back) + out.z * aside, gate.z + out.z * (s - back) - out.x * aside);
        (0..12).map(|k| ground((k / 3) as f32 * 0.1, [-0.5, 0.0, 0.5][k % 3])).fold(f32::MIN, f32::max) + 0.05
    };
    let pool = V::new(WAY[0].0, pool_level(), WAY[0].1);
    let long = (pool - gate).dot(out);
    let steps = || (0..40).map(|k| -0.2 + k as f32 * 0.1).take_while(|&s| s < long - 0.05);
    let edge = steps().filter(|&s| s > 0.0).max_by(|&a, &b| high(a).total_cmp(&high(b))).expect("it has an edge");
    let mut low = high(edge);
    let points = steps().map(|s| {
        low = if s > edge { low.min(high(s)) } else { low };
        V::new(gate.x + out.x * s, low, gate.z + out.z * s)
    });
    (points.chain([pool]).collect(), out)
}

/// The pool stands level, in its middle as high as the brook over the ground.
fn pool_level() -> f32 {
    drawn_ground(WAY[0].0, WAY[0].1) + DEEP
}

/// How far it is from there to the shore of the pool, which is not quite round. Towards the ledge the ground comes up through
/// the water.
fn in_pool(x: f32, z: f32) -> f32 {
    let (dx, dz) = (x - WAY[0].0, z - WAY[0].1);
    let turn = dz.atan2(dx);
    let round = POOL * (1.0 + 0.06 * (turn * 3.0 + 0.8).sin() + 0.04 * (turn * 5.0 + 2.0).sin());
    (round - dx.hypot(dz)).min((pool_level() - drawn_ground(x, z)) * 14.0 + 0.03)
}

/// How far it is from there to the shore of the brook.
fn in_brook(x: f32, z: f32) -> f32 {
    let legs = course().windows(2).enumerate().map(|(k, leg)| {
        let ((ax, az), (bx, bz)) = (leg[0], leg[1]);
        let (dx, dz) = (bx - ax, bz - az);
        let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        half_wide((k as f32 + t) * STEP) - (ax + dx * t - x).hypot(az + dz * t - z)
    });
    legs.fold(f32::MIN, f32::max)
}

/// Half the width of the brook so many metres down its course.
fn half_wide(s: f32) -> f32 {
    HALF_WIDE * (1.0 + 0.16 * (s * 1.9).sin() + 0.10 * (s * 3.7 + 1.0).sin())
}

/// How far it is to the shore where two waters run into one another: it goes around the corner between them.
fn joined(a: f32, b: f32) -> f32 {
    const CORNER: f32 = 0.30;
    a.max(b) + (CORNER - (a - b).abs()).max(0.0).powi(2) / (4.0 * CORNER)
}

/// Where it reaches the bowl.
pub fn ends() -> (f32, f32) {
    WAY[WAY.len() - 1]
}

/// The meshes of brook and bowl. The first piece of the brook is the pool.
pub struct Brook {
    pieces: Vec<Mesh>,
    bowl: Mesh,
}

impl Brook {
    pub fn new() -> Self {
        let last = course().len() - 1;
        // Each begins a step early, under the one before: no gap opens between them while it rises.
        let brook = (OUT_OF_POOL..last).step_by(PIECE).map(|k| draft_piece(k - 1, (k + PIECE).min(last)));
        Self { pieces: [draft_pool()].into_iter().chain(brook).map(|piece| piece.upload()).collect(), bowl: draft_bowl().upload() }
    }

    /// Everything of it that is there and in the picture, and where to draw it.
    pub fn in_sight(&self, works: &Works) -> impl Iterator<Item = (&Mesh, Matrix)> {
        let (run, full) = (works.runs[1], works.basin);
        let come = (run - FALLS) / (1.0 - FALLS) * self.pieces.len() as f32;
        let sight = Frustum::current();
        let below = |by: f32| unsafe { rl::MatrixTranslate(0.0, -by, 0.0) };
        let bowl = (full > 0.0).then(|| (&self.bowl, below((1.0 - full) * BASIN_DEPTH)));
        let there = self.pieces.iter().enumerate().map(move |(k, piece)| (piece, come - k as f32)).filter(|(_, up)| *up > 0.0);
        let pieces = there.map(move |(piece, up)| (piece, below((1.0 - up.min(1.0)) * RISE)));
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
        let wide = half_wide(s);
        for off in ACROSS.map(|u| u * wide) {
            let (px, pz) = (x - dz / long * off, z + dx / long * off);
            // Out of the level pool it comes down to the ground.
            let (level, low) = (pool_level(), drawn_ground(px, pz) + DEEP);
            let y = level + (low - level) * smooth(0.45, 1.2, s);
            water.lit(V::new(px, y, pz), V::new(0.0, 1.0, 0.0), Color::WHITE, [0.0, 1.0 + joined(wide - off.abs(), in_pool(px, pz))]);
        }
    }
    water.knit(ACROSS.len(), |_, _| true);
    water
}

/// The pool, and as much of the brook as leaves it on this patch.
fn draft_pool() -> Triangles {
    const CELLS: i32 = 19;
    const CELL: f32 = 0.1;
    let mut water = Triangles::default();
    for (i, k) in (0..=CELLS).flat_map(|i| (0..=CELLS).map(move |k| (i, k))) {
        let [x, z] = [(WAY[0].0, k), (WAY[0].1, i)].map(|(middle, k)| middle + (k as f32 - CELLS as f32 * 0.5) * CELL);
        let shore = joined(in_brook(x, z), in_pool(x, z));
        water.lit(V::new(x, pool_level(), z), V::new(0.0, 1.0, 0.0), Color::WHITE, [0.0, 1.0 + shore]);
    }
    water.knit(CELLS as usize + 1, |_, _| true);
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
        assert!(edge - foot.y > 1.2, "it falls {:.2} m", edge - foot.y);
        let before = fall[fall.len() - 2];
        assert!((foot - before).length() < 0.35, "from {before:.2?} it leaps into the pool at {foot:.2?}");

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
