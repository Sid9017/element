//! Original pentatonic themes and foley on the same clock as the film.
//! Render to stereo PCM once for both desktop playback and movie export.
use super::*;
const RATE: u32 = 24_000;

struct Mix(Vec<[f32; 2]>);
impl Mix {
    fn add(&mut self, at: f32, len: f32, pan: f32, mut sample: impl FnMut(f32, f32) -> f32) {
        let start = (at * RATE as f32) as usize;
        let count = (len * RATE as f32) as usize;
        let (right, left) = ((1. + pan) * PI * 0.25).sin_cos();
        for (i, dst) in self.0[start..].iter_mut().take(count).enumerate() {
            let v = sample(i as f32 / RATE as f32, i as f32 / count as f32);
            dst[0] += v * left;
            dst[1] += v * right;
        }
    }
    fn note(&mut self, at: f32, hz: f32, len: f32, amp: f32, pan: f32, metal: bool) {
        self.add(at, len, pan, |t, u| {
            let a = TAU * hz * t;
            let harmonic =
                (a * if metal { 2.71 } else { 2. }).sin() * 0.31 * (-4. * u).exp() + 0.085 * (a * 4.06).sin();
            let env = (t * 127.).min(1.) * ((if metal { -4.2 } else { -5. }) * u).exp() * (1. - u * u * u);
            amp * env * (a.sin() + harmonic)
        })
    }
    fn phrase(&mut self, at: f32, notes: &[f32], step: f32, bells: bool) {
        for (i, &hz) in notes.iter().enumerate() {
            let pan = (i as f32 / (notes.len() - 1) as f32 - 0.5) * 0.765;
            self.note(
                at + i as f32 * step,
                hz,
                if bells { 2.72 } else { 2.13 },
                if bells { 0.147 } else { 0.112 },
                pan,
                bells,
            );
        }
    }
    fn wash(&mut self, at: f32, len: f32, gain: f32, filter: f32, pan: f32) {
        let mut r = Rng(1823 + (at * 7712.) as u32);
        let mut s = 0.;
        self.add(at, len, pan, |_, u| {
            s += filter * (r.range(-1., 1.) - s);
            s * gain * (PI * u).sin().powi(2)
        })
    }
    fn drip(&mut self, at: f32, gain: f32, pan: f32) {
        self.add(at, 0.38, pan, |t, u| {
            (TAU * (378. * t + 2756. * t * t)).sin() * (t * 300.).min(1.) * (-10. * u).exp() * 0.165 * gain
        });
        self.wash(at, 0.48, 0.119 * gain, 0.46, pan)
    }
}

pub fn samples() -> Vec<i16> {
    let mut m = Mix(vec![[0., 0.]; (RATE * LENGTH) as usize]);
    for j in 0..13 {
        m.wash(
            j as f32 * 8.,
            10.52,
            0.098,
            0.032,
            if j % 2 == 0 { -0.59 } else { 0.59 },
        );
    }
    for t in [
        0., 6.3, 13.4, 22.1, 31.3, 39.2, 45., 52., 58., 70.3, 79., 87., 92.6, 96.5,
    ] {
        let root = if (58. ..=70.3).contains(&t) { 146.832 } else { 196. };
        m.note(t, root, 5., 0.078, -0.16, false);
        m.note(t + 0.274, root * 1.5, 3.81, 0.048, 0.14, false);
        m.add(t, 5.92, 0.12, |a, u| {
            let phase = TAU * root * 0.5 * a;
            0.047 * (PI * u).sin().powi(2) * (phase + 0.083 * (a * 24.).sin()).sin()
        });
    }
    for t in [
        1., 1.65, 2.46, 3.6, 23.4, 24.14, 28.62, 49.26, 50.84, 54.45, 55.54, 56.84, 58.86, 61.28, 63.79, 64.2, 80.55,
        96.18, 96.83, 97.64, 98.78, 99.35,
    ] {
        let pan = if t < 6. || t > 96. { 0.38 } else { -0.16 };
        m.note(t, 182., 0.48, 0.126, pan, true);
        m.wash(t, 0.122, 0.262, 0.55, pan)
    }
    for (at, len, gain, f, pan) in [
        (3.8, 2.4, 0.27, 0.075, -0.1),
        (22.17, 4.58, 0.189, 0.29, -0.38),
        (33.1, 5.18, 0.28, 0.075, 0.15),
        (36.46, 0.57, 0.268, 0.61, 0.37),
        (39.11, 2.45, 0.18, 0.4, -0.38),
        (48.82, 1.57, 0.328, 0.48, 0.),
        (58., 5., 0.388, 0.06, -0.49),
        (62., 4., 0.417, 0.18, 0.35),
        (64., 0.59, 0.37, 0.7, 0.18),
        (66., 3.86, 0.22, 0.035, -0.367),
        (74., 4.1, 0.26, 0.18, -0.43),
        (75.24, 6., 0.147, 0.215, 0.59),
        (87., 3., 0.12, 0.09, -0.25),
        (96.1, 3.7, 0.2, 0.21, 0.31),
    ] {
        m.wash(at, len, gain, f, pan);
    }
    m.phrase(0.35, &[392., 440., 586.66], 0.56, false);
    m.note(9.39, 854., 0.85, 0.18, 0.2, true);
    m.phrase(12.38, &[587., 784.], 1.12, true);
    m.phrase(15.2, &[440., 392.], 0.45, false);
    m.add(17., 0.45, 0., |t, u| {
        (TAU * (270. * t + 537. * t * t)).sin() * 0.11 * (PI * u).sin()
    });
    m.phrase(19.56, &[392., 440., 587., 659.], 0.34, false);
    for t in [
        10.8, 18.84, 19.36, 25.91, 26.16, 26.61, 27.01, 27.44, 49.72, 90.04, 94.05,
    ] {
        m.drip(t, if t > 25. && t < 28. { 0.56 } else { 0.91 }, 0.128);
    }
    m.phrase(30.36, &[587.33, 740., 880.], 1.2, true);
    for j in 0..10 {
        m.note(
            40.1 + 0.47 * j as f32,
            1515. + (j % 3) as f32 * 106.,
            0.26,
            0.025,
            0.31,
            false,
        );
        m.drip(70.1 + 0.27 * j as f32, 0.36, if j % 2 == 0 { 0.51 } else { -0.51 });
    }
    m.phrase(45.2, &[493.9, 740.], 0.75, true);
    m.phrase(52.25, &[587., 784.], 0.84, true);
    m.phrase(54.32, &[440., 494., 587., 659., 784.], 0.44, false);
    m.note(58.8, 75., 5., 0.23, -0.24, false);
    m.note(67., 98., 2.8, 0.134, 0.17, false);
    m.note(72.81, 391.995, 4.2, 0.147, 0.29, true);
    m.note(72.8, 392.3, 4., 0.127, -0.29, true);
    m.phrase(75.2, &[293.66, 392., 440., 587., 784.], 0.46, false);
    m.note(81.975, 854., 0.85, 0.149, 0., true);
    m.phrase(83.15, &[880., 740., 587.], 0.84, true);
    m.phrase(92.35, &[392., 440., 587., 659.], 0.57, false);
    m.phrase(96.1, &[587., 740., 880.], 0.72, true);

    let mut pcm = Vec::with_capacity(m.0.len() * 2);
    for i in 0..m.0.len() {
        // Low-level stereo cross-delay from the opposite bank.
        let fade = ((m.0.len() - i) as f32 / (RATE as f32 * 0.52)).min(1.);
        for ch in 0..2 {
            let lag = if ch == 0 { 3121 } else { 4159 };
            if i >= lag {
                m.0[i][ch] += m.0[i - lag][1 - ch] * 0.209
            }
            pcm.push(((m.0[i][ch] * 1.772).tanh() * fade * 32767.) as i16)
        }
    }
    pcm
}

pub fn export() {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for v in samples() {
        out.write_all(&v.to_le_bytes()).expect("score output");
    }
}

pub struct Track(rl::Sound);
impl Track {
    pub fn new() -> Option<Self> {
        unsafe {
            rl::InitAudioDevice();
            if !rl::IsAudioDeviceReady() {
                return None;
            }
            let mut pcm = samples();
            let sound = rl::LoadSoundFromWave(rl::Wave {
                frameCount: (pcm.len() / 2) as u32,
                sampleRate: RATE,
                sampleSize: 16,
                channels: 2,
                data: pcm.as_mut_ptr().cast(),
            });
            if !rl::IsSoundValid(sound) {
                rl::CloseAudioDevice();
                return None;
            }
            Some(Self(sound))
        }
    }
    pub fn start(&self) {
        unsafe { rl::PlaySound(self.0) }
    }
    pub fn pause(&self, paused: bool) {
        unsafe {
            if paused {
                rl::PauseSound(self.0)
            } else {
                rl::ResumeSound(self.0)
            }
        }
    }
}
impl Drop for Track {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadSound(self.0);
            rl::CloseAudioDevice()
        }
    }
}
