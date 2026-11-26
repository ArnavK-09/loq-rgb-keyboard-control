use std::io;

#[cfg(target_os = "linux")]
use std::{fs, fs::File, os::fd::AsRawFd, path::PathBuf, thread, time::Duration};

#[cfg(target_os = "linux")]
pub struct HotkeyLock {
    file: File,
}

#[cfg(target_os = "linux")]
impl HotkeyLock {
    pub fn try_acquire() -> io::Result<Option<Self>> {
        let path = lock_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if result == 0 {
            Ok(Some(Self { file }))
        } else {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::WouldBlock {
                Ok(None)
            } else {
                Err(error)
            }
        }
    }

    pub fn acquire_blocking() -> io::Result<Self> {
        loop {
            if let Some(lock) = Self::try_acquire()? {
                return Ok(lock);
            }
            thread::sleep(Duration::from_millis(500));
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for HotkeyLock {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

#[cfg(target_os = "linux")]
fn lock_path() -> io::Result<PathBuf> {
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(runtime).join("loq-rgb-hotkey.lock"));
    }
    let directory = crate::paths::config_directory()
        .map_err(|error| io::Error::new(io::ErrorKind::NotFound, error.to_string()))?;
    Ok(directory.join("hotkey.lock"))
}

#[cfg(not(target_os = "linux"))]
pub struct HotkeyLock;

#[cfg(not(target_os = "linux"))]
impl HotkeyLock {
    pub fn try_acquire() -> io::Result<Option<Self>> {
        Ok(Some(Self))
    }

    pub fn acquire_blocking() -> io::Result<Self> {
        Ok(Self)
    }
}
