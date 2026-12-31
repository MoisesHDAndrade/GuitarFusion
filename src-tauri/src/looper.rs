//! Lock-free real-time audio looper for guitar and voice.
use crate::effects::soft_limit;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

const MAX_LOOP_SECONDS: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum LooperMode {
    Empty = 0,
    Recording = 1,
    Playing = 2,
    Overdubbing = 3,
    Stopped = 4,
}

impl LooperMode {
    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Recording,
            2 => Self::Playing,
            3 => Self::Overdubbing,
            4 => Self::Stopped,
            _ => Self::Empty,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Recording => "recording",
            Self::Playing => "playing",
            Self::Overdubbing => "overdubbing",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum LooperAction {
    None = 0,
    Pedal = 1,
    Stop = 2,
    Clear = 3,
    Undo = 4,
    Overdub = 5,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum LooperSource {
    Both = 0,
    Guitar = 1,
    Voice = 2,
}

impl LooperSource {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Guitar,
            2 => Self::Voice,
            _ => Self::Both,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LooperStatus {
    pub mode: &'static str,
    pub position_ms: u32,
    pub duration_ms: u32,
    pub can_undo: bool,
    pub layers: u32,
    pub source: u8,
    pub level: f32,
}

pub struct SharedLooperState {
    pending_action: AtomicU8,
    source: AtomicU8,
    level: AtomicU32,
    mode: AtomicU8,
    position_ms: AtomicU32,
    duration_ms: AtomicU32,
    can_undo: AtomicBool,
    layers: AtomicU32,
}

impl Default for SharedLooperState {
    fn default() -> Self {
        Self {
            pending_action: AtomicU8::new(LooperAction::None as u8),
            source: AtomicU8::new(LooperSource::Both as u8),
            level: AtomicU32::new(0.85_f32.to_bits()),
            mode: AtomicU8::new(LooperMode::Empty as u8),
            position_ms: AtomicU32::new(0),
            duration_ms: AtomicU32::new(0),
            can_undo: AtomicBool::new(false),
            layers: AtomicU32::new(0),
        }
    }
}

impl SharedLooperState {
    pub fn trigger(&self, action: LooperAction) {
        self.pending_action.store(action as u8, Ordering::Release);
    }

    pub fn set_config(&self, source: u8, level: f32) {
        self.source
            .store(LooperSource::from_u8(source) as u8, Ordering::Relaxed);
        let safe_level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.85
        };
        self.level.store(safe_level.to_bits(), Ordering::Relaxed);
    }

    pub fn reset_status(&self) {
        self.pending_action
            .store(LooperAction::None as u8, Ordering::Relaxed);
        self.mode
            .store(LooperMode::Empty as u8, Ordering::Relaxed);
        self.position_ms.store(0, Ordering::Relaxed);
        self.duration_ms.store(0, Ordering::Relaxed);
        self.can_undo.store(false, Ordering::Relaxed);
        self.layers.store(0, Ordering::Relaxed);
    }

    pub fn status(&self) -> LooperStatus {
        LooperStatus {
            mode: LooperMode::from_u8(self.mode.load(Ordering::Relaxed)).as_str(),
            position_ms: self.position_ms.load(Ordering::Relaxed),
            duration_ms: self.duration_ms.load(Ordering::Relaxed),
            can_undo: self.can_undo.load(Ordering::Relaxed),
            layers: self.layers.load(Ordering::Relaxed),
            source: self.source.load(Ordering::Relaxed),
            level: f32::from_bits(self.level.load(Ordering::Relaxed)),
        }
    }

    fn take_action(&self) -> LooperAction {
        match self
            .pending_action
            .swap(LooperAction::None as u8, Ordering::AcqRel)
        {
            1 => LooperAction::Pedal,
            2 => LooperAction::Stop,
            3 => LooperAction::Clear,
            4 => LooperAction::Undo,
            5 => LooperAction::Overdub,
            _ => LooperAction::None,
        }
    }

    fn source(&self) -> LooperSource {
        LooperSource::from_u8(self.source.load(Ordering::Relaxed))
    }

    fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    fn publish(
        &self,
        mode: LooperMode,
        position: usize,
        loop_len: usize,
        sample_rate: u32,
        can_undo: bool,
        layers: u32,
    ) {
        let sr = sample_rate.max(1) as u64;
        self.mode.store(mode as u8, Ordering::Relaxed);
        self.position_ms
            .store(((position as u64 * 1000) / sr) as u32, Ordering::Relaxed);
        self.duration_ms
            .store(((loop_len as u64 * 1000) / sr) as u32, Ordering::Relaxed);
        self.can_undo.store(can_undo, Ordering::Relaxed);
        self.layers.store(layers, Ordering::Relaxed);
    }
}

pub struct LooperProcessor {
    sample_rate: u32,
    buffer: Vec<f32>,
    undo_buffer: Vec<f32>,
    mode: LooperMode,
    loop_len: usize,
    position: usize,
    can_undo: bool,
    layers: u32,
    undo_layers: u32,
}

impl LooperProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let capacity = (sample_rate as usize * MAX_LOOP_SECONDS).max(48_000);
        Self {
            sample_rate: sample_rate.max(1),
            buffer: vec![0.0; capacity],
            undo_buffer: vec![0.0; capacity],
            mode: LooperMode::Empty,
            loop_len: 0,
            position: 0,
            can_undo: false,
            layers: 0,
            undo_layers: 0,
        }
    }

    pub fn poll_actions(&mut self, shared: &SharedLooperState) {
        match shared.take_action() {
            LooperAction::None => {}
            LooperAction::Pedal => self.handle_pedal(),
            LooperAction::Stop => self.handle_stop(),
            LooperAction::Clear => self.handle_clear(),
            LooperAction::Undo => self.handle_undo(),
            LooperAction::Overdub => self.handle_overdub(),
        }
    }

    pub fn publish_status(&self, shared: &SharedLooperState) {
        shared.publish(
            self.mode,
            self.position,
            self.loop_len,
            self.sample_rate,
            self.can_undo,
            self.layers,
        );
    }

    pub fn process(&mut self, guitar: f32, voice: f32, shared: &SharedLooperState) -> f32 {
        let source_sample = match shared.source() {
            LooperSource::Both => guitar + voice,
            LooperSource::Guitar => guitar,
            LooperSource::Voice => voice,
        };
        let level = shared.level();

        match self.mode {
            LooperMode::Empty | LooperMode::Stopped => 0.0,
            LooperMode::Recording => {
                if self.loop_len < self.buffer.len() {
                    self.buffer[self.loop_len] = source_sample;
                    self.loop_len += 1;
                    self.position = self.loop_len;
                }
                if self.loop_len >= self.buffer.len() {
                    self.finalize_recording(LooperMode::Playing);
                }
                0.0
            }
            LooperMode::Playing => {
                if self.loop_len == 0 {
                    self.mode = LooperMode::Empty;
                    return 0.0;
                }
                let out = self.buffer[self.position] * level;
                self.position = (self.position + 1) % self.loop_len;
                out
            }
            LooperMode::Overdubbing => {
                if self.loop_len == 0 {
                    self.mode = LooperMode::Empty;
                    return 0.0;
                }
                let existing = self.buffer[self.position];
                self.buffer[self.position] = soft_limit(existing + source_sample);
                self.position = (self.position + 1) % self.loop_len;
                existing * level
            }
        }
    }

    fn start_overdub(&mut self) {
        if self.loop_len == 0 {
            return;
        }
        self.undo_buffer[..self.loop_len].copy_from_slice(&self.buffer[..self.loop_len]);
        self.undo_layers = self.layers;
        self.layers = self.layers.saturating_add(1);
        self.can_undo = true;
        self.mode = LooperMode::Overdubbing;
    }

    fn handle_overdub(&mut self) {
        match self.mode {
            LooperMode::Playing => self.start_overdub(),
            LooperMode::Stopped => {
                if self.loop_len > 0 {
                    self.position = 0;
                    self.start_overdub();
                }
            }
            LooperMode::Overdubbing => {
                self.mode = LooperMode::Playing;
            }
            LooperMode::Empty | LooperMode::Recording => {}
        }
    }

    fn handle_pedal(&mut self) {
        match self.mode {
            LooperMode::Empty => {
                self.loop_len = 0;
                self.position = 0;
                self.can_undo = false;
                self.layers = 0;
                self.undo_layers = 0;
                self.mode = LooperMode::Recording;
            }
            LooperMode::Recording => {
                self.finalize_recording(LooperMode::Playing);
            }
            LooperMode::Playing => {
                self.start_overdub();
            }
            LooperMode::Overdubbing => {
                self.mode = LooperMode::Playing;
            }
            LooperMode::Stopped => {
                if self.loop_len > 0 {
                    self.position = 0;
                    self.mode = LooperMode::Playing;
                } else {
                    self.mode = LooperMode::Empty;
                }
            }
        }
    }

    fn handle_stop(&mut self) {
        match self.mode {
            LooperMode::Recording => self.finalize_recording(LooperMode::Stopped),
            LooperMode::Playing | LooperMode::Overdubbing => {
                self.position = 0;
                self.mode = LooperMode::Stopped;
            }
            LooperMode::Empty | LooperMode::Stopped => {}
        }
    }

    fn handle_clear(&mut self) {
        self.mode = LooperMode::Empty;
        self.loop_len = 0;
        self.position = 0;
        self.can_undo = false;
        self.layers = 0;
        self.undo_layers = 0;
    }

    fn handle_undo(&mut self) {
        if !self.can_undo || self.loop_len == 0 {
            return;
        }
        std::mem::swap(&mut self.buffer, &mut self.undo_buffer);
        std::mem::swap(&mut self.layers, &mut self.undo_layers);
        if self.mode == LooperMode::Overdubbing {
            self.mode = LooperMode::Playing;
        }
    }

    fn finalize_recording(&mut self, next_mode: LooperMode) {
        if self.loop_len < 64 {
            self.handle_clear();
            return;
        }
        // Apply a short fade at loop boundaries to prevent seam clicks.
        let fade = (self.sample_rate as usize / 300).clamp(16, self.loop_len / 4);
        for index in 0..fade {
            let gain = index as f32 / fade as f32;
            self.buffer[index] *= gain;
            self.buffer[self.loop_len - 1 - index] *= gain;
        }
        self.position = 0;
        self.layers = 1;
        self.undo_layers = 1;
        self.mode = next_mode;
    }
}

#[cfg(test)]
mod tests {
    use super::{LooperAction, LooperMode, LooperProcessor, LooperSource, SharedLooperState};

    #[test]
    fn looper_records_plays_overdubs_undoes_and_clears() {
        let shared = SharedLooperState::default();
        shared.set_config(LooperSource::Both as u8, 1.0);
        let mut looper = LooperProcessor::new(48_000);

        shared.trigger(LooperAction::Pedal);
        looper.poll_actions(&shared);
        assert_eq!(looper.mode, LooperMode::Recording);

        for _ in 0..2000 {
            assert_eq!(looper.process(0.25, 0.15, &shared), 0.0);
        }

        shared.trigger(LooperAction::Pedal);
        looper.poll_actions(&shared);
        assert_eq!(looper.mode, LooperMode::Playing);
        assert_eq!(looper.loop_len, 2000);

        // Middle of loop should play back recorded guitar + voice (0.40).
        let mut mid = 0.0;
        for index in 0..2000 {
            let out = looper.process(0.0, 0.0, &shared);
            if index == 1000 {
                mid = out;
            }
        }
        assert!((mid - 0.4).abs() < 0.01, "playback mid: {mid}");

        // Overdub an extra layer and verify Undo restores original layer.
        shared.trigger(LooperAction::Pedal);
        looper.poll_actions(&shared);
        assert_eq!(looper.mode, LooperMode::Overdubbing);
        for _ in 0..2000 {
            looper.process(0.2, 0.0, &shared);
        }
        shared.trigger(LooperAction::Pedal);
        looper.poll_actions(&shared);
        assert_eq!(looper.mode, LooperMode::Playing);
        assert!((looper.buffer[1000] - 0.6).abs() < 0.01);

        shared.trigger(LooperAction::Undo);
        looper.poll_actions(&shared);
        assert!((looper.buffer[1000] - 0.4).abs() < 0.01);

        shared.trigger(LooperAction::Clear);
        looper.poll_actions(&shared);
        assert_eq!(looper.mode, LooperMode::Empty);
        assert_eq!(looper.loop_len, 0);
    }

    #[test]
    fn looper_respects_source_selection() {
        let shared = SharedLooperState::default();
        shared.set_config(LooperSource::Voice as u8, 1.0);
        let mut looper = LooperProcessor::new(48_000);

        shared.trigger(LooperAction::Pedal);
        looper.poll_actions(&shared);
        for _ in 0..1000 {
            looper.process(0.5, 0.2, &shared);
        }
        shared.trigger(LooperAction::Pedal);
        looper.poll_actions(&shared);
        assert!((looper.buffer[500] - 0.2).abs() < 0.01);
    }
}

