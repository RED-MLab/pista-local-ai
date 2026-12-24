#!/usr/bin/env bash
# Builds Local Chat and adds it to "Show Apps". Only touches your home folder, so no sudo.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

if [ "$(id -u)" = 0 ] && [ -n "${SUDO_USER:-}" ]; then
    echo "Please run this without sudo. It installs into your own home folder." >&2
    exit 1
fi

# Rust may be installed but not yet known to this terminal.
if ! command -v cargo >/dev/null && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck source=/dev/null
    . "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null; then
    echo "Rust is not installed. Install it with this command, then run ./install.sh again:" >&2
    echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
    exit 1
fi
if ! command -v cc >/dev/null; then
    echo "A C compiler is missing. Install it, then run ./install.sh again:" >&2
    echo "  sudo apt install build-essential" >&2
    exit 1
fi

bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"

echo "Building Local Chat. The first time takes a few minutes…"
cargo build --release --locked
target="${CARGO_TARGET_DIR:-target}"

echo "Installing…"
install -Dm755 "$target/release/local-chat" "$bin/local-chat"
install -Dm644 assets/icons/local-chat-256.png "$icons/256x256/apps/local-chat.png"
install -Dm644 assets/icons/local-chat-512.png "$icons/512x512/apps/local-chat.png"
install -Dm644 assets/icons/local-chat.svg "$icons/scalable/apps/local-chat.svg"

# The full path works even when ~/.local/bin is not in the desktop's PATH.
mkdir -p "$apps"
while IFS= read -r line; do
    if [ "$line" = "Exec=local-chat" ]; then
        line="Exec=\"$bin/local-chat\""
    fi
    printf '%s\n' "$line"
done < assets/local-chat.desktop > "$apps/local-chat.desktop"

# Tell the desktop that something is new. It also works without these tools, just later.
touch "$icons"
if [ -f "$icons/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -qtf "$icons" || true
fi
if command -v update-desktop-database >/dev/null; then
    update-desktop-database -q "$apps" || true
fi

echo
echo "Done. Open \"Show Apps\" and search for Local Chat."
echo "If it is not there yet, log out and in again."
if ! command -v ollama >/dev/null; then
    echo
    echo "Ollama is not installed yet. The app needs it to run models:"
    echo "  curl -fsSL https://ollama.com/install.sh | sh"
fi
