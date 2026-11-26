use std::{ffi::c_void, io, mem, path::PathBuf};

use windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA,
                SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
                SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
                SetupDiGetDeviceInterfaceDetailW,
            },
            HumanInterfaceDevice::{
                HIDD_ATTRIBUTES, HIDP_CAPS, HidD_FreePreparsedData, HidD_GetAttributes,
                HidD_GetFeature, HidD_GetHidGuid, HidD_GetPreparsedData, HidD_GetProductString,
                HidD_SetFeature, HidP_GetCaps, PHIDP_PREPARSED_DATA,
            },
        },
        Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
    },
    core::PCWSTR,
};

use crate::lighting::LightingState;

use super::{
    HardwareError,
    products::{VENDOR_ID, model_for},
    protocol,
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
    let guid = unsafe { HidD_GetHidGuid() };
    let list = unsafe {
        SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .map_err(|error| HardwareError::Inspect {
            path: PathBuf::from("HID device interfaces"),
            source: win32_io_error(error),
        })?
    };
    let list = SetupDiList(list);

    let mut preferred = None;
    let mut fallback = None;
    let mut denied = None;
    let mut index = 0u32;
    loop {
        let mut interface: SP_DEVICE_INTERFACE_DATA = unsafe { mem::zeroed() };
        interface.cbSize = mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        if unsafe { SetupDiEnumDeviceInterfaces(list.0, None, &guid, index, &mut interface) }
            .is_err()
        {
            break;
        }
        index += 1;
        let Some(path) = device_interface_path(list.0, &interface) else {
            continue;
        };
        let handle = match open_handle(&path) {
            Ok(handle) => handle,
            Err(error) => {
                if error.kind() == io::ErrorKind::PermissionDenied {
                    denied = Some(PathBuf::from(&path));
                }
                continue;
            }
        };
        let mut attributes = HIDD_ATTRIBUTES {
            Size: mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..unsafe { mem::zeroed() }
        };
        let matched = unsafe { HidD_GetAttributes(handle, &mut attributes) }
            && attributes.VendorID == VENDOR_ID
            && model_for(attributes.ProductID).is_some();
        if !matched {
            unsafe {
                let _ = CloseHandle(handle);
            }
            continue;
        }
        let product = product_string(handle);
        let model = model_for(attributes.ProductID).unwrap_or("Lenovo four-zone");
        let info = DeviceInfo {
            path: PathBuf::from(&path),
            display: product
                .clone()
                .unwrap_or_else(|| format!("{model} ({path})")),
            vendor_id: attributes.VendorID,
            product_id: attributes.ProductID,
            model,
            hid_name: product.unwrap_or_else(|| model.to_string()),
        };
        let lighting_collection =
            feature_report_length(handle) == Some(protocol::REPORT_LEN as u16);
        let responds = !lighting_collection && probe(handle);
        unsafe {
            let _ = CloseHandle(handle);
        }
        if lighting_collection {
            return Ok(info);
        }
        if responds && preferred.is_none() {
            preferred = Some(info.clone());
        }
        if fallback.is_none() {
            fallback = Some(info);
        }
    }

    if let Some(info) = preferred {
        return Ok(info);
    }
    if let Some(info) = fallback {
        return Ok(info);
    }
    if let Some(path) = denied {
        return Err(HardwareError::PermissionDenied { path });
    }
    Err(HardwareError::DeviceNotFound)
}

pub struct Ite8295 {
    handle: HANDLE,
}

impl Ite8295 {
    pub fn open(info: DeviceInfo) -> Result<Self, HardwareError> {
        let handle = open_handle(&info.path.to_string_lossy()).map_err(|source| {
            if source.kind() == io::ErrorKind::PermissionDenied {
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
        Ok(Self { handle })
    }

    pub fn apply(&mut self, state: &LightingState) -> Result<(), HardwareError> {
        let payload = protocol::report(state);
        let ok = unsafe {
            HidD_SetFeature(
                self.handle,
                payload.as_ptr().cast::<c_void>(),
                payload.len() as u32,
            )
        };
        if !ok {
            return Err(HardwareError::Write {
                source: io::Error::last_os_error(),
            });
        }
        Ok(())
    }

    pub fn read_profile(&self) -> Result<u8, HardwareError> {
        let mut payload = [0u8; protocol::REPORT_LEN];
        payload[0] = protocol::REPORT_ID;
        let ok = unsafe {
            HidD_GetFeature(
                self.handle,
                payload.as_mut_ptr().cast::<c_void>(),
                payload.len() as u32,
            )
        };
        if !ok {
            return Err(HardwareError::Read {
                source: io::Error::last_os_error(),
            });
        }
        if payload[0] != protocol::REPORT_ID {
            return Err(HardwareError::MalformedResponse);
        }
        Ok(payload[1])
    }

    pub fn feature_report_length(&self) -> Option<u16> {
        feature_report_length(self.handle)
    }
}

impl Drop for Ite8295 {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

struct SetupDiList(HDEVINFO);

impl Drop for SetupDiList {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

fn win32_io_error(error: windows::core::Error) -> io::Error {
    let code = (error.code().0 as u32) & 0xffff;
    io::Error::from_raw_os_error(code as i32)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_handle(path: &str) -> io::Result<HANDLE> {
    let wide_path = wide(path);
    unsafe {
        CreateFileW(
            PCWSTR(wide_path.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .map_err(win32_io_error)
    }
}

fn device_interface_path(hdev: HDEVINFO, interface: &SP_DEVICE_INTERFACE_DATA) -> Option<String> {
    unsafe {
        let mut required = 0u32;
        let _ =
            SetupDiGetDeviceInterfaceDetailW(hdev, interface, None, 0, Some(&mut required), None);
        if required == 0 {
            return None;
        }
        let mut buffer = vec![0u8; required as usize];
        let detail = buffer
            .as_mut_ptr()
            .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        (*detail).cbSize = mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        SetupDiGetDeviceInterfaceDetailW(hdev, interface, Some(detail), required, None, None)
            .ok()?;
        let start = std::ptr::addr_of_mut!((*detail).DevicePath).cast::<u16>();
        let max = buffer.len().saturating_sub(4) / 2;
        let mut length = 0usize;
        while length < max && *start.add(length) != 0 {
            length += 1;
        }
        let units = std::slice::from_raw_parts(start, length);
        Some(String::from_utf16_lossy(units))
    }
}

fn product_string(handle: HANDLE) -> Option<String> {
    let mut buffer = [0u16; 128];
    let ok = unsafe {
        HidD_GetProductString(
            handle,
            buffer.as_mut_ptr().cast::<c_void>(),
            (buffer.len() * 2) as u32,
        )
    };
    if !ok {
        return None;
    }
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    let value = String::from_utf16_lossy(&buffer[..length]);
    (!value.is_empty()).then_some(value)
}

fn feature_report_length(handle: HANDLE) -> Option<u16> {
    let mut preparsed = PHIDP_PREPARSED_DATA::default();
    if !unsafe { HidD_GetPreparsedData(handle, &mut preparsed) } {
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let status = unsafe { HidP_GetCaps(preparsed, &mut caps) };
    unsafe {
        let _ = HidD_FreePreparsedData(preparsed);
    }
    (status.0 >= 0).then_some(caps.FeatureReportByteLength)
}

fn probe(handle: HANDLE) -> bool {
    let mut payload = [0u8; protocol::REPORT_LEN];
    payload[0] = protocol::REPORT_ID;
    let ok = unsafe {
        HidD_GetFeature(
            handle,
            payload.as_mut_ptr().cast::<c_void>(),
            payload.len() as u32,
        )
    };
    ok && payload[0] == protocol::REPORT_ID
}
