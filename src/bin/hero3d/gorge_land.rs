//! The land of chapter 2. `world_spec_ch2` knows only the roads, some over others; here the gorge grows around them.
//!
//! Where a road runs, the ground lies exactly under Hero's feet. Between two roads it goes over from one to the other,
//! and the farther from both, the more it rises into hills; but nowhere on the side of the camera does it come up so high
//! that it hides him. Of roads that cross, the lowest lies on the ground and the others are slabs of rock over it.
//!
//! All of that is worked out once, on the lattice of the chunks (`Land`). What is drawn, what grows, what stands there and
//! what comes between him and the camera ask the same lattice.
use super::{noise, shape, smooth, ChunkDraft, Garden, Plan, Pictures, PreloadedGarden, Spot, TerrainTextures, CHUNK_SIZE, CHUNK_STEP, SAMPLES};
use crate::{
    gorge_caves as caves,
    gorge_west as west,
    gorge_rig::{ditch, is_planked, is_spanned, CATCHES, SPOUT},
    gorge_works::{DIALS, EAST, PLUG},
    gorge_world::ALTAR,
    gouache::sun_dir,
    gpu::{Packed, Triangles},
    jobs,
    meadow::{Growth, Meadow, PlotMap},
    quality,
    waterfall_climb::{faces, Face},
    wpe::{is_turf, runs, Stream, FALL_GAP, ROAD_GAP, SHORE, TURF_GRADE},
    world_spec::CAMERA_SIDE,
    world_spec_ch2::{gorge, project, DeckLayer, How, Role, P, STEP_UP, STRETCHES},
};
use raylib_sys::{Color, Vector3 as V};
use std::{f32::consts::TAU, sync::OnceLock};

/// So far the court of the altar lies under its mist and nothing grows. Then the ring of bells round it: just out of Hero's reach.
const MISTED: f32 = 8.3;
pub const RING: f32 = 9.35;
/// So far beyond the outermost road there is still ground.
const MARGIN: f32 = 44.0;
/// The water stands this far before the edge of the rock it falls from.
const LIP: f32 = 2.9;
/// The rock it falls over reaches forward to here. The water comes down before it (`Fall::FACE`) and never touches it.
const BROW: f32 = 1.80;
/// How far back on the rock the water springs up, and how deep the bed is that it runs in.
const SPRING: f32 = 5.0;
const BED: f32 = 0.22;
/// Water lies so far below the level the rules give it: a little lower than the ground round it, in a bed of its own, so that
/// its shore is always where the ground meets it.
const SUNK: f32 = 0.27;
/// So much higher per metre the ground may lie the nearer it is to the camera than Hero. His line of sight rises faster.
const SIGHT: f32 = 0.50;

const PLAN: Plan = Plan { shows, draft, unlocks };

/// One point of the lattice.
#[derive(Clone, Copy, Default)]
struct Cell {
    y: f32,
    /// How far outside every road that lies on the ground, below zero on it.
    clear: f32,
    worn: f32,
    turf: f32,
}

struct Land {
    /// The chunk in its corner, and how many of them it is wide and deep.
    first: (i32, i32),
    size: (i32, i32),
    wide: usize,
    cells: Vec<Cell>,
}

const PER_CHUNK: usize = SAMPLES - 1;

/// Wear of ground that is bare stone everywhere: `grove.frag` paints the caves by it.
const STONE: f32 = 2.0;

fn land() -> &'static Land {
    static LAND: OnceLock<Land> = OnceLock::new();
    LAND.get_or_init(Land::survey)
}

/// The roads the ground carries: not what moves, what has to be opened first, or hangs between two rocks.
fn roads() -> &'static [&'static DeckLayer] {
    static ROADS: OnceLock<Vec<&DeckLayer>> = OnceLock::new();
    ROADS.get_or_init(|| gorge().layers.iter().filter(|l| l.mover.is_none() && l.unlock == 0 && !l.is_brow()).collect())
}

/// Where a waterfall comes down there is rock behind it and none before it, whichever road reaches in there.
fn is_cut(top: f32, x: f32, z: f32) -> bool {
    let cuts = |f: &Face| {
        let (dx, dz) = (x - f.foot.0, z - f.foot.1);
        let into = dx * f.into.0 + dz * f.into.1;
        let across = (dx * f.along().0 + dz * f.along().1).abs();
        let tall = f.high() * 0.5 + f.foot.2;
        across < f.half + 1.7 && if into > LIP { into < LIP + 6.0 && top < tall && top > f.foot.2 - 2.0 } else { into > -4.0 && top > tall && top < f.top.2 + 2.0 }
    };
    faces().iter().any(cuts)
}

/// The ground as the roads alone would have it, and how far outside them it is.
fn raw(x: f32, z: f32) -> (f32, f32) {
    // What lies in a cave and what lies outside have nothing to do with each other.
    let cave = caves::which(x, z);
    let here = || roads().iter().filter(|l| caves::which(l.a.0, l.a.1) == cave).map(|l| (*l, l.at(x, z))).filter(|&(_, (top, _))| !is_cut(top, x, z));
    let on = || here().filter(|(_, (_, out))| *out <= 0.30);
    let clear = here().fold(f32::INFINITY, |least, (_, (_, out))| least.min(out));
    if cave == Some(0) {
        // Its banks are rock down to the river: nothing hangs over it.
        if let Some(top) = on().filter(|(l, _)| caves::is_dry(l)).map(|(_, (top, _))| top).max_by(f32::total_cmp) {
            return (top, clear);
        }
    }
    if let Some((lowest, (low, _))) = on().min_by(|p, q| p.1 .0.total_cmp(&q.1 .0)) {
        // Pieces that belong to one crossing: the ground is where `Gorge::support_below` finds it.
        let mut best: Option<(&DeckLayer, f32, f32)> = None;
        // Onto another road he can only step up so far.
        for (l, (top, out)) in on().filter(|(l, (top, _))| *top <= low + STEP_UP || l.stretch == lowest.stretch && *top < low + 1.3) {
            let away = out + l.hw;
            if best.is_none_or(|(b, y, near)| if b.stretch == l.stretch { away < near } else { top > y }) {
                best = Some((l, top, away));
            }
        }
        return (best.expect("one of them is the lowest").1, clear);
    }
    let (sum, all) = here().fold((0.0, 0.0), |(sum, all), (_, (top, out))| {
        let share = (out + 0.4).powi(-4);
        (sum + top * share, all + share)
    });
    // Beside a road that lies a little higher the bank falls away no steeper than turf can hold it.
    let between = sum / all.max(1e-12);
    let bank = here().filter(|(_, (top, out))| *out < 2.4 && between > *top - 2.4).map(|(_, (top, out))| top - TURF_GRADE * 0.9 * out);
    (bank.fold(between, f32::max), clear)
}

impl Land {
    fn survey() -> Self {
        let reach = |get: fn(&P) -> f32| {
            let ends = || roads().iter().flat_map(|l| [get(&l.a), get(&l.b)]);
            let low = ((ends().fold(f32::INFINITY, f32::min) - MARGIN) / CHUNK_SIZE).floor() as i32;
            let high = ((ends().fold(f32::NEG_INFINITY, f32::max) + MARGIN) / CHUNK_SIZE).ceil() as i32;
            (low, high - low)
        };
        let ((cx, across), (cz, down)) = (reach(|p| p.0), reach(|p| p.1));
        let (wide, deep) = (across as usize * PER_CHUNK + 1, down as usize * PER_CHUNK + 1);
        let (x0, z0) = (cx as f32 * CHUNK_SIZE, cz as f32 * CHUNK_SIZE);
        let place = |i: usize, j: usize| (x0 + i as f32 * CHUNK_STEP, z0 + j as f32 * CHUNK_STEP);
        let bare: Vec<(f32, f32)> = jobs::all(deep, |j| (0..wide).map(|i| { let (x, z) = place(i, j); raw(x, z) }).collect::<Vec<_>>()).concat();
        let bare = &bare;
        let cells = jobs::all(deep, |j| {
            (0..wide)
                .map(|i| {
                    let (x, z) = place(i, j);
                    let (road, clear) = bare[j * wide + i];
                    // The highest it may be for whoever walks behind it, seen from the camera.
                    let mut most = f32::INFINITY;
                    for step in 1..=20 {
                        let away = step as f32 * CHUNK_STEP;
                        let (u, v) = ((x - CAMERA_SIDE.0 * away - x0) / CHUNK_STEP, (z - CAMERA_SIDE.1 * away - z0) / CHUNK_STEP);
                        if u < 0.0 || v < 0.0 {
                            break;
                        }
                        let (lane, out) = bare[(v.round() as usize).min(deep - 1) * wide + (u.round() as usize).min(wide - 1)];
                        if out < 0.0 {
                            most = most.min(lane + SIGHT * away - 0.15);
                        }
                    }
                    grown(x, z, road, clear, most)
                })
                .collect::<Vec<_>>()
        })
        .concat();
        Self { first: (cx, cz), size: (across, down), wide, cells }
    }

    fn cell(&self, i: i32, j: i32) -> &Cell {
        let deep = self.cells.len() / self.wide;
        &self.cells[j.clamp(0, deep as i32 - 1) as usize * self.wide + i.clamp(0, self.wide as i32 - 1) as usize]
    }

    /// The place of `(x, z)` on the lattice.
    fn at(&self, x: f32, z: f32) -> (f32, f32) {
        ((x - self.first.0 as f32 * CHUNK_SIZE) / CHUNK_STEP, (z - self.first.1 as f32 * CHUNK_SIZE) / CHUNK_STEP)
    }

    fn mean(&self, x: f32, z: f32, of: impl Fn(&Cell) -> f32) -> f32 {
        let (u, v) = self.at(x, z);
        let (i, j) = (u.floor(), v.floor());
        let (a, b) = (u - i, v - j);
        let at = |di: i32, dj: i32| of(self.cell(i as i32 + di, j as i32 + dj));
        (at(0, 0) * (1.0 - a) + at(1, 0) * a) * (1.0 - b) + (at(0, 1) * (1.0 - a) + at(1, 1) * a) * b
    }

    fn holds(&self, cx: i32, cz: i32) -> bool {
        (0..self.size.0).contains(&(cx - self.first.0)) && (0..self.size.1).contains(&(cz - self.first.1))
    }
}

/// Still water of one level: `(from, to, half width)` of each piece, and how high it stands as it is drawn.
struct Pool {
    pieces: Vec<(P, P, f32)>,
    /// Dug for falling water beside the roads, however the ground lies there.
    dug: bool,
}

impl Pool {
    /// Its level there, and how far outside it `(x, z)` is.
    fn at(&self, x: f32, z: f32) -> (f32, f32) {
        let each = self.pieces.iter().map(|&(a, b, half)| {
            let (u, d) = project(a, b, x, z);
            (a.2 + (b.2 - a.2) * u - SUNK, d - half)
        });
        let (level, out) = each.min_by(|p, q| p.1.total_cmp(&q.1)).expect("it has a piece");
        // No water has drawn its bed with a ruler: here it is wider, there narrower.
        let ragged = 0.62 * (noise(x * 0.43 + 2.0, z * 0.43 - 5.0) - 0.5) + 0.30 * (noise(x * 1.05 - 8.0, z * 1.05) - 0.5);
        (level, out + ragged * if self.dug { 0.3 } else { 1.0 })
    }

    /// Which way the water runs there and how fast, in metres a second. A brook runs on gently even where its bed is level, from
    /// the first end of each piece to the second.
    fn run(&self, x: f32, z: f32) -> (f32, f32) {
        const GENTLY: f32 = 0.42;
        let away = |&&(a, b, half): &&(P, P, f32)| project(a, b, x, z).1 - half;
        let &(a, b, _) = self.pieces.iter().min_by(|p, q| away(p).total_cmp(&away(q))).expect("it has a piece");
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        if long < 2.5 || self.dug {
            return (0.0, 0.0);
        }
        let ((dx, dz), pace) = runs(a, b, 0.15).unwrap_or((((b.0 - a.0) / long, (b.1 - a.1) / long), GENTLY));
        (dx * pace.max(GENTLY), dz * pace.max(GENTLY))
    }
}

/// Whether this one comes down on the bench from which the next one falls.
fn is_upper(f: &Face) -> bool {
    channel(f.foot.0 + f.into.0 * 1.2, f.foot.1 + f.into.1 * 1.2).is_some_and(|(out, top)| out < 0.0 && (top - f.foot.2).abs() < 0.5)
}

/// All water that lies still. Every fall has some at its foot, as wide as it is itself; what meets at one level is one pool.
fn pools() -> &'static [Pool] {
    static POOLS: OnceLock<Vec<Pool>> = OnceLock::new();
    POOLS.get_or_init(|| {
        let basins = faces().iter().filter(|f| !is_upper(f)).map(|f| {
            let end = |side: f32| (f.foot.0 + f.into.0 * 0.8 + f.along().0 * side, f.foot.1 + f.into.1 * 0.8 + f.along().1 * side, f.foot.2 + 0.2);
            (end(-f.half + 0.5), end(f.half - 0.5), 1.35)
        });
        let mut all: Vec<Pool> = Vec::new();
        for (a, b, half) in gorge().waters().iter().copied().chain(basins) {
            // A brook that ends a step before a pool of its level runs into it.
            let link = |&(c, d, wide): &(P, P, f32)| {
                let level = |(a, b): (P, P), p: P| a.2 + (b.2 - a.2) * project(a, b, p.0, p.1).0;
                let meet = |p: P, (c, d): (P, P)| (project(c, d, p.0, p.1).1 < half + wide + 1.0 && (level((c, d), p) - p.2).abs() < 0.03).then(|| {
                    let u = project(c, d, p.0, p.1).0;
                    (p, (c.0 + (d.0 - c.0) * u, c.1 + (d.1 - c.1) * u, p.2), half.min(wide))
                });
                [a, b].iter().find_map(|&p| meet(p, (c, d))).or_else(|| [c, d].iter().find_map(|&p| meet(p, (a, b))))
            };
            match all.iter_mut().find_map(|pool| pool.pieces.iter().find_map(link).map(|link| (pool, link))) {
                Some((pool, link)) => pool.pieces.extend([(a, b, half), link]),
                None => all.push(Pool { pieces: vec![(a, b, half)], dug: false }),
            }
        }
        all.extend(CATCHES.iter().map(|&(p, half)| Pool { pieces: vec![(p, p, half)], dug: true }));
        all
    })
}

/// How near water is to the ground at the height `y`: from `0` at 1.3 m to `1` where it lies 0.4 m inside the water.
fn shore(x: f32, z: f32, y: f32) -> f32 {
    let still = pools().iter().map(|p| p.at(x, z)).filter(|(level, _)| (level - y).abs() < 1.2).map(|(_, out)| out);
    let above = channel(x, z).filter(|(_, top)| (top - y).abs() < 1.0).map(|(out, _)| out);
    let out = still.chain(above).fold(f32::INFINITY, f32::min);
    ((1.3 - out) / 1.7).clamp(0.0, 1.0)
}

/// Whether water stands or runs at `(x, z)`, at about the height `y`.
#[cfg(test)]
pub fn is_water(x: f32, z: f32, y: f32) -> bool {
    pools().iter().map(|p| p.at(x, z)).any(|(level, out)| out < 0.0 && (level - y).abs() < 1.0) || channel(x, z).is_some_and(|(out, top)| out < 0.0 && (top - y).abs() < 1.0)
}

/// How far outside the bed above a fall `(x, z)` lies, and the height of the rock there, if it is near one.
fn channel(x: f32, z: f32) -> Option<(f32, f32)> {
    faces().iter().find_map(|f| {
        let (dx, dz) = (x - f.foot.0, z - f.foot.1);
        let (into, across) = (dx * f.into.0 + dz * f.into.1, (dx * f.along().0 + dz * f.along().1).abs());
        let out = (across - f.half * 0.9).max(into - SPRING);
        (into > LIP - 1.2 && out < 1.5).then_some((out, f.top.2))
    })
}

/// How high the ground may be at most where something else needs the room: under the flumes, which run free from bank to bank, in
/// the cut that a drawbridge or a fern crosses, and in the niche below the bridge where bamboo stops up the lower channel, open to the lower road and up to the ball.
fn hollow(x: f32, z: f32, clear: f32) -> f32 {
    let (px, pz) = (x - PLUG.0, z - PLUG.1);
    let niche = if px.abs() < 1.35 && (-1.25..2.6).contains(&pz) { PLUG.2 } else { f32::INFINITY };
    // Round the dial of the east, and from there to where its water runs off
    let (dial, off) = (DIALS[EAST], CATCHES[1].0);
    let level = dial.2 + 1.3 * (project(dial, off, x, z).1 - 0.75).min((x - dial.0).hypot(z - dial.1) - 1.45).max(0.0);
    let niche = if (x - dial.0).hypot(z - dial.1) < 5.0 { niche.min(level) } else { niche };
    // Room for the canes that are let into the court of bamboo
    let niche = ditch(x, z).map_or(niche, |(out, bottom)| niche.min(bottom - 0.27 + 1.1 * (out - 0.75).max(0.0)));
    let cut = gorge().links.iter().filter(|l| matches!(l.how, How::Bridge | How::Fern)).fold(niche, |most, l| {
        let out = project(l.from, l.to, x, z).1;
        // It falls off steeply from the round end of either road.
        let from_road = [l.from, l.to].map(|p| (x - p.0).hypot(z - p.1) - 2.0).into_iter().fold(f32::INFINITY, f32::min);
        // Under a fern the ground gives way only where no road needs it.
        let from_road = if l.how == How::Fern { from_road.min(0.8 * clear) } else { from_road };
        if out < 5.0 && from_road > 0.0 { most.min(l.from.2 - (2.4 * from_road).min(3.2) + 0.9 * (out - 2.2).max(0.0)) } else { most }
    });
    if clear < 0.0 {
        return cut;
    }
    let (u, out) = project(SPOUT[0], SPOUT[1], x, z);
    let spout = if out < 1.6 { SPOUT[0].2 + (SPOUT[1].2 - SPOUT[0].2) * u - 0.30 + 0.9 * (out - 0.5).max(0.0) } else { f32::INFINITY };
    gorge().links.iter().filter(|l| l.how == How::Flume).fold(cut.min(spout), |most, l| {
        let (u, out) = project(l.from, l.to, x, z);
        let line = l.from.2 + (l.to.2 - l.from.2) * u;
        if out < 5.0 { most.min(line - 0.85 * smooth(0.0, 0.10, u) + 0.9 * (out - 1.2).max(0.0)) } else { most }
    })
}

/// What becomes of one point: `road` is its height as the roads want it.
fn grown(x: f32, z: f32, road: f32, clear: f32, most: f32) -> Cell {
    if caves::holds(x, z) {
        let (y, road) = caves::shape(x, z, road, clear, most);
        return Cell { y: watered(x, z, y, road, clear), clear, worn: STONE, turf: 0.0 };
    }
    let mut y = road;
    // Beside the road the ground steps up, here as turf and there as bare rock, and goes on rising into hills.
    let rocky = noise(x * 0.17 + 4.0, z * 0.19 - 2.0);
    let bank = smooth(0.30, 1.30, clear) * (0.18 + 0.75 * noise(x * 0.31, z * 0.27 + 9.0));
    let hill = smooth(1.2, 7.0, clear) * (0.5 + 3.4 * noise(x * 0.085 + 1.3, z * 0.095 - 5.2)) + smooth(6.0, 17.0, clear) * (1.0 + 8.0 * noise(x * 0.05 - 3.1, z * 0.055 + 2.7));
    if clear > 0.0 {
        y += bank + hill;
        y += (y.min(most) - y) * smooth(0.3, 1.1, clear);
    }
    y = y.min(hollow(x, z, clear));
    y = watered(x, z, caves::shaft(x, z, caves::mouth(x, z, caves::open(x, z, y, clear), clear), clear), road, clear);
    let ragged = 0.16 * (x * 1.7 + z * 0.9).sin() + 0.14 * (x * 0.8 - z * 2.1).cos();
    // The roads run on into the mist of the altar, and between them its rim is turf.
    let worn = smooth(0.35, 1.45, -clear + ragged);
    Cell { y, clear, worn, turf: smooth(0.62, 0.40, rocky) * smooth(5.0, 1.5, clear) }
}

/// The ground at the height `y`, with the beds of all pools dug into it and their shores raised.
fn watered(x: f32, z: f32, mut y: f32, road: f32, clear: f32) -> f32 {
    // Where a cane leads into a pool or out of it the shore stands open for it.
    let opens = ditch(x, z).is_some_and(|d| d.0 < 0.95);
    for pool in pools() {
        let (level, out) = pool.at(x, z);
        // Where a road is still on its way down to it nobody digs a bed.
        if out < 1.8 && (pool.dug || (-1.6..if out < 0.10 && clear < 0.0 { 0.40 } else { 1.6 }).contains(&(road - level))) {
            let bed = level - 0.60 * smooth(0.10, -1.1, out);
            // Whatever lies round it stands higher than the water.
            y = if out < 0.10 { y.min(bed) } else if pool.dug && (clear < 0.05 || opens) { y } else { y.max(level + SHORE + 0.07) };
            // Beside one that was dug the ground comes down to its shore.
            if pool.dug && clear > 0.0 && out >= 0.10 {
                y = y.min(level + SHORE + 0.07 + 2.0 * (out - 0.10));
            }
        }
    }
    if let Some((out, top)) = channel(x, z).filter(|(_, top)| (road - top).abs() < 0.8) {
        y = if out < 0.0 { y.min(top - BED) } else { y.min(top + 0.25 * out) };
    }
    y
}

/// Height of the ground as it lies there, whatever leads over it.
pub fn ground(x: f32, z: f32) -> f32 {
    land().mean(x, z, |c| c.y)
}

/// How far outside every road on the ground `(x, z)` is.
pub fn clear_of_roads(x: f32, z: f32) -> f32 {
    land().mean(x, z, |c| c.clear)
}

/// Whether the ground comes between Hero and the camera.
pub fn hides(hero: V, camera: V) -> bool {
    let to_camera = camera - hero;
    let far = to_camera.length();
    let dir = to_camera * (1.0 / far.max(0.01));
    let side = V::new(-dir.z, 0.0, dir.x).normalize();
    (1..=36).map(|step| 0.55 + step as f32 * 0.55).take_while(|s| *s < far - 1.0).any(|s| {
        let p = hero + dir * s;
        [-0.42_f32, 0.0, 0.42].iter().any(|aside| ground(p.x + side.x * aside, p.z + side.z * aside) > p.y - 0.30)
    })
}

fn shows(cx: i32, cz: i32) -> bool {
    land().holds(cx, cz)
}

fn is_shortcut(l: &DeckLayer) -> bool {
    matches!(STRETCHES[l.stretch].role, Role::Shortcut(_))
}

/// The chunk a road belongs to: that of its middle.
fn home(l: &DeckLayer) -> (i32, i32) {
    let middle = |a: f32, b: f32| (0.5 * (a + b) / CHUNK_SIZE).floor() as i32;
    (middle(l.a.0, l.b.0), middle(l.a.1, l.b.1))
}

fn home_of(p: P) -> (i32, i32) {
    ((p.0 / CHUNK_SIZE).floor() as i32, (p.1 / CHUNK_SIZE).floor() as i32)
}

fn unlocks(cx: i32, cz: i32) -> u8 {
    gorge().layers.iter().filter(|l| is_shortcut(l) && home(l) == (cx, cz)).fold(0, |bits, l| bits | 1 << l.unlock)
}

/// What grows at a point that lies at `y` and falls by `steep` metres per metre.
fn growth(x: f32, z: f32, cell: &Cell, steep: f32) -> Growth {
    let bare = Growth { worn: cell.worn.min(1.0), ..Default::default() };
    let holds = is_turf(steep, 0.5 * cell.turf);
    let steep = steep - 0.5 * cell.turf;
    // Grass comes up to the gully beside the water, here nearer and there less near.
    let edge = 0.30 + 0.45 * noise(x * 1.9, z * 1.9 + 4.0);
    let wet = pools().iter().map(|pool| pool.at(x, z)).any(|(level, out)| out < edge && (cell.y - level).abs() < 1.5)
        || channel(x, z).is_some_and(|(out, top)| out < 0.45 && (cell.y - top).abs() < 1.0);
    let court = (x - ALTAR.0).hypot(z - ALTAR.1);
    let wet = wet || is_planked(x, z, cell.y) || west::is_under_a_scale(x, z, cell.y);
    if caves::holds(x, z) || !holds || wet || court < MISTED && (cell.y - ALTAR.2).abs() < 1.0 {
        return bare;
    }
    const LANE: f32 = 0.40;
    let wild = 0.62 + 0.28 * noise(x * 0.11 + 3.0, z * 0.12 - 9.0);
    let mut length = LANE + (wild - LANE) * smooth(0.05, 0.95, cell.clear);
    length *= 1.0 - smooth(0.86, 1.0, steep);
    // Low round the bells, and never so high before the road that it hides him.
    length = length.min(0.16 + 0.5 * smooth(RING + 0.2, RING + 1.6, court));
    if cell.clear > 0.0 {
        for step in 1..=3 {
            let away = step as f32 * 0.5;
            let (lx, lz) = (x - CAMERA_SIDE.0 * away, z - CAMERA_SIDE.1 * away);
            if clear_of_roads(lx, lz) < -0.1 {
                length = length.min((0.25 + away / 1.34 + ground(lx, lz) - cell.y).max(0.16));
                break;
            }
        }
    }
    Growth { length, worn: cell.worn, plumes: 0.0 }
}

fn draft(cx: i32, cz: i32, unlocked_mask: u8, _: bool) -> ChunkDraft {
    let land = land();
    let lite = quality::lite();
    let (x0, z0) = (cx as f32 * CHUNK_SIZE, cz as f32 * CHUNK_SIZE);
    let (i0, j0) = ((cx - land.first.0) * PER_CHUNK as i32, (cz - land.first.1) * PER_CHUNK as i32);
    let at = |k: usize| ((k % SAMPLES) as i32 + i0, (k / SAMPLES) as i32 + j0);
    let place = |k: usize| (x0 + (k % SAMPLES) as f32 * CHUNK_STEP, z0 + (k / SAMPLES) as f32 * CHUNK_STEP);
    let mut spots: Vec<Spot> = (0..SAMPLES * SAMPLES)
        .map(|k| {
            let ((i, j), (x, z)) = (at(k), place(k));
            let rise = |a: &Cell, b: &Cell| (a.y - b.y) / (2.0 * CHUNK_STEP);
            let (gx, gz) = (rise(land.cell(i + 1, j), land.cell(i - 1, j)), rise(land.cell(i, j + 1), land.cell(i, j - 1)));
            let cell = land.cell(i, j);
            Spot { at: V::new(x, cell.y, z), normal: V::new(-gx, 1.0, -gz).normalize(), worn: cell.worn, turf: cell.turf, relief: 0.0, shore: shore(x, z, cell.y) }
        })
        .collect();
    shape(&mut spots, [x0, z0], ground);
    let mut sheet = Triangles::default();
    spots.iter().for_each(|spot| spot.lay(&mut sheet));
    sheet.knit(SAMPLES, |_, _| true);
    let sown = spots.iter().enumerate().map(|(k, spot)| {
        let ((i, j), (x, z)) = (at(k), place(k));
        (spot.at.y, growth(x, z, land.cell(i, j), spot.steep()), PlotMap::light(spot.normal.dot(sun_dir()), spot.relief))
    });
    let meadow = PlotMap::of([x0, z0], sown.collect());

    let mut water = Triangles::default();
    for pool in pools() {
        let sheet = if lite { &mut water } else { &mut sheet };
        // The shader trims the water where its depth ends: along the shore as the ground makes it.
        let wet = |i: usize, j: usize| pool.at(x0 + (i as f32 + 0.5) * CHUNK_STEP, z0 + (j as f32 + 0.5) * CHUNK_STEP).1 < 0.9;
        let cells: Vec<bool> = (0..PER_CHUNK * PER_CHUNK).map(|k| wet(k % PER_CHUNK, k / PER_CHUNK)).collect();
        if cells.contains(&true) {
            // The shader takes from the colour which way it runs and how fast.
            let colour = |x: f32, z: f32| {
                let ((x, z), byte) = (pool.run(x, z), |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                let pace = x.hypot(z).max(1e-3);
                Color::new(byte(x / pace * 0.5 + 0.5), byte(z / pace * 0.5 + 0.5), byte(pace * 0.25), 255)
            };
            for spot in &spots {
                let (level, out) = pool.at(spot.at.x, spot.at.z);
                // What lies far below or above its bed is another storey of the gorge.
                let depth = if (level - spot.at.y).abs() < 1.6 && out < 1.4 { (level - spot.at.y).clamp(-0.9, 1.4) } else { -0.9 };
                sheet.lit(V::new(spot.at.x, level, spot.at.z), V::new(0.0, 1.0, 0.0), colour(spot.at.x, spot.at.z), [if caves::holds(spot.at.x, spot.at.z) { 2.0 } else { 1.0 }, 1.0 + depth]);
            }
            sheet.knit(SAMPLES, |i, j| cells[j * PER_CHUNK + i]);
        }
    }

    let mut verge = Triangles::default();
    let opened = |l: &DeckLayer| l.unlock == 0 || is_shortcut(l) && unlocked_mask & (1 << l.unlock) != 0;
    for l in gorge().layers.iter().filter(|l| l.mover.is_none() && home(l) == (cx, cz) && opened(l)) {
        slab(&mut verge, l);
    }
    for f in faces().iter().filter(|f| home_of(f.foot) == (cx, cz)) {
        chute(&mut verge, f);
    }
    for (k, _) in caves::ROOFS.iter().enumerate().filter(|(_, at)| home_of(**at) == (cx, cz)) {
        eaves(&mut verge, k);
    }
    if (ALTAR.0 / CHUNK_SIZE).floor() as i32 == cx && (ALTAR.1 / CHUNK_SIZE).floor() as i32 == cz {
        curb_stones(&mut verge);
    }
    let some = |triangles: Triangles, pack: fn(Triangles) -> Packed| (!triangles.is_empty()).then(|| pack(triangles));
    ChunkDraft {
        sheet: lite.then(|| sheet.sheet()),
        ground: sheet.slim(),
        water: some(water, Triangles::slim),
        meadow,
        verge: some(verge, |verge| verge.weld().slim()),
        casters: None,
        unlocked_mask,
    }
}

/// Whether this road needs rock of its own at `(x, z)`: it is this one he walks on there, and the ground lies lower.
fn hangs_at(l: &DeckLayer, x: f32, z: f32) -> bool {
    let (top, out) = l.at(x, z);
    // Along its rim the ground may slant away a little: that is a bank and no hole.
    let gap = if out > -0.5 { 5.0 * ROAD_GAP } else { ROAD_GAP };
    if out > 0.0 || ground(x, z) > top - gap || pools().iter().any(|p| { let (level, out) = p.at(x, z); out < 1.1 && (level - top).abs() < 1.0 }) {
        return false;
    }
    let paved = (x - ALTAR.0).hypot(z - ALTAR.1) < RING && (top - ALTAR.2).abs() < 0.5;
    // Inside a bend on a slope the next piece of the same road lies a little lower: there the ground slants from one to the other.
    let creased = roads().iter().any(|o| {
        let (y, out) = o.at(x, z);
        o.stretch == l.stretch && out < 0.8 && (0.03..1.3).contains(&(top - y))
    });
    !paved && !creased && (is_shortcut(l) || l.is_brow() || (gorge().support_below(x, z, top + 0.1, 0).0 - top).abs() < 0.03)
}

/// The road cut into small pieces, row by row from one round end to the other: where their corners lie, and which of them need
/// rock under them. Those next to such a piece belong to it, so that it ends inside the ground.
struct Pieces {
    corners: Vec<(f32, f32)>,
    rows: i32,
    across: i32,
    wanted: Vec<bool>,
}

impl Pieces {
    fn of(l: &DeckLayer) -> Self {
        const SIDE: f32 = 0.36;
        let across = (2.0 * l.hw / SIDE).ceil() as i32;
        let (dx, dz) = (l.b.0 - l.a.0, l.b.1 - l.a.1);
        let long = dx.hypot(dz);
        let (ax, az) = if long > 1e-3 { (dx / long, dz / long) } else { (1.0, 0.0) };
        // From the tip of one round end to the tip of the other
        let bow = (l.hw / SIDE * 1.4).ceil() as usize;
        let ends = (0..=bow).map(|k| (k as f32 / bow as f32 * TAU * 0.25).cos() * l.hw * 0.995);
        let steps = (long / SIDE).ceil() as usize;
        let mut way: Vec<f32> = ends.clone().map(|e| -e).collect();
        way.extend((1..steps).map(|k| long * k as f32 / steps as f32));
        way.extend(ends.map(|e| long + e).collect::<Vec<_>>().into_iter().rev().skip((long < 1e-3) as usize));
        let corners: Vec<(f32, f32)> = way
            .iter()
            .flat_map(|&t| {
                let over = (-t).max(t - long).max(0.0);
                let half = (l.hw * l.hw - over * over).max(0.0).sqrt();
                (0..=across).map(move |j| (t, (j as f32 / across as f32 * 2.0 - 1.0) * half))
            })
            .map(|(t, side)| (l.a.0 + ax * t - az * side, l.a.1 + az * t + ax * side))
            .collect();
        let mut all = Self { corners, rows: way.len() as i32 - 1, across, wanted: Vec::new() };
        let each = |all: &Self, of: &dyn Fn(i32, i32) -> bool| -> Vec<bool> { (0..all.rows * all.across).map(|k| of(k / all.across, k % all.across)).collect() };
        let middle = |all: &Self, i: i32, j: i32| {
            let (a, c) = (all.corner(i, j), all.corner(i + 1, j + 1));
            ((a.0 + c.0) * 0.5, (a.1 + c.1) * 0.5)
        };
        all.wanted = each(&all, &|i, j| {
            let (x, z) = middle(&all, i, j);
            hangs_at(l, x, z) && !is_spanned(x, z, l.at(x, z).0)
        });
        let grown = each(&all, &|i, j| {
            let near = (-1..=1).any(|di| (-1..=1).any(|dj| all.there(i + di, j + dj)));
            // Those that lie in water altogether are left out, and the rest ends beside it.
            near && [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|&(di, dj)| {
                let (x, z) = all.corner(i + di, j + dj);
                beside_water(l.at(x, z).0, x, z).is_none()
            })
        });
        all.wanted = grown;
        if l.is_brow() {
            // Weather has gnawed at its edge.
            all.corners.iter_mut().for_each(|p| {
                let u = project(l.a, l.b, p.0, p.1).0;
                let (x, z) = (l.a.0 + dx * u, l.a.1 + dz * u);
                let share = 0.94 + 0.34 * noise(p.0 * 0.75 + 3.0, p.1 * 0.75) + 0.14 * noise(p.0 * 2.1, p.1 * 2.1 + 6.0);
                *p = (x + (p.0 - x) * share, z + (p.1 - z) * share);
            });
        }
        all.corners.iter_mut().for_each(|p| *p = beside_water(l.at(p.0, p.1).0, p.0, p.1).unwrap_or(*p));
        all
    }

    fn corner(&self, i: i32, j: i32) -> (f32, f32) {
        self.corners[(i * (self.across + 1) + j) as usize]
    }

    fn there(&self, i: i32, j: i32) -> bool {
        (0..self.rows).contains(&i) && (0..self.across).contains(&j) && self.wanted[(i * self.across + j) as usize]
    }
}

/// Where the edge of a slab goes that would lie in a waterfall or in its bed at `(x, z)`: straight along the side of the water.
fn beside_water(y: f32, x: f32, z: f32) -> Option<(f32, f32)> {
    faces().iter().find_map(|f| {
        let (dx, dz) = (x - f.foot.0, z - f.foot.1);
        let (into, across) = (dx * f.into.0 + dz * f.into.1, dx * f.along().0 + dz * f.along().1);
        let more = f.half * 1.03 + SLAB_GAP - across.abs();
        let here = more > 0.0 && (0.4..SPRING + 0.4).contains(&into) && y > f.foot.2 + 0.5 && y < f.top.2 + 1.2;
        here.then(|| (x + f.along().0 * more * across.signum(), z + f.along().1 * more * across.signum()))
    })
}

/// So far a slab keeps from the side of falling water; the broken edge of its rock takes part of that.
const SLAB_GAP: f32 = 0.16;

/// A point of rock that does not belong to the lattice, painted as the ground is. The light tier has a shader of its own for what
/// stands on the ground, which knows bare stone only.
fn rock(m: &mut Triangles, at: V, normal: V, worn: f32) {
    if quality::lite() && worn >= STONE {
        // Bare limestone, in the tones the shader of the ground gives it
        let wash = smooth(0.25, 0.78, noise(at.x * 0.55 + at.y * 0.4, at.z * 0.55 + at.y * 0.4)) * 0.8 + 0.2 * noise(at.x * 2.6, at.z * 2.6 + at.y * 1.9);
        let mix = |a: f32, b: f32| ((a + (b - a) * wash) * 255.0) as u8;
        m.lit(at, normal, Color::new(mix(0.40, 0.66), mix(0.43, 0.65), mix(0.48, 0.62), 255), [1.0, CUT]);
    } else if quality::lite() {
        m.lit(at, normal, Color::new(0x9A, 0x92, 0x7C, 255), [1.0, -0.20]);
    } else {
        m.lit(at, normal, Color::WHITE, [worn, -0.01]);
    }
}

/// The same for a slab. In the light tier it is not one of the paintings of the ground: here it gets their tones, turf and trodden
/// earth on top and strata down its sides.
fn shelf(m: &mut Triangles, at: V, normal: V, worn: f32) {
    if !quality::lite() || worn >= STONE {
        return rock(m, at, normal, worn);
    }
    let mix = |a: [f32; 3], b: [f32; 3], u: f32| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * u);
    let broad = noise(at.x * 0.5 + 4.0, at.z * 0.5);
    let fine = noise(at.x * 2.3, at.z * 2.3 + 9.0);
    let top = mix(mix([74.0, 118.0, 34.0], [112.0, 152.0, 44.0], broad), [206.0, 164.0, 104.0], smooth(0.38, 0.62, worn + 0.3 * (fine - 0.5)));
    let band = noise(at.y * 2.6 + 0.5 * broad, 0.12 * (at.x + at.z));
    let side = mix([112.0, 84.0, 58.0], [140.0, 142.0, 136.0], smooth(0.35, 0.65, band));
    let [r, g, b] = mix(side, top, smooth(0.55, 0.80, normal.y)).map(|v| (v * (0.92 + 0.16 * fine)).clamp(0.0, 255.0) as u8);
    m.lit(at, normal, Color::new(r, g, b, 255), [1.0, CUT]);
}

/// Rock that carries a road over whatever lies below: level on top, broken and narrower underneath. It is made of small pieces;
/// where water runs there are none.
fn slab(m: &mut Triangles, l: &DeckLayer) {
    let pieces = Pieces::of(l);
    let top = |(x, z): (f32, f32)| l.at(x, z).0;
    let up = V::new(0.0, 1.0, 0.0);
    // Painted as the ground is: trodden in its middle, turf along its rim, and bare rock wherever it is steep.
    // Where several pieces of road lie on one level all of them are painted alike: no eye can tell which one is on top.
    let level_with = |x: f32, z: f32| roads().iter().filter(|o| (o.at(x, z).0 - l.at(x, z).0).abs() < 0.05).map(|o| -o.at(x, z).1).fold(-l.at(x, z).1, f32::max);
    let worn = |(x, z): (f32, f32)| if caves::holds(x, z) { STONE } else if l.is_brow() { 0.0 } else { smooth(0.30, 1.30, level_with(x, z)) };
    let mut put = |corners: &[(V, V, f32)]| corners.iter().for_each(|&(at, normal, worn)| shelf(m, at, normal, worn));
    let root = |x: f32, z: f32| if l.is_brow() { west::root(x, z) } else { 0.0 };
    // A brow is thin at its rim: he hangs right under it.
    let deep = |(x, z): (f32, f32)| (0.75 + 0.8 * noise(x * 0.9 + 2.0, z * 0.9)) * if l.is_brow() { 0.68 } else { 1.0 } + root(x, z);
    for i in 0..pieces.rows {
        for j in (0..pieces.across).filter(|&j| pieces.there(i, j)) {
            let corner = |di: i32, dj: i32| pieces.corner(i + di, j + dj);
            let level = |p: (f32, f32)| (V::new(p.0, top(p) - 0.012, p.1), up, worn(p));
            let [a, b, c, d] = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            put(&[a, c, b].map(level));
            put(&[a, d, c].map(level));
            // Down from every side without a neighbour
            let middle = ((a.0 + c.0) * 0.5, (a.1 + c.1) * 0.5);
            for (p, q, di, dj) in [(a, b, 0, -1), (b, c, 1, 0), (c, d, 0, 1), (d, a, -1, 0)] {
                if pieces.there(i + di, j + dj) || (p.0 - q.0).hypot(p.1 - q.1) < 1e-3 {
                    continue;
                }
                let edge = V::new(q.1 - p.1, 0.0, p.0 - q.0).normalize();
                let away = V::new((p.0 + q.0) * 0.5 - middle.0, 0.0, (p.1 + q.1) * 0.5 - middle.1);
                let out = if edge.dot(away) < 0.0 { edge * -1.0 } else { edge };
                // Round the ragged edge of a brow each corner has one way out, so that its sides meet there.
                let outwards = |p: (f32, f32)| {
                    let u = project(l.a, l.b, p.0, p.1).0;
                    let from = V::new(p.0 - l.a.0 - (l.b.0 - l.a.0) * u, 0.0, p.1 - l.a.1 - (l.b.1 - l.a.1) * u);
                    if l.is_brow() && from.length() > 0.1 { from.normalize() } else { out }
                };
                let row = |p: (f32, f32), forth: f32, down: f32, lift: f32| { let out = outwards(p); (V::new(p.0, top(p) - 0.012 - down, p.1) + out * forth, (out + up * lift).normalize(), if caves::holds(p.0, p.1) { STONE } else { 0.0 }) };
                let rows = [[level(p), level(q)], [row(p, 0.08, 0.16, 0.5), row(q, 0.08, 0.16, 0.5)], [row(p, -0.25, deep(p), -0.25), row(q, -0.25, deep(q), -0.25)]];
                for pair in rows.windows(2) {
                    let [[a, b], [d, c]] = [pair[0], pair[1]];
                    put(&[a, b, c, a, c, d]);
                }
            }
        }
    }
}

/// What is left of the roof of the cave: a ledge that hangs out of its wall, with a broken edge.
fn eaves(m: &mut Triangles, cave: usize) {
    let edge = caves::eaves(cave);
    // From inside the wall over its top, round its edge and back underneath
    let rows = |&(x, z, under, thick): &(f32, f32, f32, f32)| {
        let rough = |k: f32| 0.22 * (noise(x * 2.1 + k * 5.0, k * 3.0) - 0.5);
        [
            V::new(x, under + thick + 1.6, z - 5.0), V::new(x, under + thick + 0.35 + rough(1.0), z - 2.0), V::new(x, under + thick + rough(2.0), z - 0.45),
            V::new(x, under + 0.55 * thick, z + 0.05 + rough(3.0)), V::new(x, under + 0.10, z - 0.08 + rough(4.0)), V::new(x, under, z - 0.5), V::new(x, under + 0.10, z - 5.0),
        ]
    };
    for pair in edge.windows(2) {
        let (a, b) = (rows(&pair[0]), rows(&pair[1]));
        for k in 0..a.len() - 1 {
            for [p, q, r] in [[a[k], a[k + 1], b[k + 1]], [a[k], b[k + 1], b[k]]] {
                // Outwards: up on its top, towards the camera at its edge, down underneath. It is worn round and has no facets.
                let out = [V::new(0.0, 1.0, 0.0), V::new(0.0, 1.0, 0.2), V::new(0.0, 0.6, 1.0), V::new(0.0, 0.0, 1.0), V::new(0.0, -1.0, 0.3), V::new(0.0, -1.0, 0.0)][k];
                [p, q, r].into_iter().for_each(|at| rock(m, at, (out + V::new(0.5 * (noise(at.x * 0.9, at.z) - 0.5), 0.0, 0.0)).normalize(), STONE));
            }
        }
    }
}

/// How wide the rock beside a waterfall is.
const CHEEK: f32 = 0.9;

/// The rock a waterfall comes over: a wall behind the water from its foot to its bed, and on both sides a pillar that reaches
/// forward beyond the water and holds it.
fn chute(m: &mut Triangles, f: &Face) {
    let (side, reach) = (f.along(), f.half + CHEEK);
    let rough = |across: f32, up: f32| noise(across * 1.1 + f.foot.0, up * 0.55 + f.foot.1);
    // From behind one pillar round the front to behind the other: `(across, into)`, and `0..=1` how much of it is pillar
    let steps = (2.0 * reach / 0.42).ceil() as usize;
    let mut plan: Vec<(f32, f32, f32)> = vec![(-reach, LIP + 1.2, 1.0), (-reach, LIP, 1.0), (-reach, 2.0, 1.0)];
    plan.extend((0..=steps).map(|k| {
        let across = -reach + 2.0 * reach * k as f32 / steps as f32;
        let pillar = smooth(f.half - 0.10, f.half + 0.22, across.abs()) ;
        let round = smooth(reach - 0.35, reach, across.abs());
        (across, BROW + (1.02 - BROW) * pillar + 0.45 * round, pillar)
    }));
    plan.extend([(reach, 2.0, 1.0), (reach, LIP, 1.0), (reach, LIP + 1.2, 1.0)]);
    let rows = (f.high() / 0.8).ceil() as usize + 1;
    let crest = |pillar: f32, into: f32| f.high() - BED + (BED + 0.02 + 0.20 * smooth(LIP, 1.4, into)) * pillar;
    let point = |&(across, into, pillar): &(f32, f32, f32), j: usize| {
        let u = j as f32 / rows as f32;
        let up = -0.9 + (crest(pillar, into) + 0.9) * u;
        // It is broken only backwards behind the water, and a little to all sides elsewhere.
        let back = into + 0.30 * rough(across, up) - 0.22 * pillar * rough(across + 9.0, up);
        let out = across + 0.18 * pillar * across.signum() * (rough(into + 3.0, up) - 0.5);
        V::new(f.foot.0 + f.into.0 * back + side.0 * out, f.foot.2 + up, f.foot.1 + f.into.1 * back + side.1 * out)
    };
    let mut put = |corners: [V; 3]| {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize();
        let normal = if normal.y < -0.2 { normal * -1.0 } else { normal };
        corners.iter().for_each(|&at| rock(m, at, normal, 0.0));
    };
    for pair in plan.windows(2) {
        for j in 0..rows {
            let [a, b, c, d] = [point(&pair[0], j), point(&pair[1], j), point(&pair[1], j + 1), point(&pair[0], j + 1)];
            put([a, b, c]);
            put([a, c, d]);
        }
        // Its top, back to where the ground takes over
        let back = |p: &(f32, f32, f32)| {
            let into = LIP + 1.2;
            V::new(f.foot.0 + f.into.0 * into + side.0 * p.0, f.foot.2 + f.high() - BED + (BED - 0.02) * p.2, f.foot.1 + f.into.1 * into + side.1 * p.0)
        };
        let [a, b, c, d] = [point(&pair[0], rows), point(&pair[1], rows), back(&pair[1]), back(&pair[0])];
        put([a, b, c]);
        put([a, c, d]);
    }
}

/// Cut stone, evenly painted: the slabs carry their colour themselves.
const CUT: f32 = -0.54;

/// A cut stone with a level top and worn edges. `outline` runs round it, `tall` is how much of it can be seen, `mossy` how much
/// of it moss has taken: from its joints inwards.
fn block(m: &mut Triangles, outline: &[V], tall: f32, worn: f32, colour: Color, mossy: f32) {
    let n = outline.len();
    let middle = outline.iter().fold(V::default(), |sum, p| sum + *p) * (1.0 / n as f32);
    let up = V::new(0.0, 1.0, 0.0);
    let paint = |p: V, light: f32, share: f32| {
        // Broad strokes of a lighter and a darker tone, and green where moss sits
        let tone = light * (0.93 + 0.14 * noise(p.x * 1.3 + 3.0, p.z * 1.3) + 0.05 * noise(p.x * 4.1, p.z * 4.1 + 7.0));
        let green = (smooth(0.52, 0.80, noise(p.x * 0.75 + 11.0, p.z * 0.75 - 4.0)) * mossy * share).clamp(0.0, 1.0);
        let mix = |stone: u8, moss: f32| ((stone as f32 * (1.0 - green) + moss * green) * tone).clamp(0.0, 255.0) as u8;
        Color::new(mix(colour.r, 128.0), mix(colour.g, 158.0), mix(colour.b, 74.0), 255)
    };
    // From the middle of its top outwards, over the worn edge and down
    let rows: Vec<Vec<(V, V, f32, Color)>> = [(0.42, 0.0, 1.0, 1.0, 1.0, 0.15), (0.80, 0.0, 1.0, 1.0, 1.0, 0.55), (1.0, 0.0, 0.92, 1.0, 1.05, 1.0), (2.0, 0.42, 0.75, 0.98, 1.10, 1.0), (3.0, 1.5, 0.12, 0.80, 0.94, 0.8), (3.0, 99.0, 0.0, 0.30, 0.80, 0.6)]
        .map(|(ring, down, lift, light, tone, share)| {
            outline
                .iter()
                .map(|p| {
                    let out = (V::new(p.x - middle.x, 0.0, p.z - middle.z)).normalize();
                    let inset = |k: f32| *p - out * (worn * k);
                    let at = match ring {
                        r if r < 1.0 => middle + (inset(1.8) - middle) * r,
                        1.0 => inset(1.8),
                        2.0 => inset(0.55),
                        _ => *p,
                    } - up * if down > 9.0 { tall } else { worn * down };
                    (at, (out * (1.0 - lift) + up * lift).normalize(), light, paint(at, tone, share))
                })
                .collect()
        })
        .into();
    let heart = (middle, up, 1.0, paint(middle, 1.0, 0.1));
    let mut put = |corners: &[(V, V, f32, Color)]| corners.iter().for_each(|&(at, normal, light, colour)| m.lit(at, normal, colour, [light, CUT]));
    for k in 0..n {
        let q = (k + 1) % n;
        put(&[heart, rows[0][q], rows[0][k]]);
        for pair in rows.windows(2) {
            let [a, b, c, d] = [pair[0][k], pair[0][q], pair[1][q], pair[1][k]];
            put(&[a, b, c, a, c, d]);
        }
    }
}

/// A value for the stone `n`, always the same, `0..1`.
fn chance(n: usize, salt: f32) -> f32 {
    ((n as f32 * 12.9898 + salt * 78.233).sin() * 43758.547).fract().abs()
}

/// A sector of a ring: from `r0` to `r1`, round `turn` by half an angle of `half`.
fn sector((r0, r1): (f32, f32), turn: f32, half: f32, gap: f32, y: f32) -> Vec<V> {
    let on = |r: f32, a: f32| V::new(ALTAR.0 + a.cos() * r, y, ALTAR.1 + a.sin() * r);
    let steps = ((half * r1) / 0.45).ceil().max(1.0) as i32;
    let arc = |r: f32, way: f32| {
        let wide = half - gap / r.max(0.3);
        (-steps..=steps).map(move |k| on(r, turn + way * wide * k as f32 / steps as f32))
    };
    arc(r1 - gap, 1.0).chain(arc(r0 + gap, -1.0)).collect()
}

/// Low stones close the ring of bells wherever no road comes in. The court itself has no floor of stone: there lies the mist.
fn curb_stones(m: &mut Triangles) {
    let tone = |n: usize| {
        let light = 0.93 + 0.14 * chance(n, 1.0);
        let warm = 0.97 + 0.06 * chance(n, 2.0);
        let paint = |v: f32| (v * light).clamp(0.0, 255.0) as u8;
        Color::new(paint(208.0 * warm), paint(200.0), paint(176.0 / warm), 255)
    };
    // Each stone keeps the look its number gives it.
    let mut n = 105;
    for &(from, to) in &super::super::gorge_scene::rim_gaps() {
        let count = (((to - from) * RING / 0.85).round() as usize).max(1);
        let half = (to - from) / count as f32 * 0.5;
        for k in 0..count {
            let y = ALTAR.2 + 0.26 + 0.10 * chance(n, 6.0);
            block(m, &sector((RING - 0.30, RING + 0.30 + 0.06 * chance(n, 7.0)), from + (2 * k + 1) as f32 * half, half, 0.03, y), 0.6, 0.08, tone(n), 1.0);
            n += 1;
        }
    }
}

impl Garden {
    /// All that can be worked out for the gorge before there is a window.
    pub fn preload_gorge() -> PreloadedGarden {
        land();
        let (textures, terrain_means): (Pictures, _) = TerrainTextures::decode();
        PreloadedGarden {
            plan: PLAN,
            far_tiles: Default::default(),
            prop_tiles: Default::default(),
            textures,
            terrain_means,
            meadow: Meadow::preload_cpu(),
            use_tripo_props: true,
        }
    }
}

/// The course of the water over the rock `f`, from its spring to its pool, as `wpe::Stream` has it: `(into, up)` from the foot, and
/// how wide it is as a share of its full width. It runs down its bed to the brow and before the wall all the way down.
pub fn course(f: &Face) -> Vec<(f32, f32, f32)> {
    const HEAD: f32 = 1.4;
    let edge = f.high() - 0.10;
    let begins = SPRING - 0.25;
    let mut way: Vec<(f32, f32, f32)> = [0.0_f32, 0.05, 0.2, 0.5, 1.0]
        .iter()
        .map(|u| {
            let into = begins + (BROW - begins) * u;
            // It wells up with a round head.
            let head = (1.0 - (1.0 - ((begins - into) / HEAD).min(1.0)).powi(2)).sqrt();
            (into, edge + Stream::GRADE * (into - BROW), 0.88 * head)
        })
        .collect();
    let floor = 0.2 - SUNK;
    let rows = (f.high() / 0.8).ceil() as usize;
    let steps = [0.02, 0.06, 0.14, 0.3].into_iter().chain((1..=rows).map(|k| 0.3 + (edge - floor + 0.12 - 0.3) * k as f32 / rows as f32));
    // Before the edge it has already gone over the roughest of the brow. Its sides end inside the pillars.
    way.extend(steps.map(|down| (BROW - FALL_GAP - Stream::out(down), edge - down, (0.92 + 0.3 * down).min(1.03))));
    way
}

/// Where foam lies on the pool under it: the middle, and how far it reaches along the water and out from it.
pub fn froth(f: &Face) -> [(V, f32, f32); 3] {
    let y = if is_upper(f) { f.foot.2 + 0.05 } else { f.foot.2 + 0.2 - SUNK + 0.035 };
    [(0.0, 0.95, f.half * 0.95, 0.95), (-0.5, 1.10, f.half * 0.55, 0.65), (0.5, 1.05, f.half * 0.55, 0.70)].map(|(side, into, long, deep)| {
        let (a, b) = f.along();
        (V::new(f.foot.0 + f.into.0 * into + a * side * f.half, y, f.foot.1 + f.into.1 * into + b * side * f.half), long, deep)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wpe::{breaks_through, ROAD_GAP, ROAD_GRADE, WATER_GAP};

    fn spot(f: &Face, across: f32, into: f32) -> (f32, f32) {
        (f.foot.0 + f.into.0 * into + f.along().0 * across, f.foot.1 + f.into.1 * into + f.along().1 * across)
    }

    /// Water and rock never run through each other: on its whole way the water of every fall lies free over the ground,
    /// before the wall and beside every road.
    #[test]
    fn no_rock_comes_through_a_waterfall() {
        let mut slabs = Triangles::default();
        gorge().layers.iter().filter(|l| l.mover.is_none() && (l.unlock == 0 || is_shortcut(l))).for_each(|l| slab(&mut slabs, l));
        let stones: Vec<[V; 3]> = slabs.points().chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        for (n, f) in faces().iter().enumerate() {
            let way = course(f);
            for (k, &(into, up, wide)) in way.iter().enumerate().filter(|(k, _)| k + 1 < way.len()) {
                assert!(up < way[k.saturating_sub(1)].1 + 1e-4, "fall {n}: water never climbs");
                for step in -6..=6 {
                    let across = f.half * wide.min(0.97) * step as f32 / 6.0;
                    let (x, z) = spot(f, across, into);
                    let y = f.foot.2 + up;
                    let gap = if into < BROW { FALL_GAP } else { WATER_GAP };
                    assert_eq!(breaks_through([(x, y, z)], gap, ground), None, "fall {n}: ground at {}, {across:.1} across, {into:.1} in", ground(x, z));
                    let through = stones.iter().find(|[a, b, c]| {
                        let area = |p: &V, q: &V| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
                        let sides = [area(a, b), area(b, c), area(c, a)];
                        let inside = sides.iter().map(|s| s.abs()).sum::<f32>() > 1e-4 && (sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0));
                        inside && (a.y.min(b.y).min(c.y) - gap..a.y.max(b.y).max(c.y) + gap).contains(&y)
                    });
                    assert!(through.is_none(), "fall {n}: a road cuts the water at {y}, {across:.1} across, {into:.1} in: {through:?}");
                }
            }
        }
    }

    /// The rock of a fall itself: nothing of it reaches forward into the water that comes down before it.
    #[test]
    fn the_wall_stays_behind_its_water() {
        for (n, f) in faces().iter().enumerate() {
            let mut rock = Triangles::default();
            chute(&mut rock, f);
            let way = course(f);
            for p in rock.points() {
                let (dx, dz) = (p.x - f.foot.0, p.z - f.foot.1);
                let (into, across, up) = (dx * f.into.0 + dz * f.into.1, dx * f.along().0 + dz * f.along().1, p.y - f.foot.2);
                if across.abs() > f.half - 0.15 {
                    continue; // the pillars, which hold its sides
                }
                let water = way.windows(2).filter(|w| w[0].0 < BROW).find(|w| (w[1].1..=w[0].1).contains(&up)).map(|w| w[0].0.max(w[1].0));
                assert!(water.is_none_or(|w| into > w + WATER_GAP), "fall {n}: rock at {into:.2} and water at {water:?}, {up:.1} up, {across:.1} across");
            }
        }
    }

    /// What one sees of a road is what he walks on, and no road is steeper than earth can lie.
    #[test]
    fn roads_lie_as_earth_can() {
        let mut off = Vec::new();
        for l in roads().iter().filter(|l| l.a != l.b) {
            let (dx, dz) = (l.b.0 - l.a.0, l.b.1 - l.a.1);
            let grade = (l.b.2 - l.a.2).abs() / dx.hypot(dz);
            assert!(grade <= ROAD_GRADE, "{:?} to {:?} rises by {grade}", l.a, l.b);
            for k in 1..8 {
                let (x, z) = (l.a.0 + dx * k as f32 / 8.0, l.a.1 + dz * k as f32 / 8.0);
                let y = l.at(x, z).0;
                let (floor, _) = gorge().support_below(x, z, y + 0.1, 0);
                // Water lies in beds, and what leads over others is a slab.
                let wet = pools().iter().any(|p| p.at(x, z).1 < 0.9) || channel(x, z).is_some();
                let paved = (x - ALTAR.0).hypot(z - ALTAR.1) < RING;
                // Beside a step from one road onto the other the lattice slants from the lower to the upper.
                let step = (0..8).map(|k| (k as f32 * TAU / 8.0).sin_cos()).any(|(s, c)| {
                    let (there, _) = gorge().support_below(x + c * CHUNK_STEP, z + s * CHUNK_STEP, y + 0.1, 0);
                    (there - floor).abs() > ROAD_GRADE * CHUNK_STEP + 0.05
                });
                // On the pan of a scale he stands higher than the road.
                let pan = gorge().mover_under(x, z, floor).is_some();
                if !wet && !paved && !step && !pan && !hangs_at(l, x, z) && (ground(x, z) - floor).abs() > ROAD_GAP {
                    off.push((x, z, floor, ground(x, z)));
                }
            }
        }
        assert!(off.is_empty(), "{} places, such as {:?}", off.len(), &off[..off.len().min(12)]);
    }

    /// Every pool lies in a bed: all round it the ground stands higher than the water, so that the sheet never ends in the air.
    #[test]
    fn every_shore_is_ground() {
        for (n, pool) in pools().iter().enumerate() {
            let mut open = Vec::new();
            for &(a, b, half) in &pool.pieces {
                for k in 0..48 {
                    let (s, c) = (k as f32 * TAU / 48.0).sin_cos();
                    for (x, z, _) in [a, b] {
                        let (x, z) = (x + c * (half + 0.95), z + s * (half + 0.95));
                        let (level, out) = pool.at(x, z);
                        // Where a cane goes through the shore, the cane holds the water.
                        let opens = ditch(x, z).is_some_and(|d| d.0 < 1.75);
                        if (0.85..1.1).contains(&out) && !opens && ground(x, z) < level + SHORE {
                            open.push((x, z, level, ground(x, z)));
                        }
                    }
                }
            }
            assert!(open.is_empty(), "pool {n} runs out at {open:?}");
        }
    }

    /// Foam floats on the water and on nothing else.
    #[test]
    fn foam_stays_on_its_pool() {
        for (n, f) in faces().iter().enumerate() {
            for (at, long, deep) in froth(f) {
                for k in 0..24 {
                    let (s, c) = (k as f32 * TAU / 24.0).sin_cos();
                    let (a, b) = f.along();
                    let (x, z) = (at.x + (a * c * long + f.into.0 * s * deep) * 0.85, at.z + (b * c * long + f.into.1 * s * deep) * 0.85);
                    let into = (x - f.foot.0) * f.into.0 + (z - f.foot.1) * f.into.1;
                    // What reaches behind the wall is hidden by it. Where the ground is higher, the ground hides it.
                    assert!(into > BROW || pools().iter().any(|p| p.at(x, z).1 < 0.6) || is_upper(f) && channel(x, z).is_some_and(|c| c.0 < 1.0), "fall {n}: foam at ({x:.1}, {z:.1})");
                }
            }
        }
    }

    /// He walks on what one sees: under every road on the ground the lattice lies at the height of the road.
    #[test]
    fn the_ground_lies_under_his_feet() {
        let mut far = Vec::new();
        for l in roads() {
            for k in 0..=8 {
                let u = k as f32 / 8.0;
                let (x, z) = (l.a.0 + (l.b.0 - l.a.0) * u, l.a.1 + (l.b.1 - l.a.1) * u);
                let (floor, _) = gorge().support_below(x, z, l.at(x, z).0 + 0.1, 0);
                let (low, _) = raw(x, z);
                if low > floor + 0.35 {
                    far.push((x, z, floor, low));
                }
            }
        }
        assert!(far.is_empty(), "the ground swallows him: {far:?}");
    }

    /// The altar is open to the camera from everywhere in it.
    #[test]
    fn nothing_grows_up_before_the_altar() {
        for k in 0..64 {
            let (a, r) = (k as f32 * 2.4, 8.0 * (k as f32 / 64.0).sqrt());
            let (x, z) = (ALTAR.0 + a.cos() * r, ALTAR.1 + a.sin() * r);
            let eye = V::new(x, ALTAR.2 + 0.36, z);
            assert!(!hides(eye, eye + V::new(4.4, 10.6, 13.5) * 1.8), "({x:.1}, {z:.1})");
        }
    }
}
