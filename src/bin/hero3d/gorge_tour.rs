//! Hero finds his own way through the greybox of chapter 2, from the south pool to the last door, without ever being set
//! down anywhere. The layout tests follow the same tour.
use super::{
    gorge_caves::doors,
    gorge_pilot::{be_taught, walk, Pilot},
    gorge_trail::{HEAP, MOUTHS, ROCK, SLOPES, SWEEPERS},
    gorge_world::Greybox,
    input::ActionInput,
    world_spec_ch2::{gorge, How, P, RIDES, STRETCHES},
};
use std::collections::{HashMap, VecDeque};

/// Every spot of the roads on a lattice of half a metre, layer by layer.
pub struct Lattice {
    tops: HashMap<(i32, i32), Vec<f32>>,
}

pub type Spot = (i32, i32, usize);

impl Lattice {
    pub const CELL: f32 = 0.5;

    pub fn new(unlocked: u8) -> Self {
        let mut tops: HashMap<(i32, i32), Vec<f32>> = HashMap::new();
        for l in gorge().layers.iter().filter(|l| l.unlock == 0 || unlocked & (1 << l.unlock) != 0) {
            let cells = |a: f32, b: f32, side: f32| ((a.min(b) - l.hw) / side).floor() as i32..=((a.max(b) + l.hw) / side).ceil() as i32;
            for i in cells(l.a.0, l.b.0, Self::CELL) {
                for j in cells(l.a.1, l.b.1, Self::CELL) {
                    let (y, out) = l.way(i as f32 * Self::CELL, j as f32 * Self::CELL);
                    let cell = tops.entry((i, j)).or_default();
                    if out <= 0.0 && !cell.iter().any(|t| (t - y).abs() < 0.02) {
                        cell.push(y);
                    }
                }
            }
        }
        Self { tops }
    }

    /// The spot under a foot at `y`, which steps up no higher than `up`.
    fn under(&self, i: i32, j: i32, y: f32, up: f32) -> Option<Spot> {
        let cell = self.tops.get(&(i, j))?;
        let best = (0..cell.len()).filter(|&k| cell[k] <= y + up).max_by(|&a, &b| cell[a].total_cmp(&cell[b]))?;
        Some((i, j, best))
    }

    pub fn spot(&self, p: P) -> Option<Spot> {
        self.under((p.0 / Self::CELL).round() as i32, (p.1 / Self::CELL).round() as i32, p.2, 0.4)
    }

    pub fn height(&self, s: Spot) -> f32 {
        self.tops[&(s.0, s.1)][s.2]
    }

    /// Everything within reach on foot and by falling, and over the links `use_link` lets him take.
    pub fn reach(&self, from: P, use_link: impl Fn(How) -> bool) -> HashMap<Spot, Option<Spot>> {
        let start = self.spot(from).expect("the start lies on a road");
        let mut seen = HashMap::from([(start, None)]);
        let mut queue = VecDeque::from([start]);
        while let Some(s) = queue.pop_front() {
            let (x, z, y) = (s.0 as f32 * Self::CELL, s.1 as f32 * Self::CELL, self.height(s));
            let mut next: Vec<Spot> = vec![];
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                // On foot no more than a step at a time; whoever steps over an edge falls.
                next.extend(self.under(s.0 + di, s.1 + dj, y, 0.5));
            }
            for l in &gorge().links {
                let near = |p: P| (p.0 - x).hypot(p.1 - z) < 1.3 && (p.2 - y).abs() < 0.6;
                // Through a door he simply walks, whichever way.
                if near(l.from) && (use_link(l.how) || l.how.is_door()) {
                    next.extend(self.spot(l.to));
                }
                if near(l.to) && l.how == How::Mouth {
                    next.extend(self.spot(l.from));
                }
                #[cfg(test)]
                if near(l.to) && (l.how.falls_back() || l.how.stays()) {
                    next.extend(self.spot(l.from));
                }
            }
            for n in next {
                if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(n) {
                    e.insert(Some(s));
                    queue.push_back(n);
                }
            }
        }
        seen
    }
}

#[derive(Clone, Copy, Debug)]
enum Leg {
    /// Through the mechanisms of a stretch.
    Along(&'static str),
    /// Only its steps from the first number up to the second.
    Part(&'static str, usize, usize),
    /// The mother of the winds teaches him.
    Learn,
    /// Past the last gate, and out of the gorge.
    Leave,
    /// On foot and by falling only.
    To(P),
    /// Press the button where he stands.
    Use(&'static str),
    /// To the far end of a shortcut one rides, and down it.
    Ride(&'static str),
}
use Leg::*;

/// The altar's south side, where the lantern L0 stands.
const HOME: P = STRETCHES[1].start;

const TOUR: &[Leg] = &[
    Along("H-01"), Along("H-02"), Along("坛→东"), Along("E-01"), Along("E-02"), Along("E-03"), Along("E-04"), Along("#5★ 瀑后五叶"),
    // Back through the ditch to the niche, and up the rest of the falls once more
    To((134.0, -10.0, 52.0)), Part("E-04", 6, 7), Along("E-05"), Ride("近路乙"), Along("E-02"), Use("近路甲"), To((31.0, 33.0, 10.5)), To(HOME),
    Along("坛→西"), Along("W-01"),
    // Up to the turntable, down through the skylight to the second ring, and up again: now the pillars have water
    Part("W-02", 0, 8), Along("天窗回洞"), Part("W-02", 0, 7), Part("W-02", 8, usize::MAX), Along("W-03"), Along("W-04"), Along("W-05"), Ride("近路丁"), To(HOME),
    Along("N-01"), Along("N-02"), Along("N-03"), Along("N-04"), Along("#14★ 风絮六环"), Ride("近路戊"), Learn, Along("X-01"), Leave,
];

enum Doing {
    Walk(VecDeque<P>),
    Follow(Pilot),
    Press,
    Carried,
    Learning,
}

pub struct Tour {
    legs: Vec<Leg>,
    leg: usize,
    /// What is left to do of this leg, first things first.
    todo: VecDeque<Doing>,
    begun: bool,
    stuck: f32,
    lost: String,
}

fn level(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// The wings in one of their six orders, without a crown: the first sprite, four of the east, four of the west, three of
/// the north-west, the one at the gate, home to be taught, and out.
#[cfg(test)]
pub fn crownless(order: [char; 3]) -> Tour {
    let mut legs = vec![Along("H-01"), Along("H-02")];
    for (n, wing) in order.into_iter().enumerate() {
        match wing {
            'E' => {
                // Up the first falls again, unless he is still there.
                if n > 0 {
                    legs.push(Along("H-02"));
                }
                legs.extend([Along("坛→东"), Along("E-01"), Along("E-02"), Along("E-03"), Along("E-04"), Along("E-05"), Ride("近路乙"), Along("E-02"), Use("近路甲"), To((31.0, 33.0, 10.5))]);
            }
            'W' => legs.extend([
                Along("坛→西"), Along("W-01"), Part("W-02", 0, 8), Along("天窗回洞"), Part("W-02", 0, 7), Part("W-02", 8, usize::MAX), Along("W-03"), Along("W-04"), Ride("近路丁"),
            ]),
            _ => legs.extend([Along("N-01"), Along("N-02"), Along("N-03"), Along("N-04"), Ride("近路戊")]),
        }
        legs.push(To(HOME));
    }
    // Up to the sprite at the gate and back
    legs.extend([Part("X-01", 0, 11), To(HOME), Learn, Along("X-01"), Leave]);
    Tour::through(legs)
}

impl Tour {
    pub fn new() -> Self {
        Self::through(TOUR.to_vec())
    }

    fn through(legs: Vec<Leg>) -> Self {
        Self { legs, leg: 0, todo: VecDeque::new(), begun: false, stuck: 0.0, lost: String::new() }
    }

    pub fn is_done(&self) -> bool {
        self.leg >= self.legs.len()
    }

    pub fn now(&self) -> String {
        self.legs.get(self.leg).map_or_else(|| "出峡".into(), |leg| match leg {
            Along(name) | Part(name, ..) | Use(name) | Ride(name) => name.to_string(),
            Learn => "归坛授风".into(),
            Leave => "越渊出峡".into(),
            To(_) => "步行返回".into(),
        })
    }

    /// Where he gave up.
    pub fn lost(&self) -> &str {
        &self.lost
    }

    /// The way on foot to `goal`, half a metre at a time.
    fn way(world: &Greybox, goal: P) -> Option<VecDeque<P>> {
        let hero = &world.hero;
        let lattice = Lattice::new(hero.unlocked_platforms);
        // Close to the rim of a road the lattice may have no spot right under him.
        let near = [(0.0, 0.0), (0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5), (0.5, 0.5), (-0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)];
        let start = near.map(|(dx, dz)| (hero.x + dx, hero.z + dz, hero.floor())).into_iter().find(|&p| lattice.spot(p).is_some())?;
        let seen = lattice.reach(start, |_| false);
        let mut spot = lattice.spot(goal)?;
        seen.get(&spot)?;
        let mut way = VecDeque::from([goal]);
        while let Some(Some(before)) = seen.get(&spot) {
            way.push_front((spot.0 as f32 * Lattice::CELL, spot.1 as f32 * Lattice::CELL, lattice.height(spot)));
            spot = *before;
        }
        // Inside the circle of an arm and at the foot of a rock there is no place to stop: on to the next beyond it.
        let near = |p: &P, q: P, r: f32| level(*p, q) < r && (p.2 - q.2).abs() < 2.0;
        way.retain(|p| {
            *p == goal || !SWEEPERS.iter().any(|s| near(p, s.at, s.reach + 0.9)) && !MOUTHS.iter().any(|m| m.rocks.iter().any(|&(x, z)| near(p, (x, z, m.from.2), ROCK + 0.6))) && !SLOPES.iter().any(|s| s.heaps().iter().any(|&h| near(p, h, HEAP + 0.6)))
        });
        // Where the way goes on far off, a door lies between: he has to go through it, and not only up to it.
        let gaps: Vec<usize> = (1..way.len()).filter(|&k| level(way[k - 1], way[k]) > 20.0).collect();
        for k in gaps.into_iter().rev() {
            if let Some(d) = doors().iter().filter(|d| !d.shaft).find(|d| level(d.at, way[k - 1]) < 1.6 && level(d.to, way[k]) < 1.6) {
                let (ax, az) = d.leads();
                way.insert(k, (d.at.0 + ax * 1.6, d.at.1 + az * 1.6, d.at.2));
                way.insert(k, d.at);
            }
        }
        Some(way)
    }

    fn follow(world: &Greybox, name: &str, first: usize, last: usize) -> Option<VecDeque<Doing>> {
        let k = STRETCHES.iter().position(|s| s.name == name)?;
        Some(VecDeque::from([Doing::Walk(Self::way(world, Pilot::place(k, first))?), Doing::Follow(Pilot::part(k, first, last))]))
    }

    fn begin(&mut self, world: &Greybox) -> Option<()> {
        self.todo = match self.legs[self.leg] {
            Along(name) => Self::follow(world, name, 0, usize::MAX)?,
            Part(name, first, last) => Self::follow(world, name, first, last)?,
            Learn => VecDeque::from([Doing::Learning]),
            Leave => VecDeque::from([Doing::Walk(Self::way(world, (8.0, -23.4, 26.0))?)]),
            To(goal) => VecDeque::from([Doing::Walk(Self::way(world, goal)?)]),
            Use(_) => VecDeque::from([Doing::Press, Doing::Carried]),
            Ride(name) => {
                let ride = RIDES.iter().find(|r| r.name == name)?;
                VecDeque::from([Doing::Walk(Self::way(world, ride.way[0])?), Doing::Press, Doing::Carried])
            }
        };
        self.begun = true;
        Some(())
    }

    /// What he does next, or `None` when he has arrived or does not get on.
    pub fn next(&mut self, world: &Greybox, dt: f32) -> Option<ActionInput> {
        loop {
            if self.is_done() {
                return None;
            }
            // Nobody moves while a scene plays.
            if world.story.scene.is_some() || world.passage.is_on() {
                self.stuck = 0.0;
                return Some(ActionInput::default());
            }
            if !self.begun {
                self.begin(world)?;
            }
            self.stuck += dt;
            if self.stuck > 12.0 && !world.is_carried() && !matches!(self.todo.front(), Some(Doing::Follow(_))) {
                self.lost = format!("on foot in {:?}", self.legs[self.leg]);
                return None;
            }
            let hero = &world.hero;
            let here = (hero.x, hero.z, hero.floor());
            match self.todo.front_mut() {
                None => (self.leg, self.begun) = (self.leg + 1, false),
                Some(Doing::Walk(way)) => {
                    let Some(&goal) = way.front() else {
                        self.todo.pop_front();
                        continue;
                    };
                    // Knocked off the road he looks for a new way from where he has landed.
                    if hero.height <= 0.0 && goal.2 > here.2 + 1.2 && !world.is_carried() {
                        if let Some(anew) = way.back().and_then(|&end| Self::way(world, end)).filter(|anew| anew.front().is_some_and(|p| p.2 < here.2 + 1.2)) {
                            *way = anew;
                            return Some(ActionInput::default());
                        }
                    }
                    let d = level(here, goal);
                    // On the far side of a door what lay before it is done.
                    if d > 20.0 && way.len() > 1 {
                        way.pop_front();
                        continue;
                    }
                    if d < 0.4 && hero.height <= 0.0 {
                        way.pop_front();
                        self.stuck = 0.0;
                        continue;
                    }
                    return Some(walk(world, goal));
                }
                Some(Doing::Learning) => match be_taught(world) {
                    Some(action) => return Some(action),
                    None => {
                        self.todo.pop_front();
                    }
                },
                Some(Doing::Follow(pilot)) => {
                    if let Some(action) = pilot.next(world, dt) {
                        return Some(action);
                    }
                    if !pilot.is_done() {
                        self.lost = pilot.describe();
                        return None;
                    }
                    self.todo.pop_front();
                }
                Some(Doing::Press) => {
                    self.todo.pop_front();
                    return Some(ActionInput { interact_pressed: true, ..Default::default() });
                }
                Some(Doing::Carried) => {
                    if world.is_carried() {
                        self.stuck = 0.0;
                        return Some(ActionInput::default());
                    }
                    self.todo.pop_front();
                }
            }
            self.stuck = 0.0;
        }
    }
}
