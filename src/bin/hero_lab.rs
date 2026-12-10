//! Interactive Gizlet-standard Fluid Hero Lab (`./scripts/dev.sh hero`).
//!
//! Pure monochrome real-time GPU vector playground for tuning the Elements protagonist:
//! - 480Hz XPBD viscoelastic fluid (Area Pressure + Curvature Surface Tension + XSPH Viscosity)
//! - Closed Uniform Cubic B-Spline silhouette with 256-level GPU analytical anti-aliasing
//! - Big 2.5D spherical-perspective Grok eyes with idle curious look-around & variable-width `^ ^` / `> <`
//! - Hold-to-roll / release-to-stop traction + double jump with mid-air directional reversal
//! - Standard Gizlet `gizlet-device-input`, 4:3 responsive HiDPI viewport, zero in-game text

#[path = "../fluid_hero.rs"]
mod fluid_hero;
#[allow(dead_code)]
#[path = "../input.rs"]
mod input;
#[path = "../vector_aa.rs"]
mod vector_aa;

use fluid_hero::{FluidHero, FluidMaterial, HeroControl};
use input::Button;
use raylib_sys::{self as ffi, ConfigFlags as F};
use std::ffi::CString;
use vector_aa::{
    camera_for_screen, draw_25d_grok_eyes_gpu, draw_aa_expanded_polygon, draw_aa_polygon,
    rect_fill, viewport, BLACK, WHITE,
};

const KMS: bool = cfg!(feature = "gizlet-os");
const FLOOR_Y: f32 = 392.0;

const MATERIALS: [FluidMaterial; 4] = [
    FluidMaterial::ORIGIN_GEL,
    FluidMaterial::WATER,
    FluidMaterial::MUD,
    FluidMaterial::CERAMIC,
];

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn update_window_title(mat: FluidMaterial) {
    if KMS {
        return;
    }
    let title = format!(
        "Elements Hero Lab (Gizlet 4:3) | Arrows/WASD Roll · Space/K/Up Double-Jump · Q/E Material · I/U Viscosity · O Reset | {} (vis={:.2})",
        mat.name, mat.viscosity
    );
    if let Ok(cstr) = CString::new(title) {
        unsafe { ffi::SetWindowTitle(cstr.as_ptr()) };
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--check-install") {
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        for _ in 0..20 {
            hero.step(
                1.0 / 60.0,
                HeroControl {
                    move_x: 1.0,
                    jump_pressed: false,
                    jump_held: false,
                },
                FLOOR_Y,
                16.0,
                624.0,
            );
        }
        assert!(hero.centroid().x > 340.0);
        println!("hero_lab check passed: rolled to x={:.0}.", hero.centroid().x);
        return;
    }

    let capture = std::env::var("ELEMENT_CAPTURE").ok();
    let asked = env_size("ELEMENT_WINDOW");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        flags |= F::FLAG_MSAA_4X_HINT as u32
            | F::FLAG_WINDOW_RESIZABLE as u32
            | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }

    let batch = unsafe {
        ffi::SetTraceLogLevel(if KMS {
            ffi::TraceLogLevel::LOG_INFO
        } else {
            ffi::TraceLogLevel::LOG_ERROR
        } as i32);
        ffi::SetConfigFlags(flags);
        let (w, h) = if KMS {
            (0, 0)
        } else {
            asked.unwrap_or((960, 720))
        };
        ffi::InitWindow(w, h, c"Elements Hero Lab (Gizlet 4:3)".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("hero_lab: failed to open graphics window");
            std::process::exit(1);
        }
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 4096));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS {
            ffi::SetWindowMinSize(320, 240);
        }
        batch
    };

    let mut controls = input::Controls::new();
    let v0 = viewport();
    let mut mat_idx: usize = 0;
    let mut hero = FluidHero::new(MATERIALS[mat_idx], v0.virtual_w * 0.5, FLOOR_Y, 44.0);
    update_window_title(hero.mat);

    let mut frames_left = capture.as_ref().map(|_| 18usize);
    let start = unsafe { ffi::GetTime() };

    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() {
            1.0 / 60.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.05)
        };
        let now = unsafe { ffi::GetTime() } - start;
        let v = viewport();

        controls.poll(dt, now);
        let act = controls.sample_action();

        let mut title_dirty = false;
        if act.prev_elem_pressed {
            mat_idx = (mat_idx + MATERIALS.len() - 1) % MATERIALS.len();
            hero.mat = MATERIALS[mat_idx];
            title_dirty = true;
        } else if act.next_elem_pressed {
            mat_idx = (mat_idx + 1) % MATERIALS.len();
            hero.mat = MATERIALS[mat_idx];
            title_dirty = true;
        } else if act.mold_pressed {
            hero.mat.viscosity = (hero.mat.viscosity - 0.05).clamp(0.02, 0.96);
            title_dirty = true;
        } else if act.cycle_shape_pressed {
            hero.mat.viscosity = (hero.mat.viscosity + 0.05).clamp(0.02, 0.96);
            title_dirty = true;
        } else if act.restart_pressed {
            hero.reset(v.virtual_w * 0.5, FLOOR_Y);
        }
        if title_dirty {
            update_window_title(hero.mat);
        }

        let ctrl = if capture.is_some() {
            HeroControl {
                move_x: 0.0,
                jump_pressed: false,
                jump_held: false,
            }
        } else {
            HeroControl {
                move_x: act.move_x,
                jump_pressed: act.jump_pressed || controls.pressed(Button::Up),
                jump_held: act.jump_held || controls.down(Button::Up),
            }
        };

        hero.step(dt, ctrl, FLOOR_Y, 16.0, v.virtual_w - 16.0);

        let (contour, center, _) = hero.sample_bspline_contour(FLOOR_Y, 6);
        let aa_px = 1.15 / v.scale.max(0.5);

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(WHITE);
            ffi::BeginMode2D(camera_for_screen(v));

            rect_fill(-4.0, FLOOR_Y, v.virtual_w + 8.0, v.virtual_h - FLOOR_Y + 8.0, BLACK);
            draw_aa_expanded_polygon(center, &contour, 1.3 / v.scale.max(1.0) + 0.5, WHITE, aa_px);
            draw_aa_polygon(center, &contour, BLACK, aa_px);
            draw_25d_grok_eyes_gpu(&hero, center, FLOOR_Y, aa_px);

            ffi::EndMode2D();
            ffi::EndDrawing();
        }

        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let img = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(img, c.as_ptr());
                    }
                    ffi::UnloadImage(img);
                }
                break;
            }
        }
    }

    unsafe {
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch);
        ffi::CloseWindow();
    }
}
