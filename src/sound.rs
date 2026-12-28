//! Audio for Elements:
//! - One-shot interaction SFX: rendered offline with Leonxlnx/earshot into `assets/audio/sfx/*.ogg`
//!   (reproducible via `tools/audio/render_sfx.py`), decoded into 44.1 kHz stereo PCM with a
//!   pure-Rust procedural fallback if an asset pack is absent.
//! - Music (BGM): 5 seamless-loop 48 kHz `.ogg` tracks under `assets/audio/bgm/` (Welcome theme +
//!   4 Chapter 1 spatial zones), driven by a strict non-overlapping sequential fade engine
//!   (fade-out to complete silence -> brief breath -> fade-in) with smooth ducking and live
//!   enable/volume control.
//! - Valley Ambience & Periodic Sweeping Breeze: Style C procedural stereo beds.

use raylib_sys as ffi;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Sfx {
    Jump,
    DoubleJump,
    Land,
    SwitchElem,
    WaterDrop,
    MorphWater,
    WindWhoosh,
    SprintBurst,
    Footstep,
    EarthRoll,
    FireIgnite,
    BlazeRoar,
    EarthThud,
    MudSquelch,
    CeramicBake,
    LearnChord,
    ShapePlace,
    MudCollapse,
    SwitchClick,
    UiConfirm,
    NpcCheer,
    BossCore,
    StageClear,
    StoneRoll,
    LogSeesaw,
    ClearTwigs,
    SluiceOpen,
    ObstacleSmash,
    FragilePillar,
    StandingStone,
    WaterBarrier,
    SquishBoing,
    SporeBounce,
    BeetleStun,
    BeetleKick,
    BeetleGrab,
    BurrBudBump,
    BurrBudBloom,
    LanternIgnite,
    MotePickup,
    TrialGate,
    CliffDrop,
    /// Wordless warm vocal hums ("嗯~") for Water Spirit Mother & Hero dialogue cutscenes.
    MotherHumSoft,
    MotherHumWarm,
    MotherHumHappy,
    HeroHum,
    HeroHumHappy,
    /// One of the five moss chime pads, `0..5`: gong, shang, jue, zhi, yu on D.
    PadTone(u8),
    /// The rescued droplet landing in the corner, `0..15`: one pentatonic step up each time.
    Droplet(u8),
}

/// D major pentatonic, the scale of every tuned effect.
const PENTATONIC: [f32; 5] = [293.66, 329.63, 369.99, 440.00, 493.88];

/// Pitch of a tuned effect in Hz.
fn pitch(s: Sfx) -> Option<f32> {
    match s {
        Sfx::PadTone(n) => Some(PENTATONIC[n as usize % 5] * 2.0),
        Sfx::Droplet(n) => Some(PENTATONIC[n as usize % 5] * (1 << (n / 5).min(2)) as f32),
        _ => None,
    }
}

/// Relative path below `assets/` for earshot-rendered `.ogg` SFX.
fn asset_name(s: Sfx) -> Option<&'static str> {
    Some(match s {
        // First jump reuses the finalized DoubleJump scheme.
        Sfx::Jump | Sfx::DoubleJump => "audio/sfx/jump.ogg",
        Sfx::Land => "audio/sfx/land_soft.ogg",
        Sfx::WaterDrop => "audio/sfx/water_splash.ogg",
        Sfx::SprintBurst => "audio/sfx/sprint_burst.ogg",
        Sfx::Footstep => "audio/sfx/footstep.ogg",
        Sfx::EarthRoll => "audio/sfx/earth_roll.ogg",
        Sfx::SwitchElem => "audio/sfx/morph_ink.ogg",
        Sfx::MorphWater => "audio/sfx/morph_water.ogg",
        Sfx::WindWhoosh => "audio/sfx/morph_wind.ogg",
        Sfx::FireIgnite => "audio/sfx/morph_fire.ogg",
        Sfx::EarthThud => "audio/sfx/morph_earth.ogg",
        Sfx::SquishBoing => "audio/sfx/mushroom_bounce.ogg",
        Sfx::SporeBounce => "audio/sfx/spore_bounce.ogg",
        Sfx::BeetleStun => "audio/sfx/beetle_stun.ogg",
        Sfx::BeetleKick => "audio/sfx/beetle_kick.ogg",
        Sfx::BeetleGrab => "audio/sfx/beetle_grab.ogg",
        Sfx::BurrBudBump => "audio/sfx/burr_bud_bump.ogg",
        Sfx::BurrBudBloom => "audio/sfx/burr_bud_bloom.ogg",
        Sfx::LanternIgnite => "audio/sfx/lantern_ignite.ogg",
        Sfx::LogSeesaw => "audio/sfx/log_lever.ogg",
        Sfx::ClearTwigs => "audio/sfx/clear_twigs.ogg",
        Sfx::SluiceOpen => "audio/sfx/sluice_open.ogg",
        Sfx::StoneRoll => "audio/sfx/boulder_roll.ogg",
        Sfx::ObstacleSmash => "audio/sfx/obstacle_smash.ogg",
        Sfx::FragilePillar => "audio/sfx/fragile_pillar.ogg",
        Sfx::StandingStone => "audio/sfx/chime_pillar.ogg",
        Sfx::WaterBarrier => "audio/sfx/water_barrier.ogg",
        Sfx::MotePickup => "audio/sfx/mote_pickup.ogg",
        Sfx::NpcCheer => "audio/sfx/sprite_rescue.ogg",
        Sfx::TrialGate => "audio/sfx/trial_gate.ogg",
        Sfx::LearnChord => "audio/sfx/milestone_chord.ogg",
        Sfx::StageClear => "audio/sfx/stage_clear.ogg",
        Sfx::SwitchClick => "audio/sfx/ui_cursor_click.ogg",
        Sfx::UiConfirm => "audio/sfx/ui_confirm_travel.ogg",
        Sfx::PadTone(0) => "audio/sfx/pad_tone_0.ogg",
        Sfx::PadTone(1) => "audio/sfx/pad_tone_1.ogg",
        Sfx::PadTone(2) => "audio/sfx/pad_tone_2.ogg",
        Sfx::PadTone(3) => "audio/sfx/pad_tone_3.ogg",
        Sfx::PadTone(4) => "audio/sfx/pad_tone_4.ogg",
        Sfx::Droplet(0) => "audio/sfx/droplet_0.ogg",
        Sfx::Droplet(1) => "audio/sfx/droplet_1.ogg",
        Sfx::Droplet(2) => "audio/sfx/droplet_2.ogg",
        Sfx::Droplet(3) => "audio/sfx/droplet_3.ogg",
        Sfx::Droplet(4) => "audio/sfx/droplet_4.ogg",
        Sfx::Droplet(5) => "audio/sfx/droplet_5.ogg",
        Sfx::Droplet(6) => "audio/sfx/droplet_6.ogg",
        Sfx::Droplet(7) => "audio/sfx/droplet_7.ogg",
        Sfx::Droplet(8) => "audio/sfx/droplet_8.ogg",
        Sfx::Droplet(9) => "audio/sfx/droplet_9.ogg",
        Sfx::Droplet(10) => "audio/sfx/droplet_10.ogg",
        Sfx::Droplet(11) => "audio/sfx/droplet_11.ogg",
        Sfx::Droplet(12) => "audio/sfx/droplet_12.ogg",
        Sfx::Droplet(13) => "audio/sfx/droplet_13.ogg",
        Sfx::Droplet(14) => "audio/sfx/droplet_14.ogg",
        _ => return None,
    })
}

const ALL: [Sfx; 67] = [
    Sfx::Jump,
    Sfx::DoubleJump,
    Sfx::Land,
    Sfx::SwitchElem,
    Sfx::WaterDrop,
    Sfx::MorphWater,
    Sfx::WindWhoosh,
    Sfx::SprintBurst,
    Sfx::Footstep,
    Sfx::EarthRoll,
    Sfx::FireIgnite,
    Sfx::BlazeRoar,
    Sfx::EarthThud,
    Sfx::MudSquelch,
    Sfx::CeramicBake,
    Sfx::LearnChord,
    Sfx::ShapePlace,
    Sfx::MudCollapse,
    Sfx::SwitchClick,
    Sfx::UiConfirm,
    Sfx::NpcCheer,
    Sfx::BossCore,
    Sfx::StageClear,
    Sfx::StoneRoll,
    Sfx::LogSeesaw,
    Sfx::ClearTwigs,
    Sfx::SluiceOpen,
    Sfx::ObstacleSmash,
    Sfx::FragilePillar,
    Sfx::StandingStone,
    Sfx::WaterBarrier,
    Sfx::SquishBoing,
    Sfx::SporeBounce,
    Sfx::BeetleStun,
    Sfx::BeetleKick,
    Sfx::BeetleGrab,
    Sfx::BurrBudBump,
    Sfx::BurrBudBloom,
    Sfx::LanternIgnite,
    Sfx::MotePickup,
    Sfx::TrialGate,
    Sfx::CliffDrop,
    Sfx::MotherHumSoft,
    Sfx::MotherHumWarm,
    Sfx::MotherHumHappy,
    Sfx::HeroHum,
    Sfx::HeroHumHappy,
    Sfx::PadTone(0),
    Sfx::PadTone(1),
    Sfx::PadTone(2),
    Sfx::PadTone(3),
    Sfx::PadTone(4),
    Sfx::Droplet(0),
    Sfx::Droplet(1),
    Sfx::Droplet(2),
    Sfx::Droplet(3),
    Sfx::Droplet(4),
    Sfx::Droplet(5),
    Sfx::Droplet(6),
    Sfx::Droplet(7),
    Sfx::Droplet(8),
    Sfx::Droplet(9),
    Sfx::Droplet(10),
    Sfx::Droplet(11),
    Sfx::Droplet(12),
    Sfx::Droplet(13),
    Sfx::Droplet(14),
];

/// Place of an effect in `ALL`, and in the loaded sounds.
fn slot(s: Sfx) -> Option<usize> {
    ALL.iter().position(|&x| x == s)
}

const RATE: u32 = 44_100;
const SR: f32 = 44_100.0;

/// Decode an `.ogg` sound effect from `assets/` into 44.1 kHz stereo `i16` PCM (CPU-only, no audio device needed).
fn load_ogg_pcm(rel_path: &str) -> Option<Vec<i16>> {
    let path = crate::assets::find(rel_path)?;
    let cpath = std::ffi::CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let mut wave = unsafe { ffi::LoadWave(cpath.as_ptr()) };
    if wave.data.is_null() || wave.frameCount == 0 {
        return None;
    }
    unsafe {
        if wave.sampleRate != RATE || wave.sampleSize != 16 || wave.channels != 2 {
            ffi::WaveFormat(&mut wave, RATE as i32, 16, 2);
        }
        let len = (wave.frameCount as usize).saturating_mul(2);
        let out = if !wave.data.is_null() && len > 0 {
            std::slice::from_raw_parts(wave.data.cast::<i16>(), len).to_vec()
        } else {
            Vec::new()
        };
        ffi::UnloadWave(wave);
        (!out.is_empty()).then_some(out)
    }
}

/// Load the finalized earshot `.ogg` asset for `s`, falling back to procedural synthesis if absent.
fn effect_pcm(s: Sfx) -> Vec<i16> {
    asset_name(s)
        .and_then(load_ogg_pcm)
        .unwrap_or_else(|| samples(s))
}

/// All built-in seamless-loop BGM tracks (Welcome Screen + 4 Chapter 1 spatial zones).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgmTrack {
    Welcome,
    Ch1Sanctuary,
    Ch1West,
    Ch1Nw,
    Ch1East,
}

impl BgmTrack {
    pub const ALL: [Self; 5] = [
        Self::Welcome,
        Self::Ch1Sanctuary,
        Self::Ch1West,
        Self::Ch1Nw,
        Self::Ch1East,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Ch1Sanctuary => 1,
            Self::Ch1West => 2,
            Self::Ch1Nw => 3,
            Self::Ch1East => 4,
        }
    }

    pub const fn asset_path(self) -> &'static str {
        match self {
            Self::Welcome => "audio/bgm/bgm_welcome.ogg",
            Self::Ch1Sanctuary => "audio/bgm/bgm_ch1_sanctuary.ogg",
            Self::Ch1West => "audio/bgm/bgm_ch1_west_creek.ogg",
            Self::Ch1Nw => "audio/bgm/bgm_ch1_nw_ruins.ogg",
            Self::Ch1East => "audio/bgm/bgm_ch1_east_alpine.ogg",
        }
    }
}

/// Master headroom so calibrated -18..-19.6 LUFS BGM sits warmly beneath interaction SFX.
const BGM_MASTER_GAIN: f32 = 0.88;

/// Strict non-overlapping sequential BGM fader:
/// old track always fades completely to silence (`0.0`) and waits a brief breath before the next
/// track begins fading in, guaranteeing zero musical overlap on every scene or zone transition.
#[derive(Clone, Debug)]
struct BgmFader {
    enabled: bool,
    volume: f32,
    current: Option<BgmTrack>,
    env: f32,
    breath: f32,
    duck: f32,
}

impl Default for BgmFader {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.80,
            current: None,
            env: 0.0,
            breath: 0.0,
            duck: 1.0,
        }
    }
}

impl BgmFader {
    /// Advance by `dt` seconds. Returns `(active_track, gain, just_started_track)`.
    fn step(
        &mut self,
        target: Option<BgmTrack>,
        muted: bool,
        target_duck: f32,
        fade_out_secs: f32,
        breath_secs: f32,
        fade_in_secs: f32,
        dt: f32,
    ) -> (Option<BgmTrack>, f32, bool) {
        let dt = dt.clamp(0.0, 0.1);
        let effective_target = if self.enabled && !muted { target } else { None };
        let duck_goal = target_duck.clamp(0.0, 1.0);
        self.duck += (duck_goal - self.duck) * (1.0 - (-4.5 * dt).exp());

        let mut just_started = false;
        if self.current != effective_target {
            if self.current.is_some() && self.env > 0.0 {
                self.env = (self.env - dt / fade_out_secs.max(0.05)).max(0.0);
                if self.env <= 0.0 {
                    self.current = None;
                    self.breath = if effective_target.is_some() {
                        breath_secs.max(0.0)
                    } else {
                        0.0
                    };
                }
            } else {
                self.current = None;
                self.env = 0.0;
                if effective_target.is_some() {
                    if self.breath > 0.0 {
                        self.breath = (self.breath - dt).max(0.0);
                    }
                    if self.breath <= 0.0 {
                        self.current = effective_target;
                        self.env = (dt / fade_in_secs.max(0.05)).min(1.0);
                        just_started = true;
                    }
                } else {
                    self.breath = 0.0;
                }
            }
        } else if self.current.is_some() {
            self.breath = 0.0;
            self.env = (self.env + dt / fade_in_secs.max(0.05)).min(1.0);
        } else {
            self.env = 0.0;
            self.breath = 0.0;
        }

        let gain = if self.current.is_some() {
            smoothstep(0.0, 1.0, self.env) * self.duck * self.volume.clamp(0.0, 1.0) * BGM_MASTER_GAIN
        } else {
            0.0
        };
        (self.current, gain, just_started)
    }
}

/// Sentinel index indicating `Sounds::custom_bgm` is currently playing.
const CUSTOM_BGM_SLOT: usize = usize::MAX;

pub struct Sounds {
    sounds: Vec<ffi::Sound>,
    ambient: Option<ffi::Sound>,
    breeze: Option<ffi::Sound>,
    bgm_streams: [Option<ffi::Music>; 5],
    custom_bgm: Option<ffi::Music>,
    playing_bgm_slot: Option<usize>,
    bgm_fader: BgmFader,
    bgm_active_gain: f32,
    ambient_vol: f32,
    pub muted: bool,
}

/// Everything that sounds in the valley, ready to load.
pub struct Score {
    effects: Vec<Vec<i16>>,
    breeze: Vec<i16>,
    ambient: Vec<i16>,
}

pub fn compose() -> Score {
    // Run the two long procedural beds in parallel with sequential OGG decoding so raylib's
    // C wave loader is never invoked concurrently across threads.
    let mut parts: Vec<Vec<Vec<i16>>> = crate::jobs::all(3, |k| match k {
        0 => vec![ambient_samples()],
        1 => vec![breeze_samples()],
        _ => ALL.iter().map(|&s| effect_pcm(s)).collect(),
    });
    let effects = parts.pop().expect("effects");
    let breeze = parts.pop().expect("breeze").pop().expect("breeze pcm");
    let ambient = parts.pop().expect("ambient").pop().expect("ambient pcm");
    Score { effects, breeze, ambient }
}

fn load_music_file(path: &std::path::Path) -> Option<ffi::Music> {
    if !path.is_file() {
        return None;
    }
    let cpath = std::ffi::CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let mut music = unsafe { ffi::LoadMusicStream(cpath.as_ptr()) };
    if unsafe { ffi::IsMusicValid(music) } {
        music.looping = true;
        Some(music)
    } else {
        None
    }
}

/// Incremental main-thread audio loader so opening 57 SFX buffers + 5 OGG BGM streams never drops
/// frames on the Welcome Screen or White Loading Screen.
pub struct SoundLoader {
    score: Score,
    bgm_path: Option<String>,
    sounds: Vec<ffi::Sound>,
    ambient: Option<ffi::Sound>,
    breeze: Option<ffi::Sound>,
    bgm_streams: [Option<ffi::Music>; 5],
    custom_bgm: Option<ffi::Music>,
    next_bgm: usize,
    next_sfx: usize,
    loaded_beds: bool,
}

impl SoundLoader {
    pub fn new(score: Score, bgm_path: Option<&str>) -> Self {
        let cap = score.effects.len();
        Self {
            score,
            bgm_path: bgm_path.map(str::to_string),
            sounds: Vec::with_capacity(cap),
            ambient: None,
            breeze: None,
            bgm_streams: [None; 5],
            custom_bgm: None,
            next_bgm: 0,
            next_sfx: 0,
            loaded_beds: false,
        }
    }

    /// Advances audio device registration within `budget_ms`. Returns `Some(Sounds)` once finished.
    pub fn step(mut self, budget_ms: f32) -> Result<Sounds, Self> {
        let start = std::time::Instant::now();
        let over = || start.elapsed().as_secs_f32() * 1000.0 >= budget_ms;
        // 1. Open one OGG BGM stream at a time (Welcome track first).
        while self.next_bgm < BgmTrack::ALL.len() {
            let i = self.next_bgm;
            self.bgm_streams[i] = crate::assets::find(BgmTrack::ALL[i].asset_path())
                .and_then(|p| load_music_file(&p));
            self.next_bgm += 1;
            if over() {
                return Err(self);
            }
        }
        if let Some(path) = self.bgm_path.take() {
            self.custom_bgm = load_music_file(std::path::Path::new(&path));
            if over() {
                return Err(self);
            }
        }
        // 2. Mount ambient + breeze beds.
        if !self.loaded_beds {
            self.ambient = Some(load_stereo_wave(&self.score.ambient));
            self.breeze = Some(load_stereo_wave(&self.score.breeze));
            self.loaded_beds = true;
            if over() {
                return Err(self);
            }
        }
        // 3. Mount SFX waves in small batches.
        while self.next_sfx < self.score.effects.len() {
            self.sounds.push(load_stereo_wave(&self.score.effects[self.next_sfx]));
            self.next_sfx += 1;
            if self.next_sfx % 4 == 0 && over() {
                return Err(self);
            }
        }
        Ok(Sounds {
            sounds: self.sounds,
            ambient: self.ambient,
            breeze: self.breeze,
            bgm_streams: self.bgm_streams,
            custom_bgm: self.custom_bgm,
            playing_bgm_slot: None,
            bgm_fader: BgmFader::default(),
            bgm_active_gain: 0.0,
            ambient_vol: 0.0,
            muted: false,
        })
    }
}

impl Sounds {
    /// Loads sound effects, valley air bed, sweeping breeze, built-in seamless `.ogg` BGM tracks,
    /// and an optional CLI `--bgm` override stream.
    pub fn new(score: Score, bgm_path: Option<&str>) -> Self {
        let mut loader = SoundLoader::new(score, bgm_path);
        loop {
            match loader.step(10_000.0) {
                Ok(s) => return s,
                Err(next) => loader = next,
            }
        }
    }

    pub fn begin_load(score: Score, bgm_path: Option<&str>) -> SoundLoader {
        SoundLoader::new(score, bgm_path)
    }

    pub fn set_bgm_settings(&mut self, enabled: bool, volume: f32) {
        self.bgm_fader.enabled = enabled;
        self.bgm_fader.volume = volume.clamp(0.0, 1.0);
    }

    pub fn play(&self, s: Sfx) {
        if self.muted {
            return;
        }
        if let Some(&snd) = slot(s).and_then(|i| self.sounds.get(i)) {
            unsafe { ffi::PlaySound(snd) };
        }
    }

    fn stop_active_bgm_stream(&mut self) {
        if let Some(slot) = self.playing_bgm_slot.take() {
            let stream = if slot == CUSTOM_BGM_SLOT {
                self.custom_bgm
            } else {
                self.bgm_streams.get(slot).copied().flatten()
            };
            if let Some(m) = stream {
                unsafe {
                    if ffi::IsMusicStreamPlaying(m) {
                        ffi::StopMusicStream(m);
                    }
                }
            }
        }
    }

    /// Drive BGM playback with strict non-overlapping sequential fade-out -> breath -> fade-in.
    /// `target = None` fades the current track cleanly down to silence.
    pub fn update_bgm(
        &mut self,
        target: Option<BgmTrack>,
        duck: f32,
        fade_out_secs: f32,
        breath_secs: f32,
        fade_in_secs: f32,
        dt: f32,
    ) {
        let (active, gain, just_started) = self.bgm_fader.step(
            target,
            self.muted,
            duck,
            fade_out_secs,
            breath_secs,
            fade_in_secs,
            dt,
        );

        let desired_slot = active.and_then(|track| {
            if self.custom_bgm.is_some() && track != BgmTrack::Welcome {
                Some(CUSTOM_BGM_SLOT)
            } else {
                self.bgm_streams[track.index()].map(|_| track.index())
            }
        });

        if desired_slot != self.playing_bgm_slot {
            self.stop_active_bgm_stream();
        }

        let Some(slot) = desired_slot else {
            self.bgm_active_gain = 0.0;
            return;
        };

        let Some(music) = (if slot == CUSTOM_BGM_SLOT {
            self.custom_bgm
        } else {
            self.bgm_streams[slot]
        }) else {
            self.bgm_active_gain = 0.0;
            return;
        };

        self.bgm_active_gain = gain;
        unsafe {
            if just_started || self.playing_bgm_slot != Some(slot) {
                ffi::StopMusicStream(music);
                ffi::SetMusicVolume(music, gain);
                ffi::PlayMusicStream(music);
                self.playing_bgm_slot = Some(slot);
            } else {
                ffi::SetMusicVolume(music, gain);
                if !ffi::IsMusicStreamPlaying(music) && gain > 0.001 {
                    ffi::PlayMusicStream(music);
                }
            }
            ffi::UpdateMusicStream(music);
        }
    }

    /// Maintain the subtle procedural valley air bed (automatically softened while BGM is playing,
    /// and rising softly if BGM is muted/disabled so the valley still breathes).
    #[allow(dead_code)]
    pub fn update_ambience(&mut self, active: bool, target_vol: f32, dt: f32) {
        let bgm_presence = (self.bgm_active_gain / 0.35).clamp(0.0, 1.0);
        let mix_scale = 0.85 * (1.0 - 0.72 * bgm_presence);
        let goal = if self.muted || !active {
            0.0
        } else {
            (target_vol * mix_scale).clamp(0.0, 1.0)
        };
        let rate = if goal > self.ambient_vol { 0.85 } else { 2.2 };
        self.ambient_vol += (goal - self.ambient_vol) * (1.0 - (-rate * dt).exp());

        let Some(amb) = self.ambient else {
            return;
        };
        unsafe {
            if self.ambient_vol > 0.005 {
                ffi::SetSoundVolume(amb, self.ambient_vol);
                if !ffi::IsSoundPlaying(amb) {
                    ffi::PlaySound(amb);
                }
            } else if ffi::IsSoundPlaying(amb) {
                ffi::StopSound(amb);
            }
        }
    }

    /// Trigger the 7.4s Style-C sweeping stereo meadow breeze + harp petals shimmer.
    #[allow(dead_code)]
    pub fn play_breeze(&self, vol: f32) {
        if self.muted {
            return;
        }
        if let Some(brz) = self.breeze {
            unsafe {
                ffi::SetSoundVolume(brz, vol.clamp(0.0, 1.0));
                ffi::PlaySound(brz);
            }
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        self.stop_active_bgm_stream();
        for s in self.sounds.drain(..) {
            unsafe { ffi::UnloadSound(s) };
        }
        if let Some(amb) = self.ambient.take() {
            unsafe { ffi::UnloadSound(amb) };
        }
        if let Some(brz) = self.breeze.take() {
            unsafe { ffi::UnloadSound(brz) };
        }
        for slot in &mut self.bgm_streams {
            if let Some(bgm) = slot.take() {
                unsafe { ffi::UnloadMusicStream(bgm) };
            }
        }
        if let Some(bgm) = self.custom_bgm.take() {
            unsafe { ffi::UnloadMusicStream(bgm) };
        }
    }
}

fn load_stereo_wave(interleaved_pcm: &[i16]) -> ffi::Sound {
    let mut data = interleaved_pcm.to_vec();
    let wave = ffi::Wave {
        frameCount: (data.len() / 2) as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 2,
        data: data.as_mut_ptr().cast(),
    };
    unsafe { ffi::LoadSoundFromWave(wave) }
}

// ---------- Pure-Rust Stereo DSP Primitives ----------

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }
    fn uniform(&mut self) -> f32 {
        (self.next_u32() as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next_u32() as f32 / u32::MAX as f32) * (hi - lo)
    }
}

#[derive(Default)]
struct PinkNoise {
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
}
impl PinkNoise {
    fn next(&mut self, rng: &mut Rng) -> f32 {
        let w = rng.uniform();
        self.b0 = 0.99886 * self.b0 + w * 0.0555179;
        self.b1 = 0.99332 * self.b1 + w * 0.0750759;
        self.b2 = 0.96900 * self.b2 + w * 0.1538520;
        self.b3 = 0.86650 * self.b3 + w * 0.3104856;
        self.b4 = 0.55000 * self.b4 + w * 0.5329522;
        self.b5 = -0.7616 * self.b5 - w * 0.0168980;
        let out = self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + w * 0.5362;
        self.b6 = w * 0.115926;
        out * 0.11
    }
}

#[derive(Default, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}
impl Biquad {
    fn set_lp(&mut self, freq: f32, q: f32) {
        let f = freq.clamp(20.0, SR * 0.45);
        let w = TAU * f / SR;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q.max(0.2));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - c) * 0.5) / a0;
        self.b1 = (1.0 - c) / a0;
        self.b2 = ((1.0 - c) * 0.5) / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
    fn set_hp(&mut self, freq: f32, q: f32) {
        let f = freq.clamp(20.0, SR * 0.45);
        let w = TAU * f / SR;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q.max(0.2));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + c) * 0.5) / a0;
        self.b1 = -(1.0 + c) / a0;
        self.b2 = ((1.0 + c) * 0.5) / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
    fn set_bp(&mut self, freq: f32, q: f32) {
        let f = freq.clamp(25.0, SR * 0.45);
        let w = TAU * f / SR;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q.max(0.2));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

struct StereoBuf {
    l: Vec<f32>,
    r: Vec<f32>,
}
impl StereoBuf {
    fn new(secs: f32) -> Self {
        let n = (secs * SR).round() as usize;
        Self {
            l: vec![0.0; n],
            r: vec![0.0; n],
        }
    }
    fn len(&self) -> usize {
        self.l.len()
    }
    fn add_pan(&mut self, idx: usize, sample: f32, pan: f32) {
        if idx >= self.l.len() {
            return;
        }
        let p = (pan.clamp(-1.0, 1.0) + 1.0) * 0.5 * (PI * 0.5);
        self.l[idx] += sample * p.cos();
        self.r[idx] += sample * p.sin();
    }
    fn apply_valley_reverb(&mut self, wet: f32, decay: f32, damp: f32) {
        if wet <= 0.001 {
            return;
        }
        let comb_l = [1557usize, 1891, 2267, 2713];
        let comb_r = [1609usize, 1933, 2311, 2767];
        let n = self.len();
        let mut wl = vec![0.0f32; n];
        let mut wr = vec![0.0f32; n];
        for (&dl, &dr) in comb_l.iter().zip(comb_r.iter()) {
            let mut bl = vec![0.0f32; dl];
            let mut br = vec![0.0f32; dr];
            let mut fl = 0.0f32;
            let mut fr = 0.0f32;
            let mut il = 0usize;
            let mut ir = 0usize;
            for i in 0..n {
                let yl = bl[il];
                fl = fl * damp + yl * (1.0 - damp);
                bl[il] = self.l[i] + fl * decay;
                wl[i] += yl * 0.25;
                il = (il + 1) % dl;

                let yr = br[ir];
                fr = fr * damp + yr * (1.0 - damp);
                br[ir] = self.r[i] + fr * decay;
                wr[i] += yr * 0.25;
                ir = (ir + 1) % dr;
            }
        }
        for d in [347usize, 113] {
            let mut al = vec![0.0f32; d];
            let mut ar = vec![0.0f32; d];
            let mut idx = 0usize;
            for i in 0..n {
                let dl = al[idx];
                let xl = wl[i];
                wl[i] = dl - 0.5 * xl;
                al[idx] = xl + 0.5 * dl;

                let dr = ar[idx];
                let xr = wr[i];
                wr[i] = dr - 0.5 * xr;
                ar[idx] = xr + 0.5 * dr;
                idx = (idx + 1) % d;
            }
        }
        for i in 0..n {
            self.l[i] = self.l[i] * (1.0 - wet * 0.28) + (wl[i] * 0.85 + wr[i] * 0.15) * wet;
            self.r[i] = self.r[i] * (1.0 - wet * 0.28) + (wr[i] * 0.85 + wl[i] * 0.15) * wet;
        }
    }
    fn finish(mut self, target_peak: f32) -> Vec<i16> {
        let mut hpl = Biquad::default();
        let mut hpr = Biquad::default();
        hpl.set_hp(24.0, 0.707);
        hpr.set_hp(24.0, 0.707);
        let mut peak = 0.0f32;
        for i in 0..self.len() {
            self.l[i] = hpl.process(self.l[i]);
            self.r[i] = hpr.process(self.r[i]);
            peak = peak.max(self.l[i].abs()).max(self.r[i].abs());
        }
        if peak > 1e-6 {
            let gain = target_peak / peak;
            for i in 0..self.len() {
                self.l[i] = (self.l[i] * gain).tanh();
                self.r[i] = (self.r[i] * gain).tanh();
            }
        }
        let fade = (0.003 * SR) as usize;
        let n = self.len();
        for i in 0..fade.min(n / 2) {
            let g = 0.5 - 0.5 * (PI * i as f32 / fade as f32).cos();
            self.l[i] *= g;
            self.r[i] *= g;
            self.l[n - 1 - i] *= g;
            self.r[n - 1 - i] *= g;
        }
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            out.push((self.l[i].clamp(-0.999, 0.999) * 32767.0) as i16);
            out.push((self.r[i].clamp(-0.999, 0.999) * 32767.0) as i16);
        }
        out
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn add_bubble(buf: &mut StereoBuf, start_s: f32, f0: f32, rise: f32, decay: f32, amp: f32, pan: f32) {
    let start = (start_s * SR) as usize;
    let dur = (4.5 / decay).min(0.45);
    let len = (dur * SR) as usize;
    let mut phase = 0.0f32;
    for i in 0..len {
        let t = i as f32 / SR;
        let f = f0 * (1.0 + rise * t * 18.0);
        phase += TAU * f / SR;
        let atk = smoothstep(0.0, 0.0025, t);
        let env = atk * (-t * decay).exp();
        let s = (phase.sin() + 0.14 * (phase * 2.02).sin() * (-t * decay * 1.8).exp()) * env * amp;
        buf.add_pan(start + i, s, pan);
    }
}

fn add_modal(buf: &mut StereoBuf, start_s: f32, f0: f32, modes: &[(f32, f32, f32)], amp: f32, pan: f32, rng: &mut Rng) {
    let start = (start_s * SR) as usize;
    let max_dur = modes
        .iter()
        .map(|&(_, _, d)| 5.2 / d.max(1.0))
        .fold(0.2f32, f32::max)
        .min(2.4);
    let len = (max_dur * SR) as usize;
    let mut lp = Biquad::default();
    lp.set_lp((f0 * 2.8).min(3800.0), 0.8);
    for i in 0..len {
        let t = i as f32 / SR;
        let atk = smoothstep(0.0, 0.0022, t);
        let mut s = 0.0f32;
        for &(r, a, d) in modes {
            s += (TAU * f0 * r * t).sin() * a * (-t * d).exp();
        }
        if t < 0.018 {
            s += lp.process(rng.uniform()) * (-t * 190.0).exp() * 0.22;
        }
        buf.add_pan(start + i, s * atk * amp, pan);
    }
}

fn add_harp_pluck(buf: &mut StereoBuf, start_s: f32, freq: f32, damp: f32, amp: f32, pan: f32, rng: &mut Rng) {
    let start = (start_s * SR) as usize;
    let delay_len = ((SR / freq).round() as usize).max(16);
    let mut ring = vec![0.0f32; delay_len];
    let mut exc_lp = Biquad::default();
    exc_lp.set_lp((freq * 3.2).clamp(900.0, 4200.0), 0.7);
    for (k, slot) in ring.iter_mut().enumerate() {
        let u = k as f32 / delay_len as f32;
        *slot = exc_lp.process(rng.uniform()) * 0.65 + (PI * u).sin() * 0.35;
    }
    let dur = (2.8 * (440.0 / freq).sqrt()).clamp(1.1, 3.2);
    let len = (dur * SR) as usize;
    let mut idx = 0usize;
    let mut prev = 0.0f32;
    for i in 0..len {
        let cur = ring[idx];
        let next_idx = (idx + 1) % delay_len;
        let filtered = (cur * 0.52 + ring[next_idx] * 0.48) * damp;
        let warm = filtered * 0.78 + prev * 0.22;
        prev = warm;
        ring[idx] = warm;
        let t = i as f32 / SR;
        let env = smoothstep(0.0, 0.004, t) * (1.0 - smoothstep(dur - 0.15, dur, t));
        buf.add_pan(start + i, cur * env * amp, pan);
        idx = next_idx;
    }
}

fn add_noise_burst(
    buf: &mut StereoBuf,
    start_s: f32,
    dur: f32,
    f_start: f32,
    f_end: f32,
    q: f32,
    amp: f32,
    pan: f32,
    rng: &mut Rng,
) {
    let start = (start_s * SR) as usize;
    let len = (dur * SR) as usize;
    let mut pink = PinkNoise::default();
    let mut bp = Biquad::default();
    for i in 0..len {
        let u = i as f32 / len.max(1) as f32;
        if i % 8 == 0 {
            bp.set_bp(f_start + (f_end - f_start) * u, q);
        }
        let env = smoothstep(0.0, 0.14, u) * (1.0 - smoothstep(0.35, 1.0, u));
        buf.add_pan(start + i, bp.process(pink.next(rng)) * env * amp, pan);
    }
}

// ---------- Approved Style C: Seamless Valley Ambience & Romantic Sweeping Breeze ----------

pub(crate) fn ambient_samples() -> Vec<i16> {
    // Pure, serene natural open-valley air bed: ZERO background water drips, ZERO chords/pads.
    let mut rng = Rng::new(0xC303_77A3 ^ 0x4444);
    let loop_sec = 8.0f32;
    let xfade_sec = 1.6f32;
    let mut raw = StereoBuf::new(loop_sec + xfade_sec);
    let n = raw.len();

    let mut pink_l = PinkNoise::default();
    let mut pink_r = PinkNoise::default();
    let mut hp_l = Biquad::default();
    let mut hp_r = Biquad::default();
    let mut lp_l = Biquad::default();
    let mut lp_r = Biquad::default();
    let mut air_l = Biquad::default();
    let mut air_r = Biquad::default();
    hp_l.set_hp(165.0, 0.707);
    hp_r.set_hp(165.0, 0.707);

    for i in 0..n {
        let t = i as f32 / SR;
        let breath_l = 0.5 + 0.5 * (TAU * t / loop_sec + 0.4).sin();
        let breath_r = 0.5 + 0.5 * (TAU * t / loop_sec + 1.9).sin();
        if i % 32 == 0 {
            let lp_f = 640.0 + 180.0 * breath_l;
            lp_l.set_lp(lp_f, 0.65);
            lp_r.set_lp(lp_f * (0.94 + 0.12 * breath_r), 0.65);
            air_l.set_bp(2600.0, 0.75);
            air_r.set_bp(2820.0, 0.75);
        }
        let pl = hp_l.process(pink_l.next(&mut rng));
        let pr = hp_r.process(pink_r.next(&mut rng));
        raw.l[i] = lp_l.process(pl) * (0.28 + 0.10 * breath_l) + air_l.process(pl) * 0.04;
        raw.r[i] = lp_r.process(pr) * (0.28 + 0.10 * breath_r) + air_r.process(pr) * 0.04;
    }
    raw.apply_valley_reverb(0.32, 0.56, 0.52);

    let loop_n = (loop_sec * SR) as usize;
    let xf_n = (xfade_sec * SR) as usize;
    let mut out = StereoBuf::new(loop_sec);
    for i in 0..loop_n {
        if i < xf_n {
            let u = i as f32 / xf_n as f32;
            let a = (u * PI * 0.5).sin();
            let b = (u * PI * 0.5).cos();
            out.l[i] = raw.l[i] * a + raw.l[loop_n + i] * b;
            out.r[i] = raw.r[i] * a + raw.r[loop_n + i] * b;
        } else {
            out.l[i] = raw.l[i];
            out.r[i] = raw.r[i];
        }
    }
    out.finish(0.30)
}

pub(crate) fn breeze_samples() -> Vec<i16> {
    let mut rng = Rng::new(0xC303_77A3 ^ 0x5555);
    let dur = 7.4f32;
    let mut buf = StereoBuf::new(dur);
    let n = buf.len();

    let mut pink_l = PinkNoise::default();
    let mut pink_r = PinkNoise::default();
    let mut pink_g = PinkNoise::default();
    let mut hp_l = Biquad::default();
    let mut hp_r = Biquad::default();
    let mut silk_l = Biquad::default();
    let mut silk_r = Biquad::default();
    let mut grass_hp = Biquad::default();
    let mut grass_lp_l = Biquad::default();
    let mut grass_lp_r = Biquad::default();
    hp_l.set_hp(240.0, 0.65);
    hp_r.set_hp(240.0, 0.65);
    grass_hp.set_hp(2100.0, 0.707);

    for i in 0..n {
        let t = i as f32 / SR;
        let rise = smoothstep(0.20, 2.35, t);
        let fall = 1.0 - smoothstep(3.0, 7.1, t);
        let gust = (rise * fall).powf(1.25);
        let eddy = 0.84 + 0.16 * (TAU * 0.48 * t + 0.4).sin() + 0.07 * (TAU * 1.15 * t).cos();
        let g = gust * eddy;

        let pan = 0.68 - 1.36 * smoothstep(0.5, 5.9, t);
        let p_ang = (pan.clamp(-1.0, 1.0) + 1.0) * 0.5 * (PI * 0.5);
        let (gl, gr) = (p_ang.cos(), p_ang.sin());

        if i % 16 == 0 {
            let f_silk = 520.0 + 1150.0 * g;
            let f_grass = 3400.0 + 2100.0 * g;
            silk_l.set_lp(f_silk, 0.62);
            silk_r.set_lp(f_silk * 1.06, 0.62);
            grass_lp_l.set_lp(f_grass, 0.70);
            grass_lp_r.set_lp(f_grass * 0.94, 0.70);
        }

        let pl = hp_l.process(pink_l.next(&mut rng));
        let pr = hp_r.process(pink_r.next(&mut rng));
        let pg = grass_hp.process(pink_g.next(&mut rng));
        let grass_env = (smoothstep(0.60, 2.65, t) * (1.0 - smoothstep(3.2, 6.8, t))).powf(1.15);
        let flutter_l = 0.72 + 0.28 * (TAU * 3.8 * t + 0.5 * (t * 1.7).sin()).sin();
        let flutter_r = 0.72 + 0.28 * (TAU * 4.3 * t + 1.9 + 0.5 * (t * 1.5).cos()).sin();

        let air_l = silk_l.process(pl) * 0.24 * g;
        let air_r = silk_r.process(pr) * 0.24 * g;
        let leaf_l = grass_lp_l.process(pg) * grass_env * flutter_l * 0.14;
        let leaf_r = grass_lp_r.process(pg * 0.6 + pr * 0.4) * grass_env * flutter_r * 0.14;

        buf.l[i] = (air_l + leaf_l) * (0.45 + 0.75 * gl);
        buf.r[i] = (air_r + leaf_r) * (0.45 + 0.75 * gr);
    }

    // Pure natural sweeping valley wind & tall-grass rustle (no musical BGM/harp overlay).
    buf.apply_valley_reverb(0.38, 0.62, 0.48);
    buf.finish(0.54)
}

// ---------- Approved Style A (Jump/Land) + Style B (Pure Tactile Nature Foley) ----------

pub(crate) fn samples(s: Sfx) -> Vec<i16> {
    let seed = slot(s).unwrap_or(ALL.len()) as u64;
    let mut rng = Rng::new(0xE1E3_4711 ^ seed.wrapping_mul(0x9E37_79B9));
    match s {
        // Style A: Organic Kalimba & Soft Gel Jump
        Sfx::Jump => {
            let mut buf = StereoBuf::new(0.42);
            let mut phase = 0.0f32;
            for i in 0..(0.24 * SR) as usize {
                let t = i as f32 / SR;
                let f = 145.0 + 195.0 * (1.0 - (-t * 16.0).exp());
                phase += TAU * f / SR;
                let env = smoothstep(0.0, 0.009, t) * (-t * 14.5).exp();
                let x = (phase.sin() * 0.75 + (phase * 2.0).sin() * 0.16 * (-t * 24.0).exp()) * env * 0.58;
                buf.add_pan(i, x, -0.04);
            }
            add_modal(&mut buf, 0.012, 587.33, &[(1.0, 1.0, 9.5), (2.76, 0.22, 22.0)], 0.36, 0.05, &mut rng);
            add_noise_burst(&mut buf, 0.0, 0.11, 900.0, 1900.0, 1.3, 0.14, 0.0, &mut rng);
            buf.apply_valley_reverb(0.18, 0.42, 0.55);
            buf.finish(0.84)
        }
        // Style A: Organic Kalimba Double-Jump
        Sfx::DoubleJump => {
            let mut buf = StereoBuf::new(0.46);
            let mut phase = 0.0f32;
            for i in 0..(0.22 * SR) as usize {
                let t = i as f32 / SR;
                let f = 210.0 + 260.0 * (1.0 - (-t * 18.0).exp());
                phase += TAU * f / SR;
                let env = smoothstep(0.0, 0.007, t) * (-t * 15.0).exp();
                buf.add_pan(i, phase.sin() * env * 0.45, 0.03);
            }
            add_modal(&mut buf, 0.008, 739.99, &[(1.0, 0.9, 10.0), (2.76, 0.18, 24.0)], 0.30, -0.10, &mut rng);
            add_modal(&mut buf, 0.052, 880.00, &[(1.0, 1.0, 8.2), (2.76, 0.20, 20.0)], 0.36, 0.12, &mut rng);
            add_noise_burst(&mut buf, 0.01, 0.16, 1200.0, 2900.0, 1.5, 0.20, 0.0, &mut rng);
            buf.apply_valley_reverb(0.22, 0.48, 0.52);
            buf.finish(0.84)
        }
        // Style A: Soft Cushioned Turf Landing
        Sfx::Land => {
            let mut buf = StereoBuf::new(0.32);
            let mut phase = 0.0f32;
            for i in 0..(0.18 * SR) as usize {
                let t = i as f32 / SR;
                let f = 148.0 * (-t * 9.0).exp() + 56.0;
                phase += TAU * f / SR;
                let env = smoothstep(0.0, 0.005, t) * (-t * 21.0).exp();
                buf.add_pan(i, phase.sin() * env * 0.65, 0.0);
            }
            add_noise_burst(&mut buf, 0.0, 0.15, 1100.0, 2300.0, 1.0, 0.32, -0.08, &mut rng);
            add_modal(&mut buf, 0.01, 293.66, &[(1.0, 0.6, 16.0)], 0.16, 0.06, &mut rng);
            buf.apply_valley_reverb(0.14, 0.35, 0.62);
            buf.finish(0.76)
        }
        // Style B: Pure Tactile Nature Puddle Splash
        Sfx::WaterDrop => {
            let mut buf = StereoBuf::new(0.62);
            let mut phase = 0.0f32;
            for i in 0..(0.16 * SR) as usize {
                let t = i as f32 / SR;
                let f = 135.0 * (-t * 10.0).exp() + 62.0;
                phase += TAU * f / SR;
                let env = smoothstep(0.0, 0.004, t) * (-t * 20.0).exp();
                buf.add_pan(i, phase.sin() * env * 0.44, 0.0);
            }
            add_noise_burst(&mut buf, 0.0, 0.28, 1200.0, 4200.0, 0.85, 0.54, -0.14, &mut rng);
            add_noise_burst(&mut buf, 0.02, 0.25, 1900.0, 4600.0, 0.95, 0.45, 0.18, &mut rng);
            for k in 0..5 {
                let ts = 0.02 + k as f32 * 0.038 + rng.range(0.0, 0.015);
                add_bubble(&mut buf, ts, rng.range(480.0, 1450.0), 0.65, rng.range(16.0, 26.0), 0.22, rng.range(-0.4, 0.4));
            }
            buf.apply_valley_reverb(0.14, 0.38, 0.60);
            buf.finish(0.84)
        }
        // Style B: Raw Granite Stone Roll & Settle
        Sfx::StoneRoll => {
            let mut buf = StereoBuf::new(1.25);
            let mut pink = PinkNoise::default();
            let mut lp = Biquad::default();
            let mut bp = Biquad::default();
            lp.set_lp(220.0, 0.9);
            bp.set_bp(780.0, 1.5);
            for i in 0..(0.74 * SR) as usize {
                let t = i as f32 / SR;
                let u = t / 0.74;
                let roll_env = smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.75, 1.0, u));
                let bump = 0.55 + 0.45 * (TAU * (5.5 + 4.5 * u) * t + 0.8 * (t * 17.0).sin()).sin().abs();
                let n = pink.next(&mut rng);
                let x = (lp.process(n) * 0.95 + bp.process(n) * 0.38) * bump * roll_env * 1.05;
                buf.add_pan(i, x, -0.25 + 0.50 * u);
            }
            let settle_s = 0.70f32;
            let st = (settle_s * SR) as usize;
            let mut phase = 0.0f32;
            for k in 0..(0.32 * SR) as usize {
                let t = k as f32 / SR;
                phase += TAU * (92.0 * (-t * 11.0).exp() + 44.0) / SR;
                let env = smoothstep(0.0, 0.004, t) * (-t * 14.0).exp();
                buf.add_pan(st + k, phase.sin() * env * 0.78, 0.18);
            }
            add_noise_burst(&mut buf, settle_s, 0.22, 420.0, 1100.0, 1.1, 0.45, 0.18, &mut rng);
            add_modal(&mut buf, settle_s, 168.0, &[(1.0, 0.8, 18.0), (2.14, 0.45, 28.0), (3.47, 0.25, 40.0)], 0.34, 0.18, &mut rng);
            add_modal(&mut buf, settle_s + 0.11, 620.0, &[(1.0, 0.6, 38.0), (2.3, 0.3, 55.0)], 0.16, 0.35, &mut rng);
            add_modal(&mut buf, settle_s + 0.19, 790.0, &[(1.0, 0.5, 42.0)], 0.11, 0.42, &mut rng);
            buf.apply_valley_reverb(0.14, 0.36, 0.65);
            buf.finish(0.86)
        }
        // Style B: Authentic Mossy Hollow-Log Seesaw Creak & Timber Settle
        Sfx::LogSeesaw => {
            let mut buf = StereoBuf::new(0.95);
            let mut bp1 = Biquad::default();
            let mut bp2 = Biquad::default();
            bp1.set_bp(245.0, 7.5);
            bp2.set_bp(540.0, 6.5);
            let mut accum = 0.0f32;
            for i in (0.04 * SR) as usize..(0.50 * SR) as usize {
                let u = (i as f32 / SR - 0.04) / 0.46;
                let env = smoothstep(0.0, 0.18, u) * (1.0 - smoothstep(0.72, 1.0, u));
                accum += (54.0 - 26.0 * u) / SR;
                let pulse = if accum >= 1.0 {
                    accum -= 1.0;
                    0.9 + 0.2 * rng.uniform()
                } else {
                    0.0
                };
                let creak = (bp1.process(pulse) * 0.72 + bp2.process(pulse) * 0.45) * env * 1.05;
                buf.add_pan(i, creak, -0.15 + 0.30 * u);
            }
            add_modal(&mut buf, 0.52, 155.0, &[(1.0, 1.0, 16.0), (1.88, 0.62, 24.0), (3.42, 0.24, 38.0)], 0.68, 0.10, &mut rng);
            add_noise_burst(&mut buf, 0.52, 0.12, 320.0, 900.0, 1.2, 0.32, 0.12, &mut rng);
            buf.apply_valley_reverb(0.12, 0.34, 0.65);
            buf.finish(0.84)
        }
        // Style B: Dormant Standing Stone Raw Hollow Knock & Dry Dust
        Sfx::StandingStone => {
            let mut buf = StereoBuf::new(1.55);
            add_modal(&mut buf, 0.0, 215.0, &[(1.0, 1.0, 11.5), (1.73, 0.55, 17.0), (2.86, 0.32, 26.0)], 0.68, 0.0, &mut rng);
            add_noise_burst(&mut buf, 0.05, 0.26, 1800.0, 4200.0, 1.4, 0.16, 0.15, &mut rng);
            buf.apply_valley_reverb(0.22, 0.46, 0.62);
            buf.finish(0.82)
        }
        // Style B: Dewling Wet Leaf Unfurl + Droplet Shake + Joyful Mossy Hops
        Sfx::NpcCheer => {
            let mut buf = StereoBuf::new(0.85);
            add_noise_burst(&mut buf, 0.0, 0.12, 1800.0, 4800.0, 1.3, 0.44, 0.0, &mut rng);
            add_bubble(&mut buf, 0.04, 1150.0, 0.45, 22.0, 0.22, -0.25);
            add_bubble(&mut buf, 0.09, 1480.0, 0.40, 24.0, 0.18, 0.28);
            add_bubble(&mut buf, 0.15, 920.0, 0.55, 18.0, 0.28, -0.18);
            add_bubble(&mut buf, 0.22, 1340.0, 0.48, 22.0, 0.24, 0.22);
            for &(ts, pan) in &[(0.18, -0.12), (0.36, 0.12)] {
                add_modal(&mut buf, ts, 210.0, &[(1.0, 0.8, 26.0)], 0.34, pan, &mut rng);
                add_noise_burst(&mut buf, ts, 0.09, 1600.0, 3200.0, 1.2, 0.24, pan, &mut rng);
            }
            buf.apply_valley_reverb(0.14, 0.36, 0.60);
            buf.finish(0.84)
        }
        // Style B: Damp Gel Squeeze & Realistic Elastic Rebound at Narrow Fissure
        Sfx::SquishBoing => {
            let mut buf = StereoBuf::new(0.72);
            let mut ph1 = 0.0f32;
            for i in 0..(0.23 * SR) as usize {
                let t = i as f32 / SR;
                let u = t / 0.23;
                let f = 195.0 - 75.0 * smoothstep(0.0, 1.0, u) + 18.0 * (TAU * 22.0 * t).sin();
                ph1 += TAU * f / SR;
                let env = smoothstep(0.0, 0.18, u) * (1.0 - smoothstep(0.78, 1.0, u));
                buf.add_pan(i, (ph1.sin() * 0.75 + (ph1 * 2.0).sin() * 0.18) * env * 0.44, -0.05);
            }
            add_noise_burst(&mut buf, 0.02, 0.18, 420.0, 980.0, 2.2, 0.24, 0.0, &mut rng);
            let pop_s = 0.21f32;
            let st = (pop_s * SR) as usize;
            let mut ph2 = 0.0f32;
            for k in 0..(0.22 * SR) as usize {
                let t = k as f32 / SR;
                let f = 120.0 + 115.0 * (1.0 - (-t * 22.0).exp()) * (-t * 6.0).exp();
                ph2 += TAU * f / SR;
                let env = smoothstep(0.0, 0.006, t) * (-t * 16.5).exp();
                buf.add_pan(st + k, ph2.sin() * env * 0.65, 0.04);
            }
            add_noise_burst(&mut buf, pop_s, 0.16, 750.0, 1950.0, 1.6, 0.36, 0.06, &mut rng);
            add_bubble(&mut buf, pop_s + 0.015, 340.0, 0.45, 19.0, 0.26, 0.08);
            buf.apply_valley_reverb(0.12, 0.34, 0.64);
            buf.finish(0.84)
        }
        // Style B: Authentic Water Droplet Hitting Hollow Dry Cedar Log with Valley Echo
        Sfx::CliffDrop => {
            let mut buf = StereoBuf::new(2.25);
            add_bubble(&mut buf, 0.0, 640.0, 0.72, 15.5, 0.64, 0.0);
            add_modal(&mut buf, 0.008, 312.0, &[(1.0, 1.0, 4.8), (1.94, 0.46, 8.2), (3.18, 0.22, 16.0)], 0.48, 0.0, &mut rng);
            add_noise_burst(&mut buf, 0.0, 0.04, 1800.0, 3400.0, 1.8, 0.16, 0.0, &mut rng);
            buf.apply_valley_reverb(0.42, 0.68, 0.52);
            buf.finish(0.84)
        }
        // Fallback synthesis for dedicated earshot interaction variants when assets are absent
        Sfx::MorphWater | Sfx::SluiceOpen | Sfx::BurrBudBloom | Sfx::WaterBarrier => samples(Sfx::WaterDrop),
        Sfx::SprintBurst => samples(Sfx::WindWhoosh),
        Sfx::Footstep => samples(Sfx::Land),
        Sfx::EarthRoll | Sfx::ObstacleSmash | Sfx::FragilePillar | Sfx::ClearTwigs => samples(Sfx::EarthThud),
        Sfx::SporeBounce | Sfx::BeetleStun | Sfx::BeetleKick | Sfx::BeetleGrab | Sfx::BurrBudBump => {
            samples(Sfx::SquishBoing)
        }
        Sfx::LanternIgnite => samples(Sfx::FireIgnite),
        Sfx::MotePickup => samples(Sfx::Droplet(7)),
        Sfx::TrialGate | Sfx::UiConfirm => samples(Sfx::StandingStone),
        // Moss chime pads: a struck stone bar with a soft water ring around it
        Sfx::PadTone(_) => {
            let f = pitch(s).unwrap_or(PENTATONIC[0]);
            let mut buf = StereoBuf::new(1.35);
            add_modal(&mut buf, 0.0, f, &[(1.0, 1.0, 4.4), (2.0, 0.16, 7.5), (2.76, 0.20, 13.0), (5.4, 0.07, 30.0)], 0.62, 0.0, &mut rng);
            add_modal(&mut buf, 0.0, f * 0.5, &[(1.0, 0.28, 8.0)], 0.40, 0.0, &mut rng);
            add_bubble(&mut buf, 0.03, f * 0.75, 0.25, 26.0, 0.12, 0.2);
            buf.apply_valley_reverb(0.34, 0.58, 0.46);
            buf.finish(0.82)
        }
        // Rescued droplet landing in the corner: a plip and a clear bell on its own note
        Sfx::Droplet(_) => {
            let f = pitch(s).unwrap_or(PENTATONIC[0]);
            let mut buf = StereoBuf::new(1.0);
            add_bubble(&mut buf, 0.0, f * 0.5, 0.8, 22.0, 0.26, -0.08);
            add_modal(&mut buf, 0.02, f, &[(1.0, 1.0, 5.6), (2.0, 0.22, 9.0), (3.0, 0.07, 15.0)], 0.56, 0.06, &mut rng);
            buf.apply_valley_reverb(0.32, 0.56, 0.46);
            buf.finish(0.80)
        }
        // Remaining shared elemental & UI cues upgraded to warm 44.1 kHz Stereo natural synthesis
        Sfx::SwitchElem => {
            let mut buf = StereoBuf::new(0.28);
            add_modal(&mut buf, 0.0, 440.0, &[(1.0, 1.0, 16.0), (2.76, 0.22, 28.0)], 0.45, 0.0, &mut rng);
            add_noise_burst(&mut buf, 0.0, 0.09, 1200.0, 2600.0, 1.5, 0.18, 0.0, &mut rng);
            buf.apply_valley_reverb(0.18, 0.40, 0.55);
            buf.finish(0.74)
        }
        Sfx::WindWhoosh => {
            let mut buf = StereoBuf::new(0.48);
            add_noise_burst(&mut buf, 0.0, 0.42, 520.0, 1950.0, 1.3, 0.55, -0.15, &mut rng);
            add_noise_burst(&mut buf, 0.04, 0.36, 1600.0, 3400.0, 1.5, 0.28, 0.15, &mut rng);
            buf.apply_valley_reverb(0.26, 0.50, 0.50);
            buf.finish(0.76)
        }
        Sfx::FireIgnite => {
            let mut buf = StereoBuf::new(0.36);
            add_noise_burst(&mut buf, 0.0, 0.26, 380.0, 2400.0, 0.9, 0.60, 0.0, &mut rng);
            add_modal(&mut buf, 0.01, 180.0, &[(1.0, 0.8, 12.0)], 0.35, 0.0, &mut rng);
            buf.apply_valley_reverb(0.18, 0.42, 0.55);
            buf.finish(0.80)
        }
        Sfx::BlazeRoar => {
            let mut buf = StereoBuf::new(0.55);
            add_noise_burst(&mut buf, 0.0, 0.48, 220.0, 1600.0, 0.8, 0.72, -0.1, &mut rng);
            add_noise_burst(&mut buf, 0.03, 0.42, 950.0, 3200.0, 1.0, 0.45, 0.1, &mut rng);
            buf.apply_valley_reverb(0.22, 0.46, 0.58);
            buf.finish(0.82)
        }
        Sfx::EarthThud => {
            let mut buf = StereoBuf::new(0.38);
            let mut phase = 0.0f32;
            for i in 0..(0.26 * SR) as usize {
                let t = i as f32 / SR;
                phase += TAU * (112.0 * (-t * 12.0).exp() + 46.0) / SR;
                let env = smoothstep(0.0, 0.004, t) * (-t * 15.0).exp();
                buf.add_pan(i, phase.sin() * env * 0.82, 0.0);
            }
            add_noise_burst(&mut buf, 0.0, 0.18, 320.0, 980.0, 1.0, 0.42, 0.0, &mut rng);
            buf.apply_valley_reverb(0.14, 0.36, 0.65);
            buf.finish(0.86)
        }
        Sfx::MudSquelch => {
            let mut buf = StereoBuf::new(0.34);
            add_bubble(&mut buf, 0.0, 210.0, 0.35, 14.0, 0.55, -0.08);
            add_bubble(&mut buf, 0.06, 290.0, 0.42, 16.0, 0.42, 0.08);
            add_noise_burst(&mut buf, 0.0, 0.22, 520.0, 1450.0, 1.5, 0.34, 0.0, &mut rng);
            buf.apply_valley_reverb(0.12, 0.32, 0.66);
            buf.finish(0.80)
        }
        Sfx::CeramicBake => {
            let mut buf = StereoBuf::new(0.45);
            add_modal(&mut buf, 0.0, 1174.66, &[(1.0, 1.0, 10.0), (1.92, 0.45, 16.0)], 0.52, 0.0, &mut rng);
            add_noise_burst(&mut buf, 0.0, 0.10, 1800.0, 4000.0, 1.2, 0.22, 0.0, &mut rng);
            buf.apply_valley_reverb(0.24, 0.48, 0.50);
            buf.finish(0.80)
        }
        Sfx::LearnChord => {
            // Ethereal meadow harp & kalimba bloom when unlocking a new elemental form!
            let mut buf = StereoBuf::new(1.45);
            let notes = [(0.0, 293.66, -0.30), (0.08, 440.0, -0.10), (0.16, 587.33, 0.12), (0.25, 739.99, 0.30), (0.35, 880.0, 0.0)];
            for &(ts, f, pan) in &notes {
                add_harp_pluck(&mut buf, ts, f, 0.9968, 0.34, pan, &mut rng);
                add_modal(&mut buf, ts, f, &[(1.0, 0.7, 4.5), (2.0, 0.18, 8.0)], 0.22, pan, &mut rng);
            }
            buf.apply_valley_reverb(0.42, 0.66, 0.42);
            buf.finish(0.84)
        }
        Sfx::ShapePlace => {
            let mut buf = StereoBuf::new(0.28);
            add_modal(&mut buf, 0.0, 220.0, &[(1.0, 0.9, 15.0), (1.85, 0.38, 22.0)], 0.56, 0.0, &mut rng);
            add_noise_burst(&mut buf, 0.0, 0.12, 420.0, 1100.0, 1.2, 0.26, 0.0, &mut rng);
            buf.apply_valley_reverb(0.14, 0.36, 0.62);
            buf.finish(0.80)
        }
        Sfx::MudCollapse => {
            let mut buf = StereoBuf::new(0.44);
            add_noise_burst(&mut buf, 0.0, 0.36, 260.0, 1100.0, 0.9, 0.62, 0.0, &mut rng);
            add_bubble(&mut buf, 0.04, 190.0, 0.25, 11.0, 0.45, -0.15);
            add_bubble(&mut buf, 0.12, 240.0, 0.30, 14.0, 0.32, 0.15);
            buf.apply_valley_reverb(0.16, 0.40, 0.64);
            buf.finish(0.82)
        }
        Sfx::SwitchClick => {
            let mut buf = StereoBuf::new(0.22);
            add_modal(&mut buf, 0.0, 587.33, &[(1.0, 0.9, 22.0)], 0.42, -0.06, &mut rng);
            add_modal(&mut buf, 0.055, 880.0, &[(1.0, 1.0, 18.0)], 0.45, 0.06, &mut rng);
            buf.apply_valley_reverb(0.16, 0.38, 0.55);
            buf.finish(0.74)
        }
        Sfx::BossCore => {
            let mut buf = StereoBuf::new(1.10);
            for &(ts, f, pan) in &[(0.0, 293.66, -0.22), (0.09, 440.0, 0.0), (0.18, 587.33, 0.22), (0.28, 880.0, 0.0)] {
                add_modal(&mut buf, ts, f, &[(1.0, 1.0, 4.2), (1.5, 0.25, 6.5)], 0.38, pan, &mut rng);
            }
            buf.apply_valley_reverb(0.38, 0.62, 0.46);
            buf.finish(0.82)
        }
        Sfx::StageClear => {
            let mut buf = StereoBuf::new(1.75);
            let chord = [
                (0.00, 293.66, -0.35),
                (0.10, 440.00, -0.18),
                (0.20, 587.33, 0.0),
                (0.32, 739.99, 0.18),
                (0.44, 880.00, 0.35),
                (0.58, 1174.66, 0.0),
            ];
            for &(ts, f, pan) in &chord {
                add_harp_pluck(&mut buf, ts, f, 0.9972, 0.32, pan, &mut rng);
                add_modal(&mut buf, ts, f, &[(1.0, 0.6, 3.6)], 0.20, pan, &mut rng);
            }
            buf.apply_valley_reverb(0.46, 0.70, 0.40);
            buf.finish(0.84)
        }
        // Wordless warm formant vocal hums ("嗯~" / "嗯!") for Water Spirit Mother & Ink Hero dialogue
        Sfx::MotherHumSoft => synth_hum(
            &[(0.0, 0.44, 252.0, 236.0, 282.0, 0.85)],
            360.0,
            1080.0,
            1750.0,
            0.34,
            -0.06,
            0.82,
            false,
            &mut rng,
        ),
        Sfx::MotherHumWarm => synth_hum(
            &[
                (0.0, 0.22, 266.0, 246.0, 252.0, 0.78),
                (0.24, 0.30, 286.0, 262.0, 274.0, 0.90),
            ],
            350.0,
            1040.0,
            1700.0,
            0.36,
            -0.04,
            0.84,
            false,
            &mut rng,
        ),
        Sfx::MotherHumHappy => synth_hum(
            &[(0.0, 0.48, 270.0, 312.0, 352.0, 0.95)],
            390.0,
            1160.0,
            1950.0,
            0.38,
            0.0,
            0.86,
            true,
            &mut rng,
        ),
        Sfx::HeroHum => synth_hum(
            &[(0.0, 0.22, 430.0, 515.0, 488.0, 0.88)],
            520.0,
            1420.0,
            2350.0,
            0.22,
            0.08,
            0.80,
            false,
            &mut rng,
        ),
        Sfx::HeroHumHappy => synth_hum(
            &[
                (0.0, 0.14, 445.0, 510.0, 495.0, 0.80),
                (0.17, 0.19, 505.0, 585.0, 620.0, 0.94),
            ],
            540.0,
            1480.0,
            2450.0,
            0.24,
            0.08,
            0.82,
            false,
            &mut rng,
        ),
    }
}

/// Pure-Rust soft closed-mouth formant vocal hum ("嗯~") synthesizer with warm harmonic glottal
/// source, dual nasal/chest formant resonators, natural vibrato, and gentle valley reverb.
fn synth_hum(
    syllables: &[(f32, f32, f32, f32, f32, f32)],
    f1_hz: f32,
    f2_hz: f32,
    lp_hz: f32,
    reverb_wet: f32,
    pan: f32,
    gain: f32,
    shimmer: bool,
    rng: &mut Rng,
) -> Vec<i16> {
    let total = syllables
        .iter()
        .map(|&(t0, dur, ..)| t0 + dur)
        .fold(0.0_f32, f32::max)
        + 0.36;
    let mut buf = StereoBuf::new(total);
    for &(t0, dur, f_start, f_mid, f_end, amp) in syllables {
        let start_i = (t0 * SR) as usize;
        let len_i = (dur * SR) as usize;
        let mut f1 = Biquad::default();
        let mut f2 = Biquad::default();
        let mut lp = Biquad::default();
        f1.set_bp(f1_hz, 2.3);
        f2.set_bp(f2_hz, 3.1);
        lp.set_lp(lp_hz, 0.70);
        let mut phase = 0.0_f32;
        for k in 0..len_i {
            let u = k as f32 / len_i.max(1) as f32;
            let t = k as f32 / SR;
            let f0 = if u < 0.5 {
                let s = smoothstep(0.0, 0.5, u);
                f_start + (f_mid - f_start) * s
            } else {
                let s = smoothstep(0.5, 1.0, u);
                f_mid + (f_end - f_mid) * s
            };
            let vib = 1.0 + 0.011 * (TAU * 5.3 * t).sin() * smoothstep(0.15, 0.45, u);
            phase += TAU * (f0 * vib) / SR;
            // Soft closed-mouth glottal hum harmonics + tiny breath warmth
            let glottal = phase.sin()
                + 0.48 * (phase * 2.0).sin()
                + 0.24 * (phase * 3.0).sin()
                + 0.10 * (phase * 4.0).sin()
                + 0.04 * (phase * 5.0).sin()
                + 0.015 * rng.uniform();
            let voiced = f1.process(glottal) * 1.45 + f2.process(glottal) * 0.52 + glottal * 0.28;
            let warm = lp.process(voiced);
            let env = smoothstep(0.0, 0.14, u) * (1.0 - smoothstep(0.72, 1.0, u));
            buf.add_pan(start_i + k, warm * env * amp * 0.62, pan);
        }
    }
    if shimmer {
        add_modal(&mut buf, 0.08, 587.33, &[(1.0, 0.45, 5.2), (2.0, 0.18, 9.0)], 0.14, -0.10, rng);
        add_modal(&mut buf, 0.18, 880.00, &[(1.0, 0.35, 6.0)], 0.12, 0.10, rng);
    }
    buf.apply_valley_reverb(reverb_wet, 0.52, 0.46);
    buf.finish(gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sfx_assets_and_synthesized_fallbacks_are_audible() {
        assert_eq!(asset_name(Sfx::Jump), asset_name(Sfx::DoubleJump), "Jump must reuse DoubleJump asset");
        for s in ALL {
            if let Some(rel) = asset_name(s) {
                assert!(crate::assets::find(rel).is_some(), "missing earshot SFX asset assets/{rel}");
                let ogg_pcm = load_ogg_pcm(rel).unwrap_or_else(|| panic!("failed to decode assets/{rel}"));
                assert!(!ogg_pcm.is_empty() && ogg_pcm.len() % 2 == 0);
                let peak = ogg_pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
                assert!(peak > 1500, "{s:?} ({rel}) peak too quiet: {peak}");
            }
            let pcm = samples(s);
            assert!(!pcm.is_empty() && pcm.len() % 2 == 0);
            let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 1500, "{s:?} fallback peak too quiet: {peak}");
        }
        for (name, pcm) in [("ambient", ambient_samples()), ("breeze", breeze_samples())] {
            assert!(!pcm.is_empty() && pcm.len() % 2 == 0);
            let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 3000, "{name} peak too quiet: {peak}");
        }
    }

    /// Strength of one frequency in a stretch of a stereo sample (Goertzel).
    fn strength(pcm: &[i16], hz: f32) -> f32 {
        let from = (0.06 * SR) as usize;
        let mono: Vec<f32> = pcm.chunks_exact(2).skip(from).take((0.40 * SR) as usize).map(|c| c[0] as f32 + c[1] as f32).collect();
        let c = 2.0 * (TAU * hz / SR).cos();
        let (mut a, mut b) = (0.0_f32, 0.0_f32);
        for (i, &x) in mono.iter().enumerate() {
            let window = (PI * i as f32 / mono.len() as f32).sin();
            (a, b) = (x * window + c * a - b, a);
        }
        (a * a + b * b - c * a * b).max(0.0).sqrt()
    }

    #[test]
    fn chime_pads_and_rescue_notes_sound_the_pentatonic_scale_in_order() {
        let scale: Vec<f32> = (0..20).map(|n| PENTATONIC[n % 5] * (1 << (n / 5)) as f32).collect();
        let heard = |s: Sfx| {
            let pcm = effect_pcm(s);
            (0..15).max_by(|&a, &b| strength(&pcm, scale[a]).total_cmp(&strength(&pcm, scale[b]))).unwrap()
        };
        let pads: Vec<usize> = (0..5).map(|n| heard(Sfx::PadTone(n))).collect();
        assert_eq!(pads, [5, 6, 7, 8, 9], "five pads, five different notes, low to high");
        let notes: Vec<usize> = (0..15).map(|n| heard(Sfx::Droplet(n))).collect();
        assert_eq!(notes, (0..15).collect::<Vec<_>>(), "each rescue sounds one step higher");
        assert!(ALL.iter().all(|&s| slot(s).is_some_and(|i| ALL[i] == s)));
    }

    #[test]
    fn all_bgm_assets_exist_and_are_valid_ogg() {
        for track in BgmTrack::ALL {
            let rel = track.asset_path();
            let path = crate::assets::find(rel).unwrap_or_else(|| panic!("missing BGM asset assets/{rel}"));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()));
            assert!(bytes.len() > 200_000, "BGM asset {rel} unexpectedly small ({} bytes)", bytes.len());
            assert_eq!(&bytes[0..4], b"OggS", "BGM asset {rel} must have OggS header");
        }
    }

    #[test]
    fn bgm_fader_switches_strictly_without_overlap_and_obeys_settings() {
        let mut fader = BgmFader::default();
        let dt = 1.0 / 60.0;

        // 1. Fade in Welcome from silence
        let mut first_gain = 0.0;
        let mut started_count = 0;
        for i in 0..90 {
            let (trk, g, started) = fader.step(Some(BgmTrack::Welcome), false, 1.0, 1.0, 0.30, 1.2, dt);
            assert_eq!(trk, Some(BgmTrack::Welcome));
            if i == 0 {
                first_gain = g;
            }
            if started {
                started_count += 1;
            }
        }
        assert_eq!(started_count, 1, "Welcome starts exactly once");
        assert!(first_gain < 0.05, "Welcome must fade in from near silence, got {first_gain}");
        assert!(fader.env > 0.99, "Welcome reached full envelope");

        // 2. Switch to Ch1Sanctuary: must fade Welcome ALL THE WAY to 0, observe silent breath, then fade in Sanctuary
        let mut saw_welcome_fading = false;
        let mut silent_ticks = 0;
        let mut saw_sanctuary_start = false;
        let mut prev_welcome_gain = f32::MAX;
        for _ in 0..240 {
            let (trk, g, started) = fader.step(Some(BgmTrack::Ch1Sanctuary), false, 1.0, 1.0, 0.30, 1.5, dt);
            match trk {
                Some(BgmTrack::Welcome) => {
                    assert!(!saw_sanctuary_start, "old track must never resume after new track starts");
                    assert!(g <= prev_welcome_gain + 1e-5, "old track must monotonically fade out");
                    prev_welcome_gain = g;
                    saw_welcome_fading = true;
                }
                None => {
                    assert_eq!(g, 0.0, "silent breath must output zero gain");
                    assert!(!saw_sanctuary_start, "breath happens strictly before new track starts");
                    silent_ticks += 1;
                }
                Some(BgmTrack::Ch1Sanctuary) => {
                    if started {
                        assert!(silent_ticks >= 15, "must pause in silence before starting new track ({silent_ticks} ticks)");
                        assert!(g < 0.05, "new track must begin fading in from near silence, got {g}");
                        saw_sanctuary_start = true;
                    }
                }
                other => panic!("unexpected track {other:?}"),
            }
        }
        assert!(saw_welcome_fading && saw_sanctuary_start && fader.env > 0.99);

        // 3. Disabling BGM fades cleanly to silence; re-enabling fades back in; volume scales gain live
        fader.enabled = false;
        for _ in 0..45 {
            fader.step(Some(BgmTrack::Ch1Sanctuary), false, 1.0, 0.4, 0.0, 0.8, dt);
        }
        let (trk, g, _) = fader.step(Some(BgmTrack::Ch1Sanctuary), false, 1.0, 0.4, 0.0, 0.8, dt);
        assert_eq!(trk, None);
        assert_eq!(g, 0.0);

        fader.enabled = true;
        fader.volume = 0.50;
        let mut last_g = 0.0;
        for _ in 0..80 {
            let (_, g, _) = fader.step(Some(BgmTrack::Ch1Sanctuary), false, 1.0, 0.4, 0.0, 0.8, dt);
            last_g = g;
        }
        assert!((last_g - 0.50 * BGM_MASTER_GAIN).abs() < 0.02, "live volume scaling mismatch: {last_g}");
    }
}
