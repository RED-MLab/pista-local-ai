#!/usr/bin/env bash
# Builds the download for a release: dist/pista-local-ai-<version>-linux-x86_64.tar.gz
# Used by .github/workflows/release.yml, and it can be run by hand too.
set -euo pipefail
cd "$(dirname "$0")/.."

version="v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
if [ -n "${1:-}" ] && [ "$1" != "$version" ]; then
    echo "The tag is $1, but Cargo.toml says $version. Change one of them first." >&2
    exit 1
fi

# The part of the changelog about this version becomes the text of the release.
notes="$(awk -v title="## $version" '$0 == title { on = 1; next } /^## / { on = 0 } on' CHANGELOG.md)"
if [ -z "${notes//[[:space:]]/}" ]; then
    echo "CHANGELOG.md has no part called \"## $version\"." >&2
    exit 1
fi

cargo build --release --locked
target="${CARGO_TARGET_DIR:-target}"

name="pista-local-ai-$version-linux-x86_64"
rm -rf dist
mkdir -p "dist/$name/assets/licenses"
install -m755 "$target/release/pista-local-ai" install.sh uninstall.sh "dist/$name/"
install -m644 LICENSE README.md CHANGELOG.md "dist/$name/"
cp -r assets/pista-local-ai.desktop assets/icons "dist/$name/assets/"
cp assets/fonts/LICENSE-*.txt "dist/$name/assets/licenses/"
tar -czf "dist/$name.tar.gz" -C dist --owner=0 --group=0 "$name"
rm -r "dist/$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
printf '%s\n' "$notes" > dist/notes.md

echo "Made dist/$name.tar.gz"
