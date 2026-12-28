//! Holds the models themselves against what the game believes about them: Hero stands where their upper side is, their
//! feet are in the ground, and whatever hides him makes way for the view. The shapes come out of the files that the
//! game loads.
use super::{
    critters,
    encounters::{BeetleMode, Encounters},
    garden::drawn_ground,
    glb,
    gouache::{terrain_occludes_hero, PropInstance},
    pose::Posed,
    save::Save,
    scene::terrain,
    scenery,
    sim::Hero,
    view,
    water_fx::CURRENT,
    works::{self, Works},
    world_spec::{world_spec, PlatformKind, SolidPlatform},
    wpe::{ch1_layout, prop_spec, static_deck_floor, PropKind},
};
use raylib_sys::{Matrix, Vector3 as V};
use std::{collections::{HashMap, HashSet}, sync::OnceLock};

/// The triangles of a model in its own metres.
fn shape(kind: PropKind) -> &'static [[V; 3]] {
    static SHAPES: OnceLock<HashMap<&'static str, Vec<[V; 3]>>> = OnceLock::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props");
    let shapes = SHAPES.get_or_init(|| {
        let read = |file: &'static str| (file, glb::read(&std::fs::read(folder.join(file)).unwrap()).unwrap().faces().collect());
        super::wpe::PROP_PHYSICS.iter().map(|spec| read(spec.glb)).collect()
    });
    &shapes[prop_spec(kind).glb]
}

/// One model as it stands in the valley.
struct Stands {
    kind: PropKind,
    m: Matrix,
    at: V,
    cull: f32,
    drawn: PropInstance,
}

impl Stands {
    fn new(kind: PropKind, m: Matrix, cull: f32, drawn: PropInstance) -> Self {
        Self { kind, m, at: V::new(m.m12, m.m13, m.m14), cull, drawn }
    }

    fn of(p: &Posed) -> Self {
        Self::new(p.kind, p.matrix(), p.cull, PropInstance::from(*p))
    }

    /// A point or, for `w = 0`, a way of the world in the model's own metres.
    fn inside(&self, p: V, w: f32) -> V {
        let m = &self.m;
        let (x, y, z) = (V::new(m.m0, m.m1, m.m2), V::new(m.m4, m.m5, m.m6), V::new(m.m8, m.m9, m.m10));
        let (p, size) = (p - self.at * w, x.dot(y.cross(z)));
        V::new(p.dot(y.cross(z)) / size, p.dot(z.cross(x)) / size, p.dot(x.cross(y)) / size)
    }

    fn outside(&self, p: V) -> V {
        let m = &self.m;
        self.at + V::new(m.m0, m.m1, m.m2) * p.x + V::new(m.m4, m.m5, m.m6) * p.y + V::new(m.m8, m.m9, m.m10) * p.z
    }

    /// Middle and radius of a ball around it.
    fn ball(&self) -> (V, f32) {
        static BALLS: OnceLock<HashMap<&'static str, (V, f32)>> = OnceLock::new();
        let balls = BALLS.get_or_init(|| {
            let ball = |kind: PropKind| {
                let points = || shape(kind).iter().flatten();
                let (low, high) = points().fold((V::new(9e9, 9e9, 9e9), V::new(-9e9, -9e9, -9e9)), |(l, h), p| (l.min(*p), h.max(*p)));
                let middle = (low + high) * 0.5;
                (middle, points().map(|p| (*p - middle).length()).fold(0.0, f32::max))
            };
            super::wpe::PROP_PHYSICS.iter().map(|spec| (spec.glb, ball(spec.kind))).collect()
        });
        let (m, (middle, radius)) = (&self.m, balls[prop_spec(self.kind).glb]);
        let long = |x: f32, y: f32, z: f32| V::new(x, y, z).length();
        (self.outside(middle), radius * long(m.m0, m.m1, m.m2).max(long(m.m4, m.m5, m.m6)).max(long(m.m8, m.m9, m.m10)))
    }

    /// Where along `way` from `from`, as a share of it, the model is hit first.
    fn hit(&self, from: V, way: V) -> Option<f32> {
        let (from, way) = (self.inside(from, 1.0), self.inside(way, 0.0));
        shape(self.kind).iter().filter_map(|face| cut(face, from, way)).reduce(f32::min)
    }
}

/// Where along `way` from `from`, as a share of it, a triangle is hit.
fn cut(&[a, b, c]: &[V; 3], from: V, way: V) -> Option<f32> {
    let (e, f) = (b - a, c - a);
    let across = way.cross(f);
    let size = e.dot(across);
    if size.abs() < 1e-9 {
        return None;
    }
    let to = from - a;
    let u = to.dot(across) / size;
    let over = to.cross(e);
    let v = way.dot(over) / size;
    let t = f.dot(over) / size;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)).then_some(t)
}

/// The valley when everything in it is solved: logs lie, the dock is up.
fn solved() -> Encounters {
    let mut enc = Encounters::new();
    enc.east_log_kicked = [true; 3];
    enc.west_wheel_debris_cleared = true;
    enc.west_sluice_opened = true;
    enc.west_waterwheel_active = true;
    enc.works = Works::settled(&enc);
    enc
}

/// All that stands still, and all that `works` moves.
fn everything(enc: &Encounters) -> Vec<Stands> {
    let still = ch1_layout().placements.iter().map(|p| Stands::new(p.kind, p.matrix(), p.cull_radius, PropInstance::from(p)));
    let moving = works::parts(enc).map(|p| Stands::of(&p));
    still.chain(moving).collect()
}

/// Height of the uppermost surface of the models `all` at `(x, z)`, below `from`.
fn top_of(all: &[&Stands], x: f32, z: f32, from: f32) -> Option<f32> {
    const DEEP: f32 = 6.0;
    let near = all.iter().filter(|s| (s.at.x - x).hypot(s.at.z - z) < s.cull + 0.5);
    near.filter_map(|s| s.hit(V::new(x, from, z), V::new(0.0, -DEEP, 0.0))).reduce(f32::min).map(|t| from - DEEP * t)
}

/// Where Hero's sole comes to rest at `(x, z)` when he comes from `sole`.
fn floor(enc: &Encounters, x: f32, z: f32, sole: f32) -> f32 {
    let ground = world_spec().support_below(x, z, sole, 0xFF).0;
    [static_deck_floor(x, z, sole), enc.works_floor(x, z, sole)].into_iter().flatten().fold(ground, f32::max)
}

fn on_deck(p: &SolidPlatform, u: f32, v: f32) -> (f32, f32) {
    let (s, c) = p.yaw.sin_cos();
    (p.x + c * u - s * v, p.z + s * u + c * v)
}

fn grid(half: [f32; 2], step: f32) -> impl Iterator<Item = (f32, f32)> {
    let n = half.map(|h| (h / step) as i32);
    (-n[0]..=n[0]).flat_map(move |i| (-n[1]..=n[1]).map(move |j| (i as f32 * step, j as f32 * step)))
}

/// Compares floor and model at all those places: the middle one must fit within 2 cm, nine in ten within 6 cm, none may
/// be off by more than `worst`, and no more than that share of the places may lie over a gap.
fn fits(name: &str, enc: &Encounters, all: &[&Stands], places: impl Iterator<Item = (f32, f32)>, from: f32, worst: f32, gaps: f32) -> Result<(), String> {
    let (mut off, mut open, mut count) = (Vec::new(), 0, 0);
    for (x, z) in places {
        count += 1;
        match top_of(all, x, z, from + 1.0) {
            Some(top) if top > from - 0.35 => off.push(floor(enc, x, z, top + 0.05) - top),
            _ => open += 1,
        }
    }
    off.sort_by(f32::total_cmp);
    if off.is_empty() {
        return Err(format!("{name}: no model there"));
    }
    let (low, middle, high) = (off[0], off[off.len() / 2], off[off.len() - 1]);
    let most = off[off.len() / 20].abs().max(off[off.len() - 1 - off.len() / 20].abs());
    let good = middle.abs() <= 0.02 && most <= 0.06 && low >= -worst && high <= worst && open as f32 <= gaps * count as f32;
    let what = format!("{name}: floor over model {low:.3} .. {middle:.3} .. {high:.3}, {open} of {count} open");
    if good { Ok(()) } else { Err(what) }
}

#[test]
fn hero_stands_on_what_he_sees() {
    let enc = solved();
    let all = everything(&enc);
    let of = |kind: PropKind| all.iter().filter(|s| s.kind == kind).collect::<Vec<_>>();
    let ws = world_spec();
    let mut wrong: Vec<String> = Vec::new();
    let mut hold = |result: Result<(), String>| wrong.extend(result.err());

    for p in &ws.platforms {
        let name = format!("{:?} at ({:.0}, {:.0})", p.kind, p.x, p.z);
        let (kind, half, worst, gaps) = match p.kind {
            PlatformKind::LogBridge if p.unlock_id == 0 => (PropKind::SaddleBridge, [p.rx - 0.3, 1.0], 0.12, 0.10),
            PlatformKind::LogBridge => (PropKind::ShortcutLog, [p.rx - 1.2, 0.15], 0.08, 0.0),
            PlatformKind::RootBridge => (PropKind::RootBridge, [p.rx - 0.3, 1.4], 0.13, 0.05),
            PlatformKind::RockPillar => (PropKind::MossPillar, [0.7, 0.7], 0.06, 0.0),
            PlatformKind::FloatingDock => (PropKind::MossDock, [2.1, 1.7], 0.23, 0.0),
            _ => continue,
        };
        let places = grid(half, 0.23).map(|(u, v)| on_deck(p, u, v));
        hold(fits(&name, &enc, &of(kind), places, p.top_y, worst, gaps));
    }
    for fp in &enc.fragile_pillars {
        let places = grid([0.7, 0.7], 0.2).map(|(u, v)| (fp.x + u, fp.z + v));
        hold(fits("Fragile pillar", &enc, &of(PropKind::MossPillar), places, fp.top_y, 0.06, 0.0));
    }
    for &(x, z) in &ws.nw_music_pads {
        let places = grid([0.6, 0.6], 0.2).map(|(u, v)| (x + u, z + v));
        hold(fits("Chime pad", &enc, &of(PropKind::ChimePad), places, terrain(x, z) + 0.25, 0.05, 0.0));
    }
    let (x, z) = ws.nw_music_center;
    let places = grid([0.6, 0.6], 0.2).map(|(u, v)| (x + u, z + v));
    hold(fits("Capstone", &enc, &of(PropKind::ChimeCapstone), places, terrain(x, z) + 0.2, 0.05, 0.0));

    // The ramp that Hero walks up touches every nosing and lies nowhere under a tread.
    for f in &ws.flights {
        let (s, c) = f.yaw.sin_cos();
        for v in [-1.1, 0.0, 1.1] {
            let steps = (f.run / 0.05) as usize;
            let gaps: Vec<f32> = (2..steps - 1)
                .filter_map(|k| {
                    let u = k as f32 * 0.05;
                    let (x, z) = (f.x + c * u - s * v, f.z + s * u + c * v);
                    let top = top_of(&of(PropKind::StairFlight), x, z, f.y + f.rise + 0.4)?;
                    Some(floor(&enc, x, z, top + 0.3) - top)
                })
                .collect();
            let lowest = gaps.iter().copied().fold(f32::INFINITY, f32::min);
            let per_tread: Vec<f32> = gaps.chunks(9).map(|g| g.iter().copied().fold(f32::INFINITY, f32::min)).collect();
            if lowest < -0.06 || per_tread.iter().any(|&g| g > 0.12) {
                hold(Err(format!("Flight at ({:.1}, {:.1}) {v}: {per_tread:.3?}", f.x, f.z)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn walls_and_machines_have_their_feet_in_the_ground() {
    use PropKind::*;
    let all = everything(&Encounters::new());
    let mut hangs = Vec::new();
    for (own, s) in all.iter().enumerate() {
        if !matches!(s.kind, RuinWall | SnowWall | RootCitadel | StairFlight | SluiceGate | SlalomGate | Bramble | StoneCage | IceCrystal) {
            continue;
        }
        // A flight of steps begins on the last tread of the one below.
        let others: Vec<_> = all.iter().enumerate().filter(|&(k, o)| k != own && o.kind == StairFlight && s.kind == StairFlight).map(|(_, o)| o).collect();
        // What of it lies lowest, looked at in squares of half a metre
        let faces = shape(s.kind);
        let tall = prop_spec(s.kind).bounds_m[1];
        let mut lowest: HashMap<(i32, i32), (f32, V)> = HashMap::new();
        for p in faces.iter().flatten() {
            let q = s.outside(*p);
            let mut over = q.y - drawn_ground(q.x, q.z);
            if over > 0.05 && p.y < 0.05 * tall && !others.is_empty() {
                over = over.min(q.y - top_of(&others, q.x, q.z, q.y + 1.0).unwrap_or(f32::NEG_INFINITY));
            }
            let cell = lowest.entry(((q.x / 0.5).floor() as i32, (q.z / 0.5).floor() as i32)).or_insert((f32::INFINITY, *p));
            if over < cell.0 {
                *cell = (over, *p);
            }
        }
        // Only where the model has a foot: not under an arch, a cap of snow or a branch
        let foot = |p: &V| p.y < if s.kind == RootCitadel { 0.0 } else { 0.05 * tall };
        // The stones in front stand out a little over the tread below.
        let most = if s.kind == StairFlight { 0.15 } else { 0.05 };
        let worst = lowest.values().filter(|(_, p)| foot(p)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((gap, at)) = worst.filter(|(gap, _)| *gap > most) {
            hangs.push(format!("{:?} at ({:.1}, {:.1}) hangs {gap:.2} m over the ground at {at:.2?}", s.kind, s.at.x, s.at.z));
        }
    }
    assert!(hangs.is_empty(), "{}", hangs.join("\n"));
}

#[test]
fn whatever_hides_hero_makes_way_for_the_view() {
    let enc = solved();
    let all = everything(&enc);
    let (mut hidden, mut lost) = (0, Vec::new());
    // Metres in a row that a model hides him without making way: behind something thin he is gone for a moment only.
    let mut row = vec![0; all.len()];
    for t in world_spec().trails.iter().filter(|t| t.walkable && t.length_2d() > 0.1) {
        let n = t.length_2d().ceil() as usize;
        for k in 0..n {
            let f = k as f32 / n as f32;
            let (x, z) = (t.ax + (t.bx - t.ax) * f, t.az + (t.bz - t.az) * f);
            let feet = floor(&enc, x, z, terrain(x, z) + 0.3);
            let (cam, _) = view::camera([x, feet + 0.34, z], 0.0, 1.6);
            let hero = V::new(x, feet + 0.36, z);
            if terrain_occludes_hero(hero, cam.position) {
                continue;
            }
            let to_hero = hero - cam.position;
            let blocks = |s: &Stands| {
                let (at, radius) = s.ball();
                let along = ((at - cam.position).dot(to_hero) / to_hero.dot(to_hero)).clamp(0.0, 1.0);
                if (cam.position + to_hero * along - at).length() > radius + 0.3 {
                    return false;
                }
                // Neither his middle nor the top of his head can be seen.
                [0.0, 0.22].iter().all(|&up| s.hit(cam.position, to_hero * 0.985 + V::new(0.0, up, 0.0)).is_some())
            };
            for (s, row) in all.iter().zip(&mut row) {
                let hides = blocks(s);
                hidden += hides as usize;
                *row = if hides && !s.drawn.hides_hero(feet, cam.position, to_hero) { *row + 1 } else { 0 };
                if *row > 1 {
                    lost.push(format!("{:?} at ({:.1}, {:.1}, {:.1}) hides him at ({x:.1}, {feet:.1}, {z:.1})", s.kind, s.at.x, s.at.y, s.at.z));
                }
            }
        }
    }
    assert!(hidden > 10, "The hollow tree alone hides more of its lane: {hidden}");
    assert!(lost.is_empty(), "{} of {hidden}:\n{}", lost.len(), lost.join("\n"));
}

#[test]
fn the_droplet_waits_on_the_drums() {
    let (top, sprite) = (scenery::drums_stand(), &world_spec().sprites[3]);
    assert!((top.x - sprite.x).hypot(top.z - sprite.z) < 0.1 && (sprite.y_hint - top.y).abs() < 0.08, "{top:?}, droplet at {}", sprite.y_hint);
}

// ---------------------------------------------------------------------------------------------------------------------
// Motion: nothing pops up, vanishes or leaps in plain sight
// ---------------------------------------------------------------------------------------------------------------------

const TICK: f32 = 1.0 / 60.0;
fn moving(enc: &Encounters) -> Vec<Posed> {
    works::parts(enc).chain(critters::parts(enc)).collect()
}

/// Every so many corners of its model, in the world.
fn corners(p: &Posed, every: usize) -> impl Iterator<Item = V> + '_ {
    shape(p.kind).iter().flatten().step_by(every).map(|c| p.point([c.x, c.y, c.z]))
}

/// Height of the ground there, or of the water over it.
fn surface(x: f32, z: f32) -> f32 {
    let wet = world_spec().water_bodies.iter().filter(|w| w.sdf(x, z) < 0.0).map(|w| w.level).fold(f32::MIN, f32::max);
    drawn_ground(x, z).max(wet)
}

/// Whether it is there and yet cannot be seen: it is tiny, or the ground or the water has closed over it.
fn is_out_of_sight(p: &Posed) -> bool {
    let (mut high, mut low, mut far) = (f32::MIN, V::new(9e9, 9e9, 9e9), V::new(-9e9, -9e9, -9e9));
    for c in corners(p, 2) {
        high = high.max(c.y - surface(c.x, c.z));
        (low, far) = (low.min(c), far.max(c));
    }
    high < 0.02 || (far - low).length() < 0.12
}

/// The valley in the moment in which Hero sets everything in it going at once.
fn all_set_going() -> Encounters {
    let mut enc = Encounters::new();
    ["logs", "wheel", "spring", "bramble", "cage", "rings", "slalom", "chimes", "gates", "pillars"]
        .into_iter()
        .for_each(|what| enc.solve(what));
    enc
}

/// Lets it all go on for `secs` with Hero far away by the pool, and shows `look` what moves before and after each tick.
fn play(enc: &mut Encounters, secs: f32, mut look: impl FnMut(&[Posed], &[Posed])) {
    let mut hero = Hero::new();
    hero.teleport_to(0.0, 2.8);
    let mut before = moving(enc);
    for _ in 0..(secs / TICK) as usize {
        enc.step(TICK, &mut hero, [0.0; 2], &mut |_| {});
        let now = moving(enc);
        look(&before, &now);
        before = now;
    }
}

#[test]
fn nothing_pops_up_vanishes_or_leaps_in_plain_sight() {
    let count = |all: &[Posed], kind: PropKind| all.iter().filter(|p| p.kind == kind).count();
    let (mut wrong, mut came, mut went) = (Vec::new(), 0, 0);
    // How far each part moved in the last two ticks, by kind and by its place among its kind
    let mut history: HashMap<(PropKind, usize), [f32; 2]> = HashMap::new();
    let mut look = |before: &[Posed], now: &[Posed]| {
        for (old, new, coming) in [(before, now, false), (now, before, true)] {
            let kinds: HashSet<PropKind> = old.iter().map(|p| p.kind).filter(|&k| count(new, k) < count(old, k)).collect();
            for kind in kinds {
                // Which of its kind it is does not matter, as long as enough of them are still small or hidden.
                let (gone, hidden) = (count(old, kind) - count(new, kind), old.iter().filter(|p| p.kind == kind && is_out_of_sight(p)).count());
                if hidden < gone {
                    wrong.push(format!("{kind:?} {} in plain sight", if coming { "pops up" } else { "vanishes" }));
                }
                *if coming { &mut came } else { &mut went } += gone;
            }
        }
        let mut nth: HashMap<PropKind, usize> = HashMap::new();
        for p in now {
            let k = nth.entry(p.kind).or_default();
            *k += 1;
            if count(before, p.kind) != count(now, p.kind) {
                continue;
            }
            let old = before.iter().filter(|q| q.kind == p.kind).nth(*k - 1).expect("as many as before");
            let every = shape(p.kind).len() / 6 + 1;
            let far = corners(old, every).zip(corners(p, every)).map(|(a, b)| (b - a).length()).fold(0.0, f32::max);
            let [first, second] = history.entry((p.kind, *k)).or_insert([far, far]);
            // Much farther in one tick than in the one before and in the one after
            if *second > 0.05 + 2.0 * first.max(far) {
                wrong.push(format!("{:?} {k} leaps {second:.2} m between {first:.2} and {far:.2}", p.kind));
            }
            (*first, *second) = (*second, far);
        }
    };
    let mut enc = all_set_going();
    play(&mut enc, 5.0, &mut look);
    // Time for the dash runs out.
    enc.west_rings_timer = 0.2;
    play(&mut enc, 1.5, &mut look);
    wrong.dedup();
    assert!(came >= 16 && went >= 19, "Eight rings with wreath and drops each, jam, bramble and cage: {came} came, {went} went");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_loaded_game_finds_everything_where_it_came_to_rest() {
    let mut enc = all_set_going();
    // The dash and the slalom are over when the game is left.
    (enc.west_rings_active, enc.east_slalom_active, enc.east_slalom_completed) = (false, false, true);
    play(&mut enc, 12.0, |_, _| {});
    let (mut save, mut loaded) = (Save::default(), Encounters::new());
    enc.write_to_save(&mut save);
    loaded.restore_from_save(&save);
    // The clock starts anew, and the wheel turns on from its first position.
    (loaded.timer, loaded.west_waterwheel_spin) = (enc.timer, enc.west_waterwheel_spin);
    let (rest, found): (Vec<_>, Vec<_>) = (works::parts(&enc).collect(), works::parts(&loaded).collect());
    assert!(rest.iter().map(|p| p.kind).eq(found.iter().map(|p| p.kind)), "other parts are there after loading");
    let mut wrong = Vec::new();
    for (a, b) in rest.iter().zip(&found) {
        let every = shape(a.kind).len() / 6 + 1;
        let far = corners(a, every).zip(corners(b, every)).map(|(a, b)| (b - a).length()).fold(0.0, f32::max);
        if far > 0.01 {
            wrong.push(format!("{:?} stands {far:.2} m elsewhere after loading", a.kind));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The way every line of sight comes from, the camera being far away.
fn to_camera() -> V {
    V::new(view::CAM_DIR_X, view::CAM_DIR_Y, view::CAM_DIR_Z).normalize()
}

#[test]
fn a_beetle_draws_in_head_and_legs_before_they_vanish() {
    let mut enc = Encounters::new();
    let limbs = |kind: PropKind| matches!(kind, PropKind::BeetleHead | PropKind::BeetleLegsA | PropKind::BeetleLegsB);
    for turn in 0..12 {
        enc.beetles.truncate(1);
        let b = &mut enc.beetles[0];
        (b.mode, b.tucked, b.yaw, b.vx, b.vz) = (BeetleMode::ShellIdle, 0.0, turn as f32 * std::f32::consts::FRAC_PI_6, 0.0, 0.0);
        let mut last = Vec::new();
        for _ in 0..60 {
            critters::tuck(&mut enc.beetles[0], 1.0, TICK);
            let now: Vec<Posed> = critters::parts(&enc).filter(|p| limbs(p.kind) || p.kind == PropKind::BeetleShell).collect();
            if !now.iter().any(|p| limbs(p.kind)) {
                break;
            }
            last = now;
        }
        let shell = Stands::of(last.iter().find(|p| p.kind == PropKind::BeetleShell).expect("the shell stays"));
        assert!(critters::parts(&enc).all(|p| !limbs(p.kind)), "it never draws them in for good");
        let (mut seen, mut all) = (0, 0);
        for c in last.iter().filter(|p| limbs(p.kind)).flat_map(|p| corners(p, 3)) {
            all += 1;
            seen += (c.y > drawn_ground(c.x, c.z) + 0.01 && shell.hit(c, to_camera() * 2.0).is_none()) as usize;
        }
        assert!(seen * 200 < all, "Turned by {turn} twelfths, {seen} of {all} corners of head and legs are still in sight when they vanish");
    }
}

#[test]
fn the_petals_make_up_the_closed_bud() {
    let mut enc = Encounters::new();
    let of_buds = |kind: PropKind| matches!(kind, PropKind::BurrBud | PropKind::BudPetal | PropKind::BudSepals | PropKind::BudPollen);
    enc.burr_buds.truncate(1);
    let near = (1.0, 0.0);
    let (mut whole, mut parts) = (Vec::new(), Vec::new());
    for _ in 0..90 {
        let body = enc.burr_buds[0];
        enc.bud_moods[0].step(&body, near, 1.0, true, TICK);
        let now: Vec<Posed> = critters::parts(&enc).filter(|p| of_buds(p.kind)).collect();
        if now.len() > 1 {
            parts = now;
            break;
        }
        whole = now;
    }
    assert_eq!((whole.len(), parts.len()), (1, 7), "sepals, pollen and five petals take the place of the bud");
    // As far as it reaches in every direction, seen from its middle
    let reach = |all: &[Posed], way: V| all.iter().flat_map(|p| corners(p, 1)).map(|c| c.dot(way)).fold(f32::MIN, f32::max);
    for k in 0..40 {
        let (up, around) = (1.0 - (2 * k + 1) as f32 / 40.0, k as f32 * 2.3999632);
        let out = (1.0 - up * up).sqrt();
        let way = V::new(out * around.cos(), up, out * around.sin());
        let (a, b) = (reach(&whole, way), reach(&parts, way));
        assert!((a - b).abs() < 0.07, "Towards {way:.2?} it leaps by {:.3} m when it opens", b - a);
    }
}

#[test]
fn a_beetle_walks_on_its_feet_and_never_drags_them() {
    let mut enc = Encounters::new();
    enc.beetles.truncate(1);
    let feet = |enc: &Encounters| {
        [PropKind::BeetleLegsA, PropKind::BeetleLegsB].map(|kind| {
            let legs = critters::parts(enc).find(|p| p.kind == kind).expect("it is out of its shell");
            let soles: Vec<V> = shape(kind).iter().flatten().filter(|c| c.y < 0.03).map(|c| legs.point([c.x, c.y, c.z])).collect();
            soles.iter().fold(V::new(0.0, 0.0, 0.0), |sum, p| sum + *p) * (1.0 / soles.len() as f32)
        })
    };
    let (mut slid, mut walked, mut changes, mut stood) = (0.0, 0.0, 0, 9);
    let mut before = feet(&enc);
    for _ in 0..60 * 12 {
        let (x, z) = (enc.beetles[0].x, enc.beetles[0].z);
        critters::patrol(&mut enc.beetles[0], TICK);
        let b = enc.beetles[0];
        let now = feet(&enc);
        let gone = (b.x - x).hypot(b.z - z);
        // While it walks at full speed one set of feet stands, and the body goes on over it.
        if (0.95 * TICK..1.05 * TICK).contains(&gone) {
            let moved = [0, 1].map(|k| (now[k].x - before[k].x).hypot(now[k].z - before[k].z));
            let stands = (moved[1] < moved[0]) as usize;
            changes += (stands != stood) as usize;
            stood = stands;
            slid += moved[stands];
            walked += gone;
        }
        before = now;
    }
    assert!(walked > 5.0 && changes > 10, "It walked {walked:.1} m and changed feet {changes} times");
    assert!(slid < 0.22 * walked, "Its feet slid {slid:.2} m while it walked {walked:.2} m");
}

#[test]
fn mushrooms_and_bouncers_carry_hero_where_he_sees_them() {
    let mut enc = Encounters::new();
    let (mut worst, mut deepest) = (0.0_f32, 1.0_f32);
    for i in 0..enc.shrooms.len() {
        enc.shrooms[i].pad.begin_compress();
        let rest = enc.shrooms[i].cap_top_y();
        for _ in 0..60 {
            enc.shrooms[i].pad.step(TICK, false);
            let sh = enc.shrooms[i];
            let cap = critters::parts(&enc).filter(|p| matches!(p.kind, PropKind::FrostMushroom | PropKind::Mushroom)).nth(i).expect("as many as there are states");
            let top = top_of(&[&Stands::of(&cap)], sh.x, sh.z, sh.base_y + 2.0).expect("there is a cap over its foot");
            worst = worst.max((top - sh.cap_top_y()).abs());
            deepest = deepest.min(sh.cap_top_y() - rest);
        }
    }
    assert!(worst < 0.05, "Sole and cap are {worst:.3} m apart");
    assert!(deepest < -0.10, "The caps hardly give way: {deepest:.3} m");
    // A bouncer gives way at once and swings out within a second.
    assert!((critters::pressed(0.06) - 1.0).abs() < 1e-3 && (60..=120).all(|k| critters::pressed(k as f32 * TICK).abs() < 0.02));
}

/// Models that are made to stand in one another.
fn belong_together(a: PropKind, b: PropKind) -> bool {
    use PropKind::*;
    let are = |x: PropKind, y: PropKind| (a, b) == (x, y) || (a, b) == (y, x);
    let rows = a == b && matches!(a, StairFlight | SocketCurb | RootBridge | MossPillar | Monolith | IceCrystal);
    let beetle = are(BeetleHead, BeetleShell)
        || are(BeetleLegsA, BeetleShell)
        || are(BeetleLegsB, BeetleShell)
        || are(Mushroom, BeetleShell)
        || are(IceCrystal, BeetleShell);
    let on_top = are(MossPillar, Mushroom)
        || are(SaddleBridge, ShortcutLog)
        || are(Monolith, MossyBoulder)
        || are(DewBasin, LilyPad)
        || are(Arch, CrackedSlab);
    rows || beetle || on_top || are(SlalomGate, SlalomIcicles) || are(Waterwheel, WheelForks) || are(DewRing, DewRingDrops)
}

/// How many edges of `a` run through a face of `b` above the ground.
fn crossings(a: &Stands, b: &Stands) -> usize {
    let bounds = |points: &mut dyn Iterator<Item = V>| points.fold((V::new(9e9, 9e9, 9e9), V::new(-9e9, -9e9, -9e9)), |(l, h), p| (l.min(p), h.max(p)));
    let overlap = |(l, h): (V, V), (m, i): (V, V)| l.x <= i.x && m.x <= h.x && l.y <= i.y && m.y <= h.y && l.z <= i.z && m.z <= h.z;
    // Everything in the metres of `b`; only what lies where the two may meet is looked at closely.
    let all = bounds(&mut shape(b.kind).iter().flatten().copied());
    let edges = shape(a.kind).iter().flat_map(|&[p, q, r]| [(p, q), (q, r), (r, p)]);
    let edges = edges.map(|(p, q)| (b.inside(a.outside(p), 1.0), b.inside(a.outside(q), 1.0)));
    let edges: Vec<(V, V)> = edges.filter(|&(p, q)| overlap((p.min(q), p.max(q)), all)).collect();
    let near = bounds(&mut edges.iter().flat_map(|&(p, q)| [p, q]));
    let faces: Vec<_> = shape(b.kind).iter().filter(|f| overlap(bounds(&mut f.iter().copied()), near)).collect();
    let over = |p: V| p.y - drawn_ground(p.x, p.z);
    let crossed = edges.iter().filter(|&&(p, q)| {
        faces.iter().filter_map(|f| cut(f, p, q - p)).any(|t| over(b.outside(p + (q - p) * t)) > 0.03)
    });
    crossed.count()
}

#[test]
fn no_model_stands_in_another() {
    let mut wrong = Vec::new();
    for secs in [0.0, 0.5, 1.6, 3.0] {
        let mut enc = if secs > 0.0 { all_set_going() } else { Encounters::new() };
        play(&mut enc, secs, |_, _| {});
        let mut all: Vec<Stands> = ch1_layout().placements.iter().map(|p| Stands::new(p.kind, p.matrix(), p.cull_radius, PropInstance::from(p))).collect();
        let still = all.len();
        all.extend(moving(&enc).iter().map(Stands::of));
        let balls: Vec<_> = all.iter().map(Stands::ball).collect();
        let meet = |i: usize, j: usize| (balls[i].0 - balls[j].0).length() < balls[i].1 + balls[j].1 && !belong_together(all[i].kind, all[j].kind);
        // What stands still does so at every moment.
        let pairs = (0..all.len()).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|&(i, j)| (secs == 0.0 || i >= still) && meet(i, j));
        for (i, j) in pairs {
            let (a, b) = (&all[i], &all[j]);
            let count = crossings(a, b) + crossings(b, a);
            // Blades of grass may brush each other.
            if count > if (a.kind, b.kind) == (PropKind::Silvergrass, PropKind::Silvergrass) { 40 } else { 0 } {
                wrong.push(format!("after {secs} s: {:?} at ({:.1}, {:.1}) and {:?} at ({:.1}, {:.1}), {count} edges", a.kind, a.at.x, a.at.z, b.kind, b.at.x, b.at.z));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_current_turns_the_wheel_about_its_axle() {
    let mut enc = Encounters::new();
    let wheel = |enc: &Encounters| works::parts(enc).find(|p| p.kind == PropKind::Waterwheel).expect("it is always there");
    let points = || shape(PropKind::Waterwheel).iter().flatten().map(|c| [c.x, c.y, c.z]);
    let still = wheel(&enc);
    let paddle = points().min_by(|a, b| still.point(*a).y.total_cmp(&still.point(*b).y)).unwrap();
    let before = still.point(paddle);
    enc.west_waterwheel_spin += 0.05;
    let way = wheel(&enc).point(paddle) - before;
    let [.., (ax, az), (bx, bz)] = CURRENT;
    let along = (way.x * (bx - ax) + way.z * (bz - az)) / (bx - ax).hypot(bz - az);
    assert!(along > 0.95 * way.length() && along > 0.04, "its lowest paddle moves {way:.3?}, the water {:.2?}", (bx - ax, bz - az));
    for turn in 0..24 {
        enc.west_waterwheel_spin = turn as f32 * 0.2618;
        let now = wheel(&enc);
        // The ends of its axle stay in the forks, and all of it keeps its distance from its middle.
        for p in points().step_by(7) {
            let (was, is) = (still.point(p), now.point(p));
            assert!(((was - still.frame.at).length() - (is - now.frame.at).length()).abs() < 1e-3);
            assert!(p[2].abs() < 0.55 || (is - now.point([0.0, 0.0, p[2]])).length() < 0.16, "the axle swings out at {p:.2?}");
        }
    }
}
