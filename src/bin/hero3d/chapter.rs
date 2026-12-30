//! Which chapter Hero walks through, and the ground he finds under him there.
//!
//! `sim.rs` asks only here. The valley of chapter 1 answers with `scene`, `world_spec` and `wpe`, exactly as it did
//! before there was a second chapter; the gorge of chapter 2 answers with `world_spec_ch2`, whose roads lie in layers.
use super::{
    scene,
    world_spec::{world_spec, SurfaceKind},
    world_spec_ch2::gorge,
};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chapter {
    /// 1: 水灵之谷
    Valley,
    /// 2: 风灵之峡
    Gorge,
}

static NOW: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    /// Tests run side by side, each in the chapter it asks for.
    static HERE: std::cell::Cell<Chapter> = const { std::cell::Cell::new(Chapter::Valley) };
}

pub fn current() -> Chapter {
    #[cfg(test)]
    return HERE.get();
    #[cfg(not(test))]
    if NOW.load(Relaxed) == 0 { Chapter::Valley } else { Chapter::Gorge }
}

/// Call this before the first `Hero` is made.
pub fn enter(chapter: Chapter) {
    NOW.store(chapter as u8, Relaxed);
}

#[cfg(test)]
pub fn within<T>(chapter: Chapter, act: impl FnOnce() -> T) -> T {
    let before = HERE.replace(chapter);
    let result = act();
    HERE.set(before);
    result
}

/// Where a new journey through this chapter begins, `(x, z)`, and a height just above the ground there.
pub fn spawn() -> (f32, f32, f32) {
    match current() {
        Chapter::Valley => {
            let (x, z) = scene::RING_CENTER;
            (x, z, scene::terrain(x, z) + 1.0)
        }
        Chapter::Gorge => gorge().spawn(),
    }
}

/// What carries a body whose sole is at `foot_y`.
pub fn floor_below(x: f32, z: f32, foot_y: f32, unlocked: u8) -> (f32, SurfaceKind) {
    match current() {
        Chapter::Valley => scene::scene().floor_below(x, z, foot_y, unlocked),
        Chapter::Gorge => gorge().support_below(x, z, foot_y, unlocked),
    }
}

/// The ground at `(x, z)` for a body at the height `sole`: among several layers, the one it stands on.
pub fn ground(x: f32, z: f32, sole: f32) -> f32 {
    match current() {
        Chapter::Valley => scene::terrain(x, z),
        Chapter::Gorge => gorge().support_below(x, z, sole, 0xFF).0,
    }
}

/// How far outside the roads `(x, z)` lies for that body; `<= 0` on them.
pub fn clearance(x: f32, z: f32, sole: f32, unlocked: u8) -> f32 {
    match current() {
        Chapter::Valley => world_spec().playable_corridor_clearance(x, z, unlocked),
        Chapter::Gorge => gorge().clearance(x, z, sole, unlocked),
    }
}

pub fn water_level(x: f32, z: f32, sole: f32) -> Option<f32> {
    match current() {
        Chapter::Valley => scene::water_level_at(x, z),
        Chapter::Gorge => gorge().water_level(x, z, sole),
    }
}

/// The deck of a static model there, if one stands in this chapter.
pub fn deck_floor(x: f32, z: f32, sole: f32) -> Option<f32> {
    match current() {
        Chapter::Valley => super::wpe::static_deck_floor(x, z, sole),
        Chapter::Gorge => None,
    }
}
