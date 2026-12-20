//! Small free-roam test bed. All distances in metres, +z is down on screen.
use crate::input::ActionInput;
use crate::sound::Sfx;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Form {
    #[default]
    Ink,
    Water,
    Wind,
    Fire,
    Earth,
}

pub const FORMS: [Form; 5] = [Form::Ink, Form::Water, Form::Wind, Form::Fire, Form::Earth];

use crate::scene::{scene, smooth, water_level_at, BEAM_BOTTOM, LAMP_BASE, POST, POST_BASE, RING_CENTER, WATER_LEVEL};

// Keep the shader's local coordinates independent of gameplay units. All
// contacts, the wake and secondary motion follow this same scale.
pub const SCALE: f32 = 0.45;
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub remaining: f32,
    vx: f32,
    vy: f32,
    vz: f32,
    pub water: bool,
}

#[derive(Default)]
pub struct Hero {
    pub x: f32,
    pub z: f32,
    pub height: f32,
    pub vx: f32,
    pub vz: f32,
    vy: f32,
    pub gaze: [f32; 2],
    pub air_velocity: [f32; 2],
    pub lift: f32,
    pub lift_speed: f32,
    pub form: Form,
    pub weights: [f32; 4],
    pub unlocked_forms: usize,
    pub hud_brush_span: f32,
    pub hud_unlock_timer: f32,
    pub squish: f32,
    pub carry_weight: f32,
    pub extra_floor: Option<f32>,
    pub jumps: u8,
    pub time: f32,
    pub blink: f32,
    pub impact: f32,
    pub splash: f32,
    pub water_merge: f32,
    pub turn: f32,
    pub paused: bool,
    pub close: bool,
    pub zoom: f32,
    pub camera: [f32; 3],
    pub drops: Vec<Drop>,
    drip: f32,
}

impl Hero {
    pub fn new() -> Self {
        // Chapter 1 opening spawn: Origin Black resting inside the Stone Still Ring morning-dew basin,
        // with only 1 unlocked form (short dry-brush ink HUD, zero spoilers).
        let (x, z) = RING_CENTER;
        let floor = scene().floor(x, z);
        Self {
            x,
            z,
            form: Form::Ink,
            weights: [0.; 4],
            unlocked_forms: 1,
            hud_brush_span: 1.0,
            hud_unlock_timer: 0.0,
            squish: 0.0,
            jumps: 2,
            camera: [x, floor, z],
            ..Self::default()
        }
    }

    pub fn unlock_next_form(&mut self) {
        if self.unlocked_forms < 5 {
            self.unlocked_forms += 1;
            self.hud_unlock_timer = 0.001;
        }
    }

    pub fn water_level(&self) -> Option<f32> {
        water_level_at(self.x, self.z)
    }

    pub fn wet(&self) -> bool {
        self.water_level()
            .is_some_and(|wl| self.floor() + self.height < wl + 0.01)
    }

    pub fn floor(&self) -> f32 {
        let base = scene().floor(self.x, self.z);
        self.extra_floor.map_or(base, |y| base.max(y))
    }

    pub fn radius(&self) -> f32 {
        let [water, wind, fire, rock] = self.weights;
        SCALE * (0.81 + 0.13 * water + 0.07 * wind - 0.075 * fire - 0.09 * rock)
    }

    // Remove only the velocity pointing into the contact. Tangential motion
    // survives, so brushing a post slides instead of sticking or vibrating.
    fn stop_into(&mut self, nx: f32, nz: f32) {
        let inward = (self.vx * nx + self.vz * nz).min(0.);
        self.vx -= inward * nx;
        self.vz -= inward * nz;
    }

    fn push_out(&mut self, center: (f32, f32), gap: f32) {
        let (dx, dz) = (self.x - center.0, self.z - center.1);
        let d = dx.hypot(dz);
        if d >= gap {
            return;
        }
        let (nx, nz) = if d < 0.00001 { (0., 1.) } else { (dx / d, dz / d) };
        self.x = center.0 + gap * nx;
        self.z = center.1 + gap * nz;
        self.stop_into(nx, nz);
    }

    fn move_across(&mut self, dt: f32, sole: f32) -> f32 {
        let map = scene();
        let radius = self.radius();
        let (old_x, old_z) = (self.x, self.z);
        let (old_u, old_v) = map.gate.local(old_x, old_z);
        // A short uphill probe distinguishes a walkable slope from the side
        // of a ledge. Once the airborne sole clears the lip it is traversable.
        let span = radius * 0.81;
        let sample = |dx, dz| map.terrain(old_x + dx, old_z + dz);
        let gx = sample(span, 0.) - sample(-span, 0.);
        let gz = sample(0., span) - sample(0., -span);
        let g = gx.hypot(gz);
        if g > 0.01 && sample(span * gx / g, span * gz / g) - sole > 0.33 {
            self.stop_into(-gx / g, -gz / g);
        }
        self.x += self.vx * dt;
        self.z += self.vz * dt;
        if !(-24.5..=24.5).contains(&self.x) {
            self.vx = 0.;
            self.x = self.x.clamp(-24.5, 24.5);
        }
        if !(-18.5..=18.5).contains(&self.z) {
            self.vz = 0.;
            self.z = self.z.clamp(-18.5, 18.5);
        }

        for lamp in map.lamps {
            self.push_out((lamp.x, lamp.z), LAMP_BASE + radius);
        }
        for u in [-POST, POST] {
            self.push_out(map.gate.world(u, 0.), POST_BASE + radius);
        }
        for boulder in &map.stones {
            if !boulder.paving && boulder.top > sole + 0.18 {
                self.push_out((boulder.pose.x, boulder.pose.z), boulder.size[0] * 0.87 + radius * 0.83);
            }
        }
        let (u, v) = map.gate.local(self.x, self.z);
        let span = 1.52 + radius;
        let depth = 0.105 + radius;
        if u.abs() >= span || v.abs() >= depth {
            return f32::INFINITY;
        }
        let ceiling = map.gate_base() + BEAM_BOTTOM - SCALE * (1.55 + 0.6 * self.weights[2]);
        // A jump from underneath hits the underside; an airborne approach
        // hits the side. Keep the last valid side in gate-local coordinates.
        if sole > ceiling + 0.005 && (old_v.abs() >= depth || old_u.abs() >= span) {
            let (a, b) = if old_v.abs() >= depth {
                (u, old_v.signum() * depth)
            } else {
                (old_u.signum() * span, v)
            };
            let (x, z) = map.gate.world(a, b);
            let d = (x - self.x).hypot(z - self.z);
            if d > 0.00001 {
                self.stop_into((x - self.x) / d, (z - self.z) / d);
            }
            self.x = x;
            self.z = z;
            return f32::INFINITY;
        }
        ceiling
    }

    // Detach small beads from the trailing edge and let them land independently.
    fn droplets(&mut self, dt: f32) {
        self.drops.retain_mut(|d| {
            d.x += dt * d.vx;
            d.z += dt * d.vz;
            d.vy -= dt * 11.;
            d.y += dt * d.vy;
            d.remaining -= dt;
            d.remaining > 0. && d.y > scene().floor(d.x, d.z).max(WATER_LEVEL)
        });
        self.drip -= dt;
        if self.drip > 0. || !matches!(self.form, Form::Ink | Form::Water) || self.water_merge > 0.35 {
            return;
        }
        let speed = self.vx.hypot(self.vz);
        let water = self.form == Form::Water;
        if speed < 1.6 || (!water && self.height < 0.22) {
            return;
        }
        self.drip = 0.065;
        let spread = (self.time * 49.).cos() * 0.51;
        let trail = SCALE * if water { 0.73 } else { 1.02 };
        self.drops.push(Drop {
            x: self.x - trail * self.vx / speed,
            z: self.z - trail * self.vz / speed,
            y: self.height + self.floor() + SCALE * 0.45,
            vx: self.vx * 0.25 + spread * self.vz / speed,
            vz: self.vz * 0.25 - spread * self.vx / speed,
            vy: if water { 1.25 } else { -0.26 },
            remaining: 0.19,
            water,
        });
    }

    pub fn step(&mut self, dt: f32, input: ActionInput, mut play: impl FnMut(Sfx)) {
        if input.restart_pressed {
            *self = Self::new();
            return;
        }
        if input.pause_pressed {
            self.paused = !self.paused;
            play(Sfx::SwitchClick);
        }
        if self.paused {
            return;
        }
        if input.mold_pressed {
            self.close = !self.close;
        }
        let count = self.unlocked_forms.clamp(1, 5);
        let cur = (self.form as usize).min(count - 1);
        let next = if input.fuse_pressed {
            Form::Ink
        } else if input.next_elem_pressed {
            FORMS[(cur + 1) % count]
        } else if input.prev_elem_pressed {
            FORMS[(cur + count - 1) % count]
        } else {
            self.form
        };
        if next != self.form {
            self.form = next;
            self.turn = 1.;
            self.lift_speed -= 3.;
            play(match next {
                Form::Ink => Sfx::SwitchElem,
                Form::Water => Sfx::WaterDrop,
                Form::Wind => Sfx::WindWhoosh,
                Form::Fire => Sfx::FireIgnite,
                Form::Earth => Sfx::EarthThud,
            });
        }

        // Substep the spring and flight arc independently of the display rate.
        let steps = (dt * 120.).ceil().max(1.) as u32;
        for i in 0..steps {
            self.integrate(dt / steps as f32, input, i == 0 && input.jump_pressed, &mut play);
        }
    }

    fn integrate(&mut self, dt: f32, input: ActionInput, jump: bool, play: &mut impl FnMut(Sfx)) {
        self.time += dt;
        self.impact = (self.impact - 5. * dt).max(0.);
        self.splash = (self.splash - 1.35 * dt).max(0.);
        self.turn = (self.turn - 2.5 * dt).max(0.);
        self.squish = (self.squish - 3.6 * dt).max(0.);
        if self.hud_unlock_timer > 0. {
            self.hud_unlock_timer += dt;
            let u = (self.hud_unlock_timer / 0.42).clamp(0., 1.);
            let ease = 1. - (1. - u).powi(3);
            let prev = (self.unlocked_forms.saturating_sub(1)).max(1) as f32;
            self.hud_brush_span = prev + (self.unlocked_forms as f32 - prev) * ease;
            if self.hud_unlock_timer > 0.85 {
                self.hud_unlock_timer = 0.;
                self.hud_brush_span = self.unlocked_forms as f32;
            }
        } else {
            self.hud_brush_span += (self.unlocked_forms as f32 - self.hud_brush_span) * (1. - (-12. * dt).exp());
        }
        let follow = |rate: f32| 1. - (-rate * dt).exp();
        for (i, w) in self.weights.iter_mut().enumerate() {
            let target = (self.form as usize == i + 1) as u8 as f32;
            *w += (target - *w) * follow(13.);
        }
        let [water, wind, fire, earth] = self.weights;
        let old_floor = self.floor();
        let sole = old_floor + self.height;
        let was_wet = self.wet();
        let grounded = self.height <= 0.;
        let mut speed = 3.95 + water * 1.08 + wind * 0.4 + fire * 0.72 - earth * 1.52;
        speed *= 1.0 - 0.16 * self.carry_weight.clamp(0., 1.);
        if was_wet {
            speed *= 0.72 + 0.38 * water;
        }
        speed /= input.move_x.hypot(input.move_y).max(1.);
        let grip = follow(13. - 5. * water - 4. * earth);
        self.vx += (input.move_x * speed - self.vx) * grip;
        self.vz += (input.move_y * speed - self.vz) * grip;
        if !grounded {
            // Low mass cloud form catches a gust; stone carries its momentum.
            let drag = (0.55 + wind * 3.7) * (1. - earth * 0.96);
            self.vx += self.air_velocity[0] * dt * drag;
            self.vz += self.air_velocity[1] * dt * drag;
        }
        let ceiling = self.move_across(dt, sole);
        let floor = self.floor();
        // Track world-space altitude in flight. Walking down a gentle slope
        // follows the surface; stepping off a ledge starts a genuine fall.
        let descending = old_floor - floor;
        let (u, v) = scene().gate.local(self.x, self.z);
        let on_steps = (u - crate::scene::path_center(v)).abs() < 0.72 && (-5.5..3.75).contains(&v);
        let fall = grounded && !on_steps && descending > 1.35 * dt * self.vx.hypot(self.vz) + 0.002;
        if !grounded || fall {
            self.height = sole - floor;
            if fall {
                self.jumps = 1;
            }
        }
        if jump && self.jumps > 0 {
            let is_second = self.jumps == 1;
            self.vy = 6.5 - 1.35 * earth - wind - 0.72 * self.carry_weight.clamp(0., 1.) - if is_second { 0.85 } else { 0. };
            self.lift_speed = 4.8;
            self.jumps -= 1;
            play(if is_second { Sfx::DoubleJump } else { Sfx::Jump });
        }
        let gravity = 19. + 9. * earth - 6. * wind;
        self.vy -= gravity * dt;
        if input.jump_held && wind > 0.5 {
            self.vy = self.vy.max(-1.6);
        }
        self.height += self.vy * dt;
        if floor + self.height > ceiling {
            self.height = ceiling - floor;
            if self.vy > 0. {
                self.lift_speed = -3.;
            }
            self.vy = self.vy.min(0.);
        }
        if self.height <= 0. {
            self.height = 0.;
            let entered = !was_wet && self.wet();
            let landed = self.jumps != 2 && self.vy < -1.65;
            if landed {
                self.impact = 1.;
                self.lift_speed = (self.vy * 1.5).max(-13.);
            }
            if entered || (landed && self.wet()) {
                self.splash = 1.;
                let wl = self.water_level().unwrap_or(WATER_LEVEL);
                for i in 0..12 {
                    let (sx, sz) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
                    self.drops.push(Drop {
                        x: self.x + sx * 0.26,
                        z: self.z + sz * 0.26,
                        y: wl + 0.045,
                        vx: sx * 1.66 + 0.18 * self.vx,
                        vz: sz * 1.66 + 0.18 * self.vz,
                        vy: 1.05 + 0.38 * (i % 4) as f32,
                        remaining: 0.275,
                        water: true,
                    });
                }
                play(Sfx::WaterDrop);
            } else if landed {
                play(Sfx::Land);
            }
            self.jumps = 2;
            self.vy = 0.;
        }
        // Seamless Water-form merge into any water body: smoothly sinks torso and flares meniscus!
        let merge_target = if let Some(wl) = self.water_level() {
            let depth = smooth(-0.02, 0.09, wl - (floor + self.height));
            let grounded_factor = 1. - smooth(0.01, 0.20, self.height);
            water * depth * grounded_factor
        } else {
            0.
        };
        let merge_rate = if merge_target > self.water_merge { 10.5 } else { 17. };
        self.water_merge += (merge_target - self.water_merge) * follow(merge_rate);
        if self.wet() && self.form == Form::Fire {
            self.form = Form::Ink;
            self.turn = 0.75;
            if was_wet {
                play(Sfx::WaterDrop);
            }
        }
        self.droplets(dt);
        let pace = self.vx.hypot(self.vz);
        let breathe = 0.035 * (self.time * 3.5).sin() + pace * 0.01 * (self.time * 13.).sin();
        let stretch = breathe + 0.021 * self.vy.abs() - 0.015 * pace - 0.32 * self.squish;
        self.lift_speed += ((stretch - self.lift) * 310. - self.lift_speed * 15.) * dt;
        self.lift = (self.lift + self.lift_speed * dt).clamp(-0.35, 0.36);

        let idle = 1. - smooth(0.05, 1., pace);
        let glance = 0.18 * (self.time * 1.4).sin() + 0.08 * (self.time * 2.9).sin();
        // Project world velocity into camera-screen right/down axes (~18° oblique SE->NW yaw).
        let (fx, fz) = (4.4_f32 / 4.4_f32.hypot(13.5), 13.5_f32 / 4.4_f32.hypot(13.5));
        let screen_vx = self.vx * fz - self.vz * fx;
        let screen_vz = self.vx * fx + self.vz * fz;
        self.gaze[0] += (0.168 * screen_vx + idle * glance - self.gaze[0]) * follow(11.);
        self.gaze[1] +=
            (-0.117 * screen_vz + 0.025 * self.vy + 0.065 * (self.time * 2.1).cos() - self.gaze[1]) * follow(11.);
        let blink = 1. - smooth(0.01, 0.105, (self.time % 3.97 - 2.7).abs());
        self.blink = blink.max(smooth(0.35, 0.95, self.impact));
        self.zoom += (self.close as u8 as f32 - self.zoom) * follow(7.);
        let target = [
            self.x + 0.055 * self.vx,
            (0.52 + 0.27 * self.zoom) * self.height + floor,
            self.z + 0.055 * self.vz,
        ];
        for (v, goal) in self.camera.iter_mut().zip(target) {
            *v += (goal - *v) * follow(6.8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(hero: &mut Hero, frames: usize, input: ActionInput) {
        for _ in 0..frames {
            hero.step(1. / 60., input, |_| {});
        }
    }

    fn ink_at(x: f32, z: f32) -> Hero {
        let mut h = Hero::new();
        h.x = x;
        h.z = z;
        h.form = Form::Ink;
        h.weights = [0.; 4];
        h
    }

    #[test]
    fn diagonal_travel_is_normalized_and_frame_rate_independent() {
        let (x0, z0) = (10.0, 12.0);
        let mut axis = ink_at(x0, z0);
        let mut diagonal = ink_at(x0, z0);
        let mut slow = ink_at(x0, z0);
        let input = ActionInput {
            move_x: 1.,
            move_y: 1.,
            ..Default::default()
        };
        run(&mut axis, 45, ActionInput { move_y: 0., ..input });
        run(&mut diagonal, 45, input);
        for _ in 0..15 {
            slow.step(0.05, input, |_| {});
        }
        let axis_dx = axis.x - x0;
        let diag_dist = (diagonal.x - x0).hypot(diagonal.z - z0);
        assert!(axis_dx > 2.);
        assert!((diag_dist - axis_dx).abs() < 0.001);
        assert!((diagonal.x - slow.x).abs() < 0.001);
        assert!((diagonal.z - slow.z).abs() < 0.001);
    }

    #[test]
    fn double_jump_has_two_impulses_and_squashes_on_landing() {
        let mut h = ink_at(10.0, 12.0);
        let mut sounds = vec![];
        let mut peak: f32 = 0.;
        let mut squash: f32 = 0.;
        for tick in 0..100 {
            let input = ActionInput {
                jump_pressed: matches!(tick, 0 | 19 | 32),
                move_x: 1.,
                ..Default::default()
            };
            h.step(1. / 60., input, |s| sounds.push(s));
            peak = peak.max(h.height);
            if h.impact > 0. {
                squash = squash.min(h.lift);
            }
            if tick == 32 {
                assert_eq!(h.jumps, 0);
                assert!(!h.drops.is_empty());
            }
        }
        assert!(peak > 1.7 && squash < -0.15);
        assert_eq!(sounds, [Sfx::Jump, Sfx::DoubleJump, Sfx::Land]);
        assert_eq!(h.jumps, 2);
        assert_eq!(h.height, 0.);
        assert!(h.drops.is_empty());
    }

    #[test]
    fn rapid_form_switches_blend_and_return_to_ink() {
        let mut h = Hero::new();
        assert_eq!(h.form, Form::Ink);
        assert_eq!(h.unlocked_forms, 1);
        // Unlock all 5 forms to verify full wrap-around & blend behavior.
        h.unlocked_forms = 5;
        let prev = ActionInput {
            prev_elem_pressed: true,
            ..Default::default()
        };
        let next = ActionInput {
            next_elem_pressed: true,
            ..Default::default()
        };
        run(&mut h, 1, prev);
        assert_eq!(h.form, Form::Earth);
        for f in FORMS {
            run(&mut h, 1, next);
            assert_eq!(h.form, f);
            assert!(h.weights.iter().all(|v| *v >= 0.));
            assert!(h.weights.iter().sum::<f32>() <= 1.0001);
        }
        run(
            &mut h,
            1,
            ActionInput {
                fuse_pressed: true,
                ..Default::default()
            },
        );
        assert_eq!(h.form, Form::Ink);
        run(&mut h, 48, ActionInput::default());
        assert!(h.weights.iter().sum::<f32>() < 0.001);
    }

    #[test]
    fn dynamic_hud_brush_extends_smoothly_on_unlock() {
        let mut h = Hero::new();
        assert_eq!(h.unlocked_forms, 1);
        assert!((h.hud_brush_span - 1.0).abs() < 0.001);
        h.unlock_next_form();
        assert_eq!(h.unlocked_forms, 2);
        run(&mut h, 12, ActionInput::default());
        assert!(h.hud_brush_span > 1.2 && h.hud_brush_span < 1.98);
        run(&mut h, 30, ActionInput::default());
        assert!((h.hud_brush_span - 2.0).abs() < 0.01);
    }

    #[test]
    fn wind_can_glide_while_held() {
        let mut h = Hero::new();
        h.form = Form::Wind;
        h.weights = [0., 1., 0., 0.];
        let mut free = Hero::new();
        free.form = h.form;
        free.weights = h.weights;
        for i in 0..56 {
            let jump = ActionInput {
                jump_pressed: i == 0,
                ..Default::default()
            };
            run(&mut free, 1, jump);
            run(
                &mut h,
                1,
                ActionInput {
                    jump_held: true,
                    ..jump
                },
            );
        }
        assert_eq!(free.height, 0.);
        assert!(h.height > 0.31);
    }

    #[test]
    fn creek_pauses_and_resets_with_the_camera() {
        let initial = Hero::new();
        let mut h = Hero::new();
        h.unlocked_forms = 2;
        h.form = Form::Water;
        h.weights = [1., 0., 0., 0.];
        h.x = -5.4;
        h.z = 2.0;
        run(
            &mut h,
            94,
            ActionInput {
                move_x: -1.,
                ..Default::default()
            },
        );
        assert!(h.wet());
        assert!(h.water_merge > 0.7);
        run(
            &mut h,
            1,
            ActionInput {
                pause_pressed: true,
                ..Default::default()
            },
        );
        let before = (h.x, h.camera, h.time);
        run(
            &mut h,
            50,
            ActionInput {
                move_x: 1.,
                ..Default::default()
            },
        );
        assert_eq!(before, (h.x, h.camera, h.time));
        run(
            &mut h,
            1,
            ActionInput {
                restart_pressed: true,
                ..Default::default()
            },
        );
        assert_eq!(
            (h.x, h.z, h.camera, h.time, h.form, h.unlocked_forms),
            (initial.x, initial.z, initial.camera, 0., initial.form, 1)
        );
        assert!(!h.wet() && !h.paused && h.water_merge == 0.);
    }

    #[test]
    fn expanded_chapter1_adventure_props_mechanisms_and_hidden_branches_work() {
        let mut env = crate::physics::Environment::new();
        let mut hero = Hero::new();
        let mut story = crate::story::Story::new();
        assert_eq!(story.beat, crate::story::Beat::OpeningStillness);
        // 1. Advance through opening wake zoom-in cutscene (4.8s slow damped pull-out).
        for _ in 0..310 {
            hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
            env.step(1. / 60., &mut hero, ActionInput::default(), |_| {});
            story.step(1. / 60., &mut hero, &mut env, false, &mut |_| {});
        }
        assert_eq!(story.beat, crate::story::Beat::ExploreRingAndGate);

        // 2. Stochastic full-valley physics breeze propagates across the 64m × 48m world.
        env.trigger_breeze();
        assert!(env.take_breeze_started());
        for _ in 0..180 {
            env.step(1. / 60., &mut hero, ActionInput::default(), |_| {});
        }
        assert!(env.breeze_intensity() > 0.45);
        let [w_se, _] = env.wind(14.0, 11.0);
        let [w_nw, _] = env.wind(-4.1, -12.4);
        assert!(w_se < -0.4 && w_nw < -0.4, "expected 64m valley wind, got se={w_se} nw={w_nw}");

        // 3. Zone 3: Chained two-tier rolling stones cascade into creek.
        hero.x = 2.4;
        hero.z = 6.8;
        for _ in 0..90 {
            story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        }
        assert!(story.stone1_pushed && story.stone2_slide > 0.95);

        // 4. Zone 4 -> Zone 5: Pick up zero-inventory Hardwood Wedge in Root Forest & lock distant Seesaw pivot!
        hero.x = crate::scene::ROOT_HOLLOW_POS.0;
        hero.z = crate::scene::ROOT_HOLLOW_POS.1;
        story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        assert_eq!(story.carried, crate::story::CarriedProp::HardwoodWedge);
        hero.x = -6.2;
        hero.z = 1.4;
        story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        assert!(story.wedge_locked);
        assert_eq!(story.carried, crate::story::CarriedProp::None);

        // 5. Zone 6a -> Zone 6b: Pick up heavy Pierced Resonant Stone in SW Cove -> unlock Twin Resonant Pillars!
        hero.x = crate::scene::SW_COVE_CENTER.0;
        hero.z = crate::scene::SW_COVE_CENTER.1;
        story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        assert_eq!(story.carried, crate::story::CarriedProp::ResonantStone);
        assert!(hero.carry_weight > 0.8);
        hero.x = crate::scene::RESONANCE_PILLAR_POS.0;
        hero.z = crate::scene::RESONANCE_PILLAR_POS.1;
        story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        assert!(story.resonance_unlocked);
        assert_eq!(story.carried, crate::story::CarriedProp::None);
        assert!(hero.carry_weight < 0.01);

        // 6. Hidden Branch A: Collect all 3 river-etched pebbles -> Ancient Relief Alcove opens!
        for &(px, pz) in &[(18.6_f32, 14.2_f32), (21.4, -1.6), (-13.8, -8.4)] {
            hero.x = px;
            hero.z = pz;
            story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        }
        assert_eq!(story.pebbles_found, [true, true, true]);
        for _ in 0..90 {
            story.step(1. / 60., &mut hero, &mut env, false, &mut |_| {});
        }
        assert!(story.alcove_open > 0.9);

        // 7. Hidden Branch C: Slow-walk up to Shy Moss-Shell Critter & nudge driftwood -> River Bridge rises!
        hero.vx = 0.2;
        hero.vz = 0.0;
        hero.x = -9.8;
        hero.z = 8.2;
        for _ in 0..40 {
            story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        }
        assert!(story.turtle_bridge);
        assert!(story.dynamic_floor(-8.2, 6.4).is_some());

        // 8. Zone 6c: Step into NW Upper Cliff Spring Pool -> Water Form awakens!
        hero.x = crate::scene::UPPER_POOL_X;
        hero.z = crate::scene::UPPER_POOL_Z;
        story.step(1. / 60., &mut hero, &mut env, true, &mut |_| {});
        assert_eq!(hero.unlocked_forms, 2);
        assert_eq!(hero.form, Form::Water);
        assert_eq!(story.beat, crate::story::Beat::WaterAwakened);
    }

    #[test]
    fn all_elevated_zones_are_returnable_with_zero_soft_locks() {
        // Walkability & returnability guarantee: jumping off ANY upper terrace or cliff into the creek or
        // low meadow can ALWAYS walk/hop back up onto the main road and return to every upper plateau!
        let walk_route = |waypoints: &[(f32, f32)]| -> (f32, f32, f32) {
            let mut h = ink_at(waypoints[0].0, waypoints[0].1);
            for &(tx, tz) in &waypoints[1..] {
                for tick in 0..420 {
                    let dx = tx - h.x;
                    let dz = tz - h.z;
                    let d = dx.hypot(dz);
                    if d < 0.55 {
                        break;
                    }
                    let need_hop = tick % 42 == 20 && h.jumps == 2;
                    h.step(
                        1. / 60.,
                        ActionInput {
                            move_x: dx / d,
                            move_y: dz / d,
                            jump_pressed: need_hop,
                            ..Default::default()
                        },
                        |_| {},
                    );
                }
            }
            (h.x, h.z, h.floor())
        };

        // 1. Dropped into lower creek (-8.0, 2.0) -> walk out east bank -> climb west ramp back to Archway (8.2, 2.8)!
        let (x, z, y) = walk_route(&[(-8.0, 2.0), (-3.5, 2.8), (1.0, 3.5), (5.5, 3.6), (8.2, 2.8)]);
        assert!((x - 8.2).hypot(z - 2.8) < 1.2 && y > 0.75, "creek->archway failed: ({x},{z}) y={y}");

        // 2. Dropped off SW Cove (-15.8, 9.8) -> wade back across creek -> return to main road (8.2, 2.8)!
        let (x, z, y) = walk_route(&[(-15.8, 9.8), (-11.4, 7.6), (-5.5, 6.4), (0.5, 5.2), (5.4, 3.2), (8.2, 2.8)]);
        assert!((x - 8.2).hypot(z - 2.8) < 1.2 && y > 0.75, "sw_cove->archway failed: ({x},{z}) y={y}");

        // 3. Dropped off Root Forest south flank (17.5, 0.2) -> south return trail -> back up to Root Hollow (19.6, -6.8)!
        let (x, z, y) = walk_route(&[(17.5, 0.2), (13.4, 1.8), (10.8, 0.4), (13.6, -2.2), (16.6, -4.7), (19.6, -6.8)]);
        assert!((x - 19.6).hypot(z - (-6.8)) < 1.2 && y > 1.70, "root_drop->hollow failed: ({x},{z}) y={y}");

        // 4. Dropped off High Cliff into NW creek (-9.0, -5.0) -> wade east -> climb dry switchback all the way back to High Cliff Overlook (-4.1, -12.4)!
        let (x, z, y) = walk_route(&[(-9.0, -5.0), (-4.5, -4.4), (-3.2, -4.1), (-2.8, -6.3), (-2.6, -7.8), (-3.1, -10.1), (-4.1, -12.4)]);
        assert!((x - (-4.1)).hypot(z - (-12.4)) < 1.2 && y > 2.0, "cliff_drop->overlook failed: ({x},{z}) y={y}");
    }
}

#[cfg(test)]
mod contacts {
    use super::*;

    #[test]
    fn rotated_posts_block_contact_without_removing_slide() {
        let mut hero = Hero::new();
        let center = scene().gate.world(-POST, 0.);
        hero.x = center.0;
        hero.z = center.1 + POST_BASE + hero.radius() - 0.03;
        hero.vx = 1.8;
        hero.vz = -1.;
        hero.move_across(1. / 120., hero.floor());
        assert!((hero.x - center.0).hypot(hero.z - center.1) >= hero.radius() + POST_BASE - 0.0001);
        assert!(hero.vx > 1.7 && hero.vz > -0.1);
    }

    #[test]
    fn jump_below_gate_is_limited_and_crossing_works_both_ways() {
        let map = scene();
        let mut h = Hero::new();
        h.form = Form::Ink;
        h.weights = [0.; 4];
        (h.x, h.z) = map.gate.world(0., 0.);
        let mut peak: f32 = 0.;
        for i in 0..50 {
            h.step(
                1. / 60.,
                ActionInput {
                    jump_pressed: i == 0,
                    ..Default::default()
                },
                |_| {},
            );
            peak = peak.max(h.height);
            assert!(h.height + h.floor() + 1.55 * SCALE <= map.gate_base() + BEAM_BOTTOM + 0.001);
        }
        assert!(peak > 0.32 && h.jumps == 2);

        // Walk up the stepping stones through the rotated boulder archway and back out.
        let mut h = Hero::new();
        h.form = Form::Ink;
        h.weights = [0.; 4];
        (h.x, h.z) = map.gate.world(crate::scene::path_center(2.4), 2.4);
        let (fx, fz) = (map.gate.sin, -map.gate.cos);
        for _ in 0..105 {
            let (u, v) = map.gate.local(h.x, h.z);
            let steer = ((crate::scene::path_center(v - 0.4) - u) * 1.1).clamp(-0.6, 0.6);
            let mx = fx + steer * map.gate.cos;
            let mz = fz + steer * map.gate.sin;
            h.step(1. / 60., ActionInput { move_x: mx, move_y: mz, ..Default::default() }, |_| {});
        }
        let (u, v) = map.gate.local(h.x, h.z);
        assert!(u.abs() < 0.32 && v < -1.5 && h.floor() > 0.75, "north: u={u} v={v} floor={}", h.floor());

        for _ in 0..115 {
            let (u, v) = map.gate.local(h.x, h.z);
            let steer = ((crate::scene::path_center(v + 0.4) - u) * 1.1).clamp(-0.6, 0.6);
            let mx = -fx + steer * map.gate.cos;
            let mz = -fz + steer * map.gate.sin;
            h.step(1. / 60., ActionInput { move_x: mx, move_y: mz, ..Default::default() }, |_| {});
        }
        let (_, v) = map.gate.local(h.x, h.z);
        assert!(v > 1.5, "south: v={v}");
    }

    #[test]
    fn steep_face_blocks_walking_but_a_jump_reaches_the_terrace() {
        let map = scene();
        let mut h = Hero::new();
        h.form = Form::Ink;
        h.weights = [0.; 4];
        (h.x, h.z) = map.gate.world(1.85, 1.85);
        let (fx, fz) = (map.gate.sin, -map.gate.cos);
        for _ in 0..28 {
            h.step(
                1. / 60.,
                ActionInput {
                    move_x: fx,
                    move_y: fz,
                    ..Default::default()
                },
                |_| {},
            );
        }
        assert!(h.floor() < 0.35, "expected blocked below cliff, got floor={}", h.floor());
        for i in 0..55 {
            h.step(
                1. / 60.,
                ActionInput {
                    move_x: if i < 14 { fx } else { 0. },
                    move_y: if i < 14 { fz } else { 0. },
                    jump_pressed: i == 0,
                    ..Default::default()
                },
                |_| {},
            );
        }
        assert!(h.floor() > 0.7 && h.jumps == 2, "{} {} {}", h.x, h.z, h.floor());
    }
}
