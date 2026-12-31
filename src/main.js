import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { createI18n } from "./i18n.js";
import { DEFAULT_RACK_ORDER, moveRackEffect, normalizeRackOrder, normalizeRackSelection, normalizeVoiceSelection } from "./rack.js";

const languageSelect = document.querySelector("#language-select");
const LANGUAGE_STORAGE_KEY = "guitarfusion.language";
const i18n = createI18n(document.body, localStorage.getItem(LANGUAGE_STORAGE_KEY));
const t = i18n.t;
const appVersion = document.querySelector("#app-version");
appVersion.textContent = `v${__APP_VERSION__}`;
getVersion().then((version) => {
  appVersion.textContent = `v${version}`;
}).catch(() => {});
languageSelect.value = localStorage.getItem(LANGUAGE_STORAGE_KEY) === "en" ? "en" : "pt-BR";
i18n.apply(languageSelect.value);
const inputSelect = document.querySelector("#input-device");
const voiceInputSelect = document.querySelector("#voice-input-device");
const outputSelect = document.querySelector("#output-device");
const engineToggle = document.querySelector("#engine-toggle");
const engineIndicator = document.querySelector("#engine-indicator");
const engineStatus = document.querySelector("#engine-status");
const refreshButton = document.querySelector("#refresh-devices");
const presetName = document.querySelector("#preset-name");
const savePresetButton = document.querySelector("#save-preset");
const assignShortcutButton = document.querySelector("#assign-preset-shortcut");
const clearShortcutButton = document.querySelector("#clear-preset-shortcut");
const presetButtons = document.querySelector("#preset-buttons");
const effectsRack = document.querySelector("#effects-rack");
const effectLibrary = document.querySelector("#effect-library");
const libraryToggle = document.querySelector("#library-toggle");
const deviceNote = document.querySelector("#device-note");
const message = document.querySelector("#message");
const tunerToggle = document.querySelector("#tuner-toggle");
const tunerNote = document.querySelector("#tuner-note");
const tunerFrequency = document.querySelector("#tuner-frequency");
const tunerCents = document.querySelector("#tuner-cents");
const tunerStatus = document.querySelector("#tuner-status");
const tunerNeedle = document.querySelector("#tuner-needle");
const looperStrip = document.querySelector("#looper-strip");
const looperDot = document.querySelector("#looper-dot");
const looperModeLabel = document.querySelector("#looper-mode-label");
const looperTime = document.querySelector("#looper-time");
const looperPedal = document.querySelector("#looper-pedal");
const looperOverdub = document.querySelector("#looper-overdub");
const looperStop = document.querySelector("#looper-stop");
const looperUndo = document.querySelector("#looper-undo");
const looperClear = document.querySelector("#looper-clear");
const looperSource = document.querySelector("#looper-source");
const looperLevel = document.querySelector("#looper-level");
const looperLevelValue = document.querySelector("#looper-level-value");
const looperProgressFill = document.querySelector("#looper-progress-fill");
const metronomeEnabled = document.querySelector("#metronome-enabled");
const metronomeBpm = document.querySelector("#metronome-bpm");
const metronomeBpmDown = document.querySelector("#metronome-bpm-down");
const metronomeBpmUp = document.querySelector("#metronome-bpm-up");
const metronomeTap = document.querySelector("#metronome-tap");
const metronomeBeats = document.querySelector("#metronome-beats");
const metronomeVolume = document.querySelector("#metronome-volume");
const metronomeVolumeValue = document.querySelector("#metronome-volume-value");

const DEFAULT_SETTINGS = {
  guitarEnabled: true,
  outputLevel: 0.5,
  bass: 0.5,
  mid: 0.5,
  treble: 0.5,
  tight: 0,
  cab: false,
  rackOrder: DEFAULT_RACK_ORDER,
  gate: { enabled: false, thresholdDb: -48 },
  eq: { enabled: true },
  compressor: { enabled: false, thresholdDb: -18, ratio: 4 },
  overdrive: { enabled: false, drive: 8, tone: 0.55, level: 0.85 },
  distortion: { enabled: false, drive: 5 },
  fuzz: { enabled: false, drive: 12, tone: 0.7, level: 0.7 },
  chorus: { enabled: false, rateHz: 0.8, depth: 0.6, mix: 0.25 },
  delay: { enabled: false, timeMs: 360, feedback: 0.35, mix: 0.3 },
  reverb: { enabled: false, room: 0.65, mix: 0.25 },
  voice: {
    enabled: false,
    autotune: false,
    tuneStrength: 0.8,
    scaleRoot: 0,
    scaleMode: 0,
    inputGain: 1,
    outputLevel: 0.7,
    compressionEnabled: true,
    compression: 0.35,
    chorus: { enabled: false, rateHz: 0.8, depth: 0.4, mix: 0.2 },
    delay: { enabled: false, timeMs: 280, feedback: 0.22, mix: 0.18 },
    reverb: { enabled: false, room: 0.55, mix: 0.22 },
  },
};

const factoryPreset = (id, name, settings = {}) => ({
  id: `factory:${id}`,
  kind: "guitar",
  name,
  settings: normalizeSettings({ ...DEFAULT_SETTINGS, ...settings }),
});

const voicePreset = (id, name, voice = {}) => ({
  id: `factory:voice:${id}`,
  kind: "voice",
  name,
  voice: normalizeSettings({
    voice: {
      ...DEFAULT_SETTINGS.voice,
      ...voice,
      chorus: { ...DEFAULT_SETTINGS.voice.chorus, ...(voice.chorus ?? {}) },
      delay: { ...DEFAULT_SETTINGS.voice.delay, ...(voice.delay ?? {}) },
      reverb: { ...DEFAULT_SETTINGS.voice.reverb, ...(voice.reverb ?? {}) },
    },
  }).voice,
});

const BUILTIN_VOICE_PRESETS = [
  voicePreset("clean-vocal", "Clean Vocal", {
    compressionEnabled: true,
    compression: 0.25,
    outputLevel: 0.72,
  }),
  voicePreset("studio-pop", "Studio Pop", {
    compressionEnabled: true,
    compression: 0.45,
    outputLevel: 0.74,
    chorus: { enabled: true, rateHz: 0.6, depth: 0.3, mix: 0.14 },
    reverb: { enabled: true, room: 0.45, mix: 0.16 },
  }),
  voicePreset("autotune-pop", "Auto-Tune Pop", {
    autotune: true,
    tuneStrength: 0.9,
    compressionEnabled: true,
    compression: 0.45,
    outputLevel: 0.74,
    delay: { enabled: true, timeMs: 260, feedback: 0.2, mix: 0.14 },
    reverb: { enabled: true, room: 0.5, mix: 0.18 },
  }),
  voicePreset("warm-ballad", "Warm Ballad", {
    compressionEnabled: true,
    compression: 0.35,
    outputLevel: 0.72,
    reverb: { enabled: true, room: 0.72, mix: 0.3 },
  }),
  voicePreset("vocal-chorus", "Vocal Chorus", {
    compressionEnabled: true,
    compression: 0.35,
    outputLevel: 0.72,
    chorus: { enabled: true, rateHz: 0.7, depth: 0.55, mix: 0.3 },
    reverb: { enabled: true, room: 0.5, mix: 0.2 },
  }),
  voicePreset("slapback-echo", "Slapback Echo", {
    compressionEnabled: true,
    compression: 0.4,
    outputLevel: 0.74,
    delay: { enabled: true, timeMs: 135, feedback: 0.18, mix: 0.24 },
    reverb: { enabled: true, room: 0.35, mix: 0.12 },
  }),
  voicePreset("arena-reverb", "Arena Reverb", {
    compressionEnabled: true,
    compression: 0.4,
    outputLevel: 0.72,
    delay: { enabled: true, timeMs: 420, feedback: 0.32, mix: 0.22 },
    reverb: { enabled: true, room: 0.85, mix: 0.42 },
  }),
];

const BUILTIN_PRESETS = [
  factoryPreset("clean", "Clean"),
  factoryPreset("country", "Country", {
    outputLevel: 0.48,
    compressor: { enabled: true, thresholdDb: -15, ratio: 2.2 },
    overdrive: { enabled: true, drive: 3.5, tone: 0.84, level: 0.92 },
    chorus: { enabled: true, rateHz: 0.45, depth: 0.18, mix: 0.1 },
    delay: { enabled: true, timeMs: 190, feedback: 0.12, mix: 0.08 },
    reverb: { enabled: true, room: 0.3, mix: 0.1 },
  }),
  factoryPreset("blues", "Blues", {
    outputLevel: 0.46,
    compressor: { enabled: true, thresholdDb: -20, ratio: 3 },
    overdrive: { enabled: true, drive: 5.5, tone: 0.72, level: 0.96 },
    reverb: { enabled: true, room: 0.38, mix: 0.12 },
  }),
  factoryPreset("crunch", "Crunch", {
    outputLevel: 0.42,
    compressor: { enabled: true, thresholdDb: -16, ratio: 3 },
    overdrive: { enabled: true, drive: 9, tone: 0.62, level: 0.82 },
    distortion: { enabled: true, drive: 7 },
  }),
  factoryPreset("classic-rock", "Classic Rock", {
    outputLevel: 0.4,
    compressor: { enabled: true, thresholdDb: -19, ratio: 3.5 },
    overdrive: { enabled: true, drive: 7, tone: 0.7, level: 0.86 },
    distortion: { enabled: true, drive: 9 },
    reverb: { enabled: true, room: 0.42, mix: 0.12 },
  }),
  factoryPreset("hardcore", "Hardcore", {
    outputLevel: 0.32,
    compressor: { enabled: true, thresholdDb: -24, ratio: 5 },
    overdrive: { enabled: true, drive: 7, tone: 0.62, level: 0.76 },
    distortion: { enabled: true, drive: 17 },
    reverb: { enabled: true, room: 0.28, mix: 0.06 },
  }),
  factoryPreset("grunge", "Grunge", {
    outputLevel: 0.35,
    compressor: { enabled: true, thresholdDb: -22, ratio: 3.5 },
    overdrive: { enabled: true, drive: 5, tone: 0.62, level: 0.86 },
    distortion: { enabled: true, drive: 13 },
    reverb: { enabled: true, room: 0.4, mix: 0.12 },
  }),
  factoryPreset("metal", "Metal", {
    outputLevel: 0.3,
    compressor: { enabled: true, thresholdDb: -25, ratio: 5.5 },
    overdrive: { enabled: true, drive: 5, tone: 0.62, level: 0.8 },
    distortion: { enabled: true, drive: 18 },
    reverb: { enabled: true, room: 0.32, mix: 0.08 },
  }),
  factoryPreset("nu-metal", "Nu Metal", {
    outputLevel: 0.28,
    compressor: { enabled: true, thresholdDb: -27, ratio: 7 },
    overdrive: { enabled: true, drive: 6, tone: 0.58, level: 0.76 },
    distortion: { enabled: true, drive: 15 },
    fuzz: { enabled: true, drive: 5, tone: 0.5, level: 0.52 },
    reverb: { enabled: true, room: 0.25, mix: 0.05 },
  }),
  factoryPreset("metalcore", "Metalcore", {
    outputLevel: 0.28,
    compressor: { enabled: true, thresholdDb: -25, ratio: 6 },
    overdrive: { enabled: true, drive: 9, tone: 0.65, level: 0.79 },
    distortion: { enabled: true, drive: 19 },
    delay: { enabled: true, timeMs: 135, feedback: 0.08, mix: 0.06 },
    reverb: { enabled: true, room: 0.34, mix: 0.08 },
  }),
  factoryPreset("grungegaze", "Grungegaze", {
    outputLevel: 0.28,
    overdrive: { enabled: true, drive: 6, tone: 0.58, level: 0.82 },
    distortion: { enabled: true, drive: 11 },
    fuzz: { enabled: true, drive: 7, tone: 0.72, level: 0.58 },
    chorus: { enabled: true, rateHz: 0.42, depth: 0.76, mix: 0.32 },
    delay: { enabled: true, timeMs: 390, feedback: 0.46, mix: 0.28 },
    reverb: { enabled: true, room: 0.84, mix: 0.38 },
  }),
  factoryPreset("shoegaze", "Shoegaze", {
    outputLevel: 0.25,
    fuzz: { enabled: true, drive: 17, tone: 0.78, level: 0.64 },
    chorus: { enabled: true, rateHz: 0.3, depth: 0.92, mix: 0.48 },
    delay: { enabled: true, timeMs: 560, feedback: 0.58, mix: 0.4 },
    reverb: { enabled: true, room: 0.92, mix: 0.52 },
  }),
  factoryPreset("emocore", "Emocore", {
    outputLevel: 0.34,
    compressor: { enabled: true, thresholdDb: -20, ratio: 3.5 },
    overdrive: { enabled: true, drive: 8, tone: 0.62, level: 0.84 },
    distortion: { enabled: true, drive: 10 },
    delay: { enabled: true, timeMs: 270, feedback: 0.2, mix: 0.14 },
    reverb: { enabled: true, room: 0.48, mix: 0.18 },
  }),
  factoryPreset("doom", "Doom", {
    outputLevel: 0.27,
    fuzz: { enabled: true, drive: 24, tone: 0.5, level: 0.58 },
    reverb: { enabled: true, room: 0.72, mix: 0.24 },
  }),
  factoryPreset("post-rock", "Post-Rock", {
    outputLevel: 0.4,
    overdrive: { enabled: true, drive: 3.5, tone: 0.67, level: 0.84 },
    chorus: { enabled: true, rateHz: 0.38, depth: 0.62, mix: 0.24 },
    delay: { enabled: true, timeMs: 520, feedback: 0.52, mix: 0.34 },
    reverb: { enabled: true, room: 0.88, mix: 0.42 },
  }),
  factoryPreset("indie", "Indie", {
    outputLevel: 0.44,
    compressor: { enabled: true, thresholdDb: -17, ratio: 2.5 },
    overdrive: { enabled: true, drive: 4, tone: 0.66, level: 0.9 },
    chorus: { enabled: true, rateHz: 0.72, depth: 0.34, mix: 0.16 },
    reverb: { enabled: true, room: 0.52, mix: 0.16 },
  }),
  factoryPreset("ambient", "Ambient", {
    outputLevel: 0.42,
    chorus: { enabled: true, rateHz: 0.5, depth: 0.72, mix: 0.32 },
    delay: { enabled: true, timeMs: 430, feedback: 0.42, mix: 0.28 },
    reverb: { enabled: true, room: 0.82, mix: 0.34 },
  }),
  factoryPreset("lead", "Lead", {
    outputLevel: 0.4,
    compressor: { enabled: true, thresholdDb: -20, ratio: 4.5 },
    overdrive: { enabled: true, drive: 12, tone: 0.68, level: 0.78 },
    distortion: { enabled: true, drive: 11 },
    delay: { enabled: true, timeMs: 280, feedback: 0.25, mix: 0.18 },
    reverb: { enabled: true, room: 0.48, mix: 0.14 },
  }),
  factoryPreset("fuzz", "Fuzz", {
    outputLevel: 0.38,
    fuzz: { enabled: true, drive: 18, tone: 0.58, level: 0.72 },
    reverb: { enabled: true, room: 0.38, mix: 0.1 },
  }),
];

const SETTINGS_STORAGE_KEY = "guitarfusion.settings.v1";
const PRESETS_STORAGE_KEY = "guitarfusion.presets.v1";
const VOICE_PRESETS_STORAGE_KEY = "guitarfusion.voice-presets.v1";
const PRESET_SHORTCUTS_STORAGE_KEY = "guitarfusion.preset-shortcuts.v1";
const METRONOME_STORAGE_KEY = "guitarfusion.metronome.v1";
let audioRunning = false;
let voiceCaptureActive = false;
let displayedNotice = null;
let lastTunerReading = null;
let devicesSnapshot = null;
let deviceState = "searching";
let factoryPresets = [...BUILTIN_PRESETS];
let currentSettings = loadSettings();
let userPresets = loadUserPresets();
let userVoicePresets = loadUserVoicePresets();
let presetShortcuts = loadPresetShortcuts();
let listeningShortcutPresetId = null;
let activeGuitarPresetId = findMatchingGuitarPresetId();
let activeVoicePresetId = findMatchingVoicePresetId();
let settingsUpdateTimer;
let tunerEnabled = false;
let tunerPollTimer;
let looperPollTimer;
let lastLooperStatus = { mode: "empty", positionMs: 0, durationMs: 0, canUndo: false, layers: 0, source: 0, level: 0.85 };
let metronomeTapTimes = [];
let audioStatusPollTimer;
let currentView = "guitar";

const VOICE_ENABLE_PATHS = {
  pitch: "voice.autotune",
  compressor: "voice.compressionEnabled",
  chorus: "voice.chorus.enabled",
  delay: "voice.delay.enabled",
  reverb: "voice.reverb.enabled",
};

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function boundedNumber(value, fallback, min, max) {
  const number = Number(value);
  return Number.isFinite(number) ? Math.min(max, Math.max(min, number)) : fallback;
}

function normalizeSettings(value = {}) {
  const defaults = DEFAULT_SETTINGS;
  const readEffect = (name) => value[name] ?? {};
  const gate = readEffect("gate");
  const eq = readEffect("eq");
  const compressor = readEffect("compressor");
  const overdrive = readEffect("overdrive");
  const distortion = readEffect("distortion");
  const fuzz = readEffect("fuzz");
  const chorus = readEffect("chorus");
  const delay = readEffect("delay");
  const reverb = readEffect("reverb");
  const voice = readEffect("voice");
  const voiceChorus = voice.chorus ?? {};
  const voiceDelay = voice.delay ?? {};
  const voiceReverb = voice.reverb ?? {};

  const settings = {
    guitarEnabled: value.guitarEnabled === undefined ? defaults.guitarEnabled : Boolean(value.guitarEnabled),
    outputLevel: boundedNumber(value.outputLevel, defaults.outputLevel, 0, 1),
    bass: boundedNumber(value.bass, defaults.bass, 0, 1),
    mid: boundedNumber(value.mid, defaults.mid, 0, 1),
    treble: boundedNumber(value.treble, defaults.treble, 0, 1),
    tight: boundedNumber(value.tight, defaults.tight, 0, 1),
    cab: Boolean(value.cab),
    rackOrder: normalizeRackOrder(value.rackOrder),
    gate: {
      enabled: Boolean(gate.enabled),
      thresholdDb: boundedNumber(gate.thresholdDb, defaults.gate.thresholdDb, -80, 0),
    },
    eq: { enabled: eq.enabled === undefined ? defaults.eq.enabled : Boolean(eq.enabled) },
    compressor: {
      enabled: Boolean(compressor.enabled),
      thresholdDb: boundedNumber(compressor.thresholdDb, defaults.compressor.thresholdDb, -36, 0),
      ratio: boundedNumber(compressor.ratio, defaults.compressor.ratio, 1, 12),
    },
    overdrive: {
      enabled: Boolean(overdrive.enabled),
      drive: boundedNumber(overdrive.drive, defaults.overdrive.drive, 1, 30),
      tone: boundedNumber(overdrive.tone, defaults.overdrive.tone, 0, 1),
      level: boundedNumber(overdrive.level, defaults.overdrive.level, 0, 2),
    },
    distortion: {
      enabled: Boolean(distortion.enabled),
      drive: boundedNumber(distortion.drive, defaults.distortion.drive, 1, 60),
    },
    fuzz: {
      enabled: Boolean(fuzz.enabled),
      drive: boundedNumber(fuzz.drive, defaults.fuzz.drive, 1, 30),
      tone: boundedNumber(fuzz.tone, defaults.fuzz.tone, 0, 1),
      level: boundedNumber(fuzz.level, defaults.fuzz.level, 0, 2),
    },
    chorus: {
      enabled: Boolean(chorus.enabled),
      rateHz: boundedNumber(chorus.rateHz, defaults.chorus.rateHz, 0.1, 4),
      depth: boundedNumber(chorus.depth, defaults.chorus.depth, 0, 1),
      mix: boundedNumber(chorus.mix, defaults.chorus.mix, 0, 1),
    },
    delay: {
      enabled: Boolean(delay.enabled),
      timeMs: boundedNumber(delay.timeMs, defaults.delay.timeMs, 50, 1000),
      feedback: boundedNumber(delay.feedback, defaults.delay.feedback, 0, 0.85),
      mix: boundedNumber(delay.mix, defaults.delay.mix, 0, 1),
    },
    reverb: {
      enabled: Boolean(reverb.enabled),
      room: boundedNumber(reverb.room, defaults.reverb.room, 0.1, 0.95),
      mix: boundedNumber(reverb.mix, defaults.reverb.mix, 0, 1),
    },
    voice: {
      enabled: Boolean(voice.enabled),
      autotune: Boolean(voice.autotune),
      tuneStrength: boundedNumber(voice.tuneStrength, defaults.voice.tuneStrength, 0, 1),
      scaleRoot: boundedNumber(voice.scaleRoot, defaults.voice.scaleRoot, 0, 11),
      scaleMode: boundedNumber(voice.scaleMode, defaults.voice.scaleMode, 0, 2),
      inputGain: boundedNumber(voice.inputGain, defaults.voice.inputGain, 0, 4),
      outputLevel: boundedNumber(voice.outputLevel, defaults.voice.outputLevel, 0, 1),
      compressionEnabled: voice.compressionEnabled === undefined ? true : Boolean(voice.compressionEnabled),
      compression: boundedNumber(voice.compression, defaults.voice.compression, 0, 1),
      chorus: {
        enabled: Boolean(voiceChorus.enabled),
        rateHz: boundedNumber(voiceChorus.rateHz, defaults.voice.chorus.rateHz, 0.1, 4),
        depth: boundedNumber(voiceChorus.depth, defaults.voice.chorus.depth, 0, 1),
        mix: boundedNumber(voiceChorus.mix, defaults.voice.chorus.mix, 0, 1),
      },
      delay: {
        enabled: Boolean(voiceDelay.enabled),
        timeMs: boundedNumber(voiceDelay.timeMs, defaults.voice.delay.timeMs, 50, 1000),
        feedback: boundedNumber(voiceDelay.feedback, defaults.voice.delay.feedback, 0, 0.85),
        mix: boundedNumber(voiceDelay.mix, defaults.voice.delay.mix, 0, 1),
      },
      reverb: {
        enabled: Boolean(voiceReverb.enabled),
        room: boundedNumber(voiceReverb.room, defaults.voice.reverb.room, 0.1, 0.95),
        mix: boundedNumber(voiceReverb.mix, defaults.voice.reverb.mix, 0, 1),
      },
    },
  };
  settings.rackItems = normalizeRackSelection(value.rackItems, settings);
  settings.voiceItems = normalizeVoiceSelection(value.voiceItems, settings.voice);
  return settings;
}

function loadSettings() {
  try {
    const saved = localStorage.getItem(SETTINGS_STORAGE_KEY);
    return saved ? normalizeSettings(JSON.parse(saved)) : normalizeSettings(DEFAULT_SETTINGS);
  } catch {
    return normalizeSettings(DEFAULT_SETTINGS);
  }
}

function loadUserPresets() {
  try {
    const saved = JSON.parse(localStorage.getItem(PRESETS_STORAGE_KEY) ?? "[]");
    if (!Array.isArray(saved)) return [];
    return saved
      .filter((preset) => typeof preset.name === "string" && preset.settings)
      .map((preset) => ({
        id: `user:${preset.name.toLocaleLowerCase()}`,
        kind: "guitar",
        name: preset.name.slice(0, 24),
        settings: normalizeSettings(preset.settings),
      }));
  } catch {
    return [];
  }
}

function loadUserVoicePresets() {
  try {
    const saved = JSON.parse(localStorage.getItem(VOICE_PRESETS_STORAGE_KEY) ?? "[]");
    if (!Array.isArray(saved)) return [];
    return saved
      .filter((preset) => typeof preset.name === "string" && preset.voice)
      .map((preset) => ({
        id: `user:voice:${preset.name.toLocaleLowerCase()}`,
        kind: "voice",
        name: preset.name.slice(0, 24),
        voice: normalizeSettings({ voice: preset.voice }).voice,
      }));
  } catch {
    return [];
  }
}

function guitarSignature(settings) {
  const normalized = normalizeSettings(settings);
  const { voice: _v, voiceItems: _vi, guitarEnabled: _g, ...guitar } = normalized;
  return JSON.stringify(guitar);
}

function voiceSignature(voice) {
  const normalized = normalizeSettings({ voice }).voice;
  const { enabled: _e, ...rest } = normalized;
  return JSON.stringify(rest);
}

function findMatchingGuitarPresetId() {
  const current = guitarSignature(currentSettings);
  return [...factoryPresets, ...userPresets]
    .find((preset) => guitarSignature(preset.settings) === current)?.id ?? null;
}

function findMatchingVoicePresetId() {
  const current = voiceSignature(currentSettings.voice);
  return [...BUILTIN_VOICE_PRESETS, ...userVoicePresets]
    .find((preset) => voiceSignature(preset.voice) === current)?.id ?? null;
}

function setMessage(text, isError = false) {
  displayedNotice = null;
  message.textContent = text;
  message.classList.toggle("hidden", !text);
  message.classList.toggle("border-warning", isError);
  message.classList.toggle("bg-warning/5", isError);
  message.classList.toggle("text-[#ffd0c8]", isError);
}

function setNotice(key, isError = false, params = {}) {
  setMessage(t(key, params), isError);
  displayedNotice = { key, isError, params };
}

function setError(error) {
  setMessage(i18n.error(error), true);
  displayedNotice = { error: String(error), isError: true };
}

function renderEngineLabels() {
  engineStatus.textContent = t(audioRunning ? "engineOn" : "engineOff");
  const action = t(audioRunning ? "stopAudio" : "startAudio");
  engineToggle.querySelector("span:last-child").textContent = action;
  engineToggle.title = action;
  engineToggle.setAttribute("aria-label", action);
}

function updateEngineState(running) {
  audioRunning = running;
  engineIndicator.dataset.state = running ? "running" : "stopped";
  renderEngineLabels();
  inputSelect.disabled = running;
  voiceInputSelect.disabled = running;
  document.querySelector("#voice-enabled").disabled = running;
  outputSelect.disabled = running;
  refreshButton.disabled = running;
  tunerToggle.disabled = !running;
  document.querySelectorAll(".effect-card").forEach((effect) => {
    effect.classList.toggle("is-live", running && currentSettings.guitarEnabled && currentSettings[effect.dataset.effectCard].enabled);
  });
  renderLooperStatus(running ? lastLooperStatus : { ...lastLooperStatus, mode: "empty", positionMs: 0, durationMs: 0, canUndo: false });
}

function getSetting(path) {
  return path.split(".").reduce((value, key) => value[key], currentSettings);
}

function setSetting(path, value) {
  const keys = path.split(".");
  const property = keys.pop();
  const target = keys.reduce((object, key) => object[key], currentSettings);
  target[property] = value;
}

function formatControlValue(control, value) {
  const unit = control.dataset.unit ?? "";
  if (unit === "x" || unit.trim() === "Hz") return `${Number(value).toFixed(1)}${unit}`;
  return `${Math.round(Number(value))}${unit}`;
}

function syncControlsFromSettings() {
  for (const control of document.querySelectorAll("[data-setting]")) {
    const value = getSetting(control.dataset.setting);
    if (control.type === "checkbox") {
      control.checked = Boolean(value);
      continue;
    }

    const scale = Number(control.dataset.scale ?? 1);
    control.value = String(Number(value) / scale);
    const output = document.querySelector(`#${control.id}-value`);
    if (output) output.value = formatControlValue(control, Number(control.value));
  }

  document.querySelectorAll("[data-effect-card]").forEach((card) => {
    const enabled = currentSettings[card.dataset.effectCard].enabled;
    card.classList.toggle("is-bypassed", !enabled);
    card.classList.toggle("is-live", audioRunning && currentSettings.guitarEnabled && enabled);
  });
  effectsRack.classList.toggle("is-instrument-muted", !currentSettings.guitarEnabled);
  syncCustomSelects();
  renderRack();
}

function renderRack() {
  const visibleOrder = currentSettings.rackOrder.filter((effect) => currentSettings.rackItems.includes(effect));
  currentSettings.rackOrder.forEach((effect, index) => {
    const card = effectsRack.querySelector(`[data-effect-card="${effect}"]`);
    if (effectsRack.children[index] !== card) effectsRack.insertBefore(card, effectsRack.children[index]);
    card.hidden = !currentSettings.rackItems.includes(effect);
    const name = card.querySelector("h3").textContent;
    for (const [selector, key] of [[".rack-earlier", "moveEarlier"], [".rack-later", "moveLater"], [".rack-drag", "dragEffect"], [".rack-remove", "removeModule"]]) {
      const button = card.querySelector(selector);
      button.title = t(key, { name });
      button.setAttribute("aria-label", button.title);
    }
    const visibleIndex = visibleOrder.indexOf(effect);
    card.querySelector(".rack-earlier").disabled = visibleIndex <= 0;
    card.querySelector(".rack-later").disabled = visibleIndex < 0 || visibleIndex === visibleOrder.length - 1;
  });
  document.querySelector("#guitar-empty").hidden = visibleOrder.length > 0;
  document.querySelectorAll("[data-add-effect]").forEach((button) => {
    button.setAttribute("aria-pressed", String(currentSettings.rackItems.includes(button.dataset.addEffect)));
  });
  document.querySelectorAll("[data-voice-module]").forEach((module) => {
    const name = module.dataset.voiceModule;
    const enabled = Boolean(getSetting(VOICE_ENABLE_PATHS[name]));
    module.hidden = !currentSettings.voiceItems.includes(name);
    module.classList.toggle("is-bypassed", !enabled);
    const remove = module.querySelector(".voice-remove");
    const label = document.querySelector(`[data-voice-add="${name}"]`).textContent;
    remove.title = t("removeModule", { name: label });
    remove.setAttribute("aria-label", remove.title);
  });
  document.querySelectorAll("[data-voice-add]").forEach((button) => {
    button.setAttribute("aria-pressed", String(currentSettings.voiceItems.includes(button.dataset.voiceAdd)));
  });
}

function setRackMembership(effect, voice = false) {
  const key = voice ? "voiceItems" : "rackItems";
  const selected = currentSettings[key].includes(effect);
  if (selected) {
    currentSettings[key] = currentSettings[key].filter((item) => item !== effect);
    setSetting(voice ? VOICE_ENABLE_PATHS[effect] : `${effect}.enabled`, false);
  } else {
    currentSettings[key].push(effect);
  }
  if (voice) activeVoicePresetId = null;
  else activeGuitarPresetId = null;
  syncControlsFromSettings();
  renderPresetButtons();
  persistCurrentSettings();
  sendSettingsToAudio();
}

function setView(view) {
  currentView = view;
  for (const name of ["guitar", "voice", "tuner"]) {
    document.querySelector(`#${name}-view`).hidden = name !== view;
  }
  document.querySelectorAll("[data-view]").forEach((button) => {
    button.setAttribute("aria-pressed", String(button.dataset.view === view));
  });
  document.querySelectorAll(".library-content > details").forEach((group) => { group.hidden = view !== "guitar"; });
  document.querySelector(".library-voice").hidden = view !== "voice";
  document.querySelector(".preset-strip").hidden = view === "tuner";
  looperStrip.hidden = view === "tuner";
  renderPresetButtons();
}

function updateRackOrder(effect, position) {
  currentSettings.rackOrder = moveRackEffect(currentSettings.rackOrder, effect, position);
  activeGuitarPresetId = null;
  renderRack();
  renderPresetButtons();
  persistCurrentSettings();
  sendSettingsToAudio();
}

function setupRack() {
  let draggedEffect = null;
  effectsRack.querySelectorAll("[data-effect-card]").forEach((card) => {
    const effect = card.dataset.effectCard;
    const actions = document.createElement("div");
    actions.className = "rack-actions";
    for (const [className, symbol, offset] of [["rack-earlier", "↑", -1], ["rack-later", "↓", 1]]) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = className;
      button.textContent = symbol;
      button.addEventListener("click", () => {
        const visible = currentSettings.rackOrder.filter((item) => currentSettings.rackItems.includes(item));
        const neighbor = visible[visible.indexOf(effect) + offset];
        if (!neighbor) return;
        updateRackOrder(effect, currentSettings.rackOrder.indexOf(neighbor));
        const focusTarget = button.disabled ? actions.querySelector(offset < 0 ? ".rack-later" : ".rack-earlier") : button;
        focusTarget.focus();
      });
      actions.append(button);
    }
    const handle = document.createElement("button");
    handle.type = "button";
    handle.className = "rack-drag";
    handle.textContent = "⋮⋮";
    handle.draggable = true;
    handle.addEventListener("dragstart", (event) => {
      draggedEffect = effect;
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", effect);
      card.classList.add("is-dragging");
    });
    handle.addEventListener("dragend", () => {
      draggedEffect = null;
      card.classList.remove("is-dragging");
    });
    actions.append(handle);
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "rack-remove";
    remove.textContent = "×";
    remove.addEventListener("click", () => setRackMembership(effect));
    actions.append(remove);
    card.append(actions);
    card.addEventListener("dragover", (event) => {
      if (draggedEffect) event.preventDefault();
    });
    card.addEventListener("drop", (event) => {
      if (!draggedEffect || draggedEffect === effect) return;
      event.preventDefault();
      const bounds = card.getBoundingClientRect();
      const after = bounds.width < effectsRack.clientWidth * 0.75
        ? event.clientX > bounds.left + bounds.width / 2
        : event.clientY > bounds.top + bounds.height / 2;
      const from = currentSettings.rackOrder.indexOf(draggedEffect);
      let position = currentSettings.rackOrder.indexOf(effect) + (after ? 1 : 0);
      if (from < position) position -= 1;
      updateRackOrder(draggedEffect, position);
    });
  });
}

function setupVoiceRack() {
  document.querySelectorAll("[data-voice-module]").forEach((module) => {
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "voice-remove";
    remove.textContent = "×";
    remove.addEventListener("click", () => setRackMembership(module.dataset.voiceModule, true));
    module.append(remove);
  });
}

function persistCurrentSettings() {
  localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(currentSettings));
}

function sendSettingsToAudio() {
  clearTimeout(settingsUpdateTimer);
  settingsUpdateTimer = setTimeout(() => {
    invoke("set_effect_settings", { settings: currentSettings }).catch((error) => {
      setError(error);
    });
  }, 20);
}

function loadPresetShortcuts() {
  try {
    const saved = JSON.parse(localStorage.getItem(PRESET_SHORTCUTS_STORAGE_KEY) ?? "{}");
    if (!saved || typeof saved !== "object" || Array.isArray(saved)) return {};
    const valid = {};
    for (const [id, entry] of Object.entries(saved)) {
      if (entry && typeof entry.code === "string" && typeof entry.label === "string") {
        valid[id] = { code: entry.code, label: entry.label };
      }
    }
    return valid;
  } catch {
    return {};
  }
}

function savePresetShortcuts() {
  localStorage.setItem(PRESET_SHORTCUTS_STORAGE_KEY, JSON.stringify(presetShortcuts));
}

function formatShortcutLabel(event) {
  if (event.code.startsWith("Digit")) return event.code.slice(5);
  if (event.code.startsWith("Key")) return event.code.slice(3);
  if (event.code.startsWith("Numpad")) return `Num${event.code.slice(6)}`;
  if (/^F\d+$/.test(event.code)) return event.code;
  return event.key.length === 1 ? event.key.toUpperCase() : event.code;
}

function getAllPresets() {
  return [...factoryPresets, ...userPresets, ...BUILTIN_VOICE_PRESETS, ...userVoicePresets];
}

function getActivePresetIdForView() {
  return currentView === "voice" ? activeVoicePresetId : activeGuitarPresetId;
}

function renderShortcutControls() {
  const activeId = getActivePresetIdForView();
  if (!activeId) {
    listeningShortcutPresetId = null;
    assignShortcutButton.disabled = true;
    assignShortcutButton.classList.remove("is-listening", "has-shortcut");
    assignShortcutButton.textContent = t("assignShortcut");
    clearShortcutButton.hidden = true;
    return;
  }
  const bound = presetShortcuts[activeId];
  assignShortcutButton.disabled = false;
  if (listeningShortcutPresetId === activeId) {
    assignShortcutButton.classList.add("is-listening");
    assignShortcutButton.classList.remove("has-shortcut");
    assignShortcutButton.textContent = t("pressShortcutKey");
    clearShortcutButton.hidden = true;
  } else if (bound) {
    assignShortcutButton.classList.remove("is-listening");
    assignShortcutButton.classList.add("has-shortcut");
    assignShortcutButton.textContent = t("shortcutAssigned", { key: bound.label });
    clearShortcutButton.hidden = false;
  } else {
    assignShortcutButton.classList.remove("is-listening", "has-shortcut");
    assignShortcutButton.textContent = t("assignShortcut");
    clearShortcutButton.hidden = true;
  }
}

function renderPresetButtons() {
  presetButtons.replaceChildren();
  const isVoice = currentView === "voice";
  const presets = isVoice
    ? [...BUILTIN_VOICE_PRESETS, ...userVoicePresets]
    : [...factoryPresets, ...userPresets];
  const activeId = isVoice ? activeVoicePresetId : activeGuitarPresetId;
  for (const preset of presets) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "preset-button";
    const nameSpan = document.createElement("span");
    nameSpan.className = "preset-button-name";
    nameSpan.textContent = preset.name;
    button.append(nameSpan);
    const shortcut = presetShortcuts[preset.id];
    if (shortcut) {
      const kbd = document.createElement("kbd");
      kbd.className = "preset-shortcut-badge";
      kbd.textContent = shortcut.label;
      button.append(kbd);
    }
    button.classList.toggle("is-active", preset.id === activeId);
    button.addEventListener("click", () => applyPreset(preset));
    presetButtons.append(button);
  }
  renderShortcutControls();
}

async function loadFactoryPresets() {
  try {
    const rustPresets = await invoke("list_factory_presets");
    if (!Array.isArray(rustPresets) || !rustPresets.length) return;
    const merged = [...BUILTIN_PRESETS];
    for (const preset of rustPresets) {
      const slug = preset.name.toLocaleLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
      const entry = {
        id: `factory:cab:${slug}`,
        kind: "guitar",
        name: preset.name,
        settings: normalizeSettings(preset.settings),
      };
      const existingIndex = merged.findIndex(
        (item) => item.name.toLocaleLowerCase() === preset.name.toLocaleLowerCase(),
      );
      if (existingIndex >= 0) merged[existingIndex] = entry;
      else merged.push(entry);
    }
    factoryPresets = merged;
    activeGuitarPresetId = findMatchingGuitarPresetId();
    renderPresetButtons();
  } catch {
    // Keep built-in frontend presets if backend presets are unavailable.
  }
}

function applyPreset(preset) {
  if (preset.kind === "voice") {
    const voiceEnabled = audioRunning ? currentSettings.voice.enabled : true;
    const nextVoice = normalizeSettings({
      voice: { ...clone(preset.voice), enabled: voiceEnabled },
    }).voice;
    currentSettings = normalizeSettings({
      ...currentSettings,
      voice: nextVoice,
      voiceItems: normalizeVoiceSelection([], nextVoice),
    });
    activeVoicePresetId = preset.id;
  } else {
    const preservedVoice = clone(currentSettings.voice);
    const preservedVoiceItems = [...currentSettings.voiceItems];
    const preservedGuitarEnabled = currentSettings.guitarEnabled;
    currentSettings = normalizeSettings({
      ...clone(preset.settings),
      guitarEnabled: preservedGuitarEnabled,
      voice: preservedVoice,
      voiceItems: preservedVoiceItems,
    });
    activeGuitarPresetId = preset.id;
  }
  syncControlsFromSettings();
  renderPresetButtons();
  persistCurrentSettings();
  sendSettingsToAudio();
  setNotice("presetLoaded", false, { name: preset.name });
}

function savePreset() {
  const name = presetName.value.trim();
  if (!name) {
    setNotice("namePreset", true);
    presetName.focus();
    return;
  }

  const normalizedName = name.toLocaleLowerCase();
  if (currentView === "voice") {
    const preset = {
      id: `user:voice:${normalizedName}`,
      kind: "voice",
      name: name.slice(0, 24),
      voice: normalizeSettings({ voice: clone(currentSettings.voice) }).voice,
    };
    userVoicePresets = userVoicePresets.filter((item) => item.id !== preset.id);
    userVoicePresets.push(preset);
    localStorage.setItem(VOICE_PRESETS_STORAGE_KEY, JSON.stringify(userVoicePresets));
    activeVoicePresetId = preset.id;
    renderPresetButtons();
    presetName.value = "";
    setNotice("presetSaved", false, { name: preset.name });
    return;
  }

  const preset = {
    id: `user:${normalizedName}`,
    kind: "guitar",
    name: name.slice(0, 24),
    settings: normalizeSettings(clone(currentSettings)),
  };
  userPresets = userPresets.filter((item) => item.id !== preset.id);
  userPresets.push(preset);
  localStorage.setItem(PRESETS_STORAGE_KEY, JSON.stringify(userPresets));
  activeGuitarPresetId = preset.id;
  renderPresetButtons();
  presetName.value = "";
  setNotice("presetSaved", false, { name: preset.name });
}

function updateSettingsFromControls(event) {
  const control = event.currentTarget;
  let value;
  if (control.type === "checkbox") {
    value = control.checked;
  } else {
    value = Number(control.value) * Number(control.dataset.scale ?? 1);
    const output = document.querySelector(`#${control.id}-value`);
    if (output) output.value = formatControlValue(control, Number(control.value));
  }

  setSetting(control.dataset.setting, value);
  if (control.dataset.setting.startsWith("voice.")) activeVoicePresetId = null;
  else activeGuitarPresetId = null;
  syncControlsFromSettings();
  renderPresetButtons();
  persistCurrentSettings();
  sendSettingsToAudio();
  setMessage("");
}

function fillSelect(select, devices, emptyLabel) {
  const previousValue = select.selectedOptions[0]?.dataset.deviceId
    ? select.value
    : localStorage.getItem(`guitarfusion-device-${select.id}`);
  select.replaceChildren();

  if (!devices.length) {
    const option = new Option(emptyLabel, "");
    option.disabled = true;
    option.selected = true;
    select.add(option);
    return;
  }

  for (const device of devices) {
    const value = device.channel == null ? device.id : `${device.id}::${device.channel}`;
    const name = i18n.deviceName(device.name) + (device.isDefault ? ` (${t("defaultDevice")})` : "");
    const option = new Option(name, value);
    option.dataset.deviceId = device.id;
    if (device.channel != null) option.dataset.channel = String(device.channel);
    select.add(option);
  }

  if ([...select.options].some((option) => option.value === previousValue)) {
    select.value = previousValue;
  } else {
    const defaultDevice = devices.find((device) => device.isDefault);
    if (defaultDevice) {
      select.value = defaultDevice.channel == null
        ? defaultDevice.id
        : `${defaultDevice.id}::${defaultDevice.channel}`;
    }
  }
}

function renderTunerReading(reading) {
  lastTunerReading = reading;
  const hasPitch = reading?.note && reading.frequencyHz != null && reading.cents != null;
  if (!hasPitch) {
    tunerNote.textContent = "--";
    tunerFrequency.textContent = "--.- Hz";
    tunerCents.textContent = "-- cents";
    tunerStatus.textContent = t(audioRunning ? "playString" : "startAudioHint");
    tunerStatus.dataset.state = "idle";
    tunerNeedle.style.left = "50%";
    return;
  }

  const cents = reading.cents;
  const roundedCents = Math.round(cents);
  const state = Math.abs(cents) <= 5 ? "in-tune" : cents < 0 ? "flat" : "sharp";
  tunerNote.textContent = reading.note;
  tunerFrequency.textContent = `${reading.frequencyHz.toFixed(1)} Hz`;
  tunerCents.textContent = `${roundedCents > 0 ? "+" : ""}${roundedCents} cents`;
  tunerStatus.textContent = t(state === "in-tune" ? "inTune" : state === "flat" ? "flat" : "sharp");
  tunerStatus.dataset.state = state;
  tunerNeedle.style.left = `${Math.min(100, Math.max(0, cents + 50))}%`;
}

async function pollTuner() {
  if (!tunerEnabled || !audioRunning) return;
  try {
    renderTunerReading(await invoke("get_tuner_reading"));
  } catch (error) {
    setError(error);
    return;
  }
  tunerPollTimer = setTimeout(pollTuner, 100);
}

function renderLooperStatus(status) {
  lastLooperStatus = status;
  const mode = audioRunning ? status.mode : "empty";
  const hasLoop = mode !== "empty";
  looperDot.dataset.mode = mode;
  looperModeLabel.dataset.mode = mode;
  looperPedal.dataset.mode = mode;
  looperProgressFill.dataset.mode = mode;

  const modeKey = {
    empty: "looperEmpty",
    recording: "looperRecording",
    playing: "looperPlaying",
    overdubbing: "looperOverdubbing",
    stopped: "looperStopped",
  }[mode] ?? "looperEmpty";
  const layers = status.layers ?? 0;
  looperModeLabel.textContent = layers > 1 ? `${t(modeKey)} ×${layers}` : t(modeKey);

  const pedalKey = {
    empty: "looperRecord",
    recording: "looperPlay",
    playing: "looperOverdub",
    overdubbing: "looperPlay",
    stopped: "looperPlay",
  }[mode] ?? "looperRecord";
  looperPedal.textContent = t(pedalKey);

  const posSec = (status.positionMs / 1000).toFixed(1);
  const durSec = (status.durationMs / 1000).toFixed(1);
  looperTime.textContent = `${posSec}s / ${durSec}s`;

  let pct = 0;
  if (mode === "recording") {
    pct = Math.min(100, (status.durationMs / 60000) * 100);
  } else if (status.durationMs > 0) {
    pct = Math.min(100, (status.positionMs / status.durationMs) * 100);
  }
  looperProgressFill.style.width = `${pct}%`;

  looperPedal.disabled = !audioRunning;
  looperOverdub.disabled = !audioRunning || !hasLoop || mode === "recording";
  looperOverdub.setAttribute("aria-pressed", String(mode === "overdubbing"));
  looperStop.disabled = !audioRunning || !hasLoop || mode === "stopped";
  looperUndo.disabled = !audioRunning || !status.canUndo;
  looperClear.disabled = !audioRunning || !hasLoop;
}

async function pollLooper() {
  if (!audioRunning) return;
  try {
    renderLooperStatus(await invoke("get_looper_status"));
  } catch {
    return;
  }
  looperPollTimer = setTimeout(pollLooper, 120);
}

async function triggerLooper(action) {
  if (!audioRunning) return;
  try {
    await invoke("looper_action", { action });
    renderLooperStatus(await invoke("get_looper_status"));
  } catch (error) {
    setError(error);
  }
}

function sendLooperConfig() {
  const source = Number(looperSource.value);
  const level = Number(looperLevel.value) / 100;
  looperLevelValue.value = `${Math.round(Number(looperLevel.value))}%`;
  invoke("set_looper_config", { source, level }).catch((error) => setError(error));
}

function loadMetronomeSettings() {
  try {
    const saved = JSON.parse(localStorage.getItem(METRONOME_STORAGE_KEY) ?? "{}");
    const bpm = boundedNumber(saved.bpm, 120, 40, 240);
    const beats = [2, 3, 4, 6].includes(Number(saved.beatsPerBar)) ? Number(saved.beatsPerBar) : 4;
    const volume = boundedNumber(saved.volume, 50, 0, 100);
    metronomeBpm.value = String(Math.round(bpm));
    metronomeBeats.value = String(beats);
    metronomeVolume.value = String(Math.round(volume));
    metronomeVolumeValue.value = `${Math.round(volume)}%`;
  } catch {
    metronomeBpm.value = "120";
    metronomeBeats.value = "4";
    metronomeVolume.value = "50";
    metronomeVolumeValue.value = "50%";
  }
}

function sendMetronomeConfig() {
  const bpm = Math.round(boundedNumber(metronomeBpm.value, 120, 40, 240));
  metronomeBpm.value = String(bpm);
  const beatsPerBar = [2, 3, 4, 6].includes(Number(metronomeBeats.value)) ? Number(metronomeBeats.value) : 4;
  const volumePct = Math.round(boundedNumber(metronomeVolume.value, 50, 0, 100));
  metronomeVolumeValue.value = `${volumePct}%`;
  localStorage.setItem(METRONOME_STORAGE_KEY, JSON.stringify({ bpm, beatsPerBar, volume: volumePct }));
  invoke("set_metronome_config", {
    enabled: Boolean(metronomeEnabled.checked),
    bpm,
    beatsPerBar,
    volume: volumePct / 100,
  }).catch((error) => setError(error));
}

function handleMetronomeTap() {
  const now = performance.now();
  if (metronomeTapTimes.length && now - metronomeTapTimes[metronomeTapTimes.length - 1] > 2000) {
    metronomeTapTimes = [];
  }
  metronomeTapTimes.push(now);
  if (metronomeTapTimes.length > 6) metronomeTapTimes.shift();
  if (metronomeTapTimes.length >= 2) {
    const intervals = [];
    for (let i = 1; i < metronomeTapTimes.length; i += 1) {
      intervals.push(metronomeTapTimes[i] - metronomeTapTimes[i - 1]);
    }
    const avgMs = intervals.reduce((sum, item) => sum + item, 0) / intervals.length;
    const bpm = Math.round(boundedNumber(60000 / avgMs, 120, 40, 240));
    metronomeBpm.value = String(bpm);
    sendMetronomeConfig();
  }
}

async function toggleTuner() {
  const enabled = !tunerEnabled;
  tunerToggle.disabled = true;
  try {
    await invoke("set_tuner_enabled", { enabled });
    tunerEnabled = enabled;
    tunerToggle.setAttribute("aria-pressed", String(enabled));
    tunerToggle.querySelector("span:last-child").textContent = t(enabled ? "tunerOn" : "tunerOff");
    tunerToggle.disabled = !audioRunning;
    clearTimeout(tunerPollTimer);
    if (enabled) {
      renderTunerReading(null);
      pollTuner();
    } else {
      renderTunerReading(null);
    }
  } catch (error) {
    setError(error);
    tunerToggle.disabled = !audioRunning;
  }
}

async function refreshDevices() {
  refreshButton.disabled = true;
  engineToggle.disabled = true;
  deviceState = "searching";
  deviceNote.textContent = t("searching");
  setMessage("");

  try {
    const devices = await invoke("list_audio_devices");
    devicesSnapshot = devices;
    deviceState = "ready";
    renderDeviceLabels();
    inputSelect.disabled = audioRunning || devices.inputs.length === 0;
    voiceInputSelect.disabled = audioRunning || devices.inputs.length === 0;
    document.querySelector("#voice-enabled").disabled = audioRunning || devices.inputs.length === 0;
    outputSelect.disabled = audioRunning || devices.outputs.length === 0;
    engineToggle.disabled = !audioRunning && (!devices.inputs.length || !devices.outputs.length);

    const inputCount = devices.inputs.length;
    const outputCount = devices.outputs.length;
    if (!inputCount || !outputCount) {
      setNotice("connectDevices", true);
    }
  } catch (error) {
    deviceState = "failed";
    devicesSnapshot = null;
    renderDeviceLabels();
    engineToggle.disabled = !audioRunning;
    setError(error);
  } finally {
    refreshButton.disabled = audioRunning;
  }
}

async function toggleAudio() {
  setMessage("");
  engineToggle.disabled = true;

  try {
    if (audioRunning) {
      if (tunerEnabled) await invoke("set_tuner_enabled", { enabled: false });
      await invoke("stop_audio");
      clearTimeout(audioStatusPollTimer);
      clearTimeout(looperPollTimer);
      voiceCaptureActive = false;
      tunerEnabled = false;
      tunerToggle.setAttribute("aria-pressed", "false");
      tunerToggle.querySelector("span:last-child").textContent = t("tunerOff");
      clearTimeout(tunerPollTimer);
      renderTunerReading(null);
      updateEngineState(false);
      engineToggle.disabled = false;
    } else {
      const voiceSelection = voiceInputSelect.selectedOptions[0];
      if (currentSettings.voice.enabled && !voiceSelection?.dataset.deviceId) {
        setNotice("selectMicrophone", true);
        engineToggle.disabled = false;
        return;
      }
      await invoke("start_audio", {
        inputId: inputSelect.selectedOptions[0]?.dataset.deviceId ?? inputSelect.value,
        inputChannel: Number(inputSelect.selectedOptions[0]?.dataset.channel ?? 0),
        voiceInputId: currentSettings.voice.enabled ? voiceSelection.dataset.deviceId : null,
        voiceInputChannel: Number(voiceSelection?.dataset.channel ?? 0),
        outputId: outputSelect.value,
        settings: currentSettings,
      });
      voiceCaptureActive = currentSettings.voice.enabled;
      updateEngineState(true);
      engineToggle.disabled = false;
      sendLooperConfig();
      sendMetronomeConfig();
      pollLooper();
      pollAudioStatus();
    }
  } catch (error) {
    setError(error);
    engineToggle.disabled = false;
  }
}

async function pollAudioStatus() {
  if (!audioRunning) return;
  try {
    const status = await invoke("get_audio_status");
    if (!audioRunning) return;
    if (!status.running) {
      voiceCaptureActive = false;
      tunerEnabled = false;
      clearTimeout(tunerPollTimer);
      clearTimeout(looperPollTimer);
      tunerToggle.setAttribute("aria-pressed", "false");
      tunerToggle.querySelector("span:last-child").textContent = t("tunerOff");
      updateEngineState(false);
      renderTunerReading(null);
      await refreshDevices();
      if (status.error) setError(status.error);
      else setNotice("engineStopped", true);
      return;
    }
  } catch (error) {
    setError(error);
  }
  if (audioRunning) audioStatusPollTimer = setTimeout(pollAudioStatus, 1000);
}

function renderDeviceLabels() {
  if (deviceState === "searching") {
    deviceNote.textContent = t("searching");
  } else if (deviceState === "failed") {
    for (const select of [inputSelect, voiceInputSelect, outputSelect]) {
      select.replaceChildren(new Option(t("devicesFailed"), ""));
    }
    deviceNote.textContent = t("audioUnavailable");
  } else {
    fillSelect(inputSelect, devicesSnapshot.inputs, t("noInputs"));
    fillSelect(voiceInputSelect, devicesSnapshot.inputs, t("noMicrophones"));
    fillSelect(outputSelect, devicesSnapshot.outputs, t("noOutputs"));
    deviceNote.textContent = i18n.deviceCount(devicesSnapshot.inputs.length, devicesSnapshot.outputs.length);
  }
}

languageSelect.addEventListener("change", () => {
  localStorage.setItem(LANGUAGE_STORAGE_KEY, languageSelect.value);
  i18n.apply(languageSelect.value);
  syncCustomSelects();
  renderRack();
  libraryToggle.title = t(effectLibrary.classList.contains("is-collapsed") ? "expandLibrary" : "collapseLibrary");
  libraryToggle.setAttribute("aria-label", libraryToggle.title);
  renderEngineLabels();
  tunerToggle.querySelector("span:last-child").textContent = t(tunerEnabled ? "tunerOn" : "tunerOff");
  renderTunerReading(lastTunerReading);
  renderLooperStatus(lastLooperStatus);
  renderShortcutControls();
  renderDeviceLabels();
  if (displayedNotice?.key) setNotice(displayedNotice.key, displayedNotice.isError, displayedNotice.params);
  else if (displayedNotice?.error) setError(displayedNotice.error);
});

refreshButton.addEventListener("click", refreshDevices);
libraryToggle.addEventListener("click", () => {
  const collapsed = effectLibrary.classList.toggle("is-collapsed");
  libraryToggle.setAttribute("aria-expanded", String(!collapsed));
  libraryToggle.title = t(collapsed ? "expandLibrary" : "collapseLibrary");
  libraryToggle.setAttribute("aria-label", libraryToggle.title);
  libraryToggle.textContent = collapsed ? "›" : "‹";
});
document.querySelectorAll("[data-view]").forEach((button) => button.addEventListener("click", () => setView(button.dataset.view)));
document.querySelectorAll("[data-add-effect]").forEach((button) => button.addEventListener("click", () => setRackMembership(button.dataset.addEffect)));
document.querySelectorAll("[data-voice-add]").forEach((button) => button.addEventListener("click", () => setRackMembership(button.dataset.voiceAdd, true)));
engineToggle.addEventListener("click", toggleAudio);
tunerToggle.addEventListener("click", toggleTuner);
savePresetButton.addEventListener("click", savePreset);
assignShortcutButton.addEventListener("click", () => {
  const activeId = getActivePresetIdForView();
  if (!activeId) return;
  listeningShortcutPresetId = listeningShortcutPresetId === activeId ? null : activeId;
  renderShortcutControls();
});
clearShortcutButton.addEventListener("click", () => {
  const activeId = getActivePresetIdForView();
  if (!activeId || !presetShortcuts[activeId]) return;
  delete presetShortcuts[activeId];
  savePresetShortcuts();
  renderPresetButtons();
});
looperPedal.addEventListener("click", (event) => { event.currentTarget.blur(); triggerLooper("pedal"); });
looperOverdub.addEventListener("click", (event) => { event.currentTarget.blur(); triggerLooper("overdub"); });
looperStop.addEventListener("click", (event) => { event.currentTarget.blur(); triggerLooper("stop"); });
looperUndo.addEventListener("click", (event) => { event.currentTarget.blur(); triggerLooper("undo"); });
looperClear.addEventListener("click", (event) => { event.currentTarget.blur(); triggerLooper("clear"); });
looperSource.addEventListener("change", sendLooperConfig);
looperLevel.addEventListener("input", sendLooperConfig);
metronomeEnabled.addEventListener("change", sendMetronomeConfig);
metronomeBpm.addEventListener("change", sendMetronomeConfig);
metronomeBpmDown.addEventListener("click", (event) => {
  event.currentTarget.blur();
  metronomeBpm.value = String(Math.max(40, Math.round(Number(metronomeBpm.value || 120)) - 1));
  sendMetronomeConfig();
});
metronomeBpmUp.addEventListener("click", (event) => {
  event.currentTarget.blur();
  metronomeBpm.value = String(Math.min(240, Math.round(Number(metronomeBpm.value || 120)) + 1));
  sendMetronomeConfig();
});
metronomeTap.addEventListener("click", (event) => {
  event.currentTarget.blur();
  handleMetronomeTap();
});
metronomeBeats.addEventListener("change", sendMetronomeConfig);
metronomeVolume.addEventListener("input", sendMetronomeConfig);
document.addEventListener("keydown", (event) => {
  if (listeningShortcutPresetId) {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      listeningShortcutPresetId = null;
      renderShortcutControls();
      return;
    }
    if (["Shift", "Control", "Alt", "Meta"].includes(event.key)) return;
    if (event.code === "Space") {
      setNotice("shortcutSpaceReserved", true);
      return;
    }
    const label = formatShortcutLabel(event);
    for (const [id, entry] of Object.entries(presetShortcuts)) {
      if (entry.code === event.code) delete presetShortcuts[id];
    }
    presetShortcuts[listeningShortcutPresetId] = { code: event.code, label };
    listeningShortcutPresetId = null;
    savePresetShortcuts();
    renderPresetButtons();
    setMessage("");
    return;
  }

  if (event.repeat || event.ctrlKey || event.altKey || event.metaKey) return;
  const tag = event.target?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

  if (event.code === "Space") {
    if (!audioRunning || currentView === "tuner") return;
    event.preventDefault();
    triggerLooper("pedal");
    return;
  }

  const matchedEntry = Object.entries(presetShortcuts).find(([, entry]) => entry.code === event.code);
  if (!matchedEntry) return;
  const preset = getAllPresets().find((item) => item.id === matchedEntry[0]);
  if (!preset) return;
  event.preventDefault();
  applyPreset(preset);
});
[inputSelect, voiceInputSelect, outputSelect].forEach((select) => {
  select.addEventListener("change", () => {
    localStorage.setItem(`guitarfusion-device-${select.id}`, select.value);
  });
});
presetName.addEventListener("keydown", (event) => {
  if (event.key === "Enter") savePreset();
});
document.querySelectorAll("[data-setting]").forEach((control) => {
  const eventName = control.type === "checkbox" || control.tagName === "SELECT" ? "change" : "input";
  control.addEventListener(eventName, updateSettingsFromControls);
});

const customSelectUpdaters = [];

function closeAllCustomSelects(except = null) {
  document.querySelectorAll(".gf-select.is-open").forEach((wrapper) => {
    if (wrapper === except) return;
    wrapper.classList.remove("is-open");
    wrapper.querySelector(".gf-select-trigger").setAttribute("aria-expanded", "false");
    wrapper.querySelector(".gf-select-menu").hidden = true;
  });
}

function syncCustomSelects() {
  customSelectUpdaters.forEach((update) => update());
}

function setupCustomSelects() {
  document.querySelectorAll("select").forEach((select) => {
    const wrapper = document.createElement("div");
    wrapper.className = "gf-select";
    if (select.id === "language-select") wrapper.classList.add("gf-select-compact");

    const trigger = document.createElement("button");
    trigger.type = "button";
    trigger.className = "gf-select-trigger";
    trigger.setAttribute("aria-haspopup", "listbox");
    trigger.setAttribute("aria-expanded", "false");
    if (select.getAttribute("aria-label")) {
      trigger.setAttribute("aria-label", select.getAttribute("aria-label"));
    }

    const labelSpan = document.createElement("span");
    labelSpan.className = "gf-select-label";
    const chevron = document.createElement("span");
    chevron.className = "gf-select-chevron";
    chevron.setAttribute("aria-hidden", "true");
    chevron.textContent = "▾";
    trigger.append(labelSpan, chevron);

    const menu = document.createElement("div");
    menu.className = "gf-select-menu";
    menu.setAttribute("role", "listbox");
    menu.hidden = true;

    select.parentNode.insertBefore(wrapper, select);
    wrapper.append(select, trigger, menu);
    select.classList.add("gf-native-select");
    select.tabIndex = -1;

    const sync = () => {
      const selected = select.selectedOptions[0] ?? select.options[0];
      labelSpan.textContent = selected ? selected.textContent : "";
      trigger.disabled = select.disabled;
      wrapper.classList.toggle("is-disabled", select.disabled);
      menu.replaceChildren();
      for (const option of select.options) {
        const item = document.createElement("button");
        item.type = "button";
        item.className = "gf-select-option";
        item.setAttribute("role", "option");
        item.textContent = option.textContent;
        item.disabled = option.disabled;
        const isSelected = option.selected;
        item.setAttribute("aria-selected", String(isSelected));
        item.classList.toggle("is-selected", isSelected);
        item.addEventListener("click", () => {
          if (option.disabled) return;
          select.value = option.value;
          select.dispatchEvent(new Event("change", { bubbles: true }));
          closeAllCustomSelects();
          trigger.focus();
        });
        menu.append(item);
      }
    };

    const toggleMenu = (force) => {
      if (select.disabled) return;
      const open = force ?? !wrapper.classList.contains("is-open");
      closeAllCustomSelects(open ? wrapper : null);
      wrapper.classList.toggle("is-open", open);
      trigger.setAttribute("aria-expanded", String(open));
      menu.hidden = !open;
    };

    trigger.addEventListener("click", (event) => {
      event.stopPropagation();
      toggleMenu();
    });
    trigger.addEventListener("keydown", (event) => {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const enabled = [...select.options].filter((option) => !option.disabled);
        if (!enabled.length) return;
        const currentIndex = enabled.findIndex((option) => option.selected);
        const delta = event.key === "ArrowDown" ? 1 : -1;
        const next = enabled[(currentIndex + delta + enabled.length) % enabled.length];
        select.value = next.value;
        select.dispatchEvent(new Event("change", { bubbles: true }));
        sync();
      } else if (event.key === "Escape") {
        toggleMenu(false);
      }
    });

    select.addEventListener("change", sync);
    const observer = new MutationObserver(sync);
    observer.observe(select, {
      childList: true,
      subtree: true,
      characterData: true,
      attributes: true,
      attributeFilter: ["disabled"],
    });
    customSelectUpdaters.push(sync);
    sync();
  });

  document.addEventListener("click", () => closeAllCustomSelects());
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") closeAllCustomSelects();
  });
}

loadMetronomeSettings();
setupCustomSelects();
setupRack();
setupVoiceRack();
syncControlsFromSettings();
libraryToggle.title = t("collapseLibrary");
libraryToggle.setAttribute("aria-label", libraryToggle.title);
setView(currentView);
renderPresetButtons();
renderEngineLabels();
tunerToggle.querySelector("span:last-child").textContent = t("tunerOff");
renderTunerReading(null);
renderLooperStatus(lastLooperStatus);
for (const control of document.querySelectorAll("[data-setting]:not([type=checkbox])")) {
  const output = document.querySelector(`#${control.id}-value`);
  if (output) output.value = formatControlValue(control, Number(control.value));
}

async function initializeAudio() {
  await loadFactoryPresets();
  let startupError;
  try {
    const status = await invoke("get_audio_status");
    voiceCaptureActive = status.voiceCaptureActive;
    tunerEnabled = status.tunerEnabled;
    updateEngineState(status.running);
    tunerToggle.setAttribute("aria-pressed", String(tunerEnabled));
    tunerToggle.querySelector("span:last-child").textContent = t(tunerEnabled ? "tunerOn" : "tunerOff");
    if (tunerEnabled) pollTuner();
    startupError = status.error;
  } catch (error) {
    startupError = String(error);
  }
  await refreshDevices();
  if (startupError) setError(startupError);
  if (audioRunning) {
    sendLooperConfig();
    sendMetronomeConfig();
    pollLooper();
    pollAudioStatus();
  }
}

initializeAudio();