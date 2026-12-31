//! Mechanism E: wherever Hero goes as water he leaves it wet. Dry moss swells and springs, a curled fern unrolls into a
//! bridge. Boards, frogs and the crowns of the dandelion bugs spring without water.
use super::world_spec_ch2::{gorge, How, P};
use std::sync::OnceLock;

/// So long a pad keeps its water.
pub const SOAKED: f32 = 12.0;
/// So long his footprints shine.
pub const TRAIL: f32 = 6.0;
/// The fern drinks so long before it stirs, and unrolls so long after the first drop.
pub const DRINK: f32 = 0.3;
pub const UNROLL: f32 = 1.4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Moss,
    Frog,
    /// Throws him forwards, too.
    Board,
}

pub struct Pad {
    pub at: P,
    pub kind: Kind,
    /// Metres per second straight up.
    pub spring: f32,
    /// Where it sends him, if it stands at the foot of a way up.
    pub to: Option<P>,
}

/// Reach of a pad round its middle.
pub const PAD: f32 = 1.25;

pub fn pads() -> &'static [Pad] {
    static PADS: OnceLock<Vec<Pad>> = OnceLock::new();
    PADS.get_or_init(|| {
        let mut all: Vec<Pad> = gorge().links.iter().filter_map(|l| {
            let up = l.to.2 - l.from.2;
            let (kind, spring) = match l.how {
                How::Moss => (Kind::Moss, if up > 3.6 { 12.6 } else { 11.2 }),
                How::Frog => (Kind::Frog, (38.0 * (up + 0.9)).sqrt()),
                How::Bugs => (Kind::Board, 11.2),
                _ => return None,
            };
            Some(Pad { at: l.from, kind, spring, to: Some(l.to) })
        }).collect();
        // Under the two wet halves of the cave, and in the deep hall
        for (at, spring) in [((-81.5, 122.0, -6.0), 12.6), ((-103.5, 119.9, -6.0), 12.6), ((67.0, 146.0, 30.0), 14.4)] {
            all.push(Pad { at, kind: Kind::Moss, spring, to: None });
        }
        // The board at the mouth of the flume over the snow
        all.push(Pad { at: (44.0, -72.0, 93.0), kind: Kind::Board, spring: 11.2, to: Some((48.0, -67.0, 94.0)) });
        all
    })
}

/// The crowns of the bugs over the two chasms, in the order he meets them.
pub fn crowns() -> &'static [(usize, P)] {
    static CROWNS: OnceLock<Vec<(usize, P)>> = OnceLock::new();
    CROWNS.get_or_init(|| {
        let ways = gorge().links.iter().enumerate().filter(|(_, l)| l.how == How::Bugs);
        ways.flat_map(|(k, l)| [0.25, 0.5, 0.75].map(|u| (k, (l.from.0 + (l.to.0 - l.from.0) * u, l.from.1 + (l.to.1 - l.from.1) * u, l.from.2 + (l.to.2 - l.from.2) * u)))).collect()
    })
}

/// A crown lifts him over the next one, 3 m on and 2 m up.
pub use super::wpe::CROWN_SPRING;

pub struct Moisture {
    /// Seconds of water left in each pad.
    pub wet: Vec<f32>,
    /// Seconds since each pad was last pressed down.
    pub pressed: Vec<f32>,
    pub crowns: Vec<f32>,
    /// By link: how long the fern there has had water.
    pub fern: Vec<f32>,
    pub trail: Vec<(P, f32)>,
}

impl Moisture {
    pub fn new() -> Self {
        Self { wet: vec![0.0; pads().len()], pressed: vec![9.0; pads().len()], crowns: vec![9.0; crowns().len()], fern: vec![0.0; gorge().links.len()], trail: vec![] }
    }

    /// `soaking`: he is water and stands there.
    pub fn step(&mut self, dt: f32, here: P, soaking: bool) {
        for t in &mut self.wet {
            *t = (*t - dt).max(0.0);
        }
        for t in self.pressed.iter_mut().chain(&mut self.crowns) {
            *t += dt;
        }
        for (_, t) in &mut self.trail {
            *t -= dt;
        }
        self.trail.retain(|t| t.1 > 0.0);
        for (link, t) in self.fern.iter_mut().enumerate() {
            let l = &gorge().links[link];
            if l.how == How::Fern && (*t > DRINK || soaking && near(here, l.from, 1.8)) {
                *t = (*t + dt).min(UNROLL);
            }
        }
        if soaking {
            self.wet_round(here);
            if self.trail.last().is_none_or(|(p, _)| (p.0 - here.0).hypot(p.1 - here.1) > 0.45) {
                self.trail.push((here, TRAIL));
            }
        }
    }

    /// The pad he touches drinks its fill.
    fn wet_round(&mut self, here: P) {
        for (t, pad) in self.wet.iter_mut().zip(pads()) {
            if near(here, pad.at, PAD) {
                *t = SOAKED;
            }
        }
    }

    /// The pad under him that would spring now.
    pub fn springs(&self, here: P) -> Option<usize> {
        (0..pads().len()).find(|&k| near(here, pads()[k].at, PAD) && (pads()[k].kind != Kind::Moss || self.wet[k] > 0.0))
    }

    pub fn crown_under(&self, (x, z, y): P) -> Option<usize> {
        crowns().iter().position(|&(_, c)| (c.0 - x).hypot(c.1 - z) < 1.05 && (y - c.2).abs() < 0.4)
    }
}

fn near(a: P, b: P, reach: f32) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) < reach && (a.2 - b.2).abs() < 0.8
}

/// The middle line of the fern, `t` seconds after its first drop: `(along, up)` in metres, from the root on.
pub fn fern_line(t: f32, length: f32) -> Vec<(f32, f32)> {
    let smooth = super::world_spec::smooth;
    let (q, seat) = (smooth(DRINK, 1.15, t), smooth(1.15, 1.32, t));
    let mut line = vec![(0.0, 0.0)];
    for k in 1..=40 {
        let s = (k as f32 - 0.5) / 40.0;
        let turn = 9.4 * (s - q).max(0.0).powf(1.4);
        let (x, y) = line[k - 1];
        line.push((x + length * turn.cos() / 40.0, y + length * turn.sin() / 40.0 + 0.012 * s * q * (1.0 - seat)));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_reach_the_ledge_they_serve() {
        for pad in pads().iter().filter(|p| p.kind != Kind::Board) {
            // One air jump on top, and the foot that steps up
            let high = pad.spring * pad.spring / 38.0 + 0.84 + 0.62;
            let need = pad.to.map_or(3.5, |to| to.2 - pad.at.2);
            assert!(high > need + 0.2, "{:?}: {high:.2} m for {need} m", pad.at);
        }
    }

    #[test]
    fn a_fern_drinks_then_unrolls_and_lies_flat() {
        let link = gorge().links.iter().position(|l| l.how == How::Fern).unwrap();
        let root = gorge().links[link].from;
        let mut m = Moisture::new();
        (0..12).for_each(|_| m.step(1.0 / 60.0, root, true));
        (0..600).for_each(|_| m.step(1.0 / 60.0, (0.0, 0.0, 0.0), false));
        assert!(m.fern[link] < DRINK, "a splash is not enough");
        (0..20).for_each(|_| m.step(1.0 / 60.0, root, true));
        (0..90).for_each(|_| m.step(1.0 / 60.0, (0.0, 0.0, 0.0), false));
        assert_eq!(m.fern[link], UNROLL);
        let (x, y) = *fern_line(UNROLL, 7.0).last().unwrap();
        assert!((x - 7.0).abs() < 0.05 && y.abs() < 0.05);
        assert!(fern_line(0.0, 7.0).last().unwrap().0 < 4.0, "it begins as a coil");
    }

    #[test]
    fn moss_dries_in_twelve_seconds() {
        let mut m = Moisture::new();
        let at = pads()[0].at;
        assert!(m.springs(at).is_none());
        m.step(0.1, at, true);
        assert_eq!(m.springs(at), Some(0));
        m.step(12.1, (0.0, 0.0, 0.0), false);
        assert!(m.springs(at).is_none());
    }
}
