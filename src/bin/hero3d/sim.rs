//! Small free-roam test bed. All distances in metres, +z is down on screen.
use crate::input::ActionInput;
use crate::morph::MorphFx;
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

use crate::chapter::{self, Chapter};
#[cfg(test)]
use crate::scene::RING_CENTER;
use crate::scene::{
    scene, smooth, BEAM_BOTTOM, LAMP_BASE, POST, POST_BASE, WATER_LEVEL, WORLD_MAX_X, WORLD_MAX_Z, WORLD_MIN_X, WORLD_MIN_Z,
};

// Keep the shader's local coordinates independent of gameplay units. All
// contacts, the wake and secondary motion follow this same scale.
pub const SCALE: f32 = 0.45;
/// Duration (seconds) before Wind form's countdown ring expires and reverts to Origin Ink.
pub const WIND_DURATION_SECS: f32 = 6.5;
/// Roadside spirit motes required per permanent stamina ring expansion tier.
pub const MOTES_PER_STAMINA_TIER: u32 = 100;
/// Bonus max stamina fraction per 100-mote tier (+15% per tier, up to 5 tiers = 1.75 total).
pub const STAMINA_TIER_BONUS: f32 = 0.15;
pub const MAX_STAMINA_TIERS: u32 = 5;
/// Speed multiplier while holding R1 to sprint with stamina.
pub const SPRINT_SPEED_MULT: f32 = 1.56;
/// Stamina drained per second while sprinting (base 1.0 lasts ~4.2 s).
const SPRINT_DRAIN_RATE: f32 = 0.24;
const STAMINA_REGEN_RATE: f32 = 0.36;
const STAMINA_EXHAUSTED_REGEN_RATE: f32 = 0.26;
const STAMINA_REGEN_DELAY: f32 = 0.45;

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_from_axis_angle(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

fn quat_norm(q: [f32; 4]) -> [f32; 4] {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l < 1e-6 {
        [0., 0., 0., 1.]
    } else {
        [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
    }
}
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
    pub vy: f32,
    pub gaze: [f32; 2],
    pub air_velocity: [f32; 2],
    pub lift: f32,
    pub lift_speed: f32,
    pub form: Form,
    pub weights: [f32; 4],
    pub morph: MorphFx,
    /// Unit quaternion `[x, y, z, w]` driving physical no-slip rolling of the polygonal Earth boulder.
    pub stone_quat: [f32; 4],
    stone_roll_dist: f32,
    stone_clunk_step: i32,
    footstep_dist: f32,
    /// Wind form stamina countdown (1.0 -> 0.0 over `WIND_DURATION_SECS`), lagging drain tail & ring alpha.
    pub wind_stamina: f32,
    pub wind_drain_tail: f32,
    pub wind_ring_alpha: f32,
    /// Unified sprint stamina wheel (`0.0..=max_stamina()`), expanded every 100 roadside motes collected.
    pub stamina: f32,
    pub stamina_drain_tail: f32,
    pub stamina_ring_alpha: f32,
    pub stamina_tier: u32,
    pub stamina_exhausted: bool,
    pub sprinting: bool,
    sprint_delay: f32,
    pub stamina_upgrade_flash: f32,
    pub unlocked_forms: usize,
    pub hud_brush_span: f32,
    pub hud_unlock_timer: f32,
    pub squish: f32,
    pub hitstop: f32,
    pub carry_weight: f32,
    pub unlocked_platforms: u8,
    pub base_floor_y: f32,
    pub surface_mat: Option<crate::wpe::WpeMaterialId>,
    pub surface_mat_override: Option<crate::wpe::WpeMaterialId>,
    pub extra_floor: Option<f32>,
    pub deck_floor: Option<f32>,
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
        let (x, z, above) = chapter::spawn();
        let (floor, surf) = chapter::floor_below(x, z, above, 0);
        Self {
            x,
            z,
            form: Form::Ink,
            weights: [0.; 4],
            morph: MorphFx::new(),
            stone_quat: [0., 0., 0., 1.],
            stone_roll_dist: 0.,
            stone_clunk_step: 0,
            wind_stamina: 1.,
            wind_drain_tail: 1.,
            wind_ring_alpha: 0.,
            stamina: 1.,
            stamina_drain_tail: 1.,
            stamina_ring_alpha: 0.,
            stamina_tier: 0,
            stamina_exhausted: false,
            sprinting: false,
            sprint_delay: 0.,
            stamina_upgrade_flash: 0.,
            unlocked_forms: 1,
            hud_brush_span: 1.0,
            hud_unlock_timer: 0.0,
            squish: 0.0,
            jumps: 2,
            base_floor_y: floor,
            surface_mat: Some(crate::wpe::surface_material_from_kind(surf)),
            surface_mat_override: None,
            camera: [x, floor, z],
            ..Self::default()
        }
    }

    /// Maximum stamina capacity (`1.0` base + `0.15` per 100 roadside motes collected, up to `1.75`).
    pub fn max_stamina(&self) -> f32 {
        1.0 + self.stamina_tier.min(MAX_STAMINA_TIERS) as f32 * STAMINA_TIER_BONUS
    }

    /// Upgrade Hero's permanent stamina tier when reaching a new 100-mote milestone.
    pub fn set_stamina_tier(&mut self, tier: u32, celebrate: bool) {
        let clamped = tier.min(MAX_STAMINA_TIERS);
        let grew = clamped > self.stamina_tier;
        self.stamina_tier = clamped;
        let max_s = self.max_stamina();
        if celebrate && grew {
            self.stamina = max_s;
            self.stamina_drain_tail = max_s;
            self.stamina_exhausted = false;
            self.stamina_upgrade_flash = 1.45;
            self.stamina_ring_alpha = 1.0;
        } else {
            self.stamina = self.stamina.min(max_s);
            self.stamina_drain_tail = self.stamina_drain_tail.min(max_s);
        }
    }

    /// True while the hero is airborne or rising in a jump — triggers Jump-Bump on natural enemies!
    pub fn is_jump_bumping(&self) -> bool {
        self.height > 0.045 || self.vy > 0.35
    }

    /// Elastic Jump-Bump rebound: snappy upward hop, refreshes 1 air jump, adds tactile stretch & brief hitstop!
    pub fn bump_rebound(&mut self, boost_vy: f32) {
        self.vy = self.vy.max(boost_vy);
        self.jumps = self.jumps.max(1);
        self.lift_speed = 6.2;
        self.hitstop = 0.038;
        self.impact = 0.75;
    }

    /// Cleanly reposition hero (used by Stone Lantern fast travel & checkpoint respawn).
    pub fn teleport_to(&mut self, x: f32, z: f32) {
        let hint = scene().terrain(x, z) + 1.2;
        self.teleport_to_xyz(x, hint, z);
    }

    pub fn teleport_to_xyz(&mut self, x: f32, y_hint: f32, z: f32) {
        self.x = x.clamp(WORLD_MIN_X, WORLD_MAX_X);
        self.z = z.clamp(WORLD_MIN_Z, WORLD_MAX_Z);
        self.vx = 0.0;
        self.vz = 0.0;
        self.vy = 0.0;
        self.height = 0.0;
        // What carried him a moment ago has stayed behind.
        self.extra_floor = None;
        let (by, surf) = chapter::floor_below(self.x, self.z, y_hint, self.unlocked_platforms);
        self.base_floor_y = by;
        self.surface_mat = Some(crate::wpe::surface_material_from_kind(surf));
        self.deck_floor = chapter::deck_floor(self.x, self.z, by);
        self.jumps = 2;
        self.footstep_dist = 0.0;
        let fy = self.floor();
        self.camera = [self.x, fy, self.z];
    }

    /// Something carries him to `(x, z, y)`: he neither walks nor falls, and the camera comes along.
    pub fn carry_to(&mut self, (x, z, y): (f32, f32, f32), dt: f32) {
        (self.x, self.z, self.base_floor_y) = (x, z, y);
        (self.vx, self.vz, self.vy, self.height) = (0.0, 0.0, 0.0, 0.0);
        (self.extra_floor, self.deck_floor) = (None, None);
        self.time += dt;
        self.morph.step(dt, self.time, self.form, &mut self.weights, (x, y, z), (0.0, 0.0));
        let follow = 1.0 - (-6.8 * dt).exp();
        for (v, goal) in self.camera.iter_mut().zip([x, y, z]) {
            *v += (goal - *v) * follow;
        }
    }

    /// What carried him lets him go, with that speed upwards.
    pub fn let_go(&mut self, vy: f32) {
        let y = self.base_floor_y;
        let (floor, surf) = chapter::floor_below(self.x, self.z, y - 0.3, self.unlocked_platforms);
        self.base_floor_y = floor;
        self.surface_mat = Some(crate::wpe::surface_material_from_kind(surf));
        (self.height, self.vy, self.jumps) = ((y - floor).max(0.0), vy, 1);
    }

    pub fn current_surface_material(&self) -> crate::wpe::WpeMaterialId {
        self.surface_mat_override
            .or(self.surface_mat)
            .unwrap_or(crate::wpe::WpeMaterialId::MeadowSoil)
    }

    #[allow(dead_code)]
    pub fn unlock_next_form(&mut self) {
        if self.unlocked_forms < 5 {
            self.unlocked_forms += 1;
            self.hud_unlock_timer = 0.001;
        }
    }

    /// Initiate a smooth, multi-stage 3D morph transition to `next` (with straining, burst, or revert FX).
    pub fn switch_form(&mut self, next: Form, skip_strain: bool) {
        if next == self.form {
            return;
        }
        let prev = self.form;
        self.form = next;
        self.turn = 1.;
        if next == Form::Earth {
            self.stone_quat = [0., 0., 0., 1.];
            self.stone_roll_dist = 0.;
            self.stone_clunk_step = 0;
        }
        if next == Form::Wind {
            self.wind_stamina = 1.;
            self.wind_drain_tail = 1.;
        }
        let pos = (self.x, self.floor() + self.height, self.z);
        let imp = self
            .morph
            .start(prev, next, self.weights, pos, (self.vx, self.vz), skip_strain);
        self.lift_speed += imp.lift_speed;
        self.impact = self.impact.max(imp.impact);
        self.splash = self.splash.max(imp.splash);
        if next == Form::Wind && self.morph.phase == crate::morph::MorphPhase::Transitioning {
            self.vy = self.vy.max(0.) + 2.4;
        }
    }

    pub fn water_level(&self) -> Option<f32> {
        chapter::water_level(self.x, self.z, self.floor() + self.height)
    }

    pub fn wet(&self) -> bool {
        self.water_level()
            .is_some_and(|wl| self.floor() + self.height < wl + 0.01)
    }

    pub fn floor(&self) -> f32 {
        let mut base = self.base_floor_y;
        if let Some(y) = self.deck_floor {
            base = base.max(y);
        }
        self.extra_floor.map_or(base, |y| base.max(y))
    }

    pub fn radius(&self) -> f32 {
        let [water, wind, fire, rock] = self.weights;
        SCALE * (0.81 + 0.13 * water + 0.07 * wind - 0.075 * fire - 0.09 * rock)
    }

    /// Wind stamina drain multiplier: 1.0x near ground hover, accelerating smoothly the higher you fly.
    pub fn wind_drain_rate(&self) -> f32 {
        // Over a chasm there is no ground to measure from.
        let most = if chapter::current() == Chapter::Gorge { 1.5 } else { f32::MAX };
        let h = self.height.clamp(0., most);
        1.0 + 0.42 * h + 0.16 * h * h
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
        if chapter::current() == Chapter::Gorge {
            return self.move_through_gorge(dt, sole);
        }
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
        if !(WORLD_MIN_X..=WORLD_MAX_X).contains(&self.x) {
            self.vx = 0.;
            self.x = self.x.clamp(WORLD_MIN_X, WORLD_MAX_X);
        }
        if !(WORLD_MIN_Z..=WORLD_MAX_Z).contains(&self.z) {
            self.vz = 0.;
            self.z = self.z.clamp(WORLD_MIN_Z, WORLD_MAX_Z);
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
        // WPE anti-clipping: smoothly slide around all solid Tripo tree trunks, boulders, monoliths,
        // stone chimes, grotto walls, and waterwheel without clipping into geometry!
        crate::wpe::depenetrate_against_solids(
            &mut self.x,
            &mut self.z,
            &mut self.vx,
            &mut self.vz,
            sole,
            SCALE * 1.45,
            radius,
            0.0,
            false,
        );
        // Strict Designed-Path Corridor Air-Wall: prevents Hero from leaving designed trails onto
        // off-route un-grassed slopes while sliding smoothly along natural trail boundaries!
        {
            const CORRIDOR_AIRWALL_MARGIN: f32 = 0.28;
            let ws = crate::world_spec::world_spec();
            let clr = ws.playable_corridor_clearance(self.x, self.z, self.unlocked_platforms);
            if clr > CORRIDOR_AIRWALL_MARGIN {
                let old_clr = ws.playable_corridor_clearance(old_x, old_z, self.unlocked_platforms);
                let eps = 0.45_f32;
                let gx = ws.playable_corridor_clearance(self.x + eps, self.z, self.unlocked_platforms)
                    - ws.playable_corridor_clearance(self.x - eps, self.z, self.unlocked_platforms);
                let gz = ws.playable_corridor_clearance(self.x, self.z + eps, self.unlocked_platforms)
                    - ws.playable_corridor_clearance(self.x, self.z - eps, self.unlocked_platforms);
                let glen = gx.hypot(gz);
                if glen > 0.001 {
                    let (nx, nz) = (-gx / glen, -gz / glen); // inward unit normal pointing back onto path
                    let push = (clr - CORRIDOR_AIRWALL_MARGIN + 0.01).min(1.8);
                    self.x += nx * push;
                    self.z += nz * push;
                    self.stop_into(nx, nz);
                } else if old_clr < clr {
                    self.x = old_x;
                    self.z = old_z;
                    self.vx = 0.0;
                    self.vz = 0.0;
                }
            }
        }
        // One-way ledges: after dropping off the lip, the face below cannot be crossed back up.
        let ledge = crate::world_spec::world_spec().one_way_block((old_x, old_z), (self.x, self.z), radius);
        if let Some((x, z, nx, nz)) = ledge {
            self.x = x;
            self.z = z;
            self.stop_into(nx, nz);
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

    /// The same between the layered roads of chapter 2, where nothing stands in the way but the edge of the road and
    /// the road above.
    fn move_through_gorge(&mut self, dt: f32, sole: f32) -> f32 {
        /// Hero may lean so far over the edge.
        const MARGIN: f32 = 0.28;
        let mask = self.unlocked_platforms;
        let (old_x, old_z) = (self.x, self.z);
        let outside = |x: f32, z: f32| chapter::clearance(x, z, sole, mask);
        self.x = (self.x + self.vx * dt).clamp(WORLD_MIN_X, WORLD_MAX_X);
        self.z = (self.z + self.vz * dt).clamp(WORLD_MIN_Z, WORLD_MAX_Z);
        let out = outside(self.x, self.z);
        if out > MARGIN {
            let eps = 0.2;
            let gx = outside(self.x + eps, self.z) - outside(self.x - eps, self.z);
            let gz = outside(self.x, self.z + eps) - outside(self.x, self.z - eps);
            let steep = gx.hypot(gz);
            if steep > 0.001 {
                let (nx, nz) = (-gx / steep, -gz / steep);
                let push = (out - MARGIN + 0.005).min(1.8);
                self.x += nx * push;
                self.z += nz * push;
                self.stop_into(nx, nz);
            } else {
                (self.x, self.z, self.vx, self.vz) = (old_x, old_z, 0.0, 0.0);
            }
        }
        crate::world_spec_ch2::gorge().roof_above(self.x, self.z, sole, mask) - SCALE * (1.55 + 0.6 * self.weights[2])
    }

    // Detach small beads from the trailing edge and let them land independently.
    fn droplets(&mut self, dt: f32) {
        self.drops.retain_mut(|d| {
            d.x += dt * d.vx;
            d.z += dt * d.vz;
            d.vy -= dt * 11.;
            d.y += dt * d.vy;
            d.remaining -= dt;
            let floor = match chapter::current() {
                Chapter::Valley => scene().floor(d.x, d.z).max(WATER_LEVEL),
                Chapter::Gorge => chapter::ground(d.x, d.z, d.y),
            };
            d.remaining > 0. && d.y > floor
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
        if self.hitstop > 0.0 {
            self.hitstop = (self.hitstop - dt).max(0.0);
            return;
        }
        let count = self.unlocked_forms.clamp(1, 5);
        let cur = (self.form as usize).min(count - 1);
        let next = if input.next_elem_pressed {
            FORMS[(cur + 1) % count]
        } else if input.prev_elem_pressed {
            FORMS[(cur + count - 1) % count]
        } else {
            self.form
        };
        if next != self.form {
            self.switch_form(next, false);
            play(match next {
                Form::Ink => Sfx::SwitchElem,
                Form::Water => Sfx::MorphWater,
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
        let prev_morph_phase = self.morph.phase;
        let hero_y = self.floor() + self.height;
        let morph_imp = self.morph.step(
            dt,
            self.time,
            self.form,
            &mut self.weights,
            (self.x, hero_y, self.z),
            (self.vx, self.vz),
        );
        self.lift_speed += morph_imp.lift_speed;
        self.impact = self.impact.max(morph_imp.impact);
        self.splash = self.splash.max(morph_imp.splash);
        if self.form == Form::Wind
            && prev_morph_phase == crate::morph::MorphPhase::Straining
            && self.morph.phase == crate::morph::MorphPhase::Transitioning
        {
            self.vy = self.vy.max(0.) + 2.5;
        }
        // Wind stamina countdown ring: drains continuously while in Wind form (faster the higher you fly!),
        // auto-reverting to Origin Ink when depleted!
        let max_stamina = self.max_stamina();
        let wind_draining = self.form == Form::Wind && self.morph.phase != crate::morph::MorphPhase::Straining;
        if wind_draining {
            self.wind_ring_alpha = (self.wind_ring_alpha + dt * 5.8).min(1.);
            let drain = (self.wind_drain_rate() / max_stamina) * dt / WIND_DURATION_SECS;
            self.wind_stamina = (self.wind_stamina - drain).max(0.);
            if self.wind_stamina <= 0. {
                self.switch_form(Form::Ink, true);
                play(Sfx::SwitchElem);
            }
        } else {
            self.wind_ring_alpha = (self.wind_ring_alpha - dt * 5.0).max(0.);
        }
        if self.wind_drain_tail < self.wind_stamina {
            self.wind_drain_tail = self.wind_stamina;
        } else {
            self.wind_drain_tail += (self.wind_stamina - self.wind_drain_tail) * follow(4.5);
        }

        // Unified R1 Sprint Stamina Wheel (grows +15% every 100 roadside motes collected!)
        self.stamina_upgrade_flash = (self.stamina_upgrade_flash - dt).max(0.0);
        let moving = input.move_x.hypot(input.move_y) > 0.14;
        let want_sprint = input.sprint_held && moving && !wind_draining && !self.stamina_exhausted && self.stamina > 0.005;
        if want_sprint {
            if !self.sprinting {
                play(Sfx::SprintBurst);
            }
            self.sprinting = true;
            self.sprint_delay = STAMINA_REGEN_DELAY;
            self.stamina = (self.stamina - SPRINT_DRAIN_RATE * dt).max(0.0);
            if self.stamina <= 0.0 {
                self.stamina_exhausted = true;
                self.sprinting = false;
            }
        } else {
            self.sprinting = false;
            if self.sprint_delay > 0.0 {
                self.sprint_delay = (self.sprint_delay - dt).max(0.0);
            } else if self.stamina < max_stamina {
                let rate = if self.stamina_exhausted {
                    STAMINA_EXHAUSTED_REGEN_RATE
                } else {
                    STAMINA_REGEN_RATE
                };
                self.stamina = (self.stamina + rate * dt).min(max_stamina);
                if self.stamina_exhausted && self.stamina >= max_stamina * 0.65 {
                    self.stamina_exhausted = false;
                }
            }
        }
        if self.stamina_drain_tail < self.stamina {
            self.stamina_drain_tail = self.stamina;
        } else {
            self.stamina_drain_tail += (self.stamina - self.stamina_drain_tail) * follow(5.0);
        }
        let show_stamina_ring = !wind_draining
            && (self.sprinting
                || self.stamina_exhausted
                || self.stamina < max_stamina - 0.01
                || self.stamina_upgrade_flash > 0.02);
        if show_stamina_ring {
            self.stamina_ring_alpha = (self.stamina_ring_alpha + dt * 6.5).min(1.0);
        } else {
            self.stamina_ring_alpha = (self.stamina_ring_alpha - dt * 3.8).max(0.0);
        }

        let [water, wind, fire, earth] = self.weights;
        let old_floor = self.floor();
        let sole = old_floor + self.height;
        let (probe_y, probe_surf) = chapter::floor_below(self.x, self.z, sole + 0.12, self.unlocked_platforms);
        self.base_floor_y = probe_y;
        self.surface_mat = Some(crate::wpe::surface_material_from_kind(probe_surf));
        let surface_props = self.current_surface_material().props();

        let was_wet = self.wet();
        let grounded = self.height <= 0.;
        let mut speed = 3.95 + water * 1.08 + wind * 0.4 + fire * 0.72 - earth * 1.52;
        if self.sprinting {
            speed *= SPRINT_SPEED_MULT;
        }
        speed *= 1.0 - 0.16 * self.carry_weight.clamp(0., 1.);
        if was_wet {
            speed *= 0.72 + 0.38 * water;
        }
        speed /= input.move_x.hypot(input.move_y).max(1.);
        // WPE surface friction: crisp stop on Stone/Soil, smooth glide on PackedSnow (0.28),
        // authentic alpine slide + gentle downhill slope drift on GlazeIce (0.09)!
        let friction_scale = if grounded {
            (surface_props.friction / 0.80).clamp(0.11, 1.15)
        } else {
            0.55
        };
        let grip = follow((13. - 5. * water - 5.5 * earth) * friction_scale);
        self.vx += (input.move_x * speed - self.vx) * grip;
        self.vz += (input.move_y * speed - self.vz) * grip;
        if grounded && surface_props.id == crate::wpe::WpeMaterialId::GlazeIce {
            let (gx, gz, slope_mag) = crate::wpe::terrain_gradient(self.x, self.z);
            if slope_mag > 0.08 {
                self.vx -= gx * 3.8 * dt;
                self.vz -= gz * 3.8 * dt;
            }
        }
        if !grounded {
            let drag = (0.55 + wind * 3.7) * (1. - earth * 0.96);
            self.vx += self.air_velocity[0] * dt * drag;
            self.vz += self.air_velocity[1] * dt * drag;
        }
        let ceiling = self.move_across(dt, sole);
        let (new_base_y, new_surf) = chapter::floor_below(self.x, self.z, sole + 0.12, self.unlocked_platforms);
        self.base_floor_y = new_base_y;
        self.surface_mat = Some(crate::wpe::surface_material_from_kind(new_surf));
        // Update WPE walkable static deck support
        self.deck_floor = chapter::deck_floor(self.x, self.z, sole);
        // Physical no-slip rolling for polygonal Earth stone boulder!
        if earth > 0.05 {
            let roll_speed = self.vx.hypot(self.vz);
            if roll_speed > 0.02 {
                let roll_r = (self.radius() * 1.04).max(0.15);
                let mult = if grounded { 1.0 } else { 0.65 };
                let dtheta = (roll_speed * dt / roll_r) * mult;
                let axis = [self.vz / roll_speed, 0., -self.vx / roll_speed];
                let dq = quat_from_axis_angle(axis, dtheta);
                self.stone_quat = quat_norm(quat_mul(dq, self.stone_quat));
                self.stone_roll_dist += dtheta;

                if grounded && roll_speed > 0.85 {
                    let facet_step = (self.stone_roll_dist / (std::f32::consts::TAU / 6.0)).floor() as i32;
                    if facet_step != self.stone_clunk_step {
                        self.stone_clunk_step = facet_step;
                        self.lift_speed -= 1.35 * earth;
                        self.morph
                            .emit_roll_dust((self.x, self.floor(), self.z), (self.vx, self.vz));
                        play(Sfx::EarthRoll);
                    }
                }
            }
        } else if grounded && wind <= 0.35 && !was_wet {
            let walk_speed = self.vx.hypot(self.vz);
            if walk_speed > 0.65 {
                const STEP_STRIDE: f32 = 1.15;
                self.footstep_dist += walk_speed * dt;
                if self.footstep_dist >= STEP_STRIDE {
                    self.footstep_dist -= STEP_STRIDE;
                    play(Sfx::Footstep);
                }
            }
        }
        let floor = self.floor();
        // Track world-space altitude in flight. Walking down a gentle slope
        // follows the surface; stepping off a ledge starts a genuine fall.
        let descending = old_floor - floor;
        let (u, v) = scene().gate.local(self.x, self.z);
        let on_steps = chapter::current() == Chapter::Valley
            && (u - crate::scene::path_center(v)).abs() < 0.72
            && (-5.5..3.75).contains(&v);
        let fall = grounded && !on_steps && descending > 1.35 * dt * self.vx.hypot(self.vz) + 0.002;
        if !grounded || fall {
            self.height = sole - floor;
            if fall {
                self.jumps = 1;
            }
        }
        let wind_buoyant = wind > 0.35;
        if wind_buoyant {
            // Buoyant Wind cloud: pressing Jump gives an immediate upward puff; holding Jump rises smoothly!
            if jump {
                self.vy = (self.vy.max(0.5) + 2.7).min(3.8);
                self.lift_speed = 3.8;
                play(Sfx::DoubleJump);
            }
            if input.jump_held {
                self.vy = (self.vy + 11.5 * dt).min(2.85);
            } else {
                // Default buoyant float: gentle feather-like slow descent
                self.vy -= 3.2 * dt;
                self.vy = self.vy.max(-0.95);
            }
            self.vy *= (-1.5 * dt).exp();
        } else {
            if jump && self.jumps > 0 {
                let is_second = self.jumps == 1;
                // WPE Snow/Ice first-jump traction damping: loose snow (0.84) & slick glaze ice (0.76)
                // absorb ground push-off, making alpine ledges require momentum + timed double jump!
                let traction = if !is_second && grounded {
                    surface_props.jump_traction
                } else {
                    1.0
                };
                self.vy = (6.5
                    - 1.35 * earth
                    - wind
                    - 0.72 * self.carry_weight.clamp(0., 1.)
                    - if is_second { 0.85 } else { 0. })
                    * traction;
                self.lift_speed = 4.8 * traction;
                self.jumps -= 1;
                play(if is_second { Sfx::DoubleJump } else { Sfx::Jump });
            }
            let gravity = 19. + 9. * earth - 6. * wind;
            self.vy -= gravity * dt;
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
                self.footstep_dist = 0.35;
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
            self.switch_form(Form::Ink, true);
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
        let daze_b = if self.morph.daze_blink > 0. && self.morph.daze_blink < 0.24 {
            ((self.morph.daze_blink / 0.24) * std::f32::consts::PI).sin() * 0.85
        } else {
            0.
        };
        self.blink = blink.max(smooth(0.35, 0.95, self.impact)).max(daze_b);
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
        let (x0, z0) = (RING_CENTER.0 - 0.5, RING_CENTER.1 - 0.5);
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
        assert!((diag_dist - axis_dx).abs() < 0.01);
        assert!((diagonal.x - slow.x).abs() < 0.01);
        assert!((diagonal.z - slow.z).abs() < 0.01);
    }

    #[test]
    fn double_jump_has_two_impulses_and_squashes_on_landing() {
        let mut h = ink_at(RING_CENTER.0, RING_CENTER.1);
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
        let jump_cues: Vec<Sfx> = sounds.iter().copied().filter(|&s| s != Sfx::Footstep).collect();
        assert_eq!(jump_cues, [Sfx::Jump, Sfx::DoubleJump, Sfx::Land]);
        assert!(sounds.contains(&Sfx::Footstep), "running after landing should emit Sfx::Footstep");
        assert_eq!(h.jumps, 2);
        assert_eq!(h.height, 0.);
        assert!(h.drops.is_empty());
    }

    #[test]
    fn earth_boulder_rolling_emits_earth_roll_sfx() {
        let mut h = Hero::new();
        h.unlocked_forms = 5;
        h.switch_form(Form::Earth, true);
        let mut sounds = vec![];
        let walk = ActionInput { move_x: 1.0, ..Default::default() };
        for _ in 0..90 {
            h.step(1. / 60., walk, |s| sounds.push(s));
        }
        assert!(sounds.contains(&Sfx::EarthRoll), "rolling in Earth form should emit Sfx::EarthRoll");
    }

    #[test]
    fn rapid_form_switches_blend_and_return_to_ink() {
        let mut h = Hero::new();
        assert_eq!(h.form, Form::Ink);
        assert_eq!(h.unlocked_forms, 1);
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
        // Cycling forward from Earth wraps directly back into Origin Ink (no separate revert button).
        run(&mut h, 1, next);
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
    fn wind_floats_down_slowly_rises_on_jump_and_reverts_when_stamina_expires() {
        let mut h = Hero::new();
        h.form = Form::Wind;
        h.weights = [0., 1., 0., 0.];
        h.height = 1.2;
        let mut free = Hero::new();
        free.form = Form::Wind;
        free.weights = [0., 1., 0., 0.];
        free.height = 1.2;
        for i in 0..45 {
            let jump = ActionInput {
                jump_pressed: i == 0,
                ..Default::default()
            };
            run(&mut free, 1, ActionInput::default());
            run(
                &mut h,
                1,
                ActionInput {
                    jump_held: true,
                    ..jump
                },
            );
        }
        assert!(
            free.height > 0.35 && free.height < 1.15,
            "wind should drift gently downward, got height={}",
            free.height
        );
        assert!(
            h.height > free.height + 1.0,
            "holding jump in wind should rise well above drifting height: h={} free={}",
            h.height,
            free.height
        );
        assert!(h.wind_stamina < 0.92 && h.wind_ring_alpha > 0.8);
        assert!(
            h.wind_stamina < free.wind_stamina - 0.04,
            "higher wind flight should drain stamina faster: high={} low={}",
            h.wind_stamina,
            free.wind_stamina
        );

        run(&mut h, 380, ActionInput::default());
        assert_eq!(h.form, Form::Ink);
        assert_eq!(h.wind_stamina, 0.);
        run(&mut h, 40, ActionInput::default());
        assert!(h.weights[1] < 0.001);
    }

    #[test]
    fn earth_boulder_rolls_physically_and_emits_dust_when_moving() {
        let mut h = Hero::new();
        h.form = Form::Earth;
        h.weights = [0., 0., 0., 1.];
        let q0 = h.stone_quat;
        run(
            &mut h,
            45,
            ActionInput {
                move_x: 1.,
                ..Default::default()
            },
        );
        assert!(
            (h.stone_quat[2] - q0[2]).abs() > 0.25,
            "expected polygonal stone to roll around -z, got quat={:?}",
            h.stone_quat
        );
        let qlen = h.stone_quat.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((qlen - 1.0).abs() < 0.001, "stone_quat must stay normalized");
        assert!(
            !h.morph.particles.is_empty(),
            "rolling polygonal stone should emit subtle ground dust puffs"
        );
    }

    #[test]
    fn creek_pauses_and_resets_with_the_camera() {
        let initial = Hero::new();
        let mut h = Hero::new();
        h.unlocked_forms = 2;
        h.form = Form::Water;
        h.weights = [1., 0., 0., 0.];
        h.teleport_to(crate::scene::SANCTUARY_POOL.0, crate::scene::SANCTUARY_POOL.1); // Inside Central Sanctuary Pool
        run(&mut h, 40, ActionInput::default());
        assert!(h.wet());
        assert!(h.water_merge > 0.7);
        run(&mut h, 1, ActionInput { pause_pressed: true, ..Default::default() });
        let before = (h.x, h.camera, h.time);
        run(&mut h, 30, ActionInput { move_x: 1., ..Default::default() });
        assert_eq!(before, (h.x, h.camera, h.time));
        run(&mut h, 1, ActionInput { restart_pressed: true, ..Default::default() });
        assert_eq!(
            (h.x, h.z, h.time, h.form, h.unlocked_forms),
            (initial.x, initial.z, 0., initial.form, 1)
        );
        assert!(!h.wet() && !h.paused && h.water_merge == 0.);
    }

    #[test]
    fn valley_of_water_spirit_lantern_teleport_combat_and_water_exit_work() {
        use crate::scene::lantern_positions;
        use crate::story::CutsceneKind;
        use crate::world_spec::{world_spec, SPRITE_GOAL};

        let ws = world_spec();
        let lpos = lantern_positions();
        let mut env = crate::physics::Environment::new();
        let mut hero = Hero::new();
        let mut story = crate::story::Story::new();
        assert!(!story.opening_done);
        assert_eq!(story.lit_count(), 0);

        // 1. Complete opening wake cutscene.
        for _ in 0..240 {
            hero.extra_floor = story.dynamic_floor(hero.x, hero.z);
            env.step(1. / 60., &mut hero, ActionInput::default(), |_| {});
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        }
        assert!(story.opening_done);

        // 2. Press A to ignite Hub Mother Lantern #0 and East Snow Summit Lantern #2 -> warp straight back to Hub Foot!
        let press_a = ActionInput { interact_pressed: true, ..Default::default() };
        hero.teleport_to(lpos[0].0 + 0.5, lpos[0].1 + 0.4);
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(story.handle_ui_input(1. / 60., press_a, &mut hero, &mut |_| {}));
        assert!(story.lanterns_lit[0]);
        story.cutscene = None;

        hero.teleport_to_xyz(lpos[2].0 + 0.5, ws.lanterns[2].y + 0.5, lpos[2].1 + 0.4);
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(story.handle_ui_input(1. / 60., press_a, &mut hero, &mut |_| {}));
        assert!(story.lanterns_lit[2]);
        story.cutscene = None;
        // Beside an already-lit lantern, A does not hijack Jump; press Y to open the map and A to travel!
        assert!(!story.handle_ui_input(1. / 60., press_a, &mut hero, &mut |_| {}));
        assert!(!story.fast_travel_open);
        let press_map = ActionInput { map_pressed: true, ..Default::default() };
        assert!(story.handle_ui_input(1. / 60., press_map, &mut hero, &mut |_| {}));
        assert!(story.fast_travel_open);
        story.fast_travel_cursor = 0;
        story.handle_ui_input(1. / 60., press_a, &mut hero, &mut |_| {});
        // The clouds close, part again over the new place, and Hero may walk on.
        let travelled = (1..=90).find(|_| {
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
            !story.is_input_locked()
        });
        assert!(travelled.is_some_and(|ticks| ticks < 60), "{travelled:?}");
        assert!(!story.fast_travel_open);
        assert!((hero.x - lpos[0].0).hypot(hero.z - lpos[0].1) < 2.8);

        // 3. Mario-style Mossy Shell-Beetle stomp -> kick -> shatter NW Cracked Stone Wall!
        let b0 = story.encounters.beetles[0];
        hero.teleport_to(b0.x, b0.z);
        hero.height = 0.55;
        hero.vy = -1.5;
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert_eq!(story.encounters.beetles[0].mode, crate::encounters::BeetleMode::ShellIdle);

        // 4. North Water-Curtain Gate blocks Origin Ink, then lets Water form glide right through once awakened!
        hero.teleport_to(crate::scene::GATE_POS.0, crate::scene::GATE_POS.1 + 0.5);
        hero.vz = -3.0;
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(hero.z > crate::scene::GATE_POS.1 + 0.9, "Water-curtain must gently bounce back Ink form");

        // Collect >= 12 sprites -> Water Spirit Mother wakes -> Hero resonates at pool rim -> unlock Form::Water -> clear Chapter 1!
        for i in 0..SPRITE_GOAL {
            story.encounters.sprites[i].rescued = true;
        }
        hero.teleport_to(crate::scene::SANCTUARY_POOL.0, crate::scene::SANCTUARY_POOL.1 + 5.5);
        let mut saw_awake_cutscene = false;
        for _ in 0..60 * 8 {
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
            if matches!(story.cutscene.map(|c| c.kind), Some(CutsceneKind::WaterMotherAwakens)) {
                saw_awake_cutscene = true;
            }
            if saw_awake_cutscene && !story.is_input_locked() {
                break;
            }
        }
        assert!(story.encounters.water_mother_awakened && saw_awake_cutscene);
        assert!(!story.encounters.water_blessing_received && hero.unlocked_forms == 1);
        story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        assert!(story.encounters.near_mother_blessing);
        assert!(story.handle_ui_input(
            1. / 60.,
            crate::input::ActionInput { interact_pressed: true, ..Default::default() },
            &mut hero,
            &mut |_| {},
        ));
        assert!(matches!(story.cutscene.unwrap().kind, CutsceneKind::WaterMotherTeaches));
        for _ in 0..60 * 11 {
            hero.step(1. / 60., Default::default(), |_| {});
            story.step(1. / 60., &mut hero, &mut env, false, None, &mut |_| {});
        }
        assert!(story.encounters.water_blessing_received && hero.unlocked_forms >= 2 && hero.form == Form::Water);
        assert!(story.cutscene.is_none());

        // Glide through North Water-Curtain into Upper Spring Pool -> must be Water form to clear Chapter 1!
        hero.switch_form(Form::Ink, true);
        hero.teleport_to(crate::scene::UPPER_POOL_X, crate::scene::UPPER_POOL_Z + 1.0);
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(!story.chapter_cleared, "Origin Ink must NOT clear Chapter 1 at Upper Spring Pool");
        hero.switch_form(Form::Water, true);
        hero.teleport_to(crate::scene::UPPER_POOL_X, crate::scene::UPPER_POOL_Z + 1.0);
        story.step(1. / 60., &mut hero, &mut env, true, None, &mut |_| {});
        assert!(story.chapter_cleared);
    }

    #[test]
    fn hero_is_strictly_contained_within_designed_corridors_by_airwalls() {
        let ws = crate::world_spec::world_spec();
        // Test pushing aggressively straight off-route from Hub, NW Silvergrass trail, West bank, and East Alpine Ridge!
        for &(sx, sz, dir_x, dir_z, label) in &[
            (0.0_f32, 6.0_f32, 0.0_f32, 1.0_f32, "Hub south edge"),
            (-52.0, -56.0, 0.72, -0.69, "NW silvergrass trail shoulder"),
            (-64.0, 44.0, 0.0, 1.0, "West South Reed Island rim"),
            (ws.mountain_layers[20].end[0], ws.mountain_layers[20].end[2], 1.0, 0.0, "East Band 3 Alpine ridge"),
        ] {
            let mut h = Hero::new();
            h.teleport_to(sx, sz);
            for _ in 0..240 {
                h.step(
                    1. / 60.,
                    ActionInput {
                        move_x: dir_x,
                        move_y: dir_z,
                        ..Default::default()
                    },
                    |_| {},
                );
            }
            let clr = ws.playable_corridor_clearance(h.x, h.z, h.unlocked_platforms);
            assert!(
                clr <= 0.45,
                "{label}: Hero escaped designed corridor (clearance={clr:.2}m at ({:.1},{:.1}))",
                h.x, h.z
            );
        }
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
    }
}

#[cfg(test)]
mod morph_tests {
    use super::*;
    use crate::morph::MorphPhase;

    fn step_frames(hero: &mut Hero, frames: usize) {
        for _ in 0..frames {
            hero.step(1. / 60., ActionInput::default(), |_| {});
        }
    }

    #[test]
    fn entering_all_four_elements_strains_then_smoothly_blends_with_particles() {
        for (idx, form) in [Form::Water, Form::Wind, Form::Fire, Form::Earth].into_iter().enumerate() {
            let mut h = Hero::new();
            h.unlocked_forms = 5;
            h.switch_form(form, false);

            assert_eq!(h.morph.phase, MorphPhase::Straining, "{form:?} should start straining");
            step_frames(&mut h, 8);
            assert!(h.morph.strain > 0.35, "{form:?} strain should ramp up: {}", h.morph.strain);
            assert!(h.weights[idx] < 0.01, "{form:?} should hold Origin weight while straining");

            step_frames(&mut h, 12);
            assert_eq!(h.morph.phase, MorphPhase::Transitioning, "{form:?} should be transitioning");
            assert!(!h.morph.particles.is_empty(), "{form:?} should emit 3D burst particles");
            let mut prev_w = h.weights[idx];
            let mut max_step = 0.0_f32;
            let mut saw_mid = false;
            for _ in 0..38 {
                step_frames(&mut h, 1);
                let w = h.weights[idx];
                max_step = max_step.max((w - prev_w).abs());
                if w > 0.15 && w < 0.85 {
                    saw_mid = true;
                }
                assert!(h.weights.iter().all(|v| *v >= 0.));
                assert!(h.weights.iter().sum::<f32>() <= 1.0001);
                prev_w = w;
            }
            assert!(saw_mid, "{form:?} should pass through smooth intermediate blend values");
            assert!(max_step < 0.12, "{form:?} single-frame weight delta too abrupt: {max_step}");
            assert_eq!(h.morph.phase, MorphPhase::Idle, "{form:?} should settle to Idle");
            assert!((h.weights[idx] - 1.0).abs() < 0.001, "{form:?} should reach full weight");
        }
    }

    #[test]
    fn reverting_each_element_to_ink_blends_smoothly_and_emits_exit_fx() {
        for (idx, form) in [Form::Water, Form::Wind, Form::Fire, Form::Earth].into_iter().enumerate() {
            let mut h = Hero::new();
            h.unlocked_forms = 5;
            h.form = form;
            h.weights = crate::morph::weights_for(form);
            h.switch_form(Form::Ink, true);

            assert_eq!(h.morph.phase, MorphPhase::Reverting, "{form:?} should enter Reverting");
            assert!(!h.morph.particles.is_empty(), "{form:?} revert should emit exit FX particles");

            step_frames(&mut h, 14);
            assert!(
                h.weights[idx] > 0.15 && h.weights[idx] < 0.90,
                "{form:?} revert should be mid-blend at frame 14, got {}",
                h.weights[idx]
            );
            if form == Form::Fire {
                assert!(h.morph.cool_p > 0.25, "Fire revert should drive cool_p ember fade");
            }

            step_frames(&mut h, 28);
            assert_eq!(h.morph.phase, MorphPhase::Idle);
            assert!(h.weights.iter().sum::<f32>() < 0.001);
        }
    }

    #[test]
    fn cross_form_switch_blends_convexly_without_snapping() {
        let mut h = Hero::new();
        h.unlocked_forms = 5;
        h.form = Form::Water;
        h.weights = [1., 0., 0., 0.];
        h.switch_form(Form::Fire, false);

        assert_eq!(h.morph.phase, MorphPhase::Transitioning);
        assert!(!h.morph.particles.is_empty());
        step_frames(&mut h, 15);
        assert!(h.weights[0] > 0.1 && h.weights[2] > 0.1, "expected smooth cross-blend: {:?}", h.weights);
        assert!(h.weights.iter().sum::<f32>() <= 1.0001);
        step_frames(&mut h, 25);
        assert!((h.weights[2] - 1.0).abs() < 0.001 && h.weights[0] < 0.001);
    }
}
