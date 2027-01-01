#!/usr/bin/env bash
# Construit l'archive de l'application : cygnus-loader-<version>.tar.gz + latest.
# Contenu : binaire Tauri compilé, interface web (dist/), icônes, lanceur
# install.sh, version, licence et changelogs. Jamais la documentation ni les captures.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(tr -d '[:space:]' < "$ROOT/app/version.txt")"
OUT="${1:-$ROOT/dist}"
SLUG="cygnus-loader"
BIN="${CYGNUS_BINARY:-$ROOT/target/release/$SLUG}"

if [ ! -x "$BIN" ]; then
    echo "Binaire introuvable : $BIN" >&2
    echo "Lance d'abord : npm run build && cargo build --release -p $SLUG" >&2
    exit 1
fi
if [ ! -d "$ROOT/dist" ]; then
    echo "Interface web introuvable : $ROOT/dist" >&2
    echo "Lance d'abord : npm run build" >&2
    exit 1
fi

STAGE_ROOT="$(mktemp -d)"
STAGE="$STAGE_ROOT/$SLUG-$VERSION"
mkdir -p "$OUT" "$STAGE/dist" "$STAGE/icons"

install -m 0755 "$BIN" "$STAGE/$SLUG"
cp -a "$ROOT/dist/." "$STAGE/dist/"
rm -f "$STAGE/dist/"*.tar.gz "$STAGE/dist/"*.rpm "$STAGE/dist/SHA256SUMS" 2>/dev/null || true
if [ -d "$ROOT/app/icons" ]; then
    cp -a "$ROOT/app/icons/." "$STAGE/icons/"
fi
install -m 0644 "$ROOT/app/version.txt" "$STAGE/version.txt"
install -m 0644 "$ROOT/app/$SLUG.desktop" "$STAGE/$SLUG.desktop"
install -m 0755 "$ROOT/install.sh" "$STAGE/install.sh"
for name in CHANGELOG.md CHANGELOG_en.md LICENSE; do
    if [ -f "$ROOT/$name" ]; then
        install -m 0644 "$ROOT/$name" "$STAGE/$name"
    fi
done

ARCHIVE="$OUT/$SLUG-$VERSION.tar.gz"
tar -C "$STAGE_ROOT" -czf "$ARCHIVE" "$SLUG-$VERSION"
cp "$ARCHIVE" "$OUT/$SLUG-latest.tar.gz"
rm -rf "$STAGE_ROOT"
echo "Archive : $ARCHIVE"
