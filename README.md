<div align="center">

<img src="assets/icons/pista-local-ai-256.png" alt="The logo: a smiling pistachio in its shell" width="128">

# Pista Local AI

**A light, native chat app for local AI models, on Windows, Linux and macOS.**

[![Release](https://img.shields.io/github/v/release/RED-MLab/pista-local-ai?color=f08c3a)](https://github.com/RED-MLab/pista-local-ai/releases/latest)
[![Tests](https://github.com/RED-MLab/pista-local-ai/actions/workflows/test.yml/badge.svg)](https://github.com/RED-MLab/pista-local-ai/actions/workflows/test.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-9dc24f)](LICENSE)

[Download](https://github.com/RED-MLab/pista-local-ai/releases/latest) · [Install](#install) · [Usage](#usage) · [Report a problem](https://github.com/RED-MLab/pista-local-ai/issues/new/choose)

Made by RED-MLab

![A tour of the app: a small pistachio explains what Q4 means, a small worker shows what the model is thinking about, and the colours change](docs/demo.gif)

</div>

Pista Local AI is a desktop app for chatting with AI models that run on your own computer through [Ollama](https://ollama.com). Your chats, documents and pictures stay on your computer. The app only talks to Ollama, and the internet is only needed to install Ollama and to download models.

New to local AI? The app installs Ollama for you, looks at your computer, recommends a model, and has a guide that explains everything in simple words.

## Features

- **Easy start:** if Ollama is missing, one click installs it. If it isn't running, the app starts it, and stops it again when you close the app.
- **Models for your computer:** the app finds your RAM, graphics card, processor and disk, or lets you type them in. It recommends models and labels each one: *Fast*, *Runs well*, *Slow*, *Tight* or *Too big*.
- **More than 120 downloads:** from tiny models for 4 GB laptops to 120B models for workstations, for chat, code, education and pictures. You can also install any other model from Ollama's library or Hugging Face by its name.
- **A little helper:** a pista in the corner explains what the mouse is on, gives tips and talks. It can be muted or switched off.
- **A small worker:** next to the send button, it shows in its think bubble what the model is doing: reading, calculating, writing code or having an idea. Choose one of six, or none.
- **Your own look:** 10 themes, backgrounds or your own picture, colours, text size, your photo, and symbols for projects.
- **Documents:** add PDF, Word, LibreOffice, PowerPoint, text and code files. They work with every model. For long documents, the app picks the parts that fit your question.
- **Pictures:** ask about photos and screenshots with models that can see. If yours can't, the app tells you which one can.
- **Projects:** keep chats about one topic together, with instructions and documents that all of them know.
- **Modes and tones:** *Normal*, *Code* and *Education*, and a tone that you pick or write yourself.
- **Thinking:** let models that can reason think before they answer, and read their thoughts.
- **Better answers:** tell the app about you once, change a message, get another answer, set the creativity and how much the model keeps in mind.
- **Order in your chats:** search all messages, pin chats, copy them, or save them as Markdown files.
- **Help everywhere:** a guide (F1), small info boxes, and examples to start with.
- **Light:** native code without a browser inside. It uses about 30 MB of memory, even with the animations, so the rest is free for the model.

## Screenshots

These pictures and the tour above show example chats. Real answers depend on your model.

| | |
|---|---|
| ![The model is thinking, with an own picture in the background](docs/chat.png) | ![The pista in the corner explains what Q4 means](docs/helper.png) |
| ![The settings for themes, colours and backgrounds](docs/look.png) | ![The Models page with this computer's hardware and recommended models](docs/models.png) |
| ![A project with its symbol, instructions and chats](docs/project.png) | ![The chapter of the guide about the look of the app](docs/guide.png) |

![The same chat in nine themes](docs/themes.jpg)

## Requirements

- **Windows 10 (22H2) or 11**, or **Linux** from 2022 or later, such as Ubuntu 22.04. Both on a 64-bit Intel or AMD computer.
- Or **macOS 14** or later, on a Mac with an Apple chip or with Intel.
- **[Ollama](https://ollama.com).** The app can install it for you.
- **RAM for the model.** Small models work with 4 to 8 GB. A graphics card is not needed, but makes answers faster.

## Install

### Windows

1. Open the [latest release](https://github.com/RED-MLab/pista-local-ai/releases/latest) and download the file that ends in `windows-x86_64-setup.exe`.
2. Open it and follow the steps. It installs only for you and needs no administrator.
3. Open **Pista Local AI** from the Start menu.

Windows may show a blue window that says *Windows protected your PC*, because the app is new and not signed with a paid certificate. Click **More info**, then **Run anyway**. Next to each download is a `.sha256` file, with which you can check that it is complete and unchanged.

If you don't want to install anything, download the file that ends in `portable.zip`, unpack it and open `pista-local-ai.exe`.

### Linux

You don't need Rust for this.

1. Open the [latest release](https://github.com/RED-MLab/pista-local-ai/releases/latest) and download the file that ends in `linux-x86_64.tar.gz`.
2. Open a terminal in the folder with the download and unpack it:

   ```bash
   tar xzf pista-local-ai-*-linux-x86_64.tar.gz
   ```

3. Run the install script:

   ```bash
   ./pista-local-ai-*-linux-x86_64/install.sh
   ```

4. Open **Show Apps** and search for **Pista Local AI**. If it isn't there yet, log out and in again.

You can delete the download afterwards. To update later, do the same with the new version, on Windows too.

### macOS

1. Open the [latest release](https://github.com/RED-MLab/pista-local-ai/releases/latest) and download the file that ends in `macos-arm64.dmg` for a Mac with an Apple chip (M1 or newer), or in `macos-x86_64.dmg` for one with Intel. *About This Mac* in the Apple menu shows which one you have.
2. Open it and drag **Pista Local AI** onto **Applications**.
3. Open it from there. The first time, macOS says that it can't check the app, because it is not signed with a paid certificate. Click **Done**, open *System Settings*, *Privacy & Security*, scroll down and click **Open Anyway**.

On Macs with Intel, Ollama uses only the processor, so choose small models.

### From source

You need [Rust](https://rustup.rs) 1.88 or newer, Git and a C compiler. On Windows, the Rust installer offers the compiler, and `cargo run --release` starts the app. On a Mac, `xcode-select --install` gets the compiler. On Ubuntu or Debian:

```bash
sudo apt install build-essential git
```

```bash
git clone https://github.com/RED-MLab/pista-local-ai.git
```

```bash
cd pista-local-ai
```

```bash
./install.sh
```

The first build takes a few minutes. To update later, run `git pull` and then `./install.sh` again.

To try the app without installing it, use `cargo run --release`.

On a Mac, the script puts the app into *Applications*.

### What the Linux install script does

It copies these files into your home folder, which needs no `sudo`. Only if your desktop lacks one of a few small libraries, such as `libxkbcommon-x11`, it asks before it installs them.


| File | Where it goes |
|---|---|
| The app | `~/.local/bin/pista-local-ai` |
| The entry for "Show Apps" | `~/.local/share/applications/pista-local-ai.desktop` |
| The icons | `~/.local/share/icons/hicolor/` |

## Uninstall

**Windows:** open *Settings*, *Apps*, and uninstall Pista Local AI there.

**macOS:** move the app from *Applications* to the bin.

**Linux:** run this in the folder of the download or the source code:

```bash
./uninstall.sh
```

All of them remove the app and its icons. Your chats, Ollama and your models are kept. To delete the chats too, delete the folder from [Your data](#your-data).

## Usage

The guide in the app (F1) explains everything step by step. In short:

**Get a model.** Open **Models** in the sidebar. The two recommendations at the top suit your computer. Click a model in the list to see all its versions. `q4_K_M` is the best choice for most people. `q8_0` is a little more exact, but about twice as big.

**Chat.** Write a message and press Enter. The model, mode and tone are below the input. The paper clip adds documents and pictures.

**Projects.** Click the folder with the plus to make one. Its page has room for instructions and documents, and every chat in the project uses them.

**Settings.** Click the gear next to your name. *You* has your name, your photo and what the model should know about you. *Look* has the themes and backgrounds. *Pista* has the helper, its voice and the six workers. *Answers* has the tone, the creativity and the memory of the model.

**Symbols.** Point at a project, click the three dots and pick *Change symbol*.

On a Mac, press Cmd instead of Ctrl.

| Key | What it does |
|---|---|
| Enter | Send the message |
| Shift + Enter | New line |
| Ctrl + N | New chat |
| Ctrl + K | Search chats |
| Ctrl + O | Add files |
| Ctrl + B | Hide or show the sidebar |
| Ctrl + , | Settings |
| F1 | Guide |
| Escape | Close or cancel |

### Your data

Chats and settings are JSON files in this folder. Copy it to make a backup.

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\pista-local-ai` |
| Linux | `~/.local/share/pista-local-ai` |
| macOS | `~/Library/Application Support/pista-local-ai` |

If you used the app when it was called Local Chat, your chats and settings move over on the first start.

### Good to know

- A model keeps only a part of a long chat in mind, and forgets the oldest messages first. You can change how much in the settings. More needs more RAM.
- The memory numbers on the Models page are estimates, and the recommendations are our own opinion, based on the size and age of the models.
- Scanned PDFs have no text. Add a picture of the page instead. For Excel tables, save them as CSV.
- Dropping files on the window works on Windows, on macOS and on Linux with X11. On Wayland, use the paper clip.
- Text in messages can't be selected with the mouse yet. Use the copy buttons.
- Cmd + Q on macOS closes the app at once, without saving a reply that is still being written. Closing the window saves it.
- On Linux, models that you installed earlier may belong to Ollama's system service. If they don't show up, close the app, run `sudo systemctl enable --now ollama`, and open the app again.

## Roadmap

- Selecting text in messages with the mouse.
- Excel files and scanned documents.
- A signed app for macOS.

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to start. If you found a security problem, please read [SECURITY.md](SECURITY.md) first.

## License

Pista Local AI is released under the [MIT License](LICENSE).

It includes the fonts [Inter](https://rsms.me/inter/) and [JetBrains Mono](https://www.jetbrains.com/lp/mono/) and icons from [Lucide](https://lucide.dev). Their licenses are in [`assets/fonts/`](assets/fonts). The voice of the pista is an original one, made with the open speech models [Pocket TTS](https://huggingface.co/kyutai/pocket-tts) by Kyutai ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) and [Supertonic](https://huggingface.co/Supertone/supertonic-2) by Supertone, and then changed. [`scripts/voice.py`](scripts/voice.py) shows how.
