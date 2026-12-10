//! Pure gameplay physics & puzzle simulation for Elements (元素).
//! Completely decoupled from raylib so all 6 stages can be tested headlessly.

use crate::input::ActionInput;
use crate::levels::build_stage;
use crate::model::*;
use crate::sound::Sfx;

const GRAVITY: f32 = 920.0;
const BASE_RADIUS: f32 = 22.0;
const WATER_RADIUS: f32 = 12.0;
const MOVE_ACCEL: f32 = 1180.0;
const MAX_SPEED: f32 = 250.0;
const JUMP_SPEED: f32 = 445.0;

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub on_ground: bool,
    pub in_pipe: bool,
    pub facing: f32,
    pub form: Form,
    pub selected_element: Option<Element>,
    pub unlocked_elements: u8,
    pub unlocked_shapes: u8,
    pub selected_shape: Option<ShapeKind>,
    pub squash_x: f32,
    pub squash_y: f32,
    pub roll_angle: f32,
    pub coyote: f32,
    pub form_flash: f32,
    pub shape_banner_timer: f32,
    pub learn_celebration: f32,
    pub recent_learned_element: Option<Element>,
    pub recent_learned_shape: Option<ShapeKind>,
}

impl Player {
    pub fn new(x: f32, y: f32, unlocked_elements: u8, unlocked_shapes: u8) -> Self {
        let selected_element = Element::ALL.into_iter().find(|e| (unlocked_elements & e.bit()) != 0);
        let selected_shape = ShapeKind::ALL.into_iter().find(|s| (unlocked_shapes & s.bit()) != 0);
        let form = match selected_element {
            Some(Element::Water) => Form::Water,
            Some(Element::Wind) => Form::Wind,
            Some(Element::Fire) => Form::Fire,
            Some(Element::Earth) => Form::Earth,
            None => Form::Origin,
        };
        let radius = if form == Form::Water { WATER_RADIUS } else { BASE_RADIUS };
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            radius,
            on_ground: false,
            in_pipe: false,
            facing: 1.0,
            form,
            selected_element,
            unlocked_elements,
            unlocked_shapes,
            selected_shape,
            squash_x: 1.0,
            squash_y: 1.0,
            roll_angle: 0.0,
            coyote: 0.0,
            form_flash: 0.0,
            shape_banner_timer: 0.0,
            learn_celebration: 0.0,
            recent_learned_element: None,
            recent_learned_shape: None,
        }
    }

    pub fn has_element(&self, e: Element) -> bool {
        (self.unlocked_elements & e.bit()) != 0
    }

    pub fn has_shape(&self, s: ShapeKind) -> bool {
        (self.unlocked_shapes & s.bit()) != 0
    }

    pub fn aabb(&self) -> Rect {
        Rect::new(
            self.x - self.radius,
            self.y - self.radius,
            self.radius * 2.0,
            self.radius * 2.0,
        )
    }
}

pub struct World {
    pub level: LevelData,
    pub player: Player,
    pub placed_shapes: Vec<PlacedShape>,
    pub particles: Vec<Particle>,
    pub events: Vec<Sfx>,
    pub time: f32,
    pub cam_x: f32,
    pub cam_y: f32,
    pub shake: f32,
    pub cleared: bool,
    pub clear_timer: f32,
    pub color_restore: f32, // 0..1 for Stage 6 visual bloom
    rng: u32,
}

impl World {
    pub fn new(stage_index: usize) -> Self {
        let level = build_stage(stage_index);
        let player = Player::new(
            level.spawn.0,
            level.spawn.1,
            level.initial_elements,
            level.initial_shapes,
        );
        let cam_x = (player.x - 240.0).max(0.0);
        Self {
            level,
            player,
            placed_shapes: Vec::new(),
            particles: Vec::new(),
            events: Vec::new(),
            time: 0.0,
            cam_x,
            cam_y: 0.0,
            shake: 0.0,
            cleared: false,
            clear_timer: 0.0,
            color_restore: if stage_index == 5 { 0.0 } else { 1.0 },
            rng: 0x51A7_E101 ^ ((stage_index as u32 + 1) * 997),
        }
    }

    fn rand_f32(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as f32) / (u32::MAX as f32)
    }

    fn emit(&mut self, sfx: Sfx) {
        self.events.push(sfx);
    }

    pub fn take_events(&mut self) -> Vec<Sfx> {
        std::mem::take(&mut self.events)
    }

    pub fn rescued_count(&self) -> u8 {
        self.level.npcs.iter().filter(|n| n.rescued).count() as u8
    }

    pub fn spawn_burst(&mut self, x: f32, y: f32, kind: ParticleKind, count: usize, speed: f32) {
        for _ in 0..count {
            let ang = self.rand_f32() * std::f32::consts::TAU;
            let spd = speed * (0.35 + self.rand_f32() * 0.75);
            let life = 0.28 + self.rand_f32() * 0.42;
            let size = 3.5 + self.rand_f32() * 5.0;
            self.particles.push(Particle {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd - 45.0,
                size,
                life,
                max_life: life,
                kind,
            });
        }
    }

    pub fn set_base_element(&mut self, e: Element) {
        if !self.player.has_element(e) {
            return;
        }
        self.player.selected_element = Some(e);
        self.player.form = match e {
            Element::Water => Form::Water,
            Element::Wind => Form::Wind,
            Element::Fire => Form::Fire,
            Element::Earth => Form::Earth,
        };
        self.player.form_flash = 0.35;
        self.player.squash_x = 1.24;
        self.player.squash_y = 0.78;
        let (sfx, pk) = match e {
            Element::Water => (Sfx::WaterDrop, ParticleKind::Water),
            Element::Wind => (Sfx::WindWhoosh, ParticleKind::Wind),
            Element::Fire => (Sfx::FireIgnite, ParticleKind::Fire),
            Element::Earth => (Sfx::EarthThud, ParticleKind::Earth),
        };
        self.emit(sfx);
        self.spawn_burst(self.player.x, self.player.y, pk, 10, 120.0);
    }

    fn cycle_element(&mut self, dir: i32) {
        let unlocked: Vec<Element> = Element::ALL
            .into_iter()
            .filter(|e| self.player.has_element(*e))
            .collect();
        if unlocked.is_empty() {
            return;
        }
        let next = match self.player.selected_element.and_then(|cur| unlocked.iter().position(|e| *e == cur)) {
            Some(idx) => {
                let len = unlocked.len() as i32;
                unlocked[(idx as i32 + dir).rem_euclid(len) as usize]
            }
            None => unlocked[0],
        };
        self.set_base_element(next);
    }

    /// Context-aware element fusion (B button):
    /// - Fire + Wind -> Blaze (supercharged flame)
    /// - Earth + Water -> Mud (molding clay)
    /// - Mud / Fire near soft placed shape -> Ceramic (harden shape & form!)
    /// - Water + Wind -> Bubble (floating lift); Water + Fire -> Steam (if pressing up)
    pub fn trigger_fuse(&mut self, move_y: f32) {
        let has_w = self.player.has_element(Element::Water);
        let has_wi = self.player.has_element(Element::Wind);
        let has_f = self.player.has_element(Element::Fire);
        let has_e = self.player.has_element(Element::Earth);

        // Priority 1: If near any soft Mud placed shape and Fire is unlocked, bake it to Ceramic!
        if has_f {
            let px = self.player.x;
            let py = self.player.y;
            let mut baked_any = false;
            let mut burst_pts = Vec::new();
            for ps in &mut self.placed_shapes {
                if !ps.ceramic && !ps.collapsed {
                    let b = ps.bounds();
                    let dx = (px - b.cx()).abs();
                    let dy = (py - b.cy()).abs();
                    if dx < b.w * 0.65 + 70.0 && dy < b.h * 0.65 + 65.0 {
                        ps.ceramic = true;
                        ps.health = 1.0;
                        ps.bake_flash = 0.6;
                        baked_any = true;
                        burst_pts.push((b.cx(), b.cy()));
                    }
                }
            }
            if baked_any {
                self.player.form = Form::Ceramic;
                self.player.form_flash = 0.45;
                self.shake = 0.25;
                self.emit(Sfx::CeramicBake);
                for (bx, by) in burst_pts {
                    self.spawn_burst(bx, by, ParticleKind::Ceramic, 18, 175.0);
                    self.spawn_burst(bx, by, ParticleKind::Fire, 10, 130.0);
                }
                return;
            }
        }

        // Priority 2: Transform player's current element into its natural fused form
        match self.player.form {
            Form::Fire if has_wi => {
                self.player.form = Form::Blaze;
                self.player.form_flash = 0.45;
                self.player.vx += self.player.facing * 170.0;
                self.shake = 0.22;
                self.emit(Sfx::BlazeRoar);
                self.spawn_burst(self.player.x, self.player.y, ParticleKind::Blaze, 20, 190.0);
            }
            Form::Blaze => {
                self.set_base_element(Element::Fire);
            }
            Form::Earth if has_w => {
                self.player.form = Form::Mud;
                self.player.form_flash = 0.35;
                self.emit(Sfx::MudSquelch);
                self.spawn_burst(self.player.x, self.player.y, ParticleKind::Mud, 14, 120.0);
            }
            Form::Mud if has_f => {
                self.player.form = Form::Ceramic;
                self.player.form_flash = 0.4;
                self.emit(Sfx::CeramicBake);
                self.spawn_burst(self.player.x, self.player.y, ParticleKind::Ceramic, 16, 150.0);
            }
            Form::Ceramic if has_w => {
                self.player.form = Form::Mud;
                self.emit(Sfx::MudSquelch);
            }
            Form::Water if has_f && move_y < -0.3 => {
                self.player.form = Form::Steam;
                self.player.vy = -610.0;
                self.player.on_ground = false;
                self.player.form_flash = 0.4;
                self.emit(Sfx::WindWhoosh);
                self.spawn_burst(self.player.x, self.player.y, ParticleKind::Smoke, 18, 180.0);
            }
            Form::Water if has_wi => {
                self.player.form = Form::Bubble;
                self.player.vy = self.player.vy.min(-180.0);
                self.player.form_flash = 0.35;
                self.emit(Sfx::WaterDrop);
                self.spawn_burst(self.player.x, self.player.y, ParticleKind::Water, 14, 130.0);
            }
            Form::Wind if has_f => {
                self.player.form = Form::Blaze;
                self.player.form_flash = 0.45;
                self.player.vx += self.player.facing * 170.0;
                self.shake = 0.22;
                self.emit(Sfx::BlazeRoar);
                self.spawn_burst(self.player.x, self.player.y, ParticleKind::Blaze, 20, 190.0);
            }
            Form::Wind if has_w => {
                self.player.form = Form::Bubble;
                self.player.form_flash = 0.35;
                self.emit(Sfx::WaterDrop);
            }
            Form::Bubble if has_w => {
                self.set_base_element(Element::Water);
            }
            Form::Steam if has_w => {
                self.set_base_element(Element::Water);
            }
            _ => {
                // Helpful fallback: if Earth+Water unlocked, turn into Mud directly
                if has_e && has_w {
                    self.player.form = Form::Mud;
                    self.emit(Sfx::MudSquelch);
                }
            }
        }
    }

    pub fn cycle_shape(&mut self) {
        let learned: Vec<ShapeKind> = ShapeKind::ALL
            .into_iter()
            .filter(|s| self.player.has_shape(*s))
            .collect();
        if learned.is_empty() {
            return;
        }
        let next = match self.player.selected_shape.and_then(|c| learned.iter().position(|s| *s == c)) {
            Some(i) => learned[(i + 1) % learned.len()],
            None => learned[0],
        };
        self.player.selected_shape = Some(next);
        self.player.shape_banner_timer = 1.6;
        self.emit(Sfx::SwitchElem);
    }

    /// Mold & place the currently selected learned shape ahead of the player (X button).
    /// In Ceramic form it places hardened immediately; in Mud/Earth it places soft Mud.
    pub fn mold_or_recall_shape(&mut self) {
        if !self.player.has_element(Element::Earth) || !self.player.has_element(Element::Water) {
            return;
        }
        let Some(kind) = self.player.selected_shape else {
            return;
        };
        // If standing right beside an existing placed shape of the same kind, recall it unless it is ceramic and locked in a gear socket
        if let Some(pos) = self.placed_shapes.iter().position(|ps| {
            ps.kind == kind && (ps.x - self.player.x).abs() < 64.0 && (ps.y - self.player.y).abs() < 80.0
        }) {
            let removed = self.placed_shapes.remove(pos);
            self.emit(Sfx::MudSquelch);
            self.spawn_burst(removed.x, removed.y - 20.0, ParticleKind::Mud, 10, 110.0);
            return;
        }

        // Automatically enter Mud if currently in Earth/Water/Origin
        let ceramic = self.player.form == Form::Ceramic;
        if !ceramic && self.player.form != Form::Mud {
            self.player.form = Form::Mud;
        }

        // Smart placement: snap bridges over nearby gaps, stairs beside ledges, gears into sockets
        let mut px = self.player.x + self.player.facing * 64.0;
        let mut py = self.player.y + self.player.radius;

        if kind == ShapeKind::Bridge {
            // Look for a chasm center ahead or nearby so bridging feels effortless & tactile
            for wf in &self.level.waterfalls {
                if (wf.rect.cx() - self.player.x).abs() < 190.0 {
                    px = wf.rect.cx();
                    // Align bridge top with nearby terrace level
                    py = self.find_nearest_terrace_y(px, py) + 24.0;
                    break;
                }
            }
        } else if kind == ShapeKind::Gear {
            for sw in &self.level.switches {
                if sw.kind == SwitchKind::GearSocket && (sw.rect.cx() - self.player.x).abs() < 150.0 {
                    px = sw.rect.cx();
                    py = sw.rect.bottom();
                    break;
                }
            }
        } else if kind == ShapeKind::Stairs {
            // Snap bottom flush to floor beneath player
            py = self.find_floor_y(self.player.x, self.player.y);
            px = self.player.x + self.player.facing * 56.0;
        } else {
            py = self.find_floor_y(px, self.player.y);
        }

        // Limit total active shapes to 3 (oldest recalled cleanly)
        if self.placed_shapes.len() >= 3 {
            self.placed_shapes.remove(0);
        }

        self.placed_shapes.push(PlacedShape {
            kind,
            x: px,
            y: py,
            ceramic,
            health: 1.0,
            collapsed: false,
            collapse_timer: 0.0,
            bake_flash: if ceramic { 0.5 } else { 0.0 },
        });
        self.player.shape_banner_timer = 1.2;
        if ceramic {
            self.emit(Sfx::CeramicBake);
            self.spawn_burst(px, py - 24.0, ParticleKind::Ceramic, 16, 140.0);
        } else {
            self.emit(Sfx::ShapePlace);
            self.spawn_burst(px, py - 24.0, ParticleKind::Mud, 14, 120.0);
        }
    }

    fn find_floor_y(&self, x: f32, y: f32) -> f32 {
        let mut best = y + self.player.radius;
        let mut min_dist = f32::MAX;
        for p in &self.level.platforms {
            if x >= p.rect.x - 20.0 && x <= p.rect.right() + 20.0 && p.rect.y >= y - 10.0 {
                let d = p.rect.y - y;
                if d < min_dist {
                    min_dist = d;
                    best = p.rect.y;
                }
            }
        }
        best
    }

    fn find_nearest_terrace_y(&self, x: f32, fallback: f32) -> f32 {
        let mut best = fallback;
        let mut min_dx = f32::MAX;
        for p in &self.level.platforms {
            if p.rect.h >= 80.0 {
                let dx = (p.rect.right() - x).abs().min((p.rect.x - x).abs());
                if dx < min_dx && dx < 160.0 {
                    min_dx = dx;
                    best = p.rect.y;
                }
            }
        }
        best
    }

    pub fn update(&mut self, dt: f32, input: ActionInput) {
        self.time += dt;
        self.shake = (self.shake - dt * 1.4).max(0.0);
        self.player.form_flash = (self.player.form_flash - dt).max(0.0);
        self.player.shape_banner_timer = (self.player.shape_banner_timer - dt).max(0.0);
        self.player.learn_celebration = (self.player.learn_celebration - dt).max(0.0);

        if self.cleared {
            self.clear_timer += dt;
            self.update_particles(dt);
            if self.level.index == 5 {
                self.color_restore = (self.color_restore + dt * 0.9).min(1.0);
                if (self.time * 12.0) as i32 != ((self.time - dt) * 12.0) as i32 {
                    self.spawn_burst(
                        self.level.goal.cx(),
                        self.level.goal.cy() - 25.0,
                        ParticleKind::Rainbow,
                        5,
                        180.0,
                    );
                }
            }
            for npc in &mut self.level.npcs {
                npc.bounce_phase += dt * 7.0;
            }
            return;
        }

        // 1. Handle element/shape commands
        if input.prev_elem_pressed {
            self.cycle_element(-1);
        }
        if input.next_elem_pressed {
            self.cycle_element(1);
        }
        if input.fuse_pressed {
            self.trigger_fuse(input.move_y);
        }
        if input.cycle_shape_pressed {
            self.cycle_shape();
        }
        if input.mold_pressed {
            self.mold_or_recall_shape();
        }

        // 2. Smooth radius transition (Water shrinks smoothly to fit narrow pipes)
        let target_r = if self.player.form == Form::Water {
            WATER_RADIUS
        } else if self.player.form == Form::Blaze || self.player.form == Form::Bubble {
            BASE_RADIUS * 1.15
        } else {
            BASE_RADIUS
        };
        let old_r = self.player.radius;
        self.player.radius += (target_r - self.player.radius) * (dt * 14.0).min(1.0);
        if self.player.on_ground {
            self.player.y -= self.player.radius - old_r;
        }

        // 3. Check pipes (only Water fits comfortably and gets boosted flow!)
        self.player.in_pipe = false;
        let pa = self.player.aabb();
        let mut emit_pipe_droplet = false;
        if self.player.form == Form::Water {
            for pipe in &self.level.pipes {
                if pa.overlaps(pipe.rect) {
                    self.player.in_pipe = true;
                    // Gently pull toward pipe flow direction + player control
                    let fx = pipe.flow.0;
                    let fy = pipe.flow.1;
                    self.player.vx += (fx + input.move_x * 220.0 - self.player.vx) * (dt * 6.5).min(1.0);
                    if fy.abs() > 1.0 {
                        self.player.vy += (fy + input.move_y * 220.0 - self.player.vy) * (dt * 6.5).min(1.0);
                    }
                    emit_pipe_droplet = true;
                }
            }
        }
        if emit_pipe_droplet && self.rand_f32() < 0.35 {
            self.particles.push(Particle {
                x: self.player.x,
                y: self.player.y,
                vx: -self.player.vx * 0.25,
                vy: -30.0,
                size: 4.0,
                life: 0.3,
                max_life: 0.3,
                kind: ParticleKind::Water,
            });
        }

        // 4. Horizontal movement & gravity
        if input.move_x.abs() > 0.08 {
            self.player.facing = input.move_x.signum();
        }
        let max_spd = match self.player.form {
            Form::Water => MAX_SPEED * 1.25,
            Form::Blaze => MAX_SPEED * 1.28,
            Form::Earth | Form::Ceramic => MAX_SPEED * 0.85,
            _ => MAX_SPEED,
        };
        if !self.player.in_pipe {
            let target_vx = input.move_x * max_spd;
            let accel = if self.player.on_ground { MOVE_ACCEL } else { MOVE_ACCEL * 0.72 };
            let dv = (target_vx - self.player.vx).clamp(-accel * dt, accel * dt);
            self.player.vx += dv;

            let grav_scale = match self.player.form {
                Form::Wind | Form::Bubble => 0.42,
                Form::Steam => 0.28,
                Form::Earth | Form::Ceramic => 1.38,
                _ => 1.0,
            };
            self.player.vy += GRAVITY * grav_scale * dt;
            if matches!(self.player.form, Form::Wind | Form::Bubble) && self.player.vy > 140.0 {
                self.player.vy = 140.0;
            }
        }

        // 5. Wind zones
        let mut fanned_blaze = false;
        for wz in &self.level.wind_zones {
            if wz.active && pa.overlaps(wz.rect) {
                if self.player.form.is_buoyant() {
                    self.player.vx += wz.force.0 * dt * 2.2;
                    self.player.vy += wz.force.1 * dt * 3.4;
                    self.player.vy = self.player.vy.clamp(-330.0, 140.0);
                    self.player.on_ground = false;
                } else if self.player.form == Form::Fire {
                    // Natural wind fans Fire into Blaze!
                    self.player.form = Form::Blaze;
                    self.player.form_flash = 0.4;
                    fanned_blaze = true;
                } else if !self.player.form.is_heavy() {
                    // Light push on non-heavy forms
                    self.player.vx += wz.force.0 * dt * 0.55;
                    self.player.vy += wz.force.1 * dt * 0.65;
                }
            }
        }
        if fanned_blaze {
            self.emit(Sfx::BlazeRoar);
        }

        // 6. Jump (with coyote time)
        if self.player.on_ground {
            self.player.coyote = 0.11;
        } else {
            self.player.coyote = (self.player.coyote - dt).max(0.0);
        }
        if input.jump_pressed && (self.player.coyote > 0.0 || self.player.form == Form::Bubble) {
            let jmp = match self.player.form {
                Form::Earth | Form::Ceramic => JUMP_SPEED * 0.88,
                Form::Wind | Form::Bubble => JUMP_SPEED * 0.94,
                _ => JUMP_SPEED,
            };
            self.player.vy = -jmp;
            self.player.on_ground = false;
            self.player.coyote = 0.0;
            self.player.squash_x = 0.74;
            self.player.squash_y = 1.32;
            self.emit(Sfx::Jump);
        } else if !input.jump_held && self.player.vy < -180.0 && self.player.form != Form::Steam {
            // Smooth variable jump height when releasing A early
            self.player.vy *= 0.86;
        }

        // 7. Collect solid geometry & resolve player collisions
        let solids = self.collect_solids(false);
        self.move_player_and_collide(dt, &solids);

        // Relax squash/stretch back toward (1, 1)
        self.player.squash_x += (1.0 - self.player.squash_x) * (dt * 11.0).min(1.0);
        self.player.squash_y += (1.0 - self.player.squash_y) * (dt * 11.0).min(1.0);
        self.player.roll_angle += (self.player.vx / self.player.radius.max(8.0)) * dt;

        // 8. Shrines (learn elements)
        self.update_shrines();

        // 9. Molds (learn shapes when in Mud/Earth/Water+Earth)
        self.update_molds(dt);

        // 10. Thorns & Embers
        self.update_thorns_and_embers(dt);

        // 11. Placed shapes vs waterfalls & switches
        self.update_placed_shapes(dt);

        // 12. Switches, Gates & linked WindZones
        self.update_switches_and_gates(dt);

        // 13. NPCs (smart movement, soft-mud collapse comedy, fire fear, rescue)
        self.update_npcs(dt);

        // 14. Stage 6 Boss & rising ooze
        self.update_boss(dt);

        // 15. Ambient element particles & particle step
        self.emit_ambient_particles();
        self.update_particles(dt);

        // 16. Camera follow (smooth look-ahead)
        let target_cam_x = (self.player.x - 270.0 + self.player.facing * 55.0)
            .clamp(0.0, (self.level.width - 640.0).max(0.0));
        self.cam_x += (target_cam_x - self.cam_x) * (dt * 5.5).min(1.0);

        // 17. Goal check
        let boss_done = self.level.boss.as_ref().map_or(true, |b| b.defeated);
        if boss_done && self.player.aabb().overlaps(self.level.goal) {
            self.cleared = true;
            self.clear_timer = 0.0;
            self.emit(Sfx::StageClear);
            self.spawn_burst(self.level.goal.cx(), self.level.goal.cy(), ParticleKind::Rainbow, 36, 220.0);
        }
    }

    fn collect_solids(&self, for_npc: bool) -> Vec<(Rect, bool)> {
        let mut out = Vec::with_capacity(self.level.platforms.len() + 16);
        for p in &self.level.platforms {
            out.push((p.rect, p.one_way));
        }
        for g in &self.level.gates {
            if g.open_ratio < 0.85 {
                let h = g.rect.h * (1.0 - g.open_ratio);
                out.push((Rect::new(g.rect.x, g.rect.y, g.rect.w, h), false));
            }
        }
        for t in &self.level.thorns {
            if !t.burned {
                out.push((t.rect, false));
            }
        }
        for ps in &self.placed_shapes {
            if !ps.collapsed && (!for_npc || ps.kind != ShapeKind::Gear) {
                for r in ps.step_rects() {
                    out.push((r, false));
                }
            }
        }
        out
    }

    fn move_player_and_collide(&mut self, dt: f32, solids: &[(Rect, bool)]) {
        let prev_bottom = self.player.y + self.player.radius;
        let was_ground = self.player.on_ground;
        self.player.on_ground = false;

        // Horizontal step (skip rects whose X span already contains player center, i.e. floors/ceilings)
        let prev_x = self.player.x;
        self.player.x += self.player.vx * dt;
        self.player.x = self.player.x.clamp(self.player.radius, self.level.width - self.player.radius);
        for &(r, one_way) in solids {
            if one_way {
                continue;
            }
            if prev_x > r.x && prev_x < r.right() {
                continue;
            }
            let pa = Rect::new(
                self.player.x - self.player.radius,
                self.player.y - self.player.radius + 2.0,
                self.player.radius * 2.0,
                (self.player.radius * 2.0 - 4.0).max(1.0),
            );
            if pa.overlaps(r) {
                if self.player.vx > 0.0 {
                    self.player.x = r.x - self.player.radius;
                    self.player.vx = 0.0;
                } else if self.player.vx < 0.0 {
                    self.player.x = r.right() + self.player.radius;
                    self.player.vx = 0.0;
                }
            }
        }

        // Vertical step (inset X slightly so side walls never teleport player to their top!)
        let vy_before = self.player.vy;
        self.player.y += self.player.vy * dt;
        for &(r, one_way) in solids {
            let pa = Rect::new(
                self.player.x - self.player.radius + 1.5,
                self.player.y - self.player.radius,
                (self.player.radius * 2.0 - 3.0).max(1.0),
                self.player.radius * 2.0,
            );
            if pa.overlaps(r) {
                if one_way {
                    if self.player.vy >= 0.0 && prev_bottom <= r.y + 8.0 {
                        self.player.y = r.y - self.player.radius;
                        self.player.vy = 0.0;
                        self.player.on_ground = true;
                    }
                } else if self.player.vy >= 0.0 {
                    self.player.y = r.y - self.player.radius;
                    self.player.vy = 0.0;
                    self.player.on_ground = true;
                } else if self.player.vy < 0.0 {
                    self.player.y = r.bottom() + self.player.radius;
                    self.player.vy = 0.0;
                }
            }
        }

        if self.player.on_ground && !was_ground && vy_before > 160.0 {
            self.player.squash_x = 1.30;
            self.player.squash_y = 0.72;
            if self.player.form.is_heavy() {
                self.shake = 0.22;
                self.emit(Sfx::EarthThud);
                self.spawn_burst(self.player.x, self.player.y + self.player.radius, ParticleKind::Earth, 10, 120.0);
            } else {
                self.emit(Sfx::Land);
            }
        }

        // Safety recovery if somehow falling out of world bounds
        if self.player.y > self.level.height + 60.0 {
            self.player.x = self.level.spawn.0;
            self.player.y = self.level.spawn.1;
            self.player.vx = 0.0;
            self.player.vy = 0.0;
        }
    }

    fn update_shrines(&mut self) {
        let mut newly_learned = None;
        for sh in &mut self.level.shrines {
            if !sh.collected {
                let dx = self.player.x - sh.x;
                let dy = self.player.y - sh.y;
                if dx * dx + dy * dy < 44.0 * 44.0 {
                    sh.collected = true;
                    newly_learned = Some((sh.element, sh.x, sh.y));
                }
            }
        }
        if let Some((elem, sx, sy)) = newly_learned {
            self.player.unlocked_elements |= elem.bit();
            self.player.learn_celebration = 1.8;
            self.player.recent_learned_element = Some(elem);
            self.player.recent_learned_shape = None;
            self.set_base_element(elem);
            self.emit(Sfx::LearnChord);
            self.spawn_burst(sx, sy, ParticleKind::Sparkle, 24, 180.0);
        }
    }

    fn update_molds(&mut self, dt: f32) {
        let can_mold = self.player.has_element(Element::Earth) && self.player.has_element(Element::Water);
        let pa = self.player.aabb();
        let mut learned_now = None;
        for m in &mut self.level.molds {
            if m.learned {
                m.fill_progress = 1.0;
                continue;
            }
            if can_mold && pa.overlaps(m.rect) {
                // Entering a mold while Mud (or Earth/Water) smoothly fills and teaches the shape!
                if self.player.form == Form::Earth || self.player.form == Form::Water {
                    self.player.form = Form::Mud;
                }
                m.fill_progress = (m.fill_progress + dt * 2.4).min(1.0);
                if m.fill_progress >= 1.0 {
                    m.learned = true;
                    learned_now = Some((m.shape, m.rect.cx(), m.rect.cy()));
                }
            } else {
                m.fill_progress = (m.fill_progress - dt * 0.8).max(0.0);
            }
        }
        if let Some((shape, mx, my)) = learned_now {
            self.player.unlocked_shapes |= shape.bit();
            self.player.selected_shape = Some(shape);
            self.player.shape_banner_timer = 2.2;
            self.player.learn_celebration = 1.6;
            self.player.recent_learned_shape = Some(shape);
            self.player.recent_learned_element = None;
            self.emit(Sfx::LearnChord);
            self.spawn_burst(mx, my, ParticleKind::Sparkle, 22, 170.0);
        }
    }

    fn update_thorns_and_embers(&mut self, dt: f32) {
        let margin = if self.player.form == Form::Blaze { 18.0 } else { 10.0 };
        let pa = Rect::new(
            self.player.x - self.player.radius - margin,
            self.player.y - self.player.radius - 10.0,
            (self.player.radius + margin) * 2.0,
            (self.player.radius + 10.0) * 2.0,
        );
        let mut new_embers = Vec::new();
        let mut effects = Vec::new();

        for t in &mut self.level.thorns {
            if t.burned {
                t.burn_anim = (t.burn_anim + dt * 2.2).min(1.0);
                continue;
            }
            if pa.overlaps(t.rect) {
                if !t.wet_giant && (self.player.form == Form::Fire || self.player.form == Form::Blaze) {
                    t.burned = true;
                    effects.push((Sfx::FireIgnite, t.rect.cx(), t.rect.cy(), ParticleKind::Fire));
                } else if t.wet_giant && self.player.form == Form::Blaze {
                    t.burned = true;
                    effects.push((Sfx::BlazeRoar, t.rect.cx(), t.rect.cy(), ParticleKind::Blaze));
                    if t.leaves_ember {
                        new_embers.push(Ember {
                            rect: Rect::new(t.rect.x - 10.0, t.rect.bottom() - 24.0, t.rect.w + 20.0, 24.0),
                            active: true,
                        });
                    }
                } else if t.wet_giant && self.player.form == Form::Fire {
                    // Bounce back with steam puff — communicates "regular fire isn't strong enough!"
                    self.player.vx = -self.player.facing * 180.0;
                    effects.push((Sfx::WaterDrop, t.rect.cx(), t.rect.cy(), ParticleKind::Smoke));
                }
            }
        }
        self.level.embers.extend(new_embers);
        for (sfx, x, y, pk) in effects {
            self.emit(sfx);
            self.spawn_burst(x, y, pk, 18, 170.0);
        }

        // Water extinguishes embers
        let mut ext_pts = Vec::new();
        if self.player.form.is_wet() {
            for e in &mut self.level.embers {
                if e.active && pa.overlaps(e.rect) {
                    e.active = false;
                    ext_pts.push((e.rect.cx(), e.rect.cy()));
                }
            }
        }
        for (ex, ey) in ext_pts {
            self.emit(Sfx::WaterDrop);
            self.spawn_burst(ex, ey, ParticleKind::Smoke, 14, 120.0);
        }
    }

    fn update_placed_shapes(&mut self, dt: f32) {
        let mut melted_pts = Vec::new();
        for ps in &mut self.placed_shapes {
            ps.bake_flash = (ps.bake_flash - dt).max(0.0);
            if ps.collapsed {
                ps.collapse_timer += dt;
                continue;
            }
            // Waterfalls gradually dissolve soft Mud shapes (Ceramic is 100% waterproof!)
            if !ps.ceramic {
                let b = ps.bounds();
                let under_water = self.level.waterfalls.iter().any(|wf| wf.rect.overlaps(b));
                if under_water {
                    ps.health -= dt * 0.42;
                    if ps.health <= 0.0 {
                        ps.collapsed = true;
                        melted_pts.push((b.cx(), b.cy()));
                    }
                }
            }
        }
        for (mx, my) in melted_pts {
            self.emit(Sfx::MudCollapse);
            self.spawn_burst(mx, my, ParticleKind::Mud, 16, 130.0);
        }
        self.placed_shapes.retain(|ps| !ps.collapsed || ps.collapse_timer < 0.7);
    }

    fn update_switches_and_gates(&mut self, dt: f32) {
        let pa = self.player.aabb();
        let mut clicked = Vec::new();
        let mut soft_gear_crushed = Vec::new();

        for sw in &mut self.level.switches {
            sw.pulse += dt * 3.5;
            if sw.activated {
                continue;
            }
            match sw.kind {
                SwitchKind::WaterWheel | SwitchKind::BoulderPlug => {
                    if self.player.form == Form::Water && pa.overlaps(sw.rect) {
                        sw.activated = true;
                        clicked.push((Sfx::SwitchClick, sw.rect.cx(), sw.rect.cy(), ParticleKind::Water));
                    }
                }
                SwitchKind::Lantern => {
                    if (self.player.form == Form::Fire || self.player.form == Form::Blaze) && pa.overlaps(sw.rect) {
                        sw.activated = true;
                        clicked.push((Sfx::FireIgnite, sw.rect.cx(), sw.rect.cy(), ParticleKind::Fire));
                    }
                }
                SwitchKind::HeavyPlate => {
                    let player_heavy = self.player.form.is_heavy() && pa.overlaps(Rect::new(sw.rect.x, sw.rect.y - 24.0, sw.rect.w, sw.rect.h + 24.0));
                    let block_on = self.placed_shapes.iter().any(|ps| {
                        !ps.collapsed
                            && ps.kind == ShapeKind::Block
                            && ps.ceramic
                            && ps.bounds().overlaps(Rect::new(sw.rect.x - 10.0, sw.rect.y - 28.0, sw.rect.w + 20.0, 44.0))
                    });
                    let tubby_on = self.level.npcs.iter().any(|n| {
                        n.kind == NpcKind::Tubby && (n.x - sw.rect.cx()).abs() < 46.0 && (n.y + n.radius - sw.rect.y).abs() < 30.0
                    });
                    if player_heavy || block_on || tubby_on {
                        sw.activated = true;
                        clicked.push((Sfx::EarthThud, sw.rect.cx(), sw.rect.cy(), ParticleKind::Sparkle));
                    }
                }
                SwitchKind::GearSocket => {
                    for (idx, ps) in self.placed_shapes.iter().enumerate() {
                        if !ps.collapsed && ps.kind == ShapeKind::Gear && ps.bounds().overlaps(sw.rect) {
                            if ps.ceramic {
                                sw.activated = true;
                                clicked.push((Sfx::CeramicBake, sw.rect.cx(), sw.rect.cy(), ParticleKind::Sparkle));
                                break;
                            } else {
                                // Soft mud gear gets chewed up by the axle!
                                soft_gear_crushed.push(idx);
                            }
                        }
                    }
                }
            }
        }
        for idx in soft_gear_crushed {
            let pos = self.placed_shapes.get_mut(idx).map(|ps| {
                ps.collapsed = true;
                (ps.x, ps.y)
            });
            if let Some((px, py)) = pos {
                self.emit(Sfx::MudCollapse);
                self.spawn_burst(px, py - 30.0, ParticleKind::Mud, 16, 150.0);
            }
        }
        for (sfx, x, y, pk) in clicked {
            self.emit(sfx);
            self.spawn_burst(x, y, pk, 18, 150.0);
        }

        // Update linked WindZones & Gates
        for wz in &mut self.level.wind_zones {
            if let Some(sw_idx) = wz.linked_switch {
                if let Some(sw) = self.level.switches.get(sw_idx) {
                    wz.active = sw.activated;
                }
            }
        }
        for g in &mut self.level.gates {
            let all_on = g
                .required_switches
                .iter()
                .all(|&idx| self.level.switches.get(idx).is_some_and(|s| s.activated));
            if all_on {
                g.open_ratio = (g.open_ratio + dt * 1.9).min(1.0);
            }
        }
    }

    fn update_npcs(&mut self, dt: f32) {
        let solids = self.collect_solids(true);
        let mut cheers = Vec::new();
        let mut crushed_shapes = Vec::new();

        for npc in &mut self.level.npcs {
            npc.bounce_phase += dt * 5.2;
            npc.bubble_timer = (npc.bubble_timer - dt).max(0.0);
            if npc.stunned_timer > 0.0 {
                npc.stunned_timer -= dt;
                continue;
            }
            if npc.rescued {
                continue;
            }

            // Check goal arrival
            if (npc.x - npc.goal_x).abs() < 42.0 {
                npc.rescued = true;
                npc.vx = 0.0;
                cheers.push((npc.x, npc.y));
                continue;
            }

            // Stage 6 NPCs celebrate once boss is purified
            if self.level.index == 5 && self.level.boss.as_ref().is_some_and(|b| !b.defeated) {
                continue;
            }

            // Check fear of active embers/fire for Dandelion Puff
            npc.scared = false;
            if npc.kind == NpcKind::Puff {
                let ember_ahead = self
                    .level
                    .embers
                    .iter()
                    .any(|e| e.active && e.rect.x > npc.x - 20.0 && e.rect.x < npc.x + 280.0);
                if ember_ahead {
                    npc.scared = true;
                    npc.vx = 0.0;
                    npc.bubble_hint = HintIcon::Extinguish;
                    npc.bubble_timer = 0.8;
                    continue;
                }
            }

            // Check if Tubby is stepping onto a soft Mud bridge -> comedic collapse!
            if npc.kind == NpcKind::Tubby {
                for (i, ps) in self.placed_shapes.iter().enumerate() {
                    if !ps.collapsed && !ps.ceramic && ps.kind == ShapeKind::Bridge {
                        let b = ps.bounds();
                        if npc.x > b.x + 18.0 && npc.x < b.right() - 18.0 && (npc.y + npc.radius - b.y).abs() < 24.0 {
                            crushed_shapes.push(i);
                            npc.stunned_timer = 1.4;
                            npc.x = npc.spawn_x;
                            npc.y = npc.spawn_y;
                            npc.vx = 0.0;
                            npc.vy = 0.0;
                            npc.bubble_hint = HintIcon::CeramicBridge;
                            npc.bubble_timer = 3.2;
                        }
                    }
                }
                if npc.stunned_timer > 0.0 {
                    continue;
                }
            }

            // Look ahead: can NPC walk toward goal_x?
            let dir = (npc.goal_x - npc.x).signum();
            let speed = match npc.kind {
                NpcKind::Sprout => 72.0,
                NpcKind::Tubby => 82.0,
                NpcKind::Puff => 78.0,
                NpcKind::Artisan => 68.0,
            };

            // Puff floats effortlessly in WindZones or when player is Bubble nearby
            let mut floating = false;
            if npc.kind == NpcKind::Puff {
                let nr = Rect::new(npc.x - npc.radius, npc.y - npc.radius, npc.radius * 2.0, npc.radius * 2.0);
                for wz in &self.level.wind_zones {
                    if wz.active && nr.overlaps(wz.rect) {
                        floating = true;
                        npc.vx = dir * speed * 1.25;
                        npc.vy = (npc.vy - 260.0 * dt).clamp(-150.0, 40.0);
                    }
                }
                if self.player.form == Form::Bubble && (self.player.x - npc.x).abs() < 75.0 && (self.player.y - npc.y).abs() < 75.0 {
                    floating = true;
                    npc.vx = (self.player.x - npc.x) * 3.0 + dir * 40.0;
                    npc.vy = (self.player.y - 10.0 - npc.y) * 3.0;
                }
            }

            if !floating {
                // Probe ground ahead so NPCs don't blindly walk into chasms
                let probe_x = npc.x + dir * (npc.radius + 14.0);
                let probe_y = npc.y + npc.radius + 16.0;
                let has_floor_ahead = solids.iter().any(|&(r, _)| r.contains_point(probe_x, probe_y));

                // Probe wall ahead
                let wall_rect = Rect::new(
                    if dir > 0.0 { npc.x + npc.radius } else { npc.x - npc.radius - 10.0 },
                    npc.y - npc.radius + 4.0,
                    10.0,
                    npc.radius * 1.6,
                );
                let blocked_wall = solids.iter().any(|&(r, ow)| !ow && wall_rect.overlaps(r));
                // Can step up a small stair step (<= 28px)?
                let high_wall = Rect::new(wall_rect.x, npc.y - npc.radius - 26.0, 10.0, 14.0);
                let can_step_up = blocked_wall && !solids.iter().any(|&(r, ow)| !ow && high_wall.overlaps(r));

                if can_step_up {
                    npc.vy = -245.0;
                    npc.vx = dir * speed * 0.9;
                } else if blocked_wall || (!has_floor_ahead && npc.kind != NpcKind::Puff) {
                    npc.vx = 0.0;
                    // Contextual wordless bubble hint!
                    if npc.bubble_timer <= 0.0 {
                        npc.bubble_hint = match npc.kind {
                            NpcKind::Sprout if blocked_wall => HintIcon::MudStairs,
                            NpcKind::Tubby if !has_floor_ahead => HintIcon::CeramicBridge,
                            NpcKind::Puff => HintIcon::WindUp,
                            _ => HintIcon::None,
                        };
                        npc.bubble_timer = 2.0;
                    }
                } else {
                    npc.vx = dir * speed;
                }
                npc.vy += GRAVITY * dt;
            }

            // Integrate NPC position & collide with solids
            npc.x += npc.vx * dt;
            npc.y += npc.vy * dt;
            for &(r, one_way) in &solids {
                let nr = Rect::new(npc.x - npc.radius, npc.y - npc.radius, npc.radius * 2.0, npc.radius * 2.0);
                if nr.overlaps(r) {
                    if npc.vy >= 0.0 && (!one_way || npc.y < r.y + 8.0) {
                        npc.y = r.y - npc.radius;
                        npc.vy = 0.0;
                    }
                }
            }
            if npc.y > self.level.height + 40.0 {
                npc.x = npc.spawn_x;
                npc.y = npc.spawn_y;
                npc.vx = 0.0;
                npc.vy = 0.0;
            }
        }

        for i in crushed_shapes {
            let pos = self.placed_shapes.get_mut(i).map(|ps| {
                ps.collapsed = true;
                (ps.x, ps.y)
            });
            if let Some((px, py)) = pos {
                self.shake = 0.25;
                self.emit(Sfx::MudCollapse);
                self.spawn_burst(px, py - 12.0, ParticleKind::Mud, 20, 160.0);
            }
        }
        for (cx, cy) in cheers {
            self.emit(Sfx::NpcCheer);
            self.spawn_burst(cx, cy, ParticleKind::Sparkle, 16, 150.0);
        }
    }

    fn update_boss(&mut self, dt: f32) {
        let Some(ref mut boss) = self.level.boss else {
            return;
        };
        if boss.defeated {
            self.color_restore = (self.color_restore + dt * 0.7).min(1.0);
            return;
        }
        boss.shock_timer += dt;
        // Slowly rise gray ooze in the first half as gentle dramatic tension
        if self.player.x < 1260.0 {
            boss.ooze_y = (boss.ooze_y - dt * 6.0).max(465.0);
        } else {
            boss.ooze_y = (boss.ooze_y + dt * 20.0).min(555.0);
        }

        let px = self.player.x;
        let py = self.player.y;
        let pform = self.player.form;
        let mut purified_pts = Vec::new();
        for core in &mut boss.cores {
            core.flash = (core.flash - dt).max(0.0);
            if core.purified {
                continue;
            }
            let d2 = (px - core.x).powi(2) + (py - core.y).powi(2);
            let matches_elem = match core.element {
                Element::Water => pform == Form::Water || pform == Form::Bubble,
                Element::Wind => pform == Form::Wind || pform == Form::Bubble,
                Element::Fire => pform == Form::Blaze || pform == Form::Fire,
                Element::Earth => pform == Form::Ceramic || pform == Form::Earth,
            };
            let ceramic_block_hit = core.element == Element::Earth
                && self.placed_shapes.iter().any(|ps| {
                    !ps.collapsed
                        && ps.ceramic
                        && (ps.x - core.x).abs() < 64.0
                        && (ps.y - core.y).abs() < 64.0
                });

            if (d2 < 52.0 * 52.0 && matches_elem) || ceramic_block_hit {
                core.purified = true;
                core.flash = 1.0;
                purified_pts.push((core.x, core.y));
            }
        }

        let count = boss.purified_count();
        self.color_restore = count as f32 / 4.0;
        let just_defeated = count == 4 && !boss.defeated;
        if just_defeated {
            boss.defeated = true;
        }
        let bx = boss.x;
        let by = boss.y;

        for (cx, cy) in purified_pts {
            self.shake = 0.3;
            self.emit(Sfx::BossCore);
            self.spawn_burst(cx, cy, ParticleKind::Rainbow, 24, 200.0);
        }
        if just_defeated {
            self.shake = 0.45;
            self.emit(Sfx::StageClear);
            self.spawn_burst(bx, by, ParticleKind::Rainbow, 48, 250.0);
        }
    }

    fn emit_ambient_particles(&mut self) {
        if self.rand_f32() > 0.22 {
            return;
        }
        let pk = match self.player.form {
            Form::Water | Form::Bubble => ParticleKind::Water,
            Form::Wind => ParticleKind::Wind,
            Form::Fire => ParticleKind::Fire,
            Form::Blaze => ParticleKind::Blaze,
            Form::Steam => ParticleKind::Smoke,
            Form::Mud => ParticleKind::Mud,
            Form::Ceramic => ParticleKind::Sparkle,
            _ => return,
        };
        let ox = (self.rand_f32() - 0.5) * self.player.radius * 1.4;
        let oy = (self.rand_f32() - 0.5) * self.player.radius * 1.2;
        let vx = -self.player.vx * 0.15 + (self.rand_f32() - 0.5) * 24.0;
        let size = 3.0 + self.rand_f32() * 3.5;
        self.particles.push(Particle {
            x: self.player.x + ox,
            y: self.player.y + oy,
            vx,
            vy: if pk == ParticleKind::Fire || pk == ParticleKind::Blaze || pk == ParticleKind::Smoke {
                -55.0
            } else {
                -15.0
            },
            size,
            life: 0.35,
            max_life: 0.35,
            kind: pk,
        });
    }

    fn update_particles(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 120.0 * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        if self.particles.len() > 260 {
            let drop_n = self.particles.len() - 260;
            self.particles.drain(0..drop_n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_n(w: &mut World, n: usize, input: ActionInput) {
        for _ in 0..n {
            w.update(1.0 / 60.0, input);
        }
    }

    #[test]
    fn stage1_water_learns_and_flows_through_narrow_pipe() {
        let mut w = World::new(0);
        assert!(!w.player.has_element(Element::Water));
        // Walk right to Water shrine at x=270
        step_n(&mut w, 120, ActionInput { move_x: 1.0, ..Default::default() });
        assert!(w.player.has_element(Element::Water), "player should learn Water");
        assert_eq!(w.player.form, Form::Water);
        // Continue flowing through narrow pipe (x=415..590)
        step_n(&mut w, 140, ActionInput { move_x: 1.0, ..Default::default() });
        assert!(w.player.x > 590.0, "Water form must pass narrow pipe, got x={}", w.player.x);
    }

    #[test]
    fn stage2_wind_and_water_windmill_combo() {
        let mut w = World::new(1);
        assert!(w.player.has_element(Element::Water));
        assert!(!w.level.wind_zones[1].active);
        // Walk right to Wind shrine
        step_n(&mut w, 120, ActionInput { move_x: 1.0, ..Default::default() });
        assert!(w.player.has_element(Element::Wind));
        // Place player in Water form at waterwheel switch to verify windmill activates
        w.set_base_element(Element::Water);
        w.player.x = 1175.0;
        w.player.y = 338.0;
        step_n(&mut w, 5, ActionInput::default());
        assert!(w.level.switches[0].activated);
        assert!(w.level.wind_zones[1].active, "WaterWheel must activate windmill updraft");
    }

    #[test]
    fn stage3_fire_plus_wind_blaze_burns_wet_giant_bramble_and_water_extinguishes() {
        let mut w = World::new(2);
        // Touch Fire shrine
        w.player.x = 270.0;
        w.player.y = 382.0;
        step_n(&mut w, 4, ActionInput::default());
        assert!(w.player.has_element(Element::Fire));
        // Regular fire cannot burn wet giant bramble (index 1)
        w.player.x = 960.0;
        w.player.y = 390.0;
        step_n(&mut w, 5, ActionInput::default());
        assert!(!w.level.thorns[1].burned, "plain Fire should bounce off wet giant bramble");
        // Fuse Fire + Wind -> Blaze and rush into the wet bramble!
        w.player.x = 960.0;
        w.player.vx = 0.0;
        w.player.facing = 1.0;
        w.trigger_fuse(0.0);
        assert_eq!(w.player.form, Form::Blaze);
        step_n(&mut w, 12, ActionInput { move_x: 1.0, ..Default::default() });
        assert!(w.level.thorns[1].burned, "Blaze must burn wet giant bramble");
        assert!(!w.level.embers.is_empty(), "burning giant bramble should spawn embers");
        // Switch to Water and extinguish embers
        w.set_base_element(Element::Water);
        w.player.x = w.level.embers[0].rect.cx();
        w.player.y = w.level.embers[0].rect.cy();
        step_n(&mut w, 5, ActionInput::default());
        assert!(w.level.embers.iter().all(|e| !e.active), "Water must extinguish embers");
    }

    #[test]
    fn stage4_mud_mold_collapses_under_tubby_until_baked_ceramic() {
        let mut w = World::new(3);
        // Touch Earth shrine
        w.player.x = 240.0;
        w.player.y = 382.0;
        step_n(&mut w, 4, ActionInput::default());
        assert!(w.player.has_element(Element::Earth));
        // Learn Bridge shape from mold index 1
        w.player.x = w.level.molds[1].rect.cx();
        w.player.y = w.level.molds[1].rect.cy();
        step_n(&mut w, 45, ActionInput::default());
        assert!(w.player.has_shape(ShapeKind::Bridge));
        // Mold a soft Mud bridge across chasm
        w.player.selected_shape = Some(ShapeKind::Bridge);
        w.player.x = 1360.0;
        w.player.y = 328.0;
        w.mold_or_recall_shape();
        assert_eq!(w.placed_shapes.len(), 1);
        assert!(!w.placed_shapes[0].ceramic);
        // Tubby steps onto soft bridge -> collapses!
        w.level.npcs[1].x = w.placed_shapes[0].x;
        w.level.npcs[1].y = w.placed_shapes[0].bounds().y - w.level.npcs[1].radius;
        step_n(&mut w, 3, ActionInput::default());
        assert!(w.placed_shapes[0].collapsed, "soft Mud bridge must collapse under Tubby");
        assert_eq!(w.level.npcs[1].bubble_hint, HintIcon::CeramicBridge);
        // Let collapsed shape clear, mold again, then fuse with Fire -> Ceramic!
        step_n(&mut w, 50, ActionInput::default());
        w.player.x = 1360.0;
        w.player.y = 328.0;
        w.mold_or_recall_shape();
        w.trigger_fuse(0.0);
        assert!(w.placed_shapes[0].ceramic, "Fire+Mud must bake bridge to Ceramic");
        // Ceramic resists waterfall & supports Tubby
        step_n(&mut w, 120, ActionInput::default());
        assert!(!w.placed_shapes[0].collapsed, "Ceramic bridge must survive waterfall");
    }

    #[test]
    fn stage5_ceramic_gear_activates_workshop_wind() {
        let mut w = World::new(4);
        // Learn Gear inside gear room
        w.player.x = w.level.molds[0].rect.cx();
        w.player.y = w.level.molds[0].rect.cy();
        step_n(&mut w, 45, ActionInput::default());
        assert!(w.player.has_shape(ShapeKind::Gear));
        // Place Gear at GearSocket & bake to Ceramic
        w.player.x = 580.0;
        w.player.y = 408.0;
        w.player.facing = 1.0;
        w.mold_or_recall_shape();
        w.trigger_fuse(0.0);
        step_n(&mut w, 5, ActionInput::default());
        assert!(w.level.switches[0].activated, "Ceramic Gear must activate GearSocket");
        assert!(w.level.wind_zones[0].active, "Workshop wind must turn on after GearSocket");
    }

    #[test]
    fn stage6_boss_four_cores_purify_and_clear_stage() {
        let mut w = World::new(5);
        let cores: Vec<(f32, f32, Element)> = w
            .level
            .boss
            .as_ref()
            .unwrap()
            .cores
            .iter()
            .map(|c| (c.x, c.y, c.element))
            .collect();
        for (cx, cy, elem) in cores {
            w.set_base_element(elem);
            w.player.x = cx;
            w.player.y = cy;
            step_n(&mut w, 4, ActionInput::default());
        }
        assert!(w.level.boss.as_ref().unwrap().defeated, "all 4 cores should purify boss");
        // Move to rainbow goal
        w.player.x = w.level.goal.cx();
        w.player.y = w.level.goal.cy();
        step_n(&mut w, 4, ActionInput::default());
        assert!(w.cleared, "touching rainbow goal after boss defeat clears Stage 6");
    }
}
