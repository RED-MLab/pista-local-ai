#!/usr/bin/env bash
# Builds the downloads for a release on a Mac, one for each kind of processor:
#   dist/pista-local-ai-<version>-macos-arm64.dmg    Apple chips (M1 and newer)
#   dist/pista-local-ai-<version>-macos-x86_64.dmg   Intel
# Used by .github/workflows/release.yml, and it can be run by hand too.
#
#   scripts/package-macos.sh                 makes both downloads
#   scripts/package-macos.sh <tag> arm64     makes one, and checks the tag unless it is ""
#   scripts/package-macos.sh --install       builds only for this Mac and installs the app
set -euo pipefail
cd "$(dirname "$0")/.."

version="v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
target="${CARGO_TARGET_DIR:-target}"
# Ollama needs macOS 14 too.
MACOSX_DEPLOYMENT_TARGET="$(plutil -extract LSMinimumSystemVersion raw assets/Info.plist)"
export MACOSX_DEPLOYMENT_TARGET

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Puts a finished program into an app: make_app <program> <folder>
make_app() {
    local inside="$2/Pista Local AI.app/Contents" icons="$work/pista-local-ai.iconset" size
    mkdir -p "$inside/MacOS" "$inside/Resources/licenses" "$icons"
    cp "$1" "$inside/MacOS/pista-local-ai"
    sed "s/VERSION/${version#v}/" assets/Info.plist > "$inside/Info.plist"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" assets/icons/pista-local-ai-512.png \
            --out "$icons/icon_${size}x$size.png" >/dev/null
    done
    iconutil -c icns "$icons" -o "$inside/Resources/pista-local-ai.icns"
    cp LICENSE assets/fonts/LICENSE-*.txt "$inside/Resources/licenses/"
    # Macs with an Apple chip only open signed apps. This signature has no certificate, so macOS
    # still warns about downloads.
    codesign --force --sign - "$2/Pista Local AI.app"
    codesign --verify --strict "$2/Pista Local AI.app"
}

if [ "${1:-}" = "--install" ]; then
    cargo build --release --locked
    make_app "$target/release/pista-local-ai" "$work"
    place=/Applications
    if [ ! -w "$place" ]; then
        place="$HOME/Applications"
        mkdir -p "$place"
    fi
    rm -rf "$place/Pista Local AI.app"
    mv "$work/Pista Local AI.app" "$place/"
    echo "Done. Pista Local AI is in $place."
    exit 0
fi

if [ -n "${1:-}" ] && [ "$1" != "$version" ]; then
    echo "The tag is $1, but Cargo.toml says $version. Change one of them first." >&2
    exit 1
fi

mkdir -p dist
for processor in ${2:-arm64 x86_64}; do
    rust="${processor/arm64/aarch64}-apple-darwin"
    cargo build --release --locked --target "$rust"

    folder="$work/$processor"
    mkdir "$folder"
    make_app "$target/$rust/release/pista-local-ai" "$folder"
    # People drag the app onto this link to install it.
    ln -s /Applications "$folder/Applications"

    name="pista-local-ai-$version-macos-$processor.dmg"
    hdiutil create -quiet -ov -volname "Pista Local AI" -fs HFS+ -format UDZO \
        -srcfolder "$folder" "dist/$name"
    (cd dist && shasum -a 256 "$name" > "$name.sha256")
    echo "Made dist/$name"
done
