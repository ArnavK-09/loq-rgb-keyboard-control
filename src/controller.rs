use crate::{
    hardware::{DeviceInfo, HardwareError, Ite8295, discover},
    lighting::LightingState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnavailableKind {
    DeviceNotFound,
    PermissionDenied,
    MalformedResponse,
    Other,
}

impl UnavailableKind {
    fn from_error(error: &HardwareError) -> Self {
        match error {
            HardwareError::DeviceNotFound => Self::DeviceNotFound,
            HardwareError::PermissionDenied { .. } => Self::PermissionDenied,
            HardwareError::MalformedResponse | HardwareError::Read { .. } => {
                Self::MalformedResponse
            }
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ConnectionState {
    Connected(DeviceInfo),
    Unavailable {
        message: String,
        kind: UnavailableKind,
    },
}

pub struct LightingController {
    device: Option<Ite8295>,
    state: ConnectionState,
}

impl LightingController {
    pub fn connect() -> Self {
        match discover() {
            Ok(info) => match Ite8295::open(info.clone()) {
                Ok(device) => {
                    let controller = Self {
                        device: Some(device),
                        state: ConnectionState::Connected(info),
                    };
                    controller.take_ownership();
                    controller
                }
                Err(error) => Self {
                    device: None,
                    state: unavailable(error),
                },
            },
            Err(error) => Self {
                device: None,
                state: unavailable(error),
            },
        }
    }

    pub fn reconnect(&mut self) -> bool {
        match discover() {
            Ok(info) => match Ite8295::open(info.clone()) {
                Ok(device) => {
                    self.device = Some(device);
                    self.state = ConnectionState::Connected(info);
                    self.take_ownership();
                    true
                }
                Err(error) => {
                    self.device = None;
                    self.state = unavailable(error);
                    false
                }
            },
            Err(error) => {
                self.device = None;
                self.state = unavailable(error);
                false
            }
        }
    }

    pub fn take_ownership(&self) {
        #[cfg(target_os = "windows")]
        if self.device.is_some() {
            let _ = crate::light_control::take_ownership();
        }
    }

    pub fn apply(&mut self, state: &LightingState) -> Result<(), HardwareError> {
        let Some(device) = self.device.as_mut() else {
            let message = match &self.state {
                ConnectionState::Unavailable { message, .. } => message.clone(),
                ConnectionState::Connected(_) => "the controller is not open".to_string(),
            };
            return Err(HardwareError::Unavailable { message });
        };
        match device.apply(state) {
            Ok(()) => Ok(()),
            Err(error) => {
                self.state = unavailable(error);
                Err(HardwareError::Unavailable {
                    message: match &self.state {
                        ConnectionState::Unavailable { message, .. } => message.clone(),
                        ConnectionState::Connected(_) => "the controller is not open".to_string(),
                    },
                })
            }
        }
    }

    pub fn state(&self) -> &ConnectionState {
        &self.state
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.state, ConnectionState::Connected(_))
    }

    pub fn device(&self) -> Option<&DeviceInfo> {
        match &self.state {
            ConnectionState::Connected(info) => Some(info),
            ConnectionState::Unavailable { .. } => None,
        }
    }
}

fn unavailable(error: HardwareError) -> ConnectionState {
    ConnectionState::Unavailable {
        kind: UnavailableKind::from_error(&error),
        message: error.to_string(),
    }
}
