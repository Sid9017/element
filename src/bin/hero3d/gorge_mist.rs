//! The mist on the court of the altar: a shallow layer of cool cloud that the mother of the winds breathes out. It lies over all of
//! the paving, held by the ring of stones, and gives way to whatever moves in it.
//!
//! It is worked out as what it is, a thin layer a little heavier than the air: how thick it lies in each cell of a grid, and how it
//! flows. All numbers are those of `wpe::Mist`. Nothing here reaches back into the game. But it shows what else could not be seen:
//! the breath of the frog before it blows, the way its wind takes, and where the wind over the altar rises.
use super::{
    gorge_foes::{Frog, GUST, GUST_REACH},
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
use std::f32::consts::TAU;

/// Cells along one side of the grid, and how large they are.
pub const SIDE: usize = 96;
pub const CELL: f32 = 0.2;
/// The paving ends here, and here at the latest the mist does.
const FULL: f32 = 7.9;
const ENDS: f32 = 9.0;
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

pub struct Mist {
    cells: Vec<Cell>,
    rest: Vec<f32>,
    /// Cells the mist can be in.
    open: Vec<bool>,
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
    // Its rim lies in bays and tongues, none of which gets over the stones.
    let a = (z - ALTAR.1).atan2(x - ALTAR.0);
    let bays = 0.42 * (a * 5.0 + 0.7).sin() + 0.30 * (a * 9.0 + 2.1).sin() + 0.18 * (a * 17.0).sin();
    Rule::DEPTH * smooth(ENDS, FULL, out + bays * smooth(5.0, 7.5, out)) * smooth(9.25, 8.75, out) * (1.0 + 0.22 * smooth(3.6, 1.9, her))
}

impl Mist {
    pub fn new() -> Self {
        let rest: Vec<f32> = (0..SIDE * SIDE).map(|k| rest(place(k))).collect();
        let open = (0..SIDE * SIDE)
            .map(|k| {
                let (i, j) = (k % SIDE, k / SIDE);
                let p = place(k);
                (1..SIDE - 1).contains(&i) && (1..SIDE - 1).contains(&j) && level((p.0, p.1, 0.0), MOTHER) > HER
            })
            .collect();
        let cells = rest.iter().map(|&deep| Cell { deep, ..Default::default() }).collect();
        let mut mist = Self { cells, rest, open, left: 0.0, time: 0.0, impact: 0.0, turn: 0.0, rings: Vec::new(), texels: vec![[0; 4]; SIDE * SIDE] };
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
        let low = hero.floor() + hero.height - ALTAR.2;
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
                if away < reach && self.open[k] {
                    let way = if away > 1e-3 { [dx / away, dz / away] } else { [0.0; 2] };
                    act(&mut self.cells[k], way, away);
                }
            }
        }
    }

    /// Hero is in it: where he is there is no mist, what lies before him is pushed aside, and what is behind follows him.
    fn part(&mut self, hero: &Hero) {
        let low = hero.floor() + hero.height - ALTAR.2;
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

    /// The wind over the middle of the altar draws the mist in, winds it round and takes it up. Where it rises the paving lies bare.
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

    /// The layer runs down from where it is thick to where it is thin, carries itself along, and comes to rest.
    fn flow(&mut self) {
        let old = self.cells.clone();
        let at = |i: usize, j: usize| j * SIDE + i;
        // Its breath comes and goes with hers.
        let breath = 1.0 + 0.08 * (self.time * 1.05).sin();
        let slows = (-STEP / Rule::TIRES).exp();
        let comes = STEP / Rule::RETURNS;
        for j in 1..SIDE - 1 {
            for i in 1..SIDE - 1 {
                let k = at(i, j);
                if !self.open[k] {
                    continue;
                }
                let me = old[k];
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
                let high = |n: usize| if self.open[n] { old[n].deep - self.rest[n] * breath } else { me.deep - self.rest[k] * breath };
                let fall = [(high(k + 1) - high(k - 1)) / (2.0 * CELL), (high(k + SIDE) - high(k - SIDE)) / (2.0 * CELL)];
                let mut new = [mean(&|c| c.v[0]), mean(&|c| c.v[1])];
                for c in 0..2 {
                    new[c] = ((new[c] - Rule::PULL * fall[c] * STEP) * slows).clamp(-6.0, 6.0);
                }
                // What flows in and out over each of its four sides
                let over = |n: usize, c: usize, way: f32| {
                    if !self.open[n] {
                        return 0.0;
                    }
                    let pace = 0.5 * (me.v[c] + old[n].v[c]) * way;
                    pace * if pace > 0.0 { me.deep } else { old[n].deep }
                };
                let out = over(k + 1, 0, 1.0) + over(k - 1, 0, -1.0) + over(k + SIDE, 1, 1.0) + over(k - SIDE, 1, -1.0);
                let deep = me.deep - out * STEP / CELL;
                let deep = (deep + (self.rest[k] * breath - deep) * comes).clamp(0.0, 2.2 * Rule::DEPTH);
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
            self.texels[k] = [self.rest[k], 0.0, 0.0, 0.0].map(half);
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

/// The mist is painted as thin sheets one above the other, from the paving up. Each shows it wherever it reaches that high, so
/// whatever stands in it is hidden just as far as it stands in it.
pub struct Painted {
    sheets: Mesh,
    field: Texels,
    puffs: u32,
    paint: Material,
}

/// How many sheets, and how high the topmost lies.
fn sheets() -> (usize, f32) {
    (if quality::lite() { 5 } else { 18 }, if quality::lite() { 0.55 } else { 0.80 })
}

impl Painted {
    /// Needs the window.
    pub fn new(mist: &Mist) -> Self {
        let (count, tall) = sheets();
        let mut all = Triangles::default();
        const ROUND: usize = 40;
        for k in 0..count {
            let share = (k as f32 + 0.5) / count as f32;
            let on = |n: usize| {
                let (s, c) = (n as f32 * TAU / ROUND as f32).sin_cos();
                V::new(ALTAR.0 + c * 9.5, ALTAR.2 + 0.02 + share * tall, ALTAR.1 + s * 9.5)
            };
            let middle = V::new(ALTAR.0, ALTAR.2 + 0.02 + share * tall, ALTAR.1);
            for n in 0..ROUND {
                for p in [middle, on(n + 1), on(n)] {
                    all.lit(p, V::new(0.0, 1.0, 0.0), Color::WHITE, [share, 0.0]);
                }
            }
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
    fn it_covers_the_paving_and_nothing_else() {
        within(Chapter::Gorge, || {
            let (world, mut mist) = court(0.0, 48.0);
            waits(&mut mist, &world, 6.0);
            for k in 0..200 {
                let (a, r) = (k as f32 * 2.4, 7.6 * (k as f32 / 200.0).sqrt());
                let (x, z) = (ALTAR.0 + a.cos() * r, ALTAR.1 + a.sin() * r);
                let clear = (x - world.hero.x).hypot(z - world.hero.z) < 1.8 || (x - MOTHER.0).hypot(z - MOTHER.1) < 1.6;
                assert!(clear || mist.deep(x, z) > 0.7 * Rule::DEPTH, "bare at ({x:.1}, {z:.1}): {}", mist.deep(x, z));
            }
            for k in 0..32 {
                let (s, c) = (k as f32 * TAU / 32.0).sin_cos();
                assert!(mist.deep(ALTAR.0 + c * 9.45, ALTAR.1 + s * 9.45) < 0.03, "it stays behind the stones");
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
                mist.cells.iter().zip(&mist.rest).filter(|(c, rest)| **rest > 0.9 * Rule::DEPTH && c.deep < 0.4 * Rule::DEPTH).count() as f32 * CELL * CELL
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
