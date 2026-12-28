# Project: Smithy Hub

- Tauri v2, Rust in `src-tauri/`, plain HTML/CSS/JS in `frontend/` without a bundler. One window, one list. Keep it small: no account, no background work, no settings but the language.
- `catalog.rs` lists the apps. `program` and `note` are their names from before the renaming and must not change: Windows, Linux menus and the shared notes know the apps by them.
- `releases.rs` asks GitHub for the newest release, picks the file by the end of its name (`_aarch64.dmg`, `_x64-setup.exe`, `_amd64.AppImage`) and accepts it only if its SHA-256 is the one GitHub states.
- `linux.rs`, `macos.rs`, `windows.rs` hold what differs per system; `apps.rs` what does not. Replace an app only after the new version is complete, so that a failure leaves the old one.
- Linux menu entries: an app is shown once. If another program (AppImageLauncher) made an entry for the file, ours is kept with `NoDisplay`, because KDE finds a window's icon only by `<program>.desktop`. `linux::tidy` runs whenever the list is read and follows files that were moved, renamed or deleted.
- Settings of an app are touched only when the user restores a backup (`backup.rs`). Never replace or remove an app that is running on macOS or Windows.
- The language chosen here is a file in the shared folder (`suite.rs`). Every app follows it while its own choice is "Automatic".
- `backup.rs`: a new app needs a line in `STORES`. A new setting is backed up by itself, so one that is private, fits one computer only or names a program to run must go into `LEFT_OUT`. Values under keys that end in `_dir`, `_folder`, `_path` or `_file`, or are called `dir`, count as paths and are written without the user's folder. The format may gain fields; raise `VERSION` only when older versions would misread it.
- `suite.rs` is shared between the apps and copied unchanged: change it in all of them or in none.
- Every text needs a German entry in `frontend/de.js` (`cargo test` checks it). German is short and neutral.
- Releases: tag `v<version>`, equal to the version in `tauri.conf.json` and `Cargo.toml`. One file per system and `SHA256SUMS.txt`.
- `docs/index.html` is the overview page of all apps, served by GitHub Pages.
- `NEWS.md` says what is new in the next version, in English under "New" and in German under "Neu", one short line each, for people who are not technical. It becomes the start of the release notes, and Smithy Hub shows it before an update, up to the "end of news" line. Empty both lists after a release.
