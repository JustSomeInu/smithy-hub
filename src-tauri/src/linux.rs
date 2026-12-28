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

/// Where an app is: its note says so once it was open. A file that was moved
/// since, as AppImageLauncher does when it "integrates" one, is found through
/// the menu entry that starts it.
pub fn installed(places: &Places, app: &App) -> Option<Installed> {
    if let Some(n) = places.note(app).filter(|n| is_appimage(&n.path)) {
        return Some(Installed { version: n.version, path: n.path });
    }
    let own = menu_entry(places, app);
    let (mine, others): (Vec<_>, Vec<_>) = entries(places).into_iter().filter(|(_, e)| is_appimage(&e.starts) && e.starts.is_file()).partition(|(file, _)| *file == own);
    if let Some((_, entry)) = mine.into_iter().next() {
        return Some(Installed { version: entry.version, path: entry.starts });
    }
    let (_, entry) = others.into_iter().find(|(_, e)| !e.hidden && e.is_for(app))?;
    let version = if entry.version.is_empty() { old_note(places, app).map(|n| n.version).unwrap_or_default() } else { entry.version };
    Some(Installed { version, path: entry.starts })
}

/// The note of an app, even if the file it names is gone.
fn old_note(places: &Places, app: &App) -> Option<suite::Entry> {
    serde_json::from_slice(&fs::read(places.notes.join(format!("{}.json", app.note))).ok()?).ok()
}

/// What matters here of an entry in the application menu.
struct MenuEntry {
    name: String,
    /// The program, without its arguments.
    starts: PathBuf,
    version: String,
    /// Names the entry has for the program inside.
    program: Vec<String>,
    /// The menu does not show it.
    hidden: bool,
    /// The menu leaves it out while the program is not there.
    checked: bool,
    stand_in: bool,
}

impl MenuEntry {
    fn is_for(&self, app: &App) -> bool {
        // AppImageLauncher adds a number if the name is taken: "Cut Smithy (1)".
        let name = self.name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).filter(|(_, n)| n.parse::<u32>().is_ok()).map_or(self.name.as_str(), |(n, _)| n);
        name == app.name || self.program.iter().any(|p| p == app.program)
    }
}

/// The user's own menu entries, with their files.
fn entries(places: &Places) -> Vec<(PathBuf, MenuEntry)> {
    let Ok(read) = fs::read_dir(places.data.join("applications")) else { return Vec::new() };
    let mut files: Vec<PathBuf> = read.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect();
    files.sort();
    files.into_iter().filter_map(|f| Some((f.clone(), parse(&fs::read_to_string(f).ok()?)?))).collect()
}

fn parse(text: &str) -> Option<MenuEntry> {
    let main = text.lines().map(str::trim).skip_while(|l| *l != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('['));
    let keys: Vec<(&str, &str)> = main.filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let get = |key: &str| keys.iter().find(|(k, _)| *k == key).map(|(_, v)| unescaped(v));
    let yes = |key: &str| get(key).as_deref() == Some("true");
    let mut words = words(&get("Exec")?).into_iter().peekable();
    if words.peek().is_some_and(|w| w == "env" || w.ends_with("/env")) {
        words.next();
        while words.next_if(|w| w.contains('=')).is_some() {}
    }
    Some(MenuEntry {
        name: get("Name").unwrap_or_default(),
        starts: words.next()?.into(),
        version: get("X-AppImage-Version").unwrap_or_default(),
        program: ["StartupWMClass", "X-AppImage-Old-Icon"].iter().filter_map(|k| get(k)).collect(),
        hidden: yes("NoDisplay") || yes("Hidden"),
        checked: get("TryExec").is_some(),
        stand_in: yes(STAND_IN),
    })
}

/// A value of a menu entry as it is meant.
fn unescaped(value: &str) -> String {
    let (mut out, mut chars) = (String::new(), value.chars());
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') | None => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
        }
    }
    out
}

/// The parts of an `Exec` line. `%%` is a percent sign; other codes stay.
fn words(exec: &str) -> Vec<String> {
    let (mut all, mut word, mut quotes) = (Vec::new(), None::<String>, false);
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quotes = !quotes;
                word.get_or_insert_default();
            }
            ' ' | '\t' if !quotes => all.extend(word.take()),
            '\\' if quotes => word.get_or_insert_default().extend(chars.next()),
            '%' => {
                chars.next_if_eq(&'%');
                word.get_or_insert_default().push('%');
            }
            _ => word.get_or_insert_default().push(c),
        }
    }
    all.extend(word);
    all
}

/// Puts right what happened to an app outside of the hub: its file was moved,
/// renamed or deleted, or another program gave it an entry of its own.
pub fn tidy(places: &Places, app: &App) -> Result<()> {
    let found = installed(places, app);
    if let Some(found) = &found {
        // The other apps look for it by its note.
        if let Some(note) = old_note(places, app).filter(|n| n.path != found.path && !n.path.exists()) {
            suite::write_entry(&places.notes, &suite::Entry { path: found.path.clone(), version: found.version.clone(), ..note })?;
        }
    }
    let own = menu_entry(places, app);
    let old = fs::read_to_string(&own).ok().and_then(|t| parse(&t));
    let (path, version, stand_in) = match (&found, &old) {
        (Some(found), _) => (&found.path, &found.version, others_show(places, app, &found.path)),
        // `TryExec` hides it until the file is back or was found elsewhere.
        (None, Some(old)) => (&old.starts, &old.version, false),
        (None, None) => return Ok(()),
    };
    // An app that was never in the menu is not put there. An entry that is
    // right stays as it is, with what the user may have changed in it.
    if old.as_ref().map_or(stand_in, |o| o.starts != *path || !o.checked || o.stand_in != stand_in) {
        show(places, app, path, version)?;
    }
    Ok(())
}

/// Whether another program made an entry for the file.
fn others_show(places: &Places, app: &App, path: &Path) -> bool {
    let own = menu_entry(places, app);
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
    entries(places).iter().any(|(file, e)| *file != own && !e.hidden && real(&e.starts) == real(path))
}

/// Makes sure the menu has the app once: with the entry another program made
/// for the file, or else with ours. Ours is needed even then: KDE finds the
/// icon of a window only by an entry with the name of the program.
fn show(places: &Places, app: &App, path: &Path, version: &str) -> Result<()> {
    write(&icon(places, app), app.icon)?;
    let text = entry_text(app, path, version, others_show(places, app, path));
    Ok(write(&menu_entry(places, app), text.as_bytes())?)
}

/// `TryExec` lets the menu hide the entry when the file is gone. The variable
/// keeps AppImageLauncher from asking to move it: it is in the menu already.
fn entry_text(app: &App, path: &Path, version: &str, stand_in: bool) -> String {
    // AppImageLauncher numbers its entry if another `Name` starts the same.
    let name = if stand_in { format!("(Smithy) {0}\nName[en]={0}\nName[de]={0}\nNoDisplay=true\n{STAND_IN}=true", app.name) } else { app.name.into() };
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=env {NOT_AGAIN}=1 {} %F\nTryExec={}\nIcon={}\nCategories={};\nStartupWMClass={}\nTerminal=false\nX-AppImage-Version={version}\n",
        name, quoted(path), path.to_string_lossy().replace('\\', "\\\\").replace('\t', "\\t"), app.repo, app.category, app.program
    )
}

/// Marks our entry while it is hidden because another program has one.
const STAND_IN: &str = "X-Smithy-Stand-In";

/// AppImageLauncher starts an app without asking anything if this is set.
pub const NOT_AGAIN: &str = "APPIMAGELAUNCHER_DISABLE";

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

    show(places, app, &to, version)?;
    // Until the app writes its own at its next start.
    let opens = old_note(places, app).map(|n| n.opens).unwrap_or_default();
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

/// Whether the program of `app` runs, from an AppImage or not.
pub fn has_process(app: &App) -> bool {
    let Ok(all) = std::fs::read_dir("/proc") else { return false };
    // Programs of other users can't be read and don't matter.
    all.flatten().filter_map(|p| std::fs::read_link(p.path().join("exe")).ok()).any(|exe| exe.file_name().is_some_and(|n| n == app.program))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apps, catalog};

    struct Case {
        _tmp: tempfile::TempDir,
        root: PathBuf,
        places: Places,
        app: &'static App,
    }

    /// Cut Smithy 1.0.0, installed by the hub and opened once.
    fn case() -> Case {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let places = Places { notes: root.join("notes"), home: root.join("home"), data: root.join("data dir") };
        let case = Case { _tmp: tmp, root, places, app: catalog::find("cut-smithy").unwrap() };
        case.install("1.0.0");
        case.note(&case.first(), "1.0.0");
        case
    }

    impl Case {
        fn install(&self, version: &str) {
            let file = self.root.join("download");
            fs::write(&file, version).unwrap();
            apps::install(&self.places, self.app, version, &file).unwrap();
        }
        /// What the app itself does when it starts.
        fn note(&self, path: &Path, version: &str) {
            let entry = suite::Entry { id: self.app.note.into(), name: self.app.name.into(), path: path.into(), opens: vec!["mp4".into()], version: version.into() };
            suite::write_entry(&self.places.notes, &entry).unwrap();
        }
        fn first(&self) -> PathBuf {
            self.places.data.join("smithy-apps/Cut-Smithy.AppImage")
        }
        fn move_to(&self, to: &str) -> PathBuf {
            let to = self.root.join(to);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::rename(self.first(), &to).unwrap();
            to
        }
        /// What AppImageLauncher does when an app is integrated.
        fn integrate(&self) -> PathBuf {
            let to = self.move_to("Applications/Cut-Smithy_618e9fe1.AppImage");
            self.foreign(&to);
            to
        }
        fn foreign(&self, to: &Path) {
            let text = format!(
                "[Desktop Entry]\nComment=Lossless video cutter and merger\nExec={0} %F\nStartupWMClass=cut-forge\nName=Cut Smithy (1)\nType=Application\n\nTryExec={0}\nX-AppImage-Old-Icon=cut-forge\n\n[Desktop Action Remove]\nName=Delete\nExec=/usr/lib/remove \"{0}\"\n",
                to.display()
            );
            write(&self.places.data.join("applications/appimagekit_81a7-Cut_Smithy.desktop"), text.as_bytes()).unwrap();
        }
        fn tidy(&self) {
            tidy(&self.places, self.app).unwrap();
        }
        fn found(&self) -> Option<(PathBuf, String)> {
            installed(&self.places, self.app).map(|i| (i.path, i.version))
        }
        /// The files the menu starts, leaving out entries it hides.
        fn menu(&self) -> Vec<PathBuf> {
            entries(&self.places).into_iter().filter(|(_, e)| !e.hidden).map(|(_, e)| e.starts).filter(|p| p.exists()).collect()
        }
    }

    #[test]
    fn an_integrated_app_is_in_the_menu_once_and_stays_so() {
        let c = case();
        let to = c.integrate();
        // Found, though it was not opened since.
        assert_eq!(c.found(), Some((to.clone(), "1.0.0".into())));
        c.tidy();
        assert_eq!(c.menu(), [to.clone()]);
        // Hidden, but there for the icon of the window.
        let own = parse(&fs::read_to_string(menu_entry(&c.places, c.app)).unwrap()).unwrap();
        assert!(own.hidden && own.starts == to && icon(&c.places, c.app).exists());
        // The other apps find it too, and still know what it opens.
        assert_eq!(suite::targets(&c.places.notes, "x", &["a.mp4".into()])[0].path, to);

        // Updating and going back replace the moved file and add nothing.
        for version in ["1.1.0", "1.0.0"] {
            c.install(version);
            assert_eq!(c.found(), Some((to.clone(), version.into())));
            assert_eq!(fs::read_to_string(&to).unwrap(), version);
            assert_eq!(c.menu(), [to.clone()]);
            assert!(!c.first().exists());
        }

        // Without the other entry, ours takes its place again.
        fs::remove_file(c.places.data.join("applications/appimagekit_81a7-Cut_Smithy.desktop")).unwrap();
        c.tidy();
        assert_eq!(c.menu(), [to.clone()]);

        apps::remove(&c.places, c.app).unwrap();
        assert!(!to.exists() && c.found().is_none() && c.menu().is_empty());
    }

    #[test]
    fn an_integrated_app_gets_its_window_icon_back() {
        let c = case();
        c.integrate();
        fs::remove_file(menu_entry(&c.places, c.app)).unwrap();
        c.tidy();
        assert!(menu_entry(&c.places, c.app).exists());
        assert_eq!(c.menu().len(), 1);
    }

    #[test]
    fn an_update_before_tidying_makes_no_second_copy() {
        let c = case();
        let to = c.integrate();
        c.install("1.1.0");
        assert_eq!(c.menu(), [to]);
        assert!(!c.first().exists());
    }

    #[test]
    fn a_moved_or_renamed_app_is_followed_once_it_was_opened() {
        let c = case();
        let to = c.move_to("My apps/cut 100%.AppImage");
        assert_eq!(c.found(), None);
        c.tidy();
        assert!(c.menu().is_empty());
        c.note(&to, "1.0.0");
        c.tidy();
        assert_eq!(c.menu(), [to.clone()]);
        c.install("1.1.0");
        assert_eq!(c.found(), Some((to.clone(), "1.1.0".into())));
        assert_eq!(c.menu(), [to]);
    }

    #[test]
    fn a_deleted_app_leaves_the_menu_and_can_be_installed_again() {
        let c = case();
        // As versions up to 1.1.0 wrote it: the menu would go on showing it.
        let old = format!("[Desktop Entry]\nType=Application\nName=Cut Smithy\nExec=\"{}\" %F\n", c.first().display());
        fs::write(menu_entry(&c.places, c.app), old).unwrap();
        fs::remove_file(c.first()).unwrap();
        c.tidy();
        assert!(c.found().is_none());
        let text = fs::read_to_string(menu_entry(&c.places, c.app)).unwrap();
        assert!(text.contains(&format!("\nTryExec={}\n", c.first().display())), "{text}");
        c.install("1.1.0");
        assert_eq!(c.menu(), [c.first()]);
    }

    #[test]
    fn a_second_copy_that_is_gone_again_does_not_hide_the_first() {
        let c = case();
        c.note(&c.root.join("Downloads/Cut.AppImage"), "1.1.0");
        assert_eq!(c.found(), Some((c.first(), "1.0.0".into())));
    }

    #[test]
    fn entries_of_other_programs_are_left_alone() {
        let c = case();
        let other = c.root.join("Other.AppImage");
        fs::write(&other, "").unwrap();
        let file = c.places.data.join("applications/other.desktop");
        let text = format!("[Desktop Entry]\nName=Cut Smithy Helper\nExec=\"{}\"\n", other.display());
        fs::write(&file, &text).unwrap();
        fs::remove_file(c.first()).unwrap();
        c.tidy();
        assert_eq!(c.found(), None);
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }

    #[test]
    fn tidying_changes_nothing_when_all_is_well() {
        let c = case();
        let menu = menu_entry(&c.places, c.app);
        // Hidden by the user in the menu editor, for one.
        let changed = fs::read_to_string(&menu).unwrap() + "NoDisplay=true\n";
        fs::write(&menu, &changed).unwrap();
        c.tidy();
        assert_eq!(fs::read_to_string(&menu).unwrap(), changed);
        // An app nobody installed gets no entry.
        tidy(&c.places, catalog::find("pdf-smithy").unwrap()).unwrap();
        assert_eq!(entries(&c.places).len(), 1);
    }

    #[test]
    fn reads_back_the_paths_it_writes() {
        for path in ["/a b/c.AppImage", "/50%/$x`\"\\/ü.AppImage", "/tab\there.AppImage"] {
            let entry = parse(&entry_text(&catalog::APPS[0], Path::new(path), "1.2.3", false)).unwrap();
            assert_eq!((entry.starts, entry.version.as_str()), (path.into(), "1.2.3"));
        }
        let entry = |exec: &str| parse(&format!("[Desktop Entry]\nName=x\nExec={exec}\n")).map(|e| e.starts);
        assert_eq!(entry("/x/a.AppImage --no-sandbox %U"), Some("/x/a.AppImage".into()));
        assert_eq!(entry("/usr/bin/env A=1 B=2 /x/a.AppImage"), Some("/x/a.AppImage".into()));
        assert_eq!(entry(""), None);
    }
}
