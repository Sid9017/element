//! Six hand-crafted stages for Elements (元素), following the progressive
//! Water -> Wind -> Fire -> Earth (+Shaping/Ceramic) -> Workshop -> Rainbow Peak arc.

use crate::model::*;

const WATER: u8 = 1 << (Element::Water as u8);
const WIND: u8 = 1 << (Element::Wind as u8);
const FIRE: u8 = 1 << (Element::Fire as u8);
const EARTH: u8 = 1 << (Element::Earth as u8);

const STAIRS: u8 = 1 << (ShapeKind::Stairs as u8);
const BRIDGE: u8 = 1 << (ShapeKind::Bridge as u8);
const RAMP: u8 = 1 << (ShapeKind::Ramp as u8);
const BLOCK: u8 = 1 << (ShapeKind::Block as u8);

fn plat(x: f32, y: f32, w: f32, h: f32, style: PlatformStyle) -> Platform {
    Platform {
        rect: Rect::new(x, y, w, h),
        style,
        one_way: false,
    }
}

fn oneway(x: f32, y: f32, w: f32, style: PlatformStyle) -> Platform {
    Platform {
        rect: Rect::new(x, y, w, 16.0),
        style,
        one_way: true,
    }
}

pub fn build_stage(index: usize) -> LevelData {
    match index {
        0 => stage1_drip_creek(),
        1 => stage2_breeze_meadow(),
        2 => stage3_crackle_thicket(),
        3 => stage4_clay_terraces(),
        4 => stage5_symphony_workshop(),
        _ => stage6_rainbow_peak(),
    }
}

/// Stage 1: Drip Creek (Water)
/// Learn Water -> flow through narrow glass pipe -> ride fast water stream ->
/// flush boulder plug for Short-Leg Sprout -> reach goal together.
fn stage1_drip_creek() -> LevelData {
    let g = PlatformStyle::Grass;
    let s = PlatformStyle::Stone;
    LevelData {
        index: 0,
        theme: StageTheme::DripCreek,
        width: 1920.0,
        height: 540.0,
        spawn: (90.0, 380.0),
        goal: Rect::new(1750.0, 330.0, 96.0, 90.0),
        initial_elements: 0,
        initial_shapes: 0,
        platforms: vec![
            // Left world wall & main creek meadow floor
            plat(-40.0, 0.0, 40.0, 540.0, s),
            plat(0.0, 420.0, 620.0, 120.0, g),
            // Narrow pipe barrier wall: gap at y=386..420 (height 34 -> only Water fits!)
            plat(430.0, 210.0, 140.0, 176.0, s),
            // Fast water stream aqueduct
            plat(620.0, 420.0, 520.0, 120.0, g),
            plat(660.0, 330.0, 140.0, 18.0, g),
            plat(860.0, 270.0, 180.0, 18.0, g),
            // Upper reservoir where Water flushes the boulder plug
            plat(1080.0, 230.0, 260.0, 22.0, s),
            // Second narrow pipe up to reservoir
            plat(1050.0, 120.0, 30.0, 110.0, s),
            // Main floor continuing to goal
            plat(1140.0, 420.0, 780.0, 120.0, g),
            // Right wall
            plat(1920.0, 0.0, 40.0, 540.0, s),
        ],
        pipes: vec![
            // Narrow horizontal glass pipe through the barrier
            Pipe {
                rect: Rect::new(415.0, 386.0, 175.0, 34.0),
                flow: (340.0, 0.0),
            },
            // Fast downhill creek stream boost
            Pipe {
                rect: Rect::new(620.0, 388.0, 390.0, 32.0),
                flow: (360.0, 0.0),
            },
            // Vertical water siphon up to the boulder plug
            Pipe {
                rect: Rect::new(1086.0, 238.0, 34.0, 182.0),
                flow: (0.0, -320.0),
            },
        ],
        wind_zones: vec![],
        thorns: vec![],
        embers: vec![],
        waterfalls: vec![],
        molds: vec![],
        shrines: vec![Shrine {
            x: 270.0,
            y: 382.0,
            element: Element::Water,
            collected: false,
        }],
        switches: vec![
            // Boulder plug blocking the creek gate (flushed in Water form)
            Switch {
                rect: Rect::new(1240.0, 192.0, 48.0, 38.0),
                kind: SwitchKind::BoulderPlug,
                activated: false,
                pulse: 0.0,
            },
        ],
        gates: vec![
            // Stone gate holding back Sprout until boulder plug is flushed
            Gate {
                rect: Rect::new(1360.0, 310.0, 30.0, 110.0),
                required_switches: vec![0],
                open_ratio: 0.0,
            },
        ],
        npcs: vec![Npc::new(NpcKind::Sprout, 1270.0, 400.0, 1790.0)],
        murals: vec![
            Mural {
                x: 315.0,
                y: 280.0,
                kind: MuralKind::WaterPipe,
            },
        ],
        boss: None,
    }
}

/// Stage 2: Breeze Meadow (Wind + Water)
/// Learn Wind -> glide over first chasm -> dive through bottom pipe in Water form
/// to spin the windmill -> ride new updraft -> float Dandelion Puff over chasm in Bubble/Wind.
fn stage2_breeze_meadow() -> LevelData {
    let g = PlatformStyle::Grass;
    let s = PlatformStyle::Stone;
    LevelData {
        index: 1,
        theme: StageTheme::BreezeMeadow,
        width: 2140.0,
        height: 540.0,
        spawn: (90.0, 380.0),
        goal: Rect::new(1960.0, 230.0, 96.0, 90.0),
        initial_elements: WATER,
        initial_shapes: 0,
        platforms: vec![
            plat(-40.0, 0.0, 40.0, 540.0, s),
            // Starting meadow
            plat(0.0, 420.0, 460.0, 120.0, g),
            // Chasm 1 (460..690) with updraft
            plat(690.0, 360.0, 420.0, 180.0, g),
            // Cliff wall separating windmill chamber; narrow pipe underneath at y=326..360
            plat(1010.0, 150.0, 100.0, 176.0, s),
            // Windmill terrace (accessible via narrow pipe)
            plat(1110.0, 360.0, 260.0, 180.0, g),
            // High cliff reached by windmill updraft
            plat(1370.0, 220.0, 260.0, 320.0, g),
            // Final plateau across wind chasm (1630..1860)
            plat(1860.0, 320.0, 280.0, 220.0, g),
            // Safety floor under chasms (bounces player up or lets them climb back via updraft)
            plat(460.0, 505.0, 230.0, 35.0, s),
            plat(1630.0, 505.0, 230.0, 35.0, s),
            plat(2140.0, 0.0, 40.0, 540.0, s),
        ],
        pipes: vec![
            // Water pipe under cliff to reach windmill wheel
            Pipe {
                rect: Rect::new(995.0, 326.0, 130.0, 34.0),
                flow: (280.0, 0.0),
            },
        ],
        wind_zones: vec![
            // Natural breeze over first chasm
            WindZone {
                rect: Rect::new(470.0, 180.0, 210.0, 325.0),
                force: (95.0, -340.0),
                active: true,
                linked_switch: None,
            },
            // Windmill updraft (activated by WaterWheel switch 0!)
            WindZone {
                rect: Rect::new(1190.0, 110.0, 170.0, 250.0),
                force: (85.0, -390.0),
                active: false,
                linked_switch: Some(0),
            },
            // Final valley breeze carrying Puff & player across
            WindZone {
                rect: Rect::new(1635.0, 170.0, 220.0, 335.0),
                force: (120.0, -310.0),
                active: true,
                linked_switch: None,
            },
        ],
        thorns: vec![],
        embers: vec![],
        waterfalls: vec![],
        molds: vec![],
        shrines: vec![Shrine {
            x: 280.0,
            y: 382.0,
            element: Element::Wind,
            collected: false,
        }],
        switches: vec![
            // Water wheel powering the big windmill updraft
            Switch {
                rect: Rect::new(1155.0, 316.0, 44.0, 44.0),
                kind: SwitchKind::WaterWheel,
                activated: false,
                pulse: 0.0,
            },
        ],
        gates: vec![],
        npcs: vec![
            Npc::new(NpcKind::Puff, 1470.0, 200.0, 2000.0),
            Npc::new(NpcKind::Sprout, 770.0, 340.0, 960.0),
        ],
        murals: vec![
            Mural {
                x: 340.0,
                y: 280.0,
                kind: MuralKind::WindGlide,
            },
            Mural {
                x: 910.0,
                y: 235.0,
                kind: MuralKind::WaterWindMill,
            },
        ],
        boss: None,
    }
}

/// Stage 3: Crackle Thicket (Fire + Wind + Water)
/// Learn Fire -> burn dry thorns -> meet wet giant bramble -> fuse Fire+Wind (Blaze)
/// -> extinguish embers with Water so fire-shy Puff crosses safely -> light lantern gate.
fn stage3_crackle_thicket() -> LevelData {
    let s = PlatformStyle::Stone;
    let g = PlatformStyle::Grass;
    LevelData {
        index: 2,
        theme: StageTheme::CrackleThicket,
        width: 2220.0,
        height: 540.0,
        spawn: (90.0, 380.0),
        goal: Rect::new(2040.0, 330.0, 96.0, 90.0),
        initial_elements: WATER | WIND,
        initial_shapes: 0,
        platforms: vec![
            plat(-40.0, 0.0, 40.0, 540.0, s),
            plat(0.0, 420.0, 2220.0, 120.0, g),
            // Thicket canopy overhangs so player must burn through rather than jump over
            plat(470.0, 0.0, 110.0, 290.0, s),
            plat(960.0, 0.0, 130.0, 260.0, s),
            // Upper steam-jump bonus ledge with lantern
            oneway(1430.0, 295.0, 190.0, s),
            plat(2220.0, 0.0, 40.0, 540.0, s),
        ],
        pipes: vec![],
        wind_zones: vec![
            // Helpful puffing breeze flower beside wet giant bramble (visual + gameplay hint)
            WindZone {
                rect: Rect::new(790.0, 300.0, 105.0, 120.0),
                force: (130.0, -140.0),
                active: true,
                linked_switch: None,
            },
            // Updraft to reach lantern ledge easily with Wind or Steam
            WindZone {
                rect: Rect::new(1310.0, 220.0, 110.0, 200.0),
                force: (50.0, -340.0),
                active: true,
                linked_switch: None,
            },
        ],
        thorns: vec![
            // Dry thorns (regular Fire burns them)
            Thorn {
                rect: Rect::new(492.0, 290.0, 66.0, 130.0),
                wet_giant: false,
                burned: false,
                burn_anim: 0.0,
                leaves_ember: false,
            },
            // Wet giant bramble (requires Fire + Wind = Blaze! Leaves embers behind)
            Thorn {
                rect: Rect::new(985.0, 260.0, 82.0, 160.0),
                wet_giant: true,
                burned: false,
                burn_anim: 0.0,
                leaves_ember: true,
            },
            // Final dry thorn cage holding Artisan
            Thorn {
                rect: Rect::new(1780.0, 310.0, 56.0, 110.0),
                wet_giant: false,
                burned: false,
                burn_anim: 0.0,
                leaves_ember: false,
            },
        ],
        embers: vec![],
        waterfalls: vec![],
        molds: vec![],
        shrines: vec![Shrine {
            x: 270.0,
            y: 382.0,
            element: Element::Fire,
            collected: false,
        }],
        switches: vec![
            // Lantern on upper ledge opens the main thicket gate
            Switch {
                rect: Rect::new(1505.0, 248.0, 42.0, 46.0),
                kind: SwitchKind::Lantern,
                activated: false,
                pulse: 0.0,
            },
        ],
        gates: vec![Gate {
            rect: Rect::new(1670.0, 290.0, 30.0, 130.0),
            required_switches: vec![0],
            open_ratio: 0.0,
        }],
        npcs: vec![
            // Puff waits behind the wet bramble, scared of embers until Water extinguishes them
            Npc::new(NpcKind::Puff, 760.0, 400.0, 2080.0),
            Npc::new(NpcKind::Artisan, 1880.0, 400.0, 2080.0),
        ],
        murals: vec![
            Mural {
                x: 340.0,
                y: 280.0,
                kind: MuralKind::FireThorns,
            },
            Mural {
                x: 840.0,
                y: 220.0,
                kind: MuralKind::FireWindBlaze,
            },
            Mural {
                x: 1180.0,
                y: 275.0,
                kind: MuralKind::WaterExtinguish,
            },
        ],
        boss: None,
    }
}

/// Stage 4: Clay Terraces (Earth + Water+Earth Mud Shaping + Fire+Earth Ceramic Hardening)
/// Learn Earth -> fuse Mud -> fill Stairs mold -> place Stairs for Sprout ->
/// fill Bridge mold -> place Bridge over waterfall chasm -> fire into Ceramic so Tubby crosses!
fn stage4_clay_terraces() -> LevelData {
    let c = PlatformStyle::Clay;
    let s = PlatformStyle::Stone;
    LevelData {
        index: 3,
        theme: StageTheme::ClayTerraces,
        width: 2440.0,
        height: 540.0,
        spawn: (90.0, 380.0),
        goal: Rect::new(2250.0, 260.0, 96.0, 90.0),
        initial_elements: WATER | WIND | FIRE,
        initial_shapes: 0,
        platforms: vec![
            plat(-40.0, 0.0, 40.0, 540.0, s),
            // Entry clay terrace
            plat(0.0, 420.0, 760.0, 120.0, c),
            // Raised ledge (height +70px) where Sprout needs molded Stairs
            plat(760.0, 350.0, 620.0, 190.0, c),
            // Chasm (1380..1535, width 155px -> Bridge width 172px spans it cleanly!)
            plat(1380.0, 470.0, 155.0, 70.0, s), // soft cushion pit if soft mud collapses
            // Far terrace after bridge
            plat(1535.0, 350.0, 905.0, 190.0, c),
            // Right wall
            plat(2440.0, 0.0, 40.0, 540.0, s),
        ],
        pipes: vec![],
        wind_zones: vec![],
        thorns: vec![],
        embers: vec![],
        waterfalls: vec![
            // Gentle drip waterfall over the bridge chasm: dissolves soft Mud, harmless to Ceramic!
            Waterfall {
                rect: Rect::new(1440.0, 110.0, 36.0, 360.0),
            },
        ],
        molds: vec![
            // Mold 1: Stairs
            Mold {
                rect: Rect::new(450.0, 354.0, 96.0, 66.0),
                shape: ShapeKind::Stairs,
                learned: false,
                fill_progress: 0.0,
            },
            // Mold 2: Bridge
            Mold {
                rect: Rect::new(1080.0, 306.0, 112.0, 44.0),
                shape: ShapeKind::Bridge,
                learned: false,
                fill_progress: 0.0,
            },
            // Mold 3: Heavy Block (for kiln heavy plate)
            Mold {
                rect: Rect::new(1720.0, 294.0, 64.0, 56.0),
                shape: ShapeKind::Block,
                learned: false,
                fill_progress: 0.0,
            },
        ],
        shrines: vec![Shrine {
            x: 240.0,
            y: 382.0,
            element: Element::Earth,
            collected: false,
        }],
        switches: vec![
            // Heavy plate near kiln gate (Earth, Ceramic, Tubby, or Ceramic Block activates it)
            Switch {
                rect: Rect::new(1880.0, 336.0, 72.0, 14.0),
                kind: SwitchKind::HeavyPlate,
                activated: false,
                pulse: 0.0,
            },
        ],
        gates: vec![Gate {
            rect: Rect::new(2050.0, 220.0, 32.0, 130.0),
            required_switches: vec![0],
            open_ratio: 0.0,
        }],
        npcs: vec![
            // Sprout needs Stairs to climb from y=420 up to y=350
            Npc::new(NpcKind::Sprout, 600.0, 400.0, 2290.0),
            // Tubby needs a CERAMIC Bridge across the 1380..1535 chasm (crushes soft mud!)
            Npc::new(NpcKind::Tubby, 1240.0, 325.0, 2290.0),
        ],
        murals: vec![
            Mural {
                x: 560.0,
                y: 250.0,
                kind: MuralKind::MudStairs,
            },
            Mural {
                x: 1320.0,
                y: 210.0,
                kind: MuralKind::CeramicBridge,
            },
        ],
        boss: None,
    }
}

/// Stage 5: Symphony Workshop (All Elements + Shapes Combined Pipeline)
/// Pipe into gear chamber -> learn Gear -> place & fire Ceramic Gear in GearSocket ->
/// power workshop wind -> Blaze wet thorns -> Ceramic Ramp/Block -> escort all 3 NPCs.
fn stage5_symphony_workshop() -> LevelData {
    let m = PlatformStyle::Metal;
    let c = PlatformStyle::Clay;
    LevelData {
        index: 4,
        theme: StageTheme::SymphonyWorkshop,
        width: 2560.0,
        height: 560.0,
        spawn: (90.0, 390.0),
        goal: Rect::new(2360.0, 340.0, 100.0, 90.0),
        initial_elements: WATER | WIND | FIRE | EARTH,
        initial_shapes: STAIRS | BRIDGE | BLOCK,
        platforms: vec![
            plat(-40.0, 0.0, 40.0, 560.0, m),
            // Main workshop floor
            plat(0.0, 430.0, 1180.0, 130.0, m),
            // Locked gear room ceiling + wall (narrow pipe entry at y=396..430)
            plat(380.0, 210.0, 42.0, 186.0, m),
            plat(380.0, 210.0, 440.0, 24.0, m),
            plat(780.0, 210.0, 42.0, 186.0, m),
            // Central bridge gap (1180..1330)
            plat(1180.0, 500.0, 150.0, 60.0, m),
            // Right workshop hall
            plat(1330.0, 430.0, 1230.0, 130.0, m),
            // Upper forge balcony
            plat(1520.0, 280.0, 340.0, 22.0, c),
            // Overhang above wet bramble
            plat(1650.0, 0.0, 100.0, 150.0, m),
            plat(2560.0, 0.0, 40.0, 560.0, m),
        ],
        pipes: vec![
            // Entry & exit narrow pipes of the gear room
            Pipe {
                rect: Rect::new(365.0, 396.0, 72.0, 34.0),
                flow: (260.0, 0.0),
            },
            Pipe {
                rect: Rect::new(765.0, 396.0, 72.0, 34.0),
                flow: (260.0, 0.0),
            },
        ],
        wind_zones: vec![
            // Powered by Ceramic Gear in switch 0! Lifts player & Puff up to forge balcony
            WindZone {
                rect: Rect::new(1360.0, 150.0, 150.0, 280.0),
                force: (60.0, -370.0),
                active: false,
                linked_switch: Some(0),
            },
        ],
        thorns: vec![
            // Wet giant bramble guarding forge lantern (needs Fire+Wind Blaze)
            Thorn {
                rect: Rect::new(1665.0, 150.0, 72.0, 130.0),
                wet_giant: true,
                burned: false,
                burn_anim: 0.0,
                leaves_ember: false,
            },
        ],
        embers: vec![],
        waterfalls: vec![Waterfall {
            rect: Rect::new(1240.0, 130.0, 34.0, 370.0),
        }],
        molds: vec![
            // Learn Gear inside gear room
            Mold {
                rect: Rect::new(470.0, 362.0, 72.0, 68.0),
                shape: ShapeKind::Gear,
                learned: false,
                fill_progress: 0.0,
            },
            // Learn Ramp in right hall
            Mold {
                rect: Rect::new(1920.0, 370.0, 100.0, 60.0),
                shape: ShapeKind::Ramp,
                learned: false,
                fill_progress: 0.0,
            },
        ],
        shrines: vec![],
        switches: vec![
            // Switch 0: GearSocket inside gear room (MUST be Ceramic Gear!)
            Switch {
                rect: Rect::new(630.0, 354.0, 72.0, 72.0),
                kind: SwitchKind::GearSocket,
                activated: false,
                pulse: 0.0,
            },
            // Switch 1: Forge Lantern behind wet bramble
            Switch {
                rect: Rect::new(1785.0, 232.0, 42.0, 48.0),
                kind: SwitchKind::Lantern,
                activated: false,
                pulse: 0.0,
            },
            // Switch 2: Heavy plate on workshop floor
            Switch {
                rect: Rect::new(2060.0, 416.0, 72.0, 14.0),
                kind: SwitchKind::HeavyPlate,
                activated: false,
                pulse: 0.0,
            },
        ],
        gates: vec![
            // Master symphony gate opens once Gear + Forge Lantern + Heavy Plate are active
            Gate {
                rect: Rect::new(2210.0, 300.0, 32.0, 130.0),
                required_switches: vec![0, 1, 2],
                open_ratio: 0.0,
            },
        ],
        npcs: vec![
            Npc::new(NpcKind::Sprout, 960.0, 410.0, 2400.0),
            Npc::new(NpcKind::Tubby, 1060.0, 405.0, 2400.0),
            Npc::new(NpcKind::Puff, 1430.0, 410.0, 2400.0),
            Npc::new(NpcKind::Artisan, 2290.0, 410.0, 2400.0),
        ],
        murals: vec![
            Mural {
                x: 615.0,
                y: 280.0,
                kind: MuralKind::WorkshopGear,
            },
            Mural {
                x: 1580.0,
                y: 190.0,
                kind: MuralKind::FireWindBlaze,
            },
        ],
        boss: None,
    }
}

/// Stage 6: Rainbow Peak (Final Escape + 4-Core Purification Boss + Chorus Finale)
/// Outrun rising gray ooze through an elemental gauntlet, then purify the four
/// elemental cores (Water, Wind, Fire+Wind, Earth/Ceramic) to restore color to the world!
fn stage6_rainbow_peak() -> LevelData {
    let r = PlatformStyle::Rainbow;
    let s = PlatformStyle::Stone;
    LevelData {
        index: 5,
        theme: StageTheme::RainbowPeak,
        width: 2480.0,
        height: 560.0,
        spawn: (90.0, 410.0),
        goal: Rect::new(2260.0, 280.0, 120.0, 110.0),
        initial_elements: WATER | WIND | FIRE | EARTH,
        initial_shapes: STAIRS | BRIDGE | RAMP | BLOCK | (1 << (ShapeKind::Gear as u8)),
        platforms: vec![
            plat(-40.0, 0.0, 40.0, 560.0, s),
            // Gauntlet leg 1: Water pipe sprint
            plat(0.0, 440.0, 580.0, 120.0, r),
            plat(340.0, 240.0, 120.0, 166.0, s),
            // Gauntlet leg 2: Wind updraft chasm (580..760)
            plat(580.0, 515.0, 180.0, 45.0, s),
            plat(760.0, 390.0, 520.0, 170.0, r),
            // Overhang over wet dark bramble
            plat(1010.0, 0.0, 100.0, 250.0, s),
            // Boss summit arena (1280..2480)
            plat(1280.0, 390.0, 1200.0, 170.0, r),
            // Floating arena ledges around the grumpy gray storm blob
            oneway(1430.0, 280.0, 160.0, r),
            oneway(1750.0, 210.0, 180.0, r),
            oneway(2010.0, 280.0, 160.0, r),
            plat(2480.0, 0.0, 40.0, 560.0, s),
        ],
        pipes: vec![
            Pipe {
                rect: Rect::new(325.0, 406.0, 150.0, 34.0),
                flow: (380.0, 0.0),
            },
            // Arena water conduit leading to Water core
            Pipe {
                rect: Rect::new(1450.0, 286.0, 36.0, 104.0),
                flow: (0.0, -340.0),
            },
        ],
        wind_zones: vec![
            WindZone {
                rect: Rect::new(585.0, 180.0, 170.0, 335.0),
                force: (110.0, -370.0),
                active: true,
                linked_switch: None,
            },
            // Boss arena updrafts for Wind core
            WindZone {
                rect: Rect::new(1620.0, 140.0, 110.0, 250.0),
                force: (45.0, -360.0),
                active: true,
                linked_switch: None,
            },
            WindZone {
                rect: Rect::new(1920.0, 140.0, 110.0, 250.0),
                force: (-35.0, -360.0),
                active: true,
                linked_switch: None,
            },
        ],
        thorns: vec![Thorn {
            rect: Rect::new(1025.0, 250.0, 74.0, 140.0),
            wet_giant: true,
            burned: false,
            burn_anim: 0.0,
            leaves_ember: false,
        }],
        embers: vec![],
        waterfalls: vec![],
        molds: vec![],
        shrines: vec![],
        switches: vec![],
        gates: vec![],
        npcs: vec![
            Npc::new(NpcKind::Sprout, 1340.0, 370.0, 2300.0),
            Npc::new(NpcKind::Tubby, 1390.0, 365.0, 2320.0),
            Npc::new(NpcKind::Puff, 2170.0, 370.0, 2340.0),
            Npc::new(NpcKind::Artisan, 2215.0, 370.0, 2360.0),
        ],
        murals: vec![Mural {
            x: 1380.0,
            y: 185.0,
            kind: MuralKind::FinalPurify,
        }],
        boss: Some(Boss {
            x: 1840.0,
            y: 305.0,
            cores: [
                BossCore {
                    x: 1510.0,
                    y: 250.0,
                    element: Element::Water,
                    purified: false,
                    flash: 0.0,
                },
                BossCore {
                    x: 1840.0,
                    y: 175.0,
                    element: Element::Wind,
                    purified: false,
                    flash: 0.0,
                },
                BossCore {
                    x: 2090.0,
                    y: 250.0,
                    element: Element::Fire,
                    purified: false,
                    flash: 0.0,
                },
                BossCore {
                    x: 1840.0,
                    y: 365.0,
                    element: Element::Earth,
                    purified: false,
                    flash: 0.0,
                },
            ],
            ooze_y: 550.0,
            shock_timer: 0.0,
            defeated: false,
        }),
    }
}
