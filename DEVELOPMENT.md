# Project: Smithy Hub

- Tauri v2, Rust in `src-tauri/`, plain HTML/CSS/JS in `frontend/` without a bundler. One window, one list. Keep it small: no account, no background work, no settings.
- `catalog.rs` lists the apps. `program` and `note` are their names from before the renaming and must not change: Windows, Linux menus and the shared notes know the apps by them.
- `releases.rs` asks GitHub for the newest release, picks the file by the end of its name (`_aarch64.dmg`, `_x64-setup.exe`, `_amd64.AppImage`) and accepts it only if its SHA-256 is the one GitHub states.
- `linux.rs`, `macos.rs`, `windows.rs` hold what differs per system; `apps.rs` what does not. Replace an app only after the new version is complete, so that a failure leaves the old one.
- Settings of an app are never touched. Never replace or remove an app that is running on macOS or Windows.
- `suite.rs` is shared between the apps and copied unchanged: do not edit it here.
- Every text needs a German entry in `frontend/de.js` (`cargo test` checks it). German is short and neutral.
- Releases: tag `v<version>`, equal to the version in `tauri.conf.json` and `Cargo.toml`. One file per system and `SHA256SUMS.txt`.
- `docs/index.html` is the overview page of all apps, served by GitHub Pages.
