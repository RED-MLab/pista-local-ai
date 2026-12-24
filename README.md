# Pista Local AI

A light, native Linux chat app for local Ollama models.

Made by RED-MLab

Pista Local AI is a desktop app for chatting with AI models that run on your own computer through [Ollama](https://ollama.com). Your chats stay on your computer. The app only talks to Ollama, and the internet is only needed to download models.

## Features

- **Chat with streaming:** replies appear word by word, with a Stop button. Lists, tables and code blocks are formatted, and code has a copy button.
- **Model dropdown:** switch models below the input. The old model leaves the RAM before the new one is loaded.
- **Modes:** *Normal* for everyday questions, *Code* for working code with short explanations, and *Education* for step-by-step teaching.
- **Tone:** pick one, such as friendly, formal or concise, or write your own. A chat keeps its tone from start to end.
- **Groups:** keep related chats together, and rename, move or delete them.
- **Models screen:** see which popular models fit in your computer's RAM, choose a size and a quantization, and install or delete models.
- **Starts Ollama for you:** if Ollama isn't running, the app starts it, and stops it again when you close the app.
- **Your layout:** hide the sidebar, and make the chat narrow, medium, wide or full width.
- **Light:** the app itself uses about 20 MB of RAM when idle, so the rest is free for the model.

## Screenshots

<!-- Save the pictures in docs/, then replace each line in italics with the line below it. -->

*Picture to come: a chat with a code block*
<!-- ![A chat in Code mode with a code block](docs/chat.png) -->

*Picture to come: the start page*
<!-- ![The start page with the sidebar and a greeting](docs/start.png) -->

*Picture to come: the Models screen*
<!-- ![The Models screen with recommended models](docs/models.png) -->

## Requirements

- **Linux** on a 64-bit Intel or AMD computer. The ready-made download needs a system from 2022 or later, such as Ubuntu 22.04.
- **Ollama.** Install it with:

  ```bash
  curl -fsSL https://ollama.com/install.sh | sh
  ```

- **RAM for the model.** Small models work with 8 GB. The Models screen shows what fits.
- **Rust 1.88 or newer**, only if you build the app from source.

On an X11 desktop, the app also needs `libxkbcommon-x11`. Most desktops already have it. On Ubuntu or Debian you can install it with `sudo apt install libxkbcommon-x11-0`.

## Install

### From a download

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

You can delete the download afterwards. To update later, do the same with the new version.

### From source

You need [Rust](https://rustup.rs), Git and a C compiler. On Ubuntu or Debian:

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

### What the install script does

It copies these files into your home folder and never needs `sudo`:

| File | Where it goes |
|---|---|
| The app | `~/.local/bin/pista-local-ai` |
| The entry for "Show Apps" | `~/.local/share/applications/pista-local-ai.desktop` |
| The icons | `~/.local/share/icons/hicolor/` |

## Uninstall

Run this in the folder of the download or the source code:

```bash
./uninstall.sh
```

It removes the app, its entry and its icons. Your chats, Ollama and your models are kept, and the script shows the command to delete the chats too.

## Usage

**Get a model.** Open **Models** in the sidebar, pick Chat, Code or Education, and click a version to install it. *Recommended* models leave at least 3 GB of RAM for other apps. `q4_K_M` is the best choice for most laptops. `q5_K_M` and `q8_0` are a little more exact, but bigger and slower.

**Chat.** Write a message and press Enter. The model, mode and tone are below the input. When you pick a mode, the app suggests installed models that suit it.

**Settings.** Click the gear next to your name to set your name, tone, default mode, chat width and waiting time.

| Key | What it does |
|---|---|
| Enter | Send the message |
| Shift + Enter | New line |
| Ctrl + N | New chat |
| Ctrl + B | Hide or show the sidebar |
| Escape | Close a menu or dialog |

**Your data** is stored as JSON files in `~/.local/share/pista-local-ai/`. Copy this folder to back up your chats. If you used the app when it was called Local Chat, your chats and settings move over on the first start.

**Good to know**

- The model remembers about 4,000 tokens of a chat (roughly 3,000 words), which keeps RAM use low. In longer chats it forgets the oldest messages, but you can still read them.
- The RAM numbers on the Models screen are estimates.
- Text in messages can't be selected with the mouse yet. Use the copy buttons.
- If models that you installed earlier don't show up, they may belong to Ollama's system service. Close the app, run `sudo systemctl enable --now ollama`, and open the app again.

## Roadmap

- **Version 2:** Windows support.

## Contributing

Bug reports, ideas and pull requests are welcome. For a bug, please [open an issue](https://github.com/RED-MLab/pista-local-ai/issues) with your Linux version, your Ollama version and what you did.

Before you send a pull request, please run:

```bash
cargo fmt
```

```bash
cargo clippy --all-targets
```

```bash
cargo test
```

The code is in `src/`, and each file starts with a line that says what it does. To add a model to the Models screen, edit [`assets/models.json`](assets/models.json). `download_gb` is the size from the model's page on ollama.com.

## License

Pista Local AI is released under the [MIT License](LICENSE).

It includes the fonts [Inter](https://rsms.me/inter/) and [JetBrains Mono](https://www.jetbrains.com/lp/mono/) and icons from [Lucide](https://lucide.dev). Their licenses are in [`assets/fonts/`](assets/fonts).
