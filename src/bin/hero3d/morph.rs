//! Multi-stage 3D elemental morph state machine & transition VFX (adapted from 2D hero_lab):
//! - Entering an element from Origin (`Ink -> Water/Wind/Fire/Earth`):
//!     Straining (~0.28s trembling inward compression + `> <` eyes)
//!     -> Element-specific Transition burst (~0.46–0.52s smoothstep shape/color morph + 3D burst FX):
//!        * Fire:  explosive radial swell + buoyant hop + curled gold-to-crimson 3D flame wisps
//!        * Water: smooth puddle melt + radial liquid surface ripple + translucent aqua splash drops
//!        * Wind:  popcorn-kernel elastic pop + buoyant hop + fluffy dispersing popcorn cloudlets
//!        * Earth: heavy petrify thud squash + ground dust billows + tumbling faceted 3D stone chips
//! - Reverting to Origin (`Element -> Ink`):
//!     Element-specific smooth revert (~0.52–0.54s, zero 1-frame snap):
//!        * Fire:  cooling ember crimson -> burnt charcoal + lazy rising smoke puffs + brief daze blink
//!        * Water: smooth condensation back into Origin orb + shedding splash droplets
//!        * Wind:  gentle cloud expansion & fade as Origin emerges + dispersing cloudlets + eye blend
//!        * Earth: stone shell crumbles into 12 tumbling 3D rock chunks + floor dust + elastic relief
//! - Direct cross-form switching (`Element A -> Element B`):
//!     Emits A's exit FX + smooth convex cross-fade into B with B's arrival burst (never snaps).

use super::{
    flat,
    gpu::flush,
    garden::rgb,
    scene::{scene, WATER_LEVEL},
    sim::{Form, SCALE},
};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MorphPhase {
    #[default]
    Idle,
    /// Origin black orb trembling & bracing (`> <` eyes) right before bursting into an element.
    Straining,
    /// Smoothly morphing shape/material from `start_weights` -> `target_weights` with element burst FX.
    Transitioning,
    /// Reverting from an element back to Origin (`Ink`) with cooling/condensing/deflating/crumbling FX.
    Reverting,
}

#[derive(Clone, Copy, Debug)]
pub enum MorphParticleKind {
    /// Translucent aqua water splash drop (melting / condensing).
    WaterDrop,
    /// Fluffy pale-mint / ivory popcorn cloudlet (wind pop / deflate).
    Cloudlet,
    /// Billowing warm-grey charcoal smoke puff (fire extinguish).
    Smoke,
    /// Ground thud dust puff (earth slam / crumble).
    Dust,
    /// Tumbling faceted 3D stone chip (earth slam / crumble).
    StoneChip { tone: u8, rot: f32, ang_vel: f32, axis: [f32; 3] },
    /// Curled tapered 3D flame tongue wisp (fire ignition).
    FlameWisp {
        launch_ang: f32,
        curl_sign: f32,
        coil_r: f32,
        spin: f32,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct MorphParticle {
    pub kind: MorphParticleKind,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub r0: f32,
    pub r1: f32,
    pub age: f32,
    pub max_age: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MorphImpulse {
    pub lift_speed: f32,
    pub impact: f32,
    pub splash: f32,
}

pub struct MorphFx {
    pub phase: MorphPhase,
    pub from_form: Form,
    pub target_form: Form,
    pub start_weights: [f32; 4],
    pub target_weights: [f32; 4],
    pub timer: f32,
    pub duration: f32,
    /// 0..1 straining intensity (`> <` eyes, inward tremble & brace).
    pub strain: f32,
    /// Signed radial burst/pop scale offset for `actor.vert` (positive = burst swell, negative = thud squash).
    pub burst_swell: f32,
    /// 0..1 Fire cooling progress (shifts flame -> ember crimson -> charcoal as flame retracts).
    pub cool_p: f32,
    /// 0..1 radial liquid ripple energy (Water melt/condense surface wave).
    pub ripple: f32,
    /// Subtle position tremor vector during `Straining`.
    pub jitter: [f32; 3],
    /// Brief comical daze-blink timer after extinguishing Fire back to Ink.
    pub daze_blink: f32,
    burst_fired: bool,
    rng: u64,
    pub particles: Vec<MorphParticle>,
}

impl Default for MorphFx {
    fn default() -> Self {
        Self::new()
    }
}

pub fn weights_for(form: Form) -> [f32; 4] {
    let mut w = [0.; 4];
    if form != Form::Ink {
        w[form as usize - 1] = 1.;
    }
    w
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn next_rand(rng: &mut u64) -> f32 {
    let mut x = *rng;
    if x == 0 {
        x = 0xD1B5_4A32_D192_ED03;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *rng = x;
    ((x >> 40) as f32) / ((1u32 << 24) as f32)
}

fn rand_range(rng: &mut u64, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * next_rand(rng)
}

impl MorphFx {
    pub fn new() -> Self {
        Self {
            phase: MorphPhase::Idle,
            from_form: Form::Ink,
            target_form: Form::Ink,
            start_weights: [0.; 4],
            target_weights: [0.; 4],
            timer: 0.,
            duration: 0.45,
            strain: 0.,
            burst_swell: 0.,
            cool_p: 0.,
            ripple: 0.,
            jitter: [0.; 3],
            daze_blink: 0.,
            burst_fired: false,
            rng: 0x9E37_79B9_7F4A_7C15,
            particles: Vec::with_capacity(32),
        }
    }

    /// Shader uniform `[strain, burst_swell, cool_p, ripple]`.
    pub fn shader_uniform(&self) -> [f32; 4] {
        [self.strain, self.burst_swell, self.cool_p, self.ripple]
    }

    /// Begin a morph transition from `current_weights` / `prev_form` to `next_form`.
    /// Returns an immediate impulse to apply to the hero spring/impact state.
    pub fn start(
        &mut self,
        prev_form: Form,
        next_form: Form,
        current_weights: [f32; 4],
        hero_pos: (f32, f32, f32),
        hero_vel: (f32, f32),
        skip_strain: bool,
    ) -> MorphImpulse {
        let mut imp = MorphImpulse::default();
        self.from_form = prev_form;
        self.target_form = next_form;
        self.start_weights = current_weights;
        self.target_weights = weights_for(next_form);
        self.timer = 0.;
        self.strain = 0.;
        self.burst_swell = 0.;
        self.cool_p = 0.;
        self.ripple = 0.;
        self.jitter = [0.; 3];
        self.burst_fired = false;

        let active_sum: f32 = current_weights.iter().sum();

        if next_form == Form::Ink {
            // Reverting from an elemental form back to Origin Ink!
            self.phase = MorphPhase::Reverting;
            self.duration = match prev_form {
                Form::Fire => 0.54,
                Form::Water => 0.50,
                Form::Wind => 0.52,
                Form::Earth => 0.52,
                Form::Ink => 0.35,
            };
            if active_sum > 0.12 {
                imp = self.emit_exit_fx(prev_form, hero_pos, hero_vel);
            }
            if prev_form == Form::Fire && active_sum > 0.2 {
                self.daze_blink = 0.65;
            }
        } else if !skip_strain && prev_form == Form::Ink && active_sum < 0.18 {
            // Origin -> Element: classic 2D-inspired Straining anticipation (`> <` tremble) -> Burst!
            self.phase = MorphPhase::Straining;
            self.duration = match next_form {
                Form::Wind => 0.26,
                Form::Water | Form::Fire | Form::Earth => 0.28,
                Form::Ink => 0.0,
            };
            imp.lift_speed = -1.8;
        } else {
            // Direct cross-form switch (Element A -> Element B) or story awakening (skip_strain):
            // Emit A's exit FX if leaving an active element, then smoothly cross-blend with B's arrival burst!
            if prev_form != Form::Ink && active_sum > 0.15 {
                let exit_imp = self.emit_exit_fx(prev_form, hero_pos, hero_vel);
                imp.lift_speed += exit_imp.lift_speed * 0.4;
            }
            self.phase = MorphPhase::Transitioning;
            self.duration = match next_form {
                Form::Water => 0.52,
                Form::Fire => 0.50,
                Form::Wind => 0.48,
                Form::Earth => 0.46,
                Form::Ink => 0.45,
            };
            let enter_imp = self.emit_enter_fx(next_form, hero_pos, hero_vel);
            imp.lift_speed += enter_imp.lift_speed;
            imp.impact = imp.impact.max(enter_imp.impact);
            imp.splash = imp.splash.max(enter_imp.splash);
            self.burst_fired = true;
        }
        imp
    }

    /// Advance the morph state machine and return any impulse to apply this substep.
    pub fn step(
        &mut self,
        dt: f32,
        time: f32,
        current_form: Form,
        weights: &mut [f32; 4],
        hero_pos: (f32, f32, f32),
        hero_vel: (f32, f32),
    ) -> MorphImpulse {
        self.step_inner(dt, time, current_form, weights, hero_pos, hero_vel, None)
    }

    /// Advance the morph state machine on a flat stage (e.g. white loading screen) without touching `scene()`.
    pub fn step_flat(
        &mut self,
        dt: f32,
        time: f32,
        current_form: Form,
        weights: &mut [f32; 4],
        hero_pos: (f32, f32, f32),
        hero_vel: (f32, f32),
        flat_floor: f32,
    ) -> MorphImpulse {
        self.step_inner(dt, time, current_form, weights, hero_pos, hero_vel, Some(flat_floor))
    }

    fn step_inner(
        &mut self,
        dt: f32,
        time: f32,
        current_form: Form,
        weights: &mut [f32; 4],
        hero_pos: (f32, f32, f32),
        hero_vel: (f32, f32),
        flat_floor: Option<f32>,
    ) -> MorphImpulse {
        let mut imp = MorphImpulse::default();

        if self.daze_blink > 0. {
            self.daze_blink = (self.daze_blink - dt).max(0.);
        }

        match self.phase {
            MorphPhase::Idle => {
                self.strain = 0.;
                self.burst_swell *= (-14. * dt).exp();
                self.cool_p = 0.;
                self.ripple *= (-8. * dt).exp();
                self.jitter = [0.; 3];
                self.target_weights = weights_for(current_form);
                // Keep weights gently locked to target in case of tiny residual drift
                let follow = 1. - (-10. * dt).exp();
                for (w, &goal) in weights.iter_mut().zip(&self.target_weights) {
                    *w += (goal - *w) * follow;
                }
            }
            MorphPhase::Straining => {
                self.timer += dt;
                let p = (self.timer / self.duration.max(0.05)).clamp(0., 1.);
                self.strain = p;
                self.cool_p = 0.;
                self.ripple = 0.;
                // High-frequency escalating tremor + slight inward compression before burst!
                let amp = (0.28 + p * p) * 0.026 * SCALE;
                self.jitter = [
                    (time * 74.).sin() * amp + (time * 123.).cos() * amp * 0.45,
                    (time * 91.).cos() * amp * 0.35,
                    (time * 82.).cos() * amp,
                ];
                self.burst_swell = -0.11 * p * p;

                // Keep body on Origin during straining, gently decaying any tiny stale weights
                let decay = 1. - (-12. * dt).exp();
                for w in weights.iter_mut() {
                    *w += (0. - *w) * decay;
                }

                if p >= 1.0 {
                    // Snapshot weights at burst launch and transition into the element!
                    self.start_weights = *weights;
                    self.phase = MorphPhase::Transitioning;
                    self.timer = 0.;
                    self.strain = 0.;
                    self.jitter = [0.; 3];
                    self.duration = match self.target_form {
                        Form::Water => 0.52,
                        Form::Fire => 0.50,
                        Form::Wind => 0.48,
                        Form::Earth => 0.46,
                        Form::Ink => 0.45,
                    };
                    imp = self.emit_enter_fx(self.target_form, hero_pos, hero_vel);
                    self.burst_fired = true;
                }
            }
            MorphPhase::Transitioning => {
                self.timer += dt;
                let u = (self.timer / self.duration.max(0.05)).clamp(0., 1.);
                // Smooth cubic ease-out-in curve so color & silhouette bloom in sync with the burst!
                let blend = smoothstep(u.powf(0.72));
                for i in 0..4 {
                    weights[i] = self.start_weights[i] + (self.target_weights[i] - self.start_weights[i]) * blend;
                }
                self.strain = 0.;
                self.cool_p = 0.;
                self.jitter = [0.; 3];

                // Element-specific elastic burst / melt / pop / slam envelopes (ported from 2D hero_lab!)
                match self.target_form {
                    Form::Fire => {
                        // Explosive ignition swell (+0.42 overshoot -> slight -0.06 undershoot -> 0.0)
                        self.burst_swell = if u < 0.18 {
                            let s = u / 0.18;
                            let ease = 1. - (1. - s).powi(3);
                            -0.08 + 0.50 * ease
                        } else {
                            let s = (u - 0.18) / 0.82;
                            0.42 * (-s * 4.5).exp() * (s * TAU * 0.85).cos()
                        };
                        self.ripple = 0.;
                    }
                    Form::Wind => {
                        // Popcorn-kernel radial pop (+0.38 overshoot -> playful elastic settle)
                        self.burst_swell = if u < 0.20 {
                            let s = u / 0.20;
                            let ease = 1. - (1. - s).powi(3);
                            -0.12 + 0.50 * ease
                        } else {
                            let s = (u - 0.20) / 0.80;
                            0.38 * (-s * 4.8).exp() * (s * 5.4).cos()
                        };
                        self.ripple = 0.;
                    }
                    Form::Water => {
                        // Smooth liquid puddle melt ripple
                        self.burst_swell = 0.08 * (u * PI).sin();
                        self.ripple = (1. - u).powf(1.4);
                    }
                    Form::Earth => {
                        // Heavy petrify slam squash -> crisp elastic stone lock-in
                        let damp = (-u * 6.5).exp();
                        self.burst_swell = -0.18 * damp * (u * 8.5).cos();
                        self.ripple = 0.;
                    }
                    Form::Ink => {
                        self.burst_swell = 0.;
                        self.ripple = 0.;
                    }
                }

                if u >= 1.0 {
                    *weights = self.target_weights;
                    self.phase = MorphPhase::Idle;
                    self.burst_swell = 0.;
                    self.ripple = 0.;
                }
            }
            MorphPhase::Reverting => {
                self.timer += dt;
                let u = (self.timer / self.duration.max(0.05)).clamp(0., 1.);
                let blend = smoothstep(u);
                for i in 0..4 {
                    weights[i] = self.start_weights[i] * (1. - blend);
                }
                self.strain = 0.;
                self.jitter = [0.; 3];

                match self.from_form {
                    Form::Fire => {
                        // Dying ember cool-down & gentle charcoal retract
                        self.cool_p = u;
                        self.burst_swell = -0.07 * (u * PI).sin();
                        self.ripple = 0.;
                    }
                    Form::Water => {
                        self.cool_p = 0.;
                        self.burst_swell = 0.;
                        self.ripple = (1. - u).powf(1.3) * 0.85;
                    }
                    Form::Wind => {
                        // Cloud gently swells & disperses while Origin condenses back inside
                        self.cool_p = 0.;
                        self.burst_swell = 0.14 * (u * PI).sin();
                        self.ripple = 0.;
                    }
                    Form::Earth => {
                        // Stone shell pops slightly outward as chunks flake away
                        self.cool_p = 0.;
                        self.burst_swell = 0.10 * (u * PI).sin();
                        self.ripple = 0.;
                    }
                    Form::Ink => {
                        self.cool_p = 0.;
                        self.burst_swell = 0.;
                        self.ripple = 0.;
                    }
                }

                if u >= 1.0 {
                    *weights = [0.; 4];
                    self.phase = MorphPhase::Idle;
                    self.cool_p = 0.;
                    self.burst_swell = 0.;
                    self.ripple = 0.;
                }
            }
        }

        // Advance 3D morph particles
        let floor_at = |x: f32, z: f32| match flat_floor {
            Some(y) => y,
            None if crate::chapter::current() == crate::chapter::Chapter::Gorge => crate::chapter::ground(x, z, hero_pos.1),
            None => scene().floor(x, z),
        };
        for p in &mut self.particles {
            p.age += dt;
            match &mut p.kind {
                MorphParticleKind::WaterDrop => {
                    p.vy -= 10.5 * dt;
                    p.vx *= (-0.8 * dt).exp();
                    p.vz *= (-0.8 * dt).exp();
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                    let floor = match flat_floor {
                        Some(y) => y,
                        None if crate::chapter::current() == crate::chapter::Chapter::Gorge => floor_at(p.x, p.z),
                        None => floor_at(p.x, p.z).max(WATER_LEVEL),
                    };
                    if p.y < floor + 0.02 {
                        p.y = floor + 0.02;
                        p.age = p.age.max(p.max_age * 0.88);
                    }
                }
                MorphParticleKind::Cloudlet => {
                    let drag = (-3.5 * dt).exp();
                    p.vx *= drag;
                    p.vz *= drag;
                    p.vy = p.vy * drag + 0.55 * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                }
                MorphParticleKind::Smoke => {
                    let drag = (-2.4 * dt).exp();
                    p.vx *= drag;
                    p.vz *= drag;
                    p.vy = p.vy * (-1.2 * dt).exp() + 0.65 * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                }
                MorphParticleKind::Dust => {
                    let drag = (-4.8 * dt).exp();
                    p.vx *= drag;
                    p.vz *= drag;
                    p.vy *= drag;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                    let floor = floor_at(p.x, p.z);
                    if p.y < floor + 0.03 {
                        p.y = floor + 0.03;
                    }
                }
                MorphParticleKind::StoneChip { rot, ang_vel, .. } => {
                    p.vy -= 15.5 * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                    *rot += *ang_vel * dt;
                    let floor = floor_at(p.x, p.z) + p.r0 * 0.5;
                    if p.y < floor {
                        p.y = floor;
                        p.vy = -p.vy * 0.28;
                        p.vx *= 0.65;
                        p.vz *= 0.65;
                        *ang_vel *= 0.6;
                    }
                }
                MorphParticleKind::FlameWisp { .. } => {
                    let drag = (-3.2 * dt).exp();
                    p.vx *= drag;
                    p.vz *= drag;
                    p.vy = p.vy * (-1.6 * dt).exp() + 1.45 * dt;
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                    p.z += p.vz * dt;
                }
            }
        }
        self.particles.retain(|p| p.age < p.max_age);

        imp
    }

    /// Emit a small trailing dust puff as a polygonal stone facet clunks over the ground while rolling.
    pub fn emit_roll_dust(&mut self, (x, y, z): (f32, f32, f32), (vx, vz): (f32, f32)) {
        let speed = vx.hypot(vz).max(0.01);
        let (dx, dz) = (vx / speed, vz / speed);
        let r0 = SCALE * 0.14;
        let r1 = r0 * 1.85;
        let max_age = rand_range(&mut self.rng, 0.24, 0.36);
        let spread = rand_range(&mut self.rng, -0.35, 0.35);
        let vy = rand_range(&mut self.rng, 0.14, 0.28);
        self.particles.push(MorphParticle {
            kind: MorphParticleKind::Dust,
            x: x - dx * SCALE * 0.42 + dz * spread * 0.18,
            y: y + 0.04,
            z: z - dz * SCALE * 0.42 - dx * spread * 0.18,
            vx: -dx * 0.55 + dz * spread,
            vy,
            vz: -dz * 0.55 - dx * spread,
            r0,
            r1,
            age: 0.,
            max_age,
        });
    }

    /// Spawn element-specific arrival burst FX when entering `form`.
    fn emit_enter_fx(&mut self, form: Form, (x, y, z): (f32, f32, f32), (vx, vz): (f32, f32)) -> MorphImpulse {
        let mut imp = MorphImpulse::default();
        self.rng ^= (x.to_bits() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ (z.to_bits() as u64);
        let cy = y + SCALE * 0.55;

        match form {
            Form::Fire => {
                imp.lift_speed = 4.2;
                // 6 curled 3D flame wisps erupting around the hero!
                let count = 6usize;
                for i in 0..count {
                    let ang = (i as f32 / count as f32) * TAU + rand_range(&mut self.rng, -0.28, 0.28);
                    let dist = SCALE * rand_range(&mut self.rng, 0.55, 0.85);
                    let spd = rand_range(&mut self.rng, 1.1, 1.9);
                    let curl_sign = if i % 2 == 0 { 1. } else { -1. };
                    let coil_r = SCALE * rand_range(&mut self.rng, 0.26, 0.44);
                    let spin = rand_range(&mut self.rng, 1.4, 2.5);
                    let max_age = rand_range(&mut self.rng, 0.38, 0.56);
                    let r0 = SCALE * rand_range(&mut self.rng, 0.11, 0.18);
                    let y0 = cy + rand_range(&mut self.rng, -0.04, 0.14);
                    let vy = rand_range(&mut self.rng, 0.8, 1.6);
                    self.particles.push(MorphParticle {
                        kind: MorphParticleKind::FlameWisp {
                            launch_ang: ang,
                            curl_sign,
                            coil_r,
                            spin,
                        },
                        x: x + ang.cos() * dist,
                        y: y0,
                        z: z + ang.sin() * dist,
                        vx: ang.cos() * spd + vx * 0.25,
                        vy,
                        vz: ang.sin() * spd + vz * 0.25,
                        r0,
                        r1: r0 * 0.3,
                        age: 0.,
                        max_age,
                    });
                }
            }
            Form::Water => {
                imp.lift_speed = -2.6;
                imp.splash = 0.85;
                self.spawn_water_drops((x, cy, z), (vx, vz), 10, 1.0);
            }
            Form::Wind => {
                imp.lift_speed = 3.8;
                self.spawn_cloudlets((x, cy, z), (vx, vz), 8, 1.0);
            }
            Form::Earth => {
                imp.lift_speed = -6.2;
                imp.impact = 0.85;
                self.spawn_dust((x, y + 0.04, z), 8, 1.0);
                self.spawn_stone_chips((x, cy, z), (vx, vz), 7, 0.92);
            }
            Form::Ink => {}
        }
        imp
    }

    /// Spawn element-specific exit/revert FX when leaving `form`.
    fn emit_exit_fx(&mut self, form: Form, (x, y, z): (f32, f32, f32), (vx, vz): (f32, f32)) -> MorphImpulse {
        let mut imp = MorphImpulse::default();
        self.rng ^= (y.to_bits() as u64).wrapping_mul(0x94D0_49BB_1331_11EB) ^ (x.to_bits() as u64);
        let cy = y + SCALE * 0.55;

        match form {
            Form::Fire => {
                imp.lift_speed = -2.2;
                // 6 billowing charcoal snuff-out smoke puffs rising lazily upward!
                for i in 0..6 {
                    let ang = (i as f32 / 6.) * TAU + rand_range(&mut self.rng, -0.32, 0.32);
                    let dist = SCALE * rand_range(&mut self.rng, 0.28, 0.62);
                    let spd = rand_range(&mut self.rng, 0.35, 0.75);
                    let r0 = SCALE * rand_range(&mut self.rng, 0.18, 0.26);
                    let r1 = r0 * rand_range(&mut self.rng, 1.6, 2.2);
                    let max_age = rand_range(&mut self.rng, 0.58, 0.88);
                    let y0 = cy + rand_range(&mut self.rng, 0.0, 0.16);
                    let vy = rand_range(&mut self.rng, 0.55, 1.05);
                    self.particles.push(MorphParticle {
                        kind: MorphParticleKind::Smoke,
                        x: x + ang.cos() * dist,
                        y: y0,
                        z: z + ang.sin() * dist,
                        vx: ang.cos() * spd + vx * 0.2,
                        vy,
                        vz: ang.sin() * spd + vz * 0.2,
                        r0,
                        r1,
                        age: 0.,
                        max_age,
                    });
                }
            }
            Form::Water => {
                imp.splash = 0.65;
                self.spawn_water_drops((x, cy, z), (vx, vz), 8, 1.08);
            }
            Form::Wind => {
                imp.lift_speed = -1.6;
                self.spawn_cloudlets((x, cy, z), (vx, vz), 9, 1.08);
            }
            Form::Earth => {
                imp.lift_speed = 2.6;
                self.spawn_dust((x, y + 0.04, z), 7, 0.88);
                self.spawn_stone_chips((x, cy, z), (vx, vz), 12, 1.18);
            }
            Form::Ink => {}
        }
        imp
    }

    fn spawn_water_drops(&mut self, (x, cy, z): (f32, f32, f32), (vx, vz): (f32, f32), count: usize, intensity: f32) {
        for i in 0..count {
            let ang = (i as f32 / count.max(1) as f32) * TAU + rand_range(&mut self.rng, -0.24, 0.24);
            let dist = SCALE * rand_range(&mut self.rng, 0.45, 0.80);
            let spd = rand_range(&mut self.rng, 1.25, 2.25) * intensity;
            let r0 = SCALE * rand_range(&mut self.rng, 0.11, 0.19);
            let max_age = rand_range(&mut self.rng, 0.38, 0.62);
            let y0 = cy + rand_range(&mut self.rng, -0.08, 0.10);
            let vy = rand_range(&mut self.rng, 1.3, 2.5) * intensity;
            self.particles.push(MorphParticle {
                kind: MorphParticleKind::WaterDrop,
                x: x + ang.cos() * dist,
                y: y0,
                z: z + ang.sin() * dist,
                vx: ang.cos() * spd + vx * 0.25,
                vy,
                vz: ang.sin() * spd + vz * 0.25,
                r0,
                r1: r0 * 0.45,
                age: 0.,
                max_age,
            });
        }
    }

    fn spawn_cloudlets(&mut self, (x, cy, z): (f32, f32, f32), (vx, vz): (f32, f32), count: usize, intensity: f32) {
        for i in 0..count {
            let ang = (i as f32 / count.max(1) as f32) * TAU + rand_range(&mut self.rng, -0.28, 0.28);
            let dist = SCALE * rand_range(&mut self.rng, 0.45, 0.82);
            let spd = rand_range(&mut self.rng, 0.85, 1.65) * intensity;
            let r0 = SCALE * rand_range(&mut self.rng, 0.20, 0.30);
            let r1 = r0 * rand_range(&mut self.rng, 1.35, 1.78);
            let max_age = rand_range(&mut self.rng, 0.40, 0.64);
            let y0 = cy + rand_range(&mut self.rng, -0.08, 0.18);
            let vy = rand_range(&mut self.rng, 0.35, 0.95) * intensity;
            self.particles.push(MorphParticle {
                kind: MorphParticleKind::Cloudlet,
                x: x + ang.cos() * dist,
                y: y0,
                z: z + ang.sin() * dist,
                vx: ang.cos() * spd + vx * 0.22,
                vy,
                vz: ang.sin() * spd + vz * 0.22,
                r0,
                r1,
                age: 0.,
                max_age,
            });
        }
    }

    fn spawn_dust(&mut self, (x, y, z): (f32, f32, f32), count: usize, intensity: f32) {
        for i in 0..count {
            let ang = (i as f32 / count.max(1) as f32) * TAU + rand_range(&mut self.rng, -0.25, 0.25);
            let dist = SCALE * rand_range(&mut self.rng, 0.65, 1.05);
            let spd = rand_range(&mut self.rng, 0.9, 1.7) * intensity;
            let r0 = SCALE * rand_range(&mut self.rng, 0.18, 0.26) * intensity;
            let r1 = r0 * rand_range(&mut self.rng, 1.65, 2.15);
            let max_age = rand_range(&mut self.rng, 0.36, 0.56);
            let y0 = y + rand_range(&mut self.rng, 0.0, 0.06);
            let vy = rand_range(&mut self.rng, 0.18, 0.42) * intensity;
            self.particles.push(MorphParticle {
                kind: MorphParticleKind::Dust,
                x: x + ang.cos() * dist,
                y: y0,
                z: z + ang.sin() * dist,
                vx: ang.cos() * spd,
                vy,
                vz: ang.sin() * spd,
                r0,
                r1,
                age: 0.,
                max_age,
            });
        }
    }

    fn spawn_stone_chips(&mut self, (x, cy, z): (f32, f32, f32), (vx, vz): (f32, f32), count: usize, intensity: f32) {
        for i in 0..count {
            let ang = (i as f32 / count.max(1) as f32) * TAU + rand_range(&mut self.rng, -0.26, 0.26);
            let dist = SCALE * rand_range(&mut self.rng, 0.45, 0.85);
            let spd = rand_range(&mut self.rng, 1.1, 2.3) * intensity;
            let r0 = SCALE * rand_range(&mut self.rng, 0.14, 0.24) * intensity.clamp(0.8, 1.15);
            let rot = rand_range(&mut self.rng, 0., TAU);
            let ang_vel = rand_range(&mut self.rng, -10., 10.);
            let ax = rand_range(&mut self.rng, -1., 1.);
            let ay = rand_range(&mut self.rng, -1., 1.);
            let az = rand_range(&mut self.rng, -1., 1.);
            let alen = (ax * ax + ay * ay + az * az).sqrt().max(0.01);
            let max_age = rand_range(&mut self.rng, 0.44, 0.70);
            let y0 = cy + rand_range(&mut self.rng, -0.08, 0.16);
            let vy = rand_range(&mut self.rng, 1.6, 3.1) * intensity;
            self.particles.push(MorphParticle {
                kind: MorphParticleKind::StoneChip {
                    tone: (i % 3) as u8,
                    rot,
                    ang_vel,
                    axis: [ax / alen, ay / alen, az / alen],
                },
                x: x + ang.cos() * dist,
                y: y0,
                z: z + ang.sin() * dist,
                vx: ang.cos() * spd + vx * 0.25,
                vy,
                vz: ang.sin() * spd + vz * 0.25,
                r0,
                r1: r0 * 0.55,
                age: 0.,
                max_age,
            });
        }
    }

    /// Render all live 3D morph particles (smoke, cloudlets, flame wisps, water drops, dust & stone chips).
    pub fn draw(&self, cam_pos: V) {
        if self.particles.is_empty() {
            return;
        }
        // Pass 1: Opaque / crisp tumbling stone chips & water drops (with depth write)
        for p in &self.particles {
            let u = (p.age / p.max_age).clamp(0., 1.);
            if u >= 1. {
                continue;
            }
            match p.kind {
                MorphParticleKind::StoneChip { tone, rot, axis, .. } => {
                    let fade = (1. - ((u - 0.62) / 0.38).clamp(0., 1.)).powf(1.2);
                    let r = p.r0 + (p.r1 - p.r0) * u;
                    let col = match tone {
                        0 => rgb(0xc79470), // sunlit sandstone-terracotta rock plane
                        1 => rgb(0x7a6152), // iron-umber main rock mass
                        _ => rgb(0x40332e), // deep shadow rock plane
                    }
                    .alpha(fade);
                    draw_stone_chip(V::new(p.x, p.y, p.z), r, rot, V::new(axis[0], axis[1], axis[2]), col);
                }
                MorphParticleKind::WaterDrop => {
                    let fade = (1. - ((u - 0.55) / 0.45).clamp(0., 1.)).powf(1.25);
                    let r = p.r0 + (p.r1 - p.r0) * u;
                    let col = rgb(0x4dd6f8).alpha(fade * 0.88);
                    flat::ball(V::new(p.x, p.y, p.z), r, col);
                }
                _ => {}
            }
        }

        // Pass 2: Soft translucent puffs (backface-culled so spheres stay velvety cotton-soft with zero bubble-ring overlap!)
        unsafe {
            flush();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            rl::rlDisableDepthMask();
            rl::rlEnableBackfaceCulling();
        }
        for p in &self.particles {
            let u = (p.age / p.max_age).clamp(0., 1.);
            if u >= 1. {
                continue;
            }
            let pos = V::new(p.x, p.y, p.z);
            match p.kind {
                MorphParticleKind::Cloudlet => {
                    let fade = (1. - smoothstep(u)).powf(1.15);
                    let r = p.r0 + (p.r1 - p.r0) * smoothstep(u);
                    // Velvety 2-layer popcorn puff sphere
                    flat::ball(pos, r, rgb(0xdaf5ec).alpha(fade * 0.45));
                    flat::ball(pos, r * 0.68, rgb(0xf6fffd).alpha(fade * 0.72));
                }
                MorphParticleKind::Smoke => {
                    let fade_in = (u / 0.14).min(1.);
                    let fade_out = (1. - u).powf(1.45);
                    let fade = fade_in * fade_out;
                    let r = p.r0 + (p.r1 - p.r0) * (1. - (1. - u).powi(2));
                    flat::ball(pos, r, rgb(0x6b717c).alpha(fade * 0.36));
                    flat::ball(pos, r * 0.65, rgb(0x888f9c).alpha(fade * 0.54));
                }
                MorphParticleKind::Dust => {
                    let fade = (1. - smoothstep(u)).powf(1.25);
                    let r = p.r0 + (p.r1 - p.r0) * smoothstep(u);
                    flat::ball(pos, r, rgb(0xc9b8a4).alpha(fade * 0.44));
                    flat::ball(pos, r * 0.62, rgb(0xe4d6c4).alpha(fade * 0.54));
                }
                _ => {}
            }
        }
        // Pass 3: Double-sided curled flame wisp ribbons
        unsafe {
            flush();
            rl::rlDisableBackfaceCulling();
        }
        for p in &self.particles {
            let u = (p.age / p.max_age).clamp(0., 1.);
            if u >= 1. {
                continue;
            }
            if let MorphParticleKind::FlameWisp {
                launch_ang,
                curl_sign,
                coil_r,
                spin,
            } = p.kind
            {
                draw_flame_wisp(
                    V::new(p.x, p.y, p.z),
                    cam_pos,
                    p.r0,
                    launch_ang,
                    curl_sign,
                    coil_r,
                    spin,
                    u,
                );
            }
        }
        unsafe {
            flush();
            rl::rlEnableDepthMask();
            rl::EndBlendMode();
        }
    }
}

/// Draw a tumbling angular 3D rock tetrahedron/pyramid chunk.
fn draw_stone_chip(center: V, r: f32, angle: f32, axis: V, col: Color) {
    let rotate = |v: V| -> V {
        let (s, c) = angle.sin_cos();
        v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1. - c))
    };
    let v0 = center + rotate(V::new(0., r * 1.15, 0.));
    let v1 = center + rotate(V::new(-r * 0.95, -r * 0.55, r * 0.72));
    let v2 = center + rotate(V::new(r * 0.98, -r * 0.48, r * 0.52));
    let v3 = center + rotate(V::new(0.08 * r, -r * 0.58, -r * 0.98));
    let lit = Color::new(
        (col.r as f32 * 1.18).min(255.) as u8,
        (col.g as f32 * 1.16).min(255.) as u8,
        (col.b as f32 * 1.12).min(255.) as u8,
        col.a,
    );
    let shade = Color::new(
        (col.r as f32 * 0.74) as u8,
        (col.g as f32 * 0.74) as u8,
        (col.b as f32 * 0.76) as u8,
        col.a,
    );
    unsafe {
        rl::DrawTriangle3D(v0, v1, v2, lit);
        rl::DrawTriangle3D(v0, v2, v3, col);
        rl::DrawTriangle3D(v0, v3, v1, shade);
        rl::DrawTriangle3D(v1, v3, v2, shade);
    }
}

/// Draw a stylized 3D curled flame wisp ribbon (adapted from 2D `CurlWisp`), billboarded gently toward camera.
#[allow(clippy::too_many_arguments)]
fn draw_flame_wisp(
    origin: V,
    cam_pos: V,
    width: f32,
    launch_ang: f32,
    curl_sign: f32,
    coil_r: f32,
    spin: f32,
    u: f32,
) {
    let grow = 1. - (1. - (u / 0.18).min(1.)).powi(2);
    let shrink = 1. - u.powf(1.5) * 0.55;
    let cur_r = coil_r * grow * shrink;
    if cur_r < 0.012 {
        return;
    }
    let fade = (1. - ((u - 0.48) / 0.52).clamp(0., 1.)).powf(1.25);
    let view = (cam_pos - origin).normalize();
    let outward = V::new(launch_ang.cos(), 0.25, launch_ang.sin()).normalize();
    let up = V::new(0., 1., 0.);
    let tangent = up.cross(outward).normalize();

    const SEGS: usize = 20;
    let active_rad = 4.2 * (0.45 + 0.55 * (u / 0.28).min(1.)) + u * spin;
    let mut spine = [V::new(0., 0., 0.); SEGS + 1];
    for (i, slot) in spine.iter_mut().enumerate() {
        let s = i as f32 / SEGS as f32;
        let phi = curl_sign * active_rad * s.powf(1.08);
        let rad = cur_r * (1. - 0.84 * s).max(0.05);
        let offset = outward * (phi.cos() * rad) + up * (phi.sin() * rad + s * cur_r * 0.65)
            + tangent * (curl_sign * s * cur_r * 0.18);
        *slot = origin + offset;
    }

    // Precompute continuous shared left/right edge vertices along the entire curl (zero cracks or fan splits!)
    let max_w = width * 0.78 * grow * (1. - u * 0.45);
    let mut left_v = [V::new(0., 0., 0.); SEGS + 1];
    let mut right_v = [V::new(0., 0., 0.); SEGS + 1];
    let env = |s: f32| {
        let bp = 0.28;
        if s < bp {
            (s / bp).powf(0.75)
        } else {
            ((1. - s) / (1. - bp)).powf(1.1)
        }
    };
    for i in 0..=SEGS {
        let s = i as f32 / SEGS as f32;
        let dir = if i == 0 {
            spine[1] - spine[0]
        } else if i == SEGS {
            spine[SEGS] - spine[SEGS - 1]
        } else {
            spine[i + 1] - spine[i - 1]
        }
        .normalize();
        let side = dir.cross(view).normalize();
        let hw = max_w * env(s);
        left_v[i] = spine[i] - side * hw;
        right_v[i] = spine[i] + side * hw;
    }

    for i in 0..SEGS {
        let tip = (i as f32 + 0.5) / SEGS as f32;
        // Warm golden heart near belly -> vivid tangerine-orange -> fiery crimson toward curled tip
        let col = Color::new(
            (255. - 20. * tip) as u8,
            (204. - 148. * tip) as u8,
            (38. - 20. * tip) as u8,
            (fade * (238. - 52. * tip)).clamp(0., 255.) as u8,
        );
        unsafe {
            rl::DrawTriangle3D(left_v[i], right_v[i], left_v[i + 1], col);
            rl::DrawTriangle3D(right_v[i], right_v[i + 1], left_v[i + 1], col);
        }
    }
}
