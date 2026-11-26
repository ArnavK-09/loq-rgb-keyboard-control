mod app;
mod theme;
mod ui;

use std::{error::Error, path::Path, process::ExitCode};

use loq_rgb::{
    config::{Config, ConfigError},
    controller::LightingController,
    paths,
};

const APPLY_ENV: &str = "LOQ_RGB_APPLY_SAVED";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("loq-rgb: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    if std::env::var(APPLY_ENV).is_ok_and(|value| value == "1") {
        return apply_saved();
    }
    app::run()
}

fn apply_saved() -> Result<(), Box<dyn Error>> {
    let path = paths::config_file()?;
    let config = load_or_create(&path)?;
    let mut controller = LightingController::connect();
    controller.apply(&config.effective_state())?;
    Ok(())
}

fn load_or_create(path: &Path) -> Result<Config, Box<dyn Error>> {
    match Config::load(path) {
        Ok(config) => Ok(config),
        Err(ConfigError::NotFound { .. }) => {
            let config = Config::default();
            config.save(path)?;
            Ok(config)
        }
        Err(error) => Err(Box::new(error)),
    }
}
