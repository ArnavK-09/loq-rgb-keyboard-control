# Research Notes

## Review fixes, December 8, 2026

Configuration updates now take a shared advisory file lock, load the latest
configuration, change only the requested fields, and hold that lock through
saving and applying lighting. Editing a profile displayed by a stale GUI
preserves a newer Fn+Space selection and edits only that displayed profile.
GUI startup, refresh, and one-shot restore also read under the same lock.
Unused whole-config mutation helpers were removed from the production API.

The background loop restores lighting independently of ACPI listener startup
and retries a failed listener without suspending configuration updates. It
checks file metadata and only reloads JSON after a change or an apply failure.
The GUI also uses metadata instead of repeatedly hashing the entire file.

Uninstall removes autostart, stops both named user services, and atomically
replaces `loq-rgb/sync.stop` to request shutdown of an unmanaged AppImage
listener. It waits for the background instance lock to be released and aborts
with an error if shutdown times out, rather than removing files while a known
listener is still running. A listener waiting for GUI ownership also responds
to shutdown. An old stop request does not prevent a later intentional launch.
The source installer restarts the service so an upgrade runs the new binary.

Validation includes 27 unit tests, Clippy with warnings denied, formatting,
and shell syntax checks. Regression tests cover concurrent transactions,
stale GUI edits, lighting restoration and configuration updates during ACPI
failure, listener retries, and clean shutdown. Packaged AppImage tests with
process-local fake HID I/O confirmed restore despite denied ACPI access,
config updates, and zero idle JSON rereads over 2.6 seconds. The actual
uninstall script stopped an isolated unmanaged listener and preserved presets;
privileged and system-service commands were intercepted. A separate test
confirmed shutdown while waiting for the GUI hotkey lock, and a held-lock
test confirmed uninstall aborts before privileged cleanup on timeout.
The final AppImage also restored both on and Off without changing the saved
file; a concurrent one-shot waited for the configuration lock and applied
the newer selection after release. An isolated X11 GUI
edited four independent Breathing presets at speeds 4, 3, 2, 1 and confirmed
that an edit before its next refresh preserves a newer selected profile.
The installed application and real keyboard listener were not replaced or
restarted. These checks do not constitute a new reboot test.

## Background Fn+Space correction, December 7, 2026

The owner clarified that the failure occurs when pressing Fn+Space with the
window closed. The boot journal confirms GNOME launched the login restore;
the previous one-shot implementation exited and therefore could not replace
the keyboard's native preset cycle with the four saved custom profiles.

The current implementation starts a persistent headless listener using
`LOQ_RGB_SYNC=1`. It restores saved lighting, listens for the existing ACPI
lighting event, reloads configuration before advancing, saves the selected
profile, and applies it. It also follows GUI edits and retries unavailable
hardware. Separate background-instance and hotkey-owner locks prevent duplicate
listeners. If an existing GUI owns hotkeys, the background process waits and
takes over when that window exits. The AppImage registers and starts the
listener; the source installer provides an equivalent persistent user service.
Older descriptions below of one-shot startup are historical.

Validation: all 24 tests and Clippy passed. A process-local HID/netlink
simulator exercised the packaged AppImage through six Fn+Space events,
four independent palettes, Off, event debounce, config edits, and duplicate
launch suppression. Closing an actual GUI window in an isolated X11 display
left the background listener handling events with one write per press.

The installed Shelly AppImage was atomically replaced with the tested build;
the previous artifact is backed up at
`~/.cache/loq-rgb-research/before-background-sync.AppImage`.
The existing autostart entry now selects `LOQ_RGB_SYNC=1`. The current session
uses a transient user unit `loq-rgb-sync.service` so the listener survives the
agent's command session; subsequent logins use GNOME autostart. Both instance
and hotkey locks were confirmed held. At 09:03 on December 7, real Fn+Space
presses with the GUI closed advanced saved profiles 1, 2, 3, 4, then Off,
with successful hardware writes recorded in the journal. The owner confirmed
that they pressed multiple times, matching the advances. All four saved
profile definitions were unchanged. The listener remained active. A new
reboot was not performed during this validation.

## AppImage login restore, December 2026

The owner confirmed that opening the app after reboot restores the presets.
The saved configuration was intact; the installed AppImage had no login
restore entry or user service. The AppImage now registers an XDG autostart
entry using its original installed path and configuration directory. Login
restore applies only the last selected software preset (including Off) and
exits without a window. Custom Fn+Space cycling still requires the GUI.
The restore path waits up to five seconds for device access before applying.

All 22 tests and Clippy passed. A packaged GUI in an isolated display created
the startup entry with the original AppImage path. Launching that generated
entry through GIO, without a display and with HID writes intercepted, restored
both a custom lit preset and Off and exited without changing configuration.
A simulated access delay rejected the first two opens; restore retried and
applied once after 0.5 seconds. Desktop launch also passed paths containing
spaces, quotes, dollars, backticks, percent signs, and backslashes.

The owner's login entry was installed at
`~/.config/autostart/loq-rgb-restore.desktop`, targeting the existing Shelly
AppImage. That exact entry was tested with intercepted HID writes and exited
successfully. No user preset was changed and no actual reboot was performed.
The rebuilt AppImage includes automatic registration for subsequent installs.

## Verified hardware preset behavior, December 2026

Current application behavior: at the owner's request, the native-preset experiment
was reverted. All controllers use four independent, editable software presets
in `config.json`, restored when the GUI opens. Fn+Space advances those presets
through the existing ACPI listener while the app is running. The optional
one-shot service applies the saved selection. The AppImage udev setup fix and
version metadata are retained. No native palette selection or readback commands
remain in the app. The firmware investigation below is historical evidence,
not the current application behavior or a claim of permanent preset storage.

Rollback validation: 19 library tests, formatting, and Clippy with warnings
denied passed. An isolated X11 GUI with intercepted HID feature reports edited
all four presets to Breathing at independent speeds 1–4, saved them, and
restored the selected preset after reopening. One-shot restore applied both
the saved on state and Off. These tests did not write to the real keyboard.
The udev launcher passed simulated install, authentication cancellation,
existing-rule, and headless-launch cases, including removal of the bundled
rule before the elevated helper ran. The rebuilt AppImage's embedded binary,
launcher, rule, version metadata, and checksum were verified. A physical
Fn+Space press was not repeated during this rollback.

The subsequent review removed unused readback, diagnostic events, metadata,
and helper APIs, and restored saving defaults on the first GUI launch.
All 20 tests across all targets and Clippy with warnings denied passed.
An isolated GUI with intercepted HID writes verified first-launch saving,
four Breathing presets with independent speeds, reopening, one-shot on/off,
missing-config handling, and preservation of the saved file on write failure.
The rebuilt AppImage contents and checksum matched the release inputs.

On December 3, the owner reported that custom presets were lost after reboot:
the previous presets were already
active before opening the app and remained afterward. The owner subsequently
clarified that these older presets were configured with Legion Toolkit, not
Vantage, and still persist. They must not be assumed to be factory defaults.
Reboot retention in hardware alone therefore failed and remains unresolved.

The reverted experiment used hardware modes on USB `048d:c993` with the
V0003 status signature. Earlier statements below about missing slot selection
and color readback were superseded by this investigation.

The owner reports that Legion Toolkit-configured presets survived restarting
into Linux; the earlier attribution to Vantage was corrected on December 3.
The Toolkit version is unknown because it was configured a long time ago.
A live physical Fn+Space capture confirmed mode IDs 0, 1, 2, 3, 4 and their
cycle. They correspond to Wave, Breathing, Hue cycle, Static, and Off.

The official Lenovo image `l390_4area_it8295_v0003_tvsu_update.exe` was downloaded
and unpacked for static analysis. Its SHA-256 is
`828ef335a930687ce1c68d2de3bbca44b1873e0da2b322a330d9d7472c0671e3`.
The `IT/docking_b.bin` payload is 122,880 bytes, SHA-256
`2f1f8a84f251f14e0ef60cede7d20936a258f813cebd45578ea10f79672b5613`.
Both live HID descriptors match byte-for-byte at offsets `0x47c8` and `0x47e4`.
GNU binutils 2.40 configured for `nds32le-elf` decodes coherent NDS32 code,
including the reset branch to `0x800` and the known lighting report parser.

Firmware evidence in this exact image follows.

- `0x5346` dispatches lighting commands. `CC 16` applies a mode.
- `CC 1F`, padded to 33 bytes, requests current-state readback. The following
  GET_FEATURE returns 19 bytes, headed `CC 1F`, with effect, speed, brightness,
  RGB zones, and the wave direction at byte 18. The getter at `0x36c0` clears
  the request selector after returning the response.
- `CC 00 <mode> FF 0A 02`, padded to 33 bytes, selects a native mode.
  The color selector FF bypasses palette replacement. The final value 02
  bypasses the brightness setter, preserving the current brightness.
  The dispatcher caches the last requested mode at RAM `0x8030f`, so the app
  first selects the reported current mode and then the target to synchronize
  that cache after a physical Fn+Space press.
- The selector at `0x49b2` maps the fixed mode IDs. The Fn+Space handler at
  `0xbc88` cycles the same IDs.
- Static colors are stored at RAM `0x80390..0x8039b` by `0x5106` and restored
  into the active palette by `0x9edc`.
- Breathing colors are stored at RAM `0x803a0..0x803ab` by `0x51a4` and
  restored by `0x8d76`.
- Offline reinspection after the failed reboot test found that startup at
  `0x2400` sets both default-palette flags (`0x8037d`, `0x8037e`) to 1 at
  `0x2490` and `0x2494`. Static checks its flag at `0x9ed6` and selects the
  built-in default when set; Breathing does the equivalent at `0x8d58`.
  This explains why the RAM palettes alone cannot survive controller startup.
- `CC 17` is not a verified save command: its handler copies the report into
  RAM `0x803c0..0x803df`; the delayed path at `0x572e` passes that buffer to
  the same lighting application routine (`0x4f60`). `CC 1E` copies colors
  into the current RAM palette via `0x52ec`. Neither is evidence of a
  nonvolatile commit. These commands were inspected offline, not sent to the
  device. Whether the owner's Toolkit version uses another path or avoids
  controller reset still needs a Windows-side capture and controlled restart
  comparison.
- Speed readback uses a shared field. After mode switching it can reflect the
  previous effect. The app keeps the user's chosen speed per edited mode in
  its cache while reading the active palette from the controller.

Live tests on this laptop verified state readback, all five native mode
selections, and independent test palettes surviving mode switching and closing
and reopening the device handle. The same retention test passed through the
new Rust hardware implementation. Previous palettes and Off were restored.

The release GUI was exercised in an isolated X11 display: selecting the native
Static mode and changing brightness updated the hardware and native cache.
The release binary's `LOQ_RGB_APPLY_SAVED=1` path restored distinct Static and
Breathing palettes and the selected mode, including Off, then exited. These
tests used temporary configuration directories and restored the previous
hardware palettes and Off. All 23 library tests, `cargo check --locked`, and
`cargo clippy --locked --all-targets -- -D warnings` passed.

This establishes retention in the running keyboard controller only. The owner's
December 3 reboot test failed. It does not establish permanent storage, and no
verified nonvolatile-save command has been identified. No flash write or
firmware installation was performed.

For the December 3 investigation, the installed AppImage and `dist` artifact
had identical SHA-256 hashes, and no LOQ/RGB autostart entry was found in the
inspected user/system startup directories. The firmware image was downloaded
again and its hashes matched the earlier evidence. Offline artifacts and the
NDS32 disassembler are retained in `~/.cache/loq-rgb-research/` so a reboot does
not discard the investigation. No keyboard writes were made during this pass.

### Toolkit source comparison after the owner's correction

The supplied repository, `Legion-Toolkit/Legion-Toolkit`, currently says its
source selection omits the main application library and desktop interface. It
does not provide the RGB controller needed to establish the owner's version's
behavior. The original `BartoszCichecki/LenovoLegionToolkit` and the maintained
`LenovoLegionToolkit-Team/LenovoLegionToolkit` sources were inspected separately;
they are comparison sources, not proof of which build the owner used.

Their standard four-zone RGB controller persists profile descriptions through
`RGBKeyboardSettings`, builds a 33-byte `CC 16` report, and writes it with
`HidD_SetFeature`. The original listener also calls the GameZone WMI method
`SetLightControlOwner(1)` before advancing presets. Its power-state listener
reapplies the selected software preset on resume. The ownership call is a
difference from this Linux app, but no inspected code establishes that it
commits colors to nonvolatile memory.

Toolkit has a separate Spectrum profile-writing path. The original device
discovery selects that path for a 960-byte feature-report collection, while
the four-zone path requires a 33-byte collection. These paths must not be
conflated just because both are Lenovo RGB keyboards.

The requested local clones are retained at
`~/.cache/loq-rgb-research/toolkit/linked-repo` and `original-repo`.
All three commits of the supplied repository were inspected; none contains
the missing RGB controller library. The complete original repository shows
`InitRgbKeyboardControllerAsync` restoring the saved preset at startup,
`RGBKeyboardSettings` using `rgb_keyboard.json`, and `ShutdownAsync` releasing
lighting ownership. The attempted Linux save-and-restore implementation was
rejected and removed. The app does not copy Toolkit's Windows-only WMI call
or claim to reproduce its full resident software-profile behavior.

On 2026-12-03, the owner copied the laptop's DSDT to
`~/.cache/loq-rgb-research/loq-dsdt.aml`. ACPICA disassembled the copy locally.
The live GameZone WMI GUID `887B54E3-DDDC-4B2C-8B88-68A26A8835D0`
belongs to ACPI device `PNP0C14:04`, whose path is `\\_SB_.GZFD`.
The DSDT declares GZFD external and does not define its WMI method dispatcher.
The owner subsequently copied all 22 SSDTs to `loq-ssdts.aml`. Every table's
length and checksum validated; individual tables and disassemblies are in
`~/.cache/loq-rgb-research/ssdt-analysis/`. `SSDT04.aml` contains GZFD.
Disassembling that table again with the DSDT as an external-definition source
completed without warnings or errors (`SSDT04-resolved.log`).

The GameZone GUID maps to object ID `AA`, dispatched by `GZFD.WMAA`.
Its method 52 (`0x34`) branch sets `EC0.GZ52` to 1 for APP ownership or 0
for ITE ownership. GZ52 is a single bit at ECMM offset `0x18`, bit 0;
the DSDT defines ECMM as SystemMemory at `0xFE0B0400`. This is an address
description from static analysis, not a recommendation to write raw memory.
The branch takes no palette bytes and contains no explicit save operation.
The light-event handler `_WED(0xD8)` reports the inverse of that flag.
WMAA also has a shared first-call initialization path involving power/thermal
state; invoking it is not necessarily limited to the lighting flag write.

The other named lighting entry point, `GZFD.WMAF`, dispatches current-status
get/set to `GLT1` and `SLT2`. Their RGB-keyboard branches are empty; the
implemented keyboard setter changes KLEN only for the non-RGB branch.
`VPC0.KBLC` likewise operates on keyboard brightness KLEN, not RGB palettes.
The RGBM references in `_Q2D` report the five native mode changes through
notifications. None of these inspected handlers provides an RGB palette
commit operation.

This resolves the ACPI ownership-call question but not reboot persistence.
An EC firmware side effect cannot be ruled out from AML alone, and the
owner's older Toolkit-configured colors remain unexplained. No ownership
call, raw-memory access, speculative hardware write, or firmware flash was
performed. No application change or new persistence fix follows from these
findings.

The remaining discrepancy about hardware retention needs evidence from the
actual Toolkit installation that produced the persistent colors: its installed
version, selected lighting interface,
and a device-scoped USB capture while editing a preset. Use Toolkit instead
of Vantage in the previously proposed capture procedure. A USB capture alone
will not show the separate WMI method invocation.

### Historical validation of the rejected login-restore implementation

All 25 library tests and Clippy with warnings denied passed. The release
binary was tested with HID feature calls intercepted by a process-local
simulator: separate Static and Breathing palettes were restored, unedited
modes were skipped, Off was preserved, failures returned a nonzero exit code,
and the backup stayed unchanged. No test reports reached the keyboard.

An isolated Xvfb GUI test confirmed that editing Static creates the backup
and the autostart entry with the original AppImage path. A real GIO desktop
launcher test verified paths containing spaces and special characters. The
rebuilt AppImage was then launched through the GUI-generated desktop entry
with the same HID simulation; it restored the saved mode and all restore
processes exited. The extracted binary and launcher matched their build
inputs, and the AppImage checksum verified. This validates the packaged
restore route, not an actual reboot or the unexplained older Toolkit presets.

Comparison sources:
- [Supplied repository and source limitations](https://github.com/Legion-Toolkit/Legion-Toolkit#contribution)
- [Original RGB controller](https://github.com/BartoszCichecki/LenovoLegionToolkit/blob/master/LenovoLegionToolkit.Lib/Controllers/RGBKeyboardBacklightController.cs)
- [Original device selection](https://github.com/BartoszCichecki/LenovoLegionToolkit/blob/master/LenovoLegionToolkit.Lib/System/Devices.cs)
- [Original hotkey listener](https://github.com/BartoszCichecki/LenovoLegionToolkit/blob/master/LenovoLegionToolkit.Lib/Listeners/RGBKeyboardBacklightListener.cs)

References are the [Lenovo firmware package](https://support.lenovo.com/us/en/downloads/ds569390-loq-rgb-keyboard-firmware-for-windows-11-64-bit-loq-15irx9)
and the [earlier upstream preset discussion](https://github.com/4JX/L5P-Keyboard-RGB/issues/82).

## Earlier investigation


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

This project uses a systemd user service, not a daemon. The service is `Type=oneshot`, sets `LOQ_RGB_APPLY_SAVED=1`, and starts the normal binary:

```text
Environment=LOQ_RGB_APPLY_SAVED=1
ExecStart=%h/.local/bin/loq-rgb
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

Lenovo Vantage and Lenovo Legion Toolkit both keep the four RGB preset descriptions in software. Legion Toolkit stores them in `rgb_keyboard.json`, and its controller writes the selected description through the same `0xCC 0x16` feature report used by this project. The keyboard reports a profile counter and a light-profile WMI event, but no public command writes the four firmware slots. 

The Linux implementation mirrors the vendor behavior:

- Four app profiles plus Off are persisted in XDG config.
- An ACPI generic-netlink listener subscribes to the `acpi_event` multicast group.
- WMI events with device class `wmi` and bus ID prefix `PNP0C14` advance the app profile when their notify ID matches the Lenovo light-profile GUID (`D320289E-8FEA-41E0-86F9-811D83151B5F`).
- The notify ID is read from `/sys/bus/wmi/devices/*/notify_id`. On the LOQ 15IRX9 it is `0xD8`; older units used `0xE6`/`0xE600`.
- The new profile is applied immediately through the HID feature report.
- The EC's native counter has three on profiles and one off state. The app provides four color profiles plus Off by reapplying its own state after the firmware changes, matching the Vantage/Legion Toolkit ownership model.
- If netlink setup fails, the GUI reports `Fn sync off` and continues normally.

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
