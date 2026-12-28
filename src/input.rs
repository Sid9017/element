//! Keyboard and controller input through `gizlet-device-input`, with dedicated native desktop
//! keyboard bindings (`Space` jump, `F` interact, `Q/E` form cycle, double-tap direction sprint,
//! `M` map, `Esc`/`P` pause menu) and handheld/controller bindings (`B` jump, tap `A` interact,
//! hold `A` sprint, `L1/R1` form cycle, `Y` map, `Start` pause menu).

use gizlet_device_input::{self as device, Frame, InputConfig};
#[cfg(not(any(target_os = "emscripten", feature = "gizlet-os")))]
use raylib_sys as rl;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
    L3,
    R3,
}

/// Logical key slots displayed in HUD prompts (`prompts.rs`), resolved per active device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKey {
    Jump,
    Interact,
    Map,
    ChangeForm,
    Confirm,
    Close,
    #[allow(dead_code)]
    Pause,
    Pad,
}

pub const BUTTONS: usize = device::BUTTONS;
const DIRS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];
const STEER: f32 = 0.55;
/// Maximum interval (seconds) between two presses of the same direction key to trigger desktop sprint.
const DOUBLE_TAP_WINDOW: f32 = 0.28;
/// Hold duration (seconds) on handheld `A` before transitioning from single-tap interact into sprint.
const HANDHELD_A_SPRINT_HOLD: f32 = 0.14;

fn repeat(held: f32, down: bool, dt: f32) -> (f32, bool) {
    const FIRST: f32 = 0.34;
    const EVERY: f32 = 0.12;
    if !down {
        return (0.0, false);
    }
    let now = held + dt;
    let fires = held >= FIRST && ((held - FIRST) / EVERY).floor() != ((now - FIRST) / EVERY).floor();
    (now, fires)
}

/// Extra physical keys polled directly on native desktop (macOS/Windows) for PC ergonomics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DesktopKeys {
    pub f: bool,
    pub m: bool,
    pub space: bool,
    pub enter: bool,
    pub esc: bool,
    pub backspace: bool,
}

impl DesktopKeys {
    fn any(self) -> bool {
        self.f || self.m || self.space || self.enter || self.esc || self.backspace
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ActionInput {
    pub move_x: f32,
    pub move_y: f32,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub interact_pressed: bool,
    pub confirm_pressed: bool,
    pub cancel_pressed: bool,
    pub map_pressed: bool,
    pub prev_elem_pressed: bool,
    pub next_elem_pressed: bool,
    pub sprint_held: bool,
    pub sprint_pressed: bool,
    pub pause_pressed: bool,
    pub restart_pressed: bool,
}

/// What the player sees on the key or button behind a [`Button`], on the device used last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// A keyboard key: its index in `gizlet_device_input::KEYS`
    Key(usize),
    /// A button of the handheld, whose letters are known: its index in `gizlet_device_input::POSITIONS`
    Handheld(usize),
    /// The same on any other controller. Makers print different letters, only the place is sure.
    Place(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Handheld,
    Controller,
}

impl Device {
    const PAD: Device = if cfg!(feature = "gizlet-os") { Device::Handheld } else { Device::Controller };

    /// Before anything has been pressed. A browser never tells which device it was, so this stays.
    fn first() -> Device {
        #[cfg(target_os = "emscripten")]
        {
            unsafe extern "C" {
                fn emscripten_run_script_int(script: *const std::ffi::c_char) -> i32;
            }
            // On a touch screen the player page draws the handheld's buttons.
            let touch = unsafe { emscripten_run_script_int(c"matchMedia('(pointer: coarse)').matches ? 1 : 0".as_ptr()) };
            return if touch == 1 { Device::Handheld } else { Device::Keyboard };
        }
        #[cfg(not(target_os = "emscripten"))]
        if cfg!(feature = "gizlet-os") { Device::Handheld } else { Device::Keyboard }
    }
}

pub struct Controls {
    input: device::Input,
    device: Device,
    cur: [bool; BUTTONS],
    prev: [bool; BUTTONS],
    taps: [bool; BUTTONS],
    held: [f32; 4],
    repeat: [bool; 4],
    stick: (f32, f32),
    right_stick: (f32, f32),
    cur_desktop: DesktopKeys,
    prev_desktop: DesktopKeys,
    taps_desktop: DesktopKeys,
    /// Per-direction double-tap window timers for desktop keyboard sprint (`Up/Down/Left/Right`).
    dir_tap_timer: [f32; 4],
    kb_sprint_active: bool,
    kb_sprint_started: bool,
    /// Continuous hold duration of `Button::A` for handheld/controller hold-A sprint.
    a_hold_secs: f32,
    a_sprint_started: bool,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_mtime: Option<std::time::SystemTime>,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_checked: f64,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_scan_time: f64,
}

impl Controls {
    pub fn new() -> Self {
        let swap = std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1");
        let mut config = InputConfig::load_mapping();
        config.swap_ab(swap);
        Self {
            input: device::Input::new(config),
            device: Device::first(),
            cur: [false; BUTTONS],
            prev: [false; BUTTONS],
            taps: [false; BUTTONS],
            held: [0.0; 4],
            repeat: [false; 4],
            stick: (0.0, 0.0),
            right_stick: (0.0, 0.0),
            cur_desktop: DesktopKeys::default(),
            prev_desktop: DesktopKeys::default(),
            taps_desktop: DesktopKeys::default(),
            dir_tap_timer: [0.0; 4],
            kb_sprint_active: false,
            kb_sprint_started: false,
            a_hold_secs: 0.0,
            a_sprint_started: false,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_mtime: None,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_checked: -10.0,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_scan_time: 0.0,
        }
    }

    pub fn poll(&mut self, dt: f32, time: f64) {
        #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
        let read_time = {
            if time - self.evdev_checked >= 2.0 {
                self.evdev_checked = time;
                let mtime = std::fs::metadata("/dev/input").and_then(|m| m.modified()).ok();
                if self.evdev_mtime.is_none() {
                    self.evdev_mtime = mtime;
                } else if mtime != self.evdev_mtime {
                    self.evdev_mtime = mtime;
                    self.evdev_scan_time += 3.0;
                }
            }
            self.evdev_scan_time
        };
        #[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
        let read_time = time;
        let frame = self.input.read(read_time, false);
        #[cfg(not(any(target_os = "emscripten", feature = "gizlet-os")))]
        let (desktop_down, desktop_taps) = unsafe {
            use rl::KeyboardKey as K;
            (
                DesktopKeys {
                    f: rl::IsKeyDown(K::KEY_F as i32),
                    m: rl::IsKeyDown(K::KEY_M as i32),
                    space: rl::IsKeyDown(K::KEY_SPACE as i32),
                    enter: rl::IsKeyDown(K::KEY_ENTER as i32) || rl::IsKeyDown(K::KEY_KP_ENTER as i32),
                    esc: rl::IsKeyDown(K::KEY_ESCAPE as i32),
                    backspace: rl::IsKeyDown(K::KEY_BACKSPACE as i32),
                },
                DesktopKeys {
                    f: rl::IsKeyPressed(K::KEY_F as i32),
                    m: rl::IsKeyPressed(K::KEY_M as i32),
                    space: rl::IsKeyPressed(K::KEY_SPACE as i32),
                    enter: rl::IsKeyPressed(K::KEY_ENTER as i32) || rl::IsKeyPressed(K::KEY_KP_ENTER as i32),
                    esc: rl::IsKeyPressed(K::KEY_ESCAPE as i32),
                    backspace: rl::IsKeyPressed(K::KEY_BACKSPACE as i32),
                },
            )
        };
        #[cfg(any(target_os = "emscripten", feature = "gizlet-os"))]
        let (desktop_down, desktop_taps) = (DesktopKeys::default(), DesktopKeys::default());
        self.update_with_desktop(&frame, desktop_down, desktop_taps, dt);
    }

    /// True when running native desktop builds (macOS/Windows) and the last input came from keyboard.
    pub fn is_desktop_keyboard(&self) -> bool {
        !cfg!(target_os = "emscripten") && !cfg!(feature = "gizlet-os") && self.device == Device::Keyboard
    }

    /// The key or button to press for `b`; none when the player's mapping leaves it out.
    pub fn face(&self, b: Button) -> Option<Face> {
        let config = &self.input.config;
        match self.device {
            Device::Keyboard => config.keyboard[b as usize].first().map(|&key| Face::Key(key)),
            Device::Handheld => config.gamepad[b as usize].first().map(|&at| Face::Handheld(at)),
            Device::Controller => config.gamepad[b as usize].first().map(|&at| Face::Place(at)),
        }
    }

    /// The key or button cap(s) to display for a logical prompt slot on the active device.
    pub fn prompt_faces(&self, slot: PromptKey) -> [Option<Face>; 4] {
        let one = |f: Option<Face>| [f, None, None, None];
        let key = |name: &str| device::key_index(name).map(Face::Key);
        if self.is_desktop_keyboard() {
            match slot {
                PromptKey::Jump => one(key("Space")),
                PromptKey::Interact => one(key("KeyF")),
                PromptKey::Map => one(key("KeyM")),
                PromptKey::ChangeForm => [self.face(Button::L1), self.face(Button::R1), None, None],
                PromptKey::Confirm => one(key("Enter")),
                PromptKey::Close => one(key("Backspace")),
                PromptKey::Pause => one(self.face(Button::Start)),
                PromptKey::Pad => [
                    self.face(Button::Up),
                    self.face(Button::Left),
                    self.face(Button::Down),
                    self.face(Button::Right),
                ],
            }
        } else {
            match slot {
                PromptKey::Jump => one(self.face(Button::B)),
                PromptKey::Interact => one(self.face(Button::A)),
                PromptKey::Map => one(self.face(Button::Y)),
                PromptKey::ChangeForm => [self.face(Button::L1), self.face(Button::R1), None, None],
                PromptKey::Confirm => one(self.face(Button::A)),
                PromptKey::Close => one(self.face(Button::B)),
                PromptKey::Pause => one(self.face(Button::Start)),
                PromptKey::Pad => [
                    self.face(Button::Up),
                    self.face(Button::Left),
                    self.face(Button::Down),
                    self.face(Button::Right),
                ],
            }
        }
    }

    /// Shows the prompts of `device` in captured stills.
    pub fn pretend(&mut self, device: Device) {
        self.device = device;
    }

    fn update_with_desktop(&mut self, frame: &Frame, desktop_down: DesktopKeys, desktop_taps: DesktopKeys, dt: f32) {
        if !cfg!(target_os = "emscripten") {
            let used = |m: &device::Mapped| m.buttons.contains(&true) || m.raw.iter().any(|s| s.0.hypot(s.1) > STEER);
            if used(&frame.keys) || desktop_down.any() || desktop_taps.any() {
                self.device = Device::Keyboard;
            } else if used(&frame.pads) || frame.presses.contains(&true) {
                self.device = Device::PAD;
            }
        }
        let mut buttons = frame.mapped.buttons;
        self.stick = frame.mapped.sticks[0];
        self.right_stick = frame.mapped.sticks[1];
        let steer = STEER.max(self.input.config.deadzone[0]);
        let raw = frame.mapped.raw[0];
        for (b, on) in [
            (Button::Up, raw.1 < -steer),
            (Button::Down, raw.1 > steer),
            (Button::Left, raw.0 < -steer),
            (Button::Right, raw.0 > steer),
        ] {
            buttons[b as usize] |= on;
        }
        self.prev = self.cur;
        self.cur = buttons;
        self.taps = frame.presses;
        self.prev_desktop = self.cur_desktop;
        self.cur_desktop = desktop_down;
        self.taps_desktop = desktop_taps;
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }

        // Desktop/Keyboard double-tap direction sprint: tap any direction twice within DOUBLE_TAP_WINDOW and hold.
        self.kb_sprint_started = false;
        let moving = self.move_x().hypot(self.move_y()) > 0.14;
        for (i, d) in DIRS.iter().enumerate() {
            self.dir_tap_timer[i] = (self.dir_tap_timer[i] - dt).max(0.0);
            let fresh = (self.cur[*d as usize] && !self.prev[*d as usize]) || self.taps[*d as usize];
            if fresh && self.device == Device::Keyboard {
                if self.dir_tap_timer[i] > 0.0 {
                    if !self.kb_sprint_active {
                        self.kb_sprint_started = true;
                    }
                    self.kb_sprint_active = true;
                    self.dir_tap_timer[i] = 0.0;
                } else {
                    self.dir_tap_timer[i] = DOUBLE_TAP_WINDOW;
                }
            }
        }
        if !moving || self.device != Device::Keyboard {
            self.kb_sprint_active = false;
        }

        // Handheld / Controller hold-A sprint (quick tap < HANDHELD_A_SPRINT_HOLD stays pure interact).
        self.a_sprint_started = false;
        if !self.is_desktop_keyboard() && self.down(Button::A) {
            let was_sprinting = self.a_hold_secs >= HANDHELD_A_SPRINT_HOLD;
            self.a_hold_secs += dt;
            if !was_sprinting && self.a_hold_secs >= HANDHELD_A_SPRINT_HOLD {
                self.a_sprint_started = true;
            }
        } else {
            self.a_hold_secs = 0.0;
        }
    }

    pub fn down(&self, b: Button) -> bool {
        self.cur[b as usize]
    }

    pub fn pressed(&self, b: Button) -> bool {
        (self.cur[b as usize] && !self.prev[b as usize]) || self.taps[b as usize]
    }

    fn desktop_pressed(&self, f: impl Fn(DesktopKeys) -> bool) -> bool {
        (f(self.cur_desktop) && !f(self.prev_desktop)) || f(self.taps_desktop)
    }

    pub fn confirm_pressed(&self) -> bool {
        if self.is_desktop_keyboard() {
            self.desktop_pressed(|k| k.enter)
                || self.desktop_pressed(|k| k.space)
                || self.desktop_pressed(|k| k.f)
        } else {
            self.pressed(Button::A)
        }
    }

    pub fn cancel_pressed(&self) -> bool {
        if self.is_desktop_keyboard() {
            self.desktop_pressed(|k| k.esc) || self.desktop_pressed(|k| k.backspace)
        } else {
            self.pressed(Button::B)
        }
    }

    pub fn pause_pressed(&self) -> bool {
        if self.is_desktop_keyboard() {
            self.desktop_pressed(|k| k.esc) || self.pressed(Button::Start)
        } else {
            self.pressed(Button::Start)
        }
    }

    pub fn nav(&self, b: Button) -> bool {
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    pub fn move_x(&self) -> f32 {
        if self.stick.0.abs() > 0.1 {
            return self.stick.0.clamp(-1.0, 1.0);
        }
        let mut x = 0.0;
        if self.down(Button::Left) {
            x -= 1.0;
        }
        if self.down(Button::Right) {
            x += 1.0;
        }
        x
    }

    pub fn move_y(&self) -> f32 {
        if self.stick.1.abs() > 0.1 {
            return self.stick.1.clamp(-1.0, 1.0);
        }
        let mut y = 0.0;
        if self.down(Button::Up) {
            y -= 1.0;
        }
        if self.down(Button::Down) {
            y += 1.0;
        }
        y
    }

    #[allow(dead_code)]
    pub fn right_stick(&self) -> (f32, f32) {
        (
            self.right_stick.0.clamp(-1.0, 1.0),
            self.right_stick.1.clamp(-1.0, 1.0),
        )
    }

    pub fn sample_action(&self) -> ActionInput {
        if self.is_desktop_keyboard() {
            ActionInput {
                move_x: self.move_x(),
                move_y: self.move_y(),
                jump_pressed: self.desktop_pressed(|k| k.space),
                jump_held: self.cur_desktop.space,
                interact_pressed: self.desktop_pressed(|k| k.f),
                confirm_pressed: self.confirm_pressed(),
                cancel_pressed: self.cancel_pressed(),
                map_pressed: self.desktop_pressed(|k| k.m),
                prev_elem_pressed: self.pressed(Button::L1),
                next_elem_pressed: self.pressed(Button::R1),
                sprint_held: self.kb_sprint_active,
                sprint_pressed: self.kb_sprint_started,
                pause_pressed: self.pause_pressed(),
                restart_pressed: self.pressed(Button::Select),
            }
        } else {
            let hold_a_sprint = self.a_hold_secs >= HANDHELD_A_SPRINT_HOLD;
            ActionInput {
                move_x: self.move_x(),
                move_y: self.move_y(),
                jump_pressed: self.pressed(Button::B),
                jump_held: self.down(Button::B),
                interact_pressed: self.pressed(Button::A),
                confirm_pressed: self.confirm_pressed(),
                cancel_pressed: self.cancel_pressed(),
                map_pressed: self.pressed(Button::Y),
                prev_elem_pressed: self.pressed(Button::L1),
                next_elem_pressed: self.pressed(Button::R1),
                sprint_held: hold_a_sprint || self.kb_sprint_active,
                sprint_pressed: self.a_sprint_started || self.kb_sprint_started,
                pause_pressed: self.pause_pressed(),
                restart_pressed: self.pressed(Button::Select),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use device::{Pad, Raw};

    fn controls(config: InputConfig) -> Controls {
        let mut controls = Controls::new();
        controls.input = device::Input::new(config);
        controls
    }

    fn frame(controls: &Controls, key: Option<&str>, pad: Option<usize>) -> Frame {
        let config = &controls.input.config;
        let (mut keys, mut pads) = (Raw::default(), Raw::default());
        if let Some(key) = key {
            keys.set_key(key);
        }
        if let Some(at) = pad {
            let mut held = Pad::default();
            held.buttons[at] = true;
            pads.pads.push(held);
        }
        let both = Raw { keys: keys.keys, pads: pads.pads.clone() };
        Frame { mapped: config.resolve(&both), keys: config.resolve(&keys), pads: config.resolve(&pads), ..Frame::default() }
    }

    #[test]
    fn prompts_follow_the_device_used_last() {
        let mut c = controls(InputConfig::default());
        let key = |name: &str| Some(Face::Key(device::key_index(name).unwrap()));
        let at = |name: &str| device::position_index(name).unwrap();
        c.pretend(Device::Keyboard);
        assert_eq!(c.prompt_faces(PromptKey::Jump)[0], key("Space"));
        assert_eq!(c.prompt_faces(PromptKey::Interact)[0], key("KeyF"));
        assert_eq!(c.prompt_faces(PromptKey::Map)[0], key("KeyM"));
        assert_eq!(c.prompt_faces(PromptKey::ChangeForm)[0..2], [key("KeyQ"), key("KeyE")]);

        let pressed = frame(&c, None, Some(at("east")));
        c.update_with_desktop(&pressed, DesktopKeys::default(), DesktopKeys::default(), 1.0 / 60.0);
        assert!(c.pressed(Button::A));
        let expected_a = if cfg!(feature = "gizlet-os") { Face::Handheld(at("east")) } else { Face::Place(at("east")) };
        let expected_b = if cfg!(feature = "gizlet-os") { Face::Handheld(at("south")) } else { Face::Place(at("south")) };
        assert_eq!(c.prompt_faces(PromptKey::Interact)[0], Some(expected_a));
        assert_eq!(c.prompt_faces(PromptKey::Jump)[0], Some(expected_b));

        // Nothing touched: device stays.
        let idle = frame(&c, None, None);
        c.update_with_desktop(&idle, DesktopKeys::default(), DesktopKeys::default(), 1.0 / 60.0);
        assert_eq!(c.prompt_faces(PromptKey::Interact)[0], Some(expected_a));

        let typed = frame(&c, Some("KeyW"), None);
        c.update_with_desktop(&typed, DesktopKeys::default(), DesktopKeys::default(), 1.0 / 60.0);
        assert_eq!(
            (c.prompt_faces(PromptKey::Interact)[0], c.prompt_faces(PromptKey::Jump)[0]),
            (key("KeyF"), key("Space"))
        );
    }

    #[test]
    fn prompts_show_what_the_player_mapped_on_handheld() {
        let mut swapped = InputConfig::default();
        swapped.swap_ab(true);
        let mut c = controls(swapped);
        c.pretend(Device::Handheld);
        assert_eq!(c.face(Button::A), Some(Face::Handheld(device::position_index("south").unwrap())));
        assert_eq!(c.face(Button::B), Some(Face::Handheld(device::position_index("east").unwrap())));
    }

    #[test]
    fn handheld_uses_b_jump_tap_a_interact_hold_a_sprint_l1_r1_forms_y_map() {
        let mut c = controls(InputConfig::default());
        let at = |name: &str| device::position_index(name).unwrap();
        let empty = DesktopKeys::default();

        // B jumps
        let press_b = frame(&c, None, Some(at("south")));
        c.update_with_desktop(&press_b, empty, empty, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.jump_pressed && act.jump_held && !act.interact_pressed && !act.sprint_held);

        // Single tap A triggers interact without immediate sprint
        let press_a = frame(&c, None, Some(at("east")));
        c.update_with_desktop(&press_a, empty, empty, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.interact_pressed && !act.jump_pressed && !act.sprint_held);

        // Holding A past threshold activates sprint
        let mut sprinted = false;
        for _ in 0..12 {
            c.update_with_desktop(&press_a, empty, empty, 1.0 / 60.0);
            if c.sample_action().sprint_held {
                sprinted = true;
            }
        }
        assert!(sprinted, "holding A on handheld must enter sprint");

        // L1 / R1 cycle forms, Y opens map, Start toggles pause
        let press_l1 = frame(&c, None, Some(at("left_shoulder")));
        c.update_with_desktop(&press_l1, empty, empty, 1.0 / 60.0);
        assert!(c.sample_action().prev_elem_pressed);

        let press_r1 = frame(&c, None, Some(at("right_shoulder")));
        c.update_with_desktop(&press_r1, empty, empty, 1.0 / 60.0);
        assert!(c.sample_action().next_elem_pressed);

        let press_y = frame(&c, None, Some(at("west")));
        c.update_with_desktop(&press_y, empty, empty, 1.0 / 60.0);
        assert!(c.sample_action().map_pressed);

        let press_start = frame(&c, None, Some(at("start")));
        c.update_with_desktop(&press_start, empty, empty, 1.0 / 60.0);
        assert!(c.sample_action().pause_pressed);
    }

    #[test]
    fn desktop_uses_space_jump_f_interact_m_map_esc_pause_and_double_tap_sprint() {
        let mut c = controls(InputConfig::default());
        c.pretend(Device::Keyboard);
        let idle = frame(&c, None, None);
        let empty = DesktopKeys::default();

        // Space jumps, never interacts
        let space_down = DesktopKeys { space: true, ..empty };
        c.update_with_desktop(&idle, space_down, empty, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.jump_pressed && act.jump_held && !act.interact_pressed);

        // F interacts, never jumps
        let f_down = DesktopKeys { f: true, ..empty };
        c.update_with_desktop(&idle, f_down, empty, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.interact_pressed && !act.jump_pressed);

        // M opens map
        let m_down = DesktopKeys { m: true, ..empty };
        c.update_with_desktop(&idle, m_down, empty, 1.0 / 60.0);
        assert!(c.sample_action().map_pressed);

        // Esc toggles pause & cancel
        let esc_down = DesktopKeys { esc: true, ..empty };
        c.update_with_desktop(&idle, esc_down, empty, 1.0 / 60.0);
        assert!(c.sample_action().pause_pressed && c.sample_action().cancel_pressed);

        // Q / E cycle forms
        let q = frame(&c, Some("KeyQ"), None);
        c.update_with_desktop(&q, empty, empty, 1.0 / 60.0);
        assert!(c.sample_action().prev_elem_pressed);
        let e = frame(&c, Some("KeyE"), None);
        c.update_with_desktop(&e, empty, empty, 1.0 / 60.0);
        assert!(c.sample_action().next_elem_pressed);

        // Double-tap W activates sprint until released
        let w = frame(&c, Some("KeyW"), None);
        c.update_with_desktop(&w, empty, empty, 1.0 / 60.0);
        assert!(!c.sample_action().sprint_held, "first tap must not sprint");
        c.update_with_desktop(&idle, empty, empty, 0.05);
        c.update_with_desktop(&w, empty, empty, 0.05);
        assert!(c.sample_action().sprint_held && c.sample_action().sprint_pressed, "second tap triggers sprint");
        c.update_with_desktop(&w, empty, empty, 0.10);
        assert!(c.sample_action().sprint_held, "holding keeps sprinting");
        c.update_with_desktop(&idle, empty, empty, 1.0 / 60.0);
        assert!(!c.sample_action().sprint_held, "releasing stops sprint");
    }
}
