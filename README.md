# GuitarFusion

**Seu rack de efeitos de guitarra e voz no desktop.**  
**Your desktop guitar and voice effects rack.**

[Português](#português) · [English](#english) · [Versionamento / Versioning](./versioning.md) · [Changelog](./CHANGELOG.md)

---

## Português

O GuitarFusion é um aplicativo desktop em desenvolvimento para processar
guitarra e voz em tempo real. A interface é construída com Tauri, Vite e
Tailwind CSS; a captura e o processamento de áudio ficam no Rust.

### O que você encontra

- **Rack de guitarra:** noise gate, compressor, overdrive, distorção, fuzz, chorus, delay e reverb. A ordem pode ser alterada por arraste ou pelos botões de movimento e é salva nos presets.
- **Controle de timbre:** graves e agudos independentes; 50% é a posição neutra.
- **Afinador cromático** e presets de fábrica para diferentes estilos.
- **Canal de voz independente:** entrada de microfone, correção de afinação,
  compressão, chorus, echo e reverb.
- **Biblioteca recolhível:** escolha os módulos de guitarra ou voz que aparecem no rack; cada módulo tem seu próprio controle de ativação.
- **Presets pessoais** salvos localmente e interface em português ou inglês.
- Seleção de dispositivos de entrada e saída, com suporte a canais separados
  quando disponíveis.

### Primeiros passos

1. Conecte a interface de áudio e use **fones de ouvido** para evitar
   realimentação acústica. Comece com volume baixo.
2. Em **Dispositivos**, selecione a entrada da guitarra e a saída de áudio.
3. Para usar voz, ative o canal de voz e escolha o microfone **antes de ligar
   o áudio**.
4. Clique em **Ligar áudio** e experimente um preset ou ative os efeitos
   individualmente. Ajuste graves, agudos e volume conforme necessário.
5. Se o som estiver excessivamente saturado, reduza o ganho ou evite empilhar
   overdrive, distorção e fuzz.

Use as abas **Guitarra**, **Voz** e **Afinador** para alternar as áreas. Na
biblioteca lateral, adicione os módulos desejados e ligue-os no próprio rack.
Remover um módulo também o desliga, mas preserva seus ajustes. Os dispositivos
ficam no menu superior e os presets podem ser expandidos no rack.

Os dispositivos de entrada, voz e saída precisam usar a **mesma taxa de
amostragem**. O aplicativo ainda não faz conversão entre taxas. O idioma e os
presets ficam armazenados localmente no ambiente da interface.

### Executar em desenvolvimento

Requisitos: Node.js 22 ou superior, Rust com Cargo e as
[dependências de sistema do Tauri](https://v2.tauri.app/start/prerequisites/).
No Linux, instale também as dependências de áudio e janela:

```sh
sudo apt install build-essential curl wget file libssl-dev libxdo-dev \
  libasound2-dev libayatana-appindicator3-dev librsvg2-dev libwebkit2gtk-4.1-dev
```

Na pasta do projeto:

```sh
npm ci
npm run tauri -- dev
```

Para criar uma distribuição nativa, use `npm run tauri -- build` no sistema
operacional de destino. A CI verifica builds em Linux, Windows e macOS; isso
não substitui testes com cada dispositivo de áudio.

Se estiver usando o VS Code em Flatpak e as dependências estiverem instaladas no
host, inicie o aplicativo fora do sandbox:

```sh
flatpak-spawn --host --directory="$PWD" \
  --env=PATH="$HOME/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" \
  npm run tauri -- dev
```

### Testes e contribuição

```sh
npm test
npm run build
cargo test
python3 tools/release.py --check
python3 -m unittest discover -s tests
```

Contribuições são bem-vindas. Descreva o problema, o sistema operacional, a
interface de áudio e os passos para reproduzi-lo. Para mudanças de código, use
mensagens no padrão [Conventional Commits](https://www.conventionalcommits.org/)
e consulte a [política de versionamento](./versioning.md).
Para criar um commit das alterações pendentes e preparar uma release, execute
`python3 tools/release.py` e revise os arquivos antes de confirmar.

---

## English

GuitarFusion is a desktop application in development for real-time guitar and
voice processing. Its interface is built with Tauri, Vite, and Tailwind CSS;
audio capture and processing run in Rust.

### Features

- **Guitar rack:** noise gate, compressor, overdrive, distortion, fuzz, chorus, delay, and reverb. Effects can be reordered by dragging or using the move buttons, and their order is saved in presets.
- **Tone controls:** independent bass and treble; 50% is neutral.
- **Chromatic tuner** and factory presets for a range of styles.
- **Independent voice channel:** microphone input, pitch correction,
  compression, chorus, echo, and reverb.
- **Collapsible library:** choose which guitar or voice modules appear in the rack; each has its own enable switch.
- **Personal presets** stored locally and a Portuguese/English interface.
- Selectable input and output devices, with separate input channels where available.

### Getting started

1. Connect your audio interface and use **headphones** to prevent acoustic
   feedback. Start with a low volume.
2. Under **Devices**, select the guitar input and audio output.
3. To use voice, enable the voice channel and choose its microphone **before
   starting audio**.
4. Click **Start audio** and try a preset or enable effects individually.
   Adjust bass, treble, and volume as needed.
5. If the sound is overly saturated, lower the drive or avoid stacking
   overdrive, distortion, and fuzz.

Use the **Guitar**, **Voice**, and **Tuner** tabs to switch views. Add modules
from the library and enable them in the rack. Removing a module also disables
it while preserving its settings. Devices are in the top menu, and presets can
be expanded in the rack.

Input, voice, and output devices must use the **same sample rate**. Sample-rate
conversion is not implemented yet. Language preferences and presets are stored
locally in the interface environment.

### Development

Requirements: Node.js 22 or newer, Rust with Cargo, and the
[Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/).
For Linux audio and windowing packages, see the installation command above.

```sh
npm ci
npm run tauri -- dev
```

Build a native bundle with `npm run tauri -- build` on the target operating
system. CI checks builds on Linux, Windows, and macOS; individual audio devices
still need real-world testing.

### Tests and contributions

Run the commands listed in [Testes e contribuição](#testes-e-contribuição).
When reporting a problem, include your operating system, audio interface, and
reproduction steps. Contributions should use
[Conventional Commits](https://www.conventionalcommits.org/); see the
[versioning policy](./versioning.md) for releases.
Run `python3 tools/release.py` to commit pending changes and prepare a release;
review the files before confirming.

---

## Technology & license

Tauri · Rust · CPAL · Vite · Tailwind CSS  
The project manifest declares **GPL-3.0-or-later**. Vendored `micromath` has a
targeted silent-audio fix; its upstream licenses are included in
[`vendor/micromath`](./vendor/micromath).
