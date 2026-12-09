mod descriptor;
mod discovery;
mod error;
mod ite8295;
mod products;
mod protocol;

pub use discovery::{DeviceInfo, discover};
pub use error::HardwareError;
pub use ite8295::Ite8295;
