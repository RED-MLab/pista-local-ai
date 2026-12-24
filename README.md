# Pista Local AI

A light, native Linux desktop app for chatting with AI models that run on your own computer through [Ollama](https://ollama.com). It is written in Rust with [Iced](https://iced.rs). There is no browser and no web view, and your chats never leave your computer.

![A chat in Code mode with a Python code block and an orange outline around the input](docs/chat.png)

*A chat in Code mode. Your messages are in grey bubbles on the right, replies are plain text on the left, and code has its own box with a copy button. The model, mode and tone are below the input.*

## What it does

- **Chat:** replies appear word by word, with a Stop button. Tokens per second are shown at the end.
- **Opens like any app:** it has an icon in "Show Apps" and starts Ollama by itself.
- **Models page:** see what fits in your RAM, install models with one click and delete them again.
- **Groups:** keep related chats together, for example all study chats in "Study". Chats can be renamed, deleted and moved.
- **Modes:** *Normal* is a general assistant, *Code* gives working code with short explanations, and *Education* teaches step by step. The app suggests models that suit the mode.
- **Tone:** pick one (friendly, formal, concise…) or write your own. A chat keeps its tone from start to end.
- **Your layout:** hide the sidebar, and choose how wide the chat is (Narrow, Medium, Wide or Full) in the settings. Both are remembered.
- **Your name:** set it in the settings. The app greets you by name and the model uses it.
- **Clear errors:** the app tells you what to do when Ollama is missing or has stopped, when there is not enough RAM, when a model file is missing or damaged, when a download fails, or when a reply takes too long.
- **Light:** about 20 MB of RAM when idle, so the rest is free for the model. The old model leaves the RAM before a new one is loaded, and closing the app frees the RAM too.

## What it looks like

![The start page with a greeting, the sidebar with two groups, and the input at the bottom](docs/welcome.png)

*A new chat. The sidebar has the groups Study and Projects, and the app greets you by name.*

![The Models page with a running download, installed models and recommended code models](docs/models.png)

*The Models page on a laptop with 8 GB of RAM. One model is downloading, two are installed, and the list below shows the download size and the RAM for each version.*

## 1. Install Ollama

```bash
curl -fsSL https://ollama.com/install.sh | sh
```

You don't have to start Ollama yourself. If it isn't running when you open Pista Local AI, the app starts it in the background and stops it again when you close the app. If Ollama was already running, the app leaves it alone.

## 2. Install the app

You need Rust 1.88 or newer and a C compiler. On Ubuntu or Debian:

```bash
sudo apt install build-essential curl git gh libxkbcommon-x11-0
```

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Get the code (this repository is private, so sign in first with `gh auth login`):

```bash
gh repo clone RED-MLab/pista-local-ai
```

```bash
cd pista-local-ai
```

Install it:

```bash
./install.sh
```

Now open **Show Apps**, search for **Pista Local AI** and click it. No terminal is needed any more. If it isn't there yet, log out and in again.

### What the scripts do

`install.sh` builds the app and copies these files into your home folder. It never needs `sudo`. Run it again after every update.

| File | Where it goes |
|---|---|
| The app | `~/.local/bin/pista-local-ai` |
| The entry for "Show Apps" | `~/.local/share/applications/pista-local-ai.desktop` |
| The icon (256, 512 and SVG) | `~/.local/share/icons/hicolor/` |

`uninstall.sh` removes exactly those files. It keeps your chats, Ollama and your models, and tells you how to delete the chats if you want that too:

```bash
./uninstall.sh
```

### Update to a newer version

```bash
git pull
```

```bash
./install.sh
```

### Run it without installing

```bash
cargo run --release
```

## 3. Get your first model

Open the app and click **Models** in the sidebar. It shows how much RAM your computer has and which models fit:

- Models are grouped into **Chat**, **Code** and **Education**.
- **Recommended** models fit in your RAM and leave at least 3 GB for other apps. **Not recommended** ones are too big, and the app says why.
- Each model comes in sizes (3B means three billion parameters) and versions. `q4_K_M` is the best choice for most laptops. `q5_K_M` and `q8_0` are a little more exact, but bigger and slower.

Click a version to install it. You can keep chatting while it downloads, or cancel it. Installed models are listed on the same page with a delete button.

When you pick a mode in a chat, the app suggests installed models that suit it, or shows a link to get one.

### Change the list of models

The list is in [`assets/models.json`](assets/models.json). `download_gb` is the size from the model's page on ollama.com, and the app works out the RAM from it. Run `./install.sh` after a change. `cargo test` checks that the numbers make sense.

## Keys

| Key | What it does |
|---|---|
| Enter | Send the message |
| Shift + Enter | New line |
| Ctrl + N | New chat |
| Ctrl + B | Hide or show the sidebar |
| Escape | Close a menu or dialog |

## Where things are saved

Everything is stored as JSON in `~/.local/share/pista-local-ai/`:

```
settings.json      your name, model, default mode, tones and layout
groups.json        the groups
chats/<id>.json    one file for each chat
ollama.log         what Ollama printed, when the app started it
```

To back up your chats, copy this folder.

## How the code is organised

```
src/
  main.rs        opens the window
  app.rs         the state of the app and what changes it
  chat.rs        sending, receiving and switching models
  catalog.rs     the list of models and what fits in the RAM
  downloads.rs   installing and deleting models
  ollama.rs      talks to Ollama's REST API, explains errors
  server.rs      starts and stops Ollama
  prompt.rs      modes, tones and the system prompt
  store.rs       saves and loads the JSON files
  theme.rs       colours, fonts and styles
  view/          sidebar, chat page, Models page and dialogs
assets/models.json   the models to choose from
  widget/        smooth scrolling and pop-up menus
tests/ollama.rs  tests against a fake server that misbehaves on purpose
```

Run the checks with:

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

## Good to know

- The model remembers about 4,000 tokens of a chat (roughly 3,000 words). This keeps RAM use low. In longer chats it forgets the oldest messages, but you can still read them.
- Code blocks don't have coloured syntax, and text in messages can't be selected with the mouse. Use the copy buttons.
- If you installed models before and the Models page doesn't show them, they may belong to Ollama's system service, which has its own folder. Close the app, run `sudo systemctl enable --now ollama`, and open the app again.
- The RAM numbers are estimates: the size of the model, 5% extra and 0.6 GB for the conversation.

## Credits

Fonts: [Inter](https://rsms.me/inter/), [JetBrains Mono](https://www.jetbrains.com/lp/mono/) and icons from [Lucide](https://lucide.dev). Their licences are in `assets/fonts/`.
