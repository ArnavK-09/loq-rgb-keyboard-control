mod descriptor;
mod discovery;
mod error;
mod ite8295;
mod products;
mod protocol;

pub use descriptor::supports_lighting_feature_report;
pub use discovery::{DeviceInfo, discover};
pub use error::HardwareError;
pub use ite8295::Ite8295;
pub use products::{VENDOR_ID, model_for, supported_devices};
pub use protocol::{REPORT_ID, REPORT_LEN, report};
