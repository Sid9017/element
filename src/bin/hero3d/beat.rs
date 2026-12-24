//! The beat of a handheld's screen.
//!
//! 30 pictures per second only look even if every one of them stays for exactly two refreshes of the screen. A timer
//! does not know the screen. It drifts through the beat, and every now and then pictures stay for one refresh and
//! for three in turn, for seconds on end. The handhelds' system tells when a refresh begins; elsewhere the timer
//! has to do.
use std::time::Instant;

/// How often a beat that was lost is looked for before the timer has to do for good. While the handheld goes to
/// sleep and wakes up its screen does not answer. One that never answers must not hold up the game time and again.
const TRIES: u32 = 3;

/// Whether a lost beat is worth looking for once more.
pub struct Trust(u32);

impl Default for Trust {
    fn default() -> Self {
        Self(TRIES)
    }
}

impl Trust {
    /// To be asked every few seconds. `kept` says whether there was a beat all the while.
    pub fn look_again(&mut self, kept: bool) -> bool {
        if kept {
            self.0 = TRIES;
            return false;
        }
        let left = self.0 > 0;
        self.0 = self.0.saturating_sub(1);
        left
    }
}

/// A screen that counts its refreshes.
pub trait Screen {
    /// The number of the last refresh.
    fn refresh(&self) -> Option<u32>;
    /// Waits for refresh `number` and returns the number of the last one then.
    fn wait_for(&self, number: u32) -> Option<u32>;
}

pub struct Beat<S> {
    screen: S,
    /// The refresh after which the last picture was handed over.
    last: u32,
}

impl<S: Screen> Beat<S> {
    fn new(screen: S) -> Option<Self> {
        let last = screen.refresh()?;
        Some(Self { screen, last })
    }

    /// Before a picture is handed over: waits until `every` refreshes have begun since the last one, unless it is late
    /// already. Returns `false` if the screen does not keep its beat, so that it is better not to rely on it.
    pub fn wait(&mut self, every: u32) -> bool {
        let begun = Instant::now();
        let Some(now) = self.screen.refresh() else { return false };
        let due = self.last.wrapping_add(every);
        // Far ahead it only is if the screen has begun to count anew.
        let ahead = due.wrapping_sub(now) as i32;
        let there = if (1..=every as i32).contains(&ahead) { self.screen.wait_for(due) } else { Some(now) };
        self.last = there.unwrap_or(now);
        there.is_some() && begun.elapsed().as_secs_f32() < 0.05 * (every + 1) as f32
    }
}

/// The screen that raylib draws on, if it tells when it begins a refresh.
#[cfg(all(target_os = "linux", feature = "gizlet-os"))]
pub fn find() -> Option<Beat<drm::Crtc>> {
    Beat::new(drm::Crtc::find()?)
}

#[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
pub fn find() -> Option<Beat<Unknown>> {
    None.and_then(Beat::new)
}

/// Any other screen
#[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
pub enum Unknown {}

#[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
impl Screen for Unknown {
    fn refresh(&self) -> Option<u32> {
        match *self {}
    }

    fn wait_for(&self, _: u32) -> Option<u32> {
        match *self {}
    }
}

#[cfg(all(target_os = "linux", feature = "gizlet-os"))]
mod drm {
    use super::Screen;
    use std::{
        ffi::{c_int, c_long, c_uint, c_ulong},
        io::{Error, ErrorKind},
    };

    /// `union drm_wait_vblank`: which refresh to wait for, and in the answer which one it was, and when.
    #[repr(C)]
    #[derive(Default)]
    struct WaitVblank {
        kind: c_uint,
        sequence: c_uint,
        seconds: c_long,
        micros: c_long,
    }
    const ABSOLUTE: c_uint = 0;
    const RELATIVE: c_uint = 1;
    /// `_IOWR('d', 0x3a, union drm_wait_vblank)`
    const WAIT_VBLANK: c_ulong = 3 << 30 | (size_of::<WaitVblank>() as c_ulong) << 16 | (b'd' as c_ulong) << 8 | 0x3a;

    unsafe extern "C" {
        fn ioctl(file: c_int, request: c_ulong, ...) -> c_int;
    }

    /// One of the outputs of the open display device.
    pub struct Crtc {
        file: c_int,
        index: c_uint,
    }

    impl Crtc {
        /// raylib does not hand out the device it draws on, but that is among the files this program has open. Only the
        /// output in use counts refreshes.
        pub fn find() -> Option<Self> {
            let open = std::fs::read_dir("/proc/self/fd").ok()?.flatten();
            let displays = open.filter(|file| std::fs::read_link(file.path()).is_ok_and(|to| to.to_string_lossy().starts_with("/dev/dri/card")));
            let files = displays.filter_map(|file| file.file_name().to_str()?.parse().ok());
            files.flat_map(|file| (0..4).map(move |index| Self { file, index })).find(|output| output.refresh().is_some())
        }

        fn ask(&self, kind: c_uint, sequence: c_uint) -> Option<u32> {
            loop {
                let mut vblank = WaitVblank { kind: kind | self.index << 1, sequence, ..Default::default() };
                if unsafe { ioctl(self.file, WAIT_VBLANK, &mut vblank as *mut WaitVblank) } == 0 {
                    return Some(vblank.sequence);
                }
                if Error::last_os_error().kind() != ErrorKind::Interrupted {
                    return None;
                }
            }
        }
    }

    impl Screen for Crtc {
        fn refresh(&self) -> Option<u32> {
            self.ask(RELATIVE, 0)
        }

        fn wait_for(&self, number: u32) -> Option<u32> {
            self.ask(ABSOLUTE, number)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A screen whose refreshes pass only while somebody works or waits.
    struct Fake<'a>(&'a Cell<Option<u32>>);

    impl Screen for Fake<'_> {
        fn refresh(&self) -> Option<u32> {
            self.0.get()
        }

        fn wait_for(&self, number: u32) -> Option<u32> {
            assert!(number.wrapping_sub(self.0.get()?) as i32 <= 2, "nobody should wait that long");
            self.0.set(Some(number));
            self.0.get()
        }
    }

    #[test]
    fn pictures_come_at_every_other_refresh_and_late_ones_at_once() {
        // The count runs over on the way.
        let clock = Cell::new(Some(u32::MAX - 6));
        let mut beat = Beat::new(Fake(&clock)).unwrap();
        let mut shown = Vec::new();
        for work in [0, 1, 0, 1, 2, 1, 5, 1, 0] {
            clock.set(clock.get().map(|now| now.wrapping_add(work)));
            assert!(beat.wait(2));
            shown.push(clock.get().unwrap());
        }
        let gaps: Vec<u32> = shown.windows(2).map(|pair| pair[1].wrapping_sub(pair[0])).collect();
        assert_eq!(gaps, [2, 2, 2, 2, 2, 5, 2, 2]);
    }

    #[test]
    fn a_lost_beat_is_looked_for_again_but_not_forever() {
        let mut trust = Trust::default();
        assert!(!trust.look_again(true), "it is there");
        // The handheld wakes up again and again.
        for _ in 0..20 {
            assert!(trust.look_again(false));
            assert!(!trust.look_again(true));
        }
        // The screen never answers.
        let tries = (0..100).filter(|_| trust.look_again(false)).count();
        assert_eq!(tries as u32, TRIES);
    }

    #[test]
    fn a_screen_that_counts_anew_or_not_at_all_holds_nobody_up() {
        let clock = Cell::new(Some(90_000));
        let mut beat = Beat::new(Fake(&clock)).unwrap();
        clock.set(Some(3));
        assert!(beat.wait(2));
        assert_eq!(clock.get(), Some(3), "it does not wait for refresh 90002");
        assert!(beat.wait(2));
        assert_eq!(clock.get(), Some(5));
        clock.set(None);
        assert!(!beat.wait(2));
        assert!(Beat::new(Fake(&clock)).is_none());
        assert!(cfg!(all(target_os = "linux", feature = "gizlet-os")) || find().is_none());
    }
}
