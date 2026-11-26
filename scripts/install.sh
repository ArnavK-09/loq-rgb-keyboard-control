#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cargo build --release --locked --manifest-path "$ROOT/Cargo.toml"

install -Dm755 "$ROOT/target/release/loq-rgb" "$HOME/.local/bin/loq-rgb"
sudo rm -f /etc/udev/rules.d/99-loq-rgb.rules
sudo install -Dm644 "$ROOT/packaging/72-loq-rgb.rules" /etc/udev/rules.d/72-loq-rgb.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw

install -Dm644 "$ROOT/packaging/loq-rgb.service" "$HOME/.config/systemd/user/loq-rgb.service"
install -Dm644 "$ROOT/packaging/loq-rgb-sync.service" "$HOME/.config/systemd/user/loq-rgb-sync.service"
install -Dm644 "$ROOT/packaging/loq-rgb.desktop" "$HOME/.local/share/applications/loq-rgb.desktop"
install -Dm644 "$ROOT/assets/loq-rgb.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/loq-rgb.svg"

systemctl --user daemon-reload
systemctl --user enable loq-rgb.service
systemctl --user start loq-rgb.service || true
systemctl --user enable loq-rgb-sync.service
systemctl --user restart loq-rgb-sync.service || true

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications"
fi

printf 'Installed LOQ RGB Control.\n'
printf 'Launch with: loq-rgb gui\n'
printf 'Verify hardware access with: loq-rgb status\n'
