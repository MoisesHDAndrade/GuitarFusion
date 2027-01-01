# Changelog

## [1.4.0] - 2027-01-01

### Novidades
- add tests for adaptive stream stability and delay read wrapping (`0796fbc`)

## [1.3.1] - 2026-12-31

### Refatorações
- replace ring buffer trimming with adaptive stream resampling for audio engines (`dc317a0`)

## [1.3.0] - 2026-12-31

### Novidades
- add metronome functionality with UI controls and localization (`6610b98`)
- integrate metronome functionality with audio processing (`b621675`)

## [1.1.0] - 2026-12-31

### Novidades
- add dedicated looper overdub control and layer tracking (`f2a1210`)

## [1.0.0] - 2026-12-31

### Atualizações principais
- add looper module and audio routing updates (`7f24463`)

## [0.8.0] - 2026-12-31

### Novidades
- enhance voice processing and update app version handling (`b5a66be`)

## [0.7.0] - 2026-12-31

### Novidades
- add voice presets and enhance voice processing features (`e2cfb10`)

## [0.6.3] - 2026-12-31

### Refatorações
- remove unused period_samples from VoicePitchState and simplify pitch analysis logic (`cf78983`)

## [0.6.2] - 2026-12-31

### Novidades
- Enhance guitar effects and presets (`2bedf1a`)
- add application icons and update header logo (`be5a061`)

### Refatorações
- remove unused dependencies and optimize delay calculations in PsolaShifter (`8559cc4`)
- remove unused application icon SVG file (`1c3f1df`)

## [0.4.0] - 2026-12-31

### Novidades
- add vocal compression settings and presets (`26f6c6f`)

## [0.3.0] - 2026-12-31

### Novidades
- implement effects rack with drag-and-drop functionality (`f0121d1`)

## [0.2.1] - 2026-12-31

### Correções
- torna testes de release independentes da versão (`d28e9cb`)

## [0.2.0] - 2026-12-31

### Novidades
- adiciona efeitos, autotune, equalização, idiomas e versionamento (`2cf98ca`)

Release notes are generated from Conventional Commits by `tools/release.py`.
