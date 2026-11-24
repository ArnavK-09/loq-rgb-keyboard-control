use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::lighting::{Brightness, Effect, LightingState, Rgb};

pub const CONFIG_VERSION: u32 = 4;
pub const PROFILE_COUNT: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub state: LightingState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub off: bool,
    #[serde(default = "factory_profiles")]
    pub profiles: [Profile; PROFILE_COUNT],
    #[serde(default, alias = "state", alias = "working", skip_serializing)]
    legacy_state: Option<LightingState>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Configuration file {path} was not found")]
    NotFound { path: PathBuf },
    #[error("Could not read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Could not write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Configuration file {path} is not valid JSON: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("Could not create {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Profile index must be between 1 and 4")]
    InvalidProfile,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            active: 0,
            off: false,
            profiles: factory_profiles(),
            legacy_state: None,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Err(ConfigError::NotFound {
                    path: path.to_path_buf(),
                });
            }
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        let mut config: Self =
            serde_json::from_slice(&bytes).map_err(|source| ConfigError::Parse {
                path: path.to_path_buf(),
                source,
            })?;
        config.normalize();
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::CreateDirectory {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        })?;
        let temporary = path.with_extension("json.tmp");
        let mut file = File::create(&temporary).map_err(|source| ConfigError::Write {
            path: temporary.clone(),
            source,
        })?;
        file.write_all(&json).map_err(|source| ConfigError::Write {
            path: temporary.clone(),
            source,
        })?;
        drop(file);
        fs::rename(&temporary, path).map_err(|source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        })
    }

    pub fn normalize(&mut self) {
        if self.version < CONFIG_VERSION
            && let Some(state) = self.legacy_state.take()
        {
            self.profiles[0].state = state.normalized();
            self.active = 0;
        }
        self.version = CONFIG_VERSION;
        self.active = self.active.min(PROFILE_COUNT - 1);
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            if profile.name.trim().is_empty() {
                profile.name = format!("Profile {}", index + 1);
            }
            profile.state = profile.state.normalized();
        }
    }

    pub fn current(&self) -> &Profile {
        &self.profiles[self.active]
    }

    pub fn current_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.active]
    }

    pub fn state(&self) -> &LightingState {
        &self.current().state
    }

    pub fn state_mut(&mut self) -> &mut LightingState {
        &mut self.current_mut().state
    }

    pub fn effective_state(&self) -> LightingState {
        let mut state = self.current().state;
        if self.off {
            state.enabled = false;
        }
        state
    }

    pub fn select(&mut self, index: usize) -> Result<(), ConfigError> {
        if index >= PROFILE_COUNT {
            return Err(ConfigError::InvalidProfile);
        }
        self.active = index;
        self.off = false;
        Ok(())
    }

    pub fn advance(&mut self) -> Option<usize> {
        if self.off {
            self.off = false;
            self.active = 0;
            return Some(0);
        }
        if self.active + 1 < PROFILE_COUNT {
            self.active += 1;
            Some(self.active)
        } else {
            self.off = true;
            None
        }
    }

    pub fn profile(&self, index: usize) -> Result<&Profile, ConfigError> {
        self.profiles.get(index).ok_or(ConfigError::InvalidProfile)
    }

    pub fn profile_mut(&mut self, index: usize) -> Result<&mut Profile, ConfigError> {
        self.profiles
            .get_mut(index)
            .ok_or(ConfigError::InvalidProfile)
    }

    pub fn set_zone(&mut self, zone: usize, color: Rgb) {
        self.off = false;
        self.state_mut().zones[zone] = color;
    }

    pub fn set_brightness(&mut self, brightness: Brightness) {
        self.off = false;
        self.state_mut().brightness = brightness;
    }

    pub fn set_effect(&mut self, effect: Effect) {
        self.off = false;
        self.state_mut().effect = effect;
    }

    pub fn set_speed(&mut self, speed: u8) {
        self.off = false;
        self.state_mut().speed = speed.clamp(1, 4);
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.state_mut().enabled = enabled;
    }
}

fn factory_profiles() -> [Profile; PROFILE_COUNT] {
    [
        Profile {
            name: "Profile 1".to_string(),
            state: LightingState {
                zones: [
                    Rgb::new(0x1a, 0xd8, 0x6e),
                    Rgb::new(0x21, 0xc7, 0xb8),
                    Rgb::new(0x9b, 0x6b, 0xff),
                    Rgb::new(0xff, 0x6b, 0xb5),
                ],
                brightness: Brightness::Low,
                effect: Effect::Static,
                speed: 1,
                enabled: true,
            },
        },
        Profile {
            name: "Profile 2".to_string(),
            state: LightingState {
                zones: [Rgb::new(0xff, 0x2d, 0x2d); 4],
                brightness: Brightness::Low,
                effect: Effect::Static,
                speed: 1,
                enabled: true,
            },
        },
        Profile {
            name: "Profile 3".to_string(),
            state: LightingState {
                zones: [Rgb::new(0xff, 0xff, 0xff); 4],
                brightness: Brightness::Low,
                effect: Effect::Breath,
                speed: 1,
                enabled: true,
            },
        },
        Profile {
            name: "Profile 4".to_string(),
            state: LightingState {
                zones: [Rgb::new(0xff, 0xff, 0xff); 4],
                brightness: Brightness::Low,
                effect: Effect::Hue,
                speed: 1,
                enabled: true,
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::lighting::{Brightness, Effect, Rgb};

    use super::{Config, ConfigError, PROFILE_COUNT};

    #[test]
    fn default_config_has_four_profiles() {
        let config = Config::default();
        assert_eq!(config.profiles.len(), PROFILE_COUNT);
        assert_eq!(config.current().name, "Profile 1");
        assert_eq!(config.state().effect, Effect::Static);
    }

    #[test]
    fn cycle_wraps_and_selects_profiles() {
        let mut config = Config::default();
        assert_eq!(config.advance(), Some(1));
        assert_eq!(config.advance(), Some(2));
        assert_eq!(config.advance(), Some(3));
        assert_eq!(config.advance(), None);
        assert!(config.off);
        assert_eq!(config.advance(), Some(0));
        assert!(!config.off);
        assert!(config.select(2).is_ok());
        assert_eq!(config.active, 2);
        assert!(config.select(4).is_err());
    }

    #[test]
    fn round_trips_through_disk() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("loq-rgb-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut config = Config::default();
        config.set_effect(Effect::Breath);
        config.set_speed(4);
        config.set_zone(0, Rgb::new(1, 2, 3));
        config.save(&path)?;
        let loaded = Config::load(&path)?;
        assert_eq!(loaded.state().effect, Effect::Breath);
        assert_eq!(loaded.state().speed, 4);
        assert_eq!(loaded.state().zones[0], Rgb::new(1, 2, 3));
        assert_eq!(loaded.profiles.len(), PROFILE_COUNT);
        let _ = fs::remove_dir_all(dir);
        Ok(())
    }

    #[test]
    fn reads_legacy_state_into_first_profile() -> Result<(), Box<dyn std::error::Error>> {
        let state = crate::lighting::LightingState::default();
        let json = serde_json::json!({
            "version": 2,
            "working": state
        });
        let mut config: Config = serde_json::from_value(json)?;
        config.normalize();
        assert_eq!(config.active, 0);
        assert_eq!(config.state(), &state.normalized());
        Ok(())
    }

    #[test]
    fn missing_file_is_reported() {
        let path = std::env::temp_dir().join("loq-rgb-does-not-exist.json");
        assert!(matches!(
            Config::load(&path),
            Err(ConfigError::NotFound { .. })
        ));
    }

    #[test]
    fn off_state_is_effective_and_cycles_back_to_profile_one() {
        let mut config = Config {
            off: true,
            ..Config::default()
        };
        assert!(!config.effective_state().enabled);
        assert_eq!(config.advance(), Some(0));
        assert!(!config.off);
        assert!(config.effective_state().enabled);
    }

    #[test]
    fn profile_state_is_editable() {
        let mut config = Config::default();
        assert!(config.select(1).is_ok());
        config.set_brightness(Brightness::High);
        config.set_zone(2, Rgb::new(4, 5, 6));
        assert_eq!(config.state().brightness, Brightness::High);
        assert_eq!(config.profiles[1].state.zones[2], Rgb::new(4, 5, 6));
    }
}
