use std::{
    env,
    error::Error,
    fs, io,
    path::Path,
    process::{Command, Stdio},
};

use crate::hotkey_lock::HotkeyLock;

pub fn register_appimage() -> Result<(), Box<dyn Error>> {
    let Some(appimage) = env::var_os("APPIMAGE") else {
        return Ok(());
    };
    register_and_launch(
        Path::new(&appimage),
        crate::paths::config_home().map_err(io::Error::other),
        launch_listener,
    )
}

fn register_and_launch(
    appimage: &Path,
    config_home: io::Result<std::path::PathBuf>,
    launch: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), Box<dyn Error>> {
    let registration = config_home.and_then(|home| install_login_restore(appimage, &home));
    let launch = launch(appimage);
    match (registration, launch) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(format!("Could not register login startup: {error}").into()),
        (Ok(()), Err(error)) => Err(format!("Could not launch the background listener: {error}").into()),
        (Err(registration), Err(launch)) => Err(format!("Could not register login startup: {registration}. Could not launch the background listener: {launch}").into()),
    }
}

fn launch_listener(appimage: &Path) -> io::Result<()> {
    if let Some(probe) = HotkeyLock::try_acquire_background()? {
        drop(probe);
        let mut child = Command::new(appimage)
            .env("LOQ_RGB_SYNC", "1")
            .env_remove("LOQ_RGB_APPLY_SAVED")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    Ok(())
}

pub fn install_login_restore(appimage: &Path, config_home: &Path) -> io::Result<()> {
    let appimage = fs::canonicalize(appimage)?;
    if !appimage.is_file() {
        return Err(io::Error::other("The AppImage path is not a file"));
    }
    let appimage = appimage
        .to_str()
        .ok_or_else(|| io::Error::other("The AppImage path is not valid UTF-8"))?;
    fs::create_dir_all(config_home)?;
    let config_home = fs::canonicalize(config_home)?;
    let config_value = config_home
        .to_str()
        .ok_or_else(|| io::Error::other("The configuration path is not valid UTF-8"))?;
    let command = format!(
        "Exec=/usr/bin/env LOQ_RGB_SYNC=1 {} {}",
        exec_argument(&format!("XDG_CONFIG_HOME={config_value}"))?,
        exec_argument(appimage)?,
    );
    let directory = config_home.join("autostart");
    fs::create_dir_all(&directory)?;
    let path = directory.join("loq-rgb-restore.desktop");
    let contents = match fs::read_to_string(&path) {
        Ok(existing) => {
            let mut lines: Vec<_> = existing.split_inclusive('\n').collect();
            let start = lines
                .iter()
                .position(|line| line.trim() == "[Desktop Entry]")
                .ok_or_else(|| io::Error::other("Missing [Desktop Entry] in startup file"))?
                + 1;
            let end = lines[start..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map_or(lines.len(), |offset| start + offset);
            let position = (start..end).find(|&index| {
                lines[index]
                    .split_once('=')
                    .is_some_and(|(key, _)| key.trim() == "Exec")
            });
            let replacement;
            if let Some(index) = position {
                if lines[index].trim_end() == command {
                    return Ok(());
                }
                let ending = &lines[index][lines[index].trim_end_matches(['\r', '\n']).len()..];
                replacement = format!("{command}{ending}");
                lines[index] = &replacement;
            } else {
                let separator = if lines[start - 1].ends_with('\n') {
                    ""
                } else {
                    "\n"
                };
                replacement = format!("{separator}{command}\n");
                lines.insert(start, &replacement);
            }
            lines.concat()
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => format!(
            "[Desktop Entry]\nType=Application\nName=LOQ RGB preset sync\nComment=Restore saved lighting and handle Fn+Space in the background\n{command}\nTerminal=false\nNoDisplay=true\n"
        ),
        Err(error) => return Err(error),
    };
    let temporary = path.with_file_name(format!("loq-rgb-restore.{}.tmp", std::process::id()));
    fs::write(&temporary, contents)?;
    fs::rename(temporary, path)
}

fn exec_argument(value: &str) -> io::Result<String> {
    if value.contains(['\n', '\r', '\t', '\0']) {
        return Err(io::Error::other(
            "The startup path contains control characters",
        ));
    }
    let quoted = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%");
    Ok(format!("\"{}\"", quoted.replace('\\', "\\\\")))
}

#[cfg(test)]
mod tests {
    use super::exec_argument;

    #[test]
    fn registration_failure_still_launches_and_identifies_both_errors() {
        let image = std::env::current_exe().unwrap();
        for fails in [false, true] {
            let mut launched = false;
            let error = super::register_and_launch(&image, Ok(image.clone()), |_| {
                launched = true;
                if fails {
                    Err(std::io::Error::other("spawn failed"))
                } else {
                    Ok(())
                }
            })
            .unwrap_err()
            .to_string();
            assert!(launched && error.contains("register login startup"));
            assert_eq!(error.contains("spawn failed"), fails);
        }
    }

    #[test]
    fn moving_appimage_preserves_disabled_startup() {
        let directory =
            std::env::temp_dir().join(format!("loq-startup-disabled-{}", std::process::id()));
        let autostart = directory.join("autostart");
        std::fs::create_dir_all(&autostart).unwrap();
        let entry = autostart.join("loq-rgb-restore.desktop");
        std::fs::write(
            &entry,
            "[Desktop Entry]\nHidden=true\nX-GNOME-Autostart-enabled=false\nOnlyShowIn=KDE;\n# keep this\nExec=/old/path\n[Desktop Action Test]\nExec=/action\n",
        )
        .unwrap();
        let image = directory.join("new.AppImage");
        std::fs::write(&image, "").unwrap();
        super::install_login_restore(&image, &directory).unwrap();
        let entry = std::fs::read_to_string(entry).unwrap();
        assert!(
            entry.contains("Hidden=true\n") && entry.contains("X-GNOME-Autostart-enabled=false\n")
        );
        assert!(
            entry.contains("OnlyShowIn=KDE;\n# keep this\n")
                && entry.ends_with("[Desktop Action Test]\nExec=/action\n")
        );
        assert!(entry.contains("new.AppImage") && !entry.contains("/old/path"));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn quotes_desktop_exec_paths_without_field_expansion() {
        assert_eq!(
            exec_argument("/apps/LOQ RGB.AppImage").unwrap(),
            "\"/apps/LOQ RGB.AppImage\""
        );
        assert_eq!(exec_argument("%f").unwrap(), "\"%%f\"");
        assert_eq!(
            exec_argument("$x`y`\"z\\").unwrap(),
            "\"\\\\$x\\\\`y\\\\`\\\\\"z\\\\\\\\\""
        );
    }

    #[test]
    fn rejects_desktop_entry_line_injection() {
        for value in [
            "/apps/a\nHidden=true",
            "/apps/a\rb",
            "/apps/a\tb",
            "/apps/a\0b",
        ] {
            assert!(exec_argument(value).is_err());
        }
    }
}
