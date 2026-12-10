//! Core domain types for Elements (元素): elements, fused forms, learned shapes,
//! LocoRoco-inspired NPCs, interactive puzzles, and animated wordless murals.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Water = 0,
    Wind = 1,
    Fire = 2,
    Earth = 3,
}

impl Element {
    pub const ALL: [Element; 4] = [Element::Water, Element::Wind, Element::Fire, Element::Earth];

    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Origin,
    Water,
    Wind,
    Fire,
    Earth,
    Blaze,   // Fire + Wind
    Mud,     // Water + Earth
    Ceramic, // Fire + Earth (hardened)
    Bubble,  // Water + Wind
    Steam,   // Water + Fire
}

impl Form {
    pub fn is_wet(self) -> bool {
        matches!(self, Form::Water | Form::Bubble | Form::Mud)
    }

    pub fn is_heavy(self) -> bool {
        matches!(self, Form::Earth | Form::Ceramic)
    }

    pub fn is_buoyant(self) -> bool {
        matches!(self, Form::Wind | Form::Bubble | Form::Steam)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShapeKind {
    Stairs = 0,
    Bridge = 1,
    Ramp = 2,
    Block = 3,
    Gear = 4,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 5] = [
        ShapeKind::Stairs,
        ShapeKind::Bridge,
        ShapeKind::Ramp,
        ShapeKind::Block,
        ShapeKind::Gear,
    ];

    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn overlaps(self, o: Rect) -> bool {
        self.x < o.right() && self.right() > o.x && self.y < o.bottom() && self.bottom() > o.y
    }

    pub fn contains_point(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformStyle {
    Grass,
    Stone,
    Clay,
    Metal,
    Rainbow,
}

#[derive(Clone, Debug)]
pub struct Platform {
    pub rect: Rect,
    #[allow(dead_code)]
    pub style: PlatformStyle,
    pub one_way: bool,
}

#[derive(Clone, Debug)]
pub struct Pipe {
    pub rect: Rect,
    /// Flow boost direction when moving in Water form (dx, dy)
    pub flow: (f32, f32),
}

#[derive(Clone, Debug)]
pub struct WindZone {
    pub rect: Rect,
    pub force: (f32, f32),
    pub active: bool,
    pub linked_switch: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Thorn {
    pub rect: Rect,
    /// True = wet giant bramble that requires Fire+Wind (Blaze)
    pub wet_giant: bool,
    pub burned: bool,
    pub burn_anim: f32,
    /// Spawns embers when burned if true (Stage 3 puzzle for fire-shy Puff)
    pub leaves_ember: bool,
}

#[derive(Clone, Debug)]
pub struct Ember {
    pub rect: Rect,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Waterfall {
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct Mold {
    pub rect: Rect,
    pub shape: ShapeKind,
    pub learned: bool,
    pub fill_progress: f32,
}

#[derive(Clone, Debug)]
pub struct Shrine {
    pub x: f32,
    pub y: f32,
    pub element: Element,
    pub collected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchKind {
    WaterWheel, // Activated by touching in Water form
    Lantern,    // Activated by Fire/Blaze
    HeavyPlate, // Activated by Earth/Ceramic/Ceramic Block or Tubby
    GearSocket, // Needs a Ceramic Gear placed nearby
    BoulderPlug,// Flushed away by Water surge
}

#[derive(Clone, Debug)]
pub struct Switch {
    pub rect: Rect,
    pub kind: SwitchKind,
    pub activated: bool,
    pub pulse: f32,
}

#[derive(Clone, Debug)]
pub struct Gate {
    pub rect: Rect,
    pub required_switches: Vec<usize>,
    pub open_ratio: f32,
}

#[derive(Clone, Debug)]
pub struct PlacedShape {
    pub kind: ShapeKind,
    pub x: f32, // center x
    pub y: f32, // bottom y (resting on ground or spanning chasm)
    pub ceramic: bool,
    pub health: f32,       // 1.0 full, decreases under water or heavy weight if soft mud
    pub collapsed: bool,
    pub collapse_timer: f32,
    pub bake_flash: f32,
}

impl PlacedShape {
    pub fn bounds(&self) -> Rect {
        match self.kind {
            ShapeKind::Stairs => Rect::new(self.x - 58.0, self.y - 72.0, 116.0, 72.0),
            ShapeKind::Bridge => Rect::new(self.x - 86.0, self.y - 24.0, 172.0, 24.0),
            ShapeKind::Ramp => Rect::new(self.x - 68.0, self.y - 60.0, 136.0, 60.0),
            ShapeKind::Block => Rect::new(self.x - 32.0, self.y - 54.0, 64.0, 54.0),
            ShapeKind::Gear => Rect::new(self.x - 34.0, self.y - 68.0, 68.0, 68.0),
        }
    }

    /// Solid collision sub-rectangles for player & NPC traversal.
    pub fn step_rects(&self) -> Vec<Rect> {
        if self.collapsed {
            return Vec::new();
        }
        match self.kind {
            ShapeKind::Stairs => vec![
                Rect::new(self.x - 58.0, self.y - 24.0, 116.0, 24.0),
                Rect::new(self.x - 20.0, self.y - 48.0, 78.0, 24.0),
                Rect::new(self.x + 18.0, self.y - 72.0, 40.0, 24.0),
            ],
            ShapeKind::Bridge => vec![Rect::new(self.x - 86.0, self.y - 24.0, 172.0, 24.0)],
            ShapeKind::Ramp => vec![
                Rect::new(self.x - 68.0, self.y - 20.0, 136.0, 20.0),
                Rect::new(self.x - 24.0, self.y - 40.0, 92.0, 20.0),
                Rect::new(self.x + 20.0, self.y - 60.0, 48.0, 20.0),
            ],
            ShapeKind::Block => vec![Rect::new(self.x - 32.0, self.y - 54.0, 64.0, 54.0)],
            ShapeKind::Gear => vec![Rect::new(self.x - 30.0, self.y - 60.0, 60.0, 60.0)],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcKind {
    Sprout,  // Short-leg sprout: light, needs stairs/bridges/cleared paths
    Tubby,   // Heavy roller: crushes soft mud, needs ceramic bridges
    Puff,    // Dandelion puff: terrified of fire/embers, floats on wind/bubble
    Artisan, // Musician/craftsman: cheers & celebrates when path/gear is ready
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintIcon {
    None,
    WindUp,
    Extinguish,
    MudStairs,
    CeramicBridge,
}

#[derive(Clone, Debug)]
pub struct Npc {
    pub kind: NpcKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub goal_x: f32,
    pub rescued: bool,
    pub scared: bool,
    pub stunned_timer: f32,
    pub bubble_hint: HintIcon,
    pub bubble_timer: f32,
    pub bounce_phase: f32,
}

impl Npc {
    pub fn new(kind: NpcKind, x: f32, y: f32, goal_x: f32) -> Self {
        let radius = match kind {
            NpcKind::Sprout => 16.0,
            NpcKind::Tubby => 25.0,
            NpcKind::Puff => 17.0,
            NpcKind::Artisan => 19.0,
        };
        Self {
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            radius,
            spawn_x: x,
            spawn_y: y,
            goal_x,
            rescued: false,
            scared: false,
            stunned_timer: 0.0,
            bubble_hint: HintIcon::None,
            bubble_timer: 0.0,
            bounce_phase: x * 0.02,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuralKind {
    WaterPipe,
    WindGlide,
    WaterWindMill,
    FireThorns,
    FireWindBlaze,
    WaterExtinguish,
    MudStairs,
    CeramicBridge,
    WorkshopGear,
    FinalPurify,
}

#[derive(Clone, Debug)]
pub struct Mural {
    pub x: f32,
    pub y: f32,
    pub kind: MuralKind,
}

#[derive(Clone, Debug)]
pub struct BossCore {
    pub x: f32,
    pub y: f32,
    pub element: Element,
    pub purified: bool,
    pub flash: f32,
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub x: f32,
    pub y: f32,
    pub cores: [BossCore; 4],
    pub ooze_y: f32,
    pub shock_timer: f32,
    pub defeated: bool,
}

impl Boss {
    pub fn purified_count(&self) -> usize {
        self.cores.iter().filter(|c| c.purified).count()
    }
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub kind: ParticleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    Water,
    Wind,
    Fire,
    Blaze,
    Earth,
    Mud,
    Ceramic,
    Smoke,
    Sparkle,
    Rainbow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageTheme {
    DripCreek,
    BreezeMeadow,
    CrackleThicket,
    ClayTerraces,
    SymphonyWorkshop,
    RainbowPeak,
}

#[derive(Clone, Debug)]
pub struct LevelData {
    pub index: usize, // 0..6
    pub theme: StageTheme,
    pub width: f32,
    pub height: f32,
    pub spawn: (f32, f32),
    pub goal: Rect,
    pub initial_elements: u8,
    pub initial_shapes: u8,
    pub platforms: Vec<Platform>,
    pub pipes: Vec<Pipe>,
    pub wind_zones: Vec<WindZone>,
    pub thorns: Vec<Thorn>,
    pub embers: Vec<Ember>,
    pub waterfalls: Vec<Waterfall>,
    pub molds: Vec<Mold>,
    pub shrines: Vec<Shrine>,
    pub switches: Vec<Switch>,
    pub gates: Vec<Gate>,
    pub npcs: Vec<Npc>,
    pub murals: Vec<Mural>,
    pub boss: Option<Boss>,
}
