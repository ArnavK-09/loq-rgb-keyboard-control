mod linux;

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
    linux::spawn(tx, false);
}

pub fn spawn_verbose(tx: Sender<HotkeyEvent>) {
    linux::spawn(tx, true);
}
