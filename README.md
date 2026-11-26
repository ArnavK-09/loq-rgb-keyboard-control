# LOQ RGB Control

A native Linux and Windows control panel for the four-zone RGB keyboard on Lenovo LOQ laptops.

The inspected target is a Lenovo LOQ 15IRX9 (83DV) whose RGB controller enumerates as `048d:c993`, ITE Device(8295). It uses the Lenovo four-zone `0xCC 0x16` HID feature-report protocol. The application also recognizes the other published four-zone Lenovo PIDs from the same protocol family.

The UI is built with GPUI Kit 0.11, which pins GPUI and supplies the styled component layer, color picker, dark theme, and window lifecycle. The hardware layer talks to the controller through hidraw ioctls on Linux and through the native HID API (`HidD_*` plus SetupAPI discovery) on Windows.

## Features

- Four independently editable zones, with a live full-keyboard layout.
- Four editable Lenovo-style profiles plus Off, with Fn+Space sync through the lighting-profile event.
- Two hardware brightness levels (the controller does not expose more).
- Static, breathing, wave-left, wave-right, and hue-cycle firmware effects.
- Automatic save of the current lighting state to the per-platform config directory.
- Login restoration: a one-shot systemd user service on Linux, a hidden Startup-folder launcher on Windows.
- Background Fn+Space sync on Linux, so the shortcut keeps working and persists state with the GUI closed.
- Graceful handling of missing devices, missing permissions, and malformed controller responses.
- Dark-only minimal UI with a flat keyboard grid, animated zone transitions, a responsive color picker, and two explicit brightness buttons.

## Platform support

| Platform | Hardware access | Fn+Space sync | Login restore |
|---|---|---|---|
| Linux | hidraw + `HIDIOCSFEATURE` / `HIDIOCGFEATURE` | ACPI generic-netlink `acpi_event`, kept alive by the sync daemon | systemd user service plus sync daemon |
| Windows 10/11 x64 | SetupAPI + `HidD_SetFeature` / `HidD_GetFeature` | `LENOVO_GAMEZONE_LIGHT_PROFILE_CHANGE_EVENT` in `ROOT\WMI` | Startup-folder VBS launcher |

The Windows backend is delivered best-effort and has not yet been runtime-tested on the LOQ 15IRX9. The protocol, device IDs, WMI class, and configuration model are shared with the tested Linux implementation.

## Quick start

### Linux

1. Install the system packages for the distribution and confirm Rust 1.92+ is available.
2. Run `./scripts/install.sh` from the project root to build, install the udev rule, install the one-shot login service, and add the desktop entry.
3. Log out and back in if the active-session ACL is not applied yet.
4. Verify hardware access with `loq-rgb status`.
5. Launch `loq-rgb gui` or open **LOQ RGB Control** from the application menu.

### Windows

1. Install Rust 1.92+ with the MSVC toolchain and Visual Studio Build Tools with **Desktop development with C++**.
2. From the project root run `cargo build --release --locked`.
3. Copy `target\release\loq-rgb.exe` to a permanent location, for example `%LOCALAPPDATA%\Programs\loq-rgb\loq-rgb.exe`.
4. Verify hardware access with `loq-rgb status`.
5. Run `loq-rgb install-startup` to restore the active profile automatically at login.
6. Launch `loq-rgb gui`, or double-click the executable.

No driver installation and no administrator rights are required. Standard users can open the HID lighting collection.

## Project layout

```text
src/
  main.rs                 CLI entry point
  app.rs                  GPUI root view and application orchestration
  theme.rs                dark palette
  controller.rs           UI-facing controller boundary
  paths.rs                XDG / %APPDATA% config paths
  startup.rs              Windows Startup-folder login restore
  light_control.rs        Windows EC light-control ownership via WMI
  hotkey_lock.rs          single-listener lock shared by the GUI and sync daemon
  hardware/
    mod.rs
    descriptor.rs         HID report-descriptor parsing
    products.rs           shared vendor ID and supported PID table
    error.rs              user-facing hardware errors
    discovery.rs          Linux sysfs hidraw discovery
    ite8295.rs            Linux hidraw open/ioctl implementation
    windows.rs            Windows SetupAPI discovery and HID feature reports
    protocol.rs           33-byte report construction
  lighting/
    state.rs              colors, effects, brightness, state validation
  config.rs               four profiles and atomic JSON persistence
  hotkey/
    mod.rs                shared event type and platform dispatch
    linux.rs              ACPI netlink listener for light-profile events
    windows.rs            Lenovo WMI light-profile listener
  ui/
    keyboard.rs           abstract four-zone keyboard visualization
```

The UI only talks to `LightingController`. It never opens a hidraw device or builds a hardware report.

## Requirements

### Linux

- Linux with a graphical Wayland or X11 session.
- Rust 1.92 or newer.
- A working Vulkan or OpenGL driver.
- A supported Lenovo four-zone RGB keyboard.

#### Arch Linux / CachyOS packages

```bash
sudo pacman -S --needed base-devel clang pkg-config rust wayland libxkbcommon libxcb fontconfig freetype2 vulkan-icd-loader vulkan-validation-layers
```

Install the matching Vulkan driver for the machine, for example `nvidia-utils`, `vulkan-radeon`, or `vulkan-intel`.

#### Debian / Ubuntu packages

```bash
sudo apt update
sudo apt install -y build-essential clang pkg-config libfontconfig-dev libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-dev libx11-xcb-dev libssl-dev libzstd-dev \
  libasound2-dev libwebkit2gtk-4.1-dev libvulkan1 mesa-vulkan-drivers
```

### Windows

- Windows 10 or 11, x64.
- Rust 1.92 or newer with `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools with the C++ workload and a Windows 10/11 SDK.
- A supported Lenovo four-zone RGB keyboard.

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo build --release --locked
```

## Build

```bash
cargo build --release --locked
```

The binary is `target/release/loq-rgb` on Linux and `target\release\loq-rgb.exe` on Windows.

## Hardware access

### Linux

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

### Windows

Windows exposes HID feature reports to standard users, so no driver or permission setup is needed. Discovery matches the Lenovo vendor ID and the supported product IDs, then selects the HID collection whose feature report is 33 bytes, which is the lighting collection. The app also takes EC light-control ownership through `LENOVO_GAMEZONE_DATA.SetLightControlOwner` before applying state, so the keyboard does not stay under firmware/Vantage control.

Verify discovery:

```powershell
.\loq-rgb.exe status
```

If discovery fails, confirm the device appears under **Human Interface Devices** in Device Manager, and close Lenovo Vantage or Legion Toolkit while testing.

## Install

### Linux

The automated installer builds the binary, installs it to `~/.local/bin`, installs the udev rule, installs the one-shot login service and the background hotkey sync daemon, and adds the desktop entry and icon.

```bash
./scripts/install.sh
```

The installer enables the one-shot apply service and attempts to run it immediately. It does not launch the GUI. If the active-session ACL is not available yet, log out and back in; the service will run at the next login.

#### Manual install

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

### Windows

```powershell
.\scripts\install.ps1
```

The script builds the release binary, copies it to `%LOCALAPPDATA%\Programs\loq-rgb`, installs the hidden Startup-folder launcher, and adds a **LOQ RGB Control** Start Menu shortcut.

Manual equivalent:

```powershell
cargo build --release --locked
$dest = "$env:LOCALAPPDATA\Programs\loq-rgb"
New-Item -ItemType Directory -Force -Path $dest | Out-Null
Copy-Item "target\release\loq-rgb.exe" "$dest\loq-rgb.exe" -Force
& "$dest\loq-rgb.exe" install-startup
```

`install-startup` writes a hidden `loq-rgb.vbs` launcher into the current user's Startup folder, which runs `loq-rgb.exe apply-saved` at login without a console window. Re-run it after moving the executable.

## Login / boot restoration

The keyboard has no reliable persistent storage for software-set colors. The project therefore saves the working state to a per-platform config file.

### Linux

```text
$XDG_CONFIG_HOME/loq-rgb/config.json
```

or, when `XDG_CONFIG_HOME` is unset:

```text
~/.config/loq-rgb/config.json
```

The one-shot user service reapplies that state once after login:

```bash
systemctl --user status loq-rgb.service
systemctl --user restart loq-rgb.service
journalctl --user -u loq-rgb.service -b
```

The background sync daemon keeps listening for the Lenovo light-profile key while the GUI is closed. It advances and persists the profile on every press:

```bash
systemctl --user status loq-rgb-sync.service
systemctl --user restart loq-rgb-sync.service
journalctl --user -u loq-rgb-sync.service -b
```

Both units are user services. The apply unit is a one-shot process that exits after sending one HID feature report. The sync daemon stays running and only handles the hotkey. The GUI detects the daemon and stops listening itself, reloading the config whenever the daemon changes it, so a key press is never counted twice. If the daemon is not installed, the GUI falls back to handling the hotkey itself.

If the desktop session does not activate `graphical-session.target`, change the units' `WantedBy` and `After` targets to `default.target` and run `systemctl --user daemon-reload` again.

### Windows

```text
%APPDATA%\loq-rgb\config.json
```

The Startup-folder launcher reapplies the saved state once at login:

```powershell
.\loq-rgb.exe install-startup
.\loq-rgb.exe uninstall-startup
```

### Manual reapply

```bash
loq-rgb apply-saved
```

## Run the app

```bash
loq-rgb gui
```

or, on Linux, launch **LOQ RGB Control** from the desktop application menu.

No application window is launched by the build, lint, test, or installer steps.

## CLI

```bash
loq-rgb gui
loq-rgb apply-saved
loq-rgb sync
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

`sync` is the long-running background daemon used by `loq-rgb-sync.service`. It applies the saved state on start, listens for the Lenovo light-profile key, and persists each change. Running it manually is mainly for diagnosis; normally systemd starts it at login.

Windows also provides:

```powershell
loq-rgb install-startup
loq-rgb uninstall-startup
loq-rgb diagnose
```

`diagnose` prints the selected HID collection, its feature-report length, the firmware profile byte, and whether light-control ownership could be acquired. It is the quickest way to check why Windows preset writes are being ignored.

`status` only discovers the device and reads the firmware profile byte. It does not write lighting state.

`hotkey` listens for the Lenovo lighting-profile event and prints each match; it is the quickest way to confirm which physical shortcut triggers it.

## Profiles and Lenovo hotkey sync

The application implements the same model as Lenovo Vantage and Lenovo Legion Toolkit: four editable profiles are stored in the app config, and the Lenovo light-profile event cycles them.

- Selecting a profile applies it to the keyboard immediately.
- Editing color, brightness, effect, speed, or power updates the active profile and persists it.
- Pressing the Lenovo lighting-profile key raises an event; the app advances through `1 → 2 → 3 → 4 → Off → 1` and applies each state.
- On the LOQ 15IRX9 the lighting-profile key is `Fn+Space`. `Fn+Q` is the performance-mode shortcut, not the RGB-profile shortcut.
- On Linux the app discovers the notify ID for the Lenovo light-profile WMI GUID from sysfs; on this unit it is `0xD8`.
- On Windows the app subscribes to `LENOVO_GAMEZONE_LIGHT_PROFILE_CHANGE_EVENT` in `ROOT\WMI` and takes EC light-control ownership through `LENOVO_GAMEZONE_DATA.SetLightControlOwner`, matching Lenovo Legion Toolkit.
- The Fn+Space indicator in the profile row shows whether the listener is active.
- On Linux the `loq-rgb-sync.service` daemon owns the shortcut whenever the GUI is not the listener. Presses advance the saved profiles even when the GUI is closed, so opening the GUI re-applies the same state instead of an older one.
- Repeated events within 250 ms are ignored, so a press/release pair cannot skip Off or double-advance.
- The embedded controller's own cycle is three built-in lighting profiles plus off. With the sync daemon installed, the app owns the shortcut continuously. Without the daemon and with the GUI closed, only the controller's native three-profiles-plus-off cycle is visible.

This is not firmware profile programming. Lenovo Vantage and Legion Toolkit also keep the four preset descriptions in software; the controller exposes a profile counter and a live lighting state, but no public HID command for writing the four firmware profile slots. The app does not fake that capability.

Test the event listener directly:

```bash
./target/release/loq-rgb hotkey
```

Press `Fn+Space`. A matching event prints `Light-profile event received.`

If another Lenovo utility is running, close it first so it does not compete for the shortcut or the HID handle.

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

- The four profile descriptions, the active profile index, and the Off state are stored in the config file.
- Color, brightness, effect, speed, and power changes apply to the keyboard immediately.
- The login mechanism reapplies the active profile or Off state after login.
- Older single-state config files migrate into Profile 1 on load.

## Hardware behavior notes

- Brightness has only low and high hardware steps. The UI intentionally does not invent intermediate steps.
- Wave and hue effects use the controller's firmware palette; zone colors apply to static and breathing.
- `Fn+Space` is handled by the embedded controller. The app listens for the firmware event, advances to the next app profile, and re-applies it. No public HID command exists to select or program the controller's internal profile slots.
- The controller is write-only for full state. The app does not pretend to read back colors, brightness, or effect.
- If the keyboard state becomes wedged across a reboot, an EC reset or power drain is the recovery path; the application does not attempt firmware flashing.

## Troubleshooting

- `No supported Lenovo four-zone RGB keyboard was found`: on Linux check `lsusb -d 048d:`; on Windows check Device Manager. The application supports the four-zone `c955`-`c995` family. HID LampArray models such as `048d:c693` use a different protocol and are unsupported.
- `Permission denied` on Linux: install the udev rule, run `sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw`, then log out and back in.
- `Permission denied` on Windows: close Lenovo Vantage or Legion Toolkit, then reconnect.
- `No Wayland or X11 display is available`: launch the GUI from the desktop session, not a bare TTY.
- GUI starts but the keyboard ignores changes: check `loq-rgb status`, confirm `Access: read/write`, and verify the listener with `loq-rgb hotkey`.
- Windows presets change in the app but not on the keyboard: close Lenovo Vantage and Legion Toolkit, then press Reconnect. The app selects the HID collection with a 33-byte feature report and calls `SetLightControlOwner`; another Lenovo service holding the lighting will block both.
- Fn+Space does not change the profile: confirm the app window is running, then run `loq-rgb hotkey` and press the key once. On Windows, verify the WMI event class exists with `Get-CimClass -Namespace root/WMI -ClassName LENOVO_GAMEZONE_LIGHT_PROFILE_CHANGE_EVENT`.
- Login restore failed on Linux: inspect `journalctl --user -u loq-rgb.service -b`, then run `loq-rgb apply-saved` manually.
- Fn+Space works with the GUI open but not after closing it: the sync daemon is not running. Check `systemctl --user status loq-rgb-sync.service` and `journalctl --user -u loq-rgb-sync.service -b`, then `systemctl --user restart loq-rgb-sync.service`.
- The keyboard turns on or returns to an old preset when opening the GUI: without the sync daemon, presses made while the GUI was closed were never saved, so opening the GUI re-applies the older config. Install and enable `loq-rgb-sync.service` (or re-run `./scripts/install.sh`) to keep the config current.
- A key press advances two presets or does not stay on Off: verify only one listener is running. `pgrep -af 'loq-rgb'` should show either the GUI or `loq-rgb sync`, not two listeners; the shared lock prevents this once the daemon is installed.
- Login restore failed on Windows: confirm `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\loq-rgb.vbs` exists and points at the current executable.

## Uninstall

### Linux

```bash
./scripts/uninstall.sh
```

This removes the binary, udev rule, service, desktop entry, and icon. It leaves the user configuration in place.

### Windows

```powershell
.\scripts\uninstall.ps1
```

Or run `loq-rgb uninstall-startup` and delete the executable. The configuration stays in `%APPDATA%\loq-rgb`.

## Verification

The repository is delivered after:

```bash
cargo check
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The Windows backend is also cross-checked with:

```bash
cargo check --target x86_64-pc-windows-gnu
cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings
```

All source files are comment-free.
