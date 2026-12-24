//! When the graphics chip is done with a picture.
//!
//! How long it works on one decides how sharp a picture a handheld can afford. It does so on its own, while the
//! program goes on, and to wait for it only to know would cost what is to be saved. The handhelds' system hands
//! out a file for everything the chip has been told, and that file keeps the moment at which it was done. So it is
//! enough to look now and then.
use std::collections::VecDeque;

/// What a picture took, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// From the beginning of the picture until the chip had been told all of it
    pub told: f32,
    /// How long the chip then worked on it
    pub drawn: f32,
    /// Share of the screen's width and height that the 3D picture had
    pub scale: f32,
}

/// More pictures than can be on their way. What is older than that will never be known.
const ON_THE_WAY: usize = 6;

/// Something that remembers when the chip was done with it.
pub trait Receipt {
    /// Seconds on the clock of `told`, `None` while the chip is still at it. `Err` if it has failed.
    fn done(&self) -> Result<Option<f64>, ()>;
}

/// The pictures that the chip is working on.
pub struct Orders<R> {
    /// When each was begun, when the chip had been told all of it, and at which scale
    waiting: VecDeque<(f64, f64, f32, R)>,
    /// When the chip was done with the last one
    free: f64,
}

impl<R> Default for Orders<R> {
    fn default() -> Self {
        Self { waiting: VecDeque::new(), free: 0.0 }
    }
}

impl<R: Receipt> Orders<R> {
    pub fn add(&mut self, begun: f64, told: f64, scale: f32, receipt: R) {
        if self.waiting.len() >= ON_THE_WAY {
            self.waiting.pop_front();
        }
        self.waiting.push_back((begun, told, scale, receipt));
    }

    /// The next picture that is done, the oldest first.
    pub fn next_done(&mut self) -> Option<Load> {
        loop {
            let (begun, told, scale, receipt) = self.waiting.front()?;
            let done = match receipt.done() {
                Ok(None) => return None,
                Ok(Some(done)) => Some(done),
                Err(()) => None,
            };
            // It takes one after the other: before it was free it cannot have begun.
            let load = done.map(|done| Load { told: (told - begun) as f32, drawn: (done - told.max(self.free)).max(0.0) as f32, scale: *scale });
            self.free = done.unwrap_or(self.free);
            self.waiting.pop_front();
            if load.is_some() {
                return load;
            }
        }
    }
}

#[cfg(all(target_os = "linux", feature = "gizlet-os"))]
pub use files::{now, Chip};

#[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
pub use nowhere::{now, Chip};

/// Everywhere else nobody asks.
#[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
mod nowhere {
    pub enum Chip {}

    impl super::Receipt for Chip {
        fn done(&self) -> Result<Option<f64>, ()> {
            match *self {}
        }
    }

    impl Chip {
        pub fn find() -> Option<Self> {
            None
        }

        pub fn receipt(&self) -> Option<Self> {
            match *self {}
        }
    }

    pub fn now() -> f64 {
        0.0
    }
}

#[cfg(all(target_os = "linux", feature = "gizlet-os"))]
mod files {
    use raylib_sys as rl;
    use std::{
        ffi::{c_int, c_long, c_ulong, c_void, CStr},
        mem::transmute,
        os::fd::{AsRawFd, FromRawFd, OwnedFd},
        ptr::null,
    };

    type Handle = *const c_void;
    /// `EGL_ANDROID_native_fence_sync`
    const NATIVE_FENCE: u32 = 0x3144;

    /// `struct sync_file_info`
    #[repr(C)]
    #[derive(Default)]
    struct FileInfo {
        name: [u8; 32],
        status: i32,
        flags: u32,
        count: u32,
        pad: u32,
        fences: u64,
    }

    /// `struct sync_fence_info`
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FenceInfo {
        object: [u8; 32],
        driver: [u8; 32],
        status: i32,
        flags: u32,
        nanos: u64,
    }
    /// `_IOWR('>', 4, struct sync_file_info)`
    const FILE_INFO: c_ulong = 3 << 30 | (size_of::<FileInfo>() as c_ulong) << 16 | (b'>' as c_ulong) << 8 | 4;

    unsafe extern "C" {
        fn ioctl(file: c_int, request: c_ulong, ...) -> c_int;
        fn clock_gettime(clock: c_int, time: *mut [c_long; 2]) -> c_int;
    }

    /// Seconds on the clock that the files go by
    pub fn now() -> f64 {
        const MONOTONIC: c_int = 1;
        let mut time = [0; 2];
        unsafe { clock_gettime(MONOTONIC, &mut time) };
        time[0] as f64 + time[1] as f64 * 1e-9
    }

    /// The way to those files
    pub struct Chip {
        display: Handle,
        create: unsafe extern "C" fn(Handle, u32, *const i32) -> Handle,
        file: unsafe extern "C" fn(Handle, Handle) -> c_int,
        destroy: unsafe extern "C" fn(Handle, Handle) -> u32,
        flush: unsafe extern "C" fn(),
    }

    pub struct Fence(OwnedFd);

    impl Chip {
        /// Needs the window. `None` if this system has no such files.
        pub fn find() -> Option<Self> {
            let get = |name: &CStr| unsafe { rl::rlGetProcAddress(name.as_ptr()) };
            unsafe {
                let current: Option<unsafe extern "C" fn() -> Handle> = transmute(get(c"eglGetCurrentDisplay"));
                let chip = Self {
                    display: current?(),
                    create: transmute::<_, Option<_>>(get(c"eglCreateSyncKHR"))?,
                    file: transmute::<_, Option<_>>(get(c"eglDupNativeFenceFDANDROID"))?,
                    destroy: transmute::<_, Option<_>>(get(c"eglDestroySyncKHR"))?,
                    flush: transmute::<_, Option<_>>(get(c"glFlush"))?,
                };
                (!chip.display.is_null() && chip.receipt().is_some()).then_some(chip)
            }
        }

        /// For everything the chip has been told so far
        pub fn receipt(&self) -> Option<Fence> {
            unsafe {
                let sync = (self.create)(self.display, NATIVE_FENCE, null());
                if sync.is_null() {
                    return None;
                }
                (self.flush)();
                let file = (self.file)(self.display, sync);
                (self.destroy)(self.display, sync);
                (file >= 0).then(|| Fence(OwnedFd::from_raw_fd(file)))
            }
        }
    }

    impl super::Receipt for Fence {
        fn done(&self) -> Result<Option<f64>, ()> {
            let mut fences = [FenceInfo::default(); 4];
            let mut info = FileInfo { count: fences.len() as u32, fences: fences.as_mut_ptr() as u64, ..Default::default() };
            if unsafe { ioctl(self.0.as_raw_fd(), FILE_INFO, &mut info as *mut FileInfo) } != 0 || info.status < 0 {
                return Err(());
            }
            if info.status == 0 {
                return Ok(None);
            }
            let last = fences[..(info.count as usize).min(fences.len())].iter().map(|fence| fence.nanos).max();
            last.map(|nanos| Some(nanos as f64 * 1e-9)).ok_or(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    /// The chip is done with it at the time in the cell, or fails if that is negative.
    struct Paper(Rc<Cell<f64>>, f64);

    impl Receipt for Paper {
        fn done(&self) -> Result<Option<f64>, ()> {
            if self.1 < 0.0 { Err(()) } else { Ok((self.0.get() >= self.1).then_some(self.1)) }
        }
    }

    #[test]
    fn the_time_of_the_chip_is_counted_from_when_it_was_free() {
        let clock = Rc::new(Cell::new(0.0));
        let mut orders = Orders::default();
        // The second one is told while the chip is still busy with the first, the third fails, the fourth finds it idle.
        for (begun, told, done) in [(0.000, 0.010, 0.040), (0.033, 0.036, 0.062), (0.066, 0.070, -1.0), (0.099, 0.105, 0.120)] {
            orders.add(begun, told, 0.5, Paper(clock.clone(), done));
        }
        assert_eq!(orders.next_done(), None);
        clock.set(0.050);
        let near = |load: Option<Load>, told: f32, drawn: f32| {
            let load = load.expect("it is done");
            assert!((load.told - told).abs() < 1e-5 && (load.drawn - drawn).abs() < 1e-5 && load.scale == 0.5, "{load:?}");
        };
        near(orders.next_done(), 0.010, 0.030);
        assert_eq!(orders.next_done(), None);
        clock.set(0.200);
        near(orders.next_done(), 0.003, 0.022);
        near(orders.next_done(), 0.006, 0.015);
        assert_eq!(orders.next_done(), None);
    }

    #[test]
    fn what_never_gets_done_is_forgotten() {
        let clock = Rc::new(Cell::new(1.0));
        let mut orders = Orders::default();
        orders.add(0.0, 0.0, 1.0, Paper(clock.clone(), 9.0));
        for k in 0..ON_THE_WAY {
            orders.add(0.1 * k as f64, 0.1 * k as f64, 1.0, Paper(clock.clone(), 0.1 * k as f64 + 0.05));
        }
        assert_eq!((0..99).map_while(|_| orders.next_done()).count(), ON_THE_WAY);
        assert!(cfg!(all(target_os = "linux", feature = "gizlet-os")) || Chip::find().is_none());
    }
}
