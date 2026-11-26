use std::{sync::mpsc::Sender, thread};

use serde::Deserialize;
use wmi::WMIConnection;

use super::HotkeyEvent;

const WMI_SCOPE: &str = "ROOT\\WMI";

#[derive(Deserialize)]
#[serde(rename = "LENOVO_GAMEZONE_LIGHT_PROFILE_CHANGE_EVENT")]
#[serde(rename_all = "PascalCase")]
struct LightProfileEvent {
    #[serde(default)]
    #[allow(dead_code)]
    event_id: Option<u32>,
}

pub fn spawn(tx: Sender<HotkeyEvent>, _verbose: bool) {
    thread::spawn(move || {
        if let Err(error) = listen(&tx) {
            let _ = tx.send(HotkeyEvent::Unavailable(error));
        }
    });
}

fn listen(tx: &Sender<HotkeyEvent>) -> Result<(), String> {
    let connection = WMIConnection::with_namespace_path(WMI_SCOPE)
        .map_err(|error| format!("could not open {WMI_SCOPE}: {error}"))?;
    let events = connection
        .notification::<LightProfileEvent>()
        .map_err(|error| format!("could not subscribe to the Lenovo lighting event: {error}"))?;
    if tx.send(HotkeyEvent::Ready).is_err() {
        return Ok(());
    }
    for event in events {
        match event {
            Ok(_) => {
                if tx.send(HotkeyEvent::LightProfileChanged).is_err() {
                    return Ok(());
                }
            }
            Err(error) => return Err(format!("Lenovo lighting event failed: {error}")),
        }
    }
    Err("The Lenovo lighting event stream ended".to_string())
}
