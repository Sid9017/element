//! Interactive Gizlet-standard Fluid Hero Lab (`./scripts/dev.sh hero`).
//!
//! Pure real-time GPU vector playground for the Elements protagonist:
//! - 480Hz XPBD viscoelastic fluid + closed Uniform Cubic B-Spline silhouette + 256-level GPU AA
//! - Big 2.5D spherical-perspective Grok eyes with idle curiosity & `^ ^` / `> <` expressions
//! - Pure Fire Form transformation (NO rings, NO particles, NO spiky tentacles):
//!     Black fluid orb -> Pure black-body trembling strain (`> <` eyes)
//!     -> Explosive flame swell with randomized tightly-curled flame wisps
//!     -> Continuous GPU yellow-core to red-outer smooth gradient flame
//! - Contextual PS5-style left-side translucent-grey combo prompt (R36S layout, hidden while idle/moving):
//!     * Hold R1 (E) + Right Stick Up/Left/Right/Down (or Arrows/WASD while holding E) -> Fire / Water / Wind / Earth
//!     * Hold B (J/Backspace) -> Return to Origin black orb (circular hold ring)
//! - Lab shortcuts: V Fire Auto-Demo · T Light/Dark Backdrop · O Reset

#[path = "../combo_hud.rs"]
mod combo_hud;
#[path = "../earth_fx.rs"]
mod earth_fx;
#[path = "../fluid_hero.rs"]
mod fluid_hero;
#[allow(dead_code)]
#[path = "../input.rs"]
mod input;
#[path = "../vector_aa.rs"]
mod vector_aa;
#[path = "../water_fx.rs"]
mod water_fx;
#[path = "../wind_fx.rs"]
mod wind_fx;

use combo_hud::{ComboHud, HeroForm, StickDir};
use earth_fx::{EarthFx, EarthState};
use fluid_hero::{FluidHero, FluidMaterial, HeroControl, Vec2, N_VERTS};
use input::Button;
use raylib_sys::{self as ffi, Color, ConfigFlags as F, KeyboardKey as K};
use std::ffi::CString;
use vector_aa::{
    camera_for_screen, draw_25d_grok_eyes_colored, draw_25d_grok_eyes_ex, draw_aa_circle,
    draw_aa_expanded_polygon, draw_aa_polygon, draw_aa_var_curve, rect_fill, viewport, BLACK, WHITE,
};
use water_fx::WaterFx;
use wind_fx::{WindFx, WindState};

const KMS: bool = cfg!(feature = "gizlet-os");
const FLOOR_Y: f32 = 392.0;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t).round() as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t).round() as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t).round() as u8,
        a: (a.a as f32 + (b.a as f32 - a.a as f32) * t).round() as u8,
    }
}

/// Smooth continuous physical color ramp: rich luminous golden-yellow core -> warm amber ->
/// bright flame orange -> vivid fiery red -> deep scarlet outer edge.
/// When `cool_p > 0.0`, cools rapidly through dying ember crimson -> burnt charcoal maroon & fades out!
fn yellow_to_red_flame_color(t: f32, flame_mix: f32, cool_p: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let stops: [(f32, Color); 6] = [
        (0.00, rgb(255, 212, 38)),  // Luminous golden-yellow heart (warm & saturated so white eyes stay crisp)
        (0.28, rgb(255, 184, 24)),  // Rich sunlit yellow-gold
        (0.50, rgb(255, 132, 18)),  // Vibrant flame tangerine-orange
        (0.70, rgb(255, 74, 16)),   // Hot red-orange blaze
        (0.88, rgb(242, 30, 18)),   // Pure fiery red
        (1.00, rgb(214, 16, 22)),   // Deep vivid crimson-red flame rim
    ];
    let mut col = stops[stops.len() - 1].1;
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let u = ((t - t0) / (t1 - t0).max(1e-5)).clamp(0.0, 1.0);
            // Smoothstep easing for ultra-silky gradient transitions
            let s = u * u * (3.0 - 2.0 * u);
            col = lerp_c(c0, c1, s);
            break;
        }
    }
    if cool_p > 0.001 {
        // Dying ember shift: outer edges darken to burnt ember first while the heart holds a brief dying orange glow
        let ember_cool = (cool_p * 1.15 + t * 0.42 * cool_p).clamp(0.0, 1.0);
        let ember_col = lerp_c(rgb(218, 52, 16), rgb(44, 12, 14), ember_cool);
        col = lerp_c(col, ember_col, (cool_p * 1.45).clamp(0.0, 1.0));
        let alpha_fade = (1.0 - ((cool_p - 0.12) / 0.68).clamp(0.0, 1.0)).powf(1.35);
        return Color {
            a: (alpha_fade * 255.0).round() as u8,
            ..col
        };
    }
    lerp_c(BLACK, col, flame_mix)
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

/// Smooth single-body multi-tip organic flame silhouette with per-ring convection sway,
/// explosive ignition flare, and continuous GPU radial gradient (zero rings, zero particles).
#[allow(clippy::too_many_arguments)]
fn draw_gradient_flame(
    contour: &[Vec2],
    center: Vec2,
    vel: Vec2,
    radius: f32,
    time: f32,
    flame_mix: f32,
    swell_x: f32,
    swell_y: f32,
    burst_flare: f32,
    cool_p: f32,
    aa_px: f32,
) {
    let n = contour.len();
    if n < 3 {
        return;
    }
    const RINGS: usize = 16;
    let drag_x = (-vel.x * 0.095).clamp(-radius * 0.75, radius * 0.75);
    // When extinguishing (`cool_p`), the flame gutters downward & pulls inward to expose the charcoal body!
    let snuff = cool_p.clamp(0.0, 1.0);
    let snuff_shrink = 1.0 - snuff * 0.24;
    let tip_alive = (1.0 - snuff * 1.45).clamp(0.0, 1.0).powf(1.4);
    // Core sits slightly lower inside the flame like real buoyant combustion
    let core_center = Vec2::new(
        center.x,
        center.y + radius * (0.14 * flame_mix * (1.0 - burst_flare * 0.6) + 0.08 * snuff),
    );

    // Precompute concentric rings from inner core -> outer flame edge with smooth phase lag
    let mut rings: Vec<Vec<Vec2>> = Vec::with_capacity(RINGS);
    let mut ring_cols: Vec<Color> = Vec::with_capacity(RINGS);

    for r_idx in 1..=RINGS {
        let frac = r_idx as f32 / RINGS as f32; // 0..1 radial coordinate
        let ring_scale_x = frac * (1.0 + 0.14 * flame_mix * tip_alive) * swell_x * snuff_shrink;
        let ring_scale_y = frac * (1.0 + 0.14 * flame_mix * tip_alive) * swell_y * snuff_shrink;
        let phase_lag = (1.0 - frac) * 0.55;
        let outer_peak_w = frac.powf(1.55);
        let mut pts = Vec::with_capacity(n);
        for &p in contour {
            let rel = p.sub(center);
            let ny = (rel.y / radius.max(1.0)).clamp(-1.3, 1.3);
            let top_w = ((-ny).max(0.0)).powf(1.25);

            // Angle relative to straight up (-PI/2): 0 at top center, +/-PI/2 at left/right sides
            let up_ang = rel.x.atan2(-rel.y);

            // 3 organic flowing flame tips integrated directly into the continuous silhouette
            let c0 = (time * 5.2 - phase_lag).sin() * 0.14;
            let c1 = -0.62 + (time * 6.6 - phase_lag + 1.1).sin() * 0.11;
            let c2 = 0.62 + (time * 6.1 - phase_lag + 2.4).sin() * 0.11;

            let g0 = (-((up_ang - c0) / 0.34).powi(2)).exp();
            let g1 = (-((up_ang - c1) / 0.28).powi(2)).exp();
            let g2 = (-((up_ang - c2) / 0.28).powi(2)).exp();

            let h0 = 0.92 + 0.24 * (time * 8.4 - phase_lag).sin();
            let h1 = 0.52 + 0.26 * (time * 9.6 - phase_lag + 1.9).sin();
            let h2 = 0.50 + 0.26 * (time * 9.1 - phase_lag + 4.0).sin();

            // Explosive ignition radial flame-wave flare (billows outward on burst, then retracts cleanly!)
            let full_ang = rel.y.atan2(rel.x);
            let burst_lobes = (0.5 + 0.5 * (full_ang * 5.0 + time * 14.0).sin()).powf(1.3)
                * burst_flare
                * 0.36
                * outer_peak_w;
            let radial_boost = 1.0 + burst_lobes;

            let ripple = ((up_ang * 5.0 - time * 10.5 + phase_lag).sin() * 0.5 + 0.5) * 0.12 * top_w;
            let base_lift = 0.34 * top_w;
            let multi_peaks = (g0 * h0 + g1 * h1 + g2 * h2) * top_w.sqrt() * outer_peak_w;
            let total_lift = (base_lift + multi_peaks + ripple * outer_peak_w)
                * flame_mix
                * tip_alive
                * (0.4 + 0.6 * swell_y);

            let tip_sway = (time * 6.8 - phase_lag + up_ang * 1.6).sin() * radius * 0.13 * (total_lift / 1.1);
            let pinch = 1.0 - top_w * 0.22 * flame_mix * tip_alive * (1.0 - burst_flare * 0.55);

            let sx = rel.x * ring_scale_x * radial_boost * pinch + (drag_x * frac * top_w + tip_sway) * flame_mix;
            // Damp downward burst expansion so the flame erupts upward off the floor instead of clipping beneath it
            let eff_scale_y = if rel.y > 0.0 {
                frac * (1.0 + 0.14 * flame_mix * tip_alive) * (1.0 + (swell_y - 1.0) * 0.18) * snuff_shrink
            } else {
                ring_scale_y
            };
            let sy = rel.y * eff_scale_y * (if rel.y > 0.0 { 1.0 + burst_lobes * 0.25 } else { radial_boost })
                - total_lift * radius
                - burst_flare * radius * 0.24 * frac;
            let anchor = center.lerp(core_center, 1.0 - frac);
            let mut px = anchor.x + sx;
            let mut py = anchor.y + sy;
            if py > FLOOR_Y + 2.0 {
                // Gently spread excess downward burst sideways along the floor surface
                let over = py - (FLOOR_Y + 2.0);
                px += rel.x.signum() * over * 0.22;
                py = FLOOR_Y + 2.0;
            }
            pts.push(Vec2::new(px, py));
        }
        rings.push(pts);
        // Slightly push yellow core wider during the explosive peak so ignition flashes bright inside-out!
        let col_t = (frac - burst_flare * 0.14 * (1.0 - frac)).clamp(0.0, 1.0);
        ring_cols.push(yellow_to_red_flame_color(col_t, flame_mix, snuff));
    }

    let center_col = yellow_to_red_flame_color(0.0, flame_mix, snuff);
    let outer_pts = &rings[RINGS - 1];
    let outer_col = ring_cols[RINGS - 1];
    let outer_zero = Color { a: 0, ..outer_col };
    let normals = polygon_outward_normals(outer_pts);
    let outset = aa_px * 1.05;
    let aa_outer: Vec<Vec2> = (0..n)
        .map(|i| outer_pts[i].add(normals[i].scale(outset)))
        .collect();

    unsafe {
        ffi::rlBegin(ffi::RL_TRIANGLES as i32);
        // Innermost fan from core_center to ring 0
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(core_center, center_col, rings[0][i], ring_cols[0], rings[0][j], ring_cols[0]);
        }
        // Concentric smooth gradient quads between consecutive rings
        for r_idx in 0..(RINGS - 1) {
            let ca = ring_cols[r_idx];
            let cb = ring_cols[r_idx + 1];
            let ra = &rings[r_idx];
            let rb = &rings[r_idx + 1];
            for i in 0..n {
                let j = (i + 1) % n;
                emit_tri(ra[i], ca, rb[i], cb, rb[j], cb);
                emit_tri(ra[i], ca, rb[j], cb, ra[j], ca);
            }
        }
        // Analytical 1px GPU anti-aliased outer edge
        for i in 0..n {
            let j = (i + 1) % n;
            emit_tri(outer_pts[i], outer_col, aa_outer[i], outer_zero, aa_outer[j], outer_zero);
            emit_tri(outer_pts[i], outer_col, aa_outer[j], outer_zero, outer_pts[j], outer_col);
        }
        ffi::rlEnd();
    }
}

fn next_rand(state: &mut u64) -> f32 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    ((x >> 40) as f32) / ((1u32 << 24) as f32)
}

fn rand_range(state: &mut u64, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * next_rand(state)
}

#[derive(Clone, Copy)]
struct CurlWisp {
    origin: Vec2,
    launch_angle: f32,
    curl_sign: f32,  // +1.0 or -1.0 spiral wind direction
    travel: f32,     // outward burst throw distance
    rise: f32,       // buoyant upward drift
    coil_r: f32,     // outer radius of the spiral curl
    aspect_x: f32,   // organic stretch/squash along curl axes
    aspect_y: f32,
    total_rad: f32,  // ~3.6..6.2 rad (loose comma hook -> tight swirl)
    radial_exp: f32, // controls how tightly the spiral winds inward
    s_wobble: f32,   // sinuous S-wave inflection along the flame tongue
    tail_pull: f32,  // length of the swept trailing tail
    belly_pos: f32,  // where the plumpest part of the tongue sits (0.16..0.44)
    spin_rate: f32,  // mid-air curl rotation speed
    phi_offset: f32, // initial orientation variation
    width: f32,
    delay: f32,
    age: f32,
    max_age: f32,
}

fn draw_curl_wisp(w: &CurlWisp, aa_px: f32) {
    let eff_age = w.age - w.delay;
    if eff_age <= 0.0 {
        return;
    }
    let p = (eff_age / w.max_age).clamp(0.0, 1.0);
    if p >= 1.0 {
        return;
    }

    // Fast burst ejection that decelerates smoothly while drifting upward
    let out_ease = 1.0 - (1.0 - p).powi(3);
    let eye = Vec2::new(
        w.origin.x + w.launch_angle.cos() * w.travel * out_ease,
        w.origin.y + w.launch_angle.sin() * w.travel * out_ease - w.rise * p.powf(1.25),
    );

    // Pop open quickly at burst start, then tighten & shrink gracefully as it dissolves
    let grow = (p / 0.16).min(1.0);
    let grow_eased = 1.0 - (1.0 - grow).powi(2);
    let shrink = 1.0 - p.powf(1.55) * 0.58;
    let cur_r = w.coil_r * grow_eased * shrink;
    if cur_r < 2.2 {
        return;
    }

    // Randomized starting curl orientation + mid-air rolling curl motion
    let phi_start =
        w.launch_angle + std::f32::consts::PI - w.curl_sign * (w.phi_offset - p * w.spin_rate);
    let active_rad = w.total_rad * (0.42 + 0.58 * (p / 0.28).min(1.0)) + p * 0.55;
    let ca = w.launch_angle.cos();
    let sa = w.launch_angle.sin();

    const SEGS: usize = 32;
    let mut pts = Vec::with_capacity(SEGS + 1);
    for i in 0..=SEGS {
        let s = i as f32 / SEGS as f32; // 0 = trailing tail, 1 = curled tip
        let wobble = w.s_wobble * (s * std::f32::consts::PI * 1.65).sin() * (1.0 - 0.35 * s);
        let phi = phi_start + w.curl_sign * active_rad * s.powf(1.10) + wobble;
        // Varied spiral tightness & slight elliptical aspect so each curl has a distinct silhouette
        let rad = cur_r * (1.0 - 0.87 * s).max(0.04).powf(w.radial_exp);
        let lx = phi.cos() * rad * w.aspect_x;
        let ly = phi.sin() * rad * w.aspect_y;
        // Sweeping entry tail pull along -launch_angle
        let tail_pull = (1.0 - s).powi(3) * cur_r * w.tail_pull;
        let x = eye.x + lx - ca * tail_pull;
        let y = eye.y + ly - sa * tail_pull;
        pts.push(Vec2::new(x, y));
    }

    let fade = (1.0 - ((p - 0.52) / 0.48).clamp(0.0, 1.0)).powf(1.25);
    let max_w = w.width * grow_eased * (1.0 - p * 0.45);
    let outer_col = Color {
        a: (fade * 246.0) as u8,
        ..lerp_c(rgb(240, 34, 18), rgb(255, 82, 18), p * 0.45)
    };
    let inner_col = Color {
        a: (fade * 175.0) as u8,
        ..rgb(255, 174, 28)
    };

    let bp = w.belly_pos.clamp(0.15, 0.48);
    draw_aa_var_curve(
        &pts,
        |s| {
            let env = if s < bp {
                (s / bp).powf(0.72)
            } else {
                ((1.0 - s) / (1.0 - bp)).powf(1.08)
            };
            (max_w * env).max(0.42)
        },
        outer_col,
        aa_px,
    );
    if max_w > 3.2 {
        draw_aa_var_curve(
            &pts,
            |s| {
                let belly = (1.0 - ((s - bp) / 0.28).abs()).clamp(0.0, 1.0).powf(1.3);
                max_w * 0.42 * belly
            },
            inner_col,
            aa_px,
        );
    }
}

#[derive(Clone, Copy)]
struct SmokePuff {
    pos: Vec2,
    vel: Vec2,
    r0: f32,
    r1: f32,
    lobe_ang: f32,
    delay: f32,
    age: f32,
    max_age: f32,
}

fn draw_soft_mist_circle(c: Vec2, r: f32, col: Color, aa_px: f32) {
    // 3-layer feathered translucent mist puff (no harsh flat coin edge!)
    let c_outer = Color { a: (col.a as f32 * 0.26) as u8, ..col };
    let c_mid = Color { a: (col.a as f32 * 0.48) as u8, ..col };
    let c_inner = Color { a: (col.a as f32 * 0.65) as u8, ..col };
    draw_aa_circle(c, r, c_outer, aa_px);
    draw_aa_circle(c, r * 0.72, c_mid, aa_px);
    draw_aa_circle(c, r * 0.45, c_inner, aa_px);
}

fn draw_smoke_puff(sf: &SmokePuff, aa_px: f32) {
    let eff = sf.age - sf.delay;
    if eff <= 0.0 {
        return;
    }
    let p = (eff / sf.max_age).clamp(0.0, 1.0);
    if p >= 1.0 {
        return;
    }
    let ease_out = 1.0 - (1.0 - p).powi(2);
    let rad = sf.r0 + (sf.r1 - sf.r0) * ease_out;
    let fade_in = (p / 0.14).min(1.0);
    let fade_out = (1.0 - p).powf(1.5);
    let a = fade_in * fade_out;
    let col = Color {
        r: 106,
        g: 112,
        b: 124,
        a: (a * 148.0).round() as u8,
    };
    draw_soft_mist_circle(sf.pos, rad, col, aa_px);
    let ang = sf.lobe_ang + p * 0.85;
    let off = Vec2::new(ang.cos() * rad * 0.42, ang.sin() * rad * 0.36 - rad * 0.22);
    draw_soft_mist_circle(sf.pos.add(off), rad * 0.76, col, aa_px);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FireState {
    Off,
    Straining,
    Igniting,
    Burning,
    Cooling,
}

struct FireFx {
    state: FireState,
    strain: f32,
    strain_dur: f32,
    ignite_t: f32,
    cool_t: f32,
    daze_active: bool,
    daze_t: f32,
    auto_demo: bool,
    auto_timer: f32,
    rng: u64,
    wisps: Vec<CurlWisp>,
    smoke_puffs: Vec<SmokePuff>,
}

impl FireFx {
    fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ (d.as_secs().wrapping_mul(0x9E37_79B9)))
            .unwrap_or(0x517C_C1B7_2722_0A95);
        Self {
            state: FireState::Off,
            strain: 0.0,
            strain_dur: 0.42,
            ignite_t: 0.0,
            cool_t: 0.0,
            daze_active: false,
            daze_t: 0.0,
            auto_demo: false,
            auto_timer: 0.0,
            rng: seed | 1,
            wisps: Vec::with_capacity(12),
            smoke_puffs: Vec::with_capacity(8),
        }
    }

    fn start_morph_to_fire(&mut self) {
        if self.state == FireState::Off || self.state == FireState::Cooling {
            self.state = FireState::Straining;
            self.strain = 0.0;
            self.strain_dur = 0.42;
            self.daze_active = false;
            self.daze_t = 0.0;
        }
    }

    /// Snuffs the flame down into a pure matte-black lump of charcoal with lazy rising smoke
    /// and a comical blank dazed stare!
    fn extinguish(&mut self, hero: &mut FluidHero) {
        if self.state == FireState::Off || self.state == FireState::Cooling {
            return;
        }
        self.state = FireState::Cooling;
        self.cool_t = 0.0;
        self.strain = 0.0;
        self.daze_active = true;
        self.daze_t = 0.0;
        self.wisps.clear();

        // Subtle deflating slump onto the floor (loses fiery buoyancy -> heavy charcoal settle)
        let c = hero.centroid();
        let r = hero.radius;
        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            hero.vel[i].x *= 0.45;
            hero.vel[i].y = hero.vel[i].y * 0.35 + 78.0 + (rel.y / r.max(1.0)).max(0.0) * 35.0;
        }
        hero.impact_squint = 0.0;

        self.rng ^= (hero.time.to_bits() as u64).wrapping_mul(0x94D0_49BB_1331_11EB);

        // Soft feathered billowing smoke clouds puffing upward off the dying embers
        self.smoke_puffs.clear();
        let puff_angles = [-2.40f32, -1.85, -1.28, -0.72];
        for base_ang in puff_angles {
            let ang = base_ang + rand_range(&mut self.rng, -0.22, 0.22);
            let dist = r * rand_range(&mut self.rng, 0.55, 0.88);
            let spd = rand_range(&mut self.rng, 24.0, 48.0);
            self.smoke_puffs.push(SmokePuff {
                pos: c.add(Vec2::new(ang.cos() * dist, ang.sin() * dist - r * 0.18)),
                vel: Vec2::new(ang.cos() * spd, ang.sin() * spd - rand_range(&mut self.rng, 38.0, 68.0)),
                r0: rand_range(&mut self.rng, 10.0, 14.0),
                r1: rand_range(&mut self.rng, 22.0, 32.0),
                lobe_ang: rand_range(&mut self.rng, 0.0, std::f32::consts::TAU),
                delay: rand_range(&mut self.rng, 0.00, 0.10),
                age: 0.0,
                max_age: rand_range(&mut self.rng, 0.62, 0.92),
            });
        }
    }

    fn cancel_instant(&mut self) {
        self.state = FireState::Off;
        self.strain = 0.0;
        self.ignite_t = 0.0;
        self.cool_t = 0.0;
        self.daze_active = false;
        self.daze_t = 0.0;
        self.wisps.clear();
        self.smoke_puffs.clear();
    }

    fn daze_amount(&self) -> f32 {
        if !self.daze_active {
            return 0.0;
        }
        let t = self.daze_t;
        if t < 0.12 {
            (t / 0.12).clamp(0.0, 1.0)
        } else if t < 1.48 {
            1.0
        } else if t < 1.78 {
            let u = (t - 1.48) / 0.30;
            (1.0 - u * u * (3.0 - 2.0 * u)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn cool_progress(&self) -> f32 {
        if self.state == FireState::Cooling {
            self.cool_t.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn flame_mix(&self) -> f32 {
        match self.state {
            FireState::Off | FireState::Straining => 0.0,
            FireState::Igniting => (self.ignite_t * 6.0).min(1.0),
            FireState::Burning => 1.0,
            FireState::Cooling => (1.0 - self.cool_t).max(0.0),
        }
    }

    /// Explosive burst overshoot -> crisp elastic snap-back to steady flame!
    /// Returns (swell_x, swell_y, burst_flare).
    fn flame_burst_profile(&self) -> (f32, f32, f32) {
        match self.state {
            FireState::Igniting => {
                let t = self.ignite_t.clamp(0.0, 1.0);
                // Fast snap open (0..0.15 -> 1.82x burst!) then elastic shrink with slight 0.91x undershoot -> 1.0x
                let (sx, sy, flare) = if t < 0.15 {
                    let u = t / 0.15;
                    let ease = 1.0 - (1.0 - u).powi(3);
                    (0.86 + 0.92 * ease, 0.84 + 0.96 * ease, ease)
                } else {
                    let u = (t - 0.15) / 0.85;
                    // Underdamped spring decay from +0.78 -> slight -0.09 undershoot -> 0.0
                    let decay = (-u * 4.4).exp();
                    let osc = (u * std::f32::consts::TAU * 0.85).cos();
                    let sx = 1.0 + 0.78 * decay * osc;
                    let sy = 1.0 + 0.80 * decay * osc;
                    let flare = (1.0 - u).powf(1.9);
                    (sx, sy, flare)
                };
                (sx, sy, flare)
            }
            _ => (1.0, 1.0, 0.0),
        }
    }

    fn apply_strain_tremor(&self, hero: &mut FluidHero, dt: f32) {
        let p = self.strain;
        let c = hero.centroid();
        let tremor_amp = (0.25 + p * p) * 5.2;
        let jitter_x = (hero.time * 74.0).sin() * tremor_amp + (hero.time * 123.0).cos() * tremor_amp * 0.45;
        let jitter_y = (hero.time * 91.0).cos() * tremor_amp * 0.40;

        for i in 0..N_VERTS {
            let rel = hero.pos[i].sub(c);
            let local_vib = (hero.time * 88.0 + i as f32 * 1.7).sin() * tremor_amp * 0.55;
            hero.vel[i].x += (-rel.x * 2.2 * p + (jitter_x + local_vib) * 28.0) * dt;
            hero.vel[i].y += (155.0 * p - rel.y * 1.6 * p + jitter_y * 22.0) * dt;
            if hero.pos[i].y > FLOOR_Y {
                hero.pos[i].y = FLOOR_Y;
            }
        }
        hero.impact_squint = (0.55 + p * 0.45).min(1.0);
    }

    fn trigger_ignition(&mut self, hero: &mut FluidHero) {
        self.state = FireState::Igniting;
        self.ignite_t = 0.0;
        self.strain = 0.0;
        hero.impact_squint = 0.0;
        hero.double_jump_pop = 0.9;

        // Pure physical radial burst + buoyant hop into flame
        let c = hero.centroid();
        let r = hero.radius;
        for i in 0..N_VERTS {
            let d = hero.pos[i].sub(c);
            let l = d.len().max(1.0);
            let n = d.scale(1.0 / l);
            hero.vel[i].x += n.x * 235.0;
            hero.vel[i].y += n.y * 215.0 - 250.0;
        }

        // Throw out 3..5 organically randomized, variably sized & shaped curled flame tongues!
        self.wisps.clear();
        // Mix hero time into RNG so every ignition looks genuinely different
        self.rng ^= (hero.time.to_bits() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let count_roll = next_rand(&mut self.rng);
        let count = if count_roll < 0.22 {
            3usize
        } else if count_roll < 0.78 {
            4usize
        } else {
            5usize
        };

        // Pick non-clumping random launch angles across the upper burst hemisphere (-2.72..-0.40)
        let mut angles: Vec<f32> = Vec::with_capacity(count);
        for _ in 0..count {
            let mut chosen = rand_range(&mut self.rng, -2.72, -0.40);
            for _ in 0..16 {
                let cand = rand_range(&mut self.rng, -2.72, -0.40);
                // Keep a tiny clearance from dead-center top peak (-1.57) so curls read clearly outside it
                let too_center = (cand + std::f32::consts::FRAC_PI_2).abs() < 0.16;
                let too_close = angles.iter().any(|&a| (a - cand).abs() < 0.36);
                if !too_center && !too_close {
                    chosen = cand;
                    break;
                }
            }
            angles.push(chosen);
        }

        for (idx, ang) in angles.into_iter().enumerate() {
            // Deliberate big-vs-tiny size variety in every burst!
            let is_accent_small = idx >= 2 || next_rand(&mut self.rng) < 0.45;
            let size_scale = if is_accent_small {
                rand_range(&mut self.rng, 0.56, 0.92)
            } else {
                rand_range(&mut self.rng, 0.95, 1.32)
            };

            let start_mult = rand_range(&mut self.rng, 1.02, 1.56);
            let travel_mult = rand_range(&mut self.rng, 0.65, 1.32);
            let rise_mult = rand_range(&mut self.rng, 0.36, 0.88);
            let y_bias = rand_range(&mut self.rng, -0.42, 0.04) * r;
            let x_jitter = rand_range(&mut self.rng, -0.14, 0.14) * r;

            // Bias curl direction naturally upward, with ~30% chance of playful opposite twist
            let natural_sign = if ang < -std::f32::consts::FRAC_PI_2 { 1.0 } else { -1.0 };
            let curl_sign = if next_rand(&mut self.rng) < 0.70 {
                natural_sign
            } else {
                -natural_sign
            };

            // Mix 3 organic curl archetypes: tight spiral, sweeping S-hook, or open airy comma-curl
            let arch = next_rand(&mut self.rng);
            let (total_rad, radial_exp, s_wobble, tail_pull) = if arch < 0.42 {
                // Tight fiddlehead spiral curl
                (
                    rand_range(&mut self.rng, 4.9, 6.2),
                    rand_range(&mut self.rng, 0.78, 1.02),
                    rand_range(&mut self.rng, -0.18, 0.18),
                    rand_range(&mut self.rng, 0.35, 0.72),
                )
            } else if arch < 0.74 {
                // Sinuous S-wave flame lick with curled tip
                (
                    rand_range(&mut self.rng, 3.8, 5.1),
                    rand_range(&mut self.rng, 0.88, 1.18),
                    curl_sign * rand_range(&mut self.rng, 0.25, 0.52),
                    rand_range(&mut self.rng, 0.65, 1.15),
                )
            } else {
                // Open breezy flame comma scroll
                (
                    rand_range(&mut self.rng, 4.2, 5.4),
                    rand_range(&mut self.rng, 0.62, 0.85),
                    rand_range(&mut self.rng, -0.28, 0.28),
                    rand_range(&mut self.rng, 0.25, 0.58),
                )
            };

            let coil_r = 13.0 * size_scale;
            let width = rand_range(&mut self.rng, 5.6, 8.0) * size_scale.powf(0.85);
            let aspect_x = rand_range(&mut self.rng, 0.78, 1.24);
            let aspect_y = rand_range(&mut self.rng, 0.78, 1.24);
            let belly_pos = rand_range(&mut self.rng, 0.18, 0.42);
            let spin_rate = rand_range(&mut self.rng, 0.90, 2.05);
            let phi_offset = rand_range(&mut self.rng, 0.15, 0.95);
            let delay = rand_range(&mut self.rng, 0.00, 0.065);
            let max_age = rand_range(&mut self.rng, 0.36, 0.56);

            self.wisps.push(CurlWisp {
                origin: c.add(Vec2::new(
                    ang.cos() * r * start_mult + x_jitter,
                    ang.sin() * r * start_mult + y_bias,
                )),
                launch_angle: ang,
                curl_sign,
                travel: r * travel_mult,
                rise: r * rise_mult,
                coil_r,
                aspect_x,
                aspect_y,
                total_rad,
                radial_exp,
                s_wobble,
                tail_pull,
                belly_pos,
                spin_rate,
                phi_offset,
                width,
                delay,
                age: 0.0,
                max_age,
            });
        }
    }

    fn update(&mut self, dt: f32, hero: &mut FluidHero) {
        if self.auto_demo {
            self.auto_timer = (self.auto_timer + dt) % 6.60;
            let t = self.auto_timer;
            if t < 0.70 {
                self.state = FireState::Off;
                self.strain = 0.0;
            } else if t < 1.85 {
                self.state = FireState::Straining;
                self.daze_active = false;
                self.strain = ((t - 0.70) / 1.15).clamp(0.0, 1.0);
                self.apply_strain_tremor(hero, dt);
            } else if t < 2.33 {
                if self.state != FireState::Igniting && self.state != FireState::Burning {
                    self.trigger_ignition(hero);
                }
                self.ignite_t = ((t - 1.85) / 0.48).clamp(0.0, 1.0);
            } else if t < 4.35 {
                self.state = FireState::Burning;
            } else if t < 4.93 {
                if self.state != FireState::Cooling {
                    self.extinguish(hero);
                }
                self.cool_t = ((t - 4.35) / 0.58).clamp(0.0, 1.0);
            } else {
                self.state = FireState::Off;
                self.cool_t = 0.0;
            }
        } else {
            match self.state {
                FireState::Off => {}
                FireState::Straining => {
                    self.strain = (self.strain + dt / self.strain_dur.max(0.15)).min(1.0);
                    self.apply_strain_tremor(hero, dt);
                    if self.strain >= 1.0 {
                        self.trigger_ignition(hero);
                    }
                }
                FireState::Igniting => {
                    self.ignite_t += dt / 0.48;
                    if self.ignite_t >= 1.0 {
                        self.state = FireState::Burning;
                        self.ignite_t = 1.0;
                    }
                }
                FireState::Burning => {}
                FireState::Cooling => {
                    self.cool_t += dt / 0.68;
                    if self.cool_t >= 1.0 {
                        self.state = FireState::Off;
                        self.cool_t = 0.0;
                    }
                }
            }
        }

        // Update extinguished daze expression + slow comical wake-up blink
        if self.daze_active {
            self.daze_t += dt;
            if self.daze_t < 0.14 {
                // Quick startled blink at the moment of extinguishing
                let u = self.daze_t / 0.14;
                hero.blink_amount = (u * std::f32::consts::PI).sin() * 0.72;
            } else if self.daze_t > 1.38 && self.daze_t < 1.66 {
                // Slow delayed wake-up blink before snapping back to cheerful round eyes!
                let u = (self.daze_t - 1.38) / 0.28;
                hero.blink_amount = (u * std::f32::consts::PI).sin();
            }
            if self.daze_t >= 1.82 {
                self.daze_active = false;
                self.daze_t = 0.0;
            }
        }

        for sf in &mut self.smoke_puffs {
            sf.age += dt;
            if sf.age > sf.delay {
                sf.pos = sf.pos.add(sf.vel.scale(dt));
                sf.vel.x *= (1.0 - dt * 2.2).max(0.0);
                sf.vel.y = sf.vel.y * (1.0 - dt * 1.1).max(0.0) - 22.0 * dt;
            }
        }
        self.smoke_puffs.retain(|sf| sf.age < sf.delay + sf.max_age);

        for w in &mut self.wisps {
            w.age += dt;
        }
        self.wisps.retain(|w| w.age < w.delay + w.max_age);
    }
}

fn form_name(form: HeroForm) -> &'static str {
    match form {
        HeroForm::Origin => "Origin",
        HeroForm::Fire => "Fire",
        HeroForm::Water => "Water",
        HeroForm::Wind => "Wind",
        HeroForm::Earth => "Earth",
    }
}

fn material_for_form(form: HeroForm) -> FluidMaterial {
    match form {
        HeroForm::Origin | HeroForm::Fire => FluidMaterial::ORIGIN_GEL,
        HeroForm::Water => FluidMaterial::WATER,
        HeroForm::Wind => FluidMaterial::WIND_CLOUD,
        HeroForm::Earth => FluidMaterial::STONE_BLOCK,
    }
}

fn stick_dir_from_vec(x: f32, y: f32, deadzone: f32) -> Option<StickDir> {
    if x * x + y * y < deadzone * deadzone {
        return None;
    }
    if x.abs() > y.abs() {
        if x < 0.0 {
            Some(StickDir::Left)
        } else {
            Some(StickDir::Right)
        }
    } else if y < 0.0 {
        Some(StickDir::Up)
    } else {
        Some(StickDir::Down)
    }
}

#[cfg(target_os = "emscripten")]
fn browser_framebuffer() -> (i32, i32) {
    unsafe extern "C" {
        fn el_screen_pixels(axis: i32) -> i32;
    }
    unsafe { (el_screen_pixels(0), el_screen_pixels(1)) }
}

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn update_window_title(form: HeroForm, fire: &FireFx, dark_bg: bool) {
    if KMS || cfg!(target_os = "emscripten") {
        return;
    }
    let mode = if fire.auto_demo { "Auto Demo" } else { "Interactive" };
    let bg = if dark_bg { "Dark" } else { "Light" };
    let title = format!(
        "Elements Hero Lab | {} · Hold R1(E)+R-Stick/Arrows Morph · Hold B(J) Origin · V {} · T {}",
        form_name(form),
        mode,
        bg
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
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        println!("element {version}");
        return;
    }

    let capture = std::env::var("ELEMENT_CAPTURE").ok();
    let capture_t: f32 = std::env::var("HERO_CAPTURE_TIME")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3.0);
    let asked = env_size("ELEMENT_WINDOW");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS && !cfg!(target_os = "emscripten") {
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
        #[cfg(not(target_os = "emscripten"))]
        let (w, h) = if KMS {
            (0, 0)
        } else {
            asked.unwrap_or((960, 720))
        };
        #[cfg(target_os = "emscripten")]
        let (w, h) = browser_framebuffer();
        ffi::InitWindow(w, h, c"Elements".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("element: failed to open graphics window");
            std::process::exit(1);
        }
        let mut batch = Box::new(ffi::rlLoadRenderBatch(32, 8192));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS && !cfg!(target_os = "emscripten") {
            ffi::SetWindowMinSize(320, 240);
        }
        batch
    };

    let mut controls = input::Controls::new();
    let v0 = viewport();
    let mut active_form = HeroForm::Origin;
    let mut hero = FluidHero::new(material_for_form(active_form), v0.virtual_w * 0.5, FLOOR_Y, 44.0);
    let mut fire = FireFx::new();
    let mut water = WaterFx::new();
    let mut wind = WindFx::new();
    let mut earth = EarthFx::new();
    let mut hud = ComboHud::new();
    let mut b_hold_t: f32 = 0.0;
    let mut b_was_down = false;
    let mut b_reverted_this_hold = false;
    let mut dark_bg = std::env::var("HERO_DARK_BG").is_ok_and(|v| v == "1");
    let capture_hud = std::env::var("HERO_CAPTURE_HUD").ok();
    let capture_water = std::env::var("HERO_CAPTURE_WATER").is_ok_and(|v| v == "1");
    let capture_wind = std::env::var("HERO_CAPTURE_WIND").is_ok_and(|v| v == "1");
    let capture_earth = std::env::var("HERO_CAPTURE_EARTH").is_ok_and(|v| v == "1");
    let capture_earth_crumble = std::env::var("HERO_CAPTURE_EARTH_CRUMBLE").is_ok_and(|v| v == "1");
    let capture_revert = std::env::var("HERO_CAPTURE_REVERT").is_ok_and(|v| v == "1");
    let capture_fire = std::env::var("HERO_CAPTURE_FIRE").is_ok_and(|v| v == "1");
    update_window_title(active_form, &fire, dark_bg);

    if capture.is_some() {
        if capture_water {
            active_form = HeroForm::Water;
            water.start_morph_to_water(&mut hero);
        } else if capture_wind {
            active_form = HeroForm::Wind;
            wind.start_morph_to_wind(&mut hero);
        } else if capture_earth {
            active_form = HeroForm::Earth;
            earth.start_morph_to_earth(&mut hero);
        } else if capture_fire {
            active_form = HeroForm::Fire;
            fire.start_morph_to_fire();
        } else {
            fire.auto_demo = true;
        }
        let capture_move: f32 = std::env::var("HERO_CAPTURE_MOVE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let steps = (capture_t * 60.0).round() as usize;
        let mut reverted = false;
        for step_i in 0..steps {
            if (capture_earth_crumble || capture_revert) && !reverted && step_i == 72 {
                match active_form {
                    HeroForm::Fire => fire.extinguish(&mut hero),
                    HeroForm::Water => water.condense_to_origin(&mut hero),
                    HeroForm::Wind => wind.deflate_to_origin(&mut hero),
                    HeroForm::Earth => earth.crumble_to_origin(&mut hero),
                    HeroForm::Origin => {}
                }
                active_form = HeroForm::Origin;
                hero.mat = material_for_form(active_form);
                reverted = true;
            }
            fire.update(1.0 / 60.0, &mut hero);
            water.update(1.0 / 60.0, &mut hero, FLOOR_Y);
            if wind.update(1.0 / 60.0, &mut hero, FLOOR_Y) {
                active_form = HeroForm::Origin;
            }
            earth.update(1.0 / 60.0, &mut hero, FLOOR_Y);
            let mx = if step_i > 70 { capture_move } else { 0.0 };
            hero.step(
                1.0 / 60.0,
                HeroControl {
                    move_x: mx,
                    jump_pressed: false,
                    jump_held: false,
                },
                FLOOR_Y,
                16.0,
                v0.virtual_w - 16.0,
            );
        }
        if !capture_water && !capture_wind && !capture_earth && fire.flame_mix() > 0.05 {
            active_form = HeroForm::Fire;
        }
        if let Some(mode) = capture_hud.as_deref() {
            match mode {
                "r1" => {
                    for _ in 0..24 {
                        hud.update(1.0 / 60.0, true, false, 0.0, Some(StickDir::Up), active_form != HeroForm::Origin);
                    }
                }
                "b" => {
                    active_form = HeroForm::Fire;
                    for _ in 0..24 {
                        hud.update(1.0 / 60.0, false, true, 0.68, None, true);
                    }
                }
                _ => {}
            }
        }
    }
    let mut frames_left = capture.as_ref().map(|_| 3usize);
    let start = unsafe { ffi::GetTime() };
    #[cfg(target_os = "emscripten")]
    let mut framebuffer = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    #[cfg(target_os = "emscripten")]
    let mut reported_screen = false;

    while !unsafe { ffi::WindowShouldClose() } {
        #[cfg(target_os = "emscripten")]
        {
            let next = browser_framebuffer();
            if next != framebuffer {
                unsafe { ffi::SetWindowSize(next.0, next.1) };
                framebuffer = next;
            }
            if !reported_screen {
                unsafe extern "C" {
                    fn emscripten_run_script(script: *const std::ffi::c_char);
                }
                unsafe { emscripten_run_script(c"globalThis.elScreen('Playing', false)".as_ptr()) };
                reported_screen = true;
            }
        }
        let dt = if capture.is_some() {
            1.0 / 60.0
        } else {
            unsafe { ffi::GetFrameTime() }.min(0.05)
        };
        let now = unsafe { ffi::GetTime() } - start;
        let v = viewport();

        controls.poll(dt, now);
        let act = controls.sample_action();

        let (key_v_pressed, key_t_pressed) = if capture.is_some() || KMS {
            (false, false)
        } else {
            unsafe {
                (
                    ffi::IsKeyPressed(K::KEY_V as i32),
                    ffi::IsKeyPressed(K::KEY_T as i32),
                )
            }
        };

        let mut title_dirty = false;
        if act.restart_pressed {
            if active_form != HeroForm::Origin {
                // Pressing O while transformed triggers the proper revert-to-Origin animation (NEVER snaps!)
                match active_form {
                    HeroForm::Fire => fire.extinguish(&mut hero),
                    HeroForm::Water => water.condense_to_origin(&mut hero),
                    HeroForm::Wind => wind.deflate_to_origin(&mut hero),
                    HeroForm::Earth => earth.crumble_to_origin(&mut hero),
                    HeroForm::Origin => {}
                }
                active_form = HeroForm::Origin;
                hero.mat = material_for_form(active_form);
                b_hold_t = 0.0;
                title_dirty = true;
            } else {
                let any_reverting = fire.state == FireState::Cooling
                    || water.state == water_fx::WaterState::Condensing
                    || wind.state == WindState::Deflating
                    || earth.state == EarthState::Crumbling;
                if !any_reverting {
                    hero.reset(v.virtual_w * 0.5, FLOOR_Y);
                    fire = FireFx::new();
                    water = WaterFx::new();
                    wind = WindFx::new();
                    earth = EarthFx::new();
                    hud = ComboHud::new();
                    b_hold_t = 0.0;
                    title_dirty = true;
                }
            }
        }
        if key_v_pressed {
            fire.auto_demo = !fire.auto_demo;
            fire.auto_timer = 0.0;
            if fire.auto_demo {
                water.cancel_instant();
                wind.cancel_instant();
                earth.cancel_instant();
                active_form = HeroForm::Fire;
                hero.mat = material_for_form(HeroForm::Fire);
            }
            title_dirty = true;
        }
        if key_t_pressed {
            dark_bg = !dark_bg;
            title_dirty = true;
        }

        let r1_held = controls.down(Button::R1);
        let b_down = controls.down(Button::B)
            || (!KMS && capture.is_none() && unsafe { ffi::IsKeyDown(K::KEY_B as i32) });
        let (rx, ry) = controls.right_stick();
        let rstick_dir = stick_dir_from_vec(rx, ry, 0.45);
        // On desktop keyboard without a right-stick X axis, allow Arrows/WASD while holding R1
        let kb_combo_dir = if r1_held && rstick_dir.is_none() {
            if controls.down(Button::Up) {
                Some(StickDir::Up)
            } else if controls.down(Button::Down) {
                Some(StickDir::Down)
            } else if controls.down(Button::Left) {
                Some(StickDir::Left)
            } else if controls.down(Button::Right) {
                Some(StickDir::Right)
            } else {
                None
            }
        } else {
            None
        };
        let combo_dir = rstick_dir.or(kb_combo_dir);
        let mut b_progress: f32 = 0.0;

        if capture.is_none() {
            if r1_held || b_down {
                if fire.auto_demo {
                    fire.auto_demo = false;
                    title_dirty = true;
                }
            }

            // Combo 1: Hold R1 + Right Stick Up/Left/Right/Down -> Transform into 4 elemental forms
            // STRICT RULE: Must be back in Origin (and finished reverting) before morphing into any element!
            let is_reverting = fire.state == FireState::Cooling
                || water.state == water_fx::WaterState::Condensing
                || wind.state == WindState::Deflating
                || earth.state == EarthState::Crumbling;
            if r1_held {
                if let Some(dir) = combo_dir {
                    if active_form == HeroForm::Origin && !is_reverting {
                        let target = dir.form();
                        if target != HeroForm::Origin {
                            active_form = target;
                            match active_form {
                                HeroForm::Fire => {
                                    water.cancel_instant();
                                    wind.cancel_instant();
                                    earth.cancel_instant();
                                    hero.mat = material_for_form(HeroForm::Fire);
                                    fire.start_morph_to_fire();
                                }
                                HeroForm::Water => {
                                    fire.cancel_instant();
                                    wind.cancel_instant();
                                    earth.cancel_instant();
                                    water.start_morph_to_water(&mut hero);
                                }
                                HeroForm::Wind => {
                                    fire.cancel_instant();
                                    water.cancel_instant();
                                    earth.cancel_instant();
                                    wind.start_morph_to_wind(&mut hero);
                                }
                                HeroForm::Earth => {
                                    fire.cancel_instant();
                                    water.cancel_instant();
                                    wind.cancel_instant();
                                    earth.start_morph_to_earth(&mut hero);
                                }
                                HeroForm::Origin => {}
                            }
                            title_dirty = true;
                        }
                    } else if active_form != HeroForm::Origin {
                        // Already transformed -> block direct cross-form jump and wordlessly cue Hold-B ORIGIN!
                        hud.trigger_b_hint();
                    }
                }
            }

            // Combo 2: Hold B (0.45s) while transformed -> Return to Origin black orb
            const B_HOLD_DUR: f32 = 0.45;
            if active_form != HeroForm::Origin {
                if b_down {
                    if !b_reverted_this_hold {
                        b_hold_t = (b_hold_t + dt).min(B_HOLD_DUR);
                        if b_hold_t >= B_HOLD_DUR {
                            b_reverted_this_hold = true;
                            b_hold_t = 0.0;
                            match active_form {
                                HeroForm::Fire => fire.extinguish(&mut hero),
                                HeroForm::Water => water.condense_to_origin(&mut hero),
                                HeroForm::Wind => wind.deflate_to_origin(&mut hero),
                                HeroForm::Earth => earth.crumble_to_origin(&mut hero),
                                HeroForm::Origin => {
                                    fire.cancel_instant();
                                    water.cancel_instant();
                                    wind.cancel_instant();
                                    earth.cancel_instant();
                                }
                            }
                            active_form = HeroForm::Origin;
                            hero.mat = material_for_form(active_form);
                            title_dirty = true;
                        }
                    }
                } else {
                    if b_was_down && !b_reverted_this_hold && b_hold_t > 0.01 && b_hold_t < B_HOLD_DUR {
                        // Brief tap on B cues the Hold-B ring visually without text
                        hud.trigger_b_hint();
                    }
                    b_hold_t = 0.0;
                    b_reverted_this_hold = false;
                }
            } else {
                b_hold_t = 0.0;
                if !b_down {
                    b_reverted_this_hold = false;
                }
            }
            b_was_down = b_down;

            b_progress = if b_down && active_form != HeroForm::Origin && !b_reverted_this_hold {
                (b_hold_t / B_HOLD_DUR).clamp(0.0, 1.0)
            } else {
                0.0
            };
            hud.update(
                dt,
                r1_held,
                b_down && !b_reverted_this_hold,
                b_progress,
                combo_dir,
                active_form != HeroForm::Origin,
            );

            fire.update(dt, &mut hero);
            water.update(dt, &mut hero, FLOOR_Y);
            if wind.update(dt, &mut hero, FLOOR_Y) {
                active_form = HeroForm::Origin;
                title_dirty = true;
            }
            earth.update(dt, &mut hero, FLOOR_Y);
            // Suppress arrow-key walking only while using keyboard D-pad as R1 combo fallback
            let suppress_kb_move = r1_held && kb_combo_dir.is_some();
            let ctrl = HeroControl {
                move_x: if suppress_kb_move { 0.0 } else { act.move_x },
                jump_pressed: if suppress_kb_move {
                    false
                } else {
                    act.jump_pressed || controls.pressed(Button::Up)
                },
                jump_held: if suppress_kb_move {
                    false
                } else {
                    act.jump_held || controls.down(Button::Up)
                },
            };
            hero.step(dt, ctrl, FLOOR_Y, 16.0, v.virtual_w - 16.0);
        }

        if title_dirty {
            update_window_title(active_form, &fire, dark_bg);
        }

        let (contour, raw_center, _) = hero.sample_bspline_contour(FLOOR_Y, 6);
        let aa_px = 1.15 / v.scale.max(0.5);

        let hold_revert_jitter = if b_progress > 0.02 {
            let a = b_progress * b_progress * 2.0;
            Vec2::new((hero.time * 88.0).sin() * a, (hero.time * 104.0).cos() * a * 0.45)
        } else {
            Vec2::default()
        };
        let strain_jitter = if fire.state == FireState::Straining {
            let a = (0.35 + fire.strain * fire.strain) * 2.6;
            Vec2::new((hero.time * 78.0).sin() * a, (hero.time * 96.0).cos() * a * 0.45)
        } else if wind.state == WindState::Straining {
            wind.strain_jitter(hero.time)
        } else if earth.state == EarthState::Straining {
            earth.strain_jitter(hero.time)
        } else {
            water.strain_jitter(hero.time)
        }
        .add(hold_revert_jitter);
        let shake = earth.impact_shake(hero.time);
        let center = raw_center.add(strain_jitter);
        let shifted: Vec<Vec2> = contour.iter().map(|p| p.add(strain_jitter)).collect();
        let flame_mix = fire.flame_mix();
        let (swell_x, swell_y, burst_flare) = fire.flame_burst_profile();
        let mv = hero.mean_vel();

        let bg_col = if dark_bg { rgb(18, 18, 26) } else { WHITE };
        let floor_col = if dark_bg { rgb(38, 36, 48) } else { BLACK };

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(bg_col);
            let mut cam = camera_for_screen(v);
            cam.offset.x += shake.x * v.scale;
            cam.offset.y += shake.y * v.scale;
            ffi::BeginMode2D(cam);

            rect_fill(-12.0, FLOOR_Y, v.virtual_w + 24.0, v.virtual_h - FLOOR_Y + 24.0, floor_col);

            let cool_p = fire.cool_progress();
            let daze = fire.daze_amount();
            let water_mix = water.water_mix();
            let wind_mix = wind.wind_mix();
            let stone_mix = earth.stone_mix();
            let wind_eye_dark = rgb(24, 34, 46);

            if stone_mix > 0.01 && earth.state != EarthState::Crumbling {
                // Crack-free Style #6 Hardened Iron-Umber Stone Block + crisp pure white 2.5D Grok eyes
                let eye_center = earth.draw_body(&hero, center, FLOOR_Y, aa_px);
                draw_25d_grok_eyes_ex(&hero, eye_center, FLOOR_Y, daze, aa_px);
            } else if wind_mix > 0.01 && wind.state != WindState::Deflating {
                // Style #3 Popcorn Puff Cloud + dark-charcoal 2.5D Grok eyes + BotW stamina ring
                wind.draw_body(center, mv, hero.radius, hero.time, dark_bg);
                let eye_col = lerp_c(WHITE, wind_eye_dark, wind_mix);
                draw_25d_grok_eyes_colored(&hero, center, FLOOR_Y, daze, eye_col, aa_px);
            } else if water_mix > 0.01 {
                water.draw_drops(aa_px);
                water.draw_body(
                    &shifted,
                    center,
                    mv,
                    hero.radius,
                    hero.time,
                    FLOOR_Y,
                    aa_px,
                );
                draw_25d_grok_eyes_ex(&hero, center, FLOOR_Y, daze, aa_px);
            } else if flame_mix > 0.01 && cool_p <= 0.001 {
                for w in &fire.wisps {
                    draw_curl_wisp(w, aa_px);
                }
                draw_gradient_flame(
                    &shifted,
                    center,
                    mv,
                    hero.radius,
                    hero.time,
                    flame_mix,
                    swell_x,
                    swell_y,
                    burst_flare,
                    0.0,
                    aa_px,
                );
                draw_25d_grok_eyes_ex(&hero, center, FLOOR_Y, daze, aa_px);
            } else {
                // Pure smooth body (zero surface texture!): when Fire cools, Wind deflates, or Earth crumbles,
                // the solid matte black Origin orb emerges smoothly (scaled & faded in — ZERO 1-frame snap!)
                let origin_rev = if wind.state == WindState::Deflating {
                    wind.origin_reveal()
                } else if earth.state == EarthState::Crumbling {
                    earth.origin_reveal()
                } else {
                    1.0
                };
                let origin_scale = 0.68 + 0.32 * origin_rev;
                let reveal_poly: Vec<Vec2> = if origin_scale < 0.995 {
                    shifted.iter().map(|p| center.lerp(*p, origin_scale)).collect()
                } else {
                    shifted.clone()
                };
                let body_col = Color {
                    a: (origin_rev * 255.0).round() as u8,
                    ..BLACK
                };
                let rim_col = if dark_bg {
                    rgba(255, 255, 255, (origin_rev * 70.0).round() as u8)
                } else {
                    rgba(255, 255, 255, (origin_rev * 255.0).round() as u8)
                };
                if origin_rev > 0.01 {
                    draw_aa_expanded_polygon(center, &reveal_poly, 1.3 / v.scale.max(1.0) + 0.5, rim_col, aa_px);
                    draw_aa_polygon(center, &reveal_poly, body_col, aa_px);
                }

                if cool_p > 0.001 && flame_mix > 0.01 {
                    draw_gradient_flame(
                        &shifted,
                        center,
                        mv,
                        hero.radius,
                        hero.time,
                        flame_mix,
                        swell_x,
                        swell_y,
                        0.0,
                        cool_p,
                        aa_px,
                    );
                }
                if wind.state == WindState::Deflating || wind_mix > 0.01 {
                    wind.draw_body(center, mv, hero.radius, hero.time, dark_bg);
                }
                if earth.state == EarthState::Crumbling && stone_mix > 0.01 {
                    earth.draw_body(&hero, center, FLOOR_Y, aa_px);
                }
                let eye_col = if wind.state == WindState::Deflating {
                    lerp_c(wind_eye_dark, WHITE, origin_rev)
                } else {
                    WHITE
                };
                draw_25d_grok_eyes_colored(&hero, center, FLOOR_Y, daze, eye_col, aa_px);
            }

                // Condensing/splashing water drops, stone impact dust & crumbling rock chunks
                if water_mix <= 0.01 {
                    water.draw_drops(aa_px);
                }
                earth.draw_fx(dark_bg, aa_px);

            // Zelda: Breath of the Wild circular stamina countdown ring beside the hero!
            wind.draw_stamina_ring(center, hero.radius, hero.time, v.virtual_w, dark_bg, aa_px);

            // Soft billowing snuff-out smoke puffs drift cleanly in front of the extinguishing body
            for sf in &fire.smoke_puffs {
                draw_smoke_puff(sf, aa_px);
            }

            // Pure-fade left-side R36S translucent grey combo prompt (hidden while idle/moving)
            hud.draw(active_form, aa_px);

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

#[cfg(test)]
mod hero_lab_tests {
    use super::*;

    #[test]
    fn water_morph_then_walk_has_zero_floor_gap() {
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut water = WaterFx::new();
        water.start_morph_to_water(&mut hero);
        let dt = 1.0 / 60.0;
        for step_i in 0..102 {
            water.update(dt, &mut hero, FLOOR_Y);
            let mx = if step_i > 70 { 1.0 } else { 0.0 };
            hero.step(
                dt,
                HeroControl {
                    move_x: mx,
                    jump_pressed: false,
                    jump_held: false,
                },
                FLOOR_Y,
                16.0,
                624.0,
            );
        }
        let (contour, _, _) = hero.sample_bspline_contour(FLOOR_Y, 6);
        let (min_x, max_x, _, _) = hero.bounds();
        let m = contour.len();
        let mut max_base_gap = 0.0f32;
        let mut worst = Vec2::default();
        for i in 0..m {
            let p = contour[i];
            let prev = contour[(i + m - 1) % m];
            let next = contour[(i + 1) % m];
            let frac_x = (p.x - min_x) / (max_x - min_x).max(1.0);
            if next.x < prev.x && frac_x > 0.08 && frac_x < 0.92 {
                let gap = (FLOOR_Y - p.y).max(0.0);
                if gap > max_base_gap {
                    max_base_gap = gap;
                    worst = p;
                }
            }
        }
        assert!(
            max_base_gap < 1.2,
            "Water morph+walk has floor gap {max_base_gap:.2}px at ({:.1},{:.1})!",
            worst.x,
            worst.y
        );

        // Now release input -> stop & settle for 45 frames -> verify ZERO contour tremble while gently squirming!
        let idle = HeroControl { move_x: 0.0, jump_pressed: false, jump_held: false };
        for _ in 0..45 {
            water.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        let (mut c_prev2, _, _) = hero.sample_bspline_contour(FLOOR_Y, 6);
        water.update(dt, &mut hero, FLOOR_Y);
        hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        let (mut c_prev1, _, _) = hero.sample_bspline_contour(FLOOR_Y, 6);
        let mut max_contour_accel = 0.0f32;
        for _ in 0..240 {
            water.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
            let (c_cur, _, _) = hero.sample_bspline_contour(FLOOR_Y, 6);
            for i in 0..c_cur.len() {
                let ax = c_cur[i].x - 2.0 * c_prev1[i].x + c_prev2[i].x;
                let ay = c_cur[i].y - 2.0 * c_prev1[i].y + c_prev2[i].y;
                max_contour_accel = max_contour_accel.max((ax * ax + ay * ay).sqrt());
            }
            c_prev2 = c_prev1;
            c_prev1 = c_cur;
        }
        assert!(
            max_contour_accel < 0.12,
            "Water puddle contour trembled at idle after walking! max_contour_accel={max_contour_accel:.4} px/frame^2"
        );
    }

    #[test]
    fn wind_pop_morph_floats_and_expires_to_origin() {
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut wind = WindFx::new();
        wind.start_morph_to_wind(&mut hero);
        let dt = 1.0 / 60.0;
        let idle = HeroControl { move_x: 0.0, jump_pressed: false, jump_held: false };

        // 1. Strain phase (0.30s -> still compact straining black orb)
        for _ in 0..18 {
            assert!(!wind.update(dt, &mut hero, FLOOR_Y));
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        assert_eq!(wind.state, WindState::Straining);

        // 2. Pop! (0.50s -> popcorn pop launches upward off floor into Wind Cloud!)
        for _ in 0..16 {
            wind.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        assert!(matches!(wind.state, WindState::Popping | WindState::Floating));
        assert!(
            hero.centroid().y < FLOOR_Y - 60.0,
            "Popcorn pop should launch Wind cloud buoyantly upward, got y={:.1}",
            hero.centroid().y
        );
        assert!(wind.stamina > 0.80 && wind.stamina < 1.0);

        // 3. Drain full BotW stamina ring (~6.8s) -> must auto-deflate back to Origin Gel!
        let mut expired = false;
        for _ in 0..420 {
            if wind.update(dt, &mut hero, FLOOR_Y) {
                expired = true;
                break;
            }
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        assert!(expired, "Wind form stamina countdown must expire back to Origin");
        assert_eq!(wind.state, WindState::Deflating);
        assert!(hero.mat.gravity_scale > 0.8, "Expired Wind must restore Origin gravity");
    }

    #[test]
    fn earth_petrify_slams_and_crumbles_back_to_origin() {
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut earth = EarthFx::new();
        earth.start_morph_to_earth(&mut hero);
        let dt = 1.0 / 60.0;
        let idle = HeroControl { move_x: 0.0, jump_pressed: false, jump_held: false };

        // 1. Strain phase (0.30s -> still compact straining black orb)
        for _ in 0..18 {
            earth.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        assert_eq!(earth.state, EarthState::Straining);

        // 2. Petrify! (0.60s -> heavy Stone Block with gravity > 2.0 & impact squash)
        for _ in 0..20 {
            earth.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        assert!(matches!(earth.state, EarthState::Petrifying | EarthState::Solid));
        assert!(hero.mat.gravity_scale > 2.0, "Hardened Stone must have heavy gravity");

        // 2b. Roll right for 40 frames -> stone boulder must genuinely rotate clockwise (no-slip rolling!)
        let roll_right = HeroControl { move_x: 1.0, jump_pressed: false, jump_held: false };
        let angle_before = earth.roll_angle;
        for _ in 0..40 {
            earth.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, roll_right, FLOOR_Y, 16.0, 624.0);
        }
        assert!(
            earth.roll_angle - angle_before > 1.2,
            "Earth stone boulder must physically roll when moving! d_angle={:.2}",
            earth.roll_angle - angle_before
        );

        // 3. Crumble back to Origin -> restores Origin Gel physics cleanly!
        earth.crumble_to_origin(&mut hero);
        assert_eq!(earth.state, EarthState::Crumbling);
        assert!(hero.mat.gravity_scale < 1.5, "Crumble must restore Origin gravity");
        for _ in 0..45 {
            earth.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        assert_eq!(earth.state, EarthState::Off);
    }

    #[test]
    fn all_four_forms_play_revert_to_origin_animations() {
        let dt = 1.0 / 60.0;
        let idle = HeroControl { move_x: 0.0, jump_pressed: false, jump_held: false };

        // 1. Fire -> extinguish -> Cooling with smoke puffs & dazed eyes!
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut fire = FireFx::new();
        fire.start_morph_to_fire();
        for _ in 0..45 {
            fire.update(dt, &mut hero);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        fire.extinguish(&mut hero);
        assert_eq!(fire.state, FireState::Cooling);
        assert!(!fire.smoke_puffs.is_empty(), "Fire extinguish must emit smoke puffs");
        assert!(fire.daze_active, "Fire extinguish must trigger dazed eyes");

        // 2. Water -> condense_to_origin -> Condensing (fades aqua->black & gathers puddle)
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut water = WaterFx::new();
        water.start_morph_to_water(&mut hero);
        for _ in 0..45 {
            water.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        water.condense_to_origin(&mut hero);
        assert_eq!(water.state, water_fx::WaterState::Condensing);
        assert!(water.water_mix() > 0.9, "Water condense should fade smoothly, not snap to 0");

        // 3. Wind -> deflate_to_origin -> Deflating (dispersing cloud)
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut wind = WindFx::new();
        wind.start_morph_to_wind(&mut hero);
        for _ in 0..45 {
            wind.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        wind.deflate_to_origin(&mut hero);
        assert_eq!(wind.state, WindState::Deflating);
        assert!(wind.wind_mix() > 0.9, "Wind deflate should fade smoothly, not snap to 0");

        // 4. Earth -> crumble_to_origin -> Crumbling (dissolving stone shell + tumbling chips)
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, FLOOR_Y, 44.0);
        let mut earth = EarthFx::new();
        earth.start_morph_to_earth(&mut hero);
        for _ in 0..45 {
            earth.update(dt, &mut hero, FLOOR_Y);
            hero.step(dt, idle, FLOOR_Y, 16.0, 624.0);
        }
        earth.crumble_to_origin(&mut hero);
        assert_eq!(earth.state, EarthState::Crumbling);
        assert!(earth.stone_mix() > 0.9, "Earth crumble shell should dissolve cleanly, not vanish instantly");
    }
}
