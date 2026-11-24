use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

const SHORTCUT_NAME: &str = "loq-rgb.vbs";

pub fn install() -> Result<(), Box<dyn Error>> {
    let executable = env::current_exe()?;
    let shortcut = shortcut_path()?;
    if let Some(parent) = shortcut.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&shortcut, script(&executable))?;
    println!(
        "Installed login restore at {} using {}",
        shortcut.display(),
        executable.display()
    );
    Ok(())
}

pub fn uninstall() -> Result<(), Box<dyn Error>> {
    let shortcut = shortcut_path()?;
    match fs::remove_file(&shortcut) {
        Ok(()) => println!("Removed login restore at {}", shortcut.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            println!("Login restore was not installed")
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn shortcut_path() -> Result<PathBuf, Box<dyn Error>> {
    let appdata = env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .ok_or("APPDATA is not set")?;
    Ok(Path::new(&appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join(SHORTCUT_NAME))
}

fn script(executable: &Path) -> Vec<u8> {
    let text = format!(
        "Set shell = CreateObject(\"WScript.Shell\")\r\nshell.Run \"\"\"{}\"\" apply-saved\", 0, False\r\n",
        executable.display()
    );
    let mut bytes = vec![0xff, 0xfe];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}
