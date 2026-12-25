//! What the page can ask for.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::apps::{self, Installed, Places};
use crate::catalog::{self, App, HUB};
use crate::error::{Error, Result};
use crate::releases::{is_newer, GitHub, Release};
use crate::suite;

#[derive(Clone)]
pub struct Hub {
    github: Arc<GitHub>,
    places: Places,
    stop: Arc<AtomicBool>,
    /// One app at a time.
    busy: Arc<Mutex<()>>,
}

impl Hub {
    pub fn new() -> Result<Self> {
        let places = Places::of_user()?;
        if !cfg!(debug_assertions) {
            // The update button of the other apps opens this one.
            let _ = suite::register(&places.notes, HUB, "Smithy Hub", env!("CARGO_PKG_VERSION"), &[]);
        }
        Ok(Hub { github: Arc::new(GitHub::new()), places, stop: Arc::default(), busy: Arc::default() })
    }
}

/// The folder the apps share.
pub fn notes() -> Option<PathBuf> {
    Places::of_user().ok().map(|p| p.notes)
}

/// The language of all apps in which none was chosen. Any other word follows the system.
#[tauri::command]
pub fn set_language(language: String, hub: State<'_, Hub>) -> Result<()> {
    Ok(suite::set_language(&hub.places.notes, Some(language.as_str()).filter(|l| ["en", "de"].contains(l)))?)
}

#[derive(Serialize)]
pub struct Row {
    repo: &'static str,
    name: &'static str,
    installed: Option<Installed>,
}

/// The hub itself knows its version without looking.
fn state(places: &Places, app: &App) -> Option<Installed> {
    if app.repo == HUB {
        return Some(Installed { version: env!("CARGO_PKG_VERSION").into(), path: PathBuf::new() });
    }
    apps::installed(places, app)
}

async fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| Error::new("Something went wrong. Try again."))
}

fn known(repo: &str) -> Result<&'static App> {
    catalog::find(repo).ok_or_else(|| Error::new("This app is not known."))
}

#[tauri::command]
pub async fn list_apps(hub: State<'_, Hub>) -> Result<Vec<Row>> {
    let places = hub.places.clone();
    aside(move || catalog::APPS.iter().map(|a| Row { repo: a.repo, name: a.name, installed: state(&places, a) }).collect()).await
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Newest {
    #[serde(flatten)]
    release: Release,
    /// Newer than what is installed, or nothing is.
    wanted: bool,
}

/// The newest release of an app, or nothing while there is none.
#[tauri::command]
pub async fn newest(repo: String, hub: State<'_, Hub>) -> Result<Option<Newest>> {
    let (app, hub) = (known(&repo)?, hub.inner().clone());
    aside(move || look(&hub, app)).await?
}

fn look(hub: &Hub, app: &App) -> Result<Option<Newest>> {
    let found = hub.github.newest(app.repo)?;
    Ok(found.map(|release| Newest { wanted: state(&hub.places, app).is_none_or(|i| is_newer(&release.version, &i.version)), release }))
}

#[derive(Clone, Serialize)]
struct Progress {
    repo: &'static str,
    /// From 0 to 100; more means the download is done and it is installed.
    percent: u64,
}

#[tauri::command]
pub async fn install(repo: String, app: AppHandle, hub: State<'_, Hub>) -> Result<()> {
    let (which, hub) = (known(&repo)?, hub.inner().clone());
    aside(move || put_in_place(&hub, which, |percent| drop(app.emit("progress", Progress { repo: which.repo, percent })))).await?
}

fn put_in_place(hub: &Hub, app: &App, progress: impl Fn(u64)) -> Result<()> {
    let _one = hub.busy.lock().unwrap_or_else(|e| e.into_inner());
    hub.stop.store(false, Ordering::Relaxed);
    let own = app.repo == HUB;
    let check = || match apps::installed(&hub.places, app).filter(|_| !own) {
        Some(found) => apps::not_running(app, &found),
        None => Ok(()),
    };
    check()?;
    let release = hub.github.newest(app.repo)?.ok_or_else(|| Error::new("There is no release yet."))?;
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::temp_dir().join(format!("smithy-hub-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(if cfg!(windows) { "setup.exe" } else if cfg!(target_os = "macos") { "app.dmg" } else { "app.AppImage" });
    let mut last = 0;
    let done = hub
        .github
        .download(&release, &file, &hub.stop, |got| {
            let percent = (got * 100 / release.size.max(1)).min(100);
            if percent != last {
                last = percent;
                progress(percent);
            }
        })
        .and_then(|_| check()) // it may have been opened meanwhile
        .and_then(|_| {
            progress(101);
            if own && cfg!(windows) {
                // The setup program closes this app, replaces it and starts it again.
                return Ok(Command::new(&file).args(["/S", "/R"]).spawn().map(drop)?);
            }
            apps::install(&hub.places, app, &release.version, &file)
        });
    if !(own && cfg!(windows)) {
        let _ = std::fs::remove_dir_all(&folder);
    }
    done
}

#[tauri::command]
pub fn cancel(hub: State<'_, Hub>) {
    hub.stop.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn open_app(repo: String, hub: State<'_, Hub>) -> Result<()> {
    let (app, places) = (known(&repo)?, hub.places.clone());
    aside(move || apps::open(&places, app)).await?
}

#[tauri::command]
pub async fn remove_app(repo: String, hub: State<'_, Hub>) -> Result<()> {
    let (app, hub) = (known(&repo)?, hub.inner().clone());
    aside(move || {
        let _one = hub.busy.lock().unwrap_or_else(|e| e.into_inner());
        apps::remove(&hub.places, app)
    })
    .await?
}

/// Ends this app and starts the new version of it.
#[tauri::command]
pub fn restart(app: AppHandle, hub: State<'_, Hub>) -> Result<()> {
    if let Some(new) = catalog::find(HUB).and_then(|a| apps::installed(&hub.places, a)).filter(|_| cfg!(unix)) {
        let open = if cfg!(target_os = "macos") { "exec /usr/bin/open \"$0\"" } else { "exec \"$0\"" };
        let mut later = Command::new("/bin/sh");
        later.arg("-c").arg(format!("sleep 1; {open}")).arg(new.path);
        suite::own_libraries_out(&mut later);
        later.spawn()?;
    }
    app.exit(0);
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::releases::tests::github;
    use std::os::unix::fs::PermissionsExt;

    fn hub(tmp: &std::path::Path, file: &[u8], sum: Option<&str>) -> Hub {
        let places = Places { notes: tmp.join("notes"), home: tmp.join("home"), data: tmp.join("data dir") };
        Hub { github: Arc::new(github(file.to_vec(), sum)), places, stop: Arc::default(), busy: Arc::default() }
    }

    #[test]
    fn installs_updates_opens_and_removes() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("log");
        let program = format!("#!/bin/sh\necho started > '{0}.part'; mv '{0}.part' '{0}'\n", log.display());
        let hub = hub(tmp.path(), program.as_bytes(), None);
        let app = catalog::find("pdf-smithy").unwrap();
        assert!(look(&hub, app).unwrap().unwrap().wanted, "not installed");
        assert!(apps::open(&hub.places, app).is_err());

        let steps = std::cell::RefCell::new(Vec::new());
        put_in_place(&hub, app, |p| steps.borrow_mut().push(p)).unwrap();
        assert_eq!(*steps.borrow(), [100, 101]);
        let found = apps::installed(&hub.places, app).unwrap();
        assert_eq!(found.version, "1.2.0");
        assert_eq!(std::fs::metadata(&found.path).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(!look(&hub, app).unwrap().unwrap().wanted, "up to date");
        let menu = hub.places.data.join("applications/pdf-anvil.desktop");
        let text = std::fs::read_to_string(&menu).unwrap();
        assert!(text.contains(&format!("Exec=\"{}\" %F\n", found.path.display())), "{text}");

        apps::open(&hub.places, app).unwrap();
        for _ in 0..200 {
            if log.exists() { break; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(log.exists(), "it was not started");

        // An older copy the user keeps elsewhere is replaced where it is.
        let own = tmp.path().join("My apps/pdf.AppImage");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, "old").unwrap();
        suite::write_entry(&hub.places.notes, &suite::Entry { id: app.note.into(), name: "x".into(), path: own.clone(), opens: vec!["pdf".into()], version: String::new() }).unwrap();
        assert!(look(&hub, app).unwrap().unwrap().wanted, "unknown version");
        put_in_place(&hub, app, |_| ()).unwrap();
        assert_eq!(std::fs::read(&own).unwrap(), program.as_bytes());
        assert_eq!(hub.places.note(app).unwrap().opens, ["pdf"]);

        apps::remove(&hub.places, app).unwrap();
        assert!(!own.exists() && !menu.exists() && apps::installed(&hub.places, app).is_none());
    }

    #[test]
    fn a_damaged_download_leaves_the_old_version_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let hub = hub(tmp.path(), b"new", Some(&format!("sha256:{}", "a".repeat(64))));
        let app = catalog::find("cut-smithy").unwrap();
        let old = tmp.path().join("cut.AppImage");
        std::fs::write(&old, "old").unwrap();
        suite::write_entry(&hub.places.notes, &suite::Entry { id: app.note.into(), name: "x".into(), path: old.clone(), opens: vec![], version: "1.0.0".into() }).unwrap();
        assert!(put_in_place(&hub, app, |_| ()).is_err());
        assert_eq!(std::fs::read(&old).unwrap(), b"old");
        assert_eq!(apps::installed(&hub.places, app).unwrap().version, "1.0.0");
    }

    #[test]
    fn a_program_that_is_no_appimage_is_not_touched() {
        let tmp = tempfile::tempdir().unwrap();
        let hub = hub(tmp.path(), b"", None);
        let app = catalog::find("cut-smithy").unwrap();
        let own = tmp.path().join("cut-forge");
        std::fs::write(&own, "").unwrap();
        suite::write_entry(&hub.places.notes, &suite::Entry { id: app.note.into(), name: "x".into(), path: own, opens: vec![], version: "1.0.0".into() }).unwrap();
        assert_eq!(apps::installed(&hub.places, app), None);
    }
}
