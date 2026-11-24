use std::{env, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathError {
    #[cfg(target_os = "linux")]
    #[error("No configuration directory is available. Set HOME or XDG_CONFIG_HOME.")]
    NoConfigDirectory,
    #[cfg(target_os = "windows")]
    #[error("No configuration directory is available. Set APPDATA or USERPROFILE.")]
    NoConfigDirectory,
}

#[cfg(target_os = "linux")]
pub fn config_directory() -> Result<PathBuf, PathError> {
    if let Some(path) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(path).join("loq-rgb"));
    }
    if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(home).join(".config").join("loq-rgb"));
    }
    Err(PathError::NoConfigDirectory)
}

#[cfg(target_os = "windows")]
pub fn config_directory() -> Result<PathBuf, PathError> {
    if let Some(path) = env::var_os("APPDATA").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(path).join("loq-rgb"));
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(profile)
            .join("AppData")
            .join("Roaming")
            .join("loq-rgb"));
    }
    Err(PathError::NoConfigDirectory)
}

pub fn config_file() -> Result<PathBuf, PathError> {
    Ok(config_directory()?.join("config.json"))
}
