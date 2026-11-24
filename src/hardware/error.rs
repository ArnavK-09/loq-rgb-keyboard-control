use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum HardwareError {
    #[cfg(target_os = "linux")]
    #[error(
        "No supported Lenovo four-zone RGB keyboard was found. Run `lsusb -d 048d:` and check that the laptop exposes one of: c955, c963, c965, c973, c975, c983, c984, c985, c993, c994, c995."
    )]
    DeviceNotFound,
    #[cfg(target_os = "windows")]
    #[error(
        "No supported Lenovo four-zone RGB keyboard was found. Open Device Manager and check that a Lenovo HID device exposes one of these product IDs: c955, c963, c965, c973, c975, c983, c984, c985, c993, c994, c995."
    )]
    DeviceNotFound,
    #[cfg(target_os = "linux")]
    #[error(
        "Permission denied while opening {path}. Install the udev rule from packaging/72-loq-rgb.rules and re-login, or run `loq-rgb status` after the rule is active."
    )]
    PermissionDenied { path: PathBuf },
    #[cfg(target_os = "windows")]
    #[error(
        "Permission denied while opening {path}. Close Lenovo Vantage or Legion Toolkit if it is holding the keyboard, then reconnect."
    )]
    PermissionDenied { path: PathBuf },
    #[error("Could not open {path}: {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Could not inspect {path}: {source}")]
    Inspect {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("The keyboard controller rejected the lighting report: {source}")]
    Write {
        #[source]
        source: std::io::Error,
    },
    #[error("The keyboard controller is unavailable: {message}")]
    Unavailable { message: String },
    #[error("The keyboard controller returned a malformed feature report")]
    MalformedResponse,
    #[error("The keyboard controller did not return its current lighting profile: {source}")]
    Read {
        #[source]
        source: std::io::Error,
    },
}
