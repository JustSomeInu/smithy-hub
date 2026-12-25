//! Setup programs, which run without questions and tell Windows about the app.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::apps::{Installed, Places};
use crate::catalog::App;
use crate::error::{Error, Result};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn installed(_: &Places, app: &App) -> Option<Installed> {
    let key = format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", app.name);
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).ok()?;
    let folder: String = key.get_value("InstallLocation").ok()?;
    let path = Path::new(folder.trim_matches('"')).join(format!("{}.exe", app.program));
    let version = key.get_value("DisplayVersion").unwrap_or_default();
    path.exists().then_some(Installed { version, path })
}

pub fn install(_: &Places, _: &App, _version: &str, file: &Path) -> Result<()> {
    let status = Command::new(file).arg("/S").status()?;
    if status.success() {
        return Ok(());
    }
    Err(Error::new(format!("The setup program ended with error {}.", status.code().unwrap_or(-1))))
}

pub fn remove(places: &Places, app: &App, found: &Installed) -> Result<()> {
    let folder = found.path.parent().map(PathBuf::from).unwrap_or_default();
    Command::new(folder.join("uninstall.exe")).arg("/S").status()?;
    // It goes on by itself from a copy.
    for _ in 0..60 {
        if installed(places, app).is_none() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(Error::new(format!("{} could not be removed. Try it in the Windows settings.", app.name)))
}

pub fn is_running(app: &App, _: &Installed) -> bool {
    let program = format!("{}.exe", app.program);
    let list = Command::new("tasklist").args(["/NH", "/FO", "CSV", "/FI", &format!("IMAGENAME eq {program}")]).creation_flags(CREATE_NO_WINDOW).output();
    list.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).to_lowercase().contains(&program))
}
