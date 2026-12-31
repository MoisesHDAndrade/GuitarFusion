# GuitarFusion

**Seu rack de efeitos de guitarra e voz em tempo real no desktop.**  
**Your real-time desktop guitar and voice effects rack.**

[Português](#português) · [English](#english) · [Arquitetura / Architecture](#arquitetura--architecture) · [Versionamento / Versioning](./versioning.md) · [Changelog](./CHANGELOG.md)

## Interface

**Rack de guitarra / Guitar rack**

![Rack de guitarra com biblioteca de efeitos e módulos selecionados](docs/screenshots/rack-guitarra.png)

**Canal de voz / Voice channel**

![Canal de voz com correção de afinação e efeitos](docs/screenshots/canal-voz.png)

---

## Português

O **GuitarFusion** é um aplicativo desktop de baixa latência para processamento de guitarra e voz em tempo real. A interface é construída com **Tauri**, **Vite** e **Tailwind CSS**, enquanto a captura de áudio, o afinador, a simulação de gabinete e toda a cadeia de efeitos rodam nativamente em **Rust**.

### Recursos principais

- **Rack de guitarra reordenável (9 módulos):** `Noise Gate`, `Compressor`, `Overdrive`, `Distortion` (ganho até 60×), `Fuzz`, `EQ` (graves, médios em 650 Hz ±12 dB e agudos), `Chorus`, `Delay / Echo` e `Reverb`. Inclui botão **INSTRUMENTO** para ligar/desligar a guitarra ao vivo sem estalos; a ordem dos efeitos pode ser alterada por arraste ou botões de movimento e é salva nos presets.
- **Looper em tempo real (guitarra e voz):** buffer *lock-free* de até 60 segundos com `Gravar`, `Tocar`, `Overdub` (com botão dedicado e contador de camadas), `Parar`, `Desfazer` (*undo*), `Limpar`, seletor de fonte (`Ambos`, `Guitarra` ou `Voz`), controle de nível e atalho rápido na tecla **`Espaço`**.
- **Metrônomo integrado (fora da gravação do loop):** ajuste de 40 a 240 BPM, **Tap Tempo**, compassos (`4/4`, `3/4`, `2/4`, `6/8`), acentuação no 1º tempo e volume independente — mixado estritamente após o looper para que o clique nunca saia gravado nos loops.
- **Simulação de gabinete 4×12 (`CAB 4x12`) e controle `TIGHT`:**
  - Gabinete modelado com 6 filtros biquad RBJ (`cab.rs`) posicionado automaticamente após o último estágio de ganho/EQ para domar agudos estridentes e entregar timbres orgânicos.
  - Controle `TIGHT` com corte de graves pré-saturação no Overdrive (estilo Tube Screamer) e na Distortion (100 a 600 Hz) para definição em riffs pesados.
- **Canal de voz independente:**
  - Entrada dedicada de microfone (canal separado na mesma interface ou outro dispositivo de áudio).
  - **Auto-Tune em tempo real (PSOLA no domínio do tempo):** correção de afinação sincronizada ao período da voz via análise YIN, com escolha de tonalidade (12 notas), escala (**Cromática**, **Maior** ou **Menor**) e intensidade (**Força**).
  - Dinâmica e ambiência vocal: `Compression`, `Chorus`, `Echo / Delay`, `Reverb`, ganho de entrada, volume independente, filtro passa-altas (75 Hz) contra ruído/DC e *fade-in* suave na partida.
- **Presets separados para Guitarra e Voz:**
  - **Guitarra:** presets de fábrica em inglês cobrindo de clean a metal moderno com gabinete 4×12 (`Clean`, `Country`, `Blues`, `Crunch`, `Classic Rock`, `Pop Rock Clean`, `Pop Rock Crunch`, `Indie`, `Emo Clean`, `Emocore`, `Grunge`, `Heavy Grunge`, `Grunge Clean Chorus`, `Grungegaze`, `Shoegaze`, `Shoegaze Wall`, `Shoegaze Dream Clean`, `Post-Rock`, `Ambient`, `Hardcore`, `Metal`, `Nu Metal`, `Metalcore`, `Metalcore Rhythm`, `Metalcore Lead`, `Djent`, `Doom`, `Stoner`, `Lead`, `Fuzz`).
  - **Voz:** presets dedicados (`Clean Vocal`, `Studio Pop`, `Auto-Tune Pop`, `Warm Ballad`, `Vocal Chorus`, `Slapback Echo`, `Arena Reverb`).
  - Trocar presets em um rack preserva o outro integralmente; presets pessoais são salvos localmente para cada rack.
  - **Atalhos de teclado por preset:** selecione qualquer preset (de Guitarra ou Voz) e clique em **Definir atalho** para vinculá-lo a uma tecla (`1`–`9`, `F1`–`F12`, `A`–`Z`, etc.) e trocar timbres instantaneamente enquanto toca.
- **Afinador cromático:** detecção de pitch em tempo real (55–1200 Hz) com nota, frequência, desvio em cents e indicador visual (-50¢ a +50¢).
- **Motor de áudio de baixa latência:** buffers circulares *lock-free* (`rtrb`) com controle automático de acúmulo/*clock drift* para manter o atraso baixo e estável durante sessões longas.
- **Interface bilíngue e modular:** alternância instantânea entre **Português** e **English**, biblioteca lateral recolhível e seleção de dispositivos de entrada/saída com suporte a canais individuais.

### Primeiros passos

1. Conecte sua interface de áudio e use **fones de ouvido** para evitar realimentação acústica. Comece com o volume **MASTER** baixo.
2. Em **Dispositivos**, selecione a entrada da guitarra, a saída de áudio e (se for usar voz) o microfone.
3. Para usar o canal vocal, ative-o na aba **Voz** **antes de ligar o áudio**.
4. Clique em **Ligar áudio** e escolha um preset ou adicione/ative módulos pela biblioteca lateral.
5. Para timbres com alto ganho mais limpos e definidos, mantenha **`CAB 4x12`** ligado e ajuste **`TIGHT`** e **`MÉDIOS`** conforme sua guitarra.
6. Para correção vocal perceptível no **Auto-Tune**, selecione a **Tonalidade** e mude a **Escala** para **Maior** ou **Menor**.

> **Nota sobre taxa de amostragem:** os dispositivos de entrada, voz e saída precisam operar na **mesma taxa de amostragem** (ex.: 48 kHz). O aplicativo ainda não faz reamostragem automática entre taxas diferentes.

### Executar em desenvolvimento

Requisitos: **Node.js 22+**, **Rust / Cargo** e as [dependências de sistema do Tauri](https://v2.tauri.app/start/prerequisites/).

No Linux (Debian/Ubuntu):

```sh
sudo apt install build-essential curl wget file libssl-dev libxdo-dev \
  libasound2-dev libayatana-appindicator3-dev librsvg2-dev libwebkit2gtk-4.1-dev
```

Na pasta do projeto:

```sh
npm ci
npm run tauri -- dev
```

Para gerar o pacote nativo de produção no sistema operacional atual:

```sh
npm run tauri -- build
```

Se estiver usando o VS Code em Flatpak com as dependências instaladas no host:

```sh
flatpak-spawn --host --directory="$PWD" \
  --env=PATH="$HOME/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" \
  npm run tauri -- dev
```

### Testes e contribuição

```sh
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
python3 tools/release.py --check
python3 -m unittest discover -s tests
```

Contribuições são bem-vindas! Ao relatar problemas, informe o sistema operacional, a interface de áudio e os passos para reproduzir. Para commits, siga o padrão [Conventional Commits](https://www.conventionalcommits.org/) e consulte a [política de versionamento](./versioning.md). Para preparar uma release, execute `python3 tools/release.py`.

---

## English

**GuitarFusion** is a low-latency desktop application for real-time guitar and vocal processing. Its UI is built with **Tauri**, **Vite**, and **Tailwind CSS**, while audio I/O, pitch detection, cabinet simulation, and DSP effects run natively in **Rust**.

### Key features

- **Reorderable guitar rack (9 modules):** `Noise Gate`, `Compressor`, `Overdrive`, `Distortion` (drive up to 60×), `Fuzz`, `EQ` (3-band: Bass, Mids @ 650 Hz ±12 dB, Treble), `Chorus`, `Delay / Echo`, and `Reverb`. Includes a live **INSTRUMENT** toggle with click-free muting; reorder effects via drag-and-drop or move buttons, saved per preset.
- **Real-time Looper (guitar & voice):** lock-free buffer up to 60 seconds with `Record`, `Play`, dedicated `Overdub` (with layer counter), `Stop`, `Undo`, `Clear`, source selector (`Both`, `Guitar`, or `Voice`), loop level, and **`Space`** keyboard shortcut.
- **Built-in Metronome (excluded from loop recordings):** 40–240 BPM, **Tap Tempo**, time signatures (`4/4`, `3/4`, `2/4`, `6/8`), accented downbeat, and independent volume — mixed strictly post-looper so metronome clicks never bleed into recorded loops.
- **4×12 Cabinet Simulation (`CAB 4x12`) & `TIGHT` control:**
  - 6-stage RBJ biquad speaker cabinet model (`cab.rs`) automatically placed after the last gain/EQ stage to tame harsh high frequencies.
  - `TIGHT` pre-gain low-cut filter for Overdrive (Tube Screamer style) and Distortion (100–600 Hz) for focused high-gain articulation.
- **Independent voice channel:**
  - Dedicated microphone input (shared audio interface channel or separate input device).
  - **Real-time PSOLA Pitch Correction (Auto-Tune):** time-domain pitch-synchronous dual-tap shifter guided by YIN pitch analysis, supporting all 12 keys, **Chromatic / Major / Minor** scales, and adjustable retune strength.
  - Vocal effects: `Compression`, `Chorus`, `Echo / Delay`, `Reverb`, input gain, output level, 75 Hz high-pass DC/hum filter, and smooth startup fade-in.
- **Separate Guitar & Voice presets:**
  - **Guitar:** English factory presets spanning clean to modern high-gain with 4×12 cabinet simulation (`Clean`, `Country`, `Blues`, `Crunch`, `Classic Rock`, `Pop Rock Clean`, `Pop Rock Crunch`, `Indie`, `Emo Clean`, `Emocore`, `Grunge`, `Heavy Grunge`, `Grunge Clean Chorus`, `Grungegaze`, `Shoegaze`, `Shoegaze Wall`, `Shoegaze Dream Clean`, `Post-Rock`, `Ambient`, `Hardcore`, `Metal`, `Nu Metal`, `Metalcore`, `Metalcore Rhythm`, `Metalcore Lead`, `Djent`, `Doom`, `Stoner`, `Lead`, `Fuzz`).
  - **Voice:** dedicated vocal presets (`Clean Vocal`, `Studio Pop`, `Auto-Tune Pop`, `Warm Ballad`, `Vocal Chorus`, `Slapback Echo`, `Arena Reverb`).
  - Switching presets in one rack never overwrites or interrupts the other; user presets are stored locally per rack.
  - **Preset keyboard shortcuts:** select any Guitar or Voice preset and click **Set shortcut** to bind a key (`1`–`9`, `F1`–`F12`, `A`–`Z`, etc.) for instant hands-free preset switching while playing.
- **Chromatic tuner:** real-time YIN pitch detection (55–1200 Hz) with note, frequency, cents readout, and visual needle meter (-50¢ to +50¢).
- **Low-latency audio engine:** lock-free `rtrb` ring buffers with automatic clock-drift/backlog trimming to prevent latency growth over long sessions.
- **Bilingual modular UI:** instant **Portuguese / English** switching, collapsible effect library, custom dark controls, and per-channel device routing.

### Getting started

1. Connect your audio interface and use **headphones** to avoid acoustic feedback. Start with a low **MASTER** level.
2. Open **Devices** and choose your guitar input, audio output, and (optionally) microphone input.
3. To use vocals, enable the voice channel in the **Voice** tab **before starting audio**.
4. Click **Start audio** and try a preset or add modules from the side library.
5. For tighter, less fizzy high-gain tones, keep **`CAB 4x12`** enabled and dial in **`TIGHT`** and **`MIDS`**.
6. For scale-locked **Auto-Tune**, choose a **Key** and set **Scale** to **Major** or **Minor**.

> **Sample rate note:** guitar input, voice input, and audio output devices must run at the **same sample rate** (e.g., 48 kHz). Automatic sample-rate conversion is not yet implemented.

### Development

Requirements: **Node.js 22+**, **Rust / Cargo**, and the [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/). For Linux packages, see the `apt install` command above.

```sh
npm ci
npm run tauri -- dev
```

Build a native bundle with `npm run tauri -- build` on the target OS. Run the test suite using the commands in [Testes e contribuição](#testes-e-contribuição).

---

## Arquitetura / Architecture

```text
GuitarFusion/
├── index.html                 # Layout da interface / UI layout
├── src/
│   ├── main.js                # Estado, presets (guitarra/voz), controles e IPC Tauri
│   ├── rack.js                # Normalização e reordenação de módulos
│   ├── i18n.js                # Traduções PT-BR / EN
│   └── style.css              # Tema escuro, rack e selects customizados
├── src-tauri/src/
│   ├── main.rs                # Comandos Tauri e gerenciamento de estado
│   ├── audio.rs               # Streams CPAL, ring buffers, controle de drift, afinador e YIN vocal
│   ├── effects.rs             # Cadeia DSP de guitarra, canal vocal e shifter PSOLA
│   ├── cab.rs                 # Simulador de gabinete 4×12 e filtros biquad RBJ
│   ├── looper.rs              # Looper lock-free em tempo real (guitarra e voz)
│   ├── metronome.rs           # Metrônomo lock-free mixado pós-looper
│   └── presets.rs             # Presets de fábrica com gabinete 4×12
├── tests/                     # Testes unitários JS e de release
└── tools/release.py           # Sincronização de versão, changelog e release
```

---

## Tecnologia & Licença / Technology & License

**Tauri · Rust · CPAL · rtrb · Vite · Tailwind CSS**

Este projeto é licenciado sob a **GNU General Public License v3.0 (GPL-3.0-or-later)**.

- **Permitido (PT-BR):** uso pessoal ou comercial, modificação, distribuição e estudo do código-fonte.
- **Condições (PT-BR):** ao redistribuir o software ou versões modificadas, é obrigatório disponibilizar o código-fonte, manter a licença **GPL-3.0** (*copyleft*), preservar os avisos de direitos autorais e documentar alterações relevantes.
- **Sem garantia (PT-BR):** o software é fornecido "como está", sem garantias expressas ou implícitas.

This project is licensed under the **GNU General Public License v3.0 (GPL-3.0-or-later)**.

- **Permissions (EN):** commercial use, modification, distribution, and private use.
- **Conditions (EN):** redistributed binaries or derivative works must disclose source code, use the same **GPL-3.0** license (copyleft), retain copyright/license notices, and state significant changes.
- **Limitations (EN):** provided "as is", without warranty or liability.
