#!/usr/bin/env bash
# Removes what install.sh added. Your chats and your models are kept.
set -euo pipefail

if [ "$(uname)" = Darwin ]; then
    rm -rf "/Applications/Pista Local AI.app" "$HOME/Applications/Pista Local AI.app"
    echo "Pista Local AI was removed. Ollama and your models were not changed."
    if [ -d "$HOME/Library/Application Support/pista-local-ai" ]; then
        echo "Your chats are still there. To delete them too:"
        echo "  rm -r ~/Library/Application\\ Support/pista-local-ai"
    fi
    exit 0
fi

data="$HOME/.local/share"
apps="$data/applications"
icons="$data/icons/hicolor"

# The app was called local-chat before, so its files go too.
for name in pista-local-ai local-chat; do
    rm -f "$HOME/.local/bin/$name" \
        "$apps/$name.desktop" \
        "$icons/256x256/apps/$name.png" \
        "$icons/512x512/apps/$name.png" \
        "$icons/scalable/apps/$name.svg"
done

if [ -d "$icons" ]; then
    touch "$icons"
    if [ -f "$icons/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
        gtk-update-icon-cache -qtf "$icons" || true
    fi
fi
if [ -d "$apps" ] && command -v update-desktop-database >/dev/null; then
    update-desktop-database -q "$apps" || true
fi

echo "Pista Local AI was removed."
for name in pista-local-ai local-chat; do
    if [ -d "$data/$name" ]; then
        echo "Your chats are still in ~/.local/share/$name. To delete them too:"
        echo "  rm -r ~/.local/share/$name"
    fi
done
echo "Ollama and your models were not changed."
