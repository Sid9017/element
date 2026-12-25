//! Keeps the game fluent on slow devices, on handhelds and in browsers: when frames come late the picture is
//! drawn coarser, or for every other refresh of the screen, and finer again once there is time to spare. Only the
//! 3D picture changes; what lies over it stays as sharp as the screen.
//!
//! Where `chip.rs` tells how long the graphics chip draws on each picture, that decides: the finest step at which
//! the pictures are ready in time. Elsewhere there is only how they come, and finer steps have to be tried.
use super::chip::Load;
use std::{cell::Cell, collections::VecDeque, time::Instant};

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
    #[cfg(test)]
    fn load(self) -> f32 {
        self.share() * self.fps as f32 / STEPS[0].fps as f32
    }

    /// Share of the screen's pixels that are drawn.
    fn share(self) -> f32 {
        self.scale * self.scale
    }

    /// Seconds a frame should take on a screen that shows `refreshes` pictures a second. Some show 58 or 56, and a
    /// frame lasts for whole refreshes.
    fn time(self, refreshes: f32) -> f32 {
        let planned = 1.0 / self.fps as f32;
        planned.max((refreshes * planned).round().max(1.0) / refreshes)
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
const LAST: usize = STEPS.len() - 1;
/// The finest of those that aim at 30 frames per second.
const EVEN: usize = 3;

/// A frame that takes this many times as long as it should is late.
const LATE: f32 = 1.25;
/// Frames that all take a little too long are never late by that measure, but this much is too slow as well. In a
/// browser it may be the screen that takes so long, with its 50 or 100 refreshes a second: only late frames count.
const SLOW: f32 = if BROWSER { LATE } else { 1.06 };
const BROWSER: bool = cfg!(target_os = "emscripten");
/// Seconds of frames that are judged together.
const SPAN: f32 = 0.8;
/// Share of late frames in a span that is too much, and the share that is as good as none.
const TOO_MANY: f32 = 0.18;
const HARDLY_ANY: f32 = 0.04;
/// This share is too much when it goes on for so many seconds: five hitches a second spoil the finest picture.
const STILL_MANY: f32 = if BROWSER { TOO_MANY } else { 0.08 };
const ON_AND_ON: f32 = 4.0;
/// Seconds without trouble before a finer step is tried, and how far that grows when it keeps failing.
const PATIENCE: (f32, f32) = (8.0, 240.0);
/// A finer step that lasts this long has proved itself.
const PROVED: f32 = 20.0;
/// Seconds at the start, when everything is still being made ready, and frames after a change that say nothing yet.
const START: f32 = 3.0;
const SETTLE: u32 = 8;

/// So many pictures tell what program and chip need, and no fewer than some.
const LOADS: usize = 48;
const SOME: usize = 16;
/// Seconds that have to be left when a picture is ready, at first and at most: not all that holds it up is known.
const MARGIN: (f32, f32) = (0.0025, 0.008);
/// Seconds more that have to be left before a finer step is tried.
const SPARE: f32 = 0.0015;
/// How much sooner that is where the loads speak for it.
const SOONER: f32 = 0.2;
/// Share of the pictures that may be late at a step which is fine enough all the same: two of them.
const A_FEW: f32 = 0.05;

pub struct Pace {
    at: usize,
    /// Pictures a second that the screen can show.
    refreshes: f32,
    /// Seconds since the last change.
    age: f32,
    /// Seconds without trouble.
    calm: f32,
    /// Seconds in which now and then a frame was late, and how many of these seconds the late ones make up.
    uneasy: (f32, f32),
    /// For every step, how long the next cheaper one has to be calm before this one is tried.
    patience: [f32; STEPS.len()],
    /// Seconds of the start that are left, and frames after a change.
    start: f32,
    settle: u32,
    /// What the frames of the current span took.
    span: Vec<f32>,
    /// This step is finer than the one before and has yet to prove itself.
    trying: bool,
    /// What the last change to a coarser picture should bring.
    hope: Option<Hope>,
    /// So many seconds a frame takes whatever the picture is like: no use trying to save pixels.
    resigned: Option<f32>,
    /// Seconds the program itself needs for a frame.
    work: f32,
    /// What the last pictures took program and chip, if that is known.
    loads: VecDeque<Load>,
    margin: f32,
}

#[derive(Clone, Copy)]
struct Hope {
    /// Seconds that all pixels of the screen take, if it is the pixels that take so long.
    pixels: f32,
    /// Seconds a frame takes from now on, if so.
    time: f32,
    /// Share of late frames before.
    late: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self::on(60)
    }
}

impl Pace {
    /// For a screen that shows `refreshes` pictures a second.
    pub fn on(refreshes: i32) -> Self {
        Self {
            at: 0,
            refreshes: refreshes as f32,
            age: 0.0,
            calm: 0.0,
            uneasy: (0.0, 0.0),
            patience: [PATIENCE.0; STEPS.len()],
            start: START,
            settle: 0,
            span: Vec::new(),
            trying: false,
            hope: None,
            resigned: None,
            work: 0.0,
            loads: VecDeque::with_capacity(LOADS),
            margin: MARGIN.0,
        }
    }

    /// The same, but the loads of all pictures will be known. They soon lead to the right step from the middle.
    pub fn with_loads(refreshes: i32) -> Self {
        Self { at: EVEN + 2, start: 0.5, ..Self::on(refreshes) }
    }

    /// All shares of the screen's sharpness that may come.
    pub fn scales() -> impl Iterator<Item = f32> {
        STEPS[EVEN..].iter().map(|step| step.scale)
    }

    /// Takes note of what a picture took program and chip.
    pub fn drew(&mut self, load: Load) {
        self.loads.truncate(LOADS - 1);
        self.loads.push_front(load);
    }

    /// Hero is somewhere else all of a sudden: what the pictures took there says nothing about this place.
    pub fn moved(&mut self) {
        self.loads.clear();
        self.span.clear();
        self.settle = SETTLE;
    }

    /// Share of the last pictures that would have come late at step `k` with so many seconds to `spare`. A picture is
    /// begun at one refresh of the screen, handed over when the last one has stayed for as long as it should, and
    /// shown at the refresh after that. The chip draws on one while the program is busy with the next.
    fn late_at(&self, k: usize, spare: f32) -> f32 {
        // Part of the time goes by whatever the number of pixels, so fewer save less than one might think, and more
        // cost less. How much it is depends on the place: better to be wrong on the safe side both ways.
        let growth = |from: f32, to: f32| {
            let pixels = if to > from { 0.85 } else { 0.7 };
            (1.0 - pixels + pixels * to) / (1.0 - pixels + pixels * from)
        };
        let refresh = 1.0 / self.refreshes;
        let stay = (self.refreshes / STEPS[k].fps as f32).round().max(1.0) * refresh;
        let late = self.loads.iter().filter(|load| {
            let drawn = load.drawn * growth(load.scale * load.scale, STEPS[k].share());
            load.told.max(drawn) > 0.97 * stay || load.told + drawn > stay + refresh - self.margin - spare
        });
        late.count() as f32 / self.loads.len() as f32
    }

    /// The finest step at which hardly more pictures come late than at the cheapest. Those that take the program too
    /// long are late at every step.
    fn finest(&self, spare: f32) -> usize {
        (0..EVEN).find(|&k| self.late_at(k, spare) <= HARDLY_ANY).unwrap_or_else(|| {
            let least = self.late_at(LAST, spare);
            (EVEN..LAST).find(|&k| self.late_at(k, spare) <= least + A_FEW).unwrap_or(LAST)
        })
    }

    /// Judges by the loads, after `seconds` in which a share of `late` came late.
    fn steer(&mut self, seconds: f32, late: f32) -> Option<Step> {
        let expected = self.late_at(self.at, 0.0);
        if late > expected + 0.1 {
            self.margin = (self.margin + 0.001).min(MARGIN.1);
        } else if late <= HARDLY_ANY {
            self.margin = (self.margin - 0.0001).max(MARGIN.0);
        }
        let coarser = self.finest(0.0);
        if coarser > self.at && late > HARDLY_ANY {
            if self.age < PROVED {
                self.patience[self.at] = (self.patience[self.at] * 2.0).min(PATIENCE.1);
            }
            return self.change(coarser);
        }
        let finest = self.finest(SPARE);
        if finest >= self.at {
            self.calm = 0.0;
            return None;
        }
        self.calm += seconds;
        // Straight to the finest, unless it has just turned out to be too much: every change is seen.
        let next = (finest..self.at).find(|&k| self.calm >= SOONER * self.patience[k])?;
        self.change(next)
    }

    pub fn step(&self) -> Step {
        STEPS[self.at]
    }

    /// Seconds a frame of step `k` should take.
    fn time(&self, k: usize) -> f32 {
        STEPS[k].time(self.refreshes)
    }

    /// Takes note of how long this program worked on a frame. It need not try to draw one more often than that.
    pub fn worked(&mut self, seconds: f32) {
        self.work += (seconds - self.work) * 0.05;
    }

    /// Takes note of a frame that took `dt` seconds, waiting for the screen included. Says how to draw from now
    /// on when that changes.
    pub fn note(&mut self, dt: f32) -> Option<Step> {
        if dt > 0.25 {
            // Loading, or away: nothing to learn from that.
            self.span.clear();
            return None;
        }
        self.age += dt;
        self.start -= dt;
        if self.settle > 0 || self.start > 0.0 {
            self.settle = self.settle.saturating_sub(1);
            return None;
        }
        self.span.push(dt);
        let seconds = self.span.iter().sum::<f32>();
        if seconds < SPAN {
            return None;
        }
        let mut span = std::mem::take(&mut self.span);
        span.sort_by(f32::total_cmp);
        let time = self.time(self.at);
        let late = span.iter().filter(|dt| **dt > LATE * time).count() as f32 / span.len() as f32;
        // What a frame takes, but for the odd one.
        let odd = span.len() / 10;
        let usual = span[odd..span.len() - odd].iter().sum::<f32>() / (span.len() - 2 * odd) as f32;
        if self.age > PROVED {
            self.patience[self.at] = PATIENCE.0;
            self.trying = false;
        }
        if self.loads.len() >= SOME {
            return self.steer(seconds, late);
        }
        if late > TOO_MANY || usual > SLOW * time {
            return self.relieve(usual, late);
        }
        if late > HARDLY_ANY {
            self.calm = 0.0;
            self.uneasy = (self.uneasy.0 + seconds, self.uneasy.1 + late * seconds);
            if self.uneasy.0 < ON_AND_ON {
                return None;
            }
            let share = self.uneasy.1 / self.uneasy.0;
            self.uneasy = (self.uneasy.0 * 0.5, self.uneasy.1 * 0.5);
            return if share > STILL_MANY { self.relieve(usual, share) } else { None };
        }
        (self.hope, self.resigned, self.uneasy) = (None, None, (0.0, 0.0));
        self.calm += seconds;
        if self.at > 0 && self.calm >= self.patience[self.at - 1] && self.work < 0.9 * self.time(self.at - 1) {
            self.trying = true;
            return self.change(self.at - 1);
        }
        None
    }

    /// Frames usually take `usual` seconds, and a share of `late` come late: that is too much.
    fn relieve(&mut self, usual: f32, late: f32) -> Option<Step> {
        let (step, time) = (self.step(), self.time(self.at));
        self.calm = 0.0;
        if self.age < PROVED {
            self.patience[self.at] = (self.patience[self.at] * 2.0).min(PATIENCE.1);
        }
        if std::mem::take(&mut self.trying) {
            return self.change(self.at + 1);
        }
        if self.resigned.is_some_and(|known| usual < 1.25 * known) {
            return None;
        }
        self.resigned = None;
        let in_vain = |hope: &Hope| usual > 1.15 * hope.time.max(time) || usual <= SLOW * time && late > 0.8 * hope.late;
        if let Some(hope) = self.hope.take().filter(in_vain) {
            // Fewer pixels, and it takes as long as before: they are not what takes so long. Then only fewer frames
            // help. If there are no fewer, the picture may as well be as fine as it can be without taking longer.
            let slower = STEPS.iter().position(|s| s.fps < step.fps);
            let first = slower.or(STEPS.iter().position(|s| s.fps == step.fps)).expect("this step is one of them");
            let bearable = SLOW * usual.max(self.time(first));
            let next = (first..STEPS.len()).find(|&k| hope.pixels * STEPS[k].share() <= bearable).unwrap_or(LAST);
            self.patience[..first].iter_mut().for_each(|p| *p = (*p * 4.0).min(PATIENCE.1));
            self.resigned = slower.is_none().then_some(usual);
            return self.change(next);
        }
        // As far down as the time that was missing asks for, if it is the pixels that take it. At least three quarters
        // of it should be theirs: if fewer do not even save that much, it is something else.
        let pixels = usual / step.share();
        let next = (self.at + 1..STEPS.len()).find(|&k| pixels * STEPS[k].share() <= self.time(k)).unwrap_or(LAST);
        let time = usual * (0.25 + 0.75 * STEPS[next].share() / step.share());
        self.hope = (STEPS[next].scale < step.scale).then_some(Hope { pixels, time, late });
        self.change(next)
    }

    fn change(&mut self, to: usize) -> Option<Step> {
        (self.age, self.calm, self.uneasy, self.settle) = (0.0, 0.0, (0.0, 0.0), SETTLE);
        self.span.clear();
        (std::mem::replace(&mut self.at, to) != to).then(|| self.step())
    }
}

/// What the time of a frame goes into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// Hero, the wind and the water around him, and the story
    World,
    /// Taking in the pieces of land that other cores have made
    Land,
    /// Telling the graphics chip what to draw
    Picture,
    /// Waiting for the graphics chip and the screen
    Screen,
}
const PARTS: usize = 4;

thread_local!(static LAPS: Cell<(Option<Instant>, [f32; PARTS])> = const { Cell::new((None, [0.0; PARTS])) });

/// The time since the last call went into `part`.
pub fn lap(part: Part) {
    let now = Instant::now();
    let (last, mut laps) = LAPS.get();
    laps[part as usize] += last.map_or(0.0, |last| (now - last).as_secs_f32());
    LAPS.set((Some(now), laps));
}

/// The seconds that went into each part since the last call.
pub fn laps() -> [f32; PARTS] {
    let (last, laps) = LAPS.get();
    LAPS.set((last, [0.0; PARTS]));
    laps
}

/// Notes for the console, from which a test on a real device can be judged: one line every ten seconds.
#[derive(Default)]
pub struct Diary {
    /// Seconds each frame took, and how long this program worked on it.
    frames: Vec<(f32, f32)>,
    seconds: f32,
    since: f32,
    /// Seconds that went into each part, and into the parts of the slowest frame.
    parts: [f32; PARTS],
    slowest: (f32, [f32; PARTS]),
    /// How long the graphics chip drew on the pictures that are ready, and how many these are.
    drawn: (f32, u32),
}

impl Diary {
    const EVERY: f32 = 10.0;

    /// What went into the parts of the frame that is noted next.
    pub fn spent(&mut self, dt: f32, laps: [f32; PARTS]) {
        for (sum, lap) in self.parts.iter_mut().zip(laps) {
            *sum += lap;
        }
        if dt > self.slowest.0 {
            self.slowest = (dt, laps);
        }
    }

    pub fn drew(&mut self, load: Load) {
        self.drawn = (self.drawn.0 + load.drawn, self.drawn.1 + 1);
    }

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
        let hitches = match took.iter().filter(|ms| **ms > 50.0).count() {
            0 => String::new(),
            n => format!(" ({n} over 50 ms)"),
        };
        let mut line = format!(
            "{:.0} s: {:.1} fps, middle {:.1} ms, slowest 5% over {:.1} ms, worst {:.1} ms{hitches}, own work {:.1} ms",
            self.seconds,
            count as f32 / self.since,
            took[count / 2],
            took[count * 95 / 100],
            took[count - 1],
            self.frames.iter().map(|f| f.1).sum::<f32>() / count as f32 * 1000.0,
        );
        if self.drawn.1 > 0 {
            line += &format!(", chip {:.1} ms", self.drawn.0 / self.drawn.1 as f32 * 1000.0);
        }
        if self.parts != [0.0; PARTS] {
            let list = |parts: [f32; PARTS]| {
                let [world, land, picture, screen] = parts.map(|s| s * 1000.0);
                format!("world {world:.1}, land {land:.1}, picture {picture:.1}, screen {screen:.1}")
            };
            line += &format!(" [{}; worst: {}]", list(self.parts.map(|s| s / count as f32)), list(self.slowest.1));
        }
        *self = Self { seconds: self.seconds, ..Self::default() };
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

    /// A device whose frames take as long as they need, without rounding up to whole refreshes.
    fn play(pace: &mut Pace, seconds: usize, needs: impl Fn(f32, Step) -> f32) -> Vec<Step> {
        let (mut clock, mut steps) = (0.0, Vec::new());
        while steps.len() < seconds {
            let step = pace.step();
            let took = needs(clock, step).max(step.time(60.0));
            clock += took;
            pace.note(took);
            if clock >= (steps.len() + 1) as f32 {
                steps.push(pace.step());
            }
        }
        steps
    }

    #[test]
    fn a_picture_is_not_made_coarser_for_what_is_no_fault_of_the_pixels() {
        let finest_of_30 = STEPS[3];
        assert_eq!((finest_of_30.fps, finest_of_30.scale), (30, 1.0));
        for rest in [0.020, 0.028, 0.050, 0.080] {
            let mut pace = Pace::default();
            let steps = play(&mut pace, 120, |_, step| 0.012_f32.max(rest * 0.6 * step.share()).max(rest));
            let coarse = steps.iter().filter(|s| s.fps == 30 && s.scale < 1.0).count();
            assert!(coarse <= 2, "{rest}: {coarse} s with a coarser picture for nothing");
            assert_eq!(*steps.last().unwrap(), finest_of_30, "{rest}");
        }
        // Where both take long, the picture gets as coarse as helps, and no coarser.
        let mut pace = Pace::default();
        let steps = play(&mut pace, 60, |_, step| 0.050_f32.max(0.064 * step.share()));
        assert!(steps[8..].iter().all(|&s| s == STEPS[4]), "{:?}", &steps[8..]);
        // And when the pixels begin to take longer still, it is tried again.
        let steps = play(&mut pace, 60, |_, step| 0.030_f32.max(0.090 * step.share()));
        assert!(0.090 * steps.last().unwrap().share() <= 0.0354, "{:?}", steps.last());
    }

    #[test]
    fn frames_that_all_take_a_little_too_long_are_too_slow() {
        // 25 pictures per second instead of 30: none of them is late by much.
        let mut pace = Pace::default();
        let steps = play(&mut pace, 60, |_, step| 0.040 * step.share());
        let too_slow = steps[6..].iter().filter(|s| 0.040 * s.share() > SLOW * s.time(60.0)).count();
        assert!(too_slow <= 6, "{too_slow} s of it");
        // A screen with 58.5 refreshes per second is nothing to worry about, even if nobody knows of it.
        let mut pace = Pace::default();
        assert!(play(&mut pace, 60, |_, _| 1.0 / 58.5).iter().all(|&s| s == STEPS[0]));
    }

    #[test]
    fn a_slow_screen_is_no_reason_to_draw_less() {
        for refreshes in [50, 56, 58, 60, 100, 120] {
            let mut pace = Pace::on(refreshes);
            let steps = play(&mut pace, 60, |_, step| step.time(refreshes as f32));
            assert!(steps.iter().all(|&s| s == STEPS[0]), "{refreshes}: {:?}", steps.last());
        }
        assert_eq!(STEPS[LAST].time(60.0), 1.0 / 30.0);
        assert_eq!(STEPS[LAST].time(50.0), 2.0 / 50.0);
    }

    /// Like `run`, but every tenth picture takes longer than the others: `needs` gets the step and whether it is one.
    fn stumble(pace: &mut Pace, seconds: usize, needs: impl Fn(Step, bool) -> f32) -> Vec<Step> {
        let (mut clock, mut steps, mut k) = (0.0, Vec::new(), 0);
        while steps.len() < seconds {
            let step = pace.step();
            k += 1;
            let took = (needs(step, k % 10 == 0) * 60.0).ceil().max(60.0 / step.fps as f32) / 60.0;
            clock += took;
            pace.note(took);
            if clock >= (steps.len() + 1) as f32 {
                steps.push(pace.step());
            }
        }
        steps
    }

    #[test]
    fn a_few_late_pictures_are_too_many_when_they_keep_coming() {
        // It is the pixels: a slightly coarser picture is always in time.
        let mut pace = Pace::default();
        let steps = stumble(&mut pace, 200, |step, long| step.share() * if long { 0.018 } else { 0.015 });
        assert_eq!(steps[2], STEPS[0], "not at once");
        let stumbles = steps[10..].iter().filter(|&&s| s == STEPS[0]).count();
        assert!(stumbles < 30, "{stumbles} s of stumbling");
        assert!(steps[10..].iter().all(|&s| s == STEPS[0] || s == STEPS[1]), "{:?}", steps.last());
        // It is something else: then fewer pictures help, and those as fine as can be.
        let mut pace = Pace::default();
        let steps = stumble(&mut pace, 200, |_, long| if long { 0.020 } else { 0.008 });
        assert_eq!(*steps.last().unwrap(), STEPS[3]);
        let even = steps[20..].iter().filter(|&&s| s == STEPS[3]).count();
        assert!(even > 150, "{even} s of an even picture");
    }

    #[test]
    fn a_step_that_was_tried_too_early_leads_back_to_the_one_before() {
        let mut pace = Pace::default();
        let steps = play(&mut pace, 240, |_, step| 0.040 * step.share());
        let mut seen: Vec<Step> = steps[12..].to_vec();
        seen.dedup();
        assert!(seen.len() > 2, "it tries again");
        assert!(seen.iter().all(|s| *s == STEPS[3] || *s == STEPS[4]), "{seen:?}");
    }

    #[test]
    fn nobody_tries_60_pictures_when_the_program_needs_longer_for_one() {
        for (work, tried) in [(0.020, false), (0.006, true)] {
            let mut pace = Pace::default();
            let mut fast = false;
            for k in 0..6000 {
                let step = pace.step();
                pace.worked(work);
                let took = work.max(0.018).max(step.time(60.0));
                pace.note(took);
                fast |= k > 600 && pace.step().fps == 60;
            }
            assert_eq!(fast, tried, "{work}");
        }
    }

    /// A handheld whose program needs `told` seconds for a picture and whose chip then draws on it for `drawn`, on its
    /// own. Its screen has 61 refreshes a second. Returns the step at the end of every second and how many pictures
    /// stayed on the screen for too long in it.
    fn handheld(
        pace: &mut Pace, seconds: usize, told: impl Fn(usize) -> f32, drawn: impl Fn(f32, f32) -> f32,
    ) -> Vec<(Step, usize)> {
        let refresh = 1.0 / 61.0;
        let next = |time: f32| (time / refresh - 0.001).ceil() * refresh;
        let (mut begun, mut over, mut free, mut shown, mut late, mut seen) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0, Vec::new());
        for k in 0.. {
            let step = pace.step();
            let stay = (61.0 / step.fps as f32).round() * refresh;
            let ready = begun + told(k);
            let from = ready.max(free);
            free = from + drawn(begun, step.share());
            pace.drew(Load { told: told(k), drawn: free - from, scale: step.scale });
            over = next((over + stay).max(ready));
            // The one before has to be on the screen by now.
            let done = over.max(shown);
            let appears = next(free.max(over + 0.5 * refresh));
            late += (appears > shown + stay + 0.5 * refresh) as usize;
            shown = appears;
            pace.note(done - begun);
            begun = done;
            if begun >= (seen.len() + 1) as f32 {
                seen.push((pace.step(), std::mem::take(&mut late)));
                if seen.len() == seconds {
                    break;
                }
            }
        }
        seen
    }

    #[test]
    fn the_loads_lead_to_the_finest_step_that_fits() {
        // What the program needs, what the chip needs whatever it draws and for all pixels, and which steps are right
        let devices = [
            (0.020, 0.006, 0.028, &STEPS[4..6]),
            (0.017, 0.004, 0.015, &STEPS[3..4]),
            (0.022, 0.0075, 0.029, &STEPS[5..7]),
            (0.024, 0.012, 0.034, &STEPS[7..8]),
            (0.009, 0.003, 0.006, &STEPS[0..1]),
            // The program alone takes too long: then the picture may as well be fine.
            (0.040, 0.004, 0.015, &STEPS[3..4]),
        ];
        for (told, rest, pixels, right) in devices {
            let mut pace = Pace::with_loads(61);
            let seen = handheld(&mut pace, 60, |_| told, |_, share| rest + pixels * share);
            assert!(seen[12..].iter().all(|(step, _)| right.contains(step)), "{told} {rest} {pixels}: {:?}", &seen[12..]);
            let late: usize = seen[12..].iter().map(|s| s.1).sum();
            assert!(told > 0.033 || late < 6, "{told} {rest} {pixels}: {late} pictures were late");
        }
    }

    #[test]
    fn a_handheld_with_time_to_spare_goes_straight_to_the_finest_picture() {
        // The chip's times in seconds, whatever it draws and for all pixels, as measured along the lanes.
        for (rest, pixels) in [(0.0064, 0.0124), (0.0037, 0.0175), (0.0051, 0.0165), (0.0079, 0.0128)] {
            let mut pace = Pace::with_loads(61);
            let seen = handheld(&mut pace, 30, |_| 0.018, |_, share| rest + pixels * share);
            let mut steps: Vec<Step> = seen.iter().map(|s| s.0).collect();
            assert_eq!(steps[4], STEPS[EVEN], "{rest} {pixels}: {steps:?}");
            steps.dedup();
            assert!(steps.len() <= 2, "{rest} {pixels}: {steps:?}");
            assert!(seen.iter().map(|s| s.1).sum::<usize>() < 3, "{rest} {pixels}: {seen:?}");
        }
    }

    #[test]
    fn hitches_that_no_pixel_is_to_blame_for_leave_the_picture_as_it_is() {
        let mut pace = Pace::with_loads(61);
        let seen = handheld(&mut pace, 60, |k| if k % 9 == 0 { 0.052 } else { 0.017 }, |_, share| 0.005 + 0.014 * share);
        assert!(seen[8..].iter().all(|s| s.0 == STEPS[EVEN]), "{:?}", &seen[8..]);
    }

    #[test]
    fn the_picture_follows_a_scene_that_gets_heavier_and_lighter_again() {
        let mut pace = Pace::with_loads(61);
        let heavy = |time: f32| (30.0..60.0).contains(&time);
        let seen = handheld(&mut pace, 90, |_| 0.018, |time, share| if heavy(time) { 0.010 + 0.040 * share } else { 0.004 + 0.018 * share });
        assert_eq!(seen[28].0, STEPS[EVEN]);
        assert!(seen[34..59].iter().all(|s| s.0.scale <= 0.72), "{:?}", &seen[30..59]);
        assert!(seen[34..59].iter().map(|s| s.1).sum::<usize>() < 8, "{:?}", &seen[30..59]);
        assert_eq!(seen[75].0, STEPS[EVEN], "{:?}", &seen[60..76]);
        // Elsewhere it starts afresh.
        pace.moved();
        assert!(pace.loads.is_empty() && pace.step() == STEPS[EVEN]);
    }

    #[test]
    fn loading_at_the_start_does_not_count() {
        let mut pace = Pace::default();
        let mut clock = 0.0;
        while clock < 60.0 {
            let dt = if clock < 2.5 { 0.120 } else { 1.0 / 60.0 };
            clock += dt;
            assert_eq!(pace.note(dt), None, "after {clock} s");
        }
    }

    #[test]
    fn the_diary_tells_what_the_slowest_frame_was_busy_with() {
        let mut diary = Diary::default();
        let mut line = None;
        for k in 0..700 {
            let (dt, laps) = if k == 300 { (0.080, [0.002, 0.060, 0.008, 0.010]) } else { (1.0 / 60.0, [0.001, 0.0, 0.003, 0.0126]) };
            diary.spent(dt, laps);
            line = line.or(diary.note(dt, 0.004));
        }
        let line = line.unwrap();
        assert!(line.contains("worst 80.0 ms (1 over 50 ms), own work 4.0 ms ["), "{line}");
        assert!(line.contains("[world 1.0, land 0.1, picture 3.0, screen 12.6; worst: world 2.0, land 60.0, picture 8.0, screen 10.0]"), "{line}");
        lap(Part::World);
        lap(Part::Land);
        assert!(laps()[Part::Land as usize] >= 0.0);
        assert_eq!(laps(), [0.0; PARTS]);
    }
}
