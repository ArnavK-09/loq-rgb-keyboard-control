# LOQ RGB Control

A native Linux control panel for the four-zone RGB keyboard on Lenovo LOQ laptops.

The inspected target is a Lenovo LOQ 15IRX9 (83DV) whose RGB controller enumerates as `048d:c993`, ITE Device(8295). It uses the Lenovo four-zone `0xCC 0x16` HID feature-report protocol. The application also recognizes the other published four-zone Lenovo PIDs from the same protocol family.

The UI is built with GPUI Kit 0.11, which pins GPUI and supplies the styled component layer, color picker, dark theme, and window lifecycle. The hardware layer is a dependency-free hidraw implementation using Linux `HIDIOCSFEATURE` / `HIDIOCGFEATURE` ioctls.

## Features

- Four independently editable zones, with a live full-keyboard layout.
- Four editable Lenovo-style profiles, with Fn+Space sync through the ACPI light-profile event.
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
4. Verify hardware access with `loq-rgb status`.
5. Launch `loq-rgb gui` or open **LOQ RGB Control** from the application menu.

The detailed manual steps and troubleshooting are below.

## Project layout

```text
src/
  main.rs                 CLI entry point
  app.rs                  GPUI root view and application orchestration
  theme.rs                dark palette
  controller.rs           UI-facing controller boundary
  paths.rs                XDG config paths
  hardware/
    mod.rs
    descriptor.rs         HID report-descriptor parsing
    discovery.rs          sysfs hidraw discovery and PID matching
    error.rs              user-facing hardware errors
    ite8295.rs            hidraw open/ioctl implementation
    protocol.rs           33-byte report construction
  lighting/
    state.rs              colors, effects, brightness, state validation
  config.rs               four profiles and atomic JSON persistence
  hotkey.rs               ACPI netlink listener for Lenovo light-profile events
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

Then verify discovery and permissions:

```bash
cargo run --release -- status
```

Expected output includes the controller model, `/dev/hidrawN`, the firmware profile if readable, and `Access: read/write`.

If access is denied, confirm the device exists and the rule is loaded:

```bash
lsusb -d 048d:
ls -l /dev/hidraw*
udevadm info -q property -n /dev/hidrawN | grep -E 'ID_VENDOR_ID|ID_MODEL_ID|TAG'
```

## Install

The automated installer builds the binary, installs it to `~/.local/bin`, installs the udev rule, installs the systemd user service, and adds the desktop entry and icon.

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
systemctl --user daemon-reload
systemctl --user enable loq-rgb.service
systemctl --user start loq-rgb.service || true
```

## Login / boot restoration

The keyboard has no reliable persistent storage for software-set colors. The project therefore saves the working state to:

```text
$XDG_CONFIG_HOME/loq-rgb/config.json
```

or, when `XDG_CONFIG_HOME` is unset:

```text
~/.config/loq-rgb/config.json
```

The user service reapplies that state once after login:

```bash
systemctl --user status loq-rgb.service
systemctl --user restart loq-rgb.service
journalctl --user -u loq-rgb.service -b
```

The service is a one-shot process, not a daemon. It exits after sending one HID feature report. It does not need the GUI. If the desktop session does not activate `graphical-session.target`, change the unit's `WantedBy` and `After` targets to `default.target` and run `systemctl --user daemon-reload` again.

Manual reapply:

```bash
loq-rgb apply-saved
```

## Run the app

```bash
loq-rgb gui
```

or launch **LOQ RGB Control** from the desktop application menu.

No application window is launched by the build, lint, test, or installer steps.

## CLI

```bash
loq-rgb gui
loq-rgb apply-saved
loq-rgb status
loq-rgb hotkey
loq-rgb profile list
loq-rgb profile apply 1
loq-rgb profile next
loq-rgb profile color 1 1 "#7C5CFF"
loq-rgb profile brightness 1 high
loq-rgb profile effect 1 breath
loq-rgb profile speed 1 3
loq-rgb profile power 1 on
loq-rgb profile name 1 "Night Drive"
```

`status` only discovers the device and reads the firmware profile byte. It does not write lighting state.

`hotkey` listens for the Lenovo lighting-profile WMI event and prints each match; it is the quickest way to confirm which physical shortcut triggers it.

## Profiles and Lenovo hotkey sync

The application implements the same model as Lenovo Vantage and Lenovo Legion Toolkit: four editable profiles are stored in the app config, and the Lenovo light-profile WMI event cycles them.

- Selecting a profile applies it to the keyboard immediately.
- Editing color, brightness, effect, speed, or power updates the active profile and persists it.
- Pressing the Lenovo lighting-profile key raises an ACPI/WMI event; the app advances through `1 → 2 → 3 → 4 → Off → 1` and applies each state.
- On the LOQ 15IRX9 the lighting-profile key is `Fn+Space`. `Fn+Q` is the performance-mode shortcut, not the RGB-profile shortcut. The app discovers the notify ID for the Lenovo light-profile WMI GUID from sysfs; on this unit it is `0xD8`.
- The `Fn+Space` indicator in the profile row shows whether the ACPI listener is active.
- The embedded controller's own cycle is three built-in lighting profiles plus off. While the app is running, its ACPI listener owns the shortcut and cycles the four app profiles plus Off. With the app closed, only the controller's native three-profiles-plus-off cycle is visible.

This is not firmware profile programming. Lenovo Vantage and Legion Toolkit also keep the four preset descriptions in software; the controller exposes a profile counter and a live lighting state, but no public HID command for writing the four firmware profile slots. The app does not fake that capability.

Test the event listener directly:

```bash
./target/release/loq-rgb hotkey
```

Press `Fn+Space` or `Fn+Q`. A matching event prints `Light-profile event received.`

### Profile CLI

List profiles:

```bash
loq-rgb profile list
```

Apply profiles:

```bash
loq-rgb profile apply 1
loq-rgb profile next
```

Edit a profile:

```bash
loq-rgb profile color 1 1 "#7C5CFF"
loq-rgb profile color 1 2 "#22D3EE"
loq-rgb profile brightness 1 high
loq-rgb profile effect 1 breath
loq-rgb profile speed 1 3
loq-rgb profile power 1 on
loq-rgb profile name 1 "Night Drive"
```

Editing the active profile applies it immediately. Editing an inactive profile saves it for the next selection.

## State and persistence

- The four profile descriptions and the active profile index are stored in the XDG config file.
- Color, brightness, effect, speed, and power changes apply to the keyboard immediately.
- The one-shot login service reapplies the active profile after login.
- Older single-state config files migrate into Profile 1 on load.

## Hardware behavior notes

- Brightness has only low and high hardware steps. The UI intentionally does not invent intermediate steps.
- Wave and hue effects use the controller's firmware palette; zone colors apply to static and breathing.
- `Fn+Space` is handled by the embedded controller. The app listens for the firmware event, advances to the next app profile, and re-applies it. No public HID command exists to select or program the controller's internal profile slots.
- The controller is write-only for full state. The app does not pretend to read back colors, brightness, or effect.
- If the keyboard state becomes wedged across a reboot, an EC reset or power drain is the recovery path; the application does not attempt firmware flashing.

## Troubleshooting

- `No supported Lenovo four-zone RGB keyboard was found`: check `lsusb -d 048d:`. The application supports the four-zone `c955`-`c995` family. HID LampArray models such as `048d:c693` use a different protocol and are unsupported.
- `Permission denied`: install the udev rule, run `sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw`, then log out and back in.
- `No Wayland or X11 display is available`: launch the GUI from the desktop session, not a bare TTY.
- GUI starts but the keyboard ignores changes: check `loq-rgb status`, confirm `Access: read/write`, and verify the ACPI listener with `loq-rgb hotkey`.
- Login restore failed: inspect `journalctl --user -u loq-rgb.service -b`, then run `loq-rgb apply-saved` manually.

## Uninstall

```bash
./scripts/uninstall.sh
```

This removes the binary, udev rule, service, desktop entry, and icon. It leaves the user configuration in place.

## Verification

The repository is delivered after:

```bash
cargo check
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

All source files are comment-free, no Git metadata is present, and the GUI was not repeatedly launched during development.
