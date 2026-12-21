use std::env;
use std::f32::consts::{PI, TAU};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

const SR: f32 = 48_000.0;
const SR_U32: u32 = 48_000;

fn read_wav_stereo_f32(path: &str) -> (u32, Vec<f32>, Vec<f32>) {
    let mut f = BufReader::new(File::open(path).expect("open wav"));
    let mut data = Vec::new();
    f.read_to_end(&mut data).expect("read wav");

    let mut pos = 12usize;
    let mut fmt_code = 1u16;
    let mut ch = 2u16;
    let mut sr = 48_000u32;
    let mut bits = 16u16;
    let mut range = (0usize, 0usize);

    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let sz = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 16 <= data.len() {
            fmt_code = u16::from_le_bytes(data[body..body + 2].try_into().unwrap());
            ch = u16::from_le_bytes(data[body + 2..body + 4].try_into().unwrap());
            sr = u32::from_le_bytes(data[body + 4..body + 8].try_into().unwrap());
            bits = u16::from_le_bytes(data[body + 14..body + 16].try_into().unwrap());
            if fmt_code == 0xFFFE && body + 26 <= data.len() {
                fmt_code = u16::from_le_bytes(data[body + 24..body + 26].try_into().unwrap());
            }
        } else if id == b"data" {
            range = (body, (body + sz).min(data.len()));
            break;
        }
        pos = body + sz + (sz & 1);
    }

    let bytes = &data[range.0..range.1];
    let c = ch as usize;
    let mut l = Vec::new();
    let mut r = Vec::new();
    if fmt_code == 3 && bits == 32 {
        let n = bytes.len() / (4 * c);
        l.reserve(n);
        r.reserve(n);
        for i in 0..n {
            let b = i * 4 * c;
            let vl = f32::from_le_bytes(bytes[b..b + 4].try_into().unwrap());
            let vr = if c >= 2 { f32::from_le_bytes(bytes[b + 4..b + 8].try_into().unwrap()) } else { vl };
            l.push(vl);
            r.push(vr);
        }
    } else if fmt_code == 1 && bits == 16 {
        let n = bytes.len() / (2 * c);
        l.reserve(n);
        r.reserve(n);
        for i in 0..n {
            let b = i * 2 * c;
            let vl = i16::from_le_bytes(bytes[b..b + 2].try_into().unwrap()) as f32 / 32768.0;
            let vr = if c >= 2 {
                i16::from_le_bytes(bytes[b + 2..b + 4].try_into().unwrap()) as f32 / 32768.0
            } else {
                vl
            };
            l.push(vl);
            r.push(vr);
        }
    } else {
        panic!("Unsupported WAV fmt={} bits={}", fmt_code, bits);
    }
    (sr, l, r)
}

fn write_wav_16(path: &str, sr: u32, l: &[f32], r: &[f32]) {
    let n = l.len() as u32;
    let data_bytes = n * 4;
    let mut f = BufWriter::new(File::create(path).expect("create wav"));
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVE").unwrap();
    f.write_all(b"fmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&sr.to_le_bytes()).unwrap();
    f.write_all(&(sr * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();
    for i in 0..l.len() {
        let sl = (l[i].clamp(-0.999, 0.999) * 32767.0) as i16;
        let sr_v = (r[i].clamp(-0.999, 0.999) * 32767.0) as i16;
        f.write_all(&sl.to_le_bytes()).unwrap();
        f.write_all(&sr_v.to_le_bytes()).unwrap();
    }
    f.flush().unwrap();
}

/// Compute a 12-band log-frequency Goertzel spectral fingerprint + RMS over a 2.0s window
/// (fast, exact, captures harmonic & timbral similarity for musical loop-point matching!)
fn spectral_feature(l: &[f32], r: &[f32], start: usize, len: usize, sr: f32) -> [f32; 13] {
    const FREQS: [f32; 12] = [
        82.4, 110.0, 146.8, 196.0, 261.6, 329.6, 440.0, 587.3, 784.0, 1174.7, 1760.0, 2637.0,
    ];
    let step = 4usize; // decimate 4x (12 kHz effective) for super-fast exact analysis up to 6 kHz
    let eff_sr = sr / step as f32;
    let end = (start + len).min(l.len());
    let mut feat = [0.0f32; 13];

    let mut sum_sq = 0.0f64;
    let mut cnt = 0usize;
    for i in (start..end).step_by(step) {
        let m = 0.5 * (l[i] + r[i]);
        sum_sq += (m * m) as f64;
        cnt += 1;
    }
    let rms = (sum_sq / cnt.max(1) as f64).sqrt() as f32;
    feat[12] = rms;

    for (b, &freq) in FREQS.iter().enumerate() {
        let coeff = 2.0 * (TAU * freq / eff_sr).cos();
        let mut s1 = 0.0f32;
        let mut s2 = 0.0f32;
        for i in (start..end).step_by(step) {
            let x = 0.5 * (l[i] + r[i]);
            let s0 = x + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let mag = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0).sqrt() / cnt.max(1) as f32;
        feat[b] = (mag + 1e-6).ln();
    }
    feat
}

fn feature_dist(a: &[f32; 13], b: &[f32; 13]) -> f32 {
    let mut d = 0.0f32;
    for k in 0..12 {
        let diff = a[k] - b[k];
        d += diff * diff;
    }
    // Strongly reward matching loudness across the loop seam so there is zero dip or bump
    let rms_diff = ((a[12] + 1e-5).ln() - (b[12] + 1e-5).ln()).abs();
    d / 12.0 + rms_diff * rms_diff * 4.5
}

/// Gentle warm high-shelf filter (-1.6 dB above 4.8 kHz) for whisper-soft receding BGM polish
struct HighShelf {
    b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z1: f32, z2: f32,
}
impl HighShelf {
    fn new(freq: f32, gain_db: f32, sr: f32) -> Self {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w = TAU * freq / sr;
        let (s, c) = w.sin_cos();
        let beta = (a + a).sqrt() * s * 0.7071;
        let a0 = (a + 1.0) - (a - 1.0) * c + beta;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * c + beta)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * c)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * c - beta)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * c)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * c - beta) / a0,
            z1: 0.0, z2: 0.0,
        }
    }
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: make_seamless_loops <in.wav> <out_loop.wav> <label>");
        std::process::exit(1);
    }
    let in_path = &args[1];
    let out_path = &args[2];
    let label = &args[3];

    let (sr, l, r) = read_wav_stereo_f32(in_path);
    let srf = sr as f32;
    let total_s = l.len() as f32 / srf;

    // 1. Compute 0.5s window RMS profile to avoid cold start silence & trailing fade-out
    let w_n = (0.5 * srf) as usize;
    let n_wins = l.len() / w_n;
    let mut rms_list: Vec<f32> = Vec::with_capacity(n_wins);
    for w in 0..n_wins {
        let st = w * w_n;
        let mut s2 = 0.0f64;
        for i in st..(st + w_n) {
            s2 += (l[i] * l[i] + r[i] * r[i]) as f64;
        }
        rms_list.push((s2 / (2.0 * w_n as f64)).sqrt() as f32);
    }
    let mut sorted_rms = rms_list.clone();
    sorted_rms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med_rms = sorted_rms[sorted_rms.len() / 2].max(1e-4);

    // Find active start (skip initial silence) & active end (before final fade-out drops below 45% of median)
    let mut first_active = 2.0f32;
    for (w, &rv) in rms_list.iter().enumerate() {
        if rv > med_rms * 0.35 {
            first_active = (w as f32 * 0.5 + 1.5).max(2.0);
            break;
        }
    }
    let mut last_active = (total_s - 4.0).max(first_active + 30.0);
    for w in (0..n_wins).rev() {
        if rms_list[w] > med_rms * 0.45 {
            last_active = (w as f32 * 0.5).min(total_s - 2.0);
            break;
        }
    }

    // 2. Search best harmonic/spectral match for a 6.0-second equal-power crossfade!
    let xfade_s = 6.0f32;
    let xfade_n = (xfade_s * srf).round() as usize;
    let feat_n = (3.0 * srf).round() as usize;

    let mut best_dist = f32::MAX;
    let mut best_start = first_active;
    let mut best_end = last_active;

    let s_lo = first_active;
    let s_hi = (first_active + 6.0).min(last_active - 48.0);
    let e_lo = (last_active - 16.0).max(s_hi + 42.0);
    let e_hi = last_active;

    // Precompute candidate start features (every 0.5s)
    let mut start_cands = Vec::new();
    let mut ts = s_lo;
    while ts <= s_hi {
        let idx = (ts * srf).round() as usize;
        if idx + xfade_n < l.len() {
            let f_a = spectral_feature(&l, &r, idx, feat_n, srf);
            let f_b = spectral_feature(&l, &r, idx + xfade_n - feat_n, feat_n, srf);
            start_cands.push((ts, f_a, f_b));
        }
        ts += 0.5;
    }

    // Search end candidates (every 0.25s)
    let mut te = e_lo;
    while te <= e_hi {
        let idx = (te * srf).round() as usize;
        if idx > xfade_n && idx < l.len() {
            let tail_st = idx - xfade_n;
            let f_ta = spectral_feature(&l, &r, tail_st, feat_n, srf);
            let f_tb = spectral_feature(&l, &r, idx - feat_n, feat_n, srf);
            for &(cand_s, ref f_ha, ref f_hb) in &start_cands {
                let dur = te - cand_s - xfade_s;
                if dur < 45.0 {
                    continue;
                }
                let d = feature_dist(&f_ta, f_ha) + feature_dist(&f_tb, f_hb);
                if d < best_dist {
                    best_dist = d;
                    best_start = cand_s;
                    best_end = te;
                }
            }
        }
        te += 0.25;
    }

    // 3. Build mathematically click-free seamless loop!
    // [0 .. xfade_n] = tail[end-xfade..end] * cos(u*pi/2) + head[start..start+xfade] * sin(u*pi/2)
    // [xfade_n .. loop_n] = body[start+xfade .. end-xfade]
    // Note: sample at loop_n-1 is raw[end-xfade-1], and sample at 0 is raw[end-xfade]*1.0 + head[0]*0.0 = raw[end-xfade]!
    // ZERO sample discontinuity at BOTH loop_n->0 AND xfade_n-1->xfade_n!
    let st_i = (best_start * srf).round() as usize;
    let en_i = (best_end * srf).round() as usize;
    let tail_st = en_i - xfade_n;
    let body_st = st_i + xfade_n;
    let body_len = tail_st - body_st;
    let loop_n = xfade_n + body_len;

    let mut out_l = vec![0.0f32; loop_n];
    let mut out_r = vec![0.0f32; loop_n];

    for i in 0..xfade_n {
        let u = i as f32 / xfade_n as f32;
        let g_tail = (u * PI * 0.5).cos();
        let g_head = (u * PI * 0.5).sin();
        out_l[i] = l[tail_st + i] * g_tail + l[st_i + i] * g_head;
        out_r[i] = r[tail_st + i] * g_tail + r[st_i + i] * g_head;
    }
    for i in 0..body_len {
        out_l[xfade_n + i] = l[body_st + i];
        out_r[xfade_n + i] = r[body_st + i];
    }

    // 4. Whisper-soft BGM polish: warm -1.5 dB high-shelf at 4.8 kHz (circularly pre-warmed!) + gentle -3.5 dB BGM headroom
    let mut sh_l = HighShelf::new(4800.0, -1.5, srf);
    let mut sh_r = HighShelf::new(4800.0, -1.5, srf);
    let warm_n = (0.5 * srf) as usize;
    for i in (loop_n - warm_n)..loop_n {
        let _ = sh_l.process(out_l[i]);
        let _ = sh_r.process(out_r[i]);
    }
    // Gentle linear gain targeting whisper-soft BGM RMS ~0.095 (~ -18.0 LUFS)
    let mut sum_sq = 0.0f64;
    for i in 0..loop_n {
        out_l[i] = sh_l.process(out_l[i]);
        out_r[i] = sh_r.process(out_r[i]);
        sum_sq += (out_l[i] * out_l[i] + out_r[i] * out_r[i]) as f64;
    }
    let rms = (sum_sq / (2.0 * loop_n as f64)).sqrt() as f32;
    let target_rms = 0.095f32;
    let gain = if rms > 1e-6 { (target_rms / rms).min(1.0) } else { 1.0 };
    let mut peak = 0.0f32;
    for i in 0..loop_n {
        out_l[i] *= gain;
        out_r[i] *= gain;
        peak = peak.max(out_l[i].abs()).max(out_r[i].abs());
    }
    if peak > 0.88 {
        let s = 0.88 / peak;
        for i in 0..loop_n {
            out_l[i] *= s;
            out_r[i] *= s;
        }
    }

    write_wav_16(out_path, sr, &out_l, &out_r);
    let seam_jump = (out_l[0] - out_l[loop_n - 1]).abs().max((out_r[0] - out_r[loop_n - 1]).abs());
    println!(
        "{:<38} | {:5.1}s (cut {:.1}s..{:.1}s, xfade {:.0}s) | match {:.2} | seam {:.5}",
        label,
        loop_n as f32 / srf,
        best_start,
        best_end,
        xfade_s,
        best_dist,
        seam_jump
    );
}
