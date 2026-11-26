mod app;
mod theme;
mod ui;

#[cfg(target_os = "windows")]
mod startup;

use std::{error::Error, path::Path, process::ExitCode};

use clap::{Parser, Subcommand, ValueEnum};

use loq_rgb::{
    config::{Config, ConfigError, PROFILE_COUNT},
    controller::LightingController,
    hardware::{Ite8295, discover, supported_devices},
    hotkey::{self, HotkeyEvent},
    lighting::{Brightness, Effect, Rgb},
    paths,
};

#[derive(Parser)]
#[command(name = "loq-rgb", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Gui,
    ApplySaved,
    Status,
    Hotkey {
        #[arg(long)]
        all: bool,
    },
    #[command(subcommand)]
    Profile(ProfileCommand),
    #[cfg(target_os = "linux")]
    Sync,
    #[cfg(target_os = "windows")]
    InstallStartup,
    #[cfg(target_os = "windows")]
    UninstallStartup,
    #[cfg(target_os = "windows")]
    Diagnose,
}

#[derive(Subcommand)]
enum ProfileCommand {
    List,
    Apply {
        profile: usize,
    },
    Next,
    Color {
        profile: usize,
        zone: usize,
        hex: String,
    },
    Brightness {
        profile: usize,
        value: BrightnessArg,
    },
    Effect {
        profile: usize,
        value: EffectArg,
    },
    Speed {
        profile: usize,
        value: u8,
    },
    Power {
        profile: usize,
        value: PowerArg,
    },
    Name {
        profile: usize,
        name: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum BrightnessArg {
    Low,
    High,
}

#[derive(Clone, Copy, ValueEnum)]
enum EffectArg {
    Static,
    Breath,
    WaveLeft,
    WaveRight,
    Hue,
}

#[derive(Clone, Copy, ValueEnum)]
enum PowerArg {
    On,
    Off,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("loq-rgb: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    match cli.command.unwrap_or(Command::Gui) {
        Command::Gui => app::run(),
        Command::ApplySaved => apply_saved(),
        Command::Status => status(),
        Command::Hotkey { all } => hotkey_test(all),
        Command::Profile(command) => profile_command(command),
        #[cfg(target_os = "linux")]
        Command::Sync => sync_daemon(),
        #[cfg(target_os = "windows")]
        Command::InstallStartup => startup::install(),
        #[cfg(target_os = "windows")]
        Command::UninstallStartup => startup::uninstall(),
        #[cfg(target_os = "windows")]
        Command::Diagnose => diagnose(),
    }
}

fn apply_saved() -> Result<(), Box<dyn Error>> {
    let path = paths::config_file()?;
    let config = load_or_create(&path)?;
    apply_state(&config)?;
    let device = controller_label();
    if config.off {
        println!("Applied off state to {device}");
    } else {
        println!(
            "Applied profile {} (\"{}\") to {device}",
            config.active + 1,
            config.current().name
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn sync_daemon() -> Result<(), Box<dyn Error>> {
    use std::time::{Duration, Instant};

    let _lock = loq_rgb::hotkey_lock::HotkeyLock::acquire_blocking()?;
    let path = paths::config_file()?;
    let config = load_or_create(&path)?;
    let mut controller = LightingController::connect();
    let _ = controller.apply(&config.effective_state());
    println!("LOQ RGB sync: listening for the light-profile key");

    loop {
        let (sender, receiver) = std::sync::mpsc::channel();
        hotkey::spawn(sender);
        let mut last_change: Option<Instant> = None;
        loop {
            match receiver.recv() {
                Ok(HotkeyEvent::Ready) => {}
                Ok(HotkeyEvent::LightProfileChanged) => {
                    let now = Instant::now();
                    if last_change
                        .is_some_and(|last| now.duration_since(last) < Duration::from_millis(250))
                    {
                        continue;
                    }
                    last_change = Some(now);
                    if let Err(error) = advance_and_apply(&path, &mut controller) {
                        eprintln!("LOQ RGB sync: {error}");
                    }
                }
                Ok(HotkeyEvent::Unavailable(error)) => {
                    eprintln!("LOQ RGB sync: {error}");
                    break;
                }
                Ok(HotkeyEvent::AcpiEvent { .. }) => {}
                Err(_) => break,
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(target_os = "linux")]
fn advance_and_apply(
    path: &Path,
    controller: &mut LightingController,
) -> Result<(), Box<dyn Error>> {
    let mut config = load_or_create(path)?;
    config.advance();
    config.save(path)?;
    if !controller.is_connected() {
        controller.reconnect();
    }
    controller.apply(&config.effective_state())?;
    if config.off {
        println!("LOQ RGB sync: off");
    } else {
        println!("LOQ RGB sync: profile {}", config.active + 1);
    }
    Ok(())
}

fn hotkey_test(all: bool) -> Result<(), Box<dyn Error>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    if all {
        hotkey::spawn_verbose(sender);
    } else {
        hotkey::spawn(sender);
    }
    loop {
        match receiver.recv()? {
            HotkeyEvent::Ready => {
                println!("Listening for the Lenovo light-profile event. Press Fn+Space.")
            }
            HotkeyEvent::LightProfileChanged => println!("Light-profile event received."),
            HotkeyEvent::AcpiEvent {
                device_class,
                bus_id,
                event_type,
            } => println!("ACPI event class={device_class} bus={bus_id} type=0x{event_type:04X}"),
            HotkeyEvent::Unavailable(error) => return Err(error.into()),
        }
    }
}

fn profile_command(command: ProfileCommand) -> Result<(), Box<dyn Error>> {
    let path = paths::config_file()?;
    let mut config = load_or_create(&path)?;

    match command {
        ProfileCommand::List => {
            for (index, profile) in config.profiles.iter().enumerate() {
                let marker = if !config.off && index == config.active {
                    "*"
                } else {
                    " "
                };
                println!(
                    "{marker} {}  {:<18}  {:<10}  {:<5}  {}{}{}{}",
                    index + 1,
                    profile.name,
                    profile.state.effect.short_label(),
                    profile.state.brightness.label(),
                    profile.state.zones[0].to_hex(),
                    profile.state.zones[1].to_hex(),
                    profile.state.zones[2].to_hex(),
                    profile.state.zones[3].to_hex()
                );
            }
            if config.off {
                println!("  Lighting is off");
            }
        }
        ProfileCommand::Apply { profile } => {
            let index = profile_index(profile)?;
            config.select(index)?;
            config.save(&path)?;
            apply_state(&config)?;
            println!(
                "Applied profile {} (\"{}\")",
                index + 1,
                config.current().name
            );
        }
        ProfileCommand::Next => {
            let next = config.advance();
            config.save(&path)?;
            apply_state(&config)?;
            match next {
                Some(index) => println!(
                    "Applied profile {} (\"{}\")",
                    index + 1,
                    config.current().name
                ),
                None => println!("Lighting is off"),
            }
        }
        ProfileCommand::Color { profile, zone, hex } => {
            let index = profile_index(profile)?;
            let zone = zone_index(zone)?;
            let color = Rgb::from_hex(&hex).ok_or("Color must be a six-digit hex value")?;
            config.profile_mut(index)?.state.zones[zone] = color;
            save_and_sync(&config, &path, index)?;
            println!(
                "Updated profile {} zone {} to {}",
                index + 1,
                zone + 1,
                color.to_hex()
            );
        }
        ProfileCommand::Brightness { profile, value } => {
            let index = profile_index(profile)?;
            let brightness = match value {
                BrightnessArg::Low => Brightness::Low,
                BrightnessArg::High => Brightness::High,
            };
            config.profile_mut(index)?.state.brightness = brightness;
            save_and_sync(&config, &path, index)?;
            println!(
                "Updated profile {} brightness to {}",
                index + 1,
                brightness.label()
            );
        }
        ProfileCommand::Effect { profile, value } => {
            let index = profile_index(profile)?;
            let effect = match value {
                EffectArg::Static => Effect::Static,
                EffectArg::Breath => Effect::Breath,
                EffectArg::WaveLeft => Effect::WaveLeft,
                EffectArg::WaveRight => Effect::WaveRight,
                EffectArg::Hue => Effect::Hue,
            };
            config.profile_mut(index)?.state.effect = effect;
            save_and_sync(&config, &path, index)?;
            println!("Updated profile {} effect to {}", index + 1, effect.label());
        }
        ProfileCommand::Speed { profile, value } => {
            let index = profile_index(profile)?;
            if !(1..=4).contains(&value) {
                return Err("Speed must be between 1 and 4".into());
            }
            config.profile_mut(index)?.state.speed = value;
            save_and_sync(&config, &path, index)?;
            println!("Updated profile {} speed to {value}", index + 1);
        }
        ProfileCommand::Power { profile, value } => {
            let index = profile_index(profile)?;
            let enabled = matches!(value, PowerArg::On);
            config.profile_mut(index)?.state.enabled = enabled;
            save_and_sync(&config, &path, index)?;
            println!(
                "Updated profile {} power to {}",
                index + 1,
                if enabled { "on" } else { "off" }
            );
        }
        ProfileCommand::Name { profile, name } => {
            let index = profile_index(profile)?;
            let name = name.trim();
            if name.is_empty() {
                return Err("Profile name cannot be empty".into());
            }
            config.profile_mut(index)?.name = name.chars().take(48).collect();
            config.save(&path)?;
            println!("Renamed profile {} to \"{name}\"", index + 1);
        }
    }
    Ok(())
}

fn save_and_sync(config: &Config, path: &Path, edited_index: usize) -> Result<(), Box<dyn Error>> {
    config.save(path)?;
    if config.active == edited_index {
        apply_state(config)?;
    }
    Ok(())
}

fn profile_index(profile: usize) -> Result<usize, Box<dyn Error>> {
    if !(1..=PROFILE_COUNT).contains(&profile) {
        return Err(format!("Profile must be between 1 and {PROFILE_COUNT}").into());
    }
    Ok(profile - 1)
}

fn zone_index(zone: usize) -> Result<usize, Box<dyn Error>> {
    if !(1..=4).contains(&zone) {
        return Err("Zone must be between 1 and 4".into());
    }
    Ok(zone - 1)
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

fn apply_state(config: &Config) -> Result<(), Box<dyn Error>> {
    let mut controller = LightingController::connect();
    controller.apply(&config.effective_state())?;
    Ok(())
}

fn controller_label() -> String {
    let controller = LightingController::connect();
    controller
        .device()
        .map(|info| info.display.clone())
        .unwrap_or_else(|| "the keyboard controller".to_string())
}

fn status() -> Result<(), Box<dyn Error>> {
    let info = discover()?;
    println!("Controller: {} ({})", info.model, info.id_label());
    println!("Device: {}", info.display);
    println!("HID name: {}", info.hid_name);
    match Ite8295::open(info) {
        Ok(device) => {
            match device.read_profile() {
                Ok(profile) => println!("Firmware profile: {profile}"),
                Err(error) => println!("Firmware profile: unavailable ({error})"),
            }
            println!("Access: read/write");
        }
        Err(error) => {
            println!("Access: {error}");
        }
    }
    println!("Supported IDs: {}", supported_ids());
    Ok(())
}

fn supported_ids() -> String {
    supported_devices()
        .iter()
        .map(|(product, _)| format!("{product:04x}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(target_os = "windows")]
fn diagnose() -> Result<(), Box<dyn Error>> {
    let info = discover()?;
    println!("Controller: {} ({})", info.model, info.id_label());
    println!("Device: {}", info.display);
    println!("Path: {}", info.path.display());
    println!("HID name: {}", info.hid_name);
    match Ite8295::open(info) {
        Ok(device) => {
            match device.read_profile() {
                Ok(profile) => println!("Firmware profile: {profile}"),
                Err(error) => println!("Firmware profile: unavailable ({error})"),
            }
            match device.feature_report_length() {
                Some(length) => println!(
                    "Feature report: {length} bytes (expected {})",
                    loq_rgb::hardware::REPORT_LEN
                ),
                None => println!("Feature report: unavailable"),
            }
        }
        Err(error) => println!("Access: {error}"),
    }
    match loq_rgb::light_control::take_ownership() {
        Ok(()) => println!("Light control: software ownership acquired"),
        Err(error) => println!("Light control: {error}"),
    }
    println!("Supported IDs: {}", supported_ids());
    Ok(())
}
