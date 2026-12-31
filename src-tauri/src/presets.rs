//! Presets de fábrica. Exigem os campos `mid`, `tight` e `cab`.
use crate::effects::{EffectSettings, RackEffect};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: &'static str,
    pub settings: EffectSettings,
}

/// Base comum: gabinete ligado, EQ (bass, mid, treble), tight e volume.
fn base(eq: [f32; 3], tight: f32, output: f32) -> EffectSettings {
    let mut s = EffectSettings::default();
    s.cab = true;
    [s.bass, s.mid, s.treble] = eq;
    s.tight = tight;
    s.output_level = output;
    s
}

fn gate(s: &mut EffectSettings, db: f32) {
    s.gate.enabled = true;
    s.gate.threshold_db = db;
}
fn comp(s: &mut EffectSettings, db: f32, ratio: f32) {
    s.compressor.enabled = true;
    s.compressor.threshold_db = db;
    s.compressor.ratio = ratio;
}
fn od(s: &mut EffectSettings, drive: f32, tone: f32, level: f32) {
    let o = &mut s.overdrive;
    (o.enabled, o.drive, o.tone, o.level) = (true, drive, tone, level);
}
fn dist(s: &mut EffectSettings, drive: f32) {
    s.distortion.enabled = true;
    s.distortion.drive = drive;
}
fn fuzz(s: &mut EffectSettings, drive: f32, tone: f32, level: f32) {
    let f = &mut s.fuzz;
    (f.enabled, f.drive, f.tone, f.level) = (true, drive, tone, level);
}
fn chorus(s: &mut EffectSettings, rate: f32, depth: f32, mix: f32) {
    let c = &mut s.chorus;
    (c.enabled, c.rate_hz, c.depth, c.mix) = (true, rate, depth, mix);
}
fn delay(s: &mut EffectSettings, ms: f32, feedback: f32, mix: f32) {
    let d = &mut s.delay;
    (d.enabled, d.time_ms, d.feedback, d.mix) = (true, ms, feedback, mix);
}
fn reverb(s: &mut EffectSettings, room: f32, mix: f32) {
    let r = &mut s.reverb;
    (r.enabled, r.room, r.mix) = (true, room, mix);
}

/// Reverb antes do fuzz: a cauda também satura (parede de som).
fn wall_order() -> [RackEffect; 9] {
    use RackEffect::*;
    [Gate, Compressor, Chorus, Reverb, Fuzz, Overdrive, Distortion, Eq, Delay]
}

pub fn factory_presets() -> Vec<Preset> {
    let mut list = Vec::new();
    let mut add = |name, settings| list.push(Preset { name, settings });

    let mut s = base([0.55, 0.42, 0.62], 0.75, 0.8);
    gate(&mut s, -44.0); od(&mut s, 1.0, 0.65, 1.1); dist(&mut s, 32.0);
    add("Metalcore Rhythm", s);

    let mut s = base([0.5, 0.58, 0.6], 0.5, 0.75);
    gate(&mut s, -50.0); od(&mut s, 2.0, 0.6, 1.0); dist(&mut s, 25.0);
    delay(&mut s, 420.0, 0.3, 0.2); reverb(&mut s, 0.5, 0.15);
    add("Metalcore Lead", s);

    let mut s = base([0.6, 0.55, 0.58], 0.45, 0.8);
    gate(&mut s, -45.0); od(&mut s, 4.0, 0.55, 1.1); dist(&mut s, 16.0);
    add("Hardcore", s);

    let mut s = base([0.62, 0.48, 0.55], 0.15, 0.75);
    gate(&mut s, -50.0); dist(&mut s, 22.0);
    add("Grunge Verso Pesado", s);

    let mut s = base([0.58, 0.55, 0.5], 0.1, 0.8);
    od(&mut s, 3.0, 0.4, 0.8); chorus(&mut s, 0.6, 0.7, 0.45); reverb(&mut s, 0.45, 0.15);
    add("Grunge Clean Chorus", s);

    let mut s = base([0.68, 0.45, 0.48], 0.0, 0.55);
    fuzz(&mut s, 18.0, 0.5, 0.7); chorus(&mut s, 0.35, 0.6, 0.35);
    reverb(&mut s, 0.85, 0.4); s.rack_order = wall_order();
    add("Grungegaze", s);

    let mut s = base([0.55, 0.45, 0.55], 0.0, 0.55);
    fuzz(&mut s, 14.0, 0.6, 0.65); chorus(&mut s, 0.25, 0.8, 0.5);
    reverb(&mut s, 0.93, 0.65); delay(&mut s, 520.0, 0.5, 0.3);
    s.rack_order = wall_order();
    add("Shoegaze Parede", s);

    let mut s = base([0.45, 0.5, 0.62], 0.1, 0.8);
    comp(&mut s, -20.0, 3.0); chorus(&mut s, 0.5, 0.5, 0.3);
    delay(&mut s, 460.0, 0.45, 0.35); reverb(&mut s, 0.9, 0.5);
    add("Shoegaze Dream Clean", s);

    let mut s = base([0.5, 0.6, 0.6], 0.3, 0.55);
    comp(&mut s, -18.0, 3.0); od(&mut s, 5.0, 0.6, 0.9);
    delay(&mut s, 330.0, 0.2, 0.15); reverb(&mut s, 0.4, 0.15);
    add("Pop Rock Crunch", s);

    let mut s = base([0.45, 0.55, 0.65], 0.05, 0.9);
    comp(&mut s, -22.0, 4.0); chorus(&mut s, 0.8, 0.4, 0.2); reverb(&mut s, 0.5, 0.2);
    add("Pop Rock Clean", s);

    let mut s = base([0.55, 0.57, 0.6], 0.35, 0.75);
    gate(&mut s, -50.0); od(&mut s, 3.0, 0.55, 1.0); dist(&mut s, 14.0);
    reverb(&mut s, 0.45, 0.12);
    add("Emocore", s);

    let mut s = base([0.48, 0.55, 0.62], 0.1, 0.85);
    comp(&mut s, -22.0, 3.0); delay(&mut s, 380.0, 0.3, 0.25); reverb(&mut s, 0.65, 0.3);
    add("Emo Clean", s);

    let mut s = base([0.7, 0.2, 0.65], 0.3, 0.8);
    gate(&mut s, -42.0); od(&mut s, 1.5, 0.6, 1.0); dist(&mut s, 28.0);
    add("Nu Metal", s);

    let mut s = base([0.5, 0.45, 0.6], 0.9, 0.85);
    gate(&mut s, -40.0); comp(&mut s, -18.0, 4.0); od(&mut s, 1.0, 0.7, 1.3);
    dist(&mut s, 30.0);
    add("Djent", s);

    let mut s = base([0.6, 0.65, 0.45], 0.0, 0.55);
    fuzz(&mut s, 24.0, 0.45, 0.75);
    add("Stoner", s);

    list
}
