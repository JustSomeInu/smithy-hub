//! What is installed, and how to install, open and remove an app. Each system
//! keeps programs its own way; the parts shared by all are here.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::catalog::App;
use crate::error::{Error, Result};
use crate::{suite, system};

/// Folders everything is looked for in. Tests use their own.
#[derive(Clone)]
pub struct Places {
    /// Notes of the apps, see suite.rs.
    pub notes: PathBuf,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub home: PathBuf,
    /// Programs, menu entries and icons on Linux.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub data: PathBuf,
}

impl Places {
    pub fn of_user() -> Result<Self> {
        let missing = || Error::new("The home folder was not found.");
        Ok(Places {
            notes: dirs::config_dir().ok_or_else(missing)?.join(suite::DIR),
            home: dirs::home_dir().ok_or_else(missing)?,
            data: dirs::data_dir().ok_or_else(missing)?,
        })
    }

    /// The note an app left when it was last open.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn note(&self, app: &App) -> Option<suite::Entry> {
        suite::installed(&self.notes).into_iter().find(|e| e.id == app.note)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Installed {
    /// Empty if it is not known.
    pub version: String,
    pub path: PathBuf,
}

pub fn installed(places: &Places, app: &App) -> Option<Installed> {
    system::installed(places, app)
}

/// Puts menu entries and notes right after files were moved or deleted.
pub fn tidy(places: &Places) {
    #[cfg(target_os = "linux")]
    for app in &crate::catalog::APPS {
        // What can't be put right now is tried again next time.
        let _ = system::tidy(places, app);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = places;
}

/// Puts the downloaded `file` in place of an older version, if there is one.
pub fn install(places: &Places, app: &App, version: &str, file: &Path) -> Result<()> {
    system::install(places, app, version, file)?;
    match installed(places, app) {
        Some(_) => Ok(()),
        None => Err(Error::new(format!("{} was not found after installing. Try again.", app.name))),
    }
}

pub fn open(places: &Places, app: &App) -> Result<()> {
    let found = installed(places, app).ok_or_else(|| gone(app))?;
    Ok(suite::launch(&found.path, &[])?)
}

/// Removes the program. Its settings stay.
pub fn remove(places: &Places, app: &App) -> Result<()> {
    let found = installed(places, app).ok_or_else(|| gone(app))?;
    not_running(app, &found)?;
    system::remove(places, app, &found)?;
    let _ = std::fs::remove_file(places.notes.join(format!("{}.json", app.note)));
    Ok(())
}

/// Replacing or removing a program that runs could cost unsaved work.
pub fn not_running(app: &App, found: &Installed) -> Result<()> {
    if system::is_running(app, found) {
        return Err(Error::new(format!("{} is open. Close it, then try again.", app.name)));
    }
    Ok(())
}

/// Also on Linux, where an open app may be replaced but not given other settings.
pub fn is_open(places: &Places, app: &App) -> bool {
    #[cfg(target_os = "linux")]
    let open = {
        let _ = places;
        system::has_process(app)
    };
    #[cfg(not(target_os = "linux"))]
    let open = installed(places, app).is_some_and(|found| system::is_running(app, &found));
    open
}

fn gone(app: &App) -> Error {
    Error::new(format!("{} is no longer installed.", app.name))
}
