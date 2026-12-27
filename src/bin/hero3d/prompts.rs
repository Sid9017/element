//! Button prompts after the scheme of After The Wind: a row of key caps at the bottom right that lists
//! only what can be done at this moment, and a paper slip above anything that answers to A. The game
//! shows no text, so every action is a pictogram. `tools/ui/paint_keys.py` paints the sheet.

use crate::{
    input::{Button, Controls, Face},
    sim::{Form, Hero},
    story::Story,
};
use raylib_sys::{self as rl, Color, Rectangle, Texture2D, Vector2 as P};

/// What a button does, in the order of the pictograms on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Jump,
    JumpAgain,
    Rise,
    LookCloser,
    LookWide,
    OpenMap,
    Light,
    TipLever,
    KickLog,
    ClearTwigs,
    LiftSluice,
    BackToInk,
    ChangeForm,
    Resume,
    LastLantern,
    Close,
    Choose,
    Travel,
}
const ACTS: usize = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// The moment for this move is now
    Gold,
    /// Spent until Hero lands
    Faint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub buttons: &'static [Button],
    pub act: Act,
    pub tone: Tone,
}

const A: &[Button] = &[Button::A];
const B: &[Button] = &[Button::B];
const X: &[Button] = &[Button::X];
const Y: &[Button] = &[Button::Y];
const L1: &[Button] = &[Button::L1];
const PAD: &[Button] = &[Button::Up, Button::Left, Button::Down, Button::Right];
const SHOULDERS: &[Button] = &[Button::L2, Button::R2];
const START: &[Button] = &[Button::Start];
const SELECT: &[Button] = &[Button::Select];

/// A menu is open, so its prompts lie on a stroke of ink.
fn in_menu(hero: &Hero, story: &Story) -> bool {
    story.fast_travel_open || hero.paused
}

/// What the buttons do right now, from left to right. Interactables show their own slip on A above them,
/// while jumping stays on X so standing near a lantern or lever never hides Jump.
pub fn offered(hero: &Hero, story: &Story) -> Vec<Prompt> {
    let plain = |buttons, act| Prompt { buttons, act, tone: Tone::Plain };
    let mut row = Vec::with_capacity(4);
    if story.fast_travel_open {
        if story.lit_count() >= 2 {
            row.push(plain(PAD, Act::Choose));
        }
        if story.can_travel() {
            row.push(plain(A, Act::Travel));
        }
        row.push(plain(B, Act::Close));
        return row;
    }
    if hero.paused {
        return vec![plain(SELECT, Act::LastLantern), plain(START, Act::Resume)];
    }
    if story.is_input_locked() {
        return row;
    }
    if hero.unlocked_forms >= 2 {
        row.push(plain(SHOULDERS, Act::ChangeForm));
    }
    if hero.form != Form::Ink {
        row.push(plain(B, Act::BackToInk));
    }
    row.push(plain(L1, if hero.close { Act::LookWide } else { Act::LookCloser }));
    if story.can_open_map() {
        row.push(plain(Y, Act::OpenMap));
    }
    row.push(match hero.jumps {
        _ if hero.form == Form::Wind => plain(X, Act::Rise),
        2.. => plain(X, Act::Jump),
        1 => Prompt { buttons: X, act: Act::JumpAgain, tone: Tone::Gold },
        0 => Prompt { buttons: X, act: Act::JumpAgain, tone: Tone::Faint },
    });
    row
}

#[derive(Clone, Copy)]
struct Slot {
    prompt: Prompt,
    faces: [Option<Face>; 4],
    shown: f32,
}

/// The row as it is on screen: entries slide and fade when they come and go.
#[derive(Default)]
pub struct Prompts {
    slots: Vec<Slot>,
    menu: bool,
    use_key: Option<Face>,
}

impl Prompts {
    pub fn follow(&mut self, hero: &Hero, story: &Story, controls: &Controls, dt: f32) {
        let menu = in_menu(hero, story);
        if menu != self.menu {
            self.slots.clear();
            self.menu = menu;
        }
        self.use_key = controls.face(Button::A);
        let row: Vec<Slot> = offered(hero, story)
            .into_iter()
            .map(|prompt| {
                let face = |k: usize| prompt.buttons.get(k).and_then(|&b| controls.face(b));
                // One directional pad stands for all of its sides.
                let faces = std::array::from_fn(|k| face(k).filter(|&one| !is_pad(one) || !(0..k).any(|j| face(j).is_some_and(is_pad))));
                Slot { prompt, faces, shown: 0.0 }
            })
            .filter(|slot| slot.faces.iter().any(Option::is_some))
            .collect();
        let step = dt * 7.0;
        for old in &mut self.slots {
            match row.iter().find(|new| new.prompt.buttons == old.prompt.buttons) {
                Some(new) => *old = Slot { shown: (old.shown + step).min(1.0), ..*new },
                None => old.shown -= step,
            }
        }
        self.slots.retain(|slot| slot.shown > 0.0);
        // A new entry goes in front of the first one that follows it in the row.
        for (i, new) in row.iter().enumerate().rev() {
            if self.slots.iter().any(|old| old.prompt.buttons == new.prompt.buttons) {
                continue;
            }
            let next = row.get(i + 1).and_then(|n| self.slots.iter().position(|old| old.prompt.buttons == n.prompt.buttons));
            self.slots.insert(next.unwrap_or(self.slots.len()), Slot { shown: step.min(1.0), ..*new });
        }
    }

    /// The row at the bottom right of a `vw` × `vh` screen, `size` times as large as on a desktop.
    pub fn draw_row(&self, sheet: Texture2D, vw: f32, vh: f32, size: f32) {
        let smooth = |u: f32| u * u * (3.0 - 2.0 * u);
        let width = |slot: &Slot| {
            let caps: f32 = slot.faces.iter().flatten().map(|&face| cap_width(face)).sum();
            (caps + 3.0 + PICTOGRAM + 16.0) * size
        };
        let total: f32 = self.slots.iter().map(|slot| width(slot) * smooth(slot.shown)).sum();
        if total <= 0.0 {
            return;
        }
        let y = vh - 38.0 * size;
        let mut x = vw - 14.0 * size - total;
        if self.menu {
            // The dry end of the stroke points into the picture.
            let long = total + 110.0 * size;
            let stroke = Rectangle { x: 0.0, y: 384.0, width: -1024.0, height: 96.0 };
            let shown = self.slots.iter().map(|slot| slot.shown).fold(0.0, f32::max);
            put(sheet, stroke, P::new(vw + 14.0 * size - long * 0.5, y), P::new(long, 62.0 * size), tint([255; 3], shown));
        }
        for slot in &self.slots {
            let shown = smooth(slot.shown);
            let faint = if slot.prompt.tone == Tone::Faint { 0.42 } else { 1.0 };
            let mut at = x;
            for &face in slot.faces.iter().flatten() {
                let wide = cap_width(face) * size;
                draw_cap(sheet, face, P::new(at + wide * 0.5, y), 0.5 * size, false, shown * faint);
                at += wide;
            }
            let paint = match slot.prompt.tone {
                Tone::Gold => [255, 214, 104],
                _ => [255, 255, 255],
            };
            let centre = P::new(at + (3.0 + PICTOGRAM * 0.5) * size, y);
            let span = PICTOGRAM * 1.12 * size;
            put(sheet, pictogram(slot.prompt.act, false), centre, P::new(span, span), tint(paint, shown * faint));
            x += width(slot) * shown;
        }
    }

    /// The slip above something that answers to A, `centre` being its middle.
    pub fn draw_slip(&self, sheet: Texture2D, act: Act, centre: P, size: f32, alpha: f32) {
        let Some(face) = self.use_key else {
            return;
        };
        let key = cap_width(face) * 0.80 * size;
        let picture = 32.0 * size;
        let inner = key + 5.0 * size + picture;
        // Three parts, so that a wide key stretches the paper but not its corners
        let (end, high) = (24.0 * size, 48.0 * size);
        let middle = (inner + 22.0 * size - 2.0 * end).max(1.0);
        let left = centre.x - middle * 0.5 - end;
        for (from, wide, at, long) in [(320.0, 48.0, left, end), (368.0, 96.0, left + end, middle), (464.0, 48.0, left + end + middle, end)] {
            let part = Rectangle { x: from, y: 288.0, width: wide, height: 96.0 };
            put(sheet, part, P::new(at + long * 0.5, centre.y), P::new(long, high), tint([255; 3], alpha));
        }
        let (start, y) = (centre.x - inner * 0.5, centre.y - 1.0 * size);
        draw_cap(sheet, face, P::new(start + key * 0.5, y), 0.40 * size, true, alpha);
        put(sheet, pictogram(act, true), P::new(start + inner - picture * 0.5, y), P::new(picture, picture), tint(INK, alpha));
    }
}

/// Hero cut out of paper, for the map; `side` is that of the whole cell.
pub fn draw_hero_mark(sheet: Texture2D, centre: P, side: f32) {
    put(sheet, HERO_MARK, centre, P::new(side, side), tint([255; 3], 1.0));
}

/// The cell behind the last pictogram
const HERO_MARK: Rectangle = Rectangle { x: 576.0, y: 768.0, width: 96.0, height: 96.0 };

const INK: [u8; 3] = [46, 35, 28];
/// Room for a pictogram in the row
const PICTOGRAM: f32 = 36.0;

fn tint([r, g, b]: [u8; 3], alpha: f32) -> Color {
    Color::new(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

fn put(sheet: Texture2D, part: Rectangle, centre: P, size: P, colour: Color) {
    if sheet.id > 0 && colour.a > 0 {
        let to = Rectangle { x: centre.x, y: centre.y, width: size.x, height: size.y };
        unsafe { rl::DrawTexturePro(sheet, part, to, size * 0.5, 0.0, colour) };
    }
}

/// `plain`: only the shape, to be tinted; otherwise white with a dark outline.
fn pictogram(act: Act, plain: bool) -> Rectangle {
    let k = act as usize + if plain { ACTS } else { 0 };
    Rectangle { x: (k % 10 * 96) as f32, y: (480 + k / 10 * 96) as f32, width: 96.0, height: 96.0 }
}

/// The label of a key: its cell on the sheet
fn label(key: usize) -> Rectangle {
    Rectangle { x: (key % 21 * 48) as f32, y: (key / 21 * 48) as f32, width: 48.0, height: 48.0 }
}

/// Enter, Space and Backspace are long keys.
fn is_wide(key: usize) -> bool {
    matches!(key, 40 | 41 | 43)
}

fn cap_width(face: Face) -> f32 {
    match face {
        Face::Key(key) if is_wide(key) => 71.0,
        _ => 40.0,
    }
}

fn is_pad(face: Face) -> bool {
    matches!(face, Face::Handheld(11..=14) | Face::Place(11..=14))
}

/// The cap and the label for a face. `teal`: the round one used on a slip, for a white label.
fn cap(face: Face, teal: bool) -> (Rectangle, Option<Rectangle>) {
    let cell = |k: usize| Rectangle { x: (k * 96) as f32, y: 192.0, width: 96.0, height: 96.0 };
    let wide = |k: usize| Rectangle { x: (k * 160) as f32, y: 288.0, width: 160.0, height: 96.0 };
    let place = |k: usize| Rectangle { x: (512 + k * 96) as f32, y: 288.0, width: 96.0, height: 96.0 };
    let letter = |c: char| Some(label(c as usize - 'A' as usize));
    match face {
        Face::Key(key) if is_wide(key) => (wide(teal as usize), Some(label(key))),
        Face::Key(key) => (cell(if teal { 4 } else { 0 }), Some(label(key))),
        // The order of `gizlet_device_input::POSITIONS`
        Face::Handheld(at @ 0..=3) => (cell(if teal { 4 } else { 1 }), letter(['B', 'A', 'Y', 'X'][at])),
        Face::Place(at @ 0..=3) => (place(at), None),
        Face::Handheld(at) | Face::Place(at) => match at {
            4 => (cell(5), None),
            6 => (cell(6), None),
            7 | 9 | 15 => (cell(if teal { 4 } else { 2 }), letter('L')),
            8 | 10 | 16 => (cell(if teal { 4 } else { 3 }), letter('R')),
            _ => (cell(7), None),
        },
    }
}

fn draw_cap(sheet: Texture2D, face: Face, centre: P, size: f32, teal: bool, alpha: f32) {
    let (paper, mark) = cap(face, teal);
    put(sheet, paper, centre, P::new(paper.width, paper.height) * size, tint([255; 3], alpha));
    if let Some(mark) = mark {
        // Paper caps are painted a little above the middle of their cell, over their shadow.
        let (colour, lift) = if teal { ([255, 255, 250], 0.0) } else { (INK, 2.0 * size) };
        let span = 48.0 * size * if matches!(face, Face::Key(key) if is_wide(key)) { 1.75 } else { 1.34 };
        put(sheet, mark, centre - P::new(0.0, lift), P::new(span, span), tint(colour, alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{input::ActionInput, physics::Environment, world_spec::world_spec};

    fn on_the_meadow() -> (Hero, Story, Environment) {
        let mut hero = Hero::new();
        let mut story = Story::new();
        hero.teleport_to(0.0, 7.0);
        story.skip_opening(&hero);
        (hero, story, Environment::new())
    }

    fn acts(hero: &Hero, story: &Story) -> Vec<Act> {
        offered(hero, story).iter().map(|p| p.act).collect()
    }

    #[test]
    fn the_row_lists_only_what_works_right_now() {
        let (mut hero, mut story, _) = on_the_meadow();
        assert_eq!(acts(&hero, &story), [Act::LookCloser, Act::Jump]);
        hero.close = true;
        assert_eq!(acts(&hero, &story), [Act::LookWide, Act::Jump]);
        hero.close = false;

        // Another form can be left, and with two of them there is something to change to.
        hero.unlocked_forms = 2;
        hero.form = Form::Water;
        assert_eq!(acts(&hero, &story), [Act::ChangeForm, Act::BackToInk, Act::LookCloser, Act::Jump]);
        hero.form = Form::Wind;
        assert_eq!(acts(&hero, &story).last(), Some(&Act::Rise));
        hero.form = Form::Ink;

        hero.paused = true;
        assert_eq!(acts(&hero, &story), [Act::LastLantern, Act::Resume]);
        hero.paused = false;

        story = Story::new();
        assert!(story.cutscene.is_some() && offered(&hero, &story).is_empty(), "no prompts over a cutscene");
    }

    #[test]
    fn the_second_jump_shows_in_gold_while_it_can_be_made() {
        let (mut hero, story, _) = on_the_meadow();
        let press = ActionInput { jump_pressed: true, jump_held: true, ..Default::default() };
        let last = |hero: &Hero| *offered(hero, &story).last().unwrap();
        hero.step(1.0 / 60.0, press, |_| {});
        assert_eq!((last(&hero).act, last(&hero).tone), (Act::JumpAgain, Tone::Gold));
        hero.step(1.0 / 60.0, press, |_| {});
        assert_eq!((last(&hero).act, last(&hero).tone), (Act::JumpAgain, Tone::Faint));
        for _ in 0..180 {
            hero.step(1.0 / 60.0, ActionInput::default(), |_| {});
        }
        assert_eq!((last(&hero).act, last(&hero).tone), (Act::Jump, Tone::Plain));
    }

    #[test]
    fn a_slip_uses_a_while_jump_stays_on_x() {
        let (mut hero, mut story, mut env) = on_the_meadow();
        let mut walk = |story: &mut Story, hero: &mut Hero, frames: usize| {
            for _ in 0..frames {
                story.step(1.0 / 60.0, hero, &mut env, false, None, &mut |_| {});
            }
        };
        let jump = ActionInput { jump_pressed: true, ..Default::default() };
        let interact = ActionInput { interact_pressed: true, ..Default::default() };
        let lantern = world_spec().lanterns[0];
        hero.teleport_to(lantern.x + 0.9, lantern.z + 0.9);
        walk(&mut story, &mut hero, 40);
        assert!(story.prompt.alpha > 0.9 && story.prompt.act == Act::Light);
        assert_eq!(acts(&hero, &story), [Act::LookCloser, Act::Jump], "X stays Jump while A lights the lantern");
        assert_eq!(offered(&hero, &story).last().unwrap().buttons, X);
        assert!(!story.handle_ui_input(1.0 / 60.0, jump, &mut hero, &mut |_| {}), "X jumps instead of lighting");
        assert!(!story.lanterns_lit[0]);

        assert!(story.handle_ui_input(1.0 / 60.0, interact, &mut hero, &mut |_| {}), "A lights the lantern");
        assert!(offered(&hero, &story).is_empty(), "the lantern's cutscene");
        story.cutscene = None;
        walk(&mut story, &mut hero, 40);
        assert!(story.prompt.alpha < 0.1 && acts(&hero, &story).contains(&Act::Jump), "with one lantern there is nowhere to go");

        story.lanterns_lit[1] = true;
        walk(&mut story, &mut hero, 40);
        // Beside an already-lit lantern, A has no slip and X remains Jump; Y opens the map.
        assert!(story.prompt.alpha < 0.1);
        assert_eq!(acts(&hero, &story), [Act::LookCloser, Act::OpenMap, Act::Jump]);
        assert!(!story.handle_ui_input(1.0 / 60.0, interact, &mut hero, &mut |_| {}));
        let map = ActionInput { cycle_shape_pressed: true, ..Default::default() };
        assert!(story.handle_ui_input(1.0 / 60.0, map, &mut hero, &mut |_| {}));
        assert_eq!(acts(&hero, &story), [Act::Choose, Act::Travel, Act::Close]);
    }

    #[test]
    fn the_map_opens_anywhere_once_a_lantern_burns() {
        let (mut hero, mut story, _) = on_the_meadow();
        let map = ActionInput { cycle_shape_pressed: true, ..Default::default() };
        let press = |story: &mut Story, hero: &mut Hero, input| story.handle_ui_input(1.0 / 60.0, input, hero, &mut |_| {});
        assert!(!press(&mut story, &mut hero, map) && !story.fast_travel_open, "there is nowhere to go yet");
        assert!(!acts(&hero, &story).contains(&Act::OpenMap));

        let far = world_spec().sprites[4];
        hero.teleport_to_xyz(far.x, far.y_hint, far.z);
        story.lanterns_lit[0] = true;
        assert_eq!(acts(&hero, &story), [Act::LookCloser, Act::OpenMap, Act::Jump]);
        hero.paused = true;
        assert!(!press(&mut story, &mut hero, map) && !story.fast_travel_open, "not over the pause");
        hero.paused = false;
        assert!(press(&mut story, &mut hero, map) && story.fast_travel_open);
        assert_eq!(acts(&hero, &story), [Act::Travel, Act::Close], "with one lantern there is nothing to choose");
        assert!(press(&mut story, &mut hero, map) && !story.fast_travel_open, "the same button closes it");

        // Where Hero stands already he need not travel to.
        let hub = world_spec().lanterns[0];
        hero.teleport_to(hub.x + 0.9, hub.z + 0.9);
        story.near_lit_lantern = Some(0);
        assert!(press(&mut story, &mut hero, map));
        assert_eq!(acts(&hero, &story), [Act::Close]);
    }

    #[test]
    fn the_whole_pad_takes_one_cap_and_the_arrow_keys_take_four() {
        let (mut hero, mut story, _) = on_the_meadow();
        story.lanterns_lit = [true; crate::scene::LANTERN_COUNT];
        story.handle_ui_input(1.0 / 60.0, ActionInput { cycle_shape_pressed: true, ..Default::default() }, &mut hero, &mut |_| {});
        for (device, caps) in [(crate::input::Device::Handheld, 1), (crate::input::Device::Keyboard, 4)] {
            let mut controls = Controls::new();
            controls.pretend(device);
            let mut prompts = Prompts::default();
            prompts.follow(&hero, &story, &controls, 1.0 / 60.0);
            let choose = prompts.slots.iter().find(|s| s.prompt.act == Act::Choose).unwrap();
            assert_eq!(choose.faces.iter().flatten().count(), caps, "{device:?}");
        }
    }

    #[test]
    fn every_mechanism_has_its_own_slip_until_it_is_used() {
        let (mut hero, mut story, mut env) = on_the_meadow();
        for wanted in [Act::KickLog, Act::TipLever, Act::ClearTwigs, Act::LiftSluice] {
            let spot = story.usables().into_iter().find(|u| u.act == wanted).unwrap().pos;
            hero.teleport_to_xyz(spot[0] + 1.3, spot[1] - 1.3, spot[2] + 1.0);
            let before = story.usables().len();
            for _ in 0..30 {
                story.step(1.0 / 60.0, &mut hero, &mut env, false, None, &mut |_| {});
            }
            assert_eq!(story.prompt.act, wanted);
            assert!(acts(&hero, &story).contains(&Act::Jump), "Jump on X remains offered beside {wanted:?}");
            let jump = ActionInput { jump_pressed: true, ..Default::default() };
            assert!(!story.handle_ui_input(1.0 / 60.0, jump, &mut hero, &mut |_| {}), "X does not consume {wanted:?}");
            let press = ActionInput { interact_pressed: true, ..Default::default() };
            assert!(story.handle_ui_input(1.0 / 60.0, press, &mut hero, &mut |_| {}), "{wanted:?}");
            assert_eq!(story.usables().len(), before - 1, "{wanted:?} is used up");
        }
    }

    #[test]
    fn entries_come_and_go_without_a_jolt() {
        let (mut hero, story, _) = on_the_meadow();
        let mut controls = Controls::new();
        controls.pretend(crate::input::Device::Handheld);
        let mut prompts = Prompts::default();
        let order = |p: &Prompts| p.slots.iter().map(|s| s.prompt.act).collect::<Vec<_>>();
        for _ in 0..30 {
            prompts.follow(&hero, &story, &controls, 1.0 / 60.0);
        }
        assert_eq!(order(&prompts), [Act::LookCloser, Act::Jump]);
        hero.unlocked_forms = 3;
        prompts.follow(&hero, &story, &controls, 1.0 / 60.0);
        assert_eq!(order(&prompts), [Act::ChangeForm, Act::LookCloser, Act::Jump]);
        assert!(prompts.slots[0].shown < 0.2 && prompts.slots[2].shown == 1.0);
        hero.unlocked_forms = 1;
        for _ in 0..30 {
            prompts.follow(&hero, &story, &controls, 1.0 / 60.0);
        }
        assert_eq!(order(&prompts), [Act::LookCloser, Act::Jump]);
    }

    /// The sheet must hold paint for everything that can be asked of it: each key a player may map,
    /// each button of a controller and each pictogram.
    #[test]
    fn the_sheet_has_a_picture_for_every_key_button_and_act() {
        let image = unsafe { rl::LoadImage(c"assets/ui/hud_keys.png".as_ptr()) };
        assert_eq!((image.width, image.height), (1024, 864));
        let painted = |part: Rectangle| {
            let (x, y) = (part.x as i32, part.y as i32);
            assert!(x >= 0 && y >= 0 && x + part.width as i32 <= image.width && y + part.height as i32 <= image.height);
            (0..part.width as i32 * part.height as i32)
                .filter(|k| unsafe { rl::GetImageColor(image, x + k % part.width as i32, y + k / part.width as i32) }.a > 128)
                .count()
        };
        use gizlet_device_input::{is_reserved, KEYS, POSITIONS};
        for key in (0..KEYS.len()).filter(|&key| !is_reserved(key)) {
            let (paper, mark) = cap(Face::Key(key), false);
            assert!(painted(paper) > 2500 && painted(mark.unwrap()) > 6, "{}", KEYS[key]);
        }
        for at in (0..POSITIONS.len()).filter(|&at| at != gizlet_device_input::GUIDE) {
            for face in [Face::Handheld(at), Face::Place(at)] {
                for teal in [false, true] {
                    assert!(painted(cap(face, teal).0) > 1200, "{face:?}");
                }
            }
        }
        for act in 0..ACTS {
            for plain in [false, true] {
                let k = act + if plain { ACTS } else { 0 };
                let part = Rectangle { x: (k % 10 * 96) as f32, y: (480 + k / 10 * 96) as f32, width: 96.0, height: 96.0 };
                assert!(painted(part) > 900, "pictogram {act}");
            }
        }
        assert_eq!(pictogram(Act::Travel, true).x as usize, (2 * ACTS - 1) % 10 * 96, "one cell for each act");
        assert_eq!((HERO_MARK.x as usize, HERO_MARK.y as usize), (2 * ACTS % 10 * 96, 480 + 2 * ACTS / 10 * 96), "the next cell");
        assert!(painted(HERO_MARK) > 1800, "Hero's mark for the map");
        unsafe { rl::UnloadImage(image) };
    }
}
