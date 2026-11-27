#!/usr/bin/env bash
set -euo pipefail

systemctl --user disable --now loq-rgb.service 2>/dev/null || true
rm -f "$HOME/.config/systemd/user/loq-rgb.service"
rm -f "$HOME/.config/systemd/user/loq-rgb-sync.service"
rm -f "$HOME/.local/share/applications/loq-rgb.desktop"
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/loq-rgb.svg"
for size in 128 256 512; do
    rm -f "$HOME/.local/share/icons/hicolor/${size}x${size}/apps/loq-rgb.png"
done
systemctl --user daemon-reload
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" || true
fi
sudo rm -f /etc/udev/rules.d/72-loq-rgb.rules /etc/udev/rules.d/99-loq-rgb.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
rm -f "$HOME/.local/bin/loq-rgb"
sudo rm -f /usr/local/bin/loq-rgb

printf 'Removed LOQ RGB Control. User configuration was left in place.\n'
