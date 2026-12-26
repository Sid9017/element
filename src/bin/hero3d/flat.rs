//! Balls, eggs, pills and pegs in one flat colour: creatures and puzzle pieces until their models arrive.
//! Nothing shades them, so a ball is no more than the dome the camera sees of it: a tenth of the triangles.
//! Whatever is out of the picture is left out.
use super::{gpu::Frustum, quality};
use raylib_sys::{self as rl, Color, Vector3 as V};
use std::{cell::RefCell, f32::consts::TAU};

thread_local! {
    /// Where the camera stands and what it sees.
    static SIGHT: RefCell<Option<(V, Frustum)>> = const { RefCell::new(None) };
}

/// Call this whenever a 3D camera takes over.
pub fn look_from(eye: V) {
    SIGHT.set(Some((eye, Frustum::current())));
}

/// Where the camera stands, if anything within `radius` of `at` may be in the picture.
fn seen_from(at: V, radius: f32) -> Option<V> {
    SIGHT.with_borrow(|sight| sight.as_ref().filter(|(_, view)| view.holds_ball(at, radius)).map(|s| s.0))
}

pub fn ball(at: V, radius: f32, color: Color) {
    dome(at, radius, radius, 0.0, color);
}

/// A ball `wide` metres across to either side and `tall` up and down.
pub fn egg(at: V, wide: f32, tall: f32, color: Color) {
    dome(at, wide, tall, 0.0, color);
}

/// An upright pill: the two halves of an egg, `reach` above and below its middle, and all between them.
pub fn pill(at: V, wide: f32, tall: f32, reach: f32, color: Color) {
    dome(at, wide, tall, reach, color);
}

/// Rings and sides of a dome that wide.
fn detail(radius: f32) -> (usize, usize) {
    if quality::lite() {
        (1, (8.0 + radius * 8.0).min(16.0) as usize)
    } else {
        (3, (12.0 + radius * 12.0).min(28.0) as usize)
    }
}

/// The points of a dome that faces `eye`: its top, then ring after ring outwards.
fn dome_points(at: V, eye: V, wide: f32, tall: f32, reach: f32, (rings, sides): (usize, usize)) -> impl Iterator<Item = V> {
    let axis = (eye - at).normalize();
    let level = axis.x.hypot(axis.z).max(1e-4); // cosine of the angle at which the camera looks down
    let right = V::new(axis.z / level, 0.0, -axis.x / level);
    let up = axis.cross(right);
    // An egg seen at an angle is an oval, too.
    let high = (tall * level).hypot(wide * axis.y);
    let deep = (tall * axis.y).hypot(wide * level);
    let (sin, cos) = (TAU / sides as f32).sin_cos();
    let top = std::iter::once(at + axis * deep);
    top.chain((1..=rings).flat_map(move |ring| {
        let (out, over) = (ring as f32 / rings as f32 * TAU * 0.25).sin_cos();
        let mut turn = (1.0_f32, 0.0_f32);
        (0..sides).map(move |_| {
            let (c, s) = turn;
            turn = (c * cos - s * sin, s * cos + c * sin);
            let straight = if s >= 0.0 { reach } else { -reach } * level;
            at + right * (c * out * wide) + up * (s * out * high + straight * out) + axis * (over * deep)
        })
    }))
}

fn dome(at: V, wide: f32, tall: f32, reach: f32, color: Color) {
    let Some(eye) = seen_from(at, wide.max(tall) + reach) else { return };
    let (rings, sides) = detail(wide);
    let mut points = [V::new(0.0, 0.0, 0.0); 1 + 3 * 28];
    for (slot, p) in points.iter_mut().zip(dome_points(at, eye, wide, tall, reach, (rings, sides))) {
        *slot = p;
    }
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        rl::rlColor4ub(color.r, color.g, color.b, color.a);
        let corner = |k: usize| rl::rlVertex3f(points[k].x, points[k].y, points[k].z);
        for i in 0..sides {
            let j = (i + 1) % sides;
            [0, 1 + i, 1 + j].into_iter().for_each(corner);
            for ring in 1..rings {
                let (a, b) = (1 + (ring - 1) * sides, 1 + ring * sides);
                [a + i, b + i, b + j, a + i, b + j, a + j].into_iter().for_each(corner);
            }
        }
        rl::rlEnd();
    }
}

/// A flat drop lying on its side: a circle `wide` metres in radius round `at`, drawn out to a point `long` metres away
/// in the direction `tip`.
pub fn teardrop(at: V, tip: (f32, f32), long: f32, wide: f32, color: Color) {
    if seen_from(at, long.max(wide)).is_none() {
        return;
    }
    let sides = if quality::lite() { 8 } else { 16 };
    // The straight flanks meet the circle where they touch it.
    let open = (wide / long.max(wide * 1.01)).acos();
    let point = |a: f32| {
        let (s, c) = a.sin_cos();
        at + V::new((tip.0 * c - tip.1 * s) * wide, 0.0, (tip.1 * c + tip.0 * s) * wide)
    };
    let end = at + V::new(tip.0 * long, 0.0, tip.1 * long);
    let mut last = end;
    unsafe {
        rl::rlBegin(rl::RL_TRIANGLES as i32);
        rl::rlColor4ub(color.r, color.g, color.b, color.a);
        for k in 0..=sides + 1 {
            let next = if k > sides { end } else { point(open + (TAU - 2.0 * open) * k as f32 / sides as f32) };
            // Against the clock as seen from above
            for p in [at, next, last] {
                rl::rlVertex3f(p.x, p.y, p.z);
            }
            last = next;
        }
        rl::rlEnd();
    }
}

/// A round peg between two points, as thick there as `from_radius` and `to_radius` say.
pub fn peg(from: V, to: V, from_radius: f32, to_radius: f32, sides: i32, color: Color) {
    let half = (to - from) * 0.5;
    if seen_from(from + half, half.length() + from_radius.max(to_radius)).is_some() {
        let sides = if quality::lite() { sides.min(8) } else { sides };
        unsafe { rl::DrawCylinderEx(from, to, from_radius, to_radius, sides, color) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the points of a dome lie off the line of sight through its middle.
    fn spread(at: V, eye: V, points: &[V]) -> (f32, f32) {
        let axis = (eye - at).normalize();
        let right = V::new(axis.z, 0.0, -axis.x).normalize();
        let up = axis.cross(right);
        points.iter().fold((0.0, 0.0), |(w, h), &p| ((p - at).dot(right).abs().max(w), (p - at).dot(up).abs().max(h)))
    }

    #[test]
    fn a_dome_covers_what_the_whole_ball_would() {
        let (at, eye) = (V::new(3.0, 1.0, -2.0), V::new(7.4, 11.6, 11.5));
        let points: Vec<V> = dome_points(at, eye, 0.5, 0.5, 0.0, (3, 16)).collect();
        assert_eq!(points.len(), 1 + 3 * 16);
        assert!(points.iter().all(|&p| ((p - at).length() - 0.5).abs() < 1e-4), "every point lies on the ball");
        let (wide, high) = spread(at, eye, &points);
        assert!((wide - 0.5).abs() < 1e-3 && (high - 0.5).abs() < 1e-3, "{wide} x {high}");
        let front = (eye - at).normalize();
        assert!(points.iter().all(|&p| (p - at).dot(front) > -1e-4), "it is the half that faces the camera");
        // Counted against the clock, as the camera sees it: soft puffs hide the faces that look away.
        let [a, b, c] = [points[0], points[1], points[2]];
        assert!((b - a).cross(c - a).dot(front) > 0.0);
    }

    #[test]
    fn eggs_and_pills_keep_their_shape() {
        // Seen level, an egg is as high as it is tall; from straight above it is round.
        let at = V::new(0.0, 0.0, 0.0);
        let level: Vec<V> = dome_points(at, V::new(0.0, 0.0, 9.0), 0.4, 0.2, 0.0, (3, 24)).collect();
        let above: Vec<V> = dome_points(at, V::new(0.0, 9.0, 0.001), 0.4, 0.2, 0.0, (3, 24)).collect();
        let (wide, high) = spread(at, V::new(0.0, 0.0, 9.0), &level);
        assert!((wide - 0.4).abs() < 1e-3 && (high - 0.2).abs() < 1e-3, "{wide} x {high}");
        assert!(above.iter().all(|p| p.x.hypot(p.z) < 0.4001) && above.iter().any(|p| p.z.abs() > 0.399));
        let pill: Vec<V> = dome_points(at, V::new(0.0, 0.0, 9.0), 0.1, 0.1, 0.085, (3, 24)).collect();
        let (wide, high) = spread(at, V::new(0.0, 0.0, 9.0), &pill);
        assert!((wide - 0.1).abs() < 1e-3 && (high - 0.185).abs() < 1e-3, "{wide} x {high}");
    }
}
