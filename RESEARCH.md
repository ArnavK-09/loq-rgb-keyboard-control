# Research Notes

Research date: 2026-11-24

Target machine inspected locally:
- Lenovo LOQ 15IRX9 (machine type 83DV)
- `lsusb`: `048d:c993 Integrated Technology Express, Inc. ITE Device(8295)`
- RGB HID node: `/dev/hidraw5`
- Second ITE node on the same machine: `048d:c996 ITE Device(8176)`, unrelated to keyboard RGB

The request described the controller as ITE8291. The controller actually enumerated by this LOQ 15IRX9 is an ITE 8295 (`c993`). It belongs to the same Lenovo four-zone `0xCC 0x16` protocol family used by the 2020-2024 Legion/LOQ boards. The implementation therefore targets the protocol actually exposed by this machine, not a guessed universal 8291 identity.

## Hardware findings

### Device identity and discovery

The keyboard exposes two HID interfaces under the same USB product ID. Only one carries the lighting collection. The local report descriptors are:

```text
hidraw5:
06 89 ff 09 10 ...   vendor collection, report 0x5a
06 89 ff 09 07 ...   vendor collection, report 0x07
06 89 ff 09 cc ...   lighting collection, report 0xcc, 0x20-byte feature report

hidraw6:
06 c2 ff 09 04 ...   unrelated vendor collection
```

The lighting collection is:

```text
Usage Page (vendor-defined) 0xFF89
Usage 0x00CC
Collection 0x01
  Report ID 0xCC
  Usage 0x01
  Report Size 8
  Report Count 0x20
  Feature
```

This gives a 33-byte hidraw feature report: one report-ID byte plus 32 payload bytes. Discovery must not assume a fixed `/dev/hidrawN` number. `/dev/hidraw*` is sorted, the sysfs `HID_ID` is matched against the supported VID/PIDs, and the report descriptor is parsed for the `0xFF89` / `0x00CC` lighting collection.

Supported four-zone product IDs found across the reference projects:

| Product ID | Model family |
| --- | --- |
| `c955` | Legion 2020 |
| `c963` | IdeaPad Gaming 2021 |
| `c965` | Legion 2021 |
| `c973` | IdeaPad Gaming 2022 |
| `c975` | Legion 2022 |
| `c983` | LOQ 2023 |
| `c984` | Legion 2023 |
| `c985` | Legion Pro 2023 |
| `c993` | LOQ 2024 / LOQ 15IRX9 |
| `c994` | Legion 2024 |
| `c995` | Legion Pro 2024 |

Newer LOQ models using HID LampArray, for example `048d:c693` on the LOQ 15IRX10, use a different interface and are not supported by this implementation.

### Lighting report

All reference implementations converge on the same write-only 33-byte HID feature report:

| Byte | Meaning |
| --- | --- |
| 0 | Report ID `0xCC` |
| 1 | Command `0x16` |
| 2 | Effect: `0x01` static, `0x03` breath, `0x04` wave, `0x06` smooth/hue, `0x00` off |
| 3 | Speed `1..=4` |
| 4 | Brightness `1` low, `2` high, `0` off |
| 5-7 | Zone 1 RGB |
| 8-10 | Zone 2 RGB |
| 11-13 | Zone 3 RGB |
| 14-16 | Zone 4 RGB |
| 17 | Unused `0x00` |
| 18 | Wave right-to-left flag |
| 19 | Wave left-to-right flag |
| 20-32 | Unused zeros |

The implementation sends the entire state in one feature report. This avoids replaying stale intermediate states and matches the behavior of 4JX/L5P-Keyboard-RGB, OpenRGB, imShara/l5p-kbl, and LenovoLegionToolkit.

### Zones

The keyboard has four independently addressable lighting zones. The physical grouping used by the reference implementation is:

| Zone | Report offset | Key region |
| --- | --- | --- |
| 1 | 5-7 | Left edge: Esc, F1-F4, 1-4, QWER, ASDF, ZXCV, left Ctrl/Meta/Alt |
| 2 | 8-10 | Center left: F5-F10, 5-9, R-T-Y-U-I, FGHJK, CVBNM, comma, space, right Alt |
| 3 | 11-13 | Center right: F11-F12, Insert/Delete, 0/-/=, Backspace, O/P/[/]/Enter, L/;/'/\, ./, right Shift/Ctrl, arrows |
| 4 | 14-16 | Navigation and numeric keypad |

OpenRGB names the same report offsets "Left side", "Left center", "Right center", "Right side". The UI uses those positions as Zone 1 through Zone 4.

### Brightness

The firmware exposes exactly two brightness values, `1` (low) and `2` (high). OpenRGB and 4JX both define only these two. LenovoLegionToolkit maps its Low/High enum to the same two values. The UI therefore uses two explicit Low and High buttons rather than a fake continuous 0-100 slider. This keeps the control panel honest about the hardware's real capability.

### Effects

The controller supports these built-in effects:

| Effect | Byte 2 | Colors used | Speed used | Direction |
| --- | --- | --- | --- | --- |
| Static | `0x01` | yes | no | no |
| Breath | `0x03` | yes | yes | no |
| Wave | `0x04` | no, firmware rainbow | yes | byte 18 RTL, byte 19 LTR |
| Smooth/Hue | `0x06` | no, firmware palette | yes | no |

The implementation exposes Static, Breathing, Wave left, Wave right, and Hue cycle. Off is represented by effect `0x00`, brightness `0`, and zeroed colors, matching LenovoLegionToolkit's off state. No invented effects are sent to the firmware.

The wave-flag order is one place where public implementations disagree. OpenRGB's struct labels byte 18 as LTR and byte 19 as RTL. The original imShara payload description and 4JX's driver both use byte 18 for RTL and byte 19 for LTR. This implementation follows the two independent protocol write-ups: byte 18 RTL, byte 19 LTR.

### Readback and persistence

The controller is effectively write-only for a full lighting state. The one documented readback is `GET_FEATURE` on report `0xCC`, where the second byte is the current firmware profile index. Value `4` is off on the tested reference hardware. No public project has decoded colors, brightness, or effect from the readback, so the application does not claim to read them.

The controller has no public command for selecting or programming its firmware profile slots. `Fn+Space` is an EC/WMI action. Software can only re-send a complete state. The application therefore treats its XDG config as the source of truth and reapplies the saved state.

### Permissions

The udev rule grants the active desktop user access through systemd-logind's `uaccess` ACL:

```udev
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="048d", ATTRS{idProduct}=="c993", TAG+="uaccess"
```

The packaged rule repeats this for every supported four-zone PID. Group-based access is a valid alternative, but the `input` group is broader than needed. `TAG+="uaccess"` is the narrower desktop-session approach and is what other modern Lenovo HID tools use.

### Boot/login restoration

The keyboard firmware does not reliably remember software-set colors across a power cycle. The hardware has EC profile slots, but no documented HID command exists to select or program them. The accepted approach in the reference projects is:

1. Persist the desired state in userspace.
2. Re-send the complete HID feature report after login.

This project uses a systemd user service, not a daemon. The service is `Type=oneshot` and runs:

```text
/usr/local/bin/loq-rgb apply-saved
```

It exits after one feature report. The GUI does not need to be running.

## Framework findings

### Why GPUI Kit

GPUI itself is still pre-1.0 and explicitly documents breaking changes between versions. The plain GPUI crate has a useful render/event model, but official component coverage is sparse. GPUI Kit (`gpui-kit` 0.11) pins a tested GPUI snapshot, re-exports GPUI, and adds the styled component layer (`gpui-component` 0.11), assets, AccessKit integration, and motion helpers.

The project uses `gpui-kit` because the UI needs:
- a production-tested color picker,
- buttons and layout primitives,
- dark theme tokens,
- window/root lifecycle with popovers,
- Linux X11 and Wayland backends.

The kit defaults to X11. The project additionally enables the Wayland feature on the pinned `gpui-pre-platform` snapshot so the binary can run in a native Wayland session. Both backends are compiled in.

### Relevant GPUI capabilities confirmed in the pinned source

- Application lifecycle: `gpui_kit::application()`, `gpui_kit::init(cx)`, `gpui_kit::open_window(...)`.
- Root view and overlay layer: `open_window` wraps the root view in `gpui_base::Root`, which the color picker popover needs.
- Custom visuals: `div`, flex layout, absolute positioning, linear gradients, rounded corners, borders, box shadows, opacity, and hover/active styles.
- Color picker: `ColorPickerState` plus `ColorPicker` / `ColorSelect`, with committed `ColorPickerEvent::Change`.
- Animation: the kit exposes `gpui_base::transition` and springs. The four-zone color transition is implemented with a small GPUI frame timer and cubic easing because the target is a four-channel composite color state and needs interruption-safe reversing when a user drags a color picker quickly.
- Accessibility: GPUI Kit components expose AccessKit roles and labels. The custom keyboard visualization is mouse-oriented; the zone color pickers and brightness/effect controls remain keyboard-accessible through the kit components and tab order.
- Typography: system font resolution works on Linux. The theme requests Adwaita Sans with GPUI's fallback behavior.

### UI approach

The keyboard visualization uses a flat, stylized full keyboard layout with the main block, navigation cluster, and numpad. Keys stay dark like the physical keycaps; each key uses its physical RGB zone color on the outline and legend, scaled by brightness. It is not a photorealistic render. The selected zone gets a thicker zone-colored outline, with no gradients or glow. Picker and control changes animate the outlines, legends, and brightness through the same visual state machine; breathing, wave, and hue effects also animate the grid. The current build restores four Vantage-style profiles, each editable in the app, and listens for the Lenovo light-profile WMI event so the hardware shortcut advances the app profiles. Preset descriptions remain in app config, matching Lenovo Vantage and Lenovo Legion Toolkit behavior; no public HID command can write the firmware profile slots.

The UI never opens a hidraw node. It owns a `LightingController` whose only public operations are connect, reconnect, apply, and status. Discovery, descriptor parsing, ioctl calls, and report construction live entirely under `src/hardware`.

## Lenovo profile sync

Lenovo Vantage and Lenovo Legion Toolkit both keep the four RGB preset descriptions in software. Legion Toolkit stores them in `rgb_keyboard.json`, and its controller writes the selected description through the same `0xCC 0x16` feature report used by this project. The keyboard reports a profile counter and a light-profile WMI event, but no public command writes the four firmware slots. Legion Toolkit subscribes to the light-profile event on Windows as `LENOVO_GAMEZONE_LIGHT_PROFILE_CHANGE_EVENT` in `ROOT\WMI`.

The Linux implementation mirrors the vendor behavior:

- Four app profiles plus Off are persisted in XDG config.
- An ACPI generic-netlink listener subscribes to the `acpi_event` multicast group.
- WMI events with device class `wmi` and bus ID prefix `PNP0C14` advance the app profile when their notify ID matches the Lenovo light-profile GUID (`D320289E-8FEA-41E0-86F9-811D83151B5F`).
- The notify ID is read from `/sys/bus/wmi/devices/*/notify_id`. On the LOQ 15IRX9 it is `0xD8`; older units used `0xE6`/`0xE600`.
- The new profile is applied immediately through the HID feature report.
- The EC's native counter has three on profiles and one off state. The app provides four color profiles plus Off by reapplying its own state after the firmware changes, matching the Vantage/Legion Toolkit ownership model.
- If netlink setup fails, the GUI reports `Fn sync off` and continues normally.

The Windows implementation uses the same model with platform-native pieces:

- Four app profiles plus Off are persisted in `%APPDATA%\loq-rgb\config.json`.
- The controller is enumerated through SetupAPI's HID device interfaces and matched by vendor ID plus the shared product-ID table. The lighting collection is identified by a 33-byte feature report, the same criterion Legion Toolkit uses.
- The app takes EC light-control ownership with `LENOVO_GAMEZONE_DATA.SetLightControlOwner(1)` before applying state, and again after a hotkey event. Without this, the embedded controller can keep or reclaim lighting control and HID writes appear to do nothing.
- Feature reports are sent and read with `HidD_SetFeature` / `HidD_GetFeature`, using the same 33-byte `0xCC 0x16` payload.
- The light-profile event is consumed from the `LENOVO_GAMEZONE_LIGHT_PROFILE_CHANGE_EVENT` extrinsic WMI class in the `ROOT\WMI` namespace, which is the same class Lenovo Legion Toolkit listens to.
- Login restore is a hidden VBS launcher in the per-user Startup folder that runs `loq-rgb apply-saved`.

On the LOQ 15IRX9 the lighting-profile shortcut is `Fn+Space`; `Fn+Q` controls performance mode and emits different GameZone events (the observed thermal/smart-fan notify IDs are not the light-profile ID). The listener follows the Lenovo lighting WMI event.

The Linux build has no resident listener:

- Fn+Space is handled only while the GUI is open, by the ACPI listener.
- A runtime `flock` lock prevents two GUI instances from both listening.
- With the GUI closed the embedded controller runs its own three-profiles-plus-off cycle, and the app cannot record those changes.
- Consumer-side debouncing ignores a second event within 250 ms so a press/release pair cannot skip Off or advance twice.

The controller exposes three feature reports: `0x5A` (16 bytes), `0x07` (191 bytes), and `0xCC` (32 payload bytes). Only `0xCC` has a documented lighting payload. No public HID or WMI command writes the controller’s stored profile slots, which is why Vantage, Legion Toolkit, and this project all keep custom presets in software and re-apply them. The controller’s own three profiles and Off are firmware-defined and persist; arbitrary zone colors do not.

## Sources

- 4JX/L5P-Keyboard-RGB, Rust driver and zone mapping:
  <https://github.com/4JX/L5P-Keyboard-RGB>
  <https://github.com/4JX/L5P-Keyboard-RGB/blob/main/driver/src/lib.rs>
  <https://github.com/4JX/L5P-Keyboard-RGB/blob/main/app/src/manager/effects/zones.rs>
- OpenRGB, Lenovo 4-zone controller and packet layout:
  <https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/LenovoControllers/Lenovo4ZoneUSBController/Lenovo4ZoneUSBController.cpp>
  <https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/LenovoControllers/Lenovo4ZoneUSBController/LenovoDevices4Zone.h>
- imShara/l5p-kbl, original 33-byte payload description:
  <https://github.com/imShara/l5p-kbl>
- LegionAura, four-zone payload builder and PID list:
  <https://github.com/Nivedck/LegionAura>
- LenovoLegionToolkit, effect/brightness mapping and off state:
  <https://github.com/BartoszCichecki/LenovoLegionToolkit/blob/master/LenovoLegionToolkit.Lib/Controllers/RGBKeyboardBacklightController.cs>
- Aurora-Legion, ITE 8295 protocol and profile research:
  <https://github.com/HughScott2002/Aurora-Legion/blob/main/docs/research/ite8295-hardware-profiles.md>
- Lenovo LOQ 15IRX9 product specifications:
  <https://psref.lenovo.com/Detail/LOQ_15IRX9>
- GPUI repository and docs:
  <https://github.com/zed-industries/zed/tree/main/crates/gpui>
  <https://gpui.rs>
- GPUI Kit and component docs:
  <https://gpui-kit.com>
  <https://longbridge.github.io/gpui-component>
  <https://github.com/longbridge/gpui-kit>
- GPUI Kit installation and Linux package requirements:
  <https://longbridge.github.io/gpui-component/docs/installation>
