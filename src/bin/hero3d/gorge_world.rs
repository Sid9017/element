//! Everything in the gorge that changes, and what Hero's input does to it. He walks, jumps and falls with the physics of
//! `sim.rs`; the six mechanisms of the chapter take over where they carry him.
use super::{
    adhesion::{self, Cling, HALF_DRY, UNDER_LEAVES},
    gorge_cairns::Cairns,
    gorge_caves::{Door, Goes, Passage},
    gorge_foes::{self as foes, Act, Body, Foes},
    gorge_story::{Scene, Story, BEYOND, PUPIL, TURNS},
    gorge_trail::{Trail, SLOPES},
    gorge_travel::{landing, Travel, LAMPS, REACH},
    gorge_works::{self as works, at_door, hero_at, Hand, Works},
    hydro_surge::{self, Surge},
    input::ActionInput,
    moisture_bloom::{crowns, pads, Kind, Moisture, CROWN_SPRING, UNROLL},
    save::Save,
    seep_flume::{at_slit, slits, way, Slide},
    sim::{Form, Hero, FORMS},
    sound::Sfx,
    waterfall_climb::{self, faces, Climb},
    wpe::{self, Throw},
    wind_draft::{against, Draught, Needs, DRAUGHTS, RIDGE, SAIL, TO_BASKET, TO_SPRITE, TURN},
    world_spec::SPRITE_TOTAL,
    world_spec_ch2::{gorge, project, leaf_sag, sag_leaf, How, Role, Step, LEAVES, LIFTS, MOVERS, P, RIDES, STRETCHES},
};

/// How fast one rides down a shortcut.
const RIDE_SPEED: f32 = 11.5;
/// The bridge takes so long to come down.
pub const BRIDGE_FALLS: f32 = 0.95;
pub const LATCH_SWINGS: f32 = 0.4;
pub const GATE_OPENS: f32 = 0.65;
/// The stone rings under the two halves of the cave's ceiling and under the fifth leaf behind the falls, and the wet
/// surfaces they hang from.
pub const LATCHES: [P; 3] = [(-88.0, 120.9, -1.5), (-109.5, 120.4, -1.5), (159.0, -13.0, 55.7)];
pub const LATCH_STRIPS: [usize; 3] = [0, 1, UNDER_LEAVES + 4];
/// Seconds after the ball has left the bridge in which it breaks the bamboo below.
const SPRING_RUNS: f32 = 0.86;
/// The shale gate and the middle of the altar.
pub const GATE: P = (-43.0, -11.0, 42.0);
pub const ALTAR: P = (0.0, 42.0, 4.0);

#[derive(Clone, Copy)]
pub enum Way {
    Ride(&'static [P]),
    Leap(P, P),
}

/// He pushes so long against a crack before he gives way.
const SQUEEZE: f32 = 0.18;

/// The wedge that holds a bridge up stands on the bank from which one crosses it.
pub fn wedge(l: &super::world_spec_ch2::Link) -> P {
    let (ax, az) = way(l);
    (l.from.0 + ax * 1.45, l.from.1 + az * 1.45, l.from.2)
}

pub fn span(a: P, b: P) -> f32 {
    level(a, b).hypot(b.2 - a.2)
}

pub fn level(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn mix(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

impl Way {
    fn seconds(&self) -> f32 {
        match self {
            Self::Ride(way) => way.windows(2).map(|w| span(w[0], w[1])).sum::<f32>() / RIDE_SPEED,
            Self::Leap(..) => 0.34,
        }
    }

    pub fn at(&self, u: f32) -> P {
        match self {
            Self::Leap(a, b) => {
                let p = mix(*a, *b, u);
                (p.0, p.1, p.2 + 2.0 * u * (1.0 - u))
            }
            Self::Ride(way) => {
                let mut left = u * way.windows(2).map(|w| span(w[0], w[1])).sum::<f32>();
                for w in way.windows(2) {
                    let long = span(w[0], w[1]);
                    if left <= long {
                        return mix(w[0], w[1], left / long);
                    }
                    left -= long;
                }
                way[way.len() - 1]
            }
        }
    }
}

pub struct Greybox {
    pub hero: Hero,
    pub time: f32,
    pub under_way: Option<(Way, f32)>,
    pub climb: Option<Climb>,
    pub cling: Option<Cling>,
    pub slide: Option<Slide>,
    pub surge: Surge,
    pub moisture: Moisture,
    /// By link: seconds since the wedge of the bridge there flew out.
    pub bridges: Vec<f32>,
    pub latches: [f32; 3],
    pub works: Works,
    pub foes: Foes,
    /// Seconds since he stepped on each bug that shows the way.
    pub guides: [f32; 2],
    /// Which way he is flying after a blow, and for how long yet.
    thrown: Throw,
    pub cairns: Cairns,
    pub trail: Trail,
    pub story: Story,
    pub travel: Travel,
    /// On his way through the mouth of a cave
    pub passage: Passage,
    pub gate: f32,
    pub sail: u8,
    pub sail_turns: f32,
    /// The sprite the wind has brought back stays, however the sail turns later.
    pub sprite_blown_in: bool,
    pub blessed: bool,
    /// So long he has pushed into a crack.
    pub squeeze: f32,
    /// How far each leaf hangs down under him, and how fast it moves.
    pub leaves: Vec<(f32, f32)>,
    /// What the camera looks at. Over a chasm that is he himself and not the ground far below.
    pub eye: P,
    /// He has just let go of that ceiling and does not touch it again so soon.
    off_ceiling: (f32, usize),
    /// How far he still is from where a mechanism has taken hold of him.
    aside: P,
    /// Bit `n - 1`: wind sprite `n` is found.
    pub sprites: u16,
    /// By sprite: how long nothing has held it any more.
    pub freed: [f32; 16],
    pub lamps: u8,
    /// The last road he stood on, should he ever fall past all of them.
    dry: P,
}

impl Greybox {
    pub fn new() -> Self {
        let mut hero = Hero::new();
        // He comes from the valley, where he has learnt to be water.
        hero.unlocked_forms = 2;
        hero.hud_brush_span = 2.0;
        let dry = (hero.x, hero.z, hero.floor());
        (0..MOVERS).for_each(|k| sag_leaf(k, 0.0));
        Self {
            hero,
            time: 0.0,
            under_way: None,
            climb: None,
            cling: None,
            slide: None,
            surge: Surge::new(),
            moisture: Moisture::new(),
            bridges: vec![0.0; gorge().links.len()],
            latches: [0.0; 3],
            works: Works::new(),
            foes: Foes::new(),
            guides: [9.0; 2],
            thrown: Throw::default(),
            cairns: Cairns::new(),
            trail: Trail::new(),
            story: Story::new(),
            travel: Travel::new(),
            passage: Passage::default(),
            gate: 0.0,
            sail: 0,
            sail_turns: TURN,
            sprite_blown_in: false,
            squeeze: 0.0,
            blessed: false,
            leaves: vec![(0.0, 0.0); LEAVES],
            eye: dry,
            off_ceiling: (0.0, 0),
            aside: (0.0, 0.0, 0.0),
            sprites: 0,
            freed: [0.0; 16],
            lamps: 0,
            dry,
        }
    }

    /// A new journey: up out of the south pool as water.
    pub fn begin(&mut self) {
        self.hero.switch_form(Form::Water, true);
        self.hero.splash = 1.0;
        self.story.opened = true;
        self.story.play(Scene::Enters);
    }

    /// For stills, `HERO_STORY=wakes`, `teaches`, `leaves`, `lights`, `map` (some of the way), `allmap`, `clouds` or `home`: that
    /// begins now.
    pub fn stage(&mut self, scene: &str) {
        (self.sprites, self.story.woken, self.story.scene) = (0x7FFF, true, None);
        match scene {
            "wakes" => self.story.play(Scene::Wakes),
            "teaches" => {
                self.put(PUPIL);
                self.story.play(Scene::Teaches);
            }
            "leaves" => {
                self.bless();
                self.put((8.0, -23.0, 26.0));
            }
            "lights" => {
                self.put(landing(1));
                self.light(landing(1), &mut |_| {});
            }
            // The east done, the west begun
            "map" | "allmap" | "clouds" => {
                self.story.woken = scene == "allmap";
                self.lamps = if scene == "map" { 0b0_0111 } else { 0b1_1111 };
                self.sprites = if scene != "allmap" { 0b0_0011_1111 } else { 0x7FFF };
                let been = |name: &str| scene == "allmap" || name.starts_with(['H', 'E']) || matches!(name, "坛→东" | "坛→西" | "W-01" | "东翼水脊");
                self.travel.seen = STRETCHES.iter().enumerate().filter(|(_, s)| been(s.name)).fold(0, |all, (k, _)| all | 1 << k);
                self.put(if scene == "map" { (-81.5, 122.0, -6.0) } else { landing(0) });
                self.travel.open_map(self.here(), self.lamps);
                if scene == "clouds" {
                    self.travel.clouds.begin(super::crossing::Leap::Lantern(2));
                }
            }
            _ => self.bless(),
        }
    }

    /// Whatever a stretch needs from the ones before it.
    #[cfg(test)]
    pub fn prepare(&mut self) {
        (self.latches, self.sail, self.sprite_blown_in) = ([1.0, 1.0, 0.0], TO_BASKET, true);
        self.works.dials[works::WEST].at = 1;
        self.cairns.open_fence();
        self.trail.open_all();
        self.story.woken = true;
        self.bless();
    }

    pub fn put(&mut self, (x, z, y): P) {
        (self.under_way, self.climb, self.cling, self.slide) = (None, None, None, None);
        self.hero.teleport_to_xyz(x, y + 0.3, z);
        self.dry = (x, z, self.hero.floor());
        self.eye = self.dry;
    }

    pub fn here(&self) -> P {
        (self.hero.x, self.hero.z, self.hero.floor() + self.hero.height)
    }

    /// Something else than his own feet moves him.
    pub fn is_carried(&self) -> bool {
        self.under_way.is_some()
    }

    pub fn stands(&self) -> bool {
        self.hero.height <= 0.0 && self.under_way.is_none() && self.climb.is_none() && self.cling.is_none() && self.slide.is_none()
    }

    pub fn is_awake(&self) -> bool {
        let of = |mask: u16| (self.sprites & mask).count_ones();
        self.sprites.count_ones() >= 12 && of(0b1_1110) >= 3 && of(0b11_1110_0000) >= 3 && of(0b11_1100_0000_0000) >= 3
    }

    fn bless(&mut self) {
        self.blessed = true;
        self.hero.unlocked_forms = 3;
        self.hero.hud_brush_span = 3.0;
    }

    /// Whether the way across a bridge or a fern is there.
    pub fn is_open(&self, link: usize) -> bool {
        let bit = gorge().links[link].unlock;
        bit != 0 && self.hero.unlocked_platforms & (1 << bit) != 0
    }

    /// How long that surface stays wet; `0` if it is dry.
    pub fn damp(&self, strip: usize) -> f32 {
        match strip {
            1 if !self.works.dials[works::WEST].flows() => 0.0,
            2 => self.works.arch_wet(),
            works::HALL => HALF_DRY,
            _ => f32::INFINITY,
        }
    }

    fn hand(&self, action: ActionInput) -> Hand {
        let here = self.here();
        let stands = self.stands();
        Hand {
            here,
            stands,
            form: self.hero.form,
            strip: self.cling.as_ref().map(|c| c.strip),
            dash: self.cling.is_some() && action.sprint_held && action.move_x.hypot(action.move_y) > 0.3,
            v: (self.hero.vx, self.hero.vz),
            mover: gorge().mover_under(here.0, here.1, here.2).filter(|_| stands),
        }
    }

    pub fn step(&mut self, dt: f32, mut action: ActionInput, mut play: impl FnMut(Sfx)) {
        let held = self.travel.holds();
        if let Some(n) = self.travel.step(dt, action, self.here(), self.lamps, &mut play) {
            return self.arrive(n);
        }
        if held || self.travel.holds() {
            return;
        }
        if action.map_pressed && self.can_open_map() {
            self.travel.open_map(self.here(), self.lamps);
            return play(Sfx::SwitchClick);
        }
        self.time += dt;
        if self.story.scene.is_some() && (action.jump_pressed || action.interact_pressed || action.sprint_held) {
            self.story.skip(self.here());
        }
        if let Some((scene, was, now)) = self.story.step(dt, self.here()) {
            return self.act(scene, was, now, dt, &mut play);
        }
        if self.thrown.flies() {
            let mut thrown = self.thrown;
            let to = thrown.step(dt, (self.hero.x, self.hero.z), |x, z| self.is_over_road(x, z));
            self.thrown = thrown;
            if self.under_way.is_none() && self.climb.is_none() && self.slide.is_none() && self.cling.is_none() {
                (self.hero.x, self.hero.z) = to;
                (action.move_x, action.move_y, action.jump_pressed) = (0.0, 0.0, false);
            }
        }
        match self.passage.step(dt) {
            Goes::Free => {}
            Goes::Waits => return,
            Goes::Over(door) => return self.come_out(door),
            Goes::On(x, z) => action = ActionInput { move_x: x, move_y: z, ..Default::default() },
        }
        self.go_on(dt, action, &mut play);
        let steer = (action.move_x, action.move_y);
        if let Some((way, t)) = self.under_way {
            let t = (t + dt / way.seconds()).min(1.0);
            self.carry(way.at(t), dt);
            self.under_way = (t < 1.0).then_some((way, t));
            if t >= 1.0 {
                self.hero.jumps = 2;
                play(Sfx::Land);
            }
        } else if let Some(mut climb) = self.climb.take() {
            self.turn(action, &mut play);
            let end = climb.step(dt, self.time, steer, action.sprint_held);
            let at = climb.place();
            self.carry(at, dt);
            match end {
                _ if self.hero.form != Form::Water => self.hero.let_go(0.0),
                waterfall_climb::End::Top => self.under_way = Some((Way::Leap(at, faces()[climb.face].top), 0.0)),
                waterfall_climb::End::Foot => self.hero.let_go(0.0),
                waterfall_climb::End::Climbing if action.jump_pressed => self.hero.let_go(2.0),
                waterfall_climb::End::Climbing => self.climb = Some(climb),
            }
        } else if let Some(mut cling) = self.cling.take() {
            self.turn(action, &mut play);
            let ink = self.hero.form != Form::Water;
            let (x, z, mut end) = cling.step(dt, (self.hero.x, self.hero.z), steer, action.sprint_held, action.jump_pressed, ink);
            if self.damp(cling.strip) <= 0.0 && matches!(end, adhesion::End::Hanging) {
                end = adhesion::End::LetGo;
            }
            self.carry((x, z, cling.height()), dt);
            if action.interact_pressed {
                for (k, ring) in LATCHES.iter().enumerate() {
                    if cling.strip == LATCH_STRIPS[k] && level(*ring, (x, z, 0.0)) < 0.9 && self.latches[k] == 0.0 {
                        self.latches[k] = dt;
                        play(Sfx::SwitchClick);
                    }
                }
            }
            self.off_ceiling = (0.6, cling.strip);
            match end {
                adhesion::End::Hanging => self.cling = Some(cling),
                adhesion::End::LetGo => {
                    self.hero.let_go(0.0);
                    // He keeps the pace he had along the wet.
                    let pace = if action.sprint_held { adhesion::DASH } else { adhesion::PACE } / steer.0.hypot(steer.1).max(1.0);
                    (self.hero.vx, self.hero.vz) = (steer.0 * pace, steer.1 * pace);
                }
                adhesion::End::Slam => self.hero.let_go(adhesion::SLAM),
            }
        } else if let Some(mut slide) = self.slide.take() {
            let out = slide.step(dt, steer);
            let aimed = slide.is_aimed();
            self.carry(slide.place(), dt);
            if out {
                let l = &gorge().links[slide.link];
                self.hero.carry_to(l.to, 0.0);
                let (ax, az) = way(l);
                (self.hero.vx, self.hero.vz) = (ax * 2.0, az * 2.0);
                // Straight into the wedge of the bridge that waits there, or past it
                for (k, b) in gorge().links.iter().enumerate() {
                    if aimed && b.how == How::Bridge && span(b.from, l.to) < 1.0 {
                        self.knock_out(k, &mut play);
                    }
                }
            } else {
                self.slide = Some(slide);
            }
        } else {
            self.on_foot(dt, action, &mut play);
        }
        self.meet(dt, action, &mut play);
        self.passage.begin(self.here(), steer);
        self.find(&mut play);
        self.tell(&mut play);
        // A plain jump does not move the picture.
        let (x, z, y) = self.here();
        let goal = (x, z, y - self.hero.height.clamp(0.0, 1.9));
        let follow = 1.0 - (-6.8 * dt).exp();
        self.eye = mix(self.eye, goal, follow);
    }

    /// There is a map as soon as a lantern burns, but not while something carries him or holds him up: he would be torn
    /// out of the middle of it.
    pub fn can_open_map(&self) -> bool {
        self.lamps != 0 && self.story.scene.is_none() && !self.passage.is_on() && !self.travel.holds() && !self.thrown.flies() && self.under_way.is_none() && self.climb.is_none() && self.cling.is_none() && self.slide.is_none()
    }

    /// Behind the clouds he is set down at the lantern `n`. Whatever he has done stays; what was in the air around him, and a
    /// trial against the clock, ends.
    fn arrive(&mut self, n: usize) {
        self.put(landing(n));
        (self.thrown, self.squeeze, self.surge.charge) = (Throw::default(), 0.0, 0.0);
        self.hero.wind_stamina = 1.0;
        self.moisture.trail.clear();
        self.foes.spits.clear();
        self.works.give_up_trial();
    }

    /// On the far side of a door, still in the dark. Whoever came down through the skylight falls the rest of the way.
    fn come_out(&mut self, door: Door) {
        self.put(door.to);
        (self.thrown, self.squeeze, self.surge.charge) = (Throw::default(), 0.0, 0.0);
        self.moisture.trail.clear();
        if door.shaft {
            (self.hero.height, self.hero.vy, self.hero.jumps) = (5.2, -2.0, 0);
        } else {
            let (ax, az) = door.goes_on();
            (self.hero.x, self.hero.z) = (door.to.0 - ax * 0.9, door.to.1 - az * 0.9);
        }
    }

    /// Lights the lantern he stands at. Only the first press at each does anything.
    fn light(&mut self, here: P, play: &mut impl FnMut(Sfx)) -> bool {
        let dark = |n: &usize| self.lamps & 1 << n == 0 && level(LAMPS[*n], here) < REACH && (LAMPS[*n].2 - here.2).abs() < 0.8;
        let Some(n) = (0..LAMPS.len()).find(dark) else { return false };
        self.lamps |= 1 << n;
        self.travel.last = Some(n);
        self.story.play(Scene::Lights);
        play(Sfx::LanternIgnite);
        true
    }

    /// What sets off the next scene. Each plays once.
    fn tell(&mut self, play: &mut impl FnMut(Sfx)) {
        let here = self.here();
        // Her last child has to be home before she wakes.
        if self.is_awake() && !self.story.woken && !self.blessed && self.story.flights.is_empty() {
            self.story.woken = true;
            self.story.play(Scene::Wakes);
            play(Sfx::StageClear);
        } else if self.blessed && !self.story.cleared && self.hero.height < 0.3 && !self.is_carried() && here.1 < BEYOND && (here.0 - 8.0).abs() < 4.0 && here.2 > 25.0 {
            self.story.cleared = true;
            self.story.play(Scene::Leaves);
            play(Sfx::StageClear);
        }
    }

    /// While a scene plays nothing else moves, neither beasts nor wind nor water, and no button does anything.
    fn act(&mut self, scene: Scene, was: f32, now: f32, dt: f32, play: &mut impl FnMut(Sfx)) {
        let cue = |at: f32| was < at && now >= at;
        match scene {
            // He may hang from a leaf or fly over a chasm meanwhile: there he stays.
            Scene::Wakes => {
                if cue(0.9) {
                    play(Sfx::MotherHumWarm);
                }
                if cue(1.1) {
                    play(Sfx::WindWhoosh);
                }
                return;
            }
            Scene::Teaches => {
                if cue(TURNS) {
                    self.bless();
                    self.hero.switch_form(Form::Wind, false);
                    play(Sfx::LearnChord);
                }
                self.hero.step(dt, ActionInput::default(), |_| {});
                let near = 1.0 - (-6.0 * dt).exp();
                (self.hero.x, self.hero.z) = (self.hero.x + (PUPIL.0 - self.hero.x) * near, self.hero.z + (PUPIL.1 - self.hero.z) * near);
                (self.hero.vx, self.hero.vz, self.hero.vy) = (0.0, 0.0, 0.0);
                self.hero.height = Story::hover(now);
                self.hero.gaze = [0.0, 0.34];
                self.hero.wind_stamina = 1.0;
            }
            Scene::Enters | Scene::Leaves | Scene::Lights => self.hero.step(dt, ActionInput::default(), &mut *play),
        }
        let (x, z, y) = self.here();
        self.eye = mix(self.eye, (x, z, y - self.hero.height.clamp(0.0, 1.9)), 1.0 - (-6.8 * dt).exp());
    }

    /// Whatever must not be lost: as soon as it changes the journey is saved.
    pub fn milestones(&self) -> (u16, u8, bool, u8, u8, u8, u16) {
        (self.sprites, self.lamps, self.blessed, self.story.to_bits(), self.hero.unlocked_platforms, self.foes.guard.beat * 4 + self.foes.summit.beat, self.trail.to_bits())
    }

    /// Whether he would still have the road or a way through the air under him there, or be nearer to it than he is.
    fn is_over_road(&self, x: f32, z: f32) -> bool {
        let out = |x: f32, z: f32| gorge().clearance(x, z, self.here().2, self.hero.unlocked_platforms);
        let there = out(x, z);
        there <= 0.1 || there < out(self.hero.x, self.hero.z) - 1e-4
    }

    /// The creatures move, and do to him what they do.
    fn meet(&mut self, dt: f32, action: ActionInput, play: &mut impl FnMut(Sfx)) {
        let held = self.under_way.is_some() || self.climb.is_some() || self.slide.is_some();
        let body = Body {
            here: self.here(),
            v: (self.hero.vx, self.hero.vz),
            vy: self.hero.vy,
            form: self.hero.form,
            air: self.hero.height > 0.0 && !held && self.cling.is_none(),
            strip: self.cling.as_ref().map(|c| c.strip),
            carried: held,
            sprint: action.sprint_held && action.move_x.hypot(action.move_y) > 0.3,
            jump_held: action.jump_held,
        };
        let mut acts = self.foes.step(dt, &body, &self.surge.rings, &mut self.works, play);
        acts.extend(self.cairns.step(dt, &body, &mut self.foes, play));
        let works = &self.works;
        acts.extend(self.trail.step(dt, &body, &self.foes, |k| SLOPES[k].door.is_some_and(|d| works.is_shut(d)), play));
        for act in acts {
            match act {
                Act::Knock(x, z) if self.cling.is_none() => {
                    self.hero.vy = self.hero.vy.max(Throw::HOP);
                    self.hero.height = self.hero.height.max(0.03);
                    self.thrown = Throw::new((x, z));
                    self.hero.impact = 1.0;
                    self.surge.charge = 0.0;
                }
                Act::Knock(..) => {}
                Act::Bounce(speed) => self.leap(speed),
                Act::Slip(x, z, hop) => {
                    let (hx, hz) = (self.hero.x, self.hero.z);
                    self.thrown = Throw::slip((x, z), |dx, dz| self.is_over_road(hx + dx, hz + dz));
                    self.leap(hop);
                }
                Act::Gust(x, z) => {
                    let to = (self.hero.x + x * dt, self.hero.z + z * dt);
                    if self.is_over_road(to.0, to.1) {
                        (self.hero.x, self.hero.z) = to;
                    }
                }
                Act::Nudge(x, z) => {
                    (self.hero.vx, self.hero.vz) = (x, z);
                    self.hero.impact = self.hero.impact.max(0.6);
                }
                Act::Place(x, z) => (self.hero.x, self.hero.z) = (x, z),
                Act::LetGo => {
                    if let Some(cling) = self.cling.take() {
                        self.off_ceiling = (0.6, cling.strip);
                        self.hero.let_go(0.0);
                    }
                }
            }
        }
        // The lanterns are of stone.
        for &(x, z, y) in LAMPS.iter().filter(|_| !held && self.cling.is_none()) {
            let mut post = wpe::Mover { class: wpe::DynamicClass::Rooted, x, z, y, vx: 0.0, vz: 0.0, radius: 0.26, height: 1.35 };
            let mut him = hero_at(self.here(), (self.hero.vx, self.hero.vz));
            wpe::contact(&mut him, &mut post, dt);
            (self.hero.x, self.hero.z) = (him.x, him.z);
        }
        self.follow_guides(dt, play);
    }

    /// Two bugs carry him over the court of the frogs, and later give wind its breath back over the last chasm.
    fn follow_guides(&mut self, dt: f32, play: &mut impl FnMut(Sfx)) {
        let (here, won) = (self.here(), self.foes.has_won_summit());
        for (k, at) in foes::guides(won).into_iter().enumerate() {
            self.guides[k] += dt;
            let free = self.hero.height > 0.0 && self.under_way.is_none() && self.guides[k] > 2.5;
            if won && self.hero.form == Form::Wind {
                if free && span(at, here) < 1.6 {
                    self.guides[k] = 0.0;
                    self.hero.wind_stamina = (self.hero.wind_stamina + 0.35).min(1.0);
                    play(Sfx::WindWhoosh);
                }
            } else if !won && free && self.hero.vy < 0.0 && level(at, here) < 1.05 && (here.2 - at.2).abs() < 0.45 {
                self.guides[k] = 0.0;
                self.leap(CROWN_SPRING);
                play(Sfx::DoubleJump);
            }
        }
    }

    /// The pad under him that would spring now; a frog only as long as it is flat.
    pub fn springs(&self, here: P) -> Option<usize> {
        self.moisture.springs(here).filter(|&k| pads()[k].kind != Kind::Frog || self.foes.is_flat(pads()[k].at))
    }

    /// The wedge flies, and the bridge comes down after it.
    fn knock_out(&mut self, bridge: usize, play: &mut impl FnMut(Sfx)) {
        if self.bridges[bridge] == 0.0 {
            self.bridges[bridge] = 1e-3;
            self.hero.impact = 1.0;
            play(Sfx::ObstacleSmash);
        }
    }

    /// Whoever has missed it runs into the wedge from the bank; 4 m a second are enough.
    fn run_into_wedge(&mut self, play: &mut impl FnMut(Sfx)) {
        let here = self.here();
        for (k, b) in gorge().links.iter().enumerate().filter(|(_, b)| b.how == How::Bridge) {
            let ((ax, az), w) = (way(b), wedge(b));
            let fast = self.hero.vx * ax + self.hero.vz * az;
            if self.bridges[k] == 0.0 && level(w, here) < 0.75 && (here.2 - w.2).abs() < 1.0 {
                if fast >= 4.0 {
                    self.knock_out(k, play);
                } else if fast > 0.5 {
                    self.works.shake = self.works.shake.max(0.2);
                }
            }
        }
    }

    /// What goes on by itself.
    fn go_on(&mut self, dt: f32, action: ActionInput, play: &mut impl FnMut(Sfx)) {
        self.surge.step(dt);
        let here = self.here();
        let soaking = self.hero.form == Form::Water && self.stands();
        self.moisture.step(dt, here, soaking);
        for (k, l) in gorge().links.iter().enumerate() {
            let done = match l.how {
                How::Bridge if self.bridges[k] > 0.0 => {
                    self.bridges[k] += dt;
                    self.bridges[k] >= BRIDGE_FALLS
                }
                How::Fern => self.moisture.fern[k] >= UNROLL,
                _ => false,
            };
            if done && !self.is_open(k) {
                self.hero.unlocked_platforms |= 1 << l.unlock;
                play(Sfx::Land);
            }
        }
        let hand = self.hand(action);
        for (k, t) in self.latches.iter_mut().enumerate() {
            if *t > 0.0 && *t < LATCH_SWINGS && hand.strip != Some(LATCH_STRIPS[k]) {
                // He has let go too soon.
                *t = 0.0;
            } else if *t > 0.0 {
                *t = (*t + dt).min(1.0);
            }
        }
        let wind = self.sail == TO_BASKET && self.sail_turns >= TURN;
        let stopped = self.works.balls[works::BRIDGE_BALL].home < SPRING_RUNS;
        let answer = self.works.step(dt, &hand, self.latches[1] >= LATCH_SWINGS, wind, play);
        if stopped && self.works.balls[works::BRIDGE_BALL].home >= SPRING_RUNS {
            // No way leads on through the bamboo, but the spring behind it brings up light.
            self.foes.pay(foes::PAID_SPRING, 12);
            play(Sfx::MotePickup);
        }
        if let Some((x, z)) = answer.thrown {
            (self.hero.x, self.hero.z) = (self.hero.x + x, self.hero.z + z);
        }
        if let Some(cling) = self.cling.as_mut().filter(|c| answer.soaked && c.left.is_finite()) {
            cling.left = HALF_DRY;
        }
        if self.gate > 0.0 {
            self.gate = (self.gate + dt).min(GATE_OPENS);
        }
        self.sail_turns = (self.sail_turns + dt).min(TURN);
        if self.sail_turns >= TURN && self.sail == TO_SPRITE {
            self.sprite_blown_in = true;
        }
        // A leaf gives under him and swings back, 16 rad/s with a damping of 0.64.
        // Hanging from its thick rib he weighs on it less.
        let hung = hand.strip.and_then(|s| s.checked_sub(UNDER_LEAVES));
        for (k, (y, v)) in self.leaves.iter_mut().enumerate() {
            let goal = if hand.mover == Some(k) { 0.55 } else if hung == Some(k) { 0.25 } else { 0.0 };
            let n = (dt * 180.0).ceil().max(1.0);
            let before = *y;
            for _ in 0..n as usize {
                *v += (256.0 * (goal - *y) - 20.48 * *v) * dt / n;
                *y += *v * dt / n;
            }
            sag_leaf(k, *y);
            if hand.mover == Some(k) {
                // It takes him along, down and up.
                self.hero.base_floor_y -= *y - before;
            }
        }
        for k in 0..works::SCALES.len() {
            let pan = LEAVES + LIFTS + k;
            let (before, on) = (leaf_sag(pan), hand.mover == Some(pan));
            let now = before + (self.works.pan_goal(k, on) - before) * (1.0 - (-16.0 * dt).exp());
            sag_leaf(pan, now);
            if on {
                self.hero.base_floor_y -= now - before;
            }
        }
        for n in 1..self.freed.len() {
            self.freed[n] = if self.is_free(n as u8) { self.freed[n] + dt } else { 0.0 };
        }
        for n in 0..LIFTS {
            let (before, up) = (-leaf_sag(LEAVES + n), self.works.risen(n));
            sag_leaf(LEAVES + n, -up);
            if hand.mover == Some(LEAVES + n) {
                self.hero.base_floor_y += up - before;
            }
        }
    }

    /// A mechanism takes hold of him at `p`: he slides there in a moment instead of jumping.
    fn take_hold(&mut self, p: P) {
        let here = self.here();
        self.aside = (here.0 - p.0, here.1 - p.1, here.2 - p.2);
    }

    fn carry(&mut self, p: P, dt: f32) {
        let fade = (-12.0 * dt).exp();
        let (x, z, y) = self.aside;
        self.aside = (x * fade, z * fade, y * fade);
        self.hero.carry_to((p.0 + self.aside.0, p.1 + self.aside.1, p.2 + self.aside.2), dt);
    }

    /// Changes his form while something carries him; on foot `Hero::step` does.
    fn turn(&mut self, action: ActionInput, play: &mut impl FnMut(Sfx)) {
        let (count, now) = (self.hero.unlocked_forms.clamp(1, 5), self.hero.form as usize);
        let next = match () {
            _ if action.next_elem_pressed => FORMS[(now + 1) % count],
            _ if action.prev_elem_pressed => FORMS[(now + count - 1) % count],
            _ => return,
        };
        self.hero.switch_form(next, true);
        play(Sfx::SwitchElem);
    }

    fn on_foot(&mut self, dt: f32, mut action: ActionInput, play: &mut impl FnMut(Sfx)) {
        let here = self.here();
        let steer = (action.move_x, action.move_y);
        let water = self.hero.form == Form::Water;
        let grounded = self.hero.height <= 0.0;
        self.off_ceiling.0 -= dt;
        if water && slits().iter().any(|s| at_slit(s, here, 0.45).is_some()) {
            // Too low in there to become anything else
            (action.next_elem_pressed, action.prev_elem_pressed) = (false, false);
        }
        if action.interact_pressed && grounded && self.press(here, play) {
            return;
        }
        if water {
            if let Some(climb) = Climb::begin(here, steer) {
                self.take_hold(climb.place());
                self.climb = Some(climb);
                play(Sfx::WaterDrop);
                return;
            }
            if grounded {
                // The race across the court of the bamboo guard
                let [a, b] = foes::RACE;
                let into = (steer.0 * (b.0 - a.0) + steer.1 * (b.1 - a.1)) / level(a, b);
                if self.foes.runs() && level(a, here) < 1.1 && (a.2 - here.2).abs() < 0.6 && into > 0.4 {
                    self.take_hold(a);
                    self.under_way = Some((Way::Ride(&foes::RACE), 0.0));
                    play(Sfx::SluiceOpen);
                    return;
                }
                if let Some(slide) = Slide::begin(here, steer) {
                    self.take_hold(slide.place());
                    self.slide = Some(slide);
                    play(Sfx::WaterDrop);
                    return;
                }
            } else if self.hero.vy > -2.5 {
                let again = |strip: usize| self.off_ceiling.0 > 0.0 && self.off_ceiling.1 == strip;
                if let Some(cling) = Cling::begin(here, |strip| !again(strip) && self.damp(strip) > 0.0) {
                    self.take_hold((here.0, here.1, cling.height()));
                    self.cling = Some(cling);
                    play(Sfx::WaterDrop);
                    return;
                }
            }
        }
        // The wind on the ridge; the landing itself lies in the lee of a wall.
        let lee = level(here, RIDGE.1) < 1.3;
        if !lee && (here.2 - RIDGE.0 .2).abs() < 3.0 && project(RIDGE.0, RIDGE.1, here.0, here.1).1 < RIDGE.2 {
            let long = level(RIDGE.0, RIDGE.1);
            let k = against(self.hero.form) / long;
            action.move_x += (RIDGE.1 .0 - RIDGE.0 .0) * k;
            action.move_y += (RIDGE.1 .1 - RIDGE.0 .1) * k;
        }
        let blows = |d: &&Draught| match d.needs {
            Needs::Gate => self.gate >= GATE_OPENS,
            Needs::Nothing => true,
            Needs::Blessing => self.blessed,
        };
        let draughts = DRAUGHTS.iter().filter(blows).filter(|d| d.holds(here) && d.carries(self.hero.form));
        // Of two that overlap, the one that blows higher
        if let Some(d) = draughts.max_by(|a, b| a.top.total_cmp(&b.top)) {
            let weight = if self.hero.form == Form::Wind { 3.2 } else { 19.0 };
            self.hero.vy = d.lift(here.2, self.hero.vy, dt, weight);
            self.hero.height = self.hero.height.max(0.03);
            self.hero.jumps = self.hero.jumps.max(1);
            self.hero.wind_stamina = 1.0;
            // It lifts him faster than he could himself.
            action.jump_held = false;
        }
        // In water a held jump gathers a wave, unless wet moss throws him up at once.
        if water && grounded && self.hero.wet() && self.springs(here).is_none() && (action.jump_pressed || self.surge.charge > 0.0) {
            action.jump_pressed = false;
            if action.jump_held {
                self.surge.charge += dt;
                self.hero.squish = (self.surge.charge / hydro_surge::CHARGE).min(1.0) * 0.8;
            } else {
                let full = self.surge.charge >= hydro_surge::CHARGE;
                self.surge.charge = 0.0;
                self.leap(6.5 * if full { hydro_surge::LEAP } else { 1.0 });
                if full {
                    self.surge.send(here);
                    self.hero.splash = 1.0;
                    play(Sfx::WaterDrop);
                }
            }
        } else {
            self.surge.charge = 0.0;
        }
        let spring = self.springs(here).filter(|_| grounded && action.jump_pressed);
        // From the board he jumps by its rules alone.
        let off_board = (grounded && action.jump_pressed && self.works.board.is_under_him()).then(|| self.works.board.jump());
        let jump_pressed = action.jump_pressed && off_board.is_none();
        let frog = grounded && action.jump_pressed && spring.is_none() && self.foes.frogs.iter().any(|f| f.flat > 0.0 && level(f.at, here) < 1.2 && (f.at.2 - here.2).abs() < 0.6);
        let falling = self.hero.vy;
        self.hero.step(dt, ActionInput { restart_pressed: false, pause_pressed: false, jump_pressed, ..action }, &mut *play);
        if self.works.board.waits() && !grounded && steer.0.hypot(steer.1) < 0.5 {
            // Straight up and down again
            let board = works::lift(works::BOARD).from;
            (self.hero.vx, self.hero.vz) = ((board.0 - self.hero.x) * 3.0, (board.1 - self.hero.z) * 3.0);
        }
        self.keep_out_of_cracks(here, dt, steer);
        self.keep_off(here);
        self.run_into_wedge(play);
        // Down the wind from the upper station water flies half as far again.
        if !grounded && self.hero.form == Form::Water && self.hero.vz < 0.0 && level(here, (-57.0, -36.0, 0.0)) < 9.0 && here.2 > 66.0 {
            self.hero.z += 0.45 * self.hero.vz * dt;
        }
        let now = self.here();
        let landed = !grounded && self.hero.height <= 0.0;
        // Whoever holds the button springs on from pad to pad.
        let again = self.springs(now).filter(|_| landed && falling < -3.0 && action.jump_held);
        if let Some(leap) = off_board {
            self.leap(leap.speed);
            // Between two jumps the button does nothing in the air: whoever is too early loses nothing.
            self.hero.jumps = leap.over as u8;
            if leap.over {
                let (ax, az) = way(works::lift(works::BOARD));
                (self.hero.vx, self.hero.vz) = (ax * 4.84, az * 4.84);
            }
            let stored = self.works.board.charge;
            play(if leap.good { Sfx::SquishBoing } else { Sfx::Jump });
            if leap.good {
                play(Sfx::PadTone(if leap.over { 4 } else { 2 * (stored - 1) }));
            }
        } else if let Some(k) = spring.or(again) {
            let pad = &pads()[k];
            self.moisture.pressed[k] = 0.0;
            self.leap(pad.spring);
            if let (Kind::Board, Some(to)) = (pad.kind, pad.to) {
                let d = level(pad.at, to);
                (self.hero.vx, self.hero.vz) = ((to.0 - pad.at.0) / d * 4.84, (to.1 - pad.at.1) / d * 4.84);
            }
            play(Sfx::Jump);
        } else if frog {
            self.leap(wpe::FROG_SPRING);
            play(Sfx::SporeBounce);
        } else if self.hero.height > 0.0 && self.hero.vy < 0.0 {
            if let Some(k) = self.moisture.crown_under(now) {
                self.moisture.crowns[k] = 0.0;
                self.leap(CROWN_SPRING);
                play(Sfx::DoubleJump);
            }
        }
        if landed && self.hero.form == Form::Ink {
            self.works.slam(now, -falling, play);
            if -falling >= works::HEAVY {
                self.hero.impact = 1.0;
            }
        }
        if self.hero.floor() + self.hero.height < -20.0 {
            self.put(self.dry);
        } else if self.hero.height <= 0.0 {
            self.dry = (self.hero.x, self.hero.z, self.hero.floor());
        }
    }

    /// Off the ground with that speed, one jump in the air left.
    fn leap(&mut self, speed: f32) {
        self.hero.vy = speed;
        self.hero.height = self.hero.height.max(0.02);
        self.hero.jumps = 1;
        self.hero.lift_speed = 5.0;
    }

    /// Only water gets through a crack, and only after it has made itself flat for a moment.
    fn keep_out_of_cracks(&mut self, before: P, dt: f32, steer: (f32, f32)) {
        let mut pushes = false;
        for slit in slits() {
            let (Some(was), Some(now)) = (at_slit(slit, before, 2.0), at_slit(slit, self.here(), 1.2)) else { continue };
            let ((_, _, _), (ax, az), _) = *slit;
            let water = self.hero.form == Form::Water;
            let into = (steer.0 * ax + steer.1 * az) * -was.signum();
            pushes |= water && now.abs() < 0.8 && into > 0.3;
            if water && (self.squeeze >= SQUEEZE || was.abs() < 0.45) {
                self.hero.squish = self.hero.squish.max(0.95 - now.abs() * 0.6);
            } else if now.abs() < 0.5 || was.signum() != now.signum() {
                let back = was.signum() * 0.5 - now;
                self.hero.x += ax * back;
                self.hero.z += az * back;
            }
        }
        self.squeeze = if pushes { self.squeeze + dt } else { 0.0 };
    }

    /// Balls, shafts and doors stand in his way.
    fn keep_off(&mut self, before: P) {
        if let Some((x, z)) = self.works.keep_out(self.here()) {
            (self.hero.x, self.hero.z) = (x, z);
        }
        if let Some((x, z)) = self.trail.keep_out(before, self.here()) {
            (self.hero.x, self.hero.z) = (x, z);
        }
        if let Some((x, z)) = self.cairns.keep_out(before, self.here()) {
            (self.hero.x, self.hero.z) = (x, z);
        }
        for door in (0..works::DOORS.len()).filter(|&d| self.works.is_shut(d)) {
            let (Some(was), Some(now)) = (at_door(door, before), at_door(door, self.here())) else { continue };
            if now.abs() < 0.7 || was.signum() != now.signum() {
                let ((ax, az), back) = (works::DOORS[door].1, was.signum() * 0.7 - now);
                self.hero.x += ax * back;
                self.hero.z += az * back;
            }
        }
    }

    /// The button on whatever stands beside him.
    fn press(&mut self, here: P, play: &mut impl FnMut(Sfx)) -> bool {
        let near = |p: P, reach: f32| level(p, here) < reach && (p.2 - here.2).abs() < 0.8;
        let mut done = true;
        let hand = self.hand(ActionInput::default());
        if self.light(here, play) || self.foes.kick(here, 1.5, play) {
            return true;
        } else if let Some(turned) = self.foes.turn_sail(here, self.hero.form) {
            if !turned {
                self.works.shake = 0.4;
            }
        } else if self.works.press(&hand, play).is_some() {
            return true;
        } else if near(SAIL, 1.8) && self.sail_turns >= TURN {
            (self.sail, self.sail_turns) = ((self.sail + 1) % 4, 0.0);
        } else if near(GATE, 1.8) && self.gate == 0.0 {
            // As long as nothing holds the scale down there is no ring to pull, only dust.
            if self.works.is_down(works::CAVE) {
                self.gate = 0.01;
            } else {
                self.works.shake = 0.4;
            }
        } else if near(ALTAR, 3.0) && self.story.woken && !self.blessed {
            self.story.play(Scene::Teaches);
            play(Sfx::MotherHumSoft);
        } else {
            done = self.shortcut(here);
        }
        if done {
            play(Sfx::SwitchClick);
        }
        done
    }

    /// Opens the shortcut whose far end he stands at. Those one rides carry him off at once.
    fn shortcut(&mut self, here: P) -> bool {
        for plan in STRETCHES {
            if let Role::Shortcut(bit) = plan.role {
                if span(plan.start, here) < 2.2 {
                    self.hero.unlocked_platforms |= 1 << bit;
                    return true;
                }
            }
        }
        let Some(ride) = RIDES.iter().find(|r| span(r.way[0], here) < 2.2) else { return false };
        self.take_hold(ride.way[0]);
        self.under_way = Some((Way::Ride(ride.way), 0.0));
        true
    }

    /// Whether what held this sprite has let it go.
    pub fn is_free(&self, sprite: u8) -> bool {
        match sprite {
            2 => !self.foes.cages[0],
            4 => !self.foes.cages[1],
            5 => self.latches[2] >= LATCH_SWINGS,
            6 => self.latches[0] >= LATCH_SWINGS,
            8 => self.surge.is_open(1),
            9 => self.works.sprung[works::RAVINE],
            11 => self.sprite_blown_in,
            14 => self.works.crowned,
            15 => self.works.side_gate >= works::BROUGHT,
            _ => true,
        }
    }

    /// Picks up the wind sprite, and remembers the road for the map.
    fn find(&mut self, play: &mut impl FnMut(Sfx)) {
        let here = self.here();
        self.travel.walks(here);
        for station in &gorge().stations {
            if span(station.at, here) > 1.6 {
                continue;
            }
            match station.what {
                Step::Sprite(n) if self.sprites & 1 << (n - 1) == 0 && self.is_free(n) => {
                    self.sprites |= 1 << (n - 1);
                    self.story.finds(n, station.at);
                    play(Sfx::WaterDrop);
                }
                _ => {}
            }
        }
    }

    /// What of it lasts, under names that chapter 1 does not use.
    pub fn write_to(&self, save: &mut Save) {
        let (x, z, y) = self.dry;
        let done = [false, self.latches[0] > 0.0, self.latches[1] > 0.0, self.gate > 0.0, self.sprite_blown_in, false, self.blessed, self.surge.is_open(1), self.latches[2] > 0.0];
        let bits = done.iter().enumerate().fold(0u16, |bits, (k, &on)| bits | (on as u16) << k);
        save.set_world("ch2_hero", format!("{x:.2} {z:.2} {y:.2}"));
        save.set_world("ch2_open", self.hero.unlocked_platforms.to_string());
        save.set_world("ch2_done", bits.to_string());
        save.set_world("ch2_works", self.works.to_text());
        save.set_world("ch2_foes", self.foes.to_text());
        save.set_world("ch2_fence", (!self.cairns.is_fenced() as u8).to_string());
        save.set_world("ch2_gates", self.trail.to_bits().to_string());
        save.set_world("ch2_story", self.story.to_bits().to_string());
        save.set_world("ch2_sail", self.sail.to_string());
        save.set_world("ch2_lamps", self.lamps.to_string());
        save.set_world("ch2_lamp", self.travel.last.map_or(String::new(), |n| n.to_string()));
        save.set_world("ch2_seen", self.travel.seen.to_string());
        save.set_world("ch2_sprites", self.sprites.to_string());
    }

    pub fn read_from(&mut self, save: &Save) {
        let number = |key: &str| save.get_world(key).and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
        let done = |k: u16| number("ch2_done") & 1 << k != 0;
        self.hero.unlocked_platforms = number("ch2_open") as u8;
        self.lamps = number("ch2_lamps") as u8 & 0x1F;
        self.travel = Travel::new();
        self.travel.last = save.get_world("ch2_lamp").and_then(|v| v.parse().ok()).filter(|n| *n < LAMPS.len() && self.lamps & (1 << *n) as u8 != 0);
        self.travel.seen = save.get_world("ch2_seen").and_then(|v| v.parse().ok()).unwrap_or(0);
        self.sprites = number("ch2_sprites") & ((1 << SPRITE_TOTAL) - 1);
        self.sail = number("ch2_sail") as u8 % 4;
        self.works = save.get_world("ch2_works").map_or_else(Works::new, |text| Works::from_text(&text));
        self.foes = save.get_world("ch2_foes").map_or_else(Foes::new, Foes::from_text);
        self.trail = Trail::from_bits(number("ch2_gates"));
        self.cairns = Cairns::new();
        // Whoever has a sprite of the west has been through it, also before there was a fence.
        if number("ch2_fence") == 1 || self.sprites & 0b11_1110_0000 != 0 {
            self.cairns.open_fence();
        }
        self.latches = [1, 2, 8].map(|k| if done(k) { 1.0 } else { 0.0 });
        self.freed = [9.0; 16];
        self.gate = if done(3) { GATE_OPENS } else { 0.0 };
        self.sprite_blown_in = done(4);
        self.story = Story::from_bits(number("ch2_story") as u8);
        if done(6) {
            self.bless();
            self.story.woken = true;
        }
        if save.get_world("ch2_hero").is_none() {
            return self.begin();
        }
        if done(7) {
            self.surge.open_at_once(1);
        }
        // What has come down or unrolled lies there at once.
        for (k, l) in gorge().links.iter().enumerate() {
            if self.is_open(k) {
                (self.bridges[k], self.moisture.fern[k]) = match l.how {
                    How::Bridge => (BRIDGE_FALLS, 0.0),
                    _ => (0.0, UNROLL),
                };
            }
        }
        let at: Vec<f32> = save.get_world("ch2_hero").map_or_else(Vec::new, |v| v.split(' ').filter_map(|n| n.parse().ok()).collect());
        if let [x, z, y] = at[..] {
            // The roads may have moved since.
            let (ground, _) = gorge().support_below(x, z, y + 0.3, self.hero.unlocked_platforms);
            if (ground - y).abs() < 0.8 {
                return self.put((x, z, y));
            }
        }
        // Then he starts again at his last lantern, or at the pool.
        self.put(self.travel.last.map_or(STRETCHES[0].start, landing));
    }

    /// The next crown on the way over that chasm.
    pub fn next_crown(&self, link: usize) -> Option<P> {
        crowns().iter().zip(&self.moisture.crowns).find(|((l, _), &since)| *l == link && since > 4.0).map(|((_, p), _)| *p)
    }
}
