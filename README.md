# Smithy Hub

**Installs, updates and opens the Smithy apps.** For macOS, Windows and Linux, in English and German.

English · [Deutsch](README.de.md)

![Smithy Hub](assets/screenshot.webp)

| App | What it does |
| --- | --- |
| [PDF Smithy](https://github.com/JustSomeInu/pdf-smithy) | Combine, shrink, redact and read PDFs |
| [Image Smithy](https://github.com/JustSomeInu/image-smithy) | Convert, shrink and resize pictures |
| [Shrink Smithy](https://github.com/JustSomeInu/shrink-smithy) | Make videos smaller |
| [Download Smithy](https://github.com/JustSomeInu/download-smithy) | Save videos and music from the web |
| [Cut Smithy](https://github.com/JustSomeInu/cut-smithy) | Cut and join videos without losing quality |
| [Record Smithy](https://github.com/JustSomeInu/record-smithy) | Record the screen as video, GIF or picture |
| [Audio Smithy](https://github.com/JustSomeInu/audio-smithy) | Record and edit sound, turn speech into text |
| [Rename Smithy](https://github.com/JustSomeInu/rename-smithy) | Rename and sort files, copy photos from cards |

The hub is optional: every app also works, installs and updates without it. It needs no account and
does nothing in the background.

## Download

Take the file for your system from the [latest release](https://github.com/JustSomeInu/smithy-hub/releases/latest).

| System | File |
| --- | --- |
| macOS (Apple chip) | `Smithy-Hub_<version>_aarch64.dmg` |
| Windows (64-bit) | `Smithy-Hub_<version>_x64-setup.exe` |
| Linux (64-bit) | `Smithy-Hub_<version>_amd64.AppImage` |

To check a download, put `SHA256SUMS.txt` from the same page next to it and run
`sha256sum -c --ignore-missing SHA256SUMS.txt` (macOS: `shasum -a 256 -c --ignore-missing SHA256SUMS.txt`).
On Windows, compare the result of `Get-FileHash <file>` in PowerShell with the list.

### First start

The apps are not signed with a paid certificate, so macOS and Windows warn once.

- **macOS:** open the app and close the warning. Then go to **System Settings → Privacy & Security**,
  scroll down to the note about Smithy Hub and choose **Open Anyway**.
- **Windows:** when SmartScreen appears, choose **More info**, then **Run anyway**.
- **Linux:** make the `.AppImage` executable (file properties, or `chmod +x`) and start it.

## What the buttons do

| Button | What it does |
| --- | --- |
| Check for updates | Asks GitHub for the newest version of every app. This also happens when the hub opens. |
| Install, Update | Downloads the app, checks the file and installs it. |
| Update all | Appears when two or more apps have an update, and installs them one after another. |
| Open | Starts the app. |
| What's new | Shows what a version brings, before you install it. |
| Go back | Installs the version before the current one. Appears when there is one. |
| Remove | Uninstalls the app, after asking. Its settings and your files stay. |
| Language (at the top) | **Automatic** follows the system, or choose English or German for all apps. It applies at an app's next start. |
| Back up, Restore (below the list) | Saves the settings of all apps in a file, or takes them from one. |

The hub has no other settings.

## Back up settings, or move them to another computer

**Back up…** writes one file. On the other computer, choose **Restore…** or drop the file on the window, then
pick the apps. Close them first. **Undo** in the last window brings back what was there before.

- **In the file:** settings, saved presets, watermark texts and the names of chosen folders. Your home folder is
  written as `{home}` or `{videos}`, so your user name is left out and each system uses its own folders.
- **Not in the file:** logins, cookies, proxy, extra options for downloads, the chosen camera and microphone, signatures,
  followed accounts and lists of files. Download Smithy has its own backup for followed accounts.
- A folder on a disk the other computer does not have is left out, and the hub says so.
- PDF Smithy has to be opened once in its current version before its settings can be saved.

## Good to know

- **What's new** shows what a version brings. **Go back** installs the version before the current one;
  settings stay, but settings only the newer version knows may be lost.
- Files dropped on the window can be opened in any installed Smithy app that reads them. An app is
  offered once it has been opened.
- The menu at the top sets the language of all Smithy apps: English, German, or that of the system.
  An app in which a language was chosen keeps its own.
- Every download is compared with the checksum GitHub keeps for it. A file that differs is deleted.
- An app that is open is not replaced on macOS and Windows, so no unsaved work is lost.
- Removing an app keeps its settings and your files.
- On Linux, apps go to `~/.local/share/smithy-apps` and into the application menu. An AppImage you
  keep elsewhere is found once it has been started, and is updated where it is.
- AppImageLauncher does not ask to "integrate" apps started from the menu or the hub. An app that was
  integrated is found, updated where it is, and shown in the menu once.
- On macOS, apps go to Applications; on Windows, each is installed for your user only.

## Privacy

The hub contacts only GitHub, to look for releases when it is opened or asked, and to download what
you install. Nothing else is sent or collected.

## Building it yourself

You need [Rust](https://rustup.rs) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npx @tauri-apps/cli@^2 build
```

## License

[GPL-3.0](LICENSE) or later.
