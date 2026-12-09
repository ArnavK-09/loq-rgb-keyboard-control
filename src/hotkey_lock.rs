use std::{fs, fs::File, io, os::fd::AsRawFd, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FnSyncState {
    Starting,
    Ready,
    Unsaved(String),
    Unavailable(String),
}

pub struct HotkeyLock {
    file: File,
}

impl HotkeyLock {
    pub fn try_acquire() -> io::Result<Option<Self>> {
        let lock = Self::acquire("loq-rgb-hotkey.lock")?;
        if let Some(owner) = &lock {
            owner.publish(&FnSyncState::Starting);
        }
        Ok(lock)
    }

    pub fn publish(&self, state: &FnSyncState) {
        use std::os::unix::fs::FileExt;
        let warning;
        let message = match state {
            FnSyncState::Unsaved(error) => {
                warning = format!("unsaved {error}");
                &warning
            }
            FnSyncState::Ready => "ready",
            FnSyncState::Starting => "",
            FnSyncState::Unavailable(error) => error,
        };
        if let Err(error) = self
            .file
            .set_len(0)
            .and_then(|()| self.file.write_all_at(message.as_bytes(), 0))
        {
            eprintln!("loq-rgb: cannot publish hotkey status: {error}");
        }
    }

    pub fn status() -> FnSyncState {
        use std::io::Read;
        let result = (|| -> io::Result<FnSyncState> {
            let mut file = File::open(lock_path("loq-rgb-hotkey.lock")?)?;
            match file.try_lock_shared() {
                Ok(()) => {
                    return Ok(FnSyncState::Unavailable(
                        "The Fn+Space listener is stopped".into(),
                    ));
                }
                Err(std::fs::TryLockError::WouldBlock) => (),
                Err(std::fs::TryLockError::Error(error)) => return Err(error),
            }
            let mut message = String::new();
            file.read_to_string(&mut message)?;
            Ok(match message.as_str() {
                "ready" => FnSyncState::Ready,
                "" => FnSyncState::Starting,
                _ => match message.strip_prefix("unsaved ") {
                    Some(error) => FnSyncState::Unsaved(error.to_owned()),
                    None => FnSyncState::Unavailable(message),
                },
            })
        })();
        result.unwrap_or_else(|error| FnSyncState::Unavailable(error.to_string()))
    }

    pub fn try_acquire_background() -> io::Result<Option<Self>> {
        Self::acquire("loq-rgb-sync.lock")
    }

    fn acquire(name: &str) -> io::Result<Option<Self>> {
        let path = lock_path(name)?;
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
}

impl Drop for HotkeyLock {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

fn lock_path(name: &str) -> io::Result<PathBuf> {
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(runtime).join(name));
    }
    let directory = crate::paths::config_directory()
        .map_err(|error| io::Error::new(io::ErrorKind::NotFound, error.to_string()))?;
    Ok(directory.join(name))
}
