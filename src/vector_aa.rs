//! 256-level GPU analytical anti-aliased vector primitives (NanoVG-style 1px alpha fringe)
//! and 2.5D spherical-perspective Grok eye renderer for the Elements viscoelastic fluid hero.
//! Works smoothly on both desktop OpenGL and Gizlet OS GLES3 without requiring hardware MSAA.

use crate::fluid_hero::{FluidHero, Vec2};
use raylib_sys::{self as ffi, Color, Rectangle, Vector2};
use std::f32::consts::{PI, TAU};

pub const VIEW_H: f32 = 480.0;
pub const BLACK: Color = Color { r: 0, g: 0, b: 0, a: 255 };
pub const WHITE: Color = Color { r: 255, g: 255, b: 255, a: 255 };

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub scale: f32,
    pub virtual_w: f32,
    pub virtual_h: f32,
}

pub fn viewport() -> Viewport {
    let (sw, sh) = unsafe {
        if cfg!(target_os = "macos") {
            (ffi::GetRenderWidth().max(1) as f32, ffi::GetRenderHeight().max(1) as f32)
        } else {
            (ffi::GetScreenWidth().max(1) as f32, ffi::GetScreenHeight().max(1) as f32)
        }
    };
    let scale = sh / VIEW_H;
    let virtual_w = sw / scale;
    Viewport {
        scale,
        virtual_w,
        virtual_h: VIEW_H,
    }
}

pub fn camera_for_screen(v: Viewport) -> ffi::Camera2D {
    ffi::Camera2D {
        offset: Vector2 { x: 0.0, y: 0.0 },
        target: Vector2 { x: 0.0, y: 0.0 },
        rotation: 0.0,
        zoom: v.scale,
    }
}

pub fn rect_fill(x: f32, y: f32, w: f32, h: f32, col: Color) {
    unsafe {
        ffi::DrawRectangleRec(Rectangle { x, y, width: w, height: h }, col);
    }
}

fn polygon_outward_normals(pts: &[Vec2]) -> Vec<Vec2> {
    let n = pts.len();
    let mut area = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area += a.x * b.y - b.x * a.y;
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let t = next.sub(prev);
        let l = t.len().max(1e-5);
        normals.push(Vec2::new(t.y / l * sign, -t.x / l * sign));
    }
    normals
}

#[inline]
unsafe fn emit_tri(a: Vec2, ca: Color, b: Vec2, cb: Color, c: Vec2, cc: Color) {
    let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if cross <= 0.0 {
        ffi::rlColor4ub(ca.r, ca.g, ca.b, ca.a);
        ffi::rlVertex2f(a.x, a.y);
        ffi::rlColor4ub(cb.r, cb.g, cb.b, cb.a);
        ffi::rlVertex2f(b.x, b.y);
        ffi::rlColor4ub(cc.r, cc.g, cc.b, cc.a);
        ffi::rlVertex2f(c.x, c.y);
    } else {
        ffi::rlColor4ub(ca.r, ca.g, ca.b, ca.a);
        ffi::rlVertex2f(a.x, a.y);
        ffi::rlColor4ub(cc.r, cc.g, cc.b, cc.a);
        ffi::rlVertex2f(c.x, c.y);
        ffi::rlColor4ub(cb.r, cb.g, cb.b, cb.a);
        ffi::rlVertex2f(b.x, b.y);
    }
}

/// Real-time GPU filled star-shaped polygon with 256-level analytical 1-pixel AA fringe.
pub fn draw_aa_polygon(center: Vec2, pts: &[Vec2], col: Color, aa_px_virtual: f32) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let normals = polygon_outward_normals(pts);
    let col_zero = Color { a: 0, ..col };
    let inset = aa_px_virtual * 0.40;
    let outset = aa_px_virtual * 0.85;

    let mut inner = Vec::with_capacity(n);
    let mut outer = Vec::with_capacity(n);
    for i in 0..n {
        inner.push(pts[i].sub(normals[i].scale(inset)));
        outer.push(pts[i].add(normals[i].scale(outset)));
    }

    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(center, col, inner[i], col, inner[j], col);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(inner[i], col, outer[i], col_zero, outer[j], col_zero);
            emit_tri(inner[i], col, outer[j], col_zero, inner[j], col);
        }
        ffi::rlEnd();
    }
}

/// Expanded silhouette with smooth AA fringe (cleanly separates dark fluid bottom on dark ground).
pub fn draw_aa_expanded_polygon(
    center: Vec2,
    pts: &[Vec2],
    expand: f32,
    col: Color,
    aa_px_virtual: f32,
) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let normals = polygon_outward_normals(pts);
    let expanded: Vec<Vec2> = (0..n).map(|i| pts[i].add(normals[i].scale(expand))).collect();
    draw_aa_polygon(center, &expanded, col, aa_px_virtual);
}

/// Real-time GPU variable-width calligraphic brush curve with 256-level AA fringe & rounded caps.
pub fn draw_aa_var_curve<F: Fn(f32) -> f32>(
    pts: &[Vec2],
    width_fn: F,
    col: Color,
    aa_px_virtual: f32,
) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let col_zero = Color { a: 0, ..col };
    let inset = aa_px_virtual * 0.35;
    let outset = aa_px_virtual * 0.85;

    let mut l_core = Vec::with_capacity(n);
    let mut r_core = Vec::with_capacity(n);
    let mut l_aa = Vec::with_capacity(n);
    let mut r_aa = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / (n - 1) as f32;
        let hw = width_fn(t) * 0.5;
        let hw_in = (hw - inset).max(0.1);
        let hw_out = hw + outset;

        let tang = if i == 0 {
            pts[1].sub(pts[0])
        } else if i + 1 == n {
            pts[n - 1].sub(pts[n - 2])
        } else {
            pts[i + 1].sub(pts[i - 1])
        };
        let len = tang.len().max(1e-5);
        let norm = Vec2::new(-tang.y / len, tang.x / len);

        l_core.push(pts[i].add(norm.scale(hw_in)));
        r_core.push(pts[i].sub(norm.scale(hw_in)));
        l_aa.push(pts[i].add(norm.scale(hw_out)));
        r_aa.push(pts[i].sub(norm.scale(hw_out)));
    }

    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        for i in 0..(n - 1) {
            let j = i + 1;
            emit_tri(l_core[i], col, r_core[i], col, r_core[j], col);
            emit_tri(l_core[i], col, r_core[j], col, l_core[j], col);
            emit_tri(l_core[i], col, l_aa[i], col_zero, l_aa[j], col_zero);
            emit_tri(l_core[i], col, l_aa[j], col_zero, l_core[j], col);
            emit_tri(r_core[i], col, r_aa[i], col_zero, r_aa[j], col_zero);
            emit_tri(r_core[i], col, r_aa[j], col_zero, r_core[j], col);
        }
        ffi::rlEnd();
    }

    draw_aa_circle(pts[0], width_fn(0.0) * 0.5, col, aa_px_virtual);
    draw_aa_circle(pts[n - 1], width_fn(1.0) * 0.5, col, aa_px_virtual);
}

pub fn draw_aa_circle(c: Vec2, r: f32, col: Color, aa_px_virtual: f32) {
    let segs = 16;
    let pts: Vec<Vec2> = (0..segs)
        .map(|i| {
            let a = i as f32 * TAU / segs as f32;
            Vec2::new(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect();
    draw_aa_polygon(c, &pts, col, aa_px_virtual);
}

#[derive(Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    fn scale(self, s: f32) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }
    fn norm(self) -> Vec3 {
        let l = (self.x * self.x + self.y * self.y + self.z * self.z)
            .sqrt()
            .max(1e-6);
        self.scale(1.0 / l)
    }
}

fn project_25d_eye_point(
    center: Vec2,
    half_w: f32,
    half_h: f32,
    lean_x: f32,
    yaw: f32,
    pitch: f32,
    du: f32,
    dv: f32,
    roll_z: f32,
) -> Vec2 {
    let (sr, cr) = roll_z.sin_cos();
    let rdu = du * cr - dv * sr;
    let rdv = du * sr + dv * cr;

    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();

    let n = Vec3::new(sy * cp, sp, cy * cp);
    let tu = Vec3::new(cy, 0.0, -sy);
    let tv = Vec3::new(-sy * sp, cp, -cy * sp);

    let r = (rdu * rdu + rdv * rdv).sqrt();
    let p3 = if r > 1e-5 {
        let dir = tu.scale(rdu / r).add(tv.scale(rdv / r));
        n.scale(r.cos()).add(dir.scale(r.sin())).norm()
    } else {
        n
    };

    const CAM_D: f32 = 3.8;
    let persp = (CAM_D - 1.0) / (CAM_D - p3.z.clamp(-0.9, 0.99));
    let px = p3.x * persp;
    let py = p3.y * persp;

    let rx = half_w.min(half_h * 1.48) * 0.88;
    let ry = half_h * 0.88;
    let shear_x = -py * lean_x * rx * 0.24;

    Vec2::new(center.x + px * rx + shear_x, center.y + py * ry)
}

/// Render big 2.5D spherical-perspective Grok eyes projected geodesically onto the live fluid orb.
pub fn draw_25d_grok_eyes_gpu(hero: &FluidHero, center: Vec2, floor_y: f32, aa_px: f32) {
    draw_25d_grok_eyes_ex(hero, center, floor_y, 0.0, aa_px);
}

/// Extended 2.5D Grok eyes with `daze` (0..1) for the extinguished-charcoal blank stupor expression:
/// heavy flat-top drooping eyelids with slight comical asymmetry and vacant downward gaze.
pub fn draw_25d_grok_eyes_ex(hero: &FluidHero, center: Vec2, floor_y: f32, daze: f32, aa_px: f32) {
    draw_25d_grok_eyes_colored(hero, center, floor_y, daze, WHITE, aa_px);
}

/// Extended 2.5D Grok eyes with customizable eye ink color (e.g. WHITE for Origin/Fire/Water,
/// deep charcoal-slate for translucent pale Wind/Cloud form!).
pub fn draw_25d_grok_eyes_colored(
    hero: &FluidHero,
    center: Vec2,
    floor_y: f32,
    daze: f32,
    eye_col: Color,
    aa_px: f32,
) {
    let daze = daze.clamp(0.0, 1.0);
    let (_, _, _, max_y) = hero.bounds();
    let half_w = hero.eye_half_w;
    let half_h = hero.eye_half_h;
    let lean_x = hero.eye_lean * (1.0 - daze * 0.85);
    let mv = hero.mean_vel();
    let airborne = ((floor_y - max_y) / 24.0).clamp(0.0, 1.0);
    let speed_signed = hero.eye_speed * (1.0 - daze * 0.85);
    let vy_norm = (mv.y / 650.0).clamp(-0.34, 0.28);

    let roll_z = (0.08 * speed_signed * (1.0 - airborne)
        + vy_norm * 0.28 * speed_signed.clamp(-1.0, 1.0) * airborne)
        * (1.0 - daze * 0.8);

    // Shift eye center eagerly toward the movement direction (especially expressive in wide Water puddle!)
    let eye_rx = half_w.min(half_h * 1.48) * 0.88;
    let lead_shift = speed_signed.clamp(-1.0, 1.0)
        * ((half_w - eye_rx).max(0.0) * 0.72 + eye_rx * 0.18)
        * (1.0 - daze * 0.85);
    let center = Vec2::new(center.x + lead_shift, center.y);

    // During daze, gaze freezes vacantly straight ahead & slightly drooped downward
    let eff_yaw = hero.face_yaw * (1.0 - daze * 0.82);
    let eff_pitch = hero.face_pitch * (1.0 - daze * 0.85) + 0.10 * daze;

    let eye_specs = [
        (eff_yaw - 0.31, eff_pitch),
        (eff_yaw + 0.31, eff_pitch),
    ];

    let r_scale = hero.radius / 54.0;

    for (idx, (eyaw, epitch)) in eye_specs.into_iter().enumerate() {
        let depth_scale = eyaw.cos().clamp(0.55, 1.0);
        let hw = 0.215;
        let hh = 0.380;

        // Buoyant floating clouds stay open-eyed while gliding, only arching into `^ ^` on strong upward pop/boost!
        let happy_air_eyes = if hero.mat.gravity_scale < 0.35 {
            mv.y < -175.0
        } else {
            airborne > 0.35
        };

        if happy_air_eyes {
            let segs = 24;
            let pop = 1.0 + hero.double_jump_pop * 0.22;
            let mut pts = Vec::with_capacity(segs + 1);
            for k in 0..=segs {
                let t = k as f32 / segs as f32;
                let u = (t - 0.5) * 2.0 * hw * 0.88 * (1.0 + hero.double_jump_pop * 0.10);
                let v = hh * 0.22 - (1.0 - (t * 2.0 - 1.0).powi(2)) * hh * 0.66 * pop;
                pts.push(project_25d_eye_point(
                    center, half_w, half_h, lean_x, eyaw, epitch, u, v, roll_z,
                ));
            }
            let w_scale =
                (0.78 + 0.22 * depth_scale) * r_scale * (1.0 + hero.double_jump_pop * 0.14);
            draw_aa_var_curve(
                &pts,
                |t| {
                    let crest = (t * PI).sin().powf(0.85);
                    (2.5 + 6.1 * crest) * w_scale
                },
                eye_col,
                aa_px,
            );
        } else if hero.impact_squint > 0.30 {
            let sgn = if idx == 0 { 1.0 } else { -1.0 };
            let segs = 16;
            let mut pts = Vec::with_capacity(segs + 1);
            for k in 0..=segs {
                let t = k as f32 / segs as f32;
                let u0 = -sgn * hw * 0.90;
                let um = sgn * hw * 0.84;
                let (u, v) = if t < 0.5 {
                    let s = t * 2.0;
                    let q = s * s * (3.0 - 2.0 * s);
                    (u0 + (um - u0) * q, -hh * 0.50 * (1.0 - s))
                } else {
                    let s = (t - 0.5) * 2.0;
                    let q = s * s * (3.0 - 2.0 * s);
                    (um + (u0 - um) * q, hh * 0.50 * s)
                };
                pts.push(project_25d_eye_point(
                    center, half_w, half_h, lean_x, eyaw, epitch, u, v, roll_z,
                ));
            }
            let w_scale = (0.78 + 0.22 * depth_scale) * r_scale;
            draw_aa_var_curve(
                &pts,
                |t| {
                    let crest = (t * PI).sin().powf(0.75);
                    (2.6 + 4.9 * crest) * w_scale
                },
                eye_col,
                aa_px,
            );
        } else {
            let cur_hh = (hh * (1.0 - hero.blink_amount * 0.85)).max(0.055);
            let cur_hw = hw * (1.0 + hero.blink_amount * 0.14 + daze * 0.06);
            let focus_slant = 0.08 * (1.0 - hero.blink_amount) * speed_signed;

            // Heavy flat-top drooping eyelids during daze (slight left/right asymmetry for deadpan comedy!)
            let asym = if idx == 0 { 0.06 } else { -0.05 };
            let lid_drop = daze * (0.56 + asym); // slices top ~56% of the eye flat when dazed
            let lid_slope = daze * if idx == 0 { -0.10 } else { 0.10 }; // gentle exhausted outward droop
            let lid_v_base = -cur_hh + 2.0 * cur_hh * lid_drop;

            let eye_c = project_25d_eye_point(
                center,
                half_w,
                half_h,
                lean_x,
                eyaw,
                epitch,
                0.0,
                daze * cur_hh * 0.34,
                roll_z,
            );
            let samples = 36;
            let mut poly = Vec::with_capacity(samples);
            for k in 0..samples {
                let a = k as f32 * TAU / samples as f32;
                let ca = a.cos();
                let sa = a.sin();
                let sx = ca.signum() * ca.abs().powf(0.74);
                let sy = sa.signum() * sa.abs().powf(0.74);
                let mut u = sx * cur_hw;
                let mut v = sy * cur_hh;
                if sy < 0.0 {
                    u += (-sy) * cur_hw * focus_slant;
                }
                if daze > 0.005 {
                    let lid_here = lid_v_base + sx * cur_hw * lid_slope;
                    if v < lid_here {
                        v = lid_here;
                    }
                }
                poly.push(project_25d_eye_point(
                    center, half_w, half_h, lean_x, eyaw, epitch, u, v, roll_z,
                ));
            }
            draw_aa_polygon(eye_c, &poly, eye_col, aa_px);
        }
    }
}
