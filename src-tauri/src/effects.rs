use crate::cab::{Biquad, Cab};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RackEffect {
    Gate,
    Compressor,
    Overdrive,
    Distortion,
    Fuzz,
    Eq,
    Chorus,
    Delay,
    Reverb,
}

const DEFAULT_RACK_ORDER: [RackEffect; 9] = [
    RackEffect::Gate,
    RackEffect::Compressor,
    RackEffect::Overdrive,
    RackEffect::Distortion,
    RackEffect::Fuzz,
    RackEffect::Eq,
    RackEffect::Chorus,
    RackEffect::Delay,
    RackEffect::Reverb,
];

fn encode_rack_order(order: [RackEffect; 9]) -> u64 {
    order.iter().enumerate().fold(0, |packed, (index, effect)| {
        packed | ((*effect as u64) << (index * 4))
    })
}

fn decode_rack_order(packed: u64) -> [RackEffect; 9] {
    std::array::from_fn(|index| DEFAULT_RACK_ORDER[((packed >> (index * 4)) & 0xf) as usize])
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EffectSettings {
    pub guitar_enabled: bool,
    pub output_level: f32,
    pub bass: f32,
    pub treble: f32,
    pub mid: f32,
    pub tight: f32,
    pub cab: bool,
    pub rack_order: [RackEffect; 9],
    pub gate: GateSettings,
    pub eq: EqSettings,
    pub compressor: CompressorSettings,
    pub overdrive: OverdriveSettings,
    pub distortion: DistortionSettings,
    pub fuzz: FuzzSettings,
    pub voice: VoiceSettings,
    pub chorus: ChorusSettings,
    pub delay: DelaySettings,
    pub reverb: ReverbSettings,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            guitar_enabled: true,
            output_level: 0.5,
            bass: 0.5,
            treble: 0.5,
            mid: 0.5,
            tight: 0.0,
            cab: false,
            rack_order: DEFAULT_RACK_ORDER,
            gate: GateSettings::default(),
            eq: EqSettings::default(),
            compressor: CompressorSettings::default(),
            overdrive: OverdriveSettings::default(),
            distortion: DistortionSettings::default(),
            fuzz: FuzzSettings::default(),
            voice: VoiceSettings::default(),
            chorus: ChorusSettings::default(),
            delay: DelaySettings::default(),
            reverb: ReverbSettings::default(),
        }
    }
}

impl EffectSettings {
    pub fn normalized(mut self) -> Result<Self, String> {
        for effect in DEFAULT_RACK_ORDER {
            if self
                .rack_order
                .iter()
                .filter(|item| **item == effect)
                .count()
                != 1
            {
                return Err("Rack order must contain each effect exactly once".to_owned());
            }
        }
        let values = [
            self.output_level,
            self.bass,
            self.treble,
            self.mid,
            self.tight,
            self.gate.threshold_db,
            self.compressor.threshold_db,
            self.compressor.ratio,
            self.overdrive.drive,
            self.overdrive.tone,
            self.overdrive.level,
            self.distortion.drive,
            self.fuzz.drive,
            self.fuzz.tone,
            self.fuzz.level,
            self.voice.tune_strength,
            self.voice.scale_root as f32,
            self.voice.scale_mode as f32,
            self.voice.input_gain,
            self.voice.output_level,
            self.voice.compression,
            self.voice.chorus.rate_hz,
            self.voice.chorus.depth,
            self.voice.chorus.mix,
            self.voice.delay.time_ms,
            self.voice.delay.feedback,
            self.voice.delay.mix,
            self.voice.reverb.room,
            self.voice.reverb.mix,
            self.chorus.rate_hz,
            self.chorus.depth,
            self.chorus.mix,
            self.delay.time_ms,
            self.delay.feedback,
            self.delay.mix,
            self.reverb.room,
            self.reverb.mix,
        ];
        if values.iter().any(|value| !value.is_finite()) {
            return Err("Effect parameters must be finite numbers".to_owned());
        }

        self.output_level = self.output_level.clamp(0.0, 1.0);
        self.bass = self.bass.clamp(0.0, 1.0);
        self.treble = self.treble.clamp(0.0, 1.0);
        self.mid = self.mid.clamp(0.0, 1.0);
        self.tight = self.tight.clamp(0.0, 1.0);
        self.gate.threshold_db = self.gate.threshold_db.clamp(-80.0, 0.0);
        self.compressor.threshold_db = self.compressor.threshold_db.clamp(-36.0, 0.0);
        self.compressor.ratio = self.compressor.ratio.clamp(1.0, 12.0);
        self.overdrive.drive = self.overdrive.drive.clamp(1.0, 30.0);
        self.overdrive.tone = self.overdrive.tone.clamp(0.0, 1.0);
        self.overdrive.level = self.overdrive.level.clamp(0.0, 2.0);
        self.distortion.drive = self.distortion.drive.clamp(1.0, 60.0);
        self.fuzz.drive = self.fuzz.drive.clamp(1.0, 30.0);
        self.fuzz.tone = self.fuzz.tone.clamp(0.0, 1.0);
        self.fuzz.level = self.fuzz.level.clamp(0.0, 2.0);
        self.voice.tune_strength = self.voice.tune_strength.clamp(0.0, 1.0);
        self.voice.scale_root = self.voice.scale_root.min(11);
        self.voice.scale_mode = self.voice.scale_mode.min(2);
        self.voice.input_gain = self.voice.input_gain.clamp(0.0, 4.0);
        self.voice.output_level = self.voice.output_level.clamp(0.0, 1.0);
        self.voice.compression = self.voice.compression.clamp(0.0, 1.0);
        self.voice.chorus.rate_hz = self.voice.chorus.rate_hz.clamp(0.1, 4.0);
        self.voice.chorus.depth = self.voice.chorus.depth.clamp(0.0, 1.0);
        self.voice.chorus.mix = self.voice.chorus.mix.clamp(0.0, 1.0);
        self.voice.delay.time_ms = self.voice.delay.time_ms.clamp(50.0, 1000.0);
        self.voice.delay.feedback = self.voice.delay.feedback.clamp(0.0, 0.85);
        self.voice.delay.mix = self.voice.delay.mix.clamp(0.0, 1.0);
        self.voice.reverb.room = self.voice.reverb.room.clamp(0.1, 0.95);
        self.voice.reverb.mix = self.voice.reverb.mix.clamp(0.0, 1.0);
        self.chorus.rate_hz = self.chorus.rate_hz.clamp(0.1, 4.0);
        self.chorus.depth = self.chorus.depth.clamp(0.0, 1.0);
        self.chorus.mix = self.chorus.mix.clamp(0.0, 1.0);
        self.delay.time_ms = self.delay.time_ms.clamp(50.0, 1000.0);
        self.delay.feedback = self.delay.feedback.clamp(0.0, 0.85);
        self.delay.mix = self.delay.mix.clamp(0.0, 1.0);
        self.reverb.room = self.reverb.room.clamp(0.1, 0.95);
        self.reverb.mix = self.reverb.mix.clamp(0.0, 1.0);
        Ok(self)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GateSettings {
    pub enabled: bool,
    pub threshold_db: f32,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -48.0,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EqSettings {
    pub enabled: bool,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompressorSettings {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -18.0,
            ratio: 4.0,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverdriveSettings {
    pub enabled: bool,
    pub drive: f32,
    pub tone: f32,
    pub level: f32,
}

impl Default for OverdriveSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            drive: 8.0,
            tone: 0.55,
            level: 0.85,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DistortionSettings {
    pub enabled: bool,
    pub drive: f32,
}

impl Default for DistortionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            drive: 5.0,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FuzzSettings {
    pub enabled: bool,
    pub drive: f32,
    pub tone: f32,
    pub level: f32,
}

impl Default for FuzzSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            drive: 12.0,
            tone: 0.7,
            level: 0.7,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VoiceSettings {
    pub enabled: bool,
    pub autotune: bool,
    pub tune_strength: f32,
    pub scale_root: u8,
    pub scale_mode: u8,
    pub input_gain: f32,
    pub output_level: f32,
    pub compression_enabled: bool,
    pub compression: f32,
    pub chorus: ChorusSettings,
    pub delay: DelaySettings,
    pub reverb: ReverbSettings,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            autotune: false,
            tune_strength: 0.8,
            scale_root: 0,
            scale_mode: 0,
            input_gain: 1.0,
            output_level: 0.7,
            compression_enabled: true,
            compression: 0.35,
            chorus: ChorusSettings::default(),
            delay: DelaySettings::default(),
            reverb: ReverbSettings::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChorusSettings {
    pub enabled: bool,
    pub rate_hz: f32,
    pub depth: f32,
    pub mix: f32,
}

impl Default for ChorusSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            rate_hz: 0.8,
            depth: 0.6,
            mix: 0.25,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DelaySettings {
    pub enabled: bool,
    pub time_ms: f32,
    pub feedback: f32,
    pub mix: f32,
}

impl Default for DelaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            time_ms: 360.0,
            feedback: 0.35,
            mix: 0.3,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReverbSettings {
    pub enabled: bool,
    pub room: f32,
    pub mix: f32,
}

impl Default for ReverbSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            room: 0.65,
            mix: 0.25,
        }
    }
}

pub struct SharedEffectSettings {
    guitar_enabled: AtomicBool,
    output_level: AtomicU32,
    bass: AtomicU32,
    treble: AtomicU32,
    mid: AtomicU32,
    tight: AtomicU32,
    cab: AtomicBool,
    rack_order: AtomicU64,
    gate_enabled: AtomicBool,
    gate_threshold_db: AtomicU32,
    eq_enabled: AtomicBool,
    compressor_enabled: AtomicBool,
    compressor_threshold_db: AtomicU32,
    compressor_ratio: AtomicU32,
    overdrive_enabled: AtomicBool,
    overdrive_drive: AtomicU32,
    overdrive_tone: AtomicU32,
    overdrive_level: AtomicU32,
    distortion_enabled: AtomicBool,
    distortion_drive: AtomicU32,
    fuzz_enabled: AtomicBool,
    fuzz_drive: AtomicU32,
    fuzz_tone: AtomicU32,
    fuzz_level: AtomicU32,
    chorus_enabled: AtomicBool,
    chorus_rate_hz: AtomicU32,
    chorus_depth: AtomicU32,
    chorus_mix: AtomicU32,
    delay_enabled: AtomicBool,
    delay_time_ms: AtomicU32,
    delay_feedback: AtomicU32,
    delay_mix: AtomicU32,
    reverb_enabled: AtomicBool,
    reverb_room: AtomicU32,
    reverb_mix: AtomicU32,
    voice: SharedVoiceSettings,
}

struct SharedVoiceSettings {
    enabled: AtomicBool,
    autotune: AtomicBool,
    tune_strength: AtomicU32,
    input_gain: AtomicU32,
    output_level: AtomicU32,
    compression_enabled: AtomicBool,
    compression: AtomicU32,
    chorus_enabled: AtomicBool,
    chorus_rate_hz: AtomicU32,
    chorus_depth: AtomicU32,
    chorus_mix: AtomicU32,
    delay_enabled: AtomicBool,
    delay_time_ms: AtomicU32,
    delay_feedback: AtomicU32,
    delay_mix: AtomicU32,
    reverb_enabled: AtomicBool,
    reverb_room: AtomicU32,
    reverb_mix: AtomicU32,
}

#[derive(Clone, Copy)]
pub struct VoiceEffectSnapshot {
    pub enabled: bool,
    pub autotune: bool,
    pub tune_strength: f32,
    pub input_gain: f32,
    pub output_level: f32,
    pub compression_enabled: bool,
    pub compression: f32,
    pub chorus_enabled: bool,
    pub chorus_rate_hz: f32,
    pub chorus_depth: f32,
    pub chorus_mix: f32,
    pub delay_enabled: bool,
    pub delay_time_ms: f32,
    pub delay_feedback: f32,
    pub delay_mix: f32,
    pub reverb_enabled: bool,
    pub reverb_room: f32,
    pub reverb_mix: f32,
}

impl SharedVoiceSettings {
    fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            autotune: AtomicBool::new(false),
            tune_strength: AtomicU32::new(0),
            input_gain: AtomicU32::new(0),
            output_level: AtomicU32::new(0),
            compression_enabled: AtomicBool::new(true),
            compression: AtomicU32::new(0),
            chorus_enabled: AtomicBool::new(false),
            chorus_rate_hz: AtomicU32::new(0),
            chorus_depth: AtomicU32::new(0),
            chorus_mix: AtomicU32::new(0),
            delay_enabled: AtomicBool::new(false),
            delay_time_ms: AtomicU32::new(0),
            delay_feedback: AtomicU32::new(0),
            delay_mix: AtomicU32::new(0),
            reverb_enabled: AtomicBool::new(false),
            reverb_room: AtomicU32::new(0),
            reverb_mix: AtomicU32::new(0),
        }
    }

    fn store(&self, settings: &VoiceSettings) {
        self.enabled.store(settings.enabled, Ordering::Relaxed);
        self.autotune.store(settings.autotune, Ordering::Relaxed);
        self.tune_strength
            .store(settings.tune_strength.to_bits(), Ordering::Relaxed);
        self.input_gain
            .store(settings.input_gain.to_bits(), Ordering::Relaxed);
        self.output_level
            .store(settings.output_level.to_bits(), Ordering::Relaxed);
        self.compression_enabled
            .store(settings.compression_enabled, Ordering::Relaxed);
        self.compression
            .store(settings.compression.to_bits(), Ordering::Relaxed);
        self.chorus_enabled
            .store(settings.chorus.enabled, Ordering::Relaxed);
        self.chorus_rate_hz
            .store(settings.chorus.rate_hz.to_bits(), Ordering::Relaxed);
        self.chorus_depth
            .store(settings.chorus.depth.to_bits(), Ordering::Relaxed);
        self.chorus_mix
            .store(settings.chorus.mix.to_bits(), Ordering::Relaxed);
        self.delay_enabled
            .store(settings.delay.enabled, Ordering::Relaxed);
        self.delay_time_ms
            .store(settings.delay.time_ms.to_bits(), Ordering::Relaxed);
        self.delay_feedback
            .store(settings.delay.feedback.to_bits(), Ordering::Relaxed);
        self.delay_mix
            .store(settings.delay.mix.to_bits(), Ordering::Relaxed);
        self.reverb_enabled
            .store(settings.reverb.enabled, Ordering::Relaxed);
        self.reverb_room
            .store(settings.reverb.room.to_bits(), Ordering::Relaxed);
        self.reverb_mix
            .store(settings.reverb.mix.to_bits(), Ordering::Relaxed);
    }

    fn snapshot(&self) -> VoiceEffectSnapshot {
        VoiceEffectSnapshot {
            enabled: self.enabled.load(Ordering::Relaxed),
            autotune: self.autotune.load(Ordering::Relaxed),
            tune_strength: load_float(&self.tune_strength),
            input_gain: load_float(&self.input_gain),
            output_level: load_float(&self.output_level),
            compression_enabled: self.compression_enabled.load(Ordering::Relaxed),
            compression: load_float(&self.compression),
            chorus_enabled: self.chorus_enabled.load(Ordering::Relaxed),
            chorus_rate_hz: load_float(&self.chorus_rate_hz),
            chorus_depth: load_float(&self.chorus_depth),
            chorus_mix: load_float(&self.chorus_mix),
            delay_enabled: self.delay_enabled.load(Ordering::Relaxed),
            delay_time_ms: load_float(&self.delay_time_ms),
            delay_feedback: load_float(&self.delay_feedback),
            delay_mix: load_float(&self.delay_mix),
            reverb_enabled: self.reverb_enabled.load(Ordering::Relaxed),
            reverb_room: load_float(&self.reverb_room),
            reverb_mix: load_float(&self.reverb_mix),
        }
    }
}

impl SharedEffectSettings {
    pub fn new(settings: &EffectSettings) -> Self {
        let shared = Self {
            guitar_enabled: AtomicBool::new(true),
            output_level: AtomicU32::new(0),
            bass: AtomicU32::new(0),
            treble: AtomicU32::new(0),
            mid: AtomicU32::new(0),
            tight: AtomicU32::new(0),
            cab: AtomicBool::new(false),
            rack_order: AtomicU64::new(encode_rack_order(DEFAULT_RACK_ORDER)),
            gate_enabled: AtomicBool::new(false),
            gate_threshold_db: AtomicU32::new(0),
            eq_enabled: AtomicBool::new(true),
            compressor_enabled: AtomicBool::new(false),
            compressor_threshold_db: AtomicU32::new(0),
            compressor_ratio: AtomicU32::new(0),
            overdrive_enabled: AtomicBool::new(false),
            overdrive_drive: AtomicU32::new(0),
            overdrive_tone: AtomicU32::new(0),
            overdrive_level: AtomicU32::new(0),
            distortion_enabled: AtomicBool::new(false),
            distortion_drive: AtomicU32::new(0),
            fuzz_enabled: AtomicBool::new(false),
            fuzz_drive: AtomicU32::new(0),
            fuzz_tone: AtomicU32::new(0),
            fuzz_level: AtomicU32::new(0),
            chorus_enabled: AtomicBool::new(false),
            chorus_rate_hz: AtomicU32::new(0),
            chorus_depth: AtomicU32::new(0),
            chorus_mix: AtomicU32::new(0),
            delay_enabled: AtomicBool::new(false),
            delay_time_ms: AtomicU32::new(0),
            delay_feedback: AtomicU32::new(0),
            delay_mix: AtomicU32::new(0),
            reverb_enabled: AtomicBool::new(false),
            reverb_room: AtomicU32::new(0),
            reverb_mix: AtomicU32::new(0),
            voice: SharedVoiceSettings::new(),
        };
        shared.store(settings);
        shared
    }

    pub fn store(&self, settings: &EffectSettings) {
        self.guitar_enabled
            .store(settings.guitar_enabled, Ordering::Relaxed);
        self.output_level
            .store(settings.output_level.to_bits(), Ordering::Relaxed);
        self.bass.store(settings.bass.to_bits(), Ordering::Relaxed);
        self.treble
            .store(settings.treble.to_bits(), Ordering::Relaxed);
        self.mid.store(settings.mid.to_bits(), Ordering::Relaxed);
        self.tight
            .store(settings.tight.to_bits(), Ordering::Relaxed);
        self.cab.store(settings.cab, Ordering::Relaxed);
        self.rack_order
            .store(encode_rack_order(settings.rack_order), Ordering::Relaxed);
        self.gate_enabled
            .store(settings.gate.enabled, Ordering::Relaxed);
        self.gate_threshold_db
            .store(settings.gate.threshold_db.to_bits(), Ordering::Relaxed);
        self.eq_enabled
            .store(settings.eq.enabled, Ordering::Relaxed);
        self.compressor_enabled
            .store(settings.compressor.enabled, Ordering::Relaxed);
        self.compressor_threshold_db.store(
            settings.compressor.threshold_db.to_bits(),
            Ordering::Relaxed,
        );
        self.compressor_ratio
            .store(settings.compressor.ratio.to_bits(), Ordering::Relaxed);
        self.overdrive_enabled
            .store(settings.overdrive.enabled, Ordering::Relaxed);
        self.overdrive_drive
            .store(settings.overdrive.drive.to_bits(), Ordering::Relaxed);
        self.overdrive_tone
            .store(settings.overdrive.tone.to_bits(), Ordering::Relaxed);
        self.overdrive_level
            .store(settings.overdrive.level.to_bits(), Ordering::Relaxed);
        self.distortion_enabled
            .store(settings.distortion.enabled, Ordering::Relaxed);
        self.distortion_drive
            .store(settings.distortion.drive.to_bits(), Ordering::Relaxed);
        self.fuzz_enabled
            .store(settings.fuzz.enabled, Ordering::Relaxed);
        self.fuzz_drive
            .store(settings.fuzz.drive.to_bits(), Ordering::Relaxed);
        self.fuzz_tone
            .store(settings.fuzz.tone.to_bits(), Ordering::Relaxed);
        self.fuzz_level
            .store(settings.fuzz.level.to_bits(), Ordering::Relaxed);
        self.chorus_enabled
            .store(settings.chorus.enabled, Ordering::Relaxed);
        self.chorus_rate_hz
            .store(settings.chorus.rate_hz.to_bits(), Ordering::Relaxed);
        self.chorus_depth
            .store(settings.chorus.depth.to_bits(), Ordering::Relaxed);
        self.chorus_mix
            .store(settings.chorus.mix.to_bits(), Ordering::Relaxed);
        self.delay_enabled
            .store(settings.delay.enabled, Ordering::Relaxed);
        self.delay_time_ms
            .store(settings.delay.time_ms.to_bits(), Ordering::Relaxed);
        self.delay_feedback
            .store(settings.delay.feedback.to_bits(), Ordering::Relaxed);
        self.delay_mix
            .store(settings.delay.mix.to_bits(), Ordering::Relaxed);
        self.reverb_enabled
            .store(settings.reverb.enabled, Ordering::Relaxed);
        self.reverb_room
            .store(settings.reverb.room.to_bits(), Ordering::Relaxed);
        self.reverb_mix
            .store(settings.reverb.mix.to_bits(), Ordering::Relaxed);
        self.voice.store(&settings.voice);
    }

    pub fn snapshot(&self) -> EffectSnapshot {
        EffectSnapshot {
            guitar_enabled: self.guitar_enabled.load(Ordering::Relaxed),
            output_level: load_float(&self.output_level),
            bass: load_float(&self.bass),
            treble: load_float(&self.treble),
            mid: load_float(&self.mid),
            tight: load_float(&self.tight),
            cab: self.cab.load(Ordering::Relaxed),
            rack_order: decode_rack_order(self.rack_order.load(Ordering::Relaxed)),
            gate_enabled: self.gate_enabled.load(Ordering::Relaxed),
            gate_threshold: 10.0_f32.powf(load_float(&self.gate_threshold_db) / 20.0),
            eq_enabled: self.eq_enabled.load(Ordering::Relaxed),
            compressor_enabled: self.compressor_enabled.load(Ordering::Relaxed),
            compressor_threshold_db: load_float(&self.compressor_threshold_db),
            compressor_ratio: load_float(&self.compressor_ratio),
            overdrive_enabled: self.overdrive_enabled.load(Ordering::Relaxed),
            overdrive_drive: load_float(&self.overdrive_drive),
            overdrive_tone: load_float(&self.overdrive_tone),
            overdrive_level: load_float(&self.overdrive_level),
            distortion_enabled: self.distortion_enabled.load(Ordering::Relaxed),
            distortion_drive: load_float(&self.distortion_drive),
            fuzz_enabled: self.fuzz_enabled.load(Ordering::Relaxed),
            fuzz_drive: load_float(&self.fuzz_drive),
            fuzz_tone: load_float(&self.fuzz_tone),
            fuzz_level: load_float(&self.fuzz_level),
            chorus_enabled: self.chorus_enabled.load(Ordering::Relaxed),
            chorus_rate_hz: load_float(&self.chorus_rate_hz),
            chorus_depth: load_float(&self.chorus_depth),
            chorus_mix: load_float(&self.chorus_mix),
            delay_enabled: self.delay_enabled.load(Ordering::Relaxed),
            delay_time_ms: load_float(&self.delay_time_ms),
            delay_feedback: load_float(&self.delay_feedback),
            delay_mix: load_float(&self.delay_mix),
            reverb_enabled: self.reverb_enabled.load(Ordering::Relaxed),
            reverb_room: load_float(&self.reverb_room),
            reverb_mix: load_float(&self.reverb_mix),
            voice: self.voice.snapshot(),
        }
    }
}

fn load_float(value: &AtomicU32) -> f32 {
    f32::from_bits(value.load(Ordering::Relaxed))
}

#[derive(Clone, Copy)]
pub struct EffectSnapshot {
    pub guitar_enabled: bool,
    output_level: f32,
    bass: f32,
    treble: f32,
    mid: f32,
    tight: f32,
    cab: bool,
    rack_order: [RackEffect; 9],
    gate_enabled: bool,
    gate_threshold: f32,
    eq_enabled: bool,
    compressor_enabled: bool,
    compressor_threshold_db: f32,
    compressor_ratio: f32,
    overdrive_enabled: bool,
    overdrive_drive: f32,
    overdrive_tone: f32,
    overdrive_level: f32,
    distortion_enabled: bool,
    distortion_drive: f32,
    fuzz_enabled: bool,
    fuzz_drive: f32,
    fuzz_tone: f32,
    fuzz_level: f32,
    chorus_enabled: bool,
    chorus_rate_hz: f32,
    chorus_depth: f32,
    chorus_mix: f32,
    delay_enabled: bool,
    delay_time_ms: f32,
    delay_feedback: f32,
    delay_mix: f32,
    reverb_enabled: bool,
    reverb_room: f32,
    reverb_mix: f32,
    pub voice: VoiceEffectSnapshot,
}

pub struct EffectsProcessor {
    cab: Cab,
    cab_mix: f32,
    mid_filter: Biquad,
    mid_value: f32,
    od_low_state: f32,
    sample_rate: f32,
    bass_smoothing: f32,
    treble_smoothing: f32,
    bass_state: f32,
    treble_state: f32,
    distortion_bass_state: f32,
    gate_envelope: f32,
    gate_gain: f32,
    gate_attack: f32,
    gate_release: f32,
    effect_mix: [f32; 9],
    effect_mix_initialized: bool,
    bypass_smoothing: f32,
    compressor_gain: f32,
    overdrive_tone_state: f32,
    fuzz_tone_state: f32,
    chorus_phase: f32,
    chorus_line: Vec<f32>,
    chorus_index: usize,
    delay_line: Vec<f32>,
    delay_index: usize,
    reverb_combs: [CombFilter; 4],
    reverb_allpasses: [AllPassFilter; 2],
}

impl EffectsProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate as f32;
        let comb_sizes = [0.0297, 0.0371, 0.0411, 0.0437];
        let allpass_sizes = [0.005, 0.0017];
        Self {
            sample_rate,
            bass_smoothing: 1.0 - (-TAU * 180.0 / sample_rate).exp(),
            treble_smoothing: 1.0 - (-TAU * 2500.0 / sample_rate).exp(),
            cab: Cab::new(sample_rate),
            cab_mix: 0.0,
            mid_filter: Biquad::peak(sample_rate, 650.0, 0.8, 0.0),
            mid_value: 0.5,
            od_low_state: 0.0,
            bass_state: 0.0,
            treble_state: 0.0,
            distortion_bass_state: 0.0,
            gate_envelope: 0.0,
            gate_gain: 1.0,
            gate_attack: 1.0 - (-1.0 / (sample_rate * 0.003)).exp(),
            gate_release: 1.0 - (-1.0 / (sample_rate * 0.05)).exp(),
            effect_mix: [0.0; 9],
            effect_mix_initialized: false,
            bypass_smoothing: 1.0 - (-1.0 / (sample_rate * 0.005)).exp(),
            compressor_gain: 1.0,
            overdrive_tone_state: 0.0,
            fuzz_tone_state: 0.0,
            chorus_phase: 0.0,
            chorus_line: vec![0.0; (sample_rate * 0.06).ceil() as usize + 2],
            chorus_index: 0,
            delay_line: vec![0.0; sample_rate as usize * 2 + 1],
            delay_index: 0,
            reverb_combs: std::array::from_fn(|index| {
                CombFilter::new((sample_rate * comb_sizes[index]) as usize)
            }),
            reverb_allpasses: std::array::from_fn(|index| {
                AllPassFilter::new((sample_rate * allpass_sizes[index]) as usize)
            }),
        }
    }

    pub fn process(&mut self, mut sample: f32, settings: EffectSnapshot) -> f32 {
        // O gabinete entra depois do último estágio de timbre/ganho.
        let cab_after = settings.rack_order.iter().rposition(|e| {
            matches!(
                e,
                RackEffect::Overdrive | RackEffect::Distortion | RackEffect::Fuzz | RackEffect::Eq
            )
        });
        for (position, effect) in settings.rack_order.into_iter().enumerate() {
            let input = sample;
            let (wet, enabled) = match effect {
                RackEffect::Gate => (self.process_gate(sample, settings), true),
                RackEffect::Compressor => (
                    self.process_compressor(
                        sample,
                        settings.compressor_threshold_db,
                        settings.compressor_ratio,
                    ),
                    settings.compressor_enabled,
                ),
                RackEffect::Overdrive => {
                    let gain = 1.0 + settings.overdrive_drive * 1.2;
                    let low_cut = 1.0 - (-TAU * 720.0 * settings.tight / self.sample_rate).exp();
                    self.od_low_state += (sample - self.od_low_state) * low_cut;
                    let shaped = if settings.tight > 0.0 {
                        sample - self.od_low_state
                    } else {
                        sample
                    };
                    let driven = (shaped * gain).tanh();
                    let cutoff_hz = 700.0 + settings.overdrive_tone * 10_500.0;
                    let smoothing = 1.0 - (-TAU * cutoff_hz / self.sample_rate).exp();
                    self.overdrive_tone_state += (driven - self.overdrive_tone_state) * smoothing;
                    (
                        self.overdrive_tone_state * settings.overdrive_level,
                        settings.overdrive_enabled,
                    )
                }
                RackEffect::Distortion => {
                    let cutoff = 100.0 + settings.tight * 500.0;
                    let smoothing = 1.0 - (-TAU * cutoff / self.sample_rate).exp();
                    self.distortion_bass_state += (sample - self.distortion_bass_state) * smoothing;
                    let gain = settings.distortion_drive;
                    (
                        ((sample - self.distortion_bass_state) * gain).tanh() / gain.sqrt().sqrt(),
                        settings.distortion_enabled,
                    )
                }
                RackEffect::Fuzz => {
                    let gain = 1.0 + settings.fuzz_drive * 2.0;
                    let bias = 0.22;
                    let driven =
                        ((sample * gain + bias).tanh() - bias.tanh()) / (1.0 - bias.tanh());
                    let cutoff_hz = 600.0 + settings.fuzz_tone * 10_400.0;
                    let smoothing = 1.0 - (-TAU * cutoff_hz / self.sample_rate).exp();
                    self.fuzz_tone_state += (driven - self.fuzz_tone_state) * smoothing;
                    (
                        self.fuzz_tone_state * settings.fuzz_level,
                        settings.fuzz_enabled,
                    )
                }
                RackEffect::Eq => {
                    self.bass_state += (sample - self.bass_state) * self.bass_smoothing;
                    self.treble_state += (sample - self.treble_state) * self.treble_smoothing;
                    let bass_gain = (settings.bass - 0.5) * 1.5;
                    let treble_gain = (settings.treble - 0.5) * 1.5;
                    let mut shaped = sample
                        + self.bass_state * bass_gain
                        + (sample - self.treble_state) * treble_gain;
                    if settings.mid != self.mid_value {
                        self.mid_value = settings.mid;
                        self.mid_filter.retune(Biquad::peak(
                            self.sample_rate,
                            650.0,
                            0.8,
                            (settings.mid - 0.5) * 24.0,
                        ));
                    }
                    if (settings.mid - 0.5).abs() > 0.001 {
                        shaped = self.mid_filter.process(shaped);
                    }
                    (shaped, settings.eq_enabled)
                }
                RackEffect::Chorus => (
                    self.process_chorus(sample, settings),
                    settings.chorus_enabled,
                ),
                RackEffect::Delay => (self.process_delay(sample, settings), settings.delay_enabled),
                RackEffect::Reverb => (
                    self.process_reverb(sample, settings),
                    settings.reverb_enabled,
                ),
            };
            let mix = &mut self.effect_mix[effect as usize];
            let target = if enabled { 1.0 } else { 0.0 };
            if self.effect_mix_initialized {
                *mix += (target - *mix) * self.bypass_smoothing;
            } else {
                *mix = target;
            }
            sample = input + (wet - input) * *mix;
            if Some(position) == cab_after {
                let target = if settings.cab { 1.0 } else { 0.0 };
                if self.effect_mix_initialized {
                    self.cab_mix += (target - self.cab_mix) * self.bypass_smoothing;
                } else {
                    self.cab_mix = target;
                }
                let speaker = self.cab.process(sample);
                sample += (speaker - sample) * self.cab_mix;
            }
        }
        self.effect_mix_initialized = true;
        soft_limit(sample * settings.output_level)
    }

    fn process_gate(&mut self, sample: f32, settings: EffectSnapshot) -> f32 {
        let level = sample.abs();
        let envelope_smoothing = if level > self.gate_envelope {
            self.gate_attack
        } else {
            self.gate_release
        };
        self.gate_envelope += (level - self.gate_envelope) * envelope_smoothing;
        let target_gain = if settings.gate_enabled && self.gate_envelope < settings.gate_threshold {
            0.0
        } else {
            1.0
        };
        let gain_smoothing = if target_gain > self.gate_gain {
            self.gate_attack
        } else {
            self.gate_release
        };
        self.gate_gain += (target_gain - self.gate_gain) * gain_smoothing;
        sample * self.gate_gain
    }

    fn process_compressor(&mut self, sample: f32, threshold_db: f32, ratio: f32) -> f32 {
        let level_db = 20.0 * sample.abs().max(1.0e-6).log10();
        let target_gain = if level_db > threshold_db {
            let compressed_db = threshold_db + (level_db - threshold_db) / ratio;
            10.0_f32.powf((compressed_db - level_db) / 20.0)
        } else {
            1.0
        };
        let smoothing = if target_gain < self.compressor_gain {
            0.08
        } else {
            0.002
        };
        self.compressor_gain += (target_gain - self.compressor_gain) * smoothing;
        sample * self.compressor_gain
    }

    fn process_chorus(&mut self, sample: f32, settings: EffectSnapshot) -> f32 {
        let center = self.sample_rate * 0.025;
        let sweep = self.sample_rate * 0.018 * settings.chorus_depth;
        let delay = center + sweep * self.chorus_phase.sin();
        let wet = read_delay(&self.chorus_line, self.chorus_index, delay);
        self.chorus_line[self.chorus_index] = sample;
        self.chorus_index = (self.chorus_index + 1) % self.chorus_line.len();
        self.chorus_phase =
            (self.chorus_phase + TAU * settings.chorus_rate_hz / self.sample_rate) % TAU;
        sample * (1.0 - settings.chorus_mix) + wet * settings.chorus_mix
    }

    fn process_delay(&mut self, sample: f32, settings: EffectSnapshot) -> f32 {
        let delay = self.sample_rate * settings.delay_time_ms / 1000.0;
        let wet = read_delay(&self.delay_line, self.delay_index, delay);
        self.delay_line[self.delay_index] = sample + wet * settings.delay_feedback;
        self.delay_index = (self.delay_index + 1) % self.delay_line.len();
        sample * (1.0 - settings.delay_mix) + wet * settings.delay_mix
    }

    fn process_reverb(&mut self, sample: f32, settings: EffectSnapshot) -> f32 {
        let feedback = 0.55 + settings.reverb_room * 0.4;
        let wet = self
            .reverb_combs
            .iter_mut()
            .map(|comb| comb.process(sample, feedback))
            .sum::<f32>()
            * 0.25;
        let wet = self
            .reverb_allpasses
            .iter_mut()
            .fold(wet, |signal, filter| filter.process(signal));
        sample * (1.0 - settings.reverb_mix) + wet * settings.reverb_mix
    }
}

pub struct RackProcessor {
    processors: [EffectsProcessor; 2],
    active: usize,
    active_order: Option<[RackEffect; 9]>,
    target_order: Option<[RackEffect; 9]>,
    fade_position: usize,
    fade_length: usize,
}

impl RackProcessor {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            processors: [
                EffectsProcessor::new(sample_rate),
                EffectsProcessor::new(sample_rate),
            ],
            active: 0,
            active_order: None,
            target_order: None,
            fade_position: 0,
            fade_length: (sample_rate as usize / 50).max(1),
        }
    }

    pub fn process(&mut self, sample: f32, settings: EffectSnapshot) -> f32 {
        let active_order = *self.active_order.get_or_insert(settings.rack_order);
        if self.target_order.is_none() && settings.rack_order != active_order {
            self.target_order = Some(settings.rack_order);
            self.fade_position = 0;
        }

        let mut active_settings = settings;
        active_settings.rack_order = active_order;
        let active_output = self.processors[self.active].process(sample, active_settings);
        let mut next_settings = settings;
        next_settings.rack_order = self.target_order.unwrap_or(active_order);
        let next_output = self.processors[1 - self.active].process(sample, next_settings);

        if let Some(target_order) = self.target_order {
            let mix = self.fade_position as f32 / self.fade_length as f32;
            let output = active_output + (next_output - active_output) * mix;
            self.fade_position += 1;
            if self.fade_position > self.fade_length {
                self.active = 1 - self.active;
                self.active_order = Some(target_order);
                self.target_order = None;
            }
            output
        } else {
            active_output
        }
    }
}

struct PsolaShifter {
    buffer: Vec<f32>,
    write_pos: usize,
    sample_rate: f32,
    window: f32,
    min_delay: f32,
    max_delay: f32,
    phase: f32,
    delay_a: f32,
    delay_b: f32,
}

impl PsolaShifter {
    fn new(sample_rate: f32) -> Self {
        let len = ((sample_rate * 0.1).ceil() as usize)
            .next_power_of_two()
            .max(4096);
        let window = (sample_rate * 0.020).clamp(256.0, (len / 2) as f32);
        let min_delay = 8.0;
        let max_delay = (len as f32) - 8.0;
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
            sample_rate,
            window,
            min_delay,
            max_delay,
            phase: 0.0,
            delay_a: min_delay + window,
            delay_b: min_delay + window * 0.5,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.phase = 0.0;
        self.delay_a = self.min_delay + self.window;
        self.delay_b = self.min_delay + self.window * 0.5;
    }

    fn push_only(&mut self, input: f32) {
        let len = self.buffer.len();
        self.buffer[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) % len;
    }

    fn process(&mut self, input: f32, semitones: f32, period_samples: f32) -> f32 {
        let write_index = self.write_pos;
        self.push_only(input);

        let ratio = 2.0_f32.powf(semitones / 12.0);
        let drift = 1.0 - ratio;

        let s_a = read_delay(&self.buffer, write_index, self.delay_a);
        let s_b = read_delay(&self.buffer, write_index, self.delay_b);
        let w_a = 0.5 - 0.5 * (TAU * self.phase).cos();
        let w_b = 1.0 - w_a;
        let output = w_a * s_a + w_b * s_b;

        if drift.abs() > 1.0e-5 {
            let prev_phase = self.phase;
            self.phase = (self.phase + drift.abs() / self.window) % 1.0;
            self.delay_a = (self.delay_a + drift).clamp(self.min_delay, self.max_delay);
            self.delay_b = (self.delay_b + drift).clamp(self.min_delay, self.max_delay);

            // Tap A crosses weight == 0 when phase wraps from <1 to >=0.
            if self.phase < prev_phase {
                self.delay_a = self.align_reset_delay(self.delay_b, write_index, drift < 0.0, period_samples);
            }
            // Tap B crosses weight == 0 when phase crosses 0.5.
            if prev_phase < 0.5 && self.phase >= 0.5 {
                self.delay_b = self.align_reset_delay(self.delay_a, write_index, drift < 0.0, period_samples);
            }
        }

        output
    }

    fn align_reset_delay(
        &self,
        reference_delay: f32,
        write_index: usize,
        pitch_up: bool,
        period_samples: f32,
    ) -> f32 {
        let target = if pitch_up {
            (reference_delay + self.window * 0.5)
                .max(self.min_delay + self.window * 1.05)
                .min(self.max_delay - 4.0)
        } else {
            (reference_delay - self.window * 0.5)
                .min(self.max_delay - self.window * 1.05)
                .max(self.min_delay + 4.0)
        };

        let period = if period_samples >= 32.0 && period_samples <= self.window * 0.75 {
            period_samples
        } else {
            self.estimate_local_period(write_index, reference_delay)
        };

        if period > 0.0 {
            let min_allowed = if pitch_up {
                self.min_delay + self.window
            } else {
                self.min_delay + 4.0
            };
            let max_allowed = if pitch_up {
                self.max_delay - 4.0
            } else {
                self.max_delay - self.window
            };
            let step = if pitch_up { period } else { -period };
            let mut best = target;
            let mut best_dist = f32::INFINITY;
            for mult in 1..=24 {
                let candidate = reference_delay + step * mult as f32;
                if candidate < min_allowed || candidate > max_allowed {
                    continue;
                }
                let dist = (candidate - target).abs();
                if dist < best_dist {
                    best = candidate;
                    best_dist = dist;
                }
            }
            best.clamp(self.min_delay, self.max_delay)
        } else {
            target.clamp(self.min_delay, self.max_delay)
        }
    }

    fn estimate_local_period(&self, write_index: usize, reference_delay: f32) -> f32 {
        let min_lag = (self.sample_rate / 700.0).floor() as usize;
        let max_lag = ((self.sample_rate / 80.0).ceil() as usize).min((self.window * 0.6) as usize);
        if max_lag <= min_lag + 4 {
            return 0.0;
        }
        let mut best_lag = 0usize;
        let mut best_err = f32::INFINITY;
        let mut energy = 0.0_f32;
        for k in 0..16 {
            let s = read_delay(&self.buffer, write_index, reference_delay + k as f32 * 2.0);
            energy += s * s;
        }
        if energy < 1.0e-5 {
            return 0.0;
        }
        for lag in (min_lag..=max_lag).step_by(2) {
            let mut err = 0.0_f32;
            for k in 0..16 {
                let a = read_delay(&self.buffer, write_index, reference_delay + k as f32 * 2.0);
                let b = read_delay(
                    &self.buffer,
                    write_index,
                    reference_delay + lag as f32 + k as f32 * 2.0,
                );
                let diff = a - b;
                err += diff * diff;
            }
            if err < best_err {
                best_err = err;
                best_lag = lag;
            }
        }
        if best_err < energy * 0.35 {
            best_lag as f32
        } else {
            0.0
        }
    }
}

pub struct VoiceProcessor {
    sample_rate: f32,
    shifter: PsolaShifter,
    autotune_active: bool,
    smoothed_correction: f32,
    fade_in_gain: f32,
    fade_in_step: f32,
    compressor_gain: f32,
    chorus_phase: f32,
    chorus_line: Vec<f32>,
    chorus_index: usize,
    delay_line: Vec<f32>,
    delay_index: usize,
    reverb_combs: [CombFilter; 4],
    reverb_allpasses: [AllPassFilter; 2],
}

impl VoiceProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate as f32;
        let comb_sizes = [0.0297, 0.0371, 0.0411, 0.0437];
        let allpass_sizes = [0.005, 0.0017];
        Self {
            sample_rate,
            shifter: PsolaShifter::new(sample_rate),
            autotune_active: false,
            smoothed_correction: 0.0,
            fade_in_gain: 0.0,
            fade_in_step: 1.0 / (sample_rate * 0.04).max(1.0),
            compressor_gain: 1.0,
            chorus_phase: 0.0,
            chorus_line: vec![0.0; (sample_rate * 0.06).ceil() as usize + 2],
            chorus_index: 0,
            delay_line: vec![0.0; sample_rate as usize * 2 + 1],
            delay_index: 0,
            reverb_combs: std::array::from_fn(|index| {
                CombFilter::new((sample_rate * comb_sizes[index]) as usize)
            }),
            reverb_allpasses: std::array::from_fn(|index| {
                AllPassFilter::new((sample_rate * allpass_sizes[index]) as usize)
            }),
        }
    }

    pub fn process(
        &mut self,
        input: f32,
        settings: VoiceEffectSnapshot,
        correction_semitones: f32,
    ) -> f32 {
        self.process_with_period(input, settings, correction_semitones, 0.0)
    }

    pub fn process_with_period(
        &mut self,
        input: f32,
        settings: VoiceEffectSnapshot,
        correction_semitones: f32,
        period_samples: f32,
    ) -> f32 {
        if !settings.enabled {
            self.autotune_active = false;
            self.smoothed_correction = 0.0;
            self.fade_in_gain = 0.0;
            self.shifter.reset();
            return 0.0;
        }

        if settings.autotune != self.autotune_active {
            if !settings.autotune {
                self.smoothed_correction = 0.0;
            }
            self.autotune_active = settings.autotune;
        }

        let clean_input = if input.is_finite() { input } else { 0.0 };
        self.fade_in_gain = (self.fade_in_gain + self.fade_in_step).min(1.0);
        let gained = soft_limit(clean_input * settings.input_gain * self.fade_in_gain);

        let safe_correction = if correction_semitones.is_finite() {
            correction_semitones
        } else {
            0.0
        };
        let safe_period = if period_samples.is_finite() {
            period_samples
        } else {
            0.0
        };

        let signal = if settings.autotune {
            let target_correction =
                (safe_correction * settings.tune_strength).clamp(-2.0, 2.0);
            let time_constant = 0.055 - settings.tune_strength * 0.043;
            let smoothing = 1.0 - (-1.0 / (self.sample_rate * time_constant)).exp();
            self.smoothed_correction += (target_correction - self.smoothed_correction) * smoothing;
            if !self.smoothed_correction.is_finite() {
                self.smoothed_correction = 0.0;
            }
            self.shifter
                .process(gained, self.smoothed_correction, safe_period)
        } else {
            self.smoothed_correction = 0.0;
            self.shifter.push_only(gained);
            gained
        };

        self.process_effects(signal, settings)
    }

    fn process_effects(&mut self, mut sample: f32, settings: VoiceEffectSnapshot) -> f32 {
        let target = if settings.compression_enabled && settings.compression > 0.0 {
            let level = sample.abs();
            let threshold = 0.35;
            let ratio = 1.0 + settings.compression * 7.0;
            if level > threshold {
                (threshold + (level - threshold) / ratio) / level
            } else {
                1.0
            }
        } else {
            1.0
        };
        let smoothing = if target < self.compressor_gain {
            0.08
        } else {
            0.002
        };
        self.compressor_gain += (target - self.compressor_gain) * smoothing;
        sample *= self.compressor_gain;

        if settings.chorus_enabled {
            let center = self.sample_rate * 0.025;
            let sweep = self.sample_rate * 0.018 * settings.chorus_depth;
            let delay = center + sweep * self.chorus_phase.sin();
            let wet = read_delay(&self.chorus_line, self.chorus_index, delay);
            self.chorus_line[self.chorus_index] = sample;
            self.chorus_index = (self.chorus_index + 1) % self.chorus_line.len();
            self.chorus_phase =
                (self.chorus_phase + TAU * settings.chorus_rate_hz / self.sample_rate) % TAU;
            sample = sample * (1.0 - settings.chorus_mix) + wet * settings.chorus_mix;
        }

        if settings.delay_enabled {
            let delay = self.sample_rate * settings.delay_time_ms / 1000.0;
            let wet = read_delay(&self.delay_line, self.delay_index, delay);
            self.delay_line[self.delay_index] = sample + wet * settings.delay_feedback;
            self.delay_index = (self.delay_index + 1) % self.delay_line.len();
            sample = sample * (1.0 - settings.delay_mix) + wet * settings.delay_mix;
        }

        if settings.reverb_enabled {
            let feedback = 0.55 + settings.reverb_room * 0.4;
            let wet = self
                .reverb_combs
                .iter_mut()
                .map(|comb| comb.process(sample, feedback))
                .sum::<f32>()
                * 0.25;
            let wet = self
                .reverb_allpasses
                .iter_mut()
                .fold(wet, |signal, filter| filter.process(signal));
            sample = sample * (1.0 - settings.reverb_mix) + wet * settings.reverb_mix;
        }

        soft_limit(sample * settings.output_level)
    }
}

pub fn soft_limit(sample: f32) -> f32 {
    const CEILING: f32 = 0.88;
    const HEADROOM: f32 = 1.0 - CEILING;
    if !sample.is_finite() {
        return 0.0;
    }
    let magnitude = sample.abs();
    if magnitude <= CEILING {
        sample
    } else {
        sample.signum() * (CEILING + HEADROOM * (1.0 - (-(magnitude - CEILING) / HEADROOM).exp()))
    }
}

fn read_delay(buffer: &[f32], write_index: usize, delay_samples: f32) -> f32 {
    let length = buffer.len();
    let read_position = (write_index as f32 - delay_samples.max(1.0)).rem_euclid(length as f32);
    // rem_euclid pode arredondar para exatamente `length` em f32.
    let first_index = read_position.floor() as usize % length;
    let second_index = (first_index + 1) % length;
    let fraction = read_position - read_position.floor();
    buffer[first_index] * (1.0 - fraction) + buffer[second_index] * fraction
}

struct CombFilter {
    buffer: Vec<f32>,
    index: usize,
}

impl CombFilter {
    fn new(length: usize) -> Self {
        Self {
            buffer: vec![0.0; length.max(1)],
            index: 0,
        }
    }

    fn process(&mut self, sample: f32, feedback: f32) -> f32 {
        let delayed = self.buffer[self.index];
        self.buffer[self.index] = sample + delayed * feedback;
        self.index = (self.index + 1) % self.buffer.len();
        delayed
    }
}

struct AllPassFilter {
    buffer: Vec<f32>,
    index: usize,
}

impl AllPassFilter {
    fn new(length: usize) -> Self {
        Self {
            buffer: vec![0.0; length.max(1)],
            index: 0,
        }
    }

    fn process(&mut self, sample: f32) -> f32 {
        let delayed = self.buffer[self.index];
        let output = delayed - sample * 0.5;
        self.buffer[self.index] = sample + delayed * 0.5;
        self.index = (self.index + 1) % self.buffer.len();
        output
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EffectSettings, EffectsProcessor, RackProcessor, SharedEffectSettings, VoiceProcessor,
    };
    use std::f32::consts::TAU;

    #[test]
    fn effect_settings_reject_non_finite_values() {
        let mut settings = EffectSettings::default();
        settings.delay.feedback = f32::NAN;
        assert!(settings.normalized().is_err());
    }

    #[test]
    fn delay_read_wraps_when_rounding_lands_on_buffer_length() {
        let mut buffer = vec![0.0; 2882];
        buffer[0] = 0.5;
        assert_eq!(super::read_delay(&buffer, 1200, 1200.00001_f32.next_up()), 0.5);
    }

    #[test]
    fn effect_settings_clamp_unsafe_feedback() {
        let mut settings = EffectSettings::default();
        settings.delay.feedback = 1.5;
        assert_eq!(settings.normalized().unwrap().delay.feedback, 0.85);
    }

    #[test]
    fn vocal_compressor_can_be_bypassed_without_changing_its_strength() {
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.output_level = 1.0;
        settings.voice.compression = 1.0;
        let active = SharedEffectSettings::new(&settings).snapshot().voice;
        settings.voice.compression_enabled = false;
        let bypass = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut compressed = VoiceProcessor::new(48_000);
        let mut clean = VoiceProcessor::new(48_000);
        let mut compressed_output = 0.0;
        let mut clean_output = 0.0;
        for _ in 0..4000 {
            compressed_output = compressed.process(0.8, active, 0.0);
            clean_output = clean.process(0.8, bypass, 0.0);
        }
        assert!(compressed_output < 0.5);
        assert!((clean_output - 0.8).abs() < 0.001);
        assert_eq!(bypass.compression, 1.0);
        let first_bypassed = compressed.process(0.8, bypass, 0.0);
        assert!((first_bypassed - compressed_output).abs() < 0.01);
        for _ in 0..4000 {
            compressed_output = compressed.process(0.8, bypass, 0.0);
        }
        assert!((compressed_output - 0.8).abs() < 0.001);
    }

    #[test]
    fn soft_limiter_preserves_small_signals_and_reduces_peaks() {
        assert_eq!(super::soft_limit(0.4), 0.4);
        assert_eq!(super::soft_limit(f32::NAN), 0.0);
        assert_eq!(super::soft_limit(f32::INFINITY), 0.0);
        assert_eq!(super::soft_limit(f32::NEG_INFINITY), 0.0);
        assert!(super::soft_limit(1.2) > 0.99);
        assert!(super::soft_limit(1.2) < 1.0);
        assert!(super::soft_limit(-1.2) > -1.0);
    }

    fn sine_output(settings: &EffectSettings, frequency: f32, amplitude: f32) -> Vec<f32> {
        let snapshot = SharedEffectSettings::new(settings).snapshot();
        let mut processor = EffectsProcessor::new(48_000);
        (0..24_000)
            .map(|index| {
                let input = amplitude * (TAU * frequency * index as f32 / 48_000.0).sin();
                processor.process(input, snapshot)
            })
            .skip(12_000)
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn gate_attenuates_quiet_input_and_passes_loud_input() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.gate.enabled = true;
        settings.gate.threshold_db = -40.0;
        assert!(rms(&sine_output(&settings, 220.0, 0.001)) < 0.00002);
        assert!(rms(&sine_output(&settings, 220.0, 0.2)) > 0.13);
        settings.gate.enabled = false;
        assert!(rms(&sine_output(&settings, 220.0, 0.001)) > 0.0006);
    }

    #[test]
    fn rack_order_changes_sound_with_smooth_transition() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.bass = 1.0;
        settings.overdrive.enabled = true;
        settings.overdrive.drive = 4.0;
        let initial = SharedEffectSettings::new(&settings).snapshot();
        settings.rack_order.swap(2, 5);
        let reordered = SharedEffectSettings::new(&settings).snapshot();
        let mut processor = RackProcessor::new(48_000);
        let mut previous = 0.0;
        for _ in 0..12_000 {
            previous = processor.process(0.1, initial);
        }
        let before = previous;
        let mut max_step: f32 = 0.0;
        for _ in 0..12_000 {
            let output = processor.process(0.1, reordered);
            max_step = max_step.max((output - previous).abs());
            previous = output;
        }
        assert!((before - previous).abs() > 0.01);
        assert!(max_step < 0.005, "largest step: {max_step}");
    }

    #[test]
    fn rack_order_rejects_duplicate_effects() {
        let mut settings = EffectSettings::default();
        settings.rack_order[0] = settings.rack_order[1];
        assert!(settings.normalized().is_err());
    }

    #[test]
    fn effect_bypass_changes_without_a_large_sample_jump() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        let bypassed = SharedEffectSettings::new(&settings).snapshot();
        settings.overdrive.enabled = true;
        let enabled = SharedEffectSettings::new(&settings).snapshot();
        let mut processor = RackProcessor::new(48_000);
        let mut previous = 0.0;
        for _ in 0..12_000 {
            previous = processor.process(0.1, bypassed);
        }
        let before = previous;
        let mut max_step: f32 = 0.0;
        for _ in 0..12_000 {
            let output = processor.process(0.1, enabled);
            max_step = max_step.max((output - previous).abs());
            previous = output;
        }
        assert!((before - previous).abs() > 0.1);
        assert!(max_step < 0.005, "largest step: {max_step}");
    }

    #[test]
    #[ignore]
    fn measure_rack_processing_cost() {
        let sample_rate = 48_000;
        let settings = EffectSettings::default();
        let snapshot = SharedEffectSettings::new(&settings).snapshot();
        let mut processor = RackProcessor::new(sample_rate);
        let started = std::time::Instant::now();
        for index in 0..sample_rate * 3 {
            let input = 0.2 * (TAU * 220.0 * index as f32 / sample_rate as f32).sin();
            std::hint::black_box(processor.process(input, snapshot));
        }
        eprintln!("three seconds of rack processing: {:?}", started.elapsed());
    }

    #[test]
    fn neutral_guitar_eq_preserves_clean_signal() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        let snapshot = SharedEffectSettings::new(&settings).snapshot();
        let mut processor = EffectsProcessor::new(48_000);
        for index in 0..4000 {
            let input = 0.2 * (TAU * 440.0 * index as f32 / 48_000.0).sin();
            assert_eq!(processor.process(input, snapshot), input);
        }
    }

    #[test]
    fn guitar_eq_controls_bass_and_treble_independently() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.bass = 0.0;
        let low_bass = rms(&sine_output(&settings, 80.0, 0.1));
        let low_bass_high_frequency = rms(&sine_output(&settings, 5000.0, 0.1));
        settings.bass = 1.0;
        let high_bass = rms(&sine_output(&settings, 80.0, 0.1));
        let high_bass_high_frequency = rms(&sine_output(&settings, 5000.0, 0.1));
        assert!(high_bass > low_bass * 3.0);
        assert!(high_bass_high_frequency < low_bass_high_frequency * 1.1);

        settings.bass = 0.5;
        settings.treble = 0.0;
        let low_treble = rms(&sine_output(&settings, 5000.0, 0.1));
        let low_treble_low_frequency = rms(&sine_output(&settings, 80.0, 0.1));
        settings.treble = 1.0;
        let high_treble = rms(&sine_output(&settings, 5000.0, 0.1));
        let high_treble_low_frequency = rms(&sine_output(&settings, 80.0, 0.1));
        assert!(high_treble > low_treble * 2.5);
        assert!(high_treble_low_frequency < low_treble_low_frequency * 1.1);
    }

    #[test]
    fn distortion_low_drive_is_gentle_and_cuts_low_frequency_buildup() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.distortion.enabled = true;
        settings.distortion.drive = 1.0;
        let low_frequency = rms(&sine_output(&settings, 80.0, 0.1));
        let mid_frequency = rms(&sine_output(&settings, 440.0, 0.1));
        assert!(low_frequency < mid_frequency * 0.75);

        let gentle = sine_output(&settings, 400.0, 0.2);
        settings.distortion.drive = 20.0;
        let saturated = sine_output(&settings, 400.0, 0.2);
        let harmonic_ratio = |samples: &[f32]| {
            let magnitude = |harmonic: f32| {
                let (sine, cosine) = samples.iter().enumerate().fold(
                    (0.0, 0.0),
                    |(sine, cosine), (index, sample)| {
                        let phase = TAU * harmonic * 400.0 * index as f32 / 48_000.0;
                        (sine + sample * phase.sin(), cosine + sample * phase.cos())
                    },
                );
                sine.hypot(cosine)
            };
            magnitude(3.0) / magnitude(1.0)
        };
        assert!(harmonic_ratio(&gentle) < 0.01);
        assert!(harmonic_ratio(&saturated) > 0.1);
        assert!(saturated.iter().all(|sample| sample.abs() < 1.0));
    }

    #[test]
    #[ignore]
    fn measure_voice_processing_block_cost() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.chorus.enabled = true;
        settings.voice.delay.enabled = true;
        settings.voice.reverb.enabled = true;
        let snapshot = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut processor = VoiceProcessor::new(sample_rate);
        let mut durations = Vec::with_capacity(2_000);
        for block in 0..2_000 {
            let started = std::time::Instant::now();
            for offset in 0..128 {
                let index = block * 128 + offset;
                let input = (TAU * 220.0 * index as f32 / sample_rate as f32).sin() * 0.2;
                std::hint::black_box(processor.process(input, snapshot, 0.5));
            }
            durations.push(started.elapsed());
        }
        durations.sort_unstable();
        eprintln!(
            "voice block median: {:?}, p99: {:?}, max: {:?}",
            durations[1_000], durations[1_980], durations[1_999]
        );
    }

    #[test]
    fn voice_autotune_recovers_after_silence() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.compression = 0.0;
        settings.voice.output_level = 1.0;
        let snapshot = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut processor = VoiceProcessor::new(sample_rate);

        for _ in 0..4096 {
            assert!(processor.process(0.0, snapshot, 0.0).is_finite());
        }
        let output: Vec<_> = (0..8192)
            .map(|index| {
                let input = (TAU * 220.0 * index as f32 / sample_rate as f32).sin() * 0.2;
                processor.process(input, snapshot, 0.5)
            })
            .collect();
        assert!(output.iter().all(|sample| sample.is_finite()));
        assert!(output[4096..].iter().any(|sample| sample.abs() > 0.01));
    }

    #[test]
    fn voice_autotune_survives_silence_while_bypassed() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.compression = 0.0;
        settings.voice.output_level = 1.0;
        let bypass = SharedEffectSettings::new(&settings).snapshot().voice;
        settings.voice.autotune = true;
        let active = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut processor = VoiceProcessor::new(sample_rate);

        for index in 0..4096 {
            let input = (TAU * 220.0 * index as f32 / sample_rate as f32).sin() * 1.0e-30;
            assert!(processor.process(input, bypass, 0.0).is_finite());
        }
        let output: Vec<_> = (0..8192)
            .map(|index| {
                let input = (TAU * 220.0 * index as f32 / sample_rate as f32).sin() * 0.2;
                processor.process(input, active, 0.5)
            })
            .collect();
        assert!(output.iter().all(|sample| sample.is_finite()));
        assert!(output[4096..].iter().any(|sample| sample.abs() > 0.01));
    }

    #[test]
    fn voice_autotune_preserves_harmonics_without_correction() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.compression = 0.0;
        settings.voice.input_gain = 1.0;
        settings.voice.output_level = 1.0;
        let snapshot = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut processor = VoiceProcessor::new(sample_rate);
        let input: Vec<f32> = (0..24_000)
            .map(|index| {
                let time = index as f32 / sample_rate as f32;
                0.15 * (TAU * 220.0 * time).sin()
                    + 0.08 * (TAU * 440.0 * time).sin()
                    + 0.04 * (TAU * 660.0 * time).sin()
            })
            .collect();
        let output: Vec<f32> = input
            .iter()
            .map(|sample| processor.process(*sample, snapshot, 0.0))
            .collect();
        let mut best_error = f32::INFINITY;
        for delay in 0..2048 {
            let mut input_energy = 0.0;
            let mut output_energy = 0.0;
            let mut product = 0.0;
            for index in 12_000..16_000 {
                let reference = input[index - delay];
                let actual = output[index];
                input_energy += reference * reference;
                output_energy += actual * actual;
                product += reference * actual;
            }
            let error = 1.0 - product * product / (input_energy * output_energy).max(1e-12);
            best_error = best_error.min(error);
        }
        assert!(best_error < 0.1, "relative waveform error: {best_error}");
    }

    #[test]
    fn voice_autotune_shifts_pitch_without_changing_stream_length() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.tune_strength = 1.0;
        settings.voice.output_level = 1.0;
        let shared = SharedEffectSettings::new(&settings);
        let snapshot = shared.snapshot().voice;
        let mut processor = VoiceProcessor::new(sample_rate);
        let mut baseline_processor = VoiceProcessor::new(sample_rate);
        let mut output = Vec::with_capacity(sample_rate as usize);
        let mut baseline = Vec::with_capacity(sample_rate as usize);

        for index in 0..sample_rate {
            let input = (TAU * 440.0 * index as f32 / sample_rate as f32).sin() * 0.2;
            output.push(processor.process(input, snapshot, 1.0));
            baseline.push(baseline_processor.process(input, snapshot, 0.0));
        }

        let start = 8_000;
        let end = 40_000;
        let crossings = output[start..end]
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        let measured_frequency = crossings as f32 * sample_rate as f32 / (end - start) as f32;
        let baseline_crossings = baseline[start..end]
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        let baseline_frequency =
            baseline_crossings as f32 * sample_rate as f32 / (end - start) as f32;
        assert!(
            measured_frequency > baseline_frequency + 5.0,
            "baseline: {baseline_frequency} Hz, corrected: {measured_frequency} Hz"
        );
    }

    #[test]
    fn voice_autotune_can_be_bypassed_and_reenabled_cleanly() {
        let sample_rate = 48_000;
        let mut active = EffectSettings::default();
        active.voice.enabled = true;
        active.voice.autotune = true;
        active.voice.tune_strength = 1.0;
        active.voice.output_level = 1.0;
        let active_snapshot = SharedEffectSettings::new(&active).snapshot().voice;

        let mut bypass = active.clone();
        bypass.voice.autotune = false;
        let bypass_snapshot = SharedEffectSettings::new(&bypass).snapshot().voice;

        let mut processor = VoiceProcessor::new(sample_rate);
        let mut output = Vec::with_capacity(sample_rate as usize * 2);
        for index in 0..sample_rate * 2 {
            let input = (TAU * 440.0 * index as f32 / sample_rate as f32).sin() * 0.2;
            let snapshot = if (sample_rate / 2..sample_rate * 3 / 2).contains(&index) {
                bypass_snapshot
            } else {
                active_snapshot
            };
            output.push(processor.process(input, snapshot, 1.0));
        }

        assert!(output.iter().all(|sample| sample.is_finite()));
        let start = 72_000;
        let end = 96_000;
        let crossings = output[start..end]
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        let measured_frequency = crossings as f32 * sample_rate as f32 / (end - start) as f32;
        assert!(
            measured_frequency > 460.0,
            "autotune output after re-enable: {measured_frequency} Hz"
        );
    }

    #[test]
    fn voice_autotune_toggle_preserves_shifter_stream() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.compression = 0.0;
        let active = SharedEffectSettings::new(&settings).snapshot().voice;
        settings.voice.autotune = false;
        let bypass = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut toggled = VoiceProcessor::new(sample_rate);
        let mut continuous = VoiceProcessor::new(sample_rate);

        for index in 0..12_000 {
            let input = (TAU * 223.0 * index as f32 / sample_rate as f32).sin() * 0.2;
            let mode = if (3_003..5_007).contains(&index) {
                bypass
            } else {
                active
            };
            let actual = toggled.process(input, mode, 0.0);
            let expected = continuous.process(input, active, 0.0);
            if index >= 5_135 {
                assert!((actual - expected).abs() < 1e-6, "sample {index}");
            }
        }
    }

    #[test]
    fn overdrive_soft_clips_and_respects_output_bounds() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.overdrive.enabled = true;
        settings.overdrive.drive = 18.0;
        settings.overdrive.tone = 1.0;
        settings.overdrive.level = 1.0;
        let shared = SharedEffectSettings::new(&settings);
        let snapshot = shared.snapshot();
        let mut processor = EffectsProcessor::new(48_000);

        let output = (0..2_000).fold(0.0, |_, _| processor.process(0.8, snapshot));
        assert!(output > 0.7);
        assert!(output <= 1.0);
    }

    #[test]
    fn fuzz_has_an_asymmetric_clipping_curve() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.fuzz.enabled = true;
        settings.fuzz.drive = 3.0;
        settings.fuzz.tone = 1.0;
        settings.fuzz.level = 1.0;
        let shared = SharedEffectSettings::new(&settings);
        let snapshot = shared.snapshot();
        let mut positive_processor = EffectsProcessor::new(48_000);
        let mut negative_processor = EffectsProcessor::new(48_000);

        let positive = (0..2_000).fold(0.0, |_, _| positive_processor.process(0.1, snapshot));
        let negative = (0..2_000).fold(0.0, |_, _| negative_processor.process(-0.1, snapshot));
        assert!((positive - negative).abs() > 0.05);
        assert!((-1.0..=1.0).contains(&positive));
        assert!((-1.0..=1.0).contains(&negative));
    }

    #[test]
    fn delay_produces_an_echo_after_the_selected_time() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.distortion.enabled = false;
        settings.delay.enabled = true;
        settings.delay.time_ms = 1.0;
        settings.delay.feedback = 0.0;
        settings.delay.mix = 1.0;
        let shared = SharedEffectSettings::new(&settings);
        let snapshot = shared.snapshot();
        let mut processor = EffectsProcessor::new(48_000);

        assert_eq!(processor.process(1.0, snapshot), 0.0);
        for _ in 1..48 {
            processor.process(0.0, snapshot);
        }
        assert!(processor.process(0.0, snapshot) > 0.9);
    }

    #[test]
    fn reverb_produces_a_tail() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.distortion.enabled = false;
        settings.reverb.enabled = true;
        settings.reverb.mix = 1.0;
        let shared = SharedEffectSettings::new(&settings);
        let snapshot = shared.snapshot();
        let mut processor = EffectsProcessor::new(48_000);

        processor.process(1.0, snapshot);
        let mut tail = 0.0;
        for _ in 0..2000 {
            tail += processor.process(0.0, snapshot).abs();
        }
        assert!(tail > 0.01);
    }

    #[test]
    fn cab_simulation_attenuates_harsh_highs_and_sub_bass() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        let dry_high = rms(&sine_output(&settings, 9000.0, 0.1));
        let dry_mid = rms(&sine_output(&settings, 1000.0, 0.1));

        settings.cab = true;
        let cab_high = rms(&sine_output(&settings, 9000.0, 0.1));
        let cab_mid = rms(&sine_output(&settings, 1000.0, 0.1));
        assert!(cab_high < dry_high * 0.3);
        assert!(cab_mid > dry_mid * 0.5);
    }

    #[test]
    fn mid_and_tight_shape_eq_and_pre_gain_lows() {
        let mut settings = EffectSettings::default();
        settings.output_level = 1.0;
        settings.mid = 0.0;
        let cut_mid = rms(&sine_output(&settings, 650.0, 0.1));
        settings.mid = 1.0;
        let boost_mid = rms(&sine_output(&settings, 650.0, 0.1));
        assert!(boost_mid > cut_mid * 4.0);

        let mut od = EffectSettings::default();
        od.output_level = 1.0;
        od.overdrive.enabled = true;
        od.overdrive.drive = 1.0;
        od.tight = 0.0;
        let loose_low = rms(&sine_output(&od, 80.0, 0.1));
        od.tight = 1.0;
        let tight_low = rms(&sine_output(&od, 80.0, 0.1));
        assert!(tight_low < loose_low * 0.5);
    }

    #[test]
    fn factory_presets_are_valid_and_use_cab() {
        let presets = crate::presets::factory_presets();
        assert!(!presets.is_empty());
        for preset in presets {
            assert!(preset.settings.cab, "preset {} should enable cab", preset.name);
            assert!(
                preset.settings.normalized().is_ok(),
                "preset {} failed normalization",
                preset.name
            );
        }
    }
}
