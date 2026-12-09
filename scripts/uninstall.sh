#!/usr/bin/env bash
set -euo pipefail

rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/loq-rgb-restore.desktop"
systemctl --user stop loq-rgb.service loq-rgb-sync.service 2>/dev/null || true
systemctl --user disable loq-rgb.service loq-rgb-sync.service 2>/dev/null || true
config_directory="${XDG_CONFIG_HOME:-$HOME/.config}/loq-rgb"
if [ -d "$config_directory" ]; then
    stop_request=$(mktemp "$config_directory/.sync-stop.XXXXXX")
    mv -f -- "$stop_request" "$config_directory/sync.stop"
fi
sync_lock="${XDG_RUNTIME_DIR:-$config_directory}/loq-rgb-sync.lock"
if [ -f "$sync_lock" ]; then
    if ! flock --exclusive --timeout 5 "$sync_lock" true; then
        printf '%s\n' 'The background listener did not stop. Log out and retry uninstalling.' >&2
        exit 1
    fi
fi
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
