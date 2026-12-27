//! Keyboard and controller input strictly through `gizlet-device-input`.

use gizlet_device_input::{self as device, Frame, InputConfig};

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

pub const BUTTONS: usize = device::BUTTONS;
const DIRS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];
const STEER: f32 = 0.55;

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

#[derive(Clone, Copy, Debug, Default)]
pub struct ActionInput {
    pub move_x: f32,
    pub move_y: f32,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub interact_pressed: bool,
    pub fuse_pressed: bool,
    pub mold_pressed: bool,
    pub cycle_shape_pressed: bool,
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
        self.update(&frame, dt);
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

    /// Shows the prompts of `device` in captured stills.
    pub fn pretend(&mut self, device: Device) {
        self.device = device;
    }

    fn update(&mut self, frame: &Frame, dt: f32) {
        if !cfg!(target_os = "emscripten") {
            let used = |m: &device::Mapped| m.buttons.contains(&true) || m.raw.iter().any(|s| s.0.hypot(s.1) > STEER);
            if used(&frame.keys) {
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
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    pub fn down(&self, b: Button) -> bool {
        self.cur[b as usize]
    }

    pub fn pressed(&self, b: Button) -> bool {
        (self.cur[b as usize] && !self.prev[b as usize]) || self.taps[b as usize]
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

    pub fn right_stick(&self) -> (f32, f32) {
        (
            self.right_stick.0.clamp(-1.0, 1.0),
            self.right_stick.1.clamp(-1.0, 1.0),
        )
    }

    pub fn sample_action(&self) -> ActionInput {
        ActionInput {
            move_x: self.move_x(),
            move_y: self.move_y(),
            jump_pressed: self.pressed(Button::X),
            jump_held: self.down(Button::X),
            interact_pressed: self.pressed(Button::A),
            fuse_pressed: self.pressed(Button::B),
            mold_pressed: self.pressed(Button::L1),
            cycle_shape_pressed: self.pressed(Button::Y),
            prev_elem_pressed: self.pressed(Button::L2),
            next_elem_pressed: self.pressed(Button::R2),
            sprint_held: self.down(Button::R1),
            sprint_pressed: self.pressed(Button::R1),
            pause_pressed: self.pressed(Button::Start),
            restart_pressed: self.pressed(Button::Select),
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
        assert_eq!(c.face(Button::A), key("Space"));

        let pressed = frame(&c, None, Some(at("east")));
        c.update(&pressed, 1.0 / 60.0);
        assert!(c.pressed(Button::A));
        let shown = if cfg!(feature = "gizlet-os") { Face::Handheld(at("east")) } else { Face::Place(at("east")) };
        assert_eq!(c.face(Button::A), Some(shown));

        // Nothing touched: it stays.
        let idle = frame(&c, None, None);
        c.update(&idle, 1.0 / 60.0);
        assert_eq!(c.face(Button::A), Some(shown));

        let typed = frame(&c, Some("KeyW"), None);
        c.update(&typed, 1.0 / 60.0);
        assert_eq!((c.face(Button::A), c.face(Button::L1)), (key("Space"), key("KeyQ")));
    }

    #[test]
    fn prompts_show_what_the_player_mapped() {
        let mut swapped = InputConfig::default();
        swapped.swap_ab(true);
        let mut c = controls(swapped);
        c.pretend(Device::Handheld);
        assert_eq!(c.face(Button::A), Some(Face::Handheld(device::position_index("south").unwrap())));

        let own = InputConfig::parse(r#"{"version": 1, "keyboard": {"a": ["KeyZ"], "x": []}}"#).unwrap();
        let mut c = controls(own);
        c.pretend(Device::Keyboard);
        assert_eq!(c.face(Button::A), Some(Face::Key(device::key_index("KeyZ").unwrap())));
        assert_eq!(c.face(Button::X), None, "a button without a key has nothing to show");
    }

    #[test]
    fn jump_interact_and_camera_use_distinct_buttons() {
        let mut c = controls(InputConfig::default());
        let at = |name: &str| device::position_index(name).unwrap();

        let press_x = frame(&c, None, Some(at("north")));
        c.update(&press_x, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.jump_pressed && act.jump_held && !act.interact_pressed && !act.mold_pressed);

        let press_a = frame(&c, None, Some(at("east")));
        c.update(&press_a, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.interact_pressed && !act.jump_pressed && !act.jump_held && !act.mold_pressed);

        let press_l1 = frame(&c, None, Some(at("left_shoulder")));
        c.update(&press_l1, 1.0 / 60.0);
        let act = c.sample_action();
        assert!(act.mold_pressed && !act.jump_pressed && !act.interact_pressed);
    }
}
