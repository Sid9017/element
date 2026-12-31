//! Mechanism D: in water Hero crouches, lets go, and a wave runs out from him. It drives floating buds before it.
use super::world_spec_ch2::P;

/// So long he has to crouch.
pub const CHARGE: f32 = 0.35;
pub const WAVE_SPEED: f32 = 6.2;
const REACH: f32 = 7.0;
/// How much higher than from dry ground he leaps with it.
pub const LEAP: f32 = 1.35;
const KICK: f32 = 3.4;
const DRAG: f32 = 1.15;
pub const OPENING: f32 = 1.1;

/// A pond with a bud on it and the stone basin that wants it: `(middle, radius, bud, basin)`.
pub const PONDS: [(P, f32, (f32, f32), (f32, f32)); 2] = [
    ((0.0, 104.0, -1.78), 5.0, (0.6, 102.6), (3.0, 100.6)),
    ((-106.0, 27.0, 18.2), 4.8, (-106.4, 26.0), (-108.4, 23.4)),
];

#[derive(Clone, Copy)]
pub struct Bud {
    pub x: f32,
    pub z: f32,
    vx: f32,
    vz: f32,
    /// How long it has been open.
    pub open: f32,
}

pub struct Ring {
    pub at: P,
    pub r: f32,
    hit: [bool; PONDS.len()],
}

pub struct Surge {
    pub charge: f32,
    pub rings: Vec<Ring>,
    pub buds: [Bud; PONDS.len()],
}

impl Bud {
    pub fn vx(&self) -> f32 {
        self.vx
    }

    pub fn vz(&self) -> f32 {
        self.vz
    }
}

impl Surge {
    pub fn new() -> Self {
        Self { charge: 0.0, rings: vec![], buds: PONDS.map(|(_, _, (x, z), _)| Bud { x, z, vx: 0.0, vz: 0.0, open: 0.0 }) }
    }

    pub fn is_open(&self, pond: usize) -> bool {
        self.buds[pond].open >= OPENING
    }

    pub fn is_calm(&self, pond: usize) -> bool {
        self.buds[pond].vx.hypot(self.buds[pond].vz) < 0.15
    }

    pub fn open_at_once(&mut self, pond: usize) {
        let (x, z) = PONDS[pond].3;
        self.buds[pond] = Bud { x, z, vx: 0.0, vz: 0.0, open: OPENING };
    }

    pub fn send(&mut self, at: P) {
        self.rings.push(Ring { at, r: 0.3, hit: [false; PONDS.len()] });
    }

    pub fn step(&mut self, dt: f32) {
        for ring in &mut self.rings {
            ring.r += WAVE_SPEED * dt;
        }
        self.rings.retain(|r| r.r < REACH);
        for (k, bud) in self.buds.iter_mut().enumerate() {
            let (middle, radius, _, basin) = PONDS[k];
            if bud.open > 0.0 {
                bud.open += dt;
                continue;
            }
            for ring in &mut self.rings {
                let (dx, dz) = (bud.x - ring.at.0, bud.z - ring.at.1);
                let d = dx.hypot(dz).max(0.05);
                // Each wave pushes it once, and never through rock from another floor.
                if !ring.hit[k] && ring.r >= d && (ring.at.2 - middle.2).abs() < 1.0 {
                    ring.hit[k] = true;
                    bud.vx += dx / d * KICK;
                    bud.vz += dz / d * KICK;
                }
            }
            let slow = (-DRAG * dt).exp();
            (bud.vx, bud.vz) = (bud.vx * slow, bud.vz * slow);
            (bud.x, bud.z) = (bud.x + bud.vx * dt, bud.z + bud.vz * dt);
            let (dx, dz) = (bud.x - middle.0, bud.z - middle.1);
            let d = dx.hypot(dz);
            let room = radius - 0.45;
            if d > room {
                let (nx, nz) = (dx / d, dz / d);
                (bud.x, bud.z) = (middle.0 + nx * room, middle.1 + nz * room);
                let out = (bud.vx * nx + bud.vz * nz).max(0.0);
                (bud.vx, bud.vz) = (bud.vx - 1.3 * out * nx, bud.vz - 1.3 * out * nz);
            }
            if (bud.x - basin.0).hypot(bud.z - basin.1) < 0.85 {
                *bud = Bud { x: basin.0, z: basin.1, vx: 0.0, vz: 0.0, open: dt };
            }
        }
    }

    /// Where to crouch so that the wave drives the bud of that pond into its basin.
    pub fn stand(&self, pond: usize) -> (f32, f32) {
        let (middle, radius, _, basin) = PONDS[pond];
        let bud = &self.buds[pond];
        let (dx, dz) = (bud.x - basin.0, bud.z - basin.1);
        let d = dx.hypot(dz).max(0.05);
        let (x, z) = (bud.x + dx / d * 1.1, bud.z + dz / d * 1.1);
        let (ox, oz) = (x - middle.0, z - middle.1);
        let out = ox.hypot(oz).max(1e-3);
        let k = (radius - 0.3).min(out) / out;
        (middle.0 + ox * k, middle.1 + oz * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_waves_from_behind_bring_every_bud_home() {
        for fps in [30, 60] {
            for (k, pond) in PONDS.iter().enumerate() {
                let mut s = Surge::new();
                let mut waves = 0;
                while !s.is_open(k) {
                    let (x, z) = s.stand(k);
                    s.send((x, z, pond.0 .2));
                    waves += 1;
                    assert!(waves < 6, "pond {k} takes for ever");
                    (0..fps * 2).for_each(|_| s.step(1.0 / fps as f32));
                }
            }
        }
    }

    #[test]
    fn a_wave_from_the_wrong_side_or_from_another_floor_does_not() {
        let mut s = Surge::new();
        let ((x, z, y), _, bud, _) = PONDS[1];
        s.send((bud.0, bud.1 + 0.5, y + 6.0));
        (0..90).for_each(|_| s.step(1.0 / 60.0));
        assert_eq!((s.buds[1].x, s.buds[1].z), bud);
        let _ = (x, z);
    }
}
