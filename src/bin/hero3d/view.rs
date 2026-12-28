//! Where the camera stands.
//!
//! It looks from one fixed direction and keeps its distance. Only on the lanes behind the east mountain, where the
//! slope rises into its usual place, does it draw back along the line of sight until all of the mountain lies before
//! it. The picture keeps its scale on the way and merely flattens. What then stands between the camera and Hero
//! turns to mist (`veil.glsl`), and it has done so before the camera sets out.
use super::{
    gouache::Veil,
    scene::{rough_terrain, smooth},
    world_spec::MOUNTAIN_AXIS,
};
use raylib_sys::{self as rl, Camera3D, CameraProjection, Vector3 as V};

// Lower pitch (~36.7° downward), wider 22° perspective FOV for crisp depth,
// and an ~18° horizontal oblique tilt looking from SE toward NW.
pub const CAM_DIR_X: f32 = 4.4;
pub const CAM_DIR_Y: f32 = 10.6;
pub const CAM_DIR_Z: f32 = 13.5;
const FOVY: f32 = 22.0;

/// The camera keeps at least so far above the ground.
const ROOM: f32 = 3.2;
/// The height and the slope of a cone that covers the whole mountain, and the height of its foothills.
const CONE: (f32, f32) = (151.5, 1.2);
const FOOTHILLS: f32 = 30.0;

pub struct View {
    target: V,
    /// From the target to the camera.
    dir: V,
    /// How much of the world the picture shows from top to bottom at the target, in metres.
    pub height: f32,
    /// The usual distance.
    usual: f32,
}

impl View {
    #[cfg(test)]
    pub fn of(target: [f32; 3], zoom: f32, aspect: f32) -> Self {
        Self::of_tilted(target, zoom, 0.0, aspect)
    }

    /// Camera view with optional `tilt` (`0.0` = fixed gameplay angle, `1.0` = intimate low-angle close-up
    /// used during the Water Spirit Mother blessing ritual).
    pub fn of_tilted(target: [f32; 3], zoom: f32, tilt: f32, aspect: f32) -> Self {
        let [x, y, z] = target;
        let u = smooth(0.0, 1.0, tilt);
        let dir = V::new(
            CAM_DIR_X + (2.3 - CAM_DIR_X) * u,
            CAM_DIR_Y + (4.8 - CAM_DIR_Y) * u,
            CAM_DIR_Z + (13.9 - CAM_DIR_Z) * u,
        )
        .normalize();
        let height = (7.9 - zoom * 4.4) * (1.15 / aspect).clamp(1., 2.);
        Self {
            target: V::new(x, y, z),
            dir,
            height,
            usual: height * 0.5 / (FOVY.to_radians() * 0.5).tan(),
        }
    }

    pub fn usual_place(&self) -> V {
        self.target + self.dir * self.usual
    }

    /// Where the middle of the picture meets the height `y`.
    pub fn middle_at(&self, y: f32) -> (f32, f32) {
        let down = (self.target.y - y) / self.dir.y;
        (self.target.x - self.dir.x * down, self.target.z - self.dir.z * down)
    }

    /// How far the usual place lies above the highest ground within `around` of it.
    fn room(&self, around: f32) -> f32 {
        let p = self.usual_place();
        let spots = [(0.0, 0.0), (-around, 0.0), (around, 0.0), (0.0, -around), (0.0, around)];
        p.y - spots.map(|(x, z)| rough_terrain(p.x + x, p.z + z)).into_iter().fold(f32::MIN, f32::max)
    }

    /// The distance from which nothing of the mountain lies behind the camera.
    fn beyond(&self) -> f32 {
        let (V { x, y, z }, d) = (self.target, self.dir);
        let (x, z) = (x - MOUNTAIN_AXIS.0, z - MOUNTAIN_AXIS.1);
        let steep = CONE.1 * CONE.1;
        // Where the line of sight leaves the cone for good: the greater root of a s^2 + 2 b s + c.
        let tip = CONE.0 + ROOM - y;
        let a = steep * (d.x * d.x + d.z * d.z) - d.y * d.y;
        let b = steep * (x * d.x + z * d.z) + tip * d.y;
        let c = steep * (x * x + z * z) - tip * tip;
        let cone = ((b * b - a * c).max(0.0).sqrt() - b) / a;
        cone.max((FOOTHILLS + ROOM - y) / d.y).max(self.usual)
    }

    /// What the veil shall do now. `hidden` is what it shall do for Hero, seen from the usual place.
    pub fn veil(&self, hidden: Veil, now: Veil) -> Veil {
        let away = now.back > 0.0;
        let blocked = self.room(1.6) < ROOM;
        // It opens before the slope is reached, and the camera returns only when that lies well behind.
        let near = blocked || self.room(3.2) < ROOM + 1.0;
        if !near && !away {
            return hidden;
        }
        let back = blocked || near && away;
        Veil { strength: 1.0, land: 1.0, wide: 1.0, back: if back { 1.0 } else { 0.0 }, ..hidden }
    }

    /// The camera, `back` of the way from its usual place to the one beyond the mountain.
    pub fn camera(&self, back: f32) -> Camera3D {
        // The perspective goes with the inverse of the distance: that is what changes evenly.
        let (near, far) = (1.0 / self.usual, 1.0 / self.beyond());
        let distance = if back > 0.0 { 1.0 / (near + (far - near) * smooth(0.0, 1.0, back)) } else { self.usual };
        Camera3D {
            position: self.target + self.dir * distance,
            target: self.target,
            up: V::new(0., 1., 0.),
            fovy: (2.0 * (self.height * 0.5 / distance).atan()).to_degrees(),
            projection: CameraProjection::CAMERA_PERSPECTIVE as i32,
        }
    }
}

/// How much farther than usual the camera stands from its target.
pub fn drawn_back(cam: &Camera3D) -> f32 {
    let distance = (cam.position - cam.target).length();
    distance * (1.0 - (cam.fovy.to_radians() * 0.5).tan() / (FOVY.to_radians() * 0.5).tan())
}

/// Whatever stands before the usual place of the camera stays out of the picture, however far the camera draws back.
/// So it sees the same on the whole way, also when it comes out of the mountain on the other side.
pub fn set_clip_planes(cam: &Camera3D) {
    let back = drawn_back(cam).max(0.0) as f64;
    unsafe { rl::rlSetClipPlanes(1.0 + back, 620.0 + back) };
}

/// The camera at rest, and how much of the world its picture shows from top to bottom.
#[cfg(test)]
pub fn camera(target: [f32; 3], zoom: f32, aspect: f32) -> (Camera3D, f32) {
    let view = View::of(target, zoom, aspect);
    let mut veil = Veil::default();
    veil.follow(view.veil(veil, veil), 1.0);
    (view.camera(veil.back), view.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gouache::terrain_occludes_hero, scene::terrain, world_spec::world_spec};

    #[test]
    fn the_cone_covers_the_mountain() {
        for (i, j) in (-145..=145).flat_map(|i| (-145..=145).map(move |j| (i as f32, j as f32))) {
            let away = i.hypot(j);
            let y = rough_terrain(MOUNTAIN_AXIS.0 + i, MOUNTAIN_AXIS.1 + j);
            assert!(away >= 145.0 || y < (CONE.0 - CONE.1 * away).max(FOOTHILLS), "{y} m high at ({:.1}, {:.1}), {away} m from the axis", MOUNTAIN_AXIS.0 + i, MOUNTAIN_AXIS.1 + j);
        }
    }

    #[test]
    fn hero_keeps_his_size_while_the_camera_draws_back() {
        let view = View::of([150.0, terrain(150.0, -88.0) + 0.36, -88.0], 0.12, 1.6);
        let mut last = view.usual;
        for back in (0..=20).map(|k| k as f32 / 20.0) {
            let cam = view.camera(back);
            let (sight, distance) = (cam.position - cam.target, (cam.position - cam.target).length());
            assert!((sight * (1.0 / distance) - view.dir).length() < 1e-3, "It keeps to its line of sight");
            assert!((2.0 * distance * (cam.fovy.to_radians() * 0.5).tan() - view.height).abs() < 0.01);
            assert!((drawn_back(&cam) - (distance - view.usual)).abs() < 0.05);
            assert!(distance >= last - 0.01, "It goes back all the way");
            last = distance;
        }
        assert!(last > 4.0 * view.usual, "Behind the mountain it is far to the other side: {last} m");
    }

    /// Along every lane of the mountain, up and down: the slope before the camera is mist when the camera sets out
    /// through it, and the camera goes back and forth seldom.
    #[test]
    fn the_mountain_turns_to_mist_before_the_camera_reaches_it() {
        let lanes = world_spec().trails.iter().filter(|t| t.walkable && t.mountain_layer > 0);
        let mut spots: Vec<(f32, f32)> = lanes
            .flat_map(|t| {
                let steps = (t.length_2d() / 0.085).ceil();
                (0..steps as usize).map(move |i| i as f32 / steps).map(|f| (t.ax + (t.bx - t.ax) * f, t.az + (t.bz - t.az) * f))
            })
            .collect();
        for _ in 0..2 {
            let (mut veil, mut height, mut last) = (Veil::default(), 0.0, (f32::MAX, 0.0));
            let (mut trips, mut early) = (0, 0);
            for &(x, z) in &spots {
                let ground = terrain(x, z);
                let jumped = (x - last.0).hypot(z - last.1) > 1.0;
                height = if jumped { ground } else { height + (ground - height) * 0.1 };
                let view = View::of([x, height + 0.7, z], 0.12, 1.6);
                let behind = terrain_occludes_hero(V::new(x, ground + 0.36, z), view.usual_place());
                let hidden = if behind { Veil { strength: 1.0, land: 1.0, wide: 1.0, ground, back: 0.0 } } else { Veil { ground, ..Default::default() } };
                let was = veil.back;
                veil.follow(view.veil(hidden, veil), if jumped { 1.0 } else { 0.1535 });
                trips += (was == 0.0 && veil.back > 0.0) as usize;
                early += (view.room(1.6) < ROOM && veil.wide < 0.9) as usize;
                last = (x, z);
            }
            assert!((2..40).contains(&trips), "The camera drew back {trips} times");
            assert!(early < 6, "For {early} frames the camera stood in a slope that was still there");
            spots.reverse();
        }
    }
}
