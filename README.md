<h1 align="center">⌨️ LOQ RGB Control ⌨️</h1>
<h2 align="center">Four-zone RGB lighting for Lenovo LOQ laptops on Linux</h2>

<p align="center">
    <img alt="LOQ RGB Control" width="450" src="https://raw.githubusercontent.com/ArnavK-09/loq-rgb-keyboard-control/main/assets/loq-rgb.svg" />
</p>

> [!NOTE]
>
> **LOQ RGB Control** is a native Linux GUI for the four-zone RGB keyboard found on Lenovo LOQ laptops. It targets the ITE 8295 controller (`048d:c993` on the LOQ 15IRX9) and the wider Lenovo four-zone `0xCC 0x16` HID family. It provides four custom app presets, each with its own effect, colors, brightness, and speed.

## 🌟 Features

- **Four independent zones** — edit left, mid-left, mid-right, and numpad colors separately.
- **Four custom presets plus Off** — choose any supported effect independently for each preset.
- **Hardware effects** — static, breathing, wave-left, wave-right, and hue cycle.
- **Two brightness levels** — the controller exposes low and high only.
- **Live keyboard preview** — full LOQ layout with animated outlines and legends.
- **Fn+Space sync** — cycles Profile 1 → Profile 2 → Profile 3 → Profile 4 → Off while the background listener is running.
- **Saved settings** — presets are stored in `~/.config/loq-rgb/config.json` and the selected preset is restored at login and when the app opens.
- **Background preset sync** — a small listener starts at login and keeps custom Fn+Space cycling available after the window closes. It opens no window.
- **Graceful failures** — missing device, missing udev permission, and write failures are reported in the window.

## 🧰 Tech Stack

| Layer       | Technology                                                   |
| ----------- | ------------------------------------------------------------ |
| Language    | Rust 2024 (MSRV 1.92)                                        |
| UI          | GPUI `gpui-pre` 0.3.14 + GPUI Kit 0.11                       |
| Windowing   | X11 / Wayland (XWayland for native KWin titlebar)            |
| Rendering   | Vulkan / OpenGL                                              |
| Hardware    | Linux hidraw with `HIDIOCSFEATURE` ioctl |
| Discovery   | sysfs (`/sys/class/hidraw`) + HID report-descriptor parsing  |
| Hotkey      | ACPI netlink in the background listener  |
| Config      | `serde` / `serde_json` with atomic file writes               |
| Integration | udev `uaccess` rule; background preset service |
| Packaging   | Cargo release binary and AppImage release asset              |

## ⚙️ How It Works

1. **Discovery** — the app scans `/sys/class/hidraw`, matches vendor `048d` and the supported four-zone product IDs, then parses each report descriptor for the vendor collection `0xFF89` / usage `0x00CC`. This avoids hardcoding a `/dev/hidrawN` number.
2. **Protocol** — lighting is a 33-byte feature report beginning `0xCC 0x16`, containing effect, speed, brightness, four RGB zone triples, and wave-direction flags. Off is sent as effect `0x00` with zero brightness.
3. **State** — each of the four app presets has an independent effect, four zone colors, brightness, and speed. Edits are saved in `$XDG_CONFIG_HOME/loq-rgb/config.json`, or `~/.config/loq-rgb/config.json` by default, and applied immediately. Static and Breathing use custom zone colors; Wave and Hue use firmware rainbow colors.
4. **Hotkey** — a background listener receives the Lenovo Fn+Space ACPI event, reloads the saved configuration, and applies the next custom preset. Duplicate events within 250 ms are ignored. The window follows changes made by the listener and shows its connection status. The window and background process use the same listener. It reads the keyboard’s seat from udev and checks its active user through logind or elogind. If that lookup fails, the window shows the error and automatic lighting pauses until it succeeds. Switching back to your desktop restores your selected preset.
5. **Persistence** — the listener restores the selected preset at login and remains running after the window closes. Presets are saved on disk, not permanently programmed into the controller. Custom cycling is available during your desktop session, including after reboot and login.
6. **Startup** — the AppImage registers `~/.config/autostart/loq-rgb-restore.desktop` with `LOQ_RGB_SYNC=1`. Opening the AppImage also starts the listener if needed. Keep it installed at the registered path; opening it after moving it updates that path and preserves a disabled autostart setting. The source installer provides the equivalent `loq-rgb.service`. `LOQ_RGB_APPLY_SAVED=1` remains available for a single restore-and-exit operation.

## 🛡️ Setup: udev rule

On its first launch, the AppImage requests administrator authentication if the udev rule is missing. It reads the bundled rule before elevation, installs it into `/etc/udev/rules.d/72-loq-rgb.rules`, reloads udev, and refreshes hidraw permissions. This avoids the earlier failure where the elevated process could not read the AppImage mount. Cancelling authentication still opens the app, which reports missing access.

The controller is a hidraw device. Access is granted to the active desktop session with a `uaccess` rule, without adding the user to the broad `input` group.

```bash
sudo install -Dm644 packaging/72-loq-rgb.rules /etc/udev/rules.d/72-loq-rgb.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

The `72-` prefix is intentional: `uaccess` is processed by `73-seat-late.rules`, so the tag must exist before that file runs. A rule named `99-...` is processed too late and receives no ACL.

Log out and back in if the ACL is not applied immediately. Verify the device and ACL with:

```bash
lsusb -d 048d:
ls -l /dev/hidraw*
getfacl /dev/hidraw* 2>/dev/null | grep -A2 user:
```

## 💻 Contributing

> [!TIP]
> Contributions are welcome. If you have a suggestion, bug fix, or new feature idea:

1. **Fork the repository** — use the **Fork** button on the repo page.
2. **Clone your fork**:

   ```bash
   git clone https://github.com/ArnavK-09/loq-rgb-keyboard-control.git
   ```

3. **Create a branch**:

   ```bash
   git checkout -b your-feature-branch
   ```

4. **Make changes** — keep the UI and hardware layers separated.
5. **Commit and push**:

   ```bash
   git commit -m "feat(scope): description"
   git push origin your-feature-branch
   ```

6. **Open a pull request** with a clear description of the change.

## 👤 Author

<table>
  <tbody>
    <tr>
        <td align="center" valign="top" width="14.28%"><a href="https://github.com/ArnavK-09"><img src="https://github.com/ArnavK-09.png?s=100" width="130px;" alt="Arnav K"/></a><br /><a href="https://github.com/ArnavK-09"><h4><b>Arnav K</b></h3></a></td>
    </tr>
  </tbody>
</table>

---

<h2 align="center">📄 License</h2>

<p align="center">
<strong>LOQ RGB Control</strong> is released under the <code>Unlicense</code>. See the <a href="https://github.com/ArnavK-09/loq-rgb-keyboard-control/blob/main/LICENSE">LICENSE</a> file for details.
</p>

---
