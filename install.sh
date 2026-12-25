#!/usr/bin/env bash
# Adds Pista Local AI to "Show Apps". Only touches your home folder, so no sudo.
#
# In a release download, the finished program is next to this script and is just copied.
# In the source code, it is built first, which needs Rust.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

# A Mac gets a real app instead of the files below.
if [ "$(uname)" = Darwin ]; then
    exec scripts/package-macos.sh --install
fi

if [ "$(id -u)" = 0 ] && [ -n "${SUDO_USER:-}" ]; then
    echo "Please run this without sudo. It installs into your own home folder." >&2
    exit 1
fi

bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"

if [ -f pista-local-ai ]; then
    program=pista-local-ai
else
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

    echo "Building Pista Local AI. The first time takes a few minutes…"
    cargo build --release --locked
    program="${CARGO_TARGET_DIR:-target}/release/pista-local-ai"
fi

# The app draws everything itself, but it needs a few libraries that open windows and read keys.
# Nearly every desktop has them.
known="$( (ldconfig -p 2>/dev/null || /sbin/ldconfig -p 2>/dev/null) || true)"
if [ -n "$known" ]; then
    missing=()
    # For each library: its file, and its package for apt, dnf, pacman and zypper.
    while read -r file apt dnf pacman zypper; do
        case "$known" in *"$file"*) continue ;; esac
        if command -v apt-get >/dev/null; then
            get="sudo apt-get install -y" missing+=("$apt")
        elif command -v dnf >/dev/null; then
            get="sudo dnf install -y" missing+=("$dnf")
        elif command -v pacman >/dev/null; then
            get="sudo pacman -S --needed" missing+=("$pacman")
        elif command -v zypper >/dev/null; then
            get="sudo zypper install -y" missing+=("$zypper")
        else
            get="" missing+=("$file")
        fi
    done <<'LIST'
libxkbcommon.so.0 libxkbcommon0 libxkbcommon libxkbcommon libxkbcommon0
libxkbcommon-x11.so.0 libxkbcommon-x11-0 libxkbcommon-x11 libxkbcommon-x11 libxkbcommon-x11-0
libX11-xcb.so.1 libx11-xcb1 libX11-xcb libx11 libX11-xcb1
libXcursor.so.1 libxcursor1 libXcursor libxcursor libXcursor1
libXi.so.6 libxi6 libXi libxi libXi6
LIST
    if [ "${#missing[@]}" -gt 0 ]; then
        echo "The app needs these small packages: ${missing[*]}"
        answer=n
        if [ -n "$get" ] && [ -t 0 ]; then
            read -r -p "Install them now? This asks for your password. [Y/n] " answer
        fi
        case "$answer" in
            "" | y | Y | yes)
                # shellcheck disable=SC2086
                $get "${missing[@]}" || echo "That did not work. Please install them yourself." >&2
                ;;
            *) echo "Please install them before you open the app${get:+: $get ${missing[*]}}" ;;
        esac
    fi
fi

echo "Installing…"
# The app was called Local Chat before. Its entry would open the old version.
rm -f "$bin/local-chat" "$apps/local-chat.desktop" \
    "$icons"/{256x256,512x512}/apps/local-chat.png "$icons/scalable/apps/local-chat.svg"
install -Dm755 "$program" "$bin/pista-local-ai"
install -Dm644 assets/icons/pista-local-ai-256.png "$icons/256x256/apps/pista-local-ai.png"
install -Dm644 assets/icons/pista-local-ai-512.png "$icons/512x512/apps/pista-local-ai.png"
install -Dm644 assets/icons/pista-local-ai.svg "$icons/scalable/apps/pista-local-ai.svg"

# The full path works even when ~/.local/bin is not in the desktop's PATH.
mkdir -p "$apps"
while IFS= read -r line; do
    if [ "$line" = "Exec=pista-local-ai" ]; then
        line="Exec=\"$bin/pista-local-ai\""
    fi
    printf '%s\n' "$line"
done < assets/pista-local-ai.desktop > "$apps/pista-local-ai.desktop"

# Tell the desktop that something is new. It also works without these tools, just later.
touch "$icons"
if [ -f "$icons/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -qtf "$icons" || true
fi
if command -v update-desktop-database >/dev/null; then
    update-desktop-database -q "$apps" || true
fi

echo
echo "Done. Open \"Show Apps\" and search for Pista Local AI."
echo "If it is not there yet, log out and in again."
if ! command -v ollama >/dev/null; then
    echo
    echo "Ollama is not installed yet. The app needs it to run models, and can install it for you:"
    echo "open the app and click \"Install\"."
fi
