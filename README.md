<p align="center"><img src="assets/loq-rgb.svg" width="112" alt="LOQ RGB Control icon"></p>

# LOQ RGB Control

**Version 0.0.1 · [ArnavK-09](https://github.com/ArnavK-09) · [Repository](https://github.com/ArnavK-09/loq-rgb-keyboard-control)**

A Linux control panel for the four-zone RGB keyboard on Lenovo LOQ laptops. The app is GUI-only: launch it from the application menu or run `loq-rgb` with no arguments. There is no user-facing CLI.

The inspected target is a Lenovo LOQ 15IRX9 (83DV) whose RGB controller enumerates as `048d:c993`, ITE Device(8295). It uses the Lenovo four-zone `0xCC 0x16` HID feature-report protocol. The application also recognizes the other published four-zone Lenovo PIDs from the same protocol family.

The UI is built with GPUI Kit 0.11. The hardware layer is a dependency-free hidraw implementation using Linux `HIDIOCSFEATURE` / `HIDIOCGFEATURE` ioctls.

## Features

- Four independently editable zones, with a live full-keyboard layout.
- Four editable profiles plus Off.
- Two hardware brightness levels (the controller does not expose more).
- Static, breathing, wave-left, wave-right, and hue-cycle firmware effects.
- Automatic save of the current lighting state to XDG config.
- Login restoration through a one-shot systemd user service.
- Graceful handling of missing devices, missing udev permissions, and malformed controller responses.
- Dark-only minimal UI with a flat keyboard grid, animated zone transitions, a responsive color picker, and two explicit brightness buttons.

## Quick start

1. Install the system packages for the distribution and confirm Rust 1.92+ is available.
2. Run `./scripts/install.sh` from the project root to build, install the udev rule, install the one-shot login service, and add the desktop entry.
3. Log out and back in if the active-session ACL is not applied yet.
4. Open **LOQ RGB Control** from the application menu.

The detailed manual steps and troubleshooting are below.

## Project layout

```text
src/
  main.rs                 entry point; optional login restore through an environment flag
  app.rs                  GPUI root view and application orchestration
  theme.rs                dark palette
  controller.rs           UI-facing controller boundary
  paths.rs                XDG config paths
  hotkey_lock.rs          prevents two GUI instances from both listening
  hardware/
    mod.rs
    descriptor.rs         HID report-descriptor parsing
    products.rs           vendor ID and supported PID table
    error.rs              user-facing hardware errors
    discovery.rs          sysfs hidraw discovery
    ite8295.rs            hidraw open/ioctl implementation
    protocol.rs           33-byte report construction
  lighting/
    state.rs              colors, effects, brightness, state validation
  config.rs               four profiles and atomic JSON persistence
  hotkey/
    mod.rs                shared event type
    linux.rs              ACPI netlink listener for light-profile events
  ui/
    keyboard.rs           abstract four-zone keyboard visualization
```

The UI only talks to `LightingController`. It never opens `/dev/hidraw*` or builds a hardware report.

## Requirements

- Linux with a graphical Wayland or X11 session.
- Rust 1.92 or newer.
- A working Vulkan or OpenGL driver.
- A supported Lenovo four-zone RGB keyboard.

### Arch Linux / CachyOS packages

```bash
sudo pacman -S --needed base-devel clang pkg-config rust wayland libxkbcommon libxcb fontconfig freetype2 vulkan-icd-loader vulkan-validation-layers
```

Install the matching Vulkan driver for the machine, for example `nvidia-utils`, `vulkan-radeon`, or `vulkan-intel`.

### Debian / Ubuntu packages

```bash
sudo apt update
sudo apt install -y build-essential clang pkg-config libfontconfig-dev libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-dev libx11-xcb-dev libssl-dev libzstd-dev \
  libasound2-dev libwebkit2gtk-4.1-dev libvulkan1 mesa-vulkan-drivers
```

## Build

```bash
cargo build --release --locked
```

The binary is `target/release/loq-rgb`.

## Hardware access

The controller is a hidraw device. The installed rule grants the active desktop session read/write access through `uaccess`, without adding the user to the broad `input` group.

```bash
sudo rm -f /etc/udev/rules.d/99-loq-rgb.rules
sudo install -Dm644 packaging/72-loq-rgb.rules /etc/udev/rules.d/72-loq-rgb.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

The `72-` prefix is intentional: `uaccess` is processed by `73-seat-late.rules`, so the tag must be added before that file runs. A rule named `99-...` receives the tag too late and gets no ACL.

Log out and back in if the ACL is not applied immediately. The rule uses the active-session `uaccess` ACL; a group-based `GROUP="input", MODE="0660"` rule also works but grants broader access to input devices.

The app header shows the detected device, its `048d:c993` style ID, and the connection state. If the controller is unavailable, the notice in the window states whether the device was not found or permission was denied.

## Install

The automated installer builds the binary, installs it to `~/.local/bin`, installs the udev rule, installs the one-shot login service, and adds the desktop entry and icon.

```bash
./scripts/install.sh
```

The installer enables the one-shot apply service and attempts to run it immediately. It does not launch the GUI. If the active-session ACL is not available yet, log out and back in; the service will run at the next login.

### Manual install

```bash
cargo build --release --locked
install -Dm755 target/release/loq-rgb "$HOME/.local/bin/loq-rgb"
sudo rm -f /etc/udev/rules.d/99-loq-rgb.rules
sudo install -Dm644 packaging/72-loq-rgb.rules /etc/udev/rules.d/72-loq-rgb.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
install -Dm644 packaging/loq-rgb.service "$HOME/.config/systemd/user/loq-rgb.service"
install -Dm644 packaging/loq-rgb.desktop "$HOME/.local/share/applications/loq-rgb.desktop"
install -Dm644 assets/loq-rgb.svg "$HOME/.local/share/icons/hicolor/scalable/apps/loq-rgb.svg"
for size in 128 256 512; do
    install -Dm644 "assets/loq-rgb-$size.png" "$HOME/.local/share/icons/hicolor/${size}x${size}/apps/loq-rgb.png"
done
systemctl --user daemon-reload
systemctl --user enable loq-rgb.service
systemctl --user start loq-rgb.service || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
```

## Run the app

Open **LOQ RGB Control** from the application menu, or run the binary with no arguments:

```bash
loq-rgb
```

There are no subcommands or flags.

## Login / boot restoration

The keyboard controller does not store arbitrary custom zone colors. The app saves the working state to:

```text
$XDG_CONFIG_HOME/loq-rgb/config.json
```

or, when `XDG_CONFIG_HOME` is unset:

```text
~/.config/loq-rgb/config.json
```

The one-shot user service re-sends that state once after login, then exits. It is not a daemon:

```bash
systemctl --user status loq-rgb.service
systemctl --user restart loq-rgb.service
journalctl --user -u loq-rgb.service -b
```

The service starts the same binary with `LOQ_RGB_APPLY_SAVED=1`, which applies the saved state without opening a window. If the desktop session does not activate `graphical-session.target`, change the unit's `WantedBy` and `After` targets to `default.target` and run `systemctl --user daemon-reload` again.

## Profiles and Lenovo hotkey sync

The application stores four editable profiles plus Off in its config.

- Selecting a profile applies it to the keyboard immediately.
- Editing color, brightness, effect, speed, or power updates the active profile and persists it.
- Pressing the Lenovo lighting-profile key while the GUI is open raises an event; the app advances through `1 → 2 → 3 → 4 → Off → 1` and applies each state.
- On the LOQ 15IRX9 the lighting-profile key is `Fn+Space`. `Fn+Q` is the performance-mode shortcut, not the RGB-profile shortcut.
- The app discovers the notify ID for the Lenovo light-profile WMI GUID from sysfs; on this unit it is `0xD8`.
- The Fn+Space indicator in the profile row shows whether the listener is active.
- Repeated events within 250 ms are ignored, so a press/release pair cannot skip Off or double-advance.

With the GUI closed, nothing listens for Fn+Space. The embedded controller then runs its own cycle of three firmware profiles plus Off. Opening the GUI does not apply anything by itself; selecting a profile, editing a control, or pressing Fn+Space applies state. The login service restores the saved state once at login.

The embedded controller’s own three profiles are firmware-defined. It has no public command for storing arbitrary custom profiles, which is why Lenovo Vantage, Legion Toolkit, and this app all keep custom presets in software and re-apply them. The controller exposes feature reports `0x5A` (16 bytes), `0x07` (191 bytes), and `0xCC` (32 payload bytes); only `0xCC` has a documented lighting payload.

## State and persistence

- The four profile descriptions, the active profile index, and the Off state are stored in the config file.
- Color, brightness, effect, speed, and power changes apply to the keyboard immediately.
- The login service reapplies the active profile or Off state after login.
- Older single-state config files migrate into Profile 1 on load.

## Hardware behavior notes

- Brightness has only low and high hardware steps. The UI intentionally does not invent intermediate steps.
- Wave and hue effects use the controller's firmware palette; zone colors apply to static and breathing.
- The controller is write-only for full state. The app does not pretend to read back colors, brightness, or effect.
- If the keyboard state becomes wedged across a reboot, an EC reset or power drain is the recovery path; the application does not attempt firmware flashing.

## Troubleshooting

- `No supported Lenovo four-zone RGB keyboard was found`: check `lsusb -d 048d:`. The application supports the four-zone `c955`-`c995` family. HID LampArray models such as `048d:c693` use a different protocol and are unsupported.
- `Permission denied`: install the udev rule, run `sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw`, then log out and back in.
- `No Wayland or X11 display is available`: launch the GUI from the desktop session, not a bare TTY.
- The keyboard ignores changes: confirm the app header says `Connected`, then use the reconnect button in the header.
- Fn+Space does not change profiles after closing the GUI: that is expected. Without a resident listener the embedded controller uses its own three-profiles-plus-off cycle. Keep the GUI open for the app's four profiles.
- Login restore failed: inspect `journalctl --user -u loq-rgb.service -b`.

## Uninstall

```bash
./scripts/uninstall.sh
```

This removes the binary, udev rule, service, desktop entry, and icon. It leaves the user configuration in place.

## Verification

```bash
cargo check
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

All source files are comment-free.
