//! The page around the web build. `web/library.js` does the work.
use std::{cell::Cell, time::Instant};

unsafe extern "C" {
    fn el_screen_pixels(axis: i32) -> i32;
    fn el_unpack_assets();
    fn el_breathe(pieces: i32);
    fn el_next_frame(fps: i32) -> f64;
    fn el_playing();
    fn el_stopped();
    fn el_lite() -> i32;
}

/// Has the page show it when the game breaks down, which would otherwise go unnoticed.
pub fn watch_over() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        usual(panic);
        unsafe { el_stopped() };
    }));
}

/// Width and height of the picture in pixels of the screen.
pub fn size() -> (i32, i32) {
    unsafe { (el_screen_pixels(0), el_screen_pixels(1)) }
}

/// Puts the downloaded files into the folder `assets`.
pub fn unpack_assets() {
    unsafe { el_unpack_assets() };
}

thread_local! {
    static LOADING: Cell<bool> = const { Cell::new(true) };
    static PIECES: Cell<(i32, Option<Instant>)> = const { Cell::new((0, None)) };
}

/// Says that one more piece of the loading is done, and gives the browser a moment now and then to show it. Once the
/// game goes on it gets none: it would show a picture that is only half done.
pub fn breathe() {
    if !LOADING.get() {
        return;
    }
    let (pieces, last) = PIECES.get();
    let due = last.is_none_or(|last| last.elapsed().as_millis() > 80);
    if due {
        unsafe { el_breathe(pieces + 1) };
    }
    PIECES.set((pieces + 1, if due { Some(Instant::now()) } else { last }));
}

/// The first picture is drawn: the page can stop showing how the loading goes.
pub fn playing() {
    LOADING.set(false);
    unsafe { el_playing() };
}

/// Waits for the moment to draw the next picture, `fps` of them a second. Returns the seconds between the moments
/// at which the screen shows the last one and this one; `GetFrameTime` would tell when they were drawn.
pub fn next_frame(fps: i32) -> f32 {
    unsafe { el_next_frame(fps) as f32 }
}

/// Whether to draw the light tier. The page can ask for the full one.
pub fn lite() -> bool {
    unsafe { el_lite() == 1 }
}
