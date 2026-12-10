//! Procedural synthesized sound effects for Elements — playful LocoRoco-like
//! pops, chimes, water drops, wind whistles, crackles, mud squelches, and ceramic clinks.

use raylib_sys as ffi;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Jump,
    Land,
    SwitchElem,
    WaterDrop,
    WindWhoosh,
    FireIgnite,
    BlazeRoar,
    EarthThud,
    MudSquelch,
    CeramicBake,
    LearnChord,
    ShapePlace,
    MudCollapse,
    SwitchClick,
    NpcCheer,
    BossCore,
    StageClear,
}

const ALL: [Sfx; 17] = [
    Sfx::Jump,
    Sfx::Land,
    Sfx::SwitchElem,
    Sfx::WaterDrop,
    Sfx::WindWhoosh,
    Sfx::FireIgnite,
    Sfx::BlazeRoar,
    Sfx::EarthThud,
    Sfx::MudSquelch,
    Sfx::CeramicBake,
    Sfx::LearnChord,
    Sfx::ShapePlace,
    Sfx::MudCollapse,
    Sfx::SwitchClick,
    Sfx::NpcCheer,
    Sfx::BossCore,
    Sfx::StageClear,
];

const RATE: u32 = 22_050;

pub struct Sounds {
    sounds: Vec<ffi::Sound>,
    pub muted: bool,
}

impl Sounds {
    pub fn new(muted: bool) -> Self {
        Self {
            sounds: ALL.iter().map(|&s| load_wave(&samples(s))).collect(),
            muted,
        }
    }

    pub fn play(&self, s: Sfx) {
        if self.muted {
            return;
        }
        if let Some(&snd) = self.sounds.get(s as usize) {
            unsafe { ffi::PlaySound(snd) };
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        for s in self.sounds.drain(..) {
            unsafe { ffi::UnloadSound(s) };
        }
    }
}

fn load_wave(pcm: &[i16]) -> ffi::Sound {
    let mut data = pcm.to_vec();
    let wave = ffi::Wave {
        frameCount: data.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: data.as_mut_ptr().cast(),
    };
    unsafe { ffi::LoadSoundFromWave(wave) }
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn arpeggio(t: f32, freqs: &[f32], step: f32, decay: f32) -> f32 {
    freqs
        .iter()
        .enumerate()
        .map(|(k, &f)| {
            let st = k as f32 * step;
            if t < st {
                0.0
            } else {
                let u = t - st;
                ((TAU * f * u).sin() + 0.25 * (TAU * 2.0 * f * u).sin()) * (-u * decay).exp()
            }
        })
        .sum::<f32>()
}

pub(crate) fn samples(s: Sfx) -> Vec<i16> {
    let mut noise = Noise(0xE1E3_4711 ^ (s as u32).wrapping_mul(131));
    let dur = match s {
        Sfx::Jump => 0.17,
        Sfx::Land => 0.11,
        Sfx::SwitchElem => 0.12,
        Sfx::WaterDrop => 0.18,
        Sfx::WindWhoosh => 0.28,
        Sfx::FireIgnite => 0.22,
        Sfx::BlazeRoar => 0.36,
        Sfx::EarthThud => 0.18,
        Sfx::MudSquelch => 0.19,
        Sfx::CeramicBake => 0.30,
        Sfx::LearnChord => 0.50,
        Sfx::ShapePlace => 0.16,
        Sfx::MudCollapse => 0.28,
        Sfx::SwitchClick => 0.14,
        Sfx::NpcCheer => 0.42,
        Sfx::BossCore => 0.48,
        Sfx::StageClear => 0.85,
    };
    let n = (dur * RATE as f32) as usize;
    let mut low = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let raw = noise.next();
            low += (raw - low) * 0.18;
            let x = match s {
                Sfx::Jump => {
                    let f = 290.0 + t * 1550.0;
                    (TAU * f * t).sin() * (-t * 17.0).exp() * 0.65
                }
                Sfx::Land => {
                    let f = (160.0 - t * 480.0).max(65.0);
                    ((TAU * f * t).sin() * 0.55 + low * 0.3) * (-t * 32.0).exp()
                }
                Sfx::SwitchElem => {
                    let f = 520.0 + t * 1200.0;
                    (TAU * f * t).sin() * (-t * 24.0).exp() * 0.5
                }
                Sfx::WaterDrop => {
                    let f = 440.0 + (t * 9.0).powi(2) * 48.0;
                    (TAU * f * t).sin() * (-t * 18.0).exp() * 0.65
                }
                Sfx::WindWhoosh => {
                    let env = (t / 0.06).min(1.0) * (1.0 - t / dur).max(0.0);
                    let whistle = (TAU * (620.0 + 180.0 * (t * 14.0).sin()) * t).sin() * 0.25;
                    ((raw - low) * 0.45 + whistle) * env
                }
                Sfx::FireIgnite => {
                    let crack = raw * (-t * 20.0).exp() * 0.5;
                    let warm = (TAU * (240.0 + t * 420.0) * t).sin() * (-t * 14.0).exp() * 0.4;
                    crack + warm
                }
                Sfx::BlazeRoar => {
                    let env = (t / 0.04).min(1.0) * (1.0 - t / dur).max(0.0);
                    (raw * 0.48 + low * 0.55 + (TAU * 150.0 * t).sin() * 0.25) * env
                }
                Sfx::EarthThud => {
                    let f = (130.0 - t * 340.0).max(48.0);
                    ((TAU * f * t).sin() * 0.72 + low * 0.45) * (-t * 20.0).exp()
                }
                Sfx::MudSquelch => {
                    let f = 180.0 + 95.0 * (t * 38.0).sin();
                    ((TAU * f * t).sin() * 0.55 + low * 0.35) * (-t * 15.0).exp()
                }
                Sfx::CeramicBake => {
                    // Crisp kiln clink + shimmering chime
                    let clink = (TAU * 1480.0 * t).sin() * (-t * 24.0).exp() * 0.55;
                    let ring = (TAU * 2220.0 * t).sin() * (-t * 14.0).exp() * 0.4;
                    let puff = raw * (-t * 36.0).exp() * 0.25;
                    clink + ring + puff
                }
                Sfx::LearnChord => arpeggio(t, &[523.25, 659.25, 783.99, 1046.5], 0.065, 8.0) * 0.38,
                Sfx::ShapePlace => {
                    let f = 260.0 + 180.0 * (t * 24.0).sin();
                    (TAU * f * t).sin() * (-t * 20.0).exp() * 0.58
                }
                Sfx::MudCollapse => {
                    let f = (240.0 - t * 620.0).max(58.0);
                    ((TAU * f * t).sin() * 0.65 + low * 0.45) * (-t * 10.0).exp()
                }
                Sfx::SwitchClick => {
                    let f = if t < 0.05 { 740.0 } else { 1110.0 };
                    let u = if t < 0.05 { t } else { t - 0.05 };
                    (TAU * f * u).sin() * (-u * 26.0).exp() * 0.55
                }
                Sfx::NpcCheer => arpeggio(t, &[587.33, 739.99, 880.0, 1174.66], 0.06, 10.0) * 0.35,
                Sfx::BossCore => arpeggio(t, &[440.0, 554.37, 659.25, 880.0], 0.07, 7.5) * 0.38,
                Sfx::StageClear => {
                    arpeggio(t, &[523.25, 659.25, 783.99, 1046.5, 1318.51, 1567.98], 0.085, 5.5) * 0.32
                }
            };
            (x.clamp(-1.0, 1.0) * 32767.0 * 0.78) as i16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_synthesized_sfx_are_audible() {
        for s in ALL {
            let pcm = samples(s);
            assert!(!pcm.is_empty());
            let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 1500, "{s:?} peak too quiet: {peak}");
        }
    }
}
