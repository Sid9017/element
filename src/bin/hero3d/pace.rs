//! Keeps the game fluent on slow devices, on handhelds and in browsers: when frames come late the picture is
//! drawn coarser, or for every other refresh of the screen, and finer again once there is time to spare. Only the
//! 3D picture changes; what lies over it stays as sharp as the screen.

/// One way to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Frames per second to aim at.
    pub fps: i32,
    /// Share of the screen's width and height that the 3D picture really has.
    pub scale: f32,
}

impl Step {
    /// How many pixels it takes per second, next to the finest step.
    fn load(self) -> f32 {
        self.scale * self.scale * self.fps as f32 / STEPS[0].fps as f32
    }
}

/// From the finest to the cheapest. A picture much coarser than 0.7 looks worse than an even 30 frames per second.
const STEPS: [Step; 8] = [
    Step { fps: 60, scale: 1.0 },
    Step { fps: 60, scale: 0.85 },
    Step { fps: 60, scale: 0.72 },
    Step { fps: 30, scale: 1.0 },
    Step { fps: 30, scale: 0.85 },
    Step { fps: 30, scale: 0.72 },
    Step { fps: 30, scale: 0.6 },
    Step { fps: 30, scale: 0.5 },
];

/// A frame that takes this many times as long as it should is late.
const LATE: f32 = 1.25;
/// Seconds of frames that are judged together.
const SPAN: f32 = 0.8;
/// Share of late frames in a span that is too much, and the share that is as good as none.
const TOO_MANY: f32 = 0.18;
const HARDLY_ANY: f32 = 0.04;
/// Seconds without trouble before a finer step is tried, and how far that grows when it keeps failing.
const PATIENCE: (f32, f32) = (8.0, 240.0);
/// A finer step that lasts this long has proved itself.
const PROVED: f32 = 20.0;
/// Frames after a change that say nothing yet.
const SETTLE: u32 = 8;

pub struct Pace {
    at: usize,
    /// Seconds since the last change.
    age: f32,
    /// Seconds without trouble.
    calm: f32,
    /// For every step, how long the next cheaper one has to be calm before this one is tried.
    patience: [f32; STEPS.len()],
    settle: u32,
    span: Span,
}

/// What a number of frames took.
#[derive(Clone, Copy, Default)]
struct Span {
    seconds: f32,
    frames: u32,
    late: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { at: 0, age: 0.0, calm: 0.0, patience: [PATIENCE.0; STEPS.len()], settle: 60, span: Span::default() }
    }
}

impl Pace {
    pub fn step(&self) -> Step {
        STEPS[self.at]
    }

    /// Takes note of a frame that took `dt` seconds, waiting for the screen included. Says how to draw from now
    /// on when that changes.
    pub fn note(&mut self, dt: f32) -> Option<Step> {
        if dt > 0.25 {
            // Loading, or away: nothing to learn from that.
            self.span = Span::default();
            return None;
        }
        self.age += dt;
        if self.settle > 0 {
            self.settle -= 1;
            return None;
        }
        self.span.seconds += dt;
        self.span.frames += 1;
        self.span.late += (dt * self.step().fps as f32 > LATE) as u32;
        if self.span.seconds < SPAN {
            return None;
        }
        let span = std::mem::take(&mut self.span);
        let late = span.late as f32 / span.frames as f32;
        if self.age > PROVED {
            self.patience[self.at] = PATIENCE.0;
        }
        if late > TOO_MANY {
            if self.age < PROVED {
                self.patience[self.at] = (self.patience[self.at] * 2.0).min(PATIENCE.1);
            }
            // As far down as the time that was missing asks for.
            let took = span.seconds / span.frames as f32 * self.step().fps as f32;
            let bearable = self.step().load() / took;
            let next = (self.at + 1..STEPS.len()).find(|&k| STEPS[k].load() <= bearable).unwrap_or(STEPS.len() - 1);
            return self.change(next);
        }
        self.calm = if late > HARDLY_ANY { 0.0 } else { self.calm + span.seconds };
        if self.at > 0 && self.calm >= self.patience[self.at - 1] {
            return self.change(self.at - 1);
        }
        None
    }

    fn change(&mut self, to: usize) -> Option<Step> {
        (self.age, self.calm, self.settle, self.span) = (0.0, 0.0, SETTLE, Span::default());
        (std::mem::replace(&mut self.at, to) != to).then(|| self.step())
    }
}

/// Notes for the console, from which a test on a real device can be judged: one line every ten seconds.
#[derive(Default)]
pub struct Diary {
    /// Seconds each frame took, and how long this program worked on it.
    frames: Vec<(f32, f32)>,
    seconds: f32,
    since: f32,
}

impl Diary {
    const EVERY: f32 = 10.0;

    pub fn note(&mut self, dt: f32, work: f32) -> Option<String> {
        self.frames.push((dt, work));
        self.seconds += dt;
        self.since += dt;
        if self.since < Self::EVERY {
            return None;
        }
        let count = self.frames.len();
        let mut took: Vec<f32> = self.frames.iter().map(|f| f.0 * 1000.0).collect();
        took.sort_by(f32::total_cmp);
        let line = format!(
            "{:.0} s: {:.1} fps, middle {:.1} ms, slowest 5% over {:.1} ms, worst {:.1} ms, own work {:.1} ms",
            self.seconds,
            count as f32 / self.since,
            took[count / 2],
            took[count * 95 / 100],
            took[count - 1],
            self.frames.iter().map(|f| f.1).sum::<f32>() / count as f32 * 1000.0,
        );
        self.frames.clear();
        self.since = 0.0;
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that needs `cost` seconds for all pixels of the screen and shows a picture every 1/60 s.
    /// Returns the steps in use at the end of every second.
    fn run(pace: &mut Pace, seconds: usize, cost: impl Fn(f32) -> f32) -> Vec<Step> {
        let (mut clock, mut steps) = (0.0, Vec::new());
        while steps.len() < seconds {
            let step = pace.step();
            let needs = cost(clock) * step.scale * step.scale;
            let refreshes = (needs * 60.0).ceil().max(60.0 / step.fps as f32);
            clock += refreshes / 60.0;
            pace.note(refreshes / 60.0);
            if clock >= (steps.len() + 1) as f32 {
                steps.push(pace.step());
            }
        }
        steps
    }

    #[test]
    fn a_fast_device_keeps_the_finest_picture() {
        let mut pace = Pace::default();
        assert!(run(&mut pace, 120, |_| 0.009).iter().all(|&s| s == STEPS[0]));
    }

    #[test]
    fn steps_get_cheaper_one_by_one() {
        for pair in STEPS.windows(2) {
            assert!(pair[1].load() < pair[0].load() + 0.01, "{pair:?}");
        }
    }

    #[test]
    fn a_slow_device_soon_finds_a_step_it_can_keep_up_with() {
        for (cost, at_most) in [(0.020, 2), (0.029, 3), (0.040, 6), (0.060, 7)] {
            let mut pace = Pace::default();
            let steps = run(&mut pace, 300, |_| cost);
            let fits = |s: &Step| cost * s.scale * s.scale <= 1.0 / s.fps as f32;
            assert!(steps[5..].iter().filter(|s| !fits(s)).count() < 12, "{cost}: tries too often what is too much for it");
            assert!(STEPS[..=at_most].contains(steps.last().unwrap()), "{cost}: ended up at {:?}", steps.last());
        }
    }

    #[test]
    fn it_recovers_when_the_scene_gets_lighter() {
        let mut pace = Pace::default();
        let steps = run(&mut pace, 200, |clock| if clock < 20.0 { 0.045 } else { 0.010 });
        assert!(steps[18].fps == 30, "{:?}", steps[18]);
        assert_eq!(*steps.last().unwrap(), STEPS[0]);
    }

    #[test]
    fn a_pause_or_a_single_hitch_changes_nothing() {
        let mut pace = Pace::default();
        for k in 0..6000 {
            let dt = if k % 600 == 599 { 3.0 } else if k % 97 == 0 { 0.050 } else { 1.0 / 60.0 };
            assert_eq!(pace.note(dt), None, "frame {k}");
        }
    }

    #[test]
    fn the_diary_writes_a_line_every_ten_seconds() {
        let mut diary = Diary::default();
        let lines: Vec<String> = (0..1300).filter_map(|_| diary.note(1.0 / 60.0, 0.004)).collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].starts_with("20 s: 60.0 fps, middle 16.7 ms") && lines[1].ends_with("own work 4.0 ms"), "{}", lines[1]);
    }
}
