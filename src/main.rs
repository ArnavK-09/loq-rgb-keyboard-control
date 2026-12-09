mod app;
mod theme;
mod ui;

use std::{error::Error, process::ExitCode, thread, time::Duration};

use loq_rgb::{
    config::{Config, ConfigError, ConfigTransaction},
    controller::LightingController,
    paths, sync,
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
    if std::env::var("LOQ_RGB_SYNC").is_ok_and(|value| value == "1") {
        return sync::run();
    }
    if std::env::var(APPLY_ENV).is_ok_and(|value| value == "1") {
        return apply_saved();
    }
    app::run()
}

fn apply_saved() -> Result<(), Box<dyn Error>> {
    let path = paths::config_file()?;
    match Config::load(&path) {
        Ok(_) => {}
        Err(ConfigError::NotFound { .. }) => return Ok(()),
        Err(error) => return Err(Box::new(error)),
    };
    let mut controller = LightingController::connect();
    for _ in 0..20 {
        if controller.is_connected() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
        controller.reconnect();
    }
    let transaction = ConfigTransaction::open(&path)?;
    controller.apply(&transaction.config.effective_state())?;
    Ok(())
}
