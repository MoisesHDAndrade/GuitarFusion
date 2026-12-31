//! Lock-free real-time metronome mixed post-looper so clicks never enter loop recordings.
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

pub struct SharedMetronomeState {
    enabled: AtomicBool,
    bpm: AtomicU32,
    beats_per_bar: AtomicU8,
    volume: AtomicU32,
}

impl Default for SharedMetronomeState {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            bpm: AtomicU32::new(120.0_f32.to_bits()),
            beats_per_bar: AtomicU8::new(4),
            volume: AtomicU32::new(0.5_f32.to_bits()),
        }
    }
}

impl SharedMetronomeState {
    pub fn set_config(&self, enabled: bool, bpm: f32, beats_per_bar: u8, volume: f32) {
        let safe_bpm = if bpm.is_finite() {
            bpm.clamp(40.0, 240.0)
        } else {
            120.0
        };
        let safe_beats = match beats_per_bar {
            2 | 3 | 4 | 6 => beats_per_bar,
            _ => 4,
        };
        let safe_volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.bpm.store(safe_bpm.to_bits(), Ordering::Relaxed);
        self.beats_per_bar.store(safe_beats, Ordering::Relaxed);
        self.volume.store(safe_volume.to_bits(), Ordering::Relaxed);
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    fn snapshot(&self) -> (bool, f32, u8, f32) {
        (
            self.enabled.load(Ordering::Relaxed),
            f32::from_bits(self.bpm.load(Ordering::Relaxed)),
            self.beats_per_bar.load(Ordering::Relaxed).max(1),
            f32::from_bits(self.volume.load(Ordering::Relaxed)),
        )
    }
}

pub struct MetronomeProcessor {
    sample_rate: f32,
    was_enabled: bool,
    samples_until_beat: f32,
    beat_index: u8,
    click_age: u32,
    click_len: u32,
    click_freq: f32,
    click_accent: f32,
    click_phase: f32,
}

impl MetronomeProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1) as f32;
        Self {
            sample_rate,
            was_enabled: false,
            samples_until_beat: 0.0,
            beat_index: 0,
            click_age: u32::MAX,
            click_len: (sample_rate * 0.024).round() as u32,
            click_freq: 1320.0,
            click_accent: 1.0,
            click_phase: 0.0,
        }
    }

    pub fn process(&mut self, shared: &SharedMetronomeState) -> f32 {
        let (enabled, bpm, beats_per_bar, volume) = shared.snapshot();
        if !enabled {
            self.was_enabled = false;
            self.samples_until_beat = 0.0;
            self.beat_index = 0;
            self.click_age = u32::MAX;
            return 0.0;
        }

        if !self.was_enabled {
            self.was_enabled = true;
            self.samples_until_beat = 0.0;
            self.beat_index = 0;
        }

        if self.samples_until_beat <= 0.0 {
            let is_accent = self.beat_index == 0;
            self.click_freq = if is_accent { 1320.0 } else { 880.0 };
            self.click_accent = if is_accent { 0.85 } else { 0.55 };
            self.click_age = 0;
            self.click_phase = 0.0;
            self.beat_index = (self.beat_index + 1) % beats_per_bar;
            self.samples_until_beat += self.sample_rate * 60.0 / bpm;
        }
        self.samples_until_beat -= 1.0;

        if self.click_age < self.click_len {
            let progress = self.click_age as f32 / self.click_len.max(1) as f32;
            let envelope = (-progress * 8.5).exp();
            let sample = self.click_phase.sin() * envelope * self.click_accent * volume;
            self.click_phase = (self.click_phase + TAU * self.click_freq / self.sample_rate) % TAU;
            self.click_age += 1;
            sample
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MetronomeProcessor, SharedMetronomeState};

    #[test]
    fn metronome_is_silent_when_disabled_and_clicks_at_configured_bpm() {
        let shared = SharedMetronomeState::default();
        let mut metro = MetronomeProcessor::new(48_000);
        for _ in 0..1000 {
            assert_eq!(metro.process(&shared), 0.0);
        }

        shared.set_config(true, 120.0, 4, 1.0);
        // At 120 BPM and 48 kHz, beats occur every 24,000 samples (0, 24_000, ...).
        let samples: Vec<f32> = (0..48_000).map(|_| metro.process(&shared)).collect();
        let first_peak = samples[0..500]
            .iter()
            .fold(0.0_f32, |acc, s| acc.max(s.abs()));
        let quiet_middle = samples[10_000..15_000]
            .iter()
            .fold(0.0_f32, |acc, s| acc.max(s.abs()));
        let second_peak = samples[24_000..24_500]
            .iter()
            .fold(0.0_f32, |acc, s| acc.max(s.abs()));

        assert!(first_peak > 0.5, "beat 1 peak: {first_peak}");
        assert!(quiet_middle < 1e-6, "middle should be silent: {quiet_middle}");
        assert!(second_peak > 0.3, "beat 2 peak: {second_peak}");
        assert!(first_peak > second_peak, "beat 1 should be accented");
    }
}

