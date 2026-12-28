#!/usr/bin/env python3
"""Render Elements (元素) sound effects into assets/audio/sfx/*.ogg using Leonxlnx/earshot.

Usage (requires Python >= 3.10 with `earshot` and `ffmpeg` on PATH):
    python3 tools/audio/render_sfx.py

Every sound is rendered at 48 kHz stereo via `earshot`, trimmed, loudness-balanced
to fit Elements' natural acoustic mix, and encoded to 44.1 kHz Ogg Vorbis.
"""
from __future__ import annotations

import math
import subprocess
import time
from concurrent.futures import ProcessPoolExecutor, as_completed
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "assets" / "audio" / "sfx"
SR = 48_000


def snd(sid: str, **kw):
    return {"mode": "sound", "id": sid, "kw": kw}


def mix(*parts, max_dur: float | None = None):
    return {"mode": "mix", "parts": parts, "max_dur": max_dur}


# D major pentatonic notes used by the 5 moss chime pads (D5..B5) and 15 rescued droplets (D4..B6).
PAD_NOTES = ["D5", "E5", "F#5", "A5", "B5"]
DROPLET_NOTES = [
    "D4", "E4", "F#4", "A4", "B4",
    "D5", "E5", "F#5", "A5", "B5",
    "D6", "E6", "F#6", "A6", "B6",
]


def build_specs() -> list[tuple[str, dict, float, float | None]]:
    """Return list of (stem, spec, target_rms_db, max_dur_s)."""
    specs: list[tuple[str, dict, float, float | None]] = [
        # 1. Locomotion & terrain
        # Jump reuses the selected DoubleJump scheme (Scheme B: bubbly crisp double-pop + light puff).
        ("jump", mix(
            (snd("pop/bubble", pitch=3), 0.0, -2.0, 0.20),
            (snd("pro_pop/chirp", pitch=2), 0.05, -2.0, 0.18),
            (snd("blow/puff", pitch=5), 0.0, -7.0, 0.22),
            max_dur=0.40,
        ), -19.5, 0.40),
        ("land_soft", snd("land/grass", bright=-0.15, hard=-0.2), -20.0, 0.50),
        ("water_splash", mix(
            (snd("splash/plunge", pitch=2), 0.0, 0.0, 0.55),
            (snd("drip/plink", pitch=3), 0.08, -6.0, 0.22),
            max_dur=0.60,
        ), -19.0, 0.60),
        ("sprint_burst", mix(
            (snd("whoosh/fast", pitch=2), 0.0, -1.0, 0.32),
            (snd("whoosh/airy", pitch=3), 0.03, -6.0, 0.32),
            max_dur=0.38,
        ), -20.5, 0.38),
        # Continuous walking / rolling cues sit gently below action impacts so they never fatigue the ear.
        ("footstep", snd("step/powder", bright=-0.1, energy=-0.2), -26.5, 0.30),
        ("earth_roll", snd("thump/door", pitch=-5, bright=-0.4), -23.0, 0.28),

        # 2. Elemental morphing
        ("morph_ink", mix(
            (snd("knock/hollow", pitch=-2), 0.0, -2.0, 0.22),
            (snd("blow/puff", pitch=-4), 0.02, -7.0, 0.24),
            max_dur=0.34,
        ), -20.0, 0.34),
        ("morph_water", mix(
            (snd("water/plop", pitch=3), 0.0, -1.0, 0.42),
            (snd("bubble/rise", pitch=4), 0.05, -5.0, 0.40),
            (snd("drip/plink", pitch=2), 0.12, -5.0, 0.22),
            max_dur=0.54,
        ), -19.0, 0.54),
        ("morph_wind", mix(
            (snd("whoosh/soft", pitch=3), 0.0, 0.0, 0.42),
            (snd("note/wind_chime", pitch="A5"), 0.05, -8.0, 0.50),
            max_dur=0.58,
        ), -19.5, 0.58),
        ("morph_fire", mix(
            (snd("fire/whoosh", pitch=2), 0.0, 0.0, 0.52),
            max_dur=0.55,
        ), -19.0, 0.55),
        ("morph_earth", mix(
            (snd("kick/soft", pitch=-4), 0.0, 0.0, 0.25),
            (snd("land/dirt", pitch=-4), 0.01, -3.0, 0.38),
            max_dur=0.44,
        ), -18.5, 0.44),

        # 3. Critters & organic props
        ("mushroom_bounce", mix(
            (snd("jump/spring", pitch=2, energy=-0.1), 0.0, -2.0, 0.45),
            (snd("whoosh/soft", pitch=4), 0.04, -6.0, 0.28),
            max_dur=0.48,
        ), -18.5, 0.48),
        ("spore_bounce", mix(
            (snd("ui_pop/soft", pitch=3), 0.0, -2.0, 0.20),
            (snd("note/handpan", pitch="F#5", ring=-0.3), 0.02, -5.0, 0.38),
            max_dur=0.44,
        ), -19.5, 0.44),
        ("beetle_stun", mix(
            (snd("knock/hollow", pitch=1), 0.0, -1.0, 0.24),
            (snd("toy/squeak", pitch=4), 0.04, -9.0, 0.22),
            max_dur=0.36,
        ), -18.5, 0.36),
        ("beetle_kick", mix(
            (snd("ball/kick", pitch=2), 0.0, 0.0, 0.28),
            (snd("whoosh/stick", pitch=2), 0.02, -5.0, 0.26),
            max_dur=0.36,
        ), -18.5, 0.36),
        ("beetle_grab", mix(
            (snd("cork/pop", pitch=2), 0.0, -2.0, 0.28),
            (snd("land/grass", pitch=3), 0.06, -4.0, 0.28),
            max_dur=0.40,
        ), -19.5, 0.40),
        ("burr_bud_bump", mix(
            (snd("pro_pop/double", pitch=1), 0.0, -1.0, 0.20),
            (snd("ball/kick", pitch=5, energy=-0.4), 0.0, -5.0, 0.22),
            max_dur=0.30,
        ), -19.0, 0.30),
        ("burr_bud_bloom", mix(
            (snd("splash/plunge", pitch=4), 0.0, -3.0, 0.40),
            (snd("success/rise", voice="kalimba", pitch="D5", energy=-0.2), 0.08, -2.0, 0.65),
            max_dur=0.78,
        ), -18.5, 0.78),

        # 4. World mechanisms & destruction
        ("lantern_ignite", mix(
            (snd("match/light", pitch=1), 0.0, -4.0, 0.42),
            (snd("note/singing_bowl", pitch="A4", space=0.4), 0.08, -2.0, 0.95),
            max_dur=1.10,
        ), -18.5, 1.10),
        ("log_lever", mix(
            (snd("door/creak", pitch=-2), 0.0, -1.0, 0.52),
            (snd("hit/wood", pitch=-4), 0.42, -1.0, 0.34),
            max_dur=0.80,
        ), -18.5, 0.80),
        ("clear_twigs", mix(
            (snd("step/twigs", pitch=1), 0.0, 0.0, 0.46),
            (snd("knock/hollow", pitch=2), 0.15, -5.0, 0.22),
            max_dur=0.52,
        ), -19.0, 0.52),
        ("sluice_open", mix(
            (snd("drawer/slide", pitch=-9), 0.0, -2.0, 0.42),
            (snd("stream/river", pitch=1), 0.18, -2.0, 0.75),
            max_dur=0.98,
        ), -18.5, 0.98),
        ("boulder_roll", mix(
            (snd("rumble/quake", pitch=-5, bright=-0.4), 0.0, -1.0, 0.95),
            (snd("drop/sack", pitch=-6), 0.50, -3.0, 0.36),
            max_dur=1.00,
        ), -18.5, 1.00),
        ("obstacle_smash", mix(
            (snd("explosion/near", pitch=-2, bright=-0.2), 0.0, -3.0, 0.62),
            (snd("break/rock", pitch=-1), 0.02, -1.0, 0.70),
            max_dur=0.80,
        ), -17.5, 0.80),
        ("fragile_pillar", mix(
            (snd("break/rock", pitch=-4), 0.0, 0.0, 0.65),
            (snd("whoosh/heavy", pitch=-3), 0.08, -5.0, 0.48),
            (snd("land/heavy", pitch=-4), 0.26, -3.0, 0.42),
            max_dur=0.75,
        ), -18.5, 0.75),
        ("chime_pillar", mix(
            (snd("step/stone", pitch=-5), 0.0, -3.0, 0.22),
            (snd("note/tubular_bell", pitch="D4", bright=-0.25, space=0.4), 0.02, -1.0, 1.35),
            max_dur=1.45,
        ), -18.5, 1.45),
        ("water_barrier", mix(
            (snd("water/plop", pitch=-3), 0.0, 0.0, 0.45),
            (snd("ball/bounce", pitch=-3), 0.0, -4.0, 0.28),
            max_dur=0.50,
        ), -19.0, 0.50),

        # 5. Collectibles, trials & spirits (Wisp Giggle intentionally removed)
        ("mote_pickup", snd("drip/plink", pitch=3, bright=0.1, space=0.2), -22.0, 0.28),
        ("sprite_rescue", mix(
            (snd("success/rise", voice="kalimba", pitch="D5", energy=0.05, space=0.25), 0.0, -1.0, 0.65),
            (snd("bubble/rise", pitch=5), 0.02, -6.0, 0.42),
            max_dur=0.74,
        ), -18.5, 0.74),
        ("trial_gate", mix(
            (snd("ice/cubes", pitch=4), 0.0, -4.0, 0.32),
            (snd("note/harp", pitch="A5", space=0.25), 0.02, -1.0, 0.50),
            max_dur=0.58,
        ), -19.0, 0.58),
        ("milestone_chord", snd("logo/bloom", voice="felt_piano", pitch="D4", dur=1.6, space=0.45), -18.5, 1.95),
        ("stage_clear", mix(
            (snd("win/fanfare", voice="harp", pitch="D4", energy=-0.15, space=0.5), 0.0, 0.0, 1.95),
            (snd("splash/small", pitch=2), 0.0, -12.0, 0.45),
            max_dur=2.05,
        ), -18.0, 2.05),

        # 6. UI & fast travel
        ("ui_cursor_click", mix(
            (snd("tap/fingertip", pitch=2), 0.0, 0.0, 0.16),
            max_dur=0.18,
        ), -21.0, 0.18),
        ("ui_confirm_travel", snd("success/fifth", voice="kalimba", pitch="D5", energy=-0.15, space=0.3), -19.0, 0.85),
    ]

    # 5 moss chime pads on D major pentatonic: D5, E5, F#5, A5, B5
    for i, note in enumerate(PAD_NOTES):
        specs.append((
            f"pad_tone_{i}",
            mix(
                (snd("step/stone", pitch=-3), 0.0, -10.0, 0.16),
                (snd("note/marimba", pitch=note, space=0.35), 0.01, 0.0, 0.78),
                max_dur=0.86,
            ),
            -18.5,
            0.86,
        ))

    # 15 rescued droplet counter chimes ascending on D major pentatonic: D4..B6.
    # earshot's sampled kalimba tops out at E6, so F#6/A6/B6 (indices 12..14) render an octave below and shift +12 st.
    for i, note in enumerate(DROPLET_NOTES):
        if i >= 12:
            base_note = DROPLET_NOTES[i - 5]
            kalimba = snd("note/kalimba", pitch=base_note, space=0.3, dur=1.4, shift=12)
        else:
            kalimba = snd("note/kalimba", pitch=note, space=0.3)
        specs.append((
            f"droplet_{i}",
            mix(
                (snd("drip/bubble", pitch=3), 0.0, -6.0, 0.18),
                (kalimba, 0.02, 0.0, 0.68),
                max_dur=0.76,
            ),
            -19.0,
            0.76,
        ))

    return specs


def render_spec(spec: dict) -> np.ndarray:
    import soxr
    from earshot.sounds import registry

    mode = spec["mode"]
    if mode == "sound":
        kw = dict(spec.get("kw", {}))
        semitones = kw.pop("shift", None)
        if semitones is not None:
            semitones = float(semitones)
        if "pitch" in kw and isinstance(kw["pitch"], (int, float)) and -24 <= kw["pitch"] <= 24:
            semitones = float(kw.pop("pitch"))
        arr, _ = registry.render(spec["id"], **kw)
        if arr.ndim == 1:
            arr = np.stack([arr, arr], axis=-1)
        arr = arr.astype(np.float32)
        if semitones is not None and abs(semitones) > 1e-3:
            target_sr = max(4000, int(round(SR * (2.0 ** (-semitones / 12.0)))))
            arr = soxr.resample(arr, SR, target_sr, quality="HQ").astype(np.float32)
        return arr

    if mode == "mix":
        rendered = []
        total_len = 0
        for part_spec, at_s, gain_db, cut_s in spec["parts"]:
            arr = render_spec(part_spec)
            if cut_s is not None:
                ncut = int(round(cut_s * SR))
                if len(arr) > ncut:
                    arr = arr[:ncut].copy()
                    fo = min(int(0.025 * SR), len(arr) // 3)
                    if fo > 1:
                        ramp = 0.5 + 0.5 * np.cos(np.linspace(0, math.pi, fo, dtype=np.float32))
                        arr[-fo:] *= ramp[:, None]
            g = 10 ** (gain_db / 20.0)
            off = int(round(at_s * SR))
            rendered.append((arr * g, off))
            total_len = max(total_len, off + len(arr))
        buf = np.zeros((max(total_len, 1), 2), dtype=np.float32)
        for arr, off in rendered:
            buf[off : off + len(arr)] += arr
        return buf

    raise ValueError(f"Unsupported mode: {mode}")


def finish_audio(audio: np.ndarray, target_rms_db: float, max_dur: float | None) -> np.ndarray:
    if audio.ndim == 1:
        audio = np.stack([audio, audio], axis=-1)
    audio = np.nan_to_num(audio.astype(np.float32), nan=0.0, posinf=0.0, neginf=0.0)
    was_trimmed = False
    if max_dur is not None:
        nmax = int(round(max_dur * SR))
        if len(audio) > nmax:
            audio = audio[:nmax].copy()
            was_trimmed = True

    mag = np.max(np.abs(audio), axis=1)
    nz = np.where(mag > 1.6e-3)[0]
    if len(nz) > 0:
        end = min(len(audio), int(nz[-1]) + int(0.045 * SR))
        start = max(0, int(nz[0]) - int(0.004 * SR))
        audio = audio[start:end].copy()

    mag = np.max(np.abs(audio), axis=1)
    active = audio[mag > 0.01]
    rms = float(np.sqrt(np.mean(active ** 2))) if len(active) > 100 else float(np.sqrt(np.mean(audio ** 2) + 1e-12))
    peak = float(np.max(np.abs(audio)))
    if rms > 1e-6 and peak > 1e-6:
        target_rms = 10 ** (target_rms_db / 20.0)
        gain = min(target_rms / rms, 0.84 / peak)
        audio = audio * gain

    fi = min(int(0.003 * SR), len(audio) // 4)
    fo = min(int((0.08 if was_trimmed else 0.014) * SR), len(audio) // 3)
    if fi > 1:
        ramp = 0.5 - 0.5 * np.cos(np.linspace(0, math.pi, fi, dtype=np.float32))
        audio[:fi] *= ramp[:, None]
    if fo > 1:
        ramp = 0.5 + 0.5 * np.cos(np.linspace(0, math.pi, fo, dtype=np.float32))
        audio[-fo:] *= ramp[:, None]
    return np.clip(audio, -0.96, 0.96)


def render_one(entry: tuple[str, dict, float, float | None]) -> tuple[str, float, float, int]:
    stem, spec, rms_db, max_dur = entry
    arr = finish_audio(render_spec(spec), rms_db, max_dur)
    wav_path = OUT_DIR / f".{stem}.tmp.wav"
    ogg_path = OUT_DIR / f"{stem}.ogg"
    sf.write(wav_path, arr, SR, subtype="PCM_16")
    subprocess.run(
        [
            "ffmpeg", "-y", "-loglevel", "error",
            "-i", str(wav_path),
            "-c:a", "libvorbis", "-q:a", "4", "-ar", "44100",
            str(ogg_path),
        ],
        check=True,
    )
    wav_path.unlink(missing_ok=True)
    return stem, len(arr) / SR, float(np.max(np.abs(arr))), ogg_path.stat().st_size


def main() -> None:
    t0 = time.time()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    specs = build_specs()

    from earshot.sounds import registry
    registry.render("tick/wood")  # Warm up numba once before worker fork

    results = []
    with ProcessPoolExecutor(max_workers=4) as pool:
        futs = [pool.submit(render_one, s) for s in specs]
        for fut in as_completed(futs):
            results.append(fut.result())

    results.sort()
    total_bytes = sum(r[3] for r in results)
    min_peak = min(r[2] for r in results)
    for stem, dur, peak, size in results:
        print(f"  {stem:20s}  {dur:4.2f}s  peak={peak:.3f}  {size/1024:5.1f} KB")
    print(f"\nRendered {len(results)} OGG SFX in {time.time()-t0:.1f}s: total={total_bytes/1024:.1f} KB, min_peak={min_peak:.3f}")


if __name__ == "__main__":
    main()
