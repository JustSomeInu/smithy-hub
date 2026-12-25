//! `.app` bundles in the Applications folder, from disk images.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use crate::apps::{Installed, Places};
use crate::catalog::App;
use crate::error::{Error, Result};

fn bundle(app: &App) -> String {
    format!("{}.app", app.name)
}

pub fn installed(places: &Places, app: &App) -> Option<Installed> {
    let name = bundle(app);
    let usual = [PathBuf::from("/Applications"), places.home.join("Applications")].map(|d| d.join(&name));
    // Elsewhere only if it was opened there; not from a disk image or the
    // copy macOS makes of an app that was never moved.
    let noted = places.note(app).map(|n| n.path).filter(|p| !p.starts_with("/Volumes") && !p.to_string_lossy().contains("/AppTranslocation/"));
    let path = usual.into_iter().chain(noted.filter(|p| p.file_name().is_some_and(|f| f == name.as_str()))).find(|p| p.exists())?;
    let version = fs::read_to_string(path.join("Contents/Info.plist")).ok().and_then(|t| version_in(&t)).unwrap_or_default();
    Some(Installed { version, path })
}

fn version_in(plist: &str) -> Option<String> {
    let after = plist.split_once("<key>CFBundleShortVersionString</key>")?.1;
    let text = after.trim_start().strip_prefix("<string>")?;
    Some(text.split_once("</string>")?.0.trim().to_string())
}

fn run(command: &mut Command) -> Result<()> {
    let out = command.output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(Error::new(format!("The computer reported: {}", String::from_utf8_lossy(&out.stderr).trim())))
}

pub fn install(places: &Places, app: &App, _version: &str, file: &Path) -> Result<()> {
    let to = match installed(places, app) {
        Some(old) => old.path,
        None => applications(places)?.join(bundle(app)),
    };
    let volume = file.with_extension("volume");
    fs::create_dir_all(&volume)?;
    run(Command::new("/usr/bin/hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-quiet", "-mountpoint"]).arg(&volume).arg(file))?;
    let copied = replace(&volume.join(bundle(app)), &to);
    let _ = run(Command::new("/usr/bin/hdiutil").args(["detach", "-force", "-quiet"]).arg(&volume));
    let _ = fs::remove_dir(&volume);
    copied
}

/// Copies first and swaps then, so a failure leaves the old version alone.
fn replace(from: &Path, to: &Path) -> Result<()> {
    if !from.is_dir() {
        return Err(Error::new("The download does not contain the app."));
    }
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    clear(&new)?;
    clear(&old)?;
    if let Err(e) = run(Command::new("/usr/bin/ditto").arg(from).arg(&new)) {
        let _ = clear(&new);
        return Err(e);
    }
    if to.exists() {
        fs::rename(to, &old)?;
    }
    if let Err(e) = fs::rename(&new, to) {
        let _ = fs::rename(&old, to);
        let _ = clear(&new);
        return Err(e.into());
    }
    let _ = clear(&old);
    Ok(())
}

fn clear(path: &Path) -> io::Result<()> {
    if path.exists() { fs::remove_dir_all(path) } else { Ok(()) }
}

/// `/Applications`, or the user's own folder without the right to write there.
fn applications(places: &Places) -> io::Result<PathBuf> {
    let shared = PathBuf::from("/Applications");
    let probe = shared.join(format!(".smithy-hub-{}", std::process::id()));
    if fs::write(&probe, "").is_ok() {
        let _ = fs::remove_file(&probe);
        return Ok(shared);
    }
    let own = places.home.join("Applications");
    fs::create_dir_all(&own)?;
    Ok(own)
}

pub fn remove(_: &Places, _: &App, found: &Installed) -> Result<()> {
    Ok(fs::remove_dir_all(&found.path)?)
}

pub fn is_running(app: &App, found: &Installed) -> bool {
    let program = found.path.join("Contents/MacOS").join(app.program);
    let Ok(out) = Command::new("/bin/ps").args(["-axo", "comm="]).output() else { return false };
    String::from_utf8_lossy(&out.stdout).lines().any(|l| Path::new(l.trim()) == program)
}
