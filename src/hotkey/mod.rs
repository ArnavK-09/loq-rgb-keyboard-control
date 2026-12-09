mod linux;

use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub enum HotkeyEvent {
    Ready,
    LightProfileChanged,
    Unavailable(String),
}

pub fn spawn(tx: Sender<HotkeyEvent>) {
    linux::spawn(tx);
}
