//! Interactive 2D Viscoelastic Fluid Soft-Body Simulator (XPBD + Area Pressure +
//! Curvature Surface Tension + Shape Matching + XSPH Viscosity + Uniform Cubic B-Spline).

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
    pub fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
    pub fn scale(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        Vec2::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn rot(self, ang: f32) -> Vec2 {
        let (s, c) = ang.sin_cos();
        Vec2::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FluidMaterial {
    pub name: &'static str,
    pub viscosity: f32,
    pub surface_tension: f32,
    pub shape_memory: f32,
    pub bend_compliance: f32,
    pub gravity_scale: f32,
    pub contact_curvature: f32,
    pub wetting_adhesion: f32,
    pub floor_grip: f32,
    pub max_speed: f32,
    pub jump_speed: f32,
    pub rest_oblate: f32,
    pub sprint_lean: f32,
}

impl FluidMaterial {
    pub const ORIGIN_GEL: FluidMaterial = FluidMaterial {
        name: "Origin Gel",
        viscosity: 0.30,
        surface_tension: 0.15,
        shape_memory: 0.052,
        bend_compliance: 0.009,
        gravity_scale: 1.05,
        contact_curvature: 0.0022,
        wetting_adhesion: 0.0,
        floor_grip: 0.42,
        max_speed: 330.0,
        jump_speed: 590.0,
        rest_oblate: 1.20,
        sprint_lean: 1.0,
    };

    pub const WATER: FluidMaterial = FluidMaterial {
        name: "Water",
        viscosity: 0.014,
        surface_tension: 0.24,
        shape_memory: 0.015,
        bend_compliance: 0.055,
        gravity_scale: 1.32,
        contact_curvature: 0.0,
        wetting_adhesion: 1.0,
        floor_grip: 0.10,
        max_speed: 405.0,
        jump_speed: 625.0,
        rest_oblate: 1.88,
        sprint_lean: 1.45,
    };

    pub const WIND_CLOUD: FluidMaterial = FluidMaterial {
        name: "Wind Cloud",
        viscosity: 0.18,
        surface_tension: 0.18,
        shape_memory: 0.048,
        bend_compliance: 0.018,
        gravity_scale: 0.10,
        contact_curvature: 0.0022,
        wetting_adhesion: 0.0,
        floor_grip: 0.18,
        max_speed: 350.0,
        jump_speed: 355.0,
        rest_oblate: 1.16,
        sprint_lean: 0.85,
    };

    pub const MUD: FluidMaterial = FluidMaterial {
        name: "Mud",
        viscosity: 0.90,
        surface_tension: 0.08,
        shape_memory: 0.018,
        bend_compliance: 0.015,
        gravity_scale: 1.58,
        contact_curvature: 0.0014,
        wetting_adhesion: 0.0,
        floor_grip: 0.84,
        max_speed: 245.0,
        jump_speed: 450.0,
        rest_oblate: 1.32,
        sprint_lean: 0.80,
    };

    pub const CERAMIC: FluidMaterial = FluidMaterial {
        name: "Ceramic",
        viscosity: 0.92,
        surface_tension: 0.05,
        shape_memory: 0.38,
        bend_compliance: 0.00015,
        gravity_scale: 1.65,
        contact_curvature: 0.0045,
        wetting_adhesion: 0.0,
        floor_grip: 0.55,
        max_speed: 290.0,
        jump_speed: 480.0,
        rest_oblate: 1.03,
        sprint_lean: 0.15,
    };

    /// Heavy hardened stone boulder: massive gravity for Kirby-Stone slams, weighty rolling momentum, zero bounce.
    pub const STONE_BLOCK: FluidMaterial = FluidMaterial {
        name: "Stone Block",
        viscosity: 0.94,
        surface_tension: 0.06,
        shape_memory: 0.42,
        bend_compliance: 0.00012,
        gravity_scale: 2.55,
        contact_curvature: 0.0,
        wetting_adhesion: 0.0,
        floor_grip: 0.58,
        max_speed: 225.0,
        jump_speed: 520.0,
        rest_oblate: 1.04,
        sprint_lean: 0.14,
    };
}

pub const N_VERTS: usize = 24;

pub struct FluidHero {
    pub mat: FluidMaterial,
    pub radius: f32,
    pub pos: [Vec2; N_VERTS],
    pub prev: [Vec2; N_VERTS],
    pub vel: [Vec2; N_VERTS],
    pub rest_local: [Vec2; N_VERTS],
    pub rest_edge: f32,
    pub rest_skip2: f32,
    pub rest_area: f32,

    // Interactive state & expressive 2.5D gaze springs (critically damped, zero jitter)
    pub roll_phase: f32,
    pub face_yaw: f32,
    pub face_yaw_vel: f32,
    pub face_pitch: f32,
    pub face_pitch_vel: f32,
    pub idle_gaze_yaw: f32,
    pub idle_gaze_pitch: f32,
    pub idle_gaze_timer: f32,
    // Organic slow random idle squirm springs for wetting fluids (C2 smooth, ZERO high-freq tremble!)
    pub idle_squirm_timer: f32,
    pub idle_squirm_shift: f32,
    pub idle_squirm_shift_vel: f32,
    pub idle_squirm_shift_target: f32,
    pub idle_squirm_spread: f32,
    pub idle_squirm_spread_vel: f32,
    pub idle_squirm_spread_target: f32,
    pub idle_squirm_lobe: f32,
    pub idle_squirm_lobe_vel: f32,
    pub idle_squirm_lobe_target: f32,
    pub idle_squirm_phase: f32,
    pub puddle_theta: f32,
    pub puddle_theta_init: bool,
    // Smoothly filtered eye-anchor frame (eliminates discrete-vertex micro-jitter!)
    pub eye_half_w: f32,
    pub eye_half_h: f32,
    pub eye_lean: f32,
    pub eye_speed: f32,
    pub rng_state: u32,
    pub coyote_timer: f32,
    pub jump_buffer: f32,
    pub jump_launch_timer: f32,
    pub air_jumps_left: u8,
    pub double_jump_pop: f32,
    pub was_airborne: bool,
    pub impact_squint: f32,
    pub blink_timer: f32,
    pub blink_amount: f32,
    pub time: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct HeroControl {
    pub move_x: f32,         // -1.0..=1.0
    pub jump_pressed: bool,  // Edge trigger this frame
    pub jump_held: bool,     // Held for variable jump height
}

impl FluidHero {
    pub fn new(mat: FluidMaterial, x: f32, floor_y: f32, radius: f32) -> Self {
        let mut rest_local = [Vec2::default(); N_VERTS];
        let mut pos = [Vec2::default(); N_VERTS];
        let cy = floor_y - radius * 0.82;

        for i in 0..N_VERTS {
            let a = i as f32 * TAU / N_VERTS as f32;
            let lp = Vec2::new(a.cos() * radius, a.sin() * radius);
            rest_local[i] = lp;
            pos[i] = Vec2::new(
                x + lp.x * mat.rest_oblate,
                (cy + lp.y / mat.rest_oblate).min(floor_y),
            );
        }

        let rest_edge = rest_local[0].sub(rest_local[1]).len();
        let rest_skip2 = rest_local[0].sub(rest_local[2]).len();
        let rest_area = signed_area(&rest_local);

        Self {
            mat,
            radius,
            pos,
            prev: pos,
            vel: [Vec2::default(); N_VERTS],
            rest_local,
            rest_edge,
            rest_skip2,
            rest_area,
            roll_phase: 0.0,
            face_yaw: 0.0,
            face_yaw_vel: 0.0,
            face_pitch: -0.25,
            face_pitch_vel: 0.0,
            idle_gaze_yaw: 0.0,
            idle_gaze_pitch: -0.25,
            idle_gaze_timer: 1.4,
            idle_squirm_timer: 0.6,
            idle_squirm_shift: 0.0,
            idle_squirm_shift_vel: 0.0,
            idle_squirm_shift_target: 0.0,
            idle_squirm_spread: 0.0,
            idle_squirm_spread_vel: 0.0,
            idle_squirm_spread_target: 0.0,
            idle_squirm_lobe: 0.0,
            idle_squirm_lobe_vel: 0.0,
            idle_squirm_lobe_target: 0.0,
            idle_squirm_phase: 0.0,
            puddle_theta: 0.0,
            puddle_theta_init: false,
            eye_half_w: radius * mat.rest_oblate,
            eye_half_h: radius / mat.rest_oblate,
            eye_lean: 0.0,
            eye_speed: 0.0,
            rng_state: 0x9E37_79B9,
            coyote_timer: 0.0,
            jump_buffer: 0.0,
            jump_launch_timer: 0.0,
            air_jumps_left: 1,
            double_jump_pop: 0.0,
            was_airborne: false,
            impact_squint: 0.0,
            blink_timer: 2.2,
            blink_amount: 0.0,
            time: 0.0,
        }
    }

    pub fn reset(&mut self, x: f32, floor_y: f32) {
        let mat = self.mat;
        let r = self.radius;
        *self = Self::new(mat, x, floor_y, r);
    }

    pub fn centroid(&self) -> Vec2 {
        let mut s = Vec2::default();
        for p in &self.pos {
            s = s.add(*p);
        }
        s.scale(1.0 / N_VERTS as f32)
    }

    pub fn mean_vel(&self) -> Vec2 {
        let mut s = Vec2::default();
        for v in &self.vel {
            s = s.add(*v);
        }
        s.scale(1.0 / N_VERTS as f32)
    }

    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for p in &self.pos {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        (min_x, max_x, min_y, max_y)
    }

    /// Smooth C∞ horizontal shear (covariance of dx and -dy) — zero discontinuity when vertices cross center.y!
    pub fn lean_x(&self, center: Vec2) -> f32 {
        let mut cov_xy = 0.0f32;
        let mut var_y = 0.0f32;
        for p in &self.pos {
            let dx = p.x - center.x;
            let up = center.y - p.y;
            cov_xy += dx * up;
            var_y += up * up;
        }
        if var_y > 1e-3 {
            (cov_xy / var_y).clamp(-0.65, 0.65)
        } else {
            0.0
        }
    }

    fn shape_match_angle(&self, center: Vec2) -> f32 {
        let mut num = 0.0f32;
        let mut den = 0.0f32;
        for i in 0..N_VERTS {
            let r = self.rest_local[i];
            let q = self.pos[i].sub(center);
            den += r.x * q.x + r.y * q.y;
            num += r.x * q.y - r.y * q.x;
        }
        num.atan2(den)
    }

    fn next_rand_f32(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x & 0x00FF_FFFF) as f32 / 16_777_215.0
    }

    pub fn step(&mut self, dt: f32, ctrl: HeroControl, floor_y: f32, min_x_wall: f32, max_x_wall: f32) {
        let dt = dt.clamp(1.0 / 240.0, 1.0 / 30.0);
        self.time += dt;

        // Ground detection & coyote/jump-buffer/double-jump timers
        // Ignore floor proximity only right after an explicit jump launch (never fooled by fluid slosh/rebound!)
        self.jump_launch_timer = (self.jump_launch_timer - dt).max(0.0);
        let (_, _, _, max_y) = self.bounds();
        let on_ground_now = max_y >= floor_y - 6.0 && self.jump_launch_timer <= 0.0;
        if on_ground_now {
            self.coyote_timer = 0.10;
            self.air_jumps_left = 1;
            if self.was_airborne {
                let impact_vy = self.mean_vel().y.max(0.0);
                if impact_vy > 180.0 {
                    self.impact_squint = ((impact_vy - 160.0) / 360.0).clamp(0.45, 1.0);
                }
            }
            self.was_airborne = false;
        } else {
            self.coyote_timer = (self.coyote_timer - dt).max(0.0);
            if floor_y - max_y > 16.0 {
                self.was_airborne = true;
            }
        }
        self.impact_squint = (self.impact_squint - dt * 3.8).max(0.0);
        self.double_jump_pop = (self.double_jump_pop - dt * 4.5).max(0.0);

        if ctrl.jump_pressed {
            self.jump_buffer = 0.12;
        } else {
            self.jump_buffer = (self.jump_buffer - dt).max(0.0);
        }

        // Execute 1st jump (grounded / coyote) OR 2nd jump (mid-air double jump!)
        if self.jump_buffer > 0.0 && self.coyote_timer > 0.0 {
            self.jump_buffer = 0.0;
            self.coyote_timer = 0.0;
            self.jump_launch_timer = 0.16;
            self.air_jumps_left = 1;
            let c = self.centroid();
            let dir_x = ctrl.move_x;
            for i in 0..N_VERTS {
                let rel_x = (self.pos[i].x - c.x) / self.radius;
                let rel_y = (self.pos[i].y - c.y) / self.radius;
                // Upper-leading bias creates organic diagonal teardrop jump stretch!
                let stretch_bias = (1.0 - rel_y * 0.36 + rel_x * dir_x * 0.24).clamp(0.58, 1.50);
                self.vel[i].y = self.vel[i].y.min(0.0) * 0.25 - self.mat.jump_speed * stretch_bias;
                self.vel[i].x += dir_x * 85.0 * stretch_bias;
            }
        } else if self.jump_buffer > 0.0 && self.air_jumps_left > 0 {
            // Mid-air double jump! Crisp vertical pop + elastic fluid pinch-stretch + instant direction turn!
            self.jump_buffer = 0.0;
            self.jump_launch_timer = 0.16;
            self.air_jumps_left -= 1;
            self.double_jump_pop = 1.0;
            let c = self.centroid();
            let dir_x = ctrl.move_x;
            let dj_speed = self.mat.jump_speed * 0.92;
            for i in 0..N_VERTS {
                let rel_x = (self.pos[i].x - c.x) / self.radius;
                let rel_y = (self.pos[i].y - c.y) / self.radius;
                let stretch_bias = (1.0 - rel_y * 0.42 + rel_x * dir_x * 0.22).clamp(0.55, 1.55);
                // Cancel downward fall cleanly and pop upward with a playful inward waist squeeze!
                self.vel[i].y = -dj_speed * stretch_bias;
                let pinch_x = -rel_x * 110.0;
                if dir_x.abs() > 0.06 {
                    // Snappy mid-air directional reversal on double jump
                    self.vel[i].x = dir_x * self.mat.max_speed * 0.92 + pinch_x;
                } else {
                    self.vel[i].x = self.vel[i].x * 0.5 + pinch_x;
                }
            }
        }

        // Variable jump height: gently damp upward velocity when jump key released early
        if !ctrl.jump_held {
            let mv = self.mean_vel();
            if mv.y < -140.0 {
                for v in &mut self.vel {
                    v.y *= (1.0 - 6.5 * dt).max(0.65);
                }
            }
        }

        // Sub-stepped XPBD physics (8 substeps @ 60fps = 480Hz super-stable simulation!)
        const SUBSTEPS: usize = 8;
        let h = dt / SUBSTEPS as f32;
        let is_buoyant = self.mat.gravity_scale < 0.35;
        let gravity = 1320.0 * self.mat.gravity_scale;
        let has_move_input = ctrl.move_x.abs() > 0.06;
        let target_vx = if has_move_input {
            ctrl.move_x * self.mat.max_speed
        } else {
            0.0
        };

        // Update slow organic random idle squirm springs (critically damped C2 motion: gentle squirm, ZERO tremble!)
        let is_wet_idle =
            self.mat.wetting_adhesion > 0.01 && on_ground_now && !has_move_input && self.mean_vel().x.abs() < 28.0;
        if is_wet_idle {
            self.idle_squirm_phase += dt * 0.72;
            self.idle_squirm_timer -= dt;
            if self.idle_squirm_timer <= 0.0 {
                let r1 = self.next_rand_f32();
                let r2 = self.next_rand_f32();
                let r3 = self.next_rand_f32();
                let r4 = self.next_rand_f32();
                // Lazy organic liquid weight-shift, gentle stretch/gather, and slow peristaltic surface undulation
                self.idle_squirm_shift_target = (r1 * 2.0 - 1.0) * 0.22;
                self.idle_squirm_spread_target = (r2 * 2.0 - 1.0) * 0.072;
                self.idle_squirm_lobe_target = (r3 * 2.0 - 1.0) * 0.088;
                self.idle_squirm_timer = 1.45 + r4 * 1.95;
            }
        } else {
            self.idle_squirm_shift_target = 0.0;
            self.idle_squirm_spread_target = 0.0;
            self.idle_squirm_lobe_target = 0.0;
            self.idle_squirm_timer = self.idle_squirm_timer.min(0.65);
        }
        let sq_stiff: f32 = if is_wet_idle { 6.8 } else { 22.0 };
        let sq_damp = 2.0 * sq_stiff.sqrt();
        let acc_s = (self.idle_squirm_shift_target - self.idle_squirm_shift) * sq_stiff
            - self.idle_squirm_shift_vel * sq_damp;
        self.idle_squirm_shift_vel += acc_s * dt;
        self.idle_squirm_shift += self.idle_squirm_shift_vel * dt;

        let acc_w = (self.idle_squirm_spread_target - self.idle_squirm_spread) * sq_stiff
            - self.idle_squirm_spread_vel * sq_damp;
        self.idle_squirm_spread_vel += acc_w * dt;
        self.idle_squirm_spread += self.idle_squirm_spread_vel * dt;

        let acc_l = (self.idle_squirm_lobe_target - self.idle_squirm_lobe) * sq_stiff
            - self.idle_squirm_lobe_vel * sq_damp;
        self.idle_squirm_lobe_vel += acc_l * dt;
        self.idle_squirm_lobe += self.idle_squirm_lobe_vel * dt;

        for _ in 0..SUBSTEPS {
            let center = self.centroid();
            let avg_vx: f32 = self.vel.iter().map(|v| v.x).sum::<f32>() / N_VERTS as f32;
            let on_ground = self.jump_launch_timer <= 0.0 && self.pos.iter().any(|p| p.y >= floor_y - 4.5);

            // Accumulate rolling phase from horizontal motion
            self.roll_phase += (avg_vx * h) / (self.radius * 0.88);
            let move_mag = (avg_vx.abs() / self.mat.max_speed.max(1.0)).clamp(0.0, 1.2);

            // 1. Predict unconstrained particle positions
            for i in 0..N_VERTS {
                self.prev[i] = self.pos[i];
                let rel = self.pos[i].sub(center);
                let nx = (rel.x / self.radius).clamp(-1.3, 1.3);
                let ny = (rel.y / self.radius).clamp(-1.3, 1.3);

                // Gravity (subtle lower weight bias for fluid droop)
                let weight_bias = 0.86 + 0.28 * (ny + 1.0) * 0.5;
                self.vel[i].y += gravity * weight_bias * h;

                // Hydrophilic wetting: gently settles near-floor vertices onto the contact plane without chatter
                if self.mat.wetting_adhesion > 0.01 && on_ground {
                    let wet = self.mat.wetting_adhesion;
                    let dist_floor = (floor_y - self.pos[i].y).max(0.0);
                    if dist_floor > 0.4 && dist_floor < 10.0 && self.vel[i].y > -40.0 {
                        let adh = (1.0 - dist_floor / 10.0) * 320.0 * wet;
                        self.vel[i].y += adh * h;
                    }
                }

                // Hold-to-roll, release-to-stop:
                let upper_w = (1.0 - ny).clamp(0.0, 2.0) * 0.5;
                if on_ground {
                    if has_move_input {
                        if self.mat.wetting_adhesion > 0.01 {
                            // Smooth laminar puddle glide (gentle top-over-bottom roll, ZERO banana-shear!)
                            let laminar = 0.94 + 0.12 * upper_w;
                            self.vel[i].x += (target_vx - avg_vx) * 16.0 * laminar * h;
                        } else {
                            let top_drive = 0.56 + 0.88 * upper_w;
                            self.vel[i].x += (target_vx - avg_vx) * 14.5 * top_drive * h;
                        }
                    } else {
                        // Crisp symmetric braking on release so it stops cleanly with zero ratchet drift!
                        let decay = (-22.0 * h).exp();
                        self.vel[i].x *= decay;
                    }
                } else if has_move_input {
                    let air_accel = if is_buoyant { 11.5 } else { 6.0 };
                    self.vel[i].x += (target_vx - avg_vx) * air_accel * h;
                } else {
                    let air_brake = if is_buoyant { -7.5 } else { -4.0 };
                    self.vel[i].x *= (air_brake * h).exp();
                }

                // Buoyant cloud flight: holding Jump/Up gently floats upward; releasing drifts down like a feather!
                if is_buoyant {
                    if ctrl.jump_held {
                        if self.vel[i].y > -210.0 {
                            self.vel[i].y -= 640.0 * h;
                        }
                    } else if self.vel[i].y > 76.0 {
                        // Gentle feather-like terminal descent for cloud/gas form
                        self.vel[i].y *= (-6.0 * h).exp();
                    }
                    // Gentle vertical air cushion so floating feels smooth and velvety
                    self.vel[i].y *= (-1.8 * h).exp();
                }

                // Eager forward-leaning sprint posture & traveling rolling wave ONLY while actively holding direction
                // (Skipped for flat wetting puddles, which use laminar glide + smooth sessile crest wave
                //  so bottom vertices are never lifted off floor_y or hit by radial-ripple speed oscillation!)
                if on_ground && has_move_input && move_mag > 0.10 && self.mat.wetting_adhesion <= 0.01 {
                    let lean_force = 380.0 * self.mat.sprint_lean * ctrl.move_x * move_mag * (upper_w - 0.48);
                    self.vel[i].x += lean_force * h;

                    let ang = ny.atan2(nx);
                    let ripple = (ang * 2.0 - self.roll_phase * 2.0).sin();
                    let wave_amp = 155.0 * move_mag * (1.0 - self.mat.viscosity * 0.55);
                    self.vel[i].x += nx * ripple * wave_amp * h;
                    self.vel[i].y += ny * ripple * wave_amp * h;
                }

                // Physical rolling torque: applies to round elastic gels/balls; skipped on flat wetting puddles
                // (where circular torque at rel.x = +/-85 would slam the front edge into the floor and cause stutter!)
                if self.mat.wetting_adhesion <= 0.01 || !on_ground {
                    let omega_target = if has_move_input {
                        target_vx / (self.radius * 0.86)
                    } else {
                        0.0
                    };
                    let tang = Vec2::new(-rel.y, rel.x);
                    let r2 = rel.dot(rel).max(16.0);
                    let tang_v = self.vel[i].dot(tang) / r2;
                    let torque_k = if on_ground {
                        if has_move_input { 16.0 } else { 26.0 }
                    } else {
                        4.5
                    };
                    self.vel[i] = self.vel[i].add(tang.scale((omega_target - tang_v) * torque_k * h));
                }

                // Gentle air drag
                self.vel[i] = self.vel[i].scale(1.0 - 0.20 * h);
                self.pos[i] = self.pos[i].add(self.vel[i].scale(h));
            }

            // Precompute current puddle target ring (for wetting fluids) aligned to continuous Procrustes `theta`
            // so vertices NEVER lag or snap around meniscus corners -> 100% butter-smooth continuous rolling!
            let wet_ground = if on_ground { self.mat.wetting_adhesion } else { 0.0 };
            let idle_calm = if wet_ground > 0.01 && !has_move_input {
                (1.0 - (move_mag / 0.14)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let puddle_ring = if wet_ground > 0.01 {
                let raw_theta = self.shape_match_angle(center);
                if !self.puddle_theta_init {
                    self.puddle_theta = raw_theta;
                    self.puddle_theta_init = true;
                } else if idle_calm < 0.85 {
                    // Smoothly follow Procrustes angle when rolling/settling; lock gently at idle so corners NEVER jitter!
                    let mut dth = raw_theta - self.puddle_theta;
                    while dth > std::f32::consts::PI {
                        dth -= TAU;
                    }
                    while dth < -std::f32::consts::PI {
                        dth += TAU;
                    }
                    let follow = (1.0 - idle_calm).clamp(0.0, 1.0);
                    self.puddle_theta += dth * (0.25 * follow);
                }
                let spread = (self.mat.rest_oblate + move_mag.min(1.0) * 0.16)
                    * (1.0 + self.idle_squirm_spread);
                let half_w = self.radius * spread;
                let peak_h = (self.rest_area / (1.64 * half_w)).clamp(self.radius * 0.68, self.radius * 1.42);
                let slide_dir = if has_move_input {
                    ctrl.move_x
                } else {
                    (avg_vx / self.mat.max_speed.max(1.0)).clamp(-1.0, 1.0)
                };
                let adv_tilt = slide_dir * move_mag.min(1.0) * 0.34 + self.idle_squirm_shift;
                let roll_wave = if has_move_input { move_mag.min(1.0) } else { move_mag.min(1.0) * 0.45 };
                Some(sample_sessile_puddle_ring(
                    center.x,
                    floor_y,
                    half_w,
                    peak_h,
                    self.rest_area,
                    adv_tilt,
                    self.puddle_theta,
                    self.roll_phase,
                    roll_wave,
                    self.idle_squirm_lobe,
                    self.idle_squirm_phase,
                ))
            } else {
                self.puddle_theta_init = false;
                None
            };

            // 2. XPBD Constraint Projection Loop
            let stretch_alpha = 0.00024 / (h * h);
            let bend_alpha = self.mat.bend_compliance / (h * h);
            let area_alpha = 0.000012 / (h * h);
            let (eff_edge, eff_skip2) = if let Some((_, perim)) = puddle_ring {
                let e = perim / N_VERTS as f32;
                (e, e * 1.94)
            } else {
                (self.rest_edge, self.rest_skip2)
            };

            for _ in 0..4 {
                for i in 0..N_VERTS {
                    let j = (i + 1) % N_VERTS;
                    project_distance(&mut self.pos, i, j, eff_edge, stretch_alpha);
                }
                for i in 0..N_VERTS {
                    let j = (i + 2) % N_VERTS;
                    project_distance(&mut self.pos, i, j, eff_skip2, bend_alpha);
                }
                project_area(&mut self.pos, self.rest_area, area_alpha);

                // Curved hydrophobic floor (or flat wetted floor when contact_curvature == 0) + side walls
                let c_now = self.centroid();
                for i in 0..N_VERTS {
                    let dx = self.pos[i].x - c_now.x;
                    let arch_lift = (self.mat.contact_curvature * dx * dx).min(11.5);
                    let local_floor = floor_y - arch_lift;
                    if self.pos[i].y > local_floor {
                        self.pos[i].y = local_floor;
                    }
                    if is_buoyant && self.pos[i].y < 52.0 {
                        self.pos[i].y = 52.0;
                    }
                    let dy = self.pos[i].y - c_now.y;
                    let wall_arch = (self.mat.contact_curvature * dy * dy).min(10.0);
                    if self.pos[i].x < min_x_wall + wall_arch {
                        self.pos[i].x = min_x_wall + wall_arch;
                    } else if self.pos[i].x > max_x_wall - wall_arch {
                        self.pos[i].x = max_x_wall - wall_arch;
                    }
                }
            }

            // 3. Once-per-substep Young-Laplace surface tension & equilibrium shape matching
            let k_st = self.mat.surface_tension * 0.16;
            let snap = self.pos;
            for i in 0..N_VERTS {
                let prev_p = snap[(i + N_VERTS - 1) % N_VERTS];
                let next_p = snap[(i + 1) % N_VERTS];
                let mid = prev_p.add(next_p).scale(0.5);
                let delta = mid.sub(snap[i]).scale(k_st);
                if wet_ground > 0.01 && snap[i].y >= floor_y - 2.0 {
                    // Wetted bottom vertices stay flush on the contact plane
                    self.pos[i].x += delta.x;
                } else {
                    self.pos[i] = self.pos[i].add(delta);
                }
            }
            project_area(&mut self.pos, self.rest_area, area_alpha);

            let c = self.centroid();
            let theta = self.shape_match_angle(c);

            if let Some((ring_targets, _)) = puddle_ring {
                // Smooth rolling tank-tread puddle equilibrium (constant arc-length -> ZERO edge jitter!)
                let mut sum_dx = 0.0f32;
                let shift_x = c.x - center.x;
                for i in 0..N_VERTS {
                    sum_dx += (ring_targets[i].x + shift_x) - self.pos[i].x;
                }
                let mean_dx = sum_dx / N_VERTS as f32;
                // Responsive equilibrium tracking keeps the puddle plump, flat-bottomed, and silky calm while rolling
                let k_shape = (self.mat.shape_memory * 6.0).clamp(0.06, 0.095);
                let jumping_up = self.jump_launch_timer > 0.0;
                for i in 0..N_VERTS {
                    let target = Vec2::new(ring_targets[i].x + shift_x - mean_dx, ring_targets[i].y);
                    self.pos[i] = self.pos[i].lerp(target, k_shape);

                    // Keep ALL wetted bottom contact vertices firmly anchored to floor_y (zero arch or gap!)
                    if !jumping_up && target.y >= floor_y - 0.5 {
                        self.pos[i].y += (floor_y - self.pos[i].y) * 0.72;
                    }
                    if self.pos[i].y > floor_y {
                        self.pos[i].y = floor_y;
                    }
                    if self.pos[i].x < min_x_wall {
                        self.pos[i].x = min_x_wall;
                    } else if self.pos[i].x > max_x_wall {
                        self.pos[i].x = max_x_wall;
                    }
                }
            } else {
                // Non-wetting elastic gel / airborne water globule: smooth oblate/spherical equilibrium
                let roll_oblate = if on_ground {
                    let idle_ob = 1.0 + (self.mat.rest_oblate - 1.0) * 0.55;
                    idle_ob + (self.mat.rest_oblate - idle_ob) * move_mag.min(1.0)
                } else {
                    1.0
                };
                let breath = if on_ground && move_mag < 0.1 {
                    1.0 + (self.time * 3.0).sin() * 0.025
                } else {
                    1.0
                };
                let ob_x = roll_oblate * breath;
                let ob_y = 1.0 / ob_x;

                for i in 0..N_VERTS {
                    let rot_r = self.rest_local[i].rot(theta);
                    let lean_dx = if on_ground && has_move_input {
                        -rot_r.y * 0.11 * self.mat.sprint_lean * ctrl.move_x * move_mag.min(1.0)
                    } else {
                        0.0
                    };
                    let target = Vec2::new(c.x + rot_r.x * ob_x + lean_dx, c.y + rot_r.y * ob_y);
                    self.pos[i] = self.pos[i].lerp(target, self.mat.shape_memory);

                    let dx = self.pos[i].x - c.x;
                    let local_floor = floor_y - (self.mat.contact_curvature * dx * dx).min(11.5);
                    if self.pos[i].y > local_floor {
                        self.pos[i].y = local_floor;
                    }
                    if is_buoyant && self.pos[i].y < 52.0 {
                        self.pos[i].y = 52.0;
                    }
                    let dy = self.pos[i].y - c.y;
                    let wall_arch = (self.mat.contact_curvature * dy * dy).min(10.0);
                    if self.pos[i].x < min_x_wall + wall_arch {
                        self.pos[i].x = min_x_wall + wall_arch;
                    } else if self.pos[i].x > max_x_wall - wall_arch {
                        self.pos[i].x = max_x_wall - wall_arch;
                    }
                }
            }

            // 4. Derive XPBD velocities + floor/wall traction & restitution
            let inv_h = 1.0 / h;
            for i in 0..N_VERTS {
                self.vel[i] = self.pos[i].sub(self.prev[i]).scale(inv_h);
                let dx = self.pos[i].x - c.x;
                let local_floor = floor_y - (self.mat.contact_curvature * dx * dx).min(11.5);
                if self.pos[i].y >= local_floor - 1.0 {
                    // For non-wetting gels, apply per-vertex floor traction; flat wetting puddles use continuous
                    // laminar boundary-layer drive instead so discrete contact-vertex entry/exit never causes speed stutter!
                    if has_move_input && self.mat.wetting_adhesion <= 0.01 {
                        self.vel[i].x *= 1.0 - self.mat.floor_grip * 0.28;
                    }
                    if self.vel[i].y > 0.0 {
                        // Wetted liquid contact has zero elastic floor bounce (eliminates bottom buzz/jitter!)
                        let bounce = if self.mat.wetting_adhesion > 0.01 {
                            0.0
                        } else {
                            (1.0 - self.mat.viscosity).powf(1.2) * 0.20
                        };
                        self.vel[i].y = -self.vel[i].y * bounce;
                    }
                }
                let dy = self.pos[i].y - c.y;
                let wall_arch = (self.mat.contact_curvature * dy * dy).min(10.0);
                if self.pos[i].x <= min_x_wall + wall_arch + 1.0 && self.vel[i].x < 0.0 {
                    self.vel[i].x = -self.vel[i].x * 0.45;
                } else if self.pos[i].x >= max_x_wall - wall_arch - 1.0 && self.vel[i].x > 0.0 {
                    self.vel[i].x = -self.vel[i].x * 0.45;
                }
            }

            // When direction key is released on ground, symmetrically damp center-of-mass vx to zero
            // (eliminates any bottom-vs-top friction ratchet while preserving soft internal settle!)
            if on_ground && !has_move_input {
                let com_vx: f32 = self.vel.iter().map(|v| v.x).sum::<f32>() / N_VERTS as f32;
                let cut = if com_vx.abs() < 6.0 {
                    com_vx
                } else {
                    com_vx * (1.0 - (-20.0 * h).exp())
                };
                for v in &mut self.vel {
                    v.x -= cut;
                }
            }

                // 5. XSPH Viscosity Pass (overdamps 480Hz XPBD micro-tremble at idle while preserving silky slow squirm!)
            let v_old = self.vel;
            let xsph = (self.mat.viscosity * 0.38)
                .max(if wet_ground > 0.01 { 0.14 + idle_calm * 0.30 } else { 0.0 });
            let internal_damp = (self.mat.viscosity * 0.038)
                .max(if wet_ground > 0.01 { 0.014 + idle_calm * 0.28 } else { 0.0 });
            let idle_v_decay = if idle_calm > 0.01 {
                (-28.0 * idle_calm * h).exp()
            } else {
                1.0
            };
            let mean_v = {
                let mut s = Vec2::default();
                for v in &v_old {
                    s = s.add(*v);
                }
                s.scale(1.0 / N_VERTS as f32)
            };
            for i in 0..N_VERTS {
                let vl = v_old[(i + N_VERTS - 1) % N_VERTS];
                let vr = v_old[(i + 1) % N_VERTS];
                let v_nbr = vl.add(vr).scale(0.5);
                let mut v = v_old[i].add(v_nbr.sub(v_old[i]).scale(xsph));
                v = mean_v.add(v.sub(mean_v).scale(1.0 - internal_damp));
                self.vel[i] = v.scale(idle_v_decay);
            }
        }

        // Smoothly filter eye-frame geometry (eliminates high-frequency vertex micro-jitter during idle!)
        let c_now = self.centroid();
        let (min_x, max_x, min_y, max_y) = self.bounds();
        let raw_hw = ((max_x - min_x) * 0.5).max(12.0);
        let raw_hh = ((max_y - min_y) * 0.5).max(12.0);
        let raw_lean = self.lean_x(c_now);
        let mv = self.mean_vel();
        let raw_speed = (mv.x / self.mat.max_speed.max(1.0)).clamp(-1.2, 1.2);
        let filter_a = 1.0 - (-18.0 * dt).exp();
        self.eye_half_w += (raw_hw - self.eye_half_w) * filter_a;
        self.eye_half_h += (raw_hh - self.eye_half_h) * filter_a;
        self.eye_lean += (raw_lean - self.eye_lean) * (1.0 - (-14.0 * dt).exp());
        self.eye_speed += (raw_speed - self.eye_speed) * (1.0 - (-16.0 * dt).exp());

        // Smooth critically-damped 2.5D spherical head-turn & gaze springs (ZERO tremble or overshoot!)
        let airborne = ((floor_y - max_y) / 22.0).clamp(0.0, 1.0);
        let speed_mag = self.eye_speed.abs().min(1.0);
        let stride_cos = (self.roll_phase * 2.0).cos() * 0.045 * speed_mag;

        let is_idle = !has_move_input && airborne < 0.08 && mv.x.abs() < 25.0;
        if is_idle {
            self.idle_gaze_timer -= dt;
            if self.idle_gaze_timer <= 0.0 {
                let r1 = self.next_rand_f32();
                let r2 = self.next_rand_f32();
                let r3 = self.next_rand_f32();
                // Curious subtle look-around: ~35% slight left, ~30% center, ~35% slight right
                self.idle_gaze_yaw = if r1 < 0.35 {
                    -(0.13 + r2 * 0.14)
                } else if r1 > 0.65 {
                    0.13 + r2 * 0.14
                } else {
                    (r2 - 0.5) * 0.06
                };
                // Keep idle eyes charmingly higher on the orb (-0.29..-0.21 rad)
                self.idle_gaze_pitch = -0.25 + (r3 - 0.5) * 0.07;
                self.idle_gaze_timer = 1.35 + self.next_rand_f32() * 1.85;
            }
        } else {
            self.idle_gaze_timer = self.idle_gaze_timer.min(0.95);
        }

        // Smooth continuous blend between active-moving gaze and idle gaze (zero threshold snap!)
        let active_blend = if has_move_input {
            1.0
        } else {
            (speed_mag * 1.4).clamp(0.0, 1.0)
        };
        let move_yaw = if has_move_input {
            // Lean eyes eagerly further toward the movement direction while holding Left/Right!
            (ctrl.move_x * 0.80 + stride_cos * ctrl.move_x.signum()).clamp(-0.84, 0.84)
        } else {
            (self.eye_speed * 0.62).clamp(-0.68, 0.68)
        };
        let target_yaw = self.idle_gaze_yaw * (1.0 - active_blend) + move_yaw * active_blend;

        // Critically damped spring (damp = 2 * sqrt(stiff)) -> silky glide with ZERO oscillation/tremble!
        let yaw_stiff: f32 = if has_move_input { 144.0 } else { 42.0 };
        let yaw_damp = 2.0 * yaw_stiff.sqrt();
        let yaw_acc = (target_yaw - self.face_yaw) * yaw_stiff - self.face_yaw_vel * yaw_damp;
        self.face_yaw_vel += yaw_acc * dt;
        self.face_yaw += self.face_yaw_vel * dt;

        // Spherical gaze pitch (negative = higher on the orb!)
        let stride_wave = (self.roll_phase * 2.0).sin() * 0.09 * speed_mag * (if has_move_input { 1.0 } else { 0.0 });
        let vy_pitch = (mv.y / 780.0).clamp(-0.18, 0.14);
        let ground_pitch = self.idle_gaze_pitch * (1.0 - active_blend) + (-0.14 + stride_wave) * active_blend;
        let jump_pitch = -0.29 + vy_pitch;
        let target_pitch = ground_pitch * (1.0 - airborne) + jump_pitch * airborne;
        let pitch_stiff: f32 = 81.0;
        let pitch_damp = 2.0 * pitch_stiff.sqrt();
        let pitch_acc = (target_pitch - self.face_pitch) * pitch_stiff - self.face_pitch_vel * pitch_damp;
        self.face_pitch_vel += pitch_acc * dt;
        self.face_pitch += self.face_pitch_vel * dt;

        // Natural periodic blink
        self.blink_timer -= dt;
        if self.blink_timer <= 0.0 {
            self.blink_timer = 2.6 + ((self.time * 1.7).sin().abs() * 2.1);
        }
        self.blink_amount = if self.blink_timer < 0.15 {
            let t = self.blink_timer / 0.15; // 1 -> 0
            (t * std::f32::consts::PI).sin()
        } else {
            0.0
        };
    }

    /// Sample exact **Closed Uniform Cubic B-Spline** contour (`N_VERTS * sub_segs` smooth curve points)
    /// for real-time GPU vector rendering with zero straight segments!
    pub fn sample_bspline_contour(&self, floor_y: f32, sub_segs: usize) -> (Vec<Vec2>, Vec2, f32) {
        let n = N_VERTS;
        let mut pts = Vec::with_capacity(n * sub_segs);
        for i in 0..n {
            let p0 = self.pos[(i + n - 1) % n];
            let p1 = self.pos[i % n];
            let p2 = self.pos[(i + 1) % n];
            let p3 = self.pos[(i + 2) % n];
            let b0 = Vec2::new((p0.x + 4.0 * p1.x + p2.x) / 6.0, (p0.y + 4.0 * p1.y + p2.y) / 6.0);
            let b1 = Vec2::new((4.0 * p1.x + 2.0 * p2.x) / 6.0, (4.0 * p1.y + 2.0 * p2.y) / 6.0);
            let b2 = Vec2::new((2.0 * p1.x + 4.0 * p2.x) / 6.0, (2.0 * p1.y + 4.0 * p2.y) / 6.0);
            let b3 = Vec2::new((p1.x + 4.0 * p2.x + p3.x) / 6.0, (p1.y + 4.0 * p2.y + p3.y) / 6.0);
            for s in 0..sub_segs {
                let t = s as f32 / sub_segs as f32;
                let u = 1.0 - t;
                let x = u * u * u * b0.x + 3.0 * u * u * t * b1.x + 3.0 * u * t * t * b2.x + t * t * t * b3.x;
                let y = u * u * u * b0.y + 3.0 * u * u * t * b1.y + 3.0 * u * t * t * b2.y + t * t * t * b3.y;
                pts.push(Vec2::new(x, y));
            }
        }
        // Subtle vertical kiss-alignment so lowest B-spline tangent cleanly kisses floor_y when grounded
        let max_y = pts.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        let (_, _, _, raw_max_y) = self.bounds();
        let grounded_kiss = floor_y - raw_max_y < 8.0 && self.jump_launch_timer <= 0.0;
        let dy_kiss = if grounded_kiss && max_y.is_finite() {
            (floor_y - max_y).clamp(-2.0, 8.0)
        } else {
            0.0
        };
        if dy_kiss.abs() > 1e-3 {
            for p in &mut pts {
                p.y += dy_kiss;
            }
        }
        let mut center = self.centroid();
        center.y += dy_kiss;
        // For hydrophilic wetting fluids (Water puddle), seat the ENTIRE lower right-to-left wetted footprint
        // dead-flush onto floor_y (+0.4px sub-pixel kiss) using C2-smooth weights so corners stay plump & zero-tremble!
        if self.mat.wetting_adhesion > 0.01 && grounded_kiss {
            let m = pts.len();
            let orig = pts.clone();
            let low_span = ((floor_y - center.y).max(6.0)) * 0.62;
            for i in 0..m {
                let prev = orig[(i + m - 1) % m];
                let next = orig[(i + 1) % m];
                let tx = next.x - prev.x;
                let p = &mut pts[i];
                // Smoothly blend to floor_y+0.4 along the lower right-to-left base (ZERO threshold cliff!)
                if tx < 0.0 && p.y > center.y {
                    let len = (tx * tx + (next.y - prev.y).powi(2)).sqrt().max(1e-4);
                    let u_dir = (-tx / len).clamp(0.0, 1.0);
                    let dir_w = u_dir * u_dir * (3.0 - 2.0 * u_dir);
                    let u_low = ((p.y - center.y) / low_span).clamp(0.0, 1.0);
                    let low_w = u_low * u_low * (3.0 - 2.0 * u_low);
                    let flat_w = dir_w * low_w;
                    p.y += (floor_y + 0.4 - p.y) * flat_w;
                }
                if p.y > floor_y + 0.4 {
                    p.y = floor_y + 0.4;
                }
            }
        }
        (pts, center, dy_kiss)
    }
}

/// Builds `N_VERTS` uniformly arc-length spaced points around the flat-bottomed Young-Laplace
/// sessile puddle, smoothly rolling/advancing along the closed perimeter by `roll_phase`!
/// Returns `(ring_points, total_perimeter)` so XPBD edge constraints match to sub-pixel precision.
#[allow(clippy::too_many_arguments)]
fn sample_sessile_puddle_ring(
    cx: f32,
    floor_y: f32,
    half_w: f32,
    peak_h: f32,
    target_area: f32,
    adv_tilt: f32,
    fit_theta: f32,
    wave_phase: f32,
    roll_wave: f32,
    squirm_lobe: f32,
    squirm_phase: f32,
) -> ([Vec2; N_VERTS], f32) {
    const DENSE: usize = 96;
    let mut dense = [Vec2::default(); DENSE];
    let mut cum = [0.0f32; DENSE + 1];

    // Parameterize closed clockwise loop:
    //   0..56: upper free surface from left (-half_w) -> crown -> right (+half_w)
    //   56..96: flat wetted bottom from right (+half_w) -> left (-half_w) on floor_y
    const TOP_N: usize = 56;
    const BOT_N: usize = DENSE - TOP_N;
    for k in 0..TOP_N {
        let s = k as f32 / TOP_N as f32; // 0..1 left -> right
        let u = -(s * std::f32::consts::PI).cos(); // -1..+1
        let x = cx + half_w * u;
        let dome = (1.0 - u.abs().powf(2.40)).max(0.0).powf(0.56);
        let asym = (1.0 + adv_tilt * u).clamp(0.68, 1.38);
        // Smooth rolling surface wave crest while moving + gentle slow organic squirm lobe while idle!
        let crest = 1.0
            + (wave_phase * 2.2 - u * 2.8).sin() * 0.11 * roll_wave * dome
            + (u * std::f32::consts::PI * 1.15 + squirm_phase).sin() * squirm_lobe * dome;
        let y = floor_y - peak_h * dome * asym * crest;
        dense[k] = Vec2::new(x, y);
    }
    for k in 0..BOT_N {
        let s = k as f32 / BOT_N as f32; // 0..1 right -> left
        let x = cx + half_w * (1.0 - 2.0 * s);
        dense[TOP_N + k] = Vec2::new(x, floor_y);
    }

    // Exact area normalization so `ring_targets` matches `rest_area` -> `project_area` NEVER lifts the flat bottom!
    let raw_area = signed_area(&dense).abs();
    if raw_area > 10.0 {
        let h_scale = (target_area / raw_area).clamp(0.75, 1.25);
        for k in 0..TOP_N {
            dense[k].y = floor_y - (floor_y - dense[k].y) * h_scale;
        }
    }

    for k in 0..DENSE {
        let a = dense[k];
        let b = dense[(k + 1) % DENSE];
        cum[k + 1] = cum[k] + b.sub(a).len();
    }
    let total = cum[DENSE].max(1.0);

    // Align vertex 0 seamlessly to continuous Procrustes `fit_theta` (ZERO corner hitch/snap!)
    let right_frac = cum[TOP_N] / total;
    let phase_frac = (fit_theta / std::f32::consts::TAU).rem_euclid(1.0);

    let mut out = [Vec2::default(); N_VERTS];
    for i in 0..N_VERTS {
        let u = (right_frac + (i as f32 / N_VERTS as f32) + phase_frac).rem_euclid(1.0);
        let target_s = u * total;
        // Binary/linear search in cumulative arc table
        let mut lo = 0usize;
        while lo + 1 < DENSE && cum[lo + 1] < target_s {
            lo += 1;
        }
        let seg_len = (cum[lo + 1] - cum[lo]).max(1e-5);
        let t = ((target_s - cum[lo]) / seg_len).clamp(0.0, 1.0);
        out[i] = dense[lo].lerp(dense[(lo + 1) % DENSE], t);
    }
    (out, total)
}

#[inline]
fn signed_area(pts: &[Vec2]) -> f32 {
    let n = pts.len();
    let mut s = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        s += a.x * b.y - b.x * a.y;
    }
    0.5 * s
}

#[inline]
fn project_distance(pts: &mut [Vec2], i: usize, j: usize, rest_len: f32, alpha: f32) {
    let d = pts[j].sub(pts[i]);
    let len = d.len();
    if len < 1e-6 {
        return;
    }
    let c = len - rest_len;
    let dl = -c / (2.0 + alpha);
    let corr = d.scale(dl / len);
    pts[i] = pts[i].sub(corr);
    pts[j] = pts[j].add(corr);
}

#[inline]
fn project_area(pts: &mut [Vec2], target_area: f32, alpha: f32) {
    let n = pts.len();
    let cur_area = signed_area(pts);
    let c = cur_area - target_area;
    if c.abs() < 1e-4 {
        return;
    }
    let mut grads = [Vec2::default(); N_VERTS];
    let mut grad_sum_sq = 0.0f32;
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let g = Vec2::new(0.5 * (next.y - prev.y), 0.5 * (prev.x - next.x));
        grad_sum_sq += g.dot(g);
        grads[i] = g;
    }
    if grad_sum_sq < 1e-6 {
        return;
    }
    let lambda = -c / (grad_sum_sq + alpha);
    for i in 0..n {
        pts[i] = pts[i].add(grads[i].scale(lambda));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_direction_then_release_stops_cleanly_for_all_materials() {
        let mats = [
            FluidMaterial::ORIGIN_GEL,
            FluidMaterial::WATER,
            FluidMaterial::MUD,
            FluidMaterial::CERAMIC,
        ];
        let dt = 1.0 / 60.0;
        for mat in mats {
            let mut hero = FluidHero::new(mat, 400.0, 392.0, 54.0);
            // Tap right for 10 frames (~0.16s)
            for _ in 0..10 {
                hero.step(
                    dt,
                    HeroControl {
                        move_x: 1.0,
                        jump_pressed: false,
                        jump_held: false,
                    },
                    392.0,
                    16.0,
                    900.0,
                );
            }
            assert!(
                hero.mean_vel().x > 40.0,
                "{}: expected forward motion while holding right",
                mat.name
            );
            // Release for 30 frames (0.5s) -> must stop cleanly!
            for _ in 0..30 {
                hero.step(
                    dt,
                    HeroControl {
                        move_x: 0.0,
                        jump_pressed: false,
                        jump_held: false,
                    },
                    392.0,
                    16.0,
                    900.0,
                );
            }
            let x_stopped = hero.centroid().x;
            assert!(
                hero.mean_vel().x.abs() < 2.0,
                "{}: failed to stop after release, vx={}",
                mat.name,
                hero.mean_vel().x
            );
            // Wait 2 more seconds with no input -> must NOT creep/run away!
            for _ in 0..120 {
                hero.step(
                    dt,
                    HeroControl {
                        move_x: 0.0,
                        jump_pressed: false,
                        jump_held: false,
                    },
                    392.0,
                    16.0,
                    900.0,
                );
            }
            let drift = (hero.centroid().x - x_stopped).abs();
            assert!(
                drift < 1.5,
                "{}: drifted {:.2}px after stopping (ratchet bug!)",
                mat.name,
                drift
            );
        }
    }

    #[test]
    fn idle_glancing_has_zero_eye_tremble() {
        let dt = 1.0 / 60.0;
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 400.0, 392.0, 54.0);
        // Settle 30 frames
        for _ in 0..30 {
            hero.step(
                dt,
                HeroControl {
                    move_x: 0.0,
                    jump_pressed: false,
                    jump_held: false,
                },
                392.0,
                16.0,
                900.0,
            );
        }
        let mut prev_lean = hero.eye_lean;
        let mut max_lean_step = 0.0f32;
        let mut prev_hw = hero.eye_half_w;
        let mut max_hw_step = 0.0f32;
        for _ in 0..300 {
            hero.step(
                dt,
                HeroControl {
                    move_x: 0.0,
                    jump_pressed: false,
                    jump_held: false,
                },
                392.0,
                16.0,
                900.0,
            );
            max_lean_step = max_lean_step.max((hero.eye_lean - prev_lean).abs());
            max_hw_step = max_hw_step.max((hero.eye_half_w - prev_hw).abs());
            prev_lean = hero.eye_lean;
            prev_hw = hero.eye_half_w;
        }
        assert!(
            max_lean_step < 0.005,
            "idle eye_lean jittered by {:.4}",
            max_lean_step
        );
        assert!(
            max_hw_step < 0.35,
            "idle eye_half_w jittered by {:.4}",
            max_hw_step
        );
    }

    #[test]
    fn double_jump_works_midair_and_resets_on_landing() {
        let dt = 1.0 / 60.0;
        let mut hero = FluidHero::new(FluidMaterial::ORIGIN_GEL, 320.0, 392.0, 44.0);
        // 1st jump from ground
        hero.step(
            dt,
            HeroControl {
                move_x: 0.0,
                jump_pressed: true,
                jump_held: true,
            },
            392.0,
            16.0,
            624.0,
        );
        assert!(hero.mean_vel().y < -300.0, "1st jump should launch upward");
        assert_eq!(hero.air_jumps_left, 1);

        // Climb smoothly mid-air for 16 frames (holding jump) so hero is well off the ground
        for _ in 0..16 {
            hero.step(
                dt,
                HeroControl {
                    move_x: 0.0,
                    jump_pressed: false,
                    jump_held: true,
                },
                392.0,
                16.0,
                624.0,
            );
        }
        assert!(hero.bounds().3 < 360.0, "hero should be clearly airborne before double jump");

        // Trigger 2nd jump mid-air
        hero.step(
            dt,
            HeroControl {
                move_x: 1.0,
                jump_pressed: true,
                jump_held: true,
            },
            392.0,
            16.0,
            624.0,
        );
        assert_eq!(hero.air_jumps_left, 0, "double jump should consume air jump");
        assert!(
            hero.mean_vel().y < -300.0,
            "2nd jump should launch strongly upward, got vy={}",
            hero.mean_vel().y
        );

        // Wait 20 frames and verify 3rd jump is blocked mid-air
        for _ in 0..20 {
            hero.step(
                dt,
                HeroControl {
                    move_x: 0.0,
                    jump_pressed: false,
                    jump_held: false,
                },
                392.0,
                16.0,
                624.0,
            );
        }
        let vy_before_3rd = hero.mean_vel().y;
        hero.step(
            dt,
            HeroControl {
                move_x: 0.0,
                jump_pressed: true,
                jump_held: true,
            },
            392.0,
            16.0,
            624.0,
        );
        assert!(
            hero.mean_vel().y >= vy_before_3rd - 40.0,
            "3rd mid-air jump must not fire"
        );

        // Fall back to ground and verify air_jumps_left resets to 1
        for _ in 0..90 {
            hero.step(
                dt,
                HeroControl {
                    move_x: 0.0,
                    jump_pressed: false,
                    jump_held: false,
                },
                392.0,
                16.0,
                624.0,
            );
        }
        assert_eq!(hero.air_jumps_left, 1, "landing must restore double jump");
    }

    #[test]
    fn water_continuous_walk_has_zero_stutter() {
        let dt = 1.0 / 60.0;
        let mut hero = FluidHero::new(FluidMaterial::WATER, 120.0, 392.0, 44.0);
        let idle = HeroControl { move_x: 0.0, jump_pressed: false, jump_held: false };
        let walk = HeroControl { move_x: 1.0, jump_pressed: false, jump_held: false };
        for _ in 0..45 {
            hero.step(dt, idle, 392.0, 0.0, 4000.0);
        }
        // Ramp up to cruising speed (30 frames)
        for _ in 0..30 {
            hero.step(dt, walk, 392.0, 0.0, 4000.0);
        }
        // Measure 90 consecutive frames (1.5s) of continuous walking for silky velocity consistency
        let mut prev_x = hero.centroid().x;
        let mut min_dx = f32::INFINITY;
        let mut max_dx = f32::NEG_INFINITY;
        for _ in 0..90 {
            hero.step(dt, walk, 392.0, 0.0, 4000.0);
            let x = hero.centroid().x;
            let dx = x - prev_x;
            min_dx = min_dx.min(dx);
            max_dx = max_dx.max(dx);
            prev_x = x;
        }
        let ratio = max_dx / min_dx.max(1e-4);
        assert!(
            min_dx > 4.0 && ratio < 1.08,
            "Water continuous walk stuttered! min_dx={min_dx:.3}, max_dx={max_dx:.3}, ratio={ratio:.3}"
        );
        // Also verify zero floor contact gap across the ENTIRE wetted base while walking!
        let (contour, c_out, _) = hero.sample_bspline_contour(392.0, 6);
        let (min_x, max_x, _, _) = hero.bounds();
        let m = contour.len();
        let mut max_base_gap = 0.0f32;
        let mut worst_pt = Vec2::default();
        for i in 0..m {
            let p = contour[i];
            let prev = contour[(i + m - 1) % m];
            let next = contour[(i + 1) % m];
            // Interior 75% of horizontal footprint on the lower (right-to-left) base must sit DEAD FLUSH on floor_y!
            let frac_x = (p.x - min_x) / (max_x - min_x).max(1.0);
            if next.x < prev.x && frac_x > 0.12 && frac_x < 0.88 {
                let gap = (392.0 - p.y).max(0.0);
                if gap > max_base_gap {
                    max_base_gap = gap;
                    worst_pt = p;
                }
            }
        }
        assert!(
            max_base_gap < 1.2,
            "Water puddle has floor gap while walking! max_base_gap={max_base_gap:.2}px at ({:.1},{:.1}), center=({:.1},{:.1}), span=[{min_x:.1},{max_x:.1}]",
            worst_pt.x,
            worst_pt.y,
            c_out.x,
            c_out.y
        );
    }

    #[test]
    fn water_idle_has_zero_tremble_and_gentle_squirm() {
        let dt = 1.0 / 60.0;
        let mut hero = FluidHero::new(FluidMaterial::WATER, 320.0, 392.0, 44.0);
        let idle = HeroControl { move_x: 0.0, jump_pressed: false, jump_held: false };
        // Settle into calm idle puddle for 90 frames (1.5s)
        for _ in 0..90 {
            hero.step(dt, idle, 392.0, 16.0, 624.0);
        }

        let mut prev2 = hero.pos;
        hero.step(dt, idle, 392.0, 16.0, 624.0);
        let mut prev1 = hero.pos;

        let mut max_accel = 0.0f32;
        let mut min_width = f32::INFINITY;
        let mut max_width = f32::NEG_INFINITY;
        let mut min_top = f32::INFINITY;
        let mut max_top = f32::NEG_INFINITY;
        let x0 = hero.centroid().x;

        // Observe 300 frames (5.0s) of idle: measure high-frequency tremble (2nd diff) AND organic slow squirm range
        for _ in 0..300 {
            hero.step(dt, idle, 392.0, 16.0, 624.0);
            for i in 0..N_VERTS {
                let ax = hero.pos[i].x - 2.0 * prev1[i].x + prev2[i].x;
                let ay = hero.pos[i].y - 2.0 * prev1[i].y + prev2[i].y;
                let accel = (ax * ax + ay * ay).sqrt();
                max_accel = max_accel.max(accel);
            }
            let (lx, rx, ty, _) = hero.bounds();
            min_width = min_width.min(rx - lx);
            max_width = max_width.max(rx - lx);
            min_top = min_top.min(ty);
            max_top = max_top.max(ty);
            prev2 = prev1;
            prev1 = hero.pos;
        }
        let drift = (hero.centroid().x - x0).abs();
        let width_squirm = max_width - min_width;
        let height_squirm = max_top - min_top;
        assert!(
            max_accel < 0.12,
            "Idle water puddle trembled! max vertex 2nd-diff accel={max_accel:.4} px/frame^2"
        );
        assert!(
            width_squirm > 3.0 || height_squirm > 1.8,
            "Idle water puddle should gently squirm organically! width_squirm={width_squirm:.2}, height_squirm={height_squirm:.2}"
        );
        assert!(
            drift < 1.5,
            "Idle water puddle drifted horizontally during squirm! drift={drift:.2}px"
        );
    }
}
