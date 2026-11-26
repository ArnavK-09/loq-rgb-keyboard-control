#!/usr/bin/env bash
set -euo pipefail

systemctl --user disable --now loq-rgb.service 2>/dev/null || true
systemctl --user disable --now loq-rgb-sync.service 2>/dev/null || true
rm -f "$HOME/.config/systemd/user/loq-rgb.service"
rm -f "$HOME/.config/systemd/user/loq-rgb-sync.service"
rm -f "$HOME/.local/share/applications/loq-rgb.desktop"
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/loq-rgb.svg"
systemctl --user daemon-reload
sudo rm -f /etc/udev/rules.d/72-loq-rgb.rules /etc/udev/rules.d/99-loq-rgb.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
rm -f "$HOME/.local/bin/loq-rgb"
sudo rm -f /usr/local/bin/loq-rgb

printf 'Removed LOQ RGB Control. User configuration was left in place.\n'
