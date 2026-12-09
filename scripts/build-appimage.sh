#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
ARCH="$(uname -m)"
APPDIR="$ROOT/target/appimage/AppDir"
OUT="$ROOT/dist/loq-rgb-$VERSION-$ARCH.AppImage"
TOOL="${APPIMAGETOOL:-appimagetool}"

cargo build --release --locked --manifest-path "$ROOT/Cargo.toml"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/share/applications"
mkdir -p "$APPDIR/usr/share/icons/hicolor/128x128/apps"
mkdir -p "$APPDIR/usr/share/icons/hicolor/256x256/apps"
mkdir -p "$APPDIR/usr/share/icons/hicolor/512x512/apps"
mkdir -p "$APPDIR/usr/share/loq-rgb"

install -Dm755 "$ROOT/target/release/loq-rgb" "$APPDIR/usr/bin/loq-rgb"
install -Dm644 "$ROOT/packaging/loq-rgb.desktop" "$APPDIR/usr/share/applications/loq-rgb.desktop"
printf 'X-AppImage-Version=%s\n' "$VERSION" >> "$APPDIR/usr/share/applications/loq-rgb.desktop"
install -Dm644 "$ROOT/assets/loq-rgb-128.png" "$APPDIR/usr/share/icons/hicolor/128x128/apps/loq-rgb.png"
install -Dm644 "$ROOT/assets/loq-rgb-256.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/loq-rgb.png"
install -Dm644 "$ROOT/assets/loq-rgb-512.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/loq-rgb.png"
install -Dm644 "$ROOT/packaging/72-loq-rgb.rules" "$APPDIR/usr/share/loq-rgb/72-loq-rgb.rules"
install -Dm755 "$ROOT/packaging/AppRun" "$APPDIR/AppRun"

cp "$APPDIR/usr/share/applications/loq-rgb.desktop" "$APPDIR/loq-rgb.desktop"
cp "$ROOT/assets/loq-rgb-512.png" "$APPDIR/loq-rgb.png"
cp "$ROOT/assets/loq-rgb-512.png" "$APPDIR/.DirIcon"

mkdir -p "$ROOT/dist"
ARCH="$ARCH" "$TOOL" --no-appstream "$APPDIR" "$OUT"
(cd "$ROOT/dist" && sha256sum "${OUT##*/}" > "${OUT##*/}.sha256")

printf '%s\n' "$OUT"
