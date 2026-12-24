#!/usr/bin/env bash
# Removes what install.sh added. Your chats and your models are kept.
set -euo pipefail

apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"

rm -f "$HOME/.local/bin/local-chat" \
    "$apps/local-chat.desktop" \
    "$icons/256x256/apps/local-chat.png" \
    "$icons/512x512/apps/local-chat.png" \
    "$icons/scalable/apps/local-chat.svg"

if [ -d "$icons" ]; then
    touch "$icons"
    if [ -f "$icons/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
        gtk-update-icon-cache -qtf "$icons" || true
    fi
fi
if [ -d "$apps" ] && command -v update-desktop-database >/dev/null; then
    update-desktop-database -q "$apps" || true
fi

echo "Local Chat was removed."
if [ -d "$HOME/.local/share/local-chat" ]; then
    echo "Your chats are still in ~/.local/share/local-chat. To delete them too:"
    echo "  rm -r ~/.local/share/local-chat"
fi
echo "Ollama and your models were not changed."
