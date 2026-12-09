use std::{env, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathError {
    #[error("No configuration directory is available. Set HOME or XDG_CONFIG_HOME.")]
    NoConfigDirectory,
}

pub fn config_home() -> Result<PathBuf, PathError> {
    if let Some(path) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(home).join(".config"));
    }
    Err(PathError::NoConfigDirectory)
}

pub fn config_directory() -> Result<PathBuf, PathError> {
    Ok(config_home()?.join("loq-rgb"))
}

pub fn config_file() -> Result<PathBuf, PathError> {
    Ok(config_directory()?.join("config.json"))
}
