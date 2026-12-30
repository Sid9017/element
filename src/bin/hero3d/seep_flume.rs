//! Mechanism C: as water Hero seeps through a crack no higher than a hand, and shoots down a split bamboo.
use super::world_spec_ch2::{gorge, How, Link, Step, P, STRETCHES};
use std::sync::OnceLock;

pub const TOP_SPEED: f32 = 11.5;
const PULL: f32 = 16.0;

/// Cracks right across the road, `(where, along the road, half its width)`.
pub fn slits() -> &'static [(P, (f32, f32), f32)] {
    static SLITS: OnceLock<Vec<(P, (f32, f32), f32)>> = OnceLock::new();
    SLITS.get_or_init(|| {
        let marks = gorge().stations.iter().filter(|s| matches!(s.what, Step::Mark("M06")));
        marks.map(|s| {
            let road = gorge().layers.iter().find(|l| l.stretch == s.stretch && l.b == s.at && l.a != l.b).expect("a road leads there");
            let (dx, dz) = (road.b.0 - road.a.0, road.b.1 - road.a.1);
            let d = dx.hypot(dz);
            (s.at, (dx / d, dz / d), STRETCHES[s.stretch].hw)
        }).collect()
    })
}

/// How far before (`< 0`) or behind the crack `(x, z)` lies, if it lies near it.
pub fn at_slit(slit: &(P, (f32, f32), f32), (x, z, y): P, reach: f32) -> Option<f32> {
    let (p, (ax, az), half) = *slit;
    let (dx, dz) = (x - p.0, z - p.1);
    let (deep, across) = (dx * ax + dz * az, (dz * ax - dx * az).abs());
    (deep.abs() < reach && across < half + 0.6 && (y - p.2).abs() < 2.0).then_some(deep)
}

pub struct Slide {
    pub link: usize,
    /// Metres from its upper end.
    pub gone: f32,
    pub speed: f32,
    pub across: f32,
}

impl Slide {
    /// He pushes into the upper end of a flume.
    pub fn begin((x, z, y): P, (mx, mz): (f32, f32)) -> Option<Self> {
        gorge().links.iter().enumerate().filter(|(_, l)| l.how == How::Flume).find_map(|(link, l)| {
            let (ax, az) = way(l);
            let near = (x - l.from.0).hypot(z - l.from.1) < 1.6 && (y - l.from.2).abs() < 0.8;
            (near && mx * ax + mz * az > 0.4).then_some(Self { link, gone: 0.0, speed: 3.5, across: 0.0 })
        })
    }

    pub fn length(&self) -> f32 {
        let l = &gorge().links[self.link];
        (l.to.0 - l.from.0).hypot(l.to.1 - l.from.1).hypot(l.to.2 - l.from.2)
    }

    pub fn place(&self) -> P {
        let l = &gorge().links[self.link];
        let (u, (ax, az)) = ((self.gone / self.length()).min(1.0), way(l));
        let mix = |a: f32, b: f32| a + (b - a) * u;
        (mix(l.from.0, l.to.0) - az * self.across, mix(l.from.1, l.to.1) + ax * self.across, mix(l.from.2, l.to.2) + 0.25 * self.across * self.across)
    }

    /// Where the water carries him if he does not steer.
    pub fn lean(&self) -> f32 {
        0.75 * super::world_spec::smooth(0.45, 0.75, self.gone / self.length())
    }

    /// Whether he comes out in the middle.
    pub fn is_aimed(&self) -> bool {
        self.across.abs() < 0.38
    }

    /// `true` when it spits him out.
    pub fn step(&mut self, dt: f32, (mx, mz): (f32, f32)) -> bool {
        let (ax, az) = way(&gorge().links[self.link]);
        self.speed = (self.speed + PULL * dt).min(TOP_SPEED);
        self.gone += self.speed * dt;
        // The hollow leads him back to its middle, but its last third leans to one side.
        let goal = (mz * ax - mx * az).clamp(-1.0, 1.0) * 0.8 + self.lean();
        self.across += (goal - self.across) * (1.0 - (-7.0 * dt).exp());
        self.gone >= self.length()
    }
}

pub fn way(l: &Link) -> (f32, f32) {
    let (dx, dz) = (l.to.0 - l.from.0, l.to.1 - l.from.1);
    let d = dx.hypot(dz).max(1e-3);
    (dx / d, dz / d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flume_shoots_him_out_in_two_seconds() {
        for l in gorge().links.iter().filter(|l| l.how == How::Flume) {
            let mut times = vec![];
            for fps in [30.0, 60.0] {
                let mut s = Slide::begin(l.from, way(l)).unwrap();
                let mut t = 0.0;
                while !s.step(1.0 / fps, (0.0, 0.0)) {
                    t += 1.0 / fps;
                }
                times.push(t);
                assert!(t < 2.2 && s.speed > 9.0, "{t} s, {} m/s", s.speed);
            }
            assert!((times[0] - times[1]).abs() < 0.06);
        }
    }

    #[test]
    fn whoever_does_not_steer_misses_the_wedge() {
        let l = gorge().links.iter().find(|l| l.how == How::Flume).unwrap();
        let (ax, az) = way(l);
        for (steer, hits) in [(0.0, false), (-1.0, true), (1.0, false)] {
            let mut s = Slide::begin(l.from, (ax, az)).unwrap();
            while !s.step(1.0 / 60.0, (-az * steer, ax * steer)) {}
            assert_eq!(s.is_aimed(), hits, "{steer}: {}", s.across);
        }
    }

    #[test]
    fn three_cracks_bar_the_road() {
        assert_eq!(slits().len(), 3);
    }
}
