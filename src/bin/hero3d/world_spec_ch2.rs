//! Chapter 2 ("风灵之峡"): the roads of the gorge, up to three of them above one another.
//!
//! Every stretch is written down as the steps Hero takes along it: he walks from node to node, a mechanism lifts him
//! to the next ledge, something stands beside the road. From that one list come the surfaces he stands on
//! (`DeckLayer`), the ways between them (`Link`), and the distances the layout tests check.
//!
//! Rules of the layout:
//! - on the way forward Hero never walks more than `MAX_WALK` metres before something answers him;
//! - a road bends every 7–8 m;
//! - where two roads cross, the upper one leaves at least `MIN_HEADROOM` metres over the lower one;
//! - whatever is still shut or folded up, he gets back to the lantern at the altar on foot (`Role::Back` and falls);
//! - a fall that must not be climbed is at least 3 m high: two jumps reach 1.95 m, and a foot 0.62 m above it.
use super::{
    gorge_caves as caves,
    gorge_works::{PAN_HIGH, SCALES},
    world_spec::SurfaceKind,
};
use std::sync::OnceLock;

/// `(x, z, elevation)`: x grows eastward, z southward, all in metres from the middle of the map.
pub type P = (f32, f32, f32);

/// The longest walk on the way forward without anything to do.
#[cfg(test)]
pub const MAX_WALK: f32 = 18.0;
/// The least room between two roads that cross.
#[cfg(test)]
pub const MIN_HEADROOM: f32 = 2.6;
/// How high a foot steps up without a jump, as in `WorldSpec::support_below`.
pub const STEP_UP: f32 = 0.62;
/// So far beyond its rim a road still bears him: a little farther than the wall of air lets him lean out, so that nobody
/// slips down between the two.
const EDGE: f32 = 0.30;
/// What is only to be looked at stands so far outside every road.
pub const VERGE: f32 = 0.75;
/// Under everything. Hero never gets there: the roads have walls of air.
const ABYSS: f32 = -40.0;

/// What brings Hero from one ledge to the next. Until its mechanism is built the greybox carries him over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// M15 吸水苔垫
    Moss,
    /// M01 逆瀑水道
    Falls,
    /// M07 竹渠飞射
    Flume,
    /// M05 冲栓断桥
    Bridge,
    /// M02 蓄力竹跳板
    Vault,
    /// M03 水力柱
    Pillar,
    /// M14 旱蕨桥
    Fern,
    /// M21 苍竹弹板, then from crown to crown of the C04
    Bugs,
    /// M09 滴露悬叶
    Leaf,
    /// M12 蓄水叶斗 wets the arch of M08, and he hangs from it until he drops as ink onto M20 原石秤
    Cling,
    /// C02 泄气风蛙
    Frog,
    /// M17 风穴石闸
    Wind,
    /// M19 旋翼吊篮
    Basket,
    /// Over the last chasm in the form of wind
    Glide,
    /// Through a mouth in the rock into a cave, or out of it: `gorge_caves`
    Mouth,
    /// Down through a skylight
    Shaft,
}

impl How {
    /// Once used it stays: a bridge that has come down, a fern that has unrolled.
    #[cfg(test)]
    pub fn stays(self) -> bool {
        matches!(self, Self::Bridge | Self::Fern)
    }

    /// He simply walks or falls through; the way itself takes no room in the world.
    pub fn is_door(self) -> bool {
        matches!(self, Self::Mouth | Self::Shaft)
    }

    /// Hero may drop back down the same way.
    #[cfg(test)]
    pub fn falls_back(self) -> bool {
        matches!(self, Self::Moss | Self::Falls | Self::Vault | Self::Pillar | Self::Frog | Self::Wind | Self::Basket)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Step {
    /// On foot through these nodes.
    Walk(&'static [P]),
    /// A round court of that radius where he stands.
    Court(f32),
    /// Over to there.
    Hop(How, P),
    /// Over a ledge down to there, and never back up.
    Drop(P),
    /// A mechanism that stands here.
    Mark(&'static str),
    /// P02 风铃草: only to look at, on a ledge out of his reach. Whatever he can touch has to be of use to
    /// him, so nothing that looks as if it could be broken or drunk from belongs here.
    Prop(u8),
    /// So many of the creature C0n
    Foe(u8, u8),
    /// The fight at the end of a wing
    Guard,
    Sprite(u8),
    Lamp(u8),
}
use Step::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The way forward.
    Main,
    /// Away from it and back: a crown, a second look at the cave.
    Side,
    /// Always open, for the way home.
    Back,
    /// Opens from its far side, bit `n` of the unlock mask.
    Shortcut(u8),
}

pub struct Stretch {
    pub name: &'static str,
    pub role: Role,
    /// Half of the road's width.
    pub hw: f32,
    pub start: P,
    pub steps: &'static [Step],
}

const fn main(name: &'static str, hw: f32, start: P, steps: &'static [Step]) -> Stretch {
    Stretch { name, role: Role::Main, hw, start, steps }
}
const fn side(name: &'static str, hw: f32, start: P, steps: &'static [Step]) -> Stretch {
    Stretch { name, role: Role::Side, hw, start, steps }
}
const fn back(name: &'static str, hw: f32, start: P, steps: &'static [Step]) -> Stretch {
    Stretch { name, role: Role::Back, hw, start, steps }
}

use How::*;

pub const STRETCHES: &[Stretch] = &[
    // ------------------------------------------------------------------ 中央
    main("H-01", 2.3, (0.0, 104.0, -2.0), &[
        Court(6.0), Walk(&[(0.0, 96.0, -2.0)]), Mark("M13"), Walk(&[(3.0, 89.0, -1.6), (-1.0, 84.0, -1.0)]), Mark("M15"),
        Hop(Moss, (-5.0, 81.0, 2.0)), Hop(Moss, (-9.0, 78.0, 4.0)), Walk(&[(-12.0, 84.0, 4.0)]),
        // Over the bridge under which he came in
        Walk(&[(-7.0, 90.0, 4.0)]), Mark("P04"), Walk(&[(1.0, 90.0, 4.0)]), Foe(1, 1), Walk(&[(8.0, 87.0, 4.0), (11.0, 80.0, 4.0)]), Mark("P05"),
        Walk(&[(7.0, 73.0, 4.0)]), Mark("P05闸"), Walk(&[(10.0, 66.0, 4.0), (6.5, 60.0, 4.0)]), Mark("P06"), Walk(&[(3.0, 55.5, 4.0), (1.5, 50.5, 4.0)]),
    ]),
    main("H-02", 2.5, (1.5, 50.5, 4.0), &[
        Lamp(0), Walk(&[(0.0, 42.0, 4.0)]), Court(8.6), Mark("M13"), Walk(&[(8.8, 42.0, 4.0)]), Foe(2, 1), Walk(&[(15.0, 45.0, 0.4), (17.5, 43.8, 0.0)]),
        Mark("M01"), Hop(Falls, (18.5, 41.0, 10.0)), Sprite(1), Walk(&[(24.0, 38.0, 9.0), (29.0, 36.0, 8.0)]), Mark("M15"),
        Hop(Moss, (31.0, 33.0, 10.5)),
    ]),
    main("坛→东", 1.9, (31.0, 33.0, 10.5), &[
        Walk(&[(37.0, 38.0, 10.2), (44.0, 38.0, 10.0)]), Foe(1, 1), Walk(&[(49.0, 44.0, 10.0), (56.0, 47.0, 10.0)]), Prop(2), Mark("P05"),
        Walk(&[(57.0, 54.0, 10.0)]), Mark("P05闸"), Walk(&[(62.0, 60.0, 10.0)]),
    ]),
    main("坛→西", 2.0, (-8.4, 43.0, 4.0), &[
        Walk(&[(-15.0, 47.0, 1.5)]), Mark("P08"), Walk(&[(-22.0, 45.0, -1.0), (-29.0, 49.0, -1.0)]), Prop(2),
        // Stones run down as cairns are run down: the only way through the fence below
        Mark("P04"), Walk(&[(-36.0, 47.0, -3.5)]), Mark("P01"), Walk(&[(-42.0, 51.0, -6.0)]), Mark("P05"), Walk(&[(-48.0, 57.0, -6.0)]), Mark("P05闸"),
    ]),
    back("坛东南坡", 1.6, (19.0, 41.5, 10.0), &[Walk(&[(23.0, 47.0, 8.5)]), Drop((19.0, 51.0, 5.2)), Walk(&[(13.0, 51.0, 4.4), (6.0, 47.5, 4.0)])]),
    // ------------------------------------------------------------------ 东翼
    main("E-01", 1.9, (62.0, 60.0, 10.0), &[
        Walk(&[(66.0, 64.0, 10.0)]), Mark("M06"), Walk(&[(71.0, 68.0, 9.0)]), Mark("M07"), Hop(Flume, (88.0, 74.0, 6.0)),
        Mark("M05"), Hop(Bridge, (96.0, 77.0, 6.0)), Walk(&[(101.0, 80.0, 6.0)]), Court(3.4), Foe(1, 1), Sprite(2), Mark("M15"),
        Hop(Moss, (104.0, 85.0, 9.0)), Walk(&[(108.0, 91.0, 9.0), (115.0, 93.0, 9.0)]), Mark("M15"), Hop(Moss, (119.0, 96.0, 12.0)),
        Walk(&[(121.0, 102.0, 12.0)]), Walk(&[(128.0, 104.0, 12.0)]), Foe(1, 1), Mark("M15"), Hop(Moss, (132.0, 101.0, 15.0)),
        Walk(&[(132.0, 95.0, 16.0)]), Walk(&[(125.0, 93.0, 16.0)]),
    ]),
    main("E-02", 2.1, (125.0, 93.0, 16.0), &[
        Lamp(1), Walk(&[(120.0, 90.0, 16.0)]), Mark("M21石"), Walk(&[(113.0, 87.0, 16.0)]), Mark("P06"),
        Walk(&[(106.0, 83.0, 16.0), (103.0, 76.0, 16.0)]), Mark("M02"), Hop(Vault, (103.0, 69.0, 19.8)), Walk(&[(106.4, 66.28, 19.8)]), Mark("M04"),
        Walk(&[(108.0, 65.0, 19.8)]), Mark("M03"),
        Hop(Pillar, (110.0, 61.0, 24.0)), Walk(&[(114.0, 57.0, 24.0)]), Mark("M14"), Hop(Fern, (121.0, 56.0, 24.0)), Sprite(3),
        Walk(&[(126.0, 51.0, 25.0)]), Prop(2), Walk(&[(125.0, 44.0, 26.0)]), Mark("M22甲"),
    ]),
    main("E-03", 1.6, (125.0, 44.0, 26.0), &[
        Walk(&[(129.0, 38.0, 26.0), (128.0, 34.0, 26.0)]), Mark("M21板"), Foe(4, 3), Hop(Bugs, (128.0, 22.0, 34.0)),
        Walk(&[(129.0, 19.0, 34.0), (134.0, 13.0, 34.0), (130.676, 7.183, 34.0)]), Mark("P06"), Walk(&[(130.0, 6.0, 34.0), (134.0, -1.0, 34.0)]),
    ]),
    main("E-04", 1.8, (134.0, -1.0, 34.0), &[
        Court(4.0), Walk(&[(134.0, -7.0, 34.0)]), Mark("M01"), Foe(5, 3), Hop(Falls, (134.0, -10.0, 52.0)), Court(2.6),
        Hop(Falls, (134.0, -14.0, 72.0)), Walk(&[(130.0, -20.0, 72.0), (134.0, -27.0, 72.0)]), Mark("P07"), Walk(&[(128.0, -32.0, 72.0)]), Prop(2),
        Walk(&[(122.0, -36.0, 72.0)]), Mark("P06"),
    ]),
    main("E-05", 2.2, (122.0, -36.0, 72.0), &[
        Walk(&[(118.0, -42.0, 72.0), (114.0, -49.0, 72.0)]), Court(7.0), Foe(1, 2), Prop(2), Guard, Mark("M07"), Sprite(4), Walk(&[(109.0, -52.0, 72.0)]),
        Mark("M15"), Hop(Moss, (105.0, -55.0, 75.2)), Walk(&[(99.0, -57.0, 76.0)]), Lamp(2), Mark("M22乙"),
    ]),
    side("#5★ 瀑后五叶", 1.7, (136.0, -10.4, 52.0), &[
        Mark("M09"), Foe(3, 2), Hop(Moss, (139.0, -11.0, 55.8)), Hop(Leaf, (144.0, -12.0, 55.8)), Hop(Leaf, (149.0, -13.0, 55.8)),
        Hop(Leaf, (154.0, -13.0, 55.8)), Hop(Leaf, (159.0, -13.0, 55.8)), Mark("M10"), Hop(Leaf, (164.0, -13.0, 55.8)), Court(2.4), Sprite(5),
    ]),
    // Catches whoever falls off a leaf, and leads back to the niche only
    back("龛下回水沟", 2.6, (164.0, -10.0, 52.4), &[Walk(&[(150.0, -11.5, 52.2), (135.5, -10.4, 52.0)])]),
    back("旋翼涧苔床", 1.6, (128.0, 28.0, 25.0), &[Court(4.4), Walk(&[(123.0, 31.0, 25.0), (123.5, 37.0, 25.8), (128.0, 39.0, 26.0)])]),
    // From the court of bamboo down the wet ridge to the foot of the falls
    back("东翼水脊", 1.7, (120.5, -51.0, 72.0), &[
        Drop((127.0, -53.0, 68.5)), Drop((133.5, -51.0, 65.0)), Drop((139.5, -47.0, 61.6)), Drop((144.5, -41.5, 58.1)), Drop((147.5, -35.0, 54.7)),
        Drop((149.0, -28.0, 51.2)), Drop((149.0, -21.0, 47.8)), Drop((147.5, -14.0, 44.3)), Drop((145.0, -7.5, 40.9)), Drop((140.5, -1.5, 37.4)),
        Drop((135.0, -0.5, 34.0)),
    ]),
    // Under the bridge and round to the south of the altar
    back("东翼回折道", 1.9, (98.5, 81.5, 6.0), &[
        Drop((93.0, 86.5, 2.7)), Walk(&[(80.0, 86.0, 2.6), (68.0, 80.0, 2.5), (54.0, 73.0, 2.4), (40.0, 67.0, 2.3), (28.0, 64.0, 2.3)]),
        Drop((21.0, 62.0, -1.0)), Walk(&[(14.5, 61.0, 1.5), (8.5, 60.5, 4.0)]),
    ]),
    // Whoever misses the wedge lands on this side of the bridge
    back("飞栓岸坡", 1.6, (88.0, 74.0, 6.0), &[Drop((86.0, 80.5, 2.7)), Walk(&[(84.5, 86.0, 2.65)])]),
    // ------------------------------------------------------------------ 西翼
    // Into the mountain: the hall lies far from here, and `gorge_caves` says how he gets there and out again.
    main("W-01", 2.0, (-48.0, 57.0, -6.0), &[
        Walk(&[(-54.0, 59.0, -6.0)]), Mark("M06"), Walk(&[(-60.5, 62.0, -6.0), (-64.0, 60.5, -6.0)]), Hop(Mouth, (-76.0, 128.4, -6.0)),
        Walk(&[(-77.0, 124.5, -6.0), (-81.5, 122.0, -6.0)]), Court(2.5), Mark("M15"), Foe(3, 2), Mark("M08"), Mark("M10"),
        // Under the wet roof over the river
        Hop(Cling, (-94.0, 121.6, -6.0)), Court(2.6), Sprite(6), Walk(&[(-99.5, 120.5, -6.0)]), Court(3.0), Walk(&[(-106.0, 120.5, -6.0)]), Mark("M08"),
        Walk(&[(-111.5, 122.5, -6.0), (-113.0, 128.4, -6.0)]), Hop(Mouth, (-87.0, 61.0, -6.0)), Walk(&[(-87.0, 64.0, -6.0)]),
    ]),
    // Whoever lets go over the river wades back to the bank he came from.
    back("溪洞暗河", 2.7, (-91.3, 121.4, -6.0), &[Drop((-87.5, 120.0, -9.2)), Walk(&[(-87.5, 126.5, -9.2)])]),
    back("溪洞上岸坡", 1.9, (-87.5, 126.5, -9.2), &[Walk(&[(-84.9, 128.4, -9.2), (-79.0, 129.0, -6.0), (-77.0, 126.8, -6.0)])]),
    main("W-02", 1.75, (-87.0, 64.0, -6.0), &[
        Walk(&[(-91.0, 65.0, -6.0)]), Mark("M15"), Hop(Moss, (-95.0, 62.0, -2.5)), Hop(Moss, (-94.0, 57.5, 1.0)), Hop(Moss, (-90.0, 55.0, 4.5)),
        Lamp(3), Walk(&[(-84.0, 58.0, 4.5), (-76.0, 62.0, 4.5)]), Mark("M04"), Walk(&[(-70.0, 57.0, 4.5)]), Walk(&[(-67.0, 51.0, 4.5)]), Prop(2),
        Mark("M03"), Hop(Pillar, (-70.0, 46.0, 8.7)), Hop(Pillar, (-74.0, 43.0, 12.9)), Hop(Pillar, (-78.0, 40.0, 17.1)), Walk(&[(-82.0, 37.0, 17.1)]),
        Mark("M14"), Hop(Fern, (-89.0, 36.0, 17.6)), Sprite(7), Walk(&[(-94.0, 33.0, 18.0)]), Mark("M22丙"),
    ]),
    // Through the skylight, whose water he has just turned, to the dry half of the cave
    side("天窗回洞", 1.8, (-76.0, 62.0, 4.5), &[Drop((-77.6, 65.4, -1.0)), Hop(Shaft, (-99.5, 121.2, -6.0)), Mark("M08"), Walk(&[(-103.5, 119.9, -6.0)]), Mark("M10")]),
    main("W-03", 2.3, (-94.0, 33.0, 18.0), &[
        Walk(&[(-101.0, 31.0, 18.0)]), Mark("M13"), Walk(&[(-106.0, 27.0, 18.0)]), Court(7.0), Foe(2, 1), Walk(&[(-111.0, 18.0, 18.0)]), Mark("M06"),
        Walk(&[(-114.0, 11.0, 18.0)]), Foe(2, 1), Hop(Frog, (-115.0, 5.0, 24.0)), Sprite(8), Mark("M15"), Hop(Moss, (-114.0, 0.0, 28.0)), Prop(2),
    ]),
    main("W-04", 1.7, (-114.0, 0.0, 28.0), &[
        Walk(&[(-114.0, -4.0, 28.0)]), Mark("M15"), Hop(Moss, (-117.0, -8.0, 31.5)), Hop(Moss, (-115.0, -12.0, 35.0)), Hop(Moss, (-111.0, -14.5, 38.5)),
        Walk(&[(-107.0, -17.0, 38.5)]), Mark("M03"), Hop(Pillar, (-104.0, -20.0, 42.7)), Mark("M09"), Hop(Leaf, (-99.0, -21.5, 44.0)), Hop(Leaf, (-94.0, -23.5, 44.0)),
        Hop(Leaf, (-89.0, -26.0, 44.0)), Mark("M12"), Mark("M08"), Hop(Cling, (-84.0, -37.0, 36.0)), Court(3.6), Mark("M20"),
        Sprite(9), Prop(2), Walk(&[(-87.0, -39.3, 36.0), (-92.0, -43.0, 33.0)]), Mark("P08"), Walk(&[(-97.0, -45.5, 30.0), (-99.5, -47.0, 30.0)]),
    ]),
    side("丁的上站", 1.7, (-84.0, -37.0, 36.0), &[Walk(&[(-78.0, -42.0, 36.0)]), Mark("M22丁")]),
    // The bed of the ravine: every leaf lets go above it
    back("秤谷溪床", 2.7, (-114.0, -3.0, 28.0), &[Walk(&[(-108.0, -9.0, 28.0), (-101.0, -19.0, 28.0), (-93.0, -23.5, 28.0), (-86.5, -29.0, 28.0), (-84.0, -34.0, 28.0)])]),
    // Into the mountain again, to the hall of the matriarch, and out of it a little higher up in the same wall
    main("W-05", 1.9, (-99.5, -47.0, 30.0), &[
        Prop(2), Walk(&[(-102.2, -48.4, 30.0), (-102.5, -50.8, 30.0)]), Hop(Mouth, (71.5, 153.0, 30.0)),
        Walk(&[(71.0, 150.0, 30.0), (68.5, 147.0, 30.0)]), Mark("M15"), Walk(&[(62.0, 142.0, 30.0)]), Court(7.5), Foe(3, 2), Guard, Mark("M08"), Mark("M11"),
        Walk(&[(58.5, 135.5, 30.0), (54.5, 130.0, 33.2)]), Mark("P08"), Walk(&[(50.0, 125.0, 36.0), (48.5, 122.5, 36.0)]), Court(2.2), Mark("M10"), Sprite(10),
        Walk(&[(48.5, 120.6, 36.0)]), Hop(Mouth, (-111.5, -50.4, 33.4)), Walk(&[(-111.2, -48.6, 33.4)]),
        Drop((-107.6, -46.2, 30.0)), Walk(&[(-102.4, -47.8, 30.0)]),
    ]),
    // ------------------------------------------------------------------ 西北翼
    main("N-01", 1.8, (-5.6, 35.6, 4.0), &[
        Walk(&[(-8.0, 31.0, 4.0)]), Mark("M15"), Hop(Moss, (-11.0, 27.5, 7.5)), Hop(Moss, (-14.0, 24.0, 11.0)), Hop(Moss, (-17.0, 20.0, 14.5)),
        Hop(Moss, (-20.0, 16.0, 18.0)), Court(3.0), Foe(2, 1), Walk(&[(-22.0, 11.5, 18.0)]), Mark("M01"), Hop(Falls, (-23.0, 8.0, 42.0)),
        Walk(&[(-27.0, 3.0, 42.0)]), Mark("M21石"), Walk(&[(-33.0, -2.0, 42.0)]), Walk(&[(-37.0, -7.0, 42.0)]), Mark("M20"),
        Walk(&[(-43.0, -11.0, 42.0)]), Mark("M17"), Hop(Wind, (-45.0, -15.5, 52.0)), Walk(&[(-38.0, -9.0, 52.0)]), Foe(1, 2), Mark("M16"), Sprite(11), Prop(2),
        Walk(&[(-34.0, -16.0, 52.0)]), Mark("P04"), Walk(&[(-41.0, -23.0, 52.0), (-48.0, -24.0, 52.0)]), Mark("P06"),
    ]),
    main("N-02", 1.6, (-48.0, -24.0, 52.0), &[
        Walk(&[(-53.0, -27.0, 52.0)]), Mark("M19"), Hop(Basket, (-57.0, -29.0, 68.0)), Court(2.2), Foe(4, 3), Hop(Bugs, (-57.0, -43.0, 76.0)), Court(3.0),
        Sprite(12), Lamp(4), Walk(&[(-53.0, -47.0, 76.0)]), Prop(2),
    ]),
    main("N-03", 2.0, (-53.0, -47.0, 76.0), &[
        Walk(&[(-49.0, -48.5, 76.0)]), Mark("M15"), Hop(Moss, (-45.5, -51.0, 79.5)), Hop(Moss, (-41.5, -53.5, 83.0)), Hop(Moss, (-37.5, -56.0, 86.5)),
        Walk(&[(-33.0, -59.0, 88.0), (-28.0, -61.0, 88.0)]), Court(7.0), Foe(2, 3), Foe(4, 2), Guard, Mark("M16"), Prop(2), Walk(&[(-22.0, -63.0, 88.0)]),
        Hop(Frog, (-17.0, -65.0, 91.0)), Hop(Frog, (-12.0, -67.5, 94.0)), Hop(Frog, (-7.0, -70.5, 96.0)),
    ]),
    main("N-04", 1.7, (-7.0, -70.5, 96.0), &[
        Walk(&[(1.0, -77.0, 96.0)]), Court(7.0), Mark("M16"), Mark("M21石"), Walk(&[(9.0, -82.0, 96.0)]), Mark("M18"), Sprite(13), Walk(&[(15.0, -84.0, 96.0)]),
        Mark("M22戊"),
    ]),
    side("#14★ 风絮六环", 1.7, (15.0, -84.0, 96.0), &[
        Walk(&[(21.0, -89.0, 93.0)]), Prop(2), Walk(&[(28.0, -92.0, 89.0)]), Mark("P07"), Walk(&[(34.0, -89.0, 86.0)]), Mark("M01"), Hop(Falls, (37.0, -86.0, 96.0)), Walk(&[(39.0, -81.0, 96.0)]),
        Mark("M07"), Hop(Flume, (44.0, -72.0, 93.0)), Mark("M21板"), Hop(Leaf, (48.0, -67.0, 94.0)), Mark("M09"), Hop(Leaf, (52.0, -63.0, 94.0)), Hop(Leaf, (56.0, -59.0, 94.0)),
        Hop(Leaf, (60.0, -55.0, 94.0)), Court(2.4), Sprite(14),
    ]),
    back("外侧雪脊", 2.6, (61.0, -54.0, 86.0), &[Walk(&[(54.0, -61.0, 86.0), (46.0, -69.0, 86.0), (44.0, -78.0, 86.0),
        // Round the falls, not through the rock behind them
        (44.5, -88.5, 86.0), (39.5, -94.0, 86.0), (35.4, -89.7, 86.0)])]),
    back("吊篮回风坡", 3.6, (-57.0, -36.0, 51.0), &[Walk(&[(-50.0, -31.5, 51.0)]), Hop(Moss, (-48.0, -25.0, 52.0))]),
    back("西北雪沟", 1.7, (-59.0, -44.0, 76.0), &[
        Drop((-65.0, -42.5, 72.6)), Drop((-68.5, -37.0, 69.2)), Drop((-69.5, -30.5, 65.8)), Drop((-68.0, -24.0, 62.4)), Drop((-63.5, -19.0, 59.0)),
        Drop((-57.0, -17.5, 55.6)), Drop((-51.0, -21.0, 52.0)), Walk(&[(-48.0, -24.0, 52.0)]),
    ]),
    // ------------------------------------------------------------------ 北门
    main("X-01", 2.1, (3.0, 34.2, 4.0), &[
        Walk(&[(4.0, 30.0, 4.0)]), Mark("M15"), Hop(Moss, (6.0, 26.0, 7.5)), Hop(Moss, (5.0, 22.0, 11.0)), Hop(Moss, (7.0, 18.0, 14.5)), Walk(&[(8.0, 13.0, 16.0)]),
        Mark("M20"), Prop(2), Walk(&[(6.0, 6.5, 16.0), (8.0, 1.0, 16.0)]), Mark("M17"), Sprite(15), Walk(&[(8.0, -1.0, 16.0)]),
        // Three warm draughts, 18 m of cloud
        Hop(Glide, (8.0, -21.0, 26.0)), Court(3.4),
    ]),
    back("云渊托流", 7.0, (8.0, -11.0, 9.0), &[Hop(Wind, (8.0, 0.0, 16.0))]),
    // ------------------------------------------------------------------ 走得回去的近路
    Stretch { name: "近路甲", role: Role::Shortcut(1), hw: 1.6, start: (125.0, 44.0, 26.0), steps: &[
        Walk(&[(113.0, 38.0, 24.0), (98.0, 33.0, 21.5), (82.0, 30.0, 19.0), (66.0, 28.0, 16.5), (50.0, 27.0, 14.0), (38.0, 29.0, 11.6), (31.0, 33.0, 10.5)]),
    ] },
    Stretch { name: "近路丙", role: Role::Shortcut(3), hw: 1.6, start: (-94.0, 33.0, 18.0), steps: &[
        Walk(&[(-90.0, 25.0, 15.0), (-78.0, 22.0, 10.0), (-64.0, 26.0, 5.0), (-53.0, 36.0, 0.0), (-49.5, 47.0, -4.6), (-48.0, 57.0, -6.0)]),
    ] },
];

/// A shortcut one rides: 乙 the dry bamboo, 丁 the leaf boat, 戊 the wind rope.
pub struct Ride {
    pub name: &'static str,
    pub way: &'static [P],
}

pub const RIDES: [Ride; 3] = [
    Ride { name: "近路乙", way: &[(99.0, -57.0, 76.0), (92.0, -30.0, 64.0), (94.0, 10.0, 50.0), (110.0, 32.0, 40.0), (138.0, 60.0, 27.0), (134.0, 84.0, 18.0), (125.0, 93.0, 16.0)] },
    Ride { name: "近路丁", way: &[(-78.0, -42.0, 36.0), (-68.0, -28.0, 32.0), (-64.0, 0.0, 24.0), (-69.0, 26.0, 14.0), (-85.0, 36.0, 9.0), (-90.0, 55.0, 4.5)] },
    Ride { name: "近路戊", way: &[(15.0, -84.0, 96.0), (20.0, -50.0, 78.0), (20.0, 0.0, 44.0), (10.0, 35.0, 14.0), (1.0, 50.5, 4.0)] },
];

/// Wet undersides he may hang from, `(from, to, half width)`.
pub const CEILINGS: [(P, P, f32); 4] = [
    ((-81.0, 122.0, -1.5), (-94.0, 121.6, -1.5), 2.0),
    ((-103.0, 119.9, -1.5), (-111.0, 120.6, -1.5), 1.6),
    // Over the ravine from the leaf that pours to right above the scale
    ((-87.05, -30.3, 41.4), (-84.0, -37.0, 41.4), 1.75),
    // In the deep hall
    ((67.0, 146.0, 35.5), (57.0, 138.0, 35.5), 4.5),
];

/// The brow of rock over that strip, and the arm by which it grows out of the wall in the east: `(from, to, half width)`. It bears
/// him, but it is no road, and the ground knows nothing of it.
pub const BROWS: [(P, P, f32); 2] = [((-86.8, -30.9, 42.5), (-84.0, -37.0, 42.5), 1.8), ((-84.0, -37.4, 42.5), (-74.4, -39.6, 41.9), 1.7)];

/// He lets go of the bowl here. So far round it the brow does not bear him: whoever makes for it comes down below it and not on it.
const LETS_GO: ((f32, f32), f32) = ((-88.57, -26.96), 3.3);

/// Still or slow water, `(from, to, half width, level)`.
const WATERS: &[(P, P, f32)] = &[
    ((0.0, 104.0, -1.78), (0.0, 104.0, -1.78), 5.2),
    ((0.0, 97.0, -1.78), (3.0, 90.0, -1.40), 1.3),
    ((17.5, 43.8, 0.2), (17.5, 43.8, 0.2), 2.2),
    // The brook that comes out of the cave, its river, and what gathers under its skylight
    ((-60.5, 62.0, -5.8), (-54.0, 59.0, -5.8), 1.0),
    ((-64.0, 59.6, -5.8), (-60.5, 62.0, -5.8), 0.9),
    ((-88.2, 112.0, -9.0), (-88.2, 137.5, -9.0), 1.7),
    ((-99.5, 121.2, -5.8), (-99.5, 121.2, -5.8), 1.9),
    ((-106.0, 27.0, 18.2), (-106.0, 27.0, 18.2), 5.0),
    ((-108.0, -9.0, 28.2), (-101.0, -19.0, 28.2), 1.2),
    ((-101.0, -19.0, 28.2), (-93.0, -23.5, 28.2), 1.2),
    ((-93.0, -23.5, 28.2), (-86.5, -29.0, 28.2), 1.2),
    ((62.0, 142.0, 30.2), (62.0, 142.0, 30.2), 5.0),
    ((-22.0, 11.5, 18.2), (-22.0, 11.5, 18.2), 1.5),
    ((134.0, -7.0, 34.2), (134.0, -7.0, 34.2), 1.5),
    ((34.0, -89.0, 86.2), (34.0, -89.0, 86.2), 1.5),
];

/// Part of the way from `a` to `b` nearest to `(x, z)`, and how far that is.
pub fn project(a: P, b: P, x: f32, z: f32) -> (f32, f32) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let u = (((x - a.0) * dx + (z - a.1) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
    (u, (x - a.0 - dx * u).hypot(z - a.1 - dz * u))
}

fn far(a: P, b: P) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// One straight piece of road or a round court (`a == b`), with nothing but air or another layer under it.
#[derive(Clone, Copy, Debug)]
pub struct DeckLayer {
    pub a: P,
    pub b: P,
    pub hw: f32,
    pub stretch: usize,
    /// `0` = always there, otherwise the bit of the unlock mask.
    pub unlock: u8,
    pub surface: SurfaceKind,
    /// Its number, if it moves: first the leaves that give under him, then the lifts, then the pans of the scales.
    pub mover: Option<usize>,
}

/// So many leaves hang in the gorge.
pub const LEAVES: usize = 11;

/// The raft of the lock, five pillars of water and the basket.
pub const LIFTS: usize = 7;

/// The pans of the scales he steps on.
pub const PANS: usize = 3;
pub const MOVERS: usize = LEAVES + LIFTS + PANS;

thread_local! {
    /// How far each leaf hangs down now. A lift that has risen hangs up, so to speak: its number is below 0.
    static SAG: std::cell::Cell<[f32; MOVERS]> = const { std::cell::Cell::new([0.0; MOVERS]) };
}

pub fn sag_leaf(leaf: usize, down: f32) {
    let mut all = SAG.get();
    all[leaf] = down;
    SAG.set(all);
}

pub fn leaf_sag(leaf: usize) -> f32 {
    SAG.get()[leaf]
}

impl DeckLayer {
    /// How much rock or wood lies under the feet.
    pub const THICK: f32 = 0.6;

    /// Its height and how far outside its edge `(x, z)` lies.
    pub fn at(&self, x: f32, z: f32) -> (f32, f32) {
        let (u, d) = project(self.a, self.b, x, z);
        (self.a.2 + (self.b.2 - self.a.2) * u, d - self.hw)
    }

    /// Whether it is a brow of rock and no road.
    pub fn is_brow(&self) -> bool {
        BROWS.iter().any(|b| b.0 == self.a && b.1 == self.b)
    }

    /// The same, but under the banks of a river in a cave there is rock and no way.
    pub fn way(&self, x: f32, z: f32) -> (f32, f32) {
        let (top, out) = self.at(x, z);
        (top, if top < -6.3 && caves::holds(x, z) { out.max(0.5 - caves::bank(x, z)) } else { out })
    }

    pub fn open(&self, unlocked: u8) -> bool {
        self.unlock == 0 || unlocked & (1 << self.unlock) != 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub how: How,
    pub from: P,
    pub to: P,
    pub stretch: usize,
    /// Its bit in the unlock mask, if it leaves a road behind.
    pub unlock: u8,
}

impl Link {
    /// How far to either side of its line Hero may drift.
    const HALF: f32 = 1.4;
}

/// Something that stands beside or on the road.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub what: Step,
    pub at: P,
    pub stretch: usize,
    /// Metres from the start of its stretch.
    pub s: f32,
}

pub struct Gorge {
    pub layers: Vec<DeckLayer>,
    pub links: Vec<Link>,
    /// Which of the links are lifts, in the order of their movers.
    pub lifts: Vec<usize>,
    pub stations: Vec<Station>,
    /// The end of each stretch and its length.
    pub ends: Vec<(P, f32)>,
}

pub fn gorge() -> &'static Gorge {
    static MAP: OnceLock<Gorge> = OnceLock::new();
    MAP.get_or_init(Gorge::build)
}

impl Gorge {
    fn build() -> Self {
        let mut map = Self { layers: Vec::new(), links: Vec::new(), lifts: Vec::new(), stations: Vec::new(), ends: Vec::new() };
        let (mut bits, mut leaves) = ([2, 4, 5].into_iter(), 0);
        for (stretch, plan) in STRETCHES.iter().enumerate() {
            let unlock = if let Role::Shortcut(bit) = plan.role { bit } else { 0 };
            let (mut here, mut s) = (plan.start, 0.0);
            let lay = |layers: &mut Vec<DeckLayer>, a: P, b: P, hw: f32| {
                let surface = match (a.2.max(b.2), plan.role) {
                    (_, Role::Shortcut(_)) => SurfaceKind::WoodBark,
                    (y, _) if y >= super::world_spec::BIOME_SNOW_START_Y => SurfaceKind::PackedSnow,
                    (y, _) if y < 0.0 => SurfaceKind::VelvetMoss,
                    _ => SurfaceKind::Stone,
                };
                layers.push(DeckLayer { a, b, hw, stretch, unlock, surface, mover: None });
            };
            // Something to stand on even if a mechanism comes first
            // but nothing that would hang over the river of a cave
            if plan.role != Role::Back || !caves::holds(here.0, here.1) {
                lay(&mut map.layers, here, here, plan.hw);
            }
            for (n, &step) in plan.steps.iter().enumerate() {
                match step {
                    Walk(nodes) => {
                        for &next in nodes {
                            lay(&mut map.layers, here, next, plan.hw);
                            s += far(here, next).hypot(next.2 - here.2);
                            here = next;
                        }
                    }
                    Court(r) => lay(&mut map.layers, here, here, r),
                    Hop(how, to) => {
                        // The shortcuts one walks have the bits 1 and 3.
                        let bit = if matches!(how, How::Bridge | How::Fern) { bits.next().expect("a bit is left") } else { 0 };
                        map.links.push(Link { how, from: here, to, stretch, unlock: bit });
                        if bit != 0 {
                            map.layers.push(DeckLayer { a: here, b: to, hw: 1.4, stretch, unlock: bit, surface: SurfaceKind::WoodBark, mover: None });
                        }
                        s += if how.is_door() { 0.0 } else { far(here, to).hypot(to.2 - here.2) };
                        // From the last leaf he hops onto rock.
                        let leaf = (how == How::Leaf || plan.name == "#5★ 瀑后五叶" && how == How::Moss) && !matches!(plan.steps.get(n + 1), Some(Court(_)));
                        lay(&mut map.layers, to, to, if leaf { 1.5 } else { 1.8 });
                        if leaf {
                            map.layers.last_mut().unwrap().mover = Some(leaves);
                            leaves += 1;
                        }
                        here = to;
                    }
                    Drop(to) => {
                        // The lower ledge reaches in under the upper one, so that he lands on it.
                        let t = 1.0 / far(here, to).max(1.0);
                        let under = (here.0 + (to.0 - here.0) * t, here.1 + (to.1 - here.1) * t, to.2);
                        lay(&mut map.layers, under, to, plan.hw);
                        s += far(here, to);
                        here = to;
                    }
                    _ => map.stations.push(Station { what: step, at: here, stretch, s }),
                }
            }
            map.ends.push((here, s));
        }
        for n in 0..map.links.len() {
            let l = map.links[n];
            let hw = match l.how {
                How::Vault => 1.25,
                How::Pillar => 1.15,
                How::Basket => 1.2,
                _ => continue,
            };
            map.layers.push(DeckLayer { a: l.from, b: l.from, hw, stretch: l.stretch, unlock: 0, surface: SurfaceKind::Stone, mover: Some(LEAVES + map.lifts.len()) });
            map.lifts.push(n);
        }
        for (k, &(x, z, y)) in SCALES.iter().enumerate() {
            let nearest = map.layers.iter().filter(|l| l.mover.is_none() && (l.at(x, z).0 - y).abs() < 0.5).min_by(|a, b| a.at(x, z).1.total_cmp(&b.at(x, z).1));
            let stretch = nearest.expect("a scale stands beside a road").stretch;
            let pan = (x, z, y + PAN_HIGH[k]);
            map.layers.push(DeckLayer { a: pan, b: pan, hw: 0.62, stretch, unlock: 0, surface: SurfaceKind::Stone, mover: Some(LEAVES + LIFTS + k) });
        }
        let stretch = STRETCHES.iter().position(|s| s.name == "W-04").expect("the ravine is there");
        map.layers.extend(BROWS.iter().map(|&(a, b, hw)| DeckLayer { a, b, hw, stretch, unlock: 0, surface: SurfaceKind::Stone, mover: None }));
        map
    }

    /// The ledge beside the road, or beside its landing, where the prop of that station stands: near by, but farther out
    /// than he can lean, and clear of every other road and every way through the air.
    pub fn verge(&self, station: usize) -> P {
        let (x, z, y) = self.stations[station].at;
        let free = |r: f32, k: usize| {
            let (s, c) = (((k * 7 + station * 5) % 24) as f32 * std::f32::consts::TAU / 24.0).sin_cos();
            let (x, z) = (x + c * r, z + s * r);
            (self.clearance(x, z, y + 0.5, 0xFF) > VERGE).then_some((x, z, y))
        };
        (10..100).flat_map(|r| (0..24).map(move |k| (r as f32 * 0.1, k))).find_map(|(r, k)| free(r, k)).expect("somewhere the road ends")
    }

    pub fn spawn(&self) -> (f32, f32, f32) {
        let (x, z, y) = STRETCHES[0].start;
        (x, z, y + 0.5)
    }

    /// The highest layer a body with its sole at `foot_y` can stand on. One that lies higher is a roof to it.
    pub fn support_below(&self, x: f32, z: f32, foot_y: f32, unlocked: u8) -> (f32, SurfaceKind) {
        let mut best: Option<(f32, f32, &DeckLayer)> = None;
        for layer in &self.layers {
            let (mut top, out) = layer.at(x, z);
            if let Some(mover) = layer.mover {
                top -= leaf_sag(mover);
            }
            let slips = || layer.is_brow() && (x - LETS_GO.0 .0).hypot(z - LETS_GO.0 .1) < LETS_GO.1;
            if out > EDGE || top > foot_y + STEP_UP || !layer.open(unlocked) || slips() {
                continue;
            }
            let away = out + layer.hw;
            let better = best.is_none_or(|(y, near, l)| {
                // Round a bend on a slope the nearer piece of the road counts, not the higher one.
                if l.stretch == layer.stretch && l.mover.or(layer.mover).is_none() && (y - top).abs() < 1.3 { away < near } else { top > y }
            });
            if better {
                best = Some((top, away, layer));
            }
        }
        best.map_or((ABYSS, SurfaceKind::Stone), |(y, _, l)| (y, l.surface))
    }

    /// The underside of the lowest layer over a body whose sole is at `sole`.
    pub fn roof_above(&self, x: f32, z: f32, sole: f32, unlocked: u8) -> f32 {
        let under = |l: &DeckLayer| {
            let (top, out) = l.at(x, z);
            // Anything lower is the next piece of the road he is on.
            (out <= 0.0 && top > sole + 2.0 && l.open(unlocked)).then_some(top - DeckLayer::THICK)
        };
        let roads = self.layers.iter().filter_map(under).fold(f32::INFINITY, f32::min);
        let wet = CEILINGS.iter().filter(|&&(a, b, half)| a.2 > sole + 0.5 && project(a, b, x, z).1 < half);
        wet.map(|c| c.0 .2).fold(roads, f32::min)
    }

    /// The leaf or the lift he stands on.
    pub fn mover_under(&self, x: f32, z: f32, y: f32) -> Option<usize> {
        self.layers.iter().find_map(|l| l.mover.filter(|&k| l.at(x, z).1 <= EDGE && (l.a.2 - leaf_sag(k) - y).abs() < 0.3))
    }

    /// Signed distance outside all roads that lie at the height of the sole or below it, and outside the way through the
    /// air along each link. A road overhead is no place to walk.
    pub fn clearance(&self, x: f32, z: f32, sole: f32, unlocked: u8) -> f32 {
        let roads = self.layers.iter().filter(|l| l.open(unlocked)).filter_map(|l| {
            let (top, out) = l.way(x, z);
            (top <= sole + STEP_UP).then_some(out)
        });
        // While he is on it, or falls back down it
        let below = |l: &Link| if matches!(l.how, How::Leaf | How::Cling) { -3.0 } else { 0.3 };
        let air = self.links.iter().filter(|l| !l.how.is_door() && sole > l.from.2.min(l.to.2) + below(l) && sole < l.from.2.max(l.to.2) + 5.0);
        roads.chain(air.map(|l| project(l.from, l.to, x, z).1 - Link::HALF)).fold(999.0, f32::min)
    }

    pub fn water_level(&self, x: f32, z: f32, sole: f32) -> Option<f32> {
        WATERS.iter().find_map(|&(a, b, half)| {
            let (u, d) = project(a, b, x, z);
            let level = a.2 + (b.2 - a.2) * u;
            (d < half && (sole - level).abs() < 1.5).then_some(level)
        })
    }

    pub fn waters(&self) -> &'static [(P, P, f32)] {
        WATERS
    }

    /// The whole map as JSON, for drawing plans of it.
    pub fn to_json(&self) -> String {
        let p = |p: P| format!("[{},{},{}]", p.0, p.1, p.2);
        let role = |r: Role| match r {
            Role::Main => "main".to_string(),
            Role::Side => "side".into(),
            Role::Back => "back".into(),
            Role::Shortcut(k) => format!("shortcut{k}"),
        };
        let what = |s: Step| match s {
            Mark(code) => code.to_string(),
            Prop(k) => format!("P0{k}"),
            Foe(k, n) => format!("C0{k}x{n}"),
            Guard => "guard".into(),
            Sprite(n) => format!("#{n}"),
            Lamp(n) => format!("L{n}"),
            _ => unreachable!("only what stands somewhere is a station"),
        };
        let list = |items: Vec<String>| format!("[{}]", items.join(",\n"));
        let stretches = STRETCHES.iter().zip(&self.ends).map(|(t, (end, length))| {
            format!(r#"{{"name":"{}","role":"{}","hw":{},"start":{},"end":{},"length":{length:.1}}}"#, t.name, role(t.role), t.hw, p(t.start), p(*end))
        });
        let layers = self.layers.iter().map(|l| format!(r#"{{"a":{},"b":{},"hw":{},"stretch":{},"unlock":{}}}"#, p(l.a), p(l.b), l.hw, l.stretch, l.unlock));
        let links = self.links.iter().map(|l| format!(r#"{{"how":"{:?}","from":{},"to":{},"stretch":{}}}"#, l.how, p(l.from), p(l.to), l.stretch));
        let stations = self.stations.iter().map(|t| format!(r#"{{"what":"{}","at":{},"stretch":{},"s":{:.1}}}"#, what(t.what), p(t.at), t.stretch, t.s));
        let rides = RIDES.iter().map(|r| format!(r#"{{"name":"{}","way":[{}]}}"#, r.name, r.way.iter().map(|&q| p(q)).collect::<Vec<_>>().join(",")));
        let ceilings = CEILINGS.iter().map(|&(a, b, hw)| format!(r#"{{"a":{},"b":{},"hw":{hw}}}"#, p(a), p(b)));
        let waters = WATERS.iter().map(|&(a, b, hw)| format!(r#"{{"a":{},"b":{},"hw":{hw}}}"#, p(a), p(b)));
        format!(
            "{{\"stretches\":{},\n\"layers\":{},\n\"links\":{},\n\"stations\":{},\n\"rides\":{},\n\"ceilings\":{},\n\"waters\":{}}}",
            list(stretches.collect()), list(layers.collect()), list(links.collect()), list(stations.collect()), list(rides.collect()), list(ceilings.collect()), list(waters.collect())
        )
    }
}
