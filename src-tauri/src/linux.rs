//! AppImages: one file per app, with an entry in the application menu.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::apps::{Installed, Places};
use crate::catalog::App;
use crate::error::Result;
use crate::suite;

fn is_appimage(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("appimage"))
}

/// An app that was started from an AppImage anywhere left a note about it.
pub fn installed(places: &Places, app: &App) -> Option<Installed> {
    places.note(app).filter(|n| is_appimage(&n.path)).map(|n| Installed { version: n.version, path: n.path })
}

fn menu_entry(places: &Places, app: &App) -> PathBuf {
    places.data.join("applications").join(format!("{}.desktop", app.program))
}

fn icon(places: &Places, app: &App) -> PathBuf {
    places.data.join("icons/hicolor/256x256/apps").join(format!("{}.png", app.repo))
}

pub fn install(places: &Places, app: &App, version: &str, file: &Path) -> Result<()> {
    let old = installed(places, app).map(|i| i.path);
    let to = old.unwrap_or_else(|| places.data.join("smithy-apps").join(format!("{}.AppImage", app.name.replace(' ', "-"))));
    let folder = to.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(folder)?;
    // A running app keeps the old file until it ends.
    let part = folder.join(format!(".{}.part", app.repo));
    let placed = (|| {
        fs::rename(file, &part).or_else(|_| fs::copy(file, &part).map(drop))?;
        fs::set_permissions(&part, fs::Permissions::from_mode(0o755))?;
        fs::rename(&part, &to)
    })();
    if placed.is_err() {
        let _ = fs::remove_file(&part);
    }
    placed?;

    write(&icon(places, app), app.icon)?;
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={} %F\nIcon={}\nCategories={};\nStartupWMClass={}\nTerminal=false\n",
        app.name, quoted(&to), app.repo, app.category, app.program
    );
    write(&menu_entry(places, app), text.as_bytes())?;
    // Until the app writes its own at its next start.
    let opens = places.note(app).map(|n| n.opens).unwrap_or_default();
    suite::write_entry(&places.notes, &suite::Entry { id: app.note.into(), name: app.name.into(), path: to, opens, version: version.into() })?;
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(path, bytes)
}

/// A path as the menu wants it in `Exec`: quoted, with `%` doubled, and
/// backslashes escaped once for the quotes and once for the file.
fn quoted(path: &Path) -> String {
    let mut out = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' => out.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out + "\""
}

pub fn remove(places: &Places, app: &App, found: &Installed) -> Result<()> {
    fs::remove_file(&found.path)?;
    for extra in [menu_entry(places, app), icon(places, app)] {
        let _ = fs::remove_file(extra);
    }
    Ok(())
}

/// The running program is another file already open; replacing or deleting the
/// AppImage does not disturb it.
pub fn is_running(_: &App, _: &Installed) -> bool {
    false
}
