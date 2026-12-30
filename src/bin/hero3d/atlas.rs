//! The painted map of the valley: where a place lies on the picture, and which lantern lies in which direction.
//! The picture is no plan. The hub fills the middle of it, the wings are drawn together, and the path up the east
//! mountain shows only its front. So the lanes are laid along the painted ones point by point.
use crate::scene::LANTERN_COUNT;

/// The points below are counted in pixels of a picture of this size.
const PICTURE: (f32, f32) = (1280.0, 720.0);

/// Where the badges of the lanterns sit on `assets/ui/ch1_fast_travel_map.png`, from `0` to `1`:
///   0 = Hub Sanctuary Pool, 1 = East Mid-Mountain Camp, 2 = East Snow Summit,
///   3 = West Root Citadel / Creek Source, 4 = NW Silvergrass High Ruins
pub const MAP_LANTERN_UV: [(f32, f32); LANTERN_COUNT] = [
    (0.435, 0.695),
    (0.742, 0.448),
    (0.806, 0.215),
    (0.175, 0.562),
    (0.172, 0.268),
];

/// The lanes of the hub, the west, the northwest and the north: `x` and `z` in the valley, then the point on the picture.
const LANES: &[&[[f32; 4]]] = &[
    // East, to the foot of the mountain
    &[[7.8, 4.6, 754.0, 559.0], [17.0, 9.6, 795.0, 560.0], [25.6, 3.8, 830.0, 552.0], [34.0, 0.0, 860.0, 550.0]],
    // North, up beside the waterfall
    &[[0.0, -13.5, 645.0, 442.0], [0.0, -20.0, 612.0, 398.0], [0.0, -30.0, 672.0, 312.0], [0.0, -40.0, 652.0, 266.0], [-4.8, -48.2, 636.0, 192.0], [-0.6, -55.2, 662.0, 112.0]],
    &[[0.0, -38.2, 654.0, 268.0], [6.2, -41.6, 690.0, 246.0], [13.5, -51.5, 712.0, 200.0]],
    // West: the bank, the lake with the reed island, the terraces up to the old lever
    &[
        [-7.8, 4.8, 546.0, 560.0], [-17.4, 12.4, 492.0, 552.0], [-29.0, 9.6, 446.0, 512.0], [-45.6, 16.8, 350.0, 500.0], [-64.6, 25.6, 292.0, 488.0],
        [-90.6, 28.4, 226.0, 482.0], [-108.6, 22.6, 200.0, 470.0], [-122.0, 23.0, 166.0, 484.0], [-138.8, 18.4, 128.0, 492.0], [-156.4, 19.8, 96.0, 482.0],
        // The roots, the hanging bridge, the ridge and the source
        [-157.8, 7.4, 92.0, 450.0], [-149.2, 0.6, 116.0, 432.0], [-148.0, -10.6, 134.0, 412.0], [-120.2, -21.6, 172.0, 388.0], [-133.6, -28.4, 178.0, 366.0],
        [-150.8, -45.0, 188.0, 350.0], [-166.4, -45.4, 200.0, 354.0], [-185.0, -39.0, 214.0, 384.0], [-199.8, -38.0, 222.0, 408.0], [-214.0, -42.0, 226.0, 430.0],
    ],
    &[[-64.6, 25.6, 292.0, 488.0], [-65.4, 40.0, 268.0, 524.0], [-72.0, 45.0, 244.0, 534.0]],
    &[[-138.8, 18.4, 128.0, 492.0], [-149.2, 0.6, 116.0, 432.0]],
    // The wheel, the bramble, and the way home behind it
    &[
        [-108.6, 22.6, 200.0, 470.0], [-118.0, 13.4, 206.0, 452.0], [-118.6, 1.4, 222.0, 440.0], [-117.4, -9.2, 246.0, 430.0], [-91.0, -10.2, 290.0, 418.0],
        [-64.6, -10.8, 346.0, 408.0], [-37.6, -0.8, 424.0, 440.0], [-32.6, -4.6, 446.0, 462.0], [-29.0, 9.6, 446.0, 512.0],
    ],
    // The run of the boulder
    &[[-166.4, -45.4, 200.0, 354.0], [-136.0, -17.2, 226.0, 398.0], [-127.0, -12.4, 236.0, 420.0]],
    // Northwest: over the little bridge, past the silvergrass and the stone bowl to the standing stones
    &[
        [-6.0, -10.4, 570.0, 462.0], [-17.4, -16.4, 505.0, 424.0], [-27.2, -23.6, 474.0, 390.0], [-36.6, -36.2, 432.0, 368.0], [-47.4, -30.8, 402.0, 350.0],
        [-59.6, -49.0, 368.0, 334.0], [-77.6, -60.2, 334.0, 318.0], [-90.8, -81.6, 308.0, 306.0], [-101.6, -104.2, 298.0, 286.0], [-117.0, -129.6, 330.0, 270.0],
        [-124.0, -140.0, 362.0, 240.0], [-121.8, -149.4, 318.0, 262.0], [-113.4, -163.6, 262.0, 250.0], [-121.6, -177.8, 246.0, 226.0], [-125.0, -184.8, 264.0, 204.0],
        [-114.0, -196.0, 278.0, 188.0], [-112.4, -208.4, 226.0, 216.0], [-98.0, -208.0, 200.0, 178.0],
    ],
    &[[-27.2, -23.6, 474.0, 390.0], [-41.0, -19.4, 438.0, 392.0], [-47.4, -30.8, 402.0, 350.0]],
    &[[-36.6, -36.2, 432.0, 368.0], [-44.2, -51.4, 396.0, 350.0], [-53.6, -55.8, 372.0, 334.0]],
    &[[-98.0, -208.0, 200.0, 178.0], [-91.8, -194.4, 250.0, 168.0], [-100.6, -178.6, 268.0, 196.0], [-108.8, -169.8, 256.0, 238.0]],
];

/// The path up the east mountain, turn by turn: how high it lies, then the point on the picture.
const ASCENT: &[[f32; 3]] = &[
    [0.5, 860.0, 550.0], [3.7, 960.0, 545.0], [7.1, 1026.0, 494.0], [10.5, 1106.0, 456.0], [13.6, 1142.0, 420.0], [17.1, 1080.0, 387.0], [20.4, 960.0, 371.0],
    [23.6, 880.0, 330.0], [27.0, 780.0, 292.0], [33.5, 858.0, 324.0], [39.7, 905.0, 338.0], [46.2, 916.0, 330.0], [53.4, 926.0, 322.0], [59.7, 950.0, 346.0],
    [65.6, 1060.0, 300.0], [69.0, 1082.0, 287.0], [73.2, 1020.0, 262.0], [79.5, 950.0, 249.0], [87.1, 1006.0, 226.0], [93.0, 1042.0, 212.0], [99.6, 1000.0, 190.0],
    [106.0, 950.0, 172.0], [112.8, 984.0, 160.0], [119.4, 1032.0, 178.0],
];
/// Whether `(x, z)` lies on the mountain and no longer on the lane that leads there.
fn climbing(x: f32, z: f32) -> bool {
    x > 36.0 || (x > 28.0 && z > 5.0)
}

/// The hub is drawn larger than the rest: its middle in the valley and on the picture, pixels per metre, how far it reaches.
const HUB: ([f32; 2], [f32; 2], [f32; 2], f32) = ([0.0, -4.5], [650.0, 500.0], [13.3, 6.4], 9.5);

fn between(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where the place `(x, z)`, whose ground lies `y` high, is found on the painted map, from `0` to `1`.
pub fn world_to_map_uv(x: f32, y: f32, z: f32) -> (f32, f32) {
    let (px, py) = if climbing(x, z) { on_the_mountain(y) } else { in_the_valley(x, z) };
    (px / PICTURE.0, py / PICTURE.1)
}

fn on_the_mountain(y: f32) -> (f32, f32) {
    let above = ASCENT.iter().position(|turn| turn[0] > y).unwrap_or(ASCENT.len() - 1).max(1);
    let ([low, x0, y0], [high, x1, y1]) = (ASCENT[above - 1], ASCENT[above]);
    let t = ((y - low) / (high - low)).clamp(0.0, 1.0);
    (between(x0, x1, t), between(y0, y1, t))
}

fn in_the_valley(x: f32, z: f32) -> (f32, f32) {
    let ([hx, hz], [px, py], [sx, sy], reach) = HUB;
    let (dx, dz) = (x - hx, z - hz);
    let mut nearest = ((dx.hypot(dz) - reach).max(0.0), (px + dx * sx, py + dz * sy));
    for step in LANES.iter().flat_map(|lane| lane.windows(2)) {
        let ([ax, az, ap, aq], [bx, bz, bp, bq]) = (step[0], step[1]);
        let (lx, lz) = (bx - ax, bz - az);
        let t = (((x - ax) * lx + (z - az) * lz) / (lx * lx + lz * lz)).clamp(0.0, 1.0);
        let away = (x - between(ax, bx, t)).hypot(z - between(az, bz, t));
        if away < nearest.0 {
            nearest = (away, (between(ap, bp, t), between(aq, bq, t)));
        }
    }
    nearest.1
}

/// The lit lantern that lies in the direction `(dx, dy)` on the picture, seen from the lantern `from`.
pub fn lantern_towards(from: usize, way: (f32, f32), lit: &[bool; LANTERN_COUNT]) -> Option<usize> {
    towards(from, way, &MAP_LANTERN_UV.map(|(u, v)| (u * PICTURE.0, v * PICTURE.1)), lit)
}

/// Of the places on a map that are `open`, the next one in the direction `(dx, dy)` from the place `from`.
pub fn towards<const N: usize>(from: usize, (dx, dy): (f32, f32), places: &[(f32, f32); N], open: &[bool; N]) -> Option<usize> {
    let (x0, y0) = places[from];
    let far = |i: usize| {
        let (x, y) = places[i];
        let along = (x - x0) * dx + (y - y0) * dy;
        let aside = ((x - x0) * dy - (y - y0) * dx).abs();
        (along > 0.0 && aside <= along * 2.4).then_some(along + 2.0 * aside)
    };
    let others = (0..N).filter(|&i| i != from && open[i]);
    others.filter_map(|i| Some((far(i)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_spec::world_spec;

    /// The distance of two points on the picture, in its pixels.
    fn apart(a: (f32, f32), b: (f32, f32)) -> f32 {
        ((a.0 - b.0) * PICTURE.0).hypot((a.1 - b.1) * PICTURE.1)
    }

    #[test]
    fn hero_is_shown_beside_the_lantern_he_stands_at() {
        for (i, lantern) in world_spec().lanterns.iter().enumerate() {
            let there = world_to_map_uv(lantern.x, lantern.y, lantern.z);
            let off = apart(there, MAP_LANTERN_UV[i]);
            assert!(off < 60.0, "lantern {i}: {off:.0} pixels away from its badge");
            let nearest = (0..LANTERN_COUNT).min_by(|&a, &b| apart(there, MAP_LANTERN_UV[a]).total_cmp(&apart(there, MAP_LANTERN_UV[b])));
            assert_eq!(nearest, Some(i));
        }
    }

    #[test]
    fn hero_moves_over_the_picture_without_leaps() {
        let mut worst = (0.0, 0.0, 0.0);
        for trail in world_spec().trails.iter().filter(|t| t.length_2d() > 0.1) {
            let steps = trail.length_2d().ceil() as usize;
            let at = |k: usize| {
                let t = k as f32 / steps as f32;
                let (x, z, y) = (between(trail.ax, trail.bx, t), between(trail.az, trail.bz, t), between(trail.ay, trail.by, t));
                (x, z, world_to_map_uv(x, y, z))
            };
            for k in 1..=steps {
                let ((_, _, before), (x, z, now)) = (at(k - 1), at(k));
                assert!((0.05..0.95).contains(&now.0) && (0.10..0.90).contains(&now.1), "off the paper at {x:.0},{z:.0}");
                if apart(before, now) > worst.0 {
                    worst = (apart(before, now), x, z);
                }
            }
        }
        assert!(worst.0 < 45.0, "a step of a metre moves him {:.0} pixels at {:.0},{:.0}", worst.0, worst.1, worst.2);
    }

    #[test]
    fn every_lit_lantern_can_be_reached_with_the_pad() {
        for mask in 1..1_u32 << LANTERN_COUNT {
            let lit: [bool; LANTERN_COUNT] = std::array::from_fn(|i| mask >> i & 1 == 1);
            for start in (0..LANTERN_COUNT).filter(|&i| lit[i]) {
                let (mut seen, mut open) = (vec![start], vec![start]);
                while let Some(from) = open.pop() {
                    for way in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                        if let Some(to) = lantern_towards(from, way, &lit) {
                            assert!(lit[to] && to != from);
                            if !seen.contains(&to) {
                                seen.push(to);
                                open.push(to);
                            }
                        }
                    }
                }
                assert_eq!(seen.len() as u32, mask.count_ones(), "lit {mask:05b}, from {start}");
            }
        }
        // From the hub each wing lies where it is painted.
        let all = [true; LANTERN_COUNT];
        assert_eq!(lantern_towards(0, (1.0, 0.0), &all), Some(1));
        assert_eq!(lantern_towards(0, (-1.0, 0.0), &all), Some(3));
        assert_eq!(lantern_towards(1, (0.0, -1.0), &all), Some(2));
        assert_eq!(lantern_towards(3, (0.0, -1.0), &all), Some(4));
        assert_eq!(lantern_towards(0, (0.0, 1.0), &all), None);
    }
}
