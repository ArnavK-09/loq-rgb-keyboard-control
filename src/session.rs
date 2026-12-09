use libloading::Library;
use std::{
    ffi::{CStr, CString, c_void},
    fs, io,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::OnceLock,
};

type SeatGetActive = unsafe extern "C" fn(
    *const libc::c_char,
    *mut *mut libc::c_char,
    *mut libc::uid_t,
) -> libc::c_int;

struct Login {
    get_active: SeatGetActive,
    _library: Library,
}

impl Login {
    fn open() -> Option<Self> {
        for name in ["libsystemd.so.0", "libelogind.so.0"] {
            if let Ok(library) = unsafe { Library::new(name) }
                && let Ok(function) = unsafe { library.get::<SeatGetActive>(b"sd_seat_get_active") }
            {
                return Some(Self {
                    get_active: *function,
                    _library: library,
                });
            }
        }
        None
    }
}

#[link(name = "libudev.so.1", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn udev_new() -> *mut c_void;
    fn udev_unref(context: *mut c_void) -> *mut c_void;
    fn udev_device_new_from_devnum(
        context: *mut c_void,
        kind: libc::c_char,
        number: libc::dev_t,
    ) -> *mut c_void;
    fn udev_device_get_is_initialized(device: *mut c_void) -> libc::c_int;
    fn udev_device_get_property_value(
        device: *mut c_void,
        key: *const libc::c_char,
    ) -> *const libc::c_char;
    fn udev_device_unref(device: *mut c_void) -> *mut c_void;
}

fn keyboard_seat(path: &Path) -> Result<CString, String> {
    let number = fs::metadata(path)
        .map_err(|error| format!("Cannot inspect {}: {error}", path.display()))?
        .rdev();
    unsafe {
        let context = udev_new();
        if context.is_null() {
            return Err("Cannot open udev".into());
        }
        let device = udev_device_new_from_devnum(context, b'c' as libc::c_char, number);
        if device.is_null() {
            udev_unref(context);
            return Err(format!("udev cannot find {}", path.display()));
        }
        let seat = if udev_device_get_is_initialized(device) <= 0 {
            Err(format!("Waiting for udev to initialize {}", path.display()))
        } else {
            let seat = udev_device_get_property_value(device, c"ID_SEAT".as_ptr());
            Ok(if seat.is_null() {
                c"seat0".into()
            } else {
                CStr::from_ptr(seat).to_owned()
            })
        };
        udev_device_unref(device);
        udev_unref(context);
        seat
    }
}

pub fn keyboard_active(path: &Path) -> Result<bool, String> {
    static LOGIN: OnceLock<Option<Login>> = OnceLock::new();
    let login = LOGIN
        .get_or_init(Login::open)
        .as_ref()
        .ok_or("Cannot check the keyboard seat: logind or elogind is required")?;
    let seat = keyboard_seat(path)?;
    let mut uid = 0;
    let result = unsafe { (login.get_active)(seat.as_ptr(), std::ptr::null_mut(), &mut uid) };
    if result < 0 {
        return Err(format!(
            "Cannot determine the active user on {}: {}",
            seat.to_string_lossy(),
            io::Error::from_raw_os_error(-result)
        ));
    }
    Ok(uid == unsafe { libc::geteuid() })
}
