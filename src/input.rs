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
    pub fuse_pressed: bool,
    pub mold_pressed: bool,
    pub cycle_shape_pressed: bool,
    pub prev_elem_pressed: bool,
    pub next_elem_pressed: bool,
    pub pause_pressed: bool,
    pub restart_pressed: bool,
}

pub struct Controls {
    input: device::Input,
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

    fn update(&mut self, frame: &Frame, dt: f32) {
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
            jump_pressed: self.pressed(Button::A),
            jump_held: self.down(Button::A),
            fuse_pressed: self.pressed(Button::B),
            mold_pressed: self.pressed(Button::X),
            cycle_shape_pressed: self.pressed(Button::Y),
            prev_elem_pressed: self.pressed(Button::L1) || self.pressed(Button::L2),
            next_elem_pressed: self.pressed(Button::R1) || self.pressed(Button::R2),
            pause_pressed: self.pressed(Button::Start),
            restart_pressed: self.pressed(Button::Select),
        }
    }
}
