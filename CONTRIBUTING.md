# Contributing

Thank you for helping! You don't need to be a programmer: a clear bug report or a good idea helps too.

## Report a problem or an idea

[Open an issue](https://github.com/RED-MLab/pista-local-ai/issues/new/choose) and fill in the form. Please look first whether somebody has written about it already.

## Change the code

You need [Rust](https://rustup.rs) 1.88 or newer, Git and a C compiler. Ollama is only needed to chat, not for the tests.

1. Fork the repository and make a branch.
2. Start the app with `cargo run --release`.
3. Make your change. For something big, please open an issue first, so that we can talk about it.
4. Run the same checks as GitHub:

   ```bash
   cargo fmt
   ```

   ```bash
   cargo clippy --all-targets
   ```

   ```bash
   cargo test
   ```

5. Open a pull request and say what changes for people who use the app.

The code is in `src/`, and each file starts with a line that says what it does. Everything that is different on Windows, Linux and macOS is in `src/system.rs`.

## Add a model

1. Add it to [`assets/models.json`](assets/models.json).
2. Run `scripts/check_models.py`, which compares every name and size with Ollama's library.

## Change the pista

- Its moods are in `src/buddy/mood.rs`, and `src/buddy/draw.rs` draws it. `cargo run --example buddy -- <folder>` saves a picture of every mood.
- The workers next to the send button are in `src/buddy/worker.rs`, and `cargo run --example worker -- <folder>` saves their pictures.
- Its lines are in [`assets/buddy/lines.json`](assets/buddy/lines.json). `scripts/voice.py` records them again.

## Add a theme

Themes and backgrounds are in `src/look.rs`. A test checks that the text of every theme can be read.

## Style

- Simple words in the app, so that beginners understand them.
- Without other settings, the app is black, and orange is only used for thin lines. Use the colours in `src/theme.rs`, so that every theme works.
- No browser engine and few new libraries, so that the app stays light.

## For maintainers: make a release

1. Set the new version in `Cargo.toml`, run `cargo build`, and add a part for it to `CHANGELOG.md`.
2. Commit and push.
3. Push a tag with the same version, such as `v0.20.0`. GitHub builds and tests all systems and puts the downloads on the Releases page.
