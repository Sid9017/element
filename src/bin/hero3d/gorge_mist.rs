//! The mist on the court of the altar: a shallow layer of cool cloud that the mother of the winds breathes out. It is the floor of
//! the court, and gives way to whatever moves in it. Like the fog of dry ice it never lies still: it runs off to the rim, out
//! through the gaps where the roads come in and a little over the stones, down the land, and is gone after a few metres.
//!
//! It is worked out as what it is, a thin layer a little heavier than the air: how thick it lies in each cell of a grid, and how it
//! flows. All numbers are those of `wpe::Mist`. Nothing here reaches back into the game. But it shows what else could not be seen:
//! the breath of the frog before it blows, the way its wind takes, and where the wind over the altar rises.
use super::{
    garden::{gorge_land::{ground, RING}, CHUNK_STEP},
    gorge_foes::{Frog, GUST, GUST_REACH},
    gorge_scene::ROADS,
    gorge_story::MOTHER,
    gorge_world::{level, Greybox, ALTAR},
    gouache::{see_through, sun_dir, GouachePipeline},
    gpu::{flush, half, smoothly, Frustum, Material, Mesh, Texels, Triangles},
    quality,
    scene::{smooth, Rng},
    sim::Hero,
    wpe::Mist as Rule,
};
use raylib_sys::{self as rl, Color, Matrix, Vector3 as V};

/// Cells along one side of the grid, and how large they are.
pub const SIDE: usize = 104;
pub const CELL: f32 = 0.24;
/// Up to here she keeps the court full, and from here on there is only what runs off.
const FULL: f32 = 8.2;
const ENDS: f32 = 9.3;
/// Nothing of it gets farther than this.
const LAST: f32 = 12.2;
/// Within so many metres of her middle the mother herself is.
const HER: f32 = 1.2;
const STEP: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Default, Debug)]
struct Cell {
    /// How thick the mist lies, in metres.
    deep: f32,
    v: [f32; 2],
    /// How stirred up it is, `0..1`: there it curls more.
    churn: f32,
}

/// Something that blows through the mist or draws it in: whatever flows at `v` metres a second within its reach.
struct Breath {
    from: (f32, f32),
    face: (f32, f32),
    /// Outwards, or below zero into its mouth.
    pace: f32,
    reach: f32,
}

/// What never changes about a cell.
#[derive(Clone, Copy, Default)]
struct Bed {
    /// How thick the mist lies there when nothing stirs it and none runs off.
    rest: f32,
    /// Whether the mist can be in it at all.
    open: bool,
    /// How it runs off, in metres a second, and how much she has to breathe out there to make up for that.
    drift: [f32; 2],
    gives: f32,
    /// Which way the land rises, in metres per metre.
    slope: [f32; 2],
    /// Which share of it gets through, and which share is lost in a second.
    lets: f32,
    dries: f32,
    /// Sine and cosine of the place in each of the two swells.
    swell: [f32; 4],
}

pub struct Mist {
    cells: Vec<Cell>,
    bed: Vec<Bed>,
    left: f32,
    time: f32,
    /// What Hero was doing a moment ago: how hard he had landed, and whether he was changing his form.
    impact: f32,
    turn: f32,
    rings: Vec<Ring>,
    texels: Vec<[u16; 4]>,
}

/// Air that something heavy has driven out from under it, on its way outwards.
struct Ring {
    at: (f32, f32),
    age: f32,
    pace: f32,
}

fn place(k: usize) -> (f32, f32) {
    let at = |i: usize| (i as f32 + 0.5 - SIDE as f32 * 0.5) * CELL;
    (ALTAR.0 + at(k % SIDE), ALTAR.1 + at(k / SIDE))
}

/// How thick it lies when nothing stirs it: evenly over the court, and piled up round her.
fn rest((x, z): (f32, f32)) -> f32 {
    let out = (x - ALTAR.0).hypot(z - ALTAR.1);
    let her = (x - MOTHER.0).hypot(z - MOTHER.1);
    // Its rim lies in bays and tongues.
    let a = (z - ALTAR.1).atan2(x - ALTAR.0);
    let bays = 0.22 * (a * 5.0 + 0.7).sin() + 0.16 * (a * 9.0 + 2.1).sin() + 0.10 * (a * 17.0).sin();
    Rule::DEPTH * smooth(ENDS, FULL, out + bays * smooth(5.0, 7.5, out)) * (1.0 + 0.22 * smooth(3.6, 1.9, her))
}

/// How it runs off: away from her, faster and faster towards the rim.
fn drift((x, z): (f32, f32)) -> [f32; 2] {
    let (dx, dz) = (x - MOTHER.0, z - MOTHER.1);
    let away = dx.hypot(dz).max(0.01);
    let pace = Rule::runs_off() * (Rule::LEAVES + (1.0 - Rule::LEAVES) * smooth(1.0, FULL, level((x, z, 0.0), ALTAR)));
    [dx / away * pace, dz / away * pace]
}

/// Whether a road comes in through the ring in this direction: `1` in the gap, `0` where stones stand.
fn gap(a: f32) -> f32 {
    ROADS.iter().fold(0.0_f32, |most, &(middle, half)| {
        let off = (a.to_degrees() - middle + 540.0).rem_euclid(360.0) - 180.0;
        most.max(smooth(half + 3.0, half - 3.0, off.abs()))
    })
}

/// Two swells travel outwards with the mist, a broad one and a shorter one: how many arms each has, waves per metre in radians.
const SWELLS: [(f32, f32); 2] = [(3.0, 1.25), (5.0, 2.2)];

fn beds() -> Vec<Bed> {
    let mut beds: Vec<Bed> = (0..SIDE * SIDE)
        .map(|k| {
            let (i, j) = (k % SIDE, k / SIDE);
            let p = place(k);
            let out = level((p.0, p.1, 0.0), ALTAR);
            let a = (p.1 - ALTAR.1).atan2(p.0 - ALTAR.0);
            let inside = (1..SIDE - 1).contains(&i) && (1..SIDE - 1).contains(&j);
            let land = |dx: f32, dz: f32| ground(p.0 + dx, p.1 + dz);
            let slope = |a: f32, b: f32| ((a - b) / (2.0 * CELL)).clamp(-1.2, 1.2);
            // Only outside the ring does the land have a say.
            let wild = smooth(RING - 0.3, RING + 0.4, out);
            let stones = smooth(0.75, 0.35, (out - RING).abs()) * (1.0 - gap(a));
            let [s1, c1, s2, c2] = { let [(s1, c1), (s2, c2)] = SWELLS.map(|(arms, tight)| (arms * a - tight * out).sin_cos()); [s1, c1, s2, c2] };
            Bed {
                rest: rest(p),
                open: inside && out < LAST && level((p.0, p.1, 0.0), MOTHER) > HER,
                drift: drift(p),
                gives: 0.0,
                slope: [slope(land(CELL, 0.0), land(-CELL, 0.0)) * wild, slope(land(0.0, CELL), land(0.0, -CELL)) * wild],
                lets: 1.0 - (1.0 - Rule::SEEPS) * stones,
                dries: wild * (3.0 * smooth(0.15, Rule::CLIMBS, land(0.0, 0.0) - ALTAR.2) + 1.6 * smooth(LAST - 1.4, LAST, out)),
                swell: [s1, c1, s2, c2],
            }
        })
        .collect();
    for k in (0..SIDE * SIDE).filter(|&k| beds[k].open).collect::<Vec<_>>() {
        let runs = |n: usize, c: usize| if beds[n].open { beds[n].drift[c] * beds[n].rest } else { 0.0 };
        let leaves = (runs(k + 1, 0) - runs(k - 1, 0) + runs(k + SIDE, 1) - runs(k - SIDE, 1)) / (2.0 * CELL);
        beds[k].gives = leaves.max(0.0);
    }
    beds
}

impl Mist {
    pub fn new() -> Self {
        let bed = beds();
        // It has been running off for as long as anyone can remember: some of it lies beyond the ring already.
        let cells = bed.iter().enumerate().map(|(k, bed)| {
            let p = place(k);
            let beyond = level((p.0, p.1, 0.0), ALTAR) - 8.8;
            let ran = 0.7 * Rule::DEPTH * bed.lets * (-beyond.max(0.0) / 2.6).exp() * smooth(-0.6, 0.0, beyond) / (1.0 + bed.dries);
            Cell { deep: if bed.open { bed.rest.max(ran) } else { bed.rest }, v: bed.drift, churn: 0.0 }
        }).collect();
        let mut mist = Self { cells, bed, left: 0.0, time: 0.0, impact: 0.0, turn: 0.0, rings: Vec::new(), texels: vec![[0; 4]; SIDE * SIDE] };
        mist.write();
        mist
    }

    /// Lets `dt` seconds pass. However long the pictures take, it moves in steps of the same length.
    pub fn step(&mut self, dt: f32, world: &Greybox) {
        self.left = (self.left + dt).min(0.1);
        if level(world.here(), ALTAR) > 45.0 {
            return;
        }
        self.feel(&world.hero);
        let stepped = self.left >= STEP - 1e-5;
        while self.left >= STEP - 1e-5 {
            self.left -= STEP;
            self.time += STEP;
            self.part(&world.hero);
            for f in world.foes.frogs.iter().filter(|f| level(f.at, ALTAR) < ENDS + GUST_REACH) {
                self.breathe(&breath(f));
            }
            let calls = world.story.column(world.blessed);
            if calls > 0.5 {
                self.rise((calls / 12.0).min(1.0));
            }
            self.run_rings();
            self.flow();
        }
        if stepped {
            self.write();
        }
    }

    /// He lands, or turns into something else: that drives the mist out in a ring.
    fn feel(&mut self, hero: &Hero) {
        let low = hero.floor() + hero.height - ground(hero.x, hero.z);
        let hit = hero.impact > self.impact + 0.3;
        let changed = hero.turn > self.turn + 0.3;
        if low < 0.6 && (hit || changed) {
            self.rings.push(Ring { at: (hero.x, hero.z), age: 0.0, pace: Rule::ring(hero.form, if hit { hero.impact.min(1.0) } else { 0.6 }) });
        }
        (self.impact, self.turn) = (hero.impact, hero.turn);
    }

    /// Every cell within `reach` of a place, with the way out from there and how far away it is.
    fn around(&mut self, (x, z): (f32, f32), reach: f32, mut act: impl FnMut(&mut Cell, [f32; 2], f32)) {
        let index = |v: f32, middle: f32| ((v - middle) / CELL + SIDE as f32 * 0.5).floor();
        let span = |v: f32, middle: f32| (index(v - reach, middle).max(0.0) as usize)..((index(v + reach, middle) + 1.0).clamp(0.0, SIDE as f32) as usize);
        for j in span(z, ALTAR.1) {
            for i in span(x, ALTAR.0) {
                let k = j * SIDE + i;
                let p = place(k);
                let (dx, dz) = (p.0 - x, p.1 - z);
                let away = dx.hypot(dz);
                if away < reach && self.bed[k].open {
                    let way = if away > 1e-3 { [dx / away, dz / away] } else { [0.0; 2] };
                    act(&mut self.cells[k], way, away);
                }
            }
        }
    }

    /// Hero is in it: where he is there is no mist, what lies before him is pushed aside, and what is behind follows him.
    fn part(&mut self, hero: &Hero) {
        let low = hero.floor() + hero.height - ground(hero.x, hero.z);
        if !(-0.6..3.0).contains(&low) {
            return;
        }
        let stir = Rule::stirs(hero.form);
        // Hovering or in a leap he reaches down into it less and less.
        let deep = smooth(stir.over + 0.35, 0.05, low);
        if deep <= 0.0 {
            return;
        }
        let own = hero.radius() + Rule::CLEAR;
        let (vx, vz) = (hero.vx, hero.vz);
        let speed = vx.hypot(vz);
        self.around((hero.x, hero.z), own + stir.reach, |cell, out, away| {
            // `1` against his skin, `0` where he no longer reaches
            let near = 1.0 - smooth(own * 0.55, own + stir.reach, away);
            let hold = 1.0 - (-STEP / Rule::GIVES).exp();
            let ahead = (out[0] * vx + out[1] * vz).max(0.0);
            let want = [0, 1].map(|c| [vx, vz][c] * stir.drags + out[c] * (0.55 * ahead + stir.blows));
            for c in 0..2 {
                cell.v[c] += (want[c] * near - cell.v[c]) * hold * near * deep;
            }
            // Right where he is there is no room for it.
            let most = Rule::DEPTH * smooth(own * 0.75, own * 1.45, away);
            if cell.deep > most {
                cell.deep += (most - cell.deep) * hold * deep;
            }
            cell.deep *= 1.0 - stir.dries * STEP * near * deep;
            cell.churn = cell.churn.max(near * deep * ((speed + stir.blows) / 4.0).min(1.0));
        });
    }

    fn breathe(&mut self, b: &Breath) {
        if b.pace.abs() < 0.05 {
            return;
        }
        let hold = 1.0 - (-STEP / Rule::GIVES).exp();
        let (face, blows) = (b.face, b.pace > 0.0);
        self.around(b.from, b.reach, |cell, out, away| {
            let deep = (out[0] * face.0 + out[1] * face.1) * away;
            let across = (out[1] * face.0 - out[0] * face.1).abs() * away;
            // The same wedge in which it takes hold of Hero; it draws in from closer by, but from all sides before it.
            let within = if blows { smooth(0.95 + 0.12 * deep, 0.5 + 0.12 * deep, across) } else { smooth(0.2, 0.7, deep / away.max(0.1)) };
            let share = within * smooth(b.reach, b.reach * 0.75, away) * if deep > 0.0 { 1.0 } else { 0.0 };
            let way = if blows { [face.0, face.1] } else { out };
            for c in 0..2 {
                cell.v[c] += (way[c] * b.pace - cell.v[c]) * hold * share;
            }
            cell.churn = cell.churn.max(share * (b.pace.abs() / 4.0).min(1.0));
        });
    }

    /// The wind over the middle of the altar draws the mist in, winds it round and takes it up. Where it rises only the
    /// bottom of the mist is left.
    fn rise(&mut self, share: f32) {
        let hold = 1.0 - (-STEP / Rule::GIVES).exp();
        self.around((ALTAR.0, ALTAR.1), Rule::EYE * 4.0, |cell, out, away| {
            let near = share * smooth(Rule::EYE * 4.0, Rule::EYE, away);
            // It turns faster the nearer it comes, as anything does that is drawn in.
            let spin = Rule::SPIN * (Rule::EYE / away.max(Rule::EYE));
            let way = [-out[1] * spin - out[0] * 0.30 * spin, out[0] * spin - out[1] * 0.30 * spin];
            for c in 0..2 {
                cell.v[c] += (way[c] - cell.v[c]) * hold * near;
            }
            let taken = share * smooth(Rule::EYE * 1.25, Rule::EYE * 0.8, away);
            cell.deep *= 1.0 - 5.0 * STEP * taken;
            cell.churn = cell.churn.max(0.6 * near);
        });
    }

    fn run_rings(&mut self) {
        let hold = 1.0 - (-STEP / Rule::GIVES).exp();
        for mut ring in std::mem::take(&mut self.rings) {
            // It slows down as it widens: the same air fills a longer and longer front.
            let front = Rule::front(ring.pace, ring.age);
            let pace = Rule::front_pace(ring.pace, ring.age);
            self.around(ring.at, front + 0.5, |cell, out, away| {
                let grip = 1.0 - ((away - front) / 0.5).powi(2);
                if grip > 0.0 {
                    for c in 0..2 {
                        cell.v[c] += (out[c] * pace - cell.v[c]) * hold * grip;
                    }
                    cell.churn = cell.churn.max(grip * (pace / 3.0).min(1.0));
                }
            });
            ring.age += STEP;
            if pace > Rule::spreads(Rule::DEPTH) {
                self.rings.push(ring);
            }
        }
    }

    /// The layer runs down from where it is thick to where it is thin, and down the land, carries itself along, and falls back into
    /// its slow way outwards.
    fn flow(&mut self) {
        let old = self.cells.clone();
        let at = |i: usize, j: usize| j * SIDE + i;
        // Its breath comes and goes with hers.
        let breath = 1.0 + 0.08 * (self.time * 1.05).sin();
        let slows = (-STEP / Rule::TIRES).exp();
        let (comes, fades) = (STEP / Rule::RETURNS, STEP / Rule::FADES);
        // The swells go outwards with it.
        let turns = SWELLS.map(|(_, tight)| (tight * Rule::runs_off() * self.time).sin_cos());
        for j in 1..SIDE - 1 {
            for i in 1..SIDE - 1 {
                let k = at(i, j);
                let bed = &self.bed[k];
                if !bed.open {
                    continue;
                }
                let me = old[k];
                let [s1, c1, s2, c2] = bed.swell;
                let swell = 0.6 * (s1 * turns[0].1 + c1 * turns[0].0) + 0.4 * (s2 * turns[1].1 + c2 * turns[1].0);
                // Carried along: what is here now was a little way back a moment ago.
                let (u, v) = (i as f32 - me.v[0] * STEP / CELL, j as f32 - me.v[1] * STEP / CELL);
                let (u, v) = (u.clamp(0.0, SIDE as f32 - 1.001), v.clamp(0.0, SIDE as f32 - 1.001));
                let (a, b) = (u as usize, v as usize);
                let (p, q) = (u - a as f32, v - b as f32);
                let mean = |of: &dyn Fn(&Cell) -> f32| {
                    let row = |b: usize| of(&old[at(a, b)]) * (1.0 - p) + of(&old[at(a + 1, b)]) * p;
                    row(b) * (1.0 - q) + row(b + 1) * q
                };
                // Against a wall it is as thick as before it.
                let high = |n: usize| if self.bed[n].open { old[n].deep - self.bed[n].rest * breath } else { me.deep - bed.rest * breath };
                let fall = [(high(k + 1) - high(k - 1)) / (2.0 * CELL), (high(k + SIDE) - high(k - SIDE)) / (2.0 * CELL)];
                let mut new = [mean(&|c| c.v[0]), mean(&|c| c.v[1])];
                for c in 0..2 {
                    let drift = bed.drift[c] * (1.0 + 0.30 * swell);
                    let pushed = new[c] - Rule::PULL * (fall[c] + bed.slope[c]) * STEP;
                    new[c] = (drift + (pushed - drift) * slows).clamp(-6.0, 6.0);
                }
                // What flows in and out over each of its four sides
                let over = |n: usize, c: usize, way: f32| {
                    if !self.bed[n].open {
                        return 0.0;
                    }
                    let pace = 0.5 * (me.v[c] + old[n].v[c]) * way * bed.lets.min(self.bed[n].lets);
                    let mixes = (Rule::MIXES[0] + Rule::MIXES[1] * 0.5 * (me.churn + old[n].churn)) * (me.deep - old[n].deep) / CELL;
                    pace * if pace > 0.0 { me.deep } else { old[n].deep } + mixes
                };
                let out = over(k + 1, 0, 1.0) + over(k - 1, 0, -1.0) + over(k + SIDE, 1, 1.0) + over(k - SIDE, 1, -1.0);
                let deep = me.deep + (bed.gives - out / CELL - me.deep * bed.dries) * STEP;
                let full = bed.rest * (breath + 0.22 * swell);
                let deep = (deep + (full - deep) * if bed.rest > 0.0 { comes } else { fades }).clamp(0.0, 2.2 * Rule::DEPTH);
                self.cells[k] = Cell { deep, v: new, churn: mean(&|c| c.churn) * (1.0 - STEP / 1.6) };
            }
        }
    }

    fn write(&mut self) {
        for (texel, c) in self.texels.iter_mut().zip(&self.cells) {
            *texel = [c.deep, c.v[0], c.v[1], c.churn].map(half);
        }
        // Under her it is as thick as round her, so that no edge shows at her skirt.
        for k in (0..SIDE * SIDE).filter(|&k| level({ let p = place(k); (p.0, p.1, 0.0) }, MOTHER) <= HER) {
            self.texels[k] = [self.bed[k].rest, 0.0, 0.0, 0.0].map(half);
        }
    }

    /// How thick it lies at `(x, z)`.
    #[cfg(test)]
    fn deep(&self, x: f32, z: f32) -> f32 {
        let index = |v: f32, middle: f32| ((v - middle) / CELL + SIDE as f32 * 0.5) as usize;
        self.cells[index(z, ALTAR.1) * SIDE + index(x, ALTAR.0)].deep
    }
}

/// What a frog does to the air before it: while it swells it draws it in, and then it blows.
fn breath(f: &Frog) -> Breath {
    let (pace, reach) = if f.blows() { (GUST, GUST_REACH) } else { (-Rule::GASP * f.puff(), 2.6) };
    Breath { from: (f.at.0, f.at.1), face: f.face, pace, reach }
}

// ---------------------------------------------------------------------------------------------------------- the picture

/// The mist is painted as thin sheets one above the other, from the ground up. The lowest is the floor of the court and lets nothing
/// through; beyond the ring all of them follow the land. Each shows it wherever it reaches that high, so
/// whatever stands in it is hidden just as far as it stands in it.
pub struct Painted {
    sheets: Mesh,
    field: Texels,
    puffs: u32,
    paint: Material,
}

/// How many sheets, and how high the topmost lies.
fn sheets() -> (usize, f32) {
    if quality::lite() { (5, 0.55) } else { (18, 0.80) }
}

impl Painted {
    /// Needs the window.
    pub fn new(mist: &Mist) -> Self {
        let (count, tall) = sheets();
        let mut all = Triangles::default();
        // They lie on the very lattice the land is made of, so that no slope cuts through one of them.
        let first = [ALTAR.0, ALTAR.1].map(|middle| ((middle - LAST) / CHUNK_STEP).floor());
        let wide = (2.0 * LAST / CHUNK_STEP).ceil() as usize + 2;
        let spot = |i: usize, j: usize| ((first[0] + i as f32) * CHUNK_STEP, (first[1] + j as f32) * CHUNK_STEP);
        let land: Vec<V> = (0..wide * wide).map(|k| { let (x, z) = spot(k % wide, k / wide); V::new(x, ground(x, z), z) }).collect();
        for k in 0..count {
            let share = (k as f32 + 0.5) / count as f32;
            for p in &land {
                all.lit(V::new(p.x, p.y + 0.02 + share * tall, p.z), V::new(0.0, 1.0, 0.0), Color::WHITE, [share, share * tall]);
            }
            all.knit(wide, |i, j| {
                let (x, z) = spot(i, j);
                level((x + 0.5 * CHUNK_STEP, z + 0.5 * CHUNK_STEP, 0.0), ALTAR) < LAST + 0.6 * CHUNK_STEP
            });
        }
        Self {
            sheets: all.upload(),
            field: Texels::new(&mist.texels, rl::RL_TEXTURE_WRAP_CLAMP),
            puffs: puffs(),
            paint: Material::new(include_str!("gorge_mist.vert"), include_str!("gorge_mist.frag")),
        }
    }

    /// Call it when everything solid has laid down its depth.
    pub fn draw(&self, mist: &Mist, gouache: &GouachePipeline, eye: V) {
        if !Frustum::current().sees(&self.sheets, 0.0) {
            return;
        }
        self.field.update(&mist.texels);
        let sun = sun_dir();
        let paint = &self.paint;
        let (count, tall) = sheets();
        paint.set(c"uCourt", [ALTAR.0, ALTAR.1, ALTAR.2 + 0.02, SIDE as f32 * CELL]);
        paint.set(c"uSheets", [count as f32, tall, mist.time, Rule::DEPTH]);
        paint.set(c"uSunDir", [sun.x, sun.y, sun.z, 0.0]);
        paint.set(c"uEye", [eye.x, eye.y, eye.z, 0.0]);
        paint.set_mat(c"lightVP", gouache.light_vp);
        paint.bind_texture_slot(c"uMist", 1, self.field.id);
        paint.bind_texture_slot(c"uPuffs", 2, self.puffs);
        paint.bind_texture_slot(c"uShadow", 3, gouache.shadow_tex_id());
        flush();
        see_through(|| unsafe {
            rl::rlDisableDepthMask();
            rl::rlDisableBackfaceCulling();
            paint.draw_at(&self.sheets, Matrix::identity(), 0);
            flush();
            rl::rlEnableDepthMask();
        });
    }
}

impl Drop for Painted {
    fn drop(&mut self) {
        unsafe { rl::rlUnloadTexture(self.puffs) };
    }
}

/// Round heads of cloud, close by each other, seen from above: how high each point lies, `0..1`. The square repeats without a seam.
/// The second channel has smaller ones.
fn puffs() -> u32 {
    const N: usize = 256;
    let heads = |count: usize, seed: u32| -> Vec<f32> {
        let mut rng = Rng(seed);
        let middles: Vec<(f32, f32, f32)> = (0..count * count)
            .map(|k| ((k % count) as f32 + rng.range(0.1, 0.9), (k / count) as f32 + rng.range(0.1, 0.9), rng.range(0.78, 1.0)))
            .collect();
        (0..N * N)
            .map(|k| {
                let (x, y) = ((k % N) as f32 / N as f32 * count as f32, (k / N) as f32 / N as f32 * count as f32);
                let apart = |a: f32, b: f32| { let d = (a - b).abs(); d.min(count as f32 - d) };
                // Domes that melt into each other a little where they meet
                let sum: f32 = middles.iter().map(|&(mx, my, tall)| {
                    let d2 = apart(x, mx).powi(2) + apart(y, my).powi(2);
                    (12.0 * tall * (1.0 - d2 / 0.62).max(0.0).sqrt()).exp() - 1.0
                }).sum();
                (sum + 1.0).ln() / 12.2
            })
            .collect()
    };
    let (large, small) = (heads(6, 0x51f3), heads(13, 0x9a27));
    let texels: Vec<[u8; 4]> = large.iter().zip(&small).map(|(a, b)| [*a, *b, 0.0, 1.0].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
    let id = unsafe { rl::rlLoadTexture(texels.as_ptr().cast(), N as i32, N as i32, format, 1) };
    unsafe {
        let mut levels = 1;
        rl::rlGenTextureMipmaps(id, N as i32, N as i32, format, &mut levels);
    }
    smoothly(id, rl::RL_TEXTURE_FILTER_MIP_LINEAR, rl::RL_TEXTURE_WRAP_REPEAT);
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chapter::{within, Chapter},
        sim::Form,
    };
    use std::f32::consts::TAU;

    /// The gorge with Hero on the court at `(x, z)`, and the frog beside it out of the way.
    fn court(x: f32, z: f32) -> (Greybox, Mist) {
        let mut world = Greybox::new();
        world.put((x, z, ALTAR.2));
        world.foes.frogs[0].at = (60.0, 60.0, 0.0);
        (world, Mist::new())
    }

    fn waits(mist: &mut Mist, world: &Greybox, secs: f32) {
        (0..(secs / STEP) as usize).for_each(|_| mist.step(STEP, world));
    }

    /// Takes him along a line without the rules of the game.
    fn runs(mist: &mut Mist, world: &mut Greybox, (vx, vz): (f32, f32), secs: f32, dt: f32) {
        for _ in 0..(secs / dt).round() as usize {
            (world.hero.vx, world.hero.vz) = (vx, vz);
            world.hero.x += vx * dt;
            world.hero.z += vz * dt;
            mist.step(dt, world);
        }
    }

    #[test]
    fn it_covers_the_whole_court() {
        within(Chapter::Gorge, || {
            let (world, mut mist) = court(0.0, 48.0);
            // Whatever swell is passing: she makes up for what runs off.
            for _ in 0..8 {
                waits(&mut mist, &world, 3.0);
                for k in 0..200 {
                    let (a, r) = (k as f32 * 2.4, 7.6 * (k as f32 / 200.0).sqrt());
                    let (x, z) = (ALTAR.0 + a.cos() * r, ALTAR.1 + a.sin() * r);
                    let clear = (x - world.hero.x).hypot(z - world.hero.z) < 1.8 || (x - MOTHER.0).hypot(z - MOTHER.1) < 1.6;
                    assert!(clear || mist.deep(x, z) > 0.5 * Rule::DEPTH, "thin at ({x:.1}, {z:.1}): {}", mist.deep(x, z));
                }
            }
        });
    }

    /// The mean depth over half a minute at each spot: its direction in degrees, and how far out from the middle it is.
    fn usual(spots: &[(f32, f32)]) -> Vec<f32> {
        within(Chapter::Gorge, || {
            let (world, mut mist) = court(-2.0, 44.0);
            waits(&mut mist, &world, 10.0);
            let mut sums = vec![0.0; spots.len()];
            for _ in 0..30 {
                waits(&mut mist, &world, 1.0);
                for (sum, &(a, out)) in sums.iter_mut().zip(spots) {
                    let (s, c) = a.to_radians().sin_cos();
                    *sum += mist.deep(ALTAR.0 + c * out, ALTAR.1 + s * out) / 30.0;
                }
            }
            sums
        })
    }

    #[test]
    fn left_alone_it_runs_out_through_every_gap_and_is_soon_gone() {
        let at = |out: f32| usual(&ROADS.map(|(a, _)| (a, out)));
        let (near, far, last) = (at(RING + 0.3), at(RING + 1.3), at(LAST));
        for (k, (a, _)) in ROADS.iter().enumerate() {
            assert!(near[k] > 0.10, "road at {a}: {} m of it in the gap", near[k]);
            assert!(far[k] > 0.03 && far[k] < near[k], "road at {a}: {} m of it a metre on, {} in the gap", far[k], near[k]);
            assert!(last[k] < 0.02, "road at {a}: it ends in the air, {} m deep", last[k]);
        }
    }

    #[test]
    fn the_stones_and_the_banks_hold_it() {
        // Between two roads each, a metre behind the stones, where the land rises
        for (a, deep) in [127.0, 201.0, 325.0].into_iter().zip(usual(&[127.0, 201.0, 325.0].map(|a| (a, RING + 1.2)))) {
            assert!(deep < 0.03, "{deep} m of it lies on the bank at {a}");
        }
    }

    #[test]
    fn it_never_lies_still() {
        within(Chapter::Gorge, || {
            let (world, mut mist) = court(-2.0, 44.0);
            waits(&mut mist, &world, 12.0);
            for k in 0..24 {
                let (s, c) = (k as f32 * TAU / 24.0).sin_cos();
                let (x, z) = (ALTAR.0 + c * 7.0, ALTAR.1 + s * 7.0);
                let cell = (0..SIDE * SIDE).min_by(|&a, &b| { let d = |k: usize| { let p = place(k); (p.0 - x).hypot(p.1 - z) }; d(a).total_cmp(&d(b)) }).unwrap();
                let v = mist.cells[cell].v;
                let out = v[0] * c + v[1] * s;
                assert!((0.08..0.60).contains(&out), "it leaves at {out} m/s in the direction {k}");
            }
        });
    }

    #[test]
    fn it_never_hides_him() {
        within(Chapter::Gorge, || {
            let (mut world, mut mist) = court(-5.0, 46.0);
            for (v, secs) in [((0.0, 0.0), 8.0), ((4.0, 0.0), 1.5), ((0.0, 0.0), 0.5)] {
                runs(&mut mist, &mut world, v, secs, STEP);
                let deep = mist.deep(world.hero.x, world.hero.z);
                assert!(deep < 0.16, "{deep} m of it on him after {v:?}");
            }
        });
    }

    #[test]
    fn his_track_stays_open_for_a_while_and_closes() {
        within(Chapter::Gorge, || {
            let (mut world, mut mist) = court(-5.5, 46.0);
            waits(&mut mist, &world, 1.0);
            runs(&mut mist, &mut world, (5.0, 0.0), 1.6, STEP);
            let behind = (world.hero.x - 2.0, 46.0);
            let after = mist.deep(behind.0, behind.1);
            assert!(after < 0.6 * Rule::DEPTH, "two metres behind him it lies {after} deep again already");
            world.hero.x = 6.5;
            (world.hero.vx, world.hero.vz) = (0.0, 0.0);
            waits(&mut mist, &world, 7.0);
            assert!(mist.deep(behind.0, behind.1) > 0.8 * Rule::DEPTH, "it has not come back");
        });
    }

    #[test]
    fn wind_sweeps_wider_than_ink() {
        within(Chapter::Gorge, || {
            let bare = |form: Form| {
                let (mut world, mut mist) = court(-4.5, 46.5);
                world.hero.form = form;
                waits(&mut mist, &world, 3.0);
                mist.cells.iter().zip(&mist.bed).filter(|(c, bed)| bed.rest > 0.9 * Rule::DEPTH && c.deep < 0.4 * Rule::DEPTH).count() as f32 * CELL * CELL
            };
            let (ink, wind, water) = (bare(Form::Ink), bare(Form::Wind), bare(Form::Water));
            assert!(wind > 2.0 * ink, "{wind} m2 against {ink}");
            assert!(water <= ink * 1.1, "water slips through it: {water} against {ink}");
        });
    }

    #[test]
    fn it_shows_the_wind_of_the_frog_before_it_blows() {
        within(Chapter::Gorge, || {
            let (mut world, mut mist) = court(-6.0, 47.0);
            let f = &mut world.foes.frogs[0];
            (f.at, f.face, f.flat) = ((7.0, 44.0, ALTAR.2), (-1.0, 0.0), 0.0);
            // In the middle of its breath
            f.clock = (0..400).map(|k| k as f32 * 0.01).find(|&t| { f.clock = t; (0.7..1.0).contains(&f.puff()) && !f.blows() }).unwrap();
            waits(&mut mist, &world, 0.4);
            let flows = |mist: &Mist, x: f32| { let k = (0..SIDE * SIDE).min_by(|&a, &b| level({ let p = place(a); (p.0, p.1, 0.0) }, (x, 44.0, 0.0)).total_cmp(&level({ let p = place(b); (p.0, p.1, 0.0) }, (x, 44.0, 0.0)))).unwrap(); mist.cells[k].v[0] };
            assert!(flows(&mist, 5.6) > 0.3, "it is drawn towards its mouth: {}", flows(&mist, 5.6));
            let f = &mut world.foes.frogs[0];
            f.clock = (0..400).map(|k| k as f32 * 0.01).find(|&t| { f.clock = t; f.blows() }).unwrap();
            waits(&mut mist, &world, 0.7);
            assert!(flows(&mist, 4.0) < -2.0, "and blown away: {}", flows(&mist, 4.0));
            assert!(mist.deep(5.0, 44.0) < 0.6 * mist.deep(5.0, 47.5), "its wind leaves a lane");
        });
    }

    #[test]
    fn it_lays_bare_where_the_wind_rises() {
        within(Chapter::Gorge, || {
            let (mut world, mut mist) = court(-6.0, 47.0);
            world.story.woken = true;
            waits(&mut mist, &world, 4.0);
            assert!(mist.deep(ALTAR.0, ALTAR.1 + 0.3) < 0.12, "{}", mist.deep(ALTAR.0, ALTAR.1 + 0.3));
            assert!(mist.deep(5.0, 45.5) > 0.6 * Rule::DEPTH);
        });
    }

    #[test]
    fn the_pace_of_the_pictures_makes_no_difference() {
        within(Chapter::Gorge, || {
            let track = |fps: f32| {
                let (mut world, mut mist) = court(-5.5, 46.0);
                runs(&mut mist, &mut world, (4.0, 0.0), 2.0, 1.0 / fps);
                (0..6).map(|k| mist.deep(-4.0 + k as f32, 46.0)).collect::<Vec<_>>()
            };
            let usual = track(60.0);
            for fps in [20.0, 30.0, 120.0] {
                for (a, b) in track(fps).iter().zip(&usual) {
                    assert!((a - b).abs() < 0.10, "{fps} pictures a second: {a} against {b}");
                }
            }
        });
    }

    #[test]
    fn it_never_grows_without_end() {
        within(Chapter::Gorge, || {
            let (mut world, mut mist) = court(-4.0, 45.0);
            world.hero.form = Form::Wind;
            for k in 0..1800 {
                let a = k as f32 * 0.05;
                world.hero.x = ALTAR.0 + a.cos() * 5.0;
                world.hero.z = ALTAR.1 + a.sin() * 5.0;
                (world.hero.vx, world.hero.vz) = (-a.sin() * 9.0, a.cos() * 9.0);
                world.hero.impact = if k % 40 < 4 { 1.0 } else { 0.0 };
                mist.step(STEP, &world);
            }
            assert!(mist.cells.iter().all(|c| c.deep.is_finite() && c.deep >= 0.0 && c.v.iter().all(|v| v.abs() <= 6.0)));
        });
    }
}
