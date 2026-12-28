//! Perspective cutscenes rendered by the same Rust/raylib code as the field.
//! --film runs the cut, --film --frames START COUNT streams RGBA at 24 Hz.
mod cast;
mod guardian;
mod hills;
mod model;
mod props;
mod score;
mod shots;
mod valley;
mod village;

use super::{
    actor::Actor,
    garden::rgb,
    gpu::{Material, Mesh, Triangles},
    scene::Rng,
};
use model::*;
use raylib_sys::{self as rl, Camera3D, CameraProjection as Projection, Color, Vector3 as V};
use std::{
    f32::consts::{PI, TAU},
    io::Write,
};

const FPS: u32 = 24;
const LENGTH: u32 = 100;
const X: V = V { x: 1., y: 0., z: 0. };
const Y: V = V { x: 0., y: 1., z: 0. };
const Z: V = V { x: 0., y: 0., z: 1. };
fn vec(x: f32, y: f32, z: f32) -> V {
    V::new(x, y, z)
}
fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}
fn ease(a: f32, b: f32, t: f32) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn arc(a: f32, b: f32, t: f32) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0., 1.);
    4. * u * (1. - u)
}
fn blink(t: f32) -> f32 {
    1. - ease(0.016, 0.1, ((t + 0.34).rem_euclid(3.29) - 2.74).abs())
}
fn four(v: V, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

pub struct Ink {
    pub base: V,
    pub size: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub lift: f32,
    pub blink: f32,
    pub altitude: f32,
    pub vel: f32,
}
pub struct Camera {
    pub position: V,
    pub target: V,
    pub focus: f32,
    fov: f32,
    aperture: f32,
    night: f32,
    exposure: f32,
    light: V,
    width: f32,
    glow: [f32; 4],
    ripple: [f32; 4],
    dapple: f32,
    water: Option<f32>,
}
impl Camera {
    fn new(position: V, target: V, fov: f32) -> Self {
        let focus = position.distance(target);
        Self {
            position,
            target,
            fov,
            focus,
            aperture: 14.,
            night: 0.,
            exposure: 1.06,
            light: vec(-0.65, 0.85, -0.54).normalize(),
            width: (focus * 2.15).clamp(5., 31.),
            glow: [0.; 4],
            ripple: [0.; 4],
            water: None,
            dapple: 0.78,
        }
    }
    fn camera(&self, shadow: bool) -> Camera3D {
        Camera3D {
            position: if shadow {
                self.target + self.light * 36.
            } else {
                self.position
            },
            target: self.target,
            up: Y,
            fovy: if shadow { self.width } else { self.fov },
            projection: if shadow {
                Projection::CAMERA_ORTHOGRAPHIC
            } else {
                Projection::CAMERA_PERSPECTIVE
            } as i32,
        }
    }
}

struct Target(rl::RenderTexture);
impl Target {
    fn new(w: i32, h: i32) -> Self {
        let r = unsafe { rl::LoadRenderTexture(w, h) };
        assert!(r.id > 0 && r.texture.id > 0, "could not allocate film buffer");
        unsafe {
            rl::SetTextureWrap(r.texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            rl::SetTextureFilter(r.texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        }
        Self(r)
    }
}
impl Drop for Target {
    fn drop(&mut self) {
        unsafe { rl::UnloadRenderTexture(self.0) }
    }
}
enum Pass {
    Shadow,
    Reflection,
    Scene,
}

struct Renderer {
    hero: Actor,
    sun: Material,
    light: Material,
    post: Material,
    frame: Mesh,
    shadow: Target,
    mirror: Target,
    color: Target,
    graded: Target,
    background: Option<(usize, Mesh)>,
}
impl Renderer {
    fn new(w: i32, h: i32) -> Self {
        let mut geo = Triangles::default();
        let (a, b, c, d) = (-X - Y, X - Y, X + Y, -X + Y);
        geo.flat(&[a, b, c, a, c, d], Color::WHITE);
        Self {
            hero: Actor::for_film(),
            sun: Material::new(include_str!("film.vert"), include_str!("sun.frag")),
            light: Material::new(
                include_str!("film.vert"),
                concat!(include_str!("faces.glsl"), include_str!("film.frag")),
            )
            .with_horizon(include_bytes!("horizon.png")),
            post: Material::new(include_str!("grade.vert"), include_str!("grade.frag")),
            frame: geo.upload(),
            shadow: Target::new(2048, 2048),
            mirror: Target::new((w / 2).max(1), (h / 2).max(1)),
            color: Target::new(w, h),
            graded: Target::new(w, h),
            background: None,
        }
    }
    fn render(&mut self, t: f32) {
        let (i, local) = shots::shot_at(t);
        if self.background.as_ref().is_none_or(|(index, _)| *index != i) {
            let mut bg = Set::new();
            valley::build(&mut bg, i);
            self.background = Some((i, bg.geo.upload()));
        }
        let mut action = Set::new();
        let cam = shots::stage(&mut action, i, local, t);
        let mesh = (!action.geo.is_empty()).then(|| action.geo.upload());
        let bg = &self.background.as_ref().unwrap().1;
        unsafe {
            rl::rlDisableColorBlend();
            rl::rlDisableBackfaceCulling();
            for pass in [Pass::Shadow, Pass::Reflection, Pass::Scene] {
                let shadow = matches!(pass, Pass::Shadow);
                let mirror = matches!(pass, Pass::Reflection);
                let mut view = cam.camera(shadow);
                let buffer = match pass {
                    Pass::Shadow => self.shadow.0,
                    Pass::Reflection => {
                        let Some(y) = cam.water else { continue };
                        view.position.y = 2. * y - view.position.y;
                        view.target.y = 2. * y - view.target.y;
                        self.mirror.0
                    }
                    Pass::Scene => self.color.0,
                };
                rl::BeginTextureMode(buffer);
                rl::ClearBackground(Color::WHITE);
                rl::BeginMode3D(view);
                let lamp = if shadow { &mut self.sun } else { &mut self.light };
                lamp.set(
                    c"clockPass",
                    [t, shadow as u8 as f32, cam.dapple, if mirror { -1. } else { 1. }],
                );
                lamp.set(c"ripple", cam.ripple);
                if !shadow {
                    lamp.set(c"eyeFocus", four(view.position, cam.focus));
                    lamp.set(c"sunSize", four(cam.light, cam.width));
                    lamp.set(c"centerDusk", four(cam.target, cam.night));
                    lamp.set(c"lantern", cam.glow);
                    lamp.set(c"expression", action.expression);
                    let season = match i {
                        0..=3 | 10 | 11 => 0.,
                        6 => 2.,
                        7..=9 => 3.,
                        12..=15 => 4.,
                        _ => 1.,
                    };
                    lamp.set(
                        c"surface",
                        [
                            cam.water.unwrap_or(-100.),
                            self.color.0.texture.width as f32,
                            self.color.0.texture.height as f32,
                            season,
                        ],
                    );
                }
                for m in std::iter::once(bg).chain(mesh.as_ref()) {
                    match pass {
                        Pass::Shadow => lamp.draw(m),
                        Pass::Reflection => lamp.with_reflections(m, self.shadow.0.texture, self.shadow.0.texture),
                        Pass::Scene => lamp.with_reflections(m, self.shadow.0.texture, self.mirror.0.texture),
                    }
                }
                if let Some(a) = &action.actor {
                    self.hero.film(a, &cam, shadow, t)
                }
                rl::EndMode3D();
                rl::EndTextureMode();
            }
            rl::BeginTextureMode(self.graded.0);
            let fade = ease(0., 0.54, t) * ease(100., 99.32, t);
            self.post.set(
                c"lens",
                [
                    cam.aperture * self.color.0.texture.height as f32 / 816.,
                    cam.exposure,
                    fade,
                    t,
                ],
            );
            self.post.sample(&self.frame, self.color.0.texture);
            rl::EndTextureMode();
            rl::rlEnableColorBlend();
            rl::rlEnableBackfaceCulling();
        }
    }
    fn read_frame(&self, file: Option<&str>, mut use_pixels: impl FnMut(&[u8])) {
        unsafe {
            let mut image = rl::LoadImageFromTexture(self.graded.0.texture);
            assert!(!image.data.is_null());
            rl::ImageFlipVertical(&mut image);
            if let Some(f) = file {
                let name = std::ffi::CString::new(f).unwrap();
                assert!(rl::ExportImage(image, name.as_ptr()));
            } else {
                assert_eq!(image.format, rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32);
                let data = std::slice::from_raw_parts(
                    image.data.cast::<u8>(),
                    image.width as usize * image.height as usize * 4,
                );
                use_pixels(data);
            }
            rl::UnloadImage(image);
        }
    }
    fn display(&self) {
        unsafe {
            rl::BeginDrawing();
            rl::ClearBackground(Color::BLACK);
            let (w, h) = (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32);
            let image = self.graded.0.texture;
            let (x, y) = (image.width as f32, image.height as f32);
            let k = (w / x).min(h / y);
            rl::DrawTexturePro(
                image,
                rl::Rectangle {
                    x: 0.,
                    y: 0.,
                    width: x,
                    height: -y,
                },
                rl::Rectangle {
                    x: (w - k * x) * 0.5,
                    y: (h - k * y) * 0.5,
                    width: k * x,
                    height: k * y,
                },
                rl::Vector2::ZERO,
                0.,
                Color::WHITE,
            );
            rl::EndDrawing();
        }
    }
}

pub fn run() {
    use rl::ConfigFlags as F;
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--score") {
        score::export();
        return;
    }
    let stream = args.iter().position(|a| a == "--frames");
    let stills = args.iter().position(|a| a == "--stills");
    let hidden = stream.is_some() || stills.is_some();
    let (w, h) = super::size().unwrap_or(if hidden { (1920, 816) } else { (1440, 612) });
    assert!(w > 0 && h > 0);
    unsafe {
        rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_NONE as i32);
        let mut flags = F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
        if hidden {
            flags |= F::FLAG_WINDOW_HIDDEN as u32;
        }
        rl::SetConfigFlags(flags);
        let (x, y) = if cfg!(feature = "gizlet-os") {
            (0, 0)
        } else if hidden {
            (320, 240)
        } else {
            (1200, 510)
        };
        rl::InitWindow(x, y, c"Elements  /  Spring".as_ptr());
        assert!(rl::IsWindowReady());
        rl::SetExitKey(0);
        rl::rlSetClipPlanes(0.05, 120.);
    }
    {
        let mut r = Renderer::new(w, h);
        let mut out = std::io::stdout().lock();
        if let Some(k) = stills {
            let dir = std::path::Path::new(&args[k + 1]);
            for key in &args[k + 2..] {
                let t: f32 = key.parse().expect("timestamp in seconds");
                assert!(t.is_finite() && (0. ..=LENGTH as f32).contains(&t));
                r.render(t);
                r.read_frame(Some(dir.join(format!("{key}.png")).to_str().unwrap()), |_| {});
            }
        } else if let Some(k) = stream {
            let start: u32 = args[k + 1].parse().unwrap();
            let count: u32 = args[k + 2].parse().unwrap();
            let end = start
                .checked_add(count)
                .filter(|&e| e <= LENGTH * FPS)
                .expect("frame range exceeds the 100 second cut");
            let shutter = args.iter().any(|a| a == "--shutter");
            let mut first = Vec::<u8>::new();
            for i in start..end {
                // Integrate two samples over a 180 degree shutter. Each exposure
                // stays within one frame, including either side of a hard cut.
                if shutter {
                    r.render((i as f32 + 0.125) / FPS as f32);
                    first.clear();
                    r.read_frame(None, |pixels| first.extend_from_slice(pixels));
                    r.render((i as f32 + 0.375) / FPS as f32);
                    r.read_frame(None, |pixels| {
                        for (a, &b) in first.iter_mut().zip(pixels) {
                            *a = u8::midpoint(*a, b);
                        }
                    });
                    out.write_all(&first).expect("frame output");
                } else {
                    r.render(i as f32 / FPS as f32);
                    r.read_frame(None, |pixels| out.write_all(pixels).expect("frame output"));
                }
            }
        } else {
            let mut controls = super::Controls::new();
            let mut paused = false;
            let mut t = 0.;
            let audio = score::Track::new();
            unsafe {
                rl::SetTargetFPS(60);
            }
            r.render(0.);
            if let Some(track) = &audio {
                track.start()
            }
            let mut last = unsafe { rl::GetTime() };
            while !unsafe { rl::WindowShouldClose() } {
                let now = unsafe { rl::GetTime() };
                let dt = (now - last) as f32;
                last = now;
                controls.poll(dt.min(0.08), now);
                let input = controls.sample_action();
                if !paused {
                    t += dt
                }
                if input.pause_pressed || input.confirm_pressed || input.interact_pressed || input.jump_pressed {
                    paused = !paused;
                    if let Some(track) = &audio {
                        track.pause(paused)
                    }
                }
                if input.restart_pressed {
                    t = 0.;
                    if let Some(track) = &audio {
                        track.start();
                        if paused {
                            track.pause(true);
                        }
                    }
                }
                if t >= LENGTH as f32 {
                    break;
                }
                r.render(t);
                r.display();
            }
        }
    }
    unsafe { rl::CloseWindow() }
}

/// Play the 100-second *一碗春水* story film inside an already-open raylib window (for 「回溯记忆」).
/// Press Back (`Esc`/`Backspace` on PC, `B` on handheld) to return to the welcome screen;
/// Start/Confirm/Space pauses, Select restarts.
pub fn play_in_window(controls: &mut super::Controls) {
    let (w, h) = unsafe { (rl::GetRenderWidth().max(320), rl::GetRenderHeight().max(240)) };
    let aspect = 20.0_f32 / 8.5;
    let rw = w.min(1200).max(320);
    let rh = ((rw as f32 / aspect).round() as i32).clamp(160, h);
    unsafe {
        rl::rlSetClipPlanes(0.05, 120.);
    }
    {
        let mut r = Renderer::new(rw, rh);
        let mut paused = false;
        let mut t = 0.0_f32;
        let audio = score::Track::new();
        r.render(0.0);
        if let Some(track) = &audio {
            track.start();
        }
        let mut last = unsafe { rl::GetTime() };
        while !unsafe { rl::WindowShouldClose() } {
            let now = unsafe { rl::GetTime() };
            let dt = (now - last) as f32;
            last = now;
            controls.poll(dt.min(0.08), now);
            let input = controls.sample_action();
            if input.cancel_pressed {
                break;
            }
            if !paused {
                t += dt;
            }
            if input.pause_pressed || input.confirm_pressed || input.interact_pressed || input.jump_pressed {
                paused = !paused;
                if let Some(track) = &audio {
                    track.pause(paused);
                }
            }
            if input.restart_pressed {
                t = 0.0;
                if let Some(track) = &audio {
                    track.start();
                    if paused {
                        track.pause(true);
                    }
                }
            }
            if t >= LENGTH as f32 {
                break;
            }
            r.render(t);
            r.display();
        }
    }
    unsafe {
        rl::rlSetClipPlanes(0.01, 1000.);
    }
}
