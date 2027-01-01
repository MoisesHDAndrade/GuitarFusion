use crate::effects::{
    soft_limit, EffectSettings, RackProcessor, SharedEffectSettings, VoiceProcessor, VoiceSettings,
};
use crate::looper::{LooperProcessor, SharedLooperState};
use crate::metronome::{MetronomeProcessor, SharedMetronomeState};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    id: String,
    name: String,
    is_default: bool,
    channel: Option<u16>,
}

#[derive(Serialize)]
pub struct AudioDeviceList {
    inputs: Vec<AudioDevice>,
    outputs: Vec<AudioDevice>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunerReading {
    pub frequency_hz: Option<f32>,
    pub note: Option<String>,
    pub cents: Option<f32>,
    pub confidence: f32,
}

impl Default for TunerReading {
    fn default() -> Self {
        Self {
            frequency_hz: None,
            note: None,
            cents: None,
            confidence: 0.0,
        }
    }
}

pub struct TunerState {
    enabled: AtomicBool,
    reading: Mutex<TunerReading>,
}

impl Default for TunerState {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            reading: Mutex::new(TunerReading::default()),
        }
    }
}

impl TunerState {
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.publish(TunerReading::default());
        }
    }

    pub fn reading(&self) -> Result<TunerReading, String> {
        self.reading
            .lock()
            .map(|reading| reading.clone())
            .map_err(|error| error.to_string())
    }

    fn publish(&self, reading: TunerReading) {
        if let Ok(mut current) = self.reading.lock() {
            *current = reading;
        }
    }
}

#[derive(Default)]
struct VoicePitchState {
    enabled: AtomicBool,
    correction_semitones: AtomicU32,
    period_samples: AtomicU32,
    scale_root: AtomicU32,
    scale_mode: AtomicU32,
}

impl VoicePitchState {
    fn configure(&self, settings: &VoiceSettings) {
        let enabled = settings.enabled && settings.autotune;
        self.scale_root
            .store(settings.scale_root as u32, Ordering::Relaxed);
        self.scale_mode
            .store(settings.scale_mode as u32, Ordering::Relaxed);
        self.enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.correction_semitones
                .store(0.0_f32.to_bits(), Ordering::Relaxed);
            self.period_samples
                .store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
    }

    fn correction(&self) -> f32 {
        f32::from_bits(self.correction_semitones.load(Ordering::Relaxed))
    }

    fn period_samples(&self) -> f32 {
        f32::from_bits(self.period_samples.load(Ordering::Relaxed))
    }
}

pub struct AudioEngine {
    _input_stream: Stream,
    _voice_input_stream: Option<Stream>,
    _output_stream: Stream,
    _tuner_analyzer: TunerAnalyzer,
    _voice_pitch_analyzer: Option<VoicePitchAnalyzer>,
}

enum AudioWorkerMessage {
    Stop,
    DeviceUnavailable(String),
}

fn stream_error_callback(
    source: &'static str,
    sender: Sender<AudioWorkerMessage>,
) -> impl FnMut(cpal::Error) + Send + 'static {
    move |error| {
        eprintln!("{source}: {error}");
        if matches!(
            error.kind(),
            cpal::ErrorKind::DeviceNotAvailable
                | cpal::ErrorKind::HostUnavailable
                | cpal::ErrorKind::StreamInvalidated
        ) {
            let _ = sender.send(AudioWorkerMessage::DeviceUnavailable(format!(
                "{source}: {error}"
            )));
        }
    }
}

pub struct AudioControl {
    stop_sender: Sender<AudioWorkerMessage>,
    stopped_receiver: Receiver<()>,
    effect_settings: Arc<SharedEffectSettings>,
    voice_pitch_state: Arc<VoicePitchState>,
    voice_capture_active: bool,
    finished: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
}

impl AudioControl {
    pub fn start(
        input_id: String,
        input_channel: u16,
        voice_input_id: Option<String>,
        voice_input_channel: u16,
        output_id: String,
        settings: EffectSettings,
        tuner_state: Arc<TunerState>,
        looper_state: Arc<SharedLooperState>,
        metronome_state: Arc<SharedMetronomeState>,
    ) -> Result<Self, String> {
        let settings = settings.normalized()?;
        let voice_capture_active = settings.voice.enabled;
        let effect_settings = Arc::new(SharedEffectSettings::new(&settings));
        let (started_sender, started_receiver) = mpsc::sync_channel(1);
        let (stop_sender, stop_receiver) = mpsc::channel();
        let error_sender = stop_sender.clone();
        let (stopped_sender, stopped_receiver) = mpsc::channel();
        let finished = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let worker_finished = Arc::clone(&finished);
        let worker_failure = Arc::clone(&failure);
        let worker_settings = Arc::clone(&effect_settings);
        let worker_tuner_state = Arc::clone(&tuner_state);
        let worker_looper_state = Arc::clone(&looper_state);
        let worker_metronome_state = Arc::clone(&metronome_state);
        let voice_pitch_state = Arc::new(VoicePitchState::default());
        voice_pitch_state.configure(&settings.voice);
        let worker_voice_pitch_state = Arc::clone(&voice_pitch_state);

        std::thread::Builder::new()
            .name("guitarfusion-audio".to_owned())
            .spawn(move || {
                match AudioEngine::open(
                    &input_id,
                    input_channel,
                    voice_input_id.as_deref(),
                    voice_input_channel,
                    &output_id,
                    worker_settings,
                    worker_tuner_state,
                    worker_looper_state,
                    worker_metronome_state,
                    worker_voice_pitch_state,
                    error_sender,
                ) {
                    Ok(engine) => {
                        if started_sender.send(Ok(())).is_ok() {
                            if let Ok(AudioWorkerMessage::DeviceUnavailable(error)) =
                                stop_receiver.recv()
                            {
                                if let Ok(mut failure) = worker_failure.lock() {
                                    *failure = Some(error);
                                }
                            }
                            drop(engine);
                            worker_finished.store(true, Ordering::Release);
                            let _ = stopped_sender.send(());
                        }
                    }
                    Err(error) => {
                        let _ = started_sender.send(Err(error));
                    }
                }
            })
            .map_err(|error| format!("Could not start audio worker: {error}"))?;

        started_receiver
            .recv()
            .map_err(|error| format!("Audio worker stopped during startup: {error}"))??;

        Ok(Self {
            stop_sender,
            stopped_receiver,
            effect_settings,
            voice_pitch_state,
            voice_capture_active,
            finished,
            failure,
        })
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    pub fn failure(&self) -> Option<String> {
        self.failure.lock().ok().and_then(|error| error.clone())
    }

    pub fn voice_capture_active(&self) -> bool {
        self.voice_capture_active
    }

    pub fn stop(self) -> Result<(), String> {
        let _ = self.stop_sender.send(AudioWorkerMessage::Stop);
        self.stopped_receiver
            .recv()
            .map_err(|error| format!("Audio worker stopped unexpectedly: {error}"))
    }

    pub fn set_effect_settings(&self, settings: &EffectSettings) {
        self.effect_settings.store(settings);
        self.voice_pitch_state.configure(&settings.voice);
    }
}

pub fn list_audio_devices() -> Result<AudioDeviceList, String> {
    let host = cpal::default_host();
    let default_input = host
        .default_input_device()
        .and_then(|device| device.id().ok().map(|id| id.to_string()));
    let default_output = host
        .default_output_device()
        .and_then(|device| device.id().ok().map(|id| id.to_string()));
    let card_names = alsa_card_names();
    let mut input_ids = HashSet::new();
    let mut inputs = Vec::new();
    for device in host
        .input_devices()
        .map_err(|error| format!("Could not enumerate input devices: {error}"))?
    {
        let Ok(device_id) = device.id() else { continue };
        let pcm_id = device_id.id().to_owned();
        let id = device_id.to_string();
        if !is_supported_pcm(&pcm_id) || is_monitor_device(&pcm_id) || !input_ids.insert(id.clone())
        {
            continue;
        }
        let Ok(config) = device.default_input_config() else {
            continue;
        };
        let channels = config.channels().min(2);
        #[cfg(target_os = "linux")]
        let base_name = friendly_device_name(&pcm_id, &card_names);
        #[cfg(not(target_os = "linux"))]
        let base_name = device
            .description()
            .map(|description| description.name().to_owned())
            .unwrap_or_else(|_| id.clone());
        for channel in 0..channels {
            inputs.push(AudioDevice {
                name: input_channel_name(&base_name, channel, channels),
                is_default: default_input.as_deref() == Some(id.as_str()),
                id: id.clone(),
                channel: Some(channel),
            });
        }
    }

    let mut output_ids = HashSet::new();
    let mut outputs = Vec::new();
    for device in host
        .output_devices()
        .map_err(|error| format!("Could not enumerate output devices: {error}"))?
    {
        let Ok(device_id) = device.id() else { continue };
        let pcm_id = device_id.id().to_owned();
        let id = device_id.to_string();
        if !is_supported_pcm(&pcm_id)
            || is_monitor_device(&pcm_id)
            || !output_ids.insert(id.clone())
        {
            continue;
        }
        if device.default_output_config().is_err() {
            continue;
        }
        outputs.push(AudioDevice {
            #[cfg(target_os = "linux")]
            name: friendly_device_name(&pcm_id, &card_names),
            #[cfg(not(target_os = "linux"))]
            name: device
                .description()
                .map(|description| description.name().to_owned())
                .unwrap_or_else(|_| id.clone()),
            is_default: default_output.as_deref() == Some(id.as_str()),
            id,
            channel: None,
        });
    }

    inputs.sort_by(|left, right| {
        right
            .is_default
            .cmp(&left.is_default)
            .then_with(|| left.name.cmp(&right.name))
    });
    outputs.sort_by(|left, right| {
        right
            .is_default
            .cmp(&left.is_default)
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(AudioDeviceList { inputs, outputs })
}

#[cfg(target_os = "linux")]
fn is_supported_pcm(name: &str) -> bool {
    name == "default" || name.starts_with("plughw:CARD=")
}

#[cfg(not(target_os = "linux"))]
fn is_supported_pcm(_: &str) -> bool {
    true
}

fn is_monitor_device(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains(".monitor") || name.starts_with("monitor of ")
}

fn input_channel_name(device_name: &str, channel: u16, channel_count: u16) -> String {
    if channel_count < 2 {
        return device_name.to_owned();
    }

    let port = if device_name.to_ascii_lowercase().contains("scarlett") {
        match channel {
            0 => "Microfone (Input 1 / XLR)",
            1 => "Instrumento (Input 2)",
            _ => return format!("{device_name} • Canal {}", channel + 1),
        }
    } else {
        return format!("{device_name} • Canal {}", channel + 1);
    };
    format!("{device_name} • {port}")
}

fn friendly_device_name(name: &str, card_names: &HashMap<String, String>) -> String {
    match name.to_ascii_lowercase().as_str() {
        "default" => return "Padrão do sistema (PipeWire)".to_owned(),
        "pipewire" => return "Sistema de áudio (PipeWire)".to_owned(),
        "pulse" => return "Sistema de áudio (PulseAudio)".to_owned(),
        _ => {}
    }

    let Some((backend, card)) = name.split_once(':') else {
        return name.to_owned();
    };
    if !matches!(backend, "hw" | "plughw" | "sysdefault" | "front" | "dsnoop") {
        return name.to_owned();
    }

    let card = card
        .strip_prefix("CARD=")
        .unwrap_or(card)
        .split([',', ':'])
        .next()
        .unwrap_or(card)
        .trim();
    card_names
        .get(card)
        .cloned()
        .unwrap_or_else(|| format!("Dispositivo ALSA ({})", card.replace('_', " ")))
}

#[cfg(target_os = "linux")]
fn alsa_card_names() -> HashMap<String, String> {
    let Ok(cards) = std::fs::read_to_string("/proc/asound/cards") else {
        return HashMap::new();
    };
    let mut names = HashMap::new();

    for line in cards.lines() {
        let Some((index, card)) = line.trim_start().split_once('[') else {
            continue;
        };
        let Some((card_id, descriptor)) = card.split_once(']') else {
            continue;
        };
        let Some((_, friendly_name)) = descriptor.split_once(" - ") else {
            continue;
        };
        let friendly_name = friendly_name.trim().to_owned();
        names.insert(card_id.trim().to_owned(), friendly_name.clone());
        if let Some(index) = index.split_whitespace().next() {
            names.insert(index.to_owned(), friendly_name);
        }
    }

    names
}

#[cfg(not(target_os = "linux"))]
fn alsa_card_names() -> HashMap<String, String> {
    HashMap::new()
}

fn preferred_stream_config(supported: &cpal::SupportedStreamConfig) -> StreamConfig {
    let mut config = supported.config();
    // Request ~10 ms period (512 frames at 44.1/48 kHz, 1024 at 96 kHz) so ALSA `plughw`
    // does not fall back to huge 8192-frame periods.
    let ideal = ((supported.sample_rate() as usize / 100)
        .next_power_of_two()
        .clamp(256, 2048)) as u32;
    if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size() {
        if *min <= *max && *max > 0 {
            config.buffer_size = cpal::BufferSize::Fixed(ideal.clamp(*min, *max));
        }
    }
    config
}

impl AudioEngine {
    fn open(
        input_id: &str,
        input_channel: u16,
        voice_input_id: Option<&str>,
        voice_input_channel: u16,
        output_id: &str,
        effect_settings: Arc<SharedEffectSettings>,
        tuner_state: Arc<TunerState>,
        looper_state: Arc<SharedLooperState>,
        metronome_state: Arc<SharedMetronomeState>,
        voice_pitch_state: Arc<VoicePitchState>,
        error_sender: Sender<AudioWorkerMessage>,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let input_device_id = input_id
            .parse::<cpal::DeviceId>()
            .map_err(|error| format!("Invalid input device selection: {error}"))?;
        let output_device_id = output_id
            .parse::<cpal::DeviceId>()
            .map_err(|error| format!("Invalid output device selection: {error}"))?;
        let input_device = host
            .device_by_id(&input_device_id)
            .ok_or_else(|| "Selected input device is no longer available".to_owned())?;
        let output_device = host
            .device_by_id(&output_device_id)
            .ok_or_else(|| "Selected output device is no longer available".to_owned())?;

        let input_supported = input_device
            .default_input_config()
            .map_err(|error| format!("Could not read input configuration: {error}"))?;
        let output_supported = output_device
            .default_output_config()
            .map_err(|error| format!("Could not read output configuration: {error}"))?;

        if input_supported.sample_rate() != output_supported.sample_rate() {
            return Err(format!(
                "Input and output sample rates differ ({} Hz and {} Hz)",
                input_supported.sample_rate(),
                output_supported.sample_rate()
            ));
        }

        let input_config = preferred_stream_config(&input_supported);
        let output_config = preferred_stream_config(&output_supported);
        let (producer, consumer) = RingBuffer::<f32>::new(32_768);
        let (tuner_producer, tuner_consumer) = RingBuffer::<f32>::new(16_384);
        let (voice_producer, voice_consumer) = RingBuffer::<f32>::new(32_768);
        let (voice_pitch_producer, voice_pitch_consumer) = RingBuffer::<f32>::new(16_384);
        let mut voice_producer = Some(voice_producer);
        let mut voice_pitch_producer = Some(voice_pitch_producer);
        let voice_enabled = effect_settings.snapshot().voice.enabled;
        let voice_device_id = if voice_enabled {
            Some(
                voice_input_id
                    .ok_or_else(|| "Select a microphone for the voice channel".to_owned())?
                    .parse::<cpal::DeviceId>()
                    .map_err(|error| format!("Invalid voice input selection: {error}"))?,
            )
        } else {
            None
        };
        let voice_device = if let Some(device_id) = &voice_device_id {
            Some(
                host.device_by_id(device_id)
                    .ok_or_else(|| "Selected voice input is no longer available".to_owned())?,
            )
        } else {
            None
        };
        let voice_supported =
            if let Some(device) = &voice_device {
                Some(device.default_input_config().map_err(|error| {
                    format!("Could not read voice input configuration: {error}")
                })?)
            } else {
                None
            };
        if let Some(voice_supported) = &voice_supported {
            if voice_supported.sample_rate() != output_supported.sample_rate() {
                return Err(format!(
                    "Voice input and output sample rates differ ({} Hz and {} Hz)",
                    voice_supported.sample_rate(),
                    output_supported.sample_rate()
                ));
            }
            if voice_input_channel >= voice_supported.channels() {
                return Err("Selected voice input channel is unavailable".to_owned());
            }
        }

        let voice_uses_guitar_device = voice_device_id.as_ref() == Some(&input_device_id);
        let input_stream = if voice_uses_guitar_device {
            build_dual_input_stream(
                &input_device,
                &input_config,
                input_supported.sample_format(),
                input_channel as usize,
                voice_input_channel as usize,
                producer,
                tuner_producer,
                voice_producer
                    .take()
                    .expect("voice producer is available for the shared input"),
                voice_pitch_producer
                    .take()
                    .expect("pitch producer is available for the shared input"),
                Arc::clone(&tuner_state),
                Arc::clone(&voice_pitch_state),
                error_sender.clone(),
            )?
        } else {
            build_input_stream(
                &input_device,
                &input_config,
                input_supported.sample_format(),
                input_channel as usize,
                producer,
                tuner_producer,
                Arc::clone(&tuner_state),
                error_sender.clone(),
            )?
        };
        let (voice_input_stream, voice_pitch_analyzer) = if let Some(voice_device) = voice_device {
            let voice_supported = voice_supported.expect("voice config exists when enabled");
            let analyzer = VoicePitchAnalyzer::spawn(
                voice_pitch_consumer,
                voice_supported.sample_rate(),
                Arc::clone(&voice_pitch_state),
            )?;
            if voice_uses_guitar_device {
                (None, Some(analyzer))
            } else {
                let voice_config = preferred_stream_config(&voice_supported);
                let voice_stream = build_voice_input_stream(
                    &voice_device,
                    &voice_config,
                    voice_supported.sample_format(),
                    voice_input_channel as usize,
                    voice_producer
                        .take()
                        .expect("voice producer is available for the separate input"),
                    voice_pitch_producer
                        .take()
                        .expect("pitch producer is available for the separate input"),
                    Arc::clone(&voice_pitch_state),
                    error_sender.clone(),
                )?;
                (Some(voice_stream), Some(analyzer))
            }
        } else {
            (None, None)
        };
        let output_stream = build_output_stream(
            &output_device,
            &output_config,
            output_supported.sample_format(),
            consumer,
            voice_consumer,
            Arc::clone(&effect_settings),
            output_supported.sample_rate(),
            Arc::clone(&voice_pitch_state),
            Arc::clone(&looper_state),
            Arc::clone(&metronome_state),
            error_sender,
        )?;
        let tuner_analyzer =
            TunerAnalyzer::spawn(tuner_consumer, input_supported.sample_rate(), tuner_state)?;

        output_stream
            .play()
            .map_err(|error| format!("Could not start output stream: {error}"))?;
        input_stream
            .play()
            .map_err(|error| format!("Could not start input stream: {error}"))?;
        if let Some(voice_stream) = &voice_input_stream {
            voice_stream
                .play()
                .map_err(|error| format!("Could not start voice input stream: {error}"))?;
        }

        Ok(Self {
            _input_stream: input_stream,
            _voice_input_stream: voice_input_stream,
            _output_stream: output_stream,
            _tuner_analyzer: tuner_analyzer,
            _voice_pitch_analyzer: voice_pitch_analyzer,
        })
    }
}

fn build_input_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    sample_format: SampleFormat,
    input_channel: usize,
    producer: Producer<f32>,
    tuner_producer: Producer<f32>,
    tuner_state: Arc<TunerState>,
    error_sender: Sender<AudioWorkerMessage>,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let error_callback = stream_error_callback("Entrada de audio", error_sender);

    match sample_format {
        SampleFormat::F32 => build_input::<f32>(
            device,
            config,
            channels,
            input_channel,
            producer,
            tuner_producer,
            Arc::clone(&tuner_state),
            error_callback,
        )
        .map_err(|error| error.to_string()),
        SampleFormat::I16 => build_input::<i16>(
            device,
            config,
            channels,
            input_channel,
            producer,
            tuner_producer,
            Arc::clone(&tuner_state),
            error_callback,
        )
        .map_err(|error| error.to_string()),
        SampleFormat::U16 => build_input::<u16>(
            device,
            config,
            channels,
            input_channel,
            producer,
            tuner_producer,
            Arc::clone(&tuner_state),
            error_callback,
        )
        .map_err(|error| error.to_string()),
        format => Err(format!("Unsupported input sample format: {format:?}")),
    }
    .map_err(|error| format!("Could not create input stream: {error}"))
}

fn build_input<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    input_channel: usize,
    mut producer: Producer<f32>,
    mut tuner_producer: Producer<f32>,
    tuner_state: Arc<TunerState>,
    error_callback: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample + Sample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        config.clone(),
        move |data: &[T], _| {
            let tuner_enabled = tuner_state.enabled.load(Ordering::Relaxed);
            for frame in data.chunks(channels) {
                let mono = frame
                    .get(input_channel)
                    .map(|sample| sample.to_sample::<f32>())
                    .unwrap_or(0.0);
                let _ = producer.push(mono);
                if tuner_enabled {
                    let _ = tuner_producer.push(mono);
                }
            }
        },
        error_callback,
        None,
    )
}

fn build_voice_input_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    sample_format: SampleFormat,
    input_channel: usize,
    producer: Producer<f32>,
    pitch_producer: Producer<f32>,
    pitch_state: Arc<VoicePitchState>,
    error_sender: Sender<AudioWorkerMessage>,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let error_callback = stream_error_callback("Entrada de voz", error_sender);

    match sample_format {
        SampleFormat::F32 => build_voice_input::<f32>(
            device,
            config,
            channels,
            input_channel,
            producer,
            pitch_producer,
            pitch_state,
            error_callback,
        ),
        SampleFormat::I16 => build_voice_input::<i16>(
            device,
            config,
            channels,
            input_channel,
            producer,
            pitch_producer,
            pitch_state,
            error_callback,
        ),
        SampleFormat::U16 => build_voice_input::<u16>(
            device,
            config,
            channels,
            input_channel,
            producer,
            pitch_producer,
            pitch_state,
            error_callback,
        ),
        format => return Err(format!("Unsupported voice input sample format: {format:?}")),
    }
    .map_err(|error| format!("Could not create voice input stream: {error}"))
}

fn build_dual_input_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    sample_format: SampleFormat,
    guitar_channel: usize,
    voice_channel: usize,
    guitar_producer: Producer<f32>,
    tuner_producer: Producer<f32>,
    voice_producer: Producer<f32>,
    pitch_producer: Producer<f32>,
    tuner_state: Arc<TunerState>,
    pitch_state: Arc<VoicePitchState>,
    error_sender: Sender<AudioWorkerMessage>,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    if guitar_channel >= channels || voice_channel >= channels {
        return Err("Selected input channel is unavailable".to_owned());
    }
    let error_callback = stream_error_callback("Entrada de audio", error_sender);

    match sample_format {
        SampleFormat::F32 => build_dual_input::<f32>(
            device,
            config,
            channels,
            guitar_channel,
            voice_channel,
            guitar_producer,
            tuner_producer,
            voice_producer,
            pitch_producer,
            tuner_state,
            pitch_state,
            error_callback,
        ),
        SampleFormat::I16 => build_dual_input::<i16>(
            device,
            config,
            channels,
            guitar_channel,
            voice_channel,
            guitar_producer,
            tuner_producer,
            voice_producer,
            pitch_producer,
            tuner_state,
            pitch_state,
            error_callback,
        ),
        SampleFormat::U16 => build_dual_input::<u16>(
            device,
            config,
            channels,
            guitar_channel,
            voice_channel,
            guitar_producer,
            tuner_producer,
            voice_producer,
            pitch_producer,
            tuner_state,
            pitch_state,
            error_callback,
        ),
        format => return Err(format!("Unsupported input sample format: {format:?}")),
    }
    .map_err(|error| format!("Could not create shared guitar/voice input: {error}"))
}

fn build_dual_input<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    guitar_channel: usize,
    voice_channel: usize,
    mut guitar_producer: Producer<f32>,
    mut tuner_producer: Producer<f32>,
    mut voice_producer: Producer<f32>,
    mut pitch_producer: Producer<f32>,
    tuner_state: Arc<TunerState>,
    pitch_state: Arc<VoicePitchState>,
    error_callback: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample + Sample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        config.clone(),
        move |data: &[T], _| {
            let tuner_enabled = tuner_state.enabled.load(Ordering::Relaxed);
            let pitch_enabled = pitch_state.enabled.load(Ordering::Relaxed);
            for frame in data.chunks(channels) {
                let guitar = frame
                    .get(guitar_channel)
                    .map(|sample| sample.to_sample::<f32>())
                    .unwrap_or(0.0);
                let voice = frame
                    .get(voice_channel)
                    .map(|sample| sample.to_sample::<f32>())
                    .unwrap_or(0.0);
                let _ = guitar_producer.push(guitar);
                let _ = voice_producer.push(voice);
                if tuner_enabled {
                    let _ = tuner_producer.push(guitar);
                }
                if pitch_enabled {
                    let _ = pitch_producer.push(voice);
                }
            }
        },
        error_callback,
        None,
    )
}

fn build_voice_input<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    input_channel: usize,
    mut producer: Producer<f32>,
    mut pitch_producer: Producer<f32>,
    pitch_state: Arc<VoicePitchState>,
    error_callback: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample + Sample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        config.clone(),
        move |data: &[T], _| {
            let pitch_enabled = pitch_state.enabled.load(Ordering::Relaxed);
            for frame in data.chunks(channels) {
                let mono = frame
                    .get(input_channel)
                    .map(|sample| sample.to_sample::<f32>())
                    .unwrap_or(0.0);
                let _ = producer.push(mono);
                if pitch_enabled {
                    let _ = pitch_producer.push(mono);
                }
            }
        },
        error_callback,
        None,
    )
}

struct TunerAnalyzer {
    stop_sender: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl TunerAnalyzer {
    fn spawn(
        mut consumer: Consumer<f32>,
        sample_rate: u32,
        state: Arc<TunerState>,
    ) -> Result<Self, String> {
        let (stop_sender, stop_receiver) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("guitarfusion-tuner".to_owned())
            .spawn(move || {
                const WINDOW_SIZE: usize = 4096;
                const HOP_SIZE: usize = WINDOW_SIZE / 2;
                let mut samples = Vec::with_capacity(WINDOW_SIZE);

                loop {
                    if stop_receiver.try_recv().is_ok() {
                        break;
                    }
                    if !state.enabled.load(Ordering::Relaxed) {
                        samples.clear();
                        while consumer.pop().is_ok() {}
                        thread::sleep(Duration::from_millis(20));
                        continue;
                    }

                    while samples.len() < WINDOW_SIZE {
                        match consumer.pop() {
                            Ok(sample) => samples.push(sample),
                            Err(_) => {
                                thread::sleep(Duration::from_millis(5));
                                break;
                            }
                        }
                    }
                    if samples.len() < WINDOW_SIZE {
                        continue;
                    }

                    let reading = estimate_pitch(&samples, sample_rate).unwrap_or_default();
                    state.publish(reading);
                    samples.copy_within(HOP_SIZE.., 0);
                    samples.truncate(WINDOW_SIZE - HOP_SIZE);
                }
            })
            .map_err(|error| format!("Could not start tuner analyzer: {error}"))?;

        Ok(Self {
            stop_sender,
            thread: Some(thread),
        })
    }
}

impl Drop for TunerAnalyzer {
    fn drop(&mut self) {
        let _ = self.stop_sender.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct VoicePitchAnalyzer {
    stop_sender: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct PitchTargetHold {
    last_valid: f32,
    missed_hops: u8,
}

impl PitchTargetHold {
    fn update(&mut self, correction: Option<f32>) -> f32 {
        if let Some(correction) = correction {
            self.last_valid = correction;
            self.missed_hops = 0;
        } else {
            self.missed_hops = self.missed_hops.saturating_add(1);
            if self.missed_hops > 6 {
                self.last_valid *= 0.65;
            }
        }
        self.last_valid
    }

    fn reset(&mut self) {
        self.last_valid = 0.0;
        self.missed_hops = 0;
    }
}

impl VoicePitchAnalyzer {
    fn spawn(
        mut consumer: Consumer<f32>,
        sample_rate: u32,
        state: Arc<VoicePitchState>,
    ) -> Result<Self, String> {
        let (stop_sender, stop_receiver) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("guitarfusion-voice-pitch".to_owned())
            .spawn(move || {
                let window_size = ((sample_rate as usize).div_ceil(55) * 2)
                    .next_power_of_two()
                    .max(2048);
                let hop_size = window_size / 4;
                let mut samples = Vec::with_capacity(window_size);
                let mut target_hold = PitchTargetHold::default();
                let hp_alpha = (-std::f32::consts::TAU * 45.0 / sample_rate as f32).exp();
                let mut hp_prev_in = 0.0_f32;
                let mut hp_prev_out = 0.0_f32;

                loop {
                    if stop_receiver.try_recv().is_ok() {
                        break;
                    }
                    if !state.enabled.load(Ordering::Relaxed) {
                        samples.clear();
                        while consumer.pop().is_ok() {}
                        target_hold.reset();
                        hp_prev_in = 0.0;
                        hp_prev_out = 0.0;
                        state
                            .correction_semitones
                            .store(0.0_f32.to_bits(), Ordering::Relaxed);
                        state
                            .period_samples
                            .store(0.0_f32.to_bits(), Ordering::Relaxed);
                        thread::sleep(Duration::from_millis(20));
                        continue;
                    }

                    // Keep pitch tracking locked to the most recent vocal audio.
                    let backlog = consumer.slots();
                    if backlog > window_size * 2 {
                        for _ in 0..(backlog - window_size) {
                            if consumer.pop().is_err() {
                                break;
                            }
                        }
                        samples.clear();
                    }

                    while samples.len() < window_size {
                        match consumer.pop() {
                            Ok(raw) => {
                                let filtered = hp_alpha * (hp_prev_out + raw - hp_prev_in);
                                hp_prev_in = raw;
                                hp_prev_out = filtered;
                                samples.push(filtered);
                            }
                            Err(_) => {
                                thread::sleep(Duration::from_millis(5));
                                break;
                            }
                        }
                    }
                    if samples.len() < window_size {
                        continue;
                    }

                    let root = state.scale_root.load(Ordering::Relaxed) as u8;
                    let mode = state.scale_mode.load(Ordering::Relaxed) as u8;
                    let analysis = estimate_voice_pitch(&samples, sample_rate, root, mode);
                    let correction = target_hold.update(analysis.map(|(corr, _)| corr));
                    let period = analysis.map(|(_, period)| period).unwrap_or(0.0);
                    state
                        .correction_semitones
                        .store(correction.to_bits(), Ordering::Relaxed);
                    state
                        .period_samples
                        .store(period.to_bits(), Ordering::Relaxed);
                    samples.copy_within(hop_size.., 0);
                    samples.truncate(window_size - hop_size);
                }
            })
            .map_err(|error| format!("Could not start voice pitch analyzer: {error}"))?;

        Ok(Self {
            stop_sender,
            thread: Some(thread),
        })
    }
}

impl Drop for VoicePitchAnalyzer {
    fn drop(&mut self) {
        let _ = self.stop_sender.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(crate) fn estimate_pitch(samples: &[f32], sample_rate: u32) -> Option<TunerReading> {
    const MIN_FREQUENCY: f32 = 55.0;
    const MAX_FREQUENCY: f32 = 1200.0;
    const YIN_THRESHOLD: f32 = 0.18;

    if samples.len() < 2 || sample_rate == 0 {
        return None;
    }

    let mean = samples.iter().sum::<f32>() / samples.len() as f32;
    let rms = (samples
        .iter()
        .map(|sample| (sample - mean).powi(2))
        .sum::<f32>()
        / samples.len() as f32)
        .sqrt();
    if rms < 0.005 {
        return None;
    }

    let min_lag = (sample_rate as f32 / MAX_FREQUENCY).floor() as usize;
    let max_lag = ((sample_rate as f32 / MIN_FREQUENCY).ceil() as usize).min(samples.len() / 2);
    if max_lag <= min_lag {
        return None;
    }

    let mut difference = vec![0.0; max_lag + 1];
    for lag in 1..=max_lag {
        difference[lag] = samples[..samples.len() - lag]
            .iter()
            .zip(&samples[lag..])
            .map(|(left, right)| (left - right).powi(2))
            .sum();
    }

    let mut cumulative = 0.0;
    let mut normalized = vec![1.0; max_lag + 1];
    for lag in 1..=max_lag {
        cumulative += difference[lag];
        if cumulative > 0.0 {
            normalized[lag] = difference[lag] * lag as f32 / cumulative;
        }
    }

    let mut selected_lag = None;
    for lag in min_lag.max(2)..max_lag {
        if normalized[lag] < YIN_THRESHOLD {
            let mut valley = lag;
            while valley + 1 < max_lag && normalized[valley + 1] < normalized[valley] {
                valley += 1;
            }
            selected_lag = Some(valley);
            break;
        }
    }
    let lag = selected_lag?;
    let left = normalized[lag - 1];
    let center = normalized[lag];
    let right = normalized[lag + 1];
    let denominator = left - 2.0 * center + right;
    let refined_lag = if denominator.abs() > f32::EPSILON {
        lag as f32 + 0.5 * (left - right) / denominator
    } else {
        lag as f32
    };
    let frequency = sample_rate as f32 / refined_lag;
    if !(MIN_FREQUENCY..=MAX_FREQUENCY).contains(&frequency) {
        return None;
    }

    let midi_note = (69.0 + 12.0 * (frequency / 440.0).log2()).round() as i32;
    let note_frequency = 440.0 * 2.0_f32.powf((midi_note - 69) as f32 / 12.0);
    let note_names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let note = format!(
        "{}{}",
        note_names[midi_note.rem_euclid(12) as usize],
        midi_note / 12 - 1
    );

    Some(TunerReading {
        frequency_hz: Some(frequency),
        note: Some(note),
        cents: Some(1200.0 * (frequency / note_frequency).log2()),
        confidence: (1.0 - center).clamp(0.0, 1.0),
    })
}

fn estimate_voice_pitch(
    samples: &[f32],
    sample_rate: u32,
    scale_root: u8,
    scale_mode: u8,
) -> Option<(f32, f32)> {
    const MAJOR_SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    const MINOR_SCALE: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];

    let reading = estimate_pitch(samples, sample_rate)?;
    if reading.confidence < 0.82 {
        return None;
    }
    let frequency = reading.frequency_hz?;
    let midi_pitch = 69.0 + 12.0 * (frequency / 440.0).log2();
    let center_note = midi_pitch.round() as i32;
    let root = (scale_root % 12) as i32;
    let mut closest: Option<(i32, f32)> = None;

    for note in (center_note - 3)..=(center_note + 3) {
        let interval = (note - root).rem_euclid(12);
        let allowed = match scale_mode {
            1 => MAJOR_SCALE.contains(&interval),
            2 => MINOR_SCALE.contains(&interval),
            _ => true,
        };
        if !allowed {
            continue;
        }

        let distance = (note as f32 - midi_pitch).abs();
        if closest.is_none_or(|(_, best_distance)| distance < best_distance) {
            closest = Some((note, distance));
        }
    }

    closest.map(|(note, _)| {
        (
            (note as f32 - midi_pitch).clamp(-2.0, 2.0),
            sample_rate as f32 / frequency,
        )
    })
}

fn estimate_scale_correction(
    samples: &[f32],
    sample_rate: u32,
    scale_root: u8,
    scale_mode: u8,
) -> Option<f32> {
    estimate_voice_pitch(samples, sample_rate, scale_root, scale_mode).map(|(corr, _)| corr)
}

#[cfg(test)]
mod tests {
    use super::{
        estimate_pitch, estimate_scale_correction, friendly_device_name, input_channel_name,
        is_monitor_device, is_supported_pcm, PitchTargetHold,
    };
    use crate::effects::{EffectSettings, SharedEffectSettings, VoiceProcessor};
    use std::collections::HashMap;
    use std::f32::consts::TAU;

    fn sine_wave(frequency: f32, sample_rate: u32) -> Vec<f32> {
        (0..4096)
            .map(|index| (TAU * frequency * index as f32 / sample_rate as f32).sin() * 0.5)
            .collect()
    }

    #[test]
    fn tuner_detects_low_and_high_guitar_notes() {
        for (frequency, expected_note) in [(82.41, "E2"), (329.63, "E4")] {
            let reading = estimate_pitch(&sine_wave(frequency, 48_000), 48_000).unwrap();
            assert_eq!(reading.note.as_deref(), Some(expected_note));
            assert!((reading.frequency_hz.unwrap() - frequency).abs() < 1.0);
        }
    }

    #[test]
    fn tuner_ignores_silence() {
        assert!(estimate_pitch(&vec![0.0; 4096], 48_000).is_none());
    }

    #[test]
    fn invalid_audio_input_is_silenced_and_extreme_input_is_bounded() {
        assert_eq!(super::sanitize_audio_input(f32::NAN), 0.0);
        assert_eq!(super::sanitize_audio_input(f32::INFINITY), 0.0);
        assert_eq!(super::sanitize_audio_input(f32::NEG_INFINITY), 0.0);
        assert_eq!(super::sanitize_audio_input(0.5), 0.5);
        assert_eq!(super::sanitize_audio_input(f32::MAX), 4.0);
        assert_eq!(super::sanitize_audio_input(f32::MIN), -4.0);
    }

    #[test]
    fn stream_errors_only_stop_engine_for_unavailable_devices() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut report = super::stream_error_callback("test", sender);
        report(cpal::ErrorKind::Xrun.into());
        assert!(receiver.try_recv().is_err());
        report(cpal::ErrorKind::DeviceNotAvailable.into());
        assert!(matches!(
            receiver.try_recv(),
            Ok(super::AudioWorkerMessage::DeviceUnavailable(_))
        ));
    }

    #[test]
    #[ignore]
    fn measure_voice_pitch_analysis_cost() {
        let samples = sine_wave(220.0, 48_000);
        let started = std::time::Instant::now();
        for _ in 0..20 {
            std::hint::black_box(estimate_scale_correction(&samples, 48_000, 0, 0));
        }
        eprintln!("pitch analysis per window: {:?}", started.elapsed() / 20);
    }

    #[test]
    fn autotune_holds_pitch_through_short_unvoiced_hops() {
        let mut target = PitchTargetHold::default();
        assert_eq!(target.update(Some(-1.0)), -1.0);
        for _ in 0..6 {
            assert_eq!(target.update(None), -1.0);
        }
        assert!((target.update(None) + 0.65).abs() < f32::EPSILON);
        target.reset();
        assert_eq!(target.update(None), 0.0);
    }

    #[test]
    fn autotune_targets_the_selected_scale() {
        let f_natural = sine_wave(349.23, 48_000);
        let f_sharp = sine_wave(369.99, 48_000);
        let a_major_correction = estimate_scale_correction(&f_natural, 48_000, 9, 1).unwrap();
        let c_minor_correction = estimate_scale_correction(&f_sharp, 48_000, 0, 2).unwrap();
        let chromatic_correction = estimate_scale_correction(&f_natural, 48_000, 9, 0).unwrap();

        assert!((a_major_correction.abs() - 1.0).abs() < 0.05);
        assert!((c_minor_correction.abs() - 1.0).abs() < 0.05);
        assert!(chromatic_correction.abs() < 0.05);
    }

    #[test]
    fn voice_pitch_analyzer_responds_with_short_windows_at_supported_rates() {
        for (sample_rate, frequency, target, window_size) in
            [(48_000, 225.0, 220.0_f32, 2048), (96_000, 56.0, 55.0, 4096)]
        {
            let state = std::sync::Arc::new(super::VoicePitchState::default());
            let mut settings = EffectSettings::default();
            settings.voice.enabled = true;
            settings.voice.autotune = true;
            state.configure(&settings.voice);
            let (mut producer, consumer) = rtrb::RingBuffer::new(4096);
            let _analyzer =
                super::VoicePitchAnalyzer::spawn(consumer, sample_rate, state.clone()).unwrap();

            for sample in sine_wave(frequency, sample_rate)
                .into_iter()
                .take(window_size)
            {
                producer.push(sample).unwrap();
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while state.correction() == 0.0 && std::time::Instant::now() < deadline {
                std::thread::yield_now();
            }
            assert!(
                (state.correction() - 12.0 * (target / frequency).log2()).abs() < 0.1,
                "{sample_rate} Hz, {frequency} Hz: correction {} semitones",
                state.correction()
            );
        }
    }

    #[test]
    fn autotuned_voice_output_is_detected_on_the_target_note() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.tune_strength = 1.0;
        settings.voice.output_level = 1.0;
        let shared = SharedEffectSettings::new(&settings);
        let mut processor = VoiceProcessor::new(sample_rate);
        let mut output = Vec::with_capacity(sample_rate as usize);

        for index in 0..sample_rate {
            let input = (TAU * 440.0 * index as f32 / sample_rate as f32).sin() * 0.2;
            output.push(processor.process(input, shared.snapshot().voice, 1.0));
        }

        let reading = estimate_pitch(&output[12_000..16_096], sample_rate).unwrap();
        assert_eq!(reading.note.as_deref(), Some("A#4"));
        assert!(
            reading.cents.unwrap().abs() < 5.0,
            "corrected pitch: {} Hz, {} cents",
            reading.frequency_hz.unwrap(),
            reading.cents.unwrap()
        );
    }

    #[test]
    fn autotune_detects_and_corrects_changing_voice_notes() {
        let sample_rate = 48_000;
        let mut settings = EffectSettings::default();
        settings.voice.enabled = true;
        settings.voice.autotune = true;
        settings.voice.tune_strength = 1.0;
        settings.voice.compression = 0.0;
        settings.voice.output_level = 1.0;
        let snapshot = SharedEffectSettings::new(&settings).snapshot().voice;
        let mut processor = VoiceProcessor::new(sample_rate);
        let mut input = Vec::new();
        let mut output = Vec::new();
        let mut correction = 0.0;
        let mut phase = 0.0;

        for index in 0..sample_rate * 2 {
            let frequency = if index < sample_rate { 225.0 } else { 251.0 };
            phase += TAU * frequency / sample_rate as f32;
            let sample = 0.2 * phase.sin() + 0.08 * (2.0 * phase).sin();
            input.push(sample);
            if input.len() >= 2048 && input.len() % 512 == 0 {
                correction =
                    estimate_scale_correction(&input[input.len() - 2048..], sample_rate, 0, 0)
                        .unwrap_or(correction);
            }
            output.push(processor.process(sample, snapshot, correction));
        }

        for (start, target) in [(24_000, 220.0), (72_000, 246.94)] {
            let reading = estimate_pitch(&output[start..start + 4096], sample_rate).unwrap();
            let actual = reading.frequency_hz.unwrap();
            assert!(
                (1200.0 * (actual / target).log2()).abs() < 8.0,
                "target {target} Hz, output {actual} Hz"
            );
        }
    }

    #[test]
    fn audio_devices_use_friendly_linux_names_and_hide_monitors() {
        let mut cards = HashMap::new();
        cards.insert("USB_1".to_owned(), "Scarlett Solo USB".to_owned());

        assert_eq!(
            friendly_device_name("hw:CARD=USB_1,DEV=0", &cards),
            "Scarlett Solo USB"
        );
        assert_eq!(
            friendly_device_name("default", &cards),
            "Padrão do sistema (PipeWire)"
        );
        assert!(is_monitor_device("alsa_output.usb-device.monitor"));
        assert!(!is_monitor_device("Logitech G430"));
        assert!(is_supported_pcm("default"));
        assert!(is_supported_pcm("plughw:CARD=USB_1,DEV=0"));
        assert!(!is_supported_pcm("hw:CARD=USB_1,DEV=0"));
        assert!(!is_supported_pcm("sysdefault:CARD=USB_1"));
        assert_eq!(
            input_channel_name("Scarlett Solo USB", 0, 2),
            "Scarlett Solo USB • Microfone (Input 1 / XLR)"
        );
        assert_eq!(
            input_channel_name("Scarlett Solo USB", 1, 2),
            "Scarlett Solo USB • Instrumento (Input 2)"
        );
    }

    #[test]
    fn adaptive_stream_rate_stays_steady_with_matched_clocks_over_ten_minutes() {
        let (mut producer, mut consumer) = rtrb::RingBuffer::new(32_768);
        let mut stream = super::AdaptiveStream::new(48_000);
        for block in 0..(48_000 * 600 / 512) {
            for _ in 0..512 {
                producer.push(0.1).unwrap();
            }
            stream.begin_block(&mut consumer, 512);
            for _ in 0..512 {
                stream.next_sample(&mut consumer);
            }
            stream.end_block(&consumer);
            if block > 48_000 * 60 / 512 {
                assert!(
                    (stream.step - 1.0).abs() < 0.001,
                    "rate drifted to {} at block {block}",
                    stream.step
                );
            }
        }
    }

    #[test]
    fn adaptive_stream_handles_faster_slower_and_huge_burst_clocks_without_glitches() {
        use std::f32::consts::TAU;

        // Test both matched/small bursts (512 in / 256 out) AND pathological ALSA bursts (8192 in / 512 out).
        for (input_rate, in_burst, out_block) in [
            (47_940.0_f32, 512_usize, 256_usize),
            (48_000.0, 512, 256),
            (48_060.0, 512, 256),
            (47_960.0, 8192, 512),
            (48_040.0, 8192, 512),
        ] {
            let output_rate = 48_000_u32;
            let (mut producer, mut consumer) = rtrb::RingBuffer::new(32_768);
            let mut stream = super::AdaptiveStream::new(output_rate);

            // Simulate an oversized initial ALSA callback when buffer is nearly empty.
            for i in 0..256 {
                let s = 0.5 * (TAU * 220.0 * i as f32 / input_rate).sin();
                producer.push(s).unwrap();
            }
            stream.begin_block(&mut consumer, 8192);
            for _ in 0..8192 {
                assert_eq!(stream.next_sample(&mut consumer), 0.0);
            }

            let mut in_generated = 256_usize;
            let mut in_accum = 0.0_f32;
            let mut prev_out = 0.0_f32;
            let mut max_step = 0.0_f32;
            let mut steady_rms_sum = 0.0_f32;
            let mut steady_count = 0_usize;

            let total_blocks = (output_rate as usize * 20) / out_block;
            let settle_blocks = (output_rate as usize * 2) / out_block;
            for block in 0..total_blocks {
                in_accum += out_block as f32 * (input_rate / output_rate as f32);
                while in_accum >= in_burst as f32 {
                    for _ in 0..in_burst {
                        let s = 0.5 * (TAU * 220.0 * in_generated as f32 / input_rate).sin();
                        producer.push(s).unwrap();
                        in_generated += 1;
                    }
                    in_accum -= in_burst as f32;
                }

                stream.begin_block(&mut consumer, out_block);
                for _ in 0..out_block {
                    let out = stream.next_sample(&mut consumer);
                    if block > settle_blocks {
                        let step = (out - prev_out).abs();
                        max_step = max_step.max(step);
                        steady_rms_sum += out * out;
                        steady_count += 1;
                    }
                    prev_out = out;
                }
                stream.end_block(&consumer);
            }

            let rms = (steady_rms_sum / steady_count as f32).sqrt();
            // Natural max step of 0.5 * sin(2π * 220 * t) at 48 kHz is ~0.0144.
            assert!(
                max_step < 0.03,
                "glitch at rate={input_rate} burst={in_burst}: max_step={max_step}"
            );
            assert!(
                (rms - 0.3535).abs() < 0.02,
                "unexpected RMS at rate={input_rate} burst={in_burst}: {rms}"
            );
        }
    }
}

fn build_output_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    sample_format: SampleFormat,
    consumer: Consumer<f32>,
    voice_consumer: Consumer<f32>,
    effect_settings: Arc<SharedEffectSettings>,
    sample_rate: u32,
    voice_pitch_state: Arc<VoicePitchState>,
    looper_state: Arc<SharedLooperState>,
    metronome_state: Arc<SharedMetronomeState>,
    error_sender: Sender<AudioWorkerMessage>,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let error_callback = stream_error_callback("Saida de audio", error_sender);

    match sample_format {
        SampleFormat::F32 => build_output::<f32>(
            device,
            config,
            channels,
            consumer,
            voice_consumer,
            Arc::clone(&effect_settings),
            sample_rate,
            Arc::clone(&voice_pitch_state),
            Arc::clone(&looper_state),
            Arc::clone(&metronome_state),
            error_callback,
        )
        .map_err(|error| error.to_string()),
        SampleFormat::I16 => build_output::<i16>(
            device,
            config,
            channels,
            consumer,
            voice_consumer,
            Arc::clone(&effect_settings),
            sample_rate,
            Arc::clone(&voice_pitch_state),
            Arc::clone(&looper_state),
            Arc::clone(&metronome_state),
            error_callback,
        )
        .map_err(|error| error.to_string()),
        SampleFormat::U16 => build_output::<u16>(
            device,
            config,
            channels,
            consumer,
            voice_consumer,
            Arc::clone(&effect_settings),
            sample_rate,
            Arc::clone(&voice_pitch_state),
            Arc::clone(&looper_state),
            Arc::clone(&metronome_state),
            error_callback,
        )
        .map_err(|error| error.to_string()),
        format => Err(format!("Unsupported output sample format: {format:?}")),
    }
    .map_err(|error| format!("Could not create output stream: {error}"))
}

fn build_output<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    mut consumer: Consumer<f32>,
    mut voice_consumer: Consumer<f32>,
    effect_settings: Arc<SharedEffectSettings>,
    sample_rate: u32,
    voice_pitch_state: Arc<VoicePitchState>,
    looper_state: Arc<SharedLooperState>,
    metronome_state: Arc<SharedMetronomeState>,
    error_callback: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let mut processor = RackProcessor::new(sample_rate);
    let mut voice_processor = VoiceProcessor::new(sample_rate);
    let mut looper = LooperProcessor::new(sample_rate);
    let mut metronome = MetronomeProcessor::new(sample_rate);
    let mut guitar_alignment_delay = AlignmentDelay::default();
    let mut guitar_stream = AdaptiveStream::new(sample_rate);
    let mut voice_stream = AdaptiveStream::new(sample_rate);
    let mut guitar_gain = if effect_settings.snapshot().guitar_enabled {
        1.0_f32
    } else {
        0.0_f32
    };
    let guitar_gain_step = 1.0 - (-1.0 / (sample_rate as f32 * 0.005)).exp();
    let voice_hp_alpha = (-std::f32::consts::TAU * 75.0 / sample_rate as f32).exp();
    let mut voice_hp_prev_in = 0.0_f32;
    let mut voice_hp_prev_out = 0.0_f32;
    device.build_output_stream(
        config.clone(),
        move |data: &mut [T], _| {
            let settings = effect_settings.snapshot();
            let voice_settings = settings.voice;
            let frames = data.len() / channels;
            guitar_stream.begin_block(&mut consumer, frames);
            voice_stream.begin_block(&mut voice_consumer, frames);
            looper.poll_actions(&looper_state);
            let voice_correction = voice_pitch_state.correction();
            let voice_period = voice_pitch_state.period_samples();
            let guitar_target = if settings.guitar_enabled { 1.0 } else { 0.0 };

            for frame in data.chunks_mut(channels) {
                let input = guitar_stream.next_sample(&mut consumer);
                guitar_gain += (guitar_target - guitar_gain) * guitar_gain_step;
                let guitar = if guitar_gain > 1.0e-5 {
                    let processed = processor.process(input, settings);
                    guitar_alignment_delay
                        .process(processed, voice_settings.enabled && voice_settings.autotune)
                        * guitar_gain
                } else {
                    0.0
                };
                let voice_raw = voice_stream.next_sample(&mut voice_consumer);
                let voice_hp =
                    voice_hp_alpha * (voice_hp_prev_out + voice_raw - voice_hp_prev_in);
                voice_hp_prev_in = voice_raw;
                voice_hp_prev_out = if voice_hp.is_finite() { voice_hp } else { 0.0 };
                let voice = voice_processor.process_with_period(
                    voice_hp_prev_out,
                    voice_settings,
                    voice_correction,
                    voice_period,
                );
                let loop_out = looper.process(guitar, voice, &looper_state);
                // Metronome is mixed strictly after the looper so clicks are never recorded into loops.
                let click = metronome.process(&metronome_state);
                let sample = soft_limit(guitar + voice + loop_out + click);
                frame.fill(T::from_sample(sample));
            }
            guitar_stream.end_block(&consumer);
            voice_stream.end_block(&voice_consumer);
            looper.publish_status(&looper_state);
        },
        error_callback,
        None,
    )
}

fn hermite4(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

struct AdaptiveStream {
    sample_rate: u32,
    active: bool,
    avg_period: f32,
    est_burst: f32,
    last_end_slots: usize,
    has_end_slots: bool,
    avg_fill: f32,
    rate_offset: f32,
    step: f32,
    phase: f32,
    history: [f32; 4],
    fade_gain: f32,
    fade_step: f32,
    starved_samples: usize,
}

impl AdaptiveStream {
    fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(1) as f32;
        let initial_target = (sr * 0.025).max(512.0);
        Self {
            sample_rate: sample_rate.max(1),
            active: false,
            avg_period: (sr * 0.010).max(256.0),
            est_burst: (sr * 0.010).max(256.0),
            last_end_slots: 0,
            has_end_slots: false,
            avg_fill: initial_target,
            rate_offset: 0.0,
            step: 1.0,
            phase: 0.0,
            history: [0.0; 4],
            fade_gain: 0.0,
            fade_step: 1.0 / (sr * 0.005).max(1.0),
            starved_samples: 0,
        }
    }

    fn target_fill(&self) -> f32 {
        let min_target = (self.sample_rate as f32 * 0.022).max(512.0);
        // Average fill across a sawtooth burst of size B is ~B/2 above the floor;
        // keeping target >= 0.75 * est_burst + avg_period ensures the floor stays well above 0.
        let burst_target = self.est_burst * 0.8 + self.avg_period * 1.25;
        burst_target.max(min_target).min(16_384.0)
    }

    fn begin_block(&mut self, consumer: &mut Consumer<f32>, frames: usize) {
        if frames == 0 {
            return;
        }
        let available = consumer.slots();
        if self.has_end_slots && available > self.last_end_slots {
            let pushed = (available - self.last_end_slots) as f32;
            if pushed <= 16_384.0 {
                if pushed > self.est_burst {
                    self.est_burst = pushed;
                } else {
                    self.est_burst = self.est_burst * 0.998 + pushed * 0.002;
                }
            }
        }

        // Ignore one-off huge ALSA startup buffer fills when estimating steady period size.
        if frames <= (self.sample_rate as usize / 10).max(2048) {
            self.avg_period += 0.1 * (frames as f32 - self.avg_period);
        }

        let target = self.target_fill();

        // Emergency cap only if severe pause accumulated > ~350 ms above target.
        let emergency_cap = (self.sample_rate as usize / 3)
            .max(target as usize * 3)
            .min(28_000);
        if available > emergency_cap {
            let keep = (target as usize + frames.min(2048)).min(available);
            if available > keep {
                drop_samples(consumer, available - keep);
            }
            self.avg_fill = target;
            self.fade_gain = 0.0;
        }

        let available = consumer.slots();
        if !self.active {
            let needed = (target as usize).max(frames.min(8192) + 64);
            if available >= needed && frames <= available {
                for slot in &mut self.history {
                    *slot = sanitize_audio_input(consumer.pop().unwrap_or(0.0));
                }
                self.phase = 0.0;
                self.avg_fill = consumer.slots() as f32;
                self.active = true;
                self.fade_gain = 0.0;
                self.starved_samples = 0;
            }
            return;
        }

        let midpoint = available as f32 - (frames as f32 * 0.5);
        let alpha = (frames as f32 / (self.sample_rate as f32 * 0.35)).clamp(0.005, 0.08);
        self.avg_fill += alpha * (midpoint - self.avg_fill);
        // PI criticamente amortecido; o erro em segundos independe do tamanho do alvo.
        let error = (self.avg_fill - target) / self.sample_rate as f32;
        let dt = frames as f32 / self.sample_rate as f32;
        self.rate_offset = (self.rate_offset + error * 0.0064 * dt).clamp(-0.004, 0.004);
        self.step = (1.0 + self.rate_offset + error * 0.16).clamp(0.996, 1.004);
    }

    fn end_block(&mut self, consumer: &Consumer<f32>) {
        self.last_end_slots = consumer.slots();
        self.has_end_slots = true;
    }

    fn next_sample(&mut self, consumer: &mut Consumer<f32>) -> f32 {
        if !self.active {
            self.history[3] *= 0.985;
            return self.history[3];
        }

        while self.phase >= 1.0 {
            match consumer.pop() {
                Ok(sample) => {
                    self.history[0] = self.history[1];
                    self.history[1] = self.history[2];
                    self.history[2] = self.history[3];
                    self.history[3] = sanitize_audio_input(sample);
                    self.phase -= 1.0;
                    self.starved_samples = 0;
                }
                Err(_) => {
                    self.phase = 1.0;
                    self.starved_samples += 1;
                    if self.starved_samples > (self.sample_rate as usize / 100).max(64) {
                        self.active = false;
                        self.fade_gain = 0.0;
                    }
                    self.history[3] *= 0.992;
                    return self.history[3];
                }
            }
        }

        let sample = hermite4(
            self.history[0],
            self.history[1],
            self.history[2],
            self.history[3],
            self.phase,
        );
        self.phase += self.step;
        self.fade_gain = (self.fade_gain + self.fade_step).min(1.0);
        sample * self.fade_gain
    }
}

fn drop_samples(consumer: &mut Consumer<f32>, count: usize) -> usize {
    let mut dropped = 0;
    while dropped < count && consumer.pop().is_ok() {
        dropped += 1;
    }
    dropped
}

fn sanitize_audio_input(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-4.0, 4.0)
    } else {
        0.0
    }
}

struct AlignmentDelay {
    samples: [f32; 480],
    index: usize,
    enabled: bool,
}

impl Default for AlignmentDelay {
    fn default() -> Self {
        Self {
            samples: [0.0; 480],
            index: 0,
            enabled: false,
        }
    }
}

impl AlignmentDelay {
    fn process(&mut self, sample: f32, enabled: bool) -> f32 {
        if self.enabled != enabled {
            self.samples.fill(0.0);
            self.index = 0;
            self.enabled = enabled;
        }
        if !enabled {
            return sample;
        }

        let delayed = self.samples[self.index];
        self.samples[self.index] = sample;
        self.index = (self.index + 1) % self.samples.len();
        delayed
    }
}
