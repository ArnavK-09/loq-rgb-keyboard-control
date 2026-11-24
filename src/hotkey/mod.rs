#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub enum HotkeyEvent {
    Ready,
    LightProfileChanged,
    AcpiEvent {
        device_class: String,
        bus_id: String,
        event_type: u32,
    },
    Unavailable(String),
}

pub fn spawn(tx: Sender<HotkeyEvent>) {
    platform_spawn(tx, false);
}

pub fn spawn_verbose(tx: Sender<HotkeyEvent>) {
    platform_spawn(tx, true);
}

#[cfg(target_os = "linux")]
fn platform_spawn(tx: Sender<HotkeyEvent>, verbose: bool) {
    linux::spawn(tx, verbose);
}

#[cfg(target_os = "windows")]
fn platform_spawn(tx: Sender<HotkeyEvent>, verbose: bool) {
    windows::spawn(tx, verbose);
}
