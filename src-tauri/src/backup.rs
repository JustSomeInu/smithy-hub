//! The settings of all apps in one file, to keep or to take to another computer.
//!
//! Folders are written as "{videos}/Clips" instead of with their full path. That
//! keeps the user's name out of the file, and another computer or system finds
//! its own folder by it. What is private or fits one computer only is left out
//! (`LEFT_OUT`); restoring leaves it as it is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::apps::{self, Places};
use crate::catalog::{self, HUB};
use crate::error::{Error, Result};
use crate::suite;

const APP: &str = "smithy-hub";
const KIND: &str = "settings";
const VERSION: u64 = 1;
const MAX_FILE: u64 = 16 * 1024 * 1024;

type Settings = Map<String, Value>;

/// Where an app keeps its settings, below the user's config directory.
enum Store {
    /// One JSON object.
    Json(&'static str),
    /// Record Smithy: a file per setting, and one with `name=value` lines.
    Record(&'static str),
}

const STORES: &[(&str, Store)] = &[
    ("pdf-smithy", Store::Json("pdf-anvil/config.json")),
    ("image-smithy", Store::Json("img-forge/config.json")),
    ("shrink-smithy", Store::Json("handbrake-gui/config.json")),
    ("download-smithy", Store::Json("ytdlp-gui/config.json")),
    ("cut-smithy", Store::Json("cut-forge/config.json")),
    ("record-smithy", Store::Record("clip-forge")),
    ("audio-smithy", Store::Json("audio-editor/preferences.json")),
    ("rename-smithy", Store::Json("rename-smithy/config.json")),
];
const RECORD_FILES: [&str; 2] = ["quality", "countdown"];
const RECORD_OPTIONS: &str = "options";

/// Never written to the file and never taken from one, at any depth: logins,
/// devices, and what names programs or options to run.
const LEFT_OUT: &[(&str, &[&str])] = &[
    ("shrink-smithy", &["srt_files", "extra_flags"]),
    ("download-smithy", &["proxy", "extra_flags", "cookies_file", "cookies_profile"]),
    ("cut-smithy", &["ffmpeg_dir"]),
    ("record-smithy", &["camera"]),
    ("audio-smithy", &["microphone"]),
];

/// Settings that belong to the encoder of one graphics card.
const ENCODER: &[&str] = &["encoder", "rate_control", "quality", "encoder_preset", "encoder_tune", "encoder_profile", "encoder_level", "encoder_options"];
const CARDS: &[&str] = &["vt_", "nvenc_", "qsv_", "vce_", "mf_", "vaapi_"];

#[derive(Debug, Serialize, Deserialize)]
pub struct Backup {
    app: String,
    kind: String,
    version: u64,
    /// The day, as the page wrote it.
    #[serde(default)]
    created: String,
    #[serde(default)]
    system: String,
    /// Of all apps, chosen in this one.
    #[serde(default)]
    language: Option<String>,
    apps: BTreeMap<String, Settings>,
}

/// The user's own folders on this computer.
#[derive(Clone)]
pub struct Folders {
    home: PathBuf,
    /// Those with a name every system knows.
    named: Vec<(&'static str, PathBuf)>,
}

impl Folders {
    pub fn of_user() -> Result<Self> {
        let home = dirs::home_dir().ok_or_else(|| Error::new("The home folder was not found."))?;
        let named = [
            ("downloads", dirs::download_dir()),
            ("videos", dirs::video_dir()),
            ("music", dirs::audio_dir()),
            ("pictures", dirs::picture_dir()),
            ("documents", dirs::document_dir()),
            ("desktop", dirs::desktop_dir()),
        ];
        // Linux may name the home folder itself for one that does not exist.
        let named = named.into_iter().filter_map(|(name, dir)| Some((name, dir.filter(|d| *d != home)?))).collect();
        Ok(Folders { home, named })
    }

    /// The user's name in paths such as /media/<name>/Disk.
    fn user(&self) -> Option<&str> {
        self.home.file_name()?.to_str()
    }

    /// Whether `text` holds the path of the home folder, in any spelling.
    fn named_in(&self, text: &str) -> bool {
        let plain = |s: &str| s.replace('\\', "/").to_lowercase();
        plain(text).contains(&plain(&self.home.to_string_lossy()))
    }

    /// `path` without anything that says whose computer it is.
    fn portable(&self, path: &str) -> String {
        let path = Path::new(path);
        let below = |dir: &Path| {
            let rest = path.strip_prefix(dir).ok()?;
            Some(rest.components().map(|c| format!("/{}", c.as_os_str().to_string_lossy())).collect::<String>())
        };
        for (name, dir) in &self.named {
            if let Some(rest) = below(dir) {
                return format!("{{{name}}}{rest}");
            }
        }
        if let Some(rest) = below(&self.home) {
            return format!("{{home}}{rest}");
        }
        let text = path.to_string_lossy();
        let Some(user) = self.user() else { return text.into_owned() };
        text.split_inclusive(['/', '\\'])
            .map(|part| if part.trim_end_matches(['/', '\\']) == user { part.replace(user, "{user}") } else { part.to_string() })
            .collect()
    }

    /// The path on this computer. Folders below the user's own are created;
    /// others must be there, and so must files.
    fn local(&self, text: &str, file: bool) -> Option<PathBuf> {
        let start = text.strip_prefix('{').and_then(|t| t.split_once('}')).and_then(|(name, rest)| {
            let known = self.named.iter().find(|(n, _)| *n == name).map(|(_, dir)| dir);
            // A folder this computer does not have goes to the home folder.
            let usual = ["home", "downloads", "videos", "music", "pictures", "documents", "desktop"].contains(&name);
            Some((known.or(usual.then_some(&self.home))?, rest))
        });
        let Some((dir, rest)) = start else {
            let path = PathBuf::from(text.replace("{user}", self.user()?));
            return (path.is_absolute() && if file { path.is_file() } else { path.is_dir() }).then_some(path);
        };
        let mut path = dir.clone();
        for part in rest.split('/').filter(|p| !p.is_empty()) {
            // Also no "C:" and no "a\..\b" on Windows.
            if part == ".." || part.contains(['\\', ':']) && cfg!(windows) {
                return None;
            }
            path.push(part);
        }
        if file {
            return path.is_file().then_some(path);
        }
        std::fs::create_dir_all(&path).ok().map(|_| path)
    }
}

fn is_file_key(key: &str) -> bool {
    key.ends_with("_path") || key.ends_with("_file")
}

fn is_path_key(key: &str) -> bool {
    is_file_key(key) || key == "dir" || key.ends_with("_dir") || key.ends_with("_folder")
}

/// Of any system, as a backup may come from another.
fn is_full_path(text: &str) -> bool {
    let b = text.as_bytes();
    text.starts_with(['/', '\\']) || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\'))
}

/// File names from a template stay below the folder they are for.
fn stays_inside(template: &str) -> bool {
    !is_full_path(template) && !template.starts_with(['~', '$']) && !template.split(['/', '\\']).any(|part| part == "..")
}

fn left_out(repo: &str) -> &'static [&'static str] {
    LEFT_OUT.iter().find(|(r, _)| *r == repo).map_or(&[], |(_, keys)| keys)
}

/// Makes settings fit for the file.
fn pack(settings: &mut Settings, without: &[&str], folders: &Folders) {
    settings.retain(|key, value| {
        if without.contains(&key.as_str()) {
            return false;
        }
        match value {
            Value::String(text) if is_path_key(key) && is_full_path(text) => *text = folders.portable(text),
            Value::String(text) if key == "output_template" => return stays_inside(text),
            // No path is expected here, so none is given away.
            Value::String(text) => return !folders.named_in(text),
            Value::Object(inner) => pack(inner, without, folders),
            Value::Array(list) => {
                list.retain(|v| !v.as_str().is_some_and(|t| folders.named_in(t)));
                for inner in list.iter_mut().filter_map(Value::as_object_mut) {
                    pack(inner, without, folders);
                }
            }
            _ => {}
        }
        true
    });
}

/// What could not be taken over, and stays as it is on this computer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "what", content = "value", rename_all = "lowercase")]
pub enum Skipped {
    Folder(String),
    Encoder(String),
}

/// Makes settings from the file fit for this computer.
fn unpack(settings: &mut Settings, without: &[&str], folders: &Folders, other_system: bool, skipped: &mut Vec<Skipped>) {
    let mut gone = false;
    settings.retain(|key, value| {
        if without.contains(&key.as_str()) {
            return false;
        }
        match value {
            Value::String(text) if is_path_key(key) && (is_full_path(text) || text.starts_with('{')) => {
                let Some(path) = folders.local(text, is_file_key(key)) else {
                    let shown = Skipped::Folder(text.replace("{user}", "…"));
                    if !skipped.contains(&shown) {
                        skipped.push(shown);
                    }
                    gone = true;
                    return false;
                };
                *text = path.to_string_lossy().into_owned();
            }
            Value::String(text) if key == "output_template" => return stays_inside(text),
            Value::Object(inner) => unpack(inner, without, folders, other_system, skipped),
            Value::Array(list) => {
                for inner in list.iter_mut().filter_map(Value::as_object_mut) {
                    unpack(inner, without, folders, other_system, skipped);
                }
            }
            _ => {}
        }
        true
    });
    // Watching a folder, or a logo as watermark, makes no sense without it.
    if gone && settings.contains_key("enabled") && settings.get("kind").is_none_or(|k| k != "text") {
        settings.insert("enabled".into(), false.into());
    }
    let card = |key: &str| settings.get(key).and_then(Value::as_str).filter(|e| other_system && CARDS.iter().any(|c| e.starts_with(c))).map(String::from);
    let (own, chosen) = (card("encoder"), card("encoder_override"));
    if own.is_some() {
        settings.retain(|key, _| !ENCODER.contains(&key.as_str()));
    }
    if chosen.is_some() {
        settings.remove("encoder_override");
    }
    for encoder in own.into_iter().chain(chosen).map(Skipped::Encoder) {
        if !skipped.contains(&encoder) {
            skipped.push(encoder);
        }
    }
}

/// `new` over `old`. Only what `new` names changes; lists are replaced as a whole.
fn overlay(old: &mut Settings, new: Settings) {
    for (key, value) in new {
        match (old.get_mut(&key), value) {
            (Some(Value::Object(old)), Value::Object(new)) => overlay(old, new),
            (_, value) => drop(old.insert(key, value)),
        }
    }
}

impl Store {
    /// `None` if the app has not saved any.
    fn read(&self, config: &Path) -> Option<Settings> {
        match self {
            Store::Json(file) => serde_json::from_slice(&std::fs::read(config.join(file)).ok()?).ok(),
            Store::Record(dir) => {
                let text = |name: &str| std::fs::read_to_string(config.join(dir).join(name)).ok();
                let mut found = Settings::new();
                for name in RECORD_FILES {
                    if let Some(value) = text(name) {
                        found.insert(name.into(), value.trim().into());
                    }
                }
                if let Some(lines) = text(RECORD_OPTIONS) {
                    let options: Settings = lines.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
                    found.insert(RECORD_OPTIONS.into(), options.into());
                }
                (!found.is_empty()).then_some(found)
            }
        }
    }

    /// The files these settings make, with their contents.
    fn files(&self, config: &Path, settings: &Settings) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        // One line each, whatever a file from elsewhere says.
        let line = |v: &Value| v.as_str().map(|s| s.replace(['\n', '\r'], ""));
        Ok(match self {
            Store::Json(file) => vec![(config.join(file), serde_json::to_vec_pretty(settings).map_err(std::io::Error::from)?)],
            Store::Record(dir) => {
                let dir = config.join(dir);
                let mut files: Vec<_> = RECORD_FILES
                    .iter()
                    .filter_map(|name| Some((dir.join(name), line(settings.get(*name)?)?.into_bytes())))
                    .collect();
                if let Some(options) = settings.get(RECORD_OPTIONS).and_then(Value::as_object) {
                    let lines = options.iter().filter_map(|(k, v)| Some(format!("{k}={}\n", line(v)?)));
                    files.push((dir.join(RECORD_OPTIONS), lines.collect::<String>().into_bytes()));
                }
                files
            }
        })
    }
}

fn config(places: &Places) -> &Path {
    places.notes.parent().unwrap_or(&places.notes)
}

fn name(repo: &str) -> &'static str {
    catalog::find(repo).map_or("", |a| a.name)
}

/// Whole or not at all, and only for this user to read.
fn write(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut part = file.file_name().unwrap_or_default().to_os_string();
    part.push(format!(".{}.tmp", std::process::id()));
    let part = file.with_file_name(part);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let done = options.open(&part).and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all())).and_then(|_| std::fs::rename(&part, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// Writes the settings of every app that has some, and says which these are.
pub fn save(places: &Places, folders: &Folders, created: &str, file: &Path) -> Result<Vec<&'static str>> {
    let mut found = BTreeMap::new();
    for (repo, store) in STORES {
        if let Some(mut settings) = store.read(config(places)) {
            pack(&mut settings, left_out(repo), folders);
            found.insert(repo.to_string(), settings);
        }
    }
    if found.is_empty() {
        return Err(Error::new("No app has saved any settings yet."));
    }
    let names = STORES.iter().filter(|(repo, _)| found.contains_key(*repo)).map(|(repo, _)| name(repo)).collect();
    let backup = Backup {
        app: APP.into(),
        kind: KIND.into(),
        version: VERSION,
        created: created.into(),
        system: std::env::consts::OS.into(),
        language: suite::language(&places.notes).map(String::from),
        apps: found,
    };
    write(file, &serde_json::to_vec_pretty(&backup).map_err(std::io::Error::from)?)?;
    Ok(names)
}

pub fn read(file: &Path) -> Result<Backup> {
    let foreign = || Error::new("This file is not a settings backup.");
    if std::fs::metadata(file)?.len() > MAX_FILE {
        return Err(foreign());
    }
    let value: Value = serde_json::from_slice(&std::fs::read(file)?).map_err(|_| foreign())?;
    if value["app"] != APP || value["kind"] != KIND {
        return Err(foreign());
    }
    if value["version"].as_u64().is_none_or(|v| v > VERSION) {
        return Err(Error::new("This backup is from a newer version of Smithy Hub. Update it first."));
    }
    let mut backup: Backup = serde_json::from_value(value).map_err(|_| Error::new("This backup is damaged. Nothing was changed."))?;
    backup.apps.retain(|repo, _| STORES.iter().any(|(r, _)| r == repo));
    Ok(backup)
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Part {
    repo: &'static str,
    name: &'static str,
    installed: bool,
}

/// What a backup holds, to choose from.
#[derive(Debug, PartialEq, Serialize)]
pub struct Contents {
    created: String,
    system: String,
    apps: Vec<Part>,
}

pub fn contents(places: &Places, backup: &Backup) -> Contents {
    let apps = catalog::APPS.iter().filter(|a| backup.apps.contains_key(a.repo));
    Contents {
        created: backup.created.chars().take(20).collect(),
        system: backup.system.chars().take(20).collect(),
        apps: apps.map(|a| Part { repo: a.repo, name: a.name, installed: apps::installed(places, a).is_some() }).collect(),
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Note {
    name: &'static str,
    #[serde(flatten)]
    skipped: Skipped,
}

#[derive(Debug, Serialize)]
pub struct Restored {
    apps: Vec<&'static str>,
    notes: Vec<Note>,
    /// Of all apps, after restoring.
    language: Option<&'static str>,
}

/// Files with their contents, `None` where there is none.
type Files = Vec<(PathBuf, Option<Vec<u8>>)>;

/// How everything was before restoring.
#[derive(Debug, Default)]
pub struct Before {
    files: Files,
    repos: Vec<&'static str>,
    language: Option<&'static str>,
}

/// An open app would write its own settings over the restored ones.
fn all_closed(places: &Places, repos: &[&'static str]) -> Result<()> {
    for app in repos.iter().filter_map(|r| catalog::find(r)).filter(|a| a.repo != HUB) {
        if apps::is_open(places, app) {
            return Err(Error::new(format!("{} is open. Close it, then try again.", app.name)));
        }
    }
    Ok(())
}

/// All files or none.
fn replace(files: Files) -> Result<Files> {
    let mut before = Vec::new();
    for (file, bytes) in files {
        let old = match std::fs::read(&file) {
            Ok(old) => Ok(Some(old)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        };
        let done = old.and_then(|old| {
            match bytes {
                Some(bytes) => write(&file, &bytes)?,
                None if old.is_some() => std::fs::remove_file(&file)?,
                None => {}
            }
            Ok(old)
        });
        match done {
            Ok(old) => before.push((file, old)),
            Err(e) => {
                for (file, old) in before {
                    let _ = match old {
                        Some(old) => write(&file, &old),
                        None => std::fs::remove_file(&file),
                    };
                }
                return Err(e.into());
            }
        }
    }
    Ok(before)
}

/// Puts the settings of the apps in `repos` in place, and the language of all.
pub fn restore(places: &Places, folders: &Folders, backup: &Backup, repos: &[String]) -> Result<(Restored, Before)> {
    let wanted: Vec<_> = STORES.iter().filter(|(repo, _)| repos.iter().any(|r| r == repo) && backup.apps.contains_key(*repo)).collect();
    let repos: Vec<&'static str> = wanted.iter().map(|(repo, _)| *repo).collect();
    all_closed(places, &repos)?;
    let other_system = backup.system != std::env::consts::OS;
    let (mut files, mut notes) = (Vec::new(), Vec::new());
    for (repo, store) in wanted {
        let (mut new, mut skipped) = (backup.apps[*repo].clone(), Vec::new());
        unpack(&mut new, left_out(repo), folders, other_system, &mut skipped);
        let mut settings = store.read(config(places)).unwrap_or_default();
        overlay(&mut settings, new);
        files.extend(store.files(config(places), &settings)?.into_iter().map(|(file, bytes)| (file, Some(bytes))));
        notes.extend(skipped.into_iter().map(|skipped| Note { name: name(repo), skipped }));
    }
    let before = Before { files: replace(files)?, repos: repos.clone(), language: suite::language(&places.notes) };
    if let Some(language) = backup.language.as_deref().filter(|l| ["en", "de"].contains(l)) {
        suite::set_language(&places.notes, Some(language))?;
    }
    Ok((Restored { apps: repos.into_iter().map(name).collect(), notes, language: suite::language(&places.notes) }, before))
}

/// Puts back what `restore` replaced.
pub fn undo(places: &Places, before: &Before) -> Result<Option<&'static str>> {
    all_closed(places, &before.repos)?;
    replace(before.files.clone())?;
    suite::set_language(&places.notes, before.language)?;
    Ok(before.language)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use serde_json::json;

    struct Computer {
        tmp: tempfile::TempDir,
        places: Places,
        folders: Folders,
    }

    fn computer(user: &str, videos: &str) -> Computer {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join(user);
        let folders = Folders { home: home.clone(), named: vec![("videos", home.join(videos))] };
        let places = Places { notes: home.join("config").join(suite::DIR), data: home.join("data"), home };
        std::fs::create_dir_all(&places.notes).unwrap();
        Computer { tmp, places, folders }
    }

    impl Computer {
        fn put(&self, file: &str, text: &str) {
            write(&config(&self.places).join(file), text.as_bytes()).unwrap();
        }
        fn text(&self, file: &str) -> String {
            std::fs::read_to_string(config(&self.places).join(file)).unwrap()
        }
        fn json(&self, file: &str) -> Value {
            serde_json::from_str(&self.text(file)).unwrap()
        }
        fn home(&self, below: &str) -> String {
            self.places.home.join(below).to_string_lossy().into_owned()
        }
        fn backup(&self) -> PathBuf {
            let file = self.tmp.path().join("backup.json");
            save(&self.places, &self.folders, "2026-12-28", &file).unwrap();
            file
        }
    }

    fn all() -> Vec<String> {
        STORES.iter().map(|(repo, _)| repo.to_string()).collect()
    }

    /// A computer with settings in every app.
    fn first() -> Computer {
        let c = computer("zoe", "Videos");
        std::fs::create_dir_all(c.tmp.path().join("disk")).unwrap();
        let disk = c.tmp.path().join("disk").to_string_lossy().into_owned();
        c.put("pdf-anvil/config.json", r#"{"mode":"advanced","language":null}"#);
        c.put("img-forge/config.json", &json!({ "output_dir": c.home("Pictures/Small"), "template": "{name}-web",
            "settings": { "watermark": { "enabled": true, "kind": "logo", "logo_path": c.home("logo.png") } },
            "user_presets": [{ "id": "user:1", "name": "Shop", "settings": { "watermark": { "enabled": true, "kind": "text", "text": "Shop", "logo_path": c.home("logo.png") } } }] }).to_string());
        c.put("handbrake-gui/config.json", &json!({ "output_dir": null, "suffix": "_small", "encoder_override": "vaapi_h264",
            "watch": { "enabled": true, "dir": disk, "auto_start": true },
            "advanced": { "encoder": "vaapi_h264", "encoder_preset": "fast", "quality": 30.0, "container": "av_mkv", "srt_files": [{ "path": c.home("a.srt") }] },
            "user_presets": [{ "name": "TV", "settings": { "encoder": "x265", "quality": 21.0 } }] }).to_string());
        c.put("ytdlp-gui/config.json", &json!({ "output_dir": c.home("Videos/Web clips"), "preset": "720p", "advanced": {
            "proxy": "http://zoe:hunter2@h:1", "cookies_file": c.home("cookies.txt"), "cookies_profile": "Zoe", "extra_flags": "--password swordfish",
            "output_template": "%(title)s.%(ext)s", "container": "mkv" } }).to_string());
        c.put("cut-forge/config.json", &json!({ "output_dir": disk, "ffmpeg_dir": "/opt/ffmpeg", "accent": "#ff0000" }).to_string());
        c.put("clip-forge/quality", "high");
        c.put("clip-forge/options", "advanced=1\ncamera=Zoe's camera\nrecord_keys=Ctrl+Alt+R\n");
        c.put("audio-editor/preferences.json", r#"{"loop":true,"microphone":"Zoe's headset"}"#);
        c.put("rename-smithy/config.json", &json!({ "style": "number", "import": { "to_dir": c.home("Pictures/Camera"), "folder": "{year}/{month}" },
            "presets": [{ "name": "Trip", "rule": { "template": "{date} {name}", "folder": "{year}" } }] }).to_string());
        suite::set_language(&c.places.notes, Some("de")).unwrap();
        c
    }

    #[test]
    fn the_file_says_nothing_private() {
        let c = first();
        let text = std::fs::read_to_string(c.backup()).unwrap();
        for private in ["zoe", "Zoe", "hunter2", "swordfish", "cookies", "proxy", "camera", "microphone", "/opt", "a.srt"] {
            assert!(!text.contains(private), "{private}: {text}");
        }
        for kept in ["{videos}/Web clips", "{home}/Pictures/Small", "_small", "Shop", "Ctrl+Alt+R", "#ff0000"] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
    }

    #[test]
    fn another_computer_takes_over_what_fits_it() {
        let old = first();
        let mut backup = read(&old.backup()).unwrap();
        // As if made on another system, where that disk is not.
        backup.system = "windows".into();
        let gone = "D:\\Clips";
        backup.apps.get_mut("shrink-smithy").unwrap()["watch"]["dir"] = gone.into();
        backup.apps.get_mut("cut-smithy").unwrap()["output_dir"] = gone.into();

        let new = computer("max", "Movies");
        new.put("ytdlp-gui/config.json", r#"{"preset":"best","advanced":{"proxy":"http://mine:1","extra_flags":"--mine"}}"#);
        new.put("clip-forge/options", "camera=Mine\nsound=1\n");
        new.put("cut-forge/config.json", r#"{"output_dir":"/mine","ffmpeg_dir":"/my/ffmpeg"}"#);
        let (done, before) = restore(&new.places, &new.folders, &backup, &all()).unwrap();

        let web = new.json("ytdlp-gui/config.json");
        assert_eq!(web["output_dir"], new.home("Movies/Web clips"));
        assert!(Path::new(web["output_dir"].as_str().unwrap()).is_dir(), "it was made");
        assert_eq!((&web["preset"], &web["advanced"]["container"]), (&json!("720p"), &json!("mkv")));
        assert_eq!((&web["advanced"]["proxy"], &web["advanced"]["extra_flags"]), (&json!("http://mine:1"), &json!("--mine")));

        let small = new.json("handbrake-gui/config.json");
        assert_eq!(small["watch"], json!({ "enabled": false, "auto_start": true }));
        assert_eq!(small["advanced"], json!({ "container": "av_mkv" }), "the encoder of another graphics card");
        assert!(small.get("encoder_override").is_none());
        assert_eq!(small["user_presets"][0]["settings"]["encoder"], "x265");

        assert_eq!(new.json("cut-forge/config.json"), json!({ "output_dir": "/mine", "ffmpeg_dir": "/my/ffmpeg", "accent": "#ff0000" }));
        let images = new.json("img-forge/config.json");
        assert_eq!(images["settings"]["watermark"], json!({ "enabled": false, "kind": "logo" }), "no logo here");
        assert_eq!(images["user_presets"][0]["settings"]["watermark"]["enabled"], true, "a text needs none");
        let options = new.text("clip-forge/options");
        assert!(options.contains("camera=Mine\n") && options.contains("sound=1\n") && options.contains("advanced=1\n"), "{options}");
        assert_eq!((new.text("clip-forge/quality"), new.json("pdf-anvil/config.json")["language"].is_null()), ("high".into(), true));

        let rename = new.json("rename-smithy/config.json");
        assert_eq!(rename["import"], json!({ "to_dir": new.home("Pictures/Camera"), "folder": "{year}/{month}" }), "the parts of names stay as they are");
        assert_eq!(rename["presets"][0]["rule"]["template"], "{date} {name}");

        assert_eq!((done.apps.len(), done.language), (8, Some("de")));
        let notes: Vec<_> = done.notes.iter().map(|n| (n.name, n.skipped.clone())).collect();
        assert_eq!(notes, [
            ("Image Smithy", Skipped::Folder("{home}/logo.png".into())),
            ("Shrink Smithy", Skipped::Encoder("vaapi_h264".into())),
            ("Shrink Smithy", Skipped::Folder(gone.into())),
            ("Cut Smithy", Skipped::Folder(gone.into())),
        ]);

        assert_eq!(undo(&new.places, &before).unwrap(), None);
        assert_eq!(new.text("cut-forge/config.json"), r#"{"output_dir":"/mine","ffmpeg_dir":"/my/ffmpeg"}"#);
        assert_eq!(new.text("clip-forge/options"), "camera=Mine\nsound=1\n");
        assert!(!config(&new.places).join("img-forge/config.json").exists());
        assert_eq!(suite::language(&new.places.notes), None);
    }

    #[test]
    fn the_same_computer_gets_everything_back() {
        let c = first();
        let file = c.backup();
        let before: Vec<Value> = ["cut-forge/config.json", "handbrake-gui/config.json", "ytdlp-gui/config.json"].iter().map(|f| c.json(f)).collect();
        c.put("cut-forge/config.json", r##"{"accent":"#00ff00","ffmpeg_dir":"/opt/ffmpeg"}"##);
        let (done, _) = restore(&c.places, &c.folders, &read(&file).unwrap(), &["cut-smithy".into(), "shrink-smithy".into(), "download-smithy".into()]).unwrap();
        assert_eq!(done.notes, []);
        assert_eq!(before, ["cut-forge/config.json", "handbrake-gui/config.json", "ytdlp-gui/config.json"].map(|f| c.json(f)));
    }

    #[test]
    fn only_chosen_apps_that_are_closed_are_changed() {
        let c = first();
        let backup = read(&c.backup()).unwrap();
        c.put("clip-forge/quality", "low");
        c.put("audio-editor/preferences.json", "{}");
        let program = c.tmp.path().join("minimalist-audio-editor");
        std::fs::copy("/bin/sleep", &program).unwrap();
        let mut open = std::process::Command::new(&program).arg("30").spawn().unwrap();
        let both = ["record-smithy".to_string(), "audio-smithy".to_string()];
        let refused = restore(&c.places, &c.folders, &backup, &both);
        let _ = (open.kill(), open.wait());
        assert_eq!(refused.unwrap_err().message, "Audio Smithy is open. Close it, then try again.");
        assert_eq!(c.text("clip-forge/quality"), "low", "nothing was changed");
        let (done, _) = restore(&c.places, &c.folders, &backup, &both[..1]).unwrap();
        assert_eq!((done.apps, c.text("clip-forge/quality"), c.text("audio-editor/preferences.json")), (vec!["Record Smithy"], "high".into(), "{}".into()));
    }

    #[test]
    fn a_failure_leaves_everything_as_it_was() {
        let c = first();
        let backup = read(&c.backup()).unwrap();
        c.put("img-forge/config.json", "{}");
        // A folder where Audio Smithy's file belongs, the last one written.
        let blocked = config(&c.places).join("audio-editor/preferences.json");
        std::fs::remove_file(&blocked).unwrap();
        std::fs::create_dir(&blocked).unwrap();
        assert!(restore(&c.places, &c.folders, &backup, &all()).is_err());
        assert_eq!(c.text("img-forge/config.json"), "{}");
    }

    #[test]
    fn a_file_from_elsewhere_can_not_set_programs_or_leave_the_folders() {
        let c = computer("max", "Movies");
        let file = c.tmp.path().join("x.json");
        let whole = json!({ "app": APP, "kind": KIND, "version": 1, "apps": {
            "../evil": { "a": 1 },
            "cut-smithy": { "ffmpeg_dir": "/evil", "output_dir": "{videos}/../../evil" },
            "record-smithy": { "quality": "high\nx", "other": "1", "options": { "corner": "a\ncamera=evil" } },
            "download-smithy": { "advanced": { "extra_flags": "--exec evil", "output_template": "../../evil" } } } });
        std::fs::write(&file, whole.to_string()).unwrap();
        let backup = read(&file).unwrap();
        assert_eq!(backup.apps.len(), 3);
        restore(&c.places, &c.folders, &backup, &["../evil".into(), "cut-smithy".into(), "record-smithy".into(), "download-smithy".into()]).unwrap();
        assert_eq!(c.json("cut-forge/config.json"), json!({}));
        assert_eq!(c.json("ytdlp-gui/config.json"), json!({ "advanced": {} }));
        assert_eq!((c.text("clip-forge/quality"), c.text("clip-forge/options")), ("highx".into(), "corner=acamera=evil\n".into()));

        for (text, message) in [("", "not a settings backup"), ("[]", "not a settings backup"), (r#"{"app":"ytdlp-gui","kind":"followed-accounts"}"#, "not a settings backup"),
            (r#"{"app":"smithy-hub","kind":"settings","version":2}"#, "newer version"), (r#"{"app":"smithy-hub","kind":"settings","version":1,"apps":{"cut-smithy":5}}"#, "damaged")] {
            std::fs::write(&file, text).unwrap();
            assert!(read(&file).unwrap_err().message.contains(message), "{text}");
        }
    }

    #[test]
    fn disks_named_after_the_user_are_found_on_the_same_computer() {
        let folders = Folders { home: "/home/zoe".into(), named: vec![] };
        assert_eq!(folders.portable("/media/zoe/zoes disk"), "/media/{user}/zoes disk");
        assert_eq!(folders.portable("/home/zoes/x"), "/home/zoes/x");
        assert_eq!(folders.portable("/home/zoe"), "{home}");
        assert!(folders.named_in("--at /HOME/zoe/x"));
    }
}
