//! The story of chapter 2 without a word: he comes up out of the pool, the wind sprites fly home, the mother of the winds
//! wakes and teaches him, and he leaves over the last chasm. While a scene plays, the gorge holds its breath.
use super::{
    gorge_world::ALTAR,
    world_spec::smooth,
    world_spec_ch2::{gorge, Step, P},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Up out of the south pool, and a look ahead to the altar and the first sprite over its falls.
    Enters,
    /// Enough of her children are home, wherever he is: she opens her eyes, and the wind rises over the altar.
    Wakes,
    /// He has lit a lantern.
    Lights,
    /// Close to her: five strands of wind, and he is wind himself.
    Teaches,
    /// Past the second shadow of the last gate.
    Leaves,
}

impl Scene {
    pub const fn lasts(self) -> f32 {
        match self {
            Self::Enters => 3.4,
            Self::Wakes => 4.2,
            Self::Lights => 1.5,
            Self::Teaches => 5.8,
            Self::Leaves => 3.5,
        }
    }
}

/// In the lesson: she has risen, the strands reach him, he turns into wind, and the camera draws back.
pub const RISEN: f32 = 2.2;
pub const TURNS: f32 = 3.6;
pub const RELEASES: f32 = 5.0;
/// Where he stands before her, and where she sits.
pub const PUPIL: P = (0.0, 43.0, 4.0);
pub const MOTHER: P = (ALTAR.0, ALTAR.1 - 2.2, ALTAR.2);
/// How high the wind over the altar calls.
pub const COLUMN: f32 = 44.0;
/// Whoever is past it has left the gorge.
pub const BEYOND: f32 = -22.4;
/// So long a sprite is on its way: up from where it was found, and then into the count.
pub const RISES: f32 = 0.8;
pub const FLIES: f32 = 1.6;
/// The camera is back with him so long after a scene.
const BACK: f32 = 0.7;

pub struct Flight {
    pub sprite: u8,
    pub from: P,
    pub t: f32,
}

/// Where the camera looks instead, how near and how low, and how much of that applies.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub at: P,
    pub zoom: f32,
    pub tilt: f32,
    pub share: f32,
}

pub struct Story {
    pub scene: Option<(Scene, f32)>,
    pub flights: Vec<Flight>,
    pub opened: bool,
    pub woken: bool,
    pub cleared: bool,
    /// The last shot of the scene that has just ended, and how long ago that was.
    last: Option<(Shot, f32)>,
}

fn mix(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// Where the sprite `n` hovers.
pub fn nest(n: u8) -> P {
    gorge().stations.iter().find(|s| matches!(s.what, Step::Sprite(k) if k == n)).expect("every sprite has its place").at
}

impl Story {
    /// In the middle of things: a journey starts with `begin`.
    pub fn new() -> Self {
        Self { scene: None, flights: vec![], opened: true, woken: false, cleared: false, last: None }
    }

    pub fn play(&mut self, scene: Scene) {
        (self.scene, self.last) = (Some((scene, 0.0)), None);
    }

    pub fn finds(&mut self, sprite: u8, from: P) {
        self.flights.push(Flight { sprite, from, t: 0.0 });
    }

    /// Those that have arrived in the count.
    pub fn counted(&self, sprites: u16) -> u16 {
        self.flights.iter().fold(sprites, |all, f| all & !(1 << (f.sprite - 1)))
    }

    /// Moves the scene on; returns its age before and after this step.
    pub fn step(&mut self, dt: f32, here: P) -> Option<(Scene, f32, f32)> {
        self.flights.iter_mut().for_each(|f| f.t += dt);
        self.flights.retain(|f| f.t < FLIES);
        if let Some((_, t)) = &mut self.last {
            *t += dt;
        }
        self.last = self.last.filter(|l| l.1 < BACK);
        let (scene, was) = self.scene?;
        let now = (was + dt).min(scene.lasts());
        self.scene = Some((scene, now));
        if now >= scene.lasts() {
            self.last = self.shot(here).map(|s| (s, 0.0));
            self.scene = None;
        }
        Some((scene, was, now))
    }

    /// Whoever wants to be on his way need not watch him arrive.
    pub fn skip(&mut self, here: P) {
        if self.age(Scene::Enters).is_some_and(|t| t > 0.3) {
            self.last = self.shot(here).map(|s| (s, 0.0));
            self.scene = None;
        }
    }

    /// `0..=1` through the scene, if it is that one.
    fn age(&self, scene: Scene) -> Option<f32> {
        self.scene.filter(|s| s.0 == scene).map(|s| s.1)
    }

    pub fn shot(&self, here: P) -> Option<Shot> {
        if let Some((shot, t)) = self.last {
            return Some(Shot { share: shot.share * (1.0 - smooth(0.0, BACK, t)), ..shot });
        }
        let (scene, t) = self.scene?;
        Some(match scene {
            Scene::Enters => {
                // Along the way he will take, high enough for the altar and the falls to lie in one picture
                let first = nest(1);
                let goal = (first.0 * 0.6, first.1 + 1.0, first.2 - 3.0);
                let go = smooth(0.9, 2.7, t);
                Shot { at: mix(here, goal, go), zoom: -0.6 - 2.0 * smooth(0.7, 1.7, t), tilt: 0.0, share: smooth(0.0, 0.3, t) }
            }
            Scene::Wakes => {
                let (up, there) = (smooth(1.0, 3.0, t), (0.6..3.6).contains(&t));
                Shot { at: (ALTAR.0, ALTAR.1 - 1.0, ALTAR.2 + 1.5 + 7.0 * up), zoom: -0.6 - 2.6 * up, tilt: 0.0, share: there as u8 as f32 }
            }
            Scene::Lights => {
                let close = smooth(0.0, 0.5, t) * (1.0 - smooth(1.0, 1.5, t));
                Shot { at: (here.0, here.1, here.2 + 0.6), zoom: 0.30, tilt: 0.0, share: close }
            }
            Scene::Teaches => {
                let close = smooth(0.0, 1.4, t) * (1.0 - smooth(RELEASES, Scene::Teaches.lasts(), t));
                Shot { at: (0.0, 41.6, ALTAR.2 + 1.75), zoom: 0.12, tilt: 1.0, share: close }
            }
            Scene::Leaves => {
                let go = smooth(0.2, 3.2, t);
                // He stays in the lower half of the picture, and the way on opens over him.
                Shot { at: (here.0, here.1 - 3.0 * go, here.2 + 0.7 + 1.6 * go), zoom: -0.6 - 1.2 * go, tilt: 0.0, share: smooth(0.0, 0.8, t) }
            }
        })
    }

    /// The mist of the gorge over the whole picture: between two places that lie far apart, and at the end.
    pub fn mist(&self) -> f32 {
        let blink = |t: f32, at: f32| (1.0 - (t - at).abs() / 0.25).max(0.0);
        match self.scene {
            Some((Scene::Enters, t)) => 1.0 - smooth(0.0, 0.7, t),
            Some((Scene::Wakes, t)) => blink(t, 0.6).max(blink(t, 3.6)),
            Some((Scene::Leaves, t)) => smooth(2.4, 3.4, t),
            None if self.cleared => self.last.map_or(0.0, |l| 1.0 - smooth(0.0, BACK, l.1)),
            _ => 0.0,
        }
    }

    /// How high she sits, `0` asleep and `1` awake.
    pub fn risen(&self, awake: bool, blessed: bool) -> f32 {
        match self.scene {
            Some((Scene::Wakes, t)) => 0.45 * smooth(0.9, 2.0, t),
            Some((Scene::Teaches, t)) if !blessed || t < Scene::Teaches.lasts() => 0.45 + 0.55 * smooth(0.0, RISEN, t),
            _ if blessed => 1.0,
            _ if awake && self.woken => 0.45,
            _ => 0.0,
        }
    }

    /// How high the wind over the altar stands now: it calls from her waking until she has taught him.
    pub fn column(&self, blessed: bool) -> f32 {
        if let Some(t) = self.age(Scene::Wakes) {
            return COLUMN * smooth(1.0, 2.6, t);
        }
        if let Some(t) = self.age(Scene::Teaches) {
            return COLUMN * (1.0 - smooth(0.0, RISEN, t));
        }
        if self.woken && !blessed { COLUMN } else { 0.0 }
    }

    /// How far the five strands have come from her to him, and how much of them is still there.
    pub fn strands(&self) -> Option<(f32, f32)> {
        let t = self.age(Scene::Teaches)?;
        (t > RISEN - 0.3).then(|| (smooth(RISEN - 0.3, TURNS, t), 1.0 - smooth(TURNS + 0.5, RELEASES + 0.3, t)))
    }

    /// How far the band of cloud has run on from the last gate, while he leaves.
    pub fn band(&self) -> f32 {
        self.age(Scene::Leaves).map_or(0.0, |t| smooth(0.1, 1.8, t))
    }

    /// `1` while the camera is close to her and him, when nothing may come before them.
    pub fn intimate(&self) -> f32 {
        self.age(Scene::Teaches).map_or(0.0, |t| smooth(0.0, 0.9, t) * (1.0 - smooth(RELEASES, Scene::Teaches.lasts(), t)))
    }

    /// How high he hovers in the middle of the lesson.
    pub fn hover(t: f32) -> f32 {
        0.55 * smooth(RISEN, RISEN + 0.8, t) * (1.0 - smooth(RELEASES - 0.2, RELEASES + 0.5, t))
    }

    pub fn to_bits(&self) -> u8 {
        self.opened as u8 | (self.woken as u8) << 1 | (self.cleared as u8) << 2
    }

    pub fn from_bits(bits: u8) -> Self {
        Self { opened: bits & 1 != 0, woken: bits & 2 != 0, cleared: bits & 4 != 0, ..Self::new() }
    }
}
