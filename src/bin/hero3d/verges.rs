//! What stands beside the lanes: here a few boulders, there a fallen trunk, a stump, ferns, the corner of an
//! old wall, a crooked tree. Trodden earth, tall grass and banks already mark the way, so nothing has to line
//! it like a fence: the pieces keep uneven distances, differ from their neighbours and never hide a lane.
use super::{
    valley_paths::{Verge, BOULDER_RUN},
    WorldSpec, BIOME_MIST_FOREST_MAX_Y, BIOME_SNOW_START_Y, CAMERA_SIDE, SIGHT_RISE,
};
use crate::{scene::Rng, scenery::{in_citadel_wall, STAGE_AT}};
use std::f32::consts::TAU;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VergeKind {
    /// A boulder sunk into the turf with smaller ones round its foot.
    Rocks,
    /// Fallen trunk.
    Log,
    /// Stump with its roots and a few toadstools.
    Stump,
    /// Arching fronds and a few flowers.
    Ferns,
    /// Two or three shrubs of different size grown into each other.
    Thicket,
    /// Corner of an old dry-stone wall and the blocks that fell off it.
    Ruin,
    /// Weathered standing stones, no two upright.
    Stones,
    /// Reeds and bulrushes on a shore.
    Reeds,
    /// Crooked old tree, half bare.
    Tree,
    /// `Rocks` above the snow line: one boulder in a drift.
    Snowed,
}
use VergeKind::*;

pub const KINDS: [VergeKind; 10] = [Rocks, Log, Stump, Ferns, Thicket, Ruin, Stones, Reeds, Tree, Snowed];

impl VergeKind {
    /// Radius of the ground it takes up, its height, and the least height at which it is worth planting.
    fn sizes(self) -> (Range<f32>, Range<f32>, f32) {
        match self {
            Rocks | Snowed => (0.75..1.45, 0.60..1.25, 0.40),
            Log => (1.10..1.90, 0.36..0.60, 0.32),
            Stump => (0.55..0.80, 0.40..0.66, 0.34),
            Ferns => (0.60..1.00, 0.48..0.78, 0.36),
            Thicket => (0.80..1.35, 0.80..1.40, 0.58),
            Ruin => (1.15..1.90, 0.80..1.70, 0.50),
            Stones => (0.60..0.95, 0.90..1.55, 0.62),
            Reeds => (0.50..0.90, 1.25..1.90, 0.90),
            Tree => (1.00..1.25, 3.00..3.90, 2.90),
        }
    }

    /// Metres the ground may rise per metre under it.
    fn steepest(self) -> f32 {
        match self {
            Reeds => 1.40,
            Rocks | Ferns | Snowed => 1.15,
            Thicket => 0.95,
            Tree => 0.70,
            Log | Stones => 0.55,
            Ruin | Stump => 0.40,
        }
    }

    /// How often it is chosen beside a lane that lies at height `y`. Reeds have their own places, see `shores`, and
    /// what is snowed in was chosen as something else.
    fn share(self, verge: Verge, y: f32) -> f32 {
        if y > BIOME_SNOW_START_Y - 6.0 {
            return if self == Rocks { 1.0 } else { 0.0 };
        }
        if y > BIOME_MIST_FOREST_MAX_Y {
            return match self {
                Rocks => 3.0,
                Log | Stump | Stones => 0.8,
                _ => 0.0,
            };
        }
        let old = verge == Verge::Ruins;
        match self {
            Rocks => 2.4,
            Log => 1.7,
            Stump => 1.4,
            Ferns => 2.4,
            Thicket => 1.5,
            Ruin if old => 2.6,
            Ruin => 0.0,
            Stones => if old { 1.8 } else { 0.4 },
            Reeds | Snowed => 0.0,
            Tree => 1.6,
        }
    }
}

/// One round part of a piece: where it stands, its radius and its height.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct VergePiece {
    pub kind: VergeKind,
    pub x: f32,
    pub z: f32,
    /// Heading of its long side.
    pub yaw: f32,
    /// Everything of it that touches the ground lies within this distance.
    pub reach: f32,
    pub height: f32,
    pub seed: u32,
}

impl VergePiece {
    /// Point of the ground `along` its long side and `across` it.
    pub fn at(&self, along: f32, across: f32) -> (f32, f32) {
        let (s, c) = self.yaw.sin_cos();
        (self.x + c * along - s * across, self.z + s * along + c * across)
    }

    /// Corner of a `Ruin`, then the far end of its long and its short arm, all as `at` takes them.
    pub fn arms(&self) -> [(f32, f32); 3] {
        let flip = if self.seed & 1 == 0 { 1.0 } else { -1.0 };
        let corner = (-0.62 * self.reach * flip, 0.38 * self.reach);
        [corner, (0.86 * self.reach * flip, corner.1), (corner.0, corner.1 - 1.05 * self.reach)]
    }

    /// Its solid parts, the main one first. Hero slides along them; ferns and reeds he brushes through.
    pub fn parts(&self) -> Vec<Part> {
        let mut rng = Rng(self.seed);
        let part = |along: f32, across: f32, r: f32, h: f32| {
            let (x, z) = self.at(along, across);
            Part { x, z, r, h }
        };
        let (reach, height) = (self.reach, self.height);
        match self.kind {
            Snowed => vec![part(0.0, 0.0, reach * rng.range(0.52, 0.64), height)],
            Rocks => {
                let big = reach * rng.range(0.52, 0.64);
                let mut parts = vec![part(0.0, 0.0, big, height)];
                let (small, turn) = (2 + (rng.next() * 3.0) as usize, rng.range(0.0, TAU));
                for k in 0..small {
                    let r = reach * rng.range(0.15, 0.30);
                    let (s, c) = (turn + k as f32 * rng.range(1.3, 2.3)).sin_cos();
                    let away = (big + r * rng.range(0.50, 1.6)).min(reach - r * 0.3);
                    parts.push(part(c * away, s * away, r, (r * rng.range(0.9, 1.5)).min(height * 0.7)));
                }
                parts
            }
            Log => [0.0, -0.80, -0.40, 0.40, 0.80].map(|u| part(u * reach, 0.0, height * 0.52, height)).to_vec(),
            Stump => vec![part(0.0, 0.0, reach * 0.60, height)],
            // Three bushes in a row, the middle one the tallest
            Thicket => [(0.0, 0.58, 1.0), (-0.52, 0.45, 0.92), (0.52, 0.45, 0.92)].map(|(u, r, h)| part(u * reach, 0.0, r * reach, h * height)).to_vec(),
            Ruin => {
                let [corner, long, short] = self.arms();
                let mut parts = Vec::new();
                for (end, first) in [(long, 0), (short, 1)] {
                    let (du, dv) = (end.0 - corner.0, end.1 - corner.1);
                    let steps = (du.hypot(dv) / 0.52).round().max(1.0);
                    for k in first..=steps as usize {
                        let t = k as f32 / steps;
                        parts.push(part(corner.0 + du * t, corner.1 + dv * t, 0.29, self.wall_height(t)));
                    }
                }
                parts
            }
            Stones => {
                let mut parts = vec![part(0.0, 0.0, rng.range(0.27, 0.34), height)];
                let turn = rng.range(0.0, TAU);
                for k in 0..1 + (rng.next() * 2.0) as usize {
                    let r = rng.range(0.17, 0.25);
                    let (s, c) = (turn + k as f32 * rng.range(1.6, 2.8)).sin_cos();
                    let away = (reach - r) * rng.range(0.85, 1.0);
                    parts.push(part(c * away, s * away, r, height * rng.range(0.32, 0.62)));
                }
                parts
            }
            Tree => vec![part(0.0, 0.0, 0.34, height)],
            Ferns | Reeds => Vec::new(),
        }
    }

    /// How high the wall of a `Ruin` still stands `t` of the way from its corner to the end of an arm.
    pub fn wall_height(&self, t: f32) -> f32 {
        self.height * (1.0 - 0.80 * t.clamp(0.0, 1.0).powf(1.3))
    }

    /// How long blades of grass may grow at `(x, z)` without swallowing it: none under it, short before it.
    pub fn trims(&self, x: f32, z: f32) -> f32 {
        let away = (x - self.x).hypot(z - self.z);
        let foot = self.reach * if self.kind == Tree { 0.42 } else { 0.72 };
        let least = (self.height * 0.34).clamp(0.16, 0.34);
        least + 1.1 * (away - foot - 0.15).max(0.0)
    }
}

/// Lets nothing grow over what Hero has to find, step on or roll: `(x, z, radius)`.
pub fn landmarks(ws: &WorldSpec) -> Vec<(f32, f32, f32)> {
    let mut open = Vec::with_capacity(220);
    open.extend(ws.mushrooms.iter().map(|m| (m.x, m.z, 1.4)));
    open.extend(ws.sprites.iter().map(|s| (s.x, s.z, 1.2)));
    open.extend(ws.lanterns.iter().map(|l| (l.x, l.z, 1.5)));
    open.extend(ws.burr_buds.iter().map(|b| (b.x, b.z, 1.2)));
    open.extend(ws.rock_screens.iter().map(|s| (s.x, s.z, s.r * 0.9)));
    open.push((ws.west_ring_start.0, ws.west_ring_start.2, 1.4));
    open.extend(ws.west_rings.iter().map(|r| (r.0, r.2, 1.2)));
    open.push((146.2, -8.75, 2.4));
    open.push((157.3, -7.6, 2.4));
    for &(wx, wz) in &[(143.75, -0.1), (145.05, -3.9), (148.7, -6.15), (153.2, -6.25), (155.3, 3.5)] {
        open.push((wx, wz, 2.4));
    }
    open.extend(ws.nw_music_pads.iter().map(|p| (p.0, p.1, 1.3)));
    open.extend(ws.nw_chime_pos.iter().map(|c| (c.0, c.1, 1.6)));
    open.extend(ws.east_shortcut_logs.iter().map(|l| (l.0, l.2, 2.6)));
    open.extend(ws.east_wind_shelters.iter().map(|w| (w.0, w.2, 1.8)));
    open.extend(ws.east_fragile_pillars.iter().map(|p| (p.0, p.2, 1.4)));
    open.extend(ws.east_smash_piles.iter().map(|p| (p.x, p.z, 1.8)));
    open.extend(ws.east_stone_gates.iter().map(|g| (g.x, g.z, 4.7)));
    open.extend(ws.wind_toads.iter().map(|t| (t.x, t.z, 1.9)));
    open.extend(ws.pinecones.iter().map(|p| (p.start.0, p.start.2, 1.6)));
    open.extend(ws.pinecones.iter().map(|p| (p.end.0, p.end.2, 1.6)));
    let arch = (ws.lanterns[4].x, ws.lanterns[4].z - 3.4);
    for (at, r) in [
        (ws.nw_cracked_wall_pos, 2.2),
        (ws.west_bramble_pos, 2.2),
        (ws.west_wedge_pos, 2.2),
        (ws.west_wheel_debris_pos, 1.6),
        (ws.west_sluice_pos, 1.6),
        (ws.west_waterwheel_pos, 2.4),
        (STAGE_AT, 2.3),
        (ws.nw_sluice_pos, 2.8),
        (ws.nw_cage_pos, 2.2),
        (ws.nw_dry_basin_pos, 2.6),
        (ws.east_wedge_pos, 2.4),
        ((ws.east_bud_basin.0, ws.east_bud_basin.2), 2.5),
        (arch, 2.8),
    ] {
        open.push((at.0, at.1, r));
    }
    // Keep the East L02 boulder bowling slope clear of stray verges.
    {
        let (a, b) = (ws.east_boulder_lane[0], ws.east_boulder_lane[1]);
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let steps = (dx.hypot(dz) / 1.5).ceil() as usize;
        open.extend((0..=steps).map(|k| k as f32 / steps as f32).map(|t| (a.0 + dx * t, a.1 + dz * t, 1.9)));
    }
    // Whoever runs over a log that was kicked down lands beyond its far end.
    for (i, log) in ws.east_shortcut_logs.iter().enumerate() {
        let uid = match i {
            0 => 1,
            1 => 2,
            _ => 6,
        };
        for bridge in ws.platforms.iter().filter(|p| p.unlock_id == uid) {
            let (dx, dz) = (bridge.x - log.0, bridge.z - log.2);
            let landing = 1.0 + (bridge.rx + 1.6) / dx.hypot(dz);
            open.push((log.0 + dx * landing, log.2 + dz * landing, 2.4));
        }
    }
    for leg in BOULDER_RUN.windows(2) {
        let (dx, dz) = (leg[1].0 - leg[0].0, leg[1].1 - leg[0].1);
        let steps = (dx.hypot(dz) / 1.5).ceil() as usize;
        open.extend((0..=steps).map(|k| k as f32 / steps as f32).map(|t| (leg[0].0 + dx * t, leg[0].1 + dz * t, 1.8)));
    }
    open
}

/// A point on the edge of a lane or room and the way out of it.
#[derive(Clone, Copy)]
struct Edge {
    x: f32,
    z: f32,
    out: (f32, f32),
    verge: Verge,
}

/// Metres between two points of an edge.
const PITCH: f32 = 0.5;

/// Both edges of every lane and the rim of every room that anything may stand beside.
fn edges(ws: &WorldSpec) -> Vec<Vec<Edge>> {
    let mut lines: Vec<Vec<Edge>> = Vec::new();
    let mut lane = 0;
    while lane < ws.trails.len() {
        // The segments of one lane follow each other in the list.
        let same = |a: usize| {
            let (a, b) = (&ws.trails[a], &ws.trails[a + 1]);
            (a.bx, a.bz) == (b.ax, b.az) && a.verge == b.verge && b.length_2d() > 0.1
        };
        let mut end = lane + 1;
        while end < ws.trails.len() && same(end - 1) {
            end += 1;
        }
        let segments = &ws.trails[lane..end];
        lane = end;
        let verge = segments[0].verge;
        if verge == Verge::Bare || !segments[0].walkable {
            continue;
        }
        if segments[0].length_2d() < 0.1 {
            let (x, z, r) = (segments[0].ax, segments[0].az, segments[0].hw);
            let around = (TAU * r / PITCH) as usize;
            lines.push((0..around).map(|k| {
                let (s, c) = (k as f32 * PITCH / r).sin_cos();
                Edge { x: x + c * r, z: z + s * r, out: (c, s), verge }
            }).collect());
            continue;
        }
        for side in [1.0_f32, -1.0] {
            let mut line = Vec::new();
            for t in segments {
                let len = t.length_2d();
                let (dx, dz) = ((t.bx - t.ax) / len, (t.bz - t.az) / len);
                let out = (-dz * side, dx * side);
                let steps = (len / PITCH) as usize;
                line.extend((0..steps).map(|k| k as f32 * PITCH).map(|s| {
                    Edge { x: t.ax + dx * s + out.0 * t.hw, z: t.az + dz * s + out.1 * t.hw, out, verge }
                }));
            }
            lines.push(line);
        }
    }
    lines
}

/// Dresses every lane of the finished valley.
pub fn plant(ws: &WorldSpec) -> Vec<VergePiece> {
    let mut rng = Rng(0x2f1d_6c35);
    let open = landmarks(ws);
    let mut pieces: Vec<VergePiece> = Vec::with_capacity(700);
    for line in edges(ws) {
        let mut wait = rng.range(0.5, 6.0);
        for edge in line {
            wait -= PITCH;
            if wait > 0.0 {
                continue;
            }
            match sow(ws, &mut rng, &pieces, &open, edge) {
                Some(piece) => {
                    // Now two close together, now a long stretch of nothing but grass
                    let gap = rng.next();
                    wait = piece.reach * 2.0 + 2.2 + 9.0 * gap * gap;
                    pieces.push(piece);
                }
                None => wait = 1.5,
            }
        }
    }
    shores(ws, &mut rng, &mut pieces, &open);
    pieces.retain(|p| !in_citadel_wall(p.x, p.z, p.reach) && !(p.kind == Tree && open.iter().any(|spot| screens(ws, p, *spot))));
    for piece in pieces.iter_mut().filter(|p| p.kind == Rocks) {
        if ws.elevation(piece.x, piece.z) >= BIOME_SNOW_START_Y {
            piece.kind = Snowed;
        }
    }
    pieces
}

/// Reeds stand in the shallows of the creek and the ponds, in clumps with open water between them.
fn shores(ws: &WorldSpec, rng: &mut Rng, pieces: &mut Vec<VergePiece>, open: &[(f32, f32, f32)]) {
    // The sanctuary pool, tier 1, has a rim of stone.
    for water in ws.water_bodies.iter().filter(|w| w.tier > 1) {
        let (long, across) = (water.bx - water.ax, water.bz - water.az);
        let run = if water.is_circle { 0.0 } else { long.hypot(across) };
        let round = (run + water.radius * std::f32::consts::PI) * 2.0;
        let mut at = rng.range(0.0, 3.0);
        while at < round {
            // Out from the middle of the water until its shore, on a ray that wanders all the way round.
            let (s, c) = (at / round * TAU).sin_cos();
            let middle = if water.is_circle { (water.ax, water.az) } else { (water.ax + long * (0.5 + 0.5 * c), water.az + across * (0.5 + 0.5 * c)) };
            let (dx, dz) = if water.is_circle { (c, s) } else { (long / run * c - across / run * s, across / run * c + long / run * s) };
            let (mut near, mut far) = (0.0, water.radius * 1.6);
            for _ in 0..12 {
                let half = (near + far) * 0.5;
                if water.sdf(middle.0 + dx * half, middle.1 + dz * half) < 0.12 { near = half } else { far = half }
            }
            let (reach, height, least) = Reeds.sizes();
            let (reach, height) = (rng.range(reach.start, reach.end), rng.range(height.start, height.end));
            let (x, z) = (middle.0 + dx * far, middle.1 + dz * far);
            let seed = (rng.next() * 16777216.0) as u32 ^ 0x2b6f_1100;
            let mut piece = VergePiece { kind: Reeds, x, z, yaw: rng.range(0.0, TAU), reach, height, seed };
            let crowded = pieces.iter().any(|p| (p.x - x).hypot(p.z - z) < p.reach + reach + 0.4);
            if !crowded && stands(ws, &piece, open) {
                piece.height = height.min(headroom(ws, &piece));
                if piece.height >= least {
                    pieces.push(piece);
                }
            }
            let gap = rng.next();
            at += reach + 0.8 + 6.0 * gap * gap;
        }
    }
}

/// Distance at which two pieces of one kind may be seen together: about a screen.
const APART: f32 = 11.0;

fn sow(ws: &WorldSpec, rng: &mut Rng, pieces: &[VergePiece], open: &[(f32, f32, f32)], edge: Edge) -> Option<VergePiece> {
    let away = |p: &VergePiece, x: f32, z: f32| (p.x - x).hypot(p.z - z);
    let near: Vec<&VergePiece> = pieces.iter().filter(|p| away(p, edge.x, edge.z) < APART + 4.0).collect();
    let lane_y = ws.elevation(edge.x, edge.z);
    let mut shares = KINDS.map(|k| k.share(edge.verge, lane_y));
    for _ in 0..4 {
        let total: f32 = shares.iter().sum();
        if total <= 0.0 {
            return None;
        }
        let mut roll = rng.next() * total;
        let pick = shares.iter().position(|s| { roll -= s; roll < 0.0 }).unwrap_or(0);
        let kind = KINDS[pick];
        shares[pick] = 0.0;
        let (reach, height, least) = kind.sizes();
        let (reach, height) = (rng.range(reach.start, reach.end), rng.range(height.start, height.end));
        let seed = (rng.next() * 16777216.0) as u32 ^ 0x51ab_3c00;
        let lane = edge.out.0.atan2(-edge.out.1);
        let yaw = lane + if matches!(kind, Log | Ruin) { rng.range(-0.55, 0.55) } else { rng.range(0.0, TAU) };
        // Close to the lane first, then on the crest of its bank, then well behind it
        for step in 0..3 {
            let lift = reach * 0.85 + [rng.range(0.0, 0.7), rng.range(0.9, 2.0), rng.range(2.2, 3.8)][step];
            let (x, z) = (edge.x + edge.out.0 * lift, edge.z + edge.out.1 * lift);
            let mut piece = VergePiece { kind, x, z, yaw, reach, height, seed };
            let crowded = |p: &&VergePiece| away(p, x, z) < p.reach + reach + 0.8 || (p.kind == kind && away(p, x, z) < APART);
            if near.iter().any(crowded) || !stands(ws, &piece, open) {
                continue;
            }
            piece.height = height.min(headroom(ws, &piece));
            if piece.height >= least && !hides(ws, &piece) {
                return Some(piece);
            }
        }
    }
    None
}

/// Whether a tree stands between the camera and the place `(x, z, radius)`.
fn screens(ws: &WorldSpec, tree: &VergePiece, (x, z, r): (f32, f32, f32)) -> bool {
    let (dx, dz) = (tree.x - x, tree.z - z);
    let (ahead, aside) = (dx * CAMERA_SIDE.0 + dz * CAMERA_SIDE.1, (dx * CAMERA_SIDE.1 - dz * CAMERA_SIDE.0).abs());
    // How high the line from there to the camera passes over the foot of the tree
    let over = ws.elevation(x, z) + 0.7 + ahead * SIGHT_RISE - ws.elevation(tree.x, tree.z);
    ahead > 0.0 && aside < 0.6 * r + tree.reach && (0.0..tree.height + 0.4).contains(&over)
}

/// Whether the ground is free, dry and even enough for `piece`.
fn stands(ws: &WorldSpec, piece: &VergePiece, open: &[(f32, f32, f32)]) -> bool {
    let (x, z, reach) = (piece.x, piece.z, piece.reach);
    if open.iter().any(|k| (x - k.0).hypot(z - k.1) < k.2 + reach) {
        return false;
    }
    if piece.kind == Reeds {
        let shore = ws.water_bodies.iter().map(|w| w.sdf(x, z)).fold(f32::INFINITY, f32::min);
        if !(-0.25..0.4).contains(&shore) || ws.trails.iter().any(|t| t.walkable && t.edge_dist(x, z) < reach * 0.8) {
            return false;
        }
    } else {
        let clear = |x: f32, z: f32| ws.route_render_clearance(x, z);
        if clear(x, z) < reach * 0.62 || piece.parts().iter().any(|p| clear(p.x, p.z) < p.r + 0.12) {
            return false;
        }
    }
    let ground = ws.elevation(x, z);
    let rim = [(0.8, 0.0), (0.0, 0.8), (-0.8, 0.0), (0.0, -0.8)].map(|(a, b)| {
        let (px, pz) = piece.at(a * reach, b * reach);
        ws.elevation(px, pz)
    });
    let (low, high) = rim.iter().fold((ground, ground), |(low, high), &y| (low.min(y), high.max(y)));
    // A trunk lies on both its ends, not across a ridge or a hollow.
    let hollow = ((rim[0] + rim[2]) * 0.5 - ground).abs();
    let even = high - low <= piece.kind.steepest() * 1.6 * reach && (piece.kind != Log || hollow < 0.22);
    even && (piece.kind == Reeds || takes_root(ws, piece))
}

/// Whether the ground that hides its roots is ground the camera sees.
fn takes_root(ws: &WorldSpec, piece: &VergePiece) -> bool {
    // A stump on a slope is cut level, so its uphill side lies deep.
    let deep = if piece.kind == Stump { 0.45 } else { 0.25 };
    ws.covers_roots(piece.x, piece.z, piece.reach, deep) && piece.parts().iter().all(|p| ws.covers_roots(p.x, p.z, p.r + 0.1, deep))
}

/// How much of a sight line's climb over a lane may be blocked: of Hero, a ball 0.72 m high, a third.
const COVER: f32 = 0.24;

/// How far below a point at `(x, z)` the camera's sight line through it passes over the lanes behind, or
/// rather how high that point may lie at most.
pub fn sight_limit(ws: &WorldSpec, x: f32, z: f32, deep: f32, mut most: f32) -> f32 {
    for step in 1..=18 {
        let back = step as f32 * 0.5;
        let (lx, lz) = (x - CAMERA_SIDE.0 * back, z - CAMERA_SIDE.1 * back);
        if ws.route_render_clearance(lx, lz) < -0.1 && ws.water_at(lx, lz).is_none() {
            most = most.min(COVER + (back - deep) * SIGHT_RISE + ws.elevation(lx, lz));
        }
    }
    most
}

/// How tall `piece` may be before it hides a lane behind it, as the camera looks down.
fn headroom(ws: &WorldSpec, piece: &VergePiece) -> f32 {
    let (wide, deep) = match piece.kind {
        Tree => (1.9, 0.6), // a crown spreads far beyond the trunk
        Ferns => (piece.reach * 0.7, piece.reach * 0.4), // and fronds are highest halfway out
        _ => (piece.reach * 0.7, 0.0),
    };
    let sides = if piece.kind == Tree { &[-1.0, -0.5, 0.0, 0.5, 1.0][..] } else { &[-1.0, 0.0, 1.0] };
    let across = |lateral: f32| (piece.x + CAMERA_SIDE.1 * lateral * wide, piece.z - CAMERA_SIDE.0 * lateral * wide);
    let limit = sides.iter().map(|&s| across(s)).fold(f32::INFINITY, |most, (x, z)| sight_limit(ws, x, z, deep, most));
    limit - ws.elevation(piece.x, piece.z)
}

/// Whether a part that stands higher up a slope than the rest hides a lane.
fn hides(ws: &WorldSpec, piece: &VergePiece) -> bool {
    let parts = piece.parts();
    parts.len() > 1 && parts.iter().any(|p| ws.elevation(p.x, p.z) + p.h > sight_limit(ws, p.x, p.z, 0.0, f32::INFINITY))
}

#[cfg(test)]
mod tests {
    use super::super::world_spec;
    use super::*;

    fn away(p: &VergePiece, x: f32, z: f32) -> f32 {
        (p.x - x).hypot(p.z - z)
    }

    /// The pieces beside each edge in walking order, with the point of the edge each stands at.
    fn beside(line: &[Edge]) -> Vec<(usize, &'static VergePiece)> {
        let near = |e: &Edge, p: &VergePiece| away(p, e.x, e.z) - p.reach < 2.0;
        let mut met: Vec<(usize, &VergePiece)> = Vec::new();
        for p in world_spec().verges.iter().filter(|p| p.kind != Reeds) {
            let first = line.iter().enumerate().filter(|(_, e)| near(e, p));
            if let Some((k, _)) = first.min_by(|a, b| away(p, a.1.x, a.1.z).total_cmp(&away(p, b.1.x, b.1.z))) {
                met.push((k, p));
            }
        }
        met.sort_by_key(|m| m.0);
        met
    }

    #[test]
    fn no_lane_is_fenced_in() {
        let lines: Vec<_> = edges(world_spec()).into_iter().filter(|l| l.len() > 40).collect();
        assert!(lines.len() > 60);
        let (mut points, mut taken, mut steps) = (0, 0, Vec::new());
        for line in &lines {
            let met = beside(line);
            points += line.len();
            taken += line.iter().filter(|e| met.iter().any(|(_, p)| away(p, e.x, e.z) < p.reach + 0.6)).count();
            for pair in met.windows(2) {
                steps.push((pair[1].0 - pair[0].0) as f32 * PITCH);
                assert!(pair[0].1.kind != pair[1].1.kind || away(pair[0].1, pair[1].1.x, pair[1].1.z) >= APART, "{:?} next to its like", pair[0].1);
            }
        }
        let share = taken as f32 / points as f32;
        assert!((0.08..0.40).contains(&share), "{:.0}% of all lane edges are built up", share * 100.0);
        // Uneven distances: a fence has one, these spread as widely as they are long.
        let mean = steps.iter().sum::<f32>() / steps.len() as f32;
        let spread = (steps.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / steps.len() as f32).sqrt();
        assert!(mean > 4.0 && spread > mean * 0.45, "a piece every {mean:.1} m, give or take {spread:.1} m");
    }

    #[test]
    fn every_wing_has_its_own_mixture() {
        let ws = world_spec();
        let kinds = |inside: &dyn Fn(&VergePiece) -> bool| {
            let here: Vec<_> = ws.verges.iter().filter(|p| inside(p)).collect();
            (here.len(), KINDS.into_iter().filter(|k| here.iter().any(|p| p.kind == *k)).collect::<Vec<_>>())
        };
        let (count, west) = kinds(&|p| p.x < -10.0 && (p.z > -5.0 || (p.x < -105.0 && p.z > -62.0)));
        assert!(count > 60 && west.len() >= 6 && west.contains(&Reeds) && !west.contains(&Ruin), "west: {count} {west:?}");
        let (count, old) = kinds(&|p| p.z < -62.0);
        assert!(count > 60 && old.len() >= 7 && old.contains(&Ruin) && old.contains(&Stones), "north-west: {count} {old:?}");
        let (count, foothill) = kinds(&|p| p.x > 34.0 && ws.elevation(p.x, p.z) < 50.0);
        assert!(count > 60 && foothill.len() >= 5, "foothill: {count} {foothill:?}");
        let (count, snow) = kinds(&|p| ws.elevation(p.x, p.z) > BIOME_SNOW_START_Y);
        assert!(count > 5 && snow == [Snowed], "snow: {count} {snow:?}");
    }

    #[test]
    fn nothing_stands_on_a_slope_that_is_not_drawn() {
        let ws = world_spec();
        for p in ws.verges.iter().filter(|p| p.kind != Reeds) {
            assert!(takes_root(ws, p), "{p:?} would hang in the air");
        }
        for p in &crate::wpe::ch1_layout().placements {
            let Some((foot, _)) = crate::wpe::room_beside_lanes(p) else { continue };
            // Its size may have been varied after it was placed.
            assert!(ws.camera_sees_ground(p.x, p.z, foot * 0.8), "{:?} at {:.1}, {:.1} would hang in the air", p.kind, p.x, p.z);
        }
    }

    #[test]
    fn pieces_keep_off_the_lanes_and_never_hide_one() {
        let ws = world_spec();
        for p in &ws.verges {
            for part in p.parts() {
                assert!(ws.route_render_clearance(part.x, part.z) >= part.r + 0.1, "{p:?} stands in the way");
                assert!(away(p, part.x, part.z) <= p.reach + 0.05 && part.h <= p.height + 0.001, "{p:?} sticks out: {part:?}");
            }
            assert!(p.height <= headroom(ws, p) + 0.001 && !hides(ws, p), "{p:?} hides the lane behind it");
        }
    }
}
