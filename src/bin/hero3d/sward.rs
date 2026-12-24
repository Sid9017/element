//! The meadow of the light tier. To look up for every blade in every picture where it roots, how long it grows
//! there and in what colour is more than the graphics chip of a handheld can do. None of that ever changes, so
//! it is worked out once for each cell of ground around Hero, on another core, and what stands there goes to
//! the graphics card the way it stands in still air: a bed. From then on `sward.vert` only lets the wind bend
//! it. Beds in which more is going on (feet, fire, wet ground, a lantern's light, Hero's shade, the opening
//! before him) are drawn with all that `meadow.vert` knows.
use super::*;
use crate::{
    depot::{Load, Store, BLADES},
    gouache::Opening,
    jobs::{self, Job},
    physics::Environment,
    scene::{ground_point, water_tier_over, POINT_STEP},
    sim::Hero,
};
use std::{collections::HashMap, sync::Arc};

/// Beds are made ready this far around what the camera looks at, and given up this far away from it.
const READY: f32 = VIEW_LITE + 4.0;
const GIVE_UP: f32 = VIEW_LITE + 10.0;
/// Nearer than this a missing bed would be seen: the picture waits for it.
const MISSED: f32 = 14.0;
/// Beds worked out in one go, and beds the graphics card takes in during one picture, also while clouds hide the
/// valley. Without other cores each one holds up the picture.
const BATCH: usize = if jobs::THREADS { 6 } else { 1 };
const PER_PICTURE: usize = 2;
const PER_PICTURE_UNSEEN: usize = 8;
/// Points lie up to this far from the middle of their bed, in metres. As in `sward.vert`.
const REACH: f32 = 8.0;
/// A lantern lights up the grass this far around it, a bit less than which `sward.vert` lets it end.
const LANTERN: f32 = 5.2;

/// The patches of the field as `PLOTS_FS` has painted them, for looking up on this side.
pub struct Plots {
    side: usize,
    texels: Vec<[u8; 4]>,
}

impl Plots {
    fn read(texture: u32) -> Self {
        const SIDE: i32 = 512;
        let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
        unsafe {
            let pixels = rl::rlReadTexturePixels(texture, SIDE, SIDE, format).cast::<[u8; 4]>();
            assert!(!pixels.is_null(), "the patches of the meadow cannot be read back");
            let texels = std::slice::from_raw_parts(pixels, (SIDE * SIDE) as usize).to_vec();
            rl::MemFree(pixels.cast());
            Self { side: SIDE as usize, texels }
        }
    }

    /// Tone, tallness, raggedness and flowers at `(x, z)`, blended like the graphics card does.
    fn at(&self, x: f32, z: f32) -> [f32; 4] {
        const REPEAT: f32 = 48.0; // `PLOTS` in `meadow.glsl`
        let side = self.side as f32;
        blend(x / REPEAT * side - 0.5, z / REPEAT * side - 0.5, |i, j| {
            let wrap = |k: i32| k.rem_euclid(self.side as i32) as usize;
            self.texels[wrap(j) * self.side + wrap(i)].map(|v| v as f32 / 255.0)
        })
    }
}

/// Blends the four values around `(u, v)`.
fn blend<const C: usize>(u: f32, v: f32, at: impl Fn(i32, i32) -> [f32; C]) -> [f32; C] {
    let (i, j) = (u.floor(), v.floor());
    let (s, t) = (u - i, v - j);
    let (i, j) = (i as i32, j as i32);
    let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
    std::array::from_fn(|k| (a[k] + (b[k] - a[k]) * s) * (1.0 - t) + (c[k] + (d[k] - c[k]) * s) * t)
}

/// One point of what stands in a bed, as `sward.vert` unpacks it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Point {
    /// From the middle of the bed, in `REACH`; last how high above its foot.
    at: [i16; 4],
    /// Where in the cell its row or stalk is rooted, then sine and cosine of the ripple the wind makes there.
    root: [u8; 4],
    /// Own colour, then how far along the blade it is.
    paint: [u8; 4],
    /// Share of the own colour (whole for litter), lightness, how damp the shore makes it, chance.
    kind: [u8; 4],
}

/// The bed of the cell `at`, for the ground `of` its chunk.
#[derive(Clone)]
struct Order {
    at: (i32, i32),
    of: Arc<PlotMap>,
}

impl PartialEq for Order {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at && Arc::ptr_eq(&self.of, &other.of)
    }
}

/// What grows in a bed.
struct Draft {
    order: Order,
    /// Height of the middle its points are counted from.
    middle: f32,
    points: Vec<Point>,
    corners: Vec<u16>,
}

/// `meadowTone` of `meadow.glsl`.
fn tone(x: f32, y: f32, z: f32) -> [f32; 3] {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t) };
    let mut grass = mix([0.306, 0.486, 0.190], [0.262, 0.434, 0.200], smooth(21.0, 31.0, y));
    grass = mix(grass, [0.580, 0.486, 0.214], smooth(51.0, 61.0, y));
    grass = mix(grass, [0.500, 0.560, 0.600], smooth(78.0, 87.0, y));
    let silver = (1.0 - smooth(-48.0, -18.0, x)) * (1.0 - smooth(-68.0, -36.0, z)) * (1.0 - smooth(26.0, 36.0, y));
    mix(grass, [0.480, 0.490, 0.240], silver * 0.55)
}

/// The dark and the light patches of the meadow, `meadowPatch` of `meadow.glsl`.
const PATCH: [(f32, f32); 3] = [(0.70, 1.42), (0.84, 1.26), (0.98, 1.08)];

/// `sward.vert` multiplies every colour by this. It gets lighter towards the tips.
fn tint(along: f32, light: f32) -> [f32; 3] {
    [(0.90, 1.09), (0.91, 1.07), (0.94, 0.97)].map(|(low, high)| (low + (high - low) * along) * (0.95 + 0.09 * light))
}

/// Which way the wind blows, and across it, as in `sward.vert`.
const WIND: (f32, f32) = (-0.80, -0.60);
const CROSS: (f32, f32) = (0.60, -0.80);

/// What a root finds where it stands.
struct Spot {
    x: f32,
    z: f32,
    chance: f32,
    /// Height of the ground, `f32::NAN` where nothing stands.
    ground: f32,
    /// How the ground rises over a quarter of a metre.
    rise: [f32; 2],
    /// Length of the grass there for a blade of length 1, and how it wears off.
    length: f32,
    tall: f32,
    worn: f32,
    trodden: bool,
    tone: [f32; 3],
    damp: f32,
    ripple: [f32; 2],
}

/// Sows the cell `at` of the valley: what `meadow.vert` finds out anew for every picture, once.
fn sow(turf: &Turf, plots: &Plots, order: &Order) -> Draft {
    let (at, map) = (order.at, &*order.of);
    let corner = (at.0 as f32 * CELL, at.1 as f32 * CELL);
    let [u, v] = shift(at.0, at.1);
    let here = |x: f32, z: f32| {
        let last = SAMPLES as i32 - 1;
        blend((x - map.corner[0]) / CHUNK_STEP, (z - map.corner[1]) / CHUNK_STEP, |i, j| {
            map.spots[j.clamp(0, last) as usize * SAMPLES + i.clamp(0, last) as usize]
        })
    };
    let shore = Shore::around(corner);
    let cell = map.cells[inner(at)].expect("something grows there");
    let middle = (cell.span.0 + cell.span.1) * 0.5;

    let mut draft = Draft { order: order.clone(), middle, points: Vec::new(), corners: Vec::new() };
    // Every piece has its points one after the other, all with the same root.
    let mut spot: Option<([u16; 4], Spot)> = None;
    let mut new = vec![u16::MAX; turf.vertices.len()];
    for (k, vertex) in turf.vertices.iter().enumerate() {
        let root = vertex.root;
        if spot.as_ref().is_none_or(|(last, _)| *last != root) {
            let [x, z, chance, _] = root.map(|v| v as f32 / 65535.0);
            let (x, z) = (corner.0 + (x + u).fract() * CELL, corner.1 + (z + v).fract() * CELL);
            let chance = (chance + u * 5.7 + v * 3.1).fract();
            let [ground, length, kind, _] = here(x, z);
            let [shade, tall, ragged, bloom] = plots.at(x, z);
            let worn = kind + (ragged - 0.5) * 0.46;
            const LEAST: f32 = 0.20;
            const STEP: f32 = 0.0076 * 32.8;
            let rise = [here(x + STEP, z)[0] - ground, here(x, z + STEP)[0] - ground];
            let stands = length >= 0.02 + 0.8 * LEAST * ragged && rise[0] * rise[0] + rise[1] * rise[1] <= 0.110;
            // Feet push pebbles aside: they gather where the grass begins.
            let rim = smooth(0.30, 0.46, worn) * (1.0 + (0.07 - 1.0) * smooth(0.56, 0.84, worn));
            let kept = match vertex.paint[3] {
                64 => kind >= 0.01 && chance <= rim,
                127 => chance <= bloom,
                255 => chance <= -kind,
                _ => true,
            };
            let y = map.base + ground;
            let patch = PATCH.map(|(dark, light)| dark + (light - dark) * shade);
            let grass = tone(x, y, z);
            let wave = (x * WIND.0 + z * WIND.1) * 1.55 + (x * CROSS.0 + z * CROSS.1) * 0.85 + chance * 2.4;
            let found = Spot {
                x,
                z,
                chance,
                ground: if stands && kept { y } else { f32::NAN },
                rise,
                length: length.max(LEAST),
                tall,
                worn,
                trodden: kind > 0.01,
                tone: std::array::from_fn(|c| grass[c] * patch[c]),
                damp: shore.damp(x, z),
                ripple: [wave.sin(), wave.cos()],
            };
            spot = Some((root, found));
        }
        let spot = &spot.as_ref().expect("it was just looked up").1;
        if spot.ground.is_nan() {
            continue;
        }
        if let Some(point) = stand(vertex, spot, corner, middle) {
            new[k] = draft.points.len() as u16;
            draft.points.push(point);
        }
    }
    for corners in turf.indices.chunks_exact(3) {
        let corners = [corners[0], corners[1], corners[2]].map(|k| new[k as usize]);
        if !corners.contains(&u16::MAX) {
            draft.corners.extend(corners);
        }
    }
    draft
}

/// One point of a piece that stands at `spot`, `None` if the piece is too small to be seen there.
fn stand(vertex: &Vertex, spot: &Spot, corner: (f32, f32), middle: f32) -> Option<Point> {
    let edge = vertex.edge.map(|v| v as f32 / 127.0);
    let habit = vertex.habit.map(|v| v as f32 / 255.0);
    let own = [0, 1, 2].map(|c| vertex.paint[c] as f32 / 255.0);
    let bend = [habit[0] * 2.0 - 1.0, habit[1] * 2.0 - 1.0];
    let size = {
        let long = vertex.root[3] as f32 / 65535.0 * LENGTH_UNIT;
        let grown = spot.length * (long * (0.76 + 0.54 * spot.tall)).min(1.40);
        if spot.trodden { grown * (1.0 - smooth(0.26, 0.54, spot.worn)) } else { grown }
    };
    // `meadowBlade` of `meadow.glsl`
    let blade = |along: f32| {
        let lean = bend.map(|b| b * (0.30 + 0.70 * along));
        let up = along * size / (1.0 + lean[0] * lean[0] + lean[1] * lean[1]).sqrt();
        [lean[0] * up, up, lean[1] * up]
    };
    let mut along = edge[0].max(0.0);
    let (at, rise, share, colour);
    match vertex.paint[3] {
        64 => {
            let cold = smooth(42.0, 62.0, spot.ground);
            let chill = [0.84, 0.92, 1.02].map(|c| 1.0 + (c - 1.0) * cold);
            (at, rise, share, along) = ([edge[1] * 0.25, edge[2] * 0.25 + 0.035, edge[3] * 0.25], 0.0, 1.0, 1.0);
            colour = std::array::from_fn(|c| own[c] * chill[c]);
        }
        _ if size < 0.07 => return None,
        127 => {
            let tip = blade(1.0);
            // Not the whole share: that is how the shader tells litter.
            (at, rise, share, along) = (std::array::from_fn(|c| tip[c] + edge[c + 1] * 0.0625), tip[1], 0.98, 1.0);
            colour = own;
        }
        kind => {
            let across = [2, 3].map(|c| edge[c] * edge[1] * habit[2] * SPREAD_LITE);
            let up = blade(along);
            // A row follows the slope it stands on.
            let slope = (across[0] * spot.rise[0] + across[1] * spot.rise[1]) / 0.249;
            (at, rise) = ([up[0] + across[0], up[1] + slope, up[2] + across[1]], up[1]);
            (share, colour) = if kind == 255 { (smooth(0.12, 0.55, along) * 0.98, own) } else { (0.0, spot.tone) };
        }
    }
    let light = habit[3];
    // Only the grass itself gets lighter towards its tips.
    let paint: [f32; 3] = if vertex.paint[3] == 0 { colour } else { std::array::from_fn(|c| colour[c] / tint(along, light)[c]) };
    let metres = |v: f32| (v / REACH * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
    let from = (corner.0 + CELL * 0.5, corner.1 + CELL * 0.5);
    Some(Point {
        at: [spot.x + at[0] - from.0, spot.ground + at[1] - 0.035 - middle, spot.z + at[2] - from.1, rise].map(metres),
        root: [(spot.x - corner.0) / CELL, (spot.z - corner.1) / CELL, spot.ripple[0] * 0.5 + 0.5, spot.ripple[1] * 0.5 + 0.5].map(unsigned),
        paint: [unsigned(paint[0]), unsigned(paint[1]), unsigned(paint[2]), unsigned(along)],
        kind: [share, light, spot.damp, spot.chance].map(unsigned),
    })
}

/// How damp water keeps the ground beside it: what `physics.rs` finds there while nothing happens.
struct Shore {
    corner: (f32, f32),
    wet: [bool; Shore::SIDE * Shore::SIDE],
    any: bool,
}

impl Shore {
    const SIDE: usize = (CELL / POINT_STEP) as usize + 1;

    fn around(corner: (f32, f32)) -> Self {
        let wet = std::array::from_fn(|k| {
            let (x, z) = (corner.0 + (k % Self::SIDE) as f32 * POINT_STEP, corner.1 + (k / Self::SIDE) as f32 * POINT_STEP);
            water_tier_over(x, z, || ground_point((x / POINT_STEP).round() as i32, (z / POINT_STEP).round() as i32)) > 0
        });
        Self { corner, wet, any: wet.contains(&true) }
    }

    fn damp(&self, x: f32, z: f32) -> f32 {
        if !self.any {
            return 0.0;
        }
        let last = Self::SIDE as i32 - 1;
        let [damp] = blend((x - self.corner.0) / POINT_STEP, (z - self.corner.1) / POINT_STEP, |i, j| {
            [self.wet[j.clamp(0, last) as usize * Self::SIDE + i.clamp(0, last) as usize] as u8 as f32]
        });
        damp
    }
}

/// Place of the cell `at` among the cells of its chunk.
fn inner((cx, cz): (i32, i32)) -> usize {
    let [i, j] = [cx, cz].map(|c| c.rem_euclid(CELLS as i32) as usize);
    j * CELLS + i
}

fn chunk_of((cx, cz): (i32, i32)) -> (i32, i32) {
    (cx.div_euclid(CELLS as i32), cz.div_euclid(CELLS as i32))
}

/// How far `(x, z)` lies from the cell `at`, `0` within it.
fn distance(at: (i32, i32), (x, z): (f32, f32)) -> f32 {
    let off = |k: i32, v: f32| (k as f32 * CELL - v).max(v - (k + 1) as f32 * CELL).max(0.0);
    off(at.0, x).hypot(off(at.1, z))
}

/// What stands in one cell, on the graphics card.
struct Bed {
    of: Arc<PlotMap>,
    middle: f32,
    /// `None` when nothing came up.
    grass: Option<Store>,
}

/// A bed laid out for the graphics card, but not yet in the picture.
struct Roll {
    order: Order,
    middle: f32,
    grass: Option<Load>,
}

impl Draft {
    fn roll(self) -> Roll {
        let grass = (!self.corners.is_empty()).then(|| Load::new(&BLADES, self.points.iter().copied(), &self.corners));
        Roll { order: self.order, middle: self.middle, grass }
    }
}

impl Roll {
    fn upload(self) -> Bed {
        Bed { of: self.order.of, middle: self.middle, grass: self.grass.map(Load::upload) }
    }
}

/// What of the world makes a bed more than grass in the wind.
pub struct Stir<'a> {
    pub hero: &'a Hero,
    pub env: &'a Environment,
    pub lanterns: [[f32; 4]; 2],
    pub opening: &'a Opening,
}

impl Stir<'_> {
    /// Whether anything goes on in the box between `low` and `high`.
    fn reaches(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        let away = |x: f32, z: f32| (low[0] - x).max(x - high[0]).max(0.0).hypot((low[2] - z).max(z - high[2]).max(0.0));
        let hero = self.hero;
        let (r, h) = (hero.radius(), hero.height);
        // His shade slides off to the side as he rises; the glow of his fire stays below him.
        let shade = away(hero.x + 0.41 * (r + h), hero.z + 0.24 * (r + h)) < r * (1.75 + 0.35 * h);
        let glow = hero.weights[2] > 0.0 && away(hero.x, hero.z) < 2.3 * r;
        shade
            || glow
            || self.lanterns.iter().any(|&[x, _, z, glow]| glow > 0.01 && away(x, z) < LANTERN)
            || self.env.tread.stirs([low[0], low[2]], [high[0], high[2]])
            || self.env.marks([low[0], low[2]], [high[0], high[2]])
            || self.opening.touches(low, high)
    }
}

/// How the wind blows over the whole field at one moment. Broad slow waves wander over it, and every tuft has a
/// ripple of its own. A breeze makes both deeper, never faster: no blade flutters.
struct Wind {
    time: f32,
    /// How far the waves push the grass: at their middle, by their height and by its square.
    push: [f32; 4],
    ripple: [f32; 4],
}

impl Wind {
    fn at(time: f32, breeze: f32) -> Self {
        // `0.05 + 0.045 * swell + breeze * (0.16 + 0.30 * crest * crest)`, where the crest is `swell * 0.5 + 0.5`
        let push = [0.05 + breeze * 0.235, 0.045 + breeze * 0.15, breeze * 0.075, 0.0];
        let deep = 0.022 + 0.035 * breeze;
        let (s, c) = (time * 2.10).rem_euclid(TAU).sin_cos();
        Self { time, push, ripple: [c * deep, -s * deep, 0.0, 0.0] }
    }

    /// The phase of the slow waves around `(x, z)`: how it changes per metre to either side, and what it is there.
    fn swell(&self, x: f32, z: f32) -> [f32; 3] {
        let (along, across) = (x * WIND.0 + z * WIND.1, x * CROSS.0 + z * CROSS.1);
        let (s, c) = (across * 0.21 + self.time * 0.19).sin_cos();
        let turn = 1.5 * 0.21 * c;
        let phase = (along * 0.46 - self.time * 1.05 + 1.5 * s).rem_euclid(TAU);
        [WIND.0 * 0.46 + CROSS.0 * turn, WIND.1 * 0.46 + CROSS.1 * turn, phase]
    }
}

pub struct Sward {
    turf: Arc<Turf>,
    plots: Arc<Plots>,
    beds: HashMap<(i32, i32), Bed>,
    /// What is being worked out right now
    work: Option<(Vec<Order>, Job<Vec<Roll>>)>,
    /// Worked out, but not yet in the picture.
    rolls: Vec<Roll>,
    calm: Material,
    stirred: Material,
}

impl Sward {
    pub fn new(plots: u32) -> Self {
        let vertex = format!("{}{}", include_str!("veil.glsl"), include_str!("sward.vert"));
        let [calm, stirred] = ["", "#define STIRRED\n"].map(|more| Material::with(more, &vertex, include_str!("meadow.frag")));
        Self {
            turf: Arc::new(Turf::grow(&LITE)),
            plots: Arc::new(Plots::read(plots)),
            beds: HashMap::new(),
            work: None,
            rolls: Vec::new(),
            calm,
            stirred,
        }
    }

    /// Sees to it that there is a bed wherever grass will soon be seen around `focus`. `map` knows what grows in a
    /// chunk. Returns whether none is missing in the picture.
    pub fn tend<'a>(&mut self, focus: (f32, f32), haste: Haste, map: impl Fn((i32, i32)) -> Option<&'a Arc<PlotMap>>) -> bool {
        self.beds.retain(|&at, _| distance(at, focus) < GIVE_UP);
        let span = |v: f32| ((v - READY) / CELL).floor() as i32..=((v + READY) / CELL).floor() as i32;
        let mut wanted: Vec<(f32, Order)> = Vec::new();
        for cz in span(focus.1) {
            for cx in span(focus.0) {
                let at = (cx, cz);
                let away = distance(at, focus);
                let Some(map) = map(chunk_of(at)).filter(|map| away < READY && map.cells[inner(at)].is_some()) else { continue };
                if self.beds.get(&at).is_none_or(|bed| !Arc::ptr_eq(&bed.of, map)) {
                    wanted.push((away, Order { at, of: map.clone() }));
                }
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A bed that has changed stays in the picture until its successor is there.
        let missed = |away: f32, order: &Order| away < MISSED && !self.beds.contains_key(&order.at);
        let is_ready = !wanted.iter().any(|(away, order)| missed(*away, order));
        // These cannot wait. All others come in one after the other.
        let urgent = |away: f32, order: &Order| match haste {
            Haste::Still => true,
            Haste::Seen => missed(away, order),
            Haste::Hidden => false,
        };
        let urgent: Vec<Order> = wanted.iter().filter(|(away, order)| urgent(*away, order)).map(|(_, order)| order.clone()).collect();
        let wanted: Vec<Order> = wanted.into_iter().map(|(_, order)| order).collect();

        if self.work.as_ref().is_some_and(|(orders, work)| work.is_done() || orders.iter().any(|order| urgent.contains(order))) {
            self.rolls.extend(self.work.take().expect("it was there").1.take());
        }
        // Those that nobody waits for any more are dropped.
        self.rolls.retain(|roll| wanted.contains(&roll.order));
        let lacking = |orders: &[Order], rolls: &[Roll]| -> Vec<Order> {
            orders.iter().filter(|&order| !rolls.iter().any(|roll| roll.order == *order)).cloned().collect()
        };
        let missing = lacking(&urgent, &self.rolls);
        self.rolls.extend(jobs::all(missing.len(), |k| sow(&self.turf, &self.plots, &missing[k]).roll()));
        if self.work.is_none() {
            let next: Vec<Order> = lacking(&wanted, &self.rolls).into_iter().take(BATCH).collect();
            if !next.is_empty() {
                let (turf, plots, orders) = (self.turf.clone(), self.plots.clone(), next.clone());
                self.work = Some((next, Job::start(move || orders.iter().map(|order| sow(&turf, &plots, order).roll()).collect())));
            }
        }
        let mut room = if haste == Haste::Hidden { PER_PICTURE_UNSEEN } else { PER_PICTURE };
        for roll in std::mem::take(&mut self.rolls) {
            if urgent.contains(&roll.order) {
                self.beds.insert(roll.order.at, roll.upload());
            } else if room > 0 {
                room -= 1;
                self.beds.insert(roll.order.at, roll.upload());
            } else {
                self.rolls.push(roll);
            }
        }
        is_ready
    }

    /// Draws the grass as the camera sees it. `painting` gives the texture that shows a chunk's ground in sun and
    /// shade, once there is one; `uniforms` are those of the ground.
    pub fn draw(
        &self,
        focus: (f32, f32),
        painting: impl Fn((i32, i32)) -> Option<u32>,
        uniforms: &[(&'static CStr, [f32; 4])],
        textures: &[(&'static CStr, u32)],
        stir: &Stir,
    ) {
        let mvp = view_projection();
        let view = Frustum::of(&mvp);
        let mut seen: Vec<(bool, f32, (i32, i32), &Bed, &Store, u32)> = Vec::with_capacity(64);
        for (&at, bed) in &self.beds {
            let Some(grass) = bed.grass.as_ref().filter(|_| distance(at, focus) < VIEW_LITE) else { continue };
            let (low, high) = bed.of.cells[inner(at)].expect("something grows there").span;
            let (x, z) = (at.0 as f32 * CELL, at.1 as f32 * CELL);
            // Blades lean out of their cell by up to half a metre.
            let (low, high) = ([x - 0.5, low, z - 0.5], [x + CELL + 0.5, high, z + CELL + 0.5]);
            if !view.holds(low, high) {
                continue;
            }
            let Some(painting) = painting(chunk_of(at)) else { continue };
            seen.push((stir.reaches(low, high), x * CAMERA_SIDE.0 + z * CAMERA_SIDE.1, at, bed, grass, painting));
        }
        // Nearest first: what they hide is never painted.
        seen.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        let wind = Wind::at(stir.hero.time, stir.env.breeze_intensity());
        unsafe {
            flush();
            rl::rlDisableColorBlend();
        }
        for stirred in [false, true] {
            let mut beds = seen.iter().filter(|bed| bed.0 == stirred).peekable();
            if beds.peek().is_none() {
                continue;
            }
            let paint = if stirred { &self.stirred } else { &self.calm };
            paint.set_mat(c"mvp", mvp);
            paint.set(c"uPush", wind.push);
            paint.set(c"uRipple", wind.ripple);
            if stirred {
                uniforms.iter().for_each(|&(name, value)| paint.set(name, value));
                for (slot, &(name, id)) in (2..).zip(textures) {
                    paint.bind_texture_slot(name, slot, id);
                }
            }
            let mut on = 0;
            for &(_, _, at, bed, grass, painting) in beds {
                if painting != on {
                    paint.bind_texture_slot(c"uPainting", 1, painting);
                    on = painting;
                }
                let (x, z) = ((at.0 as f32 + 0.5) * CELL, (at.1 as f32 + 0.5) * CELL);
                let [gx, gz, phase] = wind.swell(x, z);
                let (kx, kz) = chunk_of(at);
                // The corner of the cell in the painting, see `lite_ground.vert`
                let place = |middle: f32, k: i32| ((middle - CELL * 0.5 - k as f32 * CHUNK_SIZE) * (511.0 / CHUNK_SIZE) + 0.5) / 512.0;
                paint.set_row(
                    c"uBed",
                    &[
                        [x, bed.middle, z, phase],
                        [gx, gz, x - focus.0, z - focus.1],
                        [place(x, kx), place(z, kz), CELL * (511.0 / CHUNK_SIZE) / 512.0, 0.0],
                    ],
                );
                grass.draw();
            }
        }
        Store::done();
        unsafe { rl::rlEnableColorBlend() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level ground at height `y`, overgrown everywhere, with a trail worn into its left half.
    fn level(y: f32) -> Arc<PlotMap> {
        let spots = (0..SAMPLES * SAMPLES).map(|k| [0.0, 0.5, if k % SAMPLES < 12 { 1.0 } else { 0.0 }, 1.0]).collect();
        let cell = Cell { span: (y, y + 0.75), silver: false, trail: true };
        Arc::new(PlotMap { corner: [0.0, 0.0], base: y, spots, cells: [Some(cell); CELLS * CELLS] })
    }

    fn plots() -> Plots {
        Plots { side: 2, texels: vec![[128, 128, 128, 0]; 4] }
    }

    /// Where a point stands in the valley, its height above its foot and where it is rooted.
    fn place(point: &Point, at: (i32, i32), middle: f32) -> ([f32; 3], f32, [f32; 2]) {
        let [x, y, z, rise] = point.at.map(|v| v as f32 / 32767.0 * REACH);
        let corner = [at.0 as f32 * CELL, at.1 as f32 * CELL];
        let root = [0, 1].map(|c| corner[c] + point.root[c] as f32 / 255.0 * CELL);
        ([corner[0] + CELL * 0.5 + x, middle + y, corner[1] + CELL * 0.5 + z], rise, root)
    }

    #[test]
    fn a_bed_holds_the_grass_of_its_cell_upright_on_the_ground() {
        let turf = Turf::grow(&LITE);
        let at = (6, 3);
        let bed = sow(&turf, &plots(), &Order { at, of: level(20.0) });
        assert!(bed.points.len() > 3000 && bed.corners.len() > 4000, "{} points, {} corners", bed.points.len(), bed.corners.len());
        assert!(bed.corners.iter().all(|&k| (k as usize) < bed.points.len()));
        let mut tallest = 0.0_f32;
        for point in &bed.points {
            let ([x, y, z], rise, root) = place(point, at, bed.middle);
            assert!((23.2..28.8).contains(&x) && (11.2..16.8).contains(&z), "({x}, {z}) is far from its cell");
            assert!((y - rise - 19.965).abs() < 0.02, "a foot hangs at {}", y - rise);
            assert!((x - root[0]).hypot(z - root[1]) < 1.05 * rise + SPREAD_LITE + 0.02, "({x}, {z}) leans too far from its root {root:?}");
            tallest = tallest.max(rise);
        }
        assert!((0.45..0.80).contains(&tallest), "the tallest blade is {tallest} m high");
    }

    #[test]
    fn nothing_stands_on_a_trail_but_what_lies_along_its_rim() {
        let turf = Turf::grow(&LITE);
        let [trail, wild] = [(0, 0), (5, 0)].map(|at| sow(&turf, &plots(), &Order { at, of: level(5.0) }));
        assert!(trail.points.iter().all(|p| p.at[3] == 0 && p.kind[0] == 255), "grass grows on the trail");
        assert!(wild.points.iter().all(|p| p.kind[0] < 255), "pebbles lie in the grass");
    }

    #[test]
    fn colours_come_out_as_the_full_tier_mixes_them() {
        let turf = Turf::grow(&LITE);
        let bed = sow(&turf, &plots(), &Order { at: (6, 6), of: level(5.0) });
        let grass = tone(26.0, 5.0, 26.0);
        for point in bed.points.iter().filter(|p| p.kind[0] == 0) {
            let shown: [f32; 3] = std::array::from_fn(|c| point.paint[c] as f32 / 255.0);
            for (c, (dark, light)) in PATCH.into_iter().enumerate() {
                let meant = grass[c] * (dark + (light - dark) * 128.0 / 255.0);
                assert!((shown[c] - meant).abs() < 0.01, "{shown:?} should be {meant} in channel {c}");
            }
        }
    }

    #[test]
    fn both_tiers_know_the_same_colours() {
        let shader = include_str!("meadow.glsl");
        let vector = |v: [f32; 3], digits: usize| format!("vec3({:.*}, {:.*}, {:.*})", digits, v[0], digits, v[1], digits, v[2]);
        let patches = format!("mix({}, {}, tone)", vector(PATCH.map(|p| p.0), 2), vector(PATCH.map(|p| p.1), 2));
        assert!(shader.contains(&patches), "{patches}");
        for (name, at) in [("foothill", (100.0, 5.0)), ("forest", (100.0, 40.0)), ("alpine", (100.0, 70.0)), ("slate", (100.0, 100.0))] {
            let colour = format!("{name} = {};", vector(tone(at.0, at.1, 100.0), 3));
            assert!(shader.contains(&colour), "{colour}");
        }
    }

    #[test]
    fn neighbouring_beds_feel_the_same_wave() {
        for time in [0.0, 37.5, 5000.0] {
            let wind = Wind::at(time, 0.6);
            for (x, z) in [(2.0, 2.0), (-130.0, 86.0), (218.0, -150.0)] {
                let phase = |(mx, mz): (f32, f32), (x, z): (f32, f32)| {
                    let [gx, gz, phase] = wind.swell(mx, mz);
                    phase + gx * (x - mx) + gz * (z - mz)
                };
                let edge = (x + CELL * 0.5, z + 1.3);
                let gap = (phase((x, z), edge) - phase((x + CELL, z), edge)).rem_euclid(TAU);
                assert!(gap.min(TAU - gap) < 0.30, "the wave jumps by {gap} between two beds at ({x}, {z})");
            }
        }
    }

    #[test]
    fn cells_know_their_chunk() {
        for (cell, chunk, place) in [((0, 0), (0, 0), 0), ((7, 8), (0, 1), 7), ((-1, -9), (-1, -2), 7 * 8 + 7)] {
            assert_eq!((chunk_of(cell), inner(cell)), (chunk, place), "{cell:?}");
        }
        assert_eq!(distance((1, 1), (6.0, 5.0)), 0.0);
        assert_eq!(distance((1, 1), (1.0, 0.0)), 5.0);
    }
}
