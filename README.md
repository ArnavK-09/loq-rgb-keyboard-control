<h1 align="center">⌨️ LOQ RGB Control ⌨️</h1>
<h2 align="center">Four-zone RGB lighting for Lenovo LOQ laptops on Linux</h2>

<p align="center">
    <img alt="LOQ RGB Control" width="450" src="https://raw.githubusercontent.com/ArnavK-09/loq-rgb-keyboard-control/main/assets/loq-rgb.svg" />
</p>

<p align="center"><code>v0.0.1</code> · Linux · Rust + GPUI</p>

> [!NOTE]
>
> **LOQ RGB Control** is a native Linux GUI for the four-zone RGB keyboard found on Lenovo LOQ laptops. It targets the ITE 8295 controller (`048d:c993` on the LOQ 15IRX9) and the wider Lenovo four-zone `0xCC 0x16` HID family. There is no CLI and no background daemon: the window owns the keyboard while it is open.

## 🌟 Features

- **Four independent zones** — edit left, mid-left, mid-right, and numpad colors separately.
- **Four profiles plus Off** — select, edit, rename, and persist profiles from the window.
- **Hardware effects** — static, breathing, wave-left, wave-right, and hue cycle.
- **Two brightness levels** — the controller exposes low and high only.
- **Live keyboard preview** — full LOQ layout with animated outlines and legends.
- **Fn+Space sync** — the Lenovo lighting-profile event advances `1 → 2 → 3 → 4 → Off → 1` while the GUI is open.
- **Login restore** — a one-shot systemd user service re-sends the saved state, then exits.
- **No daemon** — no resident listener, no background process.
- **Graceful failures** — missing device, missing udev permission, and malformed responses are reported in the window.

## 🧰 Tech Stack

| Layer | Technology |
| --- | --- |
| Language | Rust 2024 (MSRV 1.92) |
| UI | GPUI `gpui-pre` 0.3.14 + GPUI Kit 0.11 |
| Windowing | X11 / Wayland (XWayland for native KWin titlebar) |
| Rendering | Vulkan / OpenGL |
| Hardware | Linux hidraw with `HIDIOCSFEATURE` / `HIDIOCGFEATURE` ioctls |
| Discovery | sysfs (`/sys/class/hidraw`) + HID report-descriptor parsing |
| Hotkey | ACPI generic netlink (`acpi_event` multicast) |
| Config | `serde` / `serde_json` with atomic file writes |
| Integration | udev `uaccess` rule, systemd user one-shot service |
| Packaging | Cargo release binary and AppImage release asset |

## ⚙️ How It Works

1. **Discovery** — the app scans `/sys/class/hidraw`, matches vendor `048d` and the supported four-zone product IDs, then parses each report descriptor for the vendor collection `0xFF89` / usage `0x00CC`. This avoids hardcoding a `/dev/hidrawN` number.
2. **Protocol** — lighting is a 33-byte feature report beginning `0xCC 0x16`, containing effect, speed, brightness, four RGB zone triples, and wave-direction flags. Off is sent as effect `0x00` with zero brightness.
3. **State** — four profiles plus Off are stored in `~/.config/loq-rgb/config.json`. Every color, brightness, effect, speed, and power change applies immediately and is saved atomically.
4. **Hotkey** — an ACPI generic-netlink listener subscribes to the kernel `acpi_event` group. It reads the Lenovo light-profile WMI notify ID from sysfs (on the LOQ 15IRX9 it is `0xD8`) and advances the app profile on each event. Duplicate events within 250 ms are ignored.
5. **Ownership** — the embedded controller exposes three firmware profiles plus Off, but no public command stores arbitrary custom presets. The app keeps its presets in userspace and re-sends the live report, matching Lenovo Vantage and Legion Toolkit behavior.
6. **Login restore** — a `Type=oneshot` systemd user service runs the binary with `LOQ_RGB_APPLY_SAVED=1`, sends one report, and exits. It is not a daemon.

## 🛡️ Setup: udev rule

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

## 🙋‍♂️ Issues

Found a bug or need help? Open an issue on the [GitHub repository](https://github.com/ArnavK-09/loq-rgb-keyboard-control/issues) with your laptop model, controller ID (`lsusb -d 048d:`), and the exact behavior.

## 👤 Author

<table>
  <tbody>
    <tr>
        <td align="center" valign="top" width="14.28%"><a href="https://github.com/ArnavK-09"><img src="https://github.com/ArnavK-09.png?s=100" width="130px;" alt="Arnav K"/></a><br /><a href="https://github.com/ArnavK-09"><h4><b>Arnav K</b></h3></a></td>
    </tr>
  </tbody>
</table>

## 🛣️ Roadmap

| Task | Status |
| :---: | :---: |
| Four-zone color control | 🟢 |
| Four profiles plus Off | 🟢 |
| Static / breath / wave / hue effects | 🟢 |
| Fn+Space sync while the GUI is open | 🟢 |
| One-shot login restore | 🟢 |
| AppImage release | 🟢 |
| Resident Fn+Space daemon | 🔴 |
| Windows support | 🔴 |
| Per-key / Spectrum controllers | 🔴 |

---

<h2 align="center">📄 License</h2>

<p align="center">
<strong>LOQ RGB Control</strong> is released under the <code>Unlicense</code>. See the <a href="https://github.com/ArnavK-09/loq-rgb-keyboard-control/blob/main/LICENSE">LICENSE</a> file for details.
</p>

---
