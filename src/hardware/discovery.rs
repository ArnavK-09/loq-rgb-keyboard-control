use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{
    HardwareError,
    descriptor::supports_lighting_feature_report,
    products::{VENDOR_ID, model_for},
};

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub path: PathBuf,
    pub display: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub model: &'static str,
    pub hid_name: String,
}

impl DeviceInfo {
    pub fn id_label(&self) -> String {
        format!("{:04x}:{:04x}", self.vendor_id, self.product_id)
    }
}

pub fn discover() -> Result<DeviceInfo, HardwareError> {
    discover_in(Path::new("/sys/class/hidraw"))
}

fn discover_in(root: &Path) -> Result<DeviceInfo, HardwareError> {
    let mut entries = fs::read_dir(root)
        .map_err(|source| HardwareError::Inspect {
            path: root.to_path_buf(),
            source,
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    entries.sort();

    for sysfs_path in entries {
        let Some(name) = sysfs_path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.starts_with("hidraw") {
            continue;
        }

        let device_dir = sysfs_path.join("device");
        let uevent = match fs::read_to_string(device_dir.join("uevent")) {
            Ok(uevent) => uevent,
            Err(_) => continue,
        };
        let Some((vendor_id, product_id)) = parse_hid_id(&uevent) else {
            continue;
        };
        if vendor_id != VENDOR_ID {
            continue;
        }
        let Some(model) = model_for(product_id) else {
            continue;
        };
        let descriptor = match fs::read(device_dir.join("report_descriptor")) {
            Ok(descriptor) => descriptor,
            Err(_) => continue,
        };
        if !supports_lighting_feature_report(&descriptor) {
            continue;
        }

        let hid_name = uevent
            .lines()
            .find_map(|line| line.strip_prefix("HID_NAME="))
            .unwrap_or("ITE RGB keyboard")
            .to_string();
        let display = format!("/dev/{name}");

        return Ok(DeviceInfo {
            path: PathBuf::from("/dev").join(name),
            display,
            vendor_id,
            product_id,
            model,
            hid_name,
        });
    }

    Err(HardwareError::DeviceNotFound)
}

fn parse_hid_id(uevent: &str) -> Option<(u16, u16)> {
    let value = uevent
        .lines()
        .find_map(|line| line.strip_prefix("HID_ID="))?;
    let mut parts = value.split(':');
    let _bus = parts.next()?;
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
    let product = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some((vendor as u16, product as u16))
}

#[cfg(test)]
mod tests {
    use super::parse_hid_id;

    #[test]
    fn parses_sysfs_hid_identity() {
        let uevent =
            "DRIVER=hid-generic\nHID_ID=0003:0000048D:0000C993\nHID_NAME=ITE Device(8295)\n";
        assert_eq!(parse_hid_id(uevent), Some((0x048d, 0xc993)));
    }

    #[test]
    fn rejects_missing_identity() {
        assert_eq!(parse_hid_id("DRIVER=hid-generic\n"), None);
    }
}
