mod descriptor;
mod error;
mod products;
mod protocol;

#[cfg(target_os = "linux")]
mod discovery;
#[cfg(target_os = "linux")]
mod ite8295;

#[cfg(target_os = "windows")]
mod windows;

pub use descriptor::supports_lighting_feature_report;
pub use error::HardwareError;
pub use products::{VENDOR_ID, model_for, supported_devices};
pub use protocol::{REPORT_ID, REPORT_LEN, report};

#[cfg(target_os = "linux")]
pub use discovery::{DeviceInfo, discover};
#[cfg(target_os = "linux")]
pub use ite8295::Ite8295;

#[cfg(target_os = "windows")]
pub use windows::{DeviceInfo, Ite8295, discover};
