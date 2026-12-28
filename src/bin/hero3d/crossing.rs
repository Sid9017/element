//! Clouds that close over the picture while the view leaps across the valley: travelling by the map, going back to
//! the last lantern, and seeing the Water Spirit Mother wake far away from Hero. They come in from the rim. Behind
//! them the new place is brought in piece by piece, and they part as soon as it is there.

/// Where the view goes behind the clouds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leap {
    /// Hero travels to a lit Stone Lantern.
    Lantern(usize),
    /// Hero starts again at the lantern he lit or travelled to last.
    Checkpoint,
    /// Only the camera goes, to the Water Spirit Mother;
    Mother,
    /// and comes back to Hero.
    Hero,
}

/// Visual veil drawn over the screen during a crossing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VeilStyle {
    /// Rolling parchment clouds (fast travel & checkpoint respawn).
    Clouds,
    /// Full-screen pure-white fade (Water Spirit Mother awakening cutscene).
    WhiteFade,
}

/// Seconds the clouds take to close and to part, and how long they stay closed at least and at most.
const CLOSE: f32 = 0.36;
const PART: f32 = 0.60;
const REST: f32 = 0.10;
const LONGEST: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Clear,
    Closing(Leap),
    Closed { secs: f32 },
    Parting,
}

pub struct Crossing {
    phase: Phase,
    cover: f32,
    style: VeilStyle,
    /// Whether everything that will be seen is there. Whoever draws the valley tells it after each picture.
    pub ready: bool,
}

impl Crossing {
    pub fn new() -> Self {
        Self { phase: Phase::Clear, cover: 0.0, style: VeilStyle::Clouds, ready: true }
    }

    pub fn begin(&mut self, leap: Leap) {
        self.style = match leap {
            Leap::Mother | Leap::Hero => VeilStyle::WhiteFade,
            Leap::Lantern(_) | Leap::Checkpoint => VeilStyle::Clouds,
        };
        self.phase = Phase::Closing(leap);
    }

    pub fn style(&self) -> VeilStyle {
        self.style
    }

    /// The leap is due when this returns it: a picture that shows nothing but clouds has gone out before.
    pub fn step(&mut self, dt: f32) -> Option<Leap> {
        match self.phase {
            Phase::Clear => {}
            Phase::Closing(_) if self.cover < 1.0 => self.cover = (self.cover + dt / CLOSE).min(1.0),
            Phase::Closing(leap) => {
                self.phase = Phase::Closed { secs: 0.0 };
                return Some(leap);
            }
            Phase::Closed { secs } => {
                let secs = secs + dt;
                let part = (secs >= REST && self.ready) || secs >= LONGEST;
                self.phase = if part { Phase::Parting } else { Phase::Closed { secs } };
            }
            Phase::Parting => {
                self.cover = (self.cover - dt / PART).max(0.0);
                if self.cover == 0.0 {
                    self.phase = Phase::Clear;
                }
            }
        }
        None
    }

    /// Nothing moves on from the moment the clouds come in until they begin to part.
    pub fn holds(&self) -> bool {
        matches!(self.phase, Phase::Closing(_) | Phase::Closed { .. })
    }

    /// `0` = clear sky, `1` = nothing but clouds.
    pub fn cover(&self) -> f32 {
        self.cover
    }

    pub fn is_closed(&self) -> bool {
        self.cover >= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn the_leap_happens_out_of_sight() {
        let mut clouds = Crossing::new();
        assert_eq!((clouds.step(DT), clouds.cover()), (None, 0.0));
        clouds.begin(Leap::Lantern(2));
        let mut before = 0.0;
        let leap = loop {
            if let Some(leap) = clouds.step(DT) {
                break leap;
            }
            assert!(clouds.holds() && clouds.cover() >= before);
            before = clouds.cover();
        };
        assert_eq!((leap, before), (Leap::Lantern(2), 1.0), "a closed picture went out before the leap");
        let mut pictures = 0;
        while clouds.cover() > 0.0 {
            assert_eq!(clouds.step(DT), None, "one leap for each crossing");
            pictures += 1;
        }
        assert!(!clouds.holds() && (35..=60).contains(&pictures), "{pictures}");
    }

    #[test]
    fn the_clouds_wait_for_the_new_place_but_not_for_ever() {
        let mut clouds = Crossing::new();
        clouds.begin(Leap::Checkpoint);
        while clouds.step(DT).is_none() {}
        clouds.ready = false;
        for _ in 0..90 {
            clouds.step(DT);
        }
        assert!(clouds.is_closed() && clouds.holds());
        clouds.ready = true;
        clouds.step(DT);
        clouds.step(DT);
        assert!(!clouds.is_closed() && !clouds.holds());

        clouds.begin(Leap::Hero);
        assert!(clouds.cover() > 0.9, "they close again from where they are");
        while clouds.step(DT).is_none() {}
        clouds.ready = false;
        let waited = (0..).take_while(|_| {
            clouds.step(DT);
            clouds.is_closed()
        });
        assert!((waited.count() as f32 * DT - LONGEST).abs() < 0.1);
    }
}
