use std::{sync::mpsc::Sender, thread, time::Duration};

use serde::Deserialize;
use wmi::WMIConnection;

use crate::hardware::{Ite8295, discover};

use super::HotkeyEvent;

const WMI_SCOPE: &str = "ROOT\\WMI";
const POLL_INTERVAL: Duration = Duration::from_millis(500);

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
    match listen_wmi(tx) {
        Ok(()) => Ok(()),
        Err(wmi_error) => listen_polling(tx)
            .map_err(|poll_error| format!("{poll_error} (WMI listener: {wmi_error})")),
    }
}

fn listen_wmi(tx: &Sender<HotkeyEvent>) -> Result<(), String> {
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

fn listen_polling(tx: &Sender<HotkeyEvent>) -> Result<(), String> {
    let info = discover().map_err(|error| error.to_string())?;
    let device = Ite8295::open(info).map_err(|error| error.to_string())?;
    let mut last = device.read_profile().ok();
    if tx.send(HotkeyEvent::Ready).is_err() {
        return Ok(());
    }
    loop {
        thread::sleep(POLL_INTERVAL);
        let Ok(profile) = device.read_profile() else {
            continue;
        };
        if last.is_none() {
            last = Some(profile);
            continue;
        }
        if last != Some(profile) {
            last = Some(profile);
            if tx.send(HotkeyEvent::LightProfileChanged).is_err() {
                return Ok(());
            }
        }
    }
}
