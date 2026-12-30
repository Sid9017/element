//! Mechanism B: as water Hero clings to a wet ceiling. Left stays left; after a moment he may let go and keep his air
//! jump, or turn to ink and drop like a stone.
use super::world_spec_ch2::{gorge, leaf_sag, project, CEILINGS, LEAVES, P};

/// From his sole to the ceiling he hangs from.
pub const BODY: f32 = 0.74;
pub const PACE: f32 = 4.6;
pub const DASH: f32 = 6.8;
/// So long he cannot let go by accident.
const LOCK: f32 = 0.25;
/// How long the half-dry stone of the deep hall carries him.
pub const HALF_DRY: f32 = 4.5;
pub const SLAM: f32 = -6.5;

/// The first strip that is the underside of a leaf. Those before it are `CEILINGS`.
pub const UNDER_LEAVES: usize = CEILINGS.len();

/// Where the wet surface `strip` hangs now: `(from, to, half width)`.
pub fn surface(strip: usize) -> (P, P, f32) {
    if strip < UNDER_LEAVES {
        return CEILINGS[strip];
    }
    let leaf = strip - UNDER_LEAVES;
    let (x, z, y) = gorge().layers.iter().find(|l| l.mover == Some(leaf)).expect("so many leaves hang there").a;
    let p = (x, z, y - leaf_sag(leaf) - 0.1);
    (p, p, 1.45)
}

pub struct Cling {
    pub strip: usize,
    held: f32,
    pub left: f32,
}

pub enum End {
    Hanging,
    LetGo,
    Slam,
}

impl Cling {
    /// A body whose sole is at `y` touches something wet above it.
    pub fn begin((x, z, y): P, is_wet: impl Fn(usize) -> bool) -> Option<Self> {
        (0..UNDER_LEAVES + LEAVES).find_map(|strip| {
            let (a, b, half) = surface(strip);
            let (_, d) = project(a, b, x, z);
            // From a little higher up his foot finds the upper side of a leaf.
            let low = if strip < UNDER_LEAVES { 0.3 } else { 0.55 };
            let touches = d < half && y + BODY > a.2 - 0.35 && y < a.2 - low;
            (touches && is_wet(strip)).then_some(Self { strip, held: 0.0, left: if strip == 3 { HALF_DRY } else { f32::INFINITY } })
        })
    }

    pub fn height(&self) -> f32 {
        surface(self.strip).0 .2 - BODY
    }

    /// Moves him; the third value says how it goes on.
    pub fn step(&mut self, dt: f32, (x, z): (f32, f32), (mx, mz): (f32, f32), dash: bool, jump: bool, ink: bool) -> (f32, f32, End) {
        self.held += dt;
        self.left -= dt;
        let (a, b, half) = surface(self.strip);
        let pace = if dash { DASH } else { PACE } * dt / mx.hypot(mz).max(1.0);
        let (mut nx, mut nz) = (x + mx * pace, z + mz * pace);
        let (u, d) = project(a, b, nx, nz);
        if d > half {
            // Dry stone does not hold him: he stays on the wet.
            let (cx, cz) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            (nx, nz) = (cx + (nx - cx) * half / d, cz + (nz - cz) * half / d);
        }
        let end = match () {
            _ if ink => End::Slam,
            _ if self.left <= 0.0 || jump && self.held > LOCK => End::LetGo,
            _ => End::Hanging,
        };
        (nx, nz, end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_stays_left_and_the_edge_holds() {
        let (a, _, half) = CEILINGS[0];
        let mut c = Cling::begin((a.0, a.1, a.2 - BODY), |k| k == 0).expect("the south half is always wet");
        let (x, _, _) = c.step(0.1, (a.0, a.1), (-1.0, 0.0), false, false, false);
        assert!((x - a.0 + 0.46).abs() < 1e-3, "4.6 m a second to the left");
        let (mut x, mut z) = (a.0, a.1);
        for _ in 0..120 {
            (x, z, _) = c.step(1.0 / 60.0, (x, z), (0.0, 1.0), false, false, false);
        }
        assert!((z - a.1 - half).abs() < 0.3, "{x} {z}");
    }

    #[test]
    fn the_north_half_wants_water_first_and_nobody_lets_go_at_once() {
        let (a, _, _) = CEILINGS[1];
        let at = (a.0, a.1, a.2 - BODY);
        assert!(Cling::begin(at, |k| k != 1).is_none());
        let mut c = Cling::begin(at, |_| true).unwrap();
        assert!(matches!(c.step(0.1, (a.0, a.1), (0.0, 0.0), false, true, false).2, End::Hanging));
        c.step(0.2, (a.0, a.1), (0.0, 0.0), false, false, false);
        assert!(matches!(c.step(0.1, (a.0, a.1), (0.0, 0.0), false, true, false).2, End::LetGo));
    }
}
