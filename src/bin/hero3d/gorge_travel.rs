//! The five stone lanterns of chapter 2 and the way from one to another over the map, as in chapter 1: a lantern is lit
//! with the button, the map opens anywhere once one burns, and clouds hide the leap. What the map looks like is here, too.
use super::{
    atlas::towards,
    crossing::{Crossing, Leap},
    garden::rgb,
    gorge_world::{Greybox, ALTAR},
    input::ActionInput,
    sound::Sfx,
    world_spec_ch2::{gorge, Role, Step, P, STRETCHES},
};
use raylib_sys::{self as rl, Color, Rectangle, Vector2};
use std::f32::consts::TAU;

pub const LANTERNS: usize = 5;
/// Where each stands, at the rim of the road beside its station: the altar, the lock, the court of bamboo, the bridge of
/// grass, and beyond the basket.
pub const LAMPS: [P; LANTERNS] = [(3.4, 50.1, 4.0), (125.6, 91.5, 16.0), (99.5, -58.5, 76.0), (-89.4, 53.8, 4.5), (-55.2, -41.4, 76.0)];
/// He lights one from so far.
pub const REACH: f32 = 2.6;
/// This close to the altar he is at home, and the map does not suggest going there.
const AT_HOME: f32 = 25.0;

/// Where he stands when he has come to the lantern `n`.
pub fn landing(n: usize) -> P {
    // The post of the dry bamboo stands right at the station of the third.
    if n == 2 {
        return (100.33, -56.56, 76.0);
    }
    gorge().stations.iter().find(|s| matches!(s.what, Step::Lamp(k) if k as usize == n)).expect("every lantern has its place").at
}

pub struct Travel {
    pub open: bool,
    pub cursor: usize,
    /// Until the pad held in one direction goes on to the next.
    wait: f32,
    pub clouds: Crossing,
    /// The one he lit or came to last.
    pub last: Option<usize>,
    /// Bit by bit the stretches he has set foot on.
    pub seen: u64,
}

impl Travel {
    pub fn new() -> Self {
        Self { open: false, cursor: 0, wait: 0.0, clouds: Crossing::new(), last: None, seen: 0 }
    }

    /// Nothing else moves while he looks at the map or the clouds are closed.
    pub fn holds(&self) -> bool {
        self.open || self.clouds.holds()
    }

    /// The map opens on the lantern he most likely wants: from anywhere the one at the altar, from there the last one.
    pub fn open_map(&mut self, here: P, lit: u8) {
        let at = |n: usize| near(landing(n), here, REACH);
        let home = near(ALTAR, here, AT_HOME);
        let other = |n: &usize| lit & 1 << n != 0 && !at(*n) && !(home && *n == 0);
        let any = || (0..LANTERNS).find(|n| lit & 1 << n != 0);
        self.cursor = Some(0).filter(other).or(self.last.filter(other)).or_else(|| (0..LANTERNS).find(other)).or_else(any).unwrap_or(0);
        (self.open, self.wait) = (true, 0.0);
    }

    /// Whether the button would take him anywhere.
    pub fn leads_away(&self, here: P, lit: u8) -> bool {
        lit & 1 << self.cursor != 0 && !near(landing(self.cursor), here, REACH)
    }

    /// The map and the clouds. `Some` when, behind them, he is to be set down at that lantern.
    pub fn step(&mut self, dt: f32, raw: ActionInput, here: P, lit: u8, play: &mut impl FnMut(Sfx)) -> Option<usize> {
        if let Some(Leap::Lantern(n)) = self.clouds.step(dt) {
            (self.open, self.last) = (false, Some(n));
            return Some(n);
        }
        if !self.open || self.clouds.holds() {
            return None;
        }
        if raw.pause_pressed || raw.cancel_pressed || raw.map_pressed {
            self.open = false;
            play(Sfx::SwitchClick);
            return None;
        }
        let push = raw.move_x.hypot(raw.move_y);
        self.wait = if push > 0.45 { (self.wait - dt).max(0.0) } else { 0.0 };
        if push > 0.45 && self.wait <= 0.0 {
            let all: [bool; LANTERNS] = std::array::from_fn(|n| lit & 1 << n != 0);
            if let Some(next) = towards(self.cursor, (raw.move_x / push, raw.move_y / push), &LAMPS.map(plan), &all) {
                (self.cursor, self.wait) = (next, 0.30);
                play(Sfx::SwitchClick);
            }
        }
        if (raw.confirm_pressed || raw.interact_pressed) && self.leads_away(here, lit) {
            self.clouds.begin(Leap::Lantern(self.cursor));
            play(Sfx::UiConfirm);
        }
        None
    }

    /// He sets foot on every road at that place.
    pub fn walks(&mut self, here: P) {
        for l in &gorge().layers {
            let (y, out) = l.at(here.0, here.1);
            if out <= 0.0 && (y - here.2).abs() < 0.4 {
                self.seen |= 1 << l.stretch;
            }
        }
    }
}

fn near(a: P, b: P, reach: f32) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) < reach && (a.2 - b.2).abs() < 2.0
}

/// Where a place lies on the plan, in metres of the plan: what lies higher moves up a little, so that roads over each
/// other can be told apart.
/// A cave is drawn where the mountain is that it lies in.
pub fn plan(p: P) -> (f32, f32) {
    let (x, z, y) = super::gorge_caves::outside(p);
    (x, z - 0.16 * y)
}

fn dot(at: Vector2, r: f32, color: Color) {
    unsafe { rl::DrawCircleV(at, r, color) };
}

/// The map over the picture.
pub fn draw_map(world: &Greybox, w: f32, h: f32) {
    let t = &world.travel;
    if !t.open {
        return;
    }
    let time = unsafe { rl::GetTime() } as f32;
    // The paper, and the plan as large as fits on it
    let (wide, high) = if w / h > 1.45 { (h * 0.86 * 1.45, h * 0.86) } else { (w * 0.92, w * 0.92 / 1.45) };
    let paper = Rectangle { x: (w - wide) * 0.5, y: (h - high) * 0.5, width: wide, height: high };
    let (lo, hi) = gorge().layers.iter().flat_map(|l| [plan(l.a), plan(l.b)]).fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(lo, hi), p| {
        ((lo.0.min(p.0), lo.1.min(p.1)), (hi.0.max(p.0), hi.1.max(p.1)))
    });
    let k = (wide * 0.88 / (hi.0 - lo.0)).min(high * 0.84 / (hi.1 - lo.1));
    let place = |p: P| {
        let (x, y) = plan(p);
        Vector2 { x: w * 0.5 + (x - 0.5 * (lo.0 + hi.0)) * k, y: h * 0.5 + (y - 0.5 * (lo.1 + hi.1)) * k }
    };
    unsafe {
        rl::DrawRectangle(0, 0, w as i32 + 1, h as i32 + 1, rgb(0x0E1822).alpha(0.60));
        rl::DrawRectangleRounded(Rectangle { x: paper.x + 5.0, y: paper.y + 8.0, ..paper }, 0.06, 8, rgb(0x0C121A).alpha(0.45));
        rl::DrawRectangleRounded(paper, 0.06, 8, rgb(0xEDE3C8));
    }
    // Lower roads first, each as one line with its rim; where he has not been they are no more than a hint.
    let map = gorge();
    let of = |k: usize| map.layers.iter().filter(move |l| l.stretch == k && l.mover.is_none() && l.open(world.hero.unlocked_platforms));
    let high = |k: usize| of(k).map(|l| l.a.2.max(l.b.2)).fold(f32::MIN, f32::max);
    let mut order: Vec<usize> = (0..STRETCHES.len()).filter(|&k| of(k).next().is_some()).collect();
    order.sort_by(|&a, &b| high(a).total_cmp(&high(b)));
    for k_ in order {
        let seen = t.seen & 1 << k_ != 0;
        let way = matches!(STRETCHES[k_].role, Role::Main | Role::Side);
        if !seen && !way {
            continue;
        }
        let paint = if seen { super::gorge::paint_of(k_) } else { rgb(0xD9CDAE) };
        // Where a mechanism takes him on, a row of dots
        for l in map.links.iter().filter(|l| l.stretch == k_) {
            let (a, b) = (place(l.from), place(l.to));
            let n = ((b.x - a.x).hypot(b.y - a.y) / (h * 0.011)).ceil().max(1.0) as usize;
            for i in 0..=n {
                let u = i as f32 / n as f32;
                dot(Vector2 { x: a.x + (b.x - a.x) * u, y: a.y + (b.y - a.y) * u }, h * 0.0030, if seen { rgb(0x6B5B43) } else { paint });
            }
        }
        for rim in [true, false] {
            if rim && !seen {
                continue;
            }
            let color = if rim { rgb(0x6B5B43) } else { paint };
            for l in of(k_) {
                let r = (l.hw * k).max(h * 0.0045) * if seen { 1.15 } else { 0.9 } + if rim { h * 0.0022 } else { 0.0 };
                let (a, b) = (place(l.a), place(l.b));
                unsafe { rl::DrawLineEx(a, b, 2.0 * r, color) };
                dot(a, r, color);
                dot(b, r, color);
            }
        }
    }
    let ring = |at: Vector2, r: f32, turn: f32, color: Color| {
        for n in 0..14 {
            let a = n as f32 * TAU / 14.0 + turn;
            dot(Vector2 { x: at.x + a.cos() * r, y: at.y + a.sin() * r }, r * 0.10, color);
        }
    };
    let size = h * 0.021;
    // She calls him home.
    if world.story.woken && !world.blessed {
        let wave = (time * 0.9).fract();
        unsafe { rl::DrawRing(place(ALTAR), size * (1.2 + 3.4 * wave), size * (1.45 + 3.4 * wave), 0.0, 360.0, 40, rgb(0x2FB79A).alpha((1.0 - wave).powi(2))) };
    }
    for n in 0..LANTERNS {
        let (lit, known) = (world.lamps & 1 << n != 0, near_seen(t.seen, n));
        if !lit && !known {
            continue;
        }
        let p = place(LAMPS[n]);
        if t.cursor == n {
            ring(p, size * (1.75 + 0.10 * (time * 3.8).sin()), time * 0.6, rgb(0xC98A1E));
        } else if near(landing(n), world.here(), REACH) {
            ring(p, size * 1.5, -time * 0.4, rgb(0x2E9BB8));
        }
        dot(p, size * 1.06, rgb(0x4A4436));
        dot(p, size * 0.90, if lit { rgb(0xFFD66B) } else { rgb(0xA8A79C) });
        if lit {
            dot(p, size * 0.42, rgb(0xFFF6D2));
        }
    }
    // Himself, hopping a little where he stands
    let (p, hop) = (place(world.here()), (time * 3.4).sin().abs() * size * 0.45);
    dot(p, size * 0.36, rgb(0x141C22).alpha(0.35));
    let head = Vector2 { x: p.x, y: p.y - size * 0.75 - hop };
    dot(head, size * 0.72, rgb(0xFFFFFF));
    dot(head, size * 0.58, rgb(0x1C1E24));
    for x in [-0.2, 0.2] {
        dot(Vector2 { x: head.x + x * size, y: head.y }, size * 0.10, rgb(0xFFFFFF));
    }
}

/// Whether he has been on the road that lantern stands at.
fn near_seen(seen: u64, n: usize) -> bool {
    gorge().stations.iter().any(|s| matches!(s.what, Step::Lamp(k) if k as usize == n) && seen & 1 << s.stretch != 0)
}

/// Clouds that come in from the rim and close over everything.
pub fn draw_clouds(clouds: &Crossing, w: f32, h: f32) {
    let cover = clouds.cover();
    if cover <= 0.0 {
        return;
    }
    if clouds.is_closed() {
        unsafe { rl::DrawRectangle(0, 0, w as i32 + 1, h as i32 + 1, rgb(0xF1F6F2)) };
        return;
    }
    let soft = cover * cover * (3.0 - 2.0 * cover);
    let far = w.hypot(h) * 0.5;
    for ring in (0..7).rev() {
        // From beyond the corners to the middle
        let r = far * (1.12 - 1.12 * soft) + far * 0.19 * ring as f32;
        let n = 26 - ring;
        for i in 0..n {
            let a = i as f32 * TAU / n as f32 + ring as f32 * 0.37;
            let at = Vector2 { x: w * 0.5 + a.cos() * r, y: h * 0.5 + a.sin() * r };
            dot(at, far * (0.16 + 0.03 * (i as f32 * 2.3).sin()), if (i + ring) % 3 == 0 { rgb(0xDCEBE4) } else { rgb(0xF1F6F2) });
        }
    }
}
