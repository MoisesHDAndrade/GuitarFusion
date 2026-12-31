mod audio;
mod cab;
mod effects;
mod looper;
mod metronome;
mod presets;

use audio::{AudioControl, AudioDeviceList, TunerReading, TunerState};
use effects::EffectSettings;
use looper::{LooperAction, LooperStatus, SharedLooperState};
use metronome::SharedMetronomeState;
use presets::Preset;
use serde::Serialize;
use std::sync::Arc;
use std::sync::Mutex;
use tauri::State;

struct AudioSettings {
    control: Option<AudioControl>,
    effects: EffectSettings,
    tuner: Arc<TunerState>,
    looper: Arc<SharedLooperState>,
    metronome: Arc<SharedMetronomeState>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AudioStatus {
    running: bool,
    voice_capture_active: bool,
    tuner_enabled: bool,
    error: Option<String>,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            control: None,
            effects: EffectSettings::default(),
            tuner: Arc::new(TunerState::default()),
            looper: Arc::new(SharedLooperState::default()),
            metronome: Arc::new(SharedMetronomeState::default()),
        }
    }
}

#[tauri::command]
fn list_factory_presets() -> Vec<Preset> {
    presets::factory_presets()
}

#[tauri::command]
fn list_audio_devices() -> Result<AudioDeviceList, String> {
    audio::list_audio_devices()
}

#[tauri::command]
fn get_audio_status(state: State<'_, Mutex<AudioSettings>>) -> Result<AudioStatus, String> {
    let mut state = state.lock().map_err(|error| error.to_string())?;
    let error = if state
        .control
        .as_ref()
        .is_some_and(AudioControl::is_finished)
    {
        state.tuner.set_enabled(false);
        state.control.take().and_then(|control| control.failure())
    } else {
        None
    };
    Ok(AudioStatus {
        running: state.control.is_some(),
        voice_capture_active: state
            .control
            .as_ref()
            .is_some_and(AudioControl::voice_capture_active),
        tuner_enabled: state.control.is_some() && state.tuner.is_enabled(),
        error,
    })
}

#[tauri::command]
fn start_audio(
    input_id: String,
    input_channel: u16,
    voice_input_id: Option<String>,
    voice_input_channel: u16,
    output_id: String,
    settings: EffectSettings,
    state: State<'_, Mutex<AudioSettings>>,
) -> Result<(), String> {
    let mut state = state.lock().map_err(|error| error.to_string())?;
    if state.control.is_some() {
        return Err("Audio engine is already running".to_owned());
    }

    let settings = settings.normalized()?;
    state.looper.reset_status();
    let control = AudioControl::start(
        input_id,
        input_channel,
        voice_input_id,
        voice_input_channel,
        output_id,
        settings.clone(),
        Arc::clone(&state.tuner),
        Arc::clone(&state.looper),
        Arc::clone(&state.metronome),
    )?;
    state.effects = settings;
    state.control = Some(control);
    Ok(())
}

#[tauri::command]
fn stop_audio(state: State<'_, Mutex<AudioSettings>>) -> Result<(), String> {
    let mut state = state.lock().map_err(|error| error.to_string())?;
    if let Some(control) = state.control.take() {
        control.stop()?;
    }
    state.looper.reset_status();
    Ok(())
}

#[tauri::command]
fn set_effect_settings(
    settings: EffectSettings,
    state: State<'_, Mutex<AudioSettings>>,
) -> Result<(), String> {
    let settings = settings.normalized()?;
    let mut state = state.lock().map_err(|error| error.to_string())?;
    state.effects = settings;
    if let Some(control) = &state.control {
        control.set_effect_settings(&state.effects);
    }
    Ok(())
}

#[tauri::command]
fn set_tuner_enabled(enabled: bool, state: State<'_, Mutex<AudioSettings>>) -> Result<(), String> {
    let state = state.lock().map_err(|error| error.to_string())?;
    state.tuner.set_enabled(enabled);
    Ok(())
}

#[tauri::command]
fn get_tuner_reading(state: State<'_, Mutex<AudioSettings>>) -> Result<TunerReading, String> {
    let state = state.lock().map_err(|error| error.to_string())?;
    state.tuner.reading()
}

#[tauri::command]
fn looper_action(action: String, state: State<'_, Mutex<AudioSettings>>) -> Result<(), String> {
    let state = state.lock().map_err(|error| error.to_string())?;
    let parsed = match action.as_str() {
        "pedal" => LooperAction::Pedal,
        "overdub" => LooperAction::Overdub,
        "stop" => LooperAction::Stop,
        "clear" => LooperAction::Clear,
        "undo" => LooperAction::Undo,
        _ => return Err(format!("Unknown looper action: {action}")),
    };
    state.looper.trigger(parsed);
    Ok(())
}

#[tauri::command]
fn set_looper_config(
    source: u8,
    level: f32,
    state: State<'_, Mutex<AudioSettings>>,
) -> Result<(), String> {
    let state = state.lock().map_err(|error| error.to_string())?;
    state.looper.set_config(source, level);
    Ok(())
}

#[tauri::command]
fn get_looper_status(state: State<'_, Mutex<AudioSettings>>) -> Result<LooperStatus, String> {
    let state = state.lock().map_err(|error| error.to_string())?;
    Ok(state.looper.status())
}

#[tauri::command]
fn set_metronome_config(
    enabled: bool,
    bpm: f32,
    beats_per_bar: u8,
    volume: f32,
    state: State<'_, Mutex<AudioSettings>>,
) -> Result<(), String> {
    let state = state.lock().map_err(|error| error.to_string())?;
    state.metronome.set_config(enabled, bpm, beats_per_bar, volume);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(AudioSettings::default()))
        .invoke_handler(tauri::generate_handler![
            list_factory_presets,
            list_audio_devices,
            get_audio_status,
            start_audio,
            stop_audio,
            set_effect_settings,
            set_tuner_enabled,
            get_tuner_reading,
            looper_action,
            set_looper_config,
            get_looper_status,
            set_metronome_config
        ])
        .run(tauri::generate_context!())
        .expect("failed to run GuitarFusion");
}
