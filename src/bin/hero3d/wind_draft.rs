//! Mechanism F: wind carries what is light. Ink walks against it, water is blown back but rides a rising draught, and a
//! sail of banana leaves turns the wind where one wants it.
use super::{
    sim::Form,
    world_spec_ch2::P,
};

/// A rising draught.
pub struct Draught {
    pub foot: P,
    pub top: f32,
    pub r: f32,
    pub needs: Needs,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Needs {
    /// The shale gate of the lower arch is open; carries water and wind.
    Gate,
    /// Always there; brings back whoever falls into the last chasm.
    Nothing,
    /// The mother has taught him to be wind; carries nothing else.
    Blessing,
}

pub const DRAUGHTS: [Draught; 5] = [
    Draught { foot: (-43.0, -11.0, 42.0), top: 53.4, r: 1.6, needs: Needs::Gate },
    Draught { foot: (8.0, -5.4, 9.0), top: 17.6, r: 1.7, needs: Needs::Nothing },
    Draught { foot: (8.0, -5.0, 9.0), top: 21.4, r: 2.9, needs: Needs::Blessing },
    Draught { foot: (8.0, -10.0, 9.0), top: 25.4, r: 2.9, needs: Needs::Blessing },
    Draught { foot: (8.0, -15.5, 9.0), top: 28.6, r: 2.9, needs: Needs::Blessing },
];
const LIFT: f32 = 6.0;

impl Draught {
    pub fn holds(&self, (x, z, y): P) -> bool {
        (x - self.foot.0).hypot(z - self.foot.1) < self.r && y > self.foot.2 - 0.5 && y < self.top
    }

    pub fn carries(&self, form: Form) -> bool {
        match self.needs {
            Needs::Nothing => true,
            Needs::Gate => matches!(form, Form::Water | Form::Wind),
            Needs::Blessing => form == Form::Wind,
        }
    }

    /// His speed upwards after `dt` in it, gravity included. It fades out towards the top.
    pub fn lift(&self, y: f32, vy: f32, dt: f32, weight: f32) -> f32 {
        let goal = LIFT * ((self.top - y) / 1.2).clamp(0.05, 1.0);
        vy + (goal - vy) * (1.0 - (-7.0 * dt).exp()) + weight * dt
    }
}

/// On the ridge over the arch the wind blows from the sail to the landing: `(from, to, half width)`.
pub const RIDGE: (P, P, f32) = ((-39.5, -10.4, 52.0), (-45.0, -15.5, 52.0), 2.2);

/// What of his own pace the wind takes: ink hardly notices.
pub fn against(form: Form) -> f32 {
    super::wpe::wind_share(form, false)
}

/// The sail on the ridge, a quarter turn at a time.
pub const SAIL: P = (-38.0, -9.0, 52.0);
/// Turned once it blows the sprite back from beyond the cliff, turned twice it drives the basket.
pub const TO_SPRITE: u8 = 1;
pub const TO_BASKET: u8 = 2;
pub const TURN: f32 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draught_lifts_at_any_frame_rate_and_ends_at_its_top() {
        for d in &DRAUGHTS {
            let rise = |fps: f32| {
                let (mut y, mut vy, mut t) = (d.foot.2 + 0.1, 0.0, 0.0);
                while y < d.top - 0.6 {
                    vy = d.lift(y, vy, 1.0 / fps, 19.0) - 19.0 / fps;
                    y += vy / fps;
                    t += 1.0 / fps;
                    assert!(t < 6.0);
                }
                t
            };
            assert!((rise(30.0) - rise(120.0)).abs() < 0.12);
        }
    }

    #[test]
    fn ink_stays_down() {
        assert!(!DRAUGHTS[0].carries(Form::Ink) && DRAUGHTS[0].carries(Form::Water));
        assert!(!DRAUGHTS[2].carries(Form::Water) && DRAUGHTS[2].carries(Form::Wind));
        assert!(against(Form::Water) > 0.9 && against(Form::Ink) < 0.1);
    }
}
