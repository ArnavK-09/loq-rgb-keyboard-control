use std::{
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::fd::AsRawFd,
};

use crate::lighting::LightingState;

use super::{HardwareError, discovery::DeviceInfo, protocol};

const HIDIOC_DIRECTION: u32 = 3;
const HIDIOC_TYPE: u32 = b'H' as u32;
const HIDIOCSFEATURE_NR: u32 = 0x06;
const HIDIOCGFEATURE_NR: u32 = 0x07;
const IOC_NRSHIFT: u32 = 0;
const IOC_TYPESHIFT: u32 = 8;
const IOC_SIZESHIFT: u32 = 16;
const IOC_DIRSHIFT: u32 = 30;

pub struct Ite8295 {
    file: File,
}

impl Ite8295 {
    pub fn open(info: DeviceInfo) -> Result<Self, HardwareError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&info.path)
            .map_err(|source| {
                if source.kind() == ErrorKind::PermissionDenied {
                    HardwareError::PermissionDenied {
                        path: info.path.clone(),
                    }
                } else {
                    HardwareError::Open {
                        path: info.path.clone(),
                        source,
                    }
                }
            })?;
        Ok(Self { file })
    }

    pub fn apply(&mut self, state: &LightingState) -> Result<(), HardwareError> {
        let payload = protocol::report(state);
        let request = hid_ioc(HIDIOC_DIRECTION, HIDIOCSFEATURE_NR, payload.len());
        let result = unsafe {
            libc::ioctl(
                self.file.as_raw_fd(),
                request as libc::c_ulong,
                payload.as_ptr(),
            )
        };
        if result < 0 {
            return Err(HardwareError::Write {
                source: std::io::Error::last_os_error(),
            });
        }
        Ok(())
    }

    pub fn read_profile(&self) -> Result<u8, HardwareError> {
        let mut payload = [0u8; protocol::REPORT_LEN];
        payload[0] = protocol::REPORT_ID;
        let request = hid_ioc(HIDIOC_DIRECTION, HIDIOCGFEATURE_NR, payload.len());
        let result = unsafe {
            libc::ioctl(
                self.file.as_raw_fd(),
                request as libc::c_ulong,
                payload.as_mut_ptr(),
            )
        };
        if result < 0 {
            return Err(HardwareError::Read {
                source: std::io::Error::last_os_error(),
            });
        }
        if result < 2 || payload[0] != protocol::REPORT_ID {
            return Err(HardwareError::MalformedResponse);
        }
        Ok(payload[1])
    }
}

fn hid_ioc(direction: u32, number: u32, length: usize) -> u32 {
    (direction << IOC_DIRSHIFT)
        | ((length as u32) << IOC_SIZESHIFT)
        | (HIDIOC_TYPE << IOC_TYPESHIFT)
        | (number << IOC_NRSHIFT)
}

#[cfg(test)]
mod tests {
    use super::{HIDIOC_DIRECTION, HIDIOCGFEATURE_NR, HIDIOCSFEATURE_NR, hid_ioc};

    #[test]
    fn builds_linux_hidraw_ioctl_requests() {
        assert_eq!(hid_ioc(HIDIOC_DIRECTION, HIDIOCSFEATURE_NR, 33), 0xc0214806);
        assert_eq!(hid_ioc(HIDIOC_DIRECTION, HIDIOCGFEATURE_NR, 33), 0xc0214807);
    }
}
